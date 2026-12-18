//! How imferno is tested: the numbers and tables of the guide page
//! `docs/content/guide/testing.mdx` (and the homepage) as
//! `docs/content/components/testing.json`, from the same data as the
//! reference pages (the rule catalogue, the traceability matrix, the
//! builder's recipes and hostile cases, the fuzz targets). The page's text
//! is hand-written; every number on it comes from this data, which the docs
//! build generates, so the numbers cannot drift.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use imferno_builder::hostile::CASES;
use imferno_builder::rule_cases::{BASE, RULE_MUTATIONS};
use imferno_core::catalogue;
use imferno_core::diagnostics::rule::Spec;
use imferno_core::requirements;

use crate::build_case::{recipe_files, recipes_dir, workspace_root, PRESETS};
use crate::test_scan::Scan;
use crate::traceability;

/// Files on GitHub link here: the recipes of the test packages.
pub const REPO_BLOB: &str = "https://github.com/jpwesselink/imferno/blob/main/";

/// The test package of one rule code: a committed mutation recipe, or a
/// version file with its original (`supplemental/…`).
pub struct TestPackage {
    /// The case name, `mutations/<spec>-<edition>/<rule name>` or
    /// `supplemental/<spec>-<edition>/<rule name>`.
    pub name: String,
    /// Path of the recipe from the workspace root.
    pub path: String,
}

impl TestPackage {
    pub fn url(&self) -> String {
        format!("{REPO_BLOB}{}", self.path)
    }
}

/// Rule code → its test package, from the builder's rule cases: the first
/// entry of a code that has several.
pub fn test_packages() -> BTreeMap<String, TestPackage> {
    let mut out = BTreeMap::new();
    for m in RULE_MUTATIONS {
        let name = m
            .recipe()
            .and_then(|r| r.case_name())
            .unwrap_or_else(|e| panic!("rule case {}: {e}", m.code));
        let path = format!("corpus/recipes/{name}.toml");
        out.entry(m.code.to_string())
            .or_insert(TestPackage { name, path });
    }
    // The rule a version file with its original shows alone, when the
    // case rests on nothing contested.
    for text in imferno_builder::supplemental_cases::SUPPLEMENTAL_CASES {
        let recipe = imferno_builder::Recipe::from_toml(text).expect("a supplemental case parses");
        let Some(code) = imferno_builder::supplemental_cases::covered_rule(&recipe) else {
            continue;
        };
        let name = recipe.case_name().expect("a case name");
        let path = format!("corpus/recipes/{name}.toml");
        out.entry(code).or_insert(TestPackage { name, path });
    }
    out
}

/// Every rule code (a rule in one edition) of `spec`.
fn codes(spec: Spec) -> Vec<String> {
    catalogue::all()
        .filter(|r| r.spec() == spec)
        .flat_map(|r| r.edition_rows().into_iter().filter_map(|e| e.code))
        .collect()
}

/// How many of `spec`'s rule codes have a test package, of how many.
pub(crate) fn package_counts(
    spec: Spec,
    packages: &BTreeMap<String, TestPackage>,
) -> (usize, usize) {
    let codes = codes(spec);
    let with = codes.iter().filter(|c| packages.contains_key(*c)).count();
    (with, codes.len())
}

/// The fuzz targets of `fuzz/Cargo.toml`, and those the nightly job of
/// `.github/workflows/fuzz.yml` runs.
fn fuzz_targets(root: &Path) -> (Vec<String>, Vec<String>) {
    let cargo = std::fs::read_to_string(root.join("fuzz/Cargo.toml")).expect("fuzz/Cargo.toml");
    let mut all = Vec::new();
    let mut in_bin = false;
    for line in cargo.lines().map(str::trim) {
        if line.starts_with('[') {
            in_bin = line == "[[bin]]";
        } else if in_bin {
            if let Some(name) = line.strip_prefix("name = ") {
                all.push(name.trim_matches('"').to_string());
            }
        }
    }
    let yml = std::fs::read_to_string(root.join(".github/workflows/fuzz.yml"))
        .expect(".github/workflows/fuzz.yml");
    let nightly = yml
        .lines()
        .find_map(|l| l.trim().strip_prefix("target: ["))
        .expect("fuzz.yml has a target matrix")
        .trim_end_matches(']')
        .split(',')
        .map(|t| t.trim().to_string())
        .collect();
    (all, nightly)
}

