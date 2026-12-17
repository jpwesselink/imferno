//! SMPTE ST 2067-3: Composition Playlist (CPL) parser
//!
//! This parser handles CPL files - the heart of IMF packages containing:
//! - Composition metadata and timeline structure
//! - Segment and sequence definitions
//! - Resource references to MXF essence files
//! - Edit rates and timing information
//! - EssenceDescriptors (RGBADescriptor, WAVEPCMDescriptor, DCTimedTextDescriptor, IABEssenceDescriptor)

pub mod types;
pub use types::{
    CodingEquations, ColorPrimaries, ContentKind, CplNamespace, EditRate, LanguageTag, MarkerLabel,
    McaTagSymbol, Resolution, TransferCharacteristic, VideoCodec,
};

pub(crate) mod signature;
pub mod validate;
pub use validate::validate_cpl as validate_cpl_constraints;

use crate::assetmap::{HashAlgorithm, ImfUuid};
use base64::Engine;
use quick_xml::events::Event;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

#[cfg(all(feature = "xmlsec", not(target_arch = "wasm32")))]
use libxml::parser::Parser as XmlParser;
#[cfg(all(feature = "xmlsec1", not(target_arch = "wasm32")))]
use std::io::Write;
#[cfg(all(feature = "xmlsec1", not(target_arch = "wasm32")))]
use std::process::Command;
#[cfg(all(feature = "xmlsec", not(target_arch = "wasm32")))]
use xmlsec::{XmlSecKey, XmlSecKeyFormat, XmlSecSignatureContext};

#[cfg(feature = "typescript")]
use ts_rs::TS;

// =============================================================================
// Error type
// =============================================================================

#[derive(Debug, Error)]
pub enum CplParseError {
    #[error("XML parse error: {0}")]
    Xml(#[from] quick_xml::DeError),

    #[error("strict unknown XML token(s): {0}")]
    StrictUnknownXml(String),

    #[error("strict schema violation: {0}")]
    StrictSchema(String),

    #[error("XMLDSIG verifier is required for selected signature mode")]
    SignatureVerifierRequired,

    #[error("XMLDSIG verification failed: {0}")]
    SignatureVerificationFailed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnknownFieldMode {
    Ignore,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaStrictMode {
    Off,
    Basic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureValidationMode {
    Ignore,
    RequirePresence,
    VerifyIfPresent,
    RequireValid,
}

pub trait XmlSignatureVerifier {
    fn verify(&self, xml_content: &str) -> Result<(), String>;
}

/// Concrete XMLDSIG verifier backend.
///
/// This verifier validates XMLDSIG structure and verifies `<Reference>` digest values.
/// For `URI=""` references it removes the first `<Signature>` element (enveloped
/// signature transform) and computes the digest over a normalized XML form.
///
/// Notes:
/// - This backend does not perform asymmetric key / certificate signature checks.
/// - `URI="#..."` references are validated for algorithm and digest value shape only.
#[derive(Debug, Default, Clone, Copy)]
pub struct ReferenceDigestXmlDsigVerifier;

impl XmlSignatureVerifier for ReferenceDigestXmlDsigVerifier {
    fn verify(&self, xml_content: &str) -> Result<(), String> {
        validate_signature_structure(xml_content)?;
        validate_reference_digests(xml_content)
    }
}

/// `xmlsec` crate-backed XMLDSIG verifier.
///
/// This backend uses the Rust `xmlsec` crate (libxml2/xmlsec bindings) and
/// verifies signatures against an explicitly supplied verification key.
#[cfg(all(feature = "xmlsec", not(target_arch = "wasm32")))]
#[derive(Debug, Clone)]
pub struct XmlSecCrateVerifier {
    key_data: Vec<u8>,
    key_format: XmlSecKeyFormat,
    key_password: Option<String>,
}

#[cfg(all(feature = "xmlsec", not(target_arch = "wasm32")))]
impl XmlSecCrateVerifier {
    pub fn from_key_data(key_data: Vec<u8>, key_format: XmlSecKeyFormat) -> Self {
        Self {
            key_data,
            key_format,
            key_password: None,
        }
    }

    pub fn from_pem(key_data: impl AsRef<[u8]>) -> Self {
        Self::from_key_data(key_data.as_ref().to_vec(), XmlSecKeyFormat::Pem)
    }

    pub fn with_password(mut self, password: impl Into<String>) -> Self {
        self.key_password = Some(password.into());
        self
    }
}

#[cfg(all(feature = "xmlsec", not(target_arch = "wasm32")))]
impl XmlSignatureVerifier for XmlSecCrateVerifier {
    fn verify(&self, xml_content: &str) -> Result<(), String> {
        validate_signature_structure(xml_content)?;

        let mut tmp = tempfile::NamedTempFile::new()
            .map_err(|e| format!("failed to create temp xml file: {}", e))?;
        tmp.write_all(xml_content.as_bytes())
            .map_err(|e| format!("failed to write temp xml file: {}", e))?;
        tmp.flush()
            .map_err(|e| format!("failed to flush temp xml file: {}", e))?;

        let doc = XmlParser::default()
            .parse_file(tmp.path().to_string_lossy().as_ref())
            .map_err(|e| format!("xml parse failed for xmlsec verifier: {}", e))?;

        let key = XmlSecKey::from_memory(
            &self.key_data,
            self.key_format,
            self.key_password.as_deref(),
        )
        .map_err(|e| format!("xmlsec key load failed: {}", e))?;

        let mut ctx = XmlSecSignatureContext::new();
        ctx.insert_key(key);

        let valid = ctx
            .verify_document(&doc)
            .map_err(|e| format!("xmlsec verify failed: {}", e))?;

        if valid {
            Ok(())
        } else {
            Err("xmlsec signature verification returned invalid".to_string())
        }
    }
}

/// `xmlsec1` CLI-backed XMLDSIG verifier.
///
/// This backend delegates full XML signature verification to the system
/// `xmlsec1` command line utility.
///
/// Enabled with the crate feature `xmlsec1` (non-WASM targets only).
#[cfg(all(feature = "xmlsec1", not(target_arch = "wasm32")))]
#[derive(Debug, Clone)]
pub struct XmlSec1Verifier {
    binary_path: String,
    extra_args: Vec<String>,
}

#[cfg(all(feature = "xmlsec1", not(target_arch = "wasm32")))]
impl Default for XmlSec1Verifier {
    fn default() -> Self {
        let binary_path =
            std::env::var("IMF_XMLSEC1_BIN").unwrap_or_else(|_| "xmlsec1".to_string());
        Self {
            binary_path,
            extra_args: Vec::new(),
        }
    }
}

#[cfg(all(feature = "xmlsec1", not(target_arch = "wasm32")))]
impl XmlSec1Verifier {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_binary_path(mut self, binary_path: impl Into<String>) -> Self {
        self.binary_path = binary_path.into();
        self
    }

    pub fn with_extra_args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.extra_args = args.into_iter().map(Into::into).collect();
        self
    }
}

#[cfg(all(feature = "xmlsec1", not(target_arch = "wasm32")))]
impl XmlSignatureVerifier for XmlSec1Verifier {
    fn verify(&self, xml_content: &str) -> Result<(), String> {
        let mut tmp = tempfile::NamedTempFile::new()
            .map_err(|e| format!("failed to create temp xml file: {}", e))?;
        tmp.write_all(xml_content.as_bytes())
            .map_err(|e| format!("failed to write temp xml file: {}", e))?;
        tmp.flush()
            .map_err(|e| format!("failed to flush temp xml file: {}", e))?;

        let mut command = Command::new(&self.binary_path);
        command.arg("--verify");
        for arg in &self.extra_args {
            command.arg(arg);
        }
        command.arg(tmp.path());

        let output = command
            .output()
            .map_err(|e| format!("failed to execute '{} --verify': {}", self.binary_path, e))?;

        if output.status.success() {
            return Ok(());
        }

        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let message = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("xmlsec1 exited with status {}", output.status)
        };

        Err(message)
    }
}

pub struct CplParseOptions<'a> {
    pub unknown_field_mode: UnknownFieldMode,
    pub schema_strict_mode: SchemaStrictMode,
    pub signature_validation_mode: SignatureValidationMode,
    pub signature_verifier: Option<&'a dyn XmlSignatureVerifier>,
}

impl Default for CplParseOptions<'_> {
    fn default() -> Self {
        Self {
            unknown_field_mode: UnknownFieldMode::Ignore,
            schema_strict_mode: SchemaStrictMode::Off,
            signature_validation_mode: SignatureValidationMode::Ignore,
            signature_verifier: None,
        }
    }
}

/// Build strict production-oriented parse options.
///
/// This enables strict unknown-token and basic schema checks, and requires
/// a valid XML signature using the provided verifier.
pub fn strict_production_parse_options<'a>(
    signature_verifier: &'a dyn XmlSignatureVerifier,
) -> CplParseOptions<'a> {
    CplParseOptions {
        unknown_field_mode: UnknownFieldMode::Error,
        schema_strict_mode: SchemaStrictMode::Basic,
        signature_validation_mode: SignatureValidationMode::RequireValid,
        signature_verifier: Some(signature_verifier),
    }
}

/// Create the recommended signature verifier backend for the current build.
///
/// Preference order:
/// 1. `xmlsec1` CLI backend when feature `xmlsec1` is enabled (non-WASM).
/// 2. Fallback digest verifier (`ReferenceDigestXmlDsigVerifier`) otherwise.
pub fn recommended_signature_verifier() -> Box<dyn XmlSignatureVerifier> {
    #[cfg(all(feature = "xmlsec1", not(target_arch = "wasm32")))]
    {
        Box::new(XmlSec1Verifier::default())
    }

    #[cfg(not(all(feature = "xmlsec1", not(target_arch = "wasm32"))))]
    {
        Box::new(ReferenceDigestXmlDsigVerifier)
    }
}

fn validate_signature_structure(xml_content: &str) -> Result<(), String> {
    let signature_xml = extract_first_element(xml_content, "Signature")
        .ok_or_else(|| "missing Signature element".to_string())?;

    if extract_first_element(&signature_xml, "SignedInfo").is_none() {
        return Err("missing SignedInfo element".to_string());
    }

    let signature_value_raw = extract_first_element_text(&signature_xml, "SignatureValue")
        .ok_or_else(|| "missing SignatureValue element".to_string())?;
    let signature_value = collapse_xml_text(&signature_value_raw);
    if signature_value.is_empty() {
        return Err("SignatureValue is empty".to_string());
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(signature_value.as_bytes())
        .map_err(|e| format!("invalid SignatureValue base64: {}", e))?;
    if decoded.is_empty() {
        return Err("SignatureValue decodes to zero bytes".to_string());
    }

    if let Some(signature_method_alg) = extract_signature_method_algorithm(&signature_xml) {
        let is_supported = matches!(
            signature_method_alg.as_str(),
            "http://www.w3.org/2000/09/xmldsig#rsa-sha1"
                | "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256"
                | "http://www.w3.org/2001/04/xmldsig-more#rsa-sha384"
                | "http://www.w3.org/2001/04/xmldsig-more#rsa-sha512"
        );
        if !is_supported {
            return Err(format!(
                "unsupported SignatureMethod algorithm: {}",
                signature_method_alg
            ));
        }
    }

    Ok(())
}

fn validate_reference_digests(xml_content: &str) -> Result<(), String> {
    let signature_xml = extract_first_element(xml_content, "Signature")
        .ok_or_else(|| "missing Signature element".to_string())?;

    let references = extract_reference_entries(&signature_xml)?;
    if references.is_empty() {
        return Err("SignedInfo contains no Reference elements".to_string());
    }

    for reference in references {
        let digest_algorithm = HashAlgorithm::from_uri(&reference.digest_method_algorithm)
            .ok_or_else(|| {
                format!(
                    "unsupported DigestMethod algorithm: {}",
                    reference.digest_method_algorithm
                )
            })?;

        let expected_digest = base64::engine::general_purpose::STANDARD
            .decode(reference.digest_value.as_bytes())
            .map_err(|e| format!("invalid DigestValue base64: {}", e))?;

        if expected_digest.len() != digest_algorithm.digest_len() {
            return Err(format!(
                "DigestValue length {} does not match {} digest length {}",
                expected_digest.len(),
                digest_algorithm,
                digest_algorithm.digest_len()
            ));
        }

        match reference.uri.as_deref().unwrap_or("") {
            "" => {
                let unsigned_xml = strip_first_signature_element(xml_content)
                    .ok_or_else(|| "failed to remove Signature element for URI=\"\"".to_string())?;
                let normalized = normalize_xml_for_digest(&unsigned_xml);
                let actual_digest = compute_hash(digest_algorithm, normalized.as_bytes());
                if actual_digest != expected_digest {
                    return Err(format!(
                        "DigestValue mismatch for Reference URI=\"\" (algorithm {})",
                        digest_algorithm
                    ));
                }
            }
            uri if uri.starts_with('#') => {}
            uri => {
                return Err(format!(
                    "unsupported Reference URI '{}'; only empty or fragment URIs are supported",
                    uri
                ));
            }
        }
    }

    Ok(())
}

fn compute_hash(algorithm: HashAlgorithm, bytes: &[u8]) -> Vec<u8> {
    match algorithm {
        HashAlgorithm::Sha1 => {
            use sha1::Digest;
            let mut hasher = sha1::Sha1::new();
            hasher.update(bytes);
            hasher.finalize().to_vec()
        }
        HashAlgorithm::Sha256 => {
            use sha2::Digest;
            let mut hasher = sha2::Sha256::new();
            hasher.update(bytes);
            hasher.finalize().to_vec()
        }
    }
}

#[derive(Debug, Clone)]
struct SignatureReferenceEntry {
    uri: Option<String>,
    digest_method_algorithm: String,
    digest_value: String,
}

fn extract_signature_method_algorithm(signature_xml: &str) -> Option<String> {
    use std::sync::LazyLock;
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r#"<(?:(?:\w+):)?SignatureMethod\b[^>]*\bAlgorithm\s*=\s*\"([^\"]+)\"[^>]*/?>"#,
        )
        .unwrap()
    });
    RE.captures(signature_xml)
        .and_then(|c| c.get(1).map(|m| m.as_str().trim().to_string()))
}

fn extract_reference_entries(signature_xml: &str) -> Result<Vec<SignatureReferenceEntry>, String> {
    use std::sync::LazyLock;
    static REFERENCE_RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?s)<(?:(?:\w+):)?Reference\b([^>]*)>(.*?)</(?:(?:\w+):)?Reference>"#)
            .unwrap()
    });
    static URI_RE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r#"\bURI\s*=\s*\"([^\"]*)\""#).unwrap());
    static DIGEST_METHOD_RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r#"<(?:(?:\w+):)?DigestMethod\b[^>]*\bAlgorithm\s*=\s*\"([^\"]+)\"[^>]*/?>"#,
        )
        .unwrap()
    });
    static DIGEST_VALUE_RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r#"(?s)<(?:(?:\w+):)?DigestValue\b[^>]*>(.*?)</(?:(?:\w+):)?DigestValue>"#,
        )
        .unwrap()
    });

    let mut out = Vec::new();
    for captures in REFERENCE_RE.captures_iter(signature_xml) {
        let attrs = captures
            .get(1)
            .map(|m| m.as_str())
            .ok_or_else(|| "internal parse error while reading Reference attributes".to_string())?;
        let inner = captures
            .get(2)
            .map(|m| m.as_str())
            .ok_or_else(|| "internal parse error while reading Reference body".to_string())?;

        let uri = URI_RE
            .captures(attrs)
            .and_then(|c| c.get(1).map(|m| m.as_str().to_string()));
        let digest_method_algorithm = DIGEST_METHOD_RE
            .captures(inner)
            .and_then(|c| c.get(1).map(|m| m.as_str().trim().to_string()))
            .ok_or_else(|| "Reference missing DigestMethod/@Algorithm".to_string())?;
        let digest_value = DIGEST_VALUE_RE
            .captures(inner)
            .and_then(|c| c.get(1).map(|m| collapse_xml_text(m.as_str())))
            .ok_or_else(|| "Reference missing DigestValue".to_string())?;

        out.push(SignatureReferenceEntry {
            uri,
            digest_method_algorithm,
            digest_value,
        });
    }

    Ok(out)
}

fn strip_first_signature_element(xml: &str) -> Option<String> {
    use std::sync::LazyLock;
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?s)<(?:(?:\w+):)?Signature\b[^>]*>.*?</(?:(?:\w+):)?Signature\s*>"#)
            .unwrap()
    });
    let m = RE.find(xml)?;
    let mut out = String::with_capacity(xml.len() - (m.end() - m.start()));
    out.push_str(&xml[..m.start()]);
    out.push_str(&xml[m.end()..]);
    Some(out)
}

fn normalize_xml_for_digest(xml: &str) -> String {
    use std::sync::LazyLock;
    static DECL_RE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r#"(?s)^\s*<\?xml[^>]*\?>"#).unwrap());
    static INTER_TAG_WS_RE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r#">\s+<"#).unwrap());

    let no_decl = xml.strip_prefix("\u{FEFF}").unwrap_or(xml).trim();
    let without_decl = DECL_RE.replace(no_decl, "").to_string();
    INTER_TAG_WS_RE
        .replace_all(without_decl.trim(), "><")
        .to_string()
}

fn extract_first_element(xml: &str, local_name: &str) -> Option<String> {
    let escaped = regex::escape(local_name);
    let pattern = format!(
        r#"(?s)<(?:(?:\w+):)?{name}\b[^>]*>.*?</(?:(?:\w+):)?{name}\s*>"#,
        name = escaped
    );
    // Dynamic pattern from local_name — cannot use LazyLock
    let re = regex::Regex::new(&pattern).expect("valid regex pattern");
    re.find(xml).map(|m| m.as_str().to_string())
}

fn extract_first_element_text(xml: &str, local_name: &str) -> Option<String> {
    let escaped = regex::escape(local_name);
    let pattern = format!(
        r#"(?s)<(?:(?:\w+):)?{name}\b[^>]*>(.*?)</(?:(?:\w+):)?{name}\s*>"#,
        name = escaped
    );
    // Dynamic pattern from local_name — cannot use LazyLock
    let re = regex::Regex::new(&pattern).expect("valid regex pattern");
    re.captures(xml)
        .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
}

fn collapse_xml_text(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

// =============================================================================
// Serde deserialization helpers
// =============================================================================

pub(crate) mod de_helpers {
    //! The XML forms of several CPL values (`"24000 1001"`, Universal Labels,
    //! comma-separated language lists) differ from their JSON serialisation.
    //! These helpers parse the XML form, except while [`json_mode`] is active
    //! (re-reading imferno's own JSON output, see
    //! [`crate::package::ValidationResult::from_json`]), where they accept the
    //! serialised form instead.

    use crate::cpl::{
        CodingEquations, ColorPrimaries, EditRate, LanguageTag, McaTagSymbol,
        TransferCharacteristic, VideoCodec,
    };
    use serde::{Deserialize, Deserializer};
    use std::cell::Cell;

    thread_local! {
        static JSON_MODE: Cell<bool> = const { Cell::new(false) };
    }

    /// Run `f` with the helpers reading imferno's JSON serialisation rather
    /// than CPL XML.
    pub(crate) fn json_mode<R>(f: impl FnOnce() -> R) -> R {
        struct Reset(bool);
        impl Drop for Reset {
            fn drop(&mut self) {
                JSON_MODE.with(|m| m.set(self.0));
            }
        }
        let _reset = Reset(JSON_MODE.with(|m| m.replace(true)));
        f()
    }

    pub(crate) fn in_json_mode() -> bool {
        JSON_MODE.with(|m| m.get())
    }

    /// The first of one or more repeats of an element the model holds once:
    /// a repeat is read, not refused for the whole CPL (the Track File
    /// check reports it, ST 2067-201 SubDescriptorDuplicate).
    pub fn de_first_of<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: Deserialize<'de>,
    {
        if in_json_mode() {
            return Option::deserialize(d);
        }
        Ok(Vec::<T>::deserialize(d)?.into_iter().next())
    }

    /// A FieldNumber (FieldDominance): RegXML writes the enumeration
    /// symbol (`FieldOne`, `FieldTwo`, `UnspecifiedField`, SMPTE Types
    /// register), older writers the number.
    pub fn de_optional_field_number<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<u32>, D::Error> {
        if in_json_mode() {
            return Option::deserialize(d);
        }
        let s = String::deserialize(d)?;
        match s.trim() {
            "" => Ok(None),
            "UnspecifiedField" => Ok(Some(0)),
            "FieldOne" => Ok(Some(1)),
            "FieldTwo" => Ok(Some(2)),
            n => n.parse().map(Some).map_err(serde::de::Error::custom),
        }
    }

    /// An item whose presence is all that is checked (e.g. PaletteLayout,
    /// an array of RGBAComponent records in RegXML): `Some` with the text,
    /// whatever its structure.
    pub fn de_present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
        if in_json_mode() {
            return Option::deserialize(d);
        }
        serde::de::IgnoredAny::deserialize(d)?;
        Ok(Some(String::new()))
    }

    pub fn de_optional_edit_rate<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<EditRate>, D::Error> {
        if in_json_mode() {
            return Option::deserialize(d);
        }
        let s = String::deserialize(d)?;
        let trimmed = s.trim();
        if trimmed.is_empty() {
            Ok(None)
        } else {
            // Support both space-separated ("60000 1001") and slash-separated ("60000/1001") formats
            let normalized = trimmed.replace('/', " ");
            EditRate::parse(&normalized)
                .map(Some)
                .map_err(serde::de::Error::custom)
        }
    }

    /// Like [`de_optional_edit_rate`], but an unparseable value (e.g. `0/0`)
    /// becomes `None` instead of failing the whole CPL. For optional items
    /// whose validator names a malformed value from `source_xml` (the XSD
    /// pass does not check EssenceDescriptor contents).
    pub fn de_lenient_optional_edit_rate<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<EditRate>, D::Error> {
        if in_json_mode() {
            return Option::deserialize(d);
        }
        let s = String::deserialize(d)?;
        Ok(EditRate::parse(&s.trim().replace('/', " ")).ok())
    }

    /// Shared helper: deserialize an optional string, trim, and apply a converter if non-empty.
    fn de_optional_ul_type<'de, D, T, F>(d: D, from_ul: F) -> Result<Option<T>, D::Error>
    where
        D: Deserializer<'de>,
        F: FnOnce(&str) -> T,
        T: Deserialize<'de>,
    {
        if in_json_mode() {
            return Option::deserialize(d);
        }
        let s = String::deserialize(d)?;
        Ok(if s.trim().is_empty() {
            None
        } else {
            Some(from_ul(s.trim()))
        })
    }

    pub fn de_optional_color_primaries<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<ColorPrimaries>, D::Error> {
        de_optional_ul_type(d, ColorPrimaries::from_ul)
    }

    pub fn de_optional_transfer_characteristic<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<TransferCharacteristic>, D::Error> {
        de_optional_ul_type(d, TransferCharacteristic::from_ul)
    }

    pub fn de_optional_video_codec<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<VideoCodec>, D::Error> {
        de_optional_ul_type(d, VideoCodec::from_ul)
    }

    pub fn de_optional_coding_equations<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<CodingEquations>, D::Error> {
        de_optional_ul_type(d, CodingEquations::from_ul)
    }

    pub fn de_optional_mca_tag_symbol<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<McaTagSymbol>, D::Error> {
        if in_json_mode() {
            return Option::deserialize(d);
        }
        let s = String::deserialize(d)?;
        Ok((!s.is_empty()).then(|| McaTagSymbol::parse(&s)))
    }

    pub fn de_optional_language_tag<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<LanguageTag>, D::Error> {
        if in_json_mode() {
            return Option::deserialize(d);
        }
        let s = String::deserialize(d)?;
        let trimmed = s.trim();
        if trimmed.is_empty() {
            Ok(None)
        } else {
            LanguageTag::parse(trimmed)
                .map(Some)
                .map_err(serde::de::Error::custom)
        }
    }

    /// ColorSiting may be numeric (0 = CoSiting) or a label string ("CoSiting").
    /// Maps known label strings to their MXF numeric values; unknown strings → None.
    pub fn de_optional_color_siting<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<u32>, D::Error> {
        if in_json_mode() {
            return Option::deserialize(d);
        }
        let s = String::deserialize(d)?;
        let s = s.trim();
        if s.is_empty() {
            return Ok(None);
        }
        if let Ok(n) = s.parse::<u32>() {
            return Ok(Some(n));
        }
        let v = match s.to_lowercase().as_str() {
            "cositing" => 0,
            "horizcositing" => 1,
            "threetap" => 2,
            "quincunx" => 3,
            "rec709" => 4,
            "rec601" => 6,
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    pub fn de_language_tag_list<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Vec<LanguageTag>, D::Error> {
        if in_json_mode() {
            return Vec::deserialize(d);
        }
        // RFC5646LanguageTagList = Language-Tag *( "," Language-Tag ): every
        // item is kept as written (no trimming, empty items included), so the
        // validator sees whitespace, empty items and an empty list.
        let s = String::deserialize(d)?;
        Ok(s.split(',').map(LanguageTag::new).collect())
    }
}

/// Default content kind when not specified
fn default_content_kind() -> ContentKindElement {
    ContentKindElement {
        kind: ContentKind::Other("unknown".to_string()),
        scope: None,
    }
}

// =============================================================================
// ContentKindElement — text + @scope attribute per CPL XSD ContentKindType
// =============================================================================

/// Default scope URI for ContentKind per CPL XSD (ST 2067-3).
pub const CONTENT_KIND_DEFAULT_SCOPE: &str =
    "http://www.smpte-ra.org/schemas/2067-3/2013#content-kind";

/// ContentKind element with optional `scope` attribute, per CPL XSD `ContentKindType`.
///
/// ```xml
/// <ContentKind scope="http://www.smpte-ra.org/schemas/2067-3/2013#content-kind">feature</ContentKind>
/// ```
///
/// When `scope` is `None`, the XSD default applies: [`CONTENT_KIND_DEFAULT_SCOPE`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct ContentKindElement {
    pub kind: ContentKind,
    /// Scope URI. `None` means the XSD default applies.
    pub scope: Option<String>,
}

impl ContentKindElement {
    /// Returns the effective scope, falling back to the XSD default.
    pub fn effective_scope(&self) -> &str {
        self.scope.as_deref().unwrap_or(CONTENT_KIND_DEFAULT_SCOPE)
    }
}

impl std::fmt::Display for ContentKindElement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.kind.fmt(f)
    }
}

