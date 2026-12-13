//! SMPTE ST 377-1: Material Exchange Format (MXF) header parser.
//!
//! Reads the header partition pack from an MXF file and extracts:
//! - Operational Pattern UL (OP1a, OP1b, etc.)
//! - Essence Container ULs (codec container labels)
//!
//! Scope: partition-pack level only. Full header metadata set parsing
//! (Preface, MaterialPackage, essence descriptors) is out of scope for
//! this phase — CPL EssenceDescriptors are the primary source of format info.

/// ACES Image Track Files: ST 2065-5 picture element keys and the
/// ST 2067-50 Target Frames.
pub mod aces;
/// ST 2067-2 Ancillary Data Track File rules (§5.5, §6.3.4, §6.3.5)
/// applied against RegXML.
pub mod ancillary;
/// ST 2067-2 §5.3 audio MCA rules applied against the RegXML output
/// of `mxf::metadata`. WAVE PCM requirement, sample rate / quant-bits
/// whitelist, channel-label count match, SoundfieldGroupLabel
/// singleton.
pub mod audio_mca;
/// Checks that a Track File's partition packs, primer packs and header
/// metadata fit the file before `smpte-mxf` and `regxml` parse them.
pub mod bounds;
/// ST 2067-2 §6.3.1 to §6.3.3 and §6.8 on the Track Files that the
/// MainImageSequence, MainAudioSequence and timed text Resources of a
/// Composition reference.
pub mod core_track_file;
/// ST 2067-2 §6.8: a CPL EssenceDescriptor against the File Descriptor
/// structure of its Track File.
pub(crate) mod descriptor_compare;
/// ST 429-6 on encrypted Track Files and the ST 2067-2 §5.2.4 frame
/// integrity key, from the header metadata and the encrypted triplets.
pub mod encryption;
/// MXF essence-header validation backed by `smpte-mxf`.
pub mod essence;
/// ST 2067-5 header metadata constraints on a Track File (RegXML).
pub mod essence_component;
/// ST 377-1 Annex F.2 and A.2: the File Descriptor's Essence Container and
/// the Preface batch of every Track File, against RegXML.
pub mod essence_container_items;
/// ST 2067-201 rules on the IA frame headers of the Immersive Audio
/// Bitstream (§5.6, §5.9), read without decoding the audio.
pub mod iab_bitstream;
pub mod iab_labeling;
/// ST 2067-201 IAB Track File rules on the header metadata, index and
/// essence keys (§5.4, §5.5, §5.7, §5.9, §5.10.3).
pub mod iab_track_file;
/// ST 2067-2 §5.1.5 / §6.5 / §7.3.1 Track File identification: the
/// Top-level File Package UID, read from RegXML.
pub mod identification;
/// ST 2067-2 Image Track File rules (Active Area Rectangle, §5.2.4 frame
/// integrity) applied against RegXML.
pub mod image;
/// ST 2067-202 §9.1 Essence Container UL of an ISXD Track File, against
/// RegXML and the header partition pack.
pub mod isxd;
/// ST 2067-202 rules on the essence of an ISXD Track File (§5.3, §7.4,
/// §8.1, §8.3).
pub mod isxd_essence;
/// The marker segments of a JPEG 2000 codestream (main header, tile-part
/// headers), for the checks of the picture essence of Application #2 and
/// #2E Image Track Files.
pub mod j2k;
/// The symbols of the SMPTE Labels register, generated from it.
mod label_symbols;
/// The register symbol of a SMPTE label by its UL (the reverse of
/// `label_symbols`), for the names an MXF outline shows.
pub(crate) mod labels;
/// MXF header-metadata extraction via `regxml` — converts the full
/// Preface tree (MaterialPackage, descriptors, MCA sub-descriptors)
/// to RegXML for typed essence-rule application.
pub mod metadata;
/// The outline of an MXF file: partitions, header metadata, index tables,
/// essence and Random Index Pack, as far as they were read.
pub mod outline;
/// ST 2067-2 §5.1.3 / §5.1.4 partition and index table layout of Track
/// Files, read from the partition packs and index table segments.
pub mod partitions;
/// The byte offset of a finding about a header metadata set.
pub(crate) mod places;
/// PNG datastreams (ISO/IEC 15948): the chunk layout, the image header
/// and a conformance check of a whole datastream.
pub mod png;
/// ST 2067-203 / ST 2067-204 Track File rules (MGA S-ADM and ADM audio)
/// applied against RegXML.
pub mod sadm_track_file;
/// ST 2067-2 §5.4 timed-text essence rules applied against RegXML.
/// UCSEncoding=UTF-8, NamespaceURI ∈ IMSC1, MIMEType whitelist.
///
/// ST 377-1 Annex B structural-metadata rules applied against RegXML
/// (Duration on Timeline Track components).
/// SMPTE-TT (ST 2052-1:2010) checks of a timed text document under ST
/// 2067-2:2013: its extension vocabulary and profile designator.
pub(crate) mod smpte_tt;
/// ST 377-1 Annex H: the static local tags and their ULs.
pub(crate) mod static_tags;
pub mod structural;
pub mod timed_text;
/// ST 429-5 rules on the partitions of a Timed Text Track File.
pub mod timed_text_partitions;
/// ST 2067-2 §5.4 rules on the timed text document of a Timed Text Track
/// File, read from its essence element.
pub mod ttml;
pub(crate) mod ttml_hrm;
pub(crate) mod ttml_hrm_rates;
pub(crate) mod ttml_imsc;
pub(crate) mod ttml_isd;
/// A timed text document read once into a typed model, and a small
/// serialisable summary of it.
pub mod ttml_model;
/// A timed text document validated on its own, not in a Track File.
pub mod ttml_standalone;
pub(crate) mod ttml_style;
/// A bounded reading of the TTML timing model: when the last element of a
/// timed text document stops being active (ST 2067-2 §6.3.3).
pub mod ttml_timing;
/// TTML validity of a timed text document (IMSC 1.0 §4, IMSC 1.1 §4, and
/// TTML 1.0 for SMPTE-TT).
pub(crate) mod ttml_valid;
/// ST 382 rules on Wave PCM Audio Track Files.
pub mod wave;

