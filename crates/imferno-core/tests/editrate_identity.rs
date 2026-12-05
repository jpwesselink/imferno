//! Review theme 9: edit rates and identity (CPL ↔ MXF).
//!
//! ST 2067-2 §6.4 (Composition Edit Rate), §6.3.1 / §6.3.2 (Resource
//! EditRate against the essence), §6.7 (ContentVersion, 2013/2016),
//! §5.3.5 Table 6 (Reference Image Edit Rate), §6.5 / §7.2 / §7.3.1
//! (Track File identity against the Top-level File Package UID), §4.2 and
//! §7.3.1 (UUID versions); ST 2067-201 §6.2 (IAB Resource EditRate against
//! the descriptor SampleRate); ST 2067-202 §6 (ISXD edit rate equality as
//! rationals). Real CPLs and packages from `test-data/`, edited per case.

use std::path::{Path, PathBuf};

use imferno_core::catalogue::{imferno, st2067_2, st2067_201, st2067_202};
use imferno_core::cpl::parse_cpl;
use imferno_core::package::{read_dir, Imferno, ValidationOptions};
use imferno_core::validation::{
    validate_cpl, validate_cpl_with_registry, ConfigurableValidatorRegistry, CoreSpecTarget,
    ValidatorSelection,
};
use imferno_core::{Severity, ValidationIssue, ValidationReport};

const MERIDIAN: &str = "MERIDIAN_161006";
const MERIDIAN_CPL: &str = "CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml";
const IAB_CPL: &str = "IAB/CompleteIMP/CPL_e0265fda-cb35-4e35-a4e4-4f44d82d2a52.xml";
const ISXD_CPL: &str = "ISXD/CompleteIMP/CPL_ISXD_TEST_1.xml";
const INTERLACE_CPL: &str = "Application2Extended/CPL_BLACKL_202_1080p_REC709_178_ENG_fe8cf2f4-1bcd-4145-8f72-6775af4038c4_Interlace.xml";

fn test_data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-data")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(test_data().join(rel)).unwrap()
}

fn meridian_cpl() -> String {
    read(&format!("{MERIDIAN}/{MERIDIAN_CPL}"))
}

/// `xml` with the `n`-th (0-based) occurrence of `from` replaced; it must occur.
fn replace_nth(xml: &str, from: &str, to: &str, n: usize) -> String {
    let (at, _) = xml
        .match_indices(from)
        .nth(n)
        .unwrap_or_else(|| panic!("occurrence {n} of {from:?} not found"));
    format!("{}{to}{}", &xml[..at], &xml[at + from.len()..])
}

fn issues(xml: &str) -> Vec<ValidationIssue> {
    validate_cpl(&parse_cpl(xml).expect("CPL parses"))
}

fn issues_pinned(xml: &str, core: CoreSpecTarget) -> Vec<ValidationIssue> {
    let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
        core_spec: Some(core),
        ..Default::default()
    });
    validate_cpl_with_registry(&parse_cpl(xml).expect("CPL parses"), &registry)
}

fn with<'a, E: imferno_core::diagnostics::Edition>(
    issues: &'a [ValidationIssue],
    rule: &imferno_core::diagnostics::Rule<E>,
) -> Vec<&'a ValidationIssue> {
    issues.iter().filter(|i| i.is(rule)).collect()
}

// ── H21: Composition Edit Rate vs the Main Image edit rate (§6.4) ────────────

#[test]
fn composition_edit_rate_differing_from_main_image_is_reported() {
    let clean = issues(&meridian_cpl());
    assert!(with(&clean, &st2067_2::CompositionEditRateMismatch).is_empty());

    // The CPL EditRate is the first <EditRate>, after the EssenceDescriptorList.
    let xml = replace_nth(
        &meridian_cpl(),
        "<EditRate>60000 1001</EditRate>",
        "<EditRate>30000 1001</EditRate>",
        0,
    );
    let found = issues(&xml);
    let hits = with(&found, &st2067_2::CompositionEditRateMismatch);
    assert_eq!(hits.len(), 1, "{found:#?}");
    assert_eq!(hits[0].severity, Severity::Error);
    assert_eq!(
        hits[0].code,
        "ST2067-2:2013:6.4/CompositionEditRateMismatch"
    );
    assert!(
        hits[0].full_text().contains("30000/1001"),
        "{}",
        hits[0].message
    );
    assert!(
        hits[0].full_text().contains("60000/1001"),
        "{}",
        hits[0].message
    );
}

