//! Rule table: SMPTE ST 2067-2 (Core Constraints).
//!
//! Every row checked against the text of its edition (C1/C4).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{May, Shall, Should};
use crate::diagnostics::rule::{absent, checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-2 (Core Constraints) imferno knows.
    pub enum St2067_2Edition for Spec::St2067_2 {
        V2013 => "2013",
        V2016 => "2016",
        V2020 => "2020",
    }
}

type E = St2067_2Edition;

/// The package has no Packing List.
pub static NoPackingList: Rule<E> = Rule {
    name: "NoPackingList",
    category: Category::Structure,
    description: "The package has no Packing List: the Asset Map locates no asset that is a Packing List.",
    example: Some("ASSETMAP.xml in which no asset carries `<PackingList>true</PackingList>`, or only an MXF file does"),
    editions: &[
        checked(E::V2013, "7.1", Shall)
            .severity(Severity::Critical)
            .reason("Without a Packing List the package cannot be processed further.")
            .interpret("An IMP shall consist of one Packing List (ST 429-8). ST 2067-2:2013 references no edition of ST 429-9, so a 2013 package without one is reported here rather than under ST 429-9:2014 §6.3.", None),
        absent(E::V2016).verified().interpret("Not checked under this rule for a 2016 package: §7.2.1 also requires one IMF Packing List, but under the 2016 delivery (§8, ST 429-9:2014) an Asset Map that locates none is reported as ST429-9 AssetMapHasNoPackingList or PackingListFlagNotPkl.", None),
        absent(E::V2020).verified().interpret("Not checked under this rule for a 2020 package: §7.2 also requires one IMF Packing List, but under the 2020 delivery (§8, ST 429-9:2014) an Asset Map that locates none is reported as ST429-9 AssetMapHasNoPackingList or PackingListFlagNotPkl.", None),
    ],
};

/// No CPL assets found in the AssetMap.
pub static NoCpls: Rule<E> = Rule {
    name: "NoCpls",
    category: Category::Structure,
    description: "The package holds no Composition Playlist: an IMP consists of one Packing List and the assets it references, which need not include one.",
    example: Some(
        "ASSETMAP.xml with all assets flagged `<PackingList>true</PackingList>` and zero CPLs",
    ),
    editions: &[
        absent(E::V2013).verified(),
        checked(E::V2016, "7.2.1", Shall)
            .severity(Severity::Info)
            .reason("§7.2.1 defines an IMP as one Packing List and the assets it references and does not require a CPL among them; the Info only notes that this package holds none.")
            .interpret("Reported when the Packing Lists list no CPL and every XML asset they list was read as another IMF document.", None),
        checked(E::V2020, "7.2", Shall)
            .severity(Severity::Info)
            .reason("§7.2 defines an IMP as one Packing List and the assets it references and does not require a CPL among them; the Info only notes that this package holds none.")
            .interpret("Reported when the Packing Lists list no CPL and every XML asset they list was read as another IMF document.", None),
    ],
};

/// Declared file size does not match the on-disk size.
pub static SizeMismatch: Rule<E> = Rule {
    name: "SizeMismatch",
    category: Category::Asset,
    description: "Declared file size does not match the on-disk size.",
    example: Some("PKL `<Size>1024</Size>` but the actual file is 2048 bytes on disk"),
    editions: &[
        absent(E::V2013).verified(),
        checked(E::V2016, "K", Shall),
        checked(E::V2020, "J", Shall),
    ],
};

/// A referenced asset file is not present at the declared path.
pub static FileNotFound: Rule<E> = Rule {
    name: "FileNotFound",
    category: Category::Asset,
    description: "A referenced asset file is not present at the declared path.",
    example: Some(
        "AssetMap `<Path>missing-track.mxf</Path>` but no such file exists in the package",
    ),
    editions: &[
        checked(E::V2013, "7.1", Shall),
        checked(E::V2016, "7.2.1", Shall).interpret("7.2.1 defines an IMP as the Packing List and all the assets it references; a referenced asset missing at its mapped path leaves the IMP incomplete.", None),
        checked(E::V2020, "7.2", Shall).interpret("7.2 defines an IMP as the Packing List and all the assets it references; a referenced asset missing at its mapped path leaves the IMP incomplete.", None),
    ],
};

/// File hash does not match the declared SHA-1/SHA-256 checksum.
pub static ChecksumMismatch: Rule<E> = Rule {
    name: "ChecksumMismatch",
    category: Category::Asset,
    description: "File hash does not match the declared SHA-1/SHA-256 checksum.",
    example: Some("PKL `<Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>` (SHA-1 of empty string) on a non-empty file"),
    editions: &[
        absent(E::V2013).verified(),
        checked(E::V2016, "K", Shall),
        checked(E::V2020, "J", Shall),
    ],
};

/// Two Packing Lists give the same asset Id a different Size, or a different Hash of the same algorithm.
pub static PackingListsDisagreeOnAsset: Rule<E> = Rule {
    name: "PackingListsDisagreeOnAsset",
    category: Category::Asset,
    description: "Two Packing Lists give the same asset Id a different Size, or a different Hash of the same algorithm.",
    example: Some("PKL A lists asset urn:uuid:aaa… with `<Size>1024</Size>`, PKL B lists the same Id with `<Size>2048</Size>`"),
    editions: &[
        checked(E::V2013, "7.2", Shall).interpret("§7.2: the Id element shall uniquely identify the asset, and ST 429-8 §6.3 makes the Hash the SHA-1 message digest of that asset. Two Packing Lists that give one Id a different Size or Hash therefore describe two different assets under one Id.", None),
        checked(E::V2016, "7.3.1", May).severity(Severity::Warning).reason("Only uniqueness of the Id within one Packing List is a requirement (§7.3.1); that Packing Lists agree on an asset is an inference, not a requirement of the text.").interpret("§7.3.1 requires only that no two Asset elements of one Packing List have the same Id. ST 429-8 §6.1 (the Id uniquely identifies the asset) and §6.4 (the Size of the asset) are declarative; that two Packing Lists giving one Id a different Size or Hash describe different assets is an inference, so a disagreement is reported for review.", None),
        checked(E::V2020, "7.3.1", May).severity(Severity::Warning).reason("Only uniqueness of the Id within one Packing List is a requirement (§7.3.1); that Packing Lists agree on an asset is an inference, not a requirement of the text.").interpret("§7.3.1 requires only that no two Asset elements of one Packing List have the same Id. ST 429-8 §6.1 (the Id uniquely identifies the asset) and §6.4 (the Size of the asset) are declarative; that two Packing Lists giving one Id a different Size or Hash describe different assets is an inference, so a disagreement is reported for review.", None),
    ],
};

/// An asset listed in the Packing List is not in the AssetMap.
pub static UnresolvedUuid: Rule<E> = Rule {
    name: "UnresolvedUuid",
    category: Category::Reference,
    description: "An asset listed in the Packing List is not in the AssetMap.",
    example: Some("PKL `<Asset><Id>urn:uuid:aaa…</Id>` with no AssetMap asset of that Id"),
    editions: &[
        absent(E::V2013).verified(),
        checked(E::V2016, "8.3", Should).interpret("8.3: assets intended to be ingested should be referenced by both the Packing List and the Asset Map.", None),
        checked(E::V2020, "8.3", Should).interpret("8.3: assets intended to be ingested should be referenced by both the Packing List and the Asset Map (Note 6: otherwise not ingested).", None),
    ],
};

/// A CPL track file is not in this package; an IMP need not contain complete compositions (e.g. a supplemental package referring to the original version).
pub static TrackFileNotInPackage: Rule<E> = Rule {
    name: "TrackFileNotInPackage",
    category: Category::Reference,
    description: "A CPL track file is not in this package; an IMP need not contain complete compositions (e.g. a supplemental package referring to the original version).",
    example: Some("Supplemental package whose CPL TrackFileId urn:uuid:aaa… is a track file of the original version package"),
    editions: &[
        checked(E::V2013, "7.6", May),
        checked(E::V2016, "7.2.3", May),
        checked(E::V2020, "7.2", May),
    ],
};

/// Two or more assets within the package share the same UUID.
pub static DuplicateUuid: Rule<E> = Rule {
    name: "DuplicateUuid",
    category: Category::Reference,
    description: "Two or more assets within the package share the same UUID.",
    example: Some(
        "Two Packing List `<Asset><Id>urn:uuid:00…01</Id></Asset>` entries with the same Id",
    ),
    editions: &[
        checked(E::V2013, "7.2", Shall),
        checked(E::V2016, "7.3.1", Shall),
        checked(E::V2020, "7.3.1", Shall),
    ],
};

/// PKL document namespace is not the Packing List namespace of the edition.
pub static PklUnknownNamespace: Rule<E> = Rule {
    name: "PklUnknownNamespace",
    category: Category::Structure,
    description: "PKL document namespace is not the Packing List namespace of the edition: ST 429-8 (2013 §7.1), http://www.smpte-ra.org/schemas/2067-2/2016/PKL (2016 Annex K, 2020 Annex J).",
    example: Some("PKL with `xmlns=\"http://example.org/not-a-pkl-namespace\"`"),
    editions: &[
        checked(E::V2013, "7.1", Shall),
        checked(E::V2016, "K", Shall),
        checked(E::V2020, "J", Shall),
    ],
};

/// All resources in a virtual track shall have the same edit rate.
pub static VirtualTrackEditRate: Rule<E> = Rule {
    name: "VirtualTrackEditRate",
    category: Category::Timing,
    description: "All resources in a virtual track shall have the same edit rate.",
    example: Some("Track resources mix <EditRate>24 1</EditRate> and <EditRate>25 1</EditRate>"),
    editions: &[
        checked(E::V2013, "6.3", Shall).interpret("Resource EditRate equals the frame rate of the image essence (6.3.1), which equals the Composition Edit Rate (6.4), and the sampling rate of the audio essence (6.3.2), which is constant within a Composition (6.2.1); so every Resource of an image or audio Virtual Track has one EditRate.", None),
        checked(E::V2016, "6.3", Shall).interpret("Resource EditRate equals the frame rate of the image essence (6.3.1), which equals the Composition Edit Rate (6.4), and the sampling rate of the audio essence (6.3.2), which is constant within a Composition (6.2.1); so every Resource of an image or audio Virtual Track has one EditRate.", None),
        checked(E::V2020, "6.3", Shall).interpret("Resource EditRate equals the frame rate of the image essence (6.3.1), which equals the Composition Edit Rate (6.4), and the sampling rate of the audio essence (6.3.2), which is constant within a Composition (6.2.1); so every Resource of an image or audio Virtual Track has one EditRate.", None),
    ],
};

/// DCTimedTextDescriptor SampleRate is missing.
pub static TimedTextSampleRate: Rule<E> = Rule {
    name: "TimedTextSampleRate",
    category: Category::Subtitle,
    description: "DCTimedTextDescriptor SampleRate is missing.",
    example: Some("<DCTimedTextDescriptor>…</DCTimedTextDescriptor>  <!-- no SampleRate -->"),
    editions: &[
        checked(E::V2013, "5.4.2", Shall),
        checked(E::V2016, "5.4.2", Shall),
        checked(E::V2020, "5.4.2", Shall),
    ],
};

/// The RFC5646LanguageTagList is empty or has an empty item.
pub static TimedTextEmptyLanguageTag: Rule<E> = Rule {
    name: "TimedTextEmptyLanguageTag",
    category: Category::Subtitle,
    description: "The RFC 5646 Language Tag List item shall contain a list of one or more Language Tags, RFC5646LanguageTagList = Language-Tag *( \",\" Language-Tag ); an empty list or an empty item does not follow that syntax (2013, 2016 Annex I; 2020 Annex H).",
    example: Some("<RFC5646LanguageTagList>en,,fr</RFC5646LanguageTagList>"),
    editions: &[
        checked(E::V2013, "I", Shall).interpret(LANGUAGE_TAG, None),
        checked(E::V2016, "I", Shall).interpret(LANGUAGE_TAG, None),
        checked(E::V2020, "H", Shall).interpret(LANGUAGE_TAG, None),
    ],
};

/// A tag of the RFC 5646 Language Tag List is not a well-formed RFC 5646
/// Language-Tag.
pub static TimedTextMalformedLanguageTag: Rule<E> = Rule {
    name: "TimedTextMalformedLanguageTag",
    category: Category::Subtitle,
    description: "The RFC 5646 Language Tag List item shall contain a list of one or more Language Tags (as specified in IETF RFC 5646) (2013, 2016 Annex I; 2020 Annex H).",
    example: Some("<RFC5646LanguageTagList>123-en</RFC5646LanguageTagList>  <!-- the primary language subtag is letters -->"),
    editions: &[
        checked(E::V2013, "I", Shall).interpret(LANGUAGE_TAG, None),
        checked(E::V2016, "I", Shall).interpret(LANGUAGE_TAG, None),
        checked(E::V2020, "H", Shall).interpret(LANGUAGE_TAG, None),
    ],
};

const LANGUAGE_TAG: &str = "The list in the EssenceDescriptor of the CPL is split at commas as written (RFC5646LanguageTagList = Language-Tag *( \",\" Language-Tag )), without trimming. Each item is checked against the Language-Tag syntax of RFC 5646 §2.1 (langtag, privateuse or grandfathered, case-insensitive), so an item with a space ('en, fr') is reported. An empty list or an empty item ('en,,fr', a comma at either end) is TimedTextEmptyLanguageTag. Whether the subtags are registered in the IANA Language Subtag Registry is not checked.";

/// WAVEPCMDescriptor has no AudioSampleRate or SampleRate.
pub static AudioSampleRate: Rule<E> = Rule {
    name: "AudioSampleRate",
    category: Category::Audio,
    description: "WAVEPCMDescriptor has no AudioSampleRate or SampleRate.",
    example: Some("<WAVEPCMDescriptor>…</WAVEPCMDescriptor>  <!-- no AudioSampleRate -->"),
    editions: &[
        checked(E::V2013, "5.3.4.1", Shall),
        checked(E::V2016, "5.3.4.1", Shall),
        checked(E::V2020, "5.3.4.1", Shall),
    ],
};

/// WAVEPCMDescriptor ChannelCount is zero or missing.
pub static ChannelCount: Rule<E> = Rule {
    name: "ChannelCount",
    category: Category::Audio,
    description: "WAVEPCMDescriptor ChannelCount is missing.",
    example: Some("<WAVEPCMDescriptor>…</WAVEPCMDescriptor>  <!-- no <ChannelCount> -->"),
    editions: &[
        checked(E::V2013, "5.3.4.1", Shall),
        checked(E::V2016, "5.3.4.1", Shall),
        checked(E::V2020, "5.3.4.1", Shall),
    ],
};

/// WAVEPCMDescriptor ChannelCount is zero.
///
/// Split from `ChannelCount` in C0: the old site reported a zero count as
/// an error and an absent count as a warning under one code.
pub static ChannelCountZero: Rule<E> = Rule {
    name: "ChannelCountZero",
    category: Category::Audio,
    description: "WAVEPCMDescriptor ChannelCount is zero.",
    example: Some("<WAVEPCMDescriptor><ChannelCount>0</ChannelCount></WAVEPCMDescriptor>"),
    editions: &[
        checked(E::V2013, "5.3.2.1", Shall),
        checked(E::V2016, "5.3.2.1", Shall),
        checked(E::V2020, "5.3.2.1", Shall),
    ],
};

/// WAVEPCMDescriptor has no MCA SubDescriptors.
pub static MCASubDescriptors: Rule<E> = Rule {
    name: "MCASubDescriptors",
    category: Category::Audio,
    description: "WAVEPCMDescriptor has no MCA SubDescriptors.",
    example: Some(
        "<WAVEPCMDescriptor>…</WAVEPCMDescriptor>  <!-- no SubDescriptors strong-ref list -->",
    ),
    editions: &[
        checked(E::V2013, "5.3.6.2", Shall),
        checked(E::V2016, "5.3.6.2", Shall),
        checked(E::V2020, "5.3.6.2", Shall),
    ],
};

/// WAVEPCMDescriptor SubDescriptors missing SoundfieldGroupLabelSubDescriptor.
pub static SoundfieldGroup: Rule<E> = Rule {
    name: "SoundfieldGroup",
    category: Category::Audio,
    description: "WAVEPCMDescriptor SubDescriptors missing SoundfieldGroupLabelSubDescriptor.",
    example: Some("<WAVEPCMDescriptor><SubDescriptors>…</SubDescriptors></WAVEPCMDescriptor>  <!-- but no SoundfieldGroupLabelSubDescriptor inside -->"),
    editions: &[
        checked(E::V2013, "5.3.6.3", Shall),
        checked(E::V2016, "5.3.6.3", Shall),
        checked(E::V2020, "5.3.6.3", Shall),
    ],
};

/// SoundfieldGroupLabelSubDescriptor is missing MCATagSymbol.
pub static MCATagSymbol: Rule<E> = Rule {
    name: "MCATagSymbol",
    category: Category::Audio,
    description: "SoundfieldGroupLabelSubDescriptor is missing MCATagSymbol.",
    example: Some("<SoundfieldGroupLabelSubDescriptor>…</SoundfieldGroupLabelSubDescriptor>  <!-- no <MCATagSymbol> -->"),
    editions: &[
        checked(E::V2013, "5.3.6.1", Shall),
        checked(E::V2016, "5.3.6.1", Shall),
        checked(E::V2020, "5.3.6.1", Shall),
    ],
};

/// Soundfield group channel count is inconsistent with WAVEPCMDescriptor.ChannelCount.
pub static SoundfieldChannelCount: Rule<E> = Rule {
    name: "SoundfieldChannelCount",
    category: Category::Audio,
    description: "WAVEPCMDescriptor.ChannelCount exceeds the number of channels of its soundfield group (a subset is allowed).",
    example: Some("<WAVEPCMDescriptor><ChannelCount>8</ChannelCount>…</WAVEPCMDescriptor> but the SoundfieldGroupLabelSubDescriptor MCATagSymbol is sg51 (6 channels)"),
    editions: &[
        checked(E::V2013, "5.3.6.6", Shall),
        checked(E::V2016, "5.3.6.6", Shall),
        checked(E::V2020, "5.3.6.6", Shall),
    ],
};

/// EssenceDescriptorList absent although the CPL references Track Files.
pub static EssenceDescriptorList: Rule<E> = Rule {
    name: "EssenceDescriptorList",
    category: Category::Structure,
    description: "EssenceDescriptorList is absent: the File Descriptor of every Track File the CPL references shall be mapped to an EssenceDescriptor (§6.8).",
    example: Some(
        "CPL whose Resources reference Track Files (`<TrackFileId>`) but no top-level `<EssenceDescriptorList>` element",
    ),
    editions: &[
        checked(E::V2013, "6.8", Shall),
        checked(E::V2016, "6.8", Shall),
        checked(E::V2020, "6.8", Shall),
    ],
};

/// An ISXDDataEssenceDescriptor in the CPL lacks the Essence Container UL (ContainerFormat) of the mapped File Descriptor (§6.8).
pub static EssenceDescriptorContainerFormatMissing: Rule<E> = Rule {
    name: "EssenceDescriptorContainerFormatMissing",
    category: Category::Data,
    description: "An EssenceDescriptor lacks ContainerFormat: the entire File Descriptor structure of each referenced Track File shall be mapped to its EssenceDescriptor (§6.8), and Essence Container is a Required File Descriptor item (ST 377-1 Annex F.2).",
    example: Some("<ISXDDataEssenceDescriptor>  <!-- no <ContainerFormat> UL --> </ISXDDataEssenceDescriptor>"),
    editions: &[
        checked(E::V2013, "6.8", Shall).interpret("A File Descriptor carries its Essence Container (Req in ST 377-1 Annex F.2), so a complete mapping carries ContainerFormat. Checked on ISXDDataEssenceDescriptors.", None),
        checked(E::V2016, "6.8", Shall).interpret("A File Descriptor carries its Essence Container (Req in ST 377-1 Annex F.2), so a complete mapping carries ContainerFormat. Checked on ISXDDataEssenceDescriptors.", None),
        checked(E::V2020, "6.8", Shall).interpret("A File Descriptor carries its Essence Container (Req in ST 377-1 Annex F.2), so a complete mapping carries ContainerFormat. Checked on ISXDDataEssenceDescriptors.", None),
    ],
};

const DESCRIPTOR_DIFFERS_READ: &str = "Checked for the Track Files in the package that MainImageSequence, MainAudioSequence and timed text Resources, and MGA S-ADM (ST 2067-203) Resources, reference, against the EssenceDescriptor their Resource's SourceEncoding references. The whole File Descriptor the top-level File Package references is compared, Multiple Descriptor and SubDescriptors included: every item, in both directions (an item one side has and the other lacks is a difference); the sets of SubDescriptors and FileDescriptors as a multiset by class, in any order, paired where equal, then by MCALinkID, then in order, and compared item by item; arrays and compound values in order. InstanceID and LinkedGenerationID (the Generation UID) may differ or be absent: they identify a set within the file and the Identification Set that last changed it (ST 377-1 §6.3.9, §7.5.2), not its content. Equal values in another encoding are not a difference: a UL in any case and with any byte 8 (registry version), a UUID in any case and with or without urn:uuid:, a rational in any terms (16/9 is 1920/1080, 48000/1 is 48000), a Boolean in any case, whitespace around a value; other text is compared as it is. RegXML names items only: a name the SMPTE registers imferno embeds define stands for its UL; an element of the CPL under a name those registers do not define (another register version's), and what the Track File has that it may stand for, are not compared and not reported as a difference.";

/// A CPL EssenceDescriptor does not carry the File Descriptor of the Track File it describes (§6.8).
pub static EssenceDescriptorDiffersFromTrackFile: Rule<E> = Rule {
    name: "EssenceDescriptorDiffersFromTrackFile",
    category: Category::Audio,
    description: "The entire File Descriptor structure (including Sub Descriptors) referenced by the top-level File Package of each Track File referenced by the Composition Playlist shall be mapped to a single EssenceDescriptor element (§6.8): the EssenceDescriptor a Resource references differs from the File Descriptor of its Track File.",
    example: Some("An EssenceDescriptor whose first AudioChannelLabelSubDescriptor has MCATagName Links while the Track File's label has Left."),
    editions: &[
        checked(E::V2013, "6.8", Shall).interpret(DESCRIPTOR_DIFFERS_READ, None),
        checked(E::V2016, "6.8", Shall).interpret(DESCRIPTOR_DIFFERS_READ, None),
        checked(E::V2020, "6.8", Shall).interpret(DESCRIPTOR_DIFFERS_READ, None),
    ],
};

/// An AssetMap asset points at a CPL file whose Id differs from the asset Id.
pub static CplIdAssetMapMismatch: Rule<E> = Rule {
    name: "CplIdAssetMapMismatch",
    category: Category::Reference,
    description: "An AssetMap asset points at a CPL file whose Id differs from the asset Id.",
    example: Some("AssetMap `<Id>urn:uuid:aaa…</Id>` with `<Path>CPL.xml</Path>`, but CPL.xml carries `<Id>urn:uuid:bbb…</Id>`"),
    editions: &[
        checked(E::V2013, "7.2", Shall).interpret("The Packing List Asset Id of a CPL (the Id the AssetMap locates the CPL file under, when a Packing List lists it) must equal the CPL Id (Table 18). An Id only the AssetMap carries is not checked here.", None),
        checked(E::V2016, "7.3.1", Shall).interpret("The Packing List Asset Id of a CPL (the Id the AssetMap locates the CPL file under, when a Packing List lists it) must equal the CPL Id (Table 19). An Id only the AssetMap carries is not checked here.", None),
        checked(E::V2020, "7.3.1", Shall).interpret("The Packing List Asset Id of a CPL (the Id the AssetMap locates the CPL file under, when a Packing List lists it) must equal the CPL Id (Table 19). An Id only the AssetMap carries is not checked here.", None),
    ],
};

/// MXF essence Operational Pattern UL is not OP1a (ST 378:2004).
pub static OperationalPatternNotOP1A: Rule<E> = Rule {
    name: "OperationalPatternNotOP1A",
    category: Category::Container,
    description: "MXF essence Operational Pattern UL is not OP1a (ST 378:2004).",
    example: Some(
        "Header partition pack OP UL bytes 13..14 = 02 03 (OP2a) instead of OP1a (01 01)",
    ),
    editions: &[
        checked(E::V2013, "5.1.1", Shall).interpret(
            "5.1.1 requires Track Files to conform to SMPTE ST 2067-5, which mandates OP1a.",
            None,
        ),
        checked(E::V2016, "5.1.1", Shall).interpret(
            "5.1.1 requires Track Files to conform to SMPTE ST 2067-5, which mandates OP1a.",
            None,
        ),
        checked(E::V2020, "5.1.1", Shall).interpret(
            "5.1.1 requires Track Files to conform to SMPTE ST 2067-5, which mandates OP1a.",
            None,
        ),
    ],
};

/// Audio essence descriptor must be a Wave Audio Essence Descriptor
/// (WAVEPCMDescriptor, or its subclass AES3PCMDescriptor).
pub static SoundDescriptorNotWAVEPCM: Rule<E> = Rule {
    name: "SoundDescriptorNotWAVEPCM",
    category: Category::Audio,
    description: "Audio essence descriptor must be a Wave Audio Essence Descriptor (WAVEPCMDescriptor or its subclass AES3PCMDescriptor).",
    example: Some("Audio essence descriptor is a GenericSoundEssenceDescriptor"),
    editions: &[
        checked(E::V2013, "5.3.4.1", Shall),
        checked(E::V2016, "5.3.4.1", Shall),
        checked(E::V2020, "5.3.4.1", Shall),
    ],
};

/// AudioSampleRate must be 48000 Hz or 96000 Hz.
pub static AudioSampleRateUnsupported: Rule<E> = Rule {
    name: "AudioSampleRateUnsupported",
    category: Category::Audio,
    description: "AudioSampleRate must be 48000 Hz or 96000 Hz.",
    example: Some(
        "<AudioSampleRate>44100/1</AudioSampleRate>  <!-- only 48000 or 96000 allowed -->",
    ),
    editions: &[
        checked(E::V2013, "5.3.2.2", Shall),
        checked(E::V2016, "5.3.2.2", Shall),
        checked(E::V2020, "5.3.2.2", Shall),
    ],
};

