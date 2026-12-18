//! `cargo xtask rule-status [<spec>] [--json]`: the inventory of every
//! rule against the Definition of Done. Per rule: whether a requirement
//! names it, whether it has an interpretation note, its default severity,
//! the editions a test asserts it fires in (the traceability scan), its
//! sample package (the rule cases of `imferno_builder::rule_cases`), and
//! when it has none, the reason why.
//!
//! A rule without a package needs a reason. Some reasons follow from the
//! rule itself (an XML schema code, imferno's own reports); the rest are
//! kept in `corpus/rule-reasons.toml` (a rule that never fires alone, a
//! fault the file format cannot hold). A rule with neither is open;
//! `xtask/known-open-rules.txt` lists them and may only shrink (see the
//! tests). A rule that waits for a builder extension or for a base preset
//! of another edition is open too, and shows what it waits for.
//!
//! Every rule also has a kind: how a package breaks it (see the plan's
//! kinds of rules). For a rule with a package it comes from its mutation,
//! for one with a reason from that reason; for an open rule it is a guess
//! from its standard and category, marked as such.

use std::collections::{BTreeMap, BTreeSet};

use imferno_builder::rule_cases::RULE_MUTATIONS;
use imferno_core::catalogue;
use imferno_core::diagnostics::rule::{AnyRule, Spec};
use imferno_core::diagnostics::Category;
use serde::Deserialize;

use crate::test_scan::Scan;
use crate::testing::test_packages;
use crate::traceability;

#[cfg(test)]
/// The kinds a rule can have; `needs-builder:<what>` names the builder
/// extension it waits for.
pub const KINDS: &[&str] = &[
    "xml",
    "mxf-item",
    "mxf-structure",
    "package",
    "other-edition",
    "needs-builder",
    "essence-content",
    "never-alone",
    "schema",
    "imferno-internal",
];

#[cfg(test)]
/// Kinds whose reason says a package would add nothing; a rule with a
/// package cannot have one of these.
const NO_PACKAGE_KINDS: &[&str] = &["never-alone", "schema"];

/// Kinds that say what a package needs, not why it adds nothing: a rule
/// of one of these kinds stays open (plan §3a).
const OPEN_KINDS: &[&str] = &["needs-builder", "other-edition"];

/// The committed reasons, `corpus/rule-reasons.toml`.
const REASONS: &str = include_str!("../../corpus/rule-reasons.toml");

#[cfg(test)]
/// The rules with neither a package nor a reason, one rule id per line.
const KNOWN_OPEN: &str = include_str!("../known-open-rules.txt");

/// One entry of `corpus/rule-reasons.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Override {
    pub kind: String,
    /// Why the rule has no sample package. Absent: the entry only sets
    /// the kind, and the rule stays open.
    pub reason: Option<String>,
}

/// Rule id → its entry in `corpus/rule-reasons.toml`.
pub fn overrides() -> BTreeMap<String, Override> {
    toml::from_str(REASONS).unwrap_or_else(|e| panic!("corpus/rule-reasons.toml: {e}"))
}

#[cfg(test)]
pub fn known_open() -> BTreeSet<&'static str> {
    KNOWN_OPEN
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .collect()
}

/// The edition of each standard the rule cases build on: the base preset
/// (`app2e2020-base`) is an App #2E 2020 package.
const BASE_EDITIONS: &[(Spec, &str)] = &[
    (Spec::St2067_2, "2020"),
    (Spec::St2067_3, "2020"),
    (Spec::St2067_5, "2020"),
    (Spec::St2067_21, "2020"),
    (Spec::St377_1, "2011"),
    (Spec::St377_4, "2012"),
    (Spec::St429_5, "2017"),
    (Spec::St429_8, "2007"),
    (Spec::St429_9, "2014"),
    (Spec::St436_1, "2013"),
];

/// The builder extension a standard's packages wait for, if any.
fn builder_needed(spec: Spec) -> Option<(&'static str, &'static str)> {
    Some(match spec {
        Spec::St2067_201 => ("iab", "IAB Track Files"),
        Spec::St2067_202 => ("isxd", "ISXD Track Files"),
        Spec::St2067_203 => ("s-adm", "S-ADM Track Files"),
        Spec::St2067_204 => ("adm", "ADM audio Track Files"),
        Spec::St2067_50 | Spec::St2065_5 => ("aces", "App #5 ACES packages"),
        Spec::St429_6 => ("encryption", "encrypted Track Files"),
        Spec::St430_2 => ("signature", "signed documents and their certificates"),
        _ => return None,
    })
}

