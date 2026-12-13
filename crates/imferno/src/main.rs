//! IMF CLI — Command-line tool for validating IMF packages.

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use imferno_core::mxf::ttml_standalone::{ImscProfile, ImscVersion};
use imferno_core::package::{
    format_validation_result, DocumentKind, FormatOptions, ImfError, Imferno, ReportFormat,
    RulesConfig, ValidationOptions, ValidationResult,
};
use imferno_core::validation::{AppSpecTarget, CoreSpecTarget, CplSpecTarget, IabSpecTarget};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;

/// Exit status when validation found errors or critical issues (including a
/// package that could not be loaded), in every output format.
const EXIT_FAILED: u8 = 1;
/// Exit status for an invalid invocation: bad arguments or flag values, an
/// unreadable or invalid rules config, a `--uuid` that names no CPL in the
/// package, a file to validate that is not an IMF document imferno can tell
/// (with no `--as` naming its type).
const EXIT_USAGE: u8 = 2;
/// Exit status when the output could not be produced: serialising the
/// report failed, or writing to stdout failed (full disk, I/O error). A
/// reader that closed the pipe early is not a failure: see [`write_stdout`].
const EXIT_OUTPUT: u8 = 3;
/// Exit status with `--require-full-validation` when the report has no errors
/// or critical issues but is not fully validated (`is_fully_validated` is
/// false: part of the package, e.g. S-ADM audio or MXF files that were not
/// read, was not checked).
const EXIT_INCOMPLETE: u8 = 4;

/// A command that stopped early: what went wrong and the exit status.
struct Failure {
    code: u8,
    error: anyhow::Error,
}

impl Failure {
    fn new(code: u8, error: impl Into<anyhow::Error>) -> Self {
        Self {
            code,
            error: error.into(),
        }
    }
}

/// `?` on an invocation error (argument, rules config) gives [`EXIT_USAGE`];
/// other failures name their status with [`Failure::new`].
impl From<anyhow::Error> for Failure {
    fn from(error: anyhow::Error) -> Self {
        Self::new(EXIT_USAGE, error)
    }
}

