//! Rule table: SMPTE ST 2067-203 (MGA S-ADM Audio Plug-in).
//!
//! Every row checked against the text of exactly its edition, SMPTE ST
//! 2067-203:2023: Clause 6 (Composition) and Clause 7 (Operational Modes) at
//! CPL level; Clause 4.2, Clause 5 and §7.2.2 on the MXF header metadata of
//! the MGA S-ADM Track Files, with the documents it dates (ST 2127-1:2022,
//! ST 2127-10:2022 and, through ST 2127-1, ST 379-2:2010). The S-ADM metadata
//! itself (ITU-R BS.2076 / BS.2125) is not checked yet (issue #117).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{Shall, Should};
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-203 (MGA S-ADM Audio Plug-in) imferno knows.
    pub enum St2067_203Edition for Spec::St2067_203 {
        V2023 => "2023",
    }
}

type E = St2067_203Edition;

/// A Resource of an MGASADMSignalSequence is not of type TrackFileResourceType (§6.3.2).
pub static SequenceResourceNotTrackFile: Rule<E> = Rule {
    name: "SequenceResourceNotTrackFile",
    category: Category::Audio,
    description: "Each MGASADMSignalSequence element shall contain one or more Resource elements of type TrackFileResourceType, each referencing an MGA S-ADM Track File (§6.3.2): a Resource has no TrackFileId or no SourceEncoding, both required by TrackFileResourceType.",
    example: Some("<imfsadm:MGASADMSignalSequence>…<Resource xsi:type=\"TrackFileResourceType\"><Id>…</Id><IntrinsicDuration>10</IntrinsicDuration><SourceEncoding>…</SourceEncoding></Resource>…  <!-- no TrackFileId -->"),
    editions: &[checked(E::V2023, "6.3.2", Shall).interpret(
        "Checked on the presence of the two elements TrackFileResourceType adds (SourceEncoding and TrackFileId, ST 2067-3); the xsi:type value is not checked. A Sequence with no Resource at all is ST2067-3/ExtensionSequenceNotSequenceType. Whether the Track File is an MGA S-ADM Track File is TrackFileNotMGA.",
        None,
    )],
};

/// Exactly one MGASADMVirtualTrackParameterSet per MGA S-ADM Virtual Track (§6.3.4.1): none.
pub static VirtualTrackParameterSetMissing: Rule<E> = Rule {
    name: "VirtualTrackParameterSetMissing",
    category: Category::Audio,
    description: "The ExtensionProperties element of the Composition Playlist shall include exactly one MGASADMVirtualTrackParameterSet for each MGA S-ADM Virtual Track (§6.3.4.1): an MGA S-ADM Virtual Track (the MGASADMSignalSequence elements sharing one TrackId) has none.",
    example: Some("An MGASADMSignalSequence with TrackId urn:uuid:8a18… and no imfsadm:MGASADMVirtualTrackParameterSet whose TrackId is urn:uuid:8a18…."),
    editions: &[checked(E::V2023, "6.3.4.1", Shall)],
};

/// Exactly one MGASADMVirtualTrackParameterSet per MGA S-ADM Virtual Track (§6.3.4.1): more than one.
pub static VirtualTrackParameterSetDuplicate: Rule<E> = Rule {
    name: "VirtualTrackParameterSetDuplicate",
    category: Category::Audio,
    description: "The ExtensionProperties element of the Composition Playlist shall include exactly one MGASADMVirtualTrackParameterSet for each MGA S-ADM Virtual Track (§6.3.4.1): an MGA S-ADM Virtual Track has more than one.",
    example: Some("Two imfsadm:MGASADMVirtualTrackParameterSet elements with the same TrackId."),
    editions: &[checked(E::V2023, "6.3.4.1", Shall)],
};

/// No two MGASADMVirtualTrackParameterSet instances shall have the same Id (§6.3.4.2).
pub static VirtualTrackParameterSetIdDuplicate: Rule<E> = Rule {
    name: "VirtualTrackParameterSetIdDuplicate",
    category: Category::Audio,
    description: "No two MGASADMVirtualTrackParameterSet instances shall have the same Id values (§6.3.4.2).",
    example: Some("Two imfsadm:MGASADMVirtualTrackParameterSet elements with <imfsadm:Id>urn:uuid:3479…</imfsadm:Id>."),
    editions: &[checked(E::V2023, "6.3.4.2", Shall)],
};

