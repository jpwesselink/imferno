//! Validating one IMF document on its own: an Asset Map, a Packing List, a
//! Composition Playlist, a Volume Index, an Output Profile List or a
//! Sidecar Composition Map, without the rest of its package.
//!
//! The document is read as the package loader reads it, so it gets the
//! same schema and load-time checks, and then the checks of the package
//! validation that need only that document: its structure, its Ids, the
//! Asset Map paths (Map Profile), its signature, the edition it follows.
//! What needs other documents or the package files does not run: the
//! Packing List and Asset Map cross-checks, the Track Files of a CPL,
//! presence, size and hashes, the MXF checks. Findings about documents that
//! are not there (no Asset Map, no Packing List) are not reported. The
//! report says so with `IMFERNO:Package/PackageChecksNotRun`, which clears
//! `is_fully_validated`.
//!
//! The result is a [`ValidationResult`] whose package holds just that
//! document, so every output format works on it unchanged.

use super::{
    is_delivery_rule, FileValidationError, Imferno, ValidationIssue, ValidationOptions,
    ValidationProfile, ValidationReport, ValidationResult,
};
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_2::St2067_2Edition;
use crate::catalogue::st2067_9;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The kinds of IMF document that can be validated on their own, named as
/// the CLI's `--as` takes them (`assetmap`, `pkl`, `cpl`, `volindex`,
/// `opl`, `scm`, `ttml`).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DocumentKind {
    /// Asset Map (ST 429-9), root element `AssetMap`.
    #[serde(rename = "assetmap")]
    AssetMap,
    /// Packing List (ST 429-8, ST 2067-2 Annex J/K), root element `PackingList`.
    #[serde(rename = "pkl")]
    Pkl,
    /// Composition Playlist (ST 2067-3), root element `CompositionPlaylist`.
    #[serde(rename = "cpl")]
    Cpl,
    /// Volume Index (ST 429-9), root element `VolumeIndex`.
    #[serde(rename = "volindex")]
    VolIndex,
    /// Output Profile List (ST 2067-100), root element `OutputProfileList`.
    #[serde(rename = "opl")]
    Opl,
    /// Sidecar Composition Map (ST 2067-9), root element `SidecarCompositionMap`.
    #[serde(rename = "scm")]
    Scm,
    /// Timed text document (TTML, IMSC), root element `tt` in the TTML
    /// namespace: the document of a Timed Text Track File, validated on
    /// its own ([`validate_timed_text`]).
    #[serde(rename = "ttml")]
    TimedText,
}

impl DocumentKind {
    /// Every kind.
    pub const ALL: [DocumentKind; 7] = [
        DocumentKind::AssetMap,
        DocumentKind::Pkl,
        DocumentKind::Cpl,
        DocumentKind::VolIndex,
        DocumentKind::Opl,
        DocumentKind::Scm,
        DocumentKind::TimedText,
    ];

    /// The short name (`assetmap`, `pkl`, `cpl`, `volindex`, `opl`, `scm`,
    /// `ttml`).
    pub fn name(self) -> &'static str {
        match self {
            DocumentKind::AssetMap => "assetmap",
            DocumentKind::Pkl => "pkl",
            DocumentKind::Cpl => "cpl",
            DocumentKind::VolIndex => "volindex",
            DocumentKind::Opl => "opl",
            DocumentKind::Scm => "scm",
            DocumentKind::TimedText => "ttml",
        }
    }

    /// The kind of a short name ([`Self::name`]), any case.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|k| k.name().eq_ignore_ascii_case(name))
    }

    /// The local name of the document's root element.
    pub fn root_element(self) -> &'static str {
        match self {
            DocumentKind::AssetMap => "AssetMap",
            DocumentKind::Pkl => "PackingList",
            DocumentKind::Cpl => "CompositionPlaylist",
            DocumentKind::VolIndex => "VolumeIndex",
            DocumentKind::Opl => "OutputProfileList",
            DocumentKind::Scm => "SidecarCompositionMap",
            DocumentKind::TimedText => "tt",
        }
    }

    /// What the document is, in words (`Composition Playlist`).
    pub fn title(self) -> &'static str {
        match self {
            DocumentKind::AssetMap => "Asset Map",
            DocumentKind::Pkl => "Packing List",
            DocumentKind::Cpl => "Composition Playlist",
            DocumentKind::VolIndex => "Volume Index",
            DocumentKind::Opl => "Output Profile List",
            DocumentKind::Scm => "Sidecar Composition Map",
            DocumentKind::TimedText => "Timed Text Document",
        }
    }

    /// [`Self::title`] with its article (`an Asset Map`).
    pub fn a_title(self) -> String {
        match self {
            DocumentKind::AssetMap | DocumentKind::Opl => format!("an {}", self.title()),
            _ => format!("a {}", self.title()),
        }
    }

    /// The file name a document of this kind is given when the caller
    /// names none.
    pub fn default_file_name(self) -> &'static str {
        match self {
            DocumentKind::AssetMap => "ASSETMAP.xml",
            DocumentKind::Pkl => "PKL.xml",
            DocumentKind::Cpl => "CPL.xml",
            DocumentKind::VolIndex => "VOLINDEX.xml",
            DocumentKind::Opl => "OPL.xml",
            DocumentKind::Scm => "SCM.xml",
            DocumentKind::TimedText => "subtitles.ttml",
        }
    }

    /// The kind of a root element's local name; `tt` only when it is in
    /// the TTML namespace (checked by [`detect_document`]).
    fn from_root_element(root: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.root_element() == root)
    }
}

impl std::fmt::Display for DocumentKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl std::str::FromStr for DocumentKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_name(s).ok_or_else(|| {
            format!(
                "unknown document type '{s}', expected one of: {}",
                Self::ALL.map(|k| k.name()).join(", ")
            )
        })
    }
}

/// The document validated on its own (see [`ValidationResult::document`]).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ValidatedDocument {
    /// What the document is.
    pub kind: DocumentKind,
    /// Its file name, as the findings name it.
    pub name: String,
}

/// The kind of IMF document `xml` is, from the local name of its root
/// element (`AssetMap`, `PackingList`, `CompositionPlaylist`,
/// `VolumeIndex`, `OutputProfileList`, `SidecarCompositionMap`). Its
/// namespace is not looked at here: a document in another namespace (a
/// D-Cinema CPL, an Asset Map of another namespace) is still recognised,
/// and its own rules report the namespace. `None` when the root element is
/// none of those, or `xml` has no root element.
pub fn detect_document(xml: &str) -> Option<DocumentKind> {
    match crate::assetmap::root_element_name(xml)
        .and_then(|r| DocumentKind::from_root_element(&r))?
    {
        // A timed text document: `tt` in the TTML namespace only.
        DocumentKind::TimedText => crate::mxf::ttml_standalone::is_timed_text_document(xml)
            .then_some(DocumentKind::TimedText),
        kind => Some(kind),
    }
}

/// Validate one IMF document on its own, its kind told by its root element
/// ([`detect_document`]). See the [module docs](self) for what is checked.
/// A document of no known kind is a `ParseError` finding.
pub fn validate_document(xml: &str, options: &ValidationOptions) -> ValidationResult {
    validate_document_named(None, xml, None, options)
}

