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
use crate::diagnostics::{Location, ValidationIssue};

/// Most partitions read; a 60 s spacing gives a few hundred for a
/// feature-length file.
const MAX_PARTITIONS: usize = 100_000;
/// Most bytes of index table segments read from one partition.
const MAX_INDEX_BYTES: u64 = 256 * 1024 * 1024;

/// A partition pack (ST 377-1 §6.11), the items these checks use.
#[derive(Debug, Clone)]
struct Pack {
    /// Absolute offset of the pack key.
    at: u64,
    /// Key byte 14: 02h header, 03h body, 04h footer.
    kind: u8,
    /// Key byte 15: 11h is a Generic Stream Partition (ST 410).
    status: u8,
    /// Absolute offset just past the pack value.
    end: u64,
    previous: u64,
    footer: u64,
    header_byte_count: u64,
    index_byte_count: u64,
    body_offset: u64,
    body_sid: u32,
    essence_containers: Vec<[u8; 16]>,
}

impl Pack {
    fn has_essence(&self) -> bool {
        self.body_sid != 0 && self.kind != 0x04 && self.status != 0x11
    }
}

/// An index table segment (ST 377-1 §11.2), the items these checks use.
#[derive(Debug, Default, Clone)]
struct IndexSegment {
    /// Absolute offset of the partition that holds it.
    partition: u64,
    rate: Option<(i64, i64)>,
    start: i64,
    duration: i64,
    index_sid: u32,
    edit_unit_byte_count: u32,
    /// Stream offset of each edit unit from `start` (VBR).
    offsets: Vec<u64>,
    /// The Flags byte of each Index Entry, in the order of `offsets`.
    flags: Vec<u8>,
}

fn read_ber<R: Read>(r: &mut R) -> Option<(u64, u64)> {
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
fn klv_fits(pos: u64, end: u64) -> bool {
    pos.checked_add(17).is_some_and(|e| e <= end)
}

fn is_partition_key(k: &[u8; 16]) -> bool {
    k[..4] == [0x06, 0x0e, 0x2b, 0x34]
        && k[4] == 0x02
        && k[5] == 0x05
        && k[8..13] == [0x0d, 0x01, 0x02, 0x01, 0x01]
        && matches!(k[13], 0x02..=0x04)
}

fn is_index_key(k: &[u8; 16]) -> bool {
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

fn read_pack<R: Read + Seek>(r: &mut R, at: u64, file_len: u64) -> Option<Pack> {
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
        kind: key[13],
        status: key[14],
        end,
        previous: u64_at(&v, 16)?,
        footer: u64_at(&v, 24)?,
        header_byte_count: u64_at(&v, 32)?,
        index_byte_count: u64_at(&v, 40)?,
        body_offset: u64_at(&v, 52)?,
        body_sid: u32_at(&v, 60)?,
        essence_containers,
    })
}

/// Partition offsets (relative to the header partition) from a Random
/// Index Pack at the end of the file.
fn rip_offsets<R: Read + Seek>(r: &mut R, file_len: u64) -> Option<Vec<u64>> {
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
            .filter_map(|c| u64_at(c, 4))
            .collect(),
    )
}

/// Every partition pack of the file, in file order; `None` when they cannot
/// all be found without walking the essence.
fn partitions<R: Read + Seek>(r: &mut R, header_at: u64, file_len: u64) -> Option<Vec<Pack>> {
    let header = read_pack(r, header_at, file_len)?;
    let mut packs: Vec<Pack> = Vec::new();
    if let Some(offsets) = rip_offsets(r, file_len) {
        if offsets.len() > MAX_PARTITIONS {
            return None;
        }
        for rel in offsets {
            packs.push(read_pack(r, header_at.checked_add(rel)?, file_len)?);
        }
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
            out.push(parse_segment(&v, pack.at)?);
        }
        pos = next;
    }
    Some(out)
}

