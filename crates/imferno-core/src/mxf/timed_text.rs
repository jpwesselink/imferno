//! ST 2067-2 §5.4 timed-text essence rules, evaluated against the
//! RegXML produced by `mxf::metadata::parse_mxf_to_regxml`.
//!
//! The rules run on track files that carry a `DCTimedTextDescriptor` (the
//! RegXML class of the ST 429-5 Timed Text Descriptor):
//!
//! - **§5.4.2 / ST 429-5 Annex A Table A.1** — Mapping Kind byte in the
//!   essence container UL must be `0x13` (Timed Text).
//! - **§5.4** — `UCSEncoding` must be UTF-8.
//! - **§5.4.2** — `NamespaceURI` is an IMSC 1.0 profile designator (2016);
//!   not empty (2020); 2013 (SMPTE-TT) has no such rule.
//! - **§5.4.5/6** — `DCTimedTextResourceSubDescriptor.MIMEType` is
//!   `image/png` or `application/x-font-opentype`; 2020 also allows
//!   `font/otf`.
//! - **2020 §5.4.1** — no `DataEssenceCoding` item.
//!
//! Native-only (same constraint as other `mxf::*` essence modules).

use std::path::Path;

use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::diagnostics::rule::Edition;
use crate::diagnostics::{Location, ValidationIssue};

/// Whether the RegXML is that of a timed-text track file: it carries a
/// `DCTimedTextDescriptor`.
pub fn is_timed_text(regxml: &str) -> bool {
    regxml.contains(":DCTimedTextDescriptor")
}

