//! The outline of an MXF file: its partitions in file order (with their
//! header metadata, index table segments and essence), the header metadata
//! as a tree of sets, and the Random Index Pack. A map of the file, not its
//! bytes.
//!
//! When the validator reads a package by random access (a browser's files,
//! [`crate::storage::package_files`]), the outline is built from what the
//! checks already fetched: nothing more is read, and what the checks did not
//! fetch (the read caps, or no check needed it) is marked as not read, never
//! as absent. A file on disk is read as needed ([`outline_of_file`]).
//!
//! The outline is bounded: long runs of partitions, index table segments,
//! Random Index Pack entries and sets are cut to their first and last few,
//! with the count of the rest.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::metadata::MetadataPartition;
use super::partitions::{self as parts, Pack};

/// Whether a part of the file was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfPresence"))]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    /// Read, and there.
    Read,
    /// Read, and not there.
    Absent,
    /// Not read (by the read caps, or because no check needed it).
    NotRead,
    /// Read, and could not be parsed.
    Unreadable,
}

/// A SMPTE label, with its symbol in the SMPTE Labels register when the
/// register has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfLabel"))]
pub struct Label {
    /// `urn:smpte:ul:…`
    pub ul: String,
    /// The register symbol (`MXFGCP1FrameWrappedPictureElement`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Label {
    fn of(ul: &[u8; 16]) -> Self {
        Label {
            ul: super::format_ul(ul),
            name: super::labels::symbol(ul).map(str::to_string),
        }
    }
}

/// A run of entries left out of a list: `count` entries after the entry at
/// index `after`, covering `length` bytes from `offset` (0 when unknown).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfOmitted"))]
pub struct Omitted {
    pub after: usize,
    pub count: u64,
    pub offset: u64,
    pub length: u64,
}

/// A byte range of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfRange"))]
pub struct Range {
    pub offset: u64,
    pub length: u64,
}

/// The kind of a partition (ST 377-1 §6.2, ST 410 for Generic Stream).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfPartitionKind"))]
#[serde(rename_all = "snake_case")]
pub enum PartitionKind {
    Header,
    Body,
    Footer,
    GenericStream,
}

/// One index table segment (ST 377-1 §11.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfIndexSegment"))]
pub struct IndexSegment {
    pub offset: u64,
    pub length: u64,
    pub index_sid: u32,
    /// `num/den`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit_rate: Option<String>,
    /// IndexStartPosition; left out when beyond ±2^53 (not a plausible
    /// position).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<i64>,
    /// IndexDuration; left out when beyond ±2^53.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<i64>,
    /// Index Entries (none with a constant EditUnitByteCount).
    pub entries: u64,
    pub edit_unit_byte_count: u32,
}

/// The index table segments of a partition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfIndexTables"))]
pub struct IndexTables {
    pub offset: u64,
    pub length: u64,
    pub state: Presence,
    /// Why the segments could not be read, when `state` is `unreadable`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub segments: Vec<IndexSegment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted: Option<Omitted>,
}

/// Whether the essence items of a partition were counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfEssenceScan"))]
#[serde(rename_all = "snake_case")]
pub enum EssenceScan {
    /// Counted item by item.
    Counted,
    /// Not scanned: the file is read by random access and is over the size
    /// up to which its essence is scanned item by item (64 MiB).
    NotScanned,
    /// Not read.
    NotRead,
    /// Counting stopped: too many items, or an item that could not be read
    /// (the reason in `error`).
    Failed,
}

/// The essence of a partition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfEssence"))]
pub struct Essence {
    pub offset: u64,
    pub length: u64,
    pub scan: EssenceScan,
    /// Why the items could not be counted, when `scan` is `failed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// KLV items (fill items included), when counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<u64>,
    /// Of them, KLV Fill items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<u64>,
    /// Of them, encrypted triplets (ST 429-6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encrypted: Option<u64>,
}

/// One partition, from its partition pack (ST 377-1 §7.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfPartition"))]
pub struct Partition {
    pub kind: PartitionKind,
    /// Closed or open; left out for a Generic Stream partition, which has
    /// no such status (ST 410).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<bool>,
    /// Complete or incomplete; left out for a Generic Stream partition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complete: Option<bool>,
    pub offset: u64,
    /// Up to the next partition, the Random Index Pack or the end.
    pub length: u64,
    /// Bytes of the partition pack (key, length and value).
    pub pack_length: u64,
    pub kag: u32,
    pub body_sid: u32,
    pub index_sid: u32,
    pub essence_containers: Vec<Label>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_metadata: Option<Range>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<IndexTables>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub essence: Option<Essence>,
    /// Items of the partition pack that do not fit the partition
    /// (HeaderByteCount, IndexByteCount): the ranges shown are cut at the
    /// end of the partition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invalid: Vec<String>,
}

