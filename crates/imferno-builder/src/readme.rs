//! The `README.md` of a package built from a recipe: what the package is,
//! its case ID, the standards and editions it is written for, the outcome
//! it is built for and how to rebuild it.
//!
//! The README is an asset of the package, listed in the Packing List as
//! `text/markdown` and in the Asset Map (ST 2067-2:2016 and 2020 §7.3.1:
//! the Packing List may list assets Table 19 does not; ST 429-8 §6.5: any
//! MIME type). Its Id is in [`crate::Imp::readme_id`]. Its bytes follow
//! from the recipe alone, so they go into the case hash.
//!
//! Preset descriptions are written by hand ([`PRESET_DESCRIPTIONS`]); the
//! description of a rule mutation is made from its entry
//! ([`mutation_description`]).

use crate::recipe::{Recipe, RecipeError};
use crate::rule_cases::{kebab, RuleMutation};

/// The file name of the README in the package.
pub const FILE_NAME: &str = "README.md";

/// Its media type (RFC 7763).
pub const MEDIA_TYPE: &str = "text/markdown";

/// Where the recipes live.
pub const REPOSITORY: &str = "https://github.com/jpwesselink/imferno";

/// The repository's license text; the README names its copyright line.
const LICENSE: &str = include_str!("../../../LICENSE");

/// The copyright line of the repository's LICENSE.
pub fn copyright() -> &'static str {
    LICENSE
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("Copyright"))
        .expect("LICENSE has a copyright line")
}

