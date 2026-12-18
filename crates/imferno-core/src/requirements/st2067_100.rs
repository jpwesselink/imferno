//! Requirements of SMPTE ST 2067-100:2014 (Output Profile List).
//!
//! The macro types of ST 2067-101 and ST 2067-103 have no schema in
//! imferno, so the schema pass skips those macros (their Name included);
//! their structure is checked under their own standards.

use super::ReqStrength::{Shall, ShallNot};
use super::{c, na, nc, nm, nm_part, part, sum, x, Entry, Uncounted};
use super::{DEF, FREE_TEXT, MEANING, PROCESS, READERS, SPECS};

/// The OPL signature is not verified.
const SIGNATURE: &str =
    "imferno does not verify the signature of an OPL (it does for CPLs, Packing Lists and SCMs)";
/// Macros of other specifications.
const OTHER_MACROS: &str = "which elements of a macro of another specification hold Handles is defined by that specification, not by the files";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 General
    part(&["4.1"], Shall, "An OPL is an XML document with one OutputProfileList element", "a document that is not well-formed XML is not recognised as an OPL; it is reported only as an XML asset imferno cannot read, not as a broken OPL", &["IMFERNO/XmlAssetParseError"]),
    part(&["4.2"], Shall, "An OPL conforms to the schema of this standard", "the schema check skips the macros whose types it has no schema for (those of ST 2067-101, ST 2067-103 and other specifications), so their Name is not checked, and it does not report a Macro without an xsi:type, an instance of the abstract MacroType", &[
        "OutputProfileListTypeElementMissing",
        "OutputProfileListTypeUnexpectedElement",
        "OutputProfileListTypeValueInvalid",
        "OutputProfileListTypeUnexpectedAttribute",
        "ExtensionPropertiesElementMissing",
        "ExtensionPropertiesUnexpectedElement",
        "ExtensionPropertiesUnexpectedAttribute",
        "AliasListUnexpectedElement",
        "AliasListUnexpectedAttribute",
        "AliasUnexpectedElement",
        "AliasAttributeMissing",
        "AliasUnexpectedAttribute",
        "MacroListElementMissing",
        "MacroListUnexpectedElement",
        "MacroListUnexpectedAttribute",
        "MacroTypeElementMissing",
        "MacroTypeUnexpectedElement",
        "MacroTypeValueInvalid",
        "MacroTypeUnexpectedAttribute",
        "PresetMacroTypeElementMissing",
        "PresetMacroTypeUnexpectedElement",
        "PresetMacroTypeValueInvalid",
        "PresetMacroTypeUnexpectedAttribute",
        "UserTextTypeUnexpectedElement",
        "UserTextTypeValueInvalid",
        "UserTextTypeUnexpectedAttribute",
    ]),
    na(&["4.2"], Shall, "The prose takes precedence over the schema", DEF),
    na(&["4.2"], Shall, "The schema root element is as Table 1 gives it", "concerns the schema document itself"),
    nc(&["4.3"], Shall, "An OPL is encoded in UTF-8", "the encoding of an OPL is not checked (it is for CPLs)"),
    nc(&["4.4"], Shall, "The media type of an OPL is text/xml", "the Type the Packing List gives an OPL is not checked (it is for CPLs)"),
    na(&["4.5"], Shall, "Incompatible changes use another namespace, and no two incompatible schemas share one", SPECS),
    // 5.2 OutputProfileListType
    x(&["5.2.1"], Shall, "OutputProfileListType is as Table 2 defines it"),
    nm(&["5.2.3"], Shall, "Annotation describes the OPL", FREE_TEXT),
    nm(&["5.2.4"], Shall, "IssueDate is when the OPL was issued", MEANING),
    nm(&["5.2.5"], Shall, "Issuer names who created the OPL", FREE_TEXT),
    nm(&["5.2.6"], Shall, "Creator names the tool, facility and operator that created the OPL", FREE_TEXT),
    nm(&["5.2.7"], Shall, "CompositionPlaylistId is the Id of the CPL the OPL applies to", "the Id is what names the CPL: which Composition the OPL is meant for is recorded nowhere else, and that CPL may be delivered in another package"),
    na(&["5.2.8"], Shall, "Implementations ignore ExtensionProperties children of unknown namespaces", READERS),
    c(&["5.2.9"], Shall, "The handle attribute of an Alias is a Handle", &["HandleNotRelativePath", "HandleUnresolved"]),
    c(&["5.2.9"], ShallNot, "No two Alias elements have the same value", &["DuplicateAlias"]),
    x(&["5.2.10"], Shall, "MacroList holds an ordered list of Macro elements"),
    c(&["5.2.10"], ShallNot, "No two Macro elements have the same Name", &["DuplicateMacroName"]),
    sum(&["5.2.10"], Shall, "Macro elements meet the constraints of Clause 6", &["6"]),
    nc(&["5.2.11"], Shall, "Signer identifies the entity that signed the OPL", SIGNATURE),
    c(&["5.2.11"], Shall, "A Signer requires a Signature", &["SignerWithoutSignature"]),
    nc(&["5.2.11"], Shall, "With X.509, Signer holds one X509Data with one X509IssuerSerial that names the signing certificate", SIGNATURE),
    nc(&["5.2.12"], Shall, "Signature holds a signature authenticating the OPL", SIGNATURE),
    c(&["5.2.12"], Shall, "A Signature requires a Signer", &["SignatureWithoutSigner"]),
    nc(&["5.2.12"], Shall, "The signature is enveloped and covers the OutputProfileList element", SIGNATURE),
    nc(&["5.2.12"], Shall, "The signature is made by the signer the Signer names", SIGNATURE),
    // 5.3 MacroType, 5.4 HandleType, 5.5 MacroNameType
    part(&["5.3.1"], Shall, "MacroType is as Table 3 defines it", "checked on Preset Macros only: the schema check skips the macros of the other types and does not report a Macro without an xsi:type, an instance of the abstract MacroType", &["MacroTypeElementMissing", "MacroTypeValueInvalid", "PresetMacroTypeElementMissing", "PresetMacroTypeValueInvalid"]),
    nm(&["5.3.3"], Shall, "The Annotation of a Macro describes the macro instance", FREE_TEXT),
    Entry {
        rules: &["HandleNotRelativePath"],
        ..x(&["5.4"], Shall, "HandleType is as Table 4 defines it")
    },
    part(&["5.5"], Shall, "MacroNameType is as Table 5 defines it", "the Name pattern is checked on Preset Macros only: the schema check skips the macros of the other types", &["MacroTypeValueInvalid", "PresetMacroTypeValueInvalid"]),
    // 6 Macro Constraints
    nc(&["6"], Shall, "Each Macro has a type derived from MacroType", "a Macro without an xsi:type, an instance of the abstract MacroType, is not reported; whether a type of another specification derives from MacroType needs that specification's schema"),
    na(&["6"], Shall, "The type of a Macro identifies the specification that defines it", SPECS),
    na(&["6"], Shall, "The specification of a macro type defines its inputs, the Handles of its outputs and its processing", SPECS),
    // 7 Processing Model
    na(&["7"], Shall, "Each Macro is executed in full, in the order of the MacroList", PROCESS),
    nm_part(&["7"], ShallNot, "A Macro does not come before a Macro whose output it uses", "checked on the inputs of the macros imferno knows (ST 2067-101, ST 2067-103); which elements of a macro of another specification are inputs is defined by that specification, not by the files", &["MacroOrder"]),
    // 8 Handles
    nm_part(&["8.1"], Shall, "A Handle is a relative-path reference URI", OTHER_MACROS, &["HandleNotRelativePath"]),
    part(&["8.1"], ShallNot, "Within its context a Handle names one entity", "checked for Macro names, Alias values and the output channels of an Audio Routing and Mixing Macro; not for the outputs of macros of other specifications, nor for an ST 2067-103 MCA Handle that matches more than one channel of its Virtual Track (that needs the audio labels of the Track File)", &["DuplicateMacroName", "DuplicateAlias", "ST2067-103/DuplicateOutputChannelHandle"]),
    na(&["8.2.2"], Shall, "The Handle of the CPL is cpl", DEF),
    na(&["8.2.3"], Shall, "The Handle of a Virtual Track is cpl/virtual-tracks/ and its Id", DEF),
    na(&["8.2.4"], Shall, "The Handle of a Macro is macros/ and its Name", DEF),
    na(&["8.2.5"], Shall, "The Handle of a Macro output is the macro's Handle, /outputs/ and the output's own Handle", DEF),
    na(&["8.2.5"], Shall, "The specification of a macro defines the Handles of its outputs", SPECS),
    na(&["8.3"], Shall, "The Handle of an Alias is alias/ and its value", DEF),
    na(&["8.3"], Shall, "An Alias Handle stands for the Handle in its handle attribute", DEF),
    // Annex B Preset Macro and Simple OPL
    x(&["B"], Shall, "A Preset Macro has the type PresetMacroType of Table B.1"),
    c(&["B"], ShallNot, "An OPL with a Preset Macro has no other Macro", &["PresetNotAlone"]),
    nm(&["B"], Shall, "The Preset value fully specifies the processing of the OPL", "what a preset URI stands for is left to private arrangement between sender and recipient"),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[];
