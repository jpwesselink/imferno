//! The IA frame headers of an IAB Track File (ST 2067-201), read from the
//! Immersive Audio Bitstream (ST 2098-2) without decoding the audio.
//!
//! The bitstream is a run of IABitstream frames (ST 2098-2 §7): a Preamble
//! (tag 01h, a 32-bit length, its value) and an IAFrame segment (tag 02h, a
//! 32-bit length, the IAFrame element). The IAFrame element (§9.1) starts
//! with its ElementID (08h) and ElementSize, both Plex(8), then Version (8
//! bits), SampleRate (2), BitDepth (2), FrameRate (4), MaxRendered and
//! SubElementCount (Plex(8) each), then its sub-elements. Of each
//! sub-element its ElementID and ElementSize are read (§10.1 Table 14);
//! audio data is skipped by its size, and the fields of a BedDefinition
//! (§9.2 Table 6) and ObjectDefinition (§9.4 Table 8) are parsed bit by
//! bit, up to the elements they nest, which are walked the same way.
//! ST 2098-2:2019 and :2022 agree on all of these. The frames are walked
//! by their lengths.
//!
//! The rules on them:
//! - **§5.6** (2026: §5.6.1) — BitDepth, FrameRate and SampleRate stay
//!   constant in the Essence Container.
//! - **§5.6.1** (2026: §5.6.2) — the bit depth is 24 bits.
//! - **§5.9** — Sample Rate, Audio Sampling Rate and Quantization Bits of
//!   the IAB Essence Descriptor correspond to the first FrameRate,
//!   SampleRate and BitDepth of the bitstream.
//! - **§5.6.1** (2026: §5.6.2) — all AudioData elements are AudioDataPCM:
//!   no AudioDataDLC.
//! - **§5.6.2.1** (2026: §5.6.3.2) — every IAFrame has the same number of
//!   BedDefinitions, matched one to one by MetaID.
//! - **§5.6.2.1** (2026: §5.6.3.2) — BedDefinitions with one MetaID
//!   agree on their fields (2026: also the audio description), and no
//!   element is nested in a BedDefinition or ObjectDefinition.
//! - **§5.6.2.2** (2026: §5.6.3.3) — no BedRemap.
//! - **§5.6.2.3** (2026: §5.6.3.4) — a conditional bed or object only
//!   with UseCase Always Use: an Error for another code ST 2098-2 Table 1
//!   lists, a Warning for a code it does not list (a decoder ignores it).
//! - **2026 §5.6.3.5** — ObjectDefinitions with one MetaID agree on their
//!   conditional flag, use case and audio description.
//! - **2026 §5.8.2** — the IABMaxObjectCount item, when present, is the
//!   most ObjectDefinitions in any IAFrame.
//! - **2026 §5.10.2, Annex E.1** — an IAB Channel SubDescriptor for each
//!   channel of each BedDefinition, repeating its metadata.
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

/// The BedDefinitions of the frames that break a rule on them: the first
/// such frame (numbered from 0), where it starts, the MetaIDs of its
/// BedDefinitions in order, and how many frames read break the rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beds {
    pub frame: u64,
    pub at: u64,
    pub meta_ids: Vec<u32>,
    pub count: u64,
}

/// The ObjectDefinitions of a frame: which frame (from 0), where it
/// starts, and how many it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Objects {
    pub frame: u64,
    pub at: u64,
    pub count: u64,
}

/// The ElementIDs of ST 2098-2 §10.1.1 Table 14 (:2019 and :2022 alike)
/// that are read.
pub mod element_id {
    pub const IA_FRAME: u32 = 0x08;
    pub const BED_DEFINITION: u32 = 0x10;
    pub const BED_REMAP: u32 = 0x20;
    pub const OBJECT_DEFINITION: u32 = 0x40;
    pub const OBJECT_ZONE_DEFINITION19: u32 = 0x80;
    pub const AUDIO_DATA_DLC: u32 = 0x200;
    pub const AUDIO_DATA_PCM: u32 = 0x400;
}

/// What the sub-elements of one IAFrame hold: its children, and of its
/// BedDefinitions and ObjectDefinitions the fields and what they nest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubElements {
    /// The MetaIDs of the BedDefinitions, in order.
    pub beds: Vec<u32>,
    pub objects: u64,
    /// Of those, how many were counted but not read: the frame's
    /// FrameRate code is reserved, so their pan sub-blocks cannot be
    /// counted (ST 2098-2 §10.5.3 Table 23).
    pub objects_not_read: u64,
    pub pcm: u64,
    pub dlc: u64,
    /// The fields of the BedDefinitions, in order.
    pub bed_fields: Vec<Definition>,
    /// The fields of the ObjectDefinitions, in order.
    pub object_fields: Vec<Definition>,
    /// What the BedDefinitions and ObjectDefinitions nest.
    pub nested: Nested,
}

/// The fields of a BedDefinition or ObjectDefinition (ST 2098-2:2019 and
/// :2022 §9.2 Table 6, §9.4 Table 8) that ST 2067-201 constrains.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Definition {
    pub meta_id: u32,
    /// ConditionalBed (ConditionalObject) 1: the BedUseCase
    /// (ObjectUseCase); `None` for 0.
    pub use_case: Option<u8>,
    /// The ChannelIDs, in order (a BedDefinition; none for an object).
    pub channels: Vec<u32>,
    pub audio_description: u8,
    /// AudioDescriptionText, without its NUL (when AudioDescription has
    /// bit 80h set).
    pub audio_description_text: Option<Vec<u8>>,
}

impl Definition {
    /// Whether ConditionalBed, BedUseCase, ChannelCount and ChannelID are
    /// those of `o` (ST 2067-201 §5.6.2.1, 2026 §5.6.3.2).
    fn same_bed(&self, o: &Definition) -> bool {
        (self.use_case, &self.channels) == (o.use_case, &o.channels)
    }

    /// Whether AudioDescription and AudioDescriptionText are those of `o`.
    fn same_description(&self, o: &Definition) -> bool {
        (self.audio_description, &self.audio_description_text)
            == (o.audio_description, &o.audio_description_text)
    }
}

/// The first element nested in a BedDefinition or ObjectDefinition of an
/// IAFrame (or put where ST 2098-2 does not allow it) that breaks each
/// rule, described ("a BedRemap in the BedDefinition with MetaID 1").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Nested {
    /// A BedRemap element, at any depth.
    pub remap: Option<String>,
    /// A child that every reading of the child-element ban forbids: a
    /// BedDefinition in a BedDefinition (an ObjectDefinition in an
    /// ObjectDefinition) that is not conditional or whose UseCase is a
    /// listed code other than Always Use, or an ObjectZoneDefinition19.
    pub child_used: Option<String>,
    /// A child that one reading allows: a conditional BedDefinition or
    /// ObjectDefinition child with UseCase Always Use or with a UseCase
    /// Table 1 does not list, or a child of a kind ST 2098-2 does not
    /// allow there; a decoder ignores the last two.
    pub child_present: Option<String>,
    /// A conditional BedDefinition or ObjectDefinition, at any depth,
    /// whose UseCase is a code Table 1 lists other than Always Use (FFh).
    pub conditional: Option<String>,
    /// A conditional BedDefinition or ObjectDefinition, at any depth,
    /// whose UseCase is a code Table 1 does not list.
    pub conditional_unlisted: Option<String>,
}

impl Nested {
    fn note(slot: &mut Option<String>, what: impl FnOnce() -> String) {
        if slot.is_none() {
            *slot = Some(what());
        }
    }
}

/// UseCase Always Use (ST 2098-2 §5.3 Table 1).
pub const ALWAYS_USE: u8 = 0xff;

/// Whether ST 2098-2 §5.3 Table 1 lists the UseCase code `u` (:2019 and
/// :2022 alike): 01h to 06h and 30h to 32h, each for a Soundfield
/// Configuration, and FFh, Always Use. The other codes are reserved (07h
/// to 2Fh for D-Cinema); a decoder ignores them (§10.3.3, §10.5.2), so an
/// element with one is never activated.
pub fn use_case_listed(u: u8) -> bool {
    matches!(u, 0x01..=0x06 | 0x30..=0x32 | ALWAYS_USE)
}

/// Notes the conditional definition `what` with UseCase `u` (not Always
/// Use) in `conditional` or, for a code Table 1 does not list, in
/// `conditional_unlisted`.
fn note_conditional(out: &mut Nested, u: u8, what: impl FnOnce() -> String) {
    if use_case_listed(u) {
        Nested::note(&mut out.conditional, what);
    } else {
        Nested::note(&mut out.conditional_unlisted, what);
    }
}

/// The most levels of elements nested in a definition that are read: the
/// first level already breaks the child-element ban, so a deeper one only
/// adds BedRemaps and conditional elements to what is reported.
const MAX_DEPTH: u32 = 8;

/// The number of pan sub-blocks of an ObjectDefinition at a FrameRate
/// code (ST 2098-2 §10.5.3 Table 23); `None` for a reserved code.
pub fn pan_sub_blocks(frame_rate: u8) -> Option<u32> {
    match frame_rate {
        0 | 1 | 2 | 9 => Some(8),
        3..=5 => Some(4),
        6..=8 => Some(2),
        _ => None,
    }
}

/// Reads bits most significant first (ST 2098-2 §5.1).
struct Bits<'a> {
    b: &'a [u8],
    /// The next bit.
    p: usize,
}

impl<'a> Bits<'a> {
    fn new(b: &'a [u8]) -> Self {
        Bits { b, p: 0 }
    }

    /// The next `n` bits (at most 32); `None` past the end.
    fn u(&mut self, n: u32) -> Option<u32> {
        let mut v = 0u64;
        for _ in 0..n {
            let byte = *self.b.get(self.p >> 3)?;
            v = v << 1 | u64::from((byte >> (7 - (self.p & 7))) & 1);
            self.p += 1;
        }
        u32::try_from(v).ok()
    }

    /// Plex(n) (§5.2): an `n`-bit field, widened by an all-ones escape
    /// code to twice as many bits, up to 32.
    fn plex(&mut self, mut n: u32) -> Option<u32> {
        loop {
            let v = self.u(n)?;
            let ones = if n >= 32 { u32::MAX } else { (1 << n) - 1 };
            if v != ones {
                return Some(v);
            }
            if n >= 32 {
                return None;
            }
            n *= 2;
        }
    }

    /// AlignBits: on to the next byte.
    fn align(&mut self) {
        self.p = self.p.div_ceil(8) * 8;
    }

    /// The byte the next bit is in (after [`Bits::align`]: the next byte).
    fn byte(&self) -> usize {
        self.p / 8
    }

    /// AudioDescription, and AudioDescriptionText when its bit 80h is set
    /// (§9.2 Table 6, §9.4 Table 8; byte-aligned).
    fn description(&mut self) -> Option<(u8, Option<Vec<u8>>)> {
        let ad = u8::try_from(self.u(8)?).ok()?;
        if ad & 0x80 == 0 {
            return Some((ad, None));
        }
        let mut text = Vec::new();
        loop {
            match u8::try_from(self.u(8)?).ok()? {
                0 => return Some((ad, Some(text))),
                c => text.push(c),
            }
        }
    }
}

/// The fields of the BedDefinition whose value (after its ElementSize) is
/// `v` (ST 2098-2 §9.2 Table 6), where its sub-elements start in `v`, and
/// its SubElementCount. `None` when the fields run past `v`.
fn parse_bed(v: &[u8]) -> Option<(Definition, usize, u32)> {
    let mut b = Bits::new(v);
    let meta_id = b.plex(8)?;
    let use_case = match b.u(1)? {
        1 => Some(u8::try_from(b.u(8)?).ok()?),
        _ => None,
    };
    let count = b.plex(4)?;
    let mut channels = Vec::new();
    for _ in 0..count {
        channels.push(b.plex(4)?);
        // AudioDataID, ChannelGainPrefix and ChannelGain.
        b.plex(8)?;
        if b.u(2)? > 1 {
            b.u(10)?;
        }
        // ChannelDecorInfoExists, Reserved, ChannelDecorCoefPrefix and
        // ChannelDecorCoef.
        if b.u(1)? == 1 {
            b.u(4)?;
            if b.u(2)? > 1 {
                b.u(8)?;
            }
        }
    }
    // Reserved (180h), AlignBits.
    b.u(10)?;
    b.align();
    let (audio_description, audio_description_text) = b.description()?;
    let sub_elements = b.plex(8)?;
    let d = Definition {
        meta_id,
        use_case,
        channels,
        audio_description,
        audio_description_text,
    };
    Some((d, b.byte(), sub_elements))
}

