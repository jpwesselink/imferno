//! ST 2067-2 §5.4 rules on the timed text document of a Timed Text Track
//! File, read from its essence element (ST 429-5 wraps the document as one
//! clip-wrapped element; no picture or sound essence is read), together
//! with the Timed Text Descriptor in the header metadata (RegXML):
//!
//! - **§4.3** — the document is UTF-8 (its XML declaration).
//! - **§5.4.3** — the TimedTextResourceID of the head metadata (2013: one
//!   shall be present) equals the descriptor's Resource ID; with a single
//!   language, the root `xml:lang` names it.
//! - **§5.4.5** — each distinct background image URI has an Ancillary
//!   Resource whose AncillaryResourceID is the Type 5 UUID of the URI
//!   (NameSpace_URL) and whose MIME type is image/png; (2013, 2016) no two
//!   image resources share a URI.
//! - **§5.4.6** — each referenced font family that is not generic has an
//!   Ancillary Resource whose AncillaryResourceID is the Type 5 UUID of the
//!   family name (Name Space ID b6cc57a0-87e7-4e75-b1c3-3359f3ae8817).

use std::collections::BTreeSet;
use std::path::Path;

use sha1::Digest;

use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::{extract_all_fields, extract_field};

const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";
const TTS_NS: &str = "http://www.w3.org/ns/ttml#styling";
const SMPTE_TT_NS: &str = "http://www.smpte-ra.org/schemas/2052-1/2010/smpte";

/// RFC 4122 NameSpace_URL.
const NAMESPACE_URL: [u8; 16] = [
    0x6b, 0xa7, 0xb8, 0x11, 0x9d, 0xad, 0x11, 0xd1, 0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30, 0xc8,
];
/// §5.4.6: the Name Space ID of font resource ids.
const NAMESPACE_FONT: [u8; 16] = [
    0xb6, 0xcc, 0x57, 0xa0, 0x87, 0xe7, 0x4e, 0x75, 0xb1, 0xc3, 0x33, 0x59, 0xf3, 0xae, 0x88, 0x17,
];

/// TTML generic font families (TTML1 §8.2.13 and the TTML2 additions).
const GENERIC_FAMILIES: &[&str] = &[
    "default",
    "monospace",
    "sansSerif",
    "serif",
    "monospaceSansSerif",
    "monospaceSerif",
    "proportionalSansSerif",
    "proportionalSerif",
    "emoji",
];

/// The RFC 4122 Type 5 UUID of `name` in `namespace`, lower-case hyphenated.
fn type5(namespace: &[u8; 16], name: &str) -> String {
    let mut h = sha1::Sha1::new();
    h.update(namespace);
    h.update(name.as_bytes());
    let d = h.finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&d[..16]);
    b[6] = (b[6] & 0x0f) | 0x50;
    b[8] = (b[8] & 0x3f) | 0x80;
    uuid::Uuid::from_bytes(b).hyphenated().to_string()
}

fn bare_uuid(v: &str) -> String {
    let v = v.trim().to_ascii_lowercase();
    v.strip_prefix("urn:uuid:").unwrap_or(&v).to_string()
}

/// What the checks read from the document.
#[derive(Default, Debug)]
struct Document {
    encoding: Option<String>,
    root_lang: Option<String>,
    resource_ids: Vec<String>,
    images: BTreeSet<String>,
    fonts: BTreeSet<String>,
}

