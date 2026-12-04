use super::*;

const NS: &str = r#"xmlns:r1="http://www.smpte-ra.org/reg/395/2014/13/1/aaf" xmlns:r2="http://www.smpte-ra.org/reg/335/2012" xmlns:r3="http://www.smpte-ra.org/reg/2003/2012""#;

const LINK: &str = "urn:uuid:28248a74-d311-4659-ad28-4570da8aa405";

fn label(link: &str, extra: &str) -> String {
    format!(
        "<r1:MGASoundfieldGroupLabelSubDescriptor>\
           <r2:MCALabelDictionaryID>{MGA_SOUNDFIELD_UL}</r2:MCALabelDictionaryID>\
           <r2:MCALinkID>{link}</r2:MCALinkID>\
           <r2:MCATagSymbol>MGASf</r2:MCATagSymbol>\
           <r2:MCATagName>MGA Soundfield</r2:MCATagName>\
           <r2:MCATitle>Default</r2:MCATitle>\
           <r2:MCATitleVersion>n/a</r2:MCATitleVersion>\
           <r2:MCAContent>PRM</r2:MCAContent>\
           <r2:MCAUseClass>FCMP</r2:MCAUseClass>\
           <r2:MGAMetadataSectionLinkID>{LINK}</r2:MGAMetadataSectionLinkID>\
           {extra}\
         </r1:MGASoundfieldGroupLabelSubDescriptor>"
    )
}

fn section(link: &str, index: u8, identifier: u8, ul: &str) -> String {
    format!(
        "<r1:MGAAudioMetadataSubDescriptor>\
           <r2:MGALinkID>{link}</r2:MGALinkID>\
           <r2:MGAAudioMetadataIndex>{index}</r2:MGAAudioMetadataIndex>\
           <r2:MGAAudioMetadataIdentifier>{identifier}</r2:MGAAudioMetadataIdentifier>\
           <r2:MGAAudioMetadataPayloadULArray><r3:AUID>{ul}</r3:AUID></r2:MGAAudioMetadataPayloadULArray>\
         </r1:MGAAudioMetadataSubDescriptor>"
    )
}

const SADM_SUB: &str = "<r1:SADMAudioMetadataSubDescriptor>\
       <r2:SADMMetadataSectionLinkID>urn:uuid:28248a74-d311-4659-ad28-4570da8aa405</r2:SADMMetadataSectionLinkID>\
       <r2:SADMProfileLevelULBatch><r3:AUID>urn:smpte:ul:060e2b34.04010101.0e210101.01010101</r3:AUID></r2:SADMProfileLevelULBatch>\
     </r1:SADMAudioMetadataSubDescriptor>";

/// RegXML of an MGA S-ADM Track File: `subs` are the SubDescriptors,
/// `items` replace the descriptor items.
fn regxml(subs: &str, items: &str) -> String {
    format!(
        r#"<r1:Preface {NS}><r2:ContentStorageObject><r1:ContentStorage><r2:Packages>
          <r1:MaterialPackage><r2:PackageTracks><r1:TimelineTrack><r2:TrackID>2</r2:TrackID><r2:EditRate>25/1</r2:EditRate></r1:TimelineTrack></r2:PackageTracks></r1:MaterialPackage>
          <r1:SourcePackage><r2:PackageTracks><r1:TimelineTrack><r2:TrackID>2</r2:TrackID><r2:EditRate>50/1</r2:EditRate></r1:TimelineTrack></r2:PackageTracks>
          <r2:EssenceDescription><r1:MGASoundEssenceDescriptor>
            <r2:SubDescriptors>{subs}</r2:SubDescriptors>
            <r2:LinkedTrackID>2</r2:LinkedTrackID>
            {items}
          </r1:MGASoundEssenceDescriptor></r2:EssenceDescription></r1:SourcePackage>
        </r2:Packages></r1:ContentStorage></r2:ContentStorageObject></r1:Preface>"#
    )
}

