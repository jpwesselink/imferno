//! Shared helpers for corpus-based regression tests.
//!
//! All tests in this crate read real IMF package files from the workspace
//! `test-data/` directory and run them through the public parser + validator
//! APIs. They are ported from the published IMF test corpus.

use std::path::PathBuf;

pub mod random_access;

/// Absolute path to the workspace `test-data/` directory.
pub fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap() // crates/
        .parent()
        .unwrap() // workspace root
        .join("test-data")
}

/// Read and parse a CPL from a path relative to `test-data/`.
///
/// Panics with a clear message if the file cannot be read or parsed.
pub fn read_cpl(rel: &str) -> imferno_core::cpl::CompositionPlaylist {
    let path = corpus_dir().join(rel);
    let xml = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    imferno_core::cpl::parse_cpl(&xml)
        .unwrap_or_else(|e| panic!("cannot parse {}: {e:?}", path.display()))
}

/// Parse and validate an IMF package from an in-memory file map.
///
/// Keys are plain basenames (no absolute paths), so `root_path` is empty
/// and file-manifest / MXF-header checks are skipped. Only structural and
/// reference validation runs — ideal for SCM and other XML-only tests.
pub fn validate_package(
    files: std::collections::HashMap<String, String>,
) -> imferno_core::ValidationReport {
    imferno_core::package::Imferno::parse_and_validate(
        files,
        &imferno_core::package::ValidationOptions::default(),
    )
}

/// Filter issues down to errors and criticals.
pub fn errors(issues: &[imferno_core::ValidationIssue]) -> Vec<&imferno_core::ValidationIssue> {
    issues
        .iter()
        .filter(|i| {
            i.severity == imferno_core::Severity::Error
                || i.severity == imferno_core::Severity::Critical
        })
        .collect()
}

/// Whether `report` would be fully validated but for the package files not
/// being read. XML-only validation always carries `DiskChecksNotRun`, which
/// clears `is_fully_validated` by itself: this drops that one finding and
/// recomputes the flag from the rest, switched-off (suppressed) findings
/// included, so a test can still tell whether something else was not
/// validated.
pub fn fully_validated_but_for_the_disk(report: &imferno_core::ValidationReport) -> bool {
    fully_validated_without(report, &["DiskChecksNotRun"])
}

/// [`fully_validated_but_for_the_disk`], also dropping the coverage notices
/// named in `also` (each must be in the report once), so a test can prove
/// that the notice it is about clears the flag on its own.
pub fn fully_validated_without(report: &imferno_core::ValidationReport, names: &[&str]) -> bool {
    assert!(!report.is_fully_validated, "{report}");
    let issues: Vec<_> = report
        .critical
        .iter()
        .chain(&report.errors)
        .chain(&report.warnings)
        .chain(&report.info)
        .chain(&report.suppressed)
        .collect();
    for name in names {
        assert_eq!(
            issues.iter().filter(|i| i.rule_name() == *name).count(),
            1,
            "{name}: {report}"
        );
    }
    let mut recomputed = imferno_core::ValidationReport::new(report.profile);
    recomputed.extend(
        issues
            .into_iter()
            .filter(|i| !names.contains(&i.rule_name()))
            .cloned(),
    );
    recomputed.is_fully_validated
}

/// The findings of `issues` that are a generic schema rule (`XSD/*`) where
/// a named rule of the schema's standard was expected: a schema error of a
/// vendored schema outside its xmldsig parts. Each type of a vendored
/// schema has a rule per kind of error (`ST2067-3/SegmentListElementMissing`);
/// the generic rules stay for the xmldsig parts, a caller's own schema, a
/// namespace without a schema and validation that could not run.
pub fn generic_schema_findings<'a>(
    issues: impl IntoIterator<Item = &'a imferno_core::ValidationIssue>,
) -> Vec<&'a imferno_core::ValidationIssue> {
    const GENERIC: &[&str] = &[
        "XSD/ElementMissing",
        "XSD/UnexpectedElement",
        "XSD/PatternInvalid",
        "XSD/TypeInvalid",
        "XSD/SchemaConstraintFailed",
    ];
    // Elements of the xmldsig schema (W3C XML Signature) that an error
    // in a Signer or Signature names.
    const XMLDSIG: &[&str] = &[
        "Signature",
        "SignedInfo",
        "SignatureValue",
        "KeyInfo",
        "KeyName",
        "X509Data",
        "X509IssuerSerial",
        "X509IssuerName",
        "X509SerialNumber",
        "X509Certificate",
        "Reference",
        "DigestMethod",
        "DigestValue",
        "Transforms",
        "Transform",
        "CanonicalizationMethod",
        "SignatureMethod",
        "Object",
    ];
    issues
        .into_iter()
        .filter(|i| GENERIC.contains(&i.rule.0.as_str()) && i.edition != "custom")
        .filter(|i| {
            !i.message.contains("declared as ds:")
                && !i
                    .location
                    .path
                    .as_deref()
                    .is_some_and(|p| XMLDSIG.contains(&p))
        })
        .collect()
}