/// Validate one IMF document on its own: the general form of
/// [`validate_document`]. `name` is the document's file name, as the
/// findings name it (default: the usual name of its kind, such as
/// `CPL.xml`). `kind` is the kind to validate it as (`None`: told by its
/// root element). A document of no known kind, with no `kind` given, is
/// not validated: the result holds one `ParseError` finding saying what it
/// is. A document whose root element is not that of the `kind` given is
/// still validated as that kind, so its schema and reader findings show
/// what is wrong with it; a `DocumentTypeMismatch` finding says what its
/// root element is.
pub fn validate_document_named(
    name: Option<&str>,
    xml: &str,
    kind: Option<DocumentKind>,
    options: &ValidationOptions,
) -> ValidationResult {
    let detected = detect_document(xml);
    let what = || match crate::assetmap::root_element_name(xml) {
        Some(root) => format!("its root element is {root}"),
        None => "it is not an XML document".to_string(),
    };
    let (kind, mismatch) = match (kind, detected) {
        (Some(k), Some(d)) if k == d => (k, None),
        (None, Some(d)) => (d, None),
        (Some(k), detected) => {
            let shown = name.unwrap_or(k.default_file_name());
            let (message, detail, hint) = match detected {
                Some(d) => (
                    format!("'{shown}' is {}, not {}.", d.a_title(), k.a_title()),
                    format!(
                        "Its root element is {}; {} has {}. It was validated as {}, as asked.",
                        d.root_element(),
                        k.a_title(),
                        k.root_element(),
                        k.a_title()
                    ),
                    format!(
                        "Validate it as {} ({}), or let imferno tell the type from the root \
                         element.",
                        d.a_title(),
                        d.name()
                    ),
                ),
                None => (
                    format!("'{shown}' is not {}.", k.a_title()),
                    format!(
                        "{}; {} has {}. It was validated as {}, as asked.",
                        capitalise(&what()),
                        k.a_title(),
                        k.root_element(),
                        k.a_title()
                    ),
                    "Check that the file is the IMF document you meant to validate.".to_string(),
                ),
            };
            let issue = ValidationIssue::from_rule(
                &imferno::DocumentTypeMismatch,
                ImfernoEdition::Current,
                message,
            )
            .with_detail(detail)
            .with_suggestion(hint)
            .with_file(shown);
            (k, Some(issue))
        }
        (None, None) => {
            return not_validated(
                format!(
                    "'{}' is not an IMF document imferno knows, so it was not validated.",
                    name.unwrap_or("the document")
                ),
                format!(
                    "{}. imferno validates an Asset Map, Packing List, Composition Playlist, \
                     Volume Index, Output Profile List, Sidecar Composition Map or timed text \
                     document (root element {}).",
                    capitalise(&what()),
                    DocumentKind::ALL.map(|k| k.root_element()).join(", ")
                ),
                "Name the type it is (--as, or the typed functions such as validateCpl), or \
                 validate the package folder."
                    .to_string(),
                None,
                options,
            );
        }
    };
    let name = name
        .map(str::to_string)
        .unwrap_or_else(|| kind.default_file_name().to_string());
    if kind == DocumentKind::TimedText {
        return timed_text_result(&name, xml, mismatch, None, options);
    }
    match Imferno::from_document(kind, &name, xml) {
        Ok((package, loaded)) => {
            let validation = package.document_report(kind, &loaded, &name, xml, mismatch, options);
            ValidationResult {
                package: package.into_document_package(kind, &loaded, &name),
                validation,
                rule_warnings: options.rules.validate(),
                document: Some(ValidatedDocument { kind, name }),
                timed_text: None,
            }
        }
        Err(e) => {
            let mut result = not_validated(
                format!(
                    "The {} '{}' could not be read, so it was not validated.",
                    kind.title(),
                    name
                ),
                e.to_string(),
                format!(
                    "Check that '{name}' is a well-formed {} document.",
                    kind.title()
                ),
                mismatch,
                options,
            );
            result.document = Some(ValidatedDocument { kind, name });
            result
        }
    }
}

/// Validate a timed text (TTML) document on its own, not in a Timed Text
/// Track File: the checks its Track File would give it under the ST
/// 2067-2 edition that cites its IMSC version, with the same rule codes,
/// except those that need the Track File
/// ([`crate::mxf::ttml_standalone`]). The IMSC version and profile are
/// `options.imsc` and `options.imsc_profile`, else what the document
/// signals. `images` reads the images it references by their paths
/// relative to its folder; `None`: they are not checked, and the report
/// says so. `name` is its file name as the findings name it. A document
/// whose root element is not `tt` in the TTML namespace is still
/// validated, with a `DocumentTypeMismatch` finding.
pub fn validate_timed_text(
    name: Option<&str>,
    xml: &str,
    images: Option<&mut dyn crate::mxf::ttml_standalone::ImageFiles>,
    options: &ValidationOptions,
) -> ValidationResult {
    let kind = DocumentKind::TimedText;
    let shown = name.unwrap_or(kind.default_file_name());
    let mismatch = (detect_document(xml) != Some(kind)).then(|| {
        let what = match detect_document(xml) {
            Some(d) => format!("It is {}", d.a_title()),
            None => match crate::assetmap::root_element_name(xml) {
                Some(root) => format!("Its root element is {root}"),
                None => "It is not an XML document".to_string(),
            },
        };
        ValidationIssue::from_rule(
            &imferno::DocumentTypeMismatch,
            ImfernoEdition::Current,
            format!("'{shown}' is not {}.", kind.a_title()),
        )
        .with_detail(format!(
            "{what}; a timed text document has tt in the TTML namespace. It was validated as \
             a timed text document, as asked."
        ))
        .with_suggestion("Check that the file is the timed text document you meant to validate.")
        .with_file(shown)
    });
    timed_text_result(shown, xml, mismatch, images, options)
}

/// The result of a timed text document on its own.
fn timed_text_result(
    name: &str,
    xml: &str,
    mismatch: Option<ValidationIssue>,
    images: Option<&mut dyn crate::mxf::ttml_standalone::ImageFiles>,
    options: &ValidationOptions,
) -> ValidationResult {
    use crate::mxf::ttml_standalone::{check, Standalone};
    let (issues, info) = check(
        xml,
        name,
        Standalone {
            imsc: options.imsc,
            profile: options.imsc_profile,
            images,
        },
    );
    let mut report = ValidationReport::new(ValidationProfile::SMPTE);
    for issue in mismatch.into_iter().chain(issues) {
        report.add(issue);
    }
    let report = report.apply_rules(&options.rules);
    ValidationResult {
        package: Imferno::empty(),
        validation: if options.aggregate_repeats {
            report.aggregate()
        } else {
            report
        },
        rule_warnings: options.rules.validate(),
        document: Some(ValidatedDocument {
            kind: DocumentKind::TimedText,
            name: name.to_string(),
        }),
        timed_text: Some(info),
    }
}

/// [`validate_document_named`] for an Asset Map (ST 429-9).
pub fn validate_assetmap(xml: &str, options: &ValidationOptions) -> ValidationResult {
    validate_document_named(None, xml, Some(DocumentKind::AssetMap), options)
}

/// [`validate_document_named`] for a Packing List.
pub fn validate_pkl(xml: &str, options: &ValidationOptions) -> ValidationResult {
    validate_document_named(None, xml, Some(DocumentKind::Pkl), options)
}

