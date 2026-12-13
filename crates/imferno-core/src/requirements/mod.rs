//! Requirement lists: every normative requirement of a spec edition and
//! whether imferno checks it.
//!
//! The rule catalogue ([`crate::catalogue`]) records what imferno checks.
//! These lists record everything an edition requires, so coverage can be
//! counted: one entry per requirement, with how it is covered.
//!
//! # Counting convention
//!
//! - One requirement is one normative sentence with "shall" or "shall not"
//!   in a normative clause (Clause 4 onwards) or a normative annex.
//!   Scope, conformance notation and normative references are not counted,
//!   nor are notes, footnotes, examples and informative annexes.
//! - A list whose items each carry their own "shall" counts one per item;
//!   the sentence that only introduces the list ("shall satisfy the
//!   following constraints") is not counted.
//! - A table whose rows each state a constraint ("Shall be present")
//!   counts one per row; the sentence that only says the table applies is
//!   not counted. The "shall be ignored" entries of a table count once, as
//!   one requirement on readers. A table of values that one sentence refers
//!   to counts once, with that sentence.
//! - "Shall conform to <other spec>" counts once.
//! - "Should" and "should not" sentences are listed and counted
//!   separately; a sentence with both a recommendation and a requirement
//!   is listed as both.
//!
//! Each requirement is [`Coverage::Checked`] by named rules,
//! [`Coverage::Xsd`] (the schema imferno validates against enforces it),
//! [`Coverage::NotChecked`] (software could check it from the files, but
//! imferno does not yet; a partial check is not counted as checked),
//! [`Coverage::NotMachineCheckable`] (no validator can check it from the
//! delivered files: the meaning of free text, intent, keys that are not
//! delivered with the package) or [`Coverage::NotApplicable`] (a
//! requirement on readers, processes, the delivery channel or other
//! specifications, or a definition: nothing in a file to check). The
//! summaries are imferno's own words, not the text of the standard.
//!
//! A requirement that says something conforms to other clauses ("an
//! Image Track File conforms to 5.1 and 5.2") names them in [`Req::of`];
//! its status is derived from theirs (see [`requirements`]), never set by
//! hand. A requirement that makes another standard apply ("the normative
//! provisions of SMPTE ST 2067-20 shall apply") names that standard's
//! edition in [`Req::inc`] and is derived the same way from that edition's
//! list; the requirements it brings in are counted under their own
//! standard, not again here.

pub mod imsc1;
pub mod st2052_1;
pub mod st2065_5;
pub mod st2067_100;
pub mod st2067_101;
pub mod st2067_102;
pub mod st2067_103;
pub mod st2067_2;
pub mod st2067_20;
pub mod st2067_201;
pub mod st2067_202;
pub mod st2067_203;
pub mod st2067_204;
pub mod st2067_21;
pub mod st2067_3;
pub mod st2067_5;
pub mod st2067_50;
pub mod st2067_8;
pub mod st2067_9;
pub mod st377_1;
pub mod st377_4;
pub mod st382;
pub mod st429_5;
pub mod st429_6;
pub mod st429_8;
pub mod st429_9;
pub mod st430_2;
pub mod st436_1;

use crate::catalogue;
use crate::diagnostics::rule::{AnyRule, Spec};

/// Normative strength of a requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReqStrength {
    /// "shall"
    Shall,
    /// "shall not"
    ShallNot,
    /// "should"
    Should,
    /// "should not"
    ShouldNot,
}

impl ReqStrength {
    /// Shall or shall not.
    pub fn is_shall(self) -> bool {
        matches!(self, Self::Shall | Self::ShallNot)
    }

    /// As the text writes it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Shall => "shall",
            Self::ShallNot => "shall not",
            Self::Should => "should",
            Self::ShouldNot => "should not",
        }
    }
}