/// QuantizationBits must be 24.
pub static QuantizationBitsNot24: Rule<E> = Rule {
    name: "QuantizationBitsNot24",
    category: Category::Audio,
    description: "QuantizationBits must be 24.",
    example: Some("<QuantizationBits>16</QuantizationBits>"),
    editions: &[
        checked(E::V2013, "5.3.2.3", Shall).interpret("24-bit samples are required.", None),
        checked(E::V2016, "5.3.2.3", Shall).interpret("24-bit samples are required.", None),
        checked(E::V2020, "5.3.2.3", Shall).interpret("24-bit samples are required.", None),
    ],
};

/// Number of AudioChannelLabelSubDescriptors must equal ChannelCount.
pub static ChannelLabelCountMismatch: Rule<E> = Rule {
    name: "ChannelLabelCountMismatch",
    category: Category::Audio,
    description: "Number of AudioChannelLabelSubDescriptors must equal ChannelCount.",
    example: Some(
        "<ChannelCount>6</ChannelCount> but only 2 AudioChannelLabelSubDescriptor entries present",
    ),
    editions: &[
        checked(E::V2013, "5.3.6.2", Shall),
        checked(E::V2016, "5.3.6.2", Shall),
        checked(E::V2020, "5.3.6.2", Shall),
    ],
};

/// MCAChannelID shall be present per channel (channel 1 may omit it) — §5.3.6.5 Table 7.
pub static MCAChannelIDMissing: Rule<E> = Rule {
    name: "MCAChannelIDMissing",
    category: Category::Audio,
    description: "MCAChannelID shall be present per channel (channel 1 may omit it) — §5.3.6.5 Table 7.",
    example: Some("ChannelCount=6 but no AudioChannelLabelSubDescriptor carries MCAChannelID=4 (channels 2..N must be identified)"),
    editions: &[
        absent(E::V2013).verified(),
        checked(E::V2016, "5.3.6.5", Shall).interpret("MCA Channel ID is decoded by value; ST 377-4 Table 3 and the register disagree on its size.", Some("https://github.com/SMPTE/ST377-4-Revision-and-ST377-41/issues/8")),
        checked(E::V2020, "5.3.6.5", Shall).interpret("MCA Channel ID is decoded by value; ST 377-4 Table 3 and the register disagree on its size.", Some("https://github.com/SMPTE/ST377-4-Revision-and-ST377-41/issues/8")),
    ],
};

/// Exactly one SoundfieldGroupLabelSubDescriptor is required per WAVEPCMDescriptor.
pub static SoundFieldGroupLabelCount: Rule<E> = Rule {
    name: "SoundFieldGroupLabelCount",
    category: Category::Audio,
    description: "Exactly one SoundfieldGroupLabelSubDescriptor is required per WAVEPCMDescriptor.",
    example: Some(
        "WAVEPCMDescriptor with 2 SoundfieldGroupLabelSubDescriptor children (must be exactly 1)",
    ),
    editions: &[
        checked(E::V2013, "5.3.6.3", Shall),
        checked(E::V2016, "5.3.6.3", Shall),
        checked(E::V2020, "5.3.6.3", Shall),
    ],
};

/// Every AudioChannelLabelSubDescriptor shall carry a SoundfieldGroupLinkID (§5.3.6.5 Table 7).
pub static SoundfieldGroupLinkIDMissing: Rule<E> = Rule {
    name: "SoundfieldGroupLinkIDMissing",
    category: Category::Audio,
    description: "Every AudioChannelLabelSubDescriptor shall carry a SoundfieldGroupLinkID (§5.3.6.5 Table 7).",
    example: Some("<AudioChannelLabelSubDescriptor>…</AudioChannelLabelSubDescriptor>  <!-- no <SoundfieldGroupLinkID> child -->"),
    editions: &[
        checked(E::V2013, "5.3.6.5", Shall),
        checked(E::V2016, "5.3.6.5", Shall),
        checked(E::V2020, "5.3.6.5", Shall),
    ],
};

/// Audio essence must be Wave Clip-Wrapped (ST 382 §10).
pub static AudioNotClipWrapped: Rule<E> = Rule {
    name: "AudioNotClipWrapped",
    category: Category::Container,
    description: "Audio essence must be Wave Clip-Wrapped (ST 382 §10).",
    example: Some(
        "ContainerFormat UL byte 14 = 0x02 (frame-wrapped) instead of 0x06 (clip-wrapped)",
    ),
    editions: &[
        checked(E::V2013, "5.3.3", Shall),
        checked(E::V2016, "5.3.3", Shall),
        checked(E::V2020, "5.3.3", Shall),
    ],
};

/// Audio descriptor should carry an RFC-5646 spoken language tag.
pub static RFC5646SpokenLanguageMissing: Rule<E> = Rule {
    name: "RFC5646SpokenLanguageMissing",
    category: Category::Audio,
    description: "Audio descriptor should carry an RFC-5646 spoken language tag.",
    example: Some(
        "No RFC5646SpokenLanguage tag on any AudioChannelLabel/SoundfieldGroupLabel sub-descriptor",
    ),
    editions: &[
        checked(E::V2013, "5.3.6.5", Shall).severity(Severity::Warning).reason("The item shall be absent when the soundfield group has no primary spoken language, which imferno cannot tell; its absence is reported for review."),
        checked(E::V2016, "5.3.6.5", Shall).severity(Severity::Warning).reason("The item shall be absent when the soundfield group has no primary spoken language, which imferno cannot tell; its absence is reported for review."),
        checked(E::V2020, "5.3.6.5", Shall).severity(Severity::Warning).reason("The item shall be absent when the soundfield group has no primary spoken language, which imferno cannot tell; its absence is reported for review."),
    ],
};

/// ChannelAssignment shall be present on the audio essence descriptor (§5.3.4.2).
pub static ChannelAssignmentMissing: Rule<E> = Rule {
    name: "ChannelAssignmentMissing",
    category: Category::Audio,
    description: "ChannelAssignment shall be present on the audio essence descriptor (§5.3.4.2).",
    example: Some("WAVEPCMDescriptor with no <ChannelAssignment> item"),
    editions: &[
        checked(E::V2013, "5.3.4.2", Shall),
        checked(E::V2016, "5.3.4.2", Shall),
        checked(E::V2020, "5.3.4.2", Shall),
    ],
};

/// ChannelAssignment shall equal the ST 2067-2 Table 5 channel-assignment label UL.
pub static ChannelAssignmentNotMCA: Rule<E> = Rule {
    name: "ChannelAssignmentNotMCA",
    category: Category::Audio,
    description: "ChannelAssignment shall equal the ST 2067-2 Table 5 channel-assignment label UL.",
    example: Some("ChannelAssignment UL with byte 13 = 05h (ADM labeling) instead of the Table 5 value 04h on a plain IMF audio file"),
    editions: &[
        checked(E::V2013, "5.3.4.2", Shall),
        checked(E::V2016, "5.3.4.2", Shall),
        checked(E::V2020, "5.3.4.2", Shall),
    ],
};

