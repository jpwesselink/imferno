//! `cargo xtask build-case`: write the packages of imferno-builder recipes
//! to disk, to open them or drop them into the playground.
//!
//! A case is a recipe (`case.toml`), named by its path under
//! `corpus/recipes/` without `.toml`: one per built-in preset of
//! [`PRESETS`] and [`TWO_EDITIONS`] in `presets/`
//! (`presets/app2e2020-base`), and one per entry of the rule mutation
//! table in `mutations/<spec>-<edition>/<rule name>`
//! (`mutations/st2067-2-2020/active-area-outside-display`, see
//! `imferno_builder::rule_cases`), all written by `--write-recipes`. A case
//! is found by its full name, or by its last part when no other case ends
//! the same way.
//!
//! Packages are written to `<out>/<case name>/`, the same tree as the
//! recipes. A rebuild replaces the package in place, and `--all` removes
//! the packages under `<out>` whose case is gone: only folders that are
//! packages this command wrote (see [`is_built_package`]).
//!
//! `--write-recipes` also writes the playground examples
//! (`corpus/recipes/examples.json`, see `crate::examples`).
//!
//! `--fuzz-seeds` writes small builder outputs into the corpus directories
//! of the fuzz targets (`fuzz/corpus/<target>/`, see `fuzz_seeds`).

use std::path::{Path, PathBuf};

use imferno_builder::{build_case, case_names, find_recipe, matching_cases, Imp, Recipe};
use imferno_core::package::{read_dir, Imferno, ValidationOptions};

