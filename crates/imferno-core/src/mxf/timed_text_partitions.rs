//! ST 429-5 rules on the partitions of a Timed Text Track File: the
//! Generic Stream partitions that carry its Ancillary Resources (§6), how
//! the sub-descriptors name them (§7.5), their encryption (§8) and, in the
//! 2009 edition, the number of partitions (§7).
//!
//! Native-only, like the other `mxf::*` essence modules.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek};
use std::path::Path;

use crate::catalogue::st2067_2::St2067_2Edition;
use crate::catalogue::st429_5::{self, St429_5Edition};
use crate::diagnostics::rule::Rule;
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::partitions::{
    first_encrypted_triplets, first_essence_keys, generic_stream_layout, is_encrypted_triplet_key,
    EncryptedTriplet, GenericStreamLayout, GenericStreamPartition,
};

/// The ST 429-5 edition the ST 2067-2 edition `ed` cites.
pub fn st429_5_edition(ed: St2067_2Edition) -> St429_5Edition {
    match ed {
        St2067_2Edition::V2013 | St2067_2Edition::V2016 => St429_5Edition::V2009,
        St2067_2Edition::V2020 => St429_5Edition::V2017,
    }
}

/// How the Timed Text Resource itself is wrapped, as §8 compares it.
#[derive(Debug, Clone, Copy, Default)]
struct Essence {
    /// Whether the essence partitions hold the Timed Text Resource in an
    /// encrypted triplet; `None` when that could not be read.
    encrypted: Option<bool>,
    /// That triplet's fields.
    triplet: Option<EncryptedTriplet>,
}

impl Essence {
    /// Plaintext essence.
    #[cfg(test)]
    fn plain() -> Self {
        Essence {
            encrypted: Some(false),
            triplet: None,
        }
    }
}

/// The ST 429-5 rules on the Timed Text Track File `r` reads, whose header
/// metadata is `regxml`, in a package of ST 2067-2 edition `ed`. Empty when
/// the partitions cannot be found.
pub fn check_timed_text_partitions<R: Read + Seek>(
    r: &mut R,
    regxml: &str,
    path: &Path,
    ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let Some(layout) = generic_stream_layout(r) else {
        return Vec::new();
    };
    let mut essence = Essence::default();
    if layout.streams.iter().any(|s| s.triplet.is_some()) {
        essence = essence_encryption(r);
    }
    let sids = crate::mxf::ttml::ancillary_resource_stream_ids(regxml);
    check(&layout, essence, &sids, path, st429_5_edition(ed))
}

/// Whether the Timed Text Resource is encrypted: a triplet among the first
/// items of the essence partitions says it is; else the first essence item
/// says whether it is one; `None` when neither can be read.
fn essence_encryption<R: Read + Seek>(r: &mut R) -> Essence {
    let triplet = first_encrypted_triplets(r).and_then(|t| t.first().copied());
    if triplet.is_some() {
        return Essence {
            encrypted: Some(true),
            triplet,
        };
    }
    let encrypted = first_essence_keys(r).and_then(|(_, keys)| {
        (!keys.is_empty()).then(|| keys.iter().any(|(_, k)| is_encrypted_triplet_key(k)))
    });
    Essence {
        encrypted,
        triplet: None,
    }
}

/// Bytes as lower-case hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Where the first of `items` is (`at`) and the text of the first five
/// (`text`), then how many more; `None` when there are none. Only five
/// texts are formatted, however many items there are.
fn listed<T>(
    items: impl IntoIterator<Item = T>,
    at: impl Fn(&T) -> u64,
    text: impl Fn(&T) -> String,
) -> Option<(u64, String)> {
    let mut first = None;
    let mut shown = Vec::new();
    let mut n = 0usize;
    for item in items {
        first.get_or_insert_with(|| at(&item));
        if n < 5 {
            shown.push(text(&item));
        }
        n += 1;
    }
    if n > 5 {
        shown.push(format!("and {} more", n - 5));
    }
    Some((first?, shown.join("; ")))
}

