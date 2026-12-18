//! IMF validation finding model and report types.
//!
//! Cross-cutting types used by all spec modules to return findings.

use crate::assetmap::ImfUuid;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::PathBuf;

/// Severity level of validation issues
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    /// Informational - Best practice suggestions
    Info,
    /// Warning - Should fix but not critical
    Warning,
    /// Error - Must fix for compliance
    Error,
    /// Critical - Prevents package from being usable
    Critical,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Severity::Info => write!(f, "INFO"),
            Severity::Warning => write!(f, "WARNING"),
            Severity::Error => write!(f, "ERROR"),
            Severity::Critical => write!(f, "CRITICAL"),
        }
    }
}

/// Category of validation issue
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    /// XML structure and syntax issues
    Structure,
    /// SMPTE schema compliance
    Schema,
    /// UUID and reference resolution
    Reference,
    /// Asset file availability and integrity
    Asset,
    /// Timing, frame rate, and duration issues
    Timing,
    /// Codec-level encoding issues (J2K profiles, JPEG-XS, AAC params,
    /// PCM bit depth, etc.). For *container*-level concerns (MXF
    /// wrapping, partition layout) use `Container`.
    Encoding,
    /// MXF / wrapping container constraints — distinct from `Encoding`
    /// which covers the codec carried inside the container.
    Container,
    /// Audio configuration issues
    Audio,
    /// Video configuration issues
    Video,
    /// Subtitle and caption issues
    Subtitle,
    /// Data essence (ISXD, dynamic metadata sidecars, ancillary data
    /// tracks). NOT for *metadata about* essence — that's `Metadata`.
    Data,
    /// Metadata and labeling issues
    Metadata,
    /// Security and DRM issues
    Security,
    /// Studio-specific requirements
    StudioSpecific(String),
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Category::Structure => write!(f, "Structure"),
            Category::Schema => write!(f, "Schema"),
            Category::Reference => write!(f, "Reference"),
            Category::Asset => write!(f, "Asset"),
            Category::Timing => write!(f, "Timing"),
            Category::Encoding => write!(f, "Encoding"),
            Category::Container => write!(f, "Container"),
            Category::Audio => write!(f, "Audio"),
            Category::Video => write!(f, "Video"),
            Category::Subtitle => write!(f, "Subtitle"),
            Category::Data => write!(f, "Data"),
            Category::Metadata => write!(f, "Metadata"),
            Category::Security => write!(f, "Security"),
            Category::StudioSpecific(studio) => write!(f, "{} Specific", studio),
        }
    }
}

/// Which authority produced a validation finding.
///
/// Encodes the "prose vs XSD" provenance distinction that SMPTE ST 2067-3
/// §5.1 calls out ("the prose document takes precedence on conflict"),
/// so callers can filter, group, or apply per-source severity overrides
/// without inspecting the code string.
///
/// Derived from the rule's spec ([`Spec::source`]): `XSD` rules are
/// `XsdLayer`, `IMFERNO` rules `EngineInternal`, SMPTE specs `ProseRule`;
/// except that a rule of category [`Category::Schema`] (the named schema
/// rules of a SMPTE spec, reported by the XSD validator) is `XsdLayer`.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IssueSource {
    /// Came from the runtime XSD validator (uppsala). Schema-layer:
    /// the structural subset of the spec that the XSD DSL can express.
    XsdLayer,
    /// Came from a hand-rolled prose-cited rule. Semantic/cross-field/
    /// value-set checks that XSD can't express; the rule's code
    /// typically cites a SMPTE prose section (e.g. `ST2067-2:2020:6.4.2`).
    ProseRule,
    /// Came from imferno engine internals — parse failures, package
    /// structure checks, manifest issues — not directly traceable to
    /// a single SMPTE spec section.
    EngineInternal,
}

impl fmt::Display for IssueSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IssueSource::XsdLayer => write!(f, "XSD"),
            IssueSource::ProseRule => write!(f, "Prose"),
            IssueSource::EngineInternal => write!(f, "Engine"),
        }
    }
}

/// Where a finding is, as precisely as imferno knows.
///
/// - `file`: the file in the package (relative to the package root once
///   the package has been validated): the CPL, Packing List, Asset Map,
///   Volume Index, OPL, SCM or MXF Track File the finding is about.
/// - `line` and `column` (1-based): the start tag of the element in an XML
///   file, filled in from `path` after validation.
/// - `path`: the element path in an XML file, by local names, with `[n]`
///   (1-based) for the n-th of several siblings of one name, e.g.
///   `CompositionPlaylist/LocaleList/Locale[1]/RegionList/Region[1]`. A rule
///   may also name an element by its Id (`EssenceDescriptor[Id=urn:uuid:…]`)
///   or anywhere in the file (`//Resource[Id=…]`, see
///   [`xml_where`]); after validation such a path is rewritten by position.
///   In an MXF file, `path` is the header metadata set the finding is
///   about, by its class: `Class`, `Class[n]` (the n-th, from 1) or
///   `Class[InstanceID=urn:uuid:…]`.
/// - `offset`: the byte offset in an MXF file of what the finding is
///   about: the key of the header metadata set, partition pack, index
///   table segment, essence item or Random Index Pack.
/// - `cpl_id`, `segment` (0-based), `sequence_id`, `resource_id`: the place
///   in a composition; `resource_id` is either the 0-based index of the
///   Resource in its Sequence or the Resource's Id.
///
/// [`Location::where_text`] says all of it in one line for a person.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Location {
    /// File path if applicable
    pub file: Option<PathBuf>,
    /// CPL UUID if applicable
    pub cpl_id: Option<ImfUuid>,
    /// CPL filename if applicable
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpl_filename: Option<String>,
    /// CPL content title if applicable
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpl_title: Option<String>,
    /// Segment index (0-based)
    pub segment: Option<usize>,
    /// Segment Id (`urn:uuid:…`) if applicable
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment_id: Option<String>,
    /// Sequence UUID if applicable
    pub sequence_id: Option<String>,
    /// Resource UUID if applicable
    pub resource_id: Option<String>,
    /// Timecode if applicable
    pub timecode: Option<String>,
    /// Line (1-based) of the element in the XML file
    pub line: Option<usize>,
    /// Column (1-based, in bytes) of the element's start tag in the XML file
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
    /// Byte offset in an MXF file of what the finding is about
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    /// Element path in the XML file (see [`Location`])
    pub path: Option<String>,
}

impl Location {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_file(mut self, file: PathBuf) -> Self {
        self.file = Some(file);
        self
    }

    pub fn with_cpl(mut self, cpl_id: ImfUuid) -> Self {
        self.cpl_id = Some(cpl_id);
        self
    }

    pub fn with_cpl_filename(mut self, filename: impl Into<String>) -> Self {
        self.cpl_filename = Some(filename.into());
        self
    }

    pub fn with_cpl_title(mut self, title: impl Into<String>) -> Self {
        self.cpl_title = Some(title.into());
        self
    }

    pub fn with_segment(mut self, segment: usize) -> Self {
        self.segment = Some(segment);
        self
    }