/// SoundfieldGroupLabelSubDescriptor shall carry MCATitle (§5.3.6.5 Table 7).
pub static SoundfieldGroupMissingMCATitle: Rule<E> = Rule {
    name: "SoundfieldGroupMissingMCATitle",
    category: Category::Audio,
    description: "SoundfieldGroupLabelSubDescriptor shall carry MCATitle (§5.3.6.5 Table 7).",
    example: Some("SoundfieldGroupLabelSubDescriptor with no <MCATitle> item"),
    editions: &[
        checked(E::V2013, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
        checked(E::V2016, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
        checked(E::V2020, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
    ],
};

/// SoundfieldGroupLabelSubDescriptor shall carry MCATitleVersion (§5.3.6.5 Table 7).
pub static SoundfieldGroupMissingMCATitleVersion: Rule<E> = Rule {
    name: "SoundfieldGroupMissingMCATitleVersion",
    category: Category::Audio,
    description:
        "SoundfieldGroupLabelSubDescriptor shall carry MCATitleVersion (§5.3.6.5 Table 7).",
    example: Some("SoundfieldGroupLabelSubDescriptor with no <MCATitleVersion> item"),
    editions: &[
        checked(E::V2013, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
        checked(E::V2016, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
        checked(E::V2020, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
    ],
};

/// SoundfieldGroupLabelSubDescriptor shall carry MCAAudioContentKind (§5.3.6.5 Table 7).
pub static SoundfieldGroupMissingMCAAudioContentKind: Rule<E> = Rule {
    name: "SoundfieldGroupMissingMCAAudioContentKind",
    category: Category::Audio,
    description:
        "SoundfieldGroupLabelSubDescriptor shall carry MCAAudioContentKind (§5.3.6.5 Table 7).",
    example: Some("SoundfieldGroupLabelSubDescriptor with no <MCAAudioContentKind> item"),
    editions: &[
        checked(E::V2013, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
        checked(E::V2016, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
        checked(E::V2020, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
    ],
};

/// SoundfieldGroupLabelSubDescriptor shall carry MCAAudioElementKind (§5.3.6.5 Table 7).
pub static SoundfieldGroupMissingMCAAudioElementKind: Rule<E> = Rule {
    name: "SoundfieldGroupMissingMCAAudioElementKind",
    category: Category::Audio,
    description:
        "SoundfieldGroupLabelSubDescriptor shall carry MCAAudioElementKind (§5.3.6.5 Table 7).",
    example: Some("SoundfieldGroupLabelSubDescriptor with no <MCAAudioElementKind> item"),
    editions: &[
        checked(E::V2013, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
        checked(E::V2016, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
        checked(E::V2020, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            None,
        ),
    ],
};

/// Every MCA label sub-descriptor shall carry MCATagName (§5.3.6.5 Table 7).
pub static MCATagNameMissing: Rule<E> = Rule {
    name: "MCATagNameMissing",
    category: Category::Audio,
    description: "AudioChannel, SoundfieldGroup and GroupOfSoundfieldGroups label sub-descriptors shall carry MCATagName (§5.3.6.5 Table 7).",
    example: Some("AudioChannelLabelSubDescriptor with no <MCATagName> item"),
    editions: &[
        checked(E::V2013, "5.3.6.5", Shall),
        checked(E::V2016, "5.3.6.5", Shall),
        checked(E::V2020, "5.3.6.5", Shall),
    ],
};

/// GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCATitle (§5.3.6.5 Table 7).
pub static GroupOfSoundfieldGroupsMissingMCATitle: Rule<E> = Rule {
    name: "GroupOfSoundfieldGroupsMissingMCATitle",
    category: Category::Audio,
    description:
        "GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCATitle (§5.3.6.5 Table 7).",
    example: Some("GroupOfSoundfieldGroupsLabelSubDescriptor with no <MCATitle> item"),
    editions: &[
        checked(E::V2013, "5.3.6.5", Shall),
        checked(E::V2016, "5.3.6.5", Shall),
        checked(E::V2020, "5.3.6.5", Shall),
    ],
};

/// GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCATitleVersion (§5.3.6.5 Table 7).
pub static GroupOfSoundfieldGroupsMissingMCATitleVersion: Rule<E> = Rule {
    name: "GroupOfSoundfieldGroupsMissingMCATitleVersion",
    category: Category::Audio,
    description:
        "GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCATitleVersion (§5.3.6.5 Table 7).",
    example: Some("GroupOfSoundfieldGroupsLabelSubDescriptor with no <MCATitleVersion> item"),
    editions: &[
        checked(E::V2013, "5.3.6.5", Shall),
        checked(E::V2016, "5.3.6.5", Shall),
        checked(E::V2020, "5.3.6.5", Shall),
    ],
};

/// GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCAAudioContentKind (§5.3.6.5 Table 7).
pub static GroupOfSoundfieldGroupsMissingMCAAudioContentKind: Rule<E> = Rule {
    name: "GroupOfSoundfieldGroupsMissingMCAAudioContentKind",
    category: Category::Audio,
    description: "GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCAAudioContentKind (§5.3.6.5 Table 7).",
    example: Some("GroupOfSoundfieldGroupsLabelSubDescriptor with no <MCAAudioContentKind> item"),
    editions: &[
        checked(E::V2013, "5.3.6.5", Shall),
        checked(E::V2016, "5.3.6.5", Shall),
        checked(E::V2020, "5.3.6.5", Shall),
    ],
};

/// GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCAAudioElementKind (§5.3.6.5 Table 7).
pub static GroupOfSoundfieldGroupsMissingMCAAudioElementKind: Rule<E> = Rule {
    name: "GroupOfSoundfieldGroupsMissingMCAAudioElementKind",
    category: Category::Audio,
    description: "GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCAAudioElementKind (§5.3.6.5 Table 7).",
    example: Some("GroupOfSoundfieldGroupsLabelSubDescriptor with no <MCAAudioElementKind> item"),
    editions: &[
        checked(E::V2013, "5.3.6.5", Shall),
        checked(E::V2016, "5.3.6.5", Shall),
        checked(E::V2020, "5.3.6.5", Shall),
    ],
};

/// The audio Quantization and Sampling Rate shall remain constant within a Composition (§6.2.1 Table 11).
pub static AudioEssenceNotHomogeneous: Rule<E> = Rule {
    name: "AudioEssenceNotHomogeneous",
    category: Category::Audio,
    description: "Within a Composition, the audio Quantization and Sampling Rate (Table 11) shall remain constant across the Audio Track Files (§6.2.1).",
    example: Some("One MainAudioSequence references a 48000/1 track file, another a 96000/1 one"),
    editions: &[
        checked(E::V2013, "6.2.1", Shall).interpret(AUDIO_HOMOGENEOUS_READ, None),
        checked(E::V2016, "6.2.1", Shall).interpret(AUDIO_HOMOGENEOUS_READ, None),
        checked(E::V2020, "6.2.1", Shall).interpret(AUDIO_HOMOGENEOUS_READ, None),
    ],
};

const AUDIO_HOMOGENEOUS_READ: &str = "Read from the Wave Audio Essence Descriptors of the Audio Track Files of the Composition that are in the package (AudioSampleRate, QuantizationBits). When none of its Audio Track Files was read, the WAVEPCMDescriptors of the CPL's EssenceDescriptorList that the MainAudioSequence Resources reference are compared instead: they carry the File Descriptors of those Track Files (§6.8).";

/// Audio Track Files of one Virtual Track shall have identical sets of MCA label sub-descriptors (§6.3.2).
pub static AudioVirtualTrackLabelsDiffer: Rule<E> = Rule {
    name: "AudioVirtualTrackLabelsDiffer",
    category: Category::Audio,
    description: "All Audio Track Files referenced by one Virtual Track shall have identical sets of GroupOfSoundfieldGroups, SoundfieldGroup and AudioChannel label sub-descriptors (§6.3.2).",
    example: Some("One Audio Virtual Track whose first Resource is a 5.1 track file and whose second is a stereo one"),
    editions: &[
        checked(E::V2013, "6.3.2", Shall).interpret(
            "Checked as a necessary condition: the files' labels, by kind and MCA Label Dictionary ID, shall be the same multiset. MCALinkIDs are per-file UUIDs and are not compared.",
            None,
        ),
        checked(E::V2016, "6.3.2", Shall).interpret(
            "Checked as a necessary condition: the files' labels, by kind and MCA Label Dictionary ID, shall be the same multiset. MCALinkIDs are per-file UUIDs and are not compared.",
            None,
        ),
        checked(E::V2020, "6.3.2", Shall).interpret(
            "Checked as a necessary condition: the files' labels, by kind and MCA Label Dictionary ID, shall be the same multiset. MCALinkIDs are per-file UUIDs and are not compared.",
            None,
        ),
    ],
};

/// TimedTextDescriptor UCSEncoding must be UTF-8.
pub static TimedTextUCSEncodingNotUTF8: Rule<E> = Rule {
    name: "TimedTextUCSEncodingNotUTF8",
    category: Category::Subtitle,
    description: "TimedTextDescriptor UCSEncoding must be UTF-8.",
    example: Some("<UCSEncoding>ISO-8859-1</UCSEncoding>"),
    editions: &[
        checked(E::V2013, "5.4.2", Shall),
        checked(E::V2016, "4.3", Shall),
        checked(E::V2020, "4.3", Shall),
    ],
};

/// TimedTextDescriptor NamespaceURI must be one of the IMSC1 profile namespaces.
pub static TimedTextNamespaceNotIMSC: Rule<E> = Rule {
    name: "TimedTextNamespaceNotIMSC",
    category: Category::Subtitle,
    description: "TimedTextDescriptor NamespaceURI must be one of the IMSC1 profile namespaces.",
    example: Some(
        "<NamespaceURI>http://www.w3.org/ns/ttml</NamespaceURI>  <!-- not an IMSC1 profile URI -->",
    ),
    editions: &[
        absent(E::V2013).verified(),
        checked(E::V2016, "5.4.2", Shall).interpret("2016 §5.4.2 names the profiles of IMSC 1.0 (W3C TTML Text and Image Profiles for Internet Media Subtitles and Captions 1.0): only their designators http://www.w3.org/ns/ttml/profile/imsc1/text and .../imsc1/image are accepted. The 2020 superset-profile Note does not apply.", None),
        checked(E::V2020, "5.4.2", Shall).interpret("2020 §5.4.2 Note: NamespaceURI may hold designators of superset profiles beyond IMSC 1.1; only an empty value is reported.", None),
    ],
};

/// DCTimedTextResourceSubDescriptor MIMEType is not a media type the edition allows.
pub static TimedTextResourceMIMETypeUnsupported: Rule<E> = Rule {
    name: "TimedTextResourceMIMETypeUnsupported",
    category: Category::Subtitle,
    description: "DCTimedTextResourceSubDescriptor MIMEType must be image/png (image resources) or application/x-font-opentype (font resources); ST 2067-2:2020 also allows font/otf.",
    example: Some("<DCTimedTextResourceSubDescriptor><MIMEType>application/json</MIMEType></DCTimedTextResourceSubDescriptor>"),
    editions: &[
        checked(E::V2013, "5.4.5", Shall).interpret("Also enforces the font-resource MIME type of 5.4.6 (application/x-font-opentype). font/otf is a 2020 addition and is not accepted.", None),
        checked(E::V2016, "5.4.5", Shall).interpret("Also enforces the font-resource MIME type of 5.4.6 (application/x-font-opentype). font/otf is a 2020 addition and is not accepted.", None),
        checked(E::V2020, "5.4.5", Shall).interpret("Also enforces the font-resource MIME type of 5.4.6 (font/otf or application/x-font-opentype).", None),
    ],
};

/// A Timed Text Track File carries DataEssenceCoding items (2020 §5.4.1).
pub static TimedTextDataEssenceCodingPresent: Rule<E> = Rule {
    name: "TimedTextDataEssenceCodingPresent",
    category: Category::Subtitle,
    description: "The DataEssenceCoding items shall not be present in a Timed Text Track File.",
    example: Some("A DCTimedTextDescriptor that carries a DataEssenceCoding item."),
    editions: &[
        absent(E::V2013).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "5.4.1", Shall).interpret("Checked anywhere in the header metadata of a track file that carries a DCTimedTextDescriptor.", None),
    ],
};

/// The Origin of a Track of the Top-Level File Package is not zero (§5.1.7).
pub static TopLevelFilePackageOriginNotZero: Rule<E> = Rule {
    name: "TopLevelFilePackageOriginNotZero",
    category: Category::Container,
    description:
        "The Origin Property of all Track items in the Top-Level File Package shall be zero.",
    example: Some("A track file whose Top-Level File Package Timeline Track carries Origin 10."),
    editions: &[
        absent(E::V2013).verified(),
        checked(E::V2016, "5.1.7", Shall).interpret(TOP_LEVEL, None),
        checked(E::V2020, "5.1.7", Shall).interpret(TOP_LEVEL, None),
    ],
};

const TOP_LEVEL: &str = "The Top-Level File Packages are the Source Packages that the Material Package's Source Clips reference (ST 377-1). Nothing is checked when the Material Package references none of the file's Source Packages.";

/// The Top-Level File Package references a Filler component (§5.1.8).
pub static TopLevelFilePackageFiller: Rule<E> = Rule {
    name: "TopLevelFilePackageFiller",
    category: Category::Container,
    description: "The Structural Components item of the Top-Level File Package shall not reference any Filler component, i.e. the Essence Element of the Essence Container is not empty.",
    example: Some("A track file whose Top-Level File Package Sequence holds a Filler."),
    editions: &[
        absent(E::V2013).verified(),
        checked(E::V2016, "5.1.8", Shall).interpret(TOP_LEVEL, None),
        checked(E::V2020, "5.1.8", Shall).interpret(TOP_LEVEL, None),
    ],
};

/// Timed-text ContainerFormat UL Mapping Kind byte must be 0x13 (IMSC).
pub static TimedTextMappingKindNot0x13: Rule<E> = Rule {
    name: "TimedTextMappingKindNot0x13",
    category: Category::Container,
    description: "Timed-text Essence Container UL Mapping Kind byte (byte 14) must be 13h, Timed Text (ST 429-5 Annex A Table A.1).",
    example: Some(
        "Timed-text ContainerFormat UL byte 14 (Mapping Kind) = 0x12 instead of 0x13 (IMSC)",
    ),
    editions: &[
        checked(E::V2013, "5.4.2", Shall).interpret("5.4.2 requires Data Essence Track Files to conform to SMPTE ST 429-5 (normative reference: ST 429-5:2009), whose normative Annex A Table A.1 sets Mapping Kind 13h (Timed Text) in the essence container label. It applies to the SMPTE-TT track files of 2013 as well.", None),
        checked(E::V2016, "5.4.2", Shall).interpret("5.4.2 requires Data Essence Track Files to conform to SMPTE ST 429-5 (normative reference: ST 429-5:2009), whose normative Annex A Table A.1 sets Mapping Kind 13h (Timed Text) in the essence container label.", None),
        checked(E::V2020, "5.4.2", Shall).interpret("5.4.2 requires Timed Text Track Files to conform to SMPTE ST 429-5 (normative reference: ST 429-5:2017), whose normative Annex A Table A.1 sets Mapping Kind 13h (Timed Text) in the essence container label.", None),
    ],
};

/// The Timed Text Resource of a Timed Text Track File is not one essence
/// element (ST 429-5 §7.1).
pub static TimedTextNotSingleElement: Rule<E> = Rule {
    name: "TimedTextNotSingleElement",
    category: Category::Container,
    description: "Timed Text Track Files shall conform to SMPTE ST 429-5 (§5.4.2), and ST 429-5 §7.1 has the Timed Text Resource clip wrapped as a single Data Element in a single Data Essence Item of a Generic Container: the essence partitions hold more than one essence element.",
    example: Some("A timed text Track File whose document is cut into two Generic Container data elements."),
    editions: &[
        checked(E::V2013, "5.4.2", Shall).interpret(TT_SINGLE_2009, None),
        checked(E::V2016, "5.4.2", Shall).interpret(TT_SINGLE_2009, None),
        checked(E::V2020, "5.4.2", Shall).interpret("§5.4.2 requires Timed Text Track Files to conform to SMPTE ST 429-5 (normative reference: ST 429-5:2017), whose §7.1 has the Timed Text Resource clip wrapped as a single Data Element in a single Data Essence Item. Checked on Track Files whose essence container label is the timed text mapping (0213): the essence elements of the essence partitions (fill and system items left out; Generic Stream partitions, which hold the Ancillary Resources, are not essence partitions) are counted, and more than one is reported at the second. Not checked when the partitions cannot be read.", None),
    ],
};

const TT_SINGLE_2009: &str = "§5.4.2 requires Data Essence Track Files to conform to SMPTE ST 429-5 (normative reference: ST 429-5:2009), whose §7.1 has the Timed Text Resource clip wrapped as a single Data Element in a single Data Essence Item of a Generic Container. Checked on Track Files whose essence container label is the timed text mapping (0213): the essence elements of the essence partitions (fill and system items left out; Generic Stream partitions, which hold the Ancillary Resources, are not essence partitions) are counted, and more than one is reported at the second. Not checked when the partitions cannot be read.";

/// The index table of a Timed Text Track File is not the one entry, with
/// EditUnitByteCount 0, that ST 429-5 §7.2 asks for.
pub static TimedTextIndexNotSingleEntry: Rule<E> = Rule {
    name: "TimedTextIndexNotSingleEntry",
    category: Category::Container,
    description: "Timed Text Track Files shall conform to SMPTE ST 429-5 (§5.4.2), and ST 429-5 §7.2 gives their index table one entry, for the single Data Element of the Timed Text Resource, with EditUnitByteCount 0: the index tables index more than one edit unit, or give an EditUnitByteCount other than 0.",
    example: Some("A timed text Track File whose index table segment carries two index entries."),
    editions: &[
        checked(E::V2013, "5.4.2", Shall).interpret(TT_INDEX_2009, None),
        checked(E::V2016, "5.4.2", Shall).interpret(TT_INDEX_2009, None),
        checked(E::V2020, "5.4.2", Shall).interpret("§5.4.2 requires Timed Text Track Files to conform to SMPTE ST 429-5 (normative reference: ST 429-5:2017), whose §7.2 has one index table segment with one entry, for the start of the single Data Element, and an EditUnitByteCount of 0. Checked on Track Files whose essence container label is the timed text mapping (0213), on the index table segments of every partition (a copy of a segment in another partition is counted once): reported when they index more than one edit unit (Index Start Position plus the place of each entry), or when a segment gives an EditUnitByteCount above 0. Not checked when the partitions cannot be read.", None),
    ],
};

const TT_INDEX_2009: &str = "§5.4.2 requires Data Essence Track Files to conform to SMPTE ST 429-5 (normative reference: ST 429-5:2009), whose §7.2 has one index entry, for the start of the single Data Element, in a single index table segment whose EditUnitByteCount is 0. Checked on Track Files whose essence container label is the timed text mapping (0213), on the index table segments of every partition (a copy of a segment in another partition is counted once): reported when they index more than one edit unit (Index Start Position plus the place of each entry), or when a segment gives an EditUnitByteCount above 0. Not checked when the partitions cannot be read.";

/// The Composition does not have exactly one Main Image Virtual Track.
pub static MainImageVirtualTrackCount: Rule<E> = Rule {
    name: "MainImageVirtualTrackCount",
    category: Category::Structure,
    description: "A Composition shall contain exactly one Main Image Virtual Track.",
    example: Some("<SequenceList/>  <!-- no MainImageSequence in any Segment -->"),
    editions: &[
        checked(E::V2013, "6.3.1", Shall),
        checked(E::V2016, "6.3.1", Shall),
        checked(E::V2020, "6.3.1", Shall),
    ],
};

/// The Composition has no Audio Virtual Track (2013 and 2016 only).
pub static AudioVirtualTrackMissing: Rule<E> = Rule {
    name: "AudioVirtualTrackMissing",
    category: Category::Structure,
    description: "A Composition shall contain one or more Audio Virtual Tracks (ST 2067-2:2013 and 2016; 2020 allows zero).",
    example: Some("A CPL whose Segments contain no MainAudioSequence"),
    editions: &[
        checked(E::V2013, "6.3.2", Shall).interpret("Dropped in 2067-2:2020 (zero or more Audio Virtual Tracks).", None),
        checked(E::V2016, "6.3.2", Shall).interpret("Dropped in 2067-2:2020 (zero or more Audio Virtual Tracks).", None),
        absent(E::V2020).verified(),
    ],
};

/// The CPL has no ApplicationIdentification element (or no
/// ExtensionProperties at all).
pub static ApplicationIdentificationMissing: Rule<E> = Rule {
    name: "ApplicationIdentificationMissing",
    category: Category::Structure,
    description: "The ExtensionProperties element of the CPL shall include a single instance of the ApplicationIdentification element; it has none.",
    example: Some("<CompositionPlaylist …>  <!-- no <ExtensionProperties><ApplicationIdentification> -->"),
    editions: &[
        checked(E::V2013, "6.1", Shall),
        checked(E::V2016, "6.1", Shall),
        checked(E::V2020, "6.1", Shall),
    ],
};

/// The CPL's ExtensionProperties has more than one ApplicationIdentification
/// element.
pub static ApplicationIdentificationDuplicate: Rule<E> = Rule {
    name: "ApplicationIdentificationDuplicate",
    category: Category::Structure,
    description: "The ExtensionProperties element of the CPL shall include a single instance of the ApplicationIdentification element; it has more than one.",
    example: Some("<ExtensionProperties><ApplicationIdentification>…</ApplicationIdentification><ApplicationIdentification>…</ApplicationIdentification></ExtensionProperties>"),
    editions: &[
        checked(E::V2013, "6.1", Shall).interpret("Multiple Applications are listed in the one element (Table 10: an xs:list of URIs), not in repeated elements. imferno reads the URIs of every instance for application dispatch.", None),
        checked(E::V2016, "6.1", Shall).interpret("Multiple Applications are listed in the one element (Table 10: an xs:list of URIs), not in repeated elements. imferno reads the URIs of every instance for application dispatch.", None),
        checked(E::V2020, "6.1", Shall).interpret("Multiple Applications are listed in the one element (Table 10: an xs:list of URIs), not in repeated elements. imferno reads the URIs of every instance for application dispatch.", None),
    ],
};

/// The CPL is not an IMF Composition Playlist: its namespace is not an
/// ST 2067-3 namespace (a D-Cinema ST 429-7 CPL, or an unknown namespace).
pub static NotImfCompositionPlaylist: Rule<E> = Rule {
    name: "NotImfCompositionPlaylist",
    category: Category::Structure,
    description: "The CPL is not an IMF Composition Playlist: its namespace is not an ST 2067-3 namespace (e.g. a D-Cinema ST 429-7 CPL). No ST 2067-3, Core Constraints or application rules are applied to it.",
    example: Some("<CompositionPlaylist xmlns=\"http://www.smpte-ra.org/schemas/429-7/2006/CPL\">  <!-- a D-Cinema CPL in an IMP -->"),
    editions: &[
        checked(E::V2013, "6.1", Shall).interpret("§6.1: the ExtensionProperties of the Composition Playlist instance shall include ApplicationIdentification, an element only an ST 2067-3 CPL carries; ST 2067-3:2013 §5.1: each CPL instance shall conform to its schema (root element and target namespace, Table 1). A CPL in another namespace cannot satisfy either.", None),
        checked(E::V2016, "6.1", Shall).interpret("§6.1: the ExtensionProperties of the Composition Playlist instance shall include ApplicationIdentification, an element only an ST 2067-3 CPL carries; ST 2067-3 §5.1: each CPL instance shall conform to its schema (root element and target namespace, Table 1). §6.11 defines a Composition as one CPL as specified in ST 2067-3 (definition).", None),
        checked(E::V2020, "6.1", Shall).interpret("§6.1: the ExtensionProperties of the Composition Playlist instance shall include ApplicationIdentification, an element only an ST 2067-3 CPL carries; ST 2067-3 §5.1: each CPL instance shall conform to its schema (root element and target namespace, Table 1). §6.11 defines a Composition as one CPL as specified in ST 2067-3 (definition).", None),
    ],
};

/// The CPL lists an Application whose dated references lead to another
/// ST 2067-3 edition than the CPL's namespace. An interpretation (Warning):
/// no edition requires the CPL to be an instance of that ST 2067-3 edition.
pub static ApplicationCplMismatch: Rule<E> = Rule {
    name: "ApplicationCplMismatch",
    category: Category::Structure,
    description: "The CPL's ApplicationIdentification lists an Application (ST 2067-20, ST 2067-21, ST 2067-50) whose dated references lead to a Composition Playlist of another ST 2067-3 edition than the CPL's namespace (e.g. App #2E 2016 → ST 2067-20:2016 → ST 2067-2:2016 → ST 2067-3:2016, in a CPL in the ST 2067-3:2013 namespace). Reported as an interpretation; the CPL's editions are still those its own contents name.",
    example: Some("<CompositionPlaylist xmlns=\"http://www.smpte-ra.org/schemas/2067-3/2013\">… <ApplicationIdentification>http://www.smpte-ra.org/schemas/2067-21/2016</ApplicationIdentification>"),
    editions: &[
        checked(E::V2013, "6.1", Shall).severity(Severity::Warning).reason("Each unique item of ApplicationIdentification shall identify an Application to which the Composition conforms; that the Application's CPL format follows from its dated references is an interpretation, not a requirement of the text.").interpret("App #2 2013 and App #2E 2014 apply ST 2067-2:2013, which cites ST 2067-3:2013; App #2 2016 and App #2E 2016 apply ST 2067-2:2016, which cites ST 2067-3:2016 (§3, §6.11). No edition of ST 2067-2 says the Composition Playlist shall be an instance of the ST 2067-3 edition it cites (its schema import's shall covers only the Core Constraints elements), so a CPL in the namespace of another ST 2067-3 edition than its Application expects is reported, not failed. Open: whether such a CPL can conform to that Application.", None),
        checked(E::V2016, "6.1", Shall).severity(Severity::Warning).reason("Each unique item of ApplicationIdentification shall identify an Application to which the Composition conforms; that the Application's CPL format follows from its dated references is an interpretation, not a requirement of the text.").interpret("App #2 2013 and App #2E 2014 apply ST 2067-2:2013, which cites ST 2067-3:2013; App #2 2016 and App #2E 2016 apply ST 2067-2:2016, which cites ST 2067-3:2016 (§3, §6.11). No edition of ST 2067-2 says the Composition Playlist shall be an instance of the ST 2067-3 edition it cites (its schema import's shall covers only the Core Constraints elements), so a CPL in the namespace of another ST 2067-3 edition than its Application expects is reported, not failed. Open: whether such a CPL can conform to that Application.", None),
        checked(E::V2020, "6.1", May).severity(Severity::Warning).reason("§6.1 states, with no shall, that each item of ApplicationIdentification identifies an Application to which the Composition conforms; that the Application's CPL format follows from its dated references is an interpretation.").interpret("App #2 2013 and App #2E 2014 apply ST 2067-2:2013, which cites ST 2067-3:2013; App #2 2016 and App #2E 2016 apply ST 2067-2:2016, which cites ST 2067-3:2016 (§3, §6.11). No edition of ST 2067-2 says the Composition Playlist shall be an instance of the ST 2067-3 edition it cites (its schema import's shall covers only the Core Constraints elements), so a CPL in the namespace of another ST 2067-3 edition than its Application expects is reported, not failed. Open: whether such a CPL can conform to that Application.", None),
    ],
};

/// The Packing List gives a Track File a media type other than application/mxf.
pub static TrackFileMediaType: Rule<E> = Rule {
    name: "TrackFileMediaType",
    category: Category::Asset,
    description: "The Packing List Type of a Track File is not application/mxf (§5.1.6).",
    example: Some("PKL <Asset> of a CPL TrackFileId with <Type>application/octet-stream</Type>"),
    editions: &[
        checked(E::V2013, "5.1.6", Shall).interpret("The Packing List Type element carries the MIME type of the asset (ST 429-8 6.5); a Track File is an asset a CPL Resource references by TrackFileId.", None),
        checked(E::V2016, "5.1.6", Shall).interpret("The Packing List Type element carries the MIME type of the asset (ST 429-8 6.5); a Track File is an asset a CPL Resource references by TrackFileId.", None),
        checked(E::V2020, "5.1.6", Shall).interpret("The Packing List Type element carries the MIME type of the asset (ST 429-8 6.5); a Track File is an asset a CPL Resource references by TrackFileId.", None),
    ],
};

/// The Composition Edit Rate differs from the edit rate of the image essence of the Main Image Virtual Track (§6.4).
pub static CompositionEditRateMismatch: Rule<E> = Rule {
    name: "CompositionEditRateMismatch",
    category: Category::Timing,
    description: "The Composition Edit Rate shall be equal to the edit rate of the image essence referenced by the Main Image Virtual Track (§6.4).",
    example: Some("<CompositionPlaylist><EditRate>30000 1001</EditRate> … <MainImageSequence> … <Resource><EditRate>60000 1001</EditRate>"),
    editions: &[
        checked(E::V2013, "6.4", Shall).interpret("The edit rate of the image essence is read from the EditRate of the Main Image Resources (§6.3.1 sets it to the image frame rate); a Resource without EditRate takes the Composition Edit Rate (ST 2067-3) and cannot differ. A Resource EditRate that differs from the essence itself is MainImageEditRateMismatch.", None),
        checked(E::V2016, "6.4", Shall).interpret("The edit rate of the image essence is read from the EditRate of the Main Image Resources (§6.3.1 sets it to the image frame rate); a Resource without EditRate takes the Composition Edit Rate (ST 2067-3) and cannot differ. A Resource EditRate that differs from the essence itself is MainImageEditRateMismatch.", None),
        checked(E::V2020, "6.4", Shall).interpret("The edit rate of the image essence is read from the EditRate of the Main Image Resources (§6.3.1 sets it to the Sample Rate of the picture descriptor); a Resource without EditRate takes the Composition Edit Rate (ST 2067-3) and cannot differ. A Resource EditRate that differs from the essence itself is MainImageEditRateMismatch.", None),
    ],
};

/// A Main Image Resource EditRate differs from the image rate of its essence (§6.3.1).
pub static MainImageEditRateMismatch: Rule<E> = Rule {
    name: "MainImageEditRateMismatch",
    category: Category::Timing,
    description: "The Edit Rate of the Main Image Resource elements shall be equal to the image frame rate of the underlying essence (2013, 2016) / the Sample Rate item of its Generic Picture Essence Descriptor (2020) (§6.3.1).",
    example: Some("MainImageSequence Resource with <EditRate>30000 1001</EditRate> whose EssenceDescriptor has <SampleRate>60000/1001</SampleRate>"),
    editions: &[
        checked(E::V2013, "6.3.1", Shall).interpret("The image frame rate is the SampleRate of the EssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's picture descriptor, §6.8). For SeparateFields (interlaced) essence SampleRate may be the field rate (ST 377-1 G.2.2), so twice the frame rate is accepted (working-group resolution).", None),
        checked(E::V2016, "6.3.1", Shall).interpret("The image frame rate is the SampleRate of the EssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's picture descriptor, §6.8). For SeparateFields (interlaced) essence SampleRate may be the field rate (ST 377-1 G.2.2), so twice the frame rate is accepted (working-group resolution).", None),
        checked(E::V2020, "6.3.1", Shall).interpret("Compared with the SampleRate of the EssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's picture descriptor, §6.8). For SeparateFields (interlaced) essence SampleRate may be the field rate (ST 377-1 G.2.2), so twice the Resource EditRate is accepted (working-group resolution).", None),
    ],
};

/// A Main Audio Resource EditRate differs from the audio sampling rate of its essence (§6.3.2).
pub static AudioEditRateMismatch: Rule<E> = Rule {
    name: "AudioEditRateMismatch",
    category: Category::Timing,
    description: "The Edit Rate of the MainAudioSequence Resource elements shall be equal to the audio sampling rate of the underlying essence (§6.3.2).",
    example: Some("MainAudioSequence Resource with <EditRate>96000 1</EditRate> whose WAVEPCMDescriptor has <AudioSampleRate>48000/1</AudioSampleRate>"),
    editions: &[
        checked(E::V2013, "6.3.2", Shall).interpret("Compared with the AudioSampleRate of the EssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's sound descriptor, §6.8).", None),
        checked(E::V2016, "6.3.2", Shall).interpret("Compared with the AudioSampleRate of the EssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's sound descriptor, §6.8).", None),
        checked(E::V2020, "6.3.2", Shall).interpret("Compared with the AudioSampleRate of the EssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's sound descriptor, §6.8).", None),
    ],
};

/// The Composition Playlist has no ContentVersion element (2013 and 2016 only).
pub static ContentVersionMissing: Rule<E> = Rule {
    name: "ContentVersionMissing",
    category: Category::Structure,
    description: "A Composition Playlist instance shall contain at least one ContentVersion element (ST 2067-2:2013 and 2016 §6.7; dropped in 2020).",
    example: Some("A CPL without <ContentVersionList>"),
    editions: &[
        checked(E::V2013, "6.7", Shall).interpret("Dropped in 2067-2:2020.", None),
        checked(E::V2016, "6.7", Shall).interpret("Dropped in 2067-2:2020.", None),
        absent(E::V2020).verified(),
    ],
};

/// A sound EssenceDescriptor has no Reference Image Edit Rate (§5.3.5 Table 6).
pub static ReferenceImageEditRateMissing: Rule<E> = Rule {
    name: "ReferenceImageEditRateMissing",
    category: Category::Audio,
    description: "The Reference Image Edit Rate item of the sound essence descriptor is absent: it shall be present (2013) / should be present (2016, 2020) (§5.3.5 Table 6).",
    example: Some("<WAVEPCMDescriptor>…</WAVEPCMDescriptor>  <!-- no ReferenceImageEditRate -->"),
    editions: &[
        checked(E::V2013, "5.3.5", Shall).interpret("Checked on the WAVEPCMDescriptors of the CPL that MainAudioSequence Resources reference (the CPL copies of the Track Files' sound descriptors, §6.8).", None),
        checked(E::V2016, "5.3.5", Should).interpret("Checked on the WAVEPCMDescriptors of the CPL that MainAudioSequence Resources reference (the CPL copies of the Track Files' sound descriptors, §6.8).", None),
        checked(E::V2020, "5.3.5", Should).interpret("Checked on the WAVEPCMDescriptors of the CPL that MainAudioSequence Resources reference (the CPL copies of the Track Files' sound descriptors, §6.8).", None),
    ],
};

/// The Reference Image Edit Rate differs from the Composition Edit Rate (2013 only).
pub static ReferenceImageEditRateMismatch: Rule<E> = Rule {
    name: "ReferenceImageEditRateMismatch",
    category: Category::Audio,
    description: "The Reference Image Edit Rate of the sound essence descriptor shall be equal to the Composition Edit Rate (ST 2067-2:2013 §5.3.5 Table 6; 2016 and 2020 drop the equality).",
    example: Some("<ReferenceImageEditRate>24/1</ReferenceImageEditRate> in a CPL with <EditRate>60000 1001</EditRate>"),
    editions: &[
        checked(E::V2013, "5.3.5", Shall).interpret("Checked on the WAVEPCMDescriptors of the CPL that MainAudioSequence Resources reference (the CPL copies of the Track Files' sound descriptors, §6.8).", None),
        absent(E::V2016).verified().interpret("2016 Table 6: should be present; its Note says it does not necessarily reflect the Composition Edit Rate.", None),
        absent(E::V2020).verified().interpret("2020 Table 6: should be present; its Note says Audio Track Files can be used in Compositions of other edit rates.", None),
    ],
};

/// A Packing List Asset Id of a Track File differs from the material number of the Track File's Top-level File Package UID.
pub static AssetIdPackageUidMismatch: Rule<E> = Rule {
    name: "AssetIdPackageUidMismatch",
    category: Category::Reference,
    description: "The Packing List Asset Id of a Track File shall be the Package UID value (2013 §7.2 Table 18) / the material number of the Package UID value (2016, 2020 §7.3.1 Table 19) of its Top-level File Package.",
    example: Some("PKL <Id>urn:uuid:…0bf9</Id> for an MXF whose Top-level File Package UID ends in …0bf8"),
    editions: &[
        checked(E::V2013, "7.2", Shall).interpret("Table 18 names the Package UID value; a UUID Id can only stand for it through its material number (§6.5: the two are equivalent under §5.1.5), which is what is compared. The Top-level File Package is the File Package the Material Package's Source Clips reference.", None),
        checked(E::V2016, "7.3.1", Shall).interpret("The Top-level File Package is the File Package the Material Package's Source Clips reference.", None),
        checked(E::V2020, "7.3.1", Shall).interpret("The Top-level File Package is the File Package the Material Package's Source Clips reference.", None),
    ],
};

/// A CPL TrackFileId differs from the material number of the referenced Track File's Top-level File Package UID (§6.5).
pub static TrackFileIdPackageUidMismatch: Rule<E> = Rule {
    name: "TrackFileIdPackageUidMismatch",
    category: Category::Reference,
    description: "The UUID value of the TrackFileId element shall be equal to the material number part of the Package UID of the Top-level File Package of the Track File (§6.5).",
    example: Some("<TrackFileId>urn:uuid:…0bf9</TrackFileId> resolving to an MXF whose Top-level File Package UID ends in …0bf8"),
    editions: &[
        checked(E::V2013, "6.5", Shall).interpret("The Track File is the file the Asset Map locates under the TrackFileId. The Top-level File Package is the File Package the Material Package's Source Clips reference.", None),
        checked(E::V2016, "6.5", Shall).interpret("The Track File is the file the Asset Map locates under the TrackFileId. The Top-level File Package is the File Package the Material Package's Source Clips reference.", None),
        checked(E::V2020, "6.5", Shall).interpret("The Track File is the file the Asset Map locates under the TrackFileId. The Top-level File Package is the File Package the Material Package's Source Clips reference.", None),
    ],
};

/// The Package UID of a Track File's Top-level File Package is not of the form §5.1.5 requires.
pub static PackageUidForm: Rule<E> = Rule {
    name: "PackageUidForm",
    category: Category::Container,
    description: "The Package UID of a Track File shall be a basic UMID with a UUID material number, whose first 16 bytes are 060a2b34.01010105.01010f20.13000000 (byte 11 0Fh, byte 12 20h, instance number 0) (§5.1.5).",
    example: Some("Top-level File Package UID urn:smpte:umid:060a2b34.01010105.01010f13.00000000.…"),
    editions: &[
        checked(E::V2013, "5.1.5", Shall).interpret("Checked on the Top-level File Package, the File Package the Material Package's Source Clips reference.", None),
        checked(E::V2016, "5.1.5", Shall).interpret("Checked on the Top-level File Package, the File Package the Material Package's Source Clips reference.", None),
        checked(E::V2020, "5.1.5", Shall).interpret("Checked on the Top-level File Package, the File Package the Material Package's Source Clips reference.", None),
    ],
};

/// A UUID that identifies an asset or cryptographic information is not a version 4 UUID (§4.2).
pub static UuidNotVersion4: Rule<E> = Rule {
    name: "UuidNotVersion4",
    category: Category::Reference,
    description: "UUID values that identify assets or cryptographic information shall be generated from a (pseudo-)random number source and have a Version field value of 4 (§4.2).",
    example: Some("<Id>urn:uuid:6ba7b810-9dad-11d1-80b4-00c04fd430c8</Id>  <!-- version 1 -->"),
    editions: &[
        checked(E::V2013, "4.2", Shall).interpret("Checked on the Packing List Asset Ids (every asset: 2013 sets no Type 5 rule), the CPL Id and the CPL KeyIds. PKL Id not checked: whether the Packing List is an asset under §4.2 is an open interpretation question. Only the Version field is checked; randomness cannot be.", None),
        checked(E::V2016, "4.2", Shall).interpret("Checked on the Packing List Asset Ids of the assets Table 19 lists (CPL, Track File, OPL; §7.3.1 gives the others Type 5 Ids), the CPL Id and the CPL KeyIds. PKL Id not checked: whether the Packing List is an asset under §4.2 is an open interpretation question. Only the Version field is checked; randomness cannot be.", None),
        checked(E::V2020, "4.2", Shall).interpret("Checked on the Packing List Asset Ids of the assets Table 19 lists (CPL, Track File, OPL, SCM; §7.3.1 gives the others Type 5 Ids), the CPL Id and the CPL KeyIds. PKL Id not checked: whether the Packing List is an asset under §4.2 is an open interpretation question. Only the Version field is checked; randomness cannot be.", None),
    ],
};

const UUID_FORM: &str = "Checked on the Ids imferno reads: the Asset Map Id and its asset Ids, the Packing List Ids, their GroupId (2016, 2020) and their asset Ids, the CPL Id, the EssenceDescriptor Ids, the Segment, Sequence, Track and Resource Ids, the TrackFileIds and the KeyIds; in a timed text Track File the TimedTextResourceID of the document (§5.4.3) and the descriptor's ResourceID it equals; in an Audio Track File the MCALinkID of each MCA label (the SoundfieldGroupLinkID and GroupOfSoundfieldGroupsLinkID items reference these, and the CPL's copy of the descriptor repeats them). The variant field (bits 10xx) and a version field of 1 to 5 are what RFC 4122 §4.1 lays out and can be read from the value; how the value was generated beyond that cannot be seen in the file.";

/// A UUID of the package is not laid out as RFC 4122 specifies (§4.2).
pub static UuidNotRfc4122: Rule<E> = Rule {
    name: "UuidNotRfc4122",
    category: Category::Reference,
    description: "UUID values used by this specification shall be generated as specified in IETF RFC 4122 (§4.2): the variant field is 10xx and the version field is 1 to 5.",
    example: Some("<Id>urn:uuid:6ba7b810-9dad-41d1-c0b4-00c04fd430c8</Id>  <!-- variant 110x -->"),
    editions: &[
        checked(E::V2013, "4.2", Shall).interpret(UUID_FORM, None),
        checked(E::V2016, "4.2", Shall).interpret(UUID_FORM, None),
        checked(E::V2020, "4.2", Shall).interpret(UUID_FORM, None),
    ],
};

/// The Packing List Asset Id of an asset Table 19 does not list is not a Type 5 UUID (§7.3.1).
pub static AssetIdNotType5: Rule<E> = Rule {
    name: "AssetIdNotType5",
    category: Category::Reference,
    description: "For assets not listed in Table 19, the Packing List Asset Id shall be a Type 5 UUID made from the SHA-1 hash of the entire asset (§7.3.1).",
    example: Some("PKL <Asset> of a text/plain QC note with <Id>urn:uuid:…-4…</Id>  <!-- version 4 -->"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 §7.2 lets the Packing List reference other assets without constraining their Id.", None),
        checked(E::V2016, "7.3.1", Shall).interpret("Table 19 of 2016 does not list the Sidecar Composition Map, so its Id is checked here too. Only the Version field (5) is checked. Whether the Type 5 Name is the 20-byte SHA-1 digest or another encoding of it is not settled, so the Id value itself is not recomputed.", None),
        checked(E::V2020, "7.3.1", Shall).interpret("Only the Version field (5) is checked. Whether the Type 5 Name is the 20-byte SHA-1 digest or another encoding of it is not settled, so the Id value itself is not recomputed.", None),
    ],
};

/// The Sample Rate of a WAVE audio descriptor differs from its Audio Sampling Rate (2020 §5.3.4.1 Table 4).
pub static SampleRateNotAudioSampleRate: Rule<E> = Rule {
    name: "SampleRateNotAudioSampleRate",
    category: Category::Audio,
    description: "The Sample Rate item of the Wave Audio Essence Descriptor shall be the same as its Audio Sampling Rate (ST 2067-2:2020 §5.3.4.1 Table 4).",
    example: Some("<WAVEPCMDescriptor><SampleRate>48000/1001</SampleRate><AudioSampleRate>48000/1</AudioSampleRate>…"),
    editions: &[
        absent(E::V2013).verified().interpret("Table 4 of 2013 has no Sample Rate row.", None),
        absent(E::V2016).verified().interpret("Table 4 of 2016 has no Sample Rate row.", None),
        checked(E::V2020, "5.3.4.1", Shall).interpret("Checked on the WAVEPCMDescriptors of the CPL (the copies of the Track Files' sound descriptors, §6.8) and on the Wave Audio Essence Descriptor of each Wave PCM Audio Track File, compared as rationals. An ADM Audio Track File (ST 2067-204) is checked against this edition whatever the package's edition, as ST 2067-204 §5.1 makes ST 2067-2:2020 §5.3.2 to §5.3.5 apply to it. A descriptor that lacks either item is not compared: only two values that are both present can disagree. On a Track File this finding takes the place of the ST 382 §7.2 warning for the same value.", None),
    ],
};

/// A sound EssenceDescriptor has no Reference Audio Alignment Level (§5.3.5 Table 6).
pub static ReferenceAudioAlignmentLevelMissing: Rule<E> = Rule {
    name: "ReferenceAudioAlignmentLevelMissing",
    category: Category::Audio,
    description: "The Reference Audio Alignment Level item of the sound essence descriptor should be present (§5.3.5 Table 6).",
    example: Some("<WAVEPCMDescriptor>…</WAVEPCMDescriptor>  <!-- no ReferenceAudioAlignmentLevel -->"),
    editions: &[
        checked(E::V2013, "5.3.5", Should).interpret("Checked on the WAVEPCMDescriptors of the CPL (the copies of the Track Files' sound descriptors, §6.8).", None),
        checked(E::V2016, "5.3.5", Should).interpret("Checked on the WAVEPCMDescriptors of the CPL (the copies of the Track Files' sound descriptors, §6.8).", None),
        checked(E::V2020, "5.3.5", Should).interpret("Checked on the WAVEPCMDescriptors of the CPL (the copies of the Track Files' sound descriptors, §6.8).", None),
    ],
};

/// An Audio Track File carries more than one GroupOfSoundfieldGroupsLabelSubDescriptor (§5.3.6.4).
pub static GroupOfSoundfieldGroupsLabelCount: Rule<E> = Rule {
    name: "GroupOfSoundfieldGroupsLabelCount",
    category: Category::Audio,
    description: "An Audio Track File shall contain zero or one GroupOfSoundfieldGroupsLabelSubDescriptor (§5.3.6.4).",
    example: Some("A WAVEPCMDescriptor with two GroupOfSoundfieldGroupsLabelSubDescriptors"),
    editions: &[
        checked(E::V2013, "5.3.6.4", Shall).interpret("Counted in the header metadata of the Audio Track File. Not applied to ADM audio (ST 2067-204), which carries its own labels.", None),
        checked(E::V2016, "5.3.6.4", Shall).interpret("Counted in the header metadata of the Audio Track File. Not applied to ADM audio (ST 2067-204), which carries its own labels.", None),
        checked(E::V2020, "5.3.6.4", Shall).interpret("Counted in the header metadata of the Audio Track File. Not applied to ADM audio (ST 2067-204), which carries its own labels.", None),
    ],
};

/// Two channel labels of an Audio Track File name the same channel, or a label names a channel the file does not have (§5.3.6.2).
pub static MCAChannelIDConflict: Rule<E> = Rule {
    name: "MCAChannelIDConflict",
    category: Category::Audio,
    description: "Each audio channel shall be associated with exactly one AudioChannelLabelSubDescriptor, and each AudioChannelLabelSubDescriptor with exactly one audio channel (§5.3.6.2).",
    example: Some("Two AudioChannelLabelSubDescriptors with <MCAChannelID>2</MCAChannelID>"),
    editions: &[
        checked(E::V2013, "5.3.6.2", Shall).interpret("A label names its channel by MCA Channel ID; an absent MCA Channel ID is channel 1 (Table 7). Two labels naming one channel, or a channel ID of 0 or above ChannelCount, is reported. Read from the header metadata of the Audio Track File.", None),
        checked(E::V2016, "5.3.6.2", Shall).interpret("A label names its channel by MCA Channel ID; an absent MCA Channel ID is channel 1 (Table 7). Two labels naming one channel, or a channel ID of 0 or above ChannelCount, is reported. Read from the header metadata of the Audio Track File.", None),
        checked(E::V2020, "5.3.6.2", Shall).interpret("A label names its channel by MCA Channel ID; an absent MCA Channel ID is channel 1 (Table 7). Two labels naming one channel, or a channel ID of 0 or above ChannelCount, is reported. Read from the header metadata of the Audio Track File.", None),
    ],
};

/// A Segment lasts less than one image frame (§6.6).
pub static SegmentShorterThanOneFrame: Rule<E> = Rule {
    name: "SegmentShorterThanOneFrame",
    category: Category::Timing,
    description: "The duration of a Segment shall be greater than or equal to the duration of one image essence frame referenced by the Main Image Virtual Track (§6.6).",
    example: Some("A Segment whose MainImageSequence Resource has <SourceDuration>0</SourceDuration>"),
    editions: &[
        checked(E::V2013, "6.6", Shall).interpret("The Segment duration is that of its MainImageSequence, in Composition Edit Units; §6.4 makes the Composition Edit Rate the image edit rate, so one image frame is one edit unit. A Segment without a MainImageSequence or a usable edit rate is not checked.", None),
        checked(E::V2016, "6.6", Shall).interpret("The Segment duration is that of its MainImageSequence, in Composition Edit Units; §6.4 makes the Composition Edit Rate the image edit rate, so one image frame is one edit unit. A Segment without a MainImageSequence or a usable edit rate is not checked.", None),
        checked(E::V2020, "6.6", Shall).interpret("The Segment duration is that of its MainImageSequence, in Composition Edit Units; §6.4 makes the Composition Edit Rate the image edit rate, so one image frame is one edit unit. A Segment without a MainImageSequence or a usable edit rate is not checked.", None),
    ],
};

/// A Composition has more than one Main Marker Virtual Track (§6.3.6).
pub static MainMarkerVirtualTrackCount: Rule<E> = Rule {
    name: "MainMarkerVirtualTrackCount",
    category: Category::Structure,
    description: "A Composition shall contain zero or one Main Marker Virtual Track (§6.3.6).",
    example: Some("Two MarkerSequences in one Segment with different TrackIds"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 sets no limit on Marker Virtual Tracks.", None),
        checked(E::V2016, "6.3.6", Shall).interpret("The Main Marker Virtual Track consists of MarkerSequence elements; the distinct TrackIds of the MarkerSequences are counted.", None),
        checked(E::V2020, "6.3.6", Shall).interpret("The Main Marker Virtual Track consists of MarkerSequence elements; the distinct TrackIds of the MarkerSequences are counted.", None),
    ],
};

/// A CDPSequence ParentTrackID does not name a timed text Virtual Track (§6.3.5).
pub static CDPParentTrackIdNotTimedText: Rule<E> = Rule {
    name: "CDPParentTrackIdNotTimedText",
    category: Category::Reference,
    description: "The ParentTrackId shall contain the TrackId of the Data Essence (2016) / Timed Text (2020) Virtual Track associated with the CDP Virtual Track (§6.3.5).",
    example: Some("<cc:CDPSequence>…<cc:ParentTrackID>urn:uuid:…</cc:ParentTrackID> naming the Main Image Virtual Track"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 has no CDP Virtual Track.", None),
        checked(E::V2016, "6.3.5", Shall).interpret("ParentTrackID (the element name of the Table 17 schema; the prose writes ParentTrackId) is read from each CDPSequence of the source XML and compared with the TrackIds of the Virtual Tracks made of Table 14 sequences. A CDPSequence without it is left to the schema.", None),
        checked(E::V2020, "6.3.5", Shall).interpret("ParentTrackID (the element name of the Table 17 schema; the prose writes ParentTrackId) is read from each CDPSequence of the source XML and compared with the TrackIds of the Virtual Tracks made of Table 14 sequences. A CDPSequence without it is left to the schema.", None),
    ],
};

/// More than one CDP Virtual Track is associated with one timed text Virtual Track of captions for the hearing impaired (§6.3.5).
pub static CDPVirtualTrackCount: Rule<E> = Rule {
    name: "CDPVirtualTrackCount",
    category: Category::Structure,
    description: "For each Data Essence (2016) / Timed Text (2020) Virtual Track that contains HearingImpairedCaptionsSequence elements, a Composition shall contain zero or one CDP Virtual Track (§6.3.5).",
    example: Some("Two CDP Virtual Tracks whose ParentTrackID names the same HearingImpairedCaptionsSequence track"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 has no CDP Virtual Track.", None),
        checked(E::V2016, "6.3.5", Shall).interpret("A CDP Virtual Track belongs to the track its ParentTrackID names; the distinct CDP TrackIds per HearingImpairedCaptionsSequence track are counted.", None),
        checked(E::V2020, "6.3.5", Shall).interpret("A CDP Virtual Track belongs to the track its ParentTrackID names; the distinct CDP TrackIds per HearingImpairedCaptionsSequence track are counted.", None),
    ],
};

/// An Ancillary Data Track File does not carry the ST 436 essence
/// container label of its descriptor (§5.5).
pub static AncillaryDataContainerLabel: Rule<E> = Rule {
    name: "AncillaryDataContainerLabel",
    category: Category::Data,
    description: "An Ancillary Data Track File shall conform to SMPTE ST 436-1 (§5.5).",
    example: Some("A Track File with an ANC Data Descriptor whose ContainerFormat is the timed text label 060e2b34.0401010a.0d010301.02130101"),
    editions: &[
        checked(E::V2013, "5.5", Shall).interpret(ANC_LABEL, None),
        checked(E::V2016, "5.5", Shall).interpret(ANC_LABEL, None),
        checked(E::V2020, "5.5", Shall).interpret(ANC_LABEL, None),
    ],
};

const ANC_LABEL: &str = "Checked on a Track File whose header metadata carries an ST 436-1 ANC Data Descriptor or VBI Data Descriptor: the descriptor's ContainerFormat is the ST 436 ANC data mapping label (060e2b34.0401010x.0d010301.020e0000) for an ANC Data Descriptor and the VBI data mapping label (…020d0000) for a VBI Data Descriptor, the registry version byte not compared. The layout of the ANC and VI elements of the essence is AncillaryElementMalformed.";

/// An AncillaryDataSequence Resource does not reference an Ancillary Data
/// Track File (§6.3.4).
pub static AncillaryResourceNotAncillaryTrackFile: Rule<E> = Rule {
    name: "AncillaryResourceNotAncillaryTrackFile",
    category: Category::Reference,
    description: "All AncillaryDataSequence elements shall contain Resource elements of type TrackFileResourceType that reference Track Files that conform to Section 5.5 (§6.3.4).",
    example: Some("An AncillaryDataSequence Resource whose TrackFileId names an Audio Track File"),
    editions: &[
        checked(E::V2013, "6.3.4", Shall).interpret(ANC_REF, None),
        checked(E::V2016, "6.3.4", Shall).interpret(ANC_REF, None),
        checked(E::V2020, "6.3.4", Shall).interpret(ANC_REF, None),
    ],
};

const ANC_REF: &str = "A Resource without a TrackFileId is not of TrackFileResourceType and is reported from the CPL. A referenced Track File that is in the package and whose header metadata can be read is reported when it carries neither an ANC Data Descriptor nor a VBI Data Descriptor (ST 436-1). Conformance of the Track File to Sections 5.1 and 5.5 is checked by the rules of those clauses.";

/// A CDPSequence Resource does not reference an Ancillary Data Track File
/// (§6.3.5).
const ANC_ELEMENT: &str = "§5.5: an Ancillary Data Track File conforms to ST 436-1 (2013 edition in all three editions of ST 2067-2). Each frame-wrapped ANC element (key byte 13 17h, byte 15 02h; ANC Data Descriptor) and VI element (byte 15 01h; VBI Data Descriptor) of the essence partitions is read: its length field is 4 bytes, BER long form (§7.1, §6.1); its value is the Number of packets (lines) followed by that many structures of Line Number, Wrapping Type, Payload Sample Coding, Payload Sample Count and Payload Array (Table 7, Table 4), ending where the element ends; each Wrapping Type and Payload Sample Coding is one the table defines (ANC: no 1-bit codings, which are reserved; VI: 10 to 12 reserved); the array's element length is 1 (§5.4) and it holds the samples its count gives (8-bit: a byte each; 10-bit: three in four bytes; 1-bit: eight in a byte). Padding is not checked: Annex B allows several schemes and §5.4 lets decoders accept others. Elements larger than 4 MiB and encrypted essence are not read. Once per Track File, at the first element that breaks the layout, with how many do.";

/// An ANC or VI element of an Ancillary Data Track File does not have the ST 436-1 layout (§5.5).
pub static AncillaryElementMalformed: Rule<E> = Rule {
    name: "AncillaryElementMalformed",
    category: Category::Data,
    description: "An ANC or VI element of an Ancillary Data Track File does not have the layout ST 436-1 gives it (a 4-byte length, the packet count and the packet structures with their payload arrays) (§5.5).",
    example: Some("An ANC element whose Number of ANC packets is 1 but which ends after those two bytes"),
    editions: &[
        checked(E::V2013, "5.5", Shall).interpret(ANC_ELEMENT, None),
        checked(E::V2016, "5.5", Shall).interpret(ANC_ELEMENT, None),
        checked(E::V2020, "5.5", Shall).interpret(ANC_ELEMENT, None),
    ],
};

const CDP_PACKETS: &str = "§5.6: a CDP Track File contains only the ST 334-1 Table 1 payload 'Closed captioning (CEA-708) (CDP)' with its §5.3.1, which the sentence itself sums up as only DID 61h (161h) with SDID 1 (101h). That is what is checked, on the Track File a CDPSequence Resource plays, from its well-formed elements (see AncillaryElementMalformed): with an ANC Data Descriptor, each ANC packet has DID 61h and SDID 01h (the low 8 bits, so the parity bits of a 10-bit coding are not compared), and since ST 334-1 §5.3.1 places the packet in the vertical ancillary area (§4), a HANC wrapping type (11h to 14h) is reported; with a VBI Data Descriptor, each VI line is reported, as it is not an ANC packet at all. The CDP itself, whose syntax ST 334-1 §5.3.1 takes from ST 334-2, is not parsed: §5.6 names the payload by its DID and SDID. 2016 references ST 334-1:2007, 2020 ST 334-1:2015; Table 1 and §5.3.1 are the same in both. Once per Track File, at the first such packet or line, with how many there are.";

/// A CDP Track File carries an ANC packet other than an ST 334-1 CDP (§5.6).
pub static CDPTrackFileNonCdpPacket: Rule<E> = Rule {
    name: "CDPTrackFileNonCdpPacket",
    category: Category::Data,
    description: "A CDP Track File shall contain only the ST 334-1 closed captioning (CEA-708) payload, i.e. only DID 61h with SDID 01h (§5.6).",
    example: Some("An ANC packet with DID 41h and SDID 05h in the Track File a CDPSequence plays"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 has no CDP Track Files.", None),
        checked(E::V2016, "5.6", Shall).interpret(CDP_PACKETS, None),
        checked(E::V2020, "5.6", Shall).interpret(CDP_PACKETS, None),
    ],
};

pub static CDPResourceNotAncillaryTrackFile: Rule<E> = Rule {
    name: "CDPResourceNotAncillaryTrackFile",
    category: Category::Reference,
    description: "All CDPSequence elements shall contain Resource elements of type TrackFileResourceType that reference a CDP Track File that conforms to Section 5.6 (§6.3.5).",
    example: Some("A CDPSequence Resource whose TrackFileId names a Timed Text Track File"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 has no CDP Virtual Track.", None),
        checked(E::V2016, "6.3.5", Shall).interpret(CDP_REF, None),
        checked(E::V2020, "6.3.5", Shall).interpret(CDP_REF, None),
    ],
};

const CDP_REF: &str = "A CDP Track File is an Ancillary Data Track File (§5.6). A Resource without a TrackFileId is not of TrackFileResourceType and is reported from the CPL. A referenced Track File that is in the package and whose header metadata can be read is reported when it carries no ANC Data Descriptor (ST 436-1): CDP packets (ST 334-1) are ANC packets, so a VBI Data Descriptor does not fit either. Whether it carries only CDP packets needs the essence and is not checked.";

/// A Resource of a timed text Virtual Track is not of TrackFileResourceType (§6.3.3).
pub static TimedTextResourceNotTrackFile: Rule<E> = Rule {
    name: "TimedTextResourceNotTrackFile",
    category: Category::Subtitle,
    description: "Each Resource within a Data Essence (2013, 2016) / Timed Text (2020) Virtual Track shall be of type TrackFileResourceType (§6.3.3).",
    example: Some("<cc:SubtitlesSequence>…<Resource xsi:type=\"MarkerResourceType\">"),
    editions: &[
        checked(E::V2013, "6.3.3", Shall).interpret("Read from the xsi:type of each Resource of a Table 14 sequence in the source XML. A type in the CPL namespace other than TrackFileResourceType is reported; a type of another namespace may derive from it and is not.", None),
        checked(E::V2016, "6.3.3", Shall).interpret("Read from the xsi:type of each Resource of a Table 14 sequence in the source XML. A type in the CPL namespace other than TrackFileResourceType is reported; a type of another namespace may derive from it and is not.", None),
        checked(E::V2020, "6.3.3", Shall).interpret("Read from the xsi:type of each Resource of a Table 14 sequence in the source XML. A type in the CPL namespace other than TrackFileResourceType is reported; a type of another namespace may derive from it and is not.", None),
    ],
};

/// A stereoscopic Resource and its LeftEye and RightEye differ in SourceDuration or EditRate, or an eye repeats (Annex D, 2020 Annex C).
pub static StereoResourceTiming: Rule<E> = Rule {
    name: "StereoResourceTiming",
    category: Category::Timing,
    description: "A StereoImageTrackFileResourceType and its LeftEye and RightEye elements shall have the same SourceDuration (2013) / the same SourceDuration and EditRate, with a RepeatCount of 1 on each eye (2016 Annex D, 2020 Annex C).",
    example: Some("<Resource xsi:type=\"cc:StereoImageTrackFileResourceType\"><SourceDuration>48</SourceDuration>…<cc:LeftEye>…<SourceDuration>24</SourceDuration>"),
    editions: &[
        checked(E::V2013, "D", Shall).interpret("Compared on the effective values: SourceDuration, else IntrinsicDuration minus EntryPoint (ST 2067-3).", None),
        checked(E::V2016, "D", Shall).interpret("Compared on the effective values: SourceDuration, else IntrinsicDuration minus EntryPoint; EditRate, else the Composition Edit Rate (ST 2067-3). An eye without RepeatCount repeats once.", None),
        checked(E::V2020, "C", Shall).interpret("Compared on the effective values: SourceDuration, else IntrinsicDuration minus EntryPoint; EditRate, else the Composition Edit Rate (ST 2067-3). An eye without RepeatCount repeats once.", None),
    ],
};

/// The LeftEye and RightEye of a stereoscopic Resource reference the same Track File (Annex D, 2020 Annex C).
pub static StereoEyesSameTrackFile: Rule<E> = Rule {
    name: "StereoEyesSameTrackFile",
    category: Category::Reference,
    description: "A StereoImageTrackFileResourceType shall represent stereoscopic content consisting of two Track Files, each of monoscopic essence (2013, 2016 Annex D; 2020 Annex C).",
    example: Some("<cc:LeftEye>…<TrackFileId>urn:uuid:X</TrackFileId>…<cc:RightEye>…<TrackFileId>urn:uuid:X</TrackFileId>"),
    editions: &[
        checked(E::V2013, "D", Shall).interpret("Two Track Files: the TrackFileIds of LeftEye and RightEye differ. Whether the essence is monoscopic is not read.", None),
        checked(E::V2016, "D", Shall).interpret("Two Track Files: the TrackFileIds of LeftEye and RightEye differ. Whether the essence is monoscopic is not read.", None),
        checked(E::V2020, "C", Shall).interpret("Two Track Files: the TrackFileIds of LeftEye and RightEye differ. Whether the essence is monoscopic is not read.", None),
    ],
};

/// A Packing List carries a GroupId (2016, 2020 §7.3.3).
pub static PackingListGroupIdPresent: Rule<E> = Rule {
    name: "PackingListGroupIdPresent",
    category: Category::Structure,
    description:
        "The GroupId element should not be present in the Packing List (2016, 2020 §7.3.3).",
    example: Some("<PackingList>…<GroupId>urn:uuid:…</GroupId>…"),
    editions: &[
        absent(E::V2013)
            .verified()
            .interpret("2013 §7.4 only says GroupId is ignored.", None),
        checked(E::V2016, "7.3.3", Should),
        checked(E::V2020, "7.3.3", Should),
    ],
};

/// A font resource of a Timed Text Track File uses the media type application/x-font-opentype (2020 §5.4.6).
pub static FontMediaTypeLegacy: Rule<E> = Rule {
    name: "FontMediaTypeLegacy",
    category: Category::Subtitle,
    description: "The media type application/x-font-opentype should not be used, unless compatibility with earlier versions of ST 2067-2 is desired (2020 §5.4.6).",
    example: Some("<DCTimedTextResourceSubDescriptor><MIMEType>application/x-font-opentype</MIMEType>"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 requires application/x-font-opentype.", None),
        absent(E::V2016).verified().interpret("2016 requires application/x-font-opentype.", None),
        checked(E::V2020, "5.4.6", Should)
            .severity(Severity::Info)
            .reason("Whether compatibility with earlier editions is wanted cannot be seen in the file.")
            .interpret("Read from the MIMEType of the DCTimedTextResourceSubDescriptors in the header metadata.", None),
    ],
};

/// The Active Area Rectangle with its offsets does not fit in the Display Rectangle (Annex H, 2020 Annex G).
pub static ActiveAreaOutsideDisplay: Rule<E> = Rule {
    name: "ActiveAreaOutsideDisplay",
    category: Category::Video,
    description: "The Active Rectangle Width and Height values shall be no greater than the Display Width and Display Height, taking into account any Active X Offset and Active Y Offset (2013, 2016 Annex H; 2020 Annex G).",
    example: Some("<DisplayWidth>1920</DisplayWidth><ActiveWidth>1920</ActiveWidth><ActiveXOffset>10</ActiveXOffset>"),
    editions: &[
        checked(E::V2013, "H", Shall).interpret("Read from the picture descriptor in the header metadata of the Track File: ActiveXOffset + ActiveWidth ≤ DisplayWidth and ActiveYOffset + ActiveHeight ≤ DisplayHeight, with the defaults of the annex table (Display Width and Height, offsets 0). Not checked without a Display Width or Height.", None),
        checked(E::V2016, "H", Shall).interpret("Read from the picture descriptor in the header metadata of the Track File: ActiveXOffset + ActiveWidth ≤ DisplayWidth and ActiveYOffset + ActiveHeight ≤ DisplayHeight, with the defaults of the annex table (Display Width and Height, offsets 0). Not checked without a Display Width or Height.", None),
        checked(E::V2020, "G", Shall).interpret("Read from the picture descriptor in the header metadata of the Track File: ActiveXOffset + ActiveWidth ≤ DisplayWidth and ActiveYOffset + ActiveHeight ≤ DisplayHeight, with the defaults of the annex table (Display Width and Height, offsets 0). Not checked without a Display Width or Height.", None),
    ],
};

/// An Active X or Y Offset is negative (Annex H, 2020 Annex G).
pub static ActiveAreaOffsetNegative: Rule<E> = Rule {
    name: "ActiveAreaOffsetNegative",
    category: Category::Video,
    description: "The Active X Offset and Active Y Offset values shall not be negative (2013, 2016 Annex H; 2020 Annex G).",
    example: Some("<ActiveXOffset>-8</ActiveXOffset>"),
    editions: &[
        checked(E::V2013, "H", Shall).interpret("Read from the picture descriptor in the header metadata of the Track File. Active X Offset and Active Y Offset are UInt32 in the MXF descriptor, so a Track File cannot store a negative value: an offset meant as negative reads as a very large one, and ActiveAreaOutsideDisplay reports it. This rule reports a value that reads as negative.", None),
        checked(E::V2016, "H", Shall).interpret("Read from the picture descriptor in the header metadata of the Track File. Active X Offset and Active Y Offset are UInt32 in the MXF descriptor, so a Track File cannot store a negative value: an offset meant as negative reads as a very large one, and ActiveAreaOutsideDisplay reports it. This rule reports a value that reads as negative.", None),
        checked(E::V2020, "G", Shall).interpret("Read from the picture descriptor in the header metadata of the Track File. Active X Offset and Active Y Offset are UInt32 in the MXF descriptor, so a Track File cannot store a negative value: an offset meant as negative reads as a very large one, and ActiveAreaOutsideDisplay reports it. This rule reports a value that reads as negative.", None),
    ],
};

/// An Image Track File that uses ST 429-6 for frame integrity names a cipher (2016, 2020 §5.2.4).
pub static FrameIntegrityCipherAlgorithm: Rule<E> = Rule {
    name: "FrameIntegrityCipherAlgorithm",
    category: Category::Security,
    description: "When an Image Track File conforms to ST 429-6 to enable frame integrity checks, the Cipher Algorithm ID shall be 'no cipher algorithm used' (all zero) (2016, 2020 §5.2.4).",
    example: Some("A CryptographicContext with the frame-integrity Cryptographic Key ID and CipherAlgorithm AES-128-CBC"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 has no frame integrity clause.", None),
        checked(E::V2016, "5.2.4", Shall).interpret("Read from the CryptographicContext in the header metadata. A file is taken to use ST 429-6 for frame integrity when its Cryptographic Key ID is the fixed value of §5.2.4; a file encrypted for protection is not constrained.", None),
        checked(E::V2020, "5.2.4", Shall).interpret("Read from the CryptographicContext in the header metadata. A file is taken to use ST 429-6 for frame integrity when its Cryptographic Key ID is the fixed value of §5.2.4; a file encrypted for protection is not constrained.", None),
    ],
};

/// An Image Track File that uses ST 429-6 for frame integrity does not name HMAC-SHA1 as its MIC algorithm (2016, 2020 §5.2.4).
pub static FrameIntegrityMicAlgorithm: Rule<E> = Rule {
    name: "FrameIntegrityMicAlgorithm",
    category: Category::Security,
    description: "When an Image Track File conforms to ST 429-6 to enable frame integrity checks, the MIC Algorithm ID shall be 060e2b34.04010107.02090202.01000000 (HMAC-SHA1 with 128-bit key) (2016, 2020 §5.2.4).",
    example: Some("A frame-integrity CryptographicContext whose MICAlgorithm is all zero"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 has no frame integrity clause.", None),
        checked(E::V2016, "5.2.4", Shall).interpret("Read from the CryptographicContext in the header metadata of a file that uses ST 429-6 for frame integrity (no cipher, or the fixed Cryptographic Key ID of §5.2.4). Byte 8 of the UL (registry version) is not compared.", None),
        checked(E::V2020, "5.2.4", Shall).interpret("Read from the CryptographicContext in the header metadata of a file that uses ST 429-6 for frame integrity (no cipher, or the fixed Cryptographic Key ID of §5.2.4). Byte 8 of the UL (registry version) is not compared.", None),
    ],
};

/// An Image Track File that uses ST 429-6 without a cipher does not carry the fixed Cryptographic Key ID (2016, 2020 §5.2.4).
pub static FrameIntegrityKeyId: Rule<E> = Rule {
    name: "FrameIntegrityKeyId",
    category: Category::Security,
    description: "When an Image Track File conforms to ST 429-6 to enable frame integrity checks, the Cryptographic Key ID shall be 42b5ea14-233d-415c-b7d8-8b2dbd95ad39 (2016, 2020 §5.2.4).",
    example: Some("A CryptographicContext with no cipher algorithm and a random Cryptographic Key ID"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 has no frame integrity clause.", None),
        checked(E::V2016, "5.2.4", Shall).interpret("Read from the CryptographicContext in the header metadata. A file whose Cipher Algorithm ID is 'no cipher' is taken to use ST 429-6 for frame integrity.", None),
        checked(E::V2020, "5.2.4", Shall).interpret("Read from the CryptographicContext in the header metadata. A file whose Cipher Algorithm ID is 'no cipher' is taken to use ST 429-6 for frame integrity.", None),
    ],
};

/// The body partitions of a frame-wrapped Track File are not 60 ± 6 s apart (§5.1.3).
pub static BodyPartitionSpacing: Rule<E> = Rule {
    name: "BodyPartitionSpacing",
    category: Category::Container,
    description: "With the exception of the last body partition, the body partitions of a frame-wrapped Track File shall occur every 60 ± 6 s (§5.1.3).",
    example: Some("A frame-wrapped image Track File with one body partition every 120 s"),
    editions: &[
        checked(E::V2013, "5.1.3", Shall).interpret("The partitions are found from the Random Index Pack or the PreviousPartition links; the time between two essence partitions is read from the index tables (the edit units at their BodyOffsets, at the IndexEditRate). Frame wrapping is read from the essence container label of the header partition; the encrypted Generic Container label (byte 14 0Bh) and the multiple-mappings label (7Fh) do not give the wrapping and are not taken as frame-wrapped. Not checked when the partitions or the index cannot be read.", None),
        checked(E::V2016, "5.1.3", Shall).interpret("The partitions are found from the Random Index Pack or the PreviousPartition links; the time between two essence partitions is read from the index tables (the edit units at their BodyOffsets, at the IndexEditRate). Frame wrapping is read from the essence container label of the header partition; the encrypted Generic Container label (byte 14 0Bh) and the multiple-mappings label (7Fh) do not give the wrapping and are not taken as frame-wrapped. Not checked when the partitions or the index cannot be read.", None),
        checked(E::V2020, "5.1.3", Shall).interpret("The partitions are found from the Random Index Pack or the PreviousPartition links; the time between two essence partitions is read from the index tables (the edit units at their BodyOffsets, at the IndexEditRate). Frame wrapping is read from the essence container label of the header partition; the encrypted Generic Container label (byte 14 0Bh) and the multiple-mappings label (7Fh) do not give the wrapping and are not taken as frame-wrapped. Not checked when the partitions or the index cannot be read.", None),
    ],
};

/// An index table segment is not in the partition right after the essence partition it indexes (§5.1.4).
pub static IndexPartitionNotFollowing: Rule<E> = Rule {
    name: "IndexPartitionNotFollowing",
    category: Category::Container,
    description: "At each partition point in a Track File, the index partition shall follow the essence partition that it indexes (§5.1.4).",
    example: Some("All index table segments in the footer partition of a file with several body partitions"),
    editions: &[
        checked(E::V2013, "5.1.4", Shall).interpret("Each index table segment indexes the essence partition that holds the stream offset of its first edit unit; it is expected in the partition that comes right after that essence partition ('follow' is read as 'is the next partition in the file'). A segment repeated elsewhere, e.g. in the footer as ST 377-1 allows, is not reported when the same segment (same IndexSID, IndexStartPosition and IndexDuration) is also in its right place. Generic Stream Partitions are not essence partitions. Not checked when the partitions or the index cannot be read.", None),
        checked(E::V2016, "5.1.4", Shall).interpret("Each index table segment indexes the essence partition that holds the stream offset of its first edit unit; it is expected in the partition that comes right after that essence partition ('follow' is read as 'is the next partition in the file'). A segment repeated elsewhere, e.g. in the footer as ST 377-1 allows, is not reported when the same segment (same IndexSID, IndexStartPosition and IndexDuration) is also in its right place. Generic Stream Partitions are not essence partitions. Not checked when the partitions or the index cannot be read.", None),
        checked(E::V2020, "5.1.4", Shall).interpret("Each index table segment indexes the essence partition that holds the stream offset of its first edit unit; it is expected in the partition that comes right after that essence partition ('follow' is read as 'is the next partition in the file'). A segment repeated elsewhere, e.g. in the footer as ST 377-1 allows, is not reported when the same segment (same IndexSID, IndexStartPosition and IndexDuration) is also in its right place. Generic Stream Partitions are not essence partitions. Not checked when the partitions or the index cannot be read.", None),
    ],
};

const UTF8_DOCS: &str = "Checked on the CPL, the Packing Lists, the Output Profile Lists, the Sidecar Composition Maps and any other asset a Packing List lists as XML, and on the timed text document of each Timed Text Track File: bytes in UTF-16 or otherwise not UTF-8, and an XML declaration that names another encoding. The bytes are read on a package read from a local folder; of a package given in memory only the declarations are read. The Asset Map is checked under ST 429-9 Annex A.3 (AssetMapNotUtf8).";

/// An XML document of the package is not UTF-8 (§4.3).
pub static XmlDocumentNotUtf8: Rule<E> = Rule {
    name: "XmlDocumentNotUtf8",
    category: Category::Structure,
    description: "XML documents shall use UTF-8 encoding (§4.3).",
    example: Some("<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>"),
    editions: &[
        checked(E::V2013, "4.3", Shall).interpret(UTF8_DOCS, None),
        checked(E::V2016, "4.3", Shall).interpret(UTF8_DOCS, None),
        checked(E::V2020, "4.3", Shall).interpret(UTF8_DOCS, None),
    ],
};

/// The timed text document has no single TimedTextResourceID (2013 §5.4.3).
pub static TimedTextResourceIdMissing: Rule<E> = Rule {
    name: "TimedTextResourceIdMissing",
    category: Category::Subtitle,
    description: "The metadata element of the head element of the timed text document shall contain a single instance of the TimedTextResourceID element (2013 §5.4.3).",
    example: Some("<tt><head><metadata/></head>…"),
    editions: &[
        checked(E::V2013, "5.4.3", Shall).interpret("Read from the timed text document in the essence of the Timed Text Track File.", None),
        absent(E::V2016).verified().interpret("2016 makes the element optional (may).", None),
        absent(E::V2020).verified().interpret("2020 makes the element optional (may).", None),
    ],
};

/// The TimedTextResourceID of the document differs from the descriptor's Resource ID (§5.4.3).
pub static TimedTextResourceIdMismatch: Rule<E> = Rule {
    name: "TimedTextResourceIdMismatch",
    category: Category::Subtitle,
    description: "The UUID value of the TimedTextResourceID element shall equal the UUID value of the Resource ID item of the Timed Text Descriptor (§5.4.3).",
    example: Some("<TimedTextResourceID>urn:uuid:…01</TimedTextResourceID> with ResourceID urn:uuid:…02"),
    editions: &[
        checked(E::V2013, "5.4.3", Shall).interpret("Read from the timed text document in the essence of the Timed Text Track File and the descriptor in its header metadata.", None),
        checked(E::V2016, "5.4.3", Shall).interpret("Read from the timed text document in the essence of the Timed Text Track File and the descriptor in its header metadata.", None),
        checked(E::V2020, "5.4.3", Shall).interpret("Read from the timed text document in the essence of the Timed Text Track File and the descriptor in its header metadata.", None),
    ],
};

/// The root xml:lang of the timed text document is not the single language of the Track File (§5.4.3).
pub static TimedTextRootLanguage: Rule<E> = Rule {
    name: "TimedTextRootLanguage",
    category: Category::Subtitle,
    description: "If the data essence is associated with a single primary language, the xml:lang attribute of the root <tt> element shall identify the primary language (§5.4.3).",
    example: Some("<tt xml:lang=\"fr\"> in a Track File whose RFC5646LanguageTagList is en"),
    editions: &[
        checked(E::V2013, "5.4.3", Shall).interpret("The languages of the Track File are those of its RFC 5646 Language Tag List (§5.4.4). With one tag, the root xml:lang must identify that language: 'identify the primary language' is read as naming the same primary language subtag (the part before the first '-', compared without case), so en-US identifies en; region, script and other subtags are not compared. With several, which is primary is not recorded, so the root is not checked.", None),
        checked(E::V2016, "5.4.3", Shall).interpret("The languages of the Track File are those of its RFC 5646 Language Tag List (§5.4.4). With one tag, the root xml:lang must identify that language: 'identify the primary language' is read as naming the same primary language subtag (the part before the first '-', compared without case), so en-US identifies en; region, script and other subtags are not compared. With several, which is primary is not recorded, so the root is not checked.", None),
        checked(E::V2020, "5.4.3", Shall).interpret("The languages of the Track File are those of its RFC 5646 Language Tag List (§5.4.4). With one tag, the root xml:lang must identify that language: 'identify the primary language' is read as naming the same primary language subtag (the part before the first '-', compared without case), so en-US identifies en; region, script and other subtags are not compared. With several, which is primary is not recorded, so the root is not checked.", None),
    ],
};

const LANGUAGE_LISTED: &str = "§5.4.4: the RFC 5646 Language Tag List indicates the languages of the data essence. The document says which languages its content is in with xml:lang, so a language its content declares that the list does not name is one the list fails to indicate. Checked when the list is present (its absence is a definition, §5.4.4, and the list's syntax is checked under the annex). Read are the root xml:lang and the xml:lang of the body, div and p elements, the content structure whose language a reader takes as the language of the text: each non-empty value must name the primary language subtag (the part before the first '-', compared without case) of a tag of the list, as for the root language under §5.4.3. With a single tag the root xml:lang is left to TimedTextRootLanguage. Not read: anything in the head (ttm:title, ttm:desc, ttm:copyright, styling, foreign metadata), which describes the document rather than being its text; span and br, since whether a phrase in another language within a paragraph makes that language one of the essence is a reading the text does not settle (span is reported for review under TimedTextSpanLanguageNotListed); and the codes und, zxx, mul and mis, which name no particular language. Whether the text is in the languages it declares is not checked; a listed language that no text or image uses is reported for review under TimedTextListedLanguageUnused. At most 64 distinct values are read.";

/// The timed text document declares a language the descriptor's RFC 5646 Language Tag List does not name (§5.4.4).
pub static TimedTextLanguageNotListed: Rule<E> = Rule {
    name: "TimedTextLanguageNotListed",
    category: Category::Subtitle,
    description: "The value of the RFC 5646 Language Tag List shall indicate the languages associated with the data essence: a language the timed text document declares with xml:lang is missing from the list (§5.4.4).",
    example: Some("<p xml:lang=\"fr\"> in a Track File whose RFC5646LanguageTagList is en"),
    editions: &[
        checked(E::V2013, "5.4.4", Shall).interpret(LANGUAGE_LISTED, None),
        checked(E::V2016, "5.4.4", Shall).interpret(LANGUAGE_LISTED, None),
        checked(E::V2020, "5.4.4", Shall).interpret(LANGUAGE_LISTED, None),
    ],
};

const SPAN_LANGUAGE: &str = "§5.4.4: the RFC 5646 Language Tag List indicates the languages of the data essence. Read are the non-empty xml:lang values of span elements in the body; each must name the primary language subtag (the part before the first '-', compared without case) of a tag of the list. Checked when the list is present. The codes und, zxx, mul and mis name no particular language and are not reported. xml:lang on body, div and p is TimedTextLanguageNotListed. At most 64 distinct values are read.";

const SPAN_LANGUAGE_CONTESTED: &str = "Whether a phrase in another language within a paragraph (a quotation, a name) makes that language one 'associated with the data essence' is a reading the text does not settle, so it is reported for review, not as an error.";

/// A span of the timed text document declares a language the Language Tag List does not name (§5.4.4).
pub static TimedTextSpanLanguageNotListed: Rule<E> = Rule {
    name: "TimedTextSpanLanguageNotListed",
    category: Category::Subtitle,
    description: "The value of the RFC 5646 Language Tag List shall indicate the languages associated with the data essence (§5.4.4): a span of the timed text document declares, with xml:lang, a language the list does not name.",
    example: Some("<p>He said <span xml:lang=\"fr\">bonjour</span></p> in a Track File whose RFC5646LanguageTagList is en"),
    editions: &[
        checked(E::V2013, "5.4.4", Shall).severity(Severity::Warning).reason(SPAN_LANGUAGE_CONTESTED).interpret(SPAN_LANGUAGE, None),
        checked(E::V2016, "5.4.4", Shall).severity(Severity::Warning).reason(SPAN_LANGUAGE_CONTESTED).interpret(SPAN_LANGUAGE, None),
        checked(E::V2020, "5.4.4", Shall).severity(Severity::Warning).reason(SPAN_LANGUAGE_CONTESTED).interpret(SPAN_LANGUAGE, None),
    ],
};

const LISTED_UNUSED: &str = "§5.4.4: the RFC 5646 Language Tag List indicates the languages of the data essence. The language of each piece of text in the body, and of each body element with smpte:backgroundImage (an image), is its effective xml:lang: that of the nearest element that has one, the root's when none below it does. A tag of the list whose primary language subtag (the part before the first '-', compared without case) is that of no text and no image is reported. Checked only when the list is present, the body has text or images, and the language of every text and image is known and particular (not empty, und, zxx, mul or mis), since content of unknown language could be in any listed language; tags und, zxx, mul and mis are not reported. Not checked either when the document declares a language the list does not name (TimedTextLanguageNotListed, or with a single tag TimedTextRootLanguage): the list and the document disagree already. Whether the text or the image really is in the language declared is not something the files show. At most 64 distinct languages are read.";

const LISTED_UNUSED_CONTESTED: &str = "Whether a list that names more languages than the text uses fails to 'indicate the languages associated with the data essence' is a reading the text does not settle (a list may name a language the Track File is meant for), so it is reported for review, not as an error.";

/// The Language Tag List names a language no text or image of the timed text document is in (§5.4.4).
pub static TimedTextListedLanguageUnused: Rule<E> = Rule {
    name: "TimedTextListedLanguageUnused",
    category: Category::Subtitle,
    description: "The value of the RFC 5646 Language Tag List shall indicate the languages associated with the data essence (§5.4.4): the list names a language that no text or image of the timed text document is in.",
    example: Some("RFC5646LanguageTagList en,fr for a document whose text is all xml:lang=\"en\""),
    editions: &[
        checked(E::V2013, "5.4.4", Shall).severity(Severity::Warning).reason(LISTED_UNUSED_CONTESTED).interpret(LISTED_UNUSED, None),
        checked(E::V2016, "5.4.4", Shall).severity(Severity::Warning).reason(LISTED_UNUSED_CONTESTED).interpret(LISTED_UNUSED, None),
        checked(E::V2020, "5.4.4", Shall).severity(Severity::Warning).reason(LISTED_UNUSED_CONTESTED).interpret(LISTED_UNUSED, None),
    ],
};

/// An image the timed text document references is not carried as an Ancillary Resource with the required id and type (§5.4.5).
pub static TimedTextImageResourceMissing: Rule<E> = Rule {
    name: "TimedTextImageResourceMissing",
    category: Category::Subtitle,
    description: "For each distinct image URI referenced, an image resource shall be carried as an Ancillary Resource in the same Track File, with MIME type image/png and an AncillaryResourceID that is the Type 5 UUID of the URI (NameSpace_URL, SHA-1) (§5.4.5).",
    example: Some("<div smpte:backgroundImage=\"a.png\"/> with no Ancillary Resource urn:uuid:<Type 5 of a.png>"),
    editions: &[
        checked(E::V2013, "5.4.5", Shall).interpret("Images are the smpte:backgroundImage values of the document that are not fragments; the Ancillary Resources are the DCTimedTextResourceSubDescriptors of the header metadata.", None),
        checked(E::V2016, "5.4.5", Shall).interpret("Images are the smpte:backgroundImage values of the document that are not fragments; the Ancillary Resources are the DCTimedTextResourceSubDescriptors of the header metadata.", None),
        checked(E::V2020, "5.4.5", Shall).interpret("Images are the smpte:backgroundImage values of the document that are not fragments, and the src values of TTML2 image elements (IMSC 1.1 §9.4.4) that are neither fragments nor data: URLs; the Ancillary Resources are the DCTimedTextResourceSubDescriptors of the header metadata.", None),
    ],
};

/// A font family the timed text document references is not carried as an Ancillary Resource with the required id (§5.4.6).
pub static TimedTextFontResourceMissing: Rule<E> = Rule {
    name: "TimedTextFontResourceMissing",
    category: Category::Subtitle,
    description: "For each distinct font family that is referenced and not a generic font family, a font resource shall be carried as an Ancillary Resource in the same Track File, with MIME type application/x-font-opentype (2013, 2016) / font/otf or application/x-font-opentype (2020) and an AncillaryResourceID that is the Type 5 UUID of the family name (Name Space ID b6cc57a0-87e7-4e75-b1c3-3359f3ae8817) (§5.4.6).",
    example: Some("<p tts:fontFamily=\"Arial\"> with no Ancillary Resource urn:uuid:fe16f8e4-57a9-56b5-a93c-6c27d6f61619"),
    editions: &[
        checked(E::V2013, "5.4.6", Shall).interpret("Font families are the tts:fontFamily values of the document, split at commas, without surrounding quotes, generic families left out.", None),
        checked(E::V2016, "5.4.6", Shall).interpret("Font families are the tts:fontFamily values of the document, split at commas, without surrounding quotes, generic families left out.", None),
        checked(E::V2020, "5.4.6", Shall).interpret("Font families are the tts:fontFamily values of the document, split at commas, without surrounding quotes, generic families left out.", None),
    ],
};

/// Two image resources of a timed text Track File share a URI (2013, 2016 §5.4.5).
pub static TimedTextImageUriDuplicate: Rule<E> = Rule {
    name: "TimedTextImageUriDuplicate",
    category: Category::Subtitle,
    description: "No two image resources referenced in a single Track File shall have identical URI (2013, 2016 §5.4.5).",
    example: Some("Two image/png DCTimedTextResourceSubDescriptors with the same AncillaryResourceID"),
    editions: &[
        checked(E::V2013, "5.4.5", Shall).interpret("The AncillaryResourceID of an image resource is the Type 5 UUID of its URI (§5.4.5), and that id is all that ties a resource to a URI: a resource whose id is made from no URI the document references is no image resource of that URI (TimedTextImageResourceMissing reports the URI). So two image resources have the same URI exactly when two image/png Ancillary Resources (DCTimedTextResourceSubDescriptors) share an AncillaryResourceID, which is what is reported.", None),
        checked(E::V2016, "5.4.5", Shall).interpret("The AncillaryResourceID of an image resource is the Type 5 UUID of its URI (§5.4.5), and that id is all that ties a resource to a URI: a resource whose id is made from no URI the document references is no image resource of that URI (TimedTextImageResourceMissing reports the URI). So two image resources have the same URI exactly when two image/png Ancillary Resources (DCTimedTextResourceSubDescriptors) share an AncillaryResourceID, which is what is reported.", None),
        absent(E::V2020).verified().interpret("2020 drops the sentence.", None),
    ],
};

const IMAGE_SRGB: &str = "§5.4.5: the color space of each image resource is sRGB (IEC 61966-2-1). An image resource is a PNG file (the note of §5.4.5, IMSC 1.1), whose colour space is what its chunks before the image data declare (PNG Second Edition §11.3.3). Read from the first 64 KiB of each image/png Ancillary Resource: an sRGB chunk declares sRGB; otherwise a cHRM chunk whose white point or a primary is more than 0.01 from sRGB's (0.3127, 0.3290; 0.64, 0.33; 0.30, 0.60; 0.15, 0.06), or a gAMA more than 5% from 0.45455, declares another color space and is reported. An image with an iCCP chunk before IDAT is not reported: colour management uses its ICC profile in place of cHRM and gAMA (PNG §11.3.3.3), and the profile is not read. An image that declares no colour space is not reported either: the pixels do not say which space they are in. An encrypted resource is not read.";

/// A timed text image resource declares a color space other than sRGB (2020 §5.4.5).
pub static TimedTextImageNotSrgb: Rule<E> = Rule {
    name: "TimedTextImageNotSrgb",
    category: Category::Subtitle,
    description: "The color space of each image resource shall be sRGB (2020 §5.4.5): a PNG image resource whose cHRM or gAMA chunk declares another color space.",
    example: Some("a PNG with a gAMA chunk of 1.0 (linear) and no sRGB chunk"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 has no color space requirement for images.", None),
        absent(E::V2016).verified().interpret("2016 has no color space requirement for images.", None),
        checked(E::V2020, "5.4.5", Shall).interpret(IMAGE_SRGB, None),
    ],
};

/// A TrackFileResourceType of the Main Image track plays a Track File that declares stereoscopic essence (§6.3.1).
pub static StereoscopicTrackFileInMonoscopicResource: Rule<E> = Rule {
    name: "StereoscopicTrackFileInMonoscopicResource",
    category: Category::Reference,
    description: "Stereoscopic image essence (pairs of left and right eye frames) shall be played by Resources of type StereoImageTrackFileResourceType (§6.3.1).",
    example: Some("A TrackFileResourceType of a MainImageSequence whose Track File carries a StereoscopicPictureSubDescriptor"),
    editions: &[
        checked(E::V2013, "6.3.1", Shall).interpret("Stereoscopic essence is recognised by the StereoscopicPictureSubDescriptor of its picture descriptor (left and right eye frames in one Track File); a Track File without it is taken as monoscopic, as nothing else in its header metadata says otherwise.", None),
        checked(E::V2016, "6.3.1", Shall).interpret("Stereoscopic essence is recognised by the StereoscopicPictureSubDescriptor of its picture descriptor (left and right eye frames in one Track File); a Track File without it is taken as monoscopic, as nothing else in its header metadata says otherwise.", None),
        checked(E::V2020, "6.3.1", Shall).interpret("Stereoscopic essence is recognised by the StereoscopicPictureSubDescriptor of its picture descriptor (left and right eye frames in one Track File); a Track File without it is taken as monoscopic, as nothing else in its header metadata says otherwise.", None),
    ],
};

const MONO_IN_STEREO: &str = "§6.3.1: if the underlying image essence consists of pairs of left and right eye frames, each MainImageSequence element contains StereoImageTrackFileResourceType Resources. Read as: a Composition whose MainImageSequence plays a StereoImageTrackFileResourceType Resource in one segment has stereoscopic image essence, so a segment whose MainImageSequence plays only TrackFileResourceType Resources is reported, once per segment; the detail says when such a Resource plays a Track File that is an eye of a stereoscopic Resource elsewhere. A Sequence that mixes the two types is ST 2067-3 ResourceTypeMixed, and a plain Resource whose Track File itself declares stereoscopic essence is StereoscopicTrackFileInMonoscopicResource. A Composition with no stereoscopic Resource is not checked: a Track File without a StereoscopicPictureSubDescriptor records nowhere that it is one eye of a pair.";

const MONO_IN_STEREO_CONTESTED: &str = "Whose 'underlying image essence' §6.3.1 means is contested: the Composition's (each MainImageSequence element then plays stereoscopic Resources) or that of each Resource, in which case a monoscopic segment of a stereoscopic Composition (a title card, say) meets it, and the annex on StereoImageTrackFileResourceType calls each eye's Track File monoscopic essence. So it is reported for review, not as an error.";

/// A segment plays plain image Resources while the Composition's image is stereoscopic in another (§6.3.1).
pub static MonoscopicResourceInStereoscopicComposition: Rule<E> = Rule {
    name: "MonoscopicResourceInStereoscopicComposition",
    category: Category::Reference,
    description: "If the underlying image essence consists of pairs of left and right eye frames, each MainImageSequence element shall contain Resources of type StereoImageTrackFileResourceType (§6.3.1): one segment's MainImageSequence plays StereoImageTrackFileResourceType Resources, another's only TrackFileResourceType Resources.",
    example: Some("Segment 1: a StereoImageTrackFileResourceType Resource; segment 2: a TrackFileResourceType Resource on the left eye's Track File"),
    editions: &[
        checked(E::V2013, "6.3.1", Shall).severity(Severity::Warning).reason(MONO_IN_STEREO_CONTESTED).interpret(MONO_IN_STEREO, None),
        checked(E::V2016, "6.3.1", Shall).severity(Severity::Warning).reason(MONO_IN_STEREO_CONTESTED).interpret(MONO_IN_STEREO, None),
        checked(E::V2020, "6.3.1", Shall).severity(Severity::Warning).reason(MONO_IN_STEREO_CONTESTED).interpret(MONO_IN_STEREO, None),
    ],
};

const BOTH_EYES: &str ="Annex D (2013, 2016) / Annex C (2020): the Track Files referenced by the LeftEye and RightEye elements contain the views associated with the left and right eyes of the viewer, so a Track File is the left eye or the right eye, not both. Reported when one TrackFileId is the LeftEye of one StereoImageTrackFileResourceType of the Composition and the RightEye of another (a pair of Track Files swapped from one Resource to the next, or a Track File standing in for either eye), once per Track File, at the Resource where it changes eye. Both eyes of one Resource on one Track File is StereoEyesSameTrackFile. Which eye a picture was made for is not recorded in the files: a Track File used as the same eye throughout is not checked further.";

/// One Track File is the left eye of one stereoscopic Resource and the right eye of another (Annex D/C).
pub static StereoTrackFileBothEyes: Rule<E> = Rule {
    name: "StereoTrackFileBothEyes",
    category: Category::Reference,
    description: "The Track Files referenced by the LeftEye and RightEye elements shall contain views associated with the left and right eyes of the viewer (2013, 2016 Annex D; 2020 Annex C): one Track File is the LeftEye of one stereoscopic Resource and the RightEye of another.",
    example: Some("Resource 1: LeftEye A, RightEye B; Resource 2: LeftEye B, RightEye A"),
    editions: &[
        checked(E::V2013, "D", Shall).interpret(BOTH_EYES, None),
        checked(E::V2016, "D", Shall).interpret(BOTH_EYES, None),
        checked(E::V2020, "C", Shall).interpret(BOTH_EYES, None),
    ],
};

/// An eye of a stereoscopic Resource plays a Track File that declares stereoscopic essence (Annex D, 2020 Annex C).
pub static StereoEyeNotMonoscopic: Rule<E> = Rule {
    name: "StereoEyeNotMonoscopic",
    category: Category::Reference,
    description: "Each of the two Track Files of a StereoImageTrackFileResourceType shall consist of monoscopic essence (2013, 2016 Annex D; 2020 Annex C).",
    example: Some("A LeftEye whose Track File carries a StereoscopicPictureSubDescriptor"),
    editions: &[
        checked(E::V2013, "D", Shall).interpret("A Track File whose picture descriptor has a StereoscopicPictureSubDescriptor holds both eyes, so it is not monoscopic; a Track File without it is taken as monoscopic.", None),
        checked(E::V2016, "D", Shall).interpret("A Track File whose picture descriptor has a StereoscopicPictureSubDescriptor holds both eyes, so it is not monoscopic; a Track File without it is taken as monoscopic.", None),
        checked(E::V2020, "C", Shall).interpret("A Track File whose picture descriptor has a StereoscopicPictureSubDescriptor holds both eyes, so it is not monoscopic; a Track File without it is taken as monoscopic.", None),
    ],
};

/// An image resource of a timed text Track File is not a PNG file (2013, 2016 §5.4.5).
pub static TimedTextImageNotPng: Rule<E> = Rule {
    name: "TimedTextImageNotPng",
    category: Category::Subtitle,
    description: "The format of each image resource of a timed text Track File shall be PNG as specified in SMPTE ST 2052-1 (2013, 2016 §5.4.5).",
    example: Some("An image/png Ancillary Resource whose Generic Stream starts with FF D8 FF (a JPEG), or a PNG file one of whose chunks has a wrong CRC"),
    editions: &[
        checked(E::V2013, "5.4.5", Shall).interpret("The image/png Ancillary Resources are found by the EssenceStreamID of their DCTimedTextResourceSubDescriptor. ST 2052-1:2010 defines PNG by ISO/IEC 15948:2003. Each image is read whole up to 64 MiB; of a larger file only the first 64 MiB are checked: image data that does not end within them is not inflated, and the bytes after them are not read. Each image is checked against PNG (ISO/IEC 15948:2003, the same text as the W3C PNG Second Edition): the signature; each chunk's length, its type of four letters with an uppercase third letter, and its CRC; IHDR first, once, 13 bytes, with a non-zero size, a bit depth its colour type allows, compression and filter method 0 and interlace method 0 or 1; the order and counts Table 5.3 gives the critical chunks and the ancillary chunks it lists; a PLTE chunk for colour type 3 and none for colour types 0 and 4, with 1 to 256 entries and no more than the bit depth can index; no tRNS chunk for colour types 4 and 6, which carry an alpha channel; at least one IDAT chunk, all consecutive; IEND last, empty, with nothing after it; and the image data: the IDAT data together is one zlib datastream (deflate, a window of at most 32768 bytes, no preset dictionary, a matching Adler-32) that inflates to exactly the size IHDR gives, one filter type byte (0 to 4) per scanline of each reduced image. The field values of the ancillary chunks are checked where PNG states them as a requirement or a limit: tRNS, bKGD and sBIT of the size the colour type gives, with values within the bit depth and the palette (sBIT greater than zero; for the tRNS and bKGD sample values PNG states no limit of its own, and the bit depth bounds them through §15.2.1, which asks each field to hold to the relationships its chunk defines); cHRM, gAMA and pHYs values of at most 2^31 - 1; a pHYs unit of 0 or 1; an sRGB rendering intent of 0 to 3; keywords, profile names and palette names of 1 to 79 printable Latin-1 characters without leading, trailing or double spaces; compression method 0 and a whole, valid zlib datastream in iCCP, zTXt and iTXt (at most 16 MiB of them inflated per image); no null character in a text, UTF-8 in the iTXt translated keyword and text, an iTXt compression flag of 0 or 1 (its compression method is read only when the flag is 1) and a language tag of hyphen-separated words of 1 to 8 letters and digits; hIST only with PLTE, one entry per palette entry, and nonzero for each index the pixels use; sPLT sample depth 8 or 16, whole entries in decreasing order of frequency, and a name no other sPLT chunk has; and the tIME month, day, hour, minute and second within their ranges. For an indexed-colour image whose palette has fewer entries than its bit depth can index, or that has a hIST chunk, the image data is unfiltered and each pixel's palette index is checked to be within the palette (§11.2.3 calls an out-of-range index an error); scanlines over 16 MiB are not unfiltered. Not reported, as PNG recommends them rather than requiring them: an sRGB chunk together with iCCP, tEXt text outside Latin-1, control characters in iTXt text. Nor what PNG asks only of encoders and tells decoders to ignore: gAMA and cHRM values other than the sRGB ones next to an sRGB chunk (§11.3.3.5), and the compression method of uncompressed iTXt text. Not checked: the colour space of an embedded ICC profile (that needs the ICC specification) and the pixels themselves. Extra bytes after the zlib datastream, and image data that inflates past the size IHDR gives, are Errors because the IDAT data together is one zlib datastream that decompresses to exactly the filtered image. Image data that inflates to more than 1 GiB is not checked to its end.", None),
        checked(E::V2016, "5.4.5", Shall).interpret("The image/png Ancillary Resources are found by the EssenceStreamID of their DCTimedTextResourceSubDescriptor. ST 2052-1 is cited undated; its 2010 and 2013 editions both define PNG by ISO/IEC 15948:2003. Each image is read whole up to 64 MiB; of a larger file only the first 64 MiB are checked: image data that does not end within them is not inflated, and the bytes after them are not read. Each image is checked against PNG (ISO/IEC 15948:2003, the same text as the W3C PNG Second Edition): the signature; each chunk's length, its type of four letters with an uppercase third letter, and its CRC; IHDR first, once, 13 bytes, with a non-zero size, a bit depth its colour type allows, compression and filter method 0 and interlace method 0 or 1; the order and counts Table 5.3 gives the critical chunks and the ancillary chunks it lists; a PLTE chunk for colour type 3 and none for colour types 0 and 4, with 1 to 256 entries and no more than the bit depth can index; no tRNS chunk for colour types 4 and 6, which carry an alpha channel; at least one IDAT chunk, all consecutive; IEND last, empty, with nothing after it; and the image data: the IDAT data together is one zlib datastream (deflate, a window of at most 32768 bytes, no preset dictionary, a matching Adler-32) that inflates to exactly the size IHDR gives, one filter type byte (0 to 4) per scanline of each reduced image. The field values of the ancillary chunks are checked where PNG states them as a requirement or a limit: tRNS, bKGD and sBIT of the size the colour type gives, with values within the bit depth and the palette (sBIT greater than zero; for the tRNS and bKGD sample values PNG states no limit of its own, and the bit depth bounds them through §15.2.1, which asks each field to hold to the relationships its chunk defines); cHRM, gAMA and pHYs values of at most 2^31 - 1; a pHYs unit of 0 or 1; an sRGB rendering intent of 0 to 3; keywords, profile names and palette names of 1 to 79 printable Latin-1 characters without leading, trailing or double spaces; compression method 0 and a whole, valid zlib datastream in iCCP, zTXt and iTXt (at most 16 MiB of them inflated per image); no null character in a text, UTF-8 in the iTXt translated keyword and text, an iTXt compression flag of 0 or 1 (its compression method is read only when the flag is 1) and a language tag of hyphen-separated words of 1 to 8 letters and digits; hIST only with PLTE, one entry per palette entry, and nonzero for each index the pixels use; sPLT sample depth 8 or 16, whole entries in decreasing order of frequency, and a name no other sPLT chunk has; and the tIME month, day, hour, minute and second within their ranges. For an indexed-colour image whose palette has fewer entries than its bit depth can index, or that has a hIST chunk, the image data is unfiltered and each pixel's palette index is checked to be within the palette (§11.2.3 calls an out-of-range index an error); scanlines over 16 MiB are not unfiltered. Not reported, as PNG recommends them rather than requiring them: an sRGB chunk together with iCCP, tEXt text outside Latin-1, control characters in iTXt text. Nor what PNG asks only of encoders and tells decoders to ignore: gAMA and cHRM values other than the sRGB ones next to an sRGB chunk (§11.3.3.5), and the compression method of uncompressed iTXt text. Not checked: the colour space of an embedded ICC profile (that needs the ICC specification) and the pixels themselves. Extra bytes after the zlib datastream, and image data that inflates past the size IHDR gives, are Errors because the IDAT data together is one zlib datastream that decompresses to exactly the filtered image. Image data that inflates to more than 1 GiB is not checked to its end.", None),
        absent(E::V2020).verified().interpret("2020 leaves the image format to IMSC 1.1 (a Note) and asks for the sRGB color space instead.", None),
    ],
};

/// A font resource of a timed text Track File is not an OpenType font file (2020 §5.4.6).
pub static TimedTextFontNotOpenType: Rule<E> = Rule {
    name: "TimedTextFontNotOpenType",
    category: Category::Subtitle,
    description: "Each font resource of a timed text Track File shall be an OpenType font file as specified in ISO/IEC 14496-22 (2020 §5.4.6).",
    example: Some("A font/otf Ancillary Resource whose Generic Stream starts with wOFF (a WOFF file)"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 asks font resources to conform to ISO/IEC 14496-18, which is not available to imferno; not checked.", None),
        absent(E::V2016).verified().interpret("2016 asks font resources to conform to ISO/IEC 14496-18, which is not available to imferno; not checked.", None),
        checked(E::V2020, "5.4.6", Shall).interpret("The font Ancillary Resources (font/otf, application/x-font-opentype) are found by the EssenceStreamID of their DCTimedTextResourceSubDescriptor; each shall start with the sfnt version of an OpenType font (00010000h or 'OTTO') or the tag of a font collection ('ttcf'). The tables of the font are not read.", None),
    ],
};

/// The Packing List Id of an Output Profile List (or, 2020, a Sidecar Composition Map) is not the Id element of the document (§7.3.1 Table 19).
pub static AssetIdDocumentIdMismatch: Rule<E> = Rule {
    name: "AssetIdDocumentIdMismatch",
    category: Category::Reference,
    description: "The Packing List Id of an Output Profile List (2016, 2020) or a Sidecar Composition Map (2020) shall be the Id element of that document (§7.3.1 Table 19).",
    example: Some("PKL <Id>urn:uuid:…01</Id> for an OPL whose <Id> is urn:uuid:…02"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 Table 18 lists only the CPL and Track Files.", None),
        checked(E::V2016, "7.3.1", Shall).interpret("Checked on the Output Profile Lists of the package; Table 19 of 2016 has no Sidecar Composition Map.", None),
        checked(E::V2020, "7.3.1", Shall).interpret("Checked on the Output Profile Lists and Sidecar Composition Maps of the package.", None),
    ],
};

/// The Signature of the CPL has no KeyInfo element (§6.9).
pub static SignatureKeyInfoMissing: Rule<E> = Rule {
    name: "SignatureKeyInfoMissing",
    category: Category::Structure,
    description: "The Signature of the CPL has no KeyInfo element (§6.9).",
    example: Some("<ds:Signature><ds:SignedInfo>…</ds:SignedInfo><ds:SignatureValue>…</ds:SignatureValue></ds:Signature>"),
    editions: &[
        checked(E::V2013, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
        checked(E::V2016, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
        checked(E::V2020, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
    ],
};

/// The Signature of the CPL has an Object element, or a Reference whose URI attribute is not the empty string (§6.9).
pub static SignatureNotEnveloped: Rule<E> = Rule {
    name: "SignatureNotEnveloped",
    category: Category::Structure,
    description: "The Signature of the CPL has an Object element, or a Reference whose URI attribute is not the empty string (§6.9).",
    example: Some("<ds:Reference URI=\"#cpl\">…</ds:Reference>"),
    editions: &[
        checked(E::V2013, "6.9", Shall).interpret("A Reference without a URI attribute does not have it set to the empty string and is reported.", None),
        checked(E::V2016, "6.9", Shall).interpret("A Reference without a URI attribute does not have it set to the empty string and is reported.", None),
        checked(E::V2020, "6.9", Shall).interpret("A Reference without a URI attribute does not have it set to the empty string and is reported.", None),
    ],
};

/// A Reference of the CPL Signature does not hold exactly one DigestMethod element with the SHA-256 algorithm (http://www.w3.org/2001/04/xmlenc#sha256) (§6.9).
pub static SignatureDigestMethod: Rule<E> = Rule {
    name: "SignatureDigestMethod",
    category: Category::Structure,
    description: "A Reference of the CPL Signature does not hold exactly one DigestMethod element with the SHA-256 algorithm (http://www.w3.org/2001/04/xmlenc#sha256) (§6.9).",
    example: Some("<ds:DigestMethod Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\"/>"),
    editions: &[
        checked(E::V2013, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
        checked(E::V2016, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
        checked(E::V2020, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
    ],
};

/// A Reference of the CPL Signature does not hold exactly one Transform element with the enveloped-signature algorithm (http://www.w3.org/2000/09/xmldsig#enveloped-signature) (§6.9).
pub static SignatureTransform: Rule<E> = Rule {
    name: "SignatureTransform",
    category: Category::Structure,
    description: "A Reference of the CPL Signature does not hold exactly one Transform element with the enveloped-signature algorithm (http://www.w3.org/2000/09/xmldsig#enveloped-signature) (§6.9).",
    example: Some("<ds:Reference URI=\"\"><ds:DigestMethod …/>…</ds:Reference>  <!-- no Transform -->"),
    editions: &[
        checked(E::V2013, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
        checked(E::V2016, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
        checked(E::V2020, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
    ],
};

/// The CanonicalizationMethod of the CPL Signature is not http://www.w3.org/TR/2001/REC-xml-c14n-20010315 (§6.9).
pub static SignatureCanonicalizationMethod: Rule<E> = Rule {
    name: "SignatureCanonicalizationMethod",
    category: Category::Structure,
    description: "The CanonicalizationMethod of the CPL Signature is not http://www.w3.org/TR/2001/REC-xml-c14n-20010315 (§6.9).",
    example: Some("<ds:CanonicalizationMethod Algorithm=\"http://www.w3.org/2001/10/xml-exc-c14n#\"/>"),
    editions: &[
        checked(E::V2013, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
        checked(E::V2016, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
        checked(E::V2020, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
    ],
};

/// The SignatureMethod of the CPL Signature is not http://www.w3.org/2001/04/xmldsig-more#rsa-sha256 (§6.9).
pub static SignatureMethod: Rule<E> = Rule {
    name: "SignatureMethod",
    category: Category::Structure,
    description: "The SignatureMethod of the CPL Signature is not http://www.w3.org/2001/04/xmldsig-more#rsa-sha256 (§6.9).",
    example: Some("<ds:SignatureMethod Algorithm=\"http://www.w3.org/2000/09/xmldsig#rsa-sha1\"/>"),
    editions: &[
        checked(E::V2013, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
        checked(E::V2016, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
        checked(E::V2020, "6.9", Shall).interpret("Checked on the CPL's text, in every edition alike.", None),
    ],
};

/// X.509 certificates are used, but the KeyInfo of the CPL Signature holds no X509Data element, or an X509Data element without exactly one X509IssuerSerial and one X509Certificate (§6.9).
pub static SignatureX509Data: Rule<E> = Rule {
    name: "SignatureX509Data",
    category: Category::Structure,
    description: "X.509 certificates are used, but the KeyInfo of the CPL Signature holds no X509Data element, or an X509Data element without exactly one X509IssuerSerial and one X509Certificate (§6.9).",
    example: Some("<ds:KeyInfo><ds:X509Data><ds:X509Certificate>…</ds:X509Certificate></ds:X509Data></ds:KeyInfo>  <!-- no X509IssuerSerial -->"),
    editions: &[
        checked(E::V2013, "6.9", Shall).interpret("X.509 certificates are taken to be used when the Signer or the KeyInfo of the Signature holds an X509Data element.", None),
        checked(E::V2016, "6.9", Shall).interpret("X.509 certificates are taken to be used when the Signer or the KeyInfo of the Signature holds an X509Data element.", None),
        checked(E::V2020, "6.9", Shall).interpret("X.509 certificates are taken to be used when the Signer or the KeyInfo of the Signature holds an X509Data element.", None),
    ],
};

/// The KeyInfo of the CPL Signature does not hold the entire certificate chain of the signer: an issuer's certificate is missing, or a certificate is not signed by the issuer certificate KeyInfo carries (§6.9).
pub static SignatureChainIncomplete: Rule<E> = Rule {
    name: "SignatureChainIncomplete",
    category: Category::Security,
    description: "The KeyInfo of the CPL Signature does not hold the entire certificate chain of the signer: an issuer's certificate is missing, or a certificate is not signed by the issuer certificate KeyInfo carries (§6.9).",
    example: Some("<ds:KeyInfo> with the signer's certificate but not the certificate of its issuer"),
    editions: &[
        checked(E::V2013, "6.9", Shall).interpret("Starting from the signer's certificate, each certificate's issuer shall be among the certificates of KeyInfo and its key shall verify the certificate's signature, up to a self-signed root whose own key verifies it. Whether that root is trusted, and revocation, cannot be checked from the files.", None),
        checked(E::V2016, "6.9", Shall).interpret("Starting from the signer's certificate, each certificate's issuer shall be among the certificates of KeyInfo and its key shall verify the certificate's signature, up to a self-signed root whose own key verifies it. Whether that root is trusted, and revocation, cannot be checked from the files.", None),
        checked(E::V2020, "6.9", Shall).interpret("Starting from the signer's certificate, each certificate's issuer shall be among the certificates of KeyInfo and its key shall verify the certificate's signature, up to a self-signed root whose own key verifies it. Whether that root is trusted, and revocation, cannot be checked from the files.", None),
    ],
};

/// An X509IssuerSerial in the KeyInfo of the CPL Signature does not name the X509Certificate of its X509Data: the issuer or serial number differ (§6.9).
pub static SignatureIssuerSerialMismatch: Rule<E> = Rule {
    name: "SignatureIssuerSerialMismatch",
    category: Category::Security,
    description: "An X509IssuerSerial in the KeyInfo of the CPL Signature does not name the X509Certificate of its X509Data: the issuer or serial number differ (§6.9).",
    example: Some("<ds:X509SerialNumber>99</ds:X509SerialNumber> next to a certificate with serial number 4097"),
    editions: &[
        checked(E::V2013, "6.9", Shall).interpret("Each X509Data shall correspond to one certificate: its X509SerialNumber is compared with the certificate's serial number and its X509IssuerName (read as an RFC 2253 name, spaces and ASCII case ignored) with the certificate's issuer. An issuer name with an attribute type imferno has no OID for is not compared.", None),
        checked(E::V2016, "6.9", Shall).interpret("Each X509Data shall correspond to one certificate: its X509SerialNumber is compared with the certificate's serial number and its X509IssuerName (read as an RFC 2253 name, spaces and ASCII case ignored) with the certificate's issuer. An issuer name with an attribute type imferno has no OID for is not compared.", None),
        checked(E::V2020, "6.9", Shall).interpret("Each X509Data shall correspond to one certificate: its X509SerialNumber is compared with the certificate's serial number and its X509IssuerName (read as an RFC 2253 name, spaces and ASCII case ignored) with the certificate's issuer. An issuer name with an attribute type imferno has no OID for is not compared.", None),
    ],
};

/// An X509IssuerName of the CPL (in the Signer or in KeyInfo) is not a distinguished name in the RFC 2253 string form (§6.9).
pub static SignatureIssuerName: Rule<E> = Rule {
    name: "SignatureIssuerName",
    category: Category::Structure,
    description: "An X509IssuerName of the CPL (in the Signer or in KeyInfo) is not a distinguished name in the RFC 2253 string form (§6.9).",
    example: Some("<ds:X509IssuerName>CN=&lt;root&gt;</ds:X509IssuerName>"),
    editions: &[
        checked(E::V2013, "6.9", Shall).interpret("Read with the RFC 2253 §3 grammar and what §4 lets readers accept (spaces around separators, ';' as a separator, quoted values), and '=' or '#' inside a value without an escape, as RFC 4514 allows: a base64 dnQualifier ends in '='. Attribute type keywords are not checked against a list.", None),
        checked(E::V2016, "6.9", Shall).interpret("Read with the RFC 2253 §3 grammar and what §4 lets readers accept (spaces around separators, ';' as a separator, quoted values), and '=' or '#' inside a value without an escape, as RFC 4514 allows: a base64 dnQualifier ends in '='. Attribute type keywords are not checked against a list.", None),
        checked(E::V2020, "6.9", Shall).interpret("Read with the RFC 2253 §3 grammar and what §4 lets readers accept (spaces around separators, ';' as a separator, quoted values), and '=' or '#' inside a value without an escape, as RFC 4514 allows: a base64 dnQualifier ends in '='. Attribute type keywords are not checked against a list.", None),
    ],
};

/// Which X509IssuerName SignatureIssuerNameNotStrict reads, in every edition.
macro_rules! issuer_name_strict_read {
    () => {
        " Read only for an X509IssuerName that SignatureIssuerName reads and that names the issuer of its certificate (the X509Certificate of the same X509Data; for the Signer, the KeyInfo certificate it names)."
    };
}

/// What SignatureIssuerNameNotStrict compares in 2013 and 2016 (XML
/// Signature 1.0, RFC 2253).
macro_rules! issuer_name_strict_2253 {
    () => {
        concat!(issuer_name_strict_read!(), " It is compared with the way RFC 2253 §2 converts that issuer name to a string: the RDNs last first, separated by ',' and '+', with no spaces around ',', '+' or '='; no quoted values; a type of the §2.3 table (CN, L, ST, O, OU, C, STREET, DC, UID) by its keyword, without an 'OID.' prefix; a type written as an OID with its value as '#' and the hex of its BER encoding (§2.4); each other value exactly as the certificate holds it (case and spaces included); and, as XML Signature adds, ASCII control characters escaped as a backslash and two hex digits. Not reported, as the texts leave them open: the case of a keyword; how a type outside the §2.3 table, such as dnQualifier, is written (§2.3 has types of 'a published table' of LDAP written by name, but lists only nine); '=' in a value with or without a backslash (RFC 2253 §2.4 does not escape it, its §3 grammar does); a trailing space escaped either way; other characters escaped that need not be; and a '#' value after a keyword.")
    };
}

/// What SignatureIssuerNameNotStrict compares in 2020 (XML Signature 1.1,
/// RFC 4514).
macro_rules! issuer_name_strict_4514 {
    () => {
        concat!(issuer_name_strict_read!(), " It is compared with the string form of RFC 4514 for that issuer name: the RDNs last first, separated by ',' and '+', with no spaces around ',', '+' or '=', no ';' and no quoted values (none of which the §3 grammar has); a type of the §3 table (CN, L, ST, O, OU, C, STREET, DC, UID) by its keyword, without an 'OID.' prefix; a type written as an OID with its value as '#' and the hex of its BER encoding (§2.4); each other value exactly as the certificate holds it (case and spaces included); and NUL escaped as '\\00' (§2.4). Other control characters may be left unescaped: §2.4 does not require their escape. Not reported, as the texts leave them open: the case of a keyword; how a type outside the §3 table, such as dnQualifier, is written; '=' in a value with or without a backslash; a trailing space escaped either way; other characters escaped that need not be; and a '#' value after a keyword.")
    };
}

/// Why SignatureIssuerNameNotStrict is a Warning.
const ISSUER_NAME_CONTESTED: &str = "What 'compliant with RFC 2253' asks of a name is contested: the exact string an RFC 2253 §2 converter writes, or any string an RFC 2253 reader accepts (§4: spaces around separators, ';', quotes), which SignatureIssuerName checks. A name that only a reader accepts is reported for review, not as an error.";

/// An X509IssuerName names the right issuer but is not written the way RFC 2253 §2 writes it (§6.9).
pub static SignatureIssuerNameNotStrict: Rule<E> = Rule {
    name: "SignatureIssuerNameNotStrict",
    category: Category::Structure,
    description: "The Distinguished Name value in all X509IssuerName elements shall be compliant with RFC 2253 as specified in W3C XML Signature Syntax and Processing (§6.9): an X509IssuerName names its certificate's issuer, but not in the form RFC 2253 §2 writes that name (spaces around separators, ';', quotes, an OID for a keyword, an OID followed by a plain string value, a value in another case).",
    example: Some("<ds:X509IssuerName>dnQualifier=…, CN=.root, OU=…, O=…</ds:X509IssuerName>"),
    editions: &[
        checked(E::V2013, "6.9", Shall)
            .severity(Severity::Warning)
            .reason(ISSUER_NAME_CONTESTED)
            .interpret(concat!("2013 cites W3C XML Signature Syntax and Processing of 12 February 2002, whose §4.4.4 says a name SHOULD follow RFC 2253 and adds escaping rules.", issuer_name_strict_2253!()), None),
        checked(E::V2016, "6.9", Shall)
            .severity(Severity::Warning)
            .reason(ISSUER_NAME_CONTESTED)
            .interpret(concat!("2016 cites W3C XML Signature Syntax and Processing of 12 February 2002, whose §4.4.4 says a name SHOULD follow RFC 2253 and adds escaping rules.", issuer_name_strict_2253!()), None),
        checked(E::V2020, "6.9", Shall)
            .severity(Severity::Warning)
            .reason(ISSUER_NAME_CONTESTED)
            .interpret(concat!("2020 cites XML Signature Syntax and Processing Version 1.1 (11 April 2013), whose §4.5.4 points at RFC 4514 §3 rather than RFC 2253; that grammar has no spaces around separators, no ';' and no quotes.", issuer_name_strict_4514!()), None),
    ],
};

const KIND_READ: &str = "Read for each Resource of the Sequence that names a Track File (TrackFileId) in the package whose header metadata can be read. The kind of the Track File is read from the File Descriptors in its header metadata: a picture descriptor (RGBA, CDCI or Generic Picture Essence Descriptor, MPEG or other picture subclasses), a sound descriptor (Wave Audio, AES3 or Generic Sound Essence Descriptor, MGA or IAB), or a data descriptor (Timed Text, ANC or VBI Data, ISXD). A Track File whose descriptors give none of these is not reported. Conformance of the Track File to the clauses of Section 5 is checked by the rules of those clauses.";

/// A MainImageSequence Resource references a Track File that is not an Image Track File (§6.3.1).
pub static MainImageResourceNotImageTrackFile: Rule<E> = Rule {
    name: "MainImageResourceNotImageTrackFile",
    category: Category::Reference,
    description: "If the image essence is monoscopic, all MainImageSequence elements shall contain Resource elements of type TrackFileResourceType that reference a Track File that conforms to Section 5.2 (§6.3.1): the Track File a Resource references carries sound or data essence, not image essence.",
    example: Some("A MainImageSequence Resource whose TrackFileId names an Audio Track File"),
    editions: &[
        checked(E::V2013, "6.3.1", Shall).interpret(KIND_READ, None),
        checked(E::V2016, "6.3.1", Shall).interpret(KIND_READ, None),
        checked(E::V2020, "6.3.1", Shall).interpret(KIND_READ, None),
    ],
};

/// A MainAudioSequence Resource references a Track File that is not an Audio Track File (§6.3.2).
pub static AudioResourceNotAudioTrackFile: Rule<E> = Rule {
    name: "AudioResourceNotAudioTrackFile",
    category: Category::Reference,
    description: "Each MainAudioSequence element shall contain Resource elements of type TrackFileResourceType that reference an Audio Track File conforming to Section 5.3 (§6.3.2): the Track File a Resource references carries image or data essence, not sound essence.",
    example: Some("A MainAudioSequence Resource whose TrackFileId names an Image Track File"),
    editions: &[
        checked(E::V2013, "6.3.2", Shall).interpret(KIND_READ, None),
        checked(E::V2016, "6.3.2", Shall).interpret(KIND_READ, None),
        checked(E::V2020, "6.3.2", Shall).interpret(KIND_READ, None),
    ],
};

const TT_KIND_READ: &str = "Read for each Resource of a Table 14 sequence that names a Track File (TrackFileId) in the package whose header metadata can be read: the Track File is reported when it carries no Timed Text Descriptor (ST 429-5) and does carry a picture, sound or other data descriptor. Conformance of the Track File to the clauses of Section 5.4 is checked by the rules of those clauses.";

/// A timed text Resource references a Track File that is not a Timed Text Track File (§6.3.3).
pub static TimedTextResourceNotTimedTextTrackFile: Rule<E> = Rule {
    name: "TimedTextResourceNotTimedTextTrackFile",
    category: Category::Subtitle,
    description: "Each Resource within a Data Essence (2013, 2016) / Timed Text (2020) Virtual Track shall reference a Track File that conforms to Section 5.4 (§6.3.3): the Track File a Resource references carries no Timed Text Descriptor.",
    example: Some("A SubtitlesSequence Resource whose TrackFileId names an Image Track File"),
    editions: &[
        checked(E::V2013, "6.3.3", Shall).interpret(TT_KIND_READ, None),
        checked(E::V2016, "6.3.3", Shall).interpret(TT_KIND_READ, None),
        checked(E::V2020, "6.3.3", Shall).interpret(TT_KIND_READ, None),
    ],
};

/// How the active intervals of a timed text document are read, for
/// §6.3.3 and the sparse timed text annex: `ttml1` for 2013 and 2016,
/// `ttml2` for 2020.
macro_rules! tt_timing_read {
    (ttml10) => {
        "The active intervals are read from the timed text document in the essence of the Track File, following the timing model of TTML 1.0 (§10) and the SMIL 2.1 semantics it refers to: in a par container (the default) each child's begin and end count from the container's begin, in a seq container from the active end of the previous timed sibling (§10.2.4), and every element is cut off at its parent's end; an element with both end and dur ends at the lesser (§10.2.3); an anonymous span (text) without an end is indefinite in a par container and zero in a seq container (§10.4); a body, div, p or span without an end ends when its last timed child ends, or never when one of them never does. A span is a time container whatever it holds, its text being anonymous spans (§7.1.6, §10.4), so a span of text alone in a seq container never ends, where the later TTML1 editions give it the implicit duration of text. TTML 1.0 gives br no timing attributes and no implicit duration, so br is not a timed element, and it has no image, animate or audio element. TTML 1.0 names no endsync default, leaving it to SMIL 2.1; a container is read as ending with the last of its children to end, as the later editions' endsync all gives for children that all begin. Text that is only white space makes no anonymous span. Clock-time and offset-time are read: a frame is one of ttp:frameRate divisions of a second of media time (§6.2.4; the later editions divide by the effective frame rate, ttp:frameRate times ttp:frameRateMultiplier), a sub-frame one of ttp:subFrameRate divisions of a frame (§6.2.9), a tick one of ttp:tickRate divisions of a second (§6.2.10). Not evaluated, as TTML 1.0 leaves them to SMIL 2.1, which imferno does not read: a dur of zero (the later editions permit it as a deliberate divergence from SMIL 2.1), and a set element with neither end nor dur, whose implicit duration TTML 1.0 does not define. A document whose timing is not evaluated (those, a time expression or timing parameter that cannot be read, the smpte time base in discontinuous marker mode, more than 100 000 nodes including anonymous spans, more than 64 levels of elements, a document that is not UTF-8 or not TTML) is named in IMFERNO:Mxf/TimedTextTimingNotChecked; an encrypted one in IMFERNO:Package/EncryptedEssenceNotChecked."
    };
    (ttml1) => {
        "The active intervals are read from the timed text document in the essence of the Track File, following the TTML1 timing model (§10) and the SMIL semantics it refers to: in a par container (the default) each child's begin and end count from the container's begin, in a seq container from the active end of the previous timed sibling (TTML1 Annex N.2.2), and every element is cut off at its parent's end; an element with both end and dur ends at the lesser; an anonymous span (text), br, set or text-only span without an end is indefinite in a par container and zero in a seq container (§10.4); a body, div, p or other span without an end ends when its last timed child ends (endsync all), or never when one of them never does. Text that is only white space makes no anonymous span. Clock-time (with frames at ttp:frameRate times ttp:frameRateMultiplier) and offset-time (h, m, s, ms, f, t at ttp:tickRate) are read. A document whose timing is not evaluated (a time expression or timing parameter that cannot be read, the smpte time base in discontinuous marker mode, more than 100 000 nodes including anonymous spans, more than 64 levels of elements, a document that is not UTF-8 or not TTML) is named in IMFERNO:Mxf/TimedTextTimingNotChecked; an encrypted one in IMFERNO:Package/EncryptedEssenceNotChecked."
    };
    (ttml2) => {
        "The active intervals are read from the timed text document in the essence of the Track File, following the TTML2 timing model (§12) and the SMIL semantics it refers to: in a par container (the default) each child's begin and end count from the container's begin, in a seq container from the active end of the previous timed sibling (TTML2 Annex I.2.2), and every element is cut off at its parent's end; an element with both end and dur ends at the lesser; an anonymous span (text), animate, audio, br, image, set or text-only span without an end is indefinite in a par container and zero in a seq container (§12.4); a body, div, p or other span without an end ends when its last timed child ends (endsync all), or never when one of them never does. Text that is only white space makes no anonymous span. Clock-time (with frames at ttp:frameRate times ttp:frameRateMultiplier) and offset-time (h, m, s, ms, f, t at ttp:tickRate) are read. A document whose timing is not evaluated (a time expression or timing parameter that cannot be read, the smpte time base in discontinuous marker mode, more than 100 000 nodes including anonymous spans, more than 64 levels of elements, a document that is not UTF-8 or not TTML) is named in IMFERNO:Mxf/TimedTextTimingNotChecked; an encrypted one in IMFERNO:Package/EncryptedEssenceNotChecked."
    };
}

/// Which TTML each edition reaches, and from which text imferno reads it.
macro_rules! tt_cites {
    (2013) => {
        "ST 2067-2:2013 cites TTML 1.0, the W3C Recommendation of 18 November 2010 (also through ST 2052-1:2010); the sections named here are those of TTML 1.0. "
    };
    (2016) => {
        "ST 2067-2:2016 reaches TTML1 through IMSC 1.0 (§5.4.2), which cites TTML1 Second Edition (2013); the TTML1 sections named here are those of the Third Edition (2018), which imferno reads. "
    };
    (2020) => {
        "ST 2067-2:2020 reaches TTML2 through IMSC 1.1 (§5.4.2). "
    };
}

macro_rules! tt_duration_read {
    ($ed:tt, $ttml:tt) => {
        concat!(tt_cites!($ed), "The native duration is the Resource's IntrinsicDuration in Resource edit units (ST 2067-3), taken as seconds at the Resource EditRate (else the Composition's). Reported when an element is active after it, in a document of the media time base (the other time bases are TimedTextNonMediaDurationShort under 2013; ST 2067-2:2016 and 2020 prohibit them through IMSC 1). An element that never ends counts here from its begin; that it never ends is TimedTextActiveWithoutEnd. Times are compared to the millisecond, the resolution of most timed text documents. ", tt_timing_read!($ttml))
    };
}

/// A timed text Resource's IntrinsicDuration ends before the last element of its document (§6.3.3).
pub static TimedTextResourceDurationShort: Rule<E> = Rule {
    name: "TimedTextResourceDurationShort",
    category: Category::Subtitle,
    description: "A timed text Resource must last at least until the last moment any element of its document is active (§6.3.3). Here an element of the document is still active after the Resource's IntrinsicDuration has run out.",
    example: Some("A SubtitlesSequence Resource with IntrinsicDuration 240 at 24/1 (10 s) whose document has <p begin=\"9s\" end=\"12s\">"),
    editions: &[
        checked(E::V2013, "6.3.3", Shall).interpret(tt_duration_read!(2013, ttml10), None),
        checked(E::V2016, "6.3.3", Shall).interpret(tt_duration_read!(2016, ttml1), None),
        checked(E::V2020, "6.3.3", Shall).interpret(tt_duration_read!(2020, ttml2), None),
    ],
};

macro_rules! tt_open_read {
    ($ed:tt, $ttml:tt) => {
        concat!(tt_cites!($ed), "Reported when an element of the body is active and its end, given or implicit, never comes: then there is no time after which the document is inactive, and no duration of the Resource covers it. The element named is the first such element that shows content (text or an image); else the first such leaf that shows none (br, set and the like); else the deepest such container. Reported once per Track File and Resource. ", tt_timing_read!($ttml))
    };
}

/// Why TimedTextActiveWithoutEnd is a Warning, per edition.
macro_rules! tt_open_contested {
    ($annex:literal) => {
        concat!("Contested: ", $annex, " lets the document processing context limit the media times over which a document is active, and a Resource can be read as that limit, so that an element without an end ends with the Resource; read literally, §6.3.3 finds no time after which such an element is inactive.")
    };
}

/// Why TimedTextActiveWithoutEnd is a Warning under 2013.
const TT_OPEN_CONTESTED_2013: &str = "Contested: TTML 1.0 (2010) §6.2.11 places a media time expression on the time line of the media object the document is synchronized with, and a Resource can be read as that media object, so that an element without an end ends with the Resource; read literally, §6.3.3 finds no time after which such an element is inactive.";

/// An element of a timed text document is active and never ends (§6.3.3).
pub static TimedTextActiveWithoutEnd: Rule<E> = Rule {
    name: "TimedTextActiveWithoutEnd",
    category: Category::Subtitle,
    description: "A timed text Resource must last at least until the last moment any element of its document is active (§6.3.3). Here an element is active and never ends, so no duration of the Resource can cover it.",
    example: Some("A timed text document whose body is <div><p>text</p></div>: the text has no end in a parallel container, so it is active indefinitely"),
    editions: &[
        checked(E::V2013, "6.3.3", Shall).severity(Severity::Warning).reason(TT_OPEN_CONTESTED_2013).interpret(tt_open_read!(2013, ttml10), None),
        checked(E::V2016, "6.3.3", Shall).severity(Severity::Warning).reason(tt_open_contested!("TTML1 Annex N.2.3 (TTML1 through IMSC 1.0)")).interpret(tt_open_read!(2016, ttml1), None),
        checked(E::V2020, "6.3.3", Shall).severity(Severity::Warning).reason(tt_open_contested!("TTML2 Annex I.2.3 (TTML2 through IMSC 1.1)")).interpret(tt_open_read!(2020, ttml2), None),
    ],
};

const TT_NON_MEDIA_READ: &str = concat!(tt_cites!(2013), "For a document of the smpte or clock time base (ST 2052-1:2010 leaves ttp:timeBase to TTML 1.0). The time coordinates are taken literally, with coordinate 0 the native start point. smpte: without a ttp:markerMode the mode is continuous, the default of TTML 1.0 (§6.2.6; the later TTML1 editions changed it to discontinuous), and every time expression is then an offset (§10.4). A clock-time with frames is an ST 12-1 time code whose frames count from 0 to ttp:frameRate - 1 within each of its seconds, less the frame codes ttp:dropMode drops (§6.2.3); its frames are counted over the effective frame rate, as a second of a time code is longer or shorter than a second of real time when ttp:frameRateMultiplier is not 1:1 (§6.2.3); a fraction of a second counts as that part of its frames. A time code that names a dropped frame code labels no frame and is not read. Offset-time, which the later editions leave undefined under smpte, is an offset as in the media time base. In discontinuous marker mode the times are markers that are not converted to media time (§6.2.6), and the document is not checked (IMFERNO:Mxf/TimedTextTimingNotChecked). clock: the times are wall-clock times on the clock ttp:clockMode selects (§10.4, §6.2.2), so a begin or end is a time of day whatever its parent, while a dur counts from the element's begin; a frame is one of ttp:frameRate divisions of a second of that clock (§6.2.4, §6.2.11; the later editions make frames under clock an error). The native duration and the comparison are as for TimedTextResourceDurationShort. ", tt_timing_read!(ttml10));

/// Why TimedTextNonMediaDurationShort is a Warning.
const TT_NON_MEDIA_CONTESTED: &str = "Contested: TTML 1.0 (2010) §6.2.11 makes a smpte time expression a SMPTE 12M time coordinate with which the content is to be synchronized, and a clock time expression a coordinate on a real-world time line, so a document that starts at a time code such as 10:00:00:00, or at a time of day, can be read as meant relative to the Resource; read literally, §6.3.3 puts the native start point at coordinate 0.";

/// A timed text document of the smpte or clock time base has an element active after the Resource's native duration (2013 §6.3.3).
pub static TimedTextNonMediaDurationShort: Rule<E> = Rule {
    name: "TimedTextNonMediaDurationShort",
    category: Category::Subtitle,
    description: "A timed text Resource must last at least until the last moment any element of its document is active (2013 §6.3.3). Here the document uses the smpte or clock time base and, with its times counted from 0, an element is still active after the Resource's IntrinsicDuration has run out.",
    example: Some("A SubtitlesSequence Resource of 10 s whose document has ttp:timeBase=\"smpte\" and <p begin=\"10:00:00:00\" end=\"10:00:02:00\">"),
    editions: &[
        checked(E::V2013, "6.3.3", Shall).severity(Severity::Warning).reason(TT_NON_MEDIA_CONTESTED).interpret(TT_NON_MEDIA_READ, None),
        absent(E::V2016).verified().interpret("ST 2067-2:2016 §5.4.2 requires IMSC 1.0, which prohibits the smpte and clock time bases (TimedTextImscProhibitedParameter); a media document is TimedTextResourceDurationShort.", None),
        absent(E::V2020).verified().interpret("ST 2067-2:2020 §5.4.2 requires IMSC 1.1, which prohibits the smpte and clock time bases (TimedTextImscProhibitedParameter); a media document is TimedTextResourceDurationShort.", None),
    ],
};

macro_rules! sparse_read {
    ($ed:tt, $ttml:tt) => {
        concat!(tt_cites!($ed), "Within each Segment, the Resources of each timed text Sequence (the Table 14 Sequences, by Segment and TrackId) are compared with the documents of the Track Files they reference: a Resource plays the region of its document from EntryPoint for SourceDuration (default: IntrinsicDuration less EntryPoint) edit units, taken as seconds at its EditRate. Content is text (an anonymous span), an image, or a div with a background image, while it is active. Reported when the Sequence has more than one Resource and none of them plays content: the annex recommends one Resource there, whose asset carries no content for the length of the Segment. A Sequence is not judged when a Resource's Track File is not in the package (as in a supplemental package), or its document was not evaluated (as for TimedTextResourceDurationShort; under 2016 and 2020 also a document of a time base other than media). ", tt_timing_read!($ttml))
    };
}

/// A Segment's timed text Sequence plays no content but has more than one Resource (2013, 2016 Annex E; 2020 Annex D).
pub static SparseTimedTextNotSingleResource: Rule<E> = Rule {
    name: "SparseTimedTextNotSingleResource",
    category: Category::Subtitle,
    description: "Where a Segment has no timed text for a Virtual Track, the Sequence of that track in the Segment should be one Resource whose asset carries no content for the length of the Segment (2013, 2016 Annex E; 2020 Annex D). Here the Sequence shows no text or image in the Segment, yet uses more than one Resource.",
    example: Some("A Segment whose SubtitlesSequence has two Resources, each playing a stretch of its document in which no paragraph is active"),
    editions: &[
        checked(E::V2013, "E", Should).interpret(sparse_read!(2013, ttml10), None),
        checked(E::V2016, "E", Should).interpret(sparse_read!(2016, ttml1), None),
        checked(E::V2020, "D", Should).interpret(sparse_read!(2020, ttml2), None),
    ],
};

const TRIPLET_READ: &str = "Read from the first encrypted triplets (ST 429-6) of the essence partitions, at most 8, of an Image Track File that uses ST 429-6 for frame integrity (no cipher, or the fixed Cryptographic Key ID of §5.2.4). The items of a triplet are read in order as BER-length-prefixed values: Cryptographic Context Link, Plaintext Offset, Source Key, Source Length, Encrypted Source, then Track File ID, Sequence Number and MIC. Only lengths and these fixed-size values are read; the essence is not decrypted and the MIC is not verified.";

/// An encrypted triplet of a frame-integrity Image Track File has no MIC item (2016, 2020 §5.2.4).
pub static FrameIntegrityMicMissing: Rule<E> = Rule {
    name: "FrameIntegrityMicMissing",
    category: Category::Security,
    description: "When an Image Track File conforms to ST 429-6 to enable frame integrity checks, the MIC item shall be present (2016, 2020 §5.2.4): an encrypted triplet ends before its MIC item, or the MIC is empty.",
    example: Some("A frame-integrity triplet that ends after its Encrypted Source item"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 has no frame integrity clause.", None),
        checked(E::V2016, "5.2.4", Shall).interpret(TRIPLET_READ, None),
        checked(E::V2020, "5.2.4", Shall).interpret(TRIPLET_READ, None),
    ],
};

/// An encrypted triplet of a frame-integrity Image Track File has a Plaintext Offset other than its Source Length (2016, 2020 §5.2.4).
pub static FrameIntegrityPlaintextOffset: Rule<E> = Rule {
    name: "FrameIntegrityPlaintextOffset",
    category: Category::Security,
    description: "When an Image Track File conforms to ST 429-6 to enable frame integrity checks, Plaintext Offset shall be equal to Source Length (2016, 2020 §5.2.4): the whole frame is left in plaintext.",
    example: Some("A frame-integrity triplet with Plaintext Offset 0 and Source Length 1048576"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 has no frame integrity clause.", None),
        checked(E::V2016, "5.2.4", Shall).interpret(TRIPLET_READ, None),
        checked(E::V2020, "5.2.4", Shall).interpret(TRIPLET_READ, None),
    ],
};

const SAMPLE_RATE_READ: &str = "A File Descriptor carries its Sample Rate (Req in ST 377-1 Annex F.2), so a complete mapping carries SampleRate. Checked on the EssenceDescriptors that MainImageSequence, MainAudioSequence and timed text Resources reference through SourceEncoding, read from the CPL source XML; a descriptor of a Multiple Descriptor is not checked.";

/// A CPL EssenceDescriptor of an image, audio or timed text Resource has no SampleRate (§6.8).
pub static EssenceDescriptorSampleRateMissing: Rule<E> = Rule {
    name: "EssenceDescriptorSampleRateMissing",
    category: Category::Data,
    description: "An EssenceDescriptor lacks SampleRate: the entire File Descriptor structure of each referenced Track File shall be mapped to its EssenceDescriptor (§6.8), and Sample Rate is a Required File Descriptor item (ST 377-1).",
    example: Some("<WAVEPCMDescriptor>  <!-- no <SampleRate> --> </WAVEPCMDescriptor>"),
    editions: &[
        checked(E::V2013, "6.8", Shall).interpret(SAMPLE_RATE_READ, None),
        checked(E::V2016, "6.8", Shall).interpret(SAMPLE_RATE_READ, None),
        checked(E::V2020, "6.8", Shall).interpret(SAMPLE_RATE_READ, None),
    ],
};

/// The Block Align of a Wave Audio Essence Descriptor is not the channel count times the bytes per sample (§5.3.4.1, ST 382 §7.2).
pub static WaveBlockAlign: Rule<E> = Rule {
    name: "WaveBlockAlign",
    category: Category::Audio,
    description: "The Block Align of the Wave Audio Essence Descriptor is not Channel Count × floor((Quantization Bits + 7) / 8), as ST 382 §7.2 gives it for uncompressed PCM (§5.3.4.1).",
    example: Some("ChannelCount 6, QuantizationBits 24, BlockAlign 12 (expected 18)"),
    editions: &[
        checked(E::V2013, "5.3.4.1", Shall).interpret("§5.3.4.1: the Top-Level File Package shall reference a Wave Audio Essence Descriptor as specified in ST 382, whose §7.2 gives Block Align for uncompressed PCM as ChannelCount × floor((QuantizationBits + 7) / 8). Checked when the three items are present. ST 2067-2:2013 references ST 382:2007 with Amendments 1 and 2, which do not change this clause.", None),
        checked(E::V2016, "5.3.4.1", Shall).interpret("§5.3.4.1: the Top-Level File Package shall reference a Wave Audio Essence Descriptor as specified in ST 382, whose §7.2 gives Block Align for uncompressed PCM as ChannelCount × floor((QuantizationBits + 7) / 8). Checked when the three items are present. ST 2067-2:2016 references ST 382:2007.", None),
        checked(E::V2020, "5.3.4.1", Shall).interpret("§5.3.4.1: the Top-Level File Package shall reference a Wave Audio Essence Descriptor as specified in ST 382, whose §7.2 gives Block Align for uncompressed PCM as ChannelCount × floor((QuantizationBits + 7) / 8). Checked when the three items are present. ST 2067-2:2020 references ST 382:2007.", None),
    ],
};

/// The Average Bytes Per Second of a Wave Audio Essence Descriptor is not the sampling rate times the Block Align (§5.3.4.1, ST 382 §7.2).
pub static WaveAverageBytesPerSecond: Rule<E> = Rule {
    name: "WaveAverageBytesPerSecond",
    category: Category::Audio,
    description: "The Average Bytes Per Second of the Wave Audio Essence Descriptor is not the data rate of its uncompressed PCM audio, Audio Sampling Rate × Block Align (§5.3.4.1, ST 382 §7.2).",
    example: Some("AudioSampleRate 48000/1, BlockAlign 6, AverageBytesPerSecond 144000 (expected 288000)"),
    editions: &[
        checked(E::V2013, "5.3.4.1", Shall).interpret("§5.3.4.1: a Wave Audio Essence Descriptor as specified in ST 382, whose §7.2 makes Average Bytes Per Second (nAvgBytesPerSec) the average data rate but gives no formula for it; Audio Sampling Rate times Block Align is derived, and is correct for the uncompressed PCM that ST 2067-2 §5.3.3 requires. Checked when the three items are present and the rate is a whole number of samples per second. ST 2067-2:2013 references ST 382:2007 with Amendments 1 and 2, which do not change this clause.", None),
        checked(E::V2016, "5.3.4.1", Shall).interpret("§5.3.4.1: a Wave Audio Essence Descriptor as specified in ST 382, whose §7.2 makes Average Bytes Per Second (nAvgBytesPerSec) the average data rate but gives no formula for it; Audio Sampling Rate times Block Align is derived, and is correct for the uncompressed PCM that ST 2067-2 §5.3.3 requires. Checked when the three items are present and the rate is a whole number of samples per second. ST 2067-2:2016 references ST 382:2007.", None),
        checked(E::V2020, "5.3.4.1", Shall).interpret("§5.3.4.1: a Wave Audio Essence Descriptor as specified in ST 382, whose §7.2 makes Average Bytes Per Second (nAvgBytesPerSec) the average data rate but gives no formula for it; Audio Sampling Rate times Block Align is derived, and is correct for the uncompressed PCM that ST 2067-2 §5.3.3 requires. Checked when the three items are present and the rate is a whole number of samples per second. ST 2067-2:2020 references ST 382:2007.", None),
    ],
};

const ELEMENT_CLIP_WRAPPED: &str = "§5.3.3: the audio essence is clip-wrapped as a Wave Clip-Wrapped Element as specified in ST 382, whose §6.5.2 gives the element type in byte 15 of the essence element key: 01h Wave Frame-Wrapped, 02h Wave Clip-Wrapped, 03h AES Frame-Wrapped, 04h AES Clip-Wrapped. Read from the keys of the sound elements (byte 13 16h) of the essence partitions, so a file whose container label says clip-wrapped (see AudioNotClipWrapped) but whose elements are frame-wrapped is caught. When every sound element is a Wave Clip-Wrapped Element, there has to be one: ST 382 §6.3 has clip wrapping put all the audio data in a single element, and §6.5.6 makes its value the complete wave audio data, so audio cut into two or more of them is reported at the second. An encrypted element is not read (its key is that of the triplet). Once per Track File, at the first such element, with how many there are. ST 2067-2 references ST 382:2007.";

/// A sound element of an Audio Track File is not a Wave Clip-Wrapped Element (§5.3.3, ST 382 §6.5.2).
pub static AudioElementNotClipWrapped: Rule<E> = Rule {
    name: "AudioElementNotClipWrapped",
    category: Category::Container,
    description: "Audio essence shall be clip-wrapped as a Wave Clip-Wrapped Element (§5.3.3): the essence element key's byte 15 is 02h (ST 382 §6.5.2), and the one element holds the complete wave audio data (ST 382 §6.5.6).",
    example: Some("Sound element key 060e2b34.01020101.0d010301.16010101 (Wave Frame-Wrapped, byte 15 01h)"),
    editions: &[
        checked(E::V2013, "5.3.3", Shall).interpret(ELEMENT_CLIP_WRAPPED, None),
        checked(E::V2016, "5.3.3", Shall).interpret(ELEMENT_CLIP_WRAPPED, None),
        checked(E::V2020, "5.3.3", Shall).interpret(ELEMENT_CLIP_WRAPPED, None),
    ],
};

/// A clip-wrapped Wave element does not have an 8-byte BER length (§5.3.3, ST 382 §6.5.5).
pub static WaveClipLengthNotEightBytes: Rule<E> = Rule {
    name: "WaveClipLengthNotEightBytes",
    category: Category::Container,
    description: "The length field of a clip-wrapped Wave audio element is not 8 bytes, BER long form (87h followed by 7 bytes), as ST 382 §6.5.5 requires (§5.3.3).",
    example: Some("Wave clip-wrapped element with the 4-byte length 83h xx yy zz"),
    editions: &[
        checked(E::V2013, "5.3.3", Shall).interpret("§5.3.3: audio is clip-wrapped as a Wave Clip-Wrapped Element as specified in ST 382, whose §6.5.5 requires the length field of a clip-wrapped element to be 8 bytes BER long form (87h.aa…gg). Checked on the Wave Clip-Wrapped elements (key byte 13 16h, byte 15 02h) of the essence partitions; an encrypted element is not checked (its length is that of the triplet). ST 2067-2:2013 references ST 382:2007 with Amendments 1 and 2, which do not change this clause.", None),
        checked(E::V2016, "5.3.3", Shall).interpret("§5.3.3: audio is clip-wrapped as a Wave Clip-Wrapped Element as specified in ST 382, whose §6.5.5 requires the length field of a clip-wrapped element to be 8 bytes BER long form (87h.aa…gg). Checked on the Wave Clip-Wrapped elements (key byte 13 16h, byte 15 02h) of the essence partitions; an encrypted element is not checked (its length is that of the triplet). ST 2067-2:2016 references ST 382:2007.", None),
        checked(E::V2020, "5.3.3", Shall).interpret("§5.3.3: audio is clip-wrapped as a Wave Clip-Wrapped Element as specified in ST 382, whose §6.5.5 requires the length field of a clip-wrapped element to be 8 bytes BER long form (87h.aa…gg). Checked on the Wave Clip-Wrapped elements (key byte 13 16h, byte 15 02h) of the essence partitions; an encrypted element is not checked (its length is that of the triplet). ST 2067-2:2020 references ST 382:2007.", None),
    ],
};

const WHOLE_SAMPLES: &str = "§5.3.3: audio is packed as ST 382 says: §6 interleaves the samples in channel order, each in the smallest number of bytes that holds it, so one sample of every channel takes Block Align bytes (§7.2), and a Wave Clip-Wrapped element holds whole sample frames. Reported when the length of a Wave Clip-Wrapped element (key byte 13 16h, byte 15 02h) of the essence partitions is not a multiple of the bytes of one sample frame: ChannelCount times the bytes QuantizationBits needs (the Block Align of the descriptor when either is absent; a Block Align that differs is WaveBlockAlign). Once per Track File, at the first such element. The values of the samples are not read: any whole number of sample frames is a valid packing. ST 2067-2 references ST 382:2007.";

/// A clip-wrapped Wave element does not hold whole sample frames (§5.3.3, ST 382 §6).
pub static WaveClipNotWholeSamples: Rule<E> = Rule {
    name: "WaveClipNotWholeSamples",
    category: Category::Audio,
    description: "The length of a clip-wrapped Wave audio element is not a multiple of one sample frame (a sample of every channel), so it ends partway through a sample frame (§5.3.3, ST 382 §6).",
    example: Some("Wave clip-wrapped element of 216001 bytes for 2 channels of 24 bits (6 bytes a frame)"),
    editions: &[
        checked(E::V2013, "5.3.3", Shall).interpret(WHOLE_SAMPLES, None),
        checked(E::V2016, "5.3.3", Shall).interpret(WHOLE_SAMPLES, None),
        checked(E::V2020, "5.3.3", Shall).interpret(WHOLE_SAMPLES, None),
    ],
};

/// The Sound Essence Coding of an Audio Track File names a coding other than uncompressed PCM (§5.3.3, ST 382 §7.2.1).
pub static SoundEssenceCodingNotPcm: Rule<E> = Rule {
    name: "SoundEssenceCodingNotPcm",
    category: Category::Audio,
    description: "The Sound Essence Coding of the Wave Audio Essence Descriptor names a coding other than uncompressed PCM packed as AES31-2 (§5.3.3, ST 382 §7.2.1).",
    example: Some("<SoundCompression>urn:smpte:ul:060e2b34.04010101.04020202.03010100</SoundCompression>"),
    editions: &[
        checked(E::V2013, "5.3.3", Shall).interpret("§5.3.3: audio is packed bit by bit as AES31-2 specifies, as in §7.2.1 of ST 382, where Sound Essence Coding names the coding: absent, or 04.02.02.01.01.00.00.00 (what decoders shall assume when it is absent), is uncompressed PCM packed as AES31-2; any other label is another coding. Reported when the item names a compressed coding (04.02.02.02) or the big-endian AIFF one (04.02.02.01.7e); other labels of uncompressed coding (the node 04.02.02.01.00, 'undefined' 04.02.02.01.7f) name no other packing and are SoundEssenceCodingPresent. Bytes 1 to 8 are not compared. AES31-2 is not available to imferno, and the samples are not read. ST 2067-2:2013 references ST 382:2007 with Amendments 1 and 2, which do not change this clause.", None),
        checked(E::V2016, "5.3.3", Shall).interpret("§5.3.3: audio is packed bit by bit as AES31-2 specifies, as in §7.2.1 of ST 382, where Sound Essence Coding names the coding: absent, or 04.02.02.01.01.00.00.00 (what decoders shall assume when it is absent), is uncompressed PCM packed as AES31-2; any other label is another coding. Reported when the item names a compressed coding (04.02.02.02) or the big-endian AIFF one (04.02.02.01.7e); other labels of uncompressed coding (the node 04.02.02.01.00, 'undefined' 04.02.02.01.7f) name no other packing and are SoundEssenceCodingPresent. Bytes 1 to 8 are not compared. AES31-2 is not available to imferno, and the samples are not read. ST 2067-2:2016 references ST 382:2007.", None),
        checked(E::V2020, "5.3.3", Shall).interpret("§5.3.3: audio is packed bit by bit as AES31-2 specifies, as in §7.2.1 of ST 382:2007, where Sound Essence Coding names the coding: absent, or 04.02.02.01.01.00.00.00 (what decoders shall assume when it is absent), is uncompressed PCM packed as AES31-2; any other label is another coding. Reported when the item names a compressed coding (04.02.02.02) or the big-endian AIFF one (04.02.02.01.7e); other labels of uncompressed coding (the node 04.02.02.01.00, 'undefined' 04.02.02.01.7f) name no other packing and are SoundEssenceCodingPresent. Bytes 1 to 8 are not compared. AES31-2 is not available to imferno, and the samples are not read.", None),
    ],
};

/// An Audio Track File of uncompressed PCM carries a Sound Essence Coding item (§5.3.3, ST 382 §7.2.1).
pub static SoundEssenceCodingPresent: Rule<E> = Rule {
    name: "SoundEssenceCodingPresent",
    category: Category::Audio,
    description: "The Wave Audio Essence Descriptor of uncompressed PCM audio carries a Sound Essence Coding item, which ST 382 §7.2.1 says should be absent (§5.3.3).",
    example: Some("<SoundCompression>urn:smpte:ul:060e2b34.04010101.04020201.01000000</SoundCompression>"),
    editions: &[
        checked(E::V2013, "5.3.3", Should).interpret("§5.3.3 packs audio as in §7.2.1 of ST 382, which says the optional item should be absent for uncompressed PCM packed as AES31-2. Reported when the item is present and names no other coding: 04.02.02.01.01 (what decoders assume when it is absent), or another label of uncompressed coding (the node 04.02.02.01.00, 'undefined' 7f); a compressed or AIFF coding is SoundEssenceCodingNotPcm. ST 2067-2:2013 references ST 382:2007 with Amendments 1 and 2, which do not change this clause.", None),
        checked(E::V2016, "5.3.3", Should).interpret("§5.3.3 packs audio as in §7.2.1 of ST 382, which says the optional item should be absent for uncompressed PCM packed as AES31-2. Reported when the item is present and names no other coding: 04.02.02.01.01 (what decoders assume when it is absent), or another label of uncompressed coding (the node 04.02.02.01.00, 'undefined' 7f); a compressed or AIFF coding is SoundEssenceCodingNotPcm. ST 2067-2:2016 references ST 382:2007.", None),
        checked(E::V2020, "5.3.3", Should).interpret("§5.3.3 packs audio as in §7.2.1 of ST 382:2007, which says the optional item should be absent for uncompressed PCM packed as AES31-2. Reported when the item is present and names no other coding: 04.02.02.01.01 (what decoders assume when it is absent), or another label of uncompressed coding (the node 04.02.02.01.00, 'undefined' 7f); a compressed or AIFF coding is SoundEssenceCodingNotPcm.", None),
    ],
};

const TABLE8: &str = "§5.3.6.6 Table 8: the MCA Label Dictionary ID is the UL of the ST 2067-8 parameter, the MCA Tag Symbol its Symbol prefixed with 'ch' (channels), 'sg' (soundfield groups) or 'gg' (groups of soundfield groups), and the MCA Tag Name its Name. Checked for the labels whose UL is in ST 2067-8:2013's own range (Tables 2, 4 and 6: 060e2b34.0401010x.0302{01,02,03}20, byte 8 not compared): the UL is one of Tables 1, 3 or 5 (bytes 15 and 16 zero; channel byte 14 zero, or 1 to 127 for a Numbered Source Channel; group bytes 14 to 16 zero), and the symbol and name are those of that row (a Numbered Source Channel: NSC and Numbered Source Channel followed by the three-digit number). The channels and soundfield groups ST 2067-8 takes from ST 428-12 (§5.1, §6) are checked the same way against ST 428-12:2013 Tables 1 to 4 (060e2b34.0401010x.0302{01,02}nn.00000000, nn a designator the tables list; a designator they do not list is left alone, as later registrations share the range). ST 2067-2 references ST 2067-8:2013.";

/// An MCA label with an ST 2067-8 UL does not follow Table 8 (§5.3.6.6).
pub static MCALabelNotPerTable8: Rule<E> = Rule {
    name: "MCALabelNotPerTable8",
    category: Category::Audio,
    description: "An MCA label whose UL is an ST 2067-8 label has a UL that ST 2067-8 does not list, or an MCA Tag Symbol or MCA Tag Name other than ST 2067-8 gives it (§5.3.6.6 Table 8).",
    example: Some("MCALabelDictionaryID 060e2b34.0401010d.03020120.01000000 (Mono One) with MCATagSymbol 'M1' (expected 'chM1')"),
    editions: &[
        checked(E::V2013, "5.3.6.6", Shall).interpret(TABLE8, None),
        checked(E::V2016, "5.3.6.6", Shall).interpret(TABLE8, None),
        checked(E::V2020, "5.3.6.6", Shall).interpret(TABLE8, None),
    ],
};

const MEMBERS: &str = "§5.3.6.6: only channel labels of channels that belong to a soundfield group shall reference that group's label. Checked when the soundfield group is identified by a UL ST 2067-8:2013 lists, in its own Table 3 or in the ST 428-12:2013 Table 3 it includes: a channel identified by a UL those tables list (ST 2067-8 Table 1, ST 428-12 Table 1) must be among the Audio Channels listed for the group, and a channel whose UL they do not list as a channel is none of them, so it is reported too. ST 2067-8 Table 3 lists 'Rls' for 7.0DS, a channel no table defines; Lrs (ST 428-12), the channel 7.1DS has in its place, is accepted as well as Rls.";

/// A channel label references a soundfield group the channel does not belong to (§5.3.6.6).
pub static SoundfieldGroupChannelNotMember: Rule<E> = Rule {
    name: "SoundfieldGroupChannelNotMember",
    category: Category::Audio,
    description: "A channel label references a soundfield group label whose soundfield group does not contain that channel, as ST 2067-8 Table 3 lists them (§5.3.6.6).",
    example: Some("a Mono One channel (chM1) referencing a Lt-Rt group (sgLtRt: Lt, Rt)"),
    editions: &[
        checked(E::V2013, "5.3.6.6", Shall).interpret(MEMBERS, None),
        checked(E::V2016, "5.3.6.6", Shall).interpret(MEMBERS, None),
        checked(E::V2020, "5.3.6.6", Shall).interpret(MEMBERS, None),
    ],
};

const CIPHER_KEY: &str = "The key itself is not in the file. The MIC of each of the first 8 encrypted triplets with a 20-byte MIC is recomputed with the MIC key that ST 429-6:2006 §7.10 derives from the fixed Cipher Key (FIPS 186-2 Appendix 3.1 with G of Appendix 3.3, XSEED 0, no mod q, x1), over the bytes from the start of the Encrypted Source Value to the MIC item's length field. The text leaves two details open: the width b of XKEY for a 128-bit key, where FIPS 186-2 requires at least 160 bits, and whether the 160-bit x1 or its first 128 bits key HMAC-SHA1 'with 128-bit key'. A MIC that verifies under none of these readings is reported here; one that verifies only under a reading other than the common one (b = 160 with the Cipher Key in the high bits of XKEY, the first 128 bits of x1) is reported as the Warning ST 429-6 MicKeyDerivation instead.";

/// The frames of a frame integrity Image Track File do not verify with the fixed Cipher Key (§5.2.4).
pub static FrameIntegrityCipherKey: Rule<E> = Rule {
    name: "FrameIntegrityCipherKey",
    category: Category::Security,
    description: "The MIC of a frame of an Image Track File that uses ST 429-6 for frame integrity does not verify with the fixed Cipher Key 0xcdea9b5a9bf00a0d564dd5ff0c19757d: another key was used, or the frame is damaged (2016, 2020 §5.2.4).",
    example: Some("the HMAC-SHA1 of the first triplet, keyed with the MIC key derived from the fixed Cipher Key, differs from its MIC item"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 has no frame integrity clause.", None),
        checked(E::V2016, "5.2.4", Shall).interpret(CIPHER_KEY, None),
        checked(E::V2020, "5.2.4", Shall).interpret(CIPHER_KEY, None),
    ],
};

const IMSC_PARAMS_2016: &str = "§5.4.2: the document conforms to the Text or Image Profile of IMSC 1.0 (W3C Recommendation of 21 April 2016), whose §6.11 prohibits #clockMode, #dropMode, #markerMode, #pixelAspectRatio, #subFrameRate, #timeBase-clock and #timeBase-smpte in both profiles (§4: a conforming document shall not include their vocabulary). Checked: the attributes ttp:clockMode, ttp:dropMode, ttp:markerMode, ttp:pixelAspectRatio and ttp:subFrameRate, and a ttp:timeBase other than media, anywhere in the document. Not checked: the other features and their values, the layout constraints and the Hypothetical Render Model, which need a full IMSC validator.";
const IMSC_PARAMS_2020: &str = "§5.4.2: the document conforms to the Text or Image Profile of IMSC 1.1 (W3C Recommendation of 8 November 2018), whose §6 prohibits every TTML2 feature it does not list; it does not list #clockMode, #dropMode, #markerMode, #pixelAspectRatio, #subFrameRate, #timeBase-clock or #timeBase-smpte (§4: a conforming document shall not include their vocabulary). Checked: the attributes ttp:clockMode, ttp:dropMode, ttp:markerMode, ttp:pixelAspectRatio and ttp:subFrameRate, and a ttp:timeBase other than media, anywhere in the document. Not checked: the other features and their values, the layout constraints and the Hypothetical Render Model, which need a full IMSC validator.";

/// The timed text document uses a parameter attribute IMSC prohibits (§5.4.2).
pub static TimedTextImscProhibitedParameter: Rule<E> = Rule {
    name: "TimedTextImscProhibitedParameter",
    category: Category::Subtitle,
    description: "The timed text document uses a parameter the IMSC profiles prohibit: ttp:clockMode, ttp:dropMode, ttp:markerMode, ttp:pixelAspectRatio, ttp:subFrameRate or a ttp:timeBase other than media (2016, 2020 §5.4.2).",
    example: Some("<tt ttp:timeBase=\"smpte\" ttp:dropMode=\"dropNTSC\" …>"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 §5.4.2 requires SMPTE-TT (ST 2052-1:2010), not IMSC.", None),
        checked(E::V2016, "5.4.2", Shall).interpret(IMSC_PARAMS_2016, None),
        checked(E::V2020, "5.4.2", Shall).interpret(IMSC_PARAMS_2020, None),
    ],
};

const IMSC_REQUIRED_2016: &str = "§5.4.2: the document conforms to IMSC 1.0 (W3C Recommendation of 21 April 2016), whose §6.11 requires ttp:frameRate on the tt element when a time expression uses frames (a clock time with a frames term, or the f metric; #frameRate), ttp:tickRate on the tt element when one uses the t metric (#tickRate), and tts:extent on the tt element when a length uses px (#extent-root). Time expressions are read from begin, end and dur; lengths from the attributes in the TTML styling namespace.";
const IMSC_REQUIRED_2020: &str = "§5.4.2: the document conforms to IMSC 1.1 (W3C Recommendation of 8 November 2018), whose §7.12.7, §7.12.10 and §7.12.6 require ttp:frameRate on the tt element when a time expression uses frames (a clock time with a frames term, or the f metric), ttp:tickRate on the tt element when one uses the t metric, and tts:extent on the tt element when a length uses px. Time expressions are read from begin, end and dur; lengths from the attributes in the TTML styling namespace.";

/// The timed text document lacks a parameter IMSC requires for what it uses (§5.4.2).
pub static TimedTextImscParameterMissing: Rule<E> = Rule {
    name: "TimedTextImscParameterMissing",
    category: Category::Subtitle,
    description: "The timed text document uses frames, ticks or pixel lengths without ttp:frameRate, ttp:tickRate or tts:extent on its tt element, as IMSC requires (2016, 2020 §5.4.2).",
    example: Some("<p begin=\"00:00:01:12\"> with no ttp:frameRate on tt"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 §5.4.2 requires SMPTE-TT (ST 2052-1:2010), not IMSC.", None),
        checked(E::V2016, "5.4.2", Shall).interpret(IMSC_REQUIRED_2016, None),
        checked(E::V2020, "5.4.2", Shall).interpret(IMSC_REQUIRED_2020, None),
    ],
};

/// A timed text document whose descriptor names an IMSC Image Profile holds text (§5.4.2).
pub static TimedTextImscImageProfileText: Rule<E> = Rule {
    name: "TimedTextImscImageProfileText",
    category: Category::Subtitle,
    description: "The Timed Text Descriptor names an IMSC Image Profile, but the document holds p, span or br elements, which that profile prohibits (2016, 2020 §5.4.2).",
    example: Some("NamespaceURI http://www.w3.org/ns/ttml/profile/imsc1/image; <p>Hello</p> in the body"),
    editions: &[
        absent(E::V2013).verified().interpret("2013 §5.4.2 requires SMPTE-TT, not IMSC.", None),
        checked(E::V2016, "5.4.2", Shall).interpret("§5.4.2: the NamespaceURI item shall be the designator of a profile the document conforms to. With the IMSC 1.0 Image Profile designator (http://www.w3.org/ns/ttml/profile/imsc1/image), the document shall not hold p, span or br elements (IMSC 1.0 §8.4, #content).", None),
        checked(E::V2020, "5.4.2", Shall).interpret("§5.4.2: the NamespaceURI item shall be the designator of a profile the document conforms to. With the IMSC 1.1 Image Profile designator (http://www.w3.org/ns/ttml/profile/imsc1.1/image), the document shall not hold p, span or br elements (IMSC 1.1 §9.4.1). The NamespaceURI may also name superset profiles (2020 Note); those are not checked.", None),
    ],
};

/// The timed text document is not well-formed XML (2013 §5.4.2).
pub static TimedTextDocumentNotWellFormed: Rule<E> = Rule {
    name: "TimedTextDocumentNotWellFormed",
    category: Category::Subtitle,
    description: "The Timed Text Resource shall contain a single SMPTE-TT document (2013 §5.4.2), which ST 2052-1 defines as XML: the timed text document cannot be read as XML, so no other check of the document could run.",
    example: Some("<p begin=\"0f\" end=\"24f\">Hello</span>"),
    editions: &[
        checked(E::V2013, "5.4.2", Shall).interpret(
            concat!(
                "§5.4.2: the Timed Text Resource contains a single SMPTE-TT document as ST 2052-1 specifies, and ST 2052-1:2010 §4.1 defines an SMPTE-TT document as an encoding of XML content of the SMPTE-TT document type; bytes that are not well-formed XML are no XML document, so they are no SMPTE-TT document. ",
                crate::catalogue::imsc1::well_formed_checks!()
            ),
            None,
        ),
        absent(E::V2016).verified().interpret("Not checked under this rule for a 2016 package: §5.4.2 asks for a document of an IMSC 1.0 profile, and a document that is not well-formed XML is reported against IMSC 1.0 as IMSC1 DocumentNotWellFormed.", None),
        absent(E::V2020).verified().interpret("Not checked under this rule for a 2020 package: §5.4.2 asks for a document of an IMSC 1.1 profile, and IMSC 1.1 §7.1 asks for well-formed XML; that is reported as IMSC1 DocumentNotWellFormed.", None),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &SignatureKeyInfoMissing,
    &SignatureNotEnveloped,
    &SignatureDigestMethod,
    &SignatureTransform,
    &SignatureCanonicalizationMethod,
    &SignatureMethod,
    &SignatureX509Data,
    &SignatureChainIncomplete,
    &SignatureIssuerSerialMismatch,
    &SignatureIssuerName,
    &SignatureIssuerNameNotStrict,
    &NotImfCompositionPlaylist,
    &ApplicationCplMismatch,
    &ApplicationIdentificationMissing,
    &ApplicationIdentificationDuplicate,
    &NoPackingList,
    &NoCpls,
    &SizeMismatch,
    &FileNotFound,
    &ChecksumMismatch,
    &PackingListsDisagreeOnAsset,
    &UnresolvedUuid,
    &TrackFileNotInPackage,
    &DuplicateUuid,
    &PklUnknownNamespace,
    &VirtualTrackEditRate,
    &TimedTextSampleRate,
    &TimedTextEmptyLanguageTag,
    &TimedTextMalformedLanguageTag,
    &AudioSampleRate,
    &ChannelCount,
    &ChannelCountZero,
    &MCASubDescriptors,
    &SoundfieldGroup,
    &MCATagSymbol,
    &SoundfieldChannelCount,
    &EssenceDescriptorList,
    &EssenceDescriptorContainerFormatMissing,
    &EssenceDescriptorDiffersFromTrackFile,
    &CplIdAssetMapMismatch,
    &OperationalPatternNotOP1A,
    &SoundDescriptorNotWAVEPCM,
    &AudioSampleRateUnsupported,
    &QuantizationBitsNot24,
    &ChannelLabelCountMismatch,
    &MCAChannelIDMissing,
    &SoundFieldGroupLabelCount,
    &SoundfieldGroupLinkIDMissing,
    &AudioNotClipWrapped,
    &RFC5646SpokenLanguageMissing,
    &ChannelAssignmentMissing,
    &ChannelAssignmentNotMCA,
    &SoundfieldGroupMissingMCATitle,
    &SoundfieldGroupMissingMCATitleVersion,
    &SoundfieldGroupMissingMCAAudioContentKind,
    &SoundfieldGroupMissingMCAAudioElementKind,
    &MCATagNameMissing,
    &GroupOfSoundfieldGroupsMissingMCATitle,
    &GroupOfSoundfieldGroupsMissingMCATitleVersion,
    &GroupOfSoundfieldGroupsMissingMCAAudioContentKind,
    &GroupOfSoundfieldGroupsMissingMCAAudioElementKind,
    &AudioEssenceNotHomogeneous,
    &AudioVirtualTrackLabelsDiffer,
    &TimedTextUCSEncodingNotUTF8,
    &TimedTextNamespaceNotIMSC,
    &TimedTextResourceMIMETypeUnsupported,
    &TimedTextMappingKindNot0x13,
    &TimedTextNotSingleElement,
    &TimedTextIndexNotSingleEntry,
    &TimedTextDataEssenceCodingPresent,
    &TopLevelFilePackageOriginNotZero,
    &TopLevelFilePackageFiller,
    &MainImageVirtualTrackCount,
    &AudioVirtualTrackMissing,
    &TrackFileMediaType,
    &CompositionEditRateMismatch,
    &MainImageEditRateMismatch,
    &AudioEditRateMismatch,
    &ContentVersionMissing,
    &ReferenceImageEditRateMissing,
    &ReferenceImageEditRateMismatch,
    &AssetIdPackageUidMismatch,
    &TrackFileIdPackageUidMismatch,
    &PackageUidForm,
    &UuidNotVersion4,
    &UuidNotRfc4122,
    &AssetIdNotType5,
    &SampleRateNotAudioSampleRate,
    &ReferenceAudioAlignmentLevelMissing,
    &GroupOfSoundfieldGroupsLabelCount,
    &MCAChannelIDConflict,
    &SegmentShorterThanOneFrame,
    &MainMarkerVirtualTrackCount,
    &CDPParentTrackIdNotTimedText,
    &CDPVirtualTrackCount,
    &AncillaryDataContainerLabel,
    &AncillaryElementMalformed,
    &CDPTrackFileNonCdpPacket,
    &AncillaryResourceNotAncillaryTrackFile,
    &CDPResourceNotAncillaryTrackFile,
    &TimedTextResourceNotTrackFile,
    &StereoResourceTiming,
    &StereoEyesSameTrackFile,
    &StereoTrackFileBothEyes,
    &PackingListGroupIdPresent,
    &FontMediaTypeLegacy,
    &ActiveAreaOutsideDisplay,
    &ActiveAreaOffsetNegative,
    &FrameIntegrityCipherAlgorithm,
    &FrameIntegrityMicAlgorithm,
    &FrameIntegrityKeyId,
    &BodyPartitionSpacing,
    &IndexPartitionNotFollowing,
    &XmlDocumentNotUtf8,
    &TimedTextResourceIdMissing,
    &TimedTextResourceIdMismatch,
    &TimedTextRootLanguage,
    &TimedTextLanguageNotListed,
    &TimedTextSpanLanguageNotListed,
    &TimedTextListedLanguageUnused,
    &TimedTextImageNotSrgb,
    &TimedTextImageResourceMissing,
    &TimedTextFontResourceMissing,
    &TimedTextImageUriDuplicate,
    &TimedTextImageNotPng,
    &TimedTextFontNotOpenType,
    &StereoscopicTrackFileInMonoscopicResource,
    &MonoscopicResourceInStereoscopicComposition,
    &StereoEyeNotMonoscopic,
    &AssetIdDocumentIdMismatch,
    &MainImageResourceNotImageTrackFile,
    &AudioResourceNotAudioTrackFile,
    &TimedTextResourceNotTimedTextTrackFile,
    &TimedTextResourceDurationShort,
    &TimedTextActiveWithoutEnd,
    &TimedTextNonMediaDurationShort,
    &SparseTimedTextNotSingleResource,
    &FrameIntegrityMicMissing,
    &FrameIntegrityPlaintextOffset,
    &EssenceDescriptorSampleRateMissing,
    &WaveBlockAlign,
    &WaveAverageBytesPerSecond,
    &WaveClipLengthNotEightBytes,
    &WaveClipNotWholeSamples,
    &AudioElementNotClipWrapped,
    &SoundEssenceCodingNotPcm,
    &SoundEssenceCodingPresent,
    &MCALabelNotPerTable8,
    &SoundfieldGroupChannelNotMember,
    &FrameIntegrityCipherKey,
    &TimedTextImscProhibitedParameter,
    &TimedTextImscParameterMissing,
    &TimedTextImscImageProfileText,
    &TimedTextDocumentNotWellFormed,
];