/// Set once stdout's reader has gone away (EPIPE): later writes are skipped.
static STDOUT_CLOSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Write `text` to stdout; a write error is [`EXIT_OUTPUT`].
///
/// A reader that closed the pipe early (`imferno validate … | head -1`) is
/// not an error: as other CLIs do, imferno stops writing and the command
/// exits quietly with the status it would have had.
fn write_stdout(text: &str) -> std::result::Result<(), Failure> {
    use std::io::Write;
    use std::sync::atomic::Ordering;
    if STDOUT_CLOSED.load(Ordering::Relaxed) {
        return Ok(());
    }
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
            STDOUT_CLOSED.store(true, Ordering::Relaxed);
            Ok(())
        }
        Err(e) => Err(Failure::new(
            EXIT_OUTPUT,
            anyhow::Error::from(e).context("writing output"),
        )),
    }
}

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
    /// Validate an IMF package, or one IMF document on its own
    Validate {
        /// Path to the IMF package directory, or to one XML document
        /// (Asset Map, Packing List, CPL, Volume Index, OPL, Sidecar
        /// Composition Map or timed text document), whose type is told from
        /// its root element
        #[arg(value_name = "PATH")]
        path: PathBuf,

        /// What PATH is: a package directory, or a document of this type.
        /// Default: a directory is a package, a file is the document its
        /// root element names. A file is validated as the type given, also
        /// when its root element is another: a DocumentTypeMismatch finding
        /// says what it is
        #[arg(long = "as", value_enum, value_name = "TYPE")]
        as_type: Option<ValidateAs>,

        /// For a timed text document: the IMSC version to check it against.
        /// Default: the one its profile signalling names (ttp:contentProfiles,
        /// ttp:profile, ebuttm:conformsToStandard); when it names none, only
        /// its well-formedness is checked
        #[arg(long, value_enum, value_name = "VERSION")]
        imsc: Option<ImscArg>,

        /// For a timed text document: the IMSC profile to check it against.
        /// Default: the one its profile signalling names; when it names
        /// none, the checks that depend on the profile do not run
        #[arg(long, value_enum, value_name = "PROFILE")]
        imsc_profile: Option<ProfileArg>,

        /// A package this one depends on (repeatable): for a supplemental
        /// package, the original package holding Track Files its CPLs use.
        /// CPL Track Files are looked up there too, and checked against this
        /// package's CPLs and Packing Lists. Findings about that package
        /// itself are not reported: validate it on its own
        #[arg(long = "with", value_name = "PATH")]
        with: Vec<PathBuf>,

        /// Skip SHA-1/SHA-256 hash verification of assets against the PKL.
        /// Presence and size are still checked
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

        /// Application profile (App #2E, ST 2067-21) selection. Replaces the
        /// application-profile validators only: the IAB (ST 2067-201) and
        /// ISXD (ST 2067-202) plug-ins still run for CPLs with their
        /// Sequences (pin the IAB edition with --iab-spec)
        #[arg(long, value_enum, default_value = "auto")]
        app2e_spec: App2eSpecVersion,

        /// Skip every disk read: asset existence, size and hash checks and
        /// MXF header validation (implies --skip-hashes). Only validates the
        /// XML documents (ASSETMAP, PKL, CPL, VOLINDEX, OPL, SCM), so the
        /// report is not fully validated (DiskChecksNotRun)
        #[arg(long)]
        skip_disk_checks: bool,

        /// Exit with code 0 even when validation finds errors (or the package
        /// cannot be loaded). Invalid arguments still exit with code 2
        #[arg(long)]
        exit_zero: bool,

        /// Exit with code 4 when the package has no errors but was not fully
        /// validated: part of it, e.g. an S-ADM Extension Sequence, was not
        /// checked, or the package files were not read (S3 input,
        /// --skip-disk-checks). Errors still exit 1; --exit-zero still
        /// forces 0
        #[arg(long)]
        require_full_validation: bool,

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

/// The `--as` values: a package, or a document of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
enum ValidateAs {
    /// A package directory
    Package,
    /// An Asset Map (ASSETMAP.xml)
    Assetmap,
    /// A Packing List
    Pkl,
    /// A Composition Playlist
    Cpl,
    /// A Volume Index (VOLINDEX.xml)
    Volindex,
    /// An Output Profile List
    Opl,
    /// A Sidecar Composition Map
    Scm,
    /// A timed text document (TTML, IMSC), on its own
    Ttml,
}

/// The `--imsc` values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
enum ImscArg {
    #[value(name = "1.0")]
    V1_0,
    #[value(name = "1.1")]
    V1_1,
}

impl From<ImscArg> for ImscVersion {
    fn from(v: ImscArg) -> Self {
        match v {
            ImscArg::V1_0 => ImscVersion::V1_0,
            ImscArg::V1_1 => ImscVersion::V1_1,
        }
    }
}

/// The `--imsc-profile` values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
enum ProfileArg {
    Text,
    Image,
}

impl From<ProfileArg> for ImscProfile {
    fn from(p: ProfileArg) -> Self {
        match p {
            ProfileArg::Text => ImscProfile::Text,
            ProfileArg::Image => ImscProfile::Image,
        }
    }
}

impl ValidateAs {
    /// The document kind, `None` for a package.
    fn document(self) -> Option<DocumentKind> {
        match self {
            ValidateAs::Package => None,
            ValidateAs::Assetmap => Some(DocumentKind::AssetMap),
            ValidateAs::Pkl => Some(DocumentKind::Pkl),
            ValidateAs::Cpl => Some(DocumentKind::Cpl),
            ValidateAs::Volindex => Some(DocumentKind::VolIndex),
            ValidateAs::Opl => Some(DocumentKind::Opl),
            ValidateAs::Scm => Some(DocumentKind::Scm),
            ValidateAs::Ttml => Some(DocumentKind::TimedText),
        }
    }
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

/// Exit codes, the same in every output format: 0 = no errors or critical
/// issues (or `--exit-zero`), 1 = validation failed or the package/CPL could
/// not be loaded, 2 = invalid invocation (clap uses 2 for invalid arguments
/// too), 3 = the output could not be written, 4 = no errors but not fully
/// validated (only with `--require-full-validation`).
#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(code) => code,
        Err(Failure { code, error }) => {
            eprintln!("Error: {error:#}");
            ExitCode::from(code)
        }
    }
}