/// The hostile cases the robustness test lists as known bugs (run
/// nightly as a report).
fn known_bugs(root: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(root.join("crates/corpus-tests/tests/robustness.rs"))
        .expect("robustness.rs");
    let start = text.find("const KNOWN_BUGS").expect("KNOWN_BUGS");
    let block = &text[start..];
    let block = &block[..block.find("];").expect("end of KNOWN_BUGS")];
    regex::Regex::new(r#"\(\s*"([^"]+)","#)
        .unwrap()
        .captures_iter(block)
        .map(|c| c[1].to_string())
        .collect()
}

/// The XML schema files imferno carries.
fn schema_files(root: &Path) -> usize {
    std::fs::read_dir(root.join("crates/imferno-core/specs"))
        .expect("crates/imferno-core/specs")
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "xsd"))
        .count()
}

/// Sample packages and their CPLs: the directories under `test-data/`
/// (outside `test-data/generated/`) that hold an Asset Map, and the CPL
/// files in them, as tracked by git.
fn sample_packages(root: &std::path::Path) -> (usize, usize) {
    let out = std::process::Command::new("git")
        .args(["ls-files", "test-data"])
        .current_dir(root)
        .output()
        .expect("git ls-files");
    let files = String::from_utf8_lossy(&out.stdout);
    let mut dirs = BTreeSet::new();
    let mut cpls = 0;
    for f in files
        .lines()
        .filter(|f| !f.starts_with("test-data/generated/"))
    {
        let name = f.rsplit('/').next().unwrap_or(f);
        let upper = name.to_ascii_uppercase();
        if upper.starts_with("ASSETMAP") {
            dirs.insert(
                f.rsplit_once('/')
                    .map(|(d, _)| d.to_string())
                    .unwrap_or_default(),
            );
        }
        if upper.starts_with("CPL") && upper.ends_with(".XML") {
            cpls += 1;
        }
    }
    (dirs.len(), cpls)
}

/// Every number on the page and the homepage.
#[derive(Debug, PartialEq, Eq)]
pub struct Numbers {
    pub rule_codes: usize,
    pub rule_codes_with_package: usize,
    /// Rules in the catalogue (a rule counts once, whatever its editions).
    pub catalogue_rules: usize,
    /// Rules with a sample package for at least one of their editions.
    pub catalogue_rules_with_package: usize,
    /// Public sample IMF packages in `test-data/` (a directory with an
    /// Asset Map), not counting the generated ones.
    pub sample_packages: usize,
    /// CPLs in those sample packages.
    pub sample_cpls: usize,
    pub rule_cases: usize,
    pub presets_clean: usize,
    pub presets_fault: usize,
    pub recipe_files: usize,
    pub hostile: usize,
    pub hostile_heavy: usize,
    pub hostile_valid: usize,
    pub hostile_known_bugs: usize,
    pub fuzz_targets: Vec<String>,
    pub fuzz_nightly: Vec<String>,
    pub requirement_rows: usize,
    pub requirement_editions: usize,
    pub requirement_standards: usize,
    pub requirements_checked: usize,
    pub requirements_tested: usize,
    pub rules: usize,
    pub rules_tested: usize,
    pub schema_files: usize,
    pub schemas: Vec<String>,
    pub codes_verified: usize,
    pub codes_interpreted: usize,
    pub codes_suspect: usize,
}

