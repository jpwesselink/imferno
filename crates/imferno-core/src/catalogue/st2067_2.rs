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

/// A Packing List document is not well-formed XML.
pub static PklMalformedXml: Rule<E> = Rule {
    name: "PklMalformedXml",
    category: Category::Structure,
    description: "A Packing List document is not well-formed XML.",
    example: Some("PKL.xml with mismatched tag: `<PackingList>…</packinglist>`"),
    editions: &[
        checked(E::V2013, "7.1", Shall),
        checked(E::V2016, "K", Shall),
        checked(E::V2020, "J", Shall),
    ],
};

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
    description: "No CPL assets found in the AssetMap.",
    example: Some(
        "ASSETMAP.xml with all assets flagged `<PackingList>true</PackingList>` and zero CPLs",
    ),
    editions: &[
        absent(E::V2013).verified(),
        checked(E::V2016, "7.2.1", May),
        checked(E::V2020, "7.2", May),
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
    example: Some("Two AssetMap `<Asset><Id>urn:uuid:00…01</Id></Asset>` entries with the same Id"),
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

/// Empty language tag in RFC5646LanguageTagList.
pub static TimedTextEmptyLanguageTag: Rule<E> = Rule {
    name: "TimedTextEmptyLanguageTag",
    category: Category::Subtitle,
    description: "Empty language tag in RFC5646LanguageTagList.",
    example: Some("<RFC5646LanguageTagList><RFC5646LanguageTag></RFC5646LanguageTag></RFC5646LanguageTagList>"),
    editions: &[
        checked(E::V2013, "5.4.4", Shall),
        checked(E::V2016, "5.4.4", Shall),
        checked(E::V2020, "5.4.4", Shall),
    ],
};

/// Language tag does not start with an ASCII letter (RFC 5646 primary subtag).
pub static TimedTextMalformedLanguageTag: Rule<E> = Rule {
    name: "TimedTextMalformedLanguageTag",
    category: Category::Subtitle,
    description: "Language tag does not start with an ASCII letter (RFC 5646 primary subtag).",
    example: Some("<RFC5646LanguageTag>123-en</RFC5646LanguageTag>  <!-- primary subtag must start with a letter -->"),
    editions: &[
        checked(E::V2013, "5.4.4", Shall),
        checked(E::V2016, "5.4.4", Shall),
        checked(E::V2020, "5.4.4", Shall),
    ],
};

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

/// The CPL carries a Signature (ST 2067-2 §6.9); signature verification is not performed.
pub static DigitalSignature: Rule<E> = Rule {
    name: "DigitalSignature",
    category: Category::Security,
    description:
        "The CPL carries a Signature (ST 2067-2 §6.9); signature verification is not performed.",
    example: Some(
        "CPL declares Signer/Signature but the engine does not yet verify them (info notice)",
    ),
    editions: &[
        checked(E::V2013, "6.9", Shall).severity(Severity::Info).reason("A notice that the §6.9 signature constraints are not verified, not a finding that they are violated."),
        checked(E::V2016, "6.9", Shall).severity(Severity::Info).reason("A notice that the §6.9 signature constraints are not verified, not a finding that they are violated."),
        checked(E::V2020, "6.9", Shall).severity(Severity::Info).reason("A notice that the §6.9 signature constraints are not verified, not a finding that they are violated."),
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

const DESCRIPTOR_DIFFERS_READ: &str = "Checked for MGA S-ADM Track Files (ST 2067-203) in the package, against the EssenceDescriptor their Resource's SourceEncoding references. Compared with the File Descriptor the top-level File Package references (a Multiple Descriptor together with its File Descriptors, in order): the kind of File Descriptor, AudioSampleRate, ChannelCount, QuantizationBits, the kinds and number of SubDescriptors, and for each MGA Soundfield Group Label SubDescriptor (matched by MCALinkID) its MCATagSymbol, MCATagName, MCATitle, MCATitleVersion, MCAContent, MCAUseClass and ADMAudioProgrammeID. Values are compared as text after trimming whitespace. RegXML names items only: a name the SMPTE registers imferno embeds define stands for its UL; an item the CPL may carry under a name those registers do not define (another register version's) is not compared and not reported as a difference.";

/// A CPL EssenceDescriptor does not carry the File Descriptor of the Track File it describes (§6.8).
pub static EssenceDescriptorDiffersFromTrackFile: Rule<E> = Rule {
    name: "EssenceDescriptorDiffersFromTrackFile",
    category: Category::Audio,
    description: "The entire File Descriptor structure (including Sub Descriptors) referenced by the top-level File Package of each Track File referenced by the Composition Playlist shall be mapped to a single EssenceDescriptor element (§6.8): the EssenceDescriptor a Resource references differs from the File Descriptor of its Track File.",
    example: Some("An EssenceDescriptor whose MGASoundfieldGroupLabelSubDescriptor has ADMAudioProgrammeID APR_1001 while the Track File's label has none."),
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
        checked(E::V2013, "7.2", Shall).interpret("The Packing List Asset Id of a CPL (the Id the AssetMap locates the CPL file under, when a Packing List lists it) must equal the CPL Id (Table 18). An Id only the AssetMap carries is not checked here.", Some("https://github.com/Netflix/photon/issues/265")),
        checked(E::V2016, "7.3.1", Shall).interpret("The Packing List Asset Id of a CPL (the Id the AssetMap locates the CPL file under, when a Packing List lists it) must equal the CPL Id (Table 19). An Id only the AssetMap carries is not checked here.", Some("https://github.com/Netflix/photon/issues/265")),
        checked(E::V2020, "7.3.1", Shall).interpret("The Packing List Asset Id of a CPL (the Id the AssetMap locates the CPL file under, when a Packing List lists it) must equal the CPL Id (Table 19). An Id only the AssetMap carries is not checked here.", Some("https://github.com/Netflix/photon/issues/265")),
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

/// Audio essence descriptor must be WAVEPCMDescriptor.
pub static SoundDescriptorNotWAVEPCM: Rule<E> = Rule {
    name: "SoundDescriptorNotWAVEPCM",
    category: Category::Audio,
    description: "Audio essence descriptor must be WAVEPCMDescriptor.",
    example: Some("Audio essence descriptor is AES3PCMDescriptor instead of WAVEPCMDescriptor"),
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
        checked(E::V2013, "5.3.2.3", Shall).interpret(
            "24-bit samples are required.",
            Some("https://github.com/Netflix/photon/issues/343"),
        ),
        checked(E::V2016, "5.3.2.3", Shall).interpret(
            "24-bit samples are required.",
            Some("https://github.com/Netflix/photon/issues/343"),
        ),
        checked(E::V2020, "5.3.2.3", Shall).interpret(
            "24-bit samples are required.",
            Some("https://github.com/Netflix/photon/issues/343"),
        ),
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
            Some("https://github.com/Netflix/photon/issues/138"),
        ),
        checked(E::V2016, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            Some("https://github.com/Netflix/photon/issues/138"),
        ),
        checked(E::V2020, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            Some("https://github.com/Netflix/photon/issues/138"),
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
            Some("https://github.com/Netflix/photon/issues/138"),
        ),
        checked(E::V2016, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            Some("https://github.com/Netflix/photon/issues/138"),
        ),
        checked(E::V2020, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            Some("https://github.com/Netflix/photon/issues/138"),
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
            Some("https://github.com/Netflix/photon/issues/138"),
        ),
        checked(E::V2016, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            Some("https://github.com/Netflix/photon/issues/138"),
        ),
        checked(E::V2020, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            Some("https://github.com/Netflix/photon/issues/138"),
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
            Some("https://github.com/Netflix/photon/issues/138"),
        ),
        checked(E::V2016, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            Some("https://github.com/Netflix/photon/issues/138"),
        ),
        checked(E::V2020, "5.3.6.5", Shall).interpret(
            "Table 7: required on the SoundfieldGroupLabelSubDescriptor.",
            Some("https://github.com/Netflix/photon/issues/138"),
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
        checked(E::V2013, "6.2.1", Shall),
        checked(E::V2016, "6.2.1", Shall),
        checked(E::V2020, "6.2.1", Shall),
    ],
};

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
        checked(E::V2013, "6.3.2", Shall).interpret("Dropped in 2067-2:2020 (zero or more Audio Virtual Tracks).", Some("https://github.com/Netflix/photon/issues/227")),
        checked(E::V2016, "6.3.2", Shall).interpret("Dropped in 2067-2:2020 (zero or more Audio Virtual Tracks).", Some("https://github.com/Netflix/photon/issues/227")),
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
        checked(E::V2013, "6.3.1", Shall).interpret("The image frame rate is the SampleRate of the EssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's picture descriptor, §6.8). For SeparateFields (interlaced) essence SampleRate may be the field rate (ST 377-1 G.2.2), so twice the frame rate is accepted (working-group resolution, photon#143).", Some("https://github.com/Netflix/photon/issues/143")),
        checked(E::V2016, "6.3.1", Shall).interpret("The image frame rate is the SampleRate of the EssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's picture descriptor, §6.8). For SeparateFields (interlaced) essence SampleRate may be the field rate (ST 377-1 G.2.2), so twice the frame rate is accepted (working-group resolution, photon#143).", Some("https://github.com/Netflix/photon/issues/143")),
        checked(E::V2020, "6.3.1", Shall).interpret("Compared with the SampleRate of the EssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's picture descriptor, §6.8). For SeparateFields (interlaced) essence SampleRate may be the field rate (ST 377-1 G.2.2), so twice the Resource EditRate is accepted (working-group resolution, photon#143).", Some("https://github.com/Netflix/photon/issues/143")),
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
        checked(E::V2013, "6.7", Shall).interpret("Dropped in 2067-2:2020.", Some("https://github.com/Netflix/photon/issues/227")),
        checked(E::V2016, "6.7", Shall).interpret("Dropped in 2067-2:2020.", Some("https://github.com/Netflix/photon/issues/227")),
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
        checked(E::V2013, "4.2", Shall).interpret("Checked on the Packing List Asset Ids (every asset: 2013 sets no Type 5 rule), the CPL Id and the CPL KeyIds. PKL Id not checked: whether the Packing List is an asset under §4.2 is open (IMF UG question). Only the Version field is checked; randomness cannot be.", None),
        checked(E::V2016, "4.2", Shall).interpret("Checked on the Packing List Asset Ids of the assets Table 19 lists (CPL, Track File, OPL; §7.3.1 gives the others Type 5 Ids), the CPL Id and the CPL KeyIds. PKL Id not checked: whether the Packing List is an asset under §4.2 is open (IMF UG question). Only the Version field is checked; randomness cannot be.", None),
        checked(E::V2020, "4.2", Shall).interpret("Checked on the Packing List Asset Ids of the assets Table 19 lists (CPL, Track File, OPL, SCM; §7.3.1 gives the others Type 5 Ids), the CPL Id and the CPL KeyIds. PKL Id not checked: whether the Packing List is an asset under §4.2 is open (IMF UG question). Only the Version field is checked; randomness cannot be.", None),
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
        checked(E::V2016, "7.3.1", Shall).interpret("Only the Version field (5) is checked. Whether the Type 5 Name is the 20-byte SHA-1 digest or another encoding of it is not settled, so the Id value itself is not recomputed.", None),
        checked(E::V2020, "7.3.1", Shall).interpret("Only the Version field (5) is checked. Whether the Type 5 Name is the 20-byte SHA-1 digest or another encoding of it is not settled, so the Id value itself is not recomputed.", None),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &NotImfCompositionPlaylist,
    &ApplicationCplMismatch,
    &ApplicationIdentificationMissing,
    &ApplicationIdentificationDuplicate,
    &PklMalformedXml,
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
    &DigitalSignature,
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
    &AssetIdNotType5,
];
