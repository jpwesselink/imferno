//! Full MXF header metadata extraction via `regxml` —
//! `MxfFragmentBuilder` converts an MXF file's header metadata sets
//! (Preface, MaterialPackage, descriptors, sub-descriptors) to RegXML
//! using a SMPTE metadictionary.
//!
//! This is the substrate for the ST 2067-2 §5.3 (audio MCA),
//! §5.4 (timed text / IMSC profile) and §5.5 (IAB) rules applied
//! against typed metadata. Native-only — wasm doesn't see MXF
//! binaries.

use std::io::{Read, Seek, Write};
use std::path::Path;
use std::sync::OnceLock;

use regxml::{MxfFragmentBuilder, MxfFragmentError, MxfFragmentOptions};
use regxml_dict::{importer::import_registers, MetaDictionary};

use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::diagnostics::{Location, ValidationIssue};

// ── Embedded SMPTE registers ────────────────────────────────────────────────
//
// The Elements / Groups / Types registers are the SMPTE source-of-truth
// for AAF-class definitions used by MXF header metadata. Vendored from
// regxmllib-rs's `crates/regxmllib-cli/registers/`. Together they total
// ~5.5 MB which is meaningful payload — but they're the only complete
// definition source `MxfFragmentBuilder` accepts. The Labels register
// is omitted here because `MxfFragmentBuilder` doesn't consume it
// (only optional `AuidNamer` does); save the binary footprint.

const REG_ELEMENTS: &[u8] = include_bytes!("../../resources/registers/Elements.xml");
const REG_GROUPS: &[u8] = include_bytes!("../../resources/registers/Groups.xml");
const REG_TYPES: &[u8] = include_bytes!("../../resources/registers/Types.xml");

/// Lazily-initialised metadictionary. Built once on first use from
/// `import_registers`, shared by every caller for the lifetime of the
/// process.
///
/// Returns `None` only if `import_registers` fails — which is a
/// build-time consistency error that would already have surfaced via
/// integration tests, so callers can treat `None` as
/// "engine misconfigured".
pub fn dictionaries() -> Option<&'static MetaDictionary> {
    static CELL: OnceLock<Option<MetaDictionary>> = OnceLock::new();
    CELL.get_or_init(|| import_registers(&[REG_ELEMENTS, REG_GROUPS, REG_TYPES]).ok())
        .as_ref()
}

/// Convert an MXF file's header metadata into RegXML.
///
/// Wraps `regxml::MxfFragmentBuilder::from_reader` with imferno's
/// embedded metadictionary so callers don't have to plumb dictionaries
/// themselves. Returns the RegXML as a UTF-8 string ready for further
/// parsing (e.g. via `quick_xml`) when applying essence-layer rules.
///
/// `options` controls which partition is read (see
/// [`parse_mxf_to_regxml_with_partition_fallback`] for a wrapper that
/// tries footer first with header fallback) and whether the full
/// Preface or just an EssenceDescriptor is emitted. This raw entry point
/// makes exactly one attempt against the partition the caller requested
/// — no fallback.
pub fn parse_mxf_to_regxml(
    path: &Path,
    options: MxfFragmentOptions,
) -> Result<String, MxfFragmentError> {
    let dicts = dictionaries().ok_or_else(|| {
        MxfFragmentError::Xml(
            "imferno metadictionary failed to load — engine misconfigured".to_string(),
        )
    })?;
    let file = crate::storage::fs::open_regular_file(path)
        .map_err(|e| MxfFragmentError::Io(e.to_string()))?;
    let mut reader = std::io::BufReader::new(file);
    regxml_capped(&mut reader, dicts, options, MAX_REGXML_LEN)
}

/// [`parse_mxf_to_regxml`] on a reader already opened on the MXF file.
pub fn parse_mxf_to_regxml_from_reader<R: Read + Seek>(
    reader: &mut R,
    options: MxfFragmentOptions,
) -> Result<String, MxfFragmentError> {
    let dicts = dictionaries().ok_or_else(|| {
        MxfFragmentError::Xml(
            "imferno metadictionary failed to load — engine misconfigured".to_string(),
        )
    })?;
    reader
        .rewind()
        .map_err(|e| MxfFragmentError::Io(e.to_string()))?;
    regxml_capped(reader, dicts, options, MAX_REGXML_LEN)
}

/// A reader giving zeros for the `dropped` ranges (start, end; sorted, not
/// overlapping) of `inner` instead of reading them.
struct DroppedValues<'a, R> {
    inner: &'a mut R,
    dropped: Vec<(u64, u64)>,
    pos: u64,
    /// Whether `inner` is at `pos`.
    synced: bool,
}

