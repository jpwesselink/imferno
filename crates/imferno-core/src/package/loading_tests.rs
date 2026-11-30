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

/// Copy every file of a test-data package into a fresh temporary directory.
fn copy_package(name: &str) -> tempfile::TempDir {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-data")
        .join(name);
    let dir = tempfile::TempDir::new().unwrap();
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, dir.path().join(path.file_name().unwrap())).unwrap();
        }
    }
    dir
}

/// Replace `from` with `to` in a package file; `from` must occur.
fn edit(dir: &tempfile::TempDir, rel: &str, from: &str, to: &str) {
    let path = dir.path().join(rel);
    let xml = std::fs::read_to_string(&path).unwrap();
    assert!(xml.contains(from), "{rel} does not contain {from:?}");
    std::fs::write(&path, xml.replacen(from, to, 1)).unwrap();
}

const SCM_IMP: &str = "SCM/SidecarIMP";
const SCM_PKL: &str = "PKL_a0000000-0000-4000-8000-000000000002.xml";
const SIDECAR_NOTES_AM: &str = "<Asset>
      <Id>urn:uuid:a0000000-0000-4000-8000-000000000005</Id>
      <ChunkList>
        <Chunk>
          <Path>sidecar_notes.txt</Path>
          <VolumeIndex>1</VolumeIndex>
        </Chunk>
      </ChunkList>
    </Asset>";
const SIDECAR_NOTES_PKL: &str = "<Asset>
      <Id>urn:uuid:a0000000-0000-4000-8000-000000000005</Id>
      <Hash>3iCsTWc72/GfzYcPTSwZNKPjXPw=</Hash>
      <Size>58</Size>
      <Type>text/plain</Type>
      <OriginalFileName>sidecar_notes.txt</OriginalFileName>
    </Asset>";

fn sidecar_not_found(report: &ValidationReport) -> Vec<&ValidationIssue> {
    all(report)
        .into_iter()
        .filter(|i| i.is(&st2067_9::SidecarAssetNotFound))
        .collect()
}

/// The SCM fixture as delivered passes.
#[test]
fn scm_fixture_sidecar_asset_in_pkl() {
    let dir = copy_package(SCM_IMP);
    let report = validate_dir(&dir);
    assert!(sidecar_not_found(&report).is_empty(), "{:#?}", all(&report));
}

/// K9 (review A3-4), case (a). ST 2067-9:2018 §7.3.1: the SidecarAsset Id
/// "shall be the Id used by the Packing List to reference the Asset". The
/// asset is in the Packing List, so §7.3.1 and §8 hold; that the Asset Map
/// does not list it is the ST 2067-2 §8.3 Should (UnresolvedUuid), not an
/// SCM error.
#[test]
fn scm_sidecar_asset_in_pkl_but_not_in_assetmap_is_not_sidecar_error() {
    let dir = copy_package(SCM_IMP);
    edit(&dir, "ASSETMAP.xml", SIDECAR_NOTES_AM, "");
    let report = validate_dir(&dir);
    assert!(sidecar_not_found(&report).is_empty(), "{:#?}", all(&report));
    assert!(
        report
            .warnings
            .iter()
            .any(|i| i.is(&st2067_2::UnresolvedUuid)),
        "{:#?}",
        all(&report)
    );
}

/// K9 (review A3-4), case (b). ST 2067-9:2018 §8: "Each such Sidecar
/// Composition Map instance shall only reference Sidecar Assets contained
/// in the same IMP." The asset is in the Asset Map but not in the Packing
/// List of the IMP that carries the SCM, so it is not in that IMP.
#[test]
fn scm_sidecar_asset_in_assetmap_but_not_in_pkl_is_an_error() {
    let dir = copy_package(SCM_IMP);
    edit(&dir, SCM_PKL, SIDECAR_NOTES_PKL, "");
    let report = validate_dir(&dir);
    let found = sidecar_not_found(&report);
    assert_eq!(found.len(), 1, "{:#?}", all(&report));
    assert_eq!(found[0].severity, Severity::Error);
}

/// The SCM fixture plus a CPL with Id `cpl_id` whose first image Resource
/// references the sidecar asset as its track file.
fn scm_fixture_with_cpl_using_sidecar(cpl_id: &str) -> ValidationReport {
    let dir = copy_package(SCM_IMP);
    let mut package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    let meridian = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-data/MERIDIAN_Netflix_Photon_161006")
        .join("CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml");
    let mut cpl = crate::cpl::parse_cpl(&std::fs::read_to_string(meridian).unwrap()).unwrap();
    let id = ImfUuid::parse(cpl_id).unwrap();
    cpl.id = id;
    cpl.segment_list.segments[0]
        .sequence_list
        .main_image_sequences[0]
        .resource_list
        .resources[0]
        .track_file_id =
        Some(ImfUuid::parse("urn:uuid:a0000000-0000-4000-8000-000000000005").unwrap());
    package.composition_playlists.insert(id, cpl);
    package.validate_package_structure_with_cpl_validator(|_| Vec::new(), true)
}

fn referenced_by_virtual_track(report: &ValidationReport) -> Vec<&ValidationIssue> {
    all(report)
        .into_iter()
        .filter(|i| i.is(&st2067_9::SidecarAssetReferencedByVirtualTrack))
        .collect()
}

/// M17 (review A3-13). ST 2067-9:2018 §5: "no Virtual Track of the
/// associated Compositions shall reference the Asset". A Composition the
/// Sidecar Asset is not associated with is not constrained.
#[test]
fn sidecar_asset_used_by_unassociated_cpl_is_not_a_section_5_error() {
    let report =
        scm_fixture_with_cpl_using_sidecar("urn:uuid:a0000000-0000-4000-8000-0000000000ff");
    assert!(
        referenced_by_virtual_track(&report).is_empty(),
        "{:#?}",
        all(&report)
    );
}

/// The associated Composition referencing the Sidecar Asset breaks §5.
#[test]
fn sidecar_asset_used_by_associated_cpl_is_a_section_5_error() {
    let report =
        scm_fixture_with_cpl_using_sidecar("urn:uuid:a0000000-0000-4000-8000-000000000003");
    assert_eq!(
        referenced_by_virtual_track(&report).len(),
        1,
        "{:#?}",
        all(&report)
    );
}
