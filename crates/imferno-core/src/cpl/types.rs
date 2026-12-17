//! CPL-domain types for SMPTE ST 2067-3.

use crate::assetmap::{ImfTypeError, SmpteUl};
use serde::{Deserialize, Serialize};

#[cfg(feature = "typescript")]
use ts_rs::TS;

/// Helper: parse a UL string and return normalized bytes (byte 8 zeroed).
/// Used by `from_ul()` methods on enum types to implement version-agnostic matching.
fn parse_and_normalize_ul(ul: &str) -> Option<[u8; 16]> {
    SmpteUl::parse(ul).ok().map(|u| u.normalized().0)
}

// ─── EditRate ─────────────────────────────────────────────────────────────────

/// A rational frame/sample rate as specified in SMPTE ST 2067-3 §6.
///
/// In XML the value is a space-separated pair: `"60000 1001"`.
/// Common values: `24000/1001` (≈23.976), `24/1`, `25/1`, `30/1`,
/// `30000/1001` (≈29.97), `48000/1`, `96000/1`.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct EditRate {
    pub numerator: u32,
    pub denominator: u32,
}

impl EditRate {
    pub const fn new(numerator: u32, denominator: u32) -> Self {
        debug_assert!(denominator != 0, "EditRate denominator must not be zero");
        Self {
            numerator,
            denominator,
        }
    }

    /// Parse from the XML text form `"<numerator> <denominator>"`.
    pub fn parse(s: &str) -> Result<Self, ImfTypeError> {
        let parts: Vec<&str> = s.split_whitespace().collect();
        if parts.len() != 2 {
            return Err(ImfTypeError::InvalidEditRate(s.to_string()));
        }
        let numerator = parts[0]
            .parse::<u32>()
            .map_err(|_| ImfTypeError::InvalidEditRate(s.to_string()))?;
        let denominator = parts[1]
            .parse::<u32>()
            .map_err(|_| ImfTypeError::InvalidEditRate(s.to_string()))?;
        if denominator == 0 {
            return Err(ImfTypeError::InvalidEditRate(s.to_string()));
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    /// Whether the two rates are the same rational number: `48000/2002`
    /// equals `24000/1001` (the derived `PartialEq` compares the fields).
    pub fn same_rate(self, other: EditRate) -> bool {
        u64::from(self.numerator) * u64::from(other.denominator)
            == u64::from(other.numerator) * u64::from(self.denominator)
    }

    /// Returns the rate as a floating-point value.
    pub fn as_f64(self) -> f64 {
        self.numerator as f64 / self.denominator as f64
    }

    /// Format for display, e.g. `"23.976"` or `"24"`.
    pub fn display(self) -> String {
        let f = self.as_f64();
        if (f.fract()).abs() < 0.001 {
            format!("{}", f as u32)
        } else {
            format!("{:.3}", f)
        }
    }
}

impl std::fmt::Display for EditRate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

// ─── LanguageTag ──────────────────────────────────────────────────────────────

/// An RFC 5646 language tag, e.g. `"en"`, `"fr-CA"`, `"zh-Hant"`.
///
/// Validation is minimal (non-empty, trimmed). Full BCP 47 validation is out
/// of scope for the parser layer.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct LanguageTag(String);

impl LanguageTag {
    /// Construct a `LanguageTag` from a known-valid tag string (no validation).
    pub fn new(tag: impl Into<String>) -> Self {
        Self(tag.into())
    }

    pub fn parse(s: &str) -> Result<Self, ImfTypeError> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err(ImfTypeError::InvalidLanguageTag(s.to_string()));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

impl std::fmt::Display for LanguageTag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

// ─── Resolution ───────────────────────────────────────────────────────────────

/// Pixel dimensions.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

impl Resolution {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

impl std::fmt::Display for Resolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}

// ─── ContentKind ──────────────────────────────────────────────────────────────

/// IMF composition content kind per SMPTE ST 2067-3 §6.13.
///
/// The `Other` variant preserves unrecognised values so parsers remain
/// forward-compatible with new SMPTE registrations.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub enum ContentKind {
    Feature,
    Trailer,
    Test,
    Promo,
    Teaser,
    RatingBump,
    Advertisement,
    Episode,
    Short,
    Commercial,
    PublicServiceAnnouncement,
    /// Unrecognised value; the original string is preserved.
    Other(String),
}

impl ContentKind {
    pub fn parse(s: &str) -> Self {
        match s.trim() {
            "feature" | "Feature" => Self::Feature,
            "trailer" | "Trailer" => Self::Trailer,
            "test" | "Test" => Self::Test,
            "promo" | "Promo" => Self::Promo,
            "teaser" | "Teaser" => Self::Teaser,
            "rating-bump" | "RatingBump" | "ratingbump" => Self::RatingBump,
            "advertisement" | "Advertisement" => Self::Advertisement,
            "episode" | "Episode" => Self::Episode,
            "short" | "Short" => Self::Short,
            "commercial" | "Commercial" => Self::Commercial,
            "public-service-announcement" | "PublicServiceAnnouncement" | "psa" | "PSA" => {
                Self::PublicServiceAnnouncement
            }
            other => Self::Other(other.to_string()),
        }
    }
}

impl std::fmt::Display for ContentKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Feature => write!(f, "Feature"),
            Self::Trailer => write!(f, "Trailer"),
            Self::Test => write!(f, "Test"),
            Self::Promo => write!(f, "Promo"),
            Self::Teaser => write!(f, "Teaser"),
            Self::RatingBump => write!(f, "RatingBump"),
            Self::Advertisement => write!(f, "Advertisement"),
            Self::Episode => write!(f, "Episode"),
            Self::Short => write!(f, "Short"),
            Self::Commercial => write!(f, "Commercial"),
            Self::PublicServiceAnnouncement => write!(f, "PublicServiceAnnouncement"),
            Self::Other(s) => write!(f, "{}", s),
        }
    }
}

// ─── Compile-time UL helper ───────────────────────────────────────────────────

/// Compile-time helper to create UL byte arrays.
#[allow(clippy::too_many_arguments)]
const fn ul_bytes(
    b0: u8,
    b1: u8,
    b2: u8,
    b3: u8,
    b4: u8,
    b5: u8,
    b6: u8,
    b7: u8,
    b8: u8,
    b9: u8,
    b10: u8,
    b11: u8,
    b12: u8,
    b13: u8,
    b14: u8,
    b15: u8,
) -> [u8; 16] {
    [
        b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13, b14, b15,
    ]
}

// ─── ColorPrimaries ───────────────────────────────────────────────────────────

/// Color primaries SMPTE Universal Label, per ST 2067-21:2023 §7.2.4 and SMPTE Registers.
///
/// Discriminating bytes are in positions 13-16 of the UL (last 4 bytes of the
/// 16-byte label), with the common prefix `060e2b34.0401XXXX.04010101.03......`.
/// Byte 8 (the registry version) is masked per ST 298M (Architecture Decision 1).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub enum ColorPrimaries {
    /// ITU-R BT.601-7 625-line system — COLOR.1 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.03020000` (byte 8 masked)
    Bt601_625,
    /// ITU-R BT.601-7 525-line system — COLOR.2 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.03010000` (byte 8 masked)
    Bt601_525,
    /// ITU-R BT.709 / SMPTE 274M — COLOR.3/COLOR.4 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.03030000` (byte 8 masked)
    Bt709,
    /// ITU-R BT.2020 / BT.2100 — COLOR.5/COLOR.7/COLOR.8 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.03040000` (byte 8 masked)
    Bt2020,
    /// DCI P3 (theatre projection, D60 white point)
    /// Canonical UL: `060e2b34.04010100.04010101.03050000` (byte 8 masked)
    DciP3,
    /// P3 D65 (display P3, D65 white point) — COLOR.6 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.03060000` (byte 8 masked)
    P3D65,
    /// ACES primaries and white point (ColorPrimaries_ACES, ST 2065-5:2016
    /// Table 15)
    /// Canonical UL: `060e2b34.04010100.04010101.03070000` (byte 8 masked)
    Aces,
    /// Unrecognised UL; the original string is preserved.
    Unknown(String),
}

