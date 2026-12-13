use super::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};

fn all_editions() -> impl Iterator<Item = (Spec, &'static str, Vec<Req>)> {
    SPECS_COVERED.iter().flat_map(|&spec| {
        editions(spec)
            .into_iter()
            .map(move |ed| (spec, ed, requirements(spec, ed).unwrap()))
    })
}

/// Covered specs with no rules of their own, by design: what they ask of
/// IMF files is checked by the rules of the standards that cite them.
const NO_RULES: &[Spec] = &[Spec::St2067_8];

fn rules_of(spec: Spec) -> &'static [&'static dyn AnyRule] {
    let rules = catalogue::tables()
        .into_iter()
        .find(|(s, _)| *s == spec)
        .map(|(_, r)| r);
    match rules {
        Some(rules) => {
            assert!(
                !NO_RULES.contains(&spec),
                "{spec} has rules now; take it off NO_RULES"
            );
            rules
        }
        None => {
            assert!(
                NO_RULES.contains(&spec),
                "{spec} is not in the rule catalogue"
            );
            &[]
        }
    }
}

/// The clause of `rule` in edition `ed`, when the edition has the rule.
fn clause_in(rule: &dyn AnyRule, ed: &str) -> Option<String> {
    rule.edition_rows()
        .into_iter()
        .find(|e| e.edition == ed)
        .and_then(|e| e.clause)
}

#[test]
fn every_entry_has_one_clause_per_edition() {
    for &spec in SPECS_COVERED {
        let (entries, _) = table(spec).unwrap();
        let n = editions(spec).len();
        assert!(n > 0, "{spec} has no editions");
        for e in entries {
            assert_eq!(e.at.len(), n, "{spec}: {}", e.summary);
            assert!(e.at.iter().any(|c| !c.is_empty()), "{spec}: {}", e.summary);
            assert!(!e.summary.is_empty());
        }
    }
}

#[test]
fn rules_named_by_requirements_exist_in_the_edition() {
    for (spec, ed, reqs) in all_editions() {
        for r in &reqs {
            match r.status {
                Coverage::Checked => assert!(
                    !r.rules.is_empty() || !r.of.is_empty() || r.inc.is_some(),
                    "{spec}:{ed} §{}: checked by no rule: {}",
                    r.clause,
                    r.summary
                ),
                Coverage::NotApplicable(reason) => {
                    assert!(!reason.is_empty());
                    assert!(r.rules.is_empty(), "{spec}:{ed} §{} names rules", r.clause);
                }
                Coverage::NotChecked(reason) | Coverage::NotMachineCheckable(reason) => {
                    assert!(!reason.is_empty())
                }
                Coverage::Xsd => {}
            }
            for name in r.rules {
                let rule = resolve_rule(spec, name)
                    .unwrap_or_else(|| panic!("{spec}:{ed} §{}: no rule {name}", r.clause));
                if rule.spec() == spec {
                    assert!(
                        clause_in(rule, ed).is_some(),
                        "{spec}:{ed} §{}: {name} has no row for {ed}",
                        r.clause
                    );
                } else {
                    assert!(
                        rule.edition_rows().iter().any(|e| e.clause.is_some()),
                        "{name} exists in no edition"
                    );
                }
            }
        }
    }
}

#[test]
fn requirements_are_unique_within_an_edition() {
    for (spec, ed, reqs) in all_editions() {
        let mut seen = HashSet::new();
        for r in &reqs {
            assert!(r.n >= 1);
            assert!(
                seen.insert((r.clause, r.n)),
                "{spec}:{ed} duplicate §{} #{}",
                r.clause,
                r.n
            );
        }
        let mut seen = HashSet::new();
        for r in &reqs {
            assert!(
                seen.insert((r.clause, r.summary)),
                "{spec}:{ed} §{} listed twice: {}",
                r.clause,
                r.summary
            );
        }
    }
}