/// Whether `key` is the Default Generic Stream Data Element key with the
/// bits ST 429-5 §6 sets (ST 410 Tables 3 to 5); the version byte and the
/// marker and reserved bits are not compared.
fn is_resource_key(key: &[u8; 16]) -> bool {
    key[..7] == [0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01]
        && key[8..11] == [0x0d, 0x01, 0x05]
        && key[11] & 0x0e == 0x08
        && key[12] & 0x0e == 0x00
        && key[13..] == [0, 0, 0]
}

/// How the sub-descriptors and the Generic Stream partitions fail to pair
/// up (§7.5).
enum Unpaired<'a> {
    /// Sub-descriptor k (from 0) names no partition with a resource, or
    /// has no EssenceStreamID.
    Unnamed(usize, Option<u32>),
    /// Sub-descriptor k repeats the EssenceStreamID of sub-descriptor j.
    Repeated(usize, u32, usize),
    /// A partition with a resource that no sub-descriptor names.
    Undescribed(&'a GenericStreamPartition),
}

fn part(s: &GenericStreamPartition) -> String {
    format!(
        "the Generic Stream partition at byte {} (BodySID {})",
        s.at, s.body_sid
    )
}

fn check(
    layout: &GenericStreamLayout,
    essence: Essence,
    sids: &[Option<u32>],
    path: &Path,
    ed: St429_5Edition,
) -> Vec<ValidationIssue> {
    let file = path.display();
    let mut out = Vec::new();
    let mut report = |rule: &'static Rule<St429_5Edition>,
                      found: Option<(u64, String)>,
                      message: &str,
                      detail: &str| {
        let Some((at, text)) = found else {
            return;
        };
        if !rule.in_edition(ed) {
            return;
        }
        out.push(
            ValidationIssue::from_rule(rule, ed, message)
                .with_detail(format!("MXF {file}: {detail}: {text}"))
                .with_location(Location::at_offset(path, at)),
        );
    };
    let streams = &layout.streams;
    let at = |s: &&GenericStreamPartition| s.at;
    let name = |s: &&GenericStreamPartition| part(s);

    // §6 (2017 §6.1): distinct BodySIDs. Counted once, so a file of many
    // partitions is compared in linear time.
    let mut count: HashMap<u32, usize> = HashMap::new();
    for sid in streams
        .iter()
        .map(|s| s.body_sid)
        .chain(layout.other_sids.iter().copied())
    {
        *count.entry(sid).or_insert(0) += 1;
    }
    report(
        &st429_5::GenericStreamBodySidNotDistinct,
        listed(
            streams
                .iter()
                .filter(|s| count.get(&s.body_sid).is_some_and(|n| *n > 1)),
            at,
            name,
        ),
        "Two streams of this timed text track file share a BodySID; each Generic Stream partition needs its own.",
        "BodySID used by more than one partition",
    );
    report(
        &st429_5::GenericStreamFillBeforeResource,
        listed(
            streams
                .iter()
                .filter(|s| s.fill_before && s.first.is_some()),
            at,
            name,
        ),
        "KLV Fill comes between a Generic Stream partition pack and its resource.",
        "fill before the resource",
    );
    report(
        &st429_5::GenericStreamMoreThanOneItem,
        listed(
            streams.iter().filter(|s| s.items > 1),
            at,
            |s| format!("{} holds {} items", part(s), s.items),
        ),
        "A Generic Stream partition holds more than one item; it may hold only one Ancillary Resource.",
        "items besides fill",
    );
    report(
        &st429_5::AncillaryResourceKey,
        listed(
            streams.iter().filter_map(|s| {
                let (at, key) = s.first?;
                (s.triplet.is_none()
                    && !super::partitions::is_encrypted_triplet_key(&key)
                    && !is_resource_key(&key))
                .then_some((s, at, key))
            }),
            |(_, at, _)| *at,
            |(s, _, key)| format!("{}: key {}", part(s), crate::mxf::format_ul(key)),
        ),
        "An Ancillary Resource is not keyed as a byte-stream Generic Stream data element.",
        "resource key",
    );
    // §6.2 (2017 §6.3): index bytes in a Generic Stream partition, or an
    // index table segment anywhere that names a Generic Stream's BodySID.
    // An IndexSID without index table segments is ST 377-1's
    // PartitionIndexSidMismatch, not indexing.
    let mut segments: HashMap<u32, u64> = HashMap::new();
    for &(at, sid) in &layout.index_body_sids {
        segments.entry(sid).or_insert(at);
    }
    report(
        &st429_5::GenericStreamIndexed,
        listed(
            streams
                .iter()
                .filter(|s| s.index_byte_count != 0 || segments.contains_key(&s.body_sid)),
            at,
            |s| {
                let mut why = Vec::new();
                if s.index_byte_count != 0 {
                    why.push(format!("IndexByteCount {}", s.index_byte_count));
                }
                if let Some(seg) = segments.get(&s.body_sid) {
                    why.push(format!(
                        "the index table segment at byte {seg} names its BodySID"
                    ));
                }
                format!("{}: {}", part(s), why.join(", "))
            },
        ),
        "A Generic Stream partition is indexed; Generic Stream data takes no index table.",
        "indexed Generic Stream partitions",
    );

    // §7.5: one sub-descriptor per resource, naming its partition.
    // How many partitions hold a resource under each BodySID (more than
    // one is GenericStreamBodySidNotDistinct).
    let mut with_resource: HashMap<u32, usize> = HashMap::new();
    for s in streams.iter().filter(|s| s.first.is_some()) {
        *with_resource.entry(s.body_sid).or_insert(0) += 1;
    }
    // Per EssenceStreamID: the first sub-descriptor naming it and how
    // many do.
    let mut first_named: HashMap<u32, (usize, usize)> = HashMap::new();
    let mut unpaired: Vec<Unpaired> = Vec::new();
    for (k, sid) in sids.iter().enumerate() {
        match sid.and_then(|sid| Some((sid, *with_resource.get(&sid)?))) {
            Some((sid, resources)) => {
                let (j, n) = first_named.entry(sid).or_insert((k, 0));
                *n += 1;
                // More sub-descriptors than resources of that stream.
                if *n > resources {
                    unpaired.push(Unpaired::Repeated(k, sid, *j));
                }
            }
            None => unpaired.push(Unpaired::Unnamed(k, *sid)),
        }
    }
    // A sub-descriptor that names no stream, or a stream another one
    // names, is reported at that set.
    let bad_sub = unpaired.first().map(|u| match u {
        Unpaired::Unnamed(k, _) | Unpaired::Repeated(k, _, _) => *k,
        Unpaired::Undescribed(_) => 0,
    });
    let named: HashSet<u32> = sids.iter().flatten().copied().collect();
    let first_at = streams.first().map_or(0, |s| s.at);
    report(
        &st429_5::AncillaryResourceStreamMismatch,
        listed(
            unpaired.into_iter().chain(
                streams
                    .iter()
                    .filter(|s| s.first.is_some() && !named.contains(&s.body_sid))
                    .map(Unpaired::Undescribed),
            ),
            |u| match u {
                Unpaired::Undescribed(s) => s.at,
                _ => first_at,
            },
            |u| match u {
                Unpaired::Unnamed(k, Some(sid)) => format!(
                    "sub-descriptor {} names EssenceStreamID {sid}, which no Generic Stream partition with a resource has",
                    k + 1
                ),
                Unpaired::Unnamed(k, None) => {
                    format!("sub-descriptor {} has no EssenceStreamID", k + 1)
                }
                Unpaired::Repeated(k, sid, j) => format!(
                    "sub-descriptor {} names EssenceStreamID {sid}, as sub-descriptor {} does",
                    k + 1,
                    j + 1
                ),
                Unpaired::Undescribed(s) => {
                    format!("{} is named by no sub-descriptor", part(s))
                }
            },
        ),
        "The resource sub-descriptors and the Generic Stream partitions of this timed text track file do not pair up.",
        "TimedTextResource sub-descriptors against Generic Stream partitions",
    );

    // §8: encryption of the Ancillary Resources. Not reported when whether
    // the essence is encrypted could not be read.
    let encrypted: Vec<&GenericStreamPartition> =
        streams.iter().filter(|s| s.triplet.is_some()).collect();
    if essence.encrypted == Some(false) {
        report(
            &st429_5::AncillaryResourceEncryptedAlone,
            listed(encrypted.iter().copied(), at, name),
            "An Ancillary Resource is encrypted while the timed text document is not.",
            "encrypted resources",
        );
    }
    if let Some(context) = essence.triplet.map(|t| t.context_link) {
        report(
            &st429_5::AncillaryResourceContextDiffers,
            listed(
                encrypted.iter().filter_map(|s| {
                    let t = s.triplet?;
                    (t.context_link != context).then_some((*s, t))
                }),
                |(_, t)| t.at,
                |(s, t)| {
                    format!(
                        "{}: Cryptographic Context Link {}, the document's {}",
                        part(s),
                        hex(&t.context_link),
                        hex(&context)
                    )
                },
            ),
            "An encrypted Ancillary Resource uses another cryptographic context than the timed text document.",
            "Cryptographic Context Links",
        );
    }
    if let Some(base) = essence.triplet.and_then(|t| t.sequence_number) {
        report(
            &st429_5::AncillaryResourceSequenceNumber,
            listed(
                encrypted.iter().enumerate().filter_map(|(k, s)| {
                    let t = s.triplet?;
                    let seq = t.sequence_number?;
                    let want = base.checked_add(k as u64 + 1)?;
                    (t.mic_len.is_some_and(|n| n > 0) && seq != want)
                        .then_some((*s, t.at, seq, want))
                }),
                |(_, at, _, _)| *at,
                |(s, _, seq, want)| {
                    format!(
                        "{}: Sequence Number {seq}, expected {want} (the document has {base})",
                        part(s)
                    )
                },
            ),
            "The sequence number of an encrypted Ancillary Resource does not follow the timed text document's.",
            "Sequence Numbers",
        );
    }

    // 2009 §7 b: more than three partitions with Ancillary Resources.
    if !streams.is_empty() && layout.partitions <= 3 {
        report(
            &st429_5::PartitionsTooFew,
            Some((
                first_at,
                format!(
                    "{} partitions, {} of them Generic Stream partitions",
                    layout.partitions,
                    streams.len()
                ),
            )),
            "This timed text track file has Ancillary Resources but three partitions or fewer.",
            "partitions",
        );
    }
    if let Some(k) = bad_sub {
        let code = st429_5::AncillaryResourceStreamMismatch.name;
        if let Some(i) = out.iter_mut().find(|i| i.code.ends_with(code)) {
            i.location =
                Location::mxf_set(path, format!("DCTimedTextResourceSubDescriptor[{}]", k + 1));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::rule::Edition;

    const RESOURCE: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x0c, 0x0d, 0x01, 0x05, 0x09, 0x01, 0x00, 0x00,
        0x00,
    ];

    fn stream(at: u64, body_sid: u32) -> GenericStreamPartition {
        GenericStreamPartition {
            at,
            body_sid,
            index_sid: 0,
            index_byte_count: 0,
            fill_before: false,
            items: 1,
            first: Some((at + 120, RESOURCE)),
            triplet: None,
        }
    }

    fn layout(streams: Vec<GenericStreamPartition>) -> GenericStreamLayout {
        GenericStreamLayout {
            partitions: 3 + streams.len(),
            other_sids: vec![1],
            streams,
            index_body_sids: vec![],
        }
    }

    fn codes(
        l: &GenericStreamLayout,
        essence: Essence,
        sids: &[Option<u32>],
        ed: St429_5Edition,
    ) -> Vec<String> {
        check(l, essence, sids, Path::new("tt.mxf"), ed)
            .iter()
            .map(|i| i.code.to_string())
            .collect()
    }

    const BOTH: [St429_5Edition; 2] = [St429_5Edition::V2009, St429_5Edition::V2017];

    #[test]
    fn edition_follows_st2067_2() {
        assert_eq!(
            st429_5_edition(St2067_2Edition::V2013),
            St429_5Edition::V2009
        );
        assert_eq!(
            st429_5_edition(St2067_2Edition::V2016),
            St429_5Edition::V2009
        );
        assert_eq!(
            st429_5_edition(St2067_2Edition::V2020),
            St429_5Edition::V2017
        );
    }

    #[test]
    fn a_well_formed_file_passes() {
        for ed in BOTH {
            let l = layout(vec![stream(9000, 2), stream(12000, 3)]);
            assert!(codes(&l, Essence::plain(), &[Some(2), Some(3)], ed).is_empty());
        }
    }

    /// covers: ST429-5:2009:6/GenericStreamBodySidNotDistinct,
    /// ST429-5:2017:6.1/GenericStreamBodySidNotDistinct
    #[test]
    fn body_sids_are_distinct() {
        for (ed, clause) in [(St429_5Edition::V2009, "6"), (St429_5Edition::V2017, "6.1")] {
            let l = layout(vec![stream(9000, 2), stream(12000, 2)]);
            assert_eq!(
                codes(&l, Essence::plain(), &[Some(2), Some(2)], ed),
                [format!(
                    "ST429-5:{}:{clause}/GenericStreamBodySidNotDistinct",
                    ed.label()
                )]
            );
            // The essence's BodySID too.
            let l = layout(vec![stream(9000, 1)]);
            assert_eq!(
                codes(&l, Essence::plain(), &[Some(1)], ed),
                [format!(
                    "ST429-5:{}:{clause}/GenericStreamBodySidNotDistinct",
                    ed.label()
                )]
            );
        }
    }

    /// covers: ST429-5:2009:6/GenericStreamFillBeforeResource,
    /// ST429-5:2017:6.1/GenericStreamFillBeforeResource,
    /// ST429-5:2009:6/GenericStreamMoreThanOneItem,
    /// ST429-5:2017:6.1/GenericStreamMoreThanOneItem
    #[test]
    fn a_partition_holds_its_resource_alone() {
        for (ed, clause) in [(St429_5Edition::V2009, "6"), (St429_5Edition::V2017, "6.1")] {
            let mut s = stream(9000, 2);
            s.fill_before = true;
            assert_eq!(
                codes(&layout(vec![s]), Essence::plain(), &[Some(2)], ed),
                [format!(
                    "ST429-5:{}:{clause}/GenericStreamFillBeforeResource",
                    ed.label()
                )]
            );
            let mut s = stream(9000, 2);
            s.items = 2;
            assert_eq!(
                codes(&layout(vec![s]), Essence::plain(), &[Some(2)], ed),
                [format!(
                    "ST429-5:{}:{clause}/GenericStreamMoreThanOneItem",
                    ed.label()
                )]
            );
        }
    }

    /// covers: ST429-5:2009:6/AncillaryResourceKey,
    /// ST429-5:2017:6.1/AncillaryResourceKey
    #[test]
    fn the_resource_key_is_a_byte_stream_data_element() {
        // The key the 2009 Table 1 prints: bits 3 and 2 of byte 12 are
        // zero and one, against its prose.
        let mut table_2009 = RESOURCE;
        table_2009[11] = 0x05;
        // The KL pair kept with the data (bit 1 of byte 12).
        let mut intrinsic = RESOURCE;
        intrinsic[11] = 0x0b;
        // Access units (bit 1 of byte 13).
        let mut units = RESOURCE;
        units[12] = 0x03;
        for key in [table_2009, intrinsic, units] {
            let mut s = stream(9000, 2);
            s.first = Some((9120, key));
            let l = layout(vec![s]);
            let found = check(
                &l,
                Essence::plain(),
                &[Some(2)],
                Path::new("tt.mxf"),
                St429_5Edition::V2009,
            );
            assert_eq!(found.len(), 1);
            assert_eq!(
                found[0].code.to_string(),
                "ST429-5:2009:6/AncillaryResourceKey"
            );
            assert_eq!(found[0].severity, crate::diagnostics::Severity::Warning);
            let found = check(
                &l,
                Essence::plain(),
                &[Some(2)],
                Path::new("tt.mxf"),
                St429_5Edition::V2017,
            );
            assert_eq!(
                found[0].code.to_string(),
                "ST429-5:2017:6.1/AncillaryResourceKey"
            );
            assert_eq!(found[0].severity, crate::diagnostics::Severity::Error);
        }
        // Another version byte passes.
        let mut v = RESOURCE;
        v[7] = 0x0d;
        let mut s = stream(9000, 2);
        s.first = Some((9120, v));
        assert!(codes(
            &layout(vec![s]),
            Essence::plain(),
            &[Some(2)],
            St429_5Edition::V2017
        )
        .is_empty());
    }

    /// covers: ST429-5:2009:6.2/GenericStreamIndexed,
    /// ST429-5:2017:6.3/GenericStreamIndexed
    #[test]
    fn generic_streams_are_not_indexed() {
        for (ed, clause) in [
            (St429_5Edition::V2009, "6.2"),
            (St429_5Edition::V2017, "6.3"),
        ] {
            let want = [format!(
                "ST429-5:{}:{clause}/GenericStreamIndexed",
                ed.label()
            )];
            // Index bytes in the partition.
            let mut s = stream(9000, 2);
            s.index_sid = 3;
            s.index_byte_count = 80;
            assert_eq!(
                codes(&layout(vec![s]), Essence::plain(), &[Some(2)], ed),
                want
            );
            // An index table segment elsewhere that names its BodySID.
            let mut l = layout(vec![stream(9000, 2)]);
            l.index_body_sids = vec![(400, 1), (12000, 2)];
            assert_eq!(codes(&l, Essence::plain(), &[Some(2)], ed), want);
            // An IndexSID alone is not indexing (ST 377-1 reports it).
            let mut s = stream(9000, 2);
            s.index_sid = 3;
            assert!(codes(&layout(vec![s]), Essence::plain(), &[Some(2)], ed).is_empty());
            // A segment of the essence's BodySID.
            let mut l = layout(vec![stream(9000, 2)]);
            l.index_body_sids = vec![(400, 1)];
            assert!(codes(&l, Essence::plain(), &[Some(2)], ed).is_empty());
        }
    }

    /// covers: ST429-5:2009:7.5/AncillaryResourceStreamMismatch,
    /// ST429-5:2017:7.5/AncillaryResourceStreamMismatch
    #[test]
    fn sub_descriptors_pair_with_partitions() {
        for ed in BOTH {
            let want = [format!(
                "ST429-5:{}:7.5/AncillaryResourceStreamMismatch",
                ed.label()
            )];
            let l = layout(vec![stream(9000, 2)]);
            // A stream that is not there, and the partition undescribed:
            // one finding.
            assert_eq!(codes(&l, Essence::plain(), &[Some(9)], ed), want);
            // No EssenceStreamID.
            assert_eq!(codes(&l, Essence::plain(), &[Some(2), None], ed), want);
            // Two sub-descriptors for one resource.
            assert_eq!(codes(&l, Essence::plain(), &[Some(2), Some(2)], ed), want);
            let found = check(
                &l,
                Essence::plain(),
                &[Some(2), Some(2)],
                Path::new("tt.mxf"),
                ed,
            );
            assert!(found[0].detail.as_deref().is_some_and(|d| d
                .contains("sub-descriptor 2 names EssenceStreamID 2, as sub-descriptor 1 does")));
            // A partition no sub-descriptor names.
            assert_eq!(codes(&l, Essence::plain(), &[], ed), want);
            // A partition without a resource is not one to describe.
            let mut empty = stream(12000, 3);
            empty.first = None;
            empty.items = 0;
            let l = layout(vec![stream(9000, 2), empty]);
            assert!(codes(&l, Essence::plain(), &[Some(2)], ed).is_empty());
        }
    }

    fn triplet(at: u64, seq: u64) -> EncryptedTriplet {
        EncryptedTriplet {
            at,
            sequence_number: Some(seq),
            sequence_number_len: Some(8),
            mic_len: Some(20),
            ..Default::default()
        }
    }

    /// covers: ST429-5:2009:8/AncillaryResourceEncryptedAlone,
    /// ST429-5:2017:8/AncillaryResourceEncryptedAlone
    #[test]
    fn resources_are_encrypted_only_with_the_document() {
        for ed in BOTH {
            let mut s = stream(9000, 2);
            s.triplet = Some(triplet(9120, 2));
            let l = layout(vec![s]);
            assert_eq!(
                codes(&l, Essence::plain(), &[Some(2)], ed),
                [format!(
                    "ST429-5:{}:8/AncillaryResourceEncryptedAlone",
                    ed.label()
                )]
            );
            let essence = Essence {
                encrypted: Some(true),
                triplet: Some(triplet(500, 1)),
            };
            assert!(codes(&l, essence, &[Some(2)], ed).is_empty());
            // Not known whether the document is encrypted: not reported.
            assert!(codes(&l, Essence::default(), &[Some(2)], ed).is_empty());
        }
    }

    /// covers: ST429-5:2009:8/AncillaryResourceContextDiffers,
    /// ST429-5:2017:8/AncillaryResourceContextDiffers
    #[test]
    fn resources_use_the_document_context() {
        for ed in BOTH {
            let essence = Essence {
                encrypted: Some(true),
                triplet: Some(triplet(500, 1)),
            };
            let mut s = stream(9000, 2);
            let mut t = triplet(9120, 2);
            t.context_link = [7; 16];
            s.triplet = Some(t);
            assert_eq!(
                codes(&layout(vec![s]), essence, &[Some(2)], ed),
                [format!(
                    "ST429-5:{}:8/AncillaryResourceContextDiffers",
                    ed.label()
                )]
            );
        }
    }

    /// covers: ST429-5:2009:8/AncillaryResourceSequenceNumber,
    /// ST429-5:2017:8/AncillaryResourceSequenceNumber
    #[test]
    fn resource_sequence_numbers_follow_the_document() {
        for ed in BOTH {
            let essence = Essence {
                encrypted: Some(true),
                triplet: Some(triplet(500, 1)),
            };
            let enc = |at: u64, sid: u32, seq: u64| {
                let mut s = stream(at, sid);
                s.triplet = Some(triplet(at + 120, seq));
                s
            };
            let l = layout(vec![enc(9000, 2, 2), enc(12000, 3, 2)]);
            assert_eq!(
                codes(&l, essence, &[Some(2), Some(3)], ed),
                [format!(
                    "ST429-5:{}:8/AncillaryResourceSequenceNumber",
                    ed.label()
                )]
            );
            let l = layout(vec![enc(9000, 2, 2), enc(12000, 3, 3)]);
            assert!(codes(&l, essence, &[Some(2), Some(3)], ed).is_empty());
            // Without a MIC the numbers are not compared.
            let mut s = enc(9000, 2, 7);
            s.triplet.as_mut().unwrap().mic_len = Some(0);
            assert!(codes(&layout(vec![s]), essence, &[Some(2)], ed).is_empty());
        }
    }

    /// The detail names five places and counts the rest.
    #[test]
    fn many_places_are_counted_not_listed() {
        let streams: Vec<_> = (0..1000)
            .map(|k| {
                let mut s = stream(9000 + k * 100, 2 + k as u32);
                s.items = 2;
                s
            })
            .collect();
        let sids: Vec<Option<u32>> = (0..1000).map(|k| Some(2 + k)).collect();
        let found = check(
            &layout(streams),
            Essence::plain(),
            &sids,
            Path::new("tt.mxf"),
            St429_5Edition::V2017,
        );
        assert_eq!(found.len(), 1);
        let d = found[0].detail.as_deref().unwrap();
        assert!(d.ends_with("; and 995 more"), "{d}");
        assert_eq!(d.matches("holds 2 items").count(), 5);
    }

    /// covers: ST429-5:2009:7/PartitionsTooFew
    #[test]
    fn resources_need_more_than_three_partitions_in_2009() {
        let mut l = layout(vec![stream(9000, 2)]);
        l.partitions = 3;
        assert_eq!(
            codes(&l, Essence::plain(), &[Some(2)], St429_5Edition::V2009),
            ["ST429-5:2009:7/PartitionsTooFew"]
        );
        // 2017 states it for digital cinema Track Files only.
        assert!(codes(&l, Essence::plain(), &[Some(2)], St429_5Edition::V2017).is_empty());
        // Without resources it does not apply.
        let mut l = layout(vec![]);
        l.partitions = 2;
        assert!(codes(&l, Essence::plain(), &[], St429_5Edition::V2009).is_empty());
    }
}
