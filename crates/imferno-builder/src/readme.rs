//! The `README.md` of a package built from a recipe: what the package is,
//! its case name and recipe hash, the standards and editions it is written
//! for, the outcome it is built for and how to rebuild it.
//!
//! The README is an asset of the package, listed in the Packing List as
//! `text/markdown` and in the Asset Map (ST 2067-2:2016 and 2020 §7.3.1:
//! the Packing List may list assets Table 19 does not; ST 429-8 §6.5: any
//! MIME type). Its Id is in [`crate::Imp::readme_id`]. Its bytes follow
//! from the recipe alone.
//!
//! Preset descriptions are written by hand ([`PRESET_DESCRIPTIONS`]); the
//! description of a rule mutation is made from its entry
//! ([`mutation_description`]).

use crate::recipe::{Case, Recipe, RecipeError};
use crate::rule_cases::{kebab, RuleMutation};

/// The file name of the README in the package.
pub const FILE_NAME: &str = "README.md";

/// Its media type (RFC 7763).
pub const MEDIA_TYPE: &str = "text/markdown";

/// Where the recipes live.
pub const REPOSITORY: &str = "https://github.com/jpwesselink/imferno";

/// The repository's license text; the README names its copyright holder.
const LICENSE: &str = include_str!("../../../LICENSE");

/// The copyright line of the repository's LICENSE without its years:
/// `Copyright (c) JP Wesselink`. The years stay in LICENSE only, so a new
/// year changes no README and no package.
pub fn copyright() -> String {
    copyright_without_years(LICENSE)
}

/// The copyright holder of the repository's LICENSE: `JP Wesselink`.
pub fn holder() -> String {
    copyright()
        .trim_start_matches("Copyright (c)")
        .trim()
        .to_string()
}

/// The opening of the provenance the essence of a built Track File carries.
pub const ESSENCE_OPENING: &str = "Imferno testing materials.";

/// The copyright notice the essence of a built Track File carries:
/// `Imferno testing materials. (C) JP Wesselink. MIT License. <repository>`.
/// Plain ASCII, so it fits a Latin JPEG 2000 comment as is.
pub fn essence_copyright() -> String {
    format!(
        "{ESSENCE_OPENING} (C) {}. MIT License. {REPOSITORY}",
        holder()
    )
}

/// [`essence_copyright`] followed by the builder format and `role`, the
/// role path the Track File's identifiers are derived under
/// (`trackfile/<role>/<hash>` when built from a recipe).
///
/// Not the case name or recipe hash: a Track File of one spec has the same
/// Id, and so must have the same bytes, in every case that holds it.
pub fn essence_provenance(role: &str) -> String {
    format!(
        "{} - imferno-builder format {}, {role}",
        essence_copyright(),
        crate::FORMAT
    )
}

/// The copyright line of `license` (`Copyright (c) <years> <holder>`)
/// without its years.
fn copyright_without_years(license: &str) -> String {
    let line = license
        .lines()
        .map(str::trim)
        .find_map(|l| l.strip_prefix("Copyright (c)"))
        .expect("LICENSE has a copyright line")
        .trim();
    let holder = match line.split_once(' ') {
        Some((years, holder))
            if years
                .chars()
                .all(|c| c.is_ascii_digit() || c == '-' || c == ',') =>
        {
            holder.trim()
        }
        _ => line,
    };
    format!("Copyright (c) {holder}")
}

