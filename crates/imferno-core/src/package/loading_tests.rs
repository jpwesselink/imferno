//! Package loading tests: Asset Map, Packing Lists and Sidecar Composition
//! Maps, on minimal synthetic packages written to a temporary directory.

use super::*;
use base64::Engine;
use sha1::Digest;

const AM_NS: &str = "http://www.smpte-ra.org/schemas/429-9/2007/AM";
const PKL_NS_2016: &str = "http://www.smpte-ra.org/schemas/2067-2/2016/PKL";
const SHA1: &str = "http://www.w3.org/2000/09/xmldsig#sha1";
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
            } else if ns == PKL_NS_2016 {
                // The 2016 PKL schema (Annex K) requires HashAlgorithm.
                (
                    sha1_b64(e.bytes),
                    format!(r#"<HashAlgorithm Algorithm="{SHA1}"/>"#),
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
        format!(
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
/// Not a Table 19 asset: a Type 5 Id (ST 2067-2:2016/2020 §7.3.1).
const A_BIN: &str = "22222222-2222-5222-8222-222222222222";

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
        !codes(&report).iter().any(|c| {
            c.ends_with("/ChecksumMismatch") || c.ends_with("/PackingListsDisagreeOnAsset")
        }),
        "{:#?}",
        all(&report)
    );
}

/// The same algorithm with different digests is still a disagreement: a
/// warning under ST 2067-2:2016/2020, where only uniqueness of the Id within one
/// Packing List is a requirement (§7.3.1).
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
        report.warnings.iter().any(|i| {
            i.code.ends_with(":7.3.1/PackingListsDisagreeOnAsset")
                && i.message.contains("different hashes")
                && i.message.contains("cannot tell which one is wrong")
        }),
        "{:#?}",
        all(&report)
    );
}

/// Copy the files of a test-data package, except its MXF track files, into
/// a fresh temporary directory.
fn copy_package(name: &str) -> tempfile::TempDir {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-data")
        .join(name);
    let dir = tempfile::TempDir::new().unwrap();
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() && path.extension().is_none_or(|e| e != "mxf") {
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
      <HashAlgorithm Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\"/>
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
        .join("../../test-data/MERIDIAN_161006")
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

/// How the Extension Sequence referencing the sidecar asset gets into the
/// associated CPL.
#[derive(Clone, Copy, PartialEq)]
enum SidecarExtension {
    /// Read into the model.
    Readable,
    /// Only recovered best effort from a Sequence of SequenceType imferno
    /// could not read into its model.
    Recovered,
    /// In the CPL XML, a vendor Sequence that is not of SequenceType (no
    /// TrackId), read by `parse_cpl`: references recovered from it.
    ParsedNotSequenceType,
}

/// The SCM fixture plus the associated CPL (…0003) whose image Resource
/// does not reference the sidecar asset, and an Extension Sequence that
/// does (see [`SidecarExtension`]).
fn scm_fixture_with_extension_sequence_using_sidecar(how: SidecarExtension) -> ValidationReport {
    let dir = copy_package(SCM_IMP);
    let mut package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    let meridian = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-data/MERIDIAN_161006")
        .join("CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml");
    let sidecar = ImfUuid::parse("urn:uuid:a0000000-0000-4000-8000-000000000005").unwrap();
    let mut xml = std::fs::read_to_string(meridian).unwrap();
    if how == SidecarExtension::ParsedNotSequenceType {
        let vendor = format!(
            "<SequenceList><x:VendorSequence xmlns:x=\"urn:example:extension\">\
             <Id>urn:uuid:a0000000-0000-4000-8000-0000000000e1</Id><ResourceList>\
             <Resource><Id>urn:uuid:a0000000-0000-4000-8000-0000000000e3</Id>\
             <IntrinsicDuration>24</IntrinsicDuration><TrackFileId>{}</TrackFileId>\
             </Resource></ResourceList></x:VendorSequence>",
            sidecar.to_urn()
        );
        xml = xml.replacen("<SequenceList>", &vendor, 1);
    }
    let mut cpl = crate::cpl::parse_cpl(&xml).unwrap();
    let id = ImfUuid::parse("urn:uuid:a0000000-0000-4000-8000-000000000003").unwrap();
    cpl.id = id;
    let sl = &mut cpl.segment_list.segments[0].sequence_list;
    if how == SidecarExtension::ParsedNotSequenceType {
        assert_eq!(sl.unreadable_extension_sequences.len(), 1);
        let seq = &sl.unreadable_extension_sequences[0];
        assert!(seq.not_sequence_type.is_some());
        assert_eq!(seq.track_file_ids, [sidecar]);
    } else if how == SidecarExtension::Readable {
        let image = &sl.main_image_sequences[0];
        let xml = format!(
            "<ExtensionSequence><Id>urn:uuid:a0000000-0000-4000-8000-0000000000e1</Id>\
             <TrackId>urn:uuid:a0000000-0000-4000-8000-0000000000e2</TrackId><ResourceList>\
             <Resource><Id>urn:uuid:a0000000-0000-4000-8000-0000000000e3</Id>\
             <IntrinsicDuration>{}</IntrinsicDuration><TrackFileId>{}</TrackFileId>\
             </Resource></ResourceList></ExtensionSequence>",
            image.resource_list.resources[0].intrinsic_duration,
            sidecar.to_urn()
        );
        let mut ext: crate::cpl::ExtensionSequence = quick_xml::de::from_str(&xml).unwrap();
        ext.name = "VendorSequence".to_string();
        ext.namespace = Some("urn:example:extension".to_string());
        sl.extension_sequences.push(ext);
    } else if how == SidecarExtension::Recovered {
        sl.unreadable_extension_sequences
            .push(crate::cpl::UnreadableExtensionSequence {
                name: "VendorSequence".to_string(),
                namespace: Some("urn:example:extension".to_string()),
                reason: "IntrinsicDuration beyond u64".to_string(),
                not_sequence_type: None,
                source_encodings: Vec::new(),
                track_file_ids: vec![sidecar],
                unrecovered_references: 0,
                span: 0..0,
            });
    }
    package.composition_playlists.insert(id, cpl);
    package.validate_package_structure_with_cpl_validator(|_| Vec::new(), true)
}

/// A reference recovered from a Sequence imferno could not read into its
/// model is best effort: it may suppress findings, never raise the §5 Error.
/// Also when the Sequence is not of SequenceType at all and the reference
/// was recovered by `parse_cpl` from the CPL XML.
#[test]
fn recovered_extension_sequence_reference_is_not_a_section_5_error() {
    for how in [
        SidecarExtension::Recovered,
        SidecarExtension::ParsedNotSequenceType,
    ] {
        let report = scm_fixture_with_extension_sequence_using_sidecar(how);
        assert!(
            referenced_by_virtual_track(&report).is_empty(),
            "{:#?}",
            all(&report)
        );
    }
}

/// An Extension Sequence read into the model is a Virtual Track like any
/// other: referencing the Sidecar Asset breaks §5.
#[test]
fn readable_extension_sequence_reference_is_a_section_5_error() {
    let report = scm_fixture_with_extension_sequence_using_sidecar(SidecarExtension::Readable);
    assert_eq!(
        referenced_by_virtual_track(&report).len(),
        1,
        "{:#?}",
        all(&report)
    );
}

// ── Synthetic delivery: one PKL and one asset ───────────────────────────────

const A_BYTES: &[u8] = b"sidecar asset bytes";

/// A conforming package: VOLINDEX, ASSETMAP, a PKL with namespace `ns` at
/// `pkl_path`, and `a.bin` listed in the PKL.
fn one_pkl_package(ns: &str, pkl_path: &str) -> tempfile::TempDir {
    let dir = package_dir();
    write(&dir, "a.bin", A_BYTES);
    write(
        &dir,
        pkl_path,
        pkl_xml(
            ns,
            PKL1,
            &[PklEntry {
                id: A_BIN,
                bytes: A_BYTES,
                mime: "application/octet-stream",
                sha256: false,
            }],
        ),
    );
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[am_pkl(PKL1, pkl_path), am(A_BIN, "a.bin")]),
    );
    dir
}

fn has(report: &ValidationReport, code_suffix: &str) -> bool {
    all(report).iter().any(|i| i.code.ends_with(code_suffix))
}

#[test]
fn one_pkl_package_is_clean() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    let report = validate_dir(&dir);
    assert!(
        report.errors.is_empty() && report.critical.is_empty(),
        "{:#?}",
        all(&report)
    );
    assert!(report.warnings.is_empty(), "{:#?}", all(&report));
}

/// H14 (review A3-5). ST 429-9:2014 A.1: "A Mapped File Set is the tree
/// rooted at the directory containing an Asset Map file"; A.2 allows paths
/// of up to 10 segments. A Packing List in a subdirectory is loaded, so its
/// assets are checked: here a.bin is corrupt.
#[test]
fn pkl_in_subdirectory_is_loaded() {
    let dir = one_pkl_package(PKL_NS_2016, "pkl/PKL.xml");
    write(&dir, "a.bin", b"corrupted asset bytes");
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    assert_eq!(package.packing_lists.len(), 1);
    let report = package.validate(&ValidationOptions::default());
    assert!(has(&report, "/SizeMismatch"), "{:#?}", all(&report));
}

/// A CPL in a subdirectory is loaded and validated.
#[test]
fn cpl_in_subdirectory_is_loaded() {
    let dir = copy_package(SCM_IMP);
    let cpl = "CPL_a0000000-0000-4000-8000-000000000003.xml";
    std::fs::create_dir(dir.path().join("cpl")).unwrap();
    std::fs::rename(dir.path().join(cpl), dir.path().join("cpl").join(cpl)).unwrap();
    edit(
        &dir,
        "ASSETMAP.xml",
        &format!("<Path>{cpl}</Path>"),
        &format!("<Path>cpl/{cpl}</Path>"),
    );
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    assert_eq!(package.composition_playlists.len(), 1);
}

/// H13 (review A3-6, B3-4). ST 2067-2:2016 §7.2.1: "An Interoperable
/// Master Package (IMP) consists of one IMF Packing List ... and all the
/// assets it references." A Packing List the Asset Map locates but that is
/// not there leaves no IMP; it is reported, not silently skipped.
#[test]
fn missing_pkl_file_is_reported() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    std::fs::remove_file(dir.path().join("PKL.xml")).unwrap();
    let report = validate_dir(&dir);
    let found: Vec<_> = report
        .errors
        .iter()
        .filter(|i| i.is(&st2067_2::FileNotFound))
        .collect();
    assert_eq!(found.len(), 1, "{:#?}", all(&report));
    assert!(
        found[0].full_text().contains("Packing List"),
        "{}",
        found[0].message
    );
}

