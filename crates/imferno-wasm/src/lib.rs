//! IMF WASM — WebAssembly bindings for imferno.
//!
//! The main functions:
//!
//! - [`validate_package_js`] (`validatePackage`) — parse and validate an IMF
//!   package from its XML, and with its files read by random access.
//! - [`validate_document_js`] (`validateDocument`) and the typed
//!   `validateAssetMap`, `validatePkl`, `validateCpl`, `validateVolIndex`,
//!   `validateOpl`, `validateScm` — validate one document on its own.
//! - [`validate_timed_text_js`] (`validateTimedText`) — validate a timed
//!   text (TTML, IMSC) document on its own, with the images it references.
//! - [`format_report_js`] (`formatReport`) — render a result as text.

use imferno_core::diagnostics::rules::RulesConfig;
use imferno_core::package::{
    format_json_report, parse_binding_options, validate_document_named, validate_package,
    DocumentKind, Imferno, OptionScope, ValidationOptions,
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

/// The version of this package. The publish workflow passes the npm version
/// in `IMFERNO_VERSION` at build time, because it differs from the crate
/// version (beta builds, for one). A local build reports the crate version.
#[wasm_bindgen(js_name = "getVersion")]
pub fn get_version() -> String {
    option_env!("IMFERNO_VERSION")
        .filter(|v| !v.is_empty())
        .unwrap_or(env!("CARGO_PKG_VERSION"))
        .to_string()
}

// =============================================================================
// FORMAT REPORT — pretty-print a ValidationResult as a human-readable string
// =============================================================================

/// Format a validation result as a human-readable string.
///
/// Pass the object `validatePackage`, `validateDocument` or a typed
/// document function returned.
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
/// Returns the complete `Imferno` struct with all essence descriptors,
/// locales, content versions, etc., without validating it.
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
// VALIDATE PACKAGE — parse + validate, returns { package, validation }
// =============================================================================

/// Parse and validate an IMF package. This is the recommended entry point
/// for a package.
///
/// `xml` maps each XML file of the package to its text. Without `files`,
/// only the XML is checked: the MXF Track Files are not read, so the report
/// carries an `IMFERNO:Package/DiskChecksNotRun` notice and is not fully
/// validated. With `files` (every file of the package, read by random
/// access, as `{ size, read(offset, length) }`), the disk and MXF checks run
/// too, as the CLI runs them on a package folder.
///
/// Options: `coreSpec`, `cplSpec`, `iabSpec`, `app2eSpec`, `rules`,
/// `aggregateRepeats`, `with`; with `files` also `skipHashes` and
/// `skipDiskChecks`.
#[wasm_bindgen(js_name = "validatePackage")]
pub fn validate_package_js(
    #[wasm_bindgen(js_name = "xml")] xml_js: JsValue,
    #[wasm_bindgen(js_name = "files")] files_js: JsValue,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    if !(files_js.is_null() || files_js.is_undefined()) {
        return validate_package_files(xml_js, files_js, options_js);
    }
    let xml: std::collections::HashMap<String, String> = serde_wasm_bindgen::from_value(xml_js)
        .map_err(|e| JsValue::from_str(&format!("Invalid xml argument: {}", e)))?;

    let options = parse_options(&options_js)?;

    let result = validate_package(xml, &options);
    to_js_value(&result)
}