/// [`validate_document_named`] for a Composition Playlist (ST 2067-3).
pub fn validate_cpl(xml: &str, options: &ValidationOptions) -> ValidationResult {
    validate_document_named(None, xml, Some(DocumentKind::Cpl), options)
}

/// [`validate_document_named`] for a Volume Index (ST 429-9).
pub fn validate_volindex(xml: &str, options: &ValidationOptions) -> ValidationResult {
    validate_document_named(None, xml, Some(DocumentKind::VolIndex), options)
}

/// [`validate_document_named`] for an Output Profile List (ST 2067-100).
pub fn validate_opl(xml: &str, options: &ValidationOptions) -> ValidationResult {
    validate_document_named(None, xml, Some(DocumentKind::Opl), options)
}

/// [`validate_document_named`] for a Sidecar Composition Map (ST 2067-9).
pub fn validate_scm(xml: &str, options: &ValidationOptions) -> ValidationResult {
    validate_document_named(None, xml, Some(DocumentKind::Scm), options)
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The result for a document that was not validated: an empty package and
/// one `ParseError` finding (and the `DocumentTypeMismatch` finding of a
/// document named as a type its root element is not).
fn not_validated(
    message: String,
    detail: String,
    hint: String,
    mismatch: Option<ValidationIssue>,
    options: &ValidationOptions,
) -> ValidationResult {
    let mut validation = ValidationReport::new(ValidationProfile::SMPTE);
    validation.add(
        ValidationIssue::from_rule(&imferno::ParseError, ImfernoEdition::Current, message)
            .with_detail(detail)
            .with_suggestion(hint),
    );
    if let Some(issue) = mismatch {
        validation.add(issue);
    }
    ValidationResult {
        package: Imferno::empty(),
        validation: validation.apply_rules(&options.rules),
        rule_warnings: options.rules.validate(),
        document: None,
        timed_text: None,
    }
}

/// The `PackageChecksNotRun` notice for a document of `kind` named `name`
/// validated on its own.
fn package_checks_not_run_notice(kind: DocumentKind, name: &str) -> ValidationIssue {
    let not_run = match kind {
        DocumentKind::AssetMap => {
            "the Packing Lists it lists, and the presence, size and hashes of its assets"
        }
        DocumentKind::Pkl => {
            "its Asset Map entries, the documents and Track Files it lists, and their \
             presence, size and hashes"
        }
        DocumentKind::Cpl => {
            "the Track Files its Resources use (their presence in a Packing List and the \
             Asset Map, their MXF checks), its Packing List entry and the Output Profile \
             Lists and Sidecar Composition Maps that name it"
        }
        DocumentKind::VolIndex => "the Asset Map and the volumes of the package",
        DocumentKind::Opl => "its CPL (the virtual tracks its aliases name)",
        DocumentKind::Scm => {
            "its CPLs and sidecar assets (whether they are in the package and listed in its \
             Packing List)"
        }
        // Its own notice ([`crate::mxf::ttml_standalone`]).
        DocumentKind::TimedText => "the Timed Text Track File that carries it",
    };
    ValidationIssue::from_rule(
        &imferno::PackageChecksNotRun,
        ImfernoEdition::Current,
        format!(
            "Validated the {} '{}' on its own: the checks that need the rest of the package \
             did not run.",
            kind.title(),
            crate::diagnostics::short_name(name)
        ),
    )
    .with_detail(format!(
        "Its schema and its own rules were checked. Not checked: {not_run}; findings about \
         documents that are not there are not reported."
    ))
    .with_suggestion("Validate the package folder to run every check.")
    .with_file(name)
}

/// ST 2067-2 §4.3 for an Output Profile List or Sidecar Composition Map
/// validated on its own: an XML declaration that names another encoding
/// than UTF-8, as the package validation reports it from the file
/// ([`Imferno::xml_document_encoding_issues`]). The text was read as UTF-8,
/// so only its declaration can say otherwise. `id` is the document's Id,
/// when it could be read.
fn not_utf8_issue(
    kind: DocumentKind,
    key: &str,
    xml: &str,
    id: Option<crate::assetmap::ImfUuid>,
    spec_ed: St2067_2Edition,
) -> Option<ValidationIssue> {
    let detail = super::xml_encoding_problem(xml.as_bytes(), true, false)?;
    let mut issue = ValidationIssue::from_rule(
        &crate::catalogue::st2067_2::XmlDocumentNotUtf8,
        spec_ed,
        format!(
            "The {} '{}' is not encoded in UTF-8.",
            kind.title(),
            crate::diagnostics::short_name(key)
        ),
    )
    .with_location(
        crate::diagnostics::Location::new()
            .with_file(PathBuf::from(key))
            .with_line(1, Some(1)),
    );
    match id {
        Some(id) => {
            issue = issue
                .with_detail(format!("Asset Id {id}: {detail}"))
                .with_context("asset_uuid", id.to_string());
        }
        None => issue = issue.with_detail(capitalise(&detail)),
    }
    Some(issue)
}

/// `report` with the document named as the caller names it: the name it
/// was read under replaced by `name` in every finding, and the Id the
/// loader's Asset Map gave it removed.
fn as_the_caller_names_it(
    mut report: ValidationReport,
    loaded: &Loaded,
    name: &str,
) -> ValidationReport {
    let key = loaded.key.as_str();
    let loader_id = loaded.loader_id.map(|id| id.to_string());
    let renamed = key != name;
    let short = crate::diagnostics::short_name(name);
    let fix = |text: &mut String, to: &str| {
        if let Some(id) = &loader_id {
            for prefix in [format!("Asset Id {id}: "), format!("Asset Id {id}; ")] {
                if let Some(rest) = text.strip_prefix(&prefix) {
                    // The reason that followed starts the text.
                    *text = capitalise(rest);
                }
                *text = text.replace(&prefix, "");
            }
        }
        if renamed {
            *text = text.replace(key, to);
        }
    };
    for issue in report
        .critical
        .iter_mut()
        .chain(&mut report.errors)
        .chain(&mut report.warnings)
        .chain(&mut report.info)
    {
        fix(&mut issue.message, &short);
        for text in [&mut issue.detail, &mut issue.suggestion]
            .into_iter()
            .flatten()
        {
            fix(text, name);
        }
        if let Some(id) = &loader_id {
            issue.context.retain(|_, v| v != id);
            if issue.location.cpl_id.is_some_and(|c| c.to_string() == *id) {
                issue.location.cpl_id = None;
            }
        }
        for value in issue.context.values_mut() {
            fix(value, name);
        }
        if let Some(f) = &mut issue.location.cpl_filename {
            fix(f, name);
        }
        if renamed && issue.location.file.as_deref() == Some(std::path::Path::new(key)) {
            issue.location.file = Some(PathBuf::from(name));
        }
    }
    report
}

/// The edition notices of a document validated on its own: those of a
/// package ([`Imferno::edition_notices`]), worded for the document. `read`:
/// whether a Packing List or CPL could be read as one.
///
/// - `EditionAssumed`: an Asset Map, Volume Index, Output Profile List or
///   Sidecar Composition Map does not say which ST 2067-2 edition its
///   package follows, and a CPL may not; the notice says that, not that
///   "the package" has no Packing List. A Packing List keeps the package
///   wording, which names its namespace.
/// - `DeliveryNotChecked`: for an ST 2067-2:2013 document, only for an
///   Asset Map and a Volume Index, the documents the delivery rules of the
///   later editions (ST 429-9 Annex A) are about. For the other documents
///   no check is left out for that edition, and the package wording (file
///   sizes and hashes still checked) does not hold for a document alone.
fn document_edition_notices(
    kind: DocumentKind,
    name: &str,
    edition: &super::PackageEdition,
    read: bool,
    report: &mut ValidationReport,
) {
    if let Some(why) = &edition.pinned {
        let why = match kind {
            DocumentKind::Pkl => why.clone(),
            _ => why.replace(
                "(it has no Packing List)",
                &format!(
                    "({} validated on its own has no Packing List)",
                    kind.a_title()
                ),
            ),
        };
        report.add(ValidationIssue::from_notice(
            &imferno::EditionPinned,
            ImfernoEdition::Current,
            &why,
        ));
    }
    if let Some(why) = &edition.assumed {
        let because = match kind {
            DocumentKind::Pkl | DocumentKind::Cpl if !read => Some(format!(
                "this {} could not be read, so nothing in it names one",
                kind.title()
            )),
            DocumentKind::Pkl => None,
            DocumentKind::Cpl => Some(
                "nothing in this Composition Playlist (its namespace, its \
                 ApplicationIdentification) names one"
                    .to_string(),
            ),
            _ => Some(format!(
                "{} does not say which edition its package follows (the namespace of a \
                 Packing List or a CPL does)",
                kind.a_title()
            )),
        };
        let text = match because {
            None => why.clone(),
            Some(because) => format!(
                "Could not tell which ST 2067-2 edition the package of this {} follows, so it \
                 was checked against ST 2067-2:{}. That is the newest; {because}. If you know \
                 the edition, pin it (coreSpec / --core-spec).",
                kind.title(),
                crate::diagnostics::Edition::label(edition.edition),
            ),
        };
        report.add(ValidationIssue::from_notice(
            &imferno::EditionAssumed,
            ImfernoEdition::Current,
            &text,
        ));
    }
    if let Some(why) = &edition.conflict {
        report.add(ValidationIssue::from_notice(
            &imferno::EditionConflict,
            ImfernoEdition::Current,
            why,
        ));
    }
    let rules = match kind {
        DocumentKind::AssetMap => {
            "the Asset Map is well-formed and its file paths follow ST 429-9 Annex A"
        }
        DocumentKind::VolIndex => "the Volume Index is well-formed",
        _ => return,
    };
    if edition.edition == St2067_2Edition::V2013 {
        report.add(
            ValidationIssue::from_rule(
                &imferno::DeliveryNotChecked,
                ImfernoEdition::Current,
                format!(
                    "Skipped the delivery checks of the {} '{}': it was checked against the \
                     2013 version of ST 2067-2, which has none.",
                    kind.title(),
                    crate::diagnostics::short_name(name)
                ),
            )
            .with_detail(format!(
                "ST 2067-2:2013 defines no delivery rules (§7: an IMP is a Packing List and \
                 the assets it references). The 2016 and 2020 editions do: {rules}."
            ))
            .with_file(name),
        );
    }
}

/// The ST 429-9 edition notice of a package
/// ([`Imferno::st429_9_edition_notice`]), naming the document validated on
/// its own: an Asset Map or a Volume Index (whose schema ST 429-9 also
/// defines), or another document with an ST 429-9 finding.
fn st429_9_edition_notice(
    kind: DocumentKind,
    edition: &super::PackageEdition,
    report: &mut ValidationReport,
) {
    if edition.determined && edition.edition != St2067_2Edition::V2013 {
        return;
    }
    let any = report
        .critical
        .iter()
        .chain(&report.errors)
        .chain(&report.warnings)
        .chain(&report.info)
        .any(|i| i.spec == crate::diagnostics::Spec::St429_9);
    if any {
        report.add(ValidationIssue::from_notice(
            &imferno::EditionAssumed,
            ImfernoEdition::Current,
            &format!(
                "Could not tell which ST 429-9 edition the {} follows, so it was checked \
                 against ST 429-9:2014. That is the newest; ST 429-9:2007 and ST 429-9:2014 \
                 share its namespace `http://www.smpte-ra.org/schemas/429-9/2007/AM`.",
                kind.title()
            ),
        ));
    }
}

/// The file name the loader reads the document under: `name` itself, so
/// the findings name it as the caller does, when the loader can take it as
/// the name of one document in the package folder (a file name, not a
/// path; not one the loader looks for by name). Else the usual name of
/// `kind`, which [`Imferno::document_report`] turns back into `name`. The
/// Asset Map and the Volume Index are read under their required names.
fn load_key(kind: DocumentKind, name: &str) -> String {
    let fits = !name.is_empty()
        && name.trim() == name
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\'])
        && !name.chars().any(char::is_control)
        && !name.eq_ignore_ascii_case("ASSETMAP.xml")
        && !name.eq_ignore_ascii_case("VOLINDEX.xml");
    match kind {
        DocumentKind::AssetMap | DocumentKind::VolIndex => kind.default_file_name().to_string(),
        _ if fits => name.to_string(),
        _ => kind.default_file_name().to_string(),
    }
}

/// `text` escaped for XML character data.
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// An Asset Map that locates one document, `key`, under the Id `id`
/// (flagged as a Packing List when `pkl`); none for `None`. It is the
/// loader's way in to the document, and itself not validated.
fn loader_asset_map(asset: Option<(crate::assetmap::ImfUuid, &str, bool)>) -> String {
    let asset = asset.map_or_else(String::new, |(id, key, pkl)| {
        format!(
            "<Asset><Id>urn:uuid:{id}</Id>{}<ChunkList><Chunk><Path>{}</Path></Chunk>\
             </ChunkList></Asset>",
            if pkl {
                "<PackingList>true</PackingList>"
            } else {
                ""
            },
            xml_escape(key)
        )
    });
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<AssetMap \
         xmlns=\"http://www.smpte-ra.org/schemas/429-9/2007/AM\"><Id>urn:uuid:\
         7f0b2b4e-2c5d-4f0e-9a51-1d4b2f6e8c10</Id><Creator>imferno</Creator>\
         <VolumeCount>1</VolumeCount><IssueDate>2020-01-01T00:00:00+00:00</IssueDate>\
         <Issuer>imferno</Issuer><AssetList>{asset}</AssetList></AssetMap>\n"
    )
}

