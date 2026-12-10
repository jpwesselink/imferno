//! MXF structure (ST 377-1), IMF Essence Component (ST 2067-5) and the
//! ST 2067-2 track-file rules, checked through a package validation of real
//! MXF material, byte-patched where a defect is needed.
//!
//! The MXF fixtures are not in git (`scripts/fetch-test-data.sh`). Locally a
//! test skips when its file is absent, like the other fixture-gated tests;
//! in CI (`CI` set, where the workflow fetches them) an absent fixture fails
//! the test instead.

use std::path::{Path, PathBuf};

use imferno_core::package::{read_dir, Imferno, ValidationOptions};
use imferno_core::validation::CoreSpecTarget;
use imferno_core::ValidationIssue;

fn test_data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-data")
}

/// The bytes of the fixture `rel` (under `test-data`), or `None` when it is
/// absent locally. In CI an absent fixture is a failure.
fn fixture(rel: &str) -> Option<Vec<u8>> {
    let path = test_data().join(rel);
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(e) if std::env::var_os("CI").is_some() => {
            panic!("fixture {} is missing in CI: {e}", path.display())
        }
        Err(_) => None,
    }
}

/// Copy the package `name` into a temporary directory, with its track file
/// `track_file` replaced by `contents`.
fn package_with(name: &str, track_file: &str, contents: &[u8]) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("tempdir");
    for entry in std::fs::read_dir(test_data().join(name)).expect("package dir") {
        let entry = entry.expect("entry");
        if entry.file_type().expect("type").is_file() {
            std::fs::copy(entry.path(), tmp.path().join(entry.file_name())).expect("copy");
        }
    }
    std::fs::write(tmp.path().join(track_file), contents).expect("write track file");
    tmp
}

fn validate(dir: &Path) -> (Vec<ValidationIssue>, bool) {
    validate_as(dir, None)
}

/// Validate with ST 2067-2 pinned to `core`.
fn validate_as(dir: &Path, core: Option<CoreSpecTarget>) -> (Vec<ValidationIssue>, bool) {
    let report = Imferno::parse(read_dir(dir).expect("read package"))
        .expect("package parses")
        .validate(&ValidationOptions {
            skip_hashes: true,
            core_spec: core,
            ..Default::default()
        });
    let fully = report.is_fully_validated;
    let issues = report
        .critical
        .into_iter()
        .chain(report.errors)
        .chain(report.warnings)
        .chain(report.info)
        .collect();
    (issues, fully)
}

/// Findings whose code contains `part` and that concern the file `file`.
fn findings<'a>(issues: &'a [ValidationIssue], part: &str, file: &str) -> Vec<&'a ValidationIssue> {
    issues
        .iter()
        .filter(|i| {
            i.code.contains(part)
                && i.location
                    .file
                    .as_ref()
                    .is_some_and(|f| f.file_name().is_some_and(|n| n == file))
        })
        .collect()
}

/// Every occurrence of `from` in `bytes` replaced by `to` (same length);
/// panics when there is none.
fn replace_all(bytes: &mut [u8], from: &[u8], to: &[u8]) {
    assert_eq!(from.len(), to.len());
    let mut hits = 0;
    let mut i = 0;
    while i + from.len() <= bytes.len() {
        if &bytes[i..i + from.len()] == from {
            bytes[i..i + from.len()].copy_from_slice(to);
            hits += 1;
            i += from.len();
        } else {
            i += 1;
        }
    }
    assert!(hits > 0, "pattern not found in fixture");
}

fn utf16be(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()
}

/// Offset of the header partition pack value (the file starts with the
/// header partition pack).
fn header_pack_value(bytes: &[u8]) -> usize {
    let first = bytes[16];
    if first < 0x80 {
        17
    } else {
        17 + usize::from(first & 0x7f)
    }
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from_be_bytes(bytes[at..at + 8].try_into().unwrap())
}