/// The built-in presets: name, seed, what the package is.
pub const PRESETS: &[(&str, u64, &str)] = &[
    (
        "app2v2013-base",
        1,
        "App #2 2013: HD picture, stereo PCM, timed text",
    ),
    (
        "app2v2016-base",
        2,
        "App #2 2016: HD picture, stereo PCM, timed text",
    ),
    (
        "app2v2016-rgb",
        2,
        "App #2 2016: RGB picture",
    ),
    (
        "app2e2014-base",
        3,
        "App #2E 2014: HD picture, stereo PCM, timed text",
    ),
    (
        "app2e2016-rgb-p25",
        4,
        "App #2E 2016: RGB picture at 25 fps",
    ),
    (
        "app2e2020-base",
        5,
        "App #2E 2020: HD picture, stereo PCM, timed text",
    ),
    (
        "app2e2020-uhd-b12-pcm51",
        6,
        "App #2E 2020: UHD 12-bit picture, 5.1 PCM",
    ),
    (
        "app2e2020-ycc-p5994",
        7,
        "App #2E 2020: YCbCr picture at 59.94 fps",
    ),
    (
        "app2e2023-base",
        8,
        "App #2E 2023: HD picture, stereo PCM, timed text",
    ),
    ("app2e2023-uhd-ht", 9, "App #2E 2023: UHD HTJ2K picture"),
    (
        "app2e2026-base",
        10,
        "App #2E 2026: HD picture, stereo PCM, timed text",
    ),
    (
        "app2e2026-b12-ht-nott",
        11,
        "App #2E 2026: 12-bit HTJ2K picture, no timed text",
    ),
    (
        "app2e2020-opl",
        12,
        "App #2E 2020: Output Profile List with image macros and audio routing",
    ),
    (
        "app2e2020-scm",
        13,
        "App #2E 2020: Sidecar Composition Map with one sidecar asset",
    ),
    (
        "app2v2013-opl",
        14,
        "App #2 2013: Output Profile List with image macros and audio routing",
    ),
    (
        "app2e2020-isxd",
        15,
        "App #2E 2020: ISXD Track File of XML documents (ST 2067-202)",
    ),
    (
        "app2e2020-iab",
        16,
        "App #2E 2020: IAB Track File, checked against ST 2067-201:2026",
    ),
    (
        "app2e2016-iab",
        17,
        "App #2E 2016: IAB Track File, checked against ST 2067-201:2019",
    ),
    (
        "app2e2020-sadm",
        18,
        "App #2E 2020: MGA S-ADM Track File in Operational Mode A (ST 2067-203:2023)",
    ),
    (
        "app2e2020-sadm-sadm2",
        21,
        "App #2E 2020: an S-ADM Virtual Track of two MGA S-ADM Track Files",
    ),
    (
        "app2e2026-adm",
        19,
        "App #2E 2026: ADM Audio Track File in Operational Mode A (ST 2067-204:2026-05)",
    ),
    (
        "app2e2026-adm-adm2",
        22,
        "App #2E 2026: an ADM Audio Virtual Track of two ADM Audio Track Files",
    ),
    (
        "app5v2018-base",
        20,
        "App #5 2018: ACES Image Track File with a PNG Target Frame (ST 2067-50, ST 2065-5)",
    ),
    (
        "app5v2018-picture2",
        23,
        "App #5 2018: a Main Image Virtual Track of two ACES Image Track Files",
    ),
    (
        "app2e2020-signed-cpl",
        24,
        "App #2E 2020: the CPL signed (TEST-ONLY keys and certificates)",
    ),
    (
        "app2e2020-signed-pkl",
        24,
        "App #2E 2020: the Packing List signed (TEST-ONLY keys and certificates)",
    ),
    (
        "app2e2020-signed-cpl-signed-pkl",
        24,
        "App #2E 2020: the CPL and the Packing List signed (TEST-ONLY keys and certificates)",
    ),
    (
        "app2e2020-scm-signed-scm",
        24,
        "App #2E 2020: a signed Sidecar Composition Map (TEST-ONLY keys and certificates)",
    ),
    (
        "app2e2020-encrypted",
        28,
        "App #2E 2020: the picture encrypted (ST 429-6, AES-128 with a TEST-ONLY key)",
    ),
    (
        "app2e2020-integrity",
        28,
        "App #2E 2020: the picture with frame integrity MICs (ST 2067-2 §5.2.4)",
    ),
    (
        "app2e2020-isxd-isxd2",
        29,
        "App #2E 2020: an ISXD Virtual Track of two ISXD Track Files",
    ),
    (
        "app2e2020-iab-iab2",
        30,
        "App #2E 2020: an IAB Virtual Track of two IAB Track Files",
    ),
    (
        "app2e2020-picture2",
        31,
        "App #2E 2020: a Main Image Virtual Track of two picture Track Files",
    ),
    (
        "app2v2016-picture2",
        32,
        "App #2 2016: a Main Image Virtual Track of two picture Track Files",
    ),
    (
        "app2e2020-stereo",
        33,
        "App #2E 2020: a stereoscopic Main Image (ST 2067-2 Annex C)",
    ),
    (
        "app2e2020-anc",
        34,
        "App #2E 2020: an Ancillary Data Track File of ST 436-1 ANC data (ST 2067-2 §5.5)",
    ),
    (
        "app2e2020-cdp",
        35,
        "App #2E 2020: a CDP Virtual Track of the subtitles (ST 2067-2 §6.3.5)",
    ),
    (
        "app2e2020-audio2",
        36,
        "App #2E 2020: an audio Virtual Track of two audio Track Files",
    ),
    (
        "app2e2020-audiob",
        37,
        "App #2E 2020: two audio Virtual Tracks",
    ),
    (
        "app2e2020-gosg",
        38,
        "App #2E 2020: the soundfield group in a Main Program group of soundfield groups",
    ),
    (
        "app2e2020-unplayed",
        39,
        "App #2E 2020: an audio Track File in the package that no CPL plays",
    ),
    (
        "app2e2020-ttfont",
        40,
        "App #2E 2020: the timed text document uses a font the Track File carries",
    ),
    (
        "app2e2020-kag512",
        5,
        "mutation: picture KAG size 512 instead of 1",
    ),
    (
        "app2e2020-idx-missing",
        5,
        "mutation: picture without index table",
    ),
    (
        "app2e2020-idx-lead",
        5,
        "mutation: picture index before the essence",
    ),
    (
        "app2e2020-idx-footer",
        5,
        "mutation: picture index in the footer partition",
    ),
    (
        "app2e2020-rip-missing",
        5,
        "mutation: picture without Random Index Pack",
    ),
    (
        "app2e2020-header-open",
        5,
        "mutation: picture header partition open and incomplete, footer closed and complete (allowed)",
    ),
    (
        "app2e2020-rate-mismatch",
        5,
        "mutation: picture at 25 fps under a 24 fps CPL",
    ),
    (
        "app2e2020-index-rate-mismatch",
        5,
        "mutation: picture index edit rate 25/1, track 24/1",
    ),
    (
        "app2e2020-mcatitle-missing",
        5,
        "mutation: audio soundfield group without MCA Title",
    ),
];

/// Two CPLs of App #2E 2023 and 2026 sharing one picture Track File.
pub use imferno_builder::rule_cases::TWO_EDITIONS;

pub fn workspace_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask has a parent directory")
}

pub fn recipes_dir() -> PathBuf {
    workspace_root().join("corpus/recipes")
}