const GOOD_ITEMS: &str =
    "<r2:ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0d010301.02250200</r2:ContainerFormat>\
     <r2:AudioSampleRate>48000/1</r2:AudioSampleRate>\
     <r2:ChannelCount>5</r2:ChannelCount>\
     <r2:QuantizationBits>24</r2:QuantizationBits>\
     <r2:SoundCompression>urn:smpte:ul:060e2b34.0401010d.04020201.02010000</r2:SoundCompression>\
     <r2:ReferenceAudioAlignmentLevel>-20</r2:ReferenceAudioAlignmentLevel>\
     <r2:ReferenceImageEditRate>25/1</r2:ReferenceImageEditRate>";

fn good_subs() -> String {
    format!(
        "<r1:ContainerConstraintsSubDescriptor/>{}{SADM_SUB}{}",
        section(LINK, 1, 2, SADM_PAYLOAD_UL),
        label(
            "urn:uuid:46034060-e93c-4b9a-8a32-82af42e6ccd3",
            "<r2:ADMAudioProgrammeID>APR_1001</r2:ADMAudioProgrammeID>"
        )
    )
}

fn names(xml: &str) -> Vec<String> {
    let h = read_header(xml).expect("header");
    let mut v: Vec<String> = check_sadm_track_file(&h, Path::new("a.mxf"))
        .into_iter()
        .map(|i| i.code)
        .collect();
    v.sort();
    v
}

#[test]
fn a_compliant_track_file_has_no_findings() {
    let xml = regxml(&good_subs(), GOOD_ITEMS);
    assert_eq!(names(&xml), Vec::<String>::new());
    let h = read_header(&xml).unwrap();
    assert_eq!(h.edit_rate.as_deref(), Some("50/1"));
    assert!(check_sadm_mode_a(&h, Path::new("a.mxf")).is_none());
}

fn has(codes: &[String], name: &str) -> bool {
    codes.iter().any(|c| c.ends_with(&format!("/{name}")))
}

#[test]
fn descriptor_items_are_checked() {
    let items = GOOD_ITEMS
        .replace("48000/1", "44100/1")
        .replace(">24<", ">16<")
        .replace("02250200", "02250100")
        .replace("04020201.02010000", "04020201.02000000")
        .replace(
            "<r2:ReferenceImageEditRate>25/1</r2:ReferenceImageEditRate>",
            "",
        );
    let codes = names(&regxml(&good_subs(), &items));
    for n in [
        "TrackFileAudioSampleRate",
        "TrackFileQuantizationBits",
        "TrackFileNotClipWrapped",
        "TrackFileSoundCompression",
        "TrackFileReferenceItemMissing",
    ] {
        assert!(has(&codes, n), "{n}: {codes:?}");
    }
}

#[test]
fn sections_and_sadm_subdescriptors_are_checked() {
    let other = "urn:smpte:ul:060e2b34.04010101.0e210202.02020202";
    let two = "urn:uuid:0e1b4f41-1111-4c6c-9c5c-111111111111";
    let lab = label(
        "urn:uuid:46034060-e93c-4b9a-8a32-82af42e6ccd3",
        "<r2:ADMAudioProgrammeID>A</r2:ADMAudioProgrammeID>",
    );
    // S-ADM section at index 2 behind another section.
    let subs = format!(
        "<r1:ContainerConstraintsSubDescriptor/>{}{}{SADM_SUB}{lab}",
        section(LINK, 2, 2, SADM_PAYLOAD_UL),
        section(two, 1, 3, other)
    );
    let codes = names(&regxml(&subs, GOOD_ITEMS));
    assert!(has(&codes, "SADMSectionNotFirst"), "{codes:?}");
    assert!(
        has(&codes, "SoundfieldGroupLabelForSupplementalSection"),
        "{codes:?}"
    );
    // No S-ADM section; identifier 1 used.
    let subs = format!(
        "<r1:ContainerConstraintsSubDescriptor/>{}{SADM_SUB}{lab}",
        section(LINK, 1, 1, other)
    );
    let codes = names(&regxml(&subs, GOOD_ITEMS));
    for n in [
        "SADMSectionCount",
        "AudioMetadataPackUsed",
        "SADMSubDescriptorMismatch",
    ] {
        assert!(has(&codes, n), "{n}: {codes:?}");
    }
    // Two S-ADM sections, wrong identifier on one; no SADM subdescriptor.
    let subs = format!(
        "<r1:ContainerConstraintsSubDescriptor/>{}{}{lab}",
        section(LINK, 1, 2, SADM_PAYLOAD_UL),
        section(two, 2, 2, SADM_PAYLOAD_UL)
    );
    let codes = names(&regxml(&subs, GOOD_ITEMS));
    assert!(has(&codes, "SADMSectionCount"), "{codes:?}");
    assert!(has(&codes, "SADMSubDescriptorMismatch"), "{codes:?}");
    // One S-ADM section with identifier 3.
    let subs = format!(
        "<r1:ContainerConstraintsSubDescriptor/>{}{SADM_SUB}{lab}",
        section(LINK, 1, 3, SADM_PAYLOAD_UL)
    );
    assert!(has(
        &names(&regxml(&subs, GOOD_ITEMS)),
        "SADMSectionIdentifier"
    ));
}

