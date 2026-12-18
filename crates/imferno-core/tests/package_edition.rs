//! The ST 2067-2 edition applied to package-level rules (Packing List,
//! Asset Map, ingest), and the delivery rules of a 2013 package.

use std::path::PathBuf;

use imferno_core::catalogue::{imferno, st2067_2::St2067_2Edition};
use imferno_core::package::{read_dir, Imferno, ValidationOptions};
use imferno_core::validation::CoreSpecTarget;
use imferno_core::ValidationIssue;

fn package(name: &str) -> Imferno {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-data")
        .join(name);
    Imferno::parse(read_dir(&dir).unwrap()).expect("package parses")
}

fn all(report: &imferno_core::ValidationReport) -> Vec<&ValidationIssue> {
    report
        .critical
        .iter()
        .chain(&report.errors)
        .chain(&report.warnings)
        .chain(&report.info)
        .collect()
}

/// 2016/PKL namespace (2016 and 2020) + CPLs declaring a Core Constraints
/// namespace → that edition.
#[test]
fn shared_pkl_namespace_is_resolved_by_the_cpl_core_namespace() {
    for (name, edition) in [
        ("ISXD/CompleteIMP", St2067_2Edition::V2020),
        ("IAB/CompleteIMP", St2067_2Edition::V2016),
    ] {
        let e = package(name).package_edition(&Default::default());
        assert_eq!(e.edition, edition, "{name}");
        assert_eq!(e.assumed, None, "{name}");
    }
}

/// The 2020 Core Constraints namespace of this package is only in a CPL the
/// Asset Map does not list (so it is not ingested): 2016/PKL alone leaves
/// 2016 and 2020, so 2020 is used and the guess is reported.
#[test]
fn missing_files_package_is_checked_against_2020_with_a_notice() {
    let pkg = package("MissingFilesAndAssetMapEntries");
    let e = pkg.package_edition(&Default::default());
    assert_eq!(e.edition, St2067_2Edition::V2020);
    assert!(e.assumed.is_some());
    let report = pkg.validate(&ValidationOptions::default());
    let missing: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.rule.0 == "ST2067-2/FileNotFound")
        .collect();
    assert!(!missing.is_empty());
    for i in missing {
        assert_eq!(i.code, "ST2067-2:2020:7.2/FileNotFound");
    }
    assert_eq!(
        all(&report)
            .iter()
            .filter(|i| i.is(&imferno::EditionAssumed))
            .count(),
        1
    );
}

/// An ST 429-8 PKL with ST 2067-2:2013 CPLs is an ST 2067-2:2013 IMP: no
/// delivery rules, one DeliveryNotChecked notice.
#[test]
fn st429_8_pkl_is_an_st2067_2_2013_package() {
    let pkg = package("NYCbCrLT_3840x2160x23.98x10min");
    let e = pkg.package_edition(&Default::default());
    assert_eq!(e.edition, St2067_2Edition::V2013);
    assert_eq!(e.assumed, None);
    let report = pkg.validate(&ValidationOptions {
        skip_disk_checks: true,
        ..Default::default()
    });
    let issues = all(&report);
    assert_eq!(
        issues
            .iter()
            .filter(|i| i.is(&imferno::DeliveryNotChecked))
            .count(),
        1
    );
    for i in &issues {
        assert!(
            !(i.spec == imferno_core::Spec::St2067_2
                && (i.edition == "2016" || i.edition == "2020")),
            "package-level finding of another edition: {}",
            i.code
        );
        assert!(
            ![
                "ST429-9/PathCharacters",
                "ST429-9/AssetMapFileName",
                "ST429-9/VolindexMissing"
            ]
            .contains(&i.rule.0.as_str()),
            "delivery rule reported for a 2013 package: {}",
            i.code
        );
    }
}

#[test]
fn core_spec_pins_the_package_edition() {
    let pkg = package("NYCbCrLT_3840x2160x23.98x10min");
    let e = pkg.package_edition(&imferno_core::validation::Pins {
        core: Some(imferno_core::validation::CorePin::spec(
            St2067_2Edition::V2016,
        )),
        ..Default::default()
    });
    assert_eq!(e.edition, St2067_2Edition::V2016);
    let report = pkg.validate(&ValidationOptions {
        core_spec: Some(CoreSpecTarget::St2067_2_2016),
        skip_disk_checks: true,
        ..Default::default()
    });
    assert!(!all(&report)
        .iter()
        .any(|i| i.is(&imferno::DeliveryNotChecked)));
}

/// 2016/PKL namespace and no Core Constraints namespace in the CPLs: the
/// newest candidate, with one EditionAssumed notice naming it.
#[test]
fn ambiguous_edition_uses_the_newest_and_says_so() {
    let mut pkg = package("MissingFilesAndAssetMapEntries");
    for cpl in pkg.composition_playlists.values_mut() {
        cpl.source_xml = None;
    }
    let e = pkg.package_edition(&Default::default());
    assert_eq!(e.edition, St2067_2Edition::V2020);
    let why = e.assumed.expect("assumed");
    assert!(why.contains("ST 2067-2:2020"), "{why}");
    let report = pkg.validate(&ValidationOptions::default());
    let notices: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.is(&imferno::EditionAssumed))
        .collect();
    assert_eq!(notices.len(), 1);
}