fn read_document(doc: &str) -> Option<Document> {
    use quick_xml::events::Event;
    use quick_xml::name::ResolveResult;

    let mut reader = quick_xml::NsReader::from_str(doc);
    let mut out = Document::default();
    let mut path: Vec<String> = Vec::new();
    let mut in_resource_id = false;
    let mut text = String::new();
    loop {
        let (_, event) = reader.read_resolved_event().ok()?;
        match event {
            Event::Decl(d) => {
                if let Some(Ok(enc)) = d.encoding() {
                    out.encoding = Some(enc.trim().to_string());
                }
            }
            Event::Start(ref e) | Event::Empty(ref e) => {
                let local = e.local_name().as_ref().to_string();
                for a in e.attributes().flatten() {
                    let (ns, alocal) = reader.resolver().resolve_attribute(a.key);
                    let ns = match ns {
                        ResolveResult::Bound(n) => n.as_ref().to_string(),
                        _ => String::new(),
                    };
                    let alocal = alocal.as_ref().to_string();
                    let Ok(value) = a.normalized_value(quick_xml::XmlVersion::Implicit1_0) else {
                        continue;
                    };
                    match (ns.as_str(), alocal.as_str()) {
                        (XML_NS, "lang") if path.is_empty() => {
                            out.root_lang = Some(value.trim().to_string());
                        }
                        (SMPTE_TT_NS, "backgroundImage") => {
                            let v = value.trim();
                            // A fragment names an image embedded in the document.
                            if !v.is_empty() && !v.starts_with('#') {
                                out.images.insert(v.to_string());
                            }
                        }
                        (TTS_NS, "fontFamily") => {
                            for f in value.split(',') {
                                let f = f.trim().trim_matches(|c| c == '"' || c == '\'').trim();
                                if !f.is_empty() && !GENERIC_FAMILIES.contains(&f) {
                                    out.fonts.insert(f.to_string());
                                }
                            }
                        }
                        _ => {}
                    }
                }
                let is_start = matches!(event, Event::Start(_));
                if is_start {
                    in_resource_id = local == "TimedTextResourceID"
                        && path.len() == 3
                        && path[1] == "head"
                        && path[2] == "metadata";
                    text.clear();
                    path.push(local);
                }
            }
            Event::Text(t) => {
                if in_resource_id {
                    text.push_str(&quick_xml::escape::unescape(&t).ok()?);
                }
            }
            Event::End(_) => {
                if in_resource_id {
                    out.resource_ids.push(text.trim().to_string());
                    in_resource_id = false;
                }
                path.pop();
            }
            Event::Eof => return Some(out),
            _ => {}
        }
    }
}

