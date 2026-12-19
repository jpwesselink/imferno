//! Package-level XSD checks: every document a package loads is held against
//! its schema, not only the CPLs (review H9: A3-9, A7-4, A7-6, A7-7).
//!
//!     cargo test -p imferno-core --test xsd_package

use std::collections::HashMap;
use std::path::PathBuf;

use imferno_core::diagnostics::{IssueSource, ValidationIssue};
use imferno_core::package::{read_dir, Imferno};

#[path = "../src/test_timing.rs"]
mod test_timing;

fn test_data(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-data")
        .join(rel)
}

fn files_of(rel: &str) -> HashMap<String, String> {
    read_dir(test_data(rel)).expect("read test package")
}

/// Replace the content of the file whose basename starts with `prefix`.
fn edit(files: &mut HashMap<String, String>, prefix: &str, f: impl Fn(&str) -> String) {
    let key = files
        .keys()
        .find(|k| {
            std::path::Path::new(k.as_str())
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(prefix))
        })
        .cloned()
        .unwrap_or_else(|| panic!("no file {prefix}*"));
    let new = f(&files[&key]);
    files.insert(key, new);
}

fn issues(files: HashMap<String, String>) -> Vec<ValidationIssue> {
    let pkg = Imferno::parse(files).expect("package parses");
    let r = pkg.validate_package_structure();
    r.critical
        .into_iter()
        .chain(r.errors)
        .chain(r.warnings)
        .chain(r.info)
        .collect()
}

fn xsd(issues: &[ValidationIssue]) -> Vec<&ValidationIssue> {
    issues
        .iter()
        .filter(|i| i.source == IssueSource::XsdLayer)
        .collect()
}

#[test]
fn clean_ht_package_has_no_xsd_findings() {
    let all = issues(files_of("HT/IMP"));
    assert!(xsd(&all).is_empty(), "{:#?}", xsd(&all));
}

#[test]
fn pkl_schema_violations_are_reported() {
    let mut files = files_of("HT/IMP");
    edit(&mut files, "PKL_", |x| {
        x.replace("  <Issuer>Blackmagic Design</Issuer>\n", "")
            .replace("<AssetList>", "<Bogus/>\n  <AssetList>")
    });
    // The HT package is an ST 2067-2:2020 package (Annex J).
    let all = issues(files);
    let found = xsd(&all);
    assert!(
        found.iter().any(
            |i| i.code == "ST2067-2:2020:J/PackingListTypeElementMissing"
                && i.full_text().contains("Issuer")
        ),
        "missing Issuer: {found:#?}"
    );
    assert!(
        found.iter().any(
            |i| i.code == "ST2067-2:2020:J/PackingListTypeUnexpectedElement"
                && i.full_text().contains("Bogus")
        ),
        "unknown <Bogus/>: {found:#?}"
    );
}

/// The issues of `files` validated as a package of ST 2067-2 edition `core`.
fn issues_as(
    files: HashMap<String, String>,
    core: imferno_core::validation::CoreSpecTarget,
) -> Vec<ValidationIssue> {
    let pkg = Imferno::parse(files).expect("package parses");
    let r = pkg.validate(&imferno_core::package::ValidationOptions {
        core_spec: Some(core),
        skip_disk_checks: true,
        ..Default::default()
    });
    r.critical
        .into_iter()
        .chain(r.errors)
        .chain(r.warnings)
        .chain(r.info)
        .collect()
}

/// ST 2067-2:2016 Annex K and 2020 Annex J prescribe the same Packing List
/// schema (same namespace): a schema error of the Packing List is reported
/// in the package's edition, with that edition's annex.
#[test]
fn pkl_schema_findings_follow_the_package_edition() {
    use imferno_core::validation::CoreSpecTarget;
    let mut files = files_of("HT/IMP");
    edit(&mut files, "PKL_", |x| {
        x.replace("  <Issuer>Blackmagic Design</Issuer>\n", "")
    });
    for (core, code) in [
        (
            CoreSpecTarget::St2067_2_2016,
            "ST2067-2:2016:K/PackingListTypeElementMissing",
        ),
        (
            CoreSpecTarget::St2067_2_2020,
            "ST2067-2:2020:J/PackingListTypeElementMissing",
        ),
    ] {
        let all = issues_as(files.clone(), core);
        let found: Vec<_> = xsd(&all)
            .into_iter()
            .filter(|i| i.rule.0 == "ST2067-2/PackingListTypeElementMissing")
            .collect();
        assert_eq!(found.len(), 1, "{core:?}: {found:#?}");
        assert_eq!(found[0].code, code, "{core:?}");
        assert!(found[0].full_text().contains("Issuer"));
    }
}