/// The package edition and the CPL Core Constraints edition come from one
/// resolution: an App #2E 2020 ApplicationIdentification (which references
/// ST 2067-2:2020) in a CPL declaring the 2016 Core Constraints namespace
/// leaves both at the newest edition, each announced, instead of the CPL
/// at 2020 and the package at 2016.
#[test]
fn package_and_cpl_core_editions_agree() {
    let mut pkg = package("IAB/CompleteIMP");
    for cpl in pkg.composition_playlists.values_mut() {
        cpl.extension_properties
            .as_mut()
            .expect("ExtensionProperties")
            .application_identification = Some("http://www.smpte-ra.org/ns/2067-21/2020".into());
    }
    let e = pkg.package_edition(&Default::default());
    assert_eq!(e.edition, St2067_2Edition::V2020);
    assert!(e.assumed.is_some());
    for cpl in pkg.composition_playlists.values() {
        let c = imferno_core::validation::cpl_core_edition(cpl).expect("SMPTE CPL");
        assert_eq!(c.edition, e.edition);
        let why = c.assumed.expect("conflicting evidence is announced");
        assert!(why.contains("ST 2067-21:2020"), "{why}");
        assert!(
            why.contains("ST 2067-2:2016 Core Constraints namespace"),
            "{why}"
        );
    }
    let report = pkg.validate(&ValidationOptions {
        skip_disk_checks: true,
        ..Default::default()
    });
    let notices: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.is(&imferno::EditionAssumed))
        .collect();
    // ST 2067-2: one for the package, one for its CPL; ST 2067-3: one for
    // the CPL (2016 and 2020 share its namespace); ST 2067-201: one for the
    // CPL (every edition shares its namespace).
    assert_eq!(notices.len(), 4, "{notices:#?}");
    assert_eq!(
        notices
            .iter()
            .filter(|n| n
                .full_text()
                .starts_with("Could not tell which ST 2067-2 edition"))
            .count(),
        2
    );
    assert!(notices.iter().any(|n| n.location.cpl_id.is_some()));
}

/// Only real Packing List namespaces (ST 429-8 → 2013; `.../2067-2/2016/PKL`
/// → 2016 or 2020, Annex K / Annex J) say anything about the edition. A
/// Core Constraints namespace on a PKL root is not a PKL namespace and
/// names no edition; the CPLs decide.
#[test]
fn core_constraints_namespace_on_a_pkl_names_no_edition() {
    use imferno_core::assetmap::PklNamespace;
    let mut pkg = package("IAB/CompleteIMP");
    for pkl in pkg.packing_lists.values_mut() {
        pkl.namespace = PklNamespace::Smpte2067_2_2013;
    }
    let e = pkg.package_edition(&Default::default());
    assert_eq!(e.edition, St2067_2Edition::V2016, "{:?}", e.assumed);
    assert_eq!(e.assumed, None);
    for pkl in pkg.packing_lists.values_mut() {
        pkl.namespace = PklNamespace::Smpte2067_2_2020;
    }
    let e = pkg.package_edition(&Default::default());
    assert_eq!((e.edition, e.assumed), (St2067_2Edition::V2016, None));
}

/// A 2013-namespace CPL listing App #2E 2016 (which cites ST 2067-2:2016):
/// the namespace decides, and the contradiction is EditionConflict (Warning),
/// naming both editions and the evidence; EditionAssumed is not used for it.
#[test]
fn namespace_vs_evidence_is_an_edition_conflict_warning() {
    let pkg = package("MERIDIAN_161006");
    let report = pkg.validate(&ValidationOptions {
        skip_disk_checks: true,
        ..Default::default()
    });
    let conflicts: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.is(&imferno::EditionConflict))
        .collect();
    assert_eq!(conflicts.len(), 1, "{conflicts:#?}");
    let c = conflicts[0];
    assert_eq!(c.severity, imferno_core::Severity::Warning);
    assert!(
        c.full_text().contains("ST 2067-2:2013"),
        "{}",
        c.full_text()
    );
    assert!(
        c.full_text().contains("ST 2067-2:2016"),
        "{}",
        c.full_text()
    );
    assert!(
        c.full_text().contains("ST 2067-21:2016"),
        "{}",
        c.full_text()
    );
    assert!(!all(&report)
        .iter()
        .any(|i| i.is(&imferno::EditionAssumed) && i.full_text().contains("contradicts")));
}

/// Rules-config keys that select nothing come back with the result.
#[test]
fn unknown_rules_keys_are_reported_with_the_result() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-data/MERIDIAN_161006");
    let mut rules = imferno_core::diagnostics::RulesConfig::default();
    rules.set_raw(
        "BogusKey".into(),
        imferno_core::diagnostics::RuleSeverity::Off,
    );
    let result = imferno_core::package::validate_package(
        read_dir(&dir).unwrap(),
        &ValidationOptions {
            rules,
            ..Default::default()
        },
    );
    assert_eq!(result.rule_warnings.len(), 1);
    assert_eq!(result.rule_warnings[0].key, "BogusKey");
}