/// Canonical UL bytes (byte 8 zeroed) for ColorPrimaries matching.
/// Format: last 4 bytes of normalized 16-byte UL.
const CP_BT601_525: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x03, 0x01, 0x00, 0x00,
);
const CP_BT601_625: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x03, 0x02, 0x00, 0x00,
);
const CP_BT709: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x03, 0x03, 0x00, 0x00,
);
const CP_BT2020: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x03, 0x04, 0x00, 0x00,
);
const CP_DCI_P3: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x03, 0x05, 0x00, 0x00,
);
const CP_P3D65: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x03, 0x06, 0x00, 0x00,
);
const CP_ACES: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x03, 0x07, 0x00, 0x00,
);

impl ColorPrimaries {
    /// Map a SMPTE Color Primaries UL to a `ColorPrimaries` variant.
    ///
    /// Per ST 298M and Architecture Decision 1, byte 8 (registry version) is
    /// masked before matching. This makes the comparison version-agnostic.
    pub fn from_ul(ul: &str) -> Self {
        match parse_and_normalize_ul(ul) {
            Some(norm) => match norm {
                b if b == CP_BT601_525 => Self::Bt601_525,
                b if b == CP_BT601_625 => Self::Bt601_625,
                b if b == CP_BT709 => Self::Bt709,
                b if b == CP_BT2020 => Self::Bt2020,
                b if b == CP_DCI_P3 => Self::DciP3,
                b if b == CP_P3D65 => Self::P3D65,
                b if b == CP_ACES => Self::Aces,
                _ => Self::Unknown(ul.to_string()),
            },
            None => Self::Unknown(ul.to_string()),
        }
    }

    pub fn is_wide_gamut(&self) -> bool {
        matches!(self, Self::Bt2020 | Self::DciP3 | Self::P3D65)
    }
}

impl std::fmt::Display for ColorPrimaries {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bt601_625 => write!(f, "BT.601-625"),
            Self::Bt601_525 => write!(f, "BT.601-525"),
            Self::Bt709 => write!(f, "BT.709"),
            Self::Bt2020 => write!(f, "BT.2020"),
            Self::DciP3 => write!(f, "DCI P3"),
            Self::P3D65 => write!(f, "P3 D65"),
            Self::Aces => write!(f, "ACES"),
            Self::Unknown(s) => write!(f, "Unknown({})", s),
        }
    }
}

// ─── TransferCharacteristic ───────────────────────────────────────────────────

/// Opto-electronic transfer function SMPTE Universal Label, per ST 2067-21:2023 §7.2.2.
///
/// Used in `<TransferCharacteristic>` elements in CPL EssenceDescriptors.
/// Byte 8 (registry version) is masked per ST 298M (Architecture Decision 1).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub enum TransferCharacteristic {
    /// Linear (scene-referred, e.g. ACES): TransferCharacteristic_linear,
    /// ST 2065-5:2016 Table 14
    /// Canonical UL: `060e2b34.04010100.04010101.01060000`
    Linear,
    /// ITU-R BT.709 — COLOR.1/2/3 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.01020000`
    Bt709,
    /// SMPTE 240M (legacy 1080i)
    /// Canonical UL: `060e2b34.04010100.04010101.01030000`
    Smpte240M,
    /// xvYCC 709 — COLOR.4 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.01080000`
    XvYcc709,
    /// ITU-R BT.2020 (Annex A) — COLOR.5 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.01090000`
    Bt2020,
    /// SMPTE ST 2084 (PQ / Perceptual Quantiser) — COLOR.6/7 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.010a0000`
    PqSt2084,
    /// ITU-R BT.2100 Hybrid Log-Gamma — COLOR.8 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.010b0000`
    Hlg,
    /// Unrecognised UL; the original string is preserved.
    Unknown(String),
}

/// Canonical UL bytes (byte 8 zeroed) for TransferCharacteristic matching.
const TC_LINEAR: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x01, 0x06, 0x00, 0x00,
);
const TC_BT709: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x01, 0x02, 0x00, 0x00,
);
const TC_240M: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x01, 0x03, 0x00, 0x00,
);
const TC_XVYCC709: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x01, 0x08, 0x00, 0x00,
);
const TC_BT2020: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x01, 0x09, 0x00, 0x00,
);
const TC_PQ: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x01, 0x0a, 0x00, 0x00,
);
const TC_HLG: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x01, 0x0b, 0x00, 0x00,
);

impl TransferCharacteristic {
    /// Map a SMPTE Transfer Characteristic UL to a variant.
    ///
    /// Per ST 298M and Architecture Decision 1, byte 8 is masked before matching.
    pub fn from_ul(ul: &str) -> Self {
        match parse_and_normalize_ul(ul) {
            Some(norm) => match norm {
                b if b == TC_LINEAR => Self::Linear,
                b if b == TC_BT709 => Self::Bt709,
                b if b == TC_240M => Self::Smpte240M,
                b if b == TC_XVYCC709 => Self::XvYcc709,
                b if b == TC_BT2020 => Self::Bt2020,
                b if b == TC_PQ => Self::PqSt2084,
                b if b == TC_HLG => Self::Hlg,
                _ => Self::Unknown(ul.to_string()),
            },
            None => Self::Unknown(ul.to_string()),
        }
    }

    /// Returns `true` for HDR transfer functions (PQ and HLG).
    pub fn is_hdr(&self) -> bool {
        matches!(self, Self::PqSt2084 | Self::Hlg)
    }
}

impl std::fmt::Display for TransferCharacteristic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Linear => write!(f, "Linear"),
            Self::Bt709 => write!(f, "BT.709"),
            Self::Smpte240M => write!(f, "SMPTE 240M"),
            Self::XvYcc709 => write!(f, "xvYCC 709"),
            Self::Bt2020 => write!(f, "BT.2020"),
            Self::PqSt2084 => write!(f, "SMPTE ST 2084 (PQ)"),
            Self::Hlg => write!(f, "HLG"),
            Self::Unknown(s) => write!(f, "Unknown({})", s),
        }
    }
}

// ─── VideoCodec ───────────────────────────────────────────────────────────────

/// Video codec identified by SMPTE PictureEssenceCoding Universal Label.
///
/// Per ST 2067-21:2023 §7.2.5 and Annex F. The full UL-to-codec mapping lives here.
/// Called once at parse time; no runtime string decoding in downstream crates.
///
/// Note: VideoCodec ULs have varying item-specific bytes, so we match on byte
/// patterns rather than exact 16-byte comparisons. Byte 8 is still masked.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub enum VideoCodec {
    /// JPEG 2000 — generic/unspecified profile (ST 422 §A, byte [14]=0x01 without
    /// a recognized broadcast sub-level, or other unspecified node UL).
    /// Not a recognized IMF Application Profile #2E profile.
    Jpeg2000,
    /// JPEG 2000 — IMF 2K profile (ST 422 §A.2, byte [14]=0x02).
    /// Supports stored widths ≤ 2048 per ST 2067-21.
    Jpeg2000Imf2k,
    /// JPEG 2000 — IMF 4K profile (ST 422 §A.3, byte [14]=0x03).
    /// Supports stored widths 2049–4096 per ST 2067-21.
    Jpeg2000Imf4k,
    /// JPEG 2000 — IMF 8K profiles (byte [14]=0x04 Single Tile Lossy, 0x07
    /// Single/Multi-Tile Reversible), at the Mainlevel/Sublevel combinations
    /// ST 2067-21:2026 §6.5.2 Table 5 lists. Only the 2026 edition of
    /// ST 2067-21 permits them.
    Jpeg2000Imf8k,
    /// JPEG 2000 — Broadcast Contribution profile (ST 422 §A.1, byte [14]=0x01,
    /// sub-levels 0x11–0x17). Supports stored widths ≤ 3840 per ST 2067-21.
    Jpeg2000Broadcast,
    /// JPEG 2000 Part 15 — High Throughput (ISO 15444-15, ST 2067-21 §6.2.5).
    /// Only allowed in App #2E from spec year 2021 onward.
    Jpeg2000Ht,
    /// The HT-J2K Picture Coding Scheme node label (03010800, a NODE in the
    /// SMPTE Labels register). ST 2067-21:2023/2026 §6.2.5 require the
    /// leaf label 03010801 ([`VideoCodec::Jpeg2000Ht`]) instead.
    Jpeg2000HtNode,
    /// VC-5 (SMPTE ST 2117)
    Vc5,
    /// MPEG-2 (ISO 13818-2)
    Mpeg2,
    /// H.264 / AVC (ISO 14496-10)
    H264,
    /// H.265 / HEVC (ISO 23008-2)
    H265,
    /// Apple ProRes (used in some IMF Application profiles)
    ProRes,
    /// AV1 (AOMedia Video 1)
    Av1,
    /// ACES uncompressed monoscopic picture coding, without or with alpha
    /// (ST 2065-5:2016 Tables 8 and 9)
    Aces,
    /// Unrecognised UL; the original string is preserved.
    Unknown(String),
}