// ── H22: Resource EditRate vs the essence rate (§6.3.1, §6.3.2) ─────────────

#[test]
fn audio_resource_edit_rate_differing_from_audio_sample_rate_is_reported() {
    let clean = issues(&meridian_cpl());
    assert!(with(&clean, &st2067_2::AudioEditRateMismatch).is_empty());

    let xml = replace_nth(
        &meridian_cpl(),
        "<EditRate>48000 1</EditRate>",
        "<EditRate>96000 1</EditRate>",
        0,
    );
    let found = issues(&xml);
    let hits = with(&found, &st2067_2::AudioEditRateMismatch);
    assert_eq!(hits.len(), 1, "{found:#?}");
    assert_eq!(hits[0].code, "ST2067-2:2013:6.3.2/AudioEditRateMismatch");
    assert!(
        hits[0].full_text().contains("96000/1"),
        "{}",
        hits[0].message
    );
    assert!(
        hits[0].full_text().contains("48000/1"),
        "{}",
        hits[0].message
    );
}

#[test]
fn image_resource_edit_rate_differing_from_sample_rate_is_reported() {
    let clean = issues(&meridian_cpl());
    assert!(with(&clean, &st2067_2::MainImageEditRateMismatch).is_empty());

    // CPL and Main Image Resource at 30000/1001 on 60000/1001 essence.
    let xml = meridian_cpl().replace(
        "<EditRate>60000 1001</EditRate>",
        "<EditRate>30000 1001</EditRate>",
    );
    let found = issues(&xml);
    let hits = with(&found, &st2067_2::MainImageEditRateMismatch);
    assert_eq!(hits.len(), 1, "{found:#?}");
    assert_eq!(
        hits[0].code,
        "ST2067-2:2013:6.3.1/MainImageEditRateMismatch"
    );
    assert!(
        hits[0].full_text().contains("60000/1001"),
        "{}",
        hits[0].message
    );
    // The Composition Edit Rate equals the Resource EditRate: §6.4 holds.
    assert!(with(&found, &st2067_2::CompositionEditRateMismatch).is_empty());
}

/// Working-group resolution #33: SeparateFields essence may
/// carry the field rate as SampleRate, twice the frame rate.
#[test]
fn interlaced_sample_rate_at_field_rate_is_accepted() {
    let xml = read(INTERLACE_CPL);
    assert!(
        xml.contains("SeparateFields") && xml.contains("<m:SampleRate>60000 1001</m:SampleRate>")
    );
    let found = issues(&xml);
    assert!(
        with(&found, &st2067_2::MainImageEditRateMismatch).is_empty(),
        "{found:#?}"
    );
    // Not for progressive essence.
    let progressive = xml.replace("SeparateFields", "FullFrame");
    let found = issues(&progressive);
    assert_eq!(
        with(&found, &st2067_2::MainImageEditRateMismatch).len(),
        1,
        "{found:#?}"
    );
}

// ── H23: ContentVersion (§6.7, 2013 and 2016) ──────────────────────────────

fn without_content_version(xml: &str) -> String {
    let start = xml.find("<ContentVersionList>").unwrap();
    let end = xml.find("</ContentVersionList>").unwrap() + "</ContentVersionList>".len();
    format!("{}{}", &xml[..start], &xml[end..])
}

#[test]
fn missing_content_version_is_reported_in_2013_and_2016_only() {
    let clean = issues(&meridian_cpl());
    assert!(with(&clean, &st2067_2::ContentVersionMissing).is_empty());

    let xml = without_content_version(&meridian_cpl());
    let found = issues(&xml);
    let hits = with(&found, &st2067_2::ContentVersionMissing);
    assert_eq!(hits.len(), 1, "{found:#?}");
    assert_eq!(hits[0].code, "ST2067-2:2013:6.7/ContentVersionMissing");

    let found = issues_pinned(&xml, CoreSpecTarget::St2067_2_2016);
    assert_eq!(with(&found, &st2067_2::ContentVersionMissing).len(), 1);
    let found = issues_pinned(&xml, CoreSpecTarget::St2067_2_2020);
    assert!(
        with(&found, &st2067_2::ContentVersionMissing).is_empty(),
        "2020 §6.7 dropped the requirement: {found:#?}"
    );
}

// ── H24: Reference Image Edit Rate (§5.3.5 Table 6) ─────────────────────────

