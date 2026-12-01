//! Rule table: SMPTE ST 2067-204 (Audio with ADM Metadata Plug-in), CPL level.
//!
//! Every row checked against the text of exactly its edition: Clause 6
//! (Composition) and Clause 7 (Operational Modes) of SMPTE ST 2067-204:2026-05.
//! The ADM Audio Track File (Clause 5, §7.2.2) is checked only as far as the
//! MXF header metadata imferno reads shows it (its ST 2131 SubDescriptors are
//! not in the SMPTE registers imferno embeds); the ADM metadata is not
//! checked yet (issue #117).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-204 (Audio with ADM Metadata Plug-in) imferno knows.
    pub enum St2067_204Edition for Spec::St2067_204 {
        V2026_05 => "2026-05",
    }
}

type E = St2067_204Edition;

/// A Resource of an ADMAudioSequence is not of type TrackFileResourceType (§6.3.2).
pub static SequenceResourceNotTrackFile: Rule<E> = Rule {
    name: "SequenceResourceNotTrackFile",
    category: Category::Audio,
    description: "Each ADMAudioSequence element shall contain one or more Resource elements of type TrackFileResourceType, each referencing an ADM Audio Track File (§6.3.2): a Resource has no TrackFileId or no SourceEncoding, both required by TrackFileResourceType.",
    example: Some("<imfadm:ADMAudioSequence>…<Resource xsi:type=\"TrackFileResourceType\"><Id>…</Id><IntrinsicDuration>10</IntrinsicDuration><SourceEncoding>…</SourceEncoding></Resource>…  <!-- no TrackFileId -->"),
    editions: &[checked(E::V2026_05, "6.3.2", Shall).interpret(
        "Checked on the presence of the two elements TrackFileResourceType adds (SourceEncoding and TrackFileId, ST 2067-3); the xsi:type value is not checked. A Sequence with no Resource at all is ST2067-3/ExtensionSequenceNotSequenceType. Whether the Track File is an ADM Audio Track File is TrackFileNotWAVEPCM and TrackFileChannelAssignment.",
        None,
    )],
};

/// Exactly one ADMAudioVirtualTrackParameterSet per ADM Audio Virtual Track (§6.3.4.1): none.
pub static VirtualTrackParameterSetMissing: Rule<E> = Rule {
    name: "VirtualTrackParameterSetMissing",
    category: Category::Audio,
    description: "The ExtensionProperties element of the Composition Playlist shall include exactly one ADMAudioVirtualTrackParameterSet for each ADM Audio Virtual Track (§6.3.4.1): an ADM Audio Virtual Track (the ADMAudioSequence elements sharing one TrackId) has none.",
    example: Some("An ADMAudioSequence with TrackId urn:uuid:8a18… and no imfadm:ADMAudioVirtualTrackParameterSet whose TrackId is urn:uuid:8a18…."),
    editions: &[checked(E::V2026_05, "6.3.4.1", Shall)],
};

/// Exactly one ADMAudioVirtualTrackParameterSet per ADM Audio Virtual Track (§6.3.4.1): more than one.
pub static VirtualTrackParameterSetDuplicate: Rule<E> = Rule {
    name: "VirtualTrackParameterSetDuplicate",
    category: Category::Audio,
    description: "The ExtensionProperties element of the Composition Playlist shall include exactly one ADMAudioVirtualTrackParameterSet for each ADM Audio Virtual Track (§6.3.4.1): an ADM Audio Virtual Track has more than one.",
    example: Some("Two imfadm:ADMAudioVirtualTrackParameterSet elements with the same TrackId."),
    editions: &[checked(E::V2026_05, "6.3.4.1", Shall)],
};

/// No two ADMAudioVirtualTrackParameterSet instances shall have the same Id (§6.3.4.2).
pub static VirtualTrackParameterSetIdDuplicate: Rule<E> = Rule {
    name: "VirtualTrackParameterSetIdDuplicate",
    category: Category::Audio,
    description: "No two ADMAudioVirtualTrackParameterSet instances shall have the same Id values (§6.3.4.2).",
    example: Some("Two imfadm:ADMAudioVirtualTrackParameterSet elements with <imfadm:Id>urn:uuid:3479…</imfadm:Id>."),
    editions: &[checked(E::V2026_05, "6.3.4.2", Shall)],
};