/// Known PictureEssenceCoding ULs (byte 8 zeroed, last 4 bytes discriminating).
/// Bytes 13-16 of normalized UL (after common prefix 060e2b34.040101XX.04010202.)
///
/// Sources: SMPTE ST 422, ST 2067-21:2023 §6.2.5 + Annex G, test corpus verification.
/// Profile classification follows ST 422 BCP sub-levels (4K / 2K / Broadcast /
/// HT / App2). ULs not matching a recognised App2E profile stay as
/// `Jpeg2000` (generic), which the App2E validator then rejects.
const CODEC_TABLE: &[([u8; 4], VideoCodec)] = &[
    // ── ACES (ST 2065-5:2016 §8.2) ────────────────────────────────────────────
    ([0x03, 0x04, 0x01, 0x00], VideoCodec::Aces),
    ([0x03, 0x04, 0x02, 0x00], VideoCodec::Aces),
    // ── JPEG 2000 generic / unspecified profile ───────────────────────────────
    // byte [14]=0x01, byte [15]=0x00 — J2K node (no specific profile sub-level)
    ([0x03, 0x01, 0x01, 0x00], VideoCodec::Jpeg2000),
    // Note: byte [14]=0x01, byte [15]=0x01 ("Profile 0/1") is NOT a recognised BCP
    // sub-level (valid levels are 0x11–0x17). It's flagged as "Invalid JPEG 2000
    // Profile" downstream. Intentionally absent from this table → maps to Unknown.
    //
    // ── JPEG 2000 Broadcast Contribution profile (ST 422 §A.1) ───────────────
    // byte [14]=0x01, byte [15]=0x11–0x17 (single-tile and multi-tile reversible)
    ([0x03, 0x01, 0x01, 0x11], VideoCodec::Jpeg2000Broadcast), // BCP Single Tile Level 1
    ([0x03, 0x01, 0x01, 0x12], VideoCodec::Jpeg2000Broadcast), // BCP Single Tile Level 2
    ([0x03, 0x01, 0x01, 0x13], VideoCodec::Jpeg2000Broadcast), // BCP Single Tile Level 3
    ([0x03, 0x01, 0x01, 0x14], VideoCodec::Jpeg2000Broadcast), // BCP Single Tile Level 4
    ([0x03, 0x01, 0x01, 0x15], VideoCodec::Jpeg2000Broadcast), // BCP Single Tile Level 5
    ([0x03, 0x01, 0x01, 0x16], VideoCodec::Jpeg2000Broadcast), // BCP Multi-tile Reversible Level 6
    ([0x03, 0x01, 0x01, 0x17], VideoCodec::Jpeg2000Broadcast), // BCP Multi-tile Reversible Level 7
    //
    // ── JPEG 2000 IMF 2K profile (ST 422 §A.2) ───────────────────────────────
    // byte [14]=0x02 — 2K lossy and reversible sub-levels
    ([0x03, 0x01, 0x02, 0x03], VideoCodec::Jpeg2000Imf2k), // M1S1
    ([0x03, 0x01, 0x02, 0x05], VideoCodec::Jpeg2000Imf2k), // M2S1
    ([0x03, 0x01, 0x02, 0x07], VideoCodec::Jpeg2000Imf2k), // M3S1
    ([0x03, 0x01, 0x02, 0x09], VideoCodec::Jpeg2000Imf2k), // M4S1
    ([0x03, 0x01, 0x02, 0x0a], VideoCodec::Jpeg2000Imf2k), // M4S2
    ([0x03, 0x01, 0x02, 0x0c], VideoCodec::Jpeg2000Imf2k), // M5S1
    ([0x03, 0x01, 0x02, 0x0d], VideoCodec::Jpeg2000Imf2k), // M5S2
    ([0x03, 0x01, 0x02, 0x0e], VideoCodec::Jpeg2000Imf2k), // M5S3
    ([0x03, 0x01, 0x02, 0x10], VideoCodec::Jpeg2000Imf2k), // M6S1
    ([0x03, 0x01, 0x02, 0x11], VideoCodec::Jpeg2000Imf2k), // M6S2
    ([0x03, 0x01, 0x02, 0x12], VideoCodec::Jpeg2000Imf2k), // M6S3 (observed in test corpus)
    ([0x03, 0x01, 0x02, 0x13], VideoCodec::Jpeg2000Imf2k), // M6S4
    ([0x03, 0x01, 0x05, 0x02], VideoCodec::Jpeg2000Imf2k), // M1S0 reversible
    ([0x03, 0x01, 0x05, 0x04], VideoCodec::Jpeg2000Imf2k), // M2S0 reversible
    ([0x03, 0x01, 0x05, 0x06], VideoCodec::Jpeg2000Imf2k), // M3S0 reversible
    ([0x03, 0x01, 0x05, 0x08], VideoCodec::Jpeg2000Imf2k), // M4S0 reversible
    ([0x03, 0x01, 0x05, 0x0b], VideoCodec::Jpeg2000Imf2k), // M5S0 reversible
    ([0x03, 0x01, 0x05, 0x0f], VideoCodec::Jpeg2000Imf2k), // M6S0 reversible
    //
    // ── JPEG 2000 IMF 4K profile (ST 422 §A.3) ───────────────────────────────
    // byte [14]=0x03 — 4K lossy sub-levels
    ([0x03, 0x01, 0x03, 0x03], VideoCodec::Jpeg2000Imf4k), // M1S1
    ([0x03, 0x01, 0x03, 0x05], VideoCodec::Jpeg2000Imf4k), // M2S1
    ([0x03, 0x01, 0x03, 0x07], VideoCodec::Jpeg2000Imf4k), // M3S1
    ([0x03, 0x01, 0x03, 0x09], VideoCodec::Jpeg2000Imf4k), // M4S1
    ([0x03, 0x01, 0x03, 0x0a], VideoCodec::Jpeg2000Imf4k), // M4S2
    ([0x03, 0x01, 0x03, 0x0c], VideoCodec::Jpeg2000Imf4k), // M5S1
    ([0x03, 0x01, 0x03, 0x0d], VideoCodec::Jpeg2000Imf4k), // M5S2
    ([0x03, 0x01, 0x03, 0x0e], VideoCodec::Jpeg2000Imf4k), // M5S3
    ([0x03, 0x01, 0x03, 0x10], VideoCodec::Jpeg2000Imf4k), // M6S1 (PHDR variant in corpus)
    ([0x03, 0x01, 0x03, 0x11], VideoCodec::Jpeg2000Imf4k), // M6S2
    ([0x03, 0x01, 0x03, 0x12], VideoCodec::Jpeg2000Imf4k), // M6S3 (observed in test corpus)
    ([0x03, 0x01, 0x03, 0x13], VideoCodec::Jpeg2000Imf4k), // M6S4
    ([0x03, 0x01, 0x03, 0x15], VideoCodec::Jpeg2000Imf4k), // M7S1
    ([0x03, 0x01, 0x03, 0x16], VideoCodec::Jpeg2000Imf4k), // M7S2
    ([0x03, 0x01, 0x03, 0x17], VideoCodec::Jpeg2000Imf4k), // M7S3
    ([0x03, 0x01, 0x03, 0x18], VideoCodec::Jpeg2000Imf4k), // M7S4
    ([0x03, 0x01, 0x03, 0x19], VideoCodec::Jpeg2000Imf4k), // M7S5 (observed in test corpus)
    ([0x03, 0x01, 0x03, 0x1b], VideoCodec::Jpeg2000Imf4k), // M8S1
    ([0x03, 0x01, 0x03, 0x1c], VideoCodec::Jpeg2000Imf4k), // M8S2
    ([0x03, 0x01, 0x03, 0x1d], VideoCodec::Jpeg2000Imf4k), // M8S3
    ([0x03, 0x01, 0x03, 0x1e], VideoCodec::Jpeg2000Imf4k), // M8S4
    ([0x03, 0x01, 0x03, 0x1f], VideoCodec::Jpeg2000Imf4k), // M8S5
    ([0x03, 0x01, 0x03, 0x20], VideoCodec::Jpeg2000Imf4k), // M8S6
    ([0x03, 0x01, 0x06, 0x02], VideoCodec::Jpeg2000Imf4k), // 4K M1S0 reversible
    ([0x03, 0x01, 0x06, 0x04], VideoCodec::Jpeg2000Imf4k), // 4K M2S0 reversible
    ([0x03, 0x01, 0x06, 0x06], VideoCodec::Jpeg2000Imf4k), // 4K M3S0 reversible
    ([0x03, 0x01, 0x06, 0x08], VideoCodec::Jpeg2000Imf4k), // 4K M4S0 reversible
    ([0x03, 0x01, 0x06, 0x0b], VideoCodec::Jpeg2000Imf4k), // 4K M5S0 reversible
    ([0x03, 0x01, 0x06, 0x0f], VideoCodec::Jpeg2000Imf4k), // 4K M6S0 reversible
    ([0x03, 0x01, 0x06, 0x14], VideoCodec::Jpeg2000Imf4k), // 4K M7S0 reversible
    ([0x03, 0x01, 0x06, 0x1a], VideoCodec::Jpeg2000Imf4k), // 4K M8S0 reversible
    //
    // ── JPEG 2000 IMF 8K profiles ─────────────────────────────────────────────
    // ULs copied from the SMPTE Labels register (resources/registers/
    // Labels.xml, entries "8K IMF Single Tile Lossy Profile (Mainlevel m
    // Sublevel s)" = 04010202.030104xx and "8K IMF Single/Multi-Tile
    // Reversible Profile (Mainlevel m Sublevel s)" = 04010202.030107xx).
    // Only the combinations of ST 2067-21:2026 §6.5.2 Table 5 are listed:
    // Mainlevels 1–10; lossy all Sublevels except 0, reversible Sublevel 0
    // only. Other register entries (Mainlevel 0 or 11, other Sublevels)
    // stay Unknown.
    ([0x03, 0x01, 0x04, 0x03], VideoCodec::Jpeg2000Imf8k), // lossy M1S1
    ([0x03, 0x01, 0x04, 0x05], VideoCodec::Jpeg2000Imf8k), // lossy M2S1
    ([0x03, 0x01, 0x04, 0x07], VideoCodec::Jpeg2000Imf8k), // lossy M3S1
    ([0x03, 0x01, 0x04, 0x09], VideoCodec::Jpeg2000Imf8k), // lossy M4S1
    ([0x03, 0x01, 0x04, 0x0a], VideoCodec::Jpeg2000Imf8k), // lossy M4S2
    ([0x03, 0x01, 0x04, 0x0c], VideoCodec::Jpeg2000Imf8k), // lossy M5S1
    ([0x03, 0x01, 0x04, 0x0d], VideoCodec::Jpeg2000Imf8k), // lossy M5S2
    ([0x03, 0x01, 0x04, 0x0e], VideoCodec::Jpeg2000Imf8k), // lossy M5S3
    ([0x03, 0x01, 0x04, 0x10], VideoCodec::Jpeg2000Imf8k), // lossy M6S1
    ([0x03, 0x01, 0x04, 0x11], VideoCodec::Jpeg2000Imf8k), // lossy M6S2
    ([0x03, 0x01, 0x04, 0x12], VideoCodec::Jpeg2000Imf8k), // lossy M6S3
    ([0x03, 0x01, 0x04, 0x13], VideoCodec::Jpeg2000Imf8k), // lossy M6S4
    ([0x03, 0x01, 0x04, 0x15], VideoCodec::Jpeg2000Imf8k), // lossy M7S1
    ([0x03, 0x01, 0x04, 0x16], VideoCodec::Jpeg2000Imf8k), // lossy M7S2
    ([0x03, 0x01, 0x04, 0x17], VideoCodec::Jpeg2000Imf8k), // lossy M7S3
    ([0x03, 0x01, 0x04, 0x18], VideoCodec::Jpeg2000Imf8k), // lossy M7S4
    ([0x03, 0x01, 0x04, 0x19], VideoCodec::Jpeg2000Imf8k), // lossy M7S5
    ([0x03, 0x01, 0x04, 0x1b], VideoCodec::Jpeg2000Imf8k), // lossy M8S1
    ([0x03, 0x01, 0x04, 0x1c], VideoCodec::Jpeg2000Imf8k), // lossy M8S2
    ([0x03, 0x01, 0x04, 0x1d], VideoCodec::Jpeg2000Imf8k), // lossy M8S3
    ([0x03, 0x01, 0x04, 0x1e], VideoCodec::Jpeg2000Imf8k), // lossy M8S4
    ([0x03, 0x01, 0x04, 0x1f], VideoCodec::Jpeg2000Imf8k), // lossy M8S5
    ([0x03, 0x01, 0x04, 0x20], VideoCodec::Jpeg2000Imf8k), // lossy M8S6
    ([0x03, 0x01, 0x04, 0x22], VideoCodec::Jpeg2000Imf8k), // lossy M9S1
    ([0x03, 0x01, 0x04, 0x23], VideoCodec::Jpeg2000Imf8k), // lossy M9S2
    ([0x03, 0x01, 0x04, 0x24], VideoCodec::Jpeg2000Imf8k), // lossy M9S3
    ([0x03, 0x01, 0x04, 0x25], VideoCodec::Jpeg2000Imf8k), // lossy M9S4
    ([0x03, 0x01, 0x04, 0x26], VideoCodec::Jpeg2000Imf8k), // lossy M9S5
    ([0x03, 0x01, 0x04, 0x27], VideoCodec::Jpeg2000Imf8k), // lossy M9S6
    ([0x03, 0x01, 0x04, 0x28], VideoCodec::Jpeg2000Imf8k), // lossy M9S7
    ([0x03, 0x01, 0x04, 0x2a], VideoCodec::Jpeg2000Imf8k), // lossy M10S1
    ([0x03, 0x01, 0x04, 0x2b], VideoCodec::Jpeg2000Imf8k), // lossy M10S2
    ([0x03, 0x01, 0x04, 0x2c], VideoCodec::Jpeg2000Imf8k), // lossy M10S3
    ([0x03, 0x01, 0x04, 0x2d], VideoCodec::Jpeg2000Imf8k), // lossy M10S4
    ([0x03, 0x01, 0x04, 0x2e], VideoCodec::Jpeg2000Imf8k), // lossy M10S5
    ([0x03, 0x01, 0x04, 0x2f], VideoCodec::Jpeg2000Imf8k), // lossy M10S6
    ([0x03, 0x01, 0x04, 0x30], VideoCodec::Jpeg2000Imf8k), // lossy M10S7
    ([0x03, 0x01, 0x04, 0x31], VideoCodec::Jpeg2000Imf8k), // lossy M10S8
    ([0x03, 0x01, 0x07, 0x02], VideoCodec::Jpeg2000Imf8k), // reversible M1S0
    ([0x03, 0x01, 0x07, 0x04], VideoCodec::Jpeg2000Imf8k), // reversible M2S0
    ([0x03, 0x01, 0x07, 0x06], VideoCodec::Jpeg2000Imf8k), // reversible M3S0
    ([0x03, 0x01, 0x07, 0x08], VideoCodec::Jpeg2000Imf8k), // reversible M4S0
    ([0x03, 0x01, 0x07, 0x0b], VideoCodec::Jpeg2000Imf8k), // reversible M5S0
    ([0x03, 0x01, 0x07, 0x0f], VideoCodec::Jpeg2000Imf8k), // reversible M6S0
    ([0x03, 0x01, 0x07, 0x14], VideoCodec::Jpeg2000Imf8k), // reversible M7S0
    ([0x03, 0x01, 0x07, 0x1a], VideoCodec::Jpeg2000Imf8k), // reversible M8S0
    ([0x03, 0x01, 0x07, 0x21], VideoCodec::Jpeg2000Imf8k), // reversible M9S0
    ([0x03, 0x01, 0x07, 0x29], VideoCodec::Jpeg2000Imf8k), // reversible M10S0
    //
    // ── JPEG 2000 HT (ISO 15444-15, ST 2067-21 §6.2.5 + Annex I) ──────────
    ([0x03, 0x01, 0x08, 0x00], VideoCodec::Jpeg2000HtNode), // HT-J2K node label
    ([0x03, 0x01, 0x08, 0x01], VideoCodec::Jpeg2000Ht),     // HT-J2K (ST 2067-21 §6.2.5)
    // ── VC-5 (ST 2117) ──────────────────────────────────────────────────────
    ([0x03, 0x05, 0x00, 0x00], VideoCodec::Vc5), // VC-5 (observed in test corpus)
    // ── MPEG-2 (ISO 13818-2) ────────────────────────────────────────────────
    ([0x01, 0x02, 0x01, 0x01], VideoCodec::Mpeg2),
    ([0x01, 0x02, 0x01, 0x02], VideoCodec::Mpeg2),
    ([0x03, 0x02, 0x00, 0x00], VideoCodec::Mpeg2),
    // ── H.264 / AVC (ISO 14496-10) ──────────────────────────────────────────
    ([0x01, 0x02, 0x01, 0x0a], VideoCodec::H264),
    ([0x01, 0x02, 0x01, 0x0b], VideoCodec::H264),
    // ── H.265 / HEVC (ISO 23008-2) ──────────────────────────────────────────
    ([0x01, 0x02, 0x01, 0x10], VideoCodec::H265),
    // ── Apple ProRes (SMPTE RDD 44) ──────────────────────────────────────────
    // Bytes 13-16 of PictureEssenceCoding UL: 060e2b34.0401010d.04010202.0306XXYY
    ([0x03, 0x06, 0x03, 0x00], VideoCodec::ProRes), // Generic
    ([0x03, 0x06, 0x03, 0x01], VideoCodec::ProRes), // ProRes 422 Proxy
    ([0x03, 0x06, 0x03, 0x02], VideoCodec::ProRes), // ProRes 422 LT
    ([0x03, 0x06, 0x03, 0x03], VideoCodec::ProRes), // ProRes 422
    ([0x03, 0x06, 0x03, 0x04], VideoCodec::ProRes), // ProRes 422 HQ
    ([0x03, 0x06, 0x03, 0x05], VideoCodec::ProRes), // ProRes 4444
    ([0x03, 0x06, 0x03, 0x06], VideoCodec::ProRes), // ProRes 4444 XQ
];