/// The items of an index table segment (a 2-byte tag, 2-byte length local
/// set).
fn parse_segment(v: &[u8], partition: u64) -> Option<IndexSegment> {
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
            0x3f0b if len == 8 => {
                let n = i64::from(i32::from_be_bytes(item[..4].try_into().ok()?));
                let d = i64::from(i32::from_be_bytes(item[4..].try_into().ok()?));
                s.rate = Some((n, d));
            }
            0x3f0c if len == 8 => s.start = i64::from_be_bytes(item.try_into().ok()?),
            0x3f0d if len == 8 => s.duration = i64::from_be_bytes(item.try_into().ok()?),
            0x3f05 if len == 4 => s.edit_unit_byte_count = u32_at(item, 0)?,
            0x3f06 if len == 4 => s.index_sid = u32_at(item, 0)?,
            0x3f0a if len >= 8 => {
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

/// Whether the essence container ULs name a frame-wrapped Generic Container
/// mapping (ST 379-2: byte 15 is 01h). Two labels are left out because
/// their byte 15 does not give the wrapping of the essence: the encrypted
/// Generic Container (060e2b34.04010107.0d010301.020b0100, byte 14 0Bh,
/// used for encrypted frame- and clip-wrapped essence alike) and Generic
/// Essence Multiple Mappings (0d010301.027f0100, byte 14 7Fh).
fn frame_wrapped(ecs: &[[u8; 16]]) -> bool {
    ecs.iter().any(|u| {
        u[..4] == [0x06, 0x0e, 0x2b, 0x34]
            && u[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x02]
            && !matches!(u[13], 0x0b | 0x7f)
            && u[14] == 0x01
    })
}

/// The edit unit at stream offset `offset`, from the index tables.
fn edit_unit_at(segments: &[IndexSegment], offset: u64) -> Option<i64> {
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

/// Most bytes of a timed text document read.
const MAX_DOCUMENT_BYTES: u64 = 64 * 1024 * 1024;

/// The value of the first essence element of the first essence partition:
/// for a Timed Text Track File (ST 429-5, clip-wrapped) the timed text
/// document. `None` when the partitions cannot be found or the file has no
/// essence element of a plausible size.
pub fn first_essence_element<R: Read + Seek>(r: &mut R) -> Option<Vec<u8>> {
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
            return Some(v);
        }
        pos = pos.checked_add(16 + len_size)?.checked_add(len)?;
    }
    None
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
}

/// The index table segments of the Track File `r` reads, summed up.
/// `None` when the partitions or the index tables cannot be read.
pub fn index_summary<R: Read + Seek>(r: &mut R) -> Option<IndexSummary> {
    let header_at = smpte_mxf::seek_header_partition(r).ok()?;
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let packs = partitions(r, header_at, file_len)?;
    let mut out = IndexSummary::default();
    for p in &packs {
        for s in index_segments(r, p, file_len)? {
            out.segments += 1;
            if let Some(rate) = s.rate {
                if !out.rates.contains(&rate) {
                    out.rates.push(rate);
                }
            }
            if s.offsets.is_empty() {
                out.without_entries += 1;
            }
            out.entries += s.offsets.len();
            out.not_random_access += s.flags.iter().filter(|f| *f & 0x80 == 0).count();
            if s.start == 0 && out.first_offset.is_none() {
                out.first_offset = s.offsets.first().copied();
            }
        }
    }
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
/// and lengths are read. `None` when the partitions cannot be found, a
/// packet runs past its partition, or there are more than
/// [`MAX_ESSENCE_KLVS`].
pub fn essence_klvs<R: Read + Seek>(r: &mut R) -> Option<Vec<EssenceKlv>> {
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
            out.push(EssenceKlv {
                partition: p.at,
                key,
                value_at,
                kl: 16 + len_size,
                len,
            });
            pos = next;
        }
    }
    Some(out)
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
    let mut segments: Vec<IndexSegment> = Vec::new();
    for p in &packs {
        match index_segments(r, p, file_len) {
            Some(s) => segments.extend(s),
            None => return issues,
        }
    }
    let essence: Vec<&Pack> = packs.iter().filter(|p| p.has_essence()).collect();
    let on_file =
        |i: ValidationIssue| i.with_location(Location::new().with_file(path.to_path_buf()));

    // §5.1.4: the partition after essence partition j (the next partition
    // in the file) holds its index. ST 377-1 allows index segments to be
    // repeated, e.g. in the footer: a copy of a segment that is also in
    // its right place is not late.
    let mut placed: Vec<(u32, i64, i64)> = Vec::new();
    let mut misplaced: Vec<(&IndexSegment, u64)> = Vec::new();
    for s in &segments {
        let first = match s.offsets.first() {
            Some(o) => *o,
            None if s.edit_unit_byte_count > 0 => {
                (s.start.max(0) as u64).saturating_mul(u64::from(s.edit_unit_byte_count))
            }
            None => continue,
        };
        let Some(j) = essence.iter().rposition(|p| p.body_offset <= first) else {
            continue;
        };
        let indexed = essence[j].at;
        let Some(k) = packs.iter().position(|p| p.at == indexed) else {
            continue;
        };
        if packs.get(k + 1).is_some_and(|n| n.at == s.partition) {
            placed.push((s.index_sid, s.start, s.duration));
        } else {
            misplaced.push((s, indexed));
        }
    }
    let late: Vec<String> = misplaced
        .into_iter()
        .filter(|(s, _)| !placed.contains(&(s.index_sid, s.start, s.duration)))
        .map(|(s, indexed)| {
            format!(
                "edit units from {} are indexed in the partition at byte {}, not in the one after \
                 the essence partition at byte {}",
                s.start,
                s.partition.saturating_sub(header_at),
                indexed.saturating_sub(header_at)
            )
        })
        .collect();
    if !late.is_empty() {
        let n = late.len();
        let late = &late[..n.min(5)];
        issues.push(on_file(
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

    // §5.1.3: frame-wrapped files only, all but the last body partition.
    let wrapped = packs
        .first()
        .is_some_and(|h| frame_wrapped(&h.essence_containers));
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
                for (i, w) in positions.windows(2).enumerate() {
                    let units = w[1].saturating_sub(w[0]);
                    // units × rd / rn seconds, compared in edit units.
                    let secs = units as f64 * rd as f64 / rn as f64;
                    if !(54.0..=66.0).contains(&secs) {
                        off.push(format!("body partition {} lasts {secs:.1} s", i + 1));
                    }
                }
                if !off.is_empty() {
                    let n = off.len();
                    off.truncate(5);
                    issues.push(on_file(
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

    fn klv(out: &mut Vec<u8>, key: &[u8; 16], value: &[u8]) {
        out.extend_from_slice(key);
        out.push(0x83);
        out.extend_from_slice(&(value.len() as u32).to_be_bytes()[1..]);
        out.extend_from_slice(value);
    }

    /// An index table segment at 24 fps of `n` edit units from `start`,
    /// one byte of essence per... the stream offsets given.
    fn segment(start: i64, offsets: &[u64]) -> Vec<u8> {
        let mut v = Vec::new();
        let mut item = |tag: u16, data: &[u8]| {
            v.extend_from_slice(&tag.to_be_bytes());
            v.extend_from_slice(&(data.len() as u16).to_be_bytes());
            v.extend_from_slice(data);
        };
        item(0x3f0b, &[0, 0, 0, 24, 0, 0, 0, 1]);
        item(0x3f0c, &start.to_be_bytes());
        item(0x3f0d, &(offsets.len() as i64).to_be_bytes());
        item(0x3f05, &0u32.to_be_bytes());
        item(0x3f06, &1u32.to_be_bytes());
        item(0x3f07, &1u32.to_be_bytes());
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

    struct Part {
        kind: u8,
        body_sid: u32,
        body_offset: u64,
        index: Vec<u8>,
        essence: Vec<u8>,
    }

    /// A file of the given partitions with a RIP; offsets are patched in.
    fn file(parts: &[Part]) -> Vec<u8> {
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
            v.extend_from_slice(&u32::from(!p.index.is_empty()).to_be_bytes());
            v.extend_from_slice(&p.body_offset.to_be_bytes());
            v.extend_from_slice(&p.body_sid.to_be_bytes());
            v.extend_from_slice(&[0u8; 16]);
            v.extend_from_slice(&1u32.to_be_bytes());
            v.extend_from_slice(&16u32.to_be_bytes());
            v.extend_from_slice(&J2K_FRAME);
            let key = [
                0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01,
                p.kind, 0x04, 0x00,
            ];
            klv(&mut out, &key, &v);
            out.extend_from_slice(&p.index);
            out.extend_from_slice(&p.essence);
            prev = at;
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
    fn without_rip_or_footer_link_nothing_is_reported() {
        let mut bytes = layout(24 * 70, 24 * 10, true);
        let len = bytes.len();
        bytes[len - 1] ^= 0xff; // break the RIP length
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
        assert_eq!(edit_unit_at(&[seg], 1), Some(i64::MAX));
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
}
