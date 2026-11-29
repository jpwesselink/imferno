//! Crash inputs found by the fuzz targets in `fuzz/`, replayed as ordinary
//! tests so `cargo test` (and not only a nightly fuzz run) catches a
//! regression. Each helper does exactly what its fuzz target does.

/// Mirrors `fuzz/fuzz_targets/parse_xml.rs`.
fn run_parse_xml_target(xml: &str) {
    let _ = imferno_core::assetmap::parse_assetmap(xml);
    let _ = imferno_core::assetmap::parse_pkl(xml);
    let _ = imferno_core::assetmap::parse_opl(xml);
    let _ = imferno_core::assetmap::volindex::parse_volindex(xml);
    let _ = imferno_core::scm::parse_scm(xml);
    if let Ok(cpl) = imferno_core::cpl::parse_cpl(xml) {
        let _ = imferno_core::validation::validate_cpl(&cpl);
        let _ = imferno_core::xsd::validate_parsed_cpl(&cpl);
    }
}

/// Nightly fuzz run of 2026-11-29: a mutated ST 2067-3:2013 CPL whose
/// TransferCharacteristic UL holds a U+FEFF. `SmpteUl::parse` checked the
/// byte length (32) and then sliced the `str` at byte offsets, panicking
/// with "byte index 20 is not a char boundary; it is inside '\u{feff}'".
#[test]
fn parse_xml_crash_43e647a2_ul_with_multibyte_char() {
    run_parse_xml_target(include_str!("fixtures/fuzz/parse_xml-crash-43e647a2.xml"));
}

/// The same fault in an otherwise well-formed CPL: it parses, and the bad
/// UL is kept verbatim as `TransferCharacteristic::Unknown`, which the
/// ST 2067-21 layer reports as TransferCharacteristicUnknown. Not a panic,
/// and not silently mapped to a known characteristic.
#[test]
fn transfer_characteristic_ul_with_multibyte_char_is_kept_as_unknown() {
    use imferno_core::cpl::types::TransferCharacteristic;

    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-data/Application2Extended/",
        "CPL_BLACKL_202_1080p_REC709_178_ENG_fe8cf2f4-1bcd-4145-8f72-6775af4038c4.xml"
    );
    let good = "urn:smpte:ul:060e2b34.0401.0101.04010101.01020000";
    let bad = "urn:smpte:ul:060e2b34.0401.0101.04\u{feff}101.01020000";
    let xml = std::fs::read_to_string(path).unwrap();
    assert!(xml.contains(good));
    let xml = xml.replace(good, bad);

    run_parse_xml_target(&xml);

    let cpl = imferno_core::cpl::parse_cpl(&xml).expect("well-formed CPL parses");
    let tcs: Vec<_> = cpl
        .essence_descriptor_list
        .iter()
        .flat_map(|l| &l.essence_descriptors)
        .filter_map(|ed| ed.cdci_descriptor.as_ref()?.transfer_characteristic.clone())
        .collect();
    assert_eq!(tcs, vec![TransferCharacteristic::Unknown(bad.to_string())]);
}
