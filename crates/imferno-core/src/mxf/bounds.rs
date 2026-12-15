//! Checks run before MXF bytes are handed to `smpte-mxf` and `regxml`.
//!
//! Those parsers trust the numbers in the file: a partition pack reserves
//! room for as many essence container labels as its batch claims, a primer
//! pack for as many local tags as it claims, and every KLV value is
//! allocated at its declared length before it is read. A crafted Track File
//! could make them allocate gigabytes. The checks here walk the same bytes
//! those parsers will read, keys and lengths only, and refuse a file whose
//! numbers do not fit.

use std::io::{Read, Seek, SeekFrom};

use regxml::PartitionTarget;
use smpte_klv::KlvStream;
use smpte_mxf::{is_partition_pack_key, RandomIndexPack};
use smpte_types::Ul;

/// Largest header metadata (the values of the local sets after the primer
/// pack, which the RegXML conversion keeps) read from one partition. Real
/// header metadata is well under a megabyte.
pub const MAX_HEADER_METADATA_LEN: u64 = 16 * 1024 * 1024;

/// Largest partition pack value: 88 fixed bytes plus a batch of 16-byte
/// essence container labels (ST 377-1 §7.1). Generous on purpose.
const MAX_PARTITION_PACK_LEN: u64 = 1024 * 1024;

/// Largest Random Index Pack value: 12 bytes per partition plus 4
/// (ST 377-1 §12.2), about 1.4 million partitions.
const MAX_RIP_LEN: u64 = 16 * 1024 * 1024;

/// How many KLVs after the partition pack the RegXML conversion looks at
/// for the primer pack.
const PRIMER_SEARCH: usize = 32;

const PRIMER_KEY: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x05, 0x01, 0x00,
];
const INDEX_KEY: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x53, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x10, 0x01, 0x00,
];

/// Whether `key` equals `template` in every byte but `skip` (the byte the
/// parsers do not compare).
fn same_but(key: &[u8; 16], template: &[u8; 16], skip: usize) -> bool {
    key.iter()
        .zip(template)
        .enumerate()
        .all(|(i, (a, b))| i == skip || a == b)
}

fn u32_at(v: &[u8], at: usize) -> Option<u64> {
    v.get(at..at + 4)
        .map(|b| u64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]])))
}

fn u64_at(v: &[u8], at: usize) -> Option<u64> {
    let b = v.get(at..at + 8)?;
    Some(u64::from_be_bytes(b.try_into().ok()?))
}

/// Whether the essence container batch of a partition pack holds the
/// labels it claims. `head` is the start of the value (at least the first
/// 84 bytes when there are that many), `value_len` the length of the whole
/// value. A pack too short to have a batch passes: the parser rejects it
/// without allocating.
fn batch_fits_in(head: &[u8], value_len: u64) -> bool {
    u32_at(head, 80).is_none_or(|n| n * 16 <= value_len.saturating_sub(88))
}

/// [`batch_fits_in`] on a whole partition pack value.
#[cfg(test)]
fn batch_fits(value: &[u8]) -> bool {
    batch_fits_in(value, value.len() as u64)
}

/// Whether a primer pack holds the local tag entries (18 bytes each) it
/// claims; `head` is the start of the value, `value_len` its length.
fn primer_fits_in(head: &[u8], value_len: u64) -> bool {
    u32_at(head, 0).is_none_or(|n| n * 18 <= value_len.saturating_sub(8))
}

/// [`primer_fits_in`] on a whole primer pack value.
#[cfg(test)]
fn primer_fits(value: &[u8]) -> bool {
    primer_fits_in(value, value.len() as u64)
}

/// Whether `key` is a primer pack key, compared as `smpte-mxf` does.
pub(crate) fn is_primer_key(key: &[u8; 16]) -> bool {
    same_but(key, &PRIMER_KEY, 7)
}

/// Key and declared value length of one KLV.
struct Klv {
    key: [u8; 16],
    value_at: u64,
    len: u64,
}

impl Klv {
    /// Read the key and length at `at`. `None` at the end of the file or
    /// when they cannot be read: the parsers stop there without allocating.
    fn at<R: Read + Seek>(r: &mut R, at: u64) -> Option<Klv> {
        r.seek(SeekFrom::Start(at)).ok()?;
        let mut key = [0u8; 16];
        r.read_exact(&mut key).ok()?;
        let (len, len_size) = crate::mxf::essence::read_ber_length(r)?;
        Some(Klv {
            key,
            value_at: at.checked_add(16 + len_size)?,
            len,
        })
    }

