//! IMF CLI — Command-line tool for validating IMF packages.

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use imferno_core::package::{
    format_validation_result, validate, FormatOptions, Imferno, ReportFormat, RulesConfig,
    ValidationOptions, ValidationResult,
};
use imferno_core::validation::{AppSpecTarget, CoreSpecTarget, CplSpecTarget, IabSpecTarget};
use imferno_core::{ValidationIssue, ValidationProfile, ValidationReport};
use std::io::IsTerminal;
use std::path::PathBuf;

/// Read an IMF package's XML manifest files from a URI.
///
/// Accepts `file://` URIs, bare filesystem paths, and (when built with the
/// `aws-s3` feature) `s3://bucket/prefix/` URIs.
///
/// This function is async because S3 dispatch goes through the legacy
/// `read_s3` async wrapper (which itself uses `spawn_blocking` to host the
/// sync `S3Storage` trait safely under an outer tokio runtime).
async fn read_input(input: &str) -> Result<std::collections::HashMap<String, String>> {
    use imferno_core::package::read_xml_files;
    use imferno_core::storage::{fs::FsStorage, Scheme, StorageUri};

    let uri = StorageUri::parse(input).context("parsing input URI")?;
    match uri.scheme {
        Scheme::File => {
            let storage = FsStorage::new();
            Ok(read_xml_files(&uri, &storage)?)
        }
        Scheme::S3 => {
            #[cfg(feature = "aws-s3")]
            {
                let bucket = uri
                    .bucket
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("s3 URI missing bucket"))?;
                let cfg = aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await;
                let client = aws_sdk_s3::Client::new(&cfg);
                Ok(imferno_core::package::read_s3(&client, bucket, &uri.path).await?)
            }
            #[cfg(not(feature = "aws-s3"))]
            {
                let _ = uri;
                anyhow::bail!("s3:// input requires building imferno with --features aws-s3");
            }
        }
    }
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.1}GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.0}MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.0}KB", bytes as f64 / 1024.0)
    } else {
        format!("{}B", bytes)
    }
}

fn use_color() -> bool {
    std::io::stdout().is_terminal()
        && std::env::var("NO_COLOR").is_err()
        && std::env::var("TERM").map_or(true, |t| t != "dumb")
}