/// Offset of the footer partition (FooterPartition item of the header
/// partition pack).
fn footer_offset(bytes: &[u8]) -> usize {
    let footer = usize::try_from(u64_at(bytes, header_pack_value(bytes) + 24)).unwrap();
    assert!(footer > 0 && footer < bytes.len());
    footer
}

// ST 2067-2 §5.4: the timed text rules run on real DCTimedTextDescriptors.

const TT_PACKAGE: &str = "TimedTextImageAndTextProfile";
const TT_TEXT: &str = "Plugfest_IMSC_text_IMP1_01_en_tt.mxf";
const TT_IMAGE: &str = "Image-IMP1_01_tt.mxf";

const MERIDIAN: &str = "MERIDIAN_161006";
const MERIDIAN_TT: &str = "161006_00_tt.mxf";

/// The RegXML class is DCTimedTextDescriptor: a UCSEncoding other than UTF-8
/// in a real timed-text track file is reported.
#[test]
fn timed_text_rules_run_on_dc_timed_text_descriptor() {
    let Some(mut bytes) = fixture(&format!("{TT_PACKAGE}/{TT_TEXT}")) else {
        return;
    };
    replace_all(&mut bytes, &utf16be("UTF-8"), &utf16be("UTF-7"));
    let pkg = package_with(TT_PACKAGE, TT_TEXT, &bytes);
    let (issues, _) = validate(pkg.path());
    assert_eq!(
        findings(&issues, "TimedTextUCSEncodingNotUTF8", TT_TEXT).len(),
        1,
        "{issues:#?}"
    );
}

/// Under ST 2067-2:2016 the NamespaceURI is an IMSC 1.0 profile designator;
/// another designator in a real track file is reported. ST 2067-2:2020
/// allows superset profiles.
#[test]
fn timed_text_namespace_checked_against_the_2016_profiles() {
    let Some(mut bytes) = fixture(&format!("{TT_PACKAGE}/{TT_TEXT}")) else {
        return;
    };
    replace_all(&mut bytes, &utf16be("imsc1/text"), &utf16be("imsc9/text"));
    let pkg = package_with(TT_PACKAGE, TT_TEXT, &bytes);
    let (issues, _) = validate_as(pkg.path(), Some(CoreSpecTarget::St2067_2_2016));
    assert_eq!(
        findings(
            &issues,
            "ST2067-2:2016:5.4.2/TimedTextNamespaceNotIMSC",
            TT_TEXT
        )
        .len(),
        1,
        "{issues:#?}"
    );
    let (issues, _) = validate(pkg.path());
    assert!(findings(&issues, "TimedTextNamespaceNotIMSC", TT_TEXT).is_empty());
}

/// The unpatched track files draw none of the new findings.
#[test]
fn conformant_track_files_pass() {
    for (package, file) in [
        (MERIDIAN, asset_path(MERIDIAN, MERIDIAN_TT).as_str()),
        (TT_PACKAGE, TT_TEXT),
        (TT_PACKAGE, TT_IMAGE),
    ] {
        let Some(bytes) = fixture(&format!("{package}/{file}")) else {
            return;
        };
        let pkg = package_with(package, file, &bytes);
        let (issues, fully) = validate(pkg.path());
        for code in [
            "TimedText",
            "TopLevelFilePackage",
            "FooterPartitionMissing",
            "RunInPresent",
            "OperationalPattern",
            "EssenceContainersIncomplete",
            "EssenceContainerLabelNotSingle",
            "KagSizeNotOne",
            "SequenceDurationMismatch",
            "StaticTrackComponentDuration",
            "StaticTrackDmComponentDuration",
            "MxfFooterNotLocated",
            "NotMxf",
        ] {
            // The IMSC text sample shows phrases in fourteen languages
            // (span xml:lang) under a list of English only: the review
            // warning on spans is expected there.
            let unexpected: Vec<_> = findings(&issues, code, file)
                .into_iter()
                .filter(|i| {
                    !(file == TT_TEXT
                        && i.code == "ST2067-2:2020:5.4.4/TimedTextSpanLanguageNotListed")
                })
                .collect();
            assert!(
                unexpected.is_empty(),
                "{package}/{file}: unexpected {code}: {issues:#?}"
            );
        }
        let _ = fully;
    }
}

