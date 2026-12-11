//! Requirements of SMPTE ST 436-1 (MXF Mappings for VI Lines and Ancillary
//! Data Packets), edition 2013, which all three editions of ST 2067-2 cite
//! (§5.5).
//!
//! The layout of each ANC and VI element is checked by ST 2067-2's
//! AncillaryElementMalformed, the descriptor and the essence container
//! label by ST 2067-5 and ST 2067-2; the rules of this standard check what
//! it asks beyond that. What the package does not hold is the video signal
//! the lines and packets came from, so what ST 436-1 says about the source
//! samples cannot be checked.

use super::ReqStrength::{Shall, ShallNot, Should};
use super::{c, na, nc, nm, nm_part, part, Entry, Uncounted};
use super::{DEF, PROCESS, READERS, SPECS};

/// The source signal is not in the package.
const SOURCE: &str = "concerns the video signal the lines and packets were taken from or are put back into, which is not in the package";
/// The element layout rule.
const LAYOUT: &str = "ST2067-2/AncillaryElementMalformed";
/// Field order.
const FIELDS: &str = "not checked: which lines belong to which field depends on how the picture format numbers its lines (ST 377-1 Annex G.1.4), which the element does not say";
/// Content packages.
const PACKAGES: &str =
    "not checked: the elements are not grouped into content packages and compared with each other";