pub fn numbers(scan: &Scan) -> Numbers {
    let root = workspace_root();
    let packages = test_packages();
    let rows = traceability::rows(scan);
    let totals = traceability::totals(scan, &rows);
    let mut rule_codes = 0;
    let mut with_package = 0;
    let mut verified = 0;
    let mut interpreted = 0;
    let mut suspect = 0;
    let mut schemas = BTreeSet::new();
    let mut catalogue_rules = 0;
    let mut catalogue_rules_with_package = 0;
    for r in catalogue::all() {
        catalogue_rules += 1;
        let mut has_package = false;
        for e in r.edition_rows() {
            let Some(code) = e.code else { continue };
            rule_codes += 1;
            let p = packages.contains_key(&code);
            has_package |= p;
            with_package += usize::from(p);
            verified += usize::from(e.verified);
            suspect += usize::from(e.suspect);
            interpreted += usize::from(e.interpretation.is_some());
            if r.spec() == Spec::Xsd {
                // `XSD:<schema>:<clause>/<Name>`; the codes without a
                // schema (no schema found, a custom one) are left out.
                let parts: Vec<&str> = code.split(':').collect();
                if let [_, schema, _] = parts[..] {
                    schemas.insert(schema.to_string());
                }
            }
        }
        catalogue_rules_with_package += usize::from(has_package);
    }
    let (fuzz_targets, fuzz_nightly) = fuzz_targets(root);
    let editions: usize = requirements::SPECS_COVERED
        .iter()
        .map(|&s| requirements::editions(s).len())
        .sum();
    let fault = PRESETS
        .iter()
        .filter(|(_, _, d)| d.starts_with("mutation:"))
        .count();
    Numbers {
        rule_codes,
        rule_codes_with_package: with_package,
        catalogue_rules,
        catalogue_rules_with_package,
        sample_packages: sample_packages(root).0,
        sample_cpls: sample_packages(root).1,
        rule_cases: RULE_MUTATIONS.len(),
        presets_clean: PRESETS.len() - fault,
        presets_fault: fault,
        recipe_files: recipe_files(&recipes_dir()).len(),
        hostile: CASES.len(),
        hostile_heavy: CASES.iter().filter(|c| c.heavy).count(),
        hostile_valid: CASES.iter().filter(|c| c.valid).count(),
        hostile_known_bugs: known_bugs(root).len(),
        fuzz_targets,
        fuzz_nightly,
        requirement_rows: rows.len(),
        requirement_editions: editions,
        requirement_standards: requirements::SPECS_COVERED.len(),
        requirements_checked: totals.checked,
        requirements_tested: totals.checked_tested,
        rules: totals.rules,
        rules_tested: totals.rules_tested,
        schema_files: schema_files(root),
        schemas: schemas.into_iter().collect(),
        codes_verified: verified,
        codes_interpreted: interpreted,
        codes_suspect: suspect,
    }
}

/// Rule codes with a test package, per standard.
fn packages_table(packages: &BTreeMap<String, TestPackage>) -> Vec<serde_json::Value> {
    catalogue::tables()
        .into_iter()
        .filter_map(|(spec, _)| {
            let (with, all) = package_counts(spec, packages);
            (with > 0).then(|| {
                serde_json::json!({
                    "standard": spec.title(),
                    "link": crate::standards::rule_link(spec, "rules"),
                    "codes": all,
                    "withPackage": with,
                })
            })
        })
        .collect()
}

fn presets_table() -> Vec<serde_json::Value> {
    PRESETS
        .iter()
        .map(|(name, _, what)| {
            let (what, expected) = match what.strip_prefix("mutation: ") {
                Some(w) => (w, "exactly its findings"),
                None => (*what, "no errors"),
            };
            serde_json::json!({ "name": name, "package": crate::html::html(what), "expected": expected })
        })
        .collect()
}

fn hostile_table(known: &BTreeSet<String>) -> Vec<serde_json::Value> {
    CASES
        .iter()
        .map(|c| {
            let runs = if known.contains(c.name) {
                "nightly, known bug"
            } else if c.heavy {
                "nightly"
            } else {
                "every `cargo test`"
            };
            let what = if c.valid {
                format!("{} (valid: must pass)", c.what)
            } else {
                c.what.to_string()
            };
            serde_json::json!({ "name": c.name, "what": crate::html::html(&what), "runs": crate::html::html(runs) })
        })
        .collect()
}