/// What each built-in preset is, by name.
pub const PRESET_DESCRIPTIONS: &[(&str, &str)] = &[
    (
        "app2e2020-noaudio-nott",
        "A valid App #2E 2020 package with an HD picture alone, in one CPL.",
    ),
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
        "A valid App #2E 2020 package whose picture is encrypted with AES-128 (ST 429-6). It is not fully validated: without the key imferno cannot check the picture itself. The key is made up for testing.",
    ),
    (
        "app2e2020-isxd-encrypted",
        "A valid App #2E 2020 package whose ISXD Track File is encrypted with AES-128 (ST 429-6). It is not fully validated: without the key imferno cannot check the XML documents in it. The key is made up for testing.",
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
        "app2e2020-ycc-p25-stereo",
        "A valid App #2E 2020 package with a stereoscopic Y'C'BC'R picture at 25 frames per second: each Resource of the Main Image track plays a left and a right eye Track File (ST 2067-2 Annex C).",
    ),
    (
        "app2e2020-ycc-i25",
        "A valid App #2E 2020 package with an interlaced Y'C'BC'R picture at 25 frames per second: each frame two fields, each field a JPEG 2000 codestream in an essence element of its own (ST 422 I1).",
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
        "app2e2020-unplayed-anc",
        "A valid App #2E 2020 package with an extra Ancillary Data Track File of ST 436-1 ANC packets that no CPL plays. imferno notes that the file is not used.",
    ),
    (
        "app2v2013-unplayed-anc",
        "A valid App #2 package under the 2013 editions with an extra Ancillary Data Track File of ST 436-1 ANC packets that no CPL plays. imferno notes that the file is not used.",
    ),
    (
        "app2e2020-unplayed-mpeg",
        "A valid App #2E 2020 package with an extra MPEG-2 video Track File (ST 381-1) that no CPL plays. imferno notes that the file is not used.",
    ),
    (
        "app2v2013-unplayed-mpeg",
        "A valid App #2 package under the 2013 editions with an extra MPEG-2 video Track File (ST 381-1) that no CPL plays. imferno notes that the file is not used.",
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
        "The App #2E 2020 base package with the picture's index table at an edit rate of 25/1 while the track runs at 24/1. This goes against ST 377-1:2011 §11.2.3 (index edit rate not track edit rate); imferno reports it as a warning.",
    ),
    (
        "app2e2020-mcatitle-missing",
        "The App #2E 2020 base package with the MCA Title left out of the audio's soundfield group label. This breaks ST 2067-2:2020 §5.3.6.5.",
    ),
    (
        "app2v2013-showcase",
        "A valid App #2 package under the 2013 editions that you can play: two seconds of a title card in HD 10-bit YCbCr 4:2:2 JPEG 2000 (Broadcast Contribution profile), stereo PCM with a 1 kHz tone on the left channel, then on the right, and timed text.",
    ),
    (
        "app2e2020-ycc-showcase",
        "A valid App #2E 2020 package that you can play: two seconds of a title card in HD 10-bit YCbCr 4:2:2 JPEG 2000 (IMF 2K profile), stereo PCM with a 1 kHz tone on the left channel, then on the right, and timed text.",
    ),
    (
        "app2e2020-uhd-b12-pcm51-showcase",
        "A valid App #2E 2020 package that you can play: two seconds of a title card in UHD 12-bit RGB JPEG 2000 (IMF 4K profile), 5.1 PCM with a tone on each channel in turn (1 kHz; 80 Hz on LFE), and timed text.",
    ),
    (
        "app2e2023-uhd-ht-showcase",
        "A valid App #2E 2023 package that you can play: two seconds of a title card in UHD 10-bit RGB High Throughput JPEG 2000, stereo PCM with a 1 kHz tone on the left channel, then on the right, and timed text.",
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
    /// Several findings, each once: code and severity
    /// (`<code> <Severity>; <code> <Severity>`).
    Findings(Vec<(String, String)>),
}