impl PartialEq<ContentKind> for ContentKindElement {
    fn eq(&self, other: &ContentKind) -> bool {
        self.kind == *other
    }
}

impl From<ContentKind> for ContentKindElement {
    fn from(kind: ContentKind) -> Self {
        Self { kind, scope: None }
    }
}

impl<'de> Deserialize<'de> for ContentKindElement {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::{self, MapAccess, Visitor};
        use std::fmt;

        struct ContentKindElementVisitor;

        impl<'de> Visitor<'de> for ContentKindElementVisitor {
            type Value = ContentKindElement;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str(
                    "a string or an object with text content and optional @scope attribute",
                )
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(ContentKindElement {
                    kind: ContentKind::parse(value),
                    scope: None,
                })
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut text = None;
                let mut scope = None;

                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "$text" | "#text" | "$value" => {
                            if text.is_some() {
                                return Err(de::Error::duplicate_field("text"));
                            }
                            text = Some(map.next_value::<String>()?);
                        }
                        "@scope" | "scope" => {
                            if scope.is_some() {
                                return Err(de::Error::duplicate_field("scope"));
                            }
                            let raw: String = map.next_value()?;
                            let trimmed = raw.trim();
                            if !trimmed.is_empty() {
                                scope = Some(trimmed.to_string());
                            }
                        }
                        _ => {
                            let _ = map.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }

                let kind = ContentKind::parse(text.as_deref().unwrap_or(""));
                Ok(ContentKindElement { kind, scope })
            }
        }

        deserializer.deserialize_any(ContentKindElementVisitor)
    }
}

impl Serialize for ContentKindElement {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;

        if self.scope.is_some() {
            let mut state = serializer.serialize_struct("ContentKindElement", 2)?;
            state.serialize_field("$text", &self.kind.to_string())?;
            state.serialize_field("@scope", &self.scope)?;
            state.end()
        } else {
            serializer.serialize_str(&self.kind.to_string())
        }
    }
}

#[cfg(feature = "jsonschema")]
impl schemars::JsonSchema for ContentKindElement {
    fn schema_name() -> String {
        "ContentKindElement".to_owned()
    }

    fn json_schema(gen: &mut schemars::gen::SchemaGenerator) -> schemars::schema::Schema {
        use schemars::schema::*;

        let string_schema = gen.subschema_for::<String>();
        let mut obj = SchemaObject {
            instance_type: Some(InstanceType::Object.into()),
            ..Default::default()
        };
        let obj_validation = obj.object();
        obj_validation
            .properties
            .insert("$text".to_owned(), gen.subschema_for::<String>());
        obj_validation
            .properties
            .insert("@scope".to_owned(), gen.subschema_for::<Option<String>>());
        obj_validation.required.insert("$text".to_owned());

        SchemaObject {
            subschemas: Some(Box::new(SubschemaValidation {
                any_of: Some(vec![string_schema, obj.into()]),
                ..Default::default()
            })),
            ..Default::default()
        }
        .into()
    }
}

// =============================================================================
// MarkerLabelElement — text + @scope attribute per CPL XSD LabelType
// =============================================================================

/// Default scope URI for MarkerLabel per CPL XSD (ST 2067-3).
pub const MARKER_LABEL_DEFAULT_SCOPE: &str =
    "http://www.smpte-ra.org/schemas/2067-3/2013#standard-markers";

/// Marker Label element with optional `scope` attribute, per CPL XSD `LabelType`.
///
/// ```xml
/// <Label scope="http://www.smpte-ra.org/schemas/2067-3/2013#standard-markers">FFOC</Label>
/// ```
///
/// When `scope` is `None`, the XSD default applies: [`MARKER_LABEL_DEFAULT_SCOPE`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct MarkerLabelElement {
    pub label: MarkerLabel,
    /// Scope URI. `None` means the XSD default applies.
    pub scope: Option<String>,
}

impl MarkerLabelElement {
    /// Returns the effective scope, falling back to the XSD default.
    pub fn effective_scope(&self) -> &str {
        self.scope.as_deref().unwrap_or(MARKER_LABEL_DEFAULT_SCOPE)
    }
}

impl std::fmt::Display for MarkerLabelElement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.label.fmt(f)
    }
}

impl PartialEq<MarkerLabel> for MarkerLabelElement {
    fn eq(&self, other: &MarkerLabel) -> bool {
        self.label == *other
    }
}

impl From<MarkerLabel> for MarkerLabelElement {
    fn from(label: MarkerLabel) -> Self {
        Self { label, scope: None }
    }
}

impl<'de> Deserialize<'de> for MarkerLabelElement {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::{self, MapAccess, Visitor};
        use std::fmt;

        struct MarkerLabelElementVisitor;

        impl<'de> Visitor<'de> for MarkerLabelElementVisitor {
            type Value = MarkerLabelElement;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str(
                    "a string or an object with text content and optional @scope attribute",
                )
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(MarkerLabelElement {
                    label: MarkerLabel::parse(value),
                    scope: None,
                })
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut text = None;
                let mut scope = None;

                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "$text" | "#text" | "$value" => {
                            if text.is_some() {
                                return Err(de::Error::duplicate_field("text"));
                            }
                            text = Some(map.next_value::<String>()?);
                        }
                        "@scope" | "scope" => {
                            if scope.is_some() {
                                return Err(de::Error::duplicate_field("scope"));
                            }
                            let raw: String = map.next_value()?;
                            let trimmed = raw.trim();
                            if !trimmed.is_empty() {
                                scope = Some(trimmed.to_string());
                            }
                        }
                        _ => {
                            let _ = map.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }

                let label = MarkerLabel::parse(text.as_deref().unwrap_or(""));
                Ok(MarkerLabelElement { label, scope })
            }
        }

        deserializer.deserialize_any(MarkerLabelElementVisitor)
    }
}

impl Serialize for MarkerLabelElement {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;

        if self.scope.is_some() {
            let mut state = serializer.serialize_struct("MarkerLabelElement", 2)?;
            state.serialize_field("$text", &self.label.to_string())?;
            state.serialize_field("@scope", &self.scope)?;
            state.end()
        } else {
            serializer.serialize_str(&self.label.to_string())
        }
    }
}

#[cfg(feature = "jsonschema")]
impl schemars::JsonSchema for MarkerLabelElement {
    fn schema_name() -> String {
        "MarkerLabelElement".to_owned()
    }

    fn json_schema(gen: &mut schemars::gen::SchemaGenerator) -> schemars::schema::Schema {
        use schemars::schema::*;

        let string_schema = gen.subschema_for::<String>();
        let mut obj = SchemaObject {
            instance_type: Some(InstanceType::Object.into()),
            ..Default::default()
        };
        let obj_validation = obj.object();
        obj_validation
            .properties
            .insert("$text".to_owned(), gen.subschema_for::<String>());
        obj_validation
            .properties
            .insert("@scope".to_owned(), gen.subschema_for::<Option<String>>());
        obj_validation.required.insert("$text".to_owned());

        SchemaObject {
            subschemas: Some(Box::new(SubschemaValidation {
                any_of: Some(vec![string_schema, obj.into()]),
                ..Default::default()
            })),
            ..Default::default()
        }
        .into()
    }
}

/// `xml` with the children of each `SequenceList` grouped by element name,
/// in document order within a name: ST 2067-3 §6.9 sets no order on the
/// Sequences, and the model reads the Sequences of one kind only when they
/// are next to each other. A linear scan of the (namespace-stripped) text,
/// with a plain depth count, so a deeply nested child costs no more than
/// its length.
fn group_sequence_lists(xml: &str) -> std::borrow::Cow<'_, str> {
    // The end of the markup at `i` (a tag, comment, PI or CDATA section),
    // and whether it opens (+1), closes (-1) or is complete (0).
    fn markup(s: &str, i: usize) -> Option<(usize, i32)> {
        let rest = &s[i..];
        for (open, close) in [
            ("<!--", "-->"),
            ("<![CDATA[", "]]>"),
            ("<?", "?>"),
            ("<!", ">"),
        ] {
            if rest.starts_with(open) {
                return Some((i + rest.find(close)? + close.len(), 0));
            }
        }
        let mut quote = None;
        for (k, c) in rest.char_indices().skip(1) {
            match (quote, c) {
                (Some(q), c) if c == q => quote = None,
                (Some(_), _) => {}
                (None, '"' | '\'') => quote = Some(c),
                (None, '>') => {
                    let kind = if rest.starts_with("</") {
                        -1
                    } else if rest[..k].ends_with('/') {
                        0
                    } else {
                        1
                    };
                    return Some((i + k + 1, kind));
                }
                _ => {}
            }
        }
        None
    }
    let name = |tag: &str| -> String {
        tag[1..]
            .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .next()
            .unwrap_or_default()
            .to_string()
    };
    let mut out = String::new();
    let mut done = 0;
    let mut from = 0;
    while let Some(off) = xml[from..].find("<SequenceList") {
        let open = from + off;
        let Some((body, 1)) = markup(xml, open) else {
            from = open + 1;
            continue;
        };
        if name(&xml[open..body]) != "SequenceList" {
            from = body;
            continue;
        }
        // Each child: its name and its text with the space before it.
        let mut children: Vec<(String, usize, usize)> = Vec::new();
        let mut i = body;
        let mut start = body;
        let mut end_of_list = None;
        while let Some(lt) = xml[i..].find('<').map(|o| i + o) {
            let Some((after, kind)) = markup(xml, lt) else {
                break;
            };
            match kind {
                -1 => {
                    end_of_list = Some(lt);
                    break;
                }
                0 => i = after,
                _ => {
                    let mut depth = 1usize;
                    let mut j = after;
                    while depth > 0 {
                        let Some(next) = xml[j..].find('<').map(|o| j + o) else {
                            break;
                        };
                        let Some((a, k)) = markup(xml, next) else {
                            break;
                        };
                        match k {
                            1 => depth += 1,
                            -1 => depth -= 1,
                            _ => {}
                        }
                        j = a;
                    }
                    if depth > 0 {
                        break;
                    }
                    children.push((name(&xml[lt..after]), start, j));
                    start = j;
                    i = j;
                }
            }
        }
        let Some(close) = end_of_list else {
            break;
        };
        let mut order: Vec<&str> = Vec::new();
        for (n, ..) in &children {
            if !order.contains(&n.as_str()) {
                order.push(n);
            }
        }
        let grouped = children.windows(2).all(|w| {
            w[0].0 == w[1].0
                || order.iter().position(|n| *n == w[0].0) < order.iter().position(|n| *n == w[1].0)
        });
        if !grouped {
            out.push_str(&xml[done..body]);
            for n in &order {
                for (_, s, e) in children.iter().filter(|(c, ..)| c == n) {
                    out.push_str(&xml[*s..*e]);
                }
            }
            out.push_str(&xml[start..close]);
            done = close;
        }
        from = close;
    }
    if done == 0 {
        return std::borrow::Cow::Borrowed(xml);
    }
    out.push_str(&xml[done..]);
    std::borrow::Cow::Owned(out)
}

// =============================================================================
// XML namespace stripping
// =============================================================================

/// Strip XML namespace prefixes so quick-xml/serde can match element names uniformly.
///
/// Converts `<r0:RGBADescriptor>` → `<RGBADescriptor>`, `</cc:MainImageSequence>` → `</MainImageSequence>`, etc.
/// Also strips `xmlns:prefix="..."` declarations (but preserves default `xmlns="..."`).
///
/// This is the same approach used by the TypeScript mapper (fast-xml-parser namespace stripping).
pub fn strip_xml_namespaces(xml: &str) -> String {
    use std::sync::LazyLock;
    // Strip namespace prefixes from element names: <ns:Element → <Element, </ns:Element → </Element
    static TAG_PREFIX_RE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"<(/?)(\w+):(\w)").unwrap());
    let result = TAG_PREFIX_RE.replace_all(xml, "<$1$3");
    // Strip xmlns:prefix="..." attribute declarations
    static XMLNS_PREFIX_RE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r#"\s+xmlns:\w+="[^"]*""#).unwrap());
    XMLNS_PREFIX_RE.replace_all(&result, "").to_string()
}

// =============================================================================
// LanguageString - String with optional language attribute
// =============================================================================

/// String with optional language attribute
#[derive(Debug, Default, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct LanguageString {
    pub text: String,
    pub language: Option<LanguageTag>, // RFC 5646 language tag
}

impl std::fmt::Display for LanguageString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(lang) = &self.language {
            write!(f, "{} ({})", self.text, lang)
        } else {
            write!(f, "{}", self.text)
        }
    }
}

// Helper to deserialize plain strings as LanguageString
impl<'de> Deserialize<'de> for LanguageString {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::{self, MapAccess, Visitor};
        use std::fmt;

        struct LanguageStringVisitor;

        impl<'de> Visitor<'de> for LanguageStringVisitor {
            type Value = LanguageString;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a string or an object with text and optional language")
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(LanguageString {
                    text: value.to_string(),
                    language: None,
                })
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut text = None;
                let mut language = None;

                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "$text" | "#text" | "$value" => {
                            if text.is_some() {
                                return Err(de::Error::duplicate_field("text"));
                            }
                            text = Some(map.next_value()?);
                        }
                        "@language" | "language" => {
                            if language.is_some() {
                                return Err(de::Error::duplicate_field("language"));
                            }
                            let raw: String = map.next_value()?;
                            let trimmed = raw.trim();
                            if !trimmed.is_empty() {
                                language = Some(LanguageTag::new(trimmed));
                            }
                        }
                        _ => {
                            // Ignore unknown fields
                            let _ = map.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }

                Ok(LanguageString {
                    text: text.unwrap_or_default(),
                    language,
                })
            }
        }

        deserializer.deserialize_any(LanguageStringVisitor)
    }
}

impl Serialize for LanguageString {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;

        if self.language.is_some() {
            let mut state = serializer.serialize_struct("LanguageString", 2)?;
            state.serialize_field("$text", &self.text)?;
            state.serialize_field("@language", &self.language)?;
            state.end()
        } else {
            serializer.serialize_str(&self.text)
        }
    }
}

#[cfg(feature = "jsonschema")]
impl schemars::JsonSchema for LanguageString {
    fn schema_name() -> String {
        "LanguageString".to_owned()
    }

    fn json_schema(gen: &mut schemars::gen::SchemaGenerator) -> schemars::schema::Schema {
        use schemars::schema::*;

        let string_schema = gen.subschema_for::<String>();
        let mut obj = SchemaObject {
            instance_type: Some(InstanceType::Object.into()),
            ..Default::default()
        };
        let obj_validation = obj.object();
        obj_validation
            .properties
            .insert("$text".to_owned(), gen.subschema_for::<String>());
        obj_validation.properties.insert(
            "@language".to_owned(),
            gen.subschema_for::<Option<String>>(),
        );
        obj_validation.required.insert("$text".to_owned());

        SchemaObject {
            subschemas: Some(Box::new(SubschemaValidation {
                any_of: Some(vec![string_schema, obj.into()]),
                ..Default::default()
            })),
            ..Default::default()
        }
        .into()
    }
}

// =============================================================================
// Locale types
// =============================================================================

/// LocaleList - Content locale information
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct LocaleList {
    #[serde(rename = "Locale", default)]
    pub locales: Vec<Locale>,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct Locale {
    #[serde(rename = "LanguageList", default)]
    pub language_list: Option<LanguageList>,

    #[serde(rename = "RegionList", default)]
    pub region_list: Option<RegionList>,

    #[serde(rename = "ContentMaturityRatingList", default)]
    pub content_maturity_rating_list: Option<ContentMaturityRatingList>,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct ContentMaturityRatingList {
    #[serde(rename = "ContentMaturityRating")]
    pub ratings: Vec<ContentMaturityRating>,
}

/// A single content maturity rating entry per ST 2067-3 / ST 2067-21 §5.1.3.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct ContentMaturityRating {
    #[serde(rename = "Agency")]
    pub agency: String,

    #[serde(rename = "Rating", default)]
    pub rating: Option<String>,

    #[serde(rename = "Audience", default)]
    pub audience: Option<AudienceElement>,
}

/// The `<Audience>` element carries an optional `scope` attribute.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct AudienceElement {
    #[serde(rename = "@scope", default)]
    pub scope: Option<String>,

    #[serde(rename = "$text", default)]
    pub text: Option<String>,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct LanguageList {
    #[serde(rename = "Language")]
    pub languages: Vec<LanguageTag>, // RFC 5646 language tags
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct RegionList {
    #[serde(rename = "Region")]
    pub regions: Vec<String>, // ISO 3166-1 country codes
}

// =============================================================================
// Extension Properties
// =============================================================================

/// The CPL's `ExtensionProperties`: ApplicationIdentification (the
/// Application IDs of every ST 2067-2 instance, space-separated), MaxCLL
/// and MaxFALL.
//
// ST 2067-3 (2013, 2016, 2020) types ExtensionProperties as
// `xs:any namespace="##other" processContents="lax" maxOccurs="unbounded"`:
// an unordered bag of foreign elements. It is read with an order-tolerant
// deserialiser (see the `Deserialize` impl) so that repeated or interleaved
// children never make the whole CPL unreadable; for a CPL read from XML,
// `application_identification` is then taken from the source in the
// ST 2067-2 namespaces only (`application_identification_values`).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct ExtensionProperties {
    #[serde(rename = "ApplicationIdentification", default)]
    pub application_identification: Option<String>,

    #[serde(rename = "MaxCLL", default)]
    pub max_cll: Option<u32>,

    #[serde(rename = "MaxFALL", default)]
    pub max_fall: Option<u32>,
}

/// Order-tolerant: each child is taken as it comes, so repeats need not be
/// adjacent (the derived impl fails with "duplicate field" on a
/// non-adjacent repeat, as quick-xml only gathers adjacent ones).
/// - `ApplicationIdentification`: every instance is read and their URI lists
///   (each an `xs:list` of URIs) are joined; ST 2067-2 §6.1 requires a single
///   instance, which the Core Constraints check
///   (`ST2067-2/ApplicationIdentificationDuplicate`).
/// - `MaxCLL` / `MaxFALL`: the first instance is kept; a repeat is read
///   (a non-integer value is still an error) and counted in the source by
///   [`count_max_cll_max_fall`], which ST 2067-21 checks
///   (`ST2067-21/MaxCLLMaxFALLRepeated`).
/// - Any other child is skipped, as `xs:any` allows.
///
/// Accepts the XML names and both JSON spellings (PascalCase and the JS
/// camelCase).
impl<'de> Deserialize<'de> for ExtensionProperties {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = ExtensionProperties;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("ExtensionProperties")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut app_ids: Vec<String> = Vec::new();
                let mut max_cll: Option<Option<u32>> = None;
                let mut max_fall: Option<Option<u32>> = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "ApplicationIdentification" | "applicationIdentification" => {
                            if let Some(s) = map.next_value::<Option<String>>()? {
                                app_ids.push(s.split_whitespace().collect::<Vec<_>>().join(" "));
                            }
                        }
                        "MaxCLL" | "maxCLL" => {
                            let v = map.next_value()?;
                            max_cll.get_or_insert(v);
                        }
                        "MaxFALL" | "maxFALL" => {
                            let v = map.next_value()?;
                            max_fall.get_or_insert(v);
                        }
                        _ => {
                            map.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(ExtensionProperties {
                    application_identification: (!app_ids.is_empty()).then(|| app_ids.join(" ")),
                    max_cll: max_cll.flatten(),
                    max_fall: max_fall.flatten(),
                })
            }
        }
        d.deserialize_map(V)
    }
}