#[cfg(not(feature = "mxf"))]
fn validate_package_files(
    _xml_js: JsValue,
    _files_js: JsValue,
    _options_js: JsValue,
) -> Result<JsValue, JsValue> {
    Err(JsValue::from_str(
        "This build of imferno has no MXF checks, so it reads no package files: \
         call validatePackage(xml) without files.",
    ))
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
/// report says so with `IMFERNO:Package/PackageChecksNotRun`
/// (`isFullyValidated` is false). Returns `{ package, validation, document }`:
/// the package holds just that document. A document of no known type is a
/// `ParseError` finding. A typed function validates the document as its
/// type also when the root element is another: a `DocumentTypeMismatch`
/// finding says what it is, and the schema and reader of that type report
/// what is wrong with it.
///
/// Options: `coreSpec`, `cplSpec`, `iabSpec`, `app2eSpec`, `rules`,
/// `aggregateRepeats`.
#[wasm_bindgen(js_name = "validateDocument")]
pub fn validate_document_js(
    #[wasm_bindgen(js_name = "xml")] xml: String,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    document(&xml, None, &options_js)
}

/// `validateDocument` for an Asset Map.
#[wasm_bindgen(js_name = "validateAssetMap")]
pub fn validate_assetmap_js(
    #[wasm_bindgen(js_name = "xml")] xml: String,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    document(&xml, Some(DocumentKind::AssetMap), &options_js)
}

/// `validateDocument` for a Packing List.
#[wasm_bindgen(js_name = "validatePkl")]
pub fn validate_pkl_js(
    #[wasm_bindgen(js_name = "xml")] xml: String,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    document(&xml, Some(DocumentKind::Pkl), &options_js)
}

/// `validateDocument` for a Composition Playlist.
#[wasm_bindgen(js_name = "validateCpl")]
pub fn validate_cpl_js(
    #[wasm_bindgen(js_name = "xml")] xml: String,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    document(&xml, Some(DocumentKind::Cpl), &options_js)
}

/// `validateDocument` for a Volume Index.
#[wasm_bindgen(js_name = "validateVolIndex")]
pub fn validate_volindex_js(
    #[wasm_bindgen(js_name = "xml")] xml: String,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    document(&xml, Some(DocumentKind::VolIndex), &options_js)
}

/// `validateDocument` for an Output Profile List.
#[wasm_bindgen(js_name = "validateOpl")]
pub fn validate_opl_js(
    #[wasm_bindgen(js_name = "xml")] xml: String,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    document(&xml, Some(DocumentKind::Opl), &options_js)
}

/// `validateDocument` for a Sidecar Composition Map.
#[wasm_bindgen(js_name = "validateScm")]
pub fn validate_scm_js(
    #[wasm_bindgen(js_name = "xml")] xml: String,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    document(&xml, Some(DocumentKind::Scm), &options_js)
}

/// Validate a timed text (TTML, IMSC) document on its own, not in a Timed
/// Text Track File: it gets the checks a Track File's document gets under
/// the ST 2067-2 edition that cites its IMSC version, with the same rule
/// codes, except those that need the Track File (a
/// `PackageChecksNotRun` notice lists them).
///
/// `images`: the images it references, `{ "relative/path.png": Uint8Array }`
/// by their path relative to the document; `null` or `undefined` when they
/// are not given (they are then not checked, and the report says so). An
/// image referenced but not given is a `TimedTextImageMissing` warning;
/// one by a path that leaves the document's folder (or no relative path)
/// a `TimedTextImageNotRead` notice.
///
/// Options: those of `validateDocument`, and `imsc` (`"1.0"` or `"1.1"`)
/// and `imscProfile` (`"text"` or `"image"`); without them the document's
/// own profile signalling is read. Returns `{ package, validation,
/// document, timedText }`.
#[wasm_bindgen(js_name = "validateTimedText")]
pub fn validate_timed_text_js(
    #[wasm_bindgen(js_name = "xml")] xml: String,
    #[wasm_bindgen(js_name = "images")] images_js: JsValue,
    #[wasm_bindgen(js_name = "options")] options_js: JsValue,
) -> Result<JsValue, JsValue> {
    let options = parse_scoped_options(&options_js, OptionScope::Document)?;
    let mut images = if images_js.is_null() || images_js.is_undefined() {
        None
    } else {
        let obj = images_js
            .dyn_into::<js_sys::Object>()
            .map_err(|_| JsValue::from_str("images must be an object of path to Uint8Array"))?;
        let mut files = Vec::new();
        for entry in js_sys::Object::entries(&obj).iter() {
            let pair = js_sys::Array::from(&entry);
            let key = pair
                .get(0)
                .as_string()
                .ok_or_else(|| JsValue::from_str("images: a key is not a string"))?;
            let bytes = pair
                .get(1)
                .dyn_into::<js_sys::Uint8Array>()
                .map_err(|_| JsValue::from_str(&format!("images['{key}'] must be a Uint8Array")))?;
            files.push((key, bytes.to_vec()));
        }
        Some(imferno_core::mxf::ttml_standalone::MemoryImages::new(files))
    };
    let result = imferno_core::package::validate_timed_text(
        None,
        &xml,
        images
            .as_mut()
            .map(|i| i as &mut dyn imferno_core::mxf::ttml_standalone::ImageFiles),
        &options,
    );
    to_js_value(&result)
}

fn document(
    xml: &str,
    kind: Option<DocumentKind>,
    options_js: &JsValue,
) -> Result<JsValue, JsValue> {
    let options = parse_scoped_options(options_js, OptionScope::Document)?;
    // `imsc` and `imscProfile` apply to a timed text document only, as the
    // CLI's `--imsc` and `--imsc-profile` do.
    let kind_of = kind.or_else(|| imferno_core::package::detect_document(xml));
    if kind_of != Some(DocumentKind::TimedText)
        && (options.imsc.is_some() || options.imsc_profile.is_some())
    {
        return Err(JsValue::from_str(&format!(
            "options imsc and imscProfile apply to a timed text document, but this document is {}",
            kind_of.map_or_else(
                || "no IMF document imferno knows".to_string(),
                DocumentKind::a_title
            )
        )));
    }
    to_js_value(&validate_document_named(None, xml, kind, &options))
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
/// `validatePackage` given the package files: parse and validate an IMF
/// package whose files the caller reads by random access, as the CLI
/// validates a package folder: the XML, plus every file of the package
/// (XML and MXF) as
/// `{ size, read(offset, length) }`, so asset presence and size, the MXF
/// checks and (unless `skipHashes`) the hashes run. The MXF checks read
/// only the parts of each file they need (partition packs, header
/// metadata, index tables, Random Index Pack), at most 64 MiB of a file;
/// hashing reads every file whole, in chunks. File names are paths
/// relative to one folder (`MyPackage/ASSETMAP.xml`), the same in both
/// maps.
///
/// Options: those of the XML alone, plus `skipHashes` and `skipDiskChecks`.
/// Returns `{ package, validation, reads, mxf, mxfErrors }`; `reads` gives
/// per file the bytes and reads the checks made and the bytes hashed; `mxf`
/// the outline of each MXF Track File the checks read (partitions, header
/// metadata, index tables, essence, Random Index Pack), built from what
/// they read: what they did not read is marked as not read. An outline
/// that cannot be handed over is left out, its reason in `mxfErrors`.
fn validate_package_files(
    xml_js: JsValue,
    files_js: JsValue,
    options_js: JsValue,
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
/// The options of `validatePackage` given the package files: those of a
/// package folder.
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
    parse_scoped_options(options_js, OptionScope::InMemory)
}

/// [`parse_options`] for the entry points of `scope`.
fn parse_scoped_options(
    options_js: &JsValue,
    scope: OptionScope,
) -> Result<ValidationOptions, JsValue> {
    if options_js.is_null() || options_js.is_undefined() {
        return parse_binding_options(None, scope).map_err(|e| JsValue::from_str(&e));
    }
    let opts: serde_json::Value = serde_wasm_bindgen::from_value(options_js.clone())
        .map_err(|e| JsValue::from_str(&format!("Invalid options argument: {}", e)))?;
    parse_binding_options(Some(&opts), scope).map_err(|e| JsValue::from_str(&e))
}