/// How a requirement is covered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    /// Checked by the rules the requirement names.
    Checked,
    /// Enforced by the XML schema imferno validates the document against.
    Xsd,
    /// Not checked, or only in part, though software could check it from
    /// the files; the reason says what is missing.
    NotChecked(&'static str),
    /// No validator can check it from the delivered files (or the part not
    /// checked is of that kind); the reason says why.
    NotMachineCheckable(&'static str),
    /// Nothing in the files to check; the reason says why.
    NotApplicable(&'static str),
}

impl Coverage {
    /// Short label for tables.
    pub fn label(self) -> &'static str {
        match self {
            Self::Checked => "Covered",
            Self::Xsd => "Covered (schema)",
            Self::NotChecked(_) => "Not covered",
            Self::NotMachineCheckable(_) => "Not machine-checkable",
            Self::NotApplicable(_) => "Not applicable",
        }
    }

    /// The reason, for the not-checked and not-applicable kinds.
    pub fn reason(self) -> Option<&'static str> {
        match self {
            Self::NotChecked(r) | Self::NotMachineCheckable(r) | Self::NotApplicable(r) => Some(r),
            _ => None,
        }
    }
}

/// One requirement of one edition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Req {
    /// Clause in this edition (`5.3.4.2`, `J`).
    pub clause: &'static str,
    /// Position among the requirements of the clause, from 1.
    pub n: u16,
    /// Normative strength.
    pub strength: ReqStrength,
    /// What is required, in imferno's words.
    pub summary: &'static str,
    /// How it is covered.
    pub status: Coverage,
    /// Rules that check it (all of it when `Checked`, a part otherwise).
    /// `Name` for a rule of the same spec, `SPEC/Name` for another.
    pub rules: &'static [&'static str],
    /// For a requirement that says something conforms to other clauses:
    /// those clauses (each with its subclauses). Its status is derived.
    pub of: &'static [&'static str],
    /// For a requirement that makes another standard apply: that standard,
    /// its edition and the clauses this edition specifies otherwise. Its
    /// status is derived from that edition's requirements.
    pub inc: Option<Incorporated>,
    /// For a derived status: the clauses of the named requirements that
    /// are not checked, in clause order (of the incorporated standard, for
    /// [`Req::inc`]).
    pub open: Vec<&'static str>,
}

/// Another standard's edition that a requirement makes apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Incorporated {
    /// The standard.
    pub spec: Spec,
    /// Its edition.
    pub edition: &'static str,
    /// Its clauses (each with its subclauses) that the incorporating
    /// edition specifies otherwise, so they do not apply.
    pub except: &'static [&'static str],
}

impl Incorporated {
    /// `ST 2067-20:2013`.
    pub fn label(&self) -> String {
        let id = self.spec.id();
        let doc = id
            .strip_prefix("ST")
            .map(|rest| format!("ST {rest}"))
            .unwrap_or_else(|| id.to_string());
        format!("{doc}:{}", self.edition)
    }
}

/// A requirement as written in the per-spec tables: the clause in each
/// edition of the spec, oldest first (`""` when the edition does not have
/// it).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Entry {
    pub(crate) at: &'static [&'static str],
    pub(crate) strength: ReqStrength,
    pub(crate) summary: &'static str,
    pub(crate) status: Coverage,
    pub(crate) rules: &'static [&'static str],
    pub(crate) of: &'static [&'static str],
    pub(crate) inc: Option<Inc>,
}

/// Another standard an entry makes apply: its edition for each edition of
/// the entry's spec (`""` where none), and the clauses specified otherwise.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Inc {
    pub(crate) spec: Spec,
    pub(crate) editions: &'static [&'static str],
    pub(crate) except: &'static [&'static str],
}

