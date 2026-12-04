//! Native Node.js bindings for imferno — SMPTE ST 2067 IMF validator.
//!
//! Provides `buildReport` / `buildReportFromPath` / `buildReportFromUri`,
//! `validate` / `validatePath` / `validateUri`, `formatReport`, and `getVersion`.
//! The entry points that read a package from disk hash its assets in parallel
//! (like the CLI) and have `…Async` variants that run on the libuv thread pool
//! and return a Promise, so a large package does not block the event loop.
//!
//! Platform binaries are published to npm under the `@imferno/node-<platform>`
//! scope (e.g. `@imferno/node-darwin-arm64`); the wrapper at `@imferno/node`
//! resolves the right one at runtime via `optionalDependencies`. The CLI's
//! prebuilt platform packages live under `@imferno/<platform>` (no `node-`
//! prefix) — separate namespace, no collision.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

#[allow(deprecated)]
use imferno_core::package::{
    build_report, build_report_parallel, format_json_report, parse_binding_options,
    validate as validate_package, validate_parallel, HashProgressTracker, Imferno, OptionScope,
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

/// Returns the imferno library version string.
#[napi(js_name = "getVersion")]
pub fn get_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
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
// Build report (string-based) — DEPRECATED, use validate() instead
// =============================================================================

/// Validate an IMF package from in-memory XML strings, returning the legacy
/// `ImfReport` summary. Prefer `validate` for new code.
///
/// Disk checks are always skipped (there is no package on disk): the MXF
/// Track Files are not read, so the result carries an
/// `IMFERNO:Package/DiskChecksNotRun` notice and `isFullyValidated` is false.
///
/// @param files - A map of filename to XML content (e.g. `{ "ASSETMAP.xml": "..." }`)
/// @param options - Optional validation options (`coreSpec`, `cplSpec`, `iabSpec`, `app2eSpec`, `rules`, `aggregateRepeats`)
/// @returns An `ImfReport` with `package`, `cpls`, and `validation` fields.
/// @throws If the package cannot be parsed or the options are invalid.
#[allow(deprecated)]
#[napi(
    js_name = "buildReport",
    ts_args_type = "files: Record<string, string>, options?: ValidateOptions | undefined | null",
    ts_return_type = "ImfReport"
)]
pub fn build_report_js(
    files: HashMap<String, String>,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    // In-memory XML: the parser turns the disk checks off (no disk).
    let validation_options = options_for(options.as_ref(), OptionScope::InMemory)?;

    let package = Imferno::parse(files)
        .map_err(|e| napi::Error::from_reason(format!("Failed to parse IMF package: {}", e)))?;

    let report =
        build_report(&package, &validation_options, None).map_err(napi::Error::from_reason)?;

    to_json(&report)
}

// =============================================================================
// Build report (path-based) — DEPRECATED, use validatePath() instead
// =============================================================================

/// Validate an IMF package directory on disk, returning the legacy
/// `ImfReport` summary. Prefer `validatePath` for new code.
///
/// Hashes the assets in parallel and blocks until done; see
/// `buildReportFromPathAsync`.
///
/// @param path - Path to the IMP directory
/// @param options - Optional validation options (`coreSpec`, `cplSpec`, `iabSpec`, `app2eSpec`, `skipDiskChecks`, `skipHashes`, `rules`, `aggregateRepeats`)
/// @returns An `ImfReport` with `package`, `cpls`, and `validation` fields.
/// @throws If the directory cannot be read, the package cannot be parsed, or the options are invalid.
#[napi(
    js_name = "buildReportFromPath",
    ts_args_type = "path: string, options?: PathValidateOptions | undefined | null",
    ts_return_type = "ImfReport"
)]
pub fn build_report_from_path(
    path: String,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    Job::BuildReportFromPath.run(&path, options.as_ref())
}

/// `buildReportFromPath` on the libuv thread pool: the event loop keeps
/// running while the assets are hashed.
///
/// @param path - Path to the IMP directory
/// @param options - Optional validation options, as for `buildReportFromPath`
/// @returns A Promise of the `ImfReport`; rejects where `buildReportFromPath` throws.
#[napi(
    js_name = "buildReportFromPathAsync",
    ts_args_type = "path: string, options?: PathValidateOptions | undefined | null",
    ts_return_type = "Promise<ImfReport>"
)]
pub fn build_report_from_path_async(
    path: String,
    options: Option<serde_json::Value>,
) -> AsyncTask<JobTask> {
    JobTask::new(Job::BuildReportFromPath, path, options)
}