/// The TrackId of an MGASADMVirtualTrackParameterSet names no MGA S-ADM Virtual Track (§6.3.4.3).
pub static VirtualTrackParameterSetOrphaned: Rule<E> = Rule {
    name: "VirtualTrackParameterSetOrphaned",
    category: Category::Audio,
    description: "The TrackId of an MGASADMVirtualTrackParameterSet shall be the TrackId of the MGA S-ADM Virtual Track it describes (§6.3.4.3): no MGASADMSignalSequence in the Composition has that TrackId.",
    example: Some("<imfsadm:TrackId>urn:uuid:ec7a…</imfsadm:TrackId> while the only MGASADMSignalSequence has TrackId urn:uuid:8a18…."),
    editions: &[checked(E::V2023, "6.3.4.3", Shall)],
};

/// An MGASADMVirtualTrackParameterSet is not as defined in Table 6 / Table 7.
pub static VirtualTrackParameterSetInvalid: Rule<E> = Rule {
    name: "VirtualTrackParameterSetInvalid",
    category: Category::Audio,
    description: "An MGASADMVirtualTrackParameterSet element shall be as defined in Table 6 (§6.3.4.1), and each MGASADMSoundfieldGroupSelector as defined in Table 7 (Subclause 6.3.5.1): Id, TrackId and MGASADMOperationalMode exactly once and in that order, Id, TrackId and ResourceId of type dcml:UUIDType, at least one MGASoundfieldGroupLinkID (dcml:UUIDType) per MGASADMSoundfieldGroupSelector.",
    example: Some("<imfsadm:MGASADMVirtualTrackParameterSet><imfsadm:Id>urn:uuid:3479…</imfsadm:Id><imfsadm:MGASADMOperationalMode>…</imfsadm:MGASADMOperationalMode></imfsadm:MGASADMVirtualTrackParameterSet>  <!-- no TrackId -->"),
    editions: &[checked(E::V2023, "6.3.4.1", Shall).interpret(
        "Checked on the children of CompositionPlaylist/ExtensionProperties in the http://www.smpte-ra.org/ns/2067-203/2022 namespace; elements of other namespaces inside them (the xs:any extension point, §6.3.4.6) are skipped. Checked here because imferno runs no XML Schema for this namespace. The first problem of each element is reported, and an element with a problem takes no part in the cross-reference rules.",
        None,
    )],
};

/// The MGASADMOperationalMode is in this document's namespace but names no Operational Mode it defines.
pub static OperationalModeUnknown: Rule<E> = Rule {
    name: "OperationalModeUnknown",
    category: Category::Audio,
    description: "The MGASADMOperationalMode shall be the URI of the Operational Mode to which the MGA S-ADM Virtual Track conforms (§6.3.4.4), and each Operational Mode is identified by a predefined URI (Subclause 7.1). The value is in this document's namespace (http://www.smpte-ra.org/ns/2067-203/2022) but names no Operational Mode this document defines: the only one is Operational Mode A, http://www.smpte-ra.org/ns/2067-203/2022#Operational-Mode-A (Subclause 7.2.3). An empty value names no Operational Mode either.",
    example: Some("<imfsadm:MGASADMOperationalMode>http://www.smpte-ra.org/ns/2067-203/2022#Operational-Mode-XYZ</imfsadm:MGASADMOperationalMode>"),
    editions: &[checked(E::V2023, "6.3.4.4", Shall).interpret(
        "A URI that starts with this document's namespace URI is read as naming an Operational Mode of this document: §7.1 allows Operational Modes \"defined in this document or elsewhere\", but no other document defines URIs in this namespace. Compared after trimming XML whitespace, otherwise exactly. A URI outside the namespace is OperationalModeNotRecognized.",
        None,
    )],
};

/// The MGASADMOperationalMode names an Operational Mode defined elsewhere, which imferno does not know.
pub static OperationalModeNotRecognized: Rule<E> = Rule {
    name: "OperationalModeNotRecognized",
    category: Category::Audio,
    description: "An MGA S-ADM Virtual Track shall conform to an Operational Mode defined in this document or elsewhere (§7.1). Its MGASADMOperationalMode names an Operational Mode outside this document, which imferno does not know: conformance to that Operational Mode was not checked.",
    example: Some("<imfsadm:MGASADMOperationalMode>urn:example:operational-mode-b</imfsadm:MGASADMOperationalMode>"),
    editions: &[checked(E::V2023, "7.1", Shall)
        .severity(Severity::Warning)
        .reason("Not a violation: §7.1 allows Operational Modes defined elsewhere. Reported because the constraints of that Operational Mode were not checked.")],
};

/// More than one MGASADMSoundfieldGroupSelector for one Resource (§6.3.4.5).
pub static SoundfieldGroupSelectorDuplicate: Rule<E> = Rule {
    name: "SoundfieldGroupSelectorDuplicate",
    category: Category::Audio,
    description: "There shall be zero or one MGASADMSoundfieldGroupSelector elements for each Resource in the MGA S-ADM Virtual Track (§6.3.4.5): an MGASADMVirtualTrackParameterSet has more than one for one Resource.",
    example: Some("Two imfsadm:MGASADMSoundfieldGroupSelector elements in one MGASADMVirtualTrackParameterSet, both with ResourceId urn:uuid:f0b7…."),
    editions: &[checked(E::V2023, "6.3.4.5", Shall)],
};