impl Entry {
    /// The requirement also says what it covers conforms to the clauses
    /// `of`: its status becomes the derived one (see [`requirements`]).
    /// Its own status covers what it adds to them (for example that a
    /// Resource references a Track File of that kind).
    pub(crate) const fn of(self, of: &'static [&'static str]) -> Entry {
        Entry { of, ..self }
    }

    /// The requirement is also checked in part by `rules` of its own (for
    /// one that makes another standard apply: what it adds to it).
    pub(crate) const fn checked_by(self, rules: &'static [&'static str]) -> Entry {
        Entry { rules, ..self }
    }

    /// What the requirement adds of its own (to the clauses or the
    /// standard it names) is checked only in part: `reason` says what is
    /// open. The status stays not checked whatever the derivation finds.
    pub(crate) const fn partly(self, reason: &'static str) -> Entry {
        Entry {
            status: Coverage::NotChecked(reason),
            ..self
        }
    }
}

/// Checked by `rules`.
pub(crate) const fn c(
    at: &'static [&'static str],
    strength: ReqStrength,
    summary: &'static str,
    rules: &'static [&'static str],
) -> Entry {
    Entry {
        at,
        strength,
        summary,
        status: Coverage::Checked,
        rules,
        of: &[],
        inc: None,
    }
}

/// Enforced by the schema.
pub(crate) const fn x(
    at: &'static [&'static str],
    strength: ReqStrength,
    summary: &'static str,
) -> Entry {
    Entry {
        at,
        strength,
        summary,
        status: Coverage::Xsd,
        rules: &[],
        of: &[],
        inc: None,
    }
}

/// Not checked.
pub(crate) const fn nc(
    at: &'static [&'static str],
    strength: ReqStrength,
    summary: &'static str,
    reason: &'static str,
) -> Entry {
    Entry {
        at,
        strength,
        summary,
        status: Coverage::NotChecked(reason),
        rules: &[],
        of: &[],
        inc: None,
    }
}

/// Checked only in part by `rules`.
pub(crate) const fn part(
    at: &'static [&'static str],
    strength: ReqStrength,
    summary: &'static str,
    reason: &'static str,
    rules: &'static [&'static str],
) -> Entry {
    Entry {
        at,
        strength,
        summary,
        status: Coverage::NotChecked(reason),
        rules,
        of: &[],
        inc: None,
    }
}

/// Only says something conforms to the clauses `of`; the status is
/// derived from theirs.
pub(crate) const fn sum(
    at: &'static [&'static str],
    strength: ReqStrength,
    summary: &'static str,
    of: &'static [&'static str],
) -> Entry {
    Entry {
        at,
        strength,
        summary,
        status: Coverage::Checked,
        rules: &[],
        of,
        inc: None,
    }
}

/// Only makes another standard apply (`editions`: its edition for each
/// edition of this spec); the status is derived from that edition's list,
/// leaving out the clauses in `except`.
pub(crate) const fn inc(
    at: &'static [&'static str],
    strength: ReqStrength,
    summary: &'static str,
    spec: Spec,
    editions: &'static [&'static str],
    except: &'static [&'static str],
) -> Entry {
    Entry {
        at,
        strength,
        summary,
        status: Coverage::Checked,
        rules: &[],
        of: &[],
        inc: Some(Inc {
            spec,
            editions,
            except,
        }),
    }
}

/// No validator can check it from the delivered files.
pub(crate) const fn nm(
    at: &'static [&'static str],
    strength: ReqStrength,
    summary: &'static str,
    reason: &'static str,
) -> Entry {
    Entry {
        at,
        strength,
        summary,
        status: Coverage::NotMachineCheckable(reason),
        rules: &[],
        of: &[],
        inc: None,
    }
}

/// Checked in part by `rules`; no validator can check the rest from the
/// delivered files.
pub(crate) const fn nm_part(
    at: &'static [&'static str],
    strength: ReqStrength,
    summary: &'static str,
    reason: &'static str,
    rules: &'static [&'static str],
) -> Entry {
    Entry {
        at,
        strength,
        summary,
        status: Coverage::NotMachineCheckable(reason),
        rules,
        of: &[],
        inc: None,
    }
}

