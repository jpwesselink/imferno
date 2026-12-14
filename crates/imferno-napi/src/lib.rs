//! Native Node.js bindings for imferno — SMPTE ST 2067 IMF validator.
//!
//! Provides `validatePackage` (a package in memory, on disk or at a URI)
//! and its `validatePackageAsync` variant, `validateDocument` and the typed
//! `validateAssetMap`, `validatePkl`, `validateCpl`, `validateVolIndex`,
//! `validateOpl`, `validateScm` (one document on its own), `parsePackage`,
//! `formatReport`, `toSarif`, `listRules` and `getVersion`. A package read
//! from disk has its assets hashed in parallel (like the CLI);
//! `validatePackageAsync` runs on the libuv thread pool and returns a
//! Promise, so a large package does not block the event loop.
//!
//! Platform binaries are published to npm under the `@imferno/node-<platform>`
//! scope (e.g. `@imferno/node-darwin-arm64`); the wrapper at `@imferno/node`
//! resolves the right one at runtime via `optionalDependencies`. The CLI's
//! prebuilt platform packages live under `@imferno/<platform>` (no `node-`
//! prefix) — separate namespace, no collision.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use imferno_core::package::{
    format_json_report, parse_binding_options, validate_document_named, validate_package,
    validate_package_parallel, DocumentKind, HashProgressTracker, Imferno, OptionScope,
    ValidationOptions,
};
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;

/// Assets hashed at a time by the disk entry points (the CLI's default
/// `--hash-concurrency`).
const HASH_CONCURRENCY: usize = 8;

// =============================================================================
// Version
// =============================================================================

/// The version of this package. The publish workflow passes the npm version
/// in `IMFERNO_VERSION` at build time, because it differs from the crate
/// version (beta builds, for one). A local build reports the crate version.
#[napi(js_name = "getVersion")]
pub fn get_version() -> String {
    option_env!("IMFERNO_VERSION")
        .filter(|v| !v.is_empty())
        .unwrap_or(env!("CARGO_PKG_VERSION"))
        .to_string()
}

// =============================================================================
// listRules — enumerate every configurable validation code
// =============================================================================

/// Returns the engine's rule catalogue: one entry per rule, each with its
/// table of editions (clause, strength, default severity, display code).
/// Useful for building settings UIs; `id`, `name`, `SPEC:EDITION/Name` and
/// the display codes are all usable as `rules` keys.
#[napi(js_name = "listRules", ts_return_type = "RuleInfo[]")]
pub fn list_rules_js() -> serde_json::Value {
    imferno_core::js_keys::to_js_json(&imferno_core::catalogue::rule_infos()).unwrap_or_default()
}

// =============================================================================
// Format report — pretty-print a ValidationResult as a human-readable string
// =============================================================================

/// Pretty-print a validation result as a human-readable string.
///
/// @param report - The object returned by `validatePackage*`, `validateDocument` or a typed document function
/// @returns A formatted plain-text report.
/// @throws If `report` is not a `ValidationResult`.
#[napi(js_name = "formatReport", ts_args_type = "report: ValidationResult")]
pub fn format_report_js(report: serde_json::Value) -> napi::Result<String> {
    format_json_report(report).map_err(napi::Error::from_reason)
}

// =============================================================================
// SARIF — validation findings as a SARIF 2.1.0 log
// =============================================================================

/// Convert a validation result to a SARIF 2.1.0 log.
///
/// Rules are reported by rule id (`ST2067-3/SegmentDuration`); each finding
/// points at the applied edition's clause in that edition's taxonomy
/// (`ST2067-3:2016`).
///
/// @param report - The object a `validate*` function returned (or its `validation`)
/// @returns A SARIF 2.1.0 log object.
/// @throws If `report` is not a validation result or report.
#[napi(
    js_name = "toSarif",
    ts_args_type = "report: ValidationResult | ValidationReport",
    ts_return_type = "SarifLog"
)]
pub fn to_sarif_js(report: serde_json::Value) -> napi::Result<serde_json::Value> {
    imferno_core::diagnostics::sarif_from_json(report).map_err(napi::Error::from_reason)
}