    pub fn with_segment_id(mut self, segment_id: impl Into<String>) -> Self {
        self.segment_id = Some(segment_id.into());
        self
    }

    pub fn with_resource(mut self, resource: usize) -> Self {
        self.resource_id = Some(resource.to_string());
        self
    }

    /// The Resource by its Id (`urn:uuid:…`), when its position is not at
    /// hand: the element is found by that Id after validation.
    pub fn with_resource_id(mut self, id: impl Into<String>) -> Self {
        self.resource_id = Some(id.into());
        self
    }

    pub fn with_sequence(mut self, sequence_id: String) -> Self {
        self.sequence_id = Some(sequence_id);
        self
    }

    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// An element of a CPL: the CPL's Id and the element path (see
    /// [`Location`]) under `CompositionPlaylist/`, which may be left out:
    /// `cpl_element(id, "LocaleList/Locale[2]")`. The file, line and column
    /// are filled in after validation.
    pub fn cpl_element(cpl_id: ImfUuid, path: impl Into<String>) -> Self {
        let path = path.into();
        let path = if path == "CompositionPlaylist"
            || path.starts_with("CompositionPlaylist/")
            || path.starts_with("//")
        {
            path
        } else {
            format!("CompositionPlaylist/{path}")
        };
        Self::new().with_cpl(cpl_id).with_path(path)
    }

    /// An element of an XML file of the package, by its element path.
    pub fn xml_element(file: impl Into<PathBuf>, path: impl Into<String>) -> Self {
        Self::new().with_file(file.into()).with_path(path)
    }

    /// A byte offset in a file (MXF).
    pub fn at_offset(file: impl Into<PathBuf>, offset: u64) -> Self {
        let mut loc = Self::new().with_file(file.into());
        loc.offset = Some(offset);
        loc
    }

    /// A header metadata set of an MXF file, by its class (the RegXML
    /// element name, `CDCIDescriptor`), `Class[n]` for the n-th (from 1) of
    /// that class in the Preface tree, or `Class[InstanceID=urn:uuid:…]`.
    /// The byte offset of the set's key is filled in after the checks of
    /// the file (the start of the header metadata when the set is not
    /// found).
    pub fn mxf_set(file: impl Into<PathBuf>, set: impl Into<String>) -> Self {
        Self::new().with_file(file.into()).with_path(set)
    }

    /// Byte offset `offset` in the file (MXF).
    pub fn with_offset(mut self, offset: u64) -> Self {
        self.offset = Some(offset);
        self
    }

    pub fn with_line(mut self, line: usize, column: Option<usize>) -> Self {
        self.line = Some(line);
        self.column = column;
        self
    }

    /// One line saying where, for a person: the file with its line and
    /// column (`CPL_x.xml:41:7`) or byte offset (`video.mxf @ byte 4096`),
    /// then the element path, or else the place in the composition
    /// (`Segment 2 › Sequence 1a2b3c4d › Resource 3`). `None` when nothing
    /// is known.
    pub fn where_text(&self) -> Option<String> {
        let mut parts = Vec::new();
        let file = self
            .file
            .as_ref()
            .map(|f| f.display().to_string())
            .or_else(|| self.cpl_filename.clone())
            .or_else(|| self.cpl_id.map(|id| format!("CPL {id}")));
        if let Some(mut f) = file {
            if let Some(line) = self.line {
                f.push_str(&format!(":{line}"));
                if let Some(col) = self.column {
                    f.push_str(&format!(":{col}"));
                }
            } else if let Some(off) = self.offset {
                f.push_str(&format!(" @ byte {off}"));
            }
            parts.push(f);
        }
        if let Some(path) = &self.path {
            parts.push(path.clone());
        } else {
            let mut place = Vec::new();
            if let Some(s) = self.segment {
                place.push(format!("Segment {}", s + 1));
            }
            if let Some(seq) = &self.sequence_id {
                let id = seq.trim_start_matches("urn:uuid:");
                place.push(format!("Sequence {}", &id[..8.min(id.len())]));
            }
            if let Some(r) = &self.resource_id {
                match r.parse::<usize>() {
                    Ok(i) => place.push(format!("Resource {}", i + 1)),
                    Err(_) => place.push(format!("Resource {r}")),
                }
            }
            if !place.is_empty() {
                parts.push(place.join(" › "));
            }
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = Vec::new();

        if let Some(ref file) = self.file {
            parts.push(format!("{}", file.display()));
        }
        if let Some(ref cpl_id) = self.cpl_id {
            let s = cpl_id.to_string();
            parts.push(format!("CPL:{}", &s[..8.min(s.len())]));
        }
        if let Some(segment) = self.segment {
            parts.push(format!("Segment:{}", segment + 1));
        }
        if let Some(ref sequence_id) = self.sequence_id {
            parts.push(format!("Seq:{}", &sequence_id[..8.min(sequence_id.len())]));
        }
        if let Some(line) = self.line {
            parts.push(format!("Line:{}", line));
        }
        if let Some(offset) = self.offset {
            parts.push(format!("Offset:{}", offset));
        }
        if let Some(ref path) = self.path {
            parts.push(path.to_string());
        }

        write!(f, "{}", parts.join(", "))
    }
}

/// A single validation finding.
///
/// Created only through [`ValidationIssue::from_rule`]: severity, category,
/// clause and display code all come from the rule table row of the edition
/// that was applied.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationIssue {
    /// Severity level (the table default, possibly remapped by a rules config).
    pub severity: Severity,
    /// Category of issue
    pub category: Category,
    /// Authority that emitted this issue (XSD layer, prose rule, engine
    /// internal), derived from the rule's spec.
    pub source: IssueSource,
    /// Stable, edition-free rule id (`ST2067-3/SegmentDuration`).
    pub rule: RuleId,
    /// Spec the rule belongs to.
    pub spec: Spec,
    /// Edition of the spec that was applied (`"2016"`; empty for
    /// single-edition pseudo-specs).
    pub edition: String,
    /// Clause of that edition the rule comes from (empty for pseudo-specs
    /// without clauses).
    pub clause: String,
    /// Normative strength of the rule in that edition.
    pub strength: Strength,
    /// Location where issue was found
    pub location: Location,
    /// Display code: `SPEC:EDITION:CLAUSE/Name`, with the edition actually
    /// applied (e.g. `ST2067-3:2016:7.2/SegmentDuration`).
    pub code: String,
    /// What is wrong, in one short plain sentence for a person to read.
    pub message: String,
    /// What to do about it.
    pub suggestion: Option<String>,
    /// Technical detail behind the message: the values, identifiers, URIs,
    /// file paths and clause text a person needs to locate or verify the
    /// finding. Shown after the message and the suggestion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Additional context
    pub context: BTreeMap<String, String>,
    /// Other `Location`s when this issue represents an aggregation of
    /// multiple identical-code occurrences (see
    /// [`ValidationReport::aggregate`]). Empty for fresh, un-aggregated
    /// issues. Skipped during serialisation when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_instances: Vec<Location>,
}

