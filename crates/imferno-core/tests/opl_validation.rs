//! Output Profile List checks beyond the schema: ST 2067-100 and the macros
//! of ST 2067-101, ST 2067-102 and ST 2067-103.
//!
//!     cargo test -p imferno-core --test opl_validation

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use imferno_core::assetmap::ImfUuid;
use imferno_core::diagnostics::{Severity, ValidationIssue};
use imferno_core::opl::validate_opl;
use imferno_core::package::{read_dir, Imferno};

const OPL_NS: &str = "http://www.smpte-ra.org/schemas/2067-100/2014";
const VT_IMAGE: &str = "883f7e10-8923-4540-8e1d-b01b3ca177dd";
const VT_AUDIO: &str = "54263c13-18ab-4456-8b66-2c48584da330";

fn tracks() -> HashSet<ImfUuid> {
    [VT_IMAGE, VT_AUDIO]
        .iter()
        .map(|t| ImfUuid::parse(t).unwrap())
        .collect()
}

/// An OPL with `aliases` in its AliasList and `macros` in its MacroList.
fn opl(aliases: &str, macros: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<OutputProfileList xmlns="{OPL_NS}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
  xmlns:ism14="http://www.smpte-ra.org/schemas/2067-101/2014/scale-macro"
  xmlns:lanc14="http://www.smpte-ra.org/schemas/2067-101/2014/lanczos"
  xmlns:pdec14="http://www.smpte-ra.org/schemas/2067-101/2014/pixel-decoder"
  xmlns:pdec18="http://www.smpte-ra.org/ns/2067-101/2018/pixel-decoder"
  xmlns:penc14="http://www.smpte-ra.org/schemas/2067-101/2014/pixel-encoder"
  xmlns:crop14="http://www.smpte-ra.org/schemas/2067-101/2014/crop-macro"
  xmlns:crop18="http://www.smpte-ra.org/ns/2067-101/2018/crop-macro"
  xmlns:ism18="http://www.smpte-ra.org/ns/2067-101/2018/scale-macro"
  xmlns:lanc18="http://www.smpte-ra.org/ns/2067-101/2018/lanczos"
  xmlns:cs14="http://www.smpte-ra.org/schemas/2067-102/2014"
  xmlns:cs17="http://www.smpte-ra.org/schemas/2067-102/2017"
  xmlns:arm="http://www.smpte-ra.org/schemas/2067-103/2014">
  <Id>urn:uuid:8cf83c32-4949-4f00-b081-01e12b18932f</Id>
  <IssueDate>2016-06-14T19:22:37-00:00</IssueDate>
  <CompositionPlaylistId>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</CompositionPlaylistId>
  <AliasList>{aliases}</AliasList>
  <MacroList>{macros}</MacroList>
</OutputProfileList>"#
    )
}

fn crop(name: &str, input: &str, fill: &str) -> String {
    crop_in("crop14", name, input, fill)
}

/// A crop macro of the ST 2067-101 edition bound to prefix `p`.
fn crop_in(p: &str, name: &str, input: &str, fill: &str) -> String {
    format!(
        r#"<Macro xsi:type="{p}:ImageCropMacroType"><Name>{name}</Name>
  <{p}:InputImageSequence><{p}:Handle>{input}</{p}:Handle>
    <{p}:ReferenceRectangle>Stored</{p}:ReferenceRectangle>
    <{p}:Inset><{p}:Top>138</{p}:Top><{p}:Bottom>138</{p}:Bottom></{p}:Inset>
  </{p}:InputImageSequence>
  <{p}:OutputImageSequence>
    <{p}:Padding/>
    {fill}
  </{p}:OutputImageSequence></Macro>"#
    )
}