// =============================================================================
// EssenceDescriptor types - proper deserialization of MXF metadata
// =============================================================================

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct EssenceDescriptorList {
    #[serde(rename = "EssenceDescriptor")]
    pub essence_descriptors: Vec<EssenceDescriptor>,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct EssenceDescriptor {
    #[serde(rename = "Id")]
    pub id: ImfUuid,

    #[serde(rename = "RGBADescriptor", default)]
    pub rgba_descriptor: Option<RGBADescriptor>,

    #[serde(rename = "CDCIDescriptor", default)]
    pub cdci_descriptor: Option<CDCIDescriptor>,

    #[serde(rename = "WAVEPCMDescriptor", default)]
    pub wave_pcm_descriptor: Option<WAVEPCMDescriptor>,

    #[serde(rename = "DCTimedTextDescriptor", default)]
    pub dc_timed_text_descriptor: Option<DCTimedTextDescriptor>,

    #[serde(rename = "IABEssenceDescriptor", default)]
    pub iab_essence_descriptor: Option<IABEssenceDescriptor>,

    #[serde(rename = "ISXDDataEssenceDescriptor", default)]
    pub isxd_data_essence_descriptor: Option<ISXDDataEssenceDescriptor>,
}

/// RGBA video descriptor (JPEG 2000 RGB content)
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct RGBADescriptor {
    #[serde(rename = "InstanceID", default)]
    pub instance_id: Option<String>,

    #[serde(rename = "DisplayWidth", default)]
    pub display_width: Option<u32>,

    #[serde(rename = "DisplayHeight", default)]
    pub display_height: Option<u32>,

    #[serde(rename = "StoredWidth", default)]
    pub stored_width: Option<u32>,

    #[serde(rename = "StoredHeight", default)]
    pub stored_height: Option<u32>,

    #[serde(
        rename = "SampleRate",
        default,
        deserialize_with = "de_helpers::de_optional_edit_rate"
    )]
    pub sample_rate: Option<EditRate>,

    #[serde(rename = "ImageAspectRatio", default)]
    pub image_aspect_ratio: Option<String>,

    #[serde(
        rename = "ColorPrimaries",
        default,
        deserialize_with = "de_helpers::de_optional_color_primaries"
    )]
    pub color_primaries: Option<ColorPrimaries>,

    #[serde(
        rename = "TransferCharacteristic",
        default,
        deserialize_with = "de_helpers::de_optional_transfer_characteristic"
    )]
    pub transfer_characteristic: Option<TransferCharacteristic>,

    #[serde(
        rename = "CodingEquations",
        default,
        deserialize_with = "de_helpers::de_optional_coding_equations"
    )]
    pub coding_equations: Option<CodingEquations>,

    #[serde(
        rename = "PictureCompression",
        default,
        deserialize_with = "de_helpers::de_optional_video_codec"
    )]
    pub picture_compression: Option<VideoCodec>,

    /// Generic Picture Essence Descriptor: Frame Layout
    /// "FullFrame" (00h, progressive) or "SeparateFields" (01h, interlaced)
    #[serde(rename = "FrameLayout", default)]
    pub frame_layout: Option<String>,

    /// Generic Picture Essence Descriptor: DisplayF2Offset
    #[serde(rename = "DisplayF2Offset", default)]
    pub display_f2_offset: Option<i32>,

    /// RGBA Descriptor: Component Max Ref (Table 10/11)
    #[serde(rename = "ComponentMaxRef", default)]
    pub component_max_ref: Option<u32>,

    /// RGBA Descriptor: Component Min Ref (Table 10/11)
    #[serde(rename = "ComponentMinRef", default)]
    pub component_min_ref: Option<u32>,

    /// RGBA Descriptor: Scanning Direction (Table 10)
    /// Shall be "ScanningDirection_LeftToRightTopToBottom" (00h)
    #[serde(rename = "ScanningDirection", default)]
    pub scanning_direction: Option<String>,

    /// Table 8: StoredF2Offset — shall not be present
    #[serde(rename = "StoredF2Offset", default)]
    pub stored_f2_offset: Option<i32>,

    /// Table 8: SampledWidth — shall not be present or shall be equal to StoredWidth
    #[serde(rename = "SampledWidth", default)]
    pub sampled_width: Option<u32>,

    /// Table 8: SampledHeight — shall not be present or shall be equal to StoredHeight
    #[serde(rename = "SampledHeight", default)]
    pub sampled_height: Option<u32>,

    /// Table 8: SampledXOffset — shall not be present or shall be 0
    #[serde(rename = "SampledXOffset", default)]
    pub sampled_x_offset: Option<u32>,

    /// Table 8: SampledYOffset — shall not be present or shall be 0
    #[serde(rename = "SampledYOffset", default)]
    pub sampled_y_offset: Option<u32>,

    /// Table 8: AlphaTransparency — shall not be present
    #[serde(rename = "AlphaTransparency", default)]
    pub alpha_transparency: Option<String>,

    /// Table 8: ImageAlignmentOffset — shall not be present. In RegXML the
    /// element is the register symbol, `ImageAlignmentFactor` (ST 377-1
    /// "Image Alignment Offset", UL 06.0E.2B.34.01.01.01.02.04.18.01.01).
    #[serde(
        rename = "ImageAlignmentOffset",
        alias = "ImageAlignmentFactor",
        default
    )]
    pub image_alignment_offset: Option<u32>,

    /// Table 8: ImageStartOffset — shall not be present
    #[serde(rename = "ImageStartOffset", default)]
    pub image_start_offset: Option<u32>,

    /// Table 8: ImageEndOffset — shall not be present
    #[serde(rename = "ImageEndOffset", default)]
    pub image_end_offset: Option<u32>,

    /// Table 8: FieldDominance — shall be present if interlaced, shall not be present if progressive
    #[serde(
        rename = "FieldDominance",
        default,
        deserialize_with = "de_helpers::de_optional_field_number"
    )]
    pub field_dominance: Option<u32>,

    /// Table 10: AlphaMaxRef — shall not be present
    #[serde(rename = "AlphaMaxRef", default)]
    pub alpha_max_ref: Option<u32>,

    /// Table 10: AlphaMinRef — shall not be present
    #[serde(rename = "AlphaMinRef", default)]
    pub alpha_min_ref: Option<u32>,

    /// Table 10: Palette — shall not be present
    #[serde(rename = "Palette", default)]
    pub palette: Option<String>,

    /// Table 10: PaletteLayout — shall not be present
    #[serde(
        rename = "PaletteLayout",
        default,
        deserialize_with = "de_helpers::de_present"
    )]
    pub palette_layout: Option<String>,

    /// Generic Picture Essence Descriptor: Signal Standard (ST 2065-5:2016
    /// Table 10: shall not be present)
    #[serde(rename = "SignalStandard", default)]
    pub signal_standard: Option<String>,

    /// Generic Picture Essence Descriptor: Active Format Descriptor
    /// (ST 2065-5:2016 Table 10: shall not be present)
    #[serde(rename = "ActiveFormatDescriptor", default)]
    pub active_format_descriptor: Option<String>,

    /// Generic Picture Essence Descriptor: Video Line Map
    #[serde(rename = "VideoLineMap", default)]
    pub video_line_map: Option<VideoLineMap>,

    /// File Descriptor: Essence Container label
    #[serde(rename = "ContainerFormat", default)]
    pub container_format: Option<String>,

    /// RGBA Descriptor: Pixel Layout
    #[serde(rename = "PixelLayout", default)]
    pub pixel_layout: Option<J2CLayout>,

    #[serde(rename = "LinkedTrackID", default)]
    pub linked_track_id: Option<u32>,

    #[serde(rename = "SubDescriptors", default)]
    pub sub_descriptors: Option<VideoSubDescriptors>,
}

/// CDCI video descriptor (YCbCr content)
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct CDCIDescriptor {
    #[serde(rename = "InstanceUID", alias = "InstanceID", default)]
    pub instance_id: Option<String>,

    #[serde(rename = "StoredWidth", default)]
    pub stored_width: Option<u32>,

    #[serde(rename = "StoredHeight", default)]
    pub stored_height: Option<u32>,

    #[serde(rename = "DisplayWidth", default)]
    pub display_width: Option<u32>,

    #[serde(rename = "DisplayHeight", default)]
    pub display_height: Option<u32>,

    #[serde(rename = "ActiveWidth", default)]
    pub active_width: Option<u32>,

    #[serde(rename = "ActiveHeight", default)]
    pub active_height: Option<u32>,

    #[serde(
        rename = "SampleRate",
        default,
        deserialize_with = "de_helpers::de_optional_edit_rate"
    )]
    pub sample_rate: Option<EditRate>,

    #[serde(rename = "ImageAspectRatio", default)]
    pub image_aspect_ratio: Option<String>,

    #[serde(
        rename = "ColorPrimaries",
        default,
        deserialize_with = "de_helpers::de_optional_color_primaries"
    )]
    pub color_primaries: Option<ColorPrimaries>,

    #[serde(
        rename = "TransferCharacteristic",
        default,
        deserialize_with = "de_helpers::de_optional_transfer_characteristic"
    )]
    pub transfer_characteristic: Option<TransferCharacteristic>,

    #[serde(
        rename = "CodingEquations",
        default,
        deserialize_with = "de_helpers::de_optional_coding_equations"
    )]
    pub coding_equations: Option<CodingEquations>,

    #[serde(
        rename = "PictureCompression",
        default,
        deserialize_with = "de_helpers::de_optional_video_codec"
    )]
    pub picture_compression: Option<VideoCodec>,

    #[serde(rename = "ComponentDepth", default)]
    pub component_depth: Option<u32>,

    /// Generic Picture Essence Descriptor: Frame Layout
    /// "FullFrame" (00h, progressive) or "SeparateFields" (01h, interlaced)
    #[serde(rename = "FrameLayout", default)]
    pub frame_layout: Option<String>,

    /// Generic Picture Essence Descriptor: DisplayF2Offset
    #[serde(rename = "DisplayF2Offset", default)]
    pub display_f2_offset: Option<i32>,

    /// CDCI Descriptor: Horizontal Subsampling (Table 12)
    /// 1 = 4:4:4, 2 = 4:2:2
    #[serde(rename = "HorizontalSubsampling", default)]
    pub horizontal_subsampling: Option<u32>,

    /// CDCI Descriptor: Vertical Subsampling (Table 12)
    /// Shall be 1
    #[serde(rename = "VerticalSubsampling", default)]
    pub vertical_subsampling: Option<u32>,

    /// CDCI Descriptor: Color Siting (Table 12)
    /// Shall be 0 (CoSiting) but some encoders write a label string (e.g. "CoSiting").
    #[serde(
        rename = "ColorSiting",
        default,
        deserialize_with = "de_helpers::de_optional_color_siting"
    )]
    pub color_siting: Option<u32>,

    /// CDCI Descriptor: Black Ref Level (Table 13)
    #[serde(rename = "BlackRefLevel", default)]
    pub black_ref_level: Option<u32>,

    /// CDCI Descriptor: White Ref Level (Table 13)
    #[serde(rename = "WhiteRefLevel", default)]
    pub white_ref_level: Option<u32>,

    /// CDCI Descriptor: Color Range (Table 13)
    #[serde(rename = "ColorRange", default)]
    pub color_range: Option<u32>,

    /// Table 8: StoredF2Offset — shall not be present
    #[serde(rename = "StoredF2Offset", default)]
    pub stored_f2_offset: Option<i32>,

    /// Table 8: SampledWidth — shall not be present or shall be equal to StoredWidth
    #[serde(rename = "SampledWidth", default)]
    pub sampled_width: Option<u32>,

    /// Table 8: SampledHeight — shall not be present or shall be equal to StoredHeight
    #[serde(rename = "SampledHeight", default)]
    pub sampled_height: Option<u32>,

    /// Table 8: SampledXOffset — shall not be present or shall be 0
    #[serde(rename = "SampledXOffset", default)]
    pub sampled_x_offset: Option<u32>,

    /// Table 8: SampledYOffset — shall not be present or shall be 0
    #[serde(rename = "SampledYOffset", default)]
    pub sampled_y_offset: Option<u32>,

    /// Table 8: AlphaTransparency — shall not be present
    #[serde(rename = "AlphaTransparency", default)]
    pub alpha_transparency: Option<String>,

    /// Table 8: ImageAlignmentOffset — shall not be present. In RegXML the
    /// element is the register symbol, `ImageAlignmentFactor` (ST 377-1
    /// "Image Alignment Offset", UL 06.0E.2B.34.01.01.01.02.04.18.01.01).
    #[serde(
        rename = "ImageAlignmentOffset",
        alias = "ImageAlignmentFactor",
        default
    )]
    pub image_alignment_offset: Option<u32>,

    /// Table 8: ImageStartOffset — shall not be present
    #[serde(rename = "ImageStartOffset", default)]
    pub image_start_offset: Option<u32>,

    /// Table 8: ImageEndOffset — shall not be present
    #[serde(rename = "ImageEndOffset", default)]
    pub image_end_offset: Option<u32>,

    /// Table 8: FieldDominance — shall be present if interlaced, shall not be present if progressive
    #[serde(
        rename = "FieldDominance",
        default,
        deserialize_with = "de_helpers::de_optional_field_number"
    )]
    pub field_dominance: Option<u32>,

    /// Table 12: ReversedByteOrder — shall not be present
    #[serde(rename = "ReversedByteOrder", default)]
    pub reversed_byte_order: Option<String>,

    /// Table 12: PaddingBits — shall not be present
    #[serde(rename = "PaddingBits", default)]
    pub padding_bits: Option<i32>,

    /// Table 12: AlphaSampleDepth — shall not be present
    #[serde(rename = "AlphaSampleDepth", default)]
    pub alpha_sample_depth: Option<u32>,

    /// File Descriptor: Essence Container label
    #[serde(rename = "ContainerFormat", default)]
    pub container_format: Option<String>,

    #[serde(rename = "LinkedTrackID", default)]
    pub linked_track_id: Option<u32>,

    #[serde(rename = "SubDescriptors", default)]
    pub sub_descriptors: Option<VideoSubDescriptors>,
}

/// SubDescriptors for video (RGBA/CDCI) descriptors
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct VideoSubDescriptors {
    /// Presence indicates Dolby Vision HDR
    #[serde(rename = "PHDRMetadataTrackSubDescriptor", default)]
    pub phdr_metadata_track_sub_descriptor: Option<PHDRMetadataTrackSubDescriptor>,

    /// JPEG 2000 Picture Sub Descriptor — Table 14 constraints
    #[serde(rename = "JPEG2000SubDescriptor", default)]
    pub jpeg2000_sub_descriptor: Option<JPEG2000SubDescriptor>,

    /// ST 379-2 §7 Container Constraints Sub Descriptor
    #[serde(rename = "ContainerConstraintsSubDescriptor", default)]
    pub container_constraints_sub_descriptor: Option<ContainerConstraintsSubDescriptor>,

    /// ST 2067-50 §8.2.4 ACES Picture SubDescriptors
    #[serde(rename = "ACESPictureSubDescriptor", default)]
    pub aces_picture_sub_descriptors: Vec<AcesPictureSubDescriptor>,

    /// ST 2067-50 §8.2.5 Target Frame SubDescriptors
    #[serde(rename = "TargetFrameSubDescriptor", default)]
    pub target_frame_sub_descriptors: Vec<TargetFrameSubDescriptor>,
}

/// Video Line Map of a Generic Picture Essence Descriptor (ST 377-1).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct VideoLineMap {
    #[serde(rename = "Int32", default)]
    pub values: Vec<i32>,
}

/// A chromaticity coordinate pair, kept as text (presence is what is checked).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct Chromaticity {
    #[serde(rename = "X", default)]
    pub x: Option<String>,
    #[serde(rename = "Y", default)]
    pub y: Option<String>,
}

/// Three color primaries (ThreeColorPrimaries).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct ThreeColorPrimaries {
    #[serde(rename = "ColorPrimary", default)]
    pub primaries: Vec<Chromaticity>,
}

/// ACES Picture SubDescriptor (ST 2067-50:2018 §8.2.4, Table 5).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct AcesPictureSubDescriptor {
    #[serde(rename = "InstanceID", alias = "InstanceUID", default)]
    pub instance_id: Option<String>,
    #[serde(rename = "ACESAuthoringInformation", default)]
    pub authoring_information: Option<String>,
    #[serde(rename = "ACESMasteringDisplayPrimaries", default)]
    pub mastering_display_primaries: Option<ThreeColorPrimaries>,
    #[serde(rename = "ACESMasteringDisplayWhitePointChromaticity", default)]
    pub mastering_display_white_point_chromaticity: Option<Chromaticity>,
    #[serde(rename = "ACESMasteringDisplayMaximumLuminance", default)]
    pub mastering_display_maximum_luminance: Option<String>,
    #[serde(rename = "ACESMasteringDisplayMinimumLuminance", default)]
    pub mastering_display_minimum_luminance: Option<String>,
}

/// Target Frame SubDescriptor (ST 2067-50:2018 §8.2.5, Table 7). Values
/// are kept as text so that a malformed value is reported, not a parse
/// failure.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct TargetFrameSubDescriptor {
    #[serde(rename = "InstanceID", alias = "InstanceUID", default)]
    pub instance_id: Option<String>,
    #[serde(rename = "TargetFrameAncillaryResourceID", default)]
    pub ancillary_resource_id: Option<String>,
    #[serde(rename = "MediaType", default)]
    pub media_type: Option<String>,
    #[serde(rename = "TargetFrameIndex", default)]
    pub index: Option<String>,
    #[serde(rename = "TargetFrameTransferCharacteristic", default)]
    pub transfer_characteristic: Option<String>,
    #[serde(rename = "TargetFrameColorPrimaries", default)]
    pub color_primaries: Option<String>,
    #[serde(rename = "TargetFrameComponentMaxRef", default)]
    pub component_max_ref: Option<String>,
    #[serde(rename = "TargetFrameComponentMinRef", default)]
    pub component_min_ref: Option<String>,
    #[serde(rename = "TargetFrameEssenceStreamID", default)]
    pub essence_stream_id: Option<String>,
    #[serde(rename = "ACESPictureSubDescriptorInstanceID", default)]
    pub aces_picture_sub_descriptor_instance_id: Option<String>,
    #[serde(rename = "TargetFrameViewingEnvironment", default)]
    pub viewing_environment: Option<String>,
}

/// JPEG 2000 Picture Sub Descriptor (ST 422 / ST 2067-21 Table 14)
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct JPEG2000SubDescriptor {
    #[serde(rename = "InstanceID", default)]
    pub instance_id: Option<String>,

    /// Decoder capabilities (Rsiz)
    #[serde(rename = "Rsiz", default)]
    pub rsiz: Option<u32>,

    /// Image width (Xsiz)
    #[serde(rename = "Xsiz", default)]
    pub xsiz: Option<u32>,

    /// Image height (Ysiz)
    #[serde(rename = "Ysiz", default)]
    pub ysiz: Option<u32>,

    /// Image X offset (XOsiz)
    #[serde(rename = "XOsiz", default)]
    pub xo_siz: Option<u32>,

    /// Image Y offset (YOsiz)
    #[serde(rename = "YOsiz", default)]
    pub yo_siz: Option<u32>,

    /// Tile width (XTsiz)
    #[serde(rename = "XTsiz", default)]
    pub xt_siz: Option<u32>,

    /// Tile height (YTsiz)
    #[serde(rename = "YTsiz", default)]
    pub yt_siz: Option<u32>,

    /// Tile X offset (XTOsiz)
    #[serde(rename = "XTOsiz", default)]
    pub xto_siz: Option<u32>,

    /// Tile Y offset (YTOsiz)
    #[serde(rename = "YTOsiz", default)]
    pub yto_siz: Option<u32>,

    /// Number of components (Csiz)
    #[serde(rename = "Csiz", default)]
    pub csiz: Option<u32>,

    /// Table 14: Coding Style — shall be present
    #[serde(rename = "CodingStyleDefault", default)]
    pub coding_style_default: Option<String>,

    /// Quantization Default
    #[serde(rename = "QuantizationDefault", default)]
    pub quantization_default: Option<String>,

    /// Table 14: J2CLayout — shall be present (§6.5.2)
    #[serde(rename = "J2CLayout", default)]
    pub j2c_layout: Option<J2CLayout>,

    /// Table 14: J2KExtendedCapabilities — shall be present if ISO/IEC 15444-15 coding
    #[serde(rename = "J2KExtendedCapabilities", default)]
    pub j2k_extended_capabilities: Option<J2KExtendedCapabilities>,

    /// Picture component sizing information
    #[serde(rename = "PictureComponentSizing", default)]
    pub picture_component_sizing: Option<PictureComponentSizing>,
}

/// J2CLayout — pixel component layout for JPEG 2000 (§6.5.2)
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct J2CLayout {
    #[serde(rename = "RGBAComponent", default)]
    pub components: Vec<RGBALayoutComponent>,
}

/// RGBA component entry within J2CLayout or PixelLayout
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct RGBALayoutComponent {
    /// Absent in intentionally malformed corpus files (e.g. RGBAError1).
    /// Default to empty string so the parser succeeds; the validator flags missing codes.
    #[serde(rename = "Code", default)]
    pub code: String,

    #[serde(rename = "ComponentSize", default)]
    pub component_size: u32,
}

/// J2K Extended Capabilities (ISO/IEC 15444-15)
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct J2KExtendedCapabilities {
    /// Profile capabilities (Pcap)
    #[serde(rename = "Pcap", default)]
    pub pcap: Option<u64>,

    /// Codestream capabilities (Ccap^i), one UInt16 per Pcap bit set, in
    /// increasing order of i (ISO/IEC 15444-1 CAP marker).
    #[serde(rename = "Ccapi", default)]
    pub ccapi: Option<J2KCcapi>,
}

/// `Ccapi` array of `J2KExtendedCapabilities`.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct J2KCcapi {
    #[serde(rename = "UInt16", default)]
    pub values: Vec<u16>,
}

impl J2KExtendedCapabilities {
    /// The Ccap^15 word (ISO/IEC 15444-15 capabilities), when Pcap^15 is
    /// set and the matching Ccapi entry is present.
    ///
    /// Pcap^i is bit (32 - i) of Pcap; Ccapi lists one entry per set bit
    /// in increasing order of i, so Ccap^15 follows the entries for the
    /// set bits of parts 1..=14 (bits 31..=18).
    pub fn ccap15(&self) -> Option<u16> {
        let pcap = u32::try_from(self.pcap?).ok()?;
        if pcap & (1 << 17) == 0 {
            return None;
        }
        let index = (pcap >> 18).count_ones() as usize;
        self.ccapi.as_ref()?.values.get(index).copied()
    }
}

/// Picture component sizing information
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct PictureComponentSizing {
    #[serde(rename = "J2KComponentSizing", default)]
    pub components: Vec<J2KComponentSizing>,
}

/// Individual J2K component sizing
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct J2KComponentSizing {
    /// Component bit depth minus 1
    #[serde(rename = "Ssiz", default)]
    pub ssiz: Option<u32>,

    /// Horizontal separation of sample
    #[serde(rename = "XRSiz", default)]
    pub xr_siz: Option<u32>,

    /// Vertical separation of sample
    #[serde(rename = "YRSiz", default)]
    pub yr_siz: Option<u32>,
}

/// PHDR (Dolby Vision) metadata track sub-descriptor
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct PHDRMetadataTrackSubDescriptor {
    #[serde(rename = "InstanceID", default)]
    pub instance_id: Option<String>,

    #[serde(rename = "PHDRMetadataTrackSubDescriptor_DataDefinition", default)]
    pub data_definition: Option<String>,

    #[serde(rename = "PHDRMetadataTrackSubDescriptor_SimplePayloadSID", default)]
    pub simple_payload_sid: Option<u32>,

    #[serde(rename = "PHDRMetadataTrackSubDescriptor_SourceTrackID", default)]
    pub source_track_id: Option<u32>,
}

/// WAVE PCM audio descriptor
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct WAVEPCMDescriptor {
    #[serde(rename = "InstanceID", alias = "InstanceUID", default)]
    pub instance_id: Option<String>,

    #[serde(
        rename = "SampleRate",
        default,
        deserialize_with = "de_helpers::de_optional_edit_rate"
    )]
    pub sample_rate: Option<EditRate>,

    #[serde(
        rename = "AudioSampleRate",
        default,
        deserialize_with = "de_helpers::de_optional_edit_rate"
    )]
    pub audio_sample_rate: Option<EditRate>,

    #[serde(rename = "ChannelCount", default)]
    pub channel_count: Option<u32>,

    #[serde(rename = "QuantizationBits", default)]
    pub quantization_bits: Option<u32>,

    #[serde(rename = "LinkedTrackID", default)]
    pub linked_track_id: Option<u32>,

    /// ST 2067-2 Annex F (2013, 2016) / Annex E (2020): the edit rate of
    /// the image the audio is designed to sync to (§5.3.5 Table 6).
    #[serde(
        rename = "ReferenceImageEditRate",
        default,
        deserialize_with = "de_helpers::de_lenient_optional_edit_rate"
    )]
    pub reference_image_edit_rate: Option<EditRate>,

    /// ST 2067-2 Annex F (2013, 2016) / Annex E (2020): the reference
    /// alignment level of the audio in dBFS (§5.3.5 Table 6), as written.
    #[serde(rename = "ReferenceAudioAlignmentLevel", default)]
    pub reference_audio_alignment_level: Option<String>,

    #[serde(rename = "SubDescriptors", default)]
    pub sub_descriptors: Option<AudioSubDescriptors>,
}

