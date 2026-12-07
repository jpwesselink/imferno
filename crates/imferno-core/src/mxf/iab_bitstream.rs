//! The IA frame headers of an IAB Track File (ST 2067-201), read from the
//! Immersive Audio Bitstream (ST 2098-2) without decoding the audio.
//!
//! The bitstream is a run of IABitstream frames (ST 2098-2 §7): a Preamble
//! (tag 01h, a 32-bit length, its value) and an IAFrame segment (tag 02h, a
//! 32-bit length, the IAFrame element). The IAFrame element (§9.1) starts
//! with its ElementID (08h) and ElementSize, both Plex(8), then Version (8
//! bits), SampleRate (2), BitDepth (2) and FrameRate (4). Only those are
//! read; the frames are walked by their lengths.
//!
//! The rules on them:
//! - **§5.6** (2026: §5.6.1) — BitDepth, FrameRate and SampleRate stay
//!   constant in the Essence Container.
//! - **§5.6.1** (2026: §5.6.2) — the bit depth is 24 bits.
//! - **§5.9** — Sample Rate, Audio Sampling Rate and Quantization Bits of
//!   the IAB Essence Descriptor correspond to the first FrameRate,
//!   SampleRate and BitDepth of the bitstream.
//!
//! Native-only (same constraint as other `mxf::*` essence modules).

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_201::{self, St2067_201Edition};
use crate::diagnostics::rule::{Edition, Rule};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::partitions::{EssenceItem, IndexSummary};
use crate::mxf::sadm_track_file::{rational, same_rate, TrackFileHeader};

/// The header fields of one IAFrame (ST 2098-2 §10.2), as coded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    pub version: u8,
    /// The SampleRate code (2 bits).
    pub sample_rate: u8,
    /// The BitDepth code (2 bits).
    pub bit_depth: u8,
    /// The FrameRate code (4 bits).
    pub frame_rate: u8,
}

impl FrameHeader {
    /// Whether SampleRate, BitDepth and FrameRate are those of `o`
    /// (ST 2067-201 §5.6).
    fn same_characteristics(&self, o: &FrameHeader) -> bool {
        (self.sample_rate, self.bit_depth, self.frame_rate)
            == (o.sample_rate, o.bit_depth, o.frame_rate)
    }
}

/// The frame rate of a FrameRate code (ST 2098-2:2019 and :2022 §10.2.4
/// Table 17); `None` for a reserved code.
pub fn frame_rate(code: u8) -> Option<(u64, u64)> {
    Some(match code {
        0 => (24, 1),
        1 => (25, 1),
        2 => (30, 1),
        3 => (48, 1),
        4 => (50, 1),
        5 => (60, 1),
        6 => (96, 1),
        7 => (100, 1),
        8 => (120, 1),
        9 => (24000, 1001),
        _ => return None,
    })
}

/// The sampling frequency of a SampleRate code (§10.2.2 Table 15).
pub fn sample_rate(code: u8) -> Option<u64> {
    match code {
        0 => Some(48_000),
        1 => Some(96_000),
        _ => None,
    }
}

/// The bit depth of a BitDepth code (§10.2.3 Table 16).
pub fn bit_depth(code: u8) -> Option<u64> {
    match code {
        0 => Some(16),
        1 => Some(24),
        _ => None,
    }
}

fn describe(v: Option<u64>, unit: &str, code: u8) -> String {
    match v {
        Some(v) => format!("{v}{unit}"),
        None => format!("reserved code {code}"),
    }
}

fn describe_rate(code: u8) -> String {
    match frame_rate(code) {
        Some((n, 1)) => format!("{n} fps"),
        Some((n, d)) => format!("{n}/{d} fps"),
        None => format!("reserved code {code}"),
    }
}

/// The frames that break a rule: the first of them (numbered from 0 here,
/// from 1 in messages), where its Preamble starts, its header, and how
/// many frames read break it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Broken {
    pub frame: u64,
    pub at: u64,
    pub header: FrameHeader,
    pub count: u64,
}

impl Broken {
    fn add(slot: &mut Option<Broken>, frame: u64, at: u64, header: FrameHeader) {
        match slot {
            Some(b) => b.count += 1,
            None => {
                *slot = Some(Broken {
                    frame,
                    at,
                    header,
                    count: 1,
                })
            }
        }
    }
}

/// A frame that cannot be read: where the walk of the frames broke off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenFrame {
    /// The frame, numbered from 0.
    pub frame: u64,
    /// Where it starts (its Preamble tag, or what stands there).
    pub at: u64,
    /// What is wrong with it: "does not start with a Preamble (...)".
    pub why: String,
}

/// Most frame starts [`IabFrames::starts`] keeps (8 bytes each).
pub const MAX_FRAME_STARTS: usize = 2_000_000;

/// What the frame headers of one IAB Track File show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IabFrames {
    /// The first frame: where its Preamble starts, and its header.
    pub first: Option<(u64, FrameHeader)>,
    /// How many frames were read.
    pub read: u64,
    /// Where each frame read starts (its Preamble tag), from the start of
    /// the IAB element's value; the first [`MAX_FRAME_STARTS`] only.
    pub starts: Vec<u64>,
    /// The frames whose SampleRate, BitDepth or FrameRate differ from
    /// those of the first frame.
    pub changed: Option<Broken>,
    /// The frames whose BitDepth is not 24 bits.
    pub not_24: Option<Broken>,
    /// The frame the walk broke off at: the element is not a run of
    /// whole IA frames (also when it holds no frame at all).
    pub broken: Option<BrokenFrame>,
    /// Why the frames after those read were not read, when the walk
    /// stopped before the end of the element for another reason than a
    /// broken frame (a browser's read limits, no IAB element found).
    pub rest: Option<String>,
}

impl IabFrames {
    /// Whether every frame of the element was read, to its end.
    pub fn complete(&self) -> bool {
        self.broken.is_none() && self.rest.is_none() && self.first.is_some()
    }
}