/// The TrackId of an ADMAudioVirtualTrackParameterSet names no ADM Audio Virtual Track (§6.3.4.3).
pub static VirtualTrackParameterSetOrphaned: Rule<E> = Rule {
    name: "VirtualTrackParameterSetOrphaned",
    category: Category::Audio,
    description: "The TrackId of an ADMAudioVirtualTrackParameterSet shall be the TrackId of the ADM Audio Virtual Track it describes (§6.3.4.3): no ADMAudioSequence in the Composition has that TrackId.",
    example: Some("<imfadm:TrackId>urn:uuid:ec7a…</imfadm:TrackId> while the only ADMAudioSequence has TrackId urn:uuid:8a18…."),
    editions: &[checked(E::V2026_05, "6.3.4.3", Shall)],
};

/// An ADMAudioVirtualTrackParameterSet is not as defined in Table 6 / Table 7.
pub static VirtualTrackParameterSetInvalid: Rule<E> = Rule {
    name: "VirtualTrackParameterSetInvalid",
    category: Category::Audio,
    description: "An ADMAudioVirtualTrackParameterSet element shall be as defined in Table 5 (§6.3.4.1), and each ADMSoundfieldGroupSelector as defined in Table 6 (Subclause 6.3.5.1): Id, TrackId and ADMOperationalMode exactly once and in that order, Id, TrackId and ResourceId of type dcml:UUIDType, at least one ADMSoundfieldGroupLinkID (dcml:UUIDType) per ADMSoundfieldGroupSelector.",
    example: Some("<imfadm:ADMAudioVirtualTrackParameterSet><imfadm:Id>urn:uuid:3479…</imfadm:Id><imfadm:ADMOperationalMode>…</imfadm:ADMOperationalMode></imfadm:ADMAudioVirtualTrackParameterSet>  <!-- no TrackId -->"),
    editions: &[checked(E::V2026_05, "6.3.4.1", Shall).interpret(
        "Checked on the children of CompositionPlaylist/ExtensionProperties in the http://www.smpte-ra.org/ns/2067-204/2022 namespace; elements of other namespaces inside them (the xs:any extension point, §6.3.4.6) are skipped. Checked here because imferno runs no XML Schema for this namespace. The first problem of each element is reported, and an element with a problem takes no part in the cross-reference rules.",
        None,
    )],
};

/// The ADMOperationalMode is in this document's namespace but names no Operational Mode it defines.
pub static OperationalModeUnknown: Rule<E> = Rule {
    name: "OperationalModeUnknown",
    category: Category::Audio,
    description: "The ADMOperationalMode shall be the URI of the Operational Mode to which the ADM Audio Virtual Track conforms (§6.3.4.4), and each Operational Mode is identified by a predefined URI (Subclause 7.1). The value is in this document's namespace (http://www.smpte-ra.org/ns/2067-204/2022) but names no Operational Mode this document defines: the only one is Operational Mode A, http://www.smpte-ra.org/ns/2067-204/2022#Operational-Mode-A (Subclause 7.2.3). An empty value names no Operational Mode either.",
    example: Some("<imfadm:ADMOperationalMode>http://www.smpte-ra.org/ns/2067-204/2022#Operational-Mode-XYZ</imfadm:ADMOperationalMode>"),
    editions: &[checked(E::V2026_05, "6.3.4.4", Shall).interpret(
        "A URI that starts with this document's namespace URI is read as naming an Operational Mode of this document: §7.1 allows Operational Modes \"defined in this document or elsewhere\", but no other document defines URIs in this namespace. Compared after trimming XML whitespace, otherwise exactly. A URI outside the namespace is OperationalModeNotRecognized.",
        None,
    )],
};

/// The ADMOperationalMode names an Operational Mode defined elsewhere, which imferno does not know.
pub static OperationalModeNotRecognized: Rule<E> = Rule {
    name: "OperationalModeNotRecognized",
    category: Category::Audio,
    description: "An ADM Audio Virtual Track shall conform to an Operational Mode defined in this document or elsewhere (§7.1). Its ADMOperationalMode names an Operational Mode outside this document, which imferno does not know: conformance to that Operational Mode was not checked.",
    example: Some("<imfadm:ADMOperationalMode>urn:example:operational-mode-b</imfadm:ADMOperationalMode>"),
    editions: &[checked(E::V2026_05, "7.1", Shall)
        .severity(Severity::Warning)
        .reason("Not a violation: §7.1 allows Operational Modes defined elsewhere. Reported because the constraints of that Operational Mode were not checked.")],
};

