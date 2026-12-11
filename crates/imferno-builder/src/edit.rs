//! KLV editor: read a written MXF file back as a list of KLV triplets,
//! change it, and write it again.
//!
//! [`KlvFile::parse`] splits a file into its Run-In, its triplets and any
//! trailing bytes, and knows which triplets are partition packs, the
//! Primer Pack, header metadata sets, index table segments, KLV Fill,
//! essence and the Random Index Pack (RIP). Two kinds of [`Edit`]:
//!
//! - structural edits (remove, duplicate, move, insert, new key, new
//!   value): with [`Consistency::Recompute`] the file stays consistent:
//!   lengths, partition offsets (ThisPartition, PreviousPartition,
//!   FooterPartition), HeaderByteCount, IndexByteCount and the RIP follow
//!   the edited triplets;
//! - lies (a declared length beyond the end of the file, a BER length of
//!   9 or more bytes, a partition field or RIP offset set to any value, a
//!   file cut short): applied after any recomputation, so the file says
//!   exactly what the edit asked for.
//!
//! With [`Consistency::Keep`] nothing is recomputed: every length and
//! offset is written as it was read, and only the lies change.
//!
//! ```
//! use imferno_builder::edit::{Consistency, Edit, KlvFile, PartitionField};
//! use imferno_builder::{App, App2E, TrackFile};
//!
//! let bytes = TrackFile::picture_j2k(App::App2E(App2E::V2020)).build().bytes();
//! let mut f = KlvFile::parse(&bytes).unwrap();
//! assert_eq!(f.write(Consistency::Recompute), bytes);
//! let footer = f.partitions().len() - 1;
//! f.edit(Edit::PartitionField { partition: footer, field: PartitionField::Previous, value: 0 });
//! let lying = f.write(Consistency::Recompute);
//! assert_eq!(lying.len(), bytes.len());
//! ```

use std::fmt;

use crate::klv::{ber, BerLength, Ul};

/// What a triplet is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    /// A partition pack: header, body or footer.
    Partition(PartitionKind),
    Primer,
    /// A header metadata set (any local set that is not an index table
    /// segment).
    HeaderSet,
    IndexSegment,
    Fill,
    RandomIndexPack,
    /// Essence, or anything else.
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionKind {
    Header,
    Body,
    Footer,
}

/// One triplet: its key, its length field as read (or as recomputed) and
/// its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KlvItem {
    pub key: Ul,
    pub len_bytes: Vec<u8>,
    pub value: Vec<u8>,
}

impl KlvItem {
    /// A triplet with a 4-byte BER length.
    pub fn new(key: Ul, value: Vec<u8>) -> Self {
        let len_bytes = ber(value.len() as u64, BerLength::Fixed(4));
        KlvItem {
            key,
            len_bytes,
            value,
        }
    }

    pub fn kind(&self) -> ItemKind {
        kind_of(&self.key)
    }

    fn encoded_len(&self) -> u64 {
        16 + self.len_bytes.len() as u64 + self.value.len() as u64
    }

    /// The length field re-encoded for the current value, in as many bytes
    /// as before when the value still fits.
    fn recompute_len(&mut self) {
        let n = self.value.len() as u64;
        let width = self.len_bytes.len();
        self.len_bytes = if width <= 1 || width > 9 {
            ber(n, BerLength::Shortest)
        } else if width == 9 || n < 1u64 << (8 * (width - 1)) {
            ber(n, BerLength::Fixed(width as u8))
        } else {
            ber(n, BerLength::Shortest)
        };
    }
}

const PARTITION_PREFIX: [u8; 13] = [
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01,
];

fn kind_of(k: &Ul) -> ItemKind {
    let k = &k.0;
    if k[..4] != [0x06, 0x0e, 0x2b, 0x34] {
        return ItemKind::Other;
    }
    if k[..13] == PARTITION_PREFIX {
        return match (k[13], k[14]) {
            (0x02, _) => ItemKind::Partition(PartitionKind::Header),
            (0x03, _) => ItemKind::Partition(PartitionKind::Body),
            (0x04, _) => ItemKind::Partition(PartitionKind::Footer),
            (0x05, 0x01) => ItemKind::Primer,
            (0x11, 0x01) => ItemKind::RandomIndexPack,
            _ => ItemKind::Other,
        };
    }
    if k[4] == 0x01 && k[8..] == [0x03, 0x01, 0x02, 0x10, 0x01, 0x00, 0x00, 0x00] {
        return ItemKind::Fill;
    }
    if k[4] == 0x02 && k[5] & 0x0f == 0x03 {
        if k[8..14] == [0x0d, 0x01, 0x02, 0x01, 0x01, 0x10] {
            return ItemKind::IndexSegment;
        }
        // Essence (0d 01 03 …) and encrypted triplets are not metadata.
        if k[8..11] != [0x0d, 0x01, 0x03] {
            return ItemKind::HeaderSet;
        }
    }
    ItemKind::Other
}

/// A field of a partition pack (ST 377-1 §7.1 Table 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionField {
    MajorVersion,
    MinorVersion,
    KagSize,
    This,
    Previous,
    Footer,
    HeaderByteCount,
    IndexByteCount,
    IndexSid,
    BodyOffset,
    BodySid,
    /// Byte 15 of the Operational Pattern UL, its qualifier.
    OpQualifier,
}

