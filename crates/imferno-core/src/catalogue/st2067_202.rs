//! Rule table: SMPTE ST 2067-202 (ISXD Plug-in).
//!
//! Every row checked against the text of its edition (C1/C4).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-202 (ISXD Plug-in) imferno knows.
    pub enum St2067_202Edition for Spec::St2067_202 {
        V2023 => "2023",
    }
}

type E = St2067_202Edition;

/// ISXDDataEssenceDescriptor: NamespaceURI shall be present (§9.2 Table 5, Req).
pub static NamespaceUriMissing: Rule<E> = Rule {
    name: "NamespaceUriMissing",
    category: Category::Data,
    description: "ISXDDataEssenceDescriptor: NamespaceURI shall be present (§9.2 Table 5, Req).",
    example: Some("<ISXDDataEssenceDescriptor>  <!-- missing required <NamespaceURI>… --> </ISXDDataEssenceDescriptor>"),
    editions: &[
        checked(E::V2023, "9.2", Shall),
    ],
};

/// ISXDSequence shall contain at least one Resource.
pub static ISXDSequenceNoResources: Rule<E> = Rule {
    name: "ISXDSequenceNoResources",
    category: Category::Data,
    description: "ISXDSequence shall contain at least one Resource.",
    example: Some("<ISXDSequence><ResourceList/></ISXDSequence>"),
    editions: &[checked(E::V2023, "6", Shall)],
};

/// ISXDSequence Resource.SourceEncoding does not reference an ISXDDataEssenceDescriptor.
pub static ISXDSequenceSourceEncodingInvalid: Rule<E> = Rule {
    name: "ISXDSequenceSourceEncodingInvalid",
    category: Category::Data,
    description: "ISXDSequence Resource.SourceEncoding does not reference an ISXDDataEssenceDescriptor.",
    example: Some("<ISXDSequence>…<SourceEncoding>urn:uuid:…</SourceEncoding></ISXDSequence>  <!-- UUID doesn't resolve to an ISXDDataEssenceDescriptor -->"),
    editions: &[
        checked(E::V2023, "6", Shall).interpret("Each Resource of an ISXDSequence shall reference a single ISXD Track File; imferno checks this through the Resource's SourceEncoding, which must resolve to an ISXDDataEssenceDescriptor.", None),
    ],
};

/// All ISXD Track Files referenced by an ISXD Virtual Track shall have an identical NamespaceURI value (§6).
pub static NamespaceUriMismatch: Rule<E> = Rule {
    name: "NamespaceUriMismatch",
    category: Category::Data,
    description: "All ISXD Track Files referenced by an ISXD Virtual Track shall have an identical NamespaceURI value (§6).",
    example: Some("Two ISXDSequences with the same TrackId point at descriptors whose <NamespaceURI> differs."),
    editions: &[
        checked(E::V2023, "6", Shall),
    ],
};

/// The Edit Rate of an ISXD Virtual Track shall be equal to the Edit Rate of the Main Image Virtual Track (§6).
pub static EditRateMismatch: Rule<E> = Rule {
    name: "EditRateMismatch",
    category: Category::Data,
    description: "The Edit Rate of an ISXD Virtual Track shall be equal to the Edit Rate of the Main Image Virtual Track (§6).",
    example: Some("ISXDSequence Resource with <EditRate>48 1</EditRate> in a Composition whose Main Image Virtual Track runs at 24000/1001."),
    editions: &[
        checked(E::V2023, "6", Shall),
    ],
};

/// A Composition that references an ISXD Track File shall contain one or more ISXD Virtual Tracks (§6).
pub static ISXDVirtualTrackMissing: Rule<E> = Rule {
    name: "ISXDVirtualTrackMissing",
    category: Category::Data,
    description: "A Composition that references an ISXD Track File shall contain one or more ISXD Virtual Tracks (§6).",
    example: Some("A MainImageSequence Resource whose SourceEncoding resolves to an ISXDDataEssenceDescriptor, in a CPL with no ISXDSequence."),
    editions: &[
        checked(E::V2023, "6", Shall),
    ],
};

