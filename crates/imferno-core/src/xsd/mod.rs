//! Runtime XSD validation via uppsala — pure-Rust XSD 1.1 validator.
//!
//! This module wraps uppsala's structural diagnostics into the imferno
//! catalogue surface. Always on — SMPTE-spec-compliant validation is
//! not optional in imferno.
//!
//! ## What it covers
//!
//! Every constraint expressible in XSD 1.0/1.1: element presence,
//! cardinality, ordering (`xs:sequence`), type validation (built-in
//! types + restrictions), enumeration facets, pattern facets,
//! unexpected-element detection. This is the "schema" half of the
//! spec/XSD split documented in `specs/comparisons/*.md`.
//!
//! ## What it doesn't cover
//!
//! Anything the XSD grammar can't express: value-set membership
//! against external sources (BCP-47, UL registries), cross-field
//! invariants, conditional cardinality, cross-document refs,
//! computed values. Those stay hand-rolled in `validation/mod.rs`
//! and the per-spec catalogue files.
//!
//! ## Diagnostic mapping
//!
//! uppsala returns `Vec<ValidationError>` with `{ message, line, column }`
//! (and, with the patched fork, the element in error and the type the
//! error belongs to). `translate()` reports an error of a vendored schema
//! as a named rule of the standard that owns the schema, one per type and
//! kind of error (`ST2067-3/CompositionPlaylistTypeElementMissing`, see
//! the `named` module and `catalogue::xsd_named`), with uppsala's message
//! and the position as the detail. What cannot be mapped (the xmldsig
//! parts, a caller's own schema, an unknown message shape, a build
//! without the patched uppsala) is classified into one of 5 generic codes
//! (`XSD/PatternInvalid`, `XSD/ElementMissing`, `XSD/TypeInvalid`,
//! `XSD/UnexpectedElement`, `XSD/SchemaConstraintFailed`). A sixth code,
//! `XSD/NotValidated` (Info), marks documents whose namespace has no
//! vendored schema — the pre-pass was skipped, not passed.
//!
//! ## dcml types
//!
//! SMPTE XSDs use `<xs:import namespace="..."/>` with no
//! `schemaLocation` attribute for the ST 433 dcml types. uppsala cannot
//! resolve that import from memory, so every entry point inlines the
//! three dcml types into the primary schema before building the
//! validator (see `inline_dcml_types`). dcml-typed values are checked
//! against their facets on native and wasm alike.
//!
//! ## xmldsig
//!
//! The same schemas import the W3C XML Signature namespace (`Signer` is
//! `ds:KeyInfoType`, `ds:Signature`, `HashAlgorithm` is
//! `ds:DigestMethodType`). Those components live in their own namespace and
//! cannot be inlined, so the signature parts of a document are validated
//! separately against the vendored W3C schema (see the `compose` module).

use std::collections::HashMap;
use std::path::Path;

mod compose;
mod macros;
mod named;
pub(crate) use compose::LineIndex;
pub use named::in_edition;

use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::xsd::{self, XsdSchema};
use crate::catalogue::xsd_named::XsdSource;
use crate::diagnostics::{Location, Rule, ValidationIssue};

// ─────────────────────────────────────────────────────────────────────────────
// Embedded XSDs — vendored under `crates/imferno-core/specs/` and baked in at
// compile time so the runtime XSD validator is self-contained. The vendored
// copies live inside the crate (not at the workspace root) so they ship in
// the published tarball; `cargo package --verify` would otherwise fail to
// resolve them via the old workspace-relative `include_str!` paths.
// ─────────────────────────────────────────────────────────────────────────────

// Every file is the document element SMPTE publishes with its standard
// (pub.smpte.org), unmodified; `specs/README.md` gives the source and
// SHA-256 of each.
const IMF_CPL_2013_XSD: &str = include_str!("../../specs/st2067-3a-2013.xsd");
// st2067-3a-2020.xsd is identical to st2067-3a-2016.xsd apart from the header
// text and keeps the 2016 namespace; a CPL resolved as ST 2067-3:2020 is
// validated against (and labelled with) the 2020 file.
const IMF_CPL_2016_XSD: &str = include_str!("../../specs/st2067-3a-2016.xsd");
const IMF_CPL_2020_XSD: &str = include_str!("../../specs/st2067-3a-2020.xsd");
// ST 2067-2 Core Constraints schemas, one per namespace. Their sequence
// elements are typed with the CPL schema's types (cpl:SequenceType).
const IMF_CC_2013_XSD: &str = include_str!("../../specs/imf-core-constraints-20130620.xsd");
const IMF_CC_2016_XSD: &str = include_str!("../../specs/st2067-2a-2016.xsd");
const IMF_CC_2020_XSD: &str = include_str!("../../specs/st2067-2a-2020.xsd");
// ST 2067-21:2016 MaxCLL / MaxFALL. The elements of the 2020 edition
// (st2067-21a-2020.xsd) and of the 2023 edition (st2067-21a-2023.xsd, also
// the element of the 2026 edition) declare the same in the same (2016)
// namespace; `tests/xsd_editions.rs` holds them to that. A finding is moved
// to the App #2E edition the CPL is validated against
// (`crate::xsd::in_edition`).
const IMF_APP2E_XSD: &str = include_str!("../../specs/st2067-21a-2016.xsd");
// Plug-in sequence schemas: ST 2067-202:2023 (ISXD), ST 2067-203:2023
// (MGA S-ADM) and ST 2067-204:2026-05 (ADM). Each declares its virtual track
// sequence as `cpl:SequenceType` of the 2016 CPL namespace.
const ISXD_2023_XSD: &str = include_str!("../../specs/st2067-202a-2023.xsd");
const SADM_2023_XSD: &str = include_str!("../../specs/st2067-203a-2023.xsd");
const ADM_2026_XSD: &str = include_str!("../../specs/st2067-204a-2026-05.xsd");
const IMF_OPL_2014_XSD: &str = include_str!("../../specs/st2067-100a-2014.xsd");
// The OPL macro schemas of ST 2067-101 (one element per namespace of an
// edition), ST 2067-102 and ST 2067-103 (see the `macros` module).
const ST2067_101A_2014_XSD: &str = include_str!("../../specs/st2067-101a-2014.xsd");
const ST2067_101B_2014_XSD: &str = include_str!("../../specs/st2067-101b-2014.xsd");
const ST2067_101C_2014_XSD: &str = include_str!("../../specs/st2067-101c-2014.xsd");
const ST2067_101D_2014_XSD: &str = include_str!("../../specs/st2067-101d-2014.xsd");
const ST2067_101E_2014_XSD: &str = include_str!("../../specs/st2067-101e-2014.xsd");
const ST2067_101F_2014_XSD: &str = include_str!("../../specs/st2067-101f-2014.xsd");
const ST2067_101A_2018_XSD: &str = include_str!("../../specs/st2067-101a-2018.xsd");
const ST2067_101B_2018_XSD: &str = include_str!("../../specs/st2067-101b-2018.xsd");
const ST2067_101C_2018_XSD: &str = include_str!("../../specs/st2067-101c-2018.xsd");
const ST2067_101D_2018_XSD: &str = include_str!("../../specs/st2067-101d-2018.xsd");
const ST2067_101E_2018_XSD: &str = include_str!("../../specs/st2067-101e-2018.xsd");
const ST2067_101F_2018_XSD: &str = include_str!("../../specs/st2067-101f-2018.xsd");
const ST2067_102A_2014_XSD: &str = include_str!("../../specs/st2067-102a-2014.xsd");
const ST2067_102A_2017_XSD: &str = include_str!("../../specs/st2067-102a-2017.xsd");
const ST2067_102A_2022_XSD: &str = include_str!("../../specs/st2067-102a-2022.xsd");
// ST 2067-103:2021 publishes st2067-103b-2021.xsd, which declares the same
// in the same namespace; `tests/xsd_editions.rs` holds the two to that. A
// finding is moved to the edition the OPL follows.
const ST2067_103B_2014_XSD: &str = include_str!("../../specs/st2067-103b-2014.xsd");
const IMF_SCM_2018_XSD: &str = include_str!("../../specs/st2067-9a-2018.xsd");
// ST 429-8:2007 publishes no document element; see specs/README.md for
// where this file comes from.
const DCI_PKL_2007_XSD: &str = include_str!("../../specs/SMPTE-429-8-PKL-2007.xsd");
// ST 429-9:2014 §11, transcribed from the standard (SMPTE publishes no
// document element for it). One schema declares both the AssetMap and the
// VolumeIndex root.
const ASSETMAP_2014_XSD: &str = include_str!("../../specs/st429-9-2014.xsd");
// ST 2067-2:2016 Annex K. ST 2067-2:2020 Annex J publishes its own element
// (st2067-2b-2020.xsd), which declares the same in the same namespace except
// for a line break inside the UUID pattern of `Id` (a defect: no UUID
// matches it). `tests/xsd_editions.rs` holds the two to that; a finding is
// moved to the package's edition (`crate::xsd::in_edition`).
const IMF_PKL_2016_XSD: &str = include_str!("../../specs/st2067-2b-2016.xsd");
// ST 433:2008 Amendment 1:2011, the dcml types every IMF schema imports.
// The amendment gives the namespace the IMF schemas import (with the
// trailing slash); the 2008 element has it without. Its UUIDType,
// UserTextType and RationalType are inlined into each primary schema at
// validation time (`inline_dcml_types`), so the in-memory path needs no
// filesystem and works on wasm32.
const DCML_XSD: &str = include_str!("../../specs/st433b-2008-am1-2011.xsd");