// ST 2067-2:2016 §5.1.7: Origin of the Top-Level File Package tracks.

/// Every Origin item set to 1 (local tag 4B02h, 8 bytes): the Top-Level File
/// Package's tracks are reported under 2016 and 2020, not 2013.
#[test]
fn top_level_file_package_origin_not_zero_is_reported() {
    let Some(mut bytes) = fixture(&format!("{TT_PACKAGE}/{TT_TEXT}")) else {
        return;
    };
    replace_all(
        &mut bytes,
        &[0x4b, 0x02, 0x00, 0x08, 0, 0, 0, 0, 0, 0, 0, 0],
        &[0x4b, 0x02, 0x00, 0x08, 0, 0, 0, 0, 0, 0, 0, 1],
    );
    let pkg = package_with(TT_PACKAGE, TT_TEXT, &bytes);
    let (issues, _) = validate(pkg.path());
    let origin = findings(
        &issues,
        "ST2067-2:2020:5.1.7/TopLevelFilePackageOriginNotZero",
        TT_TEXT,
    );
    // Both tracks (timecode and timed text) of the file package.
    assert_eq!(origin.len(), 2, "{issues:#?}");
    let (issues, _) = validate_as(pkg.path(), Some(CoreSpecTarget::St2067_2_2013));
    assert!(findings(&issues, "TopLevelFilePackageOriginNotZero", TT_TEXT).is_empty());
}

// ST 377-1 / ST 2067-5: partition-level structure.

/// The footer partition and the RIP cut off (the file ends where the footer
/// partition began): ST 377-1 §6.2.7 is reported.
#[test]
fn missing_footer_partition_is_reported() {
    let Some(bytes) = fixture(&format!("{TT_PACKAGE}/{TT_IMAGE}")) else {
        return;
    };
    let footer = footer_offset(&bytes);
    let pkg = package_with(TT_PACKAGE, TT_IMAGE, &bytes[..footer]);
    let (issues, _) = validate(pkg.path());
    assert_eq!(
        findings(&issues, "6.2.7/FooterPartitionMissing", TT_IMAGE).len(),
        1,
        "{issues:#?}"
    );
    assert!(findings(&issues, "MxfFooterNotLocated", TT_IMAGE).is_empty());
}

/// When the footer cannot be located (a KLV length past the end of the file,
/// no RIP), nothing is claimed about it and the report says the file was not
/// fully validated.
#[test]
fn unlocatable_footer_is_not_validated() {
    let Some(bytes) = fixture(&format!("{TT_PACKAGE}/{TT_IMAGE}")) else {
        return;
    };
    let footer = footer_offset(&bytes);
    // Cut 100 bytes into the last essence KLV before the footer.
    let pkg = package_with(TT_PACKAGE, TT_IMAGE, &bytes[..footer - 100]);
    let (issues, fully) = validate(pkg.path());
    assert!(findings(&issues, "FooterPartitionMissing", TT_IMAGE).is_empty());
    assert_eq!(
        findings(&issues, "IMFERNO:Mxf/MxfFooterNotLocated", TT_IMAGE).len(),
        1,
        "{issues:#?}"
    );
    assert!(!fully);
}

/// KAGSize 512 in the header partition pack (ST 2067-5 §5.2.5).
#[test]
fn kag_size_not_one_is_reported() {
    let Some(mut bytes) = fixture(&format!("{TT_PACKAGE}/{TT_IMAGE}")) else {
        return;
    };
    let value = header_pack_value(&bytes);
    assert_eq!(&bytes[value + 4..value + 8], &1u32.to_be_bytes());
    bytes[value + 4..value + 8].copy_from_slice(&512u32.to_be_bytes());
    let pkg = package_with(TT_PACKAGE, TT_IMAGE, &bytes);
    let (issues, _) = validate(pkg.path());
    assert_eq!(
        findings(&issues, "5.2.5/KagSizeNotOne", TT_IMAGE).len(),
        1,
        "{issues:#?}"
    );
}

