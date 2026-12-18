//! Every schema error the test documents give is a named rule.
//!
//! A schema error of a vendored schema is reported as a rule of the
//! standard that owns the schema, one per type and kind of error
//! (`ST2067-3/CompositionPlaylistTypeElementMissing`). The generic `XSD/*`
//! rules are left for what cannot be mapped (see
//! [`corpus_tests::generic_schema_findings`]). This runs every XML document
//! of `test-data/` through the schema check of its kind; the packages the
//! builder writes are checked in `built_packages.rs`.

use std::path::{Path, PathBuf};

use corpus_tests::{corpus_dir, generic_schema_findings};
use imferno_core::assetmap::{AssetMapNamespace, PklNamespace};
use imferno_core::diagnostics::IssueSource;
use imferno_core::xsd;
use imferno_core::ValidationIssue;

fn xml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            xml_files(&p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("xml")) {
            out.push(p);
        }
    }
}

/// The local name and namespace of the root element, read without a
/// parser.
fn root_of(xml: &str) -> Option<(String, String)> {
    let mut rest = xml;
    loop {
        let at = rest.find('<')?;
        rest = &rest[at + 1..];
        if !rest.starts_with('?') && !rest.starts_with('!') {
            break;
        }
    }
    let tag = &rest[..rest.find('>')?];
    let name = tag.split(|c: char| c.is_whitespace() || c == '/').next()?;
    let (prefix, local) = name.split_once(':').unwrap_or(("", name));
    let attr = if prefix.is_empty() {
        "xmlns=\"".to_string()
    } else {
        format!("xmlns:{prefix}=\"")
    };
    let ns = tag
        .split_once(&attr)
        .and_then(|(_, r)| r.split_once('"'))
        .map(|(ns, _)| ns.to_string())
        .unwrap_or_default();
    Some((local.to_string(), ns))
}

/// The schema findings of one document, by its kind.
fn schema_findings(xml: &str) -> Vec<ValidationIssue> {
    let Some((root, ns)) = root_of(xml) else {
        return Vec::new();
    };
    match root.as_str() {
        "CompositionPlaylist" => match imferno_core::cpl::parse_cpl(xml) {
            Ok(cpl) => xsd::validate_parsed_cpl(&cpl),
            Err(_) => Vec::new(),
        },
        "PackingList" => xsd::validate_pkl_xml(xml, &PklNamespace::from_uri(&ns)),
        "AssetMap" => xsd::validate_assetmap_xml(xml, &AssetMapNamespace::from_uri(&ns)),
        "VolumeIndex" => xsd::validate_volindex_xml(xml),
        "OutputProfileList" => xsd::validate_opl_xml(xml),
        "SidecarCompositionMap" => xsd::validate_scm_xml(xml),
        _ => Vec::new(),
    }
}

#[test]
fn every_schema_error_of_the_test_documents_is_a_named_rule() {
    let mut files = Vec::new();
    xml_files(&corpus_dir(), &mut files);
    files.sort();
    assert!(
        !files.is_empty(),
        "no test documents in {}",
        corpus_dir().display()
    );
    let mut named = 0;
    let mut generic = Vec::new();
    for path in &files {
        let Ok(xml) = std::fs::read_to_string(path) else {
            continue;
        };
        let findings = schema_findings(&xml);
        named += findings
            .iter()
            .filter(|i| i.source == IssueSource::XsdLayer && !i.rule.0.starts_with("XSD/"))
            .count();
        for i in generic_schema_findings(&findings) {
            generic.push(format!(
                "{}: {} {}",
                path.display(),
                i.code,
                i.detail.as_deref().unwrap_or("")
            ));
        }
    }
    assert!(generic.is_empty(), "{}", generic.join("\n"));
    println!("{named} named schema findings in {} documents", files.len());
}
