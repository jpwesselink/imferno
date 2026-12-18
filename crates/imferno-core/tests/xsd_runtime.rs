//! Integration tests for the runtime-XSD validation path.
//!
//! Exercises `imferno_core::xsd::validate_against_schema` against real
//! SMPTE CPL fixtures + synthetic broken CPLs.
//!
//! Run with:
//!
//!     cargo test -p imferno-core --test xsd_runtime

use std::fs;
use std::path::{Path, PathBuf};

use imferno_core::cpl::parse_cpl;
use imferno_core::validation::validate_cpl;
use imferno_core::xsd::{
    validate_against_composite_schema, validate_against_schema, validate_cpl_xml,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .unwrap()
}

fn specs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("specs")
}

fn read_xsd(name: &str) -> String {
    fs::read_to_string(specs_dir().join(name)).unwrap_or_else(|e| panic!("read xsd {name}: {e}"))
}

fn list_fixtures(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with(prefix) && n.ends_with(".xml"))
                .unwrap_or(false)
        })
        .collect();
    entries.sort();
    entries
}

/// All 20 real fixtures should report XSD-valid (any failures here
/// signal a regression in the runtime-XSD pipeline against real CPLs).
///
/// The fixtures use dcml-typed elements; those are validated against the
/// inlined dcml types (see `xsd::inline_dcml_types`).
#[test]
fn real_fixtures_validate_as_xsd_clean() {
    let schema_xml = read_xsd("st2067-3a-2013.xsd");
    let fixture_dir = repo_root().join("test-data/Application2Extended");
    let fixtures = list_fixtures(&fixture_dir, "CPL_");
    assert!(!fixtures.is_empty(), "no CPL fixtures found");

    for path in &fixtures {
        let name = path.file_name().unwrap().to_string_lossy();
        let cpl_xml = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {name}: {e}"));
        let issues = validate_against_schema(&cpl_xml, &schema_xml, None);
        assert!(
            issues.is_empty(),
            "expected XSD-clean for {name}, got {} issues:\n{:#?}",
            issues.len(),
            issues
        );
    }
}

/// Synthetic deliberately-broken CPLs that exercise the translator's
/// classification logic against the production path.
#[test]
fn synthetic_broken_cpls_fire_expected_codes() {
    let schema_xml = read_xsd("st2067-3a-2013.xsd");

    let missing_issue_date = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
        <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
        <ContentTitle>X</ContentTitle>
        <EditRate>24 1</EditRate>
        <SegmentList><Segment>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
            <SequenceList/>
        </Segment></SegmentList>
    </CompositionPlaylist>"#;
    let issues = validate_against_schema(missing_issue_date, &schema_xml, None);
    assert!(
        !issues.is_empty(),
        "missing IssueDate must fire at least one issue"
    );
    assert!(
        issues
            .iter()
            .any(|i| i.rule.0.starts_with("XSD/ElementMissing")),
        "missing IssueDate must classify as XSD/ElementMissing: {issues:#?}"
    );

    let bad_date = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
        <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
        <IssueDate>not-a-date</IssueDate>
        <ContentTitle>X</ContentTitle>
        <EditRate>24 1</EditRate>
        <SegmentList><Segment>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
            <SequenceList/>
        </Segment></SegmentList>
    </CompositionPlaylist>"#;
    let issues = validate_against_schema(bad_date, &schema_xml, None);
    assert!(
        issues
            .iter()
            .any(|i| i.rule.0.starts_with("XSD/TypeInvalid")),
        "bad xs:dateTime must classify as XSD/TypeInvalid: {issues:#?}"
    );

    let out_of_order = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
        <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
        <EditRate>24 1</EditRate>
        <IssueDate>2025-01-01T00:00:00Z</IssueDate>
        <ContentTitle>X</ContentTitle>
        <SegmentList><Segment>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
            <SequenceList/>
        </Segment></SegmentList>
    </CompositionPlaylist>"#;
    let issues = validate_against_schema(out_of_order, &schema_xml, None);
    assert!(
        !issues.is_empty(),
        "out-of-order elements must fire at least one issue"
    );
    // Out-of-order produces a mix of ElementMissing (expected here but found
    // elsewhere) and possibly UnexpectedElement — assert the bag is non-empty
    // and includes at least one of those two.
    assert!(
        issues.iter().any(|i| {
            i.rule.0.starts_with("XSD/ElementMissing")
                || i.rule.0.starts_with("XSD/UnexpectedElement")
        }),
        "out-of-order must classify as ElementMissing or UnexpectedElement: {issues:#?}"
    );
}

