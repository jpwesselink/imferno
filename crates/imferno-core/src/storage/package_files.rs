//! The files of a package that is not on a local disk, read by random
//! access: a browser's `File` objects, read a slice at a time. While a set
//! of [`PackageFiles`] is in scope ([`with_package_files`]), every read the
//! validator makes of a package file (presence, size, hashes, the MXF
//! checks, folder listings) goes to it instead of the filesystem, so the
//! disk pass runs where there is no disk.
//!
//! Reads are bounded: the MXF checks read a file through a cache that
//! fetches small ranges (growing while the reads run on), and each file
//! gives at most [`MAX_BYTES_PER_FILE`] bytes in at most
//! [`MAX_READS_PER_FILE`] fetches to them; past that a read fails and the
//! file is reported (`EssenceChecksNotRun`). Only hashing streams a whole
//! file, in chunks, outside these limits.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A file read by random access.
pub trait RandomAccessFile {
    /// The size of the file in bytes.
    fn len(&self) -> u64;
    /// Whether the file is empty.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Read the bytes at `offset` into `buf`: `buf.len()` of them, fewer
    /// only at the end of the file.
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize>;
}

/// The most bytes the MXF checks fetch from one file.
pub const MAX_BYTES_PER_FILE: u64 = 64 * 1024 * 1024;
/// The most fetches the MXF checks make of one file.
pub const MAX_READS_PER_FILE: u64 = 10_000;
/// A fetch after a seek elsewhere.
const FIRST_FETCH: u64 = 4096;
/// The largest fetch: fetches that continue the previous one double up to it.
const MAX_FETCH: u64 = 1024 * 1024;
/// The largest chunk one streamed read (hashing) asks for.
const MAX_STREAM_READ: usize = 4 * 1024 * 1024;

/// What was read of one file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReadStats {
    /// Bytes fetched for the checks (not counting hashing).
    pub bytes: u64,
    /// Fetches for the checks.
    pub reads: u64,
    /// Bytes streamed for hashing.
    pub streamed: u64,
    /// A check wanted more than the limits allow.
    pub limited: bool,
}

struct Cache {
    /// Fetched ranges by start offset; they do not overlap.
    runs: BTreeMap<u64, Vec<u8>>,
    /// Where the last fetch ended, and its size.
    last_end: u64,
    last_len: u64,
    stats: ReadStats,
}

/// The error of a read past the limits of a file: what the checks found in
/// that file is then incomplete, so its findings are not reported (only
/// `EssenceChecksNotRun`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLimitReached {
    /// The limits that were reached.
    pub limits: ReadLimits,
}

impl std::fmt::Display for ReadLimitReached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "read limit: more than {} MiB or {} reads of this file",
            self.limits.bytes >> 20,
            self.limits.reads
        )
    }
}

impl std::error::Error for ReadLimitReached {}

/// The error of a read, through [`PackageFile::fetched_only`], of bytes the
/// checks did not fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotFetched;

impl std::fmt::Display for NotFetched {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not read by the checks")
    }
}

impl std::error::Error for NotFetched {}

/// Whether `e` is (or wraps) a [`NotFetched`].
pub fn is_not_fetched(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|inner| inner.is::<NotFetched>())
}

/// Whether `e` is (or wraps) a [`ReadLimitReached`].
pub fn is_read_limit(e: &io::Error) -> bool {
    e.get_ref()
        .is_some_and(|inner| inner.is::<ReadLimitReached>())
}

/// What the MXF checks may read of one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLimits {
    /// The most bytes fetched.
    pub bytes: u64,
    /// The most fetches.
    pub reads: u64,
}

impl Default for ReadLimits {
    fn default() -> Self {
        Self {
            bytes: MAX_BYTES_PER_FILE,
            reads: MAX_READS_PER_FILE,
        }
    }
}

struct Entry {
    file: Box<dyn RandomAccessFile>,
    cache: RefCell<Cache>,
    limits: ReadLimits,
}

impl Entry {
    fn limit_error(&self) -> io::Error {
        io::Error::other(ReadLimitReached {
            limits: self.limits,
        })
    }

