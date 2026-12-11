//! ACES Image Track Files: the rules checked on the file itself.
//!
//! - **ST 2065-5:2016 §7.1** — the picture element key of the essence
//!   elements (the first element of each essence partition).
//! - **ST 2067-50:2018** Target Frames — each in its own Generic Stream
//!   partition (§8.2.1), as many as Target Frame SubDescriptors (§8.2.5.1),
//!   TIFF or PNG of the Media Type (§7.2), and the PNG (Annex B) and TIFF
//!   (Annex C) constraints, read from the resource bytes; the pixels are
//!   not decoded.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use quick_xml::events::Event;

use crate::catalogue::st2065_5::{self, St2065_5Edition};
use crate::catalogue::st2067_50::{self, St2067_50Edition};
use crate::diagnostics::rule::{Edition, Rule};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::partitions::GenericStream;
use crate::mxf::png;

/// Whether `regxml` (the header metadata of a Track File) describes ACES
/// essence: an essence container label of ST 2065-5 (0d010301.0219).
pub fn is_aces(regxml: &str) -> bool {
    regxml.contains(".0d010301.0219")
}

/// `at`: the set, essence item or Generic Stream resource the finding is
/// about.
fn issue<E: Edition>(
    rule: &'static Rule<E>,
    ed: E,
    path: &Path,
    at: Location,
    message: String,
    detail: String,
) -> ValidationIssue {
    ValidationIssue::from_rule(rule, ed, message)
        .with_detail(format!("MXF file at {}: {detail}", path.display()))
        .with_location(at)
}

fn hex(k: &[u8]) -> String {
    k.chunks(4)
        .map(|c| c.iter().map(|b| format!("{b:02x}")).collect::<String>())
        .collect::<Vec<_>>()
        .join(".")
}

/// ST 2065-5 §7.1 on the essence container labels and the first key of
/// each essence partition.
fn picture_element_keys(
    labels: &[[u8; 16]],
    keys: &[(u64, [u8; 16])],
    path: &Path,
) -> Vec<ValidationIssue> {
    let wrapping = labels.iter().find_map(|u| {
        (u[..4] == [0x06, 0x0e, 0x2b, 0x34] && u[8..14] == [0x0d, 0x01, 0x03, 0x01, 0x02, 0x19])
            .then_some(u[14])
    });
    let expected = match wrapping {
        Some(0x01) => 0x12,
        Some(0x02) => 0x13,
        _ => return Vec::new(),
    };
    let wrong_keys: Vec<&(u64, [u8; 16])> = keys
        .iter()
        .filter(|(_, k)| {
            !(k[..4] == [0x06, 0x0e, 0x2b, 0x34]
                && k[4..7] == [0x01, 0x02, 0x01]
                && k[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x15]
                && k[14] == expected)
        })
        .collect();
    let Some((first, _)) = wrong_keys.first() else {
        return Vec::new();
    };
    let wrong: Vec<String> = wrong_keys
        .iter()
        .map(|(at, k)| format!("the essence at byte {at} starts with {}", hex(k)))
        .collect();
    let n = wrong.len();
    vec![issue(
        &st2065_5::PictureElementKey,
        St2065_5Edition::V2016,
        path,
        Location::at_offset(path, *first),
        "The essence of this ACES track file does not have the ACES picture element key.".into(),
        format!(
            "{}{}; ST 2065-5 §7.1 requires 060e2b34.01020101.0d010301.15cc{expected:02x}nn for this wrapping",
            wrong.into_iter().take(5).collect::<Vec<_>>().join("; "),
            if n > 5 { format!(" (and {} more)", n - 5) } else { String::new() }
        ),
    )]
}