/// Composite-schema path: imports are resolved against vendored stubs
/// so elements typed against dcml: types actually get validated
/// instead of being silently lax-validated. This is what closes the
/// gap noted in `specs/comparisons/imf-cpl.md` for real CPLs.
#[test]
fn composite_schema_validates_real_fixture_with_dcml_types_bound() {
    let primary = specs_dir().join("st2067-3a-2013.xsd");
    let specs = specs_dir();
    let fixture = repo_root()
        .join("test-data/Application2Extended/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml");
    let cpl_xml = fs::read_to_string(&fixture).unwrap_or_else(|e| panic!("read fixture: {e}"));
    let issues = validate_against_composite_schema(&cpl_xml, &primary, &specs, None);
    // The well-formed BLACKL fixture should still be XSD-valid even
    // with dcml types bound — if it's not, our stub is mis-spec'd
    // or the fixture has a real bug.
    assert!(
        issues.is_empty(),
        "real fixture should validate under composite schema; got {} issues:\n{:#?}",
        issues.len(),
        issues
    );
}

/// Composite-schema path: built-in type violations still fire under
/// the composite path (built-in types are always validated regardless
/// of import-resolution state).
#[test]
fn composite_schema_still_catches_builtin_type_violations() {
    let primary = specs_dir().join("st2067-3a-2013.xsd");
    let specs = specs_dir();
    let bad_date = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
        <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
        <IssueDate>not-a-date</IssueDate>
        <ContentTitle>X</ContentTitle>
        <EditRate>24 1</EditRate>
        <SegmentList><Segment>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
            <SequenceList/>
        </Segment></SegmentList>
    </CompositionPlaylist>"#;
    let issues = validate_against_composite_schema(bad_date, &primary, &specs, None);
    assert!(
        issues
            .iter()
            .any(|i| i.rule.0.starts_with("XSD/TypeInvalid")),
        "bad xs:dateTime under composite must classify as TypeInvalid: {issues:#?}"
    );
}

/// `dcml:UUIDType`'s URN pattern fires under the composite path just like
/// built-in types do.
#[test]
fn composite_schema_catches_dcml_typed_violations() {
    let primary = specs_dir().join("st2067-3a-2013.xsd");
    let specs = specs_dir();
    let bad_uuid = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
        <Id>not-a-uuid</Id>
        <IssueDate>2025-01-01T00:00:00Z</IssueDate>
        <ContentTitle>X</ContentTitle>
        <EditRate>24 1</EditRate>
        <SegmentList><Segment>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
            <SequenceList/>
        </Segment></SegmentList>
    </CompositionPlaylist>"#;
    let issues = validate_against_composite_schema(bad_uuid, &primary, &specs, None);
    assert!(
        issues.iter().any(|i| {
            i.rule.0.starts_with("XSD/PatternInvalid") || i.rule.0.starts_with("XSD/TypeInvalid")
        }),
        "bad UUIDType must classify as Pattern/TypeInvalid: {issues:#?}"
    );
}

/// The in-memory path (used by `validate_parsed_cpl` on native and wasm)
/// enforces dcml facets too, without touching the filesystem.
#[test]
fn in_memory_schema_catches_dcml_typed_violations() {
    let schema_xml = read_xsd("st2067-3a-2013.xsd");
    let bad_uuid = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
        <Id>not-a-uuid</Id>
        <IssueDate>2025-01-01T00:00:00Z</IssueDate>
        <ContentTitle>X</ContentTitle>
        <EditRate>24 1</EditRate>
        <SegmentList><Segment>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
            <SequenceList/>
        </Segment></SegmentList>
    </CompositionPlaylist>"#;
    let issues = validate_against_schema(bad_uuid, &schema_xml, None);
    assert!(
        issues.iter().any(|i| {
            i.rule.0.starts_with("XSD/PatternInvalid") || i.rule.0.starts_with("XSD/TypeInvalid")
        }),
        "bad UUIDType must classify as Pattern/TypeInvalid: {issues:#?}"
    );
}

/// Top-level wiring: `validate_cpl_xml` runs XSD + semantic in order,
/// chains the results. On a clean fixture both layers contribute zero
/// issues (or only known prose-only ones).
#[test]
fn validate_cpl_xml_runs_both_layers_clean_fixture() {
    let primary = specs_dir().join("st2067-3a-2013.xsd");
    let specs = specs_dir();
    let fixture = repo_root()
        .join("test-data/Application2Extended/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml");
    let cpl_xml = fs::read_to_string(&fixture).unwrap();
    let issues = validate_cpl_xml(&cpl_xml, &primary, &specs);
    // XSD layer should contribute 0 (clean fixture); semantic layer
    // may contribute some prose-only findings depending on the
    // catalogue's coverage of this fixture. Either way, no XSD/* codes.
    let xsd_codes: Vec<_> = issues
        .iter()
        .filter(|i| i.rule.0.starts_with("XSD/"))
        .collect();
    assert!(
        xsd_codes.is_empty(),
        "clean fixture should produce no XSD/* issues; got:\n{xsd_codes:#?}"
    );
}

