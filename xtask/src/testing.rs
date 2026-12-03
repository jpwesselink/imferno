//! How imferno is tested: the guide page `docs/docs/guide/testing.md` and
//! its numbers as `docs/docs/components/testing.json` for the homepage,
//! both from the same data as the reference pages (the rule catalogue, the
//! traceability matrix, the builder's recipes and hostile cases, the fuzz
//! targets). Nothing on the page is typed by hand, so the numbers cannot
//! drift: CI regenerates the files and fails when they differ.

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

/// The test package of one rule code: a committed mutation recipe.
pub struct TestPackage {
    /// The case ID, `<rule slug>-<hash>`.
    pub id: String,
    /// Path of the recipe from the workspace root.
    pub path: String,
}

impl TestPackage {
    pub fn url(&self) -> String {
        format!("{REPO_BLOB}{}", self.path)
    }
}

/// Rule code → its test package, from the builder's rule cases.
pub fn test_packages() -> BTreeMap<String, TestPackage> {
    RULE_MUTATIONS
        .iter()
        .map(|m| {
            let id = m
                .recipe()
                .and_then(|r| r.id())
                .unwrap_or_else(|e| panic!("rule case {}: {e}", m.code));
            let path = format!("corpus/recipes/mutations/{}/{id}.toml", m.spec_edition());
            (m.code.to_string(), TestPackage { id, path })
        })
        .collect()
}

/// Every rule code (a rule in one edition) of `spec`.
fn codes(spec: Spec) -> Vec<String> {
    catalogue::all()
        .filter(|r| r.spec() == spec)
        .flat_map(|r| r.edition_rows().into_iter().filter_map(|e| e.code))
        .collect()
}

/// How many of `spec`'s rule codes have a test package, of how many.
fn package_counts(spec: Spec, packages: &BTreeMap<String, TestPackage>) -> (usize, usize) {
    let codes = codes(spec);
    let with = codes.iter().filter(|c| packages.contains_key(*c)).count();
    (with, codes.len())
}

/// The line above a standard's rule tables.
pub fn package_line(spec: Spec) -> String {
    let (with, all) = package_counts(spec, &test_packages());
    let rules = if all == 1 { "rule" } else { "rules" };
    let have = if with == 1 { "has" } else { "have" };
    format!(
        "\nTest packages: {with} of {all} {rules} {have} a test package (counted per edition).\n"
    )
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

/// The numbers the homepage shows (`docs/docs/components/testing.json`).
pub fn json(n: &Numbers) -> String {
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
    });
    serde_json::to_string_pretty(&v).expect("serialise testing.json") + "\n"
}

