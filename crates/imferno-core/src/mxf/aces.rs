//! ACES Image Track Files: the rules checked on the file itself.
//!
//! - **ST 2065-5:2016 §7.1** — the picture element key of the essence
//!   elements (the first element of each essence partition).
//! - **ST 2067-50:2018** Target Frames — each in its own Generic Stream
//!   partition (§8.2.1), as many as Target Frame SubDescriptors (§8.2.5.1),
//!   TIFF or PNG of the Media Type (§7.2), a PNG file as ISO 15948 defines
//!   it (Annex B.1, [`png::check`]), and the PNG (Annex B.2) and TIFF
//!   (Annex C) constraints, read from the resource bytes; the pixels are
//!   not judged.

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

/// What Annex B Table 22 finds in a PNG resource.
#[derive(Debug, Default)]
struct Table22 {
    /// What is wrong, in plain phrases.
    problems: Vec<String>,
    /// The image header, when the first chunk is a complete IHDR.
    ihdr: Option<png::Ihdr>,
    /// The chunk types present that Table 22 forbids.
    forbidden: Vec<&'static str>,
}

/// Annex B Table 22 on a PNG resource. The chunk headers and the IHDR
/// data are read ([`png::chunk_header`], [`png::Ihdr`]); the image data is
/// skipped. A resource whose first chunk is not a complete IHDR chunk is
/// not a PNG file, which [`png_file_problems`] reports (Annex B.1); the
/// IHDR fields are then not judged here.
fn png_problems(b: &mut Resource) -> Table22 {
    let mut out = Table22::default();
    let mut pos = 8u64;
    for _ in 0..MAX_PNG_CHUNKS {
        let Some((len, kind)) = b.get(pos, 8).as_deref().and_then(png::chunk_header) else {
            break;
        };
        let kind = &kind[..];
        if out.ihdr.is_none() {
            match (
                kind,
                b.get(pos + 8, 13).as_deref().and_then(png::Ihdr::parse),
            ) {
                (b"IHDR", Some(h)) if len >= 13 => {
                    if h.bit_depth != 16 {
                        out.problems
                            .push(format!("IHDR bit depth {} (16 required)", h.bit_depth));
                    }
                    if !matches!(h.colour_type, 2 | 6) {
                        out.problems.push(format!(
                            "IHDR colour type {} (2 or 6 required)",
                            h.colour_type
                        ));
                    }
                    if h.interlace != 0 {
                        out.problems.push(format!(
                            "IHDR interlace method {} (0 required)",
                            h.interlace
                        ));
                    }
                    out.ihdr = Some(h);
                }
                _ => return out,
            }
        }
        for k in ["PLTE", "gAMA", "iCCP", "sRGB"] {
            if kind == k.as_bytes() && !out.forbidden.contains(&k) {
                out.problems.push(format!("{k} chunk present"));
                out.forbidden.push(k);
            }
        }
        if kind == b"IEND" {
            break;
        }
        pos = pos.saturating_add(12).saturating_add(u64::from(len));
    }
    out
}