/// Top-level wiring: a CPL that fails both XSD (bad xs:dateTime) AND
/// semantics (whatever the catalogue catches on top) should produce a
/// concatenated list — XSD findings first, semantic after.
#[test]
fn validate_cpl_xml_chains_xsd_then_semantic() {
    let primary = specs_dir().join("st2067-3a-2013.xsd");
    let specs = specs_dir();
    let bad_xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
        <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
        <IssueDate>not-a-date</IssueDate>
        <ContentTitle>X</ContentTitle>
        <EditRate>24 1</EditRate>
        <SegmentList><Segment>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
            <SequenceList/>
        </Segment></SegmentList>
    </CompositionPlaylist>"#;
    let issues = validate_cpl_xml(bad_xml, &primary, &specs);
    assert!(
        issues
            .iter()
            .any(|i| i.rule.0.starts_with("XSD/TypeInvalid")),
        "should include XSD/TypeInvalid for bad date: {issues:#?}"
    );
    // Ordering: first XSD/*, then anything else (parse error or semantic)
    let first_non_xsd = issues.iter().position(|i| !i.rule.0.starts_with("XSD/"));
    let last_xsd = issues.iter().rposition(|i| i.rule.0.starts_with("XSD/"));
    if let (Some(fns), Some(lx)) = (first_non_xsd, last_xsd) {
        assert!(lx < fns, "XSD issues should precede non-XSD issues");
    }
}

/// Unified-path verification: parse a raw CPL with a deliberate XSD
/// violation, then call the regular `validate_cpl(&parsed)` semantic
/// entry point. The XSD pre-pass in validate_core_structure should
/// fire and emit schema findings, proving callers don't need to use the
/// raw-XML entry point separately.
#[test]
fn parse_then_validate_runs_xsd_prepass_via_source_xml() {
    let bad_xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
        <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
        <IssueDate>not-a-date</IssueDate>
        <ContentTitle>X</ContentTitle>
        <EditRate>24 1</EditRate>
        <SegmentList><Segment>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
            <SequenceList/>
        </Segment></SegmentList>
    </CompositionPlaylist>"#;
    let cpl = parse_cpl(bad_xml).expect("should parse");
    assert!(
        cpl.source_xml.is_some(),
        "parse_cpl must populate source_xml"
    );

    let issues = validate_cpl(&cpl);
    let xsd_issues: Vec<_> = issues
        .iter()
        .filter(|i| i.source == imferno_core::diagnostics::IssueSource::XsdLayer)
        .collect();
    assert!(
        xsd_issues
            .iter()
            .any(|i| i.rule.0 == "ST2067-3/CompositionPlaylistTypeValueInvalid"),
        "bad xs:dateTime should fire the CPL's schema rule: {issues:#?}"
    );
}

/// The message body should carry uppsala's line/column for any
/// diagnostic that has them — needed so operators can locate the
/// violation without re-running validation.
#[test]
fn diagnostic_messages_include_position_when_available() {
    let schema_xml = read_xsd("st2067-3a-2013.xsd");
    let bad_date = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
        <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
        <IssueDate>not-a-date</IssueDate>
        <ContentTitle>X</ContentTitle>
        <EditRate>24 1</EditRate>
        <SegmentList><Segment>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
            <SequenceList/>
        </Segment></SegmentList>
    </CompositionPlaylist>"#;
    let issues = validate_against_schema(bad_date, &schema_xml, None);
    let type_invalid = issues
        .iter()
        .find(|i| i.rule.0.starts_with("XSD/TypeInvalid"))
        .expect("expected an XSD/TypeInvalid issue");
    assert!(
        type_invalid.full_text().contains("line") && type_invalid.full_text().contains("column"),
        "message should include line+column: {}",
        type_invalid.message
    );
}