    /// Read at `pos` for the checks: from the cache, else one bounded fetch.
    fn read_cached(&self, pos: u64, buf: &mut [u8]) -> io::Result<usize> {
        let len = self.file.len();
        if buf.is_empty() || pos >= len {
            return Ok(0);
        }
        let want = (buf.len() as u64).min(len - pos);
        let mut c = self.cache.borrow_mut();
        if let Some((start, run)) = c.runs.range(..=pos).next_back() {
            let end = start + run.len() as u64;
            if pos < end {
                let n = want.min(end - pos) as usize;
                let at = (pos - start) as usize;
                buf[..n].copy_from_slice(&run[at..at + n]);
                return Ok(n);
            }
        }
        if c.stats.limited
            || c.stats.reads >= self.limits.reads
            || c.stats.bytes >= self.limits.bytes
        {
            c.stats.limited = true;
            return Err(self.limit_error());
        }
        let size = if pos == c.last_end && c.last_len > 0 {
            (c.last_len * 2).min(MAX_FETCH)
        } else {
            FIRST_FETCH
        }
        .max(want.min(MAX_FETCH));
        let next_run = c.runs.range(pos + 1..).next().map_or(len, |(s, _)| *s);
        let end = pos
            .saturating_add(size)
            .min(next_run)
            .min(len)
            .min(pos + (self.limits.bytes - c.stats.bytes));
        let mut data = vec![0u8; (end - pos) as usize];
        let mut got = 0;
        while got < data.len() {
            match self.file.read_at(pos + got as u64, &mut data[got..])? {
                0 => break,
                n => got += n,
            }
        }
        data.truncate(got);
        c.stats.reads += 1;
        c.stats.bytes += got as u64;
        if got == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "the file ended before its size",
            ));
        }
        c.last_end = pos + got as u64;
        c.last_len = got as u64;
        let n = (want as usize).min(got);
        buf[..n].copy_from_slice(&data[..n]);
        c.runs.insert(pos, data);
        Ok(n)
    }

    /// Read at `pos` from what the checks fetched only: [`NotFetched`] for
    /// bytes they did not fetch.
    fn read_fetched(&self, pos: u64, buf: &mut [u8]) -> io::Result<usize> {
        let len = self.file.len();
        if buf.is_empty() || pos >= len {
            return Ok(0);
        }
        let want = (buf.len() as u64).min(len - pos);
        let c = self.cache.borrow();
        if let Some((start, run)) = c.runs.range(..=pos).next_back() {
            let end = start + run.len() as u64;
            if pos < end {
                let n = want.min(end - pos) as usize;
                let at = (pos - start) as usize;
                buf[..n].copy_from_slice(&run[at..at + n]);
                return Ok(n);
            }
        }
        Err(io::Error::other(NotFetched))
    }

    /// Read at `pos` for hashing: straight from the file, not cached.
    fn read_streamed(&self, pos: u64, buf: &mut [u8]) -> io::Result<usize> {
        let len = self.file.len();
        if buf.is_empty() || pos >= len {
            return Ok(0);
        }
        let n = buf.len().min(MAX_STREAM_READ).min((len - pos) as usize);
        let got = self.file.read_at(pos, &mut buf[..n])?;
        self.cache.borrow_mut().stats.streamed += got as u64;
        Ok(got)
    }
}

/// The files of a package, by path: the absolute paths the validator uses
/// for them (the keys of the XML file map name the same files).
#[derive(Default)]
pub struct PackageFiles {
    files: HashMap<PathBuf, Rc<Entry>>,
    /// Each folder, with the names in it.
    dirs: HashMap<PathBuf, BTreeSet<String>>,
    /// What the checks may read of each file.
    limits: ReadLimits,
}

impl PackageFiles {
    pub fn new() -> Self {
        Self::default()
    }

    /// With other read limits per file than [`MAX_BYTES_PER_FILE`] and
    /// [`MAX_READS_PER_FILE`] (for the files inserted after this).
    pub fn with_limits(mut self, limits: ReadLimits) -> Self {
        self.limits = limits;
        self
    }

    /// Add the file at `path` (absolute: `/package/video.mxf`).
    pub fn insert(&mut self, path: impl Into<PathBuf>, file: Box<dyn RandomAccessFile>) {
        let path = path.into();
        let mut child: &Path = &path;
        while let Some(d) = child.parent() {
            let new = !self.dirs.contains_key(d);
            if let Some(name) = child.file_name() {
                self.dirs
                    .entry(d.to_path_buf())
                    .or_default()
                    .insert(name.to_string_lossy().into_owned());
            }
            if !new {
                break;
            }
            child = d;
        }
        self.files.insert(
            path,
            Rc::new(Entry {
                file,
                cache: RefCell::new(Cache {
                    runs: BTreeMap::new(),
                    last_end: 0,
                    last_len: 0,
                    stats: ReadStats::default(),
                }),
                limits: self.limits,
            }),
        );
    }