impl VideoCodec {
    /// Returns `true` if this codec is in the JPEG 2000 family (standard or HT).
    ///
    /// Includes all recognized J2K profile variants (Generic, IMF 2K, IMF 4K, Broadcast, HT).
    /// ST 2067-21 §6.2.5 requires JPEG 2000; the App2E validator further restricts which
    /// profile sub-variants are allowed.
    pub fn is_jpeg2000_family(&self) -> bool {
        matches!(
            self,
            Self::Jpeg2000
                | Self::Jpeg2000Imf2k
                | Self::Jpeg2000Imf4k
                | Self::Jpeg2000Imf8k
                | Self::Jpeg2000Broadcast
                | Self::Jpeg2000Ht
                | Self::Jpeg2000HtNode
        )
    }

    /// Map a SMPTE PictureEssenceCoding UL to a `VideoCodec` variant.
    ///
    /// Byte 8 (registry version) is masked per ST 298M.
    /// Matching is table-based against normalized last-4-byte patterns.
    pub fn from_ul(ul: &str) -> Self {
        let norm = match parse_and_normalize_ul(ul) {
            Some(n) => n,
            None => return Self::Unknown(ul.to_string()),
        };

        // Verify the UL is in the Picture Coding parameter space
        // Bytes 9-12 should be [04, 01, 02, 02]
        if norm[8..12] != [0x04, 0x01, 0x02, 0x02] {
            return Self::Unknown(ul.to_string());
        }

        // Match last 4 bytes against the codec table
        let tail = [norm[12], norm[13], norm[14], norm[15]];
        for (pattern, codec) in CODEC_TABLE {
            if tail == *pattern {
                return codec.clone();
            }
        }

        Self::Unknown(ul.to_string())
    }
}