#[derive(Parser)]
#[command(name = "imferno")]
#[command(about = "SMPTE ST 2067 IMF validator", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Validate an IMF package structure
    Validate {
        /// Path to the IMF package directory
        #[arg(value_name = "PATH")]
        path: PathBuf,

        /// Skip SHA-1/SHA-256 hash verification of assets against PKL
        #[arg(long)]
        skip_hashes: bool,

        /// Number of files to hash in parallel (default: 8)
        #[arg(long, default_value = "8")]
        hash_concurrency: usize,

        /// Output format (summary = human-readable, json = full report)
        #[arg(short, long, value_enum, default_value = "summary")]
        format: OutputFormat,

        /// Core constraints (ST 2067-2) edition selection. A pinned edition
        /// also pins the editions it cites (ST 2067-3, ST 2067-201 for IAB,
        /// ST 377-1/377-4 for MXF), over the documents' namespaces, unless
        /// --cpl-spec / --iab-spec pin those separately
        #[arg(long, value_enum, default_value = "auto")]
        core_spec: CoreSpecVersion,

        /// Composition Playlist (ST 2067-3) edition selection; wins over the
        /// edition --core-spec implies. ST 2067-3:2016 and :2020 share one
        /// namespace; `auto` applies the newest unless the CPL uses something
        /// only one edition defines, and reports the choice
        #[arg(long, value_enum, default_value = "auto")]
        cpl_spec: CoreSpecVersion,

        /// IAB plug-in (ST 2067-201) edition selection; wins over the edition
        /// --core-spec implies. Every edition shares one namespace; `auto`
        /// applies the newest and reports the choice
        #[arg(long, value_enum, default_value = "auto")]
        iab_spec: IabSpecVersion,

        /// Application profile selection (App2E + ST 2067-201 IAB plug-ins)
        #[arg(long, value_enum, default_value = "auto")]
        app2e_spec: App2eSpecVersion,

        /// Skip file existence/size checks and MXF header validation.
        /// Only validates XML documents (ASSETMAP, PKL, CPL, VOLINDEX).
        #[arg(long)]
        skip_disk_checks: bool,

        /// Always exit with code 0, even when validation errors are found
        #[arg(long)]
        exit_zero: bool,

        /// Path to a JSON rules config file with ESLint-style severity overrides.
        #[arg(long, value_name = "PATH")]
        rules_config: Option<PathBuf>,

        /// Inline rule severity override (repeatable).
        /// Format: RULE=SEVERITY where SEVERITY is off|info|warn|error|critical.
        /// Example: --rule SegmentDuration=off --rule FileNotFound=critical
        #[arg(long = "rule", value_name = "RULE=SEVERITY")]
        rules: Vec<String>,
    },

    /// Show detailed CPL information
    Cpl {
        /// Path to the IMF package directory or a single CPL XML file
        #[arg(value_name = "PATH")]
        path: PathBuf,

        /// CPL UUID (optional, shows first CPL if not specified). Ignored when PATH is a single CPL file.
        #[arg(short, long)]
        uuid: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum OutputFormat {
    /// Human-readable summary with optional color
    Summary,
    /// Markdown — tables and headers, embeddable in PRs
    Markdown,
    /// CSV — one row per issue, importable into Excel
    Csv,
    /// Full JSON (ValidationResult with package + validation)
    Json,
    /// SARIF 2.1.0 log of the findings (rule ids, editions as taxonomies)
    Sarif,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum CoreSpecVersion {
    Auto,
    V2013,
    V2016,
    V2020,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum IabSpecVersion {
    Auto,
    V2019,
    V2021,
    V2026,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum App2eSpecVersion {
    Auto,
    None,
    V2014,
    V2016,
    V2020,
    V2023,
    V2026,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Validate {
            path,
            skip_hashes,
            hash_concurrency,
            format,
            core_spec,
            cpl_spec,
            iab_spec,
            app2e_spec,
            skip_disk_checks,
            exit_zero,
            rules_config,
            rules,
        } => {
            cmd_validate(
                &path,
                !skip_hashes,
                hash_concurrency,
                format,
                core_spec,
                cpl_spec,
                iab_spec,
                app2e_spec,
                skip_disk_checks,
                exit_zero,
                rules_config.as_deref(),
                &rules,
            )
            .await
        }
        Commands::Cpl { path, uuid } => cmd_cpl(&path, uuid).await,
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn parse_rule_severity(s: &str) -> Result<imferno_core::diagnostics::rules::RuleSeverity> {
    use imferno_core::diagnostics::rules::RuleSeverity;
    match s {
        "off" => Ok(RuleSeverity::Off),
        "info" => Ok(RuleSeverity::Info),
        "warn" => Ok(RuleSeverity::Warn),
        "error" => Ok(RuleSeverity::Error),
        "critical" => Ok(RuleSeverity::Critical),
        _ => Err(anyhow::anyhow!(
            "Invalid severity '{}', expected: off|info|warn|error|critical",
            s
        )),
    }
}

/// Why a rules-config key was flagged by `RulesConfig::validate`.
fn describe_rule_warning(
    reason: &imferno_core::diagnostics::rules::RuleValidationReason,
) -> String {
    use imferno_core::diagnostics::rules::RuleValidationReason as R;
    match reason {
        R::UnknownSource { variant } => format!(
            "names unknown source `{variant}` (use XsdLayer, ProseRule or EngineInternal); ignored"
        ),
        R::MatchesNothing => "matches no rule, edition or spec; ignored".to_string(),
        R::UnsupportedPattern { hint } => format!("is not supported ({hint}); ignored"),
    }
}

fn parse_rules(path: Option<&std::path::Path>, inline: &[String]) -> Result<RulesConfig> {
    let mut rules: RulesConfig = match path {
        Some(p) => {
            let json = std::fs::read_to_string(p)
                .with_context(|| format!("Cannot read rules config: {}", p.display()))?;
            serde_json::from_str(&json)
                .with_context(|| format!("Invalid rules config JSON: {}", p.display()))?
        }
        None => Default::default(),
    };

    for entry in inline {
        let (key, sev_str) = entry.split_once('=').ok_or_else(|| {
            anyhow::anyhow!("Invalid --rule format '{}', expected RULE=SEVERITY", entry)
        })?;
        let severity = parse_rule_severity(sev_str)?;
        rules.set_raw(key.to_string(), severity);
    }

    Ok(rules)
}

fn make_options(
    core_spec: CoreSpecVersion,
    cpl_spec: CoreSpecVersion,
    iab_spec: IabSpecVersion,
    app2e_spec: App2eSpecVersion,
    skip_disk_checks: bool,
    rules: RulesConfig,
) -> ValidationOptions {
    let core_spec_target = match core_spec {
        CoreSpecVersion::Auto => None,
        CoreSpecVersion::V2013 => Some(CoreSpecTarget::St2067_2_2013),
        CoreSpecVersion::V2016 => Some(CoreSpecTarget::St2067_2_2016),
        CoreSpecVersion::V2020 => Some(CoreSpecTarget::St2067_2_2020),
    };

    let cpl_spec_target = match cpl_spec {
        CoreSpecVersion::Auto => None,
        CoreSpecVersion::V2013 => Some(CplSpecTarget::St2067_3_2013),
        CoreSpecVersion::V2016 => Some(CplSpecTarget::St2067_3_2016),
        CoreSpecVersion::V2020 => Some(CplSpecTarget::St2067_3_2020),
    };

    let iab_spec_target = match iab_spec {
        IabSpecVersion::Auto => None,
        IabSpecVersion::V2019 => Some(IabSpecTarget::St2067_201_2019),
        IabSpecVersion::V2021 => Some(IabSpecTarget::St2067_201_2021),
        IabSpecVersion::V2026 => Some(IabSpecTarget::St2067_201_2026),
    };

    let app_spec_targets = match app2e_spec {
        App2eSpecVersion::Auto => None,
        App2eSpecVersion::None => Some(vec![]),
        App2eSpecVersion::V2014 => Some(vec![AppSpecTarget::St2067_21_2014]),
        App2eSpecVersion::V2016 => Some(vec![AppSpecTarget::St2067_21_2016]),
        App2eSpecVersion::V2020 => Some(vec![AppSpecTarget::St2067_21_2020]),
        App2eSpecVersion::V2023 => Some(vec![AppSpecTarget::St2067_21_2023]),
        App2eSpecVersion::V2026 => Some(vec![AppSpecTarget::St2067_21_2026]),
    };

    ValidationOptions {
        rules,
        core_spec: core_spec_target,
        cpl_spec: cpl_spec_target,
        iab_spec: iab_spec_target,
        app_specs: app_spec_targets,
        skip_disk_checks,
        ..Default::default()
    }
}

// ── Commands ─────────────────────────────────────────────────────────────────

#[allow(clippy::too_many_arguments)]
async fn cmd_validate(
    path: &std::path::Path,
    verify_hashes: bool,
    hash_concurrency: usize,
    format: OutputFormat,
    core_spec: CoreSpecVersion,
    cpl_spec: CoreSpecVersion,
    iab_spec: IabSpecVersion,
    app2e_spec: App2eSpecVersion,
    skip_disk_checks: bool,
    exit_zero: bool,
    rules_config_path: Option<&std::path::Path>,
    inline_rules: &[String],
) -> Result<()> {
    anyhow::ensure!(
        hash_concurrency >= 1,
        "--hash-concurrency must be at least 1"
    );
    let rules = parse_rules(rules_config_path, inline_rules)?;
    for w in rules.validate() {
        eprintln!(
            "warning: rules key `{}` {}",
            w.key,
            describe_rule_warning(&w.reason)
        );
    }
    let options = make_options(
        core_spec,
        cpl_spec,
        iab_spec,
        app2e_spec,
        skip_disk_checks,
        rules,
    );
    let color = use_color() && !matches!(format, OutputFormat::Json | OutputFormat::Sarif);

    // Read files
    let files = match read_input(&path.to_string_lossy()).await {
        Ok(f) => f,
        Err(e) => {
            if matches!(format, OutputFormat::Json | OutputFormat::Sarif) {
                let mut validation = ValidationReport::new(ValidationProfile::SMPTE);
                validation.add(
                    ValidationIssue::from_rule(
                        &imferno_core::catalogue::imferno::ParseError,
                        imferno_core::catalogue::imferno::ImfernoEdition::Current,
                        format!("Failed to load IMF package: {}", e),
                    )
                    .with_suggestion(
                        "Ensure the directory contains VOLINDEX.xml and ASSETMAP.xml.",
                    ),
                );
                let out = if matches!(format, OutputFormat::Sarif) {
                    serde_json::to_value(imferno_core::diagnostics::to_sarif_with_root(
                        &validation,
                        Some(path),
                    ))?
                } else {
                    serde_json::to_value(&validation)?
                };
                println!("{}", serde_json::to_string_pretty(&out)?);
                return Ok(());
            }
            return Err(e);
        }
    };

    // Validate (parse + check in one call)
    let mut result: ValidationResult = validate(files, &options);

    // Hash verification — parallel with tokio
    if verify_hashes {
        use imferno_core::package::{HashFileStatus, HashProgressTracker};
        use std::sync::atomic::AtomicBool;
        use std::sync::Arc;

        let show_progress = !matches!(format, OutputFormat::Json | OutputFormat::Sarif) && color;
        let tracker = Arc::new(HashProgressTracker::new());

        // Spawn progress display ticker
        let stop = Arc::new(AtomicBool::new(false));
        let ticker = if show_progress {
            let t = tracker.clone();
            let s = stop.clone();
            Some(tokio::spawn(async move {
                use chromakopia::{Color, Gradient};
                let fire = Gradient::new(vec![
                    Color::new(220, 38, 38),
                    Color::new(249, 115, 22),
                    Color::new(250, 204, 21),
                ]);

                let bar_width = 20;
                let name_width = 30;

                let glow = chromakopia::animate::glow_effect(fire.clone());
                // Lock the display line count once we see the first file.
                // This prevents the display from jumping when new files register.
                let mut locked_line_count: Option<usize> = None;
                let mut frame: usize = 0;
                let mut first_frame = true;
                loop {
                    if s.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    frame += 1;

                    let snap = t.snapshot();
                    if snap.is_empty() {
                        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                        continue;
                    }

                    // Lock line count on first non-empty snapshot.
                    // 1 line for header + 1 per file.
                    let total_lines = if let Some(n) = locked_line_count {
                        n
                    } else {
                        // Wait one extra tick to let all files register
                        if first_frame {
                            first_frame = false;
                            tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                            continue;
                        }
                        let n = 1 + snap.len();
                        locked_line_count = Some(n);
                        n
                    };

                    let total_done: u64 = snap.iter().map(|(_, d, _, _)| *d).sum();
                    let total_size: u64 = snap.iter().map(|(_, _, s, _)| *s).sum();
                    let overall = if total_size > 0 {
                        total_done as f64 / total_size as f64
                    } else {
                        0.0
                    };
                    let pct = (overall * 100.0).min(100.0) as usize;

                    // Move cursor up to overwrite previous output
                    if frame > 2 {
                        eprint!("\x1b[{}A", total_lines);
                    }

                    // Overall progress line
                    let done_mb = total_done as f64 / 1_048_576.0;
                    let total_mb = total_size as f64 / 1_048_576.0;
                    eprintln!(
                        "\x1b[2K  hashing  {}% {:.0}/{:.0}MB",
                        pct, done_mb, total_mb,
                    );

                    // Per-file lines with fixed-width output to prevent jitter
                    let file_count = snap.len();
                    for (i, (name, bytes_done, size, status)) in snap.iter().enumerate() {
                        if i >= total_lines - 1 {
                            break;
                        }
                        let short_name = if name.chars().count() > name_width {
                            let half = (name_width - 1) / 2;
                            let start: String = name.chars().take(half).collect();
                            let end: String = name
                                .chars()
                                .rev()
                                .take(name_width - 1 - half)
                                .collect::<Vec<_>>()
                                .into_iter()
                                .rev()
                                .collect();
                            format!(
                                "{:<width$}",
                                format!("{}…{}", start, end),
                                width = name_width
                            )
                        } else {
                            format!("{:<width$}", name, width = name_width)
                        };
                        let size_str = format!("{:>8}", format_size(*size));
                        let make_bar = |pct: f64, full_green: bool| -> String {
                            let filled = (pct * bar_width as f64) as usize;
                            let filled_str: String = "█".repeat(filled);
                            let empty_str: String = "░".repeat(bar_width - filled);
                            if full_green {
                                format!(
                                    "\x1b[32m{}\x1b[0m\x1b[38;5;238m{}\x1b[0m",
                                    filled_str, empty_str
                                )
                            } else if filled > 0 {
                                let rev: String = filled_str.chars().rev().collect();
                                let glowed = glow(&rev, frame);
                                let colored: String = {
                                    let parts: Vec<&str> = glowed.split("\x1b[0m").collect();
                                    let mut reversed = Vec::new();
                                    for p in parts.iter().rev() {
                                        if !p.is_empty() {
                                            reversed.push(*p);
                                            reversed.push("\x1b[0m");
                                        }
                                    }
                                    reversed.concat()
                                };
                                format!("{}\x1b[38;5;238m{}\x1b[0m", colored, empty_str)
                            } else {
                                format!("\x1b[38;5;238m{}\x1b[0m", empty_str)
                            }
                        };
                        // Use fixed-width status labels so line length never changes
                        match status {
                            HashFileStatus::Done => {
                                let bar = make_bar(1.0, true);
                                eprintln!(
                                    "\x1b[2K  \x1b[32m✓\x1b[0m {} {} {}",
                                    short_name, size_str, bar,
                                );
                            }
                            HashFileStatus::Failed => {
                                let bar = make_bar(1.0, false);
                                eprintln!(
                                    "\x1b[2K  \x1b[31m✗\x1b[0m {} {} {}",
                                    short_name, size_str, bar,
                                );
                            }
                            HashFileStatus::Hashing => {
                                let file_pct = if *size > 0 {
                                    *bytes_done as f64 / *size as f64
                                } else {
                                    0.0
                                };
                                let bar = make_bar(file_pct, false);
                                eprintln!("\x1b[2K    {} {} {}", short_name, size_str, bar,);
                            }
                            HashFileStatus::Waiting => {
                                eprintln!("\x1b[2K    {} {}", short_name, size_str,);
                            }
                        }
                    }
                    // Pad remaining lines if snapshot is smaller than locked count
                    for _ in file_count..(total_lines - 1) {
                        eprintln!("\x1b[2K");
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                }
            }))
        } else {
            None
        };

        // Run parallel hash verification
        let errs = result
            .package
            .validate_file_hashes_parallel(hash_concurrency, tracker.clone())
            .await;

        // Stop progress ticker
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = ticker {
            let _ = t.await;
        }
        if show_progress {
            // Clear the progress display
            let snap = tracker.snapshot();
            for _ in 0..=snap.len() {
                eprint!("\x1b[2K\x1b[1A");
            }
            eprint!("\x1b[2K");
        }

        // ST 2067-3 §6.12.4: CPL Resource Hash against the same digests.
        let cpl_hash_issues = result.package.cpl_resource_hash_issues(
            &errs,
            &imferno_core::validation::ValidatorSelection {
                core_spec: options.core_spec,
                cpl_spec: options.cpl_spec,
                iab_spec: options.iab_spec,
                app_specs: options.app_specs.clone(),
                ..Default::default()
            },
        );
        let hash_errs: Vec<_> = errs
            .into_iter()
            .filter(|e| {
                !matches!(
                    e,
                    imferno_core::package::FileValidationError::Missing { .. }
                )
            })
            .collect();
        if !matches!(format, OutputFormat::Json | OutputFormat::Sarif) {
            let snap = tracker.snapshot();
            let total = snap.len();
            let verified = snap
                .iter()
                .filter(|(_, _, _, s)| matches!(s, HashFileStatus::Done))
                .count();
            let failed = snap
                .iter()
                .filter(|(_, _, _, s)| matches!(s, HashFileStatus::Failed))
                .count();
            for (name, _, size, status) in &snap {
                let size_str = format_size(*size);
                match status {
                    HashFileStatus::Done => {
                        if color {
                            println!(
                                "  \x1b[32mok\x1b[0m  {} — SHA-1 verified ({})",
                                name, size_str
                            );
                        } else {
                            println!("  ok  {} — SHA-1 verified ({})", name, size_str);
                        }
                    }
                    HashFileStatus::Failed => {
                        if color {
                            println!(
                                "  \x1b[31mFAIL\x1b[0m  {} — hash mismatch ({})",
                                name, size_str
                            );
                        } else {
                            println!("  FAIL  {} — hash mismatch ({})", name, size_str);
                        }
                    }
                    _ => {}
                }
            }
            if failed == 0 {
                println!("  ok  {}/{} asset hashes verified", verified, total);
            } else {
                println!("  FAIL  {}/{} verified, {} failed", verified, total, failed);
            }
        }
        let spec_ed = result
            .package
            .package_edition(
                options
                    .core_spec
                    .map(|t| imferno_core::validation::CorePin::spec(t.edition())),
            )
            .edition;
        for err in &hash_errs {
            result.validation.extend(err.to_issue(spec_ed));
        }
        result.validation.extend(cpl_hash_issues);
    }

    // Output
    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(&result)?);
        }
        OutputFormat::Sarif => {
            let log = imferno_core::diagnostics::to_sarif_with_root(
                &result.validation,
                Some(&result.package.root_path),
            );
            println!("{}", serde_json::to_string_pretty(&log)?);
        }
        OutputFormat::Summary | OutputFormat::Markdown | OutputFormat::Csv => {
            let report_format = match format {
                OutputFormat::Markdown => ReportFormat::Markdown,
                OutputFormat::Csv => ReportFormat::Csv,
                _ => ReportFormat::Text,
            };
            let opts = FormatOptions {
                format: report_format,
                color,
            };
            print!("{}", format_validation_result(&result, &opts));
            let has_errors =
                !result.validation.critical.is_empty() || !result.validation.errors.is_empty();
            if has_errors && !exit_zero {
                return Err(anyhow::anyhow!("Validation failed"));
            }
        }
    }

    Ok(())
}

async fn cmd_cpl(path: &std::path::Path, uuid: Option<String>) -> Result<()> {
    let details = if path.is_file() {
        let xml = std::fs::read_to_string(path)
            .with_context(|| format!("reading CPL file {}", path.display()))?;
        let cpl = imferno_core::cpl::parse_cpl(&xml)
            .with_context(|| format!("parsing CPL file {}", path.display()))?;
        imferno_core::package::cpl_details_from(&cpl)
    } else {
        let package = Imferno::parse(read_input(&path.to_string_lossy()).await?)?;
        let cpl_uuid = if let Some(uuid) = uuid {
            uuid
        } else if let Some(cpl) = package.get_main_cpl() {
            cpl.id.to_string()
        } else {
            return Err(anyhow::anyhow!("No CPLs found in package"));
        };
        package
            .get_cpl_details(&cpl_uuid)
            .ok_or_else(|| anyhow::anyhow!("CPL with UUID {} not found", cpl_uuid))?
    };

    println!("CPL Details");
    println!("===========");
    println!("ID: {}", details.id);
    println!("Title: {}", details.title);
    println!("Kind: {}", details.kind);
    println!("Issue Date: {}", details.issue_date);

    if let Some(ref annotation) = details.annotation {
        println!("Annotation: {}", annotation);
    }
    if let Some(ref issuer) = details.issuer {
        println!("Issuer: {}", issuer);
    }
    if let Some(ref creator) = details.creator {
        println!("Creator: {}", creator);
    }
    if let Some(ref originator) = details.content_originator {
        println!("Content Originator: {}", originator);
    }

    if !details.content_versions.is_empty() {
        println!("\nContent Versions:");
        for version in &details.content_versions {
            println!("  - {}", version);
        }
    }

    println!("\nSegments: {}", details.segments.len());
    for (i, segment) in details.segments.iter().enumerate() {
        println!(
            "  Segment {}: {} ({} sequences)",
            i + 1,
            segment.id,
            segment.sequence_count
        );
    }

    Ok(())
}