/// Scans of the essence of a Track File item by item (the KLV walks), which
/// read a little of every edit unit. Off for a large file read by random
/// access (a browser's file), where such a scan would fetch every frame.
pub(crate) mod essence_scans {
    use std::cell::{Cell, RefCell};
    use std::path::PathBuf;

    thread_local! {
        static OFF: Cell<bool> = const { Cell::new(false) };
        static SKIPPED: Cell<bool> = const { Cell::new(false) };
        static SKIPPED_FILES: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    }

    /// Whether a scan of the essence may run; when it may not, that a scan
    /// was skipped is recorded.
    pub(crate) fn allowed() -> bool {
        if OFF.with(Cell::get) {
            SKIPPED.with(|s| s.set(true));
            return false;
        }
        true
    }

    /// Scans of the essence are off while this lives (one file's checks).
    pub(crate) struct Off(PathBuf);

    /// Turn scans of the essence off for the checks of the file at `path`.
    pub(crate) fn off(path: PathBuf) -> Off {
        OFF.with(|o| o.set(true));
        SKIPPED.with(|s| s.set(false));
        Off(path)
    }

    impl Drop for Off {
        fn drop(&mut self) {
            OFF.with(|o| o.set(false));
            if SKIPPED.with(|s| s.replace(false)) {
                SKIPPED_FILES.with(|f| f.borrow_mut().push(std::mem::take(&mut self.0)));
            }
        }
    }

    /// The files whose essence scans were skipped since the last call.
    pub(crate) fn take_skipped() -> Vec<PathBuf> {
        SKIPPED_FILES.with(|f| std::mem::take(&mut *f.borrow_mut()))
    }
}

use std::io::Read;
use std::path::Path;
use thiserror::Error;

