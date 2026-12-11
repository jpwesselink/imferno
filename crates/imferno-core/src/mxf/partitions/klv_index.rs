//! ST 377-1 on the KLV items of each partition and on the index table
//! segments among them: one walk of every partition by the lengths of its
//! items ([`walk_partitions`]), then
//!
//! - §6.3.1, §6.3.3, §6.3.4 and §6.4: no bytes that are not KLV coded, BER
//!   lengths of the allowed forms, no KLV Fill right after another, the
//!   items of a partition in the order pack, header metadata, index table
//!   segments, essence ([`klv_findings`]);
//! - §7.1: HeaderByteCount and IndexByteCount count the header metadata
//!   and the index table segments of the partition ([`klv_findings`]);
//! - §11.1.9, §11.2.1 and §11.2.3: the items and values of the index table
//!   segments, their order and their repeats ([`index_findings`]).
//!
//! Everything is read from the items the walk finds, not from the byte
//! counts of the partition packs, so a wrong count does not hide what it
//! leaves out.

use std::borrow::Cow;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Seek, SeekFrom};

use super::{
    is_encrypted_triplet_key, is_essence_item, is_fill_key, is_index_key, is_partition_key,
    kind_name, parse_segment, IndexSegment, Pack, PackFinding, MAX_INDEX_BYTES, MAX_ITEMS,
};
use crate::catalogue::st377_1;

/// Most items kept per partition before its first essence item.
const MAX_HEAD: usize = 200_000;
/// Most items kept before the first essence item of all partitions
/// together.
const MAX_HEAD_TOTAL: usize = 1_000_000;
/// Most places a finding lists.
const MAX_LISTED: usize = 5;
/// Most index entries, and pairs of index table segments, compared
/// between repeated index table segments.
const MAX_COMPARED: usize = 20_000_000;
/// Most index table segments of one index table compared with each other.
const MAX_SEGMENTS: usize = 5_000;

/// What an item of a partition is, as these checks need it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Fill,
    Primer,
    /// A set or pack of the header metadata (structural or descriptive
    /// metadata, 060e2b34.xxxxxxxx.0d0101 or 0d0104) or another MXF file
    /// structure pack (0d0102).
    Metadata,
    Index,
    Rip,
    /// A partition pack the partitions found do not list.
    Pack,
    /// Another set or pack (060e2b34.02, not the Generic Container's
    /// 0d0103): metadata of a class imferno does not know (dark metadata).
    Dark,
    /// Anything else: essence, or metadata imferno does not know.
    Essence,
}

impl Class {
    fn of(key: &[u8; 16]) -> Class {
        if is_partition_key(key) {
            Class::Pack
        } else if is_fill_key(key) {
            Class::Fill
        } else if is_index_key(key) {
            Class::Index
        } else if key[8..14] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x11] {
            Class::Rip
        } else if key[4] == 0x02 && key[8..15] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x05, 0x01] {
            Class::Primer
        } else if !is_essence_item(key) {
            Class::Metadata
        } else if key[4] == 0x02 && key[8..11] != [0x0d, 0x01, 0x03] {
            Class::Dark
        } else {
            Class::Essence
        }
    }

    fn name(self) -> &'static str {
        match self {
            Class::Fill => "KLV Fill item",
            Class::Primer => "Primer Pack",
            Class::Metadata => "header metadata set",
            Class::Index => "index table segment",
            Class::Rip => "Random Index Pack",
            Class::Pack => "partition pack",
            Class::Dark => "set of a class imferno does not know",
            Class::Essence => "essence item",
        }
    }
}

/// One item of a partition: where it starts and ends, and what it is.
#[derive(Debug, Clone, Copy)]
pub(super) struct Item {
    at: u64,
    end: u64,
    class: Class,
}

/// Why the walk of a partition stopped before the end of the partition,
/// where it could not read on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stop {
    /// Bytes that do not start with an SMPTE key (06.0E.2B.34).
    NotKlv(u64),
    /// Fewer bytes than a key and a length are left before the end.
    Short(u64),
    /// A length field of a form §6.3.4 does not allow: 80h, or a long
    /// form of more than 9 bytes (first byte).
    LengthForm(u64, u8),
}

/// A count and the first few places.
#[derive(Debug, Clone)]
pub(super) struct Places<T> {
    pub(super) count: usize,
    pub(super) first: Vec<T>,
}

impl<T> Default for Places<T> {
    fn default() -> Self {
        Places {
            count: 0,
            first: Vec::new(),
        }
    }
}

impl<T> Places<T> {
    fn push(&mut self, t: T) {
        self.count += 1;
        if self.first.len() < MAX_LISTED {
            self.first.push(t);
        }
    }
}