/// One pin for everything: pinning the ST 2067-2 edition pins the editions
/// that follow from it through its dated references (ST 2067-3 here), over
/// the CPL's namespace, unless they are pinned separately. MERIDIAN has
/// 2013 namespaces and lists App #2E 2016.
#[test]
fn core_pin_carries_the_editions_that_follow_from_it() {
    use imferno_core::validation::CplSpecTarget;
    let pkg = package("MERIDIAN_161006");
    let report = pkg.validate(&ValidationOptions {
        core_spec: Some(CoreSpecTarget::St2067_2_2016),
        skip_disk_checks: true,
        ..Default::default()
    });
    let issues = all(&report);
    assert!(
        !issues.iter().any(|i| i.is(&imferno::EditionConflict)),
        "{issues:#?}"
    );
    let st2067_3: Vec<_> = issues
        .iter()
        .filter(|i| i.spec == imferno_core::diagnostics::Spec::St2067_3)
        .collect();
    assert!(
        !st2067_3.is_empty(),
        "ContentKindUnknown is an ST 2067-3 rule"
    );
    for i in &st2067_3 {
        assert_eq!(i.edition, "2016", "{}", i.code);
    }
    for i in issues
        .iter()
        .filter(|i| i.spec == imferno_core::diagnostics::Spec::St2067_2)
    {
        assert_eq!(i.edition, "2016", "{}", i.code);
    }

    // A separate ST 2067-3 pin wins over the one that follows from the core.
    let report = pkg.validate(&ValidationOptions {
        core_spec: Some(CoreSpecTarget::St2067_2_2016),
        cpl_spec: Some(CplSpecTarget::St2067_3_2013),
        skip_disk_checks: true,
        ..Default::default()
    });
    let issues = all(&report);
    assert!(!issues.iter().any(|i| i.is(&imferno::EditionConflict)));
    let st2067_3: Vec<_> = issues
        .iter()
        .filter(|i| i.spec == imferno_core::diagnostics::Spec::St2067_3)
        .collect();
    assert!(!st2067_3.is_empty());
    for i in st2067_3 {
        assert_eq!(i.edition, "2013", "{}", i.code);
    }
}

/// Every edition the caller pinned is announced (EditionPinned, Info), one
/// per document and spec, naming the edition, the pin it comes from, and
/// what the document itself gives; also when the pin agrees with it.
#[test]
fn every_pinned_edition_is_announced() {
    use imferno_core::validation::CplSpecTarget;
    let pkg = package("MERIDIAN_161006");
    let pinned = |options: ValidationOptions| -> Vec<ValidationIssue> {
        all(&pkg.validate(&options))
            .into_iter()
            .filter(|i| i.is(&imferno::EditionPinned))
            .cloned()
            .collect()
    };
    assert!(pinned(ValidationOptions {
        skip_disk_checks: true,
        ..Default::default()
    })
    .is_empty());

    let notices = pinned(ValidationOptions {
        core_spec: Some(CoreSpecTarget::St2067_2_2016),
        skip_disk_checks: true,
        ..Default::default()
    });
    assert_eq!(notices.len(), 3, "{notices:#?}");
    for n in &notices {
        assert_eq!(n.severity, imferno_core::Severity::Info);
    }
    let package_notice = notices
        .iter()
        .find(|n| n.location.cpl_id.is_none())
        .expect("package notice");
    let m = &package_notice.full_text();
    assert!(m.starts_with("ST 2067-2:2016 applied"), "{m}");
    assert!(
        m.contains("pinned by the caller (coreSpec / --core-spec)"),
        "{m}"
    );
    assert!(m.contains("ST 2067-2:2013"), "what the package gives: {m}");
    let cpl: Vec<String> = notices
        .iter()
        .filter(|n| n.location.cpl_id.is_some())
        .map(|n| n.full_text())
        .collect();
    let core = cpl
        .iter()
        .find(|m| m.starts_with("ST 2067-2:2016 applied"))
        .expect("CPL ST 2067-2 notice");
    assert!(core.contains("pinned by the caller"), "{core}");
    assert!(core.contains("ST 2067-21:2016"), "the AppId: {core}");
    let st3 = cpl
        .iter()
        .find(|m| m.starts_with("ST 2067-3:2016 applied"))
        .expect("CPL ST 2067-3 notice");
    assert!(
        st3.contains("follows from the ST 2067-2:2016 pin (coreSpec / --core-spec)"),
        "{st3}"
    );
    assert!(
        st3.contains("http://www.smpte-ra.org/schemas/2067-3/2013"),
        "the namespace: {st3}"
    );
    assert!(st3.contains("ST 2067-3:2013"), "what the CPL gives: {st3}");

    // A separate ST 2067-3 pin is named as such.
    let notices = pinned(ValidationOptions {
        core_spec: Some(CoreSpecTarget::St2067_2_2016),
        cpl_spec: Some(CplSpecTarget::St2067_3_2013),
        skip_disk_checks: true,
        ..Default::default()
    });
    assert!(
        notices.iter().any(|n| n
            .full_text()
            .starts_with("ST 2067-3:2013 applied: pinned by the caller (cplSpec / --cpl-spec)")),
        "{notices:#?}"
    );

    // A pin that agrees with the documents is announced too.
    let notices = pinned(ValidationOptions {
        core_spec: Some(CoreSpecTarget::St2067_2_2013),
        skip_disk_checks: true,
        ..Default::default()
    });
    assert_eq!(notices.len(), 3, "{notices:#?}");

    // MXF track files: announced only when the pins change their editions
    // (JP). MERIDIAN is a 2013 package: ST 2067-2:2013 cites ST 377-1:2011
    // with Amendments 1 and 2, :2016 cites it without them, so a :2016 pin
    // changes the ST 377-1 edition of its files (both editions cite
    // ST 377-4:2012, which the notice names along).
    let is_mxf = |n: &ValidationIssue| {
        n.location
            .file
            .as_deref()
            .is_some_and(|f| f.extension().is_some_and(|e| e == "mxf"))
    };
    let notices = pinned(ValidationOptions {
        core_spec: Some(CoreSpecTarget::St2067_2_2016),
        ..Default::default()
    });
    let mxf: Vec<String> = notices
        .iter()
        .filter(|n| is_mxf(n))
        .map(|n| n.full_text())
        .collect();
    assert!(!mxf.is_empty(), "{notices:#?}");
    for m in &mxf {
        assert!(
            m.starts_with(
                "ST 377-1:2011 and ST 377-4:2012 applied: follow from the ST 2067-2:2016 pin"
            ),
            "{m}"
        );
        assert!(
            m.contains("gives ST 377-1:2011-Am1-Am2 and ST 377-4:2012"),
            "{m}"
        );
    }
    // A ST 2067-2:2013 pin cites the editions the files already have.
    let notices = pinned(ValidationOptions {
        core_spec: Some(CoreSpecTarget::St2067_2_2013),
        ..Default::default()
    });
    assert!(!notices.iter().any(is_mxf), "{notices:#?}");
    // The IAB file of IAB/CompleteIMP is ST 2067-201:2019 on its own
    // (ST 377-1:2011); pinning ST 2067-201:2021 makes it ST 377-1:2019.
    use imferno_core::validation::IabSpecTarget;
    let iab = package("IAB/CompleteIMP");
    let notices: Vec<ValidationIssue> = all(&iab.validate(&ValidationOptions {
        iab_spec: Some(IabSpecTarget::St2067_201_2021),
        ..Default::default()
    }))
    .into_iter()
    .filter(|i| {
        i.is(&imferno::EditionPinned)
            && i.location
                .file
                .as_deref()
                .is_some_and(|f| f.extension().is_some_and(|e| e == "mxf"))
    })
    .cloned()
    .collect();
    // ST 2067-201:2021 cites ST 2067-2:2020, so the CPL, and each of its
    // three track files, is checked against ST 2067-2:2020 (review 2026-11
    // M26, M27).
    assert_eq!(notices.len(), 3, "{notices:#?}");
    assert!(notices
        .iter()
        .all(|n| n.full_text().starts_with("ST 2067-2:2020, ST 377-1:")
            && n.full_text()
                .contains("Without pins, this MXF file gives ST 2067-2:2016")));
    let m = &notices
        .iter()
        .find(|n| n.full_text().contains("ST 2067-201:2021 applied"))
        .unwrap_or_else(|| panic!("{notices:#?}"))
        .full_text();
    assert!(
        m.starts_with(
            "ST 2067-2:2020, ST 377-1:2019, ST 377-4:2012 and ST 2067-201:2021 applied: follow \
             from the ST 2067-201:2021 pin (iabSpec / --iab-spec)"
        ),
        "{m}"
    );
    assert!(m.contains("gives ST 2067-2:2016, ST 377-1:2011"), "{m}");
}

