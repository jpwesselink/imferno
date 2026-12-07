//! `imferno validate <file>`: one XML document validated on its own, its
//! type told from the root element or given with `--as`.

use std::process::{Command, Output};

const MERIDIAN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-data/MERIDIAN_161006"
);
const SCM_IMP: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-data/SCM/SidecarIMP"
);

/// The documents of the sample packages: (file, `--as` type, the CLI's
/// exit status without `--require-full-validation`).
fn documents() -> Vec<(String, &'static str, i32)> {
    vec![
        (format!("{MERIDIAN}/ASSETMAP.xml"), "assetmap", 0),
        (
            format!("{MERIDIAN}/PKL_f5e93462-aed2-44ad-a4ba-2adb65823e7c.xml"),
            "pkl",
            0,
        ),
        // The MERIDIAN CPL has errors of its own (ContentKind, ...).
        (
            format!("{MERIDIAN}/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml"),
            "cpl",
            1,
        ),
        (format!("{MERIDIAN}/VOLINDEX.xml"), "volindex", 0),
        (
            format!("{MERIDIAN}/OPL_8cf83c32-4949-4f00-b081-01e12b18932f.xml"),
            "opl",
            0,
        ),
        (
            format!("{SCM_IMP}/SCM_a0000000-0000-4000-8000-000000000004.xml"),
            "scm",
            0,
        ),
    ]
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_imferno"))
        .args(args)
        .output()
        .expect("run imferno")
}

