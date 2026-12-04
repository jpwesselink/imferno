//! The examples of the docs playground: `corpus/recipes/examples.json`,
//! written by `cargo xtask build-case --write-recipes`.
//!
//! Each committed recipe is an example, with the outcome the corpus tests
//! assert for it: a valid preset (no errors), or a package with one fault,
//! a preset of `rule_cases::PRESET_FAULTS` or a rule mutation of
//! `rule_cases::RULE_MUTATIONS` (its rule, with its severity). The browser
//! builds the package from the committed recipe of the same case ID
//! (`imferno-examples-wasm` embeds them).
//!
//! The playground validates an example as it validates a dropped package
//! folder: the XML documents and every file of the package (asset
//! presence and size, the MXF checks), with the hashes verified. The
//! outcome of each example is checked here in that same way, and in the
//! browser build by `crates/imferno-wasm/test/examples.test.js`.

use std::collections::{BTreeSet, HashMap};

use imferno_builder::rule_cases::{
    CLEAN_PRESETS, IAB_PRESETS, OPL_PRESETS, PLUGIN_PRESETS, PRESET_FAULTS, RULE_MUTATIONS,
    UNPLAYED_PRESETS,
};
use imferno_builder::{Imp, Recipe};
use imferno_core::package::{parse_binding_options, validate, OptionScope};
use imferno_core::storage::package_files::{with_package_files, PackageFiles, RandomAccessFile};
use imferno_core::{Severity, ValidationIssue, ValidationReport};
use serde_json::{json, Value};

use crate::build_case::{recipes_dir, PRESETS, TWO_EDITIONS};

pub fn examples_path() -> std::path::PathBuf {
    recipes_dir().join("examples.json")
}

/// A package file in memory.
struct Mem(Vec<u8>);

impl RandomAccessFile for Mem {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        let at = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(self.0.len());
        let n = buf.len().min(self.0.len() - at);
        buf[..n].copy_from_slice(&self.0[at..at + n]);
        Ok(n)
    }
}