/// Qualifier byte 00h keeps bits 1-3 at 0 (ST 2067-5 §5.2.1 holds) but clears
/// the ST 377-1 §8.3.3 marker bit.
#[test]
fn op_marker_bit_is_an_st377_1_finding() {
    let Some(mut bytes) = fixture(&format!("{TT_PACKAGE}/{TT_IMAGE}")) else {
        return;
    };
    let value = header_pack_value(&bytes);
    assert_eq!(bytes[value + 64 + 14], 0x01, "fixture qualifier");
    bytes[value + 64 + 14] = 0x00;
    let pkg = package_with(TT_PACKAGE, TT_IMAGE, &bytes);
    let (issues, _) = validate(pkg.path());
    assert_eq!(
        findings(&issues, "8.3.3/OperationalPatternMarkerBit", TT_IMAGE).len(),
        1,
        "{issues:#?}"
    );
    assert!(
        findings(&issues, "OperationalPatternQualifier", TT_IMAGE).is_empty(),
        "{issues:#?}"
    );
}

/// The header partition pack batch names another container than the
/// descriptor's ContainerFormat (Mapping Kind 13h patched to 14h).
#[test]
fn partition_batch_missing_descriptor_container_is_reported() {
    let Some(mut bytes) = fixture(&format!("{TT_PACKAGE}/{TT_IMAGE}")) else {
        return;
    };
    let value = header_pack_value(&bytes);
    let count = u32::from_be_bytes(bytes[value + 80..value + 84].try_into().unwrap());
    assert_eq!(count, 1);
    assert_eq!(bytes[value + 88 + 13], 0x13);
    bytes[value + 88 + 13] = 0x14;
    let pkg = package_with(TT_PACKAGE, TT_IMAGE, &bytes);
    let (issues, _) = validate(pkg.path());
    let found = findings(
        &issues,
        "7.1/PartitionEssenceContainersIncomplete",
        TT_IMAGE,
    );
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert_eq!(found[0].severity, imferno_core::Severity::Error);
}

/// A 512-byte run-in before an OP1a header partition is ST 377-1 §6.2.1, not
/// "not an MXF file".
#[test]
fn run_in_is_reported_under_6_2_1() {
    let Some(bytes) = fixture(&format!("{TT_PACKAGE}/{TT_IMAGE}")) else {
        return;
    };
    let mut with_run_in = vec![0u8; 512];
    with_run_in.extend_from_slice(&bytes);
    let pkg = package_with(TT_PACKAGE, TT_IMAGE, &with_run_in);
    let (issues, _) = validate(pkg.path());
    assert_eq!(
        findings(&issues, "6.2.1/RunInPresent", TT_IMAGE).len(),
        1,
        "{issues:#?}"
    );
    assert!(
        findings(&issues, "NotMxf", TT_IMAGE).is_empty(),
        "{issues:#?}"
    );
}

/// The Asset Map `<Path>` in `package` that ends with `suffix` (the sample
/// track files have long names; the tail identifies them).
fn asset_path(package: &str, suffix: &str) -> String {
    let map = std::fs::read_to_string(test_data().join(package).join("ASSETMAP.xml"))
        .expect("ASSETMAP.xml");
    map.split("<Path>")
        .skip(1)
        .filter_map(|s| s.split("</Path>").next())
        .map(str::trim)
        .find(|p| p.ends_with(suffix))
        .unwrap_or_else(|| panic!("no asset ending in {suffix} in {package}"))
        .to_string()
}

// ST 377-1 edition of a track file: ST 2067-2:2013 cites ST 377-1:2011 with
// Amendments 1 and 2; ST 2067-2:2016 and :2020 cite it without them.