/// A FillColor of type `ty` (prefix included) in a crop of prefix `p`.
fn fill(p: &str, ty: &str, value: &str) -> String {
    format!(r#"<{p}:FillColor xsi:type="{ty}-ColorEncodingType">{value}</{p}:FillColor>"#)
}

const BLACK: &str = r#"<crop14:FillColor xsi:type="cs14:REC709-RGB-10-ColorEncodingType">64 64 64</crop14:FillColor>"#;

fn scale14(name: &str, input: &str, width: &str) -> String {
    format!(
        r#"<Macro xsi:type="ism14:ImageScaleMacroType"><Name>{name}</Name>
  <ism14:InputImageSequence><ism14:Handle>{input}</ism14:Handle></ism14:InputImageSequence>
  <ism14:OutputImageSequence><ism14:Height>1080</ism14:Height><ism14:Width>{width}</ism14:Width>
    <ism14:BoundaryCondition>null</ism14:BoundaryCondition>
    <ism14:Algorithm xsi:type="lanc14:LanczosType" parameterA="2"/></ism14:OutputImageSequence></Macro>"#
    )
}

fn arm(name: &str, channels: &str) -> String {
    format!(
        r#"<Macro xsi:type="arm:AudioRoutingMixingMacroType"><Name>{name}</Name>
  <arm:OutputEntityList>{channels}</arm:OutputEntityList></Macro>"#
    )
}

fn channel(handle: &str, inputs: &[(&str, Option<&str>)]) -> String {
    let inputs: String = inputs
        .iter()
        .map(|(h, gain)| {
            let gain = gain
                .map(|g| format!("<arm:Gain>{g}</arm:Gain>"))
                .unwrap_or_default();
            format!("<arm:InputEntity><arm:Handle>{h}</arm:Handle>{gain}</arm:InputEntity>")
        })
        .collect();
    format!(
        "<arm:OutputAudioChannel><arm:Handle>{handle}</arm:Handle><arm:InputEntityList>{inputs}</arm:InputEntityList></arm:OutputAudioChannel>"
    )
}

fn vt(id: &str) -> String {
    format!("cpl/virtual-tracks/{id}")
}

fn mca(keyword: &str, label: &str) -> String {
    format!("cpl/virtual-tracks/{VT_AUDIO}?{keyword}={label}")
}

const L: &str = "06.0e.2b.34.04.01.01.0d.03.02.01.01.00.00.00.00";
const R: &str = "06.0e.2b.34.04.01.01.0d.03.02.01.02.00.00.00.00";

/// The MCA dictionary keyword of the ST 2067-103 edition of `code` (§5).
fn dictionary_keyword(code: &str) -> &'static str {
    if code.contains(":2014:") {
        "MCADictionaryLabelID"
    } else {
        "MCALabelDictionaryID"
    }
}

fn run(xml: &str) -> Vec<ValidationIssue> {
    validate_opl(xml, Some(&tracks()))
}

fn codes(issues: &[ValidationIssue]) -> Vec<&str> {
    issues.iter().map(|i| i.code.as_str()).collect()
}

fn errors(issues: &[ValidationIssue]) -> Vec<&str> {
    issues
        .iter()
        .filter(|i| i.severity >= Severity::Error)
        .map(|i| i.code.as_str())
        .collect()
}

fn has(issues: &[ValidationIssue], code: &str) -> bool {
    issues.iter().any(|i| i.code == code)
}

fn count(issues: &[ValidationIssue], code: &str) -> usize {
    issues.iter().filter(|i| i.code == code).count()
}

/// A chain of known macros whose handles all resolve.
fn clean_chain() -> String {
    opl(
        r#"<Alias handle="macros/scale-1/outputs/images">MainImage</Alias>
           <Alias handle="macros/arm-1/outputs/left">MainAudio/L</Alias>"#,
        &[
            crop("crop-1", &vt(VT_IMAGE), BLACK),
            scale14("scale-1", "macros/crop-1/outputs/images", "1920"),
            arm(
                "arm-1",
                &[
                    channel("left", &[(&mca("MCALabelDictionaryID", L), Some("-1.3"))]),
                    channel("right", &[(&mca("MCALabelDictionaryID", R), None)]),
                ]
                .concat(),
            ),
        ]
        .concat(),
    )
}

// ── ST 2067-100 ─────────────────────────────────────────────────────────────

#[test]
fn clean_chain_has_no_errors() {
    let issues = run(&clean_chain());
    assert!(errors(&issues).is_empty(), "{:?}", codes(&issues));
}

#[test]
fn preset_only_opl_with_its_cpl_is_fully_checked() {
    let xml = opl(
        "",
        r#"<Macro xsi:type="PresetMacroType"><Name>p</Name><Preset>playback_cpl</Preset></Macro>"#,
    );
    let issues = run(&xml);
    assert!(issues.is_empty(), "{:?}", codes(&issues));
}

#[test]
fn duplicate_macro_name_is_an_error() {
    let xml = opl(
        "",
        &[
            crop("crop-1", &vt(VT_IMAGE), BLACK),
            crop("crop-1", &vt(VT_IMAGE), BLACK),
        ]
        .concat(),
    );
    assert!(has(&run(&xml), "ST2067-100:2014:5.2.10/DuplicateMacroName"));
}