impl PartitionField {
    /// Byte offset in the pack value and width.
    fn at(self) -> (usize, usize) {
        match self {
            Self::MajorVersion => (0, 2),
            Self::MinorVersion => (2, 2),
            Self::KagSize => (4, 4),
            Self::This => (8, 8),
            Self::Previous => (16, 8),
            Self::Footer => (24, 8),
            Self::HeaderByteCount => (32, 8),
            Self::IndexByteCount => (40, 8),
            Self::IndexSid => (48, 4),
            Self::BodyOffset => (52, 8),
            Self::BodySid => (60, 4),
            Self::OpQualifier => (78, 1),
        }
    }
}

/// How [`KlvFile::write`] treats lengths and offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consistency {
    /// Recompute lengths, partition offsets, byte counts and the RIP from
    /// the triplets, with the length fields as wide as the lies will write
    /// them; then apply the lies.
    Recompute,
    /// Write everything as read; apply only the lies. A lie that widens a
    /// length field moves what follows, and the offsets do not follow.
    Keep,
}

/// A change to a [`KlvFile`]. Item and partition numbers count from 0 in
/// the file as it is when the edit is applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    // Structural.
    Remove(usize),
    /// A copy of the item right after it.
    Duplicate(usize),
    /// Insert an item before item `at` (the end when `at` is the count).
    Insert {
        at: usize,
        item: KlvItem,
    },
    /// Move item `from` so that it ends up at position `to`.
    Move {
        from: usize,
        to: usize,
    },
    SetKey(usize, Ul),
    SetValue(usize, Vec<u8>),
    // Lies, applied after recomputation.
    /// The length field of the item says `length` (in 9 bytes when its
    /// own width cannot hold it).
    DeclaredLength(usize, u64),
    /// The true length, BER-encoded in `bytes` bytes in all (up to 128).
    LongBer(usize, u8),
    /// A partition pack field (of partition number `partition`) set to
    /// `value`.
    PartitionField {
        partition: usize,
        field: PartitionField,
        value: u64,
    },
    /// The byte offset of entry `entry` of the RIP.
    RipOffset {
        entry: usize,
        offset: u64,
    },
    /// The BodySID of entry `entry` of the RIP.
    RipBodySid {
        entry: usize,
        body_sid: u32,
    },
    /// Entry `entry` of the RIP left out (its length and Overall Length
    /// follow).
    RipRemove(usize),
    /// Entries `.0` and `.1` of the RIP swapped, each pair kept whole.
    RipSwap(usize, usize),
    /// The file cut after `len` bytes.
    Truncate(u64),
    /// The file cut in the middle of the value of item `n`.
    TruncateInItem(usize),
}

impl Edit {
    fn is_lie(&self) -> bool {
        matches!(
            self,
            Edit::DeclaredLength(..)
                | Edit::LongBer(..)
                | Edit::PartitionField { .. }
                | Edit::RipOffset { .. }
                | Edit::RipBodySid { .. }
                | Edit::RipRemove(_)
                | Edit::RipSwap(..)
                | Edit::Truncate(_)
                | Edit::TruncateInItem(_)
        )
    }
}

/// Why a file could not be read as KLV.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    NoHeaderPartition,
    BadLength { offset: u64 },
    PastEnd { offset: u64 },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::NoHeaderPartition => {
                f.write_str("no header partition pack in the first 64 KiB")
            }
            ParseError::BadLength { offset } => write!(f, "bad BER length at byte {offset}"),
            ParseError::PastEnd { offset } => {
                write!(f, "triplet at byte {offset} runs past the end of the file")
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// An MXF file as a list of KLV triplets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KlvFile {
    /// Bytes before the header partition pack.
    pub run_in: Vec<u8>,
    pub items: Vec<KlvItem>,
    /// Bytes after the last whole triplet (fewer than a key and length).
    pub trailing: Vec<u8>,
    lies: Vec<Edit>,
}

impl KlvFile {
    /// Read `bytes` as triplets. The header partition pack must start in
    /// the first 64 KiB (ST 377-1 §6.5); every triplet must be whole.
    pub fn parse(bytes: &[u8]) -> Result<KlvFile, ParseError> {
        let window = &bytes[..bytes.len().min(65536 + 16)];
        let start = window
            .windows(13)
            .position(|w| w == PARTITION_PREFIX && kind_of_at(bytes, w))
            .ok_or(ParseError::NoHeaderPartition)?;
        let mut items = Vec::new();
        let mut pos = start;
        while bytes.len() - pos >= 17 {
            let offset = pos as u64;
            let key = Ul(bytes[pos..pos + 16].try_into().expect("16 bytes"));
            let b = bytes[pos + 16];
            let (len, width) = if b < 0x80 {
                (b as u64, 1)
            } else {
                let n = (b & 0x7f) as usize;
                if n == 0 || n > 8 || pos + 17 + n > bytes.len() {
                    return Err(ParseError::BadLength { offset });
                }
                let len = bytes[pos + 17..pos + 17 + n]
                    .iter()
                    .fold(0u64, |a, x| (a << 8) | u64::from(*x));
                (len, 1 + n)
            };
            let vstart = pos + 16 + width;
            let vend = (vstart as u64)
                .checked_add(len)
                .filter(|e| *e <= bytes.len() as u64)
                .ok_or(ParseError::PastEnd { offset })? as usize;
            items.push(KlvItem {
                key,
                len_bytes: bytes[pos + 16..vstart].to_vec(),
                value: bytes[vstart..vend].to_vec(),
            });
            pos = vend;
        }
        Ok(KlvFile {
            run_in: bytes[..start].to_vec(),
            items,
            trailing: bytes[pos..].to_vec(),
            lies: Vec::new(),
        })
    }