/// An MGASADMSoundfieldGroupSelector ResourceId names no Resource of the Virtual Track (§6.3.5.2).
pub static SoundfieldGroupSelectorResourceIdOrphaned: Rule<E> = Rule {
    name: "SoundfieldGroupSelectorResourceIdOrphaned",
    category: Category::Audio,
    description: "The ResourceId of an MGASADMSoundfieldGroupSelector shall be the Id of the Resource from which soundfield groups are selected (§6.3.5.2), a Resource in the MGA S-ADM Virtual Track (Subclause 6.3.4.5): no Resource of the MGASADMSignalSequence elements with the parameter set's TrackId has that Id.",
    example: Some("<imfsadm:ResourceId>urn:uuid:dead…</imfsadm:ResourceId> while the MGA S-ADM Virtual Track's only Resource has Id urn:uuid:f0b7…."),
    editions: &[checked(E::V2023, "6.3.5.2", Shall)],
};

/// One MGA Soundfield Group Label SubDescriptor referenced twice in one selector (§6.3.4.5).
pub static SoundfieldGroupLinkIdDuplicate: Rule<E> = Rule {
    name: "SoundfieldGroupLinkIdDuplicate",
    category: Category::Audio,
    description: "Within each MGASADMSoundfieldGroupSelector element, no MGA Soundfield Group Label SubDescriptor instance shall be referenced more than once (§6.3.4.5): two MGASoundfieldGroupLinkID elements of one MGASADMSoundfieldGroupSelector carry the same value.",
    example: Some("<imfsadm:MGASoundfieldGroupLinkID>urn:uuid:4603…</imfsadm:MGASoundfieldGroupLinkID> twice in one imfsadm:MGASADMSoundfieldGroupSelector."),
    editions: &[checked(E::V2023, "6.3.4.5", Shall).interpret(
        "Two equal MGASoundfieldGroupLinkID values reference the same MGA Soundfield Group Label SubDescriptor (the one whose MCALinkID they equal). Whether each value is the MCALinkID of a SubDescriptor in the MGA S-ADM Track File is SoundfieldGroupLinkIdNotInTrackFile.",
        None,
    )],
};

/// The EditRate of an MGA S-ADM Virtual Track does not remain constant (§6.3.3).
pub static EditRateNotHomogeneous: Rule<E> = Rule {
    name: "EditRateNotHomogeneous",
    category: Category::Audio,
    description: "Within a given MGA S-ADM Virtual Track, the EditRate shall remain constant (§6.3.3): Resources of the MGASADMSignalSequence elements sharing one TrackId have different Edit Rates.",
    example: Some("One MGASADMSignalSequence Resource with <EditRate>50 1</EditRate> and another, on the same TrackId, with <EditRate>25 1</EditRate>."),
    editions: &[checked(E::V2023, "6.3.3", Shall).interpret(
        "Checked on the Resource EditRate (the Composition EditRate when absent). The audio sampling rate, which §6.3.3 also requires to remain constant, is AudioSampleRateNotHomogeneous.",
        None,
    )],
};

/// The Edit Rate of an MGASADMSignalSequence Resource is not an integer multiple of the Main Image Virtual Track's (§6.3.2).
pub static EditRateNotMultipleOfMainImage: Rule<E> = Rule {
    name: "EditRateNotMultipleOfMainImage",
    category: Category::Audio,
    description: "The Edit Rate of an MGASADMSignalSequence Resource shall be an integer multiple of the Edit Rate of the Main Image Virtual Track (§6.3.2).",
    example: Some("<EditRate>48 1</EditRate> on an MGASADMSignalSequence Resource in a Composition whose Main Image Virtual Track runs at 50/1."),
    editions: &[checked(E::V2023, "6.3.2", Shall).interpret(
        "Checked on the Resource EditRate (the Composition EditRate when absent) against the Edit Rate of the first MainImageSequence Resource. ST 2067-204 has no such requirement (its §6.3.2 NOTE).",
        None,
    )],
};

// ── MGA S-ADM Track File (Clause 4.2, Clause 5, §7.2.2): MXF header metadata ──

const HEADER_ONLY: &str = "Checked on the MXF header metadata. ST 2127-1:2022 §8.1 requires one MGA Audio Metadata SubDescriptor per Audio Metadata section, so the sections are read from those SubDescriptors; the MGA Frames themselves are not read.";

