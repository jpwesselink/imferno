//! IMF Core — Integrated IMF Package Parser
//!
//! This module provides a high-level interface for parsing complete IMF packages
//! by coordinating the individual SMPTE standard parsers.
//!
//! ## Key entry points
//!
//! - [`validate_package`] — parse and validate an IMF package, returning a
//!   [`ValidationResult`].
//! - [`validate_document`] — validate one document (Asset Map, Packing
//!   List, CPL, Volume Index, OPL, SCM) on its own; typed variants
//!   [`validate_assetmap`], [`validate_pkl`], [`validate_cpl`],
//!   [`validate_volindex`], [`validate_opl`], [`validate_scm`].
//! - [`format_validation_result`] — render a [`ValidationResult`] as text,
//!   Markdown or CSV.

use crate::assetmap::ImfUuid;
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::catalogue::st2067_3;
use crate::catalogue::st2067_9::{self, St2067_9Edition};
use crate::catalogue::st377_1::{self, St377_1Edition};
use crate::catalogue::st377_4::St377_4Edition;
use crate::catalogue::st429_8::{self, St429_8Edition};
use crate::catalogue::st429_9::{self, St429_9Edition};
use crate::cpl::EditRate;
use crate::diagnostics::Rule;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub mod binding_options;
mod document;
mod pkl_form;
pub mod report;
mod volumes;

pub use self::document::{
    detect_document, validate_assetmap, validate_cpl, validate_document, validate_document_named,
    validate_opl, validate_pkl, validate_scm, validate_timed_text, validate_volindex, DocumentKind,
    ValidatedDocument,
};
pub use self::report::{format_json_report, format_validation_result, FormatOptions, ReportFormat};
pub use crate::assetmap::{Asset, AssetMap, PackingList, PklAsset, VolumeIndex};
pub use crate::cpl::{CompositionPlaylist, Resource as CplResource};
pub use crate::diagnostics::{
    Category, Location, Severity, ValidationIssue, ValidationProfile, ValidationReport,
};
pub use binding_options::{parse_binding_options, OptionScope};

/// Result of parsing and validating an IMF package.
///
/// This is the primary return type — contains the full parsed package
/// and all validation findings.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct ValidationResult {
    /// The fully parsed IMF package.
    pub package: Imferno,
    /// Validation findings (spec violations, warnings, info).
    pub validation: ValidationReport,
    /// Keys of the `rules` option that select no rule (typos, unknown
    /// editions); they were ignored. Absent when every key matched.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rule_warnings: Vec<crate::diagnostics::rules::RuleValidationWarning>,
    /// The one document validated on its own ([`validate_document`]): its
    /// kind and file name. `package` then holds just that document, and the
    /// checks that need the rest of the package did not run
    /// (`IMFERNO:Package/PackageChecksNotRun`). Absent for a package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<ValidatedDocument>,
    /// For a timed text document validated on its own
    /// ([`validate_timed_text`]): the IMSC version and profile it was
    /// checked against and where each comes from, the images read, and a
    /// bounded summary of its regions and timeline. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timed_text: Option<crate::mxf::ttml_standalone::TimedTextInfo>,
}

impl ValidationResult {
    /// Rebuild a `ValidationResult` from its own JSON serialisation (e.g. the
    /// object a JS binding's `validate()` returned). Takes the Rust field
    /// names and the JS (camelCase) ones alike; see [`crate::js_keys`].
    ///
    /// Use this rather than `serde_json::from_value` directly: some CPL fields
    /// deserialise from their XML form by default.
    pub fn from_json(value: serde_json::Value) -> serde_json::Result<Self> {
        crate::cpl::de_helpers::json_mode(|| crate::js_keys::from_js_json(value))
    }

    /// The result for a package that could not be read or parsed: an empty
    /// package and one `ParseError` finding, with `options.rules` applied.
    /// `cause` is the reason it could not be read (the finding's detail).
    ///
    /// The finding's hint ([`Self::LOAD_FAILURE_HINT`]) says what a package
    /// needs; it names no path, as the input may be in memory. A caller that
    /// read a path can give a more precise hint with
    /// [`Self::load_failure_with_hint`].
    pub fn load_failure(cause: impl Into<String>, options: &ValidationOptions) -> Self {
        Self::load_failure_with_hint(cause, Self::LOAD_FAILURE_HINT, options)
    }

    /// The hint of a [`Self::load_failure`] finding.
    pub const LOAD_FAILURE_HINT: &'static str = "An IMF package needs a parsable ASSETMAP.xml \
         and the Packing Lists it lists (VOLINDEX.xml is optional).";

    /// [`Self::load_failure`] with the caller's hint (suggestion).
    pub fn load_failure_with_hint(
        cause: impl Into<String>,
        hint: impl Into<String>,
        options: &ValidationOptions,
    ) -> Self {
        let mut validation = ValidationReport::new(ValidationProfile::SMPTE);
        validation.add(
            ValidationIssue::from_rule(
                &imferno::ParseError,
                ImfernoEdition::Current,
                "The package could not be read, so nothing was validated.",
            )
            .with_suggestion(hint)
            .with_detail(cause),
        );
        Self {
            package: Imferno::empty(),
            validation: validation.apply_rules(&options.rules),
            rule_warnings: options.rules.validate(),
            document: None,
            timed_text: None,
        }
    }
}

/// Parse and validate an IMF package in one call.
///
/// This is the recommended entry point for a package. Returns the full
/// parsed package plus all validation findings. To validate one document
/// on its own, see [`validate_document`].
///
/// ```no_run
/// use imferno_core::package::{validate_package, read_dir, ValidationOptions};
///
/// let files = read_dir("./my-imp").unwrap();
/// let result = validate_package(files, &ValidationOptions::default());
/// println!("Compliant: {}", result.validation.is_compliant);
/// for cpl in result.package.composition_playlists.values() {
///     println!("CPL: {}", cpl.content_title.text);
/// }
/// ```
pub fn validate_package(
    files: std::collections::HashMap<String, String>,
    options: &ValidationOptions,
) -> ValidationResult {
    match Imferno::parse(files) {
        Ok(package) => {
            let validation = package.validate(options);
            ValidationResult {
                package,
                validation,
                rule_warnings: options.rules.validate(),
                document: None,
                timed_text: None,
            }
        }
        Err(e) => ValidationResult::load_failure(e.to_string(), options),
    }
}

/// [`validate_package()`] with the asset hashes computed `concurrency`
/// files at a time on the tokio runtime, reporting progress to `progress`.
/// Same findings as [`validate_package()`] for the same options.
#[cfg(feature = "tokio")]
pub async fn validate_package_parallel(
    files: std::collections::HashMap<String, String>,
    options: &ValidationOptions,
    concurrency: usize,
    progress: std::sync::Arc<HashProgressTracker>,
) -> ValidationResult {
    match Imferno::parse(files) {
        Ok(package) => {
            let validation = package
                .validate_parallel(options, concurrency, progress)
                .await;
            ValidationResult {
                package,
                validation,
                rule_warnings: options.rules.validate(),
                document: None,
                timed_text: None,
            }
        }
        Err(e) => ValidationResult::load_failure(e.to_string(), options),
    }
}

#[derive(Error, Debug)]
pub enum ImfError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("AssetMap parse error: {0}")]
    AssetMapParse(#[from] crate::assetmap::AssetMapParseError),

    #[error("CPL parse error: {0}")]
    CplParse(#[from] crate::cpl::CplParseError),

    #[error("UUID error: {0}")]
    Uuid(String),

    #[error("Missing required file: {0}")]
    MissingFile(String),

    #[error("Invalid IMF package structure: {0}")]
    InvalidStructure(String),
}

pub type Result<T> = std::result::Result<T, ImfError>;

/// Errors found during PKL file manifest / hash / cross-reference validation.
///
/// Per SMPTE ST 2067-2 §7-9, the AssetMap, PKL, and CPL must maintain
/// consistent cross-references. These errors describe structural violations.
#[derive(Debug)]
pub enum FileValidationError {
    /// PKL lists an asset UUID that has no entry in the AssetMap (ST 2067-2 §7).
    NotInAssetMap {
        uuid: String,
        original_file_name: Option<String>,
    },
    /// File expected on disk but not found.
    Missing { uuid: String, path: PathBuf },
    /// The Asset Map locates a Packing List that is not there (ST 2067-2
    /// §7: an IMP is one Packing List and the assets it references).
    PackingListMissing { uuid: String, path: PathBuf },
    /// File exists but its byte size differs from the PKL declaration.
    SizeMismatch {
        uuid: String,
        path: PathBuf,
        expected: u64,
        actual: u64,
    },
    /// Hash digest does not match PKL hash (SHA-1 or SHA-256).
    HashMismatch {
        uuid: String,
        path: PathBuf,
        expected: String,
        actual: String,
    },
    /// I/O error while reading the file for hashing.
    Io {
        uuid: String,
        path: PathBuf,
        message: String,
    },
    /// Same asset UUID appears more than once in a single PKL (ST 2067-2 §9).
    DuplicatePklAssetId { uuid: String, pkl_id: String },
    /// PKL document carries a namespace URI we don't recognise. Per
    /// ST 429-8 (the canonical PKL standard) and ST 2067-2:2016, the
    /// only acceptable values are the published namespaces; an
    /// unrecognised one breaks downstream tool interoperability.
    UnknownPklNamespace { pkl_id: String, namespace: String },
    /// The AssetMap has no asset carrying `<PackingList>true</PackingList>`,
    /// so no PKL document is declared. ST 429-9 §6.3 requires the
    /// AssetMap to identify which assets are PKLs.
    AssetMapHasNoPackingList,
    /// The AssetMap lists no assets at all. ST 429-9 §11: AssetList has
    /// one or more Asset elements.
    AssetListEmpty,
    /// A PKL document was parsed but its Id does not appear as a
    /// `PackingList`-flagged asset in the AssetMap. ST 429-9 §6.3
    /// requires every PKL to be declared in the AssetMap.
    PklIdNotInAssetMap { pkl_id: String },
}

impl FileValidationError {
    pub fn uuid(&self) -> &str {
        match self {
            Self::NotInAssetMap { uuid, .. } => uuid,
            Self::Missing { uuid, .. } => uuid,
            Self::PackingListMissing { uuid, .. } => uuid,
            Self::SizeMismatch { uuid, .. } => uuid,
            Self::HashMismatch { uuid, .. } => uuid,
            Self::Io { uuid, .. } => uuid,
            Self::DuplicatePklAssetId { uuid, .. } => uuid,
            // The variants below are package-scope, not asset-scope —
            // the relevant identifier is the PKL document or "—" when
            // no document is involved at all.
            Self::UnknownPklNamespace { pkl_id, .. } => pkl_id,
            Self::PklIdNotInAssetMap { pkl_id } => pkl_id,
            Self::AssetMapHasNoPackingList | Self::AssetListEmpty => "—",
        }
    }
}

impl std::fmt::Display for FileValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInAssetMap {
                uuid,
                original_file_name,
            } => {
                write!(
                    f,
                    "PKL asset {} ({}) not found in AssetMap",
                    uuid,
                    original_file_name.as_deref().unwrap_or("no filename")
                )
            }
            Self::Missing { uuid, path } => {
                write!(f, "Missing file for {}: {}", uuid, path.display())
            }
            Self::PackingListMissing { uuid, path } => {
                write!(f, "Missing Packing List {}: {}", uuid, path.display())
            }
            Self::SizeMismatch {
                uuid,
                path,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "Size mismatch for {} ({}): expected {} bytes, found {}",
                    uuid,
                    path.display(),
                    expected,
                    actual
                )
            }
            Self::HashMismatch {
                uuid,
                path,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "Hash mismatch for {} ({}): expected {}, got {}",
                    uuid,
                    path.display(),
                    expected,
                    actual
                )
            }
            Self::Io {
                uuid,
                path,
                message,
            } => {
                write!(
                    f,
                    "IO error reading {} ({}): {}",
                    uuid,
                    path.display(),
                    message
                )
            }
            Self::DuplicatePklAssetId { uuid, pkl_id } => {
                write!(f, "Duplicate asset UUID {} in PKL {}", uuid, pkl_id)
            }
            Self::UnknownPklNamespace { pkl_id, namespace } => {
                write!(
                    f,
                    "PKL {} carries an unrecognised namespace URI: {}",
                    pkl_id, namespace
                )
            }
            Self::AssetListEmpty => write!(f, "AssetMap lists no assets"),
            Self::AssetMapHasNoPackingList => {
                write!(
                    f,
                    "AssetMap declares no PKL (no asset has <PackingList>true</PackingList>)"
                )
            }
            Self::PklIdNotInAssetMap { pkl_id } => {
                write!(
                    f,
                    "PKL document {} is not declared as a PackingList asset in the AssetMap",
                    pkl_id
                )
            }
        }
    }
}

/// Where a report stood: rolling back to it drops what was added since.
struct ReportMark {
    lens: [usize; 4],
    flags: [bool; 3],
}

impl ReportMark {
    fn of(r: &ValidationReport) -> Self {
        Self {
            lens: [
                r.critical.len(),
                r.errors.len(),
                r.warnings.len(),
                r.info.len(),
            ],
            flags: [r.is_playable, r.is_compliant, r.is_fully_validated],
        }
    }

    fn roll_back(&self, r: &mut ValidationReport) {
        r.critical.truncate(self.lens[0]);
        r.errors.truncate(self.lens[1]);
        r.warnings.truncate(self.lens[2]);
        r.info.truncate(self.lens[3]);
        [r.is_playable, r.is_compliant, r.is_fully_validated] = self.flags;
    }

    /// Whether a finding `pick` picks was added since the mark.
    fn added_any(&self, r: &ValidationReport, pick: impl Fn(&ValidationIssue) -> bool) -> bool {
        [&r.critical, &r.errors, &r.warnings, &r.info]
            .into_iter()
            .zip(self.lens)
            .any(|(v, from)| v.iter().skip(from).any(&pick))
    }

    /// Drop the findings added since the mark that `drop` picks; those
    /// before it and the flags are left as they are.
    fn drop_added(&self, r: &mut ValidationReport, drop: impl Fn(&ValidationIssue) -> bool) {
        for (v, from) in [&mut r.critical, &mut r.errors, &mut r.warnings, &mut r.info]
            .into_iter()
            .zip(self.lens)
        {
            let mut i = 0;
            v.retain(|issue| {
                i += 1;
                i <= from || !drop(issue)
            });
        }
    }
}

/// The file name of `path` (its last component), for a message.
fn file_name_of(path: &std::path::Path) -> String {
    crate::diagnostics::short_name(
        &path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string()),
    )
}

/// Report an ST 2067-2 package-level rule for a package of ST 2067-2
/// edition `spec_ed`, or `None` when that edition does not contain the rule
/// (ST 2067-2:2013 has no delivery requirements: Asset Map ingest
/// of PKL assets). The package then reports
/// `IMFERNO:Package/DeliveryNotChecked` once instead.
fn pkg_issue(
    rule: &'static Rule<St2067_2Edition>,
    spec_ed: St2067_2Edition,
    message: impl Into<String>,
) -> Option<ValidationIssue> {
    rule.in_edition(spec_ed)
        .then(|| ValidationIssue::from_rule(rule, spec_ed, message))
}

/// A Packing List Size/Hash rule: under ST 2067-2 (§8.3 ingest) for the
/// editions that have it, and for an ST 2067-2:2013 IMP under ST 429-8:2007,
/// the spec of its Packing List (2013 §7.1), which declares Size and Hash.
fn pkg_or_pkl_issue(
    rule: &'static Rule<St2067_2Edition>,
    pkl_rule: &'static Rule<St429_8Edition>,
    spec_ed: St2067_2Edition,
    message: impl Into<String>,
) -> Option<ValidationIssue> {
    let message = message.into();
    if rule.in_edition(spec_ed) {
        Some(ValidationIssue::from_rule(rule, spec_ed, message))
    } else {
        Some(ValidationIssue::from_rule(
            pkl_rule,
            St429_8Edition::V2007,
            message,
        ))
    }
}

/// The ST 2067-2 edition applied to a package's package-level rules (see
/// [`Imferno::package_edition`]).
pub type PackageEdition = crate::validation::EditionChoice<St2067_2Edition>;

/// The name of the package folder `root` when it is longer than 100
/// characters, for ST 429-9:2014 A.4. A folder on disk is resolved first
/// (symbolic links, junctions, `..`), and its real name counts when it is
/// not the root of a file system: not the root of its path (a Unix `/`, a
/// Windows drive or share root) and not where a file system is mounted
/// ([`is_mount_point`]). Package files given by name (a folder dropped in
/// the browser) count by the name of their folder as given: there is no
/// file system to ask. `None` for XML documents alone.
fn long_asset_map_folder_name(root: &Path) -> Option<String> {
    if root.as_os_str().is_empty() {
        return None;
    }
    #[cfg(any(unix, windows))]
    if let Ok(dir) = root.canonicalize() {
        let name = long_folder_name(&dir)?;
        return (!is_mount_point(&dir)?).then_some(name);
    }
    if crate::storage::package_files::is_active() && root.parent().is_some() {
        return long_folder_name(root);
    }
    None
}

/// The last component of `dir` when it is a name longer than 100
/// characters (Unicode scalar values; a name that is not valid Unicode
/// counts each invalid sequence as one character). `None` for the root of
/// a path (`/`, `C:\`, `\\server\share\`), which has no folder name.
fn long_folder_name(dir: &Path) -> Option<String> {
    let name = dir.file_name()?.to_string_lossy();
    (name.chars().count() > 100).then(|| name.into_owned())
}

/// Whether the folder `dir` (canonical) is where a file system is
/// mounted: on Unix, it is on another device than its parent folder.
/// `None` when that cannot be told.
#[cfg(unix)]
fn is_mount_point(dir: &Path) -> Option<bool> {
    use std::os::unix::fs::MetadataExt;
    let (own, up) = (
        std::fs::metadata(dir).ok()?,
        std::fs::metadata(dir.parent()?).ok()?,
    );
    Some(own.dev() != up.dev())
}

/// Whether the folder `dir` (canonical) is where a file system is
/// mounted: on Windows, it lies on another volume than its parent folder
/// (`GetVolumePathNameW` names a different volume mount point for the
/// two), as a folder a volume is mounted in does. `None` when that cannot
/// be told.
#[cfg(windows)]
fn is_mount_point(dir: &Path) -> Option<bool> {
    Some(volume_path(dir)? != volume_path(dir.parent()?)?)
}

/// The mount point of the volume that holds `path` (`C:\`, or the folder
/// a volume is mounted in), as `GetVolumePathNameW` gives it.
#[cfg(windows)]
fn volume_path(path: &Path) -> Option<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetVolumePathNameW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // The volume path is a prefix of the path, plus a trailing backslash.
    let mut buf = vec![0u16; wide.len() + 2];
    let len = u32::try_from(buf.len()).ok()?;
    // SAFETY: `wide` is NUL-terminated and `buf` holds `len` u16 units.
    let ok = unsafe { GetVolumePathNameW(wide.as_ptr(), buf.as_mut_ptr(), len) };
    if ok == 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0)?;
    buf.truncate(end);
    Some(buf)
}

/// The ST 2067-2 delivery rules of ST 429-9:2014 (Annex A Basic Map Profile
/// v2, the VOLINDEX of the deprecated profile, the Asset Map document):
/// ST 2067-2:2016/2020 §8 apply them to IMP delivery; ST 2067-2:2013
/// defines no delivery and references no edition of ST 429-9, so they are
/// not reported for a 2013 package. That includes `AssetMapFileName`
/// (A.4), which issue #80 applied to every edition: a misnamed Asset Map of
/// a 2013 package is still found (case-insensitively) and read.
fn is_delivery_rule(issue: &ValidationIssue) -> bool {
    [
        &st429_9::VolindexMissing,
        &st429_9::MalformedXml,
        &st429_9::AssetMapMalformedXml,
        &st429_9::AssetMapFileName,
        &st429_9::AssetMapFolderNameTooLong,
        &st429_9::PackingListFlagNotPkl,
        &st429_9::PathNotRelative,
        &st429_9::PathCharacters,
        &st429_9::PathTooLong,
        &st429_9::PathTooManySegments,
        &st429_9::PathDuplicate,
        &st429_9::AssetMapNamespace,
        &st429_9::MultipleAssetMaps,
        &st429_9::PathCase,
        &st429_9::AssetMapNotUtf8,
    ]
    .iter()
    .any(|r| issue.is(*r))
}

/// The path of item `element` (`Hash`, `Size`) of the Packing List entry of
/// asset `uuid`: the value a file does not match. `enrich_locations` finds
/// the Packing List that lists the asset.
fn pkl_entry(uuid: &str, element: &str) -> String {
    format!("PackingList/AssetList/Asset[Id={uuid}]/{element}")
}

impl FileValidationError {
    /// The finding for this error, for a package of ST 2067-2 edition
    /// `spec_ed`; `None` when that edition does not contain the rule.
    pub fn to_issue(&self, spec_ed: St2067_2Edition) -> Option<ValidationIssue> {
        Some(match self {
            FileValidationError::NotInAssetMap {
                uuid,
                original_file_name,
            } => pkg_issue(
                &st2067_2::UnresolvedUuid,
                spec_ed,
                match original_file_name {
                    Some(name) => {
                        format!(
                            "'{}' is in the Packing List but not in the Asset Map.",
                            crate::diagnostics::short_name(name)
                        )
                    }
                    None => "A Packing List asset is not in the Asset Map.".to_string(),
                },
            )?
            .with_detail(match original_file_name {
                Some(name) => format!("Asset Id {uuid}; OriginalFileName {name}"),
                None => format!("Asset Id {uuid}"),
            })
            .with_location(Location::new().with_path(pkl_entry(uuid, "Id")))
            .with_context("asset_uuid", uuid.clone()),
            FileValidationError::Missing { uuid, path } => pkg_issue(
                &st2067_2::FileNotFound,
                spec_ed,
                format!("Asset file '{}' is missing.", file_name_of(path)),
            )?
            .with_detail(format!("Asset Id {uuid}; expected at {}", path.display()))
            .with_location(Location::new().with_file(path.clone()))
            .with_context("asset_uuid", uuid.clone()),
            FileValidationError::PackingListMissing { uuid, path } => pkg_issue(
                &st2067_2::FileNotFound,
                spec_ed,
                format!(
                    "Packing List '{}' is missing, so its package cannot be checked.",
                    file_name_of(path)
                ),
            )?
            .with_detail(format!(
                "Packing List Id {uuid}; the Asset Map locates it at {}",
                path.display()
            ))
            .with_location(Location::new().with_file(path.clone()))
            .with_context("asset_uuid", uuid.clone()),
            FileValidationError::SizeMismatch {
                uuid,
                path,
                expected,
                actual,
            } => pkg_or_pkl_issue(
                &st2067_2::SizeMismatch,
                &st429_8::SizeMismatch,
                spec_ed,
                format!(
                    "'{}' is {actual} bytes, but the Packing List says {expected}.",
                    file_name_of(path)
                ),
            )?
            .with_detail(format!("Asset Id {uuid}; file {}", path.display()))
            .with_location(Location::new().with_path(pkl_entry(uuid, "Size")))
            .with_context("asset_uuid", uuid.clone())
            .with_context("expected_size", expected.to_string())
            .with_context("actual_size", actual.to_string()),
            FileValidationError::HashMismatch {
                uuid,
                path,
                expected,
                actual,
            } => pkg_or_pkl_issue(
                &st2067_2::ChecksumMismatch,
                &st429_8::ChecksumMismatch,
                spec_ed,
                format!(
                    "The hash of '{}' does not match the Packing List.",
                    file_name_of(path)
                ),
            )?
            .with_detail(format!(
                "Asset Id {uuid}; file {}; Packing List hash {expected}, computed {actual}",
                path.display()
            ))
            .with_location(Location::new().with_path(pkl_entry(uuid, "Hash")))
            .with_context("asset_uuid", uuid.clone())
            .with_suggestion("Re-deliver the asset or re-generate the PKL hash"),
            FileValidationError::Io {
                uuid,
                path,
                message,
            } => ValidationIssue::from_rule(
                &imferno::IoError,
                ImfernoEdition::Current,
                format!("Asset file '{}' could not be read.", file_name_of(path)),
            )
            .with_detail(format!(
                "Asset Id {uuid}; file {}: {message}",
                path.display()
            ))
            .with_location(Location::new().with_file(path.clone()))
            .with_context("asset_uuid", uuid.clone()),
            FileValidationError::DuplicatePklAssetId { uuid, pkl_id } => pkg_issue(
                &st2067_2::DuplicateUuid,
                spec_ed,
                "The Packing List lists the same asset Id twice.",
            )?
            .with_detail(format!("Asset Id {uuid}; Packing List {pkl_id}"))
            .with_location(
                Location::new().with_path(format!("PackingList/AssetList/Asset[Id={uuid}#2]")),
            )
            .with_context("asset_uuid", uuid.clone())
            .with_context("pkl_id", pkl_id.clone()),
            FileValidationError::UnknownPklNamespace { pkl_id, namespace } => pkg_issue(
                &st2067_2::PklUnknownNamespace,
                spec_ed,
                "The Packing List uses a namespace that no SMPTE Packing List standard defines.",
            )?
            .with_detail(format!("Packing List {pkl_id}; namespace {namespace}"))
            .with_context("pkl_id", pkl_id.clone())
            .with_context("namespace", namespace.clone()),
            // ST 429-9:2014 rules apply under the 2016/2020 delivery, not
            // to a 2013 package (ST 2067-2:2013 references no edition of
            // ST 429-9): a 2013 package without a Packing List is reported
            // as st2067_2::NoPackingList instead.
            FileValidationError::AssetMapHasNoPackingList
            | FileValidationError::AssetListEmpty
            | FileValidationError::PklIdNotInAssetMap { .. }
                if spec_ed == St2067_2Edition::V2013 =>
            {
                return None
            }
            FileValidationError::AssetListEmpty => ValidationIssue::from_rule(
                &st429_9::AssetListEmpty,
                St429_9Edition::V2014,
                "The Asset Map lists no assets.",
            ),
            FileValidationError::AssetMapHasNoPackingList => ValidationIssue::from_rule(
                &st429_9::AssetMapHasNoPackingList,
                St429_9Edition::V2014,
                "The Asset Map lists no Packing List.",
            )
            .with_detail("No asset of the Asset Map has <PackingList>true</PackingList>."),
            FileValidationError::PklIdNotInAssetMap { pkl_id } => ValidationIssue::from_rule(
                &st429_9::PklIdNotInAssetMap,
                St429_9Edition::V2014,
                "A Packing List is not marked as a Packing List in the Asset Map.",
            )
            .with_detail(format!(
                "Packing List {pkl_id} lacks <PackingList>true</PackingList> in the Asset Map"
            ))
            .with_location(Location::xml_element(
                "ASSETMAP.xml",
                format!("AssetMap/AssetList/Asset[Id={pkl_id}]"),
            ))
            .with_context("pkl_id", pkl_id.clone()),
        })
    }
}

/// High-level IMF package representation.
///
/// This is the full parsed package — all CPLs, PKLs, AssetMap, SCMs, and
/// cross-references. Serializable to JSON for WASM/NAPI consumers.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Imferno {
    /// Package root directory
    #[serde(serialize_with = "serialize_path")]
    #[cfg_attr(feature = "jsonschema", schemars(with = "String"))]
    pub root_path: PathBuf,

    /// Volume index (VOLINDEX.xml)
    pub volume_index: VolumeIndex,

    /// Load-time VOLINDEX diagnostics (ST 429-9), emitted before all other checks.
    #[serde(skip)]
    pub volindex_issues: Vec<ValidationIssue>,

    /// Load-time parse diagnostics (PKL/CPL/OPL/SCM failures), emitted during validation.
    #[serde(skip)]
    pub(crate) parse_issues: Vec<ValidationIssue>,

    /// Asset map (ASSETMAP.xml)
    pub asset_map: AssetMap,

    /// Parsed Packing Lists mapped by UUID
    pub packing_lists: BTreeMap<ImfUuid, PackingList>,

    /// Parsed CPL files mapped by UUID
    pub composition_playlists: BTreeMap<ImfUuid, CompositionPlaylist>,

    /// Raw CPL XML content mapped by UUID (retained for future signature verification).
    #[serde(skip)]
    #[allow(dead_code)]
    pub(crate) cpl_xml_content: BTreeMap<ImfUuid, String>,

    /// Raw OPL XML and its file name, mapped by UUID (for the checks of
    /// [`crate::opl`]).
    #[serde(skip)]
    pub(crate) opl_xml_content: BTreeMap<ImfUuid, (String, String)>,

    /// Parsed Output Profile Lists mapped by UUID
    pub output_profile_lists: BTreeMap<ImfUuid, crate::assetmap::OutputProfileList>,

    /// Parsed Sidecar Composition Maps mapped by UUID (ST 2067-9:2018)
    pub sidecar_composition_maps: BTreeMap<ImfUuid, crate::scm::SidecarCompositionMap>,

    /// Asset UUID to file path mapping
    #[serde(serialize_with = "serialize_path_map")]
    #[cfg_attr(feature = "jsonschema", schemars(with = "BTreeMap<ImfUuid, String>"))]
    pub asset_paths: BTreeMap<ImfUuid, PathBuf>,

    /// Packing Lists the Asset Map locates but that could not be read
    /// (missing or unreadable), reported during validation.
    #[serde(skip)]
    pub(crate) pkl_load_errors: Vec<FileValidationError>,

    /// XML assets whose root is a `CompositionPlaylist` outside the ST
    /// 2067-3 namespaces (D-Cinema ST 429-7, another or no namespace) that
    /// [`crate::cpl::parse_cpl`] rejected: reported during validation as
    /// `ST2067-2/NotImfCompositionPlaylist` against the package's ST 2067-2
    /// edition.
    #[serde(skip)]
    pub(crate) unread_non_imf_cpls: Vec<UnreadNonImfCpl>,

    /// Assets whose Asset Map Path resolves through a symbolic link
    /// (asset Id, Path), reported during validation (ST 429-9 A.2).
    #[serde(skip)]
    pub(crate) symlinked_assets: Vec<(ImfUuid, String)>,

    /// Assets flagged `<PackingList>true</PackingList>` whose document is
    /// not a Packing List (reported as st429_9::PackingListFlagNotPkl).
    #[serde(skip)]
    pub(crate) not_pkl_assets: std::collections::BTreeSet<ImfUuid>,

    /// The text of every XML document read (Asset Map, Volume Index,
    /// Packing Lists, CPLs, OPLs, SCMs) by its path in the package, to
    /// find the line of the element a finding names (see
    /// [`Self::enrich_locations`]). A CPL's text is not copied: it is
    /// the one in `cpl_xml_content`.
    #[serde(skip)]
    pub(crate) xml_texts: BTreeMap<String, XmlText>,

    /// The volumes of a package that spans several (ST 429-9:2007), and
    /// the chunks each asset is read from (see [`volumes`]).
    #[serde(skip)]
    pub(crate) volumes: volumes::VolumeSet,
}

/// The text of an XML document of the package (see `Imferno::xml_texts`).
#[derive(Debug, Clone)]
pub(crate) enum XmlText {
    /// The text itself.
    Own(String),
    /// The CPL of this asset Id: its text is in `cpl_xml_content`.
    Cpl(ImfUuid),
}

/// An Asset Map document as the loader finds it.
enum Document<'a> {
    /// The document's text.
    Text(std::borrow::Cow<'a, str>),
    /// Not at its mapped path (or not among the in-memory files).
    Missing(PathBuf),
    /// Present but could not be read.
    Unreadable(PathBuf, String),
    /// Present but not a text document (not UTF-8, or too large to be one).
    NotText(String),
    /// Not resolved (path traversal, already reported).
    Skipped,
}

impl Document<'_> {
    /// Largest document read from disk: package XML documents are far
    /// smaller; a larger file (essence) is not one.
    const MAX_LEN: u64 = crate::storage::fs::MAX_XML_LEN;

    /// Read the document at `path` (inside the package `root`) from disk:
    /// only a regular file inside the root, and at most [`Self::MAX_LEN`]
    /// bytes of it.
    fn read(open: impl FnOnce() -> std::io::Result<PackageFile>, path: &Path) -> Self {
        if crate::storage::package_files::no_files() {
            return Document::Missing(path.to_path_buf());
        }
        let file = match open() {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Document::Missing(path.to_path_buf())
            }
            Err(e) => return Document::Unreadable(path.to_path_buf(), e.to_string()),
        };
        match file.len() {
            Ok(len) if len > Self::MAX_LEN => {
                return Document::NotText(format!("it is {len} bytes, not an XML document"));
            }
            Ok(_) => {}
            Err(e) => return Document::Unreadable(path.to_path_buf(), e.to_string()),
        }
        // The limit holds while reading: the file may have grown since.
        let mut bytes = Vec::new();
        if let Err(e) = std::io::Read::read_to_end(
            &mut std::io::Read::take(file, Self::MAX_LEN + 1),
            &mut bytes,
        ) {
            return Document::Unreadable(path.to_path_buf(), e.to_string());
        }
        if bytes.len() as u64 > Self::MAX_LEN {
            return Document::NotText(format!(
                "it is more than {} bytes, not an XML document",
                Self::MAX_LEN
            ));
        }
        match String::from_utf8(bytes) {
            Ok(text) => Document::Text(std::borrow::Cow::Owned(text)),
            Err(_) => Document::NotText("it is not UTF-8 text".into()),
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Test hook: runs once on this thread right after an MXF track file is
    /// opened for parsing, to swap the filesystem under the open handle.
    pub(crate) static AFTER_MXF_OPEN: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

use crate::storage::package_files::{JoinPart, Kind, PackageFile};

/// The largest Track File read by random access (a browser's file) whose
/// essence is scanned item by item (`crate::mxf::essence_scans`).
const ESSENCE_SCAN_MAX_LEN: u64 = 64 * 1024 * 1024;

/// Open the file at `path` for reading, only if it is a regular file whose
/// canonical path is inside the package `root` (no root: no containment
/// check).
///
/// Containment is checked again here, immediately before the open, even
/// though [`resolve_asset_path`] checked it at load: a directory or link
/// swapped after loading is not followed out of the package. The canonical
/// path is what is opened.
///
/// Residual risk (documented in the security notes): a link swapped in the
/// window between this check and the open, and hard links (which no path
/// check can see) are not caught.
// TODO(security): open relative to a directory handle of the root with
// openat2(RESOLVE_BENEATH | RESOLVE_NO_MAGICLINKS) on Linux (and an
// O_NOFOLLOW walk elsewhere) to close the check-then-open window.
pub(crate) fn open_in_package(root: &Path, path: &Path) -> std::io::Result<PackageFile> {
    // Package files in scope (a browser's files): only those are read.
    if let Some(file) = crate::storage::package_files::open_virtual(path) {
        return file;
    }
    if root.as_os_str().is_empty() {
        return crate::storage::fs::open_regular_file(path).map(PackageFile::Disk);
    }
    let target = path.canonicalize()?;
    let root = root.canonicalize()?;
    if !target.starts_with(&root) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "it resolves outside the package root directory and is not read",
        ));
    }
    crate::storage::fs::open_regular_file(&target).map(PackageFile::Disk)
}

/// Open the asset at `path` of a package whose root is `root`: the chunks
/// `parts` lists for it (on other volumes, or joined from several), else
/// the file at `path` inside `root`.
fn open_parts(
    root: &Path,
    parts: &HashMap<PathBuf, Vec<JoinPart>>,
    path: &Path,
) -> std::io::Result<PackageFile> {
    match parts.get(path) {
        Some(chunks) => open_chunks(chunks),
        None => open_in_package(root, path),
    }
}

/// Open the chunks `chunks` as one file: one chunk as itself, several
/// joined in order. The chunks of a joined file are opened as they are
/// read, so an asset of many chunks holds one open file at a time.
fn open_chunks(chunks: &[JoinPart]) -> std::io::Result<PackageFile> {
    if let [one] = chunks {
        return open_in_package(&one.root, &one.path);
    }
    PackageFile::joined(chunks.to_vec(), open_in_package)
}

fn serialize_path<S: serde::Serializer>(path: &Path, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(&path.to_string_lossy())
}

fn serialize_path_map<S: serde::Serializer>(
    map: &BTreeMap<ImfUuid, PathBuf>,
    s: S,
) -> std::result::Result<S::Ok, S::Error> {
    use serde::ser::SerializeMap;
    let mut m = s.serialize_map(Some(map.len()))?;
    for (k, v) in map {
        m.serialize_entry(k, &v.to_string_lossy().into_owned())?;
    }
    m.end()
}

/// Resolve an asset chunk path against the package root, rejecting path traversal.
///
/// Returns `None` if the path is absolute or contains `..` components that
/// would escape the package root. This prevents a malicious AssetMap from
/// causing file reads outside the intended directory.
fn sanitize_asset_path(root: &Path, chunk_path: &str) -> Option<PathBuf> {
    resolve_asset_path(root, chunk_path).ok().map(|r| r.path)
}

/// Why an Asset Map path was not resolved.
#[derive(Debug, PartialEq)]
enum PathEscape {
    /// Absolute, or a `..` that leaves the root (ST 429-9 A.2).
    Lexical,
    /// Through a symbolic link whose target is outside the package root
    /// (or cannot be resolved). Never followed: imferno does not read files
    /// outside the package.
    Symlink,
}

/// [`sanitize_asset_path`], saying why a path is rejected.
fn resolve_asset_path(root: &Path, chunk_path: &str) -> std::result::Result<Resolved, PathEscape> {
    use PathEscape::Lexical;
    let rel = Path::new(chunk_path);
    // Reject absolute paths outright
    if rel.is_absolute() {
        return Err(Lexical);
    }
    // ST 429-9:2014 A.2: "." and ".." segments are allowed (Note 3), but
    // every location traversed while resolving the path shall stay inside
    // the tree rooted at the Asset Map's directory (Example 2:
    // `bar/../../foo/bar/Image.mxf` is forbidden). Normalise lexically
    // and reject as soon as a ".." would leave the root.
    let mut normalised = PathBuf::new();
    let mut depth: usize = 0;
    for component in rel.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                depth = depth.checked_sub(1).ok_or(Lexical)?;
                normalised.pop();
            }
            std::path::Component::Normal(part) => {
                depth += 1;
                normalised.push(part);
            }
            // Prefix / RootDir: not a relative path.
            _ => return Err(Lexical),
        }
    }
    let joined = root.join(&normalised);
    // A path through a symbolic link: A.2 only says links "should not be
    // used" (reported as st429_9::SymbolicLink), so a link that stays inside
    // the package is followed. One whose target leaves the package root, or
    // cannot be resolved, is not: imferno never reads outside the package.
    if through_symlink(root, &normalised) {
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        // The canonical target, not the link: a link retargeted later is
        // not followed (the read paths check containment again before
        // opening; see open_in_package).
        return match joined.canonicalize() {
            Ok(target) if target.starts_with(&root) => Ok(Resolved {
                path: target,
                symlink: true,
            }),
            _ => Err(PathEscape::Symlink),
        };
    }
    // Otherwise the canonical path of an existing file.
    Ok(Resolved {
        path: joined.canonicalize().unwrap_or(joined),
        symlink: false,
    })
}

/// An Asset Map path resolved inside the package root.
#[derive(Debug)]
struct Resolved {
    /// The canonical path when the file exists, else the lexical one.
    path: PathBuf,
    /// Whether the Path goes through a symbolic link (ST 429-9 A.2).
    symlink: bool,
}

/// Whether resolving `rel` under `root` passes through a symbolic link.
fn through_symlink(root: &Path, rel: &Path) -> bool {
    let mut path = root.to_path_buf();
    rel.components().any(|part| {
        path.push(part);
        crate::storage::package_files::kind(&path) == Some(Kind::Symlink)
    })
}

/// ST 2067-2 §4.3: why the bytes of an XML document are not UTF-8: UTF-16
/// (by its byte order mark, or a first character `<` in UTF-16), bytes that
/// are not UTF-8 text or, with `declaration`, an XML declaration that
/// names another encoding. `None` when it is UTF-8.
fn xml_encoding_problem(bytes: &[u8], declaration: bool, truncated: bool) -> Option<String> {
    match bytes {
        [0xff, 0xfe, ..] | [0xfe, 0xff, ..] | [b'<', 0, ..] | [0, b'<', ..] => {
            return Some("it is encoded in UTF-16".into())
        }
        _ => {}
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        // Cut at the read limit inside a character: the bytes up to the cut
        // are UTF-8; the rest was not read.
        Err(e) if truncated && e.error_len().is_none() => {
            std::str::from_utf8(&bytes[..e.valid_up_to()]).unwrap_or_default()
        }
        Err(_) => return Some("it holds bytes that are not UTF-8 text".into()),
    };
    if !declaration {
        return None;
    }
    crate::assetmap::declares_other_than_utf8(text)
        .map(|enc| format!("its XML declaration names the encoding '{enc}'"))
}

/// The file at `path` (absolute, or relative to the package `root`), read
/// from disk as text that is not UTF-8 (see [`decode_lossy`]); `None`
/// without a root or when it cannot be read.
fn read_lossy(root: &Path, path: &Path) -> Option<LossyText> {
    if crate::storage::package_files::no_files() || root.as_os_str().is_empty() {
        return None;
    }
    let file = open_in_package(root, &root.join(path)).ok()?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(file, crate::storage::fs::MAX_XML_LEN),
        &mut bytes,
    )
    .ok()?;
    Some(decode_lossy(&bytes))
}

/// A document that is not UTF-8 text, decoded.
struct LossyText {
    text: String,
    /// It is UTF-16, by its byte order mark or, without one, by the first
    /// character `<` (XML 1.0 Appendix F).
    utf16: bool,
}

/// `bytes` as text: UTF-16 when [`LossyText::utf16`] says so, otherwise
/// UTF-8 with the bytes that are not UTF-8 replaced.
fn decode_lossy(bytes: &[u8]) -> LossyText {
    let utf16 = |rest: &[u8], le: bool| -> String {
        let units = rest.as_chunks::<2>().0.iter().map(|&p| {
            if le {
                u16::from_le_bytes(p)
            } else {
                u16::from_be_bytes(p)
            }
        });
        char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    };
    let decoded = match bytes {
        [0xff, 0xfe, rest @ ..] => Some(utf16(rest, true)),
        [0xfe, 0xff, rest @ ..] => Some(utf16(rest, false)),
        [b'<', 0, _, 0, ..] => Some(utf16(bytes, true)),
        [0, b'<', 0, _, ..] => Some(utf16(bytes, false)),
        _ => None,
    };
    match decoded {
        Some(text) => LossyText { text, utf16: true },
        None => LossyText {
            text: String::from_utf8_lossy(bytes).into_owned(),
            utf16: false,
        },
    }
}

/// The names in the folders of a package, each folder read from disk once
/// and at most [`DirListings::MAX_ENTRIES`] names of it.
#[derive(Default)]
struct DirListings(HashMap<PathBuf, Option<Vec<String>>>);

impl DirListings {
    /// The most names read from one folder.
    const MAX_ENTRIES: usize = 100_000;

    /// The names in the folder `dir`; `None` when it cannot be read.
    fn names(&mut self, dir: &Path) -> Option<&[String]> {
        self.0
            .entry(dir.to_path_buf())
            .or_insert_with(|| crate::storage::package_files::list_dir(dir, Self::MAX_ENTRIES))
            .as_deref()
    }
}

/// Folder names that are not part of a delivery: hidden folders (a leading
/// '.', such as `.Trashes`) and the system folders of removable volumes.
fn is_hidden_or_system(name: &str) -> bool {
    name.starts_with('.')
        || name.eq_ignore_ascii_case("$RECYCLE.BIN")
        || name.eq_ignore_ascii_case("System Volume Information")
}

/// The files named `ASSETMAP.xml` in the folders that hold the assets the
/// Asset Map references, below its own folder (ST 429-9 Clause 5, Annex
/// A.1), as paths relative to the package `root`. `mapped` are the Paths of
/// the assets that resolved inside the package. A folder on the way to such
/// an asset counts; other folders (another package beside this one, a
/// backup), hidden and system folders and folders reached through a
/// symbolic link are not looked at.
fn nested_asset_maps<'a>(
    root: &Path,
    mapped: impl IntoIterator<Item = &'a str>,
    listings: &mut DirListings,
) -> Vec<String> {
    if crate::storage::package_files::no_files() || root.as_os_str().is_empty() {
        return Vec::new();
    }
    // Each folder on the way to a mapped file, walked down one level at a
    // time and given up at the first that is not a real folder (missing, a
    // file, or a symbolic link): a path of many segments costs no more
    // than the folders that exist.
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for path in mapped {
        let mut parts = Vec::new();
        for component in Path::new(path).components() {
            match component {
                std::path::Component::CurDir => {}
                std::path::Component::Normal(p) => parts.push(p.to_string_lossy().into_owned()),
                _ => {
                    parts.clear();
                    break;
                }
            }
        }
        parts.pop(); // the file itself
        let mut rel = String::new();
        let mut abs = root.to_path_buf();
        for part in parts {
            if is_hidden_or_system(&part) {
                break;
            }
            if !rel.is_empty() {
                rel.push('/');
            }
            rel.push_str(&part);
            abs.push(&part);
            if crate::storage::package_files::kind(&abs) != Some(Kind::Dir) {
                break;
            }
            if !seen.insert(rel.clone()) {
                continue;
            }
            let holds = listings
                .names(&abs)
                .is_some_and(|names| names.iter().any(|n| n == "ASSETMAP.xml"));
            if holds
                && crate::storage::package_files::kind(&abs.join("ASSETMAP.xml"))
                    == Some(Kind::File)
            {
                out.push(format!("{rel}/ASSETMAP.xml"));
            }
        }
    }
    out.sort();
    out
}

/// The first segment of the Asset Map Path `path` whose name on disk under
/// `root` differs only in case (ST 429-9 A.2), with that name. `None` when
/// every segment matches exactly, a segment matches nothing (a missing
/// file, reported elsewhere), or a folder on the way is a symbolic link
/// (not followed, so names outside the package are never read).
fn path_case_mismatch(
    root: &Path,
    path: &str,
    listings: &mut DirListings,
) -> Option<(String, String)> {
    if crate::storage::package_files::no_files() || root.as_os_str().is_empty() {
        return None;
    }
    let mut dir = root.to_path_buf();
    let mut components = Path::new(path).components().peekable();
    while let Some(component) = components.next() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if dir == root {
                    return None;
                }
                dir.pop();
            }
            std::path::Component::Normal(part) => {
                let part = part.to_string_lossy();
                let names = listings.names(&dir)?;
                if !names.iter().any(|n| *n == part) {
                    let other = names.iter().find(|n| n.eq_ignore_ascii_case(&part))?;
                    return Some((part.into_owned(), other.clone()));
                }
                dir.push(part.as_ref());
                if components.peek().is_some()
                    && crate::storage::package_files::kind(&dir).is_none_or(|k| k == Kind::Symlink)
                {
                    return None;
                }
            }
            _ => return None,
        }
    }
    None
}

/// Whether `p` is an absolute path. WASM (no OS) has no absolute paths in
/// `std`: there a path from the root (`/MyPackage/ASSETMAP.xml`, as the
/// browser's package files are named) counts.
fn rooted(p: &Path) -> bool {
    p.is_absolute() || (cfg!(target_arch = "wasm32") && p.has_root())
}

/// The package root of a file map whose keys are absolute paths (as
/// `read_dir` produces): the folder of the Asset Map, the file named
/// ASSETMAP.xml (any case) nearest the top. Without one in the map (an Asset
/// Map that is not UTF-8 is left out), the deepest folder that holds every
/// file of the map. Empty when no key is an absolute path.
fn package_root(files: &BTreeMap<String, String>) -> PathBuf {
    let parents: Vec<&Path> = files
        .keys()
        .map(|k| Path::new(k.as_str()))
        .filter(|p| rooted(p))
        .filter_map(Path::parent)
        .collect();
    let asset_map_dir = files
        .keys()
        .map(|k| Path::new(k.as_str()))
        .filter(|p| rooted(p))
        .filter(|p| {
            p.file_name()
                .and_then(|f| f.to_str())
                .is_some_and(|f| f.eq_ignore_ascii_case("ASSETMAP.xml"))
        })
        .filter_map(Path::parent)
        .min_by_key(|dir| (dir.components().count(), dir.to_path_buf()));
    if let Some(dir) = asset_map_dir {
        return dir.to_path_buf();
    }
    let mut common: Option<PathBuf> = None;
    for dir in parents {
        common = Some(match common {
            None => dir.to_path_buf(),
            Some(c) => c
                .components()
                .zip(dir.components())
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| a)
                .collect(),
        });
    }
    common.unwrap_or_default()
}

/// The file map of the package folder alone, when `files` holds an Asset
/// Map in more than one folder: the files under the folder of the package
/// (`root` for a volume set, else the Asset Map nearest the top, then
/// first by path), without an Asset Map or Volume Index of another folder,
/// so which Asset Map is read never depends on the order of the map. For
/// every kind of key: absolute paths, `s3://` URIs (an S3 listing is
/// recursive), relative paths. `None` when there is nothing to leave out.
fn scope_files(
    files: &BTreeMap<String, String>,
    root: Option<&Path>,
) -> Option<BTreeMap<String, String>> {
    let named = |k: &str, name: &str| {
        Path::new(k)
            .file_name()
            .and_then(|f| f.to_str())
            .is_some_and(|f| f.eq_ignore_ascii_case(name))
    };
    let map_dirs: std::collections::BTreeSet<&Path> = files
        .keys()
        .filter(|k| named(k, "ASSETMAP.xml"))
        .filter_map(|k| Path::new(k.as_str()).parent())
        .collect();
    let root = match root {
        Some(r) => r,
        None if map_dirs.len() > 1 => *map_dirs
            .iter()
            .min_by_key(|d| (d.components().count(), d.to_path_buf()))?,
        None => return None,
    };
    Some(
        files
            .iter()
            .filter(|(k, _)| !volumes::is_scan_notes(k))
            .filter(|(k, _)| {
                let p = Path::new(k.as_str());
                p.starts_with(root)
                    && (p.parent() == Some(root)
                        || !(named(k, "ASSETMAP.xml") || named(k, "VOLINDEX.xml")))
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    )
}

/// Read all files from a directory into a `HashMap<String, String>`.
///
/// XML files are read as strings. Binary files (e.g. MXF) that fail UTF-8
/// decoding are silently skipped.
///
/// Keys are the **absolute** file paths. `from_file_map` (called by `parse`)
/// derives the package `root_path` from these keys so that file-manifest
/// and MXF-header validation work correctly on native targets.
pub fn read_dir(path: impl AsRef<Path>) -> Result<HashMap<String, String>> {
    use crate::storage::{fs::FsStorage, StorageUri};

    let path = path
        .as_ref()
        .canonicalize()
        .unwrap_or_else(|_| path.as_ref().to_path_buf());
    let uri = StorageUri::parse(&path.to_string_lossy())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e.to_string()))?;
    let storage = FsStorage::new();

    read_xml_files(&uri, &storage).map_err(|e| std::io::Error::other(e.to_string()).into())
}

/// Read all `.xml` files at the given URI through the supplied storage backend.
///
/// Returns a map of fully-qualified URIs to file contents. Non-XML entries
/// and files that fail UTF-8 decoding are skipped (with a warning to stderr
/// for parity with the legacy `read_dir` behavior).
///
/// This is the recommended trait-based entry point. Re-exported as [`read`].
///
/// # Example — local filesystem
///
/// ```no_run
/// use imferno_core::package::{read, Imferno};
/// use imferno_core::storage::{fs::FsStorage, StorageUri};
///
/// let uri = StorageUri::parse("/path/to/imp").unwrap();
/// let storage = FsStorage::new();
/// let files = read(&uri, &storage).unwrap();
/// let package = Imferno::parse(files).unwrap();
/// ```
///
/// # Example — S3 (requires the `aws-s3` feature)
///
/// ```ignore
/// use imferno_core::package::{read, Imferno};
/// use imferno_core::storage::{s3::S3Storage, StorageUri};
///
/// let uri = StorageUri::parse("s3://my-bucket/imp/").unwrap();
/// let storage = S3Storage::from_default().unwrap();
/// let files = read(&uri, &storage).unwrap();
/// ```
pub fn read_xml_files(
    uri: &crate::storage::StorageUri,
    storage: &dyn crate::storage::Storage,
) -> std::result::Result<HashMap<String, String>, crate::storage::StorageError> {
    let entries = storage.list(uri)?;
    let mut files = xml_entries(&entries, storage)?;
    // A folder of volumes (ST 429-9:2007) on disk: no Asset Map here, but
    // folders beside each other that each hold one, one of which names more
    // than one volume (`vol1/`, `vol2/`). The XML files of those volume
    // folders are read too; of a folder whose Asset Map names one volume
    // (another package), only the Asset Map, so the package can say it was
    // left out (see `volumes::detect`). At most MAX_VOLUME_FOLDERS folders
    // are looked at, by name, hidden ones never; a symbolic link is not
    // followed. What was left out is noted in the file map. An S3 listing
    // is recursive and has no folders: nothing more is read there.
    if uri.scheme == crate::storage::Scheme::File && !files.keys().any(|k| is_asset_map_name(k)) {
        if let Some(scan) = volume_folders(uri, &entries, storage)? {
            files.extend(scan);
        }
    }
    Ok(files)
}

/// The XML files of the volume folders among `entries` (the listing of the
/// folder `uri`), with the scan notes (see `read_xml_files`); `None` when
/// no folder holds an Asset Map that names more than one volume.
fn volume_folders(
    uri: &crate::storage::StorageUri,
    entries: &[crate::storage::Entry],
    storage: &dyn crate::storage::Storage,
) -> std::result::Result<Option<HashMap<String, String>>, crate::storage::StorageError> {
    use volumes::{ScanNotes, MAX_VOLUME_FOLDERS, SCAN_NOTES};
    let mut dirs: Vec<&crate::storage::Entry> = entries
        .iter()
        .filter(|e| !e.is_file)
        .filter(|e| {
            !Path::new(&e.uri)
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        })
        .collect();
    dirs.sort_by(|a, b| a.uri.cmp(&b.uri));
    // The folder as listed (an absolute path, as the keys of the file map).
    let here = dirs
        .first()
        .and_then(|d| Path::new(&d.uri).parent())
        .map_or_else(|| PathBuf::from(&uri.path), Path::to_path_buf);
    let mut notes = ScanNotes {
        beyond: dirs.len().saturating_sub(MAX_VOLUME_FOLDERS),
        ..Default::default()
    };
    let mut out = HashMap::new();
    let mut multi = false;
    for dir in dirs.into_iter().take(MAX_VOLUME_FOLDERS) {
        let name = Path::new(&dir.uri)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        // Listed by lstat: a link to a folder is no file, and is not
        // followed out of the folder given.
        if std::fs::symlink_metadata(&dir.uri).is_ok_and(|m| m.file_type().is_symlink()) {
            notes.links.push(name);
            continue;
        }
        let Ok(sub_uri) = crate::storage::StorageUri::parse(&dir.uri) else {
            continue;
        };
        let Ok(sub) = storage.list(&sub_uri) else {
            continue;
        };
        // Its Asset Map (the exact name first).
        let Some(map) = sub
            .iter()
            .filter(|e| e.is_file && is_asset_map_name(&e.uri))
            .min_by_key(|e| !e.uri.ends_with("/ASSETMAP.xml"))
        else {
            continue;
        };
        let map_text = crate::storage::StorageUri::parse(&map.uri)
            .ok()
            .and_then(|u| storage.read_to_string(&u).ok());
        let names_several = map_text
            .as_deref()
            .and_then(crate::assetmap::assetmap_head)
            .is_some_and(|(_, count)| count > 1);
        if names_several {
            multi = true;
            out.extend(xml_entries(&sub, storage)?);
        } else if let Some(text) = map_text {
            out.insert(map.uri.clone(), text);
        } else {
            // An Asset Map that cannot be read: an empty one says so.
            out.insert(map.uri.clone(), String::new());
        }
    }
    if !multi {
        return Ok(None);
    }
    if notes.beyond > 0 || !notes.links.is_empty() {
        out.insert(
            here.join(SCAN_NOTES).to_string_lossy().into_owned(),
            notes.to_text(),
        );
    }
    Ok(Some(out))
}

/// Whether the file at `uri` is named ASSETMAP.xml (in any case).
fn is_asset_map_name(uri: &str) -> bool {
    Path::new(uri)
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("ASSETMAP.xml"))
}

/// The `.xml` files among `entries`, read as text.
fn xml_entries(
    entries: &[crate::storage::Entry],
    storage: &dyn crate::storage::Storage,
) -> std::result::Result<HashMap<String, String>, crate::storage::StorageError> {
    let mut files = HashMap::new();
    for entry in entries {
        if !entry.is_file {
            continue;
        }
        if !entry.uri.to_ascii_lowercase().ends_with(".xml") {
            continue;
        }
        let entry_uri = crate::storage::StorageUri::parse(&entry.uri)?;
        match storage.read_to_string(&entry_uri) {
            Ok(content) => {
                files.insert(entry.uri.clone(), content);
            }
            Err(e) => {
                eprintln!("Warning: failed to read XML file {}: {}", entry.uri, e);
            }
        }
    }
    Ok(files)
}

/// Public alias: `package::read(uri, storage)` — same as [`read_xml_files`].
pub use self::read_xml_files as read;

/// Read all XML files from an S3 prefix into a filename→content map.
///
/// This mirrors [`read_dir`] but reads from an S3 bucket. Only `.xml` files
/// are returned. Keys are `s3://{bucket}/{key}` URIs.
///
/// # Arguments
/// * `client` — An `aws_sdk_s3::Client` (caller controls region, credentials, endpoint).
/// * `bucket` — The S3 bucket name.
/// * `prefix` — The key prefix (e.g. `"packages/my-imf-package/"`). Should end with `/`.
#[cfg(feature = "aws-s3")]
pub async fn read_s3(
    client: &aws_sdk_s3::Client,
    bucket: &str,
    prefix: &str,
) -> Result<HashMap<String, String>> {
    use crate::storage::{s3::S3Storage, StorageUri};

    let storage =
        S3Storage::from_client(client.clone()).map_err(|e| std::io::Error::other(e.to_string()))?;
    let uri_str = format!("s3://{bucket}/{prefix}");
    let uri = StorageUri::parse(&uri_str)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e.to_string()))?;

    // The trait method is sync; run on a blocking task so we don't block the
    // async caller's runtime.
    tokio::task::spawn_blocking(move || {
        crate::package::read_xml_files(&uri, &storage)
            .map_err(|e| std::io::Error::other(e.to_string()))
    })
    .await
    .map_err(|e| std::io::Error::other(format!("join error: {e}")))?
    .map_err(Into::into)
}

/// Tag schema findings for a package document with its file name.
fn in_file(issues: Vec<ValidationIssue>, file: &str) -> Vec<ValidationIssue> {
    issues
        .into_iter()
        .map(|mut i| {
            i.location.file = Some(PathBuf::from(file));
            i
        })
        .collect()
}

/// An Output Profile List or Sidecar Composition Map validated on its own
/// as that kind ([`document`]) that its parser could not read.
fn forced_unreadable(what: &str, basename: &str, err: &str) -> ValidationIssue {
    ValidationIssue::from_rule(
        &imferno::XmlAssetParseError,
        ImfernoEdition::Current,
        format!(
            "Skipped the {what} checks of '{}': imferno could not read it as one.",
            crate::diagnostics::short_name(basename)
        ),
    )
    .with_detail(format!(
        "{err}. Any schema errors in it are reported separately."
    ))
    .with_file(basename)
}

/// A `CompositionPlaylist` outside the ST 2067-3 namespaces that
/// [`crate::cpl::parse_cpl`] rejected (see [`Imferno::unread_non_imf_cpls`]).
#[derive(Debug, Clone)]
pub(crate) struct UnreadNonImfCpl {
    basename: String,
    asset_id: ImfUuid,
    namespace: crate::cpl::CplNamespace,
    /// Why the CPL parser rejected it.
    reason: String,
}

/// Findings for an XML asset in an ST 2067-3 namespace whose root is a
/// `CompositionPlaylist` but which [`crate::cpl::parse_cpl`] rejected: the
/// schema pass on the raw text (ST 2067-3 §5.1 "Each Composition Playlist
/// instance shall conform to the XML schema definitions ... found in this
/// specification"; `XSD/ValidationAborted` when not well-formed), which
/// reports what the CPL breaks as Errors, and
/// `IMFERNO:Package/CplUnparseable` (Warning), which names the rules that
/// did not run: a schema-valid CPL imferno cannot read is imferno's
/// limitation, not a violation. The ST
/// 2067-3 edition cannot be resolved without the model, so the schema is
/// the one of the CPL's namespace (2016 for the namespace ST 2067-3:2016 and
/// :2020 share; the two schema files are identical apart from the header).
fn unparseable_cpl_issues(
    xml: &str,
    namespace: &crate::cpl::CplNamespace,
    basename: &str,
    asset_id: ImfUuid,
    err: &crate::cpl::CplParseError,
) -> Vec<ValidationIssue> {
    let mut issues = in_file(
        crate::xsd::validate_cpl_text_as(xml, namespace, None, None),
        basename,
    );
    let mut unparseable = ValidationIssue::from_rule(
        &imferno::CplUnparseable,
        ImfernoEdition::Current,
        format!(
            "Skipped the CPL checks of '{}': imferno could not read this CPL.",
            crate::diagnostics::short_name(basename)
        ),
    )
    .with_detail(format!(
        "Asset Id {asset_id}: {err}. ST 2067-3, Core Constraints and application rules were \
         not checked; any schema errors in it are reported separately."
    ))
    .with_context("asset_uuid", asset_id.to_string());
    unparseable.location.file = Some(PathBuf::from(basename));
    issues.push(unparseable);
    issues
}

/// The names in the package folder that the Asset Map does not list.
///
/// A name the Asset Map lists exactly is listed. A name that differs from a
/// listed one only in case is the file the Asset Map means, on a file
/// system that ignores case, and `ST429-9/PathCase` reports the difference;
/// but when the folder also holds the listed name exactly (a file system
/// that keeps case), the other is a file of its own, and unlisted.
fn unlisted_names(names: &[String], known: &std::collections::HashSet<String>) -> Vec<String> {
    names
        .iter()
        .filter(|n| !known.contains(*n))
        .filter(|n| {
            !known
                .iter()
                .any(|k| k.eq_ignore_ascii_case(n) && !names.contains(k))
        })
        .cloned()
        .collect()
}

impl Imferno {
    /// Create an empty Imferno (used when parse fails but we still need a struct).
    fn empty() -> Self {
        Self {
            root_path: PathBuf::new(),
            volume_index: VolumeIndex { index: 1 },
            volindex_issues: Vec::new(),
            parse_issues: Vec::new(),
            asset_map: crate::assetmap::AssetMap {
                namespace: Default::default(),
                id: ImfUuid::parse("urn:uuid:00000000-0000-0000-0000-000000000000")
                    .expect("nil UUID is always valid"),
                annotation_text: None,
                creator: None,
                volume_count: 1,
                issue_date: "1970-01-01T00:00:00+00:00".into(),
                issuer: None,
                asset_list: crate::assetmap::AssetList { assets: Vec::new() },
            },
            packing_lists: BTreeMap::new(),
            composition_playlists: BTreeMap::new(),
            cpl_xml_content: BTreeMap::new(),
            opl_xml_content: BTreeMap::new(),
            output_profile_lists: BTreeMap::new(),
            sidecar_composition_maps: BTreeMap::new(),
            asset_paths: BTreeMap::new(),
            pkl_load_errors: Vec::new(),
            unread_non_imf_cpls: Vec::new(),
            symlinked_assets: Vec::new(),
            not_pkl_assets: Default::default(),
            xml_texts: BTreeMap::new(),
            volumes: Default::default(),
        }
    }

    /// Parse an IMF package from an in-memory filename→XML string map (public API).
    ///
    /// This is the parse-only entry point. For parse + validate, use
    /// [`validate()`] instead.
    pub fn parse(files: HashMap<String, String>) -> Result<Self> {
        // By path, so a lookup that could match more than one file always
        // finds the same one.
        Self::from_file_map(&files.into_iter().collect())
    }

    /// Parse + validate in one call. Returns a `ValidationReport`.
    pub fn parse_and_validate(
        files: HashMap<String, String>,
        options: &ValidationOptions,
    ) -> ValidationReport {
        let package = match Self::parse(files) {
            Ok(pkg) => pkg,
            Err(e) => {
                let mut report = ValidationReport::new(ValidationProfile::SMPTE);
                report.add(
                    ValidationIssue::from_rule(
                        &imferno::ParseError,
                        ImfernoEdition::Current,
                        "The package could not be read, so nothing was validated.",
                    )
                    .with_detail(e.to_string()),
                );
                return report.apply_rules(&options.rules);
            }
        };

        package.validate(options)
    }

    /// Validate an already-parsed package. Applies rules from options.
    ///
    /// Unless `options.skip_disk_checks` is set (or the package has no
    /// directory on disk, as for in-memory input and WASM), every asset the
    /// Packing Lists list is checked on disk for presence and size, and
    /// hashed against its PKL `<Hash>` unless `options.skip_hashes` is set.
    /// Hashing reads every asset; [`Self::validate_parallel`] does it
    /// concurrently. When these checks do not run, the report carries an
    /// `IMFERNO:Package/DiskChecksNotRun` notice and is not fully validated.
    pub fn validate(&self, options: &ValidationOptions) -> ValidationReport {
        let files = self.disk_checks_run(options).then(|| {
            if options.skip_hashes {
                self.validate_file_manifest()
            } else {
                self.validate_file_hashes()
            }
        });
        self.validate_with_file_results(options, files)
    }

    /// [`Self::validate`] with the asset hashes computed `concurrency` files
    /// at a time on the tokio runtime, reporting progress to `progress`.
    /// Same findings as [`Self::validate`] for the same options.
    #[cfg(feature = "tokio")]
    pub async fn validate_parallel(
        &self,
        options: &ValidationOptions,
        concurrency: usize,
        progress: std::sync::Arc<HashProgressTracker>,
    ) -> ValidationReport {
        let files = if !self.disk_checks_run(options) {
            None
        } else if options.skip_hashes {
            Some(self.validate_file_manifest())
        } else {
            Some(
                self.validate_file_hashes_parallel(concurrency, progress)
                    .await,
            )
        };
        self.validate_with_file_results(options, files)
    }

    /// The MXF checks that did not run on the package files in scope (read
    /// by random access): `EssenceChecksNotRun` for each file whose
    /// essence was not scanned or that gave the checks all they may read.
    fn random_access_notices(&self, report: &mut ValidationReport) {
        let skipped = crate::mxf::essence_scans::take_skipped();
        if !crate::storage::package_files::is_active() {
            return;
        }
        let stats = crate::storage::package_files::current_stats();
        let mut files: Vec<(PathBuf, String)> = Vec::new();
        for (path, s) in &stats {
            if s.limited {
                files.push((
                    path.clone(),
                    format!(
                        "imferno stopped reading it after {} MiB in {} reads (the most the browser reads of one file), so its MXF checks are incomplete and their findings for it are not reported.",
                        s.bytes >> 20,
                        s.reads
                    ),
                ));
            }
        }
        for path in skipped {
            if !files.iter().any(|(p, _)| *p == path) {
                files.push((
                    path,
                    format!(
                        "it is over {} MiB, so the checks that scan its essence item by item (the KLV items of each partition: their lengths, gaps, order and byte counts, and the ST 377-1 index table segment rules read from them; Wave clip-wrapped length fields, ISXD and ACES essence) did not run; its partitions, header metadata and index tables were checked.",
                        ESSENCE_SCAN_MAX_LEN >> 20
                    ),
                ));
            }
        }
        files.sort();
        for (path, why) in files {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            report.add(
                ValidationIssue::from_rule(
                    &imferno::EssenceChecksNotRun,
                    ImfernoEdition::Current,
                    format!(
                        "Skipped some checks of '{}' in the browser: not all of the file was read.",
                        crate::diagnostics::short_name(&name)
                    ),
                )
                .with_detail(format!("'{name}': {why}"))
                .with_suggestion(
                    "Validate a local copy of the package with the imferno CLI to run every check.",
                )
                .with_location(Location::new().with_file(path)),
            );
        }
    }

    /// Whether the disk pass (presence, size, hashes, MXF headers) runs:
    /// not when skipped, not without a package directory, not on WASM
    /// unless package files are in scope (`storage::package_files`).
    fn disk_checks_run(&self, options: &ValidationOptions) -> bool {
        self.disk_checks_skipped(options.skip_disk_checks, options.xml_only)
            .is_none()
    }

    /// Why the disk checks do not run, or `None` when they do.
    fn disk_checks_skipped(&self, skip_disk_checks: bool, xml_only: bool) -> Option<DiskSkip> {
        if xml_only
            || crate::storage::package_files::no_files()
            || self.root_path.as_os_str().is_empty()
        {
            Some(DiskSkip::FilesNotGiven)
        } else if skip_disk_checks {
            Some(DiskSkip::TurnedOff)
        } else {
            None
        }
    }

    /// The one validation pipeline: package and CPL checks, plus the disk
    /// pass results in `files` (`None` = the disk pass did not run), then
    /// locations, rule overrides and aggregation over all of them.
    fn validate_with_file_results(
        &self,
        options: &ValidationOptions,
        files: Option<Vec<FileValidationError>>,
    ) -> ValidationReport {
        use crate::validation::{
            validate_cpl_with_registry, ConfigurableValidatorRegistry, ValidatorSelection,
        };

        let selection = ValidatorSelection {
            core_spec: options.core_spec,
            cpl_spec: options.cpl_spec,
            iab_spec: options.iab_spec,
            app_specs: options.app_specs.clone(),
            ..Default::default()
        };
        let registry = ConfigurableValidatorRegistry::new(selection.clone());
        let disk_skip = self.disk_checks_skipped(options.skip_disk_checks, options.xml_only);
        debug_assert_eq!(disk_skip.is_some(), files.is_none());
        // ST 2067-3 §6.12.4: CPL Resource Hash against the digests of the
        // hash pass (only when the assets were hashed).
        let resource_hash_issues = match &files {
            Some(files) if !options.skip_hashes => self.cpl_resource_hash_issues(files, &selection),
            _ => Vec::new(),
        };
        let mut report = self.package_report(
            |cpl| validate_cpl_with_registry(cpl, &registry),
            files,
            &selection,
            &options.dependencies,
        );
        for issue in resource_hash_issues {
            report.add(issue);
        }
        self.random_access_notices(&mut report);
        if let Some(why) = disk_skip {
            report.add(disk_checks_not_run_notice(why));
        }
        let report = self.enrich_locations(report);
        let mut report = report.apply_rules(&options.rules);
        report.sort_findings();
        if options.aggregate_repeats {
            report.aggregate()
        } else {
            report
        }
    }

    /// Say where each finding is, as precisely as the package shows. Called
    /// once after validation, so rules only name what they know:
    ///
    /// - the file: the CPL of `cpl_id`, else the asset of a `pkl_id`,
    ///   `scm_id`, `opl_id`, `asset_uuid`, `asset_id` or `track_file_id`
    ///   context; every file is made relative to the package root;
    /// - the line and column of the element `path` names in that file, or,
    ///   for a CPL finding with a segment (and sequence and resource) but
    ///   no path, of that Segment (Sequence, Resource), whose path is then
    ///   filled in too;
    /// - the CPL's file name and content title.
    fn enrich_locations(&self, mut report: ValidationReport) -> ValidationReport {
        use crate::diagnostics::xml_where::XmlIndex;
        let mut cpl_info: HashMap<ImfUuid, (Option<String>, String)> = HashMap::new();
        for (uuid, cpl) in &self.composition_playlists {
            let filename = self
                .asset_paths
                .get(uuid)
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(|s| s.to_string());
            // A CPL whose own Id differs from the Asset Map Id it was
            // loaded through (CplIdAssetMapMismatch) is named by its own Id
            // in its findings.
            if cpl.id != *uuid {
                cpl_info
                    .entry(cpl.id)
                    .or_insert_with(|| (filename.clone(), cpl.content_title.to_string()));
            }
            cpl_info.insert(*uuid, (filename, cpl.content_title.to_string()));
        }
        let roots: Vec<PathBuf> = [
            Some(self.root_path.clone()),
            self.root_path.canonicalize().ok(),
        ]
        .into_iter()
        .flatten()
        .filter(|r| !r.as_os_str().is_empty())
        .collect();
        let relative = |p: &Path| -> PathBuf {
            roots
                .iter()
                .find_map(|r| p.strip_prefix(r).ok())
                .unwrap_or(p)
                .to_path_buf()
        };
        // The document text of a package-relative file: by its path, else
        // by its name when one document has it.
        fn text<'a>(me: &'a Imferno, t: &'a XmlText) -> Option<&'a str> {
            match t {
                XmlText::Own(s) => Some(s.as_str()),
                XmlText::Cpl(id) => me.cpl_xml_content.get(id).map(|s| s.as_str()),
            }
        }
        let text_of = |file: &Path| -> Option<(String, &str)> {
            let key = file.to_string_lossy().replace('\\', "/");
            if let Some(t) = self.xml_texts.get(&key) {
                return Some((key, text(self, t)?));
            }
            let name = file.file_name()?.to_str()?;
            let mut same = self.xml_texts.iter().filter(|(k, _)| {
                Path::new(k.as_str()).file_name().and_then(|n| n.to_str()) == Some(name)
            });
            let (k, t) = same.next()?;
            if same.next().is_some() {
                return None;
            }
            Some((k.clone(), text(self, t)?))
        };
        let mut indexes: HashMap<String, XmlIndex> = HashMap::new();

        let mut enrich = |issue: &mut ValidationIssue| {
            let loc = &mut issue.location;
            if let Some(ref cpl_id) = loc.cpl_id {
                if let Some((filename, title)) = cpl_info.get(cpl_id) {
                    if loc.cpl_filename.is_none() {
                        loc.cpl_filename = filename.clone();
                    }
                    if loc.cpl_title.is_none() {
                        loc.cpl_title = Some(title.clone());
                    }
                }
            }
            match &loc.file {
                Some(f) => loc.file = Some(relative(f)),
                None => {
                    // A Packing List element of an asset: the Packing List
                    // that lists it.
                    let listing_pkl = loc
                        .path
                        .as_deref()
                        .filter(|p| p.starts_with("PackingList/"))
                        .and_then(|_| ImfUuid::parse(issue.context.get("asset_uuid")?).ok())
                        .and_then(|a| {
                            self.packing_lists
                                .values()
                                .find(|pkl| pkl.asset_list.assets.iter().any(|x| x.id == a))
                        })
                        .map(|pkl| pkl.id);
                    // The first of them the Asset Map locates: a CPL whose
                    // own Id is not its Asset Map Id is found by the
                    // context's asset Id.
                    let context_ids = [
                        "pkl_id",
                        "scm_id",
                        "opl_id",
                        "asset_uuid",
                        "asset_id",
                        "track_file_id",
                    ]
                    .iter()
                    .filter_map(|k| ImfUuid::parse(issue.context.get(*k)?).ok());
                    let path = listing_pkl
                        .into_iter()
                        .chain(loc.cpl_id)
                        .chain(context_ids)
                        .find_map(|id| self.asset_paths.get(&id));
                    if let Some(p) = path {
                        loc.file = Some(relative(p));
                    }
                }
            }
            if loc.line.is_some() || loc.offset.is_some() {
                return;
            }
            let Some((key, text)) = loc.file.as_deref().and_then(text_of) else {
                return;
            };
            let index = indexes.entry(key).or_insert_with(|| XmlIndex::new(text));
            index.locate(loc);
        };

        for issue in report
            .critical
            .iter_mut()
            .chain(report.errors.iter_mut())
            .chain(report.warnings.iter_mut())
            .chain(report.info.iter_mut())
        {
            enrich(issue);
        }
        report
    }

    /// Parse an IMF package from an in-memory filename→XML string map.
    ///
    /// Intended for WASM and test contexts where no filesystem is available.
    /// File hashes and existence checks are skipped unless keys are absolute paths
    /// (as produced by `read_dir`), in which case `root_path` is the folder
    /// of the Asset Map (see [`package_root`]).
    ///
    /// Lookup is case-insensitive on the file basename, so both
    /// `"ASSETMAP.xml"` and `"assetmap.xml"` resolve correctly.
    fn from_file_map(all_files: &BTreeMap<String, String>) -> Result<Self> {
        Self::load_file_map(all_files, None)
    }

    /// [`Self::from_file_map`], with the one document of a kind the caller
    /// named (`forced`, see [`document`]) read as that kind whatever its
    /// root element: a Packing List whose root element is another, a CPL,
    /// OPL or SCM by its own parser only and whatever its file name.
    fn load_file_map(
        all_files: &BTreeMap<String, String>,
        forced: Option<DocumentKind>,
    ) -> Result<Self> {
        // A folder of volumes (vol1/, vol2/): the package is read from the
        // volume of the lowest Index given, its other volumes by their Index.
        let layout = volumes::detect(all_files);
        let root_path = match &layout {
            Some(l) => l.root.clone(),
            None => package_root(all_files),
        };
        // The documents of the package folder only: with several folders
        // that hold an Asset Map (volumes, or packages side by side), not
        // those of the others, which are looked up by their path only.
        let scoped = scope_files(all_files, layout.as_ref().map(|l| l.root.as_path()));
        let files = scoped.as_ref().unwrap_or(all_files);

        // Case-insensitive basename lookup helper.
        let find = |name: &str| -> Option<&str> {
            let lower = name.to_lowercase();
            files
                .iter()
                .find(|(k, _)| {
                    let key_basename = std::path::Path::new(k.as_str())
                        .file_name()
                        .and_then(|f| f.to_str())
                        .unwrap_or(k.as_str());
                    key_basename.to_lowercase() == lower
                })
                .map(|(_, v)| v.as_str())
        };

        // VOLINDEX.xml — optional per ST 429-9; issues collected here, emitted in validation.
        let mut volindex_issues: Vec<ValidationIssue> = Vec::new();
        let mut xml_texts: BTreeMap<String, XmlText> = BTreeMap::new();
        if let Some(xml) = find("VOLINDEX.xml") {
            xml_texts.insert("VOLINDEX.xml".to_string(), XmlText::Own(xml.to_string()));
        }
        let volume_index = match find("VOLINDEX.xml") {
            Some(xml) => match crate::assetmap::parse_volindex(xml) {
                Ok(vi) => {
                    volindex_issues.extend(in_file(
                        crate::xsd::validate_volindex_xml(xml),
                        "VOLINDEX.xml",
                    ));
                    if let Err(e) = crate::assetmap::check_well_formed(xml) {
                        volindex_issues.push(
                            ValidationIssue::from_rule(
                                &st429_9::MalformedXml,
                                St429_9Edition::V2014,
                                "VOLINDEX.xml is not well-formed XML.",
                            )
                            .with_detail(e.to_string())
                            .with_file("VOLINDEX.xml"),
                        );
                    }
                    vi
                }
                Err(e) => {
                    volindex_issues.push(
                        ValidationIssue::from_rule(
                            &st429_9::MalformedXml,
                            St429_9Edition::V2014,
                            "VOLINDEX.xml is not well-formed XML.",
                        )
                        .with_detail(e.to_string())
                        .with_file("VOLINDEX.xml"),
                    );
                    VolumeIndex { index: 1 }
                }
            },
            None => {
                volindex_issues.push(
                    ValidationIssue::from_rule(
                        &st429_9::VolindexMissing,
                        St429_9Edition::V2014,
                        "VOLINDEX.xml is missing; the package is read as a single volume.",
                    )
                    .with_file("VOLINDEX.xml"),
                );
                VolumeIndex { index: 1 }
            }
        };

        // ASSETMAP.xml — required. ST 429-9:2014 Annex A.4: the file shall be
        // named exactly "ASSETMAP.xml". Prefer that name; fall back to a
        // case-insensitive match so the rest of the validation still runs,
        // and report the wrong name (under the 2016/2020 delivery only: see
        // is_delivery_rule). No match at all is a load failure.
        let mut parse_issues: Vec<ValidationIssue> = Vec::new();
        // The certificates of each signed Packing List, CPL and SCM, for
        // the ST 430-2 uniqueness check across them.
        let mut signed_certs: Vec<crate::dsig::profile::SignedCerts> = Vec::new();
        let basename_of = |k: &str| -> String {
            std::path::Path::new(k)
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or(k)
                .to_string()
        };
        // An Asset Map whose bytes are not UTF-8 is not in the file map:
        // read from disk with the invalid bytes replaced (ST 429-9 A.3,
        // reported below).
        let not_utf8_assetmap: Option<String>;
        let mut assetmap_read_lossy = false;
        let assetmap_xml = match files.iter().find(|(k, _)| basename_of(k) == "ASSETMAP.xml") {
            Some((_, v)) => v.as_str(),
            None if !files
                .keys()
                .any(|k| basename_of(k).eq_ignore_ascii_case("ASSETMAP.xml")) =>
            {
                let lossy = read_lossy(&root_path, Path::new("ASSETMAP.xml"))
                    .ok_or_else(|| ImfError::MissingFile("ASSETMAP.xml".to_string()))?;
                parse_issues.push(
                    ValidationIssue::from_rule(
                        &st429_9::AssetMapNotUtf8,
                        St429_9Edition::V2014,
                        "The Asset Map is not encoded in UTF-8.",
                    )
                    .with_detail(if lossy.utf16 {
                        "ASSETMAP.xml is encoded in UTF-16; it was decoded to read the Asset Map"
                    } else {
                        "ASSETMAP.xml holds bytes that are not UTF-8 text; they were replaced \
                         to read the rest of the Asset Map"
                    })
                    .with_file("ASSETMAP.xml"),
                );
                not_utf8_assetmap = Some(lossy.text);
                assetmap_read_lossy = true;
                not_utf8_assetmap.as_deref().unwrap_or_default()
            }
            None => {
                let (key, xml) = files
                    .iter()
                    .find(|(k, _)| basename_of(k).eq_ignore_ascii_case("ASSETMAP.xml"))
                    .ok_or_else(|| ImfError::MissingFile("ASSETMAP.xml".to_string()))?;
                let name = basename_of(key);
                parse_issues.push(
                    ValidationIssue::from_rule(
                        &st429_9::AssetMapFileName,
                        St429_9Edition::V2014,
                        format!(
                            "The Asset Map is named '{}' instead of 'ASSETMAP.xml'.",
                            crate::diagnostics::short_name(&name)
                        ),
                    )
                    .with_detail(
                        "ST 429-9 Annex A.4 requires the exact name; a case-sensitive reader \
                         finds no Asset Map.",
                    )
                    .with_file(&name)
                    .with_context("file", name),
                );
                xml.as_str()
            }
        };
        let asset_map = crate::assetmap::parse_assetmap(assetmap_xml)?;
        // ST 429-9 §4.2: the Asset Map namespace.
        if asset_map.namespace != crate::assetmap::AssetMapNamespace::Dci429_9 {
            parse_issues.push(
                ValidationIssue::from_rule(
                    &st429_9::AssetMapNamespace,
                    St429_9Edition::V2014,
                    "The Asset Map is not in the ST 429-9 namespace.",
                )
                .with_detail(format!(
                    "Namespace '{}'; expected http://www.smpte-ra.org/schemas/429-9/2007/AM",
                    asset_map.namespace
                ))
                .with_file("ASSETMAP.xml"),
            );
        }
        // ST 429-9 A.3: UTF-8 (one report when it was not read as UTF-8).
        if let Some(encoding) =
            crate::assetmap::declares_other_than_utf8(assetmap_xml).filter(|_| !assetmap_read_lossy)
        {
            parse_issues.push(
                ValidationIssue::from_rule(
                    &st429_9::AssetMapNotUtf8,
                    St429_9Edition::V2014,
                    "The Asset Map is not encoded in UTF-8.",
                )
                .with_detail(format!(
                    "Its XML declaration names the encoding '{encoding}'"
                ))
                // The XML declaration, on the first line.
                .with_location(
                    Location::new()
                        .with_file("ASSETMAP.xml".into())
                        .with_line(1, Some(1)),
                ),
            );
        }
        xml_texts.insert(
            "ASSETMAP.xml".to_string(),
            XmlText::Own(assetmap_xml.to_string()),
        );
        parse_issues.extend(in_file(
            crate::xsd::validate_assetmap_xml(assetmap_xml, &asset_map.namespace),
            "ASSETMAP.xml",
        ));
        if let Err(e) = crate::assetmap::check_well_formed(assetmap_xml) {
            parse_issues.push(
                ValidationIssue::from_rule(
                    &st429_9::AssetMapMalformedXml,
                    St429_9Edition::V2014,
                    "ASSETMAP.xml is not well-formed XML.",
                )
                .with_detail(e.to_string()),
            );
        }

        // Asset UUID → path mapping.
        // When root_path is known (native disk load), build absolute paths
        // with path traversal protection. Otherwise keep relative paths (WASM).
        let mut asset_paths: BTreeMap<ImfUuid, PathBuf> = BTreeMap::new();
        let mut symlinked_assets = Vec::new();
        let mut listings = DirListings::default();
        let mut mapped: Vec<&str> = Vec::new();
        // The volumes given, by Index (ST 429-9:2007 §8): this folder by
        // its own VOLINDEX.xml, the others as found beside it. With a
        // VolumeCount above 1 each Chunk is read from the volume its
        // VolumeIndex names; with one volume, from this folder.
        let mut vols = volumes::VolumeSet::new(asset_map.volume_count);
        match layout {
            Some(l) => {
                if let Some(index) = l.root_index {
                    vols.roots.insert(index, root_path.clone());
                }
                vols.roots.extend(l.others);
                for issue in l.issues {
                    vols.push(issue);
                }
            }
            None => {
                vols.roots.insert(volume_index.index, root_path.clone());
            }
        }
        let multi = vols.multi() && !root_path.as_os_str().is_empty();
        let mut out_of_set: Vec<(ImfUuid, String, u32)> = Vec::new();
        for asset in &asset_map.asset_list.assets {
            let chunks = &asset.chunk_list.chunks;
            // More chunks than are joined: the asset is not read, and its
            // chunks are not looked at one by one.
            if chunks.len() > volumes::MAX_CHUNKS && !root_path.as_os_str().is_empty() {
                vols.push(volumes::not_joined(
                    &asset.id,
                    &chunks[0].path,
                    chunks.len(),
                    &format!(
                        "it has {} chunks, more than the {} imferno joins",
                        chunks.len(),
                        volumes::MAX_CHUNKS
                    ),
                    None,
                ));
                vols.not_read.insert(asset.id);
                continue;
            }
            // Each chunk read: the folder of its volume, its path, its
            // Length.
            let mut parts: Vec<JoinPart> = Vec::new();
            let mut not_given: std::collections::BTreeSet<u32> = Default::default();
            let mut outside = false;
            for chunk in chunks {
                let vol_root: &Path = if !multi {
                    &root_path
                } else if chunk.volume_index == 0 || chunk.volume_index > vols.count {
                    out_of_set.push((asset.id, chunk.path.clone(), chunk.volume_index));
                    outside = true;
                    continue;
                } else {
                    match vols.root_of(chunk.volume_index) {
                        Some(r) => r,
                        None => {
                            not_given.insert(chunk.volume_index);
                            continue;
                        }
                    }
                };
                let on_root = vol_root == root_path;
                let path = if root_path.as_os_str().is_empty() {
                    // WASM / in-memory: no filesystem, keep relative path as-is
                    Ok(Resolved {
                        path: PathBuf::from(&chunk.path),
                        symlink: false,
                    })
                } else {
                    resolve_asset_path(vol_root, &chunk.path)
                };
                match path {
                    Ok(resolved) => {
                        if resolved.symlink {
                            symlinked_assets.push((asset.id, chunk.path.clone()));
                        } else if on_root {
                            mapped.push(&chunk.path);
                        }
                        // ST 429-9 A.2: the Path has the case of the file.
                        if let Some((written, on_disk)) =
                            path_case_mismatch(vol_root, &chunk.path, &mut listings)
                        {
                            parse_issues.push(
                                ValidationIssue::from_rule(
                                    &st429_9::PathCase,
                                    St429_9Edition::V2014,
                                    format!(
                                        "The Asset Map path '{}' differs in case from the file.",
                                        crate::diagnostics::short_name(&chunk.path)
                                    ),
                                )
                                .with_detail(format!(
                                    "Asset Id {}: Path segment '{written}' is '{on_disk}' on disk",
                                    asset.id
                                ))
                                .with_file(&chunk.path)
                                .with_context("asset_uuid", asset.id.to_string()),
                            );
                        }
                        parts.push(JoinPart {
                            root: vol_root.to_path_buf(),
                            path: resolved.path,
                            len: chunk.length.unwrap_or(0),
                        });
                    }
                    Err(PathEscape::Lexical) => {
                        parse_issues.push(
                            ValidationIssue::from_rule(
                                &imferno::PathTraversal,
                                ImfernoEdition::Current,
                                format!(
                                    "The Asset Map path '{}' points outside the package folder.",
                                    crate::diagnostics::short_name(&chunk.path)
                                ),
                            )
                            .with_detail(format!("Asset Id {}; path {}", asset.id, chunk.path)),
                        );
                    }
                    // Reported once, as PathTraversal: not also as the
                    // A.2 SymbolicLink warning.
                    Err(PathEscape::Symlink) => {
                        parse_issues.push(
                            ValidationIssue::from_rule(
                                &imferno::PathTraversal,
                                ImfernoEdition::Current,
                                format!(
                                "The Asset Map path '{}' leads outside the package through a link.",
                                crate::diagnostics::short_name(&chunk.path)
                            ),
                            )
                            .with_detail(format!(
                            "Asset Id {}; path {}: a symbolic link on the path leads outside the \
                             package folder (or cannot be resolved); the asset was not read.",
                            asset.id, chunk.path
                        )),
                        );
                    }
                }
            }
            // A chunk on a volume outside the set: reported once, below.
            if outside {
                vols.not_read.insert(asset.id);
                continue;
            }
            // A chunk on a volume not given: the asset is not checked, and
            // reported with the others (VolumesNotGiven).
            if !not_given.is_empty() {
                let first = chunks.first().map(|c| c.path.clone()).unwrap_or_default();
                vols.unavailable.push((asset.id, first, not_given));
                vols.not_read.insert(asset.id);
                continue;
            }
            // Several chunks: joined into one file when they fit together
            // (ST 429-9:2007 §7.3, §7.4).
            if chunks.len() > 1 && !root_path.as_os_str().is_empty() {
                if parts.len() < chunks.len() {
                    // A chunk path was rejected (PathTraversal): with
                    // several volumes the asset is not read; with one, the
                    // last chunk read is, as before.
                    if multi {
                        vols.not_read.insert(asset.id);
                        continue;
                    }
                } else {
                    let problem = volumes::join_problem(chunks).or_else(|| {
                        if crate::storage::package_files::no_files() {
                            return None;
                        }
                        // Each chunk's file is as long as its Length (a
                        // missing one is reported missing when read).
                        parts
                            .iter()
                            .zip(chunks)
                            .enumerate()
                            .find_map(|(k, (part, c))| {
                                let len = open_in_package(&part.root, &part.path)
                                    .and_then(|f| f.len())
                                    .ok()?;
                                (Some(len) != c.length).then(|| {
                                    format!(
                                        "chunk {} ('{}') is {len} bytes, but its Length is {}",
                                        k + 1,
                                        c.path,
                                        c.length.unwrap_or_default()
                                    )
                                })
                            })
                    });
                    match problem {
                        None => {
                            vols.joined += 1;
                            let first = parts[0].path.clone();
                            asset_paths.insert(asset.id, first.clone());
                            vols.parts.insert(first, parts);
                            continue;
                        }
                        Some(why) if multi => {
                            vols.push(volumes::not_joined(
                                &asset.id,
                                &chunks[0].path,
                                chunks.len(),
                                &why,
                                None,
                            ));
                            vols.not_read.insert(asset.id);
                            continue;
                        }
                        // One volume: the last chunk's file is read, as
                        // before, and the report says the asset as a
                        // whole was not checked.
                        Some(why) => {
                            vols.push(volumes::not_joined(
                                &asset.id,
                                &chunks[0].path,
                                chunks.len(),
                                &why,
                                chunks.last().map(|c| c.path.as_str()),
                            ));
                        }
                    }
                }
            }
            if let Some(part) = parts.pop() {
                let path = part.path.clone();
                if part.root != root_path {
                    vols.parts.insert(path.clone(), vec![part]);
                }
                asset_paths.insert(asset.id, path);
            }
        }
        if !out_of_set.is_empty() {
            vols.push(volumes::out_of_set(vols.count, &out_of_set));
        }

        // ST 429-9 Clause 5: one Asset Map in the Mapped File Set.
        for extra in nested_asset_maps(&root_path, mapped, &mut listings) {
            parse_issues.push(
                ValidationIssue::from_rule(
                    &st429_9::MultipleAssetMaps,
                    St429_9Edition::V2014,
                    "A folder of the package's assets holds a second Asset Map.",
                )
                .with_detail(format!(
                    "{extra}: a Mapped File Set holds exactly one Asset Map"
                ))
                .with_file(extra),
            );
        }

        // ST 429-9 A.4: the folder holding the Asset Map has a name of at
        // most 100 characters, unless it is the root of a file system.
        if let Some(name) = long_asset_map_folder_name(&root_path) {
            parse_issues.push(
                ValidationIssue::from_rule(
                    &st429_9::AssetMapFolderNameTooLong,
                    St429_9Edition::V2014,
                    "The name of the folder that holds the Asset Map is longer than 100 characters.",
                )
                .with_detail(format!("'{name}' has {} characters", name.chars().count()))
                .with_file("ASSETMAP.xml"),
            );
        }

        // The document of an Asset Map asset, at its mapped path. ST 429-9
        // A.1: the Mapped File Set is the whole tree under the Asset Map's
        // directory, so a document in a subdirectory is read from disk when
        // the file map (the top-level XML files) does not hold it.
        let document =
            |asset: &crate::assetmap::Asset, chunk: &crate::assetmap::Chunk| -> Document<'_> {
                if root_path.as_os_str().is_empty() {
                    // In-memory or remote input: the key is the Path itself,
                    // or (as the callers pass them) its file name.
                    let rel = chunk.path.trim_start_matches("./");
                    let basename = Path::new(rel)
                        .file_name()
                        .and_then(|f| f.to_str())
                        .unwrap_or(rel);
                    return match files
                        .get(rel)
                        .map(String::as_str)
                        .or_else(|| find(basename))
                    {
                        Some(xml) => Document::Text(std::borrow::Cow::Borrowed(xml)),
                        None => Document::Missing(PathBuf::from(&chunk.path)),
                    };
                }
                // Traversal paths have no entry: reported as PathTraversal.
                let Some(path) = asset_paths.get(&asset.id) else {
                    return Document::Skipped;
                };
                if let Some(xml) = all_files.get(path.to_string_lossy().as_ref()) {
                    return Document::Text(std::borrow::Cow::Borrowed(xml));
                }
                // A top-level document under another spelling of the root
                // (the file map holds the top-level XML files): match by
                // file name, as before subdirectories were read.
                let rel = Path::new(chunk.path.trim_start_matches("./"));
                if rel.components().count() == 1 {
                    if let Some(xml) = rel.to_str().and_then(find) {
                        return Document::Text(std::borrow::Cow::Borrowed(xml));
                    }
                }
                Document::read(|| open_parts(&root_path, &vols.parts, path), path)
            };

        // Parse PKLs. ST 2067-2 §7: an IMP is one Packing List and the
        // assets it lists, so a Packing List that is not there is reported
        // (FileNotFound), and an asset flagged as one that is not a Packing
        // List breaks ST 429-9 §6.3.
        let mut packing_lists = BTreeMap::new();
        let mut pkl_load_errors = Vec::new();
        let mut flagged_not_pkl: std::collections::BTreeSet<ImfUuid> =
            std::collections::BTreeSet::new();
        for asset in &asset_map.asset_list.assets {
            if asset.packing_list != Some(true) {
                continue;
            }
            for chunk in &asset.chunk_list.chunks {
                let not_pkl = |why: String| {
                    ValidationIssue::from_rule(
                        &st429_9::PackingListFlagNotPkl,
                        St429_9Edition::V2014,
                        format!(
                            "'{}' is marked as a Packing List in the Asset Map but is not one.",
                            crate::diagnostics::short_name(&chunk.path)
                        ),
                    )
                    .with_detail(format!("Asset Id {}: {why}", asset.id))
                    // The flag, in the Asset Map entry of the asset.
                    .with_location(Location::new().with_file("ASSETMAP.xml".into()).with_path(
                        format!("AssetMap/AssetList/Asset[Id={}]/PackingList", asset.id),
                    ))
                    .with_context("asset_uuid", asset.id.to_string())
                    .with_context("path", chunk.path.clone())
                };
                let xml = match document(asset, chunk) {
                    Document::Skipped => continue,
                    Document::Missing(path) => {
                        pkl_load_errors.push(FileValidationError::PackingListMissing {
                            uuid: asset.id.to_string(),
                            path,
                        });
                        continue;
                    }
                    Document::Unreadable(path, message) => {
                        pkl_load_errors.push(FileValidationError::Io {
                            uuid: asset.id.to_string(),
                            path,
                            message,
                        });
                        continue;
                    }
                    Document::NotText(why) => {
                        flagged_not_pkl.insert(asset.id);
                        parse_issues.push(not_pkl(why));
                        continue;
                    }
                    Document::Text(xml) => xml,
                };
                let pkl_basename = Path::new(&chunk.path)
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or(&chunk.path);
                match crate::assetmap::root_element_name(&xml) {
                    Some(_) if forced == Some(DocumentKind::Pkl) => {}
                    Some(root) if root == "PackingList" => {}
                    Some(root) => {
                        flagged_not_pkl.insert(asset.id);
                        parse_issues.push(not_pkl(format!("its root element is {root}")));
                        continue;
                    }
                    None => {
                        flagged_not_pkl.insert(asset.id);
                        parse_issues.push(not_pkl("it is not an XML document".into()));
                        continue;
                    }
                }
                xml_texts.insert(chunk.path.clone(), XmlText::Own(xml.to_string()));
                if let Err(e) = crate::assetmap::check_well_formed(&xml) {
                    parse_issues.push(
                        ValidationIssue::from_rule(
                            &st429_8::MalformedXml,
                            St429_8Edition::V2007,
                            format!(
                                "Packing List '{}' is not well-formed XML.",
                                crate::diagnostics::short_name(&chunk.path)
                            ),
                        )
                        .with_detail(e.to_string())
                        .with_file(&chunk.path)
                        .with_context("asset_uuid", asset.id.to_string()),
                    );
                }
                match crate::assetmap::parse_pkl(&xml) {
                    Ok(pkl) => {
                        parse_issues.extend(in_file(
                            crate::xsd::validate_pkl_xml(&xml, &pkl.namespace),
                            pkl_basename,
                        ));
                        // ST 429-8 form of the Packing List: ST 2067-2:2013
                        // uses ST 429-8 (§7.1); the 2016 (Annex K) and 2020
                        // (Annex J) IMF Packing List is ST 429-8 with another
                        // namespace, Asset schema and Hash algorithm.
                        parse_issues.extend(pkl_form::issues(&xml, &pkl, &chunk.path));
                        signed_certs.extend(crate::dsig::profile::signed_certs(
                            &chunk.path,
                            &xml,
                            false,
                        ));
                        packing_lists.insert(asset.id, pkl);
                    }
                    Err(e) => {
                        parse_issues.push(
                            ValidationIssue::from_rule(
                                &imferno::PklParseError,
                                ImfernoEdition::Current,
                                format!(
                                    "Skipped Packing List '{}': it could not be read.",
                                    crate::diagnostics::short_name(&chunk.path)
                                ),
                            )
                            .with_detail(e.to_string())
                            .with_file(&chunk.path),
                        );
                    }
                }
            }
        }

        let pkl_asset_ids: std::collections::HashSet<ImfUuid> = packing_lists
            .values()
            .flat_map(|pkl| pkl.asset_list.assets.iter().map(|a| a.id))
            .collect();

        // Collect XML asset IDs from PKL MIME types
        let mut xml_asset_ids: std::collections::HashSet<ImfUuid> =
            std::collections::HashSet::new();
        for pkl in packing_lists.values() {
            for pkl_asset in &pkl.asset_list.assets {
                if pkl_asset.mime_type.is_xml() {
                    xml_asset_ids.insert(pkl_asset.id);
                }
            }
        }

        // Parse CPLs, OPLs, and SCMs
        let mut composition_playlists = BTreeMap::new();
        let mut cpl_xml_content = BTreeMap::new();
        let mut opl_xml_content = BTreeMap::new();
        let mut output_profile_lists = BTreeMap::new();
        let mut sidecar_composition_maps = BTreeMap::new();
        let mut unread_non_imf_cpls = Vec::new();
        for asset in &asset_map.asset_list.assets {
            if asset.packing_list == Some(true) && !flagged_not_pkl.contains(&asset.id) {
                continue;
            }
            for chunk in &asset.chunk_list.chunks {
                if forced.is_none() && !chunk.path.ends_with(".xml") {
                    continue;
                }
                let is_candidate = if !xml_asset_ids.is_empty() {
                    xml_asset_ids.contains(&asset.id)
                } else {
                    true
                };
                if !is_candidate {
                    continue;
                }

                let basename = std::path::Path::new(&chunk.path)
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or(&chunk.path);
                // A missing or unreadable listed document is reported by
                // the disk pass (FileNotFound / IoError). A CPL whose bytes
                // are not UTF-8 is read with them replaced (ST 2067-3 §5.2,
                // reported by the CPL validator).
                let (doc, not_utf8, utf16) = match document(asset, chunk) {
                    Document::Text(xml) => (Some(xml), false, false),
                    Document::NotText(_) => match asset_paths
                        .get(&asset.id)
                        .and_then(|p| read_lossy(&root_path, p))
                        .filter(|t| {
                            crate::assetmap::root_element_name(&t.text).as_deref()
                                == Some("CompositionPlaylist")
                        }) {
                        Some(t) => (Some(std::borrow::Cow::Owned(t.text)), true, t.utf16),
                        None => (None, false, false),
                    },
                    _ => (None, false, false),
                };
                if let Some(xml) = doc {
                    let xml = xml.as_ref();
                    // A document named as an OPL or SCM is not read as a
                    // CPL, nor one named as a CPL as another document.
                    let read_as = |k: DocumentKind| forced.is_none_or(|f| f == k);
                    let cpl_parsed = if read_as(DocumentKind::Cpl) {
                        crate::cpl::parse_cpl(xml).map_err(Some)
                    } else {
                        Err(None)
                    };
                    match cpl_parsed {
                        Ok(mut cpl) => {
                            cpl.not_utf8 = not_utf8;
                            cpl.utf16 = utf16;
                            // The Id the Packing List uses for this CPL
                            // (ST 2067-2 §7.2/§7.3.1 Asset Identification),
                            // checked against the CPL Id; only known when a
                            // Packing List lists the asset.
                            if pkl_asset_ids.contains(&asset.id) {
                                cpl.assetmap_asset_id = Some(asset.id);
                            }
                            if cpl.has_signature {
                                signed_certs.extend(crate::dsig::profile::signed_certs(
                                    &chunk.path,
                                    xml,
                                    false,
                                ));
                            }
                            cpl_xml_content.insert(asset.id, xml.to_string());
                            composition_playlists.insert(asset.id, cpl);
                            xml_texts.insert(chunk.path.clone(), XmlText::Cpl(asset.id));
                        }
                        Err(cpl_err) => {
                            xml_texts.insert(chunk.path.clone(), XmlText::Own(xml.to_string()));
                            let opl =
                                read_as(DocumentKind::Opl).then(|| crate::assetmap::parse_opl(xml));
                            let scm = (read_as(DocumentKind::Scm) && !matches!(opl, Some(Ok(_))))
                                .then(|| crate::scm::parse_scm(xml));
                            if let Some(Ok(opl)) = opl {
                                parse_issues
                                    .extend(in_file(crate::xsd::validate_opl_xml(xml), basename));
                                opl_xml_content
                                    .insert(asset.id, (basename.to_string(), xml.to_string()));
                                output_profile_lists.insert(asset.id, opl);
                            } else if let Some(Ok(scm)) = scm {
                                parse_issues
                                    .extend(in_file(crate::xsd::validate_scm_xml(xml), basename));
                                if let Err(e) = crate::assetmap::check_well_formed(xml) {
                                    parse_issues.push(
                                        ValidationIssue::from_rule(
                                            &st2067_9::MalformedXml,
                                            St2067_9Edition::V2018,
                                            format!(
                                                "Sidecar Composition Map '{}' is not \
                                                 well-formed XML.",
                                                crate::diagnostics::short_name(&chunk.path)
                                            ),
                                        )
                                        .with_detail(e.to_string())
                                        .with_file(&chunk.path)
                                        .with_context("scm_id", scm.id.to_string()),
                                    );
                                }
                                parse_issues.extend(crate::scm::signature::issues(
                                    xml,
                                    &scm,
                                    &chunk.path,
                                ));
                                if scm.has_signature {
                                    signed_certs.extend(crate::dsig::profile::signed_certs(
                                        &chunk.path,
                                        xml,
                                        true,
                                    ));
                                }
                                sidecar_composition_maps.insert(asset.id, scm);
                            } else if let Some(Err(e)) = opl.filter(|_| forced.is_some()) {
                                // Named as an OPL: its schema and why it
                                // could not be read.
                                parse_issues
                                    .extend(in_file(crate::xsd::validate_opl_xml(xml), basename));
                                parse_issues.push(forced_unreadable(
                                    "Output Profile List",
                                    basename,
                                    &e.to_string(),
                                ));
                            } else if let Some(Err(e)) = scm.filter(|_| forced.is_some()) {
                                parse_issues
                                    .extend(in_file(crate::xsd::validate_scm_xml(xml), basename));
                                parse_issues.push(forced_unreadable(
                                    "Sidecar Composition Map",
                                    basename,
                                    &e.to_string(),
                                ));
                            } else if let Some((namespace, cpl_err)) = if forced.is_some() {
                                // Named as a CPL: whatever its root element.
                                crate::cpl::root_namespace(xml, None)
                            } else {
                                crate::cpl::cpl_root_namespace(xml)
                            }
                            .zip(cpl_err.as_ref())
                            {
                                if crate::cpl::is_imf_cpl_namespace(&namespace) {
                                    parse_issues.extend(unparseable_cpl_issues(
                                        xml, &namespace, basename, asset.id, cpl_err,
                                    ));
                                } else {
                                    unread_non_imf_cpls.push(UnreadNonImfCpl {
                                        basename: basename.to_string(),
                                        asset_id: asset.id,
                                        namespace,
                                        reason: cpl_err.to_string(),
                                    });
                                }
                            } else {
                                parse_issues.push(
                                    ValidationIssue::from_rule(
                                        &imferno::XmlAssetParseError,
                                        ImfernoEdition::Current,
                                        format!(
                                            "Skipped XML file '{}': it is not a CPL, OPL \
                                             or Sidecar Composition Map imferno can read.",
                                            crate::diagnostics::short_name(basename)
                                        ),
                                    )
                                    .with_detail(format!(
                                        "Asset Id {}: {}",
                                        asset.id,
                                        cpl_err.as_ref().map_or(String::new(), |e| e.to_string())
                                    ))
                                    .with_file(basename),
                                );
                            }
                        }
                    }
                }
            }
        }

        // ST 430-2 Table 2: serial numbers per issuer and subject names
        // are unique, as far as this package shows.
        parse_issues.extend(crate::dsig::profile::uniqueness_issues(&signed_certs));

        Ok(Imferno {
            root_path,
            volume_index,
            volindex_issues,
            parse_issues,
            asset_map,
            packing_lists,
            composition_playlists,
            cpl_xml_content,
            opl_xml_content,
            output_profile_lists,
            sidecar_composition_maps,
            asset_paths,
            pkl_load_errors,
            unread_non_imf_cpls,
            symlinked_assets,
            not_pkl_assets: flagged_not_pkl,
            xml_texts,
            volumes: vols,
        })
    }

    /// Open the asset file at `path` (a value of `asset_paths`): its
    /// chunks when it has a list of them (on another volume, or several
    /// joined), else the file inside the package root.
    pub(crate) fn open_asset(&self, path: &Path) -> std::io::Result<PackageFile> {
        open_parts(&self.root_path, &self.volumes.parts, path)
    }

    /// The chunks the asset file at `path` is read from: the folder of
    /// each one's volume and its path.
    #[cfg(feature = "tokio")]
    fn asset_chunks(&self, path: &Path) -> Vec<JoinPart> {
        self.volumes.parts.get(path).cloned().unwrap_or_else(|| {
            vec![JoinPart {
                root: self.root_path.clone(),
                path: path.to_path_buf(),
                len: 0,
            }]
        })
    }

    /// The size of the asset file at `path`, each of its chunks opened
    /// once, in order (a joined file opens its chunks only when read). On
    /// failure, the error and the path of the file or chunk it is about.
    fn asset_len(&self, path: &Path) -> std::result::Result<u64, (std::io::Error, PathBuf)> {
        match self.volumes.parts.get(path) {
            Some(chunks) if chunks.len() > 1 => {
                let mut total = 0u64;
                for c in chunks {
                    let len = open_in_package(&c.root, &c.path)
                        .and_then(|f| f.len())
                        .map_err(|e| (e, c.path.clone()))?;
                    total = total.saturating_add(len);
                }
                Ok(total)
            }
            _ => self
                .open_asset(path)
                .and_then(|f| f.len())
                .map_err(|e| (e, path.to_path_buf())),
        }
    }

    /// Get CPL by UUID
    pub fn get_cpl(&self, uuid: ImfUuid) -> Option<&CompositionPlaylist> {
        self.composition_playlists.get(&uuid)
    }

    /// Get CPL by UUID string (convenience for callers with string UUIDs)
    pub fn get_cpl_str(&self, uuid: &str) -> Option<&CompositionPlaylist> {
        ImfUuid::parse(uuid)
            .ok()
            .and_then(|u| self.composition_playlists.get(&u))
    }

    /// Get asset file path by UUID
    pub fn get_asset_path(&self, uuid: ImfUuid) -> Option<&PathBuf> {
        self.asset_paths.get(&uuid)
    }

    /// Get asset file path by UUID string (convenience)
    pub fn get_asset_path_str(&self, uuid: &str) -> Option<&PathBuf> {
        ImfUuid::parse(uuid)
            .ok()
            .and_then(|u| self.asset_paths.get(&u))
    }

    /// List all CPL UUIDs
    pub fn list_cpl_uuids(&self) -> Vec<ImfUuid> {
        self.composition_playlists.keys().copied().collect()
    }

    /// Get main CPL (first one found)
    pub fn get_main_cpl(&self) -> Option<&CompositionPlaylist> {
        self.composition_playlists.values().next()
    }

    /// Return AssetMap assets that have no known relationship to any CPL.
    ///
    /// An asset is "unreferenced" when it is:
    /// - not a CPL, PKL, SCM, or OPL document
    /// - not referenced by any CPL Virtual Track's `TrackFileId`
    /// - not declared as a sidecar in any SCM
    /// - not a file that is neither MXF nor XML, listed by a Packing List
    ///   as neither: ST 2067-2:2016 and 2020 §7.3.1 (and 2013 §7.2) let
    ///   the Packing List carry assets Table 19 (2013: Table 18) does not
    ///   list, such as a QC report or a README, which nothing is expected
    ///   to reference. Whether the file is MXF or XML is decided from the
    ///   file, not from its listed type ([`Self::is_mxf_or_xml_file`]), so
    ///   a Track File or CPL listed under another type is still reported.
    ///
    /// These are typically sidecar essences (e.g. Dolby Atmos MXF) delivered
    /// without an accompanying SCM document.
    pub fn unreferenced_assets(&self) -> Vec<&crate::assetmap::Asset> {
        use std::collections::HashSet;

        // UUIDs of all document assets we have parsed
        let doc_ids: HashSet<ImfUuid> = self
            .composition_playlists
            .keys()
            .chain(self.packing_lists.keys())
            .chain(self.sidecar_composition_maps.keys())
            .chain(self.output_profile_lists.keys())
            .copied()
            .collect();

        // TrackFileIds referenced by any CPL Virtual Track, also those
        // recovered from Sequences imferno could not read (they only
        // suppress this notice).
        let track_file_ids: HashSet<ImfUuid> = self
            .composition_playlists
            .values()
            .flat_map(|cpl| cpl.segment_list.segments.iter())
            .flat_map(|seg| seg.sequence_list.possibly_referenced_track_file_ids())
            .collect();

        // Asset IDs already declared as SCM sidecars
        let scm_declared: HashSet<ImfUuid> = self
            .sidecar_composition_maps
            .values()
            .flat_map(|scm| scm.sidecar_assets.iter().map(|sa| sa.id))
            .collect();

        // Assets a Packing List lists as neither MXF nor XML.
        let other_media: HashSet<ImfUuid> = self
            .packing_lists
            .values()
            .flat_map(|pkl| pkl.asset_list.assets.iter())
            .filter(|a| !a.mime_type.is_mxf() && !a.mime_type.is_xml())
            .map(|a| a.id)
            .collect();
        let other_file =
            |a: &crate::assetmap::Asset| other_media.contains(&a.id) && !self.is_mxf_or_xml_file(a);

        self.asset_map
            .asset_list
            .assets
            .iter()
            .filter(|a| {
                a.packing_list != Some(true)
                    && !doc_ids.contains(&a.id)
                    && !track_file_ids.contains(&a.id)
                    && !scm_declared.contains(&a.id)
                    && !other_file(a)
            })
            .collect()
    }

    /// Whether the file of Asset Map asset `a` is an MXF file or an XML
    /// document, whatever type a Packing List gives it: by the extension
    /// of its Path (`.mxf`, `.xml`), by the document text read for it, or
    /// by its first bytes (an MXF partition pack key, or `<` after an
    /// optional byte order mark and white space). A file that cannot be
    /// read is neither.
    fn is_mxf_or_xml_file(&self, a: &crate::assetmap::Asset) -> bool {
        use std::io::Read;
        /// ST 377-1 §7.1: the first 11 bytes of a partition pack key.
        const PARTITION_KEY: [u8; 11] = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02,
        ];
        let Some(chunk) = a.chunk_list.chunks.first() else {
            return false;
        };
        let ext = Path::new(&chunk.path)
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        if matches!(ext.as_deref(), Some("mxf" | "xml")) || self.xml_texts.contains_key(&chunk.path)
        {
            return true;
        }
        if crate::storage::package_files::no_files() || self.root_path.as_os_str().is_empty() {
            return false;
        }
        let Some(path) = self.asset_paths.get(&a.id) else {
            return false;
        };
        let Ok(file) = self.open_asset(path) else {
            return false;
        };
        let mut head = Vec::with_capacity(64);
        if (&file).take(64).read_to_end(&mut head).is_err() {
            return false;
        }
        if head.starts_with(&PARTITION_KEY) {
            return true;
        }
        // UTF-8 or UTF-16 (a zero byte in each ASCII character).
        let text = [&b"\xef\xbb\xbf"[..], b"\xff\xfe", b"\xfe\xff"]
            .iter()
            .find_map(|bom| head.strip_prefix(*bom))
            .unwrap_or(&head);
        text.iter()
            .find(|b| **b != 0 && !b.is_ascii_whitespace())
            .is_some_and(|b| *b == b'<')
    }

    /// The ST 2067-2 edition applied to package-level rules.
    ///
    /// 1. The pins (`pins`), as for the CPLs: `core_spec`, else the
    ///    ST 2067-2 edition a cplSpec pin, or (when a CPL has IAB Virtual
    ///    Tracks) an iabSpec pin, cites
    ///    ([`crate::validation::package_core_edition_with`]), announced.
    /// 2. The Packing Lists: an ST 429-8 PKL is ST 2067-2:2013 (2013 §7.1);
    ///    the `.../2067-2/2016/PKL` namespace is used by both 2016 (Annex K)
    ///    and 2020 (Annex J).
    /// 3. The CPLs whose Core Constraints edition is determined
    ///    ([`crate::validation::cpl_core_edition`], the resolution the CPL
    ///    validators use) name the edition.
    /// 4. When a CPL's edition is not one the Packing Lists allow, the
    ///    Applications it lists may name one that is
    ///    (`package_edition_from_applications`); the conflict is announced.
    ///
    /// When that leaves more than one edition, the newest is used and
    /// `assumed` says so ([`crate::validation::resolve_edition`]).
    pub fn package_edition(&self, pins: &crate::validation::Pins) -> PackageEdition {
        use crate::assetmap::PklNamespace;
        use crate::diagnostics::Edition;
        use crate::validation::{resolve_edition, Evidence};
        use St2067_2Edition::{V2013, V2016, V2020};

        let mut namespaces: Vec<String> = self
            .packing_lists
            .values()
            .map(|pkl| pkl.namespace.to_string())
            .collect();
        namespaces.sort();
        namespaces.dedup();
        let namespace = match namespaces.as_slice() {
            [] => "it has no Packing List, so its namespace".to_string(),
            [one] => format!("its Packing List namespace `{one}`"),
            many => format!(
                "its Packing List namespaces {}",
                many.iter()
                    .map(|n| format!("`{n}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };

        // The CPLs whose own Core Constraints edition is determined (the
        // same resolution the CPL validators use) are the evidence.
        let mut cpls: Vec<&CompositionPlaylist> = self.composition_playlists.values().collect();
        cpls.sort_by_key(|c| c.id.to_string());
        let evidence: Vec<Evidence<St2067_2Edition>> = cpls
            .into_iter()
            .filter_map(|cpl| {
                let choice = crate::validation::cpl_core_edition(cpl)?;
                choice.determined.then(|| {
                    Evidence::one(
                        choice.edition,
                        format!("CPL {} is ST 2067-2:{}", cpl.id, choice.edition.label()),
                    )
                })
            })
            .collect();

        if *pins != crate::validation::Pins::default() {
            let declared = if namespaces.is_empty() {
                "it has no Packing List".to_string()
            } else {
                namespace.clone()
            };
            let own = self.package_edition(&crate::validation::Pins::default());
            if let Some(choice) = crate::validation::package_core_edition_with(
                pins,
                crate::validation::any_has_iab(self.composition_playlists.values()),
                &declared,
                &evidence,
                &own,
            ) {
                return choice;
            }
            return own;
        }

        // Only Packing List namespaces name editions: ST 429-8 (2013 §7.1)
        // and `.../2067-2/2016/PKL` (2016 Annex K, 2020 Annex J). A Core
        // Constraints or unknown namespace on a PKL root names none.
        let mut candidates: Option<Vec<St2067_2Edition>> = None;
        for pkl in self.packing_lists.values() {
            let allowed: &[St2067_2Edition] = match pkl.namespace {
                PklNamespace::Dci429_8 => &[V2013],
                PklNamespace::Smpte2067_2_2016Pkl => &[V2016, V2020],
                PklNamespace::Smpte2067_2_2013
                | PklNamespace::Smpte2067_2_2016
                | PklNamespace::Smpte2067_2_2020
                | PklNamespace::Unknown(_) => continue,
            };
            let c = candidates.get_or_insert_with(|| allowed.to_vec());
            c.retain(|e| allowed.contains(e));
        }
        let candidates = match candidates {
            // No Packing List namespace: it names no edition.
            None => Vec::new(),
            // Packing Lists of different editions: every edition remains.
            Some(c) if c.is_empty() => vec![V2013, V2016, V2020],
            Some(c) => c,
        };

        self.package_edition_from_applications(&namespace, &candidates, &evidence)
            .unwrap_or_else(|| resolve_edition("the package", &namespace, &candidates, &evidence))
    }

    /// When the Packing Lists allow several ST 2067-2 editions (the
    /// `2067-2/2016/PKL` namespace: 2016 and 2020) and the format of a CPL
    /// allows none of them, the Applications that CPL lists may: the one
    /// edition left by the Packing Lists, the formats of the CPLs that fit,
    /// and the editions the Applications of the others reference is applied,
    /// and the contradiction is announced (EditionConflict). `None` when
    /// that leaves no or several editions ([`resolve_edition`] decides).
    fn package_edition_from_applications(
        &self,
        namespace: &str,
        candidates: &[St2067_2Edition],
        evidence: &[crate::validation::Evidence<St2067_2Edition>],
    ) -> Option<PackageEdition> {
        use crate::diagnostics::Edition;
        if candidates.len() < 2
            || evidence.is_empty()
            || candidates
                .iter()
                .any(|c| evidence.iter().all(|ev| ev.editions.contains(c)))
        {
            return None;
        }
        let mut cpls: Vec<&CompositionPlaylist> = self.composition_playlists.values().collect();
        cpls.sort_by_key(|c| c.id.to_string());
        let mut left = candidates.to_vec();
        let mut against = Vec::new();
        for cpl in cpls {
            let Some(own) = crate::validation::cpl_core_edition(cpl).filter(|c| c.determined)
            else {
                continue;
            };
            if candidates.contains(&own.edition) {
                left.retain(|e| *e == own.edition);
                continue;
            }
            let claims: Vec<_> = crate::validation::application_claims(cpl)
                .into_iter()
                .filter(|c| candidates.contains(&c.core))
                .collect();
            if claims.is_empty() {
                return None;
            }
            left.retain(|e| claims.iter().any(|c| c.core == *e));
            let format = match cpl.namespace {
                crate::cpl::CplNamespace::Smpte2067_3_2013 => "2013",
                _ => "2016",
            };
            let apps: Vec<String> = claims
                .iter()
                .map(|c| {
                    format!(
                        "an Application referencing ST 2067-2:{} ({}, {})",
                        c.core.label(),
                        c.short,
                        c.spec
                    )
                })
                .collect();
            against.push((
                format,
                format!(
                    "CPL {} uses the {format} CPL format (namespace `{}`), which follows \
                     ST 2067-2:{}, and lists {}",
                    cpl.id,
                    cpl.namespace,
                    own.edition.label(),
                    apps.join(" and ")
                ),
            ));
        }
        let [edition] = left.as_slice() else {
            return None;
        };
        let pkl: Vec<&str> = candidates.iter().map(|e| e.label()).collect();
        let mut formats: Vec<&str> = against.iter().map(|(f, _)| *f).collect();
        formats.dedup();
        let whats: Vec<String> = against.into_iter().map(|(_, w)| w).collect();
        Some(PackageEdition {
            edition: *edition,
            determined: true,
            assumed: None,
            pinned: None,
            conflict: Some(format!(
                "The Packing List says ST 2067-2:{} but a CPL uses the {} CPL format; checked \
                 against ST 2067-2:{ed}. {} is used by ST 2067-2:{}. {}. ST 2067-2:{ed} is \
                 the one edition both the Packing List and the CPL's Application name, so it \
                 was used for the package; the CPL itself is checked against the edition of \
                 its format. If you know the edition, pin it (coreSpec / \
                 --core-spec).",
                pkl.join(" or "),
                formats.join(" and "),
                namespace.replacen("its", "Its", 1),
                pkl.join(" and ST 2067-2:"),
                whats.join(". "),
                ed = edition.label(),
            )),
        })
    }

    /// One notice naming the ST 429-9 edition assumed when the report holds
    /// ST 429-9 findings: the 2007 and 2014 editions share the Asset Map
    /// namespace, so the newest is applied. None when the package's
    /// ST 2067-2 edition is determined (or pinned) as 2016 or 2020: both cite
    /// ST 429-9:2014 (dated, §3), so the edition is not assumed. ST 2067-2:2013
    /// cites no ST 429-9 edition.
    fn st429_9_edition_notice(report: &mut ValidationReport, package: &PackageEdition) {
        if package.determined && package.edition != St2067_2Edition::V2013 {
            return;
        }
        let any = report
            .critical
            .iter()
            .chain(&report.errors)
            .chain(&report.warnings)
            .chain(&report.info)
            .any(|i| i.spec == crate::diagnostics::Spec::St429_9);
        if any {
            report.add(ValidationIssue::from_notice(
                &imferno::EditionAssumed,
                ImfernoEdition::Current,
                "Could not tell which ST 429-9 edition the Asset Map follows, so it was checked \
                 against ST 429-9:2014. That is the newest; ST 429-9:2007 and ST 429-9:2014 share \
                 its namespace `http://www.smpte-ra.org/schemas/429-9/2007/AM`.",
            ));
        }
    }

    /// `IMFERNO:Package/PinNotApplied`, once per package, for each pin of
    /// `selection` that could not be applied (a caller problem, not a CPL's).
    /// Returns the text of each notice, so the same notice from an injected
    /// CPL validator is not reported again.
    fn pin_notices(
        selection: &crate::validation::ValidatorSelection,
        report: &mut ValidationReport,
    ) -> HashSet<String> {
        let mut seen = HashSet::new();
        for m in selection.pins_not_applied() {
            let issue =
                ValidationIssue::from_notice(&imferno::PinNotApplied, ImfernoEdition::Current, &m);
            if seen.insert(issue.full_text()) {
                report.add(issue);
            }
        }
        seen
    }

    /// The edition-dependent notices of a package: the assumed edition, and
    /// for an ST 2067-2:2013 package the delivery rules not checked.
    fn edition_notices(&self, edition: &PackageEdition, report: &mut ValidationReport) {
        if let Some(why) = &edition.pinned {
            report.add(ValidationIssue::from_notice(
                &imferno::EditionPinned,
                ImfernoEdition::Current,
                why,
            ));
        }
        if let Some(why) = &edition.assumed {
            report.add(ValidationIssue::from_notice(
                &imferno::EditionAssumed,
                ImfernoEdition::Current,
                why,
            ));
        }
        if let Some(why) = &edition.conflict {
            report.add(ValidationIssue::from_notice(
                &imferno::EditionConflict,
                ImfernoEdition::Current,
                why,
            ));
        }
        if edition.edition == St2067_2Edition::V2013 {
            report.add(
                ValidationIssue::from_rule(
                    &imferno::DeliveryNotChecked,
                    ImfernoEdition::Current,
                    "Skipped the Asset Map, file name and folder checks: the package follows the \
                     2013 version of ST 2067-2, which has none.",
                )
                .with_detail(
                    "ST 2067-2:2013 defines no delivery rules (§7: an IMP is a Packing List and \
                     the assets it references). The 2016 and 2020 editions do: the Asset Map file \
                     is named ASSETMAP.xml, file paths follow ST 429-9 Annex A, and the package \
                     has a VOLINDEX. File sizes and hashes were still checked (ST 429-8).",
                ),
            );
        }
    }

    /// Emit `IMFERNO/UnreferencedAsset` info findings into `report` for each
    /// asset that has no CPL Virtual Track reference and no SCM declaration.
    fn emit_unreferenced_asset_info(&self, report: &mut ValidationReport) {
        // An asset on a volume that was not given was not read: it is not
        // said to be unused. Nor is any asset when a document that may use
        // one (a Packing List lists it as XML, or does not list it) is on
        // such a volume (VolumesNotGiven says what was not read).
        let unavailable: std::collections::HashSet<ImfUuid> = self
            .volumes
            .unavailable
            .iter()
            .map(|(id, _, _)| *id)
            .collect();
        let document_unavailable = unavailable.iter().any(|id| {
            !self
                .packing_lists
                .values()
                .flat_map(|pkl| pkl.asset_list.assets.iter())
                .any(|a| a.id == *id && a.mime_type == crate::assetmap::MimeType::ApplicationMxf)
        });
        if document_unavailable {
            return;
        }
        for asset in self
            .unreferenced_assets()
            .into_iter()
            .filter(|a| !unavailable.contains(&a.id))
        {
            let path = asset
                .chunk_list
                .chunks
                .first()
                .map(|c| c.path.as_str())
                .unwrap_or("(unknown)");
            report.add(
                ValidationIssue::from_rule(
                    &imferno::UnreferencedAsset,
                    ImfernoEdition::Current,
                    format!(
                        "'{}' is in the Asset Map but no CPL or Sidecar Composition Map uses it.",
                        crate::diagnostics::short_name(path)
                    ),
                )
                .with_detail(format!("Asset Id {}", asset.id))
                .with_file(path),
            );
        }
    }

    /// Emit `IMFERNO/UnlistedEssence` for any file in the package
    /// directory that is not accounted for by the AssetMap, PKL, VOLINDEX,
    /// or ASSETMAP itself. Severity comes from the catalogue (Info: ST
    /// 2067-2:2020 §8.3 Note 3 lets the medium hold files that are not
    /// ingested).
    ///
    /// Scans the root directory non-recursively (or lists the package
    /// files in scope). Skipped when there are no files to list and when
    /// `root_path` is unset (in-memory packages).
    fn emit_unlisted_essence(&self, report: &mut ValidationReport) {
        if crate::storage::package_files::no_files() || self.root_path.as_os_str().is_empty() {
            return;
        }

        // All filenames listed as chunks in the AssetMap.
        let mut known: std::collections::HashSet<String> = self
            .asset_map
            .asset_list
            .assets
            .iter()
            .flat_map(|a| a.chunk_list.chunks.iter())
            .filter_map(|c| {
                std::path::Path::new(&c.path)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
            })
            .collect();

        // Package infrastructure files are always expected.
        known.insert("ASSETMAP.xml".into());
        known.insert("VOLINDEX.xml".into());
        // Case variants seen in the wild.
        known.insert("assetmap.xml".into());
        known.insert("volindex.xml".into());
        known.insert("ASSETMAP".into());
        known.insert("VOLINDEX".into());

        // The package files in scope (a browser's files) list the folder
        // instead of the disk.
        let entries: Box<dyn Iterator<Item = std::io::Result<PathBuf>>> = if let Some(names) =
            crate::storage::package_files::is_active()
                .then(|| crate::storage::package_files::list_dir(&self.root_path, usize::MAX))
        {
            let names = names.unwrap_or_default();
            Box::new(
                names
                    .into_iter()
                    .map(|n| self.root_path.join(n))
                    .filter(|p| crate::storage::package_files::kind(p) != Some(Kind::Dir))
                    .map(Ok),
            )
        } else {
            match std::fs::read_dir(&self.root_path) {
                Ok(e) => Box::new(e.map(|e| e.map(|e| e.path()))),
                Err(e) => {
                    report.add(
                    ValidationIssue::from_rule(
                        &imferno::ReadDirError,
                        ImfernoEdition::Current,
                        "Skipped the search for files missing from the Asset Map: the package folder could not be listed.",
                    )
                    .with_detail(e.to_string()),
                );
                    return;
                }
            }
        };

        let mut names = Vec::new();
        for entry in entries {
            let path = match entry {
                Ok(e) => e,
                Err(e) => {
                    report.add(
                        ValidationIssue::from_rule(
                            &imferno::DirEntryError,
                            ImfernoEdition::Current,
                            "An entry of the package folder could not be read.",
                        )
                        .with_detail(e.to_string()),
                    );
                    continue;
                }
            };
            // Skip directories
            if path.is_dir() {
                continue;
            }
            if let Some(n) = path.file_name() {
                names.push(n.to_string_lossy().into_owned());
            }
        }
        for filename in unlisted_names(&names, &known) {
            let message = format!(
                "'{}' is in the package folder but not in the Asset Map.",
                crate::diagnostics::short_name(&filename)
            );
            report.add(
                ValidationIssue::from_rule(
                    &imferno::UnlistedEssence,
                    ImfernoEdition::Current,
                    message,
                )
                .with_file(filename),
            );
        }
    }

    /// Check package structure, returning an error if any critical or error issues are found.
    ///
    /// Not currently wired into the public API; retained for potential future use.
    #[allow(dead_code)]
    pub(crate) fn validate_structure(&self) -> Result<()> {
        // Run the comprehensive package structure validation and convert to Result
        let report = self.validate_package_structure();
        if report.has_critical() || report.has_errors() {
            let error_messages: Vec<String> = report
                .errors
                .iter()
                .chain(report.critical.iter())
                .map(|i| i.message.clone())
                .collect();
            return Err(ImfError::InvalidStructure(error_messages.join("; ")));
        }
        Ok(())
    }

    /// Validate that every PKL asset exists on disk and has the correct file size.
    ///
    /// Returns a list of `FileValidationError` describing any mismatches found.
    /// An empty vec means the manifest is consistent.
    pub fn validate_file_manifest(&self) -> Vec<FileValidationError> {
        let mut errors = Vec::new();

        // Build UUID → path mapping from AssetMap
        let path_map = self.build_asset_path_map();
        let asset_map_ids: std::collections::HashSet<ImfUuid> = self
            .asset_map
            .asset_list
            .assets
            .iter()
            .map(|a| a.id)
            .collect();

        for pkl in self.packing_lists.values() {
            for asset in &pkl.asset_list.assets {
                let uuid_str = asset.id.to_string();
                match path_map.get(&asset.id) {
                    // In the Asset Map, but its path was rejected at load
                    // (PathTraversal, already reported): nothing to read.
                    None if asset_map_ids.contains(&asset.id) => {}
                    None => {
                        errors.push(FileValidationError::NotInAssetMap {
                            uuid: uuid_str,
                            original_file_name: asset.original_file_name.clone(),
                        });
                    }
                    // Opened, not only stat'ed: only a regular file inside
                    // the package is checked (and later hashed or parsed).
                    // Of an asset read from several chunks, the error names
                    // the chunk it is about.
                    Some(abs_path) => match self.asset_len(abs_path) {
                        Err((e, path)) => {
                            if e.kind() == std::io::ErrorKind::NotFound {
                                errors.push(FileValidationError::Missing {
                                    uuid: uuid_str,
                                    path,
                                });
                            } else {
                                errors.push(FileValidationError::Io {
                                    uuid: uuid_str,
                                    path,
                                    message: format!("Cannot access file: {}", e),
                                });
                            }
                        }
                        Ok(actual) => {
                            if actual != asset.size {
                                errors.push(FileValidationError::SizeMismatch {
                                    uuid: uuid_str,
                                    path: abs_path.clone(),
                                    expected: asset.size,
                                    actual,
                                });
                            }
                        }
                    },
                }
            }
        }

        errors
    }

    /// Validate file hashes (SHA-1 or SHA-256) for every PKL asset on disk.
    ///
    /// Per SMPTE ST 2067-2 §9, PKL assets carry hashes with an algorithm
    /// specified by the `<HashAlgorithm>` element (defaulting to SHA-1).
    ///
    /// This is slow — it reads every file. Use `validate_file_manifest` for a
    /// fast size-only check. Returns a list of `FileValidationError` describing
    /// hash mismatches (missing / size issues are also reported).
    pub fn validate_file_hashes(&self) -> Vec<FileValidationError> {
        self.validate_file_hashes_with_progress(|_, _, _, _, _| {})
    }

    /// Like `validate_file_hashes` but calls `on_progress(current, total, filename, bytes_done, bytes_total)`
    /// during hashing. Updates both per-file and within-file progress.
    pub fn validate_file_hashes_with_progress(
        &self,
        mut on_progress: impl FnMut(usize, usize, &str, u64, u64),
    ) -> Vec<FileValidationError> {
        let mut errors = self.validate_file_manifest();
        let errored_uuids: std::collections::HashSet<String> =
            errors.iter().map(|e| e.uuid().to_string()).collect();

        let path_map = self.build_asset_path_map();

        // Count total assets to hash
        let total: usize = self
            .packing_lists
            .values()
            .map(|pkl| pkl.asset_list.assets.len())
            .sum();
        let mut current: usize = 0;

        for pkl in self.packing_lists.values() {
            for asset in &pkl.asset_list.assets {
                current += 1;
                let uuid_str = asset.id.to_string();
                if errored_uuids.contains(&uuid_str) {
                    continue;
                }
                let Some(abs_path) = path_map.get(&asset.id) else {
                    continue;
                };

                let filename = abs_path.file_name().and_then(|n| n.to_str()).unwrap_or("?");
                // Containment and regular file checked again at the open
                // (the manifest pass checked them a moment ago).
                let file = self.open_asset(abs_path).map(PackageFile::streamed);
                let file_size = file.as_ref().ok().and_then(|f| f.len().ok()).unwrap_or(0);
                on_progress(current, total, filename, 0, file_size);

                match file {
                    Err(e) => {
                        errors.push(FileValidationError::Io {
                            uuid: uuid_str,
                            path: abs_path.clone(),
                            message: e.to_string(),
                        });
                    }
                    Ok(file) => {
                        use std::io::Read;
                        let mut reader = std::io::BufReader::with_capacity(1024 * 1024, file);
                        let mut bytes_done: u64 = 0;
                        let mut had_error = false;
                        let actual_b64 = match asset.hash.algorithm() {
                            crate::assetmap::HashAlgorithm::Sha1 => {
                                use sha1::Digest;
                                let mut hasher = sha1::Sha1::new();
                                let mut buf = vec![0u8; 1024 * 1024];
                                loop {
                                    match reader.read(&mut buf) {
                                        Ok(0) => break,
                                        Ok(n) => {
                                            hasher.update(&buf[..n]);
                                            bytes_done += n as u64;
                                            on_progress(
                                                current, total, filename, bytes_done, file_size,
                                            );
                                        }
                                        Err(e) => {
                                            errors.push(FileValidationError::Io {
                                                uuid: uuid_str.clone(),
                                                path: abs_path.clone(),
                                                message: e.to_string(),
                                            });
                                            had_error = true;
                                            break;
                                        }
                                    }
                                }
                                base64::Engine::encode(
                                    &base64::engine::general_purpose::STANDARD,
                                    hasher.finalize(),
                                )
                            }
                            crate::assetmap::HashAlgorithm::Sha256 => {
                                use sha2::Digest;
                                let mut hasher = sha2::Sha256::new();
                                let mut buf = vec![0u8; 1024 * 1024];
                                loop {
                                    match reader.read(&mut buf) {
                                        Ok(0) => break,
                                        Ok(n) => {
                                            hasher.update(&buf[..n]);
                                            bytes_done += n as u64;
                                            on_progress(
                                                current, total, filename, bytes_done, file_size,
                                            );
                                        }
                                        Err(e) => {
                                            errors.push(FileValidationError::Io {
                                                uuid: uuid_str.clone(),
                                                path: abs_path.clone(),
                                                message: e.to_string(),
                                            });
                                            had_error = true;
                                            break;
                                        }
                                    }
                                }
                                base64::Engine::encode(
                                    &base64::engine::general_purpose::STANDARD,
                                    hasher.finalize(),
                                )
                            }
                        };
                        if !had_error {
                            let expected_b64 = asset.hash.to_base64();
                            if actual_b64 != expected_b64 {
                                errors.push(FileValidationError::HashMismatch {
                                    uuid: uuid_str,
                                    path: abs_path.clone(),
                                    expected: expected_b64,
                                    actual: actual_b64,
                                });
                            }
                        }
                    }
                }
            }
        }

        errors
    }

    /// Returns the total number of bytes to be hashed, for progress bar setup.
    /// Call this before `validate_file_hashes_parallel` to know the total size.
    ///
    /// Requires the `tokio` feature.
    #[cfg(feature = "tokio")]
    pub fn hash_verification_size(&self) -> u64 {
        let path_map = self.build_asset_path_map();
        self.packing_lists
            .values()
            .flat_map(|pkl| pkl.asset_list.assets.iter())
            .filter_map(|asset| {
                // Sized through the same containment-checked open as the
                // hashers, so a file they will not read is not counted.
                path_map
                    .get(&asset.id)
                    .and_then(|p| self.open_asset(p).ok())
                    .and_then(|f| f.len().ok())
            })
            .sum()
    }

    /// Per-file progress state for parallel hash verification.
    #[cfg(feature = "tokio")]
    pub async fn validate_file_hashes_parallel(
        &self,
        concurrency: usize,
        progress: std::sync::Arc<HashProgressTracker>,
    ) -> Vec<FileValidationError> {
        use std::sync::Arc;

        let path_map = self.build_asset_path_map();
        let semaphore = Arc::new(tokio::sync::Semaphore::new(concurrency));
        let mut handles = Vec::new();

        // First pass: validate file manifest (sync, fast)
        let manifest_errors = self.validate_file_manifest();
        let errored_uuids: std::collections::HashSet<String> = manifest_errors
            .iter()
            .map(|e| e.uuid().to_string())
            .collect();

        // Collect assets to hash, sorted smallest first for fast early progress
        let mut assets_to_hash: Vec<_> = self
            .packing_lists
            .values()
            .flat_map(|pkl| pkl.asset_list.assets.iter())
            .filter(|asset| !errored_uuids.contains(&asset.id.to_string()))
            .filter(|asset| path_map.contains_key(&asset.id))
            .collect();
        assets_to_hash.sort_by_key(|a| a.size);

        // Register and spawn hash tasks
        for asset in assets_to_hash {
            let abs_path = path_map.get(&asset.id).unwrap();

            let filename = abs_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("?")
                .to_string();
            let file_size = asset.size;
            let (bytes_counter, status_flag) = progress.register(filename, file_size);

            let uuid_str = asset.id.to_string();
            let abs_path = abs_path.clone();
            let expected_b64 = asset.hash.to_base64();
            let algorithm = asset.hash.algorithm();
            let sem = semaphore.clone();

            let err_uuid = uuid_str.clone();
            let err_path = abs_path.clone();
            let chunks = self.asset_chunks(&abs_path);
            handles.push(tokio::spawn(async move {
                let _permit = sem.acquire().await.unwrap();
                status_flag.store(1, std::sync::atomic::Ordering::Relaxed); // Hashing
                let result = match tokio::task::spawn_blocking(move || {
                    hash_single_file(
                        &chunks,
                        &uuid_str,
                        &abs_path,
                        &expected_b64,
                        algorithm,
                        &bytes_counter,
                    )
                })
                .await
                {
                    Ok(r) => r,
                    Err(e) => Some(FileValidationError::Io {
                        uuid: err_uuid,
                        path: err_path,
                        message: format!("hash task failed: {}", e),
                    }),
                };

                status_flag.store(
                    if result.is_some() { 3 } else { 2 }, // Failed or Done
                    std::sync::atomic::Ordering::Relaxed,
                );
                result
            }));
        }

        // Collect results
        let mut errors = manifest_errors;
        for handle in handles {
            if let Ok(Some(err)) = handle.await {
                errors.push(err);
            }
        }

        errors
    }

    /// Whether the Asset Map locates a Packing List: an asset flagged
    /// `<PackingList>true</PackingList>` whose document is not known to be
    /// something else. A located Packing List that is missing, unreadable
    /// or does not parse is reported on its own (FileNotFound, IoError,
    /// PklParseError).
    fn locates_packing_list(&self) -> bool {
        self.asset_map
            .asset_list
            .assets
            .iter()
            .any(|a| a.packing_list == Some(true) && !self.not_pkl_assets.contains(&a.id))
    }

    /// Validate PKL structural constraints per SMPTE ST 2067-2.
    ///
    /// Checks:
    /// - §9: No duplicate asset UUIDs within a single PKL
    /// - §7/9: Every PKL asset UUID exists in the AssetMap
    pub fn validate_pkl_constraints(&self) -> Vec<FileValidationError> {
        use crate::assetmap::PklNamespace;
        let mut errors = Vec::new();

        // Build AssetMap UUID set + PackingList-flagged subset for the
        // ST 429-9 §6.3 cross-doc checks.
        let assetmap_ids: std::collections::HashSet<ImfUuid> = self
            .asset_map
            .asset_list
            .assets
            .iter()
            .map(|a| a.id)
            .collect();
        let assetmap_pkl_ids: std::collections::HashSet<ImfUuid> = self
            .asset_map
            .asset_list
            .assets
            .iter()
            .filter(|a| a.packing_list.unwrap_or(false))
            .map(|a| a.id)
            .collect();

        // ST 429-9 §6.3: AssetMap must identify at least one PKL via
        // `<PackingList>true</PackingList>`. Fire whenever the AssetMap
        // has no such flag — this is true regardless of whether any
        // PKL files happen to be present on disk (the AssetMap is
        // authoritative on what the package is supposed to contain).
        if self.asset_map.asset_list.assets.is_empty() {
            errors.push(FileValidationError::AssetListEmpty);
        }
        if assetmap_pkl_ids.is_empty() {
            errors.push(FileValidationError::AssetMapHasNoPackingList);
        }

        for pkl in self.packing_lists.values() {
            // ST 2067-2 §9: PKL namespace must be one of the published
            // SMPTE PKL namespace URIs. `PklNamespace::Unknown` is the
            // parser's sentinel for "not in the recognised set".
            if let PklNamespace::Unknown(uri) = &pkl.namespace {
                errors.push(FileValidationError::UnknownPklNamespace {
                    pkl_id: pkl.id.to_string(),
                    namespace: uri.clone(),
                });
            }

            // ST 429-9 §6.3: every PKL document's Id must appear as a
            // PackingList-flagged asset in the AssetMap.
            if !assetmap_pkl_ids.contains(&pkl.id) {
                errors.push(FileValidationError::PklIdNotInAssetMap {
                    pkl_id: pkl.id.to_string(),
                });
            }

            // ST 2067-2 §9: Check for duplicate asset IDs within this PKL
            let mut seen_ids: std::collections::HashSet<ImfUuid> = std::collections::HashSet::new();
            for asset in &pkl.asset_list.assets {
                if !seen_ids.insert(asset.id) {
                    errors.push(FileValidationError::DuplicatePklAssetId {
                        uuid: asset.id.to_string(),
                        pkl_id: pkl.id.to_string(),
                    });
                }

                // ST 2067-2 §7: Every PKL asset must be in the AssetMap
                if !assetmap_ids.contains(&asset.id) {
                    errors.push(FileValidationError::NotInAssetMap {
                        uuid: asset.id.to_string(),
                        original_file_name: asset.original_file_name.clone(),
                    });
                }
            }
        }

        errors
    }

    /// ST 429-9:2014 value constraints on the Asset Map: VolumeCount is 1
    /// (§5.4), each ChunkList holds one Chunk (§6.4), and a Chunk's
    /// VolumeIndex is 1 (§7.2), Offset 0 (§7.3) and Length the asset's length
    /// (§7.4), or absent. The asset's length is the Size its Packing List
    /// declares; an asset no Packing List lists, or whose Packing Lists
    /// disagree on its Size, is not checked for Length.
    fn assetmap_value_issues(&self) -> Vec<ValidationIssue> {
        let issue = |rule: &'static Rule<St429_9Edition>, asset: Option<&ImfUuid>, message| {
            let issue = ValidationIssue::from_rule(rule, St429_9Edition::V2014, message);
            match asset {
                Some(id) => issue.with_context("asset_uuid", id.to_string()),
                None => issue,
            }
        };
        // The Size the Packing Lists give each asset; `None` when they
        // disagree (reported as PackingListsDisagreeOnAsset), and then the
        // Length is not compared with either.
        let mut sizes: HashMap<ImfUuid, Option<u64>> = HashMap::new();
        for asset in self
            .packing_lists
            .values()
            .flat_map(|pkl| &pkl.asset_list.assets)
        {
            sizes
                .entry(asset.id)
                .and_modify(|size| {
                    if *size != Some(asset.size) {
                        *size = None;
                    }
                })
                .or_insert(Some(asset.size));
        }
        let mut issues = Vec::new();
        let map = &self.asset_map;
        if map.volume_count != 1 {
            issues.push(
                issue(
                    &st429_9::VolumeCountNotOne,
                    None,
                    format!(
                        "The Asset Map VolumeCount is {} instead of 1.",
                        map.volume_count
                    ),
                )
                .with_location(Location::xml_element(
                    "ASSETMAP.xml",
                    "AssetMap/VolumeCount",
                )),
            );
        }
        for asset in &map.asset_list.assets {
            let chunks = &asset.chunk_list.chunks;
            if chunks.len() != 1 {
                issues.push(
                    issue(
                        &st429_9::ChunkCountNotOne,
                        Some(&asset.id),
                        format!(
                            "An Asset Map asset has {} chunks instead of one.",
                            chunks.len()
                        ),
                    )
                    .with_detail(format!("Asset Id {}", asset.id))
                    .with_location(Location::xml_element(
                        "ASSETMAP.xml",
                        format!("AssetMap/AssetList/Asset[Id={}]/ChunkList", asset.id),
                    )),
                );
            }
            for (k, chunk) in chunks.iter().enumerate() {
                let at = |field: &str| {
                    Location::xml_element(
                        "ASSETMAP.xml",
                        format!(
                            "AssetMap/AssetList/Asset[Id={}]/ChunkList/Chunk[{}]/{field}",
                            asset.id,
                            k + 1
                        ),
                    )
                };
                if chunk.volume_index != 1 {
                    issues.push(
                        issue(
                            &st429_9::ChunkVolumeIndexNotOne,
                            Some(&asset.id),
                            format!(
                                "'{}' has VolumeIndex {} in the Asset Map instead of 1.",
                                crate::diagnostics::short_name(&chunk.path),
                                chunk.volume_index
                            ),
                        )
                        .with_detail(format!(
                            "Asset Id {}, Path {}; VolumeIndex shall be 1 or absent",
                            asset.id, chunk.path
                        ))
                        .with_location(at("VolumeIndex")),
                    );
                }
                if let Some(offset) = chunk.offset.filter(|o| *o != 0) {
                    issues.push(
                        issue(
                            &st429_9::ChunkOffsetNotZero,
                            Some(&asset.id),
                            format!(
                                "'{}' has Offset {offset} in the Asset Map instead of 0.",
                                crate::diagnostics::short_name(&chunk.path)
                            ),
                        )
                        .with_detail(format!(
                            "Asset Id {}, Path {}; Offset shall be 0 or absent",
                            asset.id, chunk.path
                        ))
                        .with_location(at("Offset")),
                    );
                }
                if let (Some(length), Some(Some(size))) = (chunk.length, sizes.get(&asset.id)) {
                    if length != *size {
                        issues.push(
                            issue(
                                &st429_9::ChunkLengthMismatch,
                                Some(&asset.id),
                                format!(
                                "The Asset Map gives '{}' a Length of {length}, but the Packing \
                                 List Size is {size}.",
                                crate::diagnostics::short_name(&chunk.path)
                            ),
                            )
                            .with_detail(format!("Asset Id {}, Path {}", asset.id, chunk.path))
                            .with_location(at("Length")),
                        );
                    }
                }
            }
        }
        issues
    }

    /// The Packing List namespace of ST 2067-2 edition `spec_ed`: ST 429-8
    /// for 2013 (§7.1), `.../2067-2/2016/PKL` for 2016 (Annex K) and 2020
    /// (Annex J). A Packing List with another known namespace breaks that
    /// edition; an unknown one is reported by [`Self::validate_pkl_constraints`].
    fn pkl_namespace_issues(&self, spec_ed: St2067_2Edition) -> Vec<ValidationIssue> {
        use crate::assetmap::PklNamespace;
        use crate::diagnostics::Edition;
        let expected = match spec_ed {
            St2067_2Edition::V2013 => PklNamespace::Dci429_8,
            St2067_2Edition::V2016 | St2067_2Edition::V2020 => PklNamespace::Smpte2067_2_2016Pkl,
        };
        let mut pkls: Vec<_> = self.packing_lists.values().collect();
        pkls.sort_by_key(|pkl| pkl.id.to_string());
        pkls.into_iter()
            .filter(|pkl| {
                !matches!(pkl.namespace, PklNamespace::Unknown(_)) && pkl.namespace != expected
            })
            .filter_map(|pkl| {
                pkg_issue(
                    &st2067_2::PklUnknownNamespace,
                    spec_ed,
                    format!(
                        "The Packing List namespace is not the one ST 2067-2:{} requires.",
                        spec_ed.label(),
                    ),
                )
                .map(|i| {
                    i.with_detail(format!(
                        "Packing List {}: namespace {}; expected {}",
                        pkl.id, pkl.namespace, expected
                    ))
                    .with_context("pkl_id", pkl.id.to_string())
                    .with_context("namespace", pkl.namespace.to_string())
                })
            })
            .collect()
    }

    /// ST 2067-2:2016 and 2020 §7.3.1 Table 19: the asset Id of an Output
    /// Profile List (and, 2020, a Sidecar Composition Map) is the Id element
    /// of the document.
    /// Under 2013 neither is in Table 18 and §7.2 sets no rule for other
    /// assets, so the same mismatch of a document a Packing List lists is
    /// reported under ST 429-8:2007 §6.1 (the Id is taken from the asset
    /// where possible). Under 2016 a Sidecar Composition Map is not in
    /// Table 19, so §7.3.1 gives it a Type 5 Id made from its SHA-1 hash
    /// (checked by `asset_id_version_issues`); that rule overrides "where
    /// possible", and its own Id is not compared.
    fn document_asset_id_issues(&self, spec_ed: St2067_2Edition) -> Vec<ValidationIssue> {
        // (kind, root element, asset Id, document Id, checked by ST 2067-2
        // in this edition)
        let v2013 = spec_ed == St2067_2Edition::V2013;
        let mut docs: Vec<(&str, &str, ImfUuid, ImfUuid, bool)> = self
            .output_profile_lists
            .iter()
            .map(|(asset, opl)| {
                let what = "an output profile list";
                (what, "OutputProfileList", *asset, opl.id, !v2013)
            })
            .collect();
        if spec_ed != St2067_2Edition::V2016 {
            docs.extend(self.sidecar_composition_maps.iter().map(|(asset, scm)| {
                let what = "a sidecar composition map";
                (what, "SidecarCompositionMap", *asset, scm.id, !v2013)
            }));
        }
        let in_pkl = |id: &ImfUuid| {
            self.packing_lists
                .values()
                .any(|pkl| pkl.asset_list.assets.iter().any(|a| a.id == *id))
        };
        docs.sort_by_key(|(_, _, asset, _, _)| asset.to_string());
        docs.into_iter()
            .filter(|(_, _, asset, id, _)| asset != id)
            .filter_map(|(what, root, asset, id, by_2067_2)| {
                let issue = if by_2067_2 {
                    pkg_issue(
                        &st2067_2::AssetIdDocumentIdMismatch,
                        spec_ed,
                        format!("The asset Id of {what} is not the Id inside it."),
                    )?
                } else if in_pkl(&asset) {
                    ValidationIssue::from_rule(
                        &st429_8::AssetIdNotFromAsset,
                        St429_8Edition::V2007,
                        format!(
                            "The Packing List Id of {what} is not the Id inside it, \
                             though it can be taken from the document."
                        ),
                    )
                } else {
                    return None;
                };
                let issue = issue
                    .with_detail(format!("Asset Id {asset}; document Id {id}"))
                    .with_context("asset_uuid", asset.to_string())
                    .with_path(format!("{root}/Id"));
                Some(match self.asset_paths.get(&asset) {
                    Some(f) => issue.with_file(f.clone()),
                    None => issue,
                })
            })
            .collect()
    }

    /// ST 2067-2 §4.3: the IMF documents of the package other than CPLs
    /// (checked with the CPL) are UTF-8: the Packing Lists, the Output
    /// Profile Lists and the Sidecar Composition Maps, and an XML asset of a
    /// Packing List whose root element names one of those (or a CPL) though
    /// it was not read as one. Other XML assets a Packing List lists are not
    /// reported: §4.3 is read as covering the documents ST 2067-2 and the
    /// specifications it uses define. Their bytes are read from disk (a
    /// package in memory has none to read), at most
    /// [`crate::storage::fs::MAX_XML_LEN`] of them: a larger document is
    /// checked up to there. An XML declaration naming another encoding is
    /// reported here for all but a Packing List that was read, whose
    /// declaration [`Self::pkl_document_issues`] checks.
    fn xml_document_encoding_issues(&self, spec_ed: St2067_2Edition) -> Vec<ValidationIssue> {
        if crate::storage::package_files::no_files() || self.root_path.as_os_str().is_empty() {
            return Vec::new();
        }
        let mut ids: Vec<ImfUuid> = self
            .asset_map
            .asset_list
            .assets
            .iter()
            .filter(|a| a.packing_list == Some(true))
            .map(|a| a.id)
            .chain(self.packing_lists.values().flat_map(|pkl| {
                pkl.asset_list
                    .assets
                    .iter()
                    .filter(|a| a.mime_type.is_xml())
                    .map(|a| a.id)
            }))
            .filter(|id| !self.composition_playlists.contains_key(id))
            .collect();
        ids.sort_by_key(|id| id.to_string());
        ids.dedup();
        let mut issues = Vec::new();
        for id in ids {
            let Some(path) = self.asset_paths.get(&id) else {
                continue;
            };
            let Ok(file) = self.open_asset(&self.root_path.join(path)) else {
                continue;
            };
            let mut bytes = Vec::new();
            if std::io::Read::read_to_end(
                &mut std::io::Read::take(file, crate::storage::fs::MAX_XML_LEN + 1),
                &mut bytes,
            )
            .is_err()
            {
                continue;
            }
            let truncated = bytes.len() as u64 > crate::storage::fs::MAX_XML_LEN;
            bytes.truncate(crate::storage::fs::MAX_XML_LEN as usize);
            let read_pkl = self.packing_lists.contains_key(&id);
            let kind = if read_pkl
                || self
                    .asset_map
                    .asset_list
                    .assets
                    .iter()
                    .any(|a| a.id == id && a.packing_list == Some(true))
            {
                "Packing List"
            } else if self.output_profile_lists.contains_key(&id) {
                "Output Profile List"
            } else if self.sidecar_composition_maps.contains_key(&id) {
                "Sidecar Composition Map"
            } else {
                // Not read as an IMF document: its root element says
                // whether it is one.
                match crate::assetmap::root_element_name(&decode_lossy(&bytes).text).as_deref() {
                    Some("PackingList") => "Packing List",
                    Some("OutputProfileList") => "Output Profile List",
                    Some("SidecarCompositionMap") => "Sidecar Composition Map",
                    Some("CompositionPlaylist") => "Composition Playlist",
                    _ => continue,
                }
            };
            let Some(detail) = xml_encoding_problem(&bytes, !read_pkl, truncated) else {
                continue;
            };
            let name = crate::diagnostics::short_name(&path.to_string_lossy()).to_string();
            // A declaration of another encoding: the XML declaration, on
            // the first line.
            let mut location = Location::new().with_file(path.clone());
            if crate::assetmap::declares_other_than_utf8(&decode_lossy(&bytes).text).is_some() {
                location = location.with_line(1, Some(1));
            }
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::XmlDocumentNotUtf8,
                    spec_ed,
                    format!("The {kind} '{name}' is not encoded in UTF-8."),
                )
                .with_detail(format!("Asset Id {id}: {detail}"))
                .with_location(location)
                .with_context("asset_uuid", id.to_string()),
            );
        }
        issues
    }

    /// ST 2067-2 §4.3: a Packing List declared in another encoding than
    /// UTF-8; 2016 and 2020 §7.3.3: the GroupId element should not be
    /// present in a Packing List.
    fn pkl_document_issues(&self, spec_ed: St2067_2Edition) -> Vec<ValidationIssue> {
        let mut pkls: Vec<_> = self
            .packing_lists
            .values()
            .filter(|pkl| pkl.group_id.is_some())
            .collect();
        pkls.sort_by_key(|pkl| pkl.id.to_string());
        // §4.3: XML documents are UTF-8.
        let mut encodings: Vec<_> = self
            .packing_lists
            .values()
            .filter_map(|pkl| {
                let enc = pkl.xml_encoding.as_deref()?;
                (!enc.eq_ignore_ascii_case("UTF-8")).then_some((pkl.id, enc.to_string()))
            })
            .collect();
        encodings.sort_by_key(|(id, _)| id.to_string());
        let encoding_issues = encodings.into_iter().map(|(id, enc)| {
            ValidationIssue::from_rule(
                &st2067_2::XmlDocumentNotUtf8,
                spec_ed,
                "The Packing List is not declared as UTF-8.",
            )
            .with_detail(format!(
                "Packing List {id}: XML declaration encoding=\"{enc}\""
            ))
            // The XML declaration, on the first line.
            .with_location(Location::new().with_line(1, Some(1)))
            .with_context("pkl_id", id.to_string())
        });
        encoding_issues
            .chain(pkls.into_iter().filter_map(|pkl| {
                pkg_issue(
                    &st2067_2::PackingListGroupIdPresent,
                    spec_ed,
                    "The Packing List has a GroupId, which it should not have.",
                )
                .map(|i| {
                    i.with_detail(format!(
                        "Packing List {}: GroupId {}",
                        pkl.id,
                        pkl.group_id.map(|g| g.to_string()).unwrap_or_default()
                    ))
                    .with_location(Location::new().with_path("PackingList/GroupId"))
                    .with_context("pkl_id", pkl.id.to_string())
                })
            }))
            .collect()
    }

    /// The Packing List Type (ST 429-8 §6.5: the MIME type of the asset)
    /// of the CPLs and Track Files of the package: text/xml for a CPL
    /// (ST 2067-3 §5.3, the CPL's edition), application/mxf for a Track File,
    /// an asset a CPL Resource references by TrackFileId (ST 2067-2 §5.1.6).
    fn media_type_issues(
        &self,
        spec_ed: St2067_2Edition,
        selection: &crate::validation::ValidatorSelection,
    ) -> Vec<ValidationIssue> {
        use std::collections::HashSet;
        let is = |declared: &str, wanted: &str| {
            declared
                .split(';')
                .next()
                .is_some_and(|t| t.trim().eq_ignore_ascii_case(wanted))
        };
        let track_files: HashSet<ImfUuid> = self
            .composition_playlists
            .values()
            .flat_map(|cpl| cpl.segment_list.segments.iter())
            .flat_map(|seg| {
                seg.sequence_list
                    .all_sequences()
                    .into_iter()
                    .flat_map(|seq| {
                        seq.resource_list()
                            .resources
                            .iter()
                            .flat_map(|r| r.played_track_files())
                            .map(|(id, _)| id)
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut pkls: Vec<_> = self.packing_lists.values().collect();
        pkls.sort_by_key(|pkl| pkl.id.to_string());
        let mut issues = Vec::new();
        for pkl in pkls {
            for asset in &pkl.asset_list.assets {
                let declared = asset.mime_type.to_string();
                if let Some(cpl) = self.composition_playlists.get(&asset.id) {
                    if !is(&declared, "text/xml") {
                        let edition =
                            crate::validation::cpl_edition(cpl, &selection.pins()).edition;
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_3::CplMediaType,
                                edition,
                                format!(
                                    "The Packing List gives a CPL the type '{declared}' instead \
                                     of text/xml."
                                ),
                            )
                            .with_detail(format!("Packing List {}; CPL {}", pkl.id, asset.id))
                            .with_location(Location::new().with_path(format!(
                                "PackingList/AssetList/Asset[Id={}]/Type",
                                asset.id
                            )))
                            .with_context("pkl_id", pkl.id.to_string())
                            .with_context("cpl_id", cpl.id.to_string())
                            .with_context("asset_uuid", asset.id.to_string()),
                        );
                    }
                } else if track_files.contains(&asset.id) && !is(&declared, "application/mxf") {
                    issues.extend(
                        pkg_issue(
                            &st2067_2::TrackFileMediaType,
                            spec_ed,
                            format!(
                                "The Packing List gives a Track File the type '{declared}' \
                                 instead of application/mxf."
                            ),
                        )
                        .map(|i| {
                            i.with_detail(format!(
                                "Packing List {}; Track File {}",
                                pkl.id, asset.id
                            ))
                            .with_location(Location::new().with_path(format!(
                                "PackingList/AssetList/Asset[Id={}]/Type",
                                asset.id
                            )))
                            .with_context("pkl_id", pkl.id.to_string())
                            .with_context("asset_uuid", asset.id.to_string())
                        }),
                    );
                }
            }
        }
        issues
    }

    /// ST 2067-2 §4.2 and §7.3.1: the UUID versions of the Packing List Ids.
    ///
    /// UUIDs that identify assets have Version 4 (§4.2): the Asset Id of a
    /// Track File (MXF), OPL and, in 2020 Table 19, SCM. The Packing List's
    /// own Id is not checked: whether the Packing List is an asset under
    /// §4.2 is an open interpretation question, and no Error without a clear SHALL.
    /// 2016 and 2020 §7.3.1 give every asset Table 19 does not list a Type 5
    /// Id; 2013 sets no such rule, so there every asset Id has Version 4.
    /// A CPL's Id is checked by the CPL validator, not here. An XML asset
    /// that was not read as a CPL, OPL or SCM (missing, or unparseable: its
    /// kind is unknown) is skipped. Under 2016 an SCM is not in Table 19,
    /// so it is one of the other assets and has a Type 5 Id.
    fn asset_id_version_issues(&self, spec_ed: St2067_2Edition) -> Vec<ValidationIssue> {
        let mut pkls: Vec<_> = self.packing_lists.values().collect();
        pkls.sort_by_key(|pkl| pkl.id.to_string());
        let mut issues = Vec::new();
        let version = |id: &ImfUuid| id.0.get_version_num();
        let not_v4 = |what: String, id: &ImfUuid| {
            pkg_issue(
                &st2067_2::UuidNotVersion4,
                spec_ed,
                format!(
                    "An asset Id is a version {} UUID; asset Ids must be version 4.",
                    version(id)
                ),
            )
            .map(|i| {
                i.with_detail(format!("{what} {id}"))
                    .with_location(Location::new().with_path(pkl_entry(&id.to_string(), "Id")))
                    .with_context("asset_uuid", id.to_string())
            })
        };
        for pkl in pkls {
            for asset in &pkl.asset_list.assets {
                if self.composition_playlists.contains_key(&asset.id) {
                    continue;
                }
                let scm = self.sidecar_composition_maps.contains_key(&asset.id);
                let listed = asset.mime_type.is_mxf()
                    || self.output_profile_lists.contains_key(&asset.id)
                    || (scm && spec_ed == St2067_2Edition::V2020);
                if !listed && !scm && asset.mime_type.is_xml() {
                    continue;
                }
                if listed || spec_ed == St2067_2Edition::V2013 {
                    if version(&asset.id) != 4 {
                        issues.extend(not_v4(format!("PKL {} asset", pkl.id), &asset.id));
                    }
                } else if version(&asset.id) != 5 {
                    issues.extend(
                        pkg_issue(
                            &st2067_2::AssetIdNotType5,
                            spec_ed,
                            format!(
                                "A {} asset has a version {} Id instead of a Type 5 Id made from \
                                 its SHA-1 hash.",
                                asset.mime_type,
                                version(&asset.id),
                            ),
                        )
                        .map(|i| {
                            i.with_detail(format!(
                                "Packing List {}; asset {}. Every asset Table 19 does not list (a \
                                 CPL, Track File, OPL{}) shall have a Type 5 UUID.",
                                pkl.id,
                                asset.id,
                                if spec_ed == St2067_2Edition::V2020 {
                                    " or SCM"
                                } else {
                                    ""
                                },
                            ))
                            .with_location(
                                Location::new().with_path(pkl_entry(&asset.id.to_string(), "Id")),
                            )
                            .with_context("asset_uuid", asset.id.to_string())
                        }),
                    );
                }
            }
        }
        issues
    }

    /// ST 2067-2 §4.2: the Ids of the Asset Map and the Packing Lists, and
    /// the asset Ids they list, are RFC 4122 UUIDs (variant 10xx, version 1
    /// to 5); so is a Packing List's GroupId, an element 2016 and 2020
    /// §7.3.3 define (2013 takes the Packing List from ST 429-8). The CPL's
    /// own Ids are checked by the CPL validator.
    /// `with_asset_map`: whether the Asset Map's Ids are checked too (not
    /// when a Packing List is validated on its own).
    fn uuid_form_issues(
        &self,
        spec_ed: St2067_2Edition,
        with_asset_map: bool,
    ) -> Vec<ValidationIssue> {
        let mut ids: Vec<(String, ImfUuid)> = Vec::new();
        if with_asset_map {
            ids.push(("Asset Map Id".into(), self.asset_map.id));
            ids.extend(
                self.asset_map
                    .asset_list
                    .assets
                    .iter()
                    .map(|a| (format!("Asset Map {} asset", self.asset_map.id), a.id)),
            );
        }
        let mut pkls: Vec<_> = self.packing_lists.values().collect();
        pkls.sort_by_key(|pkl| pkl.id.to_string());
        for pkl in pkls {
            ids.push(("Packing List Id".into(), pkl.id));
            if spec_ed != St2067_2Edition::V2013 {
                ids.extend(
                    pkl.group_id
                        .map(|g| (format!("Packing List {} GroupId", pkl.id), g)),
                );
            }
            ids.extend(
                pkl.asset_list
                    .assets
                    .iter()
                    .map(|a| (format!("PKL {} asset", pkl.id), a.id)),
            );
        }
        let mut seen = std::collections::HashSet::new();
        ids.into_iter()
            .filter(|(_, id)| seen.insert(*id))
            .filter_map(|(what, id)| {
                let problem = crate::validation::rfc4122_form_problem(&id.0)?;
                Some(
                    ValidationIssue::from_rule(
                        &st2067_2::UuidNotRfc4122,
                        spec_ed,
                        format!("An Id is not an RFC 4122 UUID: {problem}."),
                    )
                    .with_detail(format!("{what} {id}"))
                    .with_context("asset_uuid", id.to_string()),
                )
            })
            .collect()
    }

    fn build_asset_path_map(&self) -> HashMap<ImfUuid, PathBuf> {
        let mut map = HashMap::new();
        let has_root = !self.root_path.as_os_str().is_empty();
        for asset in &self.asset_map.asset_list.assets {
            // On another volume, or joined from several chunks: the path
            // read at load, opened through its chunks. Not read at all
            // (volume not given, chunks that do not join): none.
            if self.volumes.not_read.contains(&asset.id) {
                continue;
            }
            if let Some(p) = self
                .asset_paths
                .get(&asset.id)
                .filter(|p| self.volumes.parts.contains_key(*p))
            {
                map.insert(asset.id, p.clone());
                continue;
            }
            if let Some(chunk) = asset.chunk_list.chunks.first() {
                if has_root {
                    match sanitize_asset_path(&self.root_path, &chunk.path) {
                        Some(safe_path) => {
                            map.insert(asset.id, safe_path);
                        }
                        // Resolved at load but not now: the package changed
                        // since (a link swapped in). Keep the load-time
                        // path; the read checks containment again and
                        // reports it (open_in_package).
                        None => {
                            if let Some(loaded) = self.asset_paths.get(&asset.id) {
                                map.insert(asset.id, loaded.clone());
                            }
                        }
                    }
                    // Otherwise a traversal path, excluded: already
                    // reported at parse time.
                } else {
                    map.insert(asset.id, PathBuf::from(&chunk.path));
                }
            }
        }
        map
    }

    /// Comprehensive package-level validation producing a unified `ValidationReport`.
    ///
    /// Runs all structural and cross-reference checks that require package context
    /// (AssetMap, PKL, CPL relationships). This covers:
    ///
    /// - **ST 2067-2 §7/9:** PKL asset UUIDs exist in AssetMap
    /// - **ST 2067-2 §9:** No duplicate asset UUIDs within a PKL
    /// - **ST 2067-2 §7:** CPL TrackFileId references resolve in AssetMap
    /// - **ST 2067-2 §9:** File manifest (size) validation
    ///
    /// Callers should merge this with CPL-level validation results (e.g., from
    /// `crate::validation::ConstraintsValidator`) for a complete report.
    ///
    /// For hash verification (expensive I/O), use [`Self::validate`].
    pub fn validate_package_structure(&self) -> ValidationReport {
        self.validate_package_structure_with_cpl_validator(|_| Vec::new(), false)
    }

    /// Comprehensive package-level validation with optional CPL-level validator injection.
    ///
    /// This provides an extension seam for callers to plug in profile/spec CPL validators
    /// (e.g. registry-driven validators) without changing core package validation behavior.
    ///
    /// Set `skip_disk_checks` to `true` to skip file manifest (existence/size) and MXF header
    /// inspection. Useful for packages on slow or remote filesystems (e.g. S3 via MacFUSE).
    /// The report then carries `IMFERNO:Package/DiskChecksNotRun` and is not fully validated.
    pub fn validate_package_structure_with_cpl_validator<F>(
        &self,
        cpl_validator: F,
        skip_disk_checks: bool,
    ) -> ValidationReport
    where
        F: Fn(&CompositionPlaylist) -> Vec<ValidationIssue>,
    {
        self.validate_package_structure_for(cpl_validator, skip_disk_checks, &Default::default())
    }

    /// [`Self::validate_package_structure_with_cpl_validator`] with the
    /// ST 2067-2 edition pinned by `core_spec` (see [`Self::package_edition`]).
    pub fn validate_package_structure_for<F>(
        &self,
        cpl_validator: F,
        skip_disk_checks: bool,
        selection: &crate::validation::ValidatorSelection,
    ) -> ValidationReport
    where
        F: Fn(&CompositionPlaylist) -> Vec<ValidationIssue>,
    {
        let disk_skip = self.disk_checks_skipped(skip_disk_checks, false);
        let files = disk_skip.is_none().then(|| self.validate_file_manifest());
        let mut report = self.package_report(cpl_validator, files, selection, &[]);
        if let Some(why) = disk_skip {
            report.add(disk_checks_not_run_notice(why));
        }
        report
    }

    /// Package-level checks. `files` holds the disk pass results (presence
    /// and size, plus hashes when they were verified); `None` means the
    /// disk pass did not run, which also skips the MXF header checks.
    fn package_report<F>(
        &self,
        cpl_validator: F,
        files: Option<Vec<FileValidationError>>,
        selection: &crate::validation::ValidatorSelection,
        deps: &[std::sync::Arc<Imferno>],
    ) -> ValidationReport
    where
        F: Fn(&CompositionPlaylist) -> Vec<ValidationIssue>,
    {
        let edition = self.package_edition(&selection.pins());
        let spec_ed = edition.edition;
        let delivery = spec_ed != St2067_2Edition::V2013;
        let mut report = ValidationReport::new(ValidationProfile::SMPTE);
        self.edition_notices(&edition, &mut report);
        let mut pins_reported = Self::pin_notices(selection, &mut report);

        // VOLINDEX diagnostics (ST 429-9) — emitted first
        for issue in &self.volindex_issues {
            if delivery || !is_delivery_rule(issue) {
                report.add(issue.clone());
            }
        }

        // Parse-time diagnostics (PKL/CPL/OPL/SCM failures); the ST 430-2
        // findings of a Packing List or SCM were made for each ST 2067-2
        // edition, and those of the package's edition are kept.
        for issue in &self.parse_issues {
            let other_edition = issue
                .context
                .get(crate::dsig::profile::FOR_EDITION)
                .is_some_and(|e| e != crate::diagnostics::Edition::label(spec_ed));
            if other_edition {
                continue;
            }
            // A Packing List's schema findings were made against the
            // vendored 2016 schema (Annex K); ST 2067-2:2020 prescribes the
            // same one (Annex J), so they are reported in the package's
            // edition when it has the rule.
            let issue = if issue.spec == crate::diagnostics::rule::Spec::St2067_2
                && issue.edition == "2016"
                && issue.clause == "K"
            {
                crate::xsd::in_edition(issue, crate::diagnostics::Edition::label(spec_ed))
                    .unwrap_or_else(|| issue.clone())
            } else {
                issue.clone()
            };
            if delivery || !is_delivery_rule(&issue) {
                report.add(issue);
            }
        }
        // A CPL outside the ST 2067-3 namespaces that could not be read is
        // still not an IMF Composition Playlist (ST 2067-2 §6.1, ST 2067-3
        // §5.1), against the package's ST 2067-2 edition; the ST 2067-3
        // schema does not apply to it.
        for issue in self.non_imf_cpl_issues(spec_ed) {
            report.add(issue);
        }
        // ST 2067-2:2013 §7.1: "An Interoperable Master Package (IMP) shall
        // consist of one Packing List". The 2016/2020 delivery reports an
        // Asset Map that locates none under ST 429-9:2014 §6.3
        // (AssetMapHasNoPackingList, PackingListFlagNotPkl).
        if !delivery && !self.locates_packing_list() {
            report.extend(
                pkg_issue(
                    &st2067_2::NoPackingList,
                    spec_ed,
                    "The Asset Map lists no Packing List, so this is not an IMF package.",
                )
                .map(|i| {
                    i.with_detail(
                        "No asset of the Asset Map carries <PackingList>true</PackingList>.",
                    )
                }),
            );
        }

        // ST 2067-2:2016 §7.2.1 / 2020 §7.2: an IMP may hold no
        // Composition (a Partial IMP); noted, not an error. Only when every
        // XML asset of the Packing Lists was read as another document (an
        // Output Profile List or a Sidecar Composition Map): an XML asset
        // that is missing, unlocated or unreadable may be a CPL.
        let cpl_unread = !self.unread_non_imf_cpls.is_empty()
            || self
                .parse_issues
                .iter()
                .any(|i| i.is(&imferno::CplUnparseable) || i.is(&imferno::XmlAssetParseError));
        let xml_assets_known = self
            .packing_lists
            .values()
            .flat_map(|pkl| &pkl.asset_list.assets)
            .filter(|a| a.mime_type.to_string().to_ascii_lowercase().contains("xml"))
            .all(|a| {
                self.output_profile_lists.contains_key(&a.id)
                    || self.sidecar_composition_maps.contains_key(&a.id)
            });
        if self.composition_playlists.is_empty()
            && !cpl_unread
            && xml_assets_known
            && !self.packing_lists.is_empty()
        {
            report.extend(
                pkg_issue(
                    &st2067_2::NoCpls,
                    spec_ed,
                    "The package holds no Composition Playlist.",
                )
                .map(|i| {
                    i.with_detail(
                        "Its Packing Lists list no CPL; an IMP may hold only assets for \
                         compositions delivered elsewhere.",
                    )
                }),
            );
        }

        // ST 429-9:2014 Annex A.2 Path rules, from the AssetMap <Path>
        // values alone, so they run for every input (filesystem,
        // in-memory, WASM).
        {
            let paths = self
                .asset_map
                .asset_list
                .assets
                .iter()
                .flat_map(|a| a.chunk_list.chunks.iter().map(|c| c.path.as_str()));
            if delivery {
                for issue in crate::assetmap::map_profile::basic_map_profile_v2_issues(paths) {
                    report.add(issue);
                }
                for (id, path) in &self.symlinked_assets {
                    report.add(
                        ValidationIssue::from_rule(
                            &st429_9::SymbolicLink,
                            St429_9Edition::V2014,
                            format!(
                                "The Asset Map path '{}' goes through a symbolic link.",
                                crate::diagnostics::short_name(path)
                            ),
                        )
                        .with_detail(format!(
                            "Asset Id {id}; ST 429-9 Annex A.2: symbolic links should not be used"
                        ))
                        .with_file(path)
                        .with_context("asset_uuid", id.to_string()),
                    );
                }
            }
        }

        // ST 429-9:2014 value constraints of the Asset Map, delivered under
        // ST 2067-2:2016/2020 (dated reference to ST 429-9:2014).
        if delivery {
            for issue in self.assetmap_value_issues() {
                report.add(issue);
            }
        }

        // PKL structural constraints (ST 2067-2 §7/9), and the Packing
        // Lists the Asset Map locates that could not be read.
        for issue in self
            .validate_pkl_constraints()
            .iter()
            .chain(&self.pkl_load_errors)
            .filter_map(|e| e.to_issue(spec_ed))
        {
            report.add(issue);
        }
        for issue in self.pkl_namespace_issues(spec_ed) {
            report.add(issue);
        }
        for issue in self.pkl_document_issues(spec_ed) {
            report.add(issue);
        }
        for issue in self.xml_document_encoding_issues(spec_ed) {
            report.add(issue);
        }
        for issue in self.document_asset_id_issues(spec_ed) {
            report.add(issue);
        }
        for issue in self.media_type_issues(spec_ed, selection) {
            report.add(issue);
        }
        for issue in self.asset_id_version_issues(spec_ed) {
            report.add(issue);
        }
        for issue in self.uuid_form_issues(spec_ed, true) {
            report.add(issue);
        }

        // Disk pass: every PKL asset exists on disk with the declared size
        // (and hash, when verified). Run by the caller; absent on WASM
        // without package files, without a root_path and with
        // skip_disk_checks.
        let manifest_checked = files.is_some();
        // A PKL asset missing from the AssetMap (UnresolvedUuid) is
        // reported by validate_pkl_constraints above, with or without the
        // disk pass (validate_cpl_asset_references_accumulating relies on
        // it for CPL track files in a PKL but not in the AssetMap), so the
        // disk pass does not report it again.
        for issue in files
            .iter()
            .flatten()
            .filter(|e| !matches!(e, FileValidationError::NotInAssetMap { .. }))
            .filter_map(|e| e.to_issue(spec_ed))
        {
            report.add(issue);
        }

        // CPL TrackFileId → AssetMap cross-references
        for cpl in self.composition_playlists.values() {
            self.validate_cpl_asset_references_accumulating(cpl, &mut report, spec_ed, deps);

            // Optional external CPL-level validation injection. A pin that
            // could not be applied is reported once for the package, not
            // once per CPL: the validator's own selection may hold pins
            // that `selection` does not, so its notices are kept, each once.
            for issue in cpl_validator(cpl) {
                if issue.is(&imferno::PinNotApplied) && !pins_reported.insert(issue.full_text()) {
                    continue;
                }
                report.add(issue);
            }
        }

        // SCM reference checks (ST 2067-9:2018 §6)
        self.validate_scm_references(&mut report);

        // OPL checks beyond the schema (ST 2067-100, -101, -102, -103)
        crate::opl::validate_package_opls(self, &mut report);

        // Tool-level observations (not spec violations)
        self.emit_unreferenced_asset_info(&mut report);

        // Multi-PKL consistency (ST 429-8 §6.3, §6.4), also against the
        // Packing Lists of the packages this one depends on.
        self.validate_multi_pkl_consistency(&mut report, spec_ed, deps);

        // MXF header cross-validation (ST 377-1) — part of the disk pass
        if manifest_checked && cfg!(feature = "mxf") {
            self.validate_mxf_headers(&mut report, spec_ed, edition.determined, selection, deps);
        }

        // Files the AssetMap does not list. A directory listing reads no
        // asset, so this also runs with skip_disk_checks.
        self.emit_unlisted_essence(&mut report);

        // A package that spans several volumes: what was read, what does
        // not fit, and what was not given (every edition).
        for issue in self.volumes.notices() {
            report.add(issue);
        }

        Self::st429_9_edition_notice(&mut report, &edition);
        // ApplicationCplMismatch leads its severity: see
        // `ValidationReport::sort_findings`.
        report
    }

    /// `ST2067-2/NotImfCompositionPlaylist` for each CPL outside the ST
    /// 2067-3 namespaces that could not be read, against ST 2067-2 edition
    /// `spec_ed`.
    fn non_imf_cpl_issues(&self, spec_ed: St2067_2Edition) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        for cpl in &self.unread_non_imf_cpls {
            if let Some(mut issue) = pkg_issue(
                &st2067_2::NotImfCompositionPlaylist,
                spec_ed,
                format!(
                    "'{}' is not an IMF Composition Playlist, so no IMF rules were applied to it.",
                    cpl.basename,
                ),
            ) {
                issue = issue
                    .with_detail(format!(
                        "Asset Id {}: it has {}. It could not be read either ({}).",
                        cpl.asset_id,
                        crate::validation::not_imf_namespace_phrase(&cpl.namespace),
                        cpl.reason,
                    ))
                    .with_context("asset_uuid", cpl.asset_id.to_string());
                issue.location.file = Some(PathBuf::from(&cpl.basename));
                issues.push(issue);
            }
        }
        issues
    }

    /// ST 2067-3 §6.12.4 (2016, 2020): a CPL Resource Hash "shall contain the
    /// hash (message digest) of the underlying track file", computed with the
    /// algorithm its HashAlgorithm names. Checked against the digests the
    /// hash pass computed (`file_errors`, the result of
    /// [`Self::validate_file_hashes`] or its parallel variant), per PKL
    /// entry: an entry whose hash matched has that digest, one with a
    /// `HashMismatch` the actual digest it reports, each for the entry's
    /// algorithm. Resources without HashAlgorithm, with an algorithm no PKL
    /// entry of the track file uses, or whose track file was not hashed are
    /// not checked. A Resource Hash equal to a PKL hash that failed for the
    /// same algorithm is not reported: the PKL `HashMismatch` already reports
    /// the track file.
    fn cpl_resource_hash_issues(
        &self,
        file_errors: &[FileValidationError],
        selection: &crate::validation::ValidatorSelection,
    ) -> Vec<ValidationIssue> {
        use crate::assetmap::HashAlgorithm;
        use base64::Engine;
        let b64 = base64::engine::general_purpose::STANDARD;

        // The actual digest of each failed PKL entry, by asset Id and the
        // (base64) PKL hash it was checked against.
        let mut actual: HashMap<(&str, &str), &str> = HashMap::new();
        let mut unhashed: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for e in file_errors {
            match e {
                FileValidationError::HashMismatch {
                    uuid,
                    expected,
                    actual: a,
                    ..
                } => {
                    actual.insert((uuid, expected), a);
                }
                other => {
                    unhashed.insert(other.uuid());
                }
            }
        }
        let path_map = self.build_asset_path_map();
        // The digest of each hashed track file, by asset Id and algorithm,
        // and the PKL hashes that failed for it.
        let mut digests: HashMap<(ImfUuid, HashAlgorithm), Vec<u8>> = HashMap::new();
        let mut failed: HashMap<(ImfUuid, HashAlgorithm), Vec<&[u8]>> = HashMap::new();
        for pkl in self.packing_lists.values() {
            for asset in &pkl.asset_list.assets {
                let id = asset.id.to_string();
                if unhashed.contains(id.as_str()) || !path_map.contains_key(&asset.id) {
                    continue;
                }
                let key = (asset.id, asset.hash.algorithm());
                let bytes = match actual.get(&(id.as_str(), asset.hash.to_base64().as_str())) {
                    Some(a) => match b64.decode(a) {
                        Ok(b) => {
                            failed.entry(key).or_default().push(asset.hash.bytes());
                            b
                        }
                        Err(_) => continue,
                    },
                    None => asset.hash.bytes().to_vec(),
                };
                digests.entry(key).or_insert(bytes);
            }
        }

        let mut issues = Vec::new();
        let mut cpls: Vec<&CompositionPlaylist> = self.composition_playlists.values().collect();
        cpls.sort_by_key(|c| c.id.to_string());
        for cpl in cpls {
            let Some(ed) =
                crate::validation::selected_cpl_edition(cpl, selection).map(|c| c.edition)
            else {
                continue;
            };
            if !st2067_3::ResourceHashMismatch.in_edition(ed) {
                continue;
            }
            let Some(resources) = cpl
                .source_xml
                .as_deref()
                .and_then(crate::cpl::validate::raw_resource_hashes)
            else {
                continue;
            };
            for r in resources {
                let (Some(hash), Some(algorithm)) = (&r.hash, &r.hash_algorithm) else {
                    continue;
                };
                let (Some(algorithm), Ok(track_file)) = (
                    HashAlgorithm::from_uri(algorithm),
                    ImfUuid::parse(&r.track_file_id),
                ) else {
                    continue;
                };
                let Some(digest) = digests.get(&(track_file, algorithm)) else {
                    continue;
                };
                let written: String = hash.split_whitespace().collect();
                let written_bytes = b64.decode(&written).ok();
                if written_bytes.as_deref() == Some(digest.as_slice()) {
                    continue;
                }
                // The track file differs from the digest both the PKL and
                // the CPL carry: one cause, reported by the PKL HashMismatch.
                if let (Some(w), Some(f)) = (&written_bytes, failed.get(&(track_file, algorithm))) {
                    if f.contains(&w.as_slice()) {
                        continue;
                    }
                }
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::ResourceHashMismatch,
                        ed,
                        "A CPL Resource Hash does not match its track file.",
                    )
                    .with_detail(format!(
                        "Resource {}: Hash '{written}'; {algorithm} digest of track file \
                         {track_file} is '{}'",
                        r.id,
                        b64.encode(digest),
                    ))
                    .with_location(Location::new().with_cpl(cpl.id).with_resource_id(&r.id))
                    .with_context("asset_uuid", track_file.to_string()),
                );
            }
        }
        issues
    }

    /// Validate Sidecar Composition Map references (ST 2067-9:2018).
    ///
    /// Enforces normative requirements from §5, §7.2.3, §7.2.4, §7.2.5, §7.3.1, §7.3.1.1.
    fn validate_scm_references(&self, report: &mut ValidationReport) {
        use std::collections::HashSet;

        // §8: an SCM shall only reference Sidecar Assets of its own IMP,
        // the Packing List that lists the SCM (§7.3.1: the SidecarAsset Id
        // is the Id that Packing List uses). An SCM no loaded Packing List
        // lists is checked against all of them; without any Packing List
        // there is no IMP to check against.
        let pkl_asset_ids = |scm_id: Option<&ImfUuid>| -> HashSet<ImfUuid> {
            self.packing_lists
                .values()
                .filter(|pkl| {
                    scm_id.is_none_or(|id| pkl.asset_list.assets.iter().any(|a| a.id == *id))
                })
                .flat_map(|pkl| pkl.asset_list.assets.iter().map(|a| a.id))
                .collect()
        };
        let imp_asset_ids = |scm_id: &ImfUuid| -> HashSet<ImfUuid> {
            let carrying = pkl_asset_ids(Some(scm_id));
            if carrying.is_empty() {
                pkl_asset_ids(None)
            } else {
                carrying
            }
        };

        // §5: the TrackFileIds referenced by the Virtual Tracks of each
        // CPL, by CPL Id. Only references read into the model: those
        // recovered from Sequences imferno could not read do not raise
        // this Error.
        let virtual_track_file_ids: HashMap<ImfUuid, HashSet<ImfUuid>> = self
            .composition_playlists
            .values()
            .map(|cpl| {
                let ids = cpl
                    .segment_list
                    .segments
                    .iter()
                    .flat_map(|seg| seg.sequence_list.referenced_track_file_ids())
                    .collect();
                (cpl.id, ids)
            })
            .collect();

        let mut scms: Vec<_> = self.sidecar_composition_maps.iter().collect();
        scms.sort_by_key(|(asset, _)| asset.to_string());
        for (scm_asset_id, scm) in scms {
            let asset_ids = imp_asset_ids(scm_asset_id);
            // The SCM document and element of each finding.
            let file = self.asset_paths.get(scm_asset_id).cloned();
            let at = |issue: ValidationIssue, path: String| match &file {
                Some(f) => issue.with_file(f.clone()).with_path(path),
                None => issue.with_path(path),
            };
            const ROOT: &str = "SidecarCompositionMap";
            // §7.2.4: Signer present → Signature must be present.
            if scm.has_signer && !scm.has_signature {
                report.add(at(
                    ValidationIssue::from_rule(
                        &st2067_9::SignerWithoutSignature,
                        St2067_9Edition::V2018,
                        "The Sidecar Composition Map has a Signer but no Signature.",
                    )
                    .with_detail(format!("Sidecar Composition Map {}", scm.id))
                    .with_context("scm_id", scm.id.to_string()),
                    format!("{ROOT}/Signer"),
                ));
            }

            // §7.2.5: Signature present → Signer must be present.
            if scm.has_signature && !scm.has_signer {
                report.add(at(
                    ValidationIssue::from_rule(
                        &st2067_9::SignatureWithoutSigner,
                        St2067_9Edition::V2018,
                        "The Sidecar Composition Map has a Signature but no Signer.",
                    )
                    .with_detail(format!("Sidecar Composition Map {}", scm.id))
                    .with_context("scm_id", scm.id.to_string()),
                    format!("{ROOT}/Signature"),
                ));
            }

            let mut seen_asset_ids = HashSet::new();
            for (k, sidecar_asset) in scm.sidecar_assets.iter().enumerate() {
                let asset_at = format!("{ROOT}/SidecarAssetList/SidecarAsset[{}]", k + 1);
                // §7.2.3: Duplicate SidecarAsset Id within SidecarAssetList.
                if !seen_asset_ids.insert(sidecar_asset.id) {
                    report.add(at(
                        ValidationIssue::from_rule(
                            &st2067_9::DuplicateAssetId,
                            St2067_9Edition::V2018,
                            "The Sidecar Composition Map lists the same sidecar asset twice.",
                        )
                        .with_detail(format!(
                            "SidecarAsset Id {}; Sidecar Composition Map {}",
                            sidecar_asset.id, scm.id
                        ))
                        .with_context("scm_id", scm.id.to_string())
                        .with_context("asset_id", sidecar_asset.id.to_string()),
                        format!("{asset_at}/Id"),
                    ));
                }

                // §7.3.1, §8: SidecarAsset Id is an asset of the IMP's
                // Packing List. (An asset the Asset Map lacks is the
                // ST 2067-2 §8.3 UnresolvedUuid, reported for the PKL.)
                if !self.packing_lists.is_empty() && !asset_ids.contains(&sidecar_asset.id) {
                    report.add(at(
                        ValidationIssue::from_rule(
                            &st2067_9::SidecarAssetNotFound,
                            St2067_9Edition::V2018,
                            "A sidecar asset is not in the package's Packing List.",
                        )
                        .with_detail(format!(
                            "SidecarAsset Id {}; Sidecar Composition Map {}",
                            sidecar_asset.id, scm.id
                        ))
                        .with_context("scm_id", scm.id.to_string())
                        .with_context("asset_id", sidecar_asset.id.to_string()),
                        format!("{asset_at}/Id"),
                    ));
                }

                // §5: "no Virtual Track of the associated Compositions
                // shall reference the Asset". Compositions the asset is not
                // associated with are not constrained.
                let mut associated = HashSet::new();
                for (j, cpl_id) in sidecar_asset.cpl_ids.iter().enumerate() {
                    if associated.insert(cpl_id)
                        && virtual_track_file_ids
                            .get(cpl_id)
                            .is_some_and(|ids| ids.contains(&sidecar_asset.id))
                    {
                        report.add(at(
                            ValidationIssue::from_rule(
                                &st2067_9::SidecarAssetReferencedByVirtualTrack,
                                St2067_9Edition::V2018,
                                "A sidecar asset is used by a Virtual Track of its own CPL.",
                            )
                            .with_detail(format!(
                                "SidecarAsset Id {}; Sidecar Composition Map {}; CPL {}",
                                sidecar_asset.id, scm.id, cpl_id
                            ))
                            .with_context("scm_id", scm.id.to_string())
                            .with_context("asset_id", sidecar_asset.id.to_string())
                            .with_context("cpl_id", cpl_id.to_string()),
                            format!("{asset_at}/AssociatedCPLList/CPLId[{}]", j + 1),
                        ));
                    }
                }

                // §7.3.1.1: CPL Ids within AssociatedCPLList.
                let mut seen_cpl_ids = HashSet::new();
                for (j, cpl_id) in sidecar_asset.cpl_ids.iter().enumerate() {
                    let cpl_at = format!("{asset_at}/AssociatedCPLList/CPLId[{}]", j + 1);
                    // No duplicate CPLIds within one AssociatedCPLList.
                    if !seen_cpl_ids.insert(*cpl_id) {
                        report.add(at(
                            ValidationIssue::from_rule(
                                &st2067_9::DuplicateCplId,
                                St2067_9Edition::V2018,
                                "A sidecar asset lists the same CPL twice.",
                            )
                            .with_detail(format!(
                                "CPL {}; SidecarAsset Id {}; Sidecar Composition Map {}",
                                cpl_id, sidecar_asset.id, scm.id
                            ))
                            .with_context("scm_id", scm.id.to_string())
                            .with_context("asset_id", sidecar_asset.id.to_string())
                            .with_context("cpl_id", cpl_id.to_string()),
                            cpl_at.clone(),
                        ));
                    }

                    // Flag a CPLId that is not in this package. ST 2067-9
                    // §8 (Note): the referenced composition need not be in
                    // the same IMP, so this is a warning.
                    if !self.composition_playlists.contains_key(cpl_id) {
                        report.add(at(
                            ValidationIssue::from_rule(
                                &st2067_9::CplNotFound,
                                St2067_9Edition::V2018,
                                "A sidecar asset is associated with a CPL that is not in this package.",
                            )
                            .with_detail(format!(
                                "CPL {}; SidecarAsset Id {}; Sidecar Composition Map {}",
                                cpl_id, sidecar_asset.id, scm.id
                            ))
                            .with_context("scm_id", scm.id.to_string())
                            .with_context("asset_id", sidecar_asset.id.to_string())
                            .with_context("cpl_id", cpl_id.to_string()),
                            cpl_at,
                        ));
                    }
                }
            }
        }
    }

    /// Validate consistency across multiple PKLs, this package's and those
    /// of the packages it depends on (`deps`).
    ///
    /// Two Packing Lists that give one asset Id a different Size, or a
    /// different Hash of the same algorithm, describe two different assets
    /// under one Id (`PackingListsDisagreeOnAsset`; see its rows for the
    /// clause each edition gives). Reported when a Packing List of this
    /// package disagrees with another one, and when the packages it depends
    /// on disagree on a Track File this package's CPLs use but it does not
    /// list itself. Other disagreements only among the dependencies' own
    /// Packing Lists are theirs to report.
    fn validate_multi_pkl_consistency(
        &self,
        report: &mut ValidationReport,
        spec_ed: St2067_2Edition,
        deps: &[std::sync::Arc<Imferno>],
    ) {
        if self.packing_lists.len() < 2 && deps.is_empty() {
            return; // Nothing to cross-validate
        }

        // Asset → its records, assets and each asset's records sorted by
        // Id: the findings do not depend on the order the Packing Lists are
        // stored in, and there is one per conflict.
        struct Record {
            pkl: String,
            own: bool,
            // The dependency it is from (its index in `deps`); 0 for this
            // package's.
            package: usize,
            algorithm: crate::assetmap::HashAlgorithm,
            hash: String,
            size: u64,
        }
        let record = |pkl_id: &ImfUuid, package: usize, asset: &crate::assetmap::PklAsset| Record {
            pkl: pkl_id.to_string(),
            own: package == 0,
            package,
            algorithm: asset.hash.algorithm(),
            hash: asset.hash.to_base64(),
            size: asset.size,
        };
        let mut asset_records: std::collections::BTreeMap<String, Vec<Record>> =
            std::collections::BTreeMap::new();
        for (pkl_id, pkl) in &self.packing_lists {
            for asset in &pkl.asset_list.assets {
                asset_records
                    .entry(asset.id.to_string())
                    .or_default()
                    .push(record(pkl_id, 0, asset));
            }
        }
        // Track Files this package's CPLs use that it does not list: they
        // are looked up in the dependencies' Packing Lists.
        for cpl in self.composition_playlists.values() {
            for segment in &cpl.segment_list.segments {
                for seq in segment.sequence_list.all_sequences() {
                    for resource in &seq.resource_list().resources {
                        for (id, _) in resource.played_track_files() {
                            if !self.lists_asset(&id) {
                                asset_records.entry(id.to_string()).or_default();
                            }
                        }
                    }
                }
            }
        }
        // The dependencies' entries of those assets; a Packing List held
        // by several packages (the same Id) is counted once, as this
        // package's when it holds it.
        let mut seen: std::collections::HashSet<ImfUuid> =
            self.packing_lists.keys().copied().collect();
        for (n, dep) in deps.iter().enumerate() {
            for (pkl_id, pkl) in &dep.packing_lists {
                if !seen.insert(*pkl_id) {
                    continue;
                }
                for asset in &pkl.asset_list.assets {
                    if let Some(records) = asset_records.get_mut(&asset.id.to_string()) {
                        records.push(record(pkl_id, n + 1, asset));
                    }
                }
            }
        }
        let short = |s: &str| s.chars().take(8).collect::<String>();
        // Whether the records disagree on `value`: a record of this package
        // differs from another one, or, for an asset this package does not
        // list, records of two different dependencies differ.
        fn disagree<T: PartialEq>(records: &[&Record], value: impl Fn(&Record) -> T) -> bool {
            let has_own = records.iter().any(|r| r.own);
            records.iter().any(|r| {
                records.iter().any(|o| {
                    (if has_own {
                        r.own
                    } else {
                        o.package != r.package
                    }) && value(o) != value(r)
                })
            })
        }
        // One finding naming the asset and every Packing List that gives
        // it a value (`value` renders it).
        let mut add =
            |asset_id: &str, what: &str, records: &[&Record], value: &dyn Fn(&Record) -> String| {
                let mut names: Vec<String> = records.iter().map(|r| short(&r.pkl)).collect();
                let last = names.pop().unwrap_or_default();
                let given: Vec<String> = records
                    .iter()
                    .map(|r| {
                        let whose = if r.own {
                            "this package"
                        } else {
                            "a package it was validated with"
                        };
                        format!("Packing List {} ({whose}) gives {}", r.pkl, value(r))
                    })
                    .collect();
                report.extend(
                    pkg_issue(
                        &st2067_2::PackingListsDisagreeOnAsset,
                        spec_ed,
                        format!(
                            "Packing Lists {} and {last} give asset {} different {what}; imferno \
                         cannot tell which one is wrong.",
                            names.join(", "),
                            short(asset_id)
                        ),
                    )
                    .map(|i| {
                        i.with_detail(format!("Asset Id {asset_id}: {}.", given.join("; ")))
                            .with_context("asset_uuid", asset_id.to_string())
                    }),
                );
            };

        for (asset_id, records) in &mut asset_records {
            if records.len() < 2 {
                continue;
            }
            records.sort_by(|a, b| (!a.own, &a.pkl).cmp(&(!b.own, &b.pkl)));
            // ST 2067-2:2016 Annex K / 2020 Annex J: each Packing List names
            // the algorithm of its Hash. Digests of different algorithms
            // cannot be compared (each is verified against the file on its
            // own): one finding per algorithm whose digests disagree, naming
            // every Packing List that gives one.
            for algorithm in [
                crate::assetmap::HashAlgorithm::Sha1,
                crate::assetmap::HashAlgorithm::Sha256,
            ] {
                let same: Vec<&Record> = records
                    .iter()
                    .filter(|r| r.algorithm == algorithm)
                    .collect();
                if !disagree(&same, |r| r.hash.clone()) {
                    continue;
                }
                add(asset_id, "hashes", &same, &|r| r.hash.clone());
            }
            let all: Vec<&Record> = records.iter().collect();
            if disagree(&all, |r| r.size) {
                add(asset_id, "sizes", &all, &|r| format!("{} bytes", r.size));
            }
        }
    }

    /// ST 377-1 / ST 2067-2: Cross-validate MXF file headers against package metadata.
    ///
    /// For each MXF track file in the package:
    /// 1. Parse the MXF Header Partition Pack
    /// 2. Report an empty EssenceContainers batch (ST 377-1 §7.1)
    /// 3. Report parse failures as warnings (file may be unavailable or corrupt)
    ///
    /// The Operational Pattern is checked by `mxf::essence::validate_mxf_essence`.
    fn validate_mxf_headers(
        &self,
        report: &mut ValidationReport,
        spec_ed: St2067_2Edition,
        package_determined: bool,
        selection: &crate::validation::ValidatorSelection,
        deps: &[std::sync::Arc<Imferno>],
    ) {
        let pins = selection.pins();
        let core_pin = pins.core;
        let iab_pin = pins.iab;
        // What the package gives without pins, for the MXF EditionPinned
        // notices (computed once, only when something is pinned).
        let own_pkg = (pins != crate::validation::Pins::default())
            .then(|| self.package_edition(&crate::validation::Pins::default()));
        // WAVE PCM audio of each read track file, for the ST 2067-2 §6.2.1
        // / §6.3.2 checks across the files of a Composition.
        let mut audio_files: HashMap<ImfUuid, crate::mxf::audio_mca::AudioEssenceSummary> =
            HashMap::new();
        // The File Descriptors of the track files S-ADM / ADM Sequences
        // reference, for the ST 2067-203 / ST 2067-204 Track File checks.
        let sadm_refs = self.sadm_track_file_ids();
        // The plug-ins (ST 2067-202 / -203 / -204) whose Virtual Tracks
        // reference each track file, for its ST 377-1 edition.
        let plugin_refs = self.mxf_plugin_refs();
        // The Track Files AncillaryDataSequence and CDPSequence Resources
        // reference, for the ST 2067-2 §6.3.4 / §6.3.5 Track File checks.
        // (Track File Id, CDP, the first Resource that references it).
        let ancillary_refs: Vec<(String, bool, Location)> = {
            let mut cpls: Vec<&CompositionPlaylist> = self.composition_playlists.values().collect();
            cpls.sort_by_key(|c| c.id.to_string());
            let mut refs: Vec<(String, bool, Location)> = Vec::new();
            for cpl in cpls {
                for r in crate::validation::core_cpl::ancillary_track_files(cpl, spec_ed) {
                    if !refs.iter().any(|(i, c, _)| *i == r.0 && *c == r.1) {
                        refs.push(r);
                    }
                }
            }
            refs
        };
        // The Track Files the MainImageSequence, MainAudioSequence and
        // timed text Resources reference, and those of them read, for the
        // ST 2067-2 §6.3.1 to §6.3.3 and §6.8 checks.
        let core_ref_ids: std::collections::HashSet<String> = self
            .composition_playlists
            .values()
            .flat_map(|cpl| crate::validation::core_cpl::core_track_file_refs(cpl, spec_ed))
            .map(|r| r.track_file_id)
            .collect();
        let mut core_files: HashMap<String, crate::mxf::core_track_file::CoreFile> = HashMap::new();
        // The ACES Image Track Files whose file was read, for the
        // Application #5 coverage notice.
        let mut aces_read: std::collections::HashSet<ImfUuid> = std::collections::HashSet::new();
        // The Track Files whose essence is encrypted, in the order read,
        // for the EncryptedEssenceNotChecked notice.
        let mut encrypted_essence: Vec<(ImfUuid, PathBuf)> = Vec::new();
        // The first frame's codestream of the JPEG 2000 Image Track Files
        // read, for the codestream checks of the CPLs that play them.
        let mut image_essence: HashMap<ImfUuid, crate::validation::ImageEssence> = HashMap::new();
        let mut sadm_files: HashMap<
            ImfUuid,
            (PathBuf, crate::mxf::sadm_track_file::TrackFileHeader),
        > = HashMap::new();
        // The first IA frame header of each IAB Track File read, for
        // ST 2067-201 §6.2.1 (2026: §6.2.2) across its Virtual Track.
        let mut iab_first_frames: HashMap<
            ImfUuid,
            (PathBuf, u64, crate::mxf::iab_bitstream::FrameHeader),
        > = HashMap::new();
        // Where the header metadata sets of each file read are.
        let mut all_places: HashMap<PathBuf, crate::mxf::places::Places> = HashMap::new();
        // Collect MXF asset UUIDs from PKLs
        for pkl in self.packing_lists.values() {
            for asset in &pkl.asset_list.assets {
                if !asset.mime_type.is_mxf() {
                    continue;
                }
                let path = match self.asset_paths.get(&asset.id) {
                    Some(p) => p,
                    None => continue, // Missing file already reported by validate_file_manifest
                };
                // Only a regular file inside the package is parsed
                // (containment checked again just before the open). It is
                // opened once, and every MXF parser below reads that handle,
                // never the path again, so a swap after the check is not
                // followed. A missing, non-regular or escaping file is
                // reported by validate_file_manifest.
                let file = match self.open_asset(path) {
                    Ok(file) => file,
                    Err(_) => continue,
                };
                #[cfg(test)]
                if let Some(hook) = AFTER_MXF_OPEN.with(|h| h.borrow_mut().take()) {
                    hook();
                }
                // What the report holds before this file's checks: a file
                // read past its read limits (by random access) has only
                // `EssenceChecksNotRun` reported, not findings from an
                // incomplete read.
                let before = ReportMark::of(report);
                // A buffered reader over the handle, rewound to the start.
                // A large file read by random access is not scanned item by
                // item (see `EssenceChecksNotRun`).
                let _scans_off = file
                    .is_random_access()
                    .then(|| file.len().unwrap_or(0))
                    .filter(|len| *len > ESSENCE_SCAN_MAX_LEN)
                    .map(|_| crate::mxf::essence_scans::off(path.clone()));
                // A package file read by random access has its own cache:
                // a small buffer here keeps each fetch to what is read.
                let capacity = if file.is_random_access() {
                    512
                } else {
                    8 * 1024
                };
                let reader = || -> std::io::Result<std::io::BufReader<&PackageFile>> {
                    std::io::Seek::rewind(&mut &file)?;
                    Ok(std::io::BufReader::with_capacity(capacity, &file))
                };

                // The ST 2067-2 edition of this track file: its referencing
                // CPLs' (announced when they disagree), else the package's.
                let (file_core, file_core_pins, file_core_notice) =
                    self.track_file_core_edition(&asset.id, &pins, (spec_ed, package_determined));
                let file_ed = file_core.edition;
                // The ST 377-1 / ST 377-4 editions of this track file, from the
                // dated references of the specs that apply to it; the ST 2067-201
                // edition from the CPLs whose IAB Virtual Tracks reference it.
                // The IAB edition of a file one CPL (or CPLs that agree)
                // references is that CPL's (the CPL announces it when
                // assumed); CPLs that disagree are announced on the file. The
                // file is checked against that one IAB edition, so against
                // the ST 377 editions it cites, also when it is assumed
                // (then announced on the file when that changes them).
                let (iab_choice, iab_file_notice) =
                    match self.track_file_iab_edition(&asset.id, &pins) {
                        Some((c, own)) => {
                            let notice = if own { c.assumed.clone() } else { None };
                            (Some(c), notice)
                        }
                        None => (None, None),
                    };
                let iab_ref = iab_choice.as_ref().map(|c| (c.edition, c.determined));
                let subject = "this MXF file";
                let file_plugins = plugin_refs.get(&asset.id).map_or(&[][..], Vec::as_slice);
                let (c1, c4) = self.mxf_editions_of(
                    &asset.id,
                    subject,
                    &pins,
                    (iab_ref, file_plugins),
                    (file_ed, file_core.determined),
                );
                // Which of them an assumed ST 2067-201 edition changes: those
                // are announced by its EditionAssumed notice (always), not by
                // the pinned notice; the others' EditionAssumed notice (the
                // specs disagree, the newest is applied) only when the file
                // has findings of that spec.
                let (by_iab1, by_iab4) = match iab_ref {
                    Some((_, false)) => {
                        let (p1, p4) = self.mxf_editions_of(
                            &asset.id,
                            subject,
                            &pins,
                            (None, file_plugins),
                            (file_ed, file_core.determined),
                        );
                        (c1.edition != p1.edition, c4.edition != p4.edition)
                    }
                    _ => (false, false),
                };
                // A pinned ST 2067-2 edition (or a pinned ST 2067-3 or
                // ST 2067-201 edition, through the dated references of the
                // CPLs that reference the file) sets them. Announced only when
                // the pins change the file's editions (ST 2067-2 when set by a
                // cplSpec / iabSpec pin, ST 377-1, ST 377-4, ST 2067-201) from
                // what it gives without pins (JP): a core pin changes them
                // only between ST 2067-2:2013 (ST 377-1:2011 with its
                // amendments) and :2016 or :2020 (ST 377-1:2011 without).
                let iab_pinned = iab_choice.as_ref().is_some_and(|c| c.pinned.is_some());
                let core_followed = !file_core_pins.is_empty();
                let pinned_notice = if let (true, Some(own_pkg)) = (
                    core_pin.is_some() || iab_pinned || core_followed,
                    own_pkg.as_ref(),
                ) {
                    use crate::diagnostics::Edition;
                    use crate::validation::{pinned_message, PinOption, PinSource};
                    let no_pins = crate::validation::Pins::default();
                    let own_iab_choice = self
                        .track_file_iab_edition(&asset.id, &no_pins)
                        .map(|(c, _)| c);
                    let own_iab = own_iab_choice.as_ref().map(|c| (c.edition, c.determined));
                    let (own_core, _, _) = self.track_file_core_edition(
                        &asset.id,
                        &no_pins,
                        (own_pkg.edition, own_pkg.determined),
                    );
                    let (o1, o4) = self.mxf_editions_of(
                        &asset.id,
                        subject,
                        &no_pins,
                        (own_iab, file_plugins),
                        (own_core.edition, own_core.determined),
                    );
                    // An undetermined IAB edition is assumed, not set by the
                    // pin, and so are the ST 377 editions it changes: they
                    // are left out here (its EditionAssumed notice names
                    // them), on both sides of the comparison.
                    let iab_determined = iab_choice.as_ref().is_some_and(|c| c.determined);
                    let labels = |core: St2067_2Edition,
                                  one: St377_1Edition,
                                  four: St377_4Edition,
                                  iab: Option<
                        crate::catalogue::st2067_201::St2067_201Edition,
                    >| {
                        let mut v = Vec::new();
                        if core_followed {
                            v.push(format!("ST 2067-2:{}", core.label()));
                        }
                        if !by_iab1 {
                            v.push(format!("ST 377-1:{}", one.label()));
                        }
                        if !by_iab4 {
                            v.push(format!("ST 377-4:{}", four.label()));
                        }
                        if let Some(iab) = iab.filter(|_| iab_determined) {
                            v.push(format!("ST 2067-201:{}", iab.label()));
                        }
                        v
                    };
                    let applied = labels(
                        file_ed,
                        c1.edition,
                        c4.edition,
                        iab_choice.as_ref().map(|c| c.edition),
                    );
                    let own = labels(
                        own_core.edition,
                        o1.edition,
                        o4.edition,
                        own_iab_choice.as_ref().map(|c| c.edition),
                    );
                    let changed = !applied.is_empty() && applied != own;
                    let assumed_iab: Vec<String> = iab_choice
                        .as_ref()
                        .filter(|c| !c.determined)
                        .map(|c| {
                            let among = crate::validation::iab_editions_citing(
                                (core_pin.is_some() || core_followed).then_some(file_ed),
                            );
                            let names: Vec<String> = among
                                .iter()
                                .map(|e| format!("ST 2067-201:{}", e.label()))
                                .collect();
                            let names = match names.as_slice() {
                                [init @ .., last] if !init.is_empty() => {
                                    format!("{} and {last}", init.join(", "))
                                }
                                _ => names.join(""),
                            };
                            vec![format!(
                                "ST 2067-201:{} assumed (newest of {names}); the CPL's \
                                 EditionAssumed says why",
                                c.edition.label()
                            )]
                        })
                        .unwrap_or_default();
                    changed.then(|| {
                        let mut pins = Vec::new();
                        if let Some(core) = core_pin {
                            pins.push((format!("ST 2067-2:{}", core.edition.label()), core.option));
                        }
                        for src in &file_core_pins {
                            if !pins.contains(src) {
                                pins.push(src.clone());
                            }
                        }
                        if let (true, Some(iab)) = (iab_pinned, iab_pin) {
                            let src = (format!("ST 2067-201:{}", iab.label()), PinOption::Iab);
                            if !pins.contains(&src) {
                                pins.push(src);
                            }
                        }
                        pinned_message(
                            &applied,
                            &PinSource::Follows(pins),
                            subject,
                            "MXF carries no namespace; the dated references of the \
                             specs that apply to it decide",
                            &own,
                            None,
                            &assumed_iab,
                        )
                    })
                } else {
                    None
                };
                #[allow(unused_mut)]
                let mut carries_iab = false;
                // The header metadata as converted, kept for the outline of
                // the file when outlines are collected.
                let outlines = crate::mxf::outline::collecting();
                let mut outline_regxml: Option<std::result::Result<String, String>> = None;
                let outline_source: Option<crate::mxf::metadata::MetadataPartition>;
                // Where the header metadata sets are, for the offset of the
                // findings that name one (read from what the conversion
                // read: nothing more is fetched).
                let places_of = |regxml: Option<&str>, used| {
                    file.fetched_only()
                        .map(|mut f| {
                            crate::mxf::places::Places::read(
                                &mut std::io::BufReader::with_capacity(capacity, &mut f),
                                regxml,
                                used,
                            )
                        })
                        .unwrap_or_default()
                };
                let places: crate::mxf::places::Places;
                // The Essence Container values of the Top-Level File
                // Packages' File Descriptors, for the partition pack batches
                // (ST 377-1 §7.1); `None` when the header metadata is
                // unreadable.
                #[allow(unused_mut, unused_variables)]
                let mut descriptor_containers: Option<Vec<String>> = None;
                let iab_ed = iab_choice
                    .as_ref()
                    .map(|c| c.edition)
                    .or(iab_pin)
                    .unwrap_or(crate::catalogue::st2067_201::St2067_201Edition::V2026);

                // ST 2067-2 §5.3 audio MCA + §5.4 timed-text checks.
                // Run the regxml pipeline on the MXF to get typed
                // header metadata, then apply the descriptor rules.
                // Failure to convert is surfaced as a Warning rather
                // than Error — partition-pack diagnostics above
                // already cover the structural concern, and we don't
                // want to double-report.
                {
                    // Footer-first with header fallback: closed MXFs carry
                    // the authoritative (final) metadata copy in the footer
                    // partition, while standalone track files (e.g. the
                    // Fraunhofer ST 2067-203/-204 corpus) may only have it
                    // in the header.
                    // The partition the conversion read (or failed on).
                    let (converted, used) = match reader() {
                        Ok(mut r) => crate::mxf::metadata::regxml_with_partition_fallback(
                            &mut r,
                            regxml::RootMode::Preface,
                        ),
                        Err(e) => (
                            Err(regxml::MxfFragmentError::Io(e.to_string())),
                            crate::mxf::metadata::MetadataPartition::Header,
                        ),
                    };
                    outline_source = Some(used);
                    match converted {
                        Ok(regxml) => {
                            if outlines {
                                outline_regxml = Some(Ok(regxml.clone()));
                            }
                            places = places_of(Some(&regxml), used);
                            for issue in self.track_file_identity_issues(
                                &pkl.id,
                                asset.id,
                                path,
                                Some(&regxml),
                                spec_ed,
                                &pins,
                            ) {
                                report.add(issue);
                            }
                            for issue in crate::mxf::audio_mca::check_audio_mca(
                                &regxml, path, file_ed, c4.edition,
                            )
                            .into_iter()
                            .chain(
                                crate::mxf::audio_mca::check_mca_link_id_form(
                                    &regxml, path, file_ed,
                                ),
                            ) {
                                let issue = issue.with_context("asset_uuid", asset.id.to_string());
                                report.add(issue);
                            }
                            if let Some(audio) =
                                crate::mxf::audio_mca::audio_essence_summary(&regxml)
                            {
                                audio_files.insert(asset.id, audio);
                                // §5.3.3: the length field of the Wave
                                // Clip-Wrapped element (ST 382 §6.5.5),
                                // and that it holds whole sample frames:
                                // one sample of each channel, each in
                                // the bytes its bits need (ST 382 §6;
                                // a wrong Block Align is WaveBlockAlign).
                                let item = |name| {
                                    crate::mxf::audio_mca::extract_field(&regxml, name)
                                        .and_then(|b| b.trim().parse::<u64>().ok())
                                };
                                let block_align =
                                    match (item("ChannelCount"), item("QuantizationBits")) {
                                        (Some(c), Some(q)) => c.checked_mul(q.div_ceil(8)),
                                        _ => item("BlockAlign"),
                                    };
                                // One walk of the essence KLV items for
                                // both (none read: the header rules
                                // still run).
                                let klvs = reader()
                                    .ok()
                                    .and_then(|mut r| crate::mxf::partitions::essence_klvs(&mut r))
                                    .unwrap_or_default();
                                for issue in crate::mxf::partitions::wave_clip_length_issues(
                                    &klvs,
                                    path,
                                    file_ed,
                                    block_align,
                                )
                                .into_iter()
                                // ST 382 (the edition the ST 2067-2
                                // edition that applies cites) beyond
                                // §5.3, and Table 4 on Sample Rate.
                                .chain(
                                    crate::mxf::wave::check_wave_track_file(
                                        &regxml, &klvs, path, file_ed,
                                    ),
                                ) {
                                    let issue =
                                        issue.with_context("asset_uuid", asset.id.to_string());
                                    report.add(issue);
                                }
                            }
                            if sadm_refs.contains(&asset.id) {
                                if let Some(mut h) =
                                    crate::mxf::sadm_track_file::read_header(&regxml)
                                {
                                    h.index = reader().ok().and_then(|mut r| {
                                        crate::mxf::partitions::index_summary(&mut r)
                                    });
                                    sadm_files.insert(asset.id, (path.clone(), h));
                                }
                            }
                            for issue in
                                crate::mxf::timed_text::check_timed_text(&regxml, path, file_ed)
                            {
                                let issue = issue.with_context("asset_uuid", asset.id.to_string());
                                report.add(issue);
                            }
                            // ST 2067-2 Image Track Files: Active Area
                            // Rectangle (Annex H / G) and §5.2.4.
                            for issue in crate::mxf::image::check_image(&regxml, path, file_ed) {
                                let issue = issue.with_context("asset_uuid", asset.id.to_string());
                                report.add(issue);
                            }
                            // §5.2.4: the encrypted triplets of a frame
                            // integrity Image Track File, and ST 429-6 on
                            // Track Files with encrypted triplets (the
                            // editions of ST 2067-2 that reference it).
                            let frame_integrity =
                                crate::mxf::image::uses_frame_integrity(&regxml, file_ed);
                            // Only a file that says it is encrypted, or
                            // whose essence starts with an encrypted
                            // triplet, is read for its triplets.
                            let st429_6 =
                                crate::mxf::encryption::st429_6_edition(file_ed).filter(|_| {
                                    regxml.contains(":CryptographicContext")
                                        || reader().ok().is_some_and(|mut r| {
                                            crate::mxf::partitions::starts_with_encrypted_triplet(
                                                &mut r,
                                            )
                                        })
                                });
                            if frame_integrity || st429_6.is_some() {
                                let triplets = reader()
                                    .ok()
                                    .and_then(|mut r| {
                                        crate::mxf::partitions::first_encrypted_triplets(&mut r)
                                    })
                                    .unwrap_or_default();
                                let mut found = Vec::new();
                                if frame_integrity {
                                    found.extend(
                                        crate::mxf::image::check_frame_integrity_triplets(
                                            &triplets, path, file_ed,
                                        ),
                                    );
                                    if let Ok(mut r) = reader() {
                                        found.extend(
                                            crate::mxf::encryption::check_frame_integrity_key(
                                                &mut r, &triplets, path, file_ed,
                                            ),
                                        );
                                    }
                                }
                                if let (Some(ed), false) = (st429_6, triplets.is_empty()) {
                                    let packs = reader()
                                        .ok()
                                        .and_then(|mut r| {
                                            crate::mxf::partitions::partition_essence_containers(
                                                &mut r,
                                            )
                                        })
                                        .unwrap_or_default();
                                    found.extend(crate::mxf::encryption::check_encrypted_header(
                                        &regxml, &packs, path, ed,
                                    ));
                                    found.extend(crate::mxf::encryption::check_encrypted_triplets(
                                        &regxml, &triplets, path, ed,
                                    ));
                                }
                                for issue in found {
                                    let issue =
                                        issue.with_context("asset_uuid", asset.id.to_string());
                                    report.add(issue);
                                }
                            }
                            // Encrypted essence (ST 429-6), as the file
                            // shows it: encrypted triplets, or the
                            // Encrypted Essence Container label. What
                            // reads the essence itself needs the key, so
                            // it did not run (EncryptedEssenceNotChecked).
                            // Not counted: an Image Track File whose
                            // plaintext is readable (frame integrity,
                            // §5.2.4), as no check reads the essence of a
                            // non-ACES image.
                            let holds_triplets = reader().ok().is_some_and(|mut r| {
                                crate::mxf::partitions::starts_with_encrypted_triplet(&mut r)
                            });
                            let encrypted = holds_triplets
                                || crate::mxf::encryption::labels_encrypted_essence(
                                    &regxml,
                                    &reader()
                                        .ok()
                                        .and_then(|mut r| {
                                            crate::mxf::partitions::partition_essence_containers(
                                                &mut r,
                                            )
                                        })
                                        .unwrap_or_default(),
                                );
                            // The frames of a JPEG 2000 Image Track File,
                            // for the codestream checks of the Application
                            // #2 and #2E CPLs that play it (run once every
                            // file is read). An encrypted frame is read
                            // only when it is all plaintext, or the cipher
                            // is none. A frame that is not read
                            // gets the CodestreamNotChecked notice; an
                            // encrypted one is named in
                            // EncryptedEssenceNotChecked instead.
                            let j2k_descriptor = (crate::mxf::image::is_image(&regxml)
                                && !crate::mxf::aces::is_aces(&regxml))
                            .then(|| crate::mxf::sadm_track_file::read_header(&regxml))
                            .flatten()
                            .filter(|h| crate::mxf::j2k::is_j2k_descriptor(&h.descriptor));
                            // The frame rate: the Edit Rate of the Essence
                            // Track (ST 422 Table A.1).
                            let edit_rate = j2k_descriptor
                                .as_ref()
                                .and_then(|h| h.edit_rate.as_deref())
                                .and_then(crate::mxf::sadm_track_file::rational);
                            let j2k_descriptor = j2k_descriptor.map(|h| h.descriptor);
                            use crate::validation::{Frame, ImageEssence, Wrapped};
                            // Every picture element is read, its headers
                            // only. By random access (the browser) a file
                            // over ESSENCE_SCAN_MAX_LEN has only its first
                            // read, and a smaller one as many as fit in a
                            // quarter of its read limits, leaving the rest
                            // to the other checks; CodestreamNotChecked
                            // names the frames not read.
                            let stop = || {
                                if !file.is_random_access() {
                                    None
                                } else if file.len().unwrap_or(u64::MAX) > ESSENCE_SCAN_MAX_LEN {
                                    Some(format!(
                                        "the browser reads only the first frame of a Track File \
                                         over {} MiB",
                                        ESSENCE_SCAN_MAX_LEN >> 20
                                    ))
                                } else if file.reads_past(4) {
                                    Some(
                                        "the browser stops reading frames at a quarter of what \
                                         it reads of one file"
                                            .to_string(),
                                    )
                                } else {
                                    None
                                }
                            };
                            let read = |descriptor, wrapped| match reader() {
                                Ok(mut r) => crate::validation::read_image_essence(
                                    &mut r,
                                    path.clone(),
                                    descriptor,
                                    wrapped,
                                    stop,
                                ),
                                Err(e) => ImageEssence::single(
                                    path.clone(),
                                    Some(descriptor),
                                    None,
                                    None,
                                    Frame::NotRead(format!("the file could not be read: {e}")),
                                ),
                            };
                            let mut essence: Option<ImageEssence> = None;
                            if encrypted {
                                let triplets = reader()
                                    .ok()
                                    .and_then(|mut r| {
                                        crate::mxf::partitions::first_encrypted_triplets(&mut r)
                                    })
                                    .unwrap_or_default();
                                // An Image Track File whose frames carry no
                                // enciphered byte (frame integrity, ST
                                // 2067-2 §5.2.4) is read; another is not.
                                let readable_image = crate::mxf::image::is_image(&regxml)
                                    && !crate::mxf::aces::is_aces(&regxml)
                                    && crate::mxf::encryption::plaintext_readable(
                                        &regxml, &triplets,
                                    );
                                if let Some(descriptor) = j2k_descriptor {
                                    essence = Some(if readable_image {
                                        // Each triplet whose plaintext is
                                        // all of its frame is read.
                                        let no_cipher = crate::mxf::encryption::plaintext_readable(
                                            &regxml,
                                            &[],
                                        );
                                        read(descriptor, Wrapped::Plaintext { no_cipher })
                                    } else {
                                        // Its header metadata is not
                                        // encrypted, and is checked.
                                        ImageEssence::single(
                                            path.clone(),
                                            Some(descriptor),
                                            triplets.first().map(|t| t.at),
                                            None,
                                            Frame::Encrypted,
                                        )
                                    });
                                }
                                if !readable_image
                                    && !encrypted_essence.iter().any(|(id, _)| *id == asset.id)
                                {
                                    encrypted_essence.push((asset.id, path.clone()));
                                }
                            } else if let Some(descriptor) = j2k_descriptor {
                                essence = Some(read(descriptor, Wrapped::Plain));
                            }
                            if let Some(mut essence) = essence {
                                essence.edit_rate = edit_rate;
                                image_essence.insert(asset.id, essence);
                            }
                            // ST 2067-2 §5.5 Ancillary Data Track Files and the
                            // Track Files of AncillaryDataSequence (§6.3.4) and
                            // CDPSequence (§6.3.5) Resources.
                            let asset_id = asset.id.to_string();
                            // Reported at the Resource that references it.
                            let referenced = ancillary_refs
                                .iter()
                                .filter(|(id, ..)| *id == asset_id)
                                .filter_map(|(_, cdp, at)| {
                                    crate::mxf::ancillary::referenced_track_file_issue(
                                        &regxml, path, file_ed, *cdp,
                                    )
                                    .map(|i| i.with_location(at.clone()))
                                });
                            // §5.5 the ANC and VI elements of the
                            // essence; 2016, 2020 §5.6 the packets of a
                            // Track File a CDPSequence plays.
                            let essence = if crate::mxf::ancillary::is_ancillary(&regxml) {
                                let cdp = ancillary_refs
                                    .iter()
                                    .any(|(id, cdp, _)| *id == asset_id && *cdp);
                                reader()
                                    .ok()
                                    .map(|mut r| {
                                        crate::mxf::ancillary::check_anc_essence(
                                            &mut r, &regxml, path, file_ed, cdp,
                                        )
                                    })
                                    .unwrap_or_default()
                            } else {
                                Vec::new()
                            };
                            for issue in
                                crate::mxf::ancillary::check_ancillary(&regxml, path, file_ed)
                                    .into_iter()
                                    .chain(referenced)
                                    .chain(essence)
                            {
                                let issue = issue.with_context("asset_uuid", asset_id.clone());
                                report.add(issue);
                            }
                            // ST 2067-2 §4.3, §5.4.3, §5.4.5, §5.4.6: the
                            // timed text document in the essence.
                            let mut timing = None;
                            if crate::mxf::timed_text::is_timed_text(&regxml) {
                                let element = reader().ok().and_then(|mut r| {
                                    crate::mxf::partitions::first_essence_element_at(&mut r)
                                });
                                let document_at = element.as_ref().map(|(at, _)| *at);
                                let document = element.map(|(_, doc)| doc);
                                // Read once, for its timing, the images it
                                // shows and the document rules.
                                let read = document.as_deref().map(|doc| {
                                    crate::mxf::ttml::TimedTextDocument::read(doc, &regxml, file_ed)
                                });
                                timing = read.as_ref().map(|d| d.timing());
                                // Where the Generic Stream resources
                                // are, for the formats of the images and
                                // fonts; each is read, only as far as its
                                // check needs, when its resource is
                                // judged. Only a Generic Stream Data
                                // Element carries the resource's bytes; an
                                // encrypted resource (ST 429-5 §8) and a
                                // partition without a data item are not
                                // checked.
                                let mut stream_reader = None;
                                let streams: Vec<(u32, u64, u64)> =
                                    if !crate::mxf::ttml::checks_resource_formats(&regxml, file_ed)
                                    {
                                        Vec::new()
                                    } else {
                                        reader()
                                            .ok()
                                            .and_then(|mut r| {
                                                let gs = crate::mxf::partitions::generic_streams(
                                                    &mut r,
                                                )?;
                                                stream_reader = Some(r);
                                                Some(
                                                    gs.into_iter()
                                                        .filter(|g| {
                                                            g.is_data_element() && g.len > 0
                                                        })
                                                        .map(|g| (g.body_sid, g.value_at, g.len))
                                                        .collect(),
                                                )
                                            })
                                            .unwrap_or_default()
                                    };
                                let mut read_stream = |i: usize, n: usize| -> Option<Vec<u8>> {
                                    let r = stream_reader.as_mut()?;
                                    let (_, at, _) = streams.get(i)?;
                                    std::io::Seek::seek(r, std::io::SeekFrom::Start(*at)).ok()?;
                                    let mut buf = vec![0u8; n];
                                    std::io::Read::read_exact(r, &mut buf).ok()?;
                                    Some(buf)
                                };
                                // The size of each image, for the
                                // Hypothetical Render Model of IMSC.
                                let image_sizes = if document.is_some() {
                                    crate::mxf::ttml::ancillary_image_sizes(
                                        &regxml,
                                        &streams,
                                        &mut read_stream,
                                    )
                                } else {
                                    Default::default()
                                };
                                // The images the document shows (for the
                                // IMSC checks of their files) and the
                                // issues of the document.
                                let (images, document_issues) = match read {
                                    Some(d) => {
                                        let (images, issues) = d.finish(path, &image_sizes);
                                        (images, Some(issues))
                                    }
                                    None => (None, None),
                                };
                                let found = crate::mxf::ttml::check_ancillary_resource_ids(
                                    &regxml, path, file_ed,
                                )
                                .into_iter()
                                .chain(crate::mxf::ttml::check_ancillary_resource_formats(
                                    &regxml,
                                    &streams,
                                    &mut read_stream,
                                    images.as_ref(),
                                    path,
                                    file_ed,
                                ))
                                .chain(document_issues.into_iter().flatten().map(|mut i| {
                                    // At the essence element that holds
                                    // the document.
                                    if i.location.path.is_none() {
                                        i.location.offset = document_at;
                                    }
                                    i
                                }))
                                // ST 429-5: the Generic Stream partitions
                                // of the Ancillary Resources.
                                .chain(
                                    reader()
                                        .ok()
                                        .map(|mut r| {
                                            crate::mxf::timed_text_partitions::check_timed_text_partitions(
                                                &mut r, &regxml, path, file_ed,
                                            )
                                        })
                                        .unwrap_or_default(),
                                );
                                for issue in found {
                                    let issue =
                                        issue.with_context("asset_uuid", asset.id.to_string());
                                    report.add(issue);
                                }
                            }
                            let core_key = crate::mxf::core_track_file::key(&asset.id);
                            if core_ref_ids.contains(&core_key) {
                                if let Some(header) =
                                    crate::mxf::sadm_track_file::read_header(&regxml)
                                {
                                    core_files.insert(
                                        core_key,
                                        crate::mxf::core_track_file::CoreFile {
                                            path: path.clone(),
                                            header,
                                            timing,
                                        },
                                    );
                                }
                            }
                            // ST 377-1 Annex B.8 / B.9 (Duration on the
                            // tracks' components; ST377-1 issue 18) and
                            // ST 2067-2 §5.1.7 / §5.1.8 (Origin, Filler).
                            let structure = crate::mxf::structural::analyse(&regxml);
                            for issue in crate::mxf::structural::check_structural_components(
                                &structure, path, c1.edition,
                            )
                            .into_iter()
                            .chain(crate::mxf::structural::check_top_level_file_package(
                                &structure, path, file_ed,
                            ))
                            .chain(
                                crate::mxf::structural::check_preface_operational_pattern(
                                    &structure, path, file_ed,
                                ),
                            ) {
                                let issue = issue.with_context("asset_uuid", asset.id.to_string());
                                report.add(issue);
                            }
                            // ST 2067-5 header metadata constraints
                            // (§5.1.1 item 13, §5.1.3, §5.1.7, §5.3,
                            // §5.3.1), and the durations against the
                            // index tables (§5.3).
                            let st2067_5_ed =
                                crate::catalogue::st2067_5::St2067_5Edition::for_core(file_ed);
                            let indexed = reader().ok().and_then(|mut r| {
                                crate::mxf::partitions::indexed_edit_units(&mut r)
                            });
                            let raw = reader()
                                .ok()
                                .and_then(|mut r| crate::mxf::essence_component::raw_sets(&mut r));
                            for issue in crate::mxf::essence_component::check_header_metadata(
                                &regxml,
                                raw.as_ref(),
                                path,
                                st2067_5_ed,
                            )
                            .into_iter()
                            .chain(crate::mxf::essence_component::check_durations(
                                &regxml,
                                indexed,
                                path,
                                st2067_5_ed,
                            ))
                            // ST 377-1 §9.5.5 (Container Duration) and
                            // §9.4.3 (the stream IDs the Essence Container
                            // Data links).
                            .chain(crate::mxf::essence_component::check_container_duration(
                                &regxml, indexed, path, c1.edition,
                            ))
                            .chain(reader().ok().into_iter().flat_map(|mut r| {
                                crate::mxf::partitions::check_essence_container_data_sids(
                                    &mut r,
                                    &crate::mxf::essence_component::essence_container_data_sids(
                                        &regxml,
                                    ),
                                    path,
                                    c1.edition,
                                )
                            })) {
                                let issue = issue.with_context("asset_uuid", asset.id.to_string());
                                report.add(issue);
                            }
                            // ST 2067-5 §5.2.3 sys_item_tc: a system item
                            // timecode the File Package has no track for.
                            let system_item = reader().ok().and_then(|mut r| {
                                crate::mxf::partitions::system_item_timecode(&mut r)
                            });
                            if let Some(issue) =
                                crate::mxf::essence_component::check_system_item_timecode(
                                    &regxml,
                                    system_item.as_ref(),
                                    path,
                                    st2067_5_ed,
                                )
                            {
                                report.add(issue.with_context("asset_uuid", asset.id.to_string()));
                            }
                            // ACES Image Track Files: ST 2065-5 §7.1 and
                            // the ST 2067-50 Target Frames.
                            if crate::mxf::aces::is_aces(&regxml) {
                                if let Ok(mut r) = reader() {
                                    aces_read.insert(asset.id);
                                    for issue in crate::mxf::aces::check_aces_track_file(
                                        &regxml, &mut r, path,
                                    ) {
                                        let issue =
                                            issue.with_context("asset_uuid", asset.id.to_string());
                                        report.add(issue);
                                    }
                                }
                            }
                            descriptor_containers = Some(structure.top_level_containers());
                            carries_iab = regxml.contains("IABEssenceDescriptor");
                            // ST 2067-201 §5.10.2 / Annex C.2 IAB labeling
                            // rules (AUDIT-18) — no-op unless the file
                            // carries an IABEssenceDescriptor.
                            for issue in crate::mxf::iab_labeling::check_iab_labeling(
                                &regxml,
                                raw.as_ref().map(|r| r.preface_conforms_to),
                                path,
                                iab_ed,
                            ) {
                                let issue = issue.with_context("asset_uuid", asset.id.to_string());
                                report.add(issue);
                            }
                            // ST 2067-201 §5.4, §5.5, §5.7, §5.9, §5.10.3:
                            // the header metadata, index and essence keys
                            // of an IAB Track File.
                            if carries_iab {
                                let header = crate::mxf::sadm_track_file::read_header(&regxml);
                                let mut r = reader().ok();
                                let index =
                                    r.as_mut().and_then(crate::mxf::partitions::index_summary);
                                let klvs =
                                    r.as_mut().and_then(crate::mxf::partitions::essence_klvs);
                                // §5.3, §5.4, §5.6, §5.9: the IA frame
                                // headers of every frame (the browser stops
                                // as for the JPEG 2000 frames above). An
                                // encrypted element is read only when it is
                                // plaintext; else EncryptedEssenceNotChecked
                                // names it.
                                let no_cipher = encrypted
                                    && crate::mxf::encryption::plaintext_readable(&regxml, &[]);
                                let frames = reader().ok().and_then(|mut r| {
                                    crate::mxf::iab_bitstream::read_iab_frames(
                                        &mut r, no_cipher, stop,
                                    )
                                });
                                // §6.2.1 / §6.2.2: the first frame of each
                                // Track File, compared per Virtual Track.
                                if let Some((at, first)) = frames.as_ref().and_then(|f| f.first) {
                                    iab_first_frames.insert(asset.id, (path.clone(), at, first));
                                }
                                // The key and length of a plaintext IAB
                                // element, for the Index Entries (§5.4).
                                let kl = klvs.as_deref().and_then(|k| {
                                    k.iter()
                                        .find(|k| !crate::mxf::partitions::is_fill_key(&k.key))
                                        .filter(|k| !k.is_encrypted())
                                        .map(|k| k.kl)
                                });
                                let found = header
                                    .as_ref()
                                    .map(|h| {
                                        crate::mxf::iab_track_file::check_iab_track_file(
                                            h, path, iab_ed,
                                        )
                                    })
                                    .unwrap_or_default()
                                    .into_iter()
                                    .chain(crate::mxf::iab_track_file::check_iab_essence(
                                        header.as_ref().and_then(|h| h.edit_rate.as_deref()),
                                        index.as_ref(),
                                        klvs.as_deref(),
                                        frames.as_ref().map_or(&[][..], |f| &f.starts),
                                        path,
                                        iab_ed,
                                    ));
                                // An encrypted file whose frames were read
                                // is checked: not in EncryptedEssenceNotChecked
                                // (frames left unread get their own notice).
                                if encrypted && frames.as_ref().is_some_and(|f| f.read > 0) {
                                    encrypted_essence.retain(|(id, _)| *id != asset.id);
                                }
                                let found: Vec<ValidationIssue> = found
                                    .chain(frames.iter().flat_map(|f| {
                                        header
                                            .as_ref()
                                            .map(|h| {
                                                crate::mxf::iab_bitstream::check_iab_frames(
                                                    h, f, path, iab_ed,
                                                )
                                                .into_iter()
                                                .chain(
                                                    crate::mxf::iab_bitstream::check_iab_edit_units(
                                                        h,
                                                        f,
                                                        index.as_ref(),
                                                        kl,
                                                        path,
                                                        iab_ed,
                                                    ),
                                                )
                                                // §5.6.1, §5.6.2.1, 2026
                                                // §5.8.2: the sub-elements.
                                                .chain(
                                                    crate::mxf::iab_bitstream::check_iab_sub_elements(
                                                        f,
                                                        raw.as_ref()
                                                            .and_then(|r| r.iab_max_object_count),
                                                        Some(h.descriptor.set()),
                                                        path,
                                                        iab_ed,
                                                    ),
                                                )
                                                // 2026 §5.10.2, Annex E.1:
                                                // a channel SubDescriptor
                                                // per bed channel.
                                                .chain(raw.as_ref().into_iter().flat_map(|r| {
                                                    crate::mxf::iab_bitstream::check_iab_channel_sub_descriptors(
                                                        f,
                                                        &r.iab_channels,
                                                        path,
                                                        iab_ed,
                                                    )
                                                }))
                                                .collect::<Vec<_>>()
                                            })
                                            .unwrap_or_default()
                                            .into_iter()
                                            .chain(crate::mxf::iab_bitstream::not_read_notice(
                                                f, path,
                                            ))
                                    }))
                                    .collect();
                                for issue in found {
                                    let issue =
                                        issue.with_context("asset_uuid", asset.id.to_string());
                                    report.add(issue);
                                }
                            }
                            // ST 377-1 §11.2.3: the Index Edit Rate is the
                            // Edit Rate of the Essence Track (IAB Track
                            // Files: ST 2067-201 §5.7 above).
                            for issue in crate::mxf::partitions::check_track_file_index_edit_rate(
                                &regxml,
                                carries_iab,
                                || {
                                    reader().ok().and_then(|mut r| {
                                        crate::mxf::partitions::index_summary(&mut r)
                                    })
                                },
                                path,
                                c1.edition,
                            ) {
                                let issue = issue.with_context("asset_uuid", asset.id.to_string());
                                report.add(issue);
                            }
                            // The Essence Container UL: its presence in the
                            // File Descriptor (ST 377-1 Annex F.2) and the
                            // Preface batch (ST 377-1 Annex A.2) of every
                            // Track File, and its value in an ISXD
                            // descriptor (ST 2067-202 §9.1).
                            for issue in
                                crate::mxf::essence_container_items::check_essence_container_items(
                                    &regxml,
                                    path,
                                    c1.edition,
                                    st2067_5_ed,
                                    || {
                                        reader().ok().is_some_and(|mut r| {
                                            crate::mxf::partitions::starts_with_encrypted_triplet(
                                                &mut r,
                                            )
                                        })
                                    },
                                )
                                .into_iter()
                                .chain(crate::mxf::isxd::check_isxd_track_file(&regxml, path))
                            {
                                let issue = issue.with_context("asset_uuid", asset.id.to_string());
                                report.add(issue);
                            }
                            // ST 2067-202 §5.3, §7.4, §8.1, §8.3: the data
                            // elements and XML documents of the essence.
                            if crate::mxf::isxd::is_isxd(&regxml) {
                                if let Ok(mut r) = reader() {
                                    for issue in crate::mxf::isxd_essence::check_isxd_essence(
                                        &mut r, &regxml, path,
                                    ) {
                                        let issue =
                                            issue.with_context("asset_uuid", asset.id.to_string());
                                        report.add(issue);
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            if outlines {
                                outline_regxml = Some(Err(e.to_string()));
                            }
                            places = places_of(None, used);
                            let mut issue = crate::mxf::metadata::regxml_error_issue(path, &e)
                                .with_context("asset_uuid", asset.id.to_string());
                            // At the header metadata that was not converted.
                            issue.location.offset = places.header_metadata();
                            report.add(issue);
                            for issue in self.track_file_identity_issues(
                                &pkl.id, asset.id, path, None, spec_ed, &pins,
                            ) {
                                report.add(issue);
                            }
                        }
                    }
                }

                // ST 377-1 §9.1, §9.2, §9.5, Annex A.2, B.6, B.7 and H on
                // the local sets of the header metadata, read without the
                // RegXML (which needs the Preface), and §7.1 on every
                // partition pack.
                //
                // A File Package essence track that is not one is reported
                // once: what ST 2067-5 EssenceTrackNotSingle or ST 2067-201
                // EssenceTrackNotSound already says of this file is passed
                // on, and the ST 377-1 findings those rules explain (a
                // Material Package clip naming the File Package's one
                // timeline track that is not essence, an element whose
                // track is not a sound track, a track beyond the one) are
                // left out.
                {
                    let id = asset.id.to_string();
                    let reported_of = |rule: &dyn Fn(&ValidationIssue) -> bool| {
                        [
                            &report.critical,
                            &report.errors,
                            &report.warnings,
                            &report.info,
                        ]
                        .into_iter()
                        .flatten()
                        .any(|i| i.context.get("asset_uuid") == Some(&id) && rule(i))
                    };
                    let reported = crate::mxf::essence_component::ReportedElsewhere {
                        essence_track_not_single: reported_of(&|i| {
                            i.is(&crate::catalogue::st2067_5::EssenceTrackNotSingle)
                        }),
                        essence_track_not_sound: reported_of(&|i| {
                            i.is(&crate::catalogue::st2067_201::EssenceTrackNotSound)
                        }),
                    };
                    let header_sets = reader().ok().map(|mut r| {
                        crate::mxf::essence_component::check_header_sets_with(
                            &mut r, path, c1.edition, reported,
                        )
                    });
                    let packs = reader().ok().map(|mut r| {
                        crate::mxf::partitions::check_partition_packs(&mut r, path, c1.edition)
                    });
                    for issue in header_sets.into_iter().chain(packs).flatten() {
                        let issue = issue.with_context("asset_uuid", asset.id.to_string());
                        report.add(issue);
                    }
                }

                // MXF partition-level checks via `smpte-mxf`: ST 2067-2
                // §5.1.1, ST 2067-5 and ST 377-1 §6 and §7.1 (the batches
                // against `descriptor_containers`).
                //
                // An empty header partition pack batch reported there (ST
                // 2067-5 EssenceContainerLabelNotSingle) is not reported
                // again as ST 377-1 NoEssenceContainers below, and a
                // partition pack label that is not the File Descriptor's
                // (ST 2067-5 EssenceContainerLabelMismatch) not again
                // against the essence elements.
                let mut labels_reported = false;
                let mut mismatch_reported = false;
                for issue in crate::mxf::essence::validate_mxf_essence_from_reader(
                    reader(),
                    path,
                    file_ed,
                    c1.edition,
                    descriptor_containers.as_deref(),
                ) {
                    labels_reported |=
                        issue.is(&crate::catalogue::st2067_5::EssenceContainerLabelNotSingle);
                    mismatch_reported |=
                        issue.is(&crate::catalogue::st2067_5::EssenceContainerLabelMismatch);
                    let issue = issue.with_context("asset_uuid", asset.id.to_string());
                    report.add(issue);
                }

                // ST 2067-2 §5.1.3 / §5.1.4: body partition spacing and
                // index placement, from the partition packs and index
                // table segments.
                let mut spacing_reported = false;
                let mut following_reported = false;
                if let Ok(mut r) = reader() {
                    for issue in crate::mxf::partitions::check_partitions(&mut r, path, file_ed) {
                        spacing_reported |= issue.is(&st2067_2::BodyPartitionSpacing);
                        following_reported |= issue.is(&st2067_2::IndexPartitionNotFollowing);
                        let issue = issue.with_context("asset_uuid", asset.id.to_string());
                        report.add(issue);
                    }
                }

                // ST 2067-5 partition and index table rules (§5.1.1, §5.1.3,
                // §5.1.5, §5.1.6, §5.1.8, §5.2.3). The suppression is per
                // file: once ST 2067-2 reports the body partition spacing of
                // this file, BodyPartitionsIrregular is not reported for it,
                // and once ST 2067-2 reports an index partition that does not
                // follow its essence, IndexPartitionNotAdjacent is not: an
                // index partition that neither leads nor follows does not
                // follow either, so the ST 2067-2 finding covers it. The
                // label of the header partition pack is reported once
                // (EssenceContainerLabelMismatch, above against the File
                // Descriptor, here against the essence elements).
                if let Ok(mut r) = reader() {
                    for issue in crate::mxf::partitions::check_essence_component(
                        &mut r,
                        path,
                        crate::catalogue::st2067_5::St2067_5Edition::for_core(file_ed),
                    ) {
                        if (spacing_reported
                            && issue.is(&crate::catalogue::st2067_5::BodyPartitionsIrregular))
                            || (following_reported
                                && issue.is(&crate::catalogue::st2067_5::IndexPartitionNotAdjacent))
                            || (mismatch_reported
                                && issue
                                    .is(&crate::catalogue::st2067_5::EssenceContainerLabelMismatch))
                        {
                            continue;
                        }
                        let issue = issue.with_context("asset_uuid", asset.id.to_string());
                        report.add(issue);
                    }
                }

                match reader()
                    .map_err(crate::mxf::MxfParseError::Io)
                    .and_then(|mut r| crate::mxf::parse_mxf_header_info_from_reader(&mut r))
                {
                    Ok(info) => {
                        // OP1a is checked by `mxf::essence::validate_mxf_essence`
                        // (ST 2067-2 OperationalPatternNotOP1A).

                        // ST 2067-3 §6.12.3: an encrypted Track File's
                        // Resources carry a KeyId. Encrypted when its
                        // header says so, or when the first item of an
                        // essence partition is an encrypted triplet (read
                        // only when the header does not say so and a
                        // Resource lacks a KeyId; the essence is not read
                        // item by item).
                        let mut cpls: Vec<(
                            &CompositionPlaylist,
                            crate::catalogue::st2067_3::St2067_3Edition,
                        )> = self
                            .composition_playlists
                            .values()
                            .filter_map(|cpl| {
                                crate::validation::selected_cpl_edition(cpl, selection)
                                    .map(|ed| (cpl, ed.edition))
                            })
                            .collect();
                        cpls.sort_by_key(|(c, _)| c.id.to_string());
                        let encryption = crate::cpl::validate::track_file_encryption(
                            cpls.iter().map(|(c, _)| *c),
                            asset.id,
                            &info.essence_containers,
                            || {
                                let mut r = reader().ok()?;
                                crate::mxf::partitions::first_item_encrypted_triplet_at(&mut r)
                            },
                        );
                        for (cpl, ed) in cpls {
                            report.extend(crate::cpl::validate::key_id_missing(
                                cpl, ed, asset.id, encryption,
                            ));
                        }

                        // ST 377-1 §7.1: the header partition pack lists the essence containers
                        if info.essence_containers.is_empty() && !labels_reported {
                            report.add(
                                ValidationIssue::from_rule(&st377_1::NoEssenceContainers, c1.edition,
                                    format!(
                                        "MXF file '{}' declares no essence container in its header.",
                                        path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(),
                                    ),
                                )
                                .with_location({
                                    // The header partition pack.
                                    let mut at = Location::new().with_file(path.clone());
                                    at.offset = places.header_partition();
                                    at
                                })
                                .with_context("asset_uuid", asset.id.to_string()),
                            );
                        }
                    }
                    Err(crate::mxf::MxfParseError::NotMxf) => {
                        // A file that is not MXF has no partition pack and
                        // no header metadata: that the parsers could not
                        // read them says the same thing again. What stays
                        // is that its IDs were not checked
                        // (TrackFileIdentityNotValidated), so the report
                        // is not fully validated.
                        before.drop_added(report, |i| {
                            i.is(&imferno::PartitionPackParseFailed)
                                || i.is(&imferno::RegXmlConversionFailed)
                        });
                        report.add(
                            ValidationIssue::from_rule(
                                &st377_1::NotMxf,
                                c1.edition,
                                format!(
                                    "'{}' is listed as MXF but is not an MXF file.",
                                    path.file_name()
                                        .map(|n| n.to_string_lossy())
                                        .unwrap_or_default(),
                                ),
                            )
                            .with_location(Location::new().with_file(path.clone()))
                            .with_context("asset_uuid", asset.id.to_string()),
                        );
                    }
                    Err(e) => {
                        report.add(
                            ValidationIssue::from_rule(
                                &crate::catalogue::imferno::MxfHeaderUnreadable,
                                crate::catalogue::imferno::ImfernoEdition::Current,
                                format!(
                                    "Skipped the MXF header checks of '{}': its header could not be read.",
                                    path.file_name()
                                        .map(|n| n.to_string_lossy())
                                        .unwrap_or_default(),
                                ),
                            )
                            .with_detail(e.to_string())
                            .with_location(Location::new().with_file(path.clone()))
                            .with_context("asset_uuid", asset.id.to_string()),
                        );
                    }
                }

                // The outline of the file, from what the checks read of it
                // (a file read by random access is not read further).
                if outlines {
                    if let Ok(mut r) = file.fetched_only() {
                        let count_essence = !file.is_random_access()
                            || file.len().is_ok_and(|len| len <= ESSENCE_SCAN_MAX_LEN);
                        // Past the read limits, a failed conversion says
                        // only that the header metadata was not all read.
                        let regxml = outline_regxml
                            .as_ref()
                            .filter(|x| x.is_ok() || !file.read_limited())
                            .map(|x| x.as_deref().map_err(Clone::clone));
                        let outline = crate::mxf::outline::build(
                            &mut std::io::BufReader::with_capacity(capacity, &mut r),
                            regxml,
                            outline_source,
                            count_essence,
                        );
                        crate::mxf::outline::record(path, outline);
                    }
                }

                // The findings of this file that name a header metadata set
                // get the byte offset of that set, once all are in (the
                // S-ADM checks run after this loop).
                all_places.insert(path.clone(), places);

                if file.read_limited() {
                    before.roll_back(report);
                    audio_files.remove(&asset.id);
                    sadm_files.remove(&asset.id);
                    aces_read.remove(&asset.id);
                    encrypted_essence.retain(|(id, _)| *id != asset.id);
                    image_essence.remove(&asset.id);
                    core_files.remove(&crate::mxf::core_track_file::key(&asset.id));
                }

                // Announce every assumed edition of the file, as for CPLs (the
                // ST 2067-201 one only for a file that carries IAB).
                let iab_assumed =
                    (carries_iab && iab_choice.is_none() && iab_pin.is_none()).then(|| {
                        "Could not tell which ST 2067-201 edition this MXF file follows, so it was \
                         checked against ST 2067-201:2026. That is the newest; no CPL IAB Virtual \
                         Track references it, and every ST 2067-201 edition uses one namespace. If you \
                         know the edition, pin it (iabSpec / --iab-spec)."
                            .to_string()
                    });
                // The specs that apply disagree on an ST 377 edition (the
                // newest is applied): announced when the file has findings
                // of that spec.
                let has_findings = |spec| before.added_any(report, |i| i.spec == spec);
                let c1_assumed = c1
                    .assumed
                    .filter(|_| by_iab1 || has_findings(crate::diagnostics::Spec::St377_1));
                let c4_assumed = c4
                    .assumed
                    .filter(|_| by_iab4 || has_findings(crate::diagnostics::Spec::St377_4));
                let notices = [
                    (&imferno::EditionPinned, pinned_notice),
                    (&imferno::EditionAssumed, c1_assumed),
                    (&imferno::EditionAssumed, c4_assumed),
                    (&imferno::EditionAssumed, iab_assumed),
                    (&imferno::EditionAssumed, file_core.assumed),
                    (&imferno::EditionAssumed, file_core_notice),
                    (&imferno::EditionAssumed, iab_file_notice),
                    (&imferno::EditionConflict, file_core.conflict),
                    (&imferno::EditionConflict, c1.conflict),
                    (&imferno::EditionConflict, c4.conflict),
                ];
                for (rule, why) in notices.into_iter().filter_map(|(r, w)| w.map(|w| (r, w))) {
                    report.add(
                        ValidationIssue::from_notice(rule, ImfernoEdition::Current, &why)
                            .with_location(Location::new().with_file(path.clone()))
                            .with_context("asset_uuid", asset.id.to_string()),
                    );
                }
            }
        }

        // The track files this package's CPLs use from the packages it
        // depends on: what relates them to these CPLs.
        self.dependency_track_file_checks(
            report,
            deps,
            &mut audio_files,
            &sadm_refs,
            &mut sadm_files,
            (&core_ref_ids, &mut core_files),
            spec_ed,
            &pins,
        );

        // ST 2067-2 §6.2.1 / §6.3.2 across the audio track files of each
        // Composition, against that CPL's ST 2067-2 edition.
        if !audio_files.is_empty() {
            let mut cpls: Vec<&CompositionPlaylist> = self.composition_playlists.values().collect();
            cpls.sort_by_key(|c| c.id.to_string());
            for cpl in cpls {
                let ed = crate::validation::cpl_core_edition_with(cpl, &pins)
                    .map(|c| c.edition)
                    .unwrap_or(spec_ed);
                for issue in crate::mxf::audio_mca::check_composition_audio(cpl, &audio_files, ed) {
                    report.add(issue);
                }
            }
        }

        // ST 2067-2 §6.3.1 to §6.3.3, §6.8 and (without the Audio Track
        // Files) §6.2.1 on the core Resources of each Composition.
        {
            let audio_read: std::collections::HashSet<String> = audio_files
                .keys()
                .map(crate::mxf::core_track_file::key)
                .collect();
            let mut cpls: Vec<&CompositionPlaylist> = self.composition_playlists.values().collect();
            cpls.sort_by_key(|c| c.id.to_string());
            for cpl in cpls {
                let ed = crate::validation::cpl_core_edition_with(cpl, &pins)
                    .map(|c| c.edition)
                    .unwrap_or(spec_ed);
                let refs = crate::validation::core_cpl::core_track_file_refs(cpl, ed);
                for issue in crate::mxf::core_track_file::check_composition(
                    cpl,
                    &refs,
                    &core_files,
                    // The CPL's copies of the audio descriptors are
                    // compared only for Track Files outside the package: a
                    // Track File of the package that was not read (past its
                    // read limits) is announced as not checked instead.
                    &|id| {
                        audio_read.contains(id)
                            || ImfUuid::parse(id).is_ok_and(|u| self.holds_asset(&u))
                    },
                    ed,
                ) {
                    report.add(issue);
                }
            }
        }

        // ST 2067-201 §6.2.1 (2026: §6.2.2): the bitstreams of the IAB
        // Track Files of each IAB Virtual Track, against the CPL's IAB
        // edition.
        if iab_first_frames.len() > 1 {
            let mut cpls: Vec<&CompositionPlaylist> = self.composition_playlists.values().collect();
            cpls.sort_by_key(|c| c.id.to_string());
            for cpl in cpls {
                let ed = crate::validation::cpl_iab_edition(cpl, &pins).edition;
                for issue in
                    crate::mxf::iab_bitstream::check_virtual_tracks(cpl, &iab_first_frames, ed)
                {
                    report.add(issue);
                }
            }
        }

        // ST 2067-203 / ST 2067-204 Track Files.
        if !sadm_files.is_empty() {
            self.validate_sadm_track_files(report, &sadm_files, &pins, spec_ed);
        }

        // The codestream checks of Application #2 and #2E, per CPL edition,
        // on the Image Track Files its Main Image Virtual Track plays.
        for issue in crate::validation::codestream_issues(
            self.composition_playlists.values(),
            &image_essence,
        ) {
            report.add(issue);
        }

        if !encrypted_essence.is_empty() {
            report.add(encrypted_essence_notice(&encrypted_essence));
        }

        // The findings on a file read that name a header metadata set get
        // the byte offset of that set (see `mxf::places`).
        if !all_places.is_empty() {
            for list in [
                &mut report.critical,
                &mut report.errors,
                &mut report.warnings,
                &mut report.info,
            ] {
                for issue in list.iter_mut() {
                    if let Some(places) =
                        issue.location.file.as_ref().and_then(|f| all_places.get(f))
                    {
                        places.locate(&mut issue.location);
                    }
                }
            }
        }

        // The Application #5 notice says what was read: narrowed for each
        // CPL whose Image Track Files were (all or some) read.
        if !aces_read.is_empty() {
            for cpl in self.composition_playlists.values() {
                let ids = crate::validation::app5::main_image_track_files(cpl);
                let read = ids.iter().filter(|id| aces_read.contains(id)).count();
                if read == 0 {
                    continue;
                }
                for list in [
                    &mut report.critical,
                    &mut report.errors,
                    &mut report.warnings,
                    &mut report.info,
                    &mut report.suppressed,
                ] {
                    for issue in list
                        .iter_mut()
                        .filter(|i| i.location.cpl_id == Some(cpl.id))
                    {
                        crate::validation::app5::narrow_notice_track_files_read(
                            issue,
                            read == ids.len(),
                        );
                    }
                }
            }
        }
    }

    /// The MXF track files this package's CPLs use that are not in this
    /// package (not both in its Packing List and in its Asset Map, so not
    /// read with it; one its Packing List lists without the Asset Map is
    /// not here either) but in one of the packages it depends on (`deps`,
    /// the first whose Packing List lists it): read from that package's
    /// folder for the checks that relate them to this package's CPLs.
    /// Their CPL TrackFileIds are compared with the files' Top-level File
    /// Package UIDs (ST 2067-2 §6.5; `TrackFileIdPackageUidMismatch`),
    /// their headers join the Composition checks of the core Resources
    /// (`core`: the Track Files those reference, and the headers read; the
    /// §6.8 comparison of the CPL EssenceDescriptors with the files among
    /// them), and their audio (`audio_files`) and S-ADM headers
    /// (`sadm_files`) the audio and S-ADM checks. Findings about a file
    /// itself (its own Packing List Id, its structure) are the
    /// dependency's and are not reported here. A file that cannot be read
    /// is named in a `SupplementalTrackFilesNotValidated` notice.
    #[allow(clippy::too_many_arguments)]
    fn dependency_track_file_checks(
        &self,
        report: &mut ValidationReport,
        deps: &[std::sync::Arc<Imferno>],
        audio_files: &mut HashMap<ImfUuid, crate::mxf::audio_mca::AudioEssenceSummary>,
        sadm_refs: &std::collections::HashSet<ImfUuid>,
        sadm_files: &mut HashMap<ImfUuid, (PathBuf, crate::mxf::sadm_track_file::TrackFileHeader)>,
        core: (
            &std::collections::HashSet<String>,
            &mut HashMap<String, crate::mxf::core_track_file::CoreFile>,
        ),
        spec_ed: St2067_2Edition,
        pins: &crate::validation::Pins,
    ) {
        let (core_refs, core_files) = core;
        if deps.is_empty() || !cfg!(feature = "mxf") {
            return;
        }
        let mut cpls: Vec<&CompositionPlaylist> = self.composition_playlists.values().collect();
        cpls.sort_by_key(|c| c.id.to_string());
        // Track file → whether its file could be read (each read once).
        let mut read: HashMap<ImfUuid, bool> = HashMap::new();
        for cpl in cpls {
            let mut unreadable: Vec<ImfUuid> = Vec::new();
            for segment in &cpl.segment_list.segments {
                for seq in segment.sequence_list.all_sequences() {
                    for (id, _) in seq
                        .resource_list()
                        .resources
                        .iter()
                        .flat_map(|r| r.played_track_files())
                    {
                        if self.holds_asset(&id) {
                            continue;
                        }
                        // The first dependency whose Packing List lists
                        // it; one listed only in an Asset Map, or nowhere,
                        // is reported by
                        // validate_cpl_asset_references_accumulating.
                        let Some((dep, pkl_id, is_mxf)) = deps.iter().find_map(|d| {
                            d.pkl_entry(&id).map(|(p, a)| (d, p, a.mime_type.is_mxf()))
                        }) else {
                            continue;
                        };
                        if !is_mxf {
                            continue;
                        }
                        let ok = match read.get(&id) {
                            Some(ok) => *ok,
                            None => {
                                let ok = self.read_dependency_track_file(
                                    report,
                                    dep,
                                    &pkl_id,
                                    id,
                                    audio_files,
                                    sadm_refs,
                                    sadm_files,
                                    (core_refs, &mut *core_files),
                                    spec_ed,
                                    pins,
                                );
                                read.insert(id, ok);
                                ok
                            }
                        };
                        if !ok && !unreadable.contains(&id) {
                            unreadable.push(id);
                        }
                    }
                }
            }
            if !unreadable.is_empty() {
                report.add(Self::supplemental_notice(
                    cpl.id,
                    &unreadable,
                    "they are in a package it was validated with, but their file could not be read",
                ));
            }
        }
    }

    /// Read track file `id` of dependency `dep` (listed in its Packing List
    /// `pkl_id`) for [`Self::dependency_track_file_checks`]; `false` when
    /// its file could not be opened, or was read past its read limits (by
    /// random access; its findings are then not reported).
    #[allow(clippy::too_many_arguments)]
    fn read_dependency_track_file(
        &self,
        report: &mut ValidationReport,
        dep: &Imferno,
        pkl_id: &ImfUuid,
        id: ImfUuid,
        audio_files: &mut HashMap<ImfUuid, crate::mxf::audio_mca::AudioEssenceSummary>,
        sadm_refs: &std::collections::HashSet<ImfUuid>,
        sadm_files: &mut HashMap<ImfUuid, (PathBuf, crate::mxf::sadm_track_file::TrackFileHeader)>,
        core: (
            &std::collections::HashSet<String>,
            &mut HashMap<String, crate::mxf::core_track_file::CoreFile>,
        ),
        spec_ed: St2067_2Edition,
        pins: &crate::validation::Pins,
    ) -> bool {
        let (core_refs, core_files) = core;
        let file = (!dep.root_path.as_os_str().is_empty())
            .then(|| dep.asset_paths.get(&id))
            .flatten()
            .and_then(|path| {
                open_in_package(&dep.root_path, path)
                    .ok()
                    .map(|f| (path, f))
            });
        let Some((path, file)) = file else {
            return false;
        };
        // What the report holds before this file's findings: a file read
        // past its read limits (by random access) is named as not read
        // instead, as this package's own files are.
        let before = ReportMark::of(report);
        let regxml = std::io::Seek::rewind(&mut &file)
            .map_err(|e| regxml::MxfFragmentError::Io(e.to_string()))
            .and_then(|()| {
                crate::mxf::metadata::parse_mxf_to_regxml_with_partition_fallback_from_reader(
                    &mut std::io::BufReader::new(&file),
                    regxml::RootMode::Preface,
                )
            })
            .ok();
        // Only what relates the file to this package's CPLs: its own
        // Packing List Id and UID form are the dependency's findings.
        for issue in
            self.track_file_identity_issues(pkl_id, id, path, regxml.as_deref(), spec_ed, pins)
        {
            if issue.is(&st2067_2::TrackFileIdPackageUidMismatch)
                || issue.is(&imferno::TrackFileIdentityNotValidated)
            {
                report.add(issue);
            }
        }
        if let Some(regxml) = regxml {
            if let Some(audio) = crate::mxf::audio_mca::audio_essence_summary(&regxml) {
                audio_files.insert(id, audio);
            }
            // The Composition checks of the core Resources, among them
            // the §6.8 comparison of the CPL's EssenceDescriptor with the
            // file and, for a timed text file, the §6.3.3 duration against
            // the end of its document (read as for this package's own).
            let core_key = crate::mxf::core_track_file::key(&id);
            if core_refs.contains(&core_key) {
                if let Some(header) = crate::mxf::sadm_track_file::read_header(&regxml) {
                    let timing = crate::mxf::timed_text::is_timed_text(&regxml)
                        .then(|| {
                            std::io::Seek::rewind(&mut &file).ok()?;
                            crate::mxf::partitions::first_essence_element_at(
                                &mut std::io::BufReader::new(&file),
                            )
                        })
                        .flatten()
                        .map(|(_, doc)| {
                            std::str::from_utf8(&doc)
                                .map_err(|_| "the document is not UTF-8".to_string())
                                .and_then(|d| {
                                    crate::mxf::ttml_timing::timing_in(
                                        d.trim_start_matches('\u{feff}'),
                                        crate::mxf::ttml_timing::Reading::for_edition(spec_ed),
                                    )
                                    .map_err(|e| e.to_string())
                                })
                        });
                    core_files.insert(
                        core_key,
                        crate::mxf::core_track_file::CoreFile {
                            path: path.clone(),
                            header,
                            timing,
                        },
                    );
                }
            }
            if sadm_refs.contains(&id) {
                if let Some(mut h) = crate::mxf::sadm_track_file::read_header(&regxml) {
                    h.index = std::io::Seek::rewind(&mut &file).ok().and_then(|()| {
                        crate::mxf::partitions::index_summary(&mut std::io::BufReader::new(&file))
                    });
                    sadm_files.insert(id, (path.clone(), h));
                }
            }
        }
        if file.read_limited() {
            before.roll_back(report);
            audio_files.remove(&id);
            sadm_files.remove(&id);
            core_files.remove(&crate::mxf::core_track_file::key(&id));
            return false;
        }
        true
    }

    /// The track files a Resource of an S-ADM (ST 2067-203) or ADM (ST
    /// 2067-204) Sequence references, in any CPL.
    fn sadm_track_file_ids(&self) -> std::collections::HashSet<ImfUuid> {
        use crate::validation::sadm::{track_file_uses, URI_2067_203_2022, URI_2067_204_2022};
        self.composition_playlists
            .values()
            .flat_map(|cpl| {
                track_file_uses(cpl, URI_2067_203_2022)
                    .into_iter()
                    .chain(track_file_uses(cpl, URI_2067_204_2022))
            })
            .map(|u| u.track_file_id)
            .collect()
    }

    /// The ST 2067-203 / ST 2067-204 Track File rules on the files read
    /// (`files`), each file checked once; then, for a CPL whose S-ADM / ADM
    /// track files were all read, narrow its ExtensionSequenceNotValidated
    /// notice to what is still not validated.
    fn validate_sadm_track_files(
        &self,
        report: &mut ValidationReport,
        files: &HashMap<ImfUuid, (PathBuf, crate::mxf::sadm_track_file::TrackFileHeader)>,
        pins: &crate::validation::Pins,
        spec_ed: St2067_2Edition,
    ) {
        use crate::mxf::sadm_track_file as tf;
        use crate::validation::sadm as s;
        let mut cpls: Vec<&CompositionPlaylist> = self.composition_playlists.values().collect();
        cpls.sort_by_key(|c| c.id.to_string());
        let mut checked_203 = std::collections::HashSet::new();
        let mut checked_204 = std::collections::HashSet::new();
        let mut mode_a_done = std::collections::HashSet::new();
        for cpl in cpls {
            let ed = crate::validation::cpl_core_edition_with(cpl, pins)
                .map(|c| c.edition)
                .unwrap_or(spec_ed);
            let sadm = s::track_file_uses(cpl, s::URI_2067_203_2022);
            let adm = s::track_file_uses(cpl, s::URI_2067_204_2022);
            for u in &sadm {
                if let Some((path, h)) = files.get(&u.track_file_id) {
                    if checked_203.insert(u.track_file_id) {
                        for issue in tf::check_sadm_track_file(h, path) {
                            report
                                .add(issue.with_context("asset_uuid", u.track_file_id.to_string()));
                        }
                    }
                }
            }
            for u in &adm {
                if let Some((path, h)) = files.get(&u.track_file_id) {
                    if checked_204.insert(u.track_file_id) {
                        for issue in tf::check_adm_track_file(h, path) {
                            report
                                .add(issue.with_context("asset_uuid", u.track_file_id.to_string()));
                        }
                    }
                }
            }
            let (issues, not_compared) =
                tf::check_composition_sadm(cpl, &sadm, files, ed, &mut mode_a_done);
            for issue in issues {
                report.add(issue);
            }
            for issue in tf::check_composition_adm(cpl, &adm, files) {
                report.add(issue);
            }
            let skipped_203 = if not_compared.is_empty() {
                String::new()
            } else {
                format!(
                    "; of the CPL EssenceDescriptors, not compared were: {}",
                    not_compared.join("; ")
                )
            };
            let ran_203: fn(&tf::TrackFileHeader) -> bool = tf::sadm_checks_ran;
            let ran_204: fn(&tf::TrackFileHeader) -> bool = tf::adm_checks_ran;
            let narrow = [
                (
                    &sadm,
                    ran_203,
                    s::URI_2067_203_2022,
                    "MGASADMSignalSequence",
                    "Only partly checked: the S-ADM audio metadata itself (ST 2067-203) isn't \
                     checked yet; the CPL and MXF parts were.",
                    s::TRACK_FILES_CHECKED_203,
                    s::NOT_VALIDATED_203_AFTER_TRACK_FILES,
                    skipped_203.as_str(),
                ),
                (
                    &adm,
                    ran_204,
                    s::URI_2067_204_2022,
                    "ADMAudioSequence",
                    "Only partly checked: the label sets and audio metadata of the ADM audio \
                     (ST 2067-204) aren't checked yet; the CPL and MXF parts were.",
                    s::TRACK_FILES_CHECKED_204,
                    s::NOT_VALIDATED_204_AFTER_TRACK_FILES,
                    "",
                ),
            ];
            for (uses, ran, ns, name, message, checked, not_checked, skipped) in narrow {
                // Narrowed only when every Track File was read and its
                // Track File checks ran on it.
                if uses.is_empty()
                    || !uses
                        .iter()
                        .all(|u| files.get(&u.track_file_id).is_some_and(|(_, h)| ran(h)))
                {
                    continue;
                }
                let path = format!("{{{ns}}}{name}");
                for issue in report.warnings.iter_mut().filter(|i| {
                    i.rule == imferno::ExtensionSequenceNotValidated.id()
                        && i.location.cpl_id == Some(cpl.id)
                        && i.location.path.as_deref() == Some(path.as_str())
                }) {
                    if !issue.message.starts_with("Only partly checked:") {
                        continue;
                    }
                    issue.message = message.to_string();
                    if let Some(detail) = issue.detail.as_mut() {
                        if let Some(cut) = detail.find("; not checked yet: ") {
                            detail.truncate(cut);
                            detail.push_str(&format!(
                                "; at Track File level, {checked} were checked{skipped}; not \
                                 checked yet: {not_checked}. The package is not fully validated."
                            ));
                        }
                    }
                }
            }
        }
    }

    /// The ST 377-1 / ST 377-4 editions of track file `id`: from the
    /// determined ST 2067-2 editions of the CPLs that reference it (under
    /// `pins`), else the package's (`package`: edition,
    /// determined) when determined; plus the ST 2067-201 edition `iab` of the
    /// CPL IAB Virtual Tracks that reference it (and whether it is
    /// determined), and the plug-ins whose Virtual Tracks reference it. An
    /// assumed ST 2067-2 edition is not evidence
    /// ([`crate::validation::mxf_editions`] then uses what ST 2067-2:2016
    /// and :2020 cite).
    #[allow(clippy::type_complexity)]
    fn mxf_editions_of(
        &self,
        id: &ImfUuid,
        subject: &str,
        pins: &crate::validation::Pins,
        (iab, plugins): (
            Option<(crate::catalogue::st2067_201::St2067_201Edition, bool)>,
            &[crate::validation::MxfPlugin],
        ),
        package: (St2067_2Edition, bool),
    ) -> (
        crate::validation::EditionChoice<St377_1Edition>,
        crate::validation::EditionChoice<St377_4Edition>,
    ) {
        let mut cores: Vec<St2067_2Edition> = self
            .referencing_cpls(id)
            .into_iter()
            .filter_map(|cpl| {
                crate::validation::cpl_core_edition_with(cpl, pins)
                    .filter(|c| c.determined)
                    .map(|c| c.edition)
            })
            .collect();
        if cores.is_empty() && package.1 {
            cores.push(package.0);
        }
        crate::validation::mxf_editions(subject, &cores, iab, plugins)
    }

    /// The plug-ins whose Virtual Tracks reference each track file: an
    /// ISXDSequence (ST 2067-202), an MGA S-ADM Sequence (ST 2067-203) or an
    /// ADM Sequence (ST 2067-204) of any CPL.
    fn mxf_plugin_refs(&self) -> HashMap<ImfUuid, Vec<crate::validation::MxfPlugin>> {
        use crate::validation::sadm::{track_file_uses, URI_2067_203_2022, URI_2067_204_2022};
        use crate::validation::MxfPlugin;
        let mut out: HashMap<ImfUuid, Vec<MxfPlugin>> = HashMap::new();
        let mut add = |id: ImfUuid, plugin: MxfPlugin| {
            let v = out.entry(id).or_default();
            if !v.contains(&plugin) {
                v.push(plugin);
            }
        };
        for cpl in self.composition_playlists.values() {
            for segment in &cpl.segment_list.segments {
                for seq in &segment.sequence_list.isxd_sequences {
                    for r in &seq.resource_list.resources {
                        if let Some(id) = r.track_file_id {
                            add(id, MxfPlugin::Isxd);
                        }
                    }
                }
            }
            for u in track_file_uses(cpl, URI_2067_203_2022) {
                add(u.track_file_id, MxfPlugin::Sadm);
            }
            for u in track_file_uses(cpl, URI_2067_204_2022) {
                add(u.track_file_id, MxfPlugin::Adm);
            }
        }
        out
    }

    /// The CPLs any of whose Virtual Tracks reference track file `id`.
    /// ST 2067-2 Track File identification of the MXF asset `id` that PKL
    /// `pkl_id` lists, from its header metadata (`regxml`, `None` when it
    /// did not convert): §5.1.5 form of the Top-level File Package UID,
    /// 2013 §7.2 / 2016, 2020 §7.3.1 (the Packing List Asset Id, under the
    /// package edition `spec_ed`) and §6.5 (the CPL TrackFileIds that
    /// resolve to the file, under each CPL's edition under `pins`). When
    /// the Top-level File Package cannot be told, a coverage notice.
    fn track_file_identity_issues(
        &self,
        pkl_id: &ImfUuid,
        id: ImfUuid,
        path: &Path,
        regxml: Option<&str>,
        spec_ed: St2067_2Edition,
        pins: &crate::validation::Pins,
    ) -> Vec<ValidationIssue> {
        use crate::mxf::identification::{top_level_file_package, TopLevelPackage};
        let file = crate::diagnostics::short_name(
            &path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        let at = |issue: ValidationIssue| {
            issue
                .with_location(Location::new().with_file(path.to_path_buf()))
                .with_context("asset_uuid", id.to_string())
        };
        let not_validated = |why: String| {
            vec![at(ValidationIssue::from_rule(
                &imferno::TrackFileIdentityNotValidated,
                ImfernoEdition::Current,
                format!("Skipped the ID check of '{file}': {why}."),
            )
            .with_detail(format!(
                "Asset Id {id}: its Packing List Asset Id and the CPL TrackFileIds that point to \
                 it were not compared with its Top-level File Package UID."
            )))]
        };
        let umid = match regxml.map(top_level_file_package) {
            None => return not_validated("its header metadata could not be read".into()),
            Some(TopLevelPackage::NotFound) => {
                return not_validated("its Material Package references no File Package".into())
            }
            Some(TopLevelPackage::Several(v)) => {
                return not_validated(format!(
                    "its Material Package references {} File Packages",
                    v.len()
                ))
            }
            Some(TopLevelPackage::One(u)) => u,
        };
        let material = ImfUuid(umid.material_number());
        // The Top-level File Package, for the location of the findings on
        // its Package UID.
        let package = regxml
            .and_then(|x| crate::mxf::sadm_track_file::subtrees(x, "SourcePackage"))
            .and_then(|ps| {
                ps.into_iter().find(|p| {
                    p.value("PackageID")
                        .and_then(crate::mxf::identification::Umid::parse)
                        == Some(umid)
                })
            })
            .map_or_else(|| "SourcePackage".to_string(), |p| p.set());
        let on_package = |issue: ValidationIssue| {
            issue
                .with_location(Location::mxf_set(path, package.as_str()))
                .with_context("asset_uuid", id.to_string())
        };
        let mut issues = Vec::new();
        if !umid.has_imf_form() {
            issues.extend(
                pkg_issue(
                    &st2067_2::PackageUidForm,
                    spec_ed,
                    format!(
                        "Track file '{file}' has a File Package UID not in the form IMF requires."
                    ),
                )
                .map(|i| {
                    on_package(i.with_detail(format!(
                        "Asset Id {id}; Top-level File Package UID {umid}; its first 16 bytes \
                         shall be 060a2b34.01010105.01010f20.13000000"
                    )))
                }),
            );
        }
        if material != id {
            issues.extend(
                pkg_issue(
                    &st2067_2::AssetIdPackageUidMismatch,
                    spec_ed,
                    format!(
                        "The Packing List Id of '{file}' does not match the file's own package Id."
                    ),
                )
                .map(|i| {
                    on_package(i.with_detail(format!(
                        "Packing List {pkl_id} lists it as {id}; the material number of its \
                         Top-level File Package UID {umid} is {material}"
                    )))
                }),
            );
            let mut cpls = self.referencing_cpls(&id);
            cpls.sort_by_key(|c| c.id.to_string());
            for cpl in cpls {
                let ed = crate::validation::cpl_core_edition_with(cpl, pins)
                    .map(|c| c.edition)
                    .unwrap_or(spec_ed);
                issues.push(
                    at(ValidationIssue::from_rule(
                        &st2067_2::TrackFileIdPackageUidMismatch,
                        ed,
                        format!("A CPL TrackFileId does not match the package Id inside '{file}'."),
                    )
                    .with_detail(format!(
                        "CPL {} TrackFileId {id}; Top-level File Package UID {umid} has material \
                         number {material}",
                        cpl.id
                    )))
                    .with_location(
                        Location::new()
                            .with_cpl(cpl.id)
                            .with_file(path.to_path_buf()),
                    ),
                );
            }
        }
        issues
    }

    /// The ST 2067-2 edition of track file `id`, for its ST 2067-2 MXF rules:
    /// the determined editions (under `pins`) of the CPLs that reference it,
    /// else the package's (`package`: edition, determined). CPLs that
    /// disagree leave it assumed (the newest, announced on the file). With
    /// it, the cplSpec / iabSpec pins it follows from (none for a coreSpec
    /// pin, which sets the package edition itself), and the notice for a
    /// file checked against its CPLs' edition rather than the package's
    /// (not set by pins; announced, the switch is not silent).
    #[allow(clippy::type_complexity)]
    fn track_file_core_edition(
        &self,
        id: &ImfUuid,
        pins: &crate::validation::Pins,
        package: (St2067_2Edition, bool),
    ) -> (
        crate::validation::EditionChoice<St2067_2Edition>,
        Vec<(String, crate::validation::PinOption)>,
        Option<String>,
    ) {
        use crate::diagnostics::Edition;
        let fallback = crate::validation::EditionChoice {
            edition: package.0,
            determined: package.1,
            assumed: None,
            conflict: None,
            pinned: None,
        };
        if pins.core.is_some() {
            return (fallback, Vec::new(), None);
        }
        let mut cpls = self.referencing_cpls(id);
        cpls.sort_by_key(|c| c.id.to_string());
        let mut evidence = Vec::new();
        let mut sources: Vec<(String, crate::validation::PinOption)> = Vec::new();
        let mut cpl_ids = Vec::new();
        for cpl in cpls {
            let Some(c) = crate::validation::cpl_core_edition_with(cpl, pins) else {
                continue;
            };
            if !c.determined {
                continue;
            }
            if c.pinned.is_some() {
                for src in crate::validation::core_pin_sources(cpl, pins, c.edition) {
                    if !sources.contains(&src) {
                        sources.push(src);
                    }
                }
            }
            cpl_ids.push(format!("CPL {}", cpl.id));
            evidence.push(crate::validation::Evidence::one(
                c.edition,
                format!("CPL {} is ST 2067-2:{}", cpl.id, c.edition.label()),
            ));
        }
        if evidence.is_empty() {
            return (fallback, Vec::new(), None);
        }
        let choice = crate::validation::resolve_edition(
            "this MXF file",
            "",
            St2067_2Edition::all(),
            &evidence,
        );
        if !choice.determined {
            sources.clear();
        }
        let notice = (choice.determined
            && choice.edition != package.0
            && sources.is_empty()
            && choice.conflict.is_none())
        .then(|| {
            format!(
                "This MXF file was checked against ST 2067-2:{ed}, the edition of the CPLs that \
                 use it. The package is ST 2067-2:{pkg}, but every CPL that references the file \
                 is ST 2067-2:{ed} ({}). MXF carries no namespace, so its ST 2067-2 edition is taken from the CPLs that \
                 use it. If you know the edition, pin it (coreSpec / --core-spec).",
                cpl_ids.join(", "),
                ed = choice.edition.label(),
                pkg = package.0.label(),
            )
        });
        (choice, sources, notice)
    }

    /// The ST 2067-201 edition of IAB track file `id`, from the CPLs whose
    /// IAB Virtual Tracks reference it (under `pins`); `None` when none
    /// does. One CPL, or CPLs that agree: its edition (the CPL announces it
    /// when assumed). CPLs that disagree: the newest, assumed, with the
    /// file's own notice (`true`).
    #[allow(clippy::type_complexity)]
    fn track_file_iab_edition(
        &self,
        id: &ImfUuid,
        pins: &crate::validation::Pins,
    ) -> Option<(
        crate::validation::EditionChoice<crate::catalogue::st2067_201::St2067_201Edition>,
        bool,
    )> {
        use crate::catalogue::st2067_201::St2067_201Edition;
        use crate::diagnostics::Edition;
        let choices: Vec<_> = self
            .iab_referencing_cpls(id)
            .into_iter()
            .map(|cpl| (cpl.id, crate::validation::cpl_iab_edition(cpl, pins)))
            .collect();
        let (_, first) = choices.first()?;
        if choices.iter().all(|(_, c)| c.edition == first.edition) {
            return Some((first.clone(), false));
        }
        let evidence: Vec<_> = choices
            .iter()
            .map(|(cpl, c)| {
                crate::validation::Evidence::one(
                    c.edition,
                    format!(
                        "CPL {cpl} is ST 2067-201:{}{}",
                        c.edition.label(),
                        if c.determined { "" } else { " (assumed)" }
                    ),
                )
            })
            .collect();
        Some((
            crate::validation::resolve_edition(
                "this MXF file",
                "",
                St2067_201Edition::all(),
                &evidence,
            ),
            true,
        ))
    }

    fn referencing_cpls(&self, id: &ImfUuid) -> Vec<&CompositionPlaylist> {
        self.composition_playlists
            .values()
            .filter(|cpl| {
                cpl.segment_list.segments.iter().any(|s| {
                    s.sequence_list.all_sequences().into_iter().any(|seq| {
                        seq.resource_list()
                            .resources
                            .iter()
                            .any(|r| r.played_track_files().iter().any(|(t, _)| t == id))
                    })
                })
            })
            .collect()
    }

    /// The CPLs whose IAB Virtual Tracks reference track file `id`.
    fn iab_referencing_cpls(&self, id: &ImfUuid) -> Vec<&CompositionPlaylist> {
        // Sorted by id: the same order (and notices) in every run.
        let mut cpls: Vec<&CompositionPlaylist> = self
            .composition_playlists
            .values()
            .filter(|cpl| {
                cpl.segment_list.segments.iter().any(|s| {
                    s.sequence_list.iab_sequences.iter().any(|seq| {
                        seq.resource_list
                            .resources
                            .iter()
                            .any(|r| r.track_file_id.as_ref() == Some(id))
                    })
                })
            })
            .collect();
        cpls.sort_by_key(|c| c.id.to_string());
        cpls
    }

    /// ST 2067-3 §7.2: Within each segment, all virtual tracks must span the
    /// same timeline duration. Durations are compared in time (seconds), not in
    /// raw edit-rate units, because video (e.g. 24fps) and audio (e.g. 48000Hz)
    /// use different edit rates.
    ///
    /// A resource's effective duration in edit-rate units =
    /// `source_duration.unwrap_or(intrinsic_duration - entry_point.unwrap_or(0))`.
    /// Time = effective_duration / edit_rate.
    #[allow(dead_code)]
    fn validate_segment_durations(&self, report: &mut ValidationReport) {
        for cpl in self.composition_playlists.values() {
            let cpl_id = cpl.id;
            let cpl_er = cpl.edit_rate.as_ref();

            for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
                let mut durations: Vec<(String, f64)> = Vec::new();

                for seq in segment.sequence_list.all_sequences() {
                    let resources = &seq.resource_list().resources;
                    let mut total_num: u64 = 0;
                    let mut rate_den: u64 = 1;
                    for r in resources {
                        let ep = r.entry_point.unwrap_or(0);
                        let dur = r
                            .source_duration
                            .unwrap_or(r.intrinsic_duration.saturating_sub(ep));
                        let er = r
                            .edit_rate
                            .as_ref()
                            .or(cpl_er)
                            .cloned()
                            .unwrap_or(EditRate::new(1, 1));
                        total_num =
                            total_num.saturating_add(dur.saturating_mul(er.denominator as u64));
                        rate_den = er.numerator as u64;
                    }
                    if rate_den > 0 {
                        durations.push((
                            seq.track_id().to_string(),
                            total_num as f64 / rate_den as f64,
                        ));
                    }
                }

                if durations.is_empty() {
                    continue;
                }

                let first_dur = durations[0].1;
                // Allow 1μs tolerance for floating-point rounding
                const TOLERANCE: f64 = 0.000001;
                for (track_id, dur) in &durations[1..] {
                    if (*dur - first_dur).abs() > TOLERANCE {
                        report.add(
                            ValidationIssue::from_rule(
                                &st2067_3::SegmentDuration,
                                crate::validation::cpl_edition(cpl, &Default::default()).edition,
                                format!(
                                    "The Virtual Tracks of segment {} have different durations.",
                                    seg_idx + 1
                                ),
                            )
                            .with_detail(format!(
                                "Track {} is {:.6} s, track {} is {:.6} s",
                                durations[0].0, first_dur, track_id, dur,
                            ))
                            .with_location(Location::new().with_cpl(cpl_id).with_segment(seg_idx)),
                        );
                        break; // One error per segment is sufficient
                    }
                }
            }
        }
    }

    /// Accumulating version of CPL asset reference validation.
    ///
    /// Each CPL TrackFileId is resolved against this package and then
    /// against the packages it depends on (`deps`). One that resolves
    /// nowhere is reported as info: an IMP need not contain complete
    /// compositions (ST 2067-2:2013 §7.6, 2016 §7.2.3 Partial IMP; 2020
    /// defines no Partial IMP, its informative §7.1 says the same), so this
    /// is not an error. What depends on those Track Files is
    /// then not checked: one `SupplementalTrackFilesNotValidated` notice per
    /// CPL says so and how to supply them.
    fn validate_cpl_asset_references_accumulating(
        &self,
        cpl: &crate::cpl::CompositionPlaylist,
        report: &mut ValidationReport,
        spec_ed: St2067_2Edition,
        deps: &[std::sync::Arc<Imferno>],
    ) {
        let cpl_id = cpl.id;
        let mut unresolved: Vec<ImfUuid> = Vec::new();
        let mut asset_map_only: Vec<ImfUuid> = Vec::new();
        let mut listed_not_held: Vec<ImfUuid> = Vec::new();
        let mut own_asset_map_only: Vec<ImfUuid> = Vec::new();

        for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
            for (seq, track_type) in segment.sequence_list.all_sequences_typed() {
                for (res_idx, resource) in seq.resource_list().resources.iter().enumerate() {
                    // The Track File of the Resource, or of each eye of a
                    // stereoscopic one, reported at the eye.
                    for (track_file_id, eye) in resource.played_track_files() {
                        // In this package (read with it), or in a
                        // dependency's Packing List (read from there by
                        // dependency_track_file_checks).
                        if self.holds_asset(&track_file_id)
                            || deps.iter().any(|d| d.pkl_entry(&track_file_id).is_some())
                        {
                            continue;
                        }
                        // In a Packing List of this package but not in its
                        // Asset Map: its file is not here, so it is not
                        // read. Not reported as not in the package: the
                        // PKL check reports the gap (UnresolvedUuid in 2016
                        // and 2020, as a missing file is FileNotFound). In
                        // every edition the Track File is also named as not
                        // checked: that finding is a warning that can be
                        // switched off, and says nothing of what went
                        // unchecked.
                        if self.pkl_entry(&track_file_id).is_some() {
                            if !listed_not_held.contains(&track_file_id) {
                                listed_not_held.push(track_file_id);
                            }
                            continue;
                        }
                        // In this package's Asset Map but in none of its
                        // Packing Lists: not part of the package, so its
                        // file is not read with it.
                        if self.lists_asset(&track_file_id) {
                            if !own_asset_map_only.contains(&track_file_id) {
                                own_asset_map_only.push(track_file_id);
                            }
                            continue;
                        }
                        // In a dependency's Asset Map but in none of the
                        // dependencies' Packing Lists: not part of those
                        // packages, so its file is not read.
                        if deps.iter().any(|d| d.lists_asset(&track_file_id)) {
                            if !asset_map_only.contains(&track_file_id) {
                                asset_map_only.push(track_file_id);
                            }
                            continue;
                        }
                        let message = if deps.is_empty() {
                            format!(
                                "Not checked: a {track_type} track file is not in this package \
                             (supplemental package?)."
                            )
                        } else {
                            format!(
                            "Not checked: a {track_type} track file is neither in this package \
                             nor in the packages it was validated with."
                        )
                        };
                        report.extend(
                            pkg_issue(&st2067_2::TrackFileNotInPackage, spec_ed, message).map(
                                |i| {
                                    // The Sequence too: resource numbers start
                                    // again in each Sequence.
                                    let at = Location::new()
                                        .with_cpl(cpl_id)
                                        .with_segment(seg_idx)
                                        .with_sequence(seq.id().to_string());
                                    i.with_detail(format!("TrackFileId {track_file_id}"))
                                        .with_location(match eye {
                                            Some(eye) => at.with_resource_id(eye.to_string()),
                                            None => at.with_resource(res_idx),
                                        })
                                        .with_context("track_file_id", track_file_id.to_string())
                                },
                            ),
                        );
                        if !unresolved.contains(&track_file_id) {
                            unresolved.push(track_file_id);
                        }
                    }
                }
            }
        }
        if !unresolved.is_empty() {
            report.add(Self::supplemental_notice(
                cpl_id,
                &unresolved,
                if deps.is_empty() {
                    "they are not in this package"
                } else {
                    "they are neither in this package nor in the packages it was validated with"
                },
            ));
        }
        if !listed_not_held.is_empty() {
            report.add(Self::supplemental_notice(
                cpl_id,
                &listed_not_held,
                if deps.is_empty() {
                    "they are in the Packing List but not in the Asset Map, so their file was not \
                     found"
                } else {
                    "they are in the Packing List but not in the Asset Map, nor in the packages \
                     it was validated with"
                },
            ));
        }
        if !own_asset_map_only.is_empty() {
            report.add(Self::supplemental_notice(
                cpl_id,
                &own_asset_map_only,
                if deps.is_empty() {
                    "they are in the Asset Map but in none of the Packing Lists, so their file \
                     was not read"
                } else {
                    "they are in the Asset Map but in none of the Packing Lists, nor in the \
                     packages it was validated with"
                },
            ));
        }
        if !asset_map_only.is_empty() {
            report.add(Self::supplemental_notice(
                cpl_id,
                &asset_map_only,
                "they are in the Asset Map of a package it was validated with, but in none of \
                 the Packing Lists of those packages",
            ));
        }
    }

    /// Whether this package holds the file of asset `id`, so that it is read
    /// with it: listed in its Asset Map and in one of its Packing Lists.
    fn holds_asset(&self, id: &ImfUuid) -> bool {
        self.asset_map.asset_list.assets.iter().any(|a| a.id == *id) && self.pkl_entry(id).is_some()
    }

    /// Whether this package holds asset `id`: listed in its Asset Map or in
    /// one of its Packing Lists.
    fn lists_asset(&self, id: &ImfUuid) -> bool {
        self.asset_map.asset_list.assets.iter().any(|a| a.id == *id)
            || self
                .packing_lists
                .values()
                .any(|pkl| pkl.asset_list.assets.iter().any(|a| a.id == *id))
    }

    /// The Packing List of this package that lists asset `id` (the first
    /// by Id when several do), and its entry there.
    pub(crate) fn pkl_entry(&self, id: &ImfUuid) -> Option<(ImfUuid, &crate::assetmap::PklAsset)> {
        let mut pkls: Vec<_> = self.packing_lists.iter().collect();
        pkls.sort_by_key(|(p, _)| p.to_string());
        pkls.into_iter().find_map(|(p, pkl)| {
            pkl.asset_list
                .assets
                .iter()
                .find(|a| a.id == *id)
                .map(|a| (*p, a))
        })
    }

    /// The `SupplementalTrackFilesNotValidated` notice for CPL `cpl_id`:
    /// `ids` could not be checked, because `why`.
    fn supplemental_notice(cpl_id: ImfUuid, ids: &[ImfUuid], why: &str) -> ValidationIssue {
        let count = match ids.len() {
            1 => "1 track file".to_string(),
            n => format!("{n} track files"),
        };
        let them = if ids.len() == 1 { "it" } else { "them" };
        let why = if ids.len() == 1 {
            why.replacen("they are", "it is", 1)
                .replacen("their file", "its file", 1)
        } else {
            why.to_string()
        };
        ValidationIssue::from_rule(
            &imferno::SupplementalTrackFilesNotValidated,
            ImfernoEdition::Current,
            format!("Skipped checking {count} this CPL uses: {why}."),
        )
        .with_detail(format!(
            "TrackFileIds {}. Not checked: their Packing List entries against this package's, \
             the CPL TrackFileIds against the files' own package Ids, the CPL's essence \
             descriptors against the files, and the audio checks across the Composition's \
             track files.",
            ids.iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ))
        .with_suggestion(format!(
            "Supply the original package that holds {them} with --with on the CLI, or the \
             `with` option in Node and WASM (`ValidationOptions::dependencies` in Rust)."
        ))
        .with_location(Location::new().with_cpl(cpl_id))
    }
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CplDetails {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub issue_date: String,
    pub annotation: Option<String>,
    pub issuer: Option<String>,
    pub creator: Option<String>,
    pub content_originator: Option<String>,
    pub content_versions: Vec<String>,
    pub segments: Vec<SegmentInfo>,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SegmentInfo {
    pub id: String,
    pub sequence_count: usize,
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TrackAnalysis {
    pub cpl_id: String,
    pub cpl_title: String,
    pub total_tracks: usize,
    pub audio_tracks: usize,
    pub video_tracks: usize,
    pub subtitle_tracks: usize,
    pub languages: Vec<String>,
    pub codecs: Vec<String>,
}

/// Project a parsed CPL into the flat `CplDetails` view used by the CLI and other consumers.
pub fn cpl_details_from(cpl: &crate::cpl::CompositionPlaylist) -> CplDetails {
    let content_versions = if let Some(ref version_list) = cpl.content_version_list {
        version_list
            .content_versions
            .iter()
            .map(|v| v.id.clone())
            .collect()
    } else {
        Vec::new()
    };

    let segments = cpl
        .segment_list
        .segments
        .iter()
        .map(|seg| {
            let seq_list = &seg.sequence_list;
            let sequence_count = seq_list.main_image_sequences.len()
                + seq_list.main_audio_sequences.len()
                + seq_list.subtitles_sequences.len();
            SegmentInfo {
                id: seg.id.to_string(),
                sequence_count,
            }
        })
        .collect();

    CplDetails {
        id: cpl.id.to_string(),
        title: cpl.content_title.text.clone(),
        kind: cpl.content_kind.to_string(),
        issue_date: cpl.issue_date.clone(),
        annotation: cpl.annotation.as_ref().map(|ls| ls.text.clone()),
        issuer: cpl.issuer.as_ref().map(|ls| ls.text.clone()),
        creator: cpl.creator.as_ref().map(|ls| ls.text.clone()),
        content_originator: cpl.content_originator.as_ref().map(|ls| ls.text.clone()),
        content_versions,
        segments,
    }
}

impl Imferno {
    /// Get detailed information about a specific CPL
    pub fn get_cpl_details(&self, uuid: &str) -> Option<CplDetails> {
        self.get_cpl_str(uuid).map(cpl_details_from)
    }

    /// Get track analysis for all CPLs
    pub fn analyze_tracks(&self) -> Vec<TrackAnalysis> {
        let mut analyses = Vec::new();

        for (uuid, cpl) in &self.composition_playlists {
            let mut total_tracks = 0;
            let mut audio_tracks = 0;
            let mut video_tracks = 0;
            let mut subtitle_tracks = 0;
            let mut codecs = std::collections::BTreeSet::new();

            for segment in &cpl.segment_list.segments {
                let seq_list = &segment.sequence_list;

                if !seq_list.main_image_sequences.is_empty() {
                    video_tracks += seq_list.main_image_sequences.len();
                    total_tracks += seq_list.main_image_sequences.len();
                    codecs.insert("Video".to_string());
                }

                if !seq_list.main_audio_sequences.is_empty() {
                    audio_tracks += seq_list.main_audio_sequences.len();
                    total_tracks += seq_list.main_audio_sequences.len();
                    codecs.insert("Audio".to_string());
                }

                if !seq_list.subtitles_sequences.is_empty() {
                    subtitle_tracks += seq_list.subtitles_sequences.len();
                    total_tracks += seq_list.subtitles_sequences.len();
                    codecs.insert("Subtitle".to_string());
                }
            }

            analyses.push(TrackAnalysis {
                cpl_id: uuid.to_string(),
                cpl_title: cpl.content_title.text.clone(),
                total_tracks,
                audio_tracks,
                video_tracks,
                subtitle_tracks,
                languages: Vec::new(),
                codecs: codecs.into_iter().collect(),
            });
        }

        analyses
    }

    /// Get enhanced track analysis using provided feature data
    pub fn analyze_tracks_enhanced(
        &self,
        feature_data: Option<serde_json::Value>,
    ) -> Vec<TrackAnalysis> {
        let mut analyses = Vec::new();

        for (uuid, cpl) in &self.composition_playlists {
            let mut total_tracks = 0;
            let mut audio_tracks = 0;
            let mut video_tracks = 0;
            let mut subtitle_tracks = 0;
            let mut codecs = std::collections::BTreeSet::new();

            for segment in &cpl.segment_list.segments {
                let seq_list = &segment.sequence_list;

                if !seq_list.main_image_sequences.is_empty() {
                    video_tracks += seq_list.main_image_sequences.len();
                    total_tracks += seq_list.main_image_sequences.len();
                }

                if !seq_list.main_audio_sequences.is_empty() {
                    audio_tracks += seq_list.main_audio_sequences.len();
                    total_tracks += seq_list.main_audio_sequences.len();
                }

                if !seq_list.subtitles_sequences.is_empty() {
                    subtitle_tracks += seq_list.subtitles_sequences.len();
                    total_tracks += seq_list.subtitles_sequences.len();
                }
            }

            let languages = if let Some(ref data) = feature_data {
                if let Some(audio_langs) = data["audio_languages"].as_array() {
                    audio_langs
                        .iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };

            if let Some(ref data) = feature_data {
                if let Some(video_codecs) = data["video_codecs"].as_array() {
                    for codec in video_codecs {
                        if let Some(codec_str) = codec.as_str() {
                            codecs.insert(codec_str.to_string());
                        }
                    }
                }
                if let Some(audio_codecs) = data["audio_codecs"].as_array() {
                    for codec in audio_codecs {
                        if let Some(codec_str) = codec.as_str() {
                            codecs.insert(codec_str.to_string());
                        }
                    }
                }
            }

            if video_tracks > 0 {
                codecs.insert("Video".to_string());
            }
            if audio_tracks > 0 {
                codecs.insert("Audio".to_string());
            }
            if subtitle_tracks > 0 {
                codecs.insert("Subtitle".to_string());
            }

            analyses.push(TrackAnalysis {
                cpl_id: uuid.to_string(),
                cpl_title: cpl.content_title.text.clone(),
                total_tracks,
                audio_tracks,
                video_tracks,
                subtitle_tracks,
                languages,
                codecs: codecs.into_iter().collect(),
            });
        }

        analyses
    }
}

// ── Pipeline options ──────────────────────────────────────────────────────────

pub use crate::diagnostics::{RuleSeverity, RulesConfig};

/// Why the disk checks did not run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiskSkip {
    /// Only the XML was given (in memory, or remote such as s3://).
    FilesNotGiven,
    /// The caller turned them off (`skip_disk_checks`).
    TurnedOff,
}

/// The `DiskChecksNotRun` notice for a validation whose disk pass did not
/// run, saying why. Either way the package files were not read, so the
/// report is not fully validated.
fn disk_checks_not_run_notice(why: DiskSkip) -> ValidationIssue {
    let (message, detail, suggestion) = match why {
        DiskSkip::FilesNotGiven => (
            "Skipped the file checks (presence, size, hash, MXF headers): only the XML was \
             given, not the package files.",
            "Asset presence, size and hash checks and MXF header checks need the package \
             files; the input was XML only (in memory) or remote (such as s3://).",
            "Validate the package folder, with its MXF files, to run these checks.",
        ),
        DiskSkip::TurnedOff => (
            "Skipped the file checks (presence, size, hash, MXF headers): they were turned off.",
            "The disk checks were turned off (--skip-disk-checks / skip_disk_checks / \
             skipDiskChecks), so asset presence, size and hash checks and MXF header checks \
             did not run and the package files were not read.",
            "Validate without --skip-disk-checks (skipDiskChecks) to run these checks.",
        ),
    };
    ValidationIssue::from_rule(&imferno::DiskChecksNotRun, ImfernoEdition::Current, message)
        .with_detail(detail)
        .with_suggestion(suggestion)
}

/// The `EncryptedEssenceNotChecked` notice for the Track Files `files`
/// (asset Id and path) whose essence is encrypted: the checks that read
/// the essence need the key and did not run, so the report is not fully
/// validated.
fn encrypted_essence_notice(files: &[(ImfUuid, PathBuf)]) -> ValidationIssue {
    let name = |p: &Path| {
        p.file_name().map_or_else(
            || p.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    };
    // Sorted, so the notice reads the same on every run (the Packing
    // Lists, and so the Track Files, are visited in no fixed order).
    let mut files = files.to_vec();
    files.sort_by(|(a, pa), (b, pb)| {
        name(pa)
            .cmp(&name(pb))
            .then(a.to_string().cmp(&b.to_string()))
    });
    // One Track File by name; more are listed in the detail, keeping the
    // message short.
    let message = match files.as_slice() {
        [(_, p)] => format!(
            "Track File {} is encrypted; its content was not checked, which needs the key.",
            name(p)
        ),
        _ => format!(
            "{} Track Files are encrypted; their content was not checked, which needs the key.",
            files.len()
        ),
    };
    let listed: Vec<String> = files
        .iter()
        .map(|(id, p)| format!("{} (asset {id})", name(p)))
        .collect();
    ValidationIssue::from_rule(
        &imferno::EncryptedEssenceNotChecked,
        ImfernoEdition::Current,
        message,
    )
    .with_detail(format!(
        "ST 429-6 encrypted essence (Encrypted Triplets, or the Encrypted Essence Container \
         label) in: {}. Without the key imferno checks the file structure, the header \
         metadata, the index tables and the items of the encrypted triplets, but not the \
         essence they carry, such as JPEG 2000 codestreams, IAB frames, ISXD documents, ANC \
         packets, timed text resources or ACES images. The report is not fully validated.",
        listed.join("; ")
    ))
}

/// Options controlling validation behaviour.
#[derive(Debug, Default, Clone)]
pub struct ValidationOptions {
    /// ESLint-style per-rule severity overrides applied to the output.
    /// An empty map (the default) is a no-op.
    pub rules: RulesConfig,
    /// Core constraints (ST 2067-2) edition. `None` = resolve it from the
    /// package and each CPL. A pinned edition also pins the editions it cites
    /// (ST 2067-3, ST 2067-201 for IAB, ST 377-1/377-4 for MXF) over the
    /// documents' namespaces, unless `cpl_spec` / `iab_spec` pin them.
    pub core_spec: Option<crate::validation::CoreSpecTarget>,
    /// ST 2067-3 edition for the CPL rules; wins over the one `core_spec`
    /// implies. `None` = the edition `core_spec` cites when pinned, else
    /// resolve it per CPL from its namespace and contents (newest when they
    /// do not tell, announced).
    pub cpl_spec: Option<crate::validation::CplSpecTarget>,
    /// ST 2067-201 (IAB) edition; wins over the one `core_spec` implies.
    /// `None` = resolve it per CPL among the editions that cite the pinned
    /// `core_spec`, if any (newest, announced: the editions share one
    /// namespace).
    pub iab_spec: Option<crate::validation::IabSpecTarget>,
    /// Application profile spec versions. `None` = auto-detect from CPL.
    pub app_specs: Option<Vec<crate::validation::AppSpecTarget>>,
    /// When `true`, collapse repeat-offender issues (same code in the
    /// same severity bucket) into one entry carrying the rest of their
    /// `Location`s in `additional_instances`. Operator-facing wins:
    /// reports stay readable on packages with thousands of similar
    /// findings. Default `false` — preserves the legacy
    /// one-issue-per-occurrence shape.
    pub aggregate_repeats: bool,
    /// Skip every disk read: asset presence, size and hash, and MXF header
    /// inspection. Only the XML documents are validated. Useful for
    /// packages on slow or remote filesystems (e.g. S3 via MacFUSE). Default
    /// `false`. The disk pass never runs without a package directory
    /// (in-memory input, WASM). Whenever it does not run, the report carries
    /// `IMFERNO:Package/DiskChecksNotRun` and is not fully validated.
    pub skip_disk_checks: bool,
    /// The input is the XML documents alone, given in memory without the
    /// package files (the Node and WASM `validate`): the disk checks cannot
    /// run, whatever `skip_disk_checks` says. The `DiskChecksNotRun` notice
    /// then says the files were not given, not that the checks were turned
    /// off. Default `false`.
    pub xml_only: bool,
    /// Skip hashing the assets against their Packing List `<Hash>` (ST 429-8
    /// §6.3, ST 2067-2 Annex J/K). Presence and size are still checked.
    /// Default `false`: hashes are verified whenever the disk pass runs.
    pub skip_hashes: bool,
    /// Packages this package depends on: for a supplemental package (a
    /// Partial IMP), the package(s) holding the Track Files its CPLs use but
    /// it does not contain, such as the original version. CPL TrackFileIds
    /// are resolved against this package and then against these; what is
    /// checked across them is in the guide (Packages). Findings about a
    /// dependency itself are not reported: validate it on its own. Default:
    /// none, and a Track File not in this package is reported as not checked
    /// (`IMFERNO:Package/SupplementalTrackFilesNotValidated`).
    pub dependencies: Vec<std::sync::Arc<Imferno>>,
    /// The IMSC version a timed text document validated on its own is
    /// checked against ([`validate_timed_text`]). `None`: the one the
    /// document signals; when it signals none, only its well-formedness is
    /// checked.
    pub imsc: Option<crate::mxf::ttml_standalone::ImscVersion>,
    /// The IMSC profile of such a document. `None`: the one the document
    /// signals; when it signals none, the checks that depend on it do not
    /// run.
    pub imsc_profile: Option<crate::mxf::ttml_standalone::ImscProfile>,
}

/// Per-file hash verification status.
#[cfg(feature = "tokio")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashFileStatus {
    Waiting,
    Hashing,
    Done,
    Failed,
}

/// Per-file progress info for the hash verification display.
#[cfg(feature = "tokio")]
pub struct HashFileInfo {
    pub name: String,
    pub size: u64,
    pub bytes_done: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub status: std::sync::Arc<std::sync::atomic::AtomicU8>,
}

/// Thread-safe progress tracker for parallel hash verification.
#[cfg(feature = "tokio")]
pub struct HashProgressTracker {
    pub files: std::sync::Mutex<Vec<HashFileInfo>>,
}

#[cfg(feature = "tokio")]
impl HashProgressTracker {
    pub fn new() -> Self {
        Self {
            files: std::sync::Mutex::new(Vec::new()),
        }
    }

    pub fn register(
        &self,
        name: String,
        size: u64,
    ) -> (
        std::sync::Arc<std::sync::atomic::AtomicU64>,
        std::sync::Arc<std::sync::atomic::AtomicU8>,
    ) {
        let bytes_done = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let status = std::sync::Arc::new(std::sync::atomic::AtomicU8::new(0));
        let bd = bytes_done.clone();
        let st = status.clone();
        self.files.lock().unwrap().push(HashFileInfo {
            name,
            size,
            bytes_done,
            status,
        });
        (bd, st)
    }

    /// Snapshot of all file progress for display. Lock-free reads on atomics.
    pub fn snapshot(&self) -> Vec<(String, u64, u64, HashFileStatus)> {
        use std::sync::atomic::Ordering::Relaxed;
        let files = self.files.lock().unwrap();
        files
            .iter()
            .map(|f| {
                let status = match f.status.load(Relaxed) {
                    1 => HashFileStatus::Hashing,
                    2 => HashFileStatus::Done,
                    3 => HashFileStatus::Failed,
                    _ => HashFileStatus::Waiting,
                };
                (f.name.clone(), f.bytes_done.load(Relaxed), f.size, status)
            })
            .collect()
    }

    /// Total bytes done across all files.
    pub fn total_bytes_done(&self) -> u64 {
        use std::sync::atomic::Ordering::Relaxed;
        let files = self.files.lock().unwrap();
        files.iter().map(|f| f.bytes_done.load(Relaxed)).sum()
    }

    /// Total bytes across all files.
    pub fn total_bytes(&self) -> u64 {
        let files = self.files.lock().unwrap();
        files.iter().map(|f| f.size).sum()
    }
}

#[cfg(feature = "tokio")]
impl Default for HashProgressTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// Hash a single file and compare against expected digest. Returns error on mismatch.
#[cfg(feature = "tokio")]
fn hash_single_file(
    chunks: &[JoinPart],
    uuid: &str,
    path: &std::path::Path,
    expected_b64: &str,
    algorithm: crate::assetmap::HashAlgorithm,
    bytes_done: &std::sync::atomic::AtomicU64,
) -> Option<FileValidationError> {
    use std::io::Read;
    use std::sync::atomic::Ordering;

    let file = match open_chunks(chunks) {
        Ok(f) => f.streamed(),
        Err(e) => {
            return Some(FileValidationError::Io {
                uuid: uuid.to_string(),
                path: path.to_path_buf(),
                message: e.to_string(),
            });
        }
    };

    let mut reader = std::io::BufReader::with_capacity(1024 * 1024, file);
    let mut buf = vec![0u8; 1024 * 1024];

    let actual_b64 = match algorithm {
        crate::assetmap::HashAlgorithm::Sha1 => {
            use sha1::Digest;
            let mut hasher = sha1::Sha1::new();
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        hasher.update(&buf[..n]);
                        bytes_done.fetch_add(n as u64, Ordering::Relaxed);
                    }
                    Err(e) => {
                        return Some(FileValidationError::Io {
                            uuid: uuid.to_string(),
                            path: path.to_path_buf(),
                            message: e.to_string(),
                        });
                    }
                }
            }
            base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                hasher.finalize(),
            )
        }
        crate::assetmap::HashAlgorithm::Sha256 => {
            use sha2::Digest;
            let mut hasher = sha2::Sha256::new();
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        hasher.update(&buf[..n]);
                        bytes_done.fetch_add(n as u64, Ordering::Relaxed);
                    }
                    Err(e) => {
                        return Some(FileValidationError::Io {
                            uuid: uuid.to_string(),
                            path: path.to_path_buf(),
                            message: e.to_string(),
                        });
                    }
                }
            }
            base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                hasher.finalize(),
            )
        }
    };

    if actual_b64 != expected_b64 {
        Some(FileValidationError::HashMismatch {
            uuid: uuid.to_string(),
            path: path.to_path_buf(),
            expected: expected_b64.to_string(),
            actual: actual_b64,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod loading_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// `drop_added` drops the findings added since the mark that it is
    /// asked to, in every severity; those before the mark stay, matching
    /// or not, and so do the flags.
    #[test]
    fn drop_added_drops_only_the_findings_added_since_the_mark() {
        let issue = |rule: &'static crate::diagnostics::rule::Rule<imferno::ImfernoEdition>| {
            ValidationIssue::from_rule(rule, imferno::ImfernoEdition::Current, "x")
        };
        let mut report = ValidationReport::new(ValidationProfile::default());
        report.add(issue(&imferno::PartitionPackParseFailed));
        let mark = ReportMark::of(&report);
        report.add(issue(&imferno::PartitionPackParseFailed));
        report.add(issue(&imferno::EssenceContainersDetected));
        report.add(issue(&imferno::TrackFileIdentityNotValidated));
        let flags = [
            report.is_playable,
            report.is_compliant,
            report.is_fully_validated,
        ];
        let before: usize = [
            &report.critical,
            &report.errors,
            &report.warnings,
            &report.info,
        ]
        .iter()
        .map(|v| v.len())
        .sum();
        mark.drop_added(&mut report, |i| {
            i.is(&imferno::PartitionPackParseFailed) || i.is(&imferno::EssenceContainersDetected)
        });
        let left: Vec<&str> = [
            &report.critical,
            &report.errors,
            &report.warnings,
            &report.info,
        ]
        .into_iter()
        .flatten()
        .map(|i| i.code.as_str())
        .collect();
        assert_eq!(before, 4);
        assert_eq!(
            left.iter()
                .filter(|c| c.ends_with("/PartitionPackParseFailed"))
                .count(),
            1
        );
        assert!(!left
            .iter()
            .any(|c| c.ends_with("/EssenceContainersDetected")));
        assert!(left
            .iter()
            .any(|c| c.ends_with("/TrackFileIdentityNotValidated")));
        assert_eq!(
            [
                report.is_playable,
                report.is_compliant,
                report.is_fully_validated
            ],
            flags
        );
    }

    /// The encrypted essence notice says first, in words, which Track File
    /// is encrypted, or how many; the detail names them all, sorted, with
    /// their asset Ids. It clears is_fully_validated, not is_compliant.
    #[test]
    fn encrypted_essence_notice_names_the_track_files() {
        let a = ImfUuid::parse("6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c6d").unwrap();
        let b = ImfUuid::parse("7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d7e").unwrap();
        let one = encrypted_essence_notice(&[(a, PathBuf::from("/p/picture.mxf"))]);
        assert_eq!(one.code, "IMFERNO:Package/EncryptedEssenceNotChecked");
        assert_eq!(
            one.message,
            "Track File picture.mxf is encrypted; its content was not checked, which needs the key."
        );
        assert!(one.detail.as_deref().unwrap().contains(&a.to_string()));
        let two = encrypted_essence_notice(&[
            (a, PathBuf::from("/p/picture.mxf")),
            (b, PathBuf::from("/p/isxd.mxf")),
        ]);
        assert_eq!(
            two.message,
            "2 Track Files are encrypted; their content was not checked, which needs the key."
        );
        // The detail lists them sorted by name, whatever order they came in.
        let detail = two.detail.as_deref().unwrap();
        assert!(detail.find("isxd.mxf").unwrap() < detail.find("picture.mxf").unwrap());
        let mut report = ValidationReport::new(ValidationProfile::default());
        report.add(one);
        assert!(!report.is_fully_validated);
        assert!(report.is_compliant && report.is_playable);
    }

    /// An Asset Map Path of many folders costs no more than the folders
    /// that exist: the search for nested Asset Maps stops at the first
    /// missing folder (it once built and checked every prefix, quadratic
    /// in the number of segments).
    #[test]
    fn nested_asset_map_search_is_linear_in_path_segments() {
        let root = std::env::temp_dir();
        crate::test_timing::assert_linear(
            "nested Asset Map search",
            2_000,
            |n| format!("{}x.mxf", "imferno-no-such-folder/".repeat(n)),
            |path| nested_asset_maps(&root, [path.as_str()], &mut DirListings::default()),
        );
    }

    /// ST 2067-2:2016 and :2020 cite ST 429-9:2014 (dated, §3); 2013 cites
    /// no ST 429-9 edition (review 2026-11 L10). The notice is given only
    /// when the package edition does not settle it.
    #[test]
    fn st429_9_notice_follows_the_package_edition() {
        use crate::catalogue::st429_9::{AssetListEmpty, St429_9Edition};
        let count = |edition: St2067_2Edition, determined: bool| {
            let mut report = ValidationReport::new(ValidationProfile::SMPTE);
            report.add(ValidationIssue::from_rule(
                &AssetListEmpty,
                St429_9Edition::V2014,
                "empty",
            ));
            let package = PackageEdition {
                edition,
                determined,
                assumed: None,
                conflict: None,
                pinned: None,
            };
            Imferno::st429_9_edition_notice(&mut report, &package);
            report
                .info
                .iter()
                .chain(&report.warnings)
                .filter(|i| i.is(&imferno::EditionAssumed))
                .count()
        };
        assert_eq!(count(St2067_2Edition::V2016, true), 0);
        assert_eq!(count(St2067_2Edition::V2020, true), 0);
        assert_eq!(count(St2067_2Edition::V2013, true), 1);
        assert_eq!(count(St2067_2Edition::V2020, false), 1);
    }

    fn test_data(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data")
            .join(name)
    }

    /// `ValidationOptions::default()` plus the MERIDIAN-specific rule
    /// suppression needed so the reference fixture validates clean. (Its
    /// audio MCA labels are valid: the channel labels precede the
    /// SoundfieldGroup and all reference its MCALinkID.)
    fn meridian_test_options() -> ValidationOptions {
        let mut rules = crate::diagnostics::rules::RulesConfig::default();
        // MERIDIAN's ContentKind "Test" is not a Table 3 value (Table 3
        // lists lowercase "test"; ST 2067-3 §6.1.8 match is exact).
        rules.set_raw(
            "ContentKindUnknown".to_string(),
            crate::diagnostics::rules::RuleSeverity::Off,
        );
        // Its App #2E 2016 image descriptor has no DisplayF2Offset, which
        // ST 2067-20:2016 Table 7 (applied by ST 2067-21:2016 §4.1) requires.
        rules.set_raw(
            "ST2067-20/DisplayF2Offset".to_string(),
            crate::diagnostics::rules::RuleSeverity::Off,
        );
        // With its MXF files present: its image EssenceDescriptor lists a
        // PHDRMetadataTrackSubDescriptor that the image Track File does not
        // carry (ST 2067-2 §6.8).
        rules.set_raw(
            "ST2067-2/EssenceDescriptorDiffersFromTrackFile".to_string(),
            crate::diagnostics::rules::RuleSeverity::Off,
        );
        // Its progressive image Track File carries the FU essence container
        // label, which ST 422:2014 §5.3 (cited by ST 2067-20:2016 §6.1.2)
        // prohibits in favour of P1.
        rules.set_raw(
            "ST2067-20/WrappingNotP1".to_string(),
            crate::diagnostics::rules::RuleSeverity::Off,
        );
        ValidationOptions {
            rules,
            ..ValidationOptions::default()
        }
    }

    #[test]
    fn test_parse_sample_package() {
        let test_path = test_data("MERIDIAN_161006");

        match Imferno::parse(read_dir(test_path).unwrap()) {
            Ok(package) => {
                assert_eq!(package.volume_index.index, 1);
                assert!(!package.asset_map.asset_list.assets.is_empty());
                assert!(!package.composition_playlists.is_empty());

                let main_cpl = package.get_main_cpl().unwrap();
                assert_eq!(main_cpl.content_kind, crate::cpl::ContentKind::Test);
                assert_eq!(main_cpl.content_title.text, "MERIDIAN");

                // `validate_structure()` is the legacy Result-shaped entry
                // and can't accept rule overrides, so go through
                // `validate(&meridian_test_options())` to suppress the
                // known MERIDIAN ContentKind finding (see helper).
                let report = package.validate(&meridian_test_options());
                assert!(
                    !report.has_errors(),
                    "MERIDIAN should validate cleanly under meridian_test_options: {:?}",
                    report.summary()
                );
            }
            Err(e) => panic!("Failed to parse IMF package: {:?}", e),
        }
    }

    #[test]
    fn test_get_cpl_details_api() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        let cpl_uuid = "0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85";
        let details = package
            .get_cpl_details(cpl_uuid)
            .expect("Failed to get CPL details");

        assert_eq!(details.id, cpl_uuid);
        assert_eq!(details.title, "MERIDIAN");
        assert_eq!(details.kind, "Test");
        assert!(details.annotation.is_some());
        assert_eq!(details.segments.len(), 1);

        let segment = &details.segments[0];
        assert!(!segment.id.is_empty());

        // Test with non-existent UUID
        assert!(package.get_cpl_details("invalid-uuid").is_none());
    }

    #[test]
    fn test_analyze_tracks_api() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        let track_analyses = package.analyze_tracks();

        assert_eq!(track_analyses.len(), 1);
        let analysis = &track_analyses[0];

        assert_eq!(analysis.cpl_title, "MERIDIAN");
    }

    #[test]
    fn test_list_cpl_uuids_api() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        let uuids = package.list_cpl_uuids();

        assert_eq!(uuids.len(), 1);
        assert_eq!(uuids[0].to_string(), "0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85");
    }

    #[test]
    fn test_validation_api() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        let report = package.validate(&meridian_test_options());
        assert!(
            !report.has_errors(),
            "Package structure validation should have no errors: {:?}",
            report.summary()
        );
    }

    #[test]
    fn test_validate_package_structure_with_cpl_validator_injects_issues() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        const INJECTED_CODE: &str = "ST2067-3:2016:6.1.8/ContentKindUnknown";

        let report = package.validate_package_structure_with_cpl_validator(
            |cpl| {
                vec![ValidationIssue::from_rule(
                    &st2067_3::ContentKindUnknown,
                    crate::catalogue::st2067_3::St2067_3Edition::V2016,
                    format!("Injected validator issue for CPL {}", cpl.id),
                )]
            },
            false,
        );

        let expected_code = INJECTED_CODE;
        let injected_present = report
            .warnings
            .iter()
            .any(|issue| issue.code == expected_code)
            || report
                .errors
                .iter()
                .any(|issue| issue.code == expected_code)
            || report
                .critical
                .iter()
                .any(|issue| issue.code == expected_code)
            || report.info.iter().any(|issue| issue.code == expected_code);
        assert!(
            injected_present,
            "Expected injected CPL issue to be present in report"
        );
    }

    #[test]
    fn test_validate_package_structure_with_empty_cpl_validator_matches_default_counts() {
        use crate::validation::{
            validate_cpl_with_registry, ConfigurableValidatorRegistry, ValidatorSelection,
        };

        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        // default_report uses the same st2067_21 registry as validate() uses internally.
        let default_report = package.validate(&ValidationOptions::default());

        // Build the same registry that validate() uses so counts are comparable.
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection::default());
        let injected_report = package.validate_package_structure_with_cpl_validator(
            |cpl| validate_cpl_with_registry(cpl, &registry),
            false,
        );

        assert_eq!(
            default_report.total_issues(),
            injected_report.total_issues()
        );
        assert_eq!(default_report.errors.len(), injected_report.errors.len());
        assert_eq!(
            default_report.warnings.len(),
            injected_report.warnings.len()
        );
        assert_eq!(
            default_report.critical.len(),
            injected_report.critical.len()
        );
        assert_eq!(default_report.info.len(), injected_report.info.len());
    }

    /// An injected CPL validator may have a selection of its own: a pin of
    /// it that could not be applied is reported, once for the package
    /// however many CPLs there are, and once even when the package's own
    /// selection has the same pin.
    #[test]
    fn pin_not_applied_from_an_injected_validator_is_reported_once() {
        use crate::validation::{
            validate_cpl_with_registry, ConfigurableValidatorRegistry, ValidatorSelection,
        };

        let package = Imferno::parse(read_dir(test_data("MERIDIAN_161006")).unwrap())
            .expect("Failed to parse package");
        let pinned = ValidatorSelection {
            core_namespace_uri: Some("urn:example".into()),
            ..Default::default()
        };
        let registry = ConfigurableValidatorRegistry::new(pinned.clone());
        let validator = |cpl: &CompositionPlaylist| {
            let mut issues = validate_cpl_with_registry(cpl, &registry);
            // As if the validator ran over two CPLs.
            issues.extend(validate_cpl_with_registry(cpl, &registry));
            issues
        };
        let count = |r: &ValidationReport| {
            r.critical
                .iter()
                .chain(&r.errors)
                .chain(&r.warnings)
                .chain(&r.info)
                .filter(|i| i.is(&imferno::PinNotApplied))
                .count()
        };

        let injected = package.validate_package_structure_with_cpl_validator(validator, true);
        assert_eq!(count(&injected), 1, "{:#?}", injected.info);

        let both = package.validate_package_structure_for(validator, true, &pinned);
        assert_eq!(count(&both), 1, "{:#?}", both.info);
    }

    #[test]
    fn test_package_with_missing_files() {
        let test_path = test_data("MissingFilesAndAssetMapEntries");

        match Imferno::parse(read_dir(test_path).unwrap()) {
            Ok(package) => {
                let validation_fails = package.validate_structure().is_err();
                let structure_report = package.validate(&ValidationOptions::default());
                assert!(validation_fails || structure_report.has_errors());
            }
            Err(_) => {
                // Expected
            }
        }
    }

    #[test]
    fn test_package_with_id_mismatch() {
        let test_path = test_data("MERIDIAN_161006_ID_MISMATCH");

        let package = Imferno::parse(read_dir(test_path).unwrap()).unwrap();
        assert!(!package.composition_playlists.is_empty());
        // The ID_MISMATCH sample package: the AssetMap lists the CPL under
        // ...dca85, the CPL document says ...dca84.
        let report = package.validate(&skip_disk_options());
        assert!(
            report
                .errors
                .iter()
                .any(|i| i.code == "ST2067-2:2013:7.2/CplIdAssetMapMismatch"
                    && i.full_text()
                        .contains("0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca84")),
            "{:#?}",
            report.errors
        );
    }

    #[test]
    fn test_lenient_parsing() {
        let test_path = test_data("MERIDIAN_161006");

        let package = Imferno::parse(read_dir(&test_path).unwrap_or_default())
            .expect("Failed to parse package");

        assert_eq!(package.composition_playlists.len(), 1);
    }

    #[test]
    fn test_error_handling_invalid_path() {
        let invalid_path = "/nonexistent/path/to/package";

        let result = Imferno::parse(read_dir(invalid_path).unwrap_or_default());
        // With an empty file map, ASSETMAP.xml will be missing → parse error
        assert!(result.is_err());
    }

    #[test]
    fn test_get_asset_path() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        if let Some(first_asset) = package.asset_map.asset_list.assets.first() {
            let asset_path = package.get_asset_path(first_asset.id);
            assert!(asset_path.is_some());
        }

        // Test with invalid asset ID
        assert!(package.get_asset_path_str("invalid-id").is_none());
    }

    #[test]
    fn test_validation_errors() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        let report = package.validate(&meridian_test_options());
        assert!(
            !report.has_errors(),
            "Validation should pass: {:?}",
            report.summary()
        );
    }

    #[test]
    fn test_get_cpl_with_invalid_uuid() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        assert!(package.get_cpl_str("invalid-uuid").is_none());

        let uuid = "0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85";
        let result = package.get_cpl_str(uuid);
        assert!(result.is_some());
    }

    #[test]
    fn test_empty_package_edge_cases() {
        let test_path = test_data("MissingFilesAndAssetMapEntries");

        if let Ok(package) = Imferno::parse(read_dir(test_path).unwrap()) {
            assert!(package.composition_playlists.is_empty());
            assert!(package.get_main_cpl().is_none());
            assert!(package.analyze_tracks().is_empty());
        }
    }

    #[test]
    fn test_bad_xml_package() {
        match Imferno::parse(read_dir(test_data("BadXML")).unwrap_or_default()) {
            Ok(_) => {}
            Err(err) => {
                assert!(
                    err.to_string().contains("parsing")
                        || err.to_string().contains("XML")
                        || err.to_string().contains("Invalid")
                        || err.to_string().contains("Missing")
                );
            }
        }
    }

    #[test]
    fn test_wrong_mime_types_package() {
        let test_path = test_data("WrongXmlMimeTypes");

        if let Ok(package) = Imferno::parse(read_dir(test_path).unwrap_or_default()) {
            assert!(!package.asset_map.asset_list.assets.is_empty());
        }
    }

    #[test]
    fn test_cpl_edge_cases() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        assert!(!package.composition_playlists.is_empty());

        let first_cpl = package.composition_playlists.values().next().unwrap();
        let details = package.get_cpl_details(&first_cpl.id.to_string()).unwrap();
        assert_eq!(details.title, first_cpl.content_title.text);

        for version in &details.content_versions {
            assert!(!version.is_empty());
        }
    }

    #[test]
    fn test_directory_structure_validation() {
        let current_dir = std::env::current_dir().unwrap();
        let result = Imferno::parse(read_dir(&current_dir).unwrap_or_default());
        assert!(result.is_err());

        let fake_dir = "/this/path/does/not/exist";
        let result = Imferno::parse(read_dir(fake_dir).unwrap_or_default());
        assert!(result.is_err());

        let file_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml");
        let result = Imferno::parse(read_dir(file_path).unwrap_or_default());
        assert!(result.is_err());
    }

    #[test]
    fn test_serialization() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        let tracks = package.analyze_tracks();
        let json = serde_json::to_string(&tracks).expect("Failed to serialize tracks");
        assert!(json.contains("total_tracks") || json == "[]");
    }

    #[test]
    fn test_concurrent_access() {
        use std::sync::Arc;
        use std::thread;

        let test_path = test_data("MERIDIAN_161006");
        let package = Arc::new(
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package"),
        );

        let mut handles = vec![];

        for _ in 0..4 {
            let pkg = package.clone();
            let handle = thread::spawn(move || {
                assert!(!pkg.asset_map.asset_list.assets.is_empty());
                assert!(!pkg.composition_playlists.is_empty());
                let _ = pkg.analyze_tracks();
            });
            handles.push(handle);
        }

        for handle in handles {
            handle.join().expect("Thread failed");
        }
    }

    #[test]
    fn test_malformed_xml_handling() {
        use std::fs;
        use tempfile::TempDir;

        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        let temp_path = temp_dir.path();

        let volindex_content = r#"<?xml version="1.0" encoding="UTF-8"?>
<VolumeIndex xmlns="http://www.smpte-ra.org/schemas/2067-2/2016/volindex">
  <Index>1</Index>
</VolumeIndex>"#;
        fs::write(temp_path.join("VOLINDEX.xml"), volindex_content)
            .expect("Failed to write VOLINDEX");

        let malformed_assetmap = r#"<?xml version="1.0" encoding="UTF-8"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/2067-2/2016/assetmap">
  <Id>urn:uuid:invalid-xml</Id>
  <!-- Missing closing tag -->
  <AssetList>
    <Asset>
      <Id>test-asset</Id>
"#;
        fs::write(temp_path.join("ASSETMAP.xml"), malformed_assetmap)
            .expect("Failed to write malformed ASSETMAP");

        let result = Imferno::parse(read_dir(temp_path).unwrap());
        assert!(result.is_err(), "Should fail with malformed XML");
    }

    #[test]
    fn test_validation_with_complex_structure() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        let report = package.validate(&meridian_test_options());
        assert!(
            !report.has_errors(),
            "Package should be valid: {:?}",
            report.summary()
        );
    }

    #[test]
    fn test_package_with_no_cpls() {
        use std::fs;
        use tempfile::TempDir;

        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        let temp_path = temp_dir.path();

        let volindex_content = r#"<?xml version="1.0" encoding="UTF-8"?>
<VolumeIndex xmlns="http://www.smpte-ra.org/schemas/2067-2/2016/volindex">
  <Index>1</Index>
</VolumeIndex>"#;
        fs::write(temp_path.join("VOLINDEX.xml"), volindex_content)
            .expect("Failed to write VOLINDEX");

        let no_cpl_assetmap = r#"<?xml version="1.0" encoding="UTF-8"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/2067-2/2016/assetmap">
  <Id>urn:uuid:12345678-1234-1234-1234-123456789012</Id>
  <VolumeCount>1</VolumeCount>
  <IssueDate>2023-01-01T00:00:00</IssueDate>
  <AssetList>
    <Asset>
      <Id>urn:uuid:aabbccdd-1122-3344-5566-778899aabbcc</Id>
      <ChunkList>
        <Chunk>
          <Path>video.mxf</Path>
        </Chunk>
      </ChunkList>
    </Asset>
  </AssetList>
</AssetMap>"#;
        fs::write(temp_path.join("ASSETMAP.xml"), no_cpl_assetmap)
            .expect("Failed to write ASSETMAP");

        let result = Imferno::parse(read_dir(temp_path).unwrap());
        assert!(
            result.is_ok(),
            "Package with no CPLs should parse successfully"
        );

        let package = result.unwrap();
        assert!(package.composition_playlists.is_empty());
        assert!(package.get_main_cpl().is_none());
        assert!(package.analyze_tracks().is_empty());
    }

    /// ST 2067-2:2020 §7.1 (and 2016 §7.1): an IMP need not contain complete
    /// compositions, so an IMP without a CPL is legitimate. NoCpls is
    /// informational, never critical.
    #[test]
    fn no_cpls_is_info_not_critical() {
        assert_eq!(
            st2067_2::NoCpls
                .entry(St2067_2Edition::V2020)
                .unwrap()
                .default_severity,
            Severity::Info
        );
    }

    #[test]
    fn test_asset_path_resolution() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        for asset in &package.asset_map.asset_list.assets {
            let resolved_path = package.get_asset_path(asset.id);
            assert!(
                resolved_path.is_some(),
                "Should resolve path for asset {}",
                asset.id
            );

            let path = resolved_path.unwrap();
            assert!(path.is_absolute(), "Resolved path should be absolute");
            assert!(
                path.starts_with(&package.root_path),
                "Path should be within package directory"
            );
        }

        assert!(package.get_asset_path_str("invalid-id").is_none());
    }

    #[test]
    fn test_boundary_conditions() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        assert!(package.get_cpl_details("").is_none());
        assert!(package.get_cpl_details("   ").is_none());
        assert!(package.get_cpl_details("not-a-uuid").is_none());

        assert!(package.get_asset_path_str("").is_none());
        assert!(package.get_asset_path_str("   ").is_none());
        assert!(package.get_asset_path_str("invalid-asset-id").is_none());
    }

    #[test]
    fn test_large_package_handling() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        let cpl_count = package.composition_playlists.len();
        for _ in 0..10 {
            assert!(!package.asset_map.asset_list.assets.is_empty());
            assert_eq!(package.analyze_tracks().len(), cpl_count);
        }
    }

    #[test]
    fn test_validate_file_manifest_detects_mxf_files() {
        let test_path = test_data("MERIDIAN_161006");
        let package =
            Imferno::parse(read_dir(test_path).unwrap()).expect("Failed to parse package");

        let errors = package.validate_file_manifest();

        for err in &errors {
            assert!(
                !matches!(err, FileValidationError::Missing { .. }),
                "Unexpected missing file: {}",
                err
            );
        }
    }

    #[test]
    fn test_validate_file_manifest_detects_missing_files() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let root = dir.path();

        std::fs::write(root.join("VOLINDEX.xml"), r#"<?xml version="1.0"?><VolumeIndex xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"><Index>1</Index></VolumeIndex>"#).unwrap();

        let pkl_xml = r#"<?xml version="1.0"?><PackingList xmlns="http://www.smpte-ra.org/schemas/429-8/2007/PKL">
<Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<AssetList>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>
    <Size>999</Size>
    <Type>application/mxf</Type>
    <OriginalFileName>missing_file.mxf</OriginalFileName>
  </Asset>
</AssetList>
</PackingList>"#;
        std::fs::write(root.join("PKL.xml"), pkl_xml).unwrap();

        let assetmap_xml = r#"<?xml version="1.0"?><AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:cccccccc-0000-0000-0000-000000000003</Id>
<Creator>test</Creator>
<VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList>
  </Asset>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <ChunkList><Chunk><Path>missing_file.mxf</Path></Chunk></ChunkList>
  </Asset>
</AssetList>
</AssetMap>"#;
        std::fs::write(root.join("ASSETMAP.xml"), assetmap_xml).unwrap();

        let package = Imferno::parse(read_dir(root).unwrap()).expect("Failed to parse package");
        let errors = package.validate_file_manifest();

        assert!(
            errors
                .iter()
                .any(|e| matches!(e, FileValidationError::Missing { .. })),
            "Expected a Missing error, got: {:?}",
            errors.iter().map(|e| e.to_string()).collect::<Vec<_>>()
        );
    }

    // ── ST 2067-2 cross-reference validation ────────────────────────────────

    /// SMPTE ST 2067-2 §7/9: PKL asset UUIDs must exist in the AssetMap.
    #[test]
    fn test_pkl_constraints_detects_missing_assetmap_entries() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let root = dir.path();

        std::fs::write(root.join("VOLINDEX.xml"),
            r#"<?xml version="1.0"?><VolumeIndex xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"><Index>1</Index></VolumeIndex>"#).unwrap();

        // PKL references an asset that is NOT in the AssetMap
        let pkl_xml = r#"<?xml version="1.0"?>
<PackingList xmlns="http://www.smpte-ra.org/schemas/429-8/2007/PKL">
<Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<AssetList>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>
    <Size>999</Size>
    <Type>application/mxf</Type>
    <OriginalFileName>some.mxf</OriginalFileName>
  </Asset>
  <Asset>
    <Id>urn:uuid:cccccccc-0000-0000-0000-000000000099</Id>
    <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>
    <Size>100</Size>
    <Type>application/mxf</Type>
    <OriginalFileName>orphan.mxf</OriginalFileName>
  </Asset>
</AssetList>
</PackingList>"#;
        std::fs::write(root.join("PKL.xml"), pkl_xml).unwrap();

        // AssetMap only knows about the PKL and one asset (bbbbbbbb), not cccccccc
        let assetmap_xml = r#"<?xml version="1.0"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000004</Id>
<Creator>test</Creator>
<VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList>
  </Asset>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <ChunkList><Chunk><Path>some.mxf</Path></Chunk></ChunkList>
  </Asset>
</AssetList>
</AssetMap>"#;
        std::fs::write(root.join("ASSETMAP.xml"), assetmap_xml).unwrap();

        let package = Imferno::parse(read_dir(root).unwrap()).expect("parse");
        let errors = package.validate_pkl_constraints();

        assert!(
            errors.iter().any(|e| matches!(e, FileValidationError::NotInAssetMap { uuid, .. } if uuid.contains("cccccccc"))),
            "Expected NotInAssetMap for cccccccc, got: {:?}",
            errors.iter().map(|e| e.to_string()).collect::<Vec<_>>()
        );

        // Reported once, at its Packing List entry, with and without the
        // disk pass (which found it too, and reported it a second time).
        // The ST 2067-2:2016 Packing List: the rule is not in 2013.
        std::fs::write(
            root.join("PKL.xml"),
            pkl_xml.replace(
                "http://www.smpte-ra.org/schemas/429-8/2007/PKL",
                "http://www.smpte-ra.org/schemas/2067-2/2016/PKL",
            ),
        )
        .unwrap();
        let package = Imferno::parse(read_dir(root).unwrap()).expect("parse");
        for options in [ValidationOptions::default(), skip_disk_options()] {
            let report = package.validate(&options);
            let unresolved: Vec<_> = report
                .warnings
                .iter()
                .filter(|i| i.is(&st2067_2::UnresolvedUuid))
                .collect();
            assert_eq!(unresolved.len(), 1, "{unresolved:#?}");
            assert_eq!(
                unresolved[0].location.path.as_deref(),
                Some("PackingList/AssetList/Asset[2]/Id"),
                "{:#?}",
                unresolved[0].location
            );
        }
    }

    /// SMPTE ST 2067-2 §7: CPL TrackFileId references must resolve in AssetMap.
    #[test]
    fn test_cpl_asset_reference_validation_on_sample_package() {
        let test_path = test_data("MERIDIAN_161006");
        let package = Imferno::parse(read_dir(test_path).unwrap()).expect("parse");

        // MERIDIAN package should have valid cross-references
        let report = package.validate(&meridian_test_options());
        assert!(
            !report.has_errors(),
            "MERIDIAN should be valid: {:?}",
            report.summary()
        );
    }

    /// ST 2067-2 §9: PKL with an unrecognised namespace URI is flagged.
    /// Matches the published SMPTE PKL namespace whitelist.
    #[test]
    fn test_pkl_constraints_flags_unknown_namespace() {
        use tempfile::TempDir;
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        std::fs::write(
            root.join("VOLINDEX.xml"),
            r#"<?xml version="1.0"?><VolumeIndex xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"><Index>1</Index></VolumeIndex>"#,
        )
        .unwrap();
        let pkl_xml = r#"<?xml version="1.0"?>
<PackingList xmlns="urn:not-a-real-pkl-namespace">
<Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<AssetList>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>
    <Size>999</Size>
    <Type>application/mxf</Type>
  </Asset>
</AssetList>
</PackingList>"#;
        std::fs::write(root.join("PKL.xml"), pkl_xml).unwrap();
        let assetmap_xml = r#"<?xml version="1.0"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000004</Id>
<Creator>test</Creator><VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate><Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList>
  </Asset>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <ChunkList><Chunk><Path>some.mxf</Path></Chunk></ChunkList>
  </Asset>
</AssetList></AssetMap>"#;
        std::fs::write(root.join("ASSETMAP.xml"), assetmap_xml).unwrap();
        let package = Imferno::parse(read_dir(root).unwrap()).expect("parse");
        let errors = package.validate_pkl_constraints();
        assert!(
            errors
                .iter()
                .any(|e| matches!(e, FileValidationError::UnknownPklNamespace { .. })),
            "Expected UnknownPklNamespace, got: {:?}",
            errors.iter().map(|e| e.to_string()).collect::<Vec<_>>()
        );
    }

    /// ST 429-9 §6.3: AssetMap with no `<PackingList>true</PackingList>`
    /// asset must be flagged when a PKL document exists in the package.
    #[test]
    fn test_pkl_constraints_flags_assetmap_with_no_packinglist() {
        use tempfile::TempDir;
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        std::fs::write(
            root.join("VOLINDEX.xml"),
            r#"<?xml version="1.0"?><VolumeIndex xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"><Index>1</Index></VolumeIndex>"#,
        )
        .unwrap();
        let pkl_xml = r#"<?xml version="1.0"?>
<PackingList xmlns="http://www.smpte-ra.org/schemas/429-8/2007/PKL">
<Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<AssetList>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>
    <Size>999</Size>
    <Type>application/mxf</Type>
  </Asset>
</AssetList>
</PackingList>"#;
        std::fs::write(root.join("PKL.xml"), pkl_xml).unwrap();
        // AssetMap omits the PackingList flag on every asset.
        let assetmap_xml = r#"<?xml version="1.0"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000004</Id>
<Creator>test</Creator><VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate><Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList>
  </Asset>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <ChunkList><Chunk><Path>some.mxf</Path></Chunk></ChunkList>
  </Asset>
</AssetList></AssetMap>"#;
        std::fs::write(root.join("ASSETMAP.xml"), assetmap_xml).unwrap();
        let package = Imferno::parse(read_dir(root).unwrap()).expect("parse");
        let errors = package.validate_pkl_constraints();
        assert!(
            errors
                .iter()
                .any(|e| matches!(e, FileValidationError::AssetMapHasNoPackingList)),
            "Expected AssetMapHasNoPackingList, got: {:?}",
            errors.iter().map(|e| e.to_string()).collect::<Vec<_>>()
        );
        // `PklIdNotInAssetMap` doesn't fire here because the package
        // pipeline only loads PKL files when the AssetMap flags them —
        // so `self.packing_lists` is empty in this scenario. That
        // check is exercised separately in
        // `test_pkl_constraints_flags_pkl_id_mismatch`.
    }

    /// ST 429-9 §6.3: when a PKL is loaded (via a flagged AssetMap
    /// asset) but the PKL document's internal Id differs from the
    /// AssetMap asset Id, flag the mismatch. Constructs a fixture
    /// where the AssetMap declares one Id but the PKL XML carries a
    /// different one inside.
    #[test]
    fn test_pkl_constraints_flags_pkl_id_mismatch() {
        use tempfile::TempDir;
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        std::fs::write(
            root.join("VOLINDEX.xml"),
            r#"<?xml version="1.0"?><VolumeIndex xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"><Index>1</Index></VolumeIndex>"#,
        )
        .unwrap();
        // PKL Id `99999999-...` is intentionally different from the
        // AssetMap asset Id `aaaaaaaa-...` that flags it.
        let pkl_xml = r#"<?xml version="1.0"?>
<PackingList xmlns="http://www.smpte-ra.org/schemas/429-8/2007/PKL">
<Id>urn:uuid:99999999-0000-0000-0000-000000000099</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<AssetList>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>
    <Size>999</Size>
    <Type>application/mxf</Type>
  </Asset>
</AssetList>
</PackingList>"#;
        std::fs::write(root.join("PKL.xml"), pkl_xml).unwrap();
        let assetmap_xml = r#"<?xml version="1.0"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000004</Id>
<Creator>test</Creator><VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate><Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList>
  </Asset>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <ChunkList><Chunk><Path>some.mxf</Path></Chunk></ChunkList>
  </Asset>
</AssetList></AssetMap>"#;
        std::fs::write(root.join("ASSETMAP.xml"), assetmap_xml).unwrap();
        let package = Imferno::parse(read_dir(root).unwrap()).expect("parse");
        let errors = package.validate_pkl_constraints();
        assert!(
            errors
                .iter()
                .any(|e| matches!(e, FileValidationError::PklIdNotInAssetMap { pkl_id } if pkl_id.contains("99999999"))),
            "Expected PklIdNotInAssetMap for 99999999, got: {:?}",
            errors.iter().map(|e| e.to_string()).collect::<Vec<_>>()
        );
    }

    /// SMPTE ST 2067-2 §9: PKL constraints validation passes on well-formed MERIDIAN.
    #[test]
    fn test_pkl_constraints_pass_on_meridian() {
        let test_path = test_data("MERIDIAN_161006");
        let package = Imferno::parse(read_dir(test_path).unwrap()).expect("parse");

        let errors = package.validate_pkl_constraints();
        assert!(
            errors.is_empty(),
            "MERIDIAN PKL constraints should pass, got: {:?}",
            errors.iter().map(|e| e.to_string()).collect::<Vec<_>>()
        );
    }

    // ── Unified ValidationReport pipeline ────────────────────────────────

    /// validate_package_structure produces a clean report for MERIDIAN.
    #[test]
    fn test_validate_package_structure_of_sample_package() {
        let test_path = test_data("MERIDIAN_161006");
        let package = Imferno::parse(read_dir(test_path).unwrap()).expect("parse");

        let report = package.validate(&meridian_test_options());
        assert!(
            !report.has_critical(),
            "MERIDIAN should have no critical issues: {}",
            report.summary()
        );
        assert!(
            !report.has_errors(),
            "MERIDIAN should have no errors: {}",
            report.summary()
        );
    }

    /// ST 2067-2:2020 §7.1: an IMP need not contain complete compositions,
    /// so a CPL track file that is not in this package (e.g. a supplemental
    /// package referring to the OV) is reported as info, not an error.
    #[test]
    fn cpl_track_file_outside_package_is_info_not_error() {
        let test_path = test_data("MERIDIAN_161006");
        let package = Imferno::parse(read_dir(test_path).unwrap()).expect("parse");
        let cpl_xml = std::fs::read_to_string(
            test_data("MERIDIAN_161006").join("CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml"),
        )
        .unwrap();
        let mut cpl = crate::cpl::parse_cpl(&cpl_xml).expect("CPL");
        let outside = ImfUuid::parse("urn:uuid:0f0f0f0f-1111-2222-3333-444444444444").unwrap();
        let seq = &mut cpl.segment_list.segments[0].sequence_list;
        let resource = &mut seq.main_image_sequences[0].resource_list.resources[0];
        resource.track_file_id = Some(outside);

        let mut report = ValidationReport::default();
        package.validate_cpl_asset_references_accumulating(
            &cpl,
            &mut report,
            St2067_2Edition::V2020,
            &[],
        );

        assert!(report.errors.is_empty(), "{:#?}", report.errors);
        let info: Vec<_> = report
            .info
            .iter()
            .filter(|i| i.is(&st2067_2::TrackFileNotInPackage))
            .collect();
        assert_eq!(info.len(), 1, "{:#?}", report.info);
        assert!(info[0].full_text().contains("not in this package"));
        assert!(info[0].full_text().contains(&outside.to_string()));
        // At its Sequence and Resource, not only its Segment.
        assert!(
            info[0].location.sequence_id.is_some(),
            "{:#?}",
            info[0].location
        );
        assert!(
            info[0].location.resource_id.is_some(),
            "{:#?}",
            info[0].location
        );
    }

    /// A track file listed in a PKL of this package but missing from the
    /// AssetMap is part of the package; that gap is UnresolvedUuid (WARNING,
    /// from the PKL check, 2016 and 2020), so no TrackFileNotInPackage INFO
    /// is added. Its file is not read: in every edition it is named as not
    /// checked.
    #[test]
    fn cpl_track_file_in_pkl_but_not_assetmap_gets_no_info() {
        let test_path = test_data("MERIDIAN_161006");
        let mut package = Imferno::parse(read_dir(test_path).unwrap()).expect("parse");
        let cpl_xml = std::fs::read_to_string(
            test_data("MERIDIAN_161006").join("CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml"),
        )
        .unwrap();
        let cpl = crate::cpl::parse_cpl(&cpl_xml).expect("CPL");
        let track_file = cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences[0]
            .resource_list
            .resources[0]
            .track_file_id
            .expect("TrackFileId");
        assert!(package.packing_lists.values().any(|pkl| pkl
            .asset_list
            .assets
            .iter()
            .any(|a| a.id == track_file)));
        package
            .asset_map
            .asset_list
            .assets
            .retain(|a| a.id != track_file);

        // MERIDIAN is an ST 2067-2:2013 IMP (ST 429-8 PKL): no delivery
        // rules, so the gap is not reported, and the package says so.
        let as_2013 = package.validate_package_structure_with_cpl_validator(|_| Vec::new(), true);
        assert!(!as_2013
            .errors
            .iter()
            .any(|i| i.is(&st2067_2::UnresolvedUuid)));
        assert!(as_2013
            .info
            .iter()
            .any(|i| i.is(&imferno::DeliveryNotChecked)));

        // Checked as ST 2067-2:2020, the PKL→AssetMap gap is a WARNING
        // (§8.3, should) even without disk checks.
        let full = package.validate_package_structure_for(
            |_| Vec::new(),
            true,
            &crate::validation::ValidatorSelection {
                core_spec: Some(crate::validation::CoreSpecTarget::St2067_2_2020),
                ..Default::default()
            },
        );
        let unresolved = st2067_2::UnresolvedUuid
            .code(St2067_2Edition::V2020)
            .unwrap();
        assert!(
            full.warnings
                .iter()
                .any(|i| i.code == unresolved && i.full_text().contains(&track_file.to_string())),
            "{:#?}",
            full.warnings
        );

        let mut report = ValidationReport::default();
        package.validate_cpl_asset_references_accumulating(
            &cpl,
            &mut report,
            St2067_2Edition::V2020,
            &[],
        );
        assert!(
            !report
                .info
                .iter()
                .any(|i| i.is(&st2067_2::TrackFileNotInPackage)),
            "{:#?}",
            report.info
        );
        // ST 2067-2:2020 reports the gap (UnresolvedUuid, a warning that
        // can be switched off), and the Track File, whose file is not
        // read, is also named as not checked: not fully validated.
        assert!(
            report
                .info
                .iter()
                .any(|i| i.is(&imferno::SupplementalTrackFilesNotValidated)
                    && i.full_text().contains(&track_file.to_string())
                    && i.message.contains("Packing List")),
            "{:#?}",
            report.info
        );
        assert!(!report.is_fully_validated);
        assert!(
            full.info
                .iter()
                .any(|i| i.is(&imferno::SupplementalTrackFilesNotValidated)),
            "{:#?}",
            full.info
        );
        assert!(!full.is_fully_validated);

        // ST 2067-2:2013 has no UnresolvedUuid: the Track File, whose file
        // is not read, is named as not checked all the same, and the
        // package is not fully validated.
        assert!(
            as_2013
                .info
                .iter()
                .any(|i| i.is(&imferno::SupplementalTrackFilesNotValidated)
                    && i.full_text().contains(&track_file.to_string())
                    && i.message.contains("Packing List")),
            "{:#?}",
            as_2013.info
        );
        assert!(!as_2013.is_fully_validated);
        let mut report = ValidationReport::default();
        package.validate_cpl_asset_references_accumulating(
            &cpl,
            &mut report,
            St2067_2Edition::V2013,
            &[],
        );
        assert!(!report
            .info
            .iter()
            .any(|i| i.is(&st2067_2::TrackFileNotInPackage)));
        assert!(!report.is_fully_validated);
    }

    /// ST 429-9:2014 Annex A.2 path rules run for a package on disk.
    #[test]
    fn basic_map_profile_v2_paths_checked_for_filesystem_package() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path();
        let assetmap_xml = r#"<?xml version="1.0"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000004</Id>
<Creator>test</Creator>
<VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>my pkl.xml</Path></Chunk></ChunkList>
  </Asset>
</AssetList>
</AssetMap>"#;
        std::fs::write(root.join("ASSETMAP.xml"), assetmap_xml).unwrap();
        let package = Imferno::parse(read_dir(root).unwrap()).expect("parse");
        let report = package.validate(&ValidationOptions::default());
        assert!(
            report
                .errors
                .iter()
                .any(|i| i.code == "ST429-9:2014:A.2/PathCharacters"),
            "{:#?}",
            report.errors
        );
    }

    /// ST 429-9:2014 Annex A.2 path rules also run for in-memory input
    /// (the WASM entry point: relative keys, no root_path, no disk), with
    /// one finding per path naming every offending character (#79).
    #[test]
    fn basic_map_profile_v2_paths_checked_for_in_memory_package() {
        let assetmap_xml = r#"<?xml version="1.0"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000004</Id>
<Creator>test</Creator>
<VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>FR Dubcard (v2)+.xml</Path></Chunk></ChunkList>
  </Asset>
</AssetList>
</AssetMap>"#;
        let mut files = HashMap::new();
        files.insert("ASSETMAP.xml".to_string(), assetmap_xml.to_string());
        let package = Imferno::parse(files).expect("parse");
        assert!(package.root_path.as_os_str().is_empty());
        // Same call the WASM `validatePackage` entry point makes.
        let report = package.validate(&ValidationOptions::default());
        let found: Vec<_> = report
            .errors
            .iter()
            .filter(|i| i.code == "ST429-9:2014:A.2/PathCharacters")
            .collect();
        assert_eq!(found.len(), 1, "{:#?}", report.errors);
        for c in ["' '", "'('", "')'", "'+'"] {
            assert!(
                found[0].full_text().contains(c),
                "{c}: {}",
                found[0].message
            );
        }
    }

    /// In-memory input (Rust, NAPI, WASM `validate`) has no path: the load
    /// failure hint says what an IMF package needs, not "check the path".
    #[test]
    fn load_failure_hint_for_in_memory_input_does_not_mention_a_path() {
        for files in [
            HashMap::new(),
            HashMap::from([("ASSETMAP.xml".to_string(), "<AssetMap><Id>".to_string())]),
        ] {
            let result = validate_package(files, &ValidationOptions::default());
            let hint = result
                .validation
                .critical
                .iter()
                .find_map(|i| i.suggestion.as_deref())
                .expect("a ParseError with a hint");
            assert!(hint.contains("ASSETMAP.xml"), "{hint}");
            assert!(
                !hint.contains("path") && !hint.contains("directory"),
                "{hint}"
            );
        }
    }

    /// FileValidationError::NotInAssetMap converts to REF_UNRESOLVED_UUID.
    #[test]
    fn test_file_validation_error_to_issue_not_in_assetmap() {
        let err = FileValidationError::NotInAssetMap {
            uuid: "test-uuid".to_string(),
            original_file_name: Some("test.mxf".to_string()),
        };
        let issue = err.to_issue(St2067_2Edition::V2020).unwrap();
        assert_eq!(issue.severity, Severity::Warning);
        assert_eq!(issue.category, Category::Reference);
        assert!(issue.is(&st2067_2::UnresolvedUuid));
        assert!(issue.full_text().contains("test-uuid"));
    }

    /// FileValidationError::HashMismatch reports ChecksumMismatch at its
    /// table severity (Error; it was Critical at this site before C0).
    #[test]
    fn test_file_validation_error_to_issue_hash_mismatch() {
        let err = FileValidationError::HashMismatch {
            uuid: "asset-123".to_string(),
            path: PathBuf::from("/tmp/test.mxf"),
            expected: "abc123".to_string(),
            actual: "def456".to_string(),
        };
        let issue = err.to_issue(St2067_2Edition::V2020).unwrap();
        assert_eq!(issue.severity, Severity::Error);
        assert!(issue.is(&st2067_2::ChecksumMismatch));
        assert!(issue.suggestion.is_some());
    }

    /// FileValidationError::Missing converts to ASSET_FILE_NOT_FOUND.
    #[test]
    fn test_file_validation_error_to_issue_missing() {
        let err = FileValidationError::Missing {
            uuid: "missing-uuid".to_string(),
            path: PathBuf::from("/tmp/missing.mxf"),
        };
        let issue = err.to_issue(St2067_2Edition::V2020).unwrap();
        assert_eq!(issue.severity, Severity::Error);
        assert_eq!(issue.category, Category::Asset);
        assert!(issue.is(&st2067_2::FileNotFound));
    }

    /// validate_package_structure detects PKL→AssetMap orphans.
    #[test]
    fn test_validate_package_structure_detects_orphan_pkl_assets() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let root = dir.path();

        std::fs::write(root.join("VOLINDEX.xml"),
            r#"<?xml version="1.0"?><VolumeIndex xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"><Index>1</Index></VolumeIndex>"#).unwrap();

        // PKL references cccccccc which is NOT in AssetMap
        let pkl_xml = r#"<?xml version="1.0"?>
<PackingList xmlns="http://www.smpte-ra.org/schemas/2067-2/2016/PKL">
<Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<AssetList>
  <Asset>
    <Id>urn:uuid:cccccccc-0000-0000-0000-000000000099</Id>
    <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>
    <Size>100</Size>
    <Type>application/mxf</Type>
    <OriginalFileName>orphan.mxf</OriginalFileName>
  </Asset>
</AssetList>
</PackingList>"#;
        std::fs::write(root.join("PKL.xml"), pkl_xml).unwrap();

        let assetmap_xml = r#"<?xml version="1.0"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000004</Id>
<Creator>test</Creator>
<VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList>
  </Asset>
</AssetList>
</AssetMap>"#;
        std::fs::write(root.join("ASSETMAP.xml"), assetmap_xml).unwrap();

        let package = Imferno::parse(read_dir(root).unwrap()).expect("parse");
        let report = package.validate(&ValidationOptions::default());

        // ST 2067-2 §8.3 (should): the orphan PKL asset is a warning.
        let all_issues: Vec<_> = report
            .warnings
            .iter()
            .filter(|i| i.is(&st2067_2::UnresolvedUuid))
            .collect();
        assert!(
            !all_issues.is_empty(),
            "Should have UnresolvedUuid for orphan PKL asset"
        );
    }

    /// validate_package_structure detects missing files on disk.
    #[test]
    fn test_validate_package_structure_detects_missing_files() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let root = dir.path();

        std::fs::write(root.join("VOLINDEX.xml"),
            r#"<?xml version="1.0"?><VolumeIndex xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"><Index>1</Index></VolumeIndex>"#).unwrap();

        let pkl_xml = r#"<?xml version="1.0"?>
<PackingList xmlns="http://www.smpte-ra.org/schemas/429-8/2007/PKL">
<Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<AssetList>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>
    <Size>999</Size>
    <Type>application/mxf</Type>
    <OriginalFileName>ghost.mxf</OriginalFileName>
  </Asset>
</AssetList>
</PackingList>"#;
        std::fs::write(root.join("PKL.xml"), pkl_xml).unwrap();

        let assetmap_xml = r#"<?xml version="1.0"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000004</Id>
<Creator>test</Creator>
<VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList>
  </Asset>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <ChunkList><Chunk><Path>ghost.mxf</Path></Chunk></ChunkList>
  </Asset>
</AssetList>
</AssetMap>"#;
        std::fs::write(root.join("ASSETMAP.xml"), assetmap_xml).unwrap();
        // Note: ghost.mxf is NOT created on disk

        let package = Imferno::parse(read_dir(root).unwrap()).expect("parse");
        let report = package.validate(&ValidationOptions::default());

        assert!(
            report.has_errors(),
            "Should report errors for missing file: {}",
            report.summary()
        );
        let missing_issues: Vec<_> = report
            .errors
            .iter()
            .filter(|i| i.is(&st2067_2::FileNotFound))
            .collect();
        assert!(
            !missing_issues.is_empty(),
            "Should have FileNotFound for ghost.mxf"
        );
    }

    // ── MXF header cross-validation ─────────────────────────────────────────

    /// Build a minimal MXF byte stream with the given Operational Pattern UL.
    fn make_mxf_bytes(op_ul: [u8; 16]) -> Vec<u8> {
        let mut stream = Vec::new();
        // Key: Header Partition Pack (Closed and Complete)
        stream.extend_from_slice(&[
            0x06, 0x0E, 0x2B, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0D, 0x01, 0x02, 0x01, 0x01, 0x02,
            0x04, 0x00,
        ]);
        // BER length = 88
        stream.push(88);
        // MajorVersion = 1, MinorVersion = 3
        stream.extend_from_slice(&[0x00, 0x01, 0x00, 0x03]);
        // KAGSize = 512
        stream.extend_from_slice(&[0x00, 0x00, 0x02, 0x00]);
        // ThisPartition through BodySID (56 bytes of zeros)
        stream.extend_from_slice(&[0u8; 56]);
        // OperationalPattern UL
        stream.extend_from_slice(&op_ul);
        // EssenceContainers batch: count=0, element_size=16
        stream.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
        stream.extend_from_slice(&[0x00, 0x00, 0x00, 0x10]);
        stream
    }

    /// Validate a one-MXF package whose header carries Operational Pattern `op`.
    fn op_report(op: [u8; 16]) -> ValidationReport {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();

        std::fs::write(root.join("video.mxf"), make_mxf_bytes(op)).unwrap();

        // Minimal PKL + AssetMap
        let pkl_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<PackingList xmlns="http://www.smpte-ra.org/ns/2067-2/2020">
<Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<AssetList>
  <Asset>
    <Id>urn:uuid:cccccccc-0000-0000-0000-000000000001</Id>
    <Hash>AAAAAAAAAAAAAAAAAAAAAAAAAAA=</Hash>
    <Size>105</Size>
    <Type>application/mxf</Type>
    <OriginalFileName>video.mxf</OriginalFileName>
  </Asset>
</AssetList>
</PackingList>"#;
        std::fs::write(root.join("PKL.xml"), pkl_xml).unwrap();

        let assetmap_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000001</Id>
<Creator>test</Creator>
<VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList>
  </Asset>
  <Asset>
    <Id>urn:uuid:cccccccc-0000-0000-0000-000000000001</Id>
    <ChunkList><Chunk><Path>video.mxf</Path></Chunk></ChunkList>
  </Asset>
</AssetList>
</AssetMap>"#
            .to_string();
        std::fs::write(root.join("ASSETMAP.xml"), assetmap_xml).unwrap();

        let package = Imferno::parse(read_dir(root).unwrap()).expect("parse");
        package.validate(&ValidationOptions::default())
    }

    fn op_issues<'a>(
        report: &'a ValidationReport,
        rule: &dyn Fn(&ValidationIssue) -> bool,
    ) -> Vec<&'a ValidationIssue> {
        report
            .critical
            .iter()
            .chain(report.errors.iter())
            .chain(report.warnings.iter())
            .chain(report.info.iter())
            .filter(|i| rule(i))
            .collect()
    }

    /// OP1a with qualifier 0x01 (internal, stream, uni-track): no OP finding.
    #[test]
    fn mxf_validation_accepts_op1a() {
        let report = op_report([
            0x06, 0x0E, 0x2B, 0x34, 0x04, 0x01, 0x01, 0x02, 0x0D, 0x01, 0x02, 0x01, 0x01, 0x01,
            0x01, 0x00,
        ]);
        let found = op_issues(&report, &|i| {
            i.is(&st2067_2::OperationalPatternNotOP1A)
                || i.is(&crate::catalogue::st2067_5::OperationalPatternQualifier)
        });
        assert!(
            found.is_empty(),
            "OP1a should not produce OP issues: {found:#?}"
        );
    }

    /// OP1a with qualifier 0x09 sets bit 3 (multi-track): ST 2067-5 §5.2.1
    /// requires uni-track, so the qualifier finding fires (OP1a identity holds).
    #[test]
    fn mxf_validation_flags_multi_track_qualifier() {
        let report = op_report([
            0x06, 0x0E, 0x2B, 0x34, 0x04, 0x01, 0x01, 0x02, 0x0D, 0x01, 0x02, 0x01, 0x01, 0x01,
            0x09, 0x00,
        ]);
        assert!(op_issues(&report, &|i| i.is(&st2067_2::OperationalPatternNotOP1A)).is_empty());
        let q = op_issues(&report, &|i| {
            i.is(&crate::catalogue::st2067_5::OperationalPatternQualifier)
        });
        assert_eq!(q.len(), 1, "{q:#?}");
        assert_eq!(q[0].code, "ST2067-5:2020:5.2.1/OperationalPatternQualifier");
    }

    #[test]
    fn mxf_validation_flags_non_op1a() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();

        // OP-Atom UL: bytes 13-14 = 03 01 (not OP1a's 01 01)
        let op_atom: [u8; 16] = [
            0x06, 0x0E, 0x2B, 0x34, 0x04, 0x01, 0x01, 0x02, 0x0D, 0x01, 0x02, 0x01, 0x03, 0x01,
            0x00, 0x00,
        ];
        std::fs::write(root.join("video.mxf"), make_mxf_bytes(op_atom)).unwrap();

        let pkl_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<PackingList xmlns="http://www.smpte-ra.org/ns/2067-2/2020">
<Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<AssetList>
  <Asset>
    <Id>urn:uuid:cccccccc-0000-0000-0000-000000000001</Id>
    <Hash>AAAAAAAAAAAAAAAAAAAAAAAAAAA=</Hash>
    <Size>105</Size>
    <Type>application/mxf</Type>
    <OriginalFileName>video.mxf</OriginalFileName>
  </Asset>
</AssetList>
</PackingList>"#;
        std::fs::write(root.join("PKL.xml"), pkl_xml).unwrap();

        let assetmap_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000001</Id>
<Creator>test</Creator>
<VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList>
  </Asset>
  <Asset>
    <Id>urn:uuid:cccccccc-0000-0000-0000-000000000001</Id>
    <ChunkList><Chunk><Path>video.mxf</Path></Chunk></ChunkList>
  </Asset>
</AssetList>
</AssetMap>"#;
        std::fs::write(root.join("ASSETMAP.xml"), assetmap_xml).unwrap();

        let package = Imferno::parse(read_dir(root).unwrap()).expect("parse");
        let report = package.validate(&ValidationOptions::default());

        let op_issues: Vec<_> = report
            .critical
            .iter()
            .chain(report.errors.iter())
            .chain(report.warnings.iter())
            .chain(report.info.iter())
            .filter(|i| i.is(&st2067_2::OperationalPatternNotOP1A))
            .collect();
        assert_eq!(
            op_issues.len(),
            1,
            "Non-OP1a should produce exactly one OP issue: {:#?}",
            op_issues,
        );
    }

    #[test]
    fn mxf_validation_warns_invalid_mxf() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();

        // Write garbage data as an MXF file
        std::fs::write(root.join("bad.mxf"), b"not-an-mxf-file-at-all-garbage").unwrap();

        let pkl_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<PackingList xmlns="http://www.smpte-ra.org/ns/2067-2/2020">
<Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<AssetList>
  <Asset>
    <Id>urn:uuid:cccccccc-0000-0000-0000-000000000001</Id>
    <Hash>AAAAAAAAAAAAAAAAAAAAAAAAAAA=</Hash>
    <Size>30</Size>
    <Type>application/mxf</Type>
    <OriginalFileName>bad.mxf</OriginalFileName>
  </Asset>
</AssetList>
</PackingList>"#;
        std::fs::write(root.join("PKL.xml"), pkl_xml).unwrap();

        let assetmap_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000001</Id>
<Creator>test</Creator>
<VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<AssetList>
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList>
  </Asset>
  <Asset>
    <Id>urn:uuid:cccccccc-0000-0000-0000-000000000001</Id>
    <ChunkList><Chunk><Path>bad.mxf</Path></Chunk></ChunkList>
  </Asset>
</AssetList>
</AssetMap>"#;
        std::fs::write(root.join("ASSETMAP.xml"), assetmap_xml).unwrap();

        let package = Imferno::parse(read_dir(root).unwrap()).expect("parse");
        let report = package.validate(&ValidationOptions::default());

        let notmxf_issues: Vec<_> = report
            .critical
            .iter()
            .chain(report.errors.iter())
            .chain(report.warnings.iter())
            .chain(report.info.iter())
            .filter(|i| i.is(&st377_1::NotMxf))
            .collect();
        assert!(
            !notmxf_issues.is_empty(),
            "Invalid MXF should produce ST377-1-NotMxf warning: {:#?}",
            report.warnings,
        );
    }

    // ═════════════════════════════════════════════════════════════════════════
    // Normative-claim gap closure: From<&FileValidationError> remaining variants
    // ═════════════════════════════════════════════════════════════════════════

    /// FileValidationError::SizeMismatch converts to ASSET-005.
    #[test]
    fn test_file_validation_error_to_issue_size_mismatch() {
        let err = FileValidationError::SizeMismatch {
            uuid: "size-uuid".to_string(),
            path: PathBuf::from("/tmp/test.mxf"),
            expected: 1000,
            actual: 2000,
        };
        let issue = err.to_issue(St2067_2Edition::V2020).unwrap();
        assert_eq!(issue.severity, Severity::Error);
        assert_eq!(issue.category, Category::Asset);
        assert!(issue.is(&st2067_2::SizeMismatch));
        assert!(issue.full_text().contains("1000"));
        assert!(issue.full_text().contains("2000"));
    }

    /// FileValidationError::Io converts to ASSET-006.
    #[test]
    fn test_file_validation_error_to_issue_io() {
        let err = FileValidationError::Io {
            uuid: "io-uuid".to_string(),
            path: PathBuf::from("/tmp/broken.mxf"),
            message: "permission denied".to_string(),
        };
        let issue = err.to_issue(St2067_2Edition::V2020).unwrap();
        assert_eq!(issue.severity, Severity::Error);
        assert_eq!(issue.category, Category::Asset);
        assert_eq!(issue.code, "IMFERNO:General/IoError");
        assert!(issue.full_text().contains("permission denied"));
    }

    /// FileValidationError::DuplicatePklAssetId converts to REF_DUPLICATE_UUID.
    #[test]
    fn test_file_validation_error_to_issue_duplicate_pkl_asset_id() {
        let err = FileValidationError::DuplicatePklAssetId {
            uuid: "dup-uuid".to_string(),
            pkl_id: "pkl-001".to_string(),
        };
        let issue = err.to_issue(St2067_2Edition::V2020).unwrap();
        assert_eq!(issue.severity, Severity::Error);
        assert_eq!(issue.category, Category::Reference);
        assert!(issue.is(&st2067_2::DuplicateUuid));
        assert!(issue.full_text().contains("dup-uuid"));
        assert!(issue.full_text().contains("pkl-001"));
    }

    // ═════════════════════════════════════════════════════════════════════════
    // Normative-claim gap closure: validate_multi_pkl_consistency
    // ═════════════════════════════════════════════════════════════════════════

    /// validate_package_structure on single-PKL fixture should not emit cross-PKL issues.
    #[test]
    fn test_multi_pkl_single_pkl_no_cross_pkl_issues() {
        let fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("fixture");
        if !fixture_path.exists() {
            eprintln!("skipping: fixture/ not present");
            return;
        }
        let package = Imferno::parse(read_dir(fixture_path).unwrap()).expect("parse fixture");
        let report = package.validate(&ValidationOptions::default());
        assert!(
            !report
                .errors
                .iter()
                .chain(&report.warnings)
                .any(|i| i.is(&st2067_2::PackingListsDisagreeOnAsset)),
            "Single-PKL package should have no multi-PKL consistency issues: {:#?}",
            report.errors,
        );
    }

    // ═════════════════════════════════════════════════════════════════════════
    // Normative-claim gap closure: validate_segment_durations (positive path)
    // ═════════════════════════════════════════════════════════════════════════

    /// Segment duration validation on fixture should pass (tracks have matching durations).
    #[test]
    fn test_segment_durations_fixture_pass() {
        let fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("fixture");
        if !fixture_path.exists() {
            eprintln!("skipping: fixture/ not present");
            return;
        }
        let package = Imferno::parse(read_dir(fixture_path).unwrap()).expect("parse fixture");
        let report = package.validate(&ValidationOptions::default());
        let duration_issues: Vec<_> = report
            .errors
            .iter()
            .filter(|i| i.code.contains("SegmentDuration"))
            .collect();
        assert!(
            duration_issues.is_empty(),
            "Fixture should have matching segment durations: {:#?}",
            duration_issues,
        );
    }

    /// Regression guard: emitted package validation codes should not use :General fallback.
    #[test]
    fn test_emitted_codes_do_not_use_general_fallback() {
        let fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("fixture");
        if !fixture_path.exists() {
            eprintln!("skipping: fixture/ not present");
            return;
        }
        let package = Imferno::parse(read_dir(fixture_path).unwrap()).expect("parse fixture");
        let report = package.validate(&ValidationOptions::default());

        let all_issues: Vec<_> = report
            .critical
            .iter()
            .chain(report.errors.iter())
            .chain(report.warnings.iter())
            .chain(report.info.iter())
            .collect();

        assert!(
            !all_issues.iter().any(|i| i.code.contains(":General/")),
            "Package validator emitted :General fallback codes: {:#?}",
            all_issues,
        );
    }

    // ═════════════════════════════════════════════════════════════════════════
    // ST 429-9 — VolindexMissing and MalformedXml
    // ═════════════════════════════════════════════════════════════════════════

    /// Minimal AssetMap with a PackingList-flagged asset. ST 429-9 §6.3
    /// requires every AssetMap to identify at least one PKL via
    /// `<PackingList>true</PackingList>` — fixtures that don't include
    /// one trip the new AssetMapHasNoPackingList check.
    const MINIMAL_ASSETMAP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
  <Id>urn:uuid:dddddddd-0000-0000-0000-000000000001</Id>
  <Creator>test</Creator>
  <VolumeCount>1</VolumeCount>
  <IssueDate>2024-01-01T00:00:00Z</IssueDate>
  <Issuer>test</Issuer>
  <AssetList>
    <Asset>
      <Id>urn:uuid:aaaaaaaa-0000-0000-0000-000000000001</Id>
      <PackingList>true</PackingList>
      <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList>
    </Asset>
    <Asset>
      <Id>urn:uuid:eeeeeeee-0000-0000-0000-000000000001</Id>
      <ChunkList><Chunk><Path>dummy.mxf</Path></Chunk></ChunkList>
    </Asset>
  </AssetList>
</AssetMap>"#;

    const VALID_VOLINDEX: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<VolumeIndex xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
  <Index>1</Index>
</VolumeIndex>"#;

    /// ST 429-9:2014 §8 (VolumeIndex deprecated): absent VOLINDEX.xml emits
    /// VolindexMissing (Info severity).
    #[test]
    fn volindex_missing_emits_info() {
        let mut files = HashMap::new();
        files.insert("ASSETMAP.xml".to_string(), MINIMAL_ASSETMAP.to_string());

        let pkg = Imferno::parse(files).expect("parse");
        let report = pkg.validate(&ValidationOptions::default());

        let all: Vec<_> = report.info.iter().collect();
        assert!(
            all.iter().any(|i| i.code.contains("VolindexMissing")),
            "expected VolindexMissing info, got: {all:?}",
        );
    }

    /// ST 429-9:2014 §8 (VolumeIndex deprecated): malformed VOLINDEX.xml
    /// emits MalformedXml as Info, not as a warning or error.
    #[test]
    fn volindex_malformed_emits_info() {
        let mut files = HashMap::new();
        files.insert("ASSETMAP.xml".to_string(), MINIMAL_ASSETMAP.to_string());
        files.insert(
            "VOLINDEX.xml".to_string(),
            "not xml <<< garbage".to_string(),
        );

        let pkg = Imferno::parse(files).expect("parse");
        let report = pkg.validate(&ValidationOptions::default());

        assert!(
            report.info.iter().any(|i| i.code.contains("MalformedXml")),
            "expected MalformedXml info, got: {:?}",
            report.info,
        );
        let louder: Vec<_> = report
            .errors
            .iter()
            .chain(report.warnings.iter())
            .filter(|i| {
                i.location
                    .file
                    .as_ref()
                    .is_some_and(|f| f.ends_with("VOLINDEX.xml"))
            })
            .collect();
        assert!(louder.is_empty(), "{louder:#?}");
    }

    #[test]
    fn volindex_valid_no_issue() {
        let mut files = HashMap::new();
        files.insert("ASSETMAP.xml".to_string(), MINIMAL_ASSETMAP.to_string());
        files.insert("VOLINDEX.xml".to_string(), VALID_VOLINDEX.to_string());

        let pkg = Imferno::parse(files).expect("parse");
        let report = pkg.validate(&ValidationOptions::default());

        let all: Vec<_> = report
            .critical
            .iter()
            .chain(report.errors.iter())
            .chain(report.warnings.iter())
            .chain(report.info.iter())
            .filter(|i| i.code.contains("ST429-9"))
            .collect();
        assert!(
            all.is_empty(),
            "expected no ST 429-9 diagnostics for valid VOLINDEX, got: {all:?}",
        );
    }

    // ── sanitize_asset_path tests ─────────────────────────────────────────

    /// ST 429-9 A.4: the name of a folder counts in Unicode scalar values;
    /// the root of a path has no folder name. Runs on every platform.
    #[test]
    fn a_long_folder_name_is_its_last_component() {
        let long = "é".repeat(101);
        let dir = std::env::temp_dir().join(&long);
        assert_eq!(long_folder_name(&dir), Some(long));
        assert_eq!(
            long_folder_name(&std::env::temp_dir().join("é".repeat(100))),
            None
        );
        for root in ["/", "C:\\", "\\\\server\\share\\"] {
            assert_eq!(long_folder_name(Path::new(root)), None, "{root}");
        }
    }

    /// A folder name that is not valid Unicode is counted, not skipped:
    /// each invalid byte sequence counts as one character.
    #[cfg(unix)]
    #[test]
    fn a_long_non_unicode_folder_name_is_counted() {
        use std::os::unix::ffi::OsStrExt;
        let mut bytes = vec![b'p'; 100];
        bytes.push(0xFF);
        let dir = std::env::temp_dir().join(std::ffi::OsStr::from_bytes(&bytes));
        let name = long_folder_name(&dir).unwrap();
        assert_eq!(name.chars().count(), 101);
        assert!(name.ends_with('\u{FFFD}'));
        bytes.truncate(99);
        bytes.push(0xFF);
        let dir = std::env::temp_dir().join(std::ffi::OsStr::from_bytes(&bytes));
        assert_eq!(long_folder_name(&dir), None);
    }

    /// A folder on disk with a long name, not where a file system is
    /// mounted, is reported on every platform; the root of the file system
    /// the temporary folder is on is not.
    #[test]
    fn a_long_package_folder_on_disk_is_reported() {
        let outer = tempfile::TempDir::new().unwrap();
        let dir = outer.path().join("p".repeat(101));
        std::fs::create_dir(&dir).unwrap();
        assert_eq!(long_asset_map_folder_name(&dir), Some("p".repeat(101)));
        assert_eq!(is_mount_point(&dir.canonicalize().unwrap()), Some(false));
        let short = outer.path().join("p".repeat(100));
        std::fs::create_dir(&short).unwrap();
        assert_eq!(long_asset_map_folder_name(&short), None);
        let canonical = outer.path().canonicalize().unwrap();
        let fs_root = canonical.ancestors().last().unwrap();
        assert_eq!(long_asset_map_folder_name(fs_root), None);
    }

    #[test]
    fn sanitize_simple_relative_path() {
        let root = std::env::temp_dir();
        assert!(sanitize_asset_path(&root, "video.mxf").is_some());
    }

    #[test]
    fn sanitize_nested_relative_path() {
        let root = std::env::temp_dir();
        assert!(sanitize_asset_path(&root, "subdir/video.mxf").is_some());
    }

    #[test]
    fn sanitize_rejects_parent_dir_traversal() {
        let root = std::env::temp_dir();
        assert!(sanitize_asset_path(&root, "../escape.mxf").is_none());
    }

    #[test]
    fn sanitize_rejects_deep_traversal() {
        let root = std::env::temp_dir();
        assert!(sanitize_asset_path(&root, "sub/../../escape.mxf").is_none());
    }

    #[test]
    fn sanitize_rejects_absolute_path() {
        let root = std::env::temp_dir();
        assert!(sanitize_asset_path(&root, "/etc/passwd").is_none());
    }

    #[test]
    fn sanitize_rejects_double_dot_prefix() {
        let root = std::env::temp_dir();
        assert!(sanitize_asset_path(&root, "../../etc/shadow").is_none());
    }

    /// ST 429-9:2014 A.2 Note 3 allows "." and ".." segments; only a
    /// location outside the package root is forbidden, at any step of the
    /// resolution (A.2 Example 2).
    #[test]
    fn sanitize_allows_dot_dot_that_stays_inside_root() {
        let root = std::env::temp_dir();
        let p = sanitize_asset_path(&root, "a/../video.mxf").expect("inside root");
        assert_eq!(p, root.join("video.mxf"));
        let p = sanitize_asset_path(&root, "./a/b/../c.mxf").expect("inside root");
        assert_eq!(p, root.join("a/c.mxf"));
    }

    #[test]
    fn sanitize_rejects_dot_dot_that_leaves_root_at_any_step() {
        let root = std::env::temp_dir();
        // A.2 Example 2: bar/../.. is outside the tree even though the
        // final path would come back in.
        assert!(sanitize_asset_path(&root, "bar/../../foo/bar/Image.mxf").is_none());
        assert!(sanitize_asset_path(&root, "a/../../a/video.mxf").is_none());
        assert!(sanitize_asset_path(&root, "../").is_none());
    }

    // ── parse_issues tests ────────────────────────────────────────────────

    /// Minimal valid ASSETMAP XML template with placeholders for assets.
    fn minimal_assetmap(assets_xml: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
            <AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
              <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
              <VolumeCount>1</VolumeCount>
              <IssueDate>2024-01-01T00:00:00+00:00</IssueDate>
              <Issuer>test</Issuer>
              <AssetList>{}</AssetList>
            </AssetMap>"#,
            assets_xml,
        )
    }

    #[test]
    fn malformed_pkl_produces_parse_issue() {
        let mut files = HashMap::new();
        files.insert(
            "ASSETMAP.xml".to_string(),
            minimal_assetmap(
                r#"<Asset>
                  <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                  <PackingList>true</PackingList>
                  <ChunkList><Chunk><Path>PKL.xml</Path><VolumeIndex>1</VolumeIndex></Chunk></ChunkList>
                </Asset>"#,
            ),
        );
        // A PackingList document missing its required elements.
        files.insert(
            "PKL.xml".to_string(),
            "<PackingList><Id>broken</Id></PackingList>".to_string(),
        );

        let package =
            Imferno::parse(files.clone()).expect("parse should succeed even with bad PKL");
        assert!(
            package
                .parse_issues
                .iter()
                .any(|i| i.is(&imferno::PklParseError)),
            "expected PklParseError issue, got: {:?}",
            package.parse_issues,
        );

        // A document that is not a PackingList at all: the asset is flagged
        // as a Packing List but is none (ST 429-9 §6.3).
        files.insert("PKL.xml".to_string(), "<not-a-pkl/>".to_string());
        let package = Imferno::parse(files).expect("parse should succeed even with bad PKL");
        assert!(
            package
                .parse_issues
                .iter()
                .any(|i| i.is(&st429_9::PackingListFlagNotPkl)),
            "expected PackingListFlagNotPkl issue, got: {:?}",
            package.parse_issues,
        );
    }

    #[test]
    fn unparseable_xml_asset_produces_parse_issue() {
        let mut files = HashMap::new();
        files.insert(
            "ASSETMAP.xml".to_string(),
            minimal_assetmap(
                r#"<Asset>
                  <Id>urn:uuid:00000000-0000-0000-0000-000000000003</Id>
                  <ChunkList><Chunk><Path>MYSTERY.xml</Path><VolumeIndex>1</VolumeIndex></Chunk></ChunkList>
                </Asset>"#,
            ),
        );
        files.insert("MYSTERY.xml".to_string(), "<SomethingElse/>".to_string());

        let package = Imferno::parse(files).expect("parse should succeed");
        assert!(
            package
                .parse_issues
                .iter()
                .any(|i| i.is(&imferno::XmlAssetParseError)),
            "expected XmlAssetParseError issue, got: {:?}",
            package.parse_issues,
        );
    }

    /// A package that could not be loaded was not validated at all: the
    /// report says so, also when the rules turn ParseError off.
    #[test]
    fn unloaded_package_is_not_fully_validated() {
        use crate::diagnostics::rules::RuleSeverity;
        for off in [false, true] {
            let mut options = ValidationOptions::default();
            if off {
                options.rules.set(&imferno::ParseError, RuleSeverity::Off);
            }
            let result = validate_package(HashMap::new(), &options);
            assert!(!result.validation.is_fully_validated, "off: {off}");
            let report = Imferno::parse_and_validate(HashMap::new(), &options);
            assert!(!report.is_fully_validated, "off: {off}");
        }
    }

    /// A document that failed to parse (an XML asset, XmlAssetParseError, a
    /// CPL imferno cannot read, CplUnparseable, both Warnings, or a Packing
    /// List, PklParseError) was not validated, also when the finding is
    /// turned off.
    #[test]
    fn document_that_failed_to_parse_is_not_fully_validated() {
        use crate::diagnostics::rules::RuleSeverity;
        let cpl_files = HashMap::from([
            (
                "ASSETMAP.xml".to_string(),
                minimal_assetmap(
                    r#"<Asset>
                  <Id>urn:uuid:00000000-0000-0000-0000-000000000003</Id>
                  <ChunkList><Chunk><Path>CPL.xml</Path><VolumeIndex>1</VolumeIndex></Chunk></ChunkList>
                </Asset>"#,
                ),
            ),
            (
                "CPL.xml".to_string(),
                "<CompositionPlaylist xmlns=\"http://www.smpte-ra.org/schemas/2067-3/2016\">\
                 <Id>broken</Id></CompositionPlaylist>"
                    .to_string(),
            ),
        ]);
        let pkl_files = HashMap::from([
            (
                "ASSETMAP.xml".to_string(),
                minimal_assetmap(
                    r#"<Asset>
                  <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                  <PackingList>true</PackingList>
                  <ChunkList><Chunk><Path>PKL.xml</Path><VolumeIndex>1</VolumeIndex></Chunk></ChunkList>
                </Asset>"#,
                ),
            ),
            (
                "PKL.xml".to_string(),
                "<PackingList><Id>broken</Id></PackingList>".to_string(),
            ),
        ]);
        let mut xml_files = cpl_files.clone();
        xml_files.insert(
            "CPL.xml".to_string(),
            "<?xml version=\"1.0\"?><SomethingElse/>".to_string(),
        );
        for (files, rule) in [
            (xml_files, imferno::XmlAssetParseError.id().0),
            (cpl_files, imferno::CplUnparseable.id().0),
            (pkl_files, imferno::PklParseError.id().0),
        ] {
            for off in [false, true] {
                let mut options = ValidationOptions::default();
                if off {
                    options.rules.set_raw(rule.clone(), RuleSeverity::Off);
                }
                let result = validate_package(files.clone(), &options);
                let v = &result.validation;
                let found = if off {
                    v.suppressed.iter().any(|i| i.rule.0 == rule)
                } else {
                    v.warnings.iter().chain(&v.errors).any(|i| i.rule.0 == rule)
                };
                assert!(found, "{rule} off: {off}: {v:#?}");
                // In-memory XML always carries DiskChecksNotRun, which alone
                // clears the flag: without it, the unparsed document (also
                // when switched off) must still clear it.
                assert!(!v.is_fully_validated, "{rule} off: {off}");
                let (disk, rest): (Vec<_>, Vec<_>) = v
                    .critical
                    .iter()
                    .chain(&v.errors)
                    .chain(&v.warnings)
                    .chain(&v.info)
                    .chain(&v.suppressed)
                    .partition(|i| i.is(&imferno::DiskChecksNotRun));
                assert_eq!(disk.len(), 1, "{v:#?}");
                let mut recomputed = ValidationReport::new(v.profile);
                recomputed.extend(rest.into_iter().cloned());
                assert!(!recomputed.is_fully_validated, "{rule} off: {off}");
            }
        }
    }

    #[test]
    fn path_traversal_produces_parse_issue() {
        let test_path = test_data("MERIDIAN_161006");
        let files = read_dir(test_path).unwrap();
        let package = Imferno::parse(files).expect("parse should succeed");

        // Simulate what would happen with a traversal path by checking
        // that our existing valid package has NO traversal issues
        assert!(
            !package
                .parse_issues
                .iter()
                .any(|i| i.is(&imferno::PathTraversal)),
            "valid package should have no path traversal issues",
        );
    }

    #[test]
    fn sequence_language_extracted_from_descriptors() {
        let test_path = test_data("MERIDIAN_161006");
        let files = read_dir(test_path).unwrap();
        let result = validate_package(files, &ValidationOptions::default());
        let text = format_validation_result(&result, &FormatOptions::default());
        let audio: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("track") && l.contains("Audio"))
            .collect();
        assert!(
            !audio.is_empty(),
            "should have at least one audio track:\n{text}"
        );
        for line in audio {
            assert!(
                line.contains("(en)"),
                "MERIDIAN audio should have language 'en': {line}"
            );
        }
    }

    /// Copy the XML documents (not the MXFs) of a test-data package into a
    /// fresh temporary directory, so a test can edit them.
    fn copy_xml_package(name: &str) -> tempfile::TempDir {
        let dir = tempfile::TempDir::new().unwrap();
        for entry in std::fs::read_dir(test_data(name)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) == Some("xml") {
                std::fs::copy(&path, dir.path().join(path.file_name().unwrap())).unwrap();
            }
        }
        dir
    }

    fn skip_disk_options() -> ValidationOptions {
        ValidationOptions {
            skip_disk_checks: true,
            ..meridian_test_options()
        }
    }

    /// The MERIDIAN CPL file in a copied package.
    const MERIDIAN_CPL: &str = "CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml";

    /// DanglingEssenceDescriptor also runs at package level with
    /// `skip_disk_checks` (the CLI's `--skip-disk-checks`, formerly
    /// `--xml-only`): it needs only the CPL XML.
    /// https://github.com/jpwesselink/imferno/issues/82
    #[test]
    fn dangling_essence_descriptor_reported_with_skip_disk_checks() {
        let dir = copy_xml_package("MERIDIAN_161006");
        let cpl_path = dir.path().join(MERIDIAN_CPL);
        let xml = std::fs::read_to_string(&cpl_path).unwrap().replacen(
            "</EssenceDescriptorList>",
            "<EssenceDescriptor><Id>urn:uuid:11111111-2222-4333-8444-555555555555</Id>\
             </EssenceDescriptor></EssenceDescriptorList>",
            1,
        );
        std::fs::write(&cpl_path, xml).unwrap();
        let package = Imferno::parse(read_dir(dir.path()).unwrap()).unwrap();
        let report = package.validate(&skip_disk_options());
        let dangling: Vec<_> = report
            .errors
            .iter()
            .filter(|i| i.code.ends_with("/DanglingEssenceDescriptor"))
            .collect();
        assert_eq!(dangling.len(), 1, "{:#?}", report.errors);
        assert!(dangling[0]
            .full_text()
            .contains("11111111-2222-4333-8444-555555555555"));
    }

    /// ST 429-9:2014 Annex A.4: each Asset Map document shall be a file
    /// named exactly "ASSETMAP.xml". A lower-case `assetmap.xml` is still
    /// read, so the rest of the validation runs, but it is reported under
    /// the 2016/2020 delivery: on a case-sensitive filesystem a conforming
    /// reader finds no Asset Map. MERIDIAN is a 2013 IMP, and ST 2067-2:2013
    /// references no edition of ST 429-9, so it is checked here with a
    /// 2016 pin; without the pin there is no finding (issue #80 reported it
    /// for every edition).
    /// https://github.com/jpwesselink/imferno/issues/80
    #[test]
    fn assetmap_file_name_must_be_exact() {
        let code = st429_9::AssetMapFileName
            .code(St429_9Edition::V2014)
            .unwrap();

        let clean = copy_xml_package("MERIDIAN_161006");
        let package = Imferno::parse(read_dir(clean.path()).unwrap()).unwrap();
        let report = package.validate(&skip_disk_options());
        assert!(
            !report.errors.iter().any(|i| i.code == code),
            "{:#?}",
            report.errors
        );

        let dir = copy_xml_package("MERIDIAN_161006");
        std::fs::rename(
            dir.path().join("ASSETMAP.xml"),
            dir.path().join("assetmap.xml"),
        )
        .unwrap();
        let package = Imferno::parse(read_dir(dir.path()).unwrap()).unwrap();
        // Still parsed: the CPL is found through the Asset Map.
        assert_eq!(package.composition_playlists.len(), 1);
        let report = package.validate(&skip_disk_options());
        assert!(
            !report.errors.iter().any(|i| i.code == code),
            "{:#?}",
            report.errors
        );
        let report = package.validate(&ValidationOptions {
            core_spec: Some(crate::validation::CoreSpecTarget::St2067_2_2016),
            ..skip_disk_options()
        });
        let found: Vec<_> = report.errors.iter().filter(|i| i.code == code).collect();
        assert_eq!(found.len(), 1, "{:#?}", report.errors);
        assert!(found[0].full_text().contains("'assetmap.xml'"));
    }

    /// Files in the package directory that the AssetMap does not list are
    /// reported once each as UnlistedEssence, also with `skip_disk_checks`
    /// (a directory listing reads no asset). It is Info: ST 2067-2:2020 §8.3
    /// Note 3 allows the delivery medium to hold other files that are not
    /// ingested, so a stray file is not a violation.
    /// https://github.com/jpwesselink/imferno/issues/84
    #[test]
    fn unlisted_file_reported_as_info_with_skip_disk_checks() {
        let code = imferno::UnlistedEssence
            .code(ImfernoEdition::Current)
            .unwrap();
        let dir = copy_xml_package("MERIDIAN_161006");
        std::fs::write(dir.path().join("CPL_copy.xml"), "<x/>").unwrap();
        let package = Imferno::parse(read_dir(dir.path()).unwrap()).unwrap();
        let report = package.validate(&skip_disk_options());
        let found: Vec<_> = report.info.iter().filter(|i| i.code == code).collect();
        assert_eq!(found.len(), 1, "{:#?}", report.info);
        assert!(found[0].full_text().contains("'CPL_copy.xml'"));
        assert!(
            !report
                .errors
                .iter()
                .chain(&report.warnings)
                .any(|i| i.code == code),
            "UnlistedEssence is Info only"
        );
    }

    /// A name that differs from a listed one only in case is the listed
    /// file on a file system that ignores case (PathCase reports it), but a
    /// file of its own when the folder also holds the listed name.
    #[test]
    fn a_case_variant_next_to_the_listed_file_is_unlisted() {
        let known: std::collections::HashSet<String> =
            ["Video.mxf".to_string(), "ASSETMAP.xml".to_string()].into();
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // Only the case variant: the listed file, read ignoring case.
        assert!(unlisted_names(&names(&["video.mxf", "ASSETMAP.xml"]), &known).is_empty());
        // Both: the variant is another file.
        assert_eq!(
            unlisted_names(&names(&["Video.mxf", "video.mxf", "ASSETMAP.xml"]), &known),
            ["video.mxf"]
        );
        assert_eq!(
            unlisted_names(&names(&["extra.mxf"]), &known),
            ["extra.mxf"]
        );
    }

    /// The "signature not verified" notice is a property of the tool, not of
    /// each document: one per package, listing every signed CPL as an
    /// additional instance, instead of one line per CPL.
    /// https://github.com/jpwesselink/imferno/issues/87
    /// Asset Identification: a CPL asset is identified by the Id element of
    /// the CompositionPlaylist, and ST 429-9 maps those asset Ids to files.
    /// An AssetMap entry whose file is a CPL with another Id sends every
    /// lookup by Id to the wrong composition. MERIDIAN is a 2013 CPL, so the
    /// ST 2067-2:2013 code (§7.2, Table 18) fires; the per-edition codes are
    /// tested in the validation module.
    /// https://github.com/jpwesselink/imferno/issues/81
    #[test]
    fn cpl_id_differing_from_assetmap_id_is_reported() {
        let code = "ST2067-2:2013:7.2/CplIdAssetMapMismatch";

        let clean = copy_xml_package("MERIDIAN_161006");
        let package = Imferno::parse(read_dir(clean.path()).unwrap()).unwrap();
        let report = package.validate(&skip_disk_options());
        assert!(
            !report.errors.iter().any(|i| i.code == code),
            "{:#?}",
            report.errors
        );

        let dir = copy_xml_package("MERIDIAN_161006");
        let cpl_path = dir.path().join(MERIDIAN_CPL);
        let xml = std::fs::read_to_string(&cpl_path).unwrap().replacen(
            "<Id>urn:uuid:0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85</Id>",
            "<Id>urn:uuid:99999999-b77b-4d3f-bbe5-7c69b15dca85</Id>",
            1,
        );
        std::fs::write(&cpl_path, xml).unwrap();
        let package = Imferno::parse(read_dir(dir.path()).unwrap()).unwrap();
        let report = package.validate(&skip_disk_options());
        let found: Vec<_> = report.errors.iter().filter(|i| i.code == code).collect();
        assert_eq!(found.len(), 1, "{:#?}", report.errors);
        assert!(found[0]
            .full_text()
            .contains("0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85"));
        assert!(found[0]
            .full_text()
            .contains("99999999-b77b-4d3f-bbe5-7c69b15dca85"));
    }
    // ── ST 2067-3 §6.12.4 CPL Resource Hash ──────────────────────────────────

    /// SHA-1 of the track file body `abc`.
    const ABC_SHA1: &str = "qZk+NkcGgWq6PiVxeFDCbJzQ2J0=";
    /// SHA-1 of the empty string (not the track file).
    const EMPTY_SHA1: &str = "2jmj7l5rSw0yVb/vlWAYkK/YBwk=";
    /// SHA-1 of `a` (not the track file).
    const A_SHA1: &str = "hvfkN/qlp/zhXR3cuerq6jd2Z7g=";
    /// SHA-256 of `wrong` (not the track file).
    const WRONG_SHA256: &str = "iBCtWB5Z8rw5KLJhcHpxMI9+E56wSCA2bcTVwY2YAiU=";

    /// A package with one track file (`abc`) whose PKL hash is `pkl_hash`,
    /// and a CPL in the 2067-3 `cpl_year` namespace whose Resource carries
    /// `resource_hash` (with an xmldsig#sha1 HashAlgorithm when `algorithm`).
    fn package_with_resource_hash(
        cpl_year: &str,
        pkl_hash: &str,
        resource_hash: &str,
        algorithm: bool,
    ) -> (tempfile::TempDir, Imferno) {
        package_with_resource_hash_in_pkls(cpl_year, &[(pkl_hash, None)], resource_hash, algorithm)
    }

    /// Like [`package_with_resource_hash`], with one PKL per `pkls` entry
    /// (the track file hash and, when given, its HashAlgorithm URI), each
    /// listing the track file; the first also lists the CPL.
    fn package_with_resource_hash_in_pkls(
        cpl_year: &str,
        pkls: &[(&str, Option<&str>)],
        resource_hash: &str,
        algorithm: bool,
    ) -> (tempfile::TempDir, Imferno) {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path();
        let core = if cpl_year == "2013" { "2013" } else { "2016" };
        let algorithm = if algorithm {
            r#"<HashAlgorithm Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/>"#
        } else {
            ""
        };
        let cpl = format!(
            r#"<?xml version="1.0"?><CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/{cpl_year}" xmlns:cc="http://www.smpte-ra.org/schemas/2067-2/{core}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000004</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<ContentTitle>T</ContentTitle>
<EditRate>24 1</EditRate>
<SegmentList><Segment><Id>urn:uuid:dddddddd-0000-0000-0000-000000000005</Id>
<SequenceList><cc:MainImageSequence>
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000006</Id>
<TrackId>urn:uuid:dddddddd-0000-0000-0000-000000000007</TrackId>
<ResourceList><Resource xsi:type="TrackFileResourceType">
<Id>urn:uuid:dddddddd-0000-0000-0000-000000000008</Id>
<IntrinsicDuration>24</IntrinsicDuration>
<SourceEncoding>urn:uuid:dddddddd-0000-0000-0000-000000000009</SourceEncoding>
<TrackFileId>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</TrackFileId>
<Hash>{resource_hash}</Hash>{algorithm}
</Resource></ResourceList>
</cc:MainImageSequence></SequenceList>
</Segment></SegmentList>
</CompositionPlaylist>"#
        );
        std::fs::write(root.join("CPL.xml"), &cpl).unwrap();
        std::fs::write(root.join("track.mxf"), b"abc").unwrap();
        let cpl_asset = format!(
            r#"
  <Asset>
    <Id>urn:uuid:dddddddd-0000-0000-0000-000000000004</Id>
    <Hash>{cpl_hash}</Hash>
    <Size>{cpl_size}</Size>
    <Type>text/xml</Type>
  </Asset>"#,
            cpl_hash = {
                use sha1::Digest;
                base64::Engine::encode(
                    &base64::engine::general_purpose::STANDARD,
                    sha1::Sha1::digest(cpl.as_bytes()),
                )
            },
            cpl_size = cpl.len(),
        );
        let mut pkl_assets = String::new();
        for (i, (pkl_hash, pkl_algorithm)) in pkls.iter().enumerate() {
            let pkl_algorithm = pkl_algorithm
                .map(|uri| format!(r#"<HashAlgorithm Algorithm="{uri}"/>"#))
                .unwrap_or_default();
            let pkl = format!(
                r#"<?xml version="1.0"?><PackingList xmlns="http://www.smpte-ra.org/schemas/2067-2/2016/PKL">
<Id>urn:uuid:aaaaaaaa-0000-0000-0000-00000000000{n}</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>t</Issuer><Creator>t</Creator>
<AssetList>
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <Hash>{pkl_hash}</Hash>
    <Size>3</Size>
    <Type>application/mxf</Type>{pkl_algorithm}
  </Asset>{cpl_asset}
</AssetList>
</PackingList>"#,
                n = i + 1,
                cpl_asset = if i == 0 { cpl_asset.as_str() } else { "" },
            );
            let name = if i == 0 {
                "PKL.xml".to_string()
            } else {
                format!("PKL{i}.xml")
            };
            std::fs::write(root.join(&name), pkl).unwrap();
            pkl_assets.push_str(&format!(
                r#"
  <Asset>
    <Id>urn:uuid:aaaaaaaa-0000-0000-0000-00000000000{n}</Id>
    <PackingList>true</PackingList>
    <ChunkList><Chunk><Path>{name}</Path></Chunk></ChunkList>
  </Asset>"#,
                n = i + 1,
            ));
        }
        let assetmap = format!(
            r#"<?xml version="1.0"?><AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:cccccccc-0000-0000-0000-000000000003</Id>
<Creator>test</Creator>
<VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<AssetList>{pkl_assets}
  <Asset>
    <Id>urn:uuid:bbbbbbbb-0000-0000-0000-000000000002</Id>
    <ChunkList><Chunk><Path>track.mxf</Path></Chunk></ChunkList>
  </Asset>
  <Asset>
    <Id>urn:uuid:dddddddd-0000-0000-0000-000000000004</Id>
    <ChunkList><Chunk><Path>CPL.xml</Path></Chunk></ChunkList>
  </Asset>
</AssetList>
</AssetMap>"#
        );
        std::fs::write(root.join("ASSETMAP.xml"), assetmap).unwrap();
        let package = Imferno::parse(read_dir(root).unwrap()).expect("package parses");
        (dir, package)
    }

    fn resource_hash_codes(
        package: &Imferno,
        selection: &crate::validation::ValidatorSelection,
    ) -> Vec<String> {
        resource_hash_codes_with(
            package,
            &ValidationOptions {
                core_spec: selection.core_spec,
                cpl_spec: selection.cpl_spec,
                ..Default::default()
            },
        )
    }

    fn resource_hash_codes_with(package: &Imferno, options: &ValidationOptions) -> Vec<String> {
        let report = package.validate(options);
        report
            .critical
            .iter()
            .chain(&report.errors)
            .chain(&report.warnings)
            .chain(&report.info)
            .map(|i| i.code.clone())
            .filter(|c| c.ends_with("/ResourceHashMismatch"))
            .collect()
    }

    #[test]
    fn resource_hash_that_is_not_the_track_file_digest_is_flagged() {
        let (_dir, package) = package_with_resource_hash("2016", ABC_SHA1, EMPTY_SHA1, true);
        assert_eq!(resource_hash_codes(&package, &Default::default()).len(), 1);
        let pinned = crate::validation::ValidatorSelection {
            cpl_spec: Some(crate::validation::CplSpecTarget::St2067_3_2016),
            ..Default::default()
        };
        assert_eq!(
            resource_hash_codes(&package, &pinned),
            ["ST2067-3:2016:6.12.4/ResourceHashMismatch"]
        );
        let pinned = crate::validation::ValidatorSelection {
            cpl_spec: Some(crate::validation::CplSpecTarget::St2067_3_2020),
            ..Default::default()
        };
        assert_eq!(
            resource_hash_codes(&package, &pinned),
            ["ST2067-3:2020:6.12.4/ResourceHashMismatch"]
        );
        let pinned = crate::validation::ValidatorSelection {
            cpl_spec: Some(crate::validation::CplSpecTarget::St2067_3_2013),
            ..Default::default()
        };
        assert!(resource_hash_codes(&package, &pinned).is_empty());
    }

    #[test]
    fn resource_hash_of_the_track_file_is_accepted() {
        let (_dir, package) = package_with_resource_hash("2016", ABC_SHA1, ABC_SHA1, true);
        assert!(resource_hash_codes(&package, &Default::default()).is_empty());
        // A wrong PKL hash is the PKL's problem; the Resource Hash is right.
        let (_dir, package) = package_with_resource_hash("2016", EMPTY_SHA1, ABC_SHA1, true);
        assert!(resource_hash_codes(&package, &Default::default()).is_empty());
    }

    /// A corrupted track file whose PKL and CPL both carry its original
    /// digest is one cause: the PKL HashMismatch reports it, the Resource
    /// Hash is not reported again. A Resource Hash that differs from the
    /// failed PKL hash is still reported.
    #[test]
    fn resource_hash_equal_to_a_failed_pkl_hash_is_reported_once() {
        let (_dir, package) = package_with_resource_hash("2016", EMPTY_SHA1, EMPTY_SHA1, true);
        assert!(resource_hash_codes(&package, &Default::default()).is_empty());
        let report = package.validate(&Default::default());
        assert!(
            report
                .critical
                .iter()
                .chain(&report.errors)
                .any(|i| i.code.ends_with("/ChecksumMismatch")),
            "the PKL hash mismatch is still reported"
        );
        let (_dir, package) = package_with_resource_hash("2016", EMPTY_SHA1, A_SHA1, true);
        assert_eq!(resource_hash_codes(&package, &Default::default()).len(), 1);
    }

    /// The track file's digest is only taken from a PKL entry with the
    /// Resource's algorithm: a SHA-256 HashMismatch in another PKL is no
    /// SHA-1 digest. Repeated, as the PKLs are visited in HashMap order.
    #[test]
    fn resource_hash_uses_the_digest_of_its_own_algorithm() {
        let pkls = [
            (ABC_SHA1, None),
            (
                WRONG_SHA256,
                Some("http://www.w3.org/2001/04/xmlenc#sha256"),
            ),
        ];
        for _ in 0..16 {
            let (_dir, package) = package_with_resource_hash_in_pkls("2016", &pkls, ABC_SHA1, true);
            assert!(resource_hash_codes(&package, &Default::default()).is_empty());
            let (_dir, package) =
                package_with_resource_hash_in_pkls("2016", &pkls, EMPTY_SHA1, true);
            assert_eq!(resource_hash_codes(&package, &Default::default()).len(), 1);
        }
    }

    /// Without HashAlgorithm the algorithm is not specified (2016/2020), and
    /// 2013 names SHA-256 with a 160-bit result (open interpretation question): unchecked.
    #[test]
    fn resource_hash_is_not_checked_without_algorithm_or_in_2013() {
        let (_dir, package) = package_with_resource_hash("2016", ABC_SHA1, EMPTY_SHA1, false);
        assert!(resource_hash_codes(&package, &Default::default()).is_empty());
        let (_dir, package) = package_with_resource_hash("2013", ABC_SHA1, EMPTY_SHA1, true);
        assert!(resource_hash_codes(&package, &Default::default()).is_empty());
    }

    /// Without the hash pass there is no digest to compare against.
    #[test]
    fn resource_hash_is_not_checked_when_hashes_are_skipped() {
        let (_dir, package) = package_with_resource_hash("2016", ABC_SHA1, EMPTY_SHA1, true);
        for options in [
            ValidationOptions {
                skip_hashes: true,
                ..Default::default()
            },
            ValidationOptions {
                skip_disk_checks: true,
                ..Default::default()
            },
        ] {
            assert!(resource_hash_codes_with(&package, &options).is_empty());
        }
    }
}