fn code_list(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!("`{n}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Rule codes with a test package, per standard.
fn packages_table(packages: &BTreeMap<String, TestPackage>) -> String {
    let mut s =
        String::from("| Standard | Rules (per edition) | With a test package |\n|---|---|---|\n");
    for (spec, _) in catalogue::tables() {
        let (with, all) = package_counts(spec, packages);
        if with == 0 {
            continue;
        }
        s.push_str(&format!(
            "| [{}]({}) | {all} | {with} |\n",
            spec.title(),
            crate::standards::rule_link(spec, "rules"),
        ));
    }
    s
}

fn presets_table() -> String {
    let mut s = String::from("| Preset | Package | Expected |\n|---|---|---|\n");
    for (name, _, what) in PRESETS {
        let (what, expected) = match what.strip_prefix("mutation: ") {
            Some(w) => (w, "exactly its findings"),
            None => (*what, "no errors"),
        };
        s.push_str(&format!("| `{name}` | {what} | {expected} |\n"));
    }
    s
}

fn hostile_table(known: &BTreeSet<String>) -> String {
    let mut s = String::from("| Case | What is hostile | Runs |\n|---|---|---|\n");
    for c in CASES {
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
        s.push_str(&format!(
            "| `{}` | {} | {runs} |\n",
            c.name,
            what.replace('|', "\\|")
        ));
    }
    s
}

pub fn page(scan: &Scan) -> String {
    let n = numbers(scan);
    let packages = test_packages();
    let known = known_bugs(workspace_root());
    let base_id = imferno_builder::Recipe::preset(BASE.0, BASE.1)
        .and_then(|r| r.id())
        .expect("base preset");
    let example = packages.values().next().expect("at least one test package");
    format!(
        r#"---
title: How imferno is tested
description: The layers of tests behind imferno, from the requirements of each standard to packages built to break it.
---

# How imferno is tested

imferno is tested in layers: every requirement of a standard is traced to the
rules that check it and to the tests that show those rules fire; small
packages are generated with one known fault each; hostile packages try to
make the validator crash or hang; and fuzzing feeds it random input every
night.

Every number on this page is computed from the repository by
`cargo xtask generate-docs`. CI regenerates the page and fails when it
differs from the committed copy, so the numbers cannot go stale.

## Requirements

Every requirement of every edition of a standard with a requirement list is
one row in a traceability matrix: standard, edition, clause, requirement, the
rules that check it, and the tests of those rules.

- {rows} requirement rows, for {editions} editions of {standards} standards.
- {checked} requirements are checked by rules. For {tested} of them, each of
  their rules has a test that asserts the rule fires. A test that only shows a
  rule stays silent does not count.
- {rules_tested} of the {rules} rules have such a test. The rest are listed in
  `xtask/known-untested.txt`, which may only shrink.

The counts are per edition: a test that names a rule in another edition does
not count for this one. The standards' pages give the numbers per edition;
[How to verify](/reference/standards#how-to-verify) explains what is counted.
The matrix itself: <a href="../traceability.json">traceability.json</a> and
<a href="../traceability.csv">traceability.csv</a>.

## XML schemas

The XML documents of a package are checked against the XML schema of their
standard and edition, where imferno has it. Schema findings have their own `XSD` codes, listed under
[imferno checks](/reference/requirements/imferno-checks). imferno carries
{schema_files} schema files in `crates/imferno-core/specs`; a weekly job
compares them with the published copies.

The schemas checked, by the name their findings give: {schemas}.

## Test packages

The builder (`crates/imferno-builder`) writes small, complete IMF packages:
Asset Map, Packing List, CPL and MXF Track Files. Each package comes from a
recipe, a short TOML file. The same recipe gives the same bytes every time,
and the recipe's hash is part of its case ID (`{base_id}`), so any case can be
rebuilt from its ID alone. The {recipe_files} recipes are committed under
`corpus/recipes/`; a test checks that they match what the builder writes.

**Presets.** {presets_clean} presets, one or more per application edition,
must validate without errors. {presets_fault} variants of them each change one
thing and must give exactly the findings expected.

{presets_table}
**One fault, one rule.** {rule_cases} rule cases each start from the
`{base}` preset and change exactly one thing. Each must raise exactly its
rule, with its severity, and nothing else. {pkg_rules} of the {all_rules}
checks have such a sample package ({with_package} of the {codes} rule codes,
counting each edition of a check separately). More are added with every
release: first the checks on CPL, Packing List and Asset Map XML, then the
MXF header metadata items, then the package kinds the builder cannot make yet.
The Rules section of each standard's page links the package, for example
[`{example_id}`]({example_url}).

{packages_table}
## Hostile packages

{hostile} packages are built to hurt a validator: lengths that point past the
end of a file, partition chains that loop, very large or deeply nested XML,
entity expansion, paths that climb out of the package, empty and very large
files. Each is validated in a separate process with a limit on CPU time and
memory. It must finish within the limits without crashing, and report an
error or say that it could not validate everything: never a clean pass.
{hostile_valid} of them are valid packages that are hostile only by their
size; those must pass cleanly.

{hostile_light} run with every `cargo test`. {hostile_heavy} heavy ones run
every night in a release build. {hostile_known} cases that still fail are
listed in the test with the reason; they run every night as a report until
they are fixed.

{hostile_table}
## Fuzzing

There are {fuzz_count} fuzz targets in `fuzz/`: {fuzz_all}. Every night,
{nightly_count} of them ({fuzz_nightly}) run against a corpus that grows from
run to run, seeded with packages, Track Files and XML documents from the
builder. A pull request that changes the validator replays the committed
seeds of those targets once. An input that made a target crash is kept as a
seed once the crash is fixed, so every such pull request checks it again.

## Editions and interpretations

Rules are edition-exact. Each rule lists, per edition of its standard, the
clause it comes from, or that the edition does not contain it. A finding's
code names the edition that was applied, for example
`ST2067-3:2016:7.2/SegmentDuration`. There are {codes} rule codes, one per
rule and edition; {verified} of them have been checked against that edition's
text (marked `✓` in the Rules sections).

Where a standard is unclear, or two clauses contradict each other, the rule
records an interpretation: what imferno does and why. It is shown as
"Interpretation" under the rule in the Rules section of the standard's page,
for example [ST 2067-2](/reference/requirements/st2067-2#rules).
{interpreted} rule codes carry one. {suspect} clauses known or suspected to be
wrong are marked `†` until they are corrected.

## Reproduce

```sh
cargo xtask build-case --list                  # every case ID
cargo xtask build-case {example_id} --validate # build one package into test-data/generated/ and validate it
cargo xtask build-case --all --validate        # every case
cargo test                                     # every test, with the light hostile packages
cargo test --release -p corpus-tests --test robustness -- --ignored hostile_cases_heavy
cargo xtask generate-docs                      # regenerate this page and the reference pages
```
"#,
        rows = n.requirement_rows,
        editions = n.requirement_editions,
        standards = n.requirement_standards,
        checked = n.requirements_checked,
        tested = n.requirements_tested,
        rules_tested = n.rules_tested,
        rules = n.rules,
        schema_files = n.schema_files,
        schemas = code_list(&n.schemas),
        recipe_files = n.recipe_files,
        presets_clean = n.presets_clean,
        presets_fault = n.presets_fault,
        presets_table = presets_table(),
        rule_cases = n.rule_cases,
        base = BASE.0,
        with_package = n.rule_codes_with_package,
        codes = n.rule_codes,
        pkg_rules = n.catalogue_rules_with_package,
        all_rules = n.catalogue_rules,
        example_id = example.id,
        example_url = example.url(),
        packages_table = packages_table(&packages),
        hostile = n.hostile,
        hostile_valid = n.hostile_valid,
        hostile_light = CASES
            .iter()
            .filter(|c| !c.heavy && !known.contains(c.name))
            .count(),
        hostile_heavy = CASES
            .iter()
            .filter(|c| c.heavy && !known.contains(c.name))
            .count(),
        hostile_known = n.hostile_known_bugs,
        hostile_table = hostile_table(&known),
        fuzz_count = n.fuzz_targets.len(),
        fuzz_all = code_list(&n.fuzz_targets),
        nightly_count = n.fuzz_nightly.len(),
        fuzz_nightly = code_list(&n.fuzz_nightly),
        verified = n.codes_verified,
        interpreted = n.codes_interpreted,
        suspect = n.codes_suspect,
    )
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
        assert_eq!(packages.len(), RULE_MUTATIONS.len(), "a code twice");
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

    /// The numbers on the committed testing page and homepage data are the
    /// computed ones.
    #[test]
    fn committed_numbers_are_computed() {
        let scan = crate::test_scan::scan();
        let n = numbers(&scan);
        let root = workspace_root();
        let committed: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(root.join("docs/docs/components/testing.json"))
                .expect("testing.json"),
        )
        .unwrap();
        let computed: serde_json::Value = serde_json::from_str(&json(&n)).unwrap();
        assert_eq!(
            committed, computed,
            "run cargo xtask generate-docs and commit the result"
        );
        let page_text =
            std::fs::read_to_string(root.join("docs/docs/guide/testing.md")).expect("testing.md");
        assert_eq!(
            page_text,
            page(&scan),
            "run cargo xtask generate-docs and commit the result"
        );
        for k in [
            n.rule_codes,
            n.rule_codes_with_package,
            n.hostile,
            n.requirement_rows,
        ] {
            assert!(page_text.contains(&k.to_string()), "{k}");
        }
    }

    /// The page names no other implementation and links to GitHub only for
    /// files of this repository.
    #[test]
    fn page_leaves_out_third_party_names() {
        let lower = page(&Scan::default()).to_lowercase().replace(REPO_BLOB, "");
        for w in ["imf ug", "user group", "github.com"] {
            assert!(!lower.contains(w), "{w}");
        }
    }
}