/// What each built-in preset is, by name.
pub const PRESET_DESCRIPTIONS: &[(&str, &str)] = &[
    (
        "app2v2013-base",
        "A valid App #2 package under the 2013 editions: HD picture, stereo PCM audio and timed text, in one CPL.",
    ),
    (
        "app2v2016-base",
        "A valid App #2 package under the 2016 editions: HD picture, stereo PCM audio and timed text, in one CPL.",
    ),
    (
        "app2v2016-rgb",
        "A valid App #2 package under the 2016 editions with an RGB picture, stereo PCM audio and timed text.",
    ),
    (
        "app2e2014-base",
        "A valid App #2E 2014 package: HD picture, stereo PCM audio and timed text, in one CPL.",
    ),
    (
        "app2e2016-rgb-p25",
        "A valid App #2E 2016 package with an RGB picture at 25 frames per second, stereo PCM audio and timed text.",
    ),
    (
        "app2e2020-base",
        "A valid App #2E 2020 package: HD picture, stereo PCM audio and timed text, in one CPL. Most fault cases start from this package.",
    ),
    (
        "app2e2020-uhd-b12-pcm51",
        "A valid App #2E 2020 package with a UHD 12-bit picture, 5.1 PCM audio and timed text.",
    ),
    (
        "app2e2020-ycc-p5994",
        "A valid App #2E 2020 package with a YCbCr picture at 59.94 frames per second, stereo PCM audio and timed text.",
    ),
    (
        "app2e2023-base",
        "A valid App #2E 2023 package: HD picture, stereo PCM audio and timed text, in one CPL.",
    ),
    (
        "app2e2023-uhd-ht",
        "A valid App #2E 2023 package with a UHD picture coded in High Throughput JPEG 2000, stereo PCM audio and timed text.",
    ),
    (
        "app2e2026-base",
        "A valid App #2E 2026 package: HD picture, stereo PCM audio and timed text, in one CPL.",
    ),
    (
        "app2e2026-b12-ht-nott",
        "A valid App #2E 2026 package with a 12-bit High Throughput JPEG 2000 picture and stereo PCM audio, without timed text.",
    ),
    (
        "app2e2020-opl",
        "A valid App #2E 2020 package with an Output Profile List for its CPL: image decode, crop, scale and encode macros and an audio routing macro.",
    ),
    (
        "app2e2020-scm",
        "A valid App #2E 2020 package with a Sidecar Composition Map that associates one small text file with the CPL.",
    ),
    (
        "app2v2013-opl",
        "A valid App #2 2013 package with an Output Profile List for its CPL: image decode, crop, scale and encode macros and an audio routing macro.",
    ),
    (
        "app2e2020-isxd",
        "A valid App #2E 2020 package with an ISXD Track File of XML documents (ST 2067-202) next to the picture, audio and timed text.",
    ),
    (
        "app2e2020-iab",
        "A valid App #2E 2020 package with an IAB immersive audio Track File, checked against ST 2067-201:2026.",
    ),
    (
        "app2e2016-iab",
        "A valid App #2E 2016 package with an IAB immersive audio Track File, checked against ST 2067-201:2019.",
    ),
    (
        "app2e2020-sadm",
        "A valid App #2E 2020 package with an MGA S-ADM audio Track File in Operational Mode A (ST 2067-203:2023).",
    ),
    (
        "app2e2020-sadm-sadm2",
        "A valid App #2E 2020 package whose S-ADM audio Virtual Track plays two MGA S-ADM Track Files one after the other.",
    ),
    (
        "app2e2026-adm",
        "A valid App #2E 2026 package with an ADM audio Track File in Operational Mode A (ST 2067-204:2026-05).",
    ),
    (
        "app2e2026-adm-adm2",
        "A valid App #2E 2026 package whose ADM audio Virtual Track plays two ADM audio Track Files one after the other.",
    ),
    (
        "app5v2018-base",
        "A valid App #5 (ACES) package: an ACES picture Track File with a PNG Target Frame, stereo PCM audio and timed text.",
    ),
    (
        "app5v2018-picture2",
        "A valid App #5 (ACES) package whose Main Image Virtual Track plays two ACES picture Track Files one after the other.",
    ),
    (
        "app2e2020-signed-cpl",
        "A valid App #2E 2020 package whose CPL is signed. The keys and certificates are made up for testing and must not be trusted.",
    ),
    (
        "app2e2020-signed-pkl",
        "A valid App #2E 2020 package whose Packing List is signed. The keys and certificates are made up for testing and must not be trusted.",
    ),
    (
        "app2e2020-signed-cpl-signed-pkl",
        "A valid App #2E 2020 package whose CPL and Packing List are both signed. The keys and certificates are made up for testing and must not be trusted.",
    ),
    (
        "app2e2020-scm-signed-scm",
        "A valid App #2E 2020 package with a signed Sidecar Composition Map. The keys and certificates are made up for testing and must not be trusted.",
    ),
    (
        "app2e2020-encrypted",
        "A valid App #2E 2020 package whose picture is encrypted with AES-128 (ST 429-6). The key is made up for testing.",
    ),
    (
        "app2e2020-integrity",
        "A valid App #2E 2020 package whose picture frames carry integrity checks (MICs, ST 2067-2 §5.2.4) without being encrypted.",
    ),
    (
        "app2e2020-isxd-isxd2",
        "A valid App #2E 2020 package whose ISXD Virtual Track plays two ISXD Track Files one after the other.",
    ),
    (
        "app2e2020-iab-iab2",
        "A valid App #2E 2020 package whose IAB Virtual Track plays two IAB Track Files one after the other.",
    ),
    (
        "app2e2020-picture2",
        "A valid App #2E 2020 package whose Main Image Virtual Track plays two picture Track Files one after the other.",
    ),
    (
        "app2v2016-picture2",
        "A valid App #2 2016 package whose Main Image Virtual Track plays two picture Track Files one after the other.",
    ),
    (
        "app2e2020-stereo",
        "A valid App #2E 2020 package with a stereoscopic picture: each Resource of the Main Image track plays a left and a right eye Track File (ST 2067-2 Annex C).",
    ),
    (
        "app2e2020-anc",
        "A valid App #2E 2020 package with an Ancillary Data Track File of ST 436-1 ANC packets (ST 2067-2 §5.5).",
    ),
    (
        "app2e2020-cdp",
        "A valid App #2E 2020 package with a CDP Virtual Track of captions that belongs to the timed text track (ST 2067-2 §6.3.5).",
    ),
    (
        "app2e2020-audio2",
        "A valid App #2E 2020 package whose audio Virtual Track plays two audio Track Files one after the other.",
    ),
    (
        "app2e2020-audiob",
        "A valid App #2E 2020 package with two audio Virtual Tracks.",
    ),
    (
        "app2e2020-gosg",
        "A valid App #2E 2020 package whose stereo soundfield group sits in a Main Program group of soundfield groups (ST 2067-2 §5.3.6.4).",
    ),
    (
        "app2e2020-unplayed",
        "A valid App #2E 2020 package with an extra audio Track File that no CPL plays. imferno notes that the file is not used.",
    ),
    (
        "app2e2020-ttfont",
        "A valid App #2E 2020 package whose timed text uses a font that the timed text Track File carries (ST 2067-2 §5.4.6).",
    ),
    (
        "app2e2020-kag512",
        "The App #2E 2020 base package with the picture Track File's KAG size set to 512 instead of 1. This breaks ST 2067-5:2020 §5.2.5.",
    ),
    (
        "app2e2020-idx-missing",
        "The App #2E 2020 base package with the index table left out of the picture Track File. This breaks ST 2067-5:2020 §5.1.1.",
    ),
    (
        "app2e2020-idx-lead",
        "The App #2E 2020 base package with the picture's index table placed before the essence instead of after it. This breaks ST 2067-2:2020 §5.1.4.",
    ),
    (
        "app2e2020-idx-footer",
        "The App #2E 2020 base package with the picture's index table in the footer partition, next to the header metadata. This breaks ST 2067-5:2020 §5.1.5.",
    ),
    (
        "app2e2020-rip-missing",
        "The App #2E 2020 base package with the Random Index Pack left out of the picture Track File. This breaks ST 2067-5:2020 §5.1.5.",
    ),
    (
        "app2e2020-header-open",
        "The App #2E 2020 base package with the picture's header partition marked open and incomplete. This is allowed, since the footer partition is closed and complete.",
    ),
    (
        "app2e2020-rate-mismatch",
        "The App #2E 2020 base package with the picture Track File at 25 frames per second under a CPL at 24. This breaks ST 2067-2:2020 §6.3.1.",
    ),
    (
        "app2e2020-index-rate-mismatch",
        "The App #2E 2020 base package with the picture's index table at an edit rate of 25/1 while the track runs at 24/1. This goes against ST 377-1:2011 §11.2.3.",
    ),
    (
        "app2e2020-mcatitle-missing",
        "The App #2E 2020 base package with the MCA Title left out of the audio's soundfield group label. This breaks ST 2067-2:2020 §5.3.6.5.",
    ),
    (
        "app2e-two-editions",
        "Two CPLs, one of App #2E 2023 and one of App #2E 2026, that share one HD picture Track File. The first plays stereo audio, the second 5.1 audio.",
    ),
];

