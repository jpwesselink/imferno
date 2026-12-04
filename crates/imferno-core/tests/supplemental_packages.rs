//! A supplemental package (a Partial IMP: ST 2067-2:2013 §7.6, 2016
//! §7.2.3) validated on its own and together with the package that holds
//! the Track Files its CPL uses (`ValidationOptions::dependencies`).
//!
//! Fixtures (`tests/fixtures/supplemental`): `ov` is a complete package (CPL,
//! image and English audio); `vf` is a version file whose CPL reuses the
//! image of `ov` and brings its own Spanish audio. Both follow ST 2067-2:2013
//! (ST 429-8 Packing Lists).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use imferno_core::catalogue::{imferno, st2067_2, st429_8};
use imferno_core::package::{read_dir, Imferno, ValidationOptions};
use imferno_core::{ValidationIssue, ValidationReport};

const IMAGE: &str = "61d91654-2650-4abf-abbc-ad2c7f640bf8";
const OV_PKL: &str = "PKL_f5e93462-aed2-44ad-a4ba-2adb65823e7c.xml";
const VF_PKL: &str = "PKL_9d8c7b6a-5f4e-4d3c-8b2a-1f0e9d8c7b6a.xml";
const SPANISH_AUDIO: &str = "3e5f7a9b-1c2d-4e6f-8a0b-2c4d6e8f0a1b";
const VF_CPL: &str = "CPL_7b0a6c1e-3d2f-4e5a-9b8c-1d2e3f4a5b6c.xml";

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/supplemental")
        .join(name)
}

/// The package's XML files by file name (in memory: no disk checks).
fn files(name: &str) -> HashMap<String, String> {
    std::fs::read_dir(fixture(name))
        .unwrap()
        .map(|e| {
            let path = e.unwrap().path();
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(&path).unwrap(),
            )
        })
        .collect()
}

fn parse(files: HashMap<String, String>) -> Imferno {
    Imferno::parse(files).expect("parse")
}

fn validate(
    package: HashMap<String, String>,
    with: Vec<HashMap<String, String>>,
) -> ValidationReport {
    let options = ValidationOptions {
        skip_disk_checks: true,
        dependencies: with.into_iter().map(|f| Arc::new(parse(f))).collect(),
        ..Default::default()
    };
    parse(package).validate(&options)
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

/// Whether `report` would be fully validated but for the Track Files not
/// being read: these tests validate XML only, so every report carries
/// `DiskChecksNotRun`, which clears `is_fully_validated` by itself. The flag
/// is recomputed without that one finding, switched-off (suppressed)
/// findings included.
fn fully_validated_but_for_the_disk(report: &ValidationReport) -> bool {
    assert!(!report.is_fully_validated);
    let (disk, rest): (Vec<_>, Vec<_>) = all(report)
        .into_iter()
        .chain(&report.suppressed)
        .partition(|i| i.is(&imferno::DiskChecksNotRun));
    assert_eq!(disk.len(), 1, "{report}");
    let mut recomputed = ValidationReport::new(report.profile);
    recomputed.extend(rest.into_iter().cloned());
    recomputed.is_fully_validated
}

fn with_rule<'a, E: imferno_core::diagnostics::Edition>(
    report: &'a ValidationReport,
    rule: &imferno_core::diagnostics::Rule<E>,
) -> Vec<&'a ValidationIssue> {
    all(report).into_iter().filter(|i| i.is(rule)).collect()
}

