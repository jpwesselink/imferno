//! Requirements of SMPTE ST 2067-103 (Output Profile List — Common Audio
//! Definitions and Macros), editions 2014 and 2021 (clause per edition, in
//! that order).
//!
//! The editions differ only in the keyword of the MCA dictionary Handle
//! (§5) and publish the same schema, which the schema check validates the
//! macro against; the OPL checks also check its elements, with a rule of
//! their own.

use super::ReqStrength::{Shall, ShallNot};
use super::{c, na, nc, nm, part, Entry, Uncounted};
use super::{DEF, FREE_TEXT, PROCESS, SPECS};

/// The schema rules of the macro (Tables 2-4) and its OPL check.
const MACRO: &[&str] = &[
    "AudioRoutingMixingMacroTypeElementMissing",
    "AudioRoutingMixingMacroTypeUnexpectedElement",
    "AudioRoutingMixingMacroTypeValueInvalid",
    "AudioRoutingMixingMacroTypeUnexpectedAttribute",
    "OutputEntityListElementMissing",
    "OutputEntityListUnexpectedElement",
    "OutputEntityListUnexpectedAttribute",
    "OutputAudioChannelTypeElementMissing",
    "OutputAudioChannelTypeUnexpectedElement",
    "OutputAudioChannelTypeUnexpectedAttribute",
    "InputEntityListElementMissing",
    "InputEntityListUnexpectedElement",
    "InputEntityListUnexpectedAttribute",
    "InputEntityTypeElementMissing",
    "InputEntityTypeUnexpectedElement",
    "InputEntityTypeValueInvalid",
    "InputEntityTypeUnexpectedAttribute",
    "AudioRoutingStructure",
];
/// What the MCA Handle checks leave out.
const MCA: &str = "that the Virtual Track is one of the CPL is checked; that it holds an audio channel with that label value is not (the labels are in the Track File's descriptors)";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 XML Schema
    na(&["4.1", "4.1"], Shall, "The prose takes precedence over the schema", DEF),
    na(&["4.2", "4.2"], Shall, "Changed schemas or semantics use another target namespace, and no two schemas share one", SPECS),
    // 5 Additional Handles
    part(&["5", ""], Shall, "A ?MCADictionaryLabelID= Handle names the channel of the Virtual Track with that MCA Dictionary Label ID", MCA, &["ST2067-100/HandleUnresolved"]),
    part(&["", "5"], Shall, "A ?MCALabelDictionaryID= Handle names the channel of the Virtual Track with that MCA label dictionary ID", MCA, &["ST2067-100/HandleUnresolved"]),
    part(&["5", "5"], Shall, "A ?MCALinkID= Handle names the channel of the Virtual Track with that MCA Link ID", MCA, &["ST2067-100/HandleUnresolved"]),
    part(&["5", "5"], Shall, "A ?MCATagSymbol= Handle names the channel of the Virtual Track with that MCA Tag Symbol", MCA, &["ST2067-100/HandleUnresolved"]),
    // 6 Audio Routing Macro
    na(&["6.1", "6.1"], Shall, "The schema definitions of Clause 6 belong to the schema of Table 1", "concerns the schema document itself"),
    c(&["6.2", "6.2"], Shall, "An Audio Routing and Mixing Macro has the type AudioRoutingMixingMacroType of Table 2", MACRO),
    c(&["6.2.1", "6.2.1"], ShallNot, "No two OutputAudioChannel elements have the same Handle", &["DuplicateOutputChannelHandle"]),
    nm(&["6.3.1", "6.3.1"], Shall, "The Annotation of an output channel describes it", FREE_TEXT),
    c(&["6.3.2", "6.3.2"], Shall, "The Handle of an output channel is a Handle in the context of the macro", &["AudioRoutingStructure"]),
    na(&["6.3.3", "6.3.3"], Shall, "InputEntityList holds the inputs the output channel is computed from", DEF),
    c(&["6.3.3", "6.3.3"], ShallNot, "No two InputEntity elements of a list have the same Handle", &["DuplicateInputEntityHandle"]),
    nc(&["6.3.3", "6.3.3"], Shall, "All channels an output channel mixes have the same audio characteristics and duration", "needs the sampling rate, bit depth and duration of each referenced channel, which are in the CPL and its Track Files; not compared"),
    part(&["6.4.1", "6.4.1"], Shall, "The Handle of an InputEntity is a Handle that names one audio channel", "that the Handle is a relative path naming something in the OPL or its CPL is checked; that what it names is a single audio channel is not", &["ST2067-100/HandleNotRelativePath", "ST2067-100/HandleUnresolved"]),
    na(&["6.4.2", "6.4.2"], Shall, "Gain is the gain applied to the input channel", DEF),
    na(&["6.4.2", "6.4.2"], Shall, "Gain is in dB", DEF),
    // 7 Processing Model
    na(&["7", "7"], Shall, "The macro outputs one audio channel per OutputAudioChannel", PROCESS),
    na(&["7", "7"], Shall, "Each output sample is the sum of the input samples, each scaled by its gain", PROCESS),
    // 8 Output Audio Channel Handles
    na(&["8", "8"], Shall, "Each output channel is available to other macros under its Handle", "defines the Handles of the macro's outputs"),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[];
