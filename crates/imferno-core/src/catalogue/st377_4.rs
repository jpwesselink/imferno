//! Rule table: SMPTE ST 377-4 (MXF Multichannel Audio Labeling).
//!
//! Every row checked against the text of its edition (C1/C4; 2021 rows C17).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{May, Shall};
use crate::diagnostics::rule::{absent, checked, AnyRule, Rule, Spec};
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

/// Which labels the Dictionary ID and Tag Symbol rules read.
const REQUIRED_ITEM: &str = "Checked on every AudioChannel, SoundfieldGroup and GroupOfSoundfieldGroups label sub-descriptor of a Wave PCM Audio Track File (Tables 4, 5 and 6 take in the items Table 3 requires). The ST 2067-201 IAB Soundfield label, a subclass too, is reported by the ST 2067-201 rule of the same name; the ADM (ST 2131) and MGA (ST 2127-1) soundfield group labels are not read. An item counts as present when the set carries it, whatever its value.";
/// [`REQUIRED_ITEM`] with the note on the cited 2011 edition.
const REQUIRED_ITEM_2012: &str = "Checked on every AudioChannel, SoundfieldGroup and GroupOfSoundfieldGroups label sub-descriptor of a Wave PCM Audio Track File (Tables 4, 5 and 6 take in the items Table 3 requires). The ST 2067-201 IAB Soundfield label, a subclass too, is reported by the ST 2067-201 rule of the same name; the ADM (ST 2131) and MGA (ST 2127-1) soundfield group labels are not read. An item counts as present when the set carries it, whatever its value. ST 2067-2:2013 and :2016 cite \"ST 377-4:2011\", which never existed (ST 377-4 was approved on 14 March 2012); the citation is read as this edition.";

/// Every MCA label sub-descriptor shall carry an MCA Label Dictionary ID (§6.3 Table 3, Req).
pub static MCALabelDictionaryIDMissing: Rule<E> = Rule {
    name: "MCALabelDictionaryIDMissing",
    category: Category::Audio,
    description: "An MCA label sub-descriptor (AudioChannel, SoundfieldGroup or GroupOfSoundfieldGroups) has no MCA Label Dictionary ID, which Table 3 makes required on every label: without it the label does not say what channel or soundfield it is.",
    example: Some("<AudioChannelLabelSubDescriptor><MCATagSymbol>chL</MCATagSymbol>…</AudioChannelLabelSubDescriptor>  <!-- no <MCALabelDictionaryID> -->"),
    editions: &[
        checked(E::V2012, "6.3", Shall).interpret(REQUIRED_ITEM_2012, None),
        checked(E::V2021, "6.3", Shall).interpret(REQUIRED_ITEM, None),
    ],
};