/// A Track File referenced by an MGASADMSignalSequence has no MGA Sound Essence Descriptor (§5.1).
pub static TrackFileNotMGA: Rule<E> = Rule {
    name: "TrackFileNotMGA",
    category: Category::Audio,
    description: "Each Resource of an MGASADMSignalSequence references an MGA S-ADM Track File (Subclause 6.3.2), a Track File that contains MGA with S-ADM metadata according to ST 2127-10 (§5.1), whose top-level File Package references an MGA Sound Essence Descriptor (ST 2127-1:2022 §8.1): the File Descriptor of the referenced Track File is not an MGA Sound Essence Descriptor.",
    example: Some("An MGASADMSignalSequence Resource whose TrackFileId names an MXF file with a WAVEPCMDescriptor."),
    editions: &[checked(E::V2023, "5.1", Shall).interpret("Checked on the File Descriptor of the top-level File Package of each Track File an MGASADMSignalSequence Resource references, when the file is in the package.", None)],
};

/// AudioSampleRate of the MGA Sound Essence Descriptor is neither 48000 nor 96000 (§5.5.1 Table 1).
pub static TrackFileAudioSampleRate: Rule<E> = Rule {
    name: "TrackFileAudioSampleRate",
    category: Category::Audio,
    description: "The AudioSampleRate of the MGA Sound Essence Descriptor shall be set either to 48000 or 96000 (§5.5.1 Table 1).",
    example: Some("<AudioSampleRate>44100/1</AudioSampleRate> in an MGASoundEssenceDescriptor."),
    editions: &[checked(E::V2023, "5.5.1", Shall).interpret("That it equals the sampling rate of the samples in the MGA Audio Essence section is not checked (the essence is not read).", None)],
};

/// QuantizationBits of the MGA Sound Essence Descriptor is not 24 (§5.5.1 Table 1).
pub static TrackFileQuantizationBits: Rule<E> = Rule {
    name: "TrackFileQuantizationBits",
    category: Category::Audio,
    description: "The QuantizationBits of the MGA Sound Essence Descriptor shall be set to 24 (§5.5.1 Table 1).",
    example: Some("<QuantizationBits>16</QuantizationBits> in an MGASoundEssenceDescriptor."),
    editions: &[checked(E::V2023, "5.5.1", Shall)],
};

/// SoundCompression is not MGAAudioEssenceUncompressedSoundCoding (§5.5.1 Table 1).
pub static TrackFileSoundCompression: Rule<E> = Rule {
    name: "TrackFileSoundCompression",
    category: Category::Audio,
    description: "For the SoundCompression of the MGA Sound Essence Descriptor, §5.5.1 Table 1 refers to Subclause 6.2 of ST 2127-1:2022, and ST 2127-10:2022 §6 constrains it to MGAAudioEssenceUncompressedSoundCoding (urn:smpte:ul:060e2b34.0401010d.04020201.02010000): the item is absent or has another value.",
    example: Some("No SoundCompression item in the MGASoundEssenceDescriptor."),
    editions: &[checked(E::V2023, "5.5.1", Shall).interpret("§5.1 makes the MGA S-ADM Track File a file according to ST 2127-10, whose §6 gives the one allowed value. The version byte of the UL is ignored.", None)],
};

/// ReferenceAudioAlignmentLevel or ReferenceImageEditRate is absent (§5.5.1 Table 1).
pub static TrackFileReferenceItemMissing: Rule<E> = Rule {
    name: "TrackFileReferenceItemMissing",
    category: Category::Audio,
    description: "The Reference Audio Alignment Level and Reference Image Edit Rate items (ST 2067-2:2020 Annex E.3 and E.2) should be present in the MGA Sound Essence Descriptor (§5.5.1 Table 1): one of them is absent.",
    example: Some("An MGASoundEssenceDescriptor without ReferenceImageEditRate."),
    editions: &[checked(E::V2023, "5.5.1", Should)],
};

/// The MGA S-ADM Signal is not clip-wrapped (§5.4).
pub static TrackFileNotClipWrapped: Rule<E> = Rule {
    name: "TrackFileNotClipWrapped",
    category: Category::Audio,
    description: "The MGA S-ADM Signal shall be clip-wrapped, as specified in ST 2127-1 (§5.4): the Essence Container label of the MGA Sound Essence Descriptor is not MXF-GC Clip-wrapped MGA (urn:smpte:ul:060e2b34.0401010d.0d010301.02250200, ST 2127-1:2022 Table 4).",
    example: Some("<ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0d010301.02250100</ContainerFormat> (frame-wrapped)."),
    editions: &[checked(E::V2023, "5.4", Shall).interpret("Checked on the ContainerFormat (Essence Container) item of the MGA Sound Essence Descriptor; the version byte of the UL is ignored.", None)],
};

