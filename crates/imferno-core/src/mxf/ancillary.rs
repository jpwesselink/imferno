//! ST 2067-2 rules on the header metadata of Ancillary Data Track Files
//! (§5.5) and of the Track Files AncillaryDataSequence (§6.3.4) and
//! CDPSequence (2016, 2020 §6.3.5) Resources reference, evaluated against
//! the RegXML produced by `mxf::metadata::parse_mxf_to_regxml`.
//!
//! An Ancillary Data Track File conforms to ST 436-1: its descriptor is an
//! ANC Data Descriptor or a VBI Data Descriptor, wrapped with the ST 436
//! ANC or VBI data mapping, and each ANC or VI element of the essence has
//! the layout of ST 436-1 Table 7 or Table 4 ([`check_anc_essence`]). A
//! CDP Track File (2016, 2020 §5.6) carries only ST 334-1 caption
//! distribution packets.
//!
//! Native-only, like the other `mxf::*` header-metadata modules.

use std::io::{Read, Seek};
use std::path::Path;

use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::catalogue::st436_1;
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

/// Largest ANC or VI element read; a larger one is not evaluated.
const MAX_ELEMENT: u64 = 4 << 20;

/// One ANC packet or VI line of an element, as ST 436-1 Table 7 (Table 4)
/// stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Structure {
    /// Offset of its Line Number in the element value.
    at: usize,
    line: u16,
    wrapping: u8,
    coding: u8,
    /// Payload Sample Count.
    count: u16,
    /// Its first samples (at most five), for an 8-bit or 10-bit coding.
    samples: Vec<u16>,
}

/// The sample codings a 10-bit sample takes (ST 436-1 §5.4.4).
fn ten_bit(coding: u8) -> bool {
    matches!(coding, 7..=9)
}

/// The bytes `count` samples of `coding` take in the payload array, before
/// padding.
fn payload_bytes(coding: u8, count: u64) -> u64 {
    match coding {
        1..=3 => count.div_ceil(8),
        7..=9 => count.div_ceil(3) * 4,
        _ => count,
    }
}

/// The first `n` samples of a payload array (8-bit codings: one byte
/// each; 10-bit codings: three in the high 30 bits of each big-endian
/// 32-bit word, ST 436-1 §5.4.4). Empty for 1-bit codings.
fn first_samples(coding: u8, array: &[u8], count: usize, n: usize) -> Vec<u16> {
    let n = n.min(count);
    if ten_bit(coding) {
        (0..n)
            .filter_map(|i| {
                let w = array.get(i / 3 * 4..i / 3 * 4 + 4)?;
                let w = u32::from_be_bytes([w[0], w[1], w[2], w[3]]);
                Some(((w >> (22 - 10 * (i % 3) as u32)) & 0x3ff) as u16)
            })
            .collect()
    } else if matches!(coding, 1..=3) {
        Vec::new()
    } else {
        array.iter().take(n).map(|b| u16::from(*b)).collect()
    }
}

