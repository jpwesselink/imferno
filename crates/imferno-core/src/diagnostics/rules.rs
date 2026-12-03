//! ESLint-style per-rule severity configuration.
//!
//! A [`RulesConfig`] maps keys to [`RuleSeverity`] overrides. When several
//! keys match a finding, the most specific one wins:
//!
//! 1. `ST2067-3:2016/SegmentDuration` — the rule in one edition. The full
//!    display code of a finding (`ST2067-3:2016:7.2/SegmentDuration`) is
//!    accepted too, so a code copied from a report works as a key.
//! 2. `ST2067-3/SegmentDuration` — the rule in every edition (the rule id).
//! 3. `SegmentDuration` — every rule with that name, in any spec.
//! 4. `ST2067-3:2016:*` — every rule of one spec edition.
//! 5. `ST2067-3:*` — every rule of a spec.
//! 6. `source:XsdLayer` / `source:ProseRule` / `source:EngineInternal` —
//!    every finding of that [`IssueSource`].
//!
//! Keys are matched exactly (no other wildcards). Keys written with a
//! former edition label (`XSD:unvendored/NotValidated`) are read as the
//! current one (`XSD:NoSchema/NotValidated`). [`RulesConfig::validate`]
//! reports keys that match no rule of the catalogue.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::diagnostics::rule::display_code;
use crate::diagnostics::{Edition, IssueSource, Rule, ValidationIssue};
use crate::{Severity, ValidationReport};

/// Per-rule severity override.
///
/// Mirrors ESLint's `"off"` / `"warn"` / `"error"` vocabulary, extended with
/// the two IMF severity levels.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleSeverity {
    /// Suppress this rule entirely — matching issues are removed from output.
    Off,
    /// Remap to `Info`.
    Info,
    /// Remap to `Warning`.
    Warn,
    /// Remap to `Error`.
    Error,
    /// Remap to `Critical`.
    Critical,
}

/// A diagnostic about a `RulesConfig` key that the engine couldn't match.
///
/// Produced by [`RulesConfig::validate`]. Operators can use these at
/// config-load time to catch typos before any validation work runs.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleValidationWarning {
    /// The configured key that triggered the warning.
    pub key: String,
    /// Why it triggered.
    pub reason: RuleValidationReason,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleValidationReason {
    /// `source:<variant>` — `<variant>` isn't a known [`IssueSource`].
    UnknownSource { variant: String },
    /// The key matches no rule, edition or spec of the catalogue.
    MatchesNothing,
    /// The key uses syntax the matcher doesn't support (e.g. `XSD/*`).
    UnsupportedPattern { hint: String },
}

impl std::fmt::Display for RuleValidationReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownSource { variant } => write!(
                f,
                "names unknown source `{variant}` (use XsdLayer, ProseRule or EngineInternal)"
            ),
            Self::MatchesNothing => f.write_str("matches no rule, edition or spec"),
            Self::UnsupportedPattern { hint } => write!(f, "is not supported ({hint})"),
        }
    }
}

/// The severities a rules config file accepts, as written there.
const SEVERITY_NAMES: &str = "off, info, warn, error, critical";

/// ESLint-style per-rule severity overrides (see the module docs for the
/// key forms and their precedence). An empty map (the default) is a no-op.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesConfig(HashMap<String, RuleSeverity>);

/// Edition labels that were renamed: `(spec:old, spec:new)`. A key using
/// the old label selects what the new one does.
const RENAMED_EDITIONS: &[(&str, &str)] = &[("XSD:unvendored", "XSD:NoSchema")];

/// `key` with a former edition label replaced by the current one.
fn canonical_key(key: &str) -> std::borrow::Cow<'_, str> {
    for (old, new) in RENAMED_EDITIONS {
        if let Some(rest) = key.strip_prefix(old) {
            if rest.starts_with(':') || rest.starts_with('/') {
                return format!("{new}{rest}").into();
            }
        }
    }
    key.into()
}

/// How specific a matching key is; greater wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Specificity {
    Source,
    Spec,
    SpecEdition,
    Name,
    Rule,
    RuleEdition,
}

