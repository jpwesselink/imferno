//! Rule table: XML Schema layer.
//!
//! Generated from the pre-C0 per-edition code enums; edit by hand from now on.
//!
//! A schema error of a vendored schema is reported as a named rule of the
//! standard that owns the schema ([`super::xsd_named`]). The generic
//! `ElementMissing`, `UnexpectedElement`, `PatternInvalid`, `TypeInvalid`
//! and `SchemaConstraintFailed` rules here are for what cannot be mapped to
//! one: the xmldsig parts of a document, a caller's own schema (`Custom`),
//! a message shape imferno does not know, and builds without the patched
//! uppsala.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::{absent, row, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of XML Schema layer imferno knows.
    pub enum XsdSchema for Spec::Xsd {
        Cpl2013 => "CPL-2013",
        Cpl2016 => "CPL-2016",
        Cpl2020 => "CPL-2020",
        Pkl2016 => "PKL-2016",
        DciPkl2007 => "DCI-PKL-2007",
        Scm2018 => "SCM-2018",
        Opl2014 => "OPL-2014",
        AssetMap2014 => "AM-2014",
        Custom => "custom",
        /// No schema imferno ships covers the namespace (formerly labelled
        /// `unvendored`; rules-config keys with that label still work).
        NoSchema => "NoSchema",
    }
}

type E = XsdSchema;

// Clause of each schema edition: the clause of the standard that makes the
// document conform to its schema (ST 2067-3 §5.1 "Schema"; ST 2067-2:2016
// Annex K "IMF Packing List"; ST 429-8:2007 §7 "XML Schema"; ST 2067-9:2018
// §6.2 "Schema"; ST 2067-100:2014 §4.2 "Schema"; ST 429-9:2014 §11 "XML
// Schema").

/// A required element is absent (XSD minOccurs violated).
pub static ElementMissing: Rule<E> = Rule {
    name: "ElementMissing",
    category: Category::Schema,
    description: "A required element is absent (XSD minOccurs violated).",
    example: Some(
        "<CompositionPlaylist>…</CompositionPlaylist>  <!-- missing required <EditRate> -->",
    ),
    editions: &[
        row(E::Cpl2013, "5.1", Severity::Error),
        row(E::Cpl2016, "5.1", Severity::Error),
        row(E::Cpl2020, "5.1", Severity::Error),
        row(E::Pkl2016, "K", Severity::Error),
        row(E::DciPkl2007, "7", Severity::Error),
        row(E::Scm2018, "6.2", Severity::Error),
        row(E::Opl2014, "4.2", Severity::Error),
        row(E::AssetMap2014, "11", Severity::Error),
        row(E::Custom, "", Severity::Error),
        absent(E::NoSchema),
    ],
};

/// An element appears outside its declared content model.
pub static UnexpectedElement: Rule<E> = Rule {
    name: "UnexpectedElement",
    category: Category::Schema,
    description: "An element appears outside its declared content model.",
    example: Some("<CompositionPlaylist><BogusTag/>…</CompositionPlaylist>  <!-- not in the schema sequence -->"),
    editions: &[
        row(E::Cpl2013, "5.1", Severity::Error),
        row(E::Cpl2016, "5.1", Severity::Error),
        row(E::Cpl2020, "5.1", Severity::Error),
        row(E::Pkl2016, "K", Severity::Error),
        row(E::DciPkl2007, "7", Severity::Error),
        row(E::Scm2018, "6.2", Severity::Error),
        row(E::Opl2014, "4.2", Severity::Error),
        row(E::AssetMap2014, "11", Severity::Error),
        row(E::Custom, "", Severity::Error),
        absent(E::NoSchema),
    ],
};

/// A value violates an xs:pattern facet on its type.
pub static PatternInvalid: Rule<E> = Rule {
    name: "PatternInvalid",
    category: Category::Schema,
    description: "A value violates an xs:pattern facet on its type.",
    example: Some("<Id>not-a-uuid</Id>  <!-- dcml:UUIDType pattern expects 'urn:uuid:...' -->"),
    editions: &[
        row(E::Cpl2013, "5.1", Severity::Error),
        row(E::Cpl2016, "5.1", Severity::Error),
        row(E::Cpl2020, "5.1", Severity::Error),
        row(E::Pkl2016, "K", Severity::Error),
        row(E::DciPkl2007, "7", Severity::Error),
        row(E::Scm2018, "6.2", Severity::Error),
        row(E::Opl2014, "4.2", Severity::Error),
        row(E::AssetMap2014, "11", Severity::Error),
        row(E::Custom, "", Severity::Error),
        absent(E::NoSchema),
    ],
};