/// What the unpinned resolution would have reported, and document evidence
/// against the pin, are in the EditionPinned message (no EditionConflict).
#[test]
fn pinned_notices_name_the_conflict_and_the_evidence_they_override() {
    let pkg = package("MERIDIAN_161006");
    let report = pkg.validate(&ValidationOptions {
        core_spec: Some(CoreSpecTarget::St2067_2_2016),
        skip_disk_checks: true,
        ..Default::default()
    });
    let core = all(&report)
        .into_iter()
        .find(|i| {
            i.is(&imferno::EditionPinned)
                && i.location.cpl_id.is_some()
                && i.full_text().starts_with("ST 2067-2:2016 applied")
        })
        .expect("CPL ST 2067-2 notice")
        .full_text()
        .clone();
    assert!(
        core.contains("but its contents say ST 2067-2:2016"),
        "{core}"
    );
    assert!(
        core.contains(
            "Against the pin, this CPL points to ST 2067-2:2013: its ApplicationIdentification \
             element is in the ST 2067-2:2013 Core Constraints namespace"
        ),
        "{core}"
    );
    // The App #2E 2016 listing supports the pin: its own note, not the
    // reason for what the CPL gives without pins.
    assert!(
        core.contains(
            "Without pins, this CPL gives ST 2067-2:2013 (its namespace \
             `http://www.smpte-ra.org/schemas/2067-3/2013`), with an EditionConflict: this \
             CPL's namespace says ST 2067-2:2013"
        ),
        "{core}"
    );
    assert!(
        core.contains(
            "Supporting the pin: its ApplicationIdentification lists ST 2067-21:2016, which \
             references ST 2067-2:2016"
        ),
        "{core}"
    );
    assert_eq!(core.matches("ithout pins").count(), 1, "{core}");
}

fn validate_with(
    pkg: &Imferno,
    selection: imferno_core::validation::ValidatorSelection,
    skip_disk: bool,
) -> Vec<ValidationIssue> {
    use imferno_core::validation::{validate_cpl_with_registry, ConfigurableValidatorRegistry};
    let registry = ConfigurableValidatorRegistry::new(selection.clone());
    let report = pkg.validate_package_structure_for(
        |cpl| validate_cpl_with_registry(cpl, &registry),
        skip_disk,
        &selection,
    );
    all(&report).into_iter().cloned().collect()
}