/// The same for in-memory input: the Packing List is not among the files.
#[test]
fn missing_pkl_document_in_memory_is_reported() {
    let files = HashMap::from([(
        "ASSETMAP.xml".to_string(),
        assetmap_xml(&[am_pkl(PKL1, "PKL.xml"), am(A_BIN, "a.bin")]),
    )]);
    let report = Imferno::parse_and_validate(files, &ValidationOptions::default());
    assert!(
        report.errors.iter().any(|i| i.is(&st2067_2::FileNotFound)),
        "{:#?}",
        all(&report)
    );
}

/// H17 (review A3-12). ST 429-9:2014 §6.3: "If the asset is a Packing
/// List, the element shall be present and the value shall be true,
/// otherwise the element shall be absent or its value shall be false."
#[test]
fn packing_list_flag_on_non_pkl_asset_is_reported() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[am_pkl(PKL1, "PKL.xml"), am_pkl(A_BIN, "a.bin")]),
    );
    let report = validate_dir(&dir);
    let found: Vec<_> = report
        .errors
        .iter()
        .filter(|i| i.is(&st429_9::PackingListFlagNotPkl))
        .collect();
    assert_eq!(found.len(), 1, "{:#?}", all(&report));
    assert!(found[0].full_text().contains(A_BIN));
}

/// H15 (review A3-7). ST 429-9:2014 §11 / ST 429-8:2007 §5 ("A Packing
/// List shall be encoded as an XML document [XML 1.0]") / ST 2067-9:2018
/// §6.1: content after the root element and repeated attributes are not
/// well-formed XML, though the serde parsers accept them.
#[test]
fn assetmap_with_content_after_root_is_malformed() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    let xml = std::fs::read_to_string(dir.path().join("ASSETMAP.xml")).unwrap();
    write(&dir, "ASSETMAP.xml", format!("{xml}<AssetMap><Id>"));
    let report = validate_dir(&dir);
    assert!(
        all(&report)
            .iter()
            .any(|i| i.is(&st429_9::AssetMapMalformedXml)),
        "{:#?}",
        all(&report)
    );
}

#[test]
fn assetmap_with_duplicate_attribute_is_malformed() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(
        &dir,
        "ASSETMAP.xml",
        "<Creator>",
        r#"<Creator a="1" a="2">"#,
    );
    let report = validate_dir(&dir);
    assert!(
        all(&report)
            .iter()
            .any(|i| i.is(&st429_9::AssetMapMalformedXml)),
        "{:#?}",
        all(&report)
    );
}

#[test]
fn pkl_with_content_after_root_is_malformed() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(&dir, "PKL.xml", "</PackingList>", "</PackingList>junk");
    let report = validate_dir(&dir);
    assert!(
        report.errors.iter().any(|i| i.is(&st429_8::MalformedXml)),
        "{:#?}",
        all(&report)
    );
}

#[test]
fn volindex_with_content_after_root_is_malformed() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(&dir, "VOLINDEX.xml", "</VolumeIndex>", "</VolumeIndex><x>");
    let report = validate_dir(&dir);
    assert!(
        all(&report).iter().any(|i| i.is(&st429_9::MalformedXml)),
        "{:#?}",
        all(&report)
    );
}

#[test]
fn scm_with_content_after_root_is_malformed() {
    let dir = copy_package(SCM_IMP);
    edit(
        &dir,
        "SCM_a0000000-0000-4000-8000-000000000004.xml",
        "</SidecarCompositionMap>",
        "</SidecarCompositionMap><junk>",
    );
    let report = validate_dir(&dir);
    assert!(
        all(&report).iter().any(|i| i.is(&st2067_9::MalformedXml)),
        "{:#?}",
        all(&report)
    );
}

/// H16 (review A3-11). ST 429-9:2014 §5.4 "The VolumeCount element shall
/// be 1 (one)", §6.4 "The ChunkList element shall contain one Chunk
/// element", §7.2 VolumeIndex "equal to 1 or absent", §7.3 Offset "equal to
/// 0 or absent", §7.4 Length "absent, or equal to the length in bytes of
/// the asset". ST 2067-2:2016 and 2020 deliver under ST 429-9:2014.
#[test]
fn assetmap_value_constraints_of_429_9_2014() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(
        &dir,
        "ASSETMAP.xml",
        "<VolumeCount>1</VolumeCount>",
        "<VolumeCount>2</VolumeCount>",
    );
    edit(
        &dir,
        "ASSETMAP.xml",
        "<Path>a.bin</Path></Chunk>",
        "<Path>a.bin</Path><VolumeIndex>2</VolumeIndex><Offset>3</Offset><Length>99</Length>\
         </Chunk><Chunk><Path>b.bin</Path></Chunk>",
    );
    let report = validate_dir(&dir);
    for rule in [
        &st429_9::VolumeCountNotOne,
        &st429_9::ChunkCountNotOne,
        &st429_9::ChunkVolumeIndexNotOne,
        &st429_9::ChunkOffsetNotZero,
        // §7.4 applies to each chunk: the Length 99 of chunk 1 is not the
        // asset's size (chunk 2 has no Length).
        &st429_9::ChunkLengthMismatch,
    ] {
        assert_eq!(
            report.errors.iter().filter(|i| i.is(rule)).count(),
            1,
            "{}: {:#?}",
            rule.name,
            all(&report)
        );
    }
    // Its chunk on volume 2, which was not given, is reported once as
    // such, not as a missing file.
    assert!(report.info.iter().any(|i| i.is(&imferno::VolumesNotGiven)));
    assert!(!report.is_fully_validated);
}

/// With several volumes, chunks that do not join are reported once, and
/// the asset is not read (no missing-file or size finding).
#[test]
fn chunks_that_do_not_join_are_not_read() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(
        &dir,
        "ASSETMAP.xml",
        "<VolumeCount>1</VolumeCount>",
        "<VolumeCount>2</VolumeCount>",
    );
    edit(
        &dir,
        "ASSETMAP.xml",
        "<Path>a.bin</Path></Chunk>",
        "<Path>a.bin</Path><Offset>0</Offset><Length>4</Length></Chunk>\
         <Chunk><Path>b.bin</Path><Offset>2</Offset><Length>4</Length></Chunk>",
    );
    let report = validate_dir(&dir);
    assert_eq!(
        report
            .warnings
            .iter()
            .filter(|i| i.is(&imferno::ChunksNotJoined))
            .count(),
        1,
        "{:#?}",
        all(&report)
    );
    assert!(!report.is_fully_validated);
    assert!(!report
        .errors
        .iter()
        .any(|i| i.is(&st2067_2::FileNotFound) || i.is(&st2067_2::SizeMismatch)));
}

/// With several volumes, a chunk on a volume outside the set is reported
/// once.
#[test]
fn chunk_volume_outside_the_set() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(
        &dir,
        "ASSETMAP.xml",
        "<VolumeCount>1</VolumeCount>",
        "<VolumeCount>2</VolumeCount>",
    );
    edit(
        &dir,
        "ASSETMAP.xml",
        "<Path>a.bin</Path></Chunk>",
        "<Path>a.bin</Path><VolumeIndex>3</VolumeIndex></Chunk>",
    );
    let report = validate_dir(&dir);
    assert_eq!(
        report
            .warnings
            .iter()
            .filter(|i| i.is(&imferno::VolumeSetInconsistent))
            .count(),
        1,
        "{:#?}",
        all(&report)
    );
    assert!(!report.is_fully_validated);
}

/// A Length that is not the asset's size, on its one chunk.
#[test]
fn assetmap_chunk_length_of_one_chunk() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(
        &dir,
        "ASSETMAP.xml",
        "<Path>a.bin</Path></Chunk>",
        "<Path>a.bin</Path><Length>99</Length></Chunk>",
    );
    let report = validate_dir(&dir);
    assert_eq!(
        report
            .errors
            .iter()
            .filter(|i| i.is(&st429_9::ChunkLengthMismatch))
            .count(),
        1,
        "{:#?}",
        all(&report)
    );
}

/// Length equal to the asset's size, VolumeIndex 1 and Offset 0 conform.
#[test]
fn assetmap_value_constraints_conforming_values() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(
        &dir,
        "ASSETMAP.xml",
        "<Path>a.bin</Path></Chunk>",
        &format!(
            "<Path>a.bin</Path><VolumeIndex>1</VolumeIndex><Offset>0</Offset>\
             <Length>{}</Length></Chunk>",
            A_BYTES.len()
        ),
    );
    let report = validate_dir(&dir);
    assert!(report.errors.is_empty(), "{:#?}", all(&report));
}

/// H12 (review A3-10). ST 2067-2:2016 Annex K: "The namespace name
/// http://www.smpte-ra.org/schemas/429-8/2007/PKL shall be replaced with
/// http://www.smpte-ra.org/schemas/2067-2/2016/PKL". A package checked as
/// ST 2067-2:2020 with an ST 429-8 Packing List breaks Annex J.
#[test]
fn pkl_namespace_must_fit_the_pinned_edition() {
    let dir = one_pkl_package("http://www.smpte-ra.org/schemas/429-8/2007/PKL", "PKL.xml");
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    let report = package.validate(&ValidationOptions {
        core_spec: Some(crate::validation::CoreSpecTarget::St2067_2_2020),
        ..ValidationOptions::default()
    });
    assert!(
        report
            .errors
            .iter()
            .any(|i| i.is(&st2067_2::PklUnknownNamespace)),
        "{:#?}",
        all(&report)
    );
    // Checked as ST 2067-2:2013 the ST 429-8 namespace is the right one.
    let report = package.validate(&ValidationOptions {
        core_spec: Some(crate::validation::CoreSpecTarget::St2067_2_2013),
        ..ValidationOptions::default()
    });
    assert!(
        !report
            .errors
            .iter()
            .any(|i| i.is(&st2067_2::PklUnknownNamespace)),
        "{:#?}",
        all(&report)
    );
}

/// H19 (review B2-5). ST 2067-3:2016 §5.3: "The MIME type ... of a
/// Composition Playlist instance shall be text/xml." The WrongXmlMimeTypes
/// package lists its CPL as application/xml.
#[test]
fn cpl_listed_with_wrong_media_type_is_reported() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-data/WrongXmlMimeTypes");
    let package = Imferno::parse(read_dir(path).unwrap()).expect("parse");
    let report = package.validate(&ValidationOptions {
        skip_disk_checks: true,
        ..ValidationOptions::default()
    });
    let found: Vec<_> = report
        .errors
        .iter()
        .filter(|i| i.is(&st2067_3::CplMediaType))
        .collect();
    assert_eq!(found.len(), 1, "{:#?}", all(&report));
    assert!(found[0]
        .full_text()
        .contains("cdbc350c-3042-4bb2-849a-43a657455adb"));
}