    /// The byte offset of item `n` as the items are now (Run-In
    /// excluded: the offset partition packs and the RIP give).
    pub fn offset(&self, n: usize) -> u64 {
        self.items[..n].iter().map(KlvItem::encoded_len).sum()
    }

    /// The length of the file as the items are now.
    pub fn len(&self) -> u64 {
        self.run_in.len() as u64 + self.offset(self.items.len()) + self.trailing.len() as u64
    }

    /// Whether the file has no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The item numbers of the partition packs, in file order.
    pub fn partitions(&self) -> Vec<usize> {
        self.positions(|k| matches!(k, ItemKind::Partition(_)))
    }

    /// The item numbers of the items of kind `kind`.
    pub fn find_all(&self, kind: ItemKind) -> Vec<usize> {
        self.positions(|k| k == kind)
    }

    /// The first item of kind `kind`.
    pub fn find(&self, kind: ItemKind) -> Option<usize> {
        self.items.iter().position(|i| i.kind() == kind)
    }

    /// The first item of key `key`.
    pub fn find_key(&self, key: &Ul) -> Option<usize> {
        self.items.iter().position(|i| i.key == *key)
    }

    fn positions(&self, f: impl Fn(ItemKind) -> bool) -> Vec<usize> {
        (0..self.items.len())
            .filter(|i| f(self.items[*i].kind()))
            .collect()
    }

    /// Apply `e`: a structural edit at once, a lie when writing.
    /// Panics when an item number is out of range.
    pub fn edit(&mut self, e: Edit) -> &mut Self {
        if e.is_lie() {
            self.lies.push(e);
            return self;
        }
        match e {
            Edit::Remove(i) => {
                self.items.remove(i);
            }
            Edit::Duplicate(i) => {
                let copy = self.items[i].clone();
                self.items.insert(i + 1, copy);
            }
            Edit::Insert { at, item } => self.items.insert(at, item),
            Edit::Move { from, to } => {
                let item = self.items.remove(from);
                self.items.insert(to, item);
            }
            Edit::SetKey(i, k) => self.items[i].key = k,
            Edit::SetValue(i, v) => self.items[i].value = v,
            _ => unreachable!("lies are deferred"),
        }
        self
    }

    /// The file's bytes.
    pub fn write(&self, mode: Consistency) -> Vec<u8> {
        let mut items = self.items.clone();
        if mode == Consistency::Recompute {
            recompute(&mut items, &[]);
            // A length lie may widen the length field: recompute again
            // with the new widths, so that partition offsets, byte counts
            // and the RIP count the bytes the lie adds. Only the declared
            // value is then untrue.
            let widths: Vec<(usize, usize)> = self
                .lies
                .iter()
                .filter_map(|lie| lie_width(lie, &items))
                .collect();
            if widths.iter().any(|(i, w)| items[*i].len_bytes.len() != *w) {
                items = self.items.clone();
                recompute(&mut items, &widths);
            }
        }
        let mut cut: Option<u64> = None;
        for lie in &self.lies {
            match lie {
                Edit::DeclaredLength(i, n) => {
                    let width = lie_width(lie, &items).map_or(9, |(_, w)| w);
                    items[*i].len_bytes = ber(*n, BerLength::Fixed(width as u8));
                }
                Edit::LongBer(i, bytes) => {
                    let k = usize::from(*bytes).clamp(2, 128) - 1;
                    let n = items[*i].value.len() as u64;
                    let mut v = vec![0x80 | k as u8];
                    v.extend(std::iter::repeat_n(0u8, k.saturating_sub(8)));
                    v.extend_from_slice(&n.to_be_bytes()[8 - k.min(8)..]);
                    items[*i].len_bytes = v;
                }
                Edit::PartitionField {
                    partition,
                    field,
                    value,
                } => {
                    let at = partition_items(&items)[*partition];
                    put(&mut items[at].value, *field, *value);
                }
                Edit::RipOffset { entry, offset } => {
                    let at = items
                        .iter()
                        .rposition(|i| i.kind() == ItemKind::RandomIndexPack)
                        .expect("a Random Index Pack");
                    let p = 12 * entry + 4;
                    items[at].value[p..p + 8].copy_from_slice(&offset.to_be_bytes());
                }
                Edit::RipBodySid { entry, body_sid } => {
                    let at = items
                        .iter()
                        .rposition(|i| i.kind() == ItemKind::RandomIndexPack)
                        .expect("a Random Index Pack");
                    let p = 12 * entry;
                    items[at].value[p..p + 4].copy_from_slice(&body_sid.to_be_bytes());
                }
                Edit::RipRemove(entry) => {
                    let at = items
                        .iter()
                        .rposition(|i| i.kind() == ItemKind::RandomIndexPack)
                        .expect("a Random Index Pack");
                    let rip = &mut items[at];
                    let p = 12 * entry;
                    rip.value.drain(p..p + 12);
                    rip.recompute_len();
                    let total = rip.encoded_len() as u32;
                    let n = rip.value.len();
                    rip.value[n - 4..].copy_from_slice(&total.to_be_bytes());
                }
                Edit::RipSwap(a, b) => {
                    let at = items
                        .iter()
                        .rposition(|i| i.kind() == ItemKind::RandomIndexPack)
                        .expect("a Random Index Pack");
                    let v = &mut items[at].value;
                    let one: Vec<u8> = v[12 * a..12 * a + 12].to_vec();
                    let two: Vec<u8> = v[12 * b..12 * b + 12].to_vec();
                    v[12 * a..12 * a + 12].copy_from_slice(&two);
                    v[12 * b..12 * b + 12].copy_from_slice(&one);
                }
                Edit::Truncate(n) => cut = Some(cut.map_or(*n, |c| c.min(*n))),
                Edit::TruncateInItem(i) => {
                    let start = self.run_in.len() as u64
                        + items[..*i].iter().map(KlvItem::encoded_len).sum::<u64>();
                    let item = &items[*i];
                    let n = start + 16 + item.len_bytes.len() as u64 + item.value.len() as u64 / 2;
                    cut = Some(cut.map_or(n, |c| c.min(n)));
                }
                _ => unreachable!("structural edits are applied at once"),
            }
        }
        let mut out = self.run_in.clone();
        for i in &items {
            out.extend_from_slice(&i.key.0);
            out.extend_from_slice(&i.len_bytes);
            out.extend_from_slice(&i.value);
        }
        out.extend_from_slice(&self.trailing);
        if let Some(n) = cut {
            out.truncate(n as usize);
        }
        out
    }
}