/// SubDescriptors for audio (WAVEPCMDescriptor)
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct AudioSubDescriptors {
    /// The first SoundfieldGroupLabelSubDescriptor (ST 2067-2 §5.3.6.3
    /// allows one; more are reported from the Track File).
    #[serde(rename = "SoundfieldGroupLabelSubDescriptor", default)]
    pub soundfield_group_label_sub_descriptor: Option<SoundfieldGroupLabelSubDescriptor>,
}

/// Order-tolerant, like [`ExtensionProperties`]: the first
/// SoundfieldGroupLabelSubDescriptor is kept and later ones are skipped,
/// whatever sits between them (quick-xml gathers only adjacent repeats,
/// so the derived impl fails with "duplicate field" on `[SFG, ACL, SFG]`).
/// Other sub descriptors are skipped.
impl<'de> Deserialize<'de> for AudioSubDescriptors {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = AudioSubDescriptors;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("SubDescriptors")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut sfg: Option<Option<SoundfieldGroupLabelSubDescriptor>> = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "SoundfieldGroupLabelSubDescriptor"
                        | "soundfieldGroupLabelSubDescriptor"
                            if sfg.is_none() =>
                        {
                            sfg = Some(if de_helpers::in_json_mode() {
                                map.next_value()?
                            } else {
                                Some(map.next_value()?)
                            });
                        }
                        _ => {
                            map.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(AudioSubDescriptors {
                    soundfield_group_label_sub_descriptor: sfg.flatten(),
                })
            }
        }
        d.deserialize_map(V)
    }
}

/// Soundfield group label sub-descriptor — contains language and audio content kind
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct SoundfieldGroupLabelSubDescriptor {
    #[serde(
        rename = "MCATagSymbol",
        default,
        deserialize_with = "de_helpers::de_optional_mca_tag_symbol"
    )]
    pub mca_tag_symbol: Option<McaTagSymbol>,

    #[serde(rename = "MCATagName", default)]
    pub mca_tag_name: Option<String>,

    #[serde(rename = "MCAAudioContentKind", default)]
    pub mca_audio_content_kind: Option<String>,

    /// RFC 5646 language tag — field name varies between vendors
    #[serde(
        rename = "RFC5646SpokenLanguage",
        alias = "RFC5646AudioLanguageCode",
        default,
        deserialize_with = "de_helpers::de_optional_language_tag"
    )]
    pub rfc5646_spoken_language: Option<LanguageTag>,
}

/// DC Timed Text descriptor (subtitles/captions)
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct DCTimedTextDescriptor {
    #[serde(rename = "InstanceID", alias = "InstanceUID", default)]
    pub instance_id: Option<String>,

    #[serde(rename = "LinkedTrackID", default)]
    pub linked_track_id: Option<u32>,

    #[serde(
        rename = "SampleRate",
        default,
        deserialize_with = "de_helpers::de_optional_edit_rate"
    )]
    pub sample_rate: Option<EditRate>,

    /// Comma-separated RFC 5646 language tags for this timed text track
    #[serde(
        rename = "RFC5646LanguageTagList",
        default,
        deserialize_with = "de_helpers::de_language_tag_list"
    )]
    pub rfc5646_language_tag_list: Vec<LanguageTag>,

    #[serde(rename = "NamespaceURI", default)]
    pub namespace_uri: Option<String>,
}

/// IAB (Immersive Audio Bitstream) essence descriptor — Dolby Atmos
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct IABEssenceDescriptor {
    #[serde(rename = "InstanceID", alias = "InstanceUID", default)]
    pub instance_id: Option<String>,

    #[serde(rename = "LinkedTrackID", default)]
    pub linked_track_id: Option<u32>,

    #[serde(
        rename = "SampleRate",
        default,
        deserialize_with = "de_helpers::de_optional_edit_rate"
    )]
    pub sample_rate: Option<EditRate>,

    #[serde(
        rename = "AudioSampleRate",
        default,
        deserialize_with = "de_helpers::de_optional_edit_rate"
    )]
    pub audio_sample_rate: Option<EditRate>,

    #[serde(rename = "ChannelCount", default)]
    pub channel_count: Option<u32>,

    /// ST 2067-201 §5.9: QuantizationBits shall be 24.
    #[serde(rename = "QuantizationBits", default)]
    pub quantization_bits: Option<u32>,

    /// ST 2067-201 §5.3: ContainerFormat shall be the IAB essence container UL.
    #[serde(rename = "ContainerFormat", default)]
    pub container_format: Option<String>,

    #[serde(rename = "SoundCompression", default)]
    pub sound_compression: Option<String>,

    /// ST 2067-201 §5.9: Codec item shall NOT be present.
    #[serde(rename = "Codec", default)]
    pub codec: Option<String>,

    /// ST 2067-201 §5.9: if present, ElectrospatialFormulation shall be 15
    /// (multi-channel mode default). Kept as written: RegXML writes the
    /// enumeration as its register symbol (`ElectroSpatialFormulation_MultiChannelMode`),
    /// some writers as the number. See
    /// [`IABEssenceDescriptor::electrospatial_formulation_value`].
    #[serde(rename = "ElectrospatialFormulation", default)]
    pub electrospatial_formulation: Option<String>,

    #[serde(rename = "SubDescriptors", default)]
    pub sub_descriptors: Option<IABSubDescriptors>,
}

impl IABEssenceDescriptor {
    /// The numeric value of `ElectrospatialFormulation`: the number as
    /// written, or the value of its ElectroSpatialFormulation register symbol
    /// (SMPTE Types register, `resources/registers/Types.xml`). `None` when
    /// absent or neither a number nor a known symbol.
    pub fn electrospatial_formulation_value(&self) -> Option<u32> {
        let raw = self.electrospatial_formulation.as_deref()?.trim();
        if let Ok(n) = raw.parse::<u32>() {
            return Some(n);
        }
        ELECTROSPATIAL_FORMULATION_SYMBOLS
            .iter()
            .find(|(symbol, _)| *symbol == raw)
            .map(|(_, value)| *value)
    }
}

/// The ElectroSpatialFormulation enumeration of the SMPTE Types register
/// (`resources/registers/Types.xml`, Symbol and Value of each Facet).
const ELECTROSPATIAL_FORMULATION_SYMBOLS: &[(&str, u32)] = &[
    ("ElectroSpatialFormulation_Default", 0),
    ("ElectroSpatialFormulation_TwoChannelMode", 1),
    ("ElectroSpatialFormulation_SingleChannelMode", 2),
    ("ElectroSpatialFormulation_PrimarySecondaryMode", 3),
    ("ElectroSpatialFormulation_StereophonicMode", 4),
    (
        "ElectroSpatialFormulation_SingleChannelDoubleSamplingFrequencyMode",
        7,
    ),
    (
        "ElectroSpatialFormulation_StereoLeftChannelDoubleSamplingFrequencyMode",
        8,
    ),
    (
        "ElectroSpatialFormulation_StereoRightChannelDoubleSamplingFrequencyMode",
        9,
    ),
    ("ElectroSpatialFormulation_MultiChannelMode", 15),
];

/// SubDescriptors for IAB essence
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct IABSubDescriptors {
    #[serde(
        rename = "IABSoundfieldLabelSubDescriptor",
        default,
        deserialize_with = "de_helpers::de_first_of"
    )]
    pub iab_soundfield_label_sub_descriptor: Option<IABSoundfieldLabelSubDescriptor>,

    /// ST 2067-201:2026 Annex E — IAB Channel SubDescriptor entries.
    /// Optional in 2021 (and earlier — silently dropped), recommended
    /// in 2026 ("should contain one instance for each channel of each
    /// BedDefinition"). Captured as a raw count via a bag struct so
    /// downstream code can probe presence without the parser needing
    /// to model every field defined in Annex E Table E.1.
    #[serde(rename = "IABChannelSubDescriptor", default)]
    pub iab_channel_sub_descriptors: Vec<IABChannelSubDescriptor>,
}

/// Presence-only stub for ST 2067-201:2026 Annex E `IABChannelSubDescriptor`.
///
/// The 2026 spec defines the full item set in Table E.1
/// (`IABBedMetaID`, `IABChannelID`, `IABAudioDescription`,
/// `IABAudioDescriptionText`); imferno's CPL parser only needs to count
/// occurrences to fire the `IabChannelSubDescriptorRecommended` notice,
/// so the inner shape is intentionally permissive — any nested content
/// deserialises into the catch-all map without affecting presence.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct IABChannelSubDescriptor {
    /// Annex E §E.2 — IAB Bed MetaID of the associated BedDefinition.
    #[serde(rename = "IABBedMetaID", default)]
    pub bed_meta_id: Option<u32>,
    /// Annex E §E.2 — Channel ID within the bed.
    #[serde(rename = "IABChannelID", default)]
    pub channel_id: Option<u32>,
}

/// IAB soundfield label sub-descriptor — contains language for Atmos tracks
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct IABSoundfieldLabelSubDescriptor {
    #[serde(rename = "InstanceID", alias = "InstanceUID", default)]
    pub instance_id: Option<String>,

    #[serde(
        rename = "MCATagSymbol",
        default,
        deserialize_with = "de_helpers::de_optional_mca_tag_symbol"
    )]
    pub mca_tag_symbol: Option<McaTagSymbol>,

    #[serde(rename = "MCATagName", default)]
    pub mca_tag_name: Option<String>,

    /// ST 2067-201 §5.9: MCALabelDictionaryID shall be `urn:smpte:ul:060e2b34.0401010d.03020221.00000000`.
    #[serde(rename = "MCALabelDictionaryID", default)]
    pub mca_label_dictionary_id: Option<String>,

    #[serde(
        rename = "RFC5646SpokenLanguage",
        alias = "RFC5646AudioLanguageCode",
        default,
        deserialize_with = "de_helpers::de_optional_language_tag"
    )]
    pub rfc5646_spoken_language: Option<LanguageTag>,
}

/// SubDescriptors for ISXD essence descriptor
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct IsxdSubDescriptors {
    /// ST 2067-202: ContainerConstraintsSubDescriptor shall be present.
    #[serde(rename = "ContainerConstraintsSubDescriptor", default)]
    pub container_constraints_sub_descriptor: Option<ContainerConstraintsSubDescriptor>,
}

/// ContainerConstraintsSubDescriptor — presence required by ST 2067-202 §5
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct ContainerConstraintsSubDescriptor {
    #[serde(rename = "InstanceID", alias = "InstanceUID", default)]
    pub instance_id: Option<String>,
}

/// ISXD (Isochronous Stream of XML Documents, ST 2067-202) data essence descriptor
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct ISXDDataEssenceDescriptor {
    #[serde(rename = "InstanceID", alias = "InstanceUID", default)]
    pub instance_id: Option<String>,

    #[serde(rename = "LinkedTrackID", default)]
    pub linked_track_id: Option<u32>,

    #[serde(
        rename = "SampleRate",
        default,
        deserialize_with = "de_helpers::de_optional_edit_rate"
    )]
    pub sample_rate: Option<EditRate>,

    /// ST 2067-202 §9.1: the Essence Container UL shall be the Frame
    /// Wrapped ISXD Container UL (Table 3).
    #[serde(rename = "ContainerFormat", default)]
    pub container_format: Option<String>,

    #[serde(rename = "DataEssenceCoding", default)]
    pub data_essence_coding: Option<String>,

    #[serde(rename = "NamespaceURI", default)]
    pub namespace_uri: Option<String>,

    #[serde(rename = "SubDescriptors", default)]
    pub sub_descriptors: Option<IsxdSubDescriptors>,
}

// =============================================================================
// Root CPL structure
// =============================================================================

/// Root CPL structure — defines a complete IMF composition.
///
/// The parser is lenient: a CPL parses as long as it has `<Id>`,
/// `<IssueDate>`, `<ContentTitle>` and `<SegmentList>` (ST 2067-3 §6.1,
/// §6.3, §6.7, §6.17). Every other element is optional here, including
/// those the specification requires (`<ContentKind>`, which takes a default
/// when absent, `<ContentVersionList>`, `<EssenceDescriptorList>` per
/// ST 2067-2 §6.1.5, `<EditRate>` and `<LocaleList>`): the validator reports
/// a missing required element as a finding, so a non-conformant CPL can
/// still be inspected.
///
/// Fields carry the names of the CPL's XML elements (`ContentTitle`, one
/// `Segment` per entry of `SegmentList`), as the CLI's JSON output shows
/// them. The JavaScript packages name them in camelCase, with repeated
/// elements as plural lists (`contentTitle`, `segmentList.segments`).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct CompositionPlaylist {
    /// The SMPTE spec version detected from the root xmlns of the CPL XML.
    /// Set after deserialization by `parse_cpl()`.
    #[serde(skip)]
    pub namespace: CplNamespace,

    #[serde(rename = "Id")]
    #[cfg_attr(feature = "typescript", ts(rename = "id"))]
    pub id: ImfUuid,

    #[serde(rename = "Annotation", default)]
    #[cfg_attr(feature = "typescript", ts(rename = "annotation"))]
    pub annotation: Option<LanguageString>,

    #[serde(rename = "IssueDate")]
    #[cfg_attr(feature = "typescript", ts(rename = "issueDate"))]
    pub issue_date: String, // ISO 8601 datetime

    #[serde(rename = "Issuer", default)]
    #[cfg_attr(feature = "typescript", ts(rename = "issuer"))]
    pub issuer: Option<LanguageString>,

    #[serde(rename = "Creator", default)]
    #[cfg_attr(feature = "typescript", ts(rename = "creator"))]
    pub creator: Option<LanguageString>,

    #[serde(rename = "ContentOriginator", default)]
    #[cfg_attr(feature = "typescript", ts(rename = "contentOriginator"))]
    pub content_originator: Option<LanguageString>,

    #[serde(rename = "ContentTitle")]
    #[cfg_attr(feature = "typescript", ts(rename = "contentTitle"))]
    pub content_title: LanguageString,

    #[serde(rename = "ContentKind", default = "default_content_kind")]
    #[cfg_attr(feature = "typescript", ts(rename = "contentKind"))]
    pub content_kind: ContentKindElement,

    #[serde(rename = "ContentVersionList", default)]
    #[cfg_attr(feature = "typescript", ts(rename = "contentVersionList"))]
    pub content_version_list: Option<ContentVersionList>,

    #[serde(rename = "EssenceDescriptorList", default)]
    #[cfg_attr(feature = "typescript", ts(rename = "essenceDescriptorList"))]
    pub essence_descriptor_list: Option<EssenceDescriptorList>,

    #[serde(
        rename = "EditRate",
        default,
        deserialize_with = "de_helpers::de_optional_edit_rate"
    )]
    #[cfg_attr(feature = "typescript", ts(rename = "editRate"))]
    pub edit_rate: Option<EditRate>,

    #[serde(rename = "TotalRunningTime", default)]
    #[cfg_attr(feature = "typescript", ts(rename = "totalRunningTime"))]
    pub total_running_time: Option<String>,

    #[serde(rename = "LocaleList", default)]
    #[cfg_attr(feature = "typescript", ts(rename = "localeList"))]
    pub locale_list: Option<LocaleList>,

    #[serde(rename = "ExtensionProperties", default)]
    #[cfg_attr(feature = "typescript", ts(rename = "extensionProperties"))]
    pub extension_properties: Option<ExtensionProperties>,

    #[serde(rename = "CompositionTimecode", default)]
    #[cfg_attr(feature = "typescript", ts(rename = "compositionTimecode"))]
    pub composition_timecode: Option<CompositionTimecode>,

    /// Whether the original CPL XML contained a `<Signer>` element.
    /// Set by `parse_cpl()` from raw XML before namespace stripping.
    #[serde(skip)]
    pub has_signer: bool,

    /// Whether the original CPL XML contained a `<Signature>` element.
    /// Set by `parse_cpl()` from raw XML before namespace stripping.
    #[serde(skip)]
    pub has_signature: bool,

    /// The Id of the AssetMap asset this CPL was loaded through, set by the
    /// package loader when a Packing List lists that Id (so it is the Id the
    /// Packing List uses for the CPL). `None` for a CPL parsed on its own or
    /// listed by no loaded Packing List. The core constraints compare it with
    /// `id` (Asset Identification, ST 2067-2 2013 §7.2, 2016/2020 §7.3.1).
    #[serde(skip)]
    pub assetmap_asset_id: Option<ImfUuid>,

    /// The raw CPL XML as parsed, retained so callers running through
    /// `validate_cpl(&cpl)` can transparently invoke the runtime-XSD
    /// validator (which needs the unparsed source). Set by `parse_cpl()`.
    /// `None` when the struct was built via JSON deserialization or
    /// manual construction.
    #[serde(skip)]
    pub source_xml: Option<String>,

    /// Why the source XML could not be read to its end while its Extension
    /// Sequences were collected (it is not well-formed), set by
    /// `parse_cpl()`. Extension Sequences after that point, and their
    /// references, are unknown.
    #[serde(skip)]
    pub extension_sequence_scan_error: Option<String>,

    /// The CPL's bytes are not UTF-8 text; it was read with the invalid
    /// bytes replaced (ST 2067-3 §5.2, reported by the validator).
    #[serde(skip)]
    pub not_utf8: bool,

    /// The CPL is encoded in UTF-16 and was decoded to be read (ST 2067-3
    /// §5.2, reported by the validator).
    #[serde(skip)]
    pub utf16: bool,

    #[serde(rename = "SegmentList")]
    #[cfg_attr(feature = "typescript", ts(rename = "segmentList"))]
    pub segment_list: SegmentList,
}

// =============================================================================
// CompositionTimecode
// =============================================================================

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct CompositionTimecode {
    #[serde(rename = "TimecodeDropFrame")]
    pub timecode_drop_frame: Option<bool>,

    #[serde(rename = "TimecodeRate")]
    pub timecode_rate: Option<u32>,

    #[serde(rename = "TimecodeStartAddress")]
    pub timecode_start_address: Option<String>,
}