#[test]
fn reference_image_edit_rate_missing_or_unequal_is_reported_per_edition() {
    let clean = issues(&meridian_cpl());
    assert!(with(&clean, &st2067_2::ReferenceImageEditRateMissing).is_empty());
    assert!(with(&clean, &st2067_2::ReferenceImageEditRateMismatch).is_empty());

    let tag = " <r1:ReferenceImageEditRate>60000/1001</r1:ReferenceImageEditRate>\n";
    let missing = meridian_cpl().replace(tag, "");
    assert_ne!(missing, meridian_cpl());
    let found = issues(&missing);
    let hits = with(&found, &st2067_2::ReferenceImageEditRateMissing);
    assert_eq!(hits.len(), 1, "{found:#?}");
    assert_eq!(hits[0].severity, Severity::Error);
    // 2016 and 2020: "Should be present".
    for core in [CoreSpecTarget::St2067_2_2016, CoreSpecTarget::St2067_2_2020] {
        let found = issues_pinned(&missing, core);
        let hits = with(&found, &st2067_2::ReferenceImageEditRateMissing);
        assert_eq!(hits.len(), 1, "{found:#?}");
        assert_eq!(hits[0].severity, Severity::Warning);
    }

    let unequal = meridian_cpl().replace(
        "<r1:ReferenceImageEditRate>60000/1001<",
        "<r1:ReferenceImageEditRate>24/1<",
    );
    let found = issues(&unequal);
    let hits = with(&found, &st2067_2::ReferenceImageEditRateMismatch);
    assert_eq!(hits.len(), 1, "{found:#?}");
    assert_eq!(
        hits[0].code,
        "ST2067-2:2013:5.3.5/ReferenceImageEditRateMismatch"
    );
    // 2016 and 2020 drop the equality.
    for core in [CoreSpecTarget::St2067_2_2016, CoreSpecTarget::St2067_2_2020] {
        let found = issues_pinned(&unequal, core);
        assert!(with(&found, &st2067_2::ReferenceImageEditRateMismatch).is_empty());
    }
}

/// An unparseable optional ReferenceImageEditRate does not make the whole
/// CPL fail to deserialize: the CPL still parses and other checks still run.
#[test]
fn unparseable_reference_image_edit_rate_does_not_fail_the_cpl() {
    let xml = replace_nth(
        &meridian_cpl(),
        "0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85",
        "0eb3d1b9-b77b-1d3f-bbe5-7c69b15dca85",
        0,
    )
    .replace(
        "<r1:ReferenceImageEditRate>60000/1001<",
        "<r1:ReferenceImageEditRate>0/0<",
    );
    assert!(xml.contains(">0/0<"));
    let cpl = parse_cpl(&xml).expect("CPL with an unparseable optional rate parses");
    let found = validate_cpl(&cpl);
    assert_eq!(
        with(&found, &st2067_2::UuidNotVersion4).len(),
        1,
        "{found:#?}"
    );
    // The malformed value is not lost: one finding names it.
    let hits = with(&found, &st2067_2::ReferenceImageEditRateMissing);
    assert_eq!(hits.len(), 1, "{found:#?}");
    assert!(
        hits[0].full_text().contains("\"0/0\""),
        "{}",
        hits[0].message
    );
    assert!(with(&found, &st2067_2::ReferenceImageEditRateMismatch).is_empty());
}

// ── H38: IAB Resource EditRate vs descriptor SampleRate (ST 2067-201 §6.2) ──

#[test]
fn iab_resource_edit_rate_differing_from_descriptor_sample_rate_is_reported() {
    let xml = read(IAB_CPL);
    let clean = issues(&xml);
    assert!(with(&clean, &st2067_201::ResourceEditRateNotSampleRate).is_empty());

    // The IABEssenceDescriptor is the third EssenceDescriptor.
    let xml = replace_nth(
        &xml,
        "<r1:SampleRate>24000/1001</r1:SampleRate>",
        "<r1:SampleRate>25/1</r1:SampleRate>",
        1,
    );
    let found = issues(&xml);
    let hits = with(&found, &st2067_201::ResourceEditRateNotSampleRate);
    assert_eq!(hits.len(), 1, "{found:#?}");
    assert!(hits[0].full_text().contains("25/1"), "{}", hits[0].message);
    assert!(
        hits[0].full_text().contains("24000/1001"),
        "{}",
        hits[0].message
    );
}

// ── M2: ISXD edit rates compared as rationals (ST 2067-202 §6) ──────────────