/// Run the runtime-XSD validator against a parsed `CompositionPlaylist`.
///
/// Returns empty if `cpl.source_xml` is None (parser didn't preserve it, or
/// the CPL was constructed manually) or if `cpl.namespace` is one we don't
/// have a vendored primary schema for.
///
/// This is the unified entry point: callers using `validate_cpl(&cpl)` get
/// schema-level diagnostics here just like callers using `validate_cpl_xml`
/// did via the raw-XML path.
///
/// **Works identically on native and wasm.** Uses uppsala's pure-in-memory
/// `from_schema` path (no filesystem, no `std::env::temp_dir()`), with the
/// dcml types inlined into the primary schema (see `inline_dcml_types`).
pub fn validate_parsed_cpl(cpl: &crate::cpl::CompositionPlaylist) -> Vec<ValidationIssue> {
    validate_parsed_cpl_as(cpl, None)
}

/// [`validate_parsed_cpl`] for a CPL whose ST 2067-3 edition has been
/// resolved: the findings carry that edition's schema label (the 2016 and
/// 2020 editions share the 2016 namespace, so the namespace alone cannot
/// tell them apart). An edition that does not fit the namespace (a pin the
/// document contradicts) falls back to the namespace's schema.
pub fn validate_parsed_cpl_as(
    cpl: &crate::cpl::CompositionPlaylist,
    edition: Option<crate::catalogue::st2067_3::St2067_3Edition>,
) -> Vec<ValidationIssue> {
    let Some(source_xml) = &cpl.source_xml else {
        return Vec::new();
    };
    validate_cpl_text_as(source_xml, &cpl.namespace, Some(cpl.id), edition)
}

/// The schema pass of [`validate_parsed_cpl_as`] on the raw text of a CPL in
/// `namespace`. Also used for a document whose root is a
/// `CompositionPlaylist` but which imferno could not parse into a model
/// (no CPL Id is known then; the findings carry no CPL location). A
/// document that is not well-formed gives `XSD/ValidationAborted`.
pub fn validate_cpl_text_as(
    source_xml: &str,
    namespace: &crate::cpl::CplNamespace,
    cpl_id: Option<crate::assetmap::ImfUuid>,
    edition: Option<crate::catalogue::st2067_3::St2067_3Edition>,
) -> Vec<ValidationIssue> {
    use crate::catalogue::st2067_3::St2067_3Edition;
    let (primary_xsd, schema, foreign) = match namespace {
        crate::cpl::CplNamespace::Smpte2067_3_2013 => {
            (IMF_CPL_2013_XSD, XsdSchema::Cpl2013, CPL_2013_FOREIGN)
        }
        crate::cpl::CplNamespace::Smpte2067_3_2016 if edition == Some(St2067_3Edition::V2020) => {
            (IMF_CPL_2020_XSD, XsdSchema::Cpl2020, CPL_2016_FOREIGN)
        }
        crate::cpl::CplNamespace::Smpte2067_3_2016 => {
            (IMF_CPL_2016_XSD, XsdSchema::Cpl2016, CPL_2016_FOREIGN)
        }
        // No vendored XSD for DCI / Unknown. Don't fail — the semantic
        // prose-rule layer still runs — but say so: a silent skip reads
        // as "schema-clean" when the schema pre-pass never ran at all.
        // Emitted as Info (`XSD/NotValidated`); operators can silence it
        // with `XSD/NotValidated=off`.
        other => {
            let mut loc = Location::new();
            if let Some(id) = cpl_id {
                loc = loc.with_cpl(id);
            }
            return vec![ValidationIssue::from_rule(
                &xsd::NotValidated,
                XsdSchema::NoSchema,
                "Skipped the schema check of this CPL: imferno has no schema for its XML namespace.",
            )
            .with_detail(format!(
                "CPL {}: namespace {} ({})",
                cpl_id.map_or_else(|| "(unread)".to_string(), |id| id.to_string()),
                other,
                other.spec_id(),
            ))
            .with_location(loc)];
        }
    };
    validate_composed(source_xml, primary_xsd, foreign, cpl_id, schema)
}

/// Lax-wildcard namespaces of a 2067-3:2013 CPL with a vendored schema.
const CPL_2013_FOREIGN: &[compose::Foreign] = &[
    compose::Foreign {
        ns: "http://www.smpte-ra.org/schemas/2067-2/2013",
        xsd: IMF_CC_2013_XSD,
        merge: true,
        source: Some(XsdSource::Cc2013),
    },
    APP2E_FOREIGN,
];

/// Lax-wildcard namespaces of a 2067-3:2016 CPL (ST 2067-2:2016 and :2020
/// both build on it) with a vendored schema: the Core Constraints, App #2E
/// and the plug-in sequences of ST 2067-202, 203 and 204.
const CPL_2016_FOREIGN: &[compose::Foreign] = &[
    compose::Foreign {
        ns: "http://www.smpte-ra.org/schemas/2067-2/2016",
        xsd: IMF_CC_2016_XSD,
        merge: true,
        source: Some(XsdSource::Cc2016),
    },
    compose::Foreign {
        ns: "http://www.smpte-ra.org/ns/2067-2/2020",
        xsd: IMF_CC_2020_XSD,
        merge: true,
        source: Some(XsdSource::Cc2020),
    },
    APP2E_FOREIGN,
    compose::Foreign {
        ns: "http://www.smpte-ra.org/ns/2067-202/2022",
        xsd: ISXD_2023_XSD,
        merge: true,
        source: Some(XsdSource::Isxd2023),
    },
    compose::Foreign {
        ns: "http://www.smpte-ra.org/ns/2067-203/2022",
        xsd: SADM_2023_XSD,
        merge: true,
        source: Some(XsdSource::Sadm2023),
    },
    compose::Foreign {
        ns: "http://www.smpte-ra.org/ns/2067-204/2022",
        xsd: ADM_2026_XSD,
        merge: true,
        source: Some(XsdSource::Adm2026),
    },
];

const APP2E_FOREIGN: compose::Foreign = compose::Foreign {
    ns: "http://www.smpte-ra.org/schemas/2067-21/2016",
    xsd: IMF_APP2E_XSD,
    merge: false,
    source: Some(XsdSource::App2e2016),
};

/// Run the runtime-XSD validator against an Output Profile List XML.
///
/// Takes the raw OPL XML directly (the `OutputProfileList` parser doesn't
/// preserve `source_xml` like the CPL one does). Validates against
/// `st2067-100a-2014.xsd`; OPL has only the 2014 edition published. Each
/// `Macro` whose type is one of ST 2067-101 or ST 2067-103 is validated
/// against the schemas of its edition (see the `macros` module); a finding
/// of ST 2067-103 is reported in the edition the OPL follows (the MCA
/// dictionary keyword of its Handles, as the OPL checks read it).
pub fn validate_opl_xml(source_xml: &str) -> Vec<ValidationIssue> {
    use crate::catalogue::st2067_103::St2067_103Edition;
    use crate::diagnostics::rule::Edition;
    let issues = validate_composed_in(
        source_xml,
        IMF_OPL_2014_XSD,
        &[],
        None,
        XsdSchema::Opl2014,
        true,
    );
    let ed103 = crate::opl::st2067_103_edition(source_xml);
    if ed103 == St2067_103Edition::V2014 {
        return issues;
    }
    issues
        .into_iter()
        .map(|i| {
            if i.rule.0.starts_with("ST2067-103/") {
                in_edition(&i, ed103.label()).unwrap_or(i)
            } else {
                i
            }
        })
        .collect()
}

/// Run the runtime-XSD validator against a Sidecar Composition Map XML.
///
/// Validates against `st2067-9a-2018.xsd` — the only published SCM edition.
pub fn validate_scm_xml(source_xml: &str) -> Vec<ValidationIssue> {
    validate_against_schema_as(source_xml, IMF_SCM_2018_XSD, None, XsdSchema::Scm2018)
}

/// Run the runtime-XSD validator against a Volume Index XML (ST 429-9:2014
/// §11, the schema that also defines the Asset Map).
///
/// As for the Asset Map, only a document in the ST 429-9 namespace is run
/// against that schema; any other namespace is skipped with an
/// `XSD/NotValidated` Info.
pub fn validate_volindex_xml(source_xml: &str) -> Vec<ValidationIssue> {
    let namespace = crate::assetmap::detect_root_namespace(source_xml)
        .map(|uri| crate::assetmap::AssetMapNamespace::from_uri(&uri))
        .unwrap_or_else(|| crate::assetmap::AssetMapNamespace::Unknown(String::new()));
    match namespace {
        crate::assetmap::AssetMapNamespace::Dci429_9 => {
            validate_against_schema_as(source_xml, ASSETMAP_2014_XSD, None, XsdSchema::AssetMap2014)
        }
        other => vec![ValidationIssue::from_rule(
            &xsd::NotValidated,
            XsdSchema::NoSchema,
            "Skipped the schema check of VOLINDEX.xml: imferno has no schema for its XML namespace.",
        )
        .with_detail(format!("Namespace {other}"))],
    }
}