/// Apply the timed-text rules to the RegXML of a track file. Returns an
/// empty Vec when the file carries no timed-text descriptor.
/// `spec_ed` is the ST 2067-2 edition applied to the track file.
pub fn check_timed_text(
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if !is_timed_text(regxml) {
        return issues;
    }
    // The File Descriptor (a DCTimedTextDescriptor), what these rules are
    // about unless they say otherwise.
    let descriptor = crate::mxf::places::file_descriptor(regxml);
    let on_file =
        |issue: ValidationIssue| issue.with_location(Location::mxf_set(path, descriptor.as_str()));
    // The `k`-th (from 0) DCTimedTextResourceSubDescriptor.
    let resource = |k: usize, issue: ValidationIssue| {
        issue.with_location(Location::mxf_set(
            path,
            format!("DCTimedTextResourceSubDescriptor[{}]", k + 1),
        ))
    };

    // 2020 §5.4.1: "The DataEssenceCoding items shall not be present in a
    // Timed Text Track File."
    if st2067_2::TimedTextDataEssenceCodingPresent.in_edition(spec_ed) {
        if let Some(coding) = extract_field(regxml, "DataEssenceCoding") {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextDataEssenceCodingPresent,
                    spec_ed,
                    "This timed text track file carries a DataEssenceCoding item, which is not allowed.",
                )
                .with_suggestion("Remove the DataEssenceCoding item from the header metadata.")
                .with_detail(format!(
                    "MXF {} carries DataEssenceCoding = '{}'; ST 2067-2:2020 §5.4.1: the \
                     DataEssenceCoding items shall not be present in a Timed Text Track File.",
                    path.display(),
                    coding.trim(),
                )),
            ));
        }
    }

    // §5.4.2 / ST 429-5 Annex A Table A.1 — timed-text essence container
    // UL byte 14 (Mapping Kind, 1-indexed; index 13) must be 0x13 (Timed Text).
    // The canonical ST 429-5 container UL is
    // 060e2b34.0401010a.0d010301.02130101: 0x13 sits at index 13 and
    // index 14 is 0x01 (AUDIT-7 — checking index 14 false-positived on
    // every conformant timed-text file).
    if let Some(cf) = extract_field(regxml, "ContainerFormat") {
        if let Some(bytes) = crate::mxf::audio_mca::parse_ul_bytes(&cf) {
            if bytes[13] != 0x13 {
                issues.push(on_file(
                    ValidationIssue::from_rule(
                        &st2067_2::TimedTextMappingKindNot0x13,
                        spec_ed,
                        "This timed text track file is not wrapped as IMSC (mapping kind 0x13).",
                    )
                    .with_detail(format!(
                        "MXF {} timed-text ContainerFormat UL byte 14 = 0x{:02x} \
                         — ST 429-5 §7 requires Mapping Kind = 0x13 for IMSC. \
                         ContainerFormat = {}",
                        path.display(),
                        bytes[13],
                        cf.trim(),
                    )),
                ));
            }
        }
    }

    // §5.4 — UCSEncoding must be UTF-8.
    if let Some(enc) = extract_field(regxml, "UCSEncoding") {
        let enc = enc.trim();
        if !enc.eq_ignore_ascii_case("UTF-8") && !enc.eq_ignore_ascii_case("UTF8") {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextUCSEncodingNotUTF8,
                    spec_ed,
                    format!("This timed text track file uses {enc} encoding; IMF requires UTF-8."),
                )
                .with_detail(format!(
                    "MXF {} DCTimedTextDescriptor UCSEncoding = '{}' — ST 2067-2 §5.4 requires UTF-8.",
                    path.display(),
                    enc,
                )),
            ));
        }
    }

    // §5.4.2 — NamespaceURI. 2016 names the IMSC 1.0 profiles; the IMSC 1.1
    // designators are a 2020 matter. ST 2067-2:2013 carries SMPTE-TT, not
    // IMSC: no namespace rule there.
    let ns_rule = st2067_2::TimedTextNamespaceNotIMSC.in_edition(spec_ed);
    if let Some(ns) = extract_field(regxml, "NamespaceURI").filter(|_| ns_rule) {
        let ns = ns.trim();
        const IMSC1: &[&str] = &[
            "http://www.w3.org/ns/ttml/profile/imsc1/text",
            "http://www.w3.org/ns/ttml/profile/imsc1/image",
        ];
        // 2020 §5.4.2: NamespaceURI shall be a profile designator of a
        // profile the Document Instance conforms to, and its Note allows
        // designators of superset profiles beyond IMSC 1.1. imferno cannot
        // test conformance to an arbitrary profile, so for 2020 only an
        // empty value is reported.
        let violates = if spec_ed == St2067_2Edition::V2020 {
            ns.is_empty()
        } else {
            !IMSC1.contains(&ns)
        };
        if violates {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextNamespaceNotIMSC,
                    spec_ed,
                    "This timed text track file does not name an IMSC1 profile.",
                )
                .with_detail(format!(
                    "MXF {} DCTimedTextDescriptor NamespaceURI = '{}' — ST 2067-2:{} §5.4.2 \
                     requires {}.",
                    path.display(),
                    ns,
                    spec_ed.label(),
                    if spec_ed == St2067_2Edition::V2020 {
                        "a profile designator"
                    } else {
                        "an IMSC 1.0 profile designator (imsc1/text or imsc1/image)"
                    },
                )),
            ));
        }
    }

    // §5.4.5/6 — DCTimedTextResourceSubDescriptor MIME types: image/png
    // (image resources) or an OpenType font MIME (font resources). font/otf
    // is a 2020 addition (§5.4.6); 2013 and 2016 allow only
    // application/x-font-opentype.
    let acceptable: &[&str] = if spec_ed == St2067_2Edition::V2020 {
        &["image/png", "application/x-font-opentype", "font/otf"]
    } else {
        &["image/png", "application/x-font-opentype"]
    };
    for (k, mime) in extract_all_fields(regxml, "MIMEType")
        .into_iter()
        .enumerate()
    {
        let mime = mime.trim();
        if !acceptable.contains(&mime) {
            issues.push(resource(
                k,
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextResourceMIMETypeUnsupported,
                    spec_ed,
                    format!("A timed text resource has type '{mime}', which IMF does not allow."),
                )
                .with_detail(format!(
                    "MXF {} DCTimedTextResourceSubDescriptor MIMEType = '{}' — ST 2067-2:{} \
                     §5.4.5/6 allows {}.",
                    path.display(),
                    mime,
                    spec_ed.label(),
                    acceptable.join(", "),
                )),
            ));
        } else if mime == "application/x-font-opentype"
            && st2067_2::FontMediaTypeLegacy.in_edition(spec_ed)
        {
            issues.push(resource(
                k,
                ValidationIssue::from_rule(
                    &st2067_2::FontMediaTypeLegacy,
                    spec_ed,
                    "A font in this timed text track file uses the older media type; font/otf is preferred.",
                )
                .with_suggestion(
                    "Use font/otf unless readers of earlier editions of ST 2067-2 must read the file.",
                )
                .with_detail(format!(
                    "MXF {} DCTimedTextResourceSubDescriptor MIMEType = '{mime}'",
                    path.display()
                )),
            ));
        }
    }

    issues
}

// Reuse the audio_mca module's XML helpers — they live there because
// they were written first; export-and-import is cleaner than duplicating.
use crate::mxf::audio_mca::{extract_all_fields, extract_field};