impl std::fmt::Display for VideoCodec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Jpeg2000 => write!(f, "JPEG 2000"),
            Self::Jpeg2000Imf2k => write!(f, "JPEG 2000 IMF 2K"),
            Self::Jpeg2000Imf4k => write!(f, "JPEG 2000 IMF 4K"),
            Self::Jpeg2000Imf8k => write!(f, "JPEG 2000 IMF 8K"),
            Self::Jpeg2000Broadcast => write!(f, "JPEG 2000 Broadcast"),
            Self::Jpeg2000Ht => write!(f, "JPEG 2000 HT"),
            Self::Jpeg2000HtNode => write!(f, "JPEG 2000 HT (node label)"),
            Self::Vc5 => write!(f, "VC-5"),
            Self::Mpeg2 => write!(f, "MPEG-2"),
            Self::H264 => write!(f, "H.264/AVC"),
            Self::H265 => write!(f, "H.265/HEVC"),
            Self::ProRes => write!(f, "ProRes"),
            Self::Av1 => write!(f, "AV1"),
            Self::Aces => write!(f, "ACES"),
            Self::Unknown(s) => write!(f, "Unknown({})", s),
        }
    }
}

// ─── CodingEquations ─────────────────────────────────────────────────────────

/// Coding equations SMPTE Universal Label, per ST 2067-21:2023 §7.2.3.
///
/// Defines the Y'C'BC'R matrix coefficients. Required for CDCI descriptors;
/// R'G'B' descriptors (COLOR.6) do not use CodingEquations.
/// Byte 8 (registry version) is masked per ST 298M (Architecture Decision 1).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub enum CodingEquations {
    /// ITU-R BT.601 — COLOR.1/COLOR.2 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.02010000`
    Bt601,
    /// ITU-R BT.709 — COLOR.3/COLOR.4 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.02020000`
    Bt709,
    /// ITU-R BT.2020 Non-Constant Luminance (Annex D) — COLOR.5/7/8 per ST 2067-21:2023 Table 3
    /// Canonical UL: `060e2b34.04010100.04010101.02060000`
    Bt2020Ncl,
    /// Unrecognised UL; the original string is preserved.
    Unknown(String),
}

/// Canonical UL bytes (byte 8 zeroed) for CodingEquations matching.
const CE_BT601: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x02, 0x01, 0x00, 0x00,
);
const CE_BT709: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x02, 0x02, 0x00, 0x00,
);
const CE_BT2020NCL: [u8; 16] = ul_bytes(
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x04, 0x01, 0x01, 0x01, 0x02, 0x06, 0x00, 0x00,
);

impl CodingEquations {
    /// Map a SMPTE Coding Equations UL to a variant.
    ///
    /// Per ST 298M and Architecture Decision 1, byte 8 is masked before matching.
    pub fn from_ul(ul: &str) -> Self {
        match parse_and_normalize_ul(ul) {
            Some(norm) => match norm {
                b if b == CE_BT601 => Self::Bt601,
                b if b == CE_BT709 => Self::Bt709,
                b if b == CE_BT2020NCL => Self::Bt2020Ncl,
                _ => Self::Unknown(ul.to_string()),
            },
            None => Self::Unknown(ul.to_string()),
        }
    }
}

