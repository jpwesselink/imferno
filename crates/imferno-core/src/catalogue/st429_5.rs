//! Rule table: SMPTE ST 429-5 (D-Cinema Packaging — Timed Text Track
//! File), the wrapping of IMF timed text.
//!
//! ST 2067-2:2013 and :2016 cite the 2009 edition (as does ST 2067-50:2018,
//! through ST 2067-2:2016), ST 2067-2:2020 the 2017 edition. A Timed Text
//! Track File is checked against the edition its package's ST 2067-2
//! edition cites. What ST 2067-2 itself asks of the wrapping (the essence
//! container label, one essence element, the index table) is checked by
//! ST 2067-2 rules. The rules here read the Generic Stream partitions that
//! carry the Ancillary Resources (§6), how the sub-descriptors name them
//! (§7.5) and their encryption (§8).
//!
//! The 2017 edition puts what applies to digital cinema Track Files only in
//! its §11 (ST 429-3 structure, more than three partitions, the index table
//! in the footer); IMF Track Files are not checked against §11.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{absent, checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 429-5 (Timed Text Track File) imferno knows.
    pub enum St429_5Edition for Spec::St429_5 {
        V2009 => "2009",
        V2017 => "2017",
    }
}

type E = St429_5Edition;

/// The scope note every row ends with.
macro_rules! scope {
    () => {
        " Applied to the Timed Text Track Files of a package (a Timed Text Descriptor in the header metadata), against the edition the package's ST 2067-2 edition cites: 2009 for 2013 and 2016, 2017 for 2020."
    };
}

/// The same row in both editions, at clauses `a` (2009) and `b` (2017).
macro_rules! both {
    ($a:literal, $b:literal, $text:expr) => {
        &[
            checked(E::V2009, $a, Shall).interpret($text, None),
            checked(E::V2017, $b, Shall).interpret($text, None),
        ]
    };
}

/// Two Generic Stream partitions, or one and an essence partition, share a BodySID (§6, 2017 §6.1).
pub static GenericStreamBodySidNotDistinct: Rule<E> = Rule {
    name: "GenericStreamBodySidNotDistinct",
    category: Category::Container,
    description: "Each Generic Stream partition shall have a distinct BodySID (§6; 2017 §6.1): two Generic Stream partitions, or a Generic Stream partition and an essence partition, carry the same BodySID.",
    example: Some("Generic Stream partitions at bytes 9 000 and 12 000, both with BodySID 2"),
    editions: both!("6", "6.1", concat!(
        "A BodySID names one stream of the file (ST 410), so a Generic Stream partition's BodySID is compared with those of the other Generic Stream partitions and of the partitions that are not Generic Stream partitions (0 left out). This also reports a repeated Generic Stream, which ST 410 §8 writes as a new partition with the same BodySID and §6.1 (2017 §6.2) forbids. At most five places are named.",
        scope!()
    )),
};

/// KLV Fill comes between a Generic Stream partition pack and its resource (§6, 2017 §6.1).
pub static GenericStreamFillBeforeResource: Rule<E> = Rule {
    name: "GenericStreamFillBeforeResource",
    category: Category::Container,
    description: "A Generic Stream partition pack shall be immediately followed by the KLV item of its resource, with no KLV Fill in between (§6; 2017 §6.1).",
    example: Some("Generic Stream partition pack, KLV Fill, then the font resource"),
    editions: both!("6", "6.1", concat!(
        "Read from the items after each Generic Stream partition pack (after any header metadata and index bytes it counts): a KLV Fill item before the first item that is not fill is reported. Fill after the resource is not. At most five places are named.",
        scope!()
    )),
};

/// A Generic Stream partition holds more than one item besides fill (§6, 2017 §6.1).
pub static GenericStreamMoreThanOneItem: Rule<E> = Rule {
    name: "GenericStreamMoreThanOneItem",
    category: Category::Container,
    description: "Each Generic Stream partition shall contain exactly one Ancillary Resource, in a single KLV item (§6; 2017 §6.1): the partition holds more than one item that is not KLV Fill.",
    example: Some("A Generic Stream partition holding a PNG resource and a second data element"),
    editions: both!("6", "6.1", concat!(
        "The items after each Generic Stream partition pack (after any header metadata and index bytes it counts) are read, at most 16 of them: more than one item that is not KLV Fill is reported. A partition with no resource at all is AncillaryResourceStreamMismatch when a sub-descriptor names it, and otherwise not reported. At most five places are named.",
        scope!()
    )),
};