    /// What was read of each file, by path.
    pub fn stats(&self) -> Vec<(PathBuf, ReadStats)> {
        let mut v: Vec<_> = self
            .files
            .iter()
            .map(|(p, e)| (p.clone(), e.cache.borrow().stats))
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }
}

thread_local! {
    static ACTIVE: RefCell<Option<Rc<PackageFiles>>> = const { RefCell::new(None) };
}

/// Run `f` with `files` as the package files: every package file the
/// validator reads on this thread in `f` comes from them, none from disk.
/// Returns what `f` returns and what was read of each file.
pub fn with_package_files<T>(
    files: PackageFiles,
    f: impl FnOnce() -> T,
) -> (T, Vec<(PathBuf, ReadStats)>) {
    struct Restore(Option<Rc<PackageFiles>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE.with(|a| *a.borrow_mut() = self.0.take());
        }
    }
    let files = Rc::new(files);
    let previous = ACTIVE.with(|a| a.borrow_mut().replace(files.clone()));
    let _restore = Restore(previous);
    let out = f();
    (out, files.stats())
}

fn active() -> Option<Rc<PackageFiles>> {
    ACTIVE.with(|a| a.borrow().clone())
}

/// The longest path looked up, as a filesystem refuses longer ones: a path
/// of thousands of folders is not hashed again for each of them.
const MAX_PATH_LEN: usize = 4096;

fn too_long(path: &Path) -> bool {
    path.as_os_str().len() > MAX_PATH_LEN
}

/// Whether package files are in scope ([`with_package_files`]).
pub(crate) fn is_active() -> bool {
    ACTIVE.with(|a| a.borrow().is_some())
}

/// Whether there is no filesystem to read: on WASM without package files.
/// Also without the `mxf` feature: then nothing past the XML is read.
pub(crate) fn no_files() -> bool {
    !cfg!(feature = "mxf") || (cfg!(target_arch = "wasm32") && !is_active())
}

/// What was read so far of each package file in scope.
pub(crate) fn current_stats() -> Vec<(PathBuf, ReadStats)> {
    active().map(|f| f.stats()).unwrap_or_default()
}

/// The names in the folder `dir`, at most `max`: from the package files in
/// scope, else from disk.
pub(crate) fn list_dir(dir: &Path, max: usize) -> Option<Vec<String>> {
    if let Some(files) = active() {
        if too_long(dir) {
            return None;
        }
        return files
            .dirs
            .get(dir)
            .map(|names| names.iter().take(max).cloned().collect());
    }
    std::fs::read_dir(dir).ok().map(|entries| {
        entries
            .flatten()
            .take(max)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    })
}

/// What is at `path`, not following a symbolic link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    File,
    Dir,
    Symlink,
    Other,
}

/// [`Kind`] of `path` from the package files in scope, else from disk;
/// `None` when nothing is there.
pub(crate) fn kind(path: &Path) -> Option<Kind> {
    if let Some(files) = active() {
        return if too_long(path) {
            None
        } else if files.files.contains_key(path) {
            Some(Kind::File)
        } else if files.dirs.contains_key(path) {
            Some(Kind::Dir)
        } else {
            None
        };
    }
    std::fs::symlink_metadata(path).ok().map(|m| {
        let t = m.file_type();
        if t.is_symlink() {
            Kind::Symlink
        } else if t.is_dir() {
            Kind::Dir
        } else if t.is_file() {
            Kind::File
        } else {
            Kind::Other
        }
    })
}

/// An open package file: on disk, or one of the package files in scope.
pub(crate) enum PackageFile {
    Disk(std::fs::File),
    Virtual(VirtualFile),
    /// An asset segmented into chunks (ST 429-9:2007 §7), possibly across
    /// volumes, read as the one file the chunks join into.
    Joined(JoinedFile),
}

/// A chunk of a segmented asset: the folder of its volume, its path, and
/// its Length in the Asset Map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct JoinPart {
    pub root: PathBuf,
    pub path: PathBuf,
    pub len: u64,
}