/// Every recipe `--write-recipes` writes, with its case name: the presets
/// and the example in `presets/`, then the rule mutations in
/// `mutations/<spec>-<edition>/`.
pub fn generated_recipes() -> Vec<(String, Recipe)> {
    let mut recipes: Vec<Recipe> = PRESETS
        .iter()
        .map(|(name, seed, _)| {
            Recipe::preset(name, *seed).unwrap_or_else(|e| panic!("preset {name}: {e}"))
        })
        .collect();
    recipes.push(Recipe::from_toml(TWO_EDITIONS).expect("the two-CPL example parses"));
    for m in imferno_builder::rule_cases::RULE_MUTATIONS {
        recipes.push(
            m.recipe()
                .unwrap_or_else(|e| panic!("rule mutation {}: {e}", m.code)),
        );
    }
    recipes
        .into_iter()
        .map(|r| {
            let name = r
                .case_name()
                .unwrap_or_else(|e| panic!("recipe {}: {e}", r.name));
            (name, r)
        })
        .collect()
}

/// The recipes under `dir` (`*.toml`, in any folder), sorted by path.
pub fn recipe_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for p in std::fs::read_dir(&d)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok().map(|e| e.path()))
        {
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "toml") {
                files.push(p);
            }
        }
    }
    files.sort();
    files
}

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("build-case: {msg}");
    std::process::exit(2);
}

/// Width of `--list` lines: the terminal's (`COLUMNS`), else 100.
fn list_width() -> usize {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|c| c.trim().parse::<usize>().ok())
        .filter(|w| *w >= 40)
        .unwrap_or(100)
}

/// A committed case, as `--list` shows it.
#[derive(Debug, Clone)]
pub struct Listed {
    pub name: String,
    /// `None`: a valid package; else the rule code and severity it adds.
    pub fault: Option<(String, String)>,
    pub description: String,
}

impl Listed {
    /// `ST 2067-2:2020` for a fault; `None` for a valid package.
    fn standard(&self) -> Option<String> {
        let (code, _) = self.fault.as_ref()?;
        let mut parts = code.split(':');
        let spec = parts.next()?;
        let edition = parts.next()?;
        let spec = spec
            .strip_prefix("ST")
            .map_or(spec.to_string(), |n| format!("ST {n}"));
        Some(format!("{spec}:{edition}"))
    }
}

/// Every committed case (`corpus/recipes/<case name>.toml`), grouped as
/// the playground groups them: the valid packages, then the packages with
/// one fault by standard and edition of the rule, in number order.
pub fn listed_cases() -> Vec<(String, Vec<Listed>)> {
    let mut valid = Vec::new();
    let mut faults: std::collections::BTreeMap<Vec<u32>, (String, Vec<Listed>)> =
        std::collections::BTreeMap::new();
    for name in case_names(recipes_dir()) {
        let path = recipes_dir().join(format!("{name}.toml"));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| fail(format!("{}: {e}", path.display())));
        let r = Recipe::from_toml(&text).unwrap_or_else(|e| fail(format!("case {name}: {e}")));
        let fault = r
            .expect
            .as_deref()
            .and_then(|e| e.split_once(' '))
            .map(|(c, s)| (c.to_string(), s.to_string()));
        let l = Listed {
            name,
            fault,
            description: r.description,
        };
        match l.standard() {
            None => valid.push(l),
            Some(std) => {
                let key: Vec<u32> = std
                    .split(|c: char| !c.is_ascii_digit())
                    .filter_map(|n| n.parse().ok())
                    .collect();
                faults
                    .entry(key)
                    .or_insert_with(|| (format!("One fault · {std}"), Vec::new()))
                    .1
                    .push(l);
            }
        }
    }
    let mut out = vec![("Valid packages".to_string(), valid)];
    out.extend(faults.into_values());
    out
}

/// `text` in lines of at most `width` characters, broken between words
/// (a longer word gets a line of its own).
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The kind of a case, as `examples.json` names it: `preset` for a valid
/// package, `mutation` for a package with one fault (a rule mutation or a
/// preset of `PRESET_FAULTS`).
fn kind(c: &Listed) -> &'static str {
    if c.fault.is_some() {
        "mutation"
    } else {
        "preset"
    }
}

/// `--list`: each case name with its kind and, for a fault, the severity and
/// rule code of its finding, in full; the description below it, wrapped
/// to `width`.
pub fn list_text(width: usize) -> String {
    const INDENT: &str = "      ";
    let mut t = String::new();
    for (label, cases) in listed_cases() {
        t.push_str(&format!("{label} ({})\n", cases.len()));
        for c in cases {
            match &c.fault {
                None => t.push_str(&format!("  {}  {}\n", c.name, kind(&c))),
                Some((code, severity)) => {
                    t.push_str(&format!("  {}  {} {severity} {code}\n", c.name, kind(&c)))
                }
            }
            for line in wrap(&c.description, width.saturating_sub(INDENT.len()).max(20)) {
                t.push_str(INDENT);
                t.push_str(&line);
                t.push('\n');
            }
        }
        t.push('\n');
    }
    t
}

