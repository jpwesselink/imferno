//! Track Files built to make the MXF parsers allocate or write far more
//! than the file holds. `smpte-mxf` and `regxml` refuse them on their own
//! (since regxmllib 0.2.2); these tests keep it that way.

use std::io::Cursor;

use crate::mxf::metadata::{
    parse_mxf_to_regxml_from_reader, parse_mxf_to_regxml_with_partition_fallback_from_reader,
};
use regxml::{MxfFragmentOptions, PartitionTarget, RootMode};

/// Closed complete header partition pack key (ST 377-1 Table 5).
const HEADER_PP: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x02, 0x04, 0x00,
];
/// Closed complete footer partition pack key.
const FOOTER_PP: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x04, 0x04, 0x00,
];
/// Primer pack key (ST 377-1 Table 13).
const PRIMER_KEY: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x05, 0x01, 0x00,
];
/// A local set key (Preface).
const SET: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x53, 0x01, 0x01, 0x0d, 0x01, 0x01, 0x01, 0x01, 0x01, 0x2f, 0x00,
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

/// A header partition pack and a footer partition pack with `footer` as
/// its value, the header pointing at the footer.
fn with_footer(footer: Vec<u8>) -> Vec<u8> {
    let mut f = Vec::new();
    klv(&mut f, &HEADER_PP, &pack(0, 0, 0));
    let footer_at = f.len() as u64;
    f.clear();
    klv(&mut f, &HEADER_PP, &pack(footer_at, 0, 0));
    klv(&mut f, &FOOTER_PP, &footer);
    f
}

/// A header partition pack whose batch claims four billion essence
/// container labels made the RegXML conversion reserve 64 GiB.
#[test]
fn huge_essence_container_batch_is_refused() {
    let mut f = Vec::new();
    klv(&mut f, &HEADER_PP, &pack(0, 0, u32::MAX));
    refused(f);
}

/// The same in the footer partition pack, reached from the header's
/// footer offset.
#[test]
fn huge_batch_in_the_footer_is_refused() {
    refused(with_footer(pack(0, 0, u32::MAX)));
}

/// A primer pack claiming four billion entries in an 8-byte value.
#[test]
fn huge_primer_count_is_refused() {
    let mut f = with_footer(pack(0, 100, 0));
    klv(&mut f, &PRIMER_KEY, &primer(u32::MAX));
    refused(f);

    let mut f = Vec::new();
    klv(&mut f, &HEADER_PP, &pack(0, 100, 0));
    klv(&mut f, &PRIMER_KEY, &primer(u32::MAX));
    parse_mxf_to_regxml_from_reader(&mut Cursor::new(f), header_only()).unwrap_err();
}

/// The Random Index Pack the footer is looked up in, when the header gives
/// no footer offset, declares a length past the end of the file.
#[test]
fn rip_past_the_end_of_the_file_is_refused() {
    let mut f = Vec::new();
    klv(&mut f, &HEADER_PP, &pack(0, 0, 0));
    f.extend_from_slice(&SET);
    f.extend_from_slice(&[0x83, 0x10, 0x00, 0x00]);
    f.extend_from_slice(&24u32.to_be_bytes());
    refused(f.clone());
    assert!(crate::mxf::essence_component::raw_sets(&mut Cursor::new(f)).is_none());
}

/// A set that declares a value of 4 GiB in a file of a few bytes.
#[test]
fn value_longer_than_the_file_is_refused() {
    let mut f = Vec::new();
    klv(&mut f, &HEADER_PP, &pack(0, 0, 0));
    klv(&mut f, &PRIMER_KEY, &primer(0));
    f.extend_from_slice(&SET);
    f.push(0x84);
    f.extend_from_slice(&u32::MAX.to_be_bytes());
    f.extend_from_slice(&[0u8; 32]);
    parse_mxf_to_regxml_from_reader(&mut Cursor::new(f.clone()), header_only()).unwrap_err();
    refused(f);
}