/// ST 2067-2 §5.1.6: "The media type of a Track File shall be
/// application/mxf". MERIDIAN with its image track file listed as
/// application/octet-stream.
#[test]
fn track_file_listed_with_wrong_media_type_is_reported() {
    let dir = copy_package("MERIDIAN_161006");
    edit(
        &dir,
        "PKL_f5e93462-aed2-44ad-a4ba-2adb65823e7c.xml",
        "<Type>application/mxf</Type>",
        "<Type>application/octet-stream</Type>",
    );
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    let report = package.validate(&ValidationOptions {
        skip_disk_checks: true,
        ..ValidationOptions::default()
    });
    let found: Vec<_> = report
        .errors
        .iter()
        .filter(|i| i.is(&st2067_2::TrackFileMediaType))
        .collect();
    assert_eq!(found.len(), 1, "{:#?}", all(&report));
    assert!(found[0]
        .full_text()
        .contains("61d91654-2650-4abf-abbc-ad2c7f640bf8"));
    // The fixture as delivered has the right media types.
    let dir = copy_package("MERIDIAN_161006");
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    let report = package.validate(&ValidationOptions {
        skip_disk_checks: true,
        ..ValidationOptions::default()
    });
    assert!(!all(&report)
        .iter()
        .any(|i| i.is(&st2067_2::TrackFileMediaType) || i.is(&st2067_3::CplMediaType)));
}

/// M25 (review A7-9). ST 429-9:2014 A.2: "Even if offered by the
/// filesystem, symbolic links should not be used". A symbolic link to a
/// file inside the package is a Should-level finding; the asset is read
/// through it and checked.
#[cfg(unix)]
#[test]
fn symlink_inside_package_is_a_warning_and_still_checked() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    std::fs::create_dir(dir.path().join("media")).unwrap();
    let target = dir.path().join("media").join("a.bin");
    std::fs::rename(dir.path().join("a.bin"), &target).unwrap();
    std::os::unix::fs::symlink(&target, dir.path().join("a.bin")).unwrap();
    let report = validate_dir(&dir);
    assert!(
        report.errors.is_empty() && report.critical.is_empty(),
        "{:#?}",
        all(&report)
    );
    let found: Vec<_> = report
        .warnings
        .iter()
        .filter(|i| i.is(&st429_9::SymbolicLink))
        .collect();
    assert_eq!(found.len(), 1, "{:#?}", all(&report));
    // Corrupt the target: the asset is still checked through the link.
    std::fs::write(&target, b"corrupted asset bytes").unwrap();
    let report = validate_dir(&dir);
    assert!(has(&report, "/SizeMismatch"), "{:#?}", all(&report));
}

/// A symbolic link that leads out of the package is not followed: imferno
/// never reads files outside the package root. It is reported as
/// PathTraversal (only: not also the A.2 SymbolicLink warning), and the asset is not
/// reported as missing from the Asset Map.
#[cfg(unix)]
#[test]
fn symlink_out_of_package_is_not_read() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    let outside = tempfile::TempDir::new().unwrap();
    let target = outside.path().join("a.bin");
    std::fs::write(&target, b"bytes outside the package, other size").unwrap();
    std::fs::remove_file(dir.path().join("a.bin")).unwrap();
    std::os::unix::fs::symlink(&target, dir.path().join("a.bin")).unwrap();
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    assert!(!package
        .asset_paths
        .values()
        .any(|p| p.starts_with(outside.path()) || p.ends_with("a.bin")));
    let report = package.validate(&ValidationOptions::default());
    let traversal: Vec<_> = report
        .errors
        .iter()
        .filter(|i| i.is(&imferno::PathTraversal))
        .collect();
    assert_eq!(traversal.len(), 1, "{:#?}", all(&report));
    assert!(traversal[0].full_text().contains("symbolic link"));
    // Not read: no size or hash finding for the outside file.
    assert!(!has(&report, "/SizeMismatch"), "{:#?}", all(&report));
    assert!(!has(&report, "/ChecksumMismatch"), "{:#?}", all(&report));
    assert!(!has(&report, "/UnresolvedUuid"), "{:#?}", all(&report));
}

/// A symbolic link to a directory outside the package is not followed
/// for a document either.
#[cfg(unix)]
#[test]
fn pkl_behind_symlinked_directory_out_of_package_is_not_read() {
    let dir = one_pkl_package(PKL_NS_2016, "pkl/PKL.xml");
    let outside = tempfile::TempDir::new().unwrap();
    std::fs::rename(dir.path().join("pkl"), outside.path().join("pkl")).unwrap();
    std::os::unix::fs::symlink(outside.path().join("pkl"), dir.path().join("pkl")).unwrap();
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    assert!(package.packing_lists.is_empty());
    assert!(package
        .parse_issues
        .iter()
        .any(|i| i.is(&imferno::PathTraversal)));
}

/// Reading the package directory does not follow a top-level symbolic
/// link out of the package either.
#[cfg(unix)]
#[test]
fn read_dir_skips_xml_symlinked_out_of_package() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    let outside = tempfile::TempDir::new().unwrap();
    std::fs::rename(dir.path().join("PKL.xml"), outside.path().join("PKL.xml")).unwrap();
    std::os::unix::fs::symlink(outside.path().join("PKL.xml"), dir.path().join("PKL.xml")).unwrap();
    let files = read_dir(dir.path()).unwrap();
    assert!(
        !files.keys().any(|k| k.ends_with("PKL.xml")),
        "{:?}",
        files.keys()
    );
}

/// M28 (review B3-7). ST 2067-2:2013 §7.2 (Table 18) constrains the Id of
/// the Packing List Asset element of a CPL; 2013 sets no Asset Map
/// requirement. The ID_MISMATCH fixture (a 2013 IMP) lists the CPL under
/// ...dca85 in both its Packing List and Asset Map, while the CPL says
/// ...dca84: a §7.2 error. Without its Packing List, only the Asset Map
/// carries ...dca85, which §7.2 does not govern.
#[test]
fn cpl_id_mismatch_needs_the_packing_list() {
    let mismatches = |dir: &tempfile::TempDir| {
        let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
        assert_eq!(package.composition_playlists.len(), 1);
        let report = package.validate(&ValidationOptions {
            skip_disk_checks: true,
            ..ValidationOptions::default()
        });
        report
            .errors
            .iter()
            .filter(|i| i.is(&st2067_2::CplIdAssetMapMismatch))
            .count()
    };
    let dir = copy_package("MERIDIAN_161006_ID_MISMATCH");
    assert_eq!(mismatches(&dir), 1);
    std::fs::remove_file(
        dir.path()
            .join("PKL_f5e93462-aed2-44ad-a4ba-2adb65823e7c.xml"),
    )
    .unwrap();
    assert_eq!(mismatches(&dir), 0);
}

/// A1-9. A Core Constraints namespace is not a Packing List namespace in
/// any edition.
#[test]
fn core_constraints_namespace_on_pkl_is_reported() {
    let dir = one_pkl_package("http://www.smpte-ra.org/schemas/2067-2/2016", "PKL.xml");
    let report = validate_dir(&dir);
    assert!(
        report
            .errors
            .iter()
            .any(|i| i.is(&st2067_2::PklUnknownNamespace)),
        "{:#?}",
        all(&report)
    );
}

// ─── Review follow-up: untrusted input never hangs the validator and is
// never read outside the package ──────────────────────────────────────────

/// Run `f` on its own thread and fail if it does not return in time: a
/// FIFO that blocks `open(2)` would otherwise hang the test run.
#[cfg(unix)]
fn promptly<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(std::time::Duration::from_secs(30))
        .expect("did not return: blocked reading a FIFO?")
}

#[cfg(unix)]
fn mkfifo(path: &Path) {
    let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: `c` is a valid NUL-terminated path.
    assert_eq!(
        unsafe { libc::mkfifo(c.as_ptr(), 0o644) },
        0,
        "mkfifo {path:?}"
    );
}

/// A package whose PKL lists `name` as an empty asset, which is a FIFO on
/// disk: the size check passes (a FIFO's length is 0).
#[cfg(unix)]
fn fifo_asset_package(name: &str, mime: &str) -> tempfile::TempDir {
    let dir = package_dir();
    write(
        &dir,
        "PKL.xml",
        pkl_xml(
            PKL_NS_2016,
            PKL1,
            &[PklEntry {
                id: A_BIN,
                bytes: b"",
                mime,
                sha256: false,
            }],
        ),
    );
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[am_pkl(PKL1, "PKL.xml"), am(A_BIN, name)]),
    );
    mkfifo(&dir.path().join(name));
    dir
}

#[cfg(unix)]
fn not_regular(report: &ValidationReport) -> bool {
    all(report)
        .iter()
        .any(|i| i.is(&imferno::IoError) && i.full_text().contains("not a regular file"))
}

/// B1. A FIFO at the Packing List's mapped path (`mkfifo PKL.xml`) passes
/// `metadata` (length 0); reading it blocked forever in open(2). It is
/// reported as unreadable instead.
#[cfg(unix)]
#[test]
fn fifo_packing_list_does_not_block() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    std::fs::remove_file(dir.path().join("PKL.xml")).unwrap();
    mkfifo(&dir.path().join("PKL.xml"));
    let path = dir.path().to_path_buf();
    let report = promptly(move || {
        let package = Imferno::parse(read_dir(&path).unwrap()).expect("parse");
        package.validate(&ValidationOptions::default())
    });
    assert!(not_regular(&report), "{:#?}", all(&report));
}

/// B1. The same for a CPL candidate document in a subdirectory.
#[cfg(unix)]
#[test]
fn fifo_xml_document_does_not_block() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[
            am_pkl(PKL1, "PKL.xml"),
            am(A_BIN, "a.bin"),
            am(PKL2, "cpl/CPL.xml"),
        ]),
    );
    std::fs::create_dir(dir.path().join("cpl")).unwrap();
    mkfifo(&dir.path().join("cpl/CPL.xml"));
    let path = dir.path().to_path_buf();
    promptly(move || Imferno::parse(read_dir(&path).unwrap()).expect("parse"));
}

/// B1. A FIFO track file: the MXF header and essence readers do not open it.
#[cfg(unix)]
#[test]
fn fifo_track_file_does_not_block() {
    let dir = fifo_asset_package("a.mxf", "application/mxf");
    let path = dir.path().to_path_buf();
    let report = promptly(move || {
        let package = Imferno::parse(read_dir(&path).unwrap()).expect("parse");
        package.validate(&ValidationOptions::default())
    });
    assert!(not_regular(&report), "{:#?}", all(&report));
    // The MXF header parser itself refuses a FIFO too.
    let fifo = dir.path().join("a.mxf");
    assert!(promptly(
        move || crate::mxf::parse_mxf_header_info(&fifo).is_err()
    ));
}

/// B1. Hash verification does not open a FIFO.
#[cfg(unix)]
#[test]
fn fifo_asset_is_not_hashed() {
    let dir = fifo_asset_package("a.bin", "application/octet-stream");
    let path = dir.path().to_path_buf();
    let errors = promptly(move || {
        let package = Imferno::parse(read_dir(&path).unwrap()).expect("parse");
        package.validate_file_hashes()
    });
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, FileValidationError::Io { message, .. }
                if message.contains("not a regular file"))),
        "{errors:#?}"
    );
}