/// Every catalogue row cites a clause with requirements in that edition
/// (or a section above such clauses), and some requirement of the
/// edition names the rule; rules that check what an edition states
/// without a "shall" are listed as uncounted, with the reason.
#[test]
fn catalogue_rows_map_to_requirements() {
    let mut errors = Vec::new();
    for (spec, ed, reqs) in all_editions() {
        let (_, uncounted) = table(spec).unwrap();
        for rule in rules_of(spec) {
            let Some(clause) = clause_in(*rule, ed) else {
                continue;
            };
            if reqs.iter().any(|r| r.rules.contains(&rule.name())) {
                let parent = format!("{clause}.");
                if !reqs
                    .iter()
                    .any(|r| r.clause == clause || r.clause.starts_with(&parent))
                {
                    errors.push(format!(
                        "{}:{ed} cites §{clause}, which has no requirement",
                        rule.id()
                    ));
                }
            } else if !uncounted.iter().any(|u| u.rule == rule.name()) {
                errors.push(format!(
                    "{}:{ed} (§{clause}) is named by no requirement",
                    rule.id()
                ));
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn uncounted_rules_exist() {
    for &spec in SPECS_COVERED {
        let (_, uncounted) = table(spec).unwrap();
        for u in uncounted {
            assert!(!u.why.is_empty());
            assert!(
                rules_of(spec).iter().any(|r| r.name() == u.rule),
                "{spec}: uncounted rule {} does not exist",
                u.rule
            );
        }
    }
}

/// A requirement that names other clauses names some requirements, and
/// its status follows theirs: checked only when its own part and every
/// named requirement are covered, never set by hand.
#[test]
fn derived_status_follows_the_named_requirements() {
    for (spec, ed, reqs) in all_editions() {
        for r in reqs.iter().filter(|r| !r.of.is_empty()) {
            let parts = named(&reqs, r);
            assert!(
                !parts.is_empty(),
                "{spec}:{ed} §{} names no requirement: {:?}",
                r.clause,
                r.of
            );
            let covered = |q: &&Req| matches!(q.status, Coverage::Checked | Coverage::Xsd);
            let all = parts.iter().all(covered);
            if matches!(r.status, Coverage::Checked) {
                assert!(all && r.open.is_empty(), "{spec}:{ed} §{}", r.clause);
            }
            if !all {
                assert!(
                    !matches!(r.status, Coverage::Checked | Coverage::Xsd),
                    "{spec}:{ed} §{} counted as checked",
                    r.clause
                );
                assert!(!r.open.is_empty(), "{spec}:{ed} §{}", r.clause);
            }
            if parts
                .iter()
                .any(|q| matches!(q.status, Coverage::NotChecked(_)))
            {
                assert!(matches!(r.status, Coverage::NotChecked(_)));
            }
        }
    }
}

/// A requirement that makes another standard apply brings in that
/// edition's requirements (except the clauses it replaces) and its status
/// follows theirs.
#[test]
fn incorporated_standards_derive_the_status() {
    let mut seen = 0;
    for (spec, ed, reqs) in all_editions() {
        for r in reqs.iter().filter(|r| r.inc.is_some()) {
            seen += 1;
            let inc = r.inc.unwrap();
            assert_ne!(
                inc.spec, spec,
                "{spec}:{ed} §{} incorporates itself",
                r.clause
            );
            assert!(
                editions(inc.spec).contains(&inc.edition),
                "{spec}:{ed} §{}: no {} edition {}",
                r.clause,
                inc.spec,
                inc.edition
            );
            let parts = incorporated(r);
            assert!(!parts.is_empty(), "{spec}:{ed} §{}", r.clause);
            for c in inc.except {
                assert!(
                    requirements(inc.spec, inc.edition)
                        .unwrap()
                        .iter()
                        .any(|q| within(q.clause, c)),
                    "{spec}:{ed} §{}: {} has no §{c}",
                    r.clause,
                    inc.label()
                );
                // Parts brought in further down (transitively) number
                // their clauses after their own standard.
                let excepted: Vec<(&str, u16, &str)> = requirements(inc.spec, inc.edition)
                    .unwrap()
                    .iter()
                    .filter(|q| within(q.clause, c))
                    .map(|q| (q.clause, q.n, q.summary))
                    .collect();
                assert!(parts
                    .iter()
                    .all(|q| !excepted.contains(&(q.clause, q.n, q.summary))));
            }
            let covered = |q: &Req| matches!(q.status, Coverage::Checked | Coverage::Xsd);
            if parts.iter().all(covered) {
                assert!(r.open.is_empty());
            } else {
                assert!(!matches!(r.status, Coverage::Checked | Coverage::Xsd));
                assert!(!r.open.is_empty());
            }
        }
    }
    assert!(seen > 0);
    let app2e_2014 = requirements(Spec::St2067_21, "2014").unwrap();
    let r = app2e_2014.iter().find(|r| r.inc.is_some()).unwrap();
    assert_eq!(r.inc.unwrap().label(), "ST 2067-20:2013");
}

#[test]
fn derive_marks_a_summary_by_its_parts() {
    let req = |clause: &'static str, status: Coverage, of: &'static [&'static str]| Req {
        clause,
        n: 1,
        strength: ReqStrength::Shall,
        summary: clause,
        status,
        rules: &[],
        of,
        inc: None,
        open: Vec::new(),
    };
    let summary = || req("1", Coverage::Checked, &["5.1"]);
    let mut all = vec![
        summary(),
        req("5.1.1", Coverage::Checked, &[]),
        req("5.1.2", Coverage::NotApplicable("x"), &[]),
        req("5.10", Coverage::NotChecked("x"), &[]),
    ];
    derive(&mut all);
    assert_eq!(all[0].status, Coverage::Checked);
    let mut nmc = vec![
        summary(),
        req("5.1.1", Coverage::NotMachineCheckable("x"), &[]),
    ];
    derive(&mut nmc);
    assert_eq!(nmc[0].status, Coverage::NotMachineCheckable(DERIVED_NMC));
    assert_eq!(nmc[0].open, ["5.1.1"]);
    let mut open = vec![
        summary(),
        req("5.1.1", Coverage::NotMachineCheckable("x"), &[]),
        req("5.1.3", Coverage::NotChecked("x"), &[]),
    ];
    derive(&mut open);
    assert_eq!(open[0].status, Coverage::NotChecked(DERIVED_OPEN));
    assert_eq!(open[0].open, ["5.1.1", "5.1.3"]);
}

/// A summary that names a requirement which brings in another standard
/// sees what that standard leaves open, two levels down: the summary
/// names 5.1, whose 5.1.1 brings in ST 2067-5:2013, whose own 5.1.1
/// requirements are not all checked. The requirement in between starts
/// as checked, so one pass over the starting statuses would count the
/// summary as checked.
#[test]
fn derive_follows_a_chain_to_its_end() {
    let summary = Req {
        clause: "5.2.1",
        n: 1,
        strength: ReqStrength::Shall,
        summary: "conforms to 5.1",
        status: Coverage::Checked,
        rules: &[],
        of: &["5.1"],
        inc: None,
        open: Vec::new(),
    };
    let brings_in = Req {
        clause: "5.1.1",
        summary: "conforms to ST 2067-5",
        of: &[],
        inc: Some(Incorporated {
            spec: Spec::St2067_5,
            edition: "2013",
            except: &[],
        }),
        ..summary.clone()
    };
    let open_below = incorporated(&brings_in)
        .into_iter()
        .any(|q| matches!(q.status, Coverage::NotChecked(_)));
    assert!(open_below, "ST 2067-5:2013 has no open requirement left");
    // In either order: the summary first, or the one it names first.
    for mut reqs in [
        vec![summary.clone(), brings_in.clone()],
        vec![brings_in.clone(), summary.clone()],
    ] {
        derive(&mut reqs);
        let s = reqs.iter().find(|r| r.clause == "5.2.1").unwrap();
        let b = reqs.iter().find(|r| r.clause == "5.1.1").unwrap();
        assert_eq!(b.status, Coverage::NotChecked(DERIVED_OPEN));
        assert_eq!(s.status, Coverage::NotChecked(DERIVED_OPEN));
        assert_eq!(s.open, ["5.1.1"]);
        // Running it again changes nothing.
        let again = reqs.clone();
        derive(&mut reqs);
        assert_eq!(reqs, again);
    }
}

#[test]
fn counts_add_up() {
    for (spec, ed, reqs) in all_editions() {
        let shall = Counts::shall(&reqs);
        let should = Counts::should(&reqs);
        assert_eq!(shall.total() + should.total(), reqs.len(), "{spec}:{ed}");
        assert!(shall.total() > 0, "{spec}:{ed}");
    }
}

// ─── Local check against the spec texts ─────────────────────────────────────

/// Clauses with "shall"/"should" sentences in a spec text, with the number
/// of such sentences (the same rough reading the counting convention
/// describes: Clause 4 onwards and normative annexes, without notes and
/// examples).
fn clauses_in_text(text: &str) -> BTreeMap<String, usize> {
    // The HTML editions end headings, captions and examples with a link
    // mark.
    let text = text.replace('\u{1F517}', "");
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .rposition(|l| {
            let t: Vec<&str> = l.split_whitespace().collect();
            t == ["1", "Scope"]
        })
        .unwrap_or(0);
    let collapse = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let is_heading = |s: &str| -> Option<String> {
        let mut it = s.split_whitespace();
        let num = it.next()?;
        let rest = it.next()?;
        let first = rest.chars().next()?;
        // "7.2 <fmt> Chunk" names a chunk in its title, "5.4.1 1-bit
        // sample coding" a bit depth.
        // "5.9.1 #data" names a feature designation.
        if !(first.is_alphabetic()
            || first == '('
            || first == '<'
            || first == '#'
            || (num.contains('.') && rest.ends_with("-bit")))
        {
            return None;
        }
        // A sentence that wraps after "Section" ("... in Section\n9.5 of
        // this specification") starts its next line with a number too.
        if ["of", "and", "or", "to", "in", "for", "the", "is", "are"].contains(&rest) {
            return None;
        }
        // A row of a UL structure table ("6 Registry Designator 01h ...",
        // "15 Set Kind (2) See below ...") reads like a heading: its byte
        // column is a number and its name a title. The value column gives
        // it away.
        let hex_byte = |w: &str| {
            let w = w.trim_end_matches([',', ';', ':']);
            (w.len() == 3 && w.ends_with('h') && w[..2].chars().all(|c| c.is_ascii_hexdigit()))
                || (w.len() > 2
                    && w.starts_with("0x")
                    && w[2..].chars().all(|c| c.is_ascii_hexdigit()))
        };
        // A byte the table leaves open ("8 Version Number vvh"), and a hex
        // byte the extraction splits from its "h" ("01 h").
        let open_byte = |w: &str| {
            w.len() == 3 && w.ends_with('h') && w[..2].chars().all(|c| "vxyzn".contains(c))
        };
        let words: Vec<&str> = s.split_whitespace().skip(1).collect();
        let split_byte = words
            .windows(2)
            .any(|p| p[1] == "h" && p[0].len() == 2 && p[0].chars().all(|c| c.is_ascii_hexdigit()));
        if words.iter().any(|w| hex_byte(w) || open_byte(w))
            || split_byte
            || s.contains("See below")
            || s.contains("See Table")
        {
            return None;
        }
        let parts: Vec<&str> = num.split('.').collect();
        let ok_first = match parts[0].parse::<u32>() {
            Ok(n) => (1..=99).contains(&n) && !parts[0].starts_with('0'),
            Err(_) => {
                parts[0].len() == 1
                    && ('A'..='L').contains(&parts[0].chars().next()?)
                    && parts.len() > 1
            }
        };
        let ok_rest = parts[1..]
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
        (ok_first && ok_rest).then(|| num.to_string())
    };
    let mut cur = String::from("?");
    let mut annex_inf = false;
    let mut inf = false;
    let mut in_note = false;
    // Whether the last line read ended a sentence.
    let mut note_ended = false;
    let starts_sentence = |s: &str| {
        s.starts_with(|c: char| c.is_uppercase())
            || s.split_once(". ")
                .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    };
    let mut paras: Vec<(String, String)> = Vec::new();
    let mut buf = String::new();
    let mut buf_clause = String::new();
    let flush = |buf: &mut String, bc: &str, paras: &mut Vec<(String, String)>| {
        if !buf.is_empty() {
            paras.push((bc.to_string(), std::mem::take(buf)));
        }
    };
    for (i, l) in lines.iter().enumerate().skip(start) {
        let s = l.trim();
        if s.starts_with("Page ") || s.starts_with('©') || s.starts_with("Copyright") {
            continue;
        }
        let mut words: Vec<&str> = s.split_whitespace().collect();
        // Text extraction can break the word apart ("An ne x B").
        if let Some(rest) = s.strip_prefix("An ne x ") {
            words = std::iter::once("Annex")
                .chain(rest.split_whitespace())
                .collect();
        }
        if words.len() >= 2
            && words[0] == "Annex"
            && words[1].len() == 1
            && ('A'..='L').contains(&words[1].chars().next().unwrap())
            && ((l.contains("  ")
                && words
                    .get(2)
                    .is_some_and(|w| w.starts_with(|c: char| c.is_uppercase())))
                // "Annex A   (Normative)", the title on the next line.
                || words.get(2).is_some_and(|w| {
                    let w = w.to_lowercase();
                    w == "(normative)" || w == "(informative)"
                })
                // "Annex B Known Padding ... (Normative)" with single spaces.
                || s.ends_with("(Normative)")
                || s.ends_with("(Informative)")
                // HTML editions: "Annex B" alone, the title on the next line.
                || (words.len() == 2
                    && lines
                        .get(i + 1)
                        .is_some_and(|n| n.contains("ormative)"))))
        {
            flush(&mut buf, &buf_clause, &mut paras);
            cur = words[1].to_string();
            let ctx = lines[i..(i + 3).min(lines.len())].join(" ");
            annex_inf = ctx.contains("nformative");
            inf = annex_inf;
            in_note = false;
            continue;
        }
        if s.to_lowercase().starts_with("bibliography") {
            flush(&mut buf, &buf_clause, &mut paras);
            cur = "BIB".into();
            inf = true;
            continue;
        }
        // The extraction can glue the number to the title ("B.11Filler"),
        // or put the title on the line after a number alone ("9.4.3").
        let glued = s
            .char_indices()
            .skip(1)
            .find(|(_, c)| c.is_ascii_uppercase())
            .map(|(p, _)| p)
            .filter(|&p| {
                p > 0
                    && s[..p].contains('.')
                    && s[..p].ends_with(|c: char| c.is_ascii_digit())
                    && !s[..p].contains(char::is_whitespace)
            })
            .map(|p| format!("{} {}", &s[..p], &s[p..]));
        let alone = (words.len() == 1 && words[0].contains('.'))
            .then(|| {
                lines[i + 1..]
                    .iter()
                    .take(2)
                    .map(|n| n.trim())
                    .find(|n| !n.is_empty())
                    .filter(|n| n.starts_with(|c: char| c.is_ascii_uppercase()))
                    .map(|n| format!("{s} {n}"))
            })
            .flatten();
        let line = s;
        let s_head = glued.or(alone).unwrap_or_else(|| s.to_string());
        let s = s_head.as_str();
        if let Some(num) = is_heading(s) {
            let short = collapse(s).len() < 100;
            if short && !s.contains("....") && !s.contains("shall") {
                let top = num.split('.').next().unwrap().to_string();
                let ctop = cur.split('.').next().unwrap().to_string();
                let ok = match (top.parse::<u32>(), ctop.parse::<u32>()) {
                    // A clause heading comes once: a top-level number equal
                    // to the current one is a table row or a running head.
                    (Ok(t), Ok(c)) if !num.contains('.') => t == c + 1,
                    (Ok(t), Ok(c)) => t == c || t == c + 1,
                    (Err(_), Err(_)) => top == ctop || ctop == "?",
                    (Ok(_), Err(_)) => ctop == "?",
                    _ => false,
                };
                if ok {
                    flush(&mut buf, &buf_clause, &mut paras);
                    cur = num;
                    in_note = false;
                    // A Conformance clause (Clause 4 in the HTML editions,
                    // Clause 2 before) only explains the keywords.
                    let title = s.split_whitespace().nth(1).unwrap_or("");
                    inf = if top.parse::<u32>().is_ok() {
                        s.contains("(Informative)")
                            || s.contains("(informative)")
                            || (!cur.contains('.') && title == "Conformance")
                    } else {
                        annex_inf || s.contains("nformative")
                    };
                    continue;
                }
            }
        }
        let s = line;
        if ["NOTE", "Note", "EXAMPLE", "Example"]
            .iter()
            .any(|p| s.starts_with(p))
        {
            flush(&mut buf, &buf_clause, &mut paras);
            in_note = true;
        } else if in_note && note_ended && starts_sentence(s) {
            // The extraction can run the text after a note into it with no
            // blank line: a line that starts a sentence (or a numbered
            // item) after a line that ended one leaves the note.
            in_note = false;
        }
        note_ended = s.ends_with('.');
        if s.is_empty() {
            flush(&mut buf, &buf_clause, &mut paras);
            in_note = false;
            continue;
        }
        let top = cur.split('.').next().unwrap();
        if inf || in_note || ["1", "2", "3", "?", "BIB"].contains(&top) {
            continue;
        }
        if buf.is_empty() {
            buf_clause = cur.clone();
        }
        buf.push(' ');
        buf.push_str(s);
    }
    flush(&mut buf, &buf_clause, &mut paras);
    let mut out = BTreeMap::new();
    for (clause, text) in paras {
        let mut lower = collapse(&text).to_lowercase();
        // Text extraction glues a number to the word after it ("Section
        // 6.2shall").
        for w in ["shall", "should"] {
            for d in '0'..='9' {
                lower = lower.replace(&format!("{d}{w}"), &format!("{d} {w}"));
            }
        }
        // It can also break the word itself apart ("shal l", "s hall").
        let words: Vec<&str> = lower.split(' ').collect();
        let mut joined: Vec<String> = Vec::with_capacity(words.len());
        let mut k = 0;
        while k < words.len() {
            if let Some(next) = words.get(k + 1) {
                let tail = next.trim_end_matches(|c: char| !c.is_alphanumeric());
                let both = format!("{}{tail}", words[k]);
                if !words[k].is_empty() && !tail.is_empty() && (both == "shall" || both == "should")
                {
                    joined.push(format!("{}{next}", words[k]));
                    k += 2;
                    continue;
                }
            }
            joined.push(words[k].to_string());
            k += 1;
        }
        lower = joined.join(" ");
        // Or glue the word to the next one ("shoulduse", "shallbe"); the
        // English words that start the same way stay as they are.
        lower = lower
            .split(' ')
            .map(|w| {
                for (verb, words) in [
                    ("should", &["shoulder"][..]),
                    ("shall", &["shallow", "shallot"][..]),
                ] {
                    if let Some(rest) = w.strip_prefix(verb) {
                        if rest.starts_with(|c: char| c.is_ascii_lowercase())
                            && !words.iter().any(|x| w.starts_with(x))
                        {
                            return format!("{verb} {rest}");
                        }
                    }
                }
                w.to_string()
            })
            .collect::<Vec<_>>()
            .join(" ");
        let n = lower
            .split(". ")
            .filter(|s| {
                s.split(|c: char| !c.is_alphanumeric())
                    .any(|w| w == "shall" || w == "should")
            })
            .count();
        if n > 0 {
            *out.entry(clause).or_insert(0) += n;
        }
    }
    out
}

/// With `IMFERNO_SPEC_TXT` set to a folder of spec texts
/// (`st2067-2-2020.txt`, ...), compare the clauses that hold "shall" or
/// "should" sentences with the clauses of each requirement list. Without
/// it the test does nothing (the texts are not public).
/// Editions whose text extraction loses subclause numbers (unnumbered
/// headings, or headings the extraction does not keep), so their clauses
/// cannot be compared this way; they were compared with the documents by
/// hand.
const NUMBERS_LOST: &[(Spec, &str)] = &[
    (Spec::St2067_20, "2016"),
    (Spec::St2067_21, "2020"),
    (Spec::St2067_21, "2023"),
];

/// An edition that is an earlier text as amendments change it, with no
/// text of its own.
struct Amended {
    spec: Spec,
    edition: &'static str,
    /// The edition whose text is read.
    text: &'static str,
    /// Clauses (with their subclauses) whose text the amendments replace.
    replaced: &'static [&'static str],
    /// Clauses the amendments add "shall"/"should" sentences to, with how
    /// many (read off the amendment texts, whose headings are
    /// instructions, not clauses).
    added: &'static [(&'static str, usize)],
}

const AMENDED: &[Amended] = &[
    Amended {
        spec: Spec::St382,
        edition: "2007-Am1-Am2",
        text: "2007",
        // Am1:2012 replaces the title and body of Annex E.
        replaced: &["E"],
        // Am1: the Channel ID reading of Annex E; Am2:2013: constant duration
        // custom wrapping at the end of 6.4.
        added: &[("E", 1), ("6.4", 2)],
    },
    Amended {
        spec: Spec::St377_1,
        edition: "2011-Am1-Am2",
        text: "2011",
        // Am2:2012 moves 5.2.3 to 6.5 and renumbers 6.5 (Run-In) to 6.6,
        // replaces the Active Format Descriptor (G.2.5) and the external
        // essence index rules (11.5.2.2), and strikes the Closed and Open
        // cases of the FooterPartition of the header and body partition
        // packs (7.2.2, 7.3.2: one sentence fewer each).
        replaced: &["5.2.3", "6.5", "7.2.2", "7.3.2", "G.2.5", "11.5.2.2"],
        added: &[
            ("6.5", 2),
            ("6.6", 3),
            ("7.2.2", 7),
            ("7.3.2", 6),
            // Am2: Start Timecode values.
            ("9.9", 3),
            // Am2: three Table 26 rows and conditions 16 and 17.
            ("11.2.3", 5),
            ("11.5.2.2", 6),
            // Am2: Is RIP Present.
            ("A.2", 2),
            // Am2: three Essence Container Data rows, Singular Partition Usage.
            ("A.5", 3),
            ("A.5.1", 3),
            // Am1: Channel IDs and Mono Source Track IDs.
            ("B.23", 1),
            ("B.23.1", 2),
            ("B.23.2", 2),
            // Am2: no RP 224 node in the Picture Essence Coding UL.
            ("F.4.1", 1),
            ("G.2.5", 9),
        ],
    },
];

/// Clauses whose only "shall" sentence the text extraction runs into the
/// note before it (no blank line between them), so the reading above
/// drops it as part of the note; compared with the documents by hand.
const SENTENCE_IN_NOTE: &[(Spec, &str, &str)] = &[(Spec::St2067_101, "2018", "8.1")];

/// Annex clauses whose heading the text extraction splits at the period
/// ("A. 3 TimedText Resource SubDescriptor Set"), so the reading above
/// takes their sentences for those of the clause before: (spec, edition,
/// clause read, clause it is); compared with the documents by hand.
const HEADING_SPLIT: &[(Spec, &str, &str, &str)] = &[(Spec::St429_5, "2017", "A.1", "A.3")];

#[test]
fn requirement_clauses_match_the_spec_texts() {
    let Some(dir) = std::env::var_os("IMFERNO_SPEC_TXT") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let mut errors = Vec::new();
    for (spec, ed, reqs) in all_editions() {
        // W3C texts number top-level sections and annexes with a trailing
        // period ("6. Common Constraints", "B. ...") and write the keywords
        // in capitals, so this reading of SMPTE texts does not fit them;
        // the IMSC list was compared with the texts by hand.
        if spec == Spec::Imsc1 {
            continue;
        }
        let amended = AMENDED.iter().find(|a| a.spec == spec && a.edition == ed);
        let text_ed = amended.map_or(ed, |a| a.text);
        let file = dir.join(format!("{}-{text_ed}.txt", spec.id().to_lowercase()));
        let text = std::fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        // Texts made from the HTML editions mark headings with a link sign.
        let text = String::from_utf8_lossy(&text).replace('\u{1f517}', "");
        let mut in_text = clauses_in_text(&text);
        for (_, _, read, real) in HEADING_SPLIT.iter().filter(|h| h.0 == spec && h.1 == ed) {
            if let Some(n) = in_text.remove(*read) {
                in_text.insert(real.to_string(), n);
            }
        }
        if let Some(a) = amended {
            in_text.retain(|c, _| !a.replaced.iter().any(|r| within(c, r)));
            for (c, n) in a.added {
                *in_text.entry(c.to_string()).or_insert(0) += n;
            }
        }
        let mut listed: BTreeMap<&str, usize> = BTreeMap::new();
        for r in &reqs {
            *listed.entry(r.clause).or_insert(0) += 1;
        }
        let text_clauses: BTreeSet<&str> = in_text.keys().map(String::as_str).collect();
        let list_clauses: BTreeSet<&str> = listed.keys().copied().collect();
        let missing: Vec<_> = text_clauses.difference(&list_clauses).collect();
        let extra: Vec<_> = list_clauses
            .difference(&text_clauses)
            .filter(|c| !SENTENCE_IN_NOTE.contains(&(spec, ed, **c)))
            .collect();
        for c in &text_clauses {
            if let Some(&l) = listed.get(c) {
                if l != in_text[*c] {
                    eprintln!(
                        "{spec}:{ed} §{c}: {} sentences in the text, {l} requirements listed",
                        in_text[*c]
                    );
                }
            }
        }
        if NUMBERS_LOST.contains(&(spec, ed)) {
            continue;
        }
        if !(missing.is_empty() && extra.is_empty()) {
            errors.push(format!(
                "{spec}:{ed}: clauses with shall/should in the text but not listed: {missing:?}; listed but without shall/should in the text: {extra:?}"
            ));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

/// Incorporation is transitive: ST 2067-50 §5.1 brings in ST 2067-2:2016,
/// whose §5.1.1 brings in ST 2067-5:2013; each edition counts once.
#[test]
fn incorporation_is_transitive() {
    let app5 = requirements(Spec::St2067_50, "2018").unwrap();
    let r = app5
        .iter()
        .find(|r| r.inc.is_some_and(|i| i.spec == Spec::St2067_2))
        .unwrap();
    let parts = incorporated(r);
    let gc = "The essence is wrapped in the MXF Generic Container";
    assert_eq!(parts.iter().filter(|q| q.summary == gc).count(), 1);
    assert!(parts.iter().all(|q| q.inc.is_none()));
}
