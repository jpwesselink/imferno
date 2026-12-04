//! The MXF file model of a Track File and its serialization: partition packs
//! (ST 377-1 §7), Primer Pack and header metadata (§9), index table segments
//! (§11), the essence container (ST 379) and the Random Index Pack (§12).
//!
//! [`TrackFileModel`] holds every choice the writer makes, so a test can
//! change one field (the KAG size, a partition status, an item of a set,
//! the index table) and write the file again: offsets, byte counts, the
//! index entries and the Random Index Pack are recomputed on each write.

use crate::klv::{fill, val, BerLength, Klv, LocalSet, Primer, Ul};
use crate::register::register;

/// Most Index Entries in one index table segment: 4096 entries of 11
/// bytes keep the Index Entry Array under the 65535 bytes of a local set
/// item.
pub const INDEX_ENTRIES_PER_SEGMENT: usize = 4096;

/// Partition status (ST 377-1 Table 5, key byte 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionStatus {
    OpenIncomplete,
    ClosedIncomplete,
    OpenComplete,
    ClosedComplete,
}

impl PartitionStatus {
    fn symbol(self) -> &'static str {
        match self {
            Self::OpenIncomplete => "OpenIncomplete",
            Self::ClosedIncomplete => "ClosedIncomplete",
            Self::OpenComplete => "OpenComplete",
            Self::ClosedComplete => "ClosedComplete",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Header,
    Body,
    /// A Generic Stream partition (ST 410): key byte 14 03h, byte 15 11h.
    GenericStream,
    Footer,
}

/// The key of the Generic Stream Data Element that carries a resource in
/// a Generic Stream partition (ST 410; the key ST 2131:2026-05 §7 and ST
/// 429-5 Ancillary Resource wrapping use).
pub const GENERIC_STREAM_DATA_ELEMENT: Ul = Ul([
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x0c, 0x0d, 0x01, 0x05, 0x09, 0x01, 0x00, 0x00, 0x00,
]);

/// The key of the first element of a Generic Container system item (ST
/// 379-2 §9.2.1 Table 2): item type 04h (SDTI-CP compatible system item),
/// system scheme 01h, element 01h (the first metadata element of the
/// item, the System Metadata Pack of the SDTI-CP compatible scheme).
pub const SYSTEM_METADATA_PACK: Ul = Ul([
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x04, 0x01, 0x01, 0x00,
]);

/// A resource in a Generic Stream partition of its own, such as an ACES
/// Target Frame (ST 2067-50:2018 §8.2.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericStream {
    pub body_sid: u32,
    pub data: Vec<u8>,
}

/// How the essence is wrapped in the Generic Container (ST 379-1 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrapping {
    /// One essence element per edit unit.
    Frame,
    /// One essence element holding all edit units.
    Clip,
}

/// The essence container of the file: one essence element key and the
/// element values (one per frame, or one for a clip).
#[derive(Debug, Clone)]
pub struct Essence {
    pub key: Ul,
    pub wrapping: Wrapping,
    pub elements: Vec<Vec<u8>>,
    /// BER length form of the essence elements.
    pub length: BerLength,
}

/// One entry of a VBR index table (ST 377-1 §11.2.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexEntry {
    pub temporal_offset: i8,
    pub key_frame_offset: i8,
    pub flags: u8,
    pub stream_offset: u64,
}

/// The index table of the essence.
#[derive(Debug, Clone, PartialEq)]
pub enum IndexTable {
    /// Constant bytes per edit unit (EditUnitByteCount), no entries.
    Cbr { edit_unit_byte_count: u32 },
    /// One entry per essence element, computed from the essence on write.
    /// `flags` is the Flags byte of each entry (80h: random access);
    /// `delta_entry` writes a DeltaEntryArray of one entry, otherwise it is
    /// empty (ST 429-5 §7.2).
    Vbr { flags: u8, delta_entry: bool },
    /// One entry per edit unit at the given stream offsets, with one delta
    /// entry: a clip-wrapped essence whose edit units are not elements of
    /// their own (IAB, one IA frame per edit unit: ST 2067-201 §5.4).
    VbrUnits { flags: u8, offsets: Vec<u64> },
}

/// Where the index table segments go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexPlacement {
    /// A body partition of its own after the essence partition
    /// (ST 2067-2 §5.1.4 "follow").
    FollowEssence,
    /// A body partition of its own before the essence partition.
    LeadEssence,
    /// In the footer partition.
    Footer,
    /// With the essence in several body partitions: every index table
    /// segment in one body partition, after the first essence partition.
    AfterFirstEssence,
}