/// The fields of the ObjectDefinition whose value is `v` (ST 2098-2 §9.4
/// Table 8), in a frame of `sub_blocks` pan sub-blocks, where its
/// sub-elements start in `v`, and its SubElementCount. `None` when the
/// fields run past `v`.
fn parse_object(v: &[u8], sub_blocks: u32) -> Option<(Definition, usize, u32)> {
    let mut b = Bits::new(v);
    let meta_id = b.plex(8)?;
    // AudioDataID.
    b.plex(8)?;
    let use_case = match b.u(1)? {
        // Reserved (1), ObjectUseCase.
        1 => {
            b.u(1)?;
            Some(u8::try_from(b.u(8)?).ok()?)
        }
        _ => None,
    };
    // Reserved (0).
    b.u(1)?;
    for sb in 0..sub_blocks {
        // PanInfoExists: implied for the first sub-block.
        if sb > 0 && b.u(1)? == 0 {
            continue;
        }
        // ObjectGainPrefix, ObjectGain.
        if b.u(2)? > 1 {
            b.u(10)?;
        }
        // Reserved (001b), ObjectPosX, ObjectPosY, ObjectPosZ.
        b.u(3)?;
        b.u(16)?;
        b.u(16)?;
        b.u(16)?;
        // ObjectSnap, ObjectSnapTolExists, ObjectSnapTolerance, Res2.
        if b.u(1)? == 1 {
            if b.u(1)? == 1 {
                b.u(12)?;
            }
            b.u(1)?;
        }
        // ObjectZoneControl: nine ZoneGainPrefix and ZoneGain (Table 24).
        if b.u(1)? == 1 {
            for _ in 0..9 {
                if b.u(2)? > 1 {
                    b.u(10)?;
                }
            }
        }
        // ObjectSpreadMode (Table 26) and its spread.
        match b.u(2)? {
            0 => b.u(8)?,
            1 => 0,
            2 => b.u(12)?,
            _ => {
                b.u(12)?;
                b.u(12)?;
                b.u(12)?
            }
        };
        // Reserved (0), ObjectDecorCoefPrefix, ObjectDecorCoef.
        b.u(4)?;
        if b.u(2)? > 1 {
            b.u(8)?;
        }
    }
    b.align();
    let (audio_description, audio_description_text) = b.description()?;
    let sub_elements = b.plex(8)?;
    let d = Definition {
        meta_id,
        use_case,
        channels: Vec::new(),
        audio_description,
        audio_description_text,
    };
    Some((d, b.byte(), sub_elements))
}

/// "BedDefinition" or "ObjectDefinition".
fn definition_name(id: u32) -> &'static str {
    if id == element_id::BED_DEFINITION {
        "BedDefinition"
    } else {
        "ObjectDefinition"
    }
}

/// The fields of the BedDefinition or ObjectDefinition (`id`) whose value
/// is `v`, in a frame coded `frame_rate`; where its sub-elements start and
/// how many. `Err` says why it cannot be read ("a BedDefinition whose
/// fields run past its end").
fn parse_definition(id: u32, v: &[u8], frame_rate: u8) -> Result<(Definition, usize, u32), String> {
    let name = definition_name(id);
    let parsed = if id == element_id::BED_DEFINITION {
        parse_bed(v)
    } else {
        let blocks = pan_sub_blocks(frame_rate).ok_or_else(|| {
            format!(
                "an {name} whose pan sub-blocks cannot be counted, as FrameRate code \
                 {frame_rate} is reserved"
            )
        })?;
        parse_object(v, blocks)
    };
    parsed.ok_or_else(|| format!("a {name} whose fields run past its end"))
}

/// Takes in the `count` elements nested in the definition `d` (a `parent`
/// ElementID) from `v[at..]`, its value, at `depth` (1 for the children
/// of an IAFrame's definition), in a frame coded `frame_rate`. `Err` says
/// what cannot be read.
#[allow(clippy::too_many_arguments)]
fn walk_nested(
    parent: u32,
    d: &Definition,
    v: &[u8],
    at: usize,
    count: u32,
    depth: u32,
    frame_rate: u8,
    out: &mut Nested,
) -> Result<(), String> {
    let place = format!(
        "in the {} with MetaID {}",
        definition_name(parent),
        d.meta_id
    );
    let mut k = at;
    for n in 0..count {
        let past = || {
            format!(
                "has an element (child {} of {count}) {place} that runs past the end of it",
                n + 1
            )
        };
        let id = plex8(v, &mut k).ok_or_else(past)?;
        let size = plex8(v, &mut k).ok_or_else(past)? as usize;
        let end = k
            .checked_add(size)
            .filter(|e| *e <= v.len())
            .ok_or_else(past)?;
        let value = &v[k..end];
        match (parent, id) {
            (element_id::BED_DEFINITION, element_id::BED_REMAP) => {
                let meta = plex8(value, &mut 0);
                Nested::note(&mut out.remap, || match meta {
                    Some(m) => format!("a BedRemap (MetaID {m}) {place}"),
                    None => format!("a BedRemap {place}"),
                });
            }
            (element_id::BED_DEFINITION, element_id::BED_DEFINITION)
            | (element_id::OBJECT_DEFINITION, element_id::OBJECT_DEFINITION) => {
                let name = definition_name(id);
                let (child, sub_at, sub_count) = parse_definition(id, value, frame_rate)
                    .map_err(|why| format!("has {why}, {place}"))?;
                let what = || format!("a {name} with MetaID {} {place}", child.meta_id);
                match child.use_case {
                    Some(ALWAYS_USE) => Nested::note(&mut out.child_present, || {
                        format!("{} (conditional, UseCase Always Use)", what())
                    }),
                    Some(u) if use_case_listed(u) => {
                        Nested::note(&mut out.child_used, || {
                            format!("{} (conditional, UseCase {u:02X}h)", what())
                        });
                        note_conditional(out, u, || format!("{}, with UseCase {u:02X}h", what()));
                    }
                    Some(u) => {
                        Nested::note(&mut out.child_present, || {
                            format!(
                                "{} (conditional, UseCase {u:02X}h, a code IAB does not define, \
                                 so a decoder ignores it)",
                                what()
                            )
                        });
                        note_conditional(out, u, || format!("{}, with UseCase {u:02X}h", what()));
                    }
                    None => Nested::note(&mut out.child_used, what),
                }
                if depth < MAX_DEPTH {
                    walk_nested(
                        id,
                        &child,
                        value,
                        sub_at,
                        sub_count,
                        depth + 1,
                        frame_rate,
                        out,
                    )?;
                }
            }
            (element_id::OBJECT_DEFINITION, element_id::OBJECT_ZONE_DEFINITION19) => {
                Nested::note(&mut out.child_used, || {
                    format!("an ObjectZoneDefinition19 {place}")
                });
            }
            _ => Nested::note(&mut out.child_present, || {
                format!(
                    "an element with ElementID {id:X}h {place}, where ST 2098-2 does not allow \
                     it (a decoder ignores it)"
                )
            }),
        }
        k = end;
    }
    Ok(())
}

/// A definition that differs from the first with its MetaID: the frame it
/// is in (numbered from 0), where that frame starts, the frame of the first
/// with its MetaID, and both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Differs {
    pub frame: u64,
    pub at: u64,
    pub first_frame: u64,
    pub first: Definition,
    pub other: Definition,
}

/// The first frame (numbered from 0) that breaks a rule on what its
/// definitions nest, where it starts, and what breaks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub frame: u64,
    pub at: u64,
    pub what: String,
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
    /// The MetaIDs of the BedDefinitions of the first frame, in order.
    pub first_beds: Option<Vec<u32>>,
    /// The frames that hold an AudioDataDLC element.
    pub dlc: Option<Broken>,
    /// The frames with another number of BedDefinitions than the first.
    pub bed_count: Option<Beds>,
    /// The frames with as many BedDefinitions as the first whose MetaIDs
    /// do not match those of the first one to one.
    pub bed_meta: Option<Beds>,
    /// The first frame with the most ObjectDefinitions.
    pub most_objects: Option<Objects>,
    /// The fields of the BedDefinitions of the first frame, in order.
    pub first_bed_fields: Vec<Definition>,
    /// The first BedDefinition whose ConditionalBed, BedUseCase,
    /// ChannelCount or ChannelIDs differ from the first with its MetaID.
    pub bed_fields: Option<Differs>,
    /// The first BedDefinition that agrees with the first with its MetaID
    /// on those, but not on AudioDescription or AudioDescriptionText.
    pub bed_description: Option<Differs>,
    /// The first ObjectDefinition whose ConditionalObject, ObjectUseCase,
    /// AudioDescription or AudioDescriptionText differ from the first with
    /// its MetaID.
    pub object_fields: Option<Differs>,
    /// The first frame with a BedRemap element.
    pub remap: Option<Found>,
    /// The first frame with a child of a definition that every reading of
    /// the child-element ban forbids ([`Nested::child_used`]).
    pub child_used: Option<Found>,
    /// The first frame with a child of a definition that one reading
    /// allows ([`Nested::child_present`]).
    pub child_present: Option<Found>,
    /// The first frame with a conditional definition whose UseCase is a
    /// code Table 1 lists other than Always Use.
    pub conditional: Option<Found>,
    /// The first frame with a conditional definition whose UseCase is a
    /// code Table 1 does not list.
    pub conditional_unlisted: Option<Found>,
    /// The first BedDefinition and ObjectDefinition of each MetaID: the
    /// frame it is in, and its fields.
    first_beds_by_id: HashMap<u32, (u64, Definition)>,
    first_objects_by_id: HashMap<u32, (u64, Definition)>,
    /// The frames whose ObjectDefinitions were counted but not read, as
    /// their FrameRate code is reserved ([`SubElements::objects_not_read`]):
    /// the rules on the fields of objects did not run on them.
    pub objects_not_read: Option<Broken>,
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

/// The most bytes of an IAFrame segment read at once, into memory: the
/// segment of a frame of 48 kHz 24-bit PCM at 24 frames a second with 128
/// channels is under 1 MiB. A larger segment is read through a
/// [`Window`] instead.
const MAX_SEGMENT: u64 = 8 * 1024 * 1024;

/// The most bytes read at once of a segment larger than [`MAX_SEGMENT`]:
/// its header and the headers of a run of small sub-elements. A large one
/// (AudioDataPCM) is skipped.
const WINDOW: u64 = 512;

/// The most bytes the IAFrame element's header takes: ElementID,
/// ElementSize, MaxRendered and SubElementCount up to 7 each, Version and
/// the codes 2.
const HEADER_BYTES: u64 = 4 * 7 + 2;

/// The most bytes the header of a sub-element and a MetaID take: three
/// Plex(8) fields of up to 7 bytes each.
const SUB_HEADER_BYTES: u64 = 3 * 7;

/// A reader and where it stands, so that reads in order need no seek: a
/// seek forward is relative, which keeps what a `BufReader` holds.
struct Reader<'a, R> {
    r: &'a mut R,
    /// Where `r` stands; `None` after a read that failed.
    pos: Option<u64>,
}

impl<R: Read + Seek> Reader<'_, R> {
    /// Fills `b` from the bytes at `at`.
    fn read_at(&mut self, at: u64, b: &mut [u8]) -> Option<()> {
        match self.pos {
            Some(p) if p == at => {}
            Some(p) if at > p && at - p <= i64::MAX as u64 => {
                self.pos = None;
                self.r.seek_relative((at - p) as i64).ok()?;
            }
            _ => {
                self.pos = None;
                self.r.seek(SeekFrom::Start(at)).ok()?;
            }
        }
        self.pos = None;
        self.r.read_exact(b).ok()?;
        self.pos = Some(at + b.len() as u64);
        Some(())
    }

    /// `n` bytes at `at`, into `b`.
    fn read_into(&mut self, at: u64, n: u64, b: &mut Vec<u8>) -> Option<()> {
        b.clear();
        b.resize(usize::try_from(n).ok()?, 0);
        self.read_at(at, b)
    }
}