#[test]
fn duplicate_alias_value_is_an_error() {
    let xml = opl(
        r#"<Alias handle="macros/crop-1/outputs/images">Main</Alias>
           <Alias handle="cpl/virtual-tracks/883f7e10-8923-4540-8e1d-b01b3ca177dd">Main</Alias>"#,
        &crop("crop-1", &vt(VT_IMAGE), BLACK),
    );
    let issues = run(&xml);
    assert_eq!(count(&issues, "ST2067-100:2014:5.2.9/DuplicateAlias"), 1);
}

#[test]
fn signer_and_signature_go_together() {
    let preset = r#"<Macro xsi:type="PresetMacroType"><Name>p</Name><Preset>x</Preset></Macro>"#;
    let signer = opl("", preset).replace(
        "</MacroList>",
        "</MacroList><Signer><X509Data xmlns=\"http://www.w3.org/2000/09/xmldsig#\"/></Signer>",
    );
    assert!(has(
        &run(&signer),
        "ST2067-100:2014:5.2.11/SignerWithoutSignature"
    ));
    let signature = opl("", preset).replace(
        "</MacroList>",
        "</MacroList><Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\"/>",
    );
    assert!(has(
        &run(&signature),
        "ST2067-100:2014:5.2.12/SignatureWithoutSigner"
    ));
}

#[test]
fn using_the_output_of_a_later_macro_is_an_error() {
    let xml = opl(
        "",
        &[
            scale14("scale-1", "macros/crop-1/outputs/images", "1920"),
            crop("crop-1", &vt(VT_IMAGE), BLACK),
        ]
        .concat(),
    );
    let issues = run(&xml);
    assert!(
        has(&issues, "ST2067-100:2014:7/MacroOrder"),
        "{:?}",
        codes(&issues)
    );
    assert!(!has(&issues, "ST2067-100:2014:8.2/HandleUnresolved"));
}

#[test]
fn a_macro_using_its_own_output_is_an_error() {
    let xml = opl("", &crop("crop-1", "macros/crop-1/outputs/images", BLACK));
    assert!(has(&run(&xml), "ST2067-100:2014:7/MacroOrder"));
}

#[test]
fn an_alias_to_a_later_macro_is_followed() {
    let xml = opl(
        r#"<Alias handle="macros/crop-1/outputs/images">Cropped</Alias>"#,
        &[
            scale14("scale-1", "alias/Cropped", "1920"),
            crop("crop-1", &vt(VT_IMAGE), BLACK),
        ]
        .concat(),
    );
    assert!(has(&run(&xml), "ST2067-100:2014:7/MacroOrder"));
}

#[test]
fn handles_that_name_nothing_are_errors() {
    for input in [
        "macros/nope/outputs/images".to_string(),
        "macros/crop-1/outputs/pictures".to_string(),
        vt("00000000-0000-4000-8000-000000000000"),
        "alias/Unknown".to_string(),
    ] {
        let xml = opl(
            "",
            &[
                crop("crop-1", &vt(VT_IMAGE), BLACK),
                scale14("scale-1", &input, "1920"),
            ]
            .concat(),
        );
        let issues = run(&xml);
        assert_eq!(
            count(&issues, "ST2067-100:2014:8.2/HandleUnresolved"),
            1,
            "{input}: {:?}",
            codes(&issues)
        );
    }
}

#[test]
fn an_alias_to_nothing_is_an_error() {
    let xml = opl(
        r#"<Alias handle="macros/crop-9/outputs/images">MainImage</Alias>"#,
        &crop("crop-1", &vt(VT_IMAGE), BLACK),
    );
    assert!(has(&run(&xml), "ST2067-100:2014:8.2/HandleUnresolved"));
}

#[test]
fn an_extended_alias_handle_is_not_validated() {
    let xml = opl(
        r#"<Alias handle="macros/crop-1/outputs/images">Cropped</Alias>"#,
        &[
            crop("crop-1", &vt(VT_IMAGE), BLACK),
            scale14("scale-1", "alias/Cropped?frame=1", "1920"),
            scale14("scale-2", "alias/Cropped/top", "1920"),
        ]
        .concat(),
    );
    let issues = run(&xml);
    assert!(errors(&issues).is_empty(), "{:?}", codes(&issues));
    assert!(has(&issues, "IMFERNO:Package/OplNotFullyValidated"));
    // A prefix that is no alias still names nothing.
    let xml = opl("", &scale14("scale-1", "alias/Cropped?frame=1", "1920"));
    assert!(has(&run(&xml), "ST2067-100:2014:8.2/HandleUnresolved"));
}

