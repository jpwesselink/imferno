//! Version files written with their original version
//! (`imferno_builder::supplemental_cases`): two packages, `ov/` and `vf/`,
//! the version file's CPL playing Track Files of both.
//!
//! The version file validated with its original (`imferno validate vf
//! --with ov`) gives exactly the findings its recipe expects, each as
//! often, and is fully validated. That holds through random access to the
//! files too, as the browser reads a dropped folder. Validated alone, it
//! says which Track Files of its CPL are not in it, and is not fully
//! validated; a Track File its Packing List lists but its Asset Map does
//! not is named as not checked too, never skipped. The original validated
//! alone breaks no rule but where the recipe changed one of its own files.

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

/// `vf/` validated with `ov/` (`with_original`) or alone. The original by
/// its canonical path, as the package files read by random access are
/// keyed: its files are then read that way too.
fn options(root: &Path, with_original: bool) -> ValidationOptions {
    ValidationOptions {
        dependencies: if with_original {
            vec![Arc::new(parse(
                &root.canonicalize().unwrap().join(ORIGINAL_DIR),
            ))]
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
/// plays and does not list as not in the package (picture and audio, or
/// the audio alone when its Packing List lists the picture or it carries
/// a copy of it), and in its
/// notices every Track File of the original as not checked, the one its
/// Packing List lists too; it is not fully validated. The rule its recipe
/// breaks in the version file's own documents is still reported; the
/// rules that need the original's files are not.
#[test]
fn alone_the_version_file_says_what_it_could_not_check() {
    for (name, recipe, dir) in cases() {
        let report = validate(dir.path(), false);
        let named: Vec<String> = all(&report)
            .into_iter()
            .filter(|i| i.code == NOT_VALIDATED)
            .flat_map(|i| i.detail.clone())
            .collect();
        let sup = recipe.supplemental.as_ref().unwrap();
        for role in ["picture", "audio"] {
            if sup.copies.iter().any(|c| c == role) {
                continue;
            }
            let id = track_file_id(dir.path(), role);
            assert!(
                named.iter().any(|d| d.contains(&id)),
                "case {name}: {role} {id} not named as not checked:\n{}",
                describe(&report)
            );
        }
        let not_in: Vec<&ValidationIssue> = all(&report)
            .into_iter()
            .filter(|i| i.code.ends_with("/TrackFileNotInPackage"))
            .collect();
        let listed = sup.lists.len();
        assert_eq!(
            not_in.len(),
            2 - listed - sup.copies.len(),
            "case {name}:\n{}",
            describe(&report)
        );
        assert_eq!(
            all(&report)
                .iter()
                .filter(|i| i.code == NOT_VALIDATED)
                .count(),
            1 + usize::from(listed > 0),
            "case {name}:\n{}",
            describe(&report)
        );
        assert!(!report.is_fully_validated, "case {name}");
        let shown = |code: &str| all(&report).iter().any(|i| i.code == code);
        if recipe.name == "mca-sub-descriptors" {
            assert!(
                shown("ST2067-2:2020:5.3.6.2/MCASubDescriptors"),
                "case {name}:\n{}",
                describe(&report)
            );
            assert!(
                !shown("ST2067-2:2020:6.8/EssenceDescriptorDiffersFromTrackFile"),
                "case {name}:\n{}",
                describe(&report)
            );
        } else if let Some(c) = rule_code(&recipe) {
            assert!(!shown(&c), "case {name}:\n{}", describe(&report));
        }
    }
}

/// The Asset Id of the original's Track File of `role` (its file name in
/// `ov/` is `<role>_<id>.mxf`).
fn track_file_id(root: &Path, role: &str) -> String {
    std::fs::read_dir(root.join(ORIGINAL_DIR))
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .find_map(|n| {
            n.strip_prefix(&format!("{role}_"))?
                .strip_suffix(".mxf")
                .map(str::to_string)
        })
        .unwrap_or_else(|| panic!("no {role} Track File in ov/"))
}

/// A version file whose Packing List lists the original's picture, which
/// its Asset Map does not: validated with the original, the picture is
/// read from there (a picture whose Package UID differs from its Id is
/// then reported against the version file's CPL); alone, it is named as
/// not checked and the version file is not fully validated.
#[test]
fn a_listed_track_file_is_read_from_the_original_or_named() {
    let text = format!(
        "{}\n[[mutation]]\ntarget = \"trackfile/picture/item/SourcePackage/PackageID\"\nvalue = \"patch:31:ff\"\n\n[[mutation]]\ntarget = \"trackfile/picture/item/EssenceData/LinkedPackageID\"\nvalue = \"patch:31:ff\"\n\n[[mutation]]\ntarget = \"trackfile/picture/item/SourceClip#0/SourcePackageID\"\nvalue = \"patch:31:ff\"\n",
        imferno_builder::supplemental_cases::APP2_2013.replace(
            "track_files = [\"timed-text\"]\n",
            "track_files = [\"timed-text\"]\nlists = [\"picture\"]\n",
        )
    );
    let recipe = Recipe::from_toml(&text).unwrap();
    assert_eq!(recipe.supplemental.as_ref().unwrap().lists, ["picture"]);
    let dir = tempfile::tempdir().unwrap();
    Imp::from_recipe(&recipe)
        .unwrap()
        .write_to_dir(dir.path())
        .unwrap();
    let picture = track_file_id(dir.path(), "picture");
    let mismatch = "ST2067-2:2013:6.5/TrackFileIdPackageUidMismatch";

    for (how, report) in [
        ("disk", validate(dir.path(), true)),
        ("random access", random_access(dir.path(), true)),
    ] {
        assert_eq!(
            all(&report).iter().filter(|i| i.code == mismatch).count(),
            1,
            "with the original ({how}):\n{}",
            describe(&report)
        );
        assert!(
            !all(&report).iter().any(|i| i.code == NOT_VALIDATED),
            "with the original ({how}):\n{}",
            describe(&report)
        );
        assert!(report.is_fully_validated, "with the original ({how})");
    }

    let alone = validate(dir.path(), false);
    assert!(
        !all(&alone).iter().any(|i| i.code == mismatch),
        "alone:\n{}",
        describe(&alone)
    );
    assert!(
        all(&alone).iter().any(|i| i.code == NOT_VALIDATED
            && i.detail.as_deref().is_some_and(|d| d.contains(&picture))
            && i.message.contains("Packing List")),
        "alone:\n{}",
        describe(&alone)
    );
    assert!(!alone.is_fully_validated, "alone");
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
                "ST2067-2:2020:6.5/TrackFileIdPackageUidMismatch".into(),
                "ST2067-2:2020:7.3.1/AssetIdPackageUidMismatch".into(),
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

/// A version file whose CPL plays the original's timed text Track File,
/// whose document runs past the Resource: validated with the original,
/// the document's end is read from there and §6.3.3 is reported against
/// the version file's CPL.
#[test]
fn the_originals_timed_text_is_checked_for_its_duration() {
    let text = r#"format = 10
name = "timed-text-from-the-original"
seed = 43
description = "x"
expect = "ST2067-2:2020:6.3.3/TimedTextResourceDurationShort Error"

[[track_file]]
role = "picture"
kind = "picture"

[[track_file]]
role = "audio"
kind = "audio"

[[track_file]]
role = "timed-text"
kind = "timed-text"

[[track_file]]
role = "audio-vf"
kind = "audio"

[[cpl]]
app = "app2e2020"
track_files = ["picture", "audio", "timed-text"]

[[cpl]]
app = "app2e2020"
track_files = ["picture", "audio-vf", "timed-text"]

[supplemental]
cpls = [1]
track_files = ["audio-vf"]

[[mutation]]
target = "trackfile/timed-text/essence"
value = 'replace:end="3f"=>end="30f"'
"#;
    let recipe = Recipe::from_toml(text).unwrap();
    let dir = tempfile::tempdir().unwrap();
    Imp::from_recipe(&recipe)
        .unwrap()
        .write_to_dir(dir.path())
        .unwrap();
    let short = "ST2067-2:2020:6.3.3/TimedTextResourceDurationShort";
    for (how, report) in [
        ("disk", validate(dir.path(), true)),
        ("random access", random_access(dir.path(), true)),
    ] {
        assert_eq!(
            counts(&report),
            expected(&recipe),
            "with the original ({how}):\n{}",
            describe(&report)
        );
        assert!(report.is_fully_validated, "with the original ({how})");
    }
    let alone = validate(dir.path(), false);
    assert!(
        !all(&alone).iter().any(|i| i.code == short),
        "alone:\n{}",
        describe(&alone)
    );
    assert!(!alone.is_fully_validated, "alone");
}

/// The original's Track Files read past their read limits (by random
/// access) give no findings from the incomplete read: they are named as
/// not checked, as this package's own files are, and the version file is
/// not fully validated.
#[test]
fn the_originals_files_past_their_read_limits_are_named() {
    use imferno_core::storage::package_files::ReadLimits;
    let recipe =
        Recipe::from_toml(imferno_builder::supplemental_cases::TRACK_FILE_ID_PACKAGE_UID_MISMATCH)
            .unwrap();
    let dir = tempfile::tempdir().unwrap();
    Imp::from_recipe(&recipe)
        .unwrap()
        .write_to_dir(dir.path())
        .unwrap();
    let picture = track_file_id(dir.path(), "picture");
    let root = dir.path().canonicalize().unwrap();
    let files = corpus_tests::random_access::package_files_limited(
        &root,
        ReadLimits {
            bytes: 1024,
            reads: 100,
        },
    );
    let (report, stats) = corpus_tests::random_access::validate_with_files(
        &root.join(SUPPLEMENTAL_DIR),
        files,
        &options(dir.path(), true),
    );
    let report = report.expect("package parses");
    assert!(stats
        .iter()
        .any(|(p, s)| s.limited && p.starts_with(root.join(ORIGINAL_DIR))));
    assert!(
        !all(&report)
            .iter()
            .any(|i| i.code.ends_with("/TrackFileIdPackageUidMismatch")),
        "{}",
        describe(&report)
    );
    assert!(
        all(&report).iter().any(|i| i.code == NOT_VALIDATED
            && i.detail.as_deref().is_some_and(|d| d.contains(&picture))
            && i.message.contains("could not be read")),
        "{}",
        describe(&report)
    );
    assert!(!report.is_fully_validated);
}
