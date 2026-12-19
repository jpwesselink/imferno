//! Findings read as one short plain sentence first (`message`), with the
//! technical part (values, URIs, identifiers) in `detail`.

use std::path::{Path, PathBuf};

use imferno_core::diagnostics::{message_problems, to_sarif_json};
use imferno_core::package::{read_dir, validate_package, ValidationOptions, ValidationResult};
use imferno_core::ValidationIssue;

fn test_data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-data")
}

/// Every directory under `dir` that holds an Asset Map.
fn packages(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    if entries.iter().any(|p| {
        p.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("ASSETMAP.xml"))
    }) {
        out.push(dir.to_path_buf());
    }
    for p in entries.into_iter().filter(|p| p.is_dir()) {
        packages(&p, out);
    }
}

fn run(dir: &Path, options: &ValidationOptions) -> ValidationResult {
    let files = read_dir(dir).unwrap_or_default();
    validate_package(files, options)
}

fn findings(result: &ValidationResult) -> Vec<&ValidationIssue> {
    let v = &result.validation;
    v.critical
        .iter()
        .chain(&v.errors)
        .chain(&v.warnings)
        .chain(&v.info)
        .chain(&v.suppressed)
        .collect()
}

fn meridian() -> ValidationResult {
    run(
        &test_data().join("MERIDIAN_161006"),
        &ValidationOptions::default(),
    )
}

/// The MERIDIAN package with the macros of its OPL in namespaces of
/// editions of ST 2067-101 and ST 2067-103 imferno does not know, so the
/// schema check skips them.
fn meridian_with_unknown_macros() -> ValidationResult {
    let mut files = read_dir(test_data().join("MERIDIAN_161006")).expect("read package");
    for (name, text) in files.iter_mut() {
        if name.contains("OPL_") {
            *text = text
                .replace("2067-101/2014/", "2067-101/2099/")
                .replace("2067-103/2014", "2067-103/2099");
        }
    }
    validate_package(files, &ValidationOptions::default())
}