impl Expect {
    pub fn parse(text: &str) -> Result<Expect, RecipeError> {
        if text == "valid" {
            return Ok(Expect::Valid);
        }
        let bad = || {
            RecipeError::Invalid(format!(
                "expect {text:?}: `valid` or `<code> <Error|Warning|Info>`, several \
                 separated by `; `"
            ))
        };
        let one = |part: &str| -> Result<(String, String), RecipeError> {
            let (code, severity) = part.split_once(' ').ok_or_else(bad)?;
            if !["Error", "Warning", "Info"].contains(&severity) || !code.contains('/') {
                return Err(bad());
            }
            Ok((code.to_string(), severity.to_string()))
        };
        if text.contains("; ") {
            return Ok(Expect::Findings(
                text.split("; ").map(one).collect::<Result<_, _>>()?,
            ));
        }
        let (code, severity) = one(text)?;
        Ok(Expect::Finding { code, severity })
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

/// The description of a rule mutation: what it starts from, what it
/// changes (every change, see [`crate::describe`]) and what that does: an
/// error breaks the rule's clause; a warning or a notice goes against it
/// (a recommendation, or a requirement imferno does not report as an error).
pub fn mutation_description(m: &RuleMutation) -> String {
    let changes = crate::describe::changes(m.base, m.mutations);
    let one = if m.mutations.len() == 1 {
        "one change"
    } else {
        "these changes"
    };
    format!(
        "The {} {} package with {one}: {}. {}",
        app_label(m.base.0),
        if m.base.0.ends_with("-base") {
            "base".to_string()
        } else {
            format!("\"{}\"", m.base.0)
        },
        changes.join("; "),
        consequence(m.code, m.severity),
    )
}

/// What a finding of `code` with `severity` means, in a sentence.
pub fn consequence(code: &str, severity: &str) -> String {
    match severity {
        "Warning" => format!(
            "This goes against {}; imferno reports it as a warning.",
            rule_ref(code)
        ),
        "Info" => format!(
            "This goes against {}; imferno reports it as a notice.",
            rule_ref(code)
        ),
        _ => format!("This breaks {}, reported as an error.", rule_ref(code)),
    }
}

/// Whether the package of `r` carries the font [`crate::track_file::FONT`]:
/// a timed text font resource whose stream no mutation replaces.
fn carries_font(r: &Recipe) -> bool {
    r.mutations.iter().any(|m| {
        let Some(role) = m.target.strip_suffix("/timed_text_resource") else {
            return false;
        };
        m.value.trim_start().starts_with("font ")
            && !r
                .mutations
                .iter()
                .any(|o| o.target.starts_with(&format!("{role}/generic_stream/")))
    })
}

/// The README of the package of normalized recipe `r`, of `case`.
pub fn readme(r: &Recipe, case: &Case) -> String {
    let name = &case.name;
    let mut t = format!("# Test package {name}\n\n");
    if !r.description.is_empty() {
        t.push_str(&r.description);
        t.push_str("\n\n");
    }
    t.push_str(&format!("- Case: `{name}`\n"));
    t.push_str(&format!(
        "- Recipe hash: `{}`, builder format {}\n",
        case.hash,
        crate::FORMAT
    ));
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
            // What comes with the mutation by necessity (its own, else
            // rule_cases::COMPANIONS).
            let with: String = match crate::rule_cases::RULE_MUTATIONS
                .iter()
                .find(|m| m.code == code && m.case_name() == *name)
            {
                Some(m) => m.companions(),
                None => crate::rule_cases::COMPANIONS
                    .iter()
                    .find(|(c, _)| *c == code)
                    .map_or(&[][..], |(_, w)| *w),
            }
            .iter()
            .map(|w| format!(", with `{w}`"))
            .collect();
            format!(
                "`{code}` ({severity}){with}, and nothing else; the rule is {}",
                rule_ref(&code)
            )
        }
        Some(Ok(Expect::Findings(all))) => {
            // A finding listed n times is expected n times.
            let mut counted: Vec<(&(String, String), usize)> = Vec::new();
            for f in &all {
                match counted.iter_mut().find(|(g, _)| *g == f) {
                    Some((_, n)) => *n += 1,
                    None => counted.push((f, 1)),
                }
            }
            let once = counted.iter().all(|(_, n)| *n == 1);
            let listed: Vec<String> = counted
                .iter()
                .map(|((c, s), n)| match (once, n) {
                    (true, _) => format!("`{c}` ({s})"),
                    (false, 1) => format!("`{c}` ({s}) once"),
                    (false, 2) => format!("`{c}` ({s}) twice"),
                    (false, n) => format!("`{c}` ({s}) {n} times"),
                })
                .collect();
            if once {
                format!("{}, each once, and nothing else", listed.join(", "))
            } else {
                format!("{}, and nothing else", listed.join(", "))
            }
        }
        _ => "not stated".to_string(),
    };
    t.push_str(&format!("- Expected result: {outcome}\n"));
    if let Some(v) = &r.volumes {
        let folders: Vec<String> = (1..=v.count).map(|n| format!("vol{n}/")).collect();
        t.push_str(&format!(
            "- Volumes: {} ({}); this file is on volume 1\n",
            v.count,
            folders.join(", ")
        ));
    }
    if r.supplemental.is_some() {
        t.push_str(&format!(
            "- Packages: the original version in `{ov}/`, the version file in `{vf}/` (this \
             file's package); the expected result is that of `imferno validate {vf} --with {ov}`\n",
            ov = crate::imp::ORIGINAL_DIR,
            vf = crate::imp::SUPPLEMENTAL_DIR,
        ));
    }
    t.push_str(&format!("- Rebuild: `cargo xtask build-case {name}`\n\n"));
    t.push_str(
        "This file is listed in the Packing List and the Asset Map as an asset of type \
         text/markdown.\n\n",
    );
    t.push_str("## Source and license\n\n");
    match r.case.as_deref().filter(|c| *c == name.as_str()) {
        Some(path) => t.push_str(&format!(
            "- Generated by imferno-builder from the recipe `corpus/recipes/{path}.toml`\n"
        )),
        None => t.push_str(
            "- Generated by imferno-builder from a recipe that is not part of its committed \
             test cases\n",
        ),
    }
    t.push_str(&format!("- Source: <{REPOSITORY}>\n"));
    t.push_str(&format!(
        "- {}. MIT License; see LICENSE in the repository.\n",
        copyright()
    ));
    if carries_font(r) {
        t.push_str(
            "- The font in the timed text Track File is JetBrains Mono, under the SIL Open \
             Font License 1.1, not the MIT License; see \
             crates/imferno-builder/fonts/OFL.txt in the repository.\n",
        );
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The README names the copyright holder of the LICENSE file as it is
    /// on disk now, read here without the function under test: the third
    /// line of the MIT text, `Copyright (c) <years> <holder>`.
    #[test]
    fn copyright_is_the_license_holder_without_years() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../LICENSE");
        let text = std::fs::read_to_string(path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "MIT License");
        let rest = lines[2].strip_prefix("Copyright (c) ").unwrap();
        let (years, holder) = rest.split_once(' ').unwrap();
        assert!(
            years
                .split('-')
                .all(|y| y.len() == 4 && y.chars().all(|c| c.is_ascii_digit())),
            "{years}"
        );
        assert_eq!(copyright(), format!("Copyright (c) {holder}"));
        assert!(!copyright().contains(years));
    }

