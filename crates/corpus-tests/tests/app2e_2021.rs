//! App2E 2021 constraint validation tests against the vendored corpus.
//!
//!
//! These tests verify that the full validation pipeline (core constraints +
//! App2E) correctly accepts valid CPLs and rejects invalid ones.

use corpus_tests::{errors, read_cpl};
use imferno_core::validation::validate_cpl;

// ── VALID ────────────────────────────────────────────────────────────────────

///
/// P3 D65 / PQ / JPEG 2000 HT / 10-bit RGB / FullFrame / 1920×1080.
/// Core constraints + App2E should both pass.
#[test]
fn app2e2021_valid_cpl() {
    let cpl = read_cpl("Application2E2021/CPL_b2e1ace2-9c7d-4c12-b2f7-24bde303869e.xml");
    let issues = validate_cpl(&cpl);
    assert!(
        errors(&issues).is_empty(),
        "expected no errors; got: {:#?}",
        errors(&issues)
    );
}

// ── INVALID ───────────────────────────────────────────────────────────────────

///
/// Interlaced frame layout is prohibited by App2E (progressive-scan only).
#[test]
fn app2e2021_bad_frame_structure() {
    let cpl = read_cpl(
        "Application2E2021/CPL_b2e1ace2-9c7d-4c12-b2f7-24bde303869e-bad-frame-structure.xml",
    );
    let issues = validate_cpl(&cpl);
    assert!(
        !errors(&issues).is_empty(),
        "expected errors for interlaced frame structure"
    );
}

///
/// PictureCompression UL `03010101` is the JPEG 2000 Digital Cinema Profile
/// label of the SMPTE Labels register: JPEG 2000, but not a profile of the
/// 2023 table (§5.5.2 Table 6). The table lists the combinations
/// "implementations shall support"; imferno reads it as the combinations a
/// file is expected to use, so a profile outside it is a Warning
/// (J2KProfileNotAllowed), not J2KRequired.
#[test]
fn app2e2021_bad_codec() {
    let cpl = read_cpl("Application2E2021/CPL_b2e1ace2-9c7d-4c12-b2f7-24bde303869e-bad-codec.xml");
    let issues = validate_cpl(&cpl);
    let found: Vec<_> = issues
        .iter()
        .filter(|i| i.code.ends_with("/J2KProfileNotAllowed"))
        .collect();
    assert!(
        !found.is_empty()
            && found
                .iter()
                .all(|i| i.severity == imferno_core::Severity::Warning),
        "expected J2KProfileNotAllowed as a Warning; got: {issues:#?}"
    );
    assert!(!issues.iter().any(|i| i.code.ends_with("/J2KRequired")));
}

///
/// Invalid colorimetry system (mismatched CP/TC/CE triplet per Table 3).
#[test]
fn app2e2021_bad_color() {
    let cpl = read_cpl("Application2E2021/CPL_b2e1ace2-9c7d-4c12-b2f7-24bde303869e-bad-color.xml");
    let issues = validate_cpl(&cpl);
    assert!(
        !errors(&issues).is_empty(),
        "expected errors for invalid colorimetry system"
    );
}

///
/// CC-Namespaces CPL uses prefixed XML namespaces (ns3/ns4/ns6) and declares an
/// App2E application identification. Namespace stripping must succeed and
/// App2E validation must pass.
///
/// Note: The reference test asserts 2 errors (namespace mismatch warnings counted as errors).
/// Our validator models namespace mismatches as warnings, not errors.
///
/// The fixture also carries an `ns6:IABSequence` with no accompanying
/// MainAudioSequence. An earlier pin expected the (since removed)
/// `MainAudioMissing` error here; that rule was invented — no edition of
/// ST 2067-201 (nor ST 2067-2:2020 §6.3.2, "zero or more Audio Virtual
/// Tracks") requires a MainAudioSequence alongside an IABSequence — and
/// was deleted per AUDIT-14, so the CPL validates clean again.
#[test]
fn app2e2021_cc_namespaces() {
    let cpl =
        read_cpl("Application2E2021/CPL_3714715a-af0c-4a89-9cc9-c99f61e7eb6d_CC-Namespaces.xml");
    let issues = validate_cpl(&cpl);
    assert!(
        errors(&issues).is_empty(),
        "expected no errors for the CC-Namespaces CPL; got: {:#?}",
        errors(&issues)
    );
}