    fn end(&self) -> u64 {
        self.value_at.saturating_add(self.len)
    }

    /// The value must lie inside the file: the parsers allocate the
    /// declared length before reading it.
    fn check_fits(&self, file_len: u64) -> Result<(), &'static str> {
        if self.end() > file_len {
            return Err("a KLV value runs past the end of the file");
        }
        Ok(())
    }

    /// The first `n` bytes of the value (fewer when it is shorter).
    fn head<R: Read + Seek>(&self, r: &mut R, n: u64) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; usize::try_from(n.min(self.len)).ok()?];
        r.seek(SeekFrom::Start(self.value_at)).ok()?;
        r.read_exact(&mut buf).ok()?;
        Some(buf)
    }
}

/// What the parsers read from a partition pack.
struct Partition {
    footer: u64,
    header_byte_count: u64,
    metadata_at: u64,
}

/// Check the partition pack at `at`. `Ok(None)` when there is none the
/// parsers would accept (they stop there).
fn partition_at<R: Read + Seek>(
    r: &mut R,
    at: u64,
    file_len: u64,
) -> Result<Option<Partition>, &'static str> {
    let Some(klv) = Klv::at(r, at) else {
        return Ok(None);
    };
    klv.check_fits(file_len)?;
    if !is_partition_pack_key(&Ul::from_bytes(klv.key)) {
        return Ok(None);
    }
    if klv.len > MAX_PARTITION_PACK_LEN {
        return Err("a partition pack is larger than any real one");
    }
    let head = klv
        .head(r, 84)
        .ok_or("a partition pack could not be read")?;
    if !batch_fits_in(&head, klv.len) {
        return Err("a partition pack claims more essence containers than it holds");
    }
    let (Some(footer), Some(header_byte_count)) = (u64_at(&head, 24), u64_at(&head, 32)) else {
        return Ok(None);
    };
    Ok(Some(Partition {
        footer,
        header_byte_count,
        metadata_at: klv.end(),
    }))
}

/// Check what `smpte_mxf::seek_footer_partition` reads (the header
/// partition pack and, when that gives no footer offset, the Random Index
/// Pack) and return where it will look for the footer partition.
fn footer_offset<R: Read + Seek>(
    r: &mut R,
    header: &Partition,
    file_len: u64,
) -> Result<Option<u64>, &'static str> {
    if header.footer != 0 {
        return Ok(Some(header.footer));
    }
    if file_len < 4 {
        return Ok(None);
    }
    let mut tail = [0u8; 4];
    if r.seek(SeekFrom::End(-4)).is_err() || r.read_exact(&mut tail).is_err() {
        return Ok(None);
    }
    let rip_len = u64::from(u32::from_be_bytes(tail));
    if rip_len > file_len {
        return Ok(None);
    }
    let rip_at = file_len - rip_len;
    let Some(klv) = Klv::at(r, rip_at) else {
        return Ok(None);
    };
    klv.check_fits(file_len)?;
    if klv.len > MAX_RIP_LEN {
        return Err("the Random Index Pack is larger than any real one");
    }
    if r.seek(SeekFrom::Start(rip_at)).is_err() {
        return Ok(None);
    }
    let Ok(Some(triplet)) = KlvStream::new(&mut *r).read_triplet() else {
        return Ok(None);
    };
    Ok(RandomIndexPack::from_triplet(&triplet)
        .ok()
        .flatten()
        .and_then(|rip| rip.entries.last().map(|e| e.byte_offset)))
}

