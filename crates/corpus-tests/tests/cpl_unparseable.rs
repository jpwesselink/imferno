//! Review 2026-11, theme 8: unparseable CPLs and ApplicationIdentification.
//!
//! Each test starts from a real package in `test-data/` (XML only, so the
//! disk and MXF checks are skipped) and changes one thing in its CPL.
//!
//! - H1 (A7-3, A1-7b): a CPL imferno cannot read must not leave the package
//!   valid. ST 2067-3 §5.1: "Each Composition Playlist instance shall
//!   conform to the XML schema definitions ... found in this specification."
//! - H2 (A5-1): ST 2067-201 §5.9 "If present, the Electro-Spatial
//!   Formulation item of the IAB Essence Descriptor shall be set to a value
//!   of 15 (multi-channel mode default)." The RegXML symbol for 15 must parse.
//! - H18 (A1-7a, B2-4): ST 2067-2 §6.1 (2013, 2016, 2020): "The
//!   ExtensionProperties element of the Composition Playlist instance shall
//!   include a single instance of the ApplicationIdentification element".

use corpus_tests::{corpus_dir, errors, fully_validated_but_for_the_disk, validate_package};
use imferno_core::{Severity, ValidationIssue, ValidationReport};
use std::collections::HashMap;

#[path = "../../imferno-core/src/test_timing.rs"]
mod test_timing;

const HT: &str = "HT/IMP";
const HT_CPL: &str = "CPL_67be5fc8-87f1-4172-8d52-819ca14c7a20.xml";
const IAB: &str = "IAB/CompleteIMP";
const IAB_CPL: &str = "CPL_e0265fda-cb35-4e35-a4e4-4f44d82d2a52.xml";

/// The XML files of a corpus package, keyed by basename.
fn package(rel: &str) -> HashMap<String, String> {
    let dir = corpus_dir().join(rel);
    std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .filter_map(|e| {
            let path = e.ok()?.path();
            (path.extension()? == "xml").then(|| {
                (
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    std::fs::read_to_string(&path).unwrap(),
                )
            })
        })
        .collect()
}

/// `rel` with `from` replaced by `to` (exactly once) in its CPL `cpl`.
fn edited(rel: &str, cpl: &str, from: &str, to: &str) -> ValidationReport {
    let mut files = package(rel);
    let xml = files.get_mut(cpl).expect("CPL in package");
    assert_eq!(
        xml.matches(from).count(),
        1,
        "edit target {from:?} not unique"
    );
    *xml = xml.replacen(from, to, 1);
    validate_package(files)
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

fn with_code<'a>(report: &'a ValidationReport, rule: &str) -> Vec<&'a ValidationIssue> {
    all(report)
        .into_iter()
        .filter(|i| i.code.ends_with(&format!("/{rule}")))
        .collect()
}

fn codes(report: &ValidationReport) -> Vec<String> {
    all(report)
        .iter()
        .map(|i| format!("{:?} {}: {}", i.severity, i.code, i.message))
        .collect()
}

// ── Controls ────────────────────────────────────────────────────────────────

#[test]
fn unedited_ht_cpl_is_read_and_has_no_parse_finding() {
    let report = validate_package(package(HT));
    assert!(
        with_code(&report, "CplUnparseable").is_empty(),
        "{:#?}",
        codes(&report)
    );
    assert!(
        with_code(&report, "XmlAssetParseError").is_empty(),
        "{:#?}",
        codes(&report)
    );
    assert!(
        with_code(&report, "ApplicationIdentificationMissing").is_empty(),
        "{:#?}",
        codes(&report)
    );
}

// ── H1: an unparseable CPL is not skipped ───────────────────────────────────

/// Asserts the CPL could not be read and that the package is not reported
/// compliant. `CplUnparseable` is a Warning (imferno's own limitation: it
/// names what was not checked); the Error comes from the schema pass, the
/// SHALL that the CPL breaks (ST 2067-3 §5.1).
fn assert_unparseable_cpl_fails(report: &ValidationReport) {
    assert_cpl_not_checked(report);
    assert!(!report.is_compliant, "{:#?}", codes(report));
}