/// No ContainerConstraintsSubDescriptor on the MGA Sound Essence Descriptor (§5.1).
pub static ContainerConstraintsSubDescriptorMissing: Rule<E> = Rule {
    name: "ContainerConstraintsSubDescriptorMissing",
    category: Category::Audio,
    description: "An MGA S-ADM Track File contains MGA with S-ADM metadata according to ST 2127-10 (§5.1), mapped into the Constrained MXF Generic Container (ST 2127-1:2022 §4.2); encoders that conform to ST 379-2:2010 shall add a ContainerConstraintsSubDescriptor to the SubDescriptors of the top-most File Descriptor (ST 379-2:2010 §7): the MGA Sound Essence Descriptor has none.",
    example: Some("An MGASoundEssenceDescriptor whose SubDescriptors hold no ContainerConstraintsSubDescriptor."),
    editions: &[checked(E::V2023, "5.1", Shall).interpret("ST 2067-203:2023 dates ST 2127-1:2022, which dates ST 379-2:2010.", None)],
};

/// Not exactly one MGA Audio Metadata section carries S-ADM metadata (§4.2).
pub static SADMSectionCount: Rule<E> = Rule {
    name: "SADMSectionCount",
    category: Category::Audio,
    description: "The MGA S-ADM Signal shall contain exactly one MGA Audio Metadata section carrying S-ADM metadata (§4.2; Subclause 5.3 likewise): no MGA Audio Metadata SubDescriptor, or more than one, lists the Serial Audio Definition Model Metadata Payload UL (ST 2127-10:2022 Table 1).",
    example: Some("Two MGAAudioMetadataSubDescriptors whose MGAAudioMetadataPayloadULArray holds urn:smpte:ul:060e2b34.0401010d.04040212.00000000."),
    editions: &[checked(E::V2023, "4.2", Shall).interpret(HEADER_ONLY, None)],
};

/// The S-ADM section does not use Identifier Value 0x02 (§4.2).
pub static SADMSectionIdentifier: Rule<E> = Rule {
    name: "SADMSectionIdentifier",
    category: Category::Audio,
    description: "The MGA Audio Metadata section carrying S-ADM metadata shall use Identifier Value 0x02 (Audio Metadata Payload) as defined in Table 2 of ST 2127-1:2022 (§4.2): its MGAAudioMetadataIdentifier is another value.",
    example: Some("<MGAAudioMetadataIdentifier>3</MGAAudioMetadataIdentifier> on the MGAAudioMetadataSubDescriptor listing the S-ADM payload UL."),
    editions: &[checked(E::V2023, "4.2", Shall).interpret(HEADER_ONLY, None)],
};

/// The S-ADM section does not directly follow the Audio Essence section (§4.2).
pub static SADMSectionNotFirst: Rule<E> = Rule {
    name: "SADMSectionNotFirst",
    category: Category::Audio,
    description: "The MGA Audio Metadata section carrying S-ADM metadata shall follow the MGA Audio Essence section, so its index value equals 1 (§4.2): its MGAAudioMetadataIndex is another value.",
    example: Some("<MGAAudioMetadataIndex>2</MGAAudioMetadataIndex> on the MGAAudioMetadataSubDescriptor listing the S-ADM payload UL."),
    editions: &[checked(E::V2023, "4.2", Shall).interpret(HEADER_ONLY, None)],
};

/// An MGA Audio Metadata section uses Identifier Value 0x01 (§4.2).
pub static AudioMetadataPackUsed: Rule<E> = Rule {
    name: "AudioMetadataPackUsed",
    category: Category::Audio,
    description: "MGA Audio Metadata sections shall not use Identifier Value 0x01 (Audio Metadata Pack) as defined in Table 2 of ST 2127-1:2022 (§4.2): an MGA Audio Metadata SubDescriptor has MGAAudioMetadataIdentifier 1.",
    example: Some("<MGAAudioMetadataIdentifier>1</MGAAudioMetadataIdentifier>"),
    editions: &[checked(E::V2023, "4.2", Shall).interpret(HEADER_ONLY, None)],
};

/// S-ADM Audio Metadata SubDescriptors do not match the S-ADM payload ULs (§5.1, ST 2127-10 §8).
pub static SADMSubDescriptorMismatch: Rule<E> = Rule {
    name: "SADMSubDescriptorMismatch",
    category: Category::Audio,
    description: "An MGA S-ADM Track File contains MGA with S-ADM metadata according to ST 2127-10 (§5.1): exactly one S-ADM Audio Metadata SubDescriptor shall be present for each Serial Audio Definition Model Metadata Payload UL in the MGAAudioMetadataPayloadULArray of the MGA Audio Metadata SubDescriptors (ST 2127-10:2022 §8), its SADMMetadataSectionLinkID being the MGA Link ID of the section carrying that UL (Table 3). The numbers differ, or a SADMMetadataSectionLinkID names no such section.",
    example: Some("An MGAAudioMetadataSubDescriptor listing the S-ADM payload UL and no SADMAudioMetadataSubDescriptor."),
    editions: &[checked(E::V2023, "5.1", Shall).interpret("ST 2067-203:2023 dates ST 2127-10:2022.", None)],
};