// =============================================================================
// Parse package — full serialized Imferno struct
// =============================================================================

/// Parse an IMF package from in-memory XML strings, returning the full parsed
/// package without validating it.
///
/// @param files - A map of filename to XML content (e.g. `{ "ASSETMAP.xml": "..." }`)
/// @returns The full parsed `Imferno` package.
/// @throws If the package cannot be parsed.
#[napi(js_name = "parsePackage", ts_return_type = "Imferno")]
pub fn parse_package(files: HashMap<String, String>) -> napi::Result<serde_json::Value> {
    let package = Imferno::parse(files)
        .map_err(|e| napi::Error::from_reason(format!("Failed to parse IMF package: {}", e)))?;

    to_json(&package)
}

/// Parse an IMF package directory on disk, returning the full parsed package
/// without validating it.
///
/// @param path - Path to the IMP directory
/// @returns The full parsed `Imferno` package.
/// @throws If the directory cannot be read or the package cannot be parsed.
#[napi(js_name = "parsePackageFromPath", ts_return_type = "Imferno")]
pub fn parse_package_from_path(path: String) -> napi::Result<serde_json::Value> {
    let pkg_path = PathBuf::from(&path);
    let files = imferno_core::package::read_dir(&pkg_path)
        .map_err(|e| napi::Error::from_reason(format!("Failed to read directory: {}", e)))?;

    let package = Imferno::parse(files)
        .map_err(|e| napi::Error::from_reason(format!("Failed to parse IMF package: {}", e)))?;

    to_json(&package)
}

// =============================================================================
// VALIDATE PACKAGE — parse + validate, returns { package, validation }
// =============================================================================

/// Parse and validate an IMF package. This is the recommended entry point
/// for a package. `input` is one of:
///
/// - the package's XML files in memory (file name to XML text): only the
///   XML is checked, so the result carries an
///   `IMFERNO:Package/DiskChecksNotRun` notice and `isFullyValidated` is
///   false;
/// - `{ path }`, a package directory: like the CLI, every asset's presence
///   and size is checked and hashed against its Packing List `<Hash>`
///   unless `skipHashes` (or `skipDiskChecks`) is set, and the MXF checks
///   run;
/// - `{ uri }`: a `file://` URI, a bare path, or (when built with the
///   `aws-s3` feature, as the prebuilt npm binaries are) `s3://bucket/prefix/`.
///   A local package gets the disk checks of `{ path }`; an `s3://`
///   package has only its XML read (`DiskChecksNotRun`).
///
/// Hashing reads every asset (several at a time) and blocks until done; use
/// `validatePackageAsync` to keep the event loop running.
///
/// @param input - The XML files, `{ path }` or `{ uri }`
/// @param options - Optional validation options (`skipDiskChecks` and `skipHashes` for `{ path }` and `{ uri }`, `credentials` for `{ uri }`)
/// @returns `{ package, validation }` — the full parsed package and all findings. Parse failures are findings, not thrown.
/// @throws If the directory or URI cannot be read, or the input or options are invalid (wrong type, unknown key).
#[napi(js_name = "validatePackage", skip_typescript)]
pub fn validate_package_js(
    input: serde_json::Value,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    Job::from_input(input)?.run(options.as_ref())
}

/// `validatePackage` on the libuv thread pool: the event loop keeps running
/// while the package is read and its assets are hashed. Same result as
/// `validatePackage`.
///
/// @param input - The XML files, `{ path }` or `{ uri }`, as for `validatePackage`
/// @param options - Optional validation options, as for `validatePackage`
/// @returns A Promise of `{ package, validation }`; rejects where `validatePackage` throws.
#[napi(js_name = "validatePackageAsync", skip_typescript)]
pub fn validate_package_async(
    input: serde_json::Value,
    options: Option<serde_json::Value>,
) -> napi::Result<AsyncTask<JobTask>> {
    Ok(AsyncTask::new(JobTask {
        job: Job::from_input(input)?,
        options,
    }))
}

