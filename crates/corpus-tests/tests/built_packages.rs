//! Packages written by `imferno-builder`, validated end to end: each preset
//! gives no Error and is fully validated, and a recipe with one mutation
//! gives exactly the rule that mutation breaks.
//!
//! No package is read from disk: each is described by a recipe and named by
//! its case name (`presets/<preset>`, `mutations/<spec>-<edition>/<rule>`).
//! A failure names the case and the recipe, which is all it takes to
//! rebuild the package byte for byte.

use std::collections::BTreeSet;
use std::path::Path;

use imferno_builder::recipe::case_from_annotation;
use imferno_builder::{build_case, Imp, Recipe, TrackFile};
use imferno_core::package::{read_dir, Imferno, ValidationOptions};
use imferno_core::{Severity, ValidationIssue, ValidationReport};
use sha2::{Digest, Sha256};

/// Findings every builder package may have, and why they are expected.
const EXPECTED: &[(&str, &str)] = &[
    (
        "IMFERNO:Mxf/EssenceContainersDetected",
        "Info: lists the essence container of each Track File",
    ),
    (
        "IMFERNO:Package/DeliveryNotChecked",
        "Info, 2013 packages only: ST 2067-2:2013 defines no delivery rules",
    ),
];

/// Validate the package in `dir`. Every schema error of every package the
/// builder writes is a named rule of the schema's standard, never a
/// generic `XSD/*` one (see `corpus_tests::generic_schema_findings`).
fn validate_dir(dir: &Path) -> ValidationReport {
    let report = Imferno::parse(read_dir(dir).expect("read package"))
        .expect("package parses")
        .validate(&ValidationOptions::default());
    let generic = corpus_tests::generic_schema_findings(all(&report));
    assert!(
        generic.is_empty(),
        "{}: generic schema findings: {generic:#?}",
        dir.display()
    );
    report
}

fn validate(imp: &Imp) -> ValidationReport {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = package_dir(&tmp, imp);
    imp.write_to_dir(&dir).expect("write package");
    validate_dir(&dir)
}

/// Where to write `imp` in `tmp`: the folder it names (a
/// `package/folder_name` edit), else `tmp` itself.
fn package_dir(tmp: &tempfile::TempDir, imp: &Imp) -> std::path::PathBuf {
    imp.folder_name()
        .map_or_else(|| tmp.path().to_path_buf(), |f| tmp.path().join(f))
}

fn preset(name: &str, seed: u64) -> (String, Imp) {
    let recipe = Recipe::preset(name, seed).unwrap_or_else(|e| panic!("preset {name}: {e}"));
    let id = recipe.case_name().unwrap();
    let imp = Imp::from_recipe(&recipe).unwrap_or_else(|e| panic!("case {id}: {e}"));
    (format!("{id} (preset {name}, seed {seed})"), imp)
}

fn all(report: &ValidationReport) -> Vec<&ValidationIssue> {
    report
        .critical
        .iter()
        .chain(&report.errors)
        .chain(&report.warnings)
        .chain(&report.info)
        .collect()
}

fn codes(report: &ValidationReport) -> BTreeSet<String> {
    all(report).iter().map(|i| i.code.clone()).collect()
}

/// How many times each code is reported as a Critical, Error or Warning;
/// an Info trace (one per file read, such as EssenceContainersDetected)
/// counts once.
fn code_counts(report: &ValidationReport) -> std::collections::BTreeMap<String, usize> {
    let mut m = std::collections::BTreeMap::new();
    for i in all(report) {
        let n = m.entry(i.code.clone()).or_insert(0);
        if i.severity != Severity::Info || *n == 0 {
            *n += 1;
        }
    }
    m
}