/// The S-ADM Audio Metadata SubDescriptor has no SADMProfileLevelULBatch (§5.5.2 Table 2).
pub static SADMProfileLevelULBatchMissing: Rule<E> = Rule {
    name: "SADMProfileLevelULBatchMissing",
    category: Category::Audio,
    description: "SADMProfileLevelULBatch should be present in the S-ADM Audio Metadata SubDescriptor and identify the Profile and Level to which the S-ADM metadata stream complies (§5.5.2 Table 2): it is absent.",
    example: Some("A SADMAudioMetadataSubDescriptor without SADMProfileLevelULBatch."),
    editions: &[checked(E::V2023, "5.5.2", Should).interpret("Checked on presence; whether the ULs identify the Profile and Level the S-ADM metadata complies with is not checked.", None)],
};

/// An MGA S-ADM Track File carries AudioChannel, SoundfieldGroup or GroupOfSoundfieldGroups labels (§5.6.1).
pub static ForbiddenMCASubDescriptor: Rule<E> = Rule {
    name: "ForbiddenMCASubDescriptor",
    category: Category::Audio,
    description: "An MGA S-ADM Track File shall not contain instances of AudioChannelLabelSubDescriptor, SoundfieldGroupLabelSubDescriptor, or GroupOfSoundfieldGroupsLabelSubDescriptor (§5.6.1).",
    example: Some("An MGASoundEssenceDescriptor whose SubDescriptors include an AudioChannelLabelSubDescriptor."),
    editions: &[checked(E::V2023, "5.6.1", Shall).interpret("Checked on the SubDescriptors of the MGA Sound Essence Descriptor.", None)],
};

/// An MGA Soundfield Group Label SubDescriptor belongs to a supplemental metadata section (§5.6.1).
pub static SoundfieldGroupLabelForSupplementalSection: Rule<E> = Rule {
    name: "SoundfieldGroupLabelForSupplementalSection",
    category: Category::Audio,
    description: "An MGA S-ADM Track File shall not contain instances of the MGA Soundfield Group Label SubDescriptor for soundfield groups described in MGA Audio Metadata sections with an index value of 2 or higher (§5.6.1): the MGAMetadataSectionLinkID of an MGA Soundfield Group Label SubDescriptor is the MGALinkID of such a section.",
    example: Some("An MGASoundfieldGroupLabelSubDescriptor whose MGAMetadataSectionLinkID equals the MGALinkID of the MGAAudioMetadataSubDescriptor with MGAAudioMetadataIndex 2."),
    editions: &[checked(E::V2023, "5.6.1", Shall).interpret("The section a label describes is the one whose MGALinkID equals the label's MGAMetadataSectionLinkID (ST 2127-1:2022 Table 10).", None)],
};

/// MCALabelDictionaryID, MCATagSymbol or MCATagName of an MGA Soundfield Group Label is not as Table 3 gives (§5.6.2).
pub static SoundfieldGroupLabelValue: Rule<E> = Rule {
    name: "SoundfieldGroupLabelValue",
    category: Category::Audio,
    description: "In an MGA Soundfield Group Label SubDescriptor, MCALabelDictionaryID shall be the MGA Soundfield UL of ST 2127-1:2022 Table 13, MCATagSymbol 'MGASf' and MCATagName 'MGA Soundfield' (§5.6.2 Table 3); for a channel-based S-ADM configuration the values of ST 377-42 may be used instead, a symbol from ST 377-42 prepended with 'sg'. A label with the MGA Soundfield UL has another symbol or name, or a label with another UL has a symbol that does not start with 'sg'.",
    example: Some("<MCATagSymbol>PCMSf</MCATagSymbol> with <MCALabelDictionaryID>urn:smpte:ul:060e2b34.0401010d.03020222.00000000</MCALabelDictionaryID>."),
    editions: &[checked(E::V2023, "5.6.2", Shall).interpret("Read as two alternatives for the whole label: the MGA Soundfield values (ST 2127-1:2022 Table 12), or ST 377-42 values. A label whose MCALabelDictionaryID is the MGA Soundfield UL uses the first, so its symbol and name are 'MGASf' and 'MGA Soundfield'. For a label with another UL only the 'sg' prefix of the symbol is checked: whether the values are in the ST 377-42 vocabulary (which also takes in labels of ST 428-12 and ST 2067-8) and whether the configuration is channel-based (S-ADM metadata) are not checked. The version byte of the UL is ignored.", None)],
};

