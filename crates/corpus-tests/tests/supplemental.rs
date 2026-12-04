//! Version files written with their original version
//! (`imferno_builder::supplemental_cases`): two packages, `ov/` and `vf/`,
//! the version file's CPL playing Track Files of both.
//!
//! The version file validated with its original (`imferno validate vf
//! --with ov`) gives exactly the findings its recipe expects, each as
//! often, and is fully validated. That holds through random access to the
//! files too, as the browser reads a dropped folder. Validated alone, it
//! says which Track Files of its CPL are not in it, and is not fully
//! validated. The original validated alone breaks no rule but where the
//! recipe changed one of its own files.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use imferno_builder::imp::{ORIGINAL_DIR, SUPPLEMENTAL_DIR};
use imferno_builder::readme::Expect;
use imferno_builder::supplemental_cases::{rule_code, SUPPLEMENTAL_CASES};
use imferno_builder::{Imp, Recipe};
use imferno_core::package::{read_dir, Imferno, ValidationOptions};
use imferno_core::{ValidationIssue, ValidationReport};

const ESSENCE_TRACE: &str = "IMFERNO:Mxf/EssenceContainersDetected";
const NOT_VALIDATED: &str = "IMFERNO:Package/SupplementalTrackFilesNotValidated";

fn all(report: &ValidationReport) -> Vec<&ValidationIssue> {
    report
        .critical
        .iter()
        .chain(&report.errors)
        .chain(&report.warnings)
        .chain(&report.info)
        .collect()
}

/// Each code with its severity and count, the essence container trace
/// (one per Track File read) left out.
fn counts(report: &ValidationReport) -> BTreeMap<(String, String), usize> {
    let mut m = BTreeMap::new();
    for i in all(report).into_iter().filter(|i| i.code != ESSENCE_TRACE) {
        *m.entry((i.code.clone(), format!("{:?}", i.severity)))
            .or_insert(0) += 1;
    }
    m
}

fn describe(report: &ValidationReport) -> String {
    all(report)
        .iter()
        .map(|i| format!("{:?} {} — {}", i.severity, i.code, i.message))
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse(dir: &Path) -> Imferno {
    Imferno::parse(read_dir(dir).expect("read package")).expect("package parses")
}

/// `vf/` validated with `ov/` (`with_original`) or alone.
fn options(root: &Path, with_original: bool) -> ValidationOptions {
    ValidationOptions {
        dependencies: if with_original {
            vec![Arc::new(parse(&root.join(ORIGINAL_DIR)))]
        } else {
            Vec::new()
        },
        ..Default::default()
    }
}

fn validate(root: &Path, with_original: bool) -> ValidationReport {
    parse(&root.join(SUPPLEMENTAL_DIR)).validate(&options(root, with_original))
}

/// Through random access to the files of both packages.
fn random_access(root: &Path, with_original: bool) -> ValidationReport {
    let vf = root.join(SUPPLEMENTAL_DIR);
    corpus_tests::random_access::validate_with_files(
        &vf,
        corpus_tests::random_access::package_files(&root.canonicalize().unwrap()),
        &options(root, with_original),
    )
    .0
    .expect("package parses")
}

/// The findings a case's recipe expects, each as often as it lists them.
fn expected(recipe: &Recipe) -> BTreeMap<(String, String), usize> {
    let text = recipe.expect.as_deref().expect("a case states its outcome");
    match Expect::parse(text).expect("expect parses") {
        Expect::Valid => BTreeMap::new(),
        Expect::Finding { code, severity } => BTreeMap::from([((code, severity), 1)]),
        Expect::Findings(all) => {
            let mut m = BTreeMap::new();
            for f in all {
                *m.entry(f).or_insert(0) += 1;
            }
            m
        }
    }
}

fn cases() -> Vec<(String, Recipe, tempfile::TempDir)> {
    SUPPLEMENTAL_CASES
        .iter()
        .map(|text| {
            let recipe = Recipe::from_toml(text).expect("supplemental case parses");
            let name = recipe.case_name().unwrap();
            let dir = tempfile::tempdir().expect("tempdir");
            Imp::from_recipe(&recipe)
                .unwrap()
                .write_to_dir(dir.path())
                .unwrap();
            (name, recipe, dir)
        })
        .collect()
}

#[test]
fn with_the_original_exactly_the_expected_findings() {
    for (name, recipe, dir) in cases() {
        for (how, report) in [
            ("disk", validate(dir.path(), true)),
            ("random access", random_access(dir.path(), true)),
        ] {
            assert_eq!(
                counts(&report),
                expected(&recipe),
                "case {name} ({how}):\n{}",
                describe(&report)
            );
            assert!(report.is_fully_validated, "case {name} ({how})");
        }
    }
}

/// Alone, the version file names the Track Files of the original its CPL
/// plays and does not list (picture and audio, or the audio alone when
/// its Packing List lists the picture), and is not fully validated. The
/// rule its recipe breaks in the version file's own documents is still
/// reported; the rule that needs the original's files is not.
#[test]
fn alone_the_version_file_says_what_it_could_not_check() {
    for (name, recipe, dir) in cases() {
        let report = validate(dir.path(), false);
        let not_in: Vec<&ValidationIssue> = all(&report)
            .into_iter()
            .filter(|i| i.code.ends_with("/TrackFileNotInPackage"))
            .collect();
        let listed = recipe.supplemental.as_ref().unwrap().lists.len();
        assert_eq!(
            not_in.len(),
            2 - listed,
            "case {name}:\n{}",
            describe(&report)
        );
        assert_eq!(
            all(&report)
                .iter()
                .filter(|i| i.code == NOT_VALIDATED)
                .count(),
            1,
            "case {name}:\n{}",
            describe(&report)
        );
        assert!(!report.is_fully_validated, "case {name}");
        let shown = |code: &str| all(&report).iter().any(|i| i.code == code);
        match rule_code(&recipe).as_deref() {
            Some(c @ "ST2067-2:2020:5.3.6.2/MCASubDescriptors") => assert!(shown(c), "{name}"),
            Some(c) => assert!(!shown(c), "case {name}:\n{}", describe(&report)),
            None => {}
        }
    }
}

/// The original alone breaks no rule, but for the Package UID of its
/// picture, which the recipe changed.
#[test]
fn the_original_alone() {
    for (name, recipe, dir) in cases() {
        let report = parse(&dir.path().join(ORIGINAL_DIR)).validate(&ValidationOptions::default());
        let rules: Vec<String> = all(&report)
            .iter()
            .filter(|i| !i.code.starts_with("IMFERNO:"))
            .map(|i| i.code.clone())
            .collect();
        let want: Vec<String> = if recipe.name == "track-file-id-package-uid-mismatch" {
            vec![
                "ST2067-2:2020:7.3.1/AssetIdPackageUidMismatch".into(),
                "ST2067-2:2020:6.5/TrackFileIdPackageUidMismatch".into(),
            ]
        } else {
            Vec::new()
        };
        assert_eq!(rules, want, "case {name}:\n{}", describe(&report));
        assert!(report.is_fully_validated, "case {name}");
    }
}

/// The same recipe gives the same bytes, file by file.
#[test]
fn supplemental_cases_build_the_same_bytes() {
    for text in SUPPLEMENTAL_CASES {
        let recipe = Recipe::from_toml(text).unwrap();
        let a = Imp::from_recipe(&recipe).unwrap().write_to_memory();
        let b = Imp::from_recipe(&recipe).unwrap().write_to_memory();
        assert_eq!(a, b, "{}", recipe.name);
    }
}