/// Opens the chunk at `path` inside the folder `root` (see
/// `package::open_in_package`).
pub(crate) type Opener = fn(&Path, &Path) -> io::Result<PackageFile>;

/// The chunks of a segmented asset, read one after the other. A chunk is
/// opened when it is read: on disk one at a time (an asset of many chunks
/// holds one open file), read by random access each one read kept open
/// (its handle holds the cache of what was fetched).
pub(crate) struct JoinedFile {
    /// Each chunk and where it starts in the joined file, in order.
    parts: Rc<[(JoinPart, u64)]>,
    open: Opener,
    len: u64,
    pos: std::cell::Cell<u64>,
    /// The chunks opened, by number.
    handles: std::cell::RefCell<std::collections::BTreeMap<usize, PackageFile>>,
    /// Read by random access: every chunk opened stays open.
    random_access: bool,
    streamed: bool,
    fetched_only: bool,
}

impl PackageFile {
    /// The file the chunks `parts` join into, in their order, each as long
    /// as its Length. Nothing is opened yet: a chunk that cannot be opened,
    /// or is not as long as its Length, fails the read that reaches it.
    pub(crate) fn joined(parts: Vec<JoinPart>, open: Opener) -> io::Result<PackageFile> {
        let mut start = 0u64;
        let mut out = Vec::with_capacity(parts.len());
        for part in parts {
            let len = part.len;
            out.push((part, start));
            start = start.checked_add(len).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "the chunks are too large")
            })?;
        }
        Ok(PackageFile::Joined(JoinedFile {
            parts: out.into(),
            open,
            len: start,
            pos: std::cell::Cell::new(0),
            handles: Default::default(),
            random_access: is_active(),
            streamed: false,
            fetched_only: false,
        }))
    }

    /// Whether the file is read by random access (a browser's file), not
    /// from disk.
    pub(crate) fn is_random_access(&self) -> bool {
        match self {
            PackageFile::Disk(_) => false,
            PackageFile::Virtual(_) => true,
            PackageFile::Joined(j) => j.random_access,
        }
    }
}

impl JoinedFile {
    /// Read from chunk `k` at `at` (within the chunk) into `buf`, opening
    /// it first when it is not open.
    fn read_part(&self, k: usize, at: u64, buf: &mut [u8]) -> io::Result<usize> {
        let mut handles = self.handles.borrow_mut();
        if !handles.contains_key(&k) {
            if !self.random_access {
                handles.clear();
            }
            let (part, _) = &self.parts[k];
            let named = |e: io::Error| {
                io::Error::new(e.kind(), format!("chunk {}: {e}", part.path.display()))
            };
            let file = (self.open)(&part.root, &part.path).map_err(named)?;
            let len = file.len().map_err(named)?;
            if len != part.len {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "chunk {} is {len} bytes, not its Length {}",
                        part.path.display(),
                        part.len
                    ),
                ));
            }
            let file = if self.fetched_only {
                file.fetched_only()?
            } else {
                file
            };
            let file = if self.streamed { file.streamed() } else { file };
            handles.insert(k, file);
        }
        let mut p: &PackageFile = &handles[&k];
        p.seek(SeekFrom::Start(at))?;
        p.read(buf)
    }

    /// Another handle on the same chunks, with nothing open.
    fn again(&self, streamed: bool, fetched_only: bool) -> JoinedFile {
        JoinedFile {
            parts: self.parts.clone(),
            open: self.open,
            len: self.len,
            pos: std::cell::Cell::new(0),
            handles: Default::default(),
            random_access: self.random_access,
            streamed,
            fetched_only,
        }
    }
}

/// A handle on one of the package files in scope.
pub(crate) struct VirtualFile {
    entry: Rc<Entry>,
    pos: std::cell::Cell<u64>,
    streamed: bool,
    /// Reads only what the checks fetched (see [`PackageFile::fetched_only`]).
    fetched_only: bool,
}

impl Drop for VirtualFile {
    fn drop(&mut self) {
        // The cache serves the checks of one open; the read counts stay.
        if Rc::strong_count(&self.entry) <= 2 {
            self.entry.cache.borrow_mut().runs.clear();
        }
    }
}