/// The description of preset `name`.
pub fn preset_description(name: &str) -> Option<&'static str> {
    PRESET_DESCRIPTIONS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, d)| *d)
}

/// The outcome of a recipe (its `expect`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expect {
    Valid,
    /// One finding: its code and severity.
    Finding {
        code: String,
        severity: String,
    },
}

impl Expect {
    pub fn parse(text: &str) -> Result<Expect, RecipeError> {
        if text == "valid" {
            return Ok(Expect::Valid);
        }
        let bad = || {
            RecipeError::Invalid(format!(
                "expect {text:?}: `valid` or `<code> <Error|Warning|Info>`"
            ))
        };
        let (code, severity) = text.split_once(' ').ok_or_else(bad)?;
        if !["Error", "Warning", "Info"].contains(&severity) || !code.contains('/') {
            return Err(bad());
        }
        Ok(Expect::Finding {
            code: code.to_string(),
            severity: severity.to_string(),
        })
    }
}

/// `ST2067-2:2020:7.3.1/Name` → (`ST 2067-2`, `2020`, `7.3.1`, `Name`).
fn code_parts(code: &str) -> (String, &str, &str, &str) {
    let (head, name) = code.rsplit_once('/').unwrap_or((code, ""));
    let mut parts = head.splitn(3, ':');
    let spec = parts.next().unwrap_or_default();
    let edition = parts.next().unwrap_or_default();
    let clause = parts.next().unwrap_or_default();
    let spec = spec
        .strip_prefix("ST")
        .map_or(spec.to_string(), |n| format!("ST {n}"));
    (spec, edition, clause, name)
}

