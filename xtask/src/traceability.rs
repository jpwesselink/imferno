//! The traceability matrix: per requirement of each edition, the chain
//! spec → edition → clause → requirement → rules → tests, written as
//! `docs/content/public/traceability.json` and `.csv`.
//!
//! The requirements come from [`imferno_core::requirements`], the rules
//! from the catalogue, the tests from [`crate::test_scan`]. A rule counts
//! as tested when a test asserts that it fires; a test that only asserts
//! it does not fire leaves it untested ("negative only"). Rules without
//! such a test are listed in `xtask/known-untested.txt`; the tests below
//! fail when a rule without a test is not listed, a listed rule has one,
//! or the list grows past [`tests::CEILING`], so the list can only shrink.

use std::collections::BTreeSet;

use imferno_core::catalogue;
use imferno_core::diagnostics::rule::Spec;
use imferno_core::requirements::{self, Coverage, Req};

use crate::test_scan::{Scan, TestId};

/// The page of each edition on pub.smpte.org (the document itself is
/// behind it), or the full address of a W3C document. Editions as the
/// rule catalogue labels them.
const DOCUMENTS: &[(Spec, &str, &str)] = &[
    (Spec::St377_1, "2011", "st377-1/20110607-pub"),
    // The 2011 text with Amendment 1:2012 and Amendment 2:2012, three
    // documents: the standard's page lists them all.
    (Spec::St377_1, "2011-Am1-Am2", "st377-1"),
    (Spec::St377_1, "2019", "st377-1/20191128-pub"),
    (Spec::St377_4, "2012", "st377-4/20120314-pub"),
    (Spec::St377_4, "2021", "st377-4/20210205-pub"),
    (Spec::St382, "2007", "st382/20070710-pub"),
    // The 2007 text with Amendment 1:2012 and Amendment 2:2013, three
    // documents: the standard's page lists them all.
    (Spec::St382, "2007-Am1-Am2", "st382"),
    (Spec::St382, "2023", "st382/20220608-pub"),
    (Spec::St429_5, "2009", "st429-5/20090309-pub"),
    (Spec::St429_5, "2017", "st429-5/20171227-pub"),
    (Spec::St429_6, "2006", "st429-6/20061003-pub"),
    (Spec::St429_8, "2007", "st429-8/20070625-pub"),
    (Spec::St429_9, "2014", "st429-9/20141124-pub"),
    (Spec::St430_2, "2006", "st430-2/20061003-pub"),
    (Spec::St430_2, "2017", "st430-2/20170112-pub"),
    (Spec::St436_1, "2013", "st436-1/20131106-pub"),
    (Spec::St2052_1, "2010", "st2052-1/20101203-pub"),
    (Spec::St2065_5, "2016", "st2065-5/20161011-pub"),
    (Spec::St2067_2, "2013", "st2067-2/20130829-pub"),
    (Spec::St2067_2, "2016", "st2067-2/20160518-pub"),
    (Spec::St2067_2, "2020", "st2067-2/20200407-pub"),
    (Spec::St2067_3, "2013", "st2067-3/20130221-pub"),
    (Spec::St2067_3, "2016", "st2067-3/20160518-pub"),
    (Spec::St2067_3, "2020", "st2067-3/20200407-pub"),
    (Spec::St2067_5, "2013", "st2067-5/20130221-pub"),
    (Spec::St2067_5, "2020", "st2067-5/20200407-pub"),
    (Spec::St2067_8, "2013", "st2067-8/20130829-pub"),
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
    // W3C Recommendations, by their full address on w3.org.
    (
        Spec::Imsc1,
        "1.0",
        "https://www.w3.org/TR/2016/REC-ttml-imsc1-20160421/",
    ),
    (
        Spec::Imsc1,
        "1.1",
        "https://www.w3.org/TR/2018/REC-ttml-imsc1.1-20181108/",
    ),
];

