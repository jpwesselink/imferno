//! Validating a package folder through random access to its files
//! ([`imferno_core::storage::package_files`]), the way the browser reads a
//! dropped folder: every file of the folder becomes a package file, and
//! nothing else is read from disk.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use imferno_core::package::{read_dir, Imferno, ValidationOptions};
use imferno_core::storage::package_files::{
    with_package_files, PackageFiles, RandomAccessFile, ReadLimits, ReadStats,
};
use imferno_core::ValidationReport;

/// A file on disk read by random access.
struct DiskFile {
    file: Mutex<std::fs::File>,
    len: u64,
}

impl RandomAccessFile for DiskFile {
    fn len(&self) -> u64 {
        self.len
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut f = self.file.lock().expect("file lock");
        f.seek(SeekFrom::Start(offset))?;
        let mut got = 0;
        while got < buf.len() {
            match f.read(&mut buf[got..])? {
                0 => break,
                n => got += n,
            }
        }
        Ok(got)
    }
}

/// Every regular file under `dir`.
fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() {
            files_under(&e.path(), out);
        } else if t.is_file() {
            out.push(e.path());
        }
    }
}

/// The package files of the folder `dir` (canonical).
pub fn package_files(dir: &Path) -> PackageFiles {
    package_files_limited(dir, ReadLimits::default())
}

/// [`package_files`] with the read limits `limits` per file.
pub fn package_files_limited(dir: &Path, limits: ReadLimits) -> PackageFiles {
    let mut paths = Vec::new();
    files_under(dir, &mut paths);
    let mut files = PackageFiles::new().with_limits(limits);
    for path in paths {
        let Ok(file) = std::fs::File::open(&path) else {
            continue;
        };
        let len = file.metadata().map_or(0, |m| m.len());
        files.insert(
            path,
            Box::new(DiskFile {
                file: Mutex::new(file),
                len,
            }),
        );
    }
    files
}

/// Validate the package folder `dir` through random access to its files:
/// the report, and what was read of each file. `None` when the package
/// does not parse.
pub fn validate_random_access(
    dir: &Path,
    options: &ValidationOptions,
) -> (Option<ValidationReport>, Vec<(PathBuf, ReadStats)>) {
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let xml = read_dir(&dir).unwrap_or_default();
    with_package_files(package_files(&dir), || {
        Imferno::parse(xml).ok().map(|p| p.validate(options))
    })
}

/// [`validate_random_access`] with the package files given.
pub fn validate_with_files(
    dir: &Path,
    files: PackageFiles,
    options: &ValidationOptions,
) -> (Option<ValidationReport>, Vec<(PathBuf, ReadStats)>) {
    let xml = read_dir(dir).unwrap_or_default();
    with_package_files(files, || {
        Imferno::parse(xml).ok().map(|p| p.validate(options))
    })
}