/// An item of a set: its register name and value (a label by its register
/// name, the UL in `label`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfField"))]
pub struct Field {
    pub name: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// A set of the header metadata, with a few of its items and the sets it
/// references strongly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfMetadataSet"))]
pub struct MetadataSet {
    /// The class, by its register symbol (`Preface`, `WAVEPCMDescriptor`).
    pub class: String,
    /// Where the set is (in the partition the header metadata was read
    /// from), when found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<u64>,
    pub fields: Vec<Field>,
    pub children: Vec<MetadataSet>,
    /// Sets left out (over the bounds of the outline).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted: Option<u64>,
}

/// One entry of the Random Index Pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfRipEntry"))]
pub struct RipEntry {
    pub body_sid: u32,
    /// Byte offset of the partition in the file: the offset the entry
    /// gives (from the header partition) plus the Run-In; left out when that
    /// is past the end of the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
}

/// The Random Index Pack (ST 377-1 §12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfRip"))]
pub struct Rip {
    pub offset: u64,
    pub length: u64,
    pub entries: Vec<RipEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted: Option<Omitted>,
}

/// What a Track File carries, for a label of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfEssenceKind"))]
#[serde(rename_all = "snake_case")]
pub enum EssenceKind {
    Picture,
    Sound,
    TimedText,
    Iab,
    Isxd,
    Sadm,
    Adm,
    Data,
}

/// The outline of one MXF file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
pub struct MxfOutline {
    pub file_size: u64,
    /// Bytes before the header partition (ST 377-1 §6.5 Run-In).
    pub run_in: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operational_pattern: Option<Label>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub essence_kind: Option<EssenceKind>,
    /// The essence is encrypted (ST 429-6).
    pub encrypted: bool,
    pub partitions: Vec<Partition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partitions_omitted: Option<Omitted>,
    /// Every partition was found; when not, the others were not read.
    pub partitions_complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_metadata: Option<MetadataSet>,
    pub header_metadata_state: Presence,
    /// Offset of the partition the header metadata was read from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_metadata_partition: Option<u64>,
    /// Why the header metadata could not be converted to RegXML, when it
    /// could not. The tree then has only its sets and their Strong
    /// References, without their items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_metadata_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rip: Option<Rip>,
    pub rip_state: Presence,
}

// ─── bounds ──────────────────────────────────────────────────────────────────

/// Partitions shown in full: past this, the first [`HEAD`] and the last
/// [`TAIL`].
const MAX_LISTED: usize = 12;
const HEAD: usize = 6;
const TAIL: usize = 4;
/// Most sets of the header metadata in the tree.
const MAX_SETS: usize = 400;
/// Most sets under one set.
const MAX_CHILDREN: usize = 48;
/// Most items shown of one set.
const MAX_FIELDS: usize = 16;
/// Longest value shown.
const MAX_VALUE: usize = 200;
/// Most KLV items counted in the essence of one file.
const MAX_ITEMS: u64 = 2_000_000;
/// Most sets of the header metadata located.
const MAX_LOCATED: usize = 100_000;

/// Which of `n` entries are listed: all, or the first and last few with the
/// run left out (`(after, count)`).
fn listed(n: usize) -> (Vec<usize>, Option<(usize, usize)>) {
    if n <= MAX_LISTED {
        return ((0..n).collect(), None);
    }
    let keep: Vec<usize> = (0..HEAD).chain(n - TAIL..n).collect();
    (keep, Some((HEAD - 1, n - HEAD - TAIL)))
}

// ─── reading ─────────────────────────────────────────────────────────────────

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

/// A key and length at `pos`: (key, value offset, value length).
fn klv_at<R: Read + Seek>(r: &mut R, pos: u64) -> io::Result<([u8; 16], u64, u64)> {
    r.seek(SeekFrom::Start(pos))?;
    let mut key = [0u8; 16];
    r.read_exact(&mut key)?;
    let (len, size) = parts::read_ber(r).ok_or_else(|| invalid("bad BER length"))?;
    let value_at = pos
        .checked_add(16 + size)
        .ok_or_else(|| invalid("offset overflow"))?;
    Ok((key, value_at, len))
}

fn presence_of(e: &io::Error) -> Presence {
    if crate::storage::package_files::is_not_fetched(e) {
        Presence::NotRead
    } else {
        Presence::Unreadable
    }
}

/// Largest integer a JavaScript number holds exactly (2^53 - 1): the
/// outline crosses the JS boundary as numbers.
const MAX_SAFE: u64 = (1 << 53) - 1;

/// `v` when a JavaScript number holds it exactly.
fn safe_i64(v: i64) -> Option<i64> {
    (v.unsigned_abs() <= MAX_SAFE).then_some(v)
}

/// The index table segments in `[start, end)`, at most
/// [`parts::MAX_INDEX_BYTES`] of them (as the partition checks read).
fn index_segments<R: Read + Seek>(
    r: &mut R,
    start: u64,
    end: u64,
) -> io::Result<Vec<IndexSegment>> {
    if end.saturating_sub(start) > parts::MAX_INDEX_BYTES {
        return Err(invalid("over 256 MiB of index table segments, not read"));
    }
    let mut out = Vec::new();
    let mut pos = start;
    while parts::klv_fits(pos, end) {
        let (key, value_at, len) = klv_at(r, pos)?;
        let next = value_at
            .checked_add(len)
            .filter(|n| *n <= end)
            .ok_or_else(|| invalid("index table segment past its partition"))?;
        if parts::is_index_key(&key) {
            let mut v = vec![0u8; len as usize];
            r.read_exact(&mut v)?;
            let s =
                parts::parse_segment(&v, 0).ok_or_else(|| invalid("bad index table segment"))?;
            out.push(IndexSegment {
                offset: pos,
                length: next - pos,
                index_sid: s.index_sid,
                edit_rate: s.rate.map(|(n, d)| format!("{n}/{d}")),
                start: safe_i64(s.start),
                duration: safe_i64(s.duration),
                entries: s.offsets.len() as u64,
                edit_unit_byte_count: s.edit_unit_byte_count,
            });
        }
        pos = next;
    }
    Ok(out)
}

/// KLV items in `[start, end)`: (items, fill, encrypted); stops at the
/// Random Index Pack.
fn count_items<R: Read + Seek>(
    r: &mut R,
    start: u64,
    end: u64,
    budget: &mut u64,
) -> io::Result<(u64, u64, u64)> {
    let (mut items, mut fill, mut encrypted) = (0, 0, 0);
    let mut pos = start;
    while parts::klv_fits(pos, end) {
        let (key, value_at, len) = klv_at(r, pos)?;
        if key[..4] == [0x06, 0x0e, 0x2b, 0x34]
            && key[8..14] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x11]
        {
            break;
        }
        if *budget == 0 {
            return Err(invalid(
                "over 2,000,000 KLV items in the file, not counted further",
            ));
        }
        *budget -= 1;
        items += 1;
        if parts::is_fill_key(&key) {
            fill += 1;
        } else if parts::is_encrypted_triplet_key(&key) {
            encrypted += 1;
        }
        pos = value_at
            .checked_add(len)
            .filter(|n| *n <= end)
            .ok_or_else(|| invalid("essence item past its partition"))?;
    }
    Ok((items, fill, encrypted))
}

/// The Random Index Pack at the end of the file, if any.
/// (offset, length, the entries listed as (BodySID, offset from the header
/// partition), the number of entries).
type RipRead = (u64, u64, Vec<(u32, u64)>, usize);

fn read_rip<R: Read + Seek>(r: &mut R, file_len: u64) -> io::Result<Option<RipRead>> {
    if file_len < 4 {
        return Ok(None);
    }
    r.seek(SeekFrom::Start(file_len - 4))?;
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    let rip_len = u64::from(u32::from_be_bytes(b));
    if !(21..=file_len).contains(&rip_len) {
        return Ok(None);
    }
    let at = file_len - rip_len;
    let (key, value_at, len) = klv_at(r, at)?;
    let rip_key = key[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && key[4..7] == [0x02, 0x05, 0x01]
        && key[8..15] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x11, 0x01];
    if !rip_key || value_at.checked_add(len) != Some(file_len) || len < 4 || (len - 4) % 12 != 0 {
        return Ok(None);
    }
    let count = usize::try_from((len - 4) / 12).map_err(|_| invalid("too many entries"))?;
    let (keep, _) = listed(count);
    let mut entries = Vec::with_capacity(keep.len());
    for i in keep {
        r.seek(SeekFrom::Start(value_at + 12 * i as u64))?;
        let mut e = [0u8; 12];
        r.read_exact(&mut e)?;
        entries.push((
            u32::from_be_bytes(e[..4].try_into().expect("4 bytes")),
            u64::from_be_bytes(e[4..].try_into().expect("8 bytes")),
        ));
    }
    Ok(Some((at, rip_len, entries, count)))
}