/// B1. The parallel hasher's per-file worker does not open a FIFO either.
#[cfg(all(unix, feature = "tokio"))]
#[test]
fn fifo_asset_is_not_hashed_in_parallel() {
    let dir = fifo_asset_package("a.bin", "application/octet-stream");
    let fifo = dir.path().join("a.bin");
    let root = dir.path().canonicalize().unwrap();
    let error = promptly(move || {
        hash_single_file(
            &[JoinPart {
                root,
                path: fifo.clone(),
                len: 0,
            }],
            A_BIN,
            &fifo,
            "",
            crate::assetmap::HashAlgorithm::Sha1,
            &std::sync::atomic::AtomicU64::new(0),
        )
    });
    assert!(
        matches!(&error, Some(FileValidationError::Io { message, .. })
            if message.contains("not a regular file")),
        "{error:?}"
    );
}

/// B2. A path through a symbolic link inside the package resolves to the
/// link's canonical target, so retargeting the link later changes nothing.
#[cfg(unix)]
#[test]
fn symlinked_asset_resolves_to_its_target() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    std::fs::create_dir(dir.path().join("media")).unwrap();
    let target = dir.path().join("media").join("a.bin");
    std::fs::rename(dir.path().join("a.bin"), &target).unwrap();
    std::os::unix::fs::symlink(&target, dir.path().join("a.bin")).unwrap();
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    let id = ImfUuid(uuid::Uuid::parse_str(A_BIN).unwrap());
    assert_eq!(package.asset_paths[&id], target.canonicalize().unwrap());
    // Still reported as going through a link (A.2).
    assert_eq!(package.symlinked_assets.len(), 1);
}

/// B2. Containment is checked again just before a file is read: a
/// directory swapped for a link out of the package after loading is not
/// followed (no size or hash finding about the file outside).
#[cfg(unix)]
#[test]
fn asset_swapped_out_of_package_after_load_is_not_read() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    std::fs::create_dir(dir.path().join("media")).unwrap();
    std::fs::rename(dir.path().join("a.bin"), dir.path().join("media/a.bin")).unwrap();
    edit(
        &dir,
        "ASSETMAP.xml",
        "<Path>a.bin</Path>",
        "<Path>media/a.bin</Path>",
    );
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    assert!(package.validate_file_hashes().is_empty());
    // Swap media/ for a link to a directory outside the package.
    let outside = tempfile::TempDir::new().unwrap();
    std::fs::write(outside.path().join("a.bin"), b"outside bytes, other size").unwrap();
    std::fs::remove_dir_all(dir.path().join("media")).unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("media")).unwrap();
    let errors = package.validate_file_hashes();
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, FileValidationError::Io { message, .. }
                if message.contains("outside the package"))),
        "{errors:#?}"
    );
    assert!(
        !errors.iter().any(|e| matches!(
            e,
            FileValidationError::SizeMismatch { .. } | FileValidationError::HashMismatch { .. }
        )),
        "{errors:#?}"
    );
}

/// N3. A symbolic link that leaves the package is reported once, as
/// PathTraversal, not also as the A.2 SymbolicLink warning.
#[cfg(unix)]
#[test]
fn escaping_symlink_is_reported_once() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    let outside = tempfile::TempDir::new().unwrap();
    std::fs::write(outside.path().join("a.bin"), A_BYTES).unwrap();
    std::fs::remove_file(dir.path().join("a.bin")).unwrap();
    std::os::unix::fs::symlink(outside.path().join("a.bin"), dir.path().join("a.bin")).unwrap();
    let report = validate_dir(&dir);
    assert_eq!(
        all(&report)
            .iter()
            .filter(|i| i.is(&imferno::PathTraversal))
            .count(),
        1,
        "{:#?}",
        all(&report)
    );
    assert!(
        !all(&report).iter().any(|i| i.is(&st429_9::SymbolicLink)),
        "{:#?}",
        all(&report)
    );
}

const PKL3: &str = "55555555-5555-4555-8555-555555555555";

/// N1. Three Packing Lists hash one asset with one algorithm: one gives
/// h1, the other two give h2. The finding count does not depend on the
/// (HashMap) order the Packing Lists are visited in, so it is the same
/// whichever PKL Id carries h1.
#[test]
fn multi_pkl_conflict_count_is_order_independent() {
    let pkls = [PKL1, PKL2, PKL3];
    let other: &[u8] = b"other bytes, same size";
    let mut counts = std::collections::BTreeSet::new();
    for odd_one in 0..3 {
        let dir = package_dir();
        write(&dir, "a.bin", A_BYTES);
        let mut am_assets = vec![am(A_BIN, "a.bin")];
        for (n, id) in pkls.iter().enumerate() {
            let bytes = if n == odd_one { A_BYTES } else { other };
            let name = format!("PKL{n}.xml");
            let xml = pkl_xml(
                PKL_NS_2016,
                id,
                &[PklEntry {
                    id: A_BIN,
                    bytes,
                    mime: "application/octet-stream",
                    sha256: false,
                }],
            )
            .replace(
                &format!("<Size>{}</Size>", bytes.len()),
                &format!("<Size>{}</Size>", A_BYTES.len()),
            );
            write(&dir, &name, xml);
            am_assets.push(am_pkl(id, &name));
        }
        write(&dir, "ASSETMAP.xml", assetmap_xml(&am_assets));
        // Each parse builds its HashMaps with a fresh random seed, so the
        // visiting order varies between parses.
        for _ in 0..12 {
            let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
            let report = package.validate(&ValidationOptions {
                skip_disk_checks: true,
                ..ValidationOptions::default()
            });
            counts.insert(
                report
                    .warnings
                    .iter()
                    .filter(|i| i.code.ends_with("/PackingListsDisagreeOnAsset"))
                    .count(),
            );
        }
    }
    assert_eq!(counts, std::collections::BTreeSet::from([1]));
}

/// N4. When the Packing Lists disagree on an asset's Size (reported as
/// PackingListsDisagreeOnAsset), the Chunk Length is not compared with whichever
/// Size happened to be read last.
#[test]
fn chunk_length_not_checked_when_pkls_disagree_on_size() {
    let dir = package_dir();
    write(&dir, "a.bin", A_BYTES);
    let entry = |sha256| PklEntry {
        id: A_BIN,
        bytes: A_BYTES,
        mime: "application/octet-stream",
        sha256,
    };
    write(
        &dir,
        "PKL1.xml",
        pkl_xml(PKL_NS_2016, PKL1, &[entry(false)]),
    );
    write(
        &dir,
        "PKL2.xml",
        pkl_xml(PKL_NS_2016, PKL2, &[entry(true)])
            .replace(&format!("<Size>{}</Size>", A_BYTES.len()), "<Size>7</Size>"),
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
    edit(
        &dir,
        "ASSETMAP.xml",
        "<Path>a.bin</Path></Chunk>",
        &format!(
            "<Path>a.bin</Path><Length>{}</Length></Chunk>",
            A_BYTES.len()
        ),
    );
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    let report = package.validate(&ValidationOptions {
        skip_disk_checks: true,
        ..ValidationOptions::default()
    });
    assert!(
        all(&report).iter().any(|i| {
            i.code.ends_with("/PackingListsDisagreeOnAsset")
                && i.message.contains("different sizes")
        }),
        "{:#?}",
        all(&report)
    );
    assert!(
        !all(&report)
            .iter()
            .any(|i| i.is(&st429_9::ChunkLengthMismatch)),
        "{:#?}",
        all(&report)
    );
}

const PKL_NS_429_8: &str = "http://www.smpte-ra.org/schemas/429-8/2007/PKL";

fn validate_as(
    dir: &tempfile::TempDir,
    core: crate::validation::CoreSpecTarget,
) -> ValidationReport {
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    package.validate(&ValidationOptions {
        core_spec: Some(core),
        ..ValidationOptions::default()
    })
}

fn st429_9_codes(report: &ValidationReport) -> Vec<String> {
    codes(report)
        .into_iter()
        .filter(|c| c.starts_with("ST429-9"))
        .collect()
}

/// N2. ST 2067-2:2013 references no edition of ST 429-9, so a 2013
/// package gets no ST 429-9:2014 finding for a malformed ASSETMAP or
/// VOLINDEX, or for a Packing List flag on an asset that is not one.
#[test]
fn no_st429_9_2014_findings_for_a_2013_package() {
    use crate::validation::CoreSpecTarget;
    let dir = one_pkl_package(PKL_NS_429_8, "PKL.xml");
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[am_pkl(PKL1, "PKL.xml"), am_pkl(A_BIN, "a.bin")]),
    );
    let xml = std::fs::read_to_string(dir.path().join("ASSETMAP.xml")).unwrap();
    write(&dir, "ASSETMAP.xml", format!("{xml}<AssetMap><Id>"));
    edit(&dir, "VOLINDEX.xml", "</VolumeIndex>", "</VolumeIndex><x>");
    let report = validate_as(&dir, CoreSpecTarget::St2067_2_2013);
    assert!(st429_9_codes(&report).is_empty(), "{:#?}", all(&report));
    // The same package checked as 2016 gets them.
    let report = validate_as(&dir, CoreSpecTarget::St2067_2_2016);
    for rule in [
        &st429_9::AssetMapMalformedXml,
        &st429_9::MalformedXml,
        &st429_9::PackingListFlagNotPkl,
    ] {
        assert!(
            all(&report).iter().any(|i| i.is(rule)),
            "{}: {:#?}",
            rule.name,
            all(&report)
        );
    }
}

/// N2. A 2013 package whose Asset Map locates no Packing List is still
/// reported, under ST 2067-2:2013 §7.1 ("An Interoperable Master Package
/// (IMP) shall consist of one Packing List"), not under ST 429-9:2014 §6.3.
#[test]
fn package_2013_without_packing_list_is_reported_under_2067_2() {
    use crate::validation::CoreSpecTarget::St2067_2_2013;
    let no_pkl = |report: &ValidationReport| {
        all(report)
            .iter()
            .filter(|i| i.is(&st2067_2::NoPackingList))
            .count()
    };
    // No asset flagged as a Packing List.
    let dir = one_pkl_package(PKL_NS_429_8, "PKL.xml");
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[am(PKL1, "PKL.xml"), am(A_BIN, "a.bin")]),
    );
    let report = validate_as(&dir, St2067_2_2013);
    assert!(st429_9_codes(&report).is_empty(), "{:#?}", all(&report));
    assert_eq!(no_pkl(&report), 1, "{:#?}", all(&report));
    // The only flagged asset is not a Packing List.
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[am(PKL1, "PKL.xml"), am_pkl(A_BIN, "a.bin")]),
    );
    let report = validate_as(&dir, St2067_2_2013);
    assert!(st429_9_codes(&report).is_empty(), "{:#?}", all(&report));
    assert_eq!(no_pkl(&report), 1, "{:#?}", all(&report));
    // With its Packing List there is no such finding.
    let dir = one_pkl_package(PKL_NS_429_8, "PKL.xml");
    assert_eq!(no_pkl(&validate_as(&dir, St2067_2_2013)), 0);
}

