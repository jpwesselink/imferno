//! Requirements of SMPTE ST 377-1 (MXF File Format), editions 2011,
//! 2011-Am1-Am2 and 2019 (clause per edition, in that order).
//!
//! 2011-Am1-Am2 is the 2011 text as its two amendments change it.
//! Amendment 1:2012 adds the Channel IDs and Mono Source Track IDs of a
//! Source Clip (B.23, B.23.1, B.23.2). Amendment 2:2012 rewrites the
//! Active Format Descriptor (G.2.5), the VBE Byte Count and external
//! essence index rules (11.2.3, 11.5.2.2), the FooterPartition of the
//! header and body partition packs (7.2.2, 7.3.2) and the Application
//! Plug-in scheme documents (9.7.2); adds the index and partition layout
//! flags (Table 26, A.2, A.5, A.5.1), Start Timecode values (9.9), a
//! should on the Picture Essence Coding UL (F.4.1) and the 'v210' Stored
//! Width of 48 (G.2.25); and moves 5.2.3 to 6.5, renumbering 6.5 (Run-In)
//! to 6.6. The 2019 edition takes both amendments in.
//!
//! Who cites which edition:
//!
//! - 2011 with both amendments: ST 2067-2:2013, ST 2067-20:2013,
//!   ST 2065-5:2016 and ST 2067-101:2014;
//! - 2011 without them: ST 2067-2:2016 and :2020, every edition of
//!   ST 2067-3, ST 2067-5:2013 and :2020, ST 2067-21:2020, :2023 and
//!   :2026, ST 2067-50:2018, ST 2067-101:2018, ST 2067-201:2019 and
//!   ST 377-4:2021;
//! - 2019: ST 2067-201:2021 and :2026, ST 2067-202, ST 2067-203 and
//!   ST 2065-5:2023 (ST 2067-204 cites ST 377-1 undated, read as 2019).
//!
//! imferno reads the MXF files of an IMF package: the partition packs, the
//! header metadata of the header partition and, when it has some, of the
//! footer partition, the Random Index Pack and the index table segments
//! ST 2067-5 asks about. What ST 377-1 asks of other files (external
//! essence, Specialized Operational Patterns, descriptive and application
//! metadata, the decoders that read them) is listed and mostly not
//! checked.

use super::ReqStrength::{Shall, ShallNot, Should, ShouldNot};
use super::{c, na, nc, nm, nm_part, part, sum, Entry, Uncounted};
use super::{DEF, ESSENCE, MEANING, PROCESS, READERS, SPECS};

/// Only a few required items have a rule.
const P1_REQ_ITEMS: &str = "only some required items have a rule: the Preface's Content Storage, a Track's Sequence, a Source Package's Descriptor and (on ISXD Track Files only) the File Descriptor's Essence Container; no rule checks every set against the required items of its table";
/// The class a reference names.
const P1_TYPED: &str = "not checked: the class of the set a reference names (or the kind of label a global reference holds) is not compared with what the property's type allows";
/// Whether the writer knew the value.
const P1_UNKNOWN: &str =
    "whether the writer knew the correct value when it wrote the file is not recorded in the file";
/// Byte order of UL and UUID values in AUID and IDAU items.
const P1_SWAP: &str = "not checked: the byte order of UL and UUID values in AUID, IDAU, UL and UUID items is not looked at (a UL stored the wrong way round shows 06.0E.2B.34 in the wrong half)";
/// Header metadata copies are not compared.
const P1_COPIES: &str = "not checked: the header metadata of the header partition and of the footer partition are not compared with each other";
/// Footer presence.
const P1_FOOTER: &str = "checked for Generalized Operational Patterns (ST 2067-5 asks a footer of every IMF Track File and reports it for the other patterns); a Specialized Operational Pattern's own rule on the footer is not looked up";
/// A body partition is known by its pack.
const P1_BODY_PACK: &str = "a partition is known by its pack: a Random Index Pack pair whose offset holds no partition pack is reported (RandomIndexPackOffset); the kind of pack found there is not compared with the partition's place in the file, and a body partition that has no pack and that no Random Index Pack pair points to is read as part of the partition before it";
/// A footer partition is known by its pack.
const P1_FOOTER_PACK: &str = "the footer is recognised by its pack, so a footer without one counts as no footer, which is reported for Generalized Operational Patterns (and by ST 2067-5 for the others)";
/// The IMF one-container rules.
const P1_ONE_CONTAINER: &str = "ST 2067-5 checks that an IMF Track File has one Essence Container Data set and that its essence partitions share one BodySID; the general rule for files with several containers is not checked, and a partition's essence is not read to see which container it belongs to";
/// Mixed partitions.
const P1_MIXED: &str = "ST 2067-5's PartitionMixedContent reports any partition that holds two of header metadata, index table segments and essence, which is stricter than this; not checked when the partitions cannot be found without walking the essence";
/// Local set, pack keys.
const P1_KEYS: &str = "not checked: a set or pack key is matched against the registers, and one not in ST 336 form is not reported as such";
/// KAG on body partitions.
const P1_KAG: &str = "ST 2067-5 checks that the KAGSize of the header and footer partition packs is 1 (no grid); the KAGSize of body partition packs is not checked";
/// Big-endian values.
const P1_ENDIAN: &str = "not checked as a rule: values are read as big-endian, so a value written the other way round is noticed only when it makes another check fail";
/// Rewriting a 2004 file.
const P1_REWRITE: &str = "whether the file was rewritten from a 2004 file, and whether the writer was certain the result conforms, is not recorded in the file";

/// Partitions are found through the Random Index Pack, else back from the
/// footer along PreviousPartition.
const P2_FOUND: &str = "checked on the partition packs imferno finds, through the Random Index Pack or else back from the footer along PreviousPartition; when neither works (no Random Index Pack and no footer found) nothing is checked, and a partition that neither names is not seen";
/// Header metadata rules read the header and footer copies only.
const P2_HM_COPIES: &str = "checked on the header metadata of the header partition and of the footer partition; header metadata repeated in body partitions is not read";
/// The Primer Pack rules read the header and footer copies.
const P2_PRIMER: &str = "checked on the Primer Pack and the sets with 2-byte local tags and lengths of the header metadata of the header partition and of the footer partition; header metadata repeated in body partitions is not read";
/// ST 2067-5 header metadata rules read one copy.
const P2_ONE_COPY: &str = "checked by an IMF rule (ST 2067-5) on the one copy of the header metadata imferno reads (the footer's when there is one, else the header's), with IMF's stricter count; other copies are not read";
/// One essence track makes a rule on several essence tracks hold.
const P2_ONE_TRACK: &str = "IMF Track Files are checked to have one essence track in the top-level File Package (ST 2067-5 EssenceTrackNotSingle), which makes this hold; the values of several essence tracks are not compared with each other";
/// KLV walk.
const P2_KLV: &str = "the KLV items of each partition are walked: an item that runs past the next partition is reported (KlvLengthOverrun), and so are bytes that are no KLV item (KlvNotContiguous); partitions imferno does not find are not walked";
/// OP1a check.
const P2_OP1A: &str = "checked against OP1a, which IMF requires (ST 2067-2): the Operational Pattern of the header partition pack and of every other partition pack found (through the Random Index Pack, else back from the footer) is reported when it is not OP1a, and a body or footer partition pack that names another OP1a UL than the header partition pack (other qualifier, registry designator or reserved byte) is PartitionOperationalPatternMismatch; whether the file really is of the simplest pattern it meets is not read from its contents, as IMF fixes OP1a";

/// Application metadata plug-ins are not read.
const P3_AM: &str = "not checked: imferno does not read Application Metadata Plug-In or Application Referenced Objects";
/// Descriptive metadata plug-ins are not read.
const P3_DM: &str = "not checked: imferno reads DM Segments only for their Duration on Static Tracks and their DM Framework's scheme (ST 2067-5 §5.4.1); the DM plug-in structure and its links are not checked";
/// External essence is not followed.
const P3_EXTERNAL: &str =
    "not checked: imferno does not follow Locators to essence outside the file";
/// Keys of a structure the registers do not know.
const P3_KEYS: &str = "not checked: sets are matched to the SMPTE registers by their key; a set whose key has another structure is read as unknown (dark) metadata and not reported";
/// Abstract classes.
const P3_ABSTRACT: &str = "not checked: a set carrying the key of the abstract class is read as unknown metadata and not reported";
/// The index layout flags of Amendment 2.
const P3_FLAGS: &str = "not checked: the value is not compared with the layout of the partitions and index table segments";

/// Index table segment items not read for this.
const P4_INDEX: &str = "not checked: index table segments are read only for the ST 2067-5 checks (which edit units they index, in which partitions, at which edit rate), not against this";
/// ST 2067-5's IndexTablesIncomplete, which needs the partitions.
const P4_INDEX_FOUND: &str = "ST 2067-5 asks every IMF Track File for complete index tables and reports essence without any index table segment (IndexTablesIncomplete); that check reads the partitions imferno finds, through the Random Index Pack or else back from the footer along PreviousPartition, and when neither works (no Random Index Pack and no footer found) nothing is reported";
/// External essence.
const P4_EXTERNAL: &str = "not checked: imferno does not follow references to essence outside the file (Locators, index tables of external essence); IMF Track Files carry their essence inside";
/// Abstract classes.
const P4_ABSTRACT: &str = "not checked: a set with the key of an abstract class is not reported";
/// The header metadata copy the structural checks read.
const P4_COPY: &str = "checked on the header metadata imferno reads (the footer partition's copy when it has one, else the header partition's); the other copies (the header partition's beside a footer copy, any in body partitions) are not checked";
/// Descriptive metadata tracks.
const P4_DM: &str =
    "not checked: the components of descriptive metadata tracks are not checked against this";
/// Network Locator strings.
const P4_URL: &str = "not checked: the string of a Network Locator is not parsed (ST 2067-5's LocatorPresent only reports, as a should, that an IMF Track File has a locator)";

/// A picture descriptor item against the picture essence.
const P5_PICTURE: &str = "not checked: the picture descriptor items are not compared with the picture essence, which imferno does not decode";
/// A layout constraint of an uncompressed Picture Essence Coding.
const P5_UNCOMPRESSED: &str = "not checked: Stored Width (and Height) is not compared with the uncompressed Picture Essence Coding UL that sets the multiple";
/// The source signal or display the essence was made for.
const P5_SOURCE: &str =
    "says what the source signal or the intended display was; the files do not record that";