/// One edition of a rule.
#[derive(Debug, Clone)]
pub struct EditionStatus {
    pub edition: String,
    pub code: String,
    pub severity: &'static str,
    /// A requirement of this edition (or of another standard) names it.
    pub linked: bool,
    pub interpreted: bool,
    /// A test asserts it fires in this edition (or without naming one).
    pub tested: bool,
    /// The case name of its sample package.
    pub package: Option<String>,
}

/// One rule.
#[derive(Debug, Clone)]
pub struct RuleStatus {
    pub id: String,
    pub spec: Spec,
    pub editions: Vec<EditionStatus>,
    pub kind: String,
    /// `recipe`, `override`, `derived` or `guess`.
    pub kind_source: &'static str,
    /// Why there is no sample package (only for a rule without one).
    pub reason: Option<String>,
    /// What an open rule waits for: a builder extension or another base
    /// preset (kinds in [`OPEN_KINDS`]).
    pub blocker: Option<String>,
}

impl RuleStatus {
    pub fn has_package(&self) -> bool {
        self.editions.iter().any(|e| e.package.is_some())
    }
    #[cfg(test)]
    pub fn is_open(&self) -> bool {
        !self.has_package() && self.reason.is_none()
    }
    /// `package`, `reason` or `open`.
    pub fn state(&self) -> &'static str {
        if self.has_package() {
            "package"
        } else if self.reason.is_some() {
            "reason"
        } else {
            "open"
        }
    }
    /// The kind without its `:<what>`.
    pub fn kind_family(&self) -> &str {
        self.kind.split(':').next().unwrap_or(&self.kind)
    }
}

/// The kind of a rule from the first target of its mutation.
fn kind_of_target(target: &str) -> &'static str {
    if ["cpl/", "pkl/", "assetmap/", "opl/", "scm/"]
        .iter()
        .any(|d| target.starts_with(d))
    {
        "xml"
    } else if target.starts_with("trackfile/") && target.contains("/item/") {
        "mxf-item"
    } else if target.starts_with("trackfile/") || target.starts_with("klv/") {
        "mxf-structure"
    } else {
        "package"
    }
}

/// A guess at the kind of an open rule, from its standard and category.
fn guess_kind(r: &dyn AnyRule) -> &'static str {
    match r.spec() {
        Spec::St2067_3 | Spec::St429_8 | Spec::St429_9 => "xml",
        Spec::St377_1 | Spec::St377_4 | Spec::St2067_5 => "mxf-structure",
        _ => match r.category() {
            Category::Structure | Category::Schema | Category::Timing => "xml",
            Category::Container => "mxf-structure",
            Category::Asset | Category::Reference => "package",
            Category::Encoding | Category::Subtitle => "essence-content",
            _ => "mxf-item",
        },
    }
}

/// The kind that follows from the rule itself, if any, with its reason,
/// or for a kind in [`OPEN_KINDS`] what the rule waits for.
fn derived(r: &dyn AnyRule) -> Option<(String, String)> {
    let spec = r.spec();
    if spec == Spec::Xsd {
        return Some((
            "schema".into(),
            "Reported by the XML schema validator; one package per schema covers its codes.".into(),
        ));
    }
    if *r.category() == Category::Schema {
        return Some((
            "schema".into(),
            "A schema rule, reported by the XML schema validator; the documents of crates/imferno-core/tests/xsd_named_rules.rs, built from the schema, make it fire.".into(),
        ));
    }
    if spec == Spec::Imferno {
        return Some((
            "imferno-internal".into(),
            "imferno's own report, not a requirement of a standard.".into(),
        ));
    }
    let name = r.name();
    let builder = if name.starts_with("FrameIntegrity") {
        // ST 2067-2 frame integrity: an Image Track File encrypted per
        // ST 429-6 with the null cipher and a MIC.
        Some(("encryption", "encrypted Track Files"))
    } else if (name.starts_with("Signature") || name.starts_with("Signer"))
        && !matches!(name, "SignatureWithoutSigner" | "SignerWithoutSignature")
    {
        Some(("signature", "signed documents and their certificates"))
    } else {
        builder_needed(spec)
    };
    if let Some((what, label)) = builder {
        return Some((
            format!("needs-builder:{what}"),
            format!("Open — needs {label} in the builder."),
        ));
    }
    if spec == Spec::St2067_20 {
        return Some((
            "other-edition".into(),
            "Open — needs an App #2 base package.".into(),
        ));
    }
    if let Some((_, base)) = BASE_EDITIONS.iter().find(|(s, _)| *s == spec) {
        let editions: Vec<String> = r
            .edition_rows()
            .into_iter()
            .filter(|e| e.code.is_some())
            .map(|e| e.edition)
            .collect();
        if !editions.iter().any(|e| e == base) {
            return Some((
                "other-edition".into(),
                format!("Open — needs a {} base package.", editions.join(" or ")),
            ));
        }
    }
    None
}