// =============================================================================
// Content Version types
// =============================================================================

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct ContentVersionList {
    #[serde(rename = "ContentVersion")]
    pub content_versions: Vec<ContentVersion>,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct ContentVersion {
    #[serde(rename = "Id")]
    pub id: String,

    #[serde(rename = "LabelText", default)]
    pub label_text: Option<LanguageString>,
}

// =============================================================================
// Segment and Sequence types
// =============================================================================

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct SegmentList {
    #[serde(rename = "Segment", default)]
    pub segments: Vec<Segment>,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct Segment {
    #[serde(rename = "Id")]
    pub id: ImfUuid,

    #[serde(rename = "SequenceList")]
    pub sequence_list: SequenceList,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct SequenceList {
    #[serde(rename = "MarkerSequence", default)]
    pub marker_sequences: Vec<MarkerSequence>,

    #[serde(rename = "MainImageSequence", default)]
    pub main_image_sequences: Vec<MainImageSequence>,

    #[serde(rename = "MainAudioSequence", default)]
    pub main_audio_sequences: Vec<MainAudioSequence>,

    #[serde(rename = "SubtitlesSequence", alias = "MainSubtitleSequence", default)]
    pub subtitles_sequences: Vec<SubtitlesSequence>,

    #[serde(rename = "HearingImpairedCaptionsSequence", default)]
    pub hearing_impaired_captions_sequences: Vec<HearingImpairedCaptionsSequence>,

    /// ST 2067-2 Table 14 (all editions).
    #[serde(rename = "VisuallyImpairedTextSequence", default)]
    pub visually_impaired_text_sequences: Vec<VisuallyImpairedTextSequence>,

    /// ST 2067-2 Table 14 (all editions).
    #[serde(rename = "CommentarySequence", default)]
    pub commentary_sequences: Vec<CommentarySequence>,

    /// ST 2067-2 Table 14 (all editions).
    #[serde(rename = "KaraokeSequence", default)]
    pub karaoke_sequences: Vec<KaraokeSequence>,

    #[serde(rename = "ForcedNarrativeSequence", default)]
    pub forced_narrative_sequences: Vec<ForcedNarrativeSequence>,

    #[serde(rename = "IABSequence", default)]
    pub iab_sequences: Vec<IABSequence>,

    #[serde(rename = "ISXDSequence", default)]
    pub isxd_sequences: Vec<ISXDSequence>,

    /// Sequences whose element imferno does not model (ST 2067-3 §6.9.3
    /// Extension Sequences, e.g. ST 2067-203 `MGASADMSignalSequence` or
    /// ST 2067-2 `AncillaryDataSequence`), in document order. Filled by
    /// [`parse_cpl`] from the source XML so their EssenceDescriptor and
    /// Track File references resolve; no other rules are applied to them.
    #[serde(rename = "ExtensionSequence", default)]
    pub extension_sequences: Vec<ExtensionSequence>,

    /// Sequences imferno does not model that it could not read into the
    /// model, in document order: those not of SequenceType (ST 2067-3
    /// §6.9.3: every element in SequenceList shall derive from
    /// SequenceType) and those of a derived type the model cannot hold.
    /// Kept so they are reported, not dropped; their recovered references
    /// only suppress findings.
    /// Filled by [`parse_cpl`]; not serialised.
    #[serde(skip)]
    pub unreadable_extension_sequences: Vec<UnreadableExtensionSequence>,
}

impl SequenceList {
    /// Every modelled Sequence, markers included, with its element name.
    /// Extension Sequences are not included.
    pub fn modelled_sequences(&self) -> Vec<(&dyn SequenceAccess, &'static str)> {
        let mut v: Vec<(&dyn SequenceAccess, &'static str)> = Vec::new();
        for s in &self.main_image_sequences {
            v.push((s, "MainImageSequence"));
        }
        for s in &self.main_audio_sequences {
            v.push((s, "MainAudioSequence"));
        }
        for s in &self.subtitles_sequences {
            v.push((s, "SubtitlesSequence"));
        }
        for s in &self.hearing_impaired_captions_sequences {
            v.push((s, "HearingImpairedCaptionsSequence"));
        }
        for s in &self.visually_impaired_text_sequences {
            v.push((s, "VisuallyImpairedTextSequence"));
        }
        for s in &self.commentary_sequences {
            v.push((s, "CommentarySequence"));
        }
        for s in &self.karaoke_sequences {
            v.push((s, "KaraokeSequence"));
        }
        for s in &self.forced_narrative_sequences {
            v.push((s, "ForcedNarrativeSequence"));
        }
        for s in &self.iab_sequences {
            v.push((s, "IABSequence"));
        }
        for s in &self.isxd_sequences {
            v.push((s, "ISXDSequence"));
        }
        for s in &self.marker_sequences {
            v.push((s, "MarkerSequence"));
        }
        v
    }

    /// Every non-marker Sequence that can reference Track Files and
    /// EssenceDescriptors: the modelled ones and the Extension Sequences.
    pub fn referencing_sequences(&self) -> Vec<&dyn SequenceAccess> {
        let mut v = self.all_sequences();
        for s in &self.extension_sequences {
            v.push(s);
        }
        v
    }

    /// Every TrackFileId referenced by a non-marker Sequence read into the
    /// model, Extension Sequences included. These references may raise
    /// findings (ST 2067-2 §6.8, ST 2067-9 §5).
    /// The TrackFileId of a stereoscopic Resource is that of each eye.
    pub fn referenced_track_file_ids(&self) -> Vec<ImfUuid> {
        self.referencing_sequences()
            .into_iter()
            .flat_map(|seq| {
                seq.resource_list().resources.iter().flat_map(|r| {
                    r.track_file_id.into_iter().chain(
                        r.stereo_eyes()
                            .into_iter()
                            .filter_map(|(_, eye)| eye.track_file_id),
                    )
                })
            })
            .collect()
    }

    /// [`Self::referenced_track_file_ids`] plus the references recovered,
    /// best effort, from Sequences that could not be read into the model.
    /// Only for suppressing findings (a Track File is referenced), never
    /// for raising them.
    pub fn possibly_referenced_track_file_ids(&self) -> Vec<ImfUuid> {
        let mut v = self.referenced_track_file_ids();
        for u in &self.unreadable_extension_sequences {
            v.extend_from_slice(&u.track_file_ids);
        }
        v
    }

    /// Every SourceEncoding referenced by a non-marker Sequence read into
    /// the model, Extension Sequences included, plus the references
    /// recovered, best effort, from Sequences that could not be read into
    /// the model. Only for suppressing findings (an EssenceDescriptor is
    /// referenced), never for raising them.
    pub fn possibly_referenced_source_encodings(&self) -> Vec<ImfUuid> {
        let mut v: Vec<ImfUuid> = self
            .referencing_sequences()
            .into_iter()
            .flat_map(|seq| {
                seq.resource_list().resources.iter().flat_map(|r| {
                    r.source_encoding.into_iter().chain(
                        r.stereo_eyes()
                            .into_iter()
                            .filter_map(|(_, eye)| eye.source_encoding),
                    )
                })
            })
            .collect();
        for u in &self.unreadable_extension_sequences {
            v.extend_from_slice(&u.source_encodings);
        }
        v
    }

    /// Return all non-marker sequences as trait objects.
    pub fn all_sequences(&self) -> Vec<&dyn SequenceAccess> {
        let mut v: Vec<&dyn SequenceAccess> = Vec::new();
        for s in &self.main_image_sequences {
            v.push(s);
        }
        for s in &self.main_audio_sequences {
            v.push(s);
        }
        for s in &self.subtitles_sequences {
            v.push(s);
        }
        for s in &self.hearing_impaired_captions_sequences {
            v.push(s);
        }
        for s in &self.visually_impaired_text_sequences {
            v.push(s);
        }
        for s in &self.commentary_sequences {
            v.push(s);
        }
        for s in &self.karaoke_sequences {
            v.push(s);
        }
        for s in &self.forced_narrative_sequences {
            v.push(s);
        }
        for s in &self.iab_sequences {
            v.push(s);
        }
        for s in &self.isxd_sequences {
            v.push(s);
        }
        v
    }

    /// Return all non-marker sequences paired with their type name.
    pub fn all_sequences_typed(&self) -> Vec<(&dyn SequenceAccess, &'static str)> {
        let mut v: Vec<(&dyn SequenceAccess, &'static str)> = Vec::new();
        for s in &self.main_image_sequences {
            v.push((s, "MainImage"));
        }
        for s in &self.main_audio_sequences {
            v.push((s, "MainAudio"));
        }
        for s in &self.subtitles_sequences {
            v.push((s, "Subtitles"));
        }
        for s in &self.hearing_impaired_captions_sequences {
            v.push((s, "HearingImpairedCaptions"));
        }
        for s in &self.visually_impaired_text_sequences {
            v.push((s, "VisuallyImpairedText"));
        }
        for s in &self.commentary_sequences {
            v.push((s, "Commentary"));
        }
        for s in &self.karaoke_sequences {
            v.push((s, "Karaoke"));
        }
        for s in &self.forced_narrative_sequences {
            v.push((s, "ForcedNarrative"));
        }
        for s in &self.iab_sequences {
            v.push((s, "IAB"));
        }
        for s in &self.isxd_sequences {
            v.push((s, "ISXD"));
        }
        v
    }
}

// All sequence types share the same structure: Id, TrackId, ResourceList
/// Trait for accessing common sequence fields
pub trait SequenceAccess {
    fn id(&self) -> &ImfUuid;
    fn track_id(&self) -> &ImfUuid;
    fn resource_list(&self) -> &ResourceList;
}

macro_rules! define_sequence_type {
    ($name:ident) => {
        #[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
        #[derive(Debug, Serialize, Deserialize, PartialEq)]
        #[cfg_attr(feature = "typescript", derive(TS))]
        #[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
        pub struct $name {
            #[serde(rename = "Id")]
            pub id: ImfUuid,

            #[serde(rename = "TrackId")]
            pub track_id: ImfUuid,

            #[serde(rename = "ResourceList")]
            pub resource_list: ResourceList,
        }

        impl SequenceAccess for $name {
            fn id(&self) -> &ImfUuid {
                &self.id
            }
            fn track_id(&self) -> &ImfUuid {
                &self.track_id
            }
            fn resource_list(&self) -> &ResourceList {
                &self.resource_list
            }
        }
    };
}

define_sequence_type!(MarkerSequence);
define_sequence_type!(MainImageSequence);
define_sequence_type!(MainAudioSequence);
define_sequence_type!(SubtitlesSequence);
define_sequence_type!(HearingImpairedCaptionsSequence);
define_sequence_type!(VisuallyImpairedTextSequence);
define_sequence_type!(CommentarySequence);
define_sequence_type!(KaraokeSequence);
define_sequence_type!(ForcedNarrativeSequence);
define_sequence_type!(IABSequence);
define_sequence_type!(ISXDSequence);

/// A Sequence of a kind imferno does not model (ST 2067-3 §6.9.3 Extension
/// Sequence). Every Sequence derives from SequenceType, so its Id, TrackId
/// and Resources are kept; the element is named by `name` (local name) and
/// `namespace` (namespace URI; null when the element has no namespace).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct ExtensionSequence {
    #[serde(rename = "Name", default)]
    pub name: String,

    #[serde(rename = "Namespace", default)]
    pub namespace: Option<String>,

    #[serde(rename = "Id")]
    pub id: ImfUuid,

    #[serde(rename = "TrackId")]
    pub track_id: ImfUuid,

    #[serde(rename = "ResourceList")]
    pub resource_list: ResourceList,
}

impl SequenceAccess for ExtensionSequence {
    fn id(&self) -> &ImfUuid {
        &self.id
    }
    fn track_id(&self) -> &ImfUuid {
        &self.track_id
    }
    fn resource_list(&self) -> &ResourceList {
        &self.resource_list
    }
}

/// A SequenceList child imferno does not model that it could not read into
/// its model: either it is not of SequenceType (`not_sequence_type` is set:
/// ST 2067-3 §6.9.3, an Error), or it is of SequenceType but of a derived
/// type the model cannot hold (e.g. a Resource type derived by extension
/// that adds elements, or an IntrinsicDuration beyond u64). Kept with its
/// element name and the references that could still be read, so it is
/// reported instead of vanishing. Those references are best-effort: they
/// may suppress findings (an EssenceDescriptor or Track File is referenced),
/// never raise them.
#[derive(Debug, Clone, PartialEq)]
pub struct UnreadableExtensionSequence {
    /// Local name of the element.
    pub name: String,
    /// Namespace URI of the element, `None` when it has none.
    pub namespace: Option<String>,
    /// Why it could not be read into the model.
    pub reason: String,
    /// What SequenceType content (ST 2067-3 §6.9.3, §6.10) is missing or
    /// not of its type, in the CPL namespace; `None` when it is of
    /// SequenceType and only the model could not read it.
    pub not_sequence_type: Option<String>,
    /// `ResourceList/Resource/SourceEncoding` values (CPL namespace) that
    /// are UUIDs.
    pub source_encodings: Vec<ImfUuid>,
    /// `ResourceList/Resource/TrackFileId` values (CPL namespace) that are
    /// UUIDs.
    pub track_file_ids: Vec<ImfUuid>,
    /// SourceEncoding and TrackFileId values that are not UUIDs, so could
    /// not be recovered as references.
    pub unrecovered_references: usize,
    /// Byte range of the element in the source XML.
    pub span: std::ops::Range<usize>,
}

/// Local names of the Sequence elements the CPL model has fields for. The
/// model matches on local name only (namespaces are stripped first).
pub(crate) const MODELLED_SEQUENCE_NAMES: &[&str] = &[
    "MarkerSequence",
    "MainImageSequence",
    "MainAudioSequence",
    "SubtitlesSequence",
    "MainSubtitleSequence",
    "HearingImpairedCaptionsSequence",
    "VisuallyImpairedTextSequence",
    "CommentarySequence",
    "KaraokeSequence",
    "ForcedNarrativeSequence",
    "IABSequence",
    "ISXDSequence",
];

/// The Extension Sequences of one Segment: those read into the model and
/// those that could not be.
type SegmentExtensions = (Vec<ExtensionSequence>, Vec<UnreadableExtensionSequence>);

/// Whether a namespace's elements are kept in the fragment handed to the
/// model: the CPL namespace, and ST 2067-2 (whose stereoscopic Resource
/// elements the model reads). Elements of every other namespace belong to
/// a derived type the model does not know and are dropped with their
/// content, so a vendor element never stands in for a CPL one.
fn kept_for_model(ns: Option<&str>, cpl_ns: Option<&str>) -> bool {
    match ns {
        Some(ns) => {
            Some(ns) == cpl_ns
                || ns.starts_with("http://www.smpte-ra.org/schemas/2067-2/")
                || ns.starts_with("http://www.smpte-ra.org/ns/2067-2/")
        }
        None => cpl_ns.is_none(),
    }
}

/// dcml:UUIDType (ST 433): xs:anyURI (whitespace collapsed) restricted to
/// `urn:uuid:` and the hyphenated hex form.
pub(crate) fn is_uuid_type(s: &str) -> bool {
    use std::sync::LazyLock;
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"^urn:uuid:[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$",
        )
        .unwrap()
    });
    RE.is_match(s.trim())
}

/// xs:nonNegativeInteger, lexically (any size): an optional `+` and digits,
/// or `-` and zeros only.
fn is_non_negative_integer(s: &str) -> bool {
    let s = s.trim();
    let (sign, digits) = match s.as_bytes().first() {
        Some(b'+') | Some(b'-') => (&s[..1], &s[1..]),
        _ => ("", s),
    };
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (sign != "-" || digits.bytes().all(|b| b == b'0'))
}

/// The content of an Extension Sequence that SequenceType and
/// BaseResourceType require (ST 2067-3 §6.9.3, §6.10; the same in 2013,
/// 2016 and 2020), as read from elements in the CPL namespace only.
#[derive(Default)]
struct SequenceTypeContent {
    ids: Vec<String>,
    track_ids: Vec<String>,
    resource_lists: usize,
    /// Per Resource: its Id and IntrinsicDuration values.
    resources: Vec<(Vec<String>, Vec<String>)>,
}

impl SequenceTypeContent {
    /// What is missing or not of its type; `None` when it is of
    /// SequenceType as far as the required content goes.
    fn problem(&self) -> Option<String> {
        let mut p: Vec<String> = Vec::new();
        let uuid = |what: &str, v: &[String], p: &mut Vec<String>| match v.first() {
            None => p.push(format!("{what} is missing")),
            Some(_) => {
                if let Some(bad) = v.iter().find(|s| !is_uuid_type(s)) {
                    p.push(format!("{what} '{}' is not a urn:uuid UUID", bad.trim()));
                }
            }
        };
        uuid("Id", &self.ids, &mut p);
        uuid("TrackId", &self.track_ids, &mut p);
        if self.resource_lists == 0 {
            p.push("ResourceList is missing".to_string());
        } else if self.resources.is_empty() {
            p.push("ResourceList has no Resource".to_string());
        }
        for (i, (ids, durations)) in self.resources.iter().enumerate() {
            uuid(&format!("Resource {} Id", i + 1), ids, &mut p);
            match durations.first() {
                None => p.push(format!("Resource {} IntrinsicDuration is missing", i + 1)),
                Some(_) => {
                    if let Some(bad) = durations.iter().find(|s| !is_non_negative_integer(s)) {
                        p.push(format!(
                            "Resource {} IntrinsicDuration '{}' is not a non-negative integer",
                            i + 1,
                            bad.trim()
                        ));
                    }
                }
            }
        }
        (!p.is_empty()).then(|| p.join("; "))
    }
}

/// An Extension Sequence being read.
struct OpenSequence {
    /// Element depth of the Sequence element.
    depth: usize,
    /// Byte offset of its start tag in the source XML.
    from: usize,
    name: String,
    namespace: Option<String>,
    /// The fragment handed to the model: local names, no namespace
    /// declarations, elements of other namespaces dropped.
    fragment: String,
    /// Element depth at which a dropped subtree started.
    skip: Option<usize>,
    /// Kept elements below the Sequence: (in the CPL namespace, local name).
    rel: Vec<(bool, String)>,
    /// How many leading entries of `rel` are all in the CPL namespace, so
    /// the path checks take constant time at any depth.
    cpl_prefix: usize,
    text: String,
    content: SequenceTypeContent,
}

impl OpenSequence {
    /// Whether the path below the Sequence is `want` (local names) with
    /// every element on it in the CPL namespace. Constant time: only paths
    /// up to three deep are asked for, and no stack is rebuilt (untrusted
    /// XML can nest arbitrarily deep).
    fn at_cpl_path(&self, want: &[&str]) -> bool {
        self.rel.len() == want.len()
            && self.cpl_prefix == want.len()
            && self.rel.iter().zip(want).all(|((_, n), w)| n == w)
    }

    /// A start (or empty-element) tag at element depth `depth`; `rest` is
    /// the raw tag after its qualified name (attributes and `>` or `/>`).
    fn start(&mut self, depth: usize, local: &str, kept: bool, in_cpl: bool, rest: &str) {
        if self.skip.is_some() {
            return;
        }
        if !kept {
            self.skip = Some(depth);
            return;
        }
        static XMLNS_RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(r#"\s+xmlns(:[^\s=]+)?\s*=\s*("[^"]*"|'[^']*')"#).unwrap()
        });
        self.fragment.push('<');
        self.fragment.push_str(local);
        self.fragment.push_str(&XMLNS_RE.replace_all(rest, ""));
        if in_cpl && self.cpl_prefix == self.rel.len() {
            self.cpl_prefix += 1;
        }
        self.rel.push((in_cpl, local.to_string()));
        self.text.clear();
        if self.at_cpl_path(&["ResourceList"]) {
            self.content.resource_lists += 1;
        } else if self.at_cpl_path(&["ResourceList", "Resource"]) {
            self.content.resources.push(Default::default());
        }
    }

    /// The end of the element at depth `depth`; `empty` for an
    /// empty-element tag (already written whole).
    fn end(&mut self, depth: usize, empty: bool) {
        if let Some(at) = self.skip {
            if at == depth {
                self.skip = None;
            }
            return;
        }
        let text = std::mem::take(&mut self.text);
        if self.at_cpl_path(&["Id"]) {
            self.content.ids.push(text);
        } else if self.at_cpl_path(&["TrackId"]) {
            self.content.track_ids.push(text);
        } else if self.at_cpl_path(&["ResourceList", "Resource", "Id"]) {
            if let Some(r) = self.content.resources.last_mut() {
                r.0.push(text);
            }
        } else if self.at_cpl_path(&["ResourceList", "Resource", "IntrinsicDuration"]) {
            if let Some(r) = self.content.resources.last_mut() {
                r.1.push(text);
            }
        }
        if self.cpl_prefix == self.rel.len() {
            self.cpl_prefix = self.cpl_prefix.saturating_sub(1);
        }
        if let Some((_, local)) = self.rel.pop() {
            if !empty {
                self.fragment.push_str("</");
                self.fragment.push_str(&local);
                self.fragment.push('>');
            }
        }
    }

    /// Character data: `raw` as in the source, `value` unescaped.
    fn chars(&mut self, raw: &str, value: &str) {
        if self.skip.is_none() {
            self.fragment.push_str(raw);
            self.text.push_str(value);
        }
    }

    /// The Sequence read: into the model when it is of SequenceType and
    /// the model can hold it, else kept as unreadable with its references.
    fn finish(
        mut self,
        to: usize,
        good: &mut Vec<ExtensionSequence>,
        bad: &mut Vec<UnreadableExtensionSequence>,
    ) {
        self.fragment.push_str("</");
        self.fragment.push_str(&self.name);
        self.fragment.push('>');
        let not_sequence_type = self.content.problem();
        let model_error = match &not_sequence_type {
            Some(p) => p.clone(),
            None => match quick_xml::de::from_str::<ExtensionSequence>(&self.fragment) {
                Ok(mut seq) => {
                    seq.name = self.name;
                    seq.namespace = self.namespace;
                    good.push(seq);
                    return;
                }
                Err(e) => e.to_string(),
            },
        };
        let (source_encodings, track_file_ids, unrecovered_references) =
            recover_references(&self.fragment);
        bad.push(UnreadableExtensionSequence {
            name: self.name,
            namespace: self.namespace,
            reason: model_error,
            not_sequence_type,
            source_encodings,
            track_file_ids,
            unrecovered_references,
            span: self.from..to,
        });
    }
}

/// The ST 2067-2:2020 namespace, the only one whose Table 14 declares
/// ForcedNarrativeSequence.
pub(crate) const ST2067_2_2020_NS: &str = "http://www.smpte-ra.org/ns/2067-2/2020";

/// Whether a ForcedNarrativeSequence in namespace `ns` is Forced Narrative:
/// ST 2067-2 declares the element in its 2020 namespace only (Table 14;
/// the 2013 and 2016 tables have no ForcedNarrativeSequence). In any other
/// namespace it is an Extension Sequence.
fn is_modelled_forced_narrative(ns: Option<&str>) -> bool {
    ns == Some(ST2067_2_2020_NS)
}

/// The Extension Sequences of each Segment, in document order: every child
/// of `SegmentList/Segment/SequenceList` whose local name is not modelled.
///
/// Whether a child is of SequenceType (ST 2067-3 §6.9.3) is decided on the
/// content SequenceType and BaseResourceType require, read by namespace:
/// Id and TrackId (dcml:UUIDType), a ResourceList with at least one
/// Resource, and each Resource's Id (UUIDType) and IntrinsicDuration
/// (xs:nonNegativeInteger, any size), all in the CPL namespace. Elements of
/// other namespaces (added by a derived type) are ignored. A child of
/// SequenceType is then read into the model, best effort; a child that is
/// not, or that the model cannot hold, is kept as an
/// [`UnreadableExtensionSequence`]. When the XML cannot be read to its end
/// (not well-formed), the Segments read so far are returned with the error.
fn extension_sequences_from_xml(xml: &str) -> (Vec<SegmentExtensions>, Option<String>) {
    use quick_xml::events::Event;

    /// Whether `path` ends in a direct child of
    /// `SegmentList/Segment/SequenceList` that the model does not name, or
    /// a ForcedNarrativeSequence outside the ST 2067-2:2020 namespace
    /// ([`is_modelled_forced_narrative`]).
    fn is_extension(path: &[String], ns: Option<&str>) -> bool {
        path.len() == 5
            && path[1] == "SegmentList"
            && path[2] == "Segment"
            && path[3] == "SequenceList"
            && (!MODELLED_SEQUENCE_NAMES.contains(&path[4].as_str())
                || (path[4] == "ForcedNarrativeSequence" && !is_modelled_forced_narrative(ns)))
    }

    let mut reader = quick_xml::NsReader::from_str(xml);
    let mut out: Vec<SegmentExtensions> = Vec::new();
    // Element path by local name.
    let mut path: Vec<String> = Vec::new();
    // Namespace of the CompositionPlaylist element.
    let mut cpl_ns: Option<String> = None;
    let mut open: Option<OpenSequence> = None;
    loop {
        // Text is not trimmed, so the previous event ends where this one starts.
        let from = reader.buffer_position() as usize;
        let (ns, event) = match reader.read_resolved_event() {
            Ok(r) => r,
            Err(e) => {
                let at = reader.error_position();
                return (out, Some(format!("{e} (at byte {at})")));
            }
        };
        let ns = bound_namespace(&ns);
        let to = reader.buffer_position() as usize;
        let raw = &xml[from..to];
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let local = e.local_name().as_ref().to_string();
                let qname_len = e.name().as_ref().len();
                path.push(local.clone());
                if path.len() == 1 {
                    cpl_ns = ns.clone();
                }
                if path.len() == 3 && path[1] == "SegmentList" && path[2] == "Segment" && !empty {
                    out.push((Vec::new(), Vec::new()));
                }
                let depth = path.len();
                match &mut open {
                    Some(o) => {
                        let in_cpl = ns == cpl_ns;
                        let kept = kept_for_model(ns.as_deref(), cpl_ns.as_deref());
                        o.start(depth, &local, kept, in_cpl, &raw[1 + qname_len..]);
                        if empty {
                            o.end(depth, true);
                        }
                    }
                    None if is_extension(&path, ns.as_deref()) => {
                        let o = OpenSequence {
                            depth,
                            from,
                            name: local.clone(),
                            namespace: ns,
                            fragment: format!("<{local}>"),
                            skip: None,
                            rel: Vec::new(),
                            cpl_prefix: 0,
                            text: String::new(),
                            content: SequenceTypeContent::default(),
                        };
                        if empty {
                            // An empty element has no SequenceType content.
                            if let Some((good, bad)) = out.last_mut() {
                                o.finish(to, good, bad);
                            }
                        } else {
                            open = Some(o);
                        }
                    }
                    None => {}
                }
                if empty {
                    path.pop();
                }
            }
            Event::End(_) => {
                let depth = path.len();
                match open.take() {
                    Some(o) if o.depth == depth => {
                        if let Some((good, bad)) = out.last_mut() {
                            o.finish(to, good, bad);
                        }
                    }
                    Some(mut o) => {
                        o.end(depth, false);
                        open = Some(o);
                    }
                    None => {}
                }
                path.pop();
            }
            Event::Text(t) => {
                if let Some(o) = &mut open {
                    let value = quick_xml::escape::unescape(&t)
                        .map(|v| v.into_owned())
                        .unwrap_or_default();
                    o.chars(raw, &value);
                }
            }
            Event::GeneralRef(_) => {
                if let Some(o) = &mut open {
                    let value = quick_xml::escape::unescape(raw)
                        .map(|v| v.into_owned())
                        .unwrap_or_default();
                    o.chars(raw, &value);
                }
            }
            Event::CData(c) => {
                if let Some(o) = &mut open {
                    let value: &str = &c;
                    o.chars(raw, value);
                }
            }
            Event::Eof => return (out, None),
            _ => {}
        }
    }
}

fn bound_namespace(ns: &quick_xml::name::ResolveResult) -> Option<String> {
    match ns {
        quick_xml::name::ResolveResult::Bound(n) => Some(n.as_ref().to_string()),
        _ => None,
    }
}

/// The `ResourceList/Resource/SourceEncoding` and `.../TrackFileId` values of
/// a Sequence fragment (local names, CPL-namespace elements only) that could
/// not be read into the model: the UUIDs, and how many values are not UUIDs.
fn recover_references(fragment: &str) -> (Vec<ImfUuid>, Vec<ImfUuid>, usize) {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(fragment);
    let mut path: Vec<String> = Vec::new();
    let (mut encodings, mut files, mut unrecovered) = (Vec::new(), Vec::new(), 0usize);
    let mut text = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                path.push(e.local_name().as_ref().to_string());
                text.clear();
            }
            Ok(Event::Text(t)) => {
                if let Ok(t) = quick_xml::escape::unescape(&t) {
                    text.push_str(&t);
                }
            }
            Ok(Event::End(_)) => {
                // [Sequence, ResourceList, Resource, leaf]
                if path.len() == 4 && path[1] == "ResourceList" && path[2] == "Resource" {
                    let target = match path[3].as_str() {
                        "SourceEncoding" => Some(&mut encodings),
                        "TrackFileId" => Some(&mut files),
                        _ => None,
                    };
                    if let Some(target) = target {
                        match ImfUuid::parse(text.trim()) {
                            Ok(u) => target.push(u),
                            Err(_) => unrecovered += 1,
                        }
                    }
                }
                path.pop();
                text.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    (encodings, files, unrecovered)
}