fn json(out: &Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}); stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// Every finding code of a `--format json` result.
fn codes(result: &serde_json::Value) -> Vec<String> {
    ["critical", "errors", "warnings", "info"]
        .iter()
        .flat_map(|k| {
            result["validation"][k]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .map(|i| i["code"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// Findings that need the rest of the package, or report documents that
/// are not there: never in the result of one document.
const PACKAGE_ONLY: &[&str] = &[
    "NoPackingList",
    "AssetMapHasNoPackingList",
    "PklIdNotInAssetMap",
    "UnresolvedUuid",
    "NotInAssetMap",
    "FileNotFound",
    "PackingListMissing",
    "VolindexMissing",
    "CplNotFound",
    "TrackFileNotInPackage",
    "SupplementalTrackFilesNotValidated",
    "UnreferencedAsset",
    "DiskChecksNotRun",
];

fn check_document(out: &Output, file: &str, kind: &str, status: i32) {
    assert_eq!(
        out.status.code(),
        Some(status),
        "{file}: stderr {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result = json(out);
    let name = std::path::Path::new(file)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(result["document"]["kind"], kind, "{file}");
    assert_eq!(result["document"]["name"], name, "{file}");
    assert_eq!(result["validation"]["is_fully_validated"], false, "{file}");
    let codes = codes(&result);
    assert!(
        codes
            .iter()
            .any(|c| c == "IMFERNO:Package/PackageChecksNotRun"),
        "{file}: {codes:?}"
    );
    for c in &codes {
        assert!(
            !PACKAGE_ONLY.iter().any(|p| c.ends_with(&format!("/{p}"))),
            "{file}: package finding {c}"
        );
    }
}

#[test]
fn each_document_type_is_told_from_its_root_element() {
    for (file, kind, status) in documents() {
        let out = run(&["validate", &file, "--format", "json"]);
        check_document(&out, &file, kind, status);
    }
}

#[test]
fn each_document_type_can_be_named_with_as() {
    for (file, kind, status) in documents() {
        let out = run(&["validate", &file, "--as", kind, "--format", "json"]);
        check_document(&out, &file, kind, status);
    }
}

/// The notice clears is_fully_validated, so a document with no errors
/// exits 4 with --require-full-validation, as DiskChecksNotRun does.
#[test]
fn a_document_alone_is_not_fully_validated() {
    let file = format!("{MERIDIAN}/ASSETMAP.xml");
    let out = run(&["validate", &file, "--require-full-validation"]);
    assert_eq!(out.status.code(), Some(4));
    let out = run(&["validate", &file]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Asset Map ASSETMAP.xml (validated on its own)"),
        "{stdout}"
    );
    assert!(stdout.contains("valid, not fully validated"), "{stdout}");
}

/// The `DocumentTypeMismatch` finding of a result, if any.
fn mismatch(result: &serde_json::Value) -> Option<serde_json::Value> {
    result["validation"]["errors"]
        .as_array()?
        .iter()
        .find(|i| i["code"] == "IMFERNO:Package/DocumentTypeMismatch")
        .cloned()
}

/// `--as` naming another type than the root element: validated as that
/// type, with a finding that says what the file is (not exit 2).
#[test]
fn as_that_does_not_match_the_root_element_validates_as_that_type() {
    let pkl = format!("{MERIDIAN}/PKL_f5e93462-aed2-44ad-a4ba-2adb65823e7c.xml");
    let out = run(&["validate", &pkl, "--as", "cpl", "--format", "json"]);
    assert_eq!(out.status.code(), Some(1));
    let result = json(&out);
    assert_eq!(result["document"]["kind"], "cpl");
    let m = mismatch(&result).expect("a DocumentTypeMismatch finding");
    assert_eq!(
        m["message"],
        "'PKL_f5e93462-aed2-44ad-a4ba-2adb65823e7c.xml' is a Packing List, not a Composition \
         Playlist."
    );
    assert!(m["detail"]
        .as_str()
        .unwrap()
        .starts_with("Its root element is PackingList"));
    // Read as a CPL: the CPL reader says it is none.
    assert!(
        codes(&result)
            .iter()
            .any(|c| c.ends_with("/NotImfCompositionPlaylist")),
        "{:?}",
        codes(&result)
    );
}

/// A CPL whose root element is misnamed (`Composition`), as some tools
/// write it: detection does not know it, `--as cpl` validates it, and the
/// CPL schema and checks report what is wrong.
#[test]
fn as_cpl_validates_a_cpl_with_a_misnamed_root_element() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-data/BadXML/CPL_67be5fc8-87f1-4172-8d52-819ca14c7a20.xml"
    );
    let out = run(&["validate", file]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--as"));

    let out = run(&["validate", file, "--as", "cpl", "--format", "json"]);
    assert_eq!(out.status.code(), Some(1));
    let result = json(&out);
    let m = mismatch(&result).expect("a DocumentTypeMismatch finding");
    assert_eq!(
        m["message"],
        "'CPL_67be5fc8-87f1-4172-8d52-819ca14c7a20.xml' is not a Composition Playlist."
    );
    assert!(m["detail"]
        .as_str()
        .unwrap()
        .starts_with("Its root element is Composition"));
    let codes = codes(&result);
    // The CPL schema: no declaration for the root element.
    assert!(codes.iter().any(|c| c.starts_with("XSD:CPL-")), "{codes:?}");
    // The CPL was read: its own checks ran.
    assert!(
        codes.iter().any(|c| c.starts_with("ST2067-2:")),
        "{codes:?}"
    );
    assert!(codes
        .iter()
        .any(|c| c == "IMFERNO:Package/PackageChecksNotRun"));
}

#[test]
fn unknown_root_element_exits_2_with_a_hint() {
    let dir = tempfile::TempDir::new().unwrap();
    let file = dir.path().join("KDM.xml");
    std::fs::write(&file, "<?xml version=\"1.0\"?><DCinemaSecurityMessage/>").unwrap();
    let out = run(&["validate", file.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("its root element is DCinemaSecurityMessage") && stderr.contains("--as"),
        "{stderr}"
    );
    // Named, it is validated as that type, and is not one.
    let out = run(&[
        "validate",
        file.to_str().unwrap(),
        "--as",
        "cpl",
        "--format",
        "json",
    ]);
    assert_eq!(out.status.code(), Some(1));
    let result = json(&out);
    let m = mismatch(&result).expect("a DocumentTypeMismatch finding");
    assert_eq!(m["message"], "'KDM.xml' is not a Composition Playlist.");
}

#[test]
fn a_file_that_is_no_xml_document_exits_2() {
    let dir = tempfile::TempDir::new().unwrap();
    let binary = dir.path().join("video.mxf");
    std::fs::write(&binary, [0x06u8, 0x0e, 0x2b, 0x34, 0xff, 0xfe, 0x00, 0x80]).unwrap();
    let text = dir.path().join("notes.txt");
    std::fs::write(&text, "just text").unwrap();
    let utf16 = dir.path().join("CPL.xml");
    let mut bytes = vec![0xff, 0xfe];
    for u in "<CompositionPlaylist/>".encode_utf16() {
        bytes.extend(u.to_le_bytes());
    }
    std::fs::write(&utf16, bytes).unwrap();
    // UTF-16 without a byte order mark: its bytes are valid UTF-8, with
    // NULs.
    let utf16_no_bom = dir.path().join("PKL.xml");
    let bytes: Vec<u8> = "<?xml version=\"1.0\" encoding=\"UTF-16\"?><PackingList/>"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    std::fs::write(&utf16_no_bom, bytes).unwrap();
    for (file, says) in [
        (&binary, "is not an XML document"),
        (&text, "it is not an XML document"),
        (&utf16, "is not encoded in UTF-8"),
        (&utf16_no_bom, "is not encoded in UTF-8"),
    ] {
        let out = run(&["validate", file.to_str().unwrap()]);
        assert_eq!(out.status.code(), Some(2), "{}", file.display());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(says), "{}: {stderr}", file.display());
    }
}

/// A directory is a package, as before; `--as package` says so explicitly.
#[test]
fn a_directory_is_still_a_package() {
    let plain = run(&["validate", MERIDIAN, "--skip-hashes", "--format", "json"]);
    let named = run(&[
        "validate",
        MERIDIAN,
        "--as",
        "package",
        "--skip-hashes",
        "--format",
        "json",
    ]);
    assert_eq!(plain.status.code(), named.status.code());
    let (plain, named) = (json(&plain), json(&named));
    assert!(plain.get("document").is_none());
    assert!(named.get("document").is_none());
    assert!(!codes(&plain)
        .iter()
        .any(|c| c == "IMFERNO:Package/PackageChecksNotRun"));
    assert_eq!(codes(&plain), codes(&named));
}

#[test]
fn as_must_fit_the_path() {
    let out = run(&["validate", MERIDIAN, "--as", "cpl"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("is not a file"));
    let file = format!("{MERIDIAN}/ASSETMAP.xml");
    let out = run(&["validate", &file, "--as", "package"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("is a file"));
    let out = run(&["validate", &file, "--with", MERIDIAN]);
    assert_eq!(out.status.code(), Some(2));
}

/// A URI is validated as a package: one that names a file, or with a
/// document type, says to give the document as a local path.
#[test]
fn a_uri_is_a_package() {
    let uri = format!("file://{MERIDIAN}/ASSETMAP.xml");
    for args in [
        vec!["validate", uri.as_str()],
        vec!["validate", uri.as_str(), "--as", "assetmap"],
    ] {
        let out = run(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("a URI is validated as a package")
                && stderr.contains("but it names a file")
                && stderr.contains("give its local path (")
                && stderr.contains("/MERIDIAN_161006/ASSETMAP.xml) instead of a URI"),
            "{args:?}: {stderr}"
        );
    }
    let dir = format!("file://{MERIDIAN}");
    let out = run(&["validate", &dir, "--as", "cpl"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("a URI is validated as a package")
            && stderr.contains("give the local path of the document"),
        "{stderr}"
    );
}

/// Every output format works on one document.
#[test]
fn every_format_works_on_a_document() {
    let file = format!("{MERIDIAN}/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml");
    for format in ["summary", "markdown", "csv", "json", "sarif"] {
        let out = run(&["validate", &file, "--format", format]);
        assert_eq!(out.status.code(), Some(1), "{format}");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.contains("PackageChecksNotRun"), "{format}: {stdout}");
    }
    let out = run(&["validate", &file, "--format", "markdown"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.starts_with("# IMF Document Validation Report"),
        "{stdout}"
    );
}