#[cfg(test)]
mod tests {
    use super::*;

    /// The header metadata of a real IMSC text track file
    /// (TimedTextImageAndTextProfile/Plugfest_IMSC_text_IMP1_01_en_tt.mxf)
    /// as `mxf::metadata` converts it, with the given values.
    fn descriptor(cf: &str, ucs: &str, ns: &str, extra: &str) -> String {
        format!(
            r#"<ns1:SourcePackage xmlns:ns1="http://www.smpte-ra.org/reg/395/2014/13/1/aaf">
  <ns2:EssenceDescription xmlns:ns2="http://www.smpte-ra.org/reg/335/2012">
    <ns1:DCTimedTextDescriptor>
      <ns2:InstanceID>urn:uuid:a2f8a3b8-81db-40e2-a442-8b21910a756b</ns2:InstanceID>
      {extra}
      <ns2:LinkedTrackID>2</ns2:LinkedTrackID>
      <ns2:SampleRate>24000/1001</ns2:SampleRate>
      <ns2:EssenceLength>6240</ns2:EssenceLength>
      <ns2:ContainerFormat>{cf}</ns2:ContainerFormat>
      <ns2:ResourceID>urn:uuid:f11df682-3d2f-4b4a-862f-e460b94bd366</ns2:ResourceID>
      <ns2:UCSEncoding>{ucs}</ns2:UCSEncoding>
      <ns2:NamespaceURI>{ns}</ns2:NamespaceURI>
      <ns2:RFC5646LanguageTagList>en</ns2:RFC5646LanguageTagList>
    </ns1:DCTimedTextDescriptor>
  </ns2:EssenceDescription>
</ns1:SourcePackage>"#
        )
    }

    const CF: &str = "urn:smpte:ul:060e2b34.0401010a.0d010301.02130101";
    const IMSC1_TEXT: &str = "http://www.w3.org/ns/ttml/profile/imsc1/text";
    const IMSC11_TEXT: &str = "http://www.w3.org/ns/ttml/profile/imsc1.1/text";

    fn real(ucs: &str, ns: &str, extra: &str) -> String {
        descriptor(CF, ucs, ns, extra)
    }

    fn resource(mime: &str) -> String {
        format!(
            r#"<ns2:SubDescriptors><ns1:DCTimedTextResourceSubDescriptor>
        <ns2:AncillaryResourceID>urn:uuid:3dab08a2-6aab-57c3-bd80-e07d58bece3f</ns2:AncillaryResourceID>
        <ns2:MIMEType>{mime}</ns2:MIMEType>
        <ns2:EssenceStreamID>10</ns2:EssenceStreamID>
      </ns1:DCTimedTextResourceSubDescriptor></ns2:SubDescriptors>"#
        )
    }