impl ValidationIssue {
    /// Report `rule` against `edition`, the edition of the rule's spec that
    /// was actually applied. Severity, category, clause, strength and the
    /// display code are read from the rule's table row for that edition.
    ///
    /// Reporting a rule for an edition whose row says the edition does not
    /// contain it is a bug: it panics in debug builds; release builds drop
    /// the finding and report `IMFERNO:Engine/RuleNotInEdition` instead.
    pub fn from_rule<E: Edition>(
        rule: &'static Rule<E>,
        edition: E,
        message: impl Into<String>,
    ) -> Self {
        let message = message.into();
        let Some((entry, clause)) = rule.entry(edition).and_then(|e| e.clause.map(|c| (e, c)))
        else {
            debug_assert!(
                false,
                "{} reported for {} {}, whose table row says the edition does not contain it",
                rule.id(),
                E::SPEC,
                edition.label()
            );
            return Self::from_rule(
                &crate::catalogue::imferno::RuleNotInEdition,
                crate::catalogue::imferno::ImfernoEdition::Current,
                "imferno dropped a finding because of an internal error.",
            )
            .with_detail(format!(
                "{} was reported for {} {}, which does not contain it (dropped finding: {})",
                rule.id(),
                E::SPEC,
                edition.label(),
                message
            ));
        };
        #[cfg(test)]
        lint_message(rule.name, &message);
        Self {
            severity: entry.default_severity,
            category: rule.category.clone(),
            // The named schema rules belong to a SMPTE spec but come from
            // the XSD validator.
            source: if rule.category == Category::Schema {
                IssueSource::XsdLayer
            } else {
                E::SPEC.source()
            },
            rule: rule.id(),
            spec: E::SPEC,
            edition: edition.label().to_string(),
            clause: clause.to_string(),
            strength: entry.strength,
            location: Location::new(),
            code: rule::display_code(E::SPEC, edition.label(), clause, rule.name),
            message,
            suggestion: None,
            detail: None,
            context: BTreeMap::new(),
            additional_instances: Vec::new(),
        }
    }

    /// Report `rule` with a notice written as prose: its first sentence is
    /// the message, the sentences from the first one starting `If you know
    /// the edition` or `Pin ` are the suggestion, and the other sentences
    /// are the detail.
    pub fn from_notice<E: Edition>(rule: &'static Rule<E>, edition: E, text: &str) -> Self {
        let (message, rest) = match first_sentence_end(text) {
            Some(i) => (text[..=i].to_string(), text[i + 1..].trim()),
            None => (text.to_string(), ""),
        };
        // The suggestion: from the first sentence that tells what to do.
        let starts_sentence = |i: usize| i == 0 || rest[..i].ends_with(". ");
        let suggestion_at = ["If you know the edition", "Pin "]
            .iter()
            .filter_map(|m| {
                rest.match_indices(m)
                    .map(|(i, _)| i)
                    .find(|&i| starts_sentence(i))
            })
            .min();
        let (detail, suggestion) = match suggestion_at {
            Some(i) => (rest[..i].trim(), Some(rest[i..].trim())),
            None => (rest, None),
        };
        let mut issue = Self::from_rule(rule, edition, message);
        if !detail.is_empty() {
            issue.detail = Some(detail.to_string());
        }
        if let Some(s) = suggestion {
            issue.suggestion = Some(s.to_string());
        }
        issue
    }

    /// Every human-readable text of the finding in one string: the message,
    /// the suggestion and the detail, each on its own line. Useful to search
    /// a finding for a value without knowing which field carries it.
    pub fn full_text(&self) -> String {
        let mut out = self.message.clone();
        for part in [&self.suggestion, &self.detail].into_iter().flatten() {
            out.push('\n');
            out.push_str(part);
        }
        out
    }

    /// The same finding reported in another edition (a label of its spec):
    /// that edition's clause, code, strength and default severity from the
    /// rule table. `None` when the rule has no row for `edition`.
    pub(crate) fn in_other_edition(&self, edition: &str) -> Option<Self> {
        let rule = crate::catalogue::find(&self.rule.0)?;
        let row = rule
            .edition_rows()
            .into_iter()
            .find(|r| r.edition == edition)?;
        let clause = row.clause?;
        let mut out = self.clone();
        out.code = rule::display_code(self.spec, edition, &clause, rule.name());
        out.edition = edition.to_string();
        out.clause = clause;
        out.strength = row.strength;
        out.severity = row.default_severity;
        Some(out)
    }

    /// The rule's name (the part of [`Self::rule`] after the spec).
    pub fn rule_name(&self) -> &str {
        self.rule
            .0
            .split_once('/')
            .map(|(_, n)| n)
            .unwrap_or(&self.rule.0)
    }

    /// Whether this finding reports `rule` (any edition).
    pub fn is<E: Edition>(&self, rule: &Rule<E>) -> bool {
        self.spec == E::SPEC && self.rule_name() == rule.name
    }

    /// Number of occurrences this issue represents. `1` for a fresh
    /// issue, `1 + additional_instances.len()` after aggregation.
    pub fn instance_count(&self) -> usize {
        1 + self.additional_instances.len()
    }

    pub fn with_location(mut self, location: Location) -> Self {
        self.location = location;
        self
    }

    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }

    /// Attach the technical detail behind the message (see [`Self::detail`]).
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Set the location's file: the full name a message may shorten (see
    /// [`short_name`]).
    pub fn with_file(mut self, file: impl Into<PathBuf>) -> Self {
        self.location.file = Some(file.into());
        self
    }

    /// Set the location's element path (see [`Location`]); the line and
    /// column are filled in after validation.
    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.location.path = Some(path.into());
        self
    }

    pub fn with_context(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.context.insert(key.into(), value.into());
        self
    }
}

impl fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {} ({}): {}",
            self.severity, self.category, self.code, self.message
        )?;

        if !self.location.to_string().is_empty() {
            write!(f, "\n  Location: {}", self.location)?;
        }

        if let Some(ref suggestion) = self.suggestion {
            write!(f, "\n  Suggestion: {}", suggestion)?;
        }

        if let Some(ref detail) = self.detail {
            write!(f, "\n  Detail: {}", detail)?;
        }

        let count = self.instance_count();
        if count > 1 {
            write!(f, "\n  Occurrences: {}", count)?;
        }

        Ok(())
    }
}

/// `name` for a message: names longer than 60 characters keep their start
/// and end around an ellipsis (the full name belongs in the detail or the
/// location).
pub fn short_name(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= 60 {
        return name.to_string();
    }
    let head: String = chars[..28].iter().collect();
    let tail: String = chars[chars.len() - 28..].iter().collect();
    format!("{head}…{tail}")
}