/// The AFD byte of the descriptor.
const P5_AFD: &str = "not checked: the Active Format Descriptor item is not read";
/// PixelLayout of RGBA descriptors.
const P5_PIXEL_LAYOUT: &str = "checked only on App #5 (ST 2067-50) Image Track Files, whose PixelLayout has to be one of two exact ACES layouts; the PixelLayout of other RGBA descriptors is not read";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4.1 Acronyms and Terms
    na(&["4.1", "4.1", "4.1"], Should, "Writers make every effort to record correct values when creating a file", PROCESS),
    nm(&["4.1", "4.1", "4.1"], Shall, "A Best Effort item whose correct value cannot be found holds its distinguished value", P1_UNKNOWN),
    na(&["4.1", "4.1", "4.1"], Shall, "Classes not defined as abstract are concrete", DEF),
    na(&["4.1", "4.1", "4.1"], Should, "Applications use an optional item's default value when the item is left out", READERS),
    nm(&["4.1", "4.1", "4.1"], Shall, "Encoders write the distinguished value when they do not know the correct value", P1_UNKNOWN),
    na(&["4.1", "4.1", "4.1"], Shall, "Decoders read a distinguished value in a Best Effort item as no information", READERS),
    na(&["4.1", "4.1", "4.1"], Shall, "A positive Origin means the Event Track starts before the package's zero point", DEF),
    na(&["4.1", "4.1", "4.1"], Shall, "A negative Origin means the Event Track starts after the package's zero point", DEF),
    na(&["4.1", "4.1", "4.1"], Shall, "The scope of an Instance UID is one instance of header metadata", DEF),
    na(&["4.1", "4.1", "4.1"], Shall, "A positive Origin means the Timeline Track starts before the package's zero point", DEF),
    na(&["4.1", "4.1", "4.1"], Shall, "A negative Origin means the Timeline Track starts after the package's zero point", DEF),
    nc(&["4.1", "4.1", "4.1"], Shall, "Physical Packages are used only as lower-level Source Packages", "not checked: no rule reports a Physical Package that the Material Package references as a top-level package"),
    nc(&["4.1", "4.1", "4.1"], Shall, "Every Sequence is strongly referenced from a Track", "not checked: no rule reports a Sequence set that no Track references"),
    nc(&["4.1", "4.1", "4.1"], Shall, "Every Source Clip is strongly referenced by a Sequence", "not checked: no rule reports a Source Clip set that no Sequence references"),
    nc(&["4.1", "4.1", "4.1"], Shall, "In a Generalized Operational Pattern every top-level Source Package is a File Package", "not checked: whether the Source Packages the Material Package references are File Packages (by their descriptor) is not checked"),
    na(&["4.1", "4.1", "4.1"], Shall, "A weak reference is either global or in-file", DEF),
    part(&["4.1", "4.1", "4.1"], Shall, "The target of every strong reference is in the same file", "checked on the header metadata of the header partition and of the footer partition; header metadata repeated in body partitions is not read, and sets of classes the registers do not know are not read for their references", &["StrongReferenceTargetMissing"]),
    part(&["4.1", "4.1", "4.1"], Shall, "A strong reference is one-to-one: no set is the target of two", "checked on the header metadata of the header partition and of the footer partition, each copy on its own; header metadata repeated in body partitions is not read, and sets of classes the registers do not know are not read for their references", &["StrongReferenceTargetShared"]),
    nc(&["4.1", "4.1", "4.1"], Shall, "Strong references are typed", P1_TYPED),
    part(&["4.1", "4.1", "4.1"], Shall, "In-file weak references are typed", "checked for the Preface's Primary Package, the one property ST 377-1 types as an In-file WeakRef (Package): the set it names is a Material or Source Package; in-file weak references of other specifications are not read", &["InFileWeakReferenceTargetType"]),
    part(&["4.1", "4.1", "4.1"], Shall, "The target of every in-file weak reference is in the same file", "checked for the Preface's Primary Package, the one property ST 377-1 types as an In-file WeakRef, on the header and footer copies of the header metadata; in-file weak references of other specifications are not read", &["InFileWeakReferenceTargetMissing"]),
    nc(&["4.1", "4.1", "4.1"], Shall, "All in-file weak reference targets of one type are gathered by strong reference in one property of one object", "not checked: where the targets of weak references are held in the file is not checked"),
    nc(&["4.1", "4.1", "4.1"], Shall, "Global weak references are typed", P1_TYPED),
    nc(&["4.1", "4.1", "4.1"], Shall, "Firm references are typed", P1_TYPED),
    nc(&["4.1", "4.1", "4.1"], Shall, "Firm reference targets of one type that are in the file are gathered by strong reference in one property of one class", "not checked: where the targets of firm references (packages) are held in the file is not checked"),
    // 4.2 Simple Data Types
    nc(&["4.2", "4.2", "4.2"], Shall, "An AUID holds a UL or a UUID", "not checked: AUID values are not checked to be a UL or a UUID"),
    nc(&["4.2", "4.2", "4.2"], Shall, "An AUID holding a UUID stores it with its two 8-byte halves swapped", P1_SWAP),
    na(&["4.2", "4.2", "4.2"], Shall, "Boolean byte 00h means false", DEF),
    na(&["4.2", "4.2", "4.2"], Shall, "Every other Boolean byte value means true", DEF),
    nc(&["4.2", "4.2", "4.2"], Shall, "Encoders write Booleans as 00h or 01h only", "not checked: Boolean items are not checked to hold 00h or 01h"),
    na(&["4.2", "4.2", "4.2"], Shall, "Decoders read any Boolean byte from 00h to FFh", READERS),
    nc(&["4.2", "4.2", "4.2"], Shall, "An IDAU holds a UUID or a UL", "not checked: IDAU values are not checked to be a UL or a UUID"),
    nc(&["4.2", "4.2", "4.2"], Shall, "An IDAU holding a UL has its upper and lower 8 bytes exchanged", P1_SWAP),
    nc(&["4.2", "4.2", "4.2"], Shall, "An IDAU holding a UL stores its top and bottom halves swapped (as the type table repeats)", P1_SWAP),
    nc(&["4.2", "4.2", "4.2"], ShallNot, "Negative Length values are kept for distinguished values, never a real length", "not checked: no rule reports a Length or Position item holding a negative value other than a distinguished one"),
    part(&["4.2", "4.2", "4.2"], Shall, "A Package ID is a 32-byte basic UMID", "the Package UID, Source Package ID and Linked Package UID items of the header metadata of the header and footer partitions are checked to be 32 bytes; that the 32 bytes are a basic UMID (its SMPTE label and length byte) is not checked", &["ItemLengthMismatch"]),
    // 4.2.1 Storage order of UL and UUID values
    nc(&["4.2.1", "4.2.1", "4.2.1"], Shall, "UL items hold only ULs, UUID items only UUIDs", "not checked: UL items are not checked to hold a UL (06.0E.2B.34 first), nor UUID items a UUID"),
    nc(&["4.2.1", "4.2.1", "4.2.1"], Shall, "Encoders store a UL in a UL, AUID or IDAU item in the order of Table 1", P1_SWAP),
    nc(&["4.2.1", "4.2.1", "4.2.1"], Shall, "Encoders store a UUID in a UUID, AUID or IDAU item in the order of Table 2", P1_SWAP),
    // 4.3 Compound Data Types
    part(&["4.3", "4.3", "4.3"], ShallNot, "Encoders put no element twice in a batch", "a repeated label in the EssenceContainers batches of the partition packs and the Preface is reported by ST 2067-5's one-label rule; other batches are not checked for repeats", &["ST2067-5/EssenceContainerLabelNotSingle"]),
    na(&["4.3", "4.3", "4.3"], Should, "Decoders cope with batches that repeat an element", READERS),
    nc(&["4.3", "4.3", "4.3"], Shall, "A string shorter than its allocated space ends with a zero value", "not checked: fixed-length string items are not checked for the terminating zero"),
    nm(&["4.3", "4.3", "4.3"], Should, "The all-zero 'unknown' Timestamp is used only when unavoidable", "an all-zero Timestamp is visible, but whether the writer could have given the time is not recorded in the file"),
    nm(&["4.3", "4.3", "4.3"], Shall, "Timestamps are in UTC", "a Timestamp carries no time zone, so whether it was given in UTC cannot be seen"),
    na(&["4.3", "4.3", "4.3"], Shall, "The tool defines the use of the first four ProductVersion numbers", DEF),
    nc(&["4.3", "4.3", "4.3"], Shall, "The ProductVersion Release number is one of the values 0 to 5", "not checked: the Release number of ProductVersion items is not looked at"),
    // 4.4 Guide to the Use of KLV Pack and KLV Set Definition Tables
    na(&["4.4", "4.4", "4.4"], Shall, "The Req? column says what encoders write and what decoders do with each item", DEF),
    na(&["4.4", "4.4", "4.4"], Should, "Applications use an omitted optional item's default value", READERS),
    part(&["4.4", "4.4", "4.4"], Shall, "Table 3: encoders write Req, E/Req and Best Effort items; decoders read Req and D/Req items", P1_REQ_ITEMS, &["ContentStorageMissing", "TrackSequenceMissing", "SourcePackageDescriptorMissing", "FileDescriptorEssenceContainerMissing", "StructuralComponentDurationMissing"]),
    nm(&["4.4", "4.4", "4.4"], ShallNot, "Opt and D/Req items are left out when the writer does not know their correct value", P1_UNKNOWN),
    part(&["4.4", "4.4", "4.4"], Shall, "Best Effort items are always written", "only the Duration of Structural Components on Timeline Tracks has a rule; other Best Effort items (Stored Width, Frame Layout and so on) are not checked to be present", &["StructuralComponentDurationMissing"]),
    part(&["4.4", "4.4", "4.4"], Shall, "Required items are always written", P1_REQ_ITEMS, &["ContentStorageMissing", "TrackSequenceMissing", "SourcePackageDescriptorMissing", "FileDescriptorEssenceContainerMissing"]),
    // 5.2.3 Rewriting 2004 files (2011); 6.5 after Amendment 2 and in 2019
    nm(&["5.2.3", "6.5", "6.5"], Shall, "Encoders rewriting a 2004 file keep its 2004 version numbers unless sure it conforms to this edition", P1_REWRITE),
    nm(&["5.2.3", "6.5", "6.5"], Should, "Encoders sure a rewritten file conforms set the version numbers of every partition to this edition's", P1_REWRITE),
    // 6.1 General
    part(&["6.1", "6.1", "6.1"], Shall, "An MXF file is a File Header, a File Body and a File Footer", "the File Header and, for Generalized Operational Patterns, the presence of the footer are checked (6.1.1, 6.2.7); the File Body is not checked as a whole", &["NotMxf", "MissingHeaderMetadata", "FooterPartitionMissing"]),
    // 6.1.1 File Header
    c(&["6.1.1", "6.1.1", "6.1.1"], Shall, "Every MXF file starts with a File Header", &["NotMxf", "NonHeaderFirstPartition"]),
    c(&["6.1.1", "6.1.1", "6.1.1"], Shall, "The File Header holds a Header Partition Pack and header metadata", &["NonHeaderFirstPartition", "MissingHeaderMetadata"]),
    // 6.1.2 File Body
    na(&["6.1.2", "6.1.2", "6.1.2"], Shall, "The File Body holds zero or more Essence Containers", DEF),
    part(&["6.1.2", "6.1.2", "6.1.2"], Shall, "Several Essence Containers in one file are multiplexed by partitions", P1_ONE_CONTAINER, &["ST2067-5/InterleavedEssenceContainers", "ST2067-5/EssenceContainerDataNotSingle"]),
    na(&["6.1.2", "6.1.2", "6.1.2"], Shall, "Each kind of essence element has an essence container specification saying how it is KLV coded", SPECS),
    na(&["6.1.2", "6.1.2", "6.1.2"], Shall, "An essence container specification names the descriptors its essence needs", SPECS),
    // 6.1.3 File Footer
    part(&["6.1.3", "6.1.3", "6.1.3"], Shall, "The File Footer is at the end of the file", "a footer partition pack followed by another partition pack is reported, on the partitions found through the Random Index Pack or back from the footer along PreviousPartition; items after the footer partition that are not partition packs are not looked for", &["FooterPartitionNotLast"]),
    part(&["6.1.3", "6.1.3", "6.1.3"], Shall, "The File Footer includes a Footer Partition Pack", "the footer is recognised by its Footer Partition Pack, so a file without one has no footer, which is reported for Generalized Operational Patterns (and by ST 2067-5 for the others)", &["FooterPartitionMissing", "ST2067-5/FooterPartitionMissing"]),
    part(&["6.1.3", "6.1.3", "6.1.3"], Shall, "A File Footer is present unless a Specialized Operational Pattern makes it absent or optional", P1_FOOTER, &["FooterPartitionMissing", "ST2067-5/FooterPartitionMissing"]),
    nc(&["6.1.3", "6.1.3", "6.1.3"], Shall, "Without a footer, other means mark the file closed and complete", "not checked: imferno knows no Specialized Operational Pattern's means of marking a file without a footer closed and complete"),
    na(&["6.1.3", "6.1.3", "6.1.3"], Shall, "The Specialized Operational Pattern defines those means", SPECS),
    // 6.2 Partitions
    part(&["6.2", "6.2", "6.2"], Shall, "An MXF file is divided into partitions", "the partitions are found through the Random Index Pack or the PreviousPartition chain and their offsets checked (7.1); a file whose items do not form partitions is reported only where another partition rule fails", &["ThisPartitionOffset", "KlvLengthOverrun"]),
    part(&["6.2", "6.2", "6.2"], Shall, "The partitions start with one header partition", "the first partition is checked to be a header partition, and the partitions found through the Random Index Pack or back from the footer along PreviousPartition are checked for a second header partition pack; a partition neither names is not seen", &["NonHeaderFirstPartition", "HeaderPartitionNotSingle"]),
    part(&["6.2", "6.2", "6.2"], Shall, "Body (and other) partitions are followed by the footer partition", "checked for Generalized Operational Patterns (ST 2067-5 asks a footer of every IMF Track File and reports it for the other patterns), and a footer partition followed by another partition pack is reported; a Specialized Operational Pattern's own rule on the footer is not looked up", &["FooterPartitionMissing", "ST2067-5/FooterPartitionMissing", "FooterPartitionNotLast"]),
    // 6.2.1 Partition rules
    part(&["6.2.1", "6.2.1", "6.2.1"], Shall, "Each Essence Container has a non-zero BodySID", "ST 2067-5 checks the BodySID of every Essence Container Data set to be present and not 0, and essence after a partition pack whose BodySID is 0 is reported; partitions that neither the Random Index Pack nor the PreviousPartition chain names are not seen", &["ST2067-5/EssenceContainerDataStreamIds", "EssenceWithoutBodySid"]),
    part(&["6.2.1", "6.2.1", "6.2.1"], Shall, "A BodySID is unique within the file", P1_ONE_CONTAINER, &["ST2067-5/EssenceContainerDataNotSingle", "ST2067-5/InterleavedEssenceContainers"]),
    part(&["6.2.1", "6.2.1", "6.2.1"], Shall, "A header or body partition holds data of one Essence Container only", P1_ONE_CONTAINER, &["ST2067-5/InterleavedEssenceContainers"]),
    part(&["6.2.1", "6.2.1", "6.2.1"], ShallNot, "The footer partition holds no essence container data", "ST 2067-5's PartitionMixedContent reports a footer that holds header metadata or index table segments together with essence, but counts essence only in a partition whose BodySID is not 0: a footer with BodySID 0 (as §7.4.2 asks) that holds essence anyway, and a footer that holds only essence, are not reported", &["ST2067-5/PartitionMixedContent"]),
    nc(&["6.2.1", "6.2.1", "6.2.1"], Shall, "All partitions of one Essence Container carry the same BodySID", "not checked: which container a partition's essence belongs to is not read from the essence, so a container split over two BodySIDs is not seen (in an IMF Track File it is reported as two containers)"),
    nc(&["6.2.1", "6.2.1", "6.2.1"], Shall, "Segmenting an Essence Container into partitions keeps the order of its data", ESSENCE),
    part(&["6.2.1", "6.2.1", "6.2.1"], Shall, "Each index table has a non-zero IndexSID", "ST 2067-5 checks the IndexSID of every Essence Container Data set to be present and not 0, and the IndexSID of each index table segment is compared with the sets' (so a segment with IndexSID 0 is reported when every set gives a BodySID and another IndexSID); partitions not found are not seen", &["ST2067-5/EssenceContainerDataStreamIds", "EssenceContainerDataIndexSidMismatch"]),
    nc(&["6.2.1", "6.2.1", "6.2.1"], Shall, "An IndexSID is unique within the file", "not checked: IndexSIDs of different index tables are not compared"),
    na(&["6.2.1", "6.2.1", "6.2.1"], Shall, "Decoders accept files that use one non-zero value as both IndexSID and BodySID", READERS),
    na(&["6.2.1", "6.2.1", "6.2.1"], Shall, "An index table is made of one or more index table segments", DEF),
    na(&["6.2.1", "6.2.1", "6.2.1"], Shall, "All segments of one index table carry its IndexSID", DEF),
    part(&["6.2.1", "6.2.1", "6.2.1"], Shall, "All index table segments in one partition carry the same IndexSID", "every segment of a partition is compared with the IndexSID of its partition pack, which makes them equal; checked on the partitions found through the Random Index Pack or back from the footer along PreviousPartition, segments without an IndexSID item reported on their own", &["PartitionIndexSidMismatch", "IndexSegmentStreamIdMissing"]),
    nc(&["6.2.1", "6.2.1", "6.2.1"], Shall, "Index table segments in a partition keep the order of the unsegmented index table", "not checked: the order of index table segments within a partition is not checked"),
    part(&["6.2.1", "6.2.1", "6.2.1"], Shall, "The Essence Container Data set links an IndexSID to a BodySID", "the (IndexSID, BodySID) of each index table segment is compared with the pairs the Essence Container Data sets give, when every set gives a BodySID and another IndexSID and the essence partitions carry one BodySID (ST 2067-5 reports the other cases)", &["EssenceContainerDataIndexSidMismatch"]),
    part(&["6.2.1", "6.2.1", "6.2.1"], Shall, "Index table segments sharing a partition with essence index that essence's BodySID", P1_MIXED, &["ST2067-5/PartitionMixedContent"]),
    part(&["6.2.1", "6.2.1", "6.2.1"], Should, "Otherwise index table segments and essence are in separate partitions", P1_MIXED, &["ST2067-5/PartitionMixedContent"]),
    na(&["6.2.1", "6.2.1", "6.2.1"], Shall, "A partition pack marks the start of every partition", DEF),
    na(&["6.2.1", "6.2.1", "6.2.1"], Shall, "Every partition is a header, body or footer partition by its place in the file", DEF),
    c(&["6.2.1", "6.2.1", "6.2.1"], Shall, "The header partition is the first partition of the file", &["NonHeaderFirstPartition"]),
    c(&["6.2.1", "6.2.1", "6.2.1"], Shall, "The header partition starts with a header partition pack", &["NotMxf", "NonHeaderFirstPartition"]),
    c(&["6.2.1", "6.2.1", "6.2.1"], Shall, "Header metadata follows the header partition pack", &["MissingHeaderMetadata", "PrimerPackNotFirst"]),
    c(&["6.2.1", "6.2.1", "6.2.1"], ShallNot, "Files of a Generalized Operational Pattern have no Run-In", &["RunInPresent"]),
    part(&["6.2.1", "6.2.1", "6.2.1"], Shall, "Each body partition starts with a body partition pack", P1_BODY_PACK, &["RandomIndexPackOffset"]),
    nc(&["6.2.1", "6.2.1", "6.2.1"], Shall, "A partition of a type another MXF standard defines starts with that standard's partition pack", "not checked: a partition is recognised by its pack key, and whether a partition of another type (Generic Stream, ST 410) starts with the pack its standard defines is not checked"),
    nc(&["6.2.1", "6.2.1", "6.2.1"], Shall, "Partitions of a type another MXF standard defines follow that standard", "not checked: Generic Stream (ST 410) and other partition types are recognised but their contents are not checked"),
    part(&["6.2.1", "6.2.1", "6.2.1"], Shall, "The footer partition, when present, is at the end of the file", "a footer partition pack followed by another partition pack is reported, on the partitions found through the Random Index Pack or back from the footer; items after the footer partition that are not partition packs are not looked for", &["FooterPartitionNotLast"]),
    part(&["6.2.1", "6.2.1", "6.2.1"], Shall, "The footer partition starts with a footer partition pack", P1_FOOTER_PACK, &["FooterPartitionMissing", "ST2067-5/FooterPartitionMissing"]),
    // 6.2.3 Partition status
    na(&["6.2.3", "6.2.3", "6.2.3"], Shall, "An Open partition is one whose required header metadata values are not final", DEF),
    na(&["6.2.3", "6.2.3", "6.2.3"], Shall, "A Closed partition is one whose partition pack values are final and correct", DEF),
    part(&["6.2.3", "6.2.3", "6.2.3"], Shall, "In a Closed partition with header metadata all required items are present and correct", P1_REQ_ITEMS, &["ContentStorageMissing", "TrackSequenceMissing", "SourcePackageDescriptorMissing", "FileDescriptorEssenceContainerMissing"]),
    nc(&["6.2.3", "6.2.3", "6.2.3"], Shall, "The header metadata of all Closed partitions carries the same information", P1_COPIES),
    nc(&["6.2.3", "6.2.3", "6.2.3"], Shall, "Every set of one Closed copy of the header metadata is in the other", P1_COPIES),
    nc(&["6.2.3", "6.2.3", "6.2.3"], Shall, "Every item of a set in one Closed copy is in the matching set of the other", P1_COPIES),
    nc(&["6.2.3", "6.2.3", "6.2.3"], Shall, "Item values match between Closed copies, apart from Instance UIDs and strong references", P1_COPIES),
    nc(&["6.2.3", "6.2.3", "6.2.3"], Shall, "Strong references in Closed copies name matching target sets", P1_COPIES),
    na(&["6.2.3", "6.2.3", "6.2.3"], Shall, "An Incomplete partition is one with header metadata in which some Best Effort item is unknown", DEF),
    na(&["6.2.3", "6.2.3", "6.2.3"], Shall, "An Incomplete partition has header metadata", DEF),
    na(&["6.2.3", "6.2.3", "6.2.3"], Shall, "In an Incomplete partition some Best Effort item holds its distinguished value", DEF),
    na(&["6.2.3", "6.2.3", "6.2.3"], Shall, "A Complete partition has no header metadata or only known Best Effort values", DEF),
    // 6.2.4 Open and Closed files
    na(&["6.2.4", "6.2.4", "6.2.4"], Shall, "A Closed file has a Closed header partition or a Closed footer partition with header metadata", DEF),
    nm_part(&["6.2.4", "6.2.4", "6.2.4"], Shall, "Files are Closed except while being created or received", "an Open file is reported (as a warning); whether it is still being created or received is not in the file", &["HeaderPartitionOpen", "ST2067-5/NotClosedComplete"]),
    na(&["6.2.4", "6.2.4", "6.2.4"], Shall, "A file without such a Closed partition is an Open file", DEF),
    na(&["6.2.4", "6.2.4", "6.2.4"], ShallNot, "Decoders need not decode Open files", READERS),
    // 6.2.5 Header Partition
    c(&["6.2.5", "6.2.5", "6.2.5"], Shall, "The header partition is the first partition", &["NonHeaderFirstPartition"]),
    part(&["6.2.5", "6.2.5", "6.2.5"], Shall, "A file has one header partition only", P2_FOUND, &["HeaderPartitionNotSingle"]),
    // 6.2.6 Body Partitions
    na(&["6.2.6", "6.2.6", "6.2.6"], Shall, "A file has zero or more body partitions", DEF),
    part(&["6.2.6", "6.2.6", "6.2.6"], Shall, "Essence in body partitions starts and ends on edit unit boundaries", "checked for frame-wrapped essence with Index Entries: the BodyOffset of each essence partition has to be the Stream Offset of an indexed edit unit; constant bit rate and clip-wrapped essence are not checked", &["BodyPartitionNotOnEditUnit"]),
    // 6.2.7 Footer Partition
    part(&["6.2.7", "6.2.7", "6.2.7"], Shall, "The footer partition, when present, is the last partition", P2_FOUND, &["FooterPartitionNotLast"]),
    part(&["6.2.7", "6.2.7", "6.2.7"], Shall, "A file has at most one footer partition", "a second footer partition makes the first one not the last partition, which is reported; checked on the partitions found through the Random Index Pack or back from the footer along PreviousPartition", &["FooterPartitionNotLast"]),
    part(&["6.2.7", "6.2.7", "6.2.7"], Shall, "The footer partition is Closed", "checked on the footer partition pack found (through the Random Index Pack, else back from the footer along PreviousPartition): an Open footer without header metadata is PartitionPackKeyInvalid (Table 8 lists the Closed values only), one with header metadata ST 2067-5 FooterNotClosedComplete; a footer partition imferno does not find is not checked", &["PartitionPackKeyInvalid", "ST2067-5/FooterNotClosedComplete", "ST2067-5/NotClosedComplete"]),
    nc(&["6.2.7", "6.2.7", "6.2.7"], Shall, "The footer partition is marked Complete or Incomplete as 6.2.3 defines", "not checked: whether a partition marked Complete holds no unknown Best Effort value is not checked"),
    part(&["6.2.7", "6.2.7", "6.2.7"], Shall, "A footer partition is present unless a Specialized Operational Pattern makes it absent or optional", P1_FOOTER, &["FooterPartitionMissing", "ST2067-5/FooterPartitionMissing"]),
    nc(&["6.2.7", "6.2.7", "6.2.7"], Shall, "Without a footer, other means mark the file closed and complete", "not checked: imferno knows no Specialized Operational Pattern's means of marking a file without a footer closed and complete"),
    na(&["6.2.7", "6.2.7", "6.2.7"], Shall, "The Specialized Operational Pattern defines those means", SPECS),
    part(&["6.2.7", "", ""], Shall, "Every Closed partition pack gives the footer's offset in a non-zero FooterPartition", "checked when the last partition found is the only footer partition, together with 7.2.2 and 7.3.2 of this text, which ask the same of Closed header and body partition packs; Generic Stream partitions are not checked", &["FooterPartitionOffset"]),
    part(&["", "6.2.7", "6.2.7"], Shall, "Every Closed partition pack gives the footer's offset in a non-zero FooterPartition", "checked when the last partition found is the only footer partition; a Closed header or body partition pack giving 0 is reported as a warning, as 7.2.2 and 7.3.2 of this text allow 0; Generic Stream partitions are not checked", &["ClosedPartitionFooterPartitionZero", "FooterPartitionOffset"]),
    // 6.3.1 KLV coding
    part(&["6.3.1", "6.3.1", "6.3.1"], Shall, "An MXF file is a contiguous sequence of KLV packets", "the KLV items of each partition found (through the Random Index Pack, else back from the footer along PreviousPartition) are walked by their lengths; partitions imferno does not find are not walked, and nothing is walked when scans of the essence are off: an item whose length runs past the next partition or the end of the file is reported, and so are bytes that do not start with an SMPTE key or are too few for an item (where the walk stops)", &["KlvLengthOverrun", "KlvNotContiguous"]),
    part(&["6.3.1", "6.3.1", "6.3.1"], Shall, "Everything but the Run-In is KLV coded, with no gaps", "the KLV items of each partition found (through the Random Index Pack, else back from the footer along PreviousPartition) are walked by their lengths; partitions imferno does not find are not walked, and nothing is walked when scans of the essence are off: bytes that do not start with an SMPTE key or are too few for an item are reported (the walk of the partition stops there), and so is an item whose length runs past the next partition", &["KlvLengthOverrun", "KlvNotContiguous"]),
    na(&["6.3.1", "6.3.1", "6.3.1"], Shall, "Essence container specifications define the KLV coding of their essence", SPECS),
    // 6.3.2 Decoders
    na(&["6.3.2", "6.3.2", "6.3.2"], Shall, "Decoders parse any KLV packet and skip those they do not recognise", READERS),
    na(&["6.3.2", "6.3.2", "6.3.2"], Shall, "Decoders follow the KLV syntax whether or not they know the key", READERS),
    na(&["6.3.2", "6.3.2", "6.3.2"], Shall, "Decoders skip a value they cannot interpret by its length", READERS),
    // 6.3.3 KLV Fill
    part(&["6.3.3", "6.3.3", "6.3.3"], ShouldNot, "KLV Fill items are not placed next to each other", "the KLV items of each partition found (through the Random Index Pack, else back from the footer along PreviousPartition) are walked by their lengths; partitions imferno does not find are not walked, and nothing is walked when scans of the essence are off: a KLV Fill item right after another is reported", &["KlvFillAdjacent"]),
    part(&["6.3.3", "6.3.3", "6.3.3"], Should, "Contiguous KLV Fill items are merged into one", "the KLV items of each partition found (through the Random Index Pack, else back from the footer along PreviousPartition) are walked by their lengths; partitions imferno does not find are not walked, and nothing is walked when scans of the essence are off: a KLV Fill item right after another is reported", &["KlvFillAdjacent"]),
    na(&["6.3.3", "6.3.3", "6.3.3"], Shall, "The value of a KLV Fill item has no meaning", DEF),
    nc(&["6.3.3", "6.3.3", "6.3.3"], Should, "The value of a KLV Fill item is zero bytes by default", "not checked: the bytes of Fill items are not read"),
    na(&["6.3.3", "6.3.3", "6.3.3"], Shall, "Decoders ignore the version byte of the KLV Fill key", READERS),
    // 6.3.4 BER lengths
    part(&["6.3.4", "6.3.4", "6.3.4"], ShallNot, "Encoders use no long-form BER length of more than 9 bytes", "the KLV items of each partition found (through the Random Index Pack, else back from the footer along PreviousPartition) are walked by their lengths; partitions imferno does not find are not walked, and nothing is walked when scans of the essence are off: a length field whose first byte is 89h or more is reported (the walk of the partition stops there, so items after it are not looked at)", &["KlvLengthForm"]),
    part(&["6.3.4", "6.3.4", "6.3.4"], ShallNot, "The BER length 80h (unspecified length) is not used", "the KLV items of each partition found (through the Random Index Pack, else back from the footer along PreviousPartition) are walked by their lengths; partitions imferno does not find are not walked, and nothing is walked when scans of the essence are off: a length field 80h is reported (the walk of the partition stops there, so items after it are not looked at)", &["KlvLengthForm"]),
    na(&["6.3.4", "6.3.4", "6.3.4"], Shall, "Decoders comply with ST 336", READERS),
    na(&["6.3.4", "6.3.4", "6.3.4"], Shall, "Decoders read short-form and long-form BER lengths", READERS),
    na(&["6.3.4", "6.3.4", "6.3.4"], ShallNot, "Decoders do not assume a fixed size of length fields", READERS),
    // 6.3.5 Local sets
    nc(&["6.3.5", "6.3.5", "6.3.5"], Shall, "Encoders use ST 336 local set keys for local sets", P1_KEYS),
    na(&["6.3.5", "6.3.5", "6.3.5"], Shall, "Decoders decode the local set syntax MXF uses", READERS),
    na(&["6.3.5", "6.3.5", "6.3.5"], Should, "Decoders decode every ST 336 local set coding", READERS),
    // 6.3.6 Variable-length packs
    nc(&["6.3.6", "6.3.6", "6.3.6"], Shall, "Encoders use ST 336 variable-length pack keys for variable-length packs", P1_KEYS),
    na(&["6.3.6", "6.3.6", "6.3.6"], Shall, "Decoders decode the variable-length pack syntax MXF uses", READERS),
    na(&["6.3.6", "6.3.6", "6.3.6"], Should, "Decoders decode every ST 336 variable-length pack coding", READERS),
    // 6.3.7 Defined-length packs
    nc(&["6.3.7", "6.3.7", "6.3.7"], Shall, "Encoders use ST 336 defined-length pack keys for defined-length packs", P1_KEYS),
    na(&["6.3.7", "6.3.7", "6.3.7"], Shall, "Decoders decode ST 336 defined-length packs", READERS),
    // 6.3.8 Key length
    nc(&["6.3.8", "6.3.8", "6.3.8"], Shall, "KLV keys and ULs are 16 bytes long", "not checked: keys are read as 16 bytes, and UL items are not checked to be 16 bytes long"),
    nc(&["6.3.8", "6.3.8", "6.3.8"], ShallNot, "No other key or UL length is used", "not checked: keys are read as 16 bytes, and UL items are not checked to be 16 bytes long"),
    // 6.3.9 No recursive grouping
    nc(&["6.3.9", "6.3.9", "6.3.9"], ShallNot, "Sets and packs hold individual items, with no recursive grouping unless a specification allows it", "not checked: items are not checked for nested sets or packs"),
    nc(&["6.3.9", "6.3.9", "6.3.9"], ShallNot, "Structural and descriptive metadata sets use no recursive grouping", "not checked: items are not checked for nested sets or packs"),
    nc(&["6.3.9", "6.3.9", "6.3.9"], Shall, "Nested objects are coded as separate sets or packs, each with an Instance UID", "not checked: no rule reports a header metadata set without an Instance UID"),
    // 6.3.10 Extending header metadata
    part(&["6.3.10", "6.3.10", "6.3.10"], Shall, "Encoders that extend header metadata with local sets give their local tags in the Primer Pack", P2_PRIMER, &["LocalTagNotInPrimer"]),
    na(&["6.3.10", "6.3.10", "6.3.10"], Shall, "Applications that define 1- or 4-byte local tags define how they map to ULs", SPECS),
    nc(&["6.3.10", "6.3.10", "6.3.10"], Should, "Header metadata extensions use a method an SMPTE document defines", "not checked: sets and items the registers do not know (dark metadata) are not reported"),
    // 6.4 MXF Encoding Requirements
    part(&["6.4", "6.4", "6.4"], Shall, "The components of a partition and the Fill items between them follow the rules of 6.4", "after the partition pack at most one Fill item before the Primer Pack is checked in the header and footer partitions; the KLV items of each partition found (through the Random Index Pack, else back from the footer along PreviousPartition) are walked by their lengths; partitions imferno does not find are not walked, and nothing is walked when scans of the essence are off: an index table segment after essence, and header metadata after an index table segment or essence, are reported (not where ST 2067-5's PartitionMixedContent reports the partition), and a Fill item right after another (a should, KlvFillAdjacent)", &["PrimerPackNotFirst", "PartitionItemOrder", "KlvFillAdjacent"]),
    part(&["6.4", "6.4", "6.4"], Shall, "A partition holds, in order, its pack, header metadata, index table segments and essence, each with at most one Fill after it", "after the partition pack at most one Fill item before the Primer Pack is checked in the header and footer partitions; the KLV items of each partition found (through the Random Index Pack, else back from the footer along PreviousPartition) are walked by their lengths; partitions imferno does not find are not walked, and nothing is walked when scans of the essence are off: an index table segment after essence, and header metadata after an index table segment or essence, are reported (not where ST 2067-5's PartitionMixedContent reports the partition), and a Fill item right after another (a should, KlvFillAdjacent)", &["PrimerPackNotFirst", "PartitionItemOrder", "KlvFillAdjacent"]),
    na(&["6.4", "6.4", "6.4"], Shall, "A partition's essence container data starts at the first byte of the first essence key", DEF),
    part(&["6.4", "6.4", "6.4"], Shall, "A partition's essence data, with its Fill, ends right before the next partition pack", "the KLV items of each partition found (through the Random Index Pack, else back from the footer along PreviousPartition) are walked by their lengths; partitions imferno does not find are not walked, and nothing is walked when scans of the essence are off: essence items that run past the next partition pack are reported, and so are bytes before it that are no KLV item", &["KlvLengthOverrun", "KlvNotContiguous"]),
    // 6.4.1 KLV Alignment Grid (KAG)
    na(&["6.4.1", "6.4.1", "6.4.1"], Shall, "The first gridline of a partition is the first byte of its partition pack key", DEF),
    nc(&["6.4.1", "6.4.1", "6.4.1"], Should, "The Preface, index table segments and content packages start on a gridline", "not checked: item alignment to the KAG is not checked (IMF Track Files have a KAG of 1, ST 2067-5, where every byte is a gridline)"),
    na(&["6.4.1", "6.4.1", "6.4.1"], Shall, "Essence container specifications may say which items align to a gridline", SPECS),
    nc(&["6.4.1", "6.4.1", "6.4.1"], Shall, "A partition that uses the KAG is padded to end on a gridline", "not checked: the end of a partition is not checked against its KAG"),
    part(&["6.4.1", "6.4.1", "6.4.1"], ShallNot, "No KAG above 1048576 is used", P1_KAG, &["ST2067-5/KagSizeNotOne"]),
    part(&["6.4.1", "6.4.1", "6.4.1"], Should, "If grid alignment is used, all partitions use it", P1_KAG, &["ST2067-5/KagSizeNotOne"]),
    part(&["6.4.1", "6.4.1", "6.4.1"], Shall, "Partitions of one Essence Container share one KAG size, or 0", P1_KAG, &["ST2067-5/KagSizeNotOne"]),
    nc(&["6.4.1", "6.4.1", "6.4.1"], Shall, "Partitions use the non-zero KAG an essence container specification requires", "not checked: KAG values essence container specifications set are not looked up (ST 2067-5 requires 1 in the header and footer partitions)"),
    nm(&["6.4.1", "6.4.1", "6.4.1"], Should, "When a partition's KAG changes, the items that depend on it are updated", "whether the KAG of a partition was changed after it was written is not recorded in the file"),
    nm(&["6.4.1", "6.4.1", "6.4.1"], Should, "An application that changes the KAG without updating those items sets the KAG to 0", "whether the KAG of a partition was changed after it was written is not recorded in the file"),
    na(&["6.4.1", "6.4.1", "6.4.1"], Shall, "Decoders parse a file whether or not its KAG and alignment are right", READERS),
    // 6.4.2 MXF Byte Order
    na(&["6.4.2", "6.4.2", "6.4.2"], Shall, "Essence container specifications define the byte order of essence values", SPECS),
    nc(&["6.4.2", "6.4.2", "6.4.2"], Shall, "Multi-byte values in KLV packets are big-endian", P1_ENDIAN),
    nc(&["6.4.2", "6.4.2", "6.4.2"], Shall, "Each multi-byte part of a compound value is big-endian", P1_ENDIAN),
    // 6.5 Run-In (2011); 6.6 after Amendment 2 and in 2019
    na(&["6.5", "6.6", "6.6"], Shall, "Decoders skip the Run-In until they find the partition pack key or pass the maximum length", READERS),
    part(&["6.5", "6.6", "6.6"], Shall, "A Run-In is under 65536 bytes and does not hold the first 11 bytes of the partition pack key", "a file whose partition pack does not start within 65535 bytes is reported as not MXF, and IMF Track Files are checked to have no Run-In at all; a Run-In holding the partition pack key prefix is read as the start of the partitions, not reported as such", &["NotMxf", "RunInPresent", "ST2067-5/HeaderPartitionNotAtStart"]),
    na(&["6.5", "6.6", "6.6"], Shall, "The default Run-In length is zero", DEF),
    // 7.1 Partition Pack
    part(&["7.1", "7.1", "7.1"], Shall, "Partition packs are KLV defined-length packs as ST 336 defines them", "a header partition pack that cannot be parsed is reported (IMFERNO PartitionPackParseFailed); a malformed body or footer partition pack is not reported against this clause", &["IMFERNO/PartitionPackParseFailed"]),
    na(&["7.1", "7.1", "7.1"], Shall, "Header, body and footer partition packs are all forms of the one Partition Pack", DEF),
    part(&["7.1", "7.1", "7.1"], Shall, "Major Version is 0001h", "checked on the header partition pack; the other partition packs found are compared with it", &["PartitionMajorVersion", "PartitionVersionMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "Minor Version is 0003h", "checked on the header partition pack (as a warning: a rewritten 2004 file may keep 0002h, and whether it was rewritten is not in the file); the other partition packs found are compared with it", &["PartitionMinorVersion", "PartitionVersionMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "Major and Minor Version are the same in every partition pack of the file", P2_FOUND, &["PartitionVersionMismatch"]),
    nm(&["7.1", "7.1", "7.1"], Shall, "Minor Version names the revision of the standard the file follows", MEANING),
    part(&["7.1", "7.1", "7.1"], Shall, "ThisPartition gives the partition's byte offset from the start of the header partition", P2_FOUND, &["ThisPartitionOffset"]),
    part(&["7.1", "7.1", "7.1"], Shall, "ThisPartition of the header partition is zero, whatever Run-In precedes it", P2_FOUND, &["ThisPartitionOffset"]),
    part(&["7.1", "7.1", "7.1"], Shall, "PreviousPartition gives the byte offset of the previous partition", "checked on every partition pack after the first when the partitions are found through the Random Index Pack; when they are found by walking PreviousPartition back from the footer, that chain is what is read and is not checked against itself", &["PreviousPartitionOffset"]),
    part(&["7.1", "7.1", "7.1"], Shall, "FooterPartition gives the byte offset of the footer partition", "checked when the last partition found (through the Random Index Pack or back from the footer) is the only footer partition, by the rules of 7.2.2, 7.3.2 and 7.4.2 of each edition; Generic Stream partition packs are not checked, nor a file without a footer", &["FooterPartitionOffset"]),
    part(&["7.1", "7.1", "7.1"], Shall, "HeaderByteCount gives the number of bytes of header metadata in the partition", "checked on each partition found whose items the walk reaches up to its essence or its end, in order: the count from the Primer Pack (after one KLV Fill after the pack) has to end where an item starts, hold only header metadata and KLV Fill, and leave out neither a header metadata set nor the KLV Fill right after the last one; partitions imferno does not find, or whose items cannot be walked, are not checked", &["HeaderByteCountMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "HeaderByteCount counts from the Primer Pack key to the end of the last set, with any KLV Fill right after it", "checked on each partition found whose items the walk reaches up to its essence or its end, in order: the count from the Primer Pack (after one KLV Fill after the pack) has to end where an item starts, hold only header metadata and KLV Fill, and leave out neither a header metadata set nor the KLV Fill right after the last one; partitions imferno does not find, or whose items cannot be walked, are not checked", &["HeaderByteCountMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "HeaderByteCount is zero when the partition has no header metadata", "checked on each partition found whose items the walk reaches up to its essence or its end, in order: a non-zero count without a Primer Pack after the pack is reported (a header metadata set there instead is PrimerPackNotFirst); a header partition is MissingHeaderMetadata instead", &["HeaderByteCountMismatch", "MissingHeaderMetadata"]),
    part(&["7.1", "7.1", "7.1"], Shall, "IndexByteCount gives the number of bytes of index table segments in the partition", "checked on each partition found whose items the walk reaches up to its essence or its end, in order, and whose HeaderByteCount matches: the count from the first index table segment has to end where an item starts, hold only index table segments and KLV Fill, and leave out neither a segment nor the KLV Fill right after the last one; partitions imferno does not find, or whose items cannot be walked, are not checked", &["IndexByteCountMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "IndexByteCount counts from the first index segment key to the end of the last, with any KLV Fill right after it", "checked on each partition found whose items the walk reaches up to its essence or its end, in order, and whose HeaderByteCount matches: the count from the first index table segment has to end where an item starts, hold only index table segments and KLV Fill, and leave out neither a segment nor the KLV Fill right after the last one; partitions imferno does not find, or whose items cannot be walked, are not checked", &["IndexByteCountMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "IndexByteCount is zero when the partition has no index table segment", "checked on each partition found whose items the walk reaches up to its essence or its end, in order, and whose HeaderByteCount matches: a non-zero count in a partition that holds no index table segment is reported", &["IndexByteCountMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "IndexSID gives the stream ID of the partition's index table segments", "compared with the IndexSID of the segments the partition holds (by its IndexByteCount), and that with the Essence Container Data; partitions not found are not seen", &["PartitionIndexSidMismatch", "EssenceContainerDataIndexSidMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "IndexSID is zero when the partition has no index table segments", "checked on the partitions found, IndexByteCount taken as given: segments it leaves out are not looked for", &["PartitionIndexSidMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "BodyOffset gives the offset of the partition's essence within its essence container", "checked per BodySID on the essence partitions found: the first gives 0, each next one the offset of the one before plus its essence bytes; not checked where the KLV items cannot be walked", &["BodyOffsetDiscontinuous"]),
    part(&["7.1", "7.1", "7.1"], Shall, "BodyOffset counts the KLV Fill items that belong to the essence container", "KLV Fill between essence elements is counted; KLV Fill at the end of a partition is accepted counted or not, as the text does not settle whether it belongs to the container", &["BodyOffsetDiscontinuous"]),
    na(&["7.1", "7.1", "7.1"], Should, "Decoders reset their stream offset count to BodyOffset when reading the pack", READERS),
    part(&["7.1", "7.1", "7.1"], Shall, "BodySID gives the stream ID of the essence container in the partition", "a partition holding essence has to give a BodySID, and that BodySID has to be the one the Essence Container Data gives; which container the essence belongs to is not read from the essence", &["EssenceWithoutBodySid", "EssenceContainerDataSidMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "BodySID is zero when the partition has no essence container data", "checked on the header and body partitions found (Generic Stream partitions left out); whether essence follows is told by walking the KLV items from the end of the header metadata (HeaderByteCount taken as given) to the next partition pack, so index table segments IndexByteCount leaves out do not hide it; a partition whose items cannot be walked that far is not reported; the footer's is FooterPartitionBodyNotZero", &["BodySidWithoutEssence", "FooterPartitionBodyNotZero"]),
    part(&["7.1", "7.1", "7.1"], Shall, "Operational Pattern is a UL naming the file's operational pattern", "every partition pack is checked against OP1a, which IMF requires (ST 2067-2), and the body and footer partition packs against the header partition pack's UL; the UL is not compared with the Preface", &["ST2067-2/OperationalPatternNotOP1A", "PartitionOperationalPatternMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "EssenceContainers is a batch of ULs naming every essence container the file uses", "checked on the header, body and footer partition packs: the File Descriptors' containers have to be in the batch, and for IMF one label naming the container used (ST 2067-5, header and footer)", &["PartitionEssenceContainersIncomplete", "ST2067-5/EssenceContainerLabelMismatch"]),
    part(&["7.1", "7.1", "7.1"], Shall, "In a Closed partition the EssenceContainers values are complete and correct", "checked on the header, body and footer partition packs (an empty header batch is reported as NoEssenceContainers, a Warning); a label the file does not use is checked by ST 2067-5 on the header and footer only", &["PartitionEssenceContainersIncomplete", "NoEssenceContainers"]),
    part(&["7.1", "7.1", "7.1"], Should, "In an Open partition the EssenceContainers values are complete and correct", "checked on the header, body and footer partition packs for the File Descriptors' labels; a label the file does not use is not reported here", &["OpenPartitionEssenceContainersIncomplete"]),
    part(&["7.1", "7.1", "7.1"], Shall, "The batch holds every Essence Container value of the File Descriptors of top-level File Packages of internal essence", "checked on the header, body and footer partition packs found against the File Descriptors without Locators of the top-level File Packages; in an encrypted Track File the batch is not compared", &["PartitionEssenceContainersIncomplete"]),
    // 7.2 Header Partition Pack
    c(&["7.2", "7.2", "7.2"], Shall, "With no Run-In the file starts with the header partition pack", &["NotMxf", "NonHeaderFirstPartition"]),
    c(&["7.2.1", "7.2.1", "7.2.1"], Shall, "The header partition pack key has the value of the table", &["NotMxf", "PartitionPackKeyInvalid"]),
    nc(&["7.2.1", "7.2.1", "7.2.1"], Shall, "Byte 15 of the header partition pack key gives the Open/Closed and Complete/Incomplete status as defined", "not checked: the status is read, but not compared with whether the header metadata is final and complete"),
    // 7.2.2 Header Partition Pack Values
    part(&["7.2.2", "", ""], Shall, "In a Closed header partition FooterPartition is the footer's offset", "checked when the last partition found is the only footer partition; in a file without a footer FooterPartition is not looked at", &["FooterPartitionOffset"]),
    part(&["7.2.2", "", ""], Shall, "In an Open header partition FooterPartition is the footer's offset or zero", "checked when the last partition found is the only footer partition; in a file without a footer FooterPartition is not looked at", &["FooterPartitionOffset"]),
    part(&["", "7.2.2", "7.2.2"], Shall, "FooterPartition of the header partition is the footer's offset or zero", "checked when the last partition found is the only footer partition; in a file without a footer FooterPartition is not looked at", &["FooterPartitionOffset"]),
    nc(&["7.2.2", "7.2.2", "7.2.2"], Shall, "FooterPartition of the header partition is zero when the file has no footer", "not checked: a file without a footer is reported (FooterPartitionMissing), but its header FooterPartition is not looked at"),
    part(&["7.2.2", "7.2.2", "7.2.2"], Shall, "PreviousPartition of the header partition pack is zero", "checked when the partitions of the file can be found (through the Random Index Pack, else back from the footer)", &["HeaderPreviousPartitionNotZero"]),
    c(&["7.2.2", "7.2.2", "7.2.2"], Shall, "The header partition carries header metadata", &["MissingHeaderMetadata", "PrimerPackNotFirst"]),
    part(&["7.2.2", "7.2.2", "7.2.2"], Shall, "HeaderByteCount of the header partition is correct and not zero", "a zero HeaderByteCount is reported; a non-zero value is not compared with the header metadata", &["MissingHeaderMetadata"]),
    nc(&["7.2.2", "7.2.2", "7.2.2"], Shall, "IndexByteCount of the header partition is zero without an index table, else the right count", "not checked: IndexByteCount is not compared with the index table segments"),
    part(&["7.2.2", "7.2.2", "7.2.2"], Shall, "BodySID of the header partition is zero exactly when it holds no essence", "whether essence follows is told by walking the KLV items from the end of the header metadata (HeaderByteCount taken as given) to the next partition pack, so index table segments IndexByteCount leaves out do not hide it; a partition whose items cannot be walked that far is not reported", &["BodySidWithoutEssence", "EssenceWithoutBodySid"]),
    // 7.3 Body Partition Pack
    part(&["7.3", "7.3", "7.3"], Shall, "A body partition starts with a body partition pack", P1_BODY_PACK, &["RandomIndexPackOffset"]),
    part(&["7.3.1", "7.3.1", "7.3.1"], Shall, "The body partition pack key has the value of the table", "the Structure Designator, Partition Status and reserved bytes of the body partition packs found are checked; a Partition Status other than 01h-04h and the Generic Stream Partition's 11h (ST 410) is reported as a warning, as §7.1 lets other MXF standards define more values; a pack with another kind byte is not taken for a body partition pack", &["PartitionPackKeyInvalid", "PartitionStatusUnknown"]),
    nc(&["7.3.1", "7.3.1", "7.3.1"], Shall, "Byte 15 of the body partition pack key gives the status as defined", "not checked: the status of body partition packs is not compared with their header metadata"),
    // 7.3.2 Body Partition Pack Value
    part(&["7.3.2", "", ""], Shall, "In a Closed body partition FooterPartition is the footer's offset", "checked when the last partition found is the only footer partition (Generic Stream partitions left out); in a file without a footer FooterPartition is not looked at", &["FooterPartitionOffset"]),
    part(&["7.3.2", "", ""], Shall, "In an Open body partition FooterPartition is the footer's offset or zero", "checked when the last partition found is the only footer partition (Generic Stream partitions left out); in a file without a footer FooterPartition is not looked at", &["FooterPartitionOffset"]),
    part(&["", "7.3.2", "7.3.2"], Shall, "FooterPartition of a body partition is the footer's offset or zero", "checked when the last partition found is the only footer partition (Generic Stream partitions left out); in a file without a footer FooterPartition is not looked at", &["FooterPartitionOffset"]),
    nc(&["7.3.2", "7.3.2", "7.3.2"], Shall, "FooterPartition of a body partition is zero when the file has no footer", "not checked: FooterPartition of body partition packs is not looked at"),
    part(&["7.3.2", "7.3.2", "7.3.2"], Shall, "PreviousPartition of a body partition pack is filled in correctly", "checked when the partitions are found through the Random Index Pack; when they are found back from the footer along PreviousPartition, that chain is what is read", &["PreviousPartitionOffset"]),
    nc(&["7.3.2", "7.3.2", "7.3.2"], Shall, "HeaderByteCount of a body partition is zero without header metadata, else the right count", "not checked: HeaderByteCount is not compared with the header metadata items"),
    nc(&["7.3.2", "7.3.2", "7.3.2"], Shall, "IndexByteCount of a body partition is zero without index segments, else the right count", "not checked: IndexByteCount is not compared with the index table segments"),
    part(&["7.3.2", "7.3.2", "7.3.2"], Shall, "BodySID of a body partition is zero exactly when it holds no essence", "whether essence follows is told by walking the KLV items from the end of the header metadata (HeaderByteCount taken as given) to the next partition pack, so index table segments IndexByteCount leaves out do not hide it; a partition whose items cannot be walked that far is not reported; Generic Stream partitions are not checked", &["BodySidWithoutEssence", "EssenceWithoutBodySid"]),
    // 7.4 Footer Partition Pack
    part(&["7.4", "7.4", "7.4"], Shall, "The footer partition starts with a footer partition pack", P1_FOOTER_PACK, &["FooterPartitionMissing", "ST2067-5/FooterPartitionMissing"]),
    part(&["7.4.1", "7.4.1", "7.4.1"], Shall, "The footer partition pack key has the value of the table", "the Structure Designator, Partition Status (Closed only) and reserved bytes of the footer partition packs found are checked, an Open footer with header metadata by ST 2067-5; a pack with another kind byte is not taken for a footer partition pack", &["PartitionPackKeyInvalid", "ST2067-5/FooterNotClosedComplete"]),
    nc(&["7.4.1", "7.4.1", "7.4.1"], Shall, "Byte 15 of the footer partition pack key gives the status as defined", "not checked: the footer status is read (ST 2067-5 asks for Closed Complete) but not compared with whether its header metadata is final and complete"),
    // 7.4.2 Footer Partition Pack Value
    part(&["7.4.2", "7.4.2", "7.4.2"], Shall, "FooterPartition of the footer partition pack equals its ThisPartition", "both items are compared with the offset of the footer partition, which makes them equal; checked when the last partition found is the only footer partition", &["FooterPartitionOffset", "ThisPartitionOffset"]),
    part(&["7.4.2", "7.4.2", "7.4.2"], Shall, "BodyOffset of the footer partition pack is zero", P2_FOUND, &["FooterPartitionBodyNotZero"]),
    part(&["7.4.2", "7.4.2", "7.4.2"], Shall, "BodySID of the footer partition pack is zero", P2_FOUND, &["FooterPartitionBodyNotZero"]),
    part(&["7.4.2", "7.4.2", "7.4.2"], Shall, "PreviousPartition of the footer partition pack is filled in correctly", "checked when the partitions are found through the Random Index Pack; when they are found back from the footer along PreviousPartition, that chain is what is read", &["PreviousPartitionOffset"]),
    nc(&["7.4.2", "7.4.2", "7.4.2"], Shall, "HeaderByteCount of the footer is zero without header metadata, else the right count", "not checked: HeaderByteCount is not compared with the header metadata items"),
    nc(&["7.4.2", "7.4.2", "7.4.2"], Shall, "IndexByteCount of the footer is zero without an index table, else the right count", "not checked: IndexByteCount is not compared with the index table segments"),
    // 7.5 Header Metadata Repetition
    nc(&["7.5", "7.5", "7.5"], Shall, "With an Open header partition, each repeated header metadata is an identical or updated copy", "not checked: the copies of the header metadata in different partitions are not compared"),
    nc(&["7.5", "7.5", "7.5"], Shall, "Encoders mark updated repetitions by the Generation UID rules of 7.5.2", "not checked: the copies of the header metadata are not compared, so an updated copy is not recognised"),
    na(&["7.5", "7.5", "7.5"], Should, "Decoders use the header metadata of a Closed partition", READERS),
    na(&["7.5", "7.5", "7.5"], Should, "Without a Closed copy, decoders use the set whose Generation UID is the latest Identification's", READERS),
    na(&["7.5", "7.5", "7.5"], Should, "Decoders treat the other versions of a set as outdated", READERS),
    // 7.5.2 Tracking Changes with Generation UID
    nm_part(&["7.5.2", "7.5.2", "7.5.2"], Shall, "A new file gets one Identification set describing the application that made it", "header metadata with no Identification set is reported by an IMF rule (ST 2067-5 GenerationIdNotResolved) on the one copy it reads; whether the first Identification set describes the application that made the file is not in the files", &["ST2067-5/GenerationIdNotResolved"]),
    na(&["7.5.2", "7.5.2", "7.5.2"], Shall, "A set without a Generation UID belongs to the first Identification set of the Preface", DEF),
    nm_part(&["7.5.2", "7.5.2", "7.5.2"], Shall, "Every set but an Identification set carries a Generation UID unless it is unchanged since the file was made", "an IMF rule (ST 2067-5 GenerationIdMissing, a Warning) reports every set without one; whether a set changed since the file was made is not in the files", &["ST2067-5/GenerationIdMissing"]),
    nm_part(&["7.5.2", "7.5.2", "7.5.2"], Shall, "Another application that changes the header metadata adds an Identification set and points the changed sets' Generation UIDs at it", "an IMF rule (ST 2067-5 GenerationIdNotResolved) reports a Generation UID that names no Identification set; which application changed which set is not in the files", &["ST2067-5/GenerationIdNotResolved"]),
    nc(&["7.5.2", "7.5.2", "7.5.2"], Shall, "A set with no changed values keeps its Generation UID in a repetition", "not checked: the header and footer copies of a set are not compared"),
    // 8.1 General
    na(&["8.1", "8.1", "8.1"], Should, "Any decoder can read the header partition pack, skipping a Run-In", READERS),
    na(&["8.1", "8.1", "8.1"], Should, "A decoder can report what a file holds and why it cannot process it", READERS),
    nc(&["8.1", "8.1", "8.1"], Shall, "A metadata-only file reports the complexity of its timeline with the operational pattern label", "not checked: imferno reads Track Files with essence; a file without essence is not checked against its operational pattern"),
    // 8.2 Generic Universal Label for All Operational Patterns
    part(&["8.2", "8.2", "8.2"], Shall, "The Operational Pattern UL has the form the table gives", P2_OP1A, &["ST2067-2/OperationalPatternNotOP1A"]),
    // 8.3.2 Package complexity
    part(&["8.3.2", "8.3.2", "8.3.2"], Shall, "In a Generalized operational pattern the Material Package references at least one top-level File Package", P2_ONE_COPY, &["ST2067-5/ContentStoragePackages"]),
    part(&["8.3.2", "8.3.2", "8.3.2"], Shall, "The Operational Pattern UL of every partition pack gives the file's item and package complexity", "IMF files are checked to be labelled OP1a on every partition pack (ST 2067-2), the body and footer partition packs to give the header's UL, and to have one Material Package Source Clip and one top-level File Package (ST 2067-5)", &["ST2067-2/OperationalPatternNotOP1A", "PartitionOperationalPatternMismatch", "ST2067-5/MaterialPackageSourceClipNotSingle", "ST2067-5/ContentStoragePackages"]),
    part(&["8.3.2", "8.3.2", "8.3.2"], Shall, "The file is labelled with the simplest operational pattern it conforms to", P2_OP1A, &["ST2067-2/OperationalPatternNotOP1A", "PartitionOperationalPatternMismatch"]),
    part(&["8.3.2", "8.3.2", "8.3.2"], ShallNot, "A file that meets a simpler pattern is not labelled with a more complex one", P2_OP1A, &["ST2067-2/OperationalPatternNotOP1A", "PartitionOperationalPatternMismatch"]),
    // 8.3.3 Universal Label for Generalized Operational Patterns
    na(&["8.3.3", "8.3.3", "8.3.3"], Should, "Readers consult the operational pattern document for the values of bytes 13 and 14", READERS),
    part(&["8.3.3", "8.3.3", "8.3.3"], Shall, "Byte 15 of a Generalized Operational Pattern UL is set as Table 11 gives", "checked on the header partition pack: the marker bit 0 is 1, and bits 1-3 are 0 as IMF requires (ST 2067-5: internal essence, stream file, single track); whether bits 1-3 describe the file is checked only through that IMF value; bits 4-7 are not read; the body and footer packs are not compared", &["OperationalPatternMarkerBit", "ST2067-5/OperationalPatternQualifier"]),
    na(&["8.3.3", "8.3.3", "8.3.3"], Shall, "The byte 15 qualifier means the same in every Generalized operational pattern", DEF),
    nc(&["8.3.3", "8.3.3", "8.3.3"], Should, "Encoders set the reserved bits 4-7 of byte 15 to zero", "not checked: bits 4-7 of byte 15 are not read"),
    // 8.4 Specialized Operational Patterns
    na(&["8.4", "8.4", "8.4"], Shall, "The values of Specialized operational pattern labels are defined by their own specifications", SPECS),
    na(&["8.4.1", "8.4.1", "8.4.1"], Shall, "The last three bytes of a Specialized pattern label are defined by its specification", SPECS),
    // 8.5 Primary Package
    na(&["8.5", "8.5", "8.5"], Shall, "Decoders treat the package Primary Package names as the default", READERS),
    na(&["8.5", "8.5", "8.5"], Shall, "The default package is the one a decoder plays without other instructions", DEF),
    // 9 Header Metadata
    part(&["9", "9", "9"], Shall, "Structural, descriptive and application metadata are one sequence of KLV packets", P2_KLV, &["KlvLengthOverrun", "KlvNotContiguous"]),
    nm(&["9", "9", "9"], ShallNot, "There is no other structural metadata scheme in MXF", "whether a set of a class imferno does not know serves as structural metadata is a question of intent, not shown by the file"),
    nm(&["9", "9", "9"], ShallNot, "No other scheme replaces the structural metadata of 9.5", "whether a set of a class imferno does not know replaces the structural metadata is a question of intent, not shown by the file"),
    nc(&["9", "9", "9"], Shall, "A descriptive metadata scheme is identified by a 9.8.2 label or, outside MXF, by another UL", "not checked: the descriptive metadata schemes of a file are not checked against these labels"),
    nc(&["9", "9", "9"], Shall, "Descriptive metadata schemes use the plug-in mechanism of 9.8", "not checked: imferno does not check how descriptive metadata is attached (DM tracks, segments and frameworks)"),
    nc(&["9", "9", "9"], Shall, "Application metadata schemes use the plug-in mechanism of 9.7", "not checked: imferno does not read application metadata plug-ins"),
    // 9.1 Header Metadata KLV Packet Sequence
    part(&["9.1", "9.1", "9.1"], Shall, "Header metadata starts with the Primer Pack", P2_HM_COPIES, &["PrimerPackNotFirst"]),
    part(&["9.1", "9.1", "9.1"], ShallNot, "Only one KLV Fill item may sit between the partition pack and the Primer Pack", P2_HM_COPIES, &["PrimerPackNotFirst"]),
    nm(&["9.1", "9.1", "9.1"], Shall, "Packets between the Primer Pack and the first set, unless Class 14, are defined by a published SMPTE document", "whether a published SMPTE document defines a key is not in the files"),
    nc(&["9.1", "9.1", "9.1"], Shall, "HeaderByteCount counts the bytes of such dark packets", "not checked: HeaderByteCount is not compared with the header metadata items"),
    // 9.2 Primer Pack
    na(&["9.2", "9.2", "9.2"], Shall, "A Primer Pack's local tags hold only for the header metadata of its own partition", DEF),
    na(&["9.2", "9.2", "9.2"], ShallNot, "Index table parsers do not decode index local tags with the Primer Pack", READERS),
    na(&["9.2", "9.2", "9.2"], ShallNot, "The Primer Pack does not apply to local sets inside essence containers", READERS),
    nc(&["9.2", "9.2", "9.2"], ShouldNot, "Encoders do not carry Primer Pack entries over from one partition to the next", "not checked: the Primer Pack entries are not compared with the tags the partition uses"),
    na(&["9.2", "9.2", "9.2"], Shall, "The UL or UUID of a Primer entry is stored as an AUID", DEF),
    part(&["9.2", "9.2", "9.2"], Shall, "Each local tag has one entry in the Primer Pack", P2_PRIMER, &["LocalTagListedTwice"]),
    part(&["9.2", "9.2", "9.2"], Shall, "Each AUID has at most one dynamic local tag in the Primer Pack", P2_PRIMER, &["DynamicLocalTagNotSingle"]),
    // 9.2.1 Primer Pack contents
    part(&["9.2.1", "9.2.1", "9.2.1"], Shall, "The Primer Pack lists every 2-byte local tag the partition's header metadata uses", P2_PRIMER, &["LocalTagNotInPrimer"]),
    // 9.2.2 Local Tag allocation
    part(&["9.2.2", "9.2.2", "9.2.2"], Shall, "Local tags lie in the ranges of the allocation table", "every value but 00.00h lies in a range, so tag 0000h is reported (LocalTagZero), and a static tag (00.01h to 7F.FFh) of the Primer Pack that Annex H does not assign (StaticLocalTagUnknown); checked on the header metadata of the header partition and of the footer partition, header metadata repeated in body partitions not read", &["LocalTagZero", "StaticLocalTagUnknown"]),
    part(&["9.2.2", "9.2.2", "9.2.2"], ShallNot, "Local tag 00.00h is not used", P2_PRIMER, &["LocalTagZero"]),
    na(&["9.2.2", "9.2.2", "9.2.2"], Shall, "The tag allocation algorithm meets the constraints of the table", PROCESS),
    part(&["9.2.2", "9.2.2", "9.2.2"], Shall, "New MXF set properties use dynamically allocated local tags", "a static tag of the Primer Pack that Annex H does not assign is reported; whether a property is new is not known, so a new property given a static tag of the table under its own UL shows as StaticLocalTagMismatch; checked on the header metadata of the header partition and of the footer partition", &["StaticLocalTagUnknown", "StaticLocalTagMismatch"]),
    // 9.2.3 Metadata extensions
    part(&["9.2.3", "9.2.3", "9.2.3"], Shall, "Extensions to 2-byte tag sets put their tags in the Primer Pack", P2_PRIMER, &["LocalTagNotInPrimer"]),
    na(&["9.2.3", "9.2.3", "9.2.3"], ShouldNot, "Decoders do not interpret local tags of unknown sets that do not use 2-byte tags", READERS),
    na(&["9.2.3", "9.2.3", "9.2.3"], Should, "Decoders keep dark metadata for later processes", READERS),
    // 9.3 Header Metadata Sets
    na(&["9.3", "9.3", "9.3"], Shall, "An MXF set is an instance of a class derived from Interchange Object, coded as a KLV set", DEF),
    na(&["9.3", "9.3", "9.3"], Shall, "Interchange Object is the abstract superclass of all MXF sets", DEF),
    na(&["9.3", "9.3", "9.3"], Shall, "Interchange Object is as Annex A.1 defines it", DEF),
    nc(&["9.3", "9.3", "9.3"], Shall, "Every set carries the required properties of Interchange Object", "not checked: a set without an InstanceUID is not reported"),
    part(&["9.3", "9.3", "9.3"], Shall, "Header metadata is a sequence of KLV coded MXF sets", P2_KLV, &["KlvLengthOverrun", "KlvNotContiguous"]),
    nc(&["9.3", "9.3", "9.3"], Shall, "Structural and application metadata are coded as MXF local sets", "not checked: a structural set coded in another KLV form is not reported against this clause"),
    nc(&["9.3", "9.3", "9.3"], Should, "Descriptive metadata is coded as MXF local sets", "not checked: the coding of descriptive metadata sets is not looked at"),
    nc(&["9.3", "9.3", "9.3"], Should, "Encoders code set lengths as 4-byte BER long form", "not checked: the length form of the sets is not looked at"),
    nc(&["9.3", "9.3", "9.3"], Shall, "Sets whose values all fit in 65535 bytes use 2-byte local lengths", "not checked: the local length form is not compared with the value sizes"),
    nc(&["9.3", "9.3", "9.3"], Shall, "Sets with a value over 65535 bytes use BER local lengths", "not checked: the local length form is not compared with the value sizes"),
    // 9.3.2 Strong and Weak References
    part(&["9.3.2", "9.3.2", "9.3.2"], Shall, "A Strong Reference names the InstanceUID of another set", "a Strong Reference that names no set of the header metadata is reported (header and footer copies); one that names its own set is not", &["StrongReferenceTargetMissing"]),
    nc(&["9.3.2", "9.3.2", "9.3.2"], Shall, "A global Weak Reference names a unique ID of a set, a UL or a UMID", "not checked: global Weak References are not resolved"),
    nc(&["9.3.2", "9.3.2", "9.3.2"], ShallNot, "A global Weak Reference does not name an InstanceUID", "not checked: global Weak References are not compared with the InstanceUIDs"),
    part(&["9.3.2", "9.3.2", "9.3.2"], Shall, "An in-file Weak Reference names the InstanceUID of an MXF set", "checked for the Preface's Primary Package (header and footer copies): an InstanceUID no set of the header metadata has is reported; in-file weak references of other specifications are not read", &["InFileWeakReferenceTargetMissing"]),
    na(&["9.3.2", "9.3.2", "9.3.2"], Shall, "Applications that change MXF files keep all InstanceUID values", PROCESS),
    na(&["9.3.2", "9.3.2", "9.3.2"], Shall, "Logical models of descriptive metadata schemes follow the same reference principles", SPECS),
    na(&["9.3.2", "9.3.2", "9.3.2"], Should, "Logical models of application metadata schemes follow the same reference principles", SPECS),
    // 9.3.3 Instance UID management
    na(&["9.3.3", "9.3.3", "9.3.3"], ShallNot, "Repeating the header metadata needs no new InstanceUIDs", PROCESS),
    na(&["9.3.3", "9.3.3", "9.3.3"], ShallNot, "Copying an MXF file needs no new InstanceUIDs", PROCESS),
    na(&["9.3.3", "9.3.3", "9.3.3"], ShallNot, "Updating a set needs no new InstanceUID", PROCESS),
    // 9.4.2 The MXF timing model
    na(&["9.4.2", "9.4.2", "9.4.2"], Shall, "Position 0 is the zero point of the packages", DEF),
    part(&["9.4.2", "9.4.2", "9.4.2"], Shall, "Every Timeline essence track of a top-level File Package has the same Edit Rate", P2_ONE_TRACK, &["ST2067-5/EssenceTrackNotSingle"]),
    part(&["9.4.2", "9.4.2", "9.4.2"], Shall, "Every Timeline essence track of a top-level File Package has the same Origin", P2_ONE_TRACK, &["ST2067-5/EssenceTrackNotSingle"]),
    nc(&["9.4.2", "9.4.2", "9.4.2"], Shall, "Origin of a File Package essence track is non-negative, the edit units stored before the zero point", "not checked: Origin is not checked to be non-negative or compared with the edit units before the zero point"),
    na(&["9.4.2", "9.4.2", "9.4.2"], Shall, "Decoders play samples with the same Position on all tracks together", READERS),
    na(&["9.4.2", "9.4.2", "9.4.2"], Shall, "How the offset of a top-level File Package against the Material Package is calculated", DEF),
    // 9.4.3 Relationship between File Packages and Essence Containers
    part(&["9.4.3", "9.4.3", "9.4.3"], Shall, "Each File Package is tied to one essence container by an Essence Container Data set", P2_ONE_COPY, &["ST2067-5/EssenceContainerDataNotSingle"]),
    part(&["9.4.3", "9.4.3", "9.4.3"], Shall, "There is one Essence Container Data set per top-level File Package of internal essence or with an internal index", P2_ONE_COPY, &["ST2067-5/EssenceContainerDataNotSingle"]),
    part(&["9.4.3", "9.4.3", "9.4.3"], Shall, "An Essence Container Data set is linked to its top-level File Package by Package ID", P2_ONE_COPY, &["ST2067-5/EssenceContainerDataNotSingle"]),
    part(&["9.4.3", "9.4.3", "9.4.3"], Shall, "An Essence Container Data set's BodySID names the partitions holding its essence container", "compared with the BodySID of the partitions found that hold essence, both ways, when every set gives a BodySID and another IndexSID (ST 2067-5 EssenceContainerDataStreamIds) and the partitions carry one BodySID (ST 2067-5 InterleavedEssenceContainers)", &["EssenceContainerDataSidMismatch", "ST2067-5/EssenceContainerDataStreamIds"]),
    // 9.5.1 Preface
    part(&["9.5.1", "9.5.1", "9.5.1"], Shall, "The first set after the Primer Pack is the Preface", P2_HM_COPIES, &["PrefaceNotRoot"]),
    part(&["9.5.1", "9.5.1", "9.5.1"], Shall, "The Preface strongly references every other set of the partition, directly or not", "a second Preface or Content Storage set is reported, and a set with an InstanceUID that no chain of Strong References from the Preface reaches (header and footer copies, each on its own); a copy with a set of a class the registers do not know is not checked for unreached sets, since that set's references are not read", &["PrefaceNotRoot", "ContentStorageNotSingle", "SetNotReachedFromPreface"]),
    // 9.5.3 Material Package
    na(&["9.5.3", "9.5.3", "9.5.3"], Shall, "The Material Package is a subclass of Generic Package", DEF),
    na(&["9.5.3", "9.5.3", "9.5.3"], Shall, "The number of Material Packages is set by the operational pattern", SPECS),
    na(&["9.5.3", "9.5.3", "9.5.3"], Shall, "Material Package tracks define the output timeline and playout edit rate", DEF),
    na(&["9.5.3", "9.5.3", "9.5.3"], Shall, "Players use the Material Package edit rates even where a source package differs", READERS),
    na(&["9.5.3", "9.5.3", "9.5.3"], Shall, "The numbers of picture, sound and data tracks are set by the operational pattern and the top-level packages", SPECS),
    part(&["9.5.3", "9.5.3", "9.5.3"], Shall, "Source Clips of a Material Package essence track link to an essence track of a top-level source package", "an IMF rule (ST 2067-5 ContentStoragePackages) matches the Source Package ID with a package of the file, on the one copy of the header metadata it reads; the SourceTrackID is checked to name a track of that package (SourceClipTrackUnresolved) that is an essence track (MaterialPackageClipNotEssence), on the header metadata of the header partition and of the footer partition", &["ST2067-5/ContentStoragePackages", "SourceClipTrackUnresolved", "MaterialPackageClipNotEssence"]),
    nc(&["9.5.3", "9.5.3", "9.5.3"], Shall, "A Material Package has at most one timecode track", "not checked: the timecode tracks of the Material Package are not counted"),
    nc(&["9.5.3", "9.5.3", "9.5.3"], Shall, "A Material Package timecode track has one Timecode Component", "not checked: the components of the Material Package timecode track are not counted"),
    part(&["9.5.3", "9.5.3", "9.5.3"], Shall, "Origin is zero on every essence and timecode track of the Material Package", P2_HM_COPIES, &["MaterialPackageOriginNotZero"]),
    part(&["9.5.3", "9.5.3", "9.5.3"], Shall, "The Material Package has no Descriptor", P2_HM_COPIES, &["MaterialPackageDescriptor"]),
    part(&["9.5.3", "9.5.3", "9.5.3"], Shall, "No Essence Container Data set is linked to the Material Package", P2_ONE_COPY, &["ST2067-5/EssenceContainerDataNotSingle"]),
    nm(&["9.5.3", "9.5.3", "9.5.3"], Shall, "Descriptive metadata of the Material Package concerns its output timeline", MEANING),
    // 9.5.4 Source Package
    na(&["9.5.4", "9.5.4", "9.5.4"], Shall, "The Source Package is a subclass of Generic Package", DEF),
    part(&["9.5.4", "9.5.4", "9.5.4"], Shall, "A Source Package strongly references a Descriptor of its essence", P2_HM_COPIES, &["SourcePackageDescriptorMissing"]),
    // 9.5.5 Top-Level File Packages
    na(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Top-level File Packages are Source Packages with the semantics listed", DEF),
    na(&["9.5.5", "9.5.5", "9.5.5"], Shall, "The number of top-level File Packages and their descriptors is set by the operational pattern", SPECS),
    na(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Top-level File Package tracks are the input timeline of the file", DEF),
    part(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Each picture element has at least one picture track", "compared on the essence elements of the MXF Generic Container that the first 8 items of each of the first 64 partitions holding essence show (the Source Key of an encrypted triplet in its place), against the picture, sound and data tracks of the top-level File Package, in the header metadata of the header partition and of the footer partition; an element that first appears later, and essence outside the Generic Container, are not checked", &["EssenceTrackNumberMismatch"]),
    part(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Each sound element has at least one sound track", "compared on the essence elements of the MXF Generic Container that the first 8 items of each of the first 64 partitions holding essence show (the Source Key of an encrypted triplet in its place), against the picture, sound and data tracks of the top-level File Package, in the header metadata of the header partition and of the footer partition; an element that first appears later, and essence outside the Generic Container, are not checked", &["EssenceTrackNumberMismatch"]),
    part(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Each data element has at least one data track", "compared on the essence elements of the MXF Generic Container that the first 8 items of each of the first 64 partitions holding essence show (the Source Key of an encrypted triplet in its place), against the picture, sound and data tracks of the top-level File Package, in the header metadata of the header partition and of the footer partition; an element that first appears later, and essence outside the Generic Container, are not checked", &["EssenceTrackNumberMismatch"]),
    part(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Each compound element has at least one picture, sound or data track", "compared on the essence elements of the MXF Generic Container that the first 8 items of each of the first 64 partitions holding essence show (the Source Key of an encrypted triplet in its place), against the picture, sound and data tracks of the top-level File Package, in the header metadata of the header partition and of the footer partition; an element that first appears later, and essence outside the Generic Container, are not checked", &["EssenceTrackNumberMismatch"]),
    na(&["9.5.5", "9.5.5", "9.5.5"], Shall, "The track counts are also set by the operational pattern and the essence container", SPECS),
    na(&["9.5.5", "9.5.5", "9.5.5"], Shall, "A top-level File Package may have any number of timecode tracks", DEF),
    nc(&["9.5.5", "9.5.5", "9.5.5"], Shall, "A top-level File Package timecode track has at least one Timecode Component", "not checked: the components of File Package timecode tracks are not counted"),
    part(&["9.5.5", "9.5.5", "9.5.5"], Shall, "A File Package has one File Descriptor set", "an IMF rule (ST 2067-5 EssenceDescriptorMissing) checks the top-level File Package has a descriptor, on the one copy of the header metadata it reads; lower-level File Packages and the descriptor's class are not checked", &["ST2067-5/EssenceDescriptorMissing"]),
    nc(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Each essence element is described by at least one File Descriptor", "not checked: the essence elements are not matched with the File Descriptors"),
    nc(&["9.5.5", "9.5.5", "9.5.5"], Shall, "An element with several File Descriptors puts them all under a Multiple Descriptor", "not checked: the File Descriptors are not matched with the essence elements"),
    nm(&["9.5.5", "9.5.5", "9.5.5"], Should, "Essence of a type the encoder does not know goes in data elements with data descriptors", "whether the encoder knew the essence type is not in the files"),
    nc(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Each essence track has at least one File Descriptor", "not checked: the File Descriptors' Linked Track IDs are not matched with the essence tracks"),
    nc(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Each external essence file has its own top-level File Package", "not checked: files with external essence (Locators) are not checked"),
    part(&["9.5.5", "9.5.5", "9.5.5"], Shall, "All essence tracks of a top-level File Package have the same Edit Rate", P2_ONE_TRACK, &["ST2067-5/EssenceTrackNotSingle"]),
    nc(&["9.5.5", "9.5.5", "9.5.5"], Should, "The other tracks of a top-level File Package have the essence tracks' Edit Rate", "not checked: the Edit Rate of timecode and descriptive metadata tracks is not compared with the essence track's"),
    part(&["9.5.5", "9.5.5", "9.5.5"], Shall, "All essence tracks of a top-level File Package have the same Origin", P2_ONE_TRACK, &["ST2067-5/EssenceTrackNotSingle"]),
    nc(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Origin counts the edit units before the first displayed one", ESSENCE),
    nc(&["9.5.5", "9.5.5", "9.5.5"], Shall, "For intercoded essence those edit units include any pre-charge", ESSENCE),
    na(&["9.5.5", "9.5.5", "9.5.5"], ShallNot, "Players skip whatever is stored ahead of a top-level File Package's zero point", READERS),
    part(&["9.5.5", "9.5.5", "9.5.5"], Shall, "The Sequence Duration of each top-level File Package essence track counts the edit units up to the last played one", "an IMF rule (ST 2067-5 DurationNotAccurate) compares the Duration with the edit units the index tables give, for frame-wrapped essence and clip-wrapped PCM; other essence, and the played end where it differs from the stored end, are not compared", &["ST2067-5/DurationNotAccurate"]),
    part(&["9.5.5", "9.5.5", "9.5.5"], Shall, "That Duration is the same on every top-level File Package essence track", P2_ONE_TRACK, &["ST2067-5/EssenceTrackNotSingle"]),
    part(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Container Duration of a File Descriptor counts the edit units from the first to the last non-empty element of its track", "compared with the edit units the index tables index, for frame-wrapped essence and clip-wrapped PCM audio when the index runs at the track's Edit Rate; empty elements are not looked for, and other essence is not checked", &["ContainerDurationMismatch"]),
    nc(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Container Duration of a Multiple Descriptor counts the content packages from the first to the last non-empty one", "not checked: Container Duration is not compared with the essence"),
    nm(&["9.5.5", "9.5.5", "9.5.5"], Shall, "Descriptive metadata of a top-level File Package concerns its essence", MEANING),
    // 9.5.6 Lower-Level Source Packages
    na(&["9.5.6", "9.5.6", "9.5.6"], Shall, "Lower-level Source Packages are Source Packages with the semantics listed", DEF),
    na(&["9.5.6", "9.5.6", "9.5.6"], ShallNot, "Lower-level Source Packages are outside any operational pattern specification", SPECS),
    na(&["9.5.6", "9.5.6", "9.5.6"], Shall, "A lower-level Source Package may have any number of timecode tracks", DEF),
    nc(&["9.5.6", "9.5.6", "9.5.6"], Shall, "A lower-level Source Package timecode track has at least one Timecode Component", "not checked: lower-level Source Packages are not checked beyond their Descriptor"),
    na(&["9.5.6", "9.5.6", "9.5.6"], ShallNot, "Lower-level track counts are historical annotation outside any operational pattern", SPECS),
    nc(&["9.5.6", "9.5.6", "9.5.6"], Should, "All tracks of a lower-level Source Package have the same Edit Rate", "not checked: lower-level Source Packages are not checked beyond their Descriptor"),
    nm(&["9.5.6", "9.5.6", "9.5.6"], Shall, "Descriptive metadata of a lower-level Source Package concerns the original source", MEANING),
    part(&["9.5.6", "9.5.6", "9.5.6"], Shall, "A lower-level File Package has a File Descriptor", "a Source Package without a Descriptor item is reported (header and footer copies); whether the descriptor of a lower-level File Package is a File Descriptor is not checked", &["SourcePackageDescriptorMissing"]),
    part(&["9.5.6", "9.5.6", "9.5.6"], Shall, "A lower-level Physical Package has a Physical Descriptor", "a Source Package without a Descriptor item is reported (header and footer copies); whether the descriptor of a Physical Package is a Physical Descriptor is not checked", &["SourcePackageDescriptorMissing"]),
    // 9.5.7 Package relationships
    part(&["9.5.7", "9.5.7", "9.5.7"], Shall, "At least one package of the file is a Material Package", P2_ONE_COPY, &["ST2067-5/ContentStoragePackages"]),
    part(&["9.5.7", "9.5.7", "9.5.7"], Shall, "Each track of the Material Package has a Sequence", P2_HM_COPIES, &["TrackSequenceMissing"]),
    part(&["9.5.7", "9.5.7", "9.5.7"], Shall, "File Package essence tracks carry the Track Number the essence container specification defines", "for the Generic Container (ST 379-1 §7.3: bytes 13 to 16 of the element key) on the top-level File Package; lower-level File Packages have no essence to compare with; compared on the essence elements of the MXF Generic Container that the first 8 items of each of the first 64 partitions holding essence show (the Source Key of an encrypted triplet in its place), against the picture, sound and data tracks of the top-level File Package, in the header metadata of the header partition and of the footer partition; an element that first appears later, and essence outside the Generic Container, are not checked", &["EssenceTrackNumberMismatch"]),
    part(&["9.5.7", "9.5.7", "9.5.7"], Shall, "A Source Clip carries a SourcePackageID, a SourceTrackID, a Start Position and a Duration", "a Structural Component on a Timeline Track without Duration is reported, on the header metadata imferno reads (the footer partition's copy when it has one, else the header partition's); SourcePackageID, SourceTrackID and Start Position are not checked to be present", &["StructuralComponentDurationMissing"]),
    na(&["9.5.7", "9.5.7", "9.5.7"], Shall, "Material and source package Source Clips relate to lower timelines by the same mechanism", DEF),
    part(&["9.5.7", "9.5.7", "9.5.7"], Shall, "The chain of source references ends with a zero SourcePackageID and SourceTrackID", "a Source Clip with one of the two IDs zero and not the other is reported, and a SourceTrackID that names no track of a package of the file; a chain that ends at a package kept outside the file is not followed; checked on the header metadata of the header partition and of the footer partition", &["SourceClipChainEnd", "SourceClipTrackUnresolved"]),
    // 9.5.8 Essence Container Data
    na(&["9.5.8", "9.5.8", "9.5.8"], Shall, "Decoders treat an Essence Container Data set with zero IndexSID and BodySID as absent", READERS),
    // 9.6 Structural metadata set and group keys
    nc(&["9.6", "9.6", "9.6"], Shall, "Structural metadata objects are MXF local sets", "not checked as a rule: the header metadata parser reads local sets, and a structural set coded otherwise is not read and not reported against this clause"),
    nc(&["9.6", "9.6", "9.6"], Shall, "The properties of a local set are coded as §6.3.5 says", "not checked as a rule: a set whose items do not follow the local set coding is not read and not reported against this clause"),
    nc(&["9.6.1", "9.6.1", "9.6.1"], Shall, "Structural set keys have the common key structure of the table", P3_KEYS),
    nc(&["9.6.2", "9.6.2", "9.6.2"], Shall, "Abstract structural group ULs have the common label structure of the table", P3_KEYS),
    // 9.7.2 Application Metadata Scheme specification
    na(&["9.7.2", "9.7.2", "9.7.2"], Shall, "Each Application Metadata Scheme has an Application Plug-in Scheme specification", SPECS),
    na(&["9.7.2", "", ""], Should, "That specification is an SMPTE Engineering Document", SPECS),
    na(&["", "9.7.2", "9.7.2"], Should, "That specification is a public standard of an accredited standards body", SPECS),
    na(&["9.7.2", "9.7.2", "9.7.2"], Shall, "Application Metadata Scheme specifications define the Application Scheme Label", SPECS),
    // 9.7.3 Generic UL for Application Metadata Schemes
    nc(&["9.7.3", "9.7.3", "9.7.3"], Shall, "Application Metadata Schemes are identified with the generic UL given", P3_AM),
    nc(&["9.7.3", "9.7.3", "9.7.3"], Shall, "Every Application Metadata Scheme label is of the form defined there", P3_AM),
    // 9.7.4 Application plug-in mechanism
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Application-specific metadata extending a set is an Application Plug-In Object referenced from the set's Application Metadata Plug-Ins", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "An Application Plug-In Object that adds a new class carries Object Class", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], ShallNot, "An Application Plug-In Object that adds no new class carries no Object Class", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Object Class of an Application Plug-In Object is the key of the new class", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Base Class of an Application Plug-In Object names the MXF superclass of the extended set", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Application Plug-In Instance ID identifies the plug-in instance uniquely", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Application Scheme holds the label of the Application Metadata Scheme", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "The Preface Application Schemes batch lists every application scheme label in the header metadata", "not checked: the batch is not compared with the Application Scheme of the plug-in objects (ST 2067-5's DescriptiveSchemeNotListed compares DM frameworks with the DescriptiveSchemes batch, not this one)"),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "The Application Schemes batch is present whenever there are application plug-ins", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Application Environment ID, when present, is an RFC 3986 URI", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Plug-in objects of one application environment share one Application Environment ID", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "An Application Plug-In Object carries the Req, E/Req and Best Effort properties of its extension", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Objects strongly referenced from an Application Plug-In Object are Application Referenced Objects", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Every Application Referenced Object carries Object Class", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Object Class of an Application Referenced Object is the class of the object it holds", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Base Class of an Application Referenced Object names the MXF superclass of the set it holds", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "Linked Application Plug-In Instance ID is the Instance ID of the plug-in object above it", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "An Application Referenced Object carries the Req, E/Req and Best Effort properties of its class", P3_AM),
    nc(&["9.7.4", "9.7.4", "9.7.4"], Shall, "No in-file weak references between plug-in instances of different schemes or environments, unless the scheme allows them", P3_AM),
    na(&["9.7.4", "9.7.4", "9.7.4"], Shall, "A scheme that allows other weak references defines how decoders handle unresolved ones", SPECS),
    // 9.7.5 Simple removal of application plug-ins
    na(&["9.7.5", "9.7.5", "9.7.5"], Shall, "To remove the plug-ins of one environment and scheme, a simple application removes all plug-ins with those values", PROCESS),
    na(&["9.7.5", "9.7.5", "9.7.5"], Shall, "To remove the plug-ins of one environment, a simple application removes all plug-ins with that environment ID", PROCESS),
    // 9.7.7 Use of the plug-in mechanism
    na(&["9.7.7", "9.7.7", "9.7.7"], Should, "Metadata of general interest is defined as MXF structural or descriptive metadata", SPECS),
    na(&["9.7.7", "9.7.7", "9.7.7"], Should, "Application-specific metadata is specified as plug-ins or another independently extensible method", SPECS),
    // 9.8.2 Generic UL for Descriptive Metadata Schemes
    nc(&["9.8.2", "9.8.2", "9.8.2"], Shall, "Descriptive Metadata Schemes are identified with the generic UL given", "not checked: the DescriptiveSchemes labels of the Preface are not compared with the generic DM scheme UL"),
    nc(&["9.8.2", "9.8.2", "9.8.2"], Shall, "Every Descriptive Metadata Scheme label is of the form defined there", "not checked: the DescriptiveSchemes labels of the Preface are not compared with the generic DM scheme UL"),
    // 9.8.3 Generic key for DM sets
    nc(&["9.8.3", "9.8.3", "9.8.3"], Shall, "Sets of descriptive metadata schemes use the generic DM set key", P3_KEYS),
    na(&["9.8.3", "9.8.3", "9.8.3"], Shall, "The scheme's specification defines its individual set keys", SPECS),
    // 9.8.4 ULs for abstract DM groups
    nc(&["9.8.4", "9.8.4", "9.8.4"], Shall, "Abstract descriptive metadata group ULs have the common label structure of the table", P3_KEYS),
    // 9.8.5 DM plug-in mechanism
    na(&["9.8.5", "9.8.5", "9.8.5"], Shall, "A DM Framework class is a concrete subclass of Descriptive Framework", SPECS),
    na(&["9.8.5", "9.8.5", "9.8.5"], Shall, "Each DM Framework class has one or more metadata properties", SPECS),
    na(&["9.8.5", "9.8.5", "9.8.5"], Shall, "A DM Object class is a concrete subclass of Descriptive Object", SPECS),
    nc(&["9.8.5", "9.8.5", "9.8.5"], ShallNot, "No in-file weak references between different DM Framework instances", P3_DM),
    nc(&["9.8.5", "9.8.5", "9.8.5"], Shall, "The DM Segment's Application Environment ID, when present, is an RFC 3986 URI", P3_DM),
    nc(&["9.8.5", "9.8.5", "9.8.5"], Shall, "A DM Framework is strongly referenced, directly or not, from a DM Segment's DM Framework", P3_DM),
    nc(&["9.8.5", "9.8.5", "9.8.5"], Shall, "A DM Segment is referenced from a DM Track of a Material, top-level or lower-level Source Package", P3_DM),
    nm(&["9.8.5", "9.8.5", "9.8.5"], Shall, "Metadata on a Material Package DM Track describes the content as presented", MEANING),
    nm(&["9.8.5", "9.8.5", "9.8.5"], Shall, "Metadata on a top-level File Package DM Track describes the essence of its containers", MEANING),
    nm(&["9.8.5", "9.8.5", "9.8.5"], Shall, "Metadata on a lower-level Source Package DM Track describes that package's content", MEANING),
    nc(&["9.8.5", "9.8.5", "9.8.5"], Shall, "A DM Track holding framework-wide metadata either spans the whole package or is a Static Track", P3_DM),
    nc(&["9.8.5", "9.8.5", "9.8.5"], Shall, "Such a DM Track that does not span the package is a Static Track", P3_DM),
    // 9.8.6 Simple DM plug-in removal
    nc(&["9.8.6", "9.8.6", "9.8.6"], Shall, "Linked DM plug-in IDs, when present, weakly reference the DM Segment that holds the object", P3_DM),
    nc(&["9.8.6", "9.8.6", "9.8.6"], Shall, "Their value is the DM Segment's Descriptive Metadata Plug-In ID", P3_DM),
    nc(&["9.8.6", "9.8.6", "9.8.6"], Shall, "When a DM Segment has a Plug-In ID, its framework and objects carry the linked plug-in IDs", P3_DM),
    nc(&["9.8.6", "9.8.6", "9.8.6"], Shall, "The linked plug-in IDs equal the DM Segment's Plug-In ID", P3_DM),
    nc(&["9.8.6", "9.8.6", "9.8.6"], Shall, "Each Descriptive Metadata Plug-In ID is unique within the header metadata", P3_DM),
    nc(&["9.8.6", "9.8.6", "9.8.6"], Shall, "A DM Segment with a Plug-In ID also carries Descriptive Metadata Scheme", P3_DM),
    part(&["9.8.6", "9.8.6", "9.8.6"], Shall, "A DM Segment's Descriptive Metadata Scheme is a label of the Preface DM Schemes batch for its framework", "ST 2067-5's DescriptiveSchemeNotListed requires a private scheme's framework to be named in the Preface DescriptiveSchemes; the DM Segment's own Descriptive Metadata Scheme item is not read", &["ST2067-5/DescriptiveSchemeNotListed"]),
    nc(&["9.8.6", "9.8.6", "9.8.6"], Should, "Encoders use 2-byte local tags and give every DM Segment a Plug-In ID", P3_DM),
    // 9.9 Start Timecode values (Amendment 2)
    nc(&["", "9.9", "9.9"], Should, "A Source Package timecode Start Timecode equals the system element timecode of its first content package", ESSENCE),
    nc(&["", "9.9", "9.9"], Shall, "Without a valid system element timecode the Source Package Start Timecode is free", "not checked: says when the value is unconstrained; that needs the system element in the essence, which imferno does not read"),
    nc(&["", "9.9", "9.9"], Should, "A Material Package Start Timecode equals the essence timecode at the matching content package", ESSENCE),
    // 10 Essence containers
    nc(&["10", "10", "10"], Shall, "A partition holds no essence or one segment of a single essence container", "not checked: the essence elements of a partition are not compared with its BodySID (ST 2067-5's PartitionMixedContent and InterleavedEssenceContainers cover IMF's stricter layout in part)"),
    // 10.1
    na(&["10.1", "10.1", "10.1"], Shall, "Essence container specifications meet the criteria of 10.2 and 10.3", SPECS),
    na(&["10.1", "10.1", "10.1"], Shall, "An essence container specification may say how index tables and the descriptor are used", SPECS),
    // 10.2 Technical requirements for essence containers
    part(&["10.2", "10.2", "10.2"], Shall, "An essence container is a sequence of KLV packets", "KlvLengthOverrun walks the KLV items of each partition and reports one that runs past the next partition; bytes that are not KLV stop the walk without a report", &["KlvLengthOverrun"]),
    nc(&["10.2", "10.2", "10.2"], Shall, "Each essence KLV packet follows ST 336 and its key is publicly registered", "not checked: essence element keys are not compared with the SMPTE registers"),
    na(&["10.2", "10.2", "10.2"], Shall, "An essence container is formed by one or more KLV packets", DEF),
    na(&["10.2", "10.2", "10.2"], Shall, "The container specification limits the coding of the KLV length", SPECS),
    na(&["10.2", "10.2", "10.2"], Shall, "The container specification defines the byte order", SPECS),
    na(&["10.2", "10.2", "10.2"], Shall, "The container specification gives the byte order of multi-byte values", SPECS),
    na(&["10.2", "10.2", "10.2"], Shall, "Containers for streaming patterns can be interleaved or multiplexed by partitions", SPECS),
    na(&["10.2", "10.2", "10.2"], Should, "The interleave period is the shortest usable picture period, typically a frame", SPECS),
    na(&["10.2", "10.2", "10.2"], Should, "Packets of one interleave period carry essence of about the same timing", SPECS),
    part(&["10.2", "10.2", "10.2"], Shall, "The container specification has a registered UL, used in the partition pack, descriptor and Preface", "the partition pack and Preface batches are checked to hold the File Descriptor's label (PartitionEssenceContainersIncomplete, PrefaceEssenceContainersIncomplete); for IMF Track Files ST 2067-5's EssenceContainerLabelMismatch also compares the label with the essence elements; that the UL is registered is not checked", &["PartitionEssenceContainersIncomplete", "PrefaceEssenceContainersIncomplete", "ST2067-5/EssenceContainerLabelMismatch"]),
    na(&["10.2", "10.2", "10.2"], Shall, "The container specification names the descriptor sets that describe its payload", SPECS),
    na(&["10.2", "10.2", "10.2"], Should, "The container specification defines how index tables are used", SPECS),
    na(&["10.2", "10.2", "10.2"], Shall, "The container specification defines how unique track numbers are made", SPECS),
    // 10.3
    na(&["10.3", "10.3", "10.3"], Should, "An essence container specification is a public standard of an accredited body", SPECS),
    // 10.5 Descriptors
    na(&["10.5", "10.5", "10.5"], Shall, "All descriptors derive from the Generic Descriptor", SPECS),
    na(&["10.5", "10.5", "10.5"], Shall, "Each derived descriptor defines its item designator, set key and properties", SPECS),
    // 10.5.1 File descriptors
    nc(&["10.5.1", "10.5.1", "10.5.1"], Shall, "Internal and external essence described by one File Package are identical", P3_EXTERNAL),
    nc(&["10.5.1", "10.5.1", "10.5.1"], Shall, "Several external essence files of one File Package hold identical essence", P3_EXTERNAL),
    nc(&["10.5.1", "10.5.1", "10.5.1"], Shall, "Descriptor property values match the essence in the essence container", "not checked as a whole: imferno does not read the essence for this; a few plug-in rules compare some descriptor items with the essence (JPEG 2000 codestreams, IAB frames)"),
    nc(&["10.5.1", "10.5.1", "10.5.1"], Shall, "Descriptor property values match the essence in files the Network Locators name", P3_EXTERNAL),
    part(&["10.5.1", "10.5.1", "10.5.1"], Shall, "For internal essence the Essence Container item is the UL of the container used in the file", "for IMF Track Files ST 2067-5's EssenceContainerLabelMismatch compares the essence elements with the one label of the header partition pack, and that label with the File Descriptor's; the File Descriptor's label itself is compared with the essence only through that chain, and not when the partition pack lists several labels", &["ST2067-5/EssenceContainerLabelMismatch"]),
    nc(&["10.5.1", "10.5.1", "10.5.1"], Should, "For external essence only, the Essence Container item names the external file format", P3_EXTERNAL),
    nc(&["10.5.1", "10.5.1", "10.5.1"], Shall, "When the external file format is unknown, the Essence Container item is the unknown-format UL", P3_EXTERNAL),
    nc(&["10.5.1", "10.5.1", "10.5.1"], Shall, "External essence files of mixed formats give the unknown-format UL", P3_EXTERNAL),
    // 10.5.2 Physical descriptors
    nc(&["10.5.2", "10.5.2", "10.5.2"], Shall, "A Physical Package describes external essence on media named by its Locators", "not checked: Physical Packages are not checked for Locators"),
    nm(&["10.5.2", "10.5.2", "10.5.2"], Should, "Physical descriptors carry basic information about the media and essence", "which information is basic, and whether it is about the media, is not something the file says"),
    nm(&["10.5.2", "10.5.2", "10.5.2"], Shall, "The media named by a Physical Package's Locators matches its Physical Descriptor", "the physical media are not delivered with the file"),
    nm(&["10.5.2", "10.5.2", "10.5.2"], Shall, "Several external essence instances of one Physical Package are identical", "the physical media are not delivered with the file"),
    // 10.5.3 Locators
    na(&["10.5.3", "10.5.3", "10.5.3"], Shall, "Applications recognise external essence by the presence of Locators", READERS),
    na(&["10.5.3", "10.5.3", "10.5.3"], Should, "Applications have a defined behaviour when external essence cannot be reached", READERS),
    na(&["10.5.3", "10.5.3", "10.5.3"], Shall, "Decoders try several Locators in the order of the reference array", READERS),
    nc(&["10.5.3", "10.5.3", "10.5.3"], Shall, "Locators sit only in descriptors referenced directly from a Source Package", "not checked: ST 2067-5's LocatorPresent reports Locators in IMF Track Files as a should, but where in the descriptors they sit is not checked"),
    nc(&["10.5.3", "10.5.3", "10.5.3"], ShallNot, "No Locators in descriptors referenced from a Multiple Descriptor", "not checked: ST 2067-5's LocatorPresent reports Locators in IMF Track Files as a should, but where in the descriptors they sit is not checked"),
    // 10.5.4 Extending descriptors
    na(&["10.5.4", "10.5.4", "10.5.4"], Shall, "Extension method 1 takes the existing descriptor's properties and adds new ones", SPECS),
    na(&["10.5.4", "10.5.4", "10.5.4"], Shall, "Method 1 defines a new KLV key", SPECS),
    na(&["10.5.4", "10.5.4", "10.5.4"], Shall, "Method 1 is used for new Req, E/Req or D/Req properties of a single descriptor", SPECS),
    na(&["10.5.4", "10.5.4", "10.5.4"], Shall, "Extension method 2 adds only optional properties to the existing descriptor", SPECS),
    na(&["10.5.4", "10.5.4", "10.5.4"], ShallNot, "Method 2 assigns no new KLV key", SPECS),
    na(&["10.5.4", "10.5.4", "10.5.4"], Shall, "Method 2 is used only when the new properties belong to a single descriptor", SPECS),
    na(&["10.5.4", "10.5.4", "10.5.4"], Shall, "Method 3 names the descriptors that can reference the new sub-descriptor", SPECS),
    na(&["10.5.4", "10.5.4", "10.5.4"], Shall, "Method 3 is used when the extension applies to several descriptors", SPECS),
    nc(&["10.5.4", "10.5.4", "10.5.4"], Shall, "A SubDescriptors property references one or more sub-descriptors", "not checked: an empty SubDescriptors array is not reported"),
    nc(&["10.5.4", "10.5.4", "10.5.4"], ShallNot, "Encoders write no SubDescriptors property that references nothing", "not checked: an empty SubDescriptors array is not reported"),
    // 10.6 Interleaved essence containers
    na(&["10.6", "10.6", "10.6"], Shall, "Defines an interleaved essence container as groups of elements of one or more container specifications", DEF),
    // 11.1 Index tables: general
    part(&["11.1", "11.1", "11.1"], Should, "Index tables are used wherever they can be", P4_INDEX_FOUND, &["ST2067-5/IndexTablesIncomplete"]),
    sum(&["11.1", "11.1", "11.1"], Shall, "Index tables that are used follow this clause", &["11"]),
    nc(&["11.1", "11.1", "11.1"], Shall, "When external non-MXF essence is indexed, Stream Offset is the byte offset from the first essence byte of that file", P4_EXTERNAL),
    part(&["11.1", "11.1", "11.1"], Shall, "An index table indexes one essence container", "the (IndexSID, BodySID) of every index table segment has to be a pair the Essence Container Data gives, which holds one BodySID per IndexSID in an IMF Track File; checked when the sets give both values", &["EssenceContainerDataIndexSidMismatch"]),
    na(&["11.1", "11.1", "11.1"], Shall, "An index table indexes the edit units of stored essence of its container", DEF),
    // 11.1.4 Index entries, slices and delta entries
    nc(&["11.1.4", "11.1.4", "11.1.4"], Shall, "Frame-wrapped: each index entry points at the key of the first element of its edit unit", "not checked: the Stream Offsets of index entries are not compared with the essence elements of the file"),
    nc(&["11.1.4", "11.1.4", "11.1.4"], Shall, "Clip-wrapped: each index entry points at the start of an edit unit, not counting the KL of the container", "not checked: the Stream Offsets of index entries are not compared with the essence (ST 2067-201:2026 asks the opposite of IAB Track Files, counting the KL, and checks that there)"),
    nc(&["11.1.4", "11.1.4", "11.1.4"], Shall, "Custom-wrapped in superframes: each index entry points at the start of an edit unit, not counting the KL of the superframe content package", "not checked: the Stream Offsets of index entries are not compared with the essence elements of the file"),
    nc(&["11.1.4", "11.1.4", "11.1.4"], Shall, "Custom-wrapped in subframes: each index entry points at the key of the first KLV packet of the first element of its edit unit", "not checked: the Stream Offsets of index entries are not compared with the essence elements of the file"),
    na(&["11.1.4", "11.1.4", "11.1.4"], Shall, "Consecutive index entries of a segment are one edit unit apart", DEF),
    nc(&["11.1.4", "11.1.4", "11.1.4"], Shall, "A slice starts with zero or more indexed CBE elements and ends with one VBE element or the end of the edit unit", P4_INDEX),
    nc(&["11.1.4", "11.1.4", "11.1.4"], Should, "No slices when the only VBE element is the last element", P4_INDEX),
    na(&["11.1.4", "11.1.4", "11.1.4"], Shall, "Slice zero starts where the edit unit starts", DEF),
    nc(&["11.1.4", "11.1.4", "11.1.4"], Shall, "There is one delta entry per indexed element of the essence container", P4_INDEX),
    nc(&["11.1.4", "11.1.4", "11.1.4"], Shall, "An element of varying size (such as 525-line audio) is padded to one size to count as CBE", P4_INDEX),
    nc(&["11.1.4", "11.1.4", "11.1.4"], Shall, "Otherwise such an element is VBE and the next indexed element starts a new slice", P4_INDEX),
    na(&["11.1.4", "11.1.4", "11.1.4"], Shall, "The essence type of a delta entry is found from the element's key", READERS),
    na(&["11.1.4", "11.1.4", "11.1.4"], Shall, "Decoders find which elements are indexed by comparing element offsets with the index entry", READERS),
    na(&["11.1.4", "11.1.4", "11.1.4"], Shall, "Decoders take an element at an offset the index entry gives as indexed", READERS),
    na(&["11.1.4", "11.1.4", "11.1.4"], Shall, "Decoders take other elements as not indexed", READERS),
    nc(&["11.1.4", "11.1.4", "11.1.4"], Shall, "A given delta entry stands for the same element or fill item in every segment for the whole container", P4_INDEX),
    // 11.1.5 Indexing of streams without edit units
    nc(&["11.1.5", "11.1.5", "11.1.5"], Shall, "A stream without a fixed edit unit (such as DVB subtitles) is indexed as a VBE element", P4_INDEX),
    // 11.1.7 Empty essence elements
    nc(&["11.1.7", "11.1.7", "11.1.7"], Shall, "Empty essence elements are indexed like any other", P4_INDEX),
    // 11.1.9 Constant size essence
    part(&["11.1.9", "11.1.9", "11.1.9"], Shall, "Without an index entry array (one edit unit size), Edit Unit Byte Count is the edit unit size and Index Duration 0 or the container's edit unit count", "for uncompressed PCM audio the Index Duration of a segment from edit unit 0 is compared with the edit units of the essence container (its value bytes divided by the Edit Unit Byte Count), unless the index table is split over segments that start later (§11.2.1 item 3; not settled); ST 2067-5 compares the Edit Unit Byte Count with the essence of IMF audio files that are not PCM (AudioIndexNotVariable) and, for PCM and frame-wrapped files, the edit units it gives with the Sequence Durations (DurationNotAccurate); picture and data files are compared only through their durations", &["CbrIndexDurationMismatch", "ST2067-5/AudioIndexNotVariable", "ST2067-5/DurationNotAccurate"]),
    nc(&["11.1.9", "11.1.9", "11.1.9"], Shall, "Without an index entry array (first edit unit of another size), two index table segments share one partition", P4_INDEX),
    nc(&["11.1.9", "11.1.9", "11.1.9"], Shall, "Then the first segment gives the first edit unit's size with Index Duration 1", P4_INDEX),
    nc(&["11.1.9", "11.1.9", "11.1.9"], Shall, "And the second gives the second edit unit's size, Index Start Position 1 and Index Duration 0 or the full count", P4_INDEX),
    na(&["11.1.9", "11.1.9", "11.1.9"], Shall, "Essence container specifications say whether edit units are of constant size and give the values", SPECS),
    part(&["11.1.9", "11.1.9", "11.1.9"], Shall, "Every copy of such a constant-size index table segment has the same values", "checked on the segments with an Edit Unit Byte Count and no Index Entry Array that the walk of the partitions finds: copies of one IndexSID and Index Start Position are compared for Edit Unit Byte Count only (Index Duration may be 0 in one copy and the full count in another, both allowed by §11.1.9; the Index Edit Rate is checked against the track); copies in Open or Incomplete partitions are not compared; segments with BER local lengths are not read", &["CbrIndexSegmentCopiesDiffer"]),
    na(&["11.1.9", "11.1.9", "11.1.9"], Shall, "An Edit Unit Byte Count of zero means edit units vary in size and the index entry array gives them", DEF),
    // 11.2 Index table structure
    na(&["11.2", "11.2", "11.2"], Shall, "Readers look up an element's byte offset from its index position", READERS),
    na(&["11.2", "11.2", "11.2"], Shall, "A complete index table is made of one or more index table segments", DEF),
    nc(&["11.2", "11.2", "11.2"], Should, "An index entry array over 65535 bytes is split into segments that fit 2-byte length encoding", P4_INDEX),
    // 11.2.1 Index table segments and partitions
    part(&["11.2.1", "11.2.1", "11.2.1"], Shall, "Every index table segment gives its IndexSID and the BodySID it indexes", P2_FOUND, &["IndexSegmentStreamIdMissing"]),
    nc(&["11.2.1", "11.2.1", "11.2.1"], Should, "Complete index tables are put in the header and/or footer partition", "not checked (ST 2067-5 has IMF index tables in body partitions of their own instead)"),
    part(&["11.2.1", "11.2.1", "11.2.1"], Shall, "Repeated index entries for one edit unit give identical byte offsets", "the Stream Offsets that segments of one IndexSID give for the same edit unit are compared (at most 20 000 000 entries and pairs of segments per file); slice offsets are not read, and segments with BER local lengths are not read", &["IndexRepeatOffsetMismatch"]),
    part(&["11.2.1", "11.2.1", "11.2.1"], Shall, "The start positions of consecutive index table segments increase so that segments do not overlap", "checked within each partition, per IndexSID: a segment that starts before the one before it ends is reported; across partitions an overlap is taken as a repetition of the table (IndexRepeatBeforeComplete); segments whose extent is not known (no Index Start Position, an Index Duration that is not above 0 without an Edit Unit Byte Count) are left out", &["IndexSegmentsOverlap"]),
    part(&["11.2.1", "11.2.1", "11.2.1"], Shall, "A repeated index table starts only after the previous one is complete", "a segment that indexes edit units no earlier segment did, after a segment that only repeats edit units already indexed, is reported as a Warning (contested: item 1 lets a segment be repeated on its own); the segments of one partition that repeat and then go on accumulate the table and are not reported; nothing is reported when a segment could not be read; whether the table indexes every edit unit of the essence is ST 2067-5 IndexTablesIncomplete", &["IndexRepeatBeforeComplete"]),
    part(&["11.2.1", "11.2.1", "11.2.1"], Shall, "A repetition of an index table starts in a new partition", "a repetition inside the partition of the segments it repeats overlaps them there, which is reported per IndexSID; segments whose extent is not known are left out", &["IndexSegmentsOverlap"]),
    // 11.2.2 Index table segment key and length encoding
    nc(&["11.2.2", "11.2.2", "11.2.2"], Shall, "An index table segment is keyed by a 16-byte SMPTE UL", "not checked: an index table segment is recognised by its key, so one with another key is not read as a segment and not reported"),
    nc(&["11.2.2", "11.2.2", "11.2.2"], Shall, "The index table segment key is the one Table 25 gives", "not checked: an index table segment is recognised by its key, so one with another key is not read as a segment and not reported"),
    nc(&["11.2.2", "11.2.2", "11.2.2"], Shall, "Segments whose item values all fit 65535 bytes use 2-byte local lengths", "not checked: the length encoding of the local set (byte 6 of the key) is not compared with the item sizes"),
    nc(&["11.2.2", "11.2.2", "11.2.2"], Shall, "Segments with an item value over 65535 bytes use BER local lengths", "not checked: the length encoding of the local set (byte 6 of the key) is not compared with the item sizes"),
    // 11.2.3 Index Table Segment
    part(&["11.2.3", "11.2.3", "11.2.3"], Shall, "An index table segment has the items of Table 26", "the Req items are looked for by their static local tags on the segments the walk of the partitions finds: Instance UID, Index Edit Rate, Index Start Position and Index Duration (IndexSegmentItemMissing), IndexSID and BodySID (IndexSegmentStreamIdMissing); D/Req items an encoder may leave out are not, and segments with BER local lengths are not read", &["IndexSegmentItemMissing", "IndexSegmentStreamIdMissing"]),
    part(&["11.2.3", "11.2.3", "11.2.3"], Shall, "With an Edit Unit Byte Count of zero, Index Duration is the right non-zero value", "an Index Duration that is not above 0, or that differs from the entry count of the segment's Index Entry Array (when the array holds the count it declares), is reported; segments with BER local lengths are not read", &["IndexDurationMismatch"]),
    part(&["11.2.3", "11.2.3", "11.2.3"], Shall, "All index table segments of one partition have the same IndexSID", "every segment of a partition is compared with the IndexSID of its partition pack, which makes them equal; checked on the partitions found", &["PartitionIndexSidMismatch"]),
    part(&["11.2.3", "11.2.3", "11.2.3"], Shall, "The segments of one IndexSID have the same BodySID, Slice Count and Delta Entry Array", "the BodySID of each segment has to be the one the Essence Container Data pairs with its IndexSID; Slice Count and the Delta Entry Array are not compared", &["EssenceContainerDataIndexSidMismatch"]),
    part(&["11.2.3", "11.2.3", "11.2.3"], Shall, "The Index Edit Rate of a segment equals the Edit Rate of every track it indexes", "compared with the Edit Rate of the Essence Track of the top-level File Package only (the Timecode Track and the Material Package tracks are not compared); IAB Track Files are checked by ST 2067-201's IndexEditRateMismatch instead", &["IndexEditRateNotTrackEditRate", "ST2067-201/IndexEditRateMismatch"]),
    part(&["11.2.3", "11.2.3", "11.2.3"], Shall, "Index table segments with one IndexSID have one Edit Rate", "follows where every segment is compared with the Essence Track's Edit Rate (see the row above); when that Edit Rate cannot be read, the segments of each IndexSID are compared with each other (not on IAB Track Files)", &["IndexEditRateNotTrackEditRate", "ST2067-201/IndexEditRateMismatch", "IndexEditRatesDiffer"]),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "The first index entry of a segment is for the edit unit at its Index Start Position", P4_INDEX),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "PosTableCount gives how many elements have fractional positions", P4_INDEX),
    na(&["11.2.3", "11.2.3", "11.2.3"], Shall, "Readers add ExtStartOffset to index offsets to find essence in an external file", READERS),
    na(&["11.2.3", "11.2.3", "11.2.3"], ShallNot, "Readers do not use ExtStartOffset for essence inside the MXF file", READERS),
    nc(&["11.2.3", "", ""], Shall, "In VBE essence, VBEByteCount counts the bytes of the last indexed edit unit after its last indexed byte", P4_INDEX),
    na(&["11.2.3", "", ""], Shall, "VBEByteCount has the same meaning for an external VBE essence file", DEF),
    nc(&["", "11.2.3", "11.2.3"], Shall, "VBEByteCount, when present, is the byte count of the last element of the last indexed edit unit", P4_INDEX),
    na(&["", "11.2.3", "11.2.3"], Shall, "VBEByteCount has that meaning for internal and for external essence", DEF),
    na(&["11.2.3", "11.2.3", "11.2.3"], ShallNot, "Readers do not use VBEByteCount for CBE essence", READERS),
    nc(&["", "11.2.3", "11.2.3"], Shall, "Single Index Location is true only when all segments of a complete index table are in one partition", P4_INDEX),
    nc(&["", "11.2.3", "11.2.3"], Shall, "Single Essence Location is true only when all essence containers are in one partition", "not checked: the item is not compared with the partitions of the file"),
    nc(&["", "11.2.3", "11.2.3"], Shall, "Forward Index Direction is true only when the complete index table comes before the essence it indexes", P4_INDEX),
    nc(&["", "11.2.3", "11.2.3"], Shall, "Single Index Location and Forward Index Direction are left out of sparse or partial index tables", P4_INDEX),
    nm(&["", "11.2.3", "11.2.3"], Shall, "An encoder that cannot vouch for those three flags leaves them out", "whether the encoder could vouch for a value is not in the files (a wrong value is the rows above)"),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "The Delta Entry Array starts with the entry count and the entry length, 4 bytes each", P4_INDEX),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "Each delta entry is laid out as Table 27 gives", P4_INDEX),
    na(&["11.2.3", "11.2.3", "11.2.3"], Shall, "A negative PosTableIndex tells readers to use the index entry's Temporal Offset", READERS),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "An element with a positive PosTableIndex has a fractional offset in the PosTable", P4_INDEX),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "An element with PosTableIndex zero is neither reordered nor offset", ESSENCE),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "Empty essence elements have PosTableIndex zero", P4_INDEX),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "The Index Entry Array starts with the entry count and the entry length (which depends on the slice count), 4 bytes each", P4_INDEX),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "The slice count is the same in all segments of an index table", P4_INDEX),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "Each index entry is laid out as Table 28 gives", P4_INDEX),
    na(&["11.2.3", "11.2.3", "11.2.3"], Shall, "Readers apply Temporal Offset only to elements whose PosTableIndex is -1", READERS),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "Temporal Offset is zero when the elements are not reordered", ESSENCE),
    na(&["11.2.3", "11.2.3", "11.2.3"], Shall, "Readers apply Key-Frame Offset only for predictive coding", READERS),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "The Random Access flag is set on edit units that are random access points", ESSENCE),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "The Sequence Header flag is set on edit units with an MPEG sequence header", ESSENCE),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "The Sequence Header flag is clear on edit units without one, or when the coding has none", ESSENCE),
    part(&["11.2.3", "11.2.3", "11.2.3"], Shall, "The prediction flags are zero when the coding has no inter-frame prediction", "checked when every essence container label of the header partition pack names a coding without inter-frame prediction (JPEG 2000, ACES, ProRes, FFV1, PCM audio, IAB, timed text): an index entry with bit 5 or bit 4 of its Flags set is reported; other codings, and encrypted essence, are not checked", &["IndexPredictionFlags"]),
    nc(&["11.2.3", "11.2.3", "11.2.3"], Shall, "PosTable offsets are at most one in magnitude", P4_INDEX),
    // 11.3 Partial and sparse index tables
    nm(&["11.3", "11.3", "11.3"], Should, "Sparse or partial index tables are used only after weighing their limits", "concerns the application's judgement, which is not in the files"),
    nc(&["11.3", "11.3", "11.3"], ShallNot, "A sparse or partial index table of reordered essence has no PosTableIndex -1, unless its entries alone resolve the reordering", P4_INDEX),
    // 11.5.1 BodySID and IndexSID non-zero
    part(&["11.5.1", "11.5.1", "11.5.1"], Shall, "Internal essence with an IndexSID has an index table", P4_INDEX_FOUND, &["ST2067-5/IndexTablesIncomplete"]),
    part(&["11.5.1", "11.5.1", "11.5.1"], Shall, "That index table indexes the internal essence from its first byte", "ST 2067-5 reports edit units from 0 up to the last indexed one that no segment indexes; that the first index entry's Stream Offset is the start of the essence is not checked", &["ST2067-5/IndexTablesIncomplete"]),
    // 11.5.2 External essence
    nc(&["11.5.2", "11.5.2", "11.5.2"], Shall, "External essence with an IndexSID has an index table", P4_EXTERNAL),
    nc(&["11.5.2", "11.5.2", "11.5.2"], Shall, "That index table indexes the external essence its top-level File Package describes", P4_EXTERNAL),
    na(&["11.5.2", "11.5.2", "11.5.2"], Shall, "Otherwise decoders find out by looking into the external essence file", READERS),
    // 11.5.2.1 External MXF essence
    nc(&["11.5.2.1", "11.5.2.1", "11.5.2.1"], Shall, "Indexing external MXF essence gives the values internal essence would, but BodySID zero", P4_EXTERNAL),
    nc(&["11.5.2.1", "11.5.2.1", "11.5.2.1"], Shall, "The external MXF file describes the container with a top-level File Package of the same Package ID, Edit Rates and Track IDs", P4_EXTERNAL),
    // 11.5.2.2 External non-MXF essence
    nc(&["11.5.2.2", "", ""], Shall, "The header of the external file is followed by the indexed essence bytes", P4_EXTERNAL),
    nc(&["11.5.2.2", "11.5.2.2", "11.5.2.2"], Shall, "The external essence bytes could stand as the value of a clip-wrapped MXF essence container", P4_EXTERNAL),
    nc(&["11.5.2.2", "11.5.2.2", "11.5.2.2"], Shall, "The encoder indexes the external bytes as if they were one clip-wrapped element", P4_EXTERNAL),
    nc(&["11.5.2.2", "", ""], Shall, "With a non-zero Edit Unit Byte Count and a header in the external file, ExtStartOffset is present and is the header size", P4_EXTERNAL),
    nc(&["11.5.2.2", "", ""], Should, "With no or a zero Edit Unit Byte Count, ExtStartOffset is the header size of the external file", P4_EXTERNAL),
    nc(&["", "11.5.2.2", "11.5.2.2"], Shall, "With a non-zero Edit Unit Byte Count and essence not at the start of the external file, ExtStartOffset is present and is where it starts", P4_EXTERNAL),
    na(&["", "11.5.2.2", "11.5.2.2"], Shall, "With a constant Edit Unit Byte Count, an edit unit's byte offset is ExtStartOffset plus the byte count times its number", DEF),
    nc(&["", "11.5.2.2", "11.5.2.2"], Shall, "With no or a zero Edit Unit Byte Count and essence not at the start of the external file, ExtStartOffset is where it starts", P4_EXTERNAL),
    na(&["11.5.2.2", "11.5.2.2", "11.5.2.2"], Shall, "An edit unit's byte offset in the external file is ExtStartOffset plus its Stream Offset", DEF),
    // 11.5.3 BodySID non-zero, IndexSID zero
    nc(&["11.5.3", "11.5.3", "11.5.3"], ShallNot, "Internal essence whose IndexSID is zero has no index table", "not checked: an index table of a container whose Essence Container Data gives IndexSID 0 is not looked for (ST 2067-5's EssenceContainerDataStreamIds reports the IndexSID 0 itself in an IMF Track File)"),
    // 11.5.4 BodySID zero, IndexSID zero
    nc(&["11.5.4", "11.5.4", "11.5.4"], Shall, "External essence with BodySID and IndexSID zero has no index table", P4_EXTERNAL),
    // 12 Random Index Pack
    part(&["12", "12", "12"], Shall, "The Random Index Pack is a defined-length pack of BodySID and byte offset pairs, one per partition", "the RIP rules check each pair's offset and BodySID against the partition there, and that partitions named by PreviousPartition are listed; a pack of another layout is not found as a RIP and is reported only as a missing RIP of a closed and complete IMF Track File (ST 2067-5)", &["RandomIndexPackOffset", "RandomIndexPackBodySid", "ST2067-5/RandomIndexPackMissing"]),
    part(&["12", "12", "12"], Shall, "A Random Index Pack follows the footer partition and is the last KLV item of the file", "the RIP is looked for at the end of the file only, so one elsewhere is reported as missing in a closed and complete IMF Track File (ST 2067-5); a RIP at the end but before the footer partition is not reported", &["ST2067-5/RandomIndexPackMissing"]),
    part(&["12", "12", "12"], Should, "Encoders write a Random Index Pack or a correct non-zero FooterPartition in the header partition pack", "ST 2067-5 requires the RIP in every closed and complete IMF Track File, which is checked; the FooterPartition alternative and Open files are not", &["ST2067-5/RandomIndexPackMissing"]),
    // 12.1 Random Index Pack key
    part(&["12.1", "12.1", "12.1"], Shall, "The Random Index Pack key is the UL given", "a pack with another key is not found as a RIP; that is reported only as a missing RIP of a closed and complete IMF Track File (ST 2067-5)", &["ST2067-5/RandomIndexPackMissing"]),
    // 12.2 Random Index Pack value
    part(&["12.2", "12.2", "12.2"], Shall, "The Random Index Pack value has the structure of Table 30", "each pair's byte offset and BodySID are checked against the partition pack there; the Overall Length at the end of the pack is used to find it, and a pack whose layout does not add up is not found and reported only as a missing RIP of a closed and complete IMF Track File", &["RandomIndexPackOffset", "RandomIndexPackBodySid", "ST2067-5/RandomIndexPackMissing"]),
    part(&["12.2", "12.2", "12.2"], Shall, "A file of N partitions has N pairs in its RIP", "a partition is found missing from the RIP only when the PreviousPartition of a listed partition names it; partitions no PreviousPartition names are not looked for", &["RandomIndexPackIncomplete"]),
    part(&["12.2", "12.2", "12.2"], Shall, "The RIP pairs are in ascending byte offset order, every partition indexed", "the order of the pairs whose offsets are partition packs is checked; a partition is found missing only when the PreviousPartition of a listed partition names it", &["RandomIndexPackOrder", "RandomIndexPackIncomplete"]),
    // A Root metadata sets
    na(&["A", "A", "A"], Shall, "Adding Req, E/Req, D/Req or Best Effort properties needs a new group UL, that is a new set", SPECS),
    // A.1 Interchange Object
    nc(&["A.1", "A.1", "A.1"], Shall, "Interchange Object is an abstract class", P3_ABSTRACT),
    part(&["A.1", "A.1", "A.1"], Shall, "Strong references address sets by their Instance UID", "StrongReferenceTargetMissing reports a strong reference that names no set's Instance UID, in the header metadata of the header and footer partitions; repeated header metadata in body partitions is not read", &["StrongReferenceTargetMissing"]),
    part(&["A.1", "A.1", "A.1"], Shall, "A Generation UID, when present, names an Identification set of the same header metadata", "ST 2067-5's GenerationIdNotResolved checks it on the header metadata imferno reads (the footer copy, else the header); other copies are not read", &["ST2067-5/GenerationIdNotResolved"]),
    nc(&["A.1", "A.1", "A.1"], Shall, "Object Class, when present, names the subclass encoded in the set", "not checked: the Object Class item is not compared with the set's key"),
    nc(&["A.1", "A.1", "A.1"], Shall, "Object Class is used only as other normative parts allow", "not checked: Object Class is not read"),
    nc(&["A.1", "A.1", "A.1"], Shall, "An Application Plug-In batch, when present, references one or more plug-in objects", P3_AM),
    nc(&["A.1", "A.1", "A.1"], Shall, "With no plug-ins for the set, the Application Plug-In batch is left out", P3_AM),
    // A.2 Preface
    nc(&["A.2", "A.2", "A.2"], Shall, "The Preface Version is 259 (v1.3)", "not checked: the Preface Version is not read"),
    nc(&["A.2", "A.2", "A.2"], Shall, "Object Model Version, when present, is 1", "not checked: the Object Model Version is not read"),
    nc(&["", "A.2", "A.2"], Shall, "Is RIP Present, when present, says whether the file has a Random Index Pack", "not checked: the item is not compared with the presence of the RIP"),
    part(&["A.2", "A.2", "A.2"], Shall, "The Preface EssenceContainers batch holds the Essence Container of every File Descriptor of the top-level File Packages", "checked against the File Descriptors of the Track File's Essence Description; ULs are compared without the version byte, and in an encrypted Track File the batch is not compared", &["PrefaceEssenceContainersIncomplete"]),
    part(&["A.2", "A.2", "A.2"], Should, "The Preface EssenceContainers batch is complete where possible", "the same comparison as for a Closed partition, reported whatever the partition status; in an encrypted Track File the batch is not compared", &["PrefaceEssenceContainersIncomplete"]),
    nc(&["", "A.2", "A.2"], Shall, "Is RIP Present is left out when the encoder cannot vouch for it", "not checked: the item is not read"),
    part(&["A.2", "A.2", "A.2"], Shall, "In a Closed partition the Preface EssenceContainers batch is complete and correct", "the batch is checked to hold every top-level File Descriptor's label; that it lists no label for a container the file does not use is checked for IMF Track Files by ST 2067-5's EssenceContainerLabelMismatch only; in an encrypted Track File the batch is not compared", &["PrefaceEssenceContainersIncomplete", "ST2067-5/EssenceContainerLabelMismatch"]),
    // A.3 Identification
    nc(&["A.3", "A.3", "A.3"], ShallNot, "Identification sets carry no Generation UID", "not checked: ST 2067-5's GenerationIdMissing leaves Identification sets out, and one that carries a Generation UID is not reported"),
    // A.5 Essence Container Data (Amendment 2)
    nc(&["", "A.5", "A.5"], Shall, "Preceding Index Table, when present, says whether a complete index table precedes the essence", P3_FLAGS),
    nc(&["", "A.5", "A.5"], Shall, "Following Index Table, when present, says whether a complete index table follows the essence", P3_FLAGS),
    nc(&["", "A.5", "A.5"], Shall, "Is Sparse, when present, says whether the container has a sparse index table", P3_FLAGS),
    // A.5.1 Singular Partition Usage
    nc(&["", "A.5.1", "A.5.1"], Shall, "Singular Partition Usage is true only when no partition mixes essence with index segments", P3_FLAGS),
    nc(&["", "A.5.1", "A.5.1"], Shall, "Singular Partition Usage is false only when each essence partition holds its index segments and the footer none", P3_FLAGS),
    nc(&["", "A.5.1", "A.5.1"], ShallNot, "Singular Partition Usage is left out when neither layout holds or it is not known", P3_FLAGS),
    // B.1 Generic Package
    nc(&["B.1", "B.1", "B.1"], Shall, "Generic Package is an abstract class", P4_ABSTRACT),
    // B.2 Generic Descriptor
    na(&["B.2", "B.2", "B.2"], Shall, "Decoders use several Locators in the order given", READERS),
    nc(&["B.2", "B.2", "B.2"], Shall, "Generic Descriptor is an abstract class", P4_ABSTRACT),
    na(&["B.2", "B.2", "B.2"], Shall, "Generic Descriptor is the superclass of all descriptors", DEF),
    na(&["B.2", "B.2", "B.2"], Shall, "File Descriptor is a subclass of Generic Descriptor", DEF),
    na(&["B.2", "B.2", "B.2"], Shall, "Physical Descriptor is a subclass of Generic Descriptor", DEF),
    // B.3 Sub Descriptor
    nc(&["B.3", "B.3", "B.3"], Shall, "Sub Descriptor is an abstract class", P4_ABSTRACT),
    na(&["B.3", "B.3", "B.3"], Shall, "Sub Descriptor is the superclass of all concrete sub-descriptors", DEF),
    // B.4 Network Locator
    na(&["B.4", "B.4", "B.4"], Shall, "Decoders support the URL schemes of B.4.1 to B.4.3", READERS),
    na(&["B.4.1", "B.4.1", "B.4.1"], Shall, "A file:// URL is read as a fully qualified path per RFC 3986", READERS),
    na(&["B.4.1", "B.4.1", "B.4.1"], Shall, "Applications that support external essence support file://", READERS),
    na(&["B.4.2", "B.4.2", "B.4.2"], Shall, "An ftp:// URL is read as a file reached over FTP per RFC 3986", READERS),
    na(&["B.4.3", "B.4.3", "B.4.3"], Shall, "A string of no known scheme is read as a path relative to the MXF file", READERS),
    na(&["B.4.3", "B.4.3", "B.4.3"], Shall, "Applications that support external essence support relative URIs", READERS),
    nc(&["B.4.3", "B.4.3", "B.4.3"], Shall, "Every URI is well formed per RFC 3986", P4_URL),
    nc(&["B.4.4", "B.4.4", "B.4.4"], Shall, "A locator starting with file:// (any case) is a valid file-scheme URL", P4_URL),
    na(&["B.4.4", "B.4.4", "B.4.4"], Should, "Decoders try the other RFC 3986 schemes and report those they do not implement", READERS),
    na(&["B.4.4", "B.4.4", "B.4.4"], Should, "Decoders read a string of no RFC 3986 scheme as a plain path", READERS),
    // B.6 Generic Track
    part(&["B.6", "B.6", "B.6"], Shall, "Track ID is present and non-zero (table note, after B.7)", P2_HM_COPIES, &["TrackIdMissing", "TrackIdZero"]),
    nc(&["B.6", "B.6", "B.6"], Shall, "Generic Track is an abstract class", P4_ABSTRACT),
    part(&["B.6", "B.6", "B.6"], Should, "Track Number is zero on the essence tracks of the Material Package and lower-level Source Packages and on DM tracks", "checked on the header metadata of the header partition and of the footer partition; which Source Packages are lower-level is judged only when every package the Material Package essence tracks name is in the file", &["TrackNumberNotZero"]),
    na(&["B.6", "B.6", "B.6"], Should, "Readers treat a non-zero Track Number there as dark metadata", READERS),
    // B.7 Track
    part(&["B.7", "B.7", "B.7"], Shall, "Track ID identifies a track uniquely within its package", P2_HM_COPIES, &["PackageTrackIdNotUnique"]),
    part(&["B.7", "B.7", "B.7"], Shall, "Track ID is always encoded", P2_HM_COPIES, &["TrackIdMissing"]),
    na(&["B.7", "B.7", "B.7"], Shall, "Decoders take a missing Track ID as zero", READERS),
    part(&["B.7", "B.7", "B.7"], ShallNot, "Encoders do not write Track ID zero", P2_HM_COPIES, &["TrackIdZero"]),
    // B.8 Structural Component
    nc(&["B.8", "B.8", "B.8"], Shall, "Structural Component is an abstract class", P4_ABSTRACT),
    part(&["B.8", "B.8", "B.8"], Shall, "On a Timeline Track a Structural Component's Duration is Best Effort (-1 when unknown), so always encoded", P4_COPY, &["StructuralComponentDurationMissing"]),
    part(&["B.8", "B.8", "B.8"], Shall, "A Structural Component referenced from a Static Track has no Duration", P4_COPY, &["StaticTrackComponentDuration"]),
    // B.9 Sequence
    nc(&["B.9", "B.9", "B.9"], Shall, "The Sequence of an essence track holds only Source Clips and Fillers", "not checked: the kinds of components in a Sequence are not looked at"),
    nc(&["B.9", "B.9", "B.9"], Shall, "The Sequence of a timecode track holds only Timecode Components", "not checked: the kinds of components in a Sequence are not looked at"),
    nc(&["B.9", "B.9", "B.9"], Shall, "The Sequence of a DM track holds only DM Segments and DM Source Clips", P4_DM),
    part(&["B.9", "B.9", "B.9"], Shall, "On a Timeline Track a Sequence's Duration is the sum of its components' Durations", "checked on the header metadata imferno reads (the footer partition's copy when it has one, else the header partition's), not on other copies; not compared when a Duration is -1 (unknown) or missing", &["SequenceDurationMismatch"]),
    nc(&["B.9", "B.9", "B.9"], Shall, "On an Event Track a Sequence's Duration spans from the earliest to the latest end of its components", "not checked: Sequences of Event Tracks are not compared with their components"),
    // B.10 Source Clip
    nm(&["B.10", "B.10", "B.10"], Shall, "A Source Package ID of 32 zero bytes ends the source reference chain", "whether the chain is meant to end there, or goes on to a package not in the file, is not in the files"),
    nm(&["B.10", "B.10", "B.10"], Shall, "A Source Track ID of zero ends the source reference chain", "whether the chain is meant to end there, or goes on to a package not in the file, is not in the files"),
    nc(&["B.10", "B.10", "B.10"], Shall, "Start Position is present when the Source Clip references a Timeline or Event Track", "not checked: the track a Source Clip references is not looked up for its kind"),
    nc(&["B.10", "B.10", "B.10"], Shall, "Start Position is left out when the Source Clip references a Static Track", "not checked: the track a Source Clip references is not looked up for its kind"),
    // B.11 Filler
    nc(&["B.11", "B.11", "B.11"], Shall, "A Filler is referenced only from the Sequence of a Timeline Track", "not checked: Fillers on Event or Static Tracks are not reported"),
    nc(&["B.11", "B.11", "B.11"], Shall, "A Filler fills a span of a Timeline Track with no essence or DM", "not checked: a Source Clip that references nothing, where a Filler belongs, is not reported"),
    nc(&["B.11", "B.11", "B.11"], Shall, "A Filler's Duration is greater than 0", "not checked: a Filler with Duration 0 or less is not reported"),
    na(&["B.11", "B.11", "B.11"], Shall, "A Filler on a sound track plays as silence", PROCESS),
    na(&["B.11", "B.11", "B.11"], Should, "A Filler on a picture track plays as black", PROCESS),
    na(&["B.11", "B.11", "B.11"], Shall, "A Filler on a data track plays as blank data the application picks", PROCESS),
    // B.15 Timecode Track
    nc(&["B.15", "B.15", "B.15"], Shall, "With several timecode tracks in a package, exactly one has Track Number 1", "not checked: the Track Numbers of timecode tracks are not compared"),
    nc(&["B.15", "B.15", "B.15"], Shall, "The other timecode tracks have Track Number zero, when they have one", "not checked: the Track Numbers of timecode tracks are not compared"),
    // B.23 Source Clip (Sound), Amendment 1
    nc(&["", "B.23", "B.23"], ShallNot, "A Source Clip does not carry both Channel IDs and Mono Source Track IDs", "not checked: the Channel IDs and Mono Source Track IDs items are not read"),
    nc(&["", "B.23.1", "B.23.1"], Shall, "Channel IDs name one or two channels of the essence a top-level File Package describes", "not checked: the Channel IDs item is not read"),
    na(&["", "B.23.1", "B.23.1"], Shall, "Essence container specifications that use Channel IDs say what a Channel ID means for their essence", SPECS),
    nm(&["", "B.23.2", "B.23.2"], Shall, "Mono Source Track IDs name the single-channel tracks that were combined into this track", "which tracks were combined is history the files do not record beyond the item itself"),
    na(&["", "B.23.2", "B.23.2"], Shall, "Readers ignore Source Track ID when Mono Source Track IDs is present", READERS),
    // B.27 DM tracks
    nc(&["B.27", "B.27", "B.27"], ShallNot, "DM Source Clips and DM Segments on a DM Timeline Track do not overlap", P4_DM),
    na(&["B.27", "B.27", "B.27"], Shall, "A DM Static Track stands for a static event", DEF),
    part(&["B.27", "B.27", "B.27"], ShallNot, "DM Source Clips and DM Segments on a Static Track have no Duration", P4_COPY, &["StaticTrackDmComponentDuration"]),
    // B.29 Segment
    nc(&["B.29", "B.29", "B.29"], Shall, "Segment is an abstract class", P4_ABSTRACT),
    // B.30 Event
    nc(&["B.30", "B.30", "B.30"], Shall, "Event is an abstract class", P4_ABSTRACT),
    nc(&["B.30", "B.30", "B.30"], Shall, "A Comment Marker on an Event Track has an Event Start Position", P4_DM),
    nc(&["B.30", "B.30", "B.30"], Shall, "A Comment Marker on a Timeline or Static Track has no Event Start Position", P4_DM),
    // B.31 Comment Marker
    nc(&["B.31", "B.31", "B.31"], Shall, "Comment Marker is an abstract class", P4_ABSTRACT),
    // B.33 DM Source Clip
    nc(&["B.33", "B.33", "B.33"], Shall, "A DM Source Clip is referenced only from the Sequence of a Timeline Track", P4_DM),
    // B.34 Package Marker
    nc(&["B.34", "B.34", "B.34"], Shall, "Timebase Reference Track ID is the Track ID of the Material Package essence Timeline Track that references the Package Marker", "not checked: Package Marker objects are not read"),
    na(&["B.34", "B.34", "B.34"], Shall, "Package Mark In and Out are read on the timeline of that track", READERS),
    na(&["B.34", "B.34", "B.34"], Shall, "Playback starts at Package Mark In Position", PROCESS),
    na(&["B.34", "B.34", "B.34"], Shall, "Without it playback starts at the package's zero point", PROCESS),
    na(&["B.34", "B.34", "B.34"], Shall, "Playback stops before Package Mark Out Position", PROCESS),
    na(&["B.34", "B.34", "B.34"], Shall, "Without it playback stops at the package duration", PROCESS),
    // C.1 Application Object
    nc(&["C.1", "C.1", "C.1"], Shall, "Application Object is an abstract class", P3_ABSTRACT),
    // C.2 Application Plug-In Object
    nc(&["C.2", "C.2", "C.2"], Shall, "A plug-in that does not subclass the set it extends has that set's key as Object Class", P3_AM),
    nc(&["C.2", "C.2", "C.2"], Shall, "Property ULs or UUIDs added to a plug-in object are unique within it", P3_AM),
    nc(&["C.2", "C.2", "C.2"], Shall, "Added property ULs differ from the Req, Best Effort, D/Req and E/Req properties of the extended class", P3_AM),
    na(&["C.2", "C.2", "C.2"], Shall, "The scheme specification says how implementations treat a plug-in item that also appears in the set", SPECS),
    // C.3 Application Referenced Object
    nc(&["C.3", "C.3", "C.3"], Shall, "Property ULs or UUIDs of an Application Referenced Object are unique within it", P3_AM),
    // D.1 Descriptive Framework
    nc(&["D.1", "D.1", "D.1"], Shall, "Descriptive Framework is an abstract class", P3_ABSTRACT),
    na(&["D.1", "D.1", "D.1"], Shall, "Descriptive Framework is the superclass of every DM Framework", DEF),
    // D.2 Descriptive Object
    nc(&["D.2", "D.2", "D.2"], Shall, "Descriptive Object is an abstract class", P3_ABSTRACT),
    na(&["D.2", "D.2", "D.2"], Shall, "Descriptive Object is the superclass of every DM set", DEF),
    // E.1 Material Package
    na(&["E.1", "E.1", "E.1"], Shall, "Material Package is a subclass of Generic Package", DEF),
    sum(&["E.1", "E.1", "E.1"], Shall, "A Material Package meets the constraints of 9.5.3", &["9.5.3"]),
    part(&["E.1", "E.1", "E.1"], Should, "Every track of a Material Package has Track Number 0", "the essence tracks are reported under Annex B.6 (TrackNumberNotZero), the other tracks under E.1 (MaterialPackageTrackNumberNotZero); Track Number 1 on one of several timecode tracks is left to B.15; checked on the header metadata of the header partition and of the footer partition", &["TrackNumberNotZero", "MaterialPackageTrackNumberNotZero"]),
    // E.2 Source Package
    na(&["E.2", "E.2", "E.2"], Shall, "Source Package is a subclass of Generic Package", DEF),
    sum(&["E.2", "E.2", "E.2"], Shall, "A Source Package meets the constraints of 9.5.6", &["9.5.6"]),
    // E.3 File Package
    nc(&["E.3", "E.3", "E.3"], Shall, "A File Package has the structure E.2 gives a Source Package", "not checked: the items of a File Package are not compared with E.2 (its Descriptor item is SourcePackageDescriptorMissing, §9.5.4)"),
    part(&["E.3", "E.3", "E.3"], Shall, "A File Package that a Material Package references is tied to an essence container", "ST 2067-5's EssenceContainerDataNotSingle checks, for IMF Track Files, the one Essence Container Data and that its Linked Package UID is the top-level File Package; other files are not checked", &["ST2067-5/EssenceContainerDataNotSingle"]),
    nm(&["E.3", "E.3", "E.3"], Shall, "Lower-level File Packages carry only historical annotation", MEANING),
    nc(&["E.3", "E.3", "E.3"], Shall, "A File Package has one File Descriptor and no Physical Descriptor", "not checked: the kind of descriptor a File Package references is not checked"),
    // E.4 Physical Package
    nc(&["E.4", "E.4", "E.4"], Shall, "A Physical Package has the structure E.2 gives a Source Package", "not checked: the items of a Physical Package are not compared with E.2"),
    nc(&["E.4", "E.4", "E.4"], ShallNot, "No essence container is tied to a Physical Package", "not checked: no rule reports Essence Container Data that links a Physical Package"),
    nc(&["E.4", "E.4", "E.4"], Shall, "A Physical Package has one Physical Descriptor and no File Descriptor", "not checked: the kind of descriptor a Physical Package references is not checked"),
    // E.5 Package hierarchy
    nc(&["E.5", "E.5", "E.5"], Shall, "A Material Package references only top-level Source Packages", "not checked as such: the Source Packages the Material Package references are taken to be the top-level ones"),
    part(&["E.5", "E.5", "E.5"], Shall, "Essence Container Data is described by a top-level File Package", "ST 2067-5's EssenceContainerDataNotSingle checks, for IMF Track Files, that the one Essence Container Data links the top-level File Package; other files are not checked", &["ST2067-5/EssenceContainerDataNotSingle"]),
    nm(&["E.5", "E.5", "E.5"], Shall, "Lower-level File Packages carry derivation history of the sources", MEANING),
    nc(&["E.5", "E.5", "E.5"], Shall, "In a Generalized Operational Pattern the Material Package's source is a top-level File Package", "not checked: whether the package a Material Package Source Clip names is a File Package is not checked"),
    nc(&["E.5", "E.5", "E.5"], Shall, "In a Specialized Operational Pattern that source is a File or Physical Package", "not checked: Specialized Operational Patterns are not checked"),
    // F.1 Descriptors
    na(&["F.1", "F.1", "F.1"], Shall, "Descriptor items describe the essence of the package that owns the descriptor", DEF),
    // F.2 File Descriptor
    na(&["F.2", "F.2", "F.2"], Shall, "File Descriptor is a subclass of Generic Descriptor", DEF),
    na(&["F.2", "F.2", "F.2"], Shall, "The File Descriptor items are common to all its subclasses", DEF),
    part(&["F.2", "F.2", "F.2"], Should, "Encoders write a File Descriptor for each essence track of the File Package", "a Source Package without a Descriptor is reported; with several essence tracks, that each has its own File Descriptor is not checked (IMF Track Files have one essence track: ST 2067-5's EssenceTrackNotSingle)", &["SourcePackageDescriptorMissing"]),
    nm(&["F.2", "F.2", "F.2"], Shall, "A Best Effort item the encoder does not know carries its distinguished value", "whether the encoder knew the value is not in the files"),
    nc(&["F.2", "F.2", "F.2"], Shall, "Every File Descriptor inside a Multiple Descriptor has a LinkedTrackID", "not checked: the LinkedTrackID of the File Descriptors of a Multiple Descriptor is not looked for"),
    nc(&["F.2", "F.2", "F.2"], ShouldNot, "A File Descriptor outside a Multiple Descriptor has no LinkedTrackID", "not checked: a LinkedTrackID on a File Descriptor outside a Multiple Descriptor is not reported"),
    nm(&["F.2", "F.2", "F.2"], Should, "Container Duration is the best value the writer can give", "whether the writer could give a better value is not in the files"),
    nm(&["F.2", "F.2", "F.2"], Should, "Container Duration is left out when it cannot be completed", "whether the writer could complete the value is not in the files"),
    nc(&["F.2", "F.2", "F.2"], Shall, "File Descriptor is an abstract class", P4_ABSTRACT),
    nc(&["F.2", "F.2", "F.2"], Shall, "Sample Rate is the rate of the smallest separately accessible units of the essence element", ESSENCE),
    // F.3 Multiple Descriptor
    na(&["F.3", "F.3", "F.3"], Shall, "Multiple Descriptor is a File Descriptor", DEF),
    nc(&["F.3", "F.3", "F.3"], Should, "The sub-descriptors of a Multiple Descriptor come in the order of the tracks they describe", "not checked: the order of a Multiple Descriptor's sub-descriptors is not compared with the tracks (ST 2067-5 allows a Multiple Descriptor only for VBI and ANC data)"),
    // F.4 Picture descriptors
    na(&["F.4.1", "F.4.1", "F.4.1"], Shall, "Generic Picture Essence Descriptor is a subclass of File Descriptor", DEF),
    nc(&["", "F.4.1", "F.4.1"], ShouldNot, "The Picture Essence Coding UL is not an RP 224 node", "not checked: the Picture Essence Coding UL is not looked up in the SMPTE Labels register to tell nodes from leaves"),
    na(&["F.4.2", "F.4.2", "F.4.2"], Shall, "CDCI Picture Essence Descriptor is a subclass of Generic Picture Essence Descriptor", DEF),
    na(&["F.4.3", "F.4.3", "F.4.3"], Shall, "RGBA Picture Essence Descriptor is a subclass of Generic Picture Essence Descriptor", DEF),
    // F.5 Generic Sound Essence Descriptor
    na(&["F.5", "F.5", "F.5"], Shall, "Generic Sound Essence Descriptor is a subclass of File Descriptor", DEF),
    nc(&["F.5", "F.5", "F.5"], ShouldNot, "The Sound Essence Coding UL is not an RP 224 node", "not checked: the Sound Essence Coding UL is not looked up in the SMPTE Labels register to tell nodes from leaves"),
    na(&["F.5", "F.5", "F.5"], Shall, "Decoders take an absent Sound Essence Coding as the uncompressed sound label", READERS),
    // F.6 Generic Data Essence Descriptor
    na(&["F.6", "F.6", "F.6"], Shall, "Generic Data Essence Descriptor is a subclass of File Descriptor", DEF),
    nc(&["F.6", "F.6", "F.6"], ShouldNot, "The Data Essence Coding UL is not an RP 224 node", "not checked: the Data Essence Coding UL is not looked up in the SMPTE Labels register to tell nodes from leaves"),
    // G Picture descriptors (general)
    nc(&["G", "G", "G"], Shall, "Frame-based compression of interlaced pictures is described as one progressive frame, unless the essence container specification says otherwise", "not checked: the Frame Layout is not compared with how the essence codes interlaced pictures"),
    nc(&["G", "G", "G"], Shall, "An optional picture descriptor item is encoded only when its correct value is known", P5_PICTURE),
    nc(&["G", "G", "G"], ShallNot, "An optional picture descriptor item whose value is not known is left out", P5_PICTURE),
    // G.1.1 Stored rectangle
    nc(&["G.1.1", "G.1.1", "G.1.1"], Shall, "The stored data of a frame or field is the whole stored rectangle plus any start and end bytes", ESSENCE),
    nc(&["G.1.1", "G.1.1", "G.1.1"], Shall, "The stored rectangle is the Stored Width by Stored Height pixels", ESSENCE),
    na(&["G.1.1", "G.1.1", "G.1.1"], Shall, "Byte count of the stored rectangle: width times height times bytes per pixel, or the compressed size", DEF),
    na(&["G.1.1", "G.1.1", "G.1.1"], Shall, "Image Start Offset and Image End Offset give the sizes of the start and end data", DEF),
    // G.1.2 Sampled rectangle
    na(&["G.1.2", "G.1.2", "G.1.2"], Shall, "Defines the sampled rectangle as the pixels derived from the image source", DEF),
    nm(&["G.1.2", "G.1.2", "G.1.2"], Shall, "The sampled rectangle holds the image and any auxiliary data sampled from the source", P5_SOURCE),
    part(&["G.1.2", "G.1.2", "G.1.2"], Shall, "The sampled rectangle is the stored rectangle or a part of it", "Sampled Width and Height are checked to equal Stored Width and Height (absent or equal) on App #2 (ST 2067-20), App #2E (2020 on, width only) and App #5 Image Track Files; other picture descriptors are not compared", &["ST2067-20/SampledWidth", "ST2067-20/SampledHeight", "ST2067-21/SampledWidth", "ST2067-50/SampledArea"]),
    na(&["G.1.2", "G.1.2", "G.1.2"], Shall, "Sampled Width and Sampled Height give the size of the sampled rectangle", DEF),
    na(&["G.1.2", "G.1.2", "G.1.2"], Shall, "Sampled Width and Height default to Stored Width and Height", DEF),
    part(&["G.1.2", "G.1.2", "G.1.2"], ShallNot, "Sampled Width and Height are not above Stored Width and Height", "checked through the equality App #2 (ST 2067-20), App #2E (2020 on, width only) and App #5 require of their Image Track Files; other picture descriptors are not compared", &["ST2067-20/SampledWidth", "ST2067-20/SampledHeight", "ST2067-21/SampledWidth", "ST2067-50/SampledArea"]),
    na(&["G.1.2", "G.1.2", "G.1.2"], Shall, "SampledXOffset and SampledYOffset place the sampled rectangle within the stored rectangle", DEF),
    na(&["G.1.2", "G.1.2", "G.1.2"], Shall, "SampledXOffset and SampledYOffset default to zero", DEF),
    part(&["G.1.2", "G.1.2", "G.1.2"], ShallNot, "SampledXOffset and SampledYOffset are not negative", "checked through the zero App #2 (ST 2067-20), App #2E (2020 on, X only) and App #5 require of their Image Track Files; other picture descriptors are not read for it", &["ST2067-20/SampledXOffset", "ST2067-20/SampledYOffset", "ST2067-21/SampledXOffset", "ST2067-50/SampledArea"]),
    // G.1.3 Display rectangle
    na(&["G.1.3", "G.1.3", "G.1.3"], Shall, "Defines the display rectangle as the region a display shows", DEF),
    nc(&["G.1.3", "G.1.3", "G.1.3"], ShallNot, "The display rectangle leaves out VBI lines", ESSENCE),
    nc(&["G.1.3", "G.1.3", "G.1.3"], ShallNot, "The display rectangle leaves out lines added only to meet the compression's size needs", ESSENCE),
    na(&["G.1.3", "G.1.3", "G.1.3"], Shall, "Display Width and Display Height give the size of the display rectangle", DEF),
    na(&["G.1.3", "G.1.3", "G.1.3"], Shall, "Display Width and Height default to Sampled Width and Height", DEF),
    nc(&["G.1.3", "G.1.3", "G.1.3"], ShallNot, "Display size plus display offset stays within the sampled size", "not checked: Display Width, Height and offsets are not compared with the Sampled (or Stored) Width and Height"),
    na(&["G.1.3", "G.1.3", "G.1.3"], Shall, "Display X and Y Offset place the display rectangle within the sampled rectangle", DEF),
    na(&["G.1.3", "G.1.3", "G.1.3"], Shall, "Display X and Y Offset default to zero", DEF),
    nc(&["G.1.3", "G.1.3", "G.1.3"], ShallNot, "Display X and Y Offset are not negative", "not checked: the display offsets are not read for their sign"),
    // G.1.4 Video interface
    nm(&["G.1.4", "G.1.4", "G.1.4"], Shall, "The video interface is a reference to a video interface standard", P5_SOURCE),
    na(&["G.1.4", "G.1.4", "G.1.4"], Shall, "The vertical mapping into the video interface is made in three steps", DEF),
    nm(&["G.1.4", "G.1.4", "G.1.4"], Shall, "Video Line Map gives the interface line numbers of the first sampled line of each field", P5_SOURCE),
    na(&["G.1.4", "G.1.4", "G.1.4"], Shall, "Display Y Offset gives the sampled lines blanked at the start of each field", DEF),
    na(&["G.1.4", "G.1.4", "G.1.4"], Shall, "Display F2 Offset adjusts the blanked lines of field 2 against field 1", DEF),
    na(&["G.1.4", "G.1.4", "G.1.4"], Shall, "Horizontally, pixels outside the display offset and width are blanked", DEF),
    // G.1.5.1 CDCI
    nc(&["G.1.5.1", "G.1.5.1", "G.1.5.1"], Shall, "Color difference imagery is described by a CDCI Picture Essence Descriptor or a subclass", "not checked: the descriptor class is not compared with the colour model of the essence (App #2 and #2E check the class against their own constraints only)"),
    // G.1.5.2 RGBA
    nc(&["G.1.5.2", "G.1.5.2", "G.1.5.2"], Shall, "With RGBA sampling each pixel has co-sited red, green, blue and optional alpha samples", ESSENCE),
    part(&["G.1.5.2", "G.1.5.2", "G.1.5.2"], Shall, "RGBA imagery is described by an RGBA Picture Essence Descriptor or a subclass", "App #5 (ST 2067-50) Image Track Files are checked to have an RGBA descriptor; other RGBA essence is not compared with its descriptor class", &["ST2067-50/ImageDescriptorNotRgba"]),
    // G.2.1 Frame Layout
    na(&["G.2.1", "G.2.1", "G.2.1"], Shall, "Frame Layout gives the scanning as the subclauses define", DEF),
    na(&["G.2.1.1", "G.2.1.1", "G.2.1.1"], Shall, "Full frame is Frame Layout 0", DEF),
    nc(&["G.2.1.1", "G.2.1.1", "G.2.1.1"], Shall, "A full-frame sampled rectangle lasts one frame", ESSENCE),
    na(&["G.2.1.2", "G.2.1.2", "G.2.1.2"], Shall, "Separate fields is Frame Layout 1", DEF),
    nc(&["G.2.1.2", "G.2.1.2", "G.2.1.2"], Shall, "A separate-fields sampled rectangle lasts one field", ESSENCE),
    na(&["G.2.1.3", "G.2.1.3", "G.2.1.3"], Shall, "Single field is Frame Layout 2", DEF),
    nc(&["G.2.1.3", "G.2.1.3", "G.2.1.3"], Shall, "A single-field sampled rectangle lasts one frame", ESSENCE),
    na(&["G.2.1.4", "G.2.1.4", "G.2.1.4"], Shall, "Mixed fields is Frame Layout 3", DEF),
    nc(&["G.2.1.4", "G.2.1.4", "G.2.1.4"], Shall, "A mixed-fields sampled rectangle lasts one frame", ESSENCE),
    na(&["G.2.1.5", "G.2.1.5", "G.2.1.5"], Shall, "Segmented frame is Frame Layout 4", DEF),
    nc(&["G.2.1.5", "G.2.1.5", "G.2.1.5"], Shall, "A segmented-frame sampled rectangle lasts one field", ESSENCE),
    na(&["G.2.1.5", "G.2.1.5", "G.2.1.5"], Shall, "Essence container specifications say which Frame Layout values their picture descriptors use", SPECS),
    // G.2.2 Sample Rate and Edit Rate
    nc(&["G.2.2", "G.2.2", "G.2.2"], Shall, "Sample Rate is the rate of stored rectangles", ESSENCE),
    nm(&["G.2.2", "G.2.2", "G.2.2"], Shall, "Edit Rate is the rate the application wants to edit the images at", "says what the application intended; the files do not record that"),
    // G.2.3 Signal Standard
    nm(&["G.2.3", "G.2.3", "G.2.3"], Shall, "Signal Standard names the signal standard of the source video interface, where there is one", P5_SOURCE),
    na(&["G.2.3", "G.2.3", "G.2.3"], Shall, "Signal Standard defaults to 00h", DEF),
    // G.2.4 Aspect Ratio
    nm(&["G.2.4", "G.2.4", "G.2.4"], Shall, "Aspect Ratio is the width-to-height ratio of the displayed rectangle on its physical display", P5_SOURCE),
    // G.2.5 Active Format Descriptor (2011 text)
    nc(&["G.2.5", "", ""], Shall, "The Active Format Descriptor is present only when the AFD code describes the video correctly", ESSENCE),
    nc(&["G.2.5", "", ""], Shall, "The Active Format Descriptor value holds for the whole picture track", ESSENCE),
    // G.2.5 Active Format Descriptor (Amendment 2 text)
    nc(&["", "G.2.5", "G.2.5"], ShallNot, "The Active Format Descriptor is left out of the picture descriptor when the AFD changes over time", ESSENCE),
    nc(&["", "G.2.5", "G.2.5"], Shall, "The Active Format Descriptor is in the picture descriptor only when the AFD is constant in the essence container", ESSENCE),
    nc(&["", "G.2.5", "G.2.5"], Should, "An AFD that changes over time is carried as VANC data (ST 2016-3) in an ST 436 essence container", ESSENCE),
    na(&["", "G.2.5", "G.2.5"], Shall, "Decoders take an AFD in the picture descriptor as constant over the essence container", READERS),
    // G.2.5 both texts
    nc(&["G.2.5", "G.2.5", "G.2.5"], Shall, "Encoders code the Active Format Descriptor byte as ST 2016-1 Table 4: AFD in b6-b3, aspect ratio in b2, b7, b1 and b0 zero", P5_AFD),
    na(&["G.2.5", "G.2.5", "G.2.5"], Shall, "Decoders read the AFD byte of a file of Preface Version 1.3 or later as ST 2016-1 Table 4", READERS),
    na(&["G.2.5", "G.2.5", "G.2.5"], Should, "Decoders read the AFD byte of an older file with b6 and b5 zero in the old layout", READERS),
    na(&["G.2.5", "G.2.5", "G.2.5"], Should, "Decoders read the AFD byte of an older file with b6 or b5 set as ST 2016-1 Table 4", READERS),
    na(&["G.2.5", "G.2.5", "G.2.5"], Shall, "Decoders give a present Aspect Ratio item precedence over the AR bit", READERS),
    // G.2.6 Stored Width
    part(&["G.2.6", "G.2.6", "G.2.6"], Shall, "Stored Width is the pixel width of the stored rectangle", "compared with the JPEG 2000 image size on App #2 (ST 2067-20) and App #2E (ST 2067-21) Image Track Files; other picture essence is not read", &["ST2067-20/StoredSize", "ST2067-21/StoredSize"]),
    // G.2.7 Stored Height
    part(&["G.2.7", "G.2.7", "G.2.7"], Shall, "Stored Height is the pixel height of the stored rectangle", "compared with the JPEG 2000 image size on App #2 (ST 2067-20) and App #2E (ST 2067-21) Image Track Files; other picture essence is not read", &["ST2067-20/StoredSize", "ST2067-21/StoredSize"]),
    // G.2.8 Sampled Width (2019: also Sampled Height, which has no clause of its own)
    nc(&["G.2.8", "G.2.8", "G.2.8"], Shall, "Sampled Width is the pixel width of the sampled rectangle", ESSENCE),
    na(&["G.2.8", "G.2.8", "G.2.8"], Shall, "Sampled Width defaults to Stored Width", DEF),
    // G.2.9 Sampled Height
    nc(&["G.2.9", "G.2.9", "G.2.8"], Shall, "Sampled Height is the pixel height of the sampled rectangle", ESSENCE),
    na(&["G.2.9", "G.2.9", "G.2.8"], Shall, "Sampled Height defaults to Stored Height", DEF),
    // G.2.10 Sampled X Offset
    na(&["G.2.10", "G.2.10", "G.2.10"], Shall, "SampledXOffset is the horizontal offset of the sampled rectangle in the stored one", DEF),
    part(&["G.2.10", "G.2.10", "G.2.10"], Shall, "SampledXOffset is not negative", "checked through the zero App #2 (ST 2067-20), App #2E (2020 on) and App #5 require of their Image Track Files; other picture descriptors are not read for it", &["ST2067-20/SampledXOffset", "ST2067-21/SampledXOffset", "ST2067-50/SampledArea"]),
    na(&["G.2.10", "G.2.10", "G.2.10"], Shall, "SampledXOffset defaults to zero", DEF),
    // G.2.11 Sampled Y Offset
    na(&["G.2.11", "G.2.11", "G.2.11"], Shall, "SampledYOffset is the vertical offset of the sampled rectangle in the stored one", DEF),
    part(&["G.2.11", "G.2.11", "G.2.11"], Shall, "SampledYOffset is not negative", "checked through the zero App #2 (ST 2067-20) and App #5 require of their Image Track Files; App #2E and other picture descriptors are not read for it", &["ST2067-20/SampledYOffset", "ST2067-50/SampledArea"]),
    na(&["G.2.11", "G.2.11", "G.2.11"], Shall, "SampledYOffset defaults to zero", DEF),
    // G.2.12 Video Line Map
    nm(&["G.2.12", "G.2.12", "G.2.12"], Shall, "Video Line Map gives the first interface line(s) the sampled rectangle maps to", P5_SOURCE),
    na(&["G.2.12", "G.2.12", "G.2.12"], ShallNot, "The order of the two Video Line Map numbers does not signal topness or field dominance", READERS),
    // G.2.13 Display Width
    na(&["G.2.13", "G.2.13", "G.2.13"], Shall, "Display Width is the pixel width of the display rectangle", DEF),
    na(&["G.2.13", "G.2.13", "G.2.13"], Shall, "Display Width defaults to Sampled Width", DEF),
    // G.2.14 Display Height
    na(&["G.2.14", "G.2.14", "G.2.14"], Shall, "Display Height is the pixel height of the display rectangle", DEF),
    na(&["G.2.14", "G.2.14", "G.2.14"], Shall, "Display Height defaults to Sampled Height", DEF),
    // G.2.15 Display X Offset
    na(&["G.2.15", "G.2.15", "G.2.15"], Shall, "Display X Offset is the horizontal offset of the display rectangle in the sampled one", DEF),
    na(&["G.2.15", "G.2.15", "G.2.15"], Shall, "Display X Offset defaults to zero", DEF),
    // G.2.16 Display Y Offset
    na(&["G.2.16", "G.2.16", "G.2.16"], Shall, "Display Y Offset is the vertical offset of the display rectangle in the sampled one", DEF),
    na(&["G.2.16", "G.2.16", "G.2.16"], Shall, "Display Y Offset defaults to zero", DEF),
    // G.2.17 Display F2 Offset
    nc(&["G.2.17", "G.2.17", "G.2.17"], Shall, "Display F2 Offset is 0 or -1", "not checked: the value of Display F2 Offset is not read (App #2 and #2E check only whether it is present)"),
    na(&["G.2.17", "G.2.17", "G.2.17"], Shall, "Display F2 Offset -1 inverts displayed topness against sampled topness", DEF),
    na(&["G.2.17", "G.2.17", "G.2.17"], Shall, "Display F2 Offset defaults to zero", DEF),
    part(&["G.2.17", "G.2.17", "G.2.17"], ShouldNot, "No Display F2 Offset with a full-frame or segmented-frame layout", "reported for progressive images of App #2E 2023 and 2026 Image Track Files only (App #2E 2020 and App #2 require the item); other picture descriptors are not checked", &["ST2067-21/DisplayF2OffsetProgressive"]),
    // G.2.18 Stored F2 Offset
    part(&["G.2.18", "G.2.18", "G.2.18"], Shall, "Stored F2 Offset is 0 or -1", "App #2 and App #2E (2020 on) Image Track Files are checked to have no Stored F2 Offset (App #2E: absent or zero), App #5 to have none; the value is not checked in other picture descriptors", &["ST2067-20/StoredF2Offset", "ST2067-21/StoredF2Offset"]),
    na(&["G.2.18", "G.2.18", "G.2.18"], Shall, "Stored F2 Offset -1 inverts sampled topness against stored topness", DEF),
    na(&["G.2.18", "G.2.18", "G.2.18"], Shall, "Stored F2 Offset defaults to zero", DEF),
    part(&["G.2.18", "G.2.18", "G.2.18"], ShouldNot, "No Stored F2 Offset with a full-frame or segmented-frame layout", "App #2 and App #2E (2020 on) Image Track Files are checked to have no Stored F2 Offset at all; other picture descriptors are not checked", &["ST2067-20/StoredF2Offset", "ST2067-21/StoredF2Offset"]),
    // G.2.19 Field Dominance
    na(&["G.2.19", "G.2.19", "G.2.19"], Shall, "Field Dominance says which field comes first in time", DEF),
    na(&["G.2.19", "G.2.19", "G.2.19"], Shall, "Field Dominance 1 means the first field comes first", DEF),
    na(&["G.2.19", "G.2.19", "G.2.19"], Shall, "Field Dominance 2 means the second field comes first", DEF),
    na(&["G.2.19", "G.2.19", "G.2.19"], Shall, "Field Dominance defaults to 1", DEF),
    part(&["G.2.19", "G.2.19", "G.2.19"], ShouldNot, "No Field Dominance with a full-frame or segmented-frame layout", "reported for progressive images of App #2 and App #2E (2020 on) Image Track Files; other picture descriptors are not checked", &["ST2067-20/FieldDominance", "ST2067-21/FieldDominance"]),
    // G.2.20 Alpha Transparency
    nc(&["G.2.20", "G.2.20", "G.2.20"], Shall, "Alpha Transparency is 0 when alpha zero means fully transparent", ESSENCE),
    nc(&["G.2.20", "G.2.20", "G.2.20"], Shall, "Alpha Transparency is 1 when alpha zero means fully opaque", ESSENCE),
    na(&["G.2.20", "G.2.20", "G.2.20"], Shall, "Alpha Transparency defaults to zero", DEF),
    // G.2.21 Transfer Characteristic
    part(&["G.2.21", "G.2.21", "G.2.21"], Should, "Encoders write the Transfer Characteristic whenever they can", "App #2 (ST 2067-20) and App #5 (ST 2067-50) Image Track Files are checked to carry it; other picture descriptors are not", &["ST2067-20/TransferCharacteristicMissing", "ST2067-50/TransferCharacteristic"]),
    // G.2.22 Image Alignment Offset
    nc(&["G.2.22", "G.2.22", "G.2.22"], Shall, "Image Alignment Offset is the byte alignment of stored edit units counted from the header partition pack key", "not checked: the offsets of the edit units are not compared with Image Alignment Offset"),
    na(&["G.2.22", "G.2.22", "G.2.22"], Shall, "Image Alignment Offset defaults to one", DEF),
    part(&["G.2.22", "G.2.22", "G.2.22"], Should, "New implementations use the KAG and leave out Image Alignment Offset unless a legacy format needs more than 1", "App #2 and App #2E (2020 on) Image Track Files are checked to have no Image Alignment Offset; other picture descriptors are not checked", &["ST2067-20/ImageAlignmentOffset", "ST2067-21/ImageAlignmentOffset"]),
    // G.2.23 Image Start Offset
    nc(&["G.2.23", "G.2.23", "G.2.23"], Shall, "Image Start Offset is the unused bytes before the stored rectangle in a sample unit", ESSENCE),
    na(&["G.2.23", "G.2.23", "G.2.23"], Shall, "Image Start Offset defaults to zero", DEF),
    // G.2.24 Image End Offset
    nc(&["G.2.24", "G.2.24", "G.2.24"], Shall, "Image End Offset is the unused bytes after the stored rectangle in a sample unit", ESSENCE),
    na(&["G.2.24", "G.2.24", "G.2.24"], Shall, "Image End Offset defaults to zero", DEF),
    // G.2.25 Picture Essence Coding
    part(&["G.2.25", "G.2.25", "G.2.25"], Shall, "Picture Essence Coding is a 16-byte UL that names the coding in use", "App #2 and #2E Image Track Files are checked to carry it and to give a JPEG 2000 label that names a profile, compared with the codestream on App #2E; other picture essence is not compared with its label", &["ST2067-20/RequiredPictureCompression", "ST2067-21/PictureEssenceCoding", "ST2067-21/PictureEssenceCodingRsiz"]),
    na(&["G.2.25", "G.2.25", "G.2.25"], Shall, "Where the label and the equivalent items disagree, the label wins", READERS),
    nc(&["G.2.25", "G.2.25", "G.2.25"], Should, "Where an equivalency exists, the label is written in Picture Essence Coding", "not checked: the uncompressed coding labels are not compared with the equivalent descriptor items"),
    nc(&["G.2.25", "G.2.25", "G.2.25"], Shall, "Where an equivalency exists, the equivalent optional items are written too", "not checked: the uncompressed coding labels are not compared with the equivalent descriptor items"),
    nc(&["G.2.25", "G.2.25", "G.2.25"], Shall, "Where no equivalency exists, the label is still written", "not checked: no rule asks for Picture Essence Coding outside App #2 and #2E"),
    nc(&["G.2.25", "G.2.25", "G.2.25"], Should, "Where no equivalency exists, other fitting optional items are written", "not checked: which optional items fit a coding without equivalency is not known to imferno"),
    nc(&["G.2.25", "G.2.25", "G.2.25"], ShallNot, "Where no equivalency exists, ReversedByteOrder and PaddingBits are left out", "not checked: no rule reports ReversedByteOrder or PaddingBits being present (App #2E only checks their values)"),
    nc(&["G.2.25", "G.2.25", "G.2.25"], Shall, "Interleaved 4:2:2 8-bit Cb Y Cr Y coding: Stored Width is a multiple of 2", P5_UNCOMPRESSED),
    nc(&["G.2.25", "", ""], Shall, "'v210' coding: Stored Width is a multiple of 6", P5_UNCOMPRESSED),
    nc(&["", "G.2.25", "G.2.25"], Shall, "'v210' coding: Stored Width is a multiple of 48", P5_UNCOMPRESSED),
    nc(&["G.2.25", "G.2.25", "G.2.25"], Shall, "Planar 4:2:2 10-bit coding: Stored Width is a multiple of 3", P5_UNCOMPRESSED),
    nc(&["G.2.25", "G.2.25", "G.2.25"], Shall, "Interleaved 4:2:2 12-bit coding: Stored Width is a multiple of 2", P5_UNCOMPRESSED),
    nc(&["G.2.25", "G.2.25", "G.2.25"], Shall, "Interleaved 4:2:2 16-bit coding: Stored Width is a multiple of 2", P5_UNCOMPRESSED),
    nc(&["G.2.25", "G.2.25", "G.2.25"], Shall, "Planar 4:2:0 8-bit coding: Stored Width and Height are multiples of 2", P5_UNCOMPRESSED),
    // G.2.26 Component Depth
    part(&["G.2.26", "G.2.26", "G.2.26"], Shall, "Component Depth is the number of active bits per component sample", "compared with the JPEG 2000 codestream's bit depth on App #2 and App #2E Image Track Files; other picture essence is not read", &["ST2067-20/ComponentDepthValue", "ST2067-21/ComponentDepthValue"]),
    // G.2.27 Horizontal Subsampling
    part(&["G.2.27", "G.2.27", "G.2.27"], Shall, "Horizontal Subsampling is the horizontal subsampling of the colour difference samples against luma", "compared with the JPEG 2000 codestream's sampling on App #2E Image Track Files (4:4:4 and 4:2:2); other picture essence is not read", &["ST2067-21/Sampling444", "ST2067-21/Sampling422"]),
    nc(&["G.2.27", "G.2.27", "G.2.27"], Shall, "Horizontal and Vertical Subsampling take the values the table gives for each sampling ratio", "not checked: the pair of subsampling values is not compared with the table (App #2 and #2E check Horizontal Subsampling alone against their own permitted values)"),
    // G.2.28 Vertical Subsampling
    nc(&["G.2.28", "G.2.28", "G.2.28"], Shall, "Vertical Subsampling is the vertical subsampling of the colour difference samples against luma", ESSENCE),
    na(&["G.2.28", "G.2.28", "G.2.28"], Shall, "Vertical Subsampling defaults to one", DEF),
    // G.2.29 Color Siting
    nc(&["G.2.29", "G.2.29", "G.2.29"], Shall, "Color Siting says how the subsampled colour difference values were computed", ESSENCE),
    na(&["G.2.29", "G.2.29", "G.2.29"], Shall, "The Color Siting values are those the table lists", DEF),
    part(&["G.2.29", "G.2.29", "G.2.29"], Shall, "New encoders write Color Siting 00h, not the deprecated 04h", "App #2E (2020 on) CDCI Image Track Files are checked to have Color Siting 0; other picture descriptors are not checked for 04h", &["ST2067-21/ColorSiting"]),
    na(&["G.2.29", "G.2.29", "G.2.29"], Shall, "Color Siting defaults to FFh", DEF),
    // G.2.30 Padding Bits
    nc(&["G.2.30", "G.2.30", "G.2.30"], Shall, "Padding Bits is the bits each component sample is rounded up by to its stored size", ESSENCE),
    na(&["G.2.30", "G.2.30", "G.2.30"], Shall, "Readers take a missing Padding Bits as zero", READERS),
    // G.2.31 Alpha Sample Depth
    nc(&["G.2.31", "G.2.31", "G.2.31"], Shall, "Alpha Sample Depth is the number of active bits per alpha sample", ESSENCE),
    na(&["G.2.31", "G.2.31", "G.2.31"], Shall, "Alpha Sample Depth defaults to zero", DEF),
    // G.2.32 Black Ref Level
    nc(&["G.2.32", "G.2.32", "G.2.32"], Shall, "Black Ref Level is the luma sample value of reference black", "not checked: the value is not compared with the essence or its signal standard (App #2E checks it against its own table for the Component Depth)"),
    na(&["G.2.32", "G.2.32", "G.2.32"], Shall, "Readers work out a missing Black Ref Level as the following sentences say", READERS),
    na(&["G.2.32", "G.2.32", "G.2.32"], Shall, "Readers take the luma bit count for that from the Picture Essence Coding", READERS),
    na(&["G.2.32", "G.2.32", "G.2.32"], Shall, "With a Signal Standard, the Black Ref Level default is that standard's black level", DEF),
    na(&["G.2.32", "G.2.32", "G.2.32"], Shall, "Without one, the Black Ref Level default is 16 (8-bit CDCI), 64 (10-bit CDCI) or 0", DEF),
    // G.2.33 White Ref Level
    nc(&["G.2.33", "G.2.33", "G.2.33"], Shall, "White Ref Level is the luma sample value of reference white", "not checked: the value is not compared with the essence or its signal standard (App #2E checks it against its own table for the Component Depth)"),
    na(&["G.2.33", "G.2.33", "G.2.33"], Shall, "Readers that need a missing White Ref Level work it out as the following sentences say", READERS),
    na(&["G.2.33", "G.2.33", "G.2.33"], Shall, "Readers take the luma bit count for the White Ref Level default from the Picture Essence Coding", READERS),
    na(&["G.2.33", "G.2.33", "G.2.33"], Shall, "With a Signal Standard, the White Ref Level default is that standard's white level", DEF),
    na(&["G.2.33", "G.2.33", "G.2.33"], Shall, "Without one, the White Ref Level default is 235 (8-bit CDCI), 940 (10-bit CDCI) or the maximum value", DEF),
    // G.2.34 Color Range
    nc(&["G.2.34", "G.2.34", "G.2.34"], Shall, "Color Range is the number of distinct colour difference values allowed", "not checked: the value is not compared with the essence or its signal standard"),
    na(&["G.2.34", "G.2.34", "G.2.34"], Shall, "With a Signal Standard, the Color Range default is that standard's range", DEF),
    na(&["G.2.34", "G.2.34", "G.2.34"], Shall, "Without one, the Color Range default is the maximum value for the component size", DEF),
    // G.2.35 Reversed Byte Order
    part(&["G.2.35", "G.2.35", "G.2.35"], Shall, "New designs signal the sample layout with Picture Essence Coding", "App #2 Image Track Files are checked to carry Picture Essence Coding; other picture descriptors are not", &["ST2067-20/RequiredPictureCompression"]),
    nc(&["G.2.35", "G.2.35", "G.2.35"], Shall, "Reversed Byte Order is true when luma comes before colour difference in the stored data", ESSENCE),
    nc(&["G.2.35", "G.2.35", "G.2.35"], Shall, "Reversed Byte Order is false when the samples are in BT.601 order", ESSENCE),
    na(&["G.2.35", "G.2.35", "G.2.35"], Shall, "Reversed Byte Order is about whole samples, not bytes", DEF),
    na(&["G.2.35", "G.2.35", "G.2.35"], Shall, "Readers take a missing Reversed Byte Order from the Picture Essence Coding", READERS),
    na(&["G.2.35", "G.2.35", "G.2.35"], Shall, "Readers take Reversed Byte Order as false when both items are missing", READERS),
    part(&["G.2.35", "G.2.35", "G.2.35"], Should, "New implementations use Picture Essence Coding and leave out Reversed Byte Order unless a legacy format needs true", "App #2E (2020 on) CDCI Image Track Files are checked not to set Reversed Byte Order; one present as false, and other picture descriptors, are not reported", &["ST2067-21/ReversedByteOrder"]),
    // G.2.36 Pixel Layout (RGBA)
    part(&["G.2.36", "G.2.36", "G.2.36"], Shall, "PixelLayout gives the stored format of each RGBA pixel", P5_PIXEL_LAYOUT, &["ST2067-50/PixelLayout"]),
    // G.2.37 Palette
    nc(&["G.2.37", "G.2.37", "G.2.37"], Shall, "Palette lists the RGBA pixel values used in the essence", ESSENCE),
    // G.2.39 Scanning Direction
    part(&["G.2.39", "G.2.39", "G.2.39"], Shall, "Scanning Direction gives the scanning direction of the image", "App #2E (2020 on) and App #5 Image Track Files are checked against their permitted values; whether it matches the essence, and other picture descriptors, are not checked", &["ST2067-21/ScanningDirection", "ST2067-50/ScanningDirection"]),
    na(&["G.2.39", "G.2.39", "G.2.39"], Shall, "Readers take a missing Scanning Direction as zero", READERS),
    // G.2.40 RGBALayout
    part(&["G.2.40", "G.2.40", "G.2.40"], Shall, "PixelLayout is an RGBALayout giving type, order and size of the components", P5_PIXEL_LAYOUT, &["ST2067-50/PixelLayout"]),
    part(&["G.2.40", "G.2.40", "G.2.40"], Shall, "RGBALayout is 8 code and depth pairs, 16 bytes", P5_PIXEL_LAYOUT, &["ST2067-50/PixelLayout"]),
    part(&["G.2.40", "G.2.40", "G.2.40"], Shall, "The code and depth pairs after the last component are zero", P5_PIXEL_LAYOUT, &["ST2067-50/PixelLayout"]),
    part(&["G.2.40", "G.2.40", "G.2.40"], Shall, "PixelLayout gives the stored order of the components, the bits per pixel and per component", P5_PIXEL_LAYOUT, &["ST2067-50/PixelLayout"]),
    na(&["G.2.40", "G.2.40", "G.2.40"], Shall, "Codes R, G, B and A or M mean red, green, blue and alpha or mask", DEF),
    part(&["G.2.40", "G.2.40", "G.2.40"], ShallNot, "A PixelLayout with R, G or B has no P", P5_PIXEL_LAYOUT, &["ST2067-50/PixelLayout"]),
    na(&["G.2.40", "G.2.40", "G.2.40"], Shall, "Lower-case codes r, g, b, a, m give the low bits of components split in two bit fields", DEF),
    na(&["G.2.40", "G.2.40", "G.2.40"], Shall, "Code P means palettized pixels, each an index into the palette", DEF),
    part(&["G.2.40", "G.2.40", "G.2.40"], ShallNot, "A PixelLayout with P has no R, G or B", P5_PIXEL_LAYOUT, &["ST2067-50/PixelLayout"]),
    nc(&["G.2.40", "G.2.40", "G.2.40"], Shall, "With P in the PixelLayout, the RGBA descriptor carries Palette and Palette Layout", "not checked: no rule looks for Palette and Palette Layout when the PixelLayout has a P"),
    na(&["G.2.40", "G.2.40", "G.2.40"], Shall, "Codes U, V, W, X, Y and Z mean unusual subsampled or single-component sampling", DEF),
    part(&["G.2.40", "G.2.40", "G.2.40"], ShallNot, "A PixelLayout with U to Z has no P", P5_PIXEL_LAYOUT, &["ST2067-50/PixelLayout"]),
    na(&["G.2.40", "G.2.40", "G.2.40"], Shall, "Lower-case codes u to z give the low bits of components split in two bit fields", DEF),
    na(&["G.2.40", "G.2.40", "G.2.40"], Shall, "Codes X, Y and Z mean the ST 428-1 digital cinema colour components", DEF),
    nc(&["G.2.40", "G.2.40", "G.2.40"], Shall, "Once converted and compressed, the data is described by a CDCI Picture Essence Descriptor", "not checked: the descriptor class is not compared with the compressed essence"),
    // H Static local tags
    part(&["H", "H", "H"], ShallNot, "Encoders use no static local tags besides those of the table", "the static tags (00.01h to 7F.FFh) of the Primer Pack are compared with Table H.1 of the edition (3F.11h to 3F.13h only from Amendment 2); only the tags a set uses are compared (Primer Pack entries no set uses are allowed by 9.2.1); a static tag a set uses that the Primer Pack does not list is LocalTagNotInPrimer; checked on the header metadata of the header partition and of the footer partition", &["StaticLocalTagUnknown"]),
    part(&["H", "H", "H"], Shall, "A static local tag maps to the UL the table gives it", "the Primer Pack's mapping of each static tag of Table H.1 that a set uses is compared with the table, the UL version byte aside; checked on the header metadata of the header partition and of the footer partition", &["StaticLocalTagMismatch"]),
];

/// Rules that check what an edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[
    Uncounted { rule: "ArrayLengthMismatch", why: "§4.3 defines an Array and a Batch as an 8-byte header (element count and element length) followed by the elements, and the Len column of the set tables gives them as 8+16n or 8+4n; no sentence states it with a shall, so no row names it" },
    Uncounted { rule: "TrackSequenceMissing", why: "Annex B.6 marks Sequence Req in its table, which §4.4 Table 3 defines as shall encode; no sentence of B.6 states it, so no row names it" },
    Uncounted { rule: "FileDescriptorEssenceContainerMissing", why: "Annex F.2 marks Essence Container Req in its table, which §4.4 Table 3 defines as shall encode; no sentence of F.2 states it, so no row names it" },
];