// =============================================================================
// VALIDATE DOCUMENT — one XML document on its own
// =============================================================================

/// Validate one IMF document on its own (an Asset Map, Packing List,
/// Composition Playlist, Volume Index, Output Profile List or Sidecar
/// Composition Map), its type told from its root element.
///
/// Its schema and its own rules are checked; what needs the rest of the
/// package (cross-references, Track Files, hashes, MXF) is not, and the
/// result says so with an `IMFERNO:Package/PackageChecksNotRun` notice
/// (`isFullyValidated` is false). A document of no known type is a
/// `ParseError` finding, not thrown.
///
/// @param input - The document's XML text, or `{ path }` of its file
/// @param options - Optional validation options (`coreSpec`, `cplSpec`, `iabSpec`, `app2eSpec`, `rules`, `aggregateRepeats`)
/// @returns `{ package, validation, document }`: the package holds just that document.
/// @throws If the file cannot be read (or is not UTF-8 text), or the input or options are invalid.
#[napi(
    js_name = "validateDocument",
    ts_args_type = "input: DocumentInput, options?: DocumentValidateOptions | undefined | null",
    ts_return_type = "ValidationResult"
)]
pub fn validate_document_js(
    input: serde_json::Value,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    document(input, None, options.as_ref())
}

/// `validateDocument` for an Asset Map:
/// a document with another root element is validated as one too (a
/// `DocumentTypeMismatch` finding says what it is).
///
/// @param input - The XML text, or `{ path }` of the file
/// @param options - Optional validation options, as for `validateDocument`
/// @returns `{ package, validation, document }`.
/// @throws Where `validateDocument` throws.
#[napi(
    js_name = "validateAssetMap",
    ts_args_type = "input: DocumentInput, options?: DocumentValidateOptions | undefined | null",
    ts_return_type = "ValidationResult"
)]
pub fn validate_assetmap_js(
    input: serde_json::Value,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    document(input, Some(DocumentKind::AssetMap), options.as_ref())
}

/// `validateDocument` for a Packing List:
/// a document with another root element is validated as one too (a
/// `DocumentTypeMismatch` finding says what it is).
///
/// @param input - The XML text, or `{ path }` of the file
/// @param options - Optional validation options, as for `validateDocument`
/// @returns `{ package, validation, document }`.
/// @throws Where `validateDocument` throws.
#[napi(
    js_name = "validatePkl",
    ts_args_type = "input: DocumentInput, options?: DocumentValidateOptions | undefined | null",
    ts_return_type = "ValidationResult"
)]
pub fn validate_pkl_js(
    input: serde_json::Value,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    document(input, Some(DocumentKind::Pkl), options.as_ref())
}

/// `validateDocument` for a Composition Playlist:
/// a document with another root element is validated as one too (a
/// `DocumentTypeMismatch` finding says what it is).
///
/// @param input - The XML text, or `{ path }` of the file
/// @param options - Optional validation options, as for `validateDocument`
/// @returns `{ package, validation, document }`.
/// @throws Where `validateDocument` throws.
#[napi(
    js_name = "validateCpl",
    ts_args_type = "input: DocumentInput, options?: DocumentValidateOptions | undefined | null",
    ts_return_type = "ValidationResult"
)]
pub fn validate_cpl_js(
    input: serde_json::Value,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    document(input, Some(DocumentKind::Cpl), options.as_ref())
}

