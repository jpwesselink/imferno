> For AI agents: the complete documentation index is available at /imferno/pr-313/llms.txt, the full documentation bundle is available at /imferno/pr-313/llms-full.txt.

# Rust API

## `validate_package`

Parse and validate an IMF package in one call. This is the **recommended entry point** for a package.

```rust
use imferno_core::package::{validate_package, read_dir, ValidationOptions};

let files = read_dir("/path/to/your.imp")?;
let result = validate_package(files, &ValidationOptions::default());

// Full parsed package
let cpls = &result.package.composition_playlists;

// Validation results
if result.validation.is_compliant {
    println!("OK");
} else {
    for issue in &result.validation.errors {
        eprintln!("[error] {} — {}", issue.code, issue.message);
    }
}
```

`validate_package_parallel(files, options, concurrency, progress)` (feature
`tokio`) gives the same findings, hashing `concurrency` files at a time.

***

## `validate_document`

Validate one document on its own: an Asset Map, Packing List, Composition
Playlist, Volume Index, Output Profile List or Sidecar Composition Map.

```rust
use imferno_core::package::{validate_document, ValidationOptions};

let xml = std::fs::read_to_string("/path/to/your.imp/CPL_def.xml")?;
let result = validate_document(&xml, &ValidationOptions::default());
```

The type is told from the local name of the root element
(`detect_document(xml) -> Option<DocumentKind>`). `validate_assetmap`,
`validate_pkl`, `validate_cpl`, `validate_volindex`, `validate_opl` and
`validate_scm` take one type; `validate_timed_text(name, xml, images, options)`
validates a timed text (TTML, IMSC) document, its IMSC version and profile in
`options.imsc` and `options.imsc_profile` (else read from the document), its
images read through an `ImageFiles` (`DirImages`, `MemoryImages`) or not at
all. `validate_document_named(name, xml, kind,
options)` takes the file name the findings use (default: the usual name of
the type, such as `CPL.xml`) and an optional `DocumentKind`. A document is
validated as the type asked for also when its root element is another: an
`IMFERNO:Package/DocumentTypeMismatch` error says what the root element is,
and the schema and reader of that type report what is wrong with it. With
no type asked for, a document of no known type is not validated: the result
holds one critical `IMFERNO:Package/ParseError` finding that says what it is.

The document's schema and its own rules are checked: its structure, its
Ids, the Asset Map paths, its signature, the edition it follows. What needs
the rest of the package is not: the references between the Asset Map, the
Packing Lists and the CPLs, the Track Files a CPL uses, presence, size and
hashes, and the MXF checks. Findings about documents that are not there are
not reported. The report carries an `IMFERNO:Package/PackageChecksNotRun`
info notice and `is_fully_validated` is `false`, also when the notice is
switched off. The result's package holds just that document.

***

## `ValidationResult`

Returned by `validate_package()` and `validate_document()`. Contains the full parsed package and the validation report.

```rust
pub struct ValidationResult {
    pub package: Imferno,
    pub validation: ValidationReport,
    /// Rules config keys that select no rule.
    pub rule_warnings: Vec<RuleValidationWarning>,
    /// One document validated on its own: its kind and file name.
    /// None for a package.
    pub document: Option<ValidatedDocument>,
}
```

***

## `read_dir`

Reads the XML documents from an IMF package directory into a filename-to-content map. MXF essence files are not loaded.

```rust
use imferno_core::package::read_dir;

let files: HashMap<String, String> = read_dir("/path/to/your.imp")?;
```

`read_dir` is now a thin wrapper over the `Storage` trait (see below). Existing
callers do not need to change; the public signature and return shape are
preserved.

***

## `Storage` trait — URI-aware input

For new code, prefer the URI-based entry point. It accepts `file://` paths today
and `s3://bucket/prefix/` when the `aws-s3` feature is enabled.

```rust
use imferno_core::package::{read, Imferno};
use imferno_core::storage::{fs::FsStorage, StorageUri};

// Local filesystem (bare paths and file:// URIs both accepted)
let uri = StorageUri::parse("/path/to/imp")?;
let storage = FsStorage::new();
let files = read(&uri, &storage)?;
let package = Imferno::parse(files)?;
```

S3 (requires the `aws-s3` Cargo feature):