#[test]
fn an_alias_loop_is_an_error() {
    let xml = opl(
        r#"<Alias handle="alias/B">A</Alias><Alias handle="alias/A">B</Alias>"#,
        &scale14("scale-1", "alias/A", "1920"),
    );
    let issues = run(&xml);
    let loops = issues
        .iter()
        .filter(|i| {
            i.code == "ST2067-100:2014:8.2/HandleUnresolved"
                && i.detail.as_deref().is_some_and(|d| d.contains("loop"))
        })
        .count();
    assert_eq!(loops, 3, "{:?}", codes(&issues));
}

#[test]
fn a_macro_instance_handle_is_not_an_output() {
    let xml = opl(
        "",
        &[
            scale14("scale-1", "macros/crop-1", "1920"),
            crop("crop-1", &vt(VT_IMAGE), BLACK),
        ]
        .concat(),
    );
    let issues = run(&xml);
    assert!(
        !has(&issues, "ST2067-100:2014:7/MacroOrder"),
        "{:?}",
        codes(&issues)
    );
}

#[test]
fn deeply_nested_xml_is_not_validated_and_does_not_crash() {
    let n = 200_000;
    let xml = format!(
        r#"<OutputProfileList xmlns="{OPL_NS}"><Id>x</Id>{}{}</OutputProfileList>"#,
        "<x>".repeat(n),
        "</x>".repeat(n)
    );
    let issues = run(&xml);
    assert!(has(&issues, "IMFERNO:Package/OplNotFullyValidated"));
    assert!(errors(&issues).is_empty(), "{:?}", codes(&issues));
}

/// Annex B: "A Preset Macro instance does not expose outputs."
#[test]
fn a_preset_macro_exposes_no_outputs() {
    let xml = opl(
        r#"<Alias handle="macros/p/outputs/images">MainImage</Alias>"#,
        r#"<Macro xsi:type="PresetMacroType"><Name>p</Name><Preset>x</Preset></Macro>"#,
    );
    assert!(has(&run(&xml), "ST2067-100:2014:8.2/HandleUnresolved"));
}