/// A complete MXF Track File, before serialization.
#[derive(Debug, Clone)]
pub struct TrackFileModel {
    pub major_version: u16,
    pub minor_version: u16,
    pub kag_size: u32,
    pub operational_pattern: Ul,
    /// The EssenceContainers batch of every partition pack.
    pub essence_containers: Vec<Ul>,
    /// The header metadata sets, Preface first.
    pub header_metadata: Vec<LocalSet>,
    /// Bytes of KLV fill after the header metadata (ST 2067-5 §5.1.1
    /// item 14: at least 8 KiB on creation).
    pub header_fill: u64,
    pub header_status: PartitionStatus,
    pub body_status: PartitionStatus,
    pub footer_status: PartitionStatus,
    /// Write a copy of the header metadata in the footer partition.
    pub footer_header_metadata: bool,
    pub body_sid: u32,
    pub index_sid: u32,
    pub essence: Essence,
    /// `None` writes no index table.
    pub index: Option<IndexTable>,
    pub index_placement: IndexPlacement,
    /// Also write the index table segments in the footer partition (ST
    /// 429-5 §11.6 for timed text).
    pub footer_index_copy: bool,
    pub index_edit_rate: (i32, i32),
    /// InstanceID of the index table segment.
    pub index_instance_id: uuid::Uuid,
    pub footer: bool,
    pub random_index_pack: bool,
    /// Bytes before the header partition pack (ST 377-1 §6.5 Run-In).
    pub run_in: Vec<u8>,
    /// Generic Stream partitions, written after the essence and index
    /// partitions, before the footer.
    pub generic_streams: Vec<GenericStream>,
    /// The Cryptographic Key ID the essence is encrypted under (ST 429-6),
    /// for the KeyId of the CPL Resources that play it.
    pub key_id: Option<uuid::Uuid>,
    /// Body partitions the essence is written in (frame-wrapped essence
    /// with a VBR index following it: each partition of essence is
    /// followed by the index table of its edit units); 1: one.
    pub essence_partitions: usize,
    /// The edit units of each essence partition, in file order, in place
    /// of an even split into `essence_partitions` (frame-wrapped essence
    /// with a VBR index); empty: the even split.
    pub partition_units: Vec<usize>,
    /// (element, key): essence elements written with another key than
    /// `essence.key`, elements numbered from 0.
    pub element_keys: Vec<(usize, Ul)>,
    /// A Generic Container system item, one System Metadata Pack, in
    /// front of each essence element: each element a content package that
    /// starts with its system item (ST 379-2 §6.2), which the index
    /// entries point at.
    pub system_item: bool,
    /// The VBR index lists only the first n essence elements; `None`:
    /// all of them.
    pub index_units: Option<usize>,
    /// A second essence container (ST 2067-5 §5.1.4 forbids it) after the
    /// first: a body partition of a BodySID of its own holding a copy of
    /// the first n essence elements, followed by an index partition with
    /// their VBR index table (an IndexSID of its own, from edit unit 0);
    /// 0: none.
    pub second_container: usize,
}

/// Where each partition of a written file is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layout {
    /// (BodySID, offset) of each partition pack, in file order.
    pub partitions: Vec<(u32, u64)>,
    pub footer_offset: Option<u64>,
    pub header_byte_count: u64,
    pub index_byte_count: u64,
}

struct PackFields {
    kind: Kind,
    status: PartitionStatus,
    this: u64,
    previous: u64,
    footer: u64,
    header_byte_count: u64,
    index_byte_count: u64,
    index_sid: u32,
    body_offset: u64,
    body_sid: u32,
}

/// One partition before offsets are known.
#[derive(Clone)]
struct Part {
    kind: Kind,
    status: PartitionStatus,
    /// Header metadata bytes (primer, sets, fill).
    header: Vec<u8>,
    index: Vec<u8>,
    essence: Vec<u8>,
    index_sid: u32,
    body_sid: u32,
}

impl TrackFileModel {
    /// The local set at `index` of the header metadata whose key is that of
    /// the group `symbol`, for tweaking an item.
    pub fn set_mut(&mut self, symbol: &str) -> Option<&mut LocalSet> {
        let key = register().set_key(symbol);
        self.header_metadata.iter_mut().find(|s| s.key == key)
    }

    pub fn sets(&self, symbol: &str) -> impl Iterator<Item = &LocalSet> {
        let key = register().set_key(symbol);
        self.header_metadata.iter().filter(move |s| s.key == key)
    }

    /// Set `element` (register symbol) on every set of the group `symbol`.
    pub fn set_item(&mut self, symbol: &str, element: &str, value: Vec<u8>) {
        let key = register().set_key(symbol);
        let ul = register().element(element);
        let mut found = false;
        for s in self.header_metadata.iter_mut().filter(|s| s.key == key) {
            s.set(ul, value.clone());
            found = true;
        }
        assert!(found, "no {symbol} set in the header metadata");
    }

    fn pack(&self, f: &PackFields) -> Klv {
        let reg = register();
        let key = match f.kind {
            Kind::Header => reg.pack_key(&format!("HeaderPartition{}", f.status.symbol())),
            Kind::Body => reg.pack_key(&format!("BodyPartition{}", f.status.symbol())),
            Kind::GenericStream => reg.pack_key("GenericStreamPartition"),
            Kind::Footer => reg.pack_key(&format!("FooterPartition{}", f.status.symbol())),
        };
        let mut v = Vec::with_capacity(88 + 16 * self.essence_containers.len());
        v.extend(val::u16(self.major_version));
        v.extend(val::u16(self.minor_version));
        v.extend(val::u32(self.kag_size));
        v.extend(val::u64(f.this));
        v.extend(val::u64(f.previous));
        v.extend(val::u64(f.footer));
        v.extend(val::u64(f.header_byte_count));
        v.extend(val::u64(f.index_byte_count));
        v.extend(val::u32(f.index_sid));
        v.extend(val::u64(f.body_offset));
        v.extend(val::u32(f.body_sid));
        v.extend(val::ul(self.operational_pattern));
        v.extend(val::ul_batch(&self.essence_containers));
        Klv::new(key, v)
    }