/// An item named by what it is rather than by its number, for recipes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selector {
    Primer,
    /// The first KLV Fill item.
    Fill,
    /// The first set of this key.
    Set(Ul),
}

/// A recipe's KLV edit of a Track File, resolved against its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KlvOp {
    Remove(Selector),
    Duplicate(Selector),
    /// Move the first item right after the second.
    MoveAfter(Selector, Selector),
    /// A partition pack field; `None`: the last partition.
    Partition {
        partition: Option<usize>,
        field: PartitionField,
        value: u64,
    },
    /// The byte offset of entry `entry` of the RIP.
    RipOffset {
        entry: usize,
        offset: u64,
    },
    /// The BodySID of entry `entry` of the RIP.
    RipBodySid {
        entry: usize,
        body_sid: u32,
    },
    /// Entry `entry` of the RIP left out.
    RipRemove(usize),
    /// Two entries of the RIP swapped.
    RipSwap(usize, usize),
    /// The item of local tag `tag` left out of index table segment
    /// `segment` (from 0, in file order).
    IndexItemRemove {
        segment: usize,
        tag: u16,
    },
    /// The value of the item of local tag `tag` of index table segment
    /// `segment` (from 0, in file order): `bytes` written over it from
    /// byte `at`, or, when `whole`, the value replaced by `bytes`.
    IndexItemPatch {
        segment: usize,
        tag: u16,
        at: usize,
        bytes: Vec<u8>,
        whole: bool,
    },
    /// The length field of an item written in the BER long form of this
    /// many bytes in all.
    LongBer(Selector, u8),
    /// The key of a partition pack; `None`: the last partition.
    PartitionKey(Option<usize>, Ul),
    /// The length field of an item says `length`.
    DeclaredLength(Selector, u64),
    /// The length field of an item says `n` bytes more than its value
    /// holds.
    DeclaredLengthMore(Selector, u64),
    /// A change to the entry of local tag `tag` in every Primer Pack.
    PrimerEntry {
        tag: u16,
        change: PrimerChange,
    },
}

/// A change to one entry of a Primer Pack (ST 377-1 §9.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrimerChange {
    /// The entry left out; the sets keep using the tag.
    Remove,
    /// The entry listed a second time.
    Duplicate,
    /// The entry, and every item of the header metadata sets with that
    /// tag, given this tag instead.
    Retag(u16),
    /// The entry maps the tag to this UL.
    Ul(Ul),
    /// A second entry, of this tag, for the same UL.
    Alias(u16),
}

/// The entries of a Primer Pack value; `None` when it is not 8 bytes of
/// count and item length 18 followed by that many entries.
fn primer_entries(v: &[u8]) -> Option<Vec<(u16, [u8; 16])>> {
    let count = u32::from_be_bytes(v.get(..4)?.try_into().ok()?) as usize;
    if v.get(4..8)? != [0, 0, 0, 18] || v.len() != 8 + count.checked_mul(18)? {
        return None;
    }
    Some(
        v[8..]
            .as_chunks::<18>()
            .0
            .iter()
            .map(|e| {
                let mut ul = [0u8; 16];
                ul.copy_from_slice(&e[2..]);
                (u16::from_be_bytes([e[0], e[1]]), ul)
            })
            .collect(),
    )
}