/// A rational number representing a sample rate (numerator/denominator).
///
/// Used for `SampleRate` fields in MXF essence descriptors (ST 377-1).
/// Distinct from `st2067_3::EditRate` — same representation, different domain.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleRate {
    pub numerator: i64,
    pub denominator: i64,
}

// ─── Error ────────────────────────────────────────────────────────────────────

#[derive(Debug, Error)]
pub enum MxfParseError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Not a valid MXF file: invalid header partition pack key")]
    NotMxf,
    #[error("KLV parse error at byte offset {offset}: {message}")]
    KlvError { offset: u64, message: String },
    #[error("Header partition pack missing or too short (got {got} bytes, need ≥ {need})")]
    PartitionPackTooShort { got: usize, need: usize },
    /// The partition pack declares more bytes than the parser will read
    /// (`MAX_PP_BODY = 4096`). Real-world IMF header partition packs are
    /// well under 1 KiB; lengths above the cap suggest a corrupted file or
    /// an unexpected MXF dialect — we error rather than silently truncate.
    #[error("Header partition pack body too large (got {got} bytes, parser cap is {cap})")]
    PartitionPackTooLarge { got: usize, cap: usize },
}

type Result<T> = std::result::Result<T, MxfParseError>;

// ─── Public types ─────────────────────────────────────────────────────────────

/// Header-level information extracted from an MXF file.
///
/// Populated by parsing the Header Partition Pack KLV triplet only —
/// no header metadata sets are parsed.
#[derive(Debug, Clone)]
pub struct MxfHeaderInfo {
    /// MXF format version (major, minor) from the partition pack.
    pub version: (u16, u16),
    /// Operational Pattern UL as a `urn:smpte:ul:` string.
    ///
    /// Common values: `OP1a` = `urn:smpte:ul:060e2b34.04010102.0d010201.01010900`
    pub operational_pattern: String,
    /// Essence Container ULs from the partition pack's EssenceContainers batch.
    pub essence_containers: Vec<String>,
    /// Descriptor extracted from header metadata (currently always `None`).
    pub descriptor: Option<MxfDescriptor>,
}

/// Essence descriptor information from MXF header metadata.
///
/// Populated only if header metadata parsing is implemented. Currently always
/// `None` — CPL EssenceDescriptors are the source of truth.
#[derive(Debug, Clone)]
pub enum MxfDescriptor {
    Video(MxfVideoDescriptor),
    Audio(MxfAudioDescriptor),
    TimedText(MxfTimedTextDescriptor),
}

/// Video essence descriptor from MXF header metadata.
#[derive(Debug, Clone)]
pub struct MxfVideoDescriptor {
    pub stored_width: u32,
    pub stored_height: u32,
    pub sample_rate: SampleRate,
    /// Raw PictureCompression UL string — pass to `VideoCodec::from_ul`.
    pub picture_compression_ul: Option<String>,
    /// Raw ColorPrimaries UL string — pass to `ColorPrimaries::from_ul`.
    pub color_primaries_ul: Option<String>,
    /// Raw TransferCharacteristic UL string — pass to `TransferCharacteristic::from_ul`.
    pub transfer_characteristic_ul: Option<String>,
}

/// Audio essence descriptor from MXF header metadata.
#[derive(Debug, Clone)]
pub struct MxfAudioDescriptor {
    pub sample_rate: SampleRate,
    pub channel_count: u32,
    pub quantization_bits: u32,
}

/// Timed text (subtitle/caption) descriptor from MXF header metadata.
#[derive(Debug, Clone)]
pub struct MxfTimedTextDescriptor {
    pub namespace_uri: Option<String>,
}

// ─── Parser ───────────────────────────────────────────────────────────────────

/// Parse header-level information from an MXF file on disk.
pub fn parse_mxf_header_info(path: &Path) -> Result<MxfHeaderInfo> {
    // Only a regular file: a FIFO would block the open forever.
    let file = crate::storage::fs::open_regular_file(path)?;
    let mut reader = std::io::BufReader::new(file);
    parse_mxf_header_info_from_reader(&mut reader)
}

