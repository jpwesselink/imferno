//! Package loading tests: Asset Map, Packing Lists and Sidecar Composition
//! Maps, on minimal synthetic packages written to a temporary directory.

use super::*;
use base64::Engine;
use sha1::Digest;

const AM_NS: &str = "http://www.smpte-ra.org/schemas/429-9/2007/AM";
const PKL_NS_2016: &str = "http://www.smpte-ra.org/schemas/2067-2/2016/PKL";
const SHA256: &str = "http://www.w3.org/2001/04/xmlenc#sha256";

fn sha1_b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(sha1::Sha1::digest(bytes))
}

fn sha256_b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(bytes))
}

/// One Asset Map `<Asset>`.
struct AmAsset {
    id: String,
    path: String,
    packing_list: bool,
}

fn am(id: &str, path: &str) -> AmAsset {
    AmAsset {
        id: id.to_string(),
        path: path.to_string(),
        packing_list: false,
    }
}

fn am_pkl(id: &str, path: &str) -> AmAsset {
    AmAsset {
        packing_list: true,
        ..am(id, path)
    }
}

fn assetmap_xml(assets: &[AmAsset]) -> String {
    let assets: String = assets
        .iter()
        .map(|a| {
            format!(
                "<Asset><Id>urn:uuid:{}</Id>{}<ChunkList><Chunk><Path>{}</Path>\
                 </Chunk></ChunkList></Asset>",
                a.id,
                if a.packing_list {
                    "<PackingList>true</PackingList>"
                } else {
                    ""
                },
                a.path
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<AssetMap xmlns="{AM_NS}">
<Id>urn:uuid:0a0a0a0a-0000-4000-8000-000000000001</Id>
<Creator>test</Creator>
<VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<AssetList>{assets}</AssetList>
</AssetMap>"#
    )
}

/// One Packing List `<Asset>`: Id, contents, Type and optional HashAlgorithm URI.
struct PklEntry<'a> {
    id: &'a str,
    bytes: &'a [u8],
    mime: &'a str,
    sha256: bool,
}

fn pkl_xml(ns: &str, id: &str, entries: &[PklEntry]) -> String {
    let assets: String = entries
        .iter()
        .map(|e| {
            let (hash, alg) = if e.sha256 {
                (
                    sha256_b64(e.bytes),
                    format!(r#"<HashAlgorithm Algorithm="{SHA256}"/>"#),
                )
            } else {
                (sha1_b64(e.bytes), String::new())
            };
            format!(
                "<Asset><Id>urn:uuid:{}</Id><Hash>{hash}</Hash><Size>{}</Size>\
                 <Type>{}</Type>{alg}</Asset>",
                e.id,
                e.bytes.len(),
                e.mime
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<PackingList xmlns="{ns}">
<Id>urn:uuid:{id}</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>test</Issuer>
<Creator>test</Creator>
<AssetList>{assets}</AssetList>
</PackingList>"#
    )
}

/// A temporary package directory with a VOLINDEX.
fn package_dir() -> tempfile::TempDir {
    let dir = tempfile::TempDir::new().unwrap();
    write(
        &dir,
        "VOLINDEX.xml",
        &format!(
            r#"<?xml version="1.0"?><VolumeIndex xmlns="{AM_NS}"><Index>1</Index></VolumeIndex>"#
        ),
    );
    dir
}

fn write(dir: &tempfile::TempDir, rel: &str, contents: impl AsRef<[u8]>) {
    let path = dir.path().join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

fn validate_dir(dir: &tempfile::TempDir) -> ValidationReport {
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    package.validate(&ValidationOptions::default())
}

fn all(report: &ValidationReport) -> Vec<&ValidationIssue> {
    report
        .critical
        .iter()
        .chain(&report.errors)
        .chain(&report.warnings)
        .chain(&report.info)
        .collect()
}

fn codes(report: &ValidationReport) -> Vec<String> {
    all(report).iter().map(|i| i.code.clone()).collect()
}

const PKL1: &str = "11111111-1111-4111-8111-111111111111";
const PKL2: &str = "44444444-4444-4444-8444-444444444444";
const A_BIN: &str = "22222222-2222-4222-8222-222222222222";

/// K8 (review A3-3). ST 2067-2:2016 Annex K / 2020 Annex J: "the
/// algorithm used to compute the value of the Hash element shall be
/// specified by the HashAlgorithm element". Two Packing Lists may hash the
/// same asset with different algorithms; both digests are correct, so the
/// package passes. Only digests of the same algorithm can be compared.
#[test]
fn multi_pkl_different_hash_algorithms_are_not_a_mismatch() {
    let dir = package_dir();
    let bytes = b"sidecar asset bytes";
    write(&dir, "a.bin", bytes);
    let entry = |sha256| PklEntry {
        id: A_BIN,
        bytes,
        mime: "application/octet-stream",
        sha256,
    };
    write(
        &dir,
        "PKL1.xml",
        pkl_xml(PKL_NS_2016, PKL1, &[entry(false)]),
    );
    write(&dir, "PKL2.xml", pkl_xml(PKL_NS_2016, PKL2, &[entry(true)]));
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[
            am_pkl(PKL1, "PKL1.xml"),
            am_pkl(PKL2, "PKL2.xml"),
            am(A_BIN, "a.bin"),
        ]),
    );
    let report = validate_dir(&dir);
    assert!(
        !codes(&report)
            .iter()
            .any(|c| c.ends_with("/ChecksumMismatch")),
        "{:#?}",
        all(&report)
    );
}

/// The same algorithm with different digests is still a mismatch.
#[test]
fn multi_pkl_same_algorithm_different_digest_is_a_mismatch() {
    let dir = package_dir();
    let bytes = b"sidecar asset bytes";
    write(&dir, "a.bin", bytes);
    write(
        &dir,
        "PKL1.xml",
        pkl_xml(
            PKL_NS_2016,
            PKL1,
            &[PklEntry {
                id: A_BIN,
                bytes,
                mime: "application/octet-stream",
                sha256: false,
            }],
        ),
    );
    write(
        &dir,
        "PKL2.xml",
        pkl_xml(
            PKL_NS_2016,
            PKL2,
            &[PklEntry {
                id: A_BIN,
                bytes: b"other bytes, same length",
                mime: "application/octet-stream",
                sha256: false,
            }],
        )
        .replace("<Size>24</Size>", "<Size>19</Size>"),
    );
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[
            am_pkl(PKL1, "PKL1.xml"),
            am_pkl(PKL2, "PKL2.xml"),
            am(A_BIN, "a.bin"),
        ]),
    );
    let report = validate_dir(&dir);
    assert!(
        report
            .errors
            .iter()
            .any(|i| i.code.ends_with("/ChecksumMismatch") && i.message.contains("different")),
        "{:#?}",
        all(&report)
    );
}