/// Check the header metadata of the partition at `at` as the RegXML
/// conversion reads it: the partition pack, the KLVs up to the primer
/// pack, the primer pack's entry count, then the header metadata up to the
/// partition's Header Byte Count (or an index table segment).
fn metadata_at<R: Read + Seek>(
    r: &mut R,
    at: u64,
    file_len: u64,
    dropped: &mut Vec<(u64, u64)>,
) -> Result<(), &'static str> {
    let Some(partition) = partition_at(r, at, file_len)? else {
        return Ok(());
    };
    let mut pos = partition.metadata_at;
    let mut primer = false;
    for _ in 0..PRIMER_SEARCH {
        let Some(klv) = Klv::at(r, pos) else {
            return Ok(());
        };
        klv.check_fits(file_len)?;
        pos = klv.end();
        if is_primer_key(&klv.key) {
            let head = klv.head(r, 4).ok_or("a primer pack could not be read")?;
            if !primer_fits_in(&head, klv.len) {
                return Err("a primer pack claims more entries than it holds");
            }
            primer = true;
            break;
        }
    }
    if !primer {
        return Ok(());
    }
    let mut read = 0u64;
    let mut kept = 0u64;
    loop {
        if partition.header_byte_count > 0 && read >= partition.header_byte_count {
            return Ok(());
        }
        let Some(klv) = Klv::at(r, pos) else {
            return Ok(());
        };
        klv.check_fits(file_len)?;
        if same_but(&klv.key, &INDEX_KEY, 8) {
            return Ok(());
        }
        read = read.saturating_add(klv.len.saturating_add(20));
        pos = klv.end();
        // Only local sets (2-byte tags and lengths) are kept. The walk can
        // run on into the essence, as the conversion's own does (it counts
        // 4 bytes per KLV for the length): those values are read and
        // dropped one at a time.
        if klv.key[4..6] != [0x02, 0x53] {
            if klv.len >= DROPPED_VALUE_MIN && dropped.len() < MAX_DROPPED {
                dropped.push((klv.value_at, klv.end()));
            }
            continue;
        }
        kept = kept.saturating_add(klv.len);
        if kept > MAX_HEADER_METADATA_LEN {
            return Err("the header metadata is larger than any real one");
        }
    }
}

/// Check the header partition pack and, for `with_footer`, what locating
/// the footer partition reads. Returns the header partition (offset and
/// pack) and the footer offset, or `None` when the header partition cannot
/// be found (the parsers fail there too, without allocating).
fn header_and_footer<R: Read + Seek>(
    r: &mut R,
    file_len: u64,
    with_footer: bool,
) -> Result<Option<(u64, Option<u64>)>, &'static str> {
    let Ok(header_at) = smpte_mxf::seek_header_partition(r) else {
        return Ok(None);
    };
    let Some(header) = partition_at(r, header_at, file_len)? else {
        return Ok(Some((header_at, None)));
    };
    let footer = if with_footer {
        footer_offset(r, &header, file_len)?
    } else {
        None
    };
    Ok(Some((header_at, footer)))
}

fn file_len<R: Seek>(r: &mut R) -> Option<u64> {
    r.seek(SeekFrom::End(0)).ok()
}

/// Check what `smpte_mxf::seek_footer_partition` will read. `Err` names
/// the number that does not fit.
pub(crate) fn check_footer_seek<R: Read + Seek>(r: &mut R) -> Result<(), &'static str> {
    let Some(len) = file_len(r) else {
        return Ok(());
    };
    header_and_footer(r, len, true).map(|_| ())
}

/// The smallest value of a KLV the conversion reads and drops (essence
/// after the header metadata) that [`check_regxml_input`] names, so it
/// need not be read.
const DROPPED_VALUE_MIN: u64 = 4096;

/// The most values [`check_regxml_input`] names (16 MiB of offsets): a
/// file whose header metadata runs on over more KLVs (a Header Byte Count
/// of 0, or a huge one) has the values past them read, not skipped.
const MAX_DROPPED: usize = if cfg!(test) { 16 } else { 1 << 20 };