#[test]
fn labels_are_checked() {
    let bad = label("urn:uuid:1", "<r2:MCAChannelID>1</r2:MCAChannelID>")
        .replace(">MGASf<", ">PCMSf<")
        .replace("<r2:MCATagName>MGA Soundfield</r2:MCATagName>", "")
        .replace("<r2:MCAUseClass>FCMP</r2:MCAUseClass>", "");
    let subs = format!(
        "{}{SADM_SUB}{bad}<r1:AudioChannelLabelSubDescriptor/>",
        section(LINK, 1, 2, SADM_PAYLOAD_UL)
    );
    let codes = names(&regxml(&subs, GOOD_ITEMS));
    for n in [
        "ContainerConstraintsSubDescriptorMissing",
        "SoundfieldGroupLabelValue",
        "MCATagNameMissing",
        "MCAChannelIDPresent",
        "SoundfieldGroupLabelItemMissing",
        "ForbiddenMCASubDescriptor",
    ] {
        assert!(has(&codes, n), "{n}: {codes:?}");
    }
    // An ST 377-42 label needs the 'sg' prefix only.
    let sg = label("urn:uuid:2", "")
        .replace(
            MGA_SOUNDFIELD_UL,
            "urn:smpte:ul:060e2b34.0401010d.03020230.01010000",
        )
        .replace(">MGASf<", ">sg60HT<")
        .replace(">MGA Soundfield<", ">6.0 Height<");
    let subs = good_subs().replace(
        "</r1:SADMAudioMetadataSubDescriptor>",
        &format!("</r1:SADMAudioMetadataSubDescriptor>{sg}"),
    );
    assert!(!has(
        &names(&regxml(&subs, GOOD_ITEMS)),
        "SoundfieldGroupLabelValue"
    ));
}

#[test]
fn operational_mode_a_items() {
    let subs = good_subs().replace(
        "<r2:ADMAudioProgrammeID>APR_1001</r2:ADMAudioProgrammeID>",
        "<r2:ADMAudioObjectID>AO_1</r2:ADMAudioObjectID>",
    );
    let h = read_header(&regxml(&subs, GOOD_ITEMS)).unwrap();
    let i = check_sadm_mode_a(&h, Path::new("a.mxf")).expect("finding");
    assert!(i.code.ends_with("/OperationalModeALabelItems"));
}

