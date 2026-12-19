//! Rule table: SMPTE ST 2067-103 (Output Profile List — Common Audio
//! Definitions and Macros).
//!
//! Both editions use the namespace `http://www.smpte-ra.org/schemas/2067-103/2014`.
//! They differ in the MCA dictionary handle: 2014 writes
//! `?MCADictionaryLabelID=`, 2021 corrects it to `?MCALabelDictionaryID=`.
//! Every row checked against the text of its edition.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-103 (OPL common audio macros) imferno knows.
    pub enum St2067_103Edition for Spec::St2067_103 {
        V2014 => "2014",
        V2021 => "2021",
    }
}

type E = St2067_103Edition;

const STRUCTURE: &str = "The elements of Tables 2-4 as the OPL checks read them (the schema check reports the same faults, except the relative path, as rules of the ST 2067-103 schema): an OutputEntityList with at least one OutputAudioChannel, each with a Handle that is a relative path (§6.3.2) and an InputEntityList of at least one InputEntity with a Handle; a Gain is a decimal from -20 to 20 with at most one fraction digit.";

/// An Audio Routing and Mixing Macro does not follow Tables 2-4 (§6.2).
pub static AudioRoutingStructure: Rule<E> = Rule {
    name: "AudioRoutingStructure",
    category: Category::Structure,
    description: "An Audio Routing and Mixing Macro shall be a Macro of type AudioRoutingMixingMacroType as specified in Table 2, with output channels and input entities as in Tables 3 and 4 (§6.2).",
    example: Some("<Gain>-25.0</Gain>"),
    editions: &[
        checked(E::V2014, "6.2", Shall).interpret(STRUCTURE, None),
        checked(E::V2021, "6.2", Shall).interpret(STRUCTURE, None),
    ],
};

/// Two output channels of one macro have the same Handle (§6.2.1).
pub static DuplicateOutputChannelHandle: Rule<E> = Rule {
    name: "DuplicateOutputChannelHandle",
    category: Category::Reference,
    description: "No two OutputAudioChannel elements of the OutputEntityList shall have identical Handle elements (§6.2.1).",
    example: Some("Two OutputAudioChannel elements with <Handle>left</Handle>."),
    editions: &[
        checked(E::V2014, "6.2.1", Shall),
        checked(E::V2021, "6.2.1", Shall),
    ],
};

/// Two input entities of one output channel have the same Handle (§6.3.3).
pub static DuplicateInputEntityHandle: Rule<E> = Rule {
    name: "DuplicateInputEntityHandle",
    category: Category::Reference,
    description: "No two InputEntity elements of an InputEntityList shall have the same Handle value (§6.3.3).",
    example: Some("An OutputAudioChannel mixing the same input channel twice."),
    editions: &[
        checked(E::V2014, "6.3.3", Shall),
        checked(E::V2021, "6.3.3", Shall),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &AudioRoutingStructure,
    &DuplicateOutputChannelHandle,
    &DuplicateInputEntityHandle,
];