/// The ST 377-1 edition each ST 2067-2 edition cites, and the edition in
/// the findings of a track file checked under it.
const ST377_1_OF_CORE: [(CoreSpecTarget, &str); 3] = [
    (CoreSpecTarget::St2067_2_2013, "ST377-1:2011-Am1-Am2:"),
    (CoreSpecTarget::St2067_2_2016, "ST377-1:2011:"),
    (CoreSpecTarget::St2067_2_2020, "ST377-1:2011:"),
];

/// The header partition pack key turned into a body partition pack key
/// (byte 14, 02h to 03h): the file starts with a body partition (§6.2.5),
/// reported in the ST 377-1 edition the package's ST 2067-2 edition cites.
#[test]
fn first_partition_not_header_follows_the_cited_st377_1_edition() {
    let Some(mut bytes) = fixture(&format!("{TT_PACKAGE}/{TT_IMAGE}")) else {
        return;
    };
    assert_eq!(bytes[13], 0x02, "fixture starts with a header partition");
    bytes[13] = 0x03;
    let pkg = package_with(TT_PACKAGE, TT_IMAGE, &bytes);
    for (core, edition) in ST377_1_OF_CORE {
        let (issues, _) = validate_as(pkg.path(), Some(core));
        let code = format!("{edition}6.2.5/NonHeaderFirstPartition");
        assert_eq!(
            findings(&issues, &code, TT_IMAGE).len(),
            1,
            "{core:?}: {issues:#?}"
        );
    }
    // ST377-1:2011-Am1-Am2:6.2.5/NonHeaderFirstPartition under 2013 and
    // ST377-1:2011:6.2.5/NonHeaderFirstPartition under 2016 and 2020.
    let (issues, _) = validate_as(pkg.path(), Some(CoreSpecTarget::St2067_2_2013));
    assert!(issues
        .iter()
        .any(|i| i.code == "ST377-1:2011-Am1-Am2:6.2.5/NonHeaderFirstPartition"));
    let (issues, _) = validate_as(pkg.path(), Some(CoreSpecTarget::St2067_2_2020));
    assert!(issues
        .iter()
        .any(|i| i.code == "ST377-1:2011:6.2.5/NonHeaderFirstPartition"));
}

/// The Primer Pack key of the header partition overwritten with the KLV
/// Fill key: the header metadata does not start with the Primer Pack (§9.1),
/// reported in the ST 377-1 edition the package's ST 2067-2 edition cites.
#[test]
fn primer_pack_not_first_follows_the_cited_st377_1_edition() {
    let Some(mut bytes) = fixture(&format!("{TT_PACKAGE}/{TT_IMAGE}")) else {
        return;
    };
    const PRIMER: [u8; 14] = [
        0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x05,
    ];
    const FILL: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x02, 0x03, 0x01, 0x02, 0x10, 0x01, 0x00, 0x00,
        0x00,
    ];
    let at = bytes
        .windows(PRIMER.len())
        .position(|w| w == PRIMER)
        .expect("a Primer Pack");
    assert!(at < 1024, "the header partition's Primer Pack");
    bytes[at..at + 16].copy_from_slice(&FILL);
    let pkg = package_with(TT_PACKAGE, TT_IMAGE, &bytes);
    for (core, edition) in ST377_1_OF_CORE {
        let (issues, _) = validate_as(pkg.path(), Some(core));
        let code = format!("{edition}9.1/PrimerPackNotFirst");
        assert!(
            !findings(&issues, &code, TT_IMAGE).is_empty(),
            "{core:?}: {issues:#?}"
        );
    }
    let (issues, _) = validate_as(pkg.path(), Some(CoreSpecTarget::St2067_2_2013));
    assert!(issues
        .iter()
        .any(|i| i.code == "ST377-1:2011-Am1-Am2:9.1/PrimerPackNotFirst"));
    let (issues, _) = validate_as(pkg.path(), Some(CoreSpecTarget::St2067_2_2016));
    assert!(issues
        .iter()
        .any(|i| i.code == "ST377-1:2011:9.1/PrimerPackNotFirst"));
}