impl std::fmt::Display for CodingEquations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bt601 => write!(f, "BT.601"),
            Self::Bt709 => write!(f, "BT.709"),
            Self::Bt2020Ncl => write!(f, "BT.2020 NCL"),
            Self::Unknown(s) => write!(f, "Unknown({})", s),
        }
    }
}

// ─── McaTagSymbol ─────────────────────────────────────────────────────────────

/// The MCATagSymbol of a soundfield group label (SMPTE ST 377-4 §6.3.3).
///
/// ST 2067-2 §5.3.6.6 (Table 8) sets it to the ST 2067-8 symbol prepended
/// with "sg"; ST 2067-8 §6 takes in the soundfield groups of ST 428-12. An
/// IAB soundfield label carries "IAB" (ST 2067-201 §5.10.4). The symbol is
/// matched as written: ST 428-12 §5.4 has implementations encode it exactly,
/// so "SG51" or " sg51" is [`McaTagSymbol::Other`].
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub enum McaTagSymbol {
    // ── ST 428-12 Table 3 ────────────────────────────────────────────────────
    /// "sg51": 5.1 (L, C, R, Ls, Rs, LFE)
    Sg51,
    /// "sg71": 7.1DS (L, C, R, Lss, Rss, Lrs, Rrs, LFE)
    Sg71,
    /// "sgSDS": 7.1SDS (L, Lc, C, Rc, R, Ls, Rs, LFE)
    SgSds,
    /// "sg61": 6.1 (L, R, C, Lss, Rss, Cs, LFE)
    Sg61,
    /// "sgM": 1.0 Monaural (C)
    SgM,
    // ── ST 2067-8 Table 3 ────────────────────────────────────────────────────
    /// "sgST": Standard Stereo (L, R)
    SgSt,
    /// "sgDM": Dual Mono (M1, M2)
    SgDm,
    /// "sgDNS": Discrete Numbered Sources (any number of channels)
    SgDns,
    /// "sg30": 3.0 (L, C, R)
    Sg30,
    /// "sg40": 4.0 (L, C, R, S)
    Sg40,
    /// "sg50": 5.0 (L, C, R, Ls, Rs)
    Sg50,
    /// "sg60": 6.0 (L, C, R, Ls, Rs, Cs)
    Sg60,
    /// "sg70": 7.0 DS (L, C, R, Lss, Rss, Rls, Rrs)
    Sg70,
    /// "sgLtRt": Lt-Rt (Lt, Rt)
    SgLtRt,
    /// "sg51EX": 5.1EX (L, C, R, Lst, Rst, LFE)
    Sg51Ex,
    /// "sgHA": Hearing Accessibility
    SgHa,
    /// "sgVA": Visual Accessibility
    SgVa,
    // ── ST 2067-201 ──────────────────────────────────────────────────────────
    /// "IAB": Immersive Audio Bitstream
    Iab,
    /// Any other symbol, as written.
    Other(String),
}

impl McaTagSymbol {
    /// The symbol exactly as written (an MCATagSymbol is a UTF16String).
    pub fn parse(s: &str) -> Self {
        match s {
            "sg51" => Self::Sg51,
            "sg71" => Self::Sg71,
            "sgSDS" => Self::SgSds,
            "sg61" => Self::Sg61,
            "sgM" => Self::SgM,
            "sgST" => Self::SgSt,
            "sgDM" => Self::SgDm,
            "sgDNS" => Self::SgDns,
            "sg30" => Self::Sg30,
            "sg40" => Self::Sg40,
            "sg50" => Self::Sg50,
            "sg60" => Self::Sg60,
            "sg70" => Self::Sg70,
            "sgLtRt" => Self::SgLtRt,
            "sg51EX" => Self::Sg51Ex,
            "sgHA" => Self::SgHa,
            "sgVA" => Self::SgVa,
            "IAB" => Self::Iab,
            other => Self::Other(other.to_string()),
        }
    }

    /// The symbol as it is written in the descriptor.
    pub fn symbol(&self) -> &str {
        match self {
            Self::Sg51 => "sg51",
            Self::Sg71 => "sg71",
            Self::SgSds => "sgSDS",
            Self::Sg61 => "sg61",
            Self::SgM => "sgM",
            Self::SgSt => "sgST",
            Self::SgDm => "sgDM",
            Self::SgDns => "sgDNS",
            Self::Sg30 => "sg30",
            Self::Sg40 => "sg40",
            Self::Sg50 => "sg50",
            Self::Sg60 => "sg60",
            Self::Sg70 => "sg70",
            Self::SgLtRt => "sgLtRt",
            Self::Sg51Ex => "sg51EX",
            Self::SgHa => "sgHA",
            Self::SgVa => "sgVA",
            Self::Iab => "IAB",
            Self::Other(s) => s,
        }
    }

    /// The number of audio channels of the soundfield group, from the
    /// Audio Channels column of its table; `None` where the group has no
    /// fixed set (DNS, HA, VA, IAB, or an unknown symbol).
    pub fn channel_count(&self) -> Option<u32> {
        Some(match self {
            Self::SgM => 1,
            Self::SgSt | Self::SgDm | Self::SgLtRt => 2,
            Self::Sg30 => 3,
            Self::Sg40 => 4,
            Self::Sg50 => 5,
            Self::Sg51 | Self::Sg60 | Self::Sg51Ex => 6,
            Self::Sg61 | Self::Sg70 => 7,
            Self::Sg71 | Self::SgSds => 8,
            Self::SgDns | Self::SgHa | Self::SgVa | Self::Iab | Self::Other(_) => return None,
        })
    }
}

/// The Name of the soundfield group in its table; an unknown symbol as written.
impl std::fmt::Display for McaTagSymbol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Sg51 => "5.1",
            Self::Sg71 => "7.1DS",
            Self::SgSds => "7.1SDS",
            Self::Sg61 => "6.1",
            Self::SgM => "Monaural",
            Self::SgSt => "Standard Stereo",
            Self::SgDm => "Dual Mono",
            Self::SgDns => "Discrete Numbered Sources",
            Self::Sg30 => "3.0",
            Self::Sg40 => "4.0",
            Self::Sg50 => "5.0",
            Self::Sg60 => "6.0",
            Self::Sg70 => "7.0 DS",
            Self::SgLtRt => "Lt-Rt",
            Self::Sg51Ex => "5.1EX",
            Self::SgHa => "Hearing Accessibility",
            Self::SgVa => "Visual Accessibility",
            Self::Iab => "IAB",
            Self::Other(s) => s,
        })
    }
}

// ─── MarkerLabel ──────────────────────────────────────────────────────────────

/// CPL composition marker labels per SMPTE ST 2067-3 §7.4.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub enum MarkerLabel {
    /// First Frame Of Content
    Ffoc,
    /// Last Frame Of Content
    Lfoc,
    /// First Frame After Credits
    Ffac,
    /// Last Frame After Credits
    Lfac,
    /// First Frame of Moving Content (title card start)
    Ffmc,
    /// Last Frame of Moving Content (title card end)
    Lfmc,
    /// First Frame of Title
    Ffhc,
    /// Last Frame of Title
    Lfhc,
    /// Unrecognised; the original string is preserved.
    Other(String),
}

impl MarkerLabel {
    /// The Label text as written: the element is an `xs:string`, so
    /// surrounding whitespace is part of the value and " FFOC " is not FFOC.
    pub fn parse(s: &str) -> Self {
        match s {
            "FFOC" => Self::Ffoc,
            "LFOC" => Self::Lfoc,
            "FFAC" => Self::Ffac,
            "LFAC" => Self::Lfac,
            "FFMC" => Self::Ffmc,
            "LFMC" => Self::Lfmc,
            "FFHC" => Self::Ffhc,
            "LFHC" => Self::Lfhc,
            other => Self::Other(other.to_string()),
        }
    }
}

impl std::fmt::Display for MarkerLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ffoc => write!(f, "FFOC"),
            Self::Lfoc => write!(f, "LFOC"),
            Self::Ffac => write!(f, "FFAC"),
            Self::Lfac => write!(f, "LFAC"),
            Self::Ffmc => write!(f, "FFMC"),
            Self::Lfmc => write!(f, "LFMC"),
            Self::Ffhc => write!(f, "FFHC"),
            Self::Lfhc => write!(f, "LFHC"),
            Self::Other(s) => write!(f, "{}", s),
        }
    }
}