fn describe(report: &ValidationReport) -> String {
    all(report)
        .iter()
        .map(|i| {
            format!(
                "{:?} {} — {} [{}]",
                i.severity,
                i.code,
                i.message,
                i.detail.as_deref().unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// No Error, fully validated, and nothing beyond [`EXPECTED`].
fn assert_clean(case: &str, report: &ValidationReport) {
    let unexpected = all(report).into_iter().any(|i| {
        matches!(i.severity, Severity::Error | Severity::Critical)
            || !EXPECTED.iter().any(|(c, _)| *c == i.code)
    });
    assert!(
        !unexpected && report.is_fully_validated,
        "case {case}: fully validated {}; findings:\n{}",
        report.is_fully_validated,
        describe(report)
    );
}

#[test]
fn presets_validate_without_errors() {
    for (name, seed) in imferno_builder::rule_cases::CLEAN_PRESETS {
        let (case, imp) = preset(name, *seed);
        assert_clean(&case, &validate(&imp));
    }
}

/// The showcase presets, of a real title card picture and audible PCM:
/// no Error, fully validated, nothing beyond [`EXPECTED`], as the other
/// presets.
#[test]
fn showcase_presets_validate_without_errors() {
    for (name, seed) in imferno_builder::rule_cases::SHOWCASE_PRESETS {
        let (case, imp) = preset(name, *seed);
        assert!(case.starts_with("showcase/"), "{case}");
        assert_clean(&case, &validate(&imp));
    }
}

/// The presets with an Output Profile List: no Error, and beyond
/// [`EXPECTED`] only what imferno says it did not check of the OPL.
#[test]
fn opl_presets_validate_without_errors() {
    const NOT_CHECKED: &[&str] = &[
        "IMFERNO:Package/OplNotFullyValidated",
        "XSD:NoSchema/NotValidated",
    ];
    for (name, seed) in imferno_builder::rule_cases::OPL_PRESETS {
        let (case, imp) = preset(name, *seed);
        let report = validate(&imp);
        let unexpected = all(&report).into_iter().any(|i| {
            matches!(i.severity, Severity::Error | Severity::Critical)
                || !(EXPECTED.iter().any(|(c, _)| *c == i.code)
                    || NOT_CHECKED.contains(&i.code.as_str()))
        });
        assert!(!unexpected, "case {case}; findings:\n{}", describe(&report));
    }
}

/// The presets with S-ADM or ADM audio, of Application #5, or with
/// ancillary data: no Error, and beyond [`EXPECTED`] only what imferno says
/// it did not check of the audio metadata, the ANC packets and the ACES
/// images.
#[test]
fn plugin_presets_validate_without_errors() {
    const NOT_CHECKED: &[&str] = &[
        "IMFERNO:Cpl/ExtensionSequenceNotValidated",
        "IMFERNO:Cpl/ApplicationNotFullyValidated",
    ];
    for (name, seed) in imferno_builder::rule_cases::PLUGIN_PRESETS {
        let (case, imp) = preset(name, *seed);
        let report = validate(&imp);
        let unexpected = all(&report).into_iter().any(|i| {
            matches!(i.severity, Severity::Error | Severity::Critical)
                || !(EXPECTED.iter().any(|(c, _)| *c == i.code)
                    || NOT_CHECKED.contains(&i.code.as_str()))
        });
        assert!(!unexpected, "case {case}; findings:\n{}", describe(&report));
    }
}

/// The presets with an encrypted Track File: no Error, beyond [`EXPECTED`]
/// only the notice that the encrypted essence was not checked, naming
/// that one Track File, and not fully validated.
#[test]
fn encrypted_presets_validate_without_errors_and_not_fully() {
    const NOT_CHECKED: &str = "IMFERNO:Package/EncryptedEssenceNotChecked";
    for (name, seed) in imferno_builder::rule_cases::ENCRYPTED_PRESETS {
        let (case, imp) = preset(name, *seed);
        let report = validate(&imp);
        let unexpected = all(&report).into_iter().any(|i| {
            matches!(i.severity, Severity::Error | Severity::Critical)
                || !(EXPECTED.iter().any(|(c, _)| *c == i.code) || i.code == NOT_CHECKED)
        });
        assert!(!unexpected, "case {case}; findings:\n{}", describe(&report));
        let notices: Vec<_> = all(&report)
            .into_iter()
            .filter(|i| i.code == NOT_CHECKED)
            .collect();
        assert_eq!(notices.len(), 1, "case {case}");
        assert!(
            notices[0]
                .message
                .ends_with(" is encrypted; its content was not checked, which needs the key."),
            "case {case}: {}",
            notices[0].message
        );
        assert!(!report.is_fully_validated, "case {case}");
        assert!(report.is_compliant, "case {case}");
    }
}

/// A frame integrity picture (ST 2067-2 §5.2.4) is not encrypted: its
/// plaintext is readable, so the package stays fully validated.
#[test]
fn frame_integrity_preset_is_fully_validated() {
    let (name, seed) = imferno_builder::rule_cases::APP2E_2020_INTEGRITY;
    let (case, imp) = preset(name, seed);
    let report = validate(&imp);
    assert!(
        !codes(&report).contains("IMFERNO:Package/EncryptedEssenceNotChecked"),
        "case {case}; findings:\n{}",
        describe(&report)
    );
    assert!(report.is_fully_validated, "case {case}");
}

/// A codestream past what imferno reads (more than 4096 tile-parts) is
/// not checked: only the CodestreamNotChecked notice is added to the base
/// preset, which clears is_fully_validated, and no codestream rule fires.
#[test]
fn a_codestream_imferno_does_not_read_is_named() {
    use imferno_builder::recipe::MutationSpec;
    let (name, seed) = imferno_builder::rule_cases::APP2E_2023_HT;
    let (base, imp) = preset(name, seed);
    let before = codes(&validate(&imp));
    let mut recipe = Recipe::preset(name, seed).unwrap();
    recipe.mutations.push(MutationSpec {
        target: "trackfile/picture/codestream/tile_parts".into(),
        value: "4097".into(),
    });
    let report = validate(&Imp::from_recipe(&recipe).unwrap());
    let after = codes(&report);
    let gained: Vec<_> = after.difference(&before).collect();
    let lost: Vec<_> = before.difference(&after).collect();
    assert_eq!(
        gained,
        ["IMFERNO:Mxf/CodestreamNotChecked"],
        "against {base}; findings:\n{}",
        describe(&report)
    );
    assert!(lost.is_empty(), "against {base}: lost {lost:?}");
    assert!(!report.is_fully_validated);
    assert!(report.is_compliant);
}

/// The presets with a Track File no CPL plays: no Error, fully validated,
/// and beyond [`EXPECTED`] only the notice that it is not used.
#[test]
fn unplayed_presets_validate_without_errors() {
    for (name, seed) in imferno_builder::rule_cases::UNPLAYED_PRESETS {
        let (case, imp) = preset(name, *seed);
        let report = validate(&imp);
        let unexpected = all(&report).into_iter().any(|i| {
            matches!(i.severity, Severity::Error | Severity::Critical)
                || !(EXPECTED.iter().any(|(c, _)| *c == i.code)
                    || i.code == "IMFERNO:Package/UnreferencedAsset")
        });
        assert!(
            !unexpected && report.is_fully_validated,
            "case {case}: fully validated {}; findings:\n{}",
            report.is_fully_validated,
            describe(&report)
        );
    }
}

/// The presets with an IAB Track File: no Error, fully validated, and
/// beyond [`EXPECTED`] only the two notices of every IAB package (see
/// `IAB_PRESETS`).
#[test]
fn iab_presets_validate_without_errors() {
    const IAB_NOTICES: &[&str] = &[
        "IMFERNO:Package/EditionAssumed",
        "ST2067-201:2026:5.10.2/IabChannelSubDescriptorRecommended",
    ];
    for (name, seed) in imferno_builder::rule_cases::IAB_PRESETS {
        let (case, imp) = preset(name, *seed);
        let report = validate(&imp);
        let unexpected = all(&report).into_iter().any(|i| {
            matches!(i.severity, Severity::Error | Severity::Critical)
                || !(EXPECTED.iter().any(|(c, _)| *c == i.code)
                    || IAB_NOTICES.contains(&i.code.as_str()))
        });
        assert!(
            !unexpected && report.is_fully_validated,
            "case {case}: fully validated {}; findings:\n{}",
            report.is_fully_validated,
            describe(&report)
        );
    }
}

#[test]
fn other_seeds_other_ids_still_no_errors() {
    for seed in [0u64, 42, u64::MAX] {
        let (case, imp) = preset("app2e2020-uhd-pcm51", seed);
        assert_clean(&case, &validate(&imp));
    }
    let (_, a) = preset("app2e2020-base", 1);
    let (_, b) = preset("app2e2020-base", 2);
    assert_ne!(a.cpl_id(), b.cpl_id());
    for (x, y) in a.track_files.iter().zip(&b.track_files) {
        assert_ne!(x.id, y.id, "{}", x.role);
    }
}

/// Two CPLs of different App #2E editions sharing one image Track File.
const TWO_EDITIONS: &str = r#"
format = 10
name = "app2e-two-editions"
seed = 7

[[track_file]]
role = "picture"
kind = "picture"
app = "app2e2023"

[[track_file]]
role = "audio"
kind = "audio"

[[track_file]]
role = "audio-51"
kind = "audio"
channels = 6

[[cpl]]
app = "app2e2023"
track_files = ["picture", "audio"]

[[cpl]]
app = "app2e2026"
track_files = ["picture", "audio-51"]
"#;

#[test]
fn two_cpls_of_two_editions_share_a_track_file() {
    let recipe = Recipe::from_toml(TWO_EDITIONS).unwrap();
    let id = recipe.case_name().unwrap();
    let imp = Imp::from_recipe(&recipe).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let written = imp.write_to_parent(dir.path()).unwrap();
    assert_eq!(written.cpl_ids.len(), 2);
    let report = validate_dir(&written.dir);
    assert_clean(&id, &report);
    let mxf = written
        .files
        .iter()
        .filter(|(n, _)| n.ends_with(".mxf"))
        .count();
    assert_eq!(mxf, 3, "the picture Track File is written once");
}

/// The SHA-256 of the names and contents of the files of `dir`.
fn tree_hash(dir: &Path) -> String {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    let mut h = Sha256::new();
    for n in names {
        h.update(n.as_encoded_bytes());
        h.update(std::fs::read(dir.join(&n)).unwrap());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn recipe_to_name_to_identical_bytes() {
    let recipes = tempfile::tempdir().unwrap();
    let recipe = Recipe::preset("app2e2020-uhd-b12-pcm51", 6).unwrap();
    let id = recipe.save(recipes.path()).unwrap();
    let hash = recipe.hash().unwrap();
    let one = tempfile::tempdir().unwrap();
    let two = tempfile::tempdir().unwrap();
    Imp::from_recipe(&recipe)
        .unwrap()
        .write_to_parent(one.path())
        .unwrap();
    build_case(&id, recipes.path())
        .unwrap()
        .write_to_parent(two.path())
        .unwrap();
    // The case name names the package directory.
    let (a, b) = (one.path().join(&id), two.path().join(&id));
    assert_eq!(tree_hash(&a), tree_hash(&b), "case {id}");
    // The bytes are fixed by the recipe and the builder format: when this
    // changes, raise imferno_builder::FORMAT and update it.
    assert_eq!(imferno_builder::FORMAT, 10);
    assert_eq!(
        (id.as_str(), hash.as_str(), tree_hash(&a).as_str()),
        (
            "presets/app2e2020-uhd-b12-pcm51",
            "4cacb275",
            "20bdebdc4c0ea41d03394f85cae1da4234e26bcc32525e7f859edef4c336c64d"
        ),
        "case {id}"
    );
}

#[test]
fn package_names_its_case() {
    let (_, imp) = preset("app2e2023-uhd-ht-nott", 9);
    let dir = tempfile::tempdir().unwrap();
    let written = imp.write_to_parent(dir.path()).unwrap();
    let cpl = written.dir.join(format!("CPL_{}.xml", written.cpl_id));
    let cpl = std::fs::read_to_string(cpl).unwrap();
    let start = cpl.find("<Annotation>").unwrap() + "<Annotation>".len();
    let end = cpl.find("</Annotation>").unwrap();
    let case = case_from_annotation(&cpl[start..end]).unwrap();
    assert_eq!(Some(&case), imp.case.as_ref());
    assert!(written.dir.ends_with(&case.name));
    let readme = std::fs::read_to_string(written.dir.join("README.md")).unwrap();
    assert!(readme.contains(&format!("- Recipe hash: `{}`", case.hash)));
}

#[test]
fn derived_ids_are_version_4() {
    let (_, imp) = preset("app2e2020-pcm51", 5);
    let mut ids = vec![imp.cpl_id()];
    ids.extend(imp.track_files.iter().map(|t| t.id));
    for id in ids {
        assert_eq!(id.get_version_num(), 4, "{id}");
        assert_eq!(id.get_variant(), uuid::Variant::RFC4122, "{id}");
    }
}

#[test]
fn track_files_are_small() {
    let (_, imp) = preset("app2e2020-base", 1);
    for (tf, max) in imp
        .track_files
        .iter()
        .zip([24 * 1024, 64 * 1024, 16 * 1024])
    {
        let n = tf.bytes().len();
        assert!(n <= max, "{}: {n} bytes", tf.role);
    }
}

#[test]
fn track_files_built_one_by_one() {
    let app = imferno_builder::App::App2E(imferno_builder::App2E::V2020);
    let imp = Imp::new(app)
        .seed(11)
        .add_track_file(TrackFile::picture_j2k(app).seed(11).build())
        .add_track_file(TrackFile::audio_pcm(48_000, 2).seed(11).frames(3).build());
    assert_clean("App #2E 2020 picture and audio, seed 11", &validate(&imp));
}

// ─── One change, one rule ───────────────────────────────────────────────────

/// Each preset of `PRESET_FAULTS` adds exactly its finding, with its
/// severity, to the base preset (or nothing).
#[test]
fn one_change_one_rule() {
    use imferno_builder::rule_cases::PRESET_FAULTS;
    let (base, imp) = preset("app2e2020-base", 5);
    let before_report = validate(&imp);
    let before = codes(&before_report);
    for (name, seed, expected) in PRESET_FAULTS {
        let (case, imp) = preset(name, *seed);
        let report = validate(&imp);
        let after = codes(&report);
        let gained: BTreeSet<String> = after.difference(&before).cloned().collect();
        let lost: BTreeSet<String> = before.difference(&after).cloned().collect();
        let want: BTreeSet<String> = expected.iter().map(|(c, _)| c.to_string()).collect();
        assert_eq!(gained, want, "case {case} against {base}");
        assert!(lost.is_empty(), "case {case} lost {lost:?} against {base}");
        if let Some((code, severity)) = expected {
            let found: Vec<String> = all(&report)
                .iter()
                .filter(|i| i.code == *code)
                .map(|i| format!("{:?}", i.severity))
                .collect();
            assert!(
                found.iter().all(|s| s == severity),
                "case {case}: {code} as {found:?}, expected {severity}"
            );
        }
        assert_eq!(
            report.is_fully_validated, before_report.is_fully_validated,
            "case {case}: fully validated changed against {base}"
        );
    }
}

/// A picture Track File of more frames than one index table segment holds:
/// its index is split into segments that imferno reads as one.
#[test]
fn long_index_reads_as_one() {
    use imferno_builder::{App, App2E};
    let frames = 6000;
    let tf = TrackFile::picture_j2k(App::App2E(App2E::V2020))
        .frames(frames)
        .build();
    let mut r = std::io::Cursor::new(tf.bytes());
    let summary = imferno_core::mxf::partitions::index_summary(&mut r).unwrap();
    assert_eq!(summary.segments, 2);
    assert_eq!(summary.entries, frames as usize);
    assert_eq!(summary.rates, [(24, 1)]);
    assert_eq!(
        imferno_core::mxf::partitions::indexed_edit_units(&mut r),
        Some((i64::from(frames), (24, 1)))
    );
}

/// ST 2067-202 §6: an ISXD Track File the CPL plays outside an ISXD
/// Virtual Track (here in a Sequence imferno does not model) gives
/// ISXDVirtualTrackMissing, with the notice that the Sequence was not
/// checked: the rule never fires alone, so this set is what it fires with.
#[test]
fn isxd_track_file_outside_an_isxd_virtual_track() {
    let (_, base) = preset("app2e2020-isxd", 15);
    let mut recipe = Recipe::preset("app2e2020-isxd", 15).unwrap();
    recipe.name = "isxd-virtual-track-missing".into();
    // Another package: not the committed case of the preset.
    recipe.case = None;
    recipe
        .mutations
        .push(imferno_builder::recipe::MutationSpec {
            target: "cpl/0/ISXDSequence".into(),
            value: "rename:isxd:DataSequence".into(),
        });
    let before = codes(&validate(&base));
    let after = codes(&validate(&Imp::from_recipe(&recipe).unwrap()));
    let gained: BTreeSet<_> = after.difference(&before).map(String::as_str).collect();
    assert_eq!(
        gained,
        BTreeSet::from([
            "IMFERNO:Cpl/ExtensionSequenceNotValidated",
            "ST2067-202:2023:6/ISXDVirtualTrackMissing",
        ])
    );
}

/// ST 2067-2 §5.5 and (2016, 2020) §5.6 on the essence of a built CDP
/// Track File: its ANC elements are read in every edition, and a packet
/// that is not a CDP is reported where §5.6 exists.
#[test]
fn cdp_track_file_packets_are_read() {
    use imferno_core::catalogue::st2067_2::St2067_2Edition as Ed;
    use imferno_core::mxf::ancillary::check_anc_essence;
    let bytes = TrackFile::ancillary().cdp(true).frames(3).build().bytes();
    let find = |b: &[u8], pat: &[u8]| b.windows(pat.len()).position(|w| w == pat).unwrap();
    // The first packet's DID 61h becomes 41h.
    let mut other = bytes.clone();
    let at = find(&other, &[0x61, 0x01, 0x0b, 0x96, 0x69]);
    other[at] = 0x41;
    // The first element announces two packets and holds one.
    let mut broken = bytes.clone();
    let at = find(&broken, &[0x00, 0x01, 0x00, 0x09, 0x04, 0x04]);
    broken[at + 1] = 0x02;
    // The same packets as VI lines of a VBI Track File (element type
    // 01h, VBI Data Descriptor).
    let mut vbi = bytes.clone();
    let mut from = 0;
    while let Some(p) = vbi[from..]
        .windows(5)
        .position(|w| w == [0x0d, 0x01, 0x03, 0x01, 0x17])
    {
        let key = from + p - 8;
        if vbi[key..key + 4] == [0x06, 0x0e, 0x2b, 0x34] && vbi[key + 4] == 0x01 {
            vbi[key + 14] = 0x01;
        }
        from = from + p + 5;
    }
    let regxml = "<r1:Preface><r1:ANCDataDescriptor/></r1:Preface>";
    let vbi_regxml = "<r1:Preface><r1:VBIDataDescriptor/></r1:Preface>";
    let path = Path::new("/cdp.mxf");
    let codes_of = |b: &[u8], regxml: &str, ed, cdp| -> Vec<String> {
        check_anc_essence(&mut std::io::Cursor::new(b), regxml, path, ed, cdp)
            .into_iter()
            .map(|i| i.code)
            .collect()
    };
    let codes = |b: &[u8], ed, cdp| -> Vec<String> {
        check_anc_essence(&mut std::io::Cursor::new(b), regxml, path, ed, cdp)
            .into_iter()
            .map(|i| i.code)
            .collect()
    };
    for (ed, malformed, not_cdp) in [
        (
            Ed::V2013,
            "ST2067-2:2013:5.5/AncillaryElementMalformed",
            None,
        ),
        (
            Ed::V2016,
            "ST2067-2:2016:5.5/AncillaryElementMalformed",
            Some("ST2067-2:2016:5.6/CDPTrackFileNonCdpPacket"),
        ),
        (
            Ed::V2020,
            "ST2067-2:2020:5.5/AncillaryElementMalformed",
            Some("ST2067-2:2020:5.6/CDPTrackFileNonCdpPacket"),
        ),
    ] {
        assert!(codes(&bytes, ed, true).is_empty());
        assert_eq!(codes(&broken, ed, true), [malformed]);
        // Packets are compared only in a Track File a CDPSequence plays.
        assert!(codes(&other, ed, false).is_empty());
        let want: Vec<&str> = not_cdp.into_iter().collect();
        assert_eq!(codes(&other, ed, true), want);
        // A VBI Track File a CDPSequence plays carries VI lines, not CDPs;
        // the same file in an AncillaryDataSequence is fine.
        assert!(codes_of(&vbi, vbi_regxml, ed, false).is_empty());
        assert_eq!(codes_of(&vbi, vbi_regxml, ed, true), want);
    }
}

/// ST 2067-2:2020 §4.2: a Packing List's GroupId is a UUID of this
/// standard (§7.3.3), so one that is not RFC 4122 is reported, beside the
/// Warning that a GroupId should not be there at all. A valid one gives
/// only that Warning.
#[test]
fn packing_list_group_id_is_an_rfc_4122_uuid() {
    let (_, base) = preset("app2e2020-base", 5);
    let before = codes(&validate(&base));
    let gained = |id: &str| -> BTreeSet<String> {
        let mut recipe = Recipe::preset("app2e2020-base", 5).unwrap();
        recipe.name = "group-id".into();
        recipe.case = None;
        recipe
            .mutations
            .push(imferno_builder::recipe::MutationSpec {
                target: "pkl/Creator".into(),
                value: format!("insert-after:<GroupId>urn:uuid:{id}</GroupId>"),
            });
        let after = codes(&validate(&Imp::from_recipe(&recipe).unwrap()));
        after.difference(&before).cloned().collect()
    };
    assert_eq!(
        gained("00000000-0000-4000-8000-000000000000"),
        BTreeSet::from(["ST2067-2:2020:7.3.3/PackingListGroupIdPresent".to_string()])
    );
    assert_eq!(
        gained("00000000-0000-4000-0000-000000000000"),
        BTreeSet::from([
            "ST2067-2:2020:4.2/UuidNotRfc4122".to_string(),
            "ST2067-2:2020:7.3.3/PackingListGroupIdPresent".to_string(),
        ])
    );
}

// ─── Requirement-targeted mutations ─────────────────────────────────────────

/// Each entry of the rule table adds its rule (once or more: a fault may be
/// reported per partition or per file), with its severity, to the base
/// preset: nothing else appears or disappears, counted per code, so
/// another instance of a code the base already has is caught (Info traces
/// count once). Whether the package is fully validated does not change.
#[test]
fn rule_mutations_add_exactly_their_rule() {
    use imferno_builder::rule_cases::RULE_MUTATIONS;
    let mut bases = std::collections::BTreeMap::new();
    let mut failures = Vec::new();
    for entry in RULE_MUTATIONS {
        let (base, before_report, before) = bases.entry(entry.base).or_insert_with(|| {
            let (base, imp) = preset(entry.base.0, entry.base.1);
            let report = validate(&imp);
            let counts = code_counts(&report);
            (base, report, counts)
        });
        let (base, before_report, before) = (&*base, &*before_report, &*before);
        let recipe = entry.recipe().unwrap();
        let case = recipe.case_name().unwrap();
        let report = validate(&Imp::from_recipe(&recipe).unwrap());
        let after = code_counts(&report);
        let diff = |a: &std::collections::BTreeMap<String, usize>,
                    b: &std::collections::BTreeMap<String, usize>| {
            a.iter()
                .flat_map(|(c, n)| {
                    let extra = n.saturating_sub(b.get(c).copied().unwrap_or(0));
                    std::iter::repeat_n(c.clone(), extra)
                })
                .collect::<Vec<String>>()
        };
        let gained = diff(&after, before);
        let lost = diff(before, &after);
        let severities: BTreeSet<String> = all(&report)
            .iter()
            .filter(|i| i.code == entry.code)
            .map(|i| format!("{:?}", i.severity))
            .collect();
        // What comes with the rule by necessity (see COMPANIONS).
        let with = entry.companions();
        let ok = gained.iter().any(|c| c == entry.code)
            && gained
                .iter()
                .all(|c| c == entry.code || with.contains(&c.as_str()))
            && lost.is_empty()
            && severities == BTreeSet::from([entry.severity.to_string()])
            && (report.is_fully_validated == before_report.is_fully_validated
                || (!with.is_empty() && !report.is_fully_validated));
        if !ok {
            failures.push(format!(
                "case {case} ({}) against {base}: gained {gained:?}, lost {lost:?}, \
                 severity {severities:?}, fully validated {}",
                entry.code, report.is_fully_validated
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every rule of the table is a catalogue rule; an entry is in the table
/// once (a rule may have several entries with other changes); and how many
/// catalogue rules have a mutation case.
#[test]
fn rule_mutation_coverage() {
    use imferno_builder::rule_cases::RULE_MUTATIONS;
    let mut ids = BTreeSet::new();
    let mut entries = BTreeSet::new();
    for e in RULE_MUTATIONS {
        let id = e.rule_id();
        assert!(
            imferno_core::catalogue::find(&id).is_some(),
            "{}: {id} is not a catalogue rule",
            e.code
        );
        assert!(
            entries.insert(format!("{} {:?} {:?}", e.code, e.base, e.mutations)),
            "{} twice in the table with the same changes",
            e.code
        );
        ids.insert(id);
    }
    let total = imferno_core::catalogue::all().count();
    println!(
        "rule mutation coverage: {} of {total} catalogue rules have a mutation case",
        ids.len()
    );
}

/// Each entry of the rule table raises its rule at the place it changed:
/// every finding of the rule names the file the mutation edits (the CPL,
/// Packing List or Asset Map, or the Track File of the mutated role) and,
/// for an XML document, a line and an element path at the change: see
/// [`at_the_change`]; for a change inside a Track File, a byte offset in
/// what it changes (the set, partition pack, index table segment, essence
/// or Random Index Pack, from the outline of the mutated file: see
/// [`mxf_places`]). A Track File's descriptor is also in the CPL (its
/// EssenceDescriptor): a finding on that copy, with its line and path,
/// points at the place too, and so does a finding on a Resource of the CPL
/// that plays the Track File. The cases that do not yet are listed in
/// `known-unlocated.txt`, which may only shrink. The cases that change a
/// Track File and are located only through the CPL (no finding at a byte
/// offset in what they change) are listed in `known-mxf-offsetless.txt`,
/// which may only shrink too.
#[test]
fn rule_mutations_point_at_their_place() {
    use imferno_builder::rule_cases::RULE_MUTATIONS;
    let listed_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("known-unlocated.txt");
    let listed_text = std::fs::read_to_string(&listed_path).unwrap_or_default();
    let listed: BTreeSet<&str> = listed_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let mut unlocated = BTreeSet::new();
    let mut seen = Vec::new();
    // Cases that change a Track File, and of them those whose finding on
    // the file has no byte offset in what they change (located, if at
    // all, only through the CPL).
    let offsetless_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("known-mxf-offsetless.txt");
    let offsetless_text = std::fs::read_to_string(&offsetless_path).unwrap_or_default();
    let offsetless_listed: BTreeSet<&str> = offsetless_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let mut offsetless = BTreeSet::new();
    let mut offsetless_seen = Vec::new();
    let mut mxf_cases = 0;
    for entry in RULE_MUTATIONS {
        let recipe = entry.recipe().unwrap();
        let imp = Imp::from_recipe(&recipe).unwrap();
        let target = entry.mutations[0].0;
        let (doc, rest) = target.split_once('/').unwrap();
        let first = rest.split('/').next().unwrap();
        let files = imp.write_to_memory();
        let named = |pick: &dyn Fn(&str) -> bool| {
            files
                .iter()
                .find(|(n, _)| pick(n.rsplit('/').next().unwrap_or(n)))
                .map(|(n, _)| n.rsplit('/').next().unwrap_or(n).to_string())
                .unwrap_or_else(|| panic!("{}: no such file", entry.code))
        };
        // A file renamed: its old name, which its Asset Map Path gives.
        let mut renamed_from: Option<String> = None;
        // The file the mutation edits, and whether it is an XML document.
        let (expected, xml) = match doc {
            "cpl" => (
                format!("CPL_{}.xml", imp.cpl_id_of(first.parse().unwrap())),
                true,
            ),
            "pkl" => (
                named(&|n| n.starts_with("PKL_") && n.ends_with(".xml")),
                true,
            ),
            "assetmap" => ("ASSETMAP.xml".to_string(), true),
            "opl" => (imp.opl_file_name(first.parse().unwrap()), true),
            "scm" => (imp.scm_file_name(first.parse().unwrap()), true),
            // A Track File whose file alone is left out: that file.
            "trackfile" if target.ends_with("/omit") && entry.mutations[0].1 == "file" => (
                imp.track_files
                    .iter()
                    .find(|t| t.role == first)
                    .unwrap_or_else(|| panic!("{}: no track file {first}", entry.code))
                    .file_name
                    .clone(),
                false,
            ),
            // A Track File left out: the CPL that lacks it.
            "trackfile" if target.ends_with("/omit") => {
                (format!("CPL_{}.xml", imp.cpl_id_of(0)), false)
            }
            // A Track File's path: the Asset Map that holds it.
            "trackfile" if target.ends_with("/file_name") => ("ASSETMAP.xml".to_string(), false),
            // A change to the files as written: the file it changes (a
            // file renamed: under its new name, or the old one its Asset
            // Map Path still gives), the Asset Map for the package folder.
            "package" => {
                let value = entry.mutations[0].1;
                let base = |s: &str| s.trim().rsplit('/').next().unwrap_or(s).to_string();
                let (from, to) = value.split_once("->").unwrap_or((value, value));
                match first {
                    "volindex" => ("VOLINDEX.xml".to_string(), false),
                    "folder_name" => ("ASSETMAP.xml".to_string(), false),
                    "rename" => {
                        renamed_from = Some(base(from));
                        (base(to), false)
                    }
                    _ => (base(to), false),
                }
            }
            "trackfile" => (
                imp.track_files
                    .iter()
                    .find(|t| t.role == first)
                    .unwrap_or_else(|| panic!("{}: no track file {first}", entry.code))
                    .file_name
                    .clone(),
                false,
            ),
            other => panic!("{}: unknown target document {other}", entry.code),
        };
        // The edited XML document, before and after the mutations.
        let change = xml.then(|| {
            let text_of = |files: &[(String, Vec<u8>)]| {
                files
                    .iter()
                    .find(|(n, _)| n.rsplit('/').next() == Some(expected.as_str()))
                    .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
                    .unwrap_or_else(|| panic!("{}: no file {expected}", entry.code))
            };
            let mut clean = imp.clone();
            clean.xml_edits.clear();
            // A certificate edit changes the X509Certificate of the
            // document it names.
            clean.cert_edits.clear();
            let value = entry.mutations[0].1.strip_prefix("text:").unwrap_or("");
            Change::new(
                text_of(&clean.write_to_memory()),
                text_of(&files),
                value.to_string(),
            )
        });
        // For a Track File: its id and the CPL that plays it, for a finding
        // on a Resource that plays it.
        let played = (doc == "trackfile").then(|| {
            let id = imp
                .track_files
                .iter()
                .find(|t| t.role == first)
                .map(|t| t.id.to_string())
                .unwrap_or_default();
            let cpl_name = format!("CPL_{}.xml", imp.cpl_id_of(0));
            let cpl = files
                .iter()
                .find(|(n, _)| n.rsplit('/').next() == Some(cpl_name.as_str()))
                .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default();
            (
                id,
                cpl_name,
                imferno_core::diagnostics::xml_where::XmlIndex::new(&cpl),
                cpl,
            )
        });
        // For a change inside an MXF Track File: the byte ranges of what it
        // changes, from the outline of the mutated file.
        let field = rest.split_once('/').map_or("", |(_, f)| f);
        // A file that is not MXF (`content`) has no MXF places.
        let in_mxf = doc == "trackfile"
            && !target.ends_with("/omit")
            && field != "file_name"
            && field != "content";
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = package_dir(&tmp, &imp);
        imp.write_to_dir(&dir).expect("write package");
        let report = validate_dir(&dir);
        let mxf_ranges = in_mxf.then(|| {
            files
                .iter()
                .find(|(n, _)| n.rsplit('/').next() == Some(expected.as_str()))
                .and_then(|(n, _)| imferno_core::mxf::outline::outline_of_file(&dir.join(n)).ok())
                .map(|o| {
                    // What every mutation of the case changes in this file.
                    let prefix = format!("trackfile/{first}/");
                    entry
                        .mutations
                        .iter()
                        .filter_map(|(t, v)| Some((t.strip_prefix(prefix.as_str())?, *v)))
                        .flat_map(|(f, v)| mxf_places(f, v, &o))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        });
        let raised: Vec<_> = all(&report)
            .into_iter()
            .filter(|i| i.code == entry.code)
            .collect();
        let at_place = |i: &&ValidationIssue| {
            let loc = &i.location;
            let file = loc
                .file
                .as_deref()
                .and_then(|f| f.file_name())
                .and_then(|f| f.to_str());
            let path = loc.path.as_deref().filter(|_| loc.line.is_some());
            let in_cpl_descriptor = doc == "trackfile"
                && file.is_some_and(|f| f.starts_with("CPL_"))
                && path.is_some_and(|p| {
                    p.starts_with("CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor")
                });
            let in_file = (file == Some(expected.as_str())
                || (file.is_some() && file == renamed_from.as_deref()))
                && match &change {
                    // In an MXF file: at a byte of what the mutation changes.
                    None => mxf_ranges.as_ref().is_none_or(|ranges| {
                        loc.offset
                            .is_some_and(|o| ranges.iter().any(|r| r.contains(&o)))
                    }),
                    // A change of the XML declaration: its first line.
                    Some(c) if c.in_prolog() => loc.line == Some(1),
                    Some(c) => path.is_some_and(|p| c.at_the_change(p)),
                };
            // A Resource of the CPL that plays the Track File.
            let in_cpl_resource = played.as_ref().is_some_and(|(id, cpl_name, x, cpl)| {
                file == Some(cpl_name.as_str())
                    && path
                        .filter(|p| p.contains("/ResourceList/Resource"))
                        .and_then(|p| x.find(p))
                        .and_then(|el| x.child_of(el, "TrackFileId"))
                        .is_some_and(|t| cpl[x.span(t)].contains(id.as_str()))
            });
            in_file || in_cpl_descriptor || in_cpl_resource
        };
        if in_mxf {
            mxf_cases += 1;
            let offset_in = |i: &&&ValidationIssue| {
                i.location.offset.is_some_and(|o| {
                    mxf_ranges
                        .as_ref()
                        .is_some_and(|r| r.iter().any(|r| r.contains(&o)))
                })
            };
            if !raised.iter().any(|i| offset_in(&i)) {
                offsetless.insert(entry.code);
                offsetless_seen.push(format!(
                    "{} expects {expected} {field} at {:?}: {}",
                    entry.code,
                    mxf_ranges.as_deref().unwrap_or_default(),
                    raised
                        .iter()
                        .map(|i| i.location.where_text().unwrap_or_default())
                        .collect::<Vec<_>>()
                        .join(" | ")
                ));
            }
        }
        if raised.is_empty() || !raised.iter().all(at_place) {
            unlocated.insert(entry.code);
            for i in raised.iter().filter(|i| !at_place(i)) {
                seen.push(format!(
                    "{} expects {expected}{}: {}",
                    entry.code,
                    change
                        .as_ref()
                        .map(|c| format!(" {}", c.changed_path()))
                        .or_else(|| mxf_ranges.as_ref().map(|r| format!(" {field} at {r:?}")))
                        .unwrap_or_default(),
                    i.location.where_text().unwrap_or_default()
                ));
            }
        }
    }
    let regressed: Vec<_> = unlocated.difference(&listed).collect();
    let fixed: Vec<_> = listed.difference(&unlocated).collect();
    println!(
        "finding locations: {} of {} mutation cases name their file \
         (and, in XML, the line and element path; in MXF, the byte offset)",
        RULE_MUTATIONS.len() - unlocated.len(),
        RULE_MUTATIONS.len(),
    );
    println!(
        "MXF finding offsets: {} of {mxf_cases} cases that change a Track File \
         raise a finding at a byte of what they change",
        mxf_cases - offsetless.len()
    );
    assert!(
        regressed.is_empty() && fixed.is_empty(),
        "known-unlocated.txt is out of date.\nNo longer located (fix the rule, \
         do not list it): {regressed:#?}\nLocated now (remove them from the list): \
         {fixed:#?}\nCases not located now:\n{}\nWhere they point:\n{}",
        unlocated.iter().copied().collect::<Vec<_>>().join("\n"),
        seen.join("\n")
    );
    let regressed: Vec<_> = offsetless.difference(&offsetless_listed).collect();
    let fixed: Vec<_> = offsetless_listed.difference(&offsetless).collect();
    assert!(
        regressed.is_empty() && fixed.is_empty(),
        "known-mxf-offsetless.txt is out of date.\nNo offset in what they change any \
         more (fix the rule, do not list it): {regressed:#?}\nAt an offset now (remove \
         them from the list): {fixed:#?}\nCases without an offset now:\n{}\n\
         Where they point:\n{}",
        offsetless.iter().copied().collect::<Vec<_>>().join("\n"),
        offsetless_seen.join("\n")
    );
}

/// The byte ranges of an MXF Track File that a mutation of `field` (the
/// target after `trackfile/<role>/`) to `value` changes, from the outline
/// of the mutated file: the sets, partition packs, index table segments,
/// essence or Random Index Pack it edits. A finding about the change has
/// its offset in one of them. Empty when the outline shows none of them.
fn mxf_places(
    field: &str,
    value: &str,
    o: &imferno_core::mxf::outline::MxfOutline,
) -> Vec<std::ops::Range<u64>> {
    use imferno_core::mxf::outline::{MetadataSet, PartitionKind};
    fn walk<'a>(s: &'a MetadataSet, out: &mut Vec<&'a MetadataSet>) {
        out.push(s);
        for c in &s.children {
            walk(c, out);
        }
    }
    let mut sets = Vec::new();
    if let Some(root) = &o.header_metadata {
        walk(root, &mut sets);
    }
    sets.sort_by_key(|s| s.offset);
    let range = |offset: u64, length: u64| offset..offset + length;
    let set_range = |s: &MetadataSet| Some(range(s.offset?, s.length?));
    // The File Descriptor: the descriptor of the Top-Level File Package.
    let descriptor = sets
        .iter()
        .find(|s| s.class == "SourcePackage")
        .and_then(|p| p.children.iter().find(|c| c.class.ends_with("Descriptor")))
        .map(|d| d.class.clone())
        .unwrap_or_default();
    let class_of = |c: &str| {
        if c == "descriptor" {
            descriptor.clone()
        } else {
            c.to_string()
        }
    };
    let of_class = |c: &str| -> Vec<std::ops::Range<u64>> {
        let c = class_of(c);
        sets.iter()
            .filter(|s| s.class == c)
            .filter_map(|s| set_range(s))
            .collect()
    };
    // `Set` or `Set#k` (the k-th from 0 in the file).
    let nth_of = |set: &str| -> Vec<std::ops::Range<u64>> {
        match set.split_once('#') {
            Some((c, k)) => {
                let c = class_of(c);
                sets.iter()
                    .filter(|s| s.class == c)
                    .nth(k.parse().unwrap_or(usize::MAX))
                    .and_then(|s| set_range(s))
                    .into_iter()
                    .collect()
            }
            None => of_class(set),
        }
    };
    let packs = |pick: &dyn Fn(PartitionKind) -> bool| -> Vec<std::ops::Range<u64>> {
        o.partitions
            .iter()
            .filter(|p| pick(p.kind))
            .map(|p| range(p.offset, p.pack_length))
            .collect()
    };
    let all_packs = || packs(&|_| true);
    let header_metadata: Vec<_> = o
        .partitions
        .iter()
        .filter(|p| Some(p.offset) == o.header_metadata_partition)
        .filter_map(|p| p.header_metadata.map(|r| range(r.offset, r.length)))
        .collect();
    let index: Vec<_> = o
        .partitions
        .iter()
        .filter_map(|p| p.index.as_ref())
        .flat_map(|ix| ix.segments.iter().map(|s| range(s.offset, s.length)))
        .collect();
    let essence: Vec<_> = o
        .partitions
        .iter()
        .filter_map(|p| p.essence.as_ref())
        .map(|e| range(e.offset, e.length))
        .collect();
    let rip: Vec<_> = o.rip.iter().map(|r| range(r.offset, r.length)).collect();
    let (head, rest) = field.split_once('/').unwrap_or((field, ""));
    // `essence_key#<k>`: the key of one element.
    let head = head.split('#').next().unwrap_or(head);
    match head {
        "item" => nth_of(rest.split('/').next().unwrap_or("")),
        // A copy of a set: somewhere in the header metadata (the outline
        // holds the sets the Preface reaches, which a copy may not be).
        "copy_set" => header_metadata,
        "klv" => {
            let (op, arg) = rest.split_once('/').unwrap_or((rest, ""));
            match op {
                // The set is gone: the header metadata that lacks it.
                "remove" => header_metadata,
                // The first KLV Fill item is in the header metadata of the
                // header partition; an index table segment is no set.
                "duplicate" if value.trim() == "fill" => o
                    .partitions
                    .iter()
                    .filter(|p| p.kind == PartitionKind::Header)
                    .filter_map(|p| p.header_metadata.map(|r| range(r.offset, r.length)))
                    .collect(),
                "duplicate" if value.trim() == "IndexTableSegment" => index,
                "duplicate" => of_class(value.trim()),
                // The Primer Pack is not a set: the header metadata it
                // starts.
                "move-after" if value.starts_with("primer ") => header_metadata,
                "move-after" => of_class(value.split(" after ").next().unwrap_or("").trim()),
                "partition" => {
                    let n = arg.split('/').next().unwrap_or("");
                    let i = if n == "last" {
                        o.partitions.len().checked_sub(1)
                    } else {
                        n.parse().ok()
                    };
                    i.and_then(|i| o.partitions.get(i))
                        .map(|p| range(p.offset, p.pack_length))
                        .into_iter()
                        .collect()
                }
                "rip" => rip,
                // An item left out of an index table segment.
                "index" => index,
                // The item whose length field lies; the first Primer Pack
                // and KLV Fill are in the header metadata of the header
                // partition.
                "length" | "ber" if matches!(arg, "primer" | "fill") => o
                    .partitions
                    .iter()
                    .filter(|p| p.kind == PartitionKind::Header)
                    .filter_map(|p| p.header_metadata.map(|r| range(r.offset, r.length)))
                    .collect(),
                "length" | "ber" => of_class(arg),
                // A Primer Pack entry: every Primer Pack changes, and each
                // starts the header metadata of its partition.
                "primer" => o
                    .partitions
                    .iter()
                    .filter_map(|p| p.header_metadata.map(|r| range(r.offset, r.length)))
                    .collect(),
                _ => Vec::new(),
            }
        }
        "add_sub_descriptor" => {
            let class = value.split(" from ").next().unwrap_or("").trim();
            let mut r = of_class(class);
            r.extend(of_class("descriptor"));
            r
        }
        "remove_set" => header_metadata,
        "descriptor_class" | "width" | "height" | "sample_rate" => of_class("descriptor"),
        "header_status" | "header_essence_containers" | "run_in" => {
            let mut r = packs(&|k| k == PartitionKind::Header);
            if o.run_in > 0 {
                r.push(0..o.run_in);
            }
            r
        }
        "footer_status" => packs(&|k| k == PartitionKind::Footer),
        "body_status" => packs(&|k| k == PartitionKind::Body),
        "kag_size"
        | "operational_pattern"
        | "essence_containers"
        | "footer"
        | "footer_header_metadata"
        | "essence_partitions"
        // The partition packs of the second essence container.
        | "second_container" => all_packs(),
        "random_index_pack" if rip.is_empty() => packs(&|k| k == PartitionKind::Footer),
        "random_index_pack" => rip,
        "index" | "index_edit_rate" | "index_flags" | "index_offsets" => {
            let mut r = index;
            r.extend(all_packs());
            r
        }
        "generic_stream" => o
            .partitions
            .iter()
            .filter(|p| p.kind == PartitionKind::GenericStream)
            .nth(rest.parse().unwrap_or(usize::MAX))
            .map(|p| range(p.offset, p.length))
            .into_iter()
            .collect(),
        // A timed text resource: its sub-descriptor, its Generic Stream
        // partition, or the document that names it.
        "timed_text_resource" => {
            let mut r = of_class("DCTimedTextResourceSubDescriptor");
            r.extend(
                o.partitions
                    .iter()
                    .filter(|p| p.kind == PartitionKind::GenericStream)
                    .map(|p| range(p.offset, p.length)),
            );
            r.extend(essence);
            r
        }
        "filler" => of_class("Filler"),
        "locator" => {
            let mut r = of_class("NetworkLocator");
            r.extend(of_class("TextLocator"));
            r.extend(of_class("descriptor"));
            r
        }
        "multiple_descriptor" => {
            let mut r = of_class("MultipleDescriptor");
            r.extend(of_class("SourcePackage"));
            r
        }
        "material_packages" => {
            let mut r = of_class("MaterialPackage");
            r.extend(of_class("ContentStorage"));
            r
        }
        "source_packages" => {
            let mut r = of_class("SourcePackage");
            r.extend(of_class("ContentStorage"));
            r
        }
        // A descriptive metadata track and its sets, added to the header
        // metadata (the Preface whose DescriptiveSchemes then fall short
        // among them).
        "dm_track" => header_metadata,
        "index_table" | "index_units" => {
            let mut r = index;
            r.extend(all_packs());
            r
        }
        "system_item" => essence,
        "essence" | "essence_element" | "essence_key" | "encryption" | "element_length"
        | "elements" | "frames" | "target_frames" | "codestream" | "iab_frame" => essence,
        _ => Vec::new(),
    }
}

/// What a mutation changed in an XML document: the byte range of the
/// mutated text that differs from the clean text (after their common
/// beginning and end), and the text value it wrote, if any.
struct Change {
    index: imferno_core::diagnostics::xml_where::XmlIndex,
    text: String,
    range: std::ops::Range<usize>,
    value: String,
}

impl Change {
    fn new(clean: String, text: String, value: String) -> Self {
        let (c, t) = (clean.as_bytes(), text.as_bytes());
        let mut prefix = c.iter().zip(t).take_while(|(a, b)| a == b).count();
        // Not inside a tag name: an element removed before a sibling whose
        // tag starts alike changes no more than the space between them.
        while prefix > 0 && (t[prefix - 1] == b'<' || t[prefix - 1].is_ascii_whitespace()) {
            prefix -= 1;
        }
        let max = c.len().min(t.len()) - prefix;
        let suffix = c
            .iter()
            .rev()
            .zip(t.iter().rev())
            .take(max)
            .take_while(|(a, b)| a == b)
            .count();
        Change {
            index: imferno_core::diagnostics::xml_where::XmlIndex::new(&text),
            range: prefix..t.len() - suffix,
            text,
            value,
        }
    }

    /// Whether the change is outside every element: in the XML
    /// declaration.
    fn in_prolog(&self) -> bool {
        self.index.innermost(self.range.clone()).is_none()
    }

    /// The path of the innermost element that holds the change.
    fn changed_path(&self) -> String {
        self.index
            .innermost(self.range.clone())
            .map(|el| self.index.path(el))
            .unwrap_or_default()
    }

    /// Whether the element at `path` is at the change: the innermost
    /// element that holds it (where a removed element was); the element
    /// whose value it is, when that is a leaf (`Resource` for a changed
    /// `Resource/Id`); or an element inside it that overlaps it, or that
    /// holds the value it wrote (the other element of a duplicate Id),
    /// but never an ancestor of it.
    fn at_the_change(&self, path: &str) -> bool {
        let x = &self.index;
        let (Some(el), Some(inner)) = (x.find(path), x.innermost(self.range.clone())) else {
            return false;
        };
        if el == inner {
            return true;
        }
        let (at, holder) = (x.path(el), x.path(inner));
        if holder.starts_with(&format!("{at}/")) {
            let inner_span = x.span(inner);
            let leaf = self.text[inner_span.start + 1..inner_span.end]
                .matches('<')
                .count()
                <= 1;
            return leaf && holder.rsplit_once('/').map(|(p, _)| p) == Some(at.as_str());
        }
        let span = x.span(el);
        let overlaps = span.start <= self.range.end && self.range.start <= span.end;
        let holds_value =
            !self.value.is_empty() && self.text[span.clone()].contains(self.value.as_str());
        overlaps || holds_value
    }
}