impl<R: Read + Seek> Read for DroppedValues<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let i = self.dropped.partition_point(|&(_, end)| end <= self.pos);
        if let Some(&(start, end)) = self.dropped.get(i) {
            if start <= self.pos {
                let n = usize::try_from(end - self.pos)
                    .unwrap_or(usize::MAX)
                    .min(buf.len());
                buf[..n].fill(0);
                self.pos += n as u64;
                self.synced = false;
                return Ok(n);
            }
        }
        if !self.synced {
            self.inner.seek(std::io::SeekFrom::Start(self.pos))?;
            self.synced = true;
        }
        let limit = self.dropped.get(i).map_or(buf.len(), |&(start, _)| {
            usize::try_from(start - self.pos)
                .unwrap_or(usize::MAX)
                .min(buf.len())
        });
        let n = self.inner.read(&mut buf[..limit])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl<R: Read + Seek> Seek for DroppedValues<'_, R> {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        // `inner` is not at `pos` after zeros were given: a relative seek
        // is made from `pos`.
        let to = match to {
            std::io::SeekFrom::Current(d) => {
                std::io::SeekFrom::Start(self.pos.checked_add_signed(d).ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid seek")
                })?)
            }
            to => to,
        };
        self.pos = self.inner.seek(to)?;
        self.synced = true;
        Ok(self.pos)
    }
}

/// Largest RegXML document built from one MXF file's header metadata. Real
/// header metadata converts to well under a megabyte; a file whose header
/// claims far more is hostile or corrupt, and its conversion stops here
/// instead of exhausting memory.
pub const MAX_REGXML_LEN: usize = 64 * 1024 * 1024;

/// An in-memory writer that refuses to grow beyond `cap` bytes.
struct CappedWriter {
    buf: Vec<u8>,
    cap: usize,
    overflowed: bool,
}

impl Write for CappedWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if self.buf.len() + data.len() > self.cap {
            self.overflowed = true;
            return Err(std::io::Error::other("RegXML output limit reached"));
        }
        self.buf.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Convert with the RegXML output bounded to `cap` bytes.
fn regxml_capped<R: Read + Seek>(
    reader: &mut R,
    dicts: &MetaDictionary,
    options: MxfFragmentOptions,
    cap: usize,
) -> Result<String, MxfFragmentError> {
    // The parsers reserve memory for the lengths and counts the file
    // declares: refuse a file whose numbers do not fit before handing it
    // over.
    let dropped = match crate::mxf::bounds::check_regxml_input(reader, options.partition) {
        Ok(dropped) => dropped,
        Err(why) => return Err(MxfFragmentError::Klv(format!("{why}; not converted"))),
    };
    reader
        .rewind()
        .map_err(|e| MxfFragmentError::Io(e.to_string()))?;
    // The values the conversion reads only to drop them (the essence after
    // the header metadata) are given as zeros, not read.
    let reader = &mut DroppedValues {
        inner: reader,
        dropped,
        pos: 0,
        synced: true,
    };
    let mut out = CappedWriter {
        buf: Vec::new(),
        cap,
        overflowed: false,
    };
    let result = MxfFragmentBuilder::from_reader(reader, &mut out, dicts, options);
    if out.overflowed {
        return Err(MxfFragmentError::Io(format!(
            "the RegXML of its header metadata is larger than {cap} bytes; not converted"
        )));
    }
    result?;
    String::from_utf8(out.buf)
        .map_err(|e| MxfFragmentError::Xml(format!("RegXML output was not valid UTF-8: {e}")))
}

/// Convert an MXF file's header metadata into RegXML, trying the
/// footer partition first and falling back to the header on
/// `MissingPrimerPack` / IO-shape errors.
///
/// The MXF spec allows header metadata in either the header or footer
/// partition; closed-file MXFs typically place a copy in the footer for
/// fast seek, but standalone track files (notably the Fraunhofer SMPTE
/// working-group ST 2067-203/-204 audio track files) sometimes only
/// carry the metadata in the header partition. Callers that don't have
/// a strong reason to pin one partition should prefer this wrapper.
///
/// `root_mode` controls whether the full Preface tree or just the first
/// EssenceDescriptor is written — the partition target is set by this
/// function, not by the caller.
pub fn parse_mxf_to_regxml_with_partition_fallback(
    path: &Path,
    root_mode: regxml::RootMode,
) -> Result<String, MxfFragmentError> {
    let file = crate::storage::fs::open_regular_file(path)
        .map_err(|e| MxfFragmentError::Io(e.to_string()))?;
    let mut reader = std::io::BufReader::new(file);
    parse_mxf_to_regxml_with_partition_fallback_from_reader(&mut reader, root_mode)
}