```rust
use imferno_core::package::{read, Imferno, ValidationOptions};
use imferno_core::storage::{s3::S3Storage, StorageUri};

let uri = StorageUri::parse("s3://my-bucket/path/to/imp/")?;
let storage = S3Storage::from_default()?;  // default AWS credential chain
let files = read(&uri, &storage)?;
let report = Imferno::parse_and_validate(files, &ValidationOptions::default());
```

Only the XML manifest files are fetched over the network; MXF essence files
are not downloaded, so the disk checks do not run (see below).

The trait abstracts package I/O. Built-in implementations:

| Backend | URI scheme | Feature gate |
| - | - | - |
| `FsStorage` | `file://` and bare paths | always available |
| `S3Storage` | `s3://bucket/prefix/` | `aws-s3` |

The `Storage` trait itself is sync. `S3Storage` wraps the async AWS SDK in a
private tokio runtime; for callers that already run inside a tokio runtime
(e.g. an Axum handler), prefer the existing async `read_s3` wrapper which
internally offloads to `tokio::task::spawn_blocking`.

***

## `Imferno`

The central type. Holds the fully parsed in-memory representation of an IMF package.

### Parse (without validation)

```rust
use imferno_core::package::{Imferno, read_dir};

let files = read_dir("/path/to/your.imp")?;
let package = Imferno::parse(files)?;
```

Use `Imferno::parse()` when you need the parsed package without running validation. For most use cases, prefer `validate_package()` instead.

### Validate an existing package

```rust
// Full validation. On disk (unless skip_disk_checks) it also checks every
// asset's presence and size, hashes it (unless skip_hashes) and reads the
// MXF headers; otherwise the report is not fully validated. Rule overrides
// apply to all findings.
fn validate(&self, options: &ValidationOptions) -> ValidationReport

// The same, hashing `concurrency` files at a time on tokio.
// Requires feature = "tokio". Same findings as validate() (the free
// function `validate_package_parallel(files, ...)` parses first, like
// `validate_package`).
async fn validate_parallel(
    &self,
    options: &ValidationOptions,
    concurrency: usize,
    progress: Arc<HashProgressTracker>,  // per-file progress tracking
) -> ValidationReport

// Raw disk-pass results, without rules (presence/size, plus hashes)
fn validate_file_manifest(&self) -> Vec<FileValidationError>
fn validate_file_hashes(&self) -> Vec<FileValidationError>
```

### Query

```rust
fn get_cpl(&self, uuid: ImfUuid) -> Option<&CompositionPlaylist>
fn get_main_cpl(&self) -> Option<&CompositionPlaylist>
fn get_cpl_details(&self, uuid: &str) -> Option<CplDetails>
fn get_asset_path(&self, uuid: ImfUuid) -> Option<&PathBuf>
fn analyze_tracks(&self) -> Vec<TrackAnalysis>
```

### Formatting

```rust
use imferno_core::package::{format_validation_result, FormatOptions, ReportFormat};

let result = validate_package(files, &opts);

// Plain text
let text = format_validation_result(&result, &FormatOptions::default());

// Markdown
let md = format_validation_result(&result, &FormatOptions {
    format: ReportFormat::Markdown,
    color: false,
});

// CSV (one row per issue)
let csv = format_validation_result(&result, &FormatOptions {
    format: ReportFormat::Csv,
    color: false,
});
```

***

## `ValidationOptions`

```rust
#[derive(Debug, Default, Clone)]
pub struct ValidationOptions {
    pub rules: RulesConfig,

    /// Core constraints spec version. None = auto-detect from CPL namespace.
    pub core_spec: Option<CoreSpecTarget>,
    pub cpl_spec: Option<CplSpecTarget>,
    pub iab_spec: Option<IabSpecTarget>,

    /// Application profile spec versions. None = auto-detect from CPL.
    pub app_specs: Option<Vec<AppSpecTarget>>,

    pub aggregate_repeats: bool,

    /// Skip every disk read: asset presence, size and hash, MXF headers.
    /// The report is then not fully validated (DiskChecksNotRun).
    pub skip_disk_checks: bool,

    /// The input is XML alone, given in memory without the package files
    /// (what the Node and WASM `validatePackage` set for XML in memory). The disk checks do not run,
    /// and DiskChecksNotRun says the files were not given.
    pub xml_only: bool,

    /// Skip hashing the assets (presence and size are still checked).
    /// Default false: hashes are verified whenever the disk pass runs.
    pub skip_hashes: bool,

    /// Packages this one depends on, e.g. the original package of a
    /// supplemental package: CPL track files are looked up there too.
    pub dependencies: Vec<Arc<Imferno>>,
}
```

