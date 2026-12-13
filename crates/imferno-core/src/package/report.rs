//! Rendering a [`ValidationResult`] as text, Markdown or CSV
//! ([`format_validation_result`]), and the JSON form the bindings hand
//! back ([`format_json_report`]).

use crate::cpl::{EssenceDescriptor, SequenceAccess};
use crate::diagnostics::{Severity, ValidationReport};

use super::ValidationResult;

/// Extract the language from an `EssenceDescriptor` by checking audio, timed-text, and IAB sub-descriptors.
fn language_from_descriptor(ed: &EssenceDescriptor) -> Option<String> {
    // Audio: WAVEPCMDescriptor → soundfield_group_label_sub_descriptor → rfc5646_spoken_language
    if let Some(wave) = &ed.wave_pcm_descriptor {
        if let Some(subs) = &wave.sub_descriptors {
            if let Some(sf) = &subs.soundfield_group_label_sub_descriptor {
                if let Some(lang) = &sf.rfc5646_spoken_language {
                    let s = lang.as_str();
                    if !s.is_empty() {
                        return Some(s.to_string());
                    }
                }
            }
        }
    }
    // IAB: IABEssenceDescriptor → iab_soundfield_label_sub_descriptor → rfc5646_spoken_language
    if let Some(iab) = &ed.iab_essence_descriptor {
        if let Some(subs) = &iab.sub_descriptors {
            if let Some(sf) = &subs.iab_soundfield_label_sub_descriptor {
                if let Some(lang) = &sf.rfc5646_spoken_language {
                    let s = lang.as_str();
                    if !s.is_empty() {
                        return Some(s.to_string());
                    }
                }
            }
        }
    }
    // Timed text: DCTimedTextDescriptor → rfc5646_language_tag_list
    if let Some(tt) = &ed.dc_timed_text_descriptor {
        let langs: Vec<&str> = tt
            .rfc5646_language_tag_list
            .iter()
            .map(|lt| lt.as_str())
            .filter(|s| !s.is_empty())
            .collect();
        if !langs.is_empty() {
            return Some(langs.join(","));
        }
    }
    None
}

// ── ANSI colour helpers ──────────────────────────────────────────────────────

fn ansi(code: &str, text: &str, enabled: bool) -> String {
    if enabled {
        format!("\x1b[{}m{}\x1b[0m", code, text)
    } else {
        text.to_string()
    }
}

fn c_red(s: &str, on: bool) -> String {
    ansi("31", s, on)
}
fn c_yellow(s: &str, on: bool) -> String {
    ansi("33", s, on)
}
fn c_cyan(s: &str, on: bool) -> String {
    ansi("36", s, on)
}
fn c_green(s: &str, on: bool) -> String {
    ansi("32", s, on)
}
fn c_bold(s: &str, on: bool) -> String {
    ansi("1", s, on)
}
fn c_dim(s: &str, on: bool) -> String {
    ansi("2", s, on)
}

// ── format_validation_result ────────────────────────────────────────────────

/// Output format for `format_validation_result`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFormat {
    /// Human-readable plain text (with optional ANSI color).
    Text,
    /// Markdown — headers, tables, code blocks. Embeddable in PRs, Slack, Notion.
    Markdown,
    /// CSV — one row per validation issue. Importable into Excel, dashboards.
    Csv,
}

/// Format options for `format_validation_result`.
#[derive(Debug, Clone)]
pub struct FormatOptions {
    pub format: ReportFormat,
    pub color: bool,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            format: ReportFormat::Text,
            color: false,
        }
    }
}

/// Format the JSON form of a [`ValidationResult`] (what the JS bindings'
/// `validate*` functions return) as plain text.
///
/// Used by the bindings' `formatReport`.
pub fn format_json_report(mut value: serde_json::Value) -> Result<String, String> {
    integralize_numbers(&mut value);
    let result =
        ValidationResult::from_json(value).map_err(|e| format!("Invalid ValidationResult: {e}"))?;
    Ok(format_validation_result(&result, &FormatOptions::default()))
}

