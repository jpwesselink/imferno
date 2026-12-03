//! Rule table: SMPTE ST 377-4 (MXF Multichannel Audio Labeling).
//!
//! Every row checked against the text of its edition (C1/C4; 2021 rows C17).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{May, Shall};
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 377-4 (MXF Multichannel Audio Labeling) imferno knows.
    pub enum St377_4Edition for Spec::St377_4 {
        V2012 => "2012",
        V2021 => "2021",
    }
}

type E = St377_4Edition;

/// The interpretation note on every 2012 row.
const ST_377_4_2011: &str = "ST 2067-2:2013 and :2016 cite \"ST 377-4:2011\", which never existed (ST 377-4 was approved on 14 March 2012); the citation is read as this edition.";

/// Every MCA sub-descriptor shall carry an MCALinkID (§6.3 Table 3, Req).
pub static MCALinkIDMissing: Rule<E> = Rule {
    name: "MCALinkIDMissing",
    category: Category::Audio,
    description: "Every MCA label sub-descriptor (AudioChannel, SoundfieldGroup, GroupOfSoundfieldGroups and the ST 2067-201 IAB Soundfield label) shall carry an MCALinkID (§6.3 Table 3, Req).",
    example: Some("<AudioChannelLabelSubDescriptor>…</AudioChannelLabelSubDescriptor>  <!-- no <MCALinkID> child -->"),
    editions: &[
        checked(E::V2012, "6.3", Shall).interpret(ST_377_4_2011, None),
        checked(E::V2021, "6.3", Shall),
    ],
};

/// AudioChannelLabelSubDescriptor SoundfieldGroupLinkID shall be the MCALinkID of a SoundfieldGroupLabelSubDescriptor (§6.4.1).
pub static SoundfieldGroupLinkIDMismatch: Rule<E> = Rule {
    name: "SoundfieldGroupLinkIDMismatch",
    category: Category::Audio,
    description: "AudioChannelLabelSubDescriptor SoundfieldGroupLinkID shall be the MCALinkID of the SoundfieldGroupLabelSubDescriptor the channel belongs to; no SoundfieldGroup in the file carries it (§6.4.1).",
    example: Some("<AudioChannelLabelSubDescriptor><SoundfieldGroupLinkID>urn:uuid:abc…</SoundfieldGroupLinkID></AudioChannelLabelSubDescriptor>  <!-- but the only SoundfieldGroupLabelSubDescriptor MCALinkID = urn:uuid:def… -->"),
    editions: &[
        checked(E::V2012, "6.4.1", Shall).interpret(ST_377_4_2011, None),
        checked(E::V2021, "6.4.1", Shall),
    ],
};

/// Each MCALinkID shall uniquely identify its label instance (§6.3.2).
pub static MCALinkIDNotUnique: Rule<E> = Rule {
    name: "MCALinkIDNotUnique",
    category: Category::Audio,
    description: "Two MCA label sub-descriptors in one file carry the same MCALinkID; it shall uniquely identify the Audio Channel, Soundfield Group or Group of Soundfield Groups instance (§6.3.2).",
    example: Some("Two AudioChannelLabelSubDescriptors both with <MCALinkID>urn:uuid:bc2418a9…</MCALinkID>"),
    editions: &[
        checked(E::V2012, "6.3.2", Shall).interpret(ST_377_4_2011, None),
        checked(E::V2021, "6.3.2", Shall),
    ],
};

/// MCATagSymbol shall be 2 to 8 alphanumeric characters starting with an alpha character (§6.3.3).
pub static MCATagSymbolSyntax: Rule<E> = Rule {
    name: "MCATagSymbolSyntax",
    category: Category::Audio,
    description: "MCATagSymbol shall be 2 to 8 alphanumeric characters starting with an alpha character (§6.3.3).",
    example: Some("<MCATagSymbol>5.1</MCATagSymbol>  <!-- \"c51\", not \"5.1\" -->"),
    editions: &[
        checked(E::V2012, "6.3.3", Shall).interpret(ST_377_4_2011, None),
        checked(E::V2021, "6.3.3", Shall),
    ],
};

/// A SoundfieldGroupLabelSubDescriptor shall be referenced by one or more AudioChannelLabelSubDescriptors.
pub static SoundfieldGroupUnreferenced: Rule<E> = Rule {
    name: "SoundfieldGroupUnreferenced",
    category: Category::Audio,
    description: "A SoundfieldGroupLabelSubDescriptor shall be referenced by one or more AudioChannelLabelSubDescriptors (2012 §5.1.2, 2021 §5.1.2.1).",
    example: Some("<SoundfieldGroupLabelSubDescriptor><MCALinkID>urn:uuid:def…</MCALinkID></SoundfieldGroupLabelSubDescriptor>  <!-- no channel's SoundfieldGroupLinkID is urn:uuid:def… -->"),
    editions: &[
        checked(E::V2012, "5.1.2", Shall).interpret(ST_377_4_2011, None),
        checked(E::V2021, "5.1.2.1", Shall),
    ],
};

/// The RFC 5646 Spoken Language of an MCA label is not an RFC 5646 language tag (2012 §6.3.6; 2021 §6.3.6).
pub static RFC5646SpokenLanguageSyntax: Rule<E> = Rule {
    name: "RFC5646SpokenLanguageSyntax",
    category: Category::Audio,
    description: "The RFC 5646 Spoken Language item value shall be a hyphen-separated ISO-8 string conforming to RFC 5646 (2012 §6.3.6); it is an ISO7 string conforming to RFC 5646 (2021 §6.3.6): the value of an MCA label sub-descriptor is not a well-formed RFC 5646 language tag.",
    example: Some("<RFC5646SpokenLanguage>en_US</RFC5646SpokenLanguage>  <!-- \"en-US\" -->"),
    editions: &[
        checked(E::V2012, "6.3.6", Shall).interpret("The value is checked against the RFC 5646 Language-Tag syntax (well-formedness: language, extlang, script, region, variant, extension and private-use subtags, and the grandfathered tags); whether the subtags are in the IANA registry is not checked. ST 2067-2:2013 and :2016 cite \"ST 377-4:2011\", which never existed (ST 377-4 was approved on 14 March 2012); the citation is read as this edition.", None),
        checked(E::V2021, "6.3.6", May).severity(Severity::Warning).reason("2021 §6.3.6 states that the value is an ISO7 string conforming to RFC 5646, without a shall; a value that is not such a tag does not carry what the item is defined to carry, which is reported as a warning, not failed.").interpret("The value is checked against the RFC 5646 Language-Tag syntax (well-formedness); whether the subtags are in the IANA registry is not checked.", None),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &MCALinkIDMissing,
    &SoundfieldGroupLinkIDMismatch,
    &MCALinkIDNotUnique,
    &MCATagSymbolSyntax,
    &SoundfieldGroupUnreferenced,
    &RFC5646SpokenLanguageSyntax,
];
