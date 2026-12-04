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
}

/// A SMPTE label, with its name in the SMPTE Labels register when imferno
/// knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfLabel"))]
pub struct Label {
    /// `urn:smpte:ul:…`
    pub ul: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Label {
    fn of(ul: &[u8; 16]) -> Self {
        Label {
            ul: super::format_ul(ul),
            name: super::labels::name(ul).map(str::to_string),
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
    pub start: i64,
    pub duration: i64,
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
}

/// The essence of a partition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "jsonschema", schemars(rename = "MxfEssence"))]
pub struct Essence {
    pub offset: u64,
    pub length: u64,
    pub scan: EssenceScan,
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
    pub closed: bool,
    pub complete: bool,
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
    /// Byte offset of the partition, from the header partition.
    pub offset: u64,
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
    /// Why the header metadata could not be read, when it could not.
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
        Presence::Absent
    }
}

/// The index table segments in `[start, end)`.
fn index_segments<R: Read + Seek>(
    r: &mut R,
    start: u64,
    end: u64,
) -> io::Result<Vec<IndexSegment>> {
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
                start: s.start,
                duration: s.duration,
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
            return Err(invalid("too many items"));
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
/// (offset, length, the entries listed, the number of entries).
type RipRead = (u64, u64, Vec<RipEntry>, usize);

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
        entries.push(RipEntry {
            body_sid: u32::from_be_bytes(e[..4].try_into().expect("4 bytes")),
            offset: u64::from_be_bytes(e[4..].try_into().expect("8 bytes")),
        });
    }
    Ok(Some((at, rip_len, entries, count)))
}

/// The InstanceUID (`urn:uuid:…`) of each local set in `[start, end)`, with
/// its offset and length.
fn locate_sets<R: Read + Seek>(r: &mut R, start: u64, end: u64) -> HashMap<String, (u64, u64)> {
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
                .then(|| super::labels::name_of_urn(text))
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
            Ok(Event::End(_)) => close(&mut stack, &mut root),
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    root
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

fn partition_of(p: &Pack) -> (PartitionKind, bool, bool) {
    let kind = match (p.kind, p.status) {
        (_, 0x11) => PartitionKind::GenericStream,
        (0x02, _) => PartitionKind::Header,
        (0x04, _) => PartitionKind::Footer,
        _ => PartitionKind::Body,
    };
    // Status byte: 01h open incomplete, 02h closed incomplete, 03h open
    // complete, 04h closed complete (ST 377-1 Table 4).
    (
        kind,
        matches!(p.status, 0x02 | 0x04),
        matches!(p.status, 0x03 | 0x04),
    )
}

/// The outline of the MXF file `r` reads. `regxml` is its header metadata
/// as the validator converted it; `count_essence` whether the essence of
/// each listed partition is counted item by item.
pub(crate) fn build<R: Read + Seek>(
    r: &mut R,
    regxml: Option<RegXml<'_>>,
    count_essence: bool,
) -> MxfOutline {
    let file_size = r.seek(SeekFrom::End(0)).unwrap_or(0);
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

    let rip = read_rip(r, file_size);
    match &rip {
        Ok(Some((at, length, entries, total))) => {
            let (_, omitted) = listed(*total);
            out.rip = Some(Rip {
                offset: *at,
                length: *length,
                entries: entries.clone(),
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

    let header_at = r
        .rewind()
        .ok()
        .and_then(|_| smpte_mxf::seek_header_partition(r).ok());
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
            .max(p.end);
        let (kind, closed, complete) = partition_of(p);
        let header_metadata = (p.header_byte_count > 0).then_some(Range {
            offset: p.end,
            length: p.header_byte_count,
        });
        let index_at = p.end.saturating_add(p.header_byte_count);
        let index = (p.index_byte_count > 0).then(|| {
            let end = index_at.saturating_add(p.index_byte_count).min(file_size);
            let (state, segments) = match index_segments(r, index_at, end) {
                Ok(s) => (Presence::Read, s),
                Err(e) => (presence_of(&e), Vec::new()),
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
                length: p.index_byte_count,
                state,
                segments,
                omitted,
            }
        });
        let essence = p.has_essence().then(|| {
            let start = index_at.saturating_add(p.index_byte_count);
            let length = next.saturating_sub(start);
            let mut e = Essence {
                offset: start,
                length,
                scan: EssenceScan::NotScanned,
                items: None,
                fill: None,
                encrypted: None,
            };
            if count_essence {
                match count_items(r, start, next, &mut budget) {
                    Ok((items, fill, encrypted)) => {
                        e.scan = EssenceScan::Counted;
                        e.items = Some(items);
                        e.fill = Some(fill);
                        e.encrypted = Some(encrypted);
                    }
                    Err(err) if crate::storage::package_files::is_not_fetched(&err) => {
                        e.scan = EssenceScan::NotRead;
                    }
                    Err(_) => {}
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
        });
    }

    // The header metadata: from the footer partition when it carries a
    // copy (as the conversion reads it), else from the header partition.
    let source = packs
        .iter()
        .rev()
        .find(|p| p.kind == 0x04 && p.header_byte_count > 0 && header.footer != 0 && header_at == 0)
        .unwrap_or(header);
    match &regxml {
        Some(Ok(xml)) => {
            let located = locate_sets(
                r,
                source.end,
                source.end.saturating_add(source.header_byte_count),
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
            out.header_metadata_state = Presence::Absent;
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

/// The outline of the MXF file at `path` on disk, its header metadata
/// converted as the validator converts it.
pub fn outline_of_file(path: &Path) -> io::Result<MxfOutline> {
    let file = crate::storage::fs::open_regular_file(path)?;
    let mut r = io::BufReader::new(file);
    let regxml = crate::mxf::metadata::parse_mxf_to_regxml_with_partition_fallback_from_reader(
        &mut r,
        regxml::RootMode::Preface,
    )
    .map_err(|e| e.to_string());
    Ok(build(
        &mut r,
        Some(regxml.as_deref().map_err(Clone::clone)),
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
        let mut v = Vec::new();
        v.extend(1u16.to_be_bytes());
        v.extend(3u16.to_be_bytes());
        v.extend(1u32.to_be_bytes());
        for x in [this, previous, footer, 0, 0] {
            v.extend(x.to_be_bytes());
        }
        v.extend(0u32.to_be_bytes());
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
            0x04, 0x00,
        ];
        out.push(v.len() as u8);
        out.extend(v);
        out
    }

    /// An MXF file of a header partition, `bodies` body partitions of one
    /// picture element each, a footer partition and a Random Index Pack.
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
        // The Random Index Pack, with a 4-byte BER length.
        let value_len = offsets.len() * 12 + 4;
        let total = 16 + 5 + value_len;
        f.extend([
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x11,
            0x01, 0x00,
        ]);
        f.push(0x84);
        f.extend((value_len as u32).to_be_bytes());
        for (sid, at) in &offsets {
            f.extend(sid.to_be_bytes());
            f.extend(at.to_be_bytes());
        }
        f.extend((total as u32).to_be_bytes());
        f
    }

    #[test]
    fn a_long_run_of_partitions_is_cut() {
        let bytes = many_partitions(3000);
        let o = build(&mut io::Cursor::new(&bytes), None, true);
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
            Some("MXF-GC P1 Frame-Wrapped Picture Element")
        );
        let rip = o.rip.as_ref().unwrap();
        assert_eq!(rip.entries.len(), HEAD + TAIL);
        assert_eq!(
            rip.omitted.as_ref().unwrap().count,
            3002 - (HEAD + TAIL) as u64
        );
        assert_eq!(
            rip.entries.last().unwrap().offset,
            o.partitions.last().unwrap().offset
        );
        // No header metadata given: not read, not absent.
        assert_eq!(o.header_metadata_state, Presence::NotRead);
        assert_eq!(o.essence_kind, Some(EssenceKind::Picture));
    }

    #[test]
    fn a_short_file_is_listed_in_full() {
        let bytes = many_partitions(3);
        let o = build(&mut io::Cursor::new(&bytes), None, false);
        assert_eq!(o.partitions.len(), 5);
        assert!(o.partitions_omitted.is_none());
        // Not counted when not asked.
        let e = o.partitions[1].essence.as_ref().unwrap();
        assert_eq!((e.scan, e.items), (EssenceScan::NotScanned, None));
    }

    #[test]
    fn not_mxf() {
        let o = build(&mut io::Cursor::new(vec![0u8; 100]), None, true);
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
}