/// Pins which `xs:dateTime` lexical forms the runtime-XSD path accepts
/// for CPL `IssueDate`. Guards date handling across dependency changes
/// (the chrono -> jiff swap left this path untouched: it is uppsala's).
#[test]
fn issue_date_xs_datetime_forms_are_pinned() {
    let schema_xml = read_xsd("st2067-3a-2013.xsd");
    let cpl = |date: &str| {
        format!(
            r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
        <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
        <IssueDate>{date}</IssueDate>
        <ContentTitle>X</ContentTitle>
        <EditRate>24 1</EditRate>
        <SegmentList><Segment>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
            <SequenceList/>
        </Segment></SegmentList>
    </CompositionPlaylist>"#
        )
    };
    // (lexical form, accepted?)
    let cases: &[(&str, bool)] = &[
        ("2025-01-01T00:00:00Z", true),
        ("2025-01-01T00:00:00", true),
        ("2025-01-01T00:00:00+00:00", true),
        ("2025-01-01T00:00:00-05:30", true),
        ("2025-01-01T00:00:00+14:00", true),
        ("2025-01-01T00:00:00-14:00", true),
        ("2025-01-01T00:00:00.5Z", true),
        ("2025-01-01T00:00:00.123456789Z", true),
        ("2025-01-01T00:00:00.1234567891234Z", true),
        ("2024-02-29T00:00:00Z", true),
        ("2025-01-01T24:00:00Z", true),
        ("-0001-01-01T00:00:00Z", true),
        ("12025-01-01T00:00:00Z", true),
        ("2016-12-31T23:59:60Z", false),
        ("2025-02-29T00:00:00Z", false),
        ("2025-13-01T00:00:00Z", false),
        ("2025-00-01T00:00:00Z", false),
        ("2025-01-32T00:00:00Z", false),
        ("2025-01-01T25:00:00Z", false),
        ("2025-01-01T24:00:01Z", false),
        ("2025-01-01T00:60:00Z", false),
        ("2025-01-01T00:00:00+15:00", false),
        ("2025-01-01T00:00:00+0000", false),
        ("2025-01-01T00:00:00z", false),
        ("2025-01-01T00:00:00.Z", false),
        ("2025-01-01 00:00:00Z", false),
        ("2025-01-01", false),
        ("0000-01-01T00:00:00Z", false),
        ("25-01-01T00:00:00Z", false),
        ("2025-1-01T00:00:00Z", false),
        ("not-a-date", false),
        ("", false),
    ];
    let mut mismatches = Vec::new();
    for (date, want_ok) in cases {
        let issues = validate_against_schema(&cpl(date), &schema_xml, None);
        let ok = !issues
            .iter()
            .any(|i| i.rule.0.starts_with("XSD/TypeInvalid"));
        if ok != *want_ok {
            mismatches.push(format!("{date:?}: accepted={ok}, pinned={want_ok}"));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

// ── xmldsig (review K12 / A7-1) ─────────────────────────────────────────────
//
// Every CPL/PKL/SCM/OPL schema declares `Signer` as `ds:KeyInfoType` and
// references `ds:Signature` from the W3C XML Signature namespace. Those
// components must resolve: a signed document that is schema-valid must not
// get "Type not found" / "Element reference not found" errors, and the
// signature content itself is checked against the xmldsig schema.

const DS_SIGNER: &str = r#"<Signer><ds:X509Data xmlns:ds="http://www.w3.org/2000/09/xmldsig#"><ds:X509IssuerSerial><ds:X509IssuerName>CN=x</ds:X509IssuerName><ds:X509SerialNumber>1</ds:X509SerialNumber></ds:X509IssuerSerial></ds:X509Data></Signer>"#;
const DS_SIGNATURE: &str = r#"<ds:Signature xmlns:ds="http://www.w3.org/2000/09/xmldsig#"><ds:SignedInfo><ds:CanonicalizationMethod Algorithm="http://www.w3.org/TR/2001/REC-xml-c14n-20010315#WithComments"/><ds:SignatureMethod Algorithm="http://www.w3.org/2001/04/xmldsig-more#rsa-sha256"/><ds:Reference URI=""><ds:Transforms><ds:Transform Algorithm="http://www.w3.org/2000/09/xmldsig#enveloped-signature"/></ds:Transforms><ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"/><ds:DigestValue>AAAA</ds:DigestValue></ds:Reference></ds:SignedInfo><ds:SignatureValue>AAAA</ds:SignatureValue></ds:Signature>"#;

fn ht_cpl_signed(signer: &str, signature: &str) -> String {
    let xml = fs::read_to_string(
        repo_root().join("test-data/HT/IMP/CPL_67be5fc8-87f1-4172-8d52-819ca14c7a20.xml"),
    )
    .unwrap();
    xml.replace(
        "</CompositionPlaylist>",
        &format!("  {signer}\n  {signature}\n</CompositionPlaylist>"),
    )
}

fn xsd_issues_of(xml: &str) -> Vec<imferno_core::diagnostics::ValidationIssue> {
    let cpl = parse_cpl(xml).expect("signed CPL parses");
    imferno_core::xsd::validate_parsed_cpl(&cpl)
}

#[test]
fn unsigned_ht_cpl_is_xsd_clean() {
    let issues = xsd_issues_of(&ht_cpl_signed("", ""));
    assert!(issues.is_empty(), "{issues:#?}");
}

#[test]
fn signed_cpl_resolves_xmldsig_components() {
    let issues = xsd_issues_of(&ht_cpl_signed(DS_SIGNER, DS_SIGNATURE));
    assert!(
        issues.is_empty(),
        "a schema-valid Signer + ds:Signature must not produce XSD findings: {issues:#?}"
    );
}

#[test]
fn signature_content_is_checked_against_the_xmldsig_schema() {
    // ds:SignatureValue is required by ds:SignatureType.
    let bad = DS_SIGNATURE.replace("<ds:SignatureValue>AAAA</ds:SignatureValue>", "");
    let xml = ht_cpl_signed(DS_SIGNER, &bad);
    let issues = xsd_issues_of(&xml);
    assert!(
        issues.iter().any(|i| i.code.ends_with("/ElementMissing")),
        "missing ds:SignatureValue must be an XSD error: {issues:#?}"
    );
    // The finding points at the CPL line that holds the signature.
    let line = xml
        .lines()
        .position(|l| l.contains("<ds:Signature "))
        .unwrap()
        + 1;
    assert!(
        issues
            .iter()
            .any(|i| i.full_text().contains(&format!("line {line}"))),
        "expected the position of the signature (line {line}): {issues:#?}"
    );
}

#[test]
fn signer_content_is_checked_as_key_info_type() {
    let bad = DS_SIGNER.replace(
        "<ds:X509Data",
        "<ds:Bogus xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\"/><ds:X509Data",
    );
    let issues = xsd_issues_of(&ht_cpl_signed(&bad, DS_SIGNATURE));
    assert!(
        issues
            .iter()
            .any(|i| i.code.ends_with("/UnexpectedElement") && i.full_text().contains("Bogus")),
        "ds:Bogus is not allowed in ds:KeyInfoType: {issues:#?}"
    );
}

/// Position of `needle` in `xml` as uppsala reports it: 1-based line and
/// 1-based byte column.
fn position_of(xml: &str, needle: &str) -> (usize, usize) {
    let at = xml.find(needle).expect("needle in document");
    let line = xml[..at].matches('\n').count() + 1;
    let column = at - xml[..at].rfind('\n').map_or(0, |nl| nl + 1) + 1;
    (line, column)
}

/// An island's start tag gains namespace declarations (and `Signer` is
/// renamed for validation); a finding further along that same line must
/// still carry the column of the original document.
#[test]
fn island_findings_on_the_first_line_keep_their_original_column() {
    let bad = DS_SIGNER.replace(
        "<ds:X509Data",
        "<ds:Bogus xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\"/><ds:X509Data",
    );
    let xml = ht_cpl_signed(&bad, DS_SIGNATURE);
    let (line, column) = position_of(&xml, "<ds:Bogus");
    let issues = xsd_issues_of(&xml);
    assert!(
        issues.iter().any(|i| i.full_text().contains("Bogus")
            && i.full_text()
                .contains(&format!("(at line {line}, column {column})"))),
        "expected line {line}, column {column}: {issues:#?}"
    );
}

/// A Core Constraints island has its namespace declaration rebound to the
/// CPL namespace (a value of another length); a finding after it on the
/// same line keeps its original column.
#[test]
fn sequence_island_findings_after_a_rebound_namespace_keep_their_column() {
    let xml = ht_cpl().replacen(
        "<cc:MainImageSequence xmlns:cc=\"http://www.smpte-ra.org/ns/2067-2/2020\">",
        "<cc:MainImageSequence xmlns:cc=\"http://www.smpte-ra.org/ns/2067-2/2020\"><Bogus/>",
        1,
    );
    assert_ne!(xml, ht_cpl());
    let (line, column) = position_of(&xml, "<Bogus/>");
    let issues = xsd_issues_of(&xml);
    assert!(
        issues.iter().any(|i| i.full_text().contains("Bogus")
            && i.full_text()
                .contains(&format!("(at line {line}, column {column})"))),
        "expected line {line}, column {column}: {issues:#?}"
    );
}

/// The same finding on a later line of a multi-line island.
#[test]
fn island_findings_on_later_lines_keep_their_original_position() {
    let bad = DS_SIGNER.replace(
        "<ds:X509Data",
        "\n      <ds:Bogus xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\"/><ds:X509Data",
    );
    let xml = ht_cpl_signed(&bad, DS_SIGNATURE);
    let (line, column) = position_of(&xml, "<ds:Bogus");
    let issues = xsd_issues_of(&xml);
    assert!(
        issues.iter().any(|i| i.full_text().contains("Bogus")
            && i.full_text()
                .contains(&format!("(at line {line}, column {column})"))),
        "expected line {line}, column {column}: {issues:#?}"
    );
}

#[test]
fn only_ds_signature_may_fill_the_signature_slot() {
    let wrong = r#"<ds:KeyInfo xmlns:ds="http://www.w3.org/2000/09/xmldsig#"><ds:KeyName>k</ds:KeyName></ds:KeyInfo>"#;
    let issues = xsd_issues_of(&ht_cpl_signed(DS_SIGNER, wrong));
    assert!(
        issues
            .iter()
            .any(|i| i.code.ends_with("/UnexpectedElement") && i.full_text().contains("KeyInfo")),
        "the CPL schema references ds:Signature only: {issues:#?}"
    );
}

// ── Core Constraints sequences (review H11 / A7-8) and App #2E (M4) ─────────
//
// Virtual-track sequences (`cc:MainImageSequence`, ...) are global elements
// of the ST 2067-2 schema of the edition named by their namespace, typed
// `cpl:SequenceType`; they sit in the CPL's lax `##other` SequenceList slot.
// A lax slot validates an element whose declaration is known, so with the
// ST 2067-2 schema at hand their content is schema-checked. Same for the
// App #2E `MaxCLL` / `MaxFALL` elements (ST 2067-21, `xs:unsignedShort`).

fn ht_cpl() -> String {
    ht_cpl_signed("", "")
}

#[test]
fn unknown_element_inside_a_core_constraints_sequence_is_reported() {
    let xml = ht_cpl().replacen(
        "<SourceEncoding>",
        "<Bogus/>\n              <SourceEncoding>",
        1,
    );
    let issues = xsd_issues_of(&xml);
    let line = xml.lines().position(|l| l.contains("<Bogus/>")).unwrap() + 1;
    assert!(
        issues.iter().any(
            |i| i.code == "ST2067-3:2016:5.1/TrackFileResourceTypeUnexpectedElement"
                && i.full_text().contains("Bogus")
                && i.full_text().contains(&format!("line {line}"))
        ),
        "{issues:#?}"
    );
}

/// The HT CPL's sequences are in the `ns/2067-2/2020` namespace; the same
/// sequence in the `schemas/2067-2/2016` namespace is checked against the
/// 2016 schema. Both catch an element the schema does not allow.
#[test]
fn core_constraints_sequences_of_both_2016_cpl_namespaces_are_checked() {
    const NS_2020: &str = "http://www.smpte-ra.org/ns/2067-2/2020";
    const NS_2016: &str = "http://www.smpte-ra.org/schemas/2067-2/2016";
    let xml = ht_cpl();
    assert!(xml.contains(&format!("<cc:MainImageSequence xmlns:cc=\"{NS_2020}\">")));
    for ns in [NS_2020, NS_2016] {
        let doc = xml.replace(
            &format!("xmlns:cc=\"{NS_2020}\""),
            &format!("xmlns:cc=\"{ns}\""),
        );
        assert!(
            xsd_issues_of(&doc).is_empty(),
            "{ns}: {:#?}",
            xsd_issues_of(&doc)
        );
        let bad = doc.replacen("<TrackId>", "<Bogus/><TrackId>", 1);
        let issues = xsd_issues_of(&bad);
        assert!(
            issues.iter().any(
                |i| i.code == "ST2067-3:2016:5.1/SequenceTypeUnexpectedElement"
                    && i.full_text().contains("Bogus")
            ),
            "{ns}: {issues:#?}"
        );
    }
}

/// An `xsi:type` from a namespace imferno has no schema for, inside a
/// Core Constraints sequence, is not validated (Info), as it is in the
/// primary pass, not an error.
#[test]
fn unknown_namespace_xsi_type_inside_a_sequence_is_not_validated() {
    let xml = ht_cpl().replacen(
        "<Resource xsi:type=\"TrackFileResourceType\">",
        "<Resource xmlns:foo=\"urn:example:unvendored\" xsi:type=\"foo:FooResourceType\">",
        1,
    );
    assert_ne!(xml, ht_cpl());
    let issues = xsd_issues_of(&xml);
    assert!(
        issues.iter().all(|i| i.code == "XSD:NoSchema/NotValidated"),
        "{issues:#?}"
    );
    assert!(
        issues.iter().any(|i| i
            .full_text()
            .contains("{urn:example:unvendored}FooResourceType")),
        "{issues:#?}"
    );
}

/// ST 2067-2 (2013, 2016, 2020): `StereoImageTrackFileResourceType` carries
/// its SourceEncoding and TrackFileId inside `LeftEye` / `RightEye` (each a
/// `cpl:TrackFileResourceType`), not on the resource itself.
fn ht_cpl_with_stereo_image(left_source_encoding: bool) -> String {
    let eye = |name: &str, encoding: bool| {
        let encoding = if encoding {
            "<SourceEncoding>urn:uuid:8f05bbd7-6528-493d-a521-061a866bb35f</SourceEncoding>\n                "
        } else {
            ""
        };
        format!(
            "<{name}>\n                <Id>urn:uuid:{}</Id>\n                <IntrinsicDuration>80</IntrinsicDuration>\n                {encoding}<TrackFileId>urn:uuid:6ed567b7-c030-46d6-9c1c-0f09bab4b962</TrackFileId>\n              </{name}>",
            if name == "LeftEye" {
                "1d8b7c56-1111-4a5e-9f00-000000000001"
            } else {
                "1d8b7c56-1111-4a5e-9f00-000000000002"
            }
        )
    };
    let xml = ht_cpl();
    let start = xml
        .find("<Resource xsi:type=\"TrackFileResourceType\">")
        .unwrap();
    let end = start + xml[start..].find("</Resource>").unwrap() + "</Resource>".len();
    let stereo = format!(
        "<Resource xsi:type=\"cc:StereoImageTrackFileResourceType\">\n              <Id>urn:uuid:4532a6e6-1e34-48fa-8f9a-aa12d48a2b2a</Id>\n              <EditRate>60000 1001</EditRate>\n              <IntrinsicDuration>80</IntrinsicDuration>\n              <EntryPoint>0</EntryPoint>\n              <SourceDuration>80</SourceDuration>\n              {}\n              {}\n            </Resource>",
        eye("LeftEye", left_source_encoding),
        eye("RightEye", true)
    );
    format!("{}{stereo}{}", &xml[..start], &xml[end..])
}

#[test]
fn stereo_image_resource_is_not_missing_source_encoding_or_track_file_id() {
    let xml = ht_cpl_with_stereo_image(true);
    assert!(xsd_issues_of(&xml).is_empty(), "{:#?}", xsd_issues_of(&xml));
    let issues = validate_cpl(&parse_cpl(&xml).unwrap());
    let wrong: Vec<_> = issues
        .iter()
        .filter(|i| i.code.ends_with("/SourceEncodingMissing") || i.code.ends_with("/TrackFileId"))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn stereo_eye_without_source_encoding_is_reported() {
    let xml = ht_cpl_with_stereo_image(false);
    let issues = validate_cpl(&parse_cpl(&xml).unwrap());
    let found: Vec<_> = issues
        .iter()
        .filter(|i| i.code == "ST2067-3:2020:6.12/SourceEncodingMissing")
        .collect();
    assert_eq!(found.len(), 1, "{issues:#?}");
    assert!(found[0].full_text().contains("LeftEye"), "{found:#?}");
}

#[test]
fn resource_element_order_inside_a_sequence_is_checked() {
    let xml = ht_cpl().replacen(
        "<EntryPoint>0</EntryPoint>\n              <SourceDuration>80</SourceDuration>",
        "<SourceDuration>80</SourceDuration>\n              <EntryPoint>0</EntryPoint>",
        1,
    );
    assert_ne!(xml, ht_cpl());
    let issues = xsd_issues_of(&xml);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "ST2067-3:2016:5.1/TrackFileResourceTypeUnexpectedElement"),
        "{issues:#?}"
    );
}

#[test]
fn track_file_resource_without_source_encoding_fails_the_schema() {
    let xml = ht_cpl().replacen(
        "<SourceEncoding>urn:uuid:8f05bbd7-6528-493d-a521-061a866bb35f</SourceEncoding>\n",
        "",
        1,
    );
    assert_ne!(xml, ht_cpl());
    let issues = xsd_issues_of(&xml);
    assert!(
        issues.iter().any(
            |i| i.code == "ST2067-3:2016:5.1/TrackFileResourceTypeElementMissing"
                && i.full_text().contains("SourceEncoding")
        ),
        "{issues:#?}"
    );
}

#[test]
fn core_constraints_sequences_of_2013_cpls_are_checked() {
    let path = repo_root().join(
        "test-data/Application2Extended/CPL_BLACKL_202_1080p_REC709_178_ENG_fe8cf2f4-1bcd-4145-8f72-6775af4038c4.xml",
    );
    let xml = fs::read_to_string(path).unwrap();
    assert!(xsd_issues_of(&xml).is_empty(), "{:#?}", xsd_issues_of(&xml));
    let bad = xml.replacen(
        "<TrackId>urn:uuid:8546a723",
        "<Bogus/><TrackId>urn:uuid:8546a723",
        1,
    );
    assert_ne!(bad, xml);
    let issues = xsd_issues_of(&bad);
    assert!(
        issues.iter().any(
            |i| i.code == "ST2067-3:2013:5.1/SequenceTypeUnexpectedElement"
                && i.full_text().contains("Bogus")
        ),
        "{issues:#?}"
    );
}

#[test]
fn empty_application_identification_fails_the_core_constraints_schema() {
    // ST 2067-2 ApplicationIdentification: list of xs:anyURI, minLength 1.
    let xml = ht_cpl().replace(
        ">http://www.smpte-ra.org/ns/2067-21/2021</ApplicationIdentification>",
        "></ApplicationIdentification>",
    );
    assert_ne!(xml, ht_cpl());
    let issues = xsd_issues_of(&xml);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "ST2067-2:2020:4.1/ApplicationIdentificationValueInvalid"),
        "{issues:#?}"
    );
}