/// ST 2065-5 §6: every ACES image has the same size. Checked on a
/// frame-wrapped file, where each picture element holds one image.
fn image_sizes(
    labels: &[[u8; 16]],
    klvs: &[crate::mxf::partitions::EssenceKlv],
    path: &Path,
) -> Vec<ValidationIssue> {
    let frame_wrapped = labels.iter().any(|u| {
        u[..4] == [0x06, 0x0e, 0x2b, 0x34] && u[8..15] == [0x0d, 0x01, 0x03, 0x01, 0x02, 0x19, 0x01]
    });
    if !frame_wrapped {
        return Vec::new();
    }
    let mut sizes: Vec<(u64, usize)> = Vec::new();
    // The first picture element of another size than the first: where
    // the finding is.
    let mut other_at = None;
    for k in klvs.iter().filter(|k| {
        k.key[..4] == [0x06, 0x0e, 0x2b, 0x34] && k.key[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x15]
    }) {
        match sizes.iter_mut().find(|(len, _)| *len == k.len) {
            Some((_, n)) => *n += 1,
            None => {
                if !sizes.is_empty() && other_at.is_none() {
                    other_at = Some(k.value_at.saturating_sub(k.kl));
                }
                sizes.push((k.len, 1));
            }
        }
    }
    // Two sizes or more.
    let Some(first) = other_at else {
        return Vec::new();
    };
    let n = sizes.len();
    vec![issue(
        &st2065_5::ImageSizeNotConstant,
        St2065_5Edition::V2016,
        path,
        Location::at_offset(path, first),
        "The ACES images of this track file do not all have the same size.".into(),
        format!(
            "picture elements of {n} sizes: {}{}; ST 2065-5 §6: the size in bytes of all ACES \
             images in the essence container shall be identical",
            sizes
                .iter()
                .take(5)
                .map(|(len, count)| format!("{count} of {len} bytes"))
                .collect::<Vec<_>>()
                .join(", "),
            if n > 5 {
                format!(" (and {} more sizes)", n - 5)
            } else {
                String::new()
            }
        ),
    )]
}

/// A Target Frame SubDescriptor of the header metadata.
#[derive(Debug, Default, Clone)]
struct TargetFrame {
    stream_id: Option<String>,
    media_type: Option<String>,
}