// =============================================================================
// Resource types
// =============================================================================

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct ResourceList {
    #[serde(rename = "Resource", default)]
    pub resources: Vec<Resource>,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct Resource {
    #[serde(rename = "Id")]
    pub id: ImfUuid,

    #[serde(rename = "Annotation", default)]
    pub annotation: Option<LanguageString>,

    #[serde(
        rename = "EditRate",
        default,
        deserialize_with = "de_helpers::de_optional_edit_rate"
    )]
    pub edit_rate: Option<EditRate>,

    #[serde(rename = "IntrinsicDuration")]
    pub intrinsic_duration: u64,

    #[serde(rename = "EntryPoint", default)]
    pub entry_point: Option<u64>,

    #[serde(rename = "SourceDuration", default)]
    pub source_duration: Option<u64>,

    #[serde(rename = "SourceEncoding", default)]
    pub source_encoding: Option<ImfUuid>, // UUID reference to EssenceDescriptor

    #[serde(rename = "TrackFileId", default)]
    pub track_file_id: Option<ImfUuid>, // UUID reference to MXF file in AssetMap

    #[serde(rename = "RepeatCount", default)]
    pub repeat_count: Option<u64>,

    #[serde(rename = "KeyId", default)]
    pub key_id: Option<ImfUuid>, // UUID reference to encryption key

    #[serde(rename = "Hash", default)]
    pub hash: Option<String>,

    #[serde(rename = "Marker", default)]
    pub markers: Vec<MarkerInfo>,

    /// `LeftEye` of a `cc:StereoImageTrackFileResourceType` resource
    /// (ST 2067-2:2013, :2016 and :2020). A stereo resource carries its
    /// SourceEncoding and TrackFileId per eye, not on the resource itself.
    #[serde(rename = "LeftEye", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub left_eye: Option<StereoEye>,

    /// `RightEye` of a `cc:StereoImageTrackFileResourceType` resource.
    #[serde(rename = "RightEye", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub right_eye: Option<StereoEye>,
}

impl Resource {
    /// The eyes of a stereo resource, named; empty for any other resource.
    pub fn stereo_eyes(&self) -> Vec<(&'static str, &StereoEye)> {
        [("LeftEye", &self.left_eye), ("RightEye", &self.right_eye)]
            .into_iter()
            .filter_map(|(name, eye)| eye.as_ref().map(|e| (name, e)))
            .collect()
    }

    /// The Track Files the resource plays: its own TrackFileId, and for a
    /// stereo resource the TrackFileId of each eye with that eye's Id
    /// (`None` for the resource's own).
    pub fn played_track_files(&self) -> Vec<(ImfUuid, Option<ImfUuid>)> {
        self.track_file_id
            .map(|id| (id, None))
            .into_iter()
            .chain(
                self.stereo_eyes()
                    .into_iter()
                    .filter_map(|(_, eye)| eye.track_file_id.map(|id| (id, eye.id))),
            )
            .collect()
    }
}

/// One eye of a stereo resource: a `cpl:TrackFileResourceType` (ST 2067-2).
/// Only the track file reference fields are kept; the eye's timing fields
/// are checked by the XSD layer.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct StereoEye {
    #[serde(rename = "Id", default)]
    pub id: Option<ImfUuid>,

    #[serde(rename = "SourceEncoding", default)]
    pub source_encoding: Option<ImfUuid>,

    #[serde(rename = "TrackFileId", default)]
    pub track_file_id: Option<ImfUuid>,

    #[serde(rename = "KeyId", default)]
    pub key_id: Option<ImfUuid>,

    #[serde(rename = "Hash", default)]
    pub hash: Option<String>,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct MarkerInfo {
    #[serde(rename = "Annotation", default)]
    pub annotation: Option<String>,

    #[serde(rename = "Label")]
    pub label: MarkerLabelElement,

    #[serde(rename = "Offset")]
    pub offset: u64,
}

// =============================================================================
// Track information (legacy, kept for backward compatibility)
// =============================================================================

/// Track information with codec details (legacy — use EssenceDescriptor parsing instead)
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "typescript", ts(export, rename_all = "camelCase"))]
pub struct TrackInfo {
    pub track_id: String,
    pub track_type: String, // "video", "audio", "subtitle"
    pub codec: String,
    pub language: Option<String>,
    pub channels: Option<String>,
    pub format_details: Option<String>,
    pub resolution: Option<String>,
    pub framerate: Option<String>,
    pub bit_depth: Option<String>,
    pub subtitle_type: Option<String>,
}

// =============================================================================
// Parser functions
// =============================================================================

/// Parse CPL XML content with namespace stripping.
///
/// Detects the SMPTE spec version from the root `xmlns` attribute and stores it
/// on the returned `CompositionPlaylist.namespace` field. This enables downstream
/// code to apply version-specific validation rules.
pub fn parse_cpl(xml_content: &str) -> Result<CompositionPlaylist, CplParseError> {
    parse_cpl_with_options(xml_content, &CplParseOptions::default())
}

/// Whether `namespace` is an ST 2067-3 CPL namespace (2013, or the 2016
/// namespace ST 2067-3:2020 shares). Any other CPL (D-Cinema ST 429-7,
/// another or no namespace) is not an IMF Composition Playlist.
pub fn is_imf_cpl_namespace(namespace: &CplNamespace) -> bool {
    matches!(
        namespace,
        CplNamespace::Smpte2067_3_2013 | CplNamespace::Smpte2067_3_2016
    )
}

/// The namespace of the root element of `xml` when that element is a
/// `CompositionPlaylist` (by local name, in any namespace; no namespace is
/// `Unknown("")`). `None` when the root is another element or no start tag
/// can be read. Used to recognise a CPL that [`parse_cpl`] rejects.
pub fn cpl_root_namespace(xml: &str) -> Option<CplNamespace> {
    root_namespace(xml, Some("CompositionPlaylist"))
}

/// The namespace of the root element of `xml`, as a CPL namespace, when
/// its local name is `local` (any name for `None`); no namespace is
/// `Unknown("")`. `None` when the root is another element or no start tag
/// can be read.
pub(crate) fn root_namespace(xml: &str, local: Option<&str>) -> Option<CplNamespace> {
    use quick_xml::events::Event;
    use quick_xml::name::ResolveResult;
    let mut reader = quick_xml::NsReader::from_str(xml);
    loop {
        match reader.read_resolved_event().ok()? {
            (ns, Event::Start(e)) | (ns, Event::Empty(e)) => {
                if local.is_some_and(|l| e.local_name().as_ref() != l) {
                    return None;
                }
                return Some(match ns {
                    ResolveResult::Bound(n) => CplNamespace::from_uri(n.as_ref()),
                    _ => CplNamespace::Unknown(String::new()),
                });
            }
            (_, Event::Eof) => return None,
            _ => {}
        }
    }
}

/// The namespaces of the ApplicationIdentification element (Table 10) of
/// ST 2067-2:2013, :2016 and :2020 (each edition's Table 1 targetNamespace).
const ST2067_2_CC_NAMESPACES: &[&str] = &[
    "http://www.smpte-ra.org/schemas/2067-2/2013",
    "http://www.smpte-ra.org/schemas/2067-2/2016",
    "http://www.smpte-ra.org/ns/2067-2/2020",
];

/// The text of each `ApplicationIdentification` child of the root
/// element's `ExtensionProperties` in `xml`, in document order, whitespace
/// normalised. Only the element of ST 2067-2 (its 2013, 2016 or 2020
/// namespace) counts: a vendor element with the same local name in another
/// namespace is not it. ST 2067-2 §6.1 requires a single instance. Reading
/// stops at the first XML error.
pub(crate) fn application_identification_values(xml: &str) -> Vec<String> {
    use quick_xml::events::Event;
    use quick_xml::name::ResolveResult;
    let mut reader = quick_xml::NsReader::from_str(xml);
    let mut depth = 0usize;
    let mut in_ext = false;
    let mut current: Option<String> = None;
    let mut values = Vec::new();
    loop {
        let (ns, event) = match reader.read_resolved_event() {
            Ok(r) => r,
            Err(_) => return values,
        };
        let is_cc = |ns: &ResolveResult| {
            matches!(ns, ResolveResult::Bound(n)
                if ST2067_2_CC_NAMESPACES.contains(&n.as_ref()))
        };
        match event {
            Event::Start(e) => {
                let local = e.local_name();
                if depth == 1 && local.as_ref() == "ExtensionProperties" {
                    in_ext = true;
                } else if depth == 2
                    && in_ext
                    && local.as_ref() == "ApplicationIdentification"
                    && is_cc(&ns)
                {
                    current = Some(String::new());
                }
                depth += 1;
            }
            Event::Empty(e) => {
                if depth == 2
                    && in_ext
                    && e.local_name().as_ref() == "ApplicationIdentification"
                    && is_cc(&ns)
                {
                    values.push(String::new());
                }
            }
            Event::Text(t) => {
                if let Some(cur) = current.as_mut() {
                    match quick_xml::escape::unescape(&t) {
                        Ok(u) => cur.push_str(&u),
                        Err(_) => return values,
                    }
                }
            }
            Event::GeneralRef(r) => {
                if let Some(cur) = current.as_mut() {
                    let entity = format!("&{};", r.into_inner());
                    match quick_xml::escape::unescape(&entity) {
                        Ok(u) => cur.push_str(&u),
                        Err(_) => return values,
                    }
                }
            }
            Event::CData(c) => {
                if let Some(cur) = current.as_mut() {
                    cur.push_str(&c);
                }
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if depth == 2 {
                    if let Some(v) = current.take() {
                        values.push(v.split_whitespace().collect::<Vec<_>>().join(" "));
                    }
                } else if depth == 1 {
                    in_ext = false;
                }
            }
            Event::Eof => return values,
            _ => {}
        }
    }
}

/// Number of ST 2067-2 `ApplicationIdentification` elements in the root's
/// `ExtensionProperties` (see [`application_identification_values`]).
pub(crate) fn count_application_identification(xml: &str) -> usize {
    application_identification_values(xml).len()
}

/// The namespace of the MaxCLL and MaxFALL elements of ST 2067-21 (2016,
/// 2020, 2023 and 2026: the schema of 2016).
pub(crate) const ST2067_21_NAMESPACE: &str = "http://www.smpte-ra.org/schemas/2067-21/2016";

/// How many MaxCLL and MaxFALL elements of [`ST2067_21_NAMESPACE`] the
/// root element's ExtensionProperties (in the root's own CPL namespace)
/// holds, as (MaxCLL, MaxFALL).
pub(crate) fn count_max_cll_max_fall(xml: &str) -> (usize, usize) {
    use quick_xml::events::Event;
    use quick_xml::name::ResolveResult;
    let mut reader = quick_xml::NsReader::from_str(xml);
    let mut depth = 0usize;
    let mut in_ext = false;
    let mut root_ns: Option<String> = None;
    let (mut cll, mut fall) = (0, 0);
    loop {
        let (ns, event) = match reader.read_resolved_event() {
            Ok(r) => r,
            Err(_) => return (cll, fall),
        };
        let (e, opens) = match event {
            Event::Start(e) => (e, true),
            Event::Empty(e) => (e, false),
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if depth <= 1 {
                    in_ext = false;
                }
                continue;
            }
            Event::Eof => return (cll, fall),
            _ => continue,
        };
        let local = e.local_name();
        if depth == 0 {
            // The CPL namespace of this document is that of its root.
            root_ns = match &ns {
                ResolveResult::Bound(n) => Some(n.as_ref().to_owned()),
                _ => None,
            };
        } else if depth == 1
            && opens
            && local.as_ref() == "ExtensionProperties"
            && matches!(&ns, ResolveResult::Bound(n) if Some(n.as_ref()) == root_ns.as_deref())
        {
            in_ext = true;
        } else if depth == 2 && in_ext {
            let ours = matches!(&ns, ResolveResult::Bound(n) if n.as_ref() == ST2067_21_NAMESPACE);
            match local.as_ref() {
                "MaxCLL" if ours => cll += 1,
                "MaxFALL" if ours => fall += 1,
                _ => {}
            }
        }
        if opens {
            depth += 1;
        }
    }
}

/// Whether the root element has a `Signer` and a `Signature` child (by local
/// name; ST 2067-3 §6.1.17 / §6.1.18). Elements elsewhere in the document
/// (an extension element called Signer, the words in text) do not count.
fn root_signer_signature(xml: &str) -> (bool, bool) {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let (mut signer, mut signature) = (false, false);
    let mut depth = 0usize;
    loop {
        let (e, opens) = match reader.read_event() {
            Ok(Event::Start(e)) => (e, true),
            Ok(Event::Empty(e)) => (e, false),
            Ok(Event::End(_)) => {
                depth = depth.saturating_sub(1);
                continue;
            }
            Ok(Event::Eof) | Err(_) => return (signer, signature),
            Ok(_) => continue,
        };
        if depth == 1 {
            match e.local_name().as_ref() {
                "Signer" => signer = true,
                "Signature" => signature = true,
                _ => {}
            }
        }
        if opens {
            depth += 1;
        }
    }
}

/// Parse CPL XML content with configurable hardening options.
pub fn parse_cpl_with_options(
    xml_content: &str,
    options: &CplParseOptions<'_>,
) -> Result<CompositionPlaylist, CplParseError> {
    // Detect namespace before stripping (stripping preserves default xmlns but
    // removes prefixed xmlns:xxx declarations). A document with no detectable
    // root xmlns falls into `Unknown(String::new())` so downstream validators
    // see "namespace unknown" instead of silently defaulting to the 2013
    // ruleset (the first enum variant).
    let namespace = crate::assetmap::detect_root_namespace(xml_content)
        .map(|uri| CplNamespace::from_uri(&uri))
        .unwrap_or_else(|| CplNamespace::Unknown(String::new()));

    // Detect Signer/Signature presence from raw XML before stripping
    let (has_signer, has_signature) = root_signer_signature(xml_content);

    match options.signature_validation_mode {
        SignatureValidationMode::Ignore => {}
        SignatureValidationMode::RequirePresence => {
            if !has_signature {
                return Err(CplParseError::StrictSchema(
                    "Signature element is required by selected signature mode".to_string(),
                ));
            }
        }
        SignatureValidationMode::VerifyIfPresent => {
            if has_signature {
                let verifier = options
                    .signature_verifier
                    .ok_or(CplParseError::SignatureVerifierRequired)?;
                verifier
                    .verify(xml_content)
                    .map_err(CplParseError::SignatureVerificationFailed)?;
            }
        }
        SignatureValidationMode::RequireValid => {
            if !has_signature {
                return Err(CplParseError::StrictSchema(
                    "Signature element is required by selected signature mode".to_string(),
                ));
            }
            let verifier = options
                .signature_verifier
                .ok_or(CplParseError::SignatureVerifierRequired)?;
            verifier
                .verify(xml_content)
                .map_err(CplParseError::SignatureVerificationFailed)?;
        }
    }

    let stripped = strip_xml_namespaces(xml_content);

    if options.unknown_field_mode == UnknownFieldMode::Error {
        let unknown = collect_unknown_xml_tokens(&stripped).map_err(|e| {
            CplParseError::StrictUnknownXml(format!("unknown token scan failed: {}", e))
        })?;
        if !unknown.is_empty() {
            let list = unknown.into_iter().collect::<Vec<_>>().join(", ");
            return Err(CplParseError::StrictUnknownXml(list));
        }
    }

    // An element named like the model's `ExtensionSequence` field is not that
    // field (the list is rebuilt from the source XML below). Rename it, so a
    // vendor element of that name is ignored like any unknown element instead
    // of failing the parse (missing Id, or a non-adjacent repeat).
    static EXT_FIELD_RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"<(/?)ExtensionSequence([\s/>])").unwrap());
    let stripped = EXT_FIELD_RE.replace_all(&stripped, "<${1}ExtensionSequence.unmodelled${2}");

    let stripped = group_sequence_lists(&stripped);
    let mut cpl: CompositionPlaylist = quick_xml::de::from_str(&stripped)?;

    // Extension Sequences are not fields of the model; keep them so their
    // references resolve (ST 2067-3 §6.1.10.1, §6.9.3).
    let (per_segment, scan_error) = extension_sequences_from_xml(xml_content);
    for (segment, (ext, unreadable)) in cpl.segment_list.segments.iter_mut().zip(per_segment) {
        // A ForcedNarrativeSequence outside the 2020 namespace is an
        // Extension Sequence (`is_modelled_forced_narrative`), not one of
        // the model's: the deserialiser matched it by local name.
        let not_forced_narrative: BTreeSet<ImfUuid> = ext
            .iter()
            .filter(|e| e.name == "ForcedNarrativeSequence")
            .map(|e| e.id)
            .collect();
        segment
            .sequence_list
            .forced_narrative_sequences
            .retain(|s| !not_forced_narrative.contains(&s.id));
        segment.sequence_list.extension_sequences = ext;
        segment.sequence_list.unreadable_extension_sequences = unreadable;
    }
    cpl.extension_sequence_scan_error = scan_error;

    if options.schema_strict_mode == SchemaStrictMode::Basic {
        validate_basic_schema_constraints(&cpl)?;
    }

    cpl.namespace = namespace;
    cpl.has_signer = has_signer;
    cpl.has_signature = has_signature;
    // The deserialiser reads namespace-stripped XML, so it cannot tell the
    // ST 2067-2 ApplicationIdentification from a vendor element with the
    // same local name; take the Application IDs from the source instead,
    // the same elements the §6.1 count checks.
    if let Some(ext) = cpl.extension_properties.as_mut() {
        let ids = application_identification_values(xml_content);
        ext.application_identification = (!ids.is_empty()).then(|| ids.join(" "));
    }
    cpl.source_xml = Some(xml_content.to_string());
    Ok(cpl)
}

fn validate_basic_schema_constraints(cpl: &CompositionPlaylist) -> Result<(), CplParseError> {
    if cpl.segment_list.segments.is_empty() {
        return Err(CplParseError::StrictSchema(
            "SegmentList must contain at least one Segment".to_string(),
        ));
    }

    for (segment_index, segment) in cpl.segment_list.segments.iter().enumerate() {
        let sequence_count = segment.sequence_list.marker_sequences.len()
            + segment.sequence_list.main_image_sequences.len()
            + segment.sequence_list.main_audio_sequences.len()
            + segment.sequence_list.subtitles_sequences.len()
            + segment
                .sequence_list
                .hearing_impaired_captions_sequences
                .len()
            + segment.sequence_list.forced_narrative_sequences.len()
            + segment.sequence_list.visually_impaired_text_sequences.len()
            + segment.sequence_list.commentary_sequences.len()
            + segment.sequence_list.karaoke_sequences.len()
            + segment.sequence_list.iab_sequences.len()
            + segment.sequence_list.isxd_sequences.len()
            + segment.sequence_list.extension_sequences.len();

        if sequence_count == 0 {
            return Err(CplParseError::StrictSchema(format!(
                "Segment[{}] must contain at least one sequence",
                segment_index
            )));
        }
    }

    Ok(())
}

fn collect_unknown_xml_tokens(xml: &str) -> Result<BTreeSet<String>, String> {
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let allowed_elements: BTreeSet<&'static str> = [
        "CompositionPlaylist",
        "Id",
        "Annotation",
        "IssueDate",
        "Issuer",
        "Creator",
        "ContentOriginator",
        "ContentTitle",
        "ContentKind",
        "ContentVersionList",
        "ContentVersion",
        "LabelText",
        "EssenceDescriptorList",
        "EssenceDescriptor",
        "EditRate",
        "TotalRunningTime",
        "LocaleList",
        "Locale",
        "LanguageList",
        "Language",
        "RegionList",
        "Region",
        "ContentMaturityRatingList",
        "ContentMaturityRating",
        "Agency",
        "Rating",
        "Audience",
        "ExtensionProperties",
        "ApplicationIdentification",
        "MaxCLL",
        "MaxFALL",
        "CompositionTimecode",
        "TimecodeDropFrame",
        "TimecodeRate",
        "TimecodeStartAddress",
        "SegmentList",
        "Segment",
        "SequenceList",
        "MarkerSequence",
        "MainImageSequence",
        "MainAudioSequence",
        "SubtitlesSequence",
        "MainSubtitleSequence",
        "HearingImpairedCaptionsSequence",
        "VisuallyImpairedTextSequence",
        "CommentarySequence",
        "KaraokeSequence",
        "ForcedNarrativeSequence",
        "IABSequence",
        "ISXDSequence",
        "TrackId",
        "ResourceList",
        "Resource",
        "IntrinsicDuration",
        "EntryPoint",
        "SourceDuration",
        "SourceEncoding",
        "TrackFileId",
        "RepeatCount",
        "KeyId",
        "Hash",
        "Marker",
        "Label",
        "Offset",
        "RGBADescriptor",
        "CDCIDescriptor",
        "WAVEPCMDescriptor",
        "DCTimedTextDescriptor",
        "IABEssenceDescriptor",
        "ISXDDataEssenceDescriptor",
        "InstanceID",
        "InstanceUID",
        "DisplayWidth",
        "DisplayHeight",
        "StoredWidth",
        "StoredHeight",
        "SampleRate",
        "ImageAspectRatio",
        "ColorPrimaries",
        "TransferCharacteristic",
        "CodingEquations",
        "PictureCompression",
        "FrameLayout",
        "DisplayF2Offset",
        "ComponentMaxRef",
        "ComponentMinRef",
        "ScanningDirection",
        "StoredF2Offset",
        "SampledWidth",
        "SampledHeight",
        "SampledXOffset",
        "SampledYOffset",
        "AlphaTransparency",
        "ImageAlignmentOffset",
        "ImageStartOffset",
        "ImageEndOffset",
        "FieldDominance",
        "AlphaMaxRef",
        "AlphaMinRef",
        "Palette",
        "PaletteLayout",
        "LinkedTrackID",
        "SubDescriptors",
        "ActiveWidth",
        "ActiveHeight",
        "ComponentDepth",
        "HorizontalSubsampling",
        "VerticalSubsampling",
        "ColorSiting",
        "BlackRefLevel",
        "WhiteRefLevel",
        "ColorRange",
        "ReversedByteOrder",
        "PaddingBits",
        "AlphaSampleDepth",
        "PHDRMetadataTrackSubDescriptor",
        "JPEG2000SubDescriptor",
        "Rsiz",
        "Xsiz",
        "Ysiz",
        "XOsiz",
        "YOsiz",
        "XTsiz",
        "YTsiz",
        "XTOsiz",
        "YTOsiz",
        "Csiz",
        "CodingStyleDefault",
        "QuantizationDefault",
        "J2CLayout",
        "J2KExtendedCapabilities",
        "PictureComponentSizing",
        "RGBAComponent",
        "Code",
        "ComponentSize",
        "Pcap",
        "Ccapi",
        "UInt16",
        "J2KComponentSizing",
        "Ssiz",
        "XRSiz",
        "YRSiz",
        "PHDRMetadataTrackSubDescriptor_DataDefinition",
        "PHDRMetadataTrackSubDescriptor_SimplePayloadSID",
        "PHDRMetadataTrackSubDescriptor_SourceTrackID",
        "AudioSampleRate",
        "ChannelCount",
        "QuantizationBits",
        "SoundfieldGroupLabelSubDescriptor",
        "MCATagSymbol",
        "MCATagName",
        "MCAAudioContentKind",
        "RFC5646SpokenLanguage",
        "RFC5646AudioLanguageCode",
        "RFC5646LanguageTagList",
        "NamespaceURI",
        "SoundCompression",
        "IABSoundfieldLabelSubDescriptor",
        "ContainerFormat",
        "Codec",
        "ElectrospatialFormulation",
        "MCALabelDictionaryID",
        "EssenceLength",
        "Locked",
        "MCALinkID",
        "MCAChannelID",
        "AudioChannelLabelSubDescriptor",
        "MCATitle",
        "MCATitleVersion",
        "MCAAudioElementKind",
        "SoundfieldGroupLinkID",
        "DataEssenceCoding",
        "ContainerConstraintsSubDescriptor",
        "SignalStandard",
        "ActiveFormatDescriptor",
        "VideoLineMap",
        "Int32",
        "PixelLayout",
        "ACESPictureSubDescriptor",
        "ACESAuthoringInformation",
        "ACESMasteringDisplayPrimaries",
        "ColorPrimary",
        "ACESMasteringDisplayWhitePointChromaticity",
        "ACESMasteringDisplayMaximumLuminance",
        "ACESMasteringDisplayMinimumLuminance",
        "TargetFrameSubDescriptor",
        "TargetFrameAncillaryResourceID",
        "TargetFrameIndex",
        "TargetFrameTransferCharacteristic",
        "TargetFrameColorPrimaries",
        "TargetFrameComponentMaxRef",
        "TargetFrameComponentMinRef",
        "TargetFrameEssenceStreamID",
        "ACESPictureSubDescriptorInstanceID",
        "TargetFrameViewingEnvironment",
        "Signer",
        "Signature",
    ]
    .into_iter()
    .collect();

    let allowed_attributes: BTreeSet<&'static str> =
        ["xmlns", "scope", "language"].into_iter().collect();

    // Generic names known only under their Application #5 parents.
    let scoped_parents = |name: &str| -> Option<&'static [&'static str]> {
        match name {
            "X" | "Y" => Some(&["ColorPrimary", "ACESMasteringDisplayWhitePointChromaticity"]),
            "MediaType" => Some(&["TargetFrameSubDescriptor"]),
            _ => None,
        }
    };

    let mut unknown = BTreeSet::new();
    let mut parents: Vec<String> = Vec::new();

    loop {
        let event = reader.read_event();
        match event {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                let name = e.name().as_ref().to_string();
                let known = match scoped_parents(&name) {
                    Some(allowed) => parents
                        .last()
                        .is_some_and(|p| allowed.contains(&p.as_str())),
                    None => allowed_elements.contains(name.as_str()),
                };
                if !known {
                    unknown.insert(format!("element:{}", name));
                }
                for attr in e.attributes() {
                    let attr = attr.map_err(|e| e.to_string())?;
                    let key = attr.key.as_ref().to_string();
                    if !(allowed_attributes.contains(key.as_str()) || key.starts_with("xmlns:")) {
                        unknown.insert(format!("attribute:{}@{}", key, name));
                    }
                }
                if matches!(event, Ok(Event::Start(_))) {
                    parents.push(name);
                }
            }
            Ok(Event::End(_)) => {
                parents.pop();
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(e.to_string()),
        }
    }

    Ok(unknown)
}