/// The version file's Packing List also lists the original's image, with
/// `size` and `hash`.
fn vf_listing_image(size: &str, hash: &str) -> HashMap<String, String> {
    let mut vf = files("vf");
    let pkl = vf.get_mut(VF_PKL).unwrap();
    *pkl = pkl.replace(
        "  </AssetList>",
        &format!(
            "    <Asset>\n      <Id>urn:uuid:{IMAGE}</Id>\n      <Hash>{hash}</Hash>\n      \
             <Size>{size}</Size>\n      <Type>application/mxf</Type>\n    </Asset>\n  </AssetList>"
        ),
    );
    let am = vf.get_mut("ASSETMAP.xml").unwrap();
    *am = am.replace(
        "  </AssetList>",
        &format!(
            "    <Asset>\n      <Id>urn:uuid:{IMAGE}</Id>\n      <ChunkList><Chunk><Path>image.mxf</Path>\
             <VolumeIndex>1</VolumeIndex></Chunk></ChunkList>\n    </Asset>\n  </AssetList>"
        ),
    );
    vf
}

#[test]
fn without_its_original_the_track_files_are_reported_as_not_checked() {
    let report = validate(files("vf"), vec![]);
    let not_in = with_rule(&report, &st2067_2::TrackFileNotInPackage);
    assert_eq!(not_in.len(), 1, "{:#?}", all(&report));
    assert_eq!(not_in[0].code, "ST2067-2:2013:7.6/TrackFileNotInPackage");
    assert!(not_in[0].full_text().contains(IMAGE));

    let notice = with_rule(&report, &imferno::SupplementalTrackFilesNotValidated);
    assert_eq!(notice.len(), 1, "{:#?}", all(&report));
    assert!(report
        .info
        .iter()
        .any(|i| i.is(&imferno::SupplementalTrackFilesNotValidated)));
    assert!(
        notice[0].full_text().contains(IMAGE),
        "{}",
        notice[0].full_text()
    );
    assert!(
        notice[0]
            .suggestion
            .as_deref()
            .unwrap_or("")
            .contains("--with"),
        "{:?}",
        notice[0].suggestion
    );
    assert!(!fully_validated_but_for_the_disk(&report));
}

#[test]
fn with_its_original_every_track_file_resolves() {
    let alone = validate(files("vf"), vec![]);
    let report = validate(files("vf"), vec![files("ov")]);
    assert!(with_rule(&report, &st2067_2::TrackFileNotInPackage).is_empty());
    assert!(with_rule(&report, &imferno::SupplementalTrackFilesNotValidated).is_empty());
    assert!(
        fully_validated_but_for_the_disk(&report),
        "{:#?}",
        all(&report)
    );
    // The original adds no findings of its own to the version file's report.
    assert_eq!(
        report.errors.len(),
        alone.errors.len(),
        "{:#?}",
        report.errors
    );
    assert_eq!(report.warnings.len(), alone.warnings.len());
}

#[test]
fn a_track_file_in_neither_package_is_still_not_checked() {
    let unknown = "0f0f0f0f-1111-4222-8333-444444444444";
    let mut vf = files("vf");
    let cpl = vf.get_mut(VF_CPL).unwrap();
    *cpl = cpl.replace(IMAGE, unknown);
    let report = validate(vf, vec![files("ov")]);
    let not_in = with_rule(&report, &st2067_2::TrackFileNotInPackage);
    assert_eq!(not_in.len(), 1, "{:#?}", all(&report));
    assert!(not_in[0].full_text().contains(unknown));
    assert!(
        not_in[0].message.contains("validated with"),
        "{}",
        not_in[0].message
    );
    let notice = with_rule(&report, &imferno::SupplementalTrackFilesNotValidated);
    assert_eq!(notice.len(), 1);
    assert!(notice[0].full_text().contains(unknown));
    assert!(!fully_validated_but_for_the_disk(&report));
    assert!(report
        .errors
        .iter()
        .all(|i| !i.full_text().contains(unknown)));
}

