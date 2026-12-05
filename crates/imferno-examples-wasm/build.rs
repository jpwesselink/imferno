//! Embed the committed recipes (`corpus/recipes/<case name>.toml`): a
//! table of case name and recipe text, `$OUT_DIR/recipes.rs`. The packages
//! on several volumes (`volumes/`), the version files with their original
//! (`supplemental/`) and the showcase presets (`showcase/`, whose title card
//! codestreams this build leaves out) are no playground examples and are
//! left out.

use std::path::{Path, PathBuf};

fn recipes(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.expect("directory entry").path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            if p.file_name()
                .is_some_and(|n| n == "volumes" || n == "supplemental" || n == "showcase")
            {
                continue;
            }
            recipes(&p, out);
        } else if p.extension().is_some_and(|x| x == "toml") {
            out.push(p);
        }
    }
}

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/recipes");
    let dir = dir.canonicalize().expect("corpus/recipes");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut paths = Vec::new();
    recipes(&dir, &mut paths);
    let mut code = String::from("/// The committed recipes: case name, recipe text.\npub const RECIPES: &[(&str, &str)] = &[\n");
    for p in &paths {
        println!("cargo:rerun-if-changed={}", p.display());
        let parts: Vec<String> = p
            .strip_prefix(&dir)
            .expect("below corpus/recipes")
            .with_extension("")
            .components()
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .collect();
        let name = parts.join("/");
        code.push_str(&format!(
            "    ({name:?}, include_str!({:?})),\n",
            p.display().to_string()
        ));
    }
    code.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("recipes.rs");
    std::fs::write(&out, code).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
}
