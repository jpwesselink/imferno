//! Generates `docs/docs/reference/codes.md` — every rule of every spec, with
//! its per-edition table (clause, default severity), from the rule
//! catalogue — and `docs/docs/reference/standards.md`, the standards table
//! (see [`crate::standards`]), one page per standard (with the requirement
//! list where there is one) under `docs/docs/reference/requirements/`, plus the
//! same rows as `docs/docs/components/standards.json` for the homepage, the
//! sidebar entries of those pages (`docs/docs/components/standards-sidebar.json`)
//! and the traceability matrix (`docs/docs/public/traceability.json`, `.csv`,
//! see [`crate::traceability`]), and the testing guide page with its numbers
//! for the homepage (see [`crate::testing`]). No hand-editing.

use imferno_core::catalogue;
use imferno_core::diagnostics::rule::AnyRule;

use std::fs;
use std::path::Path;

pub fn run() {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask has a parent directory");

    let out_dir = workspace_root.join("docs/docs/reference");
    fs::create_dir_all(&out_dir).expect("create output directory");

    let path = out_dir.join("codes.md");
    fs::write(&path, codes_page()).unwrap_or_else(|e| panic!("write codes.md: {e}"));
    println!("  wrote {}", path.display());

    let scan = crate::test_scan::scan();
    if !scan.unknown.is_empty() {
        eprintln!("  tests name rules that are not in the catalogue:");
        for u in &scan.unknown {
            eprintln!("    {u}");
        }
    }

    let path = workspace_root.join("docs/docs/reference/standards.md");
    fs::write(&path, crate::standards::page(&scan))
        .unwrap_or_else(|e| panic!("write standards.md: {e}"));
    println!("  wrote {}", path.display());

    let req_dir = workspace_root.join("docs/docs/reference/requirements");
    fs::create_dir_all(&req_dir).expect("create requirements directory");
    for (stem, page) in crate::standards::requirement_pages(&scan) {
        let path = req_dir.join(format!("{stem}.md"));
        fs::write(&path, page).unwrap_or_else(|e| panic!("write {stem}.md: {e}"));
        println!("  wrote {}", path.display());
    }

    let path = workspace_root.join("docs/docs/components/standards.json");
    fs::write(&path, crate::standards::json())
        .unwrap_or_else(|e| panic!("write standards.json: {e}"));
    println!("  wrote {}", path.display());

    let path = workspace_root.join("docs/docs/components/standards-sidebar.json");
    fs::write(&path, crate::standards::sidebar_json())
        .unwrap_or_else(|e| panic!("write standards-sidebar.json: {e}"));
    println!("  wrote {}", path.display());

    let public = workspace_root.join("docs/docs/public");
    fs::create_dir_all(&public).expect("create public directory");
    let path = public.join("rules.json");
    let json = serde_json::to_string_pretty(&rules_json()).expect("serialise rules.json");
    fs::write(&path, json + "\n").unwrap_or_else(|e| panic!("write rules.json: {e}"));
    println!("  wrote {}", path.display());

    let numbers = crate::testing::numbers(&scan);
    for (path, text) in [
        ("docs/docs/guide/testing.md", crate::testing::page(&scan)),
        (
            "docs/docs/components/testing.json",
            crate::testing::json(&numbers),
        ),
    ] {
        let path = workspace_root.join(path);
        fs::write(&path, text).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
        println!("  wrote {}", path.display());
    }

    for (name, text) in [
        ("traceability.json", crate::traceability::json(&scan)),
        ("traceability.csv", crate::traceability::csv(&scan)),
    ] {
        let path = public.join(name);
        fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
        println!("  wrote {}", path.display());
    }
}

/// `docs/public/rules.json` for the playground's rule settings: one section
/// per spec, one group per edition, one entry per rule present in that
/// edition (keyed by its display code, so overrides apply to exactly that
/// edition).
fn rules_json() -> serde_json::Value {
    let ui_severity = |s: imferno_core::Severity| match s {
        imferno_core::Severity::Critical => "critical",
        imferno_core::Severity::Error => "error",
        imferno_core::Severity::Warning => "warn",
        imferno_core::Severity::Info => "info",
    };
    let mut sections = Vec::new();
    for (spec, rules) in catalogue::tables() {
        let Some(first) = rules.first() else { continue };
        let mut groups = Vec::new();
        for label in first.edition_labels() {
            let mut rows = Vec::new();
            for r in rules.iter() {
                for e in r.edition_rows() {
                    if e.edition != label {
                        continue;
                    }
                    let Some(code) = e.code else { continue };
                    rows.push(serde_json::json!({
                        "code": code,
                        "description": r.description(),
                        "defaultSeverity": ui_severity(e.default_severity),
                        "category": format!("{:?}", r.category()),
                    }));
                }
            }
            if !rows.is_empty() {
                let title = if label.is_empty() { None } else { Some(label) };
                groups.push(serde_json::json!({ "title": title, "rules": rows }));
            }
        }
        sections.push(serde_json::json!({ "title": spec.id(), "groups": groups }));
    }
    serde_json::json!({ "sections": sections })
}

