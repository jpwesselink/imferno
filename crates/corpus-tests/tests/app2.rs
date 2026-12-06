//! Application #2 (ST 2067-20) against the vendored corpus, and the
//! ST 2067-20 rules App #2E 2014/2016 (ST 2067-21 §4.1) incorporate.
//!
//! The `Application2/` CPLs declare `http://www.smpte-ra.org/schemas/2067-20/2013`
//! (one declares ST 2067-21:2014); `Application2Extended/` declare
//! ST 2067-21:2014 or :2016. Each `_…Error` variant changes one item of the
//! baseline CPL.

use corpus_tests::{corpus_dir, read_cpl};
use imferno_core::validation::validate_cpl_with_builtin_registry;
use imferno_core::ValidationIssue;

const BLACKL: &str = "CPL_BLACKL_202_1080p_REC709_178_ENG_fe8cf2f4-1bcd-4145-8f72-6775af4038c4";
const APP2_2013: &str = "http://www.smpte-ra.org/schemas/2067-20/2013";
const APP2E_2014: &str = "http://www.smpte-ra.org/schemas/2067-21/2014";

fn validate(rel: &str) -> Vec<ValidationIssue> {
    validate_cpl_with_builtin_registry(&read_cpl(rel))
}

fn validate_xml(xml: &str) -> Vec<ValidationIssue> {
    let cpl = imferno_core::cpl::parse_cpl(xml).expect("CPL parses");
    validate_cpl_with_builtin_registry(&cpl)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(corpus_dir().join(rel)).expect("readable")
}

/// Codes of the findings of one spec (`ST2067-20`, `ST2067-21`).
fn codes(issues: &[ValidationIssue], spec: &str) -> Vec<String> {
    let mut v: Vec<String> = issues
        .iter()
        .filter(|i| i.code.starts_with(&format!("{spec}:")))
        .map(|i| i.code.clone())
        .collect();
    v.sort();
    v
}

fn has(issues: &[ValidationIssue], code: &str) -> bool {
    issues.iter().any(|i| i.code == code)
}

// ── Application #2 ───────────────────────────────────────────────────────────

#[test]
fn app2_2013_baseline_is_validated_and_clean() {
    let issues = validate(&format!("Application2/{BLACKL}.xml"));
    assert!(
        !has(&issues, "IMFERNO:Package/ApplicationProfileNotValidated"),
        "an ST 2067-20 CPL is validated: {issues:#?}"
    );
    assert_eq!(codes(&issues, "ST2067-20"), Vec::<String>::new());
}

#[test]
fn app2_2016_baseline_is_validated() {
    let issues = validate("Application2/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml");
    assert!(!has(
        &issues,
        "IMFERNO:Package/ApplicationProfileNotValidated"
    ));
}

#[test]
fn app2_black_ref_level_outside_table_12() {
    let issues = validate(&format!("Application2/{BLACKL}_QuantizationError.xml"));
    assert_eq!(
        codes(&issues, "ST2067-20"),
        ["ST2067-20:2013:6.1.2.3.3/BlackRefLevel"]
    );
}

#[test]
fn app2_component_depth_missing() {
    let issues = validate(&format!(
        "Application2/{BLACKL}_SubDescriptorError_componentDepth_missing.xml"
    ));
    assert!(has(&issues, "ST2067-20:2013:6.1.2.3.1/ComponentDepth"));
}

#[test]
fn app2e_2016_component_depth_missing() {
    let xml = at_30000_1001(&read(&format!(
        "Application2/{BLACKL}_SubDescriptorError_componentDepth_missing.xml"
    )))
    .replace(APP2_2013, "http://www.smpte-ra.org/schemas/2067-21/2016");
    let issues = validate_xml(&xml);
    assert!(
        has(&issues, "ST2067-20:2016:6.1.2.3.1/ComponentDepth"),
        "{issues:#?}"
    );
}