/// The resource of a Generic Stream partition is not the Default Generic Stream Data Element key with the bits §6 sets.
pub static AncillaryResourceKey: Rule<E> = Rule {
    name: "AncillaryResourceKey",
    category: Category::Container,
    description: "The Ancillary Resource KLV item shall have the Default Generic Stream Data Element key with Data Arrangement bit 1 zero, bits 3 and 2 one and zero, and Wrapping Signaling bits 1 to 3 zero (§6; 2017 §6.1).",
    example: Some("A font resource keyed 060e2b34.0101010c.0d010505.01000000 (a little-endian stream)"),
    editions: &[
        checked(E::V2009, "6", Shall)
            .severity(Severity::Warning)
            .reason("The 2009 Table 1 gives the key as 0d.01.05.05 (bytes 9 to 12), which sets bits 3 and 2 of the Data Arrangement byte to zero and one, against the prose of the same clause. §2 makes the prose authoritative over a table, so the prose is what is checked, but as a Warning: a file written after the table is not plainly wrong.")
            .interpret(concat!(
                "A Warning in 2009. Checked on the first item of each Generic Stream partition that is not fill, unless it is an encrypted triplet: bytes 1 to 7 and 9 to 11 as ST 410 Table 3 gives them (06 0e 2b 34 01 01 01, 0d 01 05), bytes 14 to 16 zero, and of byte 12 (Data Arrangement, ST 410 Table 4) bit 1 zero and bits 3 and 2 one and zero, of byte 13 (Wrapping Signaling, Table 5) bits 1 to 3 zero; that is byte 12 09h and byte 13 01h with the reserved bits zero. Byte 8 (version) and the marker and reserved bits are not compared. At most five places are named.",
                scope!()
            ), None),
        checked(E::V2017, "6.1", Shall).interpret(concat!(
            "Checked on the first item of each Generic Stream partition that is not fill, unless it is an encrypted triplet: bytes 1 to 7 and 9 to 11 as ST 410 Table 3 gives them (06 0e 2b 34 01 01 01, 0d 01 05), bytes 14 to 16 zero, and of byte 12 (Data Arrangement, ST 410 Table 4) bit 1 zero and bits 3 and 2 one and zero, of byte 13 (Wrapping Signaling, Table 5) bits 1 to 3 zero, as Table 1 (0d.01.05.09.01) has them. Byte 8 (version) and the marker and reserved bits are not compared. At most five places are named.",
            scope!()
        ), None),
    ],
};

/// A Generic Stream partition is indexed (§6.2, 2017 §6.3).
pub static GenericStreamIndexed: Rule<E> = Rule {
    name: "GenericStreamIndexed",
    category: Category::Container,
    description: "Generic Stream data shall not be indexed using MXF index tables (§6.2; 2017 §6.3): a Generic Stream partition holds index table bytes, or an index table segment gives a Generic Stream's BodySID.",
    example: Some("An index table segment in the footer with BodySID 2, the BodySID of a font's Generic Stream partition"),
    editions: both!("6.2", "6.3", concat!(
        "Reported for a Generic Stream partition whose pack gives an IndexByteCount other than 0, and for one whose BodySID an index table segment of any partition gives (the segments are read by the IndexByteCount of each partition; a partition whose index bytes cannot be read is skipped). An IndexSID other than 0 alone is not indexing: without index table segments it is ST 377-1's PartitionIndexSidMismatch (ST 410 §6.2.3 has a Generic Stream partition give IndexSID 0). At most five places are named.",
        scope!()
    )),
};

/// The sub-descriptors and the Generic Stream partitions do not pair up (§7.5).
pub static AncillaryResourceStreamMismatch: Rule<E> = Rule {
    name: "AncillaryResourceStreamMismatch",
    category: Category::Container,
    description: "The TimedTextDescriptor shall have one TimedTextResource sub-descriptor for each Ancillary Resource, whose EssenceStreamID is the BodySID of the Generic Stream partition holding it (§7.5, Annex A.3): a sub-descriptor names no Generic Stream partition, two sub-descriptors name the same one, or a partition is described by no sub-descriptor.",
    example: Some("A TimedTextResourceSubDescriptor with EssenceStreamID 9 in a file whose only Generic Stream partition has BodySID 2"),
    editions: both!("7.5", "7.5", concat!(
        "The EssenceStreamID of each DCTimedTextResourceSubDescriptor of the header metadata is compared with the BodySIDs of the Generic Stream partitions that hold a resource (an item other than fill): a sub-descriptor without an EssenceStreamID or whose stream is not there, a sub-descriptor that names the same stream as an earlier one (more sub-descriptors name a BodySID than partitions with a resource have it), and a partition with a resource whose BodySID no sub-descriptor names, are reported (an undescribed resource is either one the document does not reference, which §7.1 forbids, or one §7.5 leaves without its sub-descriptor). At most five places are named.",
        scope!()
    )),
};