/// Not applicable to the files.
pub(crate) const fn na(
    at: &'static [&'static str],
    strength: ReqStrength,
    summary: &'static str,
    reason: &'static str,
) -> Entry {
    Entry {
        at,
        strength,
        summary,
        status: Coverage::NotApplicable(reason),
        rules: &[],
        of: &[],
        inc: None,
    }
}

// Reasons shared by the tables.

/// A requirement on software that reads the files.
pub(crate) const READERS: &str = "a requirement on software that reads the files";
/// A requirement on other specifications.
pub(crate) const SPECS: &str = "a requirement on other specifications, not on the files";
/// A definition.
pub(crate) const DEF: &str =
    "defines a term, a value's meaning, a default or a calculation; nothing in the files to check";
/// A requirement on a process.
pub(crate) const PROCESS: &str =
    "a requirement on a process (encoding, playback, ingest), not on the files";
/// The meaning of a value.
pub(crate) const MEANING: &str = "says what a value means or describes; software cannot check that";
/// Essence.
pub(crate) const ESSENCE: &str =
    "needs the essence in the Track File to be read or decoded, which imferno does not do";
/// Free text.
pub(crate) const FREE_TEXT: &str =
    "says what free text means or describes; no software can verify that from the files";
/// Derived: some named requirements are not checked.
pub(crate) const DERIVED_OPEN: &str =
    "derived from the clauses or the standard it names: not all of their requirements are checked";
/// Derived: what is open of the named requirements cannot be checked by
/// software.
pub(crate) const DERIVED_NMC: &str = "derived from the clauses or the standard it names: those of their requirements that are not checked cannot be checked by software";

/// A rule of a spec that checks something its edition states without a
/// "shall" (a definition, a schema), so no requirement of that edition
/// names it.
#[derive(Debug, Clone, Copy)]
pub struct Uncounted {
    /// Rule name, within the spec.
    pub rule: &'static str,
    /// Why no requirement names it.
    pub why: &'static str,
}

/// The rules of `spec` that no requirement names in some edition, with
/// the reason.
pub fn uncounted(spec: Spec) -> &'static [Uncounted] {
    table(spec).map(|(_, u)| u).unwrap_or_default()
}

/// The specs with a requirement list.
pub const SPECS_COVERED: &[Spec] = &[
    Spec::St2067_2,
    Spec::St2067_3,
    Spec::St2067_5,
    Spec::St2067_9,
    Spec::St2067_20,
    Spec::St2067_21,
    Spec::St429_8,
    Spec::St429_9,
    Spec::St2067_201,
    Spec::St2067_202,
    Spec::St2067_203,
    Spec::St2067_204,
    Spec::St2067_50,
    Spec::St2065_5,
    Spec::St2067_100,
    Spec::St2067_101,
    Spec::St2067_102,
    Spec::St2067_103,
    Spec::St2067_8,
    Spec::St382,
    Spec::St377_4,
    Spec::St429_6,
    Spec::St430_2,
    Spec::Imsc1,
    Spec::St377_1,
    Spec::St429_5,
    Spec::St436_1,
    Spec::St2052_1,
];