/// The byte index of the full stop that ends the first sentence of `text`:
/// the first `". "` that is not part of an abbreviation (`e.g.`, `i.e.`,
/// `cf.`, `vs.`), of leading numbering (`§6.1. `, `2. `) or followed by a
/// lower-case word. `None` when `text` is one sentence.
pub(crate) fn first_sentence_end(text: &str) -> Option<usize> {
    const ABBREVIATIONS: [&str; 4] = ["e.g", "i.e", "cf", "vs"];
    for (i, _) in text.match_indices(". ") {
        let word = text[..i]
            .rsplit(|c: char| c.is_whitespace() || c == '(')
            .next()
            .unwrap_or("");
        if ABBREVIATIONS.iter().any(|a| word.eq_ignore_ascii_case(a)) {
            continue;
        }
        let numbering = word.len() == i
            && word
                .trim_start_matches('§')
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.')
            && word.chars().any(|c| c.is_ascii_digit());
        if numbering {
            continue;
        }
        if text[i + 2..].starts_with(|c: char| c.is_lowercase()) {
            continue;
        }
        return Some(i);
    }
    None
}

/// The longest message a finding should have: one short sentence.
pub const MESSAGE_MAX_CHARS: usize = 140;

/// Problems with a finding's message: technical parts that belong in its
/// detail (`{namespace}Type` names, URIs) or a message too long to be one
/// short sentence. Empty when the message is fine.
pub fn message_problems(message: &str) -> Vec<String> {
    let mut problems = Vec::new();
    if message.contains("{http") || message.contains("{urn") {
        problems.push("has a {namespace}Type name".to_string());
    }
    if message.contains("http://") || message.contains("https://") {
        problems.push("has a URI".to_string());
    }
    let len = message.chars().count();
    if len > MESSAGE_MAX_CHARS {
        problems.push(format!("is {len} characters (limit {MESSAGE_MAX_CHARS})"));
    }
    problems
}

/// In tests, every finding the code reports must have a short, plain
/// message (see [`message_problems`]).
#[cfg(test)]
fn lint_message(rule: &str, message: &str) {
    let problems = message_problems(message);
    assert!(
        problems.is_empty(),
        "message of {rule} {}: {message}",
        problems.join(", ")
    );
}

/// Whether `issue` says part of the input was not validated (a rule of
/// [`crate::catalogue::imferno::NOT_VALIDATED`]).
pub(crate) fn marks_not_validated(issue: &ValidationIssue) -> bool {
    static IDS: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        crate::catalogue::imferno::NOT_VALIDATED
            .iter()
            .map(|r| format!("{}/{}", r.spec().id(), r.name()))
            .collect()
    });
    IDS.contains(&issue.rule.0)
}

/// Comprehensive validation report
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ValidationReport {
    /// Critical issues that prevent usage
    pub critical: Vec<ValidationIssue>,
    /// Errors that must be fixed for compliance
    pub errors: Vec<ValidationIssue>,
    /// Warnings that should be addressed
    pub warnings: Vec<ValidationIssue>,
    /// Informational issues
    pub info: Vec<ValidationIssue>,
    /// Issues that were suppressed by a `RuleSeverity::Off` override.
    /// They do not count toward `is_playable` or `is_compliant`, nor toward
    /// the error count and summary; they exist so operators can debug their
    /// `RulesConfig` (`--show-suppressed`) without re-running validation.
    /// Each names the rule key that matched in its context, under
    /// `suppressed_by` (`suppressedBy` in the JavaScript packages).
    ///
    /// Skipped during serialisation when empty so reports without
    /// suppressed rules keep the previous on-wire shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suppressed: Vec<ValidationIssue>,
    /// Whether the package is playable despite issues
    pub is_playable: bool,
    /// Whether the package is compliant with base SMPTE standards
    pub is_compliant: bool,
    /// Whether everything in the package was validated. False when a
    /// finding says part of it was not (e.g.
    /// `IMFERNO:Cpl/ExtensionSequenceNotValidated` for S-ADM audio): then
    /// `is_compliant` only covers what was checked. A rule override that
    /// switches such a finding `off` moves it to `suppressed` but keeps
    /// this false.
    pub is_fully_validated: bool,
    /// Validation profile used
    pub profile: ValidationProfile,
    /// Timestamp of validation
    pub timestamp: String,
}

impl ValidationReport {
    pub fn new(profile: ValidationProfile) -> Self {
        Self {
            critical: Vec::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
            info: Vec::new(),
            suppressed: Vec::new(),
            is_playable: true,
            is_compliant: true,
            is_fully_validated: true,
            profile,
            timestamp: rfc3339_utc(jiff::Timestamp::now()),
        }
    }

    pub fn add(&mut self, issue: ValidationIssue) {
        if marks_not_validated(&issue) {
            self.is_fully_validated = false;
        }
        match issue.severity {
            Severity::Critical => {
                self.critical.push(issue);
                self.is_playable = false;
                self.is_compliant = false;
            }
            Severity::Error => {
                self.errors.push(issue);
                self.is_compliant = false;
            }
            Severity::Warning => self.warnings.push(issue),
            Severity::Info => self.info.push(issue),
        }
    }