    fn codes(xml: &str, ed: St2067_2Edition) -> Vec<String> {
        check_timed_text(xml, Path::new("/tt.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    #[test]
    fn skips_non_timed_text_mxf() {
        let xml = r#"<ns1:Preface><ns1:WAVEPCMDescriptor/></ns1:Preface>"#;
        assert!(codes(xml, St2067_2Edition::V2016).is_empty());
    }

    /// The rules run on a `DCTimedTextDescriptor`.
    #[test]
    fn dc_timed_text_descriptor_is_checked() {
        assert!(codes(&real("UTF-8", IMSC1_TEXT, ""), St2067_2Edition::V2016).is_empty());
        assert_eq!(
            codes(&real("UTF-7", IMSC1_TEXT, ""), St2067_2Edition::V2016),
            ["ST2067-2:2016:4.3/TimedTextUCSEncodingNotUTF8"]
        );
    }

    #[test]
    fn flags_timed_text_mapping_kind_not_0x13() {
        // Mapping Kind (index 13, zero-indexed) = 0x12, not 0x13; index 14
        // is 0x01 as in the canonical UL, so only the correct byte trips it.
        let xml = descriptor(
            "urn:smpte:ul:060e2b34.0401010a.0d010301.02120101",
            "UTF-8",
            IMSC1_TEXT,
            "",
        );
        assert_eq!(
            codes(&xml, St2067_2Edition::V2016),
            ["ST2067-2:2016:5.4.2/TimedTextMappingKindNot0x13"]
        );
    }

    #[test]
    fn flags_non_imsc_namespace() {
        let xml = real("UTF-8", "http://example.org/not-imsc", "");
        assert_eq!(
            codes(&xml, St2067_2Edition::V2016),
            ["ST2067-2:2016:5.4.2/TimedTextNamespaceNotIMSC"]
        );
    }

    /// 2016 §5.4.2 names the IMSC 1.0 profiles; an IMSC 1.1 designator is a
    /// 2020 addition. 2013 (SMPTE-TT) has no namespace rule.
    #[test]
    fn namespace_imsc11_is_2020_only() {
        let xml = real("UTF-8", IMSC11_TEXT, "");
        assert_eq!(
            codes(&xml, St2067_2Edition::V2016),
            ["ST2067-2:2016:5.4.2/TimedTextNamespaceNotIMSC"]
        );
        assert!(codes(&xml, St2067_2Edition::V2020).is_empty());
        assert!(codes(&xml, St2067_2Edition::V2013).is_empty());
    }

    /// 2020 §5.4.2 Note: designators of superset profiles are allowed, so a
    /// non-IMSC designator is not reported for 2020; an empty one is.
    #[test]
    fn namespace_2020_accepts_superset_designators() {
        let flagged = |ns: &str| {
            check_timed_text(
                &real("UTF-8", ns, ""),
                Path::new("/synth.mxf"),
                St2067_2Edition::V2020,
            )
            .iter()
            .any(|i| i.is(&st2067_2::TimedTextNamespaceNotIMSC))
        };
        assert!(!flagged("http://example.org/superset-profile"));
        assert!(flagged(""));
    }

    #[test]
    fn flags_unsupported_resource_mime_type() {
        let xml = real("UTF-8", IMSC1_TEXT, &resource("application/json"));
        assert_eq!(
            codes(&xml, St2067_2Edition::V2016),
            ["ST2067-2:2016:5.4.5/TimedTextResourceMIMETypeUnsupported"]
        );
    }

    #[test]
    fn accepts_png_and_opentype_resources() {
        let xml = real(
            "UTF-8",
            IMSC1_TEXT,
            &format!(
                "{}{}",
                resource("image/png"),
                resource("application/x-font-opentype")
            ),
        );
        for ed in [St2067_2Edition::V2013, St2067_2Edition::V2016] {
            assert!(codes(&xml, ed).is_empty(), "{ed:?}");
        }
        assert_eq!(
            codes(&xml, St2067_2Edition::V2020),
            ["ST2067-2:2020:5.4.6/FontMediaTypeLegacy"]
        );
    }

    /// 2020 §5.4.6: application/x-font-opentype should not be used unless
    /// compatibility with earlier editions is wanted, which the file does
    /// not say: an Info, once per resource.
    #[test]
    fn legacy_font_media_type_is_noted_under_2020() {
        let legacy = real(
            "UTF-8",
            IMSC1_TEXT,
            &resource("application/x-font-opentype"),
        );
        let found = check_timed_text(&legacy, Path::new("/tt.mxf"), St2067_2Edition::V2020);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].severity, crate::Severity::Info);
        assert!(codes(
            &real("UTF-8", IMSC1_TEXT, &resource("font/otf")),
            St2067_2Edition::V2020
        )
        .is_empty());
    }

    /// font/otf is a 2020 addition (§5.4.6); 2013 and 2016 allow only
    /// application/x-font-opentype.
    #[test]
    fn font_otf_is_2020_only() {
        let otf = real("UTF-8", IMSC1_TEXT, &resource("font/otf"));
        for ed in [St2067_2Edition::V2013, St2067_2Edition::V2016] {
            assert_eq!(
                codes(&otf, ed),
                [format!(
                    "ST2067-2:{}:5.4.5/TimedTextResourceMIMETypeUnsupported",
                    ed.label()
                )]
            );
        }
        assert!(codes(&otf, St2067_2Edition::V2020).is_empty());
    }

    /// 2020 §5.4.1 forbids DataEssenceCoding in a Timed Text Track File;
    /// 2013 and 2016 have no such rule.
    #[test]
    fn data_essence_coding_in_timed_text_is_2020_only() {
        let xml = real(
            "UTF-8",
            IMSC1_TEXT,
            "<ns2:DataEssenceCoding>urn:smpte:ul:060e2b34.04010105.0e090606.00000000</ns2:DataEssenceCoding>",
        );
        assert_eq!(
            codes(&xml, St2067_2Edition::V2020),
            ["ST2067-2:2020:5.4.1/TimedTextDataEssenceCodingPresent"]
        );
        assert!(codes(&xml, St2067_2Edition::V2016).is_empty());
        assert!(codes(&xml, St2067_2Edition::V2013).is_empty());
    }
}