Presence and size only, without hashing:

```rust
let pkg = Imferno::parse(read_dir("/path/to/your.imp")?)?;
let report = pkg.validate(&ValidationOptions { skip_hashes: true, ..Default::default() });
```

A supplemental package with its original:

```rust
let original = Arc::new(Imferno::parse(read_dir("./original-ov")?)?);
let options = ValidationOptions { dependencies: vec![original], ..Default::default() };
let report = Imferno::parse(read_dir("./dutch-vf")?)?.validate(&options);
```

The disk pass never runs without a local package directory (in-memory
input with plain file names or `xml_only`, `s3://` input, WASM). Then,
and with `skip_disk_checks`, the report carries an
`IMFERNO:Package/DiskChecksNotRun` info notice that says why, and
`is_fully_validated` is `false`: the package files were not read. A
document validated on its own (`validate_document`) carries
`IMFERNO:Package/PackageChecksNotRun` instead.
`verify_hashes: Option<PathBuf>` was removed: it was never read, and hashing
is now on by default (`skip_hashes` opts out).

***

## `ValidationReport`

```rust
pub struct ValidationReport {
    pub critical:     Vec<ValidationIssue>,
    pub errors:       Vec<ValidationIssue>,
    pub warnings:     Vec<ValidationIssue>,
    pub info:         Vec<ValidationIssue>,
    pub suppressed:   Vec<ValidationIssue>, // switched off by a rule override
    pub is_playable:  bool,
    pub is_compliant: bool,
    /// False when part of the package was not validated (e.g. an S-ADM
    /// Extension Sequence, package files that were not read, or one
    /// document validated on its own): then
    /// `is_compliant` covers only what was checked. Switching the notice off
    /// with a rule override keeps it false.
    pub is_fully_validated: bool,
    pub profile:      ValidationProfile,
    pub timestamp:    String,
}

impl ValidationReport {
    fn total_issues(&self) -> usize
    fn has_critical(&self) -> bool
    fn has_errors(&self) -> bool
    fn summary(&self) -> String
    fn merge(&mut self, other: ValidationReport)
}
```

```rust
println!("{}", report.summary());
// "Validation Report: 0 critical, 1 errors, 2 warnings, 0 info"
```

***

## `ValidationIssue`

```rust
pub struct ValidationIssue {
    pub severity:   Severity,                 // Critical | Error | Warning | Info
    pub category:   Category,                 // Structure | Asset | Reference | Timing | ...
    pub rule:       RuleId,                   // edition-free rule id, e.g. "ST2067-2/FileNotFound"
    pub spec:       Spec,                     // the spec the rule belongs to
    pub edition:    String,                   // edition applied, e.g. "2020"
    pub clause:     String,                   // clause of that edition, e.g. "7.2"
    pub location:   Location,                 // where the finding is
    pub code:       String,                   // e.g. "ST2067-2:2020:7.2/FileNotFound" (edition applied)
    pub message:    String,                   // what is wrong: one short plain sentence
    pub suggestion: Option<String>,           // what to do about it
    pub detail:     Option<String>,           // technical detail: values, ids, URIs, paths
    pub context:    HashMap<String, String>,  // optional key/value annotations
}
```

Show `message` first, then `suggestion`, then `detail` and `code`.
`full_text()` joins message, suggestion and detail, for searching.

What the `location` fields mean is in [Where a finding is](/imferno/pr-313/guide/validation.md#where-a-finding-is).
For the full list of codes see the [Rule codes](/imferno/pr-313/reference/codes.md) reference.

***

## Low-level parsers

All parsers live in `imferno_core` submodules. Use these when you need to parse individual XML documents outside of a full package context. To validate one, use [`validate_document`](#validate_document).

### CPL

```rust
use imferno_core::cpl::parse_cpl;

let cpl = parse_cpl(&xml_str)?;
```

### ASSETMAP / PKL

```rust
use imferno_core::assetmap::{parse_assetmap, parse_pkl};

let asset_map = parse_assetmap(&xml_str)?;
let pkl = parse_pkl(&xml_str)?;
```

### VOLINDEX

```rust
use imferno_core::assetmap::parse_volindex;

let volindex = parse_volindex(&xml_str)?;
```