/// Every key form that selects `issue`, most specific first.
fn candidate_keys(issue: &ValidationIssue) -> Vec<(Specificity, String)> {
    let spec = issue.spec.id();
    let name = issue.rule_name();
    let mut keys = Vec::with_capacity(7);
    if !issue.edition.is_empty() {
        keys.push((
            Specificity::RuleEdition,
            format!("{spec}:{}/{name}", issue.edition),
        ));
    }
    keys.push((Specificity::RuleEdition, issue.code.clone()));
    keys.push((Specificity::Rule, issue.rule.0.clone()));
    keys.push((Specificity::Name, name.to_string()));
    if !issue.edition.is_empty() {
        keys.push((
            Specificity::SpecEdition,
            format!("{spec}:{}:*", issue.edition),
        ));
    }
    keys.push((Specificity::Spec, format!("{spec}:*")));
    keys
}

impl RulesConfig {
    /// Set the severity of `rule` in every edition (key `SPEC/Name`).
    pub fn set<E: Edition>(&mut self, rule: &Rule<E>, severity: RuleSeverity) {
        self.0.insert(rule.id().0, severity);
    }

    /// Set the severity of `rule` in one edition (key `SPEC:EDITION/Name`).
    pub fn set_in_edition<E: Edition>(
        &mut self,
        rule: &Rule<E>,
        edition: E,
        severity: RuleSeverity,
    ) {
        let key = if edition.label().is_empty() {
            rule.id().0
        } else {
            format!("{}:{}/{}", E::SPEC.id(), edition.label(), rule.name)
        };
        self.0.insert(key, severity);
    }

    /// Set severity by raw string key (any of the key forms).
    pub fn set_raw(&mut self, key: String, severity: RuleSeverity) {
        self.0.insert(canonical_key(&key).into_owned(), severity);
    }