/// `validateDocument` for a Volume Index:
/// a document with another root element is validated as one too (a
/// `DocumentTypeMismatch` finding says what it is).
///
/// @param input - The XML text, or `{ path }` of the file
/// @param options - Optional validation options, as for `validateDocument`
/// @returns `{ package, validation, document }`.
/// @throws Where `validateDocument` throws.
#[napi(
    js_name = "validateVolIndex",
    ts_args_type = "input: DocumentInput, options?: DocumentValidateOptions | undefined | null",
    ts_return_type = "ValidationResult"
)]
pub fn validate_volindex_js(
    input: serde_json::Value,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    document(input, Some(DocumentKind::VolIndex), options.as_ref())
}

/// `validateDocument` for an Output Profile List:
/// a document with another root element is validated as one too (a
/// `DocumentTypeMismatch` finding says what it is).
///
/// @param input - The XML text, or `{ path }` of the file
/// @param options - Optional validation options, as for `validateDocument`
/// @returns `{ package, validation, document }`.
/// @throws Where `validateDocument` throws.
#[napi(
    js_name = "validateOpl",
    ts_args_type = "input: DocumentInput, options?: DocumentValidateOptions | undefined | null",
    ts_return_type = "ValidationResult"
)]
pub fn validate_opl_js(
    input: serde_json::Value,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    document(input, Some(DocumentKind::Opl), options.as_ref())
}

/// `validateDocument` for a Sidecar Composition Map: a document with another
/// root element is validated as one too (a `DocumentTypeMismatch` finding says
/// what it is).
///
/// @param input - The XML text, or `{ path }` of the file
/// @param options - Optional validation options, as for `validateDocument`
/// @returns `{ package, validation, document }`.
/// @throws Where `validateDocument` throws.
#[napi(
    js_name = "validateScm",
    ts_args_type = "input: DocumentInput, options?: DocumentValidateOptions | undefined | null",
    ts_return_type = "ValidationResult"
)]
pub fn validate_scm_js(
    input: serde_json::Value,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    document(input, Some(DocumentKind::Scm), options.as_ref())
}

/// Validate a timed text (TTML, IMSC) document on its own, not in a Timed
/// Text Track File: it gets the checks a Track File's document gets under
/// the ST 2067-2 edition that cites its IMSC version, with the same rule
/// codes, except those that need the Track File (a `PackageChecksNotRun`
/// notice lists them). Given `{ path }`, the images it references are read
/// from its folder (never outside it); given its text, they are not
/// checked, and the result says so.
///
/// @param input - The document's text, or `{ path }` of its file
/// @param options - Optional validation options, as for `validateDocument`, and `imsc` (`"1.0"` or `"1.1"`) and `imscProfile` (`"text"` or `"image"`); without them the document's own profile signalling is read
/// @returns `{ package, validation, document, timedText }`.
/// @throws Where `validateDocument` throws.
#[napi(
    js_name = "validateTimedText",
    ts_args_type = "input: DocumentInput, options?: DocumentValidateOptions | undefined | null",
    ts_return_type = "ValidationResult"
)]
pub fn validate_timed_text_js(
    input: serde_json::Value,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    document(input, Some(DocumentKind::TimedText), options.as_ref())
}

/// Validate the document `input` (XML text or `{ path }`) as `kind`
/// (`None`: told by its root element). A timed text document read from a
/// path has its images read from its folder.
fn document(
    input: serde_json::Value,
    kind: Option<DocumentKind>,
    options: Option<&serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    let options = options_for(options, OptionScope::Document)?;
    let (name, xml, folder) = match input {
        serde_json::Value::String(xml) => (None, xml, None),
        serde_json::Value::Object(obj) if obj.len() == 1 && obj.contains_key("path") => {
            let path = obj["path"].as_str().ok_or_else(|| {
                napi::Error::from_reason("input.path must be a string".to_string())
            })?;
            let folder = std::path::Path::new(path)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(std::path::Path::new("."))
                .to_path_buf();
            (Some(file_name(path)), read_document(path)?, Some(folder))
        }
        _ => {
            return Err(napi::Error::from_reason(
                "input must be the XML text of a document (a string) or { path }".to_string(),
            ))
        }
    };
    let kind_of = kind.or_else(|| imferno_core::package::detect_document(&xml));
    timed_text_options_apply(kind_of, &options).map_err(napi::Error::from_reason)?;
    if kind_of == Some(DocumentKind::TimedText) {
        let mut images = folder.map(imferno_core::mxf::ttml_standalone::DirImages::new);
        return to_json(&imferno_core::package::validate_timed_text(
            name.as_deref(),
            &xml,
            images
                .as_mut()
                .map(|i| i as &mut dyn imferno_core::mxf::ttml_standalone::ImageFiles),
            &options,
        ));
    }
    to_json(&validate_document_named(
        name.as_deref(),
        &xml,
        kind,
        &options,
    ))
}