/// `7.3.1` → `§7.3.1`; `A.3` → `Annex A.3`.
fn clause_ref(clause: &str) -> String {
    if clause.starts_with(|c: char| c.is_ascii_digit()) {
        format!("§{clause}")
    } else {
        format!("Annex {clause}")
    }
}

/// `MainImageEditRateMismatch` → `main image edit rate mismatch`; an
/// acronym stays in capitals (`UuidNotRfc4122` → `UUID not RFC4122`).
pub fn rule_words(name: &str) -> String {
    let mut out = Vec::new();
    let mut at = 0;
    for w in kebab(name).split('-') {
        let original = &name[at..at + w.len()];
        at += w.len();
        let acronym = original.chars().filter(char::is_ascii_uppercase).count() > 1
            || [
                "uuid", "cpl", "pkl", "rfc4122", "mca", "pcm", "kag", "xml", "mime", "mxf", "uri",
                "opl", "scm", "iab", "isxd", "adm", "sadm", "rip", "ul", "umid", "mic", "crc",
            ]
            .contains(&w);
        out.push(if w == "id" {
            "Id".to_string()
        } else if acronym {
            original.to_ascii_uppercase()
        } else {
            // `type5` → `type 5`, `version4` → `version 4`.
            let w = original.to_ascii_lowercase();
            match w.find(|c: char| c.is_ascii_digit()) {
                Some(at) if at > 0 && w[at..].chars().all(|c| c.is_ascii_digit()) => {
                    format!("{} {}", &w[..at], &w[at..])
                }
                _ => w,
            }
        });
    }
    out.join(" ")
}

/// `rule` in a sentence: `ST 2067-2:2020 §7.3.1 (asset Id not Type 5)`.
fn rule_ref(code: &str) -> String {
    let (spec, edition, clause, name) = code_parts(code);
    format!(
        "{spec}:{edition} {} ({})",
        clause_ref(clause),
        rule_words(name)
    )
}

/// The Application of a recipe `app` name, with its standard.
fn application(app: &str) -> String {
    let (label, std) = match app {
        "app2v2013" => ("App #2", "ST 2067-20:2013"),
        "app2v2016" => ("App #2", "ST 2067-20:2016"),
        "app2e2014" => ("App #2E", "ST 2067-21:2014"),
        "app2e2016" => ("App #2E", "ST 2067-21:2016"),
        "app2e2020" => ("App #2E", "ST 2067-21:2020"),
        "app2e2023" => ("App #2E", "ST 2067-21:2023"),
        "app2e2026" => ("App #2E", "ST 2067-21:2026"),
        "app5v2018" => ("App #5 (ACES)", "ST 2067-50:2018"),
        other => return other.to_string(),
    };
    format!("{label}, {std}")
}

/// `App #2E 2020` for a preset name `app2e2020-…`.
fn app_label(preset: &str) -> String {
    let app = preset.split('-').next().unwrap_or(preset);
    match app {
        "app5v2018" => "App #5 (ACES)".to_string(),
        _ => {
            let (kind, year) = app.split_at(app.len().saturating_sub(4));
            let kind = match kind {
                "app2v" => "App #2",
                "app2e" => "App #2E",
                _ => kind,
            };
            format!("{kind} {year}")
        }
    }
}