/// Where the bytes of an IAFrame segment are read from: all of them,
/// read at once, or a window onto the reader.
enum Segment {
    /// The bytes from `at`.
    Whole {
        at: u64,
        buf: Vec<u8>,
    },
    Window(Window),
}

impl Segment {
    /// Up to `want` bytes at `at`, not past `end`; `None` when they cannot
    /// be read.
    fn get<R: Read + Seek>(
        &mut self,
        c: &mut Reader<'_, R>,
        at: u64,
        want: u64,
        end: u64,
    ) -> Option<&[u8]> {
        match self {
            Segment::Whole { at: from, buf } => {
                let i = usize::try_from(at.checked_sub(*from)?).ok()?;
                let j = usize::try_from(at.saturating_add(want).min(end) - *from).ok()?;
                buf.get(i..j.min(buf.len()).max(i))
            }
            Segment::Window(w) => w.get(c, at, want, end),
        }
    }
}

/// The bytes of a reader last read, to read many small fields close
/// together with few reads.
struct Window {
    at: u64,
    buf: Vec<u8>,
}

impl Window {
    /// Up to `want` bytes at `at`, not past `end`: from the bytes read
    /// last, or read anew (at least [`WINDOW`] when there are as many
    /// before `end`). `None` when they cannot be read.
    fn get<R: Read + Seek>(
        &mut self,
        c: &mut Reader<'_, R>,
        at: u64,
        want: u64,
        end: u64,
    ) -> Option<&[u8]> {
        let want = want.min(end.saturating_sub(at));
        let held = at >= self.at && at + want <= self.at + self.buf.len() as u64;
        if !held {
            c.read_into(at, want.max(WINDOW).min(end - at), &mut self.buf)?;
            self.at = at;
        }
        let from = usize::try_from(at - self.at).ok()?;
        self.buf.get(from..from + usize::try_from(want).ok()?)
    }
}