/// The structures of an ANC element (ST 436-1 Table 7) or, with `vi`, a VI
/// element (Table 4); `Err` with what breaks the layout.
fn parse_element(value: &[u8], vi: bool) -> Result<Vec<Structure>, String> {
    let what = if vi { "VI line" } else { "ANC packet" };
    let Some(count) = value.get(..2) else {
        return Err("holds no Number of structures".into());
    };
    let count = u16::from_be_bytes([count[0], count[1]]);
    let mut at = 2usize;
    let mut out = Vec::new();
    for k in 1..=count {
        let Some(h) = value.get(at..at + 14) else {
            return Err(format!(
                "declares {count} {what}s, but {what} {k} runs past the end of the element"
            ));
        };
        let line = u16::from_be_bytes([h[0], h[1]]);
        let (wrapping, coding) = (h[2], h[3]);
        let samples = u16::from_be_bytes([h[4], h[5]]);
        let n = u32::from_be_bytes([h[6], h[7], h[8], h[9]]);
        let size = u32::from_be_bytes([h[10], h[11], h[12], h[13]]);
        let wrappings: &[u8] = if vi {
            &[1, 2, 3, 4]
        } else {
            &[1, 2, 3, 4, 0x11, 0x12, 0x13, 0x14]
        };
        if !wrappings.contains(&wrapping) {
            return Err(format!(
                "{what} {k} has Wrapping Type {wrapping:02X}h, which the table does not define"
            ));
        }
        let codings = if vi { 1..=9 } else { 4..=12 };
        if !codings.contains(&coding) {
            return Err(format!(
                "{what} {k} has Payload Sample Coding {coding}, which is reserved or undefined"
            ));
        }
        if size != 1 {
            return Err(format!(
                "{what} {k} has a Payload Array Element Length of {size}, not 1"
            ));
        }
        let start = at + 14;
        let Some(array) = usize::try_from(n)
            .ok()
            .and_then(|n| value.get(start..start.checked_add(n)?))
        else {
            return Err(format!(
                "the payload array of {what} {k} ({n} bytes) runs past the end of the element"
            ));
        };
        if payload_bytes(coding, u64::from(samples)) > u64::from(n) {
            return Err(format!(
                "{what} {k} counts {samples} samples, more than its {n}-byte payload array holds"
            ));
        }
        out.push(Structure {
            at,
            line,
            wrapping,
            coding,
            count: samples,
            samples: first_samples(coding, array, usize::from(samples), 5),
        });
        at = start + array.len();
    }
    if at != value.len() {
        return Err(format!(
            "has {} bytes after its {count} {what}s",
            value.len() - at
        ));
    }
    Ok(out)
}

/// Why an ANC packet's Payload Sample Count is not the words from its DID
/// to its last user data word (8-bit codings) or checksum (10-bit), or
/// `None` when it is, for a coding with luma and color difference
/// samples together, or for one of a packet known or found to be in error
/// (codings 10 to 12), whose Data Count cannot be trusted (ST 436-1 §7.2).
fn sample_count_problem(p: &Structure) -> Option<String> {
    let extra = match p.coding {
        4 | 5 => 3,
        7 | 8 => 4,
        _ => return None,
    };
    let Some(dc) = p.samples.get(2).map(|v| v & 0xff) else {
        return Some(format!(
            "{} samples, too few for a DID, an SDID or DBN and a Data Count",
            p.count
        ));
    };
    let want = dc + extra;
    (p.count != want).then(|| {
        format!(
            "{} samples with Data Count {dc}; {want} expected ({})",
            p.count,
            if extra == 3 {
                "DID to the last user data word"
            } else {
                "DID to the checksum"
            }
        )
    })
}

/// Why a CDP Track File's packet is not the ST 334-1 caption distribution
/// packet, or `None` when it is one: §5.6 sums the payload up as "only
/// DID=61h (161h) with SDID=1 (101h)" (ST 334-1:2007 Table 1 for 2016,
/// ST 334-1:2015 Table 1 for 2020; for a 10-bit coding the parity bits
/// are not compared), and ST 334-1 §5.3.1 places it in the vertical
/// ancillary area (§4), so a HANC wrapping type is reported too. The CDP
/// the packet carries (ST 334-2, which ST 334-1 §5.3.1 refers to) is not
/// parsed.
fn not_cdp(p: &Structure) -> Option<String> {
    if p.wrapping >= 0x11 {
        return Some(format!(
            "a HANC packet (Wrapping Type {:02X}h); CDPs are carried in the vertical ancillary space",
            p.wrapping
        ));
    }
    let byte = |i: usize| p.samples.get(i).map(|v| (v & 0xff) as u8);
    match (byte(0), byte(1)) {
        (Some(0x61), Some(0x01)) => None,
        (Some(did), Some(sdid)) => Some(format!(
            "DID {did:02X}h with SDID {sdid:02X}h; only DID 61h with SDID 01h (ST 334-1 CDP) is allowed"
        )),
        _ => Some("no DID and SDID".into()),
    }
}