/// Asserts exactly one `CplUnparseable` Warning that names what was not
/// checked, and no `XmlAssetParseError`.
fn assert_cpl_not_checked(report: &ValidationReport) {
    let found = with_code(report, "CplUnparseable");
    assert_eq!(found.len(), 1, "{:#?}", codes(report));
    assert_eq!(found[0].severity, Severity::Warning, "{:#?}", found[0]);
    assert!(
        found[0]
            .full_text()
            .contains("ST 2067-3, Core Constraints and application rules"),
        "{}",
        found[0].message
    );
    assert!(
        with_code(report, "XmlAssetParseError").is_empty(),
        "a CPL root is not an unknown XML asset: {:#?}",
        codes(report)
    );
}

/// A schema-valid CPL that imferno cannot model (an IntrinsicDuration
/// beyond 64 bits: `xs:nonNegativeInteger` has no upper bound) breaks no
/// SHALL that imferno can name, so there is no Error: only the Warning that
/// says what was not checked.
#[test]
fn schema_valid_cpl_imferno_cannot_read_is_a_warning_not_an_error() {
    let report = edited(
        HT,
        HT_CPL,
        "<IntrinsicDuration>80</IntrinsicDuration>",
        "<IntrinsicDuration>99999999999999999999999</IntrinsicDuration>",
    );
    assert_cpl_not_checked(&report);
    assert!(
        report.errors.is_empty() && report.critical.is_empty(),
        "{:#?}",
        codes(&report)
    );
    // Not an error, but the CPL's rules were not checked.
    assert!(report.is_compliant, "{:#?}", codes(&report));
    assert!(
        !fully_validated_but_for_the_disk(&report),
        "{:#?}",
        codes(&report)
    );
}

/// Switching the notice off hides it, not the fact that the CPL was not
/// checked.
#[test]
fn cpl_unparseable_switched_off_is_still_not_fully_validated() {
    use imferno_core::diagnostics::{RuleSeverity, RulesConfig};
    let report = edited(
        HT,
        HT_CPL,
        "<IntrinsicDuration>80</IntrinsicDuration>",
        "<IntrinsicDuration>99999999999999999999999</IntrinsicDuration>",
    );
    let mut rules = RulesConfig::default();
    rules.set_raw(
        "IMFERNO:Package/CplUnparseable".to_string(),
        RuleSeverity::Off,
    );
    let report = report.apply_rules(&rules);
    assert!(
        with_code(&report, "CplUnparseable").is_empty(),
        "{:#?}",
        codes(&report)
    );
    assert_eq!(
        report
            .suppressed
            .iter()
            .filter(|i| i.code == "IMFERNO:Package/CplUnparseable")
            .count(),
        1,
        "{:#?}",
        report.suppressed
    );
    assert!(
        !fully_validated_but_for_the_disk(&report),
        "{:#?}",
        codes(&report)
    );
}

/// ExtensionProperties is `xs:any` (untrusted): many unknown children or a
/// deeply nested unknown child go through the whole pipeline (schema pass,
/// model, Core Constraints) in linear time and without a crash.
#[test]
fn hostile_extension_properties_complete_quickly() {
    type Shape = fn(usize) -> String;
    let shapes: [(&str, Shape); 2] = [
        ("deep", |n| {
            format!("{}{}", "<v:O>".repeat(n), "</v:O>".repeat(n))
        }),
        ("many", |n| "<v:O><v:X>1</v:X></v:O>".repeat(n)),
    ];
    for (what, children) in shapes {
        let make = |n| {
            let mut files = package(HT);
            let xml = files.get_mut(HT_CPL).expect("CPL in package");
            *xml = xml.replacen(
                "<ExtensionProperties>",
                &format!(
                    r#"<ExtensionProperties><v:Wrap xmlns:v="urn:example:v">{}</v:Wrap>"#,
                    children(n)
                ),
                1,
            );
            files
        };
        test_timing::assert_linear(what, 2_000, make, |files| {
            let report = validate_package(files.clone());
            assert!(
                with_code(&report, "CplUnparseable").is_empty(),
                "{what}: {:#?}",
                codes(&report)
            );
        });
    }
}