/// `--list --format json`.
pub fn list_json() -> serde_json::Value {
    let groups: Vec<serde_json::Value> = listed_cases()
        .into_iter()
        .map(|(label, cases)| {
            let cases: Vec<serde_json::Value> = cases
                .into_iter()
                .map(|c| {
                    serde_json::json!({
                        "name": c.name,
                        "kind": kind(&c),
                        "code": c.fault.as_ref().map(|f| f.0.clone()),
                        "severity": c.fault.as_ref().map(|f| f.1.clone()),
                        "description": c.description,
                    })
                })
                .collect();
            serde_json::json!({ "group": label, "cases": cases })
        })
        .collect();
    serde_json::Value::Array(groups)
}

fn usage() {
    eprintln!(
        "usage: cargo xtask build-case <case name | preset | path/to/case.toml> [--seed N] [--out DIR] [--validate]
       cargo xtask build-case --all [--out DIR] [--validate]
       cargo xtask build-case --list [--format json]
       cargo xtask build-case --write-recipes
       cargo xtask build-case --fuzz-seeds [--out DIR]

A case name is the path of its recipe under corpus/recipes without .toml,
e.g. presets/app2e2020-base, or its last part when no other case ends the
same way, e.g. app2e2020-base.

Packages go to <out>/<case name>/ (default out: test-data/generated).
--all also removes the packages under <out> whose case is gone.
Fuzz seeds go to <out>/<target>/ (default out: fuzz/corpus)."
    );
}

pub fn run(args: impl Iterator<Item = String>) {
    let mut target = None;
    let mut seed = None;
    let mut out = None;
    let (mut all, mut list, mut write, mut validate) = (false, false, false, false);
    let mut fuzz = false;
    let mut json = false;
    let mut format = false;
    let mut args = args.peekable();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--all" => all = true,
            "--list" => list = true,
            "--format" => match {
                format = true;
                args.next()
            }
            .as_deref()
            {
                Some("json") => json = true,
                Some("text") => json = false,
                _ => fail("--format needs text or json"),
            },
            "--write-recipes" => write = true,
            "--validate" => validate = true,
            "--fuzz-seeds" => fuzz = true,
            "--seed" => {
                let v = args.next().unwrap_or_else(|| fail("--seed needs a value"));
                seed = Some(
                    v.parse::<u64>()
                        .unwrap_or_else(|_| fail("--seed is not a u64")),
                );
            }
            "--out" => {
                out = Some(PathBuf::from(
                    args.next().unwrap_or_else(|| fail("--out needs a value")),
                ))
            }
            "-h" | "--help" => {
                usage();
                return;
            }
            s if s.starts_with('-') => {
                usage();
                fail(format!("unknown option {s}"));
            }
            s => {
                if target.replace(s.to_string()).is_some() {
                    fail("give one case, or --all");
                }
            }
        }
    }
    if format && !list {
        usage();
        fail("--format applies to --list");
    }
    if list {
        if json {
            let text = serde_json::to_string_pretty(&list_json()).expect("JSON");
            println!("{text}");
        } else {
            print!("{}", list_text(list_width()));
        }
        return;
    }
    if write {
        let dir = recipes_dir();
        for path in write_recipes(&dir)
            .into_iter()
            .chain([crate::examples::write_examples()])
        {
            println!(
                "corpus/recipes/{}",
                path.strip_prefix(&dir).unwrap_or(&path).display()
            );
        }
        return;
    }
    if fuzz {
        let out = out.unwrap_or_else(|| workspace_root().join("fuzz/corpus"));
        for (target, n) in fuzz_seeds(&out) {
            println!("{n:>4} seeds  {}", out.join(target).display());
        }
        return;
    }
    let out = out.unwrap_or_else(|| workspace_root().join("test-data/generated"));
    let cases: Vec<Recipe> = match (all, target) {
        (true, None) => all_cases(),
        (false, Some(t)) => vec![resolve(&t, seed)],
        _ => {
            usage();
            fail("give one case, or --all");
        }
    };
    let mut bad = Vec::new();
    let mut built = Vec::new();
    for recipe in &cases {
        let id = recipe.case_name().unwrap_or_else(|e| fail(e));
        let imp = Imp::from_recipe(recipe).unwrap_or_else(|e| fail(format!("case {id}: {e}")));
        let dir = out.join(&id);
        if dir.exists() {
            if !is_built_package(&dir) {
                fail(format!(
                    "{} exists and is not a package this command wrote; not replacing it",
                    dir.display()
                ));
            }
            std::fs::remove_dir_all(&dir)
                .unwrap_or_else(|e| fail(format!("{}: {e}", dir.display())));
        }
        let written = imp
            .write_to_dir(&dir)
            .unwrap_or_else(|e| fail(format!("case {id}: {e}")));
        built.push(dir.clone());
        let size: u64 = written.files.iter().map(|(_, n)| n).sum();
        let mut line = format!(
            "{id:<60} {:>3} files {:>10}  {}",
            written.files.len(),
            human(size),
            dir.display()
        );
        if validate {
            let report = Imferno::parse(read_dir(&dir).unwrap_or_else(|e| fail(e)))
                .unwrap_or_else(|e| fail(format!("case {id}: {e}")))
                .validate(&ValidationOptions::default());
            let errors = report.critical.len() + report.errors.len();
            let mutation = !recipe.mutations.is_empty();
            line.push_str(&format!(
                "  {errors} errors, {} warnings{}",
                report.warnings.len(),
                if mutation { " (mutation)" } else { "" }
            ));
            if errors > 0 && !mutation {
                bad.push(id);
            }
        }
        println!("{line}");
    }
    if all {
        for dir in stale_packages(&out, &built) {
            std::fs::remove_dir_all(&dir)
                .unwrap_or_else(|e| fail(format!("{}: {e}", dir.display())));
            remove_empty_parents(&dir, &out);
            println!("removed {}", dir.display());
        }
    }
    if !bad.is_empty() {
        eprintln!("cases with errors: {}", bad.join(", "));
        std::process::exit(1);
    }
}