/// ISXDDataEssenceDescriptor: DataEssenceCoding shall be present (§9.3).
pub static DataEssenceCodingMissing: Rule<E> = Rule {
    name: "DataEssenceCodingMissing",
    category: Category::Data,
    description: "ISXDDataEssenceDescriptor: DataEssenceCoding shall be present (§9.3).",
    example: Some("<ISXDDataEssenceDescriptor>  <!-- no <DataEssenceCoding> UL --> </ISXDDataEssenceDescriptor>"),
    editions: &[
        checked(E::V2023, "9.3", Shall),
    ],
};

/// ISXDDataEssenceDescriptor: DataEssenceCoding shall be the UTF-8 Text Data Essence Coding UL (§9.3 Table 6).
pub static DataEssenceCodingInvalid: Rule<E> = Rule {
    name: "DataEssenceCodingInvalid",
    category: Category::Data,
    description: "ISXDDataEssenceDescriptor: DataEssenceCoding shall be the UTF-8 Text Data Essence Coding UL (§9.3 Table 6).",
    example: Some("<DataEssenceCoding>urn:smpte:ul:060e2b34.04010105.0e090607.01010103</DataEssenceCoding>  <!-- container UL instead of 0e090606 coding UL -->"),
    editions: &[
        checked(E::V2023, "9.3", Shall).interpret("The UL is compared ignoring its version byte (byte 8).", None),
    ],
};

/// The Essence Container UL shall be the Frame Wrapped ISXD Container UL (§9.1 Table 3).
pub static EssenceContainerInvalid: Rule<E> = Rule {
    name: "EssenceContainerInvalid",
    category: Category::Data,
    description: "The Essence Container UL of an ISXD Track File, as carried in its Essence Descriptor (ContainerFormat), shall be the Frame Wrapped ISXD Container UL, urn:smpte:ul:060e2b34.04010105.0e090607.01010103 (§9.1 Table 3).",
    example: Some("<ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0d010301.02060200</ContainerFormat>  <!-- clip-wrapped WAV container on an ISXDDataEssenceDescriptor -->"),
    editions: &[
        checked(E::V2023, "9.1", Shall).interpret("Checked on the ISXDDataEssenceDescriptor in the CPL and in the Track File; the UL is compared ignoring its version byte (byte 8). Its presence, and its inclusion in the Preface and Partition Pack batches, are ST 377-1 (Annex F.2, Annex A.2, §7.1) and ST 2067-2 §6.8 rules.", None),
    ],
};

/// An essence element of an ISXD Track File does not have the Frame Wrapped ISXD Data key (§8.1).
pub static DataElementKeyInvalid: Rule<E> = Rule {
    name: "DataElementKeyInvalid",
    category: Category::Data,
    description: "Each data frame of an ISXD Track File shall be KLV-wrapped with the Frame Wrapped ISXD Data key, urn:smpte:ul:060e2b34.01020105.0e090502.01kk01nn (§8.1 Table 2), and only Data Elements are carried: an element in the essence has another key.",
    example: Some("A Generic Container sound element (…0d010301.16010101) in the essence of an ISXD Track File."),
    editions: &[
        checked(E::V2023, "8.1", Shall).interpret(KEYS, None),
    ],
};

/// A Data Item of an ISXD Track File holds more than one Data Element (§7.4).
pub static DataItemNotSingleElement: Rule<E> = Rule {
    name: "DataItemNotSingleElement",
    category: Category::Data,
    description: "Each Data Item of an ISXD Track File shall contain only a single Data Element (§7.4): the element count (byte 14, kk) of an ISXD data key is above 1.",
    example: Some("Key urn:smpte:ul:060e2b34.01020105.0e090502.01020102 (two elements in the item)."),
    editions: &[
        checked(E::V2023, "7.4", Shall).interpret("Checked on the element count byte (kk) of each ISXD data key: a count above 1 is reported. A count of 0 is not: §8.1 only names the byte (Table 2, NOTE 1). An encrypted triplet (ST 429-6) is checked on its Source Key; one whose Source Key cannot be read is not checked.", None),
    ],
};