/// A CPL outside ST 2067-3 that imferno cannot read is still not an IMF
/// CPL: ST 2067-2 §6.1 / ST 2067-3 §5.1 apply (NotImfCompositionPlaylist,
/// Error), not the ST 2067-3 schema or the "could not be read" Warning.
fn assert_not_imf(report: &ValidationReport) {
    let not_imf = with_code(report, "NotImfCompositionPlaylist");
    assert_eq!(not_imf.len(), 1, "{:#?}", codes(report));
    assert_eq!(not_imf[0].severity, Severity::Error);
    assert!(
        not_imf[0].code.starts_with("ST2067-2:"),
        "{}",
        not_imf[0].code
    );
    assert!(
        with_code(report, "CplUnparseable").is_empty(),
        "{:#?}",
        codes(report)
    );
    assert!(
        all(report)
            .iter()
            .all(|i| i.source != imferno_core::diagnostics::IssueSource::XsdLayer),
        "no ST 2067-3 schema pass on a non-IMF CPL: {:#?}",
        codes(report)
    );
    assert!(!report.is_compliant);
}

const HT_ROOT: &str = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2016""#;
const HT_ID: &str = "<Id>urn:uuid:67be5fc8-87f1-4172-8d52-819ca14c7a20</Id>";

fn ht_with_root(root: &str) -> ValidationReport {
    let mut files = package(HT);
    let xml = files.get_mut(HT_CPL).unwrap();
    *xml = xml
        .replacen(HT_ROOT, root, 1)
        .replacen(HT_ID, "<Id>urn:uuid:NOT-A-UUID</Id>", 1);
    validate_package(files)
}

#[test]
fn unreadable_dcinema_cpl_is_not_an_imf_cpl() {
    assert_not_imf(&ht_with_root(
        r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/429-7/2006/CPL""#,
    ));
}

#[test]
fn unreadable_cpl_without_namespace_is_not_an_imf_cpl() {
    assert_not_imf(&ht_with_root("<CompositionPlaylist"));
}

#[test]
fn cpl_with_malformed_id_fails_the_package() {
    let report = edited(
        HT,
        HT_CPL,
        "<Id>urn:uuid:67be5fc8-87f1-4172-8d52-819ca14c7a20</Id>",
        "<Id>urn:uuid:NOT-A-UUID</Id>",
    );
    assert_unparseable_cpl_fails(&report);
    // The schema pass runs on the raw text and names the actual violation.
    let pattern = with_code(&report, "CompositionPlaylistTypeValueInvalid");
    assert!(
        pattern
            .iter()
            .any(|i| i.code.starts_with("ST2067-3:2016:5.1/")),
        "{:#?}",
        codes(&report)
    );
}

#[test]
fn cpl_with_negative_intrinsic_duration_fails_the_package() {
    let report = edited(
        HT,
        HT_CPL,
        "<IntrinsicDuration>80</IntrinsicDuration>",
        "<IntrinsicDuration>-80</IntrinsicDuration>",
    );
    assert_unparseable_cpl_fails(&report);
    assert!(
        errors(&all_issues(&report))
            .iter()
            .any(|i| i.code == "ST2067-3:2016:5.1/TrackFileResourceTypeValueInvalid"),
        "{:#?}",
        codes(&report)
    );
}

#[test]
fn cpl_that_is_not_well_formed_is_critical() {
    let report = edited(HT, HT_CPL, "</SegmentList>", "</SegmentList");
    assert_unparseable_cpl_fails(&report);
    let aborted = with_code(&report, "ValidationAborted");
    assert!(
        aborted
            .iter()
            .any(|i| i.severity == Severity::Critical && i.code.starts_with("XSD:CPL-2016:5.1/")),
        "{:#?}",
        codes(&report)
    );
}

fn all_issues(report: &ValidationReport) -> Vec<ValidationIssue> {
    all(report).into_iter().cloned().collect()
}

// ── A1-7b / H18: ApplicationIdentification count ───────────────────────────