/// ST 2067-2:2013 references no edition of ST 429-9, so the ST 429-9:2014
/// A.4 file name rule is not applied to a 2013 package (issue #80 applied
/// it to every edition). The misnamed Asset Map is still found
/// (case-insensitively) and read, so the package loads and its Packing List
/// is checked. The same package checked as 2016 still gets the finding.
#[test]
fn asset_map_file_name_is_not_checked_for_a_2013_package() {
    use crate::validation::CoreSpecTarget;
    let dir = one_pkl_package(PKL_NS_429_8, "PKL.xml");
    std::fs::rename(
        dir.path().join("ASSETMAP.xml"),
        dir.path().join("assetmap.xml"),
    )
    .unwrap();
    let report = validate_as(&dir, CoreSpecTarget::St2067_2_2013);
    assert!(st429_9_codes(&report).is_empty(), "{:#?}", all(&report));
    assert!(
        !all(&report).iter().any(|i| i.is(&st2067_2::NoPackingList)),
        "the misnamed Asset Map was not read: {:#?}",
        all(&report)
    );
    let report = validate_as(&dir, CoreSpecTarget::St2067_2_2016);
    assert!(
        all(&report)
            .iter()
            .any(|i| i.is(&st429_9::AssetMapFileName)),
        "{:#?}",
        all(&report)
    );
}

/// The findings about asset `A_BIN` other than an unreadable-file IoError
/// and the version of its Id (from the Packing List, not the file).
#[cfg(unix)]
fn asset_findings_other_than_io(report: &ValidationReport) -> Vec<String> {
    all(report)
        .iter()
        .filter(|i| i.context.get("asset_uuid").map(String::as_str) == Some(A_BIN))
        .filter(|i| !i.is(&imferno::IoError) && !i.is(&st2067_2::UuidNotVersion4))
        .map(|i| format!("{}: {}", i.code, i.message))
        .collect()
}

/// A package whose only asset is `media/a.mxf` (application/mxf) holding
/// `bytes`.
#[cfg(unix)]
fn mxf_package(bytes: &[u8]) -> tempfile::TempDir {
    let dir = package_dir();
    write(&dir, "media/a.mxf", bytes);
    write(
        &dir,
        "PKL.xml",
        pkl_xml(
            PKL_NS_2016,
            PKL1,
            &[PklEntry {
                id: A_BIN,
                bytes,
                mime: "application/mxf",
                sha256: false,
            }],
        ),
    );
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[am_pkl(PKL1, "PKL.xml"), am(A_BIN, "media/a.mxf")]),
    );
    dir
}

/// A header partition pack (ST 377-1 §7.1) with no essence container: the
/// header parser reads it and reports NoEssenceContainers.
#[cfg(unix)]
fn partition_pack_without_essence_containers() -> Vec<u8> {
    let mut bytes = vec![
        0x06, 0x0E, 0x2B, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0D, 0x01, 0x02, 0x01, 0x01, 0x04, 0x04,
        0x00, 0x58,
    ];
    let mut body = vec![0u8; 88];
    body[1] = 1; // MajorVersion 1
    body[3] = 3; // MinorVersion 3
    body[87] = 16; // essence container batch: count 0, item length 16
    bytes.extend(body);
    bytes
}

/// Security re-review 1. The MXF track file is opened once, with the
/// containment check, and that handle is what the essence, RegXML and
/// header parsers read. A directory swapped for a link out of the package
/// between that open and the parsing does not change what is parsed:
/// before, each parser re-opened the file by path and read the file
/// outside the package.
#[cfg(unix)]
#[test]
fn mxf_swapped_after_the_containment_check_is_not_read() {
    let dir = mxf_package(b"not an MXF file, but mapped as one");
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    let outside = tempfile::TempDir::new().unwrap();
    std::fs::write(
        outside.path().join("a.mxf"),
        partition_pack_without_essence_containers(),
    )
    .unwrap();
    let media = dir.path().join("media");
    let target = outside.path().to_path_buf();
    AFTER_MXF_OPEN.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move || {
            std::fs::remove_dir_all(&media).unwrap();
            std::os::unix::fs::symlink(&target, &media).unwrap();
        }))
    });
    let report = package.validate(&ValidationOptions::default());
    assert!(
        AFTER_MXF_OPEN.with(|hook| hook.borrow().is_none()),
        "the hook did not run"
    );
    assert!(
        !all(&report)
            .iter()
            .any(|i| i.is(&st377_1::NoEssenceContainers)
                || i.is(&crate::catalogue::st2067_5::EssenceContainerLabelNotSingle)),
        "the MXF outside the package was parsed: {:#?}",
        all(&report)
    );
    // What was parsed is the file inside the package, through the handle.
    assert!(
        all(&report).iter().any(|i| i.is(&st377_1::NotMxf)),
        "{:#?}",
        all(&report)
    );
}

/// An MXF whose header partition pack lists no essence container is
/// reported once: as ST 2067-5 §5.2.2 (one label) when the essence checks
/// read the partition pack, else as ST 377-1 §7.1 NoEssenceContainers (this
/// truncated pack).
#[cfg(unix)]
#[test]
fn mxf_without_essence_containers_is_reported() {
    let dir = mxf_package(&partition_pack_without_essence_containers());
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    let report = package.validate(&ValidationOptions::default());
    let issues = all(&report);
    let found: Vec<_> = issues
        .iter()
        .filter(|i| {
            i.is(&st377_1::NoEssenceContainers)
                || i.is(&crate::catalogue::st2067_5::EssenceContainerLabelNotSingle)
        })
        .collect();
    assert_eq!(found.len(), 1, "{issues:#?}");
}

/// The same swap made after loading and before validation: the MXF is not
/// opened at all, and the escape is reported.
#[cfg(unix)]
#[test]
fn mxf_swapped_out_of_package_after_load_is_not_parsed() {
    let dir = mxf_package(b"not an MXF file, but mapped as one");
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    // Before the swap the MXF parsers read the file (it is not an MXF).
    let report = package.validate(&ValidationOptions::default());
    assert!(
        !asset_findings_other_than_io(&report).is_empty(),
        "{:#?}",
        all(&report)
    );
    // Swap media/ for a link to a directory outside the package.
    let outside = tempfile::TempDir::new().unwrap();
    std::fs::write(outside.path().join("a.mxf"), b"outside, also not an MXF").unwrap();
    std::fs::remove_dir_all(dir.path().join("media")).unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("media")).unwrap();
    let report = package.validate(&ValidationOptions::default());
    assert!(
        asset_findings_other_than_io(&report).is_empty(),
        "the MXF outside the package was parsed: {:#?}",
        asset_findings_other_than_io(&report)
    );
    assert!(
        all(&report)
            .iter()
            .any(|i| i.is(&imferno::IoError) && i.full_text().contains("outside the package")),
        "{:#?}",
        all(&report)
    );
}

// ── ST 429-9: namespace, one Asset Map, Path case, UTF-8 ────────────────────

#[test]
fn asset_map_in_another_namespace_is_reported() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(&dir, "ASSETMAP.xml", AM_NS, "http://www.example.com/AM");
    let report = validate_dir(&dir);
    assert!(
        has(&report, "ST429-9:2014:4.2/AssetMapNamespace"),
        "{:?}",
        codes(&report)
    );
    let clean = validate_dir(&one_pkl_package(PKL_NS_2016, "PKL.xml"));
    assert!(!has(&clean, "/AssetMapNamespace"));
}

#[test]
fn a_second_asset_map_among_the_assets_is_reported() {
    // In the folder of a referenced asset, and in a folder on the way to one.
    for (pkl, extra) in [
        ("extra/PKL.xml", "extra/ASSETMAP.xml"),
        ("extra/deeper/PKL.xml", "extra/ASSETMAP.xml"),
        ("extra/deeper/PKL.xml", "extra/deeper/ASSETMAP.xml"),
    ] {
        let dir = one_pkl_package(PKL_NS_2016, pkl);
        write(&dir, extra, assetmap_xml(&[]));
        let report = validate_dir(&dir);
        let found: Vec<_> = all(&report)
            .into_iter()
            .filter(|i| i.code == "ST429-9:2014:5/MultipleAssetMaps")
            .collect();
        assert_eq!(found.len(), 1, "{pkl} {extra}: {:?}", codes(&report));
    }
    // Similarly named files are not Asset Maps (A.4).
    let dir = one_pkl_package(PKL_NS_2016, "extra/PKL.xml");
    write(&dir, "extra/ASSETMAP", "x");
    write(&dir, "extra/ASSETMAP.xml.bak", "x");
    assert!(!has(&validate_dir(&dir), "/MultipleAssetMaps"));
}

#[test]
fn asset_maps_outside_the_referenced_folders_are_not_reported() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    // A supplemental package in a subfolder, with its own assets.
    write(&dir, "supplemental/a.bin", A_BYTES);
    write(
        &dir,
        "supplemental/ASSETMAP.xml",
        assetmap_xml(&[am(A_BIN, "a.bin")]),
    );
    // A backup and the trash folder of a volume.
    write(&dir, "old/ASSETMAP.xml", assetmap_xml(&[]));
    write(&dir, ".Trashes/501/ASSETMAP.xml", assetmap_xml(&[]));
    write(&dir, "$RECYCLE.BIN/ASSETMAP.xml", assetmap_xml(&[]));
    let report = validate_dir(&dir);
    assert!(!has(&report, "/MultipleAssetMaps"), "{:?}", codes(&report));
}

#[test]
fn path_with_another_case_than_the_file_is_reported() {
    let dir = package_dir();
    write(&dir, "Sub/A.bin", A_BYTES);
    write(
        &dir,
        "PKL.xml",
        pkl_xml(
            PKL_NS_2016,
            PKL1,
            &[PklEntry {
                id: A_BIN,
                bytes: A_BYTES,
                mime: "application/octet-stream",
                sha256: false,
            }],
        ),
    );
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[am_pkl(PKL1, "PKL.xml"), am(A_BIN, "sub/a.bin")]),
    );
    let report = validate_dir(&dir);
    // The case mismatch is reported on every file system. On a case-sensitive
    // one the file is also not found under the Asset Map's Path, which is
    // reported as missing as well; the PathCase finding says why.
    let n = all(&report)
        .iter()
        .filter(|i| i.code == "ST429-9:2014:A.2/PathCase")
        .count();
    assert_eq!(n, 1, "{:?}", codes(&report));
    let clean = validate_dir(&one_pkl_package(PKL_NS_2016, "PKL.xml"));
    assert!(!has(&clean, "/PathCase"));
}