/// The InstanceUID (`urn:uuid:…`) of each local set in `[start, end)`, with
/// its offset and length.
pub(super) fn locate_sets<R: Read + Seek>(
    r: &mut R,
    start: u64,
    end: u64,
) -> HashMap<String, (u64, u64)> {
    let mut out = HashMap::new();
    let mut pos = start;
    while parts::klv_fits(pos, end) && out.len() < MAX_LOCATED {
        let Ok((key, value_at, len)) = klv_at(r, pos) else {
            break;
        };
        let Some(next) = value_at.checked_add(len).filter(|n| *n <= end) else {
            break;
        };
        // A local set with 2-byte tags and 2-byte lengths (ST 377-1 §9.2).
        if key[..4] == [0x06, 0x0e, 0x2b, 0x34]
            && key[4] == 0x02
            && key[5] == 0x53
            && len <= 1 << 20
        {
            let mut v = vec![0u8; len as usize];
            if r.read_exact(&mut v).is_err() {
                break;
            }
            let mut at = 0usize;
            while at + 4 <= v.len() {
                let tag = u16::from_be_bytes([v[at], v[at + 1]]);
                let n = usize::from(u16::from_be_bytes([v[at + 2], v[at + 3]]));
                if tag == 0x3c0a && n == 16 {
                    if let Some(id) = v.get(at + 4..at + 20) {
                        out.insert(uuid_urn(id), (pos, next - pos));
                    }
                    break;
                }
                at += 4 + n;
            }
        }
        pos = next;
    }
    out
}

pub(super) fn uuid_text(b: &[u8]) -> String {
    uuid_urn(b)
}

fn uuid_urn(b: &[u8]) -> String {
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

// ─── the header metadata tree ────────────────────────────────────────────────

/// Items shown of a set, by register symbol.
const FIELDS: &[&str] = &[
    "OperationalPattern",
    "ApplicationSupplierName",
    "ApplicationName",
    "ApplicationVersionString",
    "FileModificationDate",
    "PackageName",
    "PackageID",
    "TrackID",
    "TrackName",
    "EditRate",
    "Origin",
    "EssenceTrackNumber",
    "ComponentDataDefinition",
    "ComponentLength",
    "StartPosition",
    "SourcePackageID",
    "SourceTrackID",
    "LinkedTrackID",
    "SampleRate",
    "EssenceLength",
    "ContainerFormat",
    "PictureCompression",
    "ColorPrimaries",
    "TransferCharacteristic",
    "StoredWidth",
    "StoredHeight",
    "FrameLayout",
    "ComponentDepth",
    "AudioSampleRate",
    "ChannelCount",
    "QuantizationBits",
    "ChannelAssignment",
    "NamespaceURI",
    "UCSEncoding",
    "MIMEType",
    "MCATagSymbol",
    "MCATagName",
    "MCAChannelID",
    "RFC5646SpokenLanguage",
    "MCAAudioContentKind",
    "MCAAudioElementKind",
    "SourceEssenceContainer",
    "CipherAlgorithm",
    "MICAlgorithm",
    "CryptographicKeyID",
    "IndexStreamID",
    "EssenceStreamID",
];

struct Frame {
    name: String,
    /// A set (its InstanceID seen), or a property.
    set: Option<MetadataSet>,
    instance: Option<String>,
    text: String,
}

/// The header metadata tree from its RegXML (Preface root), the sets
/// located by InstanceID. `None` when the RegXML has no root set.
fn metadata_tree(regxml: &str, located: &HashMap<String, (u64, u64)>) -> Option<MetadataSet> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(regxml);
    // Even depths are sets (the root, and each value of a strong reference
    // property); odd depths are their properties.
    let mut stack: Vec<Frame> = Vec::new();
    let mut root: Option<MetadataSet> = None;
    let mut sets = 0usize;
    let new_set = |name: &str| MetadataSet {
        class: name.to_string(),
        offset: None,
        length: None,
        fields: Vec::new(),
        children: Vec::new(),
        omitted: None,
    };
    let open = |stack: &mut Vec<Frame>, name: String, sets: &mut usize| {
        let even = stack.len().is_multiple_of(2);
        let set = (even && *sets < MAX_SETS).then(|| {
            *sets += 1;
            new_set(&name)
        });
        stack.push(Frame {
            name,
            set,
            instance: None,
            text: String::new(),
        });
    };
    let close = |stack: &mut Vec<Frame>, root: &mut Option<MetadataSet>| {
        let Some(f) = stack.pop() else { return };
        let depth = stack.len();
        if depth.is_multiple_of(2) {
            // A set (depth 0) or a value of a property (a set when it has an
            // InstanceID; otherwise an item of an array, not shown).
            let Some(mut set) = f.set else {
                // A set over the bounds: counted on the set holding it.
                if depth >= 2 && f.instance.is_some() {
                    if let Some(owner) = stack.get_mut(depth - 2).and_then(|f| f.set.as_mut()) {
                        owner.omitted = Some(owner.omitted.unwrap_or(0) + 1);
                    }
                }
                return;
            };
            if depth > 0 && f.instance.is_none() {
                return;
            }
            if let Some((offset, length)) = f.instance.as_ref().and_then(|i| located.get(i)) {
                set.offset = Some(*offset);
                set.length = Some(*length);
            }
            if depth == 0 {
                *root = Some(set);
            } else if let Some(owner) = stack.get_mut(depth - 2).and_then(|f| f.set.as_mut()) {
                if owner.children.len() < MAX_CHILDREN {
                    owner.children.push(set);
                } else {
                    owner.omitted = Some(owner.omitted.unwrap_or(0) + 1);
                }
            }
        } else {
            // A property of the set below it.
            let text = f.text.trim();
            let Some(owner) = stack.last_mut() else {
                return;
            };
            if f.name == "InstanceID" {
                owner.instance = Some(text.to_ascii_lowercase());
            }
            let Some(set) = owner.set.as_mut() else {
                return;
            };
            if text.is_empty()
                || !FIELDS.contains(&f.name.as_str())
                || set.fields.len() >= MAX_FIELDS
            {
                return;
            }
            let named = text
                .starts_with("urn:smpte:ul:")
                .then(|| super::labels::symbol_of_urn(text))
                .flatten();
            set.fields.push(Field {
                name: f.name,
                value: named.map_or_else(|| text.chars().take(MAX_VALUE).collect(), str::to_string),
                label: named.map(|_| text.to_string()),
            });
        }
    };
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name().into_inner().to_string();
                open(&mut stack, name, &mut sets);
            }
            Ok(Event::Empty(e)) => {
                let name = e.local_name().into_inner().to_string();
                open(&mut stack, name, &mut sets);
                close(&mut stack, &mut root);
            }
            Ok(Event::Text(t)) => {
                let property = stack.len().is_multiple_of(2);
                if let Some(top) = stack.last_mut() {
                    if property && top.text.len() < 4 * MAX_VALUE {
                        let text: &str = &t;
                        top.text.push_str(text);
                    }
                }
            }
            // An entity or character reference (`&amp;`, `&#38;`) in a value.
            Ok(Event::GeneralRef(r)) => {
                let property = stack.len().is_multiple_of(2);
                if let Some(top) = stack.last_mut() {
                    if property && top.text.len() < 4 * MAX_VALUE {
                        let name: &str = &r;
                        if let Ok(c) = quick_xml::escape::unescape(&format!("&{name};")) {
                            top.text.push_str(&c);
                        }
                    }
                }
            }
            Ok(Event::End(_)) => close(&mut stack, &mut root),
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    root
}

