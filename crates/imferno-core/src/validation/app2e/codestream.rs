//! The checks that read the JPEG 2000 codestream of an Image Track File:
//! the first frame's main header and tile-part headers
//! ([`crate::mxf::j2k`]), against the edition's text and against the
//! Track File's own descriptors.
//!
//! - each frame is one codestream (ST 2067-20 §5.1.4.1, ST 2067-21:2020
//!   and 2023 §5.5.1, 2026 §6.5.1);
//! - the JPEG 2000 Picture Sub Descriptor holds the main header's values
//!   (Image Track Files conform to ST 422: ST 2067-20 §6.1.2, ST
//!   2067-21:2020 and 2023 §6.1.1, 2026 §7.1.2);
//! - ComponentDepth is the pixel bit depth used (ST 2067-20 §6.1.2.3.1,
//!   ST 2067-21:2020 and 2023 §6.4.1, 2026 §7.4.1);
//! - the header of the Track File: a JPEG 2000 sub-descriptor, a CDCI or
//!   RGBA descriptor, the ST 422 wrapping mode P1 or I1, and the element
//!   numbers of the picture element keys (ST 2067-20 §6.1.2 and
//!   §6.1.2.4.1, ST 2067-21:2020 and 2023 §6.1.1 and §6.5.1, 2026 §7.1.2
//!   and §7.5.1);
//! - StoredWidth and StoredHeight, 4:4:4 and 4:2:2 sampling, Y' first and
//!   an even number of lines in each interlaced frame, against the SIZ of
//!   each codestream (ST 2067-20 §6.1.2.1.2, §5.1.3.9, §5.1.4.2,
//!   §5.1.3.3; ST 2067-21:2020 and 2023 §6.2.1.1, §5.2.2.8, §5.5.3,
//!   §5.2.2.4; 2026 §7.2.1.2, §6.2.3.8, §6.5.3, §6.2.3.4);
//! - the HT-J2K constraints table (2023 Annex I, 2026 Annex H) on the
//!   codestream: the rows the sub-descriptor also carries
//!   (`HtCodestreamConstraints`, with COC and RGN), the TLM, POC and PPM
//!   markers, the tile-parts and the MAGB_P of Ccap15 against Tables
//!   I.2 / I.3 / H.2;
//! - from 2020 on, the JPEG 2000 profile the Rsiz names (ISO/IEC 15444-1,
//!   [`super::profile`]): against the edition's JPEG 2000 table (2020 and
//!   2023 §5.5.2 Table 6, 2026 §6.5.2 Table 5), against the codestream
//!   restrictions of the profile, and against the Picture Essence Coding
//!   of the Track File's descriptor (2020 and 2023 §6.2.5, 2026 §7.2.5);
//! - from 2020 on, the maximum components sampling rate and compressed
//!   bit rate of the operating level the Rsiz names, at the Track File's
//!   frame rate (same clauses as the table).

use std::path::PathBuf;

use super::profile::{self, Coding, LabelCoding, Table};
use super::{parse_hex_bytes, App2E, App2EEdition, MaybeIssue};
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_21;
use crate::cpl::{
    J2KCcapi, J2KComponentSizing, J2KExtendedCapabilities, JPEG2000SubDescriptor,
    PictureComponentSizing,
};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::j2k::{self, Codestream};
use crate::mxf::sadm_track_file::Node;

/// What the package read of an Image Track File for the codestream checks:
/// the header's descriptor, and the codestream of every picture element
/// (each frame, or each field of an interlaced picture), grouped by what
/// the checks see of them.
#[derive(Debug, Clone)]
pub struct ImageEssence {
    pub path: PathBuf,
    /// The File Descriptor of the Track File header (CDCI or RGBA).
    pub descriptor: Option<Node>,
    /// The picture elements read, in groups that get the same findings,
    /// in the order of their first element. The first group holds the
    /// first picture element; it is the only one when no element was
    /// found (a count of 0).
    pub frames: Vec<Frames>,
    /// How many picture elements were read.
    pub elements: u64,
    /// Why the picture elements after those read were not read; `None`
    /// when every one was.
    pub rest: Option<String>,
    /// For each picture element read, in file order: the group of
    /// [`Self::frames`] it is in, the size in bytes of its codestream (SOC
    /// to EOC, without bytes after it; 0 when it was not read), and the
    /// byte offset of its picture element (or encrypted triplet).
    pub sizes: Vec<(u32, u32, u64)>,
    /// The Edit Rate of the Track File's Essence Track, as (numerator,
    /// denominator): its frame rate (ST 422 Table A.1, P1 and I1).
    pub edit_rate: Option<(u64, u64)>,
    /// The Essence Element Numbers (key byte 16) the keys of the picture
    /// elements read carry, in the order they first appear (at most 256;
    /// encrypted triplets not counted).
    pub numbers: Vec<ElementNumber>,
    /// The largest Essence Element Count (key byte 14) of those keys.
    pub element_count: u8,
}

/// One Essence Element Number of the picture elements of an Image Track
/// File (see [`ImageEssence::numbers`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementNumber {
    /// The number (key byte 16).
    pub number: u8,
    /// The first picture element that carries it, counted from 0.
    pub first: u64,
    /// The byte offset of that element.
    pub at: u64,
    /// How many picture elements carry it.
    pub count: u64,
}

/// Picture elements of an Image Track File whose codestreams get the same
/// findings: one shape ([`Codestream::same_shape`]), or all not one codestream,
/// or all not read.
#[derive(Debug, Clone)]
pub struct Frames {
    /// The number of the first of them, counted from 0 in file order.
    pub first: u64,
    /// The byte offset of its picture element (or encrypted triplet).
    pub at: Option<u64>,
    /// The key of its picture element; `None` for an encrypted triplet.
    pub key: Option<[u8; 16]>,
    /// How many picture elements the group holds.
    pub count: u64,
    /// The codestream of the first of them, or why it was not read.
    pub codestream: Frame,
}

/// What the package read of one picture element of an Image Track File.
#[derive(Debug, Clone)]
pub enum Frame {
    /// Its codestream.
    Read(Codestream),
    /// Why its picture element is not one codestream
    /// (FrameNotOneCodestream).
    NotOneCodestream(String),
    /// Why imferno did not read it: the codestream rules did not run
    /// (IMFERNO CodestreamNotChecked).
    NotRead(String),
    /// Encrypted, and not plaintext: the codestream rules did not run, as
    /// IMFERNO EncryptedEssenceNotChecked says; the header metadata is
    /// checked.
    Encrypted,
}

impl Frame {
    /// What [`j2k::parse`] gives for the picture element `frame`.
    pub fn parse(frame: &[u8]) -> Self {
        Self::from_parsed(j2k::parse(frame))
    }

    fn from_parsed(parsed: Result<Codestream, j2k::ParseError>) -> Self {
        match parsed {
            Ok(cs) => Self::Read(cs),
            Err(j2k::ParseError::Broken(why)) => Self::NotOneCodestream(why),
            Err(j2k::ParseError::Limit(why)) => {
                Self::NotRead(format!("its codestream is past what imferno reads: {why}"))
            }
        }
    }
}

/// Most groups of picture elements of different shapes kept for one Track
/// File. Frames of one coding have one shape; past this many the rest of
/// the file is not read (CodestreamNotChecked says so).
pub const MAX_SHAPES: usize = 1024;

/// Most bytes of codestream headers kept for one Track File, over the
/// groups of all its shapes ([`Codestream::kept_bytes`]); past this the
/// rest of the file is not read (CodestreamNotChecked says so).
pub const MAX_KEPT_BYTES: usize = 64 << 20;

/// How the codestreams of an Image Track File are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrapped {
    /// In plain essence elements.
    Plain,
    /// In encrypted triplets whose plaintext is readable (frame
    /// integrity, ST 2067-2 §5.2.4): every triplet when the Cryptographic
    /// Context names no cipher (`no_cipher`), else each whose Plaintext
    /// Offset is its Source Length.
    Plaintext { no_cipher: bool },
}

/// The codestream groups of the picture elements of the Track File `r`
/// reads: only the main header and tile-part headers of each are read
/// ([`j2k::parse_at`]), one element at a time. Before each element after
/// the first, `stop` may give a reason to stop reading (a browser's read
/// limits): the walk then ends there, with that reason in
/// [`ImageEssence::rest`].
pub fn read_image_essence<R: std::io::Read + std::io::Seek>(
    r: &mut R,
    path: PathBuf,
    descriptor: Node,
    wrapped: Wrapped,
    stop: impl FnMut() -> Option<String>,
) -> ImageEssence {
    read_image_essence_kept(r, path, descriptor, wrapped, stop, MAX_KEPT_BYTES)
}

/// [`read_image_essence`], keeping at most `max_kept` bytes of codestream
/// headers.
fn read_image_essence_kept<R: std::io::Read + std::io::Seek>(
    r: &mut R,
    path: PathBuf,
    descriptor: Node,
    wrapped: Wrapped,
    mut stop: impl FnMut() -> Option<String>,
    max_kept: usize,
) -> ImageEssence {
    let mut e = ImageEssence {
        path,
        descriptor: Some(descriptor),
        frames: Vec::new(),
        elements: 0,
        rest: None,
        sizes: Vec::new(),
        edit_rate: None,
        numbers: Vec::new(),
        element_count: 0,
    };
    // The groups by the hash of their shape: `None` for the group of the
    // elements that are not one codestream, `Some(1)` for all those not read
    // (one group together), else the shape hash of a codestream. The
    // codestream itself is kept once, in its group.
    let mut shapes: std::collections::HashMap<Option<u64>, Vec<usize>> =
        std::collections::HashMap::new();
    let mut groups = 0usize;
    let mut kept = 0usize;
    let walked = crate::mxf::partitions::essence_elements_each(r, |r, item| {
        if let Some(why) = (e.elements > 0).then(&mut stop).flatten() {
            e.rest = Some(why);
            return false;
        }
        use crate::mxf::partitions::EssenceItem;
        let (at, key, frame, len) = match item {
            EssenceItem::Element {
                at,
                key,
                value_at,
                len,
            } => (
                at,
                Some(key),
                Frame::from_parsed(j2k::parse_at(r, value_at, len)),
                len,
            ),
            EssenceItem::Triplet(t) => {
                let plain = matches!(wrapped, Wrapped::Plaintext { no_cipher: true })
                    || t.plaintext_offset == t.source_length;
                let frame = if !plain {
                    Frame::NotRead("its encrypted triplet holds enciphered bytes".into())
                } else if t.source_value_len < t.source_length.saturating_add(32) {
                    Frame::NotRead(
                        "its encrypted triplet's Encrypted Source Value is shorter than its \
                         Source Length"
                            .into(),
                    )
                } else {
                    Frame::from_parsed(j2k::parse_at(r, t.source_value_at + 32, t.source_length))
                };
                (t.at, None, frame, t.source_length)
            }
        };
        // The element numbers of picture element keys (ST 422 §6.1.3).
        if let Some(k) = key.filter(|k| k[12] & 0x0f == 0x05) {
            e.element_count = e.element_count.max(k[13]);
            match e.numbers.iter_mut().find(|n| n.number == k[15]) {
                Some(n) => n.count += 1,
                None => e.numbers.push(ElementNumber {
                    number: k[15],
                    first: e.elements,
                    at,
                    count: 1,
                }),
            }
        }
        // The size of the codestream, for the bit rate of the frames.
        let bytes = match &frame {
            Frame::Read(cs) => {
                u32::try_from(len.saturating_sub(cs.trailing as u64)).unwrap_or(u32::MAX)
            }
            _ => 0,
        };
        let (hash, size) = match &frame {
            Frame::Read(cs) => (Some(cs.shape_hash()), cs.kept_bytes()),
            Frame::NotOneCodestream(why) => (None, why.len()),
            Frame::NotRead(why) => (Some(1), why.len()),
            Frame::Encrypted => (Some(1), 0),
        };
        let same = |g: &Frames| match (&g.codestream, &frame) {
            (Frame::Read(a), Frame::Read(b)) => a.same_shape(b),
            (Frame::NotOneCodestream(_), Frame::NotOneCodestream(_)) => true,
            (Frame::NotRead(_) | Frame::Encrypted, Frame::NotRead(_) | Frame::Encrypted) => true,
            _ => false,
        };
        let bucket = shapes.entry(hash).or_default();
        if let Some(&g) = bucket.iter().find(|&&g| same(&e.frames[g])) {
            e.frames[g].count += 1;
            e.sizes.push((g as u32, bytes, at));
        } else {
            if groups >= MAX_SHAPES {
                e.rest = Some(format!(
                    "the codestreams of the frames read before it have more than {MAX_SHAPES} \
                     different headers, which is more than imferno keeps"
                ));
                return false;
            }
            if kept.saturating_add(size) > max_kept {
                e.rest = Some(format!(
                    "the headers of the codestreams of the frames read before it, kept once \
                     for each different header, take more than {} MiB, which is more than \
                     imferno keeps",
                    max_kept >> 20
                ));
                return false;
            }
            groups += 1;
            kept += size;
            e.sizes.push((e.frames.len() as u32, bytes, at));
            bucket.push(e.frames.len());
            e.frames.push(Frames {
                first: e.elements,
                at: Some(at),
                key,
                count: 1,
                codestream: frame,
            });
        }
        e.elements += 1;
        true
    });
    if let Err(why) = walked {
        e.rest.get_or_insert(why);
    }
    if e.frames.is_empty() {
        e.frames.push(Frames {
            first: 0,
            at: None,
            key: None,
            count: 0,
            codestream: Frame::NotRead(match e.rest.take() {
                Some(why) => format!("no picture element was found: {why}"),
                None => "the file has no picture element".into(),
            }),
        });
    }
    e
}

impl ImageEssence {
    /// An Image Track File of which one picture element was read: at
    /// `at`, with the key `key`.
    pub fn single(
        path: PathBuf,
        descriptor: Option<Node>,
        at: Option<u64>,
        key: Option<[u8; 16]>,
        codestream: Frame,
    ) -> Self {
        ImageEssence {
            path,
            descriptor,
            frames: vec![Frames {
                first: 0,
                at,
                key,
                count: 1,
                codestream,
            }],
            elements: 1,
            rest: None,
            sizes: Vec::new(),
            edit_rate: None,
            numbers: Vec::new(),
            element_count: 0,
        }
    }

    /// The group of the first picture element.
    fn first(&self) -> &Frames {
        &self.frames[0]
    }

    /// Where a finding about the picture elements `g` points: the first
    /// of them.
    fn location(&self, g: &Frames) -> Location {
        match g.at {
            Some(at) => Location::at_offset(self.path.clone(), at),
            None => Location::new().with_file(self.path.clone()),
        }
    }

    /// Whether each frame is two picture elements, one per field.
    fn fields(&self) -> bool {
        self.descriptor
            .as_ref()
            .and_then(|d| d.value("FrameLayout"))
            .is_some_and(|v| v.trim() == "SeparateFields")
    }

    /// Whether the descriptor states a FrameLayout at all.
    fn has_frame_layout(&self) -> bool {
        self.descriptor
            .as_ref()
            .and_then(|d| d.value("FrameLayout"))
            .is_some()
    }

    /// The name of picture element `n` (from 0): "frame 3", or "frame 3,
    /// field 2" for an interlaced picture; frames are numbered from 1.
    pub fn element_name(&self, n: u64) -> String {
        if self.fields() {
            format!("frame {}, field {}", n / 2 + 1, n % 2 + 1)
        } else {
            format!("frame {}", n + 1)
        }
    }

    /// What a picture element is called, in the plural.
    fn elements_name(&self) -> &'static str {
        if self.fields() {
            "fields"
        } else {
            "frames"
        }
    }

    /// The JPEG 2000 Picture Sub Descriptor of the header.
    fn sub(&self) -> Option<&Node> {
        self.descriptor
            .as_ref()?
            .subs_named("JPEG2000SubDescriptor")
            .next()
    }
}

/// The table B of APP2.HT.REV (2023 Table I.2, 2026 Table H.2) or
/// APP2.HT.IRV (2023 Table I.3) for Ssiz `ssiz`, SGcod.C `mct` and `levels`
/// decomposition levels; `None` for an Ssiz with no row, or IRV in 2026
/// (which limits B by rules of its own).
fn table_b(edition: App2EEdition, reversible: bool, ssiz: u8, mct: u8, levels: u8) -> Option<u16> {
    if reversible {
        let row: [u16; 3] = match ssiz {
            7 => [11, 12, 13],
            9 => [13, 14, 15],
            11 => [15, 16, 17],
            15 => [19, 20, 21],
            _ => return None,
        };
        // Columns: SGcod.C = 0 and NL <= 5; SGcod.C = 0 and NL > 5 or
        // SGcod.C = 1 and NL <= 5; SGcod.C = 1 and NL > 5.
        let col = match (mct != 0, levels > 5) {
            (false, false) => 0,
            (true, true) => 2,
            _ => 1,
        };
        return Some(row[col]);
    }
    if edition != App2EEdition::V2023 {
        return None;
    }
    let row: [u16; 2] = match ssiz {
        7 => [9, 9],
        9 => [11, 11],
        11 => [13, 14],
        15 => [17, 18],
        _ => return None,
    };
    Some(row[usize::from(mct != 0)])
}

/// The greatest common divisor of `a` and `b`.
fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The sub-descriptor model of the main header of `cs`, for the checks
/// the CPL copy of the sub-descriptor also gets.
fn as_sub_descriptor(cs: &Codestream) -> JPEG2000SubDescriptor {
    let s = &cs.siz;
    JPEG2000SubDescriptor {
        instance_id: None,
        rsiz: Some(u32::from(s.rsiz)),
        xsiz: Some(s.xsiz),
        ysiz: Some(s.ysiz),
        xo_siz: Some(s.xosiz),
        yo_siz: Some(s.yosiz),
        xt_siz: Some(s.xtsiz),
        yt_siz: Some(s.ytsiz),
        xto_siz: Some(s.xtosiz),
        yto_siz: Some(s.ytosiz),
        csiz: Some(s.components.len() as u32),
        coding_style_default: cs.main_segment(j2k::COD).map(hex),
        quantization_default: cs.main_segment(j2k::QCD).map(hex),
        j2c_layout: None,
        j2k_extended_capabilities: cs
            .capabilities()
            .map(|(pcap, ccap)| J2KExtendedCapabilities {
                pcap: Some(u64::from(pcap)),
                ccapi: Some(J2KCcapi { values: ccap }),
            }),
        picture_component_sizing: Some(PictureComponentSizing {
            components: s
                .components
                .iter()
                .map(|&(ssiz, xr, yr)| J2KComponentSizing {
                    ssiz: Some(u32::from(ssiz)),
                    xr_siz: Some(u32::from(xr)),
                    yr_siz: Some(u32::from(yr)),
                })
                .collect(),
        }),
    }
}