// ─── Namespace / Spec Version ─────────────────────────────────────────────────

/// The detected SMPTE spec version of a CPL document, derived from its root xmlns.
///
/// Different spec versions have different schema constraints. The namespace URI
/// in the root element is the authoritative signal for which spec edition applies.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub enum CplNamespace {
    /// SMPTE ST 2067-3:2013 — `http://www.smpte-ra.org/schemas/2067-3/2013`
    #[default]
    Smpte2067_3_2013,
    /// SMPTE ST 2067-3:2016 — `http://www.smpte-ra.org/schemas/2067-3/2016`
    ///
    /// Also covers ST 2067-3:2020 in practice: the canonical
    /// `st2067-3a-2020.xsd` reuses the 2016 namespace and is byte-identical
    /// to the 2016 schema apart from its header text. Real-world 2020-era
    /// CPLs declare this namespace.
    Smpte2067_3_2016,
    /// DCI era — `http://www.smpte-ra.org/schemas/429-7/2006/CPL`
    Dci429_7,
    /// Unrecognised namespace; the original URI is preserved.
    Unknown(String),
}

impl CplNamespace {
    /// Detect CPL spec version from a namespace URI.
    pub fn from_uri(uri: &str) -> Self {
        match uri.trim() {
            "http://www.smpte-ra.org/schemas/2067-3/2013" => Self::Smpte2067_3_2013,
            "http://www.smpte-ra.org/schemas/2067-3/2016" => Self::Smpte2067_3_2016,
            "http://www.smpte-ra.org/schemas/429-7/2006/CPL" => Self::Dci429_7,
            other => Self::Unknown(other.to_string()),
        }
    }

    /// Returns the normative spec document identifier (e.g., "ST 2067-3:2020").
    pub fn spec_id(&self) -> &str {
        match self {
            Self::Smpte2067_3_2013 => "ST 2067-3:2013",
            Self::Smpte2067_3_2016 => "ST 2067-3:2016",
            Self::Dci429_7 => "ST 429-7:2006",
            Self::Unknown(_) => "Unknown",
        }
    }

    /// Returns the spec edition year for known namespaces.
    pub fn year(&self) -> Option<u16> {
        match self {
            Self::Smpte2067_3_2013 => Some(2013),
            Self::Smpte2067_3_2016 => Some(2016),
            Self::Dci429_7 => Some(2006),
            Self::Unknown(_) => None,
        }
    }
}