    /// Put the findings of each severity bucket, and the suppressed ones,
    /// in report order, so the same package always gives the same report
    /// and a person reads it file by file, top to bottom:
    ///
    /// 0. `ST2067-2/ApplicationCplMismatch` first: a CPL whose format is not
    ///    the one its Application expects is the likely cause of findings
    ///    that follow from the format, so it leads its severity;
    /// 1. the file ([`Location::file`]): findings about the package as a
    ///    whole (no file) first, then by path;
    /// 2. the place in that file: line and column of the element in an
    ///    XML file, then the byte offset in an MXF file (a finding without
    ///    one, about the file as a whole, comes first);
    /// 3. the element path, then the place in the composition (CPL Id,
    ///    segment, sequence, resource);
    /// 4. the rule's display code, then the message and the detail.
    ///
    /// A finding identical to the one before it in every field is dropped.
    ///
    /// The sort is stable: findings equal in all of these keep the order
    /// they were found in. `validate_with_file_results` (behind
    /// [`crate::package::Imferno::validate`], `validate_parallel` and the
    /// validation of one document) calls
    /// it once, after the locations are filled in and the rule overrides
    /// applied, and before [`Self::aggregate`], whose first instance of a
    /// rule is then the first in report order.
    pub fn sort_findings(&mut self) {
        fn key(i: &ValidationIssue) -> impl Ord + '_ {
            let l = &i.location;
            (
                !i.is(&crate::catalogue::st2067_2::ApplicationCplMismatch),
                (l.file.as_deref(), l.line, l.column, l.offset),
                (
                    l.path.as_deref(),
                    l.cpl_id,
                    l.segment,
                    l.sequence_id.as_deref(),
                    l.resource_id.as_deref(),
                ),
                (i.code.as_str(), i.message.as_str(), i.detail.as_deref()),
            )
        }
        for bucket in [
            &mut self.critical,
            &mut self.errors,
            &mut self.warnings,
            &mut self.info,
            &mut self.suppressed,
        ] {
            bucket.sort_by(|a, b| key(a).cmp(&key(b)));
            // The same finding twice (one file that two assets name, read
            // twice) is reported once: identical findings sort next to
            // each other.
            bucket.dedup_by(|a, b| {
                key(a) == key(b) && serde_json::to_value(&*a).ok() == serde_json::to_value(&*b).ok()
            });
        }
    }

    /// Collapse repeat-offender diagnostics within each severity bucket.
    ///
    /// When the same `code` fires N times, the first-encountered issue
    /// is kept as the canonical instance and the rest contribute only
    /// their `Location` to its [`ValidationIssue::additional_instances`].
    /// All other fields (`message`, `suggestion`, `context`, `severity`,
    /// `category`) are taken from the first occurrence; later instances'
    /// `additional_instances` (if any — handles repeated aggregation
    /// idempotently) are merged in.
    ///
    /// Aggregation stays within severity buckets, since rules emit at
    /// a fixed severity per code. Order across the report is preserved
    /// (first-seen wins) so output remains reproducible.
    ///
    /// Idempotent and order-independent with [`Self::apply_rules`] —
    /// safe to call either before or after.
    pub fn aggregate(mut self) -> Self {
        fn collapse(bucket: &mut Vec<ValidationIssue>) {
            if bucket.len() < 2 {
                return;
            }
            let mut seen: HashMap<String, usize> = HashMap::with_capacity(bucket.len());
            let mut out: Vec<ValidationIssue> = Vec::with_capacity(bucket.len());
            for issue in bucket.drain(..) {
                match seen.get(&issue.code) {
                    Some(&i) => {
                        out[i].additional_instances.push(issue.location);
                        out[i]
                            .additional_instances
                            .extend(issue.additional_instances);
                    }
                    None => {
                        seen.insert(issue.code.clone(), out.len());
                        out.push(issue);
                    }
                }
            }
            *bucket = out;
        }
        collapse(&mut self.critical);
        collapse(&mut self.errors);
        collapse(&mut self.warnings);
        collapse(&mut self.info);
        self
    }

    /// Merge another report's issues into this one.
    ///
    /// The source report's `profile` and `timestamp` are discarded;
    /// only `self`'s values are retained. The `is_playable` and
    /// `is_compliant` flags are combined via logical AND.
    pub fn merge(&mut self, other: ValidationReport) {
        self.critical.extend(other.critical);
        self.errors.extend(other.errors);
        self.warnings.extend(other.warnings);
        self.info.extend(other.info);
        self.suppressed.extend(other.suppressed);
        self.is_playable = self.is_playable && other.is_playable;
        self.is_compliant = self.is_compliant && other.is_compliant;
        self.is_fully_validated = self.is_fully_validated && other.is_fully_validated;
    }

    pub fn total_issues(&self) -> usize {
        self.critical.len() + self.errors.len() + self.warnings.len() + self.info.len()
    }

    pub fn has_critical(&self) -> bool {
        !self.critical.is_empty()
    }

    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    pub fn summary(&self) -> String {
        format!(
            "Validation Report: {} critical, {} errors, {} warnings, {} info",
            self.critical.len(),
            self.errors.len(),
            self.warnings.len(),
            self.info.len()
        )
    }
}

impl Extend<ValidationIssue> for ValidationReport {
    fn extend<I: IntoIterator<Item = ValidationIssue>>(&mut self, issues: I) {
        for issue in issues {
            self.add(issue);
        }
    }
}

impl fmt::Display for ValidationReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "IMF Package Validation Report")?;
        writeln!(f, "=============================")?;
        writeln!(f, "Profile: {}", self.profile)?;
        writeln!(f, "Timestamp: {}", self.timestamp)?;
        writeln!(
            f,
            "Playable: {}",
            if self.is_playable {
                "✅ YES"
            } else {
                "❌ NO"
            }
        )?;
        writeln!(
            f,
            "Compliant: {}",
            if self.is_compliant {
                "✅ YES"
            } else {
                "❌ NO"
            }
        )?;
        writeln!(f)?;

        if !self.critical.is_empty() {
            writeln!(f, "CRITICAL ISSUES ({}):", self.critical.len())?;
            for issue in &self.critical {
                writeln!(f, "  • {}", issue)?;
            }
            writeln!(f)?;
        }

        if !self.errors.is_empty() {
            writeln!(f, "ERRORS ({}):", self.errors.len())?;
            for issue in &self.errors {
                writeln!(f, "  • {}", issue)?;
            }
            writeln!(f)?;
        }

        if !self.warnings.is_empty() {
            writeln!(f, "WARNINGS ({}):", self.warnings.len())?;
            for issue in &self.warnings {
                writeln!(f, "  • {}", issue)?;
            }
            writeln!(f)?;
        }

        if !self.info.is_empty() {
            writeln!(f, "INFO ({}):", self.info.len())?;
            for issue in &self.info {
                writeln!(f, "  • {}", issue)?;
            }
        }

        Ok(())
    }
}

/// Validation profile determining strictness
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ValidationProfile {
    /// Minimal validation - just check if playable
    Minimal,
    /// Standard SMPTE compliance
    #[default]
    SMPTE,
    /// Custom profile with specific rules
    Custom,
}

impl fmt::Display for ValidationProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValidationProfile::Minimal => write!(f, "Minimal"),
            ValidationProfile::SMPTE => write!(f, "SMPTE"),
            ValidationProfile::Custom => write!(f, "Custom"),
        }
    }
}

/// Per-edition rule model (rules, edition tables, strength).
pub mod rule;
pub use rule::{Edition, Rule, RuleId, Spec, Strength};

/// ESLint-style per-rule severity overrides for `ValidationReport`.
pub mod rules;
pub use rules::{RuleSeverity, RulesConfig};

/// SARIF 2.1.0 output.
pub mod sarif;
pub mod xml_where;
pub use sarif::{sarif_from_json, to_sarif, to_sarif_json, to_sarif_with_root};

/// Result type for parsing operations that can accumulate errors
pub type ParseResult<T> = Result<(T, ValidationReport), CriticalError>;

/// Critical errors that prevent any further processing
#[derive(Debug)]
pub struct CriticalError {
    pub message: String,
    pub cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl fmt::Display for CriticalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Critical Error: {}", self.message)?;
        if let Some(ref cause) = self.cause {
            write!(f, "\nCaused by: {}", cause)?;
        }
        Ok(())
    }
}

impl std::error::Error for CriticalError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause
            .as_ref()
            .map(|e| &**e as &(dyn std::error::Error + 'static))
    }
}

impl From<std::io::Error> for CriticalError {
    fn from(err: std::io::Error) -> Self {
        CriticalError {
            message: format!("IO Error: {}", err),
            cause: Some(Box::new(err)),
        }
    }
}