/// The header metadata tree from its raw sets (Preface root), for header
/// metadata the RegXML conversion refuses: each set once, under the first
/// set that references it, without its items. `None` without a Preface.
fn raw_tree(
    nodes: &[super::essence_component::RawNode],
    located: &HashMap<String, (u64, u64)>,
) -> Option<MetadataSet> {
    let by_uid: HashMap<[u8; 16], usize> = nodes
        .iter()
        .enumerate()
        .rev()
        .map(|(i, n)| (n.instance, i))
        .collect();
    let root = nodes.iter().position(|n| n.class == "Preface")?;
    let mut seen = std::collections::HashSet::from([nodes[root].instance]);
    let mut sets = 1usize;
    fn build(
        i: usize,
        nodes: &[super::essence_component::RawNode],
        by_uid: &HashMap<[u8; 16], usize>,
        located: &HashMap<String, (u64, u64)>,
        seen: &mut std::collections::HashSet<[u8; 16]>,
        sets: &mut usize,
    ) -> MetadataSet {
        let n = &nodes[i];
        let place = located.get(&uuid_urn(&n.instance));
        let mut set = MetadataSet {
            class: n.class.clone(),
            offset: place.map(|p| p.0),
            length: place.map(|p| p.1),
            fields: Vec::new(),
            children: Vec::new(),
            omitted: None,
        };
        for t in &n.targets {
            let Some(&k) = by_uid.get(t) else { continue };
            if !seen.insert(*t) {
                continue;
            }
            if *sets >= MAX_SETS || set.children.len() >= MAX_CHILDREN {
                set.omitted = Some(set.omitted.unwrap_or(0) + 1);
                continue;
            }
            *sets += 1;
            let child = build(k, nodes, by_uid, located, seen, sets);
            set.children.push(child);
        }
        set
    }
    Some(build(root, nodes, &by_uid, located, &mut seen, &mut sets))
}

/// What the Track File carries, from its File Descriptor (or, without one,
/// its Essence Container labels).
fn essence_kind(tree: Option<&MetadataSet>, containers: &[[u8; 16]]) -> Option<EssenceKind> {
    fn descriptor(set: &MetadataSet) -> Option<&MetadataSet> {
        if set.class == "SourcePackage" {
            if let Some(d) = set
                .children
                .iter()
                .find(|c| c.class.ends_with("Descriptor"))
            {
                return Some(d);
            }
        }
        set.children.iter().find_map(descriptor)
    }
    fn of(d: &MetadataSet) -> Option<EssenceKind> {
        let c = d.class.as_str();
        let sub = |p: &str| d.children.iter().any(|s| s.class.starts_with(p));
        Some(match c {
            "IABEssenceDescriptor" => EssenceKind::Iab,
            "MGASoundEssenceDescriptor" => EssenceKind::Sadm,
            "DCTimedTextDescriptor" => EssenceKind::TimedText,
            _ if c.contains("ISXD") => EssenceKind::Isxd,
            _ if c == "WAVEPCMDescriptor"
                || c.ends_with("SoundDescriptor")
                || c == "AES3PCMDescriptor" =>
            {
                let adm = d.fields.iter().any(|f| {
                    f.name == "ChannelAssignment"
                        && crate::mxf::audio_mca::parse_ul_bytes(
                            f.label.as_deref().unwrap_or(&f.value),
                        )
                        .is_some_and(|b| b[8..13] == [0x04, 0x02, 0x02, 0x10, 0x05])
                });
                if adm || sub("ADM") {
                    EssenceKind::Adm
                } else {
                    EssenceKind::Sound
                }
            }
            "CDCIDescriptor" | "RGBADescriptor" | "MPEGVideoDescriptor" => EssenceKind::Picture,
            _ if c.ends_with("PictureDescriptor") => EssenceKind::Picture,
            _ if c.contains("Data") => EssenceKind::Data,
            "MultipleDescriptor" => return d.children.iter().find_map(of),
            _ => return None,
        })
    }
    if let Some(k) = tree.and_then(descriptor).and_then(of) {
        return Some(k);
    }
    containers.iter().find_map(|u| {
        if u[8..12] == [0x0e, 0x09, 0x06, 0x07] {
            return Some(EssenceKind::Isxd);
        }
        if u[8..12] != [0x0d, 0x01, 0x03, 0x01] || u[12] != 0x02 {
            return None;
        }
        Some(match u[13] {
            0x0c | 0x19 | 0x11 | 0x1c => EssenceKind::Picture,
            0x06 => EssenceKind::Sound,
            0x13 => EssenceKind::TimedText,
            0x1d => EssenceKind::Iab,
            0x25 => EssenceKind::Sadm,
            0x0e => EssenceKind::Data,
            _ => return None,
        })
    })
}

// ─── the outline ─────────────────────────────────────────────────────────────

/// The header metadata the validator converted, or why it could not.
pub(crate) type RegXml<'a> = Result<&'a str, String>;

/// The kind of a partition, and whether it is closed and complete (none
/// for a Generic Stream partition, which has no such status).
fn partition_of(p: &Pack) -> (PartitionKind, Option<bool>, Option<bool>) {
    let kind = match (p.kind, p.status) {
        (_, 0x11) => PartitionKind::GenericStream,
        (0x02, _) => PartitionKind::Header,
        (0x04, _) => PartitionKind::Footer,
        _ => PartitionKind::Body,
    };
    if kind == PartitionKind::GenericStream {
        return (kind, None, None);
    }
    // Status byte: 01h open incomplete, 02h closed incomplete, 03h open
    // complete, 04h closed complete (ST 377-1 Table 4).
    (
        kind,
        Some(matches!(p.status, 0x02 | 0x04)),
        Some(matches!(p.status, 0x03 | 0x04)),
    )
}