/// The version file's image Resource made stereoscopic (ST 2067-2
/// Annex D): its left eye plays the original's image, its right eye
/// `right`.
fn vf_stereo(vf: &mut HashMap<String, String>, right: &str) {
    let cpl = vf.get_mut(VF_CPL).unwrap();
    let eye = |tag: &str, id: &str, file: &str| {
        format!(
            "<cc:{tag}><Id>urn:uuid:{id}</Id><EditRate>60000 1001</EditRate>\
             <IntrinsicDuration>40</IntrinsicDuration><SourceDuration>40</SourceDuration>\
             <SourceEncoding>urn:uuid:4c109a4a-9711-4d8f-bd89-6449a0fc6738</SourceEncoding>\
             <TrackFileId>urn:uuid:{file}</TrackFileId></cc:{tag}>"
        )
    };
    let mono = "<Resource xsi:type=\"TrackFileResourceType\">\n\
                <Id>urn:uuid:a5586a0b-1e3f-4c99-9de5-5a66f20cbaf8</Id>\n\
                <EditRate>60000 1001</EditRate>\n\
                <IntrinsicDuration>40</IntrinsicDuration>\n\
                <SourceDuration>40</SourceDuration>\n\
                <SourceEncoding>urn:uuid:4c109a4a-9711-4d8f-bd89-6449a0fc6738</SourceEncoding>\n\
                <TrackFileId>urn:uuid:61d91654-2650-4abf-abbc-ad2c7f640bf8</TrackFileId>\n\
                </Resource>";
    assert!(cpl.contains(mono));
    *cpl = cpl.replace(
        mono,
        &format!(
            "<Resource xsi:type=\"cc:StereoImageTrackFileResourceType\">\
             <Id>urn:uuid:a5586a0b-1e3f-4c99-9de5-5a66f20cbaf8</Id>\
             <EditRate>60000 1001</EditRate><IntrinsicDuration>40</IntrinsicDuration>\
             <SourceDuration>40</SourceDuration>{}{}</Resource>",
            eye("LeftEye", "1a1a1a1a-0000-4000-8000-000000000001", IMAGE),
            eye("RightEye", "1a1a1a1a-0000-4000-8000-000000000002", right),
        ),
    );
}

/// The Track File of a stereoscopic eye is looked up like that of any
/// Resource: in this package, then in the packages it was validated with;
/// one in neither is reported at the eye and named in the notice.
#[test]
fn the_eyes_of_a_stereoscopic_resource_are_looked_up_like_any_track_file() {
    let unknown = "0f0f0f0f-1111-4222-8333-444444444444";
    let mut vf = files("vf");
    vf_stereo(&mut vf, unknown);

    let alone = validate(vf.clone(), vec![]);
    let not_in = with_rule(&alone, &st2067_2::TrackFileNotInPackage);
    assert_eq!(not_in.len(), 2, "{:#?}", all(&alone));
    assert!(not_in.iter().any(|i| i.full_text().contains(IMAGE)));
    assert!(not_in.iter().any(|i| i.full_text().contains(unknown)));
    // At the eye, not the Resource.
    assert!(
        not_in.iter().all(|i| i
            .location
            .resource_id
            .as_deref()
            .is_some_and(|r| r.contains("1a1a1a1a"))),
        "{not_in:#?}"
    );
    let notice = with_rule(&alone, &imferno::SupplementalTrackFilesNotValidated);
    assert_eq!(notice.len(), 1, "{:#?}", all(&alone));
    assert!(notice[0].full_text().contains(IMAGE) && notice[0].full_text().contains(unknown));
    assert!(!fully_validated_but_for_the_disk(&alone));

    // With the original, only the right eye's Track File is missing.
    let report = validate(vf.clone(), vec![files("ov")]);
    let not_in = with_rule(&report, &st2067_2::TrackFileNotInPackage);
    assert_eq!(not_in.len(), 1, "{:#?}", all(&report));
    assert!(not_in[0].full_text().contains(unknown));
    assert!(!fully_validated_but_for_the_disk(&report));

    // Both eyes in the original: everything resolves.
    let mut vf = files("vf");
    vf_stereo(&mut vf, IMAGE);
    let report = validate(vf, vec![files("ov")]);
    assert!(with_rule(&report, &st2067_2::TrackFileNotInPackage).is_empty());
    assert!(with_rule(&report, &imferno::SupplementalTrackFilesNotValidated).is_empty());
}