/// Plex(8) (ST 2098-2 §5.2) from `b` at `*i`: an 8-bit field, widened to
/// 16 and then 32 bits by an all-ones escape code.
fn plex8(b: &[u8], i: &mut usize) -> Option<u32> {
    let v = *b.get(*i)?;
    *i += 1;
    if v != 0xff {
        return Some(u32::from(v));
    }
    let v = u16::from_be_bytes(b.get(*i..*i + 2)?.try_into().ok()?);
    *i += 2;
    if v != 0xffff {
        return Some(u32::from(v));
    }
    let v = u32::from_be_bytes(b.get(*i..*i + 4)?.try_into().ok()?);
    *i += 4;
    (v != 0xffff_ffff).then_some(v)
}

/// The most bytes the IAFrame tag, length and header take: tag 1, length
/// 4, ElementID and ElementSize up to 7 each, Version and the codes 2.
const HEADER_BYTES: u64 = 5 + 7 + 7 + 2;

/// Reads `n` bytes at `at`.
fn read_at<R: Read + Seek>(r: &mut R, at: u64, n: u64) -> Option<Vec<u8>> {
    r.seek(SeekFrom::Start(at)).ok()?;
    let mut b = vec![0u8; usize::try_from(n).ok()?];
    r.read_exact(&mut b).ok()?;
    Some(b)
}

/// The frame headers of the bitstream at `start`, `len` bytes, that `r`
/// reads: one frame after another, by the Preamble and IAFrame lengths,
/// reading the tags, lengths and IAFrame header of each and seeking past
/// the rest. Before each frame after the first, `stop` may give a reason
/// to stop reading (a browser's read limits). The walk also ends at a
/// frame that cannot be read ([`IabFrames::broken`]): a wrong tag, a
/// length past the element, or an IAFrame element that is not one.
pub fn read_frames<R: Read + Seek>(
    r: &mut R,
    start: u64,
    len: u64,
    mut stop: impl FnMut() -> Option<String>,
) -> IabFrames {
    let mut f = IabFrames::default();
    let end = start.saturating_add(len);
    let mut pos = start;
    let mut i = 0u64;
    while pos < end {
        if i > 0 {
            if let Some(why) = stop() {
                f.rest = Some(why);
                break;
            }
        }
        match read_frame(r, pos, end) {
            Ok((header, next)) => {
                if let Some((_, first)) = f.first {
                    if !header.same_characteristics(&first) {
                        Broken::add(&mut f.changed, i, pos, header);
                    }
                } else {
                    f.first = Some((pos, header));
                }
                if header.bit_depth != 1 {
                    Broken::add(&mut f.not_24, i, pos, header);
                }
                if f.starts.len() < MAX_FRAME_STARTS {
                    f.starts.push(pos - start);
                }
                f.read += 1;
                i += 1;
                pos = next;
            }
            Err(Some(why)) => {
                f.broken = Some(BrokenFrame {
                    frame: i,
                    at: pos,
                    why,
                });
                break;
            }
            Err(None) => {
                f.rest = Some(format!("frame {} at byte {pos} cannot be read", i + 1));
                break;
            }
        }
    }
    if f.first.is_none() && f.rest.is_none() && f.broken.is_none() {
        f.broken = Some(BrokenFrame {
            frame: 0,
            at: start,
            why: "is not there: the IAB element holds no frame".into(),
        });
    }
    f
}

/// The header of the frame at `pos`, and where the next frame starts.
/// `Err(Some(why))`: the frame is not a whole IA frame; `Err(None)`: its
/// bytes cannot be read from `r`.
fn read_frame<R: Read + Seek>(
    r: &mut R,
    pos: u64,
    end: u64,
) -> Result<(FrameHeader, u64), Option<String>> {
    let short = || Some("runs past the end of the IAB element".to_string());
    let unreadable = || None;
    if pos.saturating_add(5) > end {
        return Err(short());
    }
    let p = read_at(r, pos, 5).ok_or_else(unreadable)?;
    if p[0] != 0x01 {
        return Err(Some(format!(
            "does not start with a Preamble (tag {:02x}h, not 01h)",
            p[0]
        )));
    }
    let preamble = u64::from(u32::from_be_bytes([p[1], p[2], p[3], p[4]]));
    let at = pos + 5 + preamble;
    if at.saturating_add(5) > end {
        return Err(short());
    }
    let n = HEADER_BYTES.min(end - at);
    let b = read_at(r, at, n).ok_or_else(unreadable)?;
    if b[0] != 0x02 {
        return Err(Some(format!(
            "has no IAFrame segment after its Preamble (tag {:02x}h, not 02h)",
            b[0]
        )));
    }
    let size = u64::from(u32::from_be_bytes([b[1], b[2], b[3], b[4]]));
    let next = at + 5 + size;
    if next > end {
        return Err(short());
    }
    // The IAFrame element, within its segment.
    let e = &b[5..5 + usize::try_from(size.min(n - 5)).unwrap_or(0)];
    let mut k = 0;
    let not_frame =
        || Some("holds no IAFrame element (ElementID 08h) in its IAFrame segment".to_string());
    if plex8(e, &mut k) != Some(0x08) {
        return Err(not_frame());
    }
    plex8(e, &mut k).ok_or_else(not_frame)?;
    let (version, codes) = match e.get(k..k + 2) {
        Some(&[v, c]) => (v, c),
        _ => return Err(not_frame()),
    };
    Ok((
        FrameHeader {
            version,
            sample_rate: codes >> 6,
            bit_depth: (codes >> 4) & 0x03,
            frame_rate: codes & 0x0f,
        },
        next,
    ))
}

/// The frame headers of the IAB element of the Track File `r` reads: the
/// first Generic Container element with the IAB element key, or the first
/// encrypted triplet whose Source Key is that key and whose plaintext can
/// be read (all of it plaintext, or `no_cipher`). `None` when there is no
/// such element, or an encrypted one that cannot be read (the
/// EncryptedEssenceNotChecked notice names it).
pub fn read_iab_frames<R: Read + Seek>(
    r: &mut R,
    no_cipher: bool,
    stop: impl FnMut() -> Option<String>,
) -> Option<IabFrames> {
    let mut found: Option<(u64, u64)> = None;
    let mut encrypted = false;
    let walked = crate::mxf::partitions::essence_elements_each(r, |_, item| {
        match item {
            EssenceItem::Element {
                key, value_at, len, ..
            } if is_iab_element_key(&key) => found = Some((value_at, len)),
            EssenceItem::Triplet(t) if is_iab_element_key(&t.source_key) => {
                let plain = no_cipher || t.plaintext_offset == t.source_length;
                if plain && t.source_value_len >= t.source_length.saturating_add(32) {
                    found = Some((t.source_value_at + 32, t.source_length));
                } else {
                    encrypted = true;
                }
            }
            _ => return true,
        }
        false
    });
    match (found, walked) {
        (Some((at, len)), _) => Some(read_frames(r, at, len, stop)),
        (None, _) if encrypted => None,
        (None, Err(why)) => Some(IabFrames {
            rest: Some(format!("no IAB element was found: {why}")),
            ..Default::default()
        }),
        (None, Ok(())) => None,
    }
}