/// A recipe file, a case name (full or short), or a preset name.
fn resolve(t: &str, seed: Option<u64>) -> Recipe {
    let path = Path::new(t);
    if t.ends_with(".toml") || path.is_file() {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| fail(format!("{t}: {e}")));
        let mut r = Recipe::from_toml(&text).unwrap_or_else(|e| fail(format!("{t}: {e}")));
        if let Some(s) = seed {
            r.seed = s;
        }
        return r;
    }
    // A preset of another seed.
    if let Some(s) = seed {
        return Recipe::preset(t, s).unwrap_or_else(|e| {
            fail(format!(
                "{t} is no preset ({e}); a case fixes its seed, give a preset name or a recipe \
                 file to change it"
            ))
        });
    }
    match matching_cases(t, recipes_dir()).as_slice() {
        [name] => {
            // Checks that the file is still the recipe of its case.
            build_case(name, recipes_dir()).unwrap_or_else(|e| fail(e));
            let text = std::fs::read_to_string(find_recipe(name, recipes_dir()).expect("found"))
                .expect("read");
            Recipe::from_toml(&text).expect("checked by build_case")
        }
        [] => Recipe::preset(t, 1).unwrap_or_else(|e| {
            fail(format!(
                "{t} is no case, preset or recipe file ({e}); cargo xtask build-case --list \
                 lists the cases"
            ))
        }),
        several => fail(format!(
            "{t} names {} cases; give the full name:\n  {}",
            several.len(),
            several.join("\n  ")
        )),
    }
}

/// Every preset, then every committed recipe not among them.
fn all_cases() -> Vec<Recipe> {
    let generated = generated_recipes();
    let mut names: Vec<String> = generated.iter().map(|(n, _)| n.clone()).collect();
    let mut cases: Vec<Recipe> = generated.into_iter().map(|(_, r)| r).collect();
    for name in case_names(recipes_dir()) {
        if names.contains(&name) {
            continue;
        }
        build_case(&name, recipes_dir()).unwrap_or_else(|e| fail(e));
        let text =
            std::fs::read_to_string(recipes_dir().join(format!("{name}.toml"))).expect("read");
        cases.push(Recipe::from_toml(&text).expect("checked by build_case"));
        names.push(name);
    }
    cases
}

/// Whether `dir` is a package this command wrote: it has a `README.md`
/// that names imferno-builder, or an XML document whose Annotation is that
/// of a builder case. Only such folders are replaced or removed.
pub fn is_built_package(dir: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return false;
    };
    if !meta.is_dir() {
        return false;
    }
    let readme = std::fs::read_to_string(dir.join("README.md")).unwrap_or_default();
    if readme.starts_with("# Test package ") && readme.contains("imferno-builder") {
        return true;
    }
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("xml")))
        .any(|p| {
            std::fs::read_to_string(&p)
                .is_ok_and(|t| t.contains("<Annotation>imferno-builder format "))
        })
}

/// The packages under `out` this command wrote (see [`is_built_package`])
/// that are not in `keep`: the packages of cases that are gone or were
/// renamed. Other folders are looked into, never listed; symbolic links
/// are not followed.
pub fn stale_packages(out: &Path, keep: &[PathBuf]) -> Vec<PathBuf> {
    let mut stale = Vec::new();
    let mut stack = vec![out.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if !e.file_type().is_ok_and(|t| t.is_dir()) || keep.contains(&p) {
                continue;
            }
            if is_built_package(&p) {
                stale.push(p);
            } else {
                stack.push(p);
            }
        }
    }
    stale.sort();
    stale
}