fn table(spec: Spec) -> Option<(&'static [Entry], &'static [Uncounted])> {
    Some(match spec {
        Spec::St2067_2 => (st2067_2::ENTRIES, st2067_2::UNCOUNTED),
        Spec::St2067_3 => (st2067_3::ENTRIES, st2067_3::UNCOUNTED),
        Spec::St2067_5 => (st2067_5::ENTRIES, st2067_5::UNCOUNTED),
        Spec::St2067_9 => (st2067_9::ENTRIES, st2067_9::UNCOUNTED),
        Spec::St2067_50 => (st2067_50::ENTRIES, st2067_50::UNCOUNTED),
        Spec::St2065_5 => (st2065_5::ENTRIES, st2065_5::UNCOUNTED),
        Spec::St2067_20 => (st2067_20::ENTRIES, st2067_20::UNCOUNTED),
        Spec::St2067_21 => (st2067_21::ENTRIES, st2067_21::UNCOUNTED),
        Spec::St429_8 => (st429_8::ENTRIES, st429_8::UNCOUNTED),
        Spec::St429_9 => (st429_9::ENTRIES, st429_9::UNCOUNTED),
        Spec::St2067_201 => (st2067_201::ENTRIES, st2067_201::UNCOUNTED),
        Spec::St2067_202 => (st2067_202::ENTRIES, st2067_202::UNCOUNTED),
        Spec::St2067_203 => (st2067_203::ENTRIES, st2067_203::UNCOUNTED),
        Spec::St2067_204 => (st2067_204::ENTRIES, st2067_204::UNCOUNTED),
        Spec::St2067_100 => (st2067_100::ENTRIES, st2067_100::UNCOUNTED),
        Spec::St2067_101 => (st2067_101::ENTRIES, st2067_101::UNCOUNTED),
        Spec::St2067_102 => (st2067_102::ENTRIES, st2067_102::UNCOUNTED),
        Spec::St2067_103 => (st2067_103::ENTRIES, st2067_103::UNCOUNTED),
        Spec::St2067_8 => (st2067_8::ENTRIES, st2067_8::UNCOUNTED),
        Spec::St382 => (st382::ENTRIES, st382::UNCOUNTED),
        Spec::St377_4 => (st377_4::ENTRIES, st377_4::UNCOUNTED),
        Spec::St429_6 => (st429_6::ENTRIES, st429_6::UNCOUNTED),
        Spec::St430_2 => (st430_2::ENTRIES, st430_2::UNCOUNTED),
        Spec::Imsc1 => (imsc1::ENTRIES, imsc1::UNCOUNTED),
        Spec::St377_1 => (st377_1::ENTRIES, st377_1::UNCOUNTED),
        Spec::St429_5 => (st429_5::ENTRIES, st429_5::UNCOUNTED),
        Spec::St436_1 => (st436_1::ENTRIES, st436_1::UNCOUNTED),
        Spec::St2052_1 => (st2052_1::ENTRIES, st2052_1::UNCOUNTED),
        _ => return None,
    })
}

/// The editions of `spec` imferno knows, oldest first (from the rule
/// catalogue).
pub fn editions(spec: Spec) -> Vec<&'static str> {
    catalogue::editions(spec)
}

/// Sort key of a clause: numbers numerically, annex letters after them.
fn clause_key(clause: &str) -> Vec<(u8, u32, String)> {
    clause
        .split('.')
        .map(|p| match p.parse::<u32>() {
            Ok(n) => (0, n, String::new()),
            Err(_) => (1, 0, p.to_string()),
        })
        .collect()
}

/// The requirements of one edition of a spec, in clause order; `None` for
/// a spec without a list or an edition it does not have.
pub fn requirements(spec: Spec, edition: &str) -> Option<Vec<Req>> {
    let (entries, _) = table(spec)?;
    let idx = editions(spec).iter().position(|e| *e == edition)?;
    let mut out: Vec<Req> = entries
        .iter()
        .filter_map(|e| {
            let clause = *e.at.get(idx)?;
            (!clause.is_empty()).then_some(Req {
                clause,
                n: 0,
                strength: e.strength,
                summary: e.summary,
                status: e.status,
                rules: e.rules,
                of: e.of,
                inc: e.inc.and_then(|i| {
                    let edition = *i.editions.get(idx)?;
                    (!edition.is_empty()).then_some(Incorporated {
                        spec: i.spec,
                        edition,
                        except: i.except,
                    })
                }),
                open: Vec::new(),
            })
        })
        .collect();
    out.sort_by_key(|r| clause_key(r.clause));
    let mut prev = "";
    let mut n = 0;
    for r in &mut out {
        n = if r.clause == prev { n + 1 } else { 1 };
        prev = r.clause;
        r.n = n;
    }
    derive(&mut out);
    Some(out)
}