/// The status of every rule, in catalogue order.
pub fn statuses(scan: &Scan) -> Vec<RuleStatus> {
    let packages = test_packages();
    let overrides = overrides();
    // (rule id, edition) a requirement names; `None`: a requirement of
    // another standard names it.
    let mut linked: BTreeSet<(String, Option<&'static str>)> = BTreeSet::new();
    for row in traceability::rows(scan) {
        for r in row.rules {
            linked.insert((r.id, r.edition));
        }
    }
    // The rules only a version file with its original shows, each the
    // sample package of a supplemental case: the case recipes parsed once.
    let supplemental: BTreeSet<String> = imferno_builder::supplemental_cases::SUPPLEMENTAL_CASES
        .iter()
        .filter_map(|t| {
            imferno_builder::supplemental_cases::covered_rule(
                &imferno_builder::Recipe::from_toml(t).expect("a supplemental case"),
            )
        })
        .map(|code| {
            let spec = code.split(':').next().unwrap_or("");
            let name = code.rsplit('/').next().unwrap_or("");
            format!("{spec}/{name}")
        })
        .collect();
    let mut out = Vec::new();
    for r in catalogue::all() {
        let id = r.id().0;
        let editions: Vec<EditionStatus> = r
            .edition_rows()
            .into_iter()
            .filter_map(|e| {
                let code = e.code?;
                let ed = e.edition;
                let is_linked = linked.contains(&(id.clone(), None))
                    || linked
                        .iter()
                        .any(|(i, x)| *i == id && x.is_some_and(|x| x == ed));
                Some(EditionStatus {
                    tested: !scan.tests_of(&id, Some(&ed)).is_empty(),
                    package: packages.get(&code).map(|p| p.name.clone()),
                    severity: crate::standards::severity_short(e.default_severity),
                    linked: is_linked,
                    interpreted: e.interpretation.is_some(),
                    edition: ed,
                    code,
                })
            })
            .collect();
        let mutation = RULE_MUTATIONS.iter().find(|m| m.rule_id() == id);
        let (kind, kind_source, reason) = if let Some(m) = mutation {
            let target = m.mutations.first().map(|t| t.0).unwrap_or("");
            (kind_of_target(target).to_string(), "recipe", None)
        } else if supplemental.contains(&id) {
            ("package".to_string(), "recipe", None)
        } else if let Some(o) = overrides.get(&id) {
            (o.kind.clone(), "override", o.reason.clone())
        } else if let Some((k, why)) = derived(r) {
            (k, "derived", Some(why))
        } else {
            (guess_kind(r).to_string(), "guess", None)
        };
        let family = kind.split(':').next().unwrap_or("");
        let (reason, blocker) = if OPEN_KINDS.contains(&family) {
            (None, reason)
        } else {
            (reason, None)
        };
        out.push(RuleStatus {
            id,
            spec: r.spec(),
            editions,
            kind,
            kind_source,
            reason,
            blocker,
        });
    }
    out
}

/// The status of every rule, once per process.
pub fn all() -> &'static [RuleStatus] {
    static ALL: std::sync::OnceLock<Vec<RuleStatus>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| statuses(&crate::test_scan::scan()))
}

/// For the docs: why a rule has no sample package, or what it waits for.
pub fn reason(id: &str) -> Option<&'static str> {
    all()
        .iter()
        .find(|s| s.id == id && !s.has_package())
        .and_then(|s| s.reason.as_deref().or(s.blocker.as_deref()))
}

/// `ST2067-3`, `st2067-3` and `2067-3` all name ST 2067-3.
fn spec_matches(spec: Spec, filter: &str) -> bool {
    let id = spec.id().to_ascii_lowercase();
    let f = filter.to_ascii_lowercase();
    id == f || id.strip_prefix("st") == Some(f.as_str())
}

