//! Builds `crates/imferno-wasm` with wasm-pack and syncs the output into
//! the docs site: `docs/content/public/wasm/` (XML only, loaded by every page
//! with the playground) and `docs/content/public/wasm-mxf/` (with the MXF
//! checks, loaded only by the worker that checks a package with its MXF
//! files).

use std::path::Path;
use std::process::Command;
use std::{env, fs};

pub fn run() {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask has a parent directory");

    let wasm_crate = workspace_root.join("crates/imferno-wasm");
    let pkg_dir = wasm_crate.join("pkg");

    // ── 1. Two builds: XML only for the page, with the MXF checks for the
    //       worker that checks a package with its MXF files ───────────────
    for (features, out) in [
        (&["--no-default-features"][..], "wasm"),
        (&[][..], "wasm-mxf"),
    ] {
        let docs_wasm = workspace_root.join("docs/content/public").join(out);
        println!("building imferno-wasm {features:?} with wasm-pack…");
        wasm_pack(&wasm_crate, &[], features);

        // ── 2. Sync pkg/ → docs/content/public/<out>/ ─────────────────────────
        println!("syncing pkg/ → docs/content/public/{out}/…");
        fs::create_dir_all(&docs_wasm).expect("create docs/content/public/wasm");
        let mut copied = 0usize;
        for entry in fs::read_dir(&pkg_dir).expect("read pkg dir") {
            let entry = entry.expect("read dir entry");
            let file_name = entry.file_name();
            let name = file_name.to_string_lossy();

            // Skip package metadata files that the browser doesn't need.
            if matches!(
                name.as_ref(),
                "package.json" | "README.md" | "LICENSE" | ".gitignore"
            ) {
                continue;
            }

            let src = entry.path();
            let dst = docs_wasm.join(&file_name);
            fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {name}: {e}"));
            copied += 1;
        }
        println!("  copied {copied} files to {}", docs_wasm.display());
    }

    // ── 3. The playground examples module, loaded on demand ─────────────────
    let examples_crate = workspace_root.join("crates/imferno-examples-wasm");
    let docs_examples = workspace_root.join("docs/content/public/wasm-examples");
    println!("building imferno-examples-wasm with wasm-pack…");
    wasm_pack(
        &examples_crate,
        &["--out-dir".as_ref(), docs_examples.as_os_str()],
        &[],
    );
    for name in ["package.json", ".gitignore", "README.md"] {
        let _ = fs::remove_file(docs_examples.join(name));
    }
    println!("  built {}", docs_examples.display());
}

/// `wasm-pack build --target web` in `dir`, with `args` for wasm-pack and
/// `cargo_args` for cargo. The name section is stripped (function names
/// are only for debugging): the module is about a sixth smaller.
fn wasm_pack(dir: &Path, args: &[&std::ffi::OsStr], cargo_args: &[&str]) {
    let status = Command::new("wasm-pack")
        .args(["build", "--target", "web"])
        .args(args)
        .args(cargo_args)
        .current_dir(dir)
        .env("RUSTFLAGS", "--cfg getrandom_js")
        .env("CARGO_PROFILE_RELEASE_STRIP", "symbols")
        .status()
        .unwrap_or_else(|e| {
            eprintln!("failed to run wasm-pack: {e}");
            eprintln!("install it with: cargo install wasm-pack");
            std::process::exit(1);
        });
    if !status.success() {
        eprintln!("wasm-pack failed with exit code {:?}", status.code());
        std::process::exit(status.code().unwrap_or(1));
    }
}