/// Annex B.1 on a PNG resource: what keeps it from being a PNG file as
/// ISO 15948 defines it ([`png::check`]), in phrases that follow "the
/// resource". The resource is read whole up to
/// [`crate::mxf::ttml::PNG_READ_LIMIT`]. What Table 22 already reports
/// (`t22`) is left out: a bit depth the colour type does not allow and an
/// interlace method other than 0 and 1, when Table 22 reports that field;
/// anything about the palette; and the order, count or content of a chunk
/// type Table 22 forbids, or an order measured against one. A broken
/// chunk (its CRC, length, type, or the datastream ending inside it) is
/// reported even when Table 22 forbids the chunk. When the first chunk is
/// not a complete IHDR, Table 22 judged nothing and everything is kept.
fn png_file_problems(b: &mut Resource, t22: &Table22) -> Vec<String> {
    use png::{ChunkFault, IhdrFault, Subject};
    let len = b.stream.len.min(crate::mxf::ttml::PNG_READ_LIMIT);
    let Some(bytes) = usize::try_from(len).ok().and_then(|n| b.get(0, n)) else {
        return Vec::new();
    };
    let complete = len == b.stream.len;
    let forbidden = |k: &[u8; 4]| t22.forbidden.iter().any(|f| f.as_bytes() == k);
    png::check(&bytes, complete)
        .into_iter()
        .filter(|p| {
            let Some(h) = t22.ihdr else { return true };
            let reported = match p.subject {
                Subject::Ihdr(IhdrFault::DepthForColour) => {
                    h.bit_depth != 16 || !matches!(h.colour_type, 2 | 6)
                }
                Subject::Ihdr(IhdrFault::Interlace) => h.interlace != 0,
                Subject::Palette => true,
                Subject::Chunk {
                    kind,
                    fault: ChunkFault::Order | ChunkFault::Count | ChunkFault::Content,
                    relative_to,
                } => forbidden(&kind) || relative_to.as_ref().is_some_and(forbidden),
                Subject::Signature
                | Subject::Layout
                | Subject::Ihdr(_)
                | Subject::Chunk { .. }
                | Subject::Transparency
                | Subject::ImageData => false,
            };
            !reported
        })
        .map(|p| p.text)
        .collect()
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
                let t22 = png_problems(&mut res);
                let file = png_file_problems(&mut res, &t22);
                if !file.is_empty() {
                    issues.push(issue(
                        &st2067_50::TargetFrameNotPng,
                        ed,
                        path,
                        Location::at_offset(path, stream.value_at),
                        format!("Target Frame {} of this ACES track file is not a valid PNG file.", i + 1),
                        format!(
                            "the resource in the Generic Stream partition of BodySID {} {}; Annex B.1 asks for a PNG file as ISO 15948 defines it",
                            sid.unwrap_or(0),
                            file.join("; ")
                        ),
                    ));
                }
                if !t22.problems.is_empty() {
                    issues.push(issue(
                        &st2067_50::TargetFramePng,
                        ed,
                        path,
                        Location::at_offset(path, stream.value_at),
                        format!("PNG Target Frame {} of this ACES track file does not meet the constraints of Table 22 (Annex B.2).", i + 1),
                        t22.problems.join("; "),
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

    /// A 4x2 PNG file with `extra` chunks (a PLTE of one entry, a cHRM of
    /// eight zero values, the others four zero bytes) between IHDR and
    /// IDAT, in that order.
    fn png(bit_depth: u8, colour: u8, extra: &[&[u8; 4]]) -> Vec<u8> {
        let ihdr = [0, 0, 0, 4, 0, 0, 0, 2, bit_depth, colour, 0, 0, 0];
        let size = png::Ihdr::parse(&ihdr).unwrap().filtered_size() as usize;
        let before: Vec<(&[u8; 4], Vec<u8>)> = extra
            .iter()
            .map(|&k| {
                let len = match k {
                    b"PLTE" => 3,
                    b"cHRM" => 32,
                    _ => 4,
                };
                (k, vec![0; len])
            })
            .collect();
        png::tests::png(ihdr, &before, &vec![0; size])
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
        assert_eq!(p.problems.len(), 4, "{p:?}");
    }

    #[test]
    fn png_file() {
        let x = regxml(&[("3", "image/png")]);
        let not_png = ["ST2067-50:2018:B.1/TargetFrameNotPng"];
        // A wrong CRC on the IDAT chunk.
        let mut bad_crc = png(16, 2, &[]);
        let n = bad_crc.len();
        bad_crc[n - 13] ^= 0xff;
        assert_eq!(tf(&x, &[(3, bad_crc)]), not_png);
        // The image data stops short of the size IHDR gives.
        let ihdr = [0, 0, 0, 4, 0, 0, 0, 2, 16, 6, 0, 0, 0];
        let short = png::tests::png(ihdr, &[], &[0; 10]);
        assert_eq!(tf(&x, &[(3, short)]), not_png);
        // No IHDR first: not a PNG file, and Table 22 has nothing to judge.
        let mut no_ihdr = png::SIGNATURE.to_vec();
        no_ihdr.extend(png::tests::chunk(b"IEND", &[]));
        assert_eq!(tf(&x, &[(3, no_ihdr)]), not_png);
        // Nothing after IEND.
        let mut trailing = png(16, 6, &[]);
        trailing.push(0);
        assert_eq!(tf(&x, &[(3, trailing)]), not_png);
        // A field value of an ancillary chunk Table 22 allows: a tIME
        // month of 13.
        let ihdr = [0, 0, 0, 4, 0, 0, 0, 2, 16, 6, 0, 0, 0];
        let size = png::Ihdr::parse(&ihdr).unwrap().filtered_size() as usize;
        let time = png::tests::png(
            ihdr,
            &[(b"tIME", vec![7, 0xe2, 13, 1, 0, 0, 0])],
            &vec![0; size],
        );
        assert_eq!(tf(&x, &[(3, time)]), not_png);
        // A field value of a chunk Table 22 forbids (an sRGB rendering
        // intent of 9) is Table 22's alone.
        let srgb = png::tests::png(ihdr, &[(b"sRGB", vec![9])], &vec![0; size]);
        assert_eq!(tf(&x, &[(3, srgb)]), ["ST2067-50:2018:B.2/TargetFramePng"]);
    }

    #[test]
    fn table_22_findings_are_not_reported_again() {
        let x = regxml(&[("3", "image/png")]);
        let table_22 = ["ST2067-50:2018:B.2/TargetFramePng"];
        // sRGB after PLTE breaks the chunk order of PNG too, and a PLTE
        // for colour type 0 is not allowed; both chunks are Table 22's.
        assert_eq!(tf(&x, &[(3, png(8, 3, &[b"PLTE", b"sRGB"]))]), table_22);
        assert_eq!(tf(&x, &[(3, png(8, 0, &[b"PLTE"]))]), table_22);
        // A palette image without PLTE: colour type 3 is Table 22's.
        assert_eq!(tf(&x, &[(3, png(8, 3, &[]))]), table_22);
        // Bit depth 16 with colour type 3, and interlace method 2.
        assert_eq!(tf(&x, &[(3, png(16, 3, &[b"PLTE"]))]), table_22);
        let ihdr = [0, 0, 0, 4, 0, 0, 0, 2, 16, 2, 0, 0, 2];
        assert_eq!(
            tf(&x, &[(3, png::tests::png(ihdr, &[], &[0; 50]))]),
            table_22
        );
        // A wrong CRC on a chunk Table 22 allows (the tIME chunk after
        // IHDR, whose CRC ends at byte 48) is reported as well.
        let mut both = png(8, 2, &[b"tIME"]);
        both[33 + 4 + 4 + 4 + 3] ^= 0xff;
        assert_eq!(
            tf(&x, &[(3, both)]),
            [
                "ST2067-50:2018:B.1/TargetFrameNotPng",
                "ST2067-50:2018:B.2/TargetFramePng"
            ]
        );
    }

    /// The (code, detail) of each issue the Target Frame checks find.
    fn tf_details(regxml: &str, streams: &[(u32, Vec<u8>)]) -> Vec<(String, String)> {
        let (buf, streams) = layout(streams);
        let mut fetch = fetch_from(&buf);
        check_target_frames(regxml, &streams, &mut fetch, Path::new("a.mxf"))
            .into_iter()
            .map(|i| (i.code.to_string(), i.detail.unwrap_or_default()))
            .collect()
    }

    #[test]
    fn a_broken_chunk_table_22_forbids_is_still_not_png() {
        let x = regxml(&[("3", "image/png")]);
        // An sRGB chunk right after IHDR (byte 33) whose CRC (bytes 45 to
        // 48) is wrong: Table 22 forbids the chunk, B.1 the broken CRC.
        let mut srgb = png(16, 2, &[b"sRGB"]);
        srgb[48] ^= 0xff;
        let found = tf_details(&x, &[(3, srgb)]);
        let codes: Vec<&str> = found.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(
            codes,
            [
                "ST2067-50:2018:B.1/TargetFrameNotPng",
                "ST2067-50:2018:B.2/TargetFramePng"
            ]
        );
        assert!(
            found[0].1.contains("chunk sRGB at byte 33, whose CRC"),
            "{found:#?}"
        );
        assert!(found[1].1.contains("sRGB chunk present"), "{found:#?}");
    }

    #[test]
    fn ihdr_faults_are_split_between_table_22_and_b1() {
        let x = regxml(&[("3", "image/png")]);
        // Colour type 2 with bit depth 4 (which PNG does not allow, and
        // Table 22 reports as a bit depth other than 16) and compression
        // method 1 (which only B.1 reports).
        let ihdr = [0, 0, 0, 4, 0, 0, 0, 2, 4, 2, 1, 0, 0];
        let found = tf_details(&x, &[(3, png::tests::png(ihdr, &[], &[0; 12]))]);
        let codes: Vec<&str> = found.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(
            codes,
            [
                "ST2067-50:2018:B.1/TargetFrameNotPng",
                "ST2067-50:2018:B.2/TargetFramePng"
            ]
        );
        let (not_png, table_22) = (&found[0].1, &found[1].1);
        assert!(
            not_png.contains("IHDR compression method 1") && !not_png.contains("bit depth"),
            "{not_png}"
        );
        assert!(
            table_22.ends_with(": IHDR bit depth 4 (16 required)"),
            "{table_22}"
        );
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