/// MCATagName is absent from an MGA Soundfield Group Label SubDescriptor (§5.6.2 Table 3).
pub static MCATagNameMissing: Rule<E> = Rule {
    name: "MCATagNameMissing",
    category: Category::Audio,
    description: "MCATagName shall be present in each MGA Soundfield Group Label SubDescriptor (§5.6.2 Table 3).",
    example: Some("An MGASoundfieldGroupLabelSubDescriptor without MCATagName."),
    editions: &[checked(E::V2023, "5.6.2", Shall)],
};

/// MCAChannelID is present in an MGA Soundfield Group Label SubDescriptor (§5.6.2 Table 3).
pub static MCAChannelIDPresent: Rule<E> = Rule {
    name: "MCAChannelIDPresent",
    category: Category::Audio,
    description: "MCAChannelID shall not be present in an MGA Soundfield Group Label SubDescriptor (§5.6.2 Table 3).",
    example: Some("<MCAChannelID>1</MCAChannelID> in an MGASoundfieldGroupLabelSubDescriptor."),
    editions: &[checked(E::V2023, "5.6.2", Shall)],
};

/// MCAContent, MCAUseClass, MCATitle or MCATitleVersion is absent (§5.6.2 Table 3).
pub static SoundfieldGroupLabelItemMissing: Rule<E> = Rule {
    name: "SoundfieldGroupLabelItemMissing",
    category: Category::Audio,
    description: "MCAContent, MCAUseClass, MCATitle and MCATitleVersion should be present in each MGA Soundfield Group Label SubDescriptor (§5.6.2 Table 3): one of them is absent.",
    example: Some("An MGASoundfieldGroupLabelSubDescriptor without MCAUseClass."),
    editions: &[checked(E::V2023, "5.6.2", Should).interpret("Checked on presence. Their values are not checked: ST 2067-203:2023 does not require the MCA Controlled Vocabulary of ST 377-41 (ST 2127-1:2022 §9.1 only says application standards should adopt it), and under Operational Mode A MCATitle is compared with the audioProgrammeLabel of the S-ADM metadata, which is not read.", None)],
};

/// The EditRate of an MGASADMSignalSequence Resource differs from the Track File's Essence Track (§6.3.2).
pub static ResourceEditRateNotTrackFile: Rule<E> = Rule {
    name: "ResourceEditRateNotTrackFile",
    category: Category::Audio,
    description: "The EditRate of each Resource of an MGASADMSignalSequence shall be set to a value equal to the Edit Rate of the Essence Track in the referenced MXF file (§6.3.2): they differ.",
    example: Some("<EditRate>25 1</EditRate> on a Resource whose Track File's Essence Track has EditRate 50/1."),
    editions: &[checked(E::V2023, "6.3.2", Shall).interpret("Checked on the Resource EditRate (the Composition EditRate when absent) against the EditRate of the Timeline Track of the top-level File Package that the File Descriptor's LinkedTrackID names (the only Timeline Track when there is no LinkedTrackID).", None)],
};

/// The audio sampling rate changes within an MGA S-ADM Virtual Track (§6.3.3).
pub static AudioSampleRateNotHomogeneous: Rule<E> = Rule {
    name: "AudioSampleRateNotHomogeneous",
    category: Category::Audio,
    description: "Within a given MGA S-ADM Virtual Track, the audio sampling rate of the MGA S-ADM Signal shall remain constant (§6.3.3): Track Files referenced by the Virtual Track have different AudioSampleRate values.",
    example: Some("One Resource's Track File with AudioSampleRate 48000/1 and another, on the same TrackId, with 96000/1."),
    editions: &[checked(E::V2023, "6.3.3", Shall).interpret("Checked on the AudioSampleRate of the MGA Sound Essence Descriptors of the Track Files in the package.", None)],
};

/// An MGASoundfieldGroupLinkID is not the MCALinkID of a label in the Track File (§6.3.5.3).
pub static SoundfieldGroupLinkIdNotInTrackFile: Rule<E> = Rule {
    name: "SoundfieldGroupLinkIdNotInTrackFile",
    category: Category::Audio,
    description: "The value of each MGASoundfieldGroupLinkID element shall be the MCALinkID of one MGA Soundfield Group Label SubDescriptor present in the MGA S-ADM Track File referenced by the Resource identified by the ResourceId element (§6.3.5.3; Subclause 6.3.4.5 likewise): no such label has that MCALinkID.",
    example: Some("<imfsadm:MGASoundfieldGroupLinkID>urn:uuid:dead…</imfsadm:MGASoundfieldGroupLinkID> while the Track File's labels have MCALinkIDs urn:uuid:4603… and urn:uuid:0357…."),
    editions: &[checked(E::V2023, "6.3.5.3", Shall).interpret("Checked when the Track File of the selected Resource is in the package.", None)],
};

