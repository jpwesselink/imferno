//! Local-filesystem implementation of the [`Storage`](super::Storage) trait.

use super::{Entry, Scheme, Storage, StorageError, StorageUri};
use std::io::Read;
use std::path::Path;

/// Largest XML document read into memory: package XML documents are far
/// smaller; a larger file is not one.
pub(crate) const MAX_XML_LEN: u64 = 64 * 1024 * 1024;

/// Open `path` for reading, only if it is a regular file.
///
/// A package is untrusted input: a FIFO at an asset's path would block
/// `open(2)` forever, and a device would never end. On unix the file is
/// opened with `O_NONBLOCK` (so opening a FIFO returns at once; the flag has
/// no effect on reads of a regular file) and `O_NOCTTY` (a terminal device
/// never becomes the controlling terminal), and then checked with `fstat`,
/// so the check holds for the file actually opened, not for one swapped in
/// between a check and the open. Elsewhere the path is checked before it
/// is opened.
pub(crate) fn open_regular_file(path: &Path) -> std::io::Result<std::fs::File> {
    open_regular(path, false)
}

/// [`open_regular_file`], and on unix not through a symbolic link in the
/// last path component (`O_NOFOLLOW`): the open fails instead.
pub(crate) fn open_regular_file_nofollow(path: &Path) -> std::io::Result<std::fs::File> {
    open_regular(path, true)
}

fn open_regular(path: &Path, nofollow: bool) -> std::io::Result<std::fs::File> {
    let not_regular = || {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a regular file (a FIFO, device or directory is not read)",
        )
    };
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let nofollow = if nofollow { libc::O_NOFOLLOW } else { 0 };
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY | nofollow);
    }
    #[cfg(not(unix))]
    {
        let meta = if nofollow {
            std::fs::symlink_metadata(path)?
        } else {
            std::fs::metadata(path)?
        };
        if !meta.is_file() {
            return Err(not_regular());
        }
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(not_regular());
    }
    Ok(file)
}

/// Read the opened regular `file`, at most `max` bytes of it: the limit
/// holds while reading, so a file that grows after it was opened cannot
/// exhaust memory. `Ok(None)` when the file is larger than `max`.
fn read_open_file(file: std::fs::File, max: u64) -> std::io::Result<Option<Vec<u8>>> {
    if file.metadata()?.len() > max {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= max).then_some(bytes))
}

/// Storage backend reading from the local filesystem.
///
/// `Entry::uri` produced by this backend is a bare absolute path (no
/// `file://` prefix), which preserves backward compatibility with the
/// keys returned by [`crate::package::read_dir`]. `StorageUri::parse`
/// recognizes bare paths and treats them as `file://` URIs.
#[derive(Debug, Default, Clone)]
pub struct FsStorage;

impl FsStorage {
    pub fn new() -> Self {
        Self
    }
}

impl Storage for FsStorage {
    fn list(&self, uri: &StorageUri) -> Result<Vec<Entry>, StorageError> {
        if uri.scheme != Scheme::File {
            return Err(StorageError::UnsupportedScheme(format!("{:?}", uri.scheme)));
        }
        let path = Path::new(&uri.path);
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());

        let mut entries = Vec::new();
        for entry in std::fs::read_dir(&canonical)? {
            let entry = entry?;
            let p = entry.path();
            let metadata = entry.metadata()?;
            entries.push(Entry {
                uri: p.display().to_string(),
                size: metadata.len(),
                is_file: metadata.is_file(),
            });
        }
        Ok(entries)
    }

    fn read_to_string(&self, uri: &StorageUri) -> Result<String, StorageError> {
        if uri.scheme != Scheme::File {
            return Err(StorageError::UnsupportedScheme(format!("{:?}", uri.scheme)));
        }
        // Not through a symbolic link: `list` reports a link as no file
        // (lstat), and a file swapped for a link between the listing and
        // this read is refused here rather than followed out of the
        // package directory.
        let file = open_regular_file_nofollow(Path::new(&uri.path))?;
        let bytes = read_open_file(file, MAX_XML_LEN)?.ok_or_else(|| {
            StorageError::Backend(format!(
                "larger than {MAX_XML_LEN} bytes, not an XML document: {}",
                uri.path
            ))
        })?;
        String::from_utf8(bytes)
            .map_err(|_| StorageError::Backend(format!("non-UTF-8 contents: {}", uri.path)))
    }
}
