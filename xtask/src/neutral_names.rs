//! Guard: the repository names no other IMF implementation or vendor.
//!
//! Interpretation notes, comments, tests and docs describe other tools
//! neutrally ("another validator"); they do not name them or link to their
//! issue trackers. The tests below scan every tracked file (contents and
//! path), including the rule catalogue, and every file the docs build
//! generates (`cargo xtask generate-docs`), which is not committed.

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    /// The names, spelled so that this file does not match itself.
    const NAMES: [&str; 2] = [concat!("pho", "ton"), concat!("net", "flix")];

    /// Tracked paths that may contain the names, with the reason.
    const ALLOWED_PREFIXES: &[(&str, &str)] = &[
        (
            "test-data/",
            "third-party sample packages, kept byte-exact: Packing Lists record \
             the hash and size of each file and Asset Maps name the essence files",
        ),
        (
            "fuzz/seeds/",
            "fuzz seeds copied from those sample packages",
        ),
        (
            "crates/imferno-core/tests/fixtures/fuzz/",
            "fuzz crash reproducers cut from a sample package, kept byte-exact",
        ),
        (
            "docs/content/public/samples/",
            "sample manifests and their CC BY 4.0 / Apache-2.0 attribution, \
             which the licences require",
        ),
    ];

    /// Single lines that may contain the names: the playground's licence
    /// attribution for the sample packages (CC BY 4.0 requires it).
    const ALLOWED_LINES: &[(&str, &str)] = &[
        ("docs/content/components/ImfPlayground.tsx", "CC BY 4.0"),
        ("docs/content/components/ImfPlayground.tsx", "opencontent."),
    ];

    fn contains_name(text: &str) -> Option<&'static str> {
        let lower = text.to_ascii_lowercase();
        NAMES.into_iter().find(|n| lower.contains(n))
    }

    #[test]
    fn repository_names_no_other_implementation() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let out = Command::new("git")
            .args(["ls-files", "-z"])
            .current_dir(&root)
            .output()
            .expect("git ls-files");
        assert!(out.status.success(), "git ls-files failed");
        let listing = String::from_utf8(out.stdout).expect("utf-8 paths");

        let mut hits = Vec::new();
        for path in listing.split('\0').filter(|p| !p.is_empty()) {
            if ALLOWED_PREFIXES.iter().any(|(p, _)| path.starts_with(p)) {
                continue;
            }
            if let Some(n) = contains_name(path) {
                hits.push(format!("{path}: path contains {n}"));
            }
            let Ok(bytes) = std::fs::read(root.join(path)) else {
                continue; // deleted in the working tree
            };
            let text = String::from_utf8_lossy(&bytes);
            for (i, line) in text.lines().enumerate() {
                let Some(n) = contains_name(line) else {
                    continue;
                };
                let allowed = ALLOWED_LINES
                    .iter()
                    .any(|(p, marker)| *p == path && line.contains(marker));
                if !allowed {
                    hits.push(format!("{path}:{}: {n}", i + 1));
                }
            }
        }
        assert!(
            hits.is_empty(),
            "names of other implementations:\n{}",
            hits.join("\n")
        );
    }

    /// The docs data generated from the catalogue, which is not tracked,
    /// names no other implementation either.
    #[test]
    fn generated_docs_name_no_other_implementation() {
        let files = crate::generate_docs::files();
        assert!(files
            .iter()
            .any(|(p, _)| p.ends_with("public/traceability.json")));
        let mut hits = Vec::new();
        for (path, text) in &files {
            for (i, line) in text.lines().enumerate() {
                if let Some(n) = contains_name(line) {
                    hits.push(format!("{}:{}: {n}", path.display(), i + 1));
                }
            }
        }
        assert!(
            hits.is_empty(),
            "names of other implementations:\n{}",
            hits.join("\n")
        );
    }
}