/// At most 60 characters of `value`, in quotes.
fn quoted(value: &str) -> String {
    let v: String = value.chars().take(60).collect();
    if v.len() < value.len() {
        format!("\"{v}…\"")
    } else {
        format!("\"{v}\"")
    }
}

/// A value without its type prefix (`u32:5` → `5`).
fn plain_value(value: &str) -> &str {
    for p in ["u8:", "u16:", "u32:", "u64:", "i64:", "rational:"] {
        if let Some(v) = value.strip_prefix(p) {
            return v;
        }
    }
    value
}

/// `Element#2` → `the third Element element`.
fn element(e: &str) -> String {
    let (name, k) = match e.split_once('#') {
        Some((n, k)) => (n, k.parse::<usize>().ok()),
        None => (e, None),
    };
    if name == "?xml" {
        return "the XML declaration".to_string();
    }
    let word = match k.map(|k| k + 1) {
        None | Some(1) => return format!("the {name} element"),
        Some(2) => "second",
        Some(3) => "third",
        Some(4) => "fourth",
        Some(5) => "fifth",
        Some(6) => "sixth",
        Some(n) => return format!("{name} element number {n}"),
    };
    format!("the {word} {name} element")
}

/// What an XML edit does to `subject`.
fn xml_change(subject: &str, value: &str) -> String {
    if value == "remove" {
        format!("{subject} is removed")
    } else if value == "duplicate" {
        format!("{subject} is duplicated")
    } else if let Some(v) = value.strip_prefix("text:") {
        format!("{subject} is set to {}", quoted(v))
    } else if let Some(v) = value.strip_prefix("insert-after:") {
        format!("{} is inserted after {subject}", quoted(v))
    } else if let Some(v) = value.strip_prefix("insert-before:") {
        format!("{} is inserted before {subject}", quoted(v))
    } else if let Some(v) = value.strip_prefix("attr:") {
        format!("{subject} gets the attribute {}", quoted(v))
    } else if let Some(v) = value.strip_prefix("rename:") {
        format!("{subject} is renamed to {v}")
    } else if let Some(v) = value.strip_prefix("text-of:") {
        format!("{subject} is given the text of {}", element(v))
    } else {
        format!("{subject} is set to {}", quoted(value))
    }
}

/// `timed-text` → `timed text`.
fn role_words(role: &str) -> String {
    role.replace('-', " ")
}

/// One mutation in words.
fn mutation_words(target: &str, value: &str) -> String {
    let parts: Vec<&str> = target.split('/').collect();
    let doc = |p: &[&str]| -> (String, usize) {
        match p[0] {
            "pkl" => ("the Packing List".into(), 1),
            "assetmap" => ("the Asset Map".into(), 1),
            "cpl" if p.get(1) == Some(&"0") => ("the CPL".into(), 2),
            "cpl" => (format!("CPL {}", p.get(1).unwrap_or(&"?")), 2),
            "opl" => ("the Output Profile List".into(), 2),
            "scm" => ("the Sidecar Composition Map".into(), 2),
            other => (other.to_string(), 1),
        }
    };
    if parts[0] == "trackfile" && parts.len() >= 3 {
        let role = role_words(parts[1]);
        let rest = &parts[2..];
        let tf = format!("the {role} Track File");
        return match rest {
            ["omit"] if value == "file" => format!("the file of {tf} is not written"),
            ["omit"] => format!("{tf} is left out"),
            ["item", set, elem] => {
                let set = if *set == "descriptor" {
                    "File Descriptor".to_string()
                } else {
                    set.replace('#', " number ")
                };
                if value == "remove" {
                    format!("in {tf}, the {elem} item of the {set} is removed")
                } else {
                    format!(
                        "in {tf}, the {elem} item of the {set} is set to {}",
                        quoted(plain_value(value))
                    )
                }
            }
            ["klv", "remove"] => format!("in {tf}, the {value} set is removed"),
            ["klv", "duplicate"] => format!("in {tf}, the {value} set is written twice"),
            ["klv", "move-after"] => format!("in {tf}, the sets are reordered: {value}"),
            ["klv", rest @ ..] => format!(
                "in {tf}, the {} is set to {}",
                rest.join(" ").replace('_', " "),
                quoted(plain_value(value))
            ),
            ["encryption", field] => format!(
                "in {tf}, the encrypted triplets' {} is set to {}",
                field.replace('_', " ").replace('#', " number "),
                quoted(plain_value(value))
            ),
            _ => format!(
                "in {tf}, the {} is set to {}",
                rest.join(" ").replace('_', " "),
                quoted(plain_value(value))
            ),
        };
    }
    let (d, skip) = doc(&parts);
    let rest = &parts[skip.min(parts.len())..];
    match rest {
        ["cert", which, field] => format!(
            "the {which} certificate {d} is signed with gets {} {}",
            field.replace('_', " "),
            quoted(value)
        ),
        [e] => xml_change(&format!("{} of {d}", element(e)), value),
        _ => format!("{target} is set to {}", quoted(value)),
    }
}