/// `imsc` and `imscProfile` apply to a timed text document only, as the
/// CLI's `--imsc` and `--imsc-profile` do: an error for a document of
/// another type (`kind`, given or told from its root element), or of none.
fn timed_text_options_apply(
    kind: Option<DocumentKind>,
    options: &ValidationOptions,
) -> Result<(), String> {
    if kind == Some(DocumentKind::TimedText)
        || (options.imsc.is_none() && options.imsc_profile.is_none())
    {
        return Ok(());
    }
    Err(format!(
        "options imsc and imscProfile apply to a timed text document, but this document is {}",
        kind.map_or_else(
            || "no IMF document imferno knows".to_string(),
            DocumentKind::a_title
        )
    ))
}

/// The file name of `path`, as the findings name the document.
fn file_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

/// The text of the document file at `path`: at most
/// `imferno_core::storage::fs::MAX_XML_LEN` bytes of UTF-8 (a larger file
/// is no XML document, and is not read whole).
fn read_document(path: &str) -> napi::Result<String> {
    use std::io::Read;
    const MAX: u64 = imferno_core::storage::fs::MAX_XML_LEN;
    let fail = |e: std::io::Error| napi::Error::from_reason(format!("Failed to read {path}: {e}"));
    let file = std::fs::File::open(path).map_err(fail)?;
    let mut bytes = Vec::new();
    file.take(MAX + 1).read_to_end(&mut bytes).map_err(fail)?;
    if bytes.len() as u64 > MAX {
        return Err(napi::Error::from_reason(format!(
            "{path} is not an XML document: it is larger than {} MiB",
            MAX >> 20
        )));
    }
    let not_utf8 = || {
        napi::Error::from_reason(format!(
            "{path} is not a UTF-8 XML document (validate its package to have its encoding \
             checked)"
        ))
    };
    // A NUL byte is UTF-8, but no XML document has one: the text is UTF-16
    // without a byte order mark, or no text at all.
    if bytes.contains(&0) {
        return Err(not_utf8());
    }
    String::from_utf8(bytes).map_err(|_| not_utf8())
}

// =============================================================================
// Packages: one implementation for the sync and async variants
// =============================================================================

/// What `validatePackage` validates; `run` does the work for both its
/// variants.
#[derive(Clone, Debug)]
pub enum Job {
    /// The XML files in memory.
    Files(HashMap<String, String>),
    /// A package directory.
    Path(String),
    /// A URI (`file://`, a bare path, `s3://`).
    Uri(String),
}

