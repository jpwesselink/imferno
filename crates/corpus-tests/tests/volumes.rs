//! Packages that span two volumes (`imferno_builder::volume_cases`): one
//! folder per volume, `vol1/` and `vol2/`, the picture split into two
//! chunks across them.
//!
//! Given the folder that holds both volumes, imferno reads them as one
//! package: the findings are exactly those the recipe expects, each once,
//! and the package is fully validated (the joined picture is hashed and
//! its MXF checked). Given volume 1 alone, it says once that volume 2 was
//! not given, reports no missing, short or wrong-hash file for the chunk on
//! it, and the package is not fully validated. The same holds through
//! random access to the files, as the browser reads a dropped folder.

use std::collections::BTreeMap;
use std::path::Path;

use imferno_builder::readme::Expect;
use imferno_builder::volume_cases::VOLUME_CASES;
use imferno_builder::{Imp, Recipe};
use imferno_core::package::{read_dir, Imferno, ValidationOptions};
use imferno_core::{Severity, ValidationIssue, ValidationReport};

const ESSENCE_TRACE: &str = "IMFERNO:Mxf/EssenceContainersDetected";
const NOT_GIVEN: &str = "IMFERNO:Package/VolumesNotGiven";
const MULTI: &str = "IMFERNO:Package/MultiVolumePackage";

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

fn validate(dir: &Path) -> ValidationReport {
    Imferno::parse(read_dir(dir).expect("read package"))
        .expect("package parses")
        .validate(&ValidationOptions::default())
}

fn random_access(dir: &Path) -> ValidationReport {
    corpus_tests::random_access::validate_random_access(dir, &ValidationOptions::default())
        .0
        .expect("package parses")
}

/// The findings a case's recipe expects, each once.
fn expected(recipe: &Recipe) -> BTreeMap<(String, String), usize> {
    match Expect::parse(
        recipe
            .expect
            .as_deref()
            .expect("a volume case states its outcome"),
    )
    .expect("expect parses")
    {
        Expect::Valid => BTreeMap::new(),
        Expect::Finding { code, severity } => BTreeMap::from([((code, severity), 1)]),
        Expect::Findings(all) => all.into_iter().map(|f| (f, 1)).collect(),
    }
}

fn cases() -> Vec<(String, Recipe, tempfile::TempDir)> {
    VOLUME_CASES
        .iter()
        .map(|text| {
            let recipe = Recipe::from_toml(text).expect("volume case parses");
            let id = recipe.id().unwrap();
            let dir = tempfile::tempdir().expect("tempdir");
            Imp::from_recipe(&recipe)
                .unwrap()
                .write_to_dir(dir.path())
                .unwrap();
            (id, recipe, dir)
        })
        .collect()
}

#[test]
fn both_volumes_give_exactly_the_expected_findings() {
    for (id, recipe, dir) in cases() {
        for (how, report) in [
            ("disk", validate(dir.path())),
            ("random access", random_access(dir.path())),
        ] {
            assert_eq!(
                counts(&report),
                expected(&recipe),
                "case {id} ({how}):\n{}",
                describe(&report)
            );
            assert!(report.is_fully_validated, "case {id} ({how})");
        }
    }
}

#[test]
fn volume_one_alone_says_volume_two_was_not_given() {
    for (id, recipe, dir) in cases() {
        let vol1 = dir.path().join("vol1");
        for (how, report) in [
            ("disk", validate(&vol1)),
            ("random access", random_access(&vol1)),
        ] {
            // What both volumes give, but the notice that both were read:
            // instead, once, that volume 2 was not.
            let mut want = expected(&recipe);
            want.remove(&(MULTI.to_string(), "Info".to_string()));
            want.insert((NOT_GIVEN.to_string(), "Info".to_string()), 1);
            assert_eq!(
                counts(&report),
                want,
                "case {id} ({how}), volume 1 alone:\n{}",
                describe(&report)
            );
            assert!(!report.is_fully_validated, "case {id} ({how})");
            let notice = all(&report)
                .into_iter()
                .find(|i| i.code == NOT_GIVEN)
                .unwrap();
            assert!(
                notice.message.contains("spans 2 volumes")
                    && notice.message.contains("only volume 1 was given"),
                "{}",
                notice.message
            );
        }
    }
}

/// Swapped folder names: a volume is its VOLINDEX Index, not its folder.
#[test]
fn volumes_are_known_by_their_index_not_their_folder() {
    let (id, recipe, dir) = cases().pop().expect("a case");
    let root = dir.path();
    std::fs::rename(root.join("vol1"), root.join("b")).unwrap();
    std::fs::rename(root.join("vol2"), root.join("a")).unwrap();
    let report = validate(root);
    assert_eq!(
        counts(&report),
        expected(&recipe),
        "case {id}:\n{}",
        describe(&report)
    );
    assert!(report.is_fully_validated);
}

/// The same recipe gives the same bytes, file by file.
#[test]
fn volume_cases_build_the_same_bytes() {
    for text in VOLUME_CASES {
        let recipe = Recipe::from_toml(text).unwrap();
        let a = Imp::from_recipe(&recipe).unwrap().write_to_memory();
        let b = Imp::from_recipe(&recipe).unwrap().write_to_memory();
        assert_eq!(a, b, "{}", recipe.name);
        // One folder per volume; the README on volume 1.
        assert!(a
            .iter()
            .all(|(n, _)| n.starts_with("vol1/") || n.starts_with("vol2/")));
        assert!(a.iter().any(|(n, _)| n == "vol1/README.md"));
        for v in ["vol1", "vol2"] {
            assert!(a.iter().any(|(n, _)| *n == format!("{v}/ASSETMAP.xml")));
            assert!(a.iter().any(|(n, _)| *n == format!("{v}/VOLINDEX.xml")));
        }
        let map = |v: &str| {
            a.iter()
                .find(|(n, _)| *n == format!("{v}/ASSETMAP.xml"))
                .unwrap()
                .1
                .clone()
        };
        assert_eq!(
            map("vol1"),
            map("vol2"),
            "the same Asset Map on each volume"
        );
    }
}

/// No Error in the 2013 package: nothing in ST 2067-2:2013 refers to
/// ST 429-9.
#[test]
fn the_2013_package_has_no_error() {
    for (id, recipe, dir) in cases() {
        if !recipe.name.starts_with("app2v2013") {
            continue;
        }
        let report = validate(dir.path());
        assert!(
            all(&report)
                .iter()
                .all(|i| !matches!(i.severity, Severity::Error | Severity::Critical)),
            "case {id}:\n{}",
            describe(&report)
        );
    }
}