/// The description of a rule mutation: what it starts from, what it
/// changes and which rule and clause that breaks.
pub fn mutation_description(m: &RuleMutation) -> String {
    let mut changes: Vec<String> = m
        .mutations
        .iter()
        .take(3)
        .map(|(t, v)| mutation_words(t, v))
        .collect();
    if m.mutations.len() > 3 {
        changes.push(format!(
            "and {} more (see the recipe)",
            m.mutations.len() - 3
        ));
    }
    let one = if changes.len() == 1 {
        "one change"
    } else {
        "these changes"
    };
    let severity = match m.severity {
        "Error" => "an error",
        "Warning" => "a warning",
        _ => "a notice",
    };
    format!(
        "The {} {} package with {one}: {}. This breaks {}, reported as {severity}.",
        app_label(m.base.0),
        if m.base.0.ends_with("-base") {
            "base".to_string()
        } else {
            format!("\"{}\"", m.base.0)
        },
        changes.join("; "),
        rule_ref(m.code),
    )
}

/// Where the recipe of case `id` is committed, under `corpus/recipes/`:
/// `presets/` for a built-in preset, `mutations/<spec>-<edition>/` for a
/// rule mutation; `None` for another recipe.
fn recipe_path(r: &Recipe, id: &str) -> Option<String> {
    if preset_description(&r.name).is_some() {
        return Some(format!("presets/{id}.toml"));
    }
    match Expect::parse(r.expect.as_deref()?).ok()? {
        Expect::Finding { code, .. } => {
            let mut parts = code.split(':');
            let spec = parts.next()?;
            let edition = parts.next()?;
            Some(format!(
                "mutations/{}/{id}.toml",
                format!("{spec}-{edition}").to_ascii_lowercase()
            ))
        }
        Expect::Valid => None,
    }
}