#[test]
fn signed_pkl_is_schema_clean() {
    let mut files = files_of("HT/IMP");
    edit(&mut files, "PKL_", |x| {
        x.replace(
            "</PackingList>",
            r#"  <Signer><ds:X509Data xmlns:ds="http://www.w3.org/2000/09/xmldsig#"><ds:X509IssuerSerial><ds:X509IssuerName>CN=x</ds:X509IssuerName><ds:X509SerialNumber>1</ds:X509SerialNumber></ds:X509IssuerSerial></ds:X509Data></Signer>
</PackingList>"#,
        )
    });
    let all = issues(files);
    assert!(xsd(&all).is_empty(), "{:#?}", xsd(&all));
}

#[test]
fn scm_schema_violations_are_reported() {
    let clean = issues(files_of("SCM/SidecarIMP"));
    assert!(
        !xsd(&clean)
            .iter()
            .any(|i| i.code.starts_with("ST2067-9:2018:6.2/")),
        "{:#?}",
        xsd(&clean)
    );

    let mut files = files_of("SCM/SidecarIMP");
    edit(&mut files, "SCM_", |x| {
        x.replace("<AssociatedCPLList>", "<Bogus/>\n      <AssociatedCPLList>")
    });
    let all = issues(files);
    let found = xsd(&all);
    assert!(
        found.iter().any(
            |i| i.code == "ST2067-9:2018:6.2/SidecarAssetTypeUnexpectedElement"
                && i.full_text().contains("Bogus")
        ),
        "{found:#?}"
    );
}

/// Working-group resolution #39 (R21): an empty MacroList is an XSD error.
#[test]
fn opl_with_empty_macro_list_is_an_xsd_error() {
    let opl_id = "8cf83c32-4949-4f00-b081-01e12b18932f";
    let opl = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<OutputProfileList xmlns="http://www.smpte-ra.org/schemas/2067-100/2014">
  <Id>urn:uuid:{opl_id}</Id>
  <IssueDate>2016-06-14T19:22:37Z</IssueDate>
  <Issuer>imferno</Issuer>
  <Creator>imferno</Creator>
  <CompositionPlaylistId>urn:uuid:67be5fc8-87f1-4172-8d52-819ca14c7a20</CompositionPlaylistId>
  <AliasList/>
  <MacroList/>
</OutputProfileList>
"#
    );
    let mut files = files_of("HT/IMP");
    let dir = test_data("HT/IMP");
    files.insert(
        dir.join(format!("OPL_{opl_id}.xml"))
            .to_string_lossy()
            .into_owned(),
        opl,
    );
    edit(&mut files, "ASSETMAP", |x| {
        x.replace(
            "  </AssetList>",
            &format!(
                "    <Asset>\n      <Id>urn:uuid:{opl_id}</Id>\n      <ChunkList><Chunk><Path>OPL_{opl_id}.xml</Path></Chunk></ChunkList>\n    </Asset>\n  </AssetList>"
            ),
        )
    });
    edit(&mut files, "PKL_", |x| {
        x.replace(
            "  </AssetList>",
            &format!(
                "    <Asset>\n      <Id>urn:uuid:{opl_id}</Id>\n      <Hash>AAAA</Hash>\n      <Size>1</Size>\n      <Type>text/xml</Type>\n      <HashAlgorithm Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\"/>\n    </Asset>\n  </AssetList>"
            ),
        )
    });
    let all = issues(files);
    let found = xsd(&all);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].code == "ST2067-100:2014:4.2/MacroListElementMissing"
            && found[0].full_text().contains("Macro"),
        "{found:#?}"
    );
}

/// The macros of the OPL (ST 2067-101:2014, ST 2067-102:2014, ST
/// 2067-103) are validated against their schemas: the package's OPL is
/// schema-clean.
#[test]
fn opl_macros_are_validated_against_their_schemas() {
    let all = issues(files_of("MERIDIAN_161006"));
    let found = xsd(&all);
    assert!(found.is_empty(), "{found:#?}");
}

