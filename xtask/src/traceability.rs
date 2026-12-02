//! The traceability matrix: per requirement of each edition, the chain
//! spec → edition → clause → requirement → rules → tests, written as
//! `docs/docs/public/traceability.json` and `.csv`.
//!
//! The requirements come from [`imferno_core::requirements`], the rules
//! from the catalogue, the tests from [`crate::test_scan`]. Rules without
//! a test are listed in `xtask/known-untested.txt`; the tests below fail
//! when a rule without a test is not listed, or a listed rule has one, so
//! the list can only shrink.

use std::collections::BTreeSet;

use imferno_core::catalogue;
use imferno_core::diagnostics::rule::Spec;
use imferno_core::requirements::{self, Coverage, Req};

use crate::test_scan::{Scan, TestId};

/// The page of each edition on pub.smpte.org (the document itself is
/// behind it). Editions as the rule catalogue labels them.
const DOCUMENTS: &[(Spec, &str, &str)] = &[
    (Spec::St377_1, "2011", "st377-1/20110607-pub"),
    (Spec::St377_1, "2019", "st377-1/20191128-pub"),
    (Spec::St377_4, "2012", "st377-4/20120314-pub"),
    (Spec::St377_4, "2021", "st377-4/20210205-pub"),
    (Spec::St429_8, "2007", "st429-8/20070625-pub"),
    (Spec::St429_9, "2014", "st429-9/20141124-pub"),
    (Spec::St430_2, "2006", "st430-2/20061003-pub"),
    (Spec::St430_2, "2017", "st430-2/20170112-pub"),
    (Spec::St2065_5, "2016", "st2065-5/20161011-pub"),
    (Spec::St2067_2, "2013", "st2067-2/20130829-pub"),
    (Spec::St2067_2, "2016", "st2067-2/20160518-pub"),
    (Spec::St2067_2, "2020", "st2067-2/20200407-pub"),
    (Spec::St2067_3, "2013", "st2067-3/20130221-pub"),
    (Spec::St2067_3, "2016", "st2067-3/20160518-pub"),
    (Spec::St2067_3, "2020", "st2067-3/20200407-pub"),
    (Spec::St2067_5, "2013", "st2067-5/20130221-pub"),
    (Spec::St2067_5, "2020", "st2067-5/20200407-pub"),
    (Spec::St2067_9, "2018", "st2067-9/20180522-pub"),
    (Spec::St2067_20, "2013", "st2067-20/20130829-pub"),
    (Spec::St2067_20, "2016", "st2067-20/20160518-pub"),
    (Spec::St2067_21, "2014", "st2067-21/20140714-pub"),
    (Spec::St2067_21, "2016", "st2067-21/20160518-pub"),
    (Spec::St2067_21, "2020", "st2067-21/20200407-pub"),
    (Spec::St2067_21, "2023", "st2067-21/20221124-pub"),
    (Spec::St2067_21, "2026", "st2067-21/20260723-pub"),
    (Spec::St2067_50, "2018", "st2067-50/20180212-pub"),
    (Spec::St2067_100, "2014", "st2067-100/20141212-pub"),
    (Spec::St2067_101, "2014", "st2067-101/20141212-pub"),
    (Spec::St2067_101, "2018", "st2067-101/20180222-pub"),
    (Spec::St2067_102, "2014", "st2067-102/20141212-pub"),
    (Spec::St2067_102, "2017", "st2067-102/20170830-pub"),
    (Spec::St2067_102, "2022", "st2067-102/20220404-pub"),
    (Spec::St2067_103, "2014", "st2067-103/20141212-pub"),
    (Spec::St2067_103, "2021", "st2067-103/20201109-pub"),
    (Spec::St2067_201, "2019", "st2067-201/20190619-pub"),
    (Spec::St2067_201, "2021", "st2067-201/20201109-pub"),
    (Spec::St2067_201, "2026", "st2067-201/20260325-pub"),
    (Spec::St2067_202, "2023", "st2067-202/20221124-pub"),
    (Spec::St2067_203, "2023", "st2067-203/20230927-pub"),
    (Spec::St2067_204, "2026-05", "st2067-204/20260527-pub"),
];

/// The page of `spec`'s `edition` on pub.smpte.org.
pub fn document_url(spec: Spec, edition: &str) -> Option<String> {
    DOCUMENTS
        .iter()
        .find(|(s, e, _)| *s == spec && *e == edition)
        .map(|(_, _, path)| format!("https://pub.smpte.org/doc/{path}/"))
}

/// Rules without a test, one rule id per line (`#` starts a comment).
const KNOWN_UNTESTED: &str = include_str!("../known-untested.txt");

pub fn known_untested() -> BTreeSet<&'static str> {
    KNOWN_UNTESTED
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .collect()
}