#[test]
fn max_cll_above_unsigned_short_fails_the_app2e_schema() {
    let xml = ht_cpl().replace(">0</n1:MaxCLL>", ">70000</n1:MaxCLL>");
    assert_ne!(xml, ht_cpl());
    let issues = xsd_issues_of(&xml);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "ST2067-21:2016:4.3/MaxCLLValueInvalid"
                && i.full_text().contains("70000")),
        "{issues:#?}"
    );
    let ok = ht_cpl().replace(">0</n1:MaxCLL>", ">65535</n1:MaxCLL>");
    assert!(xsd_issues_of(&ok).is_empty(), "{:#?}", xsd_issues_of(&ok));
}

/// ST 2067-21:2016 §4.3, 2020 §4.4, 2023 §4.4 and 2026 §5.4 prescribe the
/// same MaxCLL / MaxFALL declarations in the 2016 namespace: the schema
/// finding is reported in the App #2E edition the CPL is validated
/// against, with that edition's clause.
#[test]
fn max_cll_schema_finding_follows_the_app2e_edition() {
    use imferno_core::catalogue::st2067_21::App2EEdition;
    let bad = ht_cpl().replace(">0</n1:MaxCLL>", ">70000</n1:MaxCLL>");
    let current = App2EEdition::V2023.application_identification_uri();
    assert!(bad.contains(&format!(">{current}</ApplicationIdentification>")));
    for (edition, code) in [
        (App2EEdition::V2016, "ST2067-21:2016:4.3/MaxCLLValueInvalid"),
        (App2EEdition::V2020, "ST2067-21:2020:4.4/MaxCLLValueInvalid"),
        (App2EEdition::V2023, "ST2067-21:2023:4.4/MaxCLLValueInvalid"),
        (App2EEdition::V2026, "ST2067-21:2026:5.4/MaxCLLValueInvalid"),
    ] {
        let xml = bad.replace(
            &format!(">{current}</ApplicationIdentification>"),
            &format!(
                ">{}</ApplicationIdentification>",
                edition.application_identification_uri()
            ),
        );
        let found: Vec<_> = validate_cpl(&parse_cpl(&xml).unwrap())
            .into_iter()
            .filter(|i| i.rule.0 == "ST2067-21/MaxCLLValueInvalid")
            .collect();
        assert_eq!(found.len(), 1, "{edition:?}: {found:#?}");
        assert_eq!(found[0].code, code, "{edition:?}");
    }
}