#[test]
fn handles_must_be_relative_paths() {
    for handle in ["/macros/crop-1/outputs/images", "urn:x:y", "macros/crop 1"] {
        let xml = opl(
            &format!(r#"<Alias handle="{handle}">MainImage</Alias>"#),
            &crop("crop-1", &vt(VT_IMAGE), BLACK),
        );
        let issues = run(&xml);
        assert!(
            has(&issues, "ST2067-100:2014:8.1/HandleNotRelativePath"),
            "{handle}: {:?}",
            codes(&issues)
        );
    }
}

#[test]
fn preset_macro_must_be_alone() {
    let xml = opl(
        "",
        &[
            r#"<Macro xsi:type="PresetMacroType"><Name>p</Name><Preset>x</Preset></Macro>"#
                .to_string(),
            crop("crop-1", &vt(VT_IMAGE), BLACK),
        ]
        .concat(),
    );
    assert!(has(&run(&xml), "ST2067-100:2014:B/PresetNotAlone"));
}

#[test]
fn virtual_tracks_are_not_checked_without_the_cpl() {
    let xml = opl(
        "",
        &crop("crop-1", &vt("00000000-0000-4000-8000-000000000000"), BLACK),
    );
    let issues = validate_opl(&xml, None);
    assert!(!has(&issues, "ST2067-100:2014:8.2/HandleUnresolved"));
    assert!(has(&issues, "IMFERNO:Package/OplNotFullyValidated"));
}

#[test]
fn unknown_macro_types_are_not_validated_not_errors() {
    let xml = opl(
        r#"<Alias handle="macros/x-1/outputs/whatever">Main</Alias>"#,
        r#"<Macro xmlns:ex="urn:example:macros" xsi:type="ex:SharpenMacroType"><Name>x-1</Name><ex:Amount>3</ex:Amount></Macro>"#,
    );
    let issues = run(&xml);
    assert!(errors(&issues).is_empty(), "{:?}", codes(&issues));
    let notice = issues
        .iter()
        .find(|i| i.code == "IMFERNO:Package/OplNotFullyValidated")
        .expect("not-validated notice");
    assert_eq!(notice.severity, Severity::Warning);
}

// ── ST 2067-101 ─────────────────────────────────────────────────────────────

#[test]
fn crop_structure_values_are_checked() {
    let bad = crop("crop-1", &vt(VT_IMAGE), BLACK).replace(">Stored<", ">Visible<");
    let issues = run(&opl("", &bad));
    assert!(
        has(&issues, "ST2067-101:2014:9.1/ImageCropStructure"),
        "{:?}",
        codes(&issues)
    );
    let bad = crop("crop-1", &vt(VT_IMAGE), BLACK).replace(">138<", ">-2<");
    assert!(has(
        &run(&opl("", &bad)),
        "ST2067-101:2014:9.1/ImageCropStructure"
    ));
}

#[test]
fn scale_width_must_be_positive() {
    let xml = opl("", &scale14("scale-1", &vt(VT_IMAGE), "0"));
    assert!(has(&run(&xml), "ST2067-101:2014:10.1/ImageScaleStructure"));
}

#[test]
fn scale_2018_uses_reference_image_sequence_names() {
    let good = r#"<Macro xsi:type="ism18:ImageScaleMacroType"><Name>s</Name>
  <ism18:InputReferenceImageSequence><ism18:Handle>cpl/virtual-tracks/883f7e10-8923-4540-8e1d-b01b3ca177dd</ism18:Handle></ism18:InputReferenceImageSequence>
  <ism18:OutputReferenceImageSequence><ism18:Height>1080</ism18:Height><ism18:Width>1920</ism18:Width>
    <ism18:BoundaryCondition>mirror</ism18:BoundaryCondition>
    <ism18:Algorithm xsi:type="lanc18:LanczosType" parameterA="3"/></ism18:OutputReferenceImageSequence></Macro>"#;
    let issues = run(&opl("", good));
    assert!(errors(&issues).is_empty(), "{:?}", codes(&issues));
    // The 2014 element names are not those of the 2018 edition.
    let old = good
        .replace("InputReferenceImageSequence", "InputImageSequence")
        .replace("OutputReferenceImageSequence", "OutputImageSequence");
    assert!(has(
        &run(&opl("", &old)),
        "ST2067-101:2018:10.1/ImageScaleStructure"
    ));
}

#[test]
fn fill_color_needs_a_scheme_type() {
    let untyped = r#"<crop14:FillColor>0 0 0</crop14:FillColor>"#;
    let issues = run(&opl("", &crop("crop-1", &vt(VT_IMAGE), untyped)));
    assert!(
        has(&issues, "ST2067-101:2014:9.2.4.3/FillColorUnknown"),
        "{:?}",
        codes(&issues)
    );
    // REC2020 schemes are defined from the 2017 edition on.
    let wrong = r#"<crop14:FillColor xsi:type="cs14:REC2020-RGB-10-ColorEncodingType">0 0 0</crop14:FillColor>"#;
    assert!(has(
        &run(&opl("", &crop("crop-1", &vt(VT_IMAGE), wrong))),
        "ST2067-101:2014:9.2.4.3/FillColorUnknown"
    ));
}

#[test]
fn pixel_encoder_color_encoding_in_102_namespace_must_name_a_scheme() {
    let enc = |uri: &str| {
        format!(
            r#"<Macro xsi:type="penc14:PixelEncoderType"><Name>enc</Name>
  <penc14:InputReferenceImageSequence><penc14:Handle>cpl/virtual-tracks/883f7e10-8923-4540-8e1d-b01b3ca177dd</penc14:Handle></penc14:InputReferenceImageSequence>
  <penc14:OutputImageSequence><penc14:ColorEncoding>{uri}</penc14:ColorEncoding></penc14:OutputImageSequence></Macro>"#
        )
    };
    let ok = run(&opl(
        "",
        &enc("http://www.smpte-ra.org/schemas/2067-102/2014#REC709-RGB-10"),
    ));
    assert!(errors(&ok).is_empty(), "{:?}", codes(&ok));
    let bad = run(&opl(
        "",
        &enc("http://www.smpte-ra.org/schemas/2067-102/2014#REC2020-RGB-10"),
    ));
    assert!(has(&bad, "ST2067-101:2014:8.1.2.2/ColorEncodingUnknown"));
    // A URI of no known namespace: not an error, not validated.
    let other = run(&opl("", &enc("urn:example:scheme")));
    assert!(errors(&other).is_empty(), "{:?}", codes(&other));
    assert!(has(&other, "IMFERNO:Package/OplNotFullyValidated"));
}

#[test]
fn pixel_decoder_needs_a_handle() {
    let xml = opl(
        "",
        r#"<Macro xsi:type="pdec14:PixelDecoderType"><Name>d</Name>
  <pdec14:InputImageSequence/><pdec14:OutputReferenceImageSequence/></Macro>"#,
    );
    assert!(has(&run(&xml), "ST2067-101:2014:7.1/PixelDecoderStructure"));
    let xml = xml.replace("pdec14:", "pdec18:");
    assert!(has(&run(&xml), "ST2067-101:2018:7.1/PixelDecoderStructure"));
}

// ── ST 2067-102 ─────────────────────────────────────────────────────────────

#[test]
fn fill_color_values_must_be_in_range() {
    let over = r#"<crop14:FillColor xsi:type="cs14:REC709-RGB-8-ColorEncodingType">0 0 256</crop14:FillColor>"#;
    let issues = run(&opl("", &crop("crop-1", &vt(VT_IMAGE), over)));
    assert!(
        has(&issues, "ST2067-102:2014:4.2/PixelValueOutOfRange"),
        "{:?}",
        codes(&issues)
    );
    let two = r#"<crop14:FillColor xsi:type="cs14:REC709-RGB-8-ColorEncodingType">0 0</crop14:FillColor>"#;
    assert!(has(
        &run(&opl("", &crop("crop-1", &vt(VT_IMAGE), two))),
        "ST2067-102:2014:4.2/PixelValueOutOfRange"
    ));
}

#[test]
fn xvycc_fill_in_a_2014_crop_is_2017_and_not_deprecated() {
    let f = fill("crop14", "cs17:xvYCC-YCbCr-8", "16 128 128");
    let issues = run(&opl("", &crop("crop-1", &vt(VT_IMAGE), &f)));
    assert!(errors(&issues).is_empty(), "{:?}", codes(&issues));
    assert!(
        !issues
            .iter()
            .any(|i| i.code.ends_with("/DeprecatedColorScheme")
                || i.code.ends_with("/EditionAssumed"))
    );
    let over = fill("crop14", "cs17:xvYCC-YCbCr-8", "16 128 256");
    assert!(has(
        &run(&opl("", &crop("crop-1", &vt(VT_IMAGE), &over))),
        "ST2067-102:2017:4.2/PixelValueOutOfRange"
    ));
}

#[test]
fn a_2022_only_scheme_in_a_2014_crop_is_rejected() {
    let f = fill("crop14", "cs17:REC709-RGB-16", "0 0 0");
    let issues = run(&opl("", &crop("crop-1", &vt(VT_IMAGE), &f)));
    assert!(
        has(&issues, "ST2067-101:2014:9.2.4.3/FillColorUnknown"),
        "{:?}",
        codes(&issues)
    );
}

#[test]
fn a_fill_in_a_2018_crop_is_checked_against_2022() {
    let f = fill("crop18", "cs17:REC709-RGB-16", "0 0 70000");
    let issues = run(&opl("", &crop_in("crop18", "crop-1", &vt(VT_IMAGE), &f)));
    assert!(
        has(&issues, "ST2067-102:2022:4.2/PixelValueOutOfRange"),
        "{:?}",
        codes(&issues)
    );
    let f = fill("crop18", "cs17:xvYCC-YCbCr-8", "16 128 128");
    let issues = run(&opl("", &crop_in("crop18", "crop-1", &vt(VT_IMAGE), &f)));
    assert!(has(&issues, "ST2067-102:2022:10/DeprecatedColorScheme"));
    assert!(!has(&issues, "IMFERNO:Package/EditionAssumed"));
}

#[test]
fn the_10_bit_xvycc_scheme_is_deprecated_in_2022_too() {
    // ST 2067-102:2022 §11 deprecates xvYCC-YCbCr-10; it is reported under
    // the same rule as the 8-bit scheme of §10.
    let f = fill("crop18", "cs17:xvYCC-YCbCr-10", "64 512 512");
    let issues = run(&opl("", &crop_in("crop18", "crop-1", &vt(VT_IMAGE), &f)));
    assert!(
        has(&issues, "ST2067-102:2022:10/DeprecatedColorScheme"),
        "{:?}",
        codes(&issues)
    );
}

#[test]
fn a_2014_scheme_type_in_a_2018_crop_is_flagged() {
    let f = fill("crop18", "cs14:REC709-RGB-10", "64 64 64");
    let issues = run(&opl("", &crop_in("crop18", "crop-1", &vt(VT_IMAGE), &f)));
    assert!(
        has(&issues, "ST2067-101:2018:9.2.4.3/FillColorUnknown"),
        "{:?}",
        codes(&issues)
    );
}

#[test]
fn a_color_encoding_in_the_2017_namespace_assumes_2022_and_says_so() {
    let xml = opl(
        "",
        r#"<Macro xsi:type="penc14:PixelEncoderType"><Name>enc</Name>
  <penc14:InputReferenceImageSequence><penc14:Handle>cpl/virtual-tracks/883f7e10-8923-4540-8e1d-b01b3ca177dd</penc14:Handle></penc14:InputReferenceImageSequence>
  <penc14:OutputImageSequence><penc14:ColorEncoding>http://www.smpte-ra.org/schemas/2067-102/2017#xvYCC-YCbCr-8</penc14:ColorEncoding></penc14:OutputImageSequence></Macro>"#,
    );
    let issues = run(&xml);
    assert!(
        has(&issues, "ST2067-102:2022:10/DeprecatedColorScheme"),
        "{:?}",
        codes(&issues)
    );
    assert!(has(&issues, "IMFERNO:Package/EditionAssumed"));
}

// ── ST 2067-103 ─────────────────────────────────────────────────────────────

#[test]
fn duplicate_output_channel_handles_are_errors() {
    let xml = opl(
        "",
        &arm(
            "arm-1",
            &[
                channel("left", &[(&mca("MCALabelDictionaryID", L), None)]),
                channel("left", &[(&mca("MCALabelDictionaryID", R), None)]),
            ]
            .concat(),
        ),
    );
    assert!(has(
        &run(&xml),
        "ST2067-103:2021:6.2.1/DuplicateOutputChannelHandle"
    ));
}

#[test]
fn duplicate_input_entities_are_errors() {
    // The dictionary keyword selects the edition (§5).
    for code in [
        "ST2067-103:2014:6.3.3/DuplicateInputEntityHandle",
        "ST2067-103:2021:6.3.3/DuplicateInputEntityHandle",
    ] {
        let keyword = dictionary_keyword(code);
        let xml = opl(
            "",
            &arm(
                "arm-1",
                &channel(
                    "left",
                    &[(&mca(keyword, L), None), (&mca(keyword, L), Some("-3"))],
                ),
            ),
        );
        assert!(has(&run(&xml), code));
    }
}

#[test]
fn gain_must_be_within_its_type() {
    for gain in ["-25", "1.25", "loud"] {
        let xml = opl(
            "",
            &arm(
                "arm-1",
                &channel("left", &[(&mca("MCALabelDictionaryID", L), Some(gain))]),
            ),
        );
        assert!(
            has(&run(&xml), "ST2067-103:2021:6.2/AudioRoutingStructure"),
            "{gain}"
        );
    }
}

#[test]
fn the_2014_dictionary_keyword_selects_the_2014_edition() {
    let xml = opl(
        "",
        &arm(
            "arm-1",
            &[
                channel("left", &[(&mca("MCADictionaryLabelID", L), None)]),
                channel("left", &[(&mca("MCADictionaryLabelID", R), None)]),
            ]
            .concat(),
        ),
    );
    let issues = run(&xml);
    assert!(has(
        &issues,
        "ST2067-103:2014:6.2.1/DuplicateOutputChannelHandle"
    ));
    assert!(
        !has(&issues, "IMFERNO:Package/EditionAssumed"),
        "{:?}",
        codes(&issues)
    );
}

#[test]
fn mca_keywords_in_alias_handles_count_for_the_edition() {
    let xml = opl(
        &format!(
            r#"<Alias handle="{}">Left</Alias>"#,
            mca("MCADictionaryLabelID", L)
        ),
        &arm(
            "arm-1",
            &channel("left", &[(&mca("MCALabelDictionaryID", L), None)]),
        ),
    );
    assert!(has(&run(&xml), "IMFERNO:Package/EditionAssumed"));
}

#[test]
fn no_dictionary_keyword_needs_no_edition_notice() {
    let xml = opl(
        "",
        &arm(
            "arm-1",
            &channel("left", &[(&mca("MCATagSymbol", "chL"), None)]),
        ),
    );
    let issues = run(&xml);
    assert!(
        !has(&issues, "IMFERNO:Package/EditionAssumed"),
        "{:?}",
        codes(&issues)
    );
}

#[test]
fn mca_handles_into_a_missing_track_are_errors() {
    let missing = "cpl/virtual-tracks/00000000-0000-4000-8000-000000000000?MCATagSymbol=chL";
    let xml = opl("", &arm("arm-1", &channel("left", &[(missing, None)])));
    assert!(has(&run(&xml), "ST2067-100:2014:8.2/HandleUnresolved"));
}

#[test]
fn output_channel_handles_must_be_relative_paths() {
    for code in [
        "ST2067-103:2014:6.2/AudioRoutingStructure",
        "ST2067-103:2021:6.2/AudioRoutingStructure",
    ] {
        let keyword = dictionary_keyword(code);
        let xml = opl(
            "",
            &arm("arm-1", &channel("/left", &[(&mca(keyword, L), None)])),
        );
        assert!(has(&run(&xml), code));
    }
}

#[test]
fn audio_routing_outputs_are_the_channel_handles() {
    let xml = opl(
        r#"<Alias handle="macros/arm-1/outputs/centre">C</Alias>"#,
        &arm(
            "arm-1",
            &channel("left", &[(&mca("MCATagSymbol", "chL"), None)]),
        ),
    );
    assert!(has(&run(&xml), "ST2067-100:2014:8.2/HandleUnresolved"));
}

// ── Test OPLs and packages ──────────────────────────────────────────────────

fn test_data(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-data")
        .join(rel)
}

fn package_issues(rel: &str) -> Vec<ValidationIssue> {
    let files: HashMap<String, String> = read_dir(test_data(rel)).expect("read test package");
    let pkg = Imferno::parse(files).expect("package parses");
    let r = pkg.validate_package_structure();
    r.critical
        .into_iter()
        .chain(r.errors)
        .chain(r.warnings)
        .chain(r.info)
        .collect()
}

fn opl_codes(issues: &[ValidationIssue]) -> Vec<&str> {
    let mut v: Vec<&str> = issues
        .iter()
        .map(|i| i.code.as_str())
        .filter(|c| c.starts_with("ST2067-10") || c.contains("Opl") || c.contains("Edition"))
        .collect();
    v.sort();
    v
}

/// The sample OPL: its handles resolve and its macros are in order. Its MCA
/// handles use `/MCADictionaryLabelID=`, a form neither edition of
/// ST 2067-103 defines (both use `?`), so they are not checked and the OPL
/// is reported as not fully validated; its ColorEncoding is not a URI of an
/// ST 2067-102 scheme, likewise.
#[test]
fn sample_package_opl_has_no_errors_and_is_not_fully_validated() {
    let issues = package_issues("MERIDIAN_161006");
    let opl: Vec<&ValidationIssue> = issues
        .iter()
        .filter(|i| i.code.starts_with("ST2067-10") || i.code.contains("Opl"))
        .collect();
    assert!(
        opl.iter().all(|i| i.severity < Severity::Error),
        "{:?}",
        opl_codes(&issues)
    );
    let notice = opl
        .iter()
        .find(|i| i.code == "IMFERNO:Package/OplNotFullyValidated")
        .expect("not-validated notice");
    let text = format!(
        "{} {}",
        notice.message,
        notice.detail.clone().unwrap_or_default()
    );
    assert!(text.contains("MCADictionaryLabelID"), "{text}");
}

/// Simple OPLs (one Preset Macro) whose CPL is in the package: nothing to
/// report.
#[test]
fn preset_opls_of_the_test_packages_are_clean() {
    for rel in ["ISXD/CompleteIMP", "WrongXmlMimeTypes"] {
        let issues = package_issues(rel);
        let opl: Vec<&str> = opl_codes(&issues)
            .into_iter()
            .filter(|c| c.starts_with("ST2067-10") || c.contains("Opl"))
            .collect();
        assert!(opl.is_empty(), "{rel}: {opl:?}");
    }
}

#[test]
fn sample_opl_alone_has_no_errors() {
    let xml = std::fs::read_to_string(test_data(
        "OPL/OPL_8cf83c32-4949-4f00-b081-01e12b18932f.xml",
    ))
    .unwrap();
    let issues = run(&xml);
    assert!(errors(&issues).is_empty(), "{:?}", codes(&issues));
}