/// Run the runtime-XSD validator against an Asset Map or Volume Index XML.
///
/// ST 429-9:2014 §11 defines both documents in one schema (namespace
/// `http://www.smpte-ra.org/schemas/429-9/2007/AM`). A document in any other
/// namespace is skipped with an `XSD/NotValidated` Info.
pub fn validate_assetmap_xml(
    source_xml: &str,
    namespace: &crate::assetmap::AssetMapNamespace,
) -> Vec<ValidationIssue> {
    match namespace {
        crate::assetmap::AssetMapNamespace::Dci429_9 => {
            validate_against_schema_as(source_xml, ASSETMAP_2014_XSD, None, XsdSchema::AssetMap2014)
        }
        other => vec![ValidationIssue::from_rule(
            &xsd::NotValidated,
            XsdSchema::NoSchema,
            "Skipped the schema check of the Asset Map: imferno has no schema for its XML namespace.",
        )
        .with_detail(format!("Namespace {other}"))],
    }
}

/// Run the runtime-XSD validator against a Packing List XML.
///
/// Two PKL namespaces have a schema:
/// - **ST 429-8:2007** (`/schemas/429-8/2007/PKL`, also the ST 2067-2:2013
///   IMF PKL) — `SMPTE-429-8-PKL-2007.xsd`.
/// - **ST 2067-2:2016 and :2020** (`/schemas/2067-2/2016/PKL`; both
///   editions' IMF Packing List annex replaces the 429-8 namespace with this
///   one) — `st2067-2b-2016.xsd`.
///
/// Any other root namespace (the bare core-constraints namespaces, unknown
/// URIs) is not a Packing List namespace of any edition; the pre-pass is
/// skipped with an `XSD/NotValidated` Info rather than run against a schema
/// whose root element cannot match.
pub fn validate_pkl_xml(
    source_xml: &str,
    namespace: &crate::assetmap::PklNamespace,
) -> Vec<ValidationIssue> {
    use crate::assetmap::PklNamespace;
    match namespace {
        PklNamespace::Dci429_8 => {
            validate_against_schema_as(source_xml, DCI_PKL_2007_XSD, None, XsdSchema::DciPkl2007)
        }
        PklNamespace::Smpte2067_2_2016Pkl => {
            validate_against_schema_as(source_xml, IMF_PKL_2016_XSD, None, XsdSchema::Pkl2016)
        }
        other => vec![ValidationIssue::from_rule(
            &xsd::NotValidated,
            XsdSchema::NoSchema,
            "Skipped the schema check of the Packing List: imferno has no schema for its XML namespace.",
        )
        .with_detail(format!("Namespace {other}"))],
    }
}

/// Same as `validate_against_composite_schema` but takes the primary XSD as a
/// string rather than a filesystem path. Used by `validate_parsed_cpl` so the
/// library doesn't depend on the imferno repo layout at runtime.
pub fn validate_against_composite_schema_str(
    instance_xml: &str,
    primary_xsd: &str,
    specs_dir: &Path,
    cpl_id: Option<crate::assetmap::ImfUuid>,
) -> Vec<ValidationIssue> {
    let schema = XsdSchema::Custom;
    let inlined = inline_dcml_types(primary_xsd);
    let schema_doc = match uppsala::parse(&inlined) {
        Ok(d) => d,
        Err(e) => return vec![parse_failure_issue("xsd-schema", e, cpl_id, schema)],
    };
    // uppsala's `from_schema_with_base_path` interprets `base_path` as a
    // *file* path and takes its parent to resolve `schemaLocation` URIs.
    // Since uppsala 0.12 that file must exist (it is canonicalised), so
    // point at a file that lives in `specs_dir`.
    let virtual_base = specs_dir.join(DCML_FILE);
    let validator =
        match uppsala::XsdValidator::from_schema_with_base_path(&schema_doc, Some(&virtual_base)) {
            Ok(v) => v,
            Err(e) => return vec![schema_build_failure_issue(e, cpl_id, schema)],
        };
    let instance_doc = match uppsala::parse(instance_xml) {
        Ok(d) => d,
        Err(e) => return vec![parse_failure_issue("xml-instance", e, cpl_id, schema)],
    };
    drop_unnormalized_pattern_misses(validator.validate(&instance_doc), &schema_doc)
        .into_iter()
        .map(|err| translate(err, cpl_id, schema))
        .collect()
}

/// Validate an XML instance against an XSD schema.
///
/// Returns a `Vec<ValidationIssue>` — one per uppsala diagnostic, each
/// wrapped in an `XSD/...` catalogue code chosen by classifying the
/// uppsala message.
///
/// If either the schema or the instance fails to parse as XML, a single
/// `IMFERNO:Package/ParseError`-style issue is returned describing the
/// failure (parse failures are not the validator's job to report, but
/// we surface them so callers don't have to handle every error type
/// separately).
///
/// `cpl_id` is optional — when provided, every diagnostic gets a
/// `Location` carrying it so downstream reports can group by CPL.
pub fn validate_against_schema(
    instance_xml: &str,
    schema_xml: &str,
    cpl_id: Option<crate::assetmap::ImfUuid>,
) -> Vec<ValidationIssue> {
    validate_against_schema_as(instance_xml, schema_xml, cpl_id, XsdSchema::Custom)
}

/// [`validate_against_schema`] reporting findings against `schema`, the
/// vendored schema `schema_xml` is.
fn validate_against_schema_as(
    instance_xml: &str,
    schema_xml: &str,
    cpl_id: Option<crate::assetmap::ImfUuid>,
    schema: XsdSchema,
) -> Vec<ValidationIssue> {
    validate_composed(instance_xml, schema_xml, &[], cpl_id, schema)
}

/// [`validate_against_schema_as`] that also validates the islands of the
/// `foreign` namespaces (see the `compose` module).
fn validate_composed(
    instance_xml: &str,
    schema_xml: &str,
    foreign: &[compose::Foreign],
    cpl_id: Option<crate::assetmap::ImfUuid>,
    schema: XsdSchema,
) -> Vec<ValidationIssue> {
    validate_composed_in(instance_xml, schema_xml, foreign, cpl_id, schema, false)
}

/// [`validate_composed`]; with `opl_macros`, the document is an OPL whose
/// macros are validated against the macro schemas (the `macros` module).
fn validate_composed_in(
    instance_xml: &str,
    schema_xml: &str,
    foreign: &[compose::Foreign],
    cpl_id: Option<crate::assetmap::ImfUuid>,
    schema: XsdSchema,
    opl_macros: bool,
) -> Vec<ValidationIssue> {
    let prepared = compose::prepare(&inline_dcml_types(schema_xml));
    let schema_doc = match uppsala::parse(&prepared.text) {
        Ok(d) => d,
        Err(e) => {
            return vec![parse_failure_issue("xsd-schema", e, cpl_id, schema)];
        }
    };
    let mut validator = match uppsala::XsdValidator::from_schema(&schema_doc) {
        Ok(v) => v,
        Err(e) => {
            return vec![schema_build_failure_issue(e, cpl_id, schema)];
        }
    };
    configure(&mut validator);
    let instance_doc = match uppsala::parse(instance_xml) {
        Ok(d) => d,
        Err(e) => {
            return vec![parse_failure_issue("xml-instance", e, cpl_id, schema)];
        }
    };

    let mut unchecked_types = Vec::new();
    let errors = compose::split_unknown_xsi_types(
        drop_redundant(drop_unnormalized_pattern_misses(
            validator.validate(&instance_doc),
            &schema_doc,
        )),
        &instance_doc,
        instance_xml,
        &compose::known_namespaces(&prepared, foreign),
        &mut unchecked_types,
    );
    let instance = named::Instance::new(&instance_doc, instance_xml);
    let sources = named::source_of(schema);
    let mut issues: Vec<ValidationIssue> = errors
        .into_iter()
        .map(|err| translate_in(err, cpl_id, schema, sources.as_slice(), Some(&instance)))
        .collect();
    let (island_issues, island_unchecked) = compose::validate_islands(
        instance_xml,
        &instance_doc,
        schema_xml,
        &prepared,
        foreign,
        cpl_id,
        schema,
    );
    issues.extend(island_issues);
    for name in island_unchecked {
        if !unchecked_types.contains(&name) {
            unchecked_types.push(name);
        }
    }
    if opl_macros {
        let macros = macros::validate(instance_xml, &instance_doc, schema_xml);
        issues.extend(macros.issues);
        // The types of the namespaces the macro pass validated were checked.
        unchecked_types.retain(|t| {
            !macros.validated.iter().any(|ns| {
                t.strip_prefix('{')
                    .and_then(|r| r.strip_prefix(ns))
                    .is_some_and(|r| r.starts_with('}'))
            })
        });
        for name in macros.unchecked {
            if !unchecked_types.contains(&name) {
                unchecked_types.push(name);
            }
        }
    }
    if !unchecked_types.is_empty() {
        let mut loc = Location::new();
        if let Some(id) = cpl_id {
            loc = loc.with_cpl(id);
        }
        issues.push(
            ValidationIssue::from_rule(
                &xsd::NotValidated,
                XsdSchema::NoSchema,
                unchecked_types_message(schema, &unchecked_types),
            )
            .with_detail(format!(
                "Types with no schema, not checked: {}",
                unchecked_types.join(", ")
            ))
            .with_location(loc),
        );
    }
    issues
}

