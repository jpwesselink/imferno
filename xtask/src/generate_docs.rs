//! Generates the data of the docs site from the rule catalogue, the
//! requirement lists and the tests: the standards table and one page per
//! standard (see [`crate::standards`]), the sidebar entries of those pages,
//! the Rule Codes table, the numbers of the testing guide (see
//! [`crate::testing`]), the playground's rule list and the traceability
//! matrix (see [`crate::traceability`]). None of it is committed: the docs
//! build and the dev server run this first. The pages' text is hand-written
//! MDX (`reference/standards.mdx`, `reference/codes.mdx`,
//! `guide/testing.mdx`, `templates/standard.mdx`); what is and is not
//! checked of each standard is in `templates/notes/<standard>.md`.

use imferno_core::catalogue;
use imferno_core::diagnostics::rule::AnyRule;

use std::fs;
use std::path::{Path, PathBuf};

/// Every generated file: its path from the workspace root and contents.
pub fn files() -> Vec<(PathBuf, String)> {
    let scan = crate::test_scan::scan();
    if !scan.unknown.is_empty() {
        eprintln!("  tests name rules that are not in the catalogue:");
        for u in &scan.unknown {
            eprintln!("    {u}");
        }
    }
    let docs = Path::new("docs/content");
    let mut out: Vec<(PathBuf, String)> = Vec::new();
    for p in crate::standards::pages(&scan) {
        if let Some(mdx) = p.mdx {
            out.push((
                docs.join(format!("reference/requirements/{}.mdx", p.stem)),
                mdx,
            ));
        }
        let json = serde_json::to_string_pretty(&p.data).expect("serialise page data");
        out.push((
            docs.join(format!("components/standard-pages/{}.json", p.stem)),
            json + "\n",
        ));
    }
    let numbers = crate::testing::numbers(&scan);
    out.extend([
        (
            docs.join("components/standards.json"),
            crate::standards::json(),
        ),
        (
            docs.join("components/standards-sidebar.json"),
            crate::standards::sidebar_json(),
        ),
        (docs.join("components/codes.json"), codes_json()),
        (
            docs.join("components/testing.json"),
            crate::testing::json(&scan, &numbers),
        ),
        (
            docs.join("public/rules.json"),
            serde_json::to_string_pretty(&rules_json()).expect("serialise rules.json") + "\n",
        ),
        (
            docs.join("public/traceability.json"),
            crate::traceability::json(&scan),
        ),
        (
            docs.join("public/traceability.csv"),
            crate::traceability::csv(&scan),
        ),
    ]);
    out
}

pub fn run() {
    let root = crate::build_case::workspace_root();
    for dir in ["reference/requirements", "components/standard-pages"] {
        fs::create_dir_all(root.join("docs/content").join(dir)).expect("create output directory");
    }
    for (path, text) in files() {
        let path = root.join(path);
        fs::write(&path, text).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
        println!("  wrote {}", path.display());
    }
}

/// `docs/content/public/rules.json` for the playground's rule settings: one section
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

/// The Rule Codes table (`reference/codes.mdx`): per spec, every code
/// with its default severity and the first sentence of what it reports,
/// linked to the rule on its standard's page.
pub(crate) fn codes_json() -> String {
    let sections: Vec<serde_json::Value> = catalogue::tables()
        .into_iter()
        .map(|(spec, rules)| {
            serde_json::json!({
                "title": spec.title(),
                "rows": spec_rows(&rules),
            })
        })
        .collect();
    serde_json::to_string_pretty(&sections).expect("serialise codes.json") + "\n"
}