/// An Ancillary Resource is encrypted while the Timed Text Resource is not (§8).
pub static AncillaryResourceEncryptedAlone: Rule<E> = Rule {
    name: "AncillaryResourceEncryptedAlone",
    category: Category::Security,
    description: "Ancillary Resources shall not be encrypted unless the Timed Text Resource is also encrypted (§8): a Generic Stream resource is an encrypted triplet while the essence is not.",
    example: Some("A plaintext timed text document with a PNG resource in an encrypted triplet"),
    editions: both!("8", "8", concat!(
        "The resource of a Generic Stream partition is taken as encrypted when its first item that is not fill is an encrypted triplet (ST 429-6); the Timed Text Resource when the essence partitions hold an encrypted triplet, and as plaintext when their first essence item is not one. When neither can be read (the essence partitions or their index bytes cannot be walked), nothing is reported. At most five places are named.",
        scope!()
    )),
};

/// An encrypted Ancillary Resource links another Cryptographic Context than the Timed Text Resource (§8).
pub static AncillaryResourceContextDiffers: Rule<E> = Rule {
    name: "AncillaryResourceContextDiffers",
    category: Category::Security,
    description: "An Ancillary Resource shall be encrypted using the same Cryptographic Context as the Timed Text Resource (§8): its encrypted triplet links another Cryptographic Context.",
    example: Some("Timed Text Resource triplet linking context 12…; a PNG resource triplet linking context 56…"),
    editions: both!("8", "8", concat!(
        "The Cryptographic Context Link of the encrypted triplet of each Generic Stream resource is compared with that of the first triplet of the essence partitions, which holds the Timed Text Resource. At most five places are named.",
        scope!()
    )),
};

/// The Sequence Number of an encrypted Ancillary Resource does not follow the Timed Text Resource's (§8).
pub static AncillaryResourceSequenceNumber: Rule<E> = Rule {
    name: "AncillaryResourceSequenceNumber",
    category: Category::Security,
    description: "When the MIC is present, the Sequence Number of the k-th encrypted Ancillary Resource shall be k greater than that of the Timed Text Resource (§8).",
    example: Some("Timed Text Resource Sequence Number 1; the first encrypted Ancillary Resource also 1"),
    editions: both!("8", "8", concat!(
        "Read from the encrypted triplets that hold the Timed Text Resource (the first triplet of the essence partitions) and the Ancillary Resources (the first item of each Generic Stream partition, in file order, counting only the encrypted ones). Compared only when the Ancillary Resource's triplet has a MIC item that is not empty and both Sequence Numbers can be read. The ST 429-6 Sequence Number rules read the essence partitions only, not the Generic Stream partitions. At most five places are named.",
        scope!()
    )),
};

/// A Timed Text Track File with Ancillary Resources has three partitions or fewer (2009 §7).
pub static PartitionsTooFew: Rule<E> = Rule {
    name: "PartitionsTooFew",
    category: Category::Container,
    description: "A Timed Text Track File shall contain more than three partitions when Ancillary Resources are present (§7 b).",
    example: Some("A header partition holding the essence, one Generic Stream partition and a footer: three partitions"),
    editions: &[
        checked(E::V2009, "7", Shall).interpret(concat!(
            "Ancillary Resources are taken as present when the file has a Generic Stream partition. The partitions are those of the Random Index Pack and those found back from the footer.",
            scope!()
        ), None),
        absent(E::V2017).interpret("2017 states this only for digital cinema Track Files (§11.2 c), which IMF Track Files are not.", None),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &GenericStreamBodySidNotDistinct,
    &GenericStreamFillBeforeResource,
    &GenericStreamMoreThanOneItem,
    &AncillaryResourceKey,
    &GenericStreamIndexed,
    &AncillaryResourceStreamMismatch,
    &AncillaryResourceEncryptedAlone,
    &AncillaryResourceContextDiffers,
    &AncillaryResourceSequenceNumber,
    &PartitionsTooFew,
];
