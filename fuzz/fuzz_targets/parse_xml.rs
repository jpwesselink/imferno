//! Every public XML parser must return `Ok` or `Err` for any input — never
//! panic. Release builds use `panic = "abort"`, so a parser panic takes down
//! the host process (CLI, Node via NAPI, or the browser's WASM module).
//!
//! Each input is fed to all parsers; the seed corpus holds real ASSETMAP,
//! PKL, CPL, OPL, VOLINDEX and SCM documents, so mutations of one document
//! type also probe how the other parsers handle near-miss XML. The reading
//! of the TTML timing model (ST 2067-2 §6.3.3) gets the same input as a
//! timed text document, and a CPL's EssenceDescriptors are compared with
//! themselves as Track File descriptors (ST 2067-2 §6.8, §6.2.1). The
//! timed text document checks (ST 2067-2 §5.4, the IMSC constraints of
//! §5.4.2 among them) read the input as a document under an IMSC Image
//! Profile descriptor, and the audio label checks (§5.3, ST 2067-8 Table 8
//! of §5.3.6.6, the ST 382 descriptor items) read it as RegXML.
#![no_main]

use std::path::Path;

use imferno_core::catalogue::st2067_2::St2067_2Edition;
use imferno_core::catalogue::st377_4::St377_4Edition;
use libfuzzer_sys::fuzz_target;

/// RegXML of a timed text descriptor under the IMSC 1.1 Image Profile.
const TIMED_TEXT: &str = "<r1:DCTimedTextDescriptor><r2:NamespaceURI>\
    http://www.w3.org/ns/ttml/profile/imsc1.1/image</r2:NamespaceURI></r1:DCTimedTextDescriptor>";

fuzz_target!(|data: &[u8]| {
    let Ok(xml) = std::str::from_utf8(data) else {
        return;
    };
    let _ = imferno_core::assetmap::parse_assetmap(xml);
    let _ = imferno_core::assetmap::parse_pkl(xml);
    let _ = imferno_core::assetmap::parse_opl(xml);
    let _ = imferno_core::assetmap::volindex::parse_volindex(xml);
    let _ = imferno_core::scm::parse_scm(xml);
    let _ = imferno_core::mxf::ttml_timing::timing(xml);
    imferno_core::mxf::core_track_file::fuzz(xml);
    for ed in [
        St2067_2Edition::V2013,
        St2067_2Edition::V2016,
        St2067_2Edition::V2020,
    ] {
        let _ = imferno_core::mxf::ttml::check_timed_text_document(
            data,
            TIMED_TEXT,
            Path::new("fuzz.mxf"),
            ed,
        );
        let _ = imferno_core::mxf::ttml_model::summary(data, TIMED_TEXT, ed);
    }
    let _ = imferno_core::mxf::audio_mca::check_audio_mca(
        xml,
        Path::new("fuzz.mxf"),
        St2067_2Edition::V2020,
        St377_4Edition::V2021,
    );
    if let Ok(cpl) = imferno_core::cpl::parse_cpl(xml) {
        // Semantic + schema validation of whatever parsed.
        let _ = imferno_core::validation::validate_cpl(&cpl);
        let _ = imferno_core::xsd::validate_parsed_cpl(&cpl);
    }
});