#[test]
fn a_wave_file_is_not_mga_and_adm_rules_apply() {
    let xml = regxml("<r1:AudioChannelLabelSubDescriptor/>", GOOD_ITEMS)
        .replace("MGASoundEssenceDescriptor", "WAVEPCMDescriptor");
    let h = read_header(&xml).unwrap();
    let codes: Vec<String> = check_sadm_track_file(&h, Path::new("a.mxf"))
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(has(&codes, "TrackFileNotMGA"), "{codes:?}");
    let codes: Vec<String> = check_adm_track_file(&h, Path::new("a.mxf"))
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(has(&codes, "TrackFileChannelAssignment"), "{codes:?}");
    assert!(has(&codes, "ForbiddenMCASubDescriptor"), "{codes:?}");
    let ok = xml.replace(
        "<r2:LinkedTrackID>",
        &format!("<r2:ChannelAssignment>{ADM_CONTENT_FRAMEWORK_UL}</r2:ChannelAssignment><r2:LinkedTrackID>"),
    ).replace("<r1:AudioChannelLabelSubDescriptor/>", "");
    assert!(check_adm_track_file(&read_header(&ok).unwrap(), Path::new("a.mxf")).is_empty());
    let mga = read_header(&regxml(&good_subs(), GOOD_ITEMS)).unwrap();
    let codes: Vec<String> = check_adm_track_file(&mga, Path::new("a.mxf"))
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(has(&codes, "TrackFileNotWAVEPCM"), "{codes:?}");
}

#[test]
fn descriptor_differences_are_found() {
    let file = read_header(&regxml(&good_subs(), GOOD_ITEMS))
        .unwrap()
        .descriptor;
    assert!(crate::mxf::descriptor_compare::compare(&file, &file)
        .diffs
        .is_empty());
    let cpl = read_header(&regxml(
        &good_subs().replace("APR_1001", "APR_9"),
        &GOOD_ITEMS.replace(">24<", ">16<"),
    ))
    .unwrap()
    .descriptor;
    let d = crate::mxf::descriptor_compare::compare(&cpl, &file).diffs;
    assert_eq!(d.len(), 2, "{d:?}");
}

#[test]
fn cpl_descriptors_are_read_by_id() {
    let xml = format!(
        r#"<CompositionPlaylist {NS}><EssenceDescriptorList><EssenceDescriptor><Id>urn:uuid:AB</Id><r1:MGASoundEssenceDescriptor><r2:QuantizationBits>24</r2:QuantizationBits></r1:MGASoundEssenceDescriptor></EssenceDescriptor></EssenceDescriptorList></CompositionPlaylist>"#
    );
    let d = cpl_descriptors(&xml).unwrap();
    assert_eq!(d["ab"].value("QuantizationBits"), Some("24"));
}

#[test]
fn hostile_xml_is_bounded() {
    // Deep nesting beyond MAX_DEPTH, unbalanced, garbage, many nodes.
    let deep = format!(
        "{}{}",
        "<a>".repeat(MAX_DEPTH + 5),
        "</a>".repeat(MAX_DEPTH + 5)
    );
    assert!(subtrees(&deep, "a").is_none());
    assert!(subtrees("<SourcePackage><x></SourcePackage>", "SourcePackage").is_none());
    assert!(subtrees("<SourcePackage>", "SourcePackage").is_none());
    let many = format!(
        "<SourcePackage>{}</SourcePackage>",
        "<x/>".repeat(MAX_NODES + 1)
    );
    assert!(subtrees(&many, "SourcePackage").is_none());
    assert!(read_header("not xml at all <<<>>> &bogus;").is_none());
    assert_eq!(rational("1/0"), None);
    assert_eq!(rational("x"), None);
    assert_eq!(rational(" 48000 "), Some((48000, 1)));
    // Pseudo-random byte soup never panics.
    let mut seed: u32 = 0x1234_5678;
    let alphabet = b"<>/=\"' abcSourcePackageEssenceDescriptionSubDescriptors&;#x01";
    for _ in 0..500 {
        let mut s = String::new();
        for _ in 0..200 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            s.push(alphabet[(seed >> 16) as usize % alphabet.len()] as char);
        }
        if let Some(h) = read_header(&s) {
            let _ = check_sadm_track_file(&h, Path::new("x.mxf"));
            let _ = check_adm_track_file(&h, Path::new("x.mxf"));
        }
        let _ = cpl_descriptors(&s);
    }
}

const UMID_IMPORT: &str =
    "urn:smpte:umid:060a2b34.01010105.01010f20.13000000.11111111.11111111.11111111.11111111";
const UMID_FILE: &str =
    "urn:smpte:umid:060a2b34.01010105.01010f20.13000000.2d74e41a.176141d2.783ad3e5.ce3e3eb0";