/// The items of the header's JPEG 2000 sub-descriptor `sub` that differ
/// from the main header of `cs`, as "Item: descriptor x, codestream y".
fn sub_descriptor_differences(sub: &Node, cs: &Codestream) -> Vec<String> {
    let mut out = Vec::new();
    let s = &cs.siz;
    let number = |name: &str| -> Option<u64> { sub.value(name)?.parse().ok() };
    for (name, value) in [
        ("Rsiz", u64::from(s.rsiz)),
        ("Xsiz", u64::from(s.xsiz)),
        ("Ysiz", u64::from(s.ysiz)),
        ("XOsiz", u64::from(s.xosiz)),
        ("YOsiz", u64::from(s.yosiz)),
        ("XTsiz", u64::from(s.xtsiz)),
        ("YTsiz", u64::from(s.ytsiz)),
        ("XTOsiz", u64::from(s.xtosiz)),
        ("YTOsiz", u64::from(s.ytosiz)),
        ("Csiz", s.components.len() as u64),
    ] {
        match (sub.value(name), number(name)) {
            (None, _) => {}
            (Some(_), Some(v)) if v == value => {}
            (Some(text), _) => out.push(format!("{name}: descriptor {text}, codestream {value}")),
        }
    }
    if let Some(pcs) = sub.child("PictureComponentSizing") {
        let field = |c: &Node, n: &str| c.value(n).and_then(|v| v.parse::<u32>().ok());
        let described: Vec<(Option<u32>, Option<u32>, Option<u32>)> = pcs
            .children
            .iter()
            .map(|c| (field(c, "Ssiz"), field(c, "XRSiz"), field(c, "YRSiz")))
            .collect();
        let coded: Vec<(Option<u32>, Option<u32>, Option<u32>)> = s
            .components
            .iter()
            .map(|&(a, b, c)| (Some(a.into()), Some(b.into()), Some(c.into())))
            .collect();
        if described != coded {
            let show = |v: &[(Option<u32>, Option<u32>, Option<u32>)]| {
                v.iter()
                    .map(|(a, b, c)| {
                        let f = |x: &Option<u32>| x.map_or("?".into(), |x| x.to_string());
                        format!("({}, {}, {})", f(a), f(b), f(c))
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            out.push(format!(
                "PictureComponentSizing (Ssiz, XRsiz, YRsiz): descriptor {}, codestream {}",
                show(&described),
                show(&coded)
            ));
        }
    }
    for (name, marker) in [
        ("CodingStyleDefault", j2k::COD),
        ("QuantizationDefault", j2k::QCD),
    ] {
        let Some(text) = sub.value(name) else {
            continue;
        };
        let coded = cs.main_segment(marker).map(hex);
        let described = parse_hex_bytes(text).map(|b| hex(&b));
        if described.is_none() || described != coded {
            out.push(format!(
                "{name}: descriptor {text}, codestream {} {}",
                j2k::marker_name(marker),
                coded.as_deref().unwrap_or("absent")
            ));
        }
    }
    if let Some(caps) = sub.child("J2KExtendedCapabilities") {
        let pcap = caps.value("Pcap").and_then(|v| v.parse::<u64>().ok());
        let ccap: Vec<Option<u16>> = caps
            .child("Ccapi")
            .map(|c| {
                c.children
                    .iter()
                    .map(|v| v.text.trim().parse().ok())
                    .collect()
            })
            .unwrap_or_default();
        let coded = cs.capabilities();
        let same = match &coded {
            Some((p, c)) => {
                pcap == Some(u64::from(*p))
                    && ccap.len() == c.len()
                    && ccap.iter().zip(c).all(|(a, b)| *a == Some(*b))
            }
            None => false,
        };
        if !same {
            out.push(format!(
                "J2KExtendedCapabilities: descriptor Pcap {}, Ccap {:?}, codestream {}",
                caps.value("Pcap").unwrap_or("absent"),
                ccap.iter()
                    .map(|c| c.map_or(-1, i32::from))
                    .collect::<Vec<_>>(),
                match coded {
                    Some((p, c)) => format!("Pcap {p}, Ccap {c:?}"),
                    None => "no CAP marker".into(),
                }
            ));
        }
    }
    out
}

/// The codestream checks of the Application #2 and #2E editions each CPL
/// names in its ApplicationIdentification, on the Image Track Files
/// `files` (by Track File Id) its Main Image Virtual Track plays: once per
/// rule and Track File however many CPLs play it. An App #2E 2014 or 2016
/// CPL gets the ST 2067-20 rules of the edition it incorporates.
pub fn codestream_issues<'a>(
    cpls: impl Iterator<Item = &'a crate::cpl::CompositionPlaylist>,
    files: &std::collections::HashMap<crate::assetmap::ImfUuid, ImageEssence>,
) -> Vec<ValidationIssue> {
    use crate::validation::App2Edition;
    if files.is_empty() {
        return Vec::new();
    }
    let mut cpls: Vec<_> = cpls.collect();
    cpls.sort_by_key(|c| c.id.to_string());
    let mut out: Vec<ValidationIssue> = Vec::new();
    // Findings already reported for a Track File (the rule code, and the
    // message and detail that tell two findings of one rule apart), so a
    // second CPL that plays it adds none.
    let mut seen = std::collections::HashSet::new();
    let mut not_read = std::collections::HashSet::new();
    for cpl in cpls {
        let uris: Vec<&str> = cpl
            .extension_properties
            .as_ref()
            .and_then(|ext| ext.application_identification.as_deref())
            .map(|ids| ids.split_whitespace().collect())
            .unwrap_or_default();
        let mut checkers: Vec<App2E> = Vec::new();
        for uri in uris {
            if let Some(ed) = App2EEdition::from_application_identification(uri) {
                checkers.push(App2E::new(ed));
                if let Some(app2) = ed.st2067_20() {
                    checkers.push(App2E::applying_st2067_20(app2, false));
                }
            } else if let Some(ed) = App2Edition::from_application_identification(uri) {
                checkers.push(App2E::applying_st2067_20(ed, true));
            }
        }
        for id in crate::validation::app5::main_image_track_files(cpl) {
            let Some(e) = files.get(&id) else {
                continue;
            };
            // A frame not read still gets the checks of the header
            // metadata.
            if !checkers.is_empty() && not_read.insert(id) {
                if let Some(notice) = not_read_notice(e) {
                    out.push(notice.with_context("asset_uuid", id.to_string()));
                }
            }
            for checker in &checkers {
                for issue in checker.check_codestream(e) {
                    let key = (
                        issue.code.clone(),
                        issue.message.clone(),
                        issue.detail.clone(),
                        id,
                    );
                    if seen.insert(key) {
                        out.push(issue.with_context("asset_uuid", id.to_string()));
                    }
                }
            }
        }
    }
    out
}

/// The CodestreamNotChecked notice for the Image Track File `e`, when a
/// picture element of it was not read: its first, one after it, or the
/// ones after those read ([`ImageEssence::rest`]).
fn not_read_notice(e: &ImageEssence) -> Option<ValidationIssue> {
    let name = e.path.file_name().map_or_else(
        || e.path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let first = e.first();
    if let Frame::NotRead(why) = &first.codestream {
        return Some(
            ValidationIssue::from_rule(
                &imferno::CodestreamNotChecked,
                ImfernoEdition::Current,
                format!(
                    "Skipped the JPEG 2000 codestream checks of '{name}': its first frame was \
                     not read."
                ),
            )
            .with_detail(format!(
                "The first frame of the Track File was not read: {why}. The codestream rules of \
                 the Application #2 and #2E CPLs that play it did not run on it, so the report \
                 is not fully validated."
            ))
            .with_location(e.location(first)),
        );
    }
    let mut parts = Vec::new();
    let unit = e.elements_name();
    if let Some(g) = e.frames[1..]
        .iter()
        .find(|g| matches!(g.codestream, Frame::NotRead(_)))
    {
        let Frame::NotRead(why) = &g.codestream else {
            unreachable!("matched above");
        };
        parts.push(format!(
            "{} of the {} {unit} read could not be read, the first {}: {why}",
            g.count,
            e.elements,
            e.element_name(g.first)
        ));
    }
    if let Some(why) = &e.rest {
        parts.push(format!(
            "the {unit} after the first {} were not read: {why}",
            e.elements
        ));
    }
    if parts.is_empty() {
        return None;
    }
    Some(
        ValidationIssue::from_rule(
            &imferno::CodestreamNotChecked,
            ImfernoEdition::Current,
            format!("Skipped the JPEG 2000 codestream checks of some frames of '{name}'."),
        )
        .with_detail(format!(
            "In the Track File, {}. The codestream rules of the Application #2 and #2E CPLs \
             that play it did not run on those {unit}, so the report is not fully validated.",
            parts.join("; ")
        ))
        .with_suggestion(
            "Validate a local copy of the package with the imferno CLI, which reads every frame.",
        )
        .with_location(e.location(first)),
    )
}

impl App2E {
    /// The codestream checks of this edition on the Image Track File `e`:
    /// the header checks once, and the codestream checks on each group of
    /// its picture elements. A rule broken in several picture elements is
    /// reported once, at the first of them, saying in how many.
    pub fn check_codestream(&self, e: &ImageEssence) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        // The checks of the Track File's header metadata and of its
        // picture element keys.
        self.check_header(e, &mut issues);
        self.check_element_numbers(e, &mut issues);
        // Per rule: the findings of the first group that breaks it, the
        // number of its first picture element, and how many break it.
        let mut by_rule: Vec<(String, Vec<ValidationIssue>, u64, u64)> = Vec::new();
        for g in &e.frames {
            let found = self.check_frame(e, g);
            let mut codes: Vec<String> = Vec::new();
            for i in &found {
                if !codes.contains(&i.code) {
                    codes.push(i.code.clone());
                }
            }
            for code in codes {
                match by_rule.iter_mut().find(|(c, ..)| *c == code) {
                    Some((_, _, _, count)) => *count += g.count,
                    None => {
                        let of: Vec<ValidationIssue> =
                            found.iter().filter(|i| i.code == code).cloned().collect();
                        by_rule.push((code, of, g.first, g.count));
                    }
                }
            }
        }
        for (_, found, first, count) in by_rule {
            for mut issue in found {
                if e.elements > 1 {
                    let seen = format!(
                        "Found in {count} of the {} {} read, first in {}.",
                        e.elements,
                        e.elements_name(),
                        e.element_name(first)
                    );
                    issue.detail = Some(match issue.detail.take() {
                        Some(d) => format!("{d} {seen}"),
                        None => seen,
                    });
                }
                issues.push(issue);
            }
        }
        self.check_whole_frames(e, &mut issues);
        issues
    }

    /// The checks of whole frames, which for an interlaced picture are two
    /// codestreams, one per field: the frame has an even number of lines
    /// (2020 and 2023 §5.2.2.4, 2026 §6.2.3.4), and the codestreams of a
    /// frame are no larger than the maximum compressed bit rate of their
    /// JPEG 2000 level allows at the frame rate (2020 and 2023 §5.5.2, 2026
    /// §6.5.2; ITU-T T.800 Tables A.49, A.50, A.54). Each is reported once
    /// per Track File, at the first frame that breaks it, saying in how
    /// many of the frames read.
    fn check_whole_frames(&self, e: &ImageEssence, issues: &mut Vec<ValidationIssue>) {
        let fields = e.fields();
        let per = if fields { 2 } else { 1 };
        let frames = e.sizes.len() / per;
        let read = |&(g, bytes, at): &(u32, u32, u64)| match &e.frames.get(g as usize)?.codestream {
            Frame::Read(cs) => Some((cs, bytes, at)),
            _ => None,
        };
        // (frame, the lines of its fields, where its odd field is) of the
        // first odd frame.
        let mut odd: Option<(usize, Vec<u32>, u64)> = None;
        let mut odd_count = 0u64;
        // (frame, its bytes, its profile, where it is) of the first frame
        // over the rate.
        let mut over: Option<(usize, u128, profile::Profile, u64)> = None;
        let mut over_count = 0u64;
        let rate = self.j2k_table().and(e.edit_rate);
        for (k, chunk) in e.sizes.chunks_exact(per).enumerate() {
            let Some(read): Option<Vec<(&Codestream, u32, u64)>> = chunk.iter().map(read).collect()
            else {
                continue;
            };
            if fields {
                let lines: Vec<u32> = read
                    .iter()
                    .map(|(cs, ..)| cs.siz.ysiz.saturating_sub(cs.siz.yosiz))
                    .collect();
                if !lines.iter().sum::<u32>().is_multiple_of(2) {
                    odd_count += 1;
                    // One of the two fields has an odd number of lines.
                    let at = lines
                        .iter()
                        .zip(&read)
                        .find(|(l, _)| !l.is_multiple_of(2))
                        .map_or(read[0].2, |(_, r)| r.2);
                    odd.get_or_insert((k, lines, at));
                }
            }
            let Some((n, d)) = rate else {
                continue;
            };
            let rsiz = read[0].0.siz.rsiz;
            let Some(p) = profile::Profile::from_rsiz(rsiz)
                .filter(|_| read.iter().all(|(cs, ..)| cs.siz.rsiz == rsiz))
            else {
                continue;
            };
            let Some((max, _)) = p.max_bit_rate() else {
                continue;
            };
            let bytes: u128 = read.iter().map(|(_, b, _)| u128::from(*b)).sum();
            if bytes * 8 * u128::from(n) > u128::from(max) * 1_000_000 * u128::from(d) {
                over_count += 1;
                over.get_or_insert((k, bytes, p, read[0].2));
            }
        }
        let seen = |count: u64, k: usize| {
            if frames > 1 {
                format!(
                    " Found in {count} of the {frames} frames read, first in frame {}.",
                    k + 1
                )
            } else {
                String::new()
            }
        };
        if let Some((k, lines, at)) = odd {
            let total: u32 = lines.iter().sum();
            issues.extend(
                self.issue(
                    &st2067_21::InterlacedLinesOdd,
                    format!("An interlaced frame has an odd number of lines ({total})."),
                )
                .with_detail(format!(
                    "The two fields of frame {} are {} lines high (Ysiz - YOsiz of the codestream \
                     of each field), {total} lines together. An interlaced frame has an even number \
                     of lines.{}",
                    k + 1,
                    lines
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(" and "),
                    seen(odd_count, k)
                ))
                .with_location(Location::at_offset(e.path.clone(), at)),
            );
        }
        if let (Some((k, bytes, p, at)), Some((n, d))) = (over, rate) {
            let Some((max, table)) = p.max_bit_rate() else {
                return;
            };
            let t800 = self.j2k_table().map_or("ITU-T T.800", Table::t800);
            // The largest size the level allows, in whole bytes.
            let limit = u128::from(max) * 1_000_000 * u128::from(d) / (8 * u128::from(n));
            let what = if fields {
                "the codestreams of its two fields are"
            } else {
                "its codestream is"
            };
            issues.extend(
                self.issue(
                    &st2067_21::OperatingLevelBitRate,
                    format!(
                        "A frame is larger than its JPEG 2000 level allows ({bytes} bytes, at \
                         most {limit})."
                    ),
                )
                .with_detail(format!(
                    "In frame {}, {what} {bytes} bytes. {} (Rsiz {:04X}h) allows at most {max} \
                     Mbit/s ({t800} {table}), the bit rate of each frame: its size times the \
                     frame rate (the instantaneous bit rate, 3.53). At the Track File's Edit \
                     Rate of {n}/{d} frames per second that is at most {limit} bytes per frame.{}",
                    k + 1,
                    p.name(),
                    p.rsiz(),
                    seen(over_count, k)
                ))
                .with_location(Location::at_offset(e.path.clone(), at)),
            );
        }
    }

    /// The codestream checks of this edition on the picture elements `g`
    /// of the Image Track File `e`.
    fn check_frame(&self, e: &ImageEssence, g: &Frames) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        let frame = e.location(g);
        let loc = &frame;
        let which = e.element_name(g.first);
        let cs = match &g.codestream {
            Frame::Read(cs) => cs,
            // Reported once per Track File by codestream_issues.
            Frame::NotRead(_) | Frame::Encrypted => return issues,
            Frame::NotOneCodestream(why) => {
                issues.extend(
                    self.issue(
                        &st2067_21::FrameNotOneCodestream,
                        "A picture element is not a JPEG 2000 codestream.",
                    )
                    .with_detail(format!(
                        "The picture element of {which} is not one JPEG 2000 codestream: {why}."
                    ))
                    .with_location(loc.clone()),
                );
                return issues;
            }
        };
        if cs.trailing > 0 {
            issues.extend(
                self.issue(
                    &st2067_21::FrameNotOneCodestream,
                    format!(
                        "A picture element holds {} bytes after the end of its codestream.",
                        cs.trailing
                    ),
                )
                .with_detail(format!(
                    "Each frame (or field) is one codestream; bytes follow the EOC marker of the \
                     codestream of {which}."
                ))
                .with_location(loc.clone()),
            );
        }

        if let Some(sub) = e.sub() {
            let diffs = sub_descriptor_differences(sub, cs);
            if !diffs.is_empty() {
                issues.extend(
                    self.issue(
                        &st2067_21::CodestreamSubDescriptorMismatch,
                        format!(
                            "The JPEG 2000 sub-descriptor does not match the codestream ({}).",
                            diffs
                                .iter()
                                .map(|d| d.split(':').next().unwrap_or(d))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    )
                    .with_detail(format!(
                        "The Track File's JPEG 2000 Picture Sub Descriptor and the main header of \
                         the codestream of {which} differ: {}.",
                        diffs.join("; ")
                    ))
                    .with_location(Location::mxf_set(e.path.clone(), "JPEG2000SubDescriptor")),
                );
            }
        }

        if let Some(d) = e.descriptor.as_ref().filter(|d| d.name == "CDCIDescriptor") {
            if let Some(text) = d.value("ComponentDepth") {
                let depths: Vec<u32> = (0..cs.siz.components.len())
                    .filter_map(|i| cs.siz.bit_depth(i))
                    .collect();
                let depth = text.parse::<u32>().ok();
                if depth.is_none() || depths.iter().any(|&b| Some(b) != depth) {
                    issues.extend(
                        self.issue(
                            &st2067_21::ComponentDepthValue,
                            format!(
                                "ComponentDepth {text} is not the bit depth of the codestream ({}).",
                                depths
                                    .iter()
                                    .map(u32::to_string)
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ),
                        )
                        .with_detail(format!(
                            "The CDCI descriptor of the Track File gives ComponentDepth {text}; \
                             the components of the codestream of {which} have {} bits (Ssiz + 1).",
                            depths
                                .iter()
                                .map(u32::to_string)
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                        .with_location(loc.clone()),
                    );
                }
            }
        }

        self.check_stored_size(e, cs, &mut issues);
        self.check_sampling(e, cs, loc, &mut issues);
        match self.j2k_table() {
            Some(table) => self.check_profile(e, cs, table, loc, &mut issues),
            None => self.check_ht_under_part1_label(e, cs, loc, &mut issues),
        }
        if cs.siz.rsiz & 0x4000 != 0 && self.edition.allows_ht() && !self.applies_st2067_20() {
            self.check_ht_codestream(cs, loc, &mut issues);
        }
        issues
    }

    /// The edition of ST 422 this edition cites (ST 2067-20:2013: ST
    /// 422:2013; ST 2067-20:2016 and ST 2067-21:2020: ST 422:2014; 2023 and
    /// 2026: ST 422:2019).
    fn st422(&self) -> &'static str {
        if let Some(scope) = self.st2067_20 {
            return match scope.edition {
                crate::validation::App2Edition::V2013 => "ST 422:2013",
                crate::validation::App2Edition::V2016 => "ST 422:2014",
            };
        }
        match self.edition {
            App2EEdition::V2020 => "ST 422:2014",
            _ => "ST 422:2019",
        }
    }

    /// The checks of the Track File's header metadata: a JPEG 2000 Picture
    /// Sub Descriptor (2020 and 2023 §6.5.1, 2026 §7.5.1), a File
    /// Descriptor of class CDCI or RGBA, and the wrapping mode of the
    /// essence container label against the frame structure (both 2020 and
    /// 2023 §6.1.1, 2026 §7.1.2).
    fn check_header(&self, e: &ImageEssence, issues: &mut Vec<ValidationIssue>) {
        let Some(d) = e.descriptor.as_ref() else {
            return;
        };
        if e.sub().is_none() {
            issues.extend(
                self.issue(
                    &st2067_21::Jpeg2000SubDescriptorMissing,
                    "The Image Track File has no JPEG 2000 sub-descriptor.",
                )
                .with_detail(format!(
                    "The {} of the Track File's Top-Level File Package has no JPEG 2000 Picture \
                     Sub Descriptor among its SubDescriptors.",
                    d.name
                ))
                .with_location(Location::mxf_set(e.path.clone(), d.name.clone())),
            );
        }
        if d.name != "CDCIDescriptor" && d.name != "RGBADescriptor" {
            issues.extend(
                self.issue(
                    &st2067_21::DescriptorNotCdciOrRgba,
                    "The Image Track File is described by neither a CDCI nor an RGBA descriptor.",
                )
                .with_detail(format!(
                    "The File Descriptor of the Track File's Top-Level File Package is a {}; an \
                     Image Track File references a CDCI Picture Essence Descriptor (Y'C'BC'R) or \
                     an RGBA Picture Essence Descriptor (R'G'B').",
                    d.name
                ))
                .with_location(Location::mxf_set(e.path.clone(), d.name.clone())),
            );
        }
        self.check_wrapping(e, d, issues);
    }

    /// Progressive essence wrapped in ST 422 mode P1, interlaced in I1, as
    /// the essence container label of the File Descriptor `d` names it
    /// (ST 422 Table 2, byte 15); for I1, the elements counted in pairs.
    fn check_wrapping(&self, e: &ImageEssence, d: &Node, issues: &mut Vec<ValidationIssue>) {
        let interlaced = match d.value("FrameLayout").map(str::trim) {
            Some("FullFrame") => false,
            Some("SeparateFields") => true,
            _ => return,
        };
        let Some(text) = d.value("ContainerFormat") else {
            return;
        };
        let Some(ul) = crate::mxf::audio_mca::parse_ul_bytes(text) else {
            return;
        };
        // A Generic Container label (ST 379-2) of the JPEG 2000 mapping:
        // bytes 9 to 14 are 0d 01 03 01 02 0c.
        if ul[..4] != [0x06, 0x0e, 0x2b, 0x34] || ul[8..14] != [0x0d, 0x01, 0x03, 0x01, 0x02, 0x0c]
        {
            return;
        }
        let st422 = self.st422();
        let mode = |kind: u8| match kind {
            0x01 => "FU (frame-wrapped, interlace undefined)".to_string(),
            0x02 => "Cn (clip-wrapped)".to_string(),
            0x03 => "I1 (interlaced frame, one field per KLV element)".to_string(),
            0x04 => "I2 (interlaced frame, two fields per KLV element)".to_string(),
            0x05 => "F1 (field-wrapped)".to_string(),
            0x06 => "P1 (frame-wrapped)".to_string(),
            k => format!("no wrapping mode ({k:02X}h)"),
        };
        let (want, rule, structure) = if interlaced {
            (0x03, &st2067_21::WrappingNotI1, "interlaced")
        } else {
            (0x06, &st2067_21::WrappingNotP1, "progressive")
        };
        let kind = ul[14];
        if kind != want {
            let short = |k: u8| mode(k).split(' ').next().unwrap_or_default().to_string();
            issues.extend(
                self.issue(
                    rule,
                    format!(
                        "The picture is {structure}, but its Track File is labelled as wrapped in \
                         mode {}, not {}.",
                        short(kind),
                        short(want)
                    ),
                )
                .with_detail(format!(
                    "The {} has FrameLayout {} and the essence container label {text}, whose \
                     byte 15 ({kind:02X}h) names {} ({st422} Table 2). {} essence is wrapped in \
                     mode {}, whose label has {want:02X}h in byte 15.",
                    d.name,
                    if interlaced {
                        "SeparateFields"
                    } else {
                        "FullFrame"
                    },
                    mode(kind),
                    if interlaced {
                        "Interlaced"
                    } else {
                        "Progressive"
                    },
                    mode(want)
                ))
                .with_location(Location::mxf_set(e.path.clone(), d.name.clone())),
            );
            return;
        }
        // I1: two KLV elements, one per field, for each picture element
        // (ST 422:2014 §6.1.3, ST 422:2019 §6.1.1.3).
        if let Some(key) = e.first().key.filter(|_| interlaced) {
            let count = key[13];
            if !count.is_multiple_of(2) {
                issues.extend(
                    self.issue(
                        rule,
                        "The interlaced picture's essence elements are not counted in pairs.",
                    )
                    .with_detail(format!(
                        "The key of the first picture element ({}) has Essence Element Count \
                         {count} (byte 14). In mode I1 each picture element is two KLV \
                         elements, one per field, and the count includes 2 for each picture \
                         element ({st422}).",
                        hex(&key)
                    ))
                    .with_location(e.location(e.first())),
                );
            }
        }
    }

    /// The Essence Element Numbers of the picture element keys (ST
    /// 422:2013 and :2014 §6.1.3, :2019 §6.1.1.3): each from 00h to 7Fh,
    /// and the same throughout the container, so no more different numbers
    /// than the item has picture elements (the Essence Element Count, half
    /// of it in I1, where the two elements of a picture element share
    /// their number).
    fn check_element_numbers(&self, e: &ImageEssence, issues: &mut Vec<ValidationIssue>) {
        if e.numbers.is_empty() {
            return;
        }
        let st422 = self.st422();
        let i1 = e
            .descriptor
            .as_ref()
            .and_then(|d| d.value("ContainerFormat"))
            .and_then(crate::mxf::audio_mca::parse_ul_bytes)
            .is_some_and(|ul| ul[8..15] == [0x0d, 0x01, 0x03, 0x01, 0x02, 0x0c, 0x03]);
        let count = e.element_count;
        let allowed = usize::from(if i1 { count / 2 } else { count }).max(1);
        let show = |ns: &[&ElementNumber]| {
            let mut out: Vec<String> = ns
                .iter()
                .take(5)
                .map(|n| format!("{:02X}h ({})", n.number, e.element_name(n.first)))
                .collect();
            if ns.len() > 5 {
                out.push(format!("and {} more", ns.len() - 5));
            }
            out.join(", ")
        };
        let high: Vec<&ElementNumber> = e.numbers.iter().filter(|n| n.number > 0x7f).collect();
        if let Some(first) = high.iter().min_by_key(|n| n.first) {
            let elements: u64 = high.iter().map(|n| n.count).sum();
            issues.extend(
                self.issue(
                    &st2067_21::PictureElementNumber,
                    format!(
                        "A picture element key has an element number above 7Fh ({:02X}h).",
                        first.number
                    ),
                )
                .with_detail(format!(
                    "{elements} of the {} picture elements read have an Essence Element Number \
                     (key byte 16) above 7Fh: {}. {st422} gives each element a number from 00h \
                     to 7Fh.",
                    e.elements,
                    show(&high)
                ))
                .with_location(Location::at_offset(e.path.clone(), first.at)),
            );
        }
        if e.numbers.len() > allowed {
            let extra: Vec<&ElementNumber> = e.numbers[allowed..].iter().collect();
            let elements: u64 = extra.iter().map(|n| n.count).sum();
            let room = if i1 {
                format!(
                    "Essence Element Count {count} in I1 is {allowed} picture element(s) of two \
                     fields each, which share their number"
                )
            } else {
                format!("Essence Element Count {count} is {allowed} picture element(s)")
            };
            issues.extend(
                self.issue(
                    &st2067_21::PictureElementNumber,
                    format!(
                        "The picture element keys change their element number ({} numbers for \
                         {allowed}).",
                        e.numbers.len()
                    ),
                )
                .with_detail(format!(
                    "The keys of the picture elements read carry {} different Essence Element \
                     Numbers (key byte 16); {room}. {st422} keeps the number of an element the \
                     same throughout the container. {elements} element(s) carry a number past \
                     the first {allowed}: {}.",
                    e.numbers.len(),
                    show(&extra)
                ))
                .with_location(Location::at_offset(e.path.clone(), extra[0].at)),
            );
        }
    }

    /// StoredWidth and StoredHeight of the Track File's descriptor against
    /// the image size of the codestream `cs` (2020 and 2023 §6.2.1.1, 2026
    /// §7.2.1.2): the frame, or the field of an interlaced picture, which
    /// is one codestream.
    fn check_stored_size(
        &self,
        e: &ImageEssence,
        cs: &Codestream,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(d) = e.descriptor.as_ref() else {
            return;
        };
        let s = &cs.siz;
        let width = s.xsiz.saturating_sub(s.xosiz);
        let height = s.ysiz.saturating_sub(s.yosiz);
        let mut differ: Vec<String> = Vec::new();
        let mut names: Vec<&str> = Vec::new();
        for (name, coded) in [("StoredWidth", width), ("StoredHeight", height)] {
            if let Some(text) = d.value(name) {
                if text.trim().parse::<u32>().ok() != Some(coded) {
                    differ.push(format!("{name} {}, codestream {coded}", text.trim()));
                    names.push(name);
                }
            }
        }
        if differ.is_empty() {
            return;
        }
        let image = if d.value("FrameLayout").map(str::trim) == Some("SeparateFields") {
            "field"
        } else {
            "frame"
        };
        issues.extend(
            self.issue(
                &st2067_21::StoredSize,
                format!(
                    "The Track File's {} is not the size of its codestream.",
                    names.join(" and ")
                ),
            )
            .with_detail(format!(
                "The {} of the Track File gives {}. The codestream is {width}x{height} \
                 (Xsiz - XOsiz by Ysiz - YOsiz); each {image} is one codestream, so StoredWidth \
                 and StoredHeight are its size.",
                d.name,
                differ.join("; ")
            ))
            .with_location(Location::mxf_set(e.path.clone(), d.name.clone())),
        );
    }

    /// The sampling of the codestream `cs` against the Track File's
    /// descriptor: 4:4:4 and 4:2:2 (2020 and 2023 §5.2.2.8, 2026 §6.2.3.8),
    /// an RGBA descriptor only over 4:4:4 components (2020 and 2023 §6.1.1,
    /// 2026 §7.1.2), and Y', the component sampled at every pixel, first
    /// (2020 and 2023 §5.5.3, 2026 §6.5.3).
    fn check_sampling(
        &self,
        e: &ImageEssence,
        cs: &Codestream,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let s = &cs.siz;
        let comps: Vec<(u8, u8)> = s.components.iter().map(|c| (c.1, c.2)).collect();
        if comps.is_empty() {
            return;
        }
        let show = comps
            .iter()
            .map(|(x, y)| format!("({x}, {y})"))
            .collect::<Vec<_>>()
            .join(" ");
        let subsampled = comps.iter().any(|&c| c != (1, 1));
        if let Some(d) = e.descriptor.as_ref() {
            let horizontal = d
                .value("HorizontalSubsampling")
                .and_then(|v| v.trim().parse::<u32>().ok());
            match (d.name.as_str(), horizontal) {
                ("CDCIDescriptor", Some(1)) if subsampled => issues.extend(
                    self.issue(
                        &st2067_21::Sampling444,
                        "The picture is described as 4:4:4, but its codestream sub-samples a \
                         component.",
                    )
                    .with_detail(format!(
                        "The CDCI descriptor of the Track File has HorizontalSubsampling 1 \
                         (4:4:4); the codestream's SIZ gives (XRsiz, YRsiz) {show}. In \
                         4:4:4 sampling every component is sampled once at each pixel: XRsiz \
                         and YRsiz 1."
                    ))
                    .with_location(Location::mxf_set(e.path.clone(), d.name.clone())),
                ),
                ("CDCIDescriptor", Some(2)) => {
                    let full = comps.iter().filter(|&&c| c == (1, 1)).count();
                    let halved = comps.iter().filter(|&&c| c == (2, 1)).count();
                    let why = if comps.len() < 3 || full != 1 || halved != comps.len() - 1 {
                        Some(format!(
                            "the codestream's SIZ gives (XRsiz, YRsiz) {show}. In 4:2:2 \
                             sampling Y' is sampled at each pixel (1, 1) and C'B and C'R are \
                             halved horizontally (2, 1)"
                        ))
                    } else if !s.xosiz.is_multiple_of(2) {
                        Some(format!(
                            "the codestream's XOsiz is {}. The C'B and C'R samples (XRsiz \
                             2) fall on the even columns of the reference grid, the Y' samples \
                             are numbered from XOsiz: with an odd XOsiz the colour difference \
                             samples are co-sited with odd-numbered Y' samples, not even ones",
                            s.xosiz
                        ))
                    } else {
                        None
                    };
                    if let Some(why) = why {
                        issues.extend(
                            self.issue(
                                &st2067_21::Sampling422,
                                "The picture is described as 4:2:2, but its codestream is not \
                                 sampled 4:2:2.",
                            )
                            .with_detail(format!(
                                "The CDCI descriptor of the Track File has HorizontalSubsampling \
                                 2 (4:2:2); {why}."
                            ))
                            .with_location(loc.clone()),
                        );
                    }
                }
                ("RGBADescriptor", _) if subsampled => issues.extend(
                    self.issue(
                        &st2067_21::RgbaDescriptorSubsampled,
                        "The picture has an RGBA descriptor, but its codestream sub-samples a \
                         component.",
                    )
                    .with_detail(format!(
                        "The Track File's File Descriptor is an RGBA descriptor (R'G'B'); the \
                         codestream's SIZ gives (XRsiz, YRsiz) {show}. R'G'B' is sampled \
                         4:4:4, every component at each pixel; sub-sampled colour difference \
                         components are Y'C'BC'R, which has a CDCI descriptor."
                    ))
                    .with_location(loc.clone()),
                ),
                _ => {}
            }
        }
        // Y' is component 0 (Table 7; 2026 Table 6), and the component
        // sampled at every pixel.
        let min_x = comps.iter().map(|c| c.0).min().unwrap_or(1);
        let min_y = comps.iter().map(|c| c.1).min().unwrap_or(1);
        if comps[0].0 > min_x || comps[0].1 > min_y {
            let full = comps
                .iter()
                .position(|&c| c == (min_x, min_y))
                .map_or_else(String::new, |i| {
                    format!("component {i} is sampled finest, ")
                });
            issues.extend(
                self.issue(
                    &st2067_21::ComponentOrder,
                    "The codestream's first component is not the one sampled at every pixel.",
                )
                .with_detail(format!(
                    "The codestream's SIZ gives (XRsiz, YRsiz) {show}: {full}component 0 \
                     is sub-sampled. Y' comes first (component index 0), and Y' is the \
                     component sampled at each pixel."
                ))
                .with_location(loc.clone()),
            );
        }
    }

    /// The JPEG 2000 table of the edition, for the profile checks on the
    /// codestream: from 2020 on, whose editions cite an ISO/IEC 15444-1
    /// text imferno has. Not ST 2067-21:2016 (ISO/IEC 15444-1:2004/Amd 7)
    /// nor ST 2067-20 (Amd 3).
    pub(super) fn j2k_table(&self) -> Option<Table> {
        if self.applies_st2067_20() {
            return None;
        }
        match self.edition {
            App2EEdition::V2016 => Some(Table::V2016),
            App2EEdition::V2020 => Some(Table::V2020),
            App2EEdition::V2023 => Some(Table::V2023),
            App2EEdition::V2026 => Some(Table::V2026),
            App2EEdition::V2014 => None,
        }
    }

    /// The profile the codestream's Rsiz names against the edition's JPEG
    /// 2000 table (CodestreamProfileNotListed) and the constraints of that
    /// profile (CodestreamProfileConstraints), and the Picture Essence
    /// Coding of the Track File's descriptor against the Rsiz
    /// (PictureEssenceCodingRsiz).
    fn check_profile(
        &self,
        e: &ImageEssence,
        cs: &Codestream,
        table: Table,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let s = &cs.siz;
        let rsiz = s.rsiz;
        let t800 = table.t800();
        let pcap = cs.capabilities().map(|(pcap, _)| pcap);
        let coding = table.coding(rsiz, pcap);
        let named = table.describe(rsiz, pcap);
        // The image of the codestream: the frame, or for interlaced essence
        // the field (one per codestream), whose frame is twice as high.
        // The field is held to the column as it is: the frame layout is
        // the descriptor's, which has rules of its own.
        let width = s.xsiz.saturating_sub(s.xosiz);
        let height = s.ysiz.saturating_sub(s.yosiz);
        if !coding.is_some_and(|c| table.lists(c, width, height)) {
            let short = match coding {
                Some(Coding::Part1(p)) => p.name(),
                Some(Coding::Ht) => "HT-J2K".to_string(),
                None => format!("Rsiz {rsiz:04X}h"),
            };
            issues.extend(
                self.issue(
                    &st2067_21::CodestreamProfileNotListed,
                    format!(
                        "The codestream's JPEG 2000 coding ({short}) at {width}x{height} is not \
                         a combination of {}.",
                        table.name()
                    ),
                )
                .with_detail(format!(
                    "The codestream has Rsiz {rsiz:04X}h: {} ({t800} Table A.10), and an \
                     image of {width}x{height}. {} of {} lists no such combination of JPEG 2000 \
                     profile, operating level, sublevel and image frame size.",
                    named,
                    table.name(),
                    self.edition.name()
                ))
                .with_location(loc.clone()),
            );
        }
        if let (Some(Coding::Part1(p)), Some(rate)) = (coding, e.edit_rate) {
            self.check_sampling_rate(e, p, cs, rate, loc, issues);
        }
        // 2016's Amd 7 has no Table A.48: the restrictions of the Broadcast
        // Contribution profiles are not in the texts it cites (their levels
        // are).
        if let Some(Coding::Part1(p)) = coding {
            for row in profile::breaches_in(p, cs, table.has_bcp_restrictions()) {
                issues.extend(
                    self.issue(
                        &st2067_21::CodestreamProfileConstraints,
                        format!(
                            "The codestream breaks a constraint of its JPEG 2000 profile ({}).",
                            p.name()
                        ),
                    )
                    .with_detail(format!(
                        "{} (Rsiz {rsiz:04X}h), {t800} {}: {row}.",
                        p.name(),
                        p.table()
                    ))
                    .with_location(loc.clone()),
                );
            }
        }

        let Some(d) = e.descriptor.as_ref() else {
            return;
        };
        let Some(label) = d.value("PictureCompression") else {
            return;
        };
        let differs = match profile::from_label(label) {
            // 2020 cites no ISO/IEC 15444-15: the HT-J2K label names no
            // profile of its ISO/IEC 15444-1 text, and is compared only with
            // a codestream whose Rsiz is not a value that text reserves for
            // bit 14. 2023 and 2026: an HT-J2K codestream has Rsiz bit 14
            // and Pcap15 in the CAP marker (ITU-T T.814 A.2, A.3.1).
            Some(LabelCoding::Ht) if !table.cites_ht() => (rsiz & 0x4000 == 0).then(|| {
                format!(
                    "Picture Essence Coding {label} names HT-J2K (ISO/IEC 15444-15, which {} \
                     does not cite), not a profile of {t800}; the codestream's Rsiz is \
                     {rsiz:04X}h: {named}",
                    self.edition.name()
                )
            }),
            Some(LabelCoding::Ht) => (coding != Some(Coding::Ht)).then(|| {
                format!(
                    "Picture Essence Coding {label} names HT-J2K (ISO/IEC 15444-15: Rsiz bit 14 \
                     and Pcap15 in the CAP marker segment, ITU-T T.814 A.2 and A.3.1); the \
                     codestream's Rsiz is {rsiz:04X}h: {named}"
                )
            }),
            Some(LabelCoding::Part1(p)) => (rsiz != p.rsiz()).then(|| {
                format!(
                    "Picture Essence Coding {label} names {} (Rsiz {:04X}h); the codestream's \
                     Rsiz is {rsiz:04X}h: {}",
                    p.name(),
                    p.rsiz(),
                    named
                )
            }),
            None => None,
        };
        if let Some(detail) = differs {
            issues.extend(
                self.issue(
                    &st2067_21::PictureEssenceCodingRsiz,
                    "The image coding label does not name the codestream's JPEG 2000 profile \
                     and level.",
                )
                .with_detail(format!("{detail} ({t800} Table A.10)."))
                .with_location(Location::mxf_set(e.path.clone(), d.name.clone())),
            );
        }
    }

    /// Before 2020 the edition's JPEG 2000 profiles (ISO/IEC 15444-1 Amd 3,
    /// Amd 7) are not compared with the codestream, but one case needs no
    /// profile table: a codestream with Rsiz bit 14 set is HT-J2K (ISO/IEC
    /// 15444-15, which no edition before ST 2067-21:2020 cites), so a JPEG
    /// 2000 Part 1 label over it does not reflect the coding used (ST
    /// 2067-20:2013 and 2016 §6.1.2.1.8, ST 2067-21:2016 §6.1.4). The HT-J2K
    /// label itself is reported as J2KRequired. Reported at the codestream,
    /// whose coding the label does not reflect.
    fn check_ht_under_part1_label(
        &self,
        e: &ImageEssence,
        cs: &Codestream,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let rsiz = cs.siz.rsiz;
        if rsiz & 0x4000 == 0 {
            return;
        }
        let Some(d) = e.descriptor.as_ref() else {
            return;
        };
        let Some(label) = d.value("PictureCompression") else {
            return;
        };
        if !profile::is_j2k_label(label)
            || matches!(profile::from_label(label), Some(LabelCoding::Ht))
        {
            return;
        }
        issues.extend(
            self.issue(
                &st2067_21::PictureEssenceCodingRsiz,
                "The image coding label names JPEG 2000, but the codestream is HT-J2K.",
            )
            .with_detail(format!(
                "Picture Essence Coding {label} is a JPEG 2000 (ISO/IEC 15444-1) label; the \
                 codestream's Rsiz is {rsiz:04X}h, with bit 14 set: HT-J2K (ISO/IEC 15444-15), \
                 which this edition does not cite."
            ))
            .with_location(loc.clone()),
        );
    }

    /// The components sampling rate of the codestream `cs` against the
    /// maximum of its JPEG 2000 level `p` (2020 and 2023 §5.5.2, 2026
    /// §6.5.2; ITU-T T.800 Tables A.49, A.50, A.53): its samples, the
    /// image size times the average components per pixel (the sum of
    /// 1 / (XRsiz x YRsiz) over the components), times the codestreams
    /// per second (the frame rate `rate`, twice that for an interlaced
    /// picture, one codestream per field).
    fn check_sampling_rate(
        &self,
        e: &ImageEssence,
        p: profile::Profile,
        cs: &Codestream,
        (n, d): (u64, u64),
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some((max, table)) = p.max_sampling_rate() else {
            return;
        };
        // Without a FrameLayout the codestreams per frame (one, or two
        // fields) are not known; the descriptor rules report the missing
        // item, and the rate is not checked.
        if !e.has_frame_layout() {
            return;
        }
        let s = &cs.siz;
        let width = s.xsiz.saturating_sub(s.xosiz);
        let height = s.ysiz.saturating_sub(s.yosiz);
        let pixels = u128::from(width) * u128::from(height);
        // The samples per codestream, as num / den.
        let mut den: u128 = 1;
        for &(_, x, y) in &s.components {
            let r = u128::from(x) * u128::from(y);
            if r == 0 {
                return;
            }
            den = den / gcd(den, r) * r;
        }
        let num: u128 = s
            .components
            .iter()
            .map(|&(_, x, y)| pixels * (den / (u128::from(x) * u128::from(y))))
            .sum();
        let per: u128 = if e.fields() { 2 } else { 1 };
        if num * per * u128::from(n) <= u128::from(max) * 1_000_000 * den * u128::from(d) {
            return;
        }
        let t800 = self.j2k_table().map_or("ITU-T T.800", Table::t800);
        let msamples = (num * per * u128::from(n)) as f64 / (den * u128::from(d)) as f64 / 1e6;
        let average = num as f64 / den as f64 / pixels.max(1) as f64;
        let per_second = if e.fields() {
            format!("two fields (codestreams) per frame at {n}/{d} frames per second")
        } else {
            format!("{n}/{d} frames per second")
        };
        issues.extend(
            self.issue(
                &st2067_21::OperatingLevelSamplingRate,
                format!(
                    "The picture's sampling rate is above what its JPEG 2000 level allows \
                     ({msamples:.1} MSamples/s, at most {max})."
                ),
            )
            .with_detail(format!(
                "The codestream is {width}x{height} with {average} components per pixel on \
                 average ((XRsiz, YRsiz) {}); at {per_second} (the Track File's Edit Rate) that \
                 is {msamples:.1} million samples per second. {} (Rsiz {:04X}h) allows at most \
                 {max} MSamples/s ({t800} {table}).",
                s.components
                    .iter()
                    .map(|(_, x, y)| format!("({x}, {y})"))
                    .collect::<Vec<_>>()
                    .join(" "),
                p.name(),
                p.rsiz()
            ))
            .with_location(loc.clone()),
        );
    }

    /// The HT-J2K constraints table (2023 Table I.1, 2026 Table H.1) on the
    /// codestream `cs`.
    fn check_ht_codestream(
        &self,
        cs: &Codestream,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let table = match self.edition {
            App2EEdition::V2026 => "Table H.1",
            _ => "Table I.1",
        };
        // The rows the sub-descriptor also carries, on the main header.
        let sub = as_sub_descriptor(cs);
        self.check_ht_constraints(&sub, loc, issues);
        self.check_ht_irv_parameter_b(&sub, loc, issues);

        let cod = cs.main_segment(j2k::COD).unwrap_or_default();
        // COC: the component's SPcoc against SPcod (decomposition levels,
        // code-block size and style, transform, precincts): every row
        // holds all components to the same values.
        let wide = cs.siz.components.len() > 256;
        let mut rows: Vec<String> = Vec::new();
        // The Capabilities row (Pcap15 = 1) and the HTJ2K codestream of the
        // Codestream row: ISO/IEC 15444-15 A.3.1 "The CAP marker segment
        // shall be present." A CAP without Pcap15 is a row of the
        // sub-descriptor's checks.
        if !cs.in_main(j2k::CAP) {
            rows.push(
                "Capabilities: the main header has no CAP marker segment (the table has Pcap15 \
                 = 1, and ISO/IEC 15444-15 A.3.1 requires the CAP marker segment)"
                    .into(),
            );
        }
        for coc in cs.main_segments(j2k::COC) {
            let (comp, rest) = if wide {
                (
                    coc.get(..2).map(|b| u16::from_be_bytes([b[0], b[1]])),
                    coc.get(2..),
                )
            } else {
                (coc.first().map(|&b| u16::from(b)), coc.get(1..))
            };
            let (Some(comp), Some(rest)) = (comp, rest) else {
                continue;
            };
            let same = rest.first().map(|s| s & 1) == cod.first().map(|s| s & 1)
                && rest.get(1..) == cod.get(5..);
            if !same {
                rows.push(format!(
                    "Component coding: the COC of component {comp} (Scoc and SPcoc {}) differs from \
                     COD (Scod {:02x}, SPcod {}): all components have the same decomposition \
                     levels, code-block size and style, transform and precincts",
                    hex(rest),
                    cod.first().copied().unwrap_or(0),
                    hex(cod.get(5..).unwrap_or_default())
                ));
            }
        }
        if cs.in_main(j2k::RGN) || cs.in_tile_parts(j2k::RGN) {
            rows.push(
                "Constrained codestream sets: an RGN marker segment is present (the RGNFREE set \
                 has none)"
                    .into(),
            );
        }
        for row in rows {
            issues.extend(
                self.issue(
                    &st2067_21::HtCodestreamConstraints,
                    format!("The HT-J2K codestream breaks a constraint of {table}."),
                )
                .with_detail(format!("HT-J2K codestream breaks {table}: {row}"))
                .with_location(loc.clone()),
            );
        }

        if !cs.in_main(j2k::TLM) {
            issues.extend(
                self.issue(
                    &st2067_21::HtTlmMissing,
                    "The HT-J2K codestream has no TLM marker.",
                )
                .with_detail(format!(
                    "{table} requires a TLM marker segment; the main header of the \
                     codestream has {}.",
                    cs.main
                        .iter()
                        .map(|(m, _)| j2k::marker_name(*m))
                        .collect::<Vec<_>>()
                        .join(" ")
                ))
                .with_location(loc.clone()),
            );
        }
        if cs.in_main(j2k::POC) || cs.in_tile_parts(j2k::POC) {
            issues.extend(
                self.issue(
                    &st2067_21::HtPocPresent,
                    "The HT-J2K codestream has a POC marker.",
                )
                .with_detail(format!(
                    "{table} does not allow a POC marker segment; the codestream has one \
                         in its {}.",
                    if cs.in_main(j2k::POC) {
                        "main header"
                    } else {
                        "tile-part headers"
                    }
                ))
                .with_location(loc.clone()),
            );
        }
        if cs.in_main(j2k::PPM) {
            issues.extend(
                self.issue(
                    &st2067_21::HtPpmPresent,
                    "The HT-J2K codestream has a PPM marker.",
                )
                .with_detail(format!(
                    "{table} does not allow a PPM marker segment; the main header of the \
                         codestream has one."
                ))
                .with_location(loc.clone()),
            );
        }

        // Tile-parts: per resolution (NL + 1) or, in 2023 with CPRL, per
        // component; PCRL (2023) is not checked.
        if let (Some(levels), Some(progression)) = (cs.levels(), cs.progression()) {
            let resolutions = usize::from(levels) + 1;
            let expected = match (self.edition, progression) {
                (App2EEdition::V2026, _) | (_, 0..=2) => Some((resolutions, "one per resolution")),
                (_, 4) => Some((cs.siz.components.len(), "one per component")),
                _ => None,
            };
            let found = cs.tile_parts.iter().filter(|t| t.isot == 0).count();
            if let Some((n, what)) = expected.filter(|(n, _)| *n != found) {
                issues.extend(
                    self.issue(
                        &st2067_21::HtTileParts,
                        format!(
                            "The HT-J2K codestream has {found} tile-part{}, not {n}.",
                            if found == 1 { "" } else { "s" }
                        ),
                    )
                    .with_detail(format!(
                        "{table}: with progression order {} and {levels} decomposition levels \
                         the tile is divided into tile-parts {what} ({n}); the codestream \
                         has {found}.",
                        super::progression_name(progression)
                    ))
                    .with_location(loc.clone()),
                );
            }
        }

        self.check_ht_parameter_b_table(cs, loc, issues);
    }

    /// MAGB_P of Ccap15 against the table value of parameter B (2023
    /// Tables I.2 and I.3, 2026 Table H.2).
    fn check_ht_parameter_b_table(
        &self,
        cs: &Codestream,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(ccap15) = cs.ccap15() else {
            return;
        };
        let cod = cs.main_segment(j2k::COD).unwrap_or_default();
        let (Some(&mct), Some(&levels)) = (cod.get(4), cod.get(5)) else {
            return;
        };
        let Some(&(ssiz, _, _)) = cs.siz.components.first() else {
            return;
        };
        if cs.siz.components.iter().any(|c| c.0 != ssiz) {
            return;
        }
        // Ccap15 bit 5 picks the table: zero APP2.HT.REV, one APP2.HT.IRV.
        // A COD transform that does not match it (5-3 for REV, 9-7 for
        // IRV) is an HtCodestreamConstraints finding of its own.
        let reversible = ccap15 & (1 << 5) == 0;
        let Some(b) = table_b(self.edition, reversible, ssiz, mct, levels) else {
            return;
        };
        let magb_p = ccap15 & 0x1f;
        let signalled = super::parameter_b(magb_p);
        let (rule, relation) = match signalled.cmp(&b) {
            std::cmp::Ordering::Equal => return,
            std::cmp::Ordering::Greater => (&st2067_21::HtParameterBAboveTable, "above"),
            std::cmp::Ordering::Less => (&st2067_21::HtParameterBBelowTable, "below"),
        };
        let tables = match (self.edition, reversible) {
            (App2EEdition::V2026, _) => "Table H.2",
            (_, true) => "Table I.2",
            _ => "Table I.3",
        };
        issues.extend(
            self.issue(
                rule,
                format!(
                    "The HT-J2K codestream signals parameter B {signalled}, {relation} the {b} of {tables}."
                ),
            )
            .with_detail(format!(
                "Ccap15 {ccap15:#06x}: MAGB_P {magb_p}, parameter B {signalled}; {} with Ssiz \
                 {ssiz}, SGcod.C {mct} and {levels} decomposition levels, {tables} gives B {b} \
                 (MAGB_P {}).",
                if reversible {
                    "APP2.HT.REV"
                } else {
                    "APP2.HT.IRV"
                },
                super::magb_p_for_parameter_b(b)
            ))
            .with_location(loc.clone()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mxf::j2k::{CAP, COC, POC, PPM, QCD, RGN, SIZ, TLM};

    /// An HT-J2K codestream: 16x16, three 10-bit components, `prog`
    /// progression, `levels` levels, 9/7 with colour transform, `parts`
    /// tile-parts, Ccap15 `ccap15`, and `extra` main header segments.
    fn ht(prog: u8, levels: u8, parts: u8, ccap15: u16, extra: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let mut c = vec![0xff, 0x4f];
        let mut siz = vec![0x40, 0x00];
        for v in [16u32, 16, 0, 0, 16, 16, 0, 0] {
            siz.extend(v.to_be_bytes());
        }
        siz.extend([0x00, 0x03, 9, 1, 1, 9, 1, 1, 9, 1, 1]);
        let mut cap = (1u32 << 17).to_be_bytes().to_vec();
        cap.extend(ccap15.to_be_bytes());
        let mut cod = vec![0x01, prog, 0x00, 0x01, 0x01, levels, 3, 3, 0x40, 0x00, 0x77];
        cod.extend(std::iter::repeat_n(0x88, levels as usize));
        let segs: Vec<(u16, Vec<u8>)> = vec![
            (SIZ, siz),
            (CAP, cap),
            (j2k::COD, cod),
            (QCD, vec![0x22, 0x48, 0x00]),
        ];
        for (m, body) in segs.iter().chain(extra) {
            c.extend(m.to_be_bytes());
            c.extend((body.len() as u16 + 2).to_be_bytes());
            c.extend(body);
        }
        for i in 0..parts {
            c.extend([0xff, 0x90, 0x00, 0x0a, 0x00, 0x00]);
            c.extend(18u32.to_be_bytes());
            c.extend([i, parts, 0xff, 0x93, 1, 2, 3, 4]);
        }
        c.extend([0xff, 0xd9]);
        c
    }

    fn tlm() -> (u16, Vec<u8>) {
        (TLM, vec![0x00, 0x50])
    }

    fn codes(edition: App2EEdition, c: &[u8]) -> Vec<String> {
        let e = ImageEssence::single("picture.mxf".into(), None, None, None, Frame::parse(c));
        App2E::new(edition)
            .check_codestream(&e)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    /// Ssiz 9, SGcod.C 1, 9/7: Table I.3 gives B 11, MAGB_P 3.
    const IRV_11: u16 = 0x0023;

    #[test]
    fn a_conforming_ht_codestream_passes() {
        for ed in [App2EEdition::V2023, App2EEdition::V2026] {
            assert_eq!(
                codes(ed, &ht(2, 2, 3, IRV_11, &[tlm()])),
                Vec::<String>::new()
            );
        }
    }

    #[test]
    fn markers_of_the_ht_table_are_checked() {
        let c = ht(2, 2, 3, IRV_11, &[]);
        assert_eq!(
            codes(App2EEdition::V2023, &c),
            ["ST2067-21:2023:I/HtTlmMissing"]
        );
        assert_eq!(
            codes(App2EEdition::V2026, &c),
            ["ST2067-21:2026:H/HtTlmMissing"]
        );
        let c = ht(2, 2, 3, IRV_11, &[tlm(), (POC, vec![0, 0, 0, 1, 3, 2])]);
        assert_eq!(
            codes(App2EEdition::V2023, &c),
            ["ST2067-21:2023:I/HtPocPresent"]
        );
        assert_eq!(
            codes(App2EEdition::V2026, &c),
            ["ST2067-21:2026:H/HtPocPresent"]
        );
        let c = ht(2, 2, 3, IRV_11, &[tlm(), (PPM, vec![0, 0, 0, 0, 0])]);
        assert_eq!(
            codes(App2EEdition::V2023, &c),
            ["ST2067-21:2023:I/HtPpmPresent"]
        );
        assert_eq!(
            codes(App2EEdition::V2026, &c),
            ["ST2067-21:2026:H/HtPpmPresent"]
        );
        // Not in 2020, which has no HT-J2K table and lists no HT-J2K.
        assert_eq!(
            codes(App2EEdition::V2020, &ht(2, 2, 3, IRV_11, &[])),
            ["ST2067-21:2020:5.5.2/CodestreamProfileNotListed"]
        );
    }

    #[test]
    fn tile_parts_follow_the_progression_order() {
        // RPCL, 2 levels: 3 tile-parts.
        let c = ht(2, 2, 1, IRV_11, &[tlm()]);
        assert_eq!(
            codes(App2EEdition::V2023, &c),
            ["ST2067-21:2023:I/HtTileParts"]
        );
        assert_eq!(
            codes(App2EEdition::V2026, &c),
            ["ST2067-21:2026:H/HtTileParts"]
        );
        // CPRL (2023): one per component, 3; 2026 allows RPCL only and
        // wants one per resolution.
        let c = ht(4, 1, 3, IRV_11, &[tlm()]);
        assert!(codes(App2EEdition::V2023, &c).is_empty());
        let c = ht(4, 4, 3, IRV_11, &[tlm()]);
        assert!(codes(App2EEdition::V2023, &c).is_empty());
        assert!(
            codes(App2EEdition::V2026, &c).contains(&"ST2067-21:2026:H/HtTileParts".to_string())
        );
        // PCRL is not checked.
        assert!(codes(App2EEdition::V2023, &ht(3, 2, 1, IRV_11, &[tlm()])).is_empty());
    }

    #[test]
    fn parameter_b_is_compared_with_the_table() {
        // IRV 2023: MAGB_P 4 (B 12) above 11; MAGB_P 0 (B 8) below.
        let c = ht(2, 2, 3, 0x0024, &[tlm()]);
        assert_eq!(
            codes(App2EEdition::V2023, &c),
            ["ST2067-21:2023:I/HtParameterBAboveTable"]
        );
        let c = ht(2, 2, 3, 0x0020, &[tlm()]);
        assert_eq!(
            codes(App2EEdition::V2023, &c),
            ["ST2067-21:2023:I/HtParameterBBelowTable"]
        );
        // 2026 has no table value for IRV.
        assert!(codes(App2EEdition::V2026, &c).is_empty());
        // REV (5-3, bit 5 zero), Ssiz 9, SGcod.C 1, NL 2: B 14, MAGB_P 6.
        let rev = |ccap15: u16| {
            let mut c = ht(2, 2, 3, ccap15, &[tlm()]);
            let cod = c.windows(2).position(|w| w == [0xff, 0x52]).unwrap();
            c[cod + 4 + 9] = 0x01;
            c
        };
        for ed in [App2EEdition::V2023, App2EEdition::V2026] {
            assert!(codes(ed, &rev(0x0006)).is_empty());
        }
        assert_eq!(
            codes(App2EEdition::V2026, &rev(0x0007)),
            ["ST2067-21:2026:H/HtParameterBAboveTable"]
        );
        assert_eq!(
            codes(App2EEdition::V2026, &rev(0x0005)),
            ["ST2067-21:2026:H/HtParameterBBelowTable"]
        );
        assert_eq!(
            codes(App2EEdition::V2023, &rev(0x0005)),
            ["ST2067-21:2023:I/HtParameterBBelowTable"]
        );
    }

    #[test]
    fn the_codestream_gets_the_ht_constraints_table() {
        // COC with other code-block sizes, and an RGN marker.
        let coc = (COC, vec![1u8, 0x01, 2, 4, 4, 0x40, 0x00, 0x77, 0x88, 0x88]);
        let c = ht(2, 2, 3, IRV_11, &[tlm(), coc]);
        assert_eq!(
            codes(App2EEdition::V2023, &c),
            ["ST2067-21:2023:I/HtCodestreamConstraints"]
        );
        let c = ht(2, 2, 3, IRV_11, &[tlm(), (RGN, vec![0, 0, 3])]);
        assert_eq!(
            codes(App2EEdition::V2026, &c),
            ["ST2067-21:2026:H/HtCodestreamConstraints"]
        );
        // A main header value: 5 layers.
        let mut c = ht(2, 2, 3, IRV_11, &[tlm()]);
        let cod = c.windows(2).position(|w| w == [0xff, 0x52]).unwrap();
        c[cod + 4 + 3] = 5;
        assert_eq!(
            codes(App2EEdition::V2023, &c),
            ["ST2067-21:2023:I/HtCodestreamConstraints"]
        );
    }

    #[test]
    fn a_frame_is_one_codestream() {
        let mut c = ht(2, 2, 3, IRV_11, &[tlm()]);
        c.extend([0, 0]);
        // 2020 lists no HT-J2K: the table rule too.
        assert_eq!(
            codes(App2EEdition::V2020, &c),
            [
                "ST2067-21:2020:5.5.1/FrameNotOneCodestream",
                "ST2067-21:2020:5.5.2/CodestreamProfileNotListed"
            ]
        );
        assert_eq!(
            codes(App2EEdition::V2023, &c),
            ["ST2067-21:2023:5.5.1/FrameNotOneCodestream"]
        );
        assert_eq!(
            codes(App2EEdition::V2026, &c),
            ["ST2067-21:2026:6.5.1/FrameNotOneCodestream"]
        );
        assert_eq!(
            codes(App2EEdition::V2023, b"not a codestream"),
            ["ST2067-21:2023:5.5.1/FrameNotOneCodestream"]
        );
    }

    #[test]
    fn ccap15_bit_5_picks_the_parameter_b_table() {
        // Bit 5 zero (APP2.HT.REV) with the 9-7 transform: B is held to
        // Table H.2 (Ssiz 9, SGcod.C 1, NL 2: B 14, MAGB_P 6), and the
        // transform that does not match is HtCodestreamConstraints.
        assert_eq!(
            codes(App2EEdition::V2026, &ht(2, 2, 3, 0x0006, &[tlm()])),
            ["ST2067-21:2026:H/HtCodestreamConstraints"]
        );
        assert_eq!(
            codes(App2EEdition::V2026, &ht(2, 2, 3, 0x0007, &[tlm()])),
            [
                "ST2067-21:2026:H/HtCodestreamConstraints",
                "ST2067-21:2026:H/HtParameterBAboveTable"
            ]
        );
    }

    /// The HT fixture CPL, as App #2E 2023, and the Track File its Main
    /// Image Virtual Track plays.
    fn ht_cpl() -> (crate::cpl::CompositionPlaylist, crate::assetmap::ImfUuid) {
        let xml = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-data/HT/IMP/CPL_67be5fc8-87f1-4172-8d52-819ca14c7a20.xml"
        ))
        .replace(
            "http://www.smpte-ra.org/ns/2067-21/2021",
            App2EEdition::V2023.application_identification_uri(),
        );
        let cpl = crate::cpl::parse_cpl(&xml).expect("HT fixture parses");
        let id = crate::validation::app5::main_image_track_files(&cpl)[0];
        (cpl, id)
    }

    #[test]
    fn findings_of_one_rule_on_a_track_file_are_all_kept() {
        let (cpl, id) = ht_cpl();
        // A COC that differs from COD, and an RGN marker: two rows.
        let coc = (COC, vec![1u8, 0x01, 2, 4, 4, 0x40, 0x00, 0x77, 0x88, 0x88]);
        let c = ht(2, 2, 3, IRV_11, &[tlm(), coc, (RGN, vec![0, 0, 3])]);
        let e = ImageEssence::single("picture.mxf".into(), None, None, None, Frame::parse(&c));
        let files = std::collections::HashMap::from([(id, e)]);
        // The same CPL twice: its findings once.
        let found = codestream_issues([&cpl, &cpl].into_iter(), &files);
        let rows: Vec<_> = found
            .iter()
            .filter(|i| i.code == "ST2067-21:2023:I/HtCodestreamConstraints")
            .collect();
        assert_eq!(rows.len(), 2, "{found:#?}");
    }

    /// Picture elements of `ht` codestreams: `(count, codestream)` per
    /// group, in file order.
    fn frames(groups: Vec<(u64, Frame)>, rest: Option<&str>) -> ImageEssence {
        let mut e = ImageEssence::single("picture.mxf".into(), None, None, None, Frame::Encrypted);
        e.frames.clear();
        e.elements = 0;
        for (count, codestream) in groups {
            e.frames.push(Frames {
                first: e.elements,
                at: Some(1000 + e.elements),
                key: None,
                count,
                codestream,
            });
            e.elements += count;
        }
        e.rest = rest.map(str::to_string);
        e
    }

    #[test]
    fn a_rule_broken_in_later_frames_is_reported_once_with_a_count() {
        let good = Frame::parse(&ht(2, 2, 3, IRV_11, &[tlm()]));
        let no_tlm = Frame::parse(&ht(2, 2, 3, IRV_11, &[]));
        let broken = Frame::parse(&ht(2, 2, 0, IRV_11, &[tlm()]));
        // Frames 1-4 good, 5-6 without TLM, 7 broken, 8-10 without TLM
        // (a second group of the same shape would merge; another shape
        // breaks the same rule here).
        let no_tlm_poc = Frame::parse(&ht(2, 2, 3, IRV_11, &[(POC, vec![0, 0, 0, 1, 3, 3, 2])]));
        let e = frames(
            vec![(4, good), (2, no_tlm), (1, broken), (3, no_tlm_poc)],
            None,
        );
        let found = App2E::new(App2EEdition::V2023).check_codestream(&e);
        let tlm: Vec<_> = found
            .iter()
            .filter(|i| i.code == "ST2067-21:2023:I/HtTlmMissing")
            .collect();
        assert_eq!(tlm.len(), 1, "{found:#?}");
        let detail = tlm[0].detail.as_deref().unwrap_or_default();
        assert!(
            detail.ends_with("Found in 5 of the 10 frames read, first in frame 5."),
            "{detail}"
        );
        assert_eq!(tlm[0].location.offset, Some(1004));
        let one: Vec<_> = found
            .iter()
            .filter(|i| i.code == "ST2067-21:2023:5.5.1/FrameNotOneCodestream")
            .collect();
        assert_eq!(one.len(), 1);
        assert!(one[0]
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("frame 7 is not one JPEG 2000 codestream"));
    }

    fn klv(out: &mut Vec<u8>, key: &[u8; 16], value: &[u8]) {
        out.extend_from_slice(key);
        out.push(0x83);
        out.extend_from_slice(&(value.len() as u32).to_be_bytes()[1..]);
        out.extend_from_slice(value);
    }

    /// A partition pack of kind `kind` (02h header, 04h footer) at `at`,
    /// of BodySID `sid`, naming the footer at `footer`.
    fn partition(out: &mut Vec<u8>, kind: u8, at: u64, footer: u64, sid: u32) {
        let mut v = Vec::new();
        v.extend(1u16.to_be_bytes());
        v.extend(3u16.to_be_bytes());
        v.extend(1u32.to_be_bytes());
        v.extend(at.to_be_bytes()); // this partition
        v.extend(0u64.to_be_bytes()); // previous
        v.extend(footer.to_be_bytes());
        v.extend(0u64.to_be_bytes()); // HeaderByteCount
        v.extend(0u64.to_be_bytes()); // IndexByteCount
        v.extend(0u32.to_be_bytes()); // IndexSID
        v.extend(0u64.to_be_bytes()); // BodyOffset
        v.extend(sid.to_be_bytes());
        v.extend([0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x01]);
        v.extend([0x0d, 0x01, 0x02, 0x01, 0x01, 0x01, 0x01, 0x00]);
        v.extend(1u32.to_be_bytes());
        v.extend(16u32.to_be_bytes());
        v.extend([0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x0d]);
        v.extend([0x0d, 0x01, 0x03, 0x01, 0x02, 0x0c, 0x01, 0x00]);
        let key = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, kind,
            0x04, 0x00,
        ];
        klv(out, &key, &v);
    }

    /// A frame-wrapped Track File of one picture element per codestream of
    /// `frames`, in the header partition, with a footer and a Random Index
    /// Pack.
    fn track_file(frames: &[Vec<u8>]) -> Vec<u8> {
        let key = [
            0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x15, 0x01,
            0x08, 0x01,
        ];
        let mut essence = Vec::new();
        for f in frames {
            klv(&mut essence, &key, f);
        }
        let mut header = Vec::new();
        partition(&mut header, 0x02, 0, 0, 1);
        let footer_at = (header.len() + essence.len()) as u64;
        let mut out = Vec::new();
        partition(&mut out, 0x02, 0, footer_at, 1);
        out.extend(essence);
        partition(&mut out, 0x04, footer_at, footer_at, 0);
        let mut rip = Vec::new();
        for (sid, at) in [(1u32, 0u64), (0, footer_at)] {
            rip.extend(sid.to_be_bytes());
            rip.extend(at.to_be_bytes());
        }
        rip.extend(((16 + 4 + rip.len() + 4) as u32).to_be_bytes());
        let rip_key = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x11,
            0x01, 0x00,
        ];
        klv(&mut out, &rip_key, &rip);
        out
    }

    /// What [`read_image_essence_kept`] reads of `frames`, keeping at most
    /// `max_kept` bytes.
    fn read_frames(frames: &[Vec<u8>], max_kept: usize) -> ImageEssence {
        read_image_essence_kept(
            &mut std::io::Cursor::new(track_file(frames)),
            "picture.mxf".into(),
            node("CDCIDescriptor", Vec::new()),
            Wrapped::Plain,
            || None,
            max_kept,
        )
    }

    #[test]
    fn frames_of_one_shape_form_one_group() {
        let good = ht(2, 2, 3, IRV_11, &[tlm()]);
        let no_tlm = ht(2, 2, 3, IRV_11, &[]);
        let e = read_frames(
            &[good.clone(), good.clone(), no_tlm, good.clone()],
            MAX_KEPT_BYTES,
        );
        assert_eq!(e.elements, 4);
        assert!(e.rest.is_none());
        let groups: Vec<(u64, u64)> = e.frames.iter().map(|g| (g.first, g.count)).collect();
        assert_eq!(groups, [(0, 3), (2, 1)]);
    }

    /// Frames that differ only in how many bytes follow their EOC (padding
    /// of each frame) are one group: what the checks see is whether bytes
    /// follow, and the finding names the count of the first frame.
    #[test]
    fn frames_differing_only_in_trailing_bytes_form_one_group() {
        let good = ht(2, 2, 3, IRV_11, &[tlm()]);
        let padded = |n: usize| [good.clone(), vec![0; n]].concat();
        let e = read_frames(&[padded(3), padded(7), padded(12)], MAX_KEPT_BYTES);
        assert_eq!(e.elements, 3);
        assert_eq!(e.frames.len(), 1);
        assert_eq!(e.frames[0].count, 3);
        let found = App2E::new(App2EEdition::V2023).check_codestream(&e);
        let one: Vec<_> = found
            .iter()
            .filter(|i| i.code == "ST2067-21:2023:5.5.1/FrameNotOneCodestream")
            .collect();
        assert_eq!(one.len(), 1, "{found:#?}");
        assert!(one[0].message.contains("holds 3 bytes after"));
        assert!(one[0]
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("Found in 3 of the 3 frames read"));
        // A frame without trailing bytes is another group.
        let e = read_frames(&[padded(3), good.clone(), padded(5)], MAX_KEPT_BYTES);
        let groups: Vec<(u64, u64)> = e.frames.iter().map(|g| (g.first, g.count)).collect();
        assert_eq!(groups, [(0, 2), (1, 1)]);
    }

    /// The headers kept, once for each shape, are bounded: past the bound
    /// the rest of the file is not read, and CodestreamNotChecked says
    /// why.
    #[test]
    fn the_headers_kept_are_bounded() {
        let a = ht(2, 2, 3, IRV_11, &[tlm()]);
        let b = ht(2, 2, 3, IRV_11, &[]);
        let one = match j2k::parse(&a) {
            Ok(cs) => cs.kept_bytes(),
            Err(e) => panic!("{e:?}"),
        };
        // Room for the first shape, not for a second.
        let e = read_frames(&[a.clone(), a.clone(), b, a.clone()], one + 1);
        assert_eq!(e.elements, 2);
        assert_eq!(e.frames.len(), 1);
        let why = e.rest.as_deref().unwrap_or_default();
        assert!(why.contains("which is more than imferno keeps"), "{why}");
        let (cpl, id) = ht_cpl();
        let files = std::collections::HashMap::from([(id, e)]);
        let found: Vec<_> = codestream_issues([&cpl].into_iter(), &files)
            .into_iter()
            .filter(|i| i.code == "IMFERNO:Mxf/CodestreamNotChecked")
            .collect();
        assert_eq!(found.len(), 1);
        assert!(found[0]
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("the frames after the first 2 were not read"));
    }

    #[test]
    fn frames_not_read_are_a_notice() {
        let (cpl, id) = ht_cpl();
        let good = || Frame::parse(&ht(2, 2, 3, IRV_11, &[tlm()]));
        // The browser: the first frame only.
        let e = frames(
            vec![(1, good())],
            Some("the browser reads only the first frame"),
        );
        let files = std::collections::HashMap::from([(id, e)]);
        let found = codestream_issues([&cpl].into_iter(), &files);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].code, "IMFERNO:Mxf/CodestreamNotChecked");
        assert!(crate::diagnostics::marks_not_validated(&found[0]));
        assert!(found[0]
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("the frames after the first 1 were not read: the browser"));
        // A later frame not read.
        let e = frames(
            vec![
                (2, good()),
                (1, Frame::NotRead("a read failed".into())),
                (3, good()),
            ],
            None,
        );
        let files = std::collections::HashMap::from([(id, e)]);
        let found = codestream_issues([&cpl].into_iter(), &files);
        let codes: Vec<_> = found.iter().map(|i| i.code.as_str()).collect();
        assert_eq!(codes, ["IMFERNO:Mxf/CodestreamNotChecked"]);
        assert!(found[0].detail.as_deref().unwrap_or_default().contains(
            "1 of the 6 frames read could not be read, the first frame 3: a read failed"
        ));
        // Every frame read: no notice.
        let files = std::collections::HashMap::from([(id, frames(vec![(6, good())], None))]);
        assert!(codestream_issues([&cpl].into_iter(), &files).is_empty());
    }

    #[test]
    fn a_first_frame_not_read_is_a_notice() {
        let (cpl, id) = ht_cpl();
        let e = ImageEssence::single(
            "picture.mxf".into(),
            None,
            None,
            None,
            Frame::NotRead("it was not found".into()),
        );
        let files = std::collections::HashMap::from([(id, e)]);
        let found = codestream_issues([&cpl, &cpl].into_iter(), &files);
        let codes: Vec<_> = found.iter().map(|i| i.code.as_str()).collect();
        assert_eq!(codes, ["IMFERNO:Mxf/CodestreamNotChecked"]);
        assert!(crate::diagnostics::marks_not_validated(&found[0]));
        // A limit of imferno's reader is not a fault of the codestream.
        let mut many = ht(2, 2, 0, IRV_11, &[tlm()]);
        many.truncate(many.len() - 2);
        for i in 0..=j2k::MAX_TILE_PARTS {
            many.extend([0xff, 0x90, 0x00, 0x0a]);
            many.extend(((i / 255) as u16).to_be_bytes());
            many.extend(14u32.to_be_bytes());
            many.extend([(i % 255) as u8, 0, 0xff, 0x93]);
        }
        many.extend([0xff, 0xd9]);
        assert!(matches!(Frame::parse(&many), Frame::NotRead(_)));
    }

    #[test]
    fn a_codestream_without_a_tile_part_is_not_one_codestream() {
        assert_eq!(
            codes(App2EEdition::V2023, &ht(2, 2, 0, IRV_11, &[tlm()])),
            ["ST2067-21:2023:5.5.1/FrameNotOneCodestream"]
        );
    }

    fn node(name: &str, children: Vec<Node>) -> Node {
        Node {
            name: name.into(),
            text: String::new(),
            children,
        }
    }

    fn leaf(name: &str, text: &str) -> Node {
        Node {
            name: name.into(),
            text: text.into(),
            children: Vec::new(),
        }
    }

    /// A CDCI descriptor of ComponentDepth `depth` whose sub-descriptor
    /// says Rsiz `rsiz` and Csiz 3.
    fn cdci(depth: &str, rsiz: &str) -> Node {
        let sub = node(
            "JPEG2000SubDescriptor",
            vec![leaf("Rsiz", rsiz), leaf("Xsiz", "16"), leaf("Csiz", "3")],
        );
        node(
            "CDCIDescriptor",
            vec![
                leaf("ComponentDepth", depth),
                node("SubDescriptors", vec![sub]),
            ],
        )
    }

    /// The codes `edition` reports; for a codestream of Rsiz bit 14 (the
    /// HT-J2K fixture) in 2020, whose Table A.10 reserves that bit and
    /// whose table lists no HT-J2K, but CodestreamProfileNotListed, which
    /// `a_frame_is_one_codestream` shows.
    fn codes_with(edition: App2EEdition, descriptor: Node, c: &[u8]) -> Vec<String> {
        let e = ImageEssence::single(
            "picture.mxf".into(),
            Some(descriptor),
            None,
            None,
            Frame::parse(c),
        );
        // SOC, SIZ, Lsiz, then Rsiz.
        let ht_in_2020 = edition == App2EEdition::V2020 && c.get(6).is_some_and(|b| b & 0x40 != 0);
        App2E::new(edition)
            .check_codestream(&e)
            .into_iter()
            .map(|i| i.code)
            .filter(|c| !(ht_in_2020 && c.ends_with("/CodestreamProfileNotListed")))
            .collect()
    }

    fn app2(edition: crate::validation::App2Edition, descriptor: Node, c: &[u8]) -> Vec<String> {
        let e = ImageEssence::single(
            "picture.mxf".into(),
            Some(descriptor),
            None,
            None,
            Frame::parse(c),
        );
        App2E::applying_st2067_20(edition, true)
            .check_codestream(&e)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    #[test]
    fn the_descriptors_carry_the_codestream_values() {
        use crate::validation::App2Edition;
        let c = ht(2, 2, 3, IRV_11, &[tlm()]);
        assert!(codes_with(App2EEdition::V2023, cdci("10", "16384"), &c).is_empty());
        // Rsiz differs.
        let rsiz = cdci("10", "16385");
        assert_eq!(
            codes_with(App2EEdition::V2020, rsiz.clone(), &c),
            ["ST2067-21:2020:6.1.1/CodestreamSubDescriptorMismatch"]
        );
        assert_eq!(
            codes_with(App2EEdition::V2023, rsiz.clone(), &c),
            ["ST2067-21:2023:6.1.1/CodestreamSubDescriptorMismatch"]
        );
        assert_eq!(
            codes_with(App2EEdition::V2026, rsiz.clone(), &c),
            ["ST2067-21:2026:7.1.2/CodestreamSubDescriptorMismatch"]
        );
        assert_eq!(
            app2(App2Edition::V2013, rsiz.clone(), &c),
            ["ST2067-20:2013:6.1.2/CodestreamSubDescriptorMismatch"]
        );
        assert_eq!(
            app2(App2Edition::V2016, rsiz, &c),
            ["ST2067-20:2016:6.1.2/CodestreamSubDescriptorMismatch"]
        );
        // ComponentDepth 12 for 10-bit components.
        let depth = cdci("12", "16384");
        assert_eq!(
            codes_with(App2EEdition::V2020, depth.clone(), &c),
            ["ST2067-21:2020:6.4.1/ComponentDepthValue"]
        );
        assert_eq!(
            codes_with(App2EEdition::V2023, depth.clone(), &c),
            ["ST2067-21:2023:6.4.1/ComponentDepthValue"]
        );
        assert_eq!(
            codes_with(App2EEdition::V2026, depth.clone(), &c),
            ["ST2067-21:2026:7.4.1/ComponentDepthValue"]
        );
        assert_eq!(
            app2(App2Edition::V2013, depth.clone(), &c),
            ["ST2067-20:2013:6.1.2.3.1/ComponentDepthValue"]
        );
        assert_eq!(
            app2(App2Edition::V2016, depth, &c),
            ["ST2067-20:2016:6.1.2.3.1/ComponentDepthValue"]
        );
        // ST 2067-20 has no HT-J2K table: the HT checks do not run.
        let mut bare = c.clone();
        bare.extend([0]);
        assert_eq!(
            app2(App2Edition::V2016, cdci("10", "16384"), &bare),
            ["ST2067-20:2016:5.1.4.1/FrameNotOneCodestream"]
        );
        assert_eq!(
            app2(App2Edition::V2013, cdci("10", "16384"), &bare),
            ["ST2067-20:2013:5.1.4.1/FrameNotOneCodestream"]
        );
    }

    /// An ISO/IEC 15444-1 codestream of Rsiz `rsiz`, `width` by `height`,
    /// as the IMF Single Tile Lossy profiles have it: one tile, Y'C'BC'R
    /// 4:2:2 at 10 bits, CPRL, one layer, 5 levels, 32x32 code-blocks of
    /// style 0, 9-7, precincts 7 then 8, a TLM marker and one tile-part per
    /// component; then the main header segments `extra`.
    fn part1(rsiz: u16, width: u32, height: u32, extra: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let mut c = vec![0xff, 0x4f];
        let mut siz = rsiz.to_be_bytes().to_vec();
        for v in [width, height, 0, 0, width, height, 0, 0] {
            siz.extend(v.to_be_bytes());
        }
        siz.extend([0x00, 0x03, 9, 1, 1, 9, 2, 1, 9, 2, 1]);
        let mut cod = vec![0x01, 0x04, 0x00, 0x01, 0x00, 5, 3, 3, 0x00, 0x00, 0x77];
        cod.extend([0x88; 5]);
        let segs: Vec<(u16, Vec<u8>)> = vec![
            (SIZ, siz),
            (j2k::COD, cod),
            (QCD, vec![0x22, 0x48, 0x00]),
            tlm(),
        ];
        for (m, body) in segs.iter().chain(extra) {
            c.extend(m.to_be_bytes());
            c.extend((body.len() as u16 + 2).to_be_bytes());
            c.extend(body);
        }
        for i in 0..3u8 {
            c.extend([0xff, 0x90, 0x00, 0x0a, 0x00, 0x00]);
            c.extend(18u32.to_be_bytes());
            c.extend([i, 3, 0xff, 0x93, 1, 2, 3, 4]);
        }
        c.extend([0xff, 0xd9]);
        c
    }

    /// `c` without its TLM marker segment.
    fn without_tlm(mut c: Vec<u8>) -> Vec<u8> {
        let at = c.windows(2).position(|w| w == [0xff, 0x55]).unwrap();
        c.drain(at..at + 6);
        c
    }

    /// A CDCI descriptor of Picture Essence Coding label `label` (the
    /// last four bytes) and FrameLayout `layout`.
    fn labelled(label: &str, layout: &str) -> Node {
        node(
            "CDCIDescriptor",
            vec![
                leaf(
                    "PictureCompression",
                    &format!("urn:smpte:ul:060e2b34.0401010d.04010202.{label}"),
                ),
                leaf("FrameLayout", layout),
                node(
                    "SubDescriptors",
                    vec![node("JPEG2000SubDescriptor", Vec::new())],
                ),
            ],
        )
    }

    /// 2k IMF Single Tile Lossy Mainlevel 6 Sublevel 3: Rsiz 0436h, label
    /// 03010212.
    const M6S3: u16 = 0x0436;

    #[test]
    fn a_codestream_of_a_listed_profile_passes() {
        let c = part1(M6S3, 1920, 1080, &[]);
        for ed in [
            App2EEdition::V2020,
            App2EEdition::V2023,
            App2EEdition::V2026,
        ] {
            assert!(codes(ed, &c).is_empty(), "{ed:?}: {:?}", codes(ed, &c));
            assert!(codes_with(ed, labelled("03010212", "FullFrame"), &c).is_empty());
        }
        // 4k lossy at UHD.
        let c = part1(0x0536, 3840, 2160, &[]);
        assert!(codes(App2EEdition::V2023, &c).is_empty());
    }

    #[test]
    fn a_profile_outside_the_table_is_a_warning() {
        // 8k IMF lossy Mainlevel 1 Sublevel 1 at 7680x4320: in the 2026
        // table only.
        let c = part1(0x0611, 7680, 4320, &[]);
        assert_eq!(
            codes(App2EEdition::V2020, &c),
            ["ST2067-21:2020:5.5.2/CodestreamProfileNotListed"]
        );
        assert_eq!(
            codes(App2EEdition::V2023, &c),
            ["ST2067-21:2023:5.5.2/CodestreamProfileNotListed"]
        );
        assert!(codes(App2EEdition::V2026, &c).is_empty());
        let e = ImageEssence::single("picture.mxf".into(), None, None, None, Frame::parse(&c));
        let found = App2E::new(App2EEdition::V2023).check_codestream(&e);
        assert_eq!(found[0].severity, crate::diagnostics::Severity::Warning);
        // A lossy profile at Sublevel 0, a 4k profile at HD.
        assert_eq!(
            codes(App2EEdition::V2026, &part1(0x0406, 1920, 1080, &[])),
            ["ST2067-21:2026:6.5.2/CodestreamProfileNotListed"]
        );
        assert_eq!(
            codes(App2EEdition::V2026, &part1(0x0536, 1920, 1080, &[])),
            ["ST2067-21:2026:6.5.2/CodestreamProfileNotListed"]
        );
        // No profile at all (Rsiz 0).
        assert_eq!(
            codes(App2EEdition::V2020, &part1(0, 1920, 1080, &[])),
            ["ST2067-21:2020:5.5.2/CodestreamProfileNotListed"]
        );
    }

    #[test]
    fn the_profile_constraints_are_errors() {
        let c = without_tlm(part1(M6S3, 1920, 1080, &[]));
        assert_eq!(
            codes(App2EEdition::V2020, &c),
            ["ST2067-21:2020:5.5.2/CodestreamProfileConstraints"]
        );
        assert_eq!(
            codes(App2EEdition::V2023, &c),
            ["ST2067-21:2023:5.5.2/CodestreamProfileConstraints"]
        );
        assert_eq!(
            codes(App2EEdition::V2026, &c),
            ["ST2067-21:2026:6.5.2/CodestreamProfileConstraints"]
        );
        // One finding per broken row: no TLM, and a POC marker.
        let c = without_tlm(part1(M6S3, 1920, 1080, &[(POC, vec![0, 0, 0, 1, 3, 4])]));
        assert_eq!(codes(App2EEdition::V2026, &c).len(), 2);
        // A profile outside the table is still held to its constraints:
        // 4k lossy at 7680 is past its Xsiz.
        let found = codes(App2EEdition::V2026, &part1(0x0536, 7680, 2160, &[]));
        assert_eq!(
            found,
            [
                "ST2067-21:2026:6.5.2/CodestreamProfileNotListed",
                "ST2067-21:2026:6.5.2/CodestreamProfileConstraints"
            ]
        );
    }

    /// Before 2016 (App #2E) and in ST 2067-20 the profile tables are not
    /// compared, but an HT-J2K codestream (Rsiz bit 14) under a JPEG 2000
    /// Part 1 label is reported:
    /// the label does not reflect the coding used (ST 2067-20:2013 and 2016
    /// §6.1.2.1.8, ST 2067-21:2016 §6.1.4; ST 2067-21:2014 has no such
    /// clause, its CPLs get the ST 2067-20:2013 rule).
    #[test]
    fn a_part_1_label_over_an_ht_codestream_is_reported_before_2020() {
        use crate::validation::App2Edition;
        let ht_cs = ht(2, 2, 3, IRV_11, &[tlm()]);
        let run = |checker: App2E, label: &str, c: &[u8]| -> Vec<String> {
            let e = ImageEssence::single(
                "picture.mxf".into(),
                Some(labelled(label, "FullFrame")),
                None,
                None,
                Frame::parse(c),
            );
            checker
                .check_codestream(&e)
                .into_iter()
                .map(|i| i.code)
                .filter(|c| c.ends_with("/PictureEssenceCodingRsiz"))
                .collect()
        };
        // Broadcast Contribution Single Tile Level 3.
        let bcst = "03010113";
        assert_eq!(
            run(App2E::new(App2EEdition::V2016), bcst, &ht_cs),
            ["ST2067-21:2016:6.1.4/PictureEssenceCodingRsiz"]
        );
        assert!(run(App2E::new(App2EEdition::V2014), bcst, &ht_cs).is_empty());
        for (ed, standalone, want) in [
            (
                App2Edition::V2013,
                true,
                Some("ST2067-20:2013:6.1.2.1.8/PictureEssenceCodingRsiz"),
            ),
            (
                App2Edition::V2016,
                true,
                Some("ST2067-20:2016:6.1.2.1.8/PictureEssenceCodingRsiz"),
            ),
            // App #2E 2014 on ST 2067-20:2013.
            (
                App2Edition::V2013,
                false,
                Some("ST2067-20:2013:6.1.2.1.8/PictureEssenceCodingRsiz"),
            ),
            // App #2E 2016: ST 2067-21:2016 §6.1.4 reports it.
            (App2Edition::V2016, false, None),
        ] {
            let found = run(App2E::applying_st2067_20(ed, standalone), bcst, &ht_cs);
            assert_eq!(
                found,
                want.into_iter().collect::<Vec<_>>(),
                "{ed:?} {standalone}"
            );
        }
        // ST 2067-21:2016 reads Rsiz by ISO/IEC 15444-1:2004/Amd 7 (ITU-T
        // T.800 Amendment 7): a Part 1 codestream under a label of another
        // profile is reported, under its own label not. The HT-J2K label
        // over the HT-J2K codestream (an Rsiz Amd 7 reserves) is not
        // compared (J2KRequired reports the label).
        let p1 = part1(M6S3, 1920, 1080, &[]);
        assert_eq!(
            run(App2E::new(App2EEdition::V2016), bcst, &p1),
            ["ST2067-21:2016:6.1.4/PictureEssenceCodingRsiz"]
        );
        assert!(run(App2E::new(App2EEdition::V2016), "03010212", &p1).is_empty());
        assert!(run(App2E::new(App2EEdition::V2016), "03010801", &ht_cs).is_empty());
    }

    #[test]
    fn the_picture_essence_coding_names_the_codestream_profile() {
        let c = part1(M6S3, 1920, 1080, &[]);
        // Sublevel 2 (03010211) for a Sublevel 3 codestream.
        let s2 = labelled("03010211", "FullFrame");
        assert_eq!(
            codes_with(App2EEdition::V2020, s2.clone(), &c),
            ["ST2067-21:2020:6.2.5/PictureEssenceCodingRsiz"]
        );
        assert_eq!(
            codes_with(App2EEdition::V2023, s2.clone(), &c),
            ["ST2067-21:2023:6.2.5/PictureEssenceCodingRsiz"]
        );
        assert_eq!(
            codes_with(App2EEdition::V2026, s2, &c),
            ["ST2067-21:2026:7.2.5/PictureEssenceCodingRsiz"]
        );
        // The HT-J2K label for a codestream without Rsiz bit 14.
        assert_eq!(
            codes_with(App2EEdition::V2023, labelled("03010801", "FullFrame"), &c),
            ["ST2067-21:2023:6.2.5/PictureEssenceCodingRsiz"]
        );
        // Broadcast Contribution Single Tile Level 3 (03010113, Rsiz
        // 0103h) matches; the JPEG 2000 node label is not compared.
        let bcp = part1(0x0103, 1920, 1080, &[]);
        assert!(
            codes_with(App2EEdition::V2020, labelled("03010113", "FullFrame"), &bcp).is_empty()
        );
        assert!(codes_with(App2EEdition::V2020, labelled("03010100", "FullFrame"), &c).is_empty());
        // The HT-J2K label and an HT-J2K codestream.
        let h = ht(2, 2, 3, IRV_11, &[tlm()]);
        assert!(codes_with(App2EEdition::V2026, labelled("03010801", "FullFrame"), &h).is_empty());
    }

    #[test]
    fn editions_citing_an_absent_15444_1_text_are_not_checked() {
        use crate::validation::App2Edition;
        // ST 2067-20 (ISO/IEC 15444-1 Amd 3), and ST 2067-21:2014, which
        // has no profile table.
        let c = without_tlm(part1(0x0611, 7680, 4320, &[]));
        let label = labelled("03010211", "FullFrame");
        assert!(codes_with(App2EEdition::V2014, label.clone(), &c).is_empty());
        // ST 2067-21:2016 reads ISO/IEC 15444-1:2004/Amd 7 (ITU-T T.800
        // Amendment 7): its Table 5 has no 8k column.
        assert!(codes_with(App2EEdition::V2016, label.clone(), &c)
            .contains(&"ST2067-21:2016:5.3/CodestreamProfileNotListed".to_string()));
        assert!(app2(App2Edition::V2013, label.clone(), &c).is_empty());
        assert!(app2(App2Edition::V2016, label, &c).is_empty());
    }

    /// The HT-J2K fixture with its CAP marker segment replaced by one of
    /// Pcap `pcap` (and one Ccap of 0023h), or left out for `None`.
    fn ht_cap(pcap: Option<u32>) -> Vec<u8> {
        let mut c = ht(2, 2, 3, IRV_11, &[tlm()]);
        let at = c.windows(2).position(|w| w == [0xff, 0x50]).unwrap();
        let len = usize::from(u16::from_be_bytes([c[at + 2], c[at + 3]]));
        let cap: Vec<u8> = match pcap {
            None => Vec::new(),
            Some(p) => {
                let mut s = vec![0xff, 0x50, 0x00, 0x08];
                s.extend(p.to_be_bytes());
                s.extend(IRV_11.to_be_bytes());
                s
            }
        };
        c.splice(at..at + 2 + len, cap);
        c
    }

    fn details(edition: App2EEdition, descriptor: Option<Node>, c: &[u8]) -> Vec<String> {
        let e = ImageEssence::single(
            "picture.mxf".into(),
            descriptor,
            None,
            None,
            Frame::parse(c),
        );
        App2E::new(edition)
            .check_codestream(&e)
            .into_iter()
            .filter_map(|i| i.detail)
            .collect()
    }

    /// ST 2067-21:2020 cites ITU-T T.800 (11/2015), whose Table A.10
    /// reserves Rsiz bit 14, and no ISO/IEC 15444-15.
    #[test]
    fn rsiz_bit_14_is_a_reserved_value_in_2020() {
        let c = ht(2, 2, 3, IRV_11, &[tlm()]);
        let d = details(App2EEdition::V2020, None, &c);
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(
            d[0].contains(
                "Rsiz 4000h: a value that ITU-T T.800 (11/2015) | ISO/IEC 15444-1:2016 \
                 Table A.10 reserves"
            ),
            "{d:?}"
        );
        assert!(!d[0].contains("HT-J2K"), "{d:?}");
        // A profile label for it: the label names a profile the Rsiz does
        // not, said without HT-J2K.
        let d = details(
            App2EEdition::V2020,
            Some(labelled("03010212", "FullFrame")),
            &c,
        );
        let label = d
            .iter()
            .find(|d| d.starts_with("Picture Essence Coding"))
            .unwrap();
        assert!(label.contains("Table A.10 reserves"), "{label}");
        assert!(!label.contains("HT-J2K"), "{label}");
        // The HT-J2K label: not compared with a reserved Rsiz, compared
        // with a profile.
        assert_eq!(
            codes_with(App2EEdition::V2020, labelled("03010801", "FullFrame"), &c),
            Vec::<String>::new()
        );
        let d = details(
            App2EEdition::V2020,
            Some(labelled("03010801", "FullFrame")),
            &part1(M6S3, 1920, 1080, &[]),
        );
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(
            d[0].contains("names HT-J2K (ISO/IEC 15444-15, which ST 2067-21:2020"),
            "{d:?}"
        );
    }

    /// From 2023 on, Rsiz bit 14 is HT-J2K only with Pcap15 in the CAP
    /// marker segment (ITU-T T.800 (06/2019) Table A.10 NOTE 1, ITU-T
    /// T.814 A.2 and A.3.1).
    #[test]
    fn rsiz_bit_14_is_ht_j2k_with_pcap15() {
        let ht_label = || labelled("03010801", "FullFrame");
        // Pcap15: listed, and the HT-J2K label names it.
        let c = ht_cap(Some(1 << 17));
        for ed in [App2EEdition::V2023, App2EEdition::V2026] {
            assert!(codes_with(ed, ht_label(), &c).is_empty(), "{ed:?}");
        }

        // Another extended capability (Pcap16): not in the table, the
        // HT-J2K label does not name it, and the HT table has its Pcap row.
        let c = ht_cap(Some(1 << 16));
        assert_eq!(
            codes_with(App2EEdition::V2023, ht_label(), &c),
            [
                "ST2067-21:2023:5.5.2/CodestreamProfileNotListed",
                "ST2067-21:2023:6.2.5/PictureEssenceCodingRsiz",
                "ST2067-21:2023:I/HtCodestreamConstraints",
            ]
        );
        let d = details(App2EEdition::V2026, Some(ht_label()), &c);
        assert!(
            d.iter().any(|d| d.contains(
                "extended capabilities (Rsiz bit 14) that the CAP marker segment does not \
                 identify as ISO/IEC 15444-15 (Pcap 00010000h, Pcap15 not set)"
            )),
            "{d:?}"
        );

        // No CAP marker segment: not in the table, and the HT table's
        // Capabilities row.
        let c = ht_cap(None);
        assert_eq!(
            codes_with(App2EEdition::V2026, ht_label(), &c),
            [
                "ST2067-21:2026:6.5.2/CodestreamProfileNotListed",
                "ST2067-21:2026:7.2.5/PictureEssenceCodingRsiz",
                "ST2067-21:2026:H/HtCodestreamConstraints",
            ]
        );
        let d = details(App2EEdition::V2023, None, &c);
        assert!(
            d.iter()
                .any(|d| d.contains("with no CAP marker segment to identify them")),
            "{d:?}"
        );
        assert!(
            d.iter()
                .any(|d| d.contains("no CAP marker segment (the table has Pcap15")),
            "{d:?}"
        );
    }

    // ── Track File header and sampling (2020/2023 §5.2.2.8, §5.5.3,
    //    §6.1.1, §6.2.1.1, §6.5.1; 2026 §6.2.3.8, §6.5.3, §7.1.2,
    //    §7.2.1.2, §7.5.1) ──

    const EDITIONS: [App2EEdition; 3] = [
        App2EEdition::V2020,
        App2EEdition::V2023,
        App2EEdition::V2026,
    ];

    /// A JPEG 2000 essence container label of content kind `kind` (byte
    /// 15).
    fn container(kind: u8) -> String {
        format!("urn:smpte:ul:060e2b34.0401010d.0d010301.020c{kind:02x}00")
    }

    /// A File Descriptor `class` with the items `items`, and a JPEG 2000
    /// sub-descriptor.
    fn descriptor(class: &str, items: &[(&str, &str)]) -> Node {
        let mut children: Vec<Node> = items.iter().map(|(n, v)| leaf(n, v)).collect();
        children.push(node(
            "SubDescriptors",
            vec![node("JPEG2000SubDescriptor", Vec::new())],
        ));
        node(class, children)
    }

    /// The codes `edition` reports for the descriptor `d`, the first
    /// element key `key` and the codestream `c`, but those of the rules
    /// in `skip`.
    fn found(
        edition: App2EEdition,
        d: Node,
        key: Option<[u8; 16]>,
        c: &[u8],
        skip: &[&str],
    ) -> Vec<String> {
        let e = ImageEssence::single("picture.mxf".into(), Some(d), None, key, Frame::parse(c));
        App2E::new(edition)
            .check_codestream(&e)
            .into_iter()
            .map(|i| i.code)
            .filter(|c| !skip.iter().any(|s| c.ends_with(&format!("/{s}"))))
            .collect()
    }

    /// The 2k IMF codestream of [`part1`] (1920x1080) with (XRsiz, YRsiz)
    /// `comps` and XOsiz `xosiz` (Xsiz grown by it, so the image stays
    /// 1920 wide).
    fn sampled(comps: [(u8, u8); 3], xosiz: u32) -> Vec<u8> {
        let mut c = part1(M6S3, 1920, 1080, &[]);
        // SOC, SIZ, Lsiz: the body from byte 6. Xsiz at 8, XOsiz at 16,
        // the components (Ssiz, XRsiz, YRsiz) from 42.
        c[8..12].copy_from_slice(&(1920 + xosiz).to_be_bytes());
        c[16..20].copy_from_slice(&xosiz.to_be_bytes());
        for (i, (x, y)) in comps.into_iter().enumerate() {
            c[43 + 3 * i] = x;
            c[44 + 3 * i] = y;
        }
        c
    }

    const Y422: [(u8, u8); 3] = [(1, 1), (2, 1), (2, 1)];
    const ALL_FULL: [(u8, u8); 3] = [(1, 1), (1, 1), (1, 1)];

    #[test]
    fn progressive_essence_is_labelled_p1() {
        let c = part1(M6S3, 1920, 1080, &[]);
        let progressive = |kind: u8| {
            descriptor(
                "CDCIDescriptor",
                &[
                    ("FrameLayout", "FullFrame"),
                    ("ContainerFormat", &container(kind)),
                ],
            )
        };
        for ed in EDITIONS {
            assert!(found(ed, progressive(0x06), None, &c, &[]).is_empty());
        }
        // FU, which ST 422:2014 and :2019 prohibit, and the other modes.
        for kind in [0x01, 0x02, 0x03, 0x04, 0x05] {
            assert_eq!(
                found(App2EEdition::V2020, progressive(kind), None, &c, &[]),
                ["ST2067-21:2020:6.1.1/WrappingNotP1"],
                "{kind:02x}"
            );
        }
        assert_eq!(
            found(App2EEdition::V2023, progressive(0x01), None, &c, &[]),
            ["ST2067-21:2023:6.1.1/WrappingNotP1"]
        );
        assert_eq!(
            found(App2EEdition::V2026, progressive(0x01), None, &c, &[]),
            ["ST2067-21:2026:7.1.2/WrappingNotP1"]
        );
        // Not in 2014 and 2016, which have no wrapping clause; ST 2067-20
        // §6.1.2, which they apply, reports it (2013 cites ST 422:2013,
        // 2016 ST 422:2014; both prohibit FU).
        for ed in [App2EEdition::V2014, App2EEdition::V2016] {
            assert!(found(ed, progressive(0x01), None, &c, &[]).is_empty());
        }
        for (ed, code) in [
            (
                crate::validation::App2Edition::V2013,
                "ST2067-20:2013:6.1.2/WrappingNotP1",
            ),
            (
                crate::validation::App2Edition::V2016,
                "ST2067-20:2016:6.1.2/WrappingNotP1",
            ),
        ] {
            let codes = app2(ed, progressive(0x01), &c);
            assert!(codes.iter().any(|x| x == code), "{codes:?}");
            assert!(!app2(ed, progressive(0x06), &c)
                .iter()
                .any(|x| x.ends_with("/WrappingNotP1")));
        }
        // Another container (here the encrypted one of ST 429-6) is not
        // read as a wrapping mode.
        let encrypted = descriptor(
            "CDCIDescriptor",
            &[
                ("FrameLayout", "FullFrame"),
                (
                    "ContainerFormat",
                    "urn:smpte:ul:060e2b34.04010107.0d010301.020b0100",
                ),
            ],
        );
        assert!(found(App2EEdition::V2020, encrypted, None, &c, &[]).is_empty());
    }

    #[test]
    fn interlaced_essence_is_wrapped_i1() {
        // A 1920x540 field.
        let c = part1(M6S3, 1920, 540, &[]);
        let interlaced = |kind: u8| {
            descriptor(
                "CDCIDescriptor",
                &[
                    ("FrameLayout", "SeparateFields"),
                    ("ContainerFormat", &container(kind)),
                ],
            )
        };
        let key = |count: u8| {
            let mut k = [
                0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x15, 0,
                0x08, 0x01,
            ];
            k[13] = count;
            Some(k)
        };
        for ed in EDITIONS {
            assert!(found(ed, interlaced(0x03), key(2), &c, &[]).is_empty());
        }
        for kind in [0x01, 0x02, 0x04, 0x05, 0x06] {
            assert_eq!(
                found(App2EEdition::V2023, interlaced(kind), key(2), &c, &[]),
                ["ST2067-21:2023:6.1.1/WrappingNotI1"],
                "{kind:02x}"
            );
        }
        // Labelled I1, but one element per picture element.
        assert_eq!(
            found(App2EEdition::V2026, interlaced(0x03), key(1), &c, &[]),
            ["ST2067-21:2026:7.1.2/WrappingNotI1"]
        );
        assert_eq!(
            found(App2EEdition::V2020, interlaced(0x03), key(1), &c, &[]),
            ["ST2067-21:2020:6.1.1/WrappingNotI1"]
        );
        // Without the key (encrypted essence) only the label is read.
        assert!(found(App2EEdition::V2020, interlaced(0x03), None, &c, &[]).is_empty());
        // Another FrameLayout is FrameLayout's own finding.
        let mixed = descriptor(
            "CDCIDescriptor",
            &[
                ("FrameLayout", "MixedFields"),
                ("ContainerFormat", &container(0x02)),
            ],
        );
        assert!(found(App2EEdition::V2020, mixed, None, &c, &[]).is_empty());
    }

    /// ST 422:2013 and :2014 §6.1.3, :2019 §6.1.1.3: picture element numbers
    /// from 00h to 7Fh, the same throughout the container, shared by the
    /// two fields of an I1 picture element.
    #[test]
    fn picture_element_numbers_stay_the_same() {
        let c = part1(M6S3, 1920, 1080, &[]);
        // An Image Track File wrapped in `kind`, whose keys have Essence
        // Element Count `count` and the numbers `numbers` (number, how many
        // elements), in that order.
        let with = |kind: u8, count: u8, numbers: &[(u8, u64)]| {
            let layout = if kind == 0x03 {
                "SeparateFields"
            } else {
                "FullFrame"
            };
            let d = descriptor(
                "CDCIDescriptor",
                &[
                    ("FrameLayout", layout),
                    ("ContainerFormat", &container(kind)),
                ],
            );
            let mut e = ImageEssence::single(
                "picture.mxf".into(),
                Some(d),
                Some(0),
                None,
                Frame::parse(&c),
            );
            e.element_count = count;
            let mut first = 0;
            for &(number, n) in numbers {
                e.numbers.push(ElementNumber {
                    number,
                    first,
                    at: 100 * first,
                    count: n,
                });
                first += n;
            }
            e
        };
        let codes = |checker: App2E, e: &ImageEssence| -> Vec<String> {
            checker
                .check_codestream(e)
                .into_iter()
                .map(|i| i.code)
                .filter(|c| c.ends_with("/PictureElementNumber"))
                .collect()
        };
        let new = App2E::new;
        // One picture element: P1 numbers it once, I1 gives its two fields
        // one number.
        assert!(codes(new(App2EEdition::V2020), &with(0x06, 1, &[(1, 24)])).is_empty());
        assert!(codes(new(App2EEdition::V2023), &with(0x03, 2, &[(1, 48)])).is_empty());
        // Two picture elements in each item may carry two numbers.
        assert!(codes(
            new(App2EEdition::V2026),
            &with(0x06, 2, &[(1, 24), (2, 24)])
        )
        .is_empty());
        // The number changes.
        assert_eq!(
            codes(
                new(App2EEdition::V2020),
                &with(0x06, 1, &[(1, 10), (2, 14)])
            ),
            ["ST2067-21:2020:6.1.1/PictureElementNumber"]
        );
        // The two fields of an I1 picture element numbered apart.
        assert_eq!(
            codes(new(App2EEdition::V2026), &with(0x03, 2, &[(1, 1), (2, 1)])),
            ["ST2067-21:2026:7.1.2/PictureElementNumber"]
        );
        // A number above 7Fh.
        assert_eq!(
            codes(new(App2EEdition::V2023), &with(0x06, 1, &[(0x80, 24)])),
            ["ST2067-21:2023:6.1.1/PictureElementNumber"]
        );
        // 2014 and 2016 have no such clause of their own; ST 2067-20
        // §6.1.2, which they and Application #2 apply, reports it.
        let changing = with(0x06, 1, &[(1, 1), (2, 1)]);
        for ed in [App2EEdition::V2014, App2EEdition::V2016] {
            assert!(codes(new(ed), &changing).is_empty());
        }
        for (ed, code) in [
            (
                crate::validation::App2Edition::V2013,
                "ST2067-20:2013:6.1.2/PictureElementNumber",
            ),
            (
                crate::validation::App2Edition::V2016,
                "ST2067-20:2016:6.1.2/PictureElementNumber",
            ),
        ] {
            assert_eq!(
                codes(App2E::applying_st2067_20(ed, true), &changing),
                [code]
            );
        }
        // At most five numbers are named.
        let many: Vec<(u8, u64)> = (1..=8).map(|n| (n, 1)).collect();
        let issues = new(App2EEdition::V2020).check_codestream(&with(0x06, 1, &many));
        let detail = issues
            .iter()
            .find(|i| i.code.ends_with("/PictureElementNumber"))
            .and_then(|i| i.detail.clone())
            .unwrap_or_default();
        assert!(detail.contains("and 2 more"), "{detail}");
        // The walk collects the numbers of the keys.
        let e = read_frames(&[c.clone(), c.clone(), c], MAX_KEPT_BYTES);
        assert_eq!(e.element_count, 1);
        assert_eq!(
            e.numbers,
            [ElementNumber {
                number: 1,
                first: 0,
                at: e.numbers[0].at,
                count: 3
            }]
        );
    }

    #[test]
    fn the_track_file_descriptor_is_cdci_or_rgba() {
        let c = part1(M6S3, 1920, 1080, &[]);
        for name in ["CDCIDescriptor", "RGBADescriptor"] {
            for ed in EDITIONS {
                // The codestream is 4:2:2, which an RGBA descriptor
                // breaks otherwise.
                assert_eq!(
                    found(
                        ed,
                        descriptor(name, &[]),
                        None,
                        &c,
                        &["RgbaDescriptorSubsampled"]
                    ),
                    Vec::<String>::new(),
                    "{name}"
                );
            }
        }
        let generic = || descriptor("GenericPictureEssenceDescriptor", &[]);
        assert_eq!(
            found(App2EEdition::V2020, generic(), None, &c, &[]),
            ["ST2067-21:2020:6.1.1/DescriptorNotCdciOrRgba"]
        );
        assert_eq!(
            found(App2EEdition::V2023, generic(), None, &c, &[]),
            ["ST2067-21:2023:6.1.1/DescriptorNotCdciOrRgba"]
        );
        assert_eq!(
            found(App2EEdition::V2026, generic(), None, &c, &[]),
            ["ST2067-21:2026:7.1.2/DescriptorNotCdciOrRgba"]
        );
        // 2014 and 2016 carry no such clause.
        assert!(found(App2EEdition::V2016, generic(), None, &c, &[]).is_empty());
        assert!(found(App2EEdition::V2014, generic(), None, &c, &[]).is_empty());
    }

    #[test]
    fn st2067_20_checks_the_track_file_too() {
        use crate::validation::App2Edition;
        let c = part1(M6S3, 1920, 1080, &[]);
        let run = |ed: App2Edition, e: &ImageEssence| -> Vec<String> {
            App2E::applying_st2067_20(ed, true)
                .check_codestream(e)
                .into_iter()
                .map(|i| i.code)
                .collect()
        };
        let one = |ed: App2Edition, d: Node, c: &[u8]| app2(ed, d, c);
        let has = |codes: &[String], code: &str| codes.iter().any(|c| c == code);
        let cdci = |h: &str| descriptor("CDCIDescriptor", &[("HorizontalSubsampling", h)]);
        let bare = node("CDCIDescriptor", vec![leaf("FrameLayout", "FullFrame")]);
        let interlaced = descriptor(
            "CDCIDescriptor",
            &[
                ("FrameLayout", "SeparateFields"),
                ("ContainerFormat", &container(0x06)),
            ],
        );
        let field = |h: u32| {
            let mut f = part1(M6S3, 1920, h, &[]);
            f[28..32].copy_from_slice(&540u32.to_be_bytes());
            f
        };
        let (f540, f539) = (field(540), field(539));
        let odd = sized(
            Some(interlaced.clone()),
            &[(&f540, 99), (&f539, 99)],
            (25, 1),
        );
        for (ed, label) in [(App2Edition::V2013, "2013"), (App2Edition::V2016, "2016")] {
            let code = |clause: &str, rule: &str| format!("ST2067-20:{label}:{clause}/{rule}");
            let codes = one(ed, bare.clone(), &c);
            assert!(
                has(&codes, &code("6.1.2.4.1", "Jpeg2000SubDescriptorMissing")),
                "{codes:?}"
            );
            let codes = one(ed, cdci("1"), &sampled(Y422, 0));
            assert!(has(&codes, &code("5.1.3.9", "Sampling444")), "{codes:?}");
            let codes = one(ed, cdci("2"), &sampled(ALL_FULL, 0));
            assert!(has(&codes, &code("5.1.3.9", "Sampling422")), "{codes:?}");
            let codes = one(ed, descriptor("RGBADescriptor", &[]), &sampled(Y422, 0));
            assert!(
                has(&codes, &code("6.1.2", "RgbaDescriptorSubsampled")),
                "{codes:?}"
            );
            let codes = one(
                ed,
                descriptor("CDCIDescriptor", &[("StoredWidth", "1000")]),
                &c,
            );
            assert!(has(&codes, &code("6.1.2.1.2", "StoredSize")), "{codes:?}");
            let codes = run(ed, &odd);
            assert!(
                has(&codes, &code("5.1.3.3", "InterlacedLinesOdd")),
                "{codes:?}"
            );
            // An interlaced picture labelled P1.
            assert!(has(&codes, &code("6.1.2", "WrappingNotI1")), "{codes:?}");
        }
        // The literal codes, edition by edition.
        let codes = one(App2Edition::V2013, bare.clone(), &c);
        assert!(has(
            &codes,
            "ST2067-20:2013:6.1.2.4.1/Jpeg2000SubDescriptorMissing"
        ));
        let codes = one(App2Edition::V2016, bare, &c);
        assert!(has(
            &codes,
            "ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptorMissing"
        ));
        let codes = one(App2Edition::V2013, cdci("1"), &sampled(Y422, 0));
        assert!(has(&codes, "ST2067-20:2013:5.1.3.9/Sampling444"));
        let codes = one(App2Edition::V2013, cdci("2"), &sampled(ALL_FULL, 0));
        assert!(has(&codes, "ST2067-20:2013:5.1.3.9/Sampling422"));
        let codes = one(App2Edition::V2016, cdci("2"), &sampled(ALL_FULL, 0));
        assert!(has(&codes, "ST2067-20:2016:5.1.3.9/Sampling422"));
        let codes = one(
            App2Edition::V2016,
            descriptor("RGBADescriptor", &[]),
            &sampled(Y422, 0),
        );
        assert!(has(&codes, "ST2067-20:2016:6.1.2/RgbaDescriptorSubsampled"));
        let codes = one(
            App2Edition::V2013,
            descriptor("CDCIDescriptor", &[("StoredWidth", "1000")]),
            &c,
        );
        assert!(has(&codes, "ST2067-20:2013:6.1.2.1.2/StoredSize"));
        let codes = run(App2Edition::V2013, &odd);
        assert!(has(&codes, "ST2067-20:2013:5.1.3.3/InterlacedLinesOdd"));
        assert!(has(&codes, "ST2067-20:2013:6.1.2/WrappingNotI1"));
        let codes = run(App2Edition::V2016, &odd);
        assert!(has(&codes, "ST2067-20:2016:5.1.3.3/InterlacedLinesOdd"));
        assert!(has(&codes, "ST2067-20:2016:6.1.2/WrappingNotI1"));
    }

    #[test]
    fn the_track_file_has_a_jpeg2000_sub_descriptor() {
        let c = part1(M6S3, 1920, 1080, &[]);
        let bare = node("CDCIDescriptor", vec![leaf("FrameLayout", "FullFrame")]);
        assert_eq!(
            found(App2EEdition::V2020, bare.clone(), None, &c, &[]),
            ["ST2067-21:2020:6.5.1/Jpeg2000SubDescriptorMissing"]
        );
        assert_eq!(
            found(App2EEdition::V2023, bare.clone(), None, &c, &[]),
            ["ST2067-21:2023:6.5.1/Jpeg2000SubDescriptorMissing"]
        );
        assert_eq!(
            found(App2EEdition::V2026, bare.clone(), None, &c, &[]),
            ["ST2067-21:2026:7.5.1/Jpeg2000SubDescriptorMissing"]
        );
        assert!(found(App2EEdition::V2016, bare.clone(), None, &c, &[]).is_empty());
        assert!(found(
            App2EEdition::V2020,
            descriptor("CDCIDescriptor", &[]),
            None,
            &c,
            &[]
        )
        .is_empty());
        // Header metadata, read when the first frame is not.
        let e = ImageEssence::single(
            "picture.mxf".into(),
            Some(bare),
            None,
            None,
            Frame::NotRead("past what imferno reads".into()),
        );
        let codes: Vec<String> = App2E::new(App2EEdition::V2020)
            .check_codestream(&e)
            .into_iter()
            .map(|i| i.code)
            .collect();
        assert_eq!(codes, ["ST2067-21:2020:6.5.1/Jpeg2000SubDescriptorMissing"]);
    }

    #[test]
    fn the_stored_size_is_the_codestream_size() {
        let sized = |w: &str, h: &str, layout: &str| {
            descriptor(
                "CDCIDescriptor",
                &[
                    ("StoredWidth", w),
                    ("StoredHeight", h),
                    ("FrameLayout", layout),
                ],
            )
        };
        let frame = part1(M6S3, 1920, 1080, &[]);
        let field = part1(M6S3, 1920, 540, &[]);
        for ed in EDITIONS {
            assert!(found(ed, sized("1920", "1080", "FullFrame"), None, &frame, &[]).is_empty());
            // Interlaced: the field height.
            assert!(found(
                ed,
                sized("1920", "540", "SeparateFields"),
                None,
                &field,
                &[]
            )
            .is_empty());
        }
        assert_eq!(
            found(
                App2EEdition::V2020,
                sized("1000", "1080", "FullFrame"),
                None,
                &frame,
                &[]
            ),
            ["ST2067-21:2020:6.2.1.1/StoredSize"]
        );
        assert_eq!(
            found(
                App2EEdition::V2023,
                sized("1920", "1080", "SeparateFields"),
                None,
                &field,
                &[]
            ),
            ["ST2067-21:2023:6.2.1.1/StoredSize"]
        );
        assert_eq!(
            found(
                App2EEdition::V2026,
                sized("1920", "1079", "FullFrame"),
                None,
                &frame,
                &[]
            ),
            ["ST2067-21:2026:7.2.1.2/StoredSize"]
        );
        // ST 2067-20 §6.1.2.1.2 (Table 8) gets it from the Track File too.
        let codes = app2(
            crate::validation::App2Edition::V2016,
            sized("1000", "1080", "FullFrame"),
            &frame,
        );
        assert!(
            codes.contains(&"ST2067-20:2016:6.1.2.1.2/StoredSize".to_string()),
            "{codes:?}"
        );
        assert!(!app2(
            crate::validation::App2Edition::V2013,
            sized("1920", "1080", "FullFrame"),
            &frame
        )
        .iter()
        .any(|x| x.ends_with("/StoredSize")));
    }

    #[test]
    fn the_codestream_is_sampled_as_the_descriptor_says() {
        let cdci = |h: &str| descriptor("CDCIDescriptor", &[("HorizontalSubsampling", h)]);
        let rgba = descriptor("RGBADescriptor", &[]);
        let origin = ["CodestreamProfileConstraints"];
        for ed in EDITIONS {
            assert!(found(ed, cdci("2"), None, &sampled(Y422, 0), &[]).is_empty());
            assert!(found(ed, cdci("1"), None, &sampled(ALL_FULL, 0), &[]).is_empty());
            assert!(found(ed, rgba.clone(), None, &sampled(ALL_FULL, 0), &[]).is_empty());
        }
        // 4:4:4 described, 4:2:2 coded.
        assert_eq!(
            found(App2EEdition::V2020, cdci("1"), None, &sampled(Y422, 0), &[]),
            ["ST2067-21:2020:5.2.2.8/Sampling444"]
        );
        assert_eq!(
            found(App2EEdition::V2026, cdci("1"), None, &sampled(Y422, 0), &[]),
            ["ST2067-21:2026:6.2.3.8/Sampling444"]
        );
        assert_eq!(
            found(App2EEdition::V2023, cdci("1"), None, &sampled(Y422, 0), &[]),
            ["ST2067-21:2023:5.2.2.8/Sampling444"]
        );
        // 4:2:2 described, 4:4:4 coded; or the chroma on odd Y' samples.
        assert_eq!(
            found(
                App2EEdition::V2023,
                cdci("2"),
                None,
                &sampled(ALL_FULL, 0),
                &[]
            ),
            ["ST2067-21:2023:5.2.2.8/Sampling422"]
        );
        assert_eq!(
            found(
                App2EEdition::V2020,
                cdci("2"),
                None,
                &sampled(Y422, 1),
                &origin
            ),
            ["ST2067-21:2020:5.2.2.8/Sampling422"]
        );
        assert!(found(
            App2EEdition::V2020,
            cdci("2"),
            None,
            &sampled(Y422, 2),
            &origin
        )
        .is_empty());
        // Vertically sub-sampled chroma is not 4:2:2.
        assert_eq!(
            found(
                App2EEdition::V2026,
                cdci("2"),
                None,
                &sampled([(1, 1), (2, 2), (2, 2)], 0),
                &origin
            ),
            ["ST2067-21:2026:6.2.3.8/Sampling422"]
        );
        // An RGBA descriptor over 4:2:2 components.
        assert_eq!(
            found(
                App2EEdition::V2020,
                rgba.clone(),
                None,
                &sampled(Y422, 0),
                &[]
            ),
            ["ST2067-21:2020:6.1.1/RgbaDescriptorSubsampled"]
        );
        assert_eq!(
            found(
                App2EEdition::V2026,
                rgba.clone(),
                None,
                &sampled(Y422, 0),
                &[]
            ),
            ["ST2067-21:2026:7.1.2/RgbaDescriptorSubsampled"]
        );
        assert_eq!(
            found(
                App2EEdition::V2023,
                rgba.clone(),
                None,
                &sampled(Y422, 0),
                &[]
            ),
            ["ST2067-21:2023:6.1.1/RgbaDescriptorSubsampled"]
        );
        // None of them in 2016 or ST 2067-20.
        assert!(found(
            App2EEdition::V2016,
            rgba.clone(),
            None,
            &sampled(Y422, 0),
            &[]
        )
        .is_empty());
        // ST 2067-20 §5.1.3.9 and §6.1.2 report them on the Track File.
        let codes = app2(
            crate::validation::App2Edition::V2016,
            cdci("1"),
            &sampled(Y422, 0),
        );
        assert!(
            codes.contains(&"ST2067-20:2016:5.1.3.9/Sampling444".to_string()),
            "{codes:?}"
        );
        let codes = app2(
            crate::validation::App2Edition::V2013,
            rgba.clone(),
            &sampled(Y422, 0),
        );
        assert!(
            codes.contains(&"ST2067-20:2013:6.1.2/RgbaDescriptorSubsampled".to_string()),
            "{codes:?}"
        );
        let codes = app2(
            crate::validation::App2Edition::V2013,
            cdci("2"),
            &sampled([(2, 1), (1, 1), (2, 1)], 0),
        );
        assert_eq!(codes, ["ST2067-20:2013:5.1.4.2/ComponentOrder"]);
    }

    #[test]
    fn y_prime_is_the_first_component() {
        let cdci = descriptor("CDCIDescriptor", &[("HorizontalSubsampling", "2")]);
        // The IMF profiles want the first component at full resolution too.
        let profile = ["CodestreamProfileConstraints"];
        for (ed, code) in [
            (App2EEdition::V2020, "ST2067-21:2020:5.5.3/ComponentOrder"),
            (App2EEdition::V2023, "ST2067-21:2023:5.5.3/ComponentOrder"),
            (App2EEdition::V2026, "ST2067-21:2026:6.5.3/ComponentOrder"),
        ] {
            assert_eq!(
                found(
                    ed,
                    cdci.clone(),
                    None,
                    &sampled([(2, 1), (1, 1), (2, 1)], 0),
                    &profile
                ),
                [code]
            );
            assert!(found(ed, cdci.clone(), None, &sampled(Y422, 0), &profile).is_empty());
        }
        // Components sampled alike say nothing of their order.
        assert!(found(
            App2EEdition::V2020,
            descriptor("RGBADescriptor", &[]),
            None,
            &sampled(ALL_FULL, 0),
            &[]
        )
        .is_empty());
    }

    /// An Image Track File of the picture elements `elements` (in file
    /// order, each a codestream and the size it counts as) at the frame
    /// rate `rate`, described by `d`; equal codestreams form one group.
    fn sized(d: Option<Node>, elements: &[(&[u8], u32)], rate: (u64, u64)) -> ImageEssence {
        let mut e = ImageEssence::single("picture.mxf".into(), d, None, None, Frame::Encrypted);
        e.frames.clear();
        e.elements = 0;
        let mut seen: Vec<&[u8]> = Vec::new();
        for &(c, bytes) in elements {
            let g = match seen.iter().position(|s| *s == c) {
                Some(g) => {
                    e.frames[g].count += 1;
                    g
                }
                None => {
                    seen.push(c);
                    e.frames.push(Frames {
                        first: e.elements,
                        at: Some(e.elements),
                        key: None,
                        count: 1,
                        codestream: Frame::parse(c),
                    });
                    seen.len() - 1
                }
            };
            e.sizes.push((g as u32, bytes, e.elements));
            e.elements += 1;
        }
        e.edit_rate = Some(rate);
        e
    }

    /// The codes of `rule` that `edition` reports for `e`.
    fn codes_of(edition: App2EEdition, e: &ImageEssence, rule: &str) -> Vec<String> {
        App2E::new(edition)
            .check_codestream(e)
            .into_iter()
            .map(|i| i.code)
            .filter(|c| c.ends_with(&format!("/{rule}")))
            .collect()
    }

    /// `c` with the Rsiz `rsiz`.
    fn with_rsiz(mut c: Vec<u8>, rsiz: u16) -> Vec<u8> {
        c[6..8].copy_from_slice(&rsiz.to_be_bytes());
        c
    }

    const SAMPLING_RATE: [(App2EEdition, &str); 3] = [
        (
            App2EEdition::V2020,
            "ST2067-21:2020:5.5.2/OperatingLevelSamplingRate",
        ),
        (
            App2EEdition::V2023,
            "ST2067-21:2023:5.5.2/OperatingLevelSamplingRate",
        ),
        (
            App2EEdition::V2026,
            "ST2067-21:2026:6.5.2/OperatingLevelSamplingRate",
        ),
    ];
    const BIT_RATE: [(App2EEdition, &str); 3] = [
        (
            App2EEdition::V2020,
            "ST2067-21:2020:5.5.2/OperatingLevelBitRate",
        ),
        (
            App2EEdition::V2023,
            "ST2067-21:2023:5.5.2/OperatingLevelBitRate",
        ),
        (
            App2EEdition::V2026,
            "ST2067-21:2026:6.5.2/OperatingLevelBitRate",
        ),
    ];

    #[test]
    fn the_sampling_rate_is_held_to_the_level() {
        let rule = "OperatingLevelSamplingRate";
        let progressive = descriptor("CDCIDescriptor", &[("FrameLayout", "FullFrame")]);
        let interlaced = descriptor("CDCIDescriptor", &[("FrameLayout", "SeparateFields")]);
        // 2k IMF Mainlevel 1 (65 MSamples/s), 2 (130), 3 (195), all
        // Sublevel 1.
        let ycc = |rsiz| part1(rsiz, 1920, 1080, &[]);
        let rgb = |rsiz| with_rsiz(sampled(ALL_FULL, 0), rsiz);
        for (ed, code) in SAMPLING_RATE {
            // 4:2:2 1920x1080 at 24: 99.5 MSamples/s.
            let c = ycc(0x0411);
            let e = sized(Some(progressive.clone()), &[(&c, 100)], (24, 1));
            assert_eq!(codes_of(ed, &e, rule), [code], "{ed:?}");
            let c = ycc(0x0412);
            let e = sized(Some(progressive.clone()), &[(&c, 100)], (24, 1));
            assert!(codes_of(ed, &e, rule).is_empty());
            // 4:4:4: 149.3 MSamples/s.
            let c = rgb(0x0412);
            let e = sized(Some(progressive.clone()), &[(&c, 100)], (24, 1));
            assert_eq!(codes_of(ed, &e, rule), [code]);
            let c = rgb(0x0413);
            let e = sized(Some(progressive.clone()), &[(&c, 100)], (24, 1));
            assert!(codes_of(ed, &e, rule).is_empty());
            // Interlaced: two 1920x540 4:2:2 fields a frame, each a
            // codestream: at 31 frames a second 128.6 MSamples/s, at 32
            // 132.7; Mainlevel 2 allows 130.
            let c = {
                let mut c = ycc(0x0412);
                c[12..16].copy_from_slice(&540u32.to_be_bytes());
                c[28..32].copy_from_slice(&540u32.to_be_bytes());
                c
            };
            let e = sized(Some(interlaced.clone()), &[(&c, 100), (&c, 100)], (31, 1));
            assert!(codes_of(ed, &e, rule).is_empty());
            let e = sized(Some(interlaced.clone()), &[(&c, 100), (&c, 100)], (32, 1));
            assert_eq!(codes_of(ed, &e, rule), [code]);
        }
        // Unspecified: Mainlevel 0. Not checked without a frame rate. 2016
        // reads the levels of ISO/IEC 15444-1:2004/Amd 7 (ITU-T T.800
        // Amendment 7), the same as the 2015 text's.
        let e = sized(None, &[(&ycc(0x0400), 100)], (120, 1));
        assert!(codes_of(App2EEdition::V2026, &e, rule).is_empty());
        let mut e = sized(Some(progressive.clone()), &[(&ycc(0x0411), 100)], (24, 1));
        e.edit_rate = None;
        assert!(codes_of(App2EEdition::V2020, &e, rule).is_empty());
        e.edit_rate = Some((24, 1));
        assert_eq!(
            codes_of(App2EEdition::V2016, &e, rule),
            ["ST2067-21:2016:5.3/OperatingLevelSamplingRate"]
        );
        // Without a FrameLayout it is not known whether a frame is one
        // codestream or two, so the rate is not checked (the descriptor
        // rules report the missing FrameLayout): 99.5 MSamples/s over
        // Mainlevel 1 if progressive, yet no finding.
        let no_layout = descriptor("CDCIDescriptor", &[]);
        for (ed, _) in SAMPLING_RATE {
            let e = sized(Some(no_layout.clone()), &[(&ycc(0x0411), 100)], (24, 1));
            assert!(codes_of(ed, &e, rule).is_empty(), "{ed:?}");
            let e = sized(None, &[(&ycc(0x0411), 100)], (24, 1));
            assert!(codes_of(ed, &e, rule).is_empty(), "{ed:?}");
        }
    }

    #[test]
    fn each_frame_is_held_to_the_bit_rate_of_the_level() {
        let rule = "OperatingLevelBitRate";
        // 2k IMF Mainlevel 3 Sublevel 1: 200 Mbit/s, at 24 frames a second
        // 1 041 666.7 bytes a frame.
        let c = part1(0x0413, 1920, 1080, &[]);
        let progressive = descriptor("CDCIDescriptor", &[("FrameLayout", "FullFrame")]);
        for (ed, code) in BIT_RATE {
            let e = sized(
                Some(progressive.clone()),
                &[(&c, 1_000_000), (&c, 1_041_667), (&c, 1_000_000)],
                (24, 1),
            );
            let found: Vec<_> = App2E::new(ed)
                .check_codestream(&e)
                .into_iter()
                .filter(|i| i.code == code)
                .collect();
            assert_eq!(found.len(), 1, "{ed:?}");
            let detail = found[0].detail.as_deref().unwrap_or_default();
            assert!(
                detail.ends_with("Found in 1 of the 3 frames read, first in frame 2."),
                "{detail}"
            );
            assert!(
                detail.contains("at most 1041666 bytes per frame"),
                "{detail}"
            );
            // Each frame, not their average.
            let e = sized(
                Some(progressive.clone()),
                &[(&c, 1_041_666), (&c, 1_041_666), (&c, 1)],
                (24, 1),
            );
            assert!(codes_of(ed, &e, rule).is_empty());
            // Interlaced: the two fields of a frame together.
            let interlaced = descriptor("CDCIDescriptor", &[("FrameLayout", "SeparateFields")]);
            let e = sized(
                Some(interlaced.clone()),
                &[(&c, 520_000), (&c, 520_000), (&c, 530_000), (&c, 520_000)],
                (24, 1),
            );
            assert_eq!(codes_of(ed, &e, rule), [code]);
            let e = sized(
                Some(interlaced),
                &[(&c, 520_000), (&c, 520_000), (&c, 520_000), (&c, 520_000)],
                (24, 1),
            );
            assert!(codes_of(ed, &e, rule).is_empty());
        }
        // Sublevel 0 is unspecified; 2016 reads the levels of Amd 7.
        let reversible = part1(0x0703, 1920, 1080, &[]);
        let e = sized(None, &[(&reversible, u32::MAX)], (24, 1));
        assert!(codes_of(App2EEdition::V2020, &e, rule).is_empty());
        let e = sized(None, &[(&c, u32::MAX)], (24, 1));
        assert_eq!(
            codes_of(App2EEdition::V2016, &e, rule),
            ["ST2067-21:2016:5.3/OperatingLevelBitRate"]
        );
    }

    #[test]
    fn an_interlaced_frame_has_an_even_number_of_lines() {
        let rule = "InterlacedLinesOdd";
        let field = |h: u32| {
            let mut c = part1(M6S3, 1920, h, &[]);
            c[28..32].copy_from_slice(&540u32.to_be_bytes());
            c
        };
        let (f540, f539) = (field(540), field(539));
        let interlaced = descriptor("CDCIDescriptor", &[("FrameLayout", "SeparateFields")]);
        for (ed, code) in [
            (
                App2EEdition::V2020,
                "ST2067-21:2020:5.2.2.4/InterlacedLinesOdd",
            ),
            (
                App2EEdition::V2023,
                "ST2067-21:2023:5.2.2.4/InterlacedLinesOdd",
            ),
            (
                App2EEdition::V2026,
                "ST2067-21:2026:6.2.3.4/InterlacedLinesOdd",
            ),
        ] {
            let e = sized(
                Some(interlaced.clone()),
                &[(&f540, 99), (&f540, 99), (&f540, 99), (&f539, 99)],
                (25, 1),
            );
            let found: Vec<_> = App2E::new(ed)
                .check_codestream(&e)
                .into_iter()
                .filter(|i| i.code == code)
                .collect();
            assert_eq!(found.len(), 1, "{ed:?}");
            let detail = found[0].detail.as_deref().unwrap_or_default();
            assert!(detail.contains("frame 2 are 540 and 539 lines"), "{detail}");
            assert!(detail.ends_with("Found in 1 of the 2 frames read, first in frame 2."));
            // Fields of 539 and 539: a frame of 1078 lines.
            let e = sized(
                Some(interlaced.clone()),
                &[(&f539, 99), (&f539, 99)],
                (25, 1),
            );
            assert!(codes_of(ed, &e, rule).is_empty());
        }
        // A progressive frame of 539 lines is not interlaced.
        let progressive = descriptor("CDCIDescriptor", &[("FrameLayout", "FullFrame")]);
        let e = sized(Some(progressive), &[(&f539, 99)], (25, 1));
        assert!(codes_of(App2EEdition::V2020, &e, rule).is_empty());
        let e = sized(Some(interlaced), &[(&f540, 99), (&f539, 99)], (25, 1));
        assert!(codes_of(App2EEdition::V2016, &e, rule).is_empty());
    }
}
