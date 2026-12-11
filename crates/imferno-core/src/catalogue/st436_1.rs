//! Rule table: SMPTE ST 436-1 (MXF Mappings for VI Lines and Ancillary
//! Data Packets), the wrapping of IMF Ancillary Data Track Files.
//!
//! All three editions of ST 2067-2 cite the 2013 edition (§5.5), as does
//! ST 2067-5:2020. The layout of each ANC and VI element, the descriptor
//! and the essence container label are checked by ST 2067-2 and ST 2067-5
//! rules; the rules here check what ST 436-1 asks beyond that layout: one
//! element key throughout, the structures in line order, and an ANC packet
//! that runs from its DID to the end of its user data.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 436-1 imferno knows.
    pub enum St436_1Edition for Spec::St436_1 {
        V2013 => "2013",
    }
}

type E = St436_1Edition;

/// The scope note every row ends with.
macro_rules! scope {
    () => {
        " Applied to the Ancillary Data Track Files of a package (an ANC or VBI Data Descriptor in the header metadata) whose elements have the layout of Table 7 or Table 4 (see ST 2067-2 AncillaryElementMalformed); elements larger than 4 MiB and encrypted essence are not read."
    };
}

/// The ANC element key changes within the Generic Container (§7.1).
pub static AncElementKeyNotConstant: Rule<E> = Rule {
    name: "AncElementKeyNotConstant",
    category: Category::Data,
    description: "The value of the ANC Element Key shall be constant throughout the entire Generic Container (§7.1): an ANC element carries another key than the first.",
    example: Some("ANC elements keyed …17010201, then one keyed …17010202"),
    editions: &[checked(E::V2013, "7.1", Shall).interpret(
        concat!(
            "The keys of the frame-wrapped ANC elements of the essence partitions (key byte 13 17h, byte 15 02h) are compared, all 16 bytes, with the first one. ST 436-1 has no such sentence for VI elements. Once per Track File, at the first element with another key, with how many there are.",
            scope!()
        ),
        None,
    )],
};

/// The structures of a progressive frame are not in line number order (§5.1).
pub static StructuresNotInLineOrder: Rule<E> = Rule {
    name: "StructuresNotInLineOrder",
    category: Category::Data,
    description: "For progressive images, the VI Structures and ANC Structures of an element shall be in line number sequence (§5.1): a structure has a lower Line Number than the one before it.",
    example: Some("An ANC element with packets on lines 9 and then 8, both Wrapping Type 04h (VANC progressive frame)"),
    editions: &[checked(E::V2013, "5.1", Shall).interpret(
        concat!(
            "Checked between consecutive structures of an element that both have a progressive frame Wrapping Type (04h, and 14h for HANC): a lower Line Number than the one before is reported, an equal one is not (several packets on one line). Interlaced images, as frames or fields, and progressive segmented frames are not checked: their field order depends on how the format numbers its lines (ST 377-1 Annex G.1.4), which the element does not say. Once per Track File, at the first such structure, with how many elements have one.",
            scope!()
        ),
        None,
    )],
};

/// An 8-bit ANC packet does not run from its DID to the end of its user data, or a 10-bit one to its checksum (§7.2).
pub static AncPacketSampleCount: Rule<E> = Rule {
    name: "AncPacketSampleCount",
    category: Category::Data,
    description: "An 8-bit ANC Payload Array shall hold the packet's words from the DID to the last user data word, a 10-bit one from the DID to the checksum (§7.2): the Payload Sample Count is not the Data Count plus 3 (8-bit) or plus 4 (10-bit).",
    example: Some("An 8-bit ANC packet with Data Count 2 and a Payload Sample Count of 9"),
    editions: &[checked(E::V2013, "7.2", Shall).interpret(
        concat!(
            "The words are DID, SDID or DBN, Data Count, the user data words the Data Count gives (its low 8 bits) and, for a 10-bit coding, the checksum, so the Payload Sample Count of an 8-bit packet (codings 4, 5) is the Data Count plus 3 and of a 10-bit packet (7, 8) plus 4. A count below 3 is reported too. The codings with luma and color difference samples together (6, 9) are not checked, as how the words of the two are placed is not given, and neither are the codings of a packet with a parity error (10, 11, 12): such a packet is one known or found to be in error, so its Data Count cannot be trusted. Whether the words are those of the source packet is not in the file. Once per Track File, at the first such packet, with how many there are.",
            scope!()
        ),
        None,
    )],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &AncElementKeyNotConstant,
    &StructuresNotInLineOrder,
    &AncPacketSampleCount,
];