#[test]
fn empty_asset_list_is_reported() {
    // ST 429-9 §11: AssetList has one or more Asset elements. With none,
    // no CPL is found, so this is reported for the package.
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    write(&dir, "ASSETMAP.xml", assetmap_xml(&[]));
    let report = validate_dir(&dir);
    let n = all(&report)
        .iter()
        .filter(|i| i.code == "ST429-9:2014:11/AssetListEmpty")
        .count();
    assert_eq!(n, 1, "{:?}", codes(&report));
    let clean = validate_dir(&one_pkl_package(PKL_NS_2016, "PKL.xml"));
    assert!(!has(&clean, "/AssetListEmpty"));
}

#[test]
fn asset_map_not_in_utf8_is_reported() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(
        &dir,
        "ASSETMAP.xml",
        r#"encoding="UTF-8""#,
        r#"encoding="ISO-8859-1""#,
    );
    let report = validate_dir(&dir);
    assert!(
        has(&report, "ST429-9:2014:A.3/AssetMapNotUtf8"),
        "{:?}",
        codes(&report)
    );

    // Bytes that are not UTF-8: still read, and reported.
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    let path = dir.path().join("ASSETMAP.xml");
    let xml = std::fs::read_to_string(&path).unwrap();
    let mut bytes = xml
        .replacen("<Creator>test", "<Creator>t?st", 1)
        .into_bytes();
    let at = xml.find("<Creator>test").unwrap() + "<Creator>t".len();
    bytes[at] = 0xe9;
    std::fs::write(&path, bytes).unwrap();
    let report = validate_dir(&dir);
    assert!(
        has(&report, "ST429-9:2014:A.3/AssetMapNotUtf8"),
        "{:?}",
        codes(&report)
    );

    let clean = validate_dir(&one_pkl_package(PKL_NS_2016, "PKL.xml"));
    assert!(!has(&clean, "/AssetMapNotUtf8"));
}

/// `text` as UTF-16LE with a byte order mark, its declaration naming UTF-16.
fn utf16le(text: &str) -> Vec<u8> {
    let text = text.replacen(r#"encoding="UTF-8""#, r#"encoding="UTF-16""#, 1);
    let mut bytes = vec![0xff, 0xfe];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

/// ST 429-9 A.3 and ST 2067-3 §5.2: an Asset Map or CPL in UTF-16 is
/// decoded, read and reported.
#[test]
fn documents_in_utf16_are_read_and_reported() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    let path = dir.path().join("ASSETMAP.xml");
    let xml = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, utf16le(&xml)).unwrap();
    let report = validate_dir(&dir);
    let found: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.code.ends_with("A.3/AssetMapNotUtf8"))
        .collect();
    assert_eq!(found.len(), 1, "{:?}", codes(&report));
    assert!(found[0].detail.as_deref().unwrap_or("").contains("UTF-16"));

    let dir = copy_package("MERIDIAN_161006");
    let path = dir
        .path()
        .join("CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml");
    let xml = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, utf16le(&xml)).unwrap();
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    assert_eq!(package.composition_playlists.len(), 1);
    let report = package.validate(&ValidationOptions {
        skip_disk_checks: true,
        ..Default::default()
    });
    let found: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.code.ends_with("5.2/CplNotUtf8"))
        .collect();
    assert_eq!(found.len(), 1, "{:?}", codes(&report));
    assert!(found[0].detail.as_deref().unwrap_or("").contains("UTF-16"));
}

/// ST 2067-3 §5.2: a CPL whose bytes are not UTF-8 is still read (with the
/// bytes replaced) and reported.
#[test]
fn cpl_whose_bytes_are_not_utf8_is_read_and_reported() {
    let dir = copy_package("MERIDIAN_161006");
    let cpl = "CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml";
    let path = dir.path().join(cpl);
    let xml = std::fs::read_to_string(&path).unwrap();
    let at = xml.find("<ContentTitle>MERIDIAN").unwrap() + "<ContentTitle>M".len();
    let mut bytes = xml.into_bytes();
    bytes[at] = 0xe9;
    std::fs::write(&path, bytes).unwrap();
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    assert_eq!(package.composition_playlists.len(), 1);
    let report = package.validate(&ValidationOptions {
        skip_disk_checks: true,
        ..Default::default()
    });
    assert!(has(&report, "5.2/CplNotUtf8"), "{:?}", codes(&report));
    // ST 2067-2 §4.3 on the bytes, not only the declaration.
    assert!(
        has(&report, "4.3/XmlDocumentNotUtf8"),
        "{:?}",
        codes(&report)
    );
}

/// ST 2067-2:2016 and 2020 §7.3.3: "The GroupId element should not be
/// present." 2013 §7.4 only says it is ignored.
#[test]
fn pkl_group_id_is_a_warning_from_2016() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(
        &dir,
        "PKL.xml",
        "<Creator>test</Creator>",
        "<Creator>test</Creator><GroupId>urn:uuid:6f1a1c3e-2b4d-4e5f-8a9b-0c1d2e3f4a5b</GroupId>",
    );
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    for (core, expected) in [
        (crate::validation::CoreSpecTarget::St2067_2_2013, 0),
        (crate::validation::CoreSpecTarget::St2067_2_2016, 1),
        (crate::validation::CoreSpecTarget::St2067_2_2020, 1),
    ] {
        let report = package.validate(&ValidationOptions {
            core_spec: Some(core),
            ..ValidationOptions::default()
        });
        let hits: Vec<_> = report
            .warnings
            .iter()
            .filter(|i| i.is(&st2067_2::PackingListGroupIdPresent))
            .collect();
        assert_eq!(hits.len(), expected, "{:#?}", all(&report));
    }
    let clean = one_pkl_package(PKL_NS_2016, "PKL.xml");
    let report = validate_dir(&clean);
    assert!(!all(&report)
        .iter()
        .any(|i| i.is(&st2067_2::PackingListGroupIdPresent)));
}

/// ST 2067-2 §4.3: "XML documents shall use UTF-8 encoding."
#[test]
fn pkl_declared_in_another_encoding_is_reported() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    assert!(!all(&validate_dir(&dir))
        .iter()
        .any(|i| i.is(&st2067_2::XmlDocumentNotUtf8)));
    edit(
        &dir,
        "PKL.xml",
        "encoding=\"UTF-8\"",
        "encoding=\"ISO-8859-1\"",
    );
    let report = validate_dir(&dir);
    let hits: Vec<_> = report
        .errors
        .iter()
        .filter(|i| i.is(&st2067_2::XmlDocumentNotUtf8))
        .collect();
    assert_eq!(hits.len(), 1, "{:#?}", all(&report));
}

/// ST 2067-2 §4.3: the bytes of a Packing List that are not UTF-8.
#[test]
fn pkl_with_bytes_that_are_not_utf8_is_reported() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    let path = dir.path().join("PKL.xml");
    let mut bytes = std::fs::read(&path).unwrap();
    let at = bytes.windows(9).position(|w| w == b"<Creator>").unwrap() + 9;
    bytes.insert(at, 0xe9);
    std::fs::write(&path, bytes).unwrap();
    let report = validate_dir(&dir);
    let hits: Vec<_> = report
        .errors
        .iter()
        .filter(|i| i.is(&st2067_2::XmlDocumentNotUtf8))
        .collect();
    assert_eq!(hits.len(), 1, "{:#?}", all(&report));
    assert!(
        hits[0].message.contains("Packing List"),
        "{}",
        hits[0].message
    );
}

/// ST 2067-2 §4.3 covers the IMF documents: another XML asset a Packing List
/// lists (here a QC report) that is not UTF-8 is not reported.
#[test]
fn other_xml_asset_not_in_utf8_is_not_reported() {
    const QC_ID: &str = "8cf83c32-4949-4f00-b081-01e12b18932f";
    let doc = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n<QcReport>caf\xe9</QcReport>\n";
    let dir = package_dir();
    write(&dir, "qc.xml", doc);
    write(
        &dir,
        "PKL.xml",
        pkl_xml(
            PKL_NS_2016,
            PKL1,
            &[PklEntry {
                id: QC_ID,
                bytes: doc,
                mime: "text/xml",
                sha256: false,
            }],
        ),
    );
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[am_pkl(PKL1, "PKL.xml"), am(QC_ID, "qc.xml")]),
    );
    let report = validate_dir(&dir);
    assert!(
        !all(&report)
            .iter()
            .any(|i| i.is(&st2067_2::XmlDocumentNotUtf8)),
        "{:#?}",
        all(&report)
    );
}

/// ST 2067-2 §4.3 on an Output Profile List: its XML declaration and its
/// bytes.
#[test]
fn opl_not_in_utf8_is_reported() {
    const OPL_ID: &str = "8cf83c32-4949-4f00-b081-01e12b18932f";
    let opl = std::fs::read(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/OPL/OPL_8cf83c32-4949-4f00-b081-01e12b18932f_simple.xml"),
    )
    .unwrap();
    let declared = [
        b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n".as_slice(),
        &opl,
    ]
    .concat();
    let mut latin = opl.clone();
    let at = latin.windows(11).position(|w| w == b"</OutputPro").unwrap();
    latin.splice(at..at, b"<!-- \xe9 -->".iter().copied());
    for (doc, expected) in [(&opl, 0), (&declared, 1), (&latin, 1)] {
        let dir = package_dir();
        write(&dir, "opl.xml", doc);
        write(
            &dir,
            "PKL.xml",
            pkl_xml(
                PKL_NS_2016,
                PKL1,
                &[PklEntry {
                    id: OPL_ID,
                    bytes: doc,
                    mime: "text/xml",
                    sha256: false,
                }],
            ),
        );
        write(
            &dir,
            "ASSETMAP.xml",
            assetmap_xml(&[am_pkl(PKL1, "PKL.xml"), am(OPL_ID, "opl.xml")]),
        );
        let report = validate_dir(&dir);
        let hits: Vec<_> = all(&report)
            .into_iter()
            .filter(|i| i.is(&st2067_2::XmlDocumentNotUtf8))
            .collect();
        assert_eq!(hits.len(), expected, "{:#?}", all(&report));
    }
}