// =============================================================================
// Format report — pretty-print an ImfReport as a human-readable string
// =============================================================================

/// Pretty-print a validation result as a human-readable string.
///
/// @param report - The object returned by `validate*`, or (legacy) by `buildReport*`
/// @returns A formatted plain-text report.
/// @throws If `report` is neither a `ValidationResult` nor an `ImfReport`.
#[napi(
    js_name = "formatReport",
    ts_args_type = "report: ValidationResult | ImfReport"
)]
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
/// @param report - The object returned by `validate*` (or its `validation`)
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
// VALIDATE — parse + validate, returns { package, validation }
// =============================================================================

/// Parse and validate an IMF package from in-memory XML strings. This is the
/// recommended entry point.
///
/// Parse failures are reported as findings in `validation`, not thrown.
/// Disk checks are always skipped (there is no package on disk): the MXF
/// Track Files are not read, so the result carries an
/// `IMFERNO:Package/DiskChecksNotRun` notice and `isFullyValidated` is false.
///
/// @param files - A map of filename to XML content
/// @param options - Optional validation options
/// @returns `{ package, validation }` — the full parsed package and all findings.
/// @throws Only if the options are invalid (wrong type, unknown key).
#[napi(
    js_name = "validate",
    ts_args_type = "files: Record<string, string>, options?: ValidateOptions | undefined | null",
    ts_return_type = "ValidationResult"
)]
pub fn validate_js(
    files: HashMap<String, String>,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    // In-memory XML: the parser turns the disk checks off (no disk).
    let validation_options = options_for(options.as_ref(), OptionScope::InMemory)?;

    let result = validate_package(files, &validation_options);
    to_json(&result)
}

/// Parse and validate an IMF package directory on disk.
///
/// Like the CLI, checks every asset's presence and size and hashes it against
/// its Packing List `<Hash>` unless `skipHashes` (or `skipDiskChecks`) is set.
/// Hashing reads every asset (several at a time) and blocks until done; use
/// `validatePathAsync` to keep the event loop running.
///
/// @param path - Path to the IMP directory
/// @param options - Optional validation options
/// @returns `{ package, validation }` — the full parsed package and all findings.
/// @throws If the directory cannot be read or the options are invalid
///   (wrong type, unknown key).
#[napi(
    js_name = "validatePath",
    ts_args_type = "path: string, options?: PathValidateOptions | undefined | null",
    ts_return_type = "ValidationResult"
)]
pub fn validate_path_js(
    path: String,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    Job::ValidatePath.run(&path, options.as_ref())
}

/// `validatePath` on the libuv thread pool: the event loop keeps running
/// while the assets are hashed. Same result as `validatePath`.
///
/// @param path - Path to the IMP directory
/// @param options - Optional validation options, as for `validatePath`
/// @returns A Promise of `{ package, validation }`; rejects where `validatePath` throws.
#[napi(
    js_name = "validatePathAsync",
    ts_args_type = "path: string, options?: PathValidateOptions | undefined | null",
    ts_return_type = "Promise<ValidationResult>"
)]
pub fn validate_path_async(path: String, options: Option<serde_json::Value>) -> AsyncTask<JobTask> {
    JobTask::new(Job::ValidatePath, path, options)
}

// =============================================================================
// URI-based variants (file://, s3://, bare paths)
// =============================================================================

/// Build the legacy `ImfReport` summary from a URI. Accepts the same URI forms
/// as `validateUri`; prefer `validateUri` for new code.
///
/// @param uri - Path or URI to the IMP
/// @param options - Optional validation options
/// @returns An `ImfReport` with `package`, `cpls`, and `validation` fields.
/// @throws If the URI cannot be read, the package cannot be parsed, or the options are invalid.
#[napi(
    js_name = "buildReportFromUri",
    ts_args_type = "uri: string, options?: UriValidateOptions | undefined | null",
    ts_return_type = "ImfReport"
)]
pub fn build_report_from_uri(
    uri: String,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    Job::BuildReportFromUri.run(&uri, options.as_ref())
}

/// `buildReportFromUri` on the libuv thread pool.
///
/// @param uri - Path or URI to the IMP
/// @param options - Optional validation options, as for `buildReportFromUri`
/// @returns A Promise of the `ImfReport`; rejects where `buildReportFromUri` throws.
#[napi(
    js_name = "buildReportFromUriAsync",
    ts_args_type = "uri: string, options?: UriValidateOptions | undefined | null",
    ts_return_type = "Promise<ImfReport>"
)]
pub fn build_report_from_uri_async(
    uri: String,
    options: Option<serde_json::Value>,
) -> AsyncTask<JobTask> {
    JobTask::new(Job::BuildReportFromUri, uri, options)
}

