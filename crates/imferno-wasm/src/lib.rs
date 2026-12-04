//! IMF WASM — WebAssembly bindings for imferno.
//!
//! ## v2 API
//!
//! The WASM module exposes two main functions:
//!
//! - [`build_report`] — parse and validate an IMF package from in-memory files.
//! - [`format_report_js`] — render a `ValidationResult` (or legacy `ImfReport`) as text.

use imferno_core::diagnostics::rules::RulesConfig;
#[allow(deprecated)]
use imferno_core::package::{
    build_report, format_json_report, parse_binding_options, validate as validate_package, Imferno,
    OptionScope, ValidationOptions,
};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn log(s: &str);
}

macro_rules! console_log {
    ($($t:tt)*) => (log(&format_args!($($t)*).to_string()))
}

/// Initialize the WASM module
#[wasm_bindgen(js_name = "init")]
pub fn init() {
    console_log!("IMF WASM parser initialized");
}

/// Get library version
#[wasm_bindgen(js_name = "getVersion")]
pub fn get_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

// =============================================================================
// BUILD REPORT — structured ImfReport (package + validation + CPL analysis)
// =============================================================================

/// Build a structured report from an IMF package.
///
/// Pass all XML files as a plain JS object where each key is the filename
/// and each value is the file's text content.
///
/// Returns an `ImfReport` containing package metadata, CPL analysis, and
/// validation results. This is the same JSON that the CLI `export` command produces.
///
/// Options (all optional):
/// - `coreSpec`: `"auto"` | `"v2013"` | `"v2016"` | `"v2020"` (ST 2067-2; a
///   pin also pins the editions it cites: ST 2067-3, ST 2067-201, ST 377-1/-4)
/// - `cplSpec`: `"auto"` | `"v2013"` | `"v2016"` | `"v2020"` (ST 2067-3; wins
///   over the edition `coreSpec` implies)
/// - `iabSpec`: `"auto"` | `"v2019"` | `"v2021"` | `"v2026"` (ST 2067-201; wins
///   over the edition `coreSpec` implies)
/// - `app2eSpec`: `"auto"` | `"none"` | `"v2014"` | `"v2016"` | `"v2020"` | `"v2023"` | `"v2026"`
/// - `rules`: ESLint-style rules configuration object
#[allow(deprecated)]
#[wasm_bindgen(js_name = "buildReport")]
pub fn build_report_js(
    #[wasm_bindgen(js_name = "files")] files_js: JsValue,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    let files: std::collections::HashMap<String, String> = serde_wasm_bindgen::from_value(files_js)
        .map_err(|e| JsValue::from_str(&format!("Invalid files argument: {}", e)))?;

    let options = parse_options(&options_js)?;

    let package = Imferno::parse(files)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse IMF package: {}", e)))?;

    let report = build_report(&package, &options, None).map_err(|e| JsValue::from_str(&e))?;

    to_js_value(&report)
}

// =============================================================================
// FORMAT REPORT — pretty-print an ImfReport as a human-readable string
// =============================================================================

/// Format a validation result as a human-readable string.
///
/// Pass the object returned by `validate()`, or (legacy) by `buildReport()`.
#[wasm_bindgen(js_name = "formatReport")]
pub fn format_report_js(
    #[wasm_bindgen(js_name = "report")] report_js: JsValue,
) -> Result<String, JsValue> {
    let value: serde_json::Value = serde_wasm_bindgen::from_value(report_js)
        .map_err(|e| JsValue::from_str(&format!("Invalid report: {}", e)))?;
    format_json_report(value).map_err(|e| JsValue::from_str(&e))
}

// =============================================================================
// SARIF + rule catalogue
// =============================================================================

/// Convert a validation result (or its `validation` report) to a SARIF 2.1.0 log.
#[wasm_bindgen(js_name = "toSarif")]
pub fn to_sarif_js(
    #[wasm_bindgen(js_name = "report")] report_js: JsValue,
) -> Result<JsValue, JsValue> {
    let value: serde_json::Value = serde_wasm_bindgen::from_value(report_js)
        .map_err(|e| JsValue::from_str(&format!("Invalid report: {}", e)))?;
    let log =
        imferno_core::diagnostics::sarif_from_json(value).map_err(|e| JsValue::from_str(&e))?;
    to_js_value(&log)
}