/// Drop uppsala's echo of a missing element.
///
/// When a required element is absent uppsala reports it twice at the same
/// position: "Expected at least 1 occurrence(s) of element 'X'" and
/// "Sequence must occur at least 1 time(s), found 0". The second says
/// nothing the first does not; keep only the first.
fn drop_redundant(errors: Vec<uppsala::ValidationError>) -> Vec<uppsala::ValidationError> {
    let missing_at: Vec<(Option<usize>, Option<usize>)> = errors
        .iter()
        .filter(|e| std::ptr::eq(classify(&e.message), &xsd::ElementMissing))
        .map(|e| (e.line, e.column))
        .collect();
    errors
        .into_iter()
        .filter(|e| {
            !(e.message.starts_with("Sequence must occur at least")
                && missing_at.contains(&(e.line, e.column)))
        })
        .collect()
}

/// The whiteSpace facet of a simple type (XSD 1.0 Part 2 §4.3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WhiteSpace {
    Preserve,
    Replace,
    Collapse,
}

impl WhiteSpace {
    /// `text` normalized as the facet prescribes.
    fn normalize(self, text: &str) -> String {
        let replaced: String = text
            .chars()
            .map(|c| {
                if matches!(c, '\t' | '\n' | '\r') {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        match self {
            WhiteSpace::Preserve => text.to_string(),
            WhiteSpace::Replace => replaced,
            WhiteSpace::Collapse => replaced
                .split(' ')
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" "),
        }
    }
}

/// Drop the pattern misses that come from matching a value before its
/// whiteSpace normalization.
///
/// XSD 1.0 Part 2 §4.3.6: the pattern facet applies to the value after
/// the whiteSpace facet of its type has normalized it. uppsala normalizes
/// by the built-in base type only, so a list type (whiteSpace collapse,
/// §4.3.6) or a type that sets whiteSpace on an xs:string base is matched
/// on the raw text: `<EditRate>  24   1  </EditRate>` misses the
/// RationalType pattern `[-+]?[0-9]+ 0*[1-9][0-9]*`. Such a miss is
/// matched again on the normalized value and dropped when that matches.
/// A pattern that types with different whiteSpace share is left alone.
fn drop_unnormalized_pattern_misses(
    errors: Vec<uppsala::ValidationError>,
    schema_doc: &uppsala::Document,
) -> Vec<uppsala::ValidationError> {
    if !errors
        .iter()
        .any(|e| std::ptr::eq(classify(&e.message), &xsd::PatternInvalid))
    {
        return errors;
    }
    let patterns = pattern_white_space(schema_doc);
    errors
        .into_iter()
        .filter(|e| {
            let Some((value, pattern)) = pattern_miss(&e.message) else {
                return true;
            };
            let Some(Some(ws)) = patterns.get(pattern) else {
                return true;
            };
            let normalized = ws.normalize(value);
            normalized == value
                || !uppsala::XsdRegex::compile(pattern).is_ok_and(|re| re.is_match(&normalized))
        })
        .collect()
}

/// The value and pattern of uppsala's "Value 'v' does not match pattern 'p'".
fn pattern_miss(message: &str) -> Option<(&str, &str)> {
    let rest = message.strip_prefix("Value '")?;
    let (value, pattern) = rest.rsplit_once("' does not match pattern '")?;
    Some((value, pattern.strip_suffix('\'')?))
}

const XS_NS: &str = "http://www.w3.org/2001/XMLSchema";

/// Every pattern facet of the schema's simple types with the whiteSpace
/// its type applies; `None` when types with different whiteSpace share
/// the pattern.
fn pattern_white_space(doc: &uppsala::Document) -> HashMap<String, Option<WhiteSpace>> {
    let mut named = HashMap::new();
    let mut simple_types = Vec::new();
    let mut stack = vec![doc.root()];
    while let Some(node) = stack.pop() {
        stack.extend(doc.children_iter(node));
        if let Some(e) = xs_element(doc, node, "simpleType") {
            if let Some(name) = e.get_attribute("name") {
                named.insert(name.to_string(), node);
            }
            simple_types.push(node);
        }
    }
    let mut out: HashMap<String, Option<WhiteSpace>> = HashMap::new();
    for st in simple_types {
        let ws = type_white_space(doc, st, &named, 0);
        for r in xs_children(doc, st, "restriction") {
            for p in xs_children(doc, r, "pattern") {
                let Some(value) = doc.element(p).and_then(|e| e.get_attribute("value")) else {
                    continue;
                };
                out.entry(value.to_string())
                    .and_modify(|w| {
                        if *w != Some(ws) {
                            *w = None;
                        }
                    })
                    .or_insert(Some(ws));
            }
        }
    }
    out
}

fn xs_element<'d, 'a>(
    doc: &'d uppsala::Document<'a>,
    node: uppsala::NodeId,
    local: &str,
) -> Option<&'d uppsala::Element<'a>> {
    doc.element(node)
        .filter(|e| e.name.local_name == local && e.name.namespace_uri.as_deref() == Some(XS_NS))
}

fn xs_children<'d>(
    doc: &'d uppsala::Document<'_>,
    node: uppsala::NodeId,
    local: &'d str,
) -> impl Iterator<Item = uppsala::NodeId> + 'd {
    doc.children_iter(node)
        .filter(move |&c| xs_element(doc, c, local).is_some())
}

/// The whiteSpace of simple type `st`: its own facet, else collapse for a
/// list, else that of its base type (xs:string preserve, xs:normalizedString
/// replace, every other built-in collapse). A union, or a base that cannot
/// be resolved, counts as preserve, so its pattern misses are kept.
fn type_white_space(
    doc: &uppsala::Document,
    st: uppsala::NodeId,
    named: &HashMap<String, uppsala::NodeId>,
    depth: usize,
) -> WhiteSpace {
    if depth > 32 {
        return WhiteSpace::Preserve;
    }
    if xs_children(doc, st, "list").next().is_some() {
        return WhiteSpace::Collapse;
    }
    let Some(r) = xs_children(doc, st, "restriction").next() else {
        return WhiteSpace::Preserve;
    };
    if let Some(v) = xs_children(doc, r, "whiteSpace")
        .next()
        .and_then(|w| doc.element(w))
        .and_then(|e| e.get_attribute("value"))
    {
        return match v.trim() {
            "collapse" => WhiteSpace::Collapse,
            "replace" => WhiteSpace::Replace,
            _ => WhiteSpace::Preserve,
        };
    }
    if let Some(inner) = xs_children(doc, r, "simpleType").next() {
        return type_white_space(doc, inner, named, depth + 1);
    }
    let Some(base) = doc.element(r).and_then(|e| e.get_attribute("base")) else {
        return WhiteSpace::Preserve;
    };
    let (prefix, local) = base.split_once(':').unwrap_or(("", base));
    if resolve_prefix(doc, r, prefix).as_deref() == Some(XS_NS) {
        return match local {
            "string" | "anySimpleType" => WhiteSpace::Preserve,
            "normalizedString" => WhiteSpace::Replace,
            _ => WhiteSpace::Collapse,
        };
    }
    match named.get(local) {
        Some(&t) => type_white_space(doc, t, named, depth + 1),
        None => WhiteSpace::Preserve,
    }
}

/// The namespace URI `prefix` is bound to at `node` ("" is the default
/// namespace).
fn resolve_prefix(doc: &uppsala::Document, node: uppsala::NodeId, prefix: &str) -> Option<String> {
    let mut at = Some(node);
    while let Some(n) = at {
        if let Some(e) = doc.element(n) {
            if let Some((_, uri)) = e
                .namespace_declarations
                .iter()
                .find(|(p, _)| p.as_ref() == prefix)
            {
                return Some(uri.to_string());
            }
        }
        at = doc.parent(n);
    }
    None
}

/// Validator settings shared by every schema imferno runs.
///
/// `set_lenient(true)` affects one check only: uppsala's strict mode rejects
/// an `xs:anyURI` containing a space. W3C XML Schema 1.0 (2nd ed.) Part 2
/// §3.2.17 says "Spaces are, in principle, allowed in the lexical space of
/// anyURI" (the lexical mapping escapes them to `%20`), and XSD 1.1 widens
/// the lexical space to any character sequence; so such a value is
/// schema-valid. All other datatype and structure checks stay strict.
fn configure(validator: &mut uppsala::XsdValidator) {
    validator.set_lenient(true);
}