/// Whether `key` is the IAB essence element key (ST 2067-201 §5.5),
/// ignoring the version byte and the cc and nn bytes.
fn is_iab_element_key(key: &[u8; 16]) -> bool {
    key[..7] == [0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01]
        && key[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x16]
        && key[14] == 0x0d
}

fn at(path: &Path, offset: u64) -> Location {
    let mut l = Location::new().with_file(path.to_path_buf());
    l.offset = Some(offset);
    l
}

/// §5.6 and §5.9 on the frame headers `f` of an IAB Track File whose
/// header metadata is `h`.
pub fn check_iab_frames(
    h: &TrackFileHeader,
    f: &IabFrames,
    path: &Path,
    spec_ed: St2067_201Edition,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let file = path.display();
    let ed = spec_ed.label();
    let v2026 = spec_ed == St2067_201Edition::V2026;
    let (constant, depth) = if v2026 {
        ("5.6.1", "5.6.2")
    } else {
        ("5.6", "5.6.1")
    };
    let push = |out: &mut Vec<ValidationIssue>,
                rule: &'static Rule<St2067_201Edition>,
                offset: u64,
                message: String,
                detail: String| {
        out.push(
            ValidationIssue::from_rule(rule, spec_ed, message)
                .with_detail(detail)
                .with_location(at(path, offset)),
        )
    };

    // §5.9: the descriptor against the first frame.
    let d = &h.descriptor;
    if let (Some((first_at, first)), true) = (f.first, d.name == "IABEssenceDescriptor") {
        if let Some((s, sr)) = d.value("SampleRate").and_then(|s| Some((s, rational(s)?))) {
            if !frame_rate(first.frame_rate).is_some_and(|r| same_rate(r, sr)) {
                push(
                    &mut out,
                    &st2067_201::SampleRateNotBitstreamFrameRate,
                    first_at,
                    format!(
                        "The IAB descriptor's sample rate is {s}, but the first frame of the \
                         bitstream is coded {}.",
                        describe_rate(first.frame_rate)
                    ),
                    format!(
                        "MXF {file}: IABEssenceDescriptor SampleRate {s}; the FrameRate code of \
                         the first IAFrame is {} ({}). ST 2067-201:{ed} §5.9 requires the \
                         Sample Rate to be the frame rate of the first FrameRate in the \
                         bitstream.",
                        first.frame_rate,
                        describe_rate(first.frame_rate)
                    ),
                );
            }
        }
        // Not compared when the item is not 48 or 96 kHz, which
        // AudioSamplingRateInvalid reports.
        if let Some((s, hz)) = d
            .value("AudioSampleRate")
            .and_then(|s| Some((s, rational(s)?)))
            .filter(|(_, r)| same_rate(*r, (48_000, 1)) || same_rate(*r, (96_000, 1)))
        {
            if !sample_rate(first.sample_rate).is_some_and(|b| same_rate((b, 1), hz)) {
                let coded = describe(
                    sample_rate(first.sample_rate).map(|v| v / 1000),
                    " kHz",
                    first.sample_rate,
                );
                push(
                    &mut out,
                    &st2067_201::AudioSamplingRateNotBitstream,
                    first_at,
                    format!(
                        "The IAB descriptor's audio sampling rate is {s}, but the first frame of \
                         the bitstream is coded {coded}."
                    ),
                    format!(
                        "MXF {file}: IABEssenceDescriptor AudioSampleRate {s}; the SampleRate \
                         code of the first IAFrame is {} ({coded}). ST 2067-201:{ed} §5.9 \
                         requires the Audio Sampling Rate to be the sampling frequency of the \
                         first SampleRate in the bitstream.",
                        first.sample_rate
                    ),
                );
            }
        }
        // Not compared when the item is not 24, which
        // QuantizationBitsInvalid reports.
        if let Some(q) = d
            .value("QuantizationBits")
            .and_then(|q| q.parse::<u64>().ok())
            .filter(|q| *q == 24)
        {
            if bit_depth(first.bit_depth) != Some(q) {
                let coded = describe(bit_depth(first.bit_depth), " bits", first.bit_depth);
                push(
                    &mut out,
                    &st2067_201::QuantizationBitsNotBitstream,
                    first_at,
                    format!(
                        "The IAB descriptor's quantization bits are {q}, but the first frame of \
                         the bitstream is coded {coded}."
                    ),
                    format!(
                        "MXF {file}: IABEssenceDescriptor QuantizationBits {q}; the BitDepth \
                         code of the first IAFrame is {} ({coded}). ST 2067-201:{ed} §5.9 \
                         requires Quantization Bits to be the bit depth of the first BitDepth \
                         in the bitstream.",
                        first.bit_depth
                    ),
                );
            }
        }
    }

    // §5.6 (2026: §5.6.1): constant in the Essence Container.
    if let (Some(b), Some((_, first))) = (&f.changed, f.first) {
        let what = |h: &FrameHeader| {
            format!(
                "{}, {}, {}",
                describe(
                    sample_rate(h.sample_rate).map(|v| v / 1000),
                    " kHz",
                    h.sample_rate
                ),
                describe(bit_depth(h.bit_depth), " bits", h.bit_depth),
                describe_rate(h.frame_rate)
            )
        };
        push(
            &mut out,
            &st2067_201::BitstreamCharacteristicsChange,
            b.at,
            format!(
                "The IAB bitstream changes its sample rate, bit depth or frame rate at frame {}.",
                b.frame + 1
            ),
            format!(
                "MXF {file}: the first IAFrame is coded {} (SampleRate {}, BitDepth {}, \
                 FrameRate {}); frame {} is coded {} (SampleRate {}, BitDepth {}, FrameRate \
                 {}). ST 2067-201:{ed} §{constant} requires BitDepth, FrameRate and SampleRate \
                 to stay constant in the Essence Container; the first frame that differs \
                 is named.",
                what(&first),
                first.sample_rate,
                first.bit_depth,
                first.frame_rate,
                b.frame + 1,
                what(&b.header),
                b.header.sample_rate,
                b.header.bit_depth,
                b.header.frame_rate,
            ),
        );
    }

    // §5.6.1 (2026: §5.6.2): 24 bits.
    if let Some(b) = &f.not_24 {
        let coded = describe(bit_depth(b.header.bit_depth), " bits", b.header.bit_depth);
        push(
            &mut out,
            &st2067_201::BitstreamBitDepthNot24,
            b.at,
            format!(
                "The IAB bitstream is coded {coded}, not 24 bits, in frame {}.",
                b.frame + 1
            ),
            format!(
                "MXF {file}: the BitDepth code of IAFrame {} is {} ({coded}). ST 2067-201:{ed} \
                 §{depth} requires the bit depth of the bitstream to be 24 bits (code 1); \
                 the first frame that is not is named.",
                b.frame + 1,
                b.header.bit_depth,
            ),
        );
    }

    // §5.3: a single bitstream, a run of whole IA frames.
    if let Some(b) = &f.broken {
        let message = if f.read == 0 && f.first.is_none() && b.why.starts_with("is not there") {
            "The IAB element holds no IA frame.".to_string()
        } else {
            format!("IA frame {} of the IAB bitstream {}.", b.frame + 1, b.why)
        };
        push(
            &mut out,
            &st2067_201::BitstreamFrameInvalid,
            b.at,
            message,
            format!(
                "MXF {file}: {} frame(s) read; frame {} {}. ST 2067-201:{ed} §5.3 requires the \
                 Essence Container to hold a single Immersive Audio Bitstream of ST 2098-2: a \
                 run of IA frames, each a Preamble (tag 01h) and an IAFrame segment (tag 02h) \
                 holding an IAFrame element, up to the end of the IAB element. The frames \
                 after it were not read.",
                f.read,
                b.frame + 1,
                b.why,
            ),
        );
    }
    out
}

