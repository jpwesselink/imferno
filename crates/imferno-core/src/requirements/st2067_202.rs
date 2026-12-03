//! Requirements of SMPTE ST 2067-202:2023 (ISXD Plug-in).

use super::ReqStrength::{Shall, ShallNot};
use super::{c, na, nc, part, sum, Entry, Uncounted};
use super::{DEF, READERS};

const STATIC: &str = "the Static XML Documents (text-based metadata of RP 2057 in Generic Stream Partitions) and their Descriptive Metadata are not read";
const LAYOUT: &str = "the essence container label (Frame Wrapped ISXD Container), the ContainerConstraintsSubDescriptor ST 379-2 requires and the key of each element are checked; that each element is the content of one edit unit is not";
const CONSTRAINED: &str = "well-formedness is checked; validity against the schema of the application's data model and the constraints of ST 429-17 are not";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 XML Schema Definitions
    na(&["4"], Shall, "The clause applies where a structure is given as XML schema", DEF),
    na(&["4"], Shall, "The prose takes precedence over the schema", DEF),
    // 5 ISXD Track File
    sum(&["5.2"], Shall, "An ISXD Track File conforms to Clause 7", &["7"]),
    part(&["5.3"], Shall, "Each frame-wrapped data item holds a Constrained XML Document", CONSTRAINED, &["DocumentNotXml"]),
    c(&["5.3"], Shall, "All documents of the stream have the same root element name and namespace", &["DocumentRootNotIdentical"]),
    c(&["5.3"], Shall, "That namespace is given by the NamespaceURI of the ISXDDataEssenceDescriptor", &["DocumentNamespaceMismatch"]),
    nc(&["5.4"], Shall, "Each Static XML Document is in a Generic Stream Partition for text-based metadata (RP 2057)", STATIC),
    nc(&["5.4"], Shall, "With several Static XML Documents, their Descriptive Metadata segments are referenced by the same Sequence", STATIC),
    nc(&["5.4"], Shall, "That Static Track is strongly referenced by the top-level File Package", STATIC),
    nc(&["5.4"], Shall, "Generic Stream Partitions with Static XML Documents come just before the footer partition", STATIC),
    // 6 ISXD Virtual Track
    c(&["6"], Shall, "A Composition that references an ISXD Track File has one or more ISXD Virtual Tracks", &["ISXDVirtualTrackMissing"]),
    na(&["6"], Shall, "An ISXD Virtual Track consists of ISXDSequence elements", DEF),
    c(&["6"], Shall, "ISXDSequence elements contain Resources of type TrackFileResourceType", &["ISXDSequenceNoResources"]),
    c(&["6"], Shall, "Each Resource references a single ISXD Track File", &["ISXDSequenceSourceEncodingInvalid"]),
    c(&["6"], Shall, "The Edit Rate of an ISXD Virtual Track equals that of the Main Image Virtual Track", &["EditRateMismatch"]),
    c(&["6"], Shall, "The ISXD Track Files of a Virtual Track have the same NamespaceURI", &["NamespaceUriMismatch"]),
    c(&["6"], Shall, "That namespace is given by the NamespaceURI of the ISXDDataEssenceDescriptor", &["NamespaceUriMissing"]),
    // 7 Mapping to the MXF Generic Container
    part(&["7.1"], Shall, "The ISXD Track File is frame-wrapped (ST 379-2)", LAYOUT, &["EssenceContainerInvalid", "ContainerConstraintsSubDescriptorMissing"]),
    c(&["7.1"], Shall, "Each data frame is KLV-wrapped with a Generic Container Data Element Key", &["DataElementKeyInvalid"]),
    part(&["7.2"], ShallNot, "Clip wrapping is not used", LAYOUT, &["EssenceContainerInvalid"]),
    part(&["7.3"], ShallNot, "Custom wrapping is not used", LAYOUT, &["EssenceContainerInvalid"]),
    c(&["7.4"], Shall, "Only Data Elements are carried", &["DataElementKeyInvalid"]),
    part(&["7.4"], Shall, "Each Data Item holds a single Data Element", "an element count above 1 in the key is reported; a count of 0, which some files carry, is not, and the elements of an item are not counted", &["DataItemNotSingleElement"]),
    // 8 KLV coding
    part(&["8.1"], Shall, "The data element key is Frame Wrapped ISXD Data", "the fixed bytes of the key are checked; whether the element count and element number bytes match the item is not", &["DataElementKeyInvalid"]),
    nc(&["8.2"], Shall, "The length field complies with ST 377-1", "the lengths of the essence packets are read, but a malformed length is not reported"),
    part(&["8.3"], Shall, "The value is a Constrained XML Document", CONSTRAINED, &["DocumentNotXml"]),
    c(&["8.3"], Shall, "The document has a default namespace equal to NamespaceURI", &["DocumentNamespaceMismatch"]),
    nc(&["8.3"], Shall, "The value lasts 1 / Edit Rate", "the documents are read, but their timing is not related to the Edit Rate"),
    // 9 Essence Container label and Essence Descriptor
    c(&["9.1"], Shall, "The Essence Container UL is Frame Wrapped ISXD Container", &["EssenceContainerInvalid"]),
    na(&["9.2"], Shall, "The ISXDDataEssenceDescriptor is a subclass of the Generic Data Essence Descriptor", DEF),
    nc(&["9.2"], Shall, "The keys of the descriptor and its items are those of Table 4", "the keys are not compared with Table 4: the RegXML reader names the set and items by the registers"),
    nc(&["9.2"], Shall, "The header metadata has a File Descriptor for each Essence Element", "not checked for ISXD Track Files"),
    na(&["9.2"], Shall, "Implementations ignore unrecognized SubDescriptors", READERS),
    c(&["9.3"], Shall, "DataEssenceCoding is present", &["DataEssenceCodingMissing"]),
    c(&["9.3"], Shall, "DataEssenceCoding is UTF-8 Text Data Essence Coding", &["DataEssenceCodingInvalid"]),
    nc(&["9.3"], Shall, "All other items have their ST 377-1 default values", "the other items of the descriptor are not compared with their defaults"),
];

/// Rules that check what the edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[];