impl Job {
    /// The job of a `validatePackage` input: `{ path }`, `{ uri }` (one
    /// string key), or a file map (every value a string).
    fn from_input(input: serde_json::Value) -> napi::Result<Self> {
        let invalid = || {
            napi::Error::from_reason(
                "input must be the package's XML files (an object of file name to XML text), \
                 { path } or { uri }"
                    .to_string(),
            )
        };
        let serde_json::Value::Object(obj) = input else {
            return Err(invalid());
        };
        if obj.len() == 1 {
            if let Some((key, value)) = obj.iter().next() {
                let target = || {
                    value.as_str().map(str::to_string).ok_or_else(|| {
                        napi::Error::from_reason(format!("input.{key} must be a string"))
                    })
                };
                match key.as_str() {
                    "path" => return Ok(Job::Path(target()?)),
                    "uri" => return Ok(Job::Uri(target()?)),
                    _ => {}
                }
            }
        }
        obj.into_iter()
            .map(|(k, v)| match v {
                serde_json::Value::String(s) => Ok((k, s)),
                _ => Err(invalid()),
            })
            .collect::<napi::Result<HashMap<_, _>>>()
            .map(Job::Files)
    }

    fn run(self, options: Option<&serde_json::Value>) -> napi::Result<serde_json::Value> {
        let (options, files) = match self {
            // In-memory XML: the parser turns the disk checks off (no disk).
            Job::Files(files) => {
                let opts = options_for(options, OptionScope::InMemory)?;
                return to_json(&validate_package(files, &opts));
            }
            Job::Path(path) => {
                let opts = options_for(options, OptionScope::Path)?;
                let files = imferno_core::package::read_dir(PathBuf::from(&path)).map_err(|e| {
                    napi::Error::from_reason(format!("Failed to read directory: {}", e))
                })?;
                (opts, files)
            }
            Job::Uri(uri) => {
                let opts = options_for(options, OptionScope::Uri)?;
                let files = read_uri(&uri, credentials(options)?.as_ref())?;
                (opts, files)
            }
        };
        let progress = Arc::new(HashProgressTracker::new());
        let result = runtime()?.block_on(validate_package_parallel(
            files,
            &options,
            HASH_CONCURRENCY,
            progress,
        ));
        to_json(&result)
    }
}

/// A [`Job`] for the libuv thread pool (`validatePackageAsync`). Errors,
/// invalid options included, reject the Promise.
pub struct JobTask {
    job: Job,
    options: Option<serde_json::Value>,
}

impl napi::Task for JobTask {
    type Output = serde_json::Value;
    type JsValue = Json;

    fn compute(&mut self) -> napi::Result<Self::Output> {
        self.job.clone().run(self.options.as_ref())
    }

    fn resolve(&mut self, _env: napi::Env, output: Self::Output) -> napi::Result<Self::JsValue> {
        Ok(Json(output))
    }
}

/// A JSON value as a Promise result (`serde_json::Value` is no `TypeName`).
pub struct Json(serde_json::Value);

impl napi::bindgen_prelude::TypeName for Json {
    fn type_name() -> &'static str {
        "Object"
    }

    fn value_type() -> napi::ValueType {
        napi::ValueType::Object
    }
}

impl napi::bindgen_prelude::ToNapiValue for Json {
    unsafe fn to_napi_value(
        env: napi::sys::napi_env,
        val: Self,
    ) -> napi::Result<napi::sys::napi_value> {
        // SAFETY: forwards the caller's env to serde_json::Value's impl.
        unsafe { serde_json::Value::to_napi_value(env, val.0) }
    }
}

/// The tokio runtime the parallel hash pass runs on, shared by every call.
fn runtime() -> napi::Result<&'static tokio::runtime::Runtime> {
    static RUNTIME: OnceLock<std::result::Result<tokio::runtime::Runtime, String>> =
        OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(|e| napi::Error::from_reason(format!("Failed to start the hash runtime: {e}")))
}

/// `value` with the JS field names (camelCase; see `imferno_core::js_keys`).
fn to_json<T: serde::Serialize>(value: &T) -> napi::Result<serde_json::Value> {
    imferno_core::js_keys::to_js_json(value)
        .map_err(|e| napi::Error::from_reason(format!("Serialization error: {}", e)))
}