fn primer_value(entries: &[(u16, [u8; 16])]) -> Vec<u8> {
    let mut v = (entries.len() as u32).to_be_bytes().to_vec();
    v.extend_from_slice(&18u32.to_be_bytes());
    for (tag, ul) in entries {
        v.extend_from_slice(&tag.to_be_bytes());
        v.extend_from_slice(ul);
    }
    v
}

/// A local set value (2-byte tags and lengths) with every item of tag
/// `from` given tag `to`.
fn retag(v: &[u8], from: u16, to: u16) -> Vec<u8> {
    let mut out = v.to_vec();
    let mut at = 0;
    while at + 4 <= out.len() {
        let len = usize::from(u16::from_be_bytes([out[at + 2], out[at + 3]]));
        if u16::from_be_bytes([out[at], out[at + 1]]) == from {
            out[at..at + 2].copy_from_slice(&to.to_be_bytes());
        }
        at += 4 + len;
    }
    out
}

impl KlvFile {
    fn select(&self, s: &Selector) -> Result<usize, String> {
        match s {
            Selector::Primer => self.find(ItemKind::Primer),
            Selector::Fill => self.find(ItemKind::Fill),
            Selector::Set(k) => self.find_key(k),
        }
        .ok_or_else(|| format!("KLV edit: the file has no item {s:?}"))
    }

    /// The item number of partition pack `n` (`None`: the last one).
    fn partition(&self, n: Option<usize>) -> Result<usize, String> {
        let parts = self.partitions();
        let n = match n {
            Some(n) => n,
            None => parts
                .len()
                .checked_sub(1)
                .ok_or("KLV edit: the file has no partition")?,
        };
        parts.get(n).copied().ok_or_else(|| {
            format!(
                "KLV edit: partition {n} of a file of {} partitions",
                parts.len()
            )
        })
    }

    /// That entry `entry` of the Random Index Pack is there.
    fn rip_entry(&self, entry: usize) -> Result<(), String> {
        let rip = self
            .items
            .iter()
            .rfind(|i| i.kind() == ItemKind::RandomIndexPack)
            .ok_or("KLV edit: the file has no Random Index Pack")?;
        let entries = rip.value.len().saturating_sub(4) / 12;
        if entry < entries {
            Ok(())
        } else {
            Err(format!(
                "KLV edit: entry {entry} of a Random Index Pack of {entries} entries"
            ))
        }
    }