/// §5.4 on the frames `f` of an IAB Track File whose header metadata is
/// `h`: an Edit Unit is one IA frame. As many frames as the Duration of
/// the Essence Track (when every frame was read), and each Index Entry of
/// `index` at the start of its frame. `kl` is the size of the key and
/// length of the IAB element; `None` for an encrypted element, whose
/// Index Entries point at encrypted triplets: then the entries are not
/// compared. A Stream Offset may count the key and length or not (ST 377-1
/// §11.1.4 does not, ST 2067-201:2026 §5.7.2 does; IndexStreamOffsetWithoutKL
/// checks that).
pub fn check_iab_edit_units(
    h: &TrackFileHeader,
    f: &IabFrames,
    index: Option<&IndexSummary>,
    kl: Option<u64>,
    path: &Path,
    spec_ed: St2067_201Edition,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let file = path.display();
    let ed = spec_ed.label();
    let first_at = f.first.map(|(a, _)| a);
    if let (true, Some(d)) = (f.complete(), h.duration) {
        if f.read != d {
            // The first frame past the Duration; else the Sequence.
            let past = usize::try_from(d)
                .ok()
                .and_then(|d| f.starts.get(d))
                .zip(first_at)
                .map(|(s, a)| a + s);
            let location = match (past, &h.segment_set) {
                (None, Some(set)) => Location::mxf_set(path, set.clone()),
                _ => {
                    let mut l = Location::new().with_file(path.to_path_buf());
                    l.offset = past.or(first_at);
                    l
                }
            };
            out.push(
                ValidationIssue::from_rule(
                    &st2067_201::EditUnitNotOneFrame,
                    spec_ed,
                    format!(
                        "The IAB bitstream holds {} frames, but the essence track lasts {d} edit \
                         units.",
                        f.read
                    ),
                )
                .with_detail(format!(
                    "MXF {file}: {} IA frames in the IAB element; the Sequence of the Essence \
                     Track has Duration {d}. ST 2067-201:{ed} §5.4 requires an Edit Unit to be \
                     one complete frame of the bitstream, so the two counts are equal.",
                    f.read
                ))
                .with_location(location),
            );
        }
    }
    if let (Some(index), Some(kl)) = (index, kl) {
        let off = index.offsets.iter().find_map(|&(unit, o)| {
            let k = usize::try_from(unit).ok()?;
            let s = *f.starts.get(k)?;
            (o != s && o != s.saturating_add(kl)).then_some((k, o, s))
        });
        if let Some((k, o, s)) = off {
            let mut location = Location::new().with_file(path.to_path_buf());
            location.offset = index.first_at;
            out.push(
                ValidationIssue::from_rule(
                    &st2067_201::EditUnitNotOneFrame,
                    spec_ed,
                    format!(
                        "The index of this IAB track file puts edit unit {} at byte {o}, where no \
                         IA frame starts.",
                        k + 1
                    ),
                )
                .with_detail(format!(
                    "MXF {file}: Stream Offset {o} for edit unit {} (numbered from 1); IA frame \
                     {} starts at byte {s} of the IAB element, {} counting its {kl}-byte key and \
                     length. ST 2067-201:{ed} §5.4 requires an Edit Unit to be one complete \
                     frame of the bitstream; the first Index Entry that marks no frame start \
                     is named.",
                    k + 1,
                    k + 1,
                    s.saturating_add(kl),
                ))
                .with_location(location),
            );
        }
    }
    out
}

