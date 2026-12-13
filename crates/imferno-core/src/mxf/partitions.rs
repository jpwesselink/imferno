//! ST 2067-2 §5.1.3 and §5.1.4: the partition layout of a Track File, read
//! from its partition packs and index table segments (never the essence).
//!
//! - **§5.1.3** — with the exception of the last one, the body partitions
//!   of a frame-wrapped Track File occur every 60 ± 6 s.
//! - **§5.1.4** — at each partition point, the index partition follows the
//!   essence partition it indexes.
//!
//! The partitions are found from the Random Index Pack or, without one, by
//! following the PreviousPartition links back from the footer partition;
//! the essence is never walked. When the partitions or the index tables
//! cannot be read, the checks are skipped: the layout is then undetermined,
//! not wrong.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::catalogue::st2067_5::{self, St2067_5Edition};
use crate::catalogue::st377_1::{self, St377_1Edition};
use crate::diagnostics::rule::Edition as _;
use crate::diagnostics::{Location, ValidationIssue};

/// Most partitions read; a 60 s spacing gives a few hundred for a
/// feature-length file.
const MAX_PARTITIONS: usize = 100_000;
/// Most bytes of index table segments read from one partition.
pub(super) const MAX_INDEX_BYTES: u64 = 256 * 1024 * 1024;

/// A partition pack (ST 377-1 §6.11), the items these checks use.
#[derive(Debug, Clone)]
pub(super) struct Pack {
    /// Absolute offset of the pack key.
    pub(super) at: u64,
    /// The pack key.
    pub(super) key: [u8; 16],
    /// Major Version and Minor Version (§7.1 Table 5).
    pub(super) major: u16,
    pub(super) minor: u16,
    /// Key byte 14: 02h header, 03h body, 04h footer.
    pub(super) kind: u8,
    /// Key byte 15: 11h is a Generic Stream Partition (ST 410).
    pub(super) status: u8,
    /// Absolute offset just past the pack value.
    pub(super) end: u64,
    /// ThisPartition.
    this: u64,
    previous: u64,
    pub(super) footer: u64,
    pub(super) header_byte_count: u64,
    pub(super) index_byte_count: u64,
    body_offset: u64,
    pub(super) body_sid: u32,
    /// KAGSize.
    pub(super) kag: u32,
    /// IndexSID.
    pub(super) index_sid: u32,
    /// The Operational Pattern UL.
    pub(super) op: [u8; 16],
    pub(super) essence_containers: Vec<[u8; 16]>,
}

impl Pack {
    /// Absolute offset of the first item after the header metadata and
    /// index tables (where the essence of an essence partition starts).
    pub(super) fn essence_at(&self) -> u64 {
        self.end
            .saturating_add(self.header_byte_count)
            .saturating_add(self.index_byte_count)
    }

    pub(super) fn has_essence(&self) -> bool {
        self.body_sid != 0 && self.kind != 0x04 && self.status != 0x11
    }
}

/// An index table segment (ST 377-1 §11.2), the items these checks use.
#[derive(Debug, Default, Clone)]
pub(super) struct IndexSegment {
    /// Absolute offset of the partition that holds it.
    partition: u64,
    /// Absolute offset of the segment's key.
    pub(super) at: u64,
    pub(super) rate: Option<(i64, i64)>,
    pub(super) start: i64,
    pub(super) duration: i64,
    pub(super) index_sid: u32,
    /// The BodySID of the essence container it indexes; 0 when the
    /// segment does not give it.
    pub(super) body_sid: u32,
    /// Whether the segment carries an IndexSID item and a BodySID item.
    pub(super) has_index_sid: bool,
    pub(super) has_body_sid: bool,
    pub(super) edit_unit_byte_count: u32,
    /// Stream offset of each edit unit from `start` (VBR).
    pub(super) offsets: Vec<u64>,
    /// The Flags byte of each Index Entry, in the order of `offsets`.
    flags: Vec<u8>,
    /// The items of Table 26 the segment carries (see [`SegmentItems`]).
    items: SegmentItems,
    /// The entry count the Index Entry Array gives (NIE), when it has one.
    declared_entries: Option<u32>,
}

/// Which of the items of an index table segment (ST 377-1 §11.2.3 Table
/// 26) it carries, by their static local tags with a value of the right
/// size.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct SegmentItems {
    pub(super) instance_uid: bool,
    pub(super) edit_rate: bool,
    pub(super) start: bool,
    pub(super) duration: bool,
    pub(super) edit_unit_byte_count: bool,
    pub(super) entries: bool,
}

pub(super) fn read_ber<R: Read>(r: &mut R) -> Option<(u64, u64)> {
    let mut first = [0u8; 1];
    r.read_exact(&mut first).ok()?;
    if first[0] < 0x80 {
        return Some((u64::from(first[0]), 1));
    }
    let n = usize::from(first[0] & 0x7f);
    if n == 0 || n > 8 {
        return None;
    }
    let mut buf = [0u8; 8];
    r.read_exact(&mut buf[8 - n..]).ok()?;
    Some((u64::from_be_bytes(buf), 1 + n as u64))
}

/// Whether a key and a one-byte length starting at `pos` end by `end`.
pub(super) fn klv_fits(pos: u64, end: u64) -> bool {
    pos.checked_add(17).is_some_and(|e| e <= end)
}

/// Whether `k` is the Random Index Pack key (ST 377-1 §12).
fn is_rip_key(k: &[u8; 16]) -> bool {
    k[..4] == [0x06, 0x0e, 0x2b, 0x34] && k[8..14] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x11]
}

fn is_partition_key(k: &[u8; 16]) -> bool {
    k[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && k[4] == 0x02
        && k[5] == 0x05
        && k[8..13] == [0x0d, 0x01, 0x02, 0x01, 0x01]
        && matches!(k[13], 0x02..=0x04)
}

pub(super) fn is_index_key(k: &[u8; 16]) -> bool {
    k[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && k[4] == 0x02
        && k[8..15] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x10, 0x01]
}

fn u32_at(v: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(v.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(v: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(v.get(at..at + 8)?.try_into().ok()?))
}

pub(super) fn read_pack<R: Read + Seek>(r: &mut R, at: u64, file_len: u64) -> Option<Pack> {
    r.seek(SeekFrom::Start(at)).ok()?;
    let mut key = [0u8; 16];
    r.read_exact(&mut key).ok()?;
    if !is_partition_key(&key) {
        return None;
    }
    let (len, len_size) = read_ber(r)?;
    let end = at.checked_add(16 + len_size)?.checked_add(len)?;
    if !(88..=64 * 1024).contains(&len) || end > file_len {
        return None;
    }
    let mut v = vec![0u8; len as usize];
    r.read_exact(&mut v).ok()?;
    // The batch count comes from the file: never read more ULs than the
    // pack holds.
    let count = (u32_at(&v, 80)? as usize).min((v.len() - 88) / 16);
    let essence_containers = (0..count)
        .filter_map(|i| v.get(88 + 16 * i..104 + 16 * i)?.try_into().ok())
        .collect();
    Some(Pack {
        at,
        key,
        major: u16::from_be_bytes(v.get(..2)?.try_into().ok()?),
        minor: u16::from_be_bytes(v.get(2..4)?.try_into().ok()?),
        kind: key[13],
        status: key[14],
        end,
        this: u64_at(&v, 8)?,
        previous: u64_at(&v, 16)?,
        footer: u64_at(&v, 24)?,
        header_byte_count: u64_at(&v, 32)?,
        index_byte_count: u64_at(&v, 40)?,
        body_offset: u64_at(&v, 52)?,
        body_sid: u32_at(&v, 60)?,
        kag: u32_at(&v, 4)?,
        index_sid: u32_at(&v, 48)?,
        op: v.get(64..80)?.try_into().ok()?,
        essence_containers,
    })
}

/// The (BodySID, offset relative to the header partition) pairs of a
/// Random Index Pack at the end of the file (ST 377-1 §12.2 Table 30).
fn rip_pairs<R: Read + Seek>(r: &mut R, file_len: u64) -> Option<Vec<(u32, u64)>> {
    r.seek(SeekFrom::End(-4)).ok()?;
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    let rip_len = u64::from(u32::from_be_bytes(b));
    if rip_len < 16 + 1 + 4 || rip_len > file_len {
        return None;
    }
    r.seek(SeekFrom::Start(file_len - rip_len)).ok()?;
    let mut key = [0u8; 16];
    r.read_exact(&mut key).ok()?;
    let rip_key = key[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && key[4..7] == [0x02, 0x05, 0x01]
        && key[8..15] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x11, 0x01];
    if !rip_key {
        return None;
    }
    let (len, len_size) = read_ber(r)?;
    if (16 + len_size).checked_add(len) != Some(rip_len) || len < 4 || (len - 4) % 12 != 0 {
        return None;
    }
    let mut v = vec![0u8; (len - 4) as usize];
    r.read_exact(&mut v).ok()?;
    Some(
        v.as_chunks::<12>()
            .0
            .iter()
            .filter_map(|c| Some((u32_at(c, 0)?, u64_at(c, 4)?)))
            .collect(),
    )
}

/// Where the Random Index Pack starts, by its length at the end of the
/// file (not checked further: [`rip_pairs`] reads it).
fn rip_at<R: Read + Seek>(r: &mut R, file_len: u64) -> Option<u64> {
    r.seek(SeekFrom::End(-4)).ok()?;
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    file_len.checked_sub(u64::from(u32::from_be_bytes(b)))
}

/// One entry of the Random Index Pack.
struct RipEntry {
    /// The BodySID the entry gives.
    body_sid: u32,
    /// The offset it gives, relative to the header partition.
    rel: u64,
    /// The partition pack at that offset, if one is there.
    pack: Option<Pack>,
}

/// The Random Index Pack entries (at most [`MAX_PARTITIONS`]); `None`
/// without a readable RIP.
fn rip_entries<R: Read + Seek>(r: &mut R, header_at: u64, file_len: u64) -> Option<Vec<RipEntry>> {
    let pairs = rip_pairs(r, file_len)?;
    if pairs.len() > MAX_PARTITIONS {
        return None;
    }
    Some(
        pairs
            .into_iter()
            .map(|(body_sid, rel)| {
                let pack = header_at
                    .checked_add(rel)
                    .and_then(|at| read_pack(r, at, file_len));
                RipEntry {
                    body_sid,
                    rel,
                    pack,
                }
            })
            .collect(),
    )
}

/// The partition packs the Random Index Pack lists; `None` without a
/// readable RIP or when an entry is not a partition pack.
fn rip_packs(entries: Option<&[RipEntry]>) -> Option<Vec<Pack>> {
    entries?.iter().map(|e| e.pack.clone()).collect()
}

/// Every partition pack of the file, in file order; `None` when they cannot
/// all be found without walking the essence.
///
/// The packs of the Random Index Pack, and those found back from the footer
/// along PreviousPartition: a partition the Random Index Pack leaves out
/// (RandomIndexPackIncomplete) is still a partition of the file.
pub(super) fn partitions<R: Read + Seek>(
    r: &mut R,
    header_at: u64,
    file_len: u64,
) -> Option<Vec<Pack>> {
    let rip = rip_entries(r, header_at, file_len);
    let mut packs = partitions_with(r, header_at, file_len, rip_packs(rip.as_deref()))?;
    if rip.is_some() && !walk_stays_in(&packs, header_at) {
        if let Some(walked) = partitions_with(r, header_at, file_len, None) {
            packs.extend(walked);
            packs.sort_by_key(|p| p.at);
            packs.dedup_by_key(|p| p.at);
        }
    }
    Some(packs)
}

/// Whether the walk back from the footer along PreviousPartition stays
/// among `packs` (those of the Random Index Pack, in file order), so it
/// would find no other partition: the footer the header partition pack
/// names and each PreviousPartition on the way back is one of them. Read
/// from the packs already read, so a file whose Random Index Pack lists
/// every partition has its packs read once.
fn walk_stays_in(packs: &[Pack], header_at: u64) -> bool {
    let find = |at: u64| {
        packs
            .binary_search_by_key(&at, |p| p.at)
            .ok()
            .map(|i| &packs[i])
    };
    let Some(header) = find(header_at) else {
        return false;
    };
    if header.footer == 0 {
        // No footer to walk back from: the walk finds nothing.
        return true;
    }
    let mut at = header_at.saturating_add(header.footer);
    for _ in 0..=packs.len() {
        let Some(p) = find(at) else {
            return false;
        };
        let this = at - header_at;
        if this == 0 || p.previous >= this {
            return true;
        }
        at = header_at + p.previous;
    }
    false
}

/// [`partitions`], given the packs of the Random Index Pack when every
/// entry is one.
fn partitions_with<R: Read + Seek>(
    r: &mut R,
    header_at: u64,
    file_len: u64,
    rip: Option<Vec<Pack>>,
) -> Option<Vec<Pack>> {
    let header = read_pack(r, header_at, file_len)?;
    let mut packs: Vec<Pack> = Vec::new();
    // The Random Index Pack, when every entry is a partition pack; else
    // back from the footer along PreviousPartition.
    if let Some(found) = rip {
        packs = found;
    } else {
        // Back from the footer along PreviousPartition.
        if header.footer == 0 {
            return None;
        }
        let mut at = header_at.checked_add(header.footer)?;
        loop {
            let p = read_pack(r, at, file_len)?;
            let prev = p.previous;
            let this = at - header_at;
            packs.push(p);
            if this == 0 || packs.len() > MAX_PARTITIONS || prev >= this {
                break;
            }
            at = header_at + prev;
        }
        if packs.last().map(|p| p.at) != Some(header_at) {
            return None;
        }
    }
    packs.sort_by_key(|p| p.at);
    packs.dedup_by_key(|p| p.at);
    Some(packs)
}

/// The index table segments of one partition.
fn index_segments<R: Read + Seek>(
    r: &mut R,
    pack: &Pack,
    file_len: u64,
) -> Option<Vec<IndexSegment>> {
    let mut out = Vec::new();
    if pack.index_byte_count == 0 {
        return Some(out);
    }
    if pack.index_byte_count > MAX_INDEX_BYTES {
        return None;
    }
    let start = pack.end.checked_add(pack.header_byte_count)?;
    let end = start.checked_add(pack.index_byte_count)?.min(file_len);
    let mut pos = start;
    while klv_fits(pos, end) {
        r.seek(SeekFrom::Start(pos)).ok()?;
        let mut key = [0u8; 16];
        r.read_exact(&mut key).ok()?;
        let (len, len_size) = read_ber(r)?;
        let next = pos.checked_add(16 + len_size)?.checked_add(len)?;
        if next > end {
            return None;
        }
        if is_index_key(&key) {
            let mut v = vec![0u8; len as usize];
            r.read_exact(&mut v).ok()?;
            let mut segment = parse_segment(&v, pack.at)?;
            segment.at = pos;
            out.push(segment);
        }
        pos = next;
    }
    Some(out)
}

/// The items of an index table segment (a 2-byte tag, 2-byte length local
/// set).
pub(super) fn parse_segment(v: &[u8], partition: u64) -> Option<IndexSegment> {
    let mut s = IndexSegment {
        partition,
        ..Default::default()
    };
    let mut at = 0usize;
    while at + 4 <= v.len() {
        let tag = u16::from_be_bytes([v[at], v[at + 1]]);
        let len = usize::from(u16::from_be_bytes([v[at + 2], v[at + 3]]));
        let item = v.get(at + 4..at + 4 + len)?;
        match tag {
            0x3c0a if len == 16 => s.items.instance_uid = true,
            0x3f0b if len == 8 => {
                let n = i64::from(i32::from_be_bytes(item[..4].try_into().ok()?));
                let d = i64::from(i32::from_be_bytes(item[4..].try_into().ok()?));
                s.rate = Some((n, d));
                s.items.edit_rate = true;
            }
            0x3f0c if len == 8 => {
                s.start = i64::from_be_bytes(item.try_into().ok()?);
                s.items.start = true;
            }
            0x3f0d if len == 8 => {
                s.duration = i64::from_be_bytes(item.try_into().ok()?);
                s.items.duration = true;
            }
            0x3f05 if len == 4 => {
                s.edit_unit_byte_count = u32_at(item, 0)?;
                s.items.edit_unit_byte_count = true;
            }
            0x3f06 if len == 4 => {
                s.index_sid = u32_at(item, 0)?;
                s.has_index_sid = true;
            }
            0x3f07 if len == 4 => {
                s.body_sid = u32_at(item, 0)?;
                s.has_body_sid = true;
            }
            0x3f0a if len >= 8 => {
                s.items.entries = true;
                s.declared_entries = u32_at(item, 0);
                let size = u32_at(item, 4)? as usize;
                if size >= 11 {
                    // The entry count comes from the file: never more
                    // entries than the item holds.
                    let n = (u32_at(item, 0)? as usize).min((item.len() - 8) / size);
                    s.offsets = (0..n)
                        .filter_map(|i| u64_at(item, 8 + i * size + 3))
                        .collect();
                    s.flags = (0..n)
                        .filter_map(|i| item.get(8 + i * size + 2).copied())
                        .collect();
                }
            }
            _ => {}
        }
        at += 4 + len;
    }
    Some(s)
}

/// How a Generic Container mapping wraps its essence (ST 379-2 §6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Wrapping {
    /// One KLV per edit unit (or per field of it), indexed per edit unit.
    Frame,
    /// All of the essence in one KLV.
    Clip,
}

/// The wrapping an essence container UL names, from the SMPTE Labels
/// register, for the mappings imferno handles. The byte that gives the
/// wrapping differs per mapping, so there is no general rule:
///
/// - Broadcast Wave and AES3 audio (0206): 01h, 03h frame; 02h, 04h clip.
/// - JPEG 2000 (020c, ST 422): 01h (FU), 03h (I1), 04h (I2) and 06h (P1)
///   frame; 02h (Cn) clip. 05h (F1, field-wrapped) is left out.
/// - VC-3 (0211), ACES (0219), DNxPacked (021e), FFV1 (0223), MGA (0225):
///   byte 15 01h frame, 02h clip; DMCVT (021a) and ProRes (021c): 01h
///   frame.
/// - MPEG-2 (0204), AVC (020f) and HEVC (0220): byte 16 01h frame, 02h clip.
/// - IMF IAB (ST 2067-201, 021d0101): clip, although byte 15 is 01h.
/// - ISXD (ST 2067-202, the class 14 label 0e090607.01010103): frame.
///
/// `None` for every other label. That includes the encrypted Generic
/// Container (020b, used for encrypted frame- and clip-wrapped essence
/// alike), Generic Essence Multiple Mappings (027f) and the timed text
/// mapping (0213), whose byte 15 names the kind of data, not the wrapping.
pub(crate) fn wrapping(u: &[u8; 16]) -> Option<Wrapping> {
    use Wrapping::{Clip, Frame};
    if u[..4] != [0x06, 0x0e, 0x2b, 0x34] {
        return None;
    }
    if u[8..16] == [0x0e, 0x09, 0x06, 0x07, 0x01, 0x01, 0x01, 0x03] {
        return Some(Frame);
    }
    if u[8..13] != [0x0d, 0x01, 0x03, 0x01, 0x02] {
        return None;
    }
    match (u[13], u[14], u[15]) {
        (0x06, 0x01 | 0x03, _) => Some(Frame),
        (0x06, 0x02 | 0x04, _) => Some(Clip),
        (0x0c, 0x01 | 0x03 | 0x04 | 0x06, _) => Some(Frame),
        (0x0c, 0x02, _) => Some(Clip),
        (0x11 | 0x19 | 0x1e | 0x23 | 0x25, 0x01, _) | (0x1a | 0x1c, 0x01, _) => Some(Frame),
        (0x11 | 0x19 | 0x1e | 0x23 | 0x25, 0x02, _) => Some(Clip),
        (0x1d, 0x01, 0x01) => Some(Clip),
        (0x04 | 0x0f | 0x20, _, 0x01) => Some(Frame),
        (0x04 | 0x0f | 0x20, _, 0x02) => Some(Clip),
        _ => None,
    }
}

/// Whether the essence container ULs name a frame-wrapped mapping (see
/// [`wrapping`]).
fn frame_wrapped(ecs: &[[u8; 16]]) -> bool {
    ecs.iter().any(|u| wrapping(u) == Some(Wrapping::Frame))
}

/// The edit unit at stream offset `offset`, from the index tables.
fn edit_unit_at(segments: &[&IndexSegment], offset: u64) -> Option<i64> {
    for s in segments {
        if let Some(i) = s.offsets.iter().position(|o| *o == offset) {
            return Some(s.start.saturating_add(i as i64));
        }
        if s.offsets.is_empty() && s.edit_unit_byte_count > 0 {
            let eubc = u64::from(s.edit_unit_byte_count);
            if offset.is_multiple_of(eubc) {
                let eu = (offset / eubc) as i64;
                if eu >= s.start && eu < s.start.saturating_add(s.duration.max(1)) {
                    return Some(eu);
                }
            }
        }
    }
    None
}

/// The essence partitions of the stream an index table segment indexes:
/// those of its BodySID, or all of them when it gives none.
fn stream_of<'a>(s: &IndexSegment, essence: &[&'a Pack]) -> Vec<&'a Pack> {
    essence
        .iter()
        .filter(|p| s.body_sid == 0 || p.body_sid == s.body_sid)
        .copied()
        .collect()
}

/// The essence partitions (of `stream`, in file order) whose edit units the
/// segment indexes, each with the first edit unit it indexes there. A
/// segment with index entries is followed entry by entry, so a segment that
/// indexes the edit units of two essence partitions names both. A constant
/// bit rate segment (no entries) is placed by its first edit unit only: it
/// indexes the whole essence by its EditUnitByteCount, wherever it is.
fn indexed_partitions(s: &IndexSegment, stream: &[&Pack]) -> Vec<(usize, i64)> {
    let at = |o: u64| stream.iter().rposition(|p| p.body_offset <= o);
    if s.offsets.is_empty() {
        if s.edit_unit_byte_count == 0 {
            return Vec::new();
        }
        let first = (s.start.max(0) as u64).saturating_mul(u64::from(s.edit_unit_byte_count));
        return at(first).map(|j| vec![(j, s.start)]).unwrap_or_default();
    }
    let mut out: Vec<(usize, i64)> = Vec::new();
    // The partition of the previous entry and the stream offsets it spans,
    // so the partitions are looked up again only when an entry leaves it.
    let mut current: Option<(usize, u64, u64)> = None;
    for (i, o) in s.offsets.iter().enumerate() {
        if let Some((_, from, to)) = current {
            if *o >= from && *o < to {
                continue;
            }
        }
        let Some(j) = at(*o) else {
            current = None;
            continue;
        };
        let from = stream[j].body_offset;
        let to = stream
            .get(j + 1)
            .map_or(u64::MAX, |n| n.body_offset.max(from));
        current = Some((j, from, to));
        if !out.iter().any(|(k, _)| *k == j) {
            out.push((j, s.start.saturating_add(i as i64)));
        }
    }
    out
}

/// The essence partitions of the first essence container (the BodySID of
/// the first essence partition), and the index table segments of it: the
/// partitions of a second, interleaved container (ST 2067-5
/// InterleavedEssenceContainers) have offsets of their own.
fn main_stream<'a>(
    essence: &[&'a Pack],
    segments: &'a [IndexSegment],
) -> (Vec<&'a Pack>, Vec<&'a IndexSegment>) {
    let Some(sid) = essence.first().map(|p| p.body_sid) else {
        return (Vec::new(), segments.iter().collect());
    };
    (
        essence
            .iter()
            .filter(|p| p.body_sid == sid)
            .copied()
            .collect(),
        segments
            .iter()
            .filter(|s| s.body_sid == 0 || s.body_sid == sid)
            .collect(),
    )
}

/// Most bytes of a timed text document read.
const MAX_DOCUMENT_BYTES: u64 = 64 * 1024 * 1024;

/// The value of the first essence element of the first essence partition:
/// for a Timed Text Track File (ST 429-5, clip-wrapped) the timed text
/// document. `None` when the partitions cannot be found or the file has no
/// essence element of a plausible size.
pub fn first_essence_element<R: Read + Seek>(r: &mut R) -> Option<Vec<u8>> {
    first_essence_element_at(r).map(|(_, v)| v)
}

/// [`first_essence_element`], with the byte offset of the element's key.
pub fn first_essence_element_at<R: Read + Seek>(r: &mut R) -> Option<(u64, Vec<u8>)> {
    first_essence_element_keyed(r).map(|(at, _, v)| (at, v))
}

/// [`first_essence_element_at`], with the element's key.
pub fn first_essence_element_keyed<R: Read + Seek>(r: &mut R) -> Option<(u64, [u8; 16], Vec<u8>)> {
    let header_at = smpte_mxf::seek_header_partition(r).ok()?;
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let packs = partitions(r, header_at, file_len)?;
    let i = packs.iter().position(Pack::has_essence)?;
    let p = &packs[i];
    let end = packs.get(i + 1).map_or(file_len, |n| n.at);
    let mut pos = p
        .end
        .checked_add(p.header_byte_count)?
        .checked_add(p.index_byte_count)?;
    while klv_fits(pos, end) {
        r.seek(SeekFrom::Start(pos)).ok()?;
        let mut key = [0u8; 16];
        r.read_exact(&mut key).ok()?;
        let (len, len_size) = read_ber(r)?;
        // A Generic Container essence element (ST 379-2): 060e2b34.01..,
        // item designator 0d010301.
        if key[..5] == [0x06, 0x0e, 0x2b, 0x34, 0x01] && key[8..12] == [0x0d, 0x01, 0x03, 0x01] {
            if len > MAX_DOCUMENT_BYTES
                || pos.saturating_add(16 + len_size).saturating_add(len) > end
            {
                return None;
            }
            let mut v = vec![0u8; len as usize];
            r.read_exact(&mut v).ok()?;
            return Some((pos, key, v));
        }
        pos = pos.checked_add(16 + len_size)?.checked_add(len)?;
    }
    None
}

/// One essence element of a frame-wrapped Track File, as
/// [`essence_elements_each`] finds it.
#[derive(Debug, Clone, Copy)]
pub enum EssenceItem {
    /// A Generic Container essence element (ST 379-2): the offset of its
    /// key, the key, and where its value is and how long.
    Element {
        at: u64,
        key: [u8; 16],
        value_at: u64,
        len: u64,
    },
    /// An encrypted triplet (ST 429-6).
    Triplet(EncryptedTriplet),
}

/// Each essence element of the essence container of the Track File `r`
/// reads, in file order, handed to `each` with the reader, until `each`
/// returns `false`: the Generic Container essence elements and encrypted
/// triplets of the essence partitions of the BodySID of the first one
/// (fill items, system items and other items are skipped). Only keys,
/// lengths and the fixed items of a triplet are read here; `each` reads
/// what it needs of a value, the reader's position aside. Partitions are
/// walked item by item rather than through the index table: each item's
/// key and length are read either way, and a wrong index table (which
/// has checks of its own) cannot hide an element.
///
/// `Err` says why the walk stopped early (the partitions cannot be found,
/// the header metadata and index table a partition pack gives run past
/// its partition, an item runs past its partition, a triplet cannot be
/// read).
pub fn essence_elements_each<R: Read + Seek>(
    r: &mut R,
    mut each: impl FnMut(&mut R, EssenceItem) -> bool,
) -> Result<(), String> {
    let unreadable = || "the partitions of the file cannot be found".to_string();
    let header_at = smpte_mxf::seek_header_partition(r).map_err(|_| unreadable())?;
    let file_len = r.seek(SeekFrom::End(0)).map_err(|_| unreadable())?;
    let packs = partitions(r, header_at, file_len).ok_or_else(unreadable)?;
    let Some(sid) = packs.iter().find(|p| p.has_essence()).map(|p| p.body_sid) else {
        return Ok(());
    };
    let broken =
        |at: u64| format!("the item at byte {at} cannot be read or runs past its partition");
    for (i, p) in packs.iter().enumerate() {
        if !p.has_essence() || p.body_sid != sid {
            continue;
        }
        let end = packs.get(i + 1).map_or(file_len, |n| n.at);
        let mut pos = p.essence_at();
        if pos > end {
            return Err(format!(
                "the partition at byte {} gives more header metadata and index table bytes \
                 (HeaderByteCount {}, IndexByteCount {}) than the partition holds",
                p.at, p.header_byte_count, p.index_byte_count
            ));
        }
        while klv_fits(pos, end) {
            let mut key = [0u8; 16];
            let kl = r
                .seek(SeekFrom::Start(pos))
                .ok()
                .and_then(|_| r.read_exact(&mut key).ok())
                .and_then(|()| read_ber(r));
            let Some((len, len_size)) = kl else {
                return Err(broken(pos));
            };
            // The Random Index Pack after the footer is not essence.
            if key[..4] == [0x06, 0x0e, 0x2b, 0x34]
                && key[8..14] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x11]
            {
                break;
            }
            let value_at = pos + 16 + len_size;
            let Some(next) = value_at.checked_add(len).filter(|n| *n <= end) else {
                return Err(broken(pos));
            };
            let item = if key[..5] == [0x06, 0x0e, 0x2b, 0x34, 0x01]
                && key[8..12] == [0x0d, 0x01, 0x03, 0x01]
            {
                Some(EssenceItem::Element {
                    at: pos,
                    key,
                    value_at,
                    len,
                })
            } else if is_encrypted_triplet_key(&key) {
                Some(EssenceItem::Triplet(
                    triplet_fields(r, pos, value_at, next).ok_or_else(|| broken(pos))?,
                ))
            } else {
                None
            };
            if let Some(item) = item {
                if !each(r, item) {
                    return Ok(());
                }
            }
            pos = next;
        }
    }
    Ok(())
}

/// What the items of an encrypted triplet (ST 429-6) hold, as
/// [`first_encrypted_triplets`] reads them. The Encrypted Source Value
/// itself is not read, only where it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EncryptedTriplet {
    /// Absolute offset of the triplet's key.
    pub at: u64,
    /// The Cryptographic Context Link item.
    pub context_link: [u8; 16],
    /// The Plaintext Offset item.
    pub plaintext_offset: u64,
    /// The Source Key item: the key of the plaintext triplet.
    pub source_key: [u8; 16],
    /// The Source Length item.
    pub source_length: u64,
    /// Absolute offset of the value of the Encrypted Source Value item.
    pub source_value_at: u64,
    /// Length of the Encrypted Source Value item.
    pub source_value_len: u64,
    /// Length of the TrackFile ID item: `None` when the triplet ends
    /// before it.
    pub track_file_id_len: Option<u64>,
    /// The TrackFile ID, when its item is 16 bytes long.
    pub track_file_id: Option<[u8; 16]>,
    /// Length of the Sequence Number item: `None` when the triplet ends
    /// before it.
    pub sequence_number_len: Option<u64>,
    /// The Sequence Number, when its item is 1 to 8 bytes long.
    pub sequence_number: Option<u64>,
    /// Length of the MIC item: `None` when the triplet ends before it
    /// (after the Encrypted Source, the Track File ID or the Sequence
    /// Number).
    pub mic_len: Option<u64>,
    /// Absolute offset of the value of the MIC item, when there is one.
    pub mic_at: Option<u64>,
    /// The MIC, when its item is 20 bytes long.
    pub mic: Option<[u8; 20]>,
}

/// Most encrypted triplets [`first_encrypted_triplets`] reads.
pub const MAX_TRIPLETS_READ: usize = 8;

/// One BER-length-prefixed item of a triplet value at `pos`, within `end`:
/// its length and where its value starts. `None` when it runs past `end`.
fn triplet_item<R: Read + Seek>(r: &mut R, pos: u64, end: u64) -> Option<(u64, u64)> {
    r.seek(SeekFrom::Start(pos)).ok()?;
    let (n, size) = read_ber(r)?;
    let value_at = pos.checked_add(size)?;
    (value_at.checked_add(n)? <= end).then_some((n, value_at))
}

/// A fixed-size big-endian item of `len` bytes (at most 8) at `at`.
fn read_be<R: Read + Seek>(r: &mut R, at: u64, len: u64) -> Option<u64> {
    if len == 0 || len > 8 {
        return None;
    }
    r.seek(SeekFrom::Start(at)).ok()?;
    let mut v = [0u8; 8];
    r.read_exact(&mut v[8 - len as usize..]).ok()?;
    Some(u64::from_be_bytes(v))
}

/// A fixed-size item of `N` bytes at `at`.
fn read_array<R: Read + Seek, const N: usize>(r: &mut R, at: u64) -> Option<[u8; N]> {
    r.seek(SeekFrom::Start(at)).ok()?;
    let mut v = [0u8; N];
    r.read_exact(&mut v).ok()?;
    Some(v)
}

/// The items of the encrypted triplet whose key is at `key_at` and whose
/// value is `at..end`: the Cryptographic Context Link, Plaintext Offset,
/// Source Key, Source Length, Encrypted Source Value, then the Track File
/// ID, Sequence Number and MIC (ST 429-6 Table 9), each BER-length
/// prefixed. `None` when the first five cannot be read.
fn triplet_fields<R: Read + Seek>(
    r: &mut R,
    key_at: u64,
    at: u64,
    end: u64,
) -> Option<EncryptedTriplet> {
    let mut t = EncryptedTriplet {
        at: key_at,
        ..Default::default()
    };
    let (n, v) = triplet_item(r, at, end)?;
    if n != 16 {
        return None;
    }
    t.context_link = read_array(r, v)?;
    let (n, v) = triplet_item(r, v + n, end)?;
    t.plaintext_offset = read_be(r, v, n)?;
    let (n, v) = triplet_item(r, v + n, end)?;
    if n != 16 {
        return None;
    }
    t.source_key = read_array(r, v)?;
    let (n, v) = triplet_item(r, v + n, end)?;
    t.source_length = read_be(r, v, n)?;
    let (n, v) = triplet_item(r, v + n, end)?;
    t.source_value_at = v;
    t.source_value_len = n;
    let mut pos = v.checked_add(n)?;
    // Track File ID.
    if pos >= end {
        return Some(t);
    }
    let (n, v) = triplet_item(r, pos, end)?;
    t.track_file_id_len = Some(n);
    if n == 16 {
        t.track_file_id = Some(read_array(r, v)?);
    }
    pos = v.checked_add(n)?;
    // Sequence Number.
    if pos >= end {
        return Some(t);
    }
    let (n, v) = triplet_item(r, pos, end)?;
    t.sequence_number_len = Some(n);
    if (1..=8).contains(&n) {
        t.sequence_number = Some(read_be(r, v, n)?);
    }
    pos = v.checked_add(n)?;
    // MIC.
    if pos >= end {
        return Some(t);
    }
    let (n, v) = triplet_item(r, pos, end)?;
    t.mic_len = Some(n);
    if n > 0 {
        t.mic_at = Some(v);
    }
    if n == 20 {
        t.mic = Some(read_array(r, v)?);
    }
    Some(t)
}

/// The first encrypted triplets (ST 429-6) of the essence partitions, at
/// most [`MAX_TRIPLETS_READ`], in file order. Only the BER lengths and the
/// fixed-size items are read; the Encrypted Source is skipped. A triplet
/// whose first items cannot be read is left out. `None` when the
/// partitions cannot be found.
pub fn first_encrypted_triplets<R: Read + Seek>(r: &mut R) -> Option<Vec<EncryptedTriplet>> {
    let header_at = smpte_mxf::seek_header_partition(r).ok()?;
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let packs = partitions(r, header_at, file_len)?;
    let mut out = Vec::new();
    let mut items = 0usize;
    for (i, p) in packs.iter().enumerate() {
        if !p.has_essence() {
            continue;
        }
        let end = packs.get(i + 1).map_or(file_len, |n| n.at);
        let mut pos = p
            .end
            .checked_add(p.header_byte_count)?
            .checked_add(p.index_byte_count)?;
        while klv_fits(pos, end) && out.len() < MAX_TRIPLETS_READ {
            items += 1;
            if items > MAX_ESSENCE_KLVS {
                return Some(out);
            }
            r.seek(SeekFrom::Start(pos)).ok()?;
            let mut key = [0u8; 16];
            r.read_exact(&mut key).ok()?;
            let (len, len_size) = read_ber(r)?;
            let value_at = pos.checked_add(16 + len_size)?;
            let next = value_at.checked_add(len)?;
            if next > end {
                break;
            }
            if is_encrypted_triplet_key(&key) {
                if let Some(t) = triplet_fields(r, pos, value_at, next) {
                    out.push(t);
                }
            }
            pos = next;
        }
        if out.len() >= MAX_TRIPLETS_READ {
            break;
        }
    }
    Some(out)
}

/// The Essence Containers batch of every partition pack of the Track File
/// `r` reads, in file order. `None` when the partitions cannot be found.
#[allow(clippy::type_complexity)]
pub fn partition_essence_containers<R: Read + Seek>(
    r: &mut R,
) -> Option<Vec<(u64, Vec<[u8; 16]>)>> {
    let header_at = smpte_mxf::seek_header_partition(r).ok()?;
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let packs = partitions(r, header_at, file_len)?;
    Some(
        packs
            .into_iter()
            .map(|p| (p.at, p.essence_containers))
            .collect(),
    )
}

/// What the index table segments of a Track File say, for the plug-in
/// rules on the index (ST 2067-201 §5.7, ST 2067-203 §5.2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IndexSummary {
    /// Index table segments found.
    pub segments: usize,
    /// The distinct Index Edit Rates, in file order.
    pub rates: Vec<(i64, i64)>,
    /// Index Entries found (the Index Entry Arrays of all segments).
    pub entries: usize,
    /// Index Entries whose Random Access flag (bit 7) is 0.
    pub not_random_access: usize,
    /// Segments without an Index Entry Array.
    pub without_entries: usize,
    /// The stream offset the index gives for edit unit 0, when a segment
    /// starting at 0 has an Index Entry Array.
    pub first_offset: Option<u64>,
    /// Byte offset of the first segment of each of `rates`.
    pub rate_at: Vec<u64>,
    /// The distinct (IndexSID, Index Edit Rate) pairs, in file order, with
    /// the byte offset of the first segment of each.
    pub sid_rates: Vec<(u32, (i64, i64), u64)>,
    /// Byte offset of the first segment.
    pub first_at: Option<u64>,
    /// Byte offset of the first segment with an Index Entry whose Random
    /// Access flag is 0.
    pub not_random_access_at: Option<u64>,
    /// Byte offset of the first segment without an Index Entry Array.
    pub without_entries_at: Option<u64>,
    /// The Stream Offset of each edit unit an Index Entry gives, as (edit
    /// unit, Stream Offset), in edit unit order. A segment repeated in
    /// another partition gives its edit units again; the first in file
    /// order counts. At most [`MAX_INDEX_OFFSETS`] are kept.
    pub offsets: Vec<(i64, u64)>,
    /// Whether there were more Index Entries than [`MAX_INDEX_OFFSETS`]:
    /// then `offsets` holds only the first of them in file order.
    pub offsets_cut: bool,
}