    /// Apply a recipe's edit; an error names an item, partition or Random
    /// Index Pack entry the file does not have.
    pub fn apply(&mut self, op: &KlvOp) -> Result<&mut Self, String> {
        Ok(match op {
            KlvOp::Remove(s) => {
                let i = self.select(s)?;
                self.edit(Edit::Remove(i))
            }
            KlvOp::Duplicate(s) => {
                let i = self.select(s)?;
                self.edit(Edit::Duplicate(i))
            }
            KlvOp::MoveAfter(a, b) => {
                let (from, after) = (self.select(a)?, self.select(b)?);
                let to = if from < after { after } else { after + 1 };
                self.edit(Edit::Move { from, to })
            }
            KlvOp::Partition {
                partition,
                field,
                value,
            } => {
                self.partition(*partition)?;
                let n = partition.unwrap_or(self.partitions().len() - 1);
                self.edit(Edit::PartitionField {
                    partition: n,
                    field: *field,
                    value: *value,
                })
            }
            KlvOp::RipOffset { entry, offset } => {
                self.rip_entry(*entry)?;
                self.edit(Edit::RipOffset {
                    entry: *entry,
                    offset: *offset,
                })
            }
            KlvOp::RipBodySid { entry, body_sid } => {
                self.rip_entry(*entry)?;
                self.edit(Edit::RipBodySid {
                    entry: *entry,
                    body_sid: *body_sid,
                })
            }
            KlvOp::RipRemove(entry) => {
                self.rip_entry(*entry)?;
                self.edit(Edit::RipRemove(*entry))
            }
            KlvOp::RipSwap(a, b) => {
                self.rip_entry(*a)?;
                self.rip_entry(*b)?;
                self.edit(Edit::RipSwap(*a, *b))
            }
            KlvOp::IndexItemRemove { segment, tag } => {
                let i = (0..self.items.len())
                    .filter(|i| self.items[*i].kind() == ItemKind::IndexSegment)
                    .nth(*segment)
                    .ok_or_else(|| {
                        format!("KLV edit: the file has no index table segment {segment}")
                    })?;
                let v = &self.items[i].value;
                let mut out = Vec::with_capacity(v.len());
                let mut at = 0;
                let mut found = false;
                while at + 4 <= v.len() {
                    let len = usize::from(u16::from_be_bytes([v[at + 2], v[at + 3]]));
                    let end = (at + 4 + len).min(v.len());
                    if u16::from_be_bytes([v[at], v[at + 1]]) == *tag {
                        found = true;
                    } else {
                        out.extend_from_slice(&v[at..end]);
                    }
                    at = end;
                }
                if !found {
                    return Err(format!(
                        "KLV edit: index table segment {segment} has no item {tag:04x}"
                    ));
                }
                self.edit(Edit::SetValue(i, out))
            }
            KlvOp::IndexItemPatch {
                segment,
                tag,
                at: from,
                bytes,
                whole,
            } => {
                let i = (0..self.items.len())
                    .filter(|i| self.items[*i].kind() == ItemKind::IndexSegment)
                    .nth(*segment)
                    .ok_or_else(|| {
                        format!("KLV edit: the file has no index table segment {segment}")
                    })?;
                let v = &self.items[i].value;
                let mut out = Vec::with_capacity(v.len() + bytes.len());
                let mut at = 0;
                let mut found = false;
                while at + 4 <= v.len() {
                    let len = usize::from(u16::from_be_bytes([v[at + 2], v[at + 3]]));
                    let end = (at + 4 + len).min(v.len());
                    if u16::from_be_bytes([v[at], v[at + 1]]) == *tag && !found {
                        found = true;
                        let mut value = v[at + 4..end].to_vec();
                        if *whole {
                            value = bytes.clone();
                        } else if from + bytes.len() <= value.len() {
                            value[*from..from + bytes.len()].copy_from_slice(bytes);
                        } else {
                            return Err(format!(
                                "KLV edit: item {tag:04x} of index table segment {segment} has {} bytes",
                                value.len()
                            ));
                        }
                        let n = u16::try_from(value.len())
                            .map_err(|_| "KLV edit: an index item over 65535 bytes".to_string())?;
                        out.extend_from_slice(&v[at..at + 2]);
                        out.extend_from_slice(&n.to_be_bytes());
                        out.extend_from_slice(&value);
                    } else {
                        out.extend_from_slice(&v[at..end]);
                    }
                    at = end;
                }
                if !found {
                    return Err(format!(
                        "KLV edit: index table segment {segment} has no item {tag:04x}"
                    ));
                }
                self.edit(Edit::SetValue(i, out))
            }
            KlvOp::LongBer(s, n) => {
                let i = self.select(s)?;
                self.edit(Edit::LongBer(i, *n))
            }
            KlvOp::PartitionKey(partition, key) => {
                let i = self.partition(*partition)?;
                self.edit(Edit::SetKey(i, *key))
            }
            KlvOp::DeclaredLength(s, length) => {
                let i = self.select(s)?;
                self.edit(Edit::DeclaredLength(i, *length))
            }
            KlvOp::DeclaredLengthMore(s, n) => {
                let i = self.select(s)?;
                let length = (self.items[i].value.len() as u64).saturating_add(*n);
                self.edit(Edit::DeclaredLength(i, length))
            }
            KlvOp::PrimerEntry { tag, change } => {
                let primers = self.find_all(ItemKind::Primer);
                let mut found = false;
                for i in primers {
                    let Some(mut entries) = primer_entries(&self.items[i].value) else {
                        continue;
                    };
                    let Some(at) = entries.iter().position(|(t, _)| t == tag) else {
                        continue;
                    };
                    found = true;
                    match change {
                        PrimerChange::Remove => {
                            entries.remove(at);
                        }
                        PrimerChange::Duplicate => entries.insert(at + 1, entries[at]),
                        PrimerChange::Retag(to) => entries[at].0 = *to,
                        PrimerChange::Ul(ul) => entries[at].1 = ul.0,
                        PrimerChange::Alias(to) => entries.push((*to, entries[at].1)),
                    }
                    self.edit(Edit::SetValue(i, primer_value(&entries)));
                }
                if !found {
                    return Err(format!(
                        "KLV edit: no Primer Pack lists local tag {tag:04x}"
                    ));
                }
                if let PrimerChange::Retag(to) = change {
                    for i in self.find_all(ItemKind::HeaderSet) {
                        let v = retag(&self.items[i].value, *tag, *to);
                        if v != self.items[i].value {
                            self.edit(Edit::SetValue(i, v));
                        }
                    }
                }
                self
            }
        })
    }
}

/// `bytes` with `ops` applied, lengths and offsets recomputed (then the
/// partition field lies); an error when an op names an item, partition or
/// Random Index Pack entry the file does not have.
pub fn try_apply_ops(bytes: &[u8], ops: &[KlvOp]) -> Result<Vec<u8>, String> {
    let mut f = KlvFile::parse(bytes).map_err(|e| format!("KLV edit: {e}"))?;
    for op in ops {
        f.apply(op)?;
    }
    Ok(f.write(Consistency::Recompute))
}

/// [`try_apply_ops`] on bytes the builder wrote, with ops a recipe was
/// checked with when it was applied (see `recipe::apply`).
pub fn apply_ops(bytes: &[u8], ops: &[KlvOp]) -> Vec<u8> {
    try_apply_ops(bytes, ops).unwrap_or_else(|e| panic!("{e}"))
}

impl PartitionField {
    /// By its recipe name.
    pub fn from_name(s: &str) -> Option<Self> {
        Some(match s {
            "major_version" => Self::MajorVersion,
            "minor_version" => Self::MinorVersion,
            "op_qualifier" => Self::OpQualifier,
            "kag_size" => Self::KagSize,
            "this" => Self::This,
            "previous" => Self::Previous,
            "footer" => Self::Footer,
            "header_byte_count" => Self::HeaderByteCount,
            "index_byte_count" => Self::IndexByteCount,
            "index_sid" => Self::IndexSid,
            "body_offset" => Self::BodyOffset,
            "body_sid" => Self::BodySid,
            _ => return None,
        })
    }
}