    /// Returns `true` if no overrides are configured.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Number of configured overrides.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Iterate over configured overrides.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &RuleSeverity)> {
        self.0.iter()
    }

    /// Read a rules config file: a JSON object of key to severity
    /// (`{"ST2067-2/FileNotFound": "critical"}`). This is the file
    /// `imferno validate --rules-config` takes, and the profile the docs
    /// playground downloads and imports. Errors name the offending key.
    /// Keys are not checked against the catalogue here: see
    /// [`RulesConfig::validate`] and [`RulesConfig::from_json_checked`].
    pub fn from_json(text: &str) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
        let serde_json::Value::Object(map) = value else {
            return Err(format!(
                "a rules config is a JSON object of rule key to severity, got {}",
                json_kind(&value)
            ));
        };
        let mut rules = HashMap::with_capacity(map.len());
        for (key, severity) in map {
            let parsed = match &severity {
                serde_json::Value::String(s) => {
                    serde_json::from_value::<RuleSeverity>(severity.clone()).map_err(|_| {
                        format!(
                            "`{key}`: unknown severity `{s}` (expected one of {SEVERITY_NAMES})"
                        )
                    })?
                }
                other => {
                    return Err(format!(
                        "`{key}`: severity must be a string (one of {SEVERITY_NAMES}), got {}",
                        json_kind(other)
                    ))
                }
            };
            rules.insert(key, parsed);
        }
        Ok(Self(rules))
    }

    /// [`RulesConfig::from_json`], and every key must select something of
    /// the catalogue: a key that does not (a typo, an edition the rule does
    /// not have) is an error naming every such key, one per line.
    pub fn from_json_checked(text: &str) -> Result<Self, String> {
        let rules = Self::from_json(text)?;
        let warnings = rules.validate();
        if warnings.is_empty() {
            return Ok(rules);
        }
        Err(warnings
            .iter()
            .map(|w| format!("`{}` {}", w.key, w.reason))
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// This config as a rules config file: pretty-printed JSON, keys in
    /// sorted order, ending in a newline. [`RulesConfig::from_json`] reads
    /// it back to an equal config.
    pub fn to_json(&self) -> String {
        let sorted: std::collections::BTreeMap<&String, &RuleSeverity> = self.0.iter().collect();
        let mut text = serde_json::to_string_pretty(&sorted).expect("a map of strings serializes");
        text.push('\n');
        text
    }

    /// The override that applies to `issue` and the key it came from.
    fn lookup(&self, issue: &ValidationIssue) -> Option<(&str, &RuleSeverity)> {
        // Ranked by specificity, then a key with the current edition label
        // over one with a former label that says the same (so the result
        // does not depend on the map's order).
        let mut best: Option<((Specificity, bool), &str, &RuleSeverity)> = None;
        let candidates = candidate_keys(issue);
        for (k, v) in &self.0 {
            let key = canonical_key(k);
            let current = *k == key;
            for (spec, candidate) in &candidates {
                let rank = (*spec, current);
                if *candidate == key && best.is_none_or(|(r, _, _)| rank > r) {
                    best = Some((rank, k.as_str(), v));
                }
            }
        }
        if best.is_none() {
            // Source keys: lowest precedence, case-insensitive variant.
            let mut sources: Vec<_> = self
                .0
                .iter()
                .filter(|(k, _)| {
                    k.strip_prefix("source:")
                        .and_then(parse_source)
                        .is_some_and(|s| s == issue.source)
                })
                .collect();
            sources.sort_by(|a, b| a.0.cmp(b.0));
            if let Some((k, v)) = sources.into_iter().next() {
                best = Some(((Specificity::Source, true), k.as_str(), v));
            }
        }
        best.map(|(_, k, v)| (k, v))
    }

    /// Check the configured keys against the rule catalogue and return a
    /// warning for every key that selects nothing. Useful at config-load
    /// time so operators get fast feedback on typos.
    pub fn validate(&self) -> Vec<RuleValidationWarning> {
        let known = known_keys();
        let mut warnings = Vec::new();
        for key in self.0.keys() {
            let reason = if let Some(rest) = key.strip_prefix("source:") {
                parse_source(rest)
                    .is_none()
                    .then(|| RuleValidationReason::UnknownSource {
                        variant: rest.to_string(),
                    })
            } else if known.contains(canonical_key(key).as_ref()) {
                None
            } else if key.contains('*') && !key.ends_with(":*") {
                Some(RuleValidationReason::UnsupportedPattern {
                    hint: "only `SPEC:*` and `SPEC:EDITION:*` wildcards are supported".to_string(),
                })
            } else {
                Some(RuleValidationReason::MatchesNothing)
            };
            if let Some(reason) = reason {
                warnings.push(RuleValidationWarning {
                    key: key.clone(),
                    reason,
                });
            }
        }
        warnings.sort_by(|a, b| a.key.cmp(&b.key));
        warnings
    }
}

/// Every key that selects at least one (rule, edition) of the catalogue.
fn known_keys() -> HashSet<String> {
    let mut keys = HashSet::new();
    for rule in crate::catalogue::all() {
        let spec = rule.spec().id();
        let name = rule.name();
        keys.insert(rule.id().0);
        keys.insert(name.to_string());
        keys.insert(format!("{spec}:*"));
        for row in rule.edition_rows() {
            let Some(clause) = &row.clause else { continue };
            keys.insert(display_code(rule.spec(), &row.edition, clause, name));
            if !row.edition.is_empty() {
                keys.insert(format!("{spec}:{}/{name}", row.edition));
                keys.insert(format!("{spec}:{}:*", row.edition));
            }
        }
    }
    keys
}

fn json_kind(v: &serde_json::Value) -> &'static str {
    match v {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "a boolean",
        serde_json::Value::Number(_) => "a number",
        serde_json::Value::String(_) => "a string",
        serde_json::Value::Array(_) => "an array",
        serde_json::Value::Object(_) => "an object",
    }
}

/// Parse a source-prefix variant name (e.g. `XsdLayer`), case-insensitively.
fn parse_source(name: &str) -> Option<IssueSource> {
    if name.eq_ignore_ascii_case("XsdLayer") {
        Some(IssueSource::XsdLayer)
    } else if name.eq_ignore_ascii_case("ProseRule") {
        Some(IssueSource::ProseRule)
    } else if name.eq_ignore_ascii_case("EngineInternal") {
        Some(IssueSource::EngineInternal)
    } else {
        None
    }
}

