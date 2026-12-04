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

/// The findings a case's recipe expects, each as often as it lists them.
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
        // A finding listed n times is expected n times.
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
    VOLUME_CASES
        .iter()
        .map(|text| {
            let recipe = Recipe::from_toml(text).expect("volume case parses");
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
fn both_volumes_give_exactly_the_expected_findings() {
    for (name, recipe, dir) in cases() {
        for (how, report) in [
            ("disk", validate(dir.path())),
            ("random access", random_access(dir.path())),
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

#[test]
fn volume_one_alone_says_volume_two_was_not_given() {
    for (name, recipe, dir) in cases() {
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
                "case {name} ({how}), volume 1 alone:\n{}",
                describe(&report)
            );
            assert!(!report.is_fully_validated, "case {name} ({how})");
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
    let (name, recipe, dir) = cases().pop().expect("a case");
    let root = dir.path();
    std::fs::rename(root.join("vol1"), root.join("b")).unwrap();
    std::fs::rename(root.join("vol2"), root.join("a")).unwrap();
    let report = validate(root);
    assert_eq!(
        counts(&report),
        expected(&recipe),
        "case {name}:\n{}",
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
    for (name, recipe, dir) in cases() {
        if !recipe.name.starts_with("app2v2013") {
            continue;
        }
        let report = validate(dir.path());
        assert!(
            all(&report)
                .iter()
                .all(|i| !matches!(i.severity, Severity::Error | Severity::Critical)),
            "case {name}:\n{}",
            describe(&report)
        );
    }
}

const INCONSISTENT: &str = "IMFERNO:Package/VolumeSetInconsistent";

/// The 2013 case (the audio on volume 2, the picture split over both).
fn case_2013() -> (String, Recipe, tempfile::TempDir) {
    cases()
        .into_iter()
        .find(|(_, r, _)| r.name.starts_with("app2v2013"))
        .expect("the 2013 case")
}

/// What volume 1 alone gives: the recipe's findings, but once that volume
/// 2 was not given instead of that both were read.
fn volume_one_alone(recipe: &Recipe) -> BTreeMap<(String, String), usize> {
    let mut want = expected(recipe);
    want.remove(&(MULTI.to_string(), "Info".to_string()));
    want.insert((NOT_GIVEN.to_string(), "Info".to_string()), 1);
    want
}

/// `want` with one VolumeSetInconsistent warning more.
fn and_inconsistent(
    mut want: BTreeMap<(String, String), usize>,
) -> BTreeMap<(String, String), usize> {
    *want
        .entry((INCONSISTENT.to_string(), "Warning".to_string()))
        .or_insert(0) += 1;
    want
}

/// The VolumeSetInconsistent findings of `report`.
fn inconsistencies(report: &ValidationReport) -> Vec<&ValidationIssue> {
    all(report)
        .into_iter()
        .filter(|i| i.code == INCONSISTENT)
        .collect()
}

/// `dir/from` copied to `dir/to`, files only.
fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_file() {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

/// Another package beside the volumes (an Asset Map of one volume, with
/// another Id): reported by name and not read, and the report is not
/// fully validated, with or without volume 2.
#[test]
fn another_package_beside_the_volumes_is_reported() {
    let (name, recipe, dir) = case_2013();
    let root = dir.path();
    copy_folder(&root.join("vol1"), &root.join("other"));
    let map = root.join("other/ASSETMAP.xml");
    let text = std::fs::read_to_string(&map).unwrap();
    let am_id_at = text.find("<Id>urn:uuid:").unwrap() + "<Id>urn:uuid:".len();
    let text = format!(
        "{}{}{}",
        &text[..am_id_at],
        "0c0c0c0c-0000-4000-8000-000000000001",
        &text[am_id_at + 36..]
    )
    .replacen(
        "<VolumeCount>2</VolumeCount>",
        "<VolumeCount>1</VolumeCount>",
        1,
    );
    std::fs::write(&map, text).unwrap();
    for (how, report) in [
        ("disk", validate(root)),
        ("random access", random_access(root)),
    ] {
        assert_eq!(
            counts(&report),
            and_inconsistent(expected(&recipe)),
            "case {name} ({how}):\n{}",
            describe(&report)
        );
        assert!(!report.is_fully_validated, "case {name} ({how})");
        let found = inconsistencies(&report);
        assert!(
            found[0].message.contains("'other'") && found[0].message.contains("another package"),
            "{}",
            found[0].message
        );
    }
    // Volume 1 and the other package: the set is still read from volume 1.
    std::fs::remove_dir_all(root.join("vol2")).unwrap();
    let report = validate(root);
    assert_eq!(
        counts(&report),
        and_inconsistent(volume_one_alone(&recipe)),
        "case {name}:\n{}",
        describe(&report)
    );
    assert!(!report.is_fully_validated);
}

/// Two folders that give the same Index: neither is read, that volume
/// counts as not given (no missing-file finding for what is on it), and
/// both folders are named.
#[test]
fn a_contested_index_reads_neither_folder() {
    let (name, recipe, dir) = case_2013();
    let root = dir.path();
    copy_folder(&root.join("vol2"), &root.join("vol3"));
    for (how, report) in [
        ("disk", validate(root)),
        ("random access", random_access(root)),
    ] {
        assert_eq!(
            counts(&report),
            and_inconsistent(volume_one_alone(&recipe)),
            "case {name} ({how}):\n{}",
            describe(&report)
        );
        assert!(!report.is_fully_validated);
        let found = inconsistencies(&report);
        assert!(
            found[0].message.contains("'vol2' and 'vol3'")
                && found[0].message.contains("neither was read"),
            "{}",
            found[0].message
        );
    }
}

/// A volume folder that is a symbolic link is not followed out of the
/// folder given: it is reported by name, and its volume counts as not
/// given.
#[cfg(unix)]
#[test]
fn a_linked_volume_folder_is_not_followed() {
    let (name, recipe, dir) = case_2013();
    let root = dir.path();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("vol2");
    std::fs::rename(root.join("vol2"), &target).unwrap();
    std::os::unix::fs::symlink(&target, root.join("vol2")).unwrap();
    let report = validate(root);
    assert_eq!(
        counts(&report),
        and_inconsistent(volume_one_alone(&recipe)),
        "case {name}:\n{}",
        describe(&report)
    );
    assert!(!report.is_fully_validated);
    let found = inconsistencies(&report);
    assert!(
        found[0].message.contains("'vol2'") && found[0].message.contains("symbolic link"),
        "{}",
        found[0].message
    );
    let outside_path = outside.path().canonicalize().unwrap();
    let outside_s = outside_path.to_string_lossy();
    assert!(
        all(&report)
            .iter()
            .all(|i| !format!("{i:?}").contains(outside_s.as_ref())),
        "nothing outside the folder given is named:\n{}",
        describe(&report)
    );
}