/// [`parse_mxf_to_regxml_with_partition_fallback`] on a reader already
/// opened on the MXF file (each attempt starts from its beginning).
pub fn parse_mxf_to_regxml_with_partition_fallback_from_reader<R: Read + Seek>(
    reader: &mut R,
    root_mode: regxml::RootMode,
) -> Result<String, MxfFragmentError> {
    regxml_with_partition_fallback(reader, root_mode).0
}

/// The partition whose header metadata a conversion read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetadataPartition {
    /// The header partition.
    Header,
    /// The footer partition (its copy of the header metadata).
    Footer,
}

/// [`parse_mxf_to_regxml_with_partition_fallback_from_reader`], with the
/// partition the RegXML (or the error given) comes from.
pub fn regxml_with_partition_fallback<R: Read + Seek>(
    reader: &mut R,
    root_mode: regxml::RootMode,
) -> (Result<String, MxfFragmentError>, MetadataPartition) {
    let footer_opts = MxfFragmentOptions {
        partition: regxml::PartitionTarget::Footer,
        root_mode,
        ..Default::default()
    };
    match parse_mxf_to_regxml_from_reader(reader, footer_opts) {
        Ok(xml) => (Ok(xml), MetadataPartition::Footer),
        // No footer, or a Run-In in front (both reported by their own
        // rules): the header partition still carries the header metadata.
        // A footer the partition packs point at wrongly stays a conversion
        // failure.
        Err(footer_err)
            if partition_error_indicates_missing_metadata(&footer_err)
                || footer_out_of_converter_reach(reader) =>
        {
            let header_opts = MxfFragmentOptions {
                partition: regxml::PartitionTarget::Header,
                root_mode,
                ..Default::default()
            };
            match parse_mxf_to_regxml_from_reader(reader, header_opts) {
                Ok(xml) => (Ok(xml), MetadataPartition::Header),
                Err(header_err) if partition_error_indicates_missing_metadata(&footer_err) => {
                    (Err(header_err), MetadataPartition::Header)
                }
                Err(_) => (Err(footer_err), MetadataPartition::Footer),
            }
        }
        Err(other) => (Err(other), MetadataPartition::Footer),
    }
}

/// Whether the footer partition is out of the converter's reach while the
/// header partition is fine: the header partition pack names no footer
/// (FooterPartition 0), or a Run-In precedes the header partition (the
/// converter seeks the footer offset from the start of the file, not from
/// the header partition, ST 377-1 §7.1).
fn footer_out_of_converter_reach<R: Read + Seek>(reader: &mut R) -> bool {
    if reader.seek(std::io::SeekFrom::Start(0)).is_err() {
        return false;
    }
    let Ok(header_at) = smpte_mxf::seek_header_partition(reader) else {
        return false;
    };
    if reader.seek(std::io::SeekFrom::Start(header_at)).is_err() {
        return false;
    }
    header_at != 0 || header_footer_partition(reader) == Some(0)
}

/// The FooterPartition item of the partition pack `reader` is at (ST 377-1
/// §7.1 Table 5: value bytes 24 to 31), read without parsing the rest of
/// the pack: its batch may declare more entries than the file holds.
fn header_footer_partition<R: Read>(reader: &mut R) -> Option<u64> {
    let mut key = [0u8; 16];
    reader.read_exact(&mut key).ok()?;
    let mut first = [0u8; 1];
    reader.read_exact(&mut first).ok()?;
    let len = if first[0] < 0x80 {
        u64::from(first[0])
    } else {
        let n = usize::from(first[0] & 0x7f);
        if n == 0 || n > 8 {
            return None;
        }
        let mut b = [0u8; 8];
        reader.read_exact(&mut b[8 - n..]).ok()?;
        u64::from_be_bytes(b)
    };
    if len < 32 {
        return None;
    }
    let mut head = [0u8; 32];
    reader.read_exact(&mut head).ok()?;
    Some(u64::from_be_bytes(head[24..32].try_into().ok()?))
}

/// True when the underlying error suggests the requested partition
/// simply doesn't carry header metadata — the case where a fallback
/// to the other partition is worth trying rather than surfacing as a
/// hard parse failure.
fn partition_error_indicates_missing_metadata(err: &MxfFragmentError) -> bool {
    // regxml surfaces "primer pack absent from this partition" as a
    // typed variant we can match; other variants come from IO or from
    // a corrupt file body and shouldn't trigger a retry.
    matches!(err, MxfFragmentError::MissingPrimerPack)
}