/// W3C XML Schema 1.0 2nd ed. Part 2 §3.2.17: "Spaces are, in principle,
/// allowed in the lexical space of anyURI" (the lexical mapping escapes
/// them to %20); XSD 1.1 makes the lexical space any character sequence.
/// ContentVersion/Id is plain xs:anyURI (review H46, A7-2).
#[test]
fn any_uri_with_a_space_is_schema_valid() {
    let xml = ht_cpl();
    let start = xml
        .find("<ContentVersion>")
        .expect("HT CPL has a ContentVersion");
    let id_start = start + xml[start..].find("<Id>").unwrap() + 4;
    let id_end = id_start + xml[id_start..].find("</Id>").unwrap();
    let spaced = format!("{}v1 final{}", &xml[..id_start], &xml[id_end..]);
    let issues = xsd_issues_of(&spaced);
    assert!(issues.is_empty(), "{issues:#?}");
}

/// Leniency is limited to the space: other datatypes stay strict.
#[test]
fn other_datatypes_stay_strict() {
    let xml = ht_cpl().replacen(
        "<IssueDate>2024-09-30T13:25:04</IssueDate>",
        "<IssueDate>2024-09-30 13:25:04</IssueDate>",
        1,
    );
    assert_ne!(xml, ht_cpl());
    let issues = xsd_issues_of(&xml);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "ST2067-3:2016:5.1/CompositionPlaylistTypeValueInvalid"),
        "{issues:#?}"
    );
}