/// The frame headers of the bitstream at `start`, `len` bytes, that `r`
/// reads: one frame after another, by the Preamble and IAFrame lengths.
/// Each IAFrame segment is read once, in order, for its header and the
/// headers of its sub-elements; the Preambles are skipped. Before each frame after the first, `stop` may give a reason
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
    let mut c = Reader { r, pos: None };
    // The bytes of the last IAFrame segment, kept for the next.
    let mut buf = Vec::new();
    while pos < end {
        if i > 0 {
            if let Some(why) = stop() {
                f.rest = Some(why);
                break;
            }
        }
        match read_frame(&mut c, pos, end, &mut buf) {
            Ok((header, subs, next)) => {
                f.add_sub_elements(i, pos, header, subs);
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

impl IabFrames {
    /// Takes in the sub-elements `s` of frame `i`, at `at`, coded `header`.
    fn add_sub_elements(&mut self, i: u64, at: u64, header: FrameHeader, mut s: SubElements) {
        if s.dlc > 0 {
            Broken::add(&mut self.dlc, i, at, header);
        }
        if s.objects_not_read > 0 {
            Broken::add(&mut self.objects_not_read, i, at, header);
        }
        let found = |slot: &mut Option<Found>, what: Option<String>| {
            if let (None, Some(what)) = (&slot, what) {
                *slot = Some(Found { frame: i, at, what });
            }
        };
        let n = std::mem::take(&mut s.nested);
        found(&mut self.remap, n.remap);
        found(&mut self.child_used, n.child_used);
        found(&mut self.child_present, n.child_present);
        found(&mut self.conditional, n.conditional);
        found(&mut self.conditional_unlisted, n.conditional_unlisted);
        let differs = |first: &(u64, Definition), other: &Definition| Differs {
            frame: i,
            at,
            first_frame: first.0,
            first: first.1.clone(),
            other: other.clone(),
        };
        for b in &s.bed_fields {
            match self.first_beds_by_id.get(&b.meta_id) {
                None => {
                    self.first_beds_by_id.insert(b.meta_id, (i, b.clone()));
                }
                Some(first) if !first.1.same_bed(b) => {
                    if self.bed_fields.is_none() {
                        self.bed_fields = Some(differs(first, b));
                    }
                }
                Some(first) if !first.1.same_description(b) => {
                    if self.bed_description.is_none() {
                        self.bed_description = Some(differs(first, b));
                    }
                }
                Some(_) => {}
            }
        }
        for o in &s.object_fields {
            match self.first_objects_by_id.get(&o.meta_id) {
                None => {
                    self.first_objects_by_id.insert(o.meta_id, (i, o.clone()));
                }
                Some(first)
                    if self.object_fields.is_none()
                        && (first.1.use_case != o.use_case || !first.1.same_description(o)) =>
                {
                    self.object_fields = Some(differs(first, o));
                }
                Some(_) => {}
            }
        }
        if self.first_beds.is_none() {
            self.first_bed_fields = std::mem::take(&mut s.bed_fields);
        }
        if self.most_objects.is_none_or(|o| s.objects > o.count) {
            self.most_objects = Some(Objects {
                frame: i,
                at,
                count: s.objects,
            });
        }
        let Some(first) = &self.first_beds else {
            self.first_beds = Some(s.beds);
            return;
        };
        let slot = if s.beds.len() != first.len() {
            &mut self.bed_count
        } else if !matched_one_to_one(first, &s.beds) {
            &mut self.bed_meta
        } else {
            return;
        };
        match slot {
            Some(b) => b.count += 1,
            None => {
                *slot = Some(Beds {
                    frame: i,
                    at,
                    meta_ids: s.beds,
                    count: 1,
                })
            }
        }
    }
}

/// Whether the BedDefinitions `other` of a frame match `first`, those of
/// the first frame, one to one by MetaID: as many of each MetaID in both,
/// and none twice (with two of one MetaID in a frame, each of them has two
/// matches in the other frame).
fn matched_one_to_one(first: &[u32], other: &[u32]) -> bool {
    let sorted = |v: &[u32]| {
        let mut v = v.to_vec();
        v.sort_unstable();
        v
    };
    let (a, b) = (sorted(first), sorted(other));
    a == b && b.windows(2).all(|w| w[0] != w[1])
}

/// The header and the sub-elements of the frame at `pos`, and where the
/// next frame starts. `Err(Some(why))`: the frame is not a whole IA frame;
/// `Err(None)`: its bytes cannot be read from `r`.
fn read_frame<R: Read + Seek>(
    c: &mut Reader<'_, R>,
    pos: u64,
    end: u64,
    buf: &mut Vec<u8>,
) -> Result<(FrameHeader, SubElements, u64), Option<String>> {
    let short = || Some("runs past the end of the IAB element".to_string());
    let unreadable = || None;
    if pos.saturating_add(5) > end {
        return Err(short());
    }
    let mut p = [0u8; 5];
    c.read_at(pos, &mut p).ok_or_else(unreadable)?;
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
    c.read_at(at, &mut p).ok_or_else(unreadable)?;
    if p[0] != 0x02 {
        return Err(Some(format!(
            "has no IAFrame segment after its Preamble (tag {:02x}h, not 02h)",
            p[0]
        )));
    }
    let size = u64::from(u32::from_be_bytes([p[1], p[2], p[3], p[4]]));
    let next = at + 5 + size;
    if next > end {
        return Err(short());
    }
    // The IAFrame element, within its segment: all of it read at once, in
    // order, or (a segment past MAX_SEGMENT) a window at a time.
    let mut seg = if size <= MAX_SEGMENT {
        c.read_into(at + 5, size, buf).ok_or_else(unreadable)?;
        Segment::Whole {
            at: at + 5,
            buf: std::mem::take(buf),
        }
    } else {
        Segment::Window(Window {
            at: 0,
            buf: Vec::new(),
        })
    };
    let result = read_element(c, &mut seg, at + 5, next);
    if let Segment::Whole { buf: b, .. } = seg {
        *buf = b;
    }
    result.map(|(header, subs)| (header, subs, next))
}

/// The header and the sub-elements of the IAFrame element at `at` in
/// `seg`, within its segment, which ends at `next`.
fn read_element<R: Read + Seek>(
    c: &mut Reader<'_, R>,
    seg: &mut Segment,
    at: u64,
    next: u64,
) -> Result<(FrameHeader, SubElements), Option<String>> {
    let unreadable = || None;
    let e = seg.get(c, at, HEADER_BYTES, next).ok_or_else(unreadable)?;
    let mut k = 0;
    let not_frame =
        || Some("holds no IAFrame element (ElementID 08h) in its IAFrame segment".to_string());
    if plex8(e, &mut k) != Some(element_id::IA_FRAME) {
        return Err(not_frame());
    }
    let element_size = plex8(e, &mut k).ok_or_else(not_frame)?;
    // The element's value ends at its ElementSize, within the segment.
    let element_end = (at + k as u64)
        .saturating_add(u64::from(element_size))
        .min(next);
    let (version, codes) = match e.get(k..k + 2) {
        Some(&[v, c]) => (v, c),
        _ => return Err(not_frame()),
    };
    k += 2;
    let header = FrameHeader {
        version,
        sample_rate: codes >> 6,
        bit_depth: (codes >> 4) & 0x03,
        frame_rate: codes & 0x0f,
    };
    // MaxRendered (Plex(8), byte-aligned after the codes, so no AlignBits)
    // and SubElementCount.
    let no_count = || {
        Some("has an IAFrame element too short for its MaxRendered and SubElementCount".to_string())
    };
    plex8(e, &mut k).ok_or_else(no_count)?;
    let count = plex8(e, &mut k).ok_or_else(no_count)?;
    let mut sub_at = at + k as u64;
    if sub_at > element_end {
        return Err(no_count());
    }
    let mut subs = SubElements::default();
    for n in 0..count {
        let past = || {
            Some(format!(
                "has a sub-element ({} of {count}) that runs past the end of its IAFrame element",
                n + 1
            ))
        };
        let h = seg
            .get(c, sub_at, SUB_HEADER_BYTES, element_end)
            .ok_or_else(unreadable)?;
        let mut j = 0;
        let id = plex8(h, &mut j).ok_or_else(past)?;
        let len = plex8(h, &mut j).ok_or_else(past)?;
        let sub_end = (sub_at + j as u64).saturating_add(u64::from(len));
        if sub_end > element_end {
            return Err(past());
        }
        match id {
            element_id::BED_DEFINITION | element_id::OBJECT_DEFINITION => {
                let name = definition_name(id);
                let invalid = |why: String| {
                    Some(format!(
                        "has {why} (sub-element {} of {count} of the IAFrame)",
                        n + 1
                    ))
                };
                // MetaID, its first field (§9.2 Table 6, §9.4 Table 8).
                let v = &h[j..h.len().min(j.saturating_add(len as usize))];
                if plex8(v, &mut 0).is_none() {
                    return Err(invalid(format!("a {name} too short to hold its MetaID")));
                }
                // At a reserved FrameRate code the pan sub-blocks of an
                // ObjectDefinition cannot be counted: it is counted, not
                // read, and the walk goes on.
                if id == element_id::OBJECT_DEFINITION
                    && pan_sub_blocks(header.frame_rate).is_none()
                {
                    subs.objects += 1;
                    subs.objects_not_read += 1;
                    sub_at = sub_end;
                    continue;
                }
                // Its value, all of it: the fields and what it nests. (Of a
                // segment read at once it is there already; through a
                // window, one read, up to MAX_SEGMENT.)
                if u64::from(len) > MAX_SEGMENT {
                    return Err(unreadable());
                }
                let value_at = sub_at + j as u64;
                let v = seg
                    .get(c, value_at, u64::from(len), sub_end)
                    .filter(|v| v.len() as u64 == u64::from(len))
                    .ok_or_else(unreadable)?;
                let (d, nested_at, nested) =
                    parse_definition(id, v, header.frame_rate).map_err(invalid)?;
                if let Some(u) = d.use_case.filter(|u| *u != ALWAYS_USE) {
                    note_conditional(&mut subs.nested, u, || {
                        format!(
                            "the {name} with MetaID {}, with UseCase {u:02X}h",
                            d.meta_id
                        )
                    });
                }
                walk_nested(
                    id,
                    &d,
                    v,
                    nested_at,
                    nested,
                    1,
                    header.frame_rate,
                    &mut subs.nested,
                )
                .map_err(|why| {
                    Some(format!(
                        "{why} (sub-element {} of {count} of the IAFrame)",
                        n + 1
                    ))
                })?;
                if id == element_id::BED_DEFINITION {
                    subs.beds.push(d.meta_id);
                    subs.bed_fields.push(d);
                } else {
                    subs.objects += 1;
                    subs.object_fields.push(d);
                }
            }
            element_id::BED_REMAP => {
                Nested::note(&mut subs.nested.remap, || {
                    format!(
                        "a BedRemap as a sub-element of the IAFrame itself (sub-element {} of \
                         {count})",
                        n + 1
                    )
                });
            }
            element_id::AUDIO_DATA_PCM => subs.pcm += 1,
            element_id::AUDIO_DATA_DLC => subs.dlc += 1,
            _ => {}
        }
        sub_at = sub_end;
    }
    Ok((header, subs))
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

fn meta_ids(ids: &[u32]) -> String {
    if ids.is_empty() {
        return "none".into();
    }
    ids.iter()
        .map(|m| m.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The names of the fields of `other` that differ from `first`: of a
/// BedDefinition (`bed`) or ObjectDefinition, with AudioDescription and
/// AudioDescriptionText when `description`.
fn differing(first: &Definition, other: &Definition, bed: bool, description: bool) -> Vec<String> {
    let (flag, use_case) = if bed {
        ("ConditionalBed", "BedUseCase")
    } else {
        ("ConditionalObject", "ObjectUseCase")
    };
    let mut out = Vec::new();
    match (first.use_case, other.use_case) {
        (Some(a), Some(b)) if a != b => out.push(use_case),
        (a, b) if a.is_some() != b.is_some() => out.push(flag),
        _ => {}
    }
    if bed && first.channels.len() != other.channels.len() {
        out.push("ChannelCount");
    } else if bed && first.channels != other.channels {
        out.push("ChannelID");
    }
    if description && first.audio_description != other.audio_description {
        out.push("AudioDescription");
    }
    if description && first.audio_description_text != other.audio_description_text {
        out.push("AudioDescriptionText");
    }
    out.into_iter().map(String::from).collect()
}

/// The fields of `d` the rules compare, as in [`differing`].
fn describe_definition(d: &Definition, bed: bool, description: bool) -> String {
    let (flag, use_case) = if bed {
        ("ConditionalBed", "BedUseCase")
    } else {
        ("ConditionalObject", "ObjectUseCase")
    };
    let mut out = vec![match d.use_case {
        Some(u) => format!("{flag} 1, {use_case} {u:02X}h"),
        None => format!("{flag} 0"),
    }];
    if bed {
        out.push(format!("ChannelCount {}", d.channels.len()));
        out.push(format!("ChannelID {}", meta_ids(&d.channels)));
    }
    if description {
        out.push(format!("AudioDescription {:02X}h", d.audio_description));
        if let Some(t) = &d.audio_description_text {
            out.push(format!(
                "AudioDescriptionText \"{}\"",
                String::from_utf8_lossy(t).escape_debug()
            ));
        }
    }
    out.join(", ")
}

/// The sub-element rules on the frames `f` of an IAB Track File:
/// §5.6.1 (2026: §5.6.2) no AudioDataDLC; §5.6.2.1 (2026: §5.6.3.2) the
/// same number of BedDefinitions in every IAFrame, matched by MetaID; and,
/// in 2026, §5.8.2 on `max_object_count`, the IABMaxObjectCount item of
/// the IAB Essence Descriptor of the Track File when it has one, the set
/// `descriptor` names.
pub fn check_iab_sub_elements(
    f: &IabFrames,
    max_object_count: Option<u16>,
    descriptor: Option<String>,
    path: &Path,
    spec_ed: St2067_201Edition,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let file = path.display();
    let ed = spec_ed.label();
    let v2026 = spec_ed == St2067_201Edition::V2026;
    let (pcm, beds) = if v2026 {
        ("5.6.2", "5.6.3.2")
    } else {
        ("5.6.1", "5.6.2.1")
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

    if let Some(b) = &f.dlc {
        push(
            &mut out,
            &st2067_201::AudioDataNotPCM,
            b.at,
            format!(
                "Frame {} of the IAB bitstream carries losslessly coded audio (AudioDataDLC); only \
                 PCM audio is allowed.",
                b.frame + 1
            ),
            format!(
                "MXF {file}: IAFrame {} holds an AudioDataDLC element (ElementID 200h). Under \
                 ST 2067-201:{ed} §{pcm} the audio of an IAB Track File is PCM only, so \
                 AudioDataPCM is the one AudioData element allowed. Only the first frame with \
                 one is named.",
                b.frame + 1,
            ),
        );
    }

    let first = f.first_beds.as_deref().unwrap_or_default();
    if let Some(b) = &f.bed_count {
        push(
            &mut out,
            &st2067_201::BedCountChanges,
            b.at,
            format!(
                "Frame {} of the IAB bitstream has {} bed definition(s), but frame 1 has {}.",
                b.frame + 1,
                b.meta_ids.len(),
                first.len()
            ),
            format!(
                "MXF {file}: IAFrame 1 holds {} BedDefinition element(s) (MetaID {}); IAFrame {} \
                 holds {} (MetaID {}). Under ST 2067-201:{ed} §{beds} the bed count stays the \
                 same in every IAFrame. Only the first frame that differs is named.",
                first.len(),
                meta_ids(first),
                b.frame + 1,
                b.meta_ids.len(),
                meta_ids(&b.meta_ids),
            ),
        );
    }
    if let Some(b) = &f.bed_meta {
        push(
            &mut out,
            &st2067_201::BedMetaIDNotMatched,
            b.at,
            format!(
                "The bed definitions of frame {} of the IAB bitstream do not match those of frame \
                 1 one to one by MetaID.",
                b.frame + 1
            ),
            format!(
                "MXF {file}: the BedDefinition elements of IAFrame 1 have MetaID {}; those of \
                 IAFrame {} have MetaID {}. Under ST 2067-201:{ed} §{beds} every IAFrame carries \
                 the same beds, each MetaID pairing with exactly one bed in every other frame. \
                 Only the first frame that breaks this is named.",
                meta_ids(first),
                b.frame + 1,
                meta_ids(&b.meta_ids),
            ),
        );
    }

    // §5.6.2.1 (2026: §5.6.3.2): beds with one MetaID agree on their
    // fields; 2026 also on the audio description.
    let bed_differs = if v2026 {
        [&f.bed_fields, &f.bed_description]
            .into_iter()
            .flatten()
            .min_by_key(|d| d.frame)
    } else {
        f.bed_fields.as_ref()
    };
    if let Some(d) = bed_differs {
        let fields = differing(&d.first, &d.other, true, v2026);
        push(
            &mut out,
            &st2067_201::BedFieldsDiffer,
            d.at,
            format!(
                "Bed MetaID {} in frame {} of the IAB bitstream differs from frame {}: {}.",
                d.other.meta_id,
                d.frame + 1,
                d.first_frame + 1,
                fields.join(", ")
            ),
            format!(
                "MXF {file}: the BedDefinition with MetaID {} in IAFrame {} has {}; the first \
                 with that MetaID, in IAFrame {}, has {}. ST 2067-201:{ed} §{beds} asks for one \
                 bed to look the same in every frame: whether it is conditional and for which \
                 use case, and its channels{}. Only the first that differs is named.",
                d.other.meta_id,
                d.frame + 1,
                describe_definition(&d.other, true, v2026),
                d.first_frame + 1,
                describe_definition(&d.first, true, v2026),
                if v2026 {
                    ", and how its audio is described"
                } else {
                    ""
                },
            ),
        );
    }

    // 2026 §5.6.3.5: objects with one MetaID agree on their fields.
    if let (true, Some(d)) = (v2026, &f.object_fields) {
        let fields = differing(&d.first, &d.other, false, true);
        push(
            &mut out,
            &st2067_201::ObjectFieldsDiffer,
            d.at,
            format!(
                "Object MetaID {} in frame {} of the IAB bitstream differs from frame {}: {}.",
                d.other.meta_id,
                d.frame + 1,
                d.first_frame + 1,
                fields.join(", ")
            ),
            format!(
                "MXF {file}: the ObjectDefinition with MetaID {} in IAFrame {} has {}; the first \
                 with that MetaID, in IAFrame {}, has {}. ST 2067-201:{ed} §5.6.3.5 asks for one \
                 object to keep, in every frame, whether it is conditional and for which use \
                 case, and how its audio is described. Only the first that differs is named.",
                d.other.meta_id,
                d.frame + 1,
                describe_definition(&d.other, false, true),
                d.first_frame + 1,
                describe_definition(&d.first, false, true),
            ),
        );
    }

    // §5.6.2.1 (2026: §5.6.3.2): no child of a definition.
    let (remap, conditional) = if v2026 {
        ("5.6.3.3", "5.6.3.4")
    } else {
        ("5.6.2.2", "5.6.2.3")
    };
    if let Some(x) = &f.child_used {
        push(
            &mut out,
            &st2067_201::DefinitionChildUsed,
            x.at,
            format!(
                "Frame {} of the IAB bitstream nests an element in a bed or object definition.",
                x.frame + 1,
            ),
            format!(
                "MXF {file}: IAFrame {} holds {}. ST 2067-201:{ed} §{beds} does not allow bed and \
                 object definitions to carry elements of their own that take effect, and this \
                 one takes effect in at least one playback setup, so it breaks that however the \
                 clause is read. Only the first frame with one is named.",
                x.frame + 1,
                x.what
            ),
        );
    }
    if let Some(x) = &f.child_present {
        push(
            &mut out,
            &st2067_201::DefinitionChildPresent,
            x.at,
            format!(
                "Frame {} of the IAB bitstream nests an element in a bed or object definition.",
                x.frame + 1,
            ),
            format!(
                "MXF {file}: IAFrame {} holds {}. ST 2067-201:{ed} §{beds} does not allow bed and \
                 object definitions to carry elements of their own that take effect. Taken word \
                 for word that covers this one too. But §{conditional} allows conditional \
                 elements meant for every playback setup, and in ST 2098-2 an element a decoder \
                 ignores never takes effect, so it may be allowed. Only the first frame with one \
                 is named.",
                x.frame + 1,
                x.what
            ),
        );
    }

    // §5.6.2.2 (2026: §5.6.3.3): no BedRemap.
    if let Some(x) = &f.remap {
        push(
            &mut out,
            &st2067_201::BedRemapPresent,
            x.at,
            format!(
                "Frame {} of the IAB bitstream holds a bed remap (BedRemap), which is not \
                 allowed.",
                x.frame + 1
            ),
            format!(
                "MXF {file}: IAFrame {} holds {}. ST 2067-201:{ed} §{remap} does not allow bed \
                 remaps anywhere in the bitstream. Only the first frame with one is named.",
                x.frame + 1,
                x.what
            ),
        );
    }

    // §5.6.2.3 (2026: §5.6.3.4): conditional only with Always Use.
    if let Some(x) = &f.conditional {
        push(
            &mut out,
            &st2067_201::ConditionalNotAlwaysUse,
            x.at,
            format!(
                "Frame {} of the IAB bitstream has a conditional bed or object meant for one \
                 playback setup only (its UseCase is not Always Use).",
                x.frame + 1
            ),
            format!(
                "MXF {file}: in IAFrame {}, {}. ST 2067-201:{ed} §{conditional} allows a bed or \
                 object to be marked conditional only when its use case is FFh, meaning every \
                 playback setup. This code picks one speaker layout, so the element plays there \
                 and nowhere else. Only the first frame with one is named.",
                x.frame + 1,
                x.what
            ),
        );
    }
    if let Some(x) = &f.conditional_unlisted {
        push(
            &mut out,
            &st2067_201::ConditionalUseCaseUnlisted,
            x.at,
            format!(
                "Frame {} of the IAB bitstream has a conditional bed or object with a use case \
                 code that IAB does not define, so no decoder plays it.",
                x.frame + 1
            ),
            format!(
                "MXF {file}: in IAFrame {}, {}. ST 2067-201:{ed} §{conditional} allows a bed or \
                 object to be marked conditional only when its use case is FFh, meaning every \
                 playback setup. This code is not one ST 2098-2 defines, and a decoder ignores \
                 such a code, so the element never plays. Whether an element that never plays \
                 breaks the rule is open, hence a warning. Only the first frame with one is \
                 named.",
                x.frame + 1,
                x.what
            ),
        );
    }

    // 2026 §5.8.2: the Track File's IABMaxObjectCount.
    if let (true, Some(max), Some(most)) = (v2026, max_object_count, f.most_objects) {
        let max = u64::from(max);
        if most.count > max {
            push(
                &mut out,
                &st2067_201::MaxObjectCountExceeded,
                most.at,
                format!(
                    "The IAB descriptor's Max Object Count is {max}, but frame {} of the bitstream \
                     holds {} objects.",
                    most.frame + 1,
                    most.count
                ),
                format!(
                    "MXF {file}: IABEssenceDescriptor IABMaxObjectCount {max}; IAFrame {} holds {} \
                     ObjectDefinition elements, more than that. Under ST 2067-201:{ed} §5.8.2 the \
                     item, when present, gives the object count of the busiest IAFrame, so no \
                     frame may hold more.",
                    most.frame + 1,
                    most.count,
                ),
            );
        } else if most.count < max && f.complete() {
            // At the item, the value that is off.
            let location = match descriptor {
                Some(set) => Location::mxf_set(path, set),
                None => at(path, most.at),
            };
            out.push(
                ValidationIssue::from_rule(
                    &st2067_201::MaxObjectCountAboveFrames,
                    spec_ed,
                    format!(
                        "The IAB descriptor's Max Object Count is {max}, but no frame of the \
                         bitstream holds more than {} objects.",
                        most.count
                    ),
                )
                .with_location(location)
                .with_detail(format!(
                    "MXF {file}: IABEssenceDescriptor IABMaxObjectCount {max}; the most \
                     ObjectDefinition elements any of the {} IAFrames holds is {}, first in \
                     IAFrame {}. Under ST 2067-201:{ed} §5.8.2 the item, when present, gives the \
                     object count of the busiest IAFrame. If it is meant only as an upper bound, \
                     a larger value is fine.",
                    f.read,
                    most.count,
                    most.frame + 1,
                )),
            );
        }
    }
    out
}

/// 2026 §5.10.2 and Annex E.1 on the frames `f` of an IAB Track File and
/// its IAB Channel SubDescriptors `subs`: one for each channel of each
/// BedDefinition of the bitstream (those of the first frame, which
/// BedCountChanges, BedMetaIDNotMatched and BedFieldsDiffer hold to the
/// others), matched by IABBedMetaID and IABChannelID, and repeating the
/// bed's AudioDescription and AudioDescriptionText.
pub fn check_iab_channel_sub_descriptors(
    f: &IabFrames,
    subs: &[crate::mxf::essence_component::IabChannelSub],
    path: &Path,
    spec_ed: St2067_201Edition,
) -> Vec<ValidationIssue> {
    if spec_ed != St2067_201Edition::V2026 || f.first.is_none() {
        return Vec::new();
    }
    let mut missing = Vec::new();
    let mut twice = Vec::new();
    let mut unlike = Vec::new();
    for bed in &f.first_bed_fields {
        for &ch in &bed.channels {
            let name = format!("MetaID {} ChannelID {ch}", bed.meta_id);
            let of: Vec<_> = subs
                .iter()
                .filter(|s| s.bed_meta_id == Some(bed.meta_id) && s.channel_id == Some(ch))
                .collect();
            match of.as_slice() {
                [] => missing.push(name),
                [s] => {
                    let text = bed
                        .audio_description_text
                        .as_ref()
                        .map(|t| String::from_utf8_lossy(t).into_owned());
                    if s.audio_description != Some(bed.audio_description)
                        || s.audio_description_text != text
                    {
                        unlike.push(name);
                    }
                }
                _ => twice.push(name),
            }
        }
    }
    let extra: Vec<String> = subs
        .iter()
        .filter(|s| {
            !f.first_bed_fields.iter().any(|b| {
                Some(b.meta_id) == s.bed_meta_id
                    && s.channel_id.is_some_and(|c| b.channels.contains(&c))
            })
        })
        .map(|s| {
            let n = |v: Option<u32>| v.map_or_else(|| "none".to_string(), |v| v.to_string());
            format!(
                "IABBedMetaID {} IABChannelID {}",
                n(s.bed_meta_id),
                n(s.channel_id)
            )
        })
        .collect();
    if missing.is_empty() && twice.is_empty() && unlike.is_empty() && extra.is_empty() {
        return Vec::new();
    }
    let list = |v: &[String]| {
        if v.len() > 8 {
            format!("{}, and {} more", v[..8].join("; "), v.len() - 8)
        } else {
            v.join("; ")
        }
    };
    let mut short = Vec::new();
    let mut parts = Vec::new();
    if !missing.is_empty() {
        short.push(format!("{} without one", missing.len()));
        parts.push(format!(
            "{} bed channel(s) have none ({})",
            missing.len(),
            list(&missing)
        ));
    }
    if !twice.is_empty() {
        short.push(format!("{} with more than one", twice.len()));
        parts.push(format!(
            "{} bed channel(s) have more than one ({})",
            twice.len(),
            list(&twice)
        ));
    }
    if !unlike.is_empty() {
        short.push(format!("{} with another description", unlike.len()));
        parts.push(format!(
            "{} have another AudioDescription or AudioDescriptionText than their bed ({})",
            unlike.len(),
            list(&unlike)
        ));
    }
    if !extra.is_empty() {
        short.push(format!("{} for no bed channel", extra.len()));
        parts.push(format!(
            "{} SubDescriptor(s) match no channel of a BedDefinition ({})",
            extra.len(),
            list(&extra)
        ));
    }
    let channels: usize = f.first_bed_fields.iter().map(|b| b.channels.len()).sum();
    let file = path.display();
    // At the first frame, whose beds the SubDescriptors should repeat.
    let location = at(path, f.first.map_or(0, |(a, _)| a));
    vec![ValidationIssue::from_rule(
        &st2067_201::IabChannelSubDescriptorsNotPerChannel,
        spec_ed,
        format!(
            "The IAB Channel SubDescriptors do not match the bed channels of the bitstream one \
             to one: {}.",
            short.join(", ")
        ),
    )
    .with_detail(format!(
        "MXF {file}: the bitstream's first IAFrame has {} BedDefinition(s) with {channels} \
         channel(s) in all; the header metadata has {} IAB Channel SubDescriptor(s): {}. \
         ST 2067-201:2026 §5.10.2 recommends one for each channel of each BedDefinition, and \
         Annex E.1 that it repeats the channel's metadata: IABBedMetaID and IABChannelID equal \
         to the bed's MetaID and ChannelID, IABAudioDescription and IABAudioDescriptionText to \
         its AudioDescription and AudioDescriptionText (E.2).",
        f.first_bed_fields.len(),
        subs.len(),
        parts.join("; "),
    ))
    .with_location(location)]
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
                    "The IAB Track Files of one Virtual Track are coded differently: {} and {}.",
                    what(&first.2),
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
/// `path` were not read ([`IabFrames::rest`]), or their ObjectDefinitions
/// were not ([`IabFrames::objects_not_read`]).
pub fn not_read_notice(f: &IabFrames, path: &Path) -> Option<ValidationIssue> {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    // The objects of frames with a reserved FrameRate code. The code itself
    // is reported elsewhere (SampleRateNotBitstreamFrameRate,
    // BitstreamCharacteristicsChange); this says only what was not checked.
    let objects = f.objects_not_read.map(|b| {
        format!(
            "In {} frame(s), first frame {}, the FrameRate code is {}, so imferno cannot tell \
             where the fields of an ObjectDefinition end: those objects were counted but their \
             fields were not read, and the ST 2067-201 rules on them (conditional flag, use \
             case, audio description, nested elements) did not run on them.",
            b.count,
            b.frame + 1,
            describe_rate(b.header.frame_rate)
        )
    });
    let Some(why) = f.rest.as_ref() else {
        let objects = objects?;
        let b = f.objects_not_read?;
        let mut location = Location::new().with_file(path.to_path_buf());
        location.offset = Some(b.at);
        return Some(
            ValidationIssue::from_rule(
                &imferno::IabFramesNotChecked,
                ImfernoEdition::Current,
                format!("Skipped the IAB object checks of some frames of '{name}'."),
            )
            .with_detail(format!("{objects} The report is not fully validated."))
            .with_location(location),
        );
    };
    let first_at = f.first.map(|(a, _)| a);
    let (message, mut detail) = if f.read == 0 {
        (
            format!("Skipped the IAB frame checks of '{name}': its first frame was not read."),
            format!(
                "The first IA frame of the Track File was not read: {why}. The ST 2067-201 rules \
                 on the frame headers and their sub-elements (§5.6 and its subclauses, §5.9; \
                 2026: also §5.8.2) did not run on it, so the report is not fully validated."
            ),
        )
    } else {
        (
            format!("Skipped the IAB frame checks of some frames of '{name}'."),
            format!(
                "The IA frames of the Track File after the first {} were not read: {why}. The \
                 ST 2067-201 rules on the frame headers and their sub-elements (§5.6 and its \
                 subclauses; 2026: also §5.8.2) did not run on them, so the report is not \
                 fully validated.",
                f.read
            ),
        )
    };
    if let Some(objects) = objects {
        detail = format!("{detail} {objects}");
    }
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
    use crate::mxf::essence_component::IabChannelSub;
    use std::io::{Cursor, Read, Seek, SeekFrom};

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

    /// Plex(8) of `v`.
    fn plex(v: u32) -> Vec<u8> {
        match v {
            0..=0xfe => vec![v as u8],
            0xff..=0xfffe => {
                let mut b = vec![0xff];
                b.extend((v as u16).to_be_bytes());
                b
            }
            _ => {
                let mut b = vec![0xff, 0xff, 0xff];
                b.extend(v.to_be_bytes());
                b
            }
        }
    }

    /// A sub-element: ElementID, ElementSize and `value`.
    fn sub(id: u32, value: &[u8]) -> Vec<u8> {
        let mut b = plex(id);
        b.extend(plex(value.len() as u32));
        b.extend(value);
        b
    }

    fn bed(meta: u32) -> Vec<u8> {
        let mut v = plex(meta);
        v.extend([0x03, 0x00, 0x00, 0x00]);
        sub(element_id::BED_DEFINITION, &v)
    }

    fn object(meta: u32) -> Vec<u8> {
        Def::object(meta).build()
    }

    /// Writes bits most significant first.
    #[derive(Default)]
    struct W {
        b: Vec<u8>,
        n: usize,
    }

    impl W {
        fn u(&mut self, bits: u32, v: u32) {
            for i in (0..bits).rev() {
                if self.n.is_multiple_of(8) {
                    self.b.push(0);
                }
                let bit = ((u64::from(v) >> i) & 1) as u8;
                *self.b.last_mut().unwrap() |= bit << (7 - self.n % 8);
                self.n += 1;
            }
        }
        /// Plex(bits), in its shortest form.
        fn plex(&mut self, mut bits: u32, v: u32) {
            while bits < 32 && u64::from(v) >= (1u64 << bits) - 1 {
                self.u(bits, (1 << bits) - 1);
                bits *= 2;
            }
            self.u(bits, v);
        }
        fn align(&mut self) {
            self.n = self.n.div_ceil(8) * 8;
        }
    }

    /// A BedDefinition or ObjectDefinition to write.
    #[derive(Clone)]
    struct Def {
        id: u32,
        meta: u32,
        use_case: Option<u8>,
        channels: Vec<u32>,
        ad: u8,
        text: Option<&'static [u8]>,
        children: Vec<Vec<u8>>,
        /// Pan sub-blocks of an object (frame rate code 0: 8).
        blocks: u32,
    }

    impl Def {
        fn bed(meta: u32) -> Def {
            Def {
                id: element_id::BED_DEFINITION,
                meta,
                use_case: None,
                channels: Vec::new(),
                ad: 1,
                text: None,
                children: Vec::new(),
                blocks: 8,
            }
        }
        fn object(meta: u32) -> Def {
            Def {
                id: element_id::OBJECT_DEFINITION,
                ..Def::bed(meta)
            }
        }
        fn use_case(mut self, u: u8) -> Def {
            self.use_case = Some(u);
            self
        }
        fn channels(mut self, c: &[u32]) -> Def {
            self.channels = c.to_vec();
            self
        }
        fn ad(mut self, ad: u8, text: Option<&'static [u8]>) -> Def {
            self.ad = ad;
            self.text = text;
            self
        }
        fn child(mut self, c: Vec<u8>) -> Def {
            self.children.push(c);
            self
        }
        /// The sub-element: ElementID, ElementSize, value.
        fn build(&self) -> Vec<u8> {
            let mut w = W::default();
            w.plex(8, self.meta);
            if self.id == element_id::BED_DEFINITION {
                w.u(1, u32::from(self.use_case.is_some()));
                if let Some(u) = self.use_case {
                    w.u(8, u32::from(u));
                }
                w.plex(4, self.channels.len() as u32);
                for (n, c) in self.channels.iter().enumerate() {
                    w.plex(4, *c);
                    w.plex(8, n as u32 + 1);
                    // A ChannelGain, and decorrelation with a coefficient.
                    w.u(2, 2);
                    w.u(10, 0x3ff);
                    w.u(1, 1);
                    w.u(4, 0);
                    w.u(2, 2);
                    w.u(8, 0x80);
                }
                w.u(10, 0x180);
            } else {
                w.plex(8, 1);
                w.u(1, u32::from(self.use_case.is_some()));
                if let Some(u) = self.use_case {
                    w.u(1, 1);
                    w.u(8, u32::from(u));
                }
                w.u(1, 0);
                for sb in 0..self.blocks {
                    if sb == 1 {
                        // Sub-block 2 updates the panning; the others not.
                        w.u(1, 1);
                    } else if sb > 1 {
                        w.u(1, 0);
                        continue;
                    }
                    w.u(2, 2);
                    w.u(10, 0x200);
                    w.u(3, 1);
                    w.u(16, 0x1234);
                    w.u(16, 0x5678);
                    w.u(16, 0x9abc);
                    // ObjectSnap with a tolerance.
                    w.u(1, 1);
                    w.u(1, 1);
                    w.u(12, 0xfff);
                    w.u(1, 0);
                    // Zone control: every zone gain coded.
                    w.u(1, 1);
                    for _ in 0..9 {
                        w.u(2, 2);
                        w.u(10, 7);
                    }
                    // 3D spread in sub-block 1, low-res in 2.
                    if sb == 0 {
                        w.u(2, 3);
                        w.u(12, 1);
                        w.u(12, 2);
                        w.u(12, 3);
                    } else {
                        w.u(2, 0);
                        w.u(8, 9);
                    }
                    w.u(4, 0);
                    w.u(2, 2);
                    w.u(8, 1);
                }
            }
            w.align();
            let mut v = w.b;
            v.push(self.ad | if self.text.is_some() { 0x80 } else { 0 });
            if let Some(t) = self.text {
                v.extend(t);
                v.push(0);
            }
            v.extend(plex(self.children.len() as u32));
            for c in &self.children {
                v.extend(c);
            }
            sub(self.id, &v)
        }
    }

    fn pcm() -> Vec<u8> {
        sub(element_id::AUDIO_DATA_PCM, &[0u8; 6001])
    }

    fn dlc() -> Vec<u8> {
        sub(element_id::AUDIO_DATA_DLC, &[0x01, 0, 0, 0])
    }

    /// An IABitstream frame coded `OK` whose IAFrame holds `subs`.
    fn frame_of(subs: &[Vec<u8>]) -> Vec<u8> {
        let mut value = vec![0x01, 0x10, 0x00];
        value.extend(plex(subs.len() as u32));
        for s in subs {
            value.extend(s);
        }
        let mut element = vec![0x08];
        element.extend(plex(value.len() as u32));
        element.extend(value);
        let mut f = vec![0x01, 0, 0, 0, 0, 0x02];
        f.extend((element.len() as u32).to_be_bytes());
        f.extend(element);
        f
    }

    fn walk_frames(frames: &[Vec<Vec<u8>>]) -> IabFrames {
        let bytes: Vec<u8> = frames.iter().flat_map(|s| frame_of(s)).collect();
        walk(&bytes)
    }

    fn subs(frames: &[Vec<Vec<u8>>], max: Option<u16>, ed: St2067_201Edition) -> Vec<String> {
        let f = walk_frames(frames);
        assert!(f.complete(), "{f:?}");
        codes_of(&check_iab_sub_elements(
            &f,
            max,
            None,
            Path::new("/iab.mxf"),
            ed,
        ))
    }

    #[test]
    fn the_sub_elements_of_each_frame_are_read() {
        let f = walk_frames(&[
            vec![bed(1), bed(300), object(7), pcm(), pcm(), dlc()],
            vec![bed(300), bed(1), pcm(), pcm()],
        ]);
        assert!(f.complete());
        assert_eq!(f.read, 2);
        assert_eq!(f.first_beds.as_deref(), Some(&[1, 300][..]));
        assert_eq!(f.dlc.map(|b| (b.frame, b.count)), Some((0, 1)));
        assert_eq!(f.bed_count, None);
        assert_eq!(f.bed_meta, None);
        assert_eq!(f.most_objects.map(|o| (o.frame, o.count)), Some((0, 1)));
        // The frames are still walked by their lengths.
        assert_eq!(
            f.starts[1],
            frame_of(&[bed(1), bed(300), object(7), pcm(), pcm(), dlc()]).len() as u64
        );
        // An unknown ElementID is skipped by its size.
        let f = walk_frames(&[vec![sub(0x101, &[1, 2, 3]), bed(2)]]);
        assert_eq!(f.first_beds.as_deref(), Some(&[2][..]));
    }

    /// A reader that counts the reads and seeks of the reader it wraps.
    struct Counting<R> {
        r: R,
        reads: u64,
        seeks: u64,
    }

    impl<R: Read> Read for Counting<R> {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            self.reads += 1;
            self.r.read(b)
        }
    }

    impl<R: Seek> Seek for Counting<R> {
        fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> {
            self.seeks += 1;
            self.r.seek(p)
        }
    }

    /// The reads and seeks of the file under an 8 KiB `BufReader` to walk
    /// `n` frames of `pcm` AudioDataPCM elements each.
    fn reads_for(n: usize, pcm_elements: usize) -> (u64, u64) {
        let bytes: Vec<u8> = (0..n)
            .flat_map(|_| frame_of(&vec![pcm(); pcm_elements]))
            .collect();
        let c = Counting {
            r: Cursor::new(&bytes),
            reads: 0,
            seeks: 0,
        };
        let mut r = std::io::BufReader::with_capacity(8 * 1024, c);
        let f = read_frames(&mut r, 0, bytes.len() as u64, || None);
        assert!(f.complete());
        assert_eq!(f.read, n as u64);
        let c = r.into_inner();
        (c.reads, c.seeks)
    }

    #[test]
    fn the_frames_are_read_once_in_order() {
        // At most two reads a frame, however many sub-elements of 6 kB it
        // holds, and no seek but the first.
        let few = reads_for(20, 2);
        let many = reads_for(20, 100);
        let more = reads_for(20, 300);
        assert!(few.0 <= 2 * 20 + 1, "{few:?}");
        assert!(many.0 <= 2 * 20 + 1, "{many:?}");
        assert_eq!(more, many);
        assert_eq!((few.1, many.1), (1, 1));
    }

    #[test]
    fn a_segment_too_large_to_read_at_once_is_read_a_window_at_a_time() {
        let mut big = vec![bed(5), object(1), object(2)];
        big.extend(vec![pcm(); MAX_SEGMENT as usize / 6000 + 1]);
        big.push(dlc());
        assert!(frame_of(&big).len() as u64 > MAX_SEGMENT);
        let f = walk_frames(&[vec![bed(5), pcm()], big, vec![bed(6), pcm()]]);
        assert!(f.complete(), "{f:?}");
        assert_eq!(f.read, 3);
        assert_eq!(f.most_objects.map(|o| (o.frame, o.count)), Some((1, 2)));
        assert_eq!(f.dlc.map(|b| (b.frame, b.count)), Some((1, 1)));
        assert_eq!(
            f.bed_meta.map(|b| (b.frame, b.meta_ids)),
            Some((2, vec![6]))
        );
    }

    #[test]
    fn a_sub_element_past_its_frame_makes_the_frame_not_whole() {
        // SubElementCount 2, one sub-element.
        let mut bytes = frame_of(&[bed(1)]);
        bytes[15] = 2;
        let f = walk(&bytes);
        assert_eq!(f.read, 0);
        assert!(f.broken.unwrap().why.contains("sub-element (2 of 2)"));
        // A sub-element whose size runs past the element.
        let mut bytes = frame_of(&[bed(1)]);
        bytes[17] = 0x40;
        assert!(walk(&bytes).broken.unwrap().why.contains("runs past"));
        // A BedDefinition with no room for its MetaID.
        let bytes = frame_of(&[sub(element_id::BED_DEFINITION, &[])]);
        assert!(walk(&bytes).broken.unwrap().why.contains("MetaID"));
    }

    /// §5.6.1 (2026: §5.6.2): no AudioDataDLC.
    #[test]
    fn only_pcm_audio_data() {
        let expect = [
            (E19, "ST2067-201:2019:5.6.1/AudioDataNotPCM"),
            (E21, "ST2067-201:2021:5.6.1/AudioDataNotPCM"),
            (E26, "ST2067-201:2026:5.6.2/AudioDataNotPCM"),
        ];
        for (ed, code) in expect {
            assert!(subs(&[vec![pcm()], vec![pcm()]], None, ed).is_empty());
            assert_eq!(subs(&[vec![pcm()], vec![pcm(), dlc()]], None, ed), [code]);
            let f = walk_frames(&[vec![pcm()], vec![dlc()], vec![dlc()]]);
            let found = check_iab_sub_elements(&f, None, None, Path::new("/iab.mxf"), ed);
            assert!(found[0].message.starts_with("Frame 2 of the IAB bitstream"));
            assert_eq!(
                found[0].location.offset,
                Some(frame_of(&[pcm()]).len() as u64)
            );
            assert_eq!(found[0].severity, crate::diagnostics::Severity::Error);
        }
    }

    /// §5.6.2.1 (2026: §5.6.3.2): the same BedDefinitions in every frame.
    #[test]
    fn the_same_beds_in_every_frame() {
        let expect = [
            (
                E19,
                "ST2067-201:2019:5.6.2.1/BedCountChanges",
                "ST2067-201:2019:5.6.2.1/BedMetaIDNotMatched",
            ),
            (
                E21,
                "ST2067-201:2021:5.6.2.1/BedCountChanges",
                "ST2067-201:2021:5.6.2.1/BedMetaIDNotMatched",
            ),
            (
                E26,
                "ST2067-201:2026:5.6.3.2/BedCountChanges",
                "ST2067-201:2026:5.6.3.2/BedMetaIDNotMatched",
            ),
        ];
        for (ed, count, meta) in expect {
            // In another order: matched by MetaID.
            assert!(subs(&[vec![bed(1), bed(2)], vec![bed(2), bed(1)]], None, ed).is_empty());
            // No bed at all, or one frame, is fine.
            assert!(subs(&[vec![], vec![]], None, ed).is_empty());
            assert!(subs(&[vec![bed(1), bed(1)]], None, ed).is_empty());
            assert_eq!(subs(&[vec![bed(1)], vec![]], None, ed), [count]);
            assert_eq!(
                subs(
                    &[vec![bed(1)], vec![bed(1)], vec![bed(1), bed(2)]],
                    None,
                    ed
                ),
                [count]
            );
            assert_eq!(subs(&[vec![bed(1)], vec![bed(2)]], None, ed), [meta]);
            // Two with one MetaID: each has two matches in the other frame.
            assert_eq!(
                subs(&[vec![bed(1), bed(1)], vec![bed(1), bed(1)]], None, ed),
                [meta]
            );
            assert_eq!(
                subs(&[vec![bed(1), bed(2)], vec![bed(1), bed(1)]], None, ed),
                [meta]
            );
            let f = walk_frames(&[vec![bed(1)], vec![bed(1)], vec![bed(2)]]);
            let found = check_iab_sub_elements(&f, None, None, Path::new("/iab.mxf"), ed);
            assert_eq!(
                found[0].message,
                "The bed definitions of frame 3 of the IAB bitstream do not match those of frame 1 \
                 one to one by MetaID."
            );
            let f = walk_frames(&[vec![bed(1)], vec![]]);
            let found = check_iab_sub_elements(&f, None, None, Path::new("/iab.mxf"), ed);
            assert_eq!(
                found[0].message,
                "Frame 2 of the IAB bitstream has 0 bed definition(s), but frame 1 has 1."
            );
        }
    }

    /// 2026 §5.8.2: IABMaxObjectCount is the most ObjectDefinitions.
    #[test]
    fn max_object_count_is_the_most_objects() {
        use crate::diagnostics::Severity::{Error, Warning};
        let frames = [vec![object(1)], vec![object(1), object(2)], vec![]];
        for ed in [E19, E21] {
            assert!(subs(&frames, Some(0), ed).is_empty());
        }
        assert!(subs(&frames, Some(2), E26).is_empty());
        assert!(subs(&frames, None, E26).is_empty());
        let f = walk_frames(&frames);
        let found = check_iab_sub_elements(&f, Some(1), None, Path::new("/iab.mxf"), E26);
        assert_eq!(
            codes_of(&found),
            ["ST2067-201:2026:5.8.2/MaxObjectCountExceeded"]
        );
        assert_eq!(found[0].severity, Error);
        assert_eq!(
            found[0].message,
            "The IAB descriptor's Max Object Count is 1, but frame 2 of the bitstream holds 2 \
             objects."
        );
        let found = check_iab_sub_elements(&f, Some(5), None, Path::new("/iab.mxf"), E26);
        assert_eq!(
            codes_of(&found),
            ["ST2067-201:2026:5.8.2/MaxObjectCountAboveFrames"]
        );
        assert_eq!(found[0].severity, Warning);
        // Not every frame read: the most is not known.
        let mut cut = f.clone();
        cut.rest = Some("limits".into());
        assert!(check_iab_sub_elements(&cut, Some(5), None, Path::new("/iab.mxf"), E26).is_empty());
        assert_eq!(
            codes_of(&check_iab_sub_elements(
                &cut,
                Some(1),
                None,
                Path::new("/iab.mxf"),
                E26
            )),
            ["ST2067-201:2026:5.8.2/MaxObjectCountExceeded"]
        );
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
                "The IAB Track Files of one Virtual Track are coded differently: 48 kHz, 24 \
                 bits, 24 fps and 96 kHz, 24 bits, 24 fps."
            );
            assert!(
                found[0]
                    .detail
                    .as_deref()
                    .is_some_and(|d| d.contains("a.mxf (48 kHz") && d.contains("b.mxf (96 kHz")),
                "{:?}",
                found[0].detail
            );
            // A Track File not read is left out.
            let only_a = HashMap::from([(id(a), (PathBuf::from("/a.mxf"), 0, h(0, 1, 0)))]);
            assert!(check_virtual_tracks(&cpl, &only_a, ed).is_empty());
        }
    }

    fn sub_codes(frames: &[Vec<Vec<u8>>], ed: St2067_201Edition) -> Vec<String> {
        subs(frames, None, ed)
    }

    #[test]
    fn the_fields_of_beds_and_objects_are_read() {
        let b = Def::bed(300)
            .use_case(0xff)
            .channels(&[0, 14, 15, 300])
            .ad(0x02, Some(b"Dialog"));
        let o = Def::object(1000).use_case(0xff).ad(0x04, None);
        let f = walk_frames(&[
            vec![b.build(), o.build(), pcm()],
            vec![b.build(), o.build()],
        ]);
        assert!(f.complete(), "{f:?}");
        assert_eq!(f.first_beds.as_deref(), Some(&[300][..]));
        assert_eq!(
            f.first_bed_fields,
            [Definition {
                meta_id: 300,
                use_case: Some(0xff),
                channels: vec![0, 14, 15, 300],
                audio_description: 0x82,
                audio_description_text: Some(b"Dialog".to_vec()),
            }]
        );
        assert_eq!(f.most_objects.map(|o| o.count), Some(1));
        assert_eq!(
            (&f.bed_fields, &f.bed_description, &f.object_fields),
            (&None, &None, &None)
        );
        assert_eq!(
            (&f.remap, &f.child_used, &f.child_present, &f.conditional),
            (&None, &None, &None, &None)
        );
        // At 48 fps an object has 4 pan sub-blocks.
        let mut o4 = Def::object(1);
        o4.blocks = 4;
        let mut bytes = frame_of(&[o4.build()]);
        // Preamble (5 bytes), tag and length (5), ElementID, ElementSize,
        // Version, the codes.
        let codes = 13;
        assert_eq!(bytes[codes], 0x10);
        bytes[codes] = 0x13;
        assert!(walk(&bytes).complete());
        // With 8, the same bytes run past the element.
        bytes[codes] = 0x10;
        assert!(walk(&bytes).broken.unwrap().why.contains("fields run past"));
    }

    /// §5.6.2.1 (2026: §5.6.3.2): beds with one MetaID agree; 2026 also on
    /// the audio description.
    #[test]
    fn beds_with_one_meta_id_agree() {
        let a = Def::bed(1).channels(&[1, 2]);
        let expect = [
            (E19, "ST2067-201:2019:5.6.2.1/BedFieldsDiffer"),
            (E21, "ST2067-201:2021:5.6.2.1/BedFieldsDiffer"),
            (E26, "ST2067-201:2026:5.6.3.2/BedFieldsDiffer"),
        ];
        for (ed, code) in expect {
            assert!(sub_codes(&[vec![a.build()], vec![a.build()]], ed).is_empty());
            for b in [
                a.clone().channels(&[1]),
                a.clone().channels(&[2, 1]),
                a.clone().use_case(0xff),
            ] {
                let frames = [vec![a.build()], vec![a.build()], vec![b.build()]];
                assert_eq!(sub_codes(&frames, ed), [code], "{ed:?}");
            }
            // Another use case, both conditional.
            let c1 = a.clone().use_case(0xff);
            let c2 = a.clone().use_case(0x01);
            let found = check_iab_sub_elements(
                &walk_frames(&[vec![c1.build()], vec![c2.build()]]),
                None,
                None,
                Path::new("/iab.mxf"),
                ed,
            );
            let hit = found.iter().find(|i| i.code == code).unwrap();
            assert_eq!(
                hit.message,
                "Bed MetaID 1 in frame 2 of the IAB bitstream differs from frame 1: BedUseCase."
            );
            assert_eq!(hit.severity, crate::diagnostics::Severity::Error);
            // The audio description: 2026 only.
            let d = a.clone().ad(0x02, None);
            let t = a.clone().ad(0x01, Some(b"x"));
            for other in [d, t] {
                let frames = [vec![a.build()], vec![other.build()]];
                if ed == E26 {
                    assert_eq!(sub_codes(&frames, ed), [code]);
                } else {
                    assert!(sub_codes(&frames, ed).is_empty(), "{ed:?}");
                }
            }
        }
        // 2026: the first frame that differs, of either kind.
        let frames = [
            vec![a.build()],
            vec![a.clone().ad(0x02, None).build()],
            vec![a.clone().channels(&[1]).build()],
        ];
        let f = walk_frames(&frames);
        let found = check_iab_sub_elements(&f, None, None, Path::new("/iab.mxf"), E26);
        assert!(
            found[0].message.contains("in frame 2"),
            "{}",
            found[0].message
        );
        let found = check_iab_sub_elements(&f, None, None, Path::new("/iab.mxf"), E19);
        assert!(
            found[0].message.contains("in frame 3"),
            "{}",
            found[0].message
        );
    }

    /// 2026 §5.6.3.5: objects with one MetaID agree.
    #[test]
    fn objects_with_one_meta_id_agree() {
        let a = Def::object(7).use_case(0xff).ad(0x02, Some(b"VO"));
        for b in [
            Def::object(7).ad(0x02, Some(b"VO")),
            a.clone().ad(0x04, Some(b"VO")),
            a.clone().ad(0x02, Some(b"V")),
            a.clone().ad(0x02, None),
        ] {
            let frames = [vec![a.build(), Def::object(8).build()], vec![b.build()]];
            assert_eq!(
                sub_codes(&frames, E26),
                ["ST2067-201:2026:5.6.3.5/ObjectFieldsDiffer"]
            );
            for ed in [E19, E21] {
                assert!(sub_codes(&frames, ed).is_empty());
            }
        }
        assert!(sub_codes(&[vec![a.build()], vec![a.build()]], E26).is_empty());
        let frames = [
            vec![a.build()],
            vec![a.clone().ad(0x04, Some(b"VO")).build()],
        ];
        let found = check_iab_sub_elements(&walk_frames(&frames), None, None, Path::new("/i"), E26);
        assert_eq!(
            found[0].message,
            "Object MetaID 7 in frame 2 of the IAB bitstream differs from frame 1: \
             AudioDescription."
        );
    }

    /// §5.6.2.1 (2026: §5.6.3.2): no child of a definition; §5.6.2.2
    /// (§5.6.3.3) no BedRemap; §5.6.2.3 (§5.6.3.4) conditional only with
    /// Always Use.
    #[test]
    fn definitions_nest_nothing() {
        use crate::diagnostics::Severity::{Error, Warning};
        let codes = [
            (
                E19,
                "ST2067-201:2019:5.6.2.1/DefinitionChildUsed",
                "ST2067-201:2019:5.6.2.1/DefinitionChildPresent",
                "ST2067-201:2019:5.6.2.2/BedRemapPresent",
                "ST2067-201:2019:5.6.2.3/ConditionalNotAlwaysUse",
                "ST2067-201:2019:5.6.2.3/ConditionalUseCaseUnlisted",
            ),
            (
                E21,
                "ST2067-201:2021:5.6.2.1/DefinitionChildUsed",
                "ST2067-201:2021:5.6.2.1/DefinitionChildPresent",
                "ST2067-201:2021:5.6.2.2/BedRemapPresent",
                "ST2067-201:2021:5.6.2.3/ConditionalNotAlwaysUse",
                "ST2067-201:2021:5.6.2.3/ConditionalUseCaseUnlisted",
            ),
            (
                E26,
                "ST2067-201:2026:5.6.3.2/DefinitionChildUsed",
                "ST2067-201:2026:5.6.3.2/DefinitionChildPresent",
                "ST2067-201:2026:5.6.3.3/BedRemapPresent",
                "ST2067-201:2026:5.6.3.4/ConditionalNotAlwaysUse",
                "ST2067-201:2026:5.6.3.4/ConditionalUseCaseUnlisted",
            ),
        ];
        let remap = sub(element_id::BED_REMAP, &[0x05, 0x01]);
        let zone = sub(element_id::OBJECT_ZONE_DEFINITION19, &[0x00; 4]);
        let user = sub(0x101, &[1, 2]);
        for (ed, used, present, remap_code, cond, unlisted) in codes {
            let (used, present, remap_code, cond, unlisted) = (
                used.to_string(),
                present.to_string(),
                remap_code.to_string(),
                cond.to_string(),
                unlisted.to_string(),
            );
            let one = |d: Def| sub_codes(&[vec![d.build()]], ed);
            // Not conditional, or another UseCase: used on every reading.
            assert_eq!(
                one(Def::bed(1).child(Def::bed(2).build())),
                vec![used.clone()]
            );
            assert_eq!(
                one(Def::object(1).child(Def::object(2).build())),
                vec![used.clone()]
            );
            assert_eq!(
                one(Def::bed(1).child(Def::bed(2).use_case(0x01).build())),
                [used.clone(), cond.clone()]
            );
            assert_eq!(one(Def::object(1).child(zone.clone())), vec![used.clone()]);
            // Always Use, or a child a decoder ignores: a Warning.
            assert_eq!(
                one(Def::bed(1).child(Def::bed(2).use_case(0xff).build())),
                vec![present.clone()]
            );
            assert_eq!(one(Def::bed(1).child(user.clone())), vec![present.clone()]);
            assert_eq!(
                one(Def::object(1).child(Def::bed(2).build())),
                vec![present.clone()]
            );
            // A BedRemap: in a bed, in a nested bed, in the frame itself.
            assert_eq!(
                one(Def::bed(1).child(remap.clone())),
                vec![remap_code.clone()]
            );
            assert_eq!(
                one(Def::bed(1).child(Def::bed(2).use_case(0xff).child(remap.clone()).build())),
                [present.clone(), remap_code.clone()]
            );
            assert_eq!(
                sub_codes(&[vec![remap.clone()]], ed),
                vec![remap_code.clone()]
            );
            // Conditional beds and objects at the top: only Always Use.
            assert!(one(Def::bed(1).use_case(0xff)).is_empty());
            assert!(one(Def::object(1).use_case(0xff)).is_empty());
            assert_eq!(one(Def::bed(1).use_case(0x01)), vec![cond.clone()]);
            assert_eq!(one(Def::object(1).use_case(0x30)), vec![cond.clone()]);
            // Every code ST 2098-2 Table 1 lists is an Error; a code it does
            // not list (a decoder ignores it) a Warning.
            for u in (0x01..=0x06).chain(0x30..=0x32) {
                assert_eq!(one(Def::bed(1).use_case(u)), vec![cond.clone()], "{u:02X}");
            }
            for u in [0x00, 0x07, 0x2f, 0x33, 0x40, 0xfe] {
                assert_eq!(
                    one(Def::bed(1).use_case(u)),
                    vec![unlisted.clone()],
                    "{u:02X}"
                );
            }
            assert_eq!(one(Def::object(1).use_case(0x40)), vec![unlisted.clone()]);
            // Nested with an unlisted code: never activated, so a Warning
            // on both counts.
            assert_eq!(
                one(Def::bed(1).child(Def::bed(2).use_case(0x40).build())),
                [present.clone(), unlisted.clone()]
            );
            assert_eq!(
                one(Def::object(1).child(Def::object(2).use_case(0x07).build())),
                [present.clone(), unlisted.clone()]
            );
            // A listed code and an unlisted one: both reported.
            assert_eq!(
                sub_codes(
                    &[vec![
                        Def::bed(1).use_case(0x40).build(),
                        Def::bed(2).use_case(0x01).build()
                    ]],
                    ed
                ),
                [cond.clone(), unlisted.clone()]
            );

            let f = walk_frames(&[
                vec![Def::bed(1).build()],
                vec![Def::bed(1).child(Def::bed(2).build()).build()],
            ]);
            let found = check_iab_sub_elements(&f, None, None, Path::new("/i"), ed);
            assert_eq!(found[0].severity, Error);
            assert_eq!(
                found[0].message,
                "Frame 2 of the IAB bitstream nests an element in a bed or object definition."
            );
            assert!(found[0].detail.as_deref().unwrap().contains(
                "IAFrame 2 holds a BedDefinition with MetaID 2 in the BedDefinition with MetaID 1."
            ));
            let f = walk_frames(&[vec![Def::bed(1).child(user.clone()).build()]]);
            let found = check_iab_sub_elements(&f, None, None, Path::new("/i"), ed);
            assert_eq!(found[0].severity, Warning);
            let f = walk_frames(&[vec![Def::object(1).use_case(2).build()]]);
            let found = check_iab_sub_elements(&f, None, None, Path::new("/i"), ed);
            assert_eq!(found[0].severity, Error);
            assert!(found[0]
                .detail
                .as_deref()
                .unwrap()
                .contains("the ObjectDefinition with MetaID 1, with UseCase 02h"));
            let f = walk_frames(&[vec![Def::bed(1).use_case(0x40).build()]]);
            let found = check_iab_sub_elements(&f, None, None, Path::new("/i"), ed);
            assert_eq!(found[0].severity, Warning);
            assert!(found[0]
                .detail
                .as_deref()
                .unwrap()
                .contains("the BedDefinition with MetaID 1, with UseCase 40h"));
            let f = walk_frames(&[vec![Def::bed(1)
                .child(Def::bed(2).use_case(0x40).build())
                .build()]]);
            let found = check_iab_sub_elements(&f, None, None, Path::new("/i"), ed);
            assert!(found.iter().all(|i| i.severity == Warning), "{found:?}");
        }
    }

    #[test]
    fn a_definition_that_cannot_be_read_makes_the_frame_not_whole() {
        let why = |subs: Vec<Vec<u8>>| walk_frames(&[subs]).broken.map(|b| b.why);
        // Fields cut short: the ElementSize holds the MetaID only.
        let cut = |d: Def, keep: usize| {
            let full = d.build();
            let mut k = 0;
            plex8(&full, &mut k);
            plex8(&full, &mut k);
            sub(d.id, &full[k..k + keep])
        };
        let b = Def::bed(1).channels(&[1, 2, 3]).ad(1, Some(b"text"));
        for keep in [1, 3, 9, 20] {
            assert!(
                why(vec![cut(b.clone(), keep)])
                    .unwrap()
                    .contains("BedDefinition whose fields run past its end"),
                "{keep}"
            );
        }
        assert!(why(vec![cut(Def::object(1), 5)])
            .unwrap()
            .contains("ObjectDefinition whose fields run past its end"));
        // A nested element past the end of its parent.
        let mut d = Def::bed(1).child(Def::bed(2).build()).build();
        let last = d.len() - 1;
        d.truncate(last);
        d[1] -= 1;
        assert!(why(vec![d])
            .unwrap()
            .contains("in the BedDefinition with MetaID 1"));
        // SubElementCount 1, no child.
        let mut d = Def::bed(1).build();
        *d.last_mut().unwrap() = 1;
        assert!(why(vec![d]).unwrap().contains("child 1 of 1"));
        // Plex(8) escapes all the way up: no MetaID.
        let d = sub(
            element_id::BED_DEFINITION,
            &[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
        );
        assert!(why(vec![d]).is_some());
    }

    #[test]
    fn objects_at_a_reserved_frame_rate_are_counted_not_read() {
        // Frame 1 at FrameRate code 10 (reserved): its objects' pan
        // sub-blocks cannot be counted. Frame 2 at 24 fps.
        let reserved = |mut bytes: Vec<u8>| {
            bytes[13] = 0x1a;
            bytes
        };
        let bytes = [
            reserved(frame_of(&[
                Def::object(1).use_case(0x01).build(),
                Def::object(2).build(),
            ])),
            frame_of(&[Def::object(1).use_case(0x02).build()]),
        ]
        .concat();
        let f = walk(&bytes);
        assert!(f.complete(), "{f:?}");
        assert_eq!(f.read, 2);
        let n = f.objects_not_read.unwrap();
        assert_eq!((n.frame, n.count), (0, 1));
        // Counted, so the object count rules still see every frame.
        assert_eq!(f.most_objects.unwrap().count, 2);
        // The fields of frame 2 are read: its object is conditional.
        assert_eq!(f.conditional.as_ref().unwrap().frame, 1);
        assert!(f.object_fields.is_none());
        let codes = codes_of(&check_iab_sub_elements(
            &f,
            Some(2),
            None,
            Path::new("/i"),
            E26,
        ));
        assert_eq!(codes, ["ST2067-201:2026:5.6.3.4/ConditionalNotAlwaysUse"]);
        // Not a broken frame; a notice says what was not checked, and does
        // not report the code itself.
        assert!(f.broken.is_none());
        let notice = not_read_notice(&f, Path::new("/iab.mxf")).unwrap();
        assert_eq!(
            notice.message,
            "Skipped the IAB object checks of some frames of 'iab.mxf'."
        );
        assert!(notice
            .detail
            .as_deref()
            .unwrap()
            .contains("In 1 frame(s), first frame 1, the FrameRate code is reserved code 10"));
        // Beds are read at any FrameRate code.
        let f = walk(&reserved(frame_of(&[Def::bed(1).use_case(0x01).build()])));
        assert!(f.complete() && f.objects_not_read.is_none());
        assert!(f.conditional.is_some());
    }

    fn channel(meta: u32, ch: u32, ad: u8, text: Option<&str>) -> IabChannelSub {
        IabChannelSub {
            bed_meta_id: Some(meta),
            channel_id: Some(ch),
            audio_description: Some(ad),
            audio_description_text: text.map(String::from),
        }
    }

    /// 2026 §5.10.2 and Annex E.1: an IAB Channel SubDescriptor per bed
    /// channel, repeating its metadata.
    #[test]
    fn a_channel_sub_descriptor_for_each_bed_channel() {
        let f = walk_frames(&[vec![
            Def::bed(1).channels(&[0, 1]).ad(2, Some(b"FX")).build(),
            Def::bed(2).channels(&[4]).build(),
            object(9),
        ]]);
        let ok = vec![
            channel(1, 0, 0x82, Some("FX")),
            channel(1, 1, 0x82, Some("FX")),
            channel(2, 4, 1, None),
        ];
        let run = |subs: &[IabChannelSub], ed| {
            check_iab_channel_sub_descriptors(&f, subs, Path::new("/i"), ed)
        };
        assert!(run(&ok, E26).is_empty());
        for ed in [E19, E21] {
            assert!(run(&[], ed).is_empty());
        }
        let code = "ST2067-201:2026:5.10.2/IabChannelSubDescriptorsNotPerChannel";
        let none = run(&[], E26);
        assert_eq!(codes_of(&none), [code]);
        assert_eq!(none[0].severity, crate::diagnostics::Severity::Warning);
        assert_eq!(
            none[0].message,
            "The IAB Channel SubDescriptors do not match the bed channels of the bitstream one to \
             one: 3 without one."
        );
        let detail = |i: &[ValidationIssue]| i[0].detail.clone().unwrap();
        assert!(detail(&none).contains(
            "3 bed channel(s) have none (MetaID 1 ChannelID 0; MetaID 1 ChannelID 1; MetaID 2 \
             ChannelID 4)"
        ));
        let mut twice = ok.clone();
        twice.push(channel(2, 4, 1, None));
        assert!(detail(&run(&twice, E26)).contains("more than one (MetaID 2 ChannelID 4)"));
        let mut unlike = ok.clone();
        unlike[0].audio_description_text = Some("SFX".into());
        assert!(run(&unlike, E26)[0]
            .message
            .ends_with("1 with another description."));
        let mut extra = ok.clone();
        extra.push(channel(3, 0, 1, None));
        assert!(detail(&run(&extra, E26))
            .contains("match no channel of a BedDefinition (IABBedMetaID 3 IABChannelID 0)"));
        // No bed, no SubDescriptor: nothing to repeat.
        let f = walk_frames(&[vec![object(1)]]);
        assert!(check_iab_channel_sub_descriptors(&f, &[], Path::new("/i"), E26).is_empty());
    }

    /// The Atmos sample of the test data: every frame and definition is
    /// read, nothing is reported, and the file is read about once (as
    /// many reads as before the definitions were parsed).
    #[test]
    fn the_atmos_sample_reads_cleanly() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/IAB/CompleteIMP/meridian_2398_Atmos_20190603_first10s.mxf");
        let Ok(file) = std::fs::File::open(&p) else {
            return;
        };
        let c = Counting {
            r: file,
            reads: 0,
            seeks: 0,
        };
        let mut r = std::io::BufReader::with_capacity(8 * 1024, c);
        let f = read_iab_frames(&mut r, false, || None).unwrap();
        assert!(f.complete());
        assert_eq!(f.read, 240);
        assert_eq!(f.first_bed_fields.len(), 1);
        assert_eq!(f.first_bed_fields[0].channels.len(), 10);
        for ed in EDITIONS {
            assert!(check_iab_sub_elements(&f, None, None, &p, ed).is_empty());
        }
        assert!(r.into_inner().reads <= 491);
    }
}