/// The rule catalogue: one entry per rule with its per-edition table.
#[wasm_bindgen(js_name = "listRules")]
pub fn list_rules_js() -> Result<JsValue, JsValue> {
    to_js_value(&imferno_core::catalogue::rule_infos())
}

// =============================================================================
// RULES CONFIG FILE — the file `imferno validate --rules-config` takes
// =============================================================================

/// Read a rules config file (JSON text) with the CLI's parser. Every key
/// must select a rule, edition or spec of the catalogue. Returns the rules
/// object (key to severity); throws a readable message naming each bad key.
#[wasm_bindgen(js_name = "parseRulesConfig")]
pub fn parse_rules_config_js(text: &str) -> Result<JsValue, JsValue> {
    let rules = RulesConfig::from_json_checked(text).map_err(|e| JsValue::from_str(&e))?;
    to_js_value(&rules)
}

/// Write a rules object (key to severity) as a rules config file: the text
/// `imferno validate --rules-config <file>` reads back unchanged.
#[wasm_bindgen(js_name = "formatRulesConfig")]
pub fn format_rules_config_js(
    #[wasm_bindgen(js_name = "rules")] rules_js: JsValue,
) -> Result<String, JsValue> {
    let value: serde_json::Value = serde_wasm_bindgen::from_value(rules_js)
        .map_err(|e| JsValue::from_str(&format!("Invalid rules argument: {e}")))?;
    let rules = RulesConfig::from_json(&value.to_string()).map_err(|e| JsValue::from_str(&e))?;
    Ok(rules.to_json())
}

// =============================================================================
// PARSE PACKAGE — full serialized Imferno struct
// =============================================================================

/// Parse an IMF package from in-memory files, returning the full parsed package.
///
/// Unlike `buildReport` which returns a summary, this returns the complete
/// `Imferno` struct with all essence descriptors, locales, content versions, etc.
#[wasm_bindgen(js_name = "parsePackage")]
pub fn parse_package_js(
    #[wasm_bindgen(js_name = "files")] files_js: JsValue,
) -> Result<JsValue, JsValue> {
    let files: std::collections::HashMap<String, String> = serde_wasm_bindgen::from_value(files_js)
        .map_err(|e| JsValue::from_str(&format!("Invalid files argument: {}", e)))?;

    let package = Imferno::parse(files)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse IMF package: {}", e)))?;

    to_js_value(&package)
}

// =============================================================================
// VALIDATE — parse + validate, returns { package, validation }
// =============================================================================

/// Parse and validate an IMF package in one call.
///
/// Returns `{ package, validation }` where `package` is the full `Imferno`
/// struct and `validation` is the `ValidationReport` with all findings.
/// Only the XML is checked: the MXF Track Files are not read, so the report
/// carries an `IMFERNO:Package/DiskChecksNotRun` notice and is not fully
/// validated (`validatePackageFiles` reads them).
///
/// This is the recommended entry point.
#[wasm_bindgen(js_name = "validate")]
pub fn validate_js(
    #[wasm_bindgen(js_name = "files")] files_js: JsValue,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    let files: std::collections::HashMap<String, String> = serde_wasm_bindgen::from_value(files_js)
        .map_err(|e| JsValue::from_str(&format!("Invalid files argument: {}", e)))?;

    let options = parse_options(&options_js)?;

    let result = validate_package(files, &options);
    to_js_value(&result)
}

// =============================================================================
// VALIDATE PACKAGE FILES — XML plus random access to every package file
// =============================================================================

#[cfg(feature = "mxf")]
/// A package file the caller reads by random access: its size and a
/// synchronous `read(offset, length)` returning a `Uint8Array` (in a
/// browser worker: `FileReaderSync` over `file.slice(offset, offset +
/// length)`).
struct JsFile {
    size: u64,
    read: js_sys::Function,
}