/// The package `files` of example `id`, validated as the playground
/// validates it (`validatePackageFiles` in a worker): in the folder
/// `/<id>/`, every file given by random access, the default rules of a
/// package folder, and the hashes verified.
pub fn playground_report(id: &str, files: &[(String, Vec<u8>)]) -> ValidationReport {
    let path = |name: &str| format!("/{id}/{name}");
    let xml: HashMap<String, String> = files
        .iter()
        .filter(|(name, _)| !name.contains('/') && name.to_ascii_lowercase().ends_with(".xml"))
        .map(|(name, bytes)| {
            let text = String::from_utf8(bytes.clone()).expect("XML documents are UTF-8");
            (path(name), text)
        })
        .collect();
    let mut package = PackageFiles::new();
    for (name, bytes) in files {
        package.insert(path(name), Box::new(Mem(bytes.clone())));
    }
    let options = parse_binding_options(
        Some(&json!({ "rules": {}, "skipHashes": false })),
        OptionScope::Path,
    )
    .expect("playground options");
    with_package_files(package, || validate(xml, &options).validation).0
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

/// Whether `report` has no Error and no Critical finding.
fn clean(report: &ValidationReport) -> bool {
    findings(report).all(|i| !matches!(i.severity, Severity::Critical | Severity::Error))
}

/// Whether `report` adds exactly the finding `code` to `base`, and gives it
/// only with `severity`.
fn adds_exactly(
    report: &ValidationReport,
    base: &BTreeSet<String>,
    code: &str,
    severity: &str,
) -> bool {
    let gained: BTreeSet<String> = codes(report).difference(base).cloned().collect();
    let severities: BTreeSet<String> = findings(report)
        .filter(|i| i.code == code)
        .map(|i| format!("{:?}", i.severity))
        .collect();
    gained == BTreeSet::from([code.to_string()])
        && severities == BTreeSet::from([severity.to_string()])
}

fn report_of(recipe: &Recipe) -> ValidationReport {
    playground_report(&recipe.id().unwrap(), &files_of(recipe))
}

/// `text` with a capital first letter.
fn capital(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// The example of a package with one fault: `code` with `severity`. Its
/// title is `title`, else the name of the rule.
fn fault(recipe: &Recipe, code: &str, severity: &str, title: Option<&str>) -> Value {
    let (spec, name) = code.rsplit_once('/').expect("code has a name");
    let spec = spec.split(':').next().expect("code has a spec");
    let rule = imferno_core::catalogue::find(&format!("{spec}/{name}"))
        .unwrap_or_else(|| panic!("{code} is not a catalogue rule"));
    json!({
        "id": recipe.id().unwrap(),
        "title": title.map_or_else(|| words(rule.name()), capital),
        "description": rule.description(),
        "kind": "mutation",
        "standard": standard_of(code),
        "expected": { "code": code, "severity": severity },
    })
}

/// The examples, as the JSON the playground reads: every committed recipe
/// (see [`crate::build_case::generated_recipes`]). A case whose outcome the
/// playground does not show panics, naming it.
pub fn examples() -> Value {
    let mut out = Vec::new();
    let mut wrong = Vec::new();

    // The presets: valid packages, and those that change one thing of the
    // base preset.
    let valid: Vec<(&str, u64)> = [
        CLEAN_PRESETS,
        IAB_PRESETS,
        OPL_PRESETS,
        PLUGIN_PRESETS,
        UNPLAYED_PRESETS,
    ]
    .concat();
    let base = |(name, seed): (&str, u64)| codes(&report_of(&Recipe::preset(name, seed).unwrap()));
    let base_codes = base(imferno_builder::rule_cases::BASE);
    let mut presets: Vec<(Recipe, &str)> = PRESETS
        .iter()
        .map(|(name, seed, what)| {
            let r = Recipe::preset(name, *seed).unwrap_or_else(|e| panic!("{name}: {e}"));
            (r, *what)
        })
        .collect();
    presets.push((
        Recipe::from_toml(TWO_EDITIONS).expect("the two-CPL example parses"),
        "App #2E 2023 and 2026: two CPLs sharing one picture Track File",
    ));
    for (recipe, what) in presets {
        let id = recipe.id().unwrap();
        let report = report_of(&recipe);
        // A preset of `PRESET_FAULTS` changes one thing of the App #2E 2020
        // base preset.
        let what = what.replace("mutation: ", "App #2E 2020: ");
        let (standard, title) = what.split_once(": ").unwrap_or(("", &what));
        let fault_of = PRESET_FAULTS
            .iter()
            .find(|(n, s, _)| *n == recipe.name && *s == recipe.seed);
        match fault_of {
            Some((_, _, Some((code, severity)))) => {
                if !adds_exactly(&report, &base_codes, code, severity) {
                    wrong.push(format!("{id}: {code} ({severity}) not shown"));
                }
                out.push(fault(&recipe, code, severity, Some(title)));
            }
            _ => {
                let listed = fault_of.is_some()
                    || recipe.name == "app2e-two-editions"
                    || valid.contains(&(recipe.name.as_str(), recipe.seed));
                assert!(listed, "preset {} is in no list of rule_cases", recipe.name);
                if !clean(&report) {
                    wrong.push(format!("{id}: not clean"));
                }
                out.push(json!({
                    "id": id,
                    "title": capital(title),
                    "kind": "preset",
                    "standard": standard,
                    "expected": Value::Null,
                }));
            }
        }
    }

    // One fault per rule.
    let mut bases = std::collections::BTreeMap::new();
    for entry in RULE_MUTATIONS {
        let before = bases.entry(entry.base).or_insert_with(|| base(entry.base));
        let recipe = entry.recipe().unwrap();
        if !adds_exactly(&report_of(&recipe), before, entry.code, entry.severity) {
            wrong.push(format!(
                "{}: {} ({}) not shown",
                recipe.id().unwrap(),
                entry.code,
                entry.severity
            ));
        }
        out.push(fault(&recipe, entry.code, entry.severity, None));
    }
    assert!(
        wrong.is_empty(),
        "examples whose outcome the playground does not show:\n{}",
        wrong.join("\n")
    );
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

    /// Every committed recipe is an example, once.
    #[test]
    fn every_recipe_is_an_example() {
        let index: Value =
            serde_json::from_str(&std::fs::read_to_string(examples_path()).unwrap()).unwrap();
        let mut ids: Vec<String> = index["examples"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap().to_string())
            .collect();
        ids.sort();
        let mut recipes: Vec<String> = crate::build_case::recipe_files(&recipes_dir())
            .iter()
            .map(|p| p.file_stem().unwrap().to_string_lossy().to_string())
            .collect();
        recipes.sort();
        assert_eq!(ids, recipes);
    }
}