/// Operational Mode A label items: ADMAudioProgrammeID absent, or ADMAudioContentID / ADMAudioObjectID present (§7.2.2 Table 8).
pub static OperationalModeALabelItems: Rule<E> = Rule {
    name: "OperationalModeALabelItems",
    category: Category::Audio,
    description: "In an MGA S-ADM Track File of an MGA S-ADM Virtual Track in Operational Mode A, ADMAudioProgrammeID shall be present in each MGA Soundfield Group Label SubDescriptor, and ADMAudioContentID and ADMAudioObjectID shall not be present (§7.2.2 Table 8).",
    example: Some("An MGASoundfieldGroupLabelSubDescriptor without ADMAudioProgrammeID in a Track File of a Virtual Track whose MGASADMOperationalMode is Operational Mode A."),
    editions: &[checked(E::V2023, "7.2.2", Shall).interpret("Checked for the Track Files of Virtual Tracks whose MGASADMVirtualTrackParameterSet names Operational Mode A. That each ADMAudioProgrammeID names an audioProgramme of the S-ADM metadata, one label per audioProgramme, and the MCATitle rule of Table 8 need the S-ADM metadata and are not checked.", None)],
};

/// The Electro-Spatial Formulation of the MGA Sound Essence Descriptor is not 15 (§5.5.1 Table 1).
pub static TrackFileElectrospatialFormulation: Rule<E> = Rule {
    name: "TrackFileElectrospatialFormulation",
    category: Category::Audio,
    description: "If present, the Electro-Spatial Formulation item of the MGA Sound Essence Descriptor shall be 15, multi-channel mode default (§5.5.1 Table 1).",
    example: Some("<ElectrospatialFormulation>ElectroSpatialFormulation_TwoChannelMode</ElectrospatialFormulation>"),
    editions: &[checked(E::V2023, "5.5.1", Shall).interpret("The value is read as the number or as its ElectroSpatialFormulation register symbol.", None)],
};

/// The index table of an MGA S-ADM Track File is missing or has an Edit Unit that is not a random access point (§5.2).
pub static IndexTableRandomAccess: Rule<E> = Rule {
    name: "IndexTableRandomAccess",
    category: Category::Audio,
    description: "The Index Table shall be present and the Random Access flag of the Index Entry Array shall be 1 for all Edit Units (§5.2): the Track File has no index table segment, a segment without an Index Entry Array, or an Index Entry whose Random Access flag is 0.",
    example: Some("An Index Entry with Flags 00h."),
    editions: &[checked(E::V2023, "5.2", Shall).interpret("Checked on the index table segments of the partitions of the Track File (found from the Random Index Pack or the PreviousPartition links). A segment without an Index Entry Array has no flags to set to 1 and is reported. Not checked when the partitions or the index tables cannot be read.", None)],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &SequenceResourceNotTrackFile,
    &VirtualTrackParameterSetMissing,
    &VirtualTrackParameterSetDuplicate,
    &VirtualTrackParameterSetIdDuplicate,
    &VirtualTrackParameterSetOrphaned,
    &VirtualTrackParameterSetInvalid,
    &OperationalModeUnknown,
    &OperationalModeNotRecognized,
    &SoundfieldGroupSelectorDuplicate,
    &SoundfieldGroupSelectorResourceIdOrphaned,
    &SoundfieldGroupLinkIdDuplicate,
    &EditRateNotHomogeneous,
    &EditRateNotMultipleOfMainImage,
    &TrackFileNotMGA,
    &TrackFileAudioSampleRate,
    &TrackFileQuantizationBits,
    &TrackFileSoundCompression,
    &TrackFileReferenceItemMissing,
    &TrackFileElectrospatialFormulation,
    &IndexTableRandomAccess,
    &TrackFileNotClipWrapped,
    &ContainerConstraintsSubDescriptorMissing,
    &SADMSectionCount,
    &SADMSectionIdentifier,
    &SADMSectionNotFirst,
    &AudioMetadataPackUsed,
    &SADMSubDescriptorMismatch,
    &SADMProfileLevelULBatchMissing,
    &ForbiddenMCASubDescriptor,
    &SoundfieldGroupLabelForSupplementalSection,
    &SoundfieldGroupLabelValue,
    &MCATagNameMissing,
    &MCAChannelIDPresent,
    &SoundfieldGroupLabelItemMissing,
    &ResourceEditRateNotTrackFile,
    &AudioSampleRateNotHomogeneous,
    &SoundfieldGroupLinkIdNotInTrackFile,
    &OperationalModeALabelItems,
];