/// Parse header-level information from an MXF byte stream.
///
/// Reads only the Header Partition Pack KLV triplet. Does not seek.
pub fn parse_mxf_header_info_from_reader<R: Read>(reader: &mut R) -> Result<MxfHeaderInfo> {
    // ── Step 1: Read KLV key (16 bytes), after any Run-In ────────────────────
    let mut key = [0u8; 16];
    let not_mxf_on_eof = |e: std::io::Error| {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            MxfParseError::NotMxf
        } else {
            MxfParseError::Io(e)
        }
    };
    skip_run_in(reader, &mut key[..RUN_IN_KEY_PREFIX.len()]).map_err(not_mxf_on_eof)?;
    reader
        .read_exact(&mut key[RUN_IN_KEY_PREFIX.len()..])
        .map_err(not_mxf_on_eof)?;

    // Verify it is an MXF Header Partition Pack key.
    // SMPTE ST 377-1 §7.1 — all partition pack keys share the same 12-byte prefix:
    // 06 0E 2B 34 02 05 01 01 0D 01 02 01
    // Byte 12 = 01 (header), 02 (body), 03 (footer)
    // We only accept header partition packs.
    const MXF_PP_PREFIX: [u8; 12] = [
        0x06, 0x0E, 0x2B, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0D, 0x01, 0x02, 0x01,
    ];
    if key[..12] != MXF_PP_PREFIX || key[12] != 0x01 {
        return Err(MxfParseError::NotMxf);
    }

    // ── Step 2: BER-decode the length ─────────────────────────────────────────
    let length = read_ber_length(reader, 16)?;

    // Minimum valid partition pack body is 88 bytes (0 essence containers).
    const MIN_PP_BODY: u64 = 88;
    if length < MIN_PP_BODY {
        return Err(MxfParseError::PartitionPackTooShort {
            got: length as usize,
            need: MIN_PP_BODY as usize,
        });
    }

    // ── Step 3: Read partition pack body ─────────────────────────────────────
    // Cap at 4 KiB to avoid absurd allocations on corrupt input. Real IMF
    // header partition packs are well under 1 KiB, so lengths above the cap
    // are a signal of a malformed file rather than a legitimate edge case.
    const MAX_PP_BODY: u64 = 4096;
    if length > MAX_PP_BODY {
        return Err(MxfParseError::PartitionPackTooLarge {
            got: length as usize,
            cap: MAX_PP_BODY as usize,
        });
    }
    let body_len = length as usize;
    let mut body = vec![0u8; body_len];
    reader.read_exact(&mut body)?;

    // ── Step 4: Parse the fixed fields ───────────────────────────────────────
    // SMPTE ST 377-1:2011, Table 13 — Partition Pack value layout (all big-endian)
    // Offset  0  MajorVersion       UInt16
    // Offset  2  MinorVersion       UInt16
    // Offset  4  KAGSize            UInt32
    // Offset  8  ThisPartition      UInt64
    // Offset 16  PreviousPartition  UInt64
    // Offset 24  FooterPartition    UInt64
    // Offset 32  HeaderByteCount    UInt64
    // Offset 40  IndexByteCount     UInt64
    // Offset 48  IndexSID           UInt32
    // Offset 52  BodyOffset         UInt64
    // Offset 60  BodySID            UInt32
    // Offset 64  OperationalPattern UL[16]
    // Offset 80  EssenceContainers  batch(count:u32, size:u32, UL[16]...)

    let major_version = u16::from_be_bytes([body[0], body[1]]);
    let minor_version = u16::from_be_bytes([body[2], body[3]]);

    // OperationalPattern is at offset 64 in the partition pack value.
    let operational_pattern = format_ul(&body[64..80]);

    // ── Step 5: Parse EssenceContainers batch at offset 80 ───────────────────
    // A Batch of UL (ST 377-1 §4.3 and Table 5: 8+16n bytes): a 4-byte
    // count, a 4-byte item length, then `count` ULs of 16 bytes. Read as the other
    // partition pack readers read it (the essence checks, `smpte-mxf`, and
    // `partitions::read_pack`): the ULs are taken as 16 bytes whatever the
    // item length says (an item length other than 16 is not reported,
    // see the interpretation of PartitionEssenceContainersIncomplete), and
    // a count the pack cannot hold makes the pack unreadable, so this list
    // is empty only when the count is 0.
    let count = u32::from_be_bytes([body[80], body[81], body[82], body[83]]) as usize;
    let need = count.saturating_mul(16).saturating_add(88);
    if need > body.len() {
        return Err(MxfParseError::PartitionPackTooShort {
            got: body.len(),
            need,
        });
    }
    let essence_containers = body[88..need]
        .as_chunks::<16>()
        .0
        .iter()
        .map(|c| format_ul(c))
        .collect();

    Ok(MxfHeaderInfo {
        version: (major_version, minor_version),
        operational_pattern,
        essence_containers,
        descriptor: None,
    })
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