/// Validate an XML instance against a primary XSD that imports other
/// SMPTE namespaces, resolving imports against a vendored schema
/// directory.
///
/// This closes the lax-validation gap that `validate_against_schema`
/// has on namespace-only `xs:import` directives. SMPTE XSDs declare
/// `<xs:import namespace=".../dcmlTypes/"/>` with no `schemaLocation`,
/// which uppsala (and every other XSD validator) silently skips —
/// elements typed against `dcml:UUIDType` etc. then aren't validated.
///
/// This entry point inlines the dcml types (see `inline_dcml_types`) and
/// calls uppsala's `XsdValidator::from_schema_with_base_path` so imports
/// with a `schemaLocation` resolve against `specs_dir`.
///
/// `primary_xsd_path` is read from disk to set the schema's base for
/// import resolution.
///
/// The dcml types themselves are inlined (see `inline_dcml_types`), so
/// this path and `validate_against_schema` check them identically.
pub fn validate_against_composite_schema(
    instance_xml: &str,
    primary_xsd_path: &Path,
    specs_dir: &Path,
    cpl_id: Option<crate::assetmap::ImfUuid>,
) -> Vec<ValidationIssue> {
    let schema = XsdSchema::Custom;
    let primary_xsd = match std::fs::read_to_string(primary_xsd_path) {
        Ok(s) => s,
        Err(e) => {
            return vec![parse_failure_issue("primary-xsd", e, cpl_id, schema)];
        }
    };
    let inlined = inline_dcml_types(&primary_xsd);
    let schema_doc = match uppsala::parse(&inlined) {
        Ok(d) => d,
        Err(e) => return vec![parse_failure_issue("xsd-schema", e, cpl_id, schema)],
    };
    // See `validate_against_composite_schema_str` for why the base path
    // is a file inside `specs_dir` rather than the directory itself.
    let virtual_base = specs_dir.join(DCML_FILE);
    let validator =
        match uppsala::XsdValidator::from_schema_with_base_path(&schema_doc, Some(&virtual_base)) {
            Ok(v) => v,
            Err(e) => return vec![schema_build_failure_issue(e, cpl_id, schema)],
        };
    let instance_doc = match uppsala::parse(instance_xml) {
        Ok(d) => d,
        Err(e) => return vec![parse_failure_issue("xml-instance", e, cpl_id, schema)],
    };
    drop_unnormalized_pattern_misses(validator.validate(&instance_doc), &schema_doc)
        .into_iter()
        .map(|err| translate(err, cpl_id, schema))
        .collect()
}

/// Top-level CPL validation: runs the composite XSD pass over the raw
/// XML and then the existing semantic validator over the parsed
/// `CompositionPlaylist`. Returns the concatenated issues with XSD
/// findings first (so operators see structural problems before
/// semantic ones that may have been induced by them).
///
/// If parsing fails, returns the parse failure as a single Critical
/// issue and skips semantic validation. XSD findings are still
/// returned regardless of parse outcome — the schema-level validator
/// doesn't need the parsed AST.
///
/// `primary_xsd_path` should point at the CPL XSD that matches the
/// instance's namespace (e.g. `specs/st2067-3a-2013.xsd` for the 2013
/// namespace). `specs_dir` is the base path used to resolve schema
/// imports (typically the same `specs/` directory).
pub fn validate_cpl_xml(
    raw_xml: &str,
    primary_xsd_path: &Path,
    specs_dir: &Path,
) -> Vec<ValidationIssue> {
    let mut issues = validate_against_composite_schema(raw_xml, primary_xsd_path, specs_dir, None);

    match crate::cpl::parse_cpl(raw_xml) {
        Ok(cpl) => {
            issues.extend(crate::validation::validate_cpl(&cpl));
        }
        Err(e) => {
            issues.push(
                ValidationIssue::from_rule(
                    &imferno::ParseError,
                    ImfernoEdition::Current,
                    "The CPL XML could not be read.",
                )
                .with_detail(format!("{e:?}")),
            );
        }
    }

    issues
}

/// File name of the vendored ST 433 dcml schema in `specs/`.
const DCML_FILE: &str = "st433b-2008-am1-2011.xsd";

/// The dcml types the IMF schemas use.
const DCML_TYPES: [&str; 3] = ["UUIDType", "UserTextType", "RationalType"];

/// The declarations of [`DCML_TYPES`] as they stand in the vendored ST 433
/// schema, each renamed `ImfernoDcml<Type>`.
fn dcml_definitions() -> &'static str {
    static DEFINITIONS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DEFINITIONS.get_or_init(|| {
        let doc = uppsala::parse(DCML_XSD).expect("the vendored dcml schema parses");
        let root = doc.document_element().expect("the dcml schema has a root");
        let mut out = String::from("\n");
        for t in DCML_TYPES {
            let decl = doc
                .children_iter(root)
                .find(|&n| doc.element(n).and_then(|e| e.get_attribute("name")) == Some(t))
                .and_then(|n| doc.node_source(n))
                .unwrap_or_else(|| panic!("the dcml schema declares {t}"));
            out.push_str("  ");
            out.push_str(&decl.replacen(
                &format!("name=\"{t}\""),
                &format!("name=\"ImfernoDcml{t}\""),
                1,
            ));
            out.push('\n');
        }
        out
    })
}

/// Inline the ST 433 dcml types into a primary schema so it validates
/// without loading the dcml import from disk.
///
/// SMPTE XSDs `<xs:import>` the dcml namespace with no `schemaLocation`
/// and reference `dcml:UUIDType`, `dcml:UserTextType` and
/// `dcml:RationalType`. uppsala cannot resolve an import from memory, and
/// since 0.12 an unresolved type reference is a hard "Type not found"
/// error rather than lax validation. Reading the schema from disk is not
/// an option on wasm32.
///
/// This rewrites the schema text: the three types, copied from the vendored
/// ST 433 schema, are appended as top-level definitions in the schema's own
/// target namespace (bound to a private `imfdcml` prefix) and every
/// `"dcml:<Type>"` reference is pointed at them, so dcml-typed values are
/// checked against their facets (e.g. the `urn:uuid:` pattern). Schemas
/// without dcml references are returned unchanged.
fn inline_dcml_types(xsd_src: &str) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;

    if !DCML_TYPES
        .iter()
        .any(|t| xsd_src.contains(&format!("\"dcml:{t}\"")))
    {
        return Cow::Borrowed(xsd_src);
    }
    let definitions = dcml_definitions();

    // Locate the root <xs:schema ...> start tag and its targetNamespace.
    let Some(root_start) = xsd_src.find("<xs:schema") else {
        return Cow::Borrowed(xsd_src);
    };
    let Some(root_end_rel) = xsd_src[root_start..].find('>') else {
        return Cow::Borrowed(xsd_src);
    };
    let root_end = root_start + root_end_rel;
    let root_tag = &xsd_src[root_start..root_end];
    let Some(tns) = root_tag
        .split_once("targetNamespace=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(ns, _)| ns)
    else {
        return Cow::Borrowed(xsd_src);
    };
    let Some(close) = xsd_src.rfind("</xs:schema>") else {
        return Cow::Borrowed(xsd_src);
    };

    // Root tag gets the private prefix; definitions go last because
    // xs:import must precede all other top-level declarations.
    let mut out = String::with_capacity(xsd_src.len() + definitions.len() + 64);
    out.push_str(&xsd_src[..root_end]);
    out.push_str(&format!(" xmlns:imfdcml=\"{tns}\""));
    out.push_str(&xsd_src[root_end..close]);
    out.push_str(definitions);
    out.push_str(&xsd_src[close..]);

    for t in DCML_TYPES {
        out = out.replace(
            &format!("\"dcml:{t}\""),
            &format!("\"imfdcml:ImfernoDcml{t}\""),
        );
    }
    Cow::Owned(out)
}

/// Map a single uppsala diagnostic to a catalogue `ValidationIssue`.
///
/// Classification is by substring match on uppsala's message text — see
/// the comparison rows in `xsd_validate_spike_uppsala.rs` for the
/// canonical message shapes. Unrecognized messages fall through to
/// `SchemaConstraintFailed` so nothing is silently dropped.
pub fn translate(
    err: uppsala::ValidationError,
    cpl_id: Option<crate::assetmap::ImfUuid>,
    schema: XsdSchema,
) -> ValidationIssue {
    translate_in(
        err,
        cpl_id,
        schema,
        named::source_of(schema).as_slice(),
        None,
    )
}