/// Most Index Entries whose Stream Offset [`IndexSummary::offsets`] keeps
/// (16 bytes each).
pub const MAX_INDEX_OFFSETS: usize = 2_000_000;

/// The index table segments of the Track File `r` reads, summed up.
/// `None` when the partitions or the index tables cannot be read.
pub fn index_summary<R: Read + Seek>(r: &mut R) -> Option<IndexSummary> {
    let header_at = smpte_mxf::seek_header_partition(r).ok()?;
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let packs = partitions(r, header_at, file_len)?;
    let mut out = IndexSummary::default();
    let mut rates = std::collections::HashSet::new();
    let mut sid_rates = std::collections::HashSet::new();
    for p in &packs {
        for s in index_segments(r, p, file_len)? {
            out.segments += 1;
            out.first_at.get_or_insert(s.at);
            if let Some(rate) = s.rate {
                if rates.insert(rate) {
                    out.rates.push(rate);
                    out.rate_at.push(s.at);
                }
                if sid_rates.insert((s.index_sid, rate)) {
                    out.sid_rates.push((s.index_sid, rate, s.at));
                }
            }
            if s.offsets.is_empty() {
                out.without_entries += 1;
                out.without_entries_at.get_or_insert(s.at);
            }
            out.entries += s.offsets.len();
            let not_random_access = s.flags.iter().filter(|f| *f & 0x80 == 0).count();
            if not_random_access > 0 {
                out.not_random_access_at.get_or_insert(s.at);
            }
            out.not_random_access += not_random_access;
            if s.start == 0 && out.first_offset.is_none() {
                out.first_offset = s.offsets.first().copied();
            }
            for (i, o) in s.offsets.iter().enumerate() {
                if out.offsets.len() >= MAX_INDEX_OFFSETS {
                    out.offsets_cut = true;
                    break;
                }
                out.offsets.push((s.start.saturating_add(i as i64), *o));
            }
        }
    }
    // Stable: of a repeated edit unit, the first in file order stays.
    out.offsets.sort_by_key(|(unit, _)| *unit);
    out.offsets.dedup_by_key(|(unit, _)| *unit);
    Some(out)
}

/// One KLV packet in the essence of an essence partition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EssenceKlv {
    /// Absolute offset of the partition pack of its partition.
    pub partition: u64,
    /// Its key.
    pub key: [u8; 16],
    /// Absolute offset of the value.
    pub value_at: u64,
    /// Bytes of key and length.
    pub kl: u64,
    /// Bytes of the value.
    pub len: u64,
    /// For an encrypted triplet (ST 429-6), the Source Key it carries, the
    /// key of the plaintext element; `None` for another item, or when the
    /// triplet's Source Key cannot be read.
    pub source_key: Option<[u8; 16]>,
}

impl EssenceKlv {
    /// Whether the item is an encrypted triplet (ST 429-6).
    pub fn is_encrypted(&self) -> bool {
        is_encrypted_triplet_key(&self.key)
    }

    /// The key of the essence element the item holds: the Source Key of
    /// an encrypted triplet, else its own key. `None` for an encrypted
    /// triplet whose Source Key cannot be read.
    pub fn element_key(&self) -> Option<&[u8; 16]> {
        if self.is_encrypted() {
            self.source_key.as_ref()
        } else {
            Some(&self.key)
        }
    }
}

/// Whether `key` is that of a KLV Fill item (ST 336), any version.
pub fn is_fill_key(key: &[u8; 16]) -> bool {
    key[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && key[4..6] == [0x01, 0x01]
        && key[8..13] == [0x03, 0x01, 0x02, 0x10, 0x01]
}

/// Most KLV packets listed from the essence of a Track File.
const MAX_ESSENCE_KLVS: usize = 2_000_000;

/// The KLV packets in the essence of the essence partitions of the Track
/// File `r` reads (not the header metadata, index tables or Generic
/// Stream partitions), in file order, fill items included; only the keys
/// and lengths are read, and the Source Key of an encrypted triplet
/// ([`EssenceKlv::source_key`]). `None` when the partitions cannot be found, a
/// packet runs past its partition, or there are more than
/// [`MAX_ESSENCE_KLVS`].
pub fn essence_klvs<R: Read + Seek>(r: &mut R) -> Option<Vec<EssenceKlv>> {
    if !crate::mxf::essence_scans::allowed() {
        return None;
    }
    let header_at = smpte_mxf::seek_header_partition(r).ok()?;
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let packs = partitions(r, header_at, file_len)?;
    let mut out = Vec::new();
    for (i, p) in packs.iter().enumerate() {
        if !p.has_essence() {
            continue;
        }
        let end = packs.get(i + 1).map_or(file_len, |n| n.at);
        let mut pos = p
            .end
            .checked_add(p.header_byte_count)?
            .checked_add(p.index_byte_count)?;
        if pos > end {
            return None;
        }
        while klv_fits(pos, end) {
            r.seek(SeekFrom::Start(pos)).ok()?;
            let mut key = [0u8; 16];
            r.read_exact(&mut key).ok()?;
            let (len, len_size) = read_ber(r)?;
            let value_at = pos.checked_add(16 + len_size)?;
            let next = value_at.checked_add(len)?;
            if next > end || out.len() >= MAX_ESSENCE_KLVS {
                return None;
            }
            let source_key = if is_encrypted_triplet_key(&key) {
                triplet_source(r, value_at, len).map(|(k, _)| k)
            } else {
                None
            };
            out.push(EssenceKlv {
                partition: p.at,
                key,
                value_at,
                kl: 16 + len_size,
                len,
                source_key,
            });
            pos = next;
        }
    }
    Some(out)
}

/// ST 2067-2 §5.3.3 with ST 382:2007 §6.5.2: every sound element (key
/// byte 13 16h) of the essence partitions is a Wave Clip-Wrapped Element
/// (byte 15 02h), not a frame-wrapped or AES3 one, and (§6.5.6) there is
/// one of them. With §6.5.5: the length
/// field of every
/// Wave Clip-Wrapped element (key byte 13 16h, byte 15 02h) of the
/// essence partitions is 8 bytes BER long form (87h and 7 bytes). One
/// finding naming the first element that is not. With `block_align` (the
/// bytes of one sample of each channel), also §5.3.3 with
/// ST 382 §6 and §7.2: the element holds whole sample frames, so its
/// length is a multiple of Block Align.
pub fn check_wave_clip_lengths<R: Read + Seek>(
    r: &mut R,
    path: &Path,
    spec_ed: St2067_2Edition,
    block_align: Option<u64>,
) -> Vec<ValidationIssue> {
    match essence_klvs(r) {
        Some(klvs) => wave_clip_length_issues(&klvs, path, spec_ed, block_align),
        None => Vec::new(),
    }
}

/// [`check_wave_clip_lengths`] on the essence KLV items `klvs` already
/// read from the file.
pub fn wave_clip_length_issues(
    klvs: &[EssenceKlv],
    path: &Path,
    spec_ed: St2067_2Edition,
    block_align: Option<u64>,
) -> Vec<ValidationIssue> {
    // A sound element of the MXF Generic Container (ST 382 §6.5: item
    // type 16h), and of it a Wave Clip-Wrapped Element (byte 15 02h).
    let sound = |k: &[u8; 16]| {
        k[..5] == [0x06, 0x0e, 0x2b, 0x34, 0x01]
            && k[8..12] == [0x0d, 0x01, 0x03, 0x01]
            && k[12] == 0x16
    };
    let wave_clip = |k: &[u8; 16]| sound(k) && k[14] == 0x02;
    let mut out = Vec::new();
    let other: Vec<&EssenceKlv> = klvs
        .iter()
        .filter(|k| sound(&k.key) && k.key[14] != 0x02)
        .collect();
    if let Some(first) = other.first() {
        let kind = match first.key[14] {
            0x01 => "a Wave Frame-Wrapped Element (01h)".to_string(),
            0x03 => "an AES Frame-Wrapped Element (03h)".to_string(),
            0x04 => "an AES Clip-Wrapped Element (04h)".to_string(),
            b => format!("element type {b:02X}h"),
        };
        out.push(
            ValidationIssue::from_rule(
                &st2067_2::AudioElementNotClipWrapped,
                spec_ed,
                "The audio of this track file is not stored as one Wave clip-wrapped element.",
            )
            .with_detail(format!(
                "MXF {}: {} sound element(s) that are not Wave Clip-Wrapped Elements (key byte 15 \
                 02h, ST 382 §6.5.2); the first, at byte {}, is {kind}",
                path.display(),
                other.len(),
                first.value_at - first.kl
            ))
            .with_location(Location::at_offset(
                path,
                first.value_at.saturating_sub(first.kl),
            )),
        );
    } else if let [_, second, ..] = &klvs
        .iter()
        .filter(|k| wave_clip(&k.key))
        .collect::<Vec<_>>()[..]
    {
        // ST 382 §6.3 and §6.5.6: clip wrapping puts all the audio data in
        // one element, whose value is the complete wave audio data.
        let n = klvs.iter().filter(|k| wave_clip(&k.key)).count();
        out.push(
            ValidationIssue::from_rule(
                &st2067_2::AudioElementNotClipWrapped,
                spec_ed,
                "The audio of this track file is not stored as one Wave clip-wrapped element.",
            )
            .with_detail(format!(
                "MXF {}: the audio is in {n} Wave Clip-Wrapped Elements, the second at byte {}; \
                 ST 382 §6.5.6: in a clip-wrapped file the element value is the complete wave \
                 audio data",
                path.display(),
                second.value_at - second.kl
            ))
            .with_location(Location::at_offset(
                path,
                second.value_at.saturating_sub(second.kl),
            )),
        );
    }
    let bad: Vec<&EssenceKlv> = klvs
        .iter()
        .filter(|k| wave_clip(&k.key) && k.kl != 16 + 8)
        .collect();
    if let Some(first) = bad.first() {
        out.push(ValidationIssue::from_rule(
            &st2067_2::WaveClipLengthNotEightBytes,
            spec_ed,
            "The audio element of this track file does not use the 8-byte length field clip wrapping requires.",
        )
        .with_detail(format!(
            "MXF {}: {} Wave Clip-Wrapped element(s) with a {}-byte length field; the first at byte {}",
            path.display(),
            bad.len(),
            first.kl - 16,
            first.value_at - first.kl
        ))
        .with_location(Location::at_offset(path, first.value_at.saturating_sub(first.kl))));
    }
    if let Some(ba) = block_align.filter(|b| *b > 0) {
        let partial: Vec<&EssenceKlv> = klvs
            .iter()
            .filter(|k| wave_clip(&k.key) && k.len % ba != 0)
            .collect();
        if let Some(first) = partial.first() {
            out.push(
                ValidationIssue::from_rule(
                    &st2067_2::WaveClipNotWholeSamples,
                    spec_ed,
                    "The audio element of this track file ends partway through a sample frame.",
                )
                .with_detail(format!(
                    "MXF {}: Wave Clip-Wrapped element at byte {} holds {} bytes, not a multiple \
                     of the {ba} bytes of one sample of each channel: {} bytes are left over",
                    path.display(),
                    first.value_at - first.kl,
                    first.len,
                    first.len % ba
                ))
                .with_location(Location::at_offset(
                    path,
                    first.value_at.saturating_sub(first.kl),
                )),
            );
        }
    }
    out
}

/// The value of `klv`, when it is at most `max` bytes.
pub fn klv_value<R: Read + Seek>(r: &mut R, klv: &EssenceKlv, max: u64) -> Option<Vec<u8>> {
    if klv.len > max {
        return None;
    }
    r.seek(SeekFrom::Start(klv.value_at)).ok()?;
    let mut v = vec![0u8; usize::try_from(klv.len).ok()?];
    r.read_exact(&mut v).ok()?;
    Some(v)
}

/// The key of the first item that is not fill after the header metadata
/// and index tables of partition `i`, before the next partition: the first
/// essence item when the partition holds essence.
fn first_body_key<R: Read + Seek>(
    r: &mut R,
    packs: &[Pack],
    i: usize,
    file_len: u64,
) -> Option<[u8; 16]> {
    let p = &packs[i];
    let end = packs.get(i + 1).map_or(file_len, |n| n.at);
    let mut pos = p
        .end
        .checked_add(p.header_byte_count)?
        .checked_add(p.index_byte_count)?;
    for _ in 0..16 {
        if pos.checked_add(17)? > end {
            return None;
        }
        r.seek(SeekFrom::Start(pos)).ok()?;
        let mut key = [0u8; 16];
        r.read_exact(&mut key).ok()?;
        let (len, len_size) = read_ber(r)?;
        // The Random Index Pack after the footer is not essence.
        if key[..4] == [0x06, 0x0e, 0x2b, 0x34]
            && key[8..14] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x11]
        {
            return None;
        }
        if !is_fill_key(&key) {
            return Some(key);
        }
        pos = pos.checked_add(16 + len_size)?.checked_add(len)?;
    }
    None
}

/// Whether a partition holds essence, as [`partition_essence`] finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Essence {
    /// The first essence item of the partition: its offset and key, and
    /// where the essence of the partition starts (see
    /// [`partition_essence`]).
    Yes(u64, [u8; 16], u64),
    No,
    /// The items of the partition could not be walked far enough to tell.
    Unknown,
}

impl Essence {
    /// Whether the partition may hold essence: it does, or that is not
    /// known.
    fn maybe(self) -> bool {
        self != Essence::No
    }
}

/// Whether partition `i` of `packs` holds essence: a header or body
/// partition, not a Generic Stream partition, with an essence item (see
/// [`is_essence_item`]; KLV Fill and index table segments are not)
/// between the end of its header metadata and the next partition pack.
/// The items are walked by their lengths, so index table segments that
/// IndexByteCount leaves out, or more than a few KLV Fill items, do not
/// hide the essence after them. [`Essence::Unknown`] when the walk cannot
/// reach an essence item or the end of the partition (bytes that are no
/// SMPTE key, a length that cannot be read or that runs past the
/// partition, too many items).
///
/// The essence starts after the header metadata and index tables as the
/// partition pack counts them, or, when index table segments run past
/// that count, after the last of them (and never after the first essence
/// item).
fn partition_essence<R: Read + Seek>(
    r: &mut R,
    packs: &[Pack],
    i: usize,
    file_len: u64,
) -> Essence {
    let p = &packs[i];
    if !matches!(p.kind, 0x02 | 0x03) || p.status == 0x11 {
        return Essence::No;
    }
    let end = packs.get(i + 1).map_or(file_len, |n| n.at).min(file_len);
    let Some(mut pos) = p.end.checked_add(p.header_byte_count) else {
        return Essence::Unknown;
    };
    // Where the last item that is neither KLV Fill nor essence ends.
    let mut after = pos;
    for _ in 0..MAX_ITEMS {
        if pos == end {
            return Essence::No;
        }
        if !klv_fits(pos, end) {
            return Essence::Unknown;
        }
        let mut key = [0u8; 16];
        if r.seek(SeekFrom::Start(pos)).is_err()
            || r.read_exact(&mut key).is_err()
            || key[..4] != [0x06, 0x0e, 0x2b, 0x34]
        {
            return Essence::Unknown;
        }
        // A partition pack the packs found do not list, or the Random
        // Index Pack: the items of this partition end there.
        if is_partition_key(&key) || key[8..14] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x11] {
            return Essence::No;
        }
        let fill = is_fill_key(&key);
        if !fill && is_essence_item(&key) {
            return Essence::Yes(pos, key, p.essence_at().max(after).min(pos));
        }
        let Some(next) = read_ber(r).and_then(|(len, len_size)| {
            pos.checked_add(16 + len_size)?
                .checked_add(len)
                .filter(|n| *n <= end)
        }) else {
            return Essence::Unknown;
        };
        if !fill {
            after = next;
        }
        pos = next;
    }
    Essence::Unknown
}

/// Most KLV items walked in one file.
const MAX_ITEMS: usize = 10_000_000;

mod klv_index;
use klv_index::{walk_partitions, PartitionWalk};

/// Whether the essence container ULs name a clip-wrapped mapping (see
/// [`wrapping`]).
fn clip_wrapped(ecs: &[[u8; 16]]) -> bool {
    ecs.iter().any(|u| wrapping(u) == Some(Wrapping::Clip))
}

/// Whether the essence container ULs name the timed text mapping (0213),
/// which ST 429-5 has clip-wrapped.
fn timed_text(ecs: &[[u8; 16]]) -> bool {
    ecs.iter().any(|u| {
        u[..4] == [0x06, 0x0e, 0x2b, 0x34] && u[8..14] == [0x0d, 0x01, 0x03, 0x01, 0x02, 0x13]
    })
}

/// Whether the essence container ULs name uncompressed PCM audio (see
/// [`is_pcm_mapping`]).
fn pcm_audio(ecs: &[[u8; 16]]) -> bool {
    ecs.iter().any(is_pcm_mapping)
}

/// Whether `u` is the label of the ST 382 Generic Container mapping of
/// uncompressed PCM audio, 060e2b34.0401010x.0d010301.0206: Broadcast
/// Wave and AES3 audio alike (byte 15 tells them apart). 0207 is the
/// MPEG PES mapping (ST 381), not audio of ST 382.
pub(crate) fn is_pcm_mapping(u: &[u8; 16]) -> bool {
    u[..4] == [0x06, 0x0e, 0x2b, 0x34] && u[8..14] == [0x0d, 0x01, 0x03, 0x01, 0x02, 0x06]
}

/// Whether `k` is the key of a Generic Container system item (ST 379-1:
/// 060e2b34.02xx01xx.0d010301.04 or .14).
pub(super) fn is_system_item_key(k: &[u8; 16]) -> bool {
    k[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && k[4] == 0x02
        && k[8..12] == [0x0d, 0x01, 0x03, 0x01]
        && matches!(k[12], 0x04 | 0x14)
}

fn hex(k: &[u8; 16]) -> String {
    k.chunks(4)
        .map(|c| c.iter().map(|b| format!("{b:02x}")).collect::<String>())
        .collect::<Vec<_>>()
        .join(".")
}

/// What [`read_layout`] found: the partition packs, the index table
/// segments and the first item after the header metadata and index tables
/// of each partition.
struct Layout {
    header_at: u64,
    packs: Vec<Pack>,
    segments: Vec<IndexSegment>,
    first_keys: Vec<Option<[u8; 16]>>,
    /// Whether each partition holds essence ([`partition_essence`]).
    essence: Vec<Essence>,
}

fn read_layout<R: Read + Seek>(r: &mut R) -> Option<Layout> {
    let header_at = smpte_mxf::seek_header_partition(r).ok()?;
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let packs = partitions(r, header_at, file_len)?;
    layout_of(r, header_at, file_len, packs)
}

/// [`read_layout`] on the partition packs found.
fn layout_of<R: Read + Seek>(
    r: &mut R,
    header_at: u64,
    file_len: u64,
    packs: Vec<Pack>,
) -> Option<Layout> {
    let mut segments = Vec::new();
    for p in &packs {
        segments.extend(index_segments(r, p, file_len)?);
    }
    let first_keys = (0..packs.len())
        .map(|i| {
            if packs[i].status == 0x11 {
                None
            } else {
                first_body_key(r, &packs, i, file_len)
            }
        })
        .collect();
    let essence = (0..packs.len())
        .map(|i| partition_essence(r, &packs, i, file_len))
        .collect();
    Some(Layout {
        header_at,
        packs,
        segments,
        first_keys,
        essence,
    })
}

/// The essence container labels of the header partition pack, and the
/// first item of each essence partition (a partition with a BodySID, not a
/// Generic Stream partition, with an item after its header metadata and
/// index tables) as (byte offset where the essence of the partition starts,
/// key).
#[allow(clippy::type_complexity)]
pub fn first_essence_keys<R: Read + Seek>(
    r: &mut R,
) -> Option<(Vec<[u8; 16]>, Vec<(u64, [u8; 16])>)> {
    let l = read_layout(r)?;
    let labels = l.packs.first()?.essence_containers.clone();
    let keys = l
        .packs
        .iter()
        .zip(&l.first_keys)
        .filter(|(p, _)| p.has_essence())
        .filter_map(|(p, k)| Some((p.essence_at(), (*k)?)))
        .collect();
    Some((labels, keys))
}

/// What [`system_item_timecode`] found in the System Metadata Packs of the
/// CP-compatible system items (ST 385:2004 and :2012 §5.2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemItemTimecode {
    /// Essence partitions whose first content package starts with a
    /// System Metadata Pack.
    pub packs: usize,
    /// Of those, the packs that were read (the walk stops at the first
    /// that carries a timecode).
    pub read: usize,
    /// Essence partitions in the file.
    pub partitions: usize,
    /// The first pack that carries a timecode: its offset, and which time
    /// stamp ("creation" or "user") is of type 81h.
    pub first: Option<(u64, &'static str)>,
}

/// Whether `k` is the key of a System Metadata Pack (ST 385:2004 §5.2.1
/// Table 1: 060e2b34.02xx0101.0d010301.04010100, the first element of a
/// CP-compatible system item, ST 379-1:2009 §6.2.1). Byte 6 is left open:
/// ST 385 says fixed-length pack (05h), some writers use another coding.
fn is_system_metadata_pack_key(k: &[u8; 16]) -> bool {
    is_system_item_key(k) && k[12] == 0x04 && k[13] == 0x01 && k[14] == 0x01
}

/// The time stamps of a System Metadata Pack value that carry a timecode
/// (ST 385:2004 and :2012 §5.2.3, which agree on all of this): the bitmap
/// (byte 0) says which items are present, b6 the 16-byte SMPTE Universal
/// Label, b5 the 17-byte creation and b4 the 17-byte user date/time
/// stamp, in that order after the first 7 bytes. Each time stamp starts
/// with its type byte; only 81h, an ST 12-1 timecode (ST 331:2011 §9.2),
/// counts. 82h is an ST 309 date-time stamp (ST 331:2011 §9.3): a date
/// and time of day, not a source timecode. The items are read packed by
/// the bitmap; a pack of all 57 bytes is read at the full layout's fixed
/// places. A value of neither length is not read.
fn pack_timecode_stamps(v: &[u8]) -> Vec<&'static str> {
    let Some(&bitmap) = v.first() else {
        return Vec::new();
    };
    let label = bitmap & 0x40 != 0;
    let creation = bitmap & 0x20 != 0;
    let user = bitmap & 0x10 != 0;
    let packed = 7 + 16 * usize::from(label) + 17 * usize::from(creation) + 17 * usize::from(user);
    let (creation_at, user_at) = if v.len() == packed {
        let c = 7 + 16 * usize::from(label);
        (c, c + 17 * usize::from(creation))
    } else if v.len() == 57 {
        (23, 40)
    } else {
        return Vec::new();
    };
    [("creation", creation, creation_at), ("user", user, user_at)]
        .into_iter()
        .filter(|(_, present, _)| *present)
        .filter_map(|(name, _, at)| (*v.get(at)? == 0x81).then_some(name))
        .collect()
}

/// The longest System Metadata Pack value (ST 385:2004 §5.2.3: 7 bytes and
/// up to 50 more).
const SYSTEM_METADATA_PACK_MAX: u64 = 57;

/// Whether the system items of the Track File `r` reads carry a timecode
/// (ST 2067-5 §5.2.3, sys_item_tc). Only the first content package of
/// each essence partition is read: system items repeat in every content
/// package, so reading them all would mean walking the whole essence.
/// The walk stops at the first pack with a timecode. `None` when the
/// partitions cannot be read.
pub fn system_item_timecode<R: Read + Seek>(r: &mut R) -> Option<SystemItemTimecode> {
    let l = read_layout(r)?;
    let mut out = SystemItemTimecode::default();
    for (p, e) in l.packs.iter().zip(&l.essence) {
        if p.body_sid == 0 {
            continue;
        }
        let Essence::Yes(at, k, _) = e else {
            continue;
        };
        out.partitions += 1;
        if !is_system_metadata_pack_key(k) {
            continue;
        }
        out.packs += 1;
        if out.first.is_some() {
            continue;
        }
        out.read += 1;
        let value = r
            .seek(SeekFrom::Start(at.saturating_add(16)))
            .ok()
            .and_then(|_| {
                let (len, _) = read_ber(r)?;
                if len > SYSTEM_METADATA_PACK_MAX {
                    return None;
                }
                let mut v = vec![0u8; len as usize];
                r.read_exact(&mut v).ok()?;
                Some(v)
            });
        if let Some(name) = value.and_then(|v| pack_timecode_stamps(&v).first().copied()) {
            out.first = Some((*at, name));
        }
    }
    Some(out)
}

/// Most essence partitions [`essence_element_keys`] reads, and most items
/// it reads from each.
const ELEMENT_KEY_PARTITIONS: usize = 64;
const ELEMENT_KEY_ITEMS: usize = 8;

/// What [`essence_element_keys`] found.
#[derive(Debug, Clone, Default)]
pub struct ElementKeys {
    /// The element keys, each once, in the order found.
    pub keys: Vec<[u8; 16]>,
    /// Whether every item of every partition holding essence was read:
    /// no partition had more items than were sampled, no more partitions
    /// than [`ELEMENT_KEY_PARTITIONS`] held essence, and every item (and
    /// the Source Key of every encrypted triplet) could be read. Only then
    /// is a key not in `keys` known to be absent from the file.
    pub exhaustive: bool,
}

/// The keys of the essence elements of the Track File `r` reads, as the
/// first few items of its first essence partitions show them: the Source
/// Key of an encrypted triplet (ST 429-6), else the item's own key; KLV
/// Fill, index table segments and other items that are not essence left
/// out (see [`is_essence_item`]). Each key once, in the order found. At
/// most [`ELEMENT_KEY_ITEMS`] items from each of the first
/// [`ELEMENT_KEY_PARTITIONS`] partitions that hold essence. `None` when
/// the partitions cannot be found or no essence item is found.
pub fn essence_element_keys<R: Read + Seek>(r: &mut R) -> Option<ElementKeys> {
    let header_at = smpte_mxf::seek_header_partition(r).ok()?;
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let packs = partitions(r, header_at, file_len)?;
    let mut out: Vec<[u8; 16]> = Vec::new();
    let mut exhaustive = true;
    let mut read = 0usize;
    for i in 0..packs.len() {
        let Essence::Yes(mut pos, _, _) = partition_essence(r, &packs, i, file_len) else {
            continue;
        };
        if read >= ELEMENT_KEY_PARTITIONS {
            exhaustive = false;
            break;
        }
        read += 1;
        let end = packs.get(i + 1).map_or(file_len, |n| n.at).min(file_len);
        let mut items = 0usize;
        // Whether the walk reached the end of the partition.
        let mut done = false;
        loop {
            if !klv_fits(pos, end) {
                done = true;
                break;
            }
            if items >= ELEMENT_KEY_ITEMS {
                break;
            }
            items += 1;
            let mut key = [0u8; 16];
            if r.seek(SeekFrom::Start(pos)).is_err() || r.read_exact(&mut key).is_err() {
                break;
            }
            if is_partition_key(&key) || (!is_essence_item(&key) && !is_fill_key(&key)) {
                break;
            }
            let Some((len, len_size)) = read_ber(r) else {
                break;
            };
            let Some(next) = pos
                .checked_add(16 + len_size)
                .and_then(|v| v.checked_add(len))
                .filter(|n| *n <= end)
            else {
                break;
            };
            if !is_fill_key(&key) {
                let element = if is_encrypted_triplet_key(&key) {
                    pos.checked_add(16 + len_size)
                        .and_then(|at| triplet_source(r, at, len))
                        .map(|(k, _)| k)
                } else {
                    Some(key)
                };
                match element {
                    Some(k) if !out.contains(&k) => out.push(k),
                    Some(_) => {}
                    None => exhaustive = false,
                }
            }
            pos = next;
        }
        exhaustive &= done;
    }
    (!out.is_empty()).then_some(ElementKeys {
        keys: out,
        exhaustive,
    })
}

/// Whether the first item of an essence partition of the Track File `r`
/// reads is an encrypted triplet (ST 429-6).
pub fn starts_with_encrypted_triplet<R: Read + Seek>(r: &mut R) -> bool {
    first_essence_keys(r)
        .is_some_and(|(_, keys)| keys.iter().any(|(_, k)| is_encrypted_triplet_key(k)))
}

/// Where the first essence partition of the Track File `r` reads whose
/// first item is an encrypted triplet (ST 429-6) has its essence start.
/// Only the first item of each essence partition is read, never the
/// essence item by item, so this is cheap on large or remote files.
pub fn first_item_encrypted_triplet_at<R: Read + Seek>(r: &mut R) -> Option<u64> {
    first_essence_keys(r).and_then(|(_, keys)| {
        keys.into_iter()
            .find(|(_, k)| is_encrypted_triplet_key(k))
            .map(|(at, _)| at)
    })
}

/// The resource of a Generic Stream partition (ST 410): where its value
/// starts in the file and how long it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenericStream {
    /// BodySID of the partition.
    pub body_sid: u32,
    /// Absolute offset of the value of the first item that is not fill.
    pub value_at: u64,
    /// Bytes of that value within the partition (0 when it has none).
    pub len: u64,
    /// The key of that item; `None` when the partition has none.
    pub key: Option<[u8; 16]>,
}

impl GenericStream {
    /// Whether the resource is a Generic Stream Data Element (ST 410: a
    /// key under 060e2b34.0101010x.0d010500.00000000, bytes 12 and 13 set
    /// per its Table 3), so its value is the resource itself.
    pub fn is_data_element(&self) -> bool {
        self.key.is_some_and(|k| {
            k[..4] == [0x06, 0x0e, 0x2b, 0x34]
                && k[4..6] == [0x01, 0x01]
                && k[8..11] == [0x0d, 0x01, 0x05]
        })
    }

    /// Whether the resource is in an encrypted triplet (ST 429-6), as
    /// ST 429-5 §8 allows for Ancillary Resources: its value is not the
    /// resource's bytes.
    pub fn is_encrypted(&self) -> bool {
        self.key.as_ref().is_some_and(is_encrypted_triplet_key)
    }
}

/// The Generic Stream partitions of the file and where their resources
/// are; nothing of the resources is read. `None` when the partitions
/// cannot be found without walking the essence.
pub fn generic_streams<R: Read + Seek>(r: &mut R) -> Option<Vec<GenericStream>> {
    let header_at = smpte_mxf::seek_header_partition(r).ok()?;
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let packs = partitions(r, header_at, file_len)?;
    let mut out = Vec::new();
    for (i, p) in packs.iter().enumerate().filter(|(_, p)| p.status == 0x11) {
        let end = packs.get(i + 1).map_or(file_len, |n| n.at);
        let mut pos = p.end;
        let mut stream = GenericStream {
            body_sid: p.body_sid,
            value_at: pos,
            len: 0,
            key: None,
        };
        for _ in 0..16 {
            if pos.saturating_add(17) > end {
                break;
            }
            r.seek(SeekFrom::Start(pos)).ok()?;
            let mut key = [0u8; 16];
            r.read_exact(&mut key).ok()?;
            let (len, len_size) = read_ber(r)?;
            let value_at = pos.checked_add(16 + len_size)?;
            if !is_fill_key(&key) {
                stream.value_at = value_at;
                stream.len = len.min(end.saturating_sub(value_at));
                stream.key = Some(key);
                break;
            }
            pos = value_at.checked_add(len)?;
        }
        out.push(stream);
    }
    Some(out)
}

/// Most items read after the pack of one Generic Stream partition by
/// [`generic_stream_layout`].
const GS_ITEMS_READ: usize = 16;

/// A Generic Stream partition (ST 410) as ST 429-5 §6 lays it out: what
/// follows its pack, read item by item (at most [`GS_ITEMS_READ`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericStreamPartition {
    /// Absolute offset of the partition pack key.
    pub at: u64,
    pub body_sid: u32,
    pub index_sid: u32,
    pub index_byte_count: u64,
    /// A KLV Fill item comes before the first item that is not fill.
    pub fill_before: bool,
    /// The items that are not fill, among those read.
    pub items: usize,
    /// The first item that is not fill: where its key is and the key.
    pub first: Option<(u64, [u8; 16])>,
    /// That item's fields, when it is an encrypted triplet (ST 429-6).
    pub triplet: Option<EncryptedTriplet>,
}

/// The partitions of a Track File as ST 429-5 asks about them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericStreamLayout {
    /// How many partitions the file has.
    pub partitions: usize,
    /// The BodySIDs of the partitions that are not Generic Stream
    /// partitions (0 left out).
    pub other_sids: Vec<u32>,
    /// The Generic Stream partitions, in file order.
    pub streams: Vec<GenericStreamPartition>,
    /// The index table segments of every partition that give a BodySID, as
    /// (where the segment's key is, its BodySID); a partition whose index
    /// bytes cannot be read is left out.
    pub index_body_sids: Vec<(u64, u32)>,
}

/// The Generic Stream partitions of the file `r` reads and what follows
/// each pack (its header metadata and index bytes skipped); nothing of the
/// resources is read beyond the first items of an encrypted triplet.
/// `None` when the partitions cannot be found without walking the essence.
pub fn generic_stream_layout<R: Read + Seek>(r: &mut R) -> Option<GenericStreamLayout> {
    let header_at = smpte_mxf::seek_header_partition(r).ok()?;
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let packs = partitions(r, header_at, file_len)?;
    let mut streams = Vec::new();
    let mut other_sids = Vec::new();
    let mut index_body_sids = Vec::new();
    for (i, p) in packs.iter().enumerate() {
        if let Some(segments) = index_segments(r, p, file_len) {
            index_body_sids.extend(
                segments
                    .iter()
                    .filter(|s| s.has_body_sid)
                    .map(|s| (s.at, s.body_sid)),
            );
        }
        if p.status != 0x11 {
            if p.body_sid != 0 {
                other_sids.push(p.body_sid);
            }
            continue;
        }
        let end = packs.get(i + 1).map_or(file_len, |n| n.at);
        let mut s = GenericStreamPartition {
            at: p.at,
            body_sid: p.body_sid,
            index_sid: p.index_sid,
            index_byte_count: p.index_byte_count,
            fill_before: false,
            items: 0,
            first: None,
            triplet: None,
        };
        let mut pos = p.essence_at();
        for _ in 0..GS_ITEMS_READ {
            if !klv_fits(pos, end) {
                break;
            }
            r.seek(SeekFrom::Start(pos)).ok()?;
            let mut key = [0u8; 16];
            r.read_exact(&mut key).ok()?;
            // The Random Index Pack after a last partition without a
            // footer is not an item of the partition.
            if is_rip_key(&key) {
                break;
            }
            let Some((len, len_size)) = read_ber(r) else {
                break;
            };
            let Some(value_at) = pos.checked_add(16 + len_size) else {
                break;
            };
            let next = value_at.saturating_add(len).min(end);
            if is_fill_key(&key) {
                s.fill_before |= s.items == 0;
            } else {
                s.items += 1;
                if s.first.is_none() {
                    s.first = Some((pos, key));
                    if is_encrypted_triplet_key(&key) {
                        s.triplet = triplet_fields(r, pos, value_at, next);
                    }
                }
            }
            pos = next;
        }
        streams.push(s);
    }
    Some(GenericStreamLayout {
        partitions: packs.len(),
        other_sids,
        streams,
        index_body_sids,
    })
}

/// One essence element of the essence partitions, as [`essence_elements`]
/// reads it.
#[derive(Debug, Clone, Copy)]
struct Element {
    /// Absolute offset of the element's key.
    at: u64,
    /// The type of a Generic Container element (ST 379-1 key byte 13, the
    /// 1xh and 0xh forms taken as one): 05h picture, 06h sound, 07h data,
    /// 08h compound. For an encrypted triplet (ST 429-6), the type of the
    /// plaintext element its Source Key names. `None` for keys of other
    /// forms.
    ty: Option<u8>,
    /// The Essence Element Type of a Generic Container element (key byte
    /// 15), of the plaintext element for an encrypted triplet. `None` when
    /// `ty` is.
    kind: Option<u8>,
    /// Bytes of key, length and value.
    total: u64,
    /// Bytes of the value.
    len: u64,
    /// For an encrypted triplet: the length of the plaintext element's
    /// value, its Source Length (ST 429-6), when it can be read. `total`
    /// and `len` are then those of the triplet, not of the essence.
    source_len: Option<u64>,
    /// An encrypted triplet.
    encrypted: bool,
}

/// The type an essence element key names (see [`Element::ty`]).
fn element_type(key: &[u8; 16]) -> Option<u8> {
    if key[..5] != [0x06, 0x0e, 0x2b, 0x34, 0x01] || key[8..12] != [0x0d, 0x01, 0x03, 0x01] {
        return None;
    }
    match key[12] {
        0x05 | 0x15 => Some(0x05),
        0x06 | 0x16 => Some(0x06),
        0x07 | 0x17 => Some(0x07),
        0x18 => Some(0x08),
        _ => None,
    }
}

/// The name of an element type (see [`Element::ty`]).
fn type_name(t: u8) -> &'static str {
    match t {
        0x05 => "picture",
        0x06 => "sound",
        0x07 => "data",
        _ => "compound",
    }
}