/// A fault in a macro is a rule of the macro's standard and edition.
#[test]
fn a_broken_opl_macro_is_a_rule_of_its_standard() {
    let mut files = files_of("MERIDIAN_161006");
    edit(&mut files, "OPL_", |s| {
        s.replacen("<Height>1080</Height>", "<Height>tall</Height>", 1)
    });
    let all = issues(files);
    let found = xsd(&all);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(
        found[0].code,
        "ST2067-101:2014:10.1/ImageScaleOutputImageSequenceValueInvalid"
    );
}

/// A macro of a namespace no schema imferno has (here an edition of ST
/// 2067-101 it does not know) is reported as not validated (Info), never as
/// an "xsi:type not found" error.
#[test]
fn opl_macros_of_unknown_namespaces_are_not_validated_not_failed() {
    let mut files = files_of("MERIDIAN_161006");
    edit(&mut files, "OPL_", |s| {
        s.replace("2067-101/2014/", "2067-101/2099/")
    });
    let all = issues(files);
    let found = xsd(&all);
    assert!(
        found.iter().all(|i| i.code == "XSD:NoSchema/NotValidated"),
        "{found:#?}"
    );
    assert!(
        found.iter().any(|i| i
            .full_text()
            .contains("2067-101/2099/scale-macro}ImageScaleMacroType")),
        "{found:#?}"
    );
}

/// An xsi:type naming a type the OPL namespace does not define is invalid.
#[test]
fn xsi_type_unknown_in_a_vendored_namespace_stays_an_error() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<OutputProfileList xmlns="http://www.smpte-ra.org/schemas/2067-100/2014" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <Id>urn:uuid:8cf83c32-4949-4f00-b081-01e12b18932f</Id>
  <IssueDate>2016-06-14T19:22:37Z</IssueDate>
  <CompositionPlaylistId>urn:uuid:67be5fc8-87f1-4172-8d52-819ca14c7a20</CompositionPlaylistId>
  <AliasList/>
  <MacroList><Macro xsi:type="NoSuchMacroType"><Name>x</Name></Macro></MacroList>
</OutputProfileList>"#;
    let found = imferno_core::xsd::validate_opl_xml(xml);
    assert!(
        found.iter().any(|i| i.code.starts_with("XSD:OPL-2014:4.2/")
            && i.full_text().contains("NoSuchMacroType")),
        "{found:#?}"
    );
}

/// ST 429-9:2014 §11: the schema normatively defines the structure of the
/// Asset Map (review H10, A7-5).
#[test]
fn asset_map_schema_violations_are_reported() {
    let mut files = files_of("HT/IMP");
    edit(&mut files, "ASSETMAP", |x| {
        x.replace(
            "  <Creator>Blackmagic Design DaVinci Resolve 19.0.0b.0050</Creator>\n",
            "",
        )
        .replace(
            "<IssueDate>2024-09-30T13:25:04</IssueDate>",
            "<IssueDate>2024-09-30T13:25:04</IssueDate>\n  <Bogus/>",
        )
    });
    let all = issues(files);
    let found = xsd(&all);
    assert!(
        found
            .iter()
            .any(|i| i.code == "ST429-9:2014:11/AssetMapTypeElementMissing"
                && i.full_text().contains("Creator")),
        "missing Creator: {found:#?}"
    );
    assert!(
        found.iter().any(
            |i| i.code == "ST429-9:2014:11/AssetMapTypeUnexpectedElement"
                && i.full_text().contains("Bogus")
        ),
        "{found:#?}"
    );
    assert!(
        found.iter().all(|i| i
            .location
            .file
            .as_deref()
            .is_some_and(|f| f.ends_with("ASSETMAP.xml"))),
        "{found:#?}"
    );
}

/// The same schema defines the Volume Index.
#[test]
fn volume_index_schema_violations_are_reported() {
    let mut files = files_of("SCM/SidecarIMP");
    edit(&mut files, "VOLINDEX", |x| {
        x.replace("<Index>1</Index>", "<Index>0</Index>")
    });
    let all = issues(files);
    let found = xsd(&all);
    assert!(
        found
            .iter()
            .any(|i| i.code == "ST429-9:2014:11/VolumeIndexTypeValueInvalid"
                && i.full_text().contains("'0'")),
        "Index is xs:positiveInteger: {found:#?}"
    );
}