/// The README of the package of normalized recipe `r`, case `id`.
pub fn readme(r: &Recipe, id: &str) -> String {
    let mut t = format!("# Test package {id}\n\n");
    if !r.description.is_empty() {
        t.push_str(&r.description);
        t.push_str("\n\n");
    }
    t.push_str(&format!("- Case ID: `{id}`\n"));
    t.push_str(&format!(
        "- Core Constraints: ST 2067-2:{}\n",
        r.core.as_deref().unwrap_or("?")
    ));
    let mut apps: Vec<String> = Vec::new();
    for c in &r.cpls {
        let a = application(&c.app);
        if !apps.contains(&a) {
            apps.push(a);
        }
    }
    t.push_str(&format!("- Application: {}\n", apps.join("; ")));
    let outcome = match r.expect.as_deref().map(Expect::parse) {
        Some(Ok(Expect::Valid)) => "valid, no errors".to_string(),
        Some(Ok(Expect::Finding { code, severity })) => {
            format!(
                "`{code}` ({severity}), and nothing else; the rule is {}",
                rule_ref(&code)
            )
        }
        _ => "not stated".to_string(),
    };
    t.push_str(&format!("- Expected result: {outcome}\n"));
    t.push_str(&format!("- Rebuild: `cargo xtask build-case {id}`\n\n"));
    t.push_str(
        "This file is listed in the Packing List and the Asset Map as an asset of type \
         text/markdown.\n\n",
    );
    t.push_str("## Source and license\n\n");
    match recipe_path(r, id) {
        Some(path) => t.push_str(&format!(
            "Generated by imferno-builder from the recipe `corpus/recipes/{path}` in {REPOSITORY}\n"
        )),
        None => t.push_str(&format!(
            "Generated by imferno-builder (see {REPOSITORY}) from the recipe of case {id}\n"
        )),
    }
    t.push_str(&format!(
        "{}. MIT License; see LICENSE in the repository.\n",
        copyright()
    ));
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copyright_is_the_license_line() {
        let line = LICENSE
            .lines()
            .find(|l| l.starts_with("Copyright (c) "))
            .unwrap();
        assert_eq!(copyright(), line);
    }

    #[test]
    fn readme_says_what_the_package_is_and_where_it_comes_from() {
        let r = Recipe::preset("app2e2020-base", 5)
            .unwrap()
            .normalized()
            .unwrap();
        let id = r.id().unwrap();
        let text = readme(&r, &id);
        assert!(text.starts_with(&format!("# Test package {id}\n\n")));
        assert!(text.contains(preset_description("app2e2020-base").unwrap()));
        assert!(text.contains("- Expected result: valid, no errors\n"));
        assert!(text.contains("- Core Constraints: ST 2067-2:2020\n"));
        assert!(text.contains("- Application: App #2E, ST 2067-21:2020\n"));
        assert!(text.contains(&format!("`cargo xtask build-case {id}`")));
        let footer = format!(
            "## Source and license\n\nGenerated by imferno-builder from the recipe \
             `corpus/recipes/presets/{id}.toml` in {REPOSITORY}\n{}. MIT License; see \
             LICENSE in the repository.\n",
            copyright()
        );
        assert!(text.ends_with(&footer), "{text}");
    }

    #[test]
    fn mutation_readme_names_its_rule_and_folder() {
        let m = crate::rule_cases::RULE_MUTATIONS
            .iter()
            .find(|m| m.code == "ST429-8:2007:6.5/TypeNotMime")
            .unwrap();
        let r = m.recipe().unwrap();
        let id = r.id().unwrap();
        assert_eq!(
            r.description,
            "The App #2E 2020 base package with one change: the fourth Type element of the \
             Packing List is set to \"text/xml;bad\". This breaks ST 429-8:2007 §6.5 (type not \
             MIME), reported as an error."
        );
        let text = readme(&r.normalized().unwrap(), &id);
        assert!(text.contains(
            "- Expected result: `ST429-8:2007:6.5/TypeNotMime` (Error), and nothing else"
        ));
        assert!(text.contains(&format!(
            "`corpus/recipes/mutations/st429-8-2007/{id}.toml`"
        )));
    }

    #[test]
    fn every_preset_has_a_description_and_an_outcome() {
        for (name, _) in PRESET_DESCRIPTIONS {
            if *name == "app2e-two-editions" {
                continue;
            }
            assert!(
                crate::rule_cases::preset_expect(name).is_some(),
                "{name} has no outcome"
            );
        }
    }

    #[test]
    fn expect_parses() {
        assert_eq!(Expect::parse("valid").unwrap(), Expect::Valid);
        assert!(Expect::parse("ST2067-2:2020:7.3.1/AssetIdNotType5 Error").is_ok());
        assert!(Expect::parse("nonsense").is_err());
        assert!(Expect::parse("ST2067-2:2020:7.3.1/AssetIdNotType5 Fatal").is_err());
    }
}
