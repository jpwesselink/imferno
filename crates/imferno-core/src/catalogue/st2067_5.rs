//! Rule table: SMPTE ST 2067-5 (IMF Essence Component).
//!
//! ST 2067-2 §5.1.1 requires Track Files to conform to ST 2067-5: the
//! 2013 and 2016 editions of ST 2067-2 reference ST 2067-5:2013, the 2020
//! edition references ST 2067-5:2020.
//!
//! Every row checked against the text of its edition (C1/C4).

#![allow(non_upper_case_globals)]

use crate::catalogue::st2067_2::St2067_2Edition;
use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-5 (Essence Component) imferno knows.
    pub enum St2067_5Edition for Spec::St2067_5 {
        V2013 => "2013",
        V2020 => "2020",
    }
}

impl St2067_5Edition {
    /// The ST 2067-5 edition an ST 2067-2 edition normatively references.
    pub const fn for_core(core: St2067_2Edition) -> Self {
        match core {
            St2067_2Edition::V2013 | St2067_2Edition::V2016 => Self::V2013,
            St2067_2Edition::V2020 => Self::V2020,
        }
    }
}

type E = St2067_5Edition;

/// The Operational Pattern qualifier bits are not those of an IMF Essence
/// Component (internal essence, stream file, uni-track).
pub static OperationalPatternQualifier: Rule<E> = Rule {
    name: "OperationalPatternQualifier",
    category: Category::Container,
    description: "Operational Pattern UL byte 15 qualifier bits 1-3 shall be 0 (internal essence, stream file, uni-track).",
    example: Some("Operational Pattern UL 060e2b34.04010102.0d010201.01010900: qualifier 0x09 sets bit 3 (multi-track)"),
    editions: &[
        checked(E::V2013, "5.2.1", Shall).interpret(QUALIFIER, None),
        checked(E::V2020, "5.2.1", Shall).interpret(QUALIFIER, None),
    ],
};

const QUALIFIER: &str = "Only bits 1-3 are checked here. The marker bit 0 is an ST 377-1 §8.3.3 requirement (OperationalPatternMarkerBit); bits 4-7 are reserved (ST 377-1 Table 11) and not checked.";

/// The KAG size of an IMF Essence Component is not 1.
pub static KagSizeNotOne: Rule<E> = Rule {
    name: "KagSizeNotOne",
    category: Category::Container,
    description: "IMF Essence Components shall have a KAG size of 1, unless this requirement conflicts with the underlying essence container specification (§5.2.5).",
    example: Some("A track file whose header partition pack carries KAGSize 512."),
    editions: &[
        checked(E::V2013, "5.2.5", Shall).interpret(KAG, None),
        checked(E::V2020, "5.2.5", Shall).interpret(KAG, None),
    ],
};

const KAG: &str = "Checked on the KAGSize of the header partition pack and, when found, the footer partition pack. None of the essence container specifications IMF track files use is known to set another KAG size, so the §5.2.5 exception is not applied; §5.1.1 item 12 states the requirement without it.";

/// An IMF Essence Component specifies more than one essence container label.
pub static EssenceContainerLabelNotSingle: Rule<E> = Rule {
    name: "EssenceContainerLabelNotSingle",
    category: Category::Container,
    description: "IMF Essence Components shall each specify one essence container label that corresponds to the essence container used in the file (§5.2.2).",
    example: Some("A track file whose header partition pack batch lists both the WAVE clip-wrapped and the JPEG 2000 frame-wrapped container labels."),
    editions: &[
        checked(E::V2013, "5.2.2", Shall).interpret(LABEL, None),
        checked(E::V2020, "5.2.2", Shall).interpret(LABEL, None),
    ],
};

const LABEL: &str = "Checked on the EssenceContainers batch of the header partition pack. The Generic Container multiple-wrappings label (060e2b34.0401010x.0d010301.027f01xx) that some writers add next to the specific label is not counted, as it names no essence container of its own. Whether the label corresponds to the container used is PartitionEssenceContainersIncomplete (ST 377-1 §7.1).";

/// A closed and complete IMF Essence Component has no Random Index Pack.
pub static RandomIndexPackMissing: Rule<E> = Rule {
    name: "RandomIndexPackMissing",
    category: Category::Container,
    description: "All IMF Essence Components, when closed and complete, shall contain a Random Index Pack (RIP) as per SMPTE ST 377-1 (§5.1.5).",
    example: Some("A track file with a Closed Complete footer partition that ends without a Random Index Pack"),
    editions: &[
        checked(E::V2013, "5.1.5", Shall).interpret(RIP, None),
        checked(E::V2020, "5.1.5", Shall).interpret(RIP, None),
    ],
};

const RIP: &str = "A file is taken as closed and complete when its header or footer partition pack says Closed Complete. The RIP is looked for at the end of the file, through the overall length in its last four bytes; a RIP whose key, length or entries do not match ST 377-1 §12 is not found. Not checked when the footer partition could not be located.";

/// Neither the header nor the footer partition of an IMF Essence Component
/// is marked closed and complete.
pub static NotClosedComplete: Rule<E> = Rule {
    name: "NotClosedComplete",
    category: Category::Container,
    description: "When the writing operation is finished, the header or footer shall be marked closed and complete (§5.3).",
    example: Some("A track file whose header and footer partition packs both say Closed Incomplete"),
    editions: &[
        checked(E::V2013, "5.3", Shall).interpret(CLOSED, None),
        checked(E::V2020, "5.3", Shall).interpret(CLOSED, None),
    ],
};

const CLOSED: &str = "A Track File in a package is taken as finished. The status of the header partition pack and, when found, the footer partition pack are read; neither being Closed Complete is reported. Not checked when the footer partition could not be located. Whether the header metadata of an Open header partition is repeated in the footer is ST 377-1 §6.2.4 (HeaderPartitionOpen).";

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &OperationalPatternQualifier,
    &KagSizeNotOne,
    &EssenceContainerLabelNotSingle,
    &RandomIndexPackMissing,
    &NotClosedComplete,
];