    /// Fill that brings `pos` to a multiple of the KAG (nothing for KAG 1).
    fn align(&self, pos: u64) -> Vec<u8> {
        let kag = u64::from(self.kag_size.max(1));
        if kag <= 1 {
            return Vec::new();
        }
        let mut pad = (kag - pos % kag) % kag;
        if pad == 0 {
            return Vec::new();
        }
        while pad < 20 {
            pad += kag;
        }
        fill(register().element("FillerData"), pad).encode()
    }

    /// The header metadata of a partition: Primer Pack, sets, fill.
    fn header_metadata_bytes(&self, fill_bytes: u64) -> Vec<u8> {
        let reg = register();
        let primer = Primer::for_sets(&self.header_metadata);
        let mut out = primer.encode(reg.pack_key("PrimerPack")).encode();
        for s in &self.header_metadata {
            s.encode(&primer).encode_into(&mut out);
        }
        if fill_bytes > 0 {
            fill(reg.element("FillerData"), fill_bytes.max(20)).encode_into(&mut out);
        }
        out
    }

    /// The essence container stream and the stream offset of each element.
    fn essence_bytes(&self) -> (Vec<u8>, Vec<u64>) {
        let mut out = Vec::new();
        let mut offsets = Vec::new();
        for (i, e) in self.essence.elements.iter().enumerate() {
            offsets.push(out.len() as u64);
            if self.system_item {
                // A System Metadata Pack of 57 bytes, all zero but its
                // Continuity Count (bytes 5 and 6), the number of the
                // content package.
                let mut pack = vec![0u8; 57];
                pack[5..7].copy_from_slice(&(i as u16).to_be_bytes());
                Klv::new(SYSTEM_METADATA_PACK, pack).encode_into(&mut out);
            }
            let key = self
                .element_keys
                .iter()
                .rev()
                .find(|(k, _)| *k == i)
                .map_or(self.essence.key, |(_, key)| *key);
            Klv {
                key,
                length: self.essence.length,
                value: e.clone(),
            }
            .encode_into(&mut out);
        }
        (out, offsets)
    }

    /// Number of edit units of the essence: frames for frame wrapping, or
    /// the clip length over the CBR edit unit size.
    pub fn duration(&self) -> u64 {
        match (self.essence.wrapping, &self.index) {
            (
                Wrapping::Clip,
                Some(IndexTable::Cbr {
                    edit_unit_byte_count,
                }),
            ) => {
                let bytes: usize = self.essence.elements.iter().map(Vec::len).sum();
                bytes as u64 / u64::from((*edit_unit_byte_count).max(1))
            }
            (_, Some(IndexTable::VbrUnits { offsets, .. })) => offsets.len() as u64,
            _ => self.essence.elements.len() as u64,
        }
    }

    /// The index table segments. A VBR index is split into segments of at
    /// most [`INDEX_ENTRIES_PER_SEGMENT`] entries (the Index Entry Array is
    /// a local set item, whose length is two bytes), each with its own
    /// InstanceID, IndexStartPosition and IndexDuration (ST 377-1 §11.2).
    fn index_bytes(&self, offsets: &[u64]) -> Vec<u8> {
        self.index_bytes_from(offsets, 0, 0)
    }

    /// [`Self::index_bytes`] of the edit units from `start_unit` on, whose
    /// stream offsets are `offsets`, the first segment numbered
    /// `first_segment` (for its InstanceID).
    fn index_bytes_from(&self, offsets: &[u64], start_unit: u64, first_segment: usize) -> Vec<u8> {
        self.stream_index_bytes(offsets, start_unit, first_segment, None)
    }

    /// The index table segments of the edit units from `start_unit` on of
    /// an essence indexed per edit unit ([`IndexTable::VbrUnits`]), at the
    /// stream offsets `units` (a part of its offsets).
    fn unit_index_bytes(&self, units: &[u64], start_unit: u64, first_segment: usize) -> Vec<u8> {
        let Some(IndexTable::VbrUnits { flags, .. }) = &self.index else {
            return Vec::new();
        };
        let part = Self {
            index: Some(IndexTable::VbrUnits {
                flags: *flags,
                offsets: units.to_vec(),
            }),
            essence: Essence {
                elements: Vec::new(),
                ..self.essence.clone()
            },
            header_metadata: Vec::new(),
            ..self.clone()
        };
        part.stream_index_bytes(&[], start_unit, first_segment, None)
    }

    /// The (BodySID, IndexSID) of the second essence container: the first
    /// stream IDs above those the file uses.
    fn second_sids(&self) -> (u32, u32) {
        let top = self
            .generic_streams
            .iter()
            .map(|g| g.body_sid)
            .chain([self.body_sid, self.index_sid])
            .max()
            .unwrap_or(0);
        (top + 1, top + 2)
    }

