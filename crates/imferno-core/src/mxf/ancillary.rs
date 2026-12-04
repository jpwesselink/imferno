//! ST 2067-2 rules on the header metadata of Ancillary Data Track Files
//! (§5.5) and of the Track Files AncillaryDataSequence (§6.3.4) and
//! CDPSequence (2016, 2020 §6.3.5) Resources reference, evaluated against
//! the RegXML produced by `mxf::metadata::parse_mxf_to_regxml`.
//!
//! An Ancillary Data Track File conforms to ST 436-1: its descriptor is an
//! ANC Data Descriptor or a VBI Data Descriptor, wrapped with the ST 436
//! ANC or VBI data mapping. The ANC packets in the essence are not read.
//!
//! Native-only, like the other `mxf::*` header-metadata modules.

use std::path::Path;

use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::{extract_field, parse_ul_bytes};

/// ST 436 VBI data mapping (MXF-GC Generic VBI Data Mapping), byte 7
/// (registry version) not compared.
const VBI_LABEL: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x09, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x0d, 0x00, 0x00,
];
/// ST 436 ANC data mapping (MXF-GC Generic ANC Data Mapping).
const ANC_LABEL: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x09, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x0e, 0x00, 0x00,
];

/// The ST 436-1 descriptor a Track File carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Anc,
    Vbi,
}

fn kind(regxml: &str) -> Option<Kind> {
    if regxml.contains(":ANCDataDescriptor") {
        Some(Kind::Anc)
    } else if regxml.contains(":VBIDataDescriptor") {
        Some(Kind::Vbi)
    } else {
        None
    }
}

/// Whether the RegXML is that of an Ancillary Data Track File: it carries
/// an ST 436-1 ANC Data Descriptor or VBI Data Descriptor.
pub fn is_ancillary(regxml: &str) -> bool {
    kind(regxml).is_some()
}

fn same_label(a: &[u8; 16], b: &[u8; 16]) -> bool {
    a.iter()
        .zip(b)
        .enumerate()
        .all(|(i, (x, y))| i == 7 || x == y)
}

/// §5.5: the essence container label of an Ancillary Data Track File is
/// the ST 436 mapping of its descriptor. Empty for other Track Files.
pub fn check_ancillary(
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let Some(kind) = kind(regxml) else {
        return Vec::new();
    };
    let (want, descriptor, mapping) = match kind {
        Kind::Anc => (&ANC_LABEL, "ANC Data Descriptor", "ANC data"),
        Kind::Vbi => (&VBI_LABEL, "VBI Data Descriptor", "VBI data"),
    };
    let Some(container) = extract_field(regxml, "ContainerFormat") else {
        return Vec::new();
    };
    let container = container.trim().to_string();
    if parse_ul_bytes(&container).is_some_and(|ul| same_label(&ul, want)) {
        return Vec::new();
    }
    vec![ValidationIssue::from_rule(
        &st2067_2::AncillaryDataContainerLabel,
        spec_ed,
        format!("This ancillary data track file is not wrapped as ST 436 {mapping}."),
    )
    .with_suggestion(format!(
        "Wrap the data with the ST 436 {mapping} mapping, or use the descriptor that matches the data."
    ))
    .with_detail(format!(
        "MXF {}: {descriptor} with ContainerFormat {container}; ST 2067-2 §5.5 requires \
         ST 436-1, which wraps it with the {mapping} mapping label {}",
        path.display(),
        crate::mxf::format_ul(want),
    ))
    .with_location(Location::mxf_set(
        path,
        crate::mxf::places::file_descriptor(regxml),
    ))]
}