fn target_frames(regxml: &str) -> Vec<TargetFrame> {
    let mut out = Vec::new();
    let mut current: Option<TargetFrame> = None;
    let mut field: Option<String> = None;
    let mut text = String::new();
    let mut reader = quick_xml::Reader::from_str(regxml);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name().into_inner().to_string();
                if name == "TargetFrameSubDescriptor" {
                    current = Some(TargetFrame::default());
                } else if current.is_some() {
                    field = Some(name);
                    text.clear();
                }
            }
            Ok(Event::Text(t)) => {
                if field.is_some() && text.len() < 256 {
                    let s: &str = &t;
                    text.push_str(s);
                }
            }
            Ok(Event::End(e)) => {
                let name = e.local_name().into_inner().to_string();
                if name == "TargetFrameSubDescriptor" {
                    out.extend(current.take());
                } else if let Some(tf) = current.as_mut() {
                    match name.as_str() {
                        "TargetFrameEssenceStreamID" => {
                            tf.stream_id = Some(text.trim().to_string())
                        }
                        "MediaType" => tf.media_type = Some(text.trim().to_string()),
                        _ => {}
                    }
                    field = None;
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    out
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Format {
    Png,
    TiffBig,
    TiffLittle,
    Other,
}

/// Reads `n` bytes at an absolute offset of the Track File.
type Fetch<'a> = dyn FnMut(u64, usize) -> Option<Vec<u8>> + 'a;

/// Most chunks of a PNG resource walked.
const MAX_PNG_CHUNKS: usize = 10_000;
/// Most entries of a TIFF directory read.
const MAX_IFD_ENTRIES: usize = 4096;
/// Most values of one TIFF field read.
const MAX_FIELD_VALUES: usize = 1 << 16;

/// A Generic Stream resource, read in small parts on demand.
struct Resource<'a, 'b> {
    stream: GenericStream,
    fetch: &'a mut Fetch<'b>,
}

impl Resource<'_, '_> {
    /// `n` bytes at offset `at` of the resource; `None` past its end.
    fn get(&mut self, at: u64, n: usize) -> Option<Vec<u8>> {
        if at.checked_add(n as u64)? > self.stream.len {
            return None;
        }
        (self.fetch)(self.stream.value_at.checked_add(at)?, n)
    }

    fn u16_at(&mut self, at: u64) -> Option<u16> {
        Some(u16::from_be_bytes(self.get(at, 2)?.try_into().ok()?))
    }

    fn u32_at(&mut self, at: u64) -> Option<u32> {
        Some(u32::from_be_bytes(self.get(at, 4)?.try_into().ok()?))
    }
}

fn format_of(b: &[u8]) -> Format {
    if b.starts_with(&png::SIGNATURE) {
        Format::Png
    } else if b.starts_with(b"MM\0*") {
        Format::TiffBig
    } else if b.starts_with(b"II*\0") {
        Format::TiffLittle
    } else {
        Format::Other
    }
}

/// Annex B Table 22 on a PNG resource: what is wrong, if anything. The
/// chunk headers and the IHDR data are read ([`png::chunk_header`],
/// [`png::Ihdr`]); the image data is skipped, and the rest of what
/// ISO 15948 asks of a PNG file (CRCs, chunk order, the image data, which
/// [`png::problems`] checks for timed text) is not reported here.
fn png_problems(b: &mut Resource) -> Vec<String> {
    let mut out = Vec::new();
    let mut pos = 8u64;
    let mut first = true;
    for _ in 0..MAX_PNG_CHUNKS {
        let Some((len, kind)) = b.get(pos, 8).as_deref().and_then(png::chunk_header) else {
            break;
        };
        let kind = &kind[..];
        if first {
            match (
                kind,
                b.get(pos + 8, 13).as_deref().and_then(png::Ihdr::parse),
            ) {
                (b"IHDR", Some(h)) if len >= 13 => {
                    if h.bit_depth != 16 {
                        out.push(format!("IHDR bit depth {} (16 required)", h.bit_depth));
                    }
                    if !matches!(h.colour_type, 2 | 6) {
                        out.push(format!(
                            "IHDR colour type {} (2 or 6 required)",
                            h.colour_type
                        ));
                    }
                    if h.interlace != 0 {
                        out.push(format!(
                            "IHDR interlace method {} (0 required)",
                            h.interlace
                        ));
                    }
                }
                _ => {
                    out.push("the first chunk is not a complete IHDR chunk".into());
                    return out;
                }
            }
            first = false;
        }
        if let Ok(k) = std::str::from_utf8(kind) {
            if matches!(k, "PLTE" | "gAMA" | "iCCP" | "sRGB") {
                out.push(format!("{k} chunk present"));
            }
            if k == "IEND" {
                break;
            }
        }
        pos = pos.saturating_add(12).saturating_add(u64::from(len));
    }
    if first {
        out.push("no IHDR chunk".into());
    }
    out
}

/// A big-endian TIFF's first Image File Directory: (tag, values) and the
/// offset of the next directory. `None` when it cannot be read.
#[allow(clippy::type_complexity)]
fn tiff_ifd(b: &mut Resource) -> Option<(Vec<(u16, Vec<u64>)>, u32)> {
    let ifd = u64::from(b.u32_at(4)?);
    let count = usize::from(b.u16_at(ifd)?).min(MAX_IFD_ENTRIES);
    let mut fields = Vec::new();
    for i in 0..count {
        let e = ifd + 2 + 12 * i as u64;
        let tag = b.u16_at(e)?;
        let kind = b.u16_at(e + 2)?;
        let n = (b.u32_at(e + 4)? as usize).min(MAX_FIELD_VALUES);
        let size = match kind {
            3 => 2,
            4 => 4,
            _ => {
                fields.push((tag, Vec::new()));
                continue;
            }
        };
        let base = if n * size <= 4 {
            e + 8
        } else {
            u64::from(b.u32_at(e + 8)?)
        };
        let raw = b.get(base, n * size)?;
        let values = raw
            .chunks_exact(size)
            .map(|c| {
                if size == 2 {
                    u64::from(u16::from_be_bytes([c[0], c[1]]))
                } else {
                    u64::from(u32::from_be_bytes([c[0], c[1], c[2], c[3]]))
                }
            })
            .collect();
        fields.push((tag, values));
    }
    let next = b.u32_at(ifd + 2 + 12 * count as u64)?;
    Some((fields, next))
}

/// Annex C Table 23 on the fields of the first directory.
fn tiff_field_problems(fields: &[(u16, Vec<u64>)]) -> Vec<String> {
    let get = |tag: u16| {
        fields
            .iter()
            .find(|(t, _)| *t == tag)
            .map(|(_, v)| v.as_slice())
    };
    let one = |tag: u16| get(tag).and_then(|v| (v.len() == 1).then_some(v[0]));
    let mut out = Vec::new();
    let names = [
        (256, "ImageWidth"),
        (257, "ImageLength"),
        (258, "BitsPerSample"),
        (259, "Compression"),
        (262, "PhotometricInterpretation"),
        (274, "Orientation"),
        (277, "SamplesPerPixel"),
        (278, "RowsPerStrip"),
        (279, "StripByteCounts"),
        (284, "PlanarConfiguration"),
    ];
    for (tag, name) in names {
        if get(tag).is_none() {
            out.push(format!("{name} ({tag}) missing"));
        }
    }
    for (tag, name, want) in [
        (259, "Compression", 1),
        (262, "PhotometricInterpretation", 2),
        (274, "Orientation", 1),
        (284, "PlanarConfiguration", 1),
    ] {
        if let Some(v) = one(tag).filter(|v| *v != want) {
            out.push(format!("{name} {v} ({want} required)"));
        }
    }
    let spp = one(277);
    if let Some(s) = spp.filter(|s| !matches!(s, 3 | 4)) {
        out.push(format!("SamplesPerPixel {s} (3 or 4 required)"));
    }
    if let Some(bits) = get(258) {
        if bits.iter().any(|b| *b != 16) || spp.is_some_and(|s| bits.len() as u64 != s) {
            out.push(format!(
                "BitsPerSample {bits:?} (16 for each sample required)"
            ));
        }
    }
    if let (Some(rows), Some(h)) = (one(278), one(257)) {
        if rows != h {
            out.push(format!("RowsPerStrip {rows} (ImageLength {h} required)"));
        }
    }
    if let (Some(count), Some(w), Some(h), Some(s)) = (one(279), one(256), one(257), spp) {
        let want = w.saturating_mul(h).saturating_mul(2).saturating_mul(s);
        if count != want {
            out.push(format!("StripByteCounts {count} ({want} required)"));
        }
    } else if get(279).is_some_and(|v| v.len() != 1) {
        out.push("StripByteCounts is not a single strip".into());
    }
    out
}

/// ST 2067-50 Target Frame rules on the Track File: its header metadata
/// (`regxml`) and its Generic Stream partitions (`streams`, as
/// [`crate::mxf::partitions::generic_streams`] returns them).
fn check_target_frames(
    regxml: &str,
    streams: &[GenericStream],
    fetch: &mut Fetch,
    path: &Path,
) -> Vec<ValidationIssue> {
    let ed = St2067_50Edition::V2018;
    let mut issues = Vec::new();
    let tfs = target_frames(regxml);
    let descriptor = || Location::mxf_set(path, crate::mxf::places::file_descriptor(regxml));
    let sub = |i: usize| Location::mxf_set(path, format!("TargetFrameSubDescriptor[{}]", i + 1));
    if tfs.is_empty() && streams.is_empty() {
        return issues;
    }
    if tfs.len() != streams.len() {
        issues.push(issue(
            &st2067_50::TargetFrameSubDescriptorCount,
            ed,
            path,
            descriptor(),
            format!(
                "This ACES track file has {} Target Frame resources but {} Target Frame SubDescriptors.",
                streams.len(),
                tfs.len()
            ),
            format!(
                "{} Generic Stream partitions, {} Target Frame SubDescriptors; ST 2067-50 §8.2.5.1",
                streams.len(),
                tfs.len()
            ),
        ));
    }
    let mut seen: Vec<u32> = Vec::new();
    for (i, tf) in tfs.iter().enumerate() {
        let sid = tf
            .stream_id
            .as_deref()
            .and_then(|s| s.trim().parse::<u32>().ok());
        let stream = sid.and_then(|s| streams.iter().find(|g| g.body_sid == s));
        let shared = sid.is_some_and(|s| seen.contains(&s));
        if let Some(s) = sid {
            seen.push(s);
        }
        if stream.is_none() || shared {
            issues.push(issue(
                &st2067_50::TargetFrameStreamMissing,
                ed,
                path,
                sub(i),
                format!("Target Frame {} of this ACES track file has no Generic Stream partition of its own.", i + 1),
                format!(
                    "Target Frame SubDescriptor {} has TargetFrameEssenceStreamID {}{}",
                    i + 1,
                    tf.stream_id.as_deref().unwrap_or("(absent)"),
                    if shared { ", which another SubDescriptor uses too" } else { ", which names no Generic Stream partition" }
                ),
            ));
            continue;
        }
        let Some(&stream) = stream else { continue };
        let mut res = Resource {
            stream,
            fetch: &mut *fetch,
        };
        let head = res.get(0, stream.len.min(8) as usize).unwrap_or_default();
        let format = format_of(&head);
        let media = tf.media_type.as_deref().map(str::trim).unwrap_or("");
        let matches = match format {
            Format::Png => media == "image/png",
            Format::TiffBig | Format::TiffLittle => media == "image/tiff",
            Format::Other => false,
        };
        if !matches {
            issues.push(issue(
                &st2067_50::TargetFrameFileFormat,
                ed,
                path,
                Location::at_offset(path, stream.value_at),
                format!("Target Frame {} of this ACES track file is not a {} file.", i + 1, if media.is_empty() { "TIFF or PNG" } else { media }),
                format!(
                    "the resource in the Generic Stream partition of BodySID {} starts with {}; Media Type {}",
                    sid.unwrap_or(0),
                    hex(&head),
                    if media.is_empty() { "(absent)" } else { media }
                ),
            ));
        }
        match format {
            Format::Png => {
                let p = png_problems(&mut res);
                if !p.is_empty() {
                    issues.push(issue(
                        &st2067_50::TargetFramePng,
                        ed,
                        path,
                        Location::at_offset(path, stream.value_at),
                        format!("PNG Target Frame {} of this ACES track file does not meet the constraints of Annex B.", i + 1),
                        p.join("; "),
                    ));
                }
            }
            Format::TiffLittle => issues.push(issue(
                &st2067_50::TargetFrameTiffHeader,
                ed,
                path,
                Location::at_offset(path, stream.value_at),
                format!(
                    "TIFF Target Frame {} of this ACES track file is little-endian.",
                    i + 1
                ),
                "the TIFF header is II; Annex C.1 requires MM (big-endian)".into(),
            )),
            Format::TiffBig => match tiff_ifd(&mut res) {
                Some((fields, next)) => {
                    if next != 0 {
                        issues.push(issue(
                            &st2067_50::TargetFrameTiffHeader,
                            ed,
                            path,
                            Location::at_offset(path, stream.value_at),
                            format!("TIFF Target Frame {} of this ACES track file has more than one image file directory.", i + 1),
                            format!("the first Image File Directory links to another at byte {next}; Annex C.1 requires one"),
                        ));
                    }
                    let p = tiff_field_problems(&fields);
                    if !p.is_empty() {
                        issues.push(issue(
                            &st2067_50::TargetFrameTiffFields,
                            ed,
                            path,
                            Location::at_offset(path, stream.value_at),
                            format!("TIFF Target Frame {} of this ACES track file does not have the fields of Annex C.2.", i + 1),
                            p.join("; "),
                        ));
                    }
                }
                None => issues.push(issue(
                    &st2067_50::TargetFrameTiffHeader,
                    ed,
                    path,
                    Location::at_offset(path, stream.value_at),
                    format!(
                        "The image file directory of TIFF Target Frame {} could not be read.",
                        i + 1
                    ),
                    "the first Image File Directory is outside the resource or truncated".into(),
                )),
            },
            Format::Other => {}
        }
    }
    issues
}

/// The ACES rules on the Track File `r` reads, whose header metadata is
/// `regxml`. Does nothing unless the file holds ACES essence.
pub fn check_aces_track_file<R: Read + Seek>(
    regxml: &str,
    r: &mut R,
    path: &Path,
) -> Vec<ValidationIssue> {
    if !is_aces(regxml) {
        return Vec::new();
    }
    let mut issues = Vec::new();
    if let Some((labels, keys)) = crate::mxf::partitions::first_essence_keys(r) {
        issues.extend(picture_element_keys(&labels, &keys, path));
        if let Some(klvs) = crate::mxf::partitions::essence_klvs(r) {
            issues.extend(image_sizes(&labels, &klvs, path));
        }
    }
    if let Some(streams) = crate::mxf::partitions::generic_streams(r) {
        let mut fetch = |at: u64, n: usize| -> Option<Vec<u8>> {
            r.seek(SeekFrom::Start(at)).ok()?;
            let mut buf = vec![0u8; n];
            r.read_exact(&mut buf).ok()?;
            Some(buf)
        };
        issues.extend(check_target_frames(regxml, &streams, &mut fetch, path));
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME_LABEL: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x0d, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x19, 0x01,
        0x00,
    ];
    const ACES_FRAME_KEY: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x15, 0x01, 0x12,
        0x01,
    ];

    fn codes(i: Vec<ValidationIssue>) -> Vec<String> {
        i.into_iter().map(|i| i.code).collect()
    }

    #[test]
    fn picture_element_keys_follow_the_wrapping() {
        let p = Path::new("a.mxf");
        assert!(picture_element_keys(&[FRAME_LABEL], &[(100, ACES_FRAME_KEY)], p).is_empty());
        let mut clip_key = ACES_FRAME_KEY;
        clip_key[14] = 0x13;
        assert_eq!(
            codes(picture_element_keys(&[FRAME_LABEL], &[(100, clip_key)], p)),
            ["ST2065-5:2016:7.1/PictureElementKey"]
        );
        let mut clip_label = FRAME_LABEL;
        clip_label[14] = 0x02;
        assert!(picture_element_keys(&[clip_label], &[(100, clip_key)], p).is_empty());
        // Not ACES: nothing to check.
        let mut j2k = FRAME_LABEL;
        j2k[13] = 0x0c;
        assert!(picture_element_keys(&[j2k], &[(100, clip_key)], p).is_empty());
    }

    /// ST 2065-5 §6: all ACES images of a frame-wrapped file have one size.
    #[test]
    fn image_sizes_are_constant() {
        let p = Path::new("a.mxf");
        let klv = |len: u64| crate::mxf::partitions::EssenceKlv {
            partition: 0,
            key: ACES_FRAME_KEY,
            value_at: 0,
            kl: 20,
            len,
            source_key: None,
        };
        assert!(image_sizes(&[FRAME_LABEL], &[klv(100), klv(100)], p).is_empty());
        assert_eq!(
            codes(image_sizes(
                &[FRAME_LABEL],
                &[klv(100), klv(100), klv(96)],
                p
            )),
            ["ST2065-5:2016:6/ImageSizeNotConstant"]
        );
        // Clip-wrapped: the images of the one element are not told apart.
        let mut clip_label = FRAME_LABEL;
        clip_label[14] = 0x02;
        assert!(image_sizes(&[clip_label], &[klv(100), klv(96)], p).is_empty());
    }

    fn png(bit_depth: u8, colour: u8, extra: &[&[u8; 4]]) -> Vec<u8> {
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let mut chunk = |kind: &[u8; 4], data: &[u8]| {
            b.extend_from_slice(&(data.len() as u32).to_be_bytes());
            b.extend_from_slice(kind);
            b.extend_from_slice(data);
            b.extend_from_slice(&[0; 4]);
        };
        chunk(
            b"IHDR",
            &[0, 0, 0, 4, 0, 0, 0, 2, bit_depth, colour, 0, 0, 0],
        );
        for k in extra {
            chunk(k, &[0; 4]);
        }
        chunk(b"IDAT", &[0; 4]);
        chunk(b"IEND", &[]);
        b
    }

    /// A big-endian TIFF with the given (tag, type, values) fields.
    fn tiff(fields: &[(u16, u16, &[u32])], next: u32) -> Vec<u8> {
        let mut b = b"MM\0*".to_vec();
        b.extend_from_slice(&8u32.to_be_bytes());
        b.extend_from_slice(&(fields.len() as u16).to_be_bytes());
        let extra_at = 8 + 2 + 12 * fields.len() + 4;
        let mut extra = Vec::new();
        for (tag, kind, values) in fields {
            b.extend_from_slice(&tag.to_be_bytes());
            b.extend_from_slice(&kind.to_be_bytes());
            b.extend_from_slice(&(values.len() as u32).to_be_bytes());
            let mut data = Vec::new();
            for v in *values {
                if *kind == 3 {
                    data.extend_from_slice(&(*v as u16).to_be_bytes());
                } else {
                    data.extend_from_slice(&v.to_be_bytes());
                }
            }
            if data.len() <= 4 {
                data.resize(4, 0);
                b.extend_from_slice(&data);
            } else {
                b.extend_from_slice(&((extra_at + extra.len()) as u32).to_be_bytes());
                extra.extend_from_slice(&data);
            }
        }
        b.extend_from_slice(&next.to_be_bytes());
        b.extend_from_slice(&extra);
        b
    }

    fn good_tiff(compression: u32, next: u32) -> Vec<u8> {
        tiff(
            &[
                (256, 3, &[4]),
                (257, 3, &[2]),
                (258, 3, &[16, 16, 16]),
                (259, 3, &[compression]),
                (262, 3, &[2]),
                (274, 3, &[1]),
                (277, 3, &[3]),
                (278, 3, &[2]),
                (279, 4, &[48]),
                (284, 3, &[1]),
            ],
            next,
        )
    }

    fn regxml(tfs: &[(&str, &str)]) -> String {
        let mut s = String::from("<r0:RGBADescriptor><r1:SubDescriptors>");
        for (sid, media) in tfs {
            s.push_str(&format!(
                "<r0:TargetFrameSubDescriptor><r1:MediaType>{media}</r1:MediaType>\
                 <r1:TargetFrameEssenceStreamID>{sid}</r1:TargetFrameEssenceStreamID></r0:TargetFrameSubDescriptor>"
            ));
        }
        s + "</r1:SubDescriptors></r0:RGBADescriptor>"
    }

    /// The resources laid out one after the other in a buffer, with a
    /// fetch over it.
    fn layout(streams: &[(u32, Vec<u8>)]) -> (Vec<u8>, Vec<GenericStream>) {
        let mut buf = Vec::new();
        let mut out = Vec::new();
        for (sid, bytes) in streams {
            out.push(GenericStream {
                body_sid: *sid,
                value_at: buf.len() as u64,
                len: bytes.len() as u64,
                key: None,
            });
            buf.extend_from_slice(bytes);
        }
        (buf, out)
    }

    fn fetch_from(buf: &[u8]) -> impl FnMut(u64, usize) -> Option<Vec<u8>> + '_ {
        move |at, n| {
            let at = usize::try_from(at).ok()?;
            buf.get(at..at.checked_add(n)?).map(<[u8]>::to_vec)
        }
    }

    fn tf(regxml: &str, streams: &[(u32, Vec<u8>)]) -> Vec<String> {
        let (buf, streams) = layout(streams);
        let mut fetch = fetch_from(&buf);
        codes(check_target_frames(
            regxml,
            &streams,
            &mut fetch,
            Path::new("a.mxf"),
        ))
    }

    /// Run `f` on `bytes` as one resource.
    fn on<T>(bytes: &[u8], f: impl FnOnce(&mut Resource) -> T) -> T {
        let mut fetch = fetch_from(bytes);
        let mut res = Resource {
            stream: GenericStream {
                body_sid: 1,
                value_at: 0,
                len: bytes.len() as u64,
                key: None,
            },
            fetch: &mut fetch,
        };
        f(&mut res)
    }

    #[test]
    fn conformant_target_frames_pass() {
        let x = regxml(&[("3", "image/png"), ("4", "image/tiff")]);
        assert_eq!(
            tf(&x, &[(3, png(16, 6, &[b"cHRM"])), (4, good_tiff(1, 0))]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn streams_and_counts() {
        let x = regxml(&[("3", "image/png"), ("3", "image/png")]);
        assert_eq!(
            tf(&x, &[(3, png(16, 2, &[]))]),
            [
                "ST2067-50:2018:8.2.5.1/TargetFrameSubDescriptorCount",
                "ST2067-50:2018:8.2.1/TargetFrameStreamMissing"
            ]
        );
    }

    #[test]
    fn format_and_media_type() {
        let x = regxml(&[("3", "image/tiff")]);
        assert_eq!(
            tf(&x, &[(3, png(16, 2, &[]))]),
            ["ST2067-50:2018:7.2/TargetFrameFileFormat"]
        );
        let x = regxml(&[("3", "image/png")]);
        assert_eq!(
            tf(&x, &[(3, vec![0xff, 0xd8, 0xff, 0xe0])]),
            ["ST2067-50:2018:7.2/TargetFrameFileFormat"]
        );
    }

    #[test]
    fn png_constraints() {
        let x = regxml(&[("3", "image/png")]);
        assert_eq!(
            tf(&x, &[(3, png(8, 3, &[b"PLTE", b"sRGB"]))]),
            ["ST2067-50:2018:B.2/TargetFramePng"]
        );
        let p = on(&png(8, 3, &[b"PLTE", b"sRGB"]), png_problems);
        assert_eq!(p.len(), 4, "{p:?}");
    }

    #[test]
    fn tiff_constraints() {
        let x = regxml(&[("3", "image/tiff")]);
        assert_eq!(
            tf(&x, &[(3, good_tiff(5, 0))]),
            ["ST2067-50:2018:C.2/TargetFrameTiffFields"]
        );
        assert_eq!(
            tf(&x, &[(3, good_tiff(1, 400))]),
            ["ST2067-50:2018:C.1/TargetFrameTiffHeader"]
        );
        let mut little = good_tiff(1, 0);
        little[..4].copy_from_slice(b"II*\0");
        assert_eq!(
            tf(&x, &[(3, little)]),
            ["ST2067-50:2018:C.1/TargetFrameTiffHeader"]
        );
        let missing = tiff(&[(256, 3, &[4])], 0);
        let p = tiff_field_problems(&on(&missing, tiff_ifd).unwrap().0);
        assert_eq!(p.len(), 9, "{p:?}");
    }
}
