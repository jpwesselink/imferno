//! Packages that span several volumes (`imferno_builder::volume_cases`):
//! one folder per volume, `vol1/`, `vol2/`, …, with the Track Files whole on
//! one volume or split into chunks across them.
//!
//! Given the folder that holds every volume, imferno reads them as one
//! package: the findings are exactly those the recipe expects, each as
//! often, and the package is fully validated (each joined Track File is
//! hashed and its MXF checked). Given volume 1 alone, it says once that the
//! other volumes were not given, reports no missing, short or wrong-hash
//! file for what is on them, and the package is not fully validated. The same holds through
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
fn volume_one_alone_says_the_others_were_not_given() {
    for (name, recipe, dir) in cases() {
        let count = recipe.volumes.as_ref().unwrap().count;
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
                notice.message.contains(&format!("spans {count} volumes"))
                    && notice.message.contains("only volume 1 was given"),
                "{}",
                notice.message
            );
        }
    }
}

/// Other folder names, in another order: a volume is its VOLINDEX Index,
/// not its folder. Volume `n` of `count` is renamed to the `n`th of
/// `names`.
#[test]
fn volumes_are_known_by_their_index_not_their_folder() {
    // Swapped names; other names, sorting in another order than the
    // Indexes.
    let renames: [&[&str]; 3] = [
        &["b", "a", "c"],
        &["disk-b", "disk-c", "disk-a"],
        &["disk-c", "disk-a", "disk-b"],
    ];
    for (name, recipe, dir) in cases() {
        let count = recipe.volumes.as_ref().unwrap().count as usize;
        for names in renames {
            let root = tempfile::tempdir().unwrap();
            for (n, to) in names.iter().take(count).enumerate() {
                copy_folder(
                    &dir.path().join(format!("vol{}", n + 1)),
                    &root.path().join(to),
                );
            }
            for (how, report) in [
                ("disk", validate(root.path())),
                ("random access", random_access(root.path())),
            ] {
                assert_eq!(
                    counts(&report),
                    expected(&recipe),
                    "case {name} ({how}) as {names:?}:\n{}",
                    describe(&report)
                );
                assert!(
                    report.is_fully_validated,
                    "case {name} ({how}) as {names:?}"
                );
            }
        }
    }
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
        let count = recipe.volumes.as_ref().unwrap().count;
        let vols: Vec<String> = (1..=count).map(|v| format!("vol{v}")).collect();
        assert!(a
            .iter()
            .all(|(n, _)| vols.iter().any(|v| n.starts_with(&format!("{v}/")))));
        assert!(a.iter().any(|(n, _)| n == "vol1/README.md"));
        for v in &vols {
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
        for v in &vols {
            assert_eq!(map("vol1"), map(v), "the same Asset Map on each volume");
        }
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

/// The case named `case` (`volumes/<name>`).
fn case_named(case: &str) -> (String, Recipe, tempfile::TempDir) {
    cases()
        .into_iter()
        .find(|(n, _, _)| n == case)
        .unwrap_or_else(|| panic!("no case {case}"))
}

/// The Track Files of the package on two volumes without a split are
/// each whole on one volume: no chunk file, the picture on volume 1, the
/// audio and timed text on volume 2, and only the Asset Map and the
/// Volume Index beside them there.
#[test]
fn the_package_without_a_split_has_every_file_whole() {
    let (_, _, dir) = case_named("volumes/app2v2013-two-volumes-no-split");
    let names = |v: &str| {
        let mut n: Vec<String> = std::fs::read_dir(dir.path().join(v))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        n.sort();
        n
    };
    let (vol1, vol2) = (names("vol1"), names("vol2"));
    for n in vol1.iter().chain(&vol2) {
        assert!(
            n.ends_with(".mxf") || n.ends_with(".xml") || n.ends_with(".md"),
            "{n}"
        );
    }
    assert_eq!(vol1.iter().filter(|n| n.ends_with(".mxf")).count(), 1);
    assert_eq!(vol2.iter().filter(|n| n.ends_with(".mxf")).count(), 2);
    assert_eq!(
        vol2.iter()
            .filter(|n| !n.ends_with(".mxf"))
            .collect::<Vec<_>>(),
        ["ASSETMAP.xml", "VOLINDEX.xml"]
    );
    let map = std::fs::read_to_string(dir.path().join("vol1/ASSETMAP.xml")).unwrap();
    assert_eq!(
        map.matches("<Chunk>").count(),
        map.matches("<Asset>").count()
    );
}

/// The package on three volumes: the picture in three chunks, one on each
/// volume, and given volume 1 and one other, read as one package, with
/// once that the third was not given, and not fully validated.
#[test]
fn the_package_on_three_volumes_is_read_from_all_three() {
    let (name, recipe, dir) = case_named("volumes/app2v2013-three-volumes");
    for (v, suffix) in [(1, "aa"), (2, "ab"), (3, "ac")] {
        let chunks = std::fs::read_dir(dir.path().join(format!("vol{v}")))
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(&format!(".mxf.{suffix}"))
            })
            .count();
        assert_eq!(chunks, 1, "chunk .{suffix} on volume {v}");
    }
    for left_out in [2, 3] {
        let root = tempfile::tempdir().unwrap();
        for v in (1..=3).filter(|v| *v != left_out) {
            copy_folder(
                &dir.path().join(format!("vol{v}")),
                &root.path().join(format!("vol{v}")),
            );
        }
        for (how, report) in [
            ("disk", validate(root.path())),
            ("random access", random_access(root.path())),
        ] {
            // Two volumes read as one package, and once that the third
            // was not given.
            let mut want = expected(&recipe);
            want.insert((NOT_GIVEN.to_string(), "Info".to_string()), 1);
            assert_eq!(
                counts(&report),
                want,
                "case {name} ({how}) without volume {left_out}:\n{}",
                describe(&report)
            );
            assert!(!report.is_fully_validated, "case {name} ({how})");
            let notice = all(&report)
                .into_iter()
                .find(|i| i.code == NOT_GIVEN)
                .unwrap();
            assert!(
                notice.message.contains(&format!(
                    "spans 3 volumes, but only volumes 1 and {} were given",
                    5 - left_out
                )),
                "{}",
                notice.message
            );
        }
    }
}