/// §6.3.4 (`cdp` false) and 2016, 2020 §6.3.5 (`cdp` true): the Track File
/// an AncillaryDataSequence or CDPSequence Resource references, read as
/// `regxml`, is not an Ancillary Data Track File. `None` when it is, or
/// when the edition has no such rule.
pub fn referenced_track_file_issue(
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
    cdp: bool,
) -> Option<ValidationIssue> {
    let (rule, sequence) = if cdp {
        (&st2067_2::CDPResourceNotAncillaryTrackFile, "CDPSequence")
    } else {
        (
            &st2067_2::AncillaryResourceNotAncillaryTrackFile,
            "AncillaryDataSequence",
        )
    };
    // A CDP Track File carries ST 334-1 packets, which are ANC packets: it
    // has the ANC Data Descriptor, not the VBI one.
    let found = kind(regxml);
    let fits = if cdp {
        found == Some(Kind::Anc)
    } else {
        found.is_some()
    };
    if fits || !rule.in_edition(spec_ed) {
        return None;
    }
    Some(
        ValidationIssue::from_rule(
            rule,
            spec_ed,
            if cdp {
                "A caption data (CDP) track of the CPL uses a track file that is not an ancillary data track file."
            } else {
                "An ancillary data track of the CPL uses a track file that is not an ancillary data track file."
            },
        )
        .with_detail(if found == Some(Kind::Vbi) {
            format!(
                "MXF {}: referenced by a {sequence} Resource, but it carries a VBI Data \
                 Descriptor; CDP packets (ST 334-1) are ANC packets, carried with an ANC Data \
                 Descriptor (ST 436-1)",
                path.display()
            )
        } else {
            format!(
                "MXF {}: referenced by a {sequence} Resource, but its header metadata carries \
                 neither an ANC Data Descriptor nor a VBI Data Descriptor (ST 436-1)",
                path.display()
            )
        })
        .with_location(Location::new().with_file(path.to_path_buf())),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::rule::Edition;

    const ALL: [St2067_2Edition; 3] = [
        St2067_2Edition::V2013,
        St2067_2Edition::V2016,
        St2067_2Edition::V2020,
    ];

    fn descriptor(class: &str, label: &str) -> String {
        format!(
            r#"<r1:Preface xmlns:r1="x"><r1:{class}><r1:ContainerFormat>urn:smpte:ul:{label}</r1:ContainerFormat><r1:SampleRate>24/1</r1:SampleRate></r1:{class}></r1:Preface>"#
        )
    }

    const ANC: &str = "060e2b34.04010109.0d010301.020e0000";
    const ANC_V1: &str = "060e2b34.04010101.0d010301.020e0000";
    const VBI: &str = "060e2b34.04010109.0d010301.020d0000";
    const TIMED_TEXT: &str = "060e2b34.0401010a.0d010301.02130101";

    fn codes(xml: &str, ed: St2067_2Edition) -> Vec<String> {
        check_ancillary(xml, Path::new("/anc.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    #[test]
    fn st436_wrapping_is_accepted() {
        for ed in ALL {
            assert!(codes(&descriptor("ANCDataDescriptor", ANC), ed).is_empty());
            assert!(codes(&descriptor("ANCDataDescriptor", ANC_V1), ed).is_empty());
            assert!(codes(&descriptor("VBIDataDescriptor", VBI), ed).is_empty());
        }
    }

    #[test]
    fn other_wrapping_is_reported() {
        for ed in ALL {
            let want = [format!(
                "ST2067-2:{}:5.5/AncillaryDataContainerLabel",
                ed.label()
            )];
            assert_eq!(
                codes(&descriptor("ANCDataDescriptor", TIMED_TEXT), ed),
                want
            );
            assert_eq!(codes(&descriptor("ANCDataDescriptor", VBI), ed), want);
            assert_eq!(codes(&descriptor("VBIDataDescriptor", ANC), ed), want);
        }
    }

    #[test]
    fn other_track_files_are_left_alone() {
        let image = descriptor("RGBADescriptor", TIMED_TEXT);
        for ed in ALL {
            assert!(codes(&image, ed).is_empty());
        }
    }

    #[test]
    fn referenced_track_file_must_be_ancillary() {
        let anc = descriptor("ANCDataDescriptor", ANC);
        let vbi = descriptor("VBIDataDescriptor", VBI);
        let image = descriptor("RGBADescriptor", TIMED_TEXT);
        let path = Path::new("/x.mxf");
        for ed in ALL {
            assert!(referenced_track_file_issue(&anc, path, ed, false).is_none());
            assert!(referenced_track_file_issue(&vbi, path, ed, false).is_none());
            assert!(referenced_track_file_issue(&anc, path, ed, true).is_none());
            // CDP packets are ANC packets: a VBI Track File is no CDP Track File.
            assert_eq!(
                referenced_track_file_issue(&vbi, path, ed, true).is_some(),
                ed != St2067_2Edition::V2013
            );
            assert_eq!(
                referenced_track_file_issue(&image, path, ed, false)
                    .map(|i| i.code)
                    .as_deref(),
                Some(
                    format!(
                        "ST2067-2:{}:6.3.4/AncillaryResourceNotAncillaryTrackFile",
                        ed.label()
                    )
                    .as_str()
                )
            );
            let cdp = referenced_track_file_issue(&image, path, ed, true).map(|i| i.code);
            if ed == St2067_2Edition::V2013 {
                assert!(cdp.is_none());
            } else {
                assert_eq!(
                    cdp.as_deref(),
                    Some(
                        format!(
                            "ST2067-2:{}:6.3.5/CDPResourceNotAncillaryTrackFile",
                            ed.label()
                        )
                        .as_str()
                    )
                );
            }
        }
    }
}