/// More than one ADMSoundfieldGroupSelector for one Resource (§6.3.4.5).
pub static SoundfieldGroupSelectorDuplicate: Rule<E> = Rule {
    name: "SoundfieldGroupSelectorDuplicate",
    category: Category::Audio,
    description: "There shall be zero or one ADMSoundfieldGroupSelector elements for each Resource in the ADM Audio Virtual Track (§6.3.4.5): an ADMAudioVirtualTrackParameterSet has more than one for one Resource.",
    example: Some("Two imfadm:ADMSoundfieldGroupSelector elements in one ADMAudioVirtualTrackParameterSet, both with ResourceId urn:uuid:f0b7…."),
    editions: &[checked(E::V2026_05, "6.3.4.5", Shall)],
};

/// An ADMSoundfieldGroupSelector ResourceId names no Resource of the Virtual Track (§6.3.5.2).
pub static SoundfieldGroupSelectorResourceIdOrphaned: Rule<E> = Rule {
    name: "SoundfieldGroupSelectorResourceIdOrphaned",
    category: Category::Audio,
    description: "The ResourceId of an ADMSoundfieldGroupSelector shall be the Id of the Resource from which soundfield groups are selected (§6.3.5.2), a Resource in the ADM Audio Virtual Track (Subclause 6.3.4.5): no Resource of the ADMAudioSequence elements with the parameter set's TrackId has that Id.",
    example: Some("<imfadm:ResourceId>urn:uuid:dead…</imfadm:ResourceId> while the ADM Audio Virtual Track's only Resource has Id urn:uuid:f0b7…."),
    editions: &[checked(E::V2026_05, "6.3.5.2", Shall)],
};

/// One ADMSoundfieldGroupLabelSubDescriptor referenced twice in one selector (§6.3.4.5).
pub static SoundfieldGroupLinkIdDuplicate: Rule<E> = Rule {
    name: "SoundfieldGroupLinkIdDuplicate",
    category: Category::Audio,
    description: "Within each ADMSoundfieldGroupSelector element, no ADMSoundfieldGroupLabelSubDescriptor instance shall be referenced more than once (§6.3.4.5): two ADMSoundfieldGroupLinkID elements of one ADMSoundfieldGroupSelector carry the same value.",
    example: Some("<imfadm:ADMSoundfieldGroupLinkID>urn:uuid:4603…</imfadm:ADMSoundfieldGroupLinkID> twice in one imfadm:ADMSoundfieldGroupSelector."),
    editions: &[checked(E::V2026_05, "6.3.4.5", Shall).interpret(
        "Two equal ADMSoundfieldGroupLinkID values reference the same ADMSoundfieldGroupLabelSubDescriptor (the one whose MCALinkID they equal). Whether each value is the MCALinkID of a SubDescriptor in the ADM Audio Track File is an MXF-level check imferno does not make yet.",
        None,
    )],
};

/// The EditRate of an ADM Audio Virtual Track does not remain constant (§6.3.3).
pub static EditRateNotHomogeneous: Rule<E> = Rule {
    name: "EditRateNotHomogeneous",
    category: Category::Audio,
    description: "Within a given ADM Audio Virtual Track, the EditRate shall remain constant (§6.3.3): Resources of the ADMAudioSequence elements sharing one TrackId have different Edit Rates.",
    example: Some("One ADMAudioSequence Resource with <EditRate>50 1</EditRate> and another, on the same TrackId, with <EditRate>25 1</EditRate>."),
    editions: &[checked(E::V2026_05, "6.3.3", Shall).interpret(
        "Checked on the Resource EditRate (the Composition EditRate when absent). The audio sampling rate, which §6.3.3 also requires to remain constant, is AudioSampleRateNotHomogeneous.",
        None,
    )],
};

// ── ADM Audio Track File (Clause 5): MXF header metadata ──