/// A value violates its declared XSD type (built-in or restriction).
pub static TypeInvalid: Rule<E> = Rule {
    name: "TypeInvalid",
    category: Category::Schema,
    description: "A value violates its declared XSD type (built-in or restriction).",
    example: Some("<Size>not-a-number</Size>  <!-- declared xs:positiveInteger -->"),
    editions: &[
        row(E::Cpl2013, "5.1", Severity::Error),
        row(E::Cpl2016, "5.1", Severity::Error),
        row(E::Cpl2020, "5.1", Severity::Error),
        row(E::Pkl2016, "K", Severity::Error),
        row(E::DciPkl2007, "7", Severity::Error),
        row(E::Scm2018, "6.2", Severity::Error),
        row(E::Opl2014, "4.2", Severity::Error),
        row(E::AssetMap2014, "11", Severity::Error),
        row(E::Custom, "", Severity::Error),
        absent(E::NoSchema),
    ],
};

/// An XSD constraint failed; see message for details.
pub static SchemaConstraintFailed: Rule<E> = Rule {
    name: "SchemaConstraintFailed",
    category: Category::Schema,
    description: "An XSD constraint failed; see message for details.",
    example: Some("<EditRate>24 0</EditRate>  <!-- denominator violates a derived restriction -->"),
    editions: &[
        row(E::Cpl2013, "5.1", Severity::Error),
        row(E::Cpl2016, "5.1", Severity::Error),
        row(E::Cpl2020, "5.1", Severity::Error),
        row(E::Pkl2016, "K", Severity::Error),
        row(E::DciPkl2007, "7", Severity::Error),
        row(E::Scm2018, "6.2", Severity::Error),
        row(E::Opl2014, "4.2", Severity::Error),
        row(E::AssetMap2014, "11", Severity::Error),
        row(E::Custom, "", Severity::Error),
        absent(E::NoSchema),
    ],
};

/// XSD validation could not run: the schema or the instance failed to parse,
/// or the validator could not be built from the schema.
///
/// Split from `SchemaConstraintFailed` in C0: the old sites reported an
/// aborted validation as Critical under the Error-level constraint code.
pub static ValidationAborted: Rule<E> = Rule {
    name: "ValidationAborted",
    category: Category::Schema,
    description: "XSD validation aborted: the schema or the document failed to parse, or the schema could not be compiled.",
    example: Some("CPL.xml truncated mid-element, so no schema validation could run"),
    editions: &[
        row(E::Cpl2013, "5.1", Severity::Critical).reason(CRITICAL),
        row(E::Cpl2016, "5.1", Severity::Critical).reason(CRITICAL),
        row(E::Cpl2020, "5.1", Severity::Critical).reason(CRITICAL),
        row(E::Pkl2016, "K", Severity::Critical).reason(CRITICAL),
        row(E::DciPkl2007, "7", Severity::Critical).reason(CRITICAL),
        row(E::Scm2018, "6.2", Severity::Critical).reason(CRITICAL),
        row(E::Opl2014, "4.2", Severity::Critical).reason(CRITICAL),
        row(E::AssetMap2014, "11", Severity::Critical).reason(CRITICAL),
        row(E::Custom, "", Severity::Critical).reason(CRITICAL),
        absent(E::NoSchema),
    ],
};

const CRITICAL: &str = "The document could not be checked against its schema at all.";

/// XSD validation was skipped: no vendored schema covers this document's namespace.
pub static NotValidated: Rule<E> = Rule {
    name: "NotValidated",
    category: Category::Schema,
    description: "XSD validation was skipped: no vendored schema covers this document's namespace.",
    example: Some("<CompositionPlaylist xmlns=\"http://www.smpte-ra.org/schemas/429-7/2006/CPL\">  <!-- DCI-era namespace; no vendored XSD -->"),
    editions: &[
        absent(E::Cpl2013),
        absent(E::Cpl2016),
        absent(E::Cpl2020),
        absent(E::Pkl2016),
        absent(E::DciPkl2007),
        absent(E::Scm2018),
        absent(E::Opl2014),
        absent(E::AssetMap2014),
        absent(E::Custom),
        row(E::NoSchema, "", Severity::Info),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &ElementMissing,
    &UnexpectedElement,
    &PatternInvalid,
    &TypeInvalid,
    &SchemaConstraintFailed,
    &ValidationAborted,
    &NotValidated,
];
