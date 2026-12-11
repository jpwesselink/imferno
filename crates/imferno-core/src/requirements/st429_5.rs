//! Requirements of SMPTE ST 429-5 (D-Cinema Packaging — Timed Text Track
//! File), editions 2009 and 2017 (clause per edition, in that order).
//!
//! ST 2067-2:2013 and :2016 cite the 2009 edition, ST 2067-2:2020 the
//! 2017 edition; no IMF edition cites the 2023 edition, which is not
//! listed. The 2017 edition moves what concerns digital cinema Track Files
//! only to its §11 ("For digital cinema applications"): IMF Track Files are
//! not digital cinema Track Files, so those rows are not checked, and
//! ST 2067-2:2020 does not bring §11 in.
//!
//! The 2009 edition makes ST 429-3:2007 apply (§7, §7.6.1); that text is
//! not among the specs imferno checks against, so its rows are not
//! checked.

use super::ReqStrength::{Shall, ShallNot, Should};
use super::{c, na, nc, part, Entry, Uncounted};
use super::{READERS, SPECS};

/// The digital cinema clauses of 2017.
const D_CINEMA: &str = "applies to digital cinema Track Files only (§11.1); IMF Track Files are not, and imferno does not check them against it";
/// ST 429-3 is not in the spec texts.
const ST429_3: &str = "not checked: ST 429-3:2007, which this makes apply, is not among the spec texts imferno checks against";
/// The key of the resource item.
const KEY: &str = "checked on the first item of each Generic Stream partition that is not fill; the Source Key inside the triplet of an encrypted resource is not compared";
/// The header metadata structure.
const PACKAGES: &str = "not checked as a rule of its own: the File and Material Packages of a timed text Track File are read, but their tracks and Source Clips are not counted against this clause";
/// The index table.
const INDEX: &str = "ST 2067-2's TimedTextIndexNotSingleEntry reports index tables that index more than one edit unit or give an EditUnitByteCount other than 0; the Delta Entry Array, that the entry points at the start of the element and the number of segments are not compared";
/// The references between document and resources.
const REFERENCES: &str = "how a document references a resource is the document format's; for IMF, ST 2067-2 §5.4.5 and §5.4.6 say it for images and fonts, which ST 2067-2 checks, and every Generic Stream resource is checked to have a sub-descriptor; other kinds of reference are not looked for";
/// Local tags.
const TAGS: &str = "not checked: the local tags of the Timed Text descriptors are not compared with the range of dynamically allocated tags";