/// Every finding on the test packages has a message of one short sentence
/// without `{namespace}Type` names or URIs, ending in a full stop.
#[test]
fn every_finding_on_the_test_packages_has_a_short_plain_message() {
    let mut dirs = Vec::new();
    packages(&test_data(), &mut dirs);
    assert!(dirs.len() >= 20, "test packages found: {dirs:?}");
    let mut bad = Vec::new();
    let mut seen = 0;
    for dir in &dirs {
        for options in [
            ValidationOptions::default(),
            ValidationOptions {
                skip_disk_checks: true,
                ..Default::default()
            },
        ] {
            let result = run(dir, &options);
            for i in findings(&result) {
                seen += 1;
                let mut problems = message_problems(&i.message);
                if !i.message.ends_with('.') {
                    problems.push("does not end with a full stop".to_string());
                }
                if !problems.is_empty() {
                    bad.push(format!(
                        "{} ({}): {} — {}",
                        i.code,
                        dir.display(),
                        problems.join(", "),
                        i.message
                    ));
                }
            }
        }
    }
    assert!(seen > 100, "{seen} findings");
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The OPL macros no schema covers: the message names the standards, the
/// detail lists the types with their namespaces.
#[test]
fn schema_not_checked_names_the_standards_and_details_the_types() {
    let result = meridian_with_unknown_macros();
    let i = findings(&result)
        .into_iter()
        .find(|i| i.code == "XSD:NoSchema/NotValidated")
        .expect("NotValidated for the OPL macros");
    assert_eq!(
        i.message,
        "Skipped the schema check of the parts of this OPL defined in ST 2067-101 and \
         ST 2067-103: imferno has no schema for them yet."
    );
    let detail = i.detail.as_deref().expect("detail");
    assert!(
        detail.contains(
            "{http://www.smpte-ra.org/schemas/2067-101/2099/scale-macro}ImageScaleMacroType"
        ),
        "{detail}"
    );
}

/// ContentKind: the value in the message; scope URI and allowed values in
/// the detail.
#[test]
fn content_kind_detail_carries_the_scope_and_the_allowed_values() {
    let result = meridian();
    let i = findings(&result)
        .into_iter()
        .find(|i| i.rule.0 == "ST2067-3/ContentKindUnknown")
        .expect("ContentKindUnknown");
    assert!(
        i.message.starts_with("ContentKind \"Test\""),
        "{}",
        i.message
    );
    assert!(!i.message.contains("Table 3"), "{}", i.message);
    let detail = i.detail.as_deref().expect("detail");
    assert!(
        detail.contains("http://www.smpte-ra.org/schemas/2067-3/2013#content-kind"),
        "{detail}"
    );
    assert!(detail.contains("advertisement, feature"), "{detail}");
}

/// The edition notice: what was applied in the message, the evidence in the
/// detail, what to do in the suggestion.
#[test]
fn edition_conflict_splits_message_detail_and_suggestion() {
    let result = meridian();
    let i = findings(&result)
        .into_iter()
        .find(|i| i.rule.0 == "IMFERNO/EditionConflict")
        .expect("EditionConflict");
    assert!(!i.message.contains('`'), "{}", i.message);
    assert!(i
        .detail
        .as_deref()
        .is_some_and(|d| d.contains("ApplicationIdentification lists ST 2067-21:2016")));
    assert!(i
        .suggestion
        .as_deref()
        .is_some_and(|s| s.starts_with("If you know the edition, pin it")));
}

/// SARIF: `message.text` is the sentence, the detail is a result property.
#[test]
fn sarif_message_is_the_sentence_and_detail_a_property() {
    let result = meridian_with_unknown_macros();
    let sarif = to_sarif_json(&result.validation);
    let results = sarif["runs"][0]["results"].as_array().expect("results");
    assert!(!results.is_empty());
    for r in results {
        let text = r["message"]["text"].as_str().expect("message.text");
        assert!(!text.contains("{http"), "{text}");
        assert!(message_problems(text).is_empty(), "{text}");
    }
    let not_validated = results
        .iter()
        .find(|r| r["ruleId"] == "XSD/NotValidated")
        .expect("XSD/NotValidated result");
    assert!(not_validated["properties"]["detail"]
        .as_str()
        .is_some_and(|d| d.contains("{http://www.smpte-ra.org/schemas/2067-103/2099}")));
    let rule = &sarif["runs"][0]["tool"]["driver"]["rules"]
        [not_validated["ruleIndex"].as_u64().expect("ruleIndex") as usize];
    assert!(rule["fullDescription"]["text"]
        .as_str()
        .is_some_and(|t| t.starts_with("XML Schema validation")));
    assert!(rule["helpUri"].as_str().is_some());
}

/// Text output: severity and the sentence first, the code after.
#[test]
fn text_report_leads_with_the_sentence_and_counts_per_severity() {
    use imferno_core::package::report::{format_validation_result, FormatOptions, ReportFormat};
    // Without the MXF files (not in every checkout).
    let result = run(
        &test_data().join("MERIDIAN_161006"),
        &ValidationOptions {
            skip_disk_checks: true,
            ..Default::default()
        },
    );
    let text = format_validation_result(
        &result,
        &FormatOptions {
            format: ReportFormat::Text,
            color: false,
        },
    );
    let line = text
        .lines()
        .find(|l| l.contains("ContentKind \"Test\""))
        .expect("ContentKind line");
    assert!(line.trim_start().starts_with("error"), "{line}");
    assert!(
        !line.contains("ST2067-3:"),
        "the code is on its own line: {line}"
    );
    // The count of info findings depends on stray files in the checkout.
    let v = &result.validation;
    let total = v.critical.len() + v.errors.len() + v.warnings.len() + v.info.len();
    // Errors: ContentKind, and the DisplayF2Offset that ST 2067-20:2016
    // Table 7 requires (applied by ST 2067-21:2016 §4.1). Warnings: the
    // EditionConflict of its CPL, the 2013 CPL format App #2E 2016 does
    // not expect (ApplicationCplMismatch, an interpretation), the missing
    // Reference Audio Alignment Level of its audio (ST 2067-2 §5.3.5 Table
    // 6, a should), and the parts of its OPL imferno cannot check
    // (OplNotFullyValidated).
    let summary = format!(
        "{total} findings: 2 errors, 4 warnings, {} info",
        v.info.len()
    );
    assert!(text.contains(&summary), "{summary}: {text}");
}

/// Where `short_name` shortened a name in the message (`head…tail`), the full
/// name is in the detail, the location's file or a context value.
fn shortened_names_missing_in_full(i: &ValidationIssue) -> Vec<String> {
    let chars: Vec<char> = i.message.chars().collect();
    let mut places: Vec<String> = i.detail.iter().cloned().collect();
    places.extend(i.location.file.iter().map(|f| f.display().to_string()));
    places.extend(i.context.values().cloned());
    let mut missing = Vec::new();
    for (at, _) in chars.iter().enumerate().filter(|(_, c)| **c == '…') {
        if at < 28 || at + 29 > chars.len() {
            continue;
        }
        let head: String = chars[at - 28..at].iter().collect();
        let tail: String = chars[at + 1..at + 29].iter().collect();
        let found = places.iter().any(|p| {
            p.find(&head)
                .is_some_and(|h| p[h + head.len()..].contains(&tail))
        });
        if !found {
            missing.push(format!("{}: {}", i.rule.0, i.message));
        }
    }
    missing
}

/// Every finding on the test packages that shortens a name keeps it in full.
#[test]
fn every_shortened_name_on_the_test_packages_is_kept_in_full() {
    let mut dirs = Vec::new();
    packages(&test_data(), &mut dirs);
    let mut bad = Vec::new();
    for dir in &dirs {
        for options in [
            ValidationOptions::default(),
            ValidationOptions {
                skip_disk_checks: true,
                ..Default::default()
            },
        ] {
            for i in findings(&run(dir, &options)) {
                bad.extend(shortened_names_missing_in_full(i));
            }
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A package whose Asset Map lists long names: each finding that shortens
/// one keeps the full name in its detail, location or context.
#[test]
fn long_asset_map_paths_are_kept_in_full() {
    let long = |tag: &str| format!("{tag}_{}_END_OF_THE_LONG_NAME.xml", "x".repeat(60));
    let src = test_data().join("ISXD/CompleteIMP");
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path();
    for e in std::fs::read_dir(&src).expect("read the package").flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "xml") {
            std::fs::copy(&p, dir.join(p.file_name().unwrap())).unwrap();
        }
    }
    let asset = |n: u32, path: &str, extra: &str| {
        format!(
            "<Asset><Id>urn:uuid:00000000-0000-4000-8000-{n:012}</Id>{extra}<ChunkList><Chunk>\
             <Path>{path}</Path><VolumeIndex>{vi}</VolumeIndex>{off}</Chunk></ChunkList></Asset>",
            vi = if n == 3 { 2 } else { 1 },
            off = if n == 3 { "<Offset>5</Offset>" } else { "" },
        )
    };
    let not_pkl = long("NOT_A_PKL");
    let broken_pkl = long("BROKEN_PKL");
    let traversal = format!("../{}", long("OUTSIDE"));
    let odd_chunk = long("ODD_CHUNK");
    let unlisted = long("UNLISTED");
    std::fs::write(dir.join(&not_pkl), "plain text").unwrap();
    std::fs::write(
        dir.join(&broken_pkl),
        "<PackingList xmlns=\"http://www.smpte-ra.org/schemas/2067-2/2016/PKL\"><Id>",
    )
    .unwrap();
    std::fs::write(dir.join(&odd_chunk), "<Foo/>").unwrap();
    std::fs::write(dir.join(&unlisted), "<Foo/>").unwrap();
    let extra = [
        asset(1, &not_pkl, "<PackingList>true</PackingList>"),
        asset(2, &broken_pkl, "<PackingList>true</PackingList>"),
        asset(3, &odd_chunk, ""),
        asset(4, &traversal, ""),
    ]
    .concat();
    let am = dir.join("ASSETMAP.xml");
    let xml = std::fs::read_to_string(&am).unwrap();
    std::fs::write(
        &am,
        xml.replacen("<AssetList>", &format!("<AssetList>{extra}"), 1),
    )
    .unwrap();

    let result = run(dir, &ValidationOptions::default());
    let all = findings(&result);
    let mut bad = Vec::new();
    let mut shortened = std::collections::BTreeSet::new();
    for i in &all {
        if i.message.contains('…') {
            shortened.insert(i.rule_name().to_string());
        }
        bad.extend(shortened_names_missing_in_full(i));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    for rule in [
        "PackingListFlagNotPkl",
        "MalformedXml",
        "PklParseError",
        "ChunkVolumeIndexNotOne",
        "ChunkOffsetNotZero",
        "UnreferencedAsset",
        "PathTraversal",
        "UnlistedEssence",
    ] {
        assert!(
            shortened.contains(rule),
            "{rule} not shortened: {shortened:?}"
        );
    }
    let traversal_issue = all
        .iter()
        .find(|i| i.rule_name() == "PathTraversal")
        .expect("PathTraversal");
    assert!(
        traversal_issue
            .detail
            .as_deref()
            .is_some_and(|d| d.contains(&traversal)),
        "{traversal_issue:?}"
    );
}

/// Markdown: XML in a detail shows as text, not as HTML tags.
#[test]
fn markdown_report_escapes_xml_in_the_detail() {
    use imferno_core::package::report::{format_validation_result, FormatOptions, ReportFormat};
    let mut result = run(
        &test_data().join("MERIDIAN_161006"),
        &ValidationOptions {
            skip_disk_checks: true,
            ..Default::default()
        },
    );
    let v = &mut result.validation;
    let mut issue = v
        .warnings
        .first()
        .or(v.errors.first())
        .cloned()
        .expect("a finding");
    issue.detail = Some("found <PackingList>true</PackingList> & more".into());
    v.warnings = vec![issue];
    let md = format_validation_result(
        &result,
        &FormatOptions {
            format: ReportFormat::Markdown,
            color: false,
        },
    );
    assert!(
        md.contains("found &lt;PackingList&gt;true&lt;/PackingList&gt; &amp; more"),
        "{md}"
    );
    assert!(!md.contains("<PackingList>"), "{md}");
}
