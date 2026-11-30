//! Findings read as one short plain sentence first (`message`), with the
//! technical part (values, URIs, identifiers) in `detail`.

use std::path::{Path, PathBuf};

use imferno_core::diagnostics::{message_problems, to_sarif_json};
use imferno_core::package::{read_dir, validate, ValidationOptions, ValidationResult};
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
    validate(files, options)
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
        &test_data().join("MERIDIAN_Netflix_Photon_161006"),
        &ValidationOptions::default(),
    )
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
    let result = meridian();
    let i = findings(&result)
        .into_iter()
        .find(|i| i.code == "XSD:NoSchema/NotValidated")
        .expect("NotValidated for the OPL macros");
    assert_eq!(
        i.message,
        "Not checked: parts of this OPL defined in ST 2067-101 and ST 2067-103, which imferno \
         has no schema for yet."
    );
    let detail = i.detail.as_deref().expect("detail");
    assert!(
        detail.contains(
            "{http://www.smpte-ra.org/schemas/2067-101/2014/scale-macro}ImageScaleMacroType"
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
    let result = meridian();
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
        .is_some_and(|d| d.contains("{http://www.smpte-ra.org/schemas/2067-103/2014}")));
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
        &test_data().join("MERIDIAN_Netflix_Photon_161006"),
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
    let summary = format!(
        "{total} findings: 1 error, 1 warning, {} info",
        v.info.len()
    );
    assert!(text.contains(&summary), "{summary}: {text}");
}