/// The numbers and tables of the testing page (`guide/testing.mdx`), the
/// homepage and the standards page, as `docs/content/components/testing.json`.
pub fn json(scan: &Scan, n: &Numbers) -> String {
    let packages = test_packages();
    let known = known_bugs(workspace_root());
    let base_name = imferno_builder::Recipe::preset(BASE.0, BASE.1)
        .and_then(|r| r.case_name())
        .expect("base preset");
    let example = packages.values().next().expect("at least one test package");
    let rows = traceability::rows(scan);
    let t = traceability::totals(scan, &rows);
    let v = serde_json::json!({
        "ruleCodes": n.rule_codes,
        "ruleCodesWithPackage": n.rule_codes_with_package,
        "rules": n.catalogue_rules,
        "samplePackages": n.sample_packages,
        "sampleCpls": n.sample_cpls,
        "generatedPackages": n.recipe_files,
        "rulesWithPackage": n.catalogue_rules_with_package,
        "hostilePackages": n.hostile,
        "requirementRows": n.requirement_rows,
        "requirementsChecked": n.requirements_checked,
        "requirementsTested": n.requirements_tested,
        "fuzzTargets": n.fuzz_targets.len(),
        "fuzzNightly": n.fuzz_nightly.len(),
        "requirementEditions": n.requirement_editions,
        "requirementStandards": n.requirement_standards,
        "tracedRules": n.rules,
        "tracedRulesTested": n.rules_tested,
        "schemaFiles": n.schema_files,
        "schemas": n.schemas,
        "baseName": base_name,
        "basePreset": BASE.0,
        "presetsClean": n.presets_clean,
        "presetsFault": n.presets_fault,
        "presets": presets_table(),
        "ruleCases": n.rule_cases,
        "example": { "name": example.name, "url": example.url() },
        "packages": packages_table(&packages),
        "hostileValid": n.hostile_valid,
        "hostileLight": CASES.iter().filter(|c| !c.heavy && !known.contains(c.name)).count(),
        "hostileHeavy": CASES.iter().filter(|c| c.heavy && !known.contains(c.name)).count(),
        "hostileKnownBugs": n.hostile_known_bugs,
        "hostile": hostile_table(&known),
        "fuzzTargetNames": n.fuzz_targets,
        "fuzzNightlyNames": n.fuzz_nightly,
        "codesVerified": n.codes_verified,
        "codesInterpreted": n.codes_interpreted,
        "codesSuspect": n.codes_suspect,
        // How to verify, on the standards page.
        "verify": {
            "tests": t.tests,
            "rules": t.rules,
            "rulesTested": t.rules_tested,
            "rulesUntested": t.rules - t.rules_tested,
            "rulesNegativeOnly": t.rules_negative_only,
            "checked": t.checked,
            "checkedTested": t.checked_tested,
            "checkedExplicit": t.checked_explicit,
        },
    });
    serde_json::to_string_pretty(&v).expect("serialise testing.json") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every test package belongs to a catalogue code and its recipe is
    /// committed where the link points.
    #[test]
    fn test_packages_are_committed_catalogue_codes() {
        let all: BTreeSet<String> = catalogue::all()
            .flat_map(|r| r.edition_rows().into_iter().filter_map(|e| e.code))
            .collect();
        let packages = test_packages();
        let mut codes: BTreeSet<String> =
            RULE_MUTATIONS.iter().map(|m| m.code.to_string()).collect();
        codes.extend(
            imferno_builder::supplemental_cases::SUPPLEMENTAL_CASES
                .iter()
                .filter_map(|t| {
                    imferno_builder::supplemental_cases::covered_rule(
                        &imferno_builder::Recipe::from_toml(t).unwrap(),
                    )
                }),
        );
        assert_eq!(packages.len(), codes.len());
        for (code, p) in &packages {
            assert!(all.contains(code), "{code} is not a catalogue code");
            assert!(workspace_root().join(&p.path).is_file(), "{}", p.path);
        }
    }

    /// The fuzz targets the nightly job runs exist.
    #[test]
    fn nightly_fuzz_targets_exist() {
        let (all, nightly) = fuzz_targets(workspace_root());
        assert!(!nightly.is_empty());
        for t in &nightly {
            assert!(all.contains(t), "{t}");
        }
    }

    /// The known bugs the robustness test lists are hostile cases.
    #[test]
    fn known_bugs_are_hostile_cases() {
        for k in known_bugs(workspace_root()) {
            assert!(CASES.iter().any(|c| c.name == k), "{k}");
        }
    }

    /// The data of the testing page carries the computed numbers.
    #[test]
    fn data_has_the_computed_numbers() {
        let scan = crate::test_scan::scan();
        let n = numbers(&scan);
        let v: serde_json::Value = serde_json::from_str(&json(&scan, &n)).unwrap();
        for (k, want) in [
            ("ruleCodes", n.rule_codes),
            ("ruleCodesWithPackage", n.rule_codes_with_package),
            ("hostilePackages", n.hostile),
            ("requirementRows", n.requirement_rows),
        ] {
            assert_eq!(v[k].as_u64(), Some(want as u64), "{k}");
        }
        assert_eq!(v["hostile"].as_array().map(Vec::len), Some(n.hostile));
    }

    /// The page and its data name no other implementation and link to
    /// GitHub only for files of this repository.
    #[test]
    fn page_leaves_out_third_party_names() {
        let scan = Scan::default();
        let page = std::fs::read_to_string(workspace_root().join("docs/content/guide/testing.mdx"))
            .expect("testing.mdx");
        let text = json(&scan, &numbers(&scan)) + &page;
        let lower = text.to_lowercase().replace(REPO_BLOB, "");
        for w in ["imf ug", "user group", "github.com"] {
            assert!(!lower.contains(w), "{w}");
        }
    }
}