/// The rules of the catalogue without a test.
pub fn untested(scan: &Scan) -> Vec<String> {
    catalogue::all()
        .map(|r| r.id().0)
        .filter(|id| !scan.by_rule.contains_key(id))
        .collect()
}

/// A rule a requirement names: the code findings carry for this edition
/// (the rule id for a rule of another spec) and the rule id.
pub struct RuleRef {
    pub code: String,
    pub id: String,
    /// The edition the rule's tests have to name, if any: this edition
    /// for a rule of the requirement's own spec.
    pub edition: Option<&'static str>,
}

pub fn rule_refs(r: &Req, spec: Spec, edition: &'static str) -> Vec<RuleRef> {
    r.rules
        .iter()
        .map(|name| {
            let rule = requirements::resolve_rule(spec, name).expect("requirement rule exists");
            let own = rule.spec() == spec;
            let code = rule
                .edition_rows()
                .into_iter()
                .find(|e| own && e.edition == edition)
                .and_then(|e| e.code)
                .unwrap_or_else(|| rule.id().0);
            RuleRef {
                code,
                id: rule.id().0,
                edition: own.then_some(edition),
            }
        })
        .collect()
}

/// The tests of a requirement: those of its rules, for this edition.
pub fn tests_of(scan: &Scan, rules: &[RuleRef]) -> Vec<TestId> {
    let mut out: BTreeSet<TestId> = BTreeSet::new();
    for r in rules {
        out.extend(scan.tests_of(&r.id, r.edition).into_iter().cloned());
    }
    out.into_iter().collect()
}

/// `ST 2067-2`.
pub fn doc_label(spec: Spec) -> String {
    let id = spec.id();
    id.strip_prefix("ST")
        .map(|rest| format!("ST {rest}"))
        .unwrap_or_else(|| id.to_string())
}

/// One requirement of one edition.
pub struct Row {
    pub spec: Spec,
    pub edition: &'static str,
    pub req: Req,
    pub rules: Vec<RuleRef>,
    pub tests: Vec<TestId>,
}

/// Every requirement of every edition with a requirement list, the
/// not-applicable ones included.
pub fn rows(scan: &Scan) -> Vec<Row> {
    let mut out = Vec::new();
    for &spec in requirements::SPECS_COVERED {
        for edition in requirements::editions(spec) {
            for req in requirements::requirements(spec, edition).expect("edition has a list") {
                let rules = rule_refs(&req, spec, edition);
                let tests = tests_of(scan, &rules);
                out.push(Row {
                    spec,
                    edition,
                    req,
                    rules,
                    tests,
                });
            }
        }
    }
    out
}

/// The counts the standards page and the JSON give.
pub struct Totals {
    pub rules: usize,
    pub rules_tested: usize,
    pub tests: usize,
    pub checked: usize,
    pub checked_tested: usize,
}

pub fn totals(scan: &Scan, rows: &[Row]) -> Totals {
    let rules = catalogue::all().count();
    let checked: Vec<&Row> = rows
        .iter()
        .filter(|r| r.req.status == Coverage::Checked && !r.rules.is_empty())
        .collect();
    Totals {
        rules,
        rules_tested: rules - untested(scan).len(),
        tests: scan.tests,
        checked: checked.len(),
        checked_tested: checked.iter().filter(|r| fully_tested(scan, r)).count(),
    }
}

/// Every rule of the row has a test for its edition.
pub fn fully_tested(scan: &Scan, row: &Row) -> bool {
    row.rules
        .iter()
        .all(|r| !scan.tests_of(&r.id, r.edition).is_empty())
}

fn status(r: &Req) -> (&'static str, Option<&'static str>) {
    (r.status.label(), r.status.reason())
}