async fn run(cli: Cli) -> std::result::Result<ExitCode, Failure> {
    match cli.command {
        Commands::Validate {
            path,
            as_type,
            imsc,
            imsc_profile,
            with,
            skip_hashes,
            hash_concurrency,
            format,
            core_spec,
            cpl_spec,
            iab_spec,
            app2e_spec,
            skip_disk_checks,
            exit_zero,
            require_full_validation,
            rules_config,
            rules,
        } => {
            options_check_timed_text(as_type, imsc, imsc_profile)?;
            cmd_validate(
                &path,
                as_type,
                (imsc.map(Into::into), imsc_profile.map(Into::into)),
                &with,
                !skip_hashes,
                hash_concurrency,
                format,
                core_spec,
                cpl_spec,
                iab_spec,
                app2e_spec,
                skip_disk_checks,
                ExitPolicy {
                    exit_zero,
                    require_full_validation,
                },
                rules_config.as_deref(),
                &rules,
            )
            .await
        }
        Commands::Cpl { path, uuid } => cmd_cpl(&path, uuid).await.map(|()| ExitCode::SUCCESS),
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────

/// `--imsc` and `--imsc-profile` apply to one timed text document: not with
/// `--as` naming another type.
fn options_check_timed_text(
    as_type: Option<ValidateAs>,
    imsc: Option<ImscArg>,
    imsc_profile: Option<ProfileArg>,
) -> std::result::Result<(), Failure> {
    match as_type {
        Some(t) if t != ValidateAs::Ttml && (imsc.is_some() || imsc_profile.is_some()) => {
            Err(anyhow::anyhow!(
                "--imsc and --imsc-profile apply to a timed text document (--as ttml), not to --as {}",
                t.document().map_or("package", DocumentKind::name)
            )
            .into())
        }
        _ => Ok(()),
    }
}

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

fn parse_rules(path: Option<&std::path::Path>, inline: &[String]) -> Result<RulesConfig> {
    let mut rules: RulesConfig = match path {
        Some(p) => {
            let json = std::fs::read_to_string(p)
                .with_context(|| format!("Cannot read rules config: {}", p.display()))?;
            // The parser the playground uses for its profiles.
            RulesConfig::from_json(&json)
                .map_err(|e| anyhow::anyhow!("Invalid rules config {}: {e}", p.display()))?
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
    skip_hashes: bool,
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
        skip_hashes,
        ..Default::default()
    }
}

// ── Commands ─────────────────────────────────────────────────────────────────

#[allow(clippy::too_many_arguments)]
async fn cmd_validate(
    path: &std::path::Path,
    as_type: Option<ValidateAs>,
    timed_text: (Option<ImscVersion>, Option<ImscProfile>),
    with: &[PathBuf],
    verify_hashes: bool,
    hash_concurrency: usize,
    format: OutputFormat,
    core_spec: CoreSpecVersion,
    cpl_spec: CoreSpecVersion,
    iab_spec: IabSpecVersion,
    app2e_spec: App2eSpecVersion,
    skip_disk_checks: bool,
    policy: ExitPolicy,
    rules_config_path: Option<&std::path::Path>,
    inline_rules: &[String],
) -> std::result::Result<ExitCode, Failure> {
    if hash_concurrency < 1 {
        return Err(anyhow::anyhow!("--hash-concurrency must be at least 1").into());
    }
    let rules = parse_rules(rules_config_path, inline_rules)?;
    for w in rules.validate() {
        eprintln!("warning: rules key `{}` {}; ignored", w.key, w.reason);
    }
    let mut options = make_options(
        core_spec,
        cpl_spec,
        iab_spec,
        app2e_spec,
        skip_disk_checks,
        !verify_hashes,
        rules,
    );
    (options.imsc, options.imsc_profile) = timed_text;
    // A file is one document; a directory (or a URI) a package.
    let input = path.to_string_lossy();
    if input.contains("://") {
        // A URI is read as a package. One that names a single file is
        // most likely a document: say how to validate it.
        let local_file = imferno_core::storage::StorageUri::parse(&input)
            .ok()
            .filter(|u| u.scheme == imferno_core::storage::Scheme::File)
            .map(|u| std::path::PathBuf::from(u.path))
            .filter(|p| p.is_file());
        let document = as_type.and_then(ValidateAs::document);
        if document.is_some() || local_file.is_some() {
            let shown = local_file
                .as_ref()
                .map_or("the local path of the document".to_string(), |p| {
                    format!("its local path ({})", p.display())
                });
            return Err(anyhow::anyhow!(
                "{input} is a URI, and a URI is validated as a package (a directory){}. To \
                 validate one document, give {shown} instead of a URI",
                if local_file.is_some() {
                    ", but it names a file"
                } else {
                    ""
                }
            )
            .into());
        }
    }
    let is_file = std::fs::metadata(path).is_ok_and(|m| m.is_file());
    match (as_type, is_file) {
        (Some(ValidateAs::Package), true) => {
            return Err(anyhow::anyhow!(
                "--as package needs a package directory, but {} is a file",
                path.display()
            )
            .into());
        }
        (Some(ValidateAs::Package), false) | (None, false) => {
            if options.imsc.is_some() || options.imsc_profile.is_some() {
                return Err(anyhow::anyhow!(
                    "--imsc and --imsc-profile apply to one timed text document, not to a package \
                     (a package's timed text is checked as its Track Files' editions say)"
                )
                .into());
            }
        }
        (Some(kind), false) => {
            return Err(anyhow::anyhow!(
                "--as {} needs one XML document, but {} is not a file (validate a package \
                 directory without --as, or with --as package)",
                kind.document().map_or("package", DocumentKind::name),
                path.display()
            )
            .into());
        }
        (kind, true) => {
            if !with.is_empty() {
                return Err(anyhow::anyhow!(
                    "--with applies to a package directory, not to one document"
                )
                .into());
            }
            let kind = kind.and_then(ValidateAs::document);
            return cmd_validate_document(path, kind, format, &options, policy);
        }
    }
    // The packages this one depends on: one that cannot be read is an
    // invalid invocation (exit 2), as its track files would go unchecked.
    for dep in with {
        let files = read_input(&dep.to_string_lossy())
            .await
            .with_context(|| format!("reading the package given with --with {}", dep.display()))?;
        let package = Imferno::parse(files).map_err(|e| {
            anyhow::anyhow!(
                "parsing the package given with --with {}: {e}",
                dep.display()
            )
        })?;
        options.dependencies.push(std::sync::Arc::new(package));
    }
    let color = use_color() && !matches!(format, OutputFormat::Json | OutputFormat::Sarif);

    // Read and parse. A package that cannot be read or parsed is a failed
    // validation (a ParseError finding), the same in every format.
    // A path that cannot be read, or that has no ASSETMAP.xml, is most likely
    // not a package directory: say so. Otherwise keep the core hint, which
    // names no path (the ASSETMAP.xml is there but does not parse, ...).
    const PATH_HINT: &str = "Check that the path is an IMF package directory: it must \
         contain ASSETMAP.xml and the Packing Lists it lists (VOLINDEX.xml is optional).";
    let loaded = match read_input(&path.to_string_lossy()).await {
        Ok(files) => Imferno::parse(files).map_err(|e| {
            let hint = match &e {
                ImfError::MissingFile(f) if f == "ASSETMAP.xml" => PATH_HINT,
                _ => ValidationResult::LOAD_FAILURE_HINT,
            };
            (format!("Failed to parse IMF package: {e}"), hint)
        }),
        Err(e) => Err((format!("Failed to load IMF package: {e:#}"), PATH_HINT)),
    };
    let package = match loaded {
        Ok(package) => package,
        Err((message, hint)) => {
            let result = ValidationResult::load_failure_with_hint(message.clone(), hint, &options);
            if matches!(format, OutputFormat::Json | OutputFormat::Sarif) {
                print_result(&result, format, color, path)?;
            } else if failed(&result) {
                eprintln!("Error: {message}");
                if let Some(hint) = result
                    .validation
                    .critical
                    .iter()
                    .chain(&result.validation.errors)
                    .find_map(|i| i.suggestion.as_deref())
                {
                    eprintln!("hint: {hint}");
                }
            } else {
                // The rules turned ParseError off or below error: say so,
                // and exit as the findings say.
                eprintln!(
                    "warning: {message} (not counted as an error: the rules override ParseError)"
                );
            }
            // Nothing was validated: the report says so (ParseError is in
            // NOT_VALIDATED, also when the rules turn it off), so the exit
            // status follows from the report like any other.
            return Ok(exit_status(&result, policy));
        }
    };

    // Parse and validate: one pipeline, the hash pass included, so rule
    // overrides and options apply to every finding.
    let hashing = verify_hashes && !skip_disk_checks;
    let result = {
        use imferno_core::package::{HashFileStatus, HashProgressTracker};
        use std::sync::atomic::AtomicBool;
        use std::sync::Arc;

        let show_progress =
            hashing && !matches!(format, OutputFormat::Json | OutputFormat::Sarif) && color;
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

        // Parse + validate; hashes run concurrently inside the pipeline.
        let validation = package
            .validate_parallel(&options, hash_concurrency, tracker.clone())
            .await;
        let result = ValidationResult {
            package,
            validation,
            rule_warnings: options.rules.validate(),
            document: None,
            timed_text: None,
        };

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

        let snap = tracker.snapshot();
        let mut hash_lines = String::new();
        use std::fmt::Write as _;
        if hashing
            && !snap.is_empty()
            && !matches!(format, OutputFormat::Json | OutputFormat::Sarif)
        {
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
                            let _ = writeln!(
                                hash_lines,
                                "  \x1b[32mok\x1b[0m  {} — SHA-1 verified ({})",
                                name, size_str
                            );
                        } else {
                            let _ = writeln!(
                                hash_lines,
                                "  ok  {} — SHA-1 verified ({})",
                                name, size_str
                            );
                        }
                    }
                    HashFileStatus::Failed => {
                        if color {
                            let _ = writeln!(
                                hash_lines,
                                "  \x1b[31mFAIL\x1b[0m  {} — hash mismatch ({})",
                                name, size_str
                            );
                        } else {
                            let _ = writeln!(
                                hash_lines,
                                "  FAIL  {} — hash mismatch ({})",
                                name, size_str
                            );
                        }
                    }
                    _ => {}
                }
            }
            if failed == 0 {
                let _ = writeln!(
                    hash_lines,
                    "  ok  {}/{} asset hashes verified",
                    verified, total
                );
            } else {
                let _ = writeln!(
                    hash_lines,
                    "  FAIL  {}/{} verified, {} failed",
                    verified, total, failed
                );
            }
        }
        if !hash_lines.is_empty() {
            write_stdout(&hash_lines)?;
        }
        result
    };

    print_result(&result, format, color, path)?;
    Ok(exit_status(&result, policy))
}