/// `core_namespace_uri` is the same full pin as `core_spec`: package, CPL
/// and the editions that follow from it, credited to the URI.
#[test]
fn core_namespace_uri_is_a_full_pin() {
    use imferno_core::validation::ValidatorSelection;
    let pkg = package("MERIDIAN_161006");
    let issues = validate_with(
        &pkg,
        ValidatorSelection {
            core_namespace_uri: Some("http://www.smpte-ra.org/schemas/2067-2/2016".into()),
            ..Default::default()
        },
        true,
    );
    assert!(!issues.iter().any(|i| i.is(&imferno::DeliveryNotChecked)));
    assert!(!issues.iter().any(|i| i.is(&imferno::EditionConflict)));
    let pinned: Vec<_> = issues
        .iter()
        .filter(|i| i.is(&imferno::EditionPinned))
        .collect();
    assert!(
        pinned.iter().any(|i| i.location.cpl_id.is_none()),
        "{pinned:#?}"
    );
    assert!(
        pinned.iter().any(|i| i.location.cpl_id.is_some()
            && i.full_text().starts_with(
                "ST 2067-3:2016 applied: follows from the ST 2067-2:2016 pin (core_namespace_uri)"
            )),
        "{pinned:#?}"
    );
    for i in &pinned {
        assert!(
            !i.full_text().contains("coreSpec"),
            "credited to the URI: {}",
            i.full_text()
        );
    }
    let st3: Vec<_> = issues
        .iter()
        .filter(|i| i.spec == imferno_core::diagnostics::Spec::St2067_3)
        .collect();
    assert!(!st3.is_empty(), "ContentKindUnknown is an ST 2067-3 rule");
    for i in st3 {
        assert_eq!(i.edition, "2016", "{}", i.code);
    }

    // MXF / IAB: the URI pin moves IAB/CompleteIMP's IAB file along like
    // coreSpec does (ST 2067-2:2020 → ST 2067-201:2021 / :2026).
    let iab = validate_with(
        &package("IAB/CompleteIMP"),
        ValidatorSelection {
            core_namespace_uri: Some("http://www.smpte-ra.org/ns/2067-2/2020".into()),
            ..Default::default()
        },
        true,
    );
    assert!(
        iab.iter().any(|i| i.is(&imferno::EditionAssumed)
            && i.full_text()
                .contains("the pinned ST 2067-2:2020 (core_namespace_uri)")),
        "{iab:#?}"
    );
}

/// A `core_namespace_uri` that pins nothing, or that disagrees with
/// `core_spec`, is reported (PinNotApplied), not silently dropped.
#[test]
fn a_core_namespace_uri_that_is_not_applied_is_reported() {
    use imferno_core::validation::ValidatorSelection;
    let pkg = package("MERIDIAN_161006");
    let issues = validate_with(
        &pkg,
        ValidatorSelection {
            core_namespace_uri: Some("urn:example".into()),
            ..Default::default()
        },
        true,
    );
    let n: Vec<_> = issues
        .iter()
        .filter(|i| i.is(&imferno::PinNotApplied))
        .collect();
    assert!(!n.is_empty(), "{issues:#?}");
    assert!(
        n[0].full_text().contains("`urn:example`"),
        "{}",
        n[0].full_text()
    );
    assert_eq!(n[0].severity, imferno_core::Severity::Warning);
    assert!(!issues.iter().any(|i| i.is(&imferno::EditionPinned)));

    let issues = validate_with(
        &pkg,
        ValidatorSelection {
            core_spec: Some(CoreSpecTarget::St2067_2_2016),
            core_namespace_uri: Some("http://www.smpte-ra.org/ns/2067-2/2020".into()),
            ..Default::default()
        },
        true,
    );
    let n: Vec<_> = issues
        .iter()
        .filter(|i| i.is(&imferno::PinNotApplied))
        .collect();
    assert!(!n.is_empty(), "{issues:#?}");
    assert!(
        n[0].full_text().contains("ST 2067-2:2020") && n[0].full_text().contains("ST 2067-2:2016"),
        "{}",
        n[0].full_text()
    );
    for i in issues
        .iter()
        .filter(|i| i.spec == imferno_core::diagnostics::Spec::St2067_2)
    {
        assert_eq!(i.edition, "2016", "coreSpec wins: {}", i.code);
    }
}

/// A pin that is not applied is a caller problem: reported once per
/// package, not once per CPL, also for a package without CPLs.
#[test]
fn pin_not_applied_is_reported_once_per_package() {
    use imferno_core::validation::ValidatorSelection;
    let selection = || ValidatorSelection {
        core_namespace_uri: Some("urn:example".into()),
        ..Default::default()
    };
    let count = |issues: &[ValidationIssue]| {
        issues
            .iter()
            .filter(|i| i.is(&imferno::PinNotApplied))
            .count()
    };
    let multi = package("Application5/MultiAppIMP");
    assert!(multi.composition_playlists.len() > 1);
    let issues = validate_with(&multi, selection(), true);
    assert_eq!(count(&issues), 1, "{issues:#?}");

    let mut empty = package("MERIDIAN_161006");
    empty.composition_playlists.clear();
    let issues = validate_with(&empty, selection(), true);
    assert_eq!(count(&issues), 1, "{issues:#?}");
}