const INTRO: &str = r#"---
title: All rule codes
description: Look up a rule code from a finding, with its standard, severity and what it reports.
---

Every finding names the rule it reports and the edition of the spec that was
applied, as a code like `ST2067-3:2016:7.2/SegmentDuration`. Find the code
below; it links to the rule on its standard's page, with what it reports, its
interpretation and the requirements it checks. Use the rule ids and codes to
[configure rule severity](/guide/config).

## Code format

```
<SPEC>:<EDITION>:<CLAUSE>/<Name>
```

| Part | Meaning |
|------|---------|
| `SPEC` | SMPTE document, e.g. `ST2067-2`, `ST429-9`. `IMFERNO` for engine checks with no SMPTE source; `XSD` for schema validation. |
| `EDITION` | The edition of the spec that was **applied** (`2013`, `2016`, `2020`, …). For `XSD` the schema used (`CPL-2016`); omitted for `IMFERNO`. |
| `CLAUSE` | Clause of that edition the rule comes from (`7.2.2`, `A.2`). For `IMFERNO` a group (`Package`, `Mxf`). |
| `Name` | The rule's name, unique within the spec. |

Each rule has a stable **rule id** `SPEC/Name` (e.g. `ST2067-3/SegmentDuration`)
that does not change when a clause is corrected. Below, one row per code: the
severity is the default of that edition.

"#;

fn escape(s: &str) -> String {
    s.replace('|', "\\|")
        .replace('\n', " ")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('{', "&#123;")
        .replace('}', "&#125;")
}

/// The first sentence of a description: the end of the first `. ` outside
/// brackets that a capital letter follows.
fn first_sentence(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b'.' if depth == 0
                && bytes.get(i + 1) == Some(&b' ')
                && bytes.get(i + 2).is_some_and(u8::is_ascii_uppercase) =>
            {
                return &s[..=i];
            }
            _ => {}
        }
    }
    s
}

fn spec_table(rules: &[&'static dyn AnyRule]) -> String {
    let mut out = String::from("| Code | Severity | Reports |\n|------|----------|---------|\n");
    for r in rules {
        for row in r.edition_rows() {
            let Some(code) = row.code else { continue };
            out.push_str(&format!(
                "| [`{code}`]({}) | {} | {} |\n",
                crate::standards::rule_link(r.spec(), &code),
                crate::standards::severity_short(row.default_severity),
                escape(first_sentence(r.description()))
            ));
        }
    }
    out
}

pub(crate) fn codes_page() -> String {
    let mut s = String::from(INTRO);
    for (spec, rules) in catalogue::tables() {
        s.push_str(&format!("## {}\n\n", spec.title()));
        s.push_str(&spec_table(rules));
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every code of the catalogue is on the Rule Codes page once, linked
    /// to the page of its standard.
    #[test]
    fn codes_page_frontmatter_is_plain_yaml() {
        // An unquoted ": " inside a value breaks the YAML, and the page then
        // shows the frontmatter as text.
        let page = codes_page();
        let front = page.split("---").nth(1).expect("frontmatter");
        for line in front.lines().filter(|l| !l.trim().is_empty()) {
            let (_, value) = line.split_once(": ").expect("key: value");
            assert!(
                !value.contains(": "),
                "unquoted colon in frontmatter: {line}"
            );
        }
    }

    #[test]
    fn codes_page_lists_every_code_once() {
        let page = codes_page();
        for r in catalogue::all() {
            for row in r.edition_rows() {
                let Some(code) = row.code else { continue };
                let cell = format!(
                    "| [`{code}`]({}) |",
                    crate::standards::rule_link(r.spec(), &code)
                );
                assert_eq!(page.matches(&cell).count(), 1, "{code}");
            }
        }
    }

    #[test]
    fn first_sentence_skips_brackets() {
        assert_eq!(first_sentence("A b (e.g. C d). E f."), "A b (e.g. C d).");
        assert_eq!(first_sentence("One sentence."), "One sentence.");
    }
}