/// ST 2067-2:2016 and 2020 §7.3.1 Table 19: the Packing List Id of an
/// Output Profile List is the Id element of the OutputProfileList.
#[test]
fn opl_asset_id_must_be_the_opl_id() {
    const OPL_ID: &str = "8cf83c32-4949-4f00-b081-01e12b18932f";
    const OTHER: &str = "33333333-3333-4333-8333-333333333333";
    let opl = std::fs::read(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/OPL/OPL_8cf83c32-4949-4f00-b081-01e12b18932f_simple.xml"),
    )
    .unwrap();
    for (asset_id, expected) in [(OPL_ID, 0), (OTHER, 1)] {
        let dir = package_dir();
        write(&dir, "opl.xml", &opl);
        write(
            &dir,
            "PKL.xml",
            pkl_xml(
                PKL_NS_2016,
                PKL1,
                &[PklEntry {
                    id: asset_id,
                    bytes: &opl,
                    mime: "text/xml",
                    sha256: false,
                }],
            ),
        );
        write(
            &dir,
            "ASSETMAP.xml",
            assetmap_xml(&[am_pkl(PKL1, "PKL.xml"), am(asset_id, "opl.xml")]),
        );
        let report = validate_dir(&dir);
        let hits: Vec<_> = all(&report)
            .into_iter()
            .filter(|i| i.is(&st2067_2::AssetIdDocumentIdMismatch))
            .collect();
        assert_eq!(hits.len(), expected, "{:#?}", all(&report));
    }
}

/// ST 429-9 Annex A.1: the Asset Map of a Mapped File Set is the file
/// ASSETMAP.xml at its root. A folder without one is not a package.
#[test]
fn a_folder_without_an_asset_map_is_not_loaded() {
    let dir = package_dir();
    write(&dir, "CPL.xml", "<CompositionPlaylist/>");
    let err = read_dir(dir.path())
        .and_then(Imferno::parse)
        .expect_err("no package without an Asset Map");
    assert!(
        matches!(&err, ImfError::MissingFile(f) if f == "ASSETMAP.xml"),
        "{err}"
    );
}

/// ST 429-8:2007 §6.1: the Packing List Id is taken from the asset where
/// possible. A 2013 package (Table 18 of ST 2067-2:2013 names only the CPL
/// and Track Files) has the Id of its Output Profile List checked here; a
/// 2016 package reports the same once, under ST 2067-2 §7.3.1.
#[test]
fn opl_asset_id_of_a_429_8_packing_list_must_be_the_opl_id() {
    const OPL_ID: &str = "8cf83c32-4949-4f00-b081-01e12b18932f";
    const OTHER: &str = "33333333-3333-4333-8333-333333333333";
    let opl = std::fs::read(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/OPL/OPL_8cf83c32-4949-4f00-b081-01e12b18932f_simple.xml"),
    )
    .unwrap();
    let report_for = |ns: &str, asset_id: &str| {
        let dir = package_dir();
        write(&dir, "opl.xml", &opl);
        write(
            &dir,
            "PKL.xml",
            pkl_xml(
                ns,
                PKL1,
                &[PklEntry {
                    id: asset_id,
                    bytes: &opl,
                    mime: "text/xml",
                    sha256: false,
                }],
            ),
        );
        write(
            &dir,
            "ASSETMAP.xml",
            assetmap_xml(&[am_pkl(PKL1, "PKL.xml"), am(asset_id, "opl.xml")]),
        );
        validate_dir(&dir)
    };
    let report = report_for(PKL_NS_429_8, OTHER);
    let found: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.code == "ST429-8:2007:6.1/AssetIdNotFromAsset")
        .collect();
    assert_eq!(found.len(), 1, "{:?}", codes(&report));
    assert!(!has(&report, "/AssetIdDocumentIdMismatch"));
    assert!(!has(
        &report_for(PKL_NS_429_8, OPL_ID),
        "/AssetIdNotFromAsset"
    ));
    let report = report_for(PKL_NS_2016, OTHER);
    assert!(
        !has(&report, "/AssetIdNotFromAsset"),
        "{:?}",
        codes(&report)
    );
    assert!(has(&report, "/AssetIdDocumentIdMismatch"));
}

/// ST 429-9 A.4: the folder that holds the Asset Map has a name of at most
/// 100 characters.
#[test]
fn an_asset_map_folder_name_over_100_characters_is_reported() {
    let report_for = |len: usize| {
        let outer = tempfile::TempDir::new().unwrap();
        let src = one_pkl_package(PKL_NS_2016, "PKL.xml");
        let dir = outer.path().join("p".repeat(len));
        std::fs::create_dir(&dir).unwrap();
        for f in ["VOLINDEX.xml", "ASSETMAP.xml", "PKL.xml", "a.bin"] {
            std::fs::copy(src.path().join(f), dir.join(f)).unwrap();
        }
        let package = Imferno::parse(read_dir(&dir).unwrap()).expect("parse");
        package.validate(&ValidationOptions::default())
    };
    let report = report_for(101);
    let found: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.code == "ST429-9:2014:A.4/AssetMapFolderNameTooLong")
        .collect();
    assert_eq!(found.len(), 1, "{:?}", codes(&report));
    assert!(!has(&report_for(100), "/AssetMapFolderNameTooLong"));
}

/// A package whose Asset Map lists `PKL.xml` under `listed_id` (with the
/// PackingList flag when `flag`), while the Packing List's own Id is PKL1.
fn package_with_listed_pkl(listed_id: &str, flag: bool) -> ValidationReport {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    let pkl = if flag {
        am_pkl(listed_id, "PKL.xml")
    } else {
        am(listed_id, "PKL.xml")
    };
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[pkl, am(A_BIN, "a.bin")]),
    );
    validate_dir(&dir)
}

/// ST 429-9 §6.3: the Asset Map flags its Packing List with
/// PackingList true; an Asset Map that flags none is reported.
#[test]
fn an_asset_map_that_flags_no_packing_list_is_reported() {
    let report = package_with_listed_pkl(PKL1, false);
    let found: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.code == "ST429-9:2014:6.3/AssetMapHasNoPackingList")
        .collect();
    assert_eq!(found.len(), 1, "{:?}", codes(&report));
    assert!(!has(
        &package_with_listed_pkl(PKL1, true),
        "/AssetMapHasNoPackingList"
    ));
}

/// ST 429-9 §6.3: the Asset Map lists the Packing List under the Id the
/// Packing List carries; listed under another Id, the Packing List's own
/// Id is not a Packing List asset of the Asset Map.
#[test]
fn a_packing_list_listed_under_another_id_is_reported() {
    let report = package_with_listed_pkl(PKL2, true);
    let found: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.code == "ST429-9:2014:6.3/PklIdNotInAssetMap")
        .collect();
    assert_eq!(found.len(), 1, "{:?}", codes(&report));
    assert!(!has(
        &package_with_listed_pkl(PKL1, true),
        "/PklIdNotInAssetMap"
    ));
}

/// ST 2067-2:2016 §7.2.1 / 2020 §7.2: an IMP may hold no Composition; a
/// package without a CPL is noted (Info), not an error.
#[test]
fn a_package_without_a_cpl_is_noted() {
    let report = validate_dir(&one_pkl_package(PKL_NS_2016, "PKL.xml"));
    let found: Vec<_> = report
        .info
        .iter()
        .filter(|i| i.code.ends_with(":7.2/NoCpls") || i.code.ends_with(":7.2.1/NoCpls"))
        .collect();
    assert_eq!(found.len(), 1, "{:?}", codes(&report));
}

fn validate_dir_as(
    dir: &tempfile::TempDir,
    core_spec: crate::validation::CoreSpecTarget,
) -> ValidationReport {
    let package = Imferno::parse(read_dir(dir.path()).unwrap()).expect("parse");
    package.validate(&ValidationOptions {
        core_spec: Some(core_spec),
        ..ValidationOptions::default()
    })
}

/// A package whose Packing List (namespace `ns`) lists the Sidecar
/// Composition Map of the SCM fixture (Id `SCM_ID`) under `asset_id`.
fn scm_package(ns: &str, asset_id: &str) -> tempfile::TempDir {
    let scm = std::fs::read(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data")
            .join(SCM_IMP)
            .join("SCM_a0000000-0000-4000-8000-000000000004.xml"),
    )
    .unwrap();
    let dir = package_dir();
    write(&dir, "scm.xml", &scm);
    write(
        &dir,
        "PKL.xml",
        pkl_xml(
            ns,
            PKL1,
            &[PklEntry {
                id: asset_id,
                bytes: &scm,
                mime: "text/xml",
                sha256: false,
            }],
        ),
    );
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[am_pkl(PKL1, "PKL.xml"), am(asset_id, "scm.xml")]),
    );
    dir
}

const SCM_ID: &str = "a0000000-0000-4000-8000-000000000004";
const OTHER_V4: &str = "33333333-3333-4333-8333-333333333333";
const SCM_TYPE5: &str = "55555555-5555-5555-8555-555555555555";

/// ST 429-8:2007 §6.1 under ST 2067-2:2013: Table 18 lists no Sidecar
/// Composition Map, so its Packing List Id is taken from the document.
#[test]
fn scm_asset_id_of_a_2013_package_must_be_the_scm_id() {
    let report = validate_dir(&scm_package(PKL_NS_429_8, OTHER_V4));
    let found: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.code == "ST429-8:2007:6.1/AssetIdNotFromAsset")
        .collect();
    assert_eq!(found.len(), 1, "{:?}", codes(&report));
    let report = validate_dir(&scm_package(PKL_NS_429_8, SCM_ID));
    assert!(
        !has(&report, "/AssetIdNotFromAsset"),
        "{:?}",
        codes(&report)
    );
}

/// ST 2067-2:2016 §7.3.1: Table 19 lists no Sidecar Composition Map, so its
/// Packing List Id is a Type 5 UUID; that overrides ST 429-8 §6.1 "where
/// possible", so a Type 5 Id is no finding and the SCM's own (version 4)
/// Id is not a Type 5 Id.
#[test]
fn scm_asset_id_of_a_2016_package_is_a_type_5_uuid() {
    use crate::validation::CoreSpecTarget::St2067_2_2016;
    let report = validate_dir_as(&scm_package(PKL_NS_2016, SCM_TYPE5), St2067_2_2016);
    assert!(
        !has(&report, "/AssetIdNotFromAsset") && !has(&report, "/AssetIdNotType5"),
        "{:?}",
        codes(&report)
    );
    for id in [OTHER_V4, SCM_ID] {
        let report = validate_dir_as(&scm_package(PKL_NS_2016, id), St2067_2_2016);
        let found: Vec<_> = all(&report)
            .into_iter()
            .filter(|i| i.code == "ST2067-2:2016:7.3.1/AssetIdNotType5")
            .collect();
        assert_eq!(found.len(), 1, "{:?}", codes(&report));
        assert!(!has(&report, "/AssetIdNotFromAsset"));
    }
}

/// ST 2067-2:2020 §7.3.1 Table 19 lists the Sidecar Composition Map: its
/// Id is checked under ST 2067-2, not under ST 429-8.
#[test]
fn scm_asset_id_of_a_2020_package_is_checked_under_2067_2() {
    use crate::validation::CoreSpecTarget::St2067_2_2020;
    let report = validate_dir_as(&scm_package(PKL_NS_2016, OTHER_V4), St2067_2_2020);
    assert!(
        has(&report, "/AssetIdDocumentIdMismatch") && !has(&report, "/AssetIdNotFromAsset"),
        "{:?}",
        codes(&report)
    );
    let report = validate_dir_as(&scm_package(PKL_NS_2016, SCM_ID), St2067_2_2020);
    assert!(
        !has(&report, "/AssetIdDocumentIdMismatch") && !has(&report, "/AssetIdNotType5"),
        "{:?}",
        codes(&report)
    );
}