    /// [`Self::index_bytes_from`], of the second essence container when
    /// `second` gives its (BodySID, IndexSID).
    fn stream_index_bytes(
        &self,
        offsets: &[u64],
        start_unit: u64,
        first_segment: usize,
        second: Option<(u32, u32)>,
    ) -> Vec<u8> {
        let Some(index) = &self.index else {
            return Vec::new();
        };
        let (body_sid, index_sid) = second.unwrap_or((self.body_sid, self.index_sid));
        let reg = register();
        let e = |s: &str| reg.element(s);
        let segment = |k: usize, start: u64, duration: u64| {
            let instance = if second.is_some() {
                crate::derived_uuid(
                    k as u64,
                    &format!("{}/second/segment", self.index_instance_id),
                )
            } else if k == 0 {
                self.index_instance_id
            } else {
                crate::derived_uuid(k as u64, &format!("{}/segment", self.index_instance_id))
            };
            LocalSet::new(reg.set_key("IndexTableSegment"))
                .with(e("InstanceID"), val::uuid(instance))
                .with(
                    e("IndexEditRate"),
                    val::rational(self.index_edit_rate.0, self.index_edit_rate.1),
                )
                .with(e("IndexStartPosition"), val::i64(start as i64))
                .with(e("IndexDuration"), val::i64(duration as i64))
        };
        let mut segments = Vec::new();
        match index {
            IndexTable::Cbr {
                edit_unit_byte_count,
            } => {
                let mut seg = segment(0, 0, self.duration());
                seg.set(e("EditUnitByteCount"), val::u32(*edit_unit_byte_count));
                seg.set(e("IndexStreamID"), val::u32(index_sid));
                seg.set(e("EssenceStreamID"), val::u32(body_sid));
                segments.push(seg);
            }
            IndexTable::Vbr { .. } | IndexTable::VbrUnits { .. } => {
                // A clip-wrapped essence (timed text) has one entry, for its
                // single element: IndexDuration 1 (ST 429-5 §7.2 asks for one
                // entry and gives no IndexDuration).
                let (flags, delta_entry, offsets) = match index {
                    IndexTable::VbrUnits { flags, offsets } => (flags, &true, offsets.as_slice()),
                    IndexTable::Vbr { flags, delta_entry } => (flags, delta_entry, offsets),
                    IndexTable::Cbr { .. } => unreachable!("matched above"),
                };
                for (k, chunk) in offsets.chunks(INDEX_ENTRIES_PER_SEGMENT).enumerate() {
                    let start = start_unit + (k * INDEX_ENTRIES_PER_SEGMENT) as u64;
                    let mut seg = segment(first_segment + k, start, chunk.len() as u64);
                    seg.set(e("EditUnitByteCount"), val::u32(0));
                    seg.set(e("IndexStreamID"), val::u32(index_sid));
                    seg.set(e("EssenceStreamID"), val::u32(body_sid));
                    seg.set(e("SliceCount"), val::u8(0));
                    seg.set(e("PositionTableCount"), val::u8(0));
                    // One delta entry: the single essence element of each unit.
                    let mut delta = val::u32(u32::from(*delta_entry));
                    delta.extend(val::u32(6));
                    if *delta_entry {
                        delta.extend([0u8, 0u8]);
                        delta.extend(val::u32(0));
                    }
                    seg.set(e("DeltaEntryArray"), delta);
                    let mut entries = val::u32(chunk.len() as u32);
                    entries.extend(val::u32(11));
                    for off in chunk {
                        entries.extend([0u8, 0u8, *flags]);
                        entries.extend(val::u64(*off));
                    }
                    seg.set(e("IndexEntryArray"), entries);
                    segments.push(seg);
                }
            }
        }
        let mut out = Vec::new();
        for seg in &segments {
            let primer = Primer::for_sets([seg]);
            seg.encode(&primer).encode_into(&mut out);
        }
        out
    }