/// The editions of `xs` where `f` holds, or `all` / `—`.
fn editions_where(xs: &[EditionStatus], f: impl Fn(&EditionStatus) -> bool) -> String {
    let yes: Vec<&str> = xs
        .iter()
        .filter(|e| f(e))
        .map(|e| e.edition.as_str())
        .collect();
    if yes.is_empty() {
        "—".into()
    } else if yes.len() == xs.len() {
        "all".into()
    } else {
        yes.join(",")
    }
}

fn distinct<'a>(xs: impl Iterator<Item = &'a str>) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for x in xs {
        if !seen.contains(&x) {
            seen.push(x);
        }
    }
    seen.join("/")
}

/// Counts per state, and per kind.
#[derive(Debug, Default, serde::Serialize)]
pub struct Totals {
    pub rules: usize,
    pub package: usize,
    pub reason: usize,
    pub open: usize,
    /// Kind family → (package, reason, open).
    pub kinds: BTreeMap<String, [usize; 3]>,
}

pub fn totals<'a>(xs: impl Iterator<Item = &'a RuleStatus>) -> Totals {
    let mut t = Totals::default();
    for s in xs {
        t.rules += 1;
        let i = match s.state() {
            "package" => {
                t.package += 1;
                0
            }
            "reason" => {
                t.reason += 1;
                1
            }
            _ => {
                t.open += 1;
                2
            }
        };
        t.kinds.entry(s.kind_family().to_string()).or_default()[i] += 1;
    }
    t
}

