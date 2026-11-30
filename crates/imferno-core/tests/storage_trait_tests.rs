//! Integration tests for the Storage trait against built-in backends.

use imferno_core::storage::{fs::FsStorage, Storage, StorageUri};
use std::fs;
use tempfile::TempDir;

fn make_fixture() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("ASSETMAP.xml"), "<assetmap/>").unwrap();
    fs::write(dir.path().join("CPL_test.xml"), "<cpl/>").unwrap();
    // 0xFF 0xFE 0xFD is not a valid UTF-8 sequence
    fs::write(dir.path().join("data.bin"), [0xFFu8, 0xFE, 0xFD]).unwrap();
    dir
}

#[test]
fn fs_list_returns_all_entries() {
    let dir = make_fixture();
    let storage = FsStorage::new();
    let uri = StorageUri::parse(dir.path().to_str().unwrap()).unwrap();

    let entries = storage.list(&uri).unwrap();
    assert_eq!(entries.len(), 3);
    assert!(entries.iter().all(|e| e.is_file));
}

#[test]
fn fs_read_to_string_returns_xml_content() {
    let dir = make_fixture();
    let storage = FsStorage::new();
    let cpl_uri_str = format!("file://{}", dir.path().join("CPL_test.xml").display());
    let uri = StorageUri::parse(&cpl_uri_str).unwrap();

    let content = storage.read_to_string(&uri).unwrap();
    assert_eq!(content, "<cpl/>");
}

#[test]
fn fs_read_to_string_errors_on_non_utf8() {
    let dir = make_fixture();
    let storage = FsStorage::new();
    let bin_uri_str = format!("file://{}", dir.path().join("data.bin").display());
    let uri = StorageUri::parse(&bin_uri_str).unwrap();

    assert!(storage.read_to_string(&uri).is_err());
}

/// A top-level XML file swapped for a symbolic link out of the package
/// between the listing and the read is not followed: `list` reports a link
/// as no file, and `read_to_string` refuses one (O_NOFOLLOW).
#[cfg(unix)]
#[test]
fn fs_read_to_string_does_not_follow_a_swapped_in_symlink() {
    let dir = make_fixture();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.xml"), "<secret/>").unwrap();
    let storage = FsStorage::new();
    let uri = StorageUri::parse(dir.path().to_str().unwrap()).unwrap();
    let listed = storage
        .list(&uri)
        .unwrap()
        .into_iter()
        .find(|e| e.uri.ends_with("CPL_test.xml"))
        .unwrap();
    // Swap the listed file for a link to a file outside the directory.
    let cpl = dir.path().join("CPL_test.xml");
    fs::remove_file(&cpl).unwrap();
    std::os::unix::fs::symlink(outside.path().join("secret.xml"), &cpl).unwrap();
    let read = storage.read_to_string(&StorageUri::parse(&listed.uri).unwrap());
    assert!(read.is_err(), "followed the link: {read:?}");
}
