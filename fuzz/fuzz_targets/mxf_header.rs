//! MXF header parsing on arbitrary bytes: KLV keys, BER lengths and the
//! partition pack. Binary length fields are where out-of-bounds reads and
//! huge allocations come from. The partition layout checks (RIP, partition
//! packs, index table segments) and the essence readers of the plug-in
//! checks read the same kind of fields, as do the ST 2067-5 partition
//! checks (the index tables against the durations, the essence element
//! walk with the Source Key of encrypted triplets among them) and the ACES
//! Target Frame walkers (TIFF directories, PNG chunks).
//! The ST 377-1 header metadata structure checks (Primer Pack first, the
//! local sets of the header and footer partitions) and the partition pack
//! offset checks read the same fields without the RegXML, and so does the
//! reader of the first encrypted triplets (ST 2067-2 §5.2.4), with the
//! ST 429-6 checks on those triplets and on the partition packs, the
//! frame integrity MIC (which hashes the triplet bytes the lengths point
//! to) and the length field check of Wave Clip-Wrapped elements.
//! The header metadata checks of ST 2067-5 (descriptive metadata frameworks
//! and schemes among them) get the bytes as RegXML. The bytes also go
//! through the RegXML conversion of the header metadata, as package
//! validation runs it, whose parsers reserve memory for the counts the
//! partition and primer packs declare.
#![no_main]

use std::io::Cursor;
use std::path::Path;

use imferno_core::catalogue::st2067_2::St2067_2Edition;
use imferno_core::catalogue::st2067_5::St2067_5Edition;
use imferno_core::catalogue::st377_1::St377_1Edition;
use imferno_core::catalogue::st429_6::St429_6Edition;
use imferno_core::mxf::aces::check_aces_track_file;
use imferno_core::mxf::encryption::{
    check_encrypted_header, check_encrypted_triplets, check_frame_integrity_key,
};
use imferno_core::mxf::essence_component::{
    check_durations, check_header_metadata, check_header_sets, raw_sets,
};
use imferno_core::mxf::isxd_essence::check_isxd_essence;
use imferno_core::mxf::metadata::{
    parse_mxf_to_regxml_from_reader, parse_mxf_to_regxml_with_partition_fallback_from_reader,
};
use imferno_core::mxf::partitions::{
    check_essence_component, check_partition_packs, check_partitions, check_wave_clip_lengths,
    essence_klvs, first_encrypted_triplets, first_essence_element, first_essence_keys,
    generic_streams, index_summary, indexed_edit_units, partition_essence_containers,
    starts_with_encrypted_triplet,
};
use libfuzzer_sys::fuzz_target;
use regxml::{MxfFragmentOptions, PartitionTarget, RootMode};

/// RegXML naming an ISXD descriptor, so that the essence check runs.
const ISXD: &str = "<r1:ISXDDataEssenceDescriptor><r2:NamespaceURI>urn:a</r2:NamespaceURI>\
    </r1:ISXDDataEssenceDescriptor>";

/// RegXML naming the ACES frame-wrapped essence container and Target
/// Frames in the first Generic Stream partitions, so that the ACES checks
/// and the TIFF and PNG walkers run.
const ACES: &str = "<r1:RGBADescriptor><r1:EssenceContainer>urn:smpte:ul:060e2b34.0401010d.\
    0d010301.02190100</r1:EssenceContainer><r1:SubDescriptors>\
    <r1:TargetFrameSubDescriptor><r1:TargetFrameEssenceStreamID>1</r1:TargetFrameEssenceStreamID>\
    <r1:MediaType>image/tiff</r1:MediaType></r1:TargetFrameSubDescriptor>\
    <r1:TargetFrameSubDescriptor><r1:TargetFrameEssenceStreamID>2</r1:TargetFrameEssenceStreamID>\
    <r1:MediaType>image/png</r1:MediaType></r1:TargetFrameSubDescriptor>\
    <r1:TargetFrameSubDescriptor><r1:TargetFrameEssenceStreamID>3</r1:TargetFrameEssenceStreamID>\
    <r1:MediaType>image/tiff</r1:MediaType></r1:TargetFrameSubDescriptor>\
    </r1:SubDescriptors></r1:RGBADescriptor>";

fuzz_target!(|data: &[u8]| {
    let mut reader = Cursor::new(data);
    for root in [RootMode::Preface, RootMode::EssenceDescriptor] {
        let _ = parse_mxf_to_regxml_with_partition_fallback_from_reader(&mut reader, root);
    }
    let header = MxfFragmentOptions {
        partition: PartitionTarget::Header,
        ..Default::default()
    };
    let _ = parse_mxf_to_regxml_from_reader(&mut reader, header);
    let _ = imferno_core::mxf::parse_mxf_header_info_from_reader(&mut reader);
    let _ = check_partitions(&mut reader, Path::new("fuzz.mxf"), St2067_2Edition::V2020);
    let _ = check_partition_packs(&mut reader, Path::new("fuzz.mxf"), St377_1Edition::V2019);
    let _ = check_header_sets(&mut reader, Path::new("fuzz.mxf"), St377_1Edition::V2019);
    let _ = first_essence_element(&mut reader);
    let triplets = first_encrypted_triplets(&mut reader).unwrap_or_default();
    let _ = check_frame_integrity_key(
        &mut reader,
        &triplets,
        Path::new("fuzz.mxf"),
        St2067_2Edition::V2020,
    );
    let packs = partition_essence_containers(&mut reader).unwrap_or_default();
    let _ = starts_with_encrypted_triplet(&mut reader);
    let _ = check_wave_clip_lengths(
        &mut reader,
        Path::new("fuzz.mxf"),
        St2067_2Edition::V2020,
        Some(4),
    );
    let _ = index_summary(&mut reader);
    let _ = essence_klvs(&mut reader);
    let _ = check_isxd_essence(&mut reader, ISXD, Path::new("fuzz.mxf"));
    let _ = check_essence_component(&mut reader, Path::new("fuzz.mxf"), St2067_5Edition::V2020, None);
    let _ = generic_streams(&mut reader);
    let _ = first_essence_keys(&mut reader);
    let _ = check_aces_track_file(ACES, &mut reader, Path::new("fuzz.mxf"));
    let indexed = indexed_edit_units(&mut reader);
    let regxml = String::from_utf8_lossy(data);
    let raw = raw_sets(&mut reader);
    let _ = check_encrypted_header(
        &regxml,
        &packs,
        Path::new("fuzz.mxf"),
        St429_6Edition::V2006,
    );
    let _ = check_encrypted_triplets(
        &regxml,
        &triplets,
        Path::new("fuzz.mxf"),
        St429_6Edition::V2006,
    );
    let _ = check_header_metadata(
        &regxml,
        raw.as_ref(),
        Path::new("fuzz.mxf"),
        St2067_5Edition::V2020,
    );
    let _ = check_durations(
        &regxml,
        indexed,
        Path::new("fuzz.mxf"),
        St2067_5Edition::V2020,
    );
});