/// A Track File referenced by an ADMAudioSequence has no Wave Audio Essence Descriptor (§5.1).
pub static TrackFileNotWAVEPCM: Rule<E> = Rule {
    name: "TrackFileNotWAVEPCM",
    category: Category::Audio,
    description: "Each Resource of an ADMAudioSequence references an ADM Audio Track File (Subclause 6.3.2), which shall comply with Subclause 5.3.4 (\"Audio Track Files → Wave Audio Essence Descriptor\") of ST 2067-2:2020 (§5.1): the File Descriptor of the referenced Track File is not a Wave Audio Essence Descriptor.",
    example: Some("An ADMAudioSequence Resource whose TrackFileId names an MXF file with an MGASoundEssenceDescriptor."),
    editions: &[checked(E::V2026_05, "5.1", Shall).interpret("Checked on the File Descriptor of the top-level File Package of each Track File an ADMAudioSequence Resource references, when the file is in the package.", None)],
};

/// The Channel Assignment of an ADM Audio Track File is not AudioLabelingFrameworkADMContent (§5.1).
pub static TrackFileChannelAssignment: Rule<E> = Rule {
    name: "TrackFileChannelAssignment",
    category: Category::Audio,
    description: "The Channel Assignment item of the Wave Audio Essence Descriptor of an ADM Audio Track File shall be equal to the AudioLabelingFrameworkADMContent label defined in ST 2131 (urn:smpte:ul:060e2b34.0401010d.04020210.05010000) (§5.1): it is absent or another label.",
    example: Some("<ChannelAssignment>urn:smpte:ul:060e2b34.0401010d.04020210.04010000</ChannelAssignment> (the ST 377-4 MCA framework)."),
    editions: &[checked(E::V2026_05, "5.1", Shall).interpret("ST 2067-204:2026-05 dates ST 2131:2026-05, whose AudioLabelingFrameworkADMContent label is compared ignoring the version byte.", None)],
};

/// An ADM Audio Track File carries AudioChannel, SoundfieldGroup or GroupOfSoundfieldGroups labels (§5.4.1).
pub static ForbiddenMCASubDescriptor: Rule<E> = Rule {
    name: "ForbiddenMCASubDescriptor",
    category: Category::Audio,
    description: "An ADM Audio Track File shall not contain instances of AudioChannelLabelSubDescriptor, SoundfieldGroupLabelSubDescriptor, or GroupOfSoundfieldGroupsLabelSubDescriptor (§5.4.1).",
    example: Some("A WAVEPCMDescriptor of an ADM Audio Track File whose SubDescriptors include an AudioChannelLabelSubDescriptor."),
    editions: &[checked(E::V2026_05, "5.4.1", Shall).interpret("Checked on the SubDescriptors of the File Descriptor.", None)],
};

/// The EditRate of an ADMAudioSequence Resource differs from the Track File's Essence Track (§6.3.2).
pub static ResourceEditRateNotTrackFile: Rule<E> = Rule {
    name: "ResourceEditRateNotTrackFile",
    category: Category::Audio,
    description: "The EditRate of each Resource of an ADMAudioSequence shall be set to a value equal to the Edit Rate of the Essence Track in the referenced MXF file (§6.3.2): they differ.",
    example: Some("<EditRate>25 1</EditRate> on a Resource whose Track File's Essence Track has EditRate 48000/1."),
    editions: &[checked(E::V2026_05, "6.3.2", Shall).interpret("Checked on the Resource EditRate (the Composition EditRate when absent) against the EditRate of the Timeline Track of the top-level File Package that the File Descriptor's LinkedTrackID names (the only Timeline Track when there is no LinkedTrackID).", None)],
};

/// The audio sampling rate changes within an ADM Audio Virtual Track (§6.3.3).
pub static AudioSampleRateNotHomogeneous: Rule<E> = Rule {
    name: "AudioSampleRateNotHomogeneous",
    category: Category::Audio,
    description: "Within a given ADM Audio Virtual Track, the audio sampling rate of the ADM Audio Track Files shall remain constant (§6.3.3): Track Files referenced by the Virtual Track have different AudioSampleRate values.",
    example: Some("One Resource's Track File with AudioSampleRate 48000/1 and another, on the same TrackId, with 96000/1."),
    editions: &[checked(E::V2026_05, "6.3.3", Shall).interpret("Checked on the AudioSampleRate of the File Descriptors of the Track Files in the package.", None)],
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
    &TrackFileNotWAVEPCM,
    &TrackFileChannelAssignment,
    &ForbiddenMCASubDescriptor,
    &ResourceEditRateNotTrackFile,
    &AudioSampleRateNotHomogeneous,
];
