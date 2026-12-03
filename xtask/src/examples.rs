//! The examples of the docs playground: `corpus/recipes/examples.json`,
//! written by `cargo xtask build-case --write-recipes`.
//!
//! Each example is a committed recipe, embedded as TOML so the browser can
//! build the package itself, with the outcome the corpus tests assert for
//! it: a clean preset of `rule_cases::CLEAN_PRESETS` (no errors), or a rule
//! mutation of `rule_cases::RULE_MUTATIONS` (its rule, with its severity).
//!
//! The playground reads only the XML documents of a package, not the MXF
//! Track Files. A case is listed only when that XML-only validation shows
//! its outcome; a rule found only in a Track File is left out.

use std::collections::{BTreeSet, HashMap};

use imferno_builder::rule_cases::{CLEAN_PRESETS, RULE_MUTATIONS};
use imferno_builder::{Imp, Recipe};
use imferno_core::package::{parse_binding_options, validate, OptionScope};
use imferno_core::{Severity, ValidationIssue, ValidationReport};
use serde_json::{json, Value};

use crate::build_case::{recipes_dir, PRESETS};

pub fn examples_path() -> std::path::PathBuf {
    recipes_dir().join("examples.json")
}

/// The XML documents of `files`, validated as the playground does
/// (a missing Track File is informational there).
pub fn playground_report(files: &[(String, Vec<u8>)]) -> ValidationReport {
    let xml: HashMap<String, String> = files
        .iter()
        .filter(|(name, _)| name.to_ascii_lowercase().ends_with(".xml"))
        .map(|(name, bytes)| {
            let text = String::from_utf8(bytes.clone()).expect("XML documents are UTF-8");
            (name.clone(), text)
        })
        .collect();
    let options = parse_binding_options(
        Some(&json!({ "rules": { "FileNotFound": "info" } })),
        OptionScope::InMemory,
    )
    .expect("playground options");
    validate(xml, &options).validation
}

fn findings(report: &ValidationReport) -> impl Iterator<Item = &ValidationIssue> {
    report
        .critical
        .iter()
        .chain(&report.errors)
        .chain(&report.warnings)
        .chain(&report.info)
}

fn codes(report: &ValidationReport) -> BTreeSet<String> {
    findings(report).map(|i| i.code.clone()).collect()
}

fn files_of(recipe: &Recipe) -> Vec<(String, Vec<u8>)> {
    Imp::from_recipe(recipe)
        .unwrap_or_else(|e| panic!("{}: {e}", recipe.name))
        .write_to_memory()
}

/// `ST2067-2:2020:5.3.6/Name` → `ST 2067-2:2020`.
fn standard_of(code: &str) -> String {
    let mut parts = code.split(':');
    let spec = parts.next().unwrap_or_default();
    let edition = parts.next().unwrap_or_default();
    let spec = spec
        .strip_prefix("ST")
        .map_or(spec.to_string(), |n| format!("ST {n}"));
    format!("{spec}:{edition}")
}

/// `MainImageEditRateMismatch` → `Main image edit rate mismatch`; an
/// acronym is in capitals (`UuidNotRfc4122` → `UUID not RFC4122`).
fn words(name: &str) -> String {
    let mut out = Vec::new();
    let mut at = 0;
    for w in imferno_builder::rule_cases::kebab(name).split('-') {
        let original = &name[at..at + w.len()];
        at += w.len();
        let acronym = original.chars().filter(char::is_ascii_uppercase).count() > 1
            || ["uuid", "cpl", "pkl", "rfc4122", "mca", "pcm"].contains(&w);
        out.push(if acronym {
            original.to_ascii_uppercase()
        } else {
            original.to_ascii_lowercase()
        });
    }
    let mut text = out.join(" ");
    if let Some(first) = text.get(..1) {
        text = first.to_ascii_uppercase() + &text[1..];
    }
    text
}

/// The examples, as the JSON the playground reads.
pub fn examples() -> Value {
    let mut out = Vec::new();
    for (name, seed) in CLEAN_PRESETS {
        let recipe = Recipe::preset(name, *seed).unwrap_or_else(|e| panic!("{name}: {e}"));
        let report = playground_report(&files_of(&recipe));
        let clean =
            findings(&report).all(|i| !matches!(i.severity, Severity::Critical | Severity::Error));
        if !clean {
            continue;
        }
        let what = PRESETS
            .iter()
            .find(|(n, _, _)| n == name)
            .map_or(*name, |p| p.2);
        let (standard, title) = what.split_once(": ").unwrap_or(("", what));
        out.push(json!({
            "id": recipe.id().unwrap(),
            "title": title,
            "kind": "preset",
            "standard": standard,
            "expected": Value::Null,
            "recipe": recipe.to_toml(),
        }));
    }

    let mut bases = std::collections::BTreeMap::new();
    for entry in RULE_MUTATIONS {
        let before = bases.entry(entry.base).or_insert_with(|| {
            let base = Recipe::preset(entry.base.0, entry.base.1).unwrap();
            codes(&playground_report(&files_of(&base)))
        });
        let recipe = entry.recipe().unwrap();
        let report = playground_report(&files_of(&recipe));
        let gained: BTreeSet<String> = codes(&report).difference(before).cloned().collect();
        let severities: BTreeSet<String> = findings(&report)
            .filter(|i| i.code == entry.code)
            .map(|i| format!("{:?}", i.severity))
            .collect();
        let shown = gained == BTreeSet::from([entry.code.to_string()])
            && severities == BTreeSet::from([entry.severity.to_string()]);
        if !shown {
            continue;
        }
        let rule = imferno_core::catalogue::find(&entry.rule_id())
            .unwrap_or_else(|| panic!("{} is not a catalogue rule", entry.rule_id()));
        out.push(json!({
            "id": recipe.id().unwrap(),
            "title": words(rule.name()),
            "description": rule.description(),
            "kind": "mutation",
            "standard": standard_of(entry.code),
            "expected": { "code": entry.code, "severity": entry.severity },
            "recipe": recipe.to_toml(),
        }));
    }
    json!({ "format": 1, "examples": out })
}

pub fn examples_text() -> String {
    let mut text = serde_json::to_string_pretty(&examples()).expect("JSON");
    text.push('\n');
    text
}

pub fn write_examples() -> std::path::PathBuf {
    let path = examples_path();
    std::fs::write(&path, examples_text()).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `--write-recipes` gives exactly the committed examples.
    #[test]
    fn examples_json_is_up_to_date() {
        let committed = std::fs::read_to_string(examples_path()).unwrap_or_default();
        assert!(
            committed == examples_text(),
            "corpus/recipes/examples.json is out of date: run cargo xtask build-case --write-recipes"
        );
    }
}