/// A core pin on IAB/CompleteIMP (its own core: ST 2067-2:2016, so
/// ST 2067-201:2019). Pinning 2016 changes nothing for the IAB file (no MXF
/// notice); pinning 2020 leaves ST 2067-201:2021 / :2026 (newest applied,
/// announced with the pin and the overridden evidence). The assumed
/// ST 2067-201:2026, not the pin, changes the IAB file's ST 377 editions:
/// the file gets one EditionAssumed naming that cause and no EditionPinned,
/// and the package notice names the pin.
#[test]
fn core_pin_on_an_iab_package() {
    let pkg = package("IAB/CompleteIMP");
    let notices = |core| -> Vec<ValidationIssue> {
        all(&pkg.validate(&ValidationOptions {
            core_spec: Some(core),
            ..Default::default()
        }))
        .into_iter()
        .filter(|i| i.is(&imferno::EditionPinned) || i.is(&imferno::EditionAssumed))
        .cloned()
        .collect()
    };
    // ST 2067-2:2016: the CPL's IAB edition follows the pin (ST 2067-201:2019).
    let n = notices(CoreSpecTarget::St2067_2_2016);
    assert!(
        n.iter().any(|i| i.is(&imferno::EditionPinned)
            && i.full_text()
                .starts_with("ST 2067-201:2019 applied: follows from the ST 2067-2:2016 pin")),
        "{n:#?}"
    );
    // ST 2067-2:2020 narrows IAB to 2021 / 2026: the CPL notice says so, and
    // the package notice names the pin.
    let n = notices(CoreSpecTarget::St2067_2_2020);
    assert!(
        n.iter().any(|i| i.is(&imferno::EditionAssumed)
            && i.full_text()
                .contains("the pinned ST 2067-2:2020 (coreSpec / --core-spec) is cited only by")
            && i.full_text()
                .contains("Against the pin, this CPL points to ST 2067-201:2019")),
        "{n:#?}"
    );
    assert!(
        n.iter().any(|i| i.is(&imferno::EditionPinned)
            && i.location.cpl_id.is_none()
            && i.full_text()
                .starts_with("ST 2067-2:2020 applied: pinned by the caller")),
        "{n:#?}"
    );
    let mxf: Vec<_> = n
        .iter()
        .filter(|i| {
            i.location
                .file
                .as_deref()
                .is_some_and(|f| f.extension().is_some_and(|e| e == "mxf"))
        })
        .collect();
    // One notice, on the IAB file: the editions come from the assumed IAB
    // edition (the CPL says why it is assumed), not from the pin, which
    // cites ST 377-1:2011 and ST 377-4:2012.
    assert_eq!(mxf.len(), 1, "one notice, the IAB file's: {n:#?}");
    assert!(mxf[0].is(&imferno::EditionAssumed), "{n:#?}");
    let m = &mxf[0].full_text();
    assert!(
        m.starts_with(
            "ST 377-1:2019 and ST 377-4:2021 were applied to this MXF file because \
             ST 2067-201:2026 is assumed for it and cites them."
        ),
        "{m}"
    );
    assert!(
        m.contains(
            "Without that assumption it would be checked against ST 377-1:2011 and ST 377-4:2012"
        ),
        "{m}"
    );
    assert!(!m.contains("ST 2067-2:2020"), "{m}");
    // ST 2067-2:2016: the same editions as without pins, so no MXF notice.
    assert!(!notices(CoreSpecTarget::St2067_2_2016)
        .iter()
        .any(|i| i.is(&imferno::EditionPinned)
            && i.location
                .file
                .as_deref()
                .is_some_and(|f| f.extension().is_some_and(|e| e == "mxf"))));
}

/// The first sentence of a message (up to the first ". ").
fn first_sentence(message: &str) -> &str {
    message.split(". ").next().unwrap_or(message)
}

/// Edition notices and ContentKindUnknown read as one short plain sentence
/// first, details after; URIs are written as code, not as links.
#[test]
fn notices_lead_with_one_short_plain_sentence() {
    use imferno_core::validation::CplSpecTarget;
    let pkg = package("MERIDIAN_161006");
    let report = pkg.validate(&ValidationOptions {
        skip_disk_checks: true,
        ..Default::default()
    });
    let issues = all(&report);
    let message = |rule: &str| -> &ValidationIssue {
        issues
            .iter()
            .find(|i| i.rule.0.ends_with(rule))
            .unwrap_or_else(|| panic!("{rule}: {issues:#?}"))
    };

    let m = message("/ContentKindUnknown");
    assert_eq!(
        m.message,
        r#"ContentKind "Test" is not a value ST 2067-3:2013 allows (values are case-sensitive: use "test")."#
    );
    let detail = m.detail.as_deref().unwrap_or_default();
    assert!(
        detail.contains("http://www.smpte-ra.org/schemas/2067-3/2013#content-kind"),
        "{detail}"
    );
    assert!(detail.contains("Table 3 (§6.1.8)"), "{detail}");

    let m = message("/DeliveryNotChecked");
    assert_eq!(
        m.message,
        "Skipped the Asset Map, file name and folder checks: the package follows the 2013 \
         version of ST 2067-2, which has none."
    );
    let detail = m.detail.as_deref().unwrap_or_default();
    assert!(detail.contains("ASSETMAP.xml"), "{detail}");
    assert!(detail.contains("ST 429-9 Annex A"), "{detail}");
    assert!(detail.contains("VOLINDEX"), "{detail}");
    assert!(detail.contains("still checked (ST 429-8)"), "{detail}");

    let m = message("/EditionConflict");
    assert_eq!(
        m.message,
        "This CPL's namespace says ST 2067-2:2013 but its contents say ST 2067-2:2016; \
         checked against ST 2067-2:2013."
    );
    let detail = m.detail.as_deref().unwrap_or_default();
    assert!(detail.contains("ST 2067-21:2016"), "{detail}");
    assert!(
        detail.contains("`http://www.smpte-ra.org/schemas/2067-3/2013`"),
        "{detail}"
    );
    assert_eq!(
        m.suggestion.as_deref(),
        Some("If you know the edition, pin it (coreSpec / --core-spec).")
    );

    // Every notice, in every pin combination and on an ambiguous package.
    let mut ambiguous = package("MissingFilesAndAssetMapEntries");
    for cpl in ambiguous.composition_playlists.values_mut() {
        cpl.source_xml = None;
    }
    let reports = [
        report.clone(),
        pkg.validate(&ValidationOptions {
            core_spec: Some(CoreSpecTarget::St2067_2_2016),
            ..Default::default()
        }),
        pkg.validate(&ValidationOptions {
            core_spec: Some(CoreSpecTarget::St2067_2_2016),
            cpl_spec: Some(CplSpecTarget::St2067_3_2013),
            skip_disk_checks: true,
            ..Default::default()
        }),
        ambiguous.validate(&ValidationOptions::default()),
        package("IAB/CompleteIMP").validate(&ValidationOptions::default()),
    ];
    let mut seen = 0;
    for r in &reports {
        for i in all(r).into_iter().filter(|i| {
            [
                &imferno::EditionAssumed,
                &imferno::EditionConflict,
                &imferno::EditionPinned,
                &imferno::DeliveryNotChecked,
            ]
            .iter()
            .any(|rule| i.is(*rule))
        }) {
            seen += 1;
            let first = first_sentence(&i.message);
            assert!(first.len() <= 125, "{} chars: {first}", first.len());
            if let Some(id) = i.location.cpl_id {
                assert!(!first.contains(&id.to_string()), "{first}");
            }
            assert!(
                !i.full_text().contains(" http://"),
                "URIs are code: {}",
                i.full_text()
            );
        }
        let assumed: Vec<_> = all(r)
            .into_iter()
            .filter(|i| i.is(&imferno::EditionAssumed))
            .collect();
        for a in assumed {
            assert!(
                a.full_text().starts_with("Could not tell which "),
                "{}",
                a.full_text()
            );
        }
    }
    // At least the package, CPL and MXF notices of the reports above (8 since
    // MXF EditionPinned is reported only when a pin changes a file's editions).
    assert!(seen >= 8, "{seen}");
}