/// The first 11 bytes of a Partition Pack key, which a decoder looks for
/// past a Run-In (ST 377-1 §6.5).
const RUN_IN_KEY_PREFIX: [u8; 11] = [
    0x06, 0x0E, 0x2B, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0D, 0x01, 0x02,
];

/// ST 377-1 §6.5: "The Run-In sequence shall be less than 65536 bytes long
/// and shall not contain the first 11 bytes of the Partition Pack label."
const MAX_RUN_IN: usize = 65535;

/// Read up to and including the first 11 bytes of the Partition Pack key
/// into `prefix` (11 bytes), skipping a Run-In of at most [`MAX_RUN_IN`]
/// bytes. When the prefix is not found within that bound, `prefix` holds
/// the 11 bytes at the end of the bound and the caller's key check rejects
/// them. Reads at most `MAX_RUN_IN + 11` bytes.
fn skip_run_in<R: Read>(reader: &mut R, prefix: &mut [u8]) -> std::io::Result<()> {
    debug_assert_eq!(prefix.len(), RUN_IN_KEY_PREFIX.len());
    reader.read_exact(prefix)?;
    let mut skipped = 0;
    while prefix != RUN_IN_KEY_PREFIX && skipped < MAX_RUN_IN {
        let mut next = [0u8; 1];
        reader.read_exact(&mut next)?;
        prefix.copy_within(1.., 0);
        prefix[prefix.len() - 1] = next[0];
        skipped += 1;
    }
    Ok(())
}

/// Read a BER-encoded length from `reader`.
/// `key_offset` is used for error messages (byte offset of the key start).
fn read_ber_length<R: Read>(reader: &mut R, key_offset: u64) -> Result<u64> {
    let mut first = [0u8; 1];
    reader.read_exact(&mut first)?;
    let first = first[0];

    if first < 0x80 {
        return Ok(first as u64);
    }

    if first == 0x80 {
        return Err(MxfParseError::KlvError {
            offset: key_offset + 16,
            message: "Indefinite BER length not supported in partition packs".to_string(),
        });
    }

    let num_bytes = (first & 0x7F) as usize;
    if num_bytes > 8 {
        return Err(MxfParseError::KlvError {
            offset: key_offset + 16,
            message: format!("BER length too wide: {num_bytes} bytes"),
        });
    }

    let mut buf = [0u8; 8];
    reader.read_exact(&mut buf[8 - num_bytes..])?;
    Ok(u64::from_be_bytes(buf))
}