/// The outline of the MXF file `r` reads. `regxml` is its header metadata
/// as the validator converted it; `count_essence` whether the essence of
/// each listed partition is counted item by item.
///
/// Every number of the outline is a byte of the file, a count bounded by
/// the file, or a value checked against 2^53: none comes straight from the
/// file unchecked, so the outline crosses the JS boundary as numbers.
pub(crate) fn build<R: Read + Seek>(
    r: &mut R,
    regxml: Option<RegXml<'_>>,
    used: Option<MetadataPartition>,
    count_essence: bool,
) -> MxfOutline {
    let file_size = r.seek(SeekFrom::End(0)).unwrap_or(0).min(MAX_SAFE);
    let mut out = MxfOutline {
        file_size,
        run_in: 0,
        operational_pattern: None,
        essence_kind: None,
        encrypted: false,
        partitions: Vec::new(),
        partitions_omitted: None,
        partitions_complete: false,
        header_metadata: None,
        header_metadata_state: Presence::NotRead,
        header_metadata_partition: None,
        header_metadata_error: None,
        rip: None,
        rip_state: Presence::NotRead,
    };

    let header_at = r
        .rewind()
        .ok()
        .and_then(|_| smpte_mxf::seek_header_partition(r).ok())
        .filter(|at| *at < file_size);

    let rip = read_rip(r, file_size);
    match &rip {
        Ok(Some((at, length, entries, total))) => {
            let (_, omitted) = listed(*total);
            // The entries give offsets from the header partition: the
            // Run-In is added (ST 377-1 §12.2).
            let run_in = header_at.unwrap_or(0);
            out.rip = Some(Rip {
                offset: *at,
                length: *length,
                entries: entries
                    .iter()
                    .map(|(body_sid, offset)| RipEntry {
                        body_sid: *body_sid,
                        offset: run_in.checked_add(*offset).filter(|o| *o < file_size),
                    })
                    .collect(),
                omitted: omitted.map(|(after, count)| Omitted {
                    after,
                    count: count as u64,
                    offset: 0,
                    length: 0,
                }),
            });
            out.rip_state = Presence::Read;
        }
        Ok(None) => out.rip_state = Presence::Absent,
        Err(e) => out.rip_state = presence_of(e),
    }
    let end_of_partitions = match &rip {
        Ok(Some((at, ..))) => *at,
        _ => file_size,
    };

    let Some(header_at) = header_at else {
        return out;
    };
    out.run_in = header_at;
    let packs = match parts::partitions(r, header_at, file_size) {
        Some(p) => {
            out.partitions_complete = true;
            p
        }
        None => parts::read_pack(r, header_at, file_size)
            .into_iter()
            .collect(),
    };
    let Some(header) = packs.first() else {
        return out;
    };
    out.operational_pattern = Some(Label::of(&header.op));
    let containers: Vec<[u8; 16]> = header.essence_containers.clone();

    let (keep, omitted) = listed(packs.len());
    if let Some((after, count)) = omitted {
        let from = packs[after + 1].at;
        let to = packs[after + 1 + count].at;
        out.partitions_omitted = Some(Omitted {
            after,
            count: count as u64,
            offset: from,
            length: to - from,
        });
    }
    let mut budget = MAX_ITEMS;
    for i in keep {
        let p = &packs[i];
        let next = packs
            .get(i + 1)
            .map_or(end_of_partitions, |n| n.at)
            .max(p.end)
            .min(file_size);
        let (kind, closed, complete) = partition_of(p);
        let mut invalid = Vec::new();
        // The header metadata and the index tables, cut at the end of the
        // partition when the pack says they run past it.
        let index_at = match p.end.checked_add(p.header_byte_count) {
            Some(e) if e <= next => e,
            _ => {
                invalid.push(format!(
                    "HeaderByteCount {} runs past the end of the partition",
                    p.header_byte_count
                ));
                next
            }
        };
        let header_metadata = (p.header_byte_count > 0).then_some(Range {
            offset: p.end,
            length: index_at - p.end,
        });
        let essence_at = match index_at.checked_add(p.index_byte_count) {
            Some(e) if e <= next => e,
            _ => {
                invalid.push(format!(
                    "IndexByteCount {} runs past the end of the partition",
                    p.index_byte_count
                ));
                next
            }
        };
        let index = (p.index_byte_count > 0).then(|| {
            let (state, error, segments) = match index_segments(r, index_at, essence_at) {
                Ok(s) => (Presence::Read, None, s),
                Err(e) => {
                    let state = presence_of(&e);
                    let error = (state == Presence::Unreadable).then(|| e.to_string());
                    (state, error, Vec::new())
                }
            };
            let (keep, omitted) = listed(segments.len());
            let omitted = omitted.map(|(after, count)| Omitted {
                after,
                count: count as u64,
                offset: segments[after + 1].offset,
                length: segments[after + count].offset + segments[after + count].length
                    - segments[after + 1].offset,
            });
            let segments = keep.into_iter().map(|k| segments[k].clone()).collect();
            IndexTables {
                offset: index_at,
                length: essence_at - index_at,
                state,
                error,
                segments,
                omitted,
            }
        });
        let essence = p.has_essence().then(|| {
            let mut e = Essence {
                offset: essence_at,
                length: next - essence_at,
                scan: EssenceScan::NotScanned,
                error: None,
                items: None,
                fill: None,
                encrypted: None,
            };
            if count_essence {
                match count_items(r, essence_at, next, &mut budget) {
                    Ok((items, fill, encrypted)) => {
                        e.scan = EssenceScan::Counted;
                        e.items = Some(items);
                        e.fill = Some(fill);
                        e.encrypted = Some(encrypted);
                    }
                    Err(err) if crate::storage::package_files::is_not_fetched(&err) => {
                        e.scan = EssenceScan::NotRead;
                    }
                    Err(err) => {
                        e.scan = EssenceScan::Failed;
                        e.error = Some(err.to_string());
                    }
                }
            }
            e
        });
        out.partitions.push(Partition {
            kind,
            closed,
            complete,
            offset: p.at,
            length: next - p.at,
            pack_length: p.end - p.at,
            kag: p.kag,
            body_sid: p.body_sid,
            index_sid: p.index_sid,
            essence_containers: p.essence_containers.iter().map(Label::of).collect(),
            header_metadata,
            index,
            essence,
            invalid,
        });
    }

    // The header metadata: from the partition the conversion read (`used`),
    // else as it would read it. The footer partition pack is read even
    // when it is not listed (not every partition was found), so the tree
    // is credited to the partition it was read from.
    let footer = match used {
        Some(used) => used_footer(r, header, used, &packs, file_size),
        None => metadata_source(r, header_at, header, &packs, file_size),
    };
    let source = footer.as_ref().unwrap_or(header);
    match &regxml {
        Some(Ok(xml)) => {
            let located = locate_sets(
                r,
                source.end,
                source
                    .end
                    .saturating_add(source.header_byte_count)
                    .min(file_size),
            );
            out.header_metadata = metadata_tree(xml, &located);
            out.header_metadata_state = if out.header_metadata.is_some() {
                Presence::Read
            } else {
                Presence::Absent
            };
            out.header_metadata_partition = Some(source.at);
        }
        Some(Err(e)) => {
            // The sets and their Strong References, without their items.
            let located = locate_sets(
                r,
                source.end,
                source
                    .end
                    .saturating_add(source.header_byte_count)
                    .min(file_size),
            );
            out.header_metadata = super::essence_component::raw_nodes(r, source.at)
                .and_then(|nodes| raw_tree(&nodes, &located));
            out.header_metadata_state = if out.header_metadata.is_some() {
                out.header_metadata_partition = Some(source.at);
                Presence::Read
            } else {
                Presence::Absent
            };
            out.header_metadata_error = Some(e.clone());
        }
        None => {}
    }
    out.essence_kind = essence_kind(out.header_metadata.as_ref(), &containers);
    out.encrypted = containers
        .iter()
        .any(|u| u[8..14] == [0x0d, 0x01, 0x03, 0x01, 0x02, 0x0b])
        || regxml.is_some_and(|x| x.is_ok_and(|x| x.contains("CryptographicContext")));
    out
}

