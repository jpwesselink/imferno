//! The macros of an OPL against the schemas of ST 2067-101, ST 2067-102 and
//! ST 2067-103, each in the edition its namespace names.
//!
//!     cargo test -p imferno-core --test opl_macro_schemas

use imferno_core::xsd::validate_opl_xml;
use imferno_core::ValidationIssue;

const OPL_NS: &str = "http://www.smpte-ra.org/schemas/2067-100/2014";
const S101_14: &str = "http://www.smpte-ra.org/schemas/2067-101/2014/";
const S101_18: &str = "http://www.smpte-ra.org/ns/2067-101/2018/";
const VT: &str = "cpl/virtual-tracks/883f7e10-8923-4540-8e1d-b01b3ca177dd";

/// An OPL with `aliases` and `macros`; the ST 2067-101 parts of edition
/// `base` are bound to `ism`, `lanc`, `pdec`, `penc`, `crop`.
fn opl(base: &str, aliases: &str, macros: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<OutputProfileList xmlns="{OPL_NS}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
  xmlns:ism="{base}scale-macro" xmlns:lanc="{base}lanczos"
  xmlns:pdec="{base}pixel-decoder" xmlns:penc="{base}pixel-encoder"
  xmlns:crop="{base}crop-macro"
  xmlns:cs14="http://www.smpte-ra.org/schemas/2067-102/2014"
  xmlns:cs17="http://www.smpte-ra.org/schemas/2067-102/2017"
  xmlns:arm="http://www.smpte-ra.org/schemas/2067-103/2014">
  <Id>urn:uuid:8cf83c32-4949-4f00-b081-01e12b18932f</Id>
  <IssueDate>2016-06-14T19:22:37Z</IssueDate>
  <CompositionPlaylistId>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</CompositionPlaylistId>
  <AliasList>{aliases}</AliasList>
  <MacroList>{macros}</MacroList>
</OutputProfileList>"#
    )
}

/// The input and output element names of the Image Scale in `base`.
fn scale_names(base: &str) -> (&'static str, &'static str) {
    if base == S101_14 {
        ("InputImageSequence", "OutputImageSequence")
    } else {
        (
            "InputReferenceImageSequence",
            "OutputReferenceImageSequence",
        )
    }
}

fn scale(base: &str, width: &str, parameter_a: &str) -> String {
    let (input, output) = scale_names(base);
    format!(
        r#"<Macro xsi:type="ism:ImageScaleMacroType"><Name>scale-1</Name>
  <ism:{input}><ism:Handle>{VT}</ism:Handle></ism:{input}>
  <ism:{output}><ism:Height>1080</ism:Height><ism:Width>{width}</ism:Width>
    <ism:BoundaryCondition>mirror</ism:BoundaryCondition>
    <ism:Algorithm xsi:type="lanc:LanczosType" parameterA="{parameter_a}"/></ism:{output}></Macro>"#
    )
}

const DECODER: &str = r#"<Macro xsi:type="pdec:PixelDecoderType"><Name>decode-1</Name>
  <pdec:InputImageSequence><pdec:Handle>macros/scale-1/outputs/images</pdec:Handle></pdec:InputImageSequence>
  <pdec:OutputReferenceImageSequence/></Macro>"#;

const ENCODER: &str = r#"<Macro xsi:type="penc:PixelEncoderType"><Name>encode-1</Name>
  <penc:InputReferenceImageSequence><penc:Handle>macros/crop-1/outputs/images</penc:Handle></penc:InputReferenceImageSequence>
  <penc:OutputImageSequence><penc:ColorEncoding>http://www.smpte-ra.org/schemas/2067-102/2014#REC709-RGB-10</penc:ColorEncoding></penc:OutputImageSequence></Macro>"#;

/// A crop whose FillColor has type `fill` (prefixed) and value `value`.
fn crop(fill: &str, value: &str) -> String {
    format!(
        r#"<Macro xsi:type="crop:ImageCropMacroType"><Name>crop-1</Name>
  <crop:InputImageSequence><crop:Handle>macros/decode-1/outputs/images</crop:Handle>
    <crop:ReferenceRectangle>Stored</crop:ReferenceRectangle>
    <crop:Inset><crop:Top>138</crop:Top><crop:Bottom>138</crop:Bottom></crop:Inset>
  </crop:InputImageSequence>
  <crop:OutputImageSequence><crop:Padding/>
    <crop:FillColor xsi:type="{fill}-ColorEncodingType">{value}</crop:FillColor>
  </crop:OutputImageSequence></Macro>"#
    )
}