/// One volume under ST 429-9:2014 (ST 2067-2:2016 and 2020): every Chunk
/// gives VolumeIndex 1, Offset 0 and the Length of the asset, which §7.2 to
/// §7.4 allow ("absent, or equal to"). The base packages, built so, give no
/// Warning or Error, and the same findings as with the three left out.
#[test]
fn one_volume_with_the_optional_chunk_fields_is_clean() {
    for (preset, seed) in [("app2v2016-base", 2), ("app2e2020-base", 5)] {
        let recipe = Recipe::preset(preset, seed).unwrap();
        let dir = tempfile::tempdir().unwrap();
        Imp::from_recipe(&recipe)
            .unwrap()
            .write_to_dir(dir.path())
            .unwrap();
        let map_path = dir.path().join("ASSETMAP.xml");
        let map = std::fs::read_to_string(&map_path).unwrap();
        assert!(map.contains("<VolumeCount>1</VolumeCount>"));
        // Each Chunk: its Path, VolumeIndex 1, Offset 0, the file's size.
        let chunks: Vec<&str> = map.split("<Chunk>").skip(1).collect();
        assert_eq!(
            chunks.len(),
            map.matches("<Asset>").count(),
            "{preset}: one chunk per asset"
        );
        for c in &chunks {
            let field = |f: &str| {
                let at = c.find(&format!("<{f}>")).unwrap() + f.len() + 2;
                c[at..at + c[at..].find('<').unwrap()].to_string()
            };
            let size = std::fs::metadata(dir.path().join(field("Path")))
                .unwrap()
                .len();
            assert_eq!(field("VolumeIndex"), "1", "{preset}");
            assert_eq!(field("Offset"), "0", "{preset}");
            assert_eq!(field("Length"), size.to_string(), "{preset}");
        }
        let with = validate(dir.path());
        let with_ra = random_access(dir.path());
        assert!(
            all(&with)
                .iter()
                .all(|i| matches!(i.severity, Severity::Info)),
            "{preset}:\n{}",
            describe(&with)
        );
        assert!(with.is_fully_validated, "{preset}");
        assert_eq!(counts(&with), counts(&with_ra), "{preset}");
        assert!(with_ra.is_fully_validated, "{preset}");
        // The three fields left out.
        let bare: String = map
            .lines()
            .filter(|l| {
                let t = l.trim_start();
                !(t.starts_with("<VolumeIndex>")
                    || t.starts_with("<Offset>")
                    || t.starts_with("<Length>"))
            })
            .map(|l| format!("{l}\n"))
            .collect();
        std::fs::write(&map_path, bare).unwrap();
        let without = validate(dir.path());
        assert_eq!(counts(&with), counts(&without), "{preset}");
        assert!(without.is_fully_validated, "{preset}");
    }
}