/// §5.5 (all editions), and ST 436-1:2013 itself (one ANC element key,
/// progressive structures in line order, packet sample counts): each ANC
/// element (ANC Data Descriptor) or VI
/// element (VBI Data Descriptor) of the essence has the layout of ST 436-1
/// Table 7 or Table 4, with a 4-byte BER length (§7.1, §6.1); and, with
/// `cdp` (the Track File plays in a CDPSequence; 2016, 2020 §5.6), each
/// ANC packet is an ST 334-1 caption distribution packet. At most one
/// finding of each rule, naming the first element or packet and how many
/// there are. Empty for other Track Files, encrypted essence and an
/// essence that cannot be listed.
pub fn check_anc_essence<R: Read + Seek>(
    r: &mut R,
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
    cdp: bool,
) -> Vec<ValidationIssue> {
    let Some(kind) = kind(regxml) else {
        return Vec::new();
    };
    let Some(klvs) = crate::mxf::partitions::essence_klvs(r) else {
        return Vec::new();
    };
    let vi = kind == Kind::Vbi;
    let element_type = if vi { 0x01 } else { 0x02 };
    // A VBI Track File a CDPSequence plays carries VI lines, none of
    // which is an ST 334-1 CDP (an ANC packet).
    let cdp = cdp && st2067_2::CDPTrackFileNonCdpPacket.in_edition(spec_ed);
    let file = path.display();
    let mut bad: Option<(u64, String)> = None;
    let mut bad_count = 0usize;
    let mut stray: Option<(u64, String)> = None;
    let mut stray_count = 0usize;
    // ST 436-1 §7.1, §5.1, §7.2: the first element (or packet) of each
    // finding and how many there are.
    let mut first_key: Option<[u8; 16]> = None;
    let mut keyed: Option<(u64, String)> = None;
    let mut keyed_count = 0usize;
    let mut order: Option<(u64, String)> = None;
    let mut order_count = 0usize;
    let mut counted: Option<(u64, String)> = None;
    let mut counted_count = 0usize;
    for (frame, klv) in klvs
        .iter()
        .filter(|k| {
            k.key[..5] == [0x06, 0x0e, 0x2b, 0x34, 0x01]
                && k.key[8..12] == [0x0d, 0x01, 0x03, 0x01]
                && k.key[12] == 0x17
                && k.key[14] == element_type
        })
        .enumerate()
    {
        let key_at = klv.value_at.saturating_sub(klv.kl);
        if !vi {
            let first = *first_key.get_or_insert(klv.key);
            if klv.key != first {
                keyed_count += 1;
                keyed.get_or_insert_with(|| {
                    (
                        key_at,
                        format!(
                            "edit unit {} is keyed {}, the first ANC element {}",
                            frame + 1,
                            crate::mxf::format_ul(&klv.key),
                            crate::mxf::format_ul(&first)
                        ),
                    )
                });
            }
        }
        let problem = if klv.kl != 16 + 4 {
            Some(format!(
                "has a {}-byte length field; ST 436-1 asks for 4 bytes, BER long form",
                klv.kl - 16
            ))
        } else if klv.len > MAX_ELEMENT {
            continue;
        } else {
            match crate::mxf::partitions::klv_value(r, klv, MAX_ELEMENT)
                .map(|v| parse_element(&v, vi))
            {
                None => continue,
                Some(Err(why)) => Some(why),
                Some(Ok(structures)) => {
                    if let Some(w) = structures.windows(2).find(|w| {
                        [w[0].wrapping, w[1].wrapping]
                            .iter()
                            .all(|t| matches!(t, 0x04 | 0x14))
                            && w[1].line < w[0].line
                    }) {
                        order_count += 1;
                        order.get_or_insert_with(|| {
                            (
                                klv.value_at + w[1].at as u64,
                                format!(
                                    "edit unit {}: line {} follows line {}",
                                    frame + 1,
                                    w[1].line,
                                    w[0].line
                                ),
                            )
                        });
                    }
                    if !vi {
                        for (k, p) in structures.iter().enumerate() {
                            if let Some(why) = sample_count_problem(p) {
                                counted_count += 1;
                                counted.get_or_insert_with(|| {
                                    (
                                        klv.value_at + p.at as u64,
                                        format!(
                                            "edit unit {}, packet {} (line {}): {why}",
                                            frame + 1,
                                            k + 1,
                                            p.line
                                        ),
                                    )
                                });
                            }
                        }
                    }
                    if cdp {
                        for (k, p) in structures.iter().enumerate() {
                            let why = if vi {
                                Some(
                                    "a VI line (the Track File has a VBI Data Descriptor); \
                                     CDPs are ANC packets"
                                        .to_string(),
                                )
                            } else {
                                not_cdp(p)
                            };
                            if let Some(why) = why {
                                stray_count += 1;
                                stray.get_or_insert_with(|| {
                                    (
                                        klv.value_at + p.at as u64,
                                        format!(
                                            "edit unit {}, packet {} (line {}): {why}",
                                            frame + 1,
                                            k + 1,
                                            p.line
                                        ),
                                    )
                                });
                            }
                        }
                    }
                    None
                }
            }
        };
        if let Some(why) = problem {
            bad_count += 1;
            bad.get_or_insert((key_at, format!("the element at byte {key_at} {why}")));
        }
    }
    let mut out = Vec::new();
    if let Some((at, why)) = bad {
        let (element, table) = if vi {
            ("VI", "§6.1 Table 4")
        } else {
            ("ANC", "§7.1 Table 7")
        };
        out.push(
            ValidationIssue::from_rule(
                &st2067_2::AncillaryElementMalformed,
                spec_ed,
                format!(
                    "An {element} element of this ancillary data track file does not have the layout ST 436-1 gives it."
                ),
            )
            .with_detail(format!(
                "MXF {file}: {bad_count} {element} element(s) break ST 436-1 {table}; {why}"
            ))
            .with_location(Location::at_offset(path, at)),
        );
    }
    let st436 = crate::catalogue::st436_1::St436_1Edition::V2013;
    for (rule, found, n, message) in [
        (
            &st436_1::AncElementKeyNotConstant,
            keyed,
            keyed_count,
            "The ANC elements of this ancillary data track file do not all carry the same key.",
        ),
        (
            &st436_1::StructuresNotInLineOrder,
            order,
            order_count,
            "The packets or lines of a progressive frame are not in line number order.",
        ),
        (
            &st436_1::AncPacketSampleCount,
            counted,
            counted_count,
            "An ANC packet's sample count does not match its Data Count.",
        ),
    ] {
        if let Some((at, why)) = found {
            out.push(
                ValidationIssue::from_rule(rule, st436, message)
                    .with_detail(format!("MXF {file}: {n} found; the first, {why}"))
                    .with_location(Location::at_offset(path, at)),
            );
        }
    }
    if let Some((at, why)) = stray {
        out.push(
            ValidationIssue::from_rule(
                &st2067_2::CDPTrackFileNonCdpPacket,
                spec_ed,
                "This caption data (CDP) track file carries an ancillary packet that is not a caption distribution packet.",
            )
            .with_detail(format!(
                "MXF {file}: {stray_count} packet(s) that are not CEA-708 CDPs; the first, {why}"
            ))
            .with_location(Location::at_offset(path, at)),
        );
    }
    out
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

    /// An ANC element of one packet: line 9, `wrapping`, `coding`, the
    /// samples, the array padded to four bytes.
    fn element(wrapping: u8, coding: u8, samples: &[u8]) -> Vec<u8> {
        let mut array = samples.to_vec();
        array.resize(samples.len().next_multiple_of(4), 0);
        let mut e = vec![0, 1, 0, 9, wrapping, coding];
        e.extend_from_slice(&(samples.len() as u16).to_be_bytes());
        e.extend_from_slice(&(array.len() as u32).to_be_bytes());
        e.extend_from_slice(&1u32.to_be_bytes());
        e.extend_from_slice(&array);
        e
    }

    const CDP: [u8; 8] = [0x61, 0x01, 5, 0x96, 0x69, 5, 0x2f, 0x01];

    #[test]
    fn st436_elements_are_parsed() {
        // No packets.
        assert_eq!(parse_element(&[0, 0], false), Ok(Vec::new()));
        let one = parse_element(&element(4, 4, &CDP), false).unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!((one[0].at, one[0].line), (2, 9));
        assert_eq!(one[0].samples, [0x61, 0x01, 5, 0x96, 0x69]);
        assert!(not_cdp(&one[0]).is_none());
        // Five samples, padded to eight bytes or not padded (ST 436-1
        // Annex B.5).
        let padded = element(4, 4, &CDP[..5]);
        assert_eq!(padded.len(), 16 + 8);
        let mut bare = padded.clone();
        bare.truncate(16 + 5);
        bare[11] = 5;
        assert!(parse_element(&padded, false).is_ok());
        assert!(parse_element(&bare, false).is_ok());
    }

    #[test]
    fn st436_layout_breaks_are_reported() {
        let good = element(4, 4, &CDP);
        // A packet announced but not there.
        assert!(parse_element(&[0, 1], false).is_err());
        assert!(parse_element(&[0], false).is_err());
        // Bytes after the last packet.
        let mut extra = good.clone();
        extra.push(0);
        assert!(parse_element(&extra, false).is_err());
        // Array element length 2.
        let mut size = good.clone();
        size[15] = 2;
        assert!(parse_element(&size, false).is_err());
        // More samples than the array holds.
        let mut count = good.clone();
        count[7] = 13;
        assert!(parse_element(&count, false).is_err());
        // An array past the end.
        let mut long = good.clone();
        long[11] = 200;
        assert!(parse_element(&long, false).is_err());
        // A 1-bit coding is reserved for ANC, defined for VI.
        assert!(parse_element(&element(4, 1, &[0xff]), false).is_err());
        assert!(parse_element(&element(4, 1, &[0xff]), true).is_ok());
        // HANC wrapping is ANC only.
        assert!(parse_element(&element(0x11, 4, &CDP), false).is_ok());
        assert!(parse_element(&element(0x11, 4, &CDP), true).is_err());
        assert!(parse_element(&element(5, 4, &CDP), false).is_err());
    }

    /// The ANC element key (ST 436-1 Table 6), Essence Element Number 1.
    const ANC_KEY: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x17, 0x01, 0x02,
        0x01,
    ];

    fn klv(out: &mut Vec<u8>, key: &[u8; 16], value: &[u8]) {
        out.extend_from_slice(key);
        out.push(0x83);
        out.extend_from_slice(&(value.len() as u32).to_be_bytes()[1..]);
        out.extend_from_slice(value);
    }

    /// An MXF file whose header partition holds the essence `elements`
    /// (key, value), then a footer partition and a Random Index Pack.
    fn anc_file(elements: &[([u8; 16], Vec<u8>)]) -> Vec<u8> {
        let pack = |out: &mut Vec<u8>, kind: u8, body_sid: u32, prev: u64| {
            let at = out.len() as u64;
            let mut v = Vec::new();
            v.extend_from_slice(&1u16.to_be_bytes());
            v.extend_from_slice(&3u16.to_be_bytes());
            v.extend_from_slice(&1u32.to_be_bytes());
            v.extend_from_slice(&at.to_be_bytes());
            v.extend_from_slice(&prev.to_be_bytes());
            v.extend_from_slice(&0u64.to_be_bytes());
            v.extend_from_slice(&0u64.to_be_bytes());
            v.extend_from_slice(&0u64.to_be_bytes());
            v.extend_from_slice(&0u32.to_be_bytes());
            v.extend_from_slice(&0u64.to_be_bytes());
            v.extend_from_slice(&body_sid.to_be_bytes());
            v.extend_from_slice(&[
                0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x01,
                0x09, 0x00,
            ]);
            v.extend_from_slice(&1u32.to_be_bytes());
            v.extend_from_slice(&16u32.to_be_bytes());
            v.extend_from_slice(&ANC_LABEL);
            let key = [
                0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, kind,
                0x04, 0x00,
            ];
            klv(out, &key, &v);
            (body_sid, at)
        };
        let mut out = Vec::new();
        let header = pack(&mut out, 0x02, 1, 0);
        for (key, value) in elements {
            klv(&mut out, key, value);
        }
        let footer = pack(&mut out, 0x04, 0, 0);
        for (_, at) in [header, footer] {
            let v = at as usize + 20;
            out[v + 24..v + 32].copy_from_slice(&footer.1.to_be_bytes());
        }
        let mut rip = Vec::new();
        for (sid, at) in [header, footer] {
            rip.extend_from_slice(&sid.to_be_bytes());
            rip.extend_from_slice(&at.to_be_bytes());
        }
        let total = 16 + 4 + rip.len() + 4;
        rip.extend_from_slice(&(total as u32).to_be_bytes());
        let key = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x11,
            0x01, 0x00,
        ];
        klv(&mut out, &key, &rip);
        out
    }

    fn essence_codes(elements: &[([u8; 16], Vec<u8>)]) -> Vec<String> {
        check_anc_essence(
            &mut std::io::Cursor::new(anc_file(elements)),
            &descriptor("ANCDataDescriptor", ANC),
            Path::new("/anc.mxf"),
            St2067_2Edition::V2020,
            false,
        )
        .into_iter()
        .map(|i| i.code)
        .collect()
    }

    /// Two packets on lines `a` and `b`, both of `wrapping`.
    fn two_packets(a: u16, b: u16, wrapping: u8) -> Vec<u8> {
        let mut e = vec![0, 2];
        for line in [a, b] {
            let mut p = element(wrapping, 4, &CDP);
            p[2..4].copy_from_slice(&line.to_be_bytes());
            e.extend_from_slice(&p[2..]);
        }
        e
    }

    #[test]
    fn st436_well_formed_elements_pass() {
        let one = element(4, 4, &CDP);
        assert!(essence_codes(&[(ANC_KEY, one.clone()), (ANC_KEY, one)]).is_empty());
        assert!(essence_codes(&[(ANC_KEY, two_packets(8, 9, 4))]).is_empty());
        // Several packets on one line.
        assert!(essence_codes(&[(ANC_KEY, two_packets(9, 9, 4))]).is_empty());
    }

    /// ST 436-1 §7.1: one ANC element key throughout.
    #[test]
    fn st436_anc_key_is_constant() {
        let one = element(4, 4, &CDP);
        let mut other = ANC_KEY;
        other[15] = 0x02;
        assert_eq!(
            essence_codes(&[(ANC_KEY, one.clone()), (other, one)]),
            ["ST436-1:2013:7.1/AncElementKeyNotConstant"]
        );
    }

    /// ST 436-1 §5.1: the structures of a progressive frame in line order;
    /// interlaced frames are not checked.
    #[test]
    fn st436_progressive_structures_are_in_line_order() {
        assert_eq!(
            essence_codes(&[(ANC_KEY, two_packets(9, 8, 4))]),
            ["ST436-1:2013:5.1/StructuresNotInLineOrder"]
        );
        assert_eq!(
            essence_codes(&[(ANC_KEY, two_packets(9, 8, 0x14))]),
            ["ST436-1:2013:5.1/StructuresNotInLineOrder"]
        );
        assert!(essence_codes(&[(ANC_KEY, two_packets(570, 8, 1))]).is_empty());
    }

    /// ST 436-1 §7.2: an 8-bit packet runs from its DID to its last user
    /// data word, a 10-bit one to its checksum.
    ///
    /// covers: ST436-1:2013:7.2/AncPacketSampleCount
    #[test]
    fn st436_sample_count_is_reported() {
        let mut more = CDP.to_vec();
        more.push(0x33);
        assert_eq!(
            essence_codes(&[(ANC_KEY, element(4, 4, &more))]),
            ["ST436-1:2013:7.2/AncPacketSampleCount"]
        );
    }

    /// ST 436-1 §7.2: an 8-bit packet runs from its DID to its last user
    /// data word, a 10-bit one to its checksum.
    #[test]
    fn st436_sample_count_follows_the_data_count() {
        let first = |e: Vec<u8>| parse_element(&e, false).unwrap().remove(0);
        // DID, SDID, DC 5 and five user data words.
        assert!(sample_count_problem(&first(element(4, 4, &CDP))).is_none());
        // A packet in error (codings 10 to 12): not checked.
        for coding in [10, 11, 12] {
            assert!(sample_count_problem(&first(element(4, coding, &CDP))).is_none());
            assert!(sample_count_problem(&first(element(4, coding, &CDP[..2]))).is_none());
        }
        // One word more than the Data Count gives (a checksum kept).
        let mut more = CDP.to_vec();
        more.push(0x33);
        assert!(sample_count_problem(&first(element(4, 4, &more))).is_some());
        // One word fewer.
        assert!(sample_count_problem(&first(element(4, 5, &CDP[..7]))).is_some());
        // Too few for a Data Count.
        assert!(sample_count_problem(&first(element(4, 4, &CDP[..2]))).is_some());
        // Luma and color difference together: not checked.
        assert!(sample_count_problem(&first(element(4, 6, &more))).is_none());
        // 10-bit: DID 161h, SDID 101h, DC 1, one word, the checksum.
        let ten = |words: &[u32]| {
            let mut array = Vec::new();
            for w in words.chunks(3) {
                let w: Vec<u32> = (0..3).map(|i| w.get(i).copied().unwrap_or(0)).collect();
                let v = w[0] << 22 | w[1] << 12 | w[2] << 2;
                array.extend_from_slice(&v.to_be_bytes());
            }
            let mut e = vec![0, 1, 0, 9, 4, 7];
            e.extend_from_slice(&(words.len() as u16).to_be_bytes());
            e.extend_from_slice(&(array.len() as u32).to_be_bytes());
            e.extend_from_slice(&1u32.to_be_bytes());
            e.extend_from_slice(&array);
            first(e)
        };
        assert!(sample_count_problem(&ten(&[0x161, 0x101, 0x101, 0x2aa, 0x10c])).is_none());
        assert!(sample_count_problem(&ten(&[0x161, 0x101, 0x101, 0x2aa])).is_some());
    }

    #[test]
    fn only_cdps_pass_as_cdps() {
        let first = |e: Vec<u8>| parse_element(&e, false).unwrap().remove(0);
        assert!(not_cdp(&first(element(4, 4, &CDP))).is_none());
        // DID 41h SDID 05h.
        let mut other = CDP;
        other[0] = 0x41;
        other[1] = 0x05;
        assert!(not_cdp(&first(element(4, 4, &other))).is_some());
        // HANC.
        assert!(not_cdp(&first(element(0x11, 4, &CDP))).is_some());
        // DID 61h, SDID 01h: what the CDP inside holds (ST 334-2) is not
        // read, so user data without the CDP identifier pass.
        let mut no_id = CDP;
        no_id[3] = 0;
        assert!(not_cdp(&first(element(4, 4, &no_id))).is_none());
        // 10-bit: DID 161h, SDID 101h, DC, 96h, 69h with parity bits.
        let words = [0x161u32, 0x101, 0x105, 0x296, 0x269, 0x105];
        let mut array = Vec::new();
        for w in words.chunks(3) {
            let v = w[0] << 22 | w[1] << 12 | w[2] << 2;
            array.extend_from_slice(&v.to_be_bytes());
        }
        let mut e = vec![0, 1, 0, 9, 4, 7, 0, 6];
        e.extend_from_slice(&(array.len() as u32).to_be_bytes());
        e.extend_from_slice(&1u32.to_be_bytes());
        e.extend_from_slice(&array);
        let p = first(e);
        assert_eq!(p.samples, [0x161, 0x101, 0x105, 0x296, 0x269]);
        assert!(not_cdp(&p).is_none());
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