/// An empty AssetList is not reported under ST 429-9:2014 §11 for a 2013
/// package (ST 2067-2:2013 references no edition of ST 429-9); the package
/// is still reported, under ST 2067-2:2013 §7.1, because its Asset Map then
/// locates no Packing List. Checked as 2016 it gets the §11 finding.
#[test]
fn empty_asset_list_of_a_2013_package_is_reported_under_2067_2() {
    let mut pkg = package("NYCbCrLT_3840x2160x23.98x10min");
    pkg.asset_map.asset_list.assets.clear();
    let opts = |core| ValidationOptions {
        core_spec: Some(core),
        skip_disk_checks: true,
        ..Default::default()
    };
    let report = pkg.validate(&opts(CoreSpecTarget::St2067_2_2013));
    let issues = all(&report);
    assert!(
        !issues.iter().any(|i| i.spec == imferno_core::Spec::St429_9),
        "{report}"
    );
    assert!(
        issues
            .iter()
            .any(|i| i.code == "ST2067-2:2013:7.1/NoPackingList"),
        "{report}"
    );
    let report = pkg.validate(&opts(CoreSpecTarget::St2067_2_2016));
    assert!(
        all(&report)
            .iter()
            .any(|i| i.code == "ST429-9:2014:11/AssetListEmpty"),
        "{report}"
    );
}

// ── ApplicationCplMismatch: an Application whose CPL format is not the CPL's ──

use imferno_core::catalogue::st2067_2::ApplicationCplMismatch;

fn multiple_values_cpl() -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/ApplicationIdentification/CPL-multiple-values-supported.xml"),
    )
    .unwrap()
}

/// That CPL (2013 namespaces) with `app_ids` as its ApplicationIdentification,
/// moved to the 2016 namespaces when `ns2016`.
fn cpl_listing(app_ids: &str, ns2016: bool) -> String {
    let xml = multiple_values_cpl().replace(
        "http://www.smpte-ra.org/schemas/2067-20/2016 http://www.smpte-ra.org/schemas/2067-21/2016",
        app_ids,
    );
    assert!(xml.contains(app_ids));
    if ns2016 {
        xml.replace("2067-3/2013", "2067-3/2016")
            .replace("2067-2/2013", "2067-2/2016")
    } else {
        xml
    }
}

/// The ApplicationCplMismatch findings of a CPL, as (message, code, severity).
fn mismatches(xml: &str) -> Vec<(String, String, imferno_core::Severity)> {
    let cpl = imferno_core::cpl::parse_cpl(xml).unwrap();
    imferno_core::validation::validate_cpl(&cpl)
        .into_iter()
        .filter(|i| i.is(&ApplicationCplMismatch))
        .map(|i| (i.message, i.code, i.severity))
        .collect()
}

const APP2E_2014: &str = "http://www.smpte-ra.org/schemas/2067-21/2014";
const APP2E_2016: &str = "http://www.smpte-ra.org/schemas/2067-21/2016";
const APP2_2013: &str = "http://www.smpte-ra.org/schemas/2067-20/2013";
const APP2_2016: &str = "http://www.smpte-ra.org/schemas/2067-20/2016";

/// The test-data CPL lists App #2 2016 and App #2E 2016 in the 2013
/// namespace: one Warning per Application, against the CPL's own edition.
#[test]
fn application_cpl_mismatch_is_one_warning_per_application() {
    let found = mismatches(&multiple_values_cpl());
    let messages: Vec<&str> = found.iter().map(|(m, _, _)| m.as_str()).collect();
    assert_eq!(
        messages,
        [
            "This CPL claims App #2 2016 but uses the 2013 CPL format; App #2 2016 expects the \
             2016 format.",
            "This CPL claims App #2E 2016 but uses the 2013 CPL format; App #2E 2016 expects \
             the 2016 format.",
        ]
    );
    for (_, code, severity) in &found {
        assert_eq!(code, "ST2067-2:2013:6.1/ApplicationCplMismatch");
        assert_eq!(*severity, imferno_core::Severity::Warning);
    }
}

/// App #2 (ST 2067-20) alone takes the same path.
#[test]
fn application_cpl_mismatch_for_app2() {
    let found = mismatches(&cpl_listing(APP2_2016, false));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].0.starts_with("This CPL claims App #2 2016 "));
    assert!(mismatches(&cpl_listing(APP2_2013, false)).is_empty());
}