#[test]
fn isxd_edit_rate_equal_as_rational_is_not_reported() {
    let xml = read(ISXD_CPL);
    // The ISXD Resource is the last <EditRate>24000 1001</EditRate>.
    let n = xml.matches("<EditRate>24000 1001</EditRate>").count();
    let xml = replace_nth(
        &xml,
        "<EditRate>24000 1001</EditRate>",
        "<EditRate>48000 2002</EditRate>",
        n - 1,
    );
    let found = issues(&xml);
    assert!(
        with(&found, &st2067_202::EditRateMismatch).is_empty(),
        "48000/2002 equals 24000/1001: {found:#?}"
    );
    assert!(with(&found, &st2067_2::VirtualTrackEditRate).is_empty());
    // A different rate still is.
    let xml = xml.replace(
        "<EditRate>48000 2002</EditRate>",
        "<EditRate>48000 1001</EditRate>",
    );
    assert_eq!(with(&issues(&xml), &st2067_202::EditRateMismatch).len(), 1);
}

// ── M22: UUID versions (§4.2, §7.3.1) ───────────────────────────────────────

#[test]
fn cpl_id_and_key_id_that_are_not_version_4_are_reported() {
    let clean = issues(&meridian_cpl());
    assert!(with(&clean, &st2067_2::UuidNotVersion4).is_empty());

    let xml = replace_nth(
        &meridian_cpl(),
        "0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85",
        "0eb3d1b9-b77b-1d3f-bbe5-7c69b15dca85",
        0,
    )
    .replace(
        "<TrackFileId>urn:uuid:9fcb24c4-5c57-4082-a694-7470d5168aa4</TrackFileId>",
        "<TrackFileId>urn:uuid:9fcb24c4-5c57-4082-a694-7470d5168aa4</TrackFileId>\n\
         <KeyId>urn:uuid:6ba7b810-9dad-11d1-80b4-00c04fd430c8</KeyId>",
    );
    let found = issues(&xml);
    let hits = with(&found, &st2067_2::UuidNotVersion4);
    assert_eq!(hits.len(), 2, "{found:#?}");
    assert!(hits
        .iter()
        .any(|i| i.full_text().contains("0eb3d1b9-b77b-1d3f")));
    assert!(hits
        .iter()
        .any(|i| i.full_text().contains("6ba7b810-9dad-11d1")));
}

// ── Package level: H4 (Track File identity) and M22 (Asset Ids) ─────────────

/// Copy the XML files of a test-data package into a fresh directory.
fn copy_xml(name: &str) -> tempfile::TempDir {
    let dir = tempfile::TempDir::new().unwrap();
    for entry in std::fs::read_dir(test_data().join(name)).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "xml") {
            std::fs::copy(&path, dir.path().join(path.file_name().unwrap())).unwrap();
        }
    }
    dir
}

fn edit_all(dir: &Path, from: &str, to: &str) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "xml") {
            let xml = std::fs::read_to_string(&path).unwrap();
            std::fs::write(&path, xml.replace(from, to)).unwrap();
        }
    }
}

fn validate(dir: &Path) -> ValidationReport {
    Imferno::parse(read_dir(dir).unwrap())
        .expect("parse")
        .validate(&ValidationOptions::default())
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

fn count<E: imferno_core::diagnostics::Edition>(
    report: &ValidationReport,
    rule: &imferno_core::diagnostics::Rule<E>,
) -> usize {
    all(report).into_iter().filter(|i| i.is(rule)).count()
}

/// The tracked audio fixture: Top-level File Package UID material number
/// 2d74e41a-1761-41d2-783a-d3e5ce3e3eb0.
fn audio_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mxf/audio1.mxf")
}
const MERIDIAN_AUDIO_ID: &str = "9fcb24c4-5c57-4082-a694-7470d5168aa4";
const AUDIO1_MATERIAL: &str = "2d74e41a-1761-41d2-783a-d3e5ce3e3eb0";
const MERIDIAN_AUDIO_MXF: &str = "161006_ENG-51_00.mxf";