/// Whether `clause` is `parent` or one of its subclauses.
pub fn within(clause: &str, parent: &str) -> bool {
    clause == parent
        || clause
            .strip_prefix(parent)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// The requirements a requirement with [`Req::of`] names: those of the
/// clauses it names, except other such requirements and the
/// not-applicable ones.
pub fn named<'a>(reqs: &'a [Req], r: &Req) -> Vec<&'a Req> {
    reqs.iter()
        .filter(|q| q.of.is_empty() && r.of.iter().any(|p| within(q.clause, p)))
        .filter(|q| !matches!(q.status, Coverage::NotApplicable(_)))
        .collect()
}

/// The requirements a requirement with [`Req::inc`] brings in: those of
/// the incorporated edition, except the clauses it specifies otherwise,
/// the requirements that are themselves derived, and the not-applicable
/// ones. Transitive: a requirement of that edition that makes a further
/// standard apply (ST 2067-50 §5.1 brings in ST 2067-2:2016, whose §5.1.1
/// brings in ST 2067-5:2013) is replaced by what it brings in, each
/// edition brought in once and under the clause of the requirement that
/// brings it in. Empty for other requirements.
pub fn incorporated(r: &Req) -> Vec<Req> {
    let mut seen: Vec<(Spec, &'static str)> = Vec::new();
    incorporated_from(r, &mut seen)
}

fn incorporated_from(r: &Req, seen: &mut Vec<(Spec, &'static str)>) -> Vec<Req> {
    let Some(inc) = r.inc else {
        return Vec::new();
    };
    if seen.contains(&(inc.spec, inc.edition)) {
        return Vec::new();
    }
    seen.push((inc.spec, inc.edition));
    let mut out = Vec::new();
    for q in requirements(inc.spec, inc.edition).unwrap_or_default() {
        if !q.of.is_empty()
            || inc.except.iter().any(|c| within(q.clause, c))
            || matches!(q.status, Coverage::NotApplicable(_))
        {
            continue;
        }
        if q.inc.is_some() {
            // Named by the clause of the edition brought in directly, so
            // that the clauses listed as open are all of that edition.
            out.extend(incorporated_from(&q, seen).into_iter().map(|mut b| {
                b.clause = q.clause;
                b
            }));
        } else {
            out.push(q);
        }
    }
    out
}

/// Derive the status of the requirements that name other clauses or make
/// another standard apply: checked when their own part is checked (or by
/// the schema) and every requirement they name is; not checked when their
/// own part or a named requirement is not checked; otherwise not
/// machine-checkable. Each requirement still counts once.
///
/// A requirement named by a derived one can be derived itself (5.2.1 of
/// ST 2067-2 names 5.1.1, which brings in ST 2067-5), and its status is
/// known only once it is derived. So the derivation runs again on the
/// statuses it found until none changes. Every pass starts from each
/// requirement's own status as written, and a derived status only goes
/// down from there, so the passes end.
fn derive(reqs: &mut [Req]) {
    let own: Vec<Coverage> = reqs.iter().map(|r| r.status).collect();
    let derived: Vec<usize> = reqs
        .iter()
        .enumerate()
        .filter(|(_, r)| !r.of.is_empty() || r.inc.is_some())
        .map(|(i, _)| i)
        .collect();
    // What a requirement brings in from another standard does not depend
    // on this list, so it is read once.
    let brought: Vec<Vec<Req>> = derived.iter().map(|&i| incorporated(&reqs[i])).collect();
    // The bound only guards against a mistake: each pass that changes
    // something lowers at least one status.
    for _ in 0..=reqs.len() {
        let next: Vec<(Coverage, Vec<&'static str>)> = derived
            .iter()
            .zip(&brought)
            .map(|(&i, brought)| {
                let r = &reqs[i];
                let parts: Vec<&Req> = if r.inc.is_some() {
                    brought.iter().collect()
                } else {
                    named(reqs, r)
                };
                let mut open: Vec<&'static str> = Vec::new();
                let mut any_nc = false;
                for q in parts {
                    match q.status {
                        Coverage::NotChecked(_) => any_nc = true,
                        Coverage::NotMachineCheckable(_) => {}
                        _ => continue,
                    }
                    if !open.contains(&q.clause) {
                        open.push(q.clause);
                    }
                }
                let status = match own[i] {
                    own @ (Coverage::NotChecked(_) | Coverage::NotApplicable(_)) => own,
                    _ if any_nc => Coverage::NotChecked(DERIVED_OPEN),
                    own @ Coverage::NotMachineCheckable(_) => own,
                    _ if !open.is_empty() => Coverage::NotMachineCheckable(DERIVED_NMC),
                    own => own,
                };
                (status, open)
            })
            .collect();
        let mut changed = false;
        for (&i, (status, open)) in derived.iter().zip(next) {
            changed |= reqs[i].status != status || reqs[i].open != open;
            reqs[i].status = status;
            reqs[i].open = open;
        }
        if !changed {
            return;
        }
    }
    unreachable!("deriving the requirement statuses did not settle");
}

/// Counts of one edition's requirements.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Checked by rules.
    pub checked: usize,
    /// Enforced by the schema.
    pub xsd: usize,
    /// Not checked, though software could check them.
    pub not_checked: usize,
    /// Of the not checked ones, those rules check in part. They stay
    /// counted as not checked; this only says how many have a start.
    pub partly: usize,
    /// Not machine-checkable.
    pub not_machine_checkable: usize,
    /// Not applicable.
    pub not_applicable: usize,
}

impl Counts {
    /// Count `reqs`, keeping those `keep` selects.
    pub fn of(reqs: &[Req], keep: impl Fn(&Req) -> bool) -> Counts {
        let mut c = Counts::default();
        for r in reqs.iter().filter(|r| keep(r)) {
            match r.status {
                Coverage::Checked => c.checked += 1,
                Coverage::Xsd => c.xsd += 1,
                Coverage::NotChecked(_) => {
                    c.not_checked += 1;
                    if !r.rules.is_empty() {
                        c.partly += 1;
                    }
                }
                Coverage::NotMachineCheckable(_) => c.not_machine_checkable += 1,
                Coverage::NotApplicable(_) => c.not_applicable += 1,
            }
        }
        c
    }

    /// Shall and shall-not requirements.
    pub fn shall(reqs: &[Req]) -> Counts {
        Self::of(reqs, |r| r.strength.is_shall())
    }

    /// Should and should-not recommendations.
    pub fn should(reqs: &[Req]) -> Counts {
        Self::of(reqs, |r| !r.strength.is_shall())
    }

    /// Checked by rules or by the schema.
    pub fn covered(&self) -> usize {
        self.checked + self.xsd
    }

    /// Those software could check from the files: checked, by the schema
    /// or not checked yet.
    pub fn checkable(&self) -> usize {
        self.checked + self.xsd + self.not_checked
    }

    /// Everything except the not-applicable ones.
    pub fn applicable(&self) -> usize {
        self.checkable() + self.not_machine_checkable
    }

    /// All of them.
    pub fn total(&self) -> usize {
        self.applicable() + self.not_applicable
    }
}

/// Resolve a rule reference of a requirement of `spec`.
pub fn resolve_rule(spec: Spec, name: &str) -> Option<&'static dyn AnyRule> {
    if name.contains('/') {
        catalogue::find(name)
    } else {
        catalogue::find(&format!("{}/{}", spec.id(), name))
    }
}

#[cfg(test)]
mod tests;