/// The Id the loader's Asset Map gives a document whose own Id cannot be
/// read. It is the loader's, not the document's: the result does not show
/// it ([`Imferno::document_report`], [`Imferno::into_document_package`]).
const LOADER_ID: &str = "3c3f4b8e-8a0e-4d61-9a43-5e2f1c7b9d20";

/// How the document was read: the file name it was read under (see
/// [`load_key`]) and, when its own Id could not be read, the Id the
/// loader's Asset Map gave it ([`LOADER_ID`]).
struct Loaded {
    key: String,
    loader_id: Option<crate::assetmap::ImfUuid>,
}

impl Imferno {
    /// Load the document `xml` as the package loader does, alone and as
    /// `kind` (whatever its root element): an Asset Map as the package's, a
    /// Volume Index as its VOLINDEX.xml, another document through an Asset
    /// Map that locates it alone.
    fn from_document(kind: DocumentKind, name: &str, xml: &str) -> super::Result<(Self, Loaded)> {
        let key = load_key(kind, name);
        let mut loader_id = None;
        let mut files: BTreeMap<String, String> = BTreeMap::new();
        files.insert(key.clone(), xml.to_string());
        match kind {
            DocumentKind::AssetMap => {}
            DocumentKind::VolIndex => {
                files.insert("ASSETMAP.xml".into(), loader_asset_map(None));
            }
            _ => {
                // Under its own Id, when it can be read: the loader then
                // sees no Asset Map Id that differs from the document's.
                let id = match kind {
                    DocumentKind::Pkl => crate::assetmap::parse_pkl(xml).ok().map(|p| p.id),
                    DocumentKind::Cpl => crate::cpl::parse_cpl(xml).ok().map(|c| c.id),
                    DocumentKind::Opl => crate::assetmap::parse_opl(xml).ok().map(|o| o.id),
                    DocumentKind::Scm => crate::scm::parse_scm(xml).ok().map(|s| s.id),
                    DocumentKind::AssetMap | DocumentKind::VolIndex | DocumentKind::TimedText => {
                        None
                    }
                };
                let id = id.unwrap_or_else(|| {
                    let id = crate::assetmap::ImfUuid::parse(&format!("urn:uuid:{LOADER_ID}"))
                        .expect("valid UUID");
                    loader_id = Some(id);
                    id
                });
                files.insert(
                    "ASSETMAP.xml".into(),
                    loader_asset_map(Some((id, &key, kind == DocumentKind::Pkl))),
                );
            }
        }
        Self::load_file_map(&files, Some(kind)).map(|package| (package, Loaded { key, loader_id }))
    }

