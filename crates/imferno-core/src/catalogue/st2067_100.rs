//! Rule table: SMPTE ST 2067-100 (Output Profile List).
//!
//! One edition, namespace `http://www.smpte-ra.org/schemas/2067-100/2014`.
//! The schema of Clause 5 is checked by the XSD pass; these are the prose
//! constraints. Every row checked against the text of the 2014 edition.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-100 (Output Profile List) imferno knows.
    pub enum St2067_100Edition for Spec::St2067_100 {
        V2014 => "2014",
    }
}

type E = St2067_100Edition;

/// Two Alias elements of the AliasList have the same value (§5.2.9).
pub static DuplicateAlias: Rule<E> = Rule {
    name: "DuplicateAlias",
    category: Category::Reference,
    description: "No two Alias elements of the AliasList shall have the same value (§5.2.9).",
    example: Some("<Alias handle='macros/a/outputs/images'>MainImage</Alias> and <Alias handle='macros/b/outputs/images'>MainImage</Alias>"),
    editions: &[checked(E::V2014, "5.2.9", Shall)],
};

/// Two Macro elements of the MacroList have the same Name (§5.2.10).
pub static DuplicateMacroName: Rule<E> = Rule {
    name: "DuplicateMacroName",
    category: Category::Reference,
    description: "No two Macro elements of the MacroList shall have the same Name value (§5.2.10).",
    example: Some("Two macros both named crop-1."),
    editions: &[checked(E::V2014, "5.2.10", Shall)],
};

/// The OPL has a Signer but no Signature (§5.2.11).
pub static SignerWithoutSignature: Rule<E> = Rule {
    name: "SignerWithoutSignature",
    category: Category::Structure,
    description:
        "If the Signer element is present, the Signature element shall also be present (§5.2.11).",
    example: Some("<Signer>…</Signer> with no ds:Signature after it."),
    editions: &[checked(E::V2014, "5.2.11", Shall)],
};

/// The OPL has a Signature but no Signer (§5.2.12).
pub static SignatureWithoutSigner: Rule<E> = Rule {
    name: "SignatureWithoutSigner",
    category: Category::Structure,
    description:
        "If the Signature element is present, the Signer element shall be present (§5.2.12).",
    example: Some("A ds:Signature with no Signer before it."),
    editions: &[checked(E::V2014, "5.2.12", Shall)],
};

/// A macro uses the output of a macro that does not come before it (§7).
pub static MacroOrder: Rule<E> = Rule {
    name: "MacroOrder",
    category: Category::Reference,
    description: "A Macro that references the output of a second Macro shall not appear in the MacroList before the second Macro (§7). A macro that uses its own output, or a loop of macros, is reported too.",
    example: Some("Macro scale-1 is listed first and takes macros/crop-1/outputs/images as input; crop-1 is listed second."),
    editions: &[checked(E::V2014, "7", Shall).interpret(ORDER, None)],
};

const ORDER: &str = "Checked on the input Handles of the macros whose definition imferno knows (ST 2067-101, ST 2067-103) that name the output of a macro (§8.2.5), followed through aliases; a Handle of a macro instance itself (§8.2.4) is not an output and not checked. A macro that uses its own output is reported too: §7 does not say so literally, but each macro shall be executed in full and in the order it appears, so its output does not exist while it runs. Inputs of macros of other specifications are not known and not checked.";

/// A Handle is not a relative-path reference URI (§8.1).
pub static HandleNotRelativePath: Rule<E> = Rule {
    name: "HandleNotRelativePath",
    category: Category::Structure,
    description: "A Handle shall be a relative-path reference URI as specified in RFC 3986 (§8.1): no scheme, not starting with a slash, only URI characters.",
    example: Some("<Alias handle='/macros/crop-1/outputs/images'>MainImage</Alias>"),
    editions: &[checked(E::V2014, "8.1", Shall).interpret(RELATIVE, None)],
};

const RELATIVE: &str = "Checked on the handle attribute and the value of each Alias (the value becomes part of the Handle alias/<value>, §8.3) and on the Handle elements of the macros whose definition imferno knows.";

/// A Handle names nothing in the OPL or its CPL (§8.2).
pub static HandleUnresolved: Rule<E> = Rule {
    name: "HandleUnresolved",
    category: Category::Reference,
    description: "A Handle names an entity in the context of the OPL: the CPL, one of its virtual tracks, a macro or a macro's output, or an alias. A Handle of one of those forms that names no such entity references nothing (§8.2).",
    example: Some("<Alias handle='macros/scale-9/outputs/images'>MainImage</Alias> where no macro is named scale-9."),
    editions: &[checked(E::V2014, "8.2", Shall).interpret(UNRESOLVED, None)],
};

const UNRESOLVED: &str = "§8.2.3 ties cpl/virtual-tracks/<uuid> to the Id of a Virtual Track of the CPL, §8.2.4 and §8.2.5 tie macros/<name> to the Name of a macro and its outputs to the outputs the macro's definition exposes, and §8.3 ties alias/<value> to an Alias. Alias handle attributes (§5.2.9: shall be a Handle) and the input Handles of the macros whose definition imferno knows (ST 2067-101, ST 2067-103: shall be a Handle that references the input) are checked. Virtual tracks are checked only when the CPL is in the package; the outputs of macros of other specifications are not known and not checked. A Handle of another form is not checked (§8.2.1: other specifications may define Handles).";

/// A Preset Macro is not the only macro of the OPL (Annex B).
pub static PresetNotAlone: Rule<E> = Rule {
    name: "PresetNotAlone",
    category: Category::Structure,
    description: "An Output Profile List that contains a Preset Macro shall not contain any other Macro (Annex §B).",
    example: Some("A MacroList with a PresetMacroType macro followed by an ImageCropMacroType macro."),
    editions: &[checked(E::V2014, "B", Shall)],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &DuplicateAlias,
    &DuplicateMacroName,
    &SignerWithoutSignature,
    &SignatureWithoutSigner,
    &MacroOrder,
    &HandleNotRelativePath,
    &HandleUnresolved,
    &PresetNotAlone,
];