/// The element key.
const KEY: &str = "the layout of the element value is checked; of the key (Table 3, Table 6) only the item type and Essence Element Type are read, to find the element, and its Essence Element Count and Number are not compared";
/// The label in the batches.
const LABEL: &str = "the File Descriptor's ContainerFormat is checked to be the mapping of its descriptor, and ST 2067-5 compares the label of the partition packs and Preface with the File Descriptor; a file whose elements are of the other mapping than its label is reported only for ST 2067-5 editions";
/// Padding.
const PADDING: &str = "not checked: the padding bytes of the payload arrays are not compared with the schemes of Annex B";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 Definitions
    na(&["4"], Shall, "The definitions of this clause are used to read the standard", DEF),
    nc(&["4.9"], Shall, "Line numbers follow the model of ST 377-1 Annex G.1.4", "not checked: Line Numbers are not compared with the lines of the picture format"),
    na(&["4.12"], Should, "The switching line is where switching between two signals takes place", DEF),
    // 5 Common provisions
    nc(&["5"], Shall, "VI lines and ANC packets are frame wrapped as ST 379-1 and ST 379-2 define it", "not checked: an element of another Essence Element Type (clip or custom wrapped) is not read as an ANC or VI element and not reported"),
    nc(&["5"], Shall, "One VI Element holds all VI Structures of a frame or field", PACKAGES),
    nc(&["5"], Shall, "One ANC Element holds all ANC Structures of a frame or field", PACKAGES),
    nc(&["5"], Shall, "KAG usage complies with ST 377-1", "not checked as a rule of its own: the KAG of an ancillary data Track File is not compared against this clause"),
    nc(&["5"], Shall, "Index table usage complies with ST 377-1", "not checked as a rule of its own: the ST 377-1 index table rules read every Track File, and are not reported against this clause"),
    // 5.1 Sequence in a frame
    nm(&["5.1"], Shall, "ANC packets and VI lines are placed at their specified location in the reconstructed video signal", SOURCE),
    na(&["5.1"], ShallNot, "Encoders and decoders do not change the order of ANC packets within a line", PROCESS),
    nm(&["5.1"], Shall, "Within a line, the ANC Structures are in the order the packets are meant to have in the reconstructed signal", "the order meant for the packets of a line is not recorded anywhere but in that order itself"),
    c(&["5.1"], Shall, "For progressive images, the structures are in line number order", &["StructuresNotInLineOrder"]),
    nc(&["5.1"], Shall, "For interlaced images as frames, the structures of field 1 precede those of field 2", FIELDS),
    nc(&["5.1"], Shall, "For interlaced images as frames, the structures of each field are in line number order", FIELDS),
    nc(&["5.1"], Shall, "For interlaced images as fields, the structures of each field are in line number order", FIELDS),
    nc(&["5.1"], Shall, "For progressive segmented frames, the structures are in the order of interlaced frames", FIELDS),
    // 5.2 Synchronization
    nc(&["5.2"], Shall, "The VI and ANC Elements for frame N are in the content package of frame N", PACKAGES),
    nc(&["5.2"], Shall, "The order of system, VI, ANC, data, picture, sound and compound elements and items is constant in the file", PACKAGES),
    nc(&["5.2"], Shall, "The number of elements and items of each type is the same in each content package", PACKAGES),
    nc(&["5.2"], Shall, "A System Item, when present, is the first item of its content package", PACKAGES),
    nc(&["5.2"], Should, "Without another specification, the order is system item, VI, ANC, other data, picture, then sound or compound", PACKAGES),
    na(&["5.2"], Should, "New decoders accept elements and items in other orders", READERS),
    nc(&["5.2"], Shall, "VI and ANC Elements are in the order of their playout picture elements", "not checked: the elements are not compared with picture elements (an IMF ancillary data Track File holds none)"),
    nc(&["5.2"], ShallNot, "VI and ANC Elements are not reordered when a compression reorders the pictures", "not checked: the elements are not compared with picture elements (an IMF ancillary data Track File holds none)"),
    // 5.3 Essence container labels
    part(&["5.3"], Shall, "A file with VI Elements lists the VI Data essence container label in its batches", LABEL, &["ST2067-2/AncillaryDataContainerLabel", "ST2067-5/EssenceContainerLabelMismatch"]),
    part(&["5.3"], Shall, "A file with ANC Elements lists the ANC Packet essence container label in its batches", LABEL, &["ST2067-2/AncillaryDataContainerLabel", "ST2067-5/EssenceContainerLabelMismatch"]),
    // 5.4 Sample coding
    c(&["5.4"], Shall, "The Payload Array Element Length is 1", &[LAYOUT]),
    nc(&["5.4"], Shall, "Files follow one or more of the padding schemes of Annex B", PADDING),
    na(&["5.4"], Should, "Decoders accept files that follow the padding schemes of Annex B", READERS),
    nc(&["5.4"], Should, "Padding bytes are zero", "not checked: the padding bytes are not read"),
    nm(&["5.4"], Shall, "Sample words and bytes are in big-endian order", "the byte order of the samples is not recorded: any bytes read as big-endian words"),
    na(&["5.4.1"], Should, "Decoders output black for a zero bit and white for a one bit", READERS),
    nm_part(&["5.4.1"], Shall, "1-bit samples are packed eight to the byte, the first in the high bit", "that the array has room for the samples at eight to a byte is checked; which bit holds which sample cannot be told from the bytes", &[LAYOUT]),
    na(&["5.4.2"], Should, "Decoders set the two low bits of 8-bit VI samples to zero", READERS),
    na(&["5.4.3"], Shall, "Decoders set the two high bits of 8-bit ANC samples to parity and inverted parity", READERS),
    nm_part(&["5.4.4"], Shall, "10-bit samples are coded three to a 32-bit word, in bits 2 to 31", "that the array has four bytes for each three samples is checked; which bits hold a sample cannot be told from the bytes", &[LAYOUT]),
    nc(&["5.4.4"], Should, "Bits 0 and 1 of each 32-bit word are zero", "not checked: the low bits of the words are not read"),
    // 6 VI line wrapping
    na(&["6"], Shall, "A device can encode or decode the VI lines from after the switching line up to the first active line", READERS),
    na(&["6"], Should, "Decoded VI data takes precedence over the reconstructed image", READERS),
    // 6.1 VI Elements
    part(&["6.1"], Shall, "Each VI Element is KLV coded as Table 2 and Table 4 give it", KEY, &[LAYOUT]),
    c(&["6.1"], Shall, "The properties of a VI Element are in the order of Table 2 and Table 4", &[LAYOUT]),
    c(&["6.1"], Shall, "All properties of a VI Element are present", &[LAYOUT]),
    c(&["6.1"], Shall, "The VI Element Value starts with the number of VI lines", &[LAYOUT]),
    c(&["6.1"], Shall, "Each VI Structure has a line number, wrapping type, sample coding, sample count and payload array", &[LAYOUT]),
    c(&["6.1"], Shall, "That data repeats for each VI Structure", &[LAYOUT]),
    c(&["6.1"], Shall, "The VI Element length field is 4 bytes, BER long form", &[LAYOUT]),
    c(&["6.1"], Shall, "The VI Element length is the length of its value", &[LAYOUT]),
    // 6.2 VI payload
    nm(&["6.2"], Shall, "The samples are in order from first to last", SOURCE),
    nm(&["6.2"], Shall, "The first sample is the one after SAV", SOURCE),
    nm(&["6.2"], Shall, "The final sample is the last before EAV", SOURCE),
    nm(&["6.2"], Shall, "The VI Payload Array holds the luma samples, the color difference samples or both, as the payload's standard requires", "which samples a payload needs depends on the data the line carries, which the file does not name"),
    part(&["6.2"], Shall, "The VI payload sample count is the number of samples in the array", "a count larger than the array holds is reported; a smaller count that leaves more unused bytes than any Annex B padding scheme allows can be told from the bytes, but is not checked", &[LAYOUT]),
    na(&["6.2"], Shall, "Implementations support 8-bit sample words", READERS),
    // 7 ANC packet wrapping
    na(&["7"], Should, "Decoded VANC packets take precedence over the reconstructed image", READERS),
    c(&["7"], Shall, "ANC packets are coded with 8 or 10 bits", &[LAYOUT]),
    na(&["7"], Shall, "Two essence container labels are defined for the 8-bit format, for packets with and without errors", SPECS),
    part(&["7"], Shall, "The fitting essence container label is in the essence container batch", "the ANC Packet label is checked; whether packets with parity or checksum errors are signalled with the other label is not", &["ST2067-2/AncillaryDataContainerLabel"]),
    // 7.1 ANC Element
    part(&["7.1"], Shall, "Each ANC Element is KLV coded as Table 5 and Table 7 give it", KEY, &[LAYOUT]),
    c(&["7.1"], Shall, "The properties of an ANC Element are in the order of Table 5 and Table 7", &[LAYOUT]),
    c(&["7.1"], Shall, "All properties of an ANC Element are present", &[LAYOUT]),
    c(&["7.1"], Shall, "The ANC Element starts with the number of ANC Structures", &[LAYOUT]),
    c(&["7.1"], Shall, "Each ANC Structure has a line number, wrapping type, sample coding, sample count and payload array", &[LAYOUT]),
    c(&["7.1"], Shall, "That data repeats for each ANC Structure", &[LAYOUT]),
    nm(&["7.1"], Shall, "ANC packets in the vertical interval before SAV are marked as HANC packets", SOURCE),
    c(&["7.1"], Shall, "The ANC Element length field is 4 bytes, BER long form", &[LAYOUT]),
    c(&["7.1"], Shall, "The ANC Element length is the length of its value", &[LAYOUT]),
    c(&["7.1"], Shall, "The ANC Element Key is the same throughout the Generic Container", &["AncElementKeyNotConstant"]),
    // 7.2 ANC payload
    nm_part(&["7.2"], Shall, "An 8-bit ANC Payload Array holds the source packet's words from the DID to the last user data word", "the number of words is checked against the packet's Data Count; whether they are the words of the source packet is not in the package", &["AncPacketSampleCount"]),
    nm(&["7.2"], Shall, "The low 8 bits of each source word are what is stored", SOURCE),
    na(&["7.2"], Shall, "8-bit decoders generate the flag words, checksum and parity bits", READERS),
    nm_part(&["7.2"], Shall, "In 10-bit coding the first word is the DID and the last the checksum", "the number of words is checked against the packet's Data Count; whether they are the words of the source packet is not in the package", &["AncPacketSampleCount"]),
    nm_part(&["7.2"], Shall, "10-bit words are mapped into the array as §5.4.4 says", "that the array has four bytes for each three samples is checked; which bits hold a sample cannot be told from the bytes", &[LAYOUT]),
    part(&["7.2"], Shall, "The ANC payload sample count is the number of samples stored", "a count larger than the array holds is reported, and one that does not match the Data Count of an 8-bit or 10-bit packet; a smaller count that leaves more unused bytes than any Annex B padding scheme allows can be told from the bytes, but is not checked", &[LAYOUT, "AncPacketSampleCount"]),
    // 8 Descriptors
    part(&["8"], Shall, "A file with VI lines or ANC packets carries the VI or ANC Data Descriptor", "ST 2067-5 reports a file whose essence container label is the VI or ANC mapping without the descriptor; a file with VI or ANC elements under another label is not", &["ST2067-5/VbiDescriptorMissing", "ST2067-5/AncDescriptorMissing"]),
    nc(&["8"], Shall, "The descriptor is associated with a Data Track as ST 377-1 says", "not checked as a rule of its own: which track the descriptor describes is not compared against this clause"),
    // Annex B padding schemes
    nc(&["B"], Should, "Payload Array padding is zero", "not checked: the padding bytes are not read"),
    na(&["B.1"], Shall, "Scheme B.1: each payload array is padded so the next byte is four-byte aligned from the element key", "defines one of the padding schemes §5.4 lets a file follow; whether a file follows one is the §5.4 requirement"),
    na(&["B.2"], Shall, "Scheme B.2: each payload array is padded so each structure is a multiple of four bytes", "defines one of the padding schemes §5.4 lets a file follow; whether a file follows one is the §5.4 requirement"),
    na(&["B.3"], Shall, "Scheme B.3: each payload array is padded to a multiple of four bytes", "defines one of the padding schemes §5.4 lets a file follow; whether a file follows one is the §5.4 requirement"),
    na(&["B.4"], Shall, "Scheme B.4: the last payload array is padded so the element is a multiple of four bytes", "defines one of the padding schemes §5.4 lets a file follow; whether a file follows one is the §5.4 requirement"),
    na(&["B.5"], Shall, "Scheme B.5: no payload array has padding", "defines one of the padding schemes §5.4 lets a file follow; whether a file follows one is the §5.4 requirement"),
];

/// Rules that check what an edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[];