/// `imferno validate` on one XML document: read it, tell its kind (or take
/// the one `--as` names, whatever its root element), and validate it on
/// its own. A file that is not a UTF-8 text XML document, or with no
/// `--as` is no IMF document imferno knows, is an invalid invocation
/// ([`EXIT_USAGE`]); otherwise the exit status follows from the report.
fn cmd_validate_document(
    path: &std::path::Path,
    kind: Option<DocumentKind>,
    format: OutputFormat,
    options: &ValidationOptions,
    policy: ExitPolicy,
) -> std::result::Result<ExitCode, Failure> {
    use std::io::Read;
    const MAX: u64 = imferno_core::storage::fs::MAX_XML_LEN;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let file = std::fs::File::open(path).with_context(|| format!("reading {}", path.display()))?;
    // At most MAX bytes: a larger file is no XML document (an MXF Track
    // File, say), and is not read whole.
    let mut bytes = Vec::new();
    file.take(MAX + 1)
        .read_to_end(&mut bytes)
        .with_context(|| format!("reading {}", path.display()))?;
    if bytes.len() as u64 > MAX {
        return Err(anyhow::anyhow!(
            "{} is not an XML document: it is larger than {} MiB (validate its package \
             directory instead)",
            path.display(),
            MAX >> 20
        )
        .into());
    }
    // Text that starts like XML (after a byte order mark, in UTF-8 or
    // UTF-16) is an XML document in another encoding; anything else (an MXF
    // file, an image) is no XML document. A NUL byte is UTF-8, but no XML
    // document has one: the text is UTF-16 (or UTF-32) without a byte order
    // mark, or no text at all.
    let not_utf8 = |bytes: &[u8]| {
        let looks_like_xml = [&b"\xef\xbb\xbf"[..], b"\xff\xfe", b"\xfe\xff"]
            .iter()
            .find_map(|bom| bytes.strip_prefix(*bom))
            .unwrap_or(bytes)
            .iter()
            .find(|b| **b != 0 && !b.is_ascii_whitespace())
            .is_some_and(|b| *b == b'<');
        if looks_like_xml {
            anyhow::anyhow!(
                "{} is not encoded in UTF-8, so it was not validated (validate its package \
                 directory to have its encoding checked)",
                path.display()
            )
        } else {
            anyhow::anyhow!("{} is not an XML document", path.display())
        }
    };
    if bytes.contains(&0) {
        return Err(not_utf8(&bytes).into());
    }
    let xml = String::from_utf8(bytes).map_err(|e| not_utf8(e.as_bytes()))?;
    // A type named (--as) is validated as such, whatever the root element
    // (the report says what it is); else the root element tells it.
    let kind = match kind.or_else(|| imferno_core::package::detect_document(&xml)) {
        Some(kind) => kind,
        None => {
            let what = match imferno_core::assetmap::root_element_name(&xml) {
                Some(root) => format!("its root element is {root}"),
                None => "it is not an XML document".to_string(),
            };
            return Err(anyhow::anyhow!(
                "cannot tell which IMF document {} is: {what}. Give its type with --as \
                 assetmap|pkl|cpl|volindex|opl|scm|ttml, or validate the package directory",
                path.display(),
            )
            .into());
        }
    };
    // The SARIF root, and where a timed text document's images are: the
    // folder of the document.
    let folder = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    if kind != DocumentKind::TimedText && (options.imsc.is_some() || options.imsc_profile.is_some())
    {
        return Err(anyhow::anyhow!(
            "--imsc and --imsc-profile apply to a timed text document, but {} is {}",
            path.display(),
            kind.a_title()
        )
        .into());
    }
    let result = if kind == DocumentKind::TimedText {
        let mut images = imferno_core::mxf::ttml_standalone::DirImages::new(folder);
        imferno_core::package::validate_timed_text(Some(&name), &xml, Some(&mut images), options)
    } else {
        imferno_core::package::validate_document_named(Some(&name), &xml, Some(kind), options)
    };
    let color = use_color() && !matches!(format, OutputFormat::Json | OutputFormat::Sarif);
    print_result(&result, format, color, folder)?;
    Ok(exit_status(&result, policy))
}