#[test]
fn app2_ref_levels_do_not_match_component_depth() {
    let issues = validate(&format!(
        "Application2/{BLACKL}_SubDescriptorError_componentDepth_mismatch.xml"
    ));
    for code in [
        "ST2067-20:2013:6.1.2.3.3/BlackRefLevel",
        "ST2067-20:2013:6.1.2.3.3/WhiteRefLevel",
        "ST2067-20:2013:6.1.2.3.3/ColorRange",
    ] {
        assert!(has(&issues, code), "{code}: {issues:#?}");
    }
}

#[test]
fn app2_interlaced_4_4_4_fits_no_table_2_column() {
    let issues = validate(&format!("Application2/{BLACKL}_InterlaceError.xml"));
    assert!(has(&issues, "ST2067-20:2013:5.1.2/ImageCharacteristics"));
}

#[test]
fn app2_interlaced_4_2_2_fits_table_2() {
    // Table 8: interlaced StoredHeight is half the image frame height, so
    // StoredHeight 1080 is a 2160-line frame, outside 1..1080.
    let xml = read(&format!("Application2/{BLACKL}_Interlace.xml"));
    let issues = validate_xml(&xml);
    assert!(has(&issues, "ST2067-20:2013:5.1.2/ImageCharacteristics"));
    // As a 1080-line interlaced frame (two 540-line fields) it fits the
    // interlaced column; the SampleRate 60000/1001 is the field rate.
    let xml = xml.replace(
        "<m:StoredHeight>1080</m:StoredHeight>",
        "<m:StoredHeight>540</m:StoredHeight>",
    );
    let issues = validate_xml(&xml);
    assert!(!has(&issues, "ST2067-20:2013:5.1.2/ImageCharacteristics"));
}

#[test]
fn app2_vertical_subsampling_and_frame_rate() {
    let issues = validate(&format!("Application2/{BLACKL}_SamplingError.xml"));
    assert!(has(&issues, "ST2067-20:2013:6.1.2.3.1/VerticalSubsampling"));
    assert!(has(&issues, "ST2067-20:2013:5.1.2/ImageCharacteristics"));
}

#[test]
fn app2_stored_width_zero_is_outside_table_2() {
    let issues = validate(&format!("Application2/{BLACKL}_StoredWidthError.xml"));
    assert!(has(&issues, "ST2067-20:2013:5.1.2/ImageCharacteristics"));
}

#[test]
fn app2_non_jpeg2000_coding() {
    let issues = validate(&format!("Application2/{BLACKL}_EssenceCodingError.xml"));
    assert!(has(&issues, "ST2067-20:2013:6.1.2/J2KRequired"));
}

#[test]
fn app2_missing_cdci_items() {
    let issues = validate(&format!("Application2/{BLACKL}_RGBAError1.xml"));
    assert!(has(
        &issues,
        "ST2067-20:2013:6.1.2.3.2/HorizontalSubsampling"
    ));
    assert!(has(&issues, "ST2067-20:2013:6.1.2.3.1/RefLevelMissing"));
}

#[test]
fn app2_unknown_coding_equations() {
    let issues = validate(&format!("Application2/{BLACKL}_CodingEquationError.xml"));
    assert_eq!(
        codes(&issues, "ST2067-20"),
        ["ST2067-20:2013:6.1.2.1.6/CodingEquations"]
    );
}

#[test]
fn app2_unknown_colorimetry_items() {
    let issues = validate(&format!("Application2/{BLACKL}_ColorError.xml"));
    for code in [
        "ST2067-20:2013:6.1.2.1.5/TransferCharacteristic",
        "ST2067-20:2013:6.1.2.1.6/CodingEquations",
        "ST2067-20:2013:6.1.2.1.7/ColorPrimaries",
    ] {
        assert!(has(&issues, code), "{code}: {issues:#?}");
    }
}

#[test]
fn app2_missing_jpeg2000_sub_descriptor() {
    let issues = validate(&format!("Application2/{BLACKL}_SubDescriptorError.xml"));
    assert!(has(
        &issues,
        "ST2067-20:2013:6.1.2.4.1/Jpeg2000SubDescriptor"
    ));
}

