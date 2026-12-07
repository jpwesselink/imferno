//! The examples of the docs playground: `corpus/recipes/examples.json`,
//! written by `cargo xtask build-case --write-recipes`.
//!
//! Each committed recipe is an example, with the outcome the corpus tests
//! assert for it: a valid preset (no errors), or a package with one fault,
//! a preset of `rule_cases::PRESET_FAULTS` or a rule mutation of
//! `rule_cases::RULE_MUTATIONS` (its rule, with its severity). The browser
//! builds the package from the committed recipe of the same case name
//! (`imferno-examples-wasm` embeds them).
//!
//! The playground validates an example as it validates a dropped package
//! folder: the XML documents and every file of the package (asset
//! presence and size, the MXF checks), with the hashes verified. The
//! outcome of each example is checked here in that same way, and in the
//! browser build by `crates/imferno-wasm/test/examples.test.js`.

use std::collections::{BTreeSet, HashMap};

use imferno_builder::rule_cases::{
    CLEAN_PRESETS, ENCRYPTED_PRESETS, IAB_PRESETS, OPL_PRESETS, PLUGIN_PRESETS, PRESET_FAULTS,
    RULE_MUTATIONS, UNPLAYED_PRESETS,
};
use imferno_builder::{Imp, Recipe};
use imferno_core::package::{parse_binding_options, validate_package, OptionScope};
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

/// The package `files` of example `id` (a case name), validated as the
/// playground validates it (`validatePackage` with the package files, in a worker): in the
/// folder `<id>/`, every file given by random access, the default rules of
/// a package folder, and the hashes verified.
pub fn playground_report(id: &str, files: &[(String, Vec<u8>)]) -> ValidationReport {
    // The playground names a file `<id>/<name>`; `validatePackage`
    // gives the validator each key from the root, `/<id>/<name>`, as this
    // does (a path that is not absolute has no package root).
    let path = |name: &str| absolute(&format!("{id}/{name}"));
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
    with_package_files(package, || validate_package(xml, &options).validation).0
}