/// Print a validation result in the chosen output format. `input` is the
/// path given on the command line: the SARIF package root when the package
/// has none (it could not be loaded).
fn print_result(
    result: &ValidationResult,
    format: OutputFormat,
    color: bool,
    input: &std::path::Path,
) -> std::result::Result<(), Failure> {
    let serialise = |e: serde_json::Error| {
        Failure::new(
            EXIT_OUTPUT,
            anyhow::Error::from(e).context("serialising the report"),
        )
    };
    match format {
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(result).map_err(serialise)?;
            write_stdout(&format!("{json}\n"))?;
        }
        OutputFormat::Sarif => {
            let root = if result.package.root_path.as_os_str().is_empty() {
                std::path::absolute(input).unwrap_or_else(|_| input.to_path_buf())
            } else {
                result.package.root_path.clone()
            };
            let log =
                imferno_core::diagnostics::to_sarif_with_root(&result.validation, Some(&root));
            let json = serde_json::to_string_pretty(&log).map_err(serialise)?;
            write_stdout(&format!("{json}\n"))?;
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
            write_stdout(&format_validation_result(result, &opts))?;
        }
    }
    Ok(())
}

/// Whether `result` has errors or critical issues.
fn failed(result: &ValidationResult) -> bool {
    !result.validation.critical.is_empty() || !result.validation.errors.is_empty()
}