/// `t` as RFC 3339 in UTC, in the exact shape `ValidationReport.timestamp`
/// has always had (chrono's `to_rfc3339()`): `+00:00` offset (never `Z`),
/// fractional seconds omitted when zero, else 3, 6 or 9 digits, whichever
/// is the shortest exact form.
///
/// The clock is read with `jiff::Timestamp::now()`, not
/// `std::time::SystemTime::now()`: the latter panics on
/// wasm32-unknown-unknown, where jiff's `js` feature reads `Date.now()`.
fn rfc3339_utc(ts: jiff::Timestamp) -> String {
    let dt = jiff::tz::Offset::UTC.to_datetime(ts);
    let nanos = dt.subsec_nanosecond();
    let frac = if nanos == 0 {
        String::new()
    } else if nanos % 1_000_000 == 0 {
        format!(".{:03}", nanos / 1_000_000)
    } else if nanos % 1_000 == 0 {
        format!(".{:06}", nanos / 1_000)
    } else {
        format!(".{nanos:09}")
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{frac}+00:00",
        dt.year(),
        dt.month(),
        dt.day(),
        dt.hour(),
        dt.minute(),
        dt.second(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::imferno::{self as imf, ImfernoEdition};
    use crate::catalogue::st2067_2::{self, St2067_2Edition};
    use crate::catalogue::st2067_21::{self, App2EEdition};
    use crate::catalogue::st2067_3::{self, St2067_3Edition};
    use crate::catalogue::xsd::{self, XsdSchema};

    /// The first sentence ends at a full stop, not inside `e.g.`, `i.e.`,
    /// leading section numbering or before a lower-case word.
    #[test]
    fn first_sentence_skips_abbreviations_and_numbering() {
        let first = |t: &'static str| first_sentence_end(t).map(|i| &t[..=i]);
        assert_eq!(first("One. Two."), Some("One."));
        assert_eq!(first("One sentence."), None);
        assert_eq!(
            first("Pin an edition, e.g. ST 2067-2:2020. Then rerun."),
            Some("Pin an edition, e.g. ST 2067-2:2020.")
        );
        assert_eq!(
            first("A later edition (i.e. 2020) applies. More."),
            Some("A later edition (i.e. 2020) applies.")
        );
        assert_eq!(
            first("§6.1. The Asset Map is required. More."),
            Some("§6.1. The Asset Map is required.")
        );
        assert_eq!(
            first("Version 2. and more. End."),
            Some("Version 2. and more.")
        );

        let issue = ValidationIssue::from_notice(
            &imf::EditionConflict,
            ImfernoEdition::Current,
            "Applied ST 2067-2:2020, e.g. for the Packing List. The CPL says 2016. \
             If you know the edition, pin it.",
        );
        assert_eq!(
            issue.message,
            "Applied ST 2067-2:2020, e.g. for the Packing List."
        );
        assert_eq!(issue.detail.as_deref(), Some("The CPL says 2016."));
        assert_eq!(
            issue.suggestion.as_deref(),
            Some("If you know the edition, pin it.")
        );
    }

    /// Pins the on-wire format of `ValidationReport.timestamp`.
    #[test]
    fn rfc3339_utc_format_is_pinned() {
        use std::time::{Duration, UNIX_EPOCH};
        let at = |secs: u64, nanos: u32| UNIX_EPOCH + Duration::new(secs, nanos);
        let cases = [
            (at(0, 0), "1970-01-01T00:00:00+00:00"),
            (at(1_700_000_000, 0), "2023-11-14T22:13:20+00:00"),
            (
                at(1_700_000_000, 100_000_000),
                "2023-11-14T22:13:20.100+00:00",
            ),
            (
                at(1_700_000_000, 123_000_000),
                "2023-11-14T22:13:20.123+00:00",
            ),
            (
                at(1_700_000_000, 123_400_000),
                "2023-11-14T22:13:20.123400+00:00",
            ),
            (
                at(1_700_000_000, 123_456_000),
                "2023-11-14T22:13:20.123456+00:00",
            ),
            (
                at(1_700_000_000, 123_456_700),
                "2023-11-14T22:13:20.123456700+00:00",
            ),
            (at(1_700_000_000, 1), "2023-11-14T22:13:20.000000001+00:00"),
            (
                at(1_700_000_000, 999_999_999),
                "2023-11-14T22:13:20.999999999+00:00",
            ),
            // Leap day, end of year, far future.
            (at(951_782_400, 0), "2000-02-29T00:00:00+00:00"),
            (
                at(1_735_689_599, 500_000_000),
                "2024-12-31T23:59:59.500+00:00",
            ),
            // jiff's maximum Timestamp (chrono reached further; `now()` never will).
            (at(253_402_207_200, 0), "9999-12-30T22:00:00+00:00"),
            (
                UNIX_EPOCH - Duration::new(1, 0),
                "1969-12-31T23:59:59+00:00",
            ),
            (
                UNIX_EPOCH - Duration::new(0, 1),
                "1969-12-31T23:59:59.999999999+00:00",
            ),
        ];
        for (t, want) in cases {
            let ts = jiff::Timestamp::try_from(t).unwrap();
            assert_eq!(rfc3339_utc(ts), want);
        }
    }

    #[test]
    fn report_timestamp_serializes_as_rfc3339_string() {
        let report = ValidationReport::new(ValidationProfile::default());
        let json = serde_json::to_value(&report).unwrap();
        let ts = json["timestamp"]
            .as_str()
            .expect("timestamp is a JSON string");
        let re = regex::Regex::new(
            r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{3}|\.\d{6}|\.\d{9})?\+00:00$",
        )
        .unwrap();
        assert!(re.is_match(ts), "unexpected timestamp shape: {ts}");
    }

    fn file_not_found() -> ValidationIssue {
        ValidationIssue::from_rule(&st2067_2::FileNotFound, St2067_2Edition::V2020, "missing")
    }

    #[test]
    fn from_rule_reads_severity_category_and_clause_from_the_table() {
        let issue = ValidationIssue::from_rule(
            &st2067_3::SegmentDuration,
            St2067_3Edition::V2013,
            "durations differ",
        );
        assert_eq!(issue.code, "ST2067-3:2013:7.2/SegmentDuration");
        assert_eq!(issue.rule.0, "ST2067-3/SegmentDuration");
        assert_eq!(issue.rule_name(), "SegmentDuration");
        assert_eq!(issue.spec, Spec::St2067_3);
        assert_eq!(issue.edition, "2013");
        assert_eq!(issue.clause, "7.2");
        assert_eq!(issue.severity, Severity::Error);
        assert_eq!(issue.strength, Strength::Shall);
        assert_eq!(issue.category, Category::Timing);
        assert_eq!(issue.source, IssueSource::ProseRule);
        assert!(issue.is(&st2067_3::SegmentDuration));
    }

    #[test]
    fn from_rule_reports_the_edition_applied() {
        // The same rule reported against two editions carries each
        // edition's own label and clause.
        let e2016 =
            ValidationIssue::from_rule(&st2067_2::FileNotFound, St2067_2Edition::V2016, "x");
        let e2020 = file_not_found();
        assert_eq!(e2016.code, "ST2067-2:2016:7.2.1/FileNotFound");
        assert_eq!(e2020.code, "ST2067-2:2020:7.2/FileNotFound");
        assert_eq!(e2016.rule, e2020.rule);
    }

    #[test]
    fn pseudo_specs_drop_empty_code_parts() {
        let engine = ValidationIssue::from_rule(&imf::ParseError, ImfernoEdition::Current, "x");
        assert_eq!(engine.code, "IMFERNO:Package/ParseError");
        assert_eq!(engine.source, IssueSource::EngineInternal);
        assert_eq!(engine.severity, Severity::Critical);
        let schema = ValidationIssue::from_rule(&xsd::TypeInvalid, XsdSchema::Cpl2016, "x");
        assert_eq!(schema.code, "XSD:CPL-2016:5.1/TypeInvalid");
        assert_eq!(schema.source, IssueSource::XsdLayer);
    }

    #[test]
    #[should_panic(expected = "does not contain it")]
    fn reporting_a_rule_outside_its_editions_panics_in_debug() {
        // ColorSystem is in every edition; HtIrvParameterBMax only in 2026.
        let _ =
            ValidationIssue::from_rule(&st2067_21::HtIrvParameterBMax, App2EEdition::V2014, "x");
    }

    #[test]
    fn rule_not_in_edition_is_an_engine_rule() {
        let rows = imf::RuleNotInEdition.editions;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].clause, Some("Engine"));
    }

    #[test]
    fn validation_issue_serde_round_trip() {
        let uuid = ImfUuid::parse("urn:uuid:abcdef00-1234-5678-9abc-def012345678").unwrap();
        let issue = file_not_found().with_location(Location::new().with_cpl(uuid));
        let json = serde_json::to_string(&issue).unwrap();
        assert!(json.contains(r#""rule":"ST2067-2/FileNotFound""#), "{json}");
        assert!(json.contains(r#""spec":"ST2067-2""#), "{json}");
        assert!(json.contains(r#""strength":"shall""#), "{json}");
        let back: ValidationIssue = serde_json::from_str(&json).unwrap();
        assert_eq!(back.severity, Severity::Error);
        assert_eq!(back.location.cpl_id, Some(uuid));
        assert_eq!(back.rule, issue.rule);
        assert_eq!(back.edition, "2020");
    }

    #[test]
    fn test_validation_report() {
        let mut report = ValidationReport::new(ValidationProfile::SMPTE);
        report.add(ValidationIssue::from_rule(
            &imf::ParseError,
            ImfernoEdition::Current,
            "x",
        ));
        report.add(ValidationIssue::from_rule(
            &st2067_3::ContentKindUnknown,
            St2067_3Edition::V2016,
            "x",
        ));
        assert_eq!(report.total_issues(), 2);
        assert!(!report.is_playable);
        assert!(!report.is_compliant);
        assert!(report.has_critical());
        assert!(report.summary().contains("1 critical"));
        let display = format!("{report}");
        assert!(display.contains("IMFERNO:Package/ParseError"));
    }

    #[test]
    fn test_location_formatting() {
        let location = Location::new()
            .with_file(std::path::PathBuf::from("ASSETMAP.xml"))
            .with_cpl(ImfUuid::parse("urn:uuid:12345678-0000-0000-0000-000000000000").unwrap())
            .with_segment(2)
            .with_path("/path/to/package".to_string());
        let formatted = format!("{}", location);
        assert!(formatted.contains("ASSETMAP.xml"));
        assert!(formatted.contains("Segment:3"));
        assert!(Location::new().to_string().is_empty());
    }

    #[test]
    fn test_severity_ordering() {
        assert!(Severity::Critical > Severity::Error);
        assert!(Severity::Error > Severity::Warning);
        assert!(Severity::Warning > Severity::Info);
    }

    #[test]
    fn test_category_display() {
        assert_eq!(format!("{}", Category::Schema), "Schema");
        assert_eq!(format!("{}", Category::Timing), "Timing");
    }

    #[test]
    fn test_validation_report_merge() {
        let mut report1 = ValidationReport::new(ValidationProfile::SMPTE);
        report1.add(file_not_found());
        let mut report2 = ValidationReport::new(ValidationProfile::SMPTE);
        report2.add(ValidationIssue::from_rule(
            &st2067_3::ContentKindUnknown,
            St2067_3Edition::V2016,
            "x",
        ));
        report1.merge(report2);
        assert_eq!(report1.total_issues(), 2);
        assert!(report1.has_errors());
    }

    /// A notice that content was not validated keeps `is_compliant` (nothing
    /// is known to be wrong) but clears `is_fully_validated`; merge ANDs it,
    /// and `apply_rules` recomputes it from the findings, suppressed ones
    /// included.
    #[test]
    fn not_validated_notice_clears_is_fully_validated() {
        use crate::catalogue::imferno::{self, ImfernoEdition};
        let notice = || {
            ValidationIssue::from_rule(
                &imferno::ExtensionSequenceNotValidated,
                ImfernoEdition::Current,
                "x",
            )
        };
        let clean = ValidationReport::new(ValidationProfile::SMPTE);
        assert!(clean.is_fully_validated);

        let mut r = ValidationReport::new(ValidationProfile::SMPTE);
        r.add(notice());
        assert!(r.is_compliant && r.is_playable);
        assert!(!r.is_fully_validated);

        let mut merged = ValidationReport::new(ValidationProfile::SMPTE);
        merged.merge(r.clone());
        assert!(!merged.is_fully_validated);

        let key = imferno::ExtensionSequenceNotValidated.id().0;
        let off: crate::diagnostics::rules::RulesConfig =
            serde_json::from_value(serde_json::json!({ key.clone(): "off" })).unwrap();
        // Switching the notice off hides the message, not the fact: the
        // suppressed finding still clears is_fully_validated.
        let switched_off = r.clone().apply_rules(&off);
        assert_eq!(switched_off.suppressed.len(), 1);
        assert!(!switched_off.is_fully_validated);
        let all_off: crate::diagnostics::rules::RulesConfig =
            serde_json::from_value(serde_json::json!({ "IMFERNO:*": "off" })).unwrap();
        assert!(!r.clone().apply_rules(&all_off).is_fully_validated);
        let info: crate::diagnostics::rules::RulesConfig =
            serde_json::from_value(serde_json::json!({ key: "info" })).unwrap();
        assert!(!r.apply_rules(&info).is_fully_validated);
    }

    #[test]
    fn test_error_display() {
        let error = CriticalError {
            message: "Package not found".to_string(),
            cause: None,
        };
        assert!(format!("{}", error).contains("Package not found"));
        let io_error = std::io::Error::new(std::io::ErrorKind::NotFound, "File not found");
        let critical_error = CriticalError::from(io_error);
        assert!(critical_error.message.contains("IO Error"));
        assert!(critical_error.cause.is_some());
    }

    #[test]
    fn test_validation_issue_chaining() {
        let issue = file_not_found()
            .with_location(Location::new().with_segment(5))
            .with_suggestion("Check segment timing")
            .with_context("phase", "During composition validation");
        assert!(issue.location.segment.is_some());
        assert!(issue.suggestion.is_some());
        assert!(!issue.context.is_empty());
    }

    /// FIX-12 regression: a ValidationReport carrying both a populated
    /// `suppressed` bucket and aggregated issues with non-empty
    /// `additional_instances` survives a serde JSON round-trip.
    #[test]
    fn validation_report_serde_round_trip_with_suppressed_and_aggregate() {
        let uuid1 = ImfUuid::parse("urn:uuid:00000000-0000-0000-0000-000000000001").unwrap();
        let uuid2 = ImfUuid::parse("urn:uuid:00000000-0000-0000-0000-000000000002").unwrap();
        let mut report = ValidationReport::new(ValidationProfile::SMPTE);
        let mut aggregated = file_not_found().with_location(Location::new().with_cpl(uuid1));
        aggregated
            .additional_instances
            .push(Location::new().with_cpl(uuid2));
        report.errors.push(aggregated);
        let mut suppressed = file_not_found();
        suppressed
            .context
            .insert("suppressed_by".to_string(), "source:ProseRule".to_string());
        report.suppressed.push(suppressed);

        let json = serde_json::to_string(&report).expect("serialise");
        let back: ValidationReport = serde_json::from_str(&json).expect("deserialise");
        assert_eq!(back.errors[0].instance_count(), 2);
        assert_eq!(back.errors[0].additional_instances[0].cpl_id, Some(uuid2));
        assert_eq!(
            back.suppressed[0]
                .context
                .get("suppressed_by")
                .map(String::as_str),
            Some("source:ProseRule")
        );
    }

    fn agg_issue<E: Edition>(rule: &'static Rule<E>, edition: E, cpl_byte: u8) -> ValidationIssue {
        let uuid = ImfUuid::parse(&format!(
            "urn:uuid:00000000-0000-0000-0000-0000000000{:02x}",
            cpl_byte
        ))
        .unwrap();
        ValidationIssue::from_rule(rule, edition, "test")
            .with_location(Location::new().with_cpl(uuid))
    }

    /// One file named by two assets is read twice: its findings are
    /// reported once. Findings that differ in any field stay.
    #[test]
    fn sort_findings_drops_identical_findings() {
        let at = |file: &str, detail: &str| {
            let mut l = Location::new();
            l.file = Some(PathBuf::from(file));
            ValidationIssue::from_rule(&st2067_2::FileNotFound, St2067_2Edition::V2020, "x")
                .with_detail(detail.to_string())
                .with_location(l)
        };
        let mut report = ValidationReport::new(ValidationProfile::SMPTE);
        for issue in [
            at("a.mxf", "one"),
            at("b.mxf", "one"),
            at("a.mxf", "one"),
            at("a.mxf", "two"),
        ] {
            report.add(issue);
        }
        report.sort_findings();
        let left: Vec<_> = report
            .errors
            .iter()
            .map(|i| {
                (
                    i.location.file.as_ref().unwrap().display().to_string(),
                    i.detail.clone().unwrap(),
                )
            })
            .collect();
        let p = |f: &str, d: &str| (f.to_string(), d.to_string());
        assert_eq!(
            left,
            [p("a.mxf", "one"), p("a.mxf", "two"), p("b.mxf", "one")]
        );
    }

    #[test]
    fn sort_findings_reads_file_by_file_top_to_bottom() {
        let at = |file: Option<&str>, line: Option<usize>, offset: Option<u64>| {
            let mut l = Location::new();
            l.file = file.map(PathBuf::from);
            l.line = line;
            l.offset = offset;
            ValidationIssue::from_rule(&st2067_2::FileNotFound, St2067_2Edition::V2020, "x")
                .with_location(l)
        };
        let mut report = ValidationReport::new(ValidationProfile::SMPTE);
        for issue in [
            at(Some("b.mxf"), None, Some(4096)),
            at(Some("a.xml"), Some(12), None),
            at(Some("b.mxf"), None, Some(16)),
            at(None, None, None),
            at(Some("a.xml"), Some(3), None),
            at(Some("a.xml"), None, None),
        ] {
            report.add(issue);
        }
        report.sort_findings();
        let order: Vec<_> = report
            .errors
            .iter()
            .map(|i| {
                let l = &i.location;
                (
                    l.file.as_ref().map(|f| f.display().to_string()),
                    l.line,
                    l.offset,
                )
            })
            .collect();
        let s = |f: &str| Some(f.to_string());
        assert_eq!(
            order,
            [
                (None, None, None),
                (s("a.xml"), None, None),
                (s("a.xml"), Some(3), None),
                (s("a.xml"), Some(12), None),
                (s("b.mxf"), None, Some(16)),
                (s("b.mxf"), None, Some(4096)),
            ]
        );
    }

    #[test]
    fn aggregate_collapses_repeat_codes_within_a_bucket() {
        let mut report = ValidationReport::new(ValidationProfile::SMPTE);
        for b in 1..=3 {
            report.add(agg_issue(
                &st2067_2::FileNotFound,
                St2067_2Edition::V2020,
                b,
            ));
        }
        report.add(agg_issue(
            &st2067_2::SizeMismatch,
            St2067_2Edition::V2020,
            4,
        ));
        let out = report.aggregate();
        assert_eq!(out.errors.len(), 2);
        let agg = out
            .errors
            .iter()
            .find(|i| i.is(&st2067_2::FileNotFound))
            .unwrap();
        assert_eq!(agg.instance_count(), 3);
        let solo = out
            .errors
            .iter()
            .find(|i| i.is(&st2067_2::SizeMismatch))
            .unwrap();
        assert_eq!(solo.instance_count(), 1);
    }

    #[test]
    fn aggregate_keeps_editions_apart() {
        // Same rule, different editions → different codes → not merged.
        let mut report = ValidationReport::new(ValidationProfile::SMPTE);
        report.add(agg_issue(
            &st2067_2::FileNotFound,
            St2067_2Edition::V2016,
            1,
        ));
        report.add(agg_issue(
            &st2067_2::FileNotFound,
            St2067_2Edition::V2020,
            2,
        ));
        assert_eq!(report.aggregate().errors.len(), 2);
    }

    #[test]
    fn aggregate_preserves_first_message_and_order() {
        let mut report = ValidationReport::new(ValidationProfile::SMPTE);
        report.add(
            ValidationIssue::from_rule(&st2067_2::SizeMismatch, St2067_2Edition::V2020, "first")
                .with_suggestion("first suggestion"),
        );
        report.add(file_not_found());
        report.add(ValidationIssue::from_rule(
            &st2067_2::SizeMismatch,
            St2067_2Edition::V2020,
            "second",
        ));
        let out = report.aggregate();
        assert_eq!(out.errors.len(), 2);
        assert_eq!(out.errors[0].message, "first");
        assert_eq!(
            out.errors[0].suggestion.as_deref(),
            Some("first suggestion")
        );
        assert!(out.errors[1].is(&st2067_2::FileNotFound));
    }

    #[test]
    fn aggregate_is_idempotent_and_shows_count() {
        let mut report = ValidationReport::new(ValidationProfile::SMPTE);
        for b in 1..=3 {
            report.add(agg_issue(
                &st2067_2::FileNotFound,
                St2067_2Edition::V2020,
                b,
            ));
        }
        let once = report.aggregate();
        let twice = once.clone().aggregate();
        assert_eq!(twice.errors.len(), 1);
        assert_eq!(twice.errors[0].instance_count(), 3);
        assert!(format!("{}", twice.errors[0]).contains("Occurrences: 3"));
    }
}