    /// Split a clip-wrapped essence of one element that is indexed per edit
    /// unit ([`IndexTable::VbrUnits`], IAB) into `n` elements, one in each
    /// of `n` body partitions, each followed by the index of its edit units
    /// (ST 2067-201:2026 §5.7.2 has the essence container start with a key
    /// and length in each partition). The edit units are split evenly. The
    /// stream offsets count the bytes of the elements before; within an
    /// element, they count its key and length when the index counted those
    /// of the one element.
    pub fn split_clip(&mut self, n: usize) -> Result<(), String> {
        let length = self.essence.length;
        let one = match (&self.essence.wrapping, &self.essence.elements[..]) {
            (Wrapping::Clip, [one]) => one.clone(),
            _ => {
                return Err("essence_partitions: needs clip-wrapped essence of one element".into())
            }
        };
        let Some(IndexTable::VbrUnits { offsets, .. }) = &mut self.index else {
            return Err("essence_partitions: needs an index of every edit unit".into());
        };
        if n < 2 || n > offsets.len() {
            return Err(format!(
                "essence_partitions: {n} partitions for {} edit units",
                offsets.len()
            ));
        }
        let kl = |len: usize| 16 + crate::klv::ber(len as u64, length).len() as u64;
        let with_kl = offsets[0] == kl(one.len());
        let base = offsets[0];
        let rel: Vec<usize> = offsets.iter().map(|o| (o - base) as usize).collect();
        let per = rel.len().div_ceil(n);
        let units: Vec<usize> = rel.chunks(per).map(<[usize]>::len).collect();
        let mut elements = Vec::new();
        let mut new_offsets = Vec::new();
        let mut stream = 0u64;
        let mut first = 0;
        for u in &units {
            let from = rel[first];
            let to = rel.get(first + u).copied().unwrap_or(one.len());
            let element = one[from..to].to_vec();
            let own = if with_kl { kl(element.len()) } else { 0 };
            new_offsets.extend(
                rel[first..first + u]
                    .iter()
                    .map(|r| stream + own + (r - from) as u64),
            );
            stream += kl(element.len()) + element.len() as u64;
            elements.push(element);
            first += u;
        }
        *offsets = new_offsets;
        self.essence.elements = elements;
        self.essence_partitions = units.len();
        self.partition_units = units;
        Ok(())
    }

    /// The edit units of each essence partition when the essence is
    /// written in more than one (`essence_partitions`, the edit units given,
    /// or the index after the first), `None` when it is written in one. An
    /// error when a split is asked for that cannot be written: fewer than
    /// two partitions, units that do not add up to the essence elements,
    /// or essence that is not frame-wrapped with a VBR index of every
    /// element (whose segments follow each partition).
    pub fn partition_split(&self) -> Result<Option<Vec<usize>>, String> {
        let elements = self.essence.elements.len();
        let asked = !self.partition_units.is_empty()
            || self.essence_partitions > 1
            || self.index_placement == IndexPlacement::AfterFirstEssence;
        if !asked {
            return Ok(None);
        }
        // A clip-wrapped essence split by `split_clip`: one element per
        // partition, the edit units of each given.
        if let (Wrapping::Clip, Some(IndexTable::VbrUnits { offsets, .. })) =
            (self.essence.wrapping, &self.index)
        {
            let units = &self.partition_units;
            if units.len() < 2
                || units.len() != elements
                || units.iter().sum::<usize>() != offsets.len()
                || self.index_placement != IndexPlacement::FollowEssence
            {
                return Err(
                    "essence_partitions: a clip-wrapped essence is split into one element per partition, each followed by its index"
                        .to_string(),
                );
            }
            return Ok(Some(units.clone()));
        }
        let units: Vec<usize> = if self.partition_units.is_empty() {
            let split = self.essence_partitions.min(elements).max(1);
            let per = elements.div_ceil(split).max(1);
            (0..elements)
                .collect::<Vec<_>>()
                .chunks(per)
                .map(<[usize]>::len)
                .collect()
        } else {
            self.partition_units.clone()
        };
        if units.len() < 2 {
            return Err(format!(
                "essence_partitions: {elements} essence element(s) are not written in more than one partition"
            ));
        }
        if units.iter().sum::<usize>() != elements || units.contains(&0) {
            return Err(format!(
                "essence_partitions: partitions of {units:?} edit units, the essence has {elements} elements"
            ));
        }
        if self.essence.wrapping != Wrapping::Frame
            || !matches!(self.index, Some(IndexTable::Vbr { .. }))
            || self.index_units.is_some()
        {
            return Err(
                "essence_partitions: needs frame-wrapped essence with a VBR index of every element"
                    .to_string(),
            );
        }
        Ok(Some(units))
    }