#[cfg(feature = "mxf")]
impl imferno_core::storage::package_files::RandomAccessFile for JsFile {
    fn len(&self) -> u64 {
        self.size
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        let out = self
            .read
            .call2(
                &JsValue::NULL,
                &JsValue::from_f64(offset as f64),
                &JsValue::from_f64(buf.len() as f64),
            )
            .map_err(|e| std::io::Error::other(js_error(&e)))?;
        let bytes = out
            .dyn_into::<js_sys::Uint8Array>()
            .map_err(|_| std::io::Error::other("read() did not return a Uint8Array"))?;
        let n = bytes.length() as usize;
        if n > buf.len() {
            return Err(std::io::Error::other(
                "read() returned more bytes than asked",
            ));
        }
        bytes.copy_to(&mut buf[..n]);
        Ok(n)
    }
}

#[cfg(feature = "mxf")]
fn js_error(e: &JsValue) -> String {
    e.as_string()
        .or_else(|| {
            e.dyn_ref::<js_sys::Error>()
                .map(|e| String::from(e.message()))
        })
        .unwrap_or_else(|| "read() failed".into())
}

#[cfg(feature = "mxf")]
/// A file map key as the absolute path the validator uses for it.
fn absolute(key: &str) -> String {
    if key.starts_with('/') {
        key.to_string()
    } else {
        format!("/{key}")
    }
}

#[cfg(feature = "mxf")]
/// Parse and validate an IMF package whose files the caller reads by
/// random access, as the CLI validates a package folder: the XML as
/// `validate` takes it, plus every file of the package (XML and MXF) as
/// `{ size, read(offset, length) }`, so asset presence and size, the MXF
/// checks and (unless `skipHashes`) the hashes run. The MXF checks read
/// only the parts of each file they need (partition packs, header
/// metadata, index tables, Random Index Pack), at most 64 MiB of a file;
/// hashing reads every file whole, in chunks. File names are paths
/// relative to one folder (`MyPackage/ASSETMAP.xml`), the same in both
/// maps.
///
/// Options: those of `validate`, plus `skipHashes` and `skipDiskChecks`.
/// Returns `{ package, validation, reads, mxf, mxfErrors }`; `reads` gives
/// per file the bytes and reads the checks made and the bytes hashed; `mxf`
/// the outline of each MXF Track File the checks read (partitions, header
/// metadata, index tables, essence, Random Index Pack), built from what
/// they read: what they did not read is marked as not read. An outline
/// that cannot be handed over is left out, its reason in `mxfErrors`.
#[wasm_bindgen(js_name = "validatePackageFiles")]
pub fn validate_package_files_js(
    #[wasm_bindgen(js_name = "xml")] xml_js: JsValue,
    #[wasm_bindgen(js_name = "files")] files_js: JsValue,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    use imferno_core::storage::package_files::{with_package_files, PackageFiles};

    let xml: std::collections::HashMap<String, String> = serde_wasm_bindgen::from_value(xml_js)
        .map_err(|e| JsValue::from_str(&format!("Invalid xml argument: {e}")))?;
    let xml = xml.into_iter().map(|(k, v)| (absolute(&k), v)).collect();
    let options = parse_path_options(&options_js)?;

    let files_obj = files_js
        .dyn_ref::<js_sys::Object>()
        .ok_or_else(|| JsValue::from_str("Invalid files argument: expected an object"))?;
    let mut files = PackageFiles::new();
    for entry in js_sys::Object::entries(files_obj).iter() {
        let entry = js_sys::Array::from(&entry);
        let name = entry.get(0).as_string().unwrap_or_default();
        let file = entry.get(1);
        let size = js_sys::Reflect::get(&file, &"size".into())?
            .as_f64()
            .filter(|s| *s >= 0.0 && s.fract() == 0.0 && *s <= 9_007_199_254_740_991.0)
            .ok_or_else(|| {
                JsValue::from_str(&format!("files['{name}'].size: expected a byte count"))
            })?;
        let read = js_sys::Reflect::get(&file, &"read".into())?
            .dyn_into::<js_sys::Function>()
            .map_err(|_| {
                JsValue::from_str(&format!("files['{name}'].read: expected a function"))
            })?;
        files.insert(
            absolute(&name),
            Box::new(JsFile {
                size: size as u64,
                read,
            }),
        );
    }

    let ((result, outlines), stats) = with_package_files(files, || {
        imferno_core::mxf::outline::collect(|| validate_package(xml, &options))
    });
    let out = to_js_value(&result)?;
    let reads = js_sys::Object::new();
    for (path, s) in stats {
        let o = js_sys::Object::new();
        js_sys::Reflect::set(&o, &"bytes".into(), &(s.bytes as f64).into())?;
        js_sys::Reflect::set(&o, &"reads".into(), &(s.reads as f64).into())?;
        js_sys::Reflect::set(&o, &"hashed".into(), &(s.streamed as f64).into())?;
        js_sys::Reflect::set(&o, &"limited".into(), &s.limited.into())?;
        let key = path.to_string_lossy();
        let key = key.strip_prefix('/').unwrap_or(&key);
        js_sys::Reflect::set(&reads, &key.into(), &o)?;
    }
    js_sys::Reflect::set(&out, &"reads".into(), &reads)?;
    // An outline that cannot be handed over is left out (and said so in
    // `mxfErrors`): it never costs the findings.
    let mxf = js_sys::Object::new();
    let mxf_errors = js_sys::Object::new();
    for (path, outline) in outlines {
        let key = path.to_string_lossy();
        let key = key.strip_prefix('/').unwrap_or(&key);
        match to_js_value(&outline) {
            Ok(v) => {
                js_sys::Reflect::set(&mxf, &key.into(), &v)?;
            }
            Err(e) => {
                let e = e.as_string().unwrap_or_default();
                web_sys::console::warn_1(&format!("imferno: no outline for {key}: {e}").into());
                js_sys::Reflect::set(&mxf_errors, &key.into(), &e.into())?;
            }
        }
    }
    js_sys::Reflect::set(&out, &"mxf".into(), &mxf)?;
    js_sys::Reflect::set(&out, &"mxfErrors".into(), &mxf_errors)?;
    Ok(out)
}