#[test]
fn two_application_identifications_are_reported_not_dropped() {
    let appid = r#"<ApplicationIdentification xmlns="http://www.smpte-ra.org/ns/2067-2/2020">http://www.smpte-ra.org/ns/2067-21/2021</ApplicationIdentification>"#;
    let report = edited(HT, HT_CPL, appid, &format!("{appid}\n    {appid}"));
    // The CPL is still read and validated ...
    assert!(
        with_code(&report, "CplUnparseable").is_empty(),
        "{:#?}",
        codes(&report)
    );
    assert!(
        with_code(&report, "XmlAssetParseError").is_empty(),
        "{:#?}",
        codes(&report)
    );
    // ... and the second instance violates ST 2067-2 §6.1 of the CPL's edition.
    let dup = with_code(&report, "ApplicationIdentificationDuplicate");
    assert_eq!(dup.len(), 1, "{:#?}", codes(&report));
    assert_eq!(dup[0].severity, Severity::Error);
    assert!(
        dup[0].code.starts_with("ST2067-2:2020:6.1/"),
        "{}",
        dup[0].code
    );
    assert!(!report.is_compliant);
}

#[test]
fn missing_application_identification_is_a_core_constraints_error() {
    let appid = r#"<ApplicationIdentification xmlns="http://www.smpte-ra.org/ns/2067-2/2020">http://www.smpte-ra.org/ns/2067-21/2021</ApplicationIdentification>"#;
    let report = edited(HT, HT_CPL, appid, "");
    let missing = with_code(&report, "ApplicationIdentificationMissing");
    assert_eq!(missing.len(), 1, "{:#?}", codes(&report));
    assert_eq!(missing[0].severity, Severity::Error);
    assert!(
        missing[0].code.starts_with("ST2067-2:"),
        "{}",
        missing[0].code
    );
    // Decision B11's notice stays next to it.
    assert_eq!(
        with_code(&report, "ApplicationProfileNotValidated").len(),
        1,
        "{:#?}",
        codes(&report)
    );
    assert!(!report.is_compliant);
}

#[test]
fn missing_extension_properties_is_a_core_constraints_error() {
    let mut files = package(HT);
    let xml = files.get_mut(HT_CPL).unwrap();
    let start = xml.find("<ExtensionProperties>").unwrap();
    let end = xml.find("</ExtensionProperties>").unwrap() + "</ExtensionProperties>".len();
    xml.replace_range(start..end, "");
    let report = validate_package(files);
    assert_eq!(
        with_code(&report, "ApplicationIdentificationMissing").len(),
        1,
        "{:#?}",
        codes(&report)
    );
}

// ── H2: IAB ElectrospatialFormulation as a RegXML symbol ────────────────────

const IAB_QB: &str = "<r1:QuantizationBits>24</r1:QuantizationBits>\n        <r1:SoundCompression>";

fn iab_with_esf(value: &str) -> ValidationReport {
    edited(
        IAB,
        IAB_CPL,
        IAB_QB,
        &format!(
            "<r1:QuantizationBits>24</r1:QuantizationBits>\n        \
             <r1:ElectrospatialFormulation>{value}</r1:ElectrospatialFormulation>\n        \
             <r1:SoundCompression>"
        ),
    )
}

#[test]
fn iab_multichannel_mode_symbol_is_conformant() {
    let report = iab_with_esf("ElectroSpatialFormulation_MultiChannelMode");
    assert!(
        with_code(&report, "CplUnparseable").is_empty(),
        "{:#?}",
        codes(&report)
    );
    assert!(
        with_code(&report, "XmlAssetParseError").is_empty(),
        "{:#?}",
        codes(&report)
    );
    assert!(
        with_code(&report, "ElectrospatialFormulationInvalid").is_empty(),
        "{:#?}",
        codes(&report)
    );
}

#[test]
fn iab_multichannel_mode_symbol_is_read_into_the_model() {
    let mut files = package(IAB);
    let xml = files.get_mut(IAB_CPL).unwrap();
    *xml = xml.replacen(
        IAB_QB,
        "<r1:QuantizationBits>24</r1:QuantizationBits>\n        \
         <r1:ElectrospatialFormulation>ElectroSpatialFormulation_MultiChannelMode</r1:ElectrospatialFormulation>\n        \
         <r1:SoundCompression>",
        1,
    );
    let pkg = imferno_core::package::Imferno::parse(files).expect("package loads");
    assert_eq!(pkg.list_cpl_uuids().len(), 1, "the CPL is parsed");
}