impl ValidationReport {
    /// Apply ESLint-style per-rule severity overrides.
    ///
    /// Issues whose most specific matching key is [`RuleSeverity::Off`] move
    /// to the `suppressed` bucket, with the matching key in their context
    /// under `suppressed_by` (`suppressedBy` in the JavaScript packages).
    /// All other matching issues have their severity remapped and re-bucketed.
    /// `is_playable` and `is_compliant` are recomputed from the updated
    /// buckets: a package is compliant when no finding has an effective
    /// severity of Error or above. `is_fully_validated` is recomputed from
    /// every finding, suppressed ones included: turning a not-validated
    /// notice off hides the message, not the fact that content went
    /// unchecked.
    ///
    /// An empty [`RulesConfig`] is a no-op.
    pub fn apply_rules(mut self, rules: &RulesConfig) -> Self {
        if rules.is_empty() {
            return self;
        }

        let all: Vec<_> = self
            .critical
            .drain(..)
            .chain(self.errors.drain(..))
            .chain(self.warnings.drain(..))
            .chain(self.info.drain(..))
            .collect();

        for mut issue in all {
            let matched = rules.lookup(&issue).map(|(k, v)| (k.to_string(), v));
            match matched {
                Some((key, RuleSeverity::Off)) => {
                    issue.context.insert(
                        "original_severity".to_string(),
                        format!("{:?}", issue.severity),
                    );
                    issue.context.insert("suppressed_by".to_string(), key);
                    issue.severity = Severity::Info;
                    self.suppressed.push(issue);
                    continue;
                }
                Some((_, RuleSeverity::Info)) => issue.severity = Severity::Info,
                Some((_, RuleSeverity::Warn)) => issue.severity = Severity::Warning,
                Some((_, RuleSeverity::Error)) => issue.severity = Severity::Error,
                Some((_, RuleSeverity::Critical)) => issue.severity = Severity::Critical,
                None => {}
            }
            match issue.severity {
                Severity::Critical => self.critical.push(issue),
                Severity::Error => self.errors.push(issue),
                Severity::Warning => self.warnings.push(issue),
                Severity::Info => self.info.push(issue),
            }
        }

        self.is_playable = self.critical.is_empty();
        self.is_compliant = self.critical.is_empty() && self.errors.is_empty();
        self.is_fully_validated = !self
            .critical
            .iter()
            .chain(&self.errors)
            .chain(&self.warnings)
            .chain(&self.info)
            // Switching a notice off hides the message, not the fact.
            .chain(&self.suppressed)
            .any(super::marks_not_validated);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::st2067_2::{self, St2067_2Edition};
    use crate::catalogue::st2067_3::{self, St2067_3Edition};
    use crate::catalogue::xsd::{self, XsdSchema};
    use crate::diagnostics::ValidationProfile;

    fn seg(edition: St2067_3Edition) -> ValidationIssue {
        ValidationIssue::from_rule(&st2067_3::SegmentDuration, edition, "x")
    }

    fn one(issue: ValidationIssue, rules: &RulesConfig) -> ValidationReport {
        let mut r = ValidationReport::new(ValidationProfile::SMPTE);
        r.add(issue);
        r.apply_rules(rules)
    }

    fn rules(pairs: &[(&str, RuleSeverity)]) -> RulesConfig {
        let mut r = RulesConfig::default();
        for (k, v) in pairs {
            r.set_raw(k.to_string(), v.clone());
        }
        r
    }

    fn severity(issue: ValidationIssue, rules: &RulesConfig) -> Option<Severity> {
        let r = one(issue, rules);
        [
            (Severity::Critical, r.critical.len()),
            (Severity::Error, r.errors.len()),
            (Severity::Warning, r.warnings.len()),
            (Severity::Info, r.info.len()),
        ]
        .into_iter()
        .find(|(_, n)| *n > 0)
        .map(|(s, _)| s)
    }

    // ── one test per precedence level ─────────────────────────────────

    #[test]
    fn level1_rule_in_one_edition() {
        let r = rules(&[("ST2067-3:2016/SegmentDuration", RuleSeverity::Warn)]);
        assert_eq!(
            severity(seg(St2067_3Edition::V2016), &r),
            Some(Severity::Warning)
        );
        // Other edition untouched.
        assert_eq!(
            severity(seg(St2067_3Edition::V2013), &r),
            Some(Severity::Error)
        );
    }

    #[test]
    fn level1_accepts_the_full_display_code() {
        let r = rules(&[("ST2067-3:2016:7.2/SegmentDuration", RuleSeverity::Warn)]);
        assert_eq!(
            severity(seg(St2067_3Edition::V2016), &r),
            Some(Severity::Warning)
        );
        assert_eq!(
            severity(seg(St2067_3Edition::V2013), &r),
            Some(Severity::Error)
        );
    }

    #[test]
    fn level2_rule_in_every_edition() {
        let r = rules(&[("ST2067-3/SegmentDuration", RuleSeverity::Info)]);
        assert_eq!(
            severity(seg(St2067_3Edition::V2013), &r),
            Some(Severity::Info)
        );
        assert_eq!(
            severity(seg(St2067_3Edition::V2016), &r),
            Some(Severity::Info)
        );
    }

    #[test]
    fn level3_name_in_any_spec() {
        // `SizeMismatch` exists in ST 429-8 and ST 2067-2.
        let r = rules(&[("SizeMismatch", RuleSeverity::Info)]);
        let pkl = ValidationIssue::from_rule(
            &crate::catalogue::st429_8::SizeMismatch,
            crate::catalogue::st429_8::St429_8Edition::V2007,
            "x",
        );
        assert_eq!(severity(pkl, &r), Some(Severity::Info));
        let core = ValidationIssue::from_rule(
            &crate::catalogue::st2067_2::SizeMismatch,
            crate::catalogue::st2067_2::St2067_2Edition::V2016,
            "x",
        );
        assert_eq!(severity(core, &r), Some(Severity::Info));
    }

    #[test]
    fn level4_whole_spec_edition() {
        let r = rules(&[("ST2067-3:2016:*", RuleSeverity::Warn)]);
        assert_eq!(
            severity(seg(St2067_3Edition::V2016), &r),
            Some(Severity::Warning)
        );
        assert_eq!(
            severity(seg(St2067_3Edition::V2013), &r),
            Some(Severity::Error)
        );
    }

    #[test]
    fn level5_whole_spec() {
        let r = rules(&[("ST2067-3:*", RuleSeverity::Warn)]);
        assert_eq!(
            severity(seg(St2067_3Edition::V2013), &r),
            Some(Severity::Warning)
        );
        let other =
            ValidationIssue::from_rule(&st2067_2::FileNotFound, St2067_2Edition::V2020, "x");
        assert_eq!(severity(other, &r), Some(Severity::Error));
    }

    #[test]
    fn level6_source() {
        let r = rules(&[("source:xsdlayer", RuleSeverity::Off)]);
        let out = one(
            ValidationIssue::from_rule(&xsd::TypeInvalid, XsdSchema::Cpl2016, "x"),
            &r,
        );
        assert_eq!(out.suppressed.len(), 1);
        assert_eq!(
            out.suppressed[0]
                .context
                .get("suppressed_by")
                .map(String::as_str),
            Some("source:xsdlayer")
        );
        assert!(out.is_compliant);
    }

    #[test]
    fn most_specific_key_wins() {
        let r = rules(&[
            ("source:ProseRule", RuleSeverity::Off),
            ("ST2067-3:*", RuleSeverity::Critical),
            ("ST2067-3:2016:*", RuleSeverity::Error),
            ("SegmentDuration", RuleSeverity::Info),
            ("ST2067-3/SegmentDuration", RuleSeverity::Warn),
            ("ST2067-3:2016/SegmentDuration", RuleSeverity::Critical),
        ]);
        assert_eq!(
            severity(seg(St2067_3Edition::V2016), &r),
            Some(Severity::Critical)
        );
        // 2013: level 2 is the most specific match.
        assert_eq!(
            severity(seg(St2067_3Edition::V2013), &r),
            Some(Severity::Warning)
        );
        // Each level, removed in turn, falls back to the next one.
        let r = rules(&[
            ("ST2067-3:*", RuleSeverity::Critical),
            ("ST2067-3:2016:*", RuleSeverity::Info),
            ("SegmentDuration", RuleSeverity::Warn),
        ]);
        assert_eq!(
            severity(seg(St2067_3Edition::V2016), &r),
            Some(Severity::Warning)
        );
        let r = rules(&[
            ("ST2067-3:*", RuleSeverity::Critical),
            ("ST2067-3:2016:*", RuleSeverity::Info),
        ]);
        assert_eq!(
            severity(seg(St2067_3Edition::V2016), &r),
            Some(Severity::Info)
        );
    }

    #[test]
    fn off_moves_to_suppressed_and_keeps_compliance() {
        let r = rules(&[("ST2067-3/SegmentDuration", RuleSeverity::Off)]);
        let out = one(seg(St2067_3Edition::V2016), &r);
        assert!(out.errors.is_empty());
        assert_eq!(out.suppressed.len(), 1);
        assert_eq!(out.suppressed[0].severity, Severity::Info);
        assert!(out.is_compliant && out.is_playable);
    }

    #[test]
    fn set_helpers_write_level_1_and_2_keys() {
        let mut r = RulesConfig::default();
        r.set(&st2067_3::SegmentDuration, RuleSeverity::Off);
        r.set_in_edition(
            &st2067_3::SegmentDuration,
            St2067_3Edition::V2013,
            RuleSeverity::Warn,
        );
        let keys: HashSet<&String> = r.iter().map(|(k, _)| k).collect();
        assert!(keys.contains(&"ST2067-3/SegmentDuration".to_string()));
        assert!(keys.contains(&"ST2067-3:2013/SegmentDuration".to_string()));
        let json = serde_json::to_string(&r).unwrap();
        let back: RulesConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.len(), 2);
    }