/// `regxml` with the descriptor wrapped in a Multiple Descriptor.
fn multiple(xml: &str) -> String {
    xml.replace(
        "<r2:EssenceDescription><r1:MGASoundEssenceDescriptor>",
        "<r2:EssenceDescription><r1:MultipleDescriptor><r2:SampleRate>50/1</r2:SampleRate>\
         <r2:SubDescriptors><r1:ContainerConstraintsSubDescriptor/></r2:SubDescriptors>\
         <r2:FileDescriptors><r1:MGASoundEssenceDescriptor>",
    )
    .replace(
        "</r1:MGASoundEssenceDescriptor></r2:EssenceDescription>",
        "</r1:MGASoundEssenceDescriptor></r2:FileDescriptors></r1:MultipleDescriptor></r2:EssenceDescription>",
    )
}

#[test]
fn a_multiple_descriptor_is_compared_whole() {
    let h = read_header(&multiple(&regxml(&good_subs(), GOOD_ITEMS))).unwrap();
    assert_eq!(h.top.name, "MultipleDescriptor");
    assert_eq!(h.descriptor.name, "MGASoundEssenceDescriptor");
    // The CPL carries the Multiple Descriptor: nothing differs.
    let same = crate::mxf::descriptor_compare::compare(&h.top, &h.top);
    assert!(
        same.diffs.is_empty() && same.not_compared.is_empty(),
        "{same:?}"
    );
    // An inner item differing is found through the Multiple Descriptor.
    let cpl = read_header(&multiple(&regxml(
        &good_subs(),
        &GOOD_ITEMS.replace(">24<", ">16<"),
    )))
    .unwrap()
    .top;
    assert_eq!(
        crate::mxf::descriptor_compare::compare(&cpl, &h.top)
            .diffs
            .len(),
        1
    );
}

#[test]
fn the_top_level_file_package_is_read_not_the_first_source_package() {
    let xml = regxml(&good_subs(), GOOD_ITEMS)
        .replace(
            "<r1:MaterialPackage><r2:PackageTracks><r1:TimelineTrack>",
            &format!(
                "<r1:MaterialPackage><r2:PackageTracks><r1:TimelineTrack><r2:TrackSegment>\
                 <r1:SourceClip><r2:SourcePackageID>{UMID_FILE}</r2:SourcePackageID></r1:SourceClip>\
                 </r2:TrackSegment>"
            ),
        )
        .replace(
            "<r1:SourcePackage><r2:PackageTracks>",
            &format!(
                "<r1:SourcePackage><r2:PackageID>{UMID_IMPORT}</r2:PackageID>\
                 <r2:PackageTracks><r1:TimelineTrack><r2:TrackID>1</r2:TrackID>\
                 <r2:EditRate>1/1</r2:EditRate></r1:TimelineTrack></r2:PackageTracks>\
                 <r2:EssenceDescription><r1:ImportDescriptor/></r2:EssenceDescription>\
                 </r1:SourcePackage>\
                 <r1:SourcePackage><r2:PackageID>{UMID_FILE}</r2:PackageID><r2:PackageTracks>"
            ),
        );
    let h = read_header(&xml).unwrap();
    assert_eq!(h.descriptor.name, "MGASoundEssenceDescriptor");
    assert_eq!(h.edit_rate.as_deref(), Some("50/1"));
}