#[test]
fn track_file_whose_ids_differ_from_its_package_uid_is_reported() {
    // Meridian's XML with the tracked audio1.mxf as its audio track file:
    // PKL, Asset Map and CPL say 9fcb24c4…, the MXF says 2d74e41a….
    let dir = copy_xml(MERIDIAN);
    std::fs::copy(
        audio_fixture(),
        dir.path().join(asset_path(MERIDIAN, MERIDIAN_AUDIO_MXF)),
    )
    .unwrap();
    let report = validate(dir.path());
    let pkl: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.is(&st2067_2::AssetIdPackageUidMismatch))
        .collect();
    assert_eq!(pkl.len(), 1, "{:#?}", all(&report));
    assert_eq!(pkl[0].code, "ST2067-2:2013:7.2/AssetIdPackageUidMismatch");
    assert!(
        pkl[0].full_text().contains(MERIDIAN_AUDIO_ID),
        "{}",
        pkl[0].message
    );
    assert!(
        pkl[0].full_text().contains(AUDIO1_MATERIAL),
        "{}",
        pkl[0].message
    );
    let cpl: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.is(&st2067_2::TrackFileIdPackageUidMismatch))
        .collect();
    assert_eq!(cpl.len(), 1, "{:#?}", all(&report));
    assert_eq!(
        cpl[0].code,
        "ST2067-2:2013:6.5/TrackFileIdPackageUidMismatch"
    );
    assert!(
        cpl[0].full_text().contains(AUDIO1_MATERIAL),
        "{}",
        cpl[0].message
    );
    assert_eq!(count(&report, &st2067_2::PackageUidForm), 0);
    assert_eq!(count(&report, &imferno::TrackFileIdentityNotValidated), 0);

    // With the Ids made to match the MXF, nothing is reported.
    edit_all(dir.path(), MERIDIAN_AUDIO_ID, AUDIO1_MATERIAL);
    let report = validate(dir.path());
    assert_eq!(
        count(&report, &st2067_2::AssetIdPackageUidMismatch),
        0,
        "{:#?}",
        all(&report)
    );
    assert_eq!(count(&report, &st2067_2::TrackFileIdPackageUidMismatch), 0);
}

/// A File Package UID that does not start with the IMF UMID label
/// (ST 2067-2 §5.1.5) is reported.
#[test]
fn track_file_whose_package_uid_is_not_in_imf_form_is_reported() {
    let dir = copy_xml(MERIDIAN);
    edit_all(dir.path(), MERIDIAN_AUDIO_ID, AUDIO1_MATERIAL);
    // Every UMID of the file with one byte of its label changed, so the
    // references between the packages still hold.
    let imf: [u8; 12] = [
        0x06, 0x0a, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x05, 0x01, 0x01, 0x0f, 0x20,
    ];
    let mut bytes = std::fs::read(audio_fixture()).unwrap();
    let mut changed = 0;
    for i in 0..bytes.len().saturating_sub(imf.len()) {
        if bytes[i..i + imf.len()] == imf {
            bytes[i + 11] = 0x10;
            changed += 1;
        }
    }
    assert!(changed > 0);
    std::fs::write(
        dir.path().join(asset_path(MERIDIAN, MERIDIAN_AUDIO_MXF)),
        bytes,
    )
    .unwrap();
    let report = validate(dir.path());
    assert_eq!(
        count(&report, &st2067_2::PackageUidForm),
        1,
        "{:#?}",
        all(&report)
    );
}

#[test]
fn track_file_whose_package_uid_cannot_be_read_is_not_fully_validated() {
    let dir = copy_xml(MERIDIAN);
    // Not MXF at all: no header metadata to read.
    std::fs::write(
        dir.path().join(asset_path(MERIDIAN, MERIDIAN_AUDIO_MXF)),
        b"not an MXF file",
    )
    .unwrap();
    let report = validate(dir.path());
    assert_eq!(
        count(&report, &imferno::TrackFileIdentityNotValidated),
        1,
        "{:#?}",
        all(&report)
    );
    assert!(!report.is_fully_validated);
    assert_eq!(count(&report, &st2067_2::AssetIdPackageUidMismatch), 0);
}