/// Two dependencies that disagree on the Track File of a stereoscopic eye
/// are reported, as for any Track File the CPL uses.
#[test]
fn dependencies_that_disagree_on_an_eyes_track_file_are_reported() {
    let mut vf = files("vf");
    vf_stereo(&mut vf, IMAGE);
    let report = validate(
        vf,
        vec![
            files("ov"),
            ov_copy("e1d2c3b4-a5f6-4e7d-8c9b-0a1b2c3d4e5f", "7"),
        ],
    );
    assert!(
        !with_rule(&report, &st2067_2::PackingListsDisagreeOnAsset).is_empty(),
        "{:#?}",
        all(&report)
    );
}

#[test]
fn packing_lists_of_both_packages_that_disagree_on_an_asset_are_errors() {
    // The original lists the image as 79486353 bytes, hash fL7SnTeN….
    let vf = vf_listing_image("1024", "2jmj7l5rSw0yVb/vlWAYkK/YBwk=");

    // Alone, the version file's own entry is not compared with anything.
    let alone = validate(vf.clone(), vec![]);
    assert!(with_rule(&alone, &st2067_2::PackingListsDisagreeOnAsset).is_empty());

    let report = validate(vf, vec![files("ov")]);
    // Not the on-disk Size/Hash rules: no file was read.
    assert!(with_rule(&report, &st429_8::SizeMismatch).is_empty());
    assert!(with_rule(&report, &st429_8::ChecksumMismatch).is_empty());
    // ST 2067-2:2013 §7.2: the Id uniquely identifies the asset.
    let found = with_rule(&report, &st2067_2::PackingListsDisagreeOnAsset);
    assert_eq!(found.len(), 2, "{:#?}", all(&report));
    assert!(found
        .iter()
        .all(|i| i.code == "ST2067-2:2013:7.2/PackingListsDisagreeOnAsset"));
    assert!(found
        .iter()
        .all(|i| i.severity == imferno_core::diagnostics::Severity::Error));
    let size = found
        .iter()
        .find(|i| i.message.contains("different sizes"))
        .expect("size finding");
    assert!(
        size.message.contains("f5e93462")
            && size.message.contains("9d8c7b6a")
            && size.message.contains("61d91654")
            && size.message.contains("cannot tell which one is wrong"),
        "{}",
        size.message
    );
    let detail = size.full_text();
    assert!(detail.contains(IMAGE) && detail.contains("79486353") && detail.contains("1024"));
    let hash = found
        .iter()
        .find(|i| i.message.contains("different hashes"))
        .expect("hash finding");
    assert!(hash.full_text().contains("fL7SnTeN"));
}

#[test]
fn an_asset_both_packages_list_alike_is_not_reported() {
    let vf = vf_listing_image("79486353", "fL7SnTeNskm71I4otXqr/T0D5LQ=");
    let report = validate(vf, vec![files("ov")]);
    assert!(with_rule(&report, &st2067_2::PackingListsDisagreeOnAsset).is_empty());
    assert!(with_rule(&report, &st2067_2::TrackFileNotInPackage).is_empty());
}

/// The original with its Packing List renamed to `pkl_id` and the image's
/// Size set to `size`: another package holding the same image.
fn ov_copy(pkl_id: &str, size: &str) -> HashMap<String, String> {
    let ov_pkl = "f5e93462-aed2-44ad-a4ba-2adb65823e7c";
    files("ov")
        .into_iter()
        .map(|(name, text)| {
            (
                name.replace(ov_pkl, pkl_id),
                text.replace(ov_pkl, pkl_id)
                    .replace("<Size>79486353</Size>", &format!("<Size>{size}</Size>")),
            )
        })
        .collect()
}