    /// The package as a result shows it: the document alone, under the
    /// caller's name. The Asset Map the loader read another document
    /// through is not part of it, nor the Id it gave the document.
    fn into_document_package(mut self, kind: DocumentKind, loaded: &Loaded, name: &str) -> Self {
        if kind != DocumentKind::AssetMap {
            self.asset_map = Self::empty().asset_map;
            self.xml_texts.remove("ASSETMAP.xml");
        }
        if let Some(id) = loaded.loader_id {
            self.asset_paths.remove(&id);
        }
        for path in self.asset_paths.values_mut() {
            if path.as_os_str() == loaded.key.as_str() {
                *path = PathBuf::from(name);
            }
        }
        self
    }

    /// The checks of the package validation that need only the document of
    /// `kind` (see the [module docs](self)), then locations, rule overrides
    /// and aggregation, as [`Self::validate`] does. The findings name the
    /// document `name`, the caller's name, whatever name it was read under
    /// (`loaded`). `xml` is its text; `mismatch` the finding that it is not
    /// of the kind it was validated as.
    fn document_report(
        &self,
        kind: DocumentKind,
        loaded: &Loaded,
        name: &str,
        xml: &str,
        mismatch: Option<ValidationIssue>,
        options: &ValidationOptions,
    ) -> ValidationReport {
        let key = loaded.key.as_str();
        use crate::validation::{
            validate_cpl_with_registry, ConfigurableValidatorRegistry, ValidatorSelection,
        };
        let selection = ValidatorSelection {
            core_spec: options.core_spec,
            cpl_spec: options.cpl_spec,
            iab_spec: options.iab_spec,
            app_specs: options.app_specs.clone(),
            ..Default::default()
        };
        let edition = self.package_edition(&selection.pins());
        let spec_ed = edition.edition;
        let delivery = spec_ed != St2067_2Edition::V2013;
        let mut report = ValidationReport::new(ValidationProfile::SMPTE);

        let keep = |issue: &ValidationIssue| delivery || !is_delivery_rule(issue);
        if kind == DocumentKind::VolIndex {
            for issue in self.volindex_issues.iter().filter(|i| keep(i)) {
                report.add(issue.clone());
            }
        } else {
            // The load-time findings of the document (schema, well-formed,
            // ST 430-2 signature, ...), of the package's edition.
            for issue in &self.parse_issues {
                let other_edition = issue
                    .context
                    .get(crate::dsig::profile::FOR_EDITION)
                    .is_some_and(|e| e != crate::diagnostics::Edition::label(spec_ed));
                if !other_edition && keep(issue) {
                    report.add(issue.clone());
                }
            }
        }

        match kind {
            DocumentKind::AssetMap => {
                if delivery {
                    let paths = self
                        .asset_map
                        .asset_list
                        .assets
                        .iter()
                        .flat_map(|a| a.chunk_list.chunks.iter().map(|c| c.path.as_str()));
                    for issue in crate::assetmap::map_profile::basic_map_profile_v2_issues(paths) {
                        report.add(issue);
                    }
                    for issue in self.assetmap_value_issues() {
                        report.add(issue);
                    }
                }
                // The Asset Map's own content: an empty AssetList, no asset
                // flagged as a Packing List (ST 429-9 §6.3).
                for issue in self
                    .validate_pkl_constraints()
                    .iter()
                    .filter(|e| {
                        matches!(
                            e,
                            FileValidationError::AssetListEmpty
                                | FileValidationError::AssetMapHasNoPackingList
                        )
                    })
                    .filter_map(|e| e.to_issue(spec_ed))
                {
                    report.add(issue);
                }
                for issue in self.uuid_form_issues(spec_ed, true) {
                    report.add(issue);
                }
            }
            DocumentKind::Pkl => {
                // The Packing List's own content: its namespace, assets
                // listed twice. Not whether the Asset Map lists it and its
                // assets.
                for issue in self
                    .validate_pkl_constraints()
                    .iter()
                    .filter(|e| {
                        matches!(
                            e,
                            FileValidationError::UnknownPklNamespace { .. }
                                | FileValidationError::DuplicatePklAssetId { .. }
                        )
                    })
                    .filter_map(|e| e.to_issue(spec_ed))
                {
                    report.add(issue);
                }
                for issue in self.pkl_namespace_issues(spec_ed) {
                    report.add(issue);
                }
                for issue in self.pkl_document_issues(spec_ed) {
                    report.add(issue);
                }
                for issue in self.asset_id_version_issues(spec_ed) {
                    report.add(issue);
                }
                for issue in self.uuid_form_issues(spec_ed, false) {
                    report.add(issue);
                }
            }
            DocumentKind::Cpl => {
                for issue in self.non_imf_cpl_issues(spec_ed) {
                    report.add(issue);
                }
                let registry = ConfigurableValidatorRegistry::new(selection.clone());
                for cpl in self.composition_playlists.values() {
                    for issue in validate_cpl_with_registry(cpl, &registry) {
                        if !issue.is(&imferno::PinNotApplied) {
                            report.add(issue);
                        }
                    }
                }
            }
            DocumentKind::Opl => {
                crate::opl::validate_package_opls(self, &mut report);
                // ST 2067-2 §4.3, as the package validation checks it
                // from the file.
                let id = self.output_profile_lists.values().next().map(|o| o.id);
                report.extend(not_utf8_issue(kind, key, xml, id, spec_ed));
            }
            DocumentKind::Scm => {
                let id = self.sidecar_composition_maps.values().next().map(|s| s.id);
                report.extend(not_utf8_issue(kind, key, xml, id, spec_ed));
                // Not whether its CPLs are in the package: there is none.
                let mut scm = ValidationReport::new(ValidationProfile::SMPTE);
                self.validate_scm_references(&mut scm);
                for issue in scm
                    .critical
                    .into_iter()
                    .chain(scm.errors)
                    .chain(scm.warnings)
                    .chain(scm.info)
                    .filter(|i| !i.is(&st2067_9::CplNotFound))
                {
                    report.add(issue);
                }
            }
            // Validated apart ([`timed_text_result`]).
            DocumentKind::VolIndex | DocumentKind::TimedText => {}
        }

        let report = self.enrich_locations(report);
        let mut report = as_the_caller_names_it(report, loaded, name);
        // The notices, about the document as the caller names it.
        document_edition_notices(
            kind,
            name,
            &edition,
            match kind {
                DocumentKind::Pkl => !self.packing_lists.is_empty(),
                DocumentKind::Cpl => !self.composition_playlists.is_empty(),
                _ => true,
            },
            &mut report,
        );
        let _ = Self::pin_notices(&selection, &mut report);
        st429_9_edition_notice(kind, &edition, &mut report);
        if let Some(issue) = mismatch {
            report.add(issue);
        }
        report.add(package_checks_not_run_notice(kind, name));
        let mut report = report.apply_rules(&options.rules);
        report.sort_findings();
        if options.aggregate_repeats {
            report.aggregate()
        } else {
            report
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_by_name_and_root_element() {
        for kind in DocumentKind::ALL {
            assert_eq!(DocumentKind::from_name(kind.name()), Some(kind));
            assert_eq!(kind.name().parse::<DocumentKind>(), Ok(kind));
            assert_eq!(
                DocumentKind::from_root_element(kind.root_element()),
                Some(kind)
            );
            assert_eq!(
                serde_json::to_value(kind).unwrap(),
                serde_json::json!(kind.name())
            );
        }
        assert_eq!(DocumentKind::from_name("CPL"), Some(DocumentKind::Cpl));
        assert!("dcp".parse::<DocumentKind>().is_err());
    }

    #[test]
    fn detects_each_root_element() {
        let cases = [
            (
                r#"<?xml version="1.0"?><AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"/>"#,
                Some(DocumentKind::AssetMap),
            ),
            (
                r#"<PackingList xmlns="http://www.smpte-ra.org/schemas/2067-2/2016/PKL"/>"#,
                Some(DocumentKind::Pkl),
            ),
            (
                r#"<cpl:CompositionPlaylist xmlns:cpl="http://www.smpte-ra.org/schemas/2067-3/2016"/>"#,
                Some(DocumentKind::Cpl),
            ),
            // A D-Cinema CPL is a CompositionPlaylist too: its own rules
            // say it is not an IMF one.
            (
                r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/429-7/2006/CPL"/>"#,
                Some(DocumentKind::Cpl),
            ),
            (
                r#"<VolumeIndex xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"/>"#,
                Some(DocumentKind::VolIndex),
            ),
            (
                r#"<!-- c --><OutputProfileList xmlns="http://www.smpte-ra.org/schemas/2067-100/2014"/>"#,
                Some(DocumentKind::Opl),
            ),
            (
                r#"<SidecarCompositionMap xmlns="http://www.smpte-ra.org/schemas/2067-9/2018"/>"#,
                Some(DocumentKind::Scm),
            ),
            ("<DCinemaSecurityMessage/>", None),
            ("not xml at all", None),
            ("", None),
        ];
        for (xml, kind) in cases {
            assert_eq!(detect_document(xml), kind, "{xml}");
        }
    }

    #[test]
    fn unknown_root_is_not_validated() {
        let r = validate_document("<Foo/>", &ValidationOptions::default());
        assert!(r.document.is_none());
        assert_eq!(r.validation.critical.len(), 1);
        assert!(r.validation.critical[0].is(&imferno::ParseError));
        assert!(r.validation.critical[0]
            .detail
            .as_deref()
            .unwrap()
            .contains("root element is Foo"));
        assert!(!r.validation.is_fully_validated);
    }

    /// A kind named that the root element is not: validated as that kind,
    /// with a finding that says what it is.
    #[test]
    fn forced_kind_that_does_not_match_is_validated_as_that_kind() {
        let pkl = r#"<PackingList xmlns="http://www.smpte-ra.org/schemas/2067-2/2016/PKL"/>"#;
        let r = validate_cpl(pkl, &ValidationOptions::default());
        assert_eq!(
            r.document,
            Some(ValidatedDocument {
                kind: DocumentKind::Cpl,
                name: "CPL.xml".into()
            })
        );
        let e = r
            .validation
            .errors
            .iter()
            .find(|i| i.is(&imferno::DocumentTypeMismatch))
            .unwrap();
        assert_eq!(
            e.message,
            "'CPL.xml' is a Packing List, not a Composition Playlist."
        );
        assert_eq!(
            e.detail.as_deref(),
            Some(
                "Its root element is PackingList; a Composition Playlist has \
                 CompositionPlaylist. It was validated as a Composition Playlist, as asked."
            )
        );
        // Read as a CPL, not as a Packing List.
        assert!(r.package.packing_lists.is_empty());
        assert!(codes(&r)
            .iter()
            .any(|c| c.ends_with("/NotImfCompositionPlaylist")));
        assert!(!r.validation.is_fully_validated);

        // Each kind, given the MERIDIAN CPL: what that kind's reader says.
        let cpl = sample(CPL);
        for kind in DocumentKind::ALL {
            if kind == DocumentKind::Cpl {
                continue;
            }
            let r = validate_document_named(None, &cpl, Some(kind), &ValidationOptions::default());
            let all = codes(&r);
            assert!(
                all.contains(&"IMFERNO:Package/DocumentTypeMismatch".to_string()),
                "{kind}: {all:?}"
            );
            // Besides the notices: what the reader of that kind says.
            assert!(
                all.iter().any(|c| !c.contains("/DocumentTypeMismatch")
                    && !c.contains("/EditionAssumed")
                    && !c.contains("/PackageChecksNotRun")),
                "{kind}: {all:?}"
            );
            assert!(r.package.composition_playlists.is_empty(), "{kind}");
        }
    }

    #[test]
    fn caller_names_are_kept_unless_the_loader_cannot_take_them() {
        assert_eq!(load_key(DocumentKind::Cpl, "CPL_abc.xml"), "CPL_abc.xml");
        assert_eq!(load_key(DocumentKind::Cpl, "my cpl.xml"), "my cpl.xml");
        assert_eq!(load_key(DocumentKind::Cpl, "cpl.XML"), "cpl.XML");
        assert_eq!(load_key(DocumentKind::Opl, "a&b <1>.txt"), "a&b <1>.txt");
        assert_eq!(load_key(DocumentKind::Cpl, "dir/cpl.xml"), "CPL.xml");
        assert_eq!(load_key(DocumentKind::Cpl, " cpl.xml"), "CPL.xml");
        assert_eq!(load_key(DocumentKind::Pkl, "ASSETMAP.xml"), "PKL.xml");
        assert_eq!(load_key(DocumentKind::Scm, "volindex.XML"), "SCM.xml");
        assert_eq!(load_key(DocumentKind::AssetMap, "am.xml"), "ASSETMAP.xml");
        assert_eq!(load_key(DocumentKind::VolIndex, "vi.xml"), "VOLINDEX.xml");
    }

    #[test]
    fn loader_asset_map_is_valid() {
        let id = crate::assetmap::ImfUuid::parse("urn:uuid:3c3f4b8e-8a0e-4d61-9a43-5e2f1c7b9d20")
            .unwrap();
        for xml in [
            loader_asset_map(Some((id, "CPL.xml", false))),
            loader_asset_map(Some((id, "PKL.xml", true))),
            loader_asset_map(Some((id, "a&b <1>.xml", false))),
        ] {
            let am = crate::assetmap::parse_assetmap(&xml).unwrap();
            assert!(crate::xsd::validate_assetmap_xml(&xml, &am.namespace).is_empty());
        }
    }

    fn sample(path: &str) -> String {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../test-data")
                .join(path),
        )
        .unwrap()
    }

    const CPL: &str = "MERIDIAN_161006/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml";

    fn codes(r: &ValidationResult) -> Vec<String> {
        r.validation
            .critical
            .iter()
            .chain(&r.validation.errors)
            .chain(&r.validation.warnings)
            .chain(&r.validation.info)
            .map(|i| i.code.to_string())
            .collect()
    }

    /// The typed functions and `validate_document` give the same result for
    /// a document of their kind; the package holds that document alone.
    #[test]
    fn typed_functions_match_validate_document() {
        type Typed = fn(&str, &ValidationOptions) -> ValidationResult;
        let cases: [(&str, DocumentKind, Typed); 6] = [
            (
                "MERIDIAN_161006/ASSETMAP.xml",
                DocumentKind::AssetMap,
                validate_assetmap,
            ),
            (
                "MERIDIAN_161006/PKL_f5e93462-aed2-44ad-a4ba-2adb65823e7c.xml",
                DocumentKind::Pkl,
                validate_pkl,
            ),
            (CPL, DocumentKind::Cpl, validate_cpl),
            (
                "MERIDIAN_161006/VOLINDEX.xml",
                DocumentKind::VolIndex,
                validate_volindex,
            ),
            (
                "MERIDIAN_161006/OPL_8cf83c32-4949-4f00-b081-01e12b18932f.xml",
                DocumentKind::Opl,
                validate_opl,
            ),
            (
                "SCM/SidecarIMP/SCM_a0000000-0000-4000-8000-000000000004.xml",
                DocumentKind::Scm,
                validate_scm,
            ),
        ];
        let options = ValidationOptions::default();
        for (path, kind, typed) in cases {
            let xml = sample(path);
            assert_eq!(detect_document(&xml), Some(kind), "{path}");
            let a = validate_document(&xml, &options);
            let b = typed(&xml, &options);
            assert_eq!(codes(&a), codes(&b), "{path}");
            assert_eq!(
                a.document,
                Some(ValidatedDocument {
                    kind,
                    name: kind.default_file_name().into()
                })
            );
            assert!(!a.validation.is_fully_validated, "{path}");
            assert!(
                a.validation
                    .info
                    .iter()
                    .any(|i| i.is(&imferno::PackageChecksNotRun)),
                "{path}: {:?}",
                codes(&a)
            );
            let pkg = &a.package;
            let counts = [
                pkg.packing_lists.len(),
                pkg.composition_playlists.len(),
                pkg.output_profile_lists.len(),
                pkg.sidecar_composition_maps.len(),
            ];
            let expected = match kind {
                DocumentKind::Pkl => [1, 0, 0, 0],
                DocumentKind::Cpl => [0, 1, 0, 0],
                DocumentKind::Opl => [0, 0, 1, 0],
                DocumentKind::Scm => [0, 0, 0, 1],
                DocumentKind::AssetMap | DocumentKind::VolIndex | DocumentKind::TimedText => {
                    [0, 0, 0, 0]
                }
            };
            assert_eq!(counts, expected, "{path}");
            // The loader's Asset Map is not shown: only an Asset Map
            // validated as such is in the package.
            assert_eq!(
                pkg.asset_map.asset_list.assets.is_empty(),
                kind != DocumentKind::AssetMap,
                "{path}"
            );
        }
    }

    /// A CPL validated alone gets the CPL findings the package validation
    /// gives it.
    #[test]
    fn a_cpl_alone_has_its_package_findings() {
        let alone = validate_cpl(&sample(CPL), &ValidationOptions::default());
        let files = super::super::read_dir(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../test-data/MERIDIAN_161006"),
        )
        .unwrap();
        let options = ValidationOptions {
            skip_disk_checks: true,
            ..Default::default()
        };
        let package = super::super::validate_package(files, &options);
        let cpl_codes = |v: &ValidationReport| -> Vec<String> {
            let mut c: Vec<String> = v
                .critical
                .iter()
                .chain(&v.errors)
                .chain(&v.warnings)
                .filter(|i| i.location.cpl_id.is_some())
                .map(|i| i.code.to_string())
                .collect();
            c.sort();
            c
        };
        assert!(!cpl_codes(&alone.validation).is_empty());
        assert_eq!(cpl_codes(&alone.validation), cpl_codes(&package.validation));
    }

    /// The notice clears is_fully_validated also when it is switched off.
    #[test]
    fn notice_switched_off_still_not_fully_validated() {
        let mut options = ValidationOptions::default();
        options.rules.set(
            &imferno::PackageChecksNotRun,
            crate::diagnostics::RuleSeverity::Off,
        );
        let r = validate_document(&sample("MERIDIAN_161006/VOLINDEX.xml"), &options);
        assert!(!codes(&r).iter().any(|c| c.contains("PackageChecksNotRun")));
        assert!(!r.validation.is_fully_validated);
    }

    /// `xml` without its first `<Id>` element: a document whose Id cannot
    /// be read.
    fn without_id(xml: &str) -> String {
        let start = xml.find("<Id>").unwrap();
        let end = start + xml[start..].find("</Id>").unwrap() + "</Id>".len();
        format!("{}{}", &xml[..start], &xml[end..])
    }

    /// Every text of the findings and the package of a result, as JSON.
    fn texts(r: &ValidationResult) -> Vec<String> {
        r.validation
            .critical
            .iter()
            .chain(&r.validation.errors)
            .chain(&r.validation.warnings)
            .chain(&r.validation.info)
            .map(|i| serde_json::to_string(i).unwrap())
            .chain([serde_json::to_string(&r.package).unwrap()])
            .collect()
    }

    /// The documents a test names, each with findings that name the file
    /// in their message: (kind, its text).
    fn named_documents() -> Vec<(DocumentKind, String)> {
        vec![
            // A second root element: not well-formed.
            (
                DocumentKind::AssetMap,
                format!("{}<Second/>", sample("MERIDIAN_161006/ASSETMAP.xml")),
            ),
            (
                DocumentKind::Pkl,
                without_id(&sample(
                    "MERIDIAN_161006/PKL_f5e93462-aed2-44ad-a4ba-2adb65823e7c.xml",
                )),
            ),
            (DocumentKind::Cpl, without_id(&sample(CPL))),
            (
                DocumentKind::VolIndex,
                r#"<?xml version="1.0"?><VolumeIndex xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"><Index>x</Index></VolumeIndex>"#.to_string(),
            ),
            (
                DocumentKind::Opl,
                without_id(&sample(
                    "MERIDIAN_161006/OPL_8cf83c32-4949-4f00-b081-01e12b18932f.xml",
                )),
            ),
            (
                DocumentKind::Scm,
                without_id(&sample(
                    "SCM/SidecarIMP/SCM_a0000000-0000-4000-8000-000000000004.xml",
                )),
            ),
        ]
    }

    /// The caller's file name names the document in the findings, in their
    /// location, message, detail and context, for every kind: also when it
    /// is not a name the document could be read under.
    #[test]
    fn findings_name_the_callers_file() {
        let options = ValidationOptions::default();
        for (kind, xml) in named_documents() {
            for name in [
                format!("my {} file.XML", kind.name()),
                "ASSETMAP.xml".to_string(),
                "dir/doc.xml".to_string(),
            ] {
                let r = validate_document_named(Some(&name), &xml, Some(kind), &options);
                let issues: Vec<&ValidationIssue> = r
                    .validation
                    .critical
                    .iter()
                    .chain(&r.validation.errors)
                    .chain(&r.validation.warnings)
                    .chain(&r.validation.info)
                    .collect();
                let files: Vec<_> = issues
                    .iter()
                    .filter_map(|i| i.location.file.as_deref())
                    .collect();
                assert!(!files.is_empty(), "{kind} {name}");
                assert!(
                    files.iter().all(|f| *f == std::path::Path::new(&name)),
                    "{kind} {name}: {files:?}"
                );
                // Besides the notice, a finding names the file in its message.
                assert!(
                    issues.iter().any(|i| {
                        !i.is(&imferno::PackageChecksNotRun) && i.message.contains(&name)
                    }),
                    "{kind} {name}: {:#?}",
                    issues.iter().map(|i| &i.message).collect::<Vec<_>>()
                );
                // No text names the file it was read under instead.
                let read_under = load_key(kind, &name);
                if read_under != name {
                    for text in texts(&r) {
                        assert!(
                            !text.contains(&read_under),
                            "{kind} {name}: {read_under} in {text}"
                        );
                    }
                }
                assert_eq!(r.document.as_ref().unwrap().name, name);
            }
        }
    }

    /// A document whose own Id cannot be read is read under an Id of the
    /// loader's: the result does not show it.
    #[test]
    fn the_loader_id_is_not_shown() {
        for (kind, xml) in named_documents() {
            let r = validate_document_named(None, &xml, Some(kind), &ValidationOptions::default());
            for text in texts(&r) {
                assert!(!text.contains(LOADER_ID), "{kind}: {text}");
            }
            let json = crate::js_keys::to_js_json(&r).unwrap().to_string();
            assert!(!json.contains(LOADER_ID), "{kind}: {json}");
        }
        // The CPL alone, with its first Id removed, as the CLI shows it.
        let r = validate_cpl(&without_id(&sample(CPL)), &ValidationOptions::default());
        let json = serde_json::to_string(&r).unwrap();
        assert!(!json.contains(LOADER_ID), "{json}");
        assert!(codes(&r).iter().any(|c| c.ends_with("/CplUnparseable")));
        assert!(r.package.asset_paths.is_empty());
    }

    /// ST 2067-2 §4.3: an OPL or SCM alone declared in another encoding is
    /// reported, as the package validation reports it from the file.
    #[test]
    fn an_opl_or_scm_not_declared_utf8_is_reported() {
        for (kind, path) in [
            (
                DocumentKind::Opl,
                "MERIDIAN_161006/OPL_8cf83c32-4949-4f00-b081-01e12b18932f.xml",
            ),
            (
                DocumentKind::Scm,
                "SCM/SidecarIMP/SCM_a0000000-0000-4000-8000-000000000004.xml",
            ),
        ] {
            let xml = sample(path);
            let body = xml
                .strip_prefix(r#"<?xml version="1.0" encoding="UTF-8"?>"#)
                .unwrap_or(&xml);
            let latin = format!("<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>{body}");
            let r = validate_document_named(Some("doc.xml"), &latin, None, &Default::default());
            let issue = r
                .validation
                .errors
                .iter()
                .find(|i| i.is(&crate::catalogue::st2067_2::XmlDocumentNotUtf8))
                .unwrap_or_else(|| panic!("{kind}: {:?}", codes(&r)));
            assert_eq!(
                issue.message,
                format!("The {} 'doc.xml' is not encoded in UTF-8.", kind.title())
            );
            assert!(issue
                .detail
                .as_deref()
                .unwrap()
                .ends_with("its XML declaration names the encoding 'ISO-8859-1'"));
            assert_eq!(issue.location.line, Some(1));
            // Declared UTF-8 (or not declared): nothing.
            let r = validate_document_named(Some("doc.xml"), &xml, None, &Default::default());
            assert!(!codes(&r).iter().any(|c| c.ends_with("/XmlDocumentNotUtf8")));
        }
    }

    /// The edition notices of a document alone are worded for it: no
    /// package that "has no Packing List", no file sizes and hashes.
    #[test]
    fn edition_notices_are_worded_for_the_document() {
        let all = |r: &ValidationResult| -> Vec<ValidationIssue> {
            r.validation
                .critical
                .iter()
                .chain(&r.validation.errors)
                .chain(&r.validation.warnings)
                .chain(&r.validation.info)
                .cloned()
                .collect()
        };
        let assumed = validate_assetmap(
            &sample("MERIDIAN_161006/ASSETMAP.xml"),
            &ValidationOptions::default(),
        );
        let notice = all(&assumed)
            .into_iter()
            .find(|i| i.is(&imferno::EditionAssumed))
            .unwrap();
        assert_eq!(
            notice.message,
            "Could not tell which ST 2067-2 edition the package of this Asset Map follows, so \
             it was checked against ST 2067-2:2020."
        );
        assert!(!notice.detail.unwrap().contains("has no Packing List"));

        let pinned = ValidationOptions {
            core_spec: Some(crate::validation::CoreSpecTarget::St2067_2_2013),
            ..Default::default()
        };
        for (kind, path) in [
            (DocumentKind::AssetMap, "MERIDIAN_161006/ASSETMAP.xml"),
            (DocumentKind::VolIndex, "MERIDIAN_161006/VOLINDEX.xml"),
            (
                DocumentKind::Pkl,
                "MERIDIAN_161006/PKL_f5e93462-aed2-44ad-a4ba-2adb65823e7c.xml",
            ),
            (DocumentKind::Cpl, CPL),
        ] {
            let r = validate_document_named(None, &sample(path), Some(kind), &pinned);
            let issues = all(&r);
            let delivery: Vec<_> = issues
                .iter()
                .filter(|i| i.is(&imferno::DeliveryNotChecked))
                .collect();
            match kind {
                DocumentKind::AssetMap | DocumentKind::VolIndex => {
                    assert_eq!(delivery.len(), 1, "{kind}");
                    let d = delivery[0];
                    assert!(
                        d.message.starts_with(&format!(
                            "Skipped the delivery checks of the {} '{}'",
                            kind.title(),
                            kind.default_file_name()
                        )),
                        "{}",
                        d.message
                    );
                    assert!(!d.detail.as_deref().unwrap().contains("hashes"));
                }
                _ => assert!(delivery.is_empty(), "{kind}"),
            }
            for i in &issues {
                let text = format!("{} {}", i.message, i.detail.as_deref().unwrap_or(""));
                assert!(
                    kind == DocumentKind::Pkl || !text.contains("(it has no Packing List)"),
                    "{kind}: {text}"
                );
            }
        }
    }
}