fn read_uri(
    uri: &str,
    credentials: Option<&S3CredentialsInput>,
) -> napi::Result<HashMap<String, String>> {
    use imferno_core::package::read_xml_files;
    use imferno_core::storage::fs::FsStorage;
    use imferno_core::storage::{Scheme, StorageUri};

    let parsed = StorageUri::parse(uri)
        .map_err(|e| napi::Error::from_reason(format!("Invalid URI: {}", e)))?;

    match parsed.scheme {
        Scheme::File => {
            // credentials are silently ignored for fs:// URIs.
            let _ = credentials;
            if std::path::Path::new(&parsed.path).is_file() {
                return Err(napi::Error::from_reason(format!(
                    "{uri} names a file, but a URI is validated as a package (a directory). To \
                     validate one document, pass {{ path: '{}' }} to validateDocument",
                    parsed.path
                )));
            }
            let storage = FsStorage::new();
            read_xml_files(&parsed, &storage)
                .map_err(|e| napi::Error::from_reason(format!("Failed to read URI: {}", e)))
        }
        Scheme::S3 => {
            #[cfg(feature = "aws-s3")]
            {
                let storage = match credentials {
                    Some(c) => imferno_core::storage::s3::S3Storage::from_explicit_creds(
                        c.access_key_id.clone(),
                        c.secret_access_key.clone(),
                        c.session_token.clone(),
                        c.region.clone(),
                        c.endpoint.clone(),
                    )
                    .map_err(|e| napi::Error::from_reason(format!("S3 init: {}", e)))?,
                    None => imferno_core::storage::s3::S3Storage::from_default()
                        .map_err(|e| napi::Error::from_reason(format!("S3 init: {}", e)))?,
                };
                read_xml_files(&parsed, &storage)
                    .map_err(|e| napi::Error::from_reason(format!("Failed to read S3 URI: {}", e)))
            }
            #[cfg(not(feature = "aws-s3"))]
            {
                let _ = credentials;
                Err(napi::Error::from_reason(
                    "s3:// URIs require building imferno-napi with the aws-s3 feature".to_string(),
                ))
            }
        }
    }
}

// =============================================================================
// Internal helpers
// =============================================================================

#[derive(Clone, Debug)]
#[cfg_attr(not(feature = "aws-s3"), allow(dead_code))]
struct S3CredentialsInput {
    access_key_id: String,
    secret_access_key: String,
    session_token: Option<String>,
    region: Option<String>,
    endpoint: Option<String>,
}

/// Parse the options object with the parser the WASM binding shares
/// (`imferno_core::package::parse_binding_options`): wrong types and unknown
/// keys are errors, never silently ignored.
fn options_for(
    options: Option<&serde_json::Value>,
    scope: OptionScope,
) -> napi::Result<ValidationOptions> {
    parse_binding_options(options, scope).map_err(napi::Error::from_reason)
}

/// Optional explicit S3 credentials (`credentials`, URI entry points only;
/// ignored for filesystem URIs).
fn credentials(options: Option<&serde_json::Value>) -> napi::Result<Option<S3CredentialsInput>> {
    match options.and_then(|o| o.get("credentials")) {
        None => Ok(None),
        Some(v) if v.is_null() => Ok(None),
        Some(v) => parse_s3_credentials(v).map(Some),
    }
}

fn parse_s3_credentials(value: &serde_json::Value) -> napi::Result<S3CredentialsInput> {
    let access_key_id = value
        .get("accessKeyId")
        .and_then(|v| v.as_str())
        .ok_or_else(|| napi::Error::from_reason("credentials.accessKeyId is required".to_string()))?
        .to_string();
    let secret_access_key = value
        .get("secretAccessKey")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            napi::Error::from_reason("credentials.secretAccessKey is required".to_string())
        })?
        .to_string();
    let session_token = value
        .get("sessionToken")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let region = value
        .get("region")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let endpoint = value
        .get("endpoint")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    Ok(S3CredentialsInput {
        access_key_id,
        secret_access_key,
        session_token,
        region,
        endpoint,
    })
}