/// The flags that decide the exit status of `validate`.
#[derive(Clone, Copy)]
struct ExitPolicy {
    /// `--exit-zero`: always 0.
    exit_zero: bool,
    /// `--require-full-validation`: [`EXIT_INCOMPLETE`] when not fully
    /// validated.
    require_full_validation: bool,
}

/// Exit status for a validation result, the same for every output format:
/// [`EXIT_FAILED`] when it has errors or critical issues; otherwise, with
/// `--require-full-validation`, [`EXIT_INCOMPLETE`] when it is not fully
/// validated; 0 otherwise or with `--exit-zero`.
fn exit_status(result: &ValidationResult, policy: ExitPolicy) -> ExitCode {
    if policy.exit_zero {
        ExitCode::SUCCESS
    } else if failed(result) {
        eprintln!("Validation failed");
        ExitCode::from(EXIT_FAILED)
    } else if policy.require_full_validation && !result.validation.is_fully_validated {
        eprintln!("Validation incomplete: the package was not fully validated");
        ExitCode::from(EXIT_INCOMPLETE)
    } else {
        ExitCode::SUCCESS
    }
}

/// `imferno cpl`: a CPL file or package that cannot be read or parsed, or a
/// package without CPLs, is [`EXIT_FAILED`]; a `--uuid` that names no CPL in
/// the package is [`EXIT_USAGE`].
async fn cmd_cpl(path: &std::path::Path, uuid: Option<String>) -> std::result::Result<(), Failure> {
    use std::fmt::Write;

    let doc = |e: anyhow::Error| Failure::new(EXIT_FAILED, e);
    let details = if path.is_file() {
        let xml = std::fs::read_to_string(path)
            .with_context(|| format!("reading CPL file {}", path.display()))
            .map_err(doc)?;
        let cpl = imferno_core::cpl::parse_cpl(&xml)
            .with_context(|| format!("parsing CPL file {}", path.display()))
            .map_err(doc)?;
        imferno_core::package::cpl_details_from(&cpl)
    } else {
        let files = read_input(&path.to_string_lossy()).await.map_err(doc)?;
        let package = Imferno::parse(files)
            .with_context(|| format!("parsing IMF package {}", path.display()))
            .map_err(doc)?;
        let cpl_uuid = if let Some(uuid) = uuid {
            uuid
        } else if let Some(cpl) = package.get_main_cpl() {
            cpl.id.to_string()
        } else {
            return Err(doc(anyhow::anyhow!(
                "No CPLs found in package {}",
                path.display()
            )));
        };
        package.get_cpl_details(&cpl_uuid).ok_or_else(|| {
            Failure::new(
                EXIT_USAGE,
                anyhow::anyhow!(
                    "CPL with UUID {} not found in the package (--uuid)",
                    cpl_uuid
                ),
            )
        })?
    };

    // Writing to a String cannot fail.
    let mut out = String::new();
    let _ = writeln!(out, "CPL Details");
    let _ = writeln!(out, "===========");
    let _ = writeln!(out, "ID: {}", details.id);
    let _ = writeln!(out, "Title: {}", details.title);
    let _ = writeln!(out, "Kind: {}", details.kind);
    let _ = writeln!(out, "Issue Date: {}", details.issue_date);

    if let Some(ref annotation) = details.annotation {
        let _ = writeln!(out, "Annotation: {}", annotation);
    }
    if let Some(ref issuer) = details.issuer {
        let _ = writeln!(out, "Issuer: {}", issuer);
    }
    if let Some(ref creator) = details.creator {
        let _ = writeln!(out, "Creator: {}", creator);
    }
    if let Some(ref originator) = details.content_originator {
        let _ = writeln!(out, "Content Originator: {}", originator);
    }

    if !details.content_versions.is_empty() {
        let _ = writeln!(out, "\nContent Versions:");
        for version in &details.content_versions {
            let _ = writeln!(out, "  - {}", version);
        }
    }

    let _ = writeln!(out, "\nSegments: {}", details.segments.len());
    for (i, segment) in details.segments.iter().enumerate() {
        let _ = writeln!(
            out,
            "  Segment {}: {} ({} sequences)",
            i + 1,
            segment.id,
            segment.sequence_count
        );
    }

    write_stdout(&out)
}
