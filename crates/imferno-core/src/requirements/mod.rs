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
//! [`Coverage::NotChecked`] (with a reason; a partial check is not
//! counted as checked) or [`Coverage::NotApplicable`] (a requirement on
//! readers, processes or other specifications, or a definition: nothing in
//! a file to check). The summaries are imferno's own words, not the text
//! of the standard.

pub mod st2067_2;
pub mod st2067_3;
pub mod st429_8;
pub mod st429_9;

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
    /// Not checked, or only in part; the reason says what is missing.
    NotChecked(&'static str),
    /// Nothing in the files to check; the reason says why.
    NotApplicable(&'static str),
}

impl Coverage {
    /// Short label for tables.
    pub fn label(self) -> &'static str {
        match self {
            Self::Checked => "Checked",
            Self::Xsd => "Schema",
            Self::NotChecked(_) => "Not checked",
            Self::NotApplicable(_) => "Not applicable",
        }
    }

    /// The reason, for the not-checked and not-applicable kinds.
    pub fn reason(self) -> Option<&'static str> {
        match self {
            Self::NotChecked(r) | Self::NotApplicable(r) => Some(r),
            _ => None,
        }
    }
}

/// One requirement of one edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
/// Certificates.
pub(crate) const SIGNATURE: &str = "conformance to ST 430-2 (the certificate profile: fields, extensions, key size, validity) is not checked: imferno does not have the text of ST 430-2; whether the root is trusted and whether a certificate was revoked can't be checked from the files";
/// Free text.
pub(crate) const FREE_TEXT: &str = "meaning of free text can't be verified";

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
pub const SPECS_COVERED: &[Spec] = &[Spec::St2067_2, Spec::St2067_3, Spec::St429_8, Spec::St429_9];

fn table(spec: Spec) -> Option<(&'static [Entry], &'static [Uncounted])> {
    Some(match spec {
        Spec::St2067_2 => (st2067_2::ENTRIES, st2067_2::UNCOUNTED),
        Spec::St2067_3 => (st2067_3::ENTRIES, st2067_3::UNCOUNTED),
        Spec::St429_8 => (st429_8::ENTRIES, st429_8::UNCOUNTED),
        Spec::St429_9 => (st429_9::ENTRIES, st429_9::UNCOUNTED),
        _ => return None,
    })
}

/// The editions of `spec` imferno knows, oldest first (from the rule
/// catalogue).
pub fn editions(spec: Spec) -> Vec<&'static str> {
    catalogue::tables()
        .into_iter()
        .find(|(s, _)| *s == spec)
        .and_then(|(_, rules)| rules.first().map(|r| r.edition_labels()))
        .unwrap_or_default()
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
    Some(out)
}

/// Counts of one edition's requirements.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Checked by rules.
    pub checked: usize,
    /// Enforced by the schema.
    pub xsd: usize,
    /// Not checked.
    pub not_checked: usize,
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
                Coverage::NotChecked(_) => c.not_checked += 1,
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

    /// Everything except the not-applicable ones.
    pub fn applicable(&self) -> usize {
        self.checked + self.xsd + self.not_checked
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