    /// Serialize the file; also returns where its partitions are.
    pub fn write_with_layout(&self) -> (Vec<u8>, Layout) {
        let (essence, offsets) = self.essence_bytes();
        let indexed = &offsets[..self.index_units.unwrap_or(offsets.len()).min(offsets.len())];
        let index = self.index_bytes(indexed);
        let header = self.header_metadata_bytes(self.header_fill);

        let mut parts = vec![Part {
            kind: Kind::Header,
            status: self.header_status,
            header,
            index: Vec::new(),
            essence: Vec::new(),
            index_sid: 0,
            body_sid: 0,
        }];
        let essence_part = Part {
            kind: Kind::Body,
            status: self.body_status,
            header: Vec::new(),
            index: Vec::new(),
            essence,
            index_sid: 0,
            body_sid: self.body_sid,
        };
        let index_part = |index: Vec<u8>| Part {
            kind: Kind::Body,
            status: self.body_status,
            header: Vec::new(),
            index,
            essence: Vec::new(),
            index_sid: self.index_sid,
            body_sid: 0,
        };
        let mut footer_index = Vec::new();
        // The essence of the second essence container: a copy of the first
        // edit units.
        let second = (self.second_container > 0).then(|| {
            let to = offsets
                .get(self.second_container)
                .map_or(essence_part.essence.len(), |o| *o as usize);
            essence_part.essence[..to].to_vec()
        });
        let (units, split_ok) = match self.partition_split() {
            Ok(Some(units)) => (units, true),
            Ok(None) => (Vec::new(), false),
            Err(e) => panic!("{e}"),
        };
        match self.index_placement {
            // Frame-wrapped essence in several partitions, each followed by
            // its index, or all index table segments after the first.
            IndexPlacement::FollowEssence | IndexPlacement::AfterFirstEssence if split_ok => {
                let after_first = self.index_placement == IndexPlacement::AfterFirstEssence;
                // The number of the next index table segment.
                let mut segment = 0;
                let mut first = 0;
                // A clip-wrapped essence: element k in partition k, indexed
                // per edit unit.
                let clip_units = match (&self.essence.wrapping, &self.index) {
                    (Wrapping::Clip, Some(IndexTable::VbrUnits { offsets, .. })) => Some(offsets),
                    _ => None,
                };
                for (k, n) in units.iter().enumerate() {
                    if let Some(all) = clip_units {
                        let from = offsets[k] as usize;
                        let to = offsets
                            .get(k + 1)
                            .map_or(essence_part.essence.len(), |o| *o as usize);
                        parts.push(Part {
                            essence: essence_part.essence[from..to].to_vec(),
                            ..essence_part.clone()
                        });
                        parts.push(index_part(self.unit_index_bytes(
                            &all[first..first + n],
                            first as u64,
                            segment,
                        )));
                        segment += n.div_ceil(INDEX_ENTRIES_PER_SEGMENT);
                        first += n;
                        continue;
                    }
                    let units = &offsets[first..first + n];
                    let from = units[0] as usize;
                    let to = offsets
                        .get(first + n)
                        .map_or(essence_part.essence.len(), |o| *o as usize);
                    parts.push(Part {
                        essence: essence_part.essence[from..to].to_vec(),
                        ..essence_part.clone()
                    });
                    if !after_first {
                        parts.push(index_part(self.index_bytes_from(
                            units,
                            first as u64,
                            segment,
                        )));
                        segment += units.len().div_ceil(INDEX_ENTRIES_PER_SEGMENT);
                    } else if k == 0 {
                        parts.push(index_part(index.clone()));
                    }
                    first += n;
                }
            }
            _ if index.is_empty() => parts.push(essence_part),
            IndexPlacement::FollowEssence | IndexPlacement::AfterFirstEssence => {
                parts.push(essence_part);
                parts.push(index_part(index.clone()));
            }
            IndexPlacement::LeadEssence => {
                parts.push(index_part(index.clone()));
                parts.push(essence_part);
            }
            IndexPlacement::Footer => {
                parts.push(essence_part);
                footer_index = index.clone();
            }
        }
        if self.footer_index_copy && footer_index.is_empty() {
            footer_index = index;
        }
        if let Some(essence) = second {
            let n = self.second_container.min(offsets.len());
            let (body_sid, index_sid) = self.second_sids();
            parts.push(Part {
                kind: Kind::Body,
                status: self.body_status,
                header: Vec::new(),
                index: Vec::new(),
                essence,
                index_sid: 0,
                body_sid,
            });
            parts.push(Part {
                index_sid,
                ..index_part(self.stream_index_bytes(
                    &offsets[..n],
                    0,
                    0,
                    Some((body_sid, index_sid)),
                ))
            });
        }
        for g in &self.generic_streams {
            parts.push(Part {
                kind: Kind::GenericStream,
                status: self.body_status,
                header: Vec::new(),
                index: Vec::new(),
                essence: Klv::new(GENERIC_STREAM_DATA_ELEMENT, g.data.clone()).encode(),
                index_sid: 0,
                body_sid: g.body_sid,
            });
        }
        if self.footer {
            let header = if self.footer_header_metadata {
                self.header_metadata_bytes(0)
            } else {
                Vec::new()
            };
            let index_sid = if footer_index.is_empty() {
                0
            } else {
                self.index_sid
            };
            parts.push(Part {
                kind: Kind::Footer,
                status: self.footer_status,
                header,
                index: footer_index,
                essence: Vec::new(),
                index_sid,
                body_sid: 0,
            });
        }

        // Pass 1: offsets (pack sizes do not depend on the offsets).
        let pack_len = 16 + 4 + 88 + 16 * self.essence_containers.len() as u64;
        let mut pos = self.run_in.len() as u64;
        let mut starts = Vec::new();
        for p in &parts {
            starts.push(pos);
            pos += pack_len;
            for chunk in [&p.header, &p.index, &p.essence] {
                if !chunk.is_empty() {
                    pos += self.align(pos).len() as u64;
                    pos += chunk.len() as u64;
                }
            }
            pos += self.align(pos).len() as u64;
        }
        let footer_at = parts
            .iter()
            .zip(&starts)
            .find(|(p, _)| p.kind == Kind::Footer)
            .map(|(_, s)| *s - self.run_in.len() as u64);

        // Pass 2: bytes.
        let mut out = self.run_in.clone();
        let base = self.run_in.len() as u64;
        let mut layout = Layout {
            footer_offset: footer_at,
            ..Layout::default()
        };
        let mut previous = 0u64;
        // The stream offset of each essence container, by BodySID.
        let mut stream_offsets: Vec<(u32, u64)> = Vec::new();
        for (p, start) in parts.iter().zip(&starts) {
            let this = start - base;
            let mut body = Vec::new();
            let mut cursor = start + pack_len;
            let mut header_count = 0;
            let mut index_count = 0;
            // The header and index byte counts include the KLV Fill that
            // follows them to the next KAG boundary (ST 377-1 §7.1: "including
            // any trailing KLV Fill item").
            let mut last: Option<usize> = None;
            for (chunk, which) in [(&p.header, 0), (&p.index, 1), (&p.essence, 2)] {
                if chunk.is_empty() {
                    continue;
                }
                let pad = self.align(cursor);
                cursor += pad.len() as u64;
                match last {
                    Some(0) => header_count += pad.len() as u64,
                    Some(1) => index_count += pad.len() as u64,
                    _ => {}
                }
                cursor += chunk.len() as u64;
                body.extend(pad);
                body.extend_from_slice(chunk);
                match which {
                    0 => header_count = chunk.len() as u64,
                    1 => index_count = chunk.len() as u64,
                    _ => {}
                }
                last = Some(which);
            }
            let pad = self.align(cursor);
            match last {
                Some(0) => header_count += pad.len() as u64,
                Some(1) => index_count += pad.len() as u64,
                _ => {}
            }
            body.extend(pad);
            let fields = PackFields {
                kind: p.kind,
                status: p.status,
                this,
                previous,
                footer: footer_at.unwrap_or(0),
                header_byte_count: header_count,
                index_byte_count: index_count,
                index_sid: p.index_sid,
                body_offset: if p.body_sid != 0 && p.kind != Kind::GenericStream {
                    stream_offsets
                        .iter()
                        .find(|(sid, _)| *sid == p.body_sid)
                        .map_or(0, |(_, o)| *o)
                } else {
                    0
                },
                body_sid: p.body_sid,
            };
            if p.kind == Kind::Header {
                layout.header_byte_count = header_count;
            }
            layout.index_byte_count += index_count;
            let pack = self.pack(&fields);
            debug_assert_eq!(pack.encoded_len(), pack_len);
            pack.encode_into(&mut out);
            out.extend(body);
            layout.partitions.push((p.body_sid, this));
            if p.kind != Kind::GenericStream && !p.essence.is_empty() {
                match stream_offsets
                    .iter_mut()
                    .find(|(sid, _)| *sid == p.body_sid)
                {
                    Some((_, o)) => *o += p.essence.len() as u64,
                    None => stream_offsets.push((p.body_sid, p.essence.len() as u64)),
                }
            }
            previous = this;
        }

        if self.random_index_pack {
            let mut v = Vec::new();
            for (sid, off) in &layout.partitions {
                v.extend(val::u32(*sid));
                v.extend(val::u64(*off));
            }
            let total = 16 + 4 + v.len() as u64 + 4;
            v.extend(val::u32(total as u32));
            Klv::new(register().pack_key("RandomIndexPack"), v).encode_into(&mut out);
        }
        (out, layout)
    }

