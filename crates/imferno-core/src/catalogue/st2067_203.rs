//! Rule table: SMPTE ST 2067-203 (MGA S-ADM Audio Plug-in), CPL level.
//!
//! Every row checked against the text of exactly its edition: Clause 6
//! (Composition) and Clause 7 (Operational Modes) of SMPTE ST 2067-203:2023.
//! The MGA S-ADM Track File (Clause 5, §7.2.2) and the S-ADM metadata are
//! not checked yet (MXF level and metadata level, issue #117).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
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
        "Checked on the presence of the two elements TrackFileResourceType adds (SourceEncoding and TrackFileId, ST 2067-3); the xsi:type value is not checked. A Sequence with no Resource at all is ST2067-3/ExtensionSequenceNotSequenceType. Whether the Track File is an MGA S-ADM Track File is an MXF-level check imferno does not make yet.",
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
        "Two equal MGASoundfieldGroupLinkID values reference the same MGA Soundfield Group Label SubDescriptor (the one whose MCALinkID they equal). Whether each value is the MCALinkID of a SubDescriptor in the MGA S-ADM Track File is an MXF-level check imferno does not make yet.",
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
        "Checked on the Resource EditRate (the Composition EditRate when absent). The audio sampling rate, which §6.3.3 also requires to remain constant, is carried in the Track Files and is not checked yet.",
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
];