/// Remove the folders between `dir` (already removed) and `root` that are
/// left empty.
fn remove_empty_parents(dir: &Path, root: &Path) {
    let mut d = dir.parent();
    while let Some(p) = d.filter(|p| *p != root && p.starts_with(root)) {
        if std::fs::remove_dir(p).is_err() {
            break;
        }
        d = p.parent();
    }
}

/// Write every generated recipe under `dir` as `<case name>.toml` and
/// remove the other `*.toml` files (and the folders left empty) there;
/// returns the paths written.
pub fn write_recipes(dir: &Path) -> Vec<PathBuf> {
    let mut written = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    for (name, r) in generated_recipes() {
        if !names.insert(name.clone()) {
            fail(format!("two recipes are named {name}"));
        }
        let saved = r.save(dir).unwrap_or_else(|e| fail(e));
        assert_eq!(saved, name);
        written.push(dir.join(format!("{name}.toml")));
    }
    for path in recipe_files(dir) {
        if !written.contains(&path) {
            std::fs::remove_file(&path)
                .unwrap_or_else(|e| fail(format!("{}: {e}", path.display())));
            let mut d = path.parent();
            while let Some(p) = d.filter(|p| *p != dir) {
                if std::fs::remove_dir(p).is_err() {
                    break;
                }
                d = p.parent();
            }
        }
    }
    written
}

/// Largest seed written: small seeds keep fuzz runs fast.
const MAX_SEED: usize = 128 * 1024;

/// The presets whose packages seed the fuzz targets.
const SEED_PRESETS: &[&str] = &[
    "app2v2013-base",
    "app2e2014-base",
    "app2e2020-base",
    "app2e2020-kag512",
    "app2e2020-idx-footer",
    "app2e2020-rip-missing",
    "app2e2023-uhd-ht",
    "app2e2026-b12-ht-nott",
];

/// FNV-1a: a stable content name for a seed.
fn seed_name(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("builder-{h:016x}")
}