#[test]
fn disagreements_inside_the_original_are_not_the_version_files() {
    let mut ov = files("ov");
    // A second Packing List in the original giving its image another size.
    let pkl2 = ov[OV_PKL]
        .replace(
            "f5e93462-aed2-44ad-a4ba-2adb65823e7c",
            "e1d2c3b4-a5f6-4e7d-8c9b-0a1b2c3d4e5f",
        )
        .replace("<Size>79486353</Size>", "<Size>7</Size>");
    ov.insert("PKL_2.xml".into(), pkl2);
    let am = ov.get_mut("ASSETMAP.xml").unwrap();
    *am = am.replace(
        "  </AssetList>",
        "    <Asset>\n      <Id>urn:uuid:e1d2c3b4-a5f6-4e7d-8c9b-0a1b2c3d4e5f</Id>\n      \
         <PackingList>true</PackingList>\n      <ChunkList><Chunk><Path>PKL_2.xml</Path>\
         </Chunk></ChunkList>\n    </Asset>\n  </AssetList>",
    );
    assert_eq!(parse(ov.clone()).packing_lists.len(), 2);
    let report = validate(files("vf"), vec![ov]);
    assert!(
        with_rule(&report, &st2067_2::PackingListsDisagreeOnAsset).is_empty(),
        "{:#?}",
        all(&report)
    );
}

/// Two packages given with --with that list the Track File the version
/// file uses with different sizes: the version file cannot tell which one
/// holds the right file.
#[test]
fn two_dependencies_that_disagree_on_a_track_file_are_reported() {
    let other = ov_copy("e1d2c3b4-a5f6-4e7d-8c9b-0a1b2c3d4e5f", "7");
    let report = validate(files("vf"), vec![files("ov"), other]);
    let found = with_rule(&report, &st2067_2::PackingListsDisagreeOnAsset);
    assert_eq!(found.len(), 1, "{:#?}", all(&report));
    assert!(found[0].message.contains("different sizes"));
    assert!(found[0].message.contains("f5e93462") && found[0].message.contains("e1d2c3b4"));
    // Under ST 2067-2:2016 a disagreement across Packing Lists is a
    // warning: only uniqueness within one Packing List is a requirement.
    let rule = &st2067_2::PackingListsDisagreeOnAsset;
    assert_eq!(
        rule.entry(st2067_2::St2067_2Edition::V2016)
            .unwrap()
            .default_severity,
        imferno_core::diagnostics::Severity::Warning
    );
    assert_eq!(
        rule.entry(st2067_2::St2067_2Edition::V2013)
            .unwrap()
            .default_severity,
        imferno_core::diagnostics::Severity::Error
    );
    // The same Packing List given twice is one Packing List.
    let report = validate(files("vf"), vec![files("ov"), files("ov")]);
    assert!(with_rule(&report, &st2067_2::PackingListsDisagreeOnAsset).is_empty());
}

/// The original with the image dropped from its Packing List: its Asset Map
/// still locates it, but the package does not hold it.
fn ov_image_only_in_asset_map() -> HashMap<String, String> {
    let mut ov = files("ov");
    let pkl = ov.get_mut(OV_PKL).unwrap();
    let start = pkl
        .find(&format!("    <Asset>\n      <Id>urn:uuid:{IMAGE}"))
        .unwrap();
    let end = start + pkl[start..].find("</Asset>\n").unwrap() + "</Asset>\n".len();
    pkl.replace_range(start..end, "");
    assert!(!pkl.contains(IMAGE));
    ov
}