fn json(xs: &[&RuleStatus]) -> String {
    let rules: Vec<serde_json::Value> = xs
        .iter()
        .map(|s| {
            serde_json::json!({
                "id": s.id,
                "spec": s.spec.id(),
                "state": s.state(),
                "kind": s.kind,
                "kindSource": s.kind_source,
                "reason": s.reason,
                "blocker": s.blocker,
                "editions": s.editions.iter().map(|e| serde_json::json!({
                    "edition": e.edition,
                    "code": e.code,
                    "severity": e.severity,
                    "requirement": e.linked,
                    "interpretation": e.interpreted,
                    "positiveTest": e.tested,
                    "package": e.package,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let v = serde_json::json!({
        "totals": totals(xs.iter().copied()),
        "rules": rules,
    });
    serde_json::to_string_pretty(&v).expect("json") + "\n"
}

fn table(xs: &[&RuleStatus]) -> String {
    let mut s = String::new();
    let line = |s: &mut String, c: [&str; 9]| {
        s.push_str(&format!(
            "{:<52} {:<14} {:<5} {:<6} {:<12} {:<14} {:<6} {:<26} {}\n",
            c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[8]
        ));
    };
    line(
        &mut s,
        [
            "Rule", "Editions", "Req", "Interp", "Severity", "Test", "Pkg", "Kind", "Reason",
        ],
    );
    for r in xs {
        let eds = &r.editions;
        let req = editions_where(eds, |e| e.linked);
        let interp = editions_where(eds, |e| e.interpreted);
        let sev = distinct(eds.iter().map(|e| e.severity));
        let pkg = editions_where(eds, |e| e.package.is_some());
        let kind = if r.kind_source == "guess" {
            format!("{}?", r.kind)
        } else {
            r.kind.clone()
        };
        line(
            &mut s,
            [
                &r.id,
                &distinct(eds.iter().map(|e| e.edition.as_str())),
                &req,
                &interp,
                &sev,
                &editions_where(eds, |e| e.tested),
                &pkg,
                &kind,
                r.reason.as_deref().or(r.blocker.as_deref()).unwrap_or(""),
            ],
        );
        // One row per edition where the editions differ.
        let differs = eds.windows(2).any(|w| {
            (w[0].severity, w[0].linked, w[0].interpreted, w[0].tested)
                != (w[1].severity, w[1].linked, w[1].interpreted, w[1].tested)
                || w[0].package.is_some() != w[1].package.is_some()
        });
        if differs {
            for e in eds {
                let yn = |b: bool| if b { "yes" } else { "—" };
                line(
                    &mut s,
                    [
                        &format!("  {}", e.code),
                        &e.edition,
                        yn(e.linked),
                        yn(e.interpreted),
                        e.severity,
                        yn(e.tested),
                        yn(e.package.is_some()),
                        "",
                        "",
                    ],
                );
            }
        }
    }
    let t = totals(xs.iter().copied());
    s.push_str(&format!(
        "\n{} rules: {} with a sample package, {} with a reason, {} open\n",
        t.rules, t.package, t.reason, t.open
    ));
    for (kind, [p, r, o]) in &t.kinds {
        s.push_str(&format!(
            "  {kind:<18} {p:>4} package {r:>4} reason {o:>4} open\n"
        ));
    }
    s
}

pub fn run(args: impl Iterator<Item = String>) {
    let mut as_json = false;
    let mut filter = None;
    for a in args {
        match a.as_str() {
            "--json" => as_json = true,
            "-h" | "--help" => {
                eprintln!("usage: cargo xtask rule-status [<spec>] [--json]");
                return;
            }
            s if s.starts_with('-') => {
                eprintln!("unknown option {s}; usage: cargo xtask rule-status [<spec>] [--json]");
                std::process::exit(1);
            }
            s => filter = Some(s.to_string()),
        }
    }
    let xs: Vec<&RuleStatus> = all()
        .iter()
        .filter(|s| filter.as_deref().is_none_or(|f| spec_matches(s.spec, f)))
        .collect();
    if xs.is_empty() {
        eprintln!("no rules for {}", filter.unwrap_or_default());
        std::process::exit(1);
    }
    print!("{}", if as_json { json(&xs) } else { table(&xs) });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The most rules `known-open-rules.txt` may list. It may only
    /// shrink, and it is 0: every rule has a sample package or a reason.
    pub const CEILING: usize = 0;

    fn open() -> BTreeSet<String> {
        all()
            .iter()
            .filter(|s| s.is_open())
            .map(|s| s.id.clone())
            .collect()
    }

    /// Every rule has a sample package or a reason, or is listed in
    /// known-open-rules.txt; a listed rule that has either now must come
    /// off the list, and the list stays under the ceiling.
    #[test]
    fn open_rules_are_the_known_ones() {
        let open = open();
        let known: BTreeSet<String> = known_open().into_iter().map(String::from).collect();
        let new: Vec<&String> = open.difference(&known).collect();
        let fixed: Vec<&String> = known.difference(&open).collect();
        assert!(
            new.is_empty(),
            "rules with neither a sample package nor a reason (add one of them): {new:?}"
        );
        assert!(
            fixed.is_empty(),
            "rules with a package or a reason now; remove them from xtask/known-open-rules.txt: {fixed:?}"
        );
        // The ceiling is 0 and never goes up; `<=` keeps the check in the
        // words of the doc comment on CEILING.
        #[allow(clippy::absurd_extreme_comparisons)]
        let within = known.len() <= CEILING;
        assert!(
            within,
            "xtask/known-open-rules.txt lists {} rules, more than the ceiling of {CEILING}",
            known.len()
        );
    }

    #[test]
    fn reasons_name_catalogue_rules_and_known_kinds() {
        for (id, o) in overrides() {
            assert!(
                catalogue::find(&id).is_some(),
                "corpus/rule-reasons.toml: {id} is not in the catalogue"
            );
            let family = o.kind.split(':').next().unwrap_or("");
            assert!(
                KINDS.contains(&family),
                "corpus/rule-reasons.toml: {id} has an unknown kind {}",
                o.kind
            );
            assert_eq!(
                family == "needs-builder",
                o.kind.contains(':'),
                "corpus/rule-reasons.toml: {id}: only needs-builder takes `:<what>`"
            );
            if let Some(r) = &o.reason {
                assert!(
                    !r.trim().is_empty(),
                    "corpus/rule-reasons.toml: {id} has an empty reason"
                );
            }
        }
    }

    /// A rule with a package cannot also say that a package adds nothing.
    #[test]
    fn no_package_with_a_no_package_reason() {
        let overrides = overrides();
        for s in all().iter().filter(|s| s.has_package()) {
            if let Some(o) = overrides.get(&s.id) {
                let family = o.kind.split(':').next().unwrap_or("");
                assert!(
                    !NO_PACKAGE_KINDS.contains(&family),
                    "{} has a sample package and a `{}` reason in corpus/rule-reasons.toml",
                    s.id,
                    o.kind
                );
            }
        }
    }

    #[test]
    fn spec_filter() {
        assert!(spec_matches(Spec::St2067_3, "ST2067-3"));
        assert!(spec_matches(Spec::St2067_3, "2067-3"));
        assert!(spec_matches(Spec::St2067_3, "st2067-3"));
        assert!(!spec_matches(Spec::St2067_3, "2067-30"));
    }
}