/// The elements of the Generic Container mappings whose elements are all
/// of one kind: their type (see [`Element::ty`]) and, where the mapping
/// fixes it, the Essence Element Type of their key (byte 15, see
/// [`Element::kind`]). JPEG 2000 (ST 422) and ACES (ST 2065-5) picture;
/// Broadcast Wave and AES3 audio (ST 382, 0206) sound; timed text
/// (ST 429-5) data; VBI (020d) and ANC (020e) data of ST 436-1, whose
/// elements are Frame-Wrapped VI Elements (byte 15 01h) and Frame-Wrapped
/// ANC Elements (02h). For JPEG 2000 the Content Kind of the label (its
/// byte 15) gives the wrapping, and the Essence element type of ST 422
/// (2013 and 2014 §6.1.2, 2019 and 2022 §6.1.1.2) that of the elements:
/// Clip-wrapped JPEG 2000 Picture Elements (09h) under "Cn" (02h), Not
/// Clip-wrapped ones (08h) under the frame and field wrappings "FU", "I1",
/// "I2", "F1" and "P1" (01h, 03h to 06h). `None` for
/// the other labels, among them MPEG PES (0207, ST 381), which may carry
/// picture or sound.
fn mapping_element_type(u: &[u8; 16]) -> Option<(u8, Option<u8>)> {
    if u[..4] != [0x06, 0x0e, 0x2b, 0x34] || u[8..13] != [0x0d, 0x01, 0x03, 0x01, 0x02] {
        return None;
    }
    match u[13] {
        0x0c => Some((
            0x05,
            match u[14] {
                0x02 => Some(0x09),
                0x01 | 0x03..=0x06 => Some(0x08),
                _ => None,
            },
        )),
        0x19 => Some((0x05, None)),
        0x06 => Some((0x06, None)),
        0x13 => Some((0x07, None)),
        0x0d => Some((0x07, Some(0x01))),
        0x0e => Some((0x07, Some(0x02))),
        _ => None,
    }
}

/// The name of the elements of an ST 436-1 mapping (data, `ty` 07h) or of
/// the JPEG 2000 mapping of ST 422 (picture, 05h), by the Essence Element
/// Type of their key (byte 15).
fn element_kind_name(ty: u8, kind: u8) -> String {
    match (ty, kind) {
        (0x07, 0x01) => "Frame-Wrapped VI Elements".into(),
        (0x07, 0x02) => "Frame-Wrapped ANC Elements".into(),
        (0x05, 0x08) => "Not Clip-wrapped JPEG 2000 Picture Elements".into(),
        (0x05, 0x09) => "Clip-wrapped JPEG 2000 Picture Elements".into(),
        (_, k) => format!("elements of Essence Element Type {k:02x}h"),
    }
}

/// The mapping of a label whose elements' Essence Element Type
/// [`mapping_element_type`] fixes: the JPEG 2000 mapping of ST 422 in one
/// of its wrappings, or the ST 436-1 VBI or ANC mapping.
fn mapping_name(u: &[u8; 16]) -> String {
    match (u[13], u[14]) {
        (0x0c, 0x02) => "the clip-wrapped JPEG 2000 mapping of ST 422 (\"Cn\")".into(),
        (0x0c, w) => format!(
            "the {}-wrapped JPEG 2000 mapping of ST 422 (\"{}\")",
            if w == 0x05 { "field" } else { "frame" },
            match w {
                0x01 => "FU",
                0x03 => "I1",
                0x04 => "I2",
                0x05 => "F1",
                _ => "P1",
            }
        ),
        (0x0d, _) => "the VBI mapping of ST 436-1".into(),
        _ => "the ANC mapping of ST 436-1".into(),
    }
}

/// The Generic Container multiple-wrappings label (027f), which names no
/// essence container of its own.
fn is_multiple_wrappings(u: &[u8; 16]) -> bool {
    u[..4] == [0x06, 0x0e, 0x2b, 0x34] && u[8..14] == [0x0d, 0x01, 0x03, 0x01, 0x02, 0x7f]
}

/// Whether `key` is that of an encrypted triplet (ST 429-6,
/// 060e2b34.02040101.0d010301.027e0100, any version).
pub(super) fn is_encrypted_triplet_key(key: &[u8; 16]) -> bool {
    key[..5] == [0x06, 0x0e, 0x2b, 0x34, 0x02] && key[8..14] == [0x0d, 0x01, 0x03, 0x01, 0x02, 0x7e]
}

/// The Source Key and the Source Length of the encrypted triplet whose
/// value starts at `at` and is `len` bytes long: its third and fourth
/// items, after the Context ID and the Plaintext Offset (ST 429-6). Each
/// item is BER-length prefixed. The Source Length is `None` when it cannot
/// be read.
fn triplet_source<R: Read + Seek>(r: &mut R, at: u64, len: u64) -> Option<([u8; 16], Option<u64>)> {
    r.seek(SeekFrom::Start(at)).ok()?;
    let mut used = 0u64;
    for _ in 0..2 {
        let (n, size) = read_ber(r)?;
        if n > 64 {
            return None;
        }
        r.seek(SeekFrom::Current(i64::try_from(n).ok()?)).ok()?;
        used = used.checked_add(size)?.checked_add(n)?;
    }
    let (n, size) = read_ber(r)?;
    if n != 16 || used.checked_add(size)?.checked_add(16)? > len {
        return None;
    }
    let mut key = [0u8; 16];
    r.read_exact(&mut key).ok()?;
    used = used.checked_add(size)?.checked_add(16)?;
    let source_len = (|| {
        let (n, size) = read_ber(r)?;
        if n != 8 || used.checked_add(size)?.checked_add(8)? > len {
            return None;
        }
        let mut v = [0u8; 8];
        r.read_exact(&mut v).ok()?;
        Some(u64::from_be_bytes(v))
    })();
    Some((key, source_len))
}

/// The essence elements in the essence partitions, in file order, fill
/// items, system items and the Random Index Pack left out. Only keys,
/// lengths and the Source Key of encrypted triplets are read. `None` when
/// an item runs past its partition or there are more than
/// [`MAX_ESSENCE_KLVS`] items.
fn essence_elements<R: Read + Seek>(r: &mut R, packs: &[Pack]) -> Option<Vec<Element>> {
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let mut out: Vec<Element> = Vec::new();
    let mut items = 0usize;
    for (i, p) in packs.iter().enumerate() {
        if !p.has_essence() {
            continue;
        }
        let end = packs.get(i + 1).map_or(file_len, |n| n.at);
        let mut pos = p
            .end
            .checked_add(p.header_byte_count)?
            .checked_add(p.index_byte_count)?;
        while klv_fits(pos, end) {
            items += 1;
            if items > MAX_ESSENCE_KLVS {
                return None;
            }
            r.seek(SeekFrom::Start(pos)).ok()?;
            let mut key = [0u8; 16];
            r.read_exact(&mut key).ok()?;
            let (len, len_size) = read_ber(r)?;
            // The Random Index Pack after the footer is not essence.
            if key[..4] == [0x06, 0x0e, 0x2b, 0x34]
                && key[8..14] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x11]
            {
                break;
            }
            let value_at = pos.checked_add(16 + len_size)?;
            let next = value_at.checked_add(len)?;
            if next > end {
                return None;
            }
            if !is_fill_key(&key) && !is_system_item_key(&key) {
                let encrypted = is_encrypted_triplet_key(&key);
                let typed = |k: &[u8; 16]| element_type(k).map(|t| (t, k[14]));
                let (typed, source_len) = if encrypted {
                    triplet_source(r, value_at, len).map_or((None, None), |(k, n)| (typed(&k), n))
                } else {
                    (typed(&key), None)
                };
                out.push(Element {
                    at: pos,
                    ty: typed.map(|(t, _)| t),
                    kind: typed.map(|(_, k)| k),
                    total: next - pos,
                    len,
                    source_len,
                    encrypted,
                });
            }
            pos = next;
        }
    }
    Some(out)
}

/// The types of the essence elements (see [`Element::ty`]), sorted, each
/// once.
fn element_types(elements: &[Element]) -> Vec<u8> {
    let mut types: Vec<u8> = elements.iter().filter_map(|e| e.ty).collect();
    types.sort_unstable();
    types.dedup();
    types
}

/// The edit units the index tables of the Track File `r` reads index, and
/// the index edit rate, where the essence gives them without being decoded:
/// frame-wrapped essence with index entries (Index Start Position plus the
/// entries, the highest over the segments), frame-wrapped essence with a
/// constant EditUnitByteCount (the number of its elements, when each is
/// EditUnitByteCount bytes long) and clip-wrapped uncompressed PCM audio
/// with a constant EditUnitByteCount (the length of its essence element
/// divided by it). `None` for other essence, when the segments
/// disagree on the edit rate, or when the partitions or index tables cannot
/// be read.
pub fn indexed_edit_units<R: Read + Seek>(r: &mut R) -> Option<(i64, (i64, i64))> {
    let l = read_layout(r)?;
    let labels = &l.packs.first()?.essence_containers;
    let mut rates: Vec<(i64, i64)> = l.segments.iter().filter_map(|s| s.rate).collect();
    rates.sort_unstable();
    rates.dedup();
    let [rate] = rates[..] else {
        return None;
    };
    let vbr = l.segments.iter().any(|s| !s.offsets.is_empty());
    let cbr: Vec<u32> = l
        .segments
        .iter()
        .map(|s| s.edit_unit_byte_count)
        .filter(|n| *n > 0)
        .collect();
    // Timed text is excluded explicitly, even when another label of the
    // file names a frame-wrapped mapping: byte 15 of the timed text label
    // (0213, 01h stream, 02h aux data) names the kind of data and says
    // nothing about the wrapping, and a Timed Text Track File holds one
    // clip-wrapped document (ST 429-5) whose index does not count the
    // edit units of the timeline.
    let timed_text = labels
        .iter()
        .any(|u| u[8..14] == [0x0d, 0x01, 0x03, 0x01, 0x02, 0x13]);
    if frame_wrapped(labels) && !timed_text && vbr && cbr.is_empty() {
        let n = l
            .segments
            .iter()
            .map(|s| s.start.saturating_add(s.offsets.len() as i64))
            .max()?;
        return Some((n, rate));
    }
    // Frame-wrapped constant bit rate essence: one element of
    // EditUnitByteCount bytes per edit unit.
    if frame_wrapped(labels) && !timed_text && !vbr && !cbr.is_empty() {
        let eubc = u64::from(cbr[0]);
        if cbr.iter().any(|n| u64::from(*n) != eubc) {
            return None;
        }
        // The size of an encrypted triplet is not that of the element it
        // carries, so encrypted essence is not compared.
        let elements = essence_elements(r, &l.packs)?;
        if elements.is_empty() || elements.iter().any(|e| e.encrypted || e.total != eubc) {
            return None;
        }
        return Some((i64::try_from(elements.len()).ok()?, rate));
    }
    if clip_wrapped(labels) && pcm_audio(labels) && !vbr && !cbr.is_empty() {
        let eubc = u64::from(cbr[0]);
        if cbr.iter().any(|n| u64::from(*n) != eubc) {
            return None;
        }
        let file_len = r.seek(SeekFrom::End(0)).ok()?;
        let mut lengths = Vec::new();
        for (i, p) in l.packs.iter().enumerate().filter(|(_, p)| p.has_essence()) {
            let end = l.packs.get(i + 1).map_or(file_len, |n| n.at);
            let mut pos = p
                .end
                .checked_add(p.header_byte_count)?
                .checked_add(p.index_byte_count)?;
            for _ in 0..16 {
                if !klv_fits(pos, end) {
                    break;
                }
                r.seek(SeekFrom::Start(pos)).ok()?;
                let mut key = [0u8; 16];
                r.read_exact(&mut key).ok()?;
                let (len, len_size) = read_ber(r)?;
                // Every essence element of the partition: the essence is
                // one clip only when there is one (two or more are
                // AudioEssenceNotClipWrapped, and not compared here).
                if key[..5] == [0x06, 0x0e, 0x2b, 0x34, 0x01]
                    && key[8..12] == [0x0d, 0x01, 0x03, 0x01]
                {
                    lengths.push(len);
                }
                pos = pos.checked_add(16 + len_size)?.checked_add(len)?;
            }
        }
        let [len] = lengths[..] else {
            return None;
        };
        return len
            .is_multiple_of(eubc)
            .then(|| i64::try_from(len / eubc).ok())
            .flatten()
            .map(|n| (n, rate));
    }
    None
}