/// §6.2.1 (2026: §6.2.2) on the first IA frame of each IAB Track File the
/// IAB Virtual Tracks of `cpl` play: `frames` has the path, where the
/// first frame starts and its header, of each Track File read. One finding per Virtual Track
/// (TrackId, across Segments) whose Track Files are coded another
/// SampleRate, BitDepth or FrameRate than its first. Within a Track File
/// they stay constant by §5.6, which BitstreamCharacteristicsChange
/// checks.
pub fn check_virtual_tracks(
    cpl: &crate::cpl::CompositionPlaylist,
    frames: &HashMap<crate::assetmap::ImfUuid, (PathBuf, u64, FrameHeader)>,
    spec_ed: St2067_201Edition,
) -> Vec<ValidationIssue> {
    let mut tracks: Vec<(String, Vec<crate::assetmap::ImfUuid>)> = Vec::new();
    for segment in &cpl.segment_list.segments {
        for seq in &segment.sequence_list.iab_sequences {
            let track = seq.track_id.to_string();
            let at = match tracks.iter().position(|(t, _)| *t == track) {
                Some(at) => at,
                None => {
                    tracks.push((track, Vec::new()));
                    tracks.len() - 1
                }
            };
            for r in &seq.resource_list.resources {
                if let Some(id) = r.track_file_id {
                    if frames.contains_key(&id) && !tracks[at].1.contains(&id) {
                        tracks[at].1.push(id);
                    }
                }
            }
        }
    }
    let ed = spec_ed.label();
    let clause = if spec_ed == St2067_201Edition::V2026 {
        "6.2.2"
    } else {
        "6.2.1"
    };
    let what = |h: &FrameHeader| {
        format!(
            "{}, {}, {}",
            describe(
                sample_rate(h.sample_rate).map(|v| v / 1000),
                " kHz",
                h.sample_rate
            ),
            describe(bit_depth(h.bit_depth), " bits", h.bit_depth),
            describe_rate(h.frame_rate)
        )
    };
    let mut out = Vec::new();
    for (track, ids) in tracks {
        let Some(first) = ids.first().map(|id| &frames[id]) else {
            continue;
        };
        let Some(odd) = ids
            .iter()
            .map(|id| &frames[id])
            .find(|(_, _, h)| !h.same_characteristics(&first.2))
        else {
            continue;
        };
        let name = |p: &PathBuf| {
            p.file_name().map_or_else(
                || p.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
        };
        let shown: Vec<String> = ids
            .iter()
            .map(|id| {
                let (p, _, h) = &frames[id];
                format!("{} ({})", name(p), what(h))
            })
            .collect();
        out.push(
            ValidationIssue::from_rule(
                &st2067_201::BitstreamNotHomogeneous,
                spec_ed,
                format!(
                    "The IAB bitstreams of one Virtual Track differ: '{}' is coded {}, '{}' {}.",
                    name(&first.0),
                    what(&first.2),
                    name(&odd.0),
                    what(&odd.2)
                ),
            )
            .with_detail(format!(
                "IAB Virtual Track {track}: the first IA frame of each of its Track Files: {}. \
                 ST 2067-201:{ed} §{clause} requires BitDepth, FrameRate and SampleRate of the \
                 bitstream to stay the same for all IAB Track Files of an IAB Virtual Track.",
                shown.join("; ")
            ))
            .with_location({
                let mut l = Location::new().with_cpl(cpl.id).with_file(odd.0.clone());
                l.offset = Some(odd.1);
                l
            }),
        );
    }
    out
}

/// The IabFramesNotChecked notice when frames of the IAB Track File at
/// `path` were not read ([`IabFrames::rest`]).
pub fn not_read_notice(f: &IabFrames, path: &Path) -> Option<ValidationIssue> {
    let why = f.rest.as_ref()?;
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let first_at = f.first.map(|(a, _)| a);
    let (message, detail) = if f.read == 0 {
        (
            format!("Skipped the IAB frame checks of '{name}': its first frame was not read."),
            format!(
                "The first IA frame of the Track File was not read: {why}. The ST 2067-201 rules \
                 on the frame headers (§5.6, §5.9) did not run on it, so the report is not fully \
                 validated."
            ),
        )
    } else {
        (
            format!("Skipped the IAB frame checks of some frames of '{name}'."),
            format!(
                "The IA frames of the Track File after the first {} were not read: {why}. The \
                 ST 2067-201 rules on the frame headers (§5.6) did not run on them, so the \
                 report is not fully validated.",
                f.read
            ),
        )
    };
    let mut location = Location::new().with_file(path.to_path_buf());
    location.offset = first_at;
    Some(
        ValidationIssue::from_rule(
            &imferno::IabFramesNotChecked,
            ImfernoEdition::Current,
            message,
        )
        .with_detail(detail)
        .with_suggestion(
            "Validate a local copy of the package with the imferno CLI, which reads every \
                 frame.",
        )
        .with_location(location),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const E19: St2067_201Edition = St2067_201Edition::V2019;
    const E21: St2067_201Edition = St2067_201Edition::V2021;
    const E26: St2067_201Edition = St2067_201Edition::V2026;
    const EDITIONS: [St2067_201Edition; 3] = [E19, E21, E26];

    /// One IABitstream frame: a Preamble of `preamble` bytes and an
    /// IAFrame coded `codes` (SampleRate, BitDepth, FrameRate).
    fn frame(preamble: usize, (sr, bd, fr): (u8, u8, u8)) -> Vec<u8> {
        let element = [0x08, 4, 0x01, sr << 6 | bd << 4 | fr, 0x00, 0x00];
        let mut f = vec![0x01];
        f.extend((preamble as u32).to_be_bytes());
        f.extend(vec![0xaa; preamble]);
        f.push(0x02);
        f.extend((element.len() as u32).to_be_bytes());
        f.extend(element);
        f
    }

    const OK: (u8, u8, u8) = (0, 1, 0);

    fn walk(bytes: &[u8]) -> IabFrames {
        read_frames(&mut Cursor::new(bytes), 0, bytes.len() as u64, || None)
    }

    fn header(rate: &str, hz: &str, bits: &str) -> TrackFileHeader {
        let x = format!(
            r#"<r1:Preface><r2:ContentStorageObject><r1:ContentStorage><r2:Packages>
          <r1:SourcePackage><r2:PackageTracks><r1:TimelineTrack><r2:TrackID>2</r2:TrackID>
            <r2:EditRate>24/1</r2:EditRate></r1:TimelineTrack></r2:PackageTracks>
          <r2:EssenceDescription><r1:IABEssenceDescriptor>
            <r2:LinkedTrackID>2</r2:LinkedTrackID><r2:SampleRate>{rate}</r2:SampleRate>
            <r2:AudioSampleRate>{hz}</r2:AudioSampleRate>
            <r2:QuantizationBits>{bits}</r2:QuantizationBits>
          </r1:IABEssenceDescriptor></r2:EssenceDescription></r1:SourcePackage>
        </r2:Packages></r1:ContentStorage></r2:ContentStorageObject></r1:Preface>"#
        );
        crate::mxf::sadm_track_file::read_header(&x).unwrap()
    }

    fn codes(issues: &[ValidationIssue]) -> Vec<&str> {
        issues.iter().map(|i| i.code.as_str()).collect()
    }

    fn check(
        frames: &[(u8, u8, u8)],
        h: &TrackFileHeader,
        ed: St2067_201Edition,
    ) -> Vec<ValidationIssue> {
        let bytes: Vec<u8> = frames.iter().flat_map(|c| frame(0, *c)).collect();
        check_iab_frames(h, &walk(&bytes), Path::new("/iab.mxf"), ed)
    }

    fn ok_header() -> TrackFileHeader {
        header("24/1", "48000/1", "24")
    }

    #[test]
    fn plex8_widens_on_the_escape_code() {
        let mut i = 0;
        assert_eq!(plex8(&[0x08], &mut i), Some(8));
        let mut i = 0;
        assert_eq!(plex8(&[0xff, 0x00, 0xff], &mut i), Some(0xff));
        assert_eq!(i, 3);
        let mut i = 0;
        assert_eq!(
            plex8(&[0xff, 0xff, 0xff, 0x12, 0x34, 0x56, 0x78], &mut i),
            Some(0x1234_5678)
        );
        let mut i = 0;
        assert_eq!(plex8(&[0xff, 0x00], &mut i), None);
    }

    #[test]
    fn the_frames_are_walked_by_their_lengths() {
        let mut bytes = frame(0, OK);
        bytes.extend(frame(7, OK));
        bytes.extend(frame(3, (1, 0, 2)));
        let f = walk(&bytes);
        assert_eq!(f.read, 3);
        assert_eq!(f.rest, None);
        assert_eq!(
            f.first,
            Some((
                0,
                FrameHeader {
                    version: 1,
                    sample_rate: 0,
                    bit_depth: 1,
                    frame_rate: 0
                }
            ))
        );
        let changed = f.changed.unwrap();
        assert_eq!((changed.frame, changed.count), (2, 1));
        assert_eq!(changed.at, (frame(0, OK).len() + frame(7, OK).len()) as u64);
        assert_eq!(f.not_24.unwrap().frame, 2);
    }

    #[test]
    fn a_frame_that_cannot_be_read_ends_the_walk() {
        let mut bytes = frame(0, OK);
        bytes.extend(frame(0, OK));
        bytes.push(0x01);
        let f = walk(&bytes);
        assert_eq!(f.read, 2);
        let b = f.broken.as_ref().unwrap();
        assert_eq!((b.frame, b.at), (2, 2 * frame(0, OK).len() as u64));
        assert_eq!(b.why, "runs past the end of the IAB element");
        assert_eq!(f.rest, None);
        assert!(!f.complete());
        assert_eq!(f.starts, [0, frame(0, OK).len() as u64]);
        // A wrong Preamble tag, IAFrame tag and ElementID.
        for (i, b) in [(0usize, 0x03u8), (5, 0x03), (10, 0x10)] {
            let mut bytes = frame(0, OK);
            bytes[i] = b;
            let f = walk(&bytes);
            assert_eq!((f.read, f.first), (0, None));
            assert!(f.broken.is_some());
        }
        // A length past the end of the element.
        let mut bytes = frame(0, OK);
        bytes[9] = 0x40;
        assert_eq!(walk(&bytes).read, 0);
        // No frame at all.
        assert_eq!(walk(&[]).broken.unwrap().frame, 0);
        assert!(walk(&frame(0, OK)).complete());
    }

    #[test]
    fn stop_ends_the_walk_after_the_first_frame() {
        let bytes: Vec<u8> = (0..3).flat_map(|_| frame(0, OK)).collect();
        let f = read_frames(&mut Cursor::new(&bytes), 0, bytes.len() as u64, || {
            Some("limits".into())
        });
        assert_eq!((f.read, f.rest.as_deref()), (1, Some("limits")));
        let n = not_read_notice(&f, Path::new("/iab.mxf")).unwrap();
        assert_eq!(n.code, "IMFERNO:Mxf/IabFramesNotChecked");
        assert!(not_read_notice(&walk(&bytes), Path::new("/iab.mxf")).is_none());
        let unread = IabFrames {
            rest: Some("no IAB element was found".into()),
            ..Default::default()
        };
        assert!(not_read_notice(&unread, Path::new("/iab.mxf"))
            .unwrap()
            .message
            .contains("first frame"));
        // A broken frame is a finding, not a notice.
        assert!(not_read_notice(&walk(&[]), Path::new("/iab.mxf")).is_none());
    }

    #[test]
    fn conformant_frames_pass_in_every_edition() {
        for ed in EDITIONS {
            assert!(check(&[OK, OK, OK], &ok_header(), ed).is_empty(), "{ed:?}");
            let h = header("24000/1001", "96000/1", "24");
            assert!(check(&[(1, 1, 9), (1, 1, 9)], &h, ed).is_empty(), "{ed:?}");
        }
    }

    #[test]
    fn the_descriptor_is_compared_with_the_first_frame() {
        let expect = [
            (
                E19,
                [
                    "ST2067-201:2019:5.9/SampleRateNotBitstreamFrameRate",
                    "ST2067-201:2019:5.9/AudioSamplingRateNotBitstream",
                    "ST2067-201:2019:5.9/QuantizationBitsNotBitstream",
                ],
            ),
            (
                E21,
                [
                    "ST2067-201:2021:5.9/SampleRateNotBitstreamFrameRate",
                    "ST2067-201:2021:5.9/AudioSamplingRateNotBitstream",
                    "ST2067-201:2021:5.9/QuantizationBitsNotBitstream",
                ],
            ),
            (
                E26,
                [
                    "ST2067-201:2026:5.9/SampleRateNotBitstreamFrameRate",
                    "ST2067-201:2026:5.9/AudioSamplingRateNotBitstream",
                    "ST2067-201:2026:5.9/QuantizationBitsNotBitstream",
                ],
            ),
        ];
        for (ed, [rate, hz, bits]) in expect {
            assert_eq!(
                codes(&check(&[(0, 1, 1)], &ok_header(), ed)),
                [rate],
                "{ed:?}"
            );
            assert_eq!(
                codes(&check(&[(1, 1, 0)], &ok_header(), ed)),
                [hz],
                "{ed:?}"
            );
            // A bit depth of 16 also breaks the 24 bits of §5.6.1.
            let found = check(&[(0, 0, 0)], &ok_header(), ed);
            assert_eq!(codes(&found)[0], bits, "{ed:?}");
            // Only the first frame counts for §5.9.
            let found = check(&[OK, (1, 1, 1)], &ok_header(), ed);
            assert!(!found.iter().any(|i| i.code.contains("5.9/")), "{ed:?}");
            // A reserved code corresponds to no value.
            assert_eq!(
                codes(&check(&[(0, 1, 0x0a)], &ok_header(), ed)),
                [rate],
                "{ed:?}"
            );
        }
    }

    /// ST 2067-201:2019 cites ST 2098-2 §9.3.2–9.3.4 for the codes, which
    /// ST 2067-201:2021 corrects to §10.2.2–10.2.4: read so, an Error in
    /// every edition.
    #[test]
    fn the_comparisons_are_errors_in_every_edition() {
        use crate::diagnostics::Severity::Error;
        for ed in [E19, E21, E26] {
            let found = check(&[(1, 1, 1)], &ok_header(), ed);
            assert_eq!(found.len(), 2, "{ed:?}");
            assert!(found.iter().all(|i| i.severity == Error), "{ed:?}");
        }
    }

    #[test]
    fn descriptor_values_other_rules_report_are_not_compared() {
        for ed in EDITIONS {
            let h = header("24/1", "44100/1", "16");
            assert!(check(&[OK], &h, ed).is_empty(), "{ed:?}");
        }
    }

    #[test]
    fn the_characteristics_stay_constant() {
        let expect = [
            (E19, "ST2067-201:2019:5.6/BitstreamCharacteristicsChange"),
            (E21, "ST2067-201:2021:5.6/BitstreamCharacteristicsChange"),
            (E26, "ST2067-201:2026:5.6.1/BitstreamCharacteristicsChange"),
        ];
        for (ed, code) in expect {
            for later in [(1, 1, 0), (0, 1, 1)] {
                let found = check(&[OK, OK, later, later, OK], &ok_header(), ed);
                assert_eq!(codes(&found), [code], "{ed:?}");
                assert!(found[0].message.ends_with("at frame 3."));
                let at = 2 * frame(0, OK).len() as u64;
                assert_eq!(found[0].location.offset, Some(at));
            }
        }
    }

    #[test]
    fn the_bit_depth_is_24_bits() {
        let expect = [
            (E19, "ST2067-201:2019:5.6.1/BitstreamBitDepthNot24"),
            (E21, "ST2067-201:2021:5.6.1/BitstreamBitDepthNot24"),
            (E26, "ST2067-201:2026:5.6.2/BitstreamBitDepthNot24"),
        ];
        for (ed, code) in expect {
            // In every frame: the descriptor's 24 is not the first frame's
            // 16 either.
            let found = check(&[(0, 0, 0); 3], &ok_header(), ed);
            assert_eq!(found.len(), 2, "{ed:?}");
            assert_eq!(found[1].code, code, "{ed:?}");
            assert!(found[1].message.ends_with("in frame 1."));
            // A reserved code is not 24 bits.
            let found = check(&[(0, 3, 0)], &header("24/1", "48000/1", "16"), ed);
            assert_eq!(codes(&found), [code], "{ed:?}");
        }
    }

    fn codes_of(issues: &[ValidationIssue]) -> Vec<String> {
        issues.iter().map(|i| i.code.clone()).collect()
    }

    /// §5.3: the element is a run of whole IA frames.
    #[test]
    fn the_element_is_a_run_of_whole_frames() {
        let expect = [
            (E19, "ST2067-201:2019:5.3/BitstreamFrameInvalid"),
            (E21, "ST2067-201:2021:5.3/BitstreamFrameInvalid"),
            (E26, "ST2067-201:2026:5.3/BitstreamFrameInvalid"),
        ];
        let whole: Vec<u8> = (0..3).flat_map(|_| frame(0, OK)).collect();
        for (ed, code) in expect {
            let run =
                |b: &[u8]| check_iab_frames(&ok_header(), &walk(b), Path::new("/iab.mxf"), ed);
            assert!(run(&whole).is_empty(), "{ed:?}");
            // Bytes after the last frame.
            let mut trailing = whole.clone();
            trailing.extend([0x00, 0xff, 0, 0, 0, 0]);
            let found = run(&trailing);
            assert_eq!(codes_of(&found), [code], "{ed:?}");
            assert_eq!(
                found[0].message,
                "IA frame 4 of the IAB bitstream does not start with a Preamble (tag 00h, not 01h)."
            );
            assert_eq!(found[0].severity, crate::diagnostics::Severity::Error);
            // A frame cut short.
            let found = run(&whole[..whole.len() - 1]);
            assert_eq!(codes_of(&found), [code], "{ed:?}");
            assert!(found[0]
                .message
                .ends_with("runs past the end of the IAB element."));
            // No frame at all.
            let found = run(&[]);
            assert_eq!(codes_of(&found), [code], "{ed:?}");
            assert_eq!(found[0].message, "The IAB element holds no IA frame.");
        }
    }

    fn with_duration(d: u64) -> TrackFileHeader {
        TrackFileHeader {
            duration: Some(d),
            ..ok_header()
        }
    }

    fn index_of(offsets: &[u64]) -> IndexSummary {
        IndexSummary {
            offsets: offsets
                .iter()
                .enumerate()
                .map(|(i, o)| (i as i64, *o))
                .collect(),
            first_at: Some(7),
            ..Default::default()
        }
    }

    /// §5.4: an Edit Unit is one IA frame.
    #[test]
    fn an_edit_unit_is_one_frame() {
        use crate::diagnostics::Severity::Error;
        let expect = [
            (E19, "ST2067-201:2019:5.4/EditUnitNotOneFrame", Error),
            (E21, "ST2067-201:2021:5.4/EditUnitNotOneFrame", Error),
            (E26, "ST2067-201:2026:5.4/EditUnitNotOneFrame", Error),
        ];
        let n = frame(0, OK).len() as u64;
        let bytes: Vec<u8> = (0..3).flat_map(|_| frame(0, OK)).collect();
        let f = walk(&bytes);
        let p = Path::new("/iab.mxf");
        for (ed, code, severity) in expect {
            let run = |d: u64, i: Option<&IndexSummary>, kl| {
                check_iab_edit_units(&with_duration(d), &f, i, kl, p, ed)
            };
            // Offsets with or without the key and length.
            assert!(run(3, Some(&index_of(&[0, n, 2 * n])), Some(24)).is_empty());
            assert!(run(3, Some(&index_of(&[24, n + 24, 2 * n + 24])), Some(24)).is_empty());
            // A frame more than the Duration.
            let found = run(2, None, Some(24));
            assert_eq!(codes_of(&found), [code], "{ed:?}");
            assert_eq!(found[0].severity, severity);
            assert_eq!(
                found[0].message,
                "The IAB bitstream holds 3 frames, but the essence track lasts 2 edit units."
            );
            // An entry inside a frame.
            let found = run(3, Some(&index_of(&[0, n + 3, 2 * n])), Some(24));
            assert_eq!(codes_of(&found), [code], "{ed:?}");
            assert_eq!(
                found[0].message,
                format!(
                    "The index of this IAB track file puts edit unit 2 at byte {}, where no IA \
                     frame starts.",
                    n + 3
                )
            );
            assert_eq!(found[0].location.offset, Some(7));
            // Encrypted (no key and length given): entries not compared.
            assert!(run(3, Some(&index_of(&[0, n + 3, 2 * n])), None).is_empty());
            // Frames not all read: not counted; entries past them not
            // compared.
            let mut cut = f.clone();
            cut.rest = Some("limits".into());
            cut.starts.truncate(1);
            assert!(check_iab_edit_units(
                &with_duration(2),
                &cut,
                Some(&index_of(&[0, n + 3])),
                Some(24),
                p,
                ed
            )
            .is_empty());
        }
    }

    fn cpl_with_iab_track(files: &[&str]) -> crate::cpl::CompositionPlaylist {
        let resources: String = files
            .iter()
            .enumerate()
            .map(|(i, id)| {
                format!(
                    r#"<Resource xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:type="TrackFileResourceType">
                    <Id>urn:uuid:00000000-0000-4000-8000-0000000001{i:02}</Id>
                    <EditRate>24 1</EditRate><IntrinsicDuration>2</IntrinsicDuration>
                    <TrackFileId>urn:uuid:{id}</TrackFileId></Resource>"#
                )
            })
            .collect();
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2016">
  <Id>urn:uuid:00000000-0000-4000-8000-000000000001</Id>
  <IssueDate>2026-06-13T12:00:00Z</IssueDate>
  <ContentTitle>t</ContentTitle>
  <EditRate>24 1</EditRate>
  <SegmentList><Segment><Id>urn:uuid:00000000-0000-4000-8000-000000000002</Id>
    <SequenceList><cc:IABSequence xmlns:cc="http://www.smpte-ra.org/ns/2067-201/2019">
      <Id>urn:uuid:00000000-0000-4000-8000-000000000003</Id>
      <TrackId>urn:uuid:00000000-0000-4000-8000-000000000004</TrackId>
      <ResourceList>{resources}</ResourceList>
    </cc:IABSequence></SequenceList>
  </Segment></SegmentList>
</CompositionPlaylist>"#
        );
        crate::cpl::parse_cpl(&xml).expect("CPL should parse")
    }

    /// §6.2.1 (2026: §6.2.2): the same codes across the Track Files of an
    /// IAB Virtual Track.
    #[test]
    fn the_track_files_of_a_virtual_track_are_coded_alike() {
        use crate::assetmap::ImfUuid;
        let a = "00000000-0000-4000-8000-00000000000a";
        let b = "00000000-0000-4000-8000-00000000000b";
        let cpl = cpl_with_iab_track(&[a, b, a]);
        let h = |sr, bd, fr| FrameHeader {
            version: 1,
            sample_rate: sr,
            bit_depth: bd,
            frame_rate: fr,
        };
        let id = |s: &str| ImfUuid::parse(s).unwrap();
        let frames = |second: FrameHeader| {
            HashMap::from([
                (id(a), (PathBuf::from("/a.mxf"), 0, h(0, 1, 0))),
                (id(b), (PathBuf::from("/b.mxf"), 9, second)),
            ])
        };
        let expect = [
            (E19, "ST2067-201:2019:6.2.1/BitstreamNotHomogeneous"),
            (E21, "ST2067-201:2021:6.2.1/BitstreamNotHomogeneous"),
            (E26, "ST2067-201:2026:6.2.2/BitstreamNotHomogeneous"),
        ];
        for (ed, code) in expect {
            assert!(check_virtual_tracks(&cpl, &frames(h(0, 1, 0)), ed).is_empty());
            // The Version is not compared.
            let v2 = FrameHeader {
                version: 2,
                ..h(0, 1, 0)
            };
            assert!(check_virtual_tracks(&cpl, &frames(v2), ed).is_empty());
            for other in [h(1, 1, 0), h(0, 0, 0), h(0, 1, 1)] {
                let found = check_virtual_tracks(&cpl, &frames(other), ed);
                assert_eq!(codes_of(&found), [code], "{ed:?}");
                assert_eq!(found[0].location.file.as_deref(), Some(Path::new("/b.mxf")));
                assert_eq!(found[0].location.offset, Some(9));
            }
            let found = check_virtual_tracks(&cpl, &frames(h(1, 1, 0)), ed);
            assert_eq!(
                found[0].message,
                "The IAB bitstreams of one Virtual Track differ: 'a.mxf' is coded 48 kHz, 24 \
                 bits, 24 fps, 'b.mxf' 96 kHz, 24 bits, 24 fps."
            );
            // A Track File not read is left out.
            let only_a = HashMap::from([(id(a), (PathBuf::from("/a.mxf"), 0, h(0, 1, 0)))]);
            assert!(check_virtual_tracks(&cpl, &only_a, ed).is_empty());
        }
    }
}