    #[test]
    fn validate_accepts_every_key_form() {
        let r = rules(&[
            ("ST2067-3:2016/SegmentDuration", RuleSeverity::Warn),
            ("ST2067-3:2016:7.2/SegmentDuration", RuleSeverity::Warn),
            ("ST2067-3/SegmentDuration", RuleSeverity::Warn),
            ("SegmentDuration", RuleSeverity::Warn),
            ("ST2067-3:2016:*", RuleSeverity::Warn),
            ("ST2067-3:*", RuleSeverity::Warn),
            ("IMFERNO/ParseError", RuleSeverity::Warn),
            ("IMFERNO:Package/ParseError", RuleSeverity::Warn),
            ("XSD:CPL-2016/TypeInvalid", RuleSeverity::Warn),
            ("XSD:CPL-2016:5.1/TypeInvalid", RuleSeverity::Warn),
            ("source:XsdLayer", RuleSeverity::Off),
        ]);
        assert_eq!(r.validate(), vec![]);
    }

    /// `XSD:unvendored` was renamed `XSD:NoSchema`: keys with the old label
    /// still select the rule, set in code or read from JSON.
    #[test]
    fn renamed_edition_label_is_still_accepted() {
        let not_validated =
            || ValidationIssue::from_rule(&xsd::NotValidated, XsdSchema::NoSchema, "x.");
        assert_eq!(not_validated().code, "XSD:NoSchema/NotValidated");
        for key in [
            "XSD:unvendored/NotValidated",
            "XSD:unvendored:*",
            "XSD:NoSchema/NotValidated",
        ] {
            let r = rules(&[(key, RuleSeverity::Error)]);
            assert_eq!(r.validate(), vec![], "{key}");
            assert_eq!(
                severity(not_validated(), &r),
                Some(Severity::Error),
                "{key}"
            );
            let json: RulesConfig =
                serde_json::from_value(serde_json::json!({ key: "warn" })).unwrap();
            assert_eq!(json.validate(), vec![], "{key}");
            assert_eq!(
                severity(not_validated(), &json),
                Some(Severity::Warning),
                "{key}"
            );
        }
    }