/// The page of `spec`'s `edition` on pub.smpte.org, or on w3.org for a W3C
/// document.
pub fn document_url(spec: Spec, edition: &str) -> Option<String> {
    DOCUMENTS
        .iter()
        .find(|(s, e, _)| *s == spec && *e == edition)
        .map(|(_, _, path)| {
            if path.starts_with("https://") {
                path.to_string()
            } else {
                format!("https://pub.smpte.org/doc/{path}/")
            }
        })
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

/// The rules of the catalogue without a test that asserts they fire.
pub fn untested(scan: &Scan) -> Vec<String> {
    catalogue::all()
        .map(|r| r.id().0)
        .filter(|id| scan.tests_of(id, None).is_empty())
        .collect()
}

/// The untested rules that a test asserts do not fire.
pub fn negative_only(scan: &Scan) -> Vec<String> {
    untested(scan)
        .into_iter()
        .filter(|id| !scan.negative_tests_of(id).is_empty())
        .collect()
}

/// A rule a requirement names: the code findings carry for this edition
/// (the rule id for a rule of another spec) and the rule id.
pub struct RuleRef {
    pub code: String,
    pub id: String,
    /// The rule's own spec.
    pub spec: Spec,
    /// The edition the rule's tests have to name, if any: this edition
    /// for a rule of the requirement's own spec.
    pub edition: Option<&'static str>,
    /// The rule exists in one edition only, so its id names that edition.
    pub single: bool,
}

pub fn rule_refs(r: &Req, spec: Spec, edition: &'static str) -> Vec<RuleRef> {
    r.rules
        .iter()
        .map(|name| rule_ref(spec, edition, name))
        .collect()
}

/// A rule a requirement of `spec` names: its code in `edition` when it
/// is a rule of `spec`, else its id.
pub fn rule_ref(spec: Spec, edition: &'static str, name: &str) -> RuleRef {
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
        spec: rule.spec(),
        edition: own.then_some(edition),
        single: rule.edition_labels().len() <= 1,
    }
}

/// The tests of a requirement: those that assert one of its rules fires,
/// naming this edition or no edition.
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
    /// Rules with a test that asserts they fire.
    pub rules_tested: usize,
    /// Rules whose tests only assert they do not fire.
    pub rules_negative_only: usize,
    pub tests: usize,
    pub checked: usize,
    /// Checked requirements with a positive test for each of their rules.
    pub checked_tested: usize,
    /// Of those, the ones where each rule's test names the edition.
    pub checked_explicit: usize,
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
        rules_negative_only: negative_only(scan).len(),
        tests: scan.tests,
        checked: checked.len(),
        checked_tested: checked.iter().filter(|r| fully_tested(scan, r)).count(),
        checked_explicit: checked
            .iter()
            .filter(|r| fully_tested(scan, r) && edition_explicit(scan, r))
            .count(),
    }
}

/// Every rule of the row has a test that asserts it fires, naming the
/// row's edition or no edition.
pub fn fully_tested(scan: &Scan, row: &Row) -> bool {
    row.rules
        .iter()
        .all(|r| !scan.tests_of(&r.id, r.edition).is_empty())
}

