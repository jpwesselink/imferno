//! `cargo xtask build-case`: write the packages of imferno-builder recipes
//! to disk, to open them or drop them into the playground.
//!
//! A case is a recipe (`case.toml`) named by its case ID, `<name>-<hash>`.
//! The committed recipes live in `corpus/recipes/<case ID>.toml`; one per
//! built-in preset of [`PRESETS`] plus [`TWO_EDITIONS`], all written by
//! `--write-recipes`.

use std::path::{Path, PathBuf};

use imferno_builder::{build_case, Imp, Recipe};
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
        "mutation: picture header partition open and incomplete",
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
pub const TWO_EDITIONS: &str = r#"
format = 1
name = "app2e-two-editions"
seed = 7

[[track_file]]
role = "picture"
kind = "picture"
app = "app2e2023"

[[track_file]]
role = "audio"
kind = "audio"

[[track_file]]
role = "audio-51"
kind = "audio"
channels = 6

[[cpl]]
app = "app2e2023"
track_files = ["picture", "audio"]

[[cpl]]
app = "app2e2026"
track_files = ["picture", "audio-51"]
"#;

pub fn workspace_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask has a parent directory")
}

pub fn recipes_dir() -> PathBuf {
    workspace_root().join("corpus/recipes")
}

/// Every recipe `--write-recipes` writes: the presets, then the examples.
pub fn generated_recipes() -> Vec<Recipe> {
    let mut out: Vec<Recipe> = PRESETS
        .iter()
        .map(|(name, seed, _)| {
            Recipe::preset(name, *seed).unwrap_or_else(|e| panic!("preset {name}: {e}"))
        })
        .collect();
    out.push(Recipe::from_toml(TWO_EDITIONS).expect("the two-CPL example parses"));
    out
}

/// The recipes of `dir` (`*.toml`), sorted by file name.
pub fn recipe_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "toml"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("build-case: {msg}");
    std::process::exit(2);
}

fn usage() {
    eprintln!(
        "usage: cargo xtask build-case <preset | path/to/case.toml | case-id> [--seed N] [--out DIR] [--validate]
       cargo xtask build-case --all [--out DIR] [--validate]
       cargo xtask build-case --list
       cargo xtask build-case --write-recipes

Packages go to <out>/<case ID>/ (default out: test-data/generated)."
    );
}

pub fn run(args: impl Iterator<Item = String>) {
    let mut target = None;
    let mut seed = None;
    let mut out = None;
    let (mut all, mut list, mut write, mut validate) = (false, false, false, false);
    let mut args = args.peekable();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--all" => all = true,
            "--list" => list = true,
            "--write-recipes" => write = true,
            "--validate" => validate = true,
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
    if list {
        for (name, seed, what) in PRESETS {
            println!("{name:<32} seed {seed:<3} {what}");
        }
        println!(
            "{:<32} seed 7   two CPLs (2023, 2026) sharing one picture Track File",
            "app2e-two-editions"
        );
        return;
    }
    if write {
        for id in write_recipes(&recipes_dir()) {
            println!("corpus/recipes/{id}.toml");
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
    for recipe in &cases {
        let id = recipe.id().unwrap_or_else(|e| fail(e));
        let imp = Imp::from_recipe(recipe).unwrap_or_else(|e| fail(format!("case {id}: {e}")));
        let dir = out.join(&id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir)
                .unwrap_or_else(|e| fail(format!("{}: {e}", dir.display())));
        }
        let written = imp
            .write_to_dir(&dir)
            .unwrap_or_else(|e| fail(format!("case {id}: {e}")));
        let size: u64 = written.files.iter().map(|(_, n)| n).sum();
        let mut line = format!(
            "{id:<42} {:>3} files {:>10}  {}",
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
    if !bad.is_empty() {
        eprintln!("cases with errors: {}", bad.join(", "));
        std::process::exit(1);
    }
}

/// A preset name, a recipe file, or the case ID of a committed recipe.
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
    if recipes_dir().join(format!("{t}.toml")).is_file() {
        if seed.is_some() {
            fail("a case ID fixes its seed; give the preset name or the recipe file to change it");
        }
        // Checks that the recipe still hashes to its name.
        build_case(t, recipes_dir()).unwrap_or_else(|e| fail(e));
        let text = std::fs::read_to_string(recipes_dir().join(format!("{t}.toml"))).expect("read");
        return Recipe::from_toml(&text).expect("checked by build_case");
    }
    let seed = seed
        .or_else(|| PRESETS.iter().find(|p| p.0 == t).map(|p| p.1))
        .unwrap_or(1);
    Recipe::preset(t, seed)
        .unwrap_or_else(|e| fail(format!("{t} is no preset, recipe file or case ID: {e}")))
}

/// Every preset, then every committed recipe not among them.
fn all_cases() -> Vec<Recipe> {
    let mut cases = generated_recipes();
    let mut ids: Vec<String> = cases.iter().map(|r| r.id().expect("id")).collect();
    for path in recipe_files(&recipes_dir()) {
        let id = path.file_stem().unwrap().to_string_lossy().to_string();
        if ids.contains(&id) {
            continue;
        }
        build_case(&id, recipes_dir()).unwrap_or_else(|e| fail(e));
        let text = std::fs::read_to_string(&path).expect("read");
        cases.push(Recipe::from_toml(&text).expect("checked by build_case"));
        ids.push(id);
    }
    cases
}

/// Write every generated recipe to `dir` as `<case ID>.toml` and remove
/// the other `*.toml` files there; returns the case IDs.
pub fn write_recipes(dir: &Path) -> Vec<String> {
    let mut ids = Vec::new();
    for r in generated_recipes() {
        ids.push(r.save(dir).unwrap_or_else(|e| fail(e)));
    }
    for path in recipe_files(dir) {
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        if !ids.contains(&stem) {
            std::fs::remove_file(&path)
                .unwrap_or_else(|e| fail(format!("{}: {e}", path.display())));
        }
    }
    ids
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

    /// Every committed recipe hashes to its file name and builds.
    #[test]
    fn committed_recipes_match_their_names_and_build() {
        let files = recipe_files(&recipes_dir());
        assert!(!files.is_empty(), "no recipes in corpus/recipes");
        let out = tempfile::tempdir().unwrap();
        for path in files {
            let id = path.file_stem().unwrap().to_string_lossy().to_string();
            let imp = build_case(&id, recipes_dir()).unwrap_or_else(|e| panic!("{e}"));
            imp.write_to_parent(out.path())
                .unwrap_or_else(|e| panic!("case {id}: {e}"));
        }
    }

    /// `--write-recipes` gives exactly the committed files.
    #[test]
    fn write_recipes_matches_the_committed_files() {
        let fresh = tempfile::tempdir().unwrap();
        write_recipes(fresh.path());
        let names = |d: &Path| -> Vec<String> {
            recipe_files(d)
                .iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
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