/// An audio routing macro with one input of gain `gain`.
fn arm(gain: &str) -> String {
    format!(
        r#"<Macro xsi:type="arm:AudioRoutingMixingMacroType"><Name>arm-1</Name>
  <arm:OutputEntityList><arm:OutputAudioChannel><arm:Handle>left</arm:Handle>
    <arm:InputEntityList><arm:InputEntity><arm:Handle>{VT}</arm:Handle><arm:Gain>{gain}</arm:Gain></arm:InputEntity></arm:InputEntityList>
  </arm:OutputAudioChannel></arm:OutputEntityList></Macro>"#
    )
}

/// An Alias whose Handle uses the MCA dictionary keyword of ST 2067-103
/// `edition`.
fn mca_alias(edition: &str) -> String {
    let keyword = match edition {
        "2014" => "MCADictionaryLabelID",
        _ => "MCALabelDictionaryID",
    };
    format!(
        r#"<Alias handle="cpl/virtual-tracks/54263c13-18ab-4456-8b66-2c48584da330?{keyword}=06.0e.2b.34.04.01.01.0d.03.02.01.01.00.00.00.00">L</Alias>"#
    )
}

fn codes(issues: &[ValidationIssue]) -> Vec<&str> {
    issues.iter().map(|i| i.code.as_str()).collect()
}

/// A clean OPL with every macro type of each edition has no schema finding.
#[test]
fn every_macro_type_of_each_edition_is_schema_clean() {
    for (base, fill) in [
        (S101_14, "cs14:REC709-RGB-10"),
        (S101_14, "cs17:REC2020-RGB-10"),
        (S101_18, "cs17:REC2020-RGB-10"),
        // A scheme only ST 2067-102:2022 defines, in a crop of 2018.
        (S101_18, "cs17:COLOR8-VideoDataRange-YCbCr-10"),
    ] {
        for edition in ["2014", "2021"] {
            let macros = [
                scale(base, "1920", "3"),
                DECODER.to_string(),
                crop(fill, "64 64 64"),
                ENCODER.to_string(),
                arm("-1.5"),
            ]
            .concat();
            let xml = opl(base, &mca_alias(edition), &macros);
            let issues = validate_opl_xml(&xml);
            assert!(issues.is_empty(), "{base} {fill} {edition}: {:#?}", issues);
        }
    }
}

/// A fault in a macro is a rule of the macro's standard, in the edition its
/// namespace names.
#[test]
fn a_broken_macro_is_a_rule_of_its_edition() {
    for (base, edition) in [(S101_14, "2014"), (S101_18, "2018")] {
        let (_, output) = scale_names(base);
        let cases = [
            (
                scale(base, "wide", "3"),
                format!("ST2067-101:{edition}:10.1/ImageScale{output}ValueInvalid"),
            ),
            (
                scale(base, "1920", "-3"),
                format!("ST2067-101:{edition}:A/LanczosTypeValueInvalid"),
            ),
            // LanczosType extends the empty ScalingAlgorithmType with an
            // attribute only: it has empty content.
            (
                scale(base, "1920", "3").replace(
                    r#"parameterA="3"/>"#,
                    r#"parameterA="3"><lanc:Taps>4</lanc:Taps></ism:Algorithm>"#,
                ),
                format!("ST2067-101:{edition}:A/LanczosTypeUnexpectedElement"),
            ),
            (
                DECODER.replace("<pdec:OutputReferenceImageSequence/>", ""),
                format!("ST2067-101:{edition}:7.1/PixelDecoderTypeElementMissing"),
            ),
            (
                ENCODER.replace("<penc:Handle>", "<penc:Annotation>a</penc:Annotation><penc:Bogus/><penc:Handle>"),
                format!(
                    "ST2067-101:{edition}:8.1/PixelEncoderInputReferenceImageSequenceUnexpectedElement"
                ),
            ),
            (
                crop("cs17:REC2020-RGB-10", "64 64 64").replace(">Stored<", ">Visible<"),
                format!("ST2067-101:{edition}:9.1/ImageCropInputImageSequenceValueInvalid"),
            ),
            (
                crop("cs17:REC2020-RGB-10", "64 64 64").replace(">138<", ">-2<"),
                format!("ST2067-101:{edition}:9.1/RectanglePaddingTypeValueInvalid"),
            ),
        ];
        for (m, code) in cases {
            let issues = validate_opl_xml(&opl(base, "", &m));
            assert!(
                issues.iter().any(|i| i.code == code),
                "{code}: {:?}",
                codes(&issues)
            );
        }
    }
}