/// A Track File only in the Asset Map of the package given with --with is
/// not taken from it: it is named as not checked.
#[test]
#[allow(deprecated)]
fn a_track_file_only_in_a_dependencys_asset_map_is_not_checked() {
    let report = validate(files("vf"), vec![ov_image_only_in_asset_map()]);
    assert!(with_rule(&report, &st2067_2::TrackFileNotInPackage).is_empty());
    let notice = with_rule(&report, &imferno::SupplementalTrackFilesNotValidated);
    assert_eq!(notice.len(), 1, "{:#?}", all(&report));
    assert!(notice[0].full_text().contains(IMAGE));
    assert!(
        notice[0].message.contains("Asset Map"),
        "{}",
        notice[0].message
    );
    assert!(!fully_validated_but_for_the_disk(&report));

    // The legacy report counts it as unresolved too.
    let options = ValidationOptions {
        skip_disk_checks: true,
        dependencies: vec![Arc::new(parse(ov_image_only_in_asset_map()))],
        ..Default::default()
    };
    let legacy = imferno_core::package::build_report(&parse(files("vf")), &options, None).unwrap();
    assert!(legacy
        .cpls
        .iter()
        .any(|c| c.unresolved_ancestor_asset_ids.iter().any(|i| i == IMAGE)));
}

/// The version file with its own Spanish audio dropped from its Packing
/// List: its Asset Map still locates it, but the package does not hold it.
fn vf_audio_only_in_asset_map() -> HashMap<String, String> {
    let mut vf = files("vf");
    let pkl = vf.get_mut(VF_PKL).unwrap();
    let start = pkl
        .find(&format!("    <Asset>\n      <Id>urn:uuid:{SPANISH_AUDIO}"))
        .unwrap();
    let end = start + pkl[start..].find("</Asset>\n").unwrap() + "</Asset>\n".len();
    pkl.replace_range(start..end, "");
    assert!(!pkl.contains(SPANISH_AUDIO));
    assert!(vf["ASSETMAP.xml"].contains(SPANISH_AUDIO));
    vf
}

/// A Track File only in this package's own Asset Map, in none of its
/// Packing Lists, is not part of the package and its file is not read: it
/// is named as not checked, alone and with the original.
#[test]
fn a_track_file_only_in_this_packages_asset_map_is_not_checked() {
    for with in [vec![], vec![files("ov")]] {
        let report = validate(vf_audio_only_in_asset_map(), with);
        let notice: Vec<&ValidationIssue> =
            with_rule(&report, &imferno::SupplementalTrackFilesNotValidated)
                .into_iter()
                .filter(|i| i.full_text().contains(SPANISH_AUDIO))
                .collect();
        assert_eq!(notice.len(), 1, "{:#?}", all(&report));
        assert!(
            notice[0].message.contains("Asset Map"),
            "{}",
            notice[0].message
        );
        assert!(!fully_validated_but_for_the_disk(&report));
    }
}

/// This package first, then each --with in order: the first package whose
/// Packing List lists the Track File is used.
#[test]
#[allow(deprecated)]
fn the_first_dependency_whose_packing_list_lists_it_is_used() {
    let report = validate(files("vf"), vec![ov_image_only_in_asset_map(), files("ov")]);
    assert!(
        with_rule(&report, &imferno::SupplementalTrackFilesNotValidated).is_empty(),
        "{:#?}",
        all(&report)
    );
    assert!(
        fully_validated_but_for_the_disk(&report),
        "{:#?}",
        all(&report)
    );
    let options = ValidationOptions {
        skip_disk_checks: true,
        dependencies: vec![
            Arc::new(parse(ov_image_only_in_asset_map())),
            Arc::new(parse(files("ov"))),
        ],
        ..Default::default()
    };
    let legacy = imferno_core::package::build_report(&parse(files("vf")), &options, None).unwrap();
    assert!(legacy
        .cpls
        .iter()
        .all(|c| c.unresolved_ancestor_asset_ids.is_empty()));
}

/// Copy the XML of fixture `name` into `dir`.
fn copy_fixture(name: &str, dir: &Path) {
    for entry in std::fs::read_dir(fixture(name)).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, dir.join(path.file_name().unwrap())).unwrap();
    }
}