    /// A config with both the former and the current label for one rule:
    /// the current label wins, whatever the map's order.
    #[test]
    fn current_edition_label_wins_over_the_renamed_one() {
        let not_validated =
            || ValidationIssue::from_rule(&xsd::NotValidated, XsdSchema::NoSchema, "x.");
        for (old, new) in [
            ("XSD:unvendored/NotValidated", "XSD:NoSchema/NotValidated"),
            ("XSD:unvendored:*", "XSD:NoSchema:*"),
        ] {
            for (o, n, want) in [
                ("off", "error", Some(Severity::Error)),
                ("error", "warn", Some(Severity::Warning)),
                ("warn", "off", None),
            ] {
                let mut map = serde_json::Map::new();
                map.insert(old.into(), o.into());
                map.insert(new.into(), n.into());
                // Many maps, so differing hash orders are covered.
                for _ in 0..32 {
                    let json: RulesConfig =
                        serde_json::from_value(serde_json::Value::Object(map.clone())).unwrap();
                    assert_eq!(
                        severity(not_validated(), &json),
                        want,
                        "{old}={o}, {new}={n}"
                    );
                }
            }
        }
    }

    #[test]
    fn validate_flags_unknown_keys() {
        let r = rules(&[
            ("source:NotAVariant", RuleSeverity::Off),
            ("Doesnotexist", RuleSeverity::Warn),
            // An edition the rule does not have.
            ("ST2067-3:2026/SegmentDuration", RuleSeverity::Warn),
            ("XSD/*", RuleSeverity::Off),
        ]);
        let w = r.validate();
        assert_eq!(w.len(), 4, "{w:#?}");
        assert_eq!(w[0].key, "Doesnotexist");
        assert_eq!(w[0].reason, RuleValidationReason::MatchesNothing);
        assert_eq!(w[1].reason, RuleValidationReason::MatchesNothing);
        assert!(matches!(
            w[2].reason,
            RuleValidationReason::UnsupportedPattern { .. }
        ));
        assert_eq!(
            w[3].reason,
            RuleValidationReason::UnknownSource {
                variant: "NotAVariant".to_string()
            }
        );
    }