// =============================================================================
// Internal helpers
// =============================================================================

/// Serialize a value to a plain JS object (not a Map), with the JS field
/// names (camelCase; see `imferno_core::js_keys`).
fn to_js_value<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    let serializer = serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true);
    value
        .serialize(imferno_core::js_keys::JsKeys::new(&serializer))
        .map_err(|e| JsValue::from_str(&format!("Serialization error: {}", e)))
}

#[cfg(feature = "mxf")]
/// The options of `validatePackageFiles`: those of a package folder.
fn parse_path_options(options_js: &JsValue) -> Result<ValidationOptions, JsValue> {
    let opts: Option<serde_json::Value> = if options_js.is_null() || options_js.is_undefined() {
        None
    } else {
        Some(
            serde_wasm_bindgen::from_value(options_js.clone())
                .map_err(|e| JsValue::from_str(&format!("Invalid options argument: {e}")))?,
        )
    };
    parse_binding_options(opts.as_ref(), OptionScope::Path).map_err(|e| JsValue::from_str(&e))
}

/// Parse the options object with the parser the Node binding shares
/// (`imferno_core::package::parse_binding_options`): wrong types and unknown
/// keys are errors, never silently ignored. WASM has no disk, so only the
/// in-memory keys are accepted.
fn parse_options(options_js: &JsValue) -> Result<ValidationOptions, JsValue> {
    if options_js.is_null() || options_js.is_undefined() {
        return parse_binding_options(None, OptionScope::InMemory)
            .map_err(|e| JsValue::from_str(&e));
    }
    let opts: serde_json::Value = serde_wasm_bindgen::from_value(options_js.clone())
        .map_err(|e| JsValue::from_str(&format!("Invalid options argument: {}", e)))?;
    parse_binding_options(Some(&opts), OptionScope::InMemory).map_err(|e| JsValue::from_str(&e))
}