/// Every rule of the row has a test that asserts it fires and names the
/// edition: the rule's code in the row's edition, or its id when the rule
/// exists in one edition only.
pub fn edition_explicit(scan: &Scan, row: &Row) -> bool {
    row.rules.iter().all(|r| {
        !scan
            .explicit_tests_of(&r.id, r.edition, r.single)
            .is_empty()
    })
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
            if !row.rules.is_empty() {
                v["testedInEdition"] = fully_tested(scan, row).into();
                v["editionExplicit"] =
                    (fully_tested(scan, row) && edition_explicit(scan, row)).into();
            }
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
            let names = |tests: Vec<&TestId>| -> Vec<String> {
                tests.into_iter().map(ToString::to_string).collect()
            };
            let tests = names(scan.tests_of(&id, None));
            let negative = names(scan.negative_tests_of(&id));
            serde_json::json!({ "id": id, "tests": tests, "negativeTests": negative })
        })
        .collect();
    let v = serde_json::json!({
        "generatedBy": "cargo xtask generate-docs",
        "counts": {
            "rules": t.rules,
            "rulesWithTests": t.rules_tested,
            "rulesWithoutTests": t.rules - t.rules_tested,
            "rulesNegativeOnly": t.rules_negative_only,
            "testFunctions": t.tests,
            "checkedRequirements": t.checked,
            "checkedRequirementsWithTests": t.checked_tested,
            "checkedRequirementsEditionExplicit": t.checked_explicit,
        },
        "definitions": {
            "rulesWithTests": "rules with at least one test that asserts the rule fires",
            "rulesNegativeOnly": "rules whose tests only assert that the rule does not fire; counted as without tests",
            "checkedRequirementsWithTests": "checked requirements with, for each of their rules, a test that asserts it fires and names that edition or no edition",
            "checkedRequirementsEditionExplicit": "of those, the requirements where each rule's test names the edition: the rule's code in that edition, or its id when the rule exists in one edition only",
        },
        "requirements": reqs,
        "rules": rules,
        "untestedRules": untested(scan),
        "negativeOnly": negative_only(scan),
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
        String::from("spec,edition,clause,n,strength,summary,status,reason,rules,tests,edition_explicit,document\n");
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
            match (
                row.rules.is_empty(),
                edition_explicit(scan, &row) && fully_tested(scan, &row),
            ) {
                (true, _) => String::new(),
                (false, b) => b.to_string(),
            },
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

    /// The most rules `known-untested.txt` may list. Lower it when the
    /// list shrinks; never raise it.
    pub const CEILING: usize = 51;

    /// Every rule has a test that asserts it fires, or is listed in
    /// known-untested.txt; a listed rule that has such a test now must
    /// come off the list, and the list stays under the ceiling.
    #[test]
    fn untested_rules_are_the_known_ones() {
        let untested: BTreeSet<String> = untested(scan()).into_iter().collect();
        let known: BTreeSet<String> = known_untested().into_iter().map(String::from).collect();
        let new: Vec<&String> = untested.difference(&known).collect();
        let fixed: Vec<&String> = known.difference(&untested).collect();
        assert!(
            new.is_empty(),
            "rules without a test that asserts they fire (add one): {new:?}"
        );
        assert!(
            fixed.is_empty(),
            "rules with a test now; remove them from xtask/known-untested.txt: {fixed:?}"
        );
        assert!(
            known.len() <= CEILING,
            "xtask/known-untested.txt lists {} rules, more than the ceiling of {CEILING}",
            known.len()
        );
    }

    /// Codes of checked requirements whose rule is tested in other
    /// editions only.
    const KNOWN_UNTESTED_IN_EDITION: &str = include_str!("../known-untested-in-edition.txt");

    /// The most codes `known-untested-in-edition.txt` may list.
    const EDITION_CEILING: usize = 55;

    /// The rules of a checked requirement have a test that asserts they
    /// fire in that edition (naming the edition or no edition), unless
    /// the rule has no such test at all and is listed as known, or its
    /// code is listed in known-untested-in-edition.txt.
    #[test]
    fn checked_requirements_have_tests() {
        let known = known_untested();
        let listed: BTreeSet<&str> = KNOWN_UNTESTED_IN_EDITION
            .lines()
            .map(|l| l.split('#').next().unwrap_or("").trim())
            .filter(|l| !l.is_empty())
            .collect();
        let mut missing = Vec::new();
        let mut untested_codes = BTreeSet::new();
        for row in rows(scan()) {
            if row.req.status != Coverage::Checked {
                continue;
            }
            for r in &row.rules {
                if known.contains(r.id.as_str()) {
                    continue;
                }
                if scan().tests_of(&r.id, r.edition).is_empty() {
                    untested_codes.insert(r.code.clone());
                    if listed.contains(r.code.as_str()) {
                        continue;
                    }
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
        let fixed: Vec<&&str> = listed
            .iter()
            .filter(|c| !untested_codes.contains(**c))
            .collect();
        assert!(
            fixed.is_empty(),
            "tested in their edition now; remove from xtask/known-untested-in-edition.txt: {fixed:?}"
        );
        assert!(listed.len() <= EDITION_CEILING);
    }

    /// Every edition of every catalogued or covered standard links to its
    /// document, also of a standard without rules of its own.
    #[test]
    fn every_edition_has_a_document() {
        let specs: BTreeSet<Spec> = catalogue::tables()
            .into_iter()
            .map(|(spec, _)| spec)
            .chain(requirements::SPECS_COVERED.iter().copied())
            .filter(|spec| !matches!(spec, Spec::Xsd | Spec::Imferno))
            .collect();
        for spec in specs {
            let editions = catalogue::editions(spec);
            assert!(!editions.is_empty(), "{spec} has no editions");
            for ed in editions {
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