/// A frame of an ISXD Track File is not a well-formed XML document (§5.3).
pub static DocumentNotXml: Rule<E> = Rule {
    name: "DocumentNotXml",
    category: Category::Data,
    description: "Each frame-wrapped data item of an ISXD Track File shall contain a Constrained XML Document (§5.3): the value of a data element is not a well-formed XML document.",
    example: Some("A data element whose value is empty or ends inside an element."),
    editions: &[
        checked(E::V2023, "5.3", Shall).interpret(DOCUMENTS, None),
    ],
};

/// The XML documents of an ISXD Track File do not all have the same root element name and namespace (§5.3).
pub static DocumentRootNotIdentical: Rule<E> = Rule {
    name: "DocumentRootNotIdentical",
    category: Category::Data,
    description: "All XML documents of the ISXD stream of a Track File shall have identical root element name and namespace name (§5.3).",
    example: Some("Frame 0 has root {urn:a}Metadata, frame 1 has root {urn:a}Header."),
    editions: &[
        checked(E::V2023, "5.3", Shall).interpret(DOCUMENTS, None),
    ],
};

/// The namespace of the XML documents of an ISXD Track File is not its NamespaceURI (§5.3, §8.3).
pub static DocumentNamespaceMismatch: Rule<E> = Rule {
    name: "DocumentNamespaceMismatch",
    category: Category::Data,
    description: "The XML documents of an ISXD Track File shall be encoded with a default namespace name equal to the NamespaceURI of the ISXDDataEssenceDescriptor (§8.3): the namespace of the root element of a document, or the default namespace in scope on it, is missing or differs from NamespaceURI.",
    example: Some("<m:Metadata xmlns:m=\"urn:a\"/> (no default namespace), or a default namespace urn:b with NamespaceURI urn:a."),
    editions: &[
        checked(E::V2023, "8.3", Shall).interpret(DOCUMENTS, None),
    ],
};

const KEYS: &str = "Checked on the keys of the KLV packets in the essence partitions of the Track File, fill items aside; the version byte and the kk and nn bytes are not compared. An encrypted triplet (ST 429-6) counts as the element its Source Key names; one whose Source Key cannot be read is not checked. Not checked when the partitions cannot be read.";
const DOCUMENTS: &str = "Checked on the value of every ISXD data element of the essence partitions of the Track File, read as XML (well-formedness, the root element and the namespace declarations in scope on it). Validity against the schema of the application's data model, and the constraints of ST 429-17, are not checked. Not checked when the partitions cannot be read or a value exceeds 64 MiB, nor on encrypted triplets (ST 429-6), whose value is encrypted.";

/// No ContainerConstraintsSubDescriptor on the ISXD Data Essence Descriptor (§7.1 → ST 379-2).
pub static ContainerConstraintsSubDescriptorMissing: Rule<E> = Rule {
    name: "ContainerConstraintsSubDescriptorMissing",
    category: Category::Data,
    description: "The ISXD Track File shall use frame wrapping as specified in ST 379-2 (§7.1); encoders that conform to ST 379-2:2010 shall add a ContainerConstraintsSubDescriptor to the SubDescriptors of the top-most File Descriptor (ST 379-2:2010 §7): the ISXD Data Essence Descriptor has none.",
    example: Some("An ISXDDataEssenceDescriptor whose SubDescriptors hold no ContainerConstraintsSubDescriptor."),
    editions: &[checked(E::V2023, "7.1", Shall).interpret("ST 2067-202:2023 dates ST 379-2:2010. Checked on each ISXDDataEssenceDescriptor in the Track File header metadata, the top-most File Descriptor of an OP1a ISXD Track File.", None)],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &NamespaceUriMissing,
    &ISXDSequenceNoResources,
    &ISXDSequenceSourceEncodingInvalid,
    &NamespaceUriMismatch,
    &EditRateMismatch,
    &ISXDVirtualTrackMissing,
    &DataEssenceCodingMissing,
    &DataEssenceCodingInvalid,
    &EssenceContainerInvalid,
    &ContainerConstraintsSubDescriptorMissing,
    &DataElementKeyInvalid,
    &DataItemNotSingleElement,
    &DocumentNotXml,
    &DocumentRootNotIdentical,
    &DocumentNamespaceMismatch,
];