impl std::fmt::Display for CplNamespace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Smpte2067_3_2013 => write!(f, "http://www.smpte-ra.org/schemas/2067-3/2013"),
            Self::Smpte2067_3_2016 => write!(f, "http://www.smpte-ra.org/schemas/2067-3/2016"),
            Self::Dci429_7 => write!(f, "http://www.smpte-ra.org/schemas/429-7/2006/CPL"),
            Self::Unknown(s) => write!(f, "{}", s),
        }
    }
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    // ── EditRate ──────────────────────────────────────────────────────────────

    /// SMPTE ST 2067-3 §6: EditRate is a rational number expressed as "num den".
    #[test]
    fn edit_rate_parse_valid() {
        let r = EditRate::parse("24000 1001").unwrap();
        assert_eq!(r.numerator, 24000);
        assert_eq!(r.denominator, 1001);
    }

    #[test]
    fn edit_rate_parse_integer() {
        let r = EditRate::parse("25 1").unwrap();
        assert_eq!(r.numerator, 25);
        assert_eq!(r.denominator, 1);
        assert_eq!(r.display(), "25");
    }

    #[test]
    fn edit_rate_parse_invalid() {
        assert!(EditRate::parse("24").is_err());
        assert!(EditRate::parse("24 0").is_err()); // zero denominator
        assert!(EditRate::parse("").is_err());
    }

    #[test]
    fn edit_rate_display() {
        let r = EditRate::new(24000, 1001);
        assert_eq!(r.to_string(), "24000/1001");
        assert_eq!(r.display(), "23.976");
    }

    // ── LanguageTag ───────────────────────────────────────────────────────────

    /// RFC 5646: language tags must be non-empty.
    #[test]
    fn language_tag_parse_valid() {
        let t = LanguageTag::parse("en").unwrap();
        assert_eq!(t.as_str(), "en");
    }

    #[test]
    fn language_tag_parse_trims_whitespace() {
        let t = LanguageTag::parse("  fr-CA  ").unwrap();
        assert_eq!(t.as_str(), "fr-CA");
    }

    #[test]
    fn language_tag_parse_empty_fails() {
        assert!(LanguageTag::parse("").is_err());
        assert!(LanguageTag::parse("   ").is_err());
    }

    // ── ContentKind ───────────────────────────────────────────────────────────

    #[test]
    fn content_kind_parse_known() {
        assert_eq!(ContentKind::parse("feature"), ContentKind::Feature);
        assert_eq!(ContentKind::parse("Feature"), ContentKind::Feature);
        assert_eq!(ContentKind::parse("trailer"), ContentKind::Trailer);
        assert_eq!(ContentKind::parse("episode"), ContentKind::Episode);
    }

    #[test]
    fn content_kind_parse_unknown() {
        assert_eq!(
            ContentKind::parse("custom-kind"),
            ContentKind::Other("custom-kind".to_string())
        );
    }

    // ── ColorPrimaries ────────────────────────────────────────────────────────

    /// SMPTE ST 2067-21:2023 §7.2.4: ColorPrimaries ULs map to named primaries.
    #[test]
    fn color_primaries_bt709() {
        let cp = ColorPrimaries::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.03030000");
        assert_eq!(cp, ColorPrimaries::Bt709);
    }

    #[test]
    fn color_primaries_bt2020() {
        let cp = ColorPrimaries::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.03040000");
        assert_eq!(cp, ColorPrimaries::Bt2020);
    }

    #[test]
    fn color_primaries_bt601_625() {
        let cp = ColorPrimaries::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.03020000");
        assert_eq!(cp, ColorPrimaries::Bt601_625);
    }

    #[test]
    fn color_primaries_bt601_525() {
        let cp = ColorPrimaries::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.03010000");
        assert_eq!(cp, ColorPrimaries::Bt601_525);
    }

    #[test]
    fn color_primaries_p3d65() {
        let cp = ColorPrimaries::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.03060000");
        assert_eq!(cp, ColorPrimaries::P3D65);
    }

    /// Labels register: 8K IMF Single Tile Lossy ML1 S1 = …030104 03, ML10 S8
    /// = …030104 31; Single/Multi-Tile Reversible ML1 S0 = …030107 02, ML10
    /// S0 = …030107 29. ST 2067-21:2026 Table 5 excludes Mainlevel 0, lossy
    /// Sublevel 0 and reversible Sublevels above 0.
    #[test]
    fn jpeg2000_imf_8k_profile_uls() {
        for ul in [
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010403",
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010431",
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010702",
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010729",
        ] {
            assert_eq!(VideoCodec::from_ul(ul), VideoCodec::Jpeg2000Imf8k, "{ul}");
        }
        for ul in [
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010401",
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010402",
            "urn:smpte:ul:060e2b34.0401010d.04010202.0301072a",
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010732",
        ] {
            assert!(
                matches!(VideoCodec::from_ul(ul), VideoCodec::Unknown(_)),
                "{ul}"
            );
        }
    }

    #[test]
    fn color_primaries_unknown_ul() {
        let cp = ColorPrimaries::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.03ff0000");
        assert!(matches!(cp, ColorPrimaries::Unknown(_)));
    }

    /// Architecture Decision 1: byte 8 (registry version) is masked — version 01 == version 04.
    #[test]
    fn color_primaries_byte8_masked() {
        let v01 = ColorPrimaries::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.03030000");
        let v04 = ColorPrimaries::from_ul("urn:smpte:ul:060e2b34.04010104.04010101.03030000");
        assert_eq!(v01, v04);
        assert_eq!(v01, ColorPrimaries::Bt709);
    }

    // ── TransferCharacteristic ────────────────────────────────────────────────

    /// SMPTE ST 2067-21:2023 §7.2.2: TransferCharacteristic ULs.
    #[test]
    fn transfer_characteristic_pq() {
        let tc =
            TransferCharacteristic::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.010a0000");
        assert_eq!(tc, TransferCharacteristic::PqSt2084);
        assert!(tc.is_hdr());
    }

    #[test]
    fn transfer_characteristic_hlg() {
        let tc =
            TransferCharacteristic::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.010b0000");
        assert_eq!(tc, TransferCharacteristic::Hlg);
        assert!(tc.is_hdr());
    }

    #[test]
    fn transfer_characteristic_bt709() {
        let tc =
            TransferCharacteristic::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.01020000");
        assert_eq!(tc, TransferCharacteristic::Bt709);
        assert!(!tc.is_hdr());
    }

    // ── CodingEquations ───────────────────────────────────────────────────────

    /// SMPTE ST 2067-21:2023 §7.2.3: CodingEquations ULs.
    #[test]
    fn coding_equations_bt601() {
        let ce = CodingEquations::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.02010000");
        assert_eq!(ce, CodingEquations::Bt601);
    }

    #[test]
    fn coding_equations_bt709() {
        let ce = CodingEquations::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.02020000");
        assert_eq!(ce, CodingEquations::Bt709);
    }

    #[test]
    fn coding_equations_bt2020ncl() {
        let ce = CodingEquations::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.02060000");
        assert_eq!(ce, CodingEquations::Bt2020Ncl);
    }

    // ── VideoCodec ────────────────────────────────────────────────────────────

    /// SMPTE ST 422 §A.3: 4K IMF profile UL maps to Jpeg2000Imf4k.
    #[test]
    fn video_codec_jpeg2000_imf4k() {
        let vc = VideoCodec::from_ul("urn:smpte:ul:060e2b34.0401010d.04010202.03010312");
        assert_eq!(vc, VideoCodec::Jpeg2000Imf4k);
        assert!(vc.is_jpeg2000_family());
    }

    /// SMPTE ST 422 §A.2: 2K IMF profile UL maps to Jpeg2000Imf2k.
    #[test]
    fn video_codec_jpeg2000_imf2k() {
        let vc = VideoCodec::from_ul("urn:smpte:ul:060e2b34.0401010d.04010202.03010212");
        assert_eq!(vc, VideoCodec::Jpeg2000Imf2k);
        assert!(vc.is_jpeg2000_family());
    }

    /// SMPTE ST 422 §A.1: BCP Level 5 UL maps to Jpeg2000Broadcast.
    #[test]
    fn video_codec_jpeg2000_broadcast() {
        let vc = VideoCodec::from_ul("urn:smpte:ul:060e2b34.04010107.04010202.03010115");
        assert_eq!(vc, VideoCodec::Jpeg2000Broadcast);
        assert!(vc.is_jpeg2000_family());
    }

    /// Generic J2K node UL (byte [15]=0x00) maps to Jpeg2000 (generic).
    #[test]
    fn video_codec_jpeg2000_generic() {
        let vc = VideoCodec::from_ul("urn:smpte:ul:060e2b34.04010107.04010202.03010100");
        assert_eq!(vc, VideoCodec::Jpeg2000);
        assert!(vc.is_jpeg2000_family());
    }

    /// UL 03010101 (Profile 0/1) is not a recognised App2E profile — maps to Unknown.
    /// Downstream validators flag it as "Invalid JPEG 2000 Profile" (not a BCP sub-level 0x11-0x17).
    #[test]
    fn video_codec_jpeg2000_unrecognized_maps_to_unknown() {
        let vc = VideoCodec::from_ul("urn:smpte:ul:060e2b34.04010107.04010202.03010101");
        assert!(
            matches!(vc, VideoCodec::Unknown(_)),
            "expected Unknown, got {:?}",
            vc
        );
        assert!(!vc.is_jpeg2000_family());
    }

    #[test]
    fn video_codec_jpeg2000_ht() {
        let vc = VideoCodec::from_ul("urn:smpte:ul:060e2b34.04010101.04010202.03010801");
        assert_eq!(vc, VideoCodec::Jpeg2000Ht);
        assert!(vc.is_jpeg2000_family());
    }

    #[test]
    fn video_codec_unknown_non_picture_ul() {
        // UL with wrong bytes 9-12 (not picture coding)
        let vc = VideoCodec::from_ul("urn:smpte:ul:060e2b34.04010101.04010101.03030000");
        assert!(matches!(vc, VideoCodec::Unknown(_)));
    }

    // ── CplNamespace ──────────────────────────────────────────────────────────

    /// SMPTE ST 2067-3:2020 reuses the 2016 namespace per the canonical
    /// `st2067-3a-2020.xsd`. The string `/ns/2067-3/2020` is not a registered
    /// namespace; if it ever appears in the wild it lands in `Unknown`.
    #[test]
    fn cpl_namespace_fake_2020_uri_lands_in_unknown() {
        let ns = CplNamespace::from_uri("http://www.smpte-ra.org/ns/2067-3/2020");
        assert!(matches!(ns, CplNamespace::Unknown(_)));
        assert_eq!(ns.year(), None);
        assert_eq!(ns.spec_id(), "Unknown");
    }

    #[test]
    fn cpl_namespace_from_uri_2016() {
        let ns = CplNamespace::from_uri("http://www.smpte-ra.org/schemas/2067-3/2016");
        assert_eq!(ns, CplNamespace::Smpte2067_3_2016);
    }

    #[test]
    fn cpl_namespace_unknown() {
        let ns = CplNamespace::from_uri("http://example.com/custom");
        assert!(matches!(ns, CplNamespace::Unknown(_)));
        assert_eq!(ns.year(), None);
    }

    // ── McaTagSymbol ─────────────────────────────────────────────────────────

    #[test]
    fn mca_tag_symbol_parse() {
        assert_eq!(McaTagSymbol::parse("IAB"), McaTagSymbol::Iab);
        assert_eq!(McaTagSymbol::parse("sg51"), McaTagSymbol::Sg51);
        assert_eq!(McaTagSymbol::parse("sgSDS"), McaTagSymbol::SgSds);
        assert_eq!(McaTagSymbol::parse("sgLtRt").channel_count(), Some(2));
        // Exact: no folded spellings, no channel symbols.
        for other in ["iab", "Sg51", "51", "sg71DS", "sgMono", "SGST", "chL", "L"] {
            assert_eq!(
                McaTagSymbol::parse(other),
                McaTagSymbol::Other(other.to_string()),
                "{other}"
            );
        }
        // Every named symbol round-trips through symbol().
        for s in [
            "sg51", "sg71", "sgSDS", "sg61", "sgM", "sgST", "sgDM", "sgDNS", "sg30", "sg40",
            "sg50", "sg60", "sg70", "sgLtRt", "sg51EX", "sgHA", "sgVA", "IAB",
        ] {
            let t = McaTagSymbol::parse(s);
            assert!(!matches!(t, McaTagSymbol::Other(_)), "{s}");
            assert_eq!(t.symbol(), s);
        }
        assert_eq!(
            McaTagSymbol::parse("custom"),
            McaTagSymbol::Other("custom".to_string())
        );
    }

    // ── MarkerLabel ───────────────────────────────────────────────────────────

    #[test]
    fn marker_label_parse() {
        assert_eq!(MarkerLabel::parse("FFOC"), MarkerLabel::Ffoc);
        assert_eq!(
            MarkerLabel::parse(" FFOC"),
            MarkerLabel::Other(" FFOC".to_string())
        );
        assert_eq!(
            McaTagSymbol::parse("sgST "),
            McaTagSymbol::Other("sgST ".to_string())
        );
        assert_eq!(MarkerLabel::parse("LFOC"), MarkerLabel::Lfoc);
        assert_eq!(
            MarkerLabel::parse("CUSTOM"),
            MarkerLabel::Other("CUSTOM".to_string())
        );
    }
}