/// The footer partition when the header metadata is read from it (a copy
/// in the footer partition, read as the RegXML conversion reads it: by the
/// FooterPartition item, from the start of the file, so only without a
/// Run-In); `None` when it is read from the header partition. `packs` are
/// the partition packs already read, if any.
fn metadata_source<R: Read + Seek>(
    r: &mut R,
    header_at: u64,
    header: &Pack,
    packs: &[Pack],
    file_size: u64,
) -> Option<Pack> {
    (header_at == 0 && header.footer != 0)
        .then(|| {
            packs
                .iter()
                .find(|p| p.at == header.footer)
                .cloned()
                .or_else(|| parts::read_pack(r, header.footer, file_size))
        })
        .flatten()
        .filter(|p| p.kind == 0x04 && p.header_byte_count > 0)
}

/// The footer partition pack when the conversion read (or failed on) the
/// footer partition (`used`), found by the FooterPartition item of the
/// header partition pack as the conversion finds it; `None` for the
/// header partition. `packs` are the partition packs already read, if any.
pub(super) fn used_footer<R: Read + Seek>(
    r: &mut R,
    header: &Pack,
    used: MetadataPartition,
    packs: &[Pack],
    file_size: u64,
) -> Option<Pack> {
    (used == MetadataPartition::Footer && header.footer != 0)
        .then(|| {
            packs
                .iter()
                .find(|p| p.at == header.footer)
                .cloned()
                .or_else(|| parts::read_pack(r, header.footer, file_size))
        })
        .flatten()
        .filter(|p| p.kind == 0x04)
}

/// The outline of the MXF file at `path` on disk, its header metadata
/// converted as the validator converts it.
pub fn outline_of_file(path: &Path) -> io::Result<MxfOutline> {
    let file = crate::storage::fs::open_regular_file(path)?;
    let mut r = io::BufReader::new(file);
    let (regxml, used) =
        crate::mxf::metadata::regxml_with_partition_fallback(&mut r, regxml::RootMode::Preface);
    let regxml = regxml.map_err(|e| e.to_string());
    Ok(build(
        &mut r,
        Some(regxml.as_deref().map_err(Clone::clone)),
        Some(used),
        true,
    ))
}

// ─── collecting the outlines of a validation ─────────────────────────────────

thread_local! {
    static COLLECTED: RefCell<Option<BTreeMap<PathBuf, MxfOutline>>> = const { RefCell::new(None) };
}

/// Run `f` (a validation), and give the outline of every MXF Track File it
/// read, by path.
pub fn collect<T>(f: impl FnOnce() -> T) -> (T, BTreeMap<PathBuf, MxfOutline>) {
    struct Restore(Option<BTreeMap<PathBuf, MxfOutline>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            COLLECTED.with(|c| *c.borrow_mut() = self.0.take());
        }
    }
    let previous = COLLECTED.with(|c| c.borrow_mut().replace(BTreeMap::new()));
    let restore = Restore(previous);
    let out = f();
    let collected = COLLECTED
        .with(|c| c.borrow_mut().take())
        .unwrap_or_default();
    drop(restore);
    (out, collected)
}

/// Whether outlines are being collected.
pub(crate) fn collecting() -> bool {
    COLLECTED.with(|c| c.borrow().is_some())
}