    /// Another year range in LICENSE gives the same README bytes, so the
    /// same packages.
    #[test]
    fn license_years_do_not_change_the_readme() {
        let line = LICENSE
            .lines()
            .find(|l| l.starts_with("Copyright (c) "))
            .unwrap();
        let holder = line.splitn(4, ' ').nth(3).unwrap();
        for years in ["2025", "2025-2026", "2025-2031", "2030"] {
            let other = LICENSE.replace(line, &format!("Copyright (c) {years} {holder}"));
            assert_eq!(copyright_without_years(&other), copyright(), "{years}");
        }
        let r = Recipe::preset("app2e2020-base", 5)
            .unwrap()
            .normalized()
            .unwrap();
        let text = readme(&r, &r.case().unwrap());
        assert!(text.contains(&format!("{}. MIT License", copyright())));
        assert!(!text.contains(line), "{text}");
    }

    #[test]
    fn readme_says_what_the_package_is_and_where_it_comes_from() {
        let r = Recipe::preset("app2e2020-base", 5)
            .unwrap()
            .normalized()
            .unwrap();
        let case = r.case().unwrap();
        assert_eq!(case.name, "presets/app2e2020-base");
        let text = readme(&r, &case);
        let id = &case.name;
        assert!(text.starts_with(&format!("# Test package {id}\n\n")));
        assert!(text.contains(&format!("- Case: `{id}`\n")));
        assert!(text.contains(&format!(
            "- Recipe hash: `{}`, builder format {}\n",
            case.hash,
            crate::FORMAT
        )));
        assert!(text.contains(preset_description("app2e2020-base").unwrap()));
        assert!(text.contains("- Expected result: valid, no errors\n"));
        assert!(text.contains("- Core Constraints: ST 2067-2:2020\n"));
        assert!(text.contains("- Application: App #2E, ST 2067-21:2020\n"));
        assert!(text.contains(&format!("`cargo xtask build-case {id}`")));
        let footer = format!(
            "## Source and license\n\n- Generated by imferno-builder from the recipe \
             `corpus/recipes/{id}.toml`\n- Source: <{REPOSITORY}>\n- {}. MIT License; \
             see LICENSE in the repository.\n",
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
        let case = r.case().unwrap();
        assert_eq!(
            r.description,
            "The App #2E 2020 base package with one change: the Type of the CPL in the \
             Packing List is set to \"text/xml;bad\". This breaks ST 429-8:2007 §6.5 (type not \
             MIME), reported as an error."
        );
        let text = readme(&r.normalized().unwrap(), &case);
        assert!(text.contains(
            "- Expected result: `ST429-8:2007:6.5/TypeNotMime` (Error), and nothing else"
        ));
        assert!(text.contains("`corpus/recipes/mutations/st429-8-2007/type-not-mime.toml`"));
    }

    /// A warning or a notice goes against its rule; only an error breaks
    /// its clause.
    #[test]
    fn warnings_and_notices_do_not_break_the_rule() {
        for m in crate::rule_cases::RULE_MUTATIONS {
            let d = mutation_description(m);
            let breaks = d.contains(". This breaks ");
            match m.severity {
                "Error" | "Critical" => assert!(breaks, "{d}"),
                "Warning" => assert!(
                    !breaks && d.ends_with("; imferno reports it as a warning."),
                    "{d}"
                ),
                _ => assert!(
                    !breaks && d.ends_with("; imferno reports it as a notice."),
                    "{d}"
                ),
            }
        }
    }

    /// Every change is said, without the syntax of the recipe.
    #[test]
    fn descriptions_say_every_change_in_words() {
        for m in crate::rule_cases::RULE_MUTATIONS {
            // The preset it starts from is named as it is.
            let d = mutation_description(m).replace(m.base.0, "");
            for bad in [
                "see the recipe",
                "hex:",
                "replace:",
                "insert-after:",
                "insert-before:",
                "text-of:",
                "u32:",
                "rational:",
                " = false",
                " = true",
                "element number 0",
                "is changed",
                "picture2",
                "sadm Track",
                "iab Track",
                "isxd Track",
                "unplayed",
            ] {
                assert!(!d.contains(bad), "{}: {bad:?} in {d}", m.code);
            }
        }
    }

    /// The hand-written description of each preset of `PRESET_FAULTS` names
    /// the standard, edition and clause of the finding it is built for.
    #[test]
    fn preset_fault_descriptions_cite_their_clause() {
        for (name, _, fault) in crate::rule_cases::PRESET_FAULTS {
            let d = preset_description(name).unwrap();
            let Some((code, severity)) = fault else {
                assert!(!d.contains("This breaks"), "{name}: {d}");
                continue;
            };
            let (spec, edition, clause, _) = code_parts(code);
            let cited = format!("{spec}:{edition} {}", clause_ref(clause));
            assert!(d.contains(&cited), "{name}: {cited} not in {d}");
            assert_eq!(
                d.contains("This breaks"),
                matches!(*severity, "Error" | "Critical"),
                "{name}: {d}"
            );
        }
    }

    /// A recipe that is not committed (another seed) does not point at a
    /// recipe file.
    #[test]
    fn readme_of_a_recipe_not_committed_names_no_recipe_file() {
        let r = Recipe::preset("app2e2020-base", 99)
            .unwrap()
            .normalized()
            .unwrap();
        let text = readme(&r, &r.case().unwrap());
        assert!(!text.contains("corpus/recipes"), "{text}");
        assert!(
            text.contains("not part of its committed test cases"),
            "{text}"
        );
        let two = Recipe::from_toml(crate::rule_cases::TWO_EDITIONS).unwrap();
        assert!(readme(&two.normalized().unwrap(), &two.case().unwrap())
            .contains("`corpus/recipes/presets/app2e-two-editions.toml`"));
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