/// Apply the document rules. `doc` is the essence element of the Track
/// File, `regxml` its header metadata.
pub fn check_timed_text_document(
    doc: &[u8],
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if !crate::mxf::timed_text::is_timed_text(regxml) {
        return issues;
    }
    let on_file =
        |issue: ValidationIssue| issue.with_location(Location::new().with_file(path.to_path_buf()));
    let file = path.display();

    // §4.3: UTF-8.
    let text = match std::str::from_utf8(doc) {
        Ok(t) => t,
        Err(_) => {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::XmlDocumentNotUtf8,
                    spec_ed,
                    "The timed text document of this track file is not UTF-8.",
                )
                .with_detail(format!("MXF {file}: the document is not valid UTF-8")),
            ));
            return issues;
        }
    };
    let Some(d) = read_document(text.trim_start_matches('\u{feff}')) else {
        return issues;
    };
    if let Some(enc) = d
        .encoding
        .as_deref()
        .filter(|e| !e.eq_ignore_ascii_case("UTF-8"))
    {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st2067_2::XmlDocumentNotUtf8,
                spec_ed,
                "The timed text document of this track file is not declared as UTF-8.",
            )
            .with_detail(format!("MXF {file}: XML declaration encoding=\"{enc}\"")),
        ));
    }

    // §5.4.3: TimedTextResourceID.
    let resource_id = extract_field(regxml, "ResourceID").map(|v| bare_uuid(&v));
    if st2067_2::TimedTextResourceIdMissing.in_edition(spec_ed) && d.resource_ids.len() != 1 {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextResourceIdMissing,
                spec_ed,
                format!(
                    "The timed text document has {} TimedTextResourceID elements instead of one.",
                    d.resource_ids.len()
                ),
            )
            .with_detail(format!("MXF {file}: head/metadata/TimedTextResourceID")),
        ));
    }
    if let Some(rid) = &resource_id {
        for v in d.resource_ids.iter().filter(|v| bare_uuid(v) != *rid) {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextResourceIdMismatch,
                    spec_ed,
                    "The timed text document names a different resource than its descriptor.",
                )
                .with_detail(format!(
                    "MXF {file}: TimedTextResourceID {v}; descriptor ResourceID urn:uuid:{rid}"
                )),
            ));
        }
    }

    // §5.4.3: a single language is named by the root xml:lang.
    let tags: Vec<String> = extract_field(regxml, "RFC5646LanguageTagList")
        .map(|v| {
            v.split(|c: char| c == ',' || c.is_whitespace())
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if let ([tag], Some(lang)) = (tags.as_slice(), d.root_lang.as_deref()) {
        if !lang.eq_ignore_ascii_case(tag) {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextRootLanguage,
                    spec_ed,
                    "The language of the timed text document differs from the one its descriptor names.",
                )
                .with_detail(format!(
                    "MXF {file}: root xml:lang \"{lang}\"; RFC5646LanguageTagList {tag}"
                )),
            ));
        }
    }

    // §5.4.5 / §5.4.6: referenced images and fonts are carried as Ancillary
    // Resources with Type 5 ids.
    let resources: Vec<(String, String)> = extract_all_fields(regxml, "AncillaryResourceID")
        .into_iter()
        .map(|v| bare_uuid(&v))
        .zip(
            extract_all_fields(regxml, "MIMEType")
                .into_iter()
                .map(|m| m.trim().to_string())
                .chain(std::iter::repeat(String::new())),
        )
        .collect();
    // §5.4.6: font/otf is a 2020 addition.
    let font_types: &[&str] = if spec_ed == St2067_2Edition::V2020 {
        &["font/otf", "application/x-font-opentype"]
    } else {
        &["application/x-font-opentype"]
    };
    let has = |id: &str, mimes: &[&str]| {
        resources
            .iter()
            .any(|(rid, m)| rid == id && mimes.contains(&m.as_str()))
    };
    let missing_images: Vec<String> = d
        .images
        .iter()
        .filter(|uri| !has(&type5(&NAMESPACE_URL, uri), &["image/png"]))
        .map(|uri| format!("{uri} (expected urn:uuid:{})", type5(&NAMESPACE_URL, uri)))
        .collect();
    if !missing_images.is_empty() {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextImageResourceMissing,
                spec_ed,
                format!(
                    "{} image(s) the timed text document uses are not carried in the track file.",
                    missing_images.len()
                ),
            )
            .with_detail(format!(
                "MXF {file}: no image/png Ancillary Resource for {}",
                missing_images.join(", ")
            )),
        ));
    }
    let missing_fonts: Vec<String> = d
        .fonts
        .iter()
        .filter(|f| !has(&type5(&NAMESPACE_FONT, f), font_types))
        .map(|f| format!("{f} (expected urn:uuid:{})", type5(&NAMESPACE_FONT, f)))
        .collect();
    if !missing_fonts.is_empty() {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextFontResourceMissing,
                spec_ed,
                format!(
                    "{} font(s) the timed text document uses are not carried in the track file.",
                    missing_fonts.len()
                ),
            )
            .with_detail(format!(
                "MXF {file}: no font Ancillary Resource for {}",
                missing_fonts.join(", ")
            )),
        ));
    }
    issues
}