/// Record the outline of the file at `path`.
pub(crate) fn record(path: &Path, outline: MxfOutline) {
    COLLECTED.with(|c| {
        if let Some(map) = c.borrow_mut().as_mut() {
            map.insert(path.to_path_buf(), outline);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const EC: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x0d, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x0c, 0x06,
        0x00,
    ];

    /// A closed, complete partition pack: `kind` 02h header, 03h body, 04h
    /// footer.
    fn pack(kind: u8, this: u64, previous: u64, footer: u64, body_sid: u32) -> Vec<u8> {
        pack_with(kind, 0x04, [this, previous, footer, 0, 0], body_sid)
    }

    /// A partition pack: `status` the key's byte 15, `items` ThisPartition,
    /// PreviousPartition, FooterPartition, HeaderByteCount and
    /// IndexByteCount.
    fn pack_with(kind: u8, status: u8, items: [u64; 5], body_sid: u32) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend(1u16.to_be_bytes());
        v.extend(3u16.to_be_bytes());
        v.extend(1u32.to_be_bytes());
        for x in items {
            v.extend(x.to_be_bytes());
        }
        v.extend(1u32.to_be_bytes());
        v.extend(0u64.to_be_bytes());
        v.extend(body_sid.to_be_bytes());
        v.extend([
            0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x01,
            0x09, 0x00,
        ]);
        v.extend(1u32.to_be_bytes());
        v.extend(16u32.to_be_bytes());
        v.extend(EC);
        let mut out = vec![
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, kind,
            status, 0x00,
        ];
        out.push(v.len() as u8);
        out.extend(v);
        out
    }

    /// An MXF file of a header partition, `bodies` body partitions of one
    /// picture element each, a footer partition and a Random Index Pack.
    /// A Random Index Pack of `entries` (BodySID, offset), with a 4-byte BER
    /// length.
    fn rip(entries: &[(u32, u64)]) -> Vec<u8> {
        let value_len = entries.len() * 12 + 4;
        let total = 16 + 5 + value_len;
        let mut f = vec![
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x11,
            0x01, 0x00, 0x84,
        ];
        f.extend((value_len as u32).to_be_bytes());
        for (sid, at) in entries {
            f.extend(sid.to_be_bytes());
            f.extend(at.to_be_bytes());
        }
        f.extend((total as u32).to_be_bytes());
        f
    }

    /// An index table segment with `items` (tag, value).
    fn index_segment(items: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let mut v = Vec::new();
        for (tag, value) in items {
            v.extend(tag.to_be_bytes());
            v.extend((value.len() as u16).to_be_bytes());
            v.extend(value);
        }
        let mut f = vec![
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x53, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x10,
            0x01, 0x00, 0x82,
        ];
        f.extend((v.len() as u16).to_be_bytes());
        f.extend(v);
        f
    }

    /// Every number of `v` is one a JavaScript number holds exactly.
    fn js_safe(v: &serde_json::Value) -> bool {
        match v {
            serde_json::Value::Number(n) => n
                .as_u64()
                .map(|x| x <= MAX_SAFE)
                .or_else(|| n.as_i64().map(|x| x.unsigned_abs() <= MAX_SAFE))
                .unwrap_or(true),
            serde_json::Value::Array(a) => a.iter().all(js_safe),
            serde_json::Value::Object(o) => o.values().all(js_safe),
            _ => true,
        }
    }

    fn many_partitions(bodies: usize) -> Vec<u8> {
        let pack_len = pack(2, 0, 0, 0, 0).len() as u64;
        let mut element = vec![
            0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x15, 0x01,
            0x08, 0x01,
        ];
        element.push(4);
        element.extend([0u8; 4]);
        let body_len = pack_len + element.len() as u64;
        let footer_at = pack_len + bodies as u64 * body_len;
        let mut f = pack(2, 0, 0, footer_at, 0);
        let mut offsets = vec![(0u32, 0u64)];
        let mut prev = 0;
        for _ in 0..bodies {
            let at = f.len() as u64;
            f.extend(pack(3, at, prev, footer_at, 1));
            f.extend(&element);
            offsets.push((1, at));
            prev = at;
        }
        assert_eq!(f.len() as u64, footer_at);
        f.extend(pack(4, footer_at, prev, footer_at, 0));
        offsets.push((0, footer_at));
        f.extend(rip(&offsets));
        f
    }

    #[test]
    fn a_long_run_of_partitions_is_cut() {
        let bytes = many_partitions(3000);
        let o = build(&mut io::Cursor::new(&bytes), None, None, true);
        assert!(o.partitions_complete);
        assert_eq!(o.partitions.len(), HEAD + TAIL);
        assert_eq!(o.partitions[0].kind, PartitionKind::Header);
        assert_eq!(o.partitions[HEAD + TAIL - 1].kind, PartitionKind::Footer);
        let gap = o.partitions_omitted.as_ref().unwrap();
        assert_eq!(gap.after, HEAD - 1);
        assert_eq!(gap.count, 3002 - (HEAD + TAIL) as u64);
        // The run covers the bytes between the partitions listed around it.
        let before = &o.partitions[HEAD - 1];
        assert_eq!(gap.offset, before.offset + before.length);
        assert_eq!(gap.offset + gap.length, o.partitions[HEAD].offset);
        for p in &o.partitions[1..HEAD + TAIL - 1] {
            assert_eq!(p.kind, PartitionKind::Body);
            assert_eq!(p.body_sid, 1);
            let e = p.essence.as_ref().unwrap();
            assert_eq!((e.scan, e.items), (EssenceScan::Counted, Some(1)));
        }
        assert_eq!(
            o.partitions[0].essence_containers[0].name.as_deref(),
            Some("MXFGCP1FrameWrappedPictureElement")
        );
        let rip = o.rip.as_ref().unwrap();
        assert_eq!(rip.entries.len(), HEAD + TAIL);
        assert_eq!(
            rip.omitted.as_ref().unwrap().count,
            3002 - (HEAD + TAIL) as u64
        );
        assert_eq!(
            rip.entries.last().unwrap().offset,
            Some(o.partitions.last().unwrap().offset)
        );
        // No header metadata given: not read, not absent.
        assert_eq!(o.header_metadata_state, Presence::NotRead);
        assert_eq!(o.essence_kind, Some(EssenceKind::Picture));
    }

    #[test]
    fn a_short_file_is_listed_in_full() {
        let bytes = many_partitions(3);
        let o = build(&mut io::Cursor::new(&bytes), None, None, false);
        assert_eq!(o.partitions.len(), 5);
        assert!(o.partitions_omitted.is_none());
        // Not counted when not asked.
        let e = o.partitions[1].essence.as_ref().unwrap();
        assert_eq!((e.scan, e.items), (EssenceScan::NotScanned, None));
    }

    #[test]
    fn not_mxf() {
        let o = build(&mut io::Cursor::new(vec![0u8; 100]), None, None, true);
        assert!(o.partitions.is_empty());
        assert!(!o.partitions_complete);
        assert_eq!(o.rip_state, Presence::Absent);
    }

    #[test]
    fn the_tree_keeps_its_bounds() {
        let mut xml = String::from(
            "<r0:Preface xmlns:r0=\"a\" xmlns:r1=\"b\"><r1:InstanceID>urn:uuid:00000000-0000-0000-0000-000000000000</r1:InstanceID><r1:IdentificationList>",
        );
        for i in 0..(MAX_CHILDREN + 5) {
            xml.push_str(&format!(
                "<r0:Identification><r1:InstanceID>urn:uuid:00000000-0000-0000-0000-{i:012}</r1:InstanceID><r1:ApplicationName>app {i}</r1:ApplicationName></r0:Identification>"
            ));
        }
        xml.push_str("</r1:IdentificationList></r0:Preface>");
        let t = metadata_tree(&xml, &HashMap::new()).unwrap();
        assert_eq!(t.class, "Preface");
        assert_eq!(t.children.len(), MAX_CHILDREN);
        assert_eq!(t.omitted, Some(5));
        assert_eq!(t.children[0].fields[0].value, "app 0");
    }

    /// Numbers of a malformed file (byte counts and Random Index Pack
    /// offsets near 2^64) are kept within the file: the outline crosses the
    /// JS boundary as numbers.
    #[test]
    fn implausible_numbers_stay_within_the_file() {
        let mut f = pack_with(2, 0x04, [0, 0, 0, u64::MAX - 10, u64::MAX], 1);
        f.extend([0u8; 64]);
        f.extend(rip(&[(0, 0), (1, u64::MAX), (1, 1 << 60)]));
        let o = build(&mut io::Cursor::new(&f), None, None, true);
        let p = &o.partitions[0];
        assert_eq!(p.invalid.len(), 2, "{:?}", p.invalid);
        assert!(p.invalid[0].starts_with("HeaderByteCount 18446744073709551605"));
        let hm = p.header_metadata.unwrap();
        assert_eq!(hm.offset + hm.length, p.offset + p.length);
        assert_eq!(p.index.as_ref().unwrap().length, 0);
        let offsets: Vec<_> = o
            .rip
            .as_ref()
            .unwrap()
            .entries
            .iter()
            .map(|e| e.offset)
            .collect();
        assert_eq!(offsets, [Some(0), None, None]);
        assert!(js_safe(&serde_json::to_value(&o).unwrap()));
    }

    #[test]
    fn an_index_position_beyond_2_53_is_left_out() {
        let seg = index_segment(&[
            (0x3f0c, i64::MAX.to_be_bytes().to_vec()),
            (0x3f0d, 25i64.to_be_bytes().to_vec()),
            (0x3f06, 1u32.to_be_bytes().to_vec()),
        ]);
        let mut f = pack_with(2, 0x04, [0, 0, 0, 0, seg.len() as u64], 0);
        f.extend(seg);
        let o = build(&mut io::Cursor::new(&f), None, None, true);
        let ix = o.partitions[0].index.as_ref().unwrap();
        assert_eq!(ix.state, Presence::Read);
        assert_eq!(
            (ix.segments[0].start, ix.segments[0].duration),
            (None, Some(25))
        );
        assert!(js_safe(&serde_json::to_value(&o).unwrap()));
    }

    /// An index table segment that does not parse is unreadable, not
    /// absent.
    #[test]
    fn an_index_table_that_does_not_parse_is_unreadable() {
        let mut seg = index_segment(&[(0x3f0c, 0i64.to_be_bytes().to_vec())]);
        // The item claims more bytes than the segment holds.
        let n = seg.len();
        seg[n - 9] = 0x40;
        let mut f = pack_with(2, 0x04, [0, 0, 0, 0, seg.len() as u64], 0);
        f.extend(seg);
        let o = build(&mut io::Cursor::new(&f), None, None, true);
        let ix = o.partitions[0].index.as_ref().unwrap();
        assert_eq!(ix.state, Presence::Unreadable);
        assert!(ix.segments.is_empty());
        assert_eq!(ix.error.as_deref(), Some("bad index table segment"));
    }

    #[test]
    fn index_tables_over_the_limit_are_not_read() {
        let mut c = io::Cursor::new(vec![0u8; 64]);
        let e = index_segments(&mut c, 0, parts::MAX_INDEX_BYTES + 1).unwrap_err();
        assert!(e.to_string().contains("256 MiB"));
    }

    /// Essence that cannot be counted says why, apart from essence not
    /// scanned for its size.
    #[test]
    fn essence_that_cannot_be_counted_says_why() {
        let mut f = pack_with(2, 0x04, [0, 0, 0, 0, 0], 1);
        // A KLV whose length runs past the end of the file.
        f.extend([
            0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x15, 0x01,
            0x08, 0x01, 0x83, 0xff, 0xff, 0xff,
        ]);
        let o = build(&mut io::Cursor::new(&f), None, None, true);
        let e = o.partitions[0].essence.as_ref().unwrap();
        assert_eq!(e.scan, EssenceScan::Failed);
        assert_eq!(e.error.as_deref(), Some("essence item past its partition"));
    }

    #[test]
    fn a_generic_stream_partition_has_no_status() {
        let f = pack_with(3, 0x11, [0, 0, 0, 0, 0], 2);
        let p = parts::read_pack(&mut io::Cursor::new(&f), 0, f.len() as u64).unwrap();
        assert_eq!(partition_of(&p), (PartitionKind::GenericStream, None, None));
        let f = pack_with(3, 0x01, [0, 0, 0, 0, 0], 2);
        let p = parts::read_pack(&mut io::Cursor::new(&f), 0, f.len() as u64).unwrap();
        assert_eq!(
            partition_of(&p),
            (PartitionKind::Body, Some(false), Some(false))
        );
    }

    /// The Random Index Pack gives offsets from the header partition: the
    /// outline adds the Run-In.
    #[test]
    fn random_index_pack_offsets_add_the_run_in() {
        let mut f = vec![0u8; 40];
        f.extend(many_partitions(2));
        let o = build(&mut io::Cursor::new(&f), None, None, true);
        assert_eq!(o.run_in, 40);
        assert!(o.partitions_complete);
        let rip: Vec<_> = o
            .rip
            .as_ref()
            .unwrap()
            .entries
            .iter()
            .map(|e| e.offset)
            .collect();
        let parts: Vec<_> = o.partitions.iter().map(|p| Some(p.offset)).collect();
        assert_eq!(rip, parts);
    }

    /// When not every partition is found, the header metadata read from the
    /// footer partition is credited to it, not to the header partition.
    #[test]
    fn header_metadata_is_credited_to_the_partition_it_was_read_from() {
        let header_len = pack(2, 0, 0, 0, 0).len() as u64;
        let footer_at = header_len + 32;
        let mut f = pack(2, 0, 0, footer_at, 0);
        f.extend([0u8; 32]);
        // PreviousPartition points at no partition: the partitions cannot
        // all be found.
        f.extend(pack_with(4, 0x04, [footer_at, 5, footer_at, 20, 0], 0));
        f.extend([0u8; 20]);
        let xml = "<r0:Preface xmlns:r0=\"a\" xmlns:r1=\"b\"><r1:InstanceID>urn:uuid:00000000-0000-0000-0000-000000000000</r1:InstanceID></r0:Preface>";
        let o = build(&mut io::Cursor::new(&f), Some(Ok(xml)), None, true);
        assert!(!o.partitions_complete);
        assert_eq!(o.partitions.len(), 1);
        assert_eq!(o.header_metadata_state, Presence::Read);
        assert_eq!(o.header_metadata_partition, Some(footer_at));
    }

    #[test]
    fn references_in_values_are_resolved() {
        let xml = "<r0:Preface xmlns:r0=\"a\" xmlns:r1=\"b\"><r1:InstanceID>urn:uuid:00000000-0000-0000-0000-000000000000</r1:InstanceID><r1:IdentificationList><r0:Identification><r1:InstanceID>urn:uuid:00000000-0000-0000-0000-000000000001</r1:InstanceID><r1:ApplicationName>A&amp;B &#60;1&gt;</r1:ApplicationName></r0:Identification></r1:IdentificationList></r0:Preface>";
        let t = metadata_tree(xml, &HashMap::new()).unwrap();
        assert_eq!(t.children[0].fields[0].value, "A&B <1>");
    }

    /// Labels in the header metadata are named by their register symbol.
    #[test]
    fn picture_labels_in_the_tree_are_named() {
        let xml = "<r0:Preface xmlns:r0=\"a\" xmlns:r1=\"b\"><r1:InstanceID>urn:uuid:00000000-0000-0000-0000-000000000000</r1:InstanceID><r1:IdentificationList><r0:Identification><r1:InstanceID>urn:uuid:00000000-0000-0000-0000-000000000001</r1:InstanceID><r1:PictureCompression>urn:smpte:ul:060e2b34.0401010d.04010202.03010111</r1:PictureCompression><r1:ColorPrimaries>urn:smpte:ul:060e2b34.04010106.04010101.03030000</r1:ColorPrimaries><r1:TransferCharacteristic>urn:smpte:ul:060e2b34.04010101.04010101.01020000</r1:TransferCharacteristic></r0:Identification></r1:IdentificationList></r0:Preface>";
        let t = metadata_tree(xml, &HashMap::new()).unwrap();
        let fields: Vec<_> = t.children[0]
            .fields
            .iter()
            .map(|f| (f.name.as_str(), f.value.as_str(), f.label.is_some()))
            .collect();
        assert_eq!(
            fields,
            [
                (
                    "PictureCompression",
                    "JPEG2000BroadcastContributionSingleTileProfileLevel1",
                    true
                ),
                ("ColorPrimaries", "ColorPrimaries_ITU709", true),
                (
                    "TransferCharacteristic",
                    "TransferCharacteristic_ITU709",
                    true
                ),
            ]
        );
    }
}