#[test]
fn app2_missing_j2c_layout() {
    let issues = validate(&format!("Application2/{BLACKL}_J2CLayoutError.xml"));
    assert!(has(&issues, "ST2067-20:2013:6.1.2.4.1/J2CLayout"));
}

/// ST 2067-20 §7.4: 48 kHz audio at 30000/1001 gives 1601.6 samples per
/// edit unit, so each Segment lasts a multiple of 5 edit units; the
/// baseline segment is 7148.
fn at_30000_1001(xml: &str) -> String {
    xml.replace("24000 1001", "30000 1001")
        .replace("24000/1001", "30000/1001")
}

#[test]
fn app2_segment_duration_multiple() {
    let xml = at_30000_1001(&read(&format!("Application2/{BLACKL}.xml")));
    let issues = validate_xml(&xml);
    assert!(has(&issues, "ST2067-20:2013:7.4/SegmentDurationMultiple"));
}

#[test]
fn app2_application_identification_is_a_list() {
    // A pinned or dispatched App #2 validator on a CPL that does not list
    // its value: AppIdMismatch (§7.1).
    let xml = read(&format!("Application2/{BLACKL}.xml"))
        .replace(APP2_2013, &format!("{APP2_2013} http://example.com/other"));
    let issues = validate_xml(&xml);
    assert!(!has(&issues, "ST2067-20:2013:7.1/AppIdMismatch"));
}

#[test]
fn app2_validator_on_a_cpl_without_its_value_reports_app_id_mismatch() {
    // The App #2 2013 validator, run on a CPL that declares only another
    // application: AppIdMismatch (§7.1).
    let xml =
        read(&format!("Application2/{BLACKL}.xml")).replace(APP2_2013, "http://example.com/other");
    let cpl = imferno_core::cpl::parse_cpl(&xml).expect("CPL parses");
    let issues = imferno_core::validation::App2::new(imferno_core::validation::App2Edition::V2013)
        .validate(&cpl);
    assert!(
        has(&issues, "ST2067-20:2013:7.1/AppIdMismatch"),
        "{issues:#?}"
    );
}

#[test]
fn app2_rgba_component_refs_outside_table_10_are_reported() {
    // An App #2 2013 CPL whose RGBA descriptor has 64/1023, which is in no
    // row of ST 2067-20 Table 10.
    let xml = read(RGBA_2016)
        .replace("http://www.smpte-ra.org/schemas/2067-21/2016", APP2_2013)
        .replace(
            "<r1:ComponentMaxRef>4095</r1:ComponentMaxRef>",
            "<r1:ComponentMaxRef>1023</r1:ComponentMaxRef>",
        )
        .replace(
            "<r1:ComponentMinRef>0</r1:ComponentMinRef>",
            "<r1:ComponentMinRef>64</r1:ComponentMinRef>",
        );
    let issues = validate_xml(&xml);
    assert!(
        has(&issues, "ST2067-20:2013:6.1.2.2.2/ComponentRefValues"),
        "{:#?}",
        codes(&issues, "ST2067-20")
    );
}

// ── App #2E 2014 / 2016 apply ST 2067-20:2013 / :2016 ─────────────────────────

#[test]
fn app2e_2014_applies_st2067_20_2013_segment_duration() {
    let xml =
        at_30000_1001(&read(&format!("Application2/{BLACKL}.xml"))).replace(APP2_2013, APP2E_2014);
    let issues = validate_xml(&xml);
    assert!(
        has(&issues, "ST2067-20:2013:7.4/SegmentDurationMultiple"),
        "{issues:#?}"
    );
}

#[test]
fn app2e_2014_applies_st2067_20_2013_descriptor_items() {
    let issues = validate(&format!(
        "Application2Extended/{BLACKL}_QuantizationError.xml"
    ));
    assert_eq!(
        codes(&issues, "ST2067-20"),
        ["ST2067-20:2013:6.1.2.3.3/BlackRefLevel"]
    );
    // This CPL is 4096 x 2160. ST 2067-21:2014 Table 2 allows widths of
    // 1..3840 only, and ST 2067-20 Table 2 does not allow it either, so the
    // image characteristics are reported.
    let issues = validate(&format!("Application2Extended/{BLACKL}_4k.xml"));
    assert!(has(&issues, "ST2067-20:2013:5.1.2/ImageCharacteristics"));
    // The App #2E 2014 colorimetry systems keep their own rules.
    let issues = validate(&format!(
        "Application2Extended/{BLACKL}_CodingEquationError.xml"
    ));
    assert_eq!(codes(&issues, "ST2067-20"), Vec::<String>::new());
}