/// JS has only doubles: a value that left Rust as a `u64` (e.g. an asset
/// size) can come back from a JS binding as `10517511198.0`, which serde
/// refuses for integer fields. Turn integral floats back into integers.
fn integralize_numbers(value: &mut serde_json::Value) {
    use serde_json::Value;
    match value {
        Value::Number(n) if !n.is_i64() && !n.is_u64() => {
            if let Some(f) = n.as_f64() {
                if f.fract() == 0.0 && f >= 0.0 && f <= u64::MAX as f64 {
                    *value = Value::from(f as u64);
                } else if f.fract() == 0.0 && f < 0.0 && f >= i64::MIN as f64 {
                    *value = Value::from(f as i64);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(integralize_numbers),
        Value::Object(map) => map.values_mut().for_each(integralize_numbers),
        _ => {}
    }
}

/// Format a `ValidationResult` (full package + validation) as text, markdown, or CSV.
///
/// This is the recommended formatting function — it reads directly from the
/// `Imferno` struct and `ValidationReport`.
pub fn format_validation_result(result: &ValidationResult, opts: &FormatOptions) -> String {
    match opts.format {
        ReportFormat::Text => format_text(result, opts.color),
        ReportFormat::Markdown => format_markdown(result),
        ReportFormat::Csv => format_csv(result),
    }
}

fn format_text(result: &ValidationResult, color: bool) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let pkg = &result.package;
    let v = &result.validation;

    // Package structure; a document validated on its own is named instead.
    if let Some(doc) = &result.document {
        let _ = writeln!(
            out,
            "  {}  {} {} (validated on its own)",
            c_green("ok", color),
            doc.kind.title(),
            doc.name
        );
        if let Some(tt) = &result.timed_text {
            for line in timed_text_header(tt) {
                let _ = writeln!(out, "      {}", c_dim(&line, color));
            }
        }
    } else {
        let _ = writeln!(
            out,
            "  {}  ASSETMAP.xml — {} assets",
            c_green("ok", color),
            pkg.asset_map.asset_list.assets.len()
        );
        let _ = writeln!(
            out,
            "  {}  {} CPL(s), {} PKL(s)",
            c_green("ok", color),
            pkg.composition_playlists.len(),
            pkg.packing_lists.len()
        );
    }
    if result.document.is_none() && !pkg.sidecar_composition_maps.is_empty() {
        let _ = writeln!(
            out,
            "  {}  {} SCM(s)",
            c_green("ok", color),
            pkg.sidecar_composition_maps.len()
        );
    }

    // CPL timeline
    for (uuid, cpl) in &pkg.composition_playlists {
        let title = &cpl.content_title;
        let _ = writeln!(
            out,
            "\n{}",
            c_bold(
                &format!("CPL [{}] {}", &uuid.to_string()[..8], title),
                color
            )
        );

        for seg in &cpl.segment_list.segments {
            for seq in seg.sequence_list.all_sequences_typed() {
                let (s, type_name) = seq;
                let resource_count = s.resource_list().resources.len();
                let lang = language_from_descriptor_lookup(s, cpl);
                let label = match lang {
                    Some(l) => format!("{} ({})", type_name, l),
                    None => type_name.to_string(),
                };

                // Per-track media info from essence descriptor
                let media_detail = descriptor_lookup(s, cpl).and_then(|ed| {
                    if let Some(vi) = video_info_from_descriptor(ed) {
                        Some(format!(
                            "{} {} {} {} {}",
                            vi.resolution, vi.frame_rate, vi.codec, vi.bit_depth, vi.dynamic_range
                        ))
                    } else if ed.iab_essence_descriptor.is_some() {
                        Some("IAB (Dolby Atmos)".into())
                    } else if let Some(ai) = audio_info_from_descriptor(ed) {
                        Some(format!("{} {} {}", ai.format, ai.sample_rate, ai.bit_depth))
                    } else {
                        None
                    }
                });

                let resources_str = s
                    .resource_list()
                    .resources
                    .iter()
                    .filter_map(|r| {
                        r.track_file_id
                            .as_ref()
                            .map(|id| id.to_string()[..8].to_string())
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let resources_display = if resources_str.is_empty() {
                    format!("{} resource(s)", resource_count)
                } else {
                    resources_str
                };

                let detail_str = match media_detail {
                    Some(d) => format!(
                        " — {} — {}",
                        c_dim(&d, color),
                        c_dim(&resources_display, color)
                    ),
                    None => format!(" — {}", c_dim(&resources_display, color)),
                };
                let _ = writeln!(
                    out,
                    "  {}  {}{}",
                    c_cyan("track", color),
                    c_bold(&label, color),
                    detail_str,
                );
            }
        }
    }

    // Validation findings
    format_issues_text(&mut out, v, color);
    format_summary_text(&mut out, v, color);

    out
}

/// The lines that say what a timed text document on its own was checked
/// against, and what it holds.
fn timed_text_header(tt: &crate::mxf::ttml_standalone::TimedTextInfo) -> Vec<String> {
    use crate::mxf::ttml_standalone::Determined;
    let from = |d: Determined, detail: &str| match d {
        Determined::Option => "given".to_string(),
        Determined::Document => format!("from the document: {detail}"),
        Determined::Unknown => format!("not determined: {detail}"),
    };
    let mut lines = vec![
        format!(
            "IMSC {} ({})",
            tt.imsc.as_deref().unwrap_or("version unknown"),
            from(tt.imsc_from, &tt.imsc_detail)
        ),
        format!(
            "{} ({})",
            match tt.profile.as_deref() {
                Some("text") => "Text Profile",
                Some("image") => "Image Profile",
                _ => "profile unknown",
            },
            from(tt.profile_from, &tt.profile_detail)
        ),
    ];
    if let Some(s) = &tt.summary {
        let isds = if s.timeline_not_evaluated.is_some() {
            "timeline not worked out".to_string()
        } else {
            format!("{} intermediate synchronic document(s)", s.isds_total)
        };
        lines.push(format!("{} region(s), {isds}", s.regions_total));
    }
    if tt.images_referenced > 0 {
        lines.push(match tt.images_read {
            Some(n) => format!("{} image(s) referenced, {n} read", tt.images_referenced),
            None => format!("{} image(s) referenced, not checked", tt.images_referenced),
        });
    }
    lines
}

fn format_markdown(result: &ValidationResult) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let pkg = &result.package;
    let v = &result.validation;

    if let Some(doc) = &result.document {
        let _ = writeln!(out, "# IMF Document Validation Report\n");
        let _ = writeln!(
            out,
            "**{}:** `{}` (validated on its own)\n",
            doc.kind.title(),
            doc.name.replace('`', "'")
        );
        if let Some(tt) = &result.timed_text {
            for line in timed_text_header(tt) {
                let _ = writeln!(out, "- {line}");
            }
            let _ = writeln!(out);
        }
    } else {
        let _ = writeln!(out, "# IMF Package Validation Report\n");
        let _ = writeln!(
            out,
            "**AssetMap:** {} | **CPLs:** {} | **PKLs:** {}\n",
            pkg.asset_map.id,
            pkg.composition_playlists.len(),
            pkg.packing_lists.len()
        );
    }

    // CPLs
    for (uuid, cpl) in &pkg.composition_playlists {
        let _ = writeln!(
            out,
            "## CPL: {} (`{}`)\n",
            cpl.content_title,
            &uuid.to_string()[..8]
        );

        let _ = writeln!(out, "| Track | Language | Resources |");
        let _ = writeln!(out, "|-------|----------|-----------|");
        for seg in &cpl.segment_list.segments {
            for (s, type_name) in seg.sequence_list.all_sequences_typed() {
                let lang =
                    language_from_descriptor_lookup(s, cpl).unwrap_or_else(|| "—".to_string());
                let _ = writeln!(
                    out,
                    "| {} | {} | {} |",
                    type_name,
                    lang,
                    s.resource_list().resources.len()
                );
            }
        }
        let _ = writeln!(out);
    }

    // Validation findings: the message first, then what to do, then the
    // technical detail and the code.
    let all_issues = collect_all_issues(v);
    if !all_issues.is_empty() {
        let _ = writeln!(out, "## Findings\n");
        for issue in &all_issues {
            let sev = match issue.severity {
                Severity::Critical => "🔴 **Critical**",
                Severity::Error => "🔴 **Error**",
                Severity::Warning => "🟡 **Warning**",
                Severity::Info => "🔵 **Info**",
            };
            let _ = writeln!(out, "- {} {}", sev, escape_html(&issue.message));
            if let Some(ref s) = issue.suggestion {
                let _ = writeln!(out, "  - {}", escape_html(s));
            }
            if let Some(at) = issue.location.where_text() {
                let _ = writeln!(out, "  - Where: `{}`", at.replace('`', "'"));
            }
            let location = issue_location(issue);
            let mut tech = format!("`{}`", issue.code);
            if !location.is_empty() {
                tech.push_str(&format!(" {}", escape_html(&location)));
            }
            if let Some(ref d) = issue.detail {
                tech.push_str(&format!(" — {}", escape_html(d)));
            }
            let _ = writeln!(out, "  - <sub>{}</sub>", tech);
        }
        let _ = writeln!(out);
    }

    // Summary
    let summary = findings_summary(v);
    let total_errors = v.critical.len() + v.errors.len();
    if total_errors > 0 {
        let _ = writeln!(out, "**Result: FAILED** — {summary}");
    } else if !v.is_fully_validated {
        let _ = writeln!(out, "**Result: VALID, not fully validated** — {summary}");
    } else {
        let _ = writeln!(out, "**Result: VALID** — {summary}");
    }

    out
}

/// `text` with `&`, `<` and `>` as HTML entities, so an XML fragment such
/// as `<PackingList>true</PackingList>` shows as text in Markdown.
fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn format_csv(result: &ValidationResult) -> String {
    use std::fmt::Write;
    let mut out = String::new();

    // Header
    let _ = writeln!(out, "severity,code,message,cpl_id,suggestion,detail");

    // One row per issue
    for issue in collect_all_issues(&result.validation) {
        let cpl_id = issue
            .location
            .cpl_id
            .as_ref()
            .map(|u| u.to_string())
            .unwrap_or_default();
        let suggestion = issue.suggestion.as_deref().unwrap_or("");
        let detail = issue.detail.as_deref().unwrap_or("");
        let _ = writeln!(
            out,
            "{},{},\"{}\",{},\"{}\",\"{}\"",
            match issue.severity {
                Severity::Critical => "critical",
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Info => "info",
            },
            issue.code,
            issue.message.replace('"', "\"\""),
            cpl_id,
            suggestion.replace('"', "\"\""),
            detail.replace('"', "\"\""),
        );
    }

    out
}

// ── Shared helpers for new formatter ────────────────────────────────────────

/// Every finding, ordered error → warning → info (critical first).
fn collect_all_issues(v: &ValidationReport) -> Vec<&crate::diagnostics::ValidationIssue> {
    v.critical
        .iter()
        .chain(v.errors.iter())
        .chain(v.warnings.iter())
        .chain(v.info.iter())
        .collect()
}

/// Count of findings per severity, in words: `5 findings: 1 error, 1
/// warning, 3 info` (`no findings` when there are none). Critical findings
/// are counted as errors.
pub fn findings_summary(v: &ValidationReport) -> String {
    let errors = v.critical.len() + v.errors.len();
    let warnings = v.warnings.len();
    let info = v.info.len();
    let total = errors + warnings + info;
    if total == 0 {
        return "no findings".to_string();
    }
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let parts: Vec<String> = [
        (errors, plural(errors, "error", "errors")),
        (warnings, plural(warnings, "warning", "warnings")),
        (info, format!("{info} info")),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(_, s)| s)
    .collect();
    format!(
        "{}: {}",
        plural(total, "finding", "findings"),
        parts.join(", ")
    )
}

/// Where a finding is, in brackets (`[CPL:1a2b3c4d file title]`, `[file]`),
/// or empty. When the finding has a "where" line (see
/// [`crate::diagnostics::Location::where_text`]) only the CPL title, which
/// that line does not show.
fn issue_location(issue: &crate::diagnostics::ValidationIssue) -> String {
    if issue.location.where_text().is_some() {
        return match (&issue.location.cpl_id, &issue.location.cpl_title) {
            (Some(_), Some(title)) => format!("[CPL {title}]"),
            _ => String::new(),
        };
    }
    if let Some(ref c) = issue.location.cpl_id {
        let s = c.to_string();
        let short_id = &s[..s.len().min(8)];
        match (&issue.location.cpl_filename, &issue.location.cpl_title) {
            (Some(fname), Some(title)) => format!("[CPL:{} {} {}]", short_id, fname, title),
            (Some(fname), None) => format!("[CPL:{} {}]", short_id, fname),
            (None, Some(title)) => format!("[CPL:{} {}]", short_id, title),
            (None, None) => format!("[CPL:{}]", short_id),
        }
    } else if let Some(ref f) = issue.location.file {
        let fname = f.file_name().and_then(|n| n.to_str()).unwrap_or("?");
        format!("[{}]", fname)
    } else {
        String::new()
    }
}

/// Findings as text: severity and the message first, then what to do,
/// then the technical detail and the code, dimmed.
fn format_issues_text(out: &mut String, v: &ValidationReport, color: bool) {
    use std::fmt::Write;
    let all_issues = collect_all_issues(v);
    if all_issues.is_empty() {
        return;
    }

    let _ = writeln!(out, "\n{}", c_bold("Findings:", color));
    for issue in &all_issues {
        let (label, colorize): (&str, fn(&str, bool) -> String) = match issue.severity {
            Severity::Critical => ("error", c_red),
            Severity::Error => ("error", c_red),
            Severity::Warning => ("warning", c_yellow),
            Severity::Info => ("info", c_cyan),
        };
        let _ = writeln!(
            out,
            "  {} {}",
            colorize(&format!("{:<7}", label), color),
            c_bold(&issue.message, color),
        );
        if let Some(ref s) = issue.suggestion {
            let _ = writeln!(out, "          {} {}", c_dim("→", color), s);
        }
        if let Some(at) = issue.location.where_text() {
            let _ = writeln!(out, "          {} {}", c_dim("at", color), at);
        }
        if let Some(ref d) = issue.detail {
            let _ = writeln!(out, "          {}", c_dim(d, color));
        }
        let location = issue_location(issue);
        let code_line = if location.is_empty() {
            issue.code.clone()
        } else {
            format!("{} {}", issue.code, location)
        };
        let _ = writeln!(out, "          {}", c_dim(&code_line, color));
    }
}

fn format_summary_text(out: &mut String, v: &ValidationReport, color: bool) {
    use std::fmt::Write;
    let summary = findings_summary(v);
    let total_errors = v.critical.len() + v.errors.len();
    if total_errors > 0 {
        let _ = writeln!(
            out,
            "\n{} {}",
            c_red("failed", color),
            c_bold(&summary, color)
        );
    } else if !v.is_fully_validated {
        // Clean for what was checked, but part of the package was not.
        let _ = writeln!(
            out,
            "\n{}",
            c_yellow(&format!("valid, not fully validated  {summary}"), color)
        );
    } else if !v.warnings.is_empty() {
        let _ = writeln!(out, "\n{}", c_yellow(&format!("valid  {summary}"), color));
    } else {
        let _ = writeln!(out, "\n{}", c_green(&format!("valid  {summary}"), color));
    }
}

// ── Media info helpers ──────────────────────────────────────────────────────

struct VideoInfo {
    resolution: String,
    frame_rate: String,
    codec: String,
    dynamic_range: String,
    bit_depth: String,
}

struct AudioInfo {
    format: String,
    sample_rate: String,
    bit_depth: String,
}

fn video_info_from_descriptor(ed: &EssenceDescriptor) -> Option<VideoInfo> {
    // Try CDCI first (most common for YCbCr), then RGBA
    let (width, height, sample_rate, tc, codec, bit_depth, sub_descs) =
        if let Some(ref d) = ed.cdci_descriptor {
            (
                d.stored_width,
                d.stored_height,
                d.sample_rate.as_ref(),
                d.transfer_characteristic.as_ref(),
                d.picture_compression.as_ref(),
                d.component_depth,
                d.sub_descriptors.as_ref(),
            )
        } else {
            let d = ed.rgba_descriptor.as_ref()?;
            (
                d.stored_width,
                d.stored_height,
                d.sample_rate.as_ref(),
                d.transfer_characteristic.as_ref(),
                d.picture_compression.as_ref(),
                None,
                d.sub_descriptors.as_ref(),
            )
        };

    let resolution = match (width, height) {
        (Some(w), Some(h)) => format!("{}x{}", w, h),
        _ => "?".into(),
    };

    let frame_rate = match sample_rate {
        Some(r) => {
            let fps = r.numerator as f64 / r.denominator as f64;
            if r.denominator == 1 {
                format!("{}fps", r.numerator)
            } else {
                format!("{:.2}fps", fps)
            }
        }
        None => "?".into(),
    };

    use crate::cpl::types::TransferCharacteristic;
    let has_dolby_vision = sub_descs
        .map(|s| s.phdr_metadata_track_sub_descriptor.is_some())
        .unwrap_or(false);
    let dynamic_range = if has_dolby_vision {
        "Dolby Vision".into()
    } else {
        match tc {
            Some(TransferCharacteristic::PqSt2084) => "HDR10 (PQ)".into(),
            Some(TransferCharacteristic::Hlg) => "HLG".into(),
            Some(TransferCharacteristic::Bt709) => "SDR".into(),
            Some(TransferCharacteristic::Bt2020) => "SDR (BT.2020)".into(),
            Some(TransferCharacteristic::Linear) => "Linear".into(),
            Some(TransferCharacteristic::Smpte240M) => "SDR (240M)".into(),
            Some(TransferCharacteristic::XvYcc709) => "SDR (xvYCC)".into(),
            Some(TransferCharacteristic::Unknown(s)) => format!("Unknown ({})", s),
            None => "?".into(),
        }
    };

    use crate::cpl::types::VideoCodec;
    let codec = match codec {
        Some(VideoCodec::Jpeg2000) => "JPEG 2000".into(),
        Some(VideoCodec::Jpeg2000Imf2k) => "JPEG 2000 (2K)".into(),
        Some(VideoCodec::Jpeg2000Imf4k) => "JPEG 2000 (4K)".into(),
        Some(VideoCodec::Jpeg2000Imf8k) => "JPEG 2000 (8K)".into(),
        Some(VideoCodec::Jpeg2000Broadcast) => "JPEG 2000 (BCP)".into(),
        Some(VideoCodec::Jpeg2000Ht | VideoCodec::Jpeg2000HtNode) => "JPEG 2000 HT".into(),
        Some(VideoCodec::Vc5) => "VC-5".into(),
        Some(VideoCodec::Mpeg2) => "MPEG-2".into(),
        Some(VideoCodec::H264) => "H.264".into(),
        Some(VideoCodec::H265) => "H.265".into(),
        Some(VideoCodec::ProRes) => "ProRes".into(),
        Some(VideoCodec::Av1) => "AV1".into(),
        Some(VideoCodec::Aces) => "ACES".into(),
        Some(VideoCodec::Unknown(s)) => format!("Unknown ({})", s),
        None => "?".into(),
    };

    let bit_depth = match bit_depth {
        Some(d) => format!("{}-bit", d),
        None => "?".into(),
    };

    Some(VideoInfo {
        resolution,
        frame_rate,
        codec,
        dynamic_range,
        bit_depth,
    })
}

fn audio_info_from_descriptor(ed: &EssenceDescriptor) -> Option<AudioInfo> {
    if let Some(ref _iab) = ed.iab_essence_descriptor {
        return Some(AudioInfo {
            format: "IAB (Dolby Atmos)".into(),
            sample_rate: "—".into(),
            bit_depth: "—".into(),
        });
    }

    let d = ed.wave_pcm_descriptor.as_ref()?;
    let channel_count = d.channel_count.unwrap_or(0);

    use crate::cpl::types::McaTagSymbol;
    let mca = d
        .sub_descriptors
        .as_ref()
        .and_then(|s| s.soundfield_group_label_sub_descriptor.as_ref())
        .and_then(|s| s.mca_tag_symbol.as_ref());

    let format = match mca {
        Some(McaTagSymbol::Sg51) => "5.1 Surround".into(),
        Some(McaTagSymbol::Sg71) => "7.1 Surround".into(),
        Some(McaTagSymbol::Sg71Ds) => "7.1 Dolby Surround".into(),
        Some(McaTagSymbol::SgSt) => "Stereo".into(),
        Some(McaTagSymbol::SgMono) => "Mono".into(),
        Some(McaTagSymbol::Iab) => "IAB (Dolby Atmos)".into(),
        Some(McaTagSymbol::Other(s)) => s.clone(),
        _ => match channel_count {
            1 => "Mono".into(),
            2 => "Stereo".into(),
            6 => "5.1".into(),
            8 => "7.1".into(),
            n => format!("{}ch", n),
        },
    };

    let sample_rate = match d.audio_sample_rate.as_ref().or(d.sample_rate.as_ref()) {
        Some(r) => {
            let hz = r.numerator as f64 / r.denominator as f64;
            if hz >= 1000.0 {
                format!("{:.1}kHz", hz / 1000.0)
            } else {
                format!("{}Hz", hz as u32)
            }
        }
        None => "?".into(),
    };

    let bit_depth = match d.quantization_bits {
        Some(b) => format!("{}-bit", b),
        None => "?".into(),
    };

    Some(AudioInfo {
        format,
        sample_rate,
        bit_depth,
    })
}

/// Look up the essence descriptor for a sequence from the CPL.
fn descriptor_lookup<'a>(
    seq: &dyn SequenceAccess,
    cpl: &'a crate::cpl::CompositionPlaylist,
) -> Option<&'a EssenceDescriptor> {
    let se = seq
        .resource_list()
        .resources
        .first()?
        .source_encoding
        .as_ref()?;
    let edl = cpl.essence_descriptor_list.as_ref()?;
    edl.essence_descriptors.iter().find(|e| &e.id == se)
}

/// Look up language for a sequence from the CPL's essence descriptor list.
fn language_from_descriptor_lookup(
    seq: &dyn SequenceAccess,
    cpl: &crate::cpl::CompositionPlaylist,
) -> Option<String> {
    let se = seq
        .resource_list()
        .resources
        .first()?
        .source_encoding
        .as_ref()?;
    let edl = cpl.essence_descriptor_list.as_ref()?;
    let ed = edl.essence_descriptors.iter().find(|e| &e.id == se)?;
    language_from_descriptor(ed)
}