/// Check what `regxml::MxfFragmentBuilder::from_reader` will read for
/// `target`: the header partition pack, the footer location, and the
/// partition pack, primer pack and header metadata of each partition it
/// may convert. `Err` names the number that does not fit. `Ok` gives the
/// values (start and end offsets) of the KLVs after the header metadata
/// that the conversion reads and drops, not being local sets (essence it
/// runs on into), of at least [`DROPPED_VALUE_MIN`] bytes. Leaves the
/// reader at an arbitrary position.
pub(crate) fn check_regxml_input<R: Read + Seek>(
    r: &mut R,
    target: PartitionTarget,
) -> Result<Vec<(u64, u64)>, &'static str> {
    let mut dropped = Vec::new();
    let Some(len) = file_len(r) else {
        return Ok(dropped);
    };
    let with_footer = !matches!(target, PartitionTarget::Header);
    let Some((header_at, footer)) = header_and_footer(r, len, with_footer)? else {
        return Ok(dropped);
    };
    if let Some(footer) = footer {
        metadata_at(r, footer, len, &mut dropped)?;
    }
    if !matches!(target, PartitionTarget::Footer) {
        metadata_at(r, header_at, len, &mut dropped)?;
    }
    dropped.sort_unstable();
    dropped.dedup();
    Ok(dropped)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::mxf::metadata::{
        parse_mxf_to_regxml_from_reader, parse_mxf_to_regxml_with_partition_fallback_from_reader,
    };
    use regxml::{MxfFragmentOptions, RootMode};

    /// Closed complete header partition pack key (ST 377-1 Table 5).
    const HEADER_PP: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x02, 0x04,
        0x00,
    ];
    /// Closed complete footer partition pack key.
    const FOOTER_PP: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x04, 0x04,
        0x00,
    ];
    /// A local set key (Preface).
    const SET: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x02, 0x53, 0x01, 0x01, 0x0d, 0x01, 0x01, 0x01, 0x01, 0x01, 0x2f,
        0x00,
    ];

    fn klv(out: &mut Vec<u8>, key: &[u8; 16], value: &[u8]) {
        out.extend_from_slice(key);
        out.push(0x84);
        out.extend_from_slice(&(value.len() as u32).to_be_bytes());
        out.extend_from_slice(value);
    }

    /// A partition pack value with an empty essence container batch that
    /// claims `batch_count` labels.
    fn pack(footer: u64, header_byte_count: u64, batch_count: u32) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&1u16.to_be_bytes());
        v.extend_from_slice(&3u16.to_be_bytes());
        v.extend_from_slice(&1u32.to_be_bytes());
        v.extend_from_slice(&0u64.to_be_bytes());
        v.extend_from_slice(&0u64.to_be_bytes());
        v.extend_from_slice(&footer.to_be_bytes());
        v.extend_from_slice(&header_byte_count.to_be_bytes());
        v.extend_from_slice(&[0u8; 8 + 4 + 8 + 4 + 16]);
        v.extend_from_slice(&batch_count.to_be_bytes());
        v.extend_from_slice(&16u32.to_be_bytes());
        v
    }

    /// A primer pack value with no entries that claims `count`.
    fn primer(count: u32) -> Vec<u8> {
        let mut v = count.to_be_bytes().to_vec();
        v.extend_from_slice(&18u32.to_be_bytes());
        v
    }

    fn header_only() -> MxfFragmentOptions {
        MxfFragmentOptions {
            partition: PartitionTarget::Header,
            ..Default::default()
        }
    }

    /// The error the package validator's conversion reports for `bytes`.
    fn refused(bytes: Vec<u8>) -> String {
        parse_mxf_to_regxml_with_partition_fallback_from_reader(
            &mut Cursor::new(bytes),
            RootMode::Preface,
        )
        .expect_err("refused")
        .to_string()
    }

    /// A header partition pack and a footer partition pack with `footer`
    /// as its value, the header pointing at the footer.
    fn with_footer(footer: Vec<u8>) -> Vec<u8> {
        let mut f = Vec::new();
        klv(&mut f, &HEADER_PP, &pack(0, 0, 0));
        let footer_at = f.len() as u64;
        f.clear();
        klv(&mut f, &HEADER_PP, &pack(footer_at, 0, 0));
        klv(&mut f, &FOOTER_PP, &footer);
        f
    }

    #[test]
    fn counts_that_fit_their_value() {
        assert!(batch_fits(&pack(0, 0, 0)));
        let mut one = pack(0, 0, 1);
        assert!(!batch_fits(&one));
        one.extend_from_slice(&[0u8; 16]);
        assert!(batch_fits(&one));
        assert!(!batch_fits(&pack(0, 0, u32::MAX)));
        assert!(primer_fits(&primer(0)));
        assert!(!primer_fits(&primer(1)));
        assert!(!primer_fits(&primer(u32::MAX)));
        // Too short to hold a count: the parsers reject these unaided.
        assert!(batch_fits(&[0u8; 40]));
        assert!(primer_fits(&[0u8; 2]));
    }

    /// A header partition pack whose batch claims four billion essence
    /// container labels made the RegXML conversion reserve 64 GiB.
    #[test]
    fn huge_essence_container_batch_is_refused() {
        let mut f = Vec::new();
        klv(&mut f, &HEADER_PP, &pack(0, 0, u32::MAX));
        assert!(refused(f).contains("more essence containers"));
    }

    /// The same in the footer partition pack, reached from the header's
    /// footer offset.
    #[test]
    fn huge_batch_in_the_footer_is_refused() {
        let f = with_footer(pack(0, 0, u32::MAX));
        assert!(refused(f).contains("more essence containers"));
    }

    /// A primer pack claiming four billion entries in an 8-byte value.
    #[test]
    fn huge_primer_count_is_refused() {
        let mut f = with_footer(pack(0, 100, 0));
        klv(&mut f, &PRIMER_KEY, &primer(u32::MAX));
        assert!(refused(f).contains("primer pack claims"));

        let mut f = Vec::new();
        klv(&mut f, &HEADER_PP, &pack(0, 100, 0));
        klv(&mut f, &PRIMER_KEY, &primer(u32::MAX));
        let err = parse_mxf_to_regxml_from_reader(&mut Cursor::new(f), header_only()).unwrap_err();
        assert!(err.to_string().contains("primer pack claims"));
    }

    /// The Random Index Pack the footer is looked up in, when the header
    /// gives no footer offset, declares a length past the end of the file.
    #[test]
    fn rip_past_the_end_of_the_file_is_refused() {
        let mut f = Vec::new();
        klv(&mut f, &HEADER_PP, &pack(0, 0, 0));
        f.extend_from_slice(&SET);
        f.extend_from_slice(&[0x83, 0x10, 0x00, 0x00]);
        f.extend_from_slice(&24u32.to_be_bytes());
        assert!(refused(f.clone()).contains("past the end"));
        assert!(crate::mxf::essence_component::raw_sets(&mut Cursor::new(f)).is_none());
    }

    /// Header metadata beyond the bound is refused, not read.
    #[test]
    fn oversized_header_metadata_is_refused() {
        let mut f = Vec::new();
        klv(&mut f, &HEADER_PP, &pack(0, 0, 0));
        klv(&mut f, &PRIMER_KEY, &primer(0));
        klv(
            &mut f,
            &SET,
            &vec![0u8; MAX_HEADER_METADATA_LEN as usize + 1],
        );
        let err = parse_mxf_to_regxml_from_reader(&mut Cursor::new(f), header_only()).unwrap_err();
        assert!(err.to_string().contains("header metadata is larger"));
    }

    /// Packs whose counts fit pass the check.
    #[test]
    fn fitting_counts_pass() {
        let mut f = with_footer(pack(0, 100, 0));
        klv(&mut f, &PRIMER_KEY, &primer(0));
        klv(&mut f, &SET, &[0u8; 20]);
        let mut r = Cursor::new(f);
        for target in [
            PartitionTarget::Header,
            PartitionTarget::Footer,
            PartitionTarget::Auto,
        ] {
            assert_eq!(check_regxml_input(&mut r, target).map(|_| ()), Ok(()));
        }
    }

    /// A Header Byte Count of 0 runs the walk on over every KLV of the
    /// essence: the values named to be skipped stop at [`MAX_DROPPED`],
    /// and the conversion reads the rest.
    #[test]
    fn dropped_values_are_capped() {
        const ESSENCE: [u8; 16] = [
            0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x15, 0x01,
            0x05, 0x00,
        ];
        let mut f = Vec::new();
        klv(&mut f, &HEADER_PP, &pack(0, 0, 0));
        klv(&mut f, &PRIMER_KEY, &primer(0));
        klv(&mut f, &SET, &[0u8; 20]);
        for _ in 0..MAX_DROPPED * 3 {
            klv(&mut f, &ESSENCE, &[0u8; DROPPED_VALUE_MIN as usize]);
        }
        let dropped =
            check_regxml_input(&mut Cursor::new(f.clone()), PartitionTarget::Header).unwrap();
        assert_eq!(dropped.len(), MAX_DROPPED);
        // The conversion reads the values past the cap and ends as it does
        // on the header metadata alone (this one has no root object).
        let convert = |f: Vec<u8>| {
            parse_mxf_to_regxml_from_reader(&mut Cursor::new(f), header_only())
                .map_err(|e| e.to_string())
        };
        let header_len = f.len() - MAX_DROPPED * 3 * (21 + DROPPED_VALUE_MIN as usize);
        assert_eq!(convert(f.clone()), convert(f[..header_len].to_vec()));
    }
}
