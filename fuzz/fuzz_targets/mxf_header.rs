//! MXF header parsing on arbitrary bytes: KLV keys, BER lengths and the
//! partition pack. Binary length fields are where out-of-bounds reads and
//! huge allocations come from. The partition layout checks (RIP, partition
//! packs, index table segments) read the same kind of fields.
#![no_main]

use std::io::Cursor;
use std::path::Path;

use imferno_core::catalogue::st2067_2::St2067_2Edition;
use imferno_core::mxf::partitions::{check_partitions, first_essence_element};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut reader = Cursor::new(data);
    let _ = imferno_core::mxf::parse_mxf_header_info_from_reader(&mut reader);
    let _ = check_partitions(&mut reader, Path::new("fuzz.mxf"), St2067_2Edition::V2020);
    let _ = first_essence_element(&mut reader);
});