/// Apply the partition and index table rules of ST 2067-5 `ed` (§5.1.1
/// items 7 and 9, §5.1.5, §5.1.6, §5.1.8, §5.2.3) to the Track File `r`
/// reads. Nothing is reported when the partitions or index tables cannot be
/// read without walking the essence.
pub fn check_essence_component<R: Read + Seek>(
    r: &mut R,
    path: &Path,
    ed: St2067_5Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let Some(l) = read_layout(r) else {
        return issues;
    };
    // `at`: the partition pack, index table segment or essence item the
    // finding is about.
    let mut add = |at: u64,
                   rule: &'static crate::diagnostics::rule::Rule<St2067_5Edition>,
                   message: &str,
                   detail: String| {
        issues.push(
            ValidationIssue::from_rule(rule, ed, message)
                .with_detail(format!("MXF {}: {detail}", path.display()))
                .with_location(Location::at_offset(path, at)),
        );
    };
    let rel = |p: &Pack| p.at - l.header_at;
    let labels = l
        .packs
        .first()
        .map(|h| h.essence_containers.clone())
        .unwrap_or_default();
    // A partition with a BodySID holds essence when an essence item
    // follows its header metadata ([`partition_essence`]; a Generic Stream
    // partition does not). Where its items cannot be walked far enough to
    // tell, it is taken as an essence partition, but not reported as
    // holding essence besides other data.
    let holds_essence: Vec<bool> = l
        .packs
        .iter()
        .zip(&l.essence)
        .map(|(p, e)| p.body_sid != 0 && e.maybe())
        .collect();
    let known_essence: Vec<bool> = l
        .packs
        .iter()
        .zip(&l.essence)
        .map(|(p, e)| p.body_sid != 0 && matches!(e, Essence::Yes(..)))
        .collect();

    // §5.2.2: one essence container label in every partition pack (the
    // header partition pack is checked by `mxf::essence`). The Generic
    // Container multiple-wrappings label is not counted. Once the header
    // partition pack is reported, the partition packs of the file are not
    // reported again.
    let label_count = |p: &Pack| {
        p.essence_containers
            .iter()
            .filter(|u| !is_multiple_wrappings(u))
            .count()
    };
    let header_reported = l.packs.first().is_some_and(|h| label_count(h) != 1);
    let not_one: Vec<(u64, String)> = l
        .packs
        .iter()
        .skip(1)
        .filter(|_| !header_reported)
        .filter_map(|p| {
            let n = label_count(p);
            (n != 1).then(|| (p.at, format!("partition at byte {} lists {n}", rel(p))))
        })
        .collect();
    if let Some((at, _)) = not_one.first() {
        let not_one: Vec<String> = not_one.iter().map(|(_, s)| s.clone()).collect();
        add(
            *at,
            &st2067_5::EssenceContainerLabelNotSingle,
            "A partition of this track file does not list one essence container label.",
            format!(
                "{}; §5.2.2: IMF Essence Components shall each specify one essence container label",
                not_one.join("; ")
            ),
        );
    }

    // §5.1.5 and §5.1.1 item 7.
    let mixed: Vec<(u64, String)> = l
        .packs
        .iter()
        .zip(&known_essence)
        .filter(|(p, _)| p.status != 0x11)
        .filter_map(|(p, e)| {
            let kinds: Vec<&str> = [
                (p.header_byte_count > 0, "header metadata"),
                (p.index_byte_count > 0, "index table"),
                (*e, "essence"),
            ]
            .into_iter()
            .filter_map(|(has, what)| has.then_some(what))
            .collect();
            (kinds.len() > 1).then(|| {
                (
                    p.at,
                    format!("partition at byte {} holds {}", rel(p), kinds.join(", ")),
                )
            })
        })
        .collect();
    if let Some((at, _)) = mixed.first() {
        add(
            *at,
            &st2067_5::PartitionMixedContent,
            "A partition of this track file holds more than one kind of data.",
            mixed
                .iter()
                .map(|(_, s)| s.as_str())
                .collect::<Vec<_>>()
                .join("; "),
        );
    }

    let essence: Vec<&Pack> = l
        .packs
        .iter()
        .zip(&holds_essence)
        .filter_map(|(p, e)| e.then_some(p))
        .collect();
    let body = |p: &&Pack| p.kind == 0x03 && p.status != 0x11;

    // §5.1.4: one essence container, so one BodySID for the essence.
    let mut sids: Vec<u32> = essence.iter().map(|p| p.body_sid).collect();
    sids.sort_unstable();
    sids.dedup();
    if sids.len() > 1 {
        // The first essence partition of another BodySID than the first.
        let at = essence
            .iter()
            .find(|p| p.body_sid != essence[0].body_sid)
            .map_or(l.header_at, |p| p.at);
        add(
            at,
            &st2067_5::InterleavedEssenceContainers,
            "This track file carries essence of more than one essence container.",
            format!(
                "essence partitions with BodySIDs {}; §5.1.4: IMF Essence Components shall not \
                 contain interleaved Generic Containers",
                sids.iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    }

    // §5.1.5 clip-wrapped structure. Timed text is clip-wrapped (ST 429-5),
    // although its label does not say so.
    if clip_wrapped(&labels) || timed_text(&labels) {
        let bodies = l.packs.iter().filter(body).count();
        let mut wrong = Vec::new();
        let index_body = l
            .packs
            .iter()
            .zip(&holds_essence)
            .any(|(p, e)| body(&p) && p.index_byte_count > 0 && !e);
        if !index_body && !l.segments.is_empty() {
            wrong.push(
                if l.segments.iter().all(|s| {
                    l.packs
                        .iter()
                        .any(|p| p.at == s.partition && p.kind == 0x04)
                }) {
                    "the index table is only in the footer partition; it also has to be in a \
                     body partition of its own (a copy in the footer, which ST 429-5 requires for \
                     timed text, is fine)"
                        .to_string()
                } else {
                    "no body partition holds the index table on its own".to_string()
                },
            );
        }
        if l.packs.last().is_none_or(|p| p.kind != 0x04) {
            wrong.push("no footer partition".to_string());
        }
        if essence.len() != 1 || essence.iter().any(|p| p.kind != 0x03) {
            wrong.push(format!(
                "essence in {} partition(s){}",
                essence.len(),
                if essence.iter().any(|p| p.kind != 0x03) {
                    ", not only in a body partition"
                } else {
                    ""
                }
            ));
        }
        if bodies > 2 {
            wrong.push(format!("{bodies} body partitions"));
        }
        if !wrong.is_empty() {
            add(
                l.header_at,
                &st2067_5::ClipWrappedPartitions,
                "This clip-wrapped track file does not have the partition structure IMF requires.",
                format!(
                    "{}; §5.1.5 requires a header partition, one body partition with the index \
                     table, one body partition with the essence and a footer partition",
                    wrong.join("; ")
                ),
            );
        }
    }

    // §5.1.1 item 9, §5.1.7: complete index tables.
    let vbr = l.segments.iter().any(|s| !s.offsets.is_empty());
    let cbr = l.segments.iter().any(|s| s.edit_unit_byte_count > 0);
    if !essence.is_empty() && l.segments.is_empty() {
        add(
            essence[0].at,
            &st2067_5::IndexTablesIncomplete,
            "This track file has no index table.",
            "essence partitions but no index table segment".into(),
        );
    } else if vbr && !cbr {
        let mut ranges: Vec<(i64, i64)> = l
            .segments
            .iter()
            .filter(|s| !s.offsets.is_empty())
            .map(|s| (s.start, s.start.saturating_add(s.offsets.len() as i64)))
            .collect();
        ranges.sort_unstable();
        let mut next = 0i64;
        let mut gaps = Vec::new();
        for (a, b) in ranges {
            if a > next {
                gaps.push(format!("{next}-{}", a - 1));
            }
            next = next.max(b);
        }
        if !gaps.is_empty() {
            let n = gaps.len();
            gaps.truncate(5);
            let at = l
                .segments
                .iter()
                .find(|s| !s.offsets.is_empty())
                .map_or(l.header_at, |s| s.at);
            add(
                at,
                &st2067_5::IndexTablesIncomplete,
                "The index tables of this track file leave edit units out.",
                format!(
                    "no index table segment indexes edit units {}{}",
                    gaps.join(", "),
                    if n > 5 {
                        format!(" (and {} more ranges)", n - 5)
                    } else {
                        String::new()
                    }
                ),
            );
        }
    }

    // §5.1.6: distributed index tables, for the first essence container.
    let mut not_distributed = false;
    let (stream, stream_segments) = main_stream(&essence, &l.segments);
    if frame_wrapped(&labels) && vbr && !cbr && stream.len() > 1 {
        let mut holders: Vec<u64> = stream_segments.iter().map(|s| s.partition).collect();
        holders.sort_unstable();
        holders.dedup();
        if let ([holder], Some(first)) = (&holders[..], stream_segments.first()) {
            not_distributed = true;
            add(
                first.at,
                &st2067_5::IndexTablesNotDistributed,
                "The index tables of this frame-wrapped track file are all in one partition.",
                format!(
                    "{} essence partitions, all indexed from the partition at byte {}",
                    stream.len(),
                    holder - l.header_at
                ),
            );
        }
    }

    // §5.1.6 Table 4 (index_strategy_frame, index_strategy_clip): the index
    // partition leads or follows the essence partition it indexes. Generic
    // Stream partitions are passed over. When all index tables are in one
    // partition (IndexTablesNotDistributed), that finding names the cause.
    if !not_distributed {
        let others: Vec<&Pack> = l.packs.iter().filter(|p| p.status != 0x11).collect();
        let mut placed: Vec<(u32, i64, i64, u64)> = Vec::new();
        let mut misplaced: Vec<(&IndexSegment, u64, i64)> = Vec::new();
        for s in &l.segments {
            let stream = stream_of(s, &essence);
            for (j, from) in indexed_partitions(s, &stream) {
                let indexed = stream[j].at;
                if s.partition == indexed {
                    // In the essence partition itself: PartitionMixedContent.
                    placed.push((s.index_sid, s.start, s.duration, indexed));
                    continue;
                }
                let Some(k) = others.iter().position(|p| p.at == indexed) else {
                    continue;
                };
                let next = others.get(k + 1).map(|p| p.at);
                let previous = k.checked_sub(1).and_then(|i| others.get(i)).map(|p| p.at);
                if next == Some(s.partition) || previous == Some(s.partition) {
                    placed.push((s.index_sid, s.start, s.duration, indexed));
                } else {
                    misplaced.push((s, indexed, from));
                }
            }
        }
        let mut apart: Vec<(u64, String)> = misplaced
            .into_iter()
            .filter(|(s, indexed, _)| {
                !placed.contains(&(s.index_sid, s.start, s.duration, *indexed))
            })
            .map(|(s, indexed, from)| {
                (
                    s.at,
                    format!(
                        "edit units from {from} are indexed in the partition at byte {}, neither \
                         just before nor just after the essence partition at byte {}",
                        s.partition.saturating_sub(l.header_at),
                        indexed.saturating_sub(l.header_at)
                    ),
                )
            })
            .collect();
        // A constant bit rate index table segment indexes the whole
        // essence, so the check above is met by one copy; Table 4 still
        // has an index partition lead or follow at each partition point.
        if frame_wrapped(&labels) && cbr && !vbr && essence.len() > 1 {
            for e in &essence {
                let Some(k) = others.iter().position(|p| p.at == e.at) else {
                    continue;
                };
                let indexes = |i: Option<usize>| {
                    i.and_then(|i| others.get(i))
                        .is_some_and(|p| p.index_byte_count > 0)
                };
                if !indexes(k.checked_sub(1)) && !indexes(Some(k + 1)) {
                    apart.push((
                        e.at,
                        format!(
                            "the essence partition at byte {} has no index partition just \
                             before or just after it",
                            e.at.saturating_sub(l.header_at)
                        ),
                    ));
                }
            }
        }
        if let Some((at, _)) = apart.first() {
            let n = apart.len();
            add(
                *at,
                &st2067_5::IndexPartitionNotAdjacent,
                "An index table of this track file is not next to the essence it indexes.",
                format!(
                    "{}{}",
                    apart[..n.min(5)]
                        .iter()
                        .map(|(_, s)| s.as_str())
                        .collect::<Vec<_>>()
                        .join("; "),
                    if n > 5 {
                        format!(" (and {} more)", n - 5)
                    } else {
                        String::new()
                    }
                ),
            );
        }
    }

    // §5.1.3: one type of essence element.
    let elements = essence_elements(r, &l.packs).unwrap_or_default();
    let types = element_types(&elements);
    if types.len() > 1 {
        // The first element of another type than the first.
        let at = elements
            .iter()
            .find(|e| e.ty.is_some() && e.ty != elements.iter().find_map(|e| e.ty))
            .map_or(l.header_at, |e| e.at);
        add(
            at,
            &st2067_5::EssenceElementTypesMixed,
            "This track file holds essence elements of more than one type.",
            format!(
                "the essence partitions hold {} elements; §5.1.3 allows one type of essence \
                 element",
                types
                    .iter()
                    .map(|t| type_name(*t))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    }
    // §5.2.2: the one label corresponds to the container the elements are
    // in. With more or fewer labels, EssenceContainerLabelNotSingle.
    let named: Vec<&[u8; 16]> = labels
        .iter()
        .filter(|u| !is_multiple_wrappings(u))
        .collect();
    if let [label] = named[..] {
        let wrong = match crate::mxf::essence::generic_container_mapping(label) {
            Some(false) => elements.iter().find(|e| e.ty.is_some()).map(|e| {
                (
                    e.at,
                    format!(
                        "the label {} names a container other than the Generic Container, while \
                         the essence is in Generic Container {} elements",
                        hex(label),
                        type_name(e.ty.unwrap_or(0))
                    ),
                )
            }),
            Some(true) => mapping_element_type(label).and_then(|(want, want_kind)| {
                let other_type = elements
                    .iter()
                    .find(|e| e.ty.is_some_and(|t| t != want))
                    .map(|e| {
                        (
                            e.at,
                            format!(
                                "the label {} names a mapping of {} elements, while the essence \
                                 holds {} elements",
                                hex(label),
                                type_name(want),
                                type_name(e.ty.unwrap_or(0))
                            ),
                        )
                    });
                // The Essence Element Type (key byte 15) the mapping fixes:
                // that of the VBI and ANC mappings of ST 436-1, and for
                // JPEG 2000 (ST 422) clip-wrapped or not, by the wrapping
                // of the label.
                let other_kind = || {
                    let want_kind = want_kind?;
                    elements
                        .iter()
                        .find(|e| e.ty == Some(want) && e.kind.is_some_and(|k| k != want_kind))
                        .map(|e| {
                            (
                                e.at,
                                format!(
                                    "the label {} names {}, whose elements are {} (key byte 15 \
                                     {want_kind:02x}h), while the essence holds {} ({:02x}h)",
                                    hex(label),
                                    mapping_name(label),
                                    element_kind_name(want, want_kind),
                                    element_kind_name(want, e.kind.unwrap_or(0)),
                                    e.kind.unwrap_or(0)
                                ),
                            )
                        })
                };
                other_type.or_else(other_kind)
            }),
            None => None,
        };
        if let Some((at, wrong)) = wrong {
            add(
                at,
                &st2067_5::EssenceContainerLabelMismatch,
                "The essence container label of this track file does not match the essence it holds.",
                format!(
                    "{wrong}; §5.2.2: the essence container label shall correspond to the essence \
                     container used"
                ),
            );
        }
    }
    let only = |t: u8| types == [t];
    let cbr_size = l
        .segments
        .iter()
        .map(|s| s.edit_unit_byte_count)
        .find(|n| *n > 0)
        .map(u64::from);

    // §5.1.1 item 4, §5.1.8: audio essence is clip-wrapped. PCM audio with
    // a frame-wrapped label is PcmAudioNotClipWrapped (mxf::essence).
    let pcm_frame_label = pcm_audio(&labels) && frame_wrapped(&labels);
    if only(0x06) && elements.len() > 1 && !pcm_frame_label {
        add(
            elements[1].at,
            &st2067_5::AudioEssenceNotClipWrapped,
            "The audio of this track file is not clip-wrapped.",
            format!(
                "the essence is in {} sound elements; a clip-wrapped file holds it in one",
                elements.len()
            ),
        );
    }

    // §5.1.1 item 5: data essence is clip-wrapped (one element) or
    // frame-wrapped (one element per edit unit).
    if only(0x07) && elements.len() > 1 {
        let indexed = l
            .segments
            .iter()
            .filter(|s| !s.offsets.is_empty())
            .map(|s| s.start.saturating_add(s.offsets.len() as i64))
            .max();
        let wrong = match (vbr && !cbr, cbr_size) {
            (true, _) => indexed
                .filter(|n| u64::try_from(*n).ok() != Some(elements.len() as u64))
                .map(|n| {
                    (
                        elements[0].at,
                        format!("the index tables index {n} edit units"),
                    )
                }),
            // An encrypted triplet is not the size of the element it
            // carries: left out.
            (false, Some(size)) => elements
                .iter()
                .find(|e| !e.encrypted && e.total != size)
                .map(|e| {
                    (
                        e.at,
                        format!(
                            "an element is {} bytes long, key and length included, not the \
                             EditUnitByteCount {size}",
                            e.total
                        ),
                    )
                }),
            (false, None) => None,
        };
        if let Some((at, wrong)) = wrong {
            add(
                at,
                &st2067_5::DataNotClipOrFrameWrapped,
                "The data essence of this track file is neither clip-wrapped nor frame-wrapped.",
                format!(
                    "the essence is in {} data elements and {wrong}; clip wrapping puts it in one \
                     element, frame wrapping in one element per edit unit",
                    elements.len()
                ),
            );
        }
    }

    // §5.1.8: variable bit rate audio has a variable bit rate index table.
    // An index table that claims a constant bit rate has to fit the essence.
    if only(0x06) && !pcm_audio(&labels) && !vbr {
        if let Some(size) = cbr_size {
            // For an encrypted element, the length of the plaintext value
            // (its Source Length); not compared when that cannot be read.
            let wrong = if let [clip] = elements[..] {
                let clip_len = if clip.encrypted {
                    clip.source_len
                } else {
                    Some(clip.len)
                };
                // The edit units the segments give: the end of the last
                // one (a segment repeated in the footer is counted once).
                let total = l
                    .segments
                    .iter()
                    .filter(|s| s.edit_unit_byte_count > 0 && s.duration > 0)
                    .map(|s| s.start.saturating_add(s.duration))
                    .max()
                    .and_then(|n| u64::try_from(n).ok())
                    .filter(|n| *n > 0);
                match (clip_len, total.and_then(|n| n.checked_mul(size))) {
                    (Some(len), Some(expected)) if expected != len => Some(format!(
                        "the essence element is {len} bytes long, not {expected} ({} edit units \
                         of {size} bytes)",
                        expected / size
                    )),
                    (Some(len), None) if !len.is_multiple_of(size) => Some(format!(
                        "the essence element is {len} bytes long, not a multiple of the \
                         EditUnitByteCount {size}"
                    )),
                    _ => None,
                }
            } else {
                elements
                    .iter()
                    .find(|e| !e.encrypted && e.total != size)
                    .map(|e| {
                        format!(
                        "an essence element is {} bytes long, key and length included, not the \
                         EditUnitByteCount {size}",
                        e.total
                    )
                    })
            };
            if let Some(wrong) = wrong {
                let at = l
                    .segments
                    .iter()
                    .find(|s| s.edit_unit_byte_count > 0)
                    .map_or(l.header_at, |s| s.at);
                add(
                    at,
                    &st2067_5::AudioIndexNotVariable,
                    "This audio track file has a constant bit rate index table, but its audio is not constant bit rate.",
                    format!("the index table gives an EditUnitByteCount of {size}; {wrong}"),
                );
            }
        }
    }

    // §5.1.8: constant bit rate audio has a calculated index table.
    if pcm_audio(&labels) && !l.segments.is_empty() && (vbr || !cbr) {
        add(
            l.segments[0].at,
            &st2067_5::AudioIndexNotCalculated,
            "The index table of this PCM audio track file is not a calculated (constant bit rate) index table.",
            "the index table segments carry index entries or no EditUnitByteCount".into(),
        );
    }

    // §5.1.5 partition_spacing: regular body partitions, of the first
    // essence container.
    let (stream, stream_segments) = main_stream(&essence, &l.segments);
    let rate = stream_segments
        .iter()
        .find_map(|s| s.rate)
        .filter(|(n, d)| *n > 0 && *d > 0);
    if frame_wrapped(&labels) && stream.len() > 2 {
        if let Some((rn, rd)) = rate {
            let positions: Option<Vec<i64>> = stream
                .iter()
                .map(|p| edit_unit_at(&stream_segments, p.body_offset))
                .collect();
            if let Some(positions) = positions {
                let secs: Vec<f64> = positions
                    .windows(2)
                    .map(|w| w[1].saturating_sub(w[0]) as f64 * rd as f64 / rn as f64)
                    .collect();
                let max = secs.iter().copied().fold(f64::MIN, f64::max);
                let min = secs.iter().copied().fold(f64::MAX, f64::min);
                if max - min >= (0.1 * max).min(1.0) {
                    add(
                        stream[1].at,
                        &st2067_5::BodyPartitionsIrregular,
                        "The body partitions of this track file are not regularly spaced.",
                        format!(
                            "body partitions (all but the last) last from {min:.2} s to {max:.2} s; \
                             §5.1.5 allows a variation of less than the smaller of 1 s and 10% \
                             of the spacing"
                        ),
                    );
                }
            }
        }
    }

    // §5.2.3: no system item.
    if let Some((p, at, k)) = l
        .packs
        .iter()
        .zip(&l.essence)
        .zip(&holds_essence)
        .filter(|(_, e)| **e)
        .find_map(|((p, e), _)| match e {
            Essence::Yes(at, k, _) if is_system_item_key(k) => Some((p, *at, *k)),
            _ => None,
        })
    {
        add(
            at,
            &st2067_5::SystemItemPresent,
            "This track file has a Generic Container system item.",
            format!(
                "the essence partition at byte {} starts with the system item {}",
                rel(p),
                hex(&k)
            ),
        );
    }
    issues
}

/// Whether `k`, an item of a partition after its header metadata, is
/// essence (KLV Fill aside, which [`partition_essence`] passes over): an
/// SMPTE key that is not a set or pack of the MXF file structure
/// (partition packs, primer, index table segments, Random Index Pack), of
/// the header metadata or of descriptive metadata (060e2b34.xxxxxxxx.0d0101,
/// 0d0102, 0d0104).
fn is_essence_item(k: &[u8; 16]) -> bool {
    k[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && !(k[8..10] == [0x0d, 0x01] && matches!(k[10], 0x01 | 0x02 | 0x04))
}

/// Whether partition `i` of `l` holds essence, for the ST 377-1 rules: a
/// header or body partition, not a Generic Stream partition, with an
/// essence item after its header metadata ([`partition_essence`]).
fn holds_essence(l: &Layout, i: usize) -> Essence {
    if matches!(l.packs[i].kind, 0x02 | 0x03) {
        l.essence[i]
    } else {
        Essence::No
    }
}

/// The kind of partition `p` is, as findings name it.
fn kind_name(p: &Pack) -> &'static str {
    match (p.kind, p.status) {
        (0x02, _) => "header",
        (0x03, 0x11) => "Generic Stream",
        (0x03, _) => "body",
        _ => "footer",
    }
}

/// The first five of `items`, joined, and how many more there are.
fn first_five(items: &[String]) -> String {
    let n = items.len();
    let mut out = items[..n.min(5)].join("; ");
    if n > 5 {
        out.push_str(&format!(" (and {} more)", n - 5));
    }
    out
}

/// The bytes of the essence of a partition, from `start` (where its
/// essence starts) to `end` (the next partition pack): all of them, and
/// those up to the end of the last KLV item that is not KLV Fill. `None`
/// when the KLV items of the partition (`walk`) do not end at `end`
/// exactly, or scans of the essence are off.
fn container_bytes(walk: &PartitionWalk, start: u64, end: u64) -> Option<(u64, u64)> {
    (walk.complete && start <= end)
        .then(|| (end - start, walk.data_end.max(start).min(end) - start))
}

/// A finding of [`pack_values`]: where, the rule, the message and the
/// detail.
type PackFinding = (
    u64,
    &'static crate::diagnostics::rule::Rule<St377_1Edition>,
    String,
    String,
);

/// ST 377-1 §6.2.5, §6.2.6, §6.2.7, §7.1, §7.4.2 and §11.2.1 on the
/// partition packs and index table segments of `l`: one header partition,
/// the footer last, the pack keys, versions and Operational Patterns,
/// FooterPartition, BodySID, IndexSID and BodyOffset. Checked only when
/// the first partition is a header partition.
fn pack_values(
    l: &Layout,
    walks: &[PartitionWalk],
    file_len: u64,
    index_count_wrong: &[u64],
    ed: St377_1Edition,
) -> Vec<PackFinding> {
    let mut out: Vec<PackFinding> = Vec::new();
    let rel = |p: &Pack| p.at - l.header_at;
    let packs = &l.packs;
    let Some(h) = packs
        .first()
        .filter(|h| h.at == l.header_at && h.kind == 0x02)
    else {
        return out;
    };
    let generic_stream = |p: &Pack| p.kind == 0x03 && p.status == 0x11;
    let essence: Vec<Essence> = (0..packs.len()).map(|i| holds_essence(l, i)).collect();

    // §6.2.5: one header partition.
    if let Some(p) = packs[1..].iter().find(|p| p.kind == 0x02) {
        let at: Vec<String> = packs
            .iter()
            .filter(|p| p.kind == 0x02)
            .map(|p| rel(p).to_string())
            .collect();
        out.push((
            p.at,
            &st377_1::HeaderPartitionNotSingle,
            "This MXF file has more than one header partition.".into(),
            format!(
                "header partition packs at bytes {}; §6.2.5: an MXF file has one header partition only",
                at.join(", ")
            ),
        ));
    }

    // §6.2.7: at most one footer partition, and it is the last.
    let last = packs.len() - 1;
    let footers: Vec<usize> = (0..packs.len())
        .filter(|i| packs[*i].kind == 0x04)
        .collect();
    if let Some(&i) = footers.iter().find(|i| **i != last) {
        let next = &packs[i + 1];
        out.push((
            packs[i].at,
            &st377_1::FooterPartitionNotLast,
            "A footer partition of this MXF file is not its last partition.".into(),
            format!(
                "the footer partition at byte {} is followed by the {} partition at byte {} ({} footer partition(s)); §6.2.7: the footer partition is the last partition, and there is at most one",
                rel(&packs[i]),
                kind_name(next),
                rel(next),
                footers.len()
            ),
        ));
    }

    // §7.1 Table 4 with Tables 6 to 8: the partition pack keys. An Open
    // footer with header metadata is ST 2067-5 FooterNotClosedComplete.
    // Byte 15 of a body partition pack may take values other MXF standards
    // define (§7.1): one imferno does not know is PartitionStatusUnknown.
    let unknown_status = |p: &Pack| p.kind == 0x03 && !matches!(p.status, 0x01..=0x04 | 0x11);
    let bad_keys: Vec<(u64, String)> = packs
        .iter()
        .filter(|p| {
            let status = match p.kind {
                0x04 => {
                    matches!(p.status, 0x02 | 0x04)
                        || (p.header_byte_count > 0 && matches!(p.status, 0x01 | 0x03))
                }
                0x03 => true,
                _ => matches!(p.status, 0x01..=0x04),
            };
            p.key[6] != 0x01 || p.key[15] != 0x00 || !status
        })
        .map(|p| {
            (
                p.at,
                format!(
                    "the {} partition pack at byte {} has the key {}",
                    kind_name(p),
                    rel(p),
                    hex(&p.key)
                ),
            )
        })
        .collect();
    if let Some((at, _)) = bad_keys.first() {
        let list: Vec<String> = bad_keys.iter().map(|(_, s)| s.clone()).collect();
        out.push((
            *at,
            &st377_1::PartitionPackKeyInvalid,
            "A partition pack key of this MXF file has a value the standard does not allow.".into(),
            format!(
                "{}; §7.1 Table 4: byte 7 is 01h and byte 16 00h; byte 15 is 01h-04h for a header partition pack (Table 6), 02h or 04h for a footer partition pack (Table 8)",
                first_five(&list)
            ),
        ));
    }
    let unknown: Vec<(u64, String)> = packs
        .iter()
        .filter(|p| p.key[6] == 0x01 && p.key[15] == 0x00 && unknown_status(p))
        .map(|p| {
            (
                p.at,
                format!(
                    "the body partition pack at byte {} has Partition Status {:02x}h",
                    rel(p),
                    p.status
                ),
            )
        })
        .collect();
    if let Some((at, _)) = unknown.first() {
        let list: Vec<String> = unknown.iter().map(|(_, s)| s.clone()).collect();
        out.push((
            *at,
            &st377_1::PartitionStatusUnknown,
            "A body partition pack key of this MXF file gives a partition status imferno does not know.".into(),
            format!(
                "{}; §7.3.1 Table 7: byte 15 is 01h-04h; §7.1: other MXF standards may define more values (ST 410 defines 11h)",
                first_five(&list)
            ),
        ));
    }

    // §7.1: Major and Minor Version, the same in every partition pack.
    let other_version: Vec<(u64, String)> = packs[1..]
        .iter()
        .filter(|p| (p.major, p.minor) != (h.major, h.minor))
        .map(|p| {
            (
                p.at,
                format!(
                    "{} partition at byte {}: {}.{}",
                    kind_name(p),
                    rel(p),
                    p.major,
                    p.minor
                ),
            )
        })
        .collect();
    if let Some((at, _)) = other_version.first() {
        let list: Vec<String> = other_version.iter().map(|(_, s)| s.clone()).collect();
        out.push((
            *at,
            &st377_1::PartitionVersionMismatch,
            "The partition packs of this MXF file give different MXF versions.".into(),
            format!(
                "header partition pack {}.{}; {}; §7.1: Major Version and Minor Version are the same in every partition pack",
                h.major,
                h.minor,
                first_five(&list)
            ),
        ));
    }
    if h.major != 1 {
        out.push((
            h.at,
            &st377_1::PartitionMajorVersion,
            format!(
                "The header partition pack of this MXF file gives MXF major version {}, not 1.",
                h.major
            ),
            format!(
                "Major Version {:04x}h; §7.1 Table 5: it is set to 0001h",
                h.major
            ),
        ));
    }
    if h.minor != 3 {
        let rewrite = if matches!(ed, St377_1Edition::V2011) {
            "§5.2.3"
        } else {
            "§6.5"
        };
        out.push((
            h.at,
            &st377_1::PartitionMinorVersion,
            format!(
                "The header partition pack of this MXF file gives MXF minor version {}, not 3.",
                h.minor
            ),
            format!(
                "Minor Version {:04x}h; §7.1 Table 5: it is set to 0003h ({rewrite}: a rewritten SMPTE 377M-2004 file may keep 0002h)",
                h.minor
            ),
        ));
    }

    // §7.1: the Operational Pattern of the file in every partition pack.
    // A pack that is not OP1a is ST 2067-2 OperationalPatternNotOP1A.
    let is_op1a = crate::mxf::essence::is_op1a;
    if is_op1a(&h.op) {
        let same = |a: &[u8; 16], b: &[u8; 16]| a[..7] == b[..7] && a[8..] == b[8..];
        let other: Vec<(u64, String)> = packs[1..]
            .iter()
            .filter(|p| is_op1a(&p.op) && !same(&p.op, &h.op))
            .map(|p| {
                (
                    p.at,
                    format!(
                        "{} partition at byte {}: {}",
                        kind_name(p),
                        rel(p),
                        hex(&p.op)
                    ),
                )
            })
            .collect();
        if let Some((at, _)) = other.first() {
            let list: Vec<String> = other.iter().map(|(_, s)| s.clone()).collect();
            out.push((
                *at,
                &st377_1::PartitionOperationalPatternMismatch,
                "A partition pack of this MXF file names another operational pattern than its header partition pack.".into(),
                format!(
                    "header partition pack {}; {}; §7.1: the Operational Pattern item is the UL of the operational pattern of the file",
                    hex(&h.op),
                    first_five(&list)
                ),
            ));
        }
    }

    // §7.1 with §7.2.2, §7.3.2 and §7.4.2: FooterPartition, when the file
    // has one footer partition and it is the last.
    if footers == [last] {
        let f = &packs[last];
        let footer_at = rel(f);
        let mut wrong: Vec<(u64, String)> = Vec::new();
        let mut zero: Vec<(u64, String)> = Vec::new();
        if f.footer != footer_at {
            wrong.push((
                f.at,
                format!("the footer partition pack gives {}", f.footer),
            ));
        }
        for p in packs[..last]
            .iter()
            .filter(|p| matches!(p.kind, 0x02 | 0x03) && !generic_stream(p))
        {
            if p.footer == footer_at {
                continue;
            }
            let closed = matches!(p.status, 0x02 | 0x04);
            let text = format!(
                "the {} {} partition pack at byte {} gives {}",
                if closed { "Closed" } else { "Open" },
                kind_name(p),
                rel(p),
                p.footer
            );
            // 0 in a Closed pack: wrong in the 2011 text, contested after
            // Amendment 2:2012.
            if p.footer != 0 || (closed && matches!(ed, St377_1Edition::V2011)) {
                wrong.push((p.at, text));
            } else if closed {
                zero.push((p.at, text));
            }
        }
        if let Some((at, _)) = wrong.first() {
            let list: Vec<String> = wrong.iter().map(|(_, s)| s.clone()).collect();
            let rules = if matches!(ed, St377_1Edition::V2011) {
                "§7.2.2 and §7.3.2: a Closed header or body partition pack gives the footer's offset, an Open one the offset or 0"
            } else {
                "§7.2.2 and §7.3.2: a header or body partition pack gives the footer's offset or 0"
            };
            out.push((
                *at,
                &st377_1::FooterPartitionOffset,
                "A partition pack of this MXF file gives a wrong offset for the footer partition.".into(),
                format!(
                    "{}; the footer partition is at byte {footer_at}; §7.1: FooterPartition is the byte offset of the footer partition; {rules}; §7.4.2: the footer partition pack gives its own offset",
                    first_five(&list)
                ),
            ));
        }
        if let Some((at, _)) = zero.first() {
            let list: Vec<String> = zero.iter().map(|(_, s)| s.clone()).collect();
            out.push((
                *at,
                &st377_1::ClosedPartitionFooterPartitionZero,
                "A closed partition pack of this MXF file does not give the offset of the footer partition.".into(),
                format!(
                    "{}; the footer partition is at byte {footer_at}; §6.2.7: any Closed partition pack gives the footer partition in a non-zero FooterPartition, while §7.2.2 and §7.3.2 allow 0",
                    first_five(&list)
                ),
            ));
        }
    }

    // §7.4.2: no BodySID and no BodyOffset in the footer partition pack.
    if let Some(f) = packs
        .iter()
        .find(|p| p.kind == 0x04 && (p.body_sid != 0 || p.body_offset != 0))
    {
        out.push((
            f.at,
            &st377_1::FooterPartitionBodyNotZero,
            "The footer partition pack of this MXF file gives a BodySID or a BodyOffset.".into(),
            format!(
                "footer partition at byte {}: BodySID {}, BodyOffset {}; §7.4.2: both are zero, as a footer holds no essence container",
                rel(f),
                f.body_sid,
                f.body_offset
            ),
        ));
    }

    // §7.1: BodySID is zero exactly when the partition holds no essence.
    let mut without: Vec<(u64, String)> = Vec::new();
    let mut missing: Vec<(u64, String)> = Vec::new();
    for (i, p) in packs.iter().enumerate() {
        if !matches!(p.kind, 0x02 | 0x03) || generic_stream(p) {
            continue;
        }
        if essence[i] == Essence::No && p.body_sid != 0 {
            without.push((
                p.at,
                format!(
                    "the {} partition at byte {} gives BodySID {}",
                    kind_name(p),
                    rel(p),
                    p.body_sid
                ),
            ));
        }
        if let (Essence::Yes(at, k, _), 0) = (essence[i], p.body_sid) {
            missing.push((
                p.at,
                format!(
                    "the {} partition at byte {} holds the essence item {} at byte {}",
                    kind_name(p),
                    rel(p),
                    hex(&k),
                    at.saturating_sub(l.header_at)
                ),
            ));
        }
    }
    if let Some((at, _)) = without.first() {
        let list: Vec<String> = without.iter().map(|(_, s)| s.clone()).collect();
        out.push((
            *at,
            &st377_1::BodySidWithoutEssence,
            "A partition pack of this MXF file gives a BodySID, but no essence follows it.".into(),
            format!(
                "{}; §7.1: BodySID is zero when the partition holds no essence container data",
                first_five(&list)
            ),
        ));
    }
    if let Some((at, _)) = missing.first() {
        let list: Vec<String> = missing.iter().map(|(_, s)| s.clone()).collect();
        out.push((
            *at,
            &st377_1::EssenceWithoutBodySid,
            "Essence follows a partition pack of this MXF file whose BodySID is 0.".into(),
            format!(
                "{}, with BodySID 0; §7.1: BodySID names the essence container of the partition and is zero only without essence",
                first_five(&list)
            ),
        ));
    }

    // §7.1, §6.2.1: the IndexSID of a partition pack is that of its index
    // table segments, and zero without them.
    let mut other_index: Vec<(u64, String)> = Vec::new();
    // A partition whose IndexByteCount is IndexByteCountMismatch: the
    // segments read by it are not those of the partition.
    for p in packs.iter().filter(|p| !index_count_wrong.contains(&p.at)) {
        let segments: Vec<&IndexSegment> =
            l.segments.iter().filter(|s| s.partition == p.at).collect();
        if segments.is_empty() {
            if p.index_sid != 0 {
                other_index.push((
                    p.at,
                    format!(
                        "the {} partition at byte {} gives IndexSID {} and holds no index table segment",
                        kind_name(p),
                        rel(p),
                        p.index_sid
                    ),
                ));
            }
            continue;
        }
        let mut sids: Vec<u32> = segments
            .iter()
            .filter(|s| s.has_index_sid && s.index_sid != p.index_sid)
            .map(|s| s.index_sid)
            .collect();
        sids.sort_unstable();
        sids.dedup();
        if !sids.is_empty() {
            other_index.push((
                p.at,
                format!(
                    "the {} partition at byte {} gives IndexSID {}, its index table segments {}",
                    kind_name(p),
                    rel(p),
                    p.index_sid,
                    sids.iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
    }
    if let Some((at, _)) = other_index.first() {
        let list: Vec<String> = other_index.iter().map(|(_, s)| s.clone()).collect();
        out.push((
            *at,
            &st377_1::PartitionIndexSidMismatch,
            "A partition pack of this MXF file gives another IndexSID than the index table segments it holds.".into(),
            format!(
                "{}; §7.1: IndexSID is the Stream ID of the index table segments of the partition, zero when it has none",
                first_five(&list)
            ),
        ));
    }

    // §11.2.1: every index table segment gives its IndexSID and BodySID.
    let no_sid: Vec<(u64, String)> = l
        .segments
        .iter()
        .filter(|s| !s.has_index_sid || !s.has_body_sid)
        .map(|s| {
            let what = match (s.has_index_sid, s.has_body_sid) {
                (false, false) => "IndexSID and no BodySID",
                (false, true) => "IndexSID",
                _ => "BodySID",
            };
            (
                s.at,
                format!(
                    "the index table segment at byte {} has no {what}",
                    s.at.saturating_sub(l.header_at)
                ),
            )
        })
        .collect();
    if let Some((at, _)) = no_sid.first() {
        let list: Vec<String> = no_sid.iter().map(|(_, s)| s.clone()).collect();
        out.push((
            *at,
            &st377_1::IndexSegmentStreamIdMissing,
            "An index table segment of this MXF file does not say which index table or essence container it belongs to.".into(),
            format!(
                "{}; §11.2.1: every index table segment gives its IndexSID and the BodySID it indexes",
                first_five(&list)
            ),
        ));
    }

    // §7.1: BodyOffset, per BodySID, follows the essence before it.
    let mut sids: Vec<u32> = Vec::new();
    for (i, p) in packs.iter().enumerate() {
        if essence[i].maybe() && p.body_sid != 0 && !sids.contains(&p.body_sid) {
            sids.push(p.body_sid);
        }
    }
    let stream = |sid: u32| -> Vec<usize> {
        (0..packs.len())
            .filter(|i| essence[*i].maybe() && packs[*i].body_sid == sid)
            .collect()
    };
    let mut discontinuous: Vec<(u64, String)> = Vec::new();
    for &sid in &sids {
        let parts = stream(sid);
        let first = &packs[parts[0]];
        if first.body_offset != 0 {
            discontinuous.push((
                first.at,
                format!(
                    "the first essence partition of BodySID {sid}, at byte {}, gives BodyOffset {}",
                    rel(first),
                    first.body_offset
                ),
            ));
        }
        for w in parts.windows(2) {
            let (a, b) = (&packs[w[0]], &packs[w[1]]);
            let end = packs.get(w[0] + 1).map_or(file_len, |n| n.at);
            let start = match essence[w[0]] {
                Essence::Yes(.., start) => start,
                _ => a.essence_at(),
            };
            let Some((all, no_fill)) = walks
                .get(w[0])
                .and_then(|walk| container_bytes(walk, start, end))
            else {
                continue;
            };
            if [all, no_fill]
                .iter()
                .any(|n| a.body_offset.checked_add(*n) == Some(b.body_offset))
            {
                continue;
            }
            discontinuous.push((
                b.at,
                format!(
                    "the essence partition at byte {} gives BodyOffset {}; the one before it, at byte {}, gives {} and holds {all} bytes of essence{}",
                    rel(b),
                    b.body_offset,
                    rel(a),
                    a.body_offset,
                    if no_fill == all {
                        String::new()
                    } else {
                        format!(" ({no_fill} without the KLV Fill at its end)")
                    }
                ),
            ));
        }
    }
    if let Some((at, _)) = discontinuous.first() {
        let list: Vec<String> = discontinuous.iter().map(|(_, s)| s.clone()).collect();
        out.push((
            *at,
            &st377_1::BodyOffsetDiscontinuous,
            "A partition pack of this MXF file gives a wrong BodyOffset for its essence.".into(),
            format!(
                "{}; §7.1: BodyOffset is the byte offset of the partition's essence from the start of its essence container",
                first_five(&list)
            ),
        ));
    }

    // §6.2.6: essence partitions start on an edit unit boundary, from the
    // Index Entries of frame-wrapped variable bit rate essence.
    if discontinuous.is_empty()
        && frame_wrapped(&h.essence_containers)
        && l.segments.iter().all(|s| s.edit_unit_byte_count == 0)
    {
        let mut off: Vec<(u64, String)> = Vec::new();
        for &sid in &sids {
            // (edit unit, stream offset), in edit unit order.
            let mut units: Vec<(i64, u64)> = l
                .segments
                .iter()
                .filter(|s| !s.has_body_sid || s.body_sid == sid)
                .flat_map(|s| {
                    s.offsets
                        .iter()
                        .enumerate()
                        .map(move |(i, o)| (s.start.saturating_add(i as i64), *o))
                })
                .collect();
            units.sort_unstable();
            units.dedup_by_key(|u| u.0);
            // (first stream offset, next edit unit's, edit unit) of each
            // edit unit whose next one the index gives, in edit unit order.
            let spans: Vec<(u64, u64, i64)> = units
                .windows(2)
                .filter(|w| w[1].0 == w[0].0.saturating_add(1) && w[0].1 < w[1].1)
                .map(|w| (w[0].1, w[1].1, w[0].0))
                .collect();
            // Stream offsets that grow with the edit units (as they do in
            // any index of one stream) make the spans disjoint and sorted,
            // so the span of an offset is found by binary search.
            let ordered = spans.windows(2).all(|w| w[0].1 <= w[1].0);
            let inside = |x: u64| -> Option<(u64, u64, i64)> {
                if ordered {
                    let n = spans.partition_point(|s| s.0 < x);
                    spans[..n].last().filter(|s| x < s.1).copied()
                } else {
                    spans.iter().find(|s| s.0 < x && x < s.1).copied()
                }
            };
            for i in stream(sid) {
                let p = &packs[i];
                if let Some((from, to, unit)) = inside(p.body_offset) {
                    off.push((
                        p.at,
                        format!(
                            "the essence partition at byte {} gives BodyOffset {}, inside edit unit {unit} (stream offsets {from} to {to})",
                            rel(p),
                            p.body_offset,
                        ),
                    ));
                }
            }
        }
        if let Some((at, _)) = off.first() {
            let list: Vec<String> = off.iter().map(|(_, s)| s.clone()).collect();
            out.push((
                *at,
                &st377_1::BodyPartitionNotOnEditUnit,
                "An essence partition of this MXF file does not start on an edit unit boundary.".into(),
                format!(
                    "{}; §6.2.6: essence container segments in body partitions start and end on edit unit boundaries",
                    first_five(&list)
                ),
            ));
        }
    }
    out
}

/// ST 377-1 §9.4.3 and §6.2.1: the BodySID and IndexSID the Essence
/// Container Data sets link (`linked`: (BodySID, IndexSID) of each, as
/// read from the header metadata) against the partitions that hold
/// essence and the index table segments. Not checked when a set lacks
/// either value, gives 0 or gives one value for both (ST 2067-5
/// EssenceContainerDataStreamIds), when
/// the essence partitions carry more than one BodySID (ST 2067-5
/// InterleavedEssenceContainers), or when the partitions cannot be read.
pub fn check_essence_container_data_sids<R: Read + Seek>(
    r: &mut R,
    linked: &[(Option<u32>, Option<u32>)],
    path: &Path,
    ed: St377_1Edition,
) -> Vec<ValidationIssue> {
    let pairs: Option<Vec<(u32, u32)>> = linked
        .iter()
        .map(|(b, i)| {
            Some((
                b.filter(|v| *v != 0)?,
                i.filter(|v| *v != 0 && Some(*v) != *b)?,
            ))
        })
        .collect();
    let Some(pairs) = pairs.filter(|p| !p.is_empty()) else {
        return Vec::new();
    };
    let Some(l) = read_layout(r) else {
        return Vec::new();
    };
    let mut body: Vec<(u64, u32)> = Vec::new();
    for i in 0..l.packs.len() {
        if holds_essence(&l, i).maybe() && l.packs[i].body_sid != 0 {
            body.push((l.packs[i].at, l.packs[i].body_sid));
        }
    }
    let mut sids: Vec<u32> = body.iter().map(|(_, s)| *s).collect();
    sids.sort_unstable();
    sids.dedup();
    if sids.len() > 1 {
        return Vec::new();
    }
    let mut wrong: Vec<(u64, String)> = Vec::new();
    for (at, sid) in &body {
        if !pairs.iter().any(|(b, _)| b == sid) {
            wrong.push((
                *at,
                format!(
                    "the essence partition at byte {} gives BodySID {sid}",
                    at - l.header_at
                ),
            ));
            break;
        }
    }
    if !sids.is_empty() {
        for (b, _) in pairs.iter().filter(|(b, _)| !sids.contains(b)) {
            wrong.push((
                l.header_at,
                format!("an Essence Container Data set gives BodySID {b}, which no essence partition carries"),
            ));
        }
    }
    // §6.2.1: the (BodySID, IndexSID) of each index table segment is a
    // pair a set links. A segment whose BodySID no set gives, when an
    // essence partition with that BodySID is reported above, is that
    // finding.
    let mut unlinked: Vec<(u64, String)> = Vec::new();
    let mut seen: Vec<(u32, u32)> = Vec::new();
    for s in l
        .segments
        .iter()
        .filter(|s| s.has_index_sid && s.has_body_sid)
    {
        let pair = (s.body_sid, s.index_sid);
        if pairs.contains(&pair) || seen.contains(&pair) {
            continue;
        }
        if !wrong.is_empty() && !pairs.iter().any(|(b, _)| *b == s.body_sid) {
            continue;
        }
        seen.push(pair);
        unlinked.push((
            s.at,
            format!(
                "the index table segment at byte {} gives IndexSID {} for BodySID {}",
                s.at - l.header_at,
                s.index_sid,
                s.body_sid
            ),
        ));
    }
    let linked: Vec<String> = pairs
        .iter()
        .map(|(b, i)| format!("BodySID {b} with IndexSID {i}"))
        .collect();
    let mut out = Vec::new();
    if !wrong.is_empty() {
        let list: Vec<String> = wrong.iter().map(|(_, s)| s.clone()).collect();
        out.push(
            ValidationIssue::from_rule(
                &st377_1::EssenceContainerDataSidMismatch,
                ed,
                "The Essence Container Data of this MXF file does not name the BodySID its essence partitions use.",
            )
            .with_detail(format!(
                "MXF {}: {}; the Essence Container Data links {}; §9.4.3: its BodySID identifies the partitions holding the essence container",
                path.display(),
                first_five(&list),
                linked.join(", ")
            ))
            // At the Essence Container Data set, one side of every
            // comparison.
            .with_location(Location::mxf_set(path, "EssenceData")),
        );
    }
    if !unlinked.is_empty() {
        let list: Vec<String> = unlinked.iter().map(|(_, s)| s.clone()).collect();
        out.push(
            ValidationIssue::from_rule(
                &st377_1::EssenceContainerDataIndexSidMismatch,
                ed,
                "The Essence Container Data of this MXF file does not link the IndexSID its index table segments use with their BodySID.",
            )
            .with_detail(format!(
                "MXF {}: {}; the Essence Container Data links {}; §6.2.1: the Essence Container Data set links the IndexSID of the index table with the BodySID of the essence container",
                path.display(),
                first_five(&list),
                linked.join(", ")
            ))
            .with_location(Location::mxf_set(path, "EssenceData")),
        );
    }
    out
}

/// ST 377-1 §7.1 on every partition pack found: ThisPartition is the
/// offset of the partition; §7.2.2: the PreviousPartition of the header
/// partition pack is zero. Skipped when the partitions cannot be read.
pub fn check_partition_packs<R: Read + Seek>(
    r: &mut R,
    path: &Path,
    ed: St377_1Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    // `at`: the partition pack, KLV item or Random Index Pack the finding
    // is about.
    let mut add = |at: u64,
                   rule: &'static crate::diagnostics::rule::Rule<St377_1Edition>,
                   message: &str,
                   detail: String| {
        issues.push(
            ValidationIssue::from_rule(rule, ed, message)
                .with_detail(format!("MXF {}: {detail}", path.display()))
                .with_location(Location::at_offset(path, at)),
        );
    };
    let file_len = r.seek(SeekFrom::End(0)).unwrap_or(0);
    let Ok(header_at) = smpte_mxf::seek_header_partition(r) else {
        return issues;
    };
    // The Random Index Pack, read once.
    let rip = rip_entries(r, header_at, file_len);
    let rip_at = rip_at(r, file_len).unwrap_or(header_at);
    let bad: Vec<String> = rip
        .iter()
        .flatten()
        .filter(|e| e.pack.is_none())
        .take(8)
        .map(|e| e.rel.to_string())
        .collect();
    if !bad.is_empty() {
        add(
            rip_at,
            &st377_1::RandomIndexPackOffset,
            "The Random Index Pack of this MXF file gives an offset where no partition pack starts.",
            format!(
                "byte offsets {}; §12.2: each pair relates the Byte Offset of the first byte of the key of a Partition Pack to its BodySID, and no valid partition pack (key and value) starts there",
                bad.join(", ")
            ),
        );
    }
    // §12.2: the pairs in ascending offset order. An offset where no
    // partition pack starts is RandomIndexPackOffset only.
    let unordered: Vec<String> = rip
        .iter()
        .flatten()
        .filter(|e| e.pack.is_some())
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|w| w[1].rel <= w[0].rel)
        .take(5)
        .map(|w| format!("byte offset {} after {}", w[1].rel, w[0].rel))
        .collect();
    if !unordered.is_empty() {
        add(
            rip_at,
            &st377_1::RandomIndexPackOrder,
            "The Random Index Pack of this MXF file does not list the partitions in file order.",
            format!(
                "{}; §12.2: the pairs are stored in ascending Byte Offset order",
                unordered.join("; ")
            ),
        );
    }
    // The partitions and what they hold, read before anything about them
    // is reported: a Random Index Pack entry that gives the BodySID its
    // partition pack should give is not reported against the RIP.
    let indexed = rip_packs(rip.as_deref());
    let via_rip = indexed.is_some();
    let found = partitions_with(r, header_at, file_len, indexed);
    let layout = found
        .clone()
        .and_then(|packs| layout_of(r, header_at, file_len, packs));
    let pack_is_wrong = |p: &Pack, rip_sid: u32| {
        let Some(l) = &layout else {
            return false;
        };
        let Some(i) = l.packs.iter().position(|q| q.at == p.at) else {
            return false;
        };
        match p.kind {
            // FooterPartitionBodyNotZero.
            0x04 => rip_sid == 0,
            // EssenceWithoutBodySid and BodySidWithoutEssence.
            0x02 | 0x03 if p.status != 0x11 => {
                let essence = match holds_essence(l, i) {
                    Essence::Yes(..) => true,
                    Essence::No => false,
                    // Neither rule is reported.
                    Essence::Unknown => return false,
                };
                essence == (rip_sid != 0) && (p.body_sid != 0) != (rip_sid != 0)
            }
            _ => false,
        }
    };
    // §12.2: each pair relates the offset of a partition pack to the
    // BodySID in that partition.
    let other_sid: Vec<String> = rip
        .iter()
        .flatten()
        .filter_map(|e| {
            let p = e.pack.as_ref()?;
            (p.body_sid != e.body_sid && !pack_is_wrong(p, e.body_sid)).then(|| {
                format!(
                    "the entry for the partition at byte {} gives BodySID {}, its partition pack {}",
                    e.rel, e.body_sid, p.body_sid
                )
            })
        })
        .collect();
    if !other_sid.is_empty() {
        let n = other_sid.len();
        add(
            rip_at,
            &st377_1::RandomIndexPackBodySid,
            "The Random Index Pack of this MXF file gives a partition another BodySID than its partition pack.",
            format!(
                "{}{}; §12.2: each pair relates the Byte Offset of a Partition Pack to the BodySID in that Partition",
                other_sid[..n.min(5)].join("; "),
                if n > 5 {
                    format!(" (and {} more)", n - 5)
                } else {
                    String::new()
                }
            ),
        );
    }
    let Some(packs) = found else {
        return issues;
    };
    // The walk borrows the index table segments the layout read.
    let known = layout.as_ref().map_or(&[][..], |l| &l.segments[..]);
    let mut walks = walk_partitions(r, &packs, file_len, known);
    // §6.3, §6.4 and §7.1 on the items of each partition; §11 on the index
    // table segments among them.
    let klv = klv_index::klv_findings(&packs, &walks, header_at);
    let labels = packs
        .first()
        .map(|h| h.essence_containers.clone())
        .unwrap_or_default();
    let index = klv_index::index_findings(&packs, &walks, header_at, &labels);
    // What only those findings need.
    for w in &mut walks {
        w.release();
    }
    let overrun: Vec<(u64, u64, u64)> = walks.iter().filter_map(|w| w.overrun).take(8).collect();
    if let Some((at, ..)) = overrun.first() {
        add(
            *at,
            &st377_1::KlvLengthOverrun,
            "A KLV item of this MXF file declares a length that runs past the next partition or the end of the file.",
            format!(
                "{}; §6.3.1: an MXF file is a contiguous sequence of KLV packets",
                overrun
                    .iter()
                    .map(|(at, len, end)| format!(
                        "item at byte {} declares {len} bytes, past byte {}",
                        at - header_at,
                        end - header_at
                    ))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        );
    }
    for (at, rule, message, detail) in klv.findings.into_iter().chain(index) {
        add(at, rule, &message, detail);
    }
    drop(packs);
    let Some(l) = layout.as_ref() else {
        return issues;
    };
    let wrong: Vec<String> = l
        .packs
        .iter()
        .filter(|p| p.this != p.at - l.header_at)
        .map(|p| {
            format!(
                "partition at byte {} gives ThisPartition {}",
                p.at - l.header_at,
                p.this
            )
        })
        .collect();
    if let Some(p) = l.packs.iter().find(|p| p.this != p.at - l.header_at) {
        add(
            p.at,
            &st377_1::ThisPartitionOffset,
            "A partition pack of this MXF file gives a wrong offset for its own partition.",
            format!(
                "{}; §7.1: ThisPartition is the byte offset of the partition from the start of the header partition",
                wrong.join("; ")
            ),
        );
    }
    if via_rip {
        // A PreviousPartition that names a partition pack the RIP does not
        // list: the RIP is what is wrong.
        let mut unlisted = Vec::new();
        let mut wrong = Vec::new();
        let mut wrong_at = None;
        for w in l.packs.windows(2) {
            if w[1].previous == w[0].at - l.header_at {
                continue;
            }
            let named = l.header_at.checked_add(w[1].previous).filter(|at| {
                *at > w[0].at && *at < w[1].at && read_pack(r, *at, file_len).is_some()
            });
            if named.is_some() {
                unlisted.push(w[1].previous.to_string());
            } else {
                wrong_at.get_or_insert(w[1].at);
                wrong.push(format!(
                    "partition at byte {} gives PreviousPartition {}, the partition before it is at byte {}",
                    w[1].at - l.header_at,
                    w[1].previous,
                    w[0].at - l.header_at
                ));
            }
        }
        if !unlisted.is_empty() {
            add(
                rip_at,
                &st377_1::RandomIndexPackIncomplete,
                "The Random Index Pack of this MXF file does not list every partition.",
                format!(
                    "partition packs at byte {} are named by PreviousPartition but not in the Random Index Pack; §12.2: every Partition shall be indexed if the Random Index Pack exists",
                    unlisted.join(", ")
                ),
            );
        }
        if let Some(at) = wrong_at {
            add(
                at,
                &st377_1::PreviousPartitionOffset,
                "A partition pack of this MXF file gives a wrong offset for the partition before it.",
                format!(
                    "{}; §7.1: PreviousPartition is the byte offset of the previous partition from the start of the header partition",
                    wrong.join("; ")
                ),
            );
        }
    }
    if let Some(h) = l
        .packs
        .first()
        .filter(|h| h.at == l.header_at && h.previous != 0)
    {
        add(
            h.at,
            &st377_1::HeaderPreviousPartitionNotZero,
            "The header partition pack of this MXF file names a previous partition.",
            format!(
                "header partition pack PreviousPartition {}; §7.2.2: it shall be zero",
                h.previous
            ),
        );
    }
    for (at, rule, message, detail) in pack_values(l, &walks, file_len, &klv.index_count_wrong, ed)
    {
        add(at, rule, &message, detail);
    }
    issues
}

/// The Index Edit Rate rules of ST 377-1 §11.2.3 on a Track File whose
/// header metadata reads as `regxml` ([`check_index_edit_rate`]): against
/// the Edit Rate of its Essence Track, or, when that cannot be read, among
/// the segments of each IndexSID. Not on IAB Track Files (`carries_iab`),
/// which ST 2067-201 §5.7 checks; `index` reads the index table segments
/// only when they are needed.
pub fn check_track_file_index_edit_rate(
    regxml: &str,
    carries_iab: bool,
    index: impl FnOnce() -> Option<IndexSummary>,
    path: &Path,
    ed: St377_1Edition,
) -> Vec<ValidationIssue> {
    if carries_iab {
        return Vec::new();
    }
    let edit_rate = crate::mxf::sadm_track_file::read_header(regxml).and_then(|h| h.edit_rate);
    check_index_edit_rate(edit_rate.as_deref(), index().as_ref(), path, ed)
}

/// ST 377-1 §11.2.3 Table 26: the Index Edit Rate of every index table
/// segment is the Edit Rate copied from the Essence Track. `edit_rate` is
/// the EditRate of the Essence Track of the top-level File Package (RegXML
/// `n/d`). Not checked when either is unknown.
pub fn check_index_edit_rate(
    edit_rate: Option<&str>,
    index: Option<&IndexSummary>,
    path: &Path,
    ed: St377_1Edition,
) -> Vec<ValidationIssue> {
    use crate::mxf::sadm_track_file::{rational, same_rate};
    let Some(index) = index else {
        return Vec::new();
    };
    let Some((t, track)) = edit_rate.and_then(|t| Some((t, rational(t)?))) else {
        return index_rates_differ(index, path, ed);
    };
    let off: Vec<(Option<u64>, String)> = index
        .rates
        .iter()
        .zip(
            index
                .rate_at
                .iter()
                .map(Some)
                .chain(std::iter::repeat(None)),
        )
        .filter(|((n, d), _)| {
            !u64::try_from(*n)
                .ok()
                .zip(u64::try_from(*d).ok())
                .is_some_and(|r| r.1 > 0 && same_rate(r, track))
        })
        .map(|((n, d), at)| (at.copied(), format!("{n}/{d}")))
        .collect();
    let Some((at, _)) = off.first() else {
        return Vec::new();
    };
    let mut location = Location::new().with_file(path.to_path_buf());
    location.offset = *at;
    let off: Vec<String> = off.into_iter().map(|(_, s)| s).collect();
    vec![ValidationIssue::from_rule(
        &st377_1::IndexEditRateNotTrackEditRate,
        ed,
        format!(
            "The index of this MXF file runs at {}, not at the essence track's {t}.",
            off.join(", ")
        ),
    )
    .with_detail(format!(
        "MXF {}: Index Edit Rate {}, Essence Track Edit Rate {t}; ST 377-1:{} §11.2.3, condition 7 \
         under Table 26: the Edit Rate of an index table segment is that of the tracks it indexes",
        path.display(),
        off.join(", "),
        ed.label()
    ))
    .with_location(location)]
}

/// ST 377-1 §11.2.3 condition 7 under Table 26: the index table segments
/// of one IndexSID give one Index Edit Rate. For a file whose Essence
/// Track Edit Rate cannot be read; otherwise each segment is compared with
/// that ([`check_index_edit_rate`]).
fn index_rates_differ(
    index: &IndexSummary,
    path: &Path,
    ed: St377_1Edition,
) -> Vec<ValidationIssue> {
    // The rates of each IndexSID, in file order, with the first segment
    // of each.
    type Rates = Vec<((i64, i64), u64)>;
    let mut by_sid: std::collections::BTreeMap<u32, Rates> = std::collections::BTreeMap::new();
    for (sid, rate, at) in &index.sid_rates {
        by_sid.entry(*sid).or_default().push((*rate, *at));
    }
    let differ: Vec<(u64, String)> = by_sid
        .into_iter()
        .filter_map(|(sid, rates)| {
            let second = rates.get(1)?;
            Some((
                second.1,
                format!(
                    "IndexSID {sid}: {}",
                    rates
                        .iter()
                        .take(5)
                        .map(|((n, d), _)| format!("{n}/{d}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ))
        })
        .collect();
    let Some((at, _)) = differ.first() else {
        return Vec::new();
    };
    let list: Vec<String> = differ.iter().map(|(_, s)| s.clone()).collect();
    vec![ValidationIssue::from_rule(
        &st377_1::IndexEditRatesDiffer,
        ed,
        "The index table segments of one index table of this MXF file give different edit rates.",
    )
    .with_detail(format!(
        "MXF {}: {}; §11.2.3, condition 7 under Table 26: all index table segments of one IndexSID have the same Edit Rate",
        path.display(),
        first_five(&list)
    ))
    .with_location(Location::at_offset(path, *at))]
}

/// Apply §5.1.3 and §5.1.4 to the Track File `r` reads.
pub fn check_partitions<R: Read + Seek>(
    r: &mut R,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let Ok(header_at) = smpte_mxf::seek_header_partition(r) else {
        return issues;
    };
    let Ok(file_len) = r.seek(SeekFrom::End(0)) else {
        return issues;
    };
    let Some(packs) = partitions(r, header_at, file_len) else {
        return issues;
    };
    // `at`: the partition pack or index table segment the finding is about.
    let on_file = |at: u64, i: ValidationIssue| i.with_location(Location::at_offset(path, at));

    // §5.1.1 (through ST 2067-5 §5.2.1): OP1a. The header partition pack
    // is checked by `mxf::essence`; here the others.
    let not_op1a: Vec<String> = packs
        .iter()
        .filter(|p| p.at != header_at && !crate::mxf::essence::is_op1a(&p.op))
        .map(|p| format!("partition at byte {}: {}", p.at - header_at, hex(&p.op)))
        .collect();
    if let Some(first) = packs
        .iter()
        .find(|p| p.at != header_at && !crate::mxf::essence::is_op1a(&p.op))
    {
        issues.push(on_file(
            first.at,
            ValidationIssue::from_rule(
                &st2067_2::OperationalPatternNotOP1A,
                spec_ed,
                "A partition of this MXF file does not name OP1a, which IMF requires.",
            )
            .with_detail(format!(
                "MXF file at {}: Operational Pattern of {}; ST 2067-2 §5.1.1 (via ST 2067-5 \
                 §5.2.1) requires OP1a",
                path.display(),
                not_op1a.join("; ")
            )),
        ));
    }

    let mut segments: Vec<IndexSegment> = Vec::new();
    for p in &packs {
        match index_segments(r, p, file_len) {
            Some(s) => segments.extend(s),
            None => return issues,
        }
    }
    // A partition with a BodySID but no essence after its header metadata
    // is not an essence partition here: ST 377-1 BodySidWithoutEssence
    // reports its BodySID. One whose items cannot be walked far enough to
    // tell is.
    let essence: Vec<&Pack> = (0..packs.len())
        .filter(|i| packs[*i].has_essence() && partition_essence(r, &packs, *i, file_len).maybe())
        .map(|i| &packs[i])
        .collect();

    // §5.1.4: the partition after essence partition j (the next partition
    // in the file) holds its index. A segment is placed against every
    // essence partition of its stream whose edit units it indexes: one
    // that also indexes a later essence partition does not follow that
    // one. ST 377-1 allows index segments to be repeated, e.g. in the
    // footer: a copy of a segment that is also in its right place is not
    // late.
    let mut placed: Vec<(u32, i64, i64, u64)> = Vec::new();
    let mut misplaced: Vec<(&IndexSegment, u64, i64)> = Vec::new();
    for s in &segments {
        let stream = stream_of(s, &essence);
        for (j, from) in indexed_partitions(s, &stream) {
            let indexed = stream[j].at;
            let Some(k) = packs.iter().position(|p| p.at == indexed) else {
                continue;
            };
            if packs.get(k + 1).is_some_and(|n| n.at == s.partition) {
                placed.push((s.index_sid, s.start, s.duration, indexed));
            } else {
                misplaced.push((s, indexed, from));
            }
        }
    }
    let late: Vec<(u64, String)> = misplaced
        .into_iter()
        .filter(|(s, indexed, _)| !placed.contains(&(s.index_sid, s.start, s.duration, *indexed)))
        .map(|(s, indexed, from)| {
            let text = format!(
                "edit units from {from} are indexed in the partition at byte {}, not in the one \
                 after the essence partition at byte {}",
                s.partition.saturating_sub(header_at),
                indexed.saturating_sub(header_at)
            );
            (s.at, text)
        })
        .collect();
    if let Some((at, _)) = late.first() {
        let n = late.len();
        let late: Vec<&str> = late[..n.min(5)].iter().map(|(_, s)| s.as_str()).collect();
        issues.push(on_file(
            *at,
            ValidationIssue::from_rule(
                &st2067_2::IndexPartitionNotFollowing,
                spec_ed,
                "The index table of this track file is not right after the essence it indexes.",
            )
            .with_detail(format!(
                "MXF {}: {}{}",
                path.display(),
                late.join("; "),
                if n > 5 {
                    format!(" (and {} more)", n - 5)
                } else {
                    String::new()
                }
            )),
        ));
    }

    // §5.4.2 with ST 429-5 §7.1: the Timed Text Resource is one element.
    if packs
        .first()
        .is_some_and(|h| timed_text(&h.essence_containers))
    {
        if let Some(elements) = essence_elements(r, &packs) {
            if let [_, second, ..] = elements[..] {
                issues.push(on_file(
                    second.at,
                    ValidationIssue::from_rule(
                        &st2067_2::TimedTextNotSingleElement,
                        spec_ed,
                        "The timed text of this track file is not one essence element.",
                    )
                    .with_detail(format!(
                        "MXF {}: {} essence elements, the second at byte {}; ST 429-5 §7.1: the \
                         Timed Text Resource is clip wrapped as a single Data Element",
                        path.display(),
                        elements.len(),
                        second.at.saturating_sub(header_at)
                    )),
                ));
            }
        }
        // §5.4.2 with ST 429-5 §7.2: one index entry, EditUnitByteCount 0.
        let segments: Option<Vec<IndexSegment>> = packs
            .iter()
            .map(|p| index_segments(r, p, file_len))
            .collect::<Option<Vec<_>>>()
            .map(|s| s.into_iter().flatten().collect());
        if let Some(segments) = segments {
            let units: std::collections::BTreeSet<i64> = segments
                .iter()
                .flat_map(|s| (0..s.offsets.len() as i64).map(|i| s.start.saturating_add(i)))
                .collect();
            let wrong = segments
                .iter()
                .find(|s| s.edit_unit_byte_count > 0)
                .map(|s| {
                    (
                        s.at,
                        format!(
                            "an index table segment gives an EditUnitByteCount of {}",
                            s.edit_unit_byte_count
                        ),
                    )
                })
                .or_else(|| {
                    (units.len() > 1).then(|| {
                        let at = segments
                            .iter()
                            .find(|s| !s.offsets.is_empty())
                            .map_or(header_at, |s| s.at);
                        (
                            at,
                            format!("the index tables index {} edit units", units.len()),
                        )
                    })
                });
            if let Some((at, wrong)) = wrong {
                issues.push(on_file(
                    at,
                    ValidationIssue::from_rule(
                        &st2067_2::TimedTextIndexNotSingleEntry,
                        spec_ed,
                        "The index table of this timed text track file is not one entry.",
                    )
                    .with_detail(format!(
                        "MXF {}: {wrong}; ST 429-5 §7.2: one index entry, for the start of the \
                         single Data Element, and an EditUnitByteCount of 0",
                        path.display(),
                    )),
                ));
            }
        }
    }

    // §5.1.3: frame-wrapped files only, all but the last body partition,
    // of the first essence container (a second one has offsets of its
    // own: ST 2067-5 InterleavedEssenceContainers).
    let wrapped = packs
        .first()
        .is_some_and(|h| frame_wrapped(&h.essence_containers));
    let (essence, segments) = main_stream(&essence, &segments);
    let rate = segments
        .iter()
        .find_map(|s| s.rate)
        .filter(|(n, d)| *n > 0 && *d > 0);
    if wrapped && essence.len() > 1 {
        if let Some((rn, rd)) = rate {
            let positions: Option<Vec<i64>> = essence
                .iter()
                .map(|p| edit_unit_at(&segments, p.body_offset))
                .collect();
            if let Some(positions) = positions {
                let mut off: Vec<String> = Vec::new();
                let mut first_at = None;
                for (i, w) in positions.windows(2).enumerate() {
                    let units = w[1].saturating_sub(w[0]);
                    // units × rd / rn seconds, compared in edit units.
                    let secs = units as f64 * rd as f64 / rn as f64;
                    if !(54.0..=66.0).contains(&secs) {
                        first_at.get_or_insert(essence[i].at);
                        off.push(format!("body partition {} lasts {secs:.1} s", i + 1));
                    }
                }
                if let Some(at) = first_at {
                    let n = off.len();
                    off.truncate(5);
                    issues.push(on_file(
                        at,
                        ValidationIssue::from_rule(
                            &st2067_2::BodyPartitionSpacing,
                            spec_ed,
                            "The body partitions of this track file are not about one minute apart.",
                        )
                        .with_detail(format!(
                            "MXF {}: {}{}; §5.1.3 requires 60 ± 6 s",
                            path.display(),
                            off.join("; "),
                            if n > 5 { format!(" (and {} more)", n - 5) } else { String::new() }
                        )),
                    ));
                }
            }
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const J2K_FRAME: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x0d, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x0c, 0x01,
        0x00,
    ];
    const ESSENCE_KEY: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x15, 0x01, 0x08,
        0x01,
    ];
    const INDEX_KEY: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x02, 0x53, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x10, 0x01,
        0x00,
    ];

    const OP1A: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x01, 0x01,
        0x00,
    ];

    /// The offsets of the partition pack values of `bytes` (a [`file`]),
    /// in file order.
    fn pack_values(bytes: &[u8]) -> Vec<usize> {
        let mut out = Vec::new();
        let mut at = 0;
        while at + 20 <= bytes.len() {
            let key: [u8; 16] = bytes[at..at + 16].try_into().unwrap();
            let len =
                u32::from_be_bytes([0, bytes[at + 17], bytes[at + 18], bytes[at + 19]]) as usize;
            if is_partition_key(&key) {
                out.push(at + 20);
            }
            at += 20 + len;
        }
        out
    }

    /// ST 2067-2 §5.1.1: every partition pack names OP1a, not only the
    /// header one (checked in `mxf::essence`). All editions.
    #[test]
    fn a_body_or_footer_partition_not_op1a_is_reported() {
        let mut bytes = file(&frame_layout(&[1440, 240]));
        let footer = *pack_values(&bytes).last().unwrap();
        bytes[footer + 64 + 13] = 0x02; // package complexity: ganged
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.1.1/OperationalPatternNotOP1A",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.1.1/OperationalPatternNotOP1A",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.1.1/OperationalPatternNotOP1A",
            ),
        ] {
            assert_eq!(codes(bytes.clone(), ed), [code]);
        }
        // The header partition pack is left to `mxf::essence`.
        let mut bytes = file(&frame_layout(&[1440, 240]));
        let header = pack_values(&bytes)[0];
        bytes[header + 64 + 12] = 0x03;
        assert!(codes(bytes, St2067_2Edition::V2020).is_empty());
    }

    /// ST 2067-5 §5.2.2: every partition pack lists one essence container
    /// label. Both editions.
    #[test]
    fn st2067_5_a_partition_without_a_label_is_reported() {
        let mut bytes = file(&frame_layout(&[1440, 240]));
        let footer = *pack_values(&bytes).last().unwrap();
        bytes[footer + 80..footer + 84].copy_from_slice(&0u32.to_be_bytes());
        assert_eq!(
            ec_codes(bytes.clone()),
            ["ST2067-5:2020:5.2.2/EssenceContainerLabelNotSingle"]
        );
        assert_eq!(
            ec_codes_of(bytes.clone(), St2067_5Edition::V2013),
            ["ST2067-5:2013:5.2.2/EssenceContainerLabelNotSingle"]
        );
        // With the header partition pack empty too, `mxf::essence` reports
        // the file once, for the header partition pack.
        let header = pack_values(&bytes)[0];
        bytes[header + 80..header + 84].copy_from_slice(&0u32.to_be_bytes());
        assert!(ec_codes(bytes).is_empty());
    }

    fn pack_codes(bytes: Vec<u8>, ed: St377_1Edition) -> Vec<String> {
        check_partition_packs(&mut Cursor::new(bytes), Path::new("/v.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    /// ST 377-1 §7.2.2: the PreviousPartition of the header partition pack
    /// is zero. Both editions.
    #[test]
    fn the_header_partition_has_no_previous_partition() {
        let mut bytes = file(&frame_layout(&[1440, 240]));
        let at = pack_values(&bytes)[0];
        bytes[at + 16..at + 24].copy_from_slice(&64u64.to_be_bytes());
        assert_eq!(
            pack_codes(bytes.clone(), St377_1Edition::V2011),
            ["ST377-1:2011:7.2.2/HeaderPreviousPartitionNotZero"]
        );
        assert_eq!(
            pack_codes(bytes, St377_1Edition::V2019),
            ["ST377-1:2019:7.2.2/HeaderPreviousPartitionNotZero"]
        );
    }

    /// ST 377-1 §7.1: ThisPartition is the offset of the partition, zero
    /// in the header partition. Both editions.
    #[test]
    fn this_partition_is_the_offset_of_the_partition() {
        let ok = file(&frame_layout(&[1440, 240]));
        assert!(pack_codes(ok.clone(), St377_1Edition::V2019).is_empty());
        for which in [0, 3] {
            let mut bytes = ok.clone();
            let at = pack_values(&bytes)[which];
            bytes[at + 8..at + 16].copy_from_slice(&7u64.to_be_bytes());
            assert_eq!(
                pack_codes(bytes.clone(), St377_1Edition::V2011),
                ["ST377-1:2011:7.1/ThisPartitionOffset"]
            );
            assert_eq!(
                pack_codes(bytes, St377_1Edition::V2019),
                ["ST377-1:2019:7.1/ThisPartitionOffset"]
            );
        }
    }

    /// ST 377-1 §7.1, §7.3.2, §7.4.2: the PreviousPartition of a body or
    /// footer partition pack is the offset of the partition before it.
    /// A footer naming itself, a body naming the footer. Both editions.
    #[test]
    fn previous_partition_is_the_partition_before() {
        let ok = file(&frame_layout(&[1440, 240]));
        let packs = pack_values(&ok);
        let offset = |at: usize| (at - 20) as u64;
        let footer = *packs.last().unwrap();
        for (at, value) in [(footer, offset(footer)), (packs[1], offset(footer))] {
            let mut bytes = ok.clone();
            bytes[at + 16..at + 24].copy_from_slice(&value.to_be_bytes());
            assert_eq!(
                pack_codes(bytes.clone(), St377_1Edition::V2011),
                ["ST377-1:2011:7.1/PreviousPartitionOffset"]
            );
            assert_eq!(
                pack_codes(bytes, St377_1Edition::V2019),
                ["ST377-1:2019:7.1/PreviousPartitionOffset"]
            );
        }
    }

    /// ST 377-1 §12.2: every Byte Offset of the Random Index Pack is that
    /// of a partition pack. Past the end, or inside a partition. The other
    /// partition checks still run (from the footer back).
    #[test]
    fn random_index_pack_offsets_are_partition_packs() {
        let ok = file(&frame_layout(&[1440, 240]));
        let n = ok.len();
        let rip_len = u32::from_be_bytes(ok[n - 4..].try_into().unwrap()) as usize;
        let first = n - rip_len + 20;
        for value in [u64::MAX - 1, 7] {
            let mut bytes = ok.clone();
            let at = first + 12 + 4;
            bytes[at..at + 8].copy_from_slice(&value.to_be_bytes());
            assert_eq!(
                pack_codes(bytes.clone(), St377_1Edition::V2011),
                ["ST377-1:2011:12.2/RandomIndexPackOffset"]
            );
            // With a FooterPartition to walk back from, a wrong
            // ThisPartition is still found.
            let packs = pack_values(&bytes);
            let footer = (*packs.last().unwrap() - 20) as u64;
            bytes[packs[0] + 24..packs[0] + 32].copy_from_slice(&footer.to_be_bytes());
            let h = packs[3];
            bytes[h + 8..h + 16].copy_from_slice(&9u64.to_be_bytes());
            assert_eq!(
                pack_codes(bytes, St377_1Edition::V2019),
                [
                    "ST377-1:2019:12.2/RandomIndexPackOffset",
                    "ST377-1:2019:7.1/ThisPartitionOffset"
                ]
            );
        }
    }

    /// ST 377-1 §12.2: each pair relates the offset of a partition pack to
    /// the BodySID in that partition. Both editions.
    #[test]
    fn random_index_pack_body_sids_are_those_of_the_partitions() {
        let ok = file(&frame_layout(&[1440, 240]));
        assert!(pack_codes(ok.clone(), St377_1Edition::V2011).is_empty());
        let n = ok.len();
        let rip_len = u32::from_be_bytes(ok[n - 4..].try_into().unwrap()) as usize;
        // Entry 1, the first essence partition (BodySID 1).
        let at = n - rip_len + 20 + 12;
        let mut bytes = ok;
        bytes[at..at + 4].copy_from_slice(&7u32.to_be_bytes());
        for (ed, code) in [
            (
                St377_1Edition::V2011,
                "ST377-1:2011:12.2/RandomIndexPackBodySid",
            ),
            (
                St377_1Edition::V2019,
                "ST377-1:2019:12.2/RandomIndexPackBodySid",
            ),
        ] {
            assert_eq!(pack_codes(bytes.clone(), ed), [code]);
        }
    }

    /// ST 377-1 §12.2: every Partition shall be indexed if the Random
    /// Index Pack exists. A body partition left out of the RIP, which the
    /// next partition names as previous, is the RIP's fault, not the
    /// PreviousPartition's. Both editions.
    #[test]
    fn a_partition_missing_from_the_random_index_pack_is_reported() {
        let ok = file(&frame_layout(&[1440, 240]));
        let n = ok.len();
        let rip_len = u32::from_be_bytes(ok[n - 4..].try_into().unwrap()) as usize;
        let start = n - rip_len;
        let entries: Vec<&[u8]> = ok[start + 20..n - 4].chunks(12).collect();
        // Drop the second body partition (entry 2).
        let kept: Vec<&[u8]> = entries
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != 2)
            .map(|(_, e)| *e)
            .collect();
        let mut bytes = ok[..start].to_vec();
        bytes.extend_from_slice(&ok[start..start + 16]);
        let len = kept.len() * 12 + 4;
        bytes.push(0x83);
        bytes.extend_from_slice(&(len as u32).to_be_bytes()[1..]);
        for e in &kept {
            bytes.extend_from_slice(e);
        }
        bytes.extend_from_slice(&((20 + len) as u32).to_be_bytes());
        assert_eq!(
            pack_codes(bytes.clone(), St377_1Edition::V2011),
            ["ST377-1:2011:12.2/RandomIndexPackIncomplete"]
        );
        assert_eq!(
            pack_codes(bytes, St377_1Edition::V2019),
            ["ST377-1:2019:12.2/RandomIndexPackIncomplete"]
        );
    }

    /// The walk back from the footer along PreviousPartition stays among
    /// the packs of the Random Index Pack when the footer the header names
    /// and every PreviousPartition on the way are among them; it leaves
    /// them at a partition they do not list, or a footer they do not hold.
    #[test]
    fn the_walk_back_stays_in_the_packs_it_starts_from() {
        // `at` relative to a header at 100; (at, previous); the header
        // names the footer at 300.
        let pack = |at: u64, previous: u64, footer: u64| Pack {
            at: 100 + at,
            key: [0; 16],
            major: 1,
            minor: 3,
            kind: 0x03,
            status: 0x04,
            end: 100 + at + 20,
            this: at,
            previous,
            footer,
            header_byte_count: 0,
            index_byte_count: 0,
            body_offset: 0,
            body_sid: 0,
            kag: 1,
            index_sid: 0,
            op: [0; 16],
            essence_containers: Vec::new(),
        };
        let all = [
            pack(0, 0, 300),
            pack(100, 0, 0),
            pack(200, 100, 0),
            pack(300, 200, 0),
        ];
        assert!(walk_stays_in(&all, 100));
        // The body partition at 200 left out: the footer's
        // PreviousPartition leads out of the packs.
        let without = [all[0].clone(), all[1].clone(), all[3].clone()];
        assert!(!walk_stays_in(&without, 100));
        // The footer left out.
        assert!(!walk_stays_in(&all[..3], 100));
        // No header among the packs.
        assert!(!walk_stays_in(&all[1..], 100));
        // A header that names no footer: nothing to walk.
        assert!(walk_stays_in(&[pack(0, 0, 0)], 100));
        // A PreviousPartition that does not go back ends the walk.
        let looping = [pack(0, 0, 200), pack(100, 0, 0), pack(200, 200, 0)];
        assert!(walk_stays_in(&looping, 100));
    }

    /// ST 377-1 §6.3.1: an MXF file is a contiguous sequence of KLV
    /// packets. An essence element whose length runs past the next
    /// partition pack. Both editions.
    #[test]
    fn a_klv_length_past_the_next_partition_is_reported() {
        let mut bytes = file(&frame_layout(&[1440, 240]));
        let p = pack_values(&bytes)[1];
        let pack_len = u32::from_be_bytes([0, bytes[p - 3], bytes[p - 2], bytes[p - 1]]) as usize;
        let item = p + pack_len;
        assert_eq!(bytes[item + 16], 0x83);
        bytes[item + 17..item + 20].copy_from_slice(&[0xff, 0xff, 0xff]);
        assert_eq!(
            pack_codes(bytes.clone(), St377_1Edition::V2011),
            ["ST377-1:2011:6.3.1/KlvLengthOverrun"]
        );
        assert_eq!(
            pack_codes(bytes, St377_1Edition::V2019),
            ["ST377-1:2019:6.3.1/KlvLengthOverrun"]
        );
    }

    /// `bytes` gives exactly the code of each edition: 2011, 2011-Am1-Am2
    /// and 2019, in that order.
    fn in_every_edition(bytes: &[u8], codes: [&str; 3]) {
        for (ed, code) in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ]
        .into_iter()
        .zip(codes)
        {
            assert_eq!(pack_codes(bytes.to_vec(), ed), [code], "{}", ed.label());
        }
    }

    /// Header, essence (3 frames), index, essence (2 frames), index,
    /// footer: every value as ST 377-1 asks.
    fn small() -> Vec<u8> {
        file(&frame_layout(&[3, 2]))
    }

    /// A u32 or u64 item of the partition pack whose value starts at `v`.
    fn put32(bytes: &mut [u8], v: usize, at: usize, value: u32) {
        bytes[v + at..v + at + 4].copy_from_slice(&value.to_be_bytes());
    }

    fn put64(bytes: &mut [u8], v: usize, at: usize, value: u64) {
        bytes[v + at..v + at + 8].copy_from_slice(&value.to_be_bytes());
    }

    #[test]
    fn st377_1_the_test_layout_passes() {
        for ed in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ] {
            assert!(pack_codes(small(), ed).is_empty());
            assert!(pack_codes(file(&frame_layout(&[1440, 240])), ed).is_empty());
        }
    }

    /// ST 377-1 §6.2.5: one header partition only.
    #[test]
    fn a_second_header_partition_is_reported() {
        let mut bytes = small();
        let v = pack_values(&bytes)[2];
        bytes[v - 20 + 13] = 0x02;
        in_every_edition(
            &bytes,
            [
                "ST377-1:2011:6.2.5/HeaderPartitionNotSingle",
                "ST377-1:2011-Am1-Am2:6.2.5/HeaderPartitionNotSingle",
                "ST377-1:2019:6.2.5/HeaderPartitionNotSingle",
            ],
        );
    }

    /// ST 377-1 §6.2.7: the footer partition is the last, and there is at
    /// most one.
    #[test]
    fn a_footer_partition_that_is_not_last_is_reported() {
        let mut bytes = small();
        let v = pack_values(&bytes)[4];
        bytes[v - 20 + 13] = 0x04;
        in_every_edition(
            &bytes,
            [
                "ST377-1:2011:6.2.7/FooterPartitionNotLast",
                "ST377-1:2011-Am1-Am2:6.2.7/FooterPartitionNotLast",
                "ST377-1:2019:6.2.7/FooterPartitionNotLast",
            ],
        );
    }

    /// ST 377-1 §7.1 Table 4, §7.4.1 Table 8: an Open footer, a reserved
    /// byte that is not zero, another Structure Designator. A Generic
    /// Stream partition pack (byte 15 11h) is accepted.
    #[test]
    fn partition_pack_keys_have_the_values_of_the_tables() {
        let packs = pack_values(&small());
        let footer = *packs.last().unwrap();
        for (at, byte) in [
            (footer - 20 + 14, 0x03),
            (packs[1] - 20 + 15, 0x01),
            (packs[2] - 20 + 6, 0x02),
        ] {
            let mut bytes = small();
            bytes[at] = byte;
            in_every_edition(
                &bytes,
                [
                    "ST377-1:2011:7.1/PartitionPackKeyInvalid",
                    "ST377-1:2011-Am1-Am2:7.1/PartitionPackKeyInvalid",
                    "ST377-1:2019:7.1/PartitionPackKeyInvalid",
                ],
            );
        }
        // An Open footer with header metadata is ST 2067-5
        // FooterNotClosedComplete; its HeaderByteCount of 1 without header
        // metadata is HeaderByteCountMismatch.
        let mut bytes = small();
        bytes[footer - 20 + 14] = 0x03;
        put64(&mut bytes, footer, 32, 1);
        assert_eq!(
            pack_codes(bytes, St377_1Edition::V2019),
            ["ST377-1:2019:7.1/HeaderByteCountMismatch"]
        );
        // A Generic Stream partition pack.
        let mut bytes = small();
        bytes[packs[2] - 20 + 14] = 0x11;
        assert!(pack_codes(bytes, St377_1Edition::V2019).is_empty());
        // Another status on a body partition pack may be one another MXF
        // standard defines; on a header partition pack Table 6 rules it out.
        let mut bytes = small();
        bytes[packs[2] - 20 + 14] = 0x05;
        in_every_edition(
            &bytes,
            [
                "ST377-1:2011:7.3.1/PartitionStatusUnknown",
                "ST377-1:2011-Am1-Am2:7.3.1/PartitionStatusUnknown",
                "ST377-1:2019:7.3.1/PartitionStatusUnknown",
            ],
        );
        let mut bytes = small();
        bytes[packs[0] - 20 + 14] = 0x11;
        assert_eq!(
            pack_codes(bytes, St377_1Edition::V2019),
            ["ST377-1:2019:7.1/PartitionPackKeyInvalid"]
        );
    }

    /// ST 377-1 §12.2: the pairs of the Random Index Pack are in ascending
    /// offset order.
    #[test]
    fn random_index_pack_pairs_are_in_file_order() {
        let mut bytes = small();
        let n = bytes.len();
        let rip_len = u32::from_be_bytes(bytes[n - 4..].try_into().unwrap()) as usize;
        let first = n - rip_len + 20;
        let (a, b) = (first + 12, first + 24);
        let one: Vec<u8> = bytes[a..a + 12].to_vec();
        let two: Vec<u8> = bytes[b..b + 12].to_vec();
        bytes[a..a + 12].copy_from_slice(&two);
        bytes[b..b + 12].copy_from_slice(&one);
        in_every_edition(
            &bytes,
            [
                "ST377-1:2011:12.2/RandomIndexPackOrder",
                "ST377-1:2011-Am1-Am2:12.2/RandomIndexPackOrder",
                "ST377-1:2019:12.2/RandomIndexPackOrder",
            ],
        );
    }

    /// ST 377-1 §7.1: Major and Minor Version, the same in every partition
    /// pack, 1 and 3.
    #[test]
    fn partition_pack_versions_are_1_3_in_every_pack() {
        let mut bytes = small();
        let packs = pack_values(&bytes);
        bytes[packs[2] + 2..packs[2] + 4].copy_from_slice(&2u16.to_be_bytes());
        in_every_edition(
            &bytes,
            [
                "ST377-1:2011:7.1/PartitionVersionMismatch",
                "ST377-1:2011-Am1-Am2:7.1/PartitionVersionMismatch",
                "ST377-1:2019:7.1/PartitionVersionMismatch",
            ],
        );
        // Every pack 2.3: the header partition pack's value.
        let mut bytes = small();
        for v in &packs {
            bytes[*v..*v + 2].copy_from_slice(&2u16.to_be_bytes());
        }
        in_every_edition(
            &bytes,
            [
                "ST377-1:2011:7.1/PartitionMajorVersion",
                "ST377-1:2011-Am1-Am2:7.1/PartitionMajorVersion",
                "ST377-1:2019:7.1/PartitionMajorVersion",
            ],
        );
        // Every pack 1.2, a Warning: a rewritten 2004 file keeps it.
        let mut bytes = small();
        for v in &packs {
            bytes[*v + 2..*v + 4].copy_from_slice(&2u16.to_be_bytes());
        }
        in_every_edition(
            &bytes,
            [
                "ST377-1:2011:7.1/PartitionMinorVersion",
                "ST377-1:2011-Am1-Am2:7.1/PartitionMinorVersion",
                "ST377-1:2019:7.1/PartitionMinorVersion",
            ],
        );
        let found = check_partition_packs(
            &mut Cursor::new(bytes),
            Path::new("/v.mxf"),
            St377_1Edition::V2019,
        );
        assert_eq!(found[0].severity, crate::diagnostics::Severity::Warning);
    }

    /// ST 377-1 §7.1: every partition pack names the Operational Pattern of
    /// the file. A qualifier other than the header's; a pack that is not
    /// OP1a is ST 2067-2's.
    #[test]
    fn partition_packs_name_one_operational_pattern() {
        let mut bytes = small();
        let footer = *pack_values(&bytes).last().unwrap();
        bytes[footer + 64 + 14] = 0x09;
        in_every_edition(
            &bytes,
            [
                "ST377-1:2011:7.1/PartitionOperationalPatternMismatch",
                "ST377-1:2011-Am1-Am2:7.1/PartitionOperationalPatternMismatch",
                "ST377-1:2019:7.1/PartitionOperationalPatternMismatch",
            ],
        );
        let mut bytes = small();
        bytes[footer + 64 + 13] = 0x02;
        assert!(pack_codes(bytes, St377_1Edition::V2019).is_empty());
    }

    /// ST 377-1 §7.1 with §7.2.2, §7.3.2 and §7.4.2: FooterPartition. The
    /// footer gives its own offset; a Closed body partition pack giving 0
    /// is wrong in the 2011 text, and contested (§6.2.7, a Warning) after
    /// Amendment 2:2012; an Open one may give 0.
    #[test]
    fn footer_partition_is_the_offset_of_the_footer() {
        let packs = pack_values(&small());
        let footer = *packs.last().unwrap();
        for (v, value) in [(footer, 8000), (packs[1], 123), (packs[0], 7)] {
            let mut bytes = small();
            put64(&mut bytes, v, 24, value);
            in_every_edition(
                &bytes,
                [
                    "ST377-1:2011:7.1/FooterPartitionOffset",
                    "ST377-1:2011-Am1-Am2:7.1/FooterPartitionOffset",
                    "ST377-1:2019:7.1/FooterPartitionOffset",
                ],
            );
        }
        let mut closed = small();
        put64(&mut closed, packs[1], 24, 0);
        assert_eq!(
            pack_codes(closed.clone(), St377_1Edition::V2011),
            ["ST377-1:2011:7.1/FooterPartitionOffset"]
        );
        assert_eq!(
            pack_codes(closed.clone(), St377_1Edition::V2011Am1Am2),
            ["ST377-1:2011-Am1-Am2:6.2.7/ClosedPartitionFooterPartitionZero"]
        );
        let found = check_partition_packs(
            &mut Cursor::new(closed),
            Path::new("/v.mxf"),
            St377_1Edition::V2019,
        );
        assert_eq!(
            found.iter().map(|i| i.code.as_str()).collect::<Vec<_>>(),
            ["ST377-1:2019:6.2.7/ClosedPartitionFooterPartitionZero"]
        );
        assert_eq!(found[0].severity, crate::diagnostics::Severity::Warning);
        // Open and Complete: the offset or 0, in every edition.
        let mut open = small();
        put64(&mut open, packs[1], 24, 0);
        open[packs[1] - 20 + 14] = 0x03;
        for ed in [St377_1Edition::V2011, St377_1Edition::V2019] {
            assert!(pack_codes(open.clone(), ed).is_empty());
        }
    }

    /// ST 377-1 §7.4.2: the footer partition pack gives no BodySID and no
    /// BodyOffset. The Random Index Pack entry giving it BodySID 0 is
    /// right and not reported.
    #[test]
    fn the_footer_has_no_body_sid_or_offset() {
        let footer = *pack_values(&small()).last().unwrap();
        for (at, value) in [(60, 1u32), (52 + 4, 5)] {
            let mut bytes = small();
            put32(&mut bytes, footer, at, value);
            in_every_edition(
                &bytes,
                [
                    "ST377-1:2011:7.4.2/FooterPartitionBodyNotZero",
                    "ST377-1:2011-Am1-Am2:7.4.2/FooterPartitionBodyNotZero",
                    "ST377-1:2019:7.4.2/FooterPartitionBodyNotZero",
                ],
            );
        }
    }

    /// ST 377-1 §7.1: BodySID is zero exactly when the partition holds no
    /// essence. The Random Index Pack entries, which give the right value,
    /// are not reported.
    #[test]
    fn body_sid_is_given_exactly_with_essence() {
        let packs = pack_values(&small());
        let mut bytes = small();
        put32(&mut bytes, packs[2], 60, 1);
        in_every_edition(
            &bytes,
            [
                "ST377-1:2011:7.1/BodySidWithoutEssence",
                "ST377-1:2011-Am1-Am2:7.1/BodySidWithoutEssence",
                "ST377-1:2019:7.1/BodySidWithoutEssence",
            ],
        );
        let mut bytes = small();
        put32(&mut bytes, packs[3], 60, 0);
        in_every_edition(
            &bytes,
            [
                "ST377-1:2011:7.1/EssenceWithoutBodySid",
                "ST377-1:2011-Am1-Am2:7.1/EssenceWithoutBodySid",
                "ST377-1:2019:7.1/EssenceWithoutBodySid",
            ],
        );
        // An entry that does not give the BodySID the pack should give is
        // still the Random Index Pack's.
        let n = bytes.len();
        let rip_len = u32::from_be_bytes(bytes[n - 4..].try_into().unwrap()) as usize;
        let entry = n - rip_len + 20 + 3 * 12;
        bytes[entry..entry + 4].copy_from_slice(&0u32.to_be_bytes());
        assert_eq!(
            pack_codes(bytes, St377_1Edition::V2019),
            ["ST377-1:2019:7.1/EssenceWithoutBodySid"]
        );
    }

    /// Whether a partition holds essence is told by its items, not by the
    /// first one after IndexByteCount: index table segments the count
    /// leaves out, then essence, are an essence partition.
    #[test]
    fn index_segments_past_index_byte_count_do_not_hide_essence() {
        let with_segment = |offset: u64| {
            let mut parts = frame_layout(&[3, 2]);
            let offsets: Vec<u64> = (0..3).map(|i| i * FRAME).collect();
            parts[1] = part(
                0x03,
                1,
                0,
                vec![],
                [segment(0, &offsets), frames(3)].concat(),
            );
            parts[3].body_offset = offset;
            file(&parts)
        };
        // The segment IndexByteCount leaves out is IndexByteCountMismatch;
        // its copy in the index partition after it, followed by the
        // segment of the next edit units, IndexRepeatBeforeComplete.
        for ed in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ] {
            let e = ed.label();
            assert_eq!(
                pack_codes(with_segment(3 * FRAME), ed),
                [
                    format!("ST377-1:{e}:7.1/IndexByteCountMismatch"),
                    format!("ST377-1:{e}:11.2.1/IndexRepeatBeforeComplete"),
                ]
            );
            // Still an essence partition: the BodyOffset after it is
            // checked.
            assert_eq!(
                pack_codes(with_segment(2 * FRAME), ed),
                [
                    format!("ST377-1:{e}:7.1/IndexByteCountMismatch"),
                    format!("ST377-1:{e}:11.2.1/IndexRepeatBeforeComplete"),
                    format!("ST377-1:{e}:7.1/BodyOffsetDiscontinuous"),
                ]
            );
        }
        // ST 2067-2 and ST 2067-5 take it as an essence partition too.
        assert_eq!(
            codes(with_segment(3 * FRAME), St2067_2Edition::V2020),
            codes(small(), St2067_2Edition::V2020)
        );
        assert_eq!(ec_codes(with_segment(3 * FRAME)), ec_codes(small()));
        // Items that cannot be walked: whether essence follows is not
        // known, and neither BodySID rule is reported.
        // The bytes that are no KLV item are KlvNotContiguous only.
        let mut parts = frame_layout(&[3, 2]);
        parts[1].essence = [vec![0xaa; 40], frames(3)].concat();
        assert_eq!(
            pack_codes(file(&parts), St377_1Edition::V2019),
            ["ST377-1:2019:6.3.1/KlvNotContiguous"]
        );
        let mut parts = frame_layout(&[3, 2]);
        parts[2].essence = vec![0xaa; 40];
        parts[2].body_sid = 1;
        parts[2].body_offset = 3 * FRAME;
        assert_eq!(
            pack_codes(file(&parts), St377_1Edition::V2019),
            ["ST377-1:2019:6.3.1/KlvNotContiguous"]
        );
    }

    /// ST 377-1 §7.1, §6.2.1: the IndexSID of a partition pack is that of
    /// its index table segments, and zero without them.
    #[test]
    fn index_sid_is_that_of_the_segments() {
        let packs = pack_values(&small());
        for (v, value) in [(packs[2], 0u32), (packs[2], 7), (packs[1], 1)] {
            let mut bytes = small();
            put32(&mut bytes, v, 48, value);
            in_every_edition(
                &bytes,
                [
                    "ST377-1:2011:7.1/PartitionIndexSidMismatch",
                    "ST377-1:2011-Am1-Am2:7.1/PartitionIndexSidMismatch",
                    "ST377-1:2019:7.1/PartitionIndexSidMismatch",
                ],
            );
        }
    }

    /// ST 377-1 §11.2.1: every index table segment gives its IndexSID and
    /// BodySID.
    #[test]
    fn index_segments_give_their_stream_ids() {
        for tag in [0x3f06u16, 0x3f07] {
            let mut bytes = small();
            // The first segment, in the partition after the first essence.
            let v = pack_values(&bytes)[2];
            let pack_len =
                u32::from_be_bytes([0, bytes[v - 3], bytes[v - 2], bytes[v - 1]]) as usize;
            let segment = v + pack_len + 20;
            let mut at = segment;
            while u16::from_be_bytes([bytes[at], bytes[at + 1]]) != tag {
                at += 4 + usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
            }
            // Another tag of the same length, which nothing reads.
            bytes[at..at + 2].copy_from_slice(&0x3f99u16.to_be_bytes());
            in_every_edition(
                &bytes,
                [
                    "ST377-1:2011:11.2.1/IndexSegmentStreamIdMissing",
                    "ST377-1:2011-Am1-Am2:11.2.1/IndexSegmentStreamIdMissing",
                    "ST377-1:2019:11.2.1/IndexSegmentStreamIdMissing",
                ],
            );
        }
    }

    /// ST 377-1 §7.1: BodyOffset follows the essence of the partitions
    /// before it, of its BodySID; the first is 0.
    #[test]
    fn body_offset_follows_the_essence_before_it() {
        let packs = pack_values(&small());
        for (v, value) in [(packs[3], 7u64), (packs[1], 21)] {
            let mut bytes = small();
            put64(&mut bytes, v, 52, value);
            in_every_edition(
                &bytes,
                [
                    "ST377-1:2011:7.1/BodyOffsetDiscontinuous",
                    "ST377-1:2011-Am1-Am2:7.1/BodyOffsetDiscontinuous",
                    "ST377-1:2019:7.1/BodyOffsetDiscontinuous",
                ],
            );
        }
    }

    /// KLV Fill at the end of an essence partition may or may not be
    /// counted in the next BodyOffset: the text does not settle it.
    #[test]
    fn body_offset_may_count_trailing_fill_or_not() {
        let fill_key = [
            0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x02, 0x03, 0x01, 0x02, 0x10, 0x01, 0x00,
            0x00, 0x00,
        ];
        let mut fill = Vec::new();
        klv(&mut fill, &fill_key, &[0; 9]);
        for counted in [false, true] {
            let mut parts = frame_layout(&[3, 2]);
            parts[1].essence.extend_from_slice(&fill);
            if counted {
                parts[3].body_offset += fill.len() as u64;
            }
            let bytes = file(&parts);
            // The index offsets of the second partition do not move.
            assert_eq!(
                pack_codes(bytes, St377_1Edition::V2019)
                    .into_iter()
                    .filter(|c| c.ends_with("BodyOffsetDiscontinuous"))
                    .count(),
                0
            );
        }
    }

    /// ST 377-1 §6.2.6: an essence partition starts on an edit unit
    /// boundary, which the Index Entries give.
    #[test]
    fn essence_partitions_start_on_an_edit_unit() {
        let parts = vec![
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], frames(3)),
            part(0x03, 0, 0, segment(0, &[0, 30, 70]), vec![]),
            part(0x03, 1, 63, vec![], frames(2)),
            part(0x03, 0, 0, segment(3, &[90, 110]), vec![]),
            part(0x04, 0, 0, vec![], vec![]),
        ];
        in_every_edition(
            &file(&parts),
            [
                "ST377-1:2011:6.2.6/BodyPartitionNotOnEditUnit",
                "ST377-1:2011-Am1-Am2:6.2.6/BodyPartitionNotOnEditUnit",
                "ST377-1:2019:6.2.6/BodyPartitionNotOnEditUnit",
            ],
        );
    }

    fn ecd_codes(linked: &[(Option<u32>, Option<u32>)], ed: St377_1Edition) -> Vec<String> {
        check_essence_container_data_sids(
            &mut Cursor::new(small()),
            linked,
            Path::new("/v.mxf"),
            ed,
        )
        .into_iter()
        .map(|i| i.code)
        .collect()
    }

    /// ST 377-1 §9.4.3, §6.2.1: the Essence Container Data links the
    /// BodySID of the essence partitions with the IndexSID of the index
    /// table segments (both 1 in the test layout).
    #[test]
    fn essence_container_data_links_the_stream_ids_used() {
        assert!(ecd_codes(&[(Some(1), Some(1))], St377_1Edition::V2011).is_empty());
        // Another BodySID is §9.4.3's; the segments' IndexSID 1 for
        // BodySID 1, which a set links with IndexSID 2, §6.2.1's. The
        // segments of BodySID 1 in the first case are left to §9.4.3.
        for (linked, rule) in [
            ((Some(3), Some(1)), "9.4.3/EssenceContainerDataSidMismatch"),
            (
                (Some(1), Some(2)),
                "6.2.1/EssenceContainerDataIndexSidMismatch",
            ),
        ] {
            for ed in [
                St377_1Edition::V2011,
                St377_1Edition::V2011Am1Am2,
                St377_1Edition::V2019,
            ] {
                assert_eq!(
                    ecd_codes(&[linked], ed),
                    [format!("ST377-1:{}:{rule}", ed.label())]
                );
            }
        }
        // A set without a BodySID or with IndexSID 0 is ST 2067-5's.
        assert!(ecd_codes(&[(None, Some(1))], St377_1Edition::V2019).is_empty());
        assert!(ecd_codes(&[(Some(3), Some(0))], St377_1Edition::V2019).is_empty());
        assert!(ecd_codes(
            &[(Some(1), Some(1)), (Some(3), Some(3))],
            St377_1Edition::V2019
        )
        .is_empty());
    }

    fn klv(out: &mut Vec<u8>, key: &[u8; 16], value: &[u8]) {
        out.extend_from_slice(key);
        out.push(0x83);
        out.extend_from_slice(&(value.len() as u32).to_be_bytes()[1..]);
        out.extend_from_slice(value);
    }

    /// An index table segment at 24 fps of `n` edit units from `start`,
    /// one byte of essence per... the stream offsets given.
    fn segment(start: i64, offsets: &[u64]) -> Vec<u8> {
        segment_of(1, start, offsets)
    }

    /// [`segment`] of the essence container of BodySID `sid` (IndexSID
    /// `sid`).
    fn segment_of(sid: u32, start: i64, offsets: &[u64]) -> Vec<u8> {
        let mut v = Vec::new();
        let mut item = |tag: u16, data: &[u8]| {
            v.extend_from_slice(&tag.to_be_bytes());
            v.extend_from_slice(&(data.len() as u16).to_be_bytes());
            v.extend_from_slice(data);
        };
        item(0x3c0a, &[0x5a; 16]);
        item(0x3f0b, &[0, 0, 0, 24, 0, 0, 0, 1]);
        item(0x3f0c, &start.to_be_bytes());
        item(0x3f0d, &(offsets.len() as i64).to_be_bytes());
        item(0x3f05, &0u32.to_be_bytes());
        item(0x3f06, &sid.to_be_bytes());
        item(0x3f07, &sid.to_be_bytes());
        let mut entries = Vec::new();
        entries.extend_from_slice(&(offsets.len() as u32).to_be_bytes());
        entries.extend_from_slice(&11u32.to_be_bytes());
        for o in offsets {
            entries.extend_from_slice(&[0, 0, 0x80]);
            entries.extend_from_slice(&o.to_be_bytes());
        }
        item(0x3f0a, &entries);
        let mut out = Vec::new();
        klv(&mut out, &INDEX_KEY, &v);
        out
    }

    #[derive(Clone)]
    struct Part {
        kind: u8,
        body_sid: u32,
        body_offset: u64,
        index: Vec<u8>,
        essence: Vec<u8>,
    }

    /// A file of the given partitions with a RIP; offsets are patched in.
    fn file(parts: &[Part]) -> Vec<u8> {
        file_with(parts, J2K_FRAME)
    }

    /// [`file`] with the essence container label `label`.
    fn file_with(parts: &[Part], label: [u8; 16]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut offsets = Vec::new();
        let mut prev = 0u64;
        for p in parts {
            let at = out.len() as u64;
            offsets.push((p.body_sid, at));
            let mut v = Vec::new();
            v.extend_from_slice(&1u16.to_be_bytes());
            v.extend_from_slice(&3u16.to_be_bytes());
            v.extend_from_slice(&1u32.to_be_bytes());
            v.extend_from_slice(&at.to_be_bytes());
            v.extend_from_slice(&prev.to_be_bytes());
            v.extend_from_slice(&0u64.to_be_bytes()); // footer, unknown
            v.extend_from_slice(&0u64.to_be_bytes()); // header byte count
            v.extend_from_slice(&(p.index.len() as u64).to_be_bytes());
            // IndexSID: that of the first index table segment.
            let index_sid = p
                .index
                .get(17..20)
                .map(|l| u32::from_be_bytes([0, l[0], l[1], l[2]]) as usize)
                .and_then(|len| p.index.get(20..20 + len))
                .and_then(|v| parse_segment(v, 0))
                .map_or(u32::from(!p.index.is_empty()), |s| s.index_sid);
            v.extend_from_slice(&index_sid.to_be_bytes());
            v.extend_from_slice(&p.body_offset.to_be_bytes());
            v.extend_from_slice(&p.body_sid.to_be_bytes());
            v.extend_from_slice(&OP1A);
            v.extend_from_slice(&1u32.to_be_bytes());
            v.extend_from_slice(&16u32.to_be_bytes());
            v.extend_from_slice(&label);
            let key = [
                0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01,
                p.kind, 0x04, 0x00,
            ];
            klv(&mut out, &key, &v);
            out.extend_from_slice(&p.index);
            out.extend_from_slice(&p.essence);
            prev = at;
        }
        // FooterPartition of every pack: the footer's offset (ST 377-1
        // §7.2.2, §7.3.2, §7.4.2).
        if let Some((_, footer)) = parts
            .iter()
            .zip(&offsets)
            .rfind(|(p, _)| p.kind == 0x04)
            .map(|(_, o)| *o)
        {
            for (_, at) in &offsets {
                let v = *at as usize + 20;
                out[v + 24..v + 32].copy_from_slice(&footer.to_be_bytes());
            }
        }
        let mut rip = Vec::new();
        for (sid, at) in &offsets {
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

    /// Essence of `n` one-byte-valued frames (each frame KLV is 21 bytes).
    fn frames(n: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for _ in 0..n {
            klv(&mut out, &ESSENCE_KEY, &[0]);
        }
        out
    }

    const FRAME: u64 = 21;

    fn codes(bytes: Vec<u8>, ed: St2067_2Edition) -> Vec<String> {
        check_partitions(&mut Cursor::new(bytes), Path::new("/v.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    /// Two body partitions of `a` and `b` edit units at 24 fps, each indexed
    /// in the partition after it (the footer for the last).
    fn layout(a: usize, b: usize, index_first_in_footer: bool) -> Vec<u8> {
        let first: Vec<u64> = (0..a as u64).map(|i| i * FRAME).collect();
        let second: Vec<u64> = (a as u64..(a + b) as u64).map(|i| i * FRAME).collect();
        let (body2_index, footer_index) = if index_first_in_footer {
            (
                Vec::new(),
                [segment(0, &first), segment(a as i64, &second)].concat(),
            )
        } else {
            (segment(0, &first), segment(a as i64, &second))
        };
        file(&[
            Part {
                kind: 0x02,
                body_sid: 0,
                body_offset: 0,
                index: vec![],
                essence: vec![],
            },
            Part {
                kind: 0x03,
                body_sid: 1,
                body_offset: 0,
                index: vec![],
                essence: frames(a),
            },
            Part {
                kind: 0x03,
                body_sid: 1,
                body_offset: a as u64 * FRAME,
                index: body2_index,
                essence: frames(b),
            },
            Part {
                kind: 0x04,
                body_sid: 0,
                body_offset: 0,
                index: footer_index,
                essence: vec![],
            },
        ])
    }

    #[test]
    fn partitions_a_minute_apart_with_following_index_are_accepted() {
        for ed in [
            St2067_2Edition::V2013,
            St2067_2Edition::V2016,
            St2067_2Edition::V2020,
        ] {
            assert!(codes(layout(24 * 60, 24 * 10, false), ed).is_empty());
        }
    }

    #[test]
    fn body_partitions_too_far_apart_are_reported() {
        let found = codes(layout(24 * 70, 24 * 10, false), St2067_2Edition::V2016);
        assert_eq!(found, ["ST2067-2:2016:5.1.3/BodyPartitionSpacing"]);
        // The last partition may be short or long.
        assert!(codes(layout(24 * 60, 24 * 200, false), St2067_2Edition::V2016).is_empty());
    }

    #[test]
    fn index_not_in_the_next_partition_is_reported() {
        let found = codes(layout(24 * 60, 24 * 10, true), St2067_2Edition::V2020);
        assert_eq!(found, ["ST2067-2:2020:5.1.4/IndexPartitionNotFollowing"]);
    }

    /// §5.1.4 against every edit unit a segment indexes: one segment after
    /// the first essence partition that also indexes the second does not
    /// follow the second. Also in ST 2067-5, where the index tables are not
    /// distributed either.
    #[test]
    fn a_segment_that_also_indexes_a_later_partition_does_not_follow_it() {
        let all: Vec<u64> = (0..1680u64).map(|i| i * FRAME).collect();
        let parts = [
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], frames(1440)),
            part(0x03, 0, 0, segment(0, &all), vec![]),
            part(0x03, 1, 1440 * FRAME, vec![], frames(240)),
            part(0x04, 0, 0, vec![], vec![]),
        ];
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.1.4/IndexPartitionNotFollowing",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.1.4/IndexPartitionNotFollowing",
            ),
        ] {
            assert_eq!(codes(file(&parts), ed), [code]);
        }
        assert_eq!(
            ec_codes(file(&parts)),
            ["ST2067-5:2020:5.1.6/IndexTablesNotDistributed"]
        );
        // With a copy of the segment after the second partition too, each
        // partition is followed by its index.
        let mut copied = parts.to_vec();
        copied[4].index = segment(0, &all);
        assert!(codes(file(&copied), St2067_2Edition::V2020).is_empty());
    }

    #[test]
    fn real_track_files() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mxf");
        let read = |name: &str| std::fs::read(dir.join(name)).unwrap();
        for name in ["audio1.mxf", "video1.mxf", "video2.mxf"] {
            assert!(
                codes(read(name), St2067_2Edition::V2016).is_empty(),
                "{name}"
            );
        }
        // Its clip-wrapped audio is indexed in a body partition before the
        // essence partition.
        assert_eq!(
            codes(read("audio2.mxf"), St2067_2Edition::V2016),
            ["ST2067-2:2016:5.1.4/IndexPartitionNotFollowing"]
        );
    }

    #[test]
    fn the_first_essence_element_is_read() {
        let mut essence = Vec::new();
        klv(&mut essence, &ESSENCE_KEY, b"<tt/>");
        let bytes = file(&[
            Part {
                kind: 0x02,
                body_sid: 0,
                body_offset: 0,
                index: vec![],
                essence: vec![],
            },
            Part {
                kind: 0x03,
                body_sid: 1,
                body_offset: 0,
                index: vec![],
                essence,
            },
            Part {
                kind: 0x04,
                body_sid: 0,
                body_offset: 0,
                index: vec![],
                essence: vec![],
            },
        ]);
        assert_eq!(
            first_essence_element(&mut Cursor::new(bytes)).as_deref(),
            Some(&b"<tt/>"[..])
        );
    }

    #[test]
    fn generic_streams_tell_the_key_of_their_first_item() {
        const GS_DATA: [u8; 16] = [
            0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x0c, 0x0d, 0x01, 0x05, 0x09, 0x01, 0x00,
            0x00, 0x00,
        ];
        const FILL: [u8; 16] = [
            0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x02, 0x03, 0x01, 0x02, 0x10, 0x01, 0x00,
            0x00, 0x00,
        ];
        let gs = |body_sid: u32, essence: Vec<u8>| Part {
            kind: 0x03,
            body_sid,
            body_offset: 0,
            index: vec![],
            essence,
        };
        let mut png = Vec::new();
        klv(&mut png, &FILL, &[0; 4]);
        klv(&mut png, &GS_DATA, b"\x89PNG");
        let mut fill_only = Vec::new();
        klv(&mut fill_only, &FILL, &[0; 4]);
        let mut bytes = file(&[
            Part {
                kind: 0x02,
                body_sid: 0,
                body_offset: 0,
                index: vec![],
                essence: vec![],
            },
            gs(2, png),
            gs(3, encrypted(0x0d, 4, 16)),
            gs(4, fill_only),
            Part {
                kind: 0x04,
                body_sid: 0,
                body_offset: 0,
                index: vec![],
                essence: vec![],
            },
        ]);
        // Mark the body partitions as Generic Stream partitions (ST 410).
        let pack = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x03,
        ];
        for at in 0..bytes.len() - pack.len() {
            if bytes[at..at + pack.len()] == pack {
                bytes[at + 14] = 0x11;
            }
        }
        let streams = generic_streams(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(streams.len(), 3, "{streams:#?}");
        assert!(streams[0].is_data_element() && !streams[0].is_encrypted());
        assert_eq!(streams[0].len, 4);
        // An encrypted resource (ST 429-5 §8) is not a data element.
        assert!(streams[1].is_encrypted() && !streams[1].is_data_element());
        // A partition with only fill has no resource.
        assert_eq!((streams[2].len, streams[2].key), (0, None));
        assert!(!streams[2].is_data_element());

        // ST 429-5 §6: what follows each pack.
        let mut two = Vec::new();
        klv(&mut two, &GS_DATA, b"\x89PNG");
        klv(&mut two, &FILL, &[0; 4]);
        klv(&mut two, &GS_DATA, b"\x89PNG");
        let mut bytes = file(&[
            Part {
                kind: 0x02,
                body_sid: 1,
                body_offset: 0,
                index: vec![],
                essence: vec![],
            },
            gs(2, two),
            gs(3, encrypted(0x0d, 4, 16)),
            Part {
                kind: 0x04,
                body_sid: 0,
                body_offset: 0,
                index: vec![],
                essence: vec![],
            },
        ]);
        for at in 0..bytes.len() - pack.len() {
            if bytes[at..at + pack.len()] == pack {
                bytes[at + 14] = 0x11;
            }
        }
        let l = generic_stream_layout(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(l.partitions, 4);
        assert_eq!(l.other_sids, [1]);
        assert_eq!(l.streams.len(), 2);
        let (a, b) = (&l.streams[0], &l.streams[1]);
        assert_eq!((a.body_sid, a.items, a.fill_before), (2, 2, false));
        assert_eq!(a.first.map(|(_, k)| k), Some(GS_DATA));
        assert!(a.triplet.is_none());
        assert_eq!((b.body_sid, b.items), (3, 1));
        assert!(b.triplet.is_some());
        assert!(l.index_body_sids.is_empty());

        // A last Generic Stream partition without a footer: the Random
        // Index Pack after its resource is not a second item.
        let mut one = Vec::new();
        klv(&mut one, &GS_DATA, b"\x89PNG");
        let mut bytes = file(&[
            Part {
                kind: 0x02,
                body_sid: 1,
                body_offset: 0,
                index: segment(0, &[0]),
                essence: vec![],
            },
            gs(2, one),
        ]);
        for at in 0..bytes.len() - pack.len() {
            if bytes[at..at + pack.len()] == pack {
                bytes[at + 14] = 0x11;
            }
        }
        let l = generic_stream_layout(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(l.streams.len(), 1);
        assert_eq!((l.streams[0].body_sid, l.streams[0].items), (2, 1));
        // The header's index table segment, which gives BodySID 1.
        assert_eq!(
            l.index_body_sids.iter().map(|s| s.1).collect::<Vec<_>>(),
            [1]
        );
    }

    /// ST 429-5 §8 through `check_timed_text_partitions`: a broken index
    /// table segment does not make the essence plaintext.
    #[test]
    fn an_unreadable_index_leaves_essence_encryption_unknown() {
        const GS_KEY: [u8; 16] = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x03,
            0x04, 0x00,
        ];
        let tt = |index: Vec<u8>, essence: Vec<u8>| {
            let mut bytes = file(&[
                Part {
                    kind: 0x02,
                    body_sid: 1,
                    body_offset: 0,
                    index,
                    essence,
                },
                Part {
                    kind: 0x03,
                    body_sid: 2,
                    body_offset: 0,
                    index: vec![],
                    essence: encrypted(0x0d, 4, 16),
                },
                Part {
                    kind: 0x04,
                    body_sid: 0,
                    body_offset: 0,
                    index: vec![],
                    essence: vec![],
                },
            ]);
            for at in 0..bytes.len() - 14 {
                if bytes[at..at + 14] == GS_KEY[..14] {
                    bytes[at + 14] = 0x11;
                }
            }
            crate::mxf::timed_text_partitions::check_timed_text_partitions(
                &mut Cursor::new(bytes),
                "",
                Path::new("/tt.mxf"),
                St2067_2Edition::V2020,
            )
            .into_iter()
            .any(|i| i.code.ends_with("/AncillaryResourceEncryptedAlone"))
        };
        let mut broken = segment(0, &[0]);
        // The first item of the segment runs past its end.
        broken[22..24].copy_from_slice(&[0xff, 0xff]);
        let mut plain = Vec::new();
        klv(&mut plain, &ESSENCE_KEY, b"<tt/>");
        // Plaintext essence and a readable index: reported.
        assert!(tt(segment(0, &[0]), plain.clone()));
        // Encrypted essence: not reported, whatever the index.
        assert!(!tt(broken.clone(), encrypted(0x0d, 4, 16)));
        assert!(!tt(segment(0, &[0]), encrypted(0x0d, 4, 16)));
        // Plaintext essence behind a broken index: not known, not reported.
        assert!(!tt(broken, plain));
    }

    #[test]
    fn without_rip_or_footer_link_nothing_is_reported() {
        let mut bytes = layout(24 * 70, 24 * 10, true);
        let len = bytes.len();
        bytes[len - 1] ^= 0xff; // break the RIP length
                                // No FooterPartition to walk back from.
        bytes[20 + 24..20 + 32].copy_from_slice(&0u64.to_be_bytes());
        assert!(codes(bytes, St2067_2Edition::V2016).is_empty());
    }

    #[test]
    fn index_segments_repeated_in_the_footer_are_not_late() {
        // Each body partition is indexed in the next partition, and the
        // footer repeats both segments (ST 377-1 allows it).
        let a = 24 * 60;
        let b = 24 * 10;
        let first: Vec<u64> = (0..a as u64).map(|i| i * FRAME).collect();
        let second: Vec<u64> = (a as u64..(a + b) as u64).map(|i| i * FRAME).collect();
        let part = |kind, body_sid, body_offset, index, essence| Part {
            kind,
            body_sid,
            body_offset,
            index,
            essence,
        };
        let bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], frames(a)),
            part(0x03, 1, a as u64 * FRAME, segment(0, &first), frames(b)),
            part(
                0x04,
                0,
                0,
                [segment(0, &first), segment(a as i64, &second)].concat(),
                vec![],
            ),
        ]);
        assert!(codes(bytes, St2067_2Edition::V2020).is_empty());
    }

    /// A header partition pack whose value is `v`.
    fn header_pack(v: &[u8]) -> Vec<u8> {
        let key = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x02,
            0x04, 0x00,
        ];
        let mut out = Vec::new();
        klv(&mut out, &key, v);
        out
    }

    #[test]
    fn a_huge_essence_container_count_is_bounded_by_the_pack() {
        let mut v = vec![0u8; 88 + 16];
        v[80..84].copy_from_slice(&u32::MAX.to_be_bytes());
        v[84..88].copy_from_slice(&16u32.to_be_bytes());
        let bytes = header_pack(&v);
        let len = bytes.len() as u64;
        let p = read_pack(&mut Cursor::new(bytes), 0, len).unwrap();
        assert_eq!(p.essence_containers.len(), 1);
    }

    #[test]
    fn a_huge_index_entry_count_is_bounded_by_the_item() {
        let mut v = Vec::new();
        v.extend_from_slice(&0x3f0au16.to_be_bytes());
        v.extend_from_slice(&(8u16 + 11).to_be_bytes());
        v.extend_from_slice(&u32::MAX.to_be_bytes());
        v.extend_from_slice(&11u32.to_be_bytes());
        v.extend_from_slice(&[0, 0, 0x80]);
        v.extend_from_slice(&42u64.to_be_bytes());
        let s = parse_segment(&v, 0).unwrap();
        assert_eq!(s.offsets, [42]);
    }

    #[test]
    fn huge_lengths_and_positions_do_not_overflow() {
        // A pack at an offset near u64::MAX, and a BER length of 2^64 - 1.
        let mut bytes = header_pack(&[0u8; 88]);
        assert!(read_pack(&mut Cursor::new(bytes.clone()), u64::MAX - 4, u64::MAX).is_none());
        bytes.truncate(16);
        bytes.push(0x88);
        bytes.extend_from_slice(&u64::MAX.to_be_bytes());
        assert!(read_pack(&mut Cursor::new(bytes.clone()), 0, u64::MAX).is_none());
        assert!(codes(bytes.clone(), St2067_2Edition::V2020).is_empty());
        assert!(first_essence_element(&mut Cursor::new(bytes)).is_none());
        // Edit units at the ends of the i64 range.
        let seg = IndexSegment {
            start: i64::MAX,
            duration: i64::MAX,
            edit_unit_byte_count: 1,
            offsets: vec![0, 1],
            ..Default::default()
        };
        assert_eq!(edit_unit_at(&[&seg], 1), Some(i64::MAX));
        // A RIP that names a footer at the very end of the u64 range.
        let mut with_rip = header_pack(&[0u8; 88]);
        let key = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x11,
            0x01, 0x00,
        ];
        let mut value = Vec::new();
        value.extend_from_slice(&1u32.to_be_bytes());
        value.extend_from_slice(&u64::MAX.to_be_bytes());
        value.extend_from_slice(&(16u32 + 4 + 12 + 4).to_be_bytes());
        klv(&mut with_rip, &key, &value);
        assert!(codes(with_rip, St2067_2Edition::V2020).is_empty());
    }

    #[test]
    fn encrypted_essence_is_not_taken_as_frame_wrapped() {
        let encrypted = [
            0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x07, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x0b,
            0x01, 0x00,
        ];
        let mut multiple = encrypted;
        multiple[13] = 0x7f;
        assert!(frame_wrapped(&[J2K_FRAME]));
        assert!(!frame_wrapped(&[encrypted]));
        assert!(!frame_wrapped(&[multiple]));
    }

    #[test]
    fn wrapping_follows_the_labels_register_per_mapping() {
        let ul = |b13: u8, b14: u8, b15: u8| {
            let mut u = J2K_FRAME;
            (u[13], u[14], u[15]) = (b13, b14, b15);
            u
        };
        // JPEG 2000: FU, I1, I2 and P1 frame-wrapped, Cn clip-wrapped.
        for b in [0x01, 0x03, 0x04, 0x06] {
            assert_eq!(wrapping(&ul(0x0c, b, 0)), Some(Wrapping::Frame));
        }
        assert_eq!(wrapping(&ul(0x0c, 0x02, 0)), Some(Wrapping::Clip));
        // Broadcast Wave and AES3.
        assert_eq!(wrapping(&ul(0x06, 0x03, 0)), Some(Wrapping::Frame));
        assert_eq!(wrapping(&ul(0x06, 0x04, 0)), Some(Wrapping::Clip));
        // HEVC: the wrapping is in byte 16.
        assert_eq!(wrapping(&ul(0x20, 0x60, 0x01)), Some(Wrapping::Frame));
        assert_eq!(wrapping(&ul(0x20, 0x60, 0x02)), Some(Wrapping::Clip));
        // IAB is clip-wrapped although byte 15 is 01h; timed text names no
        // wrapping.
        assert_eq!(wrapping(&ul(0x1d, 0x01, 0x01)), Some(Wrapping::Clip));
        assert_eq!(wrapping(&ul(0x13, 0x01, 0x01)), None);
        // ISXD (class 14 label).
        let mut isxd = J2K_FRAME;
        isxd[8..].copy_from_slice(&[0x0e, 0x09, 0x06, 0x07, 0x01, 0x01, 0x01, 0x03]);
        assert_eq!(wrapping(&isxd), Some(Wrapping::Frame));
    }

    fn part(kind: u8, body_sid: u32, body_offset: u64, index: Vec<u8>, essence: Vec<u8>) -> Part {
        Part {
            kind,
            body_sid,
            body_offset,
            index,
            essence,
        }
    }

    #[test]
    fn index_summary_reads_rates_flags_and_the_first_offset() {
        let mut seg = segment(0, &[21, 42]);
        // Clear the Random Access flag of the second entry: the flags byte
        // of entry i is at 8 + 11 i + 2 into the entry array, which ends
        // the segment.
        let n = seg.len();
        seg[n - 11 + 2] = 0x00;
        let bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], frames(2)),
            part(0x04, 0, 0, seg, vec![]),
        ]);
        let s = index_summary(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(s.segments, 1);
        assert_eq!(s.rates, [(24, 1)]);
        assert_eq!(s.entries, 2);
        assert_eq!(s.not_random_access, 1);
        assert_eq!(s.without_entries, 0);
        assert_eq!(s.first_offset, Some(21));
        assert_eq!(s.offsets, [(0, 21), (1, 42)]);
    }

    /// Every Stream Offset is kept by edit unit; a segment repeated later
    /// in the file does not replace the first.
    #[test]
    fn index_summary_keeps_every_stream_offset() {
        let bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, segment(2, &[300, 400]), frames(2)),
            part(0x03, 0, 0, segment(0, &[100, 200]), vec![]),
            part(0x04, 0, 0, segment(2, &[9, 9]), vec![]),
        ]);
        let s = index_summary(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(s.offsets, [(0, 100), (1, 200), (2, 300), (3, 400)]);
        assert!(!s.offsets_cut);
    }

    #[test]
    fn essence_klvs_lists_the_essence_packets_only() {
        let bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, segment(0, &[0, 21]), frames(2)),
            part(0x04, 0, 0, vec![], vec![]),
        ]);
        let mut c = Cursor::new(bytes);
        let klvs = essence_klvs(&mut c).unwrap();
        assert_eq!(klvs.len(), 2);
        assert!(klvs
            .iter()
            .all(|k| k.key == ESSENCE_KEY && k.kl == 20 && k.len == 1));
        assert_eq!(klv_value(&mut c, &klvs[0], 1), Some(vec![0]));
        assert_eq!(klv_value(&mut c, &klvs[0], 0), None);
        assert!(!is_fill_key(&ESSENCE_KEY));
    }

    #[test]
    fn essence_klvs_tell_their_partition() {
        let bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], frames(1)),
            part(0x03, 1, FRAME, vec![], frames(1)),
            part(0x04, 0, 0, vec![], vec![]),
        ]);
        let klvs = essence_klvs(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(klvs.len(), 2);
        assert!(klvs[0].partition < klvs[1].partition);
        assert!(klvs[0].partition < klvs[0].value_at);
    }

    #[test]
    fn a_huge_header_byte_count_is_not_followed() {
        let mut bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], frames(1)),
            part(0x04, 0, 0, vec![], vec![]),
        ]);
        // The body partition pack: key, 4-byte length, 104-byte value with
        // HeaderByteCount at 32. Put its essence a few bytes short of
        // u64::MAX.
        let at = bytes
            .windows(15)
            .position(|w| w[..4] == [0x06, 0x0e, 0x2b, 0x34] && w[13] == 0x03 && w[14] == 0x04)
            .unwrap();
        let end = (at + 16 + 4 + 104) as u64;
        let count = u64::MAX - 5 - end;
        bytes[at + 20 + 32..at + 20 + 40].copy_from_slice(&count.to_be_bytes());
        assert!(essence_klvs(&mut Cursor::new(bytes.clone())).is_none());
        assert!(first_essence_element(&mut Cursor::new(bytes.clone())).is_none());
        let _ = index_summary(&mut Cursor::new(bytes));
    }

    // ─── ST 2067-5 ──────────────────────────────────────────────────────

    const WAV_CLIP: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x06, 0x02,
        0x00,
    ];

    fn ec_codes(bytes: Vec<u8>) -> Vec<String> {
        ec_codes_of(bytes, St2067_5Edition::V2020)
    }

    fn ec_codes_of(bytes: Vec<u8>, ed: St2067_5Edition) -> Vec<String> {
        check_essence_component(&mut Cursor::new(bytes), Path::new("/v.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    /// Frame-wrapped body partitions of the given lengths (edit units), each
    /// followed by an index partition of its own.
    fn frame_layout(lengths: &[usize]) -> Vec<Part> {
        let mut parts = vec![part(0x02, 0, 0, vec![], vec![])];
        let mut start = 0usize;
        for &n in lengths {
            let offsets: Vec<u64> = (start..start + n).map(|i| i as u64 * FRAME).collect();
            parts.push(part(0x03, 1, start as u64 * FRAME, vec![], frames(n)));
            parts.push(part(0x03, 0, 0, segment(start as i64, &offsets), vec![]));
            start += n;
        }
        parts.push(part(0x04, 0, 0, vec![], vec![]));
        parts
    }

    /// The picture elements [`essence_elements_each`] finds in `bytes`, or
    /// why it stopped.
    fn walk(bytes: Vec<u8>) -> (usize, Result<(), String>) {
        let mut n = 0;
        let walked = essence_elements_each(&mut Cursor::new(bytes), |_, item| {
            assert!(matches!(item, EssenceItem::Element { .. }));
            n += 1;
            true
        });
        (n, walked)
    }

    #[test]
    fn every_essence_element_is_walked() {
        let (n, walked) = walk(file(&frame_layout(&[3, 2])));
        assert_eq!((n, walked), (5, Ok(())));
    }

    /// A partition pack whose HeaderByteCount and IndexByteCount run past
    /// its partition does not hide its elements: the walk says so.
    #[test]
    fn a_partition_whose_byte_counts_run_past_it_stops_the_walk() {
        let mut bytes = file(&frame_layout(&[3, 2]));
        // The second body partition (the first of essence after the
        // first index): its IndexByteCount, at byte 40 of the pack value.
        let at = pack_values(&bytes)[3];
        bytes[at + 40..at + 48].copy_from_slice(&1_000_000u64.to_be_bytes());
        let (n, walked) = walk(bytes);
        assert_eq!(n, 3);
        let why = walked.unwrap_err();
        assert!(why.contains("IndexByteCount 1000000"), "{why}");
        assert!(why.contains("than the partition holds"), "{why}");
    }

    #[test]
    fn st2067_5_a_conformant_layout_passes() {
        assert_eq!(
            ec_codes(file(&frame_layout(&[1440, 1440, 240]))),
            Vec::<String>::new()
        );
    }

    /// ST 2067-5 §5.1.4: the essence partitions share one BodySID.
    #[test]
    fn st2067_5_interleaved_essence_containers_are_reported() {
        let mut parts = frame_layout(&[1440, 1440, 240]);
        parts[3].body_sid = 2;
        let codes = ec_codes(file(&parts));
        assert!(
            codes.contains(&"ST2067-5:2020:5.1.4/InterleavedEssenceContainers".to_string()),
            "{codes:?}"
        );
    }

    /// A second essence container, written after the first with offsets
    /// and an index table of its own, is reported as interleaved, and only
    /// that: the partitions of each container are placed and spaced against
    /// the index of their own BodySID.
    #[test]
    fn st2067_5_a_second_essence_container_is_only_interleaved() {
        let mut parts = frame_layout(&[1440, 240]);
        let footer = parts.pop().unwrap();
        let offsets: Vec<u64> = (0..24u64).map(|i| i * FRAME).collect();
        parts.push(part(0x03, 2, 0, vec![], frames(24)));
        parts.push(part(0x03, 0, 0, segment_of(2, 0, &offsets), vec![]));
        parts.push(footer);
        assert_eq!(
            ec_codes(file(&parts)),
            ["ST2067-5:2020:5.1.4/InterleavedEssenceContainers"]
        );
        assert!(codes(file(&parts), St2067_2Edition::V2020).is_empty());
        assert!(pack_codes(file(&parts), St377_1Edition::V2011).is_empty());
    }

    #[test]
    fn st2067_5_a_partition_with_index_and_essence_is_reported() {
        // ST 2067-2's own layout test puts the index of one partition in
        // the next essence partition.
        assert_eq!(
            ec_codes(layout(24 * 60, 24 * 10, false)),
            ["ST2067-5:2020:5.1.5/PartitionMixedContent"]
        );
    }

    /// ST 2067-5 §5.1.5: header metadata shares its partition with nothing
    /// else.
    #[test]
    fn st2067_5_header_metadata_with_essence_or_index_is_reported() {
        let mut parts = frame_layout(&[240]);
        parts[0] = part(0x02, 1, 0, vec![], frames(3));
        let mut bytes = file(&parts);
        // The first frame's bytes counted as header metadata.
        let header = pack_values(&bytes)[0];
        bytes[header + 32..header + 40].copy_from_slice(&FRAME.to_be_bytes());
        assert!(ec_codes(bytes).contains(&"ST2067-5:2020:5.1.5/PartitionMixedContent".to_string()));
        let mut parts = frame_layout(&[240]);
        parts[0] = part(0x02, 0, 0, segment(0, &[0]), vec![]);
        let mut bytes = file(&parts);
        let header = pack_values(&bytes)[0];
        bytes[header + 32..header + 40].copy_from_slice(&8u64.to_be_bytes());
        assert!(ec_codes(bytes).contains(&"ST2067-5:2020:5.1.5/PartitionMixedContent".to_string()));
    }

    #[test]
    fn st2067_5_irregular_body_partitions_are_reported() {
        assert_eq!(
            ec_codes(file(&frame_layout(&[1440, 1416, 240]))),
            ["ST2067-5:2020:5.1.5/BodyPartitionsIrregular"]
        );
        // Under a second of variation passes.
        assert!(ec_codes(file(&frame_layout(&[1440, 1430, 240]))).is_empty());
    }

    #[test]
    fn st2067_5_gaps_and_missing_index_tables_are_reported() {
        let mut parts = frame_layout(&[1440, 1440, 240]);
        parts.remove(4); // the index partition of the second body partition
        assert_eq!(
            ec_codes(file(&parts)),
            ["ST2067-5:2020:5.1.1/IndexTablesIncomplete"]
        );
        let none = [
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], frames(24)),
            part(0x04, 0, 0, vec![], vec![]),
        ];
        assert_eq!(
            ec_codes(file(&none)),
            ["ST2067-5:2020:5.1.1/IndexTablesIncomplete"]
        );
    }

    #[test]
    fn st2067_5_index_tables_in_one_partition_are_not_distributed() {
        let a: Vec<u64> = (0..1440u64).map(|i| i * FRAME).collect();
        let b: Vec<u64> = (1440..1680u64).map(|i| i * FRAME).collect();
        let parts = [
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], frames(1440)),
            part(0x03, 1, 1440 * FRAME, vec![], frames(240)),
            part(
                0x04,
                0,
                0,
                [segment(0, &a), segment(1440, &b)].concat(),
                vec![],
            ),
        ];
        assert_eq!(
            ec_codes(file(&parts)),
            ["ST2067-5:2020:5.1.6/IndexTablesNotDistributed"]
        );
    }

    #[test]
    fn st2067_5_clip_wrapped_pcm_layout() {
        let offsets: Vec<u64> = vec![0];
        let clip = |extra_body: bool, index: Vec<u8>| {
            let mut parts = vec![
                part(0x02, 0, 0, vec![], vec![]),
                part(0x03, 0, 0, index, vec![]),
                part(0x03, 1, 0, vec![], elements(0x16, 1, 3)),
            ];
            if extra_body {
                parts.push(part(0x03, 1, FRAME, vec![], elements(0x16, 1, 3)));
            }
            parts.push(part(0x04, 0, 0, vec![], vec![]));
            file_with(&parts, WAV_CLIP)
        };
        // A calculated index table: EditUnitByteCount, no entries.
        let mut cbr = Vec::new();
        {
            let mut v = Vec::new();
            let mut item = |tag: u16, data: &[u8]| {
                v.extend_from_slice(&tag.to_be_bytes());
                v.extend_from_slice(&(data.len() as u16).to_be_bytes());
                v.extend_from_slice(data);
            };
            item(0x3f0b, &[0, 0, 0xbb, 0x80, 0, 0, 0, 1]);
            item(0x3f0c, &0i64.to_be_bytes());
            item(0x3f0d, &0i64.to_be_bytes());
            item(0x3f05, &6u32.to_be_bytes());
            item(0x3f06, &1u32.to_be_bytes());
            klv(&mut cbr, &INDEX_KEY, &v);
        }
        assert_eq!(ec_codes(clip(false, cbr.clone())), Vec::<String>::new());
        assert_eq!(
            ec_codes(clip(true, cbr)),
            [
                "ST2067-5:2020:5.1.5/ClipWrappedPartitions",
                "ST2067-5:2020:5.1.1/AudioEssenceNotClipWrapped"
            ]
        );
        assert_eq!(
            ec_codes(clip(false, segment(0, &offsets))),
            ["ST2067-5:2020:5.1.8/AudioIndexNotCalculated"]
        );
    }

    /// A Generic Container element key of type `ty` (15h picture, 16h
    /// sound, 17h data).
    fn element_key(ty: u8) -> [u8; 16] {
        let mut k = ESSENCE_KEY;
        k[12] = ty;
        k
    }

    /// `n` elements of type `ty` with `len`-byte values.
    fn elements(ty: u8, n: usize, len: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for _ in 0..n {
            klv(&mut out, &element_key(ty), &vec![0; len]);
        }
        out
    }

    /// `n` Frame-Wrapped ANC Elements (ST 436-1, key byte 15 02h) with
    /// `len`-byte values.
    fn anc_elements(n: usize, len: usize) -> Vec<u8> {
        let mut key = element_key(0x17);
        key[14] = 0x02;
        let mut out = Vec::new();
        for _ in 0..n {
            klv(&mut out, &key, &vec![0; len]);
        }
        out
    }

    /// A constant bit rate index table segment at 24 fps.
    fn cbr_segment(eubc: u32, duration: i64) -> Vec<u8> {
        let mut v = Vec::new();
        let mut item = |tag: u16, data: &[u8]| {
            v.extend_from_slice(&tag.to_be_bytes());
            v.extend_from_slice(&(data.len() as u16).to_be_bytes());
            v.extend_from_slice(data);
        };
        item(0x3c0a, &[0x5a; 16]);
        item(0x3f0b, &[0, 0, 0, 24, 0, 0, 0, 1]);
        item(0x3f0c, &0i64.to_be_bytes());
        item(0x3f0d, &duration.to_be_bytes());
        item(0x3f05, &eubc.to_be_bytes());
        item(0x3f06, &1u32.to_be_bytes());
        let mut out = Vec::new();
        klv(&mut out, &INDEX_KEY, &v);
        out
    }

    /// Header, one essence body partition, one index body partition after
    /// it, footer.
    fn clip_file(label: [u8; 16], essence: Vec<u8>, index: Vec<u8>) -> Vec<u8> {
        file_with(
            &[
                part(0x02, 0, 0, vec![], vec![]),
                part(0x03, 1, 0, vec![], essence),
                part(0x03, 0, 0, index, vec![]),
                part(0x04, 0, 0, vec![], vec![]),
            ],
            label,
        )
    }

    const IAB: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x0d, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x1d, 0x01,
        0x01,
    ];
    const MGA_FRAME: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x0d, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x25, 0x01,
        0x00,
    ];
    /// The ST 436 ANC Packet mapping (020e), frame-wrapped data.
    const ANC_FRAME: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x09, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x0e, 0x00,
        0x00,
    ];
    /// The MPEG-2 elementary stream mapping of video stream 0, frame-wrapped
    /// (020460 01): a mapping whose elements imferno does not compare with
    /// its label.
    const MPEG_FRAME: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x02, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x04, 0x60,
        0x01,
    ];
    const TIMED_TEXT: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x0a, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x13, 0x01,
        0x01,
    ];
    const V2013: St2067_5Edition = St2067_5Edition::V2013;
    const V2020: St2067_5Edition = St2067_5Edition::V2020;

    /// §5.1.1 item 4: audio essence is clip-wrapped, told from the essence
    /// (one element), whatever the label. Both editions.
    #[test]
    fn st2067_5_audio_in_more_than_one_element_is_not_clip_wrapped() {
        for (ed, code) in [
            (V2013, "ST2067-5:2013:5.1.1/AudioEssenceNotClipWrapped"),
            (V2020, "ST2067-5:2020:5.1.1/AudioEssenceNotClipWrapped"),
        ] {
            let one = clip_file(IAB, elements(0x16, 1, 30), segment(0, &[0]));
            assert!(ec_codes_of(one, ed).is_empty());
            let offsets: Vec<u64> = (0..3).map(|i| i * 50).collect();
            let three = clip_file(IAB, elements(0x16, 3, 30), segment(0, &offsets));
            assert_eq!(ec_codes_of(three, ed), [code]);
        }
    }

    /// §5.1.1 item 5: data essence is one element (clip) or one element per
    /// edit unit (frame). Both editions.
    #[test]
    fn st2067_5_data_is_clip_or_frame_wrapped() {
        let frames_of = |n: usize, indexed: usize| {
            let offsets: Vec<u64> = (0..indexed as u64).map(|i| i * FRAME).collect();
            file_with(
                &[
                    part(0x02, 0, 0, vec![], vec![]),
                    part(0x03, 1, 0, vec![], anc_elements(n, 1)),
                    part(0x03, 0, 0, segment(0, &offsets), vec![]),
                    part(0x04, 0, 0, vec![], vec![]),
                ],
                ANC_FRAME,
            )
        };
        for (ed, code) in [
            (V2013, "ST2067-5:2013:5.1.1/DataNotClipOrFrameWrapped"),
            (V2020, "ST2067-5:2020:5.1.1/DataNotClipOrFrameWrapped"),
        ] {
            assert!(ec_codes_of(frames_of(4, 4), ed).is_empty());
            assert_eq!(ec_codes_of(frames_of(4, 2), ed), [code]);
            // A constant bit rate index: every element is one edit unit.
            let cbr = |eubc: u32| {
                ec_codes_of(
                    clip_file(ANC_FRAME, anc_elements(3, 1), cbr_segment(eubc, 0)),
                    ed,
                )
            };
            assert!(cbr(21).is_empty());
            assert_eq!(cbr(42), [code]);
            // One element: clip-wrapped.
            let one = clip_file(ANC_FRAME, anc_elements(1, 9), segment(0, &[0]));
            assert!(ec_codes_of(one, ed).is_empty());
        }
    }

    /// §5.1.8: audio whose constant bit rate index table does not fit the
    /// essence is variable bit rate and needs a VBR index table. Both
    /// editions.
    #[test]
    fn st2067_5_variable_bit_rate_audio_needs_a_vbr_index() {
        for (ed, code) in [
            (V2013, "ST2067-5:2013:5.1.8/AudioIndexNotVariable"),
            (V2020, "ST2067-5:2020:5.1.8/AudioIndexNotVariable"),
        ] {
            let clip = |eubc: u32, duration: i64| {
                ec_codes_of(
                    clip_file(IAB, elements(0x16, 1, 10), cbr_segment(eubc, duration)),
                    ed,
                )
            };
            assert!(clip(5, 2).is_empty());
            assert!(clip(5, 0).is_empty());
            assert_eq!(clip(5, 3), [code]);
            assert_eq!(clip(3, 0), [code]);
            // Frame-wrapped: each element is one edit unit of EditUnitByteCount.
            let mut essence = elements(0x16, 2, 1);
            essence.extend(elements(0x16, 1, 2));
            let codes = ec_codes_of(clip_file(MGA_FRAME, essence, cbr_segment(21, 3)), ed);
            assert!(codes.iter().any(|c| c == code), "{codes:?}");
            // A VBR index table is what variable bit rate audio needs.
            let vbr = clip_file(IAB, elements(0x16, 1, 10), segment(0, &[0]));
            assert!(ec_codes_of(vbr, ed).is_empty());
        }
        // PCM audio is constant bit rate (AudioIndexNotCalculated).
        let pcm = clip_file(WAV_CLIP, elements(0x16, 1, 10), cbr_segment(3, 0));
        assert!(ec_codes_of(pcm, V2020).is_empty());
    }

    /// §5.1.5: the index table of a clip-wrapped file is in a body partition
    /// of its own, not in the footer; timed text is clip-wrapped (ST 429-5).
    /// Both editions.
    #[test]
    fn st2067_5_clip_wrapped_index_sits_in_a_body_partition() {
        let footer_index = |label| {
            file_with(
                &[
                    part(0x02, 0, 0, vec![], vec![]),
                    part(0x03, 1, 0, vec![], elements(0x17, 1, 9)),
                    part(0x04, 0, 0, segment(0, &[0]), vec![]),
                ],
                label,
            )
        };
        for (ed, code) in [
            (V2013, "ST2067-5:2013:5.1.5/ClipWrappedPartitions"),
            (V2020, "ST2067-5:2020:5.1.5/ClipWrappedPartitions"),
        ] {
            assert_eq!(ec_codes_of(footer_index(TIMED_TEXT), ed), [code]);
            let in_body = clip_file(TIMED_TEXT, elements(0x17, 1, 9), segment(0, &[0]));
            assert!(ec_codes_of(in_body, ed).is_empty());
        }
    }

    /// §5.1.1 item 9 and §5.1.7: index tables that leave edit units out are
    /// reported under the 2013 edition too.
    #[test]
    fn st2067_5_2013_incomplete_index_tables_are_reported() {
        let mut parts = frame_layout(&[1440, 1440, 240]);
        parts.remove(4);
        assert_eq!(
            ec_codes_of(file(&parts), V2013),
            ["ST2067-5:2013:5.1.1/IndexTablesIncomplete"]
        );
    }

    /// An encrypted triplet (ST 429-6) carrying an element of type `ty`
    /// whose value is `source_len` bytes, with `cipher` bytes of encrypted
    /// source.
    fn encrypted(ty: u8, source_len: u64, cipher: usize) -> Vec<u8> {
        let mut v = Vec::new();
        for item in [
            &[7u8; 16][..],
            &[0u8; 8][..],
            &element_key(ty)[..],
            &source_len.to_be_bytes()[..],
            &vec![0u8; cipher][..],
        ] {
            v.push(0x83);
            v.extend_from_slice(&(item.len() as u32).to_be_bytes()[1..]);
            v.extend_from_slice(item);
        }
        let mut out = Vec::new();
        let key = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x04, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x7e,
            0x01, 0x00,
        ];
        klv(&mut out, &key, &v);
        out
    }

    /// An encrypted triplet (ST 429-6) with the given Plaintext Offset and
    /// Source Length, and the items after the Encrypted Source: none, the
    /// Track File ID and Sequence Number, or those and a MIC of `mic`
    /// bytes.
    fn triplet(plaintext_offset: u64, source_len: u64, tail: usize, mic: usize) -> Vec<u8> {
        let mut v = Vec::new();
        let mut items: Vec<Vec<u8>> = vec![
            vec![7u8; 16],
            plaintext_offset.to_be_bytes().to_vec(),
            element_key(0x05).to_vec(),
            source_len.to_be_bytes().to_vec(),
            vec![0u8; 48],
        ];
        if tail >= 2 {
            items.push(vec![9u8; 16]);
            items.push(1u64.to_be_bytes().to_vec());
        }
        if tail >= 3 {
            items.push(vec![5u8; mic]);
        }
        for item in items {
            v.push(0x83);
            v.extend_from_slice(&(item.len() as u32).to_be_bytes()[1..]);
            v.extend_from_slice(&item);
        }
        let mut out = Vec::new();
        let key = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x04, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x7e,
            0x01, 0x00,
        ];
        klv(&mut out, &key, &v);
        out
    }

    /// The Source Key of an encrypted triplet (ST 429-6) is read with it:
    /// the element it holds.
    #[test]
    fn essence_klvs_read_the_source_key_of_a_triplet() {
        let mut essence = triplet(48, 48, 3, 20);
        klv(&mut essence, &element_key(0x05), &[1, 2, 3]);
        let bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], essence),
            part(0x04, 0, 0, vec![], vec![]),
        ]);
        let klvs = essence_klvs(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(klvs.len(), 2);
        assert!(klvs[0].is_encrypted());
        assert_eq!(klvs[0].source_key, Some(element_key(0x05)));
        assert_eq!(klvs[0].element_key(), Some(&element_key(0x05)));
        assert!(!klvs[1].is_encrypted());
        assert_eq!(klvs[1].source_key, None);
        assert_eq!(klvs[1].element_key(), Some(&element_key(0x05)));
    }

    #[test]
    fn the_first_encrypted_triplets_are_read() {
        let mut essence = Vec::new();
        essence.extend(triplet(48, 48, 3, 20));
        essence.extend(triplet(0, 48, 3, 20));
        essence.extend(triplet(48, 48, 0, 0));
        essence.extend(triplet(48, 48, 2, 0));
        essence.extend(triplet(48, 48, 3, 0));
        // Not a triplet: left out.
        klv(&mut essence, &element_key(0x05), &[1, 2, 3]);
        for _ in 0..10 {
            essence.extend(triplet(48, 48, 3, 20));
        }
        let bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], essence),
            part(0x04, 0, 0, vec![], vec![]),
        ]);
        let t = first_encrypted_triplets(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(t.len(), MAX_TRIPLETS_READ);
        let got: Vec<(u64, u64, Option<u64>)> = t
            .iter()
            .take(5)
            .map(|t| (t.plaintext_offset, t.source_length, t.mic_len))
            .collect();
        assert_eq!(
            got,
            [
                (48, 48, Some(20)),
                (0, 48, Some(20)),
                (48, 48, None),
                (48, 48, None),
                (48, 48, Some(0)),
            ]
        );
        assert!(t.windows(2).all(|w| w[0].at < w[1].at));
    }

    #[test]
    fn st382_wave_clip_elements_have_an_8_byte_length() {
        let mut key = element_key(0x16);
        key[14] = 0x02;
        let with = |long: bool| {
            let mut essence = Vec::new();
            if long {
                essence.extend_from_slice(&key);
                essence.push(0x87);
                essence.extend_from_slice(&6u64.to_be_bytes()[1..]);
                essence.extend_from_slice(&[0u8; 6]);
            } else {
                klv(&mut essence, &key, &[0u8; 6]);
            }
            file(&[
                part(0x02, 0, 0, vec![], vec![]),
                part(0x03, 1, 0, vec![], essence),
                part(0x04, 0, 0, vec![], vec![]),
            ])
        };
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.3.3/WaveClipLengthNotEightBytes",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.3.3/WaveClipLengthNotEightBytes",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.3.3/WaveClipLengthNotEightBytes",
            ),
        ] {
            let found = |long| -> Vec<String> {
                check_wave_clip_lengths(
                    &mut Cursor::new(with(long)),
                    Path::new("/a.mxf"),
                    ed,
                    Some(6),
                )
                .into_iter()
                .map(|i| i.code)
                .collect()
            };
            assert!(found(true).is_empty());
            assert_eq!(found(false), [code]);
        }
    }

    #[test]
    fn st382_sound_elements_are_wave_clip_wrapped() {
        let with = |ty: u8| {
            let mut key = element_key(0x16);
            key[14] = ty;
            let mut essence = Vec::new();
            essence.extend_from_slice(&key);
            essence.push(0x87);
            essence.extend_from_slice(&6u64.to_be_bytes()[1..]);
            essence.extend(std::iter::repeat_n(0u8, 6));
            file(&[
                part(0x02, 0, 0, vec![], vec![]),
                part(0x03, 1, 0, vec![], essence),
                part(0x04, 0, 0, vec![], vec![]),
            ])
        };
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.3.3/AudioElementNotClipWrapped",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.3.3/AudioElementNotClipWrapped",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.3.3/AudioElementNotClipWrapped",
            ),
        ] {
            let found = |ty| {
                check_wave_clip_lengths(
                    &mut Cursor::new(with(ty)),
                    Path::new("/a.mxf"),
                    ed,
                    Some(6),
                )
            };
            assert!(found(0x02).is_empty());
            for ty in [0x01, 0x03, 0x04] {
                let f = found(ty);
                assert_eq!(
                    f.iter().map(|i| i.code.as_str()).collect::<Vec<_>>(),
                    [code]
                );
                assert!(f[0].location.offset.is_some_and(|o| o > 0));
            }
        }
    }

    /// ST 382 §6.5.6: the clip is one element; audio cut into two Wave
    /// Clip-Wrapped Elements is not clip-wrapped either.
    #[test]
    fn st382_wave_clip_audio_is_one_element() {
        let mut key = element_key(0x16);
        key[14] = 0x02;
        let with = |n: usize| {
            let mut essence = Vec::new();
            for _ in 0..n {
                essence.extend_from_slice(&key);
                essence.push(0x87);
                essence.extend_from_slice(&6u64.to_be_bytes()[1..]);
                essence.extend(std::iter::repeat_n(0u8, 6));
            }
            file(&[
                part(0x02, 0, 0, vec![], vec![]),
                part(0x03, 1, 0, vec![], essence),
                part(0x04, 0, 0, vec![], vec![]),
            ])
        };
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.3.3/AudioElementNotClipWrapped",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.3.3/AudioElementNotClipWrapped",
            ),
        ] {
            let found = |n| {
                check_wave_clip_lengths(&mut Cursor::new(with(n)), Path::new("/a.mxf"), ed, Some(6))
                    .into_iter()
                    .map(|i| i.code)
                    .collect::<Vec<_>>()
            };
            assert!(found(1).is_empty());
            assert_eq!(found(2), [code]);
        }
    }

    /// ST 2067-2 §5.4.2 with ST 429-5 §7.1: the Timed Text Resource is one
    /// essence element.
    #[test]
    fn timed_text_is_one_element() {
        let with = |n: usize| {
            file_with(
                &[
                    part(0x02, 0, 0, vec![], vec![]),
                    part(0x03, 1, 0, vec![], elements(0x17, n, 5)),
                    part(0x03, 0, 0, segment(0, &[0]), vec![]),
                    part(0x04, 0, 0, vec![], vec![]),
                ],
                TIMED_TEXT,
            )
        };
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.4.2/TimedTextNotSingleElement",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.4.2/TimedTextNotSingleElement",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.4.2/TimedTextNotSingleElement",
            ),
        ] {
            assert!(codes(with(1), ed).is_empty());
            assert_eq!(codes(with(2), ed), [code]);
        }
    }

    /// ST 2067-2 §5.4.2 with ST 429-5 §7.2: the index table of the Timed
    /// Text Resource is one entry, with EditUnitByteCount 0.
    #[test]
    fn timed_text_index_is_one_entry() {
        let with = |index: Vec<u8>| {
            file_with(
                &[
                    part(0x02, 0, 0, vec![], vec![]),
                    part(0x03, 1, 0, vec![], elements(0x17, 1, 5)),
                    part(0x03, 0, 0, index, vec![]),
                    part(0x04, 0, 0, vec![], vec![]),
                ],
                TIMED_TEXT,
            )
        };
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.4.2/TimedTextIndexNotSingleEntry",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.4.2/TimedTextIndexNotSingleEntry",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.4.2/TimedTextIndexNotSingleEntry",
            ),
        ] {
            assert!(codes(with(segment(0, &[0])), ed).is_empty());
            assert_eq!(codes(with(segment(0, &[0, 0])), ed), [code]);
            assert_eq!(codes(with(cbr_segment(25, 0)), ed), [code]);
        }
    }

    /// ST 2067-5 §5.2.2: the label corresponds to the essence elements.
    #[test]
    fn st2067_5_the_label_corresponds_to_the_elements() {
        // The Generic Stream mapping of EBU STL (container kind 03h).
        const STL: [u8; 16] = [
            0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x0a, 0x0d, 0x01, 0x03, 0x01, 0x03, 0x01,
            0x00, 0x00,
        ];
        for (ed, code) in [
            (V2013, "ST2067-5:2013:5.2.2/EssenceContainerLabelMismatch"),
            (V2020, "ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch"),
        ] {
            // Picture elements.
            let of = |label| ec_codes_of(file_with(&frame_layout(&[24]), label), ed);
            assert!(of(J2K_FRAME).is_empty());
            assert_eq!(of(STL), [code]);
            assert_eq!(of(ANC_FRAME), [code]);
            // A mapping whose elements are not compared with its label.
            assert!(of(MPEG_FRAME).is_empty());
        }
    }

    #[test]
    fn st382_wave_clip_elements_hold_whole_sample_frames() {
        let mut key = element_key(0x16);
        key[14] = 0x02;
        let with = |len: usize| {
            let mut essence = Vec::new();
            essence.extend_from_slice(&key);
            essence.push(0x87);
            essence.extend_from_slice(&(len as u64).to_be_bytes()[1..]);
            essence.extend(std::iter::repeat_n(0u8, len));
            file(&[
                part(0x02, 0, 0, vec![], vec![]),
                part(0x03, 1, 0, vec![], essence),
                part(0x04, 0, 0, vec![], vec![]),
            ])
        };
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.3.3/WaveClipNotWholeSamples",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.3.3/WaveClipNotWholeSamples",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.3.3/WaveClipNotWholeSamples",
            ),
        ] {
            let found = |len, ba| -> Vec<ValidationIssue> {
                check_wave_clip_lengths(&mut Cursor::new(with(len)), Path::new("/a.mxf"), ed, ba)
            };
            // Two frames of 3 channels of 24 bits: whole.
            assert!(found(18, Some(9)).is_empty());
            // Not read without a Block Align, or with 0.
            assert!(found(19, None).is_empty());
            assert!(found(19, Some(0)).is_empty());
            let partial = found(19, Some(9));
            assert_eq!(
                partial.iter().map(|i| i.code.as_str()).collect::<Vec<_>>(),
                [code]
            );
            // At the element's key.
            let at = partial[0].location.offset;
            assert!(at.is_some_and(|o| o > 0), "{at:?}");
        }
    }

    #[test]
    fn every_item_of_an_encrypted_triplet_is_read() {
        let bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], triplet(40, 48, 3, 20)),
            part(0x04, 0, 0, vec![], vec![]),
        ]);
        let t = first_encrypted_triplets(&mut Cursor::new(bytes)).unwrap()[0];
        assert_eq!(t.context_link, [7; 16]);
        assert_eq!(t.source_key, element_key(0x05));
        assert_eq!((t.plaintext_offset, t.source_length), (40, 48));
        assert_eq!(t.source_value_len, 48);
        assert_eq!(t.track_file_id, Some([9; 16]));
        assert_eq!(t.sequence_number, Some(1));
        assert_eq!(t.mic, Some([5; 20]));
        // The MIC is computed up to the MIC value: the Track File ID,
        // Sequence Number and MIC items follow the Encrypted Source Value,
        // each with a 4-byte length.
        assert_eq!(
            t.mic_at.unwrap() - t.source_value_at,
            48 + (4 + 16) + (4 + 8) + 4
        );
        assert!(starts_with_encrypted_triplet(&mut Cursor::new(file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], triplet(40, 48, 3, 20)),
            part(0x04, 0, 0, vec![], vec![]),
        ]))));
    }

    #[test]
    fn only_the_first_item_of_each_essence_partition_is_read_for_a_triplet() {
        // The first item of the second essence partition is a triplet.
        let bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], elements(0x05, 2, 8)),
            part(0x03, 1, 0, vec![], triplet(40, 48, 3, 20)),
            part(0x04, 0, 0, vec![], vec![]),
        ]);
        let at = first_item_encrypted_triplet_at(&mut Cursor::new(&bytes));
        let keys = first_essence_keys(&mut Cursor::new(&bytes)).unwrap().1;
        assert_eq!(at, Some(keys[1].0));
        // A triplet after an unencrypted item of the same partition is not
        // looked for: the essence is not read item by item.
        let mut later = elements(0x05, 2, 8);
        later.extend(triplet(40, 48, 3, 20));
        let bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], later),
            part(0x04, 0, 0, vec![], vec![]),
        ]);
        assert_eq!(
            first_item_encrypted_triplet_at(&mut Cursor::new(&bytes)),
            None
        );
        assert!(first_encrypted_triplets(&mut Cursor::new(&bytes)).is_some_and(|t| !t.is_empty()));
    }

    #[test]
    fn a_triplet_whose_items_run_past_its_end_is_left_out() {
        let mut bad = triplet(48, 48, 3, 20);
        // The Encrypted Source claims more bytes than the triplet holds.
        let at = 16 + 4 + (4 + 16) + (4 + 8) + (4 + 16) + (4 + 8);
        bad[at + 1] = 0xff;
        let bytes = file(&[
            part(0x02, 0, 0, vec![], vec![]),
            part(0x03, 1, 0, vec![], bad),
            part(0x04, 0, 0, vec![], vec![]),
        ]);
        assert_eq!(
            first_encrypted_triplets(&mut Cursor::new(bytes)),
            Some(vec![])
        );
    }

    /// §5.1.8 and §5.1.1 item 5: the sizes compared with EditUnitByteCount
    /// are those of the plaintext, not of the encrypted triplets.
    #[test]
    fn st2067_5_encrypted_essence_sizes_are_those_of_the_plaintext() {
        for (ed, audio, data) in [
            (
                V2013,
                "ST2067-5:2013:5.1.8/AudioIndexNotVariable",
                "ST2067-5:2013:5.1.1/DataNotClipOrFrameWrapped",
            ),
            (
                V2020,
                "ST2067-5:2020:5.1.8/AudioIndexNotVariable",
                "ST2067-5:2020:5.1.1/DataNotClipOrFrameWrapped",
            ),
        ] {
            // Clip-wrapped audio: 10 plaintext bytes in a larger triplet fit
            // 2 edit units of 5 bytes; 15 do not.
            let clip = |source_len: u64| {
                ec_codes_of(
                    clip_file(IAB, encrypted(0x16, source_len, 48), cbr_segment(5, 2)),
                    ed,
                )
            };
            assert!(!clip(10).iter().any(|c| c == audio), "{:?}", clip(10));
            assert!(clip(15).iter().any(|c| c == audio), "{:?}", clip(15));
            // Frame-wrapped data in triplets: their size is not the
            // EditUnitByteCount of the plaintext elements, and is not
            // compared.
            let frames = [0; 3].map(|_| encrypted(0x17, 1, 16)).concat();
            let codes = ec_codes_of(clip_file(J2K_FRAME, frames, cbr_segment(21, 0)), ed);
            assert!(!codes.iter().any(|c| c == data), "{codes:?}");
        }
    }

    /// §5.1.6 Table 4 (index_strategy_frame): with a constant bit rate index
    /// table, an index partition still leads or follows each essence
    /// partition. Both editions.
    #[test]
    fn st2067_5_frame_wrapped_cbr_has_an_index_partition_at_each_partition_point() {
        let layout = |index_after: &[bool]| {
            let mut parts = vec![part(0x02, 0, 0, vec![], vec![])];
            for (i, with) in index_after.iter().enumerate() {
                parts.push(part(0x03, 1, i as u64 * 42, vec![], elements(0x15, 2, 1)));
                if *with {
                    parts.push(part(0x03, 0, 0, cbr_segment(21, 0), vec![]));
                }
            }
            parts.push(part(0x04, 0, 0, vec![], vec![]));
            file_with(&parts, J2K_FRAME)
        };
        for (ed, code) in [
            (V2013, "ST2067-5:2013:5.1.6/IndexPartitionNotAdjacent"),
            (V2020, "ST2067-5:2020:5.1.6/IndexPartitionNotAdjacent"),
        ] {
            let codes = ec_codes_of(layout(&[true, false, false]), ed);
            assert!(codes.iter().any(|c| c == code), "{codes:?}");
            let codes = ec_codes_of(layout(&[true, true, true]), ed);
            assert!(!codes.iter().any(|c| c == code), "{codes:?}");
        }
    }

    /// §5.1.5 with ST 429-5: an IMF timed text file has its index table in
    /// a body partition (ST 2067-5) and in the footer (ST 429-5).
    #[test]
    fn st2067_5_timed_text_index_in_body_and_footer_passes() {
        for ed in [V2013, V2020] {
            let bytes = file_with(
                &[
                    part(0x02, 0, 0, vec![], vec![]),
                    part(0x03, 1, 0, vec![], elements(0x17, 1, 9)),
                    part(0x03, 0, 0, segment(0, &[0]), vec![]),
                    part(0x04, 0, 0, segment(0, &[0]), vec![]),
                ],
                TIMED_TEXT,
            );
            let codes = ec_codes_of(bytes, ed);
            assert!(codes.is_empty(), "{codes:?}");
        }
    }

    /// §5.3: the durations are compared with frame-wrapped constant bit
    /// rate essence too.
    #[test]
    fn st2067_5_frame_wrapped_cbr_duration_is_compared() {
        let bytes = clip_file(J2K_FRAME, elements(0x15, 5, 1), cbr_segment(21, 0));
        let indexed = indexed_edit_units(&mut Cursor::new(bytes));
        assert_eq!(indexed, Some((5, (24, 1))));
        let regxml = |duration: u32| {
            format!(
                "<r0:Preface><r1:PrimaryPackage>urn:fp</r1:PrimaryPackage><r1:ContentStorageObject><r0:ContentStorage><r1:Packages>\
                 <r0:MaterialPackage><r1:PackageID>urn:mp</r1:PackageID><r1:PackageTracks><r0:TimelineTrack>\
                 <r1:EditRate>24/1</r1:EditRate><r1:TrackSegment><r0:Sequence>\
                 <r1:ComponentDataDefinition>urn:smpte:ul:060e2b34.04010101.01030202.01000000</r1:ComponentDataDefinition>\
                 <r1:ComponentLength>5</r1:ComponentLength><r1:ComponentObjects><r0:SourceClip>\
                 <r1:ComponentLength>5</r1:ComponentLength><r1:SourcePackageID>urn:fp</r1:SourcePackageID>\
                 </r0:SourceClip></r1:ComponentObjects></r0:Sequence></r1:TrackSegment></r0:TimelineTrack>\
                 </r1:PackageTracks></r0:MaterialPackage>\
                 <r0:SourcePackage><r1:PackageID>urn:fp</r1:PackageID><r1:PackageTracks><r0:TimelineTrack>\
                 <r1:EditRate>24/1</r1:EditRate><r1:TrackSegment><r0:Sequence>\
                 <r1:ComponentDataDefinition>urn:smpte:ul:060e2b34.04010101.01030202.01000000</r1:ComponentDataDefinition>\
                 <r1:ComponentLength>{duration}</r1:ComponentLength></r0:Sequence></r1:TrackSegment></r0:TimelineTrack>\
                 </r1:PackageTracks></r0:SourcePackage></r1:Packages></r0:ContentStorage></r1:ContentStorageObject></r0:Preface>"
            )
        };
        for (ed, code) in [
            (V2013, "ST2067-5:2013:5.3/DurationNotAccurate"),
            (V2020, "ST2067-5:2020:5.3/DurationNotAccurate"),
        ] {
            let codes = |d: u32| {
                crate::mxf::essence_component::check_durations(
                    &regxml(d),
                    indexed,
                    Path::new("a.mxf"),
                    ed,
                )
                .into_iter()
                .map(|i| i.code)
                .collect::<Vec<_>>()
            };
            assert!(codes(5).is_empty(), "{:?}", codes(5));
            assert_eq!(codes(6), [code]);
        }
    }

    /// §5.1.3: the type of an encrypted element is that of the plaintext
    /// element its Source Key names.
    #[test]
    fn st2067_5_encrypted_elements_are_typed_by_their_source_key() {
        let triplet = |ty: u8| encrypted(ty, 0, 0);
        let offsets: Vec<u64> = vec![0, 80];
        for (ed, code) in [
            (V2013, "ST2067-5:2013:5.1.3/EssenceElementTypesMixed"),
            (V2020, "ST2067-5:2020:5.1.3/EssenceElementTypesMixed"),
        ] {
            let mixed = [triplet(0x15), triplet(0x16)].concat();
            let codes = ec_codes_of(clip_file(J2K_FRAME, mixed, segment(0, &offsets)), ed);
            assert!(codes.iter().any(|c| c == code), "{codes:?}");
            let same = [triplet(0x15), triplet(0x15)].concat();
            let codes = ec_codes_of(clip_file(J2K_FRAME, same, segment(0, &offsets)), ed);
            assert!(codes.is_empty(), "{codes:?}");
        }
    }

    /// ST 385:2004 §5.2.3: the time stamps of a System Metadata Pack, packed
    /// by the bitmap or at the places of the full 57-byte layout.
    #[test]
    fn system_metadata_pack_time_stamps() {
        // Full layout: label (b6) and creation stamp (b5), type 81h.
        let mut full = vec![0u8; 57];
        full[0] = 0x60;
        full[23] = 0x81;
        assert_eq!(pack_timecode_stamps(&full), ["creation"]);
        // Full layout, both stamps timecodes.
        full[0] = 0x70;
        full[40] = 0x81;
        assert_eq!(pack_timecode_stamps(&full), ["creation", "user"]);
        // An 82h stamp is an ST 309 date-time stamp (ST 331:2011 §9.3),
        // not a timecode: a pack whose only stamp is 82h has none.
        full[40] = 0x82;
        assert_eq!(pack_timecode_stamps(&full), ["creation"]);
        full[23] = 0x82;
        assert!(pack_timecode_stamps(&full).is_empty());
        full[23] = 0x81;
        // Bit unset: the stamp is not read, whatever its bytes.
        full[0] = 0x40;
        assert!(pack_timecode_stamps(&full).is_empty());
        // Packed: no label, the creation stamp right after the 7 bytes.
        let mut packed = vec![0u8; 24];
        packed[0] = 0x20;
        packed[7] = 0x81;
        assert_eq!(pack_timecode_stamps(&packed), ["creation"]);
        // Another stamp type is no timecode, 82h included.
        packed[7] = 0x82;
        assert!(pack_timecode_stamps(&packed).is_empty());
        packed[7] = 0x00;
        assert!(pack_timecode_stamps(&packed).is_empty());
        // A length that fits neither layout, and an empty value.
        assert!(pack_timecode_stamps(&[0x20; 30]).is_empty());
        assert!(pack_timecode_stamps(&[]).is_empty());
    }

    /// The System Metadata Pack in front of the first content package of
    /// an essence partition is read; a GC-compatible system item is not.
    #[test]
    fn system_item_timecode_is_read_from_the_first_content_package() {
        let pack_key = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x04, 0x01,
            0x01, 0x00,
        ];
        let with = |key: &[u8; 16], value: &[u8]| {
            let mut parts = frame_layout(&[24]);
            let mut essence = Vec::new();
            klv(&mut essence, key, value);
            essence.extend(frames(24));
            parts[1].essence = essence;
            system_item_timecode(&mut Cursor::new(file(&parts))).unwrap()
        };
        let mut value = vec![0u8; 57];
        value[0] = 0x60;
        value[23] = 0x81;
        let found = with(&pack_key, &value);
        assert_eq!((found.packs, found.read, found.partitions), (1, 1, 1));
        assert!(matches!(found.first, Some((_, "creation"))));
        // Only an 82h date-time stamp: read, but no timecode.
        value[23] = 0x82;
        let found = with(&pack_key, &value);
        assert_eq!((found.packs, found.read, found.first), (1, 1, None));
        value[23] = 0x81;
        // No stamp bit set.
        value[0] = 0x40;
        assert_eq!(with(&pack_key, &value).first, None);
        // A GC-compatible system item (byte 13 14h) is not read.
        value[0] = 0x60;
        let mut gc = pack_key;
        gc[12] = 0x14;
        let found = with(&gc, &value);
        assert_eq!((found.packs, found.first), (0, None));
        // A pack longer than 57 bytes is not read.
        let long = [value.clone(), vec![0; 8]].concat();
        assert_eq!(with(&pack_key, &long).first, None);
        // No system item.
        let mut parts = frame_layout(&[24]);
        parts[1].essence = frames(24);
        let found = system_item_timecode(&mut Cursor::new(file(&parts))).unwrap();
        assert_eq!((found.packs, found.partitions, found.first), (0, 1, None));
    }

    #[test]
    fn st2067_5_a_system_item_is_reported() {
        let system = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x53, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x04, 0x01,
            0x01, 0x00,
        ];
        let mut parts = frame_layout(&[24]);
        let mut essence = Vec::new();
        klv(&mut essence, &system, &[0; 4]);
        essence.extend(frames(24));
        parts[1].essence = essence;
        // The index offsets no longer match the frames; only the system
        // item matters here.
        let found = ec_codes(file(&parts));
        assert!(
            found.contains(&"ST2067-5:2020:5.2.3/SystemItemPresent".to_string()),
            "{found:?}"
        );
    }

    /// §5.1.6 Table 4: the index partition leads or follows the essence
    /// partition it indexes.
    #[test]
    fn st2067_5_index_partitions_lead_or_follow() {
        // Leading index partitions pass.
        let mut parts = vec![part(0x02, 0, 0, vec![], vec![])];
        let mut start = 0usize;
        for n in [1440usize, 1440, 240] {
            let offsets: Vec<u64> = (start..start + n).map(|i| i as u64 * FRAME).collect();
            parts.push(part(0x03, 0, 0, segment(start as i64, &offsets), vec![]));
            parts.push(part(0x03, 1, start as u64 * FRAME, vec![], frames(n)));
            start += n;
        }
        parts.push(part(0x04, 0, 0, vec![], vec![]));
        assert_eq!(ec_codes(file(&parts)), Vec::<String>::new());
        // The index of the first essence partition moved to the footer.
        let mut parts = frame_layout(&[1440, 1440, 240]);
        let moved = std::mem::take(&mut parts[2].index);
        parts.last_mut().unwrap().index = moved;
        assert_eq!(
            ec_codes(file(&parts)),
            ["ST2067-5:2020:5.1.6/IndexPartitionNotAdjacent"]
        );
        assert_eq!(
            ec_codes_of(file(&parts), St2067_5Edition::V2013),
            ["ST2067-5:2013:5.1.6/IndexPartitionNotAdjacent"]
        );
        // A copy in the footer of a segment that is also in place is not
        // reported.
        let mut parts = frame_layout(&[1440, 1440, 240]);
        let copy = parts[2].index.clone();
        parts.last_mut().unwrap().index = copy;
        assert_eq!(ec_codes(file(&parts)), Vec::<String>::new());
    }

    /// §5.2.2 with ST 436-1: the VBI and ANC mappings hold Frame-Wrapped VI
    /// Elements (key byte 15 01h) and Frame-Wrapped ANC Elements (02h).
    #[test]
    fn st2067_5_st436_labels_correspond_to_the_element_type_byte() {
        let mut vbi_frame = ANC_FRAME;
        vbi_frame[13] = 0x0d;
        let with = |byte_15: u8| {
            let mut key = element_key(0x17);
            key[14] = byte_15;
            let mut parts = frame_layout(&[24]);
            let mut essence = Vec::new();
            for _ in 0..24 {
                klv(&mut essence, &key, &[0]);
            }
            parts[1].essence = essence;
            parts
        };
        for (ed, code) in [
            (V2013, "ST2067-5:2013:5.2.2/EssenceContainerLabelMismatch"),
            (V2020, "ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch"),
        ] {
            let of = |label, byte_15| ec_codes_of(file_with(&with(byte_15), label), ed);
            assert!(of(ANC_FRAME, 0x02).is_empty());
            assert!(of(vbi_frame, 0x01).is_empty());
            assert_eq!(of(ANC_FRAME, 0x01), [code]);
            assert_eq!(of(vbi_frame, 0x02), [code]);
        }
    }

    /// §5.2.2 with ST 422: the clip-wrapped JPEG 2000 label ("Cn", byte 15
    /// 02h) holds Clip-wrapped JPEG 2000 Picture Elements (key byte 15 09h),
    /// the frame and field wrappings Not Clip-wrapped ones (08h).
    #[test]
    fn st2067_5_j2k_labels_correspond_to_the_wrapping_of_the_elements() {
        let label = |content_kind: u8| {
            let mut u = J2K_FRAME;
            u[14] = content_kind;
            u
        };
        let with = |byte_15: u8| {
            let mut key = ESSENCE_KEY;
            key[14] = byte_15;
            let mut parts = frame_layout(&[24]);
            let mut essence = Vec::new();
            for _ in 0..24 {
                klv(&mut essence, &key, &[0]);
            }
            parts[1].essence = essence;
            parts
        };
        let mismatch = |codes: Vec<String>| {
            codes.contains(&"ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch".to_string())
        };
        for frame in [0x01, 0x03, 0x04, 0x05, 0x06] {
            assert!(!mismatch(ec_codes(file_with(&with(0x08), label(frame)))));
            assert!(mismatch(ec_codes(file_with(&with(0x09), label(frame)))));
        }
        assert!(mismatch(ec_codes(file_with(&with(0x08), label(0x02)))));
        assert!(!mismatch(ec_codes(file_with(&with(0x09), label(0x02)))));
        assert_eq!(mapping_element_type(&label(0x02)), Some((0x05, Some(0x09))));
        assert_eq!(mapping_element_type(&label(0x07)), Some((0x05, None)));
    }

    /// ST 382 maps Broadcast Wave and AES3 audio under 0206; 0207 is the
    /// MPEG PES mapping (ST 381), which is not PCM audio and whose elements
    /// may be picture or sound.
    #[test]
    fn mpeg_pes_is_not_pcm_audio() {
        let label = |b13: u8, b14: u8| {
            let mut u = J2K_FRAME;
            (u[13], u[14], u[15]) = (b13, b14, 0);
            u
        };
        for b14 in [0x01, 0x02, 0x03, 0x04] {
            assert!(is_pcm_mapping(&label(0x06, b14)));
            assert_eq!(mapping_element_type(&label(0x06, b14)), Some((0x06, None)));
        }
        assert!(!is_pcm_mapping(&label(0x07, 0x01)));
        assert_eq!(mapping_element_type(&label(0x07, 0x01)), None);
        // Frame-wrapped sound elements with index entries: under the
        // frame-wrapped Broadcast Wave label, PCM audio whose index is not
        // a calculated one; under the MPEG PES label, not PCM audio.
        let sound = |label_bytes: [u8; 16]| {
            let mut parts = frame_layout(&[24]);
            parts[1].essence = elements(0x16, 24, 1);
            ec_codes(file_with(&parts, label_bytes))
        };
        assert!(sound(label(0x06, 0x01))
            .contains(&"ST2067-5:2020:5.1.8/AudioIndexNotCalculated".to_string()));
        assert!(!sound(label(0x07, 0x01))
            .contains(&"ST2067-5:2020:5.1.8/AudioIndexNotCalculated".to_string()));
    }

    /// §5.1.3: one type of essence element in the essence container.
    #[test]
    fn st2067_5_mixed_element_types_are_reported() {
        const SOUND: [u8; 16] = [
            0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x16, 0x01,
            0x01, 0x01,
        ];
        let mut parts = frame_layout(&[24]);
        let mut essence = frames(23);
        klv(&mut essence, &SOUND, &[0]);
        parts[1].essence = essence;
        assert_eq!(
            ec_codes(file_with(&parts, MPEG_FRAME)),
            ["ST2067-5:2020:5.1.3/EssenceElementTypesMixed"]
        );
        assert_eq!(
            ec_codes_of(file_with(&parts, MPEG_FRAME), St2067_5Edition::V2013),
            ["ST2067-5:2013:5.1.3/EssenceElementTypesMixed"]
        );
        // Under the JPEG 2000 label, the sound element is not one of the
        // mapping the label names either.
        assert_eq!(
            ec_codes(file(&parts)),
            [
                "ST2067-5:2020:5.1.3/EssenceElementTypesMixed",
                "ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch"
            ]
        );
    }

    /// The edit units the index tables give, for the §5.3 duration check.
    #[test]
    fn indexed_edit_units_of_frame_and_clip_wrapped_essence() {
        let bytes = file(&frame_layout(&[1440, 240]));
        assert_eq!(
            indexed_edit_units(&mut Cursor::new(bytes)),
            Some((1680, (24, 1)))
        );
        // JPEG 2000 as IMF writes it: the P1 frame-wrapped label (byte 15
        // 06h), not only FU (01h).
        let mut p1 = J2K_FRAME;
        p1[14] = 0x06;
        assert_eq!(
            indexed_edit_units(&mut Cursor::new(file_with(&frame_layout(&[1440, 240]), p1))),
            Some((1680, (24, 1)))
        );
        let mut cbr = Vec::new();
        {
            let mut v = Vec::new();
            let mut item = |tag: u16, data: &[u8]| {
                v.extend_from_slice(&tag.to_be_bytes());
                v.extend_from_slice(&(data.len() as u16).to_be_bytes());
                v.extend_from_slice(data);
            };
            item(0x3f0b, &[0, 0, 0xbb, 0x80, 0, 0, 0, 1]);
            item(0x3f0c, &0i64.to_be_bytes());
            item(0x3f0d, &0i64.to_be_bytes());
            item(0x3f05, &6u32.to_be_bytes());
            item(0x3f06, &1u32.to_be_bytes());
            klv(&mut cbr, &INDEX_KEY, &v);
        }
        let clip = |len: usize| {
            let mut essence = Vec::new();
            klv(&mut essence, &ESSENCE_KEY, &vec![0; len]);
            file_with(
                &[
                    part(0x02, 0, 0, vec![], vec![]),
                    part(0x03, 1, 0, vec![], essence),
                    part(0x03, 0, 0, cbr.clone(), vec![]),
                    part(0x04, 0, 0, vec![], vec![]),
                ],
                WAV_CLIP,
            )
        };
        assert_eq!(
            indexed_edit_units(&mut Cursor::new(clip(48))),
            Some((8, (48000, 1)))
        );
        // Not a whole number of edit units: not compared.
        assert_eq!(indexed_edit_units(&mut Cursor::new(clip(47))), None);
        // The 48 bytes in two elements: not one clip, so there is no
        // length of "the" element to compare (AudioEssenceNotClipWrapped).
        let two = {
            let mut essence = Vec::new();
            klv(&mut essence, &ESSENCE_KEY, &[0; 24]);
            klv(&mut essence, &ESSENCE_KEY, &[0; 24]);
            file_with(
                &[
                    part(0x02, 0, 0, vec![], vec![]),
                    part(0x03, 1, 0, vec![], essence),
                    part(0x03, 0, 0, cbr.clone(), vec![]),
                    part(0x04, 0, 0, vec![], vec![]),
                ],
                WAV_CLIP,
            )
        };
        assert_eq!(indexed_edit_units(&mut Cursor::new(two)), None);
        // Frame-wrapped constant bit rate essence: one element of
        // EditUnitByteCount bytes per edit unit.
        let frame_cbr =
            |eubc: u32| clip_file(J2K_FRAME, elements(0x15, 5, 1), cbr_segment(eubc, 0));
        assert_eq!(
            indexed_edit_units(&mut Cursor::new(frame_cbr(21))),
            Some((5, (24, 1)))
        );
        assert_eq!(indexed_edit_units(&mut Cursor::new(frame_cbr(30))), None);
    }

    #[test]
    fn st2067_5_real_track_files() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mxf");
        for name in ["audio1.mxf", "video1.mxf", "video2.mxf"] {
            let bytes = std::fs::read(dir.join(name)).unwrap();
            assert!(
                indexed_edit_units(&mut Cursor::new(bytes.clone())).is_some(),
                "{name}"
            );
            assert_eq!(ec_codes(bytes), Vec::<String>::new(), "{name}");
        }
    }

    /// ST 377-1 §11.2.3 (condition 7 under Table 26): an Index Edit Rate
    /// other than the Essence Track's is reported, as an Error, in every
    /// edition; equal rates (also unreduced) and unknown rates are not.
    #[test]
    fn st377_1_index_edit_rate_follows_the_essence_track() {
        let index = |rates: Vec<(i64, i64)>| IndexSummary {
            segments: rates.len(),
            rates,
            ..IndexSummary::default()
        };
        let run = |t: Option<&str>, i: Option<&IndexSummary>, ed| {
            check_index_edit_rate(t, i, Path::new("/v.mxf"), ed)
        };
        let off = index(vec![(24, 1)]);
        for (ed, code) in [
            (
                St377_1Edition::V2011,
                "ST377-1:2011:11.2.3/IndexEditRateNotTrackEditRate",
            ),
            (
                St377_1Edition::V2011Am1Am2,
                "ST377-1:2011-Am1-Am2:11.2.3/IndexEditRateNotTrackEditRate",
            ),
            (
                St377_1Edition::V2019,
                "ST377-1:2019:11.2.3/IndexEditRateNotTrackEditRate",
            ),
        ] {
            let found = run(Some("25/1"), Some(&off), ed);
            assert_eq!(
                found.iter().map(|i| i.code.as_str()).collect::<Vec<_>>(),
                [code]
            );
            assert_eq!(found[0].severity, crate::Severity::Error);
            assert!(found[0].message.contains("24/1"), "{}", found[0].message);
        }
        let ed = St377_1Edition::V2019;
        assert!(run(Some("24/1"), Some(&off), ed).is_empty());
        assert!(run(Some("48/2"), Some(&off), ed).is_empty());
        assert!(run(Some("48000/1"), Some(&index(vec![(48000, 1)])), ed).is_empty());
        assert!(run(None, Some(&off), ed).is_empty());
        assert!(run(Some("25/1"), None, ed).is_empty());
        assert!(run(Some("25/1"), Some(&index(Vec::new())), ed).is_empty());
        // Two segments, one of them off: reported once, naming that rate.
        let found = run(Some("24/1"), Some(&index(vec![(24, 1), (25, 1)])), ed);
        assert_eq!(found.len(), 1);
        assert!(found[0].message.contains("25/1"));
    }

    /// `bytes` gives exactly `rule` (`<clause>/<name>`) in every edition.
    fn only_in_every_edition(bytes: &[u8], rule: &str) {
        for ed in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ] {
            assert_eq!(
                pack_codes(bytes.to_vec(), ed),
                [format!("ST377-1:{}:{rule}", ed.label())],
                "{}",
                ed.label()
            );
        }
    }

    /// ST 377-1 §6.4: an index table segment after the essence of its
    /// partition. Not reported where ST 2067-5 PartitionMixedContent is.
    #[test]
    fn st377_1_items_of_a_partition_are_in_order() {
        let mut parts = frame_layout(&[3]);
        let offsets: Vec<u64> = (0..3).map(|i| i * FRAME).collect();
        parts[1].essence = [frames(3), segment(0, &offsets)].concat();
        parts[2].index = Vec::new();
        only_in_every_edition(&file(&parts), "6.4/PartitionItemOrder");
        // With IndexByteCount counting it, the partition holds index table
        // segments and essence: PartitionMixedContent.
        let mut bytes = file(&parts);
        let v = pack_values(&bytes)[1];
        put64(&mut bytes, v, 40, 1);
        assert!(!pack_codes(bytes, St377_1Edition::V2019)
            .iter()
            .any(|c| c.ends_with("/PartitionItemOrder")));
    }

    /// ST 377-1 §6.3.4: the BER length 80h.
    #[test]
    fn st377_1_an_unspecified_length_is_reported() {
        let mut parts = frame_layout(&[3, 2]);
        let mut odd = Vec::new();
        odd.extend_from_slice(&ESSENCE_KEY);
        odd.push(0x80);
        parts[3].essence = [frames(2), odd].concat();
        only_in_every_edition(&file(&parts), "6.3.4/KlvLengthForm");
    }

    /// A constant bit rate index table segment of BodySID and IndexSID 1.
    fn cbr_of(eubc: u32, start: i64, duration: i64) -> Vec<u8> {
        let mut v = Vec::new();
        let mut item = |tag: u16, data: &[u8]| {
            v.extend_from_slice(&tag.to_be_bytes());
            v.extend_from_slice(&(data.len() as u16).to_be_bytes());
            v.extend_from_slice(data);
        };
        item(0x3c0a, &[0x5b; 16]);
        item(0x3f0b, &[0, 0, 0, 24, 0, 0, 0, 1]);
        item(0x3f0c, &start.to_be_bytes());
        item(0x3f0d, &duration.to_be_bytes());
        item(0x3f05, &eubc.to_be_bytes());
        item(0x3f06, &1u32.to_be_bytes());
        item(0x3f07, &1u32.to_be_bytes());
        let mut out = Vec::new();
        klv(&mut out, &INDEX_KEY, &v);
        out
    }

    /// ST 377-1 §11.1.9: each appearance of a constant-size index table
    /// segment has the same values.
    #[test]
    fn st377_1_copies_of_a_constant_size_segment_agree() {
        let layout = |footer: Vec<u8>| {
            file(&[
                part(0x02, 0, 0, vec![], vec![]),
                part(0x03, 1, 0, vec![], frames(3)),
                part(0x03, 0, 0, cbr_of(FRAME as u32, 0, 3), vec![]),
                part(0x04, 0, 0, footer, vec![]),
            ])
        };
        for ed in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ] {
            assert!(pack_codes(layout(cbr_of(FRAME as u32, 0, 3)), ed).is_empty());
        }
        only_in_every_edition(
            &layout(cbr_of(FRAME as u32 + 1, 0, 3)),
            "11.1.9/CbrIndexSegmentCopiesDiffer",
        );
    }

    /// ST 377-1 §11.2.1 item 6: an index table repeated, then continued.
    /// A Warning (contested).
    #[test]
    fn st377_1_an_index_table_is_complete_before_it_is_repeated() {
        let mut parts = frame_layout(&[3, 2]);
        let first: Vec<u64> = (0..3).map(|i| i * FRAME).collect();
        let second: Vec<u64> = (3..5).map(|i| i * FRAME).collect();
        // The footer repeats the whole table: no finding.
        parts[5].index = [segment(0, &first), segment(3, &second)].concat();
        for ed in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ] {
            assert!(pack_codes(file(&parts), ed).is_empty());
        }
        // The second index partition repeats the first segment, and the
        // footer goes on with edit units 3 and 4.
        let mut parts = frame_layout(&[3, 2]);
        parts[4].index = segment(0, &first);
        parts[5].index = segment(3, &second);
        only_warning_in_every_edition(&file(&parts), "11.2.1/IndexRepeatBeforeComplete");
    }

    /// ST 377-1 §11.2.3 condition 7: one Index Edit Rate per IndexSID,
    /// checked when the Essence Track's Edit Rate is not known.
    ///
    /// covers: ST377-1/IndexEditRatesDiffer
    #[test]
    fn st377_1_segments_of_one_index_table_share_their_edit_rate() {
        let index = IndexSummary {
            segments: 2,
            rates: vec![(24, 1), (25, 1)],
            sid_rates: vec![(2, (24, 1), 100), (2, (25, 1), 200)],
            ..IndexSummary::default()
        };
        for ed in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ] {
            let found = check_index_edit_rate(None, Some(&index), Path::new("/v.mxf"), ed);
            assert_eq!(
                found.iter().map(|i| i.code.clone()).collect::<Vec<_>>(),
                [format!(
                    "ST377-1:{}:11.2.3/IndexEditRatesDiffer",
                    ed.label()
                )]
            );
            assert_eq!(found[0].location.offset, Some(200));
        }
        let ed = St377_1Edition::V2019;
        // With the track's Edit Rate, each segment is compared with it.
        let found = check_index_edit_rate(Some("24/1"), Some(&index), Path::new("/v.mxf"), ed);
        assert_eq!(
            found.iter().map(|i| i.code.as_str()).collect::<Vec<_>>(),
            ["ST377-1:2019:11.2.3/IndexEditRateNotTrackEditRate"]
        );
        // Two index tables, one rate each.
        let two = IndexSummary {
            sid_rates: vec![(2, (24, 1), 100), (3, (25, 1), 200)],
            ..index
        };
        assert!(check_index_edit_rate(None, Some(&two), Path::new("/v.mxf"), ed).is_empty());
    }

    /// Hostile index table segments: entry counts and lengths past what
    /// the items hold, durations at the ends of the range. Nothing panics
    /// and nothing is read past the items.
    #[test]
    fn st377_1_hostile_index_values_do_not_panic() {
        let mut parts = frame_layout(&[3, 2]);
        let offsets: Vec<u64> = (0..3).map(|i| i * FRAME).collect();
        let mut seg = segment(i64::MAX - 1, &offsets);
        // Index Duration i64::MIN, NIE u32::MAX.
        let at = |seg: &[u8], tag: [u8; 2]| seg.windows(2).position(|w| w == tag).unwrap() + 4;
        let d = at(&seg, [0x3f, 0x0d]);
        seg[d..d + 8].copy_from_slice(&i64::MIN.to_be_bytes());
        let e = at(&seg, [0x3f, 0x0a]);
        seg[e..e + 4].copy_from_slice(&u32::MAX.to_be_bytes());
        parts[2].index = seg;
        for ed in [
            St377_1Edition::V2011,
            St377_1Edition::V2011Am1Am2,
            St377_1Edition::V2019,
        ] {
            let _ = pack_codes(file(&parts), ed);
        }
    }

    /// The value of local tag `tag` in the index table segment `seg`
    /// starts here.
    fn item_at(seg: &[u8], tag: [u8; 2]) -> usize {
        let mut at = 20;
        while at + 4 <= seg.len() {
            if seg[at..at + 2] == tag {
                return at + 4;
            }
            at += 4 + usize::from(u16::from_be_bytes([seg[at + 2], seg[at + 3]]));
        }
        panic!("no item {tag:02x?}");
    }

    /// [`small`] with the first index table segment changed by `f`.
    fn small_with_segment(f: impl Fn(&mut Vec<u8>)) -> Vec<u8> {
        let mut parts = frame_layout(&[3, 2]);
        f(&mut parts[2].index);
        file(&parts)
    }

    /// ST 377-1 §7.1: IndexByteCount one byte longer than the segment.
    #[test]
    fn st377_1_index_byte_count_counts_the_segments() {
        let mut bytes = small();
        let v = pack_values(&bytes)[2];
        let n = u64::from_be_bytes(bytes[v + 40..v + 48].try_into().unwrap());
        put64(&mut bytes, v, 40, n + 1);
        only_in_every_edition(&bytes, "7.1/IndexByteCountMismatch");
    }

    /// ST 377-1 §6.3.3: two KLV Fill items in a row (a should).
    #[test]
    fn st377_1_fill_items_are_not_adjacent() {
        const FILL: [u8; 16] = [
            0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x02, 0x03, 0x01, 0x02, 0x10, 0x01, 0x00,
            0x00, 0x00,
        ];
        let mut parts = frame_layout(&[3, 2]);
        let mut fill = Vec::new();
        klv(&mut fill, &FILL, &[0; 4]);
        parts[3].essence = [frames(2), fill.clone(), fill].concat();
        only_warning_in_every_edition(&file(&parts), "6.3.3/KlvFillAdjacent");
    }

    /// ST 377-1 §11.2.3 Table 26: an index table segment without its
    /// Instance UID.
    #[test]
    fn st377_1_index_segments_carry_the_required_items() {
        let bytes = small_with_segment(|seg| {
            let at = item_at(seg, [0x3c, 0x0a]) - 4;
            seg[at..at + 2].copy_from_slice(&[0x3c, 0x0b]);
        });
        only_in_every_edition(&bytes, "11.2.3/IndexSegmentItemMissing");
    }

    /// ST 377-1 §11.2.3 condition 2: Index Duration 0 without an Edit Unit
    /// Byte Count.
    #[test]
    fn st377_1_variable_size_index_duration_is_its_entry_count() {
        let bytes = small_with_segment(|seg| {
            let at = item_at(seg, [0x3f, 0x0d]);
            seg[at..at + 8].copy_from_slice(&0i64.to_be_bytes());
        });
        only_in_every_edition(&bytes, "11.2.3/IndexDurationMismatch");
        let bytes = small_with_segment(|seg| {
            let at = item_at(seg, [0x3f, 0x0d]);
            seg[at..at + 8].copy_from_slice(&4i64.to_be_bytes());
        });
        only_in_every_edition(&bytes, "11.2.3/IndexDurationMismatch");
    }

    /// ST 377-1 §11.2.3 Table 28 condition vi: JPEG 2000 has no
    /// inter-frame prediction.
    #[test]
    fn st377_1_intra_coding_has_no_prediction_flags() {
        let bytes = small_with_segment(|seg| {
            let at = item_at(seg, [0x3f, 0x0a]);
            seg[at + 8 + 2] = 0xa0;
        });
        only_in_every_edition(&bytes, "11.2.3/IndexPredictionFlags");
    }

    /// ST 377-1 §11.2.1 item 5: one segment twice in one partition.
    #[test]
    fn st377_1_segments_of_a_partition_do_not_overlap() {
        let bytes = small_with_segment(|seg| {
            let copy = seg.clone();
            seg.extend(copy);
        });
        only_in_every_edition(&bytes, "11.2.1/IndexSegmentsOverlap");
    }

    /// ST 377-1 §11.2.1 item 4: a repeat in the footer that gives edit
    /// unit 0 another Stream Offset.
    #[test]
    fn st377_1_repeated_entries_give_the_same_offsets() {
        let mut parts = frame_layout(&[3, 2]);
        parts[5].index = segment(0, &[5, FRAME, 2 * FRAME]);
        only_in_every_edition(&file(&parts), "11.2.1/IndexRepeatOffsetMismatch");
        // The same offsets: no finding.
        let mut parts = frame_layout(&[3, 2]);
        parts[5].index = segment(0, &[0, FRAME, 2 * FRAME]);
        assert!(pack_codes(file(&parts), St377_1Edition::V2019).is_empty());
    }

    /// ST 377-1 §11.1.9: Index Duration 9 for a clip-wrapped PCM element
    /// of ten 6-byte edit units.
    #[test]
    fn st377_1_constant_size_index_duration_is_the_container_s() {
        let mut essence = Vec::new();
        klv(&mut essence, &ESSENCE_KEY, &[0; 60]);
        only_in_every_edition(
            &clip_file(WAV_CLIP, essence.clone(), cbr_of(6, 0, 9)),
            "11.1.9/CbrIndexDurationMismatch",
        );
        for duration in [0, 10] {
            assert!(pack_codes(
                clip_file(WAV_CLIP, essence.clone(), cbr_of(6, 0, duration)),
                St377_1Edition::V2019
            )
            .is_empty());
        }
    }

    const FILL_KEY: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x02, 0x03, 0x01, 0x02, 0x10, 0x01, 0x00, 0x00,
        0x00,
    ];
    const PRIMER_KEY: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x05, 0x01,
        0x00,
    ];
    const PREFACE_KEY: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x02, 0x53, 0x01, 0x01, 0x0d, 0x01, 0x01, 0x01, 0x01, 0x01, 0x2f,
        0x00,
    ];
    /// A private (dark) KLV item: no 0d01 key.
    const DARK_KEY: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x01, 0x0e, 0x09, 0x01, 0x02, 0x03, 0x04, 0x00,
        0x00,
    ];

    /// The items `keys` (each with a 4-byte value), back to back.
    fn items(keys: &[[u8; 16]]) -> Vec<u8> {
        let mut out = Vec::new();
        for k in keys {
            klv(&mut out, k, &[0; 4]);
        }
        out
    }

    /// [`small`] with `header` written after the header partition pack,
    /// and HeaderByteCount `hbc`.
    fn small_with_header(header: Vec<u8>, hbc: u64) -> Vec<u8> {
        let mut parts = frame_layout(&[3, 2]);
        parts[0].index = header;
        let mut bytes = file(&parts);
        let v = pack_values(&bytes)[0];
        put64(&mut bytes, v, 32, hbc);
        put64(&mut bytes, v, 40, 0);
        put32(&mut bytes, v, 48, 0);
        bytes
    }

    const EDITIONS: [St377_1Edition; 3] = [
        St377_1Edition::V2011,
        St377_1Edition::V2011Am1Am2,
        St377_1Edition::V2019,
    ];

    /// `bytes` gives exactly `rule` in every edition, as a Warning.
    fn only_warning_in_every_edition(bytes: &[u8], rule: &str) {
        only_in_every_edition(bytes, rule);
        for ed in EDITIONS {
            let found =
                check_partition_packs(&mut Cursor::new(bytes.to_vec()), Path::new("/v.mxf"), ed);
            assert_eq!(
                found[0].severity,
                crate::Severity::Warning,
                "{}",
                ed.label()
            );
        }
    }

    /// ST 377-1 §7.1, §6.3.3: two KLV Fill items between the partition
    /// pack and the Primer Pack. HeaderByteCount counts from the Primer
    /// Pack; the second Fill is KlvFillAdjacent only. (The dark item is
    /// header metadata only if the count starts after both.)
    #[test]
    fn st377_1_header_byte_count_starts_after_every_leading_fill() {
        let metadata = items(&[PRIMER_KEY, PREFACE_KEY, DARK_KEY]);
        let n = metadata.len() as u64;
        let mut fills = items(&[FILL_KEY]);
        klv(&mut fills, &FILL_KEY, &[0; 40]);
        let bytes = small_with_header([fills, metadata.clone()].concat(), n);
        only_warning_in_every_edition(&bytes, "6.3.3/KlvFillAdjacent");
        // One Fill: nothing.
        let metadata = items(&[PRIMER_KEY, PREFACE_KEY]);
        let n = metadata.len() as u64;
        let bytes = small_with_header([items(&[FILL_KEY]), metadata].concat(), n);
        for ed in EDITIONS {
            assert!(pack_codes(bytes.clone(), ed).is_empty(), "{}", ed.label());
        }
    }

    /// ST 377-1 §9.1: a dark KLV item among the header metadata sets is
    /// header metadata, which HeaderByteCount counts.
    #[test]
    fn st377_1_dark_items_count_as_header_metadata() {
        let metadata = items(&[PRIMER_KEY, DARK_KEY, PREFACE_KEY]);
        let n = metadata.len() as u64;
        for ed in EDITIONS {
            assert!(
                pack_codes(small_with_header(metadata.clone(), n), ed).is_empty(),
                "{}",
                ed.label()
            );
        }
        // A Generic Container essence element there is not.
        let metadata = items(&[PRIMER_KEY, ESSENCE_KEY, PREFACE_KEY]);
        let n = metadata.len() as u64;
        only_in_every_edition(
            &small_with_header(metadata, n),
            "7.1/HeaderByteCountMismatch",
        );
    }

    /// ST 377-1 §6.4: header metadata after an index table segment.
    #[test]
    fn st377_1_header_metadata_after_index_is_out_of_order() {
        let mut parts = frame_layout(&[3, 2]);
        parts[2].index.extend(items(&[PREFACE_KEY]));
        only_in_every_edition(&file(&parts), "6.4/PartitionItemOrder");
    }

    /// ST 377-1 §11.1.9 against §11.2.1 item 3: a constant-size index
    /// distributed over two partitions, the first segment from edit unit
    /// 0 with the duration of its own part only. Not reported.
    #[test]
    fn st377_1_distributed_constant_size_index_is_not_a_duration_mismatch() {
        let mut essence = Vec::new();
        klv(&mut essence, &ESSENCE_KEY, &[0; 60]);
        let bytes = file_with(
            &[
                part(0x02, 0, 0, vec![], vec![]),
                part(0x03, 1, 0, vec![], essence),
                part(0x03, 0, 0, cbr_of(6, 0, 5), vec![]),
                part(0x04, 0, 0, cbr_of(6, 5, 5), vec![]),
            ],
            WAV_CLIP,
        );
        for ed in EDITIONS {
            assert!(pack_codes(bytes.clone(), ed).is_empty(), "{}", ed.label());
        }
    }

    /// ST 377-1 §11.1.9: copies compared by Edit Unit Byte Count only, and
    /// not in an Open or Incomplete partition.
    #[test]
    fn st377_1_constant_size_copies_compare_the_edit_unit_size() {
        let layout = |index: Vec<u8>, footer: Vec<u8>| {
            file(&[
                part(0x02, 0, 0, vec![], vec![]),
                part(0x03, 1, 0, vec![], frames(3)),
                part(0x03, 0, 0, index, vec![]),
                part(0x04, 0, 0, footer, vec![]),
            ])
        };
        let copies = |bytes: Vec<u8>, ed| {
            pack_codes(bytes, ed)
                .iter()
                .any(|c| c.ends_with("/CbrIndexSegmentCopiesDiffer"))
        };
        let size = FRAME as u32;
        for ed in EDITIONS {
            // Index Duration 0 in one copy, 3 in the other: both allowed.
            assert!(pack_codes(layout(cbr_of(size, 0, 0), cbr_of(size, 0, 3)), ed).is_empty());
            // Two segments of other Index Start Positions with other sizes
            // are no copies of each other.
            assert!(!copies(
                layout(cbr_of(size, 0, 1), cbr_of(size + 1, 1, 2)),
                ed
            ));
        }
        // Another size in a copy in an Open partition: not compared.
        let mut bytes = layout(cbr_of(size + 1, 0, 3), cbr_of(size, 0, 3));
        let v = pack_values(&bytes)[2];
        bytes[v - 20 + 14] = 0x03;
        assert!(!copies(bytes, St377_1Edition::V2019));
        // Closed and complete: reported.
        only_in_every_edition(
            &layout(cbr_of(size + 1, 0, 3), cbr_of(size, 0, 3)),
            "11.1.9/CbrIndexSegmentCopiesDiffer",
        );
    }

    /// ST 377-1 §11.1.9: segments of one index table with two Edit Unit
    /// Byte Counts are not compared with the container.
    #[test]
    fn st377_1_two_edit_unit_sizes_are_not_a_duration_mismatch() {
        let mut essence = Vec::new();
        klv(&mut essence, &ESSENCE_KEY, &[0; 60]);
        let bytes = clip_file(
            WAV_CLIP,
            essence,
            [cbr_of(6, 0, 9), cbr_of(4, 9, 1)].concat(),
        );
        assert!(!pack_codes(bytes, St377_1Edition::V2019)
            .iter()
            .any(|c| c.ends_with("/CbrIndexDurationMismatch")));
    }

    /// ST 377-1 §11.2.1 item 6: an index table distributed over the body
    /// partitions (edit units 0 to 2), then a footer that repeats them and
    /// goes on with 3 and 4: the footer accumulates the table.
    #[test]
    fn st377_1_a_footer_completing_a_distributed_index_is_no_early_repeat() {
        let first: Vec<u64> = (0..3).map(|i| i * FRAME).collect();
        let second: Vec<u64> = (3..5).map(|i| i * FRAME).collect();
        let mut parts = frame_layout(&[3, 2]);
        parts[4].index = Vec::new();
        parts[5].index = [segment(0, &first), segment(3, &second)].concat();
        for ed in EDITIONS {
            assert!(pack_codes(file(&parts), ed).is_empty(), "{}", ed.label());
        }
    }

    /// Index table segments left unread (BER local lengths): the overlap
    /// and repeat rules stay silent, as a segment between may be missing.
    #[test]
    fn st377_1_unread_segments_silence_overlap_and_repeat() {
        let first: Vec<u64> = (0..3).map(|i| i * FRAME).collect();
        let second: Vec<u64> = (3..5).map(|i| i * FRAME).collect();
        let mut parts = frame_layout(&[3, 2]);
        parts[4].index = segment(0, &first);
        let mut unread = segment(3, &second);
        unread[5] = 0x13;
        parts[5].index = [unread, segment(3, &second)].concat();
        let codes = pack_codes(file(&parts), St377_1Edition::V2019);
        assert!(
            !codes
                .iter()
                .any(|c| c.ends_with("/IndexRepeatBeforeComplete")
                    || c.ends_with("/IndexSegmentsOverlap")),
            "{codes:?}"
        );
    }

    /// Hostile index tables: 100 000 tiny segments, half of one index
    /// table and half each of its own IndexSID, and 10 000 more. Every pass over them is
    /// linear (or bounded), so this takes well under the limit even
    /// unoptimised; a pass that compares each segment with every earlier
    /// one takes minutes.
    #[test]
    fn st377_1_many_index_segments_take_linear_time() {
        const N: u32 = 50_000;
        let mut index = Vec::with_capacity(N as usize * 2 * 110);
        for i in 0..N {
            index.extend(cbr_of(6, i64::from(i), 1));
            let mut other = cbr_of(6, 0, 1);
            let at = item_at(&other, [0x3f, 0x06]);
            other[at..at + 4].copy_from_slice(&(i + 2).to_be_bytes());
            let at = item_at(&other, [0x3f, 0x0b]);
            other[at..at + 4].copy_from_slice(&(i + 1).to_be_bytes());
            index.extend(other);
        }
        // And variable-size segments of one more IndexSID, one entry each,
        // whose entries are compared pair by pair.
        let mut vbr = Vec::new();
        for i in 0..10_000u64 {
            vbr.extend(segment_of(N + 10, i as i64, &[i * 6]));
        }
        index.extend(vbr);
        let mut essence = Vec::new();
        klv(&mut essence, &ESSENCE_KEY, &[0; 60]);
        let bytes = clip_file(WAV_CLIP, essence, index);
        let started = std::time::Instant::now();
        let _ = pack_codes(bytes.clone(), St377_1Edition::V2019);
        let summary = index_summary(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(summary.segments, 2 * N as usize + 10_000);
        assert_eq!(summary.sid_rates.len(), N as usize + 2);
        let found = check_index_edit_rate(
            None,
            Some(&summary),
            Path::new("/v.mxf"),
            St377_1Edition::V2019,
        );
        assert!(found.is_empty());
        let took = started.elapsed();
        assert!(took.as_secs() < 10, "took {took:?}");
    }

    /// ST 377-1 §11.2.3: `index_summary` gives each (IndexSID, Index Edit
    /// Rate) pair once, with its first segment.
    #[test]
    fn index_summary_gives_the_rates_of_each_index_sid() {
        let rate = |mut seg: Vec<u8>, n: u32| {
            let at = item_at(&seg, [0x3f, 0x0b]);
            seg[at..at + 4].copy_from_slice(&n.to_be_bytes());
            seg
        };
        let mut parts = frame_layout(&[3, 2]);
        let offsets: Vec<u64> = (0..3).map(|i| i * FRAME).collect();
        // IndexSID 1 at 24/1 (twice), IndexSID 2 at 25/1.
        parts[2].index = [segment(0, &offsets), rate(segment_of(2, 0, &offsets), 25)].concat();
        let bytes = file(&parts);
        let s = index_summary(&mut Cursor::new(bytes.clone())).unwrap();
        let at: Vec<u64> = s.sid_rates.iter().map(|(.., at)| *at).collect();
        assert_eq!(
            s.sid_rates
                .iter()
                .map(|(sid, r, _)| (*sid, *r))
                .collect::<Vec<_>>(),
            [(1, (24, 1)), (2, (25, 1))]
        );
        assert!(at[0] < at[1]);
        assert_eq!(s.rates, [(24, 1), (25, 1)]);
        // IndexSID 1 at 24/1 and 25/1.
        parts[2].index = [segment(0, &offsets), rate(segment(0, &offsets), 25)].concat();
        let s = index_summary(&mut Cursor::new(file(&parts))).unwrap();
        assert_eq!(
            s.sid_rates
                .iter()
                .map(|(sid, r, _)| (*sid, *r))
                .collect::<Vec<_>>(),
            [(1, (24, 1)), (1, (25, 1))]
        );
    }

    /// The Index Edit Rate rules on a Track File: against the Essence
    /// Track's Edit Rate when it can be read, else among the segments of
    /// each IndexSID; never on IAB Track Files.
    #[test]
    fn track_file_index_edit_rate_falls_back_and_skips_iab() {
        let regxml = |edit_rate: &str| {
            format!(
                r#"<r1:Preface xmlns:r1="http://www.smpte-ra.org/reg/395/2014/13/1/aaf" xmlns:r2="http://www.smpte-ra.org/reg/335/2012"><r2:ContentStorageObject><r1:ContentStorage><r2:Packages>
                <r1:SourcePackage><r2:PackageTracks><r1:TimelineTrack><r2:TrackID>2</r2:TrackID>{edit_rate}</r1:TimelineTrack></r2:PackageTracks>
                <r2:EssenceDescription><r1:WAVEPCMDescriptor><r2:LinkedTrackID>2</r2:LinkedTrackID></r1:WAVEPCMDescriptor></r2:EssenceDescription></r1:SourcePackage>
                </r2:Packages></r1:ContentStorage></r2:ContentStorageObject></r1:Preface>"#
            )
        };
        let index = || {
            Some(IndexSummary {
                segments: 2,
                rates: vec![(24, 1), (25, 1)],
                rate_at: vec![100, 200],
                sid_rates: vec![(2, (24, 1), 100), (2, (25, 1), 200)],
                ..IndexSummary::default()
            })
        };
        let path = Path::new("/v.mxf");
        for ed in EDITIONS {
            let codes = |xml: &str, iab: bool| {
                check_track_file_index_edit_rate(xml, iab, index, path, ed)
                    .into_iter()
                    .map(|i| i.code)
                    .collect::<Vec<_>>()
            };
            let label = ed.label();
            assert_eq!(
                codes(&regxml("<r2:EditRate>24/1</r2:EditRate>"), false),
                [format!(
                    "ST377-1:{label}:11.2.3/IndexEditRateNotTrackEditRate"
                )]
            );
            assert_eq!(
                codes(&regxml(""), false),
                [format!("ST377-1:{label}:11.2.3/IndexEditRatesDiffer")]
            );
            assert!(codes(&regxml(""), true).is_empty());
            assert!(codes(&regxml("<r2:EditRate>24/1</r2:EditRate>"), true).is_empty());
        }
    }
}