/// What walking the KLV items of a partition by their lengths found
/// ([`walk_partitions`]).
#[derive(Debug, Clone, Default)]
pub(super) struct PartitionWalk<'a> {
    /// The item whose declared length runs past the partition: (item
    /// offset, declared length, where the partition ends).
    pub(super) overrun: Option<(u64, u64, u64)>,
    /// Whether the items end exactly where the partition ends, with no
    /// partition pack among them.
    pub(super) complete: bool,
    /// Where the last item that is not KLV Fill ends (the end of the
    /// partition pack when there is none).
    pub(super) data_end: u64,
    /// Where and why the walk stopped short of the end of the partition.
    pub(super) stop: Option<Stop>,
    /// Where the partition ends: the next partition pack, else the end of
    /// the file.
    end: u64,
    /// Where the header metadata ends as HeaderByteCount gives it: from the
    /// first item after the pack (after any KLV Fill there).
    region_end: u64,
    /// The items after the partition pack up to the first essence item
    /// after the header metadata (at most [`MAX_HEAD`], and
    /// [`MAX_HEAD_TOTAL`] over all partitions).
    head: Vec<Item>,
    /// Whether `head` misses items (too many, or the walk stopped before
    /// the first essence item or the end of the partition).
    head_cut: bool,
    /// The first essence item after the header metadata: offset and key.
    first_essence: Option<(u64, [u8; 16])>,
    /// Essence items after the header metadata (KLV Fill not counted), and
    /// the value length of the first.
    essence_items: u64,
    first_essence_len: u64,
    /// A partition pack among the items: one the partitions found do not
    /// list.
    unlisted_pack: bool,
    /// KLV Fill items right after another KLV Fill item.
    pub(super) fill_after_fill: Places<u64>,
    /// Items out of the order of §6.4: (item, what it is, the earlier item
    /// it comes after, what that is).
    late: Places<(u64, Class, u64, Class)>,
    /// Index table segments among the items, whatever the byte counts say.
    index_items: usize,
    /// The index table segments with 2-byte local lengths that could be
    /// read, in file order: borrowed from the segments the partitions'
    /// IndexByteCount gave when the same segment is among them, else read
    /// by the walk.
    segments: Vec<Cow<'a, IndexSegment>>,
    /// Whether index table segments were left unread (BER local lengths,
    /// unreadable, more bytes than imferno reads).
    segments_cut: bool,
}

impl PartitionWalk<'_> {
    /// Drops what only [`klv_findings`] and [`index_findings`] read: the
    /// items before the essence and the index table segments.
    pub(super) fn release(&mut self) {
        self.head = Vec::new();
        self.segments = Vec::new();
    }
}

/// A length field: (value, bytes of the field), or the first byte of a
/// form §6.3.4 does not allow, or `None` when it cannot be read.
fn read_length<R: Read>(r: &mut R) -> Option<Result<(u64, u64), u8>> {
    let mut first = [0u8; 1];
    r.read_exact(&mut first).ok()?;
    let b = first[0];
    if b < 0x80 {
        return Some(Ok((u64::from(b), 1)));
    }
    let n = usize::from(b & 0x7f);
    if n == 0 || n > 8 {
        return Some(Err(b));
    }
    let mut buf = [0u8; 8];
    r.read_exact(&mut buf[8 - n..]).ok()?;
    Some(Ok((u64::from_be_bytes(buf), 1 + n as u64)))
}