#[test]
fn items_named_by_another_register_version_are_not_compared() {
    let file = read_header(&regxml(&good_subs(), GOOD_ITEMS)).unwrap().top;
    // A CPL naming AudioSampleRate and MCATagSymbol differently.
    let cpl = read_header(&regxml(
        &good_subs().replace("MCATagSymbol>", "MCATagSymbolX>"),
        &GOOD_ITEMS.replace("AudioSampleRate>", "AudioSamplingRate>"),
    ))
    .unwrap()
    .top;
    let c = crate::mxf::descriptor_compare::compare(&cpl, &file);
    assert!(c.diffs.is_empty(), "{c:?}");
    assert_eq!(c.not_compared.len(), 2, "{c:?}");
    assert!(c.not_compared.iter().any(|n| n.contains("AudioSampleRate")));
    // A CPL lacking an item, all names known: a difference.
    let cpl = read_header(&regxml(
        &good_subs(),
        &GOOD_ITEMS.replace("<r2:QuantizationBits>24</r2:QuantizationBits>", ""),
    ))
    .unwrap()
    .top;
    let c = crate::mxf::descriptor_compare::compare(&cpl, &file);
    assert_eq!(c.diffs.len(), 1, "{c:?}");
    // A descriptor named by another register: not compared at all.
    let mut cpl = file.clone();
    cpl.name = "MGASoundEssenceDescriptorX".into();
    let c = crate::mxf::descriptor_compare::compare(&cpl, &file);
    assert!(c.diffs.is_empty() && c.not_compared.len() == 1, "{c:?}");
}

#[test]
fn a_label_without_dictionary_id_is_reported_as_such() {
    let subs = good_subs().replace(
        &format!("<r2:MCALabelDictionaryID>{MGA_SOUNDFIELD_UL}</r2:MCALabelDictionaryID>"),
        "",
    );
    let h = read_header(&regxml(&subs, GOOD_ITEMS)).unwrap();
    let found: Vec<ValidationIssue> = check_sadm_track_file(&h, Path::new("a.mxf"))
        .into_iter()
        .filter(|i| i.code.ends_with("/SoundfieldGroupLabelValue"))
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].message.contains("no label dictionary ID"),
        "{}",
        found[0].message
    );
}

#[test]
fn the_notice_is_narrowed_only_when_clause_5_ran_on_every_file() {
    use crate::validation::sadm::TRACK_FILES_CHECKED_203;
    assert!(!TRACK_FILES_CHECKED_203.contains("match them"));
    assert!(TRACK_FILES_CHECKED_203.contains("QuantizationBits"));
    let mga = read_header(&regxml(&good_subs(), GOOD_ITEMS)).unwrap();
    let wave = read_header(
        &regxml(&good_subs(), GOOD_ITEMS).replace("MGASoundEssenceDescriptor", "WAVEPCMDescriptor"),
    )
    .unwrap();
    assert!(sadm_checks_ran(&mga));
    assert!(!sadm_checks_ran(&wave));
    assert!(adm_checks_ran(&wave));
    assert!(!adm_checks_ran(&mga));
}

#[test]
fn electrospatial_formulation_when_present_is_15() {
    for (esf, bad) in [
        ("15", false),
        ("ElectroSpatialFormulation_MultiChannelMode", false),
        ("ElectroSpatialFormulation_TwoChannelMode", true),
        ("1", true),
    ] {
        let items = format!(
            "{GOOD_ITEMS}<r2:ElectrospatialFormulation>{esf}</r2:ElectrospatialFormulation>"
        );
        let codes = names(&regxml(&good_subs(), &items));
        assert_eq!(
            has(&codes, "TrackFileElectrospatialFormulation"),
            bad,
            "{esf}"
        );
    }
}

#[test]
fn the_index_table_is_present_and_random_access() {
    use crate::mxf::partitions::IndexSummary;
    let xml = regxml(&good_subs(), GOOD_ITEMS);
    let codes = |index: Option<IndexSummary>| {
        let mut h = read_header(&xml).unwrap();
        h.index = index;
        check_sadm_track_file(&h, Path::new("a.mxf"))
            .into_iter()
            .map(|i| i.code)
            .collect::<Vec<_>>()
    };
    let good = IndexSummary {
        segments: 1,
        entries: 2,
        ..Default::default()
    };
    assert!(codes(None).is_empty());
    assert!(codes(Some(good.clone())).is_empty());
    for bad in [
        IndexSummary::default(),
        IndexSummary {
            not_random_access: 1,
            ..good.clone()
        },
        IndexSummary {
            without_entries: 1,
            ..good
        },
    ] {
        assert_eq!(
            codes(Some(bad)),
            ["ST2067-203:2023:5.2/IndexTableRandomAccess"]
        );
    }
}