pub(crate) static ENTRIES: &[Entry] = &[
    // 6 (2017: 6.1) Generic Stream wrapper
    part(&["6", "6.1"], Shall, "Each Ancillary Resource is wholly contained in a Generic Stream partition of the same file", "a sub-descriptor whose EssenceStreamID names no Generic Stream partition holding a resource is reported; that the partition's item holds all of the resource's bytes is the resource format's matter and not checked", &["AncillaryResourceStreamMismatch"]),
    part(&["6", "6.1"], Shall, "Each Generic Stream partition contains exactly one Ancillary Resource", "more than one item is reported, and a partition without a resource when a sub-descriptor names it; an empty Generic Stream partition that no sub-descriptor names is not", &["GenericStreamMoreThanOneItem", "AncillaryResourceStreamMismatch"]),
    c(&["6", "6.1"], Shall, "Each Generic Stream partition has a distinct BodySID", &["GenericStreamBodySidNotDistinct"]),
    part(&["6", "6.1"], Shall, "A Generic Stream partition is its pack immediately followed by one KLV item holding all of the resource", "fill and further items after the pack are reported, index bytes by GenericStreamIndexed; header metadata in the partition is skipped and not reported", &["GenericStreamFillBeforeResource", "GenericStreamMoreThanOneItem"]),
    c(&["6", "6.1"], ShallNot, "No KLV Fill between the Generic Stream partition pack and the resource item", &["GenericStreamFillBeforeResource"]),
    part(&["6", "6.1"], Shall, "The resource item has the Default Generic Stream Data Element key", KEY, &["AncillaryResourceKey"]),
    part(&["6", "6.1"], Shall, "Data Arrangement bit 1 is zero and bits 3 and 2 are one and zero", KEY, &["AncillaryResourceKey"]),
    part(&["6", "6.1"], Shall, "Wrapping Signaling bits 1 to 3 are zero", KEY, &["AncillaryResourceKey"]),
    // 6.1 (2017: 6.2) Repetition: a repeated stream is a new partition
    // with the same BodySID (ST 410 §8).
    c(&["6.1", "6.2"], ShallNot, "Generic Stream repetition is not used", &["GenericStreamBodySidNotDistinct"]),
    // 6.2 (2017: 6.3) Indexing
    c(&["6.2", "6.3"], ShallNot, "Generic Stream data is not indexed with MXF index tables", &["GenericStreamIndexed"]),
    part(&["6.2", "6.3"], Shall, "Generic Stream partitions are listed in the Random Index Pack", "a closed and complete Track File without a Random Index Pack is reported by ST 2067-5, and a partition the Random Index Pack leaves out by ST 377-1 when a PreviousPartition names it; a file that is not closed and complete without one is not", &["ST2067-5/RandomIndexPackMissing", "ST377-1/RandomIndexPackIncomplete"]),
    // 7 (2009) Track File structure
    nc(&["7", ""], Shall, "Timed Text Track Files conform to ST 429-3 with the exceptions listed", ST429_3),
    part(&["7", ""], Shall, "The Timed Text Resource is clip-wrapped, not frame-wrapped", "ST 2067-2's TimedTextNotSingleElement reports more than one essence element; the Essence Element Type of the key (0Bh, clip wrapped) is not compared", &["ST2067-2/TimedTextNotSingleElement"]),
    c(&["7", ""], Shall, "A file with Ancillary Resources has more than three partitions", &["PartitionsTooFew"]),
    na(&["7", ""], Shall, "The essence constraints are those of this document", "says which document sets the essence constraints; nothing in the files to check"),
    // 7.1 Essence encoding
    part(&["7.1", "7.1"], Shall, "The essence container holds the Timed Text Resource, an XML document with all timing and position information", "that the essence element holds a well-formed XML document is checked (ST 2067-2:2013 and IMSC 1); what timing and position information it holds is the document format's", &["ST2067-2/TimedTextDocumentNotWellFormed", "IMSC1/DocumentNotWellFormed"]),
    c(&["7.1", ""], Shall, "A Timed Text Track File holds exactly one Timed Text Resource", &["ST2067-2/TimedTextNotSingleElement"]),
    part(&["7.1", "7.1"], Shall, "The Timed Text Resource is clip-wrapped as one Data Element in one Data Essence Item of a Generic Container", "ST 2067-2's TimedTextNotSingleElement reports more than one essence element; the item type and Essence Element Type of the key are not compared", &["ST2067-2/TimedTextNotSingleElement"]),
    part(&["7.1", "7.1"], Shall, "Every Ancillary Resource the Timed Text Resource references is in the file, each in its own Generic Stream partition", REFERENCES, &["ST2067-2/TimedTextImageResourceMissing", "ST2067-2/TimedTextFontResourceMissing", "AncillaryResourceStreamMismatch"]),
    part(&["7.1", "7.1"], ShallNot, "The file holds no resource the Timed Text Resource does not reference", "a Generic Stream resource without a sub-descriptor is reported; a described resource the document does not reference is not", &["AncillaryResourceStreamMismatch"]),
    // 7.2 Index table
    nc(&["7.2", ""], Shall, "The footer partition holds the index table, as ST 377M defines it and ST 429-3 constrains it", "not checked: which partition holds the index table segment is not looked at, and ST 429-3:2007 is not among the spec texts imferno checks against"),
    part(&["7.2", "7.2"], Shall, "The index table has one entry, pointing at the start of the Data Element holding the Timed Text Resource", INDEX, &["ST2067-2/TimedTextIndexNotSingleEntry"]),
    part(&["7.2", "7.2"], Shall, "The index table is a single Index Table Segment", INDEX, &["ST2067-2/TimedTextIndexNotSingleEntry"]),
    part(&["7.2", "7.2"], Shall, "The segment's Delta Entry Array is empty and its EditUnitByteCount 0", INDEX, &["ST2067-2/TimedTextIndexNotSingleEntry"]),
    // 7.3 Resource constraints
    c(&["7.3", "7.3"], Shall, "The resource is an XML document", &["ST2067-2/TimedTextDocumentNotWellFormed", "IMSC1/DocumentNotWellFormed"]),
    part(&["7.3", ""], Shall, "The resource can be identified by an embedded UUID", "a requirement on the format of the resource; for IMF that is the TimedTextResourceID of ST 2067-2 §5.4.3, which ST 2067-2:2013 requires and checks; under :2016, where it is optional, a document without it is not reported", &["ST2067-2/TimedTextResourceIdMissing"]),
    nc(&["", "7.3"], Should, "The resource can be identified by an embedded UUID", "not checked: a document without an embedded UUID is not reported (ST 2067-2:2020 §5.4.3 makes the TimedTextResourceID optional)"),
    part(&["7.3", ""], Shall, "The resource refers to external resources by UUID", "a requirement on the format of the resource; for IMF documents ST 2067-2 §5.4.5 and §5.4.6 turn image URIs and font names into UUIDs, which ST 2067-2 checks; other references are not looked for", &["ST2067-2/TimedTextImageResourceMissing", "ST2067-2/TimedTextFontResourceMissing"]),
    // 7.4 Header metadata construction
    nc(&["7.4", "7.4"], Shall, "A top-level File Package describes the Timed Text Resource", PACKAGES),
    nc(&["7.4", "7.4"], Shall, "The File Package has one Data Essence Track with a single Data Source Clip", PACKAGES),
    nc(&["7.4", "7.4"], Shall, "One Material Package, with one Data Essence Track whose single Source Clip references the File Package", PACKAGES),
    part(&["7.4", "7.4"], Shall, "With encrypted essence, the header metadata holds a Cryptographic Framework", "the ST 429-6 rules report a missing Cryptographic Framework label or Context when the essence partitions hold encrypted triplets (ST 2067-2:2016 and 2020 only); a file whose only encrypted items are Ancillary Resources is not", &["ST429-6/CryptographicFrameworkLabelMissing", "ST429-6/CryptographicContextMissing"]),
    // 7.5 Essence descriptors
    nc(&["7.5", "7.5"], Shall, "The primary File Package strongly references a TimedText Descriptor that describes the Timed Text Resource", "not checked as a rule of its own: a Track File without a TimedText Descriptor is not taken as a timed text Track File"),
    c(&["7.5", "7.5"], Shall, "The TimedText Descriptor has one TimedTextResource sub-descriptor for each Ancillary Resource", &["AncillaryResourceStreamMismatch"]),
    // 7.6.1 (2009; 2017: 11.5) Header metadata constraints
    nc(&["7.6.1", ""], Shall, "The header metadata conforms to the Header Metadata Constraints of ST 429-3", ST429_3),
    // 8 Encryption
    nc(&["8", "8"], Shall, "An encrypted Timed Text Resource is in an Encrypted Triplet per ST 429-6", "not checked as a rule of its own: encrypted essence shows only as a triplet, whose items the ST 429-6 rules read (ST 2067-2:2016 and 2020)"),
    c(&["8", "8"], Shall, "Encrypted Ancillary Resources use the Timed Text Resource's Cryptographic Context", &["AncillaryResourceContextDiffers"]),
    c(&["8", "8"], ShallNot, "Ancillary Resources are not encrypted unless the Timed Text Resource is", &["AncillaryResourceEncryptedAlone"]),
    nc(&["8", "8"], Shall, "An encrypted Ancillary Resource's Generic Stream Data Element is in an Encrypted Triplet per ST 429-6", "not checked as a rule of its own: an encrypted resource shows only as a triplet; the Source Key and the items of a Generic Stream triplet are not read by the ST 429-6 rules"),
    c(&["8", "8"], Shall, "With a MIC, the Sequence Numbers of encrypted Ancillary Resources count on by one from the Timed Text Resource's", &["AncillaryResourceSequenceNumber"]),
    part(&["8", "8"], Shall, "A file with Encrypted Triplets has a Cryptographic Framework and a single Cryptographic Context", "the ST 429-6 rules report a missing framework or context and triplets that link different contexts (the essence partitions, ST 2067-2:2016 and 2020), and the Generic Stream triplets are compared with the document's; more than one Cryptographic Context set in the header metadata is not reported", &["ST429-6/CryptographicFrameworkLabelMissing", "ST429-6/CryptographicContextMissing", "ST429-6/TripletContextsDiffer", "AncillaryResourceContextDiffers"]),
    // 9 Synchronization
    na(&["9", "9"], Shall, "The definition of the Timed Text Resource specifies its synchronization with other essence", SPECS),
    nc(&["9", ""], ShallNot, "The file holds no synchronization information beyond what valid header metadata needs", "not checked: the header metadata is not searched for synchronization information (timecode tracks, for example)"),
    na(&["9", "11.5"], Shall, "Decoders ignore synchronization metadata in the header", READERS),
    // 11 (2017) Digital cinema Track Files
    nc(&["", "11.1"], Shall, "For digital cinema, the Timed Text mapping is in a Track File as ST 429-3 defines it", D_CINEMA),
    nc(&["", "11.2"], Shall, "A digital cinema Track File holds exactly one Timed Text Resource in a single Data Track", D_CINEMA),
    nc(&["", "11.2"], ShallNot, "A digital cinema Track File has no other File Packages", D_CINEMA),
    nc(&["", "11.2"], Shall, "In a digital cinema Track File the Timed Text Resource is clip-wrapped, not frame-wrapped", D_CINEMA),
    nc(&["", "11.2"], Shall, "A digital cinema Track File with Ancillary Resources has more than three partitions", D_CINEMA),
    nc(&["", "11.2"], Shall, "The essence constraints of a digital cinema Track File are those of this document", D_CINEMA),
    nc(&["", "11.3"], Shall, "For digital cinema, the Generic Container is the one ST 429-3 references", D_CINEMA),
    nc(&["", "11.4"], Shall, "The Timed Text Resource of a digital cinema Track File embeds a UUID that the descriptor's ResourceID repeats", D_CINEMA),
    nc(&["", "11.4"], Shall, "The namespace of the Timed Text Resource of a digital cinema Track File is in the descriptor's NamespaceURI", D_CINEMA),
    nc(&["", "11.5"], Shall, "The header metadata of a digital cinema Track File conforms to the Header Metadata Constraints of ST 429-3", D_CINEMA),
    nc(&["", "11.5"], ShallNot, "A digital cinema Track File holds no synchronization information beyond what valid header metadata needs", D_CINEMA),
    nc(&["", "11.6"], Shall, "The index table segment of a digital cinema Track File is in the footer partition", D_CINEMA),
    // Annex A
    nc(&["A", "A"], Shall, "The local tags of the descriptors, except InstanceID and GenerationUID, are dynamically allocated", TAGS),
    nc(&["A.3", "A.3"], Shall, "The local tag of the Sub Descriptors item is dynamically allocated", TAGS),
];

/// Rules that check what an edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[];