#[test]
fn iab_numeric_15_is_conformant() {
    let report = iab_with_esf("15");
    assert!(
        with_code(&report, "ElectrospatialFormulationInvalid").is_empty(),
        "{:#?}",
        codes(&report)
    );
}

#[test]
fn iab_default_symbol_is_flagged() {
    let report = iab_with_esf("ElectroSpatialFormulation_Default");
    assert!(
        with_code(&report, "CplUnparseable").is_empty(),
        "{:#?}",
        codes(&report)
    );
    let invalid = with_code(&report, "ElectrospatialFormulationInvalid");
    assert_eq!(invalid.len(), 1, "{:#?}", codes(&report));
    assert!(
        invalid[0]
            .full_text()
            .contains("ElectroSpatialFormulation_Default"),
        "{}",
        invalid[0].message
    );
}

#[test]
fn iab_unknown_symbol_is_flagged() {
    let report = iab_with_esf("NotASymbol");
    let invalid = with_code(&report, "ElectrospatialFormulationInvalid");
    assert_eq!(invalid.len(), 1, "{:#?}", codes(&report));
}

/// A second ApplicationIdentification after other ExtensionProperties
/// children: ExtensionProperties is `xs:any ##other lax` (ST 2067-3), so
/// the CPL is schema-valid and is read; the second instance violates
/// ST 2067-2 §6.1 of the CPL's edition.
#[test]
fn non_adjacent_second_application_identification_is_a_duplicate() {
    let maxfall =
        r#"<n2:MaxFALL xmlns:n2="http://www.smpte-ra.org/schemas/2067-21/2016">0</n2:MaxFALL>"#;
    let appid = r#"<ApplicationIdentification xmlns="http://www.smpte-ra.org/ns/2067-2/2020">http://www.smpte-ra.org/ns/2067-21/2021</ApplicationIdentification>"#;
    let report = edited(HT, HT_CPL, maxfall, &format!("{maxfall}\n    {appid}"));
    assert!(
        with_code(&report, "CplUnparseable").is_empty(),
        "{:#?}",
        codes(&report)
    );
    let dup = with_code(&report, "ApplicationIdentificationDuplicate");
    assert_eq!(dup.len(), 1, "{:#?}", codes(&report));
    assert_eq!(dup[0].severity, Severity::Error);
    assert!(
        dup[0].code.starts_with("ST2067-2:2020:6.1/"),
        "{}",
        dup[0].code
    );
    assert!(!report.is_compliant);
}

/// A vendor element with the local name ApplicationIdentification in
/// another namespace is not the ST 2067-2 element and is not counted.
#[test]
fn vendor_application_identification_is_not_counted() {
    let maxfall =
        r#"<n2:MaxFALL xmlns:n2="http://www.smpte-ra.org/schemas/2067-21/2016">0</n2:MaxFALL>"#;
    let vendor = r#"<v:ApplicationIdentification xmlns:v="urn:example:vendor">x</v:ApplicationIdentification>"#;
    let report = edited(HT, HT_CPL, maxfall, &format!("{maxfall}\n    {vendor}"));
    assert!(
        with_code(&report, "ApplicationIdentificationDuplicate").is_empty(),
        "{:#?}",
        codes(&report)
    );
    assert!(
        with_code(&report, "CplUnparseable").is_empty(),
        "{:#?}",
        codes(&report)
    );
}

/// A document whose root is not a CompositionPlaylist is still an unknown
/// XML asset (Warning): whether a broken SCM or OPL falls under its own
/// specification is open (review A3-8).
#[test]
fn non_cpl_xml_asset_stays_a_warning() {
    let mut files = package(HT);
    let xml = files.get_mut(HT_CPL).unwrap();
    *xml = "<?xml version=\"1.0\"?><SomethingElse/>".to_string();
    let report = validate_package(files);
    assert!(
        with_code(&report, "CplUnparseable").is_empty(),
        "{:#?}",
        codes(&report)
    );
    let w = with_code(&report, "XmlAssetParseError");
    assert_eq!(w.len(), 1, "{:#?}", codes(&report));
    assert_eq!(w[0].severity, Severity::Warning);
}