/// Write builder outputs into the corpus directories of the fuzz targets
/// (`<out>/mxf_header`, `<out>/parse_xml`, `<out>/validate_package`):
/// the Track Files and XML documents of [`SEED_PRESETS`] and of the light
/// hostile cases, and each package as the `validate_package` input (its
/// XML documents joined by the separator that target splits on). Files
/// over [`MAX_SEED`] bytes are left out. Returns the count per target.
pub fn fuzz_seeds(out: &Path) -> Vec<(&'static str, usize)> {
    use imferno_builder::hostile::CASES;
    let tmp = std::env::temp_dir().join(format!("imferno-fuzz-seeds-{}", std::process::id()));
    let mut seeds: Vec<(&'static str, Vec<u8>)> = Vec::new();
    let mut take = |dir: &Path| {
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        files.sort();
        let mut docs = Vec::new();
        for f in files {
            let Ok(bytes) = std::fs::read(&f) else {
                continue;
            };
            if bytes.len() > MAX_SEED || bytes.is_empty() {
                continue;
            }
            let xml = f.extension().is_some_and(|x| x.eq_ignore_ascii_case("xml"));
            if xml {
                docs.push(String::from_utf8_lossy(&bytes).to_string());
                seeds.push(("parse_xml", bytes));
            } else {
                seeds.push(("mxf_header", bytes));
            }
        }
        let package = docs.join("\n\u{1e}\n");
        if !docs.is_empty() && package.len() <= MAX_SEED {
            seeds.push(("validate_package", package.into_bytes()));
        }
    };
    for (i, name) in SEED_PRESETS.iter().enumerate() {
        let recipe = Recipe::preset(name, i as u64 + 1).unwrap_or_else(|e| fail(e));
        let dir = tmp.join(name);
        Imp::from_recipe(&recipe)
            .unwrap_or_else(|e| fail(e))
            .write_to_dir(&dir)
            .unwrap_or_else(|e| fail(e));
        take(&dir);
    }
    for case in CASES.iter().filter(|c| !c.heavy) {
        let dir = tmp.join(case.name);
        if case.write(&dir).is_ok() {
            take(&dir);
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    for (target, bytes) in seeds {
        let dir = out.join(target);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| fail(e));
        let path = dir.join(seed_name(&bytes));
        if !path.exists() {
            std::fs::write(&path, &bytes).unwrap_or_else(|e| fail(e));
            match counts.iter_mut().find(|(t, _)| *t == target) {
                Some((_, n)) => *n += 1,
                None => counts.push((target, 1)),
            }
        }
    }
    counts
}

fn human(n: u64) -> String {
    match n {
        n if n >= 1 << 20 => format!("{:.1} MiB", n as f64 / f64::from(1 << 20)),
        n if n >= 1 << 10 => format!("{:.1} KiB", n as f64 / f64::from(1 << 10)),
        n => format!("{n} B"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `--list` shows every committed case once, valid packages first, and
    /// each name it lists is one `build-case <name>` finds, with a recipe
    /// that is still the recipe of that case.
    #[test]
    fn list_shows_every_case_by_its_name() {
        let groups = listed_cases();
        assert_eq!(groups[0].0, "Valid packages");
        let ids: Vec<&str> = groups
            .iter()
            .flat_map(|(_, c)| c.iter().map(|c| c.name.as_str()))
            .collect();
        assert_eq!(ids.len(), recipe_files(&recipes_dir()).len());
        for id in &ids {
            let path = find_recipe(id, recipes_dir()).unwrap_or_else(|| panic!("{id}: no recipe"));
            let r = Recipe::from_toml(&std::fs::read_to_string(path).unwrap()).unwrap();
            assert_eq!(r.case_name().unwrap(), *id);
        }
        for (_, cases) in &groups[1..] {
            assert!(cases.iter().all(|c| c.fault.is_some()));
        }
        // The header line of a case is never cut; a description is
        // wrapped between words, within the width.
        let width = 60;
        let text = list_text(width);
        for (_, cases) in &groups {
            for c in cases {
                let head = match &c.fault {
                    None => format!("  {}  preset\n", c.name),
                    Some((code, sev)) => format!("  {}  mutation {sev} {code}\n", c.name),
                };
                assert!(text.contains(&head), "{head}");
                let words: Vec<&str> = c.description.split_whitespace().collect();
                let at = text.find(&head).unwrap() + head.len();
                let shown: Vec<&str> = text[at..]
                    .lines()
                    .take_while(|l| l.starts_with("      "))
                    .flat_map(str::split_whitespace)
                    .collect();
                assert_eq!(shown, words, "{}", c.name);
            }
        }
        assert!(text
            .lines()
            .filter(|l| l.starts_with("      "))
            .all(|l| l.chars().count() <= width || !l.trim().contains(' ')));
        assert!(text.contains("  mutations/st2067-2-2020/asset-id-not-type5  "));
        assert!(text.contains("  presets/app2e2020-base  preset\n"));
    }

    #[test]
    fn wrap_breaks_between_words() {
        assert_eq!(wrap("aa bb cc dd", 5), ["aa bb", "cc dd"]);
        assert_eq!(wrap("aaaaaaa b", 3), ["aaaaaaa", "b"]);
        assert!(wrap("", 10).is_empty());
    }

    /// The JSON kinds are those of examples.json.
    #[test]
    fn list_json_kinds_are_those_of_the_examples() {
        let text = std::fs::read_to_string(crate::examples::examples_path()).unwrap();
        let examples: serde_json::Value = serde_json::from_str(&text).unwrap();
        let kinds: std::collections::HashMap<String, String> = examples["examples"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["name"].as_str().unwrap().to_string(),
                    e["kind"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        for g in list_json().as_array().unwrap() {
            for c in g["cases"].as_array().unwrap() {
                let id = c["name"].as_str().unwrap();
                assert_eq!(
                    Some(c["kind"].as_str().unwrap()),
                    kinds.get(id).map(String::as_str),
                    "{id}"
                );
            }
        }
    }

    /// Every committed recipe is the recipe of the case its path names,
    /// builds into the folder of that name, and is recognised there as a
    /// package `build-case` wrote.
    #[test]
    fn committed_recipes_match_their_names_and_build() {
        let names = case_names(recipes_dir());
        assert!(!names.is_empty(), "no recipes in corpus/recipes");
        let out = tempfile::tempdir().unwrap();
        for id in names {
            let imp = build_case(&id, recipes_dir()).unwrap_or_else(|e| panic!("{e}"));
            let written = imp
                .write_to_parent(out.path())
                .unwrap_or_else(|e| panic!("case {id}: {e}"));
            assert_eq!(written.dir, out.path().join(&id));
            assert!(is_built_package(&written.dir), "{id}");
        }
    }

    /// The in-memory package of every committed recipe has the names and
    /// bytes written to disk.
    #[test]
    fn in_memory_packages_match_the_written_ones() {
        let out = tempfile::tempdir().unwrap();
        for path in recipe_files(&recipes_dir()) {
            let text = std::fs::read_to_string(&path).unwrap();
            let (case, files) = imferno_builder::build_case_in_memory(&text)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let id = case.name;
            let written = build_case(&id, recipes_dir())
                .unwrap()
                .write_to_parent(out.path())
                .unwrap();
            let names: Vec<&str> = written.files.iter().map(|(n, _)| n.as_str()).collect();
            let in_memory: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
            assert_eq!(in_memory, names, "case {id}");
            for (name, bytes) in &files {
                let on_disk = std::fs::read(written.dir.join(name)).unwrap();
                assert!(on_disk == *bytes, "case {id}: {name} differs");
            }
        }
    }

    /// `--fuzz-seeds` writes small seeds for each fuzz target.
    #[test]
    fn fuzz_seeds_are_small_and_cover_every_target() {
        let out = tempfile::tempdir().unwrap();
        let counts = fuzz_seeds(out.path());
        for target in ["mxf_header", "parse_xml", "validate_package"] {
            let n = counts.iter().find(|(t, _)| *t == target).map_or(0, |c| c.1);
            assert!(n >= 5, "{target}: {n} seeds");
            for f in std::fs::read_dir(out.path().join(target)).unwrap() {
                let len = f.unwrap().metadata().unwrap().len();
                assert!(len as usize <= MAX_SEED);
            }
        }
    }

    /// No two generated recipes share a name, so none overwrites another,
    /// and each is committed under `presets/` or `mutations/`.
    #[test]
    fn case_names_are_unique() {
        let mut names = std::collections::BTreeSet::new();
        for (name, r) in generated_recipes() {
            assert!(names.insert(name.clone()), "case {name} twice");
            assert!(
                name.starts_with("presets/") || name.starts_with("mutations/"),
                "{name} ({}) is not a committed case",
                r.name
            );
            assert_eq!(name.rsplit('/').next(), Some(r.name.as_str()));
        }
        for path in recipe_files(&recipes_dir()) {
            let name = path
                .strip_prefix(recipes_dir())
                .unwrap()
                .with_extension("")
                .to_string_lossy()
                .replace('\\', "/");
            assert_eq!(find_recipe(&name, recipes_dir()), Some(path));
        }
    }

    /// A short name finds its case when no other case ends the same way;
    /// one that ends two cases names both.
    #[test]
    fn short_names_find_one_case_or_say_which() {
        assert_eq!(
            matching_cases("app2e2020-base", recipes_dir()),
            ["presets/app2e2020-base"]
        );
        assert_eq!(
            matching_cases("active-area-outside-display", recipes_dir()),
            ["mutations/st2067-2-2020/active-area-outside-display"]
        );
        let both = matching_cases("virtual-track-parameter-set-id-duplicate", recipes_dir());
        assert_eq!(both.len(), 2, "{both:?}");
        assert!(both.iter().all(|n| n.starts_with("mutations/")));
    }

    /// `--all` removes only the packages it wrote whose case is gone:
    /// never a folder of anything else, nor a package it keeps.
    #[test]
    fn stale_packages_are_only_old_builds() {
        let out = tempfile::tempdir().unwrap();
        let imp = build_case("presets/app2e2020-base", recipes_dir()).unwrap();
        let kept = imp.write_to_parent(out.path()).unwrap().dir;
        let old = out.path().join("app2e2020-base-360c37e5");
        imp.write_to_dir(&old).unwrap();
        let renamed = out.path().join("mutations/st0-0/gone");
        imp.write_to_dir(&renamed).unwrap();
        let mine = out.path().join("mutations/notes");
        std::fs::create_dir_all(&mine).unwrap();
        std::fs::write(mine.join("README.md"), "# my notes\n").unwrap();
        std::fs::write(
            out.path().join("presets/CPL.xml"),
            "<Annotation>x</Annotation>",
        )
        .unwrap();
        assert_eq!(
            stale_packages(out.path(), std::slice::from_ref(&kept)),
            [old, renamed]
        );
    }

    /// `--write-recipes` gives exactly the committed files.
    #[test]
    fn write_recipes_matches_the_committed_files() {
        let fresh = tempfile::tempdir().unwrap();
        write_recipes(fresh.path());
        let names = |d: &Path| -> Vec<String> {
            recipe_files(d)
                .iter()
                .map(|p| p.strip_prefix(d).unwrap().to_string_lossy().to_string())
                .collect()
        };
        assert_eq!(
            names(fresh.path()),
            names(&recipes_dir()),
            "corpus/recipes is out of date: run cargo xtask build-case --write-recipes"
        );
        for name in names(fresh.path()) {
            assert_eq!(
                std::fs::read_to_string(fresh.path().join(&name)).unwrap(),
                std::fs::read_to_string(recipes_dir().join(&name)).unwrap(),
                "corpus/recipes/{name} is out of date: run cargo xtask build-case --write-recipes"
            );
        }
    }
}