/// A file key as `validatePackage` (with the package files) gives it to the validator: from
/// the root.
fn absolute(key: &str) -> String {
    if key.starts_with('/') {
        key.to_string()
    } else {
        format!("/{key}")
    }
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

/// The abbreviations a rule name may spell in lowercase (`KagSizeNotOne`),
/// written in capitals in a title.
const ACRONYMS: &[&str] = &[
    "aces", "ca", "cdp", "cll", "cpl", "crl", "dm", "dn", "ht", "iab", "id", "imsc", "irv", "isxd",
    "j2c", "j2k", "jpeg2000", "kag", "mca", "mic", "mime", "mxf", "opl", "pcm", "pkl", "png",
    "rfc4122", "rfc5646", "rgba", "rip", "scm", "tiff", "uid", "ul", "uri", "utf8", "uuid", "x509",
    "xml",
];

/// `MainImageEditRateMismatch` → `Main image edit rate mismatch`; an
/// abbreviation is in capitals (`UuidNotRfc4122` → `UUID not RFC4122`,
/// `TrackIdsNotUnique` → `Track IDs not unique`).
fn words(name: &str) -> String {
    let mut out = Vec::new();
    let mut at = 0;
    for w in imferno_builder::rule_cases::kebab(name).split('-') {
        let original = &name[at..at + w.len()];
        at += w.len();
        let plural = w
            .strip_suffix('s')
            .filter(|singular| ACRONYMS.contains(singular));
        out.push(if let Some(singular) = plural {
            format!("{}s", singular.to_ascii_uppercase())
        } else if original.chars().filter(char::is_ascii_uppercase).count() > 1
            || ACRONYMS.contains(&w)
        {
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

/// Whether `report` adds exactly the finding `code` to `base`, loses none
/// of `base`, and gives `code` only with `severity`.
fn adds_exactly(
    report: &ValidationReport,
    base: &BTreeSet<String>,
    code: &str,
    severity: &str,
    also: &[&str],
) -> bool {
    let after = codes(report);
    let gained: BTreeSet<String> = after.difference(base).cloned().collect();
    let lost = base.difference(&after).next().is_some();
    let severities: BTreeSet<String> = findings(report)
        .filter(|i| i.code == code)
        .map(|i| format!("{:?}", i.severity))
        .collect();
    let want: BTreeSet<String> = std::iter::once(code)
        .chain(also.iter().copied())
        .map(str::to_string)
        .collect();
    gained == want && !lost && severities == BTreeSet::from([severity.to_string()])
}

fn report_of(recipe: &Recipe) -> ValidationReport {
    playground_report(&recipe.case_name().unwrap(), &files_of(recipe))
}

/// `text` with a capital first letter.
fn capital(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// The catalogue rule of finding `code`.
fn rule_of(code: &str) -> &'static dyn imferno_core::diagnostics::rule::AnyRule {
    let (spec, name) = code.rsplit_once('/').expect("code has a name");
    let spec = spec.split(':').next().expect("code has a spec");
    imferno_core::catalogue::find(&format!("{spec}/{name}"))
        .unwrap_or_else(|| panic!("{code} is not a catalogue rule"))
}

/// The example of a package with one fault: `code` with `severity`, built
/// by changing one thing of the package `base` (a case name).
fn fault(recipe: &Recipe, code: &str, severity: &str, title: String, base: &str) -> Value {
    fault_with(recipe, code, severity, title, base, &[])
}

/// [`fault`] whose rule comes with the findings `also` (see
/// `imferno_builder::rule_cases::COMPANIONS`).
fn fault_with(
    recipe: &Recipe,
    code: &str,
    severity: &str,
    title: String,
    base: &str,
    also: &[&str],
) -> Value {
    let expected = if also.is_empty() {
        json!({ "code": code, "severity": severity })
    } else {
        json!({ "code": code, "severity": severity, "also": also })
    };
    json!({
        "name": recipe.case_name().unwrap(),
        "title": title,
        "description": recipe.description,
        "rule": rule_of(code).description(),
        "kind": "mutation",
        "standard": standard_of(code),
        "base": base,
        "expected": expected,
    })
}

/// What a rule mutation changes, for its title when its rule has more than
/// one: the item of its first target (`cpl/0/MCATagName` → `MCATagName`).
fn changed_item(entry: &imferno_builder::rule_cases::RuleMutation) -> String {
    // An entry with a name of its own says in it what sets it apart
    // (`uuid-not-rfc4122-mca-link-id`: "mca link id").
    if let Some(rest) = entry
        .name
        .and_then(|n| n.strip_prefix(entry.slug().as_str()))
        .and_then(|r| r.strip_prefix('-'))
    {
        return rest.replace('-', " ");
    }
    let (target, _) = entry.mutations.first().expect("a mutation");
    let last = target.rsplit('/').next().unwrap_or(target);
    let item = last.split('#').next().unwrap_or(last);
    // Entries of one rule that change the same item on different presets
    // (the Id of a sidecar file, of the README) differ by their preset.
    if entry.base == imferno_builder::rule_cases::BASE {
        item.to_string()
    } else {
        format!("{item}, preset {}", entry.base.0)
    }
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
        ENCRYPTED_PRESETS,
        UNPLAYED_PRESETS,
    ]
    .concat();
    let base = |(name, seed): (&str, u64)| codes(&report_of(&Recipe::preset(name, seed).unwrap()));
    let base_codes = base(imferno_builder::rule_cases::BASE);
    let base_id =
        |(name, seed): (&str, u64)| Recipe::preset(name, seed).unwrap().case_name().unwrap();
    // The presets of `PRESET_FAULTS` whose rule also has a rule mutation:
    // the same change of the same base, only the case name differs, which
    // the titles say.
    let both = |code: &str| RULE_MUTATIONS.iter().any(|m| m.code == code);
    let preset_of = |code: &str| {
        PRESET_FAULTS
            .iter()
            .find(|(_, _, f)| f.is_some_and(|(c, _)| c == code))
            .map(|(name, _, _)| *name)
    };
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
        let id = recipe.case_name().unwrap();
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
                if !adds_exactly(&report, &base_codes, code, severity, &[]) {
                    wrong.push(format!("{id}: {code} ({severity}) not shown"));
                }
                let mut title = capital(title);
                if both(code) {
                    title = format!("{title} (preset {})", recipe.name);
                }
                let base = base_id(imferno_builder::rule_cases::BASE);
                out.push(fault(&recipe, code, severity, title, &base));
            }
            // An allowed change of the base preset: the findings of the
            // base, no more and no fewer.
            Some((_, _, None)) => {
                if codes(&report) != base_codes {
                    wrong.push(format!("{id}: findings differ from the base preset"));
                }
                out.push(json!({
                    "name": id,
                    "title": capital(title),
                    "description": recipe.description,
                    "kind": "preset",
                    "standard": standard,
                    "expected": Value::Null,
                }));
            }
            _ => {
                let listed = recipe.name == "app2e-two-editions"
                    || valid.contains(&(recipe.name.as_str(), recipe.seed));
                assert!(listed, "preset {} is in no list of rule_cases", recipe.name);
                if !clean(&report) {
                    wrong.push(format!("{id}: not clean"));
                }
                out.push(json!({
                    "name": id,
                    "title": capital(title),
                    "description": recipe.description,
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
        if !adds_exactly(
            &report_of(&recipe),
            before,
            entry.code,
            entry.severity,
            entry.companions(),
        ) {
            wrong.push(format!(
                "{}: {} ({}) not shown",
                recipe.case_name().unwrap(),
                entry.code,
                entry.severity
            ));
        }
        let mut title = words(rule_of(entry.code).name());
        if let Some(preset) = preset_of(entry.code) {
            title = format!("{title} (rule case; same package as preset {preset})");
        } else if RULE_MUTATIONS
            .iter()
            .filter(|m| m.code == entry.code)
            .count()
            > 1
        {
            title = format!("{title} (changed: {})", changed_item(entry));
        }
        out.push(fault_with(
            &recipe,
            entry.code,
            entry.severity,
            title,
            &base_id(entry.base),
            entry.companions(),
        ));
    }
    let ids: BTreeSet<&str> = out.iter().filter_map(|e| e["name"].as_str()).collect();
    for e in &out {
        if let Some(base) = e["base"].as_str() {
            if !ids.contains(base) {
                wrong.push(format!("{}: base {base} is not an example", e["name"]));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "examples whose outcome the playground does not show:\n{}",
        wrong.join("\n")
    );
    json!({ "format": 2, "examples": out })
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

    /// A rule name in words, its abbreviations in capitals.
    #[test]
    fn words_spell_abbreviations_in_capitals() {
        for (name, text) in [
            ("KagSizeNotOne", "KAG size not one"),
            ("GenerationIdMissing", "Generation ID missing"),
            ("TrackIdsNotUnique", "Track IDs not unique"),
            ("UuidNotRfc4122", "UUID not RFC4122"),
            ("MCATagNameMissing", "MCA tag name missing"),
            ("PklXmlMalformed", "PKL XML malformed"),
            ("RipMissing", "RIP missing"),
            ("MainImageEditRateMismatch", "Main image edit rate mismatch"),
            ("IsxdUlNotMxf", "ISXD UL not MXF"),
        ] {
            assert_eq!(words(name), text, "{name}");
        }
    }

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
            .map(|e| e["name"].as_str().unwrap().to_string())
            .collect();
        ids.sort();
        // Every case but the packages on several volumes, the version files
        // with their original (two packages, one validated with the other)
        // and the showcase presets (essence too large for the browser
        // build), which the playground does not offer as examples.
        let recipes: Vec<String> = imferno_builder::case_names(recipes_dir())
            .into_iter()
            .filter(|n| {
                !n.starts_with("volumes/")
                    && !n.starts_with("supplemental/")
                    && !n.starts_with("showcase/")
            })
            .collect();
        assert_eq!(ids, recipes);
    }
}