/// The KLV items of each partition, walked from its partition pack to the
/// next one (the end of the file after the last). The walk of a partition
/// stops at bytes that are no SMPTE key, at a length it cannot read and at
/// an item that runs past the partition; at most [`MAX_ITEMS`] items are
/// walked in all, and at most [`MAX_INDEX_BYTES`] of index table segments
/// read. Nothing is walked when scans of the essence are off. `known`: the
/// index table segments already read (in file order), which the walk
/// borrows instead of reading them again.
pub(super) fn walk_partitions<'a, R: Read + Seek>(
    r: &mut R,
    packs: &[Pack],
    file_len: u64,
    known: &'a [IndexSegment],
) -> Vec<PartitionWalk<'a>> {
    let mut out = vec![PartitionWalk::default(); packs.len()];
    if !crate::mxf::essence_scans::allowed() {
        // Nothing walked: nothing known of the items.
        for w in &mut out {
            w.head_cut = true;
        }
        return out;
    }
    let mut items = 0usize;
    let mut head_items = 0usize;
    let mut index_bytes = 0u64;
    for (i, p) in packs.iter().enumerate() {
        let end = packs.get(i + 1).map_or(file_len, |n| n.at).min(file_len);
        let w = &mut out[i];
        w.end = end;
        let mut pos = p.end;
        let mut clean = true;
        w.data_end = p.end;
        w.region_end = p.end.saturating_add(p.header_byte_count);
        let mut previous: Option<Class> = None;
        // The first index table segment and the first essence item after
        // the header metadata.
        let mut seen_index: Option<u64> = None;
        let mut seen_essence: Option<u64> = None;
        let mut first = true;
        while pos < end {
            if !super::klv_fits(pos, end) {
                w.stop = Some(Stop::Short(pos));
                clean = false;
                break;
            }
            if items >= MAX_ITEMS {
                clean = false;
                break;
            }
            items += 1;
            let mut key = [0u8; 16];
            if r.seek(SeekFrom::Start(pos)).is_err() || r.read_exact(&mut key).is_err() {
                clean = false;
                break;
            }
            // Bytes that are no SMPTE key (a gap, zeros after the RIP).
            if key[..4] != [0x06, 0x0e, 0x2b, 0x34] {
                w.stop = Some(Stop::NotKlv(pos));
                clean = false;
                break;
            }
            let (len, len_size) = match read_length(r) {
                Some(Ok(l)) => l,
                Some(Err(b)) => {
                    w.stop = Some(Stop::LengthForm(pos, b));
                    clean = false;
                    break;
                }
                None => {
                    clean = false;
                    break;
                }
            };
            let Some(next) = (pos + 16 + len_size).checked_add(len).filter(|n| *n <= end) else {
                w.overrun = Some((pos, len, end));
                clean = false;
                break;
            };
            let mut class = Class::of(&key);
            // §9.1: dark items may sit among the header metadata sets, and
            // HeaderByteCount counts them. Within the header metadata,
            // only Generic Container items (0d0103) are taken as essence.
            if class == Class::Essence && pos < w.region_end && key[8..11] != [0x0d, 0x01, 0x03] {
                class = Class::Metadata;
            }
            // A partition pack no Random Index Pack entry named: where this
            // partition ends is not known.
            if class == Class::Pack {
                clean = false;
                w.unlisted_pack = true;
            }
            if first {
                // HeaderByteCount counts from the first item after the KLV
                // Fill after the pack (two in a row are KlvFillAdjacent).
                if class == Class::Fill {
                    w.region_end = next.saturating_add(p.header_byte_count);
                } else {
                    first = false;
                }
            }
            if class == Class::Fill && previous == Some(Class::Fill) {
                w.fill_after_fill.push(pos);
            }
            if class != Class::Fill {
                w.data_end = next;
            }
            let after_header = pos >= w.region_end;
            // §6.4: header metadata, then index table segments, then
            // essence.
            if after_header && !w.unlisted_pack {
                let earlier = match class {
                    Class::Index => seen_essence.map(|e| (e, Class::Essence)),
                    Class::Primer | Class::Metadata => match (seen_index, seen_essence) {
                        (Some(x), Some(e)) if e < x => Some((e, Class::Essence)),
                        (Some(x), _) => Some((x, Class::Index)),
                        (None, Some(e)) => Some((e, Class::Essence)),
                        (None, None) => None,
                    },
                    _ => None,
                };
                if let Some((e, what)) = earlier {
                    w.late.push((pos, class, e, what));
                }
                match class {
                    Class::Index => {
                        seen_index.get_or_insert(pos);
                    }
                    Class::Essence => {
                        seen_essence.get_or_insert(pos);
                    }
                    _ => {}
                }
            }
            if class == Class::Essence && after_header {
                w.essence_items += 1;
                if w.first_essence.is_none() {
                    w.first_essence = Some((pos, key));
                    w.first_essence_len = len;
                }
            }
            if w.first_essence.is_none() {
                if w.head.len() < MAX_HEAD && head_items < MAX_HEAD_TOTAL {
                    head_items += 1;
                    w.head.push(Item {
                        at: pos,
                        end: next,
                        class,
                    });
                } else {
                    w.head_cut = true;
                }
            }
            if class == Class::Index {
                w.index_items += 1;
                let readable = key[5] == 0x53
                    && index_bytes.saturating_add(len) <= MAX_INDEX_BYTES
                    && usize::try_from(len).is_ok();
                let segment = readable
                    .then(|| {
                        index_bytes += len;
                        if let Ok(k) = known.binary_search_by_key(&pos, |s| s.at) {
                            if known[k].partition == p.at {
                                return Some(Cow::Borrowed(&known[k]));
                            }
                        }
                        let mut v = vec![0u8; len as usize];
                        r.read_exact(&mut v).ok()?;
                        let mut s = parse_segment(&v, p.at)?;
                        s.at = pos;
                        Some(Cow::Owned(s))
                    })
                    .flatten();
                match segment {
                    Some(s) => w.segments.push(s),
                    None => w.segments_cut = true,
                }
            }
            previous = Some(class);
            pos = next;
        }
        w.complete = clean && pos == end;
        // The head is whole when the walk reached the first essence item
        // or the end of the partition.
        if w.first_essence.is_none() && !(clean && pos == end) {
            w.head_cut = true;
        }
    }
    out
}

/// The places a finding names: the first [`MAX_LISTED`] and how many in
/// all.
#[derive(Debug, Default)]
struct Listed {
    first: Vec<(u64, String)>,
    count: usize,
}

impl FromIterator<(u64, String)> for Listed {
    fn from_iter<I: IntoIterator<Item = (u64, String)>>(iter: I) -> Self {
        let mut out = Listed::default();
        for (at, text) in iter {
            out.push(at, text);
        }
        out
    }
}

impl Listed {
    fn push(&mut self, at: u64, text: String) {
        self.count += 1;
        if self.first.len() < MAX_LISTED {
            self.first.push((at, text));
        }
    }

    /// `n` more places, not named.
    fn more(&mut self, n: usize) {
        self.count += n;
    }