/// Whether the 13 bytes at `w` (a window of `bytes`) start a header
/// partition pack key.
fn kind_of_at(bytes: &[u8], w: &[u8]) -> bool {
    let at = w.as_ptr() as usize - bytes.as_ptr() as usize;
    bytes.len() >= at + 16 && bytes[at + 13] == 0x02
}

fn partition_items(items: &[KlvItem]) -> Vec<usize> {
    (0..items.len())
        .filter(|i| matches!(items[*i].kind(), ItemKind::Partition(_)))
        .collect()
}

fn put(pack: &mut [u8], field: PartitionField, value: u64) {
    let (at, width) = field.at();
    if pack.len() < at + width {
        return;
    }
    pack[at..at + width].copy_from_slice(&value.to_be_bytes()[8 - width..]);
}

/// The width of the length field of the item a length lie names, as the
/// lie will write it: a [`Edit::DeclaredLength`] keeps the width when the
/// value fits in it (else 9 bytes), a [`Edit::LongBer`] has its own.
fn lie_width(lie: &Edit, items: &[KlvItem]) -> Option<(usize, usize)> {
    match lie {
        Edit::DeclaredLength(i, n) => {
            let width = items[*i].len_bytes.len();
            let fits = (2..=9).contains(&width) && (width == 9 || *n < 1u64 << (8 * (width - 1)));
            Some((*i, if fits { width } else { 9 }))
        }
        Edit::LongBer(i, bytes) => Some((*i, usize::from(*bytes).clamp(2, 128))),
        _ => None,
    }
}