/// Extract all languages found in a CPL
pub fn extract_cpl_languages(cpl: &CompositionPlaylist) -> Vec<LanguageTag> {
    let mut languages: Vec<LanguageTag> = Vec::new();

    let add_lang = |languages: &mut Vec<LanguageTag>, lang_opt: &Option<LanguageTag>| {
        if let Some(lang) = lang_opt {
            if !lang.as_str().is_empty() && !languages.contains(lang) {
                languages.push(lang.clone());
            }
        }
    };

    let add_lang_string = |languages: &mut Vec<LanguageTag>,
                           lang_string: &Option<LanguageString>| {
        if let Some(ls) = lang_string {
            add_lang(languages, &ls.language);
        }
    };

    let add_required_lang_string =
        |languages: &mut Vec<LanguageTag>, lang_string: &LanguageString| {
            add_lang(languages, &lang_string.language);
        };

    // Extract from main CPL fields
    add_lang_string(&mut languages, &cpl.annotation);
    add_lang_string(&mut languages, &cpl.issuer);
    add_lang_string(&mut languages, &cpl.creator);
    add_lang_string(&mut languages, &cpl.content_originator);
    add_required_lang_string(&mut languages, &cpl.content_title);

    // Extract from content versions
    if let Some(content_version_list) = &cpl.content_version_list {
        for version in &content_version_list.content_versions {
            add_lang_string(&mut languages, &version.label_text);
        }
    }

    // Extract from LocaleList
    if let Some(locale_list) = &cpl.locale_list {
        for locale in &locale_list.locales {
            if let Some(language_list) = &locale.language_list {
                for lang in &language_list.languages {
                    if !lang.as_str().is_empty() && !languages.contains(lang) {
                        languages.push(lang.clone());
                    }
                }
            }
        }
    }

    // Extract from EssenceDescriptors
    if let Some(edl) = &cpl.essence_descriptor_list {
        for ed in &edl.essence_descriptors {
            // Audio language from WAVEPCMDescriptor
            if let Some(wave) = &ed.wave_pcm_descriptor {
                if let Some(subs) = &wave.sub_descriptors {
                    if let Some(sf) = &subs.soundfield_group_label_sub_descriptor {
                        add_lang(&mut languages, &sf.rfc5646_spoken_language);
                    }
                }
            }
            // Audio language from IABEssenceDescriptor
            if let Some(iab) = &ed.iab_essence_descriptor {
                if let Some(subs) = &iab.sub_descriptors {
                    if let Some(sf) = &subs.iab_soundfield_label_sub_descriptor {
                        add_lang(&mut languages, &sf.rfc5646_spoken_language);
                    }
                }
            }
            // Timed text language from DCTimedTextDescriptor
            if let Some(tt) = &ed.dc_timed_text_descriptor {
                for lang in &tt.rfc5646_language_tag_list {
                    if !lang.as_str().is_empty() && !languages.contains(lang) {
                        languages.push(lang.clone());
                    }
                }
            }
        }
    }

    languages.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    languages.dedup();
    languages
}

/// Extract track-level codec information from CPL XML, returning an error on parse failure.
pub fn try_extract_cpl_track_codecs_from_xml(
    xml_content: &str,
) -> Result<Vec<TrackInfo>, CplParseError> {
    let cpl = parse_cpl(xml_content)?;
    Ok(extract_tracks_from_cpl(&cpl, xml_content))
}

/// Extract track-level codec information from CPL XML content.
///
/// Returns an empty `Vec` if the CPL fails to parse. Prefer
/// [`try_extract_cpl_track_codecs_from_xml`] to distinguish parse failure from empty tracks.
pub fn extract_cpl_track_codecs_from_xml(xml_content: &str) -> Vec<TrackInfo> {
    try_extract_cpl_track_codecs_from_xml(xml_content).unwrap_or_default()
}

/// Extract track info from a properly parsed CPL (replaces regex-based extraction)
fn extract_tracks_from_cpl(cpl: &CompositionPlaylist, _raw_xml: &str) -> Vec<TrackInfo> {
    let mut tracks = Vec::new();

    // Build essence descriptor lookup by ID
    let descriptors: std::collections::HashMap<ImfUuid, &EssenceDescriptor> =
        if let Some(edl) = &cpl.essence_descriptor_list {
            edl.essence_descriptors
                .iter()
                .map(|ed| (ed.id, ed))
                .collect()
        } else {
            std::collections::HashMap::new()
        };

    for segment in &cpl.segment_list.segments {
        let seq_list = &segment.sequence_list;

        // Video tracks from MainImageSequence
        for seq in &seq_list.main_image_sequences {
            for resource in &seq.resource_list.resources {
                if let Some(source_encoding) = &resource.source_encoding {
                    if let Some(ed) = descriptors.get(source_encoding) {
                        let (codec, resolution, bit_depth) = extract_video_info_from_descriptor(ed);
                        let framerate = resource
                            .edit_rate
                            .as_ref()
                            .or(cpl.edit_rate.as_ref())
                            .map(format_framerate);
                        tracks.push(TrackInfo {
                            track_id: seq.track_id.to_string(),
                            track_type: "video".to_string(),
                            codec,
                            language: None,
                            channels: None,
                            format_details: None,
                            resolution,
                            framerate,
                            bit_depth,
                            subtitle_type: None,
                        });
                    }
                }
            }
        }

        // Audio tracks from MainAudioSequence
        for seq in &seq_list.main_audio_sequences {
            for resource in &seq.resource_list.resources {
                if let Some(source_encoding) = &resource.source_encoding {
                    if let Some(ed) = descriptors.get(source_encoding) {
                        let (codec, channels, format_details, language) =
                            extract_audio_info_from_descriptor(ed);
                        tracks.push(TrackInfo {
                            track_id: seq.track_id.to_string(),
                            track_type: "audio".to_string(),
                            codec,
                            language,
                            channels,
                            format_details,
                            resolution: None,
                            framerate: None,
                            bit_depth: None,
                            subtitle_type: None,
                        });
                    }
                }
            }
        }

        // IAB (Atmos) tracks
        for seq in &seq_list.iab_sequences {
            for resource in &seq.resource_list.resources {
                if let Some(source_encoding) = &resource.source_encoding {
                    if let Some(ed) = descriptors.get(source_encoding) {
                        let language = ed
                            .iab_essence_descriptor
                            .as_ref()
                            .and_then(|iab| iab.sub_descriptors.as_ref())
                            .and_then(|sd| sd.iab_soundfield_label_sub_descriptor.as_ref())
                            .and_then(|sf| sf.rfc5646_spoken_language.as_ref())
                            .map(|lt| lt.as_str().to_string());
                        tracks.push(TrackInfo {
                            track_id: seq.track_id.to_string(),
                            track_type: "audio".to_string(),
                            codec: "IAB (Dolby Atmos)".to_string(),
                            language,
                            channels: Some("Object-based".to_string()),
                            format_details: Some("Immersive Audio".to_string()),
                            resolution: None,
                            framerate: None,
                            bit_depth: None,
                            subtitle_type: None,
                        });
                    }
                }
            }
        }

        // Subtitle tracks
        let subtitle_sequences: Vec<(&str, &[SubtitlesSequence])> = vec![
            // We need to handle each type separately due to different types
        ];
        let _ = subtitle_sequences; // suppress warning

        for seq in &seq_list.subtitles_sequences {
            if let Some(track) =
                extract_timed_text_track(seq.track_id, "standard", &seq.resource_list, &descriptors)
            {
                tracks.push(track);
            }
        }
        for seq in &seq_list.hearing_impaired_captions_sequences {
            if let Some(track) =
                extract_timed_text_track(seq.track_id, "hi", &seq.resource_list, &descriptors)
            {
                tracks.push(track);
            }
        }
        for seq in &seq_list.forced_narrative_sequences {
            if let Some(track) =
                extract_timed_text_track(seq.track_id, "forced", &seq.resource_list, &descriptors)
            {
                tracks.push(track);
            }
        }
        for seq in &seq_list.visually_impaired_text_sequences {
            if let Some(track) =
                extract_timed_text_track(seq.track_id, "vi", &seq.resource_list, &descriptors)
            {
                tracks.push(track);
            }
        }
        for seq in &seq_list.commentary_sequences {
            if let Some(track) = extract_timed_text_track(
                seq.track_id,
                "commentary",
                &seq.resource_list,
                &descriptors,
            ) {
                tracks.push(track);
            }
        }
        for seq in &seq_list.karaoke_sequences {
            if let Some(track) =
                extract_timed_text_track(seq.track_id, "karaoke", &seq.resource_list, &descriptors)
            {
                tracks.push(track);
            }
        }
    }

    tracks
}

fn extract_video_info_from_descriptor(
    ed: &EssenceDescriptor,
) -> (String, Option<String>, Option<String>) {
    if let Some(rgba) = &ed.rgba_descriptor {
        let width = rgba.display_width.or(rgba.stored_width);
        let height = rgba.display_height.or(rgba.stored_height);
        let resolution = match (width, height) {
            (Some(w), Some(h)) => Some(format!("{}x{}", w, h)),
            _ => None,
        };
        let codec = rgba
            .picture_compression
            .as_ref()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "JPEG 2000".to_string());
        return (codec, resolution, None);
    }
    if let Some(cdci) = &ed.cdci_descriptor {
        let width = cdci
            .active_width
            .or(cdci.display_width)
            .or(cdci.stored_width);
        let height = cdci
            .active_height
            .or(cdci.display_height)
            .or(cdci.stored_height);
        let resolution = match (width, height) {
            (Some(w), Some(h)) => Some(format!("{}x{}", w, h)),
            _ => None,
        };
        let codec = cdci
            .picture_compression
            .as_ref()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "JPEG 2000".to_string());
        let bit_depth = cdci.component_depth.map(|d| format!("{}-bit", d));
        return (codec, resolution, bit_depth);
    }
    ("Unknown".to_string(), None, None)
}

fn extract_audio_info_from_descriptor(
    ed: &EssenceDescriptor,
) -> (String, Option<String>, Option<String>, Option<String>) {
    if let Some(wave) = &ed.wave_pcm_descriptor {
        let codec = wave
            .quantization_bits
            .map(|b| format!("PCM {}-bit", b))
            .unwrap_or_else(|| "PCM".to_string());
        let (channels, format_details) = match wave.channel_count {
            Some(1) => (Some("1.0".to_string()), Some("Mono".to_string())),
            Some(2) => (Some("2.0".to_string()), Some("Stereo".to_string())),
            Some(6) => (Some("5.1".to_string()), Some("Surround".to_string())),
            Some(8) => (Some("7.1".to_string()), Some("Surround".to_string())),
            Some(n) => (Some(format!("{}.0", n)), Some(format!("{} Channel", n))),
            None => (None, None),
        };
        let language = wave
            .sub_descriptors
            .as_ref()
            .and_then(|sd| sd.soundfield_group_label_sub_descriptor.as_ref())
            .and_then(|sf| sf.rfc5646_spoken_language.as_ref())
            .map(|lt| lt.as_str().to_string());
        return (codec, channels, format_details, language);
    }
    ("Unknown".to_string(), None, None, None)
}