/// A track file of the original whose own package Id differs from the
/// TrackFileId the version file's CPL uses: reported in the version file's
/// report (ST 2067-2 §6.5); the original's own Packing List mismatch is not.
#[test]
fn track_files_of_the_original_are_checked_against_the_version_files_cpl() {
    let ov = tempfile::TempDir::new().unwrap();
    let vf = tempfile::TempDir::new().unwrap();
    copy_fixture("ov", ov.path());
    copy_fixture("vf", vf.path());
    // A tracked MXF whose Top-level File Package UID has material number
    // 2d74e41a-…, not the image Id 61d91654-….
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mxf/audio1.mxf"),
        ov.path().join("image.mxf"),
    )
    .unwrap();
    let options = ValidationOptions {
        skip_hashes: true,
        dependencies: vec![Arc::new(parse(read_dir(ov.path()).unwrap()))],
        ..Default::default()
    };
    let report = parse(read_dir(vf.path()).unwrap()).validate(&options);
    let mismatch = with_rule(&report, &st2067_2::TrackFileIdPackageUidMismatch);
    assert_eq!(mismatch.len(), 1, "{:#?}", all(&report));
    assert_eq!(
        mismatch[0].code,
        "ST2067-2:2013:6.5/TrackFileIdPackageUidMismatch"
    );
    assert!(mismatch[0].full_text().contains("2d74e41a"));
    assert!(with_rule(&report, &st2067_2::AssetIdPackageUidMismatch).is_empty());
    assert!(with_rule(&report, &imferno::SupplementalTrackFilesNotValidated).is_empty());

    // The original's file gone: named as not checked.
    std::fs::remove_file(ov.path().join("image.mxf")).unwrap();
    let report = parse(read_dir(vf.path()).unwrap()).validate(&options);
    assert!(with_rule(&report, &st2067_2::TrackFileIdPackageUidMismatch).is_empty());
    let notice = with_rule(&report, &imferno::SupplementalTrackFilesNotValidated);
    assert_eq!(notice.len(), 1, "{:#?}", all(&report));
    assert!(
        notice[0].message.contains("could not be read"),
        "{}",
        notice[0].message
    );
    assert!(!report.is_fully_validated);
}

#[test]
fn bindings_take_the_dependencies_as_directories_or_file_maps() {
    use imferno_core::package::{parse_binding_options, OptionScope};
    let dir = fixture("ov").to_string_lossy().into_owned();
    let map = serde_json::to_value(files("ov")).unwrap();
    let options = parse_binding_options(
        Some(&serde_json::json!({ "with": [dir, map] })),
        OptionScope::Path,
    )
    .unwrap();
    assert_eq!(options.dependencies.len(), 2);
    let options = parse_binding_options(
        Some(&serde_json::json!({ "with": [files("ov")] })),
        OptionScope::InMemory,
    )
    .unwrap();
    assert_eq!(options.dependencies.len(), 1);
    for bad in [
        serde_json::json!({ "with": "ov" }),
        serde_json::json!({ "with": [1] }),
        serde_json::json!({ "with": ["/no/such/package"] }),
        serde_json::json!({ "with": [{ "ASSETMAP.xml": 1 }] }),
    ] {
        let err = parse_binding_options(Some(&bad), OptionScope::Path).unwrap_err();
        assert!(err.contains("`with`"), "{err}");
    }
}

/// The new and changed findings read as one short plain sentence.
#[test]
fn messages_are_short_plain_sentences() {
    let mut vf = vf_listing_image("1024", "2jmj7l5rSw0yVb/vlWAYkK/YBwk=");
    let cpl = vf.get_mut(VF_CPL).unwrap();
    *cpl = cpl.replace(
        "3e5f7a9b-1c2d-4e6f-8a0b-2c4d6e8f0a1b",
        "0f0f0f0f-1111-4222-8333-444444444444",
    );
    for report in [
        validate(vf.clone(), vec![]),
        validate(vf, vec![files("ov")]),
    ] {
        for issue in all(&report) {
            let problems = imferno_core::diagnostics::message_problems(&issue.message);
            assert!(
                problems.is_empty(),
                "{}: {} {problems:?}",
                issue.code,
                issue.message
            );
        }
    }
}