/// Open the package file at `path` from the package files in scope;
/// `None` when none are in scope.
pub(crate) fn open_virtual(path: &Path) -> Option<io::Result<PackageFile>> {
    let files = active()?;
    if too_long(path) {
        return Some(Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path is longer than a filesystem allows",
        )));
    }
    Some(match files.files.get(path) {
        Some(entry) => Ok(PackageFile::Virtual(VirtualFile {
            entry: entry.clone(),
            pos: std::cell::Cell::new(0),
            streamed: false,
            fetched_only: false,
        })),
        None if files.dirs.contains_key(path) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a regular file (a FIFO, device or directory is not read)",
        )),
        None => Err(io::Error::new(io::ErrorKind::NotFound, "no such file")),
    })
}

impl PackageFile {
    /// The size of the file.
    pub(crate) fn len(&self) -> io::Result<u64> {
        match self {
            PackageFile::Disk(f) => f.metadata().map(|m| m.len()),
            PackageFile::Virtual(v) => Ok(v.entry.file.len()),
            PackageFile::Joined(j) => Ok(j.len),
        }
    }

    /// Whether a read of the checks went past the read limits of this file
    /// (never for a file on disk): what they found in it is incomplete.
    pub(crate) fn read_limited(&self) -> bool {
        match self {
            PackageFile::Disk(_) => false,
            PackageFile::Virtual(v) => v.entry.cache.borrow().stats.limited,
            PackageFile::Joined(j) => j.handles.borrow().values().any(PackageFile::read_limited),
        }
    }

    /// Whether the checks have fetched at least `1 / share` of the bytes or
    /// of the fetches the read limits of this file allow (never for a file
    /// on disk): for a scan that may stop early, to leave the rest of the
    /// limits to the other checks.
    pub(crate) fn reads_past(&self, share: u64) -> bool {
        match self {
            PackageFile::Disk(_) => false,
            PackageFile::Virtual(v) => {
                let c = v.entry.cache.borrow();
                let l = v.entry.limits;
                c.stats.bytes.saturating_mul(share) >= l.bytes
                    || c.stats.reads.saturating_mul(share) >= l.reads
            }
            PackageFile::Joined(j) => j.handles.borrow().values().any(|h| h.reads_past(share)),
        }
    }

    /// For reading the whole file once (hashing): a package file in scope
    /// is then read in large chunks, outside the limits of the checks.
    /// Another handle on the same file that reads, of a file read by random
    /// access, only the bytes the checks fetched: nothing more is fetched,
    /// and a read of other bytes fails with [`NotFetched`]. A file on disk
    /// is read as usual.
    pub(crate) fn fetched_only(&self) -> io::Result<PackageFile> {
        Ok(match self {
            PackageFile::Disk(f) => PackageFile::Disk(f.try_clone()?),
            PackageFile::Virtual(v) => PackageFile::Virtual(VirtualFile {
                entry: v.entry.clone(),
                pos: std::cell::Cell::new(0),
                streamed: false,
                fetched_only: true,
            }),
            PackageFile::Joined(j) => PackageFile::Joined(j.again(false, true)),
        })
    }

    pub(crate) fn streamed(self) -> Self {
        match self {
            PackageFile::Virtual(mut v) => {
                v.streamed = true;
                PackageFile::Virtual(v)
            }
            PackageFile::Joined(j) => {
                let again = j.again(true, j.fetched_only);
                again.pos.set(j.pos.get());
                PackageFile::Joined(again)
            }
            disk => disk,
        }
    }
}

impl Read for &PackageFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            PackageFile::Disk(f) => {
                let mut f: &std::fs::File = f;
                f.read(buf)
            }
            PackageFile::Virtual(v) => {
                let pos = v.pos.get();
                let n = if v.fetched_only {
                    v.entry.read_fetched(pos, buf)?
                } else if v.streamed {
                    v.entry.read_streamed(pos, buf)?
                } else {
                    v.entry.read_cached(pos, buf)?
                };
                v.pos.set(pos + n as u64);
                Ok(n)
            }
            PackageFile::Joined(j) => {
                let pos = j.pos.get();
                if pos >= j.len || buf.is_empty() {
                    return Ok(0);
                }
                // The chunk that holds `pos`: the last that starts at or
                // before it (an empty chunk holds nothing).
                let k = j.parts.partition_point(|(_, start)| *start <= pos) - 1;
                let start = j.parts[k].1;
                let end = j.parts.get(k + 1).map_or(j.len, |(_, s)| *s);
                let want = buf
                    .len()
                    .min(usize::try_from(end - pos).unwrap_or(usize::MAX));
                let n = j.read_part(k, pos - start, &mut buf[..want])?;
                if n == 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "a chunk of the segmented asset ends early",
                    ));
                }
                j.pos.set(pos + n as u64);
                Ok(n)
            }
        }
    }
}