/// ST 2067-2:2016 Annex K, 2020 Annex J: `HashAlgorithm` is required in
/// every PKL Asset (the HT package is a 2020 package).
#[test]
fn pkl_asset_without_hash_algorithm_is_element_missing() {
    let mut files = files_of("HT/IMP");
    edit(&mut files, "PKL_", |x| {
        x.lines()
            .filter(|l| !l.contains("<HashAlgorithm"))
            .collect::<Vec<_>>()
            .join("\n")
    });
    let all = issues(files);
    let found = xsd(&all);
    assert!(
        found
            .iter()
            .any(|i| i.code == "ST2067-2:2020:J/AssetTypeElementMissing"
                && i.full_text().contains("HashAlgorithm")),
        "{found:#?}"
    );
}

/// A Volume Index outside the ST 429-9 namespace is not run against the
/// 429-9 schema: it gets the same `NotValidated` Info as such an Asset Map.
#[test]
fn volume_index_of_another_namespace_is_not_validated_not_failed() {
    let mut files = files_of("SCM/SidecarIMP");
    edit(&mut files, "VOLINDEX", |x| {
        x.replace(
            "http://www.smpte-ra.org/schemas/429-9/2007/AM",
            "http://www.smpte-ra.org/ns/2067-9/2020",
        )
    });
    let all = issues(files);
    let found: Vec<_> = xsd(&all)
        .into_iter()
        .filter(|i| {
            i.location
                .file
                .as_deref()
                .is_some_and(|f| f.ends_with("VOLINDEX.xml"))
        })
        .collect();
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].code, "XSD:NoSchema/NotValidated", "{found:#?}");
}

/// A `ds:Signature` where the SCM schema expects its own `Signature`
/// element is reported once, by the primary pass; the island pass must not
/// add a finding that names an empty list of allowed xmldsig elements.
#[test]
fn misplaced_ds_signature_in_an_scm_is_reported_once() {
    let mut files = files_of("SCM/SidecarIMP");
    edit(&mut files, "SCM_", |x| {
        x.replace(
            "</SidecarCompositionMap>",
            "  <ds:Signature xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\"/>\n</SidecarCompositionMap>",
        )
    });
    let all = issues(files);
    let found: Vec<_> = xsd(&all)
        .into_iter()
        .filter(|i| i.code.starts_with("ST2067-9:2018:6.2/"))
        .collect();
    assert!(
        found.iter().all(|i| !i.full_text().contains("allows only")),
        "{found:#?}"
    );
    assert_eq!(found.len(), 1, "{found:#?}");
}

/// Islands are validated without re-padding the document for each one: a
/// PKL's validation time grows linearly with its `HashAlgorithm` islands,
/// and positions still point into the original document.
#[test]
fn large_pkl_validates_in_linear_time_with_correct_positions() {
    test_timing::assert_linear("validate_pkl_xml", 1_000, pkl_with_assets, |(xml, line)| {
        let found = imferno_core::xsd::validate_pkl_xml(
            xml,
            &imferno_core::assetmap::PklNamespace::Smpte2067_2_2016Pkl,
        );
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(
            found[0]
                .full_text()
                .contains(&format!("(at line {line}, column 7)")),
            "expected line {line}, column 7: {found:#?}"
        );
    });
}

/// A PKL with `assets` assets, the last one lacking the required Algorithm
/// attribute, and the line of that asset's `HashAlgorithm`.
fn pkl_with_assets(assets: usize) -> (String, usize) {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<PackingList xmlns=\"http://www.smpte-ra.org/schemas/2067-2/2016/PKL\">\n  <Id>urn:uuid:52f61ec0-1517-49b7-a8e2-941c0200c69a</Id>\n  <IssueDate>2024-09-30T13:25:04</IssueDate>\n  <Issuer>imferno</Issuer>\n  <Creator>imferno</Creator>\n  <AssetList>\n",
    );
    for n in 0..assets {
        let algorithm = if n == assets - 1 {
            ""
        } else {
            " Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\""
        };
        xml.push_str(&format!(
            "    <Asset>\n      <Id>urn:uuid:00000000-0000-4000-8000-{n:012}</Id>\n      <Hash>AAAA</Hash>\n      <Size>1</Size>\n      <Type>application/mxf</Type>\n      <HashAlgorithm{algorithm}/>\n    </Asset>\n"
        ));
    }
    xml.push_str("  </AssetList>\n</PackingList>\n");
    let line = xml
        .lines()
        .position(|l| l.trim() == "<HashAlgorithm/>")
        .unwrap()
        + 1;

    (xml, line)
}