pub fn json(scan: &Scan) -> String {
    let rows = rows(scan);
    let t = totals(scan, &rows);
    let reqs: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            let r = &row.req;
            let (label, reason) = status(r);
            let mut v = serde_json::json!({
                "spec": doc_label(row.spec),
                "edition": row.edition,
                "clause": r.clause,
                "n": r.n,
                "strength": r.strength.label(),
                "summary": r.summary,
                "status": label,
                "rules": row.rules.iter().map(|x| x.code.clone()).collect::<Vec<_>>(),
                "tests": row.tests.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "document": document_url(row.spec, row.edition),
            });
            if let Some(reason) = reason {
                v["reason"] = reason.into();
            }
            if !r.of.is_empty() {
                v["conformsTo"] = r.of.into();
            }
            if let Some(inc) = r.inc {
                v["incorporates"] = inc.label().into();
            }
            if !r.open.is_empty() {
                v["openClauses"] = r.open.clone().into();
            }
            v
        })
        .collect();
    let rules: Vec<serde_json::Value> = catalogue::all()
        .map(|r| {
            let id = r.id().0;
            let tests: Vec<String> = scan
                .tests_of(&id, None)
                .into_iter()
                .map(ToString::to_string)
                .collect();
            serde_json::json!({ "id": id, "tests": tests })
        })
        .collect();
    let v = serde_json::json!({
        "generatedBy": "cargo xtask generate-docs",
        "counts": {
            "rules": t.rules,
            "rulesWithTests": t.rules_tested,
            "rulesWithoutTests": t.rules - t.rules_tested,
            "testFunctions": t.tests,
            "checkedRequirements": t.checked,
            "checkedRequirementsWithTests": t.checked_tested,
        },
        "requirements": reqs,
        "rules": rules,
        "untestedRules": untested(scan),
    });
    serde_json::to_string_pretty(&v).expect("serialise traceability.json") + "\n"
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn csv(scan: &Scan) -> String {
    let mut out =
        String::from("spec,edition,clause,n,strength,summary,status,reason,rules,tests,document\n");
    for row in rows(scan) {
        let r = &row.req;
        let (label, reason) = status(r);
        let fields = [
            doc_label(row.spec),
            row.edition.to_string(),
            r.clause.to_string(),
            r.n.to_string(),
            r.strength.label().to_string(),
            r.summary.to_string(),
            label.to_string(),
            reason.unwrap_or("").to_string(),
            row.rules
                .iter()
                .map(|x| x.code.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            row.tests
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" "),
            document_url(row.spec, row.edition).unwrap_or_default(),
        ];
        out.push_str(
            &fields
                .iter()
                .map(|f| csv_field(f))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_scan;
    use std::sync::OnceLock;

    fn scan() -> &'static Scan {
        static SCAN: OnceLock<Scan> = OnceLock::new();
        SCAN.get_or_init(test_scan::scan)
    }

    /// A rule id or display code in a test that is not in the catalogue
    /// is a typo: the test asserts on a finding that cannot occur.
    #[test]
    fn tests_name_only_rules_that_exist() {
        assert!(
            scan().unknown.is_empty(),
            "tests name rules that are not in the catalogue:\n{}",
            scan().unknown.join("\n")
        );
    }

    /// Every rule has a test, or is listed in known-untested.txt; a
    /// listed rule that has a test now must come off the list.
    #[test]
    fn untested_rules_are_the_known_ones() {
        let untested: BTreeSet<String> = untested(scan()).into_iter().collect();
        let known: BTreeSet<String> = known_untested().into_iter().map(String::from).collect();
        let new: Vec<&String> = untested.difference(&known).collect();
        let fixed: Vec<&String> = known.difference(&untested).collect();
        assert!(
            new.is_empty(),
            "rules without a test (add a test that asserts on them): {new:?}"
        );
        assert!(
            fixed.is_empty(),
            "rules with a test now; remove them from xtask/known-untested.txt: {fixed:?}"
        );
    }

    /// The rules of a checked requirement have a test for that edition,
    /// unless the rule has no test at all and is listed as known.
    #[test]
    fn checked_requirements_have_tests() {
        let known = known_untested();
        let mut missing = Vec::new();
        for row in rows(scan()) {
            if row.req.status != Coverage::Checked {
                continue;
            }
            for r in &row.rules {
                if known.contains(r.id.as_str()) {
                    continue;
                }
                if scan().tests_of(&r.id, None).is_empty() {
                    missing.push(format!(
                        "{} {} §{}: {}",
                        doc_label(row.spec),
                        row.edition,
                        row.req.clause,
                        r.code
                    ));
                }
            }
        }
        assert!(
            missing.is_empty(),
            "checked requirements whose rule has no test for that edition:\n{}",
            missing.join("\n")
        );
    }

    /// Every edition of every catalogued standard links to its document.
    #[test]
    fn every_edition_has_a_document() {
        for (spec, rules) in catalogue::tables() {
            if matches!(spec, Spec::Xsd | Spec::Imferno) {
                continue;
            }
            for ed in rules[0].edition_labels() {
                assert!(document_url(spec, ed).is_some(), "{spec} {ed}");
            }
        }
    }

    #[test]
    fn json_keeps_the_not_applicable_requirements() {
        let v: serde_json::Value = serde_json::from_str(&json(scan())).unwrap();
        let reqs = v["requirements"].as_array().unwrap();
        assert!(reqs.iter().any(|r| r["status"] == "Not applicable"));
        let n: usize = requirements::SPECS_COVERED
            .iter()
            .flat_map(|&s| {
                requirements::editions(s)
                    .into_iter()
                    .map(move |e| requirements::requirements(s, e).unwrap().len())
            })
            .sum();
        assert_eq!(reqs.len(), n);
    }

    #[test]
    fn csv_has_one_line_per_requirement() {
        let csv = csv(scan());
        let v: serde_json::Value = serde_json::from_str(&json(scan())).unwrap();
        // Summaries and reasons hold no line breaks.
        assert_eq!(
            csv.lines().count(),
            v["requirements"].as_array().unwrap().len() + 1
        );
    }
}