    /// Serialize the file.
    pub fn write(&self) -> Vec<u8> {
        self.write_with_layout().0
    }
}

#[cfg(test)]
mod tests {
    use crate::{App, App2E, TrackFile};

    /// (key, value offset, value length) of every triplet, walking the file.
    fn walk(bytes: &[u8]) -> Vec<([u8; 16], usize, usize)> {
        let mut out = Vec::new();
        let mut pos = 0;
        while pos < bytes.len() {
            let mut key = [0u8; 16];
            key.copy_from_slice(&bytes[pos..pos + 16]);
            let first = bytes[pos + 16];
            let (len, ber) = if first < 0x80 {
                (first as usize, 1)
            } else {
                let n = (first & 0x7f) as usize;
                let mut l = 0usize;
                for b in &bytes[pos + 17..pos + 17 + n] {
                    l = (l << 8) | *b as usize;
                }
                (l, n + 1)
            };
            out.push((key, pos + 16 + ber, len));
            pos += 16 + ber + len;
        }
        out
    }

    fn u64_at(b: &[u8], at: usize) -> u64 {
        u64::from_be_bytes(b[at..at + 8].try_into().unwrap())
    }

    #[test]
    fn partitions_and_rip_point_at_each_other() {
        let tf = TrackFile::picture_j2k(App::App2E(App2E::V2020)).build();
        let (bytes, layout) = tf.model.write_with_layout();
        let items = walk(&bytes);
        let packs: Vec<_> = items
            .iter()
            .filter(|(k, _, _)| k[..13] == bytes[..13] && (2..=4).contains(&k[13]))
            .collect();
        assert_eq!(packs.len(), 4, "header, essence, index, footer");
        let footer = layout.footer_offset.unwrap();
        let mut previous = 0;
        for (i, (_, v, _)) in packs.iter().enumerate() {
            let this = (*v - 20) as u64;
            assert_eq!(u64_at(&bytes, v + 8), this, "ThisPartition");
            assert_eq!(u64_at(&bytes, v + 16), previous, "PreviousPartition");
            assert_eq!(u64_at(&bytes, v + 24), footer, "FooterPartition");
            assert_eq!(layout.partitions[i].1, this);
            previous = this;
        }
        // The Random Index Pack lists them and ends with its own length.
        let (_, v, len) = items.last().unwrap();
        let rip = &bytes[*v..v + len];
        assert_eq!(rip.len(), 12 * 4 + 4);
        for (i, (sid, off)) in layout.partitions.iter().enumerate() {
            assert_eq!(&rip[12 * i..12 * i + 4], &sid.to_be_bytes());
            assert_eq!(u64_at(rip, 12 * i + 4), *off);
        }
        let total = u32::from_be_bytes(rip[rip.len() - 4..].try_into().unwrap()) as usize;
        assert_eq!(total, bytes.len() - (v - 20));
        // The header byte count covers the primer, the sets and the fill.
        let (_, hv, hlen) = packs[0];
        assert_eq!(
            u64_at(&bytes, hv + 32) as usize,
            packs[1].1 - 20 - (hv + hlen)
        );
    }