/// Format 16 raw UL bytes as `urn:smpte:ul:xxxxxxxx.xxxxxxxx.xxxxxxxx.xxxxxxxx`.
pub(crate) fn format_ul(bytes: &[u8]) -> String {
    if bytes.len() < 16 {
        return format!("(invalid-ul:{}-bytes)", bytes.len());
    }
    format!(
        "urn:smpte:ul:{:02x}{:02x}{:02x}{:02x}.{:02x}{:02x}{:02x}{:02x}.\
         {:02x}{:02x}{:02x}{:02x}.{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15],
    )
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Helper: build a minimal valid MXF header partition pack byte stream.
    /// Key (16) + BER length (1) + partition pack body (88).
    fn make_minimal_mxf_stream(op_ul: [u8; 16]) -> Vec<u8> {
        let mut stream = Vec::new();

        // Key: Header Partition Pack (Closed and Complete = 01 02 04 00)
        stream.extend_from_slice(&[
            0x06, 0x0E, 0x2B, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0D, 0x01, 0x02, 0x01, 0x01, 0x02,
            0x04, 0x00,
        ]);
        // BER length = 88 (fits in 1 byte)
        stream.push(88);

        // Partition pack body (88 bytes):
        // MajorVersion = 1
        stream.extend_from_slice(&[0x00, 0x01]);
        // MinorVersion = 3
        stream.extend_from_slice(&[0x00, 0x03]);
        // KAGSize = 512
        stream.extend_from_slice(&[0x00, 0x00, 0x02, 0x00]);
        // ThisPartition = 0
        stream.extend_from_slice(&[0u8; 8]);
        // PreviousPartition = 0
        stream.extend_from_slice(&[0u8; 8]);
        // FooterPartition = 0
        stream.extend_from_slice(&[0u8; 8]);
        // HeaderByteCount = 0
        stream.extend_from_slice(&[0u8; 8]);
        // IndexByteCount = 0
        stream.extend_from_slice(&[0u8; 8]);
        // IndexSID = 0
        stream.extend_from_slice(&[0u8; 4]);
        // BodyOffset = 0
        stream.extend_from_slice(&[0u8; 8]);
        // BodySID = 0
        stream.extend_from_slice(&[0u8; 4]);
        // OperationalPattern UL
        stream.extend_from_slice(&op_ul);
        // EssenceContainers batch: count=0, element_size=16
        stream.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]); // count
        stream.extend_from_slice(&[0x00, 0x00, 0x00, 0x10]); // element_size

        assert_eq!(stream.len(), 16 + 1 + 88);
        stream
    }

    /// SMPTE ST 377-1 §7.1: a valid MXF file starts with a Header Partition Pack key.
    #[test]
    fn valid_header_partition_pack_parsed() {
        // OP1a UL: 060E2B34.04010102.0D010201.01010900
        let op1a: [u8; 16] = [
            0x06, 0x0E, 0x2B, 0x34, 0x04, 0x01, 0x01, 0x02, 0x0D, 0x01, 0x02, 0x01, 0x01, 0x01,
            0x09, 0x00,
        ];
        let stream = make_minimal_mxf_stream(op1a);
        let mut cursor = Cursor::new(stream);
        let info = parse_mxf_header_info_from_reader(&mut cursor).unwrap();

        assert_eq!(info.version, (1, 3));
        assert_eq!(
            info.operational_pattern,
            "urn:smpte:ul:060e2b34.04010102.0d010201.01010900"
        );
        assert!(info.essence_containers.is_empty());
        assert!(info.descriptor.is_none());
    }

    /// SMPTE ST 377-1 §7.1: non-MXF files must be rejected.
    #[test]
    fn non_mxf_data_rejected() {
        let data = vec![0u8; 105];
        let mut cursor = Cursor::new(data);
        assert!(matches!(
            parse_mxf_header_info_from_reader(&mut cursor),
            Err(MxfParseError::NotMxf)
        ));
    }

    /// Body-type partition pack key (key[12] = 0x02) must be rejected — we
    /// only accept header partition packs.
    #[test]
    fn body_partition_pack_rejected() {
        let mut key = vec![
            0x06, 0x0E, 0x2B, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0D, 0x01, 0x02, 0x01, 0x02, 0x02,
            0x04, 0x00, // key[12] = 0x02 = body
        ];
        key.extend_from_slice(&[0u8; 89]);
        let mut cursor = Cursor::new(key);
        assert!(matches!(
            parse_mxf_header_info_from_reader(&mut cursor),
            Err(MxfParseError::NotMxf)
        ));
    }

    /// FIX-4 regression: an oversized partition pack returns
    /// `PartitionPackTooLarge` rather than silently truncating to 4096 bytes.
    /// Pre-fix behaviour was a silent `min(4096)` clamp that could swallow
    /// essence-container data.
    #[test]
    fn oversized_partition_pack_returns_too_large() {
        let mut bytes = Vec::new();
        // Valid header partition pack key.
        bytes.extend_from_slice(&[
            0x06, 0x0E, 0x2B, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0D, 0x01, 0x02, 0x01, 0x01, 0x01,
            0x09, 0x00,
        ]);
        // BER long-form length = 5000 (above the 4096 cap).
        // 4-byte BER encoding: 0x84 followed by 0x00001388 (5000).
        bytes.extend_from_slice(&[0x84, 0x00, 0x00, 0x13, 0x88]);
        // Body padding so read_exact has bytes to consume if the cap check
        // didn't trip — we only ever need to hit the length check, so the
        // body content doesn't matter.
        bytes.extend(std::iter::repeat_n(0u8, 5000));

        let mut cursor = Cursor::new(bytes);
        assert!(
            matches!(
                parse_mxf_header_info_from_reader(&mut cursor),
                Err(MxfParseError::PartitionPackTooLarge {
                    got: 5000,
                    cap: 4096
                })
            ),
            "expected PartitionPackTooLarge {{ got: 5000, cap: 4096 }}"
        );
    }

    /// SMPTE ST 377-1 §7.1: EssenceContainers batch is correctly parsed.
    #[test]
    fn essence_containers_parsed() {
        let op: [u8; 16] = [
            0x06, 0x0E, 0x2B, 0x34, 0x04, 0x01, 0x01, 0x02, 0x0D, 0x01, 0x02, 0x01, 0x01, 0x01,
            0x09, 0x00,
        ];
        // JPEG 2000 Frame-wrapped container UL
        let ec: [u8; 16] = [
            0x06, 0x0E, 0x2B, 0x34, 0x04, 0x01, 0x01, 0x0D, 0x0D, 0x01, 0x03, 0x01, 0x02, 0x0C,
            0x01, 0x00,
        ];

        let mut stream = Vec::new();
        // Key: Header Partition Pack (Closed and Complete)
        stream.extend_from_slice(&[
            0x06, 0x0E, 0x2B, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0D, 0x01, 0x02, 0x01, 0x01, 0x02,
            0x04, 0x00,
        ]);
        // BER length = 88 + 16 = 104 (one essence container)
        stream.push(104);

        // Fixed fields (80 bytes): versions + padding to OP
        stream.extend_from_slice(&[0x00, 0x01]); // MajorVersion = 1
        stream.extend_from_slice(&[0x00, 0x03]); // MinorVersion = 3
        stream.extend_from_slice(&[0x00, 0x00, 0x02, 0x00]); // KAGSize
        stream.extend_from_slice(&[0u8; 8 * 5 + 4 + 8 + 4]); // padding to OP offset
        stream.extend_from_slice(&op); // OperationalPattern at offset 68
                                       // EssenceContainers batch: count=1, element_size=16, then 1 UL
        stream.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]); // count
        stream.extend_from_slice(&[0x00, 0x00, 0x00, 0x10]); // element_size
        stream.extend_from_slice(&ec);

        let mut cursor = Cursor::new(stream);
        let info = parse_mxf_header_info_from_reader(&mut cursor).unwrap();

        assert_eq!(info.essence_containers.len(), 1);
        assert_eq!(
            info.essence_containers[0],
            "urn:smpte:ul:060e2b34.0401010d.0d010301.020c0100"
        );
    }

    /// The essence container batch is read as the essence checks read it:
    /// `count` ULs of 16 bytes, whatever the item length says, so the list
    /// is empty only when the count is 0 (ST 377-1 §7.1,
    /// NoEssenceContainers); a count the pack cannot hold makes the pack
    /// unreadable.
    #[test]
    fn the_batch_is_read_by_its_count() {
        let batch = |count: u32, size: u32| {
            let mut stream = make_minimal_mxf_stream(OP1A);
            stream.truncate(16 + 1 + 80);
            stream[16] = 104;
            stream.extend_from_slice(&count.to_be_bytes());
            stream.extend_from_slice(&size.to_be_bytes());
            stream.extend_from_slice(&[
                0x06, 0x0E, 0x2B, 0x34, 4, 1, 1, 0x0D, 0x0D, 1, 3, 1, 2, 0x0C, 1, 0,
            ]);
            parse_mxf_header_info_from_reader(&mut Cursor::new(stream))
        };
        assert_eq!(batch(1, 16).unwrap().essence_containers.len(), 1);
        assert_eq!(batch(1, 15).unwrap().essence_containers.len(), 1);
        assert!(batch(0, 16).unwrap().essence_containers.is_empty());
        assert!(matches!(
            batch(2, 16),
            Err(MxfParseError::PartitionPackTooShort {
                got: 104,
                need: 120
            })
        ));
    }

    /// Real MXF files from the test corpus parse without error.
    #[test]
    #[ignore = "requires test-data MXF files (large)"]
    fn real_meridian_mxf_parses() {
        let Some(path) = std::fs::read_dir("../../test-data/MERIDIAN_161006")
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.to_string_lossy().ends_with("161006_00.mxf"))
        else {
            return; // skip if test data not present
        };
        let info = parse_mxf_header_info(&path).unwrap();
        assert!(!info.operational_pattern.is_empty());
        println!("OP: {}", info.operational_pattern);
        for ec in &info.essence_containers {
            println!("EC: {ec}");
        }
    }

    const OP1A: [u8; 16] = [
        0x06, 0x0E, 0x2B, 0x34, 0x04, 0x01, 0x01, 0x02, 0x0D, 0x01, 0x02, 0x01, 0x01, 0x01, 0x09,
        0x00,
    ];

    /// ST 377-1 §6.5: the header partition pack is found past a Run-In, so a
    /// file with one is not "not MXF" (its Run-In is a §6.2.1 matter).
    #[test]
    fn header_partition_pack_after_run_in_is_parsed() {
        for run_in in [1usize, 512, MAX_RUN_IN] {
            let mut stream = vec![0u8; run_in];
            stream.extend(make_minimal_mxf_stream(OP1A));
            let info = parse_mxf_header_info_from_reader(&mut Cursor::new(stream))
                .unwrap_or_else(|e| panic!("run-in {run_in}: {e}"));
            assert_eq!(info.version, (1, 3));
        }
    }

    /// A Run-In of 65536 bytes or more is past the bound: not MXF.
    #[test]
    fn run_in_past_the_bound_is_not_mxf() {
        let mut stream = vec![0u8; MAX_RUN_IN + 1];
        stream.extend(make_minimal_mxf_stream(OP1A));
        assert!(matches!(
            parse_mxf_header_info_from_reader(&mut Cursor::new(stream)),
            Err(MxfParseError::NotMxf)
        ));
    }

    /// Arbitrary bytes, with and without a partition key prefix somewhere,
    /// never panic, and the scan stops at the Run-In bound.
    #[test]
    fn run_in_scan_is_total_and_bounded() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for round in 0..64 {
            let len = (next() % 4096) as usize;
            let mut bytes: Vec<u8> = (0..len).map(|_| next() as u8).collect();
            if round % 2 == 0 && len > 40 {
                let at = (next() as usize) % (len - 20);
                bytes[at..at + 11].copy_from_slice(&RUN_IN_KEY_PREFIX);
            }
            let _ = parse_mxf_header_info_from_reader(&mut Cursor::new(bytes));
        }
        // An endless stream: the scan gives up after the bound.
        let mut endless = std::io::repeat(0u8);
        assert!(matches!(
            parse_mxf_header_info_from_reader(&mut endless),
            Err(MxfParseError::NotMxf)
        ));
    }
}