/// Every MCA label sub-descriptor shall carry an MCA Tag Symbol (§6.3 Table 3, Req).
pub static MCATagSymbolMissing: Rule<E> = Rule {
    name: "MCATagSymbolMissing",
    category: Category::Audio,
    description: "An MCA label sub-descriptor (AudioChannel, SoundfieldGroup or GroupOfSoundfieldGroups) has no MCA Tag Symbol, which Table 3 makes required on every label.",
    example: Some("<SoundfieldGroupLabelSubDescriptor><MCALabelDictionaryID>…</MCALabelDictionaryID>…</SoundfieldGroupLabelSubDescriptor>  <!-- no <MCATagSymbol> -->"),
    editions: &[
        checked(E::V2012, "6.3", Shall).interpret(REQUIRED_ITEM_2012, None),
        checked(E::V2021, "6.3", Shall).interpret(REQUIRED_ITEM, None),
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

/// What the 2021-only item rules read.
const LABEL_ITEMS_2021: &str = "Checked on every MCA label sub-descriptor of the Track File (in an IMF package only an IAB Track File whose ST 2067-201 edition (determined or assumed) is :2026 uses this edition). An item counts as present when the set carries it.";

/// MCA Partition Number shall be present if and only if MCA Partition Kind is present (2021 §6.3.12).
pub static MCAPartitionNumberKindUnpaired: Rule<E> = Rule {
    name: "MCAPartitionNumberKindUnpaired",
    category: Category::Audio,
    description: "MCA Partition Number shall be present if and only if MCA Partition Kind is present (2021 §6.3.12): a label carries one of the two without the other.",
    example: Some("<MCAPartitionKind>REEL</MCAPartitionKind>  <!-- no <MCAPartitionNumber> -->"),
    editions: &[
        absent(E::V2012).verified(),
        checked(E::V2021, "6.3.12", Shall).interpret(LABEL_ITEMS_2021, None),
    ],
};

/// MCA Content shall only be present when MCA Use Class is present (2021 §6.3.15).
pub static MCAContentWithoutUseClass: Rule<E> = Rule {
    name: "MCAContentWithoutUseClass",
    category: Category::Audio,
    description: "MCA Content shall only be present when the MCA Use Class item is present (2021 §6.3.15): a label carries MCA Content without MCA Use Class.",
    example: Some("<MCAContent>PRM</MCAContent>  <!-- no <MCAUseClass> -->"),
    editions: &[
        absent(E::V2012).verified(),
        checked(E::V2021, "6.3.15", Shall).interpret(LABEL_ITEMS_2021, None),
    ],
};

/// MCA Use Class shall only be present when MCA Content is present (2021 §6.3.16).
pub static MCAUseClassWithoutContent: Rule<E> = Rule {
    name: "MCAUseClassWithoutContent",
    category: Category::Audio,
    description: "MCA Use Class shall only be present when the MCA Content item is present (2021 §6.3.16): a label carries MCA Use Class without MCA Content.",
    example: Some("<MCAUseClass>FCMP</MCAUseClass>  <!-- no <MCAContent> -->"),
    editions: &[
        absent(E::V2012).verified(),
        checked(E::V2021, "6.3.16", Shall).interpret(LABEL_ITEMS_2021, None),
    ],
};

/// MCA Spoken Language Attribute shall not be present when the RFC 5646 Spoken Language is absent or null (2021 §6.3.19).
pub static SpokenLanguageAttributeWithoutLanguage: Rule<E> = Rule {
    name: "SpokenLanguageAttributeWithoutLanguage",
    category: Category::Audio,
    description: "If the RFC 5646 Spoken Language item is absent or null, the MCA Spoken Language Attribute shall not be present (2021 §6.3.19).",
    example: Some("<MCASpokenLanguageAttribute>ORIGINAL</MCASpokenLanguageAttribute>  <!-- no <RFC5646SpokenLanguage> -->"),
    editions: &[
        absent(E::V2012).verified(),
        checked(E::V2021, "6.3.19", Shall).interpret("Checked on every MCA label sub-descriptor of the Track File (in an IMF package only an IAB Track File whose ST 2067-201 edition (determined or assumed) is :2026 uses this edition). An empty RFC 5646 Spoken Language counts as null.", None),
    ],
};

/// RFC 5646 Additional Spoken Languages shall not be present when the RFC 5646 Spoken Language is absent (2021 §6.3.20).
pub static AdditionalSpokenLanguagesWithoutLanguage: Rule<E> = Rule {
    name: "AdditionalSpokenLanguagesWithoutLanguage",
    category: Category::Audio,
    description: "If the RFC 5646 Spoken Language is absent, the RFC 5646 Additional Spoken Languages shall not be present (2021 §6.3.20).",
    example: Some("<RFC5646AdditionalSpokenLanguages>fr</RFC5646AdditionalSpokenLanguages>  <!-- no <RFC5646SpokenLanguage> -->"),
    editions: &[
        absent(E::V2012).verified(),
        checked(E::V2021, "6.3.20", Shall).interpret(LABEL_ITEMS_2021, None),
    ],
};

/// RFC 5646 Additional Spoken Languages shall list RFC 5646 tags separated by white space (2021 §6.3.20).
pub static AdditionalSpokenLanguagesSyntax: Rule<E> = Rule {
    name: "AdditionalSpokenLanguagesSyntax",
    category: Category::Audio,
    description: "The RFC 5646 Additional Spoken Languages item, if present, shall list additional spoken languages with entries conforming to RFC 5646, separated by white space (2021 §6.3.20): an entry is not a well-formed RFC 5646 language tag.",
    example: Some("<RFC5646AdditionalSpokenLanguages>fr en_US</RFC5646AdditionalSpokenLanguages>  <!-- \"en-US\" -->"),
    editions: &[
        absent(E::V2012).verified(),
        checked(E::V2021, "6.3.20", Shall).interpret("The value is split at space, tab, carriage return and line feed; each entry is checked against the RFC 5646 Language-Tag syntax (well-formedness), not against the IANA registry. An empty value lists no entry and is not reported.", None),
    ],
};

/// MCA Additional Language Attributes shall not be present when the RFC 5646 Additional Spoken Languages item is absent (2021 §6.3.21).
pub static AdditionalLanguageAttributesWithoutLanguages: Rule<E> = Rule {
    name: "AdditionalLanguageAttributesWithoutLanguages",
    category: Category::Audio,
    description: "If the RFC 5646 Additional Spoken Languages item is absent, the MCA Additional Spoken Language Attributes shall not be present (2021 §6.3.21).",
    example: Some("<MCAAdditionalLanguageAttributes>ORIGINAL</MCAAdditionalLanguageAttributes>  <!-- no <RFC5646AdditionalSpokenLanguages> -->"),
    editions: &[
        absent(E::V2012).verified(),
        checked(E::V2021, "6.3.21", Shall).interpret(LABEL_ITEMS_2021, None),
    ],
};

/// An attribute entry for each additional spoken language (2021 §6.3.21); the sentence names the MCA Spoken Language Attribute.
pub static AdditionalLanguageAttributesCount: Rule<E> = Rule {
    name: "AdditionalLanguageAttributesCount",
    category: Category::Audio,
    description: "There shall be an attribute entry for each RFC 5646 Additional Spoken Languages language, separated by white space (2021 §6.3.21): the MCA Additional Language Attributes of a label have another number of entries than its additional spoken languages.",
    example: Some("<RFC5646AdditionalSpokenLanguages>fr de</RFC5646AdditionalSpokenLanguages> <MCAAdditionalLanguageAttributes>ORIGINAL</MCAAdditionalLanguageAttributes>"),
    editions: &[
        absent(E::V2012).verified(),
        checked(E::V2021, "6.3.21", Shall)
            .severity(Severity::Warning)
            .reason("The sentence says the MCA Spoken Language Attribute shall contain an entry for each additional spoken language, but that item depicts the primary spoken language (§6.3.19). Read as the MCA Additional Spoken Language Attributes, the subject of the subclause, the entries are counted; that reading is not the literal text, so a mismatch is a warning, not an error.")
            .interpret("Both values are split at space, tab, carriage return and line feed and the entries are counted. Checked only when a label carries both items.", None),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &MCALinkIDMissing,
    &MCALabelDictionaryIDMissing,
    &MCATagSymbolMissing,
    &SoundfieldGroupLinkIDMismatch,
    &MCALinkIDNotUnique,
    &MCATagSymbolSyntax,
    &SoundfieldGroupUnreferenced,
    &RFC5646SpokenLanguageSyntax,
    &MCAPartitionNumberKindUnpaired,
    &MCAContentWithoutUseClass,
    &MCAUseClassWithoutContent,
    &SpokenLanguageAttributeWithoutLanguage,
    &AdditionalSpokenLanguagesWithoutLanguage,
    &AdditionalSpokenLanguagesSyntax,
    &AdditionalLanguageAttributesWithoutLanguages,
    &AdditionalLanguageAttributesCount,
];