/// Lengths, partition offsets and byte counts, and the RIP, from the
/// items; the length fields of `widths` (item, width) take that many bytes
/// (their bytes are written by the lie afterwards).
fn recompute(items: &mut [KlvItem], widths: &[(usize, usize)]) {
    for i in items.iter_mut() {
        i.recompute_len();
    }
    for &(i, w) in widths {
        items[i].len_bytes = vec![0; w];
    }
    let mut offsets = Vec::with_capacity(items.len());
    let mut pos = 0u64;
    for i in items.iter() {
        offsets.push(pos);
        pos += i.encoded_len();
    }
    let parts = partition_items(items);
    let footer = parts
        .iter()
        .find(|p| items[**p].kind() == ItemKind::Partition(PartitionKind::Footer))
        .map(|p| offsets[*p])
        .unwrap_or(0);
    let mut previous = 0;
    for (n, &p) in parts.iter().enumerate() {
        let end = parts.get(n + 1).copied().unwrap_or(items.len());
        // Fill counts with what it follows; fill straight after the pack
        // counts with neither.
        let (mut header, mut index) = (0u64, 0u64);
        let mut last = None;
        for i in &items[p + 1..end] {
            let k = match i.kind() {
                ItemKind::Fill => last,
                ItemKind::Primer | ItemKind::HeaderSet => Some(ItemKind::HeaderSet),
                ItemKind::IndexSegment => Some(ItemKind::IndexSegment),
                ItemKind::RandomIndexPack => None,
                _ => Some(ItemKind::Other),
            };
            match k {
                Some(ItemKind::HeaderSet) => header += i.encoded_len(),
                Some(ItemKind::IndexSegment) => index += i.encoded_len(),
                _ => {}
            }
            last = k;
        }
        let this = offsets[p];
        let v = &mut items[p].value;
        put(v, PartitionField::This, this);
        put(v, PartitionField::Previous, previous);
        put(v, PartitionField::Footer, footer);
        put(v, PartitionField::HeaderByteCount, header);
        put(v, PartitionField::IndexByteCount, index);
        previous = this;
    }
    if let Some(rip) = items
        .iter()
        .rposition(|i| i.kind() == ItemKind::RandomIndexPack)
    {
        let mut v = Vec::new();
        for &p in &parts {
            let sid = items[p].value.get(60..64).unwrap_or(&[0; 4]).to_vec();
            v.extend(sid);
            v.extend(offsets[p].to_be_bytes());
        }
        v.extend([0; 4]);
        items[rip].value = v;
        items[rip].recompute_len();
        if let Some(&(_, w)) = widths.iter().find(|(i, _)| *i == rip) {
            items[rip].len_bytes = vec![0; w];
        }
        let total = items[rip].encoded_len() as u32;
        let n = items[rip].value.len();
        items[rip].value[n - 4..].copy_from_slice(&total.to_be_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, App2E, Recipe};

    fn sample() -> Vec<u8> {
        crate::TrackFile::picture_j2k(App::App2E(App2E::V2020))
            .build()
            .bytes()
    }

    /// Parsing and writing again gives the same bytes, recomputed or not,
    /// for every Track File of every preset (KAG 512 and index placements
    /// included).
    #[test]
    fn round_trip_is_byte_exact() {
        for preset in [
            "app2e2020-base",
            "app2e2020-kag512",
            "app2e2020-idx-lead",
            "app2e2020-idx-footer",
            "app2e2020-idx-missing",
            "app2e2020-rip-missing",
            "app2e2020-header-open",
            "app2e2026-b12-ht-nott",
        ] {
            let imp = crate::Imp::from_recipe(&Recipe::preset(preset, 1).unwrap()).unwrap();
            for tf in &imp.track_files {
                let bytes = tf.bytes();
                let f = KlvFile::parse(&bytes).unwrap();
                assert_eq!(f.write(Consistency::Keep), bytes, "{preset} {}", tf.role);
                assert_eq!(
                    f.write(Consistency::Recompute),
                    bytes,
                    "{preset} {}",
                    tf.role
                );
            }
        }
    }

    #[test]
    fn structure_is_recognised() {
        let f = KlvFile::parse(&sample()).unwrap();
        let parts = f.partitions();
        assert!(parts.len() >= 3);
        assert_eq!(
            f.items[parts[0]].kind(),
            ItemKind::Partition(PartitionKind::Header)
        );
        assert_eq!(f.items[parts[0] + 1].kind(), ItemKind::Primer);
        assert!(f.find(ItemKind::IndexSegment).is_some());
        assert_eq!(f.items.last().unwrap().kind(), ItemKind::RandomIndexPack);
    }

    #[test]
    fn removing_a_set_keeps_the_file_consistent() {
        let bytes = sample();
        let mut f = KlvFile::parse(&bytes).unwrap();
        let set = f.find(ItemKind::HeaderSet).unwrap();
        let gone = f.items[set].encoded_len();
        f.edit(Edit::Remove(set));
        let out = f.write(Consistency::Recompute);
        assert_eq!(out.len() as u64, bytes.len() as u64 - gone);
        let g = KlvFile::parse(&out).unwrap();
        // Every partition pack says where it is, and the RIP agrees.
        let rip = &g.items[g.find(ItemKind::RandomIndexPack).unwrap()].value;
        let mut pos = 0u64;
        let mut n = 0;
        for i in &g.items {
            if matches!(i.kind(), ItemKind::Partition(_)) {
                assert_eq!(u64::from_be_bytes(i.value[8..16].try_into().unwrap()), pos);
                assert_eq!(
                    u64::from_be_bytes(rip[12 * n + 4..12 * n + 12].try_into().unwrap()),
                    pos
                );
                n += 1;
            }
            pos += i.encoded_len();
        }
        let h = &g.items[g.partitions()[0]].value;
        let before = &f.items[0].value;
        let count = |v: &[u8]| u64::from_be_bytes(v[32..40].try_into().unwrap());
        assert_eq!(count(h), count(before) - gone);
        // Kept as read, the old counts stay.
        assert_ne!(f.write(Consistency::Keep), out);
    }

    #[test]
    fn lies_say_what_they_were_asked() {
        let bytes = sample();
        let mut f = KlvFile::parse(&bytes).unwrap();
        let set = f.find(ItemKind::HeaderSet).unwrap();
        f.edit(Edit::DeclaredLength(set, (1 << 63) - 1));
        let out = f.write(Consistency::Recompute);
        assert!(KlvFile::parse(&out).is_err());

        let mut f = KlvFile::parse(&bytes).unwrap();
        f.edit(Edit::LongBer(set, 12));
        let out = f.write(Consistency::Recompute);
        assert_eq!(out.len(), bytes.len() + 12 - 4);
        // The wider length field is counted: the partitions and the RIP
        // are where they say (read back with a 9-byte field, the widest
        // the parser takes).
        let mut f = KlvFile::parse(&bytes).unwrap();
        f.edit(Edit::LongBer(set, 9));
        let out = f.write(Consistency::Recompute);
        let read = KlvFile::parse(&out).unwrap();
        assert_eq!(read.write(Consistency::Recompute), out);

        // A declared length that needs a wider field: the same, with only
        // the declared value untrue.
        let mut f = KlvFile::parse(&bytes).unwrap();
        let e = f.find(ItemKind::Other).unwrap();
        f.edit(Edit::DeclaredLength(e, 1 << 40));
        let lying = f.write(Consistency::Recompute);
        let mut f = KlvFile::parse(&bytes).unwrap();
        f.edit(Edit::LongBer(e, 9));
        let honest = f.write(Consistency::Recompute);
        assert_eq!(lying.len(), honest.len());
        let start = f.offset(e) as usize + 16;
        assert_eq!(lying[..start], honest[..start]);
        assert_eq!(lying[start + 9..], honest[start + 9..]);
        assert_eq!(lying[start..start + 9], ber(1 << 40, BerLength::Fixed(9)));

        let mut f = KlvFile::parse(&bytes).unwrap();
        f.edit(Edit::TruncateInItem(set));
        assert!(f.write(Consistency::Keep).len() < bytes.len());

        let mut f = KlvFile::parse(&bytes).unwrap();
        f.edit(Edit::PartitionField {
            partition: 1,
            field: PartitionField::Previous,
            value: 77,
        });
        let out = KlvFile::parse(&f.write(Consistency::Recompute)).unwrap();
        let p = &out.items[out.partitions()[1]].value;
        assert_eq!(u64::from_be_bytes(p[16..24].try_into().unwrap()), 77);
    }
}