/// (2013, 2016 §5.4.5) no two image resources share a URI: two Ancillary
/// Resources with one id (the id is made from the URI). Header metadata
/// only.
pub fn check_ancillary_resource_ids(
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if !st2067_2::TimedTextImageUriDuplicate.in_edition(spec_ed)
        || !crate::mxf::timed_text::is_timed_text(regxml)
    {
        return issues;
    }
    let mut seen: Vec<String> = Vec::new();
    let mut dup: BTreeSet<String> = BTreeSet::new();
    let ids = extract_all_fields(regxml, "AncillaryResourceID");
    let mimes = extract_all_fields(regxml, "MIMEType");
    for (id, mime) in ids.iter().zip(mimes.iter()) {
        if mime.trim() != "image/png" {
            continue;
        }
        let id = bare_uuid(id);
        if seen.contains(&id) {
            dup.insert(id);
        } else {
            seen.push(id);
        }
    }
    if !dup.is_empty() {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextImageUriDuplicate,
                spec_ed,
                "Two image resources of this timed text track file have the same URI.",
            )
            .with_detail(format!(
                "MXF {}: AncillaryResourceID {} appears more than once",
                path.display(),
                dup.into_iter().collect::<Vec<_>>().join(", ")
            ))
            .with_location(Location::new().with_file(path.to_path_buf())),
        );
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::Edition;

    #[test]
    fn type5_ids_match_the_examples_of_the_standard() {
        // 2016 and 2020 §5.4.5, §5.4.6.
        assert_eq!(
            type5(&NAMESPACE_URL, "animage.png"),
            "1c939cc8-f4b5-503b-9c47-f7445a85ba11"
        );
        assert_eq!(
            type5(&NAMESPACE_FONT, "Arial"),
            "fe16f8e4-57a9-56b5-a93c-6c27d6f61619"
        );
        // 2013 §5.4.5.
        assert_eq!(
            type5(&NAMESPACE_URL, "file:///animage.png"),
            "2d04c0ff-b414-5d42-8d99-5a0eff714b1a"
        );
    }

    const RID: &str = "f11df682-3d2f-4b4a-862f-e460b94bd366";

    fn regxml(tags: &str, resources: &[(&str, &str)]) -> String {
        let subs: String = resources
            .iter()
            .map(|(id, mime)| {
                format!(
                    "<ns1:DCTimedTextResourceSubDescriptor><ns2:AncillaryResourceID>urn:uuid:{id}</ns2:AncillaryResourceID>\
                     <ns2:MIMEType>{mime}</ns2:MIMEType></ns1:DCTimedTextResourceSubDescriptor>"
                )
            })
            .collect();
        format!(
            "<ns1:DCTimedTextDescriptor><ns2:ResourceID>urn:uuid:{RID}</ns2:ResourceID>\
             <ns2:RFC5646LanguageTagList>{tags}</ns2:RFC5646LanguageTagList>{subs}</ns1:DCTimedTextDescriptor>"
        )
    }

    fn doc(lang: &str, rid: Option<&str>, body: &str) -> String {
        let meta = rid
            .map(|r| format!("<metadata><TimedTextResourceID xmlns=\"http://www.smpte-ra.org/schemas/2067-2/2013\">urn:uuid:{r}</TimedTextResourceID></metadata>"))
            .unwrap_or_default();
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:tts="http://www.w3.org/ns/ttml#styling" xmlns:smpte="http://www.smpte-ra.org/schemas/2052-1/2010/smpte" xml:lang="{lang}">
<head>{meta}</head><body>{body}</body></tt>"#
        )
    }

    fn codes(doc: &str, regxml: &str, ed: St2067_2Edition) -> Vec<String> {
        check_timed_text_document(doc.as_bytes(), regxml, Path::new("/tt.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    const ALL: [St2067_2Edition; 3] = [
        St2067_2Edition::V2013,
        St2067_2Edition::V2016,
        St2067_2Edition::V2020,
    ];

    #[test]
    fn a_conforming_document_is_accepted() {
        let img = type5(&NAMESPACE_URL, "a.png");
        let font = type5(&NAMESPACE_FONT, "Arial");
        let x = regxml(
            "en",
            &[(&img, "image/png"), (&font, "application/x-font-opentype")],
        );
        let d = doc(
            "en",
            Some(RID),
            r#"<div smpte:backgroundImage="a.png"/><p tts:fontFamily="Arial, proportionalSansSerif">x</p>"#,
        );
        for ed in ALL {
            assert!(codes(&d, &x, ed).is_empty(), "{ed:?}");
        }
    }

    #[test]
    fn resource_id_rules_per_edition() {
        let x = regxml("en", &[]);
        // Absent: a requirement of 2013 only.
        let none = doc("en", None, "");
        assert_eq!(
            codes(&none, &x, St2067_2Edition::V2013),
            ["ST2067-2:2013:5.4.3/TimedTextResourceIdMissing"]
        );
        assert!(codes(&none, &x, St2067_2Edition::V2020).is_empty());
        let other = doc("en", Some("00000000-0000-4000-8000-000000000001"), "");
        for ed in ALL {
            assert_eq!(
                codes(&other, &x, ed),
                [format!(
                    "ST2067-2:{}:5.4.3/TimedTextResourceIdMismatch",
                    ed.label()
                )]
            );
        }
    }

    #[test]
    fn root_language_must_be_the_single_tag() {
        let x = regxml("en", &[]);
        let fr = doc("fr", Some(RID), "");
        for ed in ALL {
            assert_eq!(
                codes(&fr, &x, ed),
                [format!(
                    "ST2067-2:{}:5.4.3/TimedTextRootLanguage",
                    ed.label()
                )]
            );
        }
        // Several languages: not decided here.
        assert!(codes(&fr, &regxml("en fr", &[]), St2067_2Edition::V2020).is_empty());
    }

    #[test]
    fn images_and_fonts_without_resources_are_reported() {
        let d = doc(
            "en",
            Some(RID),
            r#"<div smpte:backgroundImage="a.png"/><p tts:fontFamily="'Gill Sans'">x</p>"#,
        );
        let x = regxml("en", &[]);
        for ed in ALL {
            let l = ed.label();
            assert_eq!(
                codes(&d, &x, ed),
                [
                    format!("ST2067-2:{l}:5.4.5/TimedTextImageResourceMissing"),
                    format!("ST2067-2:{l}:5.4.6/TimedTextFontResourceMissing"),
                ]
            );
        }
    }

    #[test]
    fn a_font_resource_must_have_a_font_type_of_its_edition() {
        let font = type5(&NAMESPACE_FONT, "Arial");
        let d = doc("en", Some(RID), r#"<p tts:fontFamily="Arial">x</p>"#);
        let otf = regxml("en", &[(&font, "font/otf")]);
        assert!(codes(&d, &otf, St2067_2Edition::V2020).is_empty());
        assert_eq!(
            codes(&d, &otf, St2067_2Edition::V2016),
            ["ST2067-2:2016:5.4.6/TimedTextFontResourceMissing"]
        );
        let png = regxml("en", &[(&font, "image/png")]);
        assert_eq!(
            codes(&d, &png, St2067_2Edition::V2020),
            ["ST2067-2:2020:5.4.6/TimedTextFontResourceMissing"]
        );
    }

    #[test]
    fn a_document_not_in_utf8_is_reported() {
        let d = doc("en", Some(RID), "").replace("UTF-8", "ISO-8859-1");
        assert_eq!(
            codes(&d, &regxml("en", &[]), St2067_2Edition::V2016),
            ["ST2067-2:2016:4.3/XmlDocumentNotUtf8"]
        );
    }

    #[test]
    fn duplicate_image_resources_are_reported_in_2013_and_2016() {
        let img = type5(&NAMESPACE_URL, "a.png");
        let x = regxml("en", &[(&img, "image/png"), (&img, "image/png")]);
        for ed in [St2067_2Edition::V2013, St2067_2Edition::V2016] {
            let found = check_ancillary_resource_ids(&x, Path::new("/tt.mxf"), ed);
            assert_eq!(found.len(), 1);
            assert!(found[0].code.ends_with(":5.4.5/TimedTextImageUriDuplicate"));
        }
        assert!(
            check_ancillary_resource_ids(&x, Path::new("/tt.mxf"), St2067_2Edition::V2020)
                .is_empty()
        );
    }
}