/// XSD findings carry the resolved ST 2067-3 edition and the clause that
/// makes the CPL conform to its schema (§5.1), not a borrowed 2016 label
/// (review L7, A7-10).
#[test]
fn xsd_findings_carry_the_resolved_cpl_edition_and_clause() {
    let xml = ht_cpl().replacen(
        "<IssueDate>2024-09-30T13:25:04</IssueDate>",
        "<IssueDate>2024-09-30 13:25:04</IssueDate>",
        1,
    );
    let cpl = parse_cpl(&xml).unwrap();
    let issues = validate_cpl(&cpl);
    // The HT CPL (2067-3/2016 namespace, App #2E 2021 ApplicationIdentification
    // in the ns/2067-2/2020 namespace) resolves to ST 2067-3:2020.
    let cpl_edition = "2020";
    let xsd = issues
        .iter()
        .find(|i| i.source == imferno_core::diagnostics::IssueSource::XsdLayer)
        .expect("bad IssueDate is an XSD finding");
    assert_eq!(xsd.edition, cpl_edition, "{xsd:#?}");
    assert_eq!(xsd.clause, "5.1");
    assert_eq!(
        xsd.code,
        format!("ST2067-3:{cpl_edition}:5.1/CompositionPlaylistTypeValueInvalid")
    );
}