/// The reverse: a 2016-namespace CPL listing App #2E 2014 or App #2 2013
/// (both ST 2067-2:2013, which cites ST 2067-3:2013).
#[test]
fn application_cpl_mismatch_reverse_direction() {
    for (uri, short) in [(APP2E_2014, "App #2E 2014"), (APP2_2013, "App #2 2013")] {
        let found = mismatches(&cpl_listing(uri, true));
        assert_eq!(found.len(), 1, "{uri}: {found:#?}");
        assert_eq!(
            found[0].0,
            format!(
                "This CPL claims {short} but uses the 2016 CPL format; {short} expects the 2013 \
                 format."
            )
        );
        assert_eq!(found[0].2, imferno_core::Severity::Warning);
    }
    assert!(mismatches(&cpl_listing(APP2E_2016, true)).is_empty());
}

/// Mixed claims (App #2E 2014 and 2016): only the one the format does not
/// match is reported, in either namespace.
#[test]
fn application_cpl_mismatch_with_mixed_claims() {
    let both = format!("{APP2E_2014} {APP2E_2016}");
    let in_2013 = mismatches(&cpl_listing(&both, false));
    assert_eq!(in_2013.len(), 1, "{in_2013:#?}");
    assert!(in_2013[0].0.starts_with("This CPL claims App #2E 2016 "));
    let in_2016 = mismatches(&cpl_listing(&both, true));
    assert_eq!(in_2016.len(), 1, "{in_2016:#?}");
    assert!(in_2016[0].0.starts_with("This CPL claims App #2E 2014 "));
}

/// The CPL-level findings of ST 2067-2 and ST 2067-3 in `issues` are all of
/// `edition`.
fn cpl_findings_are_of(issues: &[&ValidationIssue], edition: &str) {
    for i in issues.iter().filter(|i| {
        i.location.cpl_id.is_some()
            && matches!(
                i.spec,
                imferno_core::Spec::St2067_2 | imferno_core::Spec::St2067_3
            )
    }) {
        assert_eq!(i.edition, edition, "{}", i.code);
    }
}

/// MERIDIAN (2013 namespace, App #2E 2016): the Warning leads the warnings,
/// the CPL stays ST 2067-2:2013 / ST 2067-3:2013 with its EditionConflict,
/// and switching the rule off changes no edition and keeps that notice.
#[test]
fn application_cpl_mismatch_does_not_change_the_cpl_edition() {
    let pkg = package("MERIDIAN_161006");
    for off in [false, true] {
        let mut options = ValidationOptions {
            skip_disk_checks: true,
            ..Default::default()
        };
        if off {
            options.rules.set_raw(
                "ST2067-2/ApplicationCplMismatch".into(),
                imferno_core::diagnostics::RuleSeverity::Off,
            );
        }
        let report = pkg.validate(&options);
        let issues = all(&report);
        let found: Vec<_> = issues
            .iter()
            .filter(|i| i.is(&ApplicationCplMismatch))
            .collect();
        if off {
            assert!(found.is_empty());
        } else {
            assert_eq!(found.len(), 1, "{issues:#?}");
            assert!(report.warnings[0].is(&ApplicationCplMismatch));
            assert_eq!(found[0].code, "ST2067-2:2013:6.1/ApplicationCplMismatch");
        }
        assert!(report.errors.iter().all(|i| !i.is(&ApplicationCplMismatch)));
        let conflict = issues
            .iter()
            .find(|i| i.is(&imferno::EditionConflict))
            .unwrap_or_else(|| panic!("off={off}: {issues:#?}"));
        assert!(
            conflict.message.starts_with(
                "This CPL's namespace says ST 2067-2:2013 but its contents say ST 2067-2:2016"
            ),
            "{}",
            conflict.message
        );
        cpl_findings_are_of(&issues, "2013");
    }
}

fn sol_levante() -> Imferno {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/content/public/samples/sol-levante");
    Imferno::parse(read_dir(&dir).unwrap()).expect("package parses")
}

/// Sol Levante: a 2016/PKL Packing List (ST 2067-2:2016 or 2020) and a
/// 2013-format CPL listing App #2E 2016 (ST 2067-2:2016). The package uses
/// ST 2067-2:2016, the one edition the Packing List and the Application
/// name, and says so (EditionConflict); the CPL stays ST 2067-2:2013.
#[test]
fn sol_levante_package_edition_names_the_conflict() {
    let pkg = sol_levante();
    let e = pkg.package_edition(&Default::default());
    assert_eq!(e.edition, St2067_2Edition::V2016, "{e:?}");
    assert!(e.determined);
    assert_eq!(e.assumed, None);
    let conflict = e.conflict.expect("conflict announced");
    assert!(
        conflict.starts_with(
            "The Packing List says ST 2067-2:2016 or 2020 but a CPL uses the 2013 CPL format; \
             checked against ST 2067-2:2016."
        ),
        "{conflict}"
    );
    for needle in [
        "`http://www.smpte-ra.org/schemas/2067-2/2016/PKL` is used by ST 2067-2:2016 and \
         ST 2067-2:2020",
        "uses the 2013 CPL format (namespace `http://www.smpte-ra.org/schemas/2067-3/2013`), \
         which follows ST 2067-2:2013",
        "lists an Application referencing ST 2067-2:2016 (App #2E 2016, ST 2067-21:2016)",
    ] {
        assert!(conflict.contains(needle), "{needle}: {conflict}");
    }
    assert!(!conflict.contains("is ST 2067-2:2016"), "{conflict}");

    let report = pkg.validate(&ValidationOptions::default());
    let issues = all(&report);
    assert!(report.warnings[0].is(&ApplicationCplMismatch));
    assert!(report.errors.iter().all(|i| !i.is(&ApplicationCplMismatch)));
    assert!(!issues.iter().any(|i| i.is(&imferno::EditionAssumed)));
    assert!(issues
        .iter()
        .any(|i| i.is(&imferno::EditionConflict) && i.location.cpl_id.is_none()));
    cpl_findings_are_of(&issues, "2013");
}