    /// config → file → config gives the same config; the file is stable
    /// (sorted keys), so a download of the same profile is byte-identical.
    #[test]
    fn rules_config_file_round_trips() {
        let r = rules(&[
            ("ST2067-2:2020/FileNotFound", RuleSeverity::Critical),
            ("ST2067-3/SegmentDuration", RuleSeverity::Off),
            ("FileNotFound", RuleSeverity::Info),
            ("ST2067-3:2016:*", RuleSeverity::Warn),
            ("source:XsdLayer", RuleSeverity::Error),
        ]);
        let text = r.to_json();
        assert_eq!(RulesConfig::from_json(&text).unwrap(), r);
        assert_eq!(RulesConfig::from_json_checked(&text).unwrap(), r);
        assert_eq!(RulesConfig::from_json(&text).unwrap().to_json(), text);
        assert!(
            text.starts_with("{\n  \"FileNotFound\": \"info\",\n"),
            "{text}"
        );
        assert!(text.ends_with("}\n"));
        // The serde form reads the same file the same way.
        assert_eq!(serde_json::from_str::<RulesConfig>(&text).unwrap(), r);
        assert_eq!(
            RulesConfig::from_json(&RulesConfig::default().to_json()).unwrap(),
            RulesConfig::default()
        );
    }

    /// The errors the playground shows on import: each names the key and
    /// what is wrong with it.
    #[test]
    fn rules_config_file_errors_are_readable() {
        let err = |text: &str| RulesConfig::from_json_checked(text).unwrap_err();
        assert!(err("{").starts_with("not valid JSON: "), "{}", err("{"));
        assert_eq!(
            err("[]"),
            "a rules config is a JSON object of rule key to severity, got an array"
        );
        assert_eq!(
            err(r#"{"FileNotFound": "fatal"}"#),
            "`FileNotFound`: unknown severity `fatal` (expected one of off, info, warn, error, critical)"
        );
        assert_eq!(
            err(r#"{"FileNotFound": 2}"#),
            "`FileNotFound`: severity must be a string (one of off, info, warn, error, critical), got a number"
        );
        assert_eq!(
            err(r#"{"Doesnotexist": "off", "ST2067-3:2026/SegmentDuration": "warn"}"#),
            "`Doesnotexist` matches no rule, edition or spec\n\
             `ST2067-3:2026/SegmentDuration` matches no rule, edition or spec"
        );
        assert_eq!(
            err(r#"{"source:Nope": "off"}"#),
            "`source:Nope` names unknown source `Nope` (use XsdLayer, ProseRule or EngineInternal)"
        );
        // Unchecked reading keeps unknown keys (the CLI warns and goes on).
        assert_eq!(
            RulesConfig::from_json(r#"{"Doesnotexist": "off"}"#)
                .unwrap()
                .len(),
            1
        );
    }
}