/// [`translate`] for an error of a document validated against `schema`,
/// whose types belong to the first of `sources` that declares them, in the
/// document `instance` (which names the elements around the error).
fn translate_in(
    err: uppsala::ValidationError,
    cpl_id: Option<crate::assetmap::ImfUuid>,
    schema: XsdSchema,
    sources: &[XsdSource],
    instance: Option<&named::Instance>,
) -> ValidationIssue {
    let kind = classify(&err.message);
    let mut loc = Location::new();
    if let Some(id) = cpl_id {
        loc = loc.with_cpl(id);
    }
    // The element path (e.g. `CompositionPlaylist/EditRate`) goes into
    // the location; the rule stays one of the catalogue's XSD rules. It is
    // only available with the patched uppsala fork (feature
    // `uppsala-patched`); upstream uppsala lacks the field.
    // With the document at hand, the whole path of the element at the
    // error's position (an island's errors carry positions in the whole
    // document), so the path names one element.
    // A missing element is reported at its parent, with its own name: the
    // path goes on to it.
    let full = match (instance, err.line, err.column) {
        (Some(i), Some(line), Some(column)) => {
            i.path_at(line, column).map(|p| match element_path(&err) {
                Some(name)
                    if p.rsplit('/').next().map(|s| s.split('[').next()) != Some(Some(&name)) =>
                {
                    format!("{p}/{name}")
                }
                _ => p,
            })
        }
        _ => None,
    };
    if let Some(path) = full.or_else(|| element_path(&err)) {
        loc = loc.with_path(path);
    }
    if let Some(line) = err.line {
        loc = loc.with_line(line, err.column);
    }
    // A named rule of the standard that owns the schema, when the error
    // maps to one; its message names the elements, the detail keeps
    // uppsala's text and the position.
    if let Some(issue) = named::named_issue(&err, sources, document_kind(schema), instance) {
        let detail = match (err.line, err.column) {
            (Some(line), Some(col)) => format!("{} (at line {line}, column {col})", err.message),
            (Some(line), None) => format!("{} (at line {line})", err.message),
            _ => err.message,
        };
        return issue.with_detail(detail).with_location(loc);
    }
    // The line also goes into the message, the position into the detail.
    let (message, detail) = match (err.line, err.column) {
        (Some(line), Some(col)) => (
            schema_error_message(kind, Some(line)),
            format!("{} (at line {line}, column {col})", err.message),
        ),
        (Some(line), None) => (
            schema_error_message(kind, Some(line)),
            format!("{} (at line {line})", err.message),
        ),
        _ => (schema_error_message(kind, None), err.message),
    };
    ValidationIssue::from_rule(kind, schema, message)
        .with_detail(detail)
        .with_location(loc)
}

/// The message of a schema error of rule `kind`, at `line` when known:
/// `Schema error at line 12: a required element is missing.`
pub(crate) fn schema_error_message(kind: &Rule<XsdSchema>, line: Option<usize>) -> String {
    let what = match kind.name {
        "ElementMissing" => "a required element is missing",
        "UnexpectedElement" => "an element is not allowed where it appears",
        "PatternInvalid" => "a value does not have the required format",
        "TypeInvalid" => "a value is not of the required type",
        _ => "the document breaks a schema rule",
    };
    match line {
        Some(line) => format!("Schema error at line {line}: {what}."),
        None => format!("Schema error: {what}."),
    }
}

/// The kind of document a schema validates (`OPL`, `CPL`), for a message.
fn document_kind(schema: XsdSchema) -> &'static str {
    match schema {
        XsdSchema::Cpl2013 | XsdSchema::Cpl2016 | XsdSchema::Cpl2020 => "CPL",
        XsdSchema::Pkl2016 | XsdSchema::DciPkl2007 => "Packing List",
        XsdSchema::Scm2018 => "Sidecar Composition Map",
        XsdSchema::Opl2014 => "OPL",
        XsdSchema::AssetMap2014 => "Asset Map",
        XsdSchema::Custom | XsdSchema::NoSchema => "document",
    }
}

/// The SMPTE standard a namespace URI belongs to (`ST 2067-101` for
/// `http://www.smpte-ra.org/schemas/2067-101/2014/scale-macro`), if it
/// names one.
fn namespace_standard(ns: &str) -> Option<String> {
    let rest = ns
        .split_once("smpte-ra.org/schemas/")
        .or_else(|| ns.split_once("smpte-ra.org/ns/"))?
        .1;
    let number = rest.split('/').next()?;
    number
        .starts_with(|c: char| c.is_ascii_digit())
        .then(|| format!("ST {number}"))
}

/// `Skipped the schema check of the parts of this OPL defined in ST 2067-101
/// and ST 2067-103: imferno has no schema for them yet.` for unchecked
/// `{ns}Type` names.
fn unchecked_types_message(schema: XsdSchema, types: &[String]) -> String {
    let mut standards: Vec<String> = Vec::new();
    for t in types {
        let ns = t
            .strip_prefix('{')
            .and_then(|r| r.split_once('}'))
            .map(|(ns, _)| ns);
        if let Some(s) = ns.and_then(namespace_standard) {
            if !standards.contains(&s) {
                standards.push(s);
            }
        }
    }
    let doc = document_kind(schema);
    match standards.as_slice() {
        [] => format!(
            "Skipped the schema check of parts of this {doc}: imferno has no schema for them yet."
        ),
        [one] => format!(
            "Skipped the schema check of the parts of this {doc} defined in {one}: imferno has \
             no schema for them yet."
        ),
        [init @ .., last] => format!(
            "Skipped the schema check of the parts of this {doc} defined in {} and {last}: \
             imferno has no schema for them yet.",
            init.join(", ")
        ),
    }
}

#[cfg(feature = "uppsala-patched")]
fn element_path(err: &uppsala::ValidationError) -> Option<String> {
    err.element_path.clone().filter(|p| !p.is_empty())
}

#[cfg(not(feature = "uppsala-patched"))]
fn element_path(_err: &uppsala::ValidationError) -> Option<String> {
    None
}

fn classify(message: &str) -> &'static Rule<XsdSchema> {
    // Patterns are observed from uppsala v0.4.0 — see the spike's
    // boundary probe + synthetic-broken-CPL output for the message
    // shapes these match. New uppsala versions may add new shapes;
    // anything unrecognized falls through to SchemaConstraintFailed.
    if message.contains("Expected at least") && message.contains("occurrence") {
        &xsd::ElementMissing
    } else if message.contains("Unexpected element")
        || message.contains("does not match any choice alternative")
    {
        &xsd::UnexpectedElement
    } else if message.contains("not match pattern") || message.contains("does not match") {
        &xsd::PatternInvalid
    } else if message.contains("is not a valid") {
        &xsd::TypeInvalid
    } else {
        &xsd::SchemaConstraintFailed
    }
}

fn parse_failure_issue(
    role: &'static str,
    err: impl std::fmt::Debug,
    cpl_id: Option<crate::assetmap::ImfUuid>,
    schema: XsdSchema,
) -> ValidationIssue {
    let mut loc = Location::new();
    if let Some(id) = cpl_id {
        loc = loc.with_cpl(id);
    }
    ValidationIssue::from_rule(
        &xsd::ValidationAborted,
        schema,
        "Skipped the schema check: the XML could not be read.",
    )
    .with_detail(format!("Failed to parse {role}: {err:?}"))
    .with_location(loc)
}