fn escape(s: &str) -> String {
    s.replace('\n', " ")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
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

fn spec_rows(rules: &[&'static dyn AnyRule]) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    for r in rules {
        for row in r.edition_rows() {
            let Some(code) = row.code else { continue };
            out.push(serde_json::json!({
                "code": code,
                "link": crate::standards::rule_link(r.spec(), &code),
                "severity": crate::standards::severity_short(row.default_severity),
                "reports": crate::html::html(&escape(first_sentence(r.description()))),
            }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn docs_file(path: &str) -> String {
        std::fs::read_to_string(
            crate::build_case::workspace_root()
                .join("docs/content")
                .join(path),
        )
        .unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    /// The hand-written pages and the generated ones. Each page's front
    /// matter is plain YAML: an unquoted ": " inside a value breaks it, and
    /// the page then shows the front matter as text.
    #[test]
    fn frontmatter_is_plain_yaml() {
        let mut pages: Vec<(String, String)> = [
            "reference/standards.mdx",
            "reference/codes.mdx",
            "guide/testing.mdx",
            "reference/requirements/imferno-checks.mdx",
        ]
        .iter()
        .map(|p| (p.to_string(), docs_file(p)))
        .collect();
        pages.extend(
            crate::standards::pages(&crate::test_scan::Scan::default())
                .into_iter()
                .filter_map(|p| Some((p.stem, p.mdx?))),
        );
        for (name, page) in pages {
            let front = page.split("---").nth(1).expect("frontmatter");
            for line in front.lines().filter(|l| !l.trim().is_empty()) {
                let (_, value) = line.split_once(": ").expect("key: value");
                assert!(
                    !value.contains(": "),
                    "{name}: unquoted colon in frontmatter: {line}"
                );
            }
        }
    }

    /// Every code of the catalogue is in the Rule Codes table once, linked
    /// to the page of its standard.
    #[test]
    fn codes_table_lists_every_code_once() {
        let sections: serde_json::Value = serde_json::from_str(&codes_json()).unwrap();
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        for row in sections
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["rows"].as_array().unwrap())
        {
            let code = row["code"].as_str().unwrap().to_string();
            let link = row["link"].as_str().unwrap().to_string();
            assert!(seen.insert(code.clone(), link).is_none(), "{code} twice");
        }
        let mut n = 0;
        for r in catalogue::all() {
            for row in r.edition_rows() {
                let Some(code) = row.code else { continue };
                assert_eq!(
                    seen.get(&code),
                    Some(&crate::standards::rule_link(r.spec(), &code)),
                    "{code}"
                );
                n += 1;
            }
        }
        assert_eq!(seen.len(), n);
    }

    /// The Rule Codes page has a heading per spec of the catalogue, in its
    /// order, each followed by that spec's table: the headings are in the
    /// MDX so that the page's outline lists them.
    #[test]
    fn codes_page_has_a_heading_per_spec() {
        let page = docs_file("reference/codes.mdx");
        let found: Vec<(String, String)> =
            regex::Regex::new(r#"(?m)^## (.+)\n\n<RuleCodeTable title="([^"]+)" />$"#)
                .unwrap()
                .captures_iter(&page)
                .map(|c| (c[1].to_string(), c[2].to_string()))
                .collect();
        let want: Vec<(String, String)> = catalogue::tables()
            .into_iter()
            .map(|(spec, _)| (spec.title().to_string(), spec.title().to_string()))
            .collect();
        assert_eq!(found, want, "reference/codes.mdx: one `## <title>` and `<RuleCodeTable title=\"<title>\" />` per spec");
    }

    /// The hand-written pages only use numbers the generated data has:
    /// every `name.key.key` of an imported JSON file resolves in it.
    #[test]
    fn pages_use_only_generated_keys() {
        let files: BTreeMap<String, String> = files()
            .into_iter()
            .map(|(p, text)| (p.to_string_lossy().replace("docs/content/", ""), text))
            .collect();
        let import = regex::Regex::new(r#"import (\w+) from '([./]*)([\w/.-]+\.json)'"#).unwrap();
        let mut checked = 0;
        for page in [
            "reference/standards.mdx",
            "reference/codes.mdx",
            "guide/testing.mdx",
        ] {
            let text = docs_file(page);
            for c in import.captures_iter(&text) {
                let name = &c[1];
                let file = c[3].to_string();
                let data: serde_json::Value = serde_json::from_str(
                    files
                        .get(&file)
                        .unwrap_or_else(|| panic!("{page}: {file} is not generated")),
                )
                .unwrap();
                let uses = regex::Regex::new(&format!(r"\b{name}((?:\.[A-Za-z]\w*)+)")).unwrap();
                for u in uses.captures_iter(&text) {
                    let mut v = &data;
                    for key in u[1].trim_start_matches('.').split('.') {
                        if key == "length" && v.is_array() {
                            break;
                        }
                        v = v
                            .get(key)
                            .unwrap_or_else(|| panic!("{page}: {name}{} is not in {file}", &u[1]));
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked > 30, "only {checked} uses checked");
    }

    #[test]
    fn first_sentence_skips_brackets() {
        assert_eq!(first_sentence("A b (e.g. C d). E f."), "A b (e.g. C d).");
        assert_eq!(first_sentence("One sentence."), "One sentence.");
    }
}
