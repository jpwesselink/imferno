//! Generates `docs/docs/reference/codes.md` — every rule of every spec, with
//! its per-edition table (clause, default severity), from the rule
//! catalogue — and `docs/docs/reference/standards.md`, the standards table
//! (see [`crate::standards`]), one page per standard (with the requirement
//! list where there is one) under `docs/docs/reference/requirements/`, plus the
//! same rows as `docs/docs/components/standards.json` for the homepage, the
//! sidebar entries of those pages (`docs/docs/components/standards-sidebar.json`)
//! and the traceability matrix (`docs/docs/public/traceability.json`, `.csv`,
//! see [`crate::traceability`]). No hand-editing.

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
title: Rule Codes
description: Every validation rule imferno checks, per spec and per edition.
---

Every finding names the rule it reports and the edition of the spec that was
applied, as a code like `ST2067-3:2016:7.2/SegmentDuration`. Use the rule
ids and codes to [configure rule severity](/guide/config).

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
that does not change when a clause is corrected; the clause and severity of
each edition live in the rule's edition table below.

In the tables, each edition column shows the clause and default severity.
`—` means the edition does not contain the rule. `✓` marks a row checked
against that edition's text; `†` a clause known or suspected to be wrong.
Unmarked rows are carried over from earlier catalogues and not yet checked.

"#;

fn severity_short(s: imferno_core::Severity) -> &'static str {
    match s {
        imferno_core::Severity::Critical => "critical",
        imferno_core::Severity::Error => "error",
        imferno_core::Severity::Warning => "warning",
        imferno_core::Severity::Info => "info",
    }
}

fn escape(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

fn spec_table(rules: &[&'static dyn AnyRule]) -> String {
    let Some(first) = rules.first() else {
        return String::new();
    };
    let editions = first.edition_labels();
    let single = editions.len() == 1 && editions[0].is_empty();
    let mut out = String::from("| Rule | Description | Category |");
    let mut sep = String::from("|------|-------------|----------|");
    for e in &editions {
        out.push_str(&format!(" {} |", if single { "Clause" } else { e }));
        sep.push_str("------|");
    }
    out.push('\n');
    out.push_str(&sep);
    out.push('\n');
    for r in rules {
        out.push_str(&format!(
            "| `{}` | {} | {} |",
            r.id(),
            escape(r.description()),
            r.category()
        ));
        for row in r.edition_rows() {
            let cell = match &row.clause {
                None if row.verified => "—✓".to_string(),
                None => "—".to_string(),
                Some(c) => {
                    let clause = if c.is_empty() { "·" } else { c.as_str() };
                    format!(
                        "{}{} {}",
                        clause,
                        if row.suspect {
                            "†"
                        } else if row.verified {
                            "✓"
                        } else {
                            ""
                        },
                        severity_short(row.default_severity)
                    )
                }
            };
            out.push_str(&format!(" {cell} |"));
        }
        out.push('\n');
    }
    out
}

fn codes_page() -> String {
    let mut s = String::from(INTRO);
    for (spec, rules) in catalogue::tables() {
        s.push_str(&format!("## {}\n\n", spec.title()));
        s.push_str(&spec_table(rules));
        s.push('\n');
    }
    s
}