    #[test]
    fn same_calls_same_bytes() {
        let a = TrackFile::audio_pcm(48_000, 2).build().bytes();
        let b = TrackFile::audio_pcm(48_000, 2).build().bytes();
        assert_eq!(a, b);
        let c = TrackFile::audio_pcm(48_000, 2).seed(2).build().bytes();
        assert_ne!(a, c);
    }

    #[test]
    fn kag_alignment_puts_partitions_on_boundaries() {
        let mut tf = TrackFile::timed_text().build();
        tf.model.kag_size = 512;
        let (bytes, layout) = tf.model.write_with_layout();
        for (_, off) in &layout.partitions {
            assert_eq!(off % 512, 0, "partition at {off}");
        }
        assert_eq!(
            walk(&bytes).last().unwrap().0[13],
            0x11,
            "ends with the RIP"
        );
    }

    fn is_fill(k: &[u8; 16]) -> bool {
        k[..4] == [0x06, 0x0e, 0x2b, 0x34] && k[8..12] == [0x03, 0x01, 0x02, 0x10]
    }

    /// ST 377-1 §7.1: with a KAG of 512 the header and index byte counts
    /// run from the first header or index KLV to the next partition (or
    /// essence) KLV, the trailing fill included.
    #[test]
    fn byte_counts_include_the_trailing_fill() {
        for mut tf in [
            TrackFile::timed_text().build(),
            TrackFile::picture_j2k(App::App2E(App2E::V2020)).build(),
        ] {
            tf.model.kag_size = 512;
            let bytes = tf.model.write();
            let items = walk(&bytes);
            let starts: Vec<usize> = items.iter().map(|(_, v, _)| v - 20).collect();
            let mut checked = 0;
            for (i, (k, v, _)) in items.iter().enumerate() {
                let pack = k[..13] == bytes[..13] && (2..=4).contains(&k[13]);
                if !pack {
                    continue;
                }
                let hbc = u64_at(&bytes, v + 32) as usize;
                let ibc = u64_at(&bytes, v + 40) as usize;
                // The first KLV after the pack and its alignment fill.
                let first = items[i + 1..]
                    .iter()
                    .find(|(k, _, _)| !is_fill(k))
                    .map(|(_, v, _)| v - 20)
                    .unwrap();
                let end = first + hbc + ibc;
                if hbc + ibc == 0 {
                    continue;
                }
                let at = starts
                    .iter()
                    .position(|s| *s == end)
                    .unwrap_or_else(|| panic!("{}: counts end at {end}, inside a KLV", tf.role));
                assert!(!is_fill(&items[at].0), "{}: fill after {end}", tf.role);
                checked += 1;
            }
            assert!(checked >= 2, "{}", tf.role);
        }
    }

    /// An index of more entries than one segment holds is split into
    /// segments that follow each other.
    #[test]
    fn long_index_is_split_into_segments() {
        let n = super::INDEX_ENTRIES_PER_SEGMENT as u32 + 10;
        let tf = TrackFile::picture_j2k(App::App2E(App2E::V2020))
            .frames(n)
            .build();
        let bytes = tf.model.write();
        let key = crate::register::register().set_key("IndexTableSegment");
        let segments: Vec<_> = walk(&bytes)
            .into_iter()
            .filter(|(k, _, _)| *k == key.0)
            .collect();
        assert_eq!(segments.len(), 2);
        // (IndexStartPosition, IndexDuration) of each: tags 3F0C, 3F0D.
        let item = |v: usize, len: usize, tag: u16| {
            let mut p = v;
            while p < v + len {
                let t = u16::from_be_bytes([bytes[p], bytes[p + 1]]);
                let l = u16::from_be_bytes([bytes[p + 2], bytes[p + 3]]) as usize;
                if t == tag {
                    return u64_at(&bytes, p + 4);
                }
                p += 4 + l;
            }
            panic!("no tag {tag:04x}");
        };
        let spans: Vec<(u64, u64)> = segments
            .iter()
            .map(|(_, v, l)| (item(*v, *l, 0x3f0c), item(*v, *l, 0x3f0d)))
            .collect();
        let per = super::INDEX_ENTRIES_PER_SEGMENT as u64;
        assert_eq!(spans, [(0, per), (per, 10)]);
    }
}