/// Real material: the ID_MISMATCH sample package lists the image track file
/// under …0bf9, while its Top-level File Package UID ends in …0bf8 (review
/// H4, B1-4/B3-5). Needs the fetched MXF fixtures.
#[test]
fn id_mismatch_package_reports_the_track_file_asset_id() {
    let pkg = test_data().join("MERIDIAN_161006_ID_MISMATCH");
    if !pkg.join(asset_path(MERIDIAN, "161006_00.mxf")).exists() {
        assert!(
            std::env::var_os("CI").is_none(),
            "MXF fixtures of {} are missing in CI",
            pkg.display()
        );
        eprintln!("skipping: MXF fixtures not fetched (scripts/fetch-test-data.sh)");
        return;
    }
    let report = validate(&pkg);
    let hits: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.is(&st2067_2::AssetIdPackageUidMismatch))
        .collect();
    assert_eq!(hits.len(), 1, "{:#?}", all(&report));
    assert!(hits[0]
        .full_text()
        .contains("61d91654-2650-4abf-abbc-ad2c7f640bf9"));
    assert!(hits[0]
        .full_text()
        .contains("61d91654-2650-4abf-abbc-ad2c7f640bf8"));

    // The good package: nothing.
    let good = test_data().join(MERIDIAN);
    let report = validate(&good);
    assert_eq!(
        count(&report, &st2067_2::AssetIdPackageUidMismatch),
        0,
        "{:#?}",
        all(&report)
    );
    assert_eq!(count(&report, &st2067_2::TrackFileIdPackageUidMismatch), 0);
    assert_eq!(count(&report, &st2067_2::PackageUidForm), 0);
    assert_eq!(count(&report, &imferno::TrackFileIdentityNotValidated), 0);
}

#[test]
fn packing_list_asset_id_that_is_not_version_4_is_reported() {
    let dir = copy_xml(MERIDIAN);
    let report = validate(dir.path());
    assert_eq!(
        count(&report, &st2067_2::UuidNotVersion4),
        0,
        "{:#?}",
        all(&report)
    );
    // The OPL asset, renamed to a version 1 UUID in the Asset Map and PKL.
    let (old, new) = (
        "8cf83c32-4949-4f00-b081-01e12b18932f",
        "8cf83c32-4949-1f00-b081-01e12b18932f",
    );
    edit_all(dir.path(), old, new);
    std::fs::rename(
        dir.path().join(format!("OPL_{old}.xml")),
        dir.path().join(format!("OPL_{new}.xml")),
    )
    .unwrap();
    let report = validate(dir.path());
    let hits: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.is(&st2067_2::UuidNotVersion4))
        .collect();
    assert_eq!(hits.len(), 1, "{:#?}", all(&report));
    assert_eq!(hits[0].code, "ST2067-2:2013:4.2/UuidNotVersion4");
    assert!(
        hits[0].full_text().contains("8cf83c32-4949-1f00"),
        "{}",
        hits[0].message
    );
}

/// The Packing List's own Id is not checked: whether the Packing List is an
/// asset under §4.2 is open (no Error without a clear SHALL).
#[test]
fn packing_list_id_that_is_not_version_4_is_not_reported() {
    let dir = copy_xml(MERIDIAN);
    let (old, new) = (
        "f5e93462-aed2-44ad-a4ba-2adb65823e7c",
        "f5e93462-aed2-14ad-a4ba-2adb65823e7c",
    );
    edit_all(dir.path(), old, new);
    std::fs::rename(
        dir.path().join(format!("PKL_{old}.xml")),
        dir.path().join(format!("PKL_{new}.xml")),
    )
    .unwrap();
    let report = validate(dir.path());
    assert_eq!(
        count(&report, &st2067_2::UuidNotVersion4),
        0,
        "{:#?}",
        all(&report)
    );
}

/// ST 2067-2:2016/2020 §7.3.1: an asset Table 19 does not list (a text/plain
/// sidecar) has a Type 5 Id. The SCM package's sidecar has a version 4 Id.
/// The package has no ApplicationIdentification: it is checked against
/// ST 2067-2:2020, whose Table 19 lists the SCM.
#[test]
fn non_table_19_asset_without_a_type_5_id_is_reported() {
    let dir = copy_xml("SCM/SidecarIMP");
    for entry in std::fs::read_dir(test_data().join("SCM/SidecarIMP")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e != "xml") {
            std::fs::copy(&path, dir.path().join(path.file_name().unwrap())).unwrap();
        }
    }
    let report = validate(dir.path());
    let hits: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.is(&st2067_2::AssetIdNotType5))
        .collect();
    assert!(!hits.is_empty(), "{:#?}", all(&report));
    assert!(
        hits.iter()
            .all(|i| i.code == "ST2067-2:2020:7.3.1/AssetIdNotType5"),
        "{hits:#?}"
    );
    assert!(
        hits.iter().any(|i| i
            .full_text()
            .contains("a0000000-0000-4000-8000-000000000005")),
        "{hits:#?}"
    );
    // Table 19 assets (the CPL, the SCM) are not.
    assert_eq!(
        count(&report, &st2067_2::UuidNotVersion4),
        0,
        "{:#?}",
        all(&report)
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