fn schema_build_failure_issue(
    err: impl std::fmt::Debug,
    cpl_id: Option<crate::assetmap::ImfUuid>,
    schema: XsdSchema,
) -> ValidationIssue {
    let mut loc = Location::new();
    if let Some(id) = cpl_id {
        loc = loc.with_cpl(id);
    }
    ValidationIssue::from_rule(
        &xsd::ValidationAborted,
        schema,
        "Skipped the schema check: imferno could not load the schema.",
    )
    .with_detail(format!(
        "The schema parsed, but building its validator failed: {err:?}"
    ))
    .with_location(loc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Severity;

    const MINI_XSD: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
      <xs:element name="thing">
        <xs:complexType>
          <xs:sequence>
            <xs:element name="name" type="xs:string"/>
            <xs:element name="count" type="xs:positiveInteger"/>
          </xs:sequence>
        </xs:complexType>
      </xs:element>
    </xs:schema>"#;

    #[test]
    fn inline_dcml_types_leaves_schemas_without_dcml_untouched() {
        assert!(matches!(
            inline_dcml_types(MINI_XSD),
            std::borrow::Cow::Borrowed(_)
        ));
    }

    #[test]
    fn inline_dcml_types_rewrites_every_dcml_reference() {
        let out = inline_dcml_types(IMF_CPL_2013_XSD);
        assert!(!out.contains("\"dcml:"), "dcml reference left behind");
        assert!(out.contains("xmlns:imfdcml="));
        assert!(out.contains("name=\"ImfernoDcmlUUIDType\""));
        // Definitions must come after xs:import (XSD ordering rule).
        let import = out.find("<xs:import").expect("import kept");
        let def = out
            .find("ImfernoDcmlUUIDType\">")
            .expect("definition added");
        assert!(import < def);
    }

    #[test]
    fn valid_doc_yields_no_issues() {
        let xml = "<thing><name>x</name><count>5</count></thing>";
        let issues = validate_against_schema(xml, MINI_XSD, None);
        assert!(issues.is_empty(), "expected no issues, got: {issues:#?}");
    }

    #[test]
    fn missing_required_classifies_as_element_missing() {
        let xml = "<thing><name>x</name></thing>";
        let issues = validate_against_schema(xml, MINI_XSD, None);
        assert!(!issues.is_empty());
        assert!(
            issues.iter().any(|i| i.code.contains("ElementMissing")),
            "expected XSD/ElementMissing: {issues:#?}"
        );
    }

    #[test]
    fn unknown_element_classifies_as_unexpected_element() {
        let xml = "<thing><name>x</name><count>5</count><unknown/></thing>";
        let issues = validate_against_schema(xml, MINI_XSD, None);
        assert!(
            issues.iter().any(|i| i.code.contains("UnexpectedElement")),
            "expected XSD/UnexpectedElement: {issues:#?}"
        );
    }

    #[test]
    fn invalid_type_classifies_as_type_invalid() {
        let xml = "<thing><name>x</name><count>not-a-number</count></thing>";
        let issues = validate_against_schema(xml, MINI_XSD, None);
        assert!(
            issues.iter().any(|i| i.code.contains("TypeInvalid")),
            "expected XSD/TypeInvalid: {issues:#?}"
        );
    }

    #[test]
    fn negative_for_positive_classifies_as_type_invalid() {
        let xml = "<thing><name>x</name><count>-1</count></thing>";
        let issues = validate_against_schema(xml, MINI_XSD, None);
        assert!(
            issues.iter().any(|i| i.code.contains("TypeInvalid")),
            "expected XSD/TypeInvalid for negative-positive: {issues:#?}"
        );
    }

    #[test]
    fn malformed_schema_aborts_with_critical() {
        // Genuinely malformed XML — trips the schema-side parse path.
        let issues = validate_against_schema("<x/>", "<broken schema", None);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].severity, Severity::Critical);
    }

    #[test]
    fn malformed_instance_aborts_with_critical() {
        let issues = validate_against_schema("<not closed", MINI_XSD, None);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].severity, Severity::Critical);
    }

    // ── FIX-6: pin classify() against each expected uppsala message shape ───
    //
    // The classifier is substring-based, so an uppsala upgrade that re-words
    // an error message would silently downgrade the diagnostic to the
    // catch-all `SchemaConstraintFailed`. These tests pin the five message
    // shapes observed in uppsala 0.4 + the imferno-patches fork; if any
    // string match here breaks, this test catches it before the change ships.

    #[test]
    fn classifier_pins_element_missing_shape() {
        let m = "Expected at least 1 occurrence of element 'EditRate'";
        assert_eq!(classify(m), &xsd::ElementMissing);
    }

    #[test]
    fn classifier_pins_unexpected_element_shape() {
        let m = "Unexpected element 'BogusTag' encountered";
        assert_eq!(classify(m), &xsd::UnexpectedElement);
    }

    #[test]
    fn classifier_pins_pattern_invalid_shape_v1() {
        let m = "Value 'abc' does not match pattern '[0-9]+'";
        assert_eq!(classify(m), &xsd::PatternInvalid);
    }

    #[test]
    fn classifier_pins_choice_mismatch_as_unexpected_element() {
        // An element that fits no branch of an xs:choice is a content-model
        // violation, not a pattern facet ("does not match" is shared).
        let m = "Element 'Bogus' does not match any choice alternative";
        assert_eq!(classify(m), &xsd::UnexpectedElement);
    }

    #[test]
    fn classifier_pins_pattern_invalid_shape_v2() {
        // Some uppsala paths emit the truncated phrasing without "pattern".
        let m = "Value does not match the expected facet";
        assert_eq!(classify(m), &xsd::PatternInvalid);
    }

    #[test]
    fn classifier_pins_type_invalid_shape() {
        let m = "Value 'not-a-number' is not a valid xs:positiveInteger";
        assert_eq!(classify(m), &xsd::TypeInvalid);
    }

    #[test]
    fn classifier_falls_back_to_schema_constraint_failed() {
        let m = "Some new message shape we don't know yet";
        assert_eq!(classify(m), &xsd::SchemaConstraintFailed);
    }

    // ── FIX-9: non-CPL XSD pre-pass entry points ────────────────────────────
    //
    // The entry points use the vendored OPL / SCM / DCI-PKL schemas. We
    // don't have vendored XSDs for modern PKL / AssetMap / VolumeIndex so
    // those code paths simply return empty.

    #[test]
    fn validate_opl_xml_passes_clean_opl() {
        // Minimal OPL stripped down to the schema-required elements.
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<OutputProfileList xmlns="http://www.smpte-ra.org/schemas/2067-100/2014">
    <Id>urn:uuid:8cf83c32-4949-4f00-b081-01e12b18932f</Id>
    <IssueDate>2016-06-14T19:22:37Z</IssueDate>
    <Issuer>Imferno</Issuer>
    <Creator>Imferno</Creator>
    <CompositionPlaylistId>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</CompositionPlaylistId>
    <MacroList/>
</OutputProfileList>"#;
        let issues = validate_opl_xml(xml);
        // The composite schema may still flag missing xmldsig content; the
        // important property here is the pre-pass is invokable end-to-end.
        for i in &issues {
            assert!(
                i.source == crate::diagnostics::IssueSource::XsdLayer,
                "expected schema findings only, got {i:#?}"
            );
        }
    }

    #[test]
    fn validate_opl_xml_flags_missing_required_field() {
        // Dropping <Issuer> from the OPL trips the schema's required-element check.
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<OutputProfileList xmlns="http://www.smpte-ra.org/schemas/2067-100/2014">
    <Id>urn:uuid:8cf83c32-4949-4f00-b081-01e12b18932f</Id>
    <IssueDate>2016-06-14T19:22:37Z</IssueDate>
    <Creator>Imferno</Creator>
    <CompositionPlaylistId>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</CompositionPlaylistId>
    <MacroList/>
</OutputProfileList>"#;
        let issues = validate_opl_xml(xml);
        assert!(
            issues
                .iter()
                .any(|i| i.rule.0 == "ST2067-100/OutputProfileListTypeElementMissing"),
            "expected a missing element of the OPL: {issues:#?}"
        );
    }

    #[test]
    fn validate_scm_xml_passes_clean_scm() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<SidecarCompositionMap xmlns="http://www.smpte-ra.org/ns/2067-9/2018">
    <Id>urn:uuid:8cf83c32-4949-4f00-b081-01e12b18932f</Id>
    <Properties>
        <IssueDate>2024-01-01T00:00:00Z</IssueDate>
    </Properties>
    <SidecarAssetList>
        <SidecarAsset>
            <Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
            <AssociatedCPLList>
                <CPLId>urn:uuid:75864667-c65e-4aae-a5b2-fa5ea5fe31b7</CPLId>
            </AssociatedCPLList>
        </SidecarAsset>
    </SidecarAssetList>
</SidecarCompositionMap>"#;
        let issues = validate_scm_xml(xml);
        assert!(issues.is_empty(), "{issues:#?}");
    }

    #[test]
    fn validate_pkl_xml_skips_namespace_without_pkl_companion() {
        // The bare core-constraints namespaces are not PKL namespaces of
        // any edition: skipped, and said so.
        use crate::assetmap::PklNamespace;
        for ns in [
            PklNamespace::Smpte2067_2_2013,
            PklNamespace::Smpte2067_2_2016,
            PklNamespace::Smpte2067_2_2020,
        ] {
            let issues = validate_pkl_xml("<irrelevant/>", &ns);
            assert_eq!(issues.len(), 1, "{ns}: {issues:#?}");
            assert_eq!(issues[0].code, "XSD:NoSchema/NotValidated");
        }
    }

    #[test]
    fn validate_pkl_xml_runs_for_modern_2016_pkl_namespace() {
        use crate::assetmap::PklNamespace;
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<PackingList xmlns="http://www.smpte-ra.org/schemas/2067-2/2016/PKL">
    <Id>urn:uuid:f5e93462-aed2-44ad-a4ba-2adb65823e7c</Id>
    <IssueDate>2024-01-01T00:00:00Z</IssueDate>
    <Issuer>Imferno</Issuer>
    <Creator>Imferno</Creator>
    <AssetList><Asset>
        <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
        <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>
        <Size>1024</Size>
        <Type>application/mxf</Type>
        <HashAlgorithm Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/>
    </Asset></AssetList>
</PackingList>"#;
        let issues = validate_pkl_xml(xml, &PklNamespace::Smpte2067_2_2016Pkl);
        assert!(issues.is_empty(), "clean 2016 PKL: {issues:#?}");

        // HashAlgorithm is ds:DigestMethodType: its Algorithm attribute is
        // required (W3C xmldsig schema).
        let no_algorithm = xml.replace(
            r#"<HashAlgorithm Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/>"#,
            "<HashAlgorithm/>",
        );
        let issues = validate_pkl_xml(&no_algorithm, &PklNamespace::Smpte2067_2_2016Pkl);
        assert!(
            issues
                .iter()
                .any(|i| i.code.starts_with("XSD:PKL-2016:K/")
                    && i.full_text().contains("Algorithm")),
            "HashAlgorithm without Algorithm: {issues:#?}"
        );
    }

    #[test]
    fn validate_pkl_xml_runs_for_dci_namespace() {
        use crate::assetmap::PklNamespace;
        // A clean DCI PKL — exercises the wiring; schema content
        // assertions are loose since the goal is end-to-end invokability.
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<PackingList xmlns="http://www.smpte-ra.org/schemas/429-8/2007/PKL">
    <Id>urn:uuid:f5e93462-aed2-44ad-a4ba-2adb65823e7c</Id>
    <IssueDate>2024-01-01T00:00:00Z</IssueDate>
    <Issuer>Imferno</Issuer>
    <Creator>Imferno</Creator>
    <AssetList><Asset>
        <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
        <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>
        <Size>1024</Size>
        <Type>application/mxf</Type>
    </Asset></AssetList>
</PackingList>"#;
        let issues = validate_pkl_xml(xml, &PklNamespace::Dci429_8);
        for i in &issues {
            assert!(
                i.source == crate::diagnostics::IssueSource::XsdLayer,
                "expected schema findings only, got {i:#?}"
            );
        }
    }

    // ── Classifier e2e pin: PatternInvalid ──────────────────────────────────
    //
    // The FIX-6 pins above assert `classify()` against hard-coded message
    // strings — they can't catch uppsala re-wording its emissions. The
    // ElementMissing / UnexpectedElement / TypeInvalid shapes each have an
    // end-to-end test (real uppsala emission → classified code) but
    // PatternInvalid did not: an uppsala upgrade that re-worded its
    // pattern-facet message would silently reroute those violations to
    // SchemaConstraintFailed with no test failing. This closes that hole.

    #[test]
    fn pattern_violation_classifies_as_pattern_invalid_end_to_end() {
        let pattern_xsd = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
          <xs:element name="tag">
            <xs:simpleType>
              <xs:restriction base="xs:string">
                <xs:pattern value="urn:uuid:[0-9a-f-]{36}"/>
              </xs:restriction>
            </xs:simpleType>
          </xs:element>
        </xs:schema>"#;
        let issues = validate_against_schema("<tag>not-a-uuid</tag>", pattern_xsd, None);
        assert!(
            issues.iter().any(|i| i.code.contains("PatternInvalid")),
            "uppsala's pattern-facet message must classify as XSD/PatternInvalid — \
             if this fails after an uppsala upgrade, update classify()'s substring \
             match to the new message shape: {issues:#?}"
        );
    }

    // ── Unknown-namespace skip notice ────────────────────────────────────────

    #[test]
    fn dci_namespace_cpl_emits_not_validated_info() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/429-7/2006/CPL">
    <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
    <IssueDate>2024-01-01T00:00:00Z</IssueDate>
    <ContentTitle>DCI Era</ContentTitle>
    <EditRate>24 1</EditRate>
    <SegmentList><Segment>
        <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
        <SequenceList/>
    </Segment></SegmentList>
</CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml).expect("DCI CPL should parse");
        let issues = validate_parsed_cpl(&cpl);
        assert_eq!(
            issues.len(),
            1,
            "expected exactly the skip notice: {issues:#?}"
        );
        assert_eq!(issues[0].code, "XSD:NoSchema/NotValidated");
        assert_eq!(issues[0].severity, Severity::Info);
        assert!(
            issues[0].full_text().contains("429-7/2006"),
            "message should name the skipped namespace: {}",
            issues[0].message
        );
    }

    #[test]
    fn unknown_namespace_cpl_emits_not_validated_info() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="http://example.com/not-a-smpte-namespace">
    <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
    <IssueDate>2024-01-01T00:00:00Z</IssueDate>
    <ContentTitle>Mystery</ContentTitle>
    <EditRate>24 1</EditRate>
    <SegmentList><Segment>
        <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
        <SequenceList/>
    </Segment></SegmentList>
</CompositionPlaylist>"#;
        let cpl = match crate::cpl::parse_cpl(xml) {
            Ok(c) => c,
            // If the parser rejects unknown namespaces outright the skip
            // notice is unreachable for this input — that's fine, the DCI
            // test above still covers the branch.
            Err(_) => return,
        };
        let issues = validate_parsed_cpl(&cpl);
        assert_eq!(
            issues.len(),
            1,
            "expected exactly the skip notice: {issues:#?}"
        );
        assert_eq!(issues[0].code, "XSD:NoSchema/NotValidated");
        assert_eq!(issues[0].severity, Severity::Info);
    }

    #[test]
    fn known_namespace_cpl_does_not_emit_not_validated() {
        // Clean 2013-namespace CPL — the schema pre-pass runs, so no
        // skip notice may appear regardless of what else fires.
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
    <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
    <IssueDate>2024-01-01T00:00:00Z</IssueDate>
    <ContentTitle>Modern</ContentTitle>
    <EditRate>24 1</EditRate>
    <SegmentList><Segment>
        <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
        <SequenceList/>
    </Segment></SegmentList>
</CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml).expect("2013 CPL should parse");
        let issues = validate_parsed_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| i.code == "XSD:NoSchema/NotValidated"),
            "known namespace must not emit the skip notice: {issues:#?}"
        );
    }

    /// ST 433:2008 §5.3: RationalType is two xs:long values whose second
    /// (the denominator) is not zero. Each CPL schema checks EditRate
    /// against that pattern.
    #[test]
    fn an_edit_rate_with_a_zero_denominator_breaks_the_schema() {
        use crate::catalogue::st2067_3::St2067_3Edition;
        use crate::cpl::CplNamespace;
        let cpl = |ns: &str, rate: &str| {
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="{ns}">
    <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
    <IssueDate>2024-01-01T00:00:00Z</IssueDate>
    <ContentTitle>T</ContentTitle>
    <EditRate>{rate}</EditRate>
    <SegmentList><Segment>
        <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
        <SequenceList/>
    </Segment></SegmentList>
</CompositionPlaylist>"#
            )
        };
        for (ns, namespace, edition, code) in [
            (
                "http://www.smpte-ra.org/schemas/2067-3/2013",
                CplNamespace::Smpte2067_3_2013,
                None,
                "ST2067-3:2013:5.1/CompositionPlaylistTypeValueInvalid",
            ),
            (
                "http://www.smpte-ra.org/schemas/2067-3/2016",
                CplNamespace::Smpte2067_3_2016,
                None,
                "ST2067-3:2016:5.1/CompositionPlaylistTypeValueInvalid",
            ),
            (
                "http://www.smpte-ra.org/schemas/2067-3/2016",
                CplNamespace::Smpte2067_3_2016,
                Some(St2067_3Edition::V2020),
                "ST2067-3:2020:5.1/CompositionPlaylistTypeValueInvalid",
            ),
        ] {
            let bad = validate_cpl_text_as(&cpl(ns, "24 0"), &namespace, None, edition);
            assert!(bad.iter().any(|i| i.code == code), "{code}: {bad:#?}");
            // Three numbers: not a RationalType either (length 2).
            let three = validate_cpl_text_as(&cpl(ns, "24 1 1"), &namespace, None, edition);
            assert!(three.iter().any(|i| i.code == code), "{three:#?}");
            let good = validate_cpl_text_as(&cpl(ns, "24000 1001"), &namespace, None, edition);
            assert!(good.is_empty(), "{good:#?}");
            // A list type collapses its whitespace before the pattern
            // applies (XSD Part 2 §4.3.6).
            for rate in ["  24   1  ", "24\n1", "24\t 1"] {
                let spaced = validate_cpl_text_as(&cpl(ns, rate), &namespace, None, edition);
                assert!(spaced.is_empty(), "{rate:?}: {spaced:#?}");
            }
            let bad = validate_cpl_text_as(&cpl(ns, " 24\n 0 "), &namespace, None, edition);
            assert!(bad.iter().any(|i| i.code == code), "{code}: {bad:#?}");
        }
    }

    /// XSD Part 2 §4.3.6: a pattern applies to the value after whiteSpace
    /// normalization: collapse for a list or a type that sets it, replace
    /// for xs:normalizedString, none for xs:string.
    #[test]
    fn a_pattern_applies_after_white_space_normalization() {
        let schema = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
            <xs:simpleType name="Collapsed">
                <xs:restriction base="xs:string">
                    <xs:whiteSpace value="collapse"/>
                    <xs:pattern value="a b"/>
                </xs:restriction>
            </xs:simpleType>
            <xs:simpleType name="Derived">
                <xs:restriction base="Collapsed"><xs:maxLength value="5"/></xs:restriction>
            </xs:simpleType>
            <xs:simpleType name="Kept">
                <xs:restriction base="xs:string"><xs:pattern value="c d"/></xs:restriction>
            </xs:simpleType>
            <xs:simpleType name="Replaced">
                <xs:restriction base="xs:normalizedString"><xs:pattern value="e  f"/></xs:restriction>
            </xs:simpleType>
            <xs:element name="r"><xs:complexType><xs:sequence>
                <xs:element name="c" type="Collapsed"/>
                <xs:element name="d" type="Derived"/>
                <xs:element name="k" type="Kept"/>
                <xs:element name="p" type="Replaced"/>
            </xs:sequence></xs:complexType></xs:element>
        </xs:schema>"#;
        let patterns = |doc: &str| -> Vec<String> {
            validate_against_schema(doc, schema, None)
                .into_iter()
                .filter(|i| i.code.ends_with("/PatternInvalid"))
                .map(|i| i.detail.unwrap_or_default())
                .collect()
        };
        assert!(
            patterns("<r><c> a\n\tb </c><d>a  b</d><k>c d</k><p>e\t\nf</p></r>").is_empty(),
            "{:?}",
            patterns("<r><c> a\n\tb </c><d>a  b</d><k>c d</k><p>e\t\nf</p></r>")
        );
        // xs:string preserves: a tab is not a space.
        assert_eq!(
            patterns("<r><c>a b</c><d>a b</d><k>c\td</k><p>e  f</p></r>").len(),
            1
        );
        // Normalized, the value still misses the pattern.
        assert_eq!(
            patterns("<r><c>a\nc</c><d>a b</d><k>c d</k><p>e  f</p></r>").len(),
            1
        );
    }
}