#[test]
fn app2e_2014_non_jpeg2000_coding() {
    let issues = validate(&format!("Application2Extended/{BLACKL}_CodecError.xml"));
    assert!(has(&issues, "ST2067-20:2013:6.1.2/J2KRequired"));
    let issues = validate(&format!(
        "Application2Extended/{BLACKL}_EssenceCodingError.xml"
    ));
    assert!(has(
        &issues,
        "ST2067-20:2013:6.1.2.1.8/PictureEssenceCoding"
    ));
}

#[test]
fn app2e_2014_baseline_stays_clean() {
    let issues = validate(&format!("Application2Extended/{BLACKL}.xml"));
    assert_eq!(codes(&issues, "ST2067-20"), Vec::<String>::new());
    assert_eq!(codes(&issues, "ST2067-21"), Vec::<String>::new());
}

#[test]
fn app2e_2016_applies_st2067_20_2016() {
    let xml = at_30000_1001(&read(&format!("Application2/{BLACKL}.xml")))
        .replace(APP2_2013, "http://www.smpte-ra.org/schemas/2067-21/2016");
    let issues = validate_xml(&xml);
    assert!(
        has(&issues, "ST2067-20:2016:7.4/SegmentDurationMultiple"),
        "{issues:#?}"
    );
    assert!(!codes(&issues, "ST2067-20")
        .iter()
        .any(|c| c.starts_with("ST2067-20:2013")));
}

const RGBA_2016: &str =
    "Application2/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85_rgba_coding_equation.xml";

#[test]
fn app2e_2016_component_refs_cover_table_6_and_st2067_20_table_10() {
    // 12-bit QE.2 (0/4095): ST 2067-21:2016 Table 6.
    let xml = read(RGBA_2016);
    let issues = validate_xml(&xml);
    assert!(!has(&issues, "ST2067-21:2016:6.2/ComponentRefValues"));
    // 10-bit QE.2 (0/1023): ST 2067-20 Table 10, which 2016 §6.2 names.
    let ten_bit = xml.replace(
        "<r1:ComponentMaxRef>4095</r1:ComponentMaxRef>",
        "<r1:ComponentMaxRef>1023</r1:ComponentMaxRef>",
    );
    assert!(!has(
        &validate_xml(&ten_bit),
        "ST2067-21:2016:6.2/ComponentRefValues"
    ));
    // 64/1023 is in neither table; 2016 §6.2 reports it, not ST 2067-20.
    let bad = ten_bit.replace(
        "<r1:ComponentMinRef>0</r1:ComponentMinRef>",
        "<r1:ComponentMinRef>64</r1:ComponentMinRef>",
    );
    let issues = validate_xml(&bad);
    assert!(has(&issues, "ST2067-21:2016:6.2/ComponentRefValues"));
    assert!(!has(&issues, "ST2067-20:2016:6.1.2.2.2/ComponentRefValues"));
}

#[test]
fn a_cpl_listing_app2_and_app2e_2016_gets_each_st2067_20_finding_once() {
    let rel = "Application2/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml";
    let count = |issues: &[ValidationIssue]| {
        issues
            .iter()
            .filter(|i| i.code == "ST2067-20:2016:6.1.2.1.1/DisplayF2Offset")
            .count()
    };
    let alone = count(&validate(rel));
    assert!(alone > 0);
    let both = read(rel).replace(
        ">http://www.smpte-ra.org/schemas/2067-20/2016<",
        ">http://www.smpte-ra.org/schemas/2067-20/2016 http://www.smpte-ra.org/schemas/2067-21/2016<",
    );
    assert_eq!(count(&validate_xml(&both)), alone);
}