/// Parse and validate an IMF package from a URI.
///
/// Accepts `file://` URIs, bare filesystem paths, and (when built with the
/// `aws-s3` feature, as the prebuilt npm binaries are) `s3://bucket/prefix/`.
/// Local packages get the disk checks of `validatePath`. An `s3://` package
/// has only its XML read: presence, size and hash checks are not run, the
/// result says so with an `IMFERNO:Package/DiskChecksNotRun` notice, and
/// `isFullyValidated` is false.
///
/// @param uri - Path or URI to the IMP
/// @param options - Optional validation options (plus `credentials` for S3)
/// @returns `{ package, validation }` — the full parsed package and all findings.
/// @throws If the URI cannot be read or the options are invalid.
#[napi(
    js_name = "validateUri",
    ts_args_type = "uri: string, options?: UriValidateOptions | undefined | null",
    ts_return_type = "ValidationResult"
)]
pub fn validate_uri_js(
    uri: String,
    options: Option<serde_json::Value>,
) -> napi::Result<serde_json::Value> {
    Job::ValidateUri.run(&uri, options.as_ref())
}

/// `validateUri` on the libuv thread pool: the event loop keeps running
/// while the package is read and its assets are hashed. Same result as
/// `validateUri`.
///
/// @param uri - Path or URI to the IMP
/// @param options - Optional validation options (plus `credentials` for S3)
/// @returns A Promise of `{ package, validation }`; rejects where `validateUri` throws.
#[napi(
    js_name = "validateUriAsync",
    ts_args_type = "uri: string, options?: UriValidateOptions | undefined | null",
    ts_return_type = "Promise<ValidationResult>"
)]
pub fn validate_uri_async(uri: String, options: Option<serde_json::Value>) -> AsyncTask<JobTask> {
    JobTask::new(Job::ValidateUri, uri, options)
}

// =============================================================================
// Disk entry points: one implementation for the sync and async variants
// =============================================================================

/// A disk entry point; `run` does the work for both its variants.
#[derive(Clone, Copy, Debug)]
pub enum Job {
    ValidatePath,
    ValidateUri,
    BuildReportFromPath,
    BuildReportFromUri,
}

impl Job {
    fn run(
        self,
        target: &str,
        options: Option<&serde_json::Value>,
    ) -> napi::Result<serde_json::Value> {
        let (options, files) = match self {
            Job::ValidatePath | Job::BuildReportFromPath => {
                let opts = options_for(options, OptionScope::Path)?;
                let files =
                    imferno_core::package::read_dir(PathBuf::from(target)).map_err(|e| {
                        napi::Error::from_reason(format!("Failed to read directory: {}", e))
                    })?;
                (opts, files)
            }
            Job::ValidateUri | Job::BuildReportFromUri => {
                let opts = options_for(options, OptionScope::Uri)?;
                let files = read_uri(target, credentials(options)?.as_ref())?;
                (opts, files)
            }
        };
        let progress = Arc::new(HashProgressTracker::new());
        match self {
            Job::ValidatePath | Job::ValidateUri => {
                let result = runtime()?.block_on(validate_parallel(
                    files,
                    &options,
                    HASH_CONCURRENCY,
                    progress,
                ));
                to_json(&result)
            }
            Job::BuildReportFromPath | Job::BuildReportFromUri => {
                let package = Imferno::parse(files).map_err(|e| {
                    napi::Error::from_reason(format!("Failed to parse IMF package: {}", e))
                })?;
                #[allow(deprecated)]
                let report = runtime()?
                    .block_on(build_report_parallel(
                        &package,
                        &options,
                        None,
                        HASH_CONCURRENCY,
                        progress,
                    ))
                    .map_err(napi::Error::from_reason)?;
                to_json(&report)
            }
        }
    }
}

/// A [`Job`] for the libuv thread pool (`…Async` entry points). Errors,
/// invalid options included, reject the Promise.
pub struct JobTask {
    job: Job,
    target: String,
    options: Option<serde_json::Value>,
}

impl JobTask {
    fn new(job: Job, target: String, options: Option<serde_json::Value>) -> AsyncTask<Self> {
        AsyncTask::new(Self {
            job,
            target,
            options,
        })
    }
}

impl napi::Task for JobTask {
    type Output = serde_json::Value;
    type JsValue = Json;

    fn compute(&mut self) -> napi::Result<Self::Output> {
        self.job.run(&self.target, self.options.as_ref())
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