/// A FillColor value is checked against the ST 2067-102 edition whose
/// ColorEncodingType the crop's edition has: a type of the 2017 namespace
/// is the 2017 one in a 2014 crop and the 2022 one in a 2018 crop.
#[test]
fn fill_color_types_take_the_edition_of_their_crop() {
    let out_of_range = crop("cs17:REC2020-RGB-10", "64 64 1024");
    let issues = validate_opl_xml(&opl(S101_14, "", &out_of_range));
    assert!(
        issues
            .iter()
            .any(|i| i.code == "ST2067-102:2017:4.1/REC2020RGB10ColorEncodingTypeValueInvalid"),
        "{:?}",
        codes(&issues)
    );
    let issues = validate_opl_xml(&opl(S101_18, "", &out_of_range));
    assert!(
        issues
            .iter()
            .any(|i| i.code == "ST2067-102:2022:4.1/REC2020RGB10ColorEncodingTypeValueInvalid"),
        "{:?}",
        codes(&issues)
    );
    // Each item of a triplet is an integer in the range of its type.
    for value in ["64 64 x", "64 -1 64"] {
        let issues = validate_opl_xml(&opl(S101_18, "", &crop("cs17:REC2020-RGB-10", value)));
        assert!(
            issues
                .iter()
                .any(|i| i.code == "ST2067-102:2022:4.1/REC2020RGB10ColorEncodingTypeValueInvalid"),
            "{value}: {:?}",
            codes(&issues)
        );
    }
    let issues = validate_opl_xml(&opl(S101_14, "", &crop("cs14:REC709-RGB-8", "1 2")));
    assert!(
        issues
            .iter()
            .any(|i| i.code == "ST2067-102:2014:4.1/REC709RGB8ColorEncodingTypeValueInvalid"),
        "{:?}",
        codes(&issues)
    );
    // A scheme of ST 2067-102:2022 is no type of the 2017 edition, which a
    // 2014 crop takes.
    let only_2022 = crop("cs17:COLOR8-VideoDataRange-YCbCr-10", "64 64 64");
    let issues = validate_opl_xml(&opl(S101_14, "", &only_2022));
    assert!(
        issues
            .iter()
            .any(|i| i.full_text().contains("COLOR8-VideoDataRange-YCbCr-10")),
        "{:?}",
        codes(&issues)
    );
}

/// ST 2067-103:2014 and 2021 publish the same schema in one namespace: a
/// finding is reported in the edition the OPL's MCA Handles follow.
#[test]
fn audio_routing_findings_follow_the_mca_keyword() {
    for edition in ["2014", "2021"] {
        let xml = opl(S101_14, &mca_alias(edition), &arm("20.5"));
        let issues = validate_opl_xml(&xml);
        let code = format!("ST2067-103:{edition}:6.2/InputEntityTypeValueInvalid");
        assert!(
            issues.iter().any(|i| i.code == code),
            "{code}: {:?}",
            codes(&issues)
        );
    }
}

/// The Name of a macro, declared by opl:MacroType, is checked as part of
/// the macro's type.
#[test]
fn a_bad_macro_name_is_a_rule_of_the_macro_type() {
    let xml = opl(S101_14, "", &DECODER.replace("decode-1", "decode 1"));
    let issues = validate_opl_xml(&xml);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "ST2067-101:2014:7.1/PixelDecoderTypeValueInvalid"),
        "{:?}",
        codes(&issues)
    );
}

/// The xsi:type of a FillColor names a type derived from ColorEncodingType.
/// A triplet type of ST 2067-102 is a simple type, no color encoding type:
/// the FillColor is one the crop's schema does not allow. (The crates.io
/// uppsala needs the macro schemas rewritten, which loses this check.)
#[cfg(feature = "uppsala-patched")]
#[test]
fn a_fill_color_type_not_derived_from_color_encoding_type_is_a_schema_rule() {
    for (base, edition) in [(S101_14, "2014"), (S101_18, "2018")] {
        let bad = crop("cs17:REC2020-RGB-10", "64 64 64").replace(
            "cs17:REC2020-RGB-10-ColorEncodingType",
            "cs17:Integer1024TripletType",
        );
        let issues = validate_opl_xml(&opl(base, "", &bad));
        let code =
            format!("ST2067-101:{edition}:9.1/ImageCropOutputImageSequenceUnexpectedElement");
        assert!(
            issues
                .iter()
                .any(|i| i.code == code && i.full_text().contains("not derived")),
            "{code}: {:#?}",
            issues
                .iter()
                .map(|i| (&i.code, i.full_text()))
                .collect::<Vec<_>>()
        );
    }
}