fn extract_timed_text_track(
    track_id: ImfUuid,
    subtitle_type: &str,
    resource_list: &ResourceList,
    descriptors: &std::collections::HashMap<ImfUuid, &EssenceDescriptor>,
) -> Option<TrackInfo> {
    for resource in &resource_list.resources {
        if let Some(source_encoding) = &resource.source_encoding {
            if let Some(ed) = descriptors.get(source_encoding) {
                let language = ed
                    .dc_timed_text_descriptor
                    .as_ref()
                    .map(|tt| {
                        tt.rfc5646_language_tag_list
                            .iter()
                            .map(|lt| lt.as_str())
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .filter(|s| !s.is_empty());
                return Some(TrackInfo {
                    track_id: track_id.to_string(),
                    track_type: "subtitle".to_string(),
                    codec: "IMSC1 (Timed Text)".to_string(),
                    language,
                    channels: None,
                    format_details: None,
                    resolution: None,
                    framerate: None,
                    bit_depth: None,
                    subtitle_type: Some(subtitle_type.to_string()),
                });
            }
        }
    }
    None
}

pub fn format_framerate(edit_rate: &EditRate) -> String {
    let fps = edit_rate.as_f64();
    if (fps - 23.976).abs() < 0.01 {
        "23.976".to_string()
    } else if (fps - 29.97).abs() < 0.01 {
        "29.97".to_string()
    } else if (fps - 59.94).abs() < 0.01 {
        "59.94".to_string()
    } else if fps == fps.round() {
        format!("{}", fps as u32)
    } else {
        format!("{:.3}", fps)
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assetmap::ImfUuid;

    #[test]
    fn app5_generic_names_are_known_only_under_their_parents() {
        let inside = "<ACESMasteringDisplayPrimaries><ColorPrimary><X>1</X><Y>2</Y></ColorPrimary>\
             </ACESMasteringDisplayPrimaries><TargetFrameSubDescriptor><MediaType>image/png\
             </MediaType></TargetFrameSubDescriptor>";
        assert!(collect_unknown_xml_tokens(inside).unwrap().is_empty());
        let outside = "<Segment><X>1</X><Y/><MediaType>image/png</MediaType></Segment>";
        let unknown = collect_unknown_xml_tokens(outside).unwrap();
        assert_eq!(
            unknown.into_iter().collect::<Vec<_>>(),
            ["element:MediaType", "element:X", "element:Y"]
        );
    }

    fn make_seq_list_with_all_types() -> SequenceList {
        let uuid = || ImfUuid::parse("urn:uuid:00000000-0000-0000-0000-000000000001").unwrap();
        let rl = || ResourceList { resources: vec![] };
        SequenceList {
            marker_sequences: vec![MarkerSequence {
                id: uuid(),
                track_id: uuid(),
                resource_list: rl(),
            }],
            main_image_sequences: vec![MainImageSequence {
                id: uuid(),
                track_id: uuid(),
                resource_list: rl(),
            }],
            main_audio_sequences: vec![MainAudioSequence {
                id: uuid(),
                track_id: uuid(),
                resource_list: rl(),
            }],
            subtitles_sequences: vec![SubtitlesSequence {
                id: uuid(),
                track_id: uuid(),
                resource_list: rl(),
            }],
            hearing_impaired_captions_sequences: vec![HearingImpairedCaptionsSequence {
                id: uuid(),
                track_id: uuid(),
                resource_list: rl(),
            }],
            visually_impaired_text_sequences: vec![],
            commentary_sequences: vec![],
            karaoke_sequences: vec![],
            forced_narrative_sequences: vec![ForcedNarrativeSequence {
                id: uuid(),
                track_id: uuid(),
                resource_list: rl(),
            }],
            iab_sequences: vec![IABSequence {
                id: uuid(),
                track_id: uuid(),
                resource_list: rl(),
            }],
            isxd_sequences: vec![ISXDSequence {
                id: uuid(),
                track_id: uuid(),
                resource_list: rl(),
            }],
            extension_sequences: vec![],
            unreadable_extension_sequences: vec![],
        }
    }

    #[test]
    fn all_sequences_excludes_markers() {
        let sl = make_seq_list_with_all_types();
        // 7 non-marker sequence types, 1 of each
        assert_eq!(sl.all_sequences().len(), 7);
    }

    #[test]
    fn all_sequences_typed_returns_type_names() {
        let sl = make_seq_list_with_all_types();
        let typed = sl.all_sequences_typed();
        assert_eq!(typed.len(), 7);
        let names: Vec<&str> = typed.iter().map(|(_, n)| *n).collect();
        assert!(names.contains(&"MainImage"));
        assert!(names.contains(&"MainAudio"));
        assert!(names.contains(&"Subtitles"));
        assert!(names.contains(&"HearingImpairedCaptions"));
        assert!(names.contains(&"ForcedNarrative"));
        assert!(names.contains(&"IAB"));
        assert!(names.contains(&"ISXD"));
    }

    #[test]
    fn all_sequences_empty_list() {
        let sl = SequenceList {
            marker_sequences: vec![],
            main_image_sequences: vec![],
            main_audio_sequences: vec![],
            subtitles_sequences: vec![],
            hearing_impaired_captions_sequences: vec![],
            visually_impaired_text_sequences: vec![],
            commentary_sequences: vec![],
            karaoke_sequences: vec![],
            forced_narrative_sequences: vec![],
            iab_sequences: vec![],
            isxd_sequences: vec![],
            extension_sequences: vec![],
            unreadable_extension_sequences: vec![],
        };
        assert!(sl.all_sequences().is_empty());
        assert!(sl.all_sequences_typed().is_empty());
    }

    #[test]
    fn try_extract_cpl_track_codecs_invalid_xml() {
        let result = try_extract_cpl_track_codecs_from_xml("<not-a-cpl/>");
        assert!(result.is_err());
    }

    struct AcceptAllSignatureVerifier;
    impl XmlSignatureVerifier for AcceptAllSignatureVerifier {
        fn verify(&self, _xml_content: &str) -> Result<(), String> {
            Ok(())
        }
    }

    struct RejectingSignatureVerifier;
    impl XmlSignatureVerifier for RejectingSignatureVerifier {
        fn verify(&self, _xml_content: &str) -> Result<(), String> {
            Err("bad signature".to_string())
        }
    }

    #[test]
    fn strict_production_options_enable_all_strict_checks() {
        let verifier = ReferenceDigestXmlDsigVerifier;
        let options = strict_production_parse_options(&verifier);
        assert_eq!(options.unknown_field_mode, UnknownFieldMode::Error);
        assert_eq!(options.schema_strict_mode, SchemaStrictMode::Basic);
        assert_eq!(
            options.signature_validation_mode,
            SignatureValidationMode::RequireValid
        );
        assert!(options.signature_verifier.is_some());
    }

    #[test]
    fn recommended_signature_verifier_rejects_unsigned_xml() {
        let xml = minimal_cpl_with_ns("http://www.smpte-ra.org/schemas/2067-3/2013");
        let verifier = recommended_signature_verifier();
        assert!(verifier.verify(&xml).is_err());
    }

    #[test]
    fn test_strip_xml_namespaces() {
        let input = r#"<r0:RGBADescriptor xmlns:r0="http://example.com"><r1:DisplayWidth>3840</r1:DisplayWidth></r0:RGBADescriptor>"#;
        let result = strip_xml_namespaces(input);
        assert!(result.contains("<RGBADescriptor"));
        assert!(result.contains("<DisplayWidth>3840</DisplayWidth>"));
        assert!(result.contains("</RGBADescriptor>"));
        assert!(!result.contains("xmlns:r0"));
    }

    #[test]
    fn test_strip_preserves_content_with_colons() {
        let input = r#"<PictureCompression>urn:smpte:ul:060e2b34</PictureCompression>"#;
        let result = strip_xml_namespaces(input);
        assert_eq!(result, input); // No namespace prefixes to strip
    }

    #[test]
    fn test_parse_simple_cpl() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<Annotation>Test CPL</Annotation>
<IssueDate>2016-10-06T08:35:02-00:00</IssueDate>
<ContentTitle>Test Content</ContentTitle>
<ContentKind>Test</ContentKind>
<SegmentList>
<Segment>
<Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
<SequenceList>
</SequenceList>
</Segment>
</SegmentList>
</CompositionPlaylist>"#;

        let result = parse_cpl(xml);
        match result {
            Ok(cpl) => {
                assert_eq!(
                    cpl.id,
                    ImfUuid::parse("urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85").unwrap()
                );
                assert_eq!(cpl.content_title.text, "Test Content");
                assert_eq!(cpl.content_kind, ContentKind::Test);
                assert!(!cpl.segment_list.segments.is_empty());
            }
            Err(e) => panic!("Failed to parse CPL: {:?}", e),
        }
    }

    #[test]
    fn test_content_kind_scope_attribute() {
        // Verify scope attribute is captured from ContentKind XML element
        let xml = r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>Test</ContentTitle>
<ContentKind scope="http://www.smpte-ra.org/schemas/2067-3/2013#content-kind">feature</ContentKind>
<SegmentList>
<Segment>
<Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
<SequenceList>
</SequenceList>
</Segment>
</SegmentList>
</CompositionPlaylist>"#;

        let cpl = parse_cpl(xml).expect("Failed to parse CPL with ContentKind scope");
        assert_eq!(cpl.content_kind.kind, ContentKind::Feature);
        assert_eq!(
            cpl.content_kind.scope.as_deref(),
            Some("http://www.smpte-ra.org/schemas/2067-3/2013#content-kind")
        );
        assert_eq!(
            cpl.content_kind.effective_scope(),
            "http://www.smpte-ra.org/schemas/2067-3/2013#content-kind"
        );
    }

    #[test]
    fn test_content_kind_custom_scope() {
        // Verify custom (non-default) scope is preserved
        let xml = r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>Test</ContentTitle>
<ContentKind scope="http://example.com/custom-kinds">my-custom-kind</ContentKind>
<SegmentList>
<Segment>
<Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
<SequenceList>
</SequenceList>
</Segment>
</SegmentList>
</CompositionPlaylist>"#;

        let cpl = parse_cpl(xml).expect("Failed to parse CPL with custom scope");
        assert_eq!(
            cpl.content_kind.kind,
            ContentKind::Other("my-custom-kind".to_string())
        );
        assert_eq!(
            cpl.content_kind.scope.as_deref(),
            Some("http://example.com/custom-kinds")
        );
    }

    #[test]
    fn test_content_kind_no_scope_uses_default() {
        // When no scope attribute is present, effective_scope() returns the XSD default
        let xml = r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>Test</ContentTitle>
<ContentKind>Test</ContentKind>
<SegmentList>
<Segment>
<Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
<SequenceList>
</SequenceList>
</Segment>
</SegmentList>
</CompositionPlaylist>"#;

        let cpl = parse_cpl(xml).expect("Failed to parse CPL without scope");
        assert_eq!(cpl.content_kind.kind, ContentKind::Test);
        assert!(cpl.content_kind.scope.is_none());
        assert_eq!(
            cpl.content_kind.effective_scope(),
            CONTENT_KIND_DEFAULT_SCOPE
        );
    }

    #[test]
    fn test_malformed_xml_handling() {
        let malformed_xml = r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:test</Id>
<ContentTitle>Broken XML"#;

        let result: Result<CompositionPlaylist, CplParseError> = parse_cpl(malformed_xml);
        assert!(result.is_err(), "Should fail with malformed XML");
    }

    // ── Namespace compatibility ──────────────────────────────────────────────

    /// Helper: build a minimal CPL XML with the given xmlns.
    fn minimal_cpl_with_ns(ns: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="{ns}">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>NS Test</ContentTitle>
<ContentKind>Test</ContentKind>
<SegmentList>
<Segment>
<Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
<SequenceList></SequenceList>
</Segment>
</SegmentList>
</CompositionPlaylist>"#
        )
    }

    /// ST 2067-3 §6.9 sets no order on the Sequences of a SequenceList:
    /// Sequences of one kind need not be next to each other (two audio
    /// tracks around a subtitles track), and the CPL is read whole.
    #[test]
    fn sequences_of_one_kind_need_not_be_adjacent() {
        let seq = |kind: &str, n: u32| {
            format!(
                "<cc:{kind}><Id>urn:uuid:00000000-0000-0000-0000-0000000000{n:02}</Id>\
                 <TrackId>urn:uuid:00000000-0000-0000-0001-0000000000{n:02}</TrackId>\
                 <ResourceList><Resource xsi:type=\"TrackFileResourceType\">\
                 <Id>urn:uuid:00000000-0000-0000-0002-0000000000{n:02}</Id>\
                 <IntrinsicDuration>24</IntrinsicDuration>\
                 <TrackFileId>urn:uuid:00000000-0000-0000-0003-0000000000{n:02}</TrackFileId>\
                 </Resource></ResourceList></cc:{kind}>"
            )
        };
        let list = [
            seq("MainImageSequence", 1),
            seq("MainAudioSequence", 2),
            seq("SubtitlesSequence", 3),
            seq("MainAudioSequence", 4),
        ]
        .concat();
        let xml = minimal_cpl_with_ns("http://www.smpte-ra.org/schemas/2067-3/2016")
            .replace(
                "<CompositionPlaylist xmlns=",
                "<CompositionPlaylist xmlns:cc=\"http://www.smpte-ra.org/schemas/2067-2/2016\" \
                 xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns=",
            )
            .replace(
                "<SequenceList></SequenceList>",
                &format!("<SequenceList>{list}</SequenceList>"),
            );
        let cpl = parse_cpl(&xml).expect("non-adjacent Sequences of one kind should parse");
        let sl = &cpl.segment_list.segments[0].sequence_list;
        assert_eq!(sl.main_audio_sequences.len(), 2);
        assert_eq!(sl.subtitles_sequences.len(), 1);
        assert_eq!(sl.main_image_sequences.len(), 1);
    }

    /// ForcedNarrativeSequence is in ST 2067-2 Table 14 from 2020 on only:
    /// in the 2013 or 2016 namespace it is an element no schema declares,
    /// so an Extension Sequence, not Forced Narrative. In the 2020
    /// namespace it is Forced Narrative.
    #[test]
    fn forced_narrative_is_modelled_in_the_2020_namespace_only() {
        let fn_cpl = |core_ns: &str| {
            let seq = "<cc:ForcedNarrativeSequence>\
                <Id>urn:uuid:00000000-0000-0000-0000-000000000003</Id>\
                <TrackId>urn:uuid:00000000-0000-0000-0001-000000000003</TrackId>\
                <ResourceList><Resource xsi:type=\"TrackFileResourceType\">\
                <Id>urn:uuid:00000000-0000-0000-0002-000000000003</Id>\
                <IntrinsicDuration>24</IntrinsicDuration>\
                <TrackFileId>urn:uuid:00000000-0000-0000-0003-000000000003</TrackFileId>\
                </Resource></ResourceList></cc:ForcedNarrativeSequence>";
            minimal_cpl_with_ns("http://www.smpte-ra.org/schemas/2067-3/2016")
                .replace(
                    "<CompositionPlaylist xmlns=",
                    &format!(
                        "<CompositionPlaylist xmlns:cc=\"{core_ns}\" \
                         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns="
                    ),
                )
                .replace(
                    "<SequenceList></SequenceList>",
                    &format!("<SequenceList>{seq}</SequenceList>"),
                )
        };
        for ns in [
            "http://www.smpte-ra.org/schemas/2067-2/2013",
            "http://www.smpte-ra.org/schemas/2067-2/2016",
        ] {
            let cpl = parse_cpl(&fn_cpl(ns)).expect("parse");
            let sl = &cpl.segment_list.segments[0].sequence_list;
            assert!(sl.forced_narrative_sequences.is_empty(), "{ns}");
            assert_eq!(sl.extension_sequences.len(), 1, "{ns}");
            assert_eq!(sl.extension_sequences[0].name, "ForcedNarrativeSequence");
        }
        let cpl = parse_cpl(&fn_cpl("http://www.smpte-ra.org/ns/2067-2/2020")).expect("parse");
        let sl = &cpl.segment_list.segments[0].sequence_list;
        assert_eq!(sl.forced_narrative_sequences.len(), 1);
        assert!(sl.extension_sequences.is_empty());
    }

    /// SMPTE ST 2067-3:2013 namespace (original).
    #[test]
    fn cpl_parses_with_2067_3_2013_namespace() {
        let xml = minimal_cpl_with_ns("http://www.smpte-ra.org/schemas/2067-3/2013");
        let cpl = parse_cpl(&xml).expect("2013 namespace should parse");
        assert_eq!(cpl.content_title.text, "NS Test");
        assert_eq!(cpl.namespace, CplNamespace::Smpte2067_3_2013);
        assert_eq!(cpl.namespace.spec_id(), "ST 2067-3:2013");
        assert_eq!(cpl.namespace.year(), Some(2013));
    }

    /// SMPTE ST 2067-3:2016 namespace.
    #[test]
    fn cpl_parses_with_2067_3_2016_namespace() {
        let xml = minimal_cpl_with_ns("http://www.smpte-ra.org/schemas/2067-3/2016");
        let cpl = parse_cpl(&xml).expect("2016 namespace should parse");
        assert_eq!(cpl.content_title.text, "NS Test");
        assert_eq!(cpl.namespace, CplNamespace::Smpte2067_3_2016);
        assert_eq!(cpl.namespace.year(), Some(2016));
    }

    /// `http://www.smpte-ra.org/ns/2067-3/2020` is not a registered namespace —
    /// ST 2067-3:2020 reuses the 2016 namespace per the canonical XSD. Documents
    /// declaring the fake URI parse but resolve to `Unknown`.
    #[test]
    fn cpl_parses_with_fake_2020_namespace_as_unknown() {
        let xml = minimal_cpl_with_ns("http://www.smpte-ra.org/ns/2067-3/2020");
        let cpl = parse_cpl(&xml).expect("CPL should still parse, namespace just unknown");
        assert_eq!(cpl.content_title.text, "NS Test");
        assert!(matches!(cpl.namespace, CplNamespace::Unknown(_)));
        assert_eq!(cpl.namespace.year(), None);
    }

    /// FIX-3 regression: a CPL with no detectable root xmlns lands in
    /// `Unknown(String::new())` rather than silently defaulting to the 2013
    /// ruleset (the first enum variant).
    #[test]
    fn cpl_without_root_xmlns_lands_in_unknown_not_2013() {
        // No xmlns attribute on the root element at all.
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist>
    <Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
    <IssueDate>2024-01-01T00:00:00Z</IssueDate>
    <ContentTitle>NS Test</ContentTitle>
    <EditRate>24 1</EditRate>
    <SegmentList></SegmentList>
</CompositionPlaylist>"#;
        let cpl = parse_cpl(xml).expect("CPL should still parse without xmlns");
        assert!(
            matches!(cpl.namespace, CplNamespace::Unknown(ref s) if s.is_empty()),
            "expected Unknown(\"\") for missing xmlns, got {:?}",
            cpl.namespace
        );
    }

    /// DCI CPL namespace compatibility (pre-IMF era, ST 429 series).
    #[test]
    fn cpl_parses_with_dci_429_7_namespace() {
        let xml = minimal_cpl_with_ns("http://www.smpte-ra.org/schemas/429-7/2006/CPL");
        let cpl = parse_cpl(&xml).expect("DCI 429-7 namespace should parse");
        assert_eq!(cpl.content_title.text, "NS Test");
        assert_eq!(cpl.namespace, CplNamespace::Dci429_7);
        assert_eq!(cpl.namespace.year(), Some(2006));
    }

    /// Real test corpus: MERIDIAN CPL should detect 2013 namespace.
    #[test]
    fn cpl_meridian_detects_2013_namespace() {
        let xml = include_str!(
            "../../../../test-data/MERIDIAN_161006/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml"
        );
        let cpl = parse_cpl(xml).expect("MERIDIAN CPL should parse");
        assert_eq!(cpl.namespace, CplNamespace::Smpte2067_3_2013);
    }

    #[test]
    fn strict_unknown_mode_rejects_unknown_elements() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>Strict Unknown</ContentTitle>
<ContentKind>Test</ContentKind>
<UnknownElement>oops</UnknownElement>
<SegmentList><Segment><Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id><SequenceList></SequenceList></Segment></SegmentList>
</CompositionPlaylist>"#;

        let options = CplParseOptions {
            unknown_field_mode: UnknownFieldMode::Error,
            ..Default::default()
        };
        let result = parse_cpl_with_options(xml, &options);
        assert!(matches!(result, Err(CplParseError::StrictUnknownXml(_))));
    }

    #[test]
    fn strict_schema_mode_rejects_empty_sequence_list_per_segment() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>Strict Schema</ContentTitle>
<ContentKind>Test</ContentKind>
<SegmentList><Segment><Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id><SequenceList></SequenceList></Segment></SegmentList>
</CompositionPlaylist>"#;

        let options = CplParseOptions {
            schema_strict_mode: SchemaStrictMode::Basic,
            ..Default::default()
        };
        let result = parse_cpl_with_options(xml, &options);
        assert!(matches!(result, Err(CplParseError::StrictSchema(_))));
    }

    #[test]
    fn signature_mode_require_presence_rejects_unsigned_cpl() {
        let xml = minimal_cpl_with_ns("http://www.smpte-ra.org/schemas/2067-3/2013");
        let options = CplParseOptions {
            signature_validation_mode: SignatureValidationMode::RequirePresence,
            ..Default::default()
        };
        let result = parse_cpl_with_options(&xml, &options);
        assert!(matches!(result, Err(CplParseError::StrictSchema(_))));
    }

    #[test]
    fn signature_mode_require_valid_needs_verifier() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>Signed</ContentTitle>
<ContentKind>Test</ContentKind>
<Signature>dummy</Signature>
<SegmentList><Segment><Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id><SequenceList></SequenceList></Segment></SegmentList>
</CompositionPlaylist>"#;

        let options = CplParseOptions {
            signature_validation_mode: SignatureValidationMode::RequireValid,
            ..Default::default()
        };
        let result = parse_cpl_with_options(xml, &options);
        assert!(matches!(
            result,
            Err(CplParseError::SignatureVerifierRequired)
        ));
    }

    #[test]
    fn signature_mode_require_valid_uses_verifier() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>Signed</ContentTitle>
<ContentKind>Test</ContentKind>
<Signature>dummy</Signature>
<SegmentList><Segment><Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id><SequenceList><MainImageSequence><Id>urn:uuid:11111111-1111-1111-1111-111111111111</Id><TrackId>urn:uuid:22222222-2222-2222-2222-222222222222</TrackId><ResourceList><Resource><Id>urn:uuid:33333333-3333-3333-3333-333333333333</Id><IntrinsicDuration>1</IntrinsicDuration></Resource></ResourceList></MainImageSequence></SequenceList></Segment></SegmentList>
</CompositionPlaylist>"#;

        let verifier = AcceptAllSignatureVerifier;
        let options = CplParseOptions {
            signature_validation_mode: SignatureValidationMode::RequireValid,
            signature_verifier: Some(&verifier),
            ..Default::default()
        };
        let result = parse_cpl_with_options(xml, &options);
        assert!(
            result.is_ok(),
            "signature verifier should allow parse: {result:?}"
        );
    }

    #[test]
    fn signature_mode_require_valid_surfaces_verification_failure() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>Signed</ContentTitle>
<ContentKind>Test</ContentKind>
<Signature>dummy</Signature>
<SegmentList><Segment><Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id><SequenceList></SequenceList></Segment></SegmentList>
</CompositionPlaylist>"#;

        let verifier = RejectingSignatureVerifier;
        let options = CplParseOptions {
            signature_validation_mode: SignatureValidationMode::RequireValid,
            signature_verifier: Some(&verifier),
            ..Default::default()
        };
        let result = parse_cpl_with_options(xml, &options);
        assert!(matches!(
            result,
            Err(CplParseError::SignatureVerificationFailed(_))
        ));
    }

    fn build_signed_cpl_with_reference_digest(tamper_digest: bool) -> String {
        let unsigned_xml = r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>Signed Digest CPL</ContentTitle>
<ContentKind>Test</ContentKind>
<SegmentList>
<Segment>
<Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
<SequenceList></SequenceList>
</Segment>
</SegmentList>
</CompositionPlaylist>"#;

        let normalized = normalize_xml_for_digest(unsigned_xml);
        let digest = compute_hash(HashAlgorithm::Sha256, normalized.as_bytes());
        let mut digest_b64 = base64::engine::general_purpose::STANDARD.encode(digest);
        if tamper_digest {
            digest_b64 = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".to_string();
        }

        format!(
            r#"<?xml version="1.0" encoding="UTF-8" ?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>Signed Digest CPL</ContentTitle>
<ContentKind>Test</ContentKind>
<Signature xmlns="http://www.w3.org/2000/09/xmldsig#">
  <SignedInfo>
    <CanonicalizationMethod Algorithm="http://www.w3.org/TR/2001/REC-xml-c14n-20010315"/>
    <SignatureMethod Algorithm="http://www.w3.org/2001/04/xmldsig-more#rsa-sha256"/>
    <Reference URI="">
      <Transforms>
        <Transform Algorithm="http://www.w3.org/2000/09/xmldsig#enveloped-signature"/>
      </Transforms>
      <DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"/>
      <DigestValue>{}</DigestValue>
    </Reference>
  </SignedInfo>
  <SignatureValue>AQ==</SignatureValue>
</Signature>
<SegmentList>
<Segment>
<Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
<SequenceList></SequenceList>
</Segment>
</SegmentList>
</CompositionPlaylist>"#,
            digest_b64
        )
    }

    #[test]
    fn reference_digest_verifier_accepts_valid_uri_empty_digest() {
        let xml = build_signed_cpl_with_reference_digest(false);
        let verifier = ReferenceDigestXmlDsigVerifier;
        assert!(verifier.verify(&xml).is_ok());
    }

    #[test]
    fn reference_digest_verifier_rejects_mismatched_digest() {
        let xml = build_signed_cpl_with_reference_digest(true);
        let verifier = ReferenceDigestXmlDsigVerifier;
        let result = verifier.verify(&xml);
        assert!(result.is_err());
        let error = result.unwrap_err();
        assert!(
            error.contains("DigestValue mismatch"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn signature_mode_require_valid_with_reference_digest_verifier() {
        let xml = build_signed_cpl_with_reference_digest(false);
        let verifier = ReferenceDigestXmlDsigVerifier;
        let options = CplParseOptions {
            signature_validation_mode: SignatureValidationMode::RequireValid,
            signature_verifier: Some(&verifier),
            ..Default::default()
        };
        let result = parse_cpl_with_options(&xml, &options);
        assert!(
            result.is_ok(),
            "expected valid signature digest path to parse: {result:?}"
        );
    }

    #[cfg(all(feature = "xmlsec1", not(target_arch = "wasm32")))]
    #[test]
    fn xmlsec_verifier_surfaces_missing_binary() {
        let xml = minimal_cpl_with_ns("http://www.smpte-ra.org/schemas/2067-3/2013");
        let verifier = XmlSec1Verifier::new().with_binary_path("xmlsec1-definitely-not-installed");
        let error = verifier
            .verify(&xml)
            .expect_err("expected missing binary error");
        assert!(
            error.contains("failed to execute"),
            "unexpected error message: {error}"
        );
    }

    #[cfg(all(feature = "xmlsec", not(target_arch = "wasm32")))]
    #[test]
    fn xmlsec_crate_verifier_rejects_invalid_key_material() {
        let xml = build_signed_cpl_with_reference_digest(false);
        let verifier = XmlSecCrateVerifier::from_pem("not-a-valid-key");
        let error = verifier
            .verify(&xml)
            .expect_err("expected xmlsec key load error");
        assert!(
            error.contains("xmlsec key load failed") || error.contains("xmlsec verify failed"),
            "unexpected error message: {error}"
        );
    }
}

#[cfg(test)]
mod application_identification_tests {
    use super::*;

    const ROOT: &str =
        r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2016">"#;

    fn with_ext(children: &str) -> String {
        format!("{ROOT}<ExtensionProperties>{children}</ExtensionProperties></CompositionPlaylist>")
    }

    #[test]
    fn counts_each_st_2067_2_namespace() {
        for ns in [
            "http://www.smpte-ra.org/schemas/2067-2/2013",
            "http://www.smpte-ra.org/schemas/2067-2/2016",
            "http://www.smpte-ra.org/ns/2067-2/2020",
        ] {
            let el = format!(
                r#"<ApplicationIdentification xmlns="{ns}">urn:x</ApplicationIdentification>"#
            );
            assert_eq!(count_application_identification(&with_ext(&el)), 1, "{ns}");
            let two = format!(
                r#"{el}<cc:ApplicationIdentification xmlns:cc="{ns}">urn:y</cc:ApplicationIdentification>"#
            );
            assert_eq!(count_application_identification(&with_ext(&two)), 2, "{ns}");
        }
    }

    #[test]
    fn vendor_element_with_the_same_local_name_is_not_counted() {
        let xml = with_ext(
            r#"<ApplicationIdentification xmlns="http://www.smpte-ra.org/ns/2067-2/2020">urn:x</ApplicationIdentification><v:ApplicationIdentification xmlns:v="urn:example:vendor">urn:y</v:ApplicationIdentification><ApplicationIdentification>urn:z</ApplicationIdentification>"#,
        );
        assert_eq!(count_application_identification(&xml), 1);
    }

    #[test]
    fn non_adjacent_instances_are_read_into_the_model() {
        let ai = r#"<ApplicationIdentification xmlns="http://www.smpte-ra.org/ns/2067-2/2020">urn:a</ApplicationIdentification>"#;
        let xml = format!(
            r#"<ExtensionProperties>{ai}<n:MaxFALL xmlns:n="http://www.smpte-ra.org/schemas/2067-21/2016">7</n:MaxFALL><v:Other xmlns:v="urn:v"><v:Deep>1</v:Deep></v:Other>{ai}<n:MaxCLL xmlns:n="http://www.smpte-ra.org/schemas/2067-21/2016">9</n:MaxCLL></ExtensionProperties>"#
        );
        let ext: ExtensionProperties = quick_xml::de::from_str(&xml).expect("order-tolerant");
        assert_eq!(
            ext.application_identification.as_deref(),
            Some("urn:a urn:a")
        );
        assert_eq!(ext.max_fall, Some(7));
        assert_eq!(ext.max_cll, Some(9));
    }

    // ExtensionProperties is untrusted `xs:any`: hostile shapes must be read
    // (or refused) in linear time, without recursion and without panics.
    // Each check runs at N and 10 × N and compares (see `test_timing`).

    use crate::test_timing::assert_linear;

    const N: usize = 5_000;
    const AI: &str = r#"<ApplicationIdentification xmlns="http://www.smpte-ra.org/ns/2067-2/2020">urn:a</ApplicationIdentification>"#;
    const OTHER: &str = "<v:Other xmlns:v=\"urn:v\"><v:X>1</v:X></v:Other>";

    fn deep(name: &str, depth: usize) -> String {
        let mut s = String::with_capacity(depth * (2 * name.len() + 5));
        for _ in 0..depth {
            s.push_str(&format!("<{name}>"));
        }
        for _ in 0..depth {
            s.push_str(&format!("</{name}>"));
        }
        s
    }

    #[test]
    fn many_unknown_children_are_skipped_quickly() {
        assert_linear(
            "unknown children",
            N,
            |n| {
                format!(
                    "<ExtensionProperties>{}{AI}</ExtensionProperties>",
                    OTHER.repeat(n)
                )
            },
            |xml| {
                let ext: ExtensionProperties =
                    quick_xml::de::from_str(xml).expect("unknown children are skipped");
                assert_eq!(ext.application_identification.as_deref(), Some("urn:a"));
            },
        );
        assert_linear(
            "count",
            N,
            |n| with_ext(&format!("{}{AI}", OTHER.repeat(n))),
            |xml| assert_eq!(count_application_identification(xml), 1),
        );
    }

    #[test]
    fn many_application_identifications_are_read_in_linear_time() {
        assert_linear(
            "ApplicationIdentification",
            N,
            |n| {
                let xml = format!(
                    "<ExtensionProperties>{}</ExtensionProperties>",
                    AI.repeat(n)
                );
                (n, xml)
            },
            |(n, xml)| {
                let ext: ExtensionProperties = quick_xml::de::from_str(xml).unwrap();
                assert_eq!(
                    ext.application_identification.map(|s| s.split(' ').count()),
                    Some(*n)
                );
            },
        );
        assert_linear(
            "count",
            N,
            |n| (n, with_ext(&AI.repeat(n))),
            |(n, xml)| assert_eq!(count_application_identification(xml), *n),
        );
    }

    #[test]
    fn deeply_nested_unknown_child_is_skipped_without_recursion() {
        assert_linear(
            "deep unknown child",
            N,
            |n| {
                format!(
                    r#"<ExtensionProperties><MaxCLL>9</MaxCLL>{}<MaxFALL>7</MaxFALL></ExtensionProperties>"#,
                    deep("Other", n)
                )
            },
            |xml| {
                let ext: ExtensionProperties =
                    quick_xml::de::from_str(xml).expect("deep unknown child is skipped");
                assert_eq!((ext.max_cll, ext.max_fall), (Some(9), Some(7)));
            },
        );
        assert_linear(
            "count",
            N,
            |n| with_ext(&deep("Other", n)),
            |xml| assert_eq!(count_application_identification(xml), 0),
        );
    }

    /// Nesting inside a modelled child is refused (an error), not recursed.
    #[test]
    fn deeply_nested_known_child_is_an_error_not_a_crash() {
        for name in ["ApplicationIdentification", "MaxCLL", "MaxFALL"] {
            assert_linear(
                name,
                N,
                |n| {
                    format!(
                        "<ExtensionProperties><{name}>{}</{name}></ExtensionProperties>",
                        deep("X", n)
                    )
                },
                |xml| {
                    let res = quick_xml::de::from_str::<ExtensionProperties>(xml);
                    assert!(res.is_err(), "{name}: {res:?}");
                },
            );
        }
    }

    /// The same shapes inside a whole CPL: parse_cpl does not hang or crash.
    #[test]
    fn hostile_extension_properties_in_a_cpl_do_not_hang() {
        type Shape = fn(usize) -> String;
        let shapes: [(&str, Shape); 2] = [
            ("many children", |n| OTHER.repeat(n)),
            ("deep child", |n| deep("Other", n)),
        ];
        for (what, children) in shapes {
            let make = |n| with_ext(&children(n));
            assert_linear(what, N, make, |xml| parse_cpl(xml));
            assert_linear(what, N, make, |xml| count_application_identification(xml));
        }
    }
}