    /// One finding of `rule`, at the first place.
    fn report(
        &self,
        out: &mut Vec<PackFinding>,
        rule: &'static crate::diagnostics::rule::Rule<st377_1::St377_1Edition>,
        message: &str,
        why: &str,
    ) {
        let Some((at, _)) = self.first.first() else {
            return;
        };
        let mut text = self
            .first
            .iter()
            .map(|(_, s)| s.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        if self.count > self.first.len() {
            text.push_str(&format!(" (and {} more)", self.count - self.first.len()));
        }
        out.push((*at, rule, message.into(), format!("{text}; {why}")));
    }
}

/// What [`klv_findings`] found, and the partition packs whose
/// IndexByteCount does not match their index table segments (the IndexSID
/// rules leave them out: the segments they read follow IndexByteCount).
pub(super) struct KlvFindings {
    pub(super) findings: Vec<PackFinding>,
    pub(super) index_count_wrong: Vec<u64>,
}

/// ST 377-1 §6.3.1, §6.3.3, §6.3.4, §6.4 and §7.1 on the walks of the
/// partitions `packs` (offsets in the details from `header_at`).
pub(super) fn klv_findings(packs: &[Pack], walks: &[PartitionWalk], header_at: u64) -> KlvFindings {
    let rel = |at: u64| at.saturating_sub(header_at);
    let mut out = Vec::new();
    let mut gaps = Listed::default();
    let mut forms = Listed::default();
    let mut fills = Listed::default();
    let mut late = Listed::default();
    let mut header = Listed::default();
    let mut index = Listed::default();
    let mut index_count_wrong = Vec::new();
    for (p, w) in packs.iter().zip(walks) {
        match w.stop {
            Some(Stop::NotKlv(at)) => gaps.push(
                at,
                format!(
                    "in the {} partition at byte {}, the bytes from byte {} on do not start with an SMPTE key (the partition ends at byte {})",
                    kind_name(p),
                    rel(p.at),
                    rel(at),
                    rel(w.end)
                ),
            ),
            Some(Stop::Short(at)) => gaps.push(
                at,
                format!(
                    "in the {} partition at byte {}, the {} bytes from byte {} to the end of the partition are not a KLV item",
                    kind_name(p),
                    rel(p.at),
                    w.end - at,
                    rel(at)
                ),
            ),
            Some(Stop::LengthForm(at, b)) => forms.push(
                at,
                format!(
                    "the item at byte {} has a length field starting {b:02x}h ({})",
                    rel(at),
                    if b == 0x80 {
                        "unspecified length".to_string()
                    } else {
                        format!("a {}-byte long form", 1 + usize::from(b & 0x7f))
                    }
                ),
            ),
            None => {}
        }
        for at in &w.fill_after_fill.first {
            fills.push(
                *at,
                format!("the KLV Fill item at byte {} follows another", rel(*at)),
            );
        }
        fills.more(w.fill_after_fill.count - w.fill_after_fill.first.len());
        // ST 2067-5 PartitionMixedContent reports a partition that holds
        // two of header metadata, index table segments and essence (by its
        // byte counts), which an item out of order makes it hold.
        let mixed = p.status != 0x11
            && [
                p.header_byte_count > 0,
                p.index_byte_count > 0,
                w.first_essence.is_some(),
            ]
            .iter()
            .filter(|b| **b)
            .count()
                > 1;
        if !mixed {
            for (at, what, after, earlier) in &w.late.first {
                late.push(
                    *at,
                    format!(
                        "in the {} partition at byte {}, the {} at byte {} comes after the {} at byte {}",
                        kind_name(p),
                        rel(p.at),
                        what.name(),
                        rel(*at),
                        earlier.name(),
                        rel(*after)
                    ),
                );
            }
            late.more(w.late.count - w.late.first.len());
        }
        // The byte counts, on a partition whose items before its essence
        // are all known and in order.
        if w.head_cut || w.unlisted_pack || w.late.count > 0 {
            continue;
        }
        let (h, i) = byte_counts(p, w, &rel);
        if let Some(text) = h {
            header.push(p.at, text);
        }
        if let Some(text) = i {
            index.push(p.at, text);
            index_count_wrong.push(p.at);
        }
    }
    gaps.report(
        &mut out,
        &st377_1::KlvNotContiguous,
        "Part of this MXF file is not KLV coded.",
        "§6.3.1: an MXF file is a contiguous sequence of KLV packets, with no gaps",
    );
    forms.report(
        &mut out,
        &st377_1::KlvLengthForm,
        "A KLV item of this MXF file has a length field of a form MXF does not allow.",
        "§6.3.4: the BER length 80h (unspecified length) is not used, and no long form exceeds 9 bytes",
    );
    fills.report(
        &mut out,
        &st377_1::KlvFillAdjacent,
        "This MXF file has KLV Fill items next to each other.",
        "§6.3.3: KLV Fill items should not be adjacent; contiguous Fill items should be one",
    );
    late.report(
        &mut out,
        &st377_1::PartitionItemOrder,
        "The items of a partition of this MXF file are not in the order MXF requires.",
        "§6.4: a partition holds its pack, then header metadata, then index table segments, then essence",
    );
    header.report(
        &mut out,
        &st377_1::HeaderByteCountMismatch,
        "A partition pack of this MXF file gives a HeaderByteCount that does not match its header metadata.",
        "§7.1: HeaderByteCount counts from the first byte of the Primer Pack key to the end of the last header metadata set, with the KLV Fill item right after it, and is zero without header metadata",
    );
    index.report(
        &mut out,
        &st377_1::IndexByteCountMismatch,
        "A partition pack of this MXF file gives an IndexByteCount that does not match its index table segments.",
        "§7.1: IndexByteCount counts from the first byte of the key of the first index table segment to the end of the last one, with the KLV Fill item right after it, and is zero without index table segments",
    );
    KlvFindings {
        findings: out,
        index_count_wrong,
    }
}

/// Where a byte count that starts at item `from` of `h` ends: the item it
/// ends before (`Ok(k)`, `h.len()` for the end of the head), or what is
/// wrong with it.
fn count_end(
    w: &PartitionWalk,
    from: usize,
    to: u64,
    rel: &dyn Fn(u64) -> u64,
) -> Result<usize, String> {
    let h = &w.head;
    let head_end = w.first_essence.map_or(w.end, |(at, _)| at);
    if to == head_end {
        return Ok(h.len());
    }
    if let Some(k) = h[from..].iter().position(|i| i.at == to) {
        return Ok(from + k);
    }
    if to > w.end {
        return Err(format!(
            "runs {} bytes past the end of the partition, at byte {}",
            to - w.end,
            rel(w.end)
        ));
    }
    if to > head_end {
        return Err(format!(
            "reaches into the essence that starts at byte {}",
            rel(head_end)
        ));
    }
    Err(h[from..]
        .iter()
        .find(|i| i.at < to && to < i.end)
        .map_or_else(
            || format!("ends at byte {}, where no item starts", rel(to)),
            |i| format!("ends inside the {} at byte {}", i.class.name(), rel(i.at)),
        ))
}

/// The HeaderByteCount and IndexByteCount of `p` against the items of its
/// walk `w` (whole up to the first essence item, in order): what is wrong
/// with each.
fn byte_counts(
    p: &Pack,
    w: &PartitionWalk,
    rel: &dyn Fn(u64) -> u64,
) -> (Option<String>, Option<String>) {
    let h = &w.head;
    let name = format!("the {} partition at byte {}", kind_name(p), rel(p.at));
    let class = |k: usize| h.get(k).map(|i| i.class);
    // KLV Fill may follow the pack (more than one is KlvFillAdjacent).
    let mut j = 0;
    while class(j) == Some(Class::Fill) {
        j += 1;
    }
    let hbc = p.header_byte_count;
    let ibc = p.index_byte_count;
    // The first item after the header metadata, as HeaderByteCount gives
    // it.
    let after = if hbc == 0 {
        // A header partition without a HeaderByteCount is
        // MissingHeaderMetadata.
        if class(j) == Some(Class::Primer) && p.kind != 0x02 {
            let text = format!(
                "{name} gives HeaderByteCount 0, but header metadata starts with the Primer Pack at byte {}",
                rel(h[j].at)
            );
            return (Some(text), None);
        }
        j
    } else {
        match class(j) {
            Some(Class::Primer) => {}
            // A header metadata set before the Primer Pack:
            // PrimerPackNotFirst.
            Some(Class::Metadata) => return (None, None),
            other => {
                let what = other.map_or_else(
                    || {
                        w.first_essence.map_or("nothing".to_string(), |(at, _)| {
                            format!("essence at byte {}", rel(at))
                        })
                    },
                    |c| format!("the {} at byte {}", c.name(), rel(h[j].at)),
                );
                let text = format!(
                    "{name} gives HeaderByteCount {hbc}, but holds no header metadata: no Primer Pack follows the pack ({what} does)"
                );
                return (Some(text), None);
            }
        }
        let start = h[j].at;
        let Some(to) = start.checked_add(hbc) else {
            return (Some(format!("{name} gives HeaderByteCount {hbc}")), None);
        };
        let k = match count_end(w, j, to, rel) {
            Ok(k) => k,
            Err(why) => {
                let text = format!(
                    "{name} gives HeaderByteCount {hbc}, which, counted from the Primer Pack at byte {}, {why}",
                    rel(start)
                );
                return (Some(text), None);
            }
        };
        let wrong = if let Some(i) = h[j..k].iter().find(|i| {
            matches!(
                i.class,
                Class::Index | Class::Rip | Class::Pack | Class::Essence
            )
        }) {
            Some(format!(
                "counts the {} at byte {} as header metadata",
                i.class.name(),
                rel(i.at)
            ))
        } else {
            match (class(k), class(k.wrapping_sub(1))) {
                (Some(Class::Primer | Class::Metadata), _) => Some(format!(
                    "leaves out the header metadata set at byte {}",
                    rel(h[k].at)
                )),
                (Some(Class::Fill), Some(Class::Primer | Class::Metadata)) => Some(format!(
                    "leaves out the KLV Fill item right after the last header metadata set, at byte {}",
                    rel(h[k].at)
                )),
                _ => None,
            }
        };
        if let Some(why) = wrong {
            let text = format!(
                "{name} gives HeaderByteCount {hbc}, which, counted from the Primer Pack at byte {}, {why}",
                rel(start)
            );
            return (Some(text), None);
        }
        k
    };
    // The index table segments: after the header metadata (and any KLV
    // Fill there, reported above when HeaderByteCount leaves it out).
    let mut i = after;
    while class(i) == Some(Class::Fill) {
        i += 1;
    }
    if class(i) != Some(Class::Index) {
        if ibc > 0 && w.index_items == 0 {
            return (
                None,
                Some(format!(
                    "{name} gives IndexByteCount {ibc}, but holds no index table segment"
                )),
            );
        }
        // Index table segments elsewhere in the partition are out of
        // order (PartitionItemOrder).
        return (None, None);
    }
    let start = h[i].at;
    if ibc == 0 {
        return (
            None,
            Some(format!(
                "{name} gives IndexByteCount 0, but an index table segment starts at byte {}",
                rel(start)
            )),
        );
    }
    let Some(to) = start.checked_add(ibc) else {
        return (None, Some(format!("{name} gives IndexByteCount {ibc}")));
    };
    let wrong = match count_end(w, i, to, rel) {
        Err(why) => Some(why),
        Ok(m) => {
            if let Some(x) = h[i..m]
                .iter()
                .find(|x| !matches!(x.class, Class::Index | Class::Fill))
            {
                Some(format!(
                    "counts the {} at byte {} as index table segments",
                    x.class.name(),
                    rel(x.at)
                ))
            } else {
                match (class(m), class(m - 1)) {
                    (Some(Class::Index), _) => Some(format!(
                        "leaves out the index table segment at byte {}",
                        rel(h[m].at)
                    )),
                    (Some(Class::Fill), Some(Class::Index)) => Some(format!(
                        "leaves out the KLV Fill item right after the last index table segment, at byte {}",
                        rel(h[m].at)
                    )),
                    _ => None,
                }
            }
        }
    };
    (
        None,
        wrong.map(|why| {
            format!(
                "{name} gives IndexByteCount {ibc}, which, counted from the index table segment at byte {}, {why}",
                rel(start)
            )
        }),
    )
}

/// Whether the essence container labels name a coding without inter-frame
/// prediction: JPEG 2000 (ST 422, 020c), ACES (0219), ProRes (021c), FFV1
/// (0223), uncompressed PCM audio (ST 382, 0206), IAB (ST 2067-201, 021d)
/// and timed text (ST 429-5, 0213). Other labels (MPEG-2, AVC, HEVC, the
/// encrypted Generic Container) are not taken as such.
fn intra_only(labels: &[[u8; 16]]) -> bool {
    !labels.is_empty()
        && labels.iter().all(|u| {
            u[..4] == [0x06, 0x0e, 0x2b, 0x34]
                && u[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x02]
                && matches!(u[13], 0x0c | 0x19 | 0x1c | 0x23 | 0x06 | 0x1d | 0x13)
        })
}

/// The edit units in the essence container of BodySID `sid` when each is
/// `eubc` bytes long, from the walks: the one essence element's value
/// divided by it when the container is one element (clip wrapping), else
/// all essence bytes (KLV Fill included) divided by it. `None` when the
/// essence is not walked whole, is encrypted, or does not divide.
fn container_edit_units(
    packs: &[Pack],
    walks: &[PartitionWalk],
    sid: u32,
    eubc: u64,
) -> Option<u64> {
    let mut elements = 0u64;
    let mut bytes = 0u64;
    let mut clip_len = None;
    for (p, w) in packs.iter().zip(walks) {
        if p.body_sid != sid || !matches!(p.kind, 0x02 | 0x03) || p.status == 0x11 {
            continue;
        }
        let Some((at, key)) = w.first_essence else {
            continue;
        };
        if !w.complete || is_encrypted_triplet_key(&key) {
            return None;
        }
        elements += w.essence_items;
        bytes += w.end - at;
        clip_len = Some(w.first_essence_len);
    }
    if eubc == 0 || elements == 0 {
        return None;
    }
    let total = if elements == 1 { clip_len? } else { bytes };
    total.is_multiple_of(eubc).then(|| total / eubc)
}

/// ST 377-1 §11.1.9, §11.2.1 and §11.2.3 on the index table segments the
/// walks found (`labels`: the essence container labels of the header
/// partition pack).
pub(super) fn index_findings(
    packs: &[Pack],
    walks: &[PartitionWalk],
    header_at: u64,
    labels: &[[u8; 16]],
) -> Vec<PackFinding> {
    let rel = |at: u64| at.saturating_sub(header_at);
    let mut out = Vec::new();
    let segments: Vec<&IndexSegment> = walks
        .iter()
        .flat_map(|w| w.segments.iter().map(|s| &**s))
        .collect();
    let cbr = |s: &IndexSegment| s.edit_unit_byte_count > 0 && !s.items.entries;
    // Whether index table segments were left unread: which index tables
    // they belong to is not known.
    let cut = walks.iter().any(|w| w.segments_cut);
    // The segments of each IndexSID, in file order.
    let mut by_sid: BTreeMap<u32, Vec<&IndexSegment>> = BTreeMap::new();
    for s in &segments {
        by_sid.entry(s.index_sid).or_default().push(s);
    }

    // §11.2.3 Table 26: the Req items (IndexSID and BodySID are
    // IndexSegmentStreamIdMissing).
    let missing: Listed = segments
        .iter()
        .filter_map(|s| {
            let gone: Vec<&str> = [
                (s.items.instance_uid, "Instance UID (3C0A)"),
                (s.items.edit_rate, "Index Edit Rate (3F0B)"),
                (s.items.start, "Index Start Position (3F0C)"),
                (s.items.duration, "Index Duration (3F0D)"),
            ]
            .into_iter()
            .filter_map(|(has, what)| (!has).then_some(what))
            .collect();
            (!gone.is_empty()).then(|| {
                (
                    s.at,
                    format!(
                        "the index table segment at byte {} has no {}",
                        rel(s.at),
                        gone.join(", ")
                    ),
                )
            })
        })
        .collect();
    missing.report(
        &mut out,
        &st377_1::IndexSegmentItemMissing,
        "An index table segment of this MXF file lacks an item every segment carries.",
        "§11.2.3 Table 26: Instance UID, Index Edit Rate, Index Start Position and Index Duration are required",
    );

    // §11.2.3 condition 2: without an Edit Unit Byte Count, the Index
    // Duration is the right, non-zero value: one edit unit per entry.
    let duration: Listed = segments
        .iter()
        .filter(|s| s.items.duration && s.edit_unit_byte_count == 0)
        .filter_map(|s| {
            let n = s.offsets.len();
            let whole = s.declared_entries == u32::try_from(n).ok();
            let wrong = if s.duration <= 0 {
                Some(format!("Index Duration {}", s.duration))
            } else if s.items.entries && whole && u64::try_from(s.duration).ok() != Some(n as u64) {
                Some(format!("Index Duration {} for {n} index entries", s.duration))
            } else {
                None
            };
            wrong.map(|w| {
                (
                    s.at,
                    format!(
                        "the index table segment at byte {} gives {w}, with no Edit Unit Byte Count",
                        rel(s.at)
                    ),
                )
            })
        })
        .collect();
    duration.report(
        &mut out,
        &st377_1::IndexDurationMismatch,
        "An index table segment of this MXF file gives a wrong Index Duration.",
        "§11.2.3 condition 2: where Edit Unit Byte Count is zero, Index Duration is the correct, non-zero duration of the segment, which has one index entry per edit unit",
    );

    // §11.1.9: a constant-size index of PCM audio gives Index Duration 0
    // or the edit units of the container.
    if labels.iter().any(super::is_pcm_mapping) {
        let mut wrong = Listed::default();
        for of in by_sid.values() {
            let of: Vec<&IndexSegment> = of.iter().copied().filter(|s| cbr(s)).collect();
            // Condition 1 of §11.1.9 only: one Edit Unit Byte Count.
            let Some(first) = of.first() else {
                continue;
            };
            if of
                .iter()
                .any(|s| s.edit_unit_byte_count != first.edit_unit_byte_count)
            {
                continue;
            }
            // §11.2.1 item 3 lets the index table be split into segments
            // in several partitions; then a segment from edit unit 0 need
            // not index the whole container, whatever §11.1.9 says of its
            // duration (contested: not reported).
            if of.iter().any(|s| s.start > 0) {
                continue;
            }
            let eubc = u64::from(first.edit_unit_byte_count);
            let Some(units) = container_edit_units(packs, walks, first.body_sid, eubc) else {
                continue;
            };
            for s in of.iter().filter(|s| {
                s.start == 0 && s.duration != 0 && u64::try_from(s.duration).ok() != Some(units)
            }) {
                wrong.push(
                    s.at,
                    format!(
                        "the index table segment at byte {} gives Edit Unit Byte Count {eubc} and Index Duration {}; the essence container holds {units} edit units of that size",
                        rel(s.at),
                        s.duration
                    ),
                );
            }
        }
        wrong.report(
            &mut out,
            &st377_1::CbrIndexDurationMismatch,
            "The constant bit rate index of this MXF file gives another duration than its essence has.",
            "§11.1.9: without an index entry array, Edit Unit Byte Count is the size of an edit unit and Index Duration is 0 or the number of edit units in the essence container",
        );
    }

    // §11.1.9: every appearance of a constant-size index table segment has
    // the same values. Only the Edit Unit Byte Count is compared: Index
    // Duration may be 0 in one copy and the container's edit units in
    // another (both allowed), and a copy in an Open or Incomplete
    // partition may still change.
    let status: HashMap<u64, u8> = packs.iter().map(|p| (p.at, p.status)).collect();
    let settled = |s: &IndexSegment| {
        !status
            .get(&s.partition)
            .is_some_and(|st| matches!(st, 0x01..=0x03))
    };
    let mut copies = Listed::default();
    let mut first: HashMap<(u32, i64), &IndexSegment> = HashMap::new();
    for &s in segments.iter().filter(|s| cbr(s) && settled(s)) {
        let e = match first.entry((s.index_sid, s.start)) {
            Entry::Vacant(v) => {
                v.insert(s);
                continue;
            }
            Entry::Occupied(o) => *o.get(),
        };
        if e.edit_unit_byte_count != s.edit_unit_byte_count {
            copies.push(
                s.at,
                format!(
                    "the index table segment at byte {} gives Edit Unit Byte Count {}; the one at byte {}, of the same IndexSID and Index Start Position, {}",
                    rel(s.at),
                    s.edit_unit_byte_count,
                    rel(e.at),
                    e.edit_unit_byte_count
                ),
            );
        }
    }
    copies.report(
        &mut out,
        &st377_1::CbrIndexSegmentCopiesDiffer,
        "Copies of a constant bit rate index table segment of this MXF file give different values.",
        "§11.1.9: each appearance of an index table segment of a constant edit unit size has identical values",
    );

    // §11.2.3 Table 28 condition vi: no prediction flags for a coding
    // without inter-frame prediction.
    if intra_only(labels) {
        let flagged: Listed = segments
            .iter()
            .filter_map(|s| {
                let mut set = s.flags.iter().enumerate().filter(|(_, f)| **f & 0x30 != 0);
                let (i, f) = set.next()?;
                let n = 1 + set.count();
                Some((
                    s.at,
                    format!(
                        "the index table segment at byte {} has {n} index entries with a prediction flag set, the first for edit unit {} (flags {f:02x}h)",
                        rel(s.at),
                        s.start.saturating_add(i as i64)
                    ),
                ))
            })
            .collect();
        flagged.report(
            &mut out,
            &st377_1::IndexPredictionFlags,
            "The index of this MXF file marks edit units as predicted, but the essence coding has no inter-frame prediction.",
            "§11.2.3 Table 28 condition vi: the forward and backward prediction flags are zero when the compression scheme of the indexed essence defines no inter-frame prediction",
        );
    }

    // §11.2.1 items 4 to 6: per index table, in file order.
    let mut overlap = Listed::default();
    let mut resumed = Listed::default();
    let mut offsets = Listed::default();
    let mut compared = 0usize;
    for of in by_sid.values() {
        // (segment, first edit unit, end): a constant-size segment of
        // duration 0 indexes every edit unit from its start; a segment
        // whose duration is not known (IndexDurationMismatch) is left out.
        let of: Vec<(&IndexSegment, i64, i64)> = of
            .iter()
            .filter(|s| s.items.start)
            .filter_map(|s| {
                let end = if s.duration > 0 {
                    s.start.saturating_add(s.duration)
                } else if s.duration == 0 && cbr(s) {
                    i64::MAX
                } else {
                    return None;
                };
                (end > s.start).then_some((*s, s.start, end))
            })
            .take(MAX_SEGMENTS)
            .collect();
        let mut covered = i64::MIN;
        // The first segment that repeats edit units already indexed.
        let mut repeat: Option<&IndexSegment> = None;
        // The last segment of each partition so far, and its end.
        let mut last: std::collections::HashMap<u64, (&IndexSegment, i64)> =
            std::collections::HashMap::new();
        for (n, &(s, start, end)) in of.iter().enumerate() {
            // Item 5: in one partition, each segment starts after the one
            // before it ends.
            let mut overlaps = false;
            if let Some((e, e_end)) = last.insert(s.partition, (s, end)) {
                if start < e_end {
                    overlaps = true;
                }
                // With segments left unread, the one between may be
                // missing: not reported.
                if overlaps && !cut {
                    overlap.push(
                        s.at,
                        format!(
                            "in the partition at byte {}, the index table segment at byte {} starts at edit unit {start}, before the segment at byte {} ends{}",
                            rel(s.partition),
                            rel(s.at),
                            rel(e.at),
                            if e_end == i64::MAX {
                                " (it indexes every edit unit from its start)".to_string()
                            } else {
                                format!(" (at edit unit {e_end})")
                            }
                        ),
                    );
                }
            }
            // Item 6: a repetition starts after the table it repeats is
            // complete, so no segment after it indexes new edit units. A
            // segment that repeats earlier ones and goes on (item 1:
            // repeated segments may accumulate earlier ones) is not a
            // repetition, nor are the segments of one partition that
            // together repeat earlier ones and go on: the partition
            // accumulates the table (a footer completing an index table
            // distributed over the body partitions).
            // A segment that overlaps the one before it in its partition
            // is IndexSegmentsOverlap, not a repetition.
            if start < covered && end <= covered {
                if !overlaps {
                    repeat.get_or_insert(s);
                }
            } else if end > covered {
                if let Some(r) = repeat.take().filter(|r| r.partition != s.partition && !cut) {
                    resumed.push(
                        s.at,
                        format!(
                            "the index table segment at byte {} indexes edit units from {} on, after the segment at byte {} began to repeat the table, which then indexed edit units up to {covered}",
                            rel(s.at),
                            start.max(covered),
                            rel(r.at)
                        ),
                    );
                }
                covered = end;
            }
            // Item 4: a repeated edit unit has the same byte offset in
            // every segment that indexes it.
            if s.offsets.is_empty() || compared >= MAX_COMPARED {
                continue;
            }
            for &(e, e_start, e_end) in &of[..n] {
                // Each pair of segments counts, so that many small
                // segments cannot make this quadratic without bound.
                compared += 1;
                if compared >= MAX_COMPARED {
                    break;
                }
                if e.offsets.is_empty() || e_end <= start || end <= e_start {
                    continue;
                }
                let from = start.max(e_start);
                let to = end.min(e_end);
                let mut unit = from;
                while unit < to && compared < MAX_COMPARED {
                    compared += 1;
                    let a = usize::try_from(unit - e_start)
                        .ok()
                        .and_then(|i| e.offsets.get(i));
                    let b = usize::try_from(unit - start)
                        .ok()
                        .and_then(|i| s.offsets.get(i));
                    match (a, b) {
                        (Some(a), Some(b)) if a != b => {
                            offsets.push(
                                s.at,
                                format!(
                                    "edit unit {unit}: Stream Offset {b} in the index table segment at byte {}, {a} in the one at byte {}",
                                    rel(s.at),
                                    rel(e.at)
                                ),
                            );
                            break;
                        }
                        (Some(_), Some(_)) => unit += 1,
                        _ => break,
                    }
                }
            }
        }
    }
    overlap.report(
        &mut out,
        &st377_1::IndexSegmentsOverlap,
        "Index table segments of this MXF file overlap within a partition.",
        "§11.2.1 items 5 and 6: the Start Positions of consecutive index table segments increase so that they do not overlap, and a repetition of an index table starts in a new partition",
    );
    resumed.report(
        &mut out,
        &st377_1::IndexRepeatBeforeComplete,
        "The index table of this MXF file is repeated before it is complete.",
        "§11.2.1 item 6: the previous index table is completed before a repetition of it starts",
    );
    offsets.report(
        &mut out,
        &st377_1::IndexRepeatOffsetMismatch,
        "Repeated index entries of this MXF file give different byte offsets for one edit unit.",
        "§11.2.1 item 4: each repeated edit unit has identical byte offsets in every index table segment that indexes it",
    );
    out
}