impl Seek for &PackageFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        match self {
            PackageFile::Disk(f) => {
                let mut f: &std::fs::File = f;
                f.seek(to)
            }
            PackageFile::Virtual(v) => {
                let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "invalid seek");
                let pos = match to {
                    SeekFrom::Start(p) => p,
                    SeekFrom::End(d) => v
                        .entry
                        .file
                        .len()
                        .checked_add_signed(d)
                        .ok_or_else(invalid)?,
                    SeekFrom::Current(d) => {
                        v.pos.get().checked_add_signed(d).ok_or_else(invalid)?
                    }
                };
                v.pos.set(pos);
                Ok(pos)
            }
            PackageFile::Joined(j) => {
                let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "invalid seek");
                let pos = match to {
                    SeekFrom::Start(p) => p,
                    SeekFrom::End(d) => j.len.checked_add_signed(d).ok_or_else(invalid)?,
                    SeekFrom::Current(d) => {
                        j.pos.get().checked_add_signed(d).ok_or_else(invalid)?
                    }
                };
                j.pos.set(pos);
                Ok(pos)
            }
        }
    }
}

impl Read for PackageFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (&*self).read(buf)
    }
}

impl Seek for PackageFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        (&*self).seek(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mem(Vec<u8>, std::rc::Rc<std::cell::Cell<u64>>);
    impl RandomAccessFile for Mem {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
            let at = offset as usize;
            let n = buf.len().min(self.0.len().saturating_sub(at));
            buf[..n].copy_from_slice(&self.0[at..at + n]);
            self.1.set(self.1.get() + n as u64);
            Ok(n)
        }
    }

    fn files(len: usize) -> (PackageFiles, std::rc::Rc<std::cell::Cell<u64>>) {
        let read = std::rc::Rc::new(std::cell::Cell::new(0));
        let bytes: Vec<u8> = (0..len).map(|i| i as u8).collect();
        let mut f = PackageFiles::new();
        f.insert("/p/a.mxf", Box::new(Mem(bytes, read.clone())));
        (f, read)
    }

    #[test]
    fn reads_what_is_asked_and_caches_it() {
        let (f, read) = files(100_000);
        let (_, stats) = with_package_files(f, || {
            let file = open_virtual(Path::new("/p/a.mxf")).unwrap().unwrap();
            let mut r = &file;
            let mut b = [0u8; 16];
            r.seek(SeekFrom::Start(50_000)).unwrap();
            r.read_exact(&mut b).unwrap();
            assert_eq!(b[0], (50_000usize % 256) as u8);
            r.seek(SeekFrom::Start(50_000)).unwrap();
            r.read_exact(&mut b).unwrap();
            assert_eq!(file.len().unwrap(), 100_000);
            assert!(open_virtual(Path::new("/p/b.mxf")).unwrap().is_err());
            assert_eq!(
                list_dir(Path::new("/p"), 10),
                Some(vec!["a.mxf".to_string()])
            );
        });
        assert_eq!(stats[0].1.reads, 1);
        assert_eq!(read.get(), FIRST_FETCH);
    }

    #[test]
    fn stops_at_the_limit() {
        let (f, _) = files(200 * 1024 * 1024);
        let (_, stats) = with_package_files(f, || {
            let file = open_virtual(Path::new("/p/a.mxf")).unwrap().unwrap();
            let mut r = &file;
            let mut sink = Vec::new();
            assert!(r.read_to_end(&mut sink).is_err());
            // Hashing streams the whole file, outside the limits.
            let file = open_virtual(Path::new("/p/a.mxf"))
                .unwrap()
                .unwrap()
                .streamed();
            let mut r = &file;
            assert_eq!(
                io::copy(&mut r, &mut io::sink()).unwrap(),
                200 * 1024 * 1024
            );
        });
        let s = stats[0].1;
        assert!(s.limited && s.bytes <= MAX_BYTES_PER_FILE);
        assert_eq!(s.streamed, 200 * 1024 * 1024);
    }
}