/// ST 2067-2:2020 §7.2: an IMP is one Packing List and the assets it
/// references; a package without a CPL is noted (Info).
#[test]
fn a_2020_package_without_a_cpl_is_noted() {
    let report = validate_dir_as(
        &one_pkl_package(PKL_NS_2016, "PKL.xml"),
        crate::validation::CoreSpecTarget::St2067_2_2020,
    );
    let found: Vec<_> = report
        .info
        .iter()
        .filter(|i| i.code == "ST2067-2:2020:7.2/NoCpls")
        .collect();
    assert_eq!(found.len(), 1, "{:?}", codes(&report));
}

/// ST 2067-2:2013 defines no Asset Map: a Packing List listed under
/// another Id is not reported under ST 429-9 §6.3.
#[test]
fn a_2013_packing_list_listed_under_another_id_is_not_a_429_9_finding() {
    let dir = one_pkl_package(PKL_NS_429_8, "PKL.xml");
    write(
        &dir,
        "ASSETMAP.xml",
        assetmap_xml(&[am_pkl(PKL2, "PKL.xml"), am(A_BIN, "a.bin")]),
    );
    let report = validate_dir(&dir);
    assert!(!has(&report, "/PklIdNotInAssetMap"), "{:?}", codes(&report));
}

/// The package root of a file map is the folder of its Asset Map, whatever
/// the order of the keys; without one, the folder that holds every file.
#[test]
fn package_root_is_the_folder_of_the_asset_map() {
    let files: std::collections::BTreeMap<String, String> = [
        "/p/imp/sub/deeper/CPL.xml",
        "/p/imp/sub/PKL.xml",
        "/p/imp/ASSETMAP.xml",
        "/p/imp/a/b/c/OPL.xml",
        "/p/imp/sub/nested/ASSETMAP.xml",
    ]
    .iter()
    .map(|k| (k.to_string(), String::new()))
    .collect();
    assert_eq!(package_root(&files), PathBuf::from("/p/imp"));
    let files: std::collections::BTreeMap<String, String> =
        ["/p/imp/sub/PKL.xml", "/p/imp/CPL.xml", "/p/imp/x/y.xml"]
            .iter()
            .map(|k| (k.to_string(), String::new()))
            .collect();
    assert_eq!(package_root(&files), PathBuf::from("/p/imp"));
    let files: std::collections::BTreeMap<String, String> =
        [("ASSETMAP.xml".to_string(), String::new())].into();
    assert_eq!(package_root(&files), PathBuf::new());
}

// ── Several folders with an Asset Map ───────────────────────────────────────

/// Two packages side by side, `a/` and `b/`, both of one volume: `b/` has
/// another Packing List Id, and its `a.bin` is not the file its Packing
/// List lists.
fn two_packages_side_by_side() -> tempfile::TempDir {
    let parent = tempfile::TempDir::new().unwrap();
    for name in ["a", "b"] {
        let one = one_pkl_package(PKL_NS_2016, "PKL.xml");
        let dir = parent.path().join(name);
        std::fs::create_dir(&dir).unwrap();
        for e in std::fs::read_dir(one.path()).unwrap() {
            let e = e.unwrap();
            std::fs::copy(e.path(), dir.join(e.file_name())).unwrap();
        }
    }
    std::fs::write(parent.path().join("b/a.bin"), b"another asset").unwrap();
    for doc in ["ASSETMAP.xml", "PKL.xml"] {
        let path = parent.path().join("b").join(doc);
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, text.replace(PKL1, OTHER_PKL)).unwrap();
    }
    parent
}

const OTHER_PKL: &str = "0b0b0b0b-0000-4000-8000-000000000001";

/// The XML of two packages side by side in one file map (as a dropped
/// folder may give it): the package is that of the Asset Map nearest the
/// top, first by path, whatever the order of the map, and nothing of the
/// other package is read.
#[test]
fn two_packages_in_one_file_map_read_the_first() {
    let parent = two_packages_side_by_side();
    let root = parent.path().canonicalize().unwrap();
    let mut files = read_dir(root.join("a")).unwrap();
    files.extend(read_dir(root.join("b")).unwrap());
    for _ in 0..8 {
        // A new map each time: another iteration order.
        let map: HashMap<String, String> = files.clone().into_iter().collect();
        let package = Imferno::parse(map).expect("parse");
        assert_eq!(package.root_path, root.join("a"));
        assert!(package
            .packing_lists
            .keys()
            .all(|id| id.to_string() == PKL1));
        let report = package.validate(&ValidationOptions::default());
        assert!(
            report.errors.is_empty() && report.critical.is_empty(),
            "{:#?}",
            all(&report)
        );
    }
}

/// A folder that holds two packages of one volume each is not a folder of
/// volumes: it is read as before (it holds no Asset Map).
#[test]
fn folder_of_two_packages_is_not_a_volume_set() {
    let parent = two_packages_side_by_side();
    let files = read_dir(parent.path()).unwrap();
    assert!(files.is_empty(), "{:?}", files.keys().collect::<Vec<_>>());
}

/// A fake S3 bucket: a listing is recursive and has no folders.
struct FakeS3(HashMap<String, String>);

impl crate::storage::Storage for FakeS3 {
    fn list(
        &self,
        uri: &crate::storage::StorageUri,
    ) -> std::result::Result<Vec<crate::storage::Entry>, crate::storage::StorageError> {
        let prefix = format!("s3://{}/{}", uri.bucket.as_deref().unwrap_or(""), uri.path);
        Ok(self
            .0
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix))
            .map(|(k, v)| crate::storage::Entry {
                uri: k.clone(),
                size: v.len() as u64,
                is_file: true,
            })
            .collect())
    }

    fn read_to_string(
        &self,
        uri: &crate::storage::StorageUri,
    ) -> std::result::Result<String, crate::storage::StorageError> {
        let key = format!("s3://{}/{}", uri.bucket.as_deref().unwrap_or(""), uri.path);
        self.0
            .get(&key)
            .cloned()
            .ok_or(crate::storage::StorageError::InvalidUri(key))
    }
}

/// An S3 prefix that holds two packages in sub-folders: the one nearest
/// the top, first by key, is read, whatever the order of the map.
#[test]
fn s3_prefix_with_two_packages_reads_the_first() {
    let parent = two_packages_side_by_side();
    let mut objects = HashMap::new();
    for name in ["a", "b"] {
        for e in std::fs::read_dir(parent.path().join(name)).unwrap() {
            let e = e.unwrap();
            objects.insert(
                format!("s3://bucket/imp/{name}/{}", e.file_name().to_string_lossy()),
                std::fs::read_to_string(e.path()).unwrap_or_default(),
            );
        }
    }
    let storage = FakeS3(objects);
    let uri = crate::storage::StorageUri::parse("s3://bucket/imp/").unwrap();
    for _ in 0..8 {
        let files = read_xml_files(&uri, &storage).unwrap();
        let package = Imferno::parse(files).expect("parse");
        let ids: Vec<String> = package
            .packing_lists
            .keys()
            .map(|id| id.to_string())
            .collect();
        assert_eq!(ids, vec![PKL1.to_string()], "package a is read");
    }
}

/// With one volume, chunks that do not join are said once: the file of
/// the last chunk is read, as before, and the report is not fully
/// validated.
#[test]
fn chunks_of_one_volume_that_do_not_join() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    edit(
        &dir,
        "ASSETMAP.xml",
        "<Path>a.bin</Path></Chunk>",
        "<Path>a.bin</Path></Chunk><Chunk><Path>a.bin</Path></Chunk>",
    );
    let report = validate_dir(&dir);
    let notes: Vec<_> = report
        .warnings
        .iter()
        .filter(|i| i.is(&imferno::ChunksNotJoined))
        .collect();
    assert_eq!(notes.len(), 1, "{:#?}", all(&report));
    assert!(
        notes[0].message.contains("only the file of the last chunk"),
        "{}",
        notes[0].message
    );
    assert!(!report.is_fully_validated);
    assert!(!report
        .errors
        .iter()
        .any(|i| i.is(&st2067_2::FileNotFound) || i.is(&st2067_2::SizeMismatch)));
}

/// An asset of more chunks than are joined is not read, and said once;
/// its chunks are not looked at one by one.
#[test]
fn more_chunks_than_are_joined() {
    let dir = one_pkl_package(PKL_NS_2016, "PKL.xml");
    let many: String = (0..volumes::MAX_CHUNKS)
        .map(|k| format!("<Chunk><Path>c{k}.bin</Path></Chunk>"))
        .collect();
    edit(
        &dir,
        "ASSETMAP.xml",
        "<Path>a.bin</Path></Chunk>",
        &format!("<Path>a.bin</Path></Chunk>{many}"),
    );
    let report = validate_dir(&dir);
    let notes: Vec<_> = report
        .warnings
        .iter()
        .filter(|i| i.is(&imferno::ChunksNotJoined))
        .collect();
    assert_eq!(notes.len(), 1, "{:#?}", all(&report));
    assert!(notes[0]
        .detail
        .as_deref()
        .unwrap_or("")
        .contains("1025 chunks"));
    assert!(!report.is_fully_validated);
    assert!(!report.errors.iter().any(|i| i.is(&st2067_2::FileNotFound)));
}

/// Many assets whose chunks do not join: the first 10 are listed, the rest
/// counted in one more finding.
#[test]
fn chunks_not_joined_findings_are_capped() {
    let dir = package_dir();
    let n = 25;
    let assets: Vec<AmAsset> = (0..n)
        .map(|k| {
            am(
                &format!("aaaaaaaa-0000-4000-8000-{k:012}"),
                &format!("f{k}.bin"),
            )
        })
        .collect();
    let mut xml = assetmap_xml(&assets);
    for k in 0..n {
        xml = xml.replacen(
            &format!("<Path>f{k}.bin</Path></Chunk>"),
            &format!("<Path>f{k}.bin</Path></Chunk><Chunk><Path>g{k}.bin</Path></Chunk>"),
            1,
        );
    }
    write(&dir, "ASSETMAP.xml", xml);
    let files = read_dir(dir.path()).unwrap();
    let package = Imferno::parse(files).expect("parse");
    let report = package.validate(&ValidationOptions::default());
    let notes: Vec<_> = all(&report)
        .into_iter()
        .filter(|i| i.is(&imferno::ChunksNotJoined))
        .collect();
    assert_eq!(notes.len(), volumes::MAX_ISSUES + 1, "{:#?}", notes);
    assert!(notes.iter().any(|i| i
        .message
        .contains(&format!("{} more", n - volumes::MAX_ISSUES))));
}