/// Wrap a `regxml`-side error as a `ValidationIssue` so callers can
/// fold it into the unified `ValidationReport` alongside the
/// partition-pack diagnostics from `mxf::essence`.
pub fn regxml_error_issue(path: &Path, err: &MxfFragmentError) -> ValidationIssue {
    ValidationIssue::from_rule(
        &imferno::RegXmlConversionFailed,
        ImfernoEdition::Current,
        "Skipped the descriptor checks of this MXF file: its header metadata could not be read.",
    )
    .with_detail(format!(
        "Could not convert MXF header metadata of {} to RegXML: {}",
        path.display(),
        err
    ))
    .with_location(Location::new().with_file(path.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A seek relative to the position after zeros were given (the inner
    /// reader is then elsewhere) lands where the reads left off.
    #[test]
    fn dropped_values_seek_from_the_current_position() {
        let bytes: Vec<u8> = (0..=255u8).cycle().take(64).collect();
        let mut inner = std::io::Cursor::new(bytes.clone());
        let mut r = DroppedValues {
            inner: &mut inner,
            dropped: vec![(8, 24)],
            pos: 0,
            synced: true,
        };
        let mut buf = [0u8; 8];
        r.read_exact(&mut buf).unwrap();
        assert_eq!(buf, bytes[0..8]);
        // Zeros for 8..24; the inner reader stays at 8.
        let mut z = [1u8; 16];
        r.read_exact(&mut z).unwrap();
        assert_eq!(z, [0u8; 16]);
        assert_eq!(r.seek(std::io::SeekFrom::Current(4)).unwrap(), 28);
        r.read_exact(&mut buf).unwrap();
        assert_eq!(buf, bytes[28..36]);
        assert_eq!(r.seek(std::io::SeekFrom::Current(-34)).unwrap(), 2);
        let mut two = [0u8; 2];
        r.read_exact(&mut two).unwrap();
        assert_eq!(two, bytes[2..4]);
        assert!(r.seek(std::io::SeekFrom::Current(-10)).is_err());
    }

    #[test]
    fn embedded_dictionaries_load_successfully() {
        // Just proving the embedded XMLs parse and the collection
        // builds — getting an exhaustive resolution test right would
        // couple us to SMPTE register revisions. If the load itself
        // succeeded, the dictionaries are usable by
        // `MxfFragmentBuilder`; a real-fixture integration test
        // exercises end-to-end RegXML emission.
        assert!(
            dictionaries().is_some(),
            "embedded metadictionaries must parse"
        );
    }

    #[test]
    fn parse_mxf_to_regxml_surfaces_io_error_for_missing_file() {
        let opts = MxfFragmentOptions::default();
        let err = parse_mxf_to_regxml(
            std::path::Path::new("/nonexistent/imferno-metadata-test.mxf"),
            opts,
        )
        .expect_err("missing file must error");
        let msg = format!("{err}");
        assert!(
            msg.to_lowercase().contains("no such file")
                || msg.to_lowercase().contains("not found")
                || msg.to_lowercase().contains("os error"),
            "expected IO error, got: {msg}"
        );
    }

    #[test]
    fn partition_fallback_wrapper_reads_vendored_fixture() {
        // audio1.mxf carries metadata in both partitions, so this
        // exercises the happy footer-first path. The fallback branch
        // itself is pinned by `fallback_triggers_only_on_missing_primer_pack`
        // below plus the Fraunhofer corpus example (whose audio track
        // files are header-only).
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/mxf/audio1.mxf");
        let xml = parse_mxf_to_regxml_with_partition_fallback(&path, regxml::RootMode::Preface)
            .expect("dual-partition fixture must parse via the wrapper");
        assert!(xml.contains("WAVEPCMDescriptor"));
    }

    /// The RegXML output is bounded: a conversion that would exceed the
    /// cap stops with an error that says so, instead of growing without
    /// limit.
    #[test]
    fn regxml_output_is_capped() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/mxf/audio1.mxf");
        let open = || std::io::BufReader::new(std::fs::File::open(&path).unwrap());
        let options = || MxfFragmentOptions {
            partition: regxml::PartitionTarget::Footer,
            ..Default::default()
        };
        let dicts = dictionaries().unwrap();
        let full = regxml_capped(&mut open(), dicts, options(), MAX_REGXML_LEN).unwrap();
        let err = regxml_capped(&mut open(), dicts, options(), full.len() / 2)
            .expect_err("output over the cap must fail");
        assert!(
            err.to_string()
                .contains(&format!("larger than {} bytes", full.len() / 2)),
            "{err}"
        );
        // Exactly at the cap still converts.
        assert_eq!(
            regxml_capped(&mut open(), dicts, options(), full.len()).unwrap(),
            full
        );
    }

    #[test]
    fn fallback_triggers_only_on_missing_primer_pack() {
        assert!(partition_error_indicates_missing_metadata(
            &MxfFragmentError::MissingPrimerPack
        ));
        // IO-shaped errors must NOT retry — they'd just fail twice and
        // mask the real cause.
        assert!(!partition_error_indicates_missing_metadata(
            &MxfFragmentError::Io("disk on fire".to_string())
        ));
    }
}
