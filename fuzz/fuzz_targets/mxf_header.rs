//! MXF header parsing on arbitrary bytes: KLV keys, BER lengths and the
//! partition pack. Binary length fields are where out-of-bounds reads and
//! huge allocations come from. The partition layout checks (RIP, partition
//! packs, index table segments) and the essence readers of the plug-in
//! checks read the same kind of fields.
#![no_main]

use std::io::Cursor;
use std::path::Path;

use imferno_core::catalogue::st2067_2::St2067_2Edition;
use imferno_core::mxf::isxd_essence::check_isxd_essence;
use imferno_core::mxf::partitions::{
    check_partitions, essence_klvs, first_essence_element, index_summary,
};
use libfuzzer_sys::fuzz_target;

/// RegXML naming an ISXD descriptor, so that the essence check runs.
const ISXD: &str = "<r1:ISXDDataEssenceDescriptor><r2:NamespaceURI>urn:a</r2:NamespaceURI>\
    </r1:ISXDDataEssenceDescriptor>";

fuzz_target!(|data: &[u8]| {
    let mut reader = Cursor::new(data);
    let _ = imferno_core::mxf::parse_mxf_header_info_from_reader(&mut reader);
    let _ = check_partitions(&mut reader, Path::new("fuzz.mxf"), St2067_2Edition::V2020);
    let _ = first_essence_element(&mut reader);
    let _ = index_summary(&mut reader);
    let _ = essence_klvs(&mut reader);
    let _ = check_isxd_essence(&mut reader, ISXD, Path::new("fuzz.mxf"));
});
