//! Application Profile #2E — SMPTE ST 2067-21, one validator per edition.
//!
//! Every edition is validated against its own text only:
//!
//! | Edition | ApplicationIdentification (CPL)            | Validator    |
//! |---------|--------------------------------------------|--------------|
//! | 2014    | `http://www.smpte-ra.org/schemas/2067-21/2014` (§7 Table 5)   | [`App2E2014`] |
//! | 2016    | `http://www.smpte-ra.org/schemas/2067-21/2016` (§7.1 Table 8) | [`App2E2016`] |
//! | 2020 + Am1:2020 | `http://www.smpte-ra.org/ns/2067-21/2020` (§7.1 Table 15) | [`App2E2020`] |
//! | 2023    | `http://www.smpte-ra.org/ns/2067-21/2021` (§7.1 Table 15)     | [`App2E2023`] |
//! | 2026    | `http://www.smpte-ra.org/ns/2067-21/5ED` (§8.1 Figure 2)      | [`App2E2026`] |
//!
//! Findings are reported per rule of [`crate::catalogue::st2067_21`]; each
//! rule's edition table says which editions contain it. A check whose rule
//! the validated edition does not contain is not reported (see
//! [`App2E::issue`]), so a validator never reports another edition's rule.
//!
//! The 2014 and 2016 editions also apply ST 2067-20:2013 / :2016 (their
//! §4.1). The checks ST 2067-20 shares with App #2E run a second time
//! reporting the ST 2067-20 rules ([`crate::catalogue::st2067_20`]); the
//! Application #2 validator ([`super::App2`]) runs the same checks.
//!
//! Table numbers in comments below refer to the 2020/2023 editions (which
//! share their numbering) unless stated otherwise; the 2026 edition numbers
//! the same tables one lower from Table 3 on (e.g. Table 8 → Table 7).

mod codestream;
mod descriptor_extras;
mod profile;

pub use codestream::{codestream_issues, read_image_essence, Frame, Frames, ImageEssence, Wrapped};

use super::app2::App2Edition;
use super::{
    cdci_ref_values, component_ref_values, ColorSystem, ConstraintsValidator, QuantizationSystem,
};
use crate::catalogue::{st2067_20, st2067_21};
use crate::cpl::CompositionPlaylist;
use crate::cpl::{CodingEquations, ColorPrimaries, EditRate, TransferCharacteristic};
use crate::diagnostics::{Location, Rule, ValidationIssue};

// ═════════════════════════════════════════════════════════════════════════════
// Editions
// ═════════════════════════════════════════════════════════════════════════════

/// A published edition of SMPTE ST 2067-21.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum App2EEdition {
    /// ST 2067-21:2014 (extends ST 2067-20).
    V2014,
    /// ST 2067-21:2016 (extends ST 2067-20).
    V2016,
    /// ST 2067-21:2020 including Amendment 1:2020 (COLOR.8 / HLG).
    V2020,
    /// ST 2067-21:2023.
    V2023,
    /// ST 2067-21:2026.
    V2026,
}

impl App2EEdition {
    /// Every edition, oldest first.
    pub const ALL: &'static [Self] = &[
        Self::V2014,
        Self::V2016,
        Self::V2020,
        Self::V2023,
        Self::V2026,
    ];

    /// Human-readable edition name.
    pub fn name(&self) -> &'static str {
        match self {
            Self::V2014 => "ST 2067-21:2014",
            Self::V2016 => "ST 2067-21:2016",
            Self::V2020 => "ST 2067-21:2020 (incl. Am1:2020)",
            Self::V2023 => "ST 2067-21:2023",
            Self::V2026 => "ST 2067-21:2026",
        }
    }

    /// The value the edition requires ApplicationIdentification to include:
    /// 2014 §7 Table 5, 2016 §7.1 Table 8, 2020 and 2023 §7.1 Table 15,
    /// 2026 §8.1 Figure 2. Amendment 1:2020 defines no value of its own.
    pub fn application_identification_uri(&self) -> &'static str {
        match self {
            Self::V2014 => "http://www.smpte-ra.org/schemas/2067-21/2014",
            Self::V2016 => "http://www.smpte-ra.org/schemas/2067-21/2016",
            Self::V2020 => "http://www.smpte-ra.org/ns/2067-21/2020",
            Self::V2023 => "http://www.smpte-ra.org/ns/2067-21/2021",
            Self::V2026 => "http://www.smpte-ra.org/ns/2067-21/5ED",
        }
    }

    /// The edition whose ApplicationIdentification value is `uri`.
    pub fn from_application_identification(uri: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|e| e.application_identification_uri() == uri)
    }

    /// The ST 2067-20 edition whose normative provisions apply in addition
    /// (2014 and 2016 §4.1 "unless specified otherwise"): the dated
    /// normative reference of 2014 §3 (ST 2067-20:2013) and 2016 §3
    /// (ST 2067-20:2016). Later editions do not incorporate ST 2067-20.
    pub fn st2067_20(&self) -> Option<App2Edition> {
        match self {
            Self::V2014 => Some(App2Edition::V2013),
            Self::V2016 => Some(App2Edition::V2016),
            Self::V2020 | Self::V2023 | Self::V2026 => None,
        }
    }

    /// The image characteristics 2014 (§5.1 Table 2) and 2016 (§5.1
    /// Table 3) say implementations "shall support". These editions do not
    /// replace ST 2067-20 §5.1.2 ("Image frames shall conform to the
    /// combinations of characteristics allowed in Table 2"), which applies
    /// through §4.1; a frame that fits neither ST 2067-20 Table 2 nor this
    /// table is reported under ST 2067-20 §5.1.2. A frame that fits only
    /// this table is not reported: read literally, §5.1.2 would forbid the
    /// very images this table makes implementations support.
    fn supported_images(&self) -> Option<(&'static str, &'static [ImageColumn])> {
        match self {
            Self::V2014 => Some(("ST 2067-21:2014 §5.1 Table 2", TABLE_2_2014)),
            Self::V2016 => Some(("ST 2067-21:2016 §5.1 Table 3", TABLE_3_2016)),
            Self::V2020 | Self::V2023 | Self::V2026 => None,
        }
    }

    /// HT-J2K (ISO/IEC 15444-15) is listed in the JPEG 2000 table from the
    /// 2023 edition on (2023 §5.5.2 Table 6, 2026 §6.5.2 Table 5); the 2020
    /// Table 6 has no HT column.
    fn allows_ht(&self) -> bool {
        matches!(self, Self::V2023 | Self::V2026)
    }

    /// The 8K IMF profiles are listed only in the 2026 JPEG 2000 table
    /// (§6.5.2 Table 5, 4097..8192 x 1..6224).
    fn allows_8k(&self) -> bool {
        matches!(self, Self::V2026)
    }

    /// The image-characteristics table each image frame shall fit one column
    /// of ("Each image frame shall conform to one of the permitted
    /// combinations"): 2020 and 2023 §5.2 Table 3, 2026 §6.2.1 Table 2.
    ///
    /// 2014 and 2016 have no such sentence of their own: ST 2067-20
    /// §5.1.2 applies through §4.1 (see [`App2EEdition::supported_images`]).
    fn image_characteristics(&self) -> Option<(&'static str, &'static [ImageColumn])> {
        match self {
            Self::V2014 | Self::V2016 => None,
            Self::V2020 => Some(("§5.2 Table 3", TABLE_3_2020_AM1)),
            Self::V2023 => Some(("§5.2 Table 3", TABLE_3_2023)),
            Self::V2026 => Some(("§6.2.1 Table 2", TABLE_2_2026)),
        }
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// Image characteristics tables
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameStructure {
    Progressive,
    Interlaced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sampling {
    S422,
    S444,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColorComponents {
    YCbCr,
    Rgb,
}

/// One column of an image-characteristics table: a combination of
/// characteristics an image frame may have. Ranges are "1..max" (the "a..b"
/// notation includes both ends).
struct ImageColumn {
    label: &'static str,
    max_width: u32,
    max_height: u32,
    colorimetry: &'static [ColorSystem],
    bit_depths: &'static [u32],
    structure: FrameStructure,
    frame_rates: &'static [(u32, u32)],
    sampling: Sampling,
    components: &'static [ColorComponents],
    quantization: &'static [QuantizationSystem],
}

const RATES_INTERLACED: &[(u32, u32)] = &[(25, 1), (30, 1), (30000, 1001)];
const RATES_PROGRESSIVE: &[(u32, u32)] = &[
    (24, 1),
    (24000, 1001),
    (25, 1),
    (30, 1),
    (30000, 1001),
    (50, 1),
    (60, 1),
    (60000, 1001),
];
const RATES_PROGRESSIVE_120: &[(u32, u32)] = &[
    (24, 1),
    (24000, 1001),
    (25, 1),
    (30, 1),
    (30000, 1001),
    (50, 1),
    (60, 1),
    (60000, 1001),
    (120, 1),
];

const COLOR_1_2_3: &[ColorSystem] = &[
    ColorSystem::Color1,
    ColorSystem::Color2,
    ColorSystem::Color3,
];
const DEPTH_8_10: &[u32] = &[8, 10];
const DEPTH_10_12: &[u32] = &[10, 12];
const DEPTH_10_12_16: &[u32] = &[10, 12, 16];
const DEPTH_8_TO_16: &[u32] = &[8, 10, 12, 16];
const YCBCR: &[ColorComponents] = &[ColorComponents::YCbCr];
const RGB: &[ColorComponents] = &[ColorComponents::Rgb];
const YCBCR_OR_RGB: &[ColorComponents] = &[ColorComponents::YCbCr, ColorComponents::Rgb];
const QE1: &[QuantizationSystem] = &[QuantizationSystem::Qe1];
const QE1_QE2: &[QuantizationSystem] = &[QuantizationSystem::Qe1, QuantizationSystem::Qe2];

/// Builds the columns shared by the 2020 (with Am1) and 2023 tables.
macro_rules! table_3_columns {
    ($color5:expr) => {
        &[
            ImageColumn {
                label: "1..1920 x 1..1080 interlaced 4:2:2 Y'C'BC'R COLOR.1/2/3",
                max_width: 1920,
                max_height: 1080,
                colorimetry: COLOR_1_2_3,
                bit_depths: DEPTH_8_10,
                structure: FrameStructure::Interlaced,
                frame_rates: RATES_INTERLACED,
                sampling: Sampling::S422,
                components: YCBCR,
                quantization: QE1,
            },
            ImageColumn {
                label: "1..1920 x 1..1080 progressive 4:4:4 COLOR.1/2/3",
                max_width: 1920,
                max_height: 1080,
                colorimetry: COLOR_1_2_3,
                bit_depths: DEPTH_8_10,
                structure: FrameStructure::Progressive,
                frame_rates: RATES_PROGRESSIVE,
                sampling: Sampling::S444,
                components: YCBCR_OR_RGB,
                quantization: QE1,
            },
            ImageColumn {
                label: "1..3840 x 1..2160 progressive 4:2:2 Y'C'BC'R COLOR.4",
                max_width: 3840,
                max_height: 2160,
                colorimetry: &[ColorSystem::Color4],
                bit_depths: DEPTH_8_10,
                structure: FrameStructure::Progressive,
                frame_rates: RATES_PROGRESSIVE,
                sampling: Sampling::S422,
                components: YCBCR,
                quantization: QE1,
            },
            ImageColumn {
                label: "1..3840 x 1..2160 progressive 4:2:2 Y'C'BC'R COLOR.3",
                max_width: 3840,
                max_height: 2160,
                colorimetry: &[ColorSystem::Color3],
                bit_depths: DEPTH_8_TO_16,
                structure: FrameStructure::Progressive,
                frame_rates: RATES_PROGRESSIVE,
                sampling: Sampling::S422,
                components: YCBCR,
                quantization: QE1,
            },
            ImageColumn {
                label: "1..3840 x 1..2160 progressive 4:2:2 Y'C'BC'R COLOR.5/8",
                max_width: 3840,
                max_height: 2160,
                colorimetry: $color5,
                bit_depths: DEPTH_10_12,
                structure: FrameStructure::Progressive,
                frame_rates: RATES_PROGRESSIVE,
                sampling: Sampling::S422,
                components: YCBCR,
                quantization: QE1,
            },
            ImageColumn {
                label: "1..3840 x 1..2160 progressive 4:2:2 Y'C'BC'R COLOR.7",
                max_width: 3840,
                max_height: 2160,
                colorimetry: &[ColorSystem::Color7],
                bit_depths: DEPTH_10_12_16,
                structure: FrameStructure::Progressive,
                frame_rates: RATES_PROGRESSIVE,
                sampling: Sampling::S422,
                components: YCBCR,
                quantization: QE1,
            },
            ImageColumn {
                label: "1..4096 x 1..3112 progressive 4:4:4 R'G'B' COLOR.3",
                max_width: 4096,
                max_height: 3112,
                colorimetry: &[ColorSystem::Color3],
                bit_depths: DEPTH_8_TO_16,
                structure: FrameStructure::Progressive,
                frame_rates: RATES_PROGRESSIVE_120,
                sampling: Sampling::S444,
                components: RGB,
                quantization: QE1_QE2,
            },
            ImageColumn {
                label: "1..4096 x 1..3112 progressive 4:4:4 R'G'B' COLOR.5/8",
                max_width: 4096,
                max_height: 3112,
                colorimetry: $color5,
                bit_depths: DEPTH_10_12,
                structure: FrameStructure::Progressive,
                frame_rates: RATES_PROGRESSIVE_120,
                sampling: Sampling::S444,
                components: RGB,
                quantization: QE1_QE2,
            },
            ImageColumn {
                label: "1..4096 x 1..3112 progressive 4:4:4 R'G'B' COLOR.6/7",
                max_width: 4096,
                max_height: 3112,
                colorimetry: &[ColorSystem::Color6, ColorSystem::Color7],
                bit_depths: DEPTH_10_12_16,
                structure: FrameStructure::Progressive,
                frame_rates: RATES_PROGRESSIVE_120,
                sampling: Sampling::S444,
                components: RGB,
                quantization: QE1_QE2,
            },
        ]
    };
}

/// ST 2067-21:2020 §5.2 Table 3 (p6) as amended by Amendment 1:2020 §3.2
/// (p3–4), which adds COLOR.8 to the 10/12-bit COLOR.5 columns of the
/// 1..3840 and 1..4096 groups. Pixel bit depth of the COLOR.4 column is
/// 8/10: the 2020 table's 8/10 cell spans the 1..1920 columns and the
/// COLOR.4 column, and the Am1 table lists COLOR.4 with 8/10.
const TABLE_3_2020_AM1: &[ImageColumn] =
    table_3_columns!(&[ColorSystem::Color5, ColorSystem::Color8]);

/// ST 2067-21:2023 §5.2 Table 3 (p7): the 2020 table with Am1 consolidated.
const TABLE_3_2023: &[ImageColumn] = table_3_columns!(&[ColorSystem::Color5, ColorSystem::Color8]);

/// ST 2067-21:2014 §5.1 Table 2 (p5): 1..3840 x 1..2160 progressive 4:2:2
/// Y'C'BC'R QE.1; COLOR.3 and COLOR.4 at 8 or 10 bit, COLOR.5 at 10 bit.
const TABLE_2_2014: &[ImageColumn] = &[
    ImageColumn {
        label: "1..3840 x 1..2160 progressive 4:2:2 Y'C'BC'R COLOR.3/4",
        max_width: 3840,
        max_height: 2160,
        colorimetry: &[ColorSystem::Color3, ColorSystem::Color4],
        bit_depths: DEPTH_8_10,
        structure: FrameStructure::Progressive,
        frame_rates: &[(24, 1), (24000, 1001), (25, 1), (30, 1), (30000, 1001)],
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..3840 x 1..2160 progressive 4:2:2 Y'C'BC'R COLOR.5",
        max_width: 3840,
        max_height: 2160,
        colorimetry: &[ColorSystem::Color5],
        bit_depths: &[10],
        structure: FrameStructure::Progressive,
        frame_rates: &[(24, 1), (24000, 1001), (25, 1), (30, 1), (30000, 1001)],
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
];

/// ST 2067-21:2016 §5.1 Table 3 (p6): 1..3840 x 1..2160 progressive 4:2:2
/// Y'C'BC'R QE.1 (COLOR.3/4 8 or 10 bit, COLOR.5 10 or 12, COLOR.7 10, 12
/// or 16) and 1..4096 x 1..3112 progressive 4:4:4 R'G'B' QE.1 or QE.2 up to
/// 120 frames per second (COLOR.3 8 or 10, COLOR.5 10 or 12, COLOR.6/7 10,
/// 12 or 16).
const TABLE_3_2016: &[ImageColumn] = &[
    ImageColumn {
        label: "1..3840 x 1..2160 progressive 4:2:2 Y'C'BC'R COLOR.3/4",
        max_width: 3840,
        max_height: 2160,
        colorimetry: &[ColorSystem::Color3, ColorSystem::Color4],
        bit_depths: DEPTH_8_10,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..3840 x 1..2160 progressive 4:2:2 Y'C'BC'R COLOR.5",
        max_width: 3840,
        max_height: 2160,
        colorimetry: &[ColorSystem::Color5],
        bit_depths: DEPTH_10_12,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..3840 x 1..2160 progressive 4:2:2 Y'C'BC'R COLOR.7",
        max_width: 3840,
        max_height: 2160,
        colorimetry: &[ColorSystem::Color7],
        bit_depths: DEPTH_10_12_16,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..4096 x 1..3112 progressive 4:4:4 R'G'B' COLOR.3",
        max_width: 4096,
        max_height: 3112,
        colorimetry: &[ColorSystem::Color3],
        bit_depths: DEPTH_8_10,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE_120,
        sampling: Sampling::S444,
        components: RGB,
        quantization: QE1_QE2,
    },
    ImageColumn {
        label: "1..4096 x 1..3112 progressive 4:4:4 R'G'B' COLOR.5",
        max_width: 4096,
        max_height: 3112,
        colorimetry: &[ColorSystem::Color5],
        bit_depths: DEPTH_10_12,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE_120,
        sampling: Sampling::S444,
        components: RGB,
        quantization: QE1_QE2,
    },
    ImageColumn {
        label: "1..4096 x 1..3112 progressive 4:4:4 R'G'B' COLOR.6/7",
        max_width: 4096,
        max_height: 3112,
        colorimetry: &[ColorSystem::Color6, ColorSystem::Color7],
        bit_depths: DEPTH_10_12_16,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE_120,
        sampling: Sampling::S444,
        components: RGB,
        quantization: QE1_QE2,
    },
];

/// ST 2067-20:2013 and :2016 §5.1.2 Table 2 (identical in both editions):
/// 1..1920 x 1..1080, 8 or 10 bit, COLOR.1/2/3 except the QE.2 R'G'B'
/// column (COLOR.3 only).
const TABLE_2_ST2067_20: &[ImageColumn] = &[
    ImageColumn {
        label: "1..1920 x 1..1080 progressive 4:4:4 QE.1 COLOR.1/2/3",
        max_width: 1920,
        max_height: 1080,
        colorimetry: COLOR_1_2_3,
        bit_depths: DEPTH_8_10,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S444,
        components: YCBCR_OR_RGB,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..1920 x 1..1080 progressive 4:4:4 R'G'B' QE.2 COLOR.3",
        max_width: 1920,
        max_height: 1080,
        colorimetry: &[ColorSystem::Color3],
        bit_depths: DEPTH_8_10,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S444,
        components: RGB,
        quantization: &[QuantizationSystem::Qe2],
    },
    ImageColumn {
        label: "1..1920 x 1..1080 progressive 4:2:2 Y'C'BC'R COLOR.1/2/3",
        max_width: 1920,
        max_height: 1080,
        colorimetry: COLOR_1_2_3,
        bit_depths: DEPTH_8_10,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..1920 x 1..1080 interlaced 4:2:2 Y'C'BC'R COLOR.1/2/3",
        max_width: 1920,
        max_height: 1080,
        colorimetry: COLOR_1_2_3,
        bit_depths: DEPTH_8_10,
        structure: FrameStructure::Interlaced,
        frame_rates: RATES_INTERLACED,
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
];

/// ST 2067-21:2026 §6.2.1 Table 2, read from the HTML edition's column
/// spans (10 columns): the 1..1920 group gains a progressive 4:2:2
/// Y'C'BC'R column, COLOR.4 stays at 1..3840 x 1..2160, the other 4:2:2
/// Y'C'BC'R columns go to 1..7680 x 1..4320 and the R'G'B' columns to
/// 1..8192 x 1..6224.
const TABLE_2_2026: &[ImageColumn] = &[
    ImageColumn {
        label: "1..1920 x 1..1080 interlaced 4:2:2 Y'C'BC'R COLOR.1/2/3",
        max_width: 1920,
        max_height: 1080,
        colorimetry: COLOR_1_2_3,
        bit_depths: DEPTH_8_10,
        structure: FrameStructure::Interlaced,
        frame_rates: RATES_INTERLACED,
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..1920 x 1..1080 progressive 4:2:2 Y'C'BC'R COLOR.1/2/3",
        max_width: 1920,
        max_height: 1080,
        colorimetry: COLOR_1_2_3,
        bit_depths: DEPTH_8_10,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..1920 x 1..1080 progressive 4:4:4 COLOR.1/2/3",
        max_width: 1920,
        max_height: 1080,
        colorimetry: COLOR_1_2_3,
        bit_depths: DEPTH_8_10,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S444,
        components: YCBCR_OR_RGB,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..3840 x 1..2160 progressive 4:2:2 Y'C'BC'R COLOR.4",
        max_width: 3840,
        max_height: 2160,
        colorimetry: &[ColorSystem::Color4],
        bit_depths: DEPTH_8_10,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..7680 x 1..4320 progressive 4:2:2 Y'C'BC'R COLOR.3",
        max_width: 7680,
        max_height: 4320,
        colorimetry: &[ColorSystem::Color3],
        bit_depths: DEPTH_8_TO_16,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..7680 x 1..4320 progressive 4:2:2 Y'C'BC'R COLOR.5/8",
        max_width: 7680,
        max_height: 4320,
        colorimetry: &[ColorSystem::Color5, ColorSystem::Color8],
        bit_depths: DEPTH_10_12,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..7680 x 1..4320 progressive 4:2:2 Y'C'BC'R COLOR.7",
        max_width: 7680,
        max_height: 4320,
        colorimetry: &[ColorSystem::Color7],
        bit_depths: DEPTH_10_12_16,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE,
        sampling: Sampling::S422,
        components: YCBCR,
        quantization: QE1,
    },
    ImageColumn {
        label: "1..8192 x 1..6224 progressive 4:4:4 R'G'B' COLOR.3",
        max_width: 8192,
        max_height: 6224,
        colorimetry: &[ColorSystem::Color3],
        bit_depths: DEPTH_8_TO_16,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE_120,
        sampling: Sampling::S444,
        components: RGB,
        quantization: QE1_QE2,
    },
    ImageColumn {
        label: "1..8192 x 1..6224 progressive 4:4:4 R'G'B' COLOR.5/8",
        max_width: 8192,
        max_height: 6224,
        colorimetry: &[ColorSystem::Color5, ColorSystem::Color8],
        bit_depths: DEPTH_10_12,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE_120,
        sampling: Sampling::S444,
        components: RGB,
        quantization: QE1_QE2,
    },
    ImageColumn {
        label: "1..8192 x 1..6224 progressive 4:4:4 R'G'B' COLOR.6/7",
        max_width: 8192,
        max_height: 6224,
        colorimetry: &[ColorSystem::Color6, ColorSystem::Color7],
        bit_depths: DEPTH_10_12_16,
        structure: FrameStructure::Progressive,
        frame_rates: RATES_PROGRESSIVE_120,
        sampling: Sampling::S444,
        components: RGB,
        quantization: QE1_QE2,
    },
];

/// The characteristics of one image descriptor, as far as the descriptor
/// model carries them. `None` means the characteristic cannot be determined
/// (missing or unrecognised item); it then matches any column, and the item
/// itself is reported by the descriptor checks. Stereoscopy is not part of
/// the descriptor model and is not compared.
struct ImageFrame {
    width: Option<u32>,
    height: Option<u32>,
    colorimetry: Option<ColorSystem>,
    bit_depth: Option<u32>,
    structure: Option<FrameStructure>,
    frame_rate: Option<(u32, u32)>,
    sampling: Option<Sampling>,
    components: ColorComponents,
    quantization: Option<QuantizationSystem>,
    /// Used by a stereoscopic Resource. Every table allows stereoscopic
    /// images only in its progressive columns.
    stereoscopic: bool,
}

/// A characteristic of an image frame that differs from a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Characteristic {
    Size,
    Colorimetry,
    BitDepth,
    Structure,
    FrameRate,
    Sampling,
    Components,
    Quantization,
    Stereoscopy,
}

fn reduce_rate(rate: &EditRate) -> Option<(u32, u32)> {
    fn gcd(a: u32, b: u32) -> u32 {
        if b == 0 {
            a
        } else {
            gcd(b, a % b)
        }
    }
    if rate.numerator == 0 || rate.denominator == 0 {
        return None;
    }
    let g = gcd(rate.numerator, rate.denominator);
    Some((rate.numerator / g, rate.denominator / g))
}

/// Half of a reduced rate, reduced again: the frame rate of interlaced
/// content whose SampleRate is the field rate. ST 377-1:2019 G.2.2 makes
/// Sample Rate the rate of the Stored Rectangles, "typically either the
/// rate of fields or frames"; with SeparateFields a Stored Rectangle is one
/// field (ST 2067-21 §6.2.1 Table 9), and the field rate is twice the frame
/// rate (2020/2023 §5.2.2 "Frame Rate", 2026 §6.2.3.5). Working group #33
/// resolution: either value is accepted.
fn half_rate((n, d): (u32, u32)) -> Option<(u32, u32)> {
    reduce_rate(&EditRate::new(n, d.checked_mul(2)?))
}

/// Pixel bit depth and quantization system of an R'G'B' descriptor, from
/// its Component Max Ref / Min Ref (2020/2023 §6.3.2 Table 11, 2026 §7.3.2
/// Table 10). `None` when the values are not in the table.
fn rgba_depth_and_quantization(
    min_ref: Option<u32>,
    max_ref: Option<u32>,
) -> (Option<u32>, Option<QuantizationSystem>) {
    let (Some(min_ref), Some(max_ref)) = (min_ref, max_ref) else {
        return (None, None);
    };
    for qe in [QuantizationSystem::Qe1, QuantizationSystem::Qe2] {
        for depth in [8, 10, 12, 16] {
            if component_ref_values(qe, depth) == Some((min_ref, max_ref)) {
                return (Some(depth), Some(qe));
            }
        }
    }
    (None, None)
}

/// ST 2067-21 §6.2.1 Table 9 (2026 §7.2.1.2 Table 8): image frame height
/// from StoredHeight. For interlaced (SeparateFields) content StoredHeight
/// is one field, i.e. half the frame height.
fn image_frame_height(stored_height: u32, frame_layout: Option<&str>) -> u32 {
    if frame_layout == Some("SeparateFields") {
        stored_height.saturating_mul(2)
    } else {
        stored_height
    }
}

impl ImageColumn {
    fn mismatches(&self, f: &ImageFrame) -> Vec<Characteristic> {
        let mut out = Vec::new();
        if f.width.is_some_and(|w| !(1..=self.max_width).contains(&w))
            || f.height
                .is_some_and(|h| !(1..=self.max_height).contains(&h))
        {
            out.push(Characteristic::Size);
        }
        if f.colorimetry
            .is_some_and(|c| !self.colorimetry.contains(&c))
        {
            out.push(Characteristic::Colorimetry);
        }
        if f.bit_depth.is_some_and(|d| !self.bit_depths.contains(&d)) {
            out.push(Characteristic::BitDepth);
        }
        if f.structure.is_some_and(|s| s != self.structure) {
            out.push(Characteristic::Structure);
        }
        if f.frame_rate.is_some_and(|r| {
            !self.frame_rates.contains(&r)
                && !(f.structure == Some(FrameStructure::Interlaced)
                    && half_rate(r).is_some_and(|h| self.frame_rates.contains(&h)))
        }) {
            out.push(Characteristic::FrameRate);
        }
        if f.sampling.is_some_and(|s| s != self.sampling) {
            out.push(Characteristic::Sampling);
        }
        if !self.components.contains(&f.components) {
            out.push(Characteristic::Components);
        }
        if f.quantization
            .is_some_and(|q| !self.quantization.contains(&q))
        {
            out.push(Characteristic::Quantization);
        }
        if f.stereoscopic && self.structure == FrameStructure::Interlaced {
            out.push(Characteristic::Stereoscopy);
        }
        out
    }
}

fn names<T: std::fmt::Debug>(items: &[T], f: impl Fn(&T) -> String) -> String {
    items.iter().map(f).collect::<Vec<_>>().join(", ")
}

fn rate_name(&(n, d): &(u32, u32)) -> String {
    if d == 1 {
        n.to_string()
    } else {
        format!("{n}/{d}")
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// Validators
// ═════════════════════════════════════════════════════════════════════════════

macro_rules! app2e_validator {
    ($(#[$meta:meta])* $name:ident, $edition:expr, $spec_id:literal) => {
        $(#[$meta])*
        pub struct $name;

        impl ConstraintsValidator for $name {
            fn spec_id(&self) -> &str {
                $spec_id
            }

            fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
                App2E::new($edition).validate(cpl)
            }

            fn st2067_21_edition(&self) -> Option<App2EEdition> {
                Some($edition)
            }
        }
    };
}

app2e_validator!(
    /// ST 2067-21:2014 Application #2E validator.
    App2E2014,
    App2EEdition::V2014,
    "ST 2067-21:2014 (App2E)"
);
app2e_validator!(
    /// ST 2067-21:2016 Application #2E validator.
    App2E2016,
    App2EEdition::V2016,
    "ST 2067-21:2016 (App2E)"
);
app2e_validator!(
    /// ST 2067-21:2020 Application #2E validator, including Amendment 1:2020.
    App2E2020,
    App2EEdition::V2020,
    "ST 2067-21:2020 (App2E)"
);
app2e_validator!(
    /// ST 2067-21:2023 Application #2E validator.
    App2E2023,
    App2EEdition::V2023,
    "ST 2067-21:2023 (App2E)"
);
app2e_validator!(
    /// ST 2067-21:2026 Application #2E validator.
    App2E2026,
    App2EEdition::V2026,
    "ST 2067-21:2026 (App2E)"
);

/// ST 2067-2 §6.1 Table 10: ApplicationIdentification is an `xs:list` of
/// URIs (whitespace-separated). ST 2067-21 requires it to include the
/// edition's value, so test membership rather than equality.
pub(crate) fn application_identification_includes(app_id: &str, uri: &str) -> bool {
    app_id.split_whitespace().any(|item| item == uri)
}

/// The App #2E checks of one edition.
pub struct App2E {
    edition: App2EEdition,
    /// Set when the checks report ST 2067-20 rules instead (see
    /// [`App2E::issue`]).
    st2067_20: Option<St2067_20Scope>,
}

/// The ST 2067-20 edition the shared checks report, and whether they run
/// for an Application #2 CPL (`standalone`) or for the App #2E edition that
/// incorporates it.
#[derive(Debug, Clone, Copy)]
struct St2067_20Scope {
    edition: App2Edition,
    standalone: bool,
}

/// ST 2067-21:2014/2016 §4.1 applies ST 2067-20 "unless specified
/// otherwise". Where the App #2E edition restates an ST 2067-20 rule with
/// its own values, its own rule governs and reports:
/// - 2016 §6.1.4: Picture Essence Coding (ST 2067-20 §6.1.2.1.8);
/// - 2016 §6.2: Component Max/Min Ref from its Table 6 "and Table 10 in
///   SMPTE ST 2067-20" (ST 2067-20 §6.1.2.2.2).
fn specified_otherwise(rule: &Rule<App2EEdition>, edition: App2EEdition) -> bool {
    edition == App2EEdition::V2016
        && [
            st2067_21::PictureEssenceCoding.name,
            st2067_21::PictureEssenceCodingRsiz.name,
            st2067_21::ComponentRefValues.name,
        ]
        .contains(&rule.name)
}

impl App2E {
    /// A validator for `edition`.
    pub fn new(edition: App2EEdition) -> Self {
        Self {
            edition,
            st2067_20: None,
        }
    }

    /// The checks App #2E shares with ST 2067-20, reporting ST 2067-20
    /// `edition` rules: for an Application #2 CPL (`standalone`), else for
    /// the App #2E edition that incorporates `edition`.
    ///
    /// `self.edition` is then the App #2E edition built on `edition`
    /// (2014 on 2013, 2016 on 2016). Under ST 2067-20 it only selects code
    /// paths whose findings are ST 2067-21 rules ST 2067-20 does not share
    /// (HT-J2K, 8K, MaxCLL), which are not reported (see [`App2E::issue`]).
    pub(super) fn applying_st2067_20(edition: App2Edition, standalone: bool) -> Self {
        let host = match edition {
            App2Edition::V2013 => App2EEdition::V2014,
            App2Edition::V2016 => App2EEdition::V2016,
        };
        Self {
            edition: host,
            st2067_20: Some(St2067_20Scope {
                edition,
                standalone,
            }),
        }
    }

    /// The edition this validator checks against.
    pub fn edition(&self) -> App2EEdition {
        self.edition
    }

    /// A finding for `rule` in this edition, or `None` when this edition's
    /// text does not contain the rule (the check is then not part of the
    /// edition and nothing is reported).
    ///
    /// When ST 2067-20 is applied, the finding is the ST 2067-20 rule of the
    /// same name in that edition ([`st2067_20::shared`]); a check whose rule
    /// ST 2067-20 does not have reports nothing, nor does one the App #2E
    /// edition specifies otherwise ([`specified_otherwise`]).
    fn issue(
        &self,
        rule: &'static Rule<App2EEdition>,
        message: impl Into<String>,
    ) -> Option<ValidationIssue> {
        let Some(scope) = self.st2067_20 else {
            return rule
                .in_edition(self.edition)
                .then(|| ValidationIssue::from_rule(rule, self.edition, message));
        };
        if !scope.standalone && specified_otherwise(rule, self.edition) {
            return None;
        }
        let shared = st2067_20::shared(rule.name)?;
        shared
            .in_edition(scope.edition)
            .then(|| ValidationIssue::from_rule(shared, scope.edition, message))
    }

    /// The checks ST 2067-20 shares with App #2E: image descriptors
    /// (Tables 7, 9-13), homogeneous image essence (§7.2.1), segment
    /// duration (§7.4), Picture Essence Coding presence and, for an
    /// Application #2 CPL, the image characteristics of Table 2 (§5.1.2;
    /// ST 2067-21 extends that table).
    pub(super) fn validate_st2067_20(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        self.validate_image_descriptors(cpl, issues);
        self.validate_image_characteristics(cpl, issues);
        self.validate_homogeneous_image_essence(cpl, issues);
        self.validate_segment_duration(cpl, issues);
        self.validate_descriptor_completeness(cpl, issues);
    }

    /// Whether the check code applies ST 2067-20 rather than ST 2067-21.
    fn applies_st2067_20(&self) -> bool {
        self.st2067_20.is_some()
    }

    /// Run every check of the edition.
    pub fn validate(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        self.validate_application_identification(cpl, &mut issues);
        match self.edition {
            App2EEdition::V2014 | App2EEdition::V2016 => {
                self.validate_colorimetry_items_2014_2016(cpl, &mut issues);
                // 2016 §6.1.5 and Annex C: mastering display items.
                self.validate_mastering_display(cpl, &mut issues);
                if self.edition == App2EEdition::V2016 {
                    // 2016 §6.1.4: Picture Essence Coding.
                    self.check_picture_essence_coding_2016(cpl, &mut issues);
                    // 2016 §7.2: MaxCLL / MaxFALL for COLOR.6 / COLOR.7.
                    self.check_hdr_metadata_all(cpl, &mut issues);
                    self.check_max_cll_max_fall_instances(cpl, &mut issues);
                    // 2016 §6.2: Component Max/Min Ref per Table 6 and
                    // ST 2067-20 Table 10.
                    self.check_component_ref_values_all(cpl, &mut issues);
                }
                // §4.1: ST 2067-20 applies in addition.
                if let Some(app2) = self.edition.st2067_20() {
                    App2E::applying_st2067_20(app2, false).validate_st2067_20(cpl, &mut issues);
                }
            }
            App2EEdition::V2020 | App2EEdition::V2023 | App2EEdition::V2026 => {
                self.validate_image_descriptors(cpl, &mut issues);
                self.validate_mastering_display(cpl, &mut issues);
                self.validate_image_characteristics(cpl, &mut issues);
                self.validate_homogeneous_image_essence(cpl, &mut issues);
                self.validate_segment_duration(cpl, &mut issues);
                self.validate_descriptor_completeness(cpl, &mut issues);
                self.check_max_cll_max_fall_instances(cpl, &mut issues);
            }
        }
        issues
    }

    /// ApplicationIdentification shall include the edition's value (2014 §7,
    /// 2016/2020/2023 §7.1, 2026 §8.1). A CPL without the element (or
    /// without ExtensionProperties) does not include it.
    fn validate_application_identification(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let uri = self.edition.application_identification_uri();
        let app_id = cpl
            .extension_properties
            .as_ref()
            .and_then(|ext| ext.application_identification.as_deref());
        match app_id {
            None => issues.extend(
                self.issue(
                    &st2067_21::ApplicationIdentification,
                    format!(
                        "The CPL does not declare {} in its ApplicationIdentification.",
                        self.edition.name()
                    ),
                )
                .with_detail(format!(
                    "ApplicationIdentification is absent; {} requires it to include '{}'",
                    self.edition.name(),
                    uri
                ))
                .with_location(Location::new().with_cpl(cpl.id)),
            ),
            Some(app_id) if !application_identification_includes(app_id, uri) => issues.extend(
                self.issue(
                    &st2067_21::AppIdMismatch,
                    format!(
                        "The ApplicationIdentification does not include {}.",
                        self.edition.name()
                    ),
                )
                .with_detail(format!(
                    "ApplicationIdentification '{}' does not include the {} value '{}'",
                    app_id,
                    self.edition.name(),
                    uri
                ))
                .with_location(Location::new().with_cpl(cpl.id)),
            ),
            Some(_) => {}
        }
    }

    /// Component Max/Min Ref of every RGBA descriptor.
    fn check_component_ref_values_all(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(edl) = &cpl.essence_descriptor_list else {
            return;
        };
        for ed in &edl.essence_descriptors {
            if let Some(ref rgba) = ed.rgba_descriptor {
                let loc = Location::new()
                    .with_cpl(cpl.id)
                    .with_path(format!("CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/RGBADescriptor", ed.id));
                self.check_component_ref_values(
                    rgba.component_min_ref,
                    rgba.component_max_ref,
                    &loc,
                    issues,
                );
            }
        }
    }

    /// At most one MaxCLL and one MaxFALL in ExtensionProperties when the
    /// Main Image is COLOR.6 or COLOR.7 (2016 §7.2, 2020 and 2023 §7.5,
    /// 2026 §8.3.3), counted in the CPL document.
    fn check_max_cll_max_fall_instances(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(xml) = cpl.source_xml.as_deref() else {
            return;
        };
        // The Main Image's descriptor: the one a Main Image Resource uses.
        let main = descriptor_extras::main_image_descriptors(cpl);
        let Some(system) = cpl
            .essence_descriptor_list
            .iter()
            .flat_map(|edl| &edl.essence_descriptors)
            .filter(|ed| descriptor_extras::is_listed(&main, ed))
            .find_map(|ed| {
                let (cp, tc, ce) = if let Some(rgba) = &ed.rgba_descriptor {
                    (
                        rgba.color_primaries.as_ref()?,
                        rgba.transfer_characteristic.as_ref()?,
                        None,
                    )
                } else {
                    let cdci = ed.cdci_descriptor.as_ref()?;
                    (
                        cdci.color_primaries.as_ref()?,
                        cdci.transfer_characteristic.as_ref()?,
                        cdci.coding_equations.as_ref(),
                    )
                };
                ColorSystem::from_components(cp, tc, ce)
                    .filter(|s| matches!(s, ColorSystem::Color6 | ColorSystem::Color7))
            })
        else {
            return;
        };
        let (cll, fall) = crate::cpl::count_max_cll_max_fall(xml);
        let repeated: Vec<String> = [("MaxCLL", cll), ("MaxFALL", fall)]
            .into_iter()
            .filter(|(_, n)| *n > 1)
            .map(|(name, n)| format!("{n} {name}"))
            .collect();
        if repeated.is_empty() {
            return;
        }
        issues.extend(
            self.issue(
                &st2067_21::MaxCLLMaxFALLRepeated,
                format!(
                    "The CPL has {} elements; with a {} image it may have at most one of each.",
                    repeated.join(" and "),
                    system.designator()
                ),
            )
            .with_detail(format!(
                "The ExtensionProperties of the CPL holds {}. The Main Image is {}, and then \
                 ExtensionProperties holds zero or one MaxCLL and zero or one MaxFALL.",
                repeated.join(" and "),
                system.designator()
            ))
            .with_location(Location::cpl_element(
                cpl.id,
                if cll > 1 {
                    "ExtensionProperties/MaxCLL[2]"
                } else {
                    "ExtensionProperties/MaxFALL[2]"
                },
            )),
        );
    }

    /// MaxCLL / MaxFALL note for every image descriptor.
    fn check_hdr_metadata_all(&self, cpl: &CompositionPlaylist, issues: &mut Vec<ValidationIssue>) {
        let Some(edl) = &cpl.essence_descriptor_list else {
            return;
        };
        for ed in &edl.essence_descriptors {
            let (kind, tc) = if let Some(ref rgba) = ed.rgba_descriptor {
                ("RGBADescriptor", rgba.transfer_characteristic.as_ref())
            } else if let Some(ref cdci) = ed.cdci_descriptor {
                ("CDCIDescriptor", cdci.transfer_characteristic.as_ref())
            } else {
                continue;
            };
            let loc = Location::new().with_cpl(cpl.id).with_path(format!(
                "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/{}",
                ed.id, kind
            ));
            self.check_hdr_metadata(tc, cpl, &loc, issues);
        }
    }

    /// Whether to check the stored size against the JPEG 2000 profile: an
    /// absent StoredWidth or StoredHeight is reported by the
    /// RequiredStoredWidth and RequiredStoredHeight rules (2020 on), not again
    /// as a size of 0 outside the profile's range.
    fn size_known_or_unrequired(&self, width: Option<u32>, height: Option<u32>) -> bool {
        (width.is_some() && height.is_some())
            || self.st2067_20.is_some()
            || !st2067_21::RequiredStoredWidth.in_edition(self.edition)
    }

    /// A Picture Essence Coding that is none of the JPEG 2000 labels
    /// [`crate::cpl::VideoCodec`] knows. Another label of the JPEG 2000
    /// node (04010202.0301xxxx: a profile, level or sublevel the table does
    /// not list) is J2KProfileNotAllowed from 2020 on, whose tables list
    /// the profiles. It is JPEG 2000, so not J2KRequired: in ST 2067-21:2016
    /// and ST 2067-20, whose profile tables are not checked (they need
    /// ISO/IEC 15444-1:2004/Amd 7 and Amd 3), nothing is reported. The
    /// HT-J2K label is the exception there: those editions cite SMPTE ST
    /// 422 and ISO/IEC 15444-1 only, not ISO/IEC 15444-15, so it is
    /// J2KRequired. Any other label is J2KRequired.
    fn report_not_a_listed_codec(
        &self,
        codec: &crate::cpl::VideoCodec,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        if let crate::cpl::VideoCodec::Unknown(ul) = codec {
            let ht = matches!(profile::from_label(ul), Some(profile::LabelCoding::Ht));
            // The labels of the CPL's descriptor are held to the table from
            // 2020 on; 2016 has the table for its codestreams only.
            let table = self.j2k_table().filter(|t| *t != profile::Table::V2016);
            if profile::is_j2k_label(ul) && !(ht && table.is_none()) {
                let Some(table) = table else {
                    return;
                };
                let name = match profile::from_label(ul) {
                    Some(profile::LabelCoding::Part1(p)) => p.name(),
                    _ => "a JPEG 2000 profile".to_string(),
                };
                issues.extend(
                    self.issue(
                        &st2067_21::J2KProfileNotAllowed,
                        format!(
                            "The image coding label names {name}, which {} does not list.",
                            table.name()
                        ),
                    )
                    .with_detail(format!(
                        "Picture Essence Coding {ul} names {name}, a JPEG 2000 profile, operating \
                         level or sublevel that {} of {} does not list",
                        table.name(),
                        self.edition.name()
                    ))
                    .with_location(loc.clone()),
                );
                return;
            }
        }
        let ht = matches!(codec, crate::cpl::VideoCodec::Unknown(ul)
            if matches!(profile::from_label(ul), Some(profile::LabelCoding::Ht)));
        let (summary, detail) = if ht {
            (
                "The image is coded as HT-J2K, which this edition does not allow; it must be \
                 JPEG 2000 as SMPTE ST 422 maps it."
                    .to_string(),
                format!(
                    "Picture Essence Coding {codec} is HT-J2K (ISO/IEC 15444-15), which this \
                     edition does not cite: its JPEG 2000 is that of SMPTE ST 422 and \
                     ISO/IEC 15444-1"
                ),
            )
        } else {
            (
                format!("The image is coded as {codec}; it must be JPEG 2000."),
                format!("PictureCompression shall be JPEG 2000 for App2E, found: {codec}"),
            )
        };
        issues.extend(
            self.issue(&st2067_21::J2KRequired, summary)
                .with_detail(detail)
                .with_location(loc.clone()),
        );
    }

    /// Validate a J2K PictureEssenceCoding UL against the edition's JPEG 2000
    /// profile table (2020 §5.5.2 Table 6, 2023 §5.5.2 Table 6, 2026 §6.5.2
    /// Table 5).
    ///
    /// Rules (§6.2.5):
    /// - `Jpeg2000Ht`: listed from the 2023 edition on; not in the 2020 table.
    /// - `Jpeg2000Imf4k`: stored width must be 2049–4096, stored height ≤ 3112.
    /// - `Jpeg2000Imf2k`: stored width must be 1–2048, stored height ≤ 1556.
    /// - `Jpeg2000Imf8k`: 2026 only; stored width 4097–8192, height ≤ 6224.
    /// - `Jpeg2000Broadcast`: stored width must be 1–3840, stored height ≤ 2160.
    /// - `Jpeg2000` (node label 03010100): names no profile or level.
    /// - `Jpeg2000HtNode` (node label 03010800): not the HT-J2K label of
    ///   2023/2026 §6.2.5 (and no HT-J2K at all in 2020).
    /// - All other J2K variants (should not occur after CODEC_TABLE is correct): error.
    // `clippy::collapsible_match` would suggest moving each `if !cond` into a guard, but
    // the wildcard arm has different semantics (specific to non-J2K codecs), so collapsing
    // would route the "passes-validation" case through it incorrectly.
    #[allow(clippy::collapsible_match)]
    fn validate_j2k_profile(
        &self,
        codec: &crate::cpl::VideoCodec,
        stored_width: u32,
        stored_height: u32,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        use crate::cpl::VideoCodec;
        match codec {
            VideoCodec::Jpeg2000Ht => {
                if !self.edition.allows_ht() {
                    // ST 2067-21:2020 Table 6 lists no HT-J2K profile;
                    // HT-J2K is added by the 2023 edition.
                    issues.extend(
                        self.issue(
                            &st2067_21::J2KHtNotAllowed, "HT-J2K (JPEG 2000 High Throughput) is not an image coding this edition allows.",
                        )
.with_detail("JPEG 2000 HT (ISO 15444-15) is not a JPEG 2000 profile of \
                             ST 2067-21:2020 (Table 6)")
                        .with_location(loc.clone()),
                    );
                }
                // When allowed, no resolution bounds check for HT — HT
                // conformance lives in the codestream parameters, not the
                // resolution envelope.
            }
            VideoCodec::Jpeg2000Imf4k => {
                // 4K IMF profile: width in (2048, 4096], height in (0, 3112]
                if !(stored_width > 2048
                    && stored_width <= 4096
                    && stored_height > 0
                    && stored_height <= 3112)
                {
                    issues.extend(
                        self.issue(
                            &st2067_21::J2K4KResolution, format!("The image size {stored_width}x{stored_height} is outside the JPEG 2000 IMF 4K profile."),
                        )
.with_detail(format!(
                                "JPEG 2000 IMF 4K Profile does not support image resolution \
                                 ({}/{}); width must be 2049–4096, height 1–3112",
                                stored_width, stored_height
                            ))
                        .with_location(loc.clone()),
                    );
                }
            }
            VideoCodec::Jpeg2000Imf2k => {
                // 2K IMF profile: width in (0, 2048], height in (0, 1556]
                if !(stored_width > 0
                    && stored_width <= 2048
                    && stored_height > 0
                    && stored_height <= 1556)
                {
                    issues.extend(
                        self.issue(
                            &st2067_21::J2K2KResolution, format!("The image size {stored_width}x{stored_height} is outside the JPEG 2000 IMF 2K profile."),
                        )
.with_detail(format!(
                                "JPEG 2000 IMF 2K Profile does not support image resolution \
                                 ({}/{}); width must be 1–2048, height 1–1556",
                                stored_width, stored_height
                            ))
                        .with_location(loc.clone()),
                    );
                }
            }
            VideoCodec::Jpeg2000Imf8k => {
                if !self.edition.allows_8k() {
                    // 2020 and 2023 Table 6 have no 8K column.
                    issues.extend(
                    self.issue(&st2067_21::J2KProfileNotAllowed, format!("JPEG 2000 IMF 8K profiles are not allowed by {}.", self.edition.name()),
                    )
.with_detail(format!(
                            "JPEG 2000 IMF 8K profiles are not in the JPEG 2000 profile table of {}",
                            self.edition.name()
                        ))
                    .with_location(loc.clone()),
                );
                } else if !(stored_width > 4096
                    && stored_width <= 8192
                    && stored_height > 0
                    && stored_height <= 6224)
                {
                    // 2026 §6.5.2 Table 5: 8K column is 4097..8192 x 1..6224.
                    issues.extend(
                        self.issue(
                            &st2067_21::J2K8KResolution, format!("The image size {stored_width}x{stored_height} is outside the JPEG 2000 IMF 8K profile."),
                        )
.with_detail(format!(
                                "JPEG 2000 IMF 8K Profile does not support image resolution \
                             ({}/{}); width must be 4097–8192, height 1–6224",
                                stored_width, stored_height
                            ))
                        .with_location(loc.clone()),
                    );
                }
            }
            VideoCodec::Jpeg2000Broadcast => {
                // Broadcast Contribution profile: width in (0, 3840], height in (0, 2160]
                if !(stored_width > 0
                    && stored_width <= 3840
                    && stored_height > 0
                    && stored_height <= 2160)
                {
                    issues.extend(
                        self.issue(
                            &st2067_21::J2KBcpResolution, format!("The image size {stored_width}x{stored_height} is outside the JPEG 2000 Broadcast Contribution profile."),
                        )
.with_detail(format!(
                                "JPEG 2000 Broadcast Contribution Profile does not support image \
                                 resolution ({}/{}); width must be 1–3840, height 1–2160",
                                stored_width, stored_height
                            ))
                        .with_location(loc.clone()),
                    );
                }
            }
            VideoCodec::Jpeg2000 => {
                // 03010100 is the "ISO/IEC 15444-1 JPEG 2002" NODE of the
                // SMPTE Labels register: it names no profile or operating
                // level, which §6.2.5 requires Picture Essence Coding to
                // reflect.
                issues.extend(
                    self.issue(
                        &st2067_21::PictureEssenceCoding,
                        "The image coding label names no JPEG 2000 profile or level.",
                    )
                    .with_detail(
                        "Picture Essence Coding is the JPEG 2000 node label \
                         (04010202.03010100), which identifies no JPEG 2000 profile or \
                         operating level",
                    )
                    .with_location(loc.clone()),
                );
            }
            VideoCodec::Jpeg2000HtNode => {
                if self.edition.allows_ht() {
                    // 2023 §6.2.5 / 2026 §7.2.5 name the HT-J2K leaf label.
                    issues.extend(
                        self.issue(
                            &st2067_21::PictureEssenceCoding, "The image coding label is the HT-J2K group label, not the HT-J2K coding label.",
                        )
.with_detail("Picture Essence Coding is the HT-J2K node label \
                             (04010202.03010800); ISO/IEC 15444-15 coding shall use \
                             06.0E.2B.34.04.01.01.0D.04.01.02.02.03.01.08.01")
                        .with_location(loc.clone()),
                    );
                } else {
                    issues.extend(
                        self.issue(
                            &st2067_21::J2KHtNotAllowed, "HT-J2K (JPEG 2000 High Throughput) is not an image coding this edition allows.",
                        )
.with_detail("JPEG 2000 HT (ISO 15444-15) is not a JPEG 2000 profile of \
                             ST 2067-21:2020 (Table 6)")
                        .with_location(loc.clone()),
                    );
                }
            }
            _ => {
                // Any non-J2K codec: already caught by is_jpeg2000_family() check upstream.
            }
        }
    }

    /// Validate all image essence descriptors in the CPL.
    fn validate_image_descriptors(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let edl = match &cpl.essence_descriptor_list {
            Some(edl) => edl,
            None => return, // Core constraints will catch missing EDL
        };

        for ed in &edl.essence_descriptors {
            if let Some(ref rgba) = ed.rgba_descriptor {
                self.validate_rgba_descriptor(&ed.id.to_string(), rgba, cpl, issues);
            }
            if let Some(ref cdci) = ed.cdci_descriptor {
                self.validate_cdci_descriptor(&ed.id.to_string(), cdci, cpl, issues);
            }
            self.check_descriptor_sizes(cpl, ed, issues);
        }
        self.check_descriptor_classes(cpl, issues);
    }

    /// Validate an RGBA (RGB) picture descriptor.
    ///
    /// Checks Table 8 (Generic Picture Descriptor), Table 10 (RGBA Descriptor),
    /// Table 11 (Component Max/Min Ref), and Table 3 (colorimetry systems).
    fn validate_rgba_descriptor(
        &self,
        ed_id: &str,
        rgba: &crate::cpl::RGBADescriptor,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let loc = Location::new().with_cpl(cpl.id).with_path(format!(
            "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/RGBADescriptor",
            ed_id
        ));

        // ── Table 8: Generic Picture Essence Descriptor ──────────────────────

        // §6.2.5: PictureCompression shall be JPEG 2000 (ISO 15444-1 or 15444-15)
        if let Some(ref codec) = rgba.picture_compression {
            if !codec.is_jpeg2000_family() {
                self.report_not_a_listed_codec(codec, &loc, issues);
            } else {
                // §6.2.5: J2K profile must be a recognized App2E profile with valid resolution.
                if self.size_known_or_unrequired(rgba.stored_width, rgba.stored_height) {
                    let w = rgba.stored_width.unwrap_or(0);
                    let h = rgba.stored_height.unwrap_or(0);
                    self.validate_j2k_profile(codec, w, h, &loc, issues);
                }
            }
        }

        // Table 8: FrameLayout — §6.2.1.3
        if let Some(ref fl) = rgba.frame_layout {
            if fl != "FullFrame" && fl != "SeparateFields" {
                issues.extend(
                    self.issue(&st2067_21::FrameLayout, format!("The image FrameLayout is {fl}; it must be full frame or separate fields."),
                    )
.with_detail(format!(
                            "FrameLayout shall be FullFrame (00h) or SeparateFields (01h), found: {}",
                            fl
                        ))
                    .with_location(loc.clone()),
                );
            }
        }

        self.check_display_f2_offset(
            rgba.frame_layout.as_deref(),
            rgba.display_f2_offset,
            &loc,
            issues,
        );

        // Table 8: StoredF2Offset — shall not be present
        if rgba.stored_f2_offset.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::StoredF2Offset,
                    "The image descriptor has StoredF2Offset, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 8: SampledWidth — shall not be present or shall be equal to StoredWidth
        if let Some(sw) = rgba.sampled_width {
            if let Some(stored_w) = rgba.stored_width {
                if sw != stored_w {
                    issues.extend(
                        self.issue(&st2067_21::SampledWidth, format!("The image SampledWidth {sw} differs from StoredWidth {stored_w}."),
                        )
.with_detail(format!(
                                "SampledWidth ({}) shall not be present or shall be equal to StoredWidth ({})",
                                sw, stored_w
                            ))
                        .with_location(loc.clone()),
                    );
                }
            }
        }

        // Table 8: SampledHeight — shall not be present or shall be equal to StoredHeight
        if let Some(sh) = rgba.sampled_height {
            if let Some(stored_h) = rgba.stored_height {
                if sh != stored_h {
                    issues.extend(
                        self.issue(&st2067_21::SampledHeight, format!("The image SampledHeight {sh} differs from StoredHeight {stored_h}."),
                        )
.with_detail(format!(
                                "SampledHeight ({}) shall not be present or shall be equal to StoredHeight ({})",
                                sh, stored_h
                            ))
                        .with_location(loc.clone()),
                    );
                }
            }
        }

        // Table 8: SampledXOffset — shall not be present or shall be 0
        if let Some(sxo) = rgba.sampled_x_offset {
            if sxo != 0 {
                issues.extend(
                    self.issue(
                        &st2067_21::SampledXOffset,
                        format!("The image SampledXOffset is {sxo}; it must be 0 or absent."),
                    )
                    .with_detail(format!(
                        "SampledXOffset shall not be present or shall be 0, found: {}",
                        sxo
                    ))
                    .with_location(loc.clone()),
                );
            }
        }

        // Table 8: SampledYOffset — shall not be present or shall be 0
        if let Some(syo) = rgba.sampled_y_offset {
            if syo != 0 {
                issues.extend(
                    self.issue(
                        &st2067_21::SampledYOffset,
                        format!("The image SampledYOffset is {syo}; it must be 0 or absent."),
                    )
                    .with_detail(format!(
                        "SampledYOffset shall not be present or shall be 0, found: {}",
                        syo
                    ))
                    .with_location(loc.clone()),
                );
            }
        }

        // Table 8: AlphaTransparency — shall not be present
        if rgba.alpha_transparency.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::AlphaTransparency,
                    "The image descriptor has AlphaTransparency, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 8: ImageAlignmentOffset — shall not be present
        if rgba.image_alignment_offset.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::ImageAlignmentOffset,
                    "The image descriptor has ImageAlignmentOffset, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 8: ImageStartOffset — shall not be present
        if rgba.image_start_offset.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::ImageStartOffset,
                    "The image descriptor has ImageStartOffset, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 8: ImageEndOffset — shall not be present
        if rgba.image_end_offset.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::ImageEndOffset,
                    "The image descriptor has ImageEndOffset, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 8: FieldDominance — conditional on FrameLayout
        if let Some(ref fl) = rgba.frame_layout {
            if fl == "FullFrame" && rgba.field_dominance.is_some() {
                issues.extend(
                    self.issue(
                        &st2067_21::FieldDominance, "The image descriptor has FieldDominance, which progressive images must not have.",
                    )
                    .with_location(loc.clone()),
                );
            }
            if fl == "SeparateFields" && rgba.field_dominance.is_none() {
                issues.extend(
                    self.issue(
                        &st2067_21::FieldDominance,
                        "The image descriptor has no FieldDominance, which interlaced images need.",
                    )
                    .with_location(loc.clone()),
                );
            }
        }

        // Table 9: StoredWidth/StoredHeight vs FrameLayout
        // For interlaced (SeparateFields), StoredHeight = ImageFrameHeight / 2
        // For progressive (FullFrame), StoredHeight = ImageFrameHeight
        // Note: We validate that StoredWidth/StoredHeight are present since they define
        // the image dimensions required by Section 6.2.1.1

        // §6.2.4: ColorPrimaries shall be present and recognized
        match &rgba.color_primaries {
            Some(cp) if matches!(cp, ColorPrimaries::Unknown(_)) => {
                issues.extend(
                    self.issue(
                        &st2067_21::ColorPrimariesUnknown,
                        "The image ColorPrimaries is not a known color primaries label.",
                    )
                    .with_detail(format!("Unrecognized ColorPrimaries UL: {}", cp))
                    .with_location(loc.clone()),
                );
            }
            None => {
                issues.extend(
                    self.issue(
                        &st2067_21::ColorPrimariesMissing,
                        "The image descriptor has no ColorPrimaries.",
                    )
                    .with_location(loc.clone()),
                );
            }
            _ => {}
        }

        // §6.2.2: TransferCharacteristic shall be present and recognized
        match &rgba.transfer_characteristic {
            Some(tc) if matches!(tc, TransferCharacteristic::Unknown(_)) => {
                issues.extend(
                    self.issue(
                        &st2067_21::TransferCharacteristicUnknown, "The image TransferCharacteristic is not a known transfer characteristic label.",
                    )
.with_detail(format!("Unrecognized TransferCharacteristic UL: {}", tc))
                    .with_location(loc.clone()),
                );
            }
            None => {
                issues.extend(
                    self.issue(
                        &st2067_21::TransferCharacteristicMissing,
                        "The image descriptor has no TransferCharacteristic.",
                    )
                    .with_location(loc.clone()),
                );
            }
            _ => {}
        }

        // ── Table 10: RGBA Descriptor ────────────────────────────────────────

        // Table 10: ComponentMaxRef shall be present
        if rgba.component_max_ref.is_none() {
            issues.extend(
                self.issue(
                    &st2067_21::ComponentMaxRef,
                    "The image descriptor has no ComponentMaxRef.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 10: ComponentMinRef shall be present
        if rgba.component_min_ref.is_none() {
            issues.extend(
                self.issue(
                    &st2067_21::ComponentMinRef,
                    "The image descriptor has no ComponentMinRef.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 10: ScanningDirection shall be present and equal to 00h
        match &rgba.scanning_direction {
            Some(sd) if sd != "ScanningDirection_LeftToRightTopToBottom" => {
                issues.extend(
                    self.issue(
                        &st2067_21::ScanningDirection, format!("The image ScanningDirection is {sd}; it must be left to right, top to bottom."),
                    )
.with_detail(format!(
                            "ScanningDirection shall be 00h (LeftToRightTopToBottom), found: {}",
                            sd
                        ))
                    .with_location(loc.clone()),
                );
            }
            None => {
                issues.extend(
                    self.issue(
                        &st2067_21::ScanningDirection,
                        "The image descriptor has no ScanningDirection.",
                    )
                    .with_location(loc.clone()),
                );
            }
            _ => {} // Valid: present and equals 00h
        }

        // Table 10: AlphaMaxRef — shall not be present
        if rgba.alpha_max_ref.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::AlphaMaxRef,
                    "The image descriptor has AlphaMaxRef, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 10: AlphaMinRef — shall not be present
        if rgba.alpha_min_ref.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::AlphaMinRef,
                    "The image descriptor has AlphaMinRef, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 10: Palette — shall not be present
        if rgba.palette.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::Palette,
                    "The image descriptor has Palette, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 10: PaletteLayout — shall not be present
        if rgba.palette_layout.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::PaletteLayout,
                    "The image descriptor has PaletteLayout, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 11: ComponentMaxRef/MinRef values.
        self.check_component_ref_values(
            rgba.component_min_ref,
            rgba.component_max_ref,
            &loc,
            issues,
        );

        // ── Table 3: Colorimetry system ──────────────────────────────────────

        if let (Some(cp), Some(tc)) = (&rgba.color_primaries, &rgba.transfer_characteristic) {
            let color_sys = ColorSystem::from_components(cp, tc, None);
            if color_sys.is_none()
                && !matches!(cp, ColorPrimaries::Unknown(_))
                && !matches!(tc, TransferCharacteristic::Unknown(_))
            {
                issues.extend(
                    self.issue(
                        &st2067_21::ColorSystem, "The image ColorPrimaries and TransferCharacteristic form no known RGB color system.",
                    )
.with_detail(format!(
                            "ColorPrimaries={} + TransferCharacteristic={} does not form a \
                             recognized Color System for RGB",
                            cp, tc
                        ))
                    .with_location(loc.clone()),
                );
            }
        }

        // MaxCLL/MaxFALL for PQ-based systems (2020/2023 §7.5, 2026 §8.3.3)
        self.check_hdr_metadata(rgba.transfer_characteristic.as_ref(), cpl, &loc, issues);

        // ── Table 14: JPEG 2000 Picture Sub Descriptor ────────────────────────
        self.validate_j2k_sub_descriptor(
            rgba.sub_descriptors.as_ref(),
            rgba.picture_compression.as_ref(),
            ColorComponents::Rgb,
            rgba_depth_and_quantization(rgba.component_min_ref, rgba.component_max_ref).0,
            &loc,
            issues,
        );
    }

    /// Validate a CDCI (Y'C'BC'R) picture descriptor.
    ///
    /// Checks Table 8 (Generic Picture Descriptor), Table 12 (CDCI Descriptor),
    /// Table 13 (Black/White Ref Level), and Table 3 (colorimetry systems).
    fn validate_cdci_descriptor(
        &self,
        ed_id: &str,
        cdci: &crate::cpl::CDCIDescriptor,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let loc = Location::new().with_cpl(cpl.id).with_path(format!(
            "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/CDCIDescriptor",
            ed_id
        ));

        // ── Table 8: Generic Picture Essence Descriptor ──────────────────────

        // §6.2.5: PictureCompression shall be JPEG 2000
        if let Some(ref codec) = cdci.picture_compression {
            if !codec.is_jpeg2000_family() {
                self.report_not_a_listed_codec(codec, &loc, issues);
            } else {
                // §6.2.5: J2K profile must be a recognized App2E profile with valid resolution.
                if self.size_known_or_unrequired(cdci.stored_width, cdci.stored_height) {
                    let w = cdci.stored_width.unwrap_or(0);
                    let h = cdci.stored_height.unwrap_or(0);
                    self.validate_j2k_profile(codec, w, h, &loc, issues);
                }
            }
        }

        // Table 8: FrameLayout — §6.2.1.3
        if let Some(ref fl) = cdci.frame_layout {
            if fl != "FullFrame" && fl != "SeparateFields" {
                issues.extend(
                    self.issue(&st2067_21::FrameLayout, format!("The image FrameLayout is {fl}; it must be full frame or separate fields."),
                    )
.with_detail(format!(
                            "FrameLayout shall be FullFrame (00h) or SeparateFields (01h), found: {}",
                            fl
                        ))
                    .with_location(loc.clone()),
                );
            }
        }

        self.check_display_f2_offset(
            cdci.frame_layout.as_deref(),
            cdci.display_f2_offset,
            &loc,
            issues,
        );

        // Table 8: StoredF2Offset — shall not be present
        if cdci.stored_f2_offset.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::StoredF2Offset,
                    "The image descriptor has StoredF2Offset, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 8: SampledWidth — shall not be present or shall be equal to StoredWidth
        if let Some(sw) = cdci.sampled_width {
            if let Some(stored_w) = cdci.stored_width {
                if sw != stored_w {
                    issues.extend(
                        self.issue(&st2067_21::SampledWidth, format!("The image SampledWidth {sw} differs from StoredWidth {stored_w}."),
                        )
.with_detail(format!(
                                "SampledWidth ({}) shall not be present or shall be equal to StoredWidth ({})",
                                sw, stored_w
                            ))
                        .with_location(loc.clone()),
                    );
                }
            }
        }

        // Table 8: SampledHeight — shall not be present or shall be equal to StoredHeight
        if let Some(sh) = cdci.sampled_height {
            if let Some(stored_h) = cdci.stored_height {
                if sh != stored_h {
                    issues.extend(
                        self.issue(&st2067_21::SampledHeight, format!("The image SampledHeight {sh} differs from StoredHeight {stored_h}."),
                        )
.with_detail(format!(
                                "SampledHeight ({}) shall not be present or shall be equal to StoredHeight ({})",
                                sh, stored_h
                            ))
                        .with_location(loc.clone()),
                    );
                }
            }
        }

        // Table 8: SampledXOffset — shall not be present or shall be 0
        if let Some(sxo) = cdci.sampled_x_offset {
            if sxo != 0 {
                issues.extend(
                    self.issue(
                        &st2067_21::SampledXOffset,
                        format!("The image SampledXOffset is {sxo}; it must be 0 or absent."),
                    )
                    .with_detail(format!(
                        "SampledXOffset shall not be present or shall be 0, found: {}",
                        sxo
                    ))
                    .with_location(loc.clone()),
                );
            }
        }

        // Table 8: SampledYOffset — shall not be present or shall be 0
        if let Some(syo) = cdci.sampled_y_offset {
            if syo != 0 {
                issues.extend(
                    self.issue(
                        &st2067_21::SampledYOffset,
                        format!("The image SampledYOffset is {syo}; it must be 0 or absent."),
                    )
                    .with_detail(format!(
                        "SampledYOffset shall not be present or shall be 0, found: {}",
                        syo
                    ))
                    .with_location(loc.clone()),
                );
            }
        }

        // Table 8: AlphaTransparency — shall not be present
        if cdci.alpha_transparency.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::AlphaTransparency,
                    "The image descriptor has AlphaTransparency, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 8: ImageAlignmentOffset — shall not be present
        if cdci.image_alignment_offset.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::ImageAlignmentOffset,
                    "The image descriptor has ImageAlignmentOffset, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 8: ImageStartOffset — shall not be present
        if cdci.image_start_offset.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::ImageStartOffset,
                    "The image descriptor has ImageStartOffset, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 8: ImageEndOffset — shall not be present
        if cdci.image_end_offset.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::ImageEndOffset,
                    "The image descriptor has ImageEndOffset, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 8: FieldDominance — conditional on FrameLayout
        if let Some(ref fl) = cdci.frame_layout {
            if fl == "FullFrame" && cdci.field_dominance.is_some() {
                issues.extend(
                    self.issue(
                        &st2067_21::FieldDominance, "The image descriptor has FieldDominance, which progressive images must not have.",
                    )
                    .with_location(loc.clone()),
                );
            }
            if fl == "SeparateFields" && cdci.field_dominance.is_none() {
                issues.extend(
                    self.issue(
                        &st2067_21::FieldDominance,
                        "The image descriptor has no FieldDominance, which interlaced images need.",
                    )
                    .with_location(loc.clone()),
                );
            }
        }

        // §6.2.4: ColorPrimaries shall be present and recognized
        match &cdci.color_primaries {
            Some(cp) if matches!(cp, ColorPrimaries::Unknown(_)) => {
                issues.extend(
                    self.issue(
                        &st2067_21::ColorPrimariesUnknown,
                        "The image ColorPrimaries is not a known color primaries label.",
                    )
                    .with_detail(format!("Unrecognized ColorPrimaries UL: {}", cp))
                    .with_location(loc.clone()),
                );
            }
            None => {
                issues.extend(
                    self.issue(
                        &st2067_21::ColorPrimariesMissing,
                        "The image descriptor has no ColorPrimaries.",
                    )
                    .with_location(loc.clone()),
                );
            }
            _ => {}
        }

        // §6.2.2: TransferCharacteristic shall be present and recognized
        match &cdci.transfer_characteristic {
            Some(tc) if matches!(tc, TransferCharacteristic::Unknown(_)) => {
                issues.extend(
                    self.issue(
                        &st2067_21::TransferCharacteristicUnknown, "The image TransferCharacteristic is not a known transfer characteristic label.",
                    )
.with_detail(format!("Unrecognized TransferCharacteristic UL: {}", tc))
                    .with_location(loc.clone()),
                );
            }
            None => {
                issues.extend(
                    self.issue(
                        &st2067_21::TransferCharacteristicMissing,
                        "The image descriptor has no TransferCharacteristic.",
                    )
                    .with_location(loc.clone()),
                );
            }
            _ => {}
        }

        // §6.2.3: CodingEquations shall be present for Y'C'BC'R
        match &cdci.coding_equations {
            Some(ce) if matches!(ce, CodingEquations::Unknown(_)) => {
                issues.extend(
                    self.issue(
                        &st2067_21::CodingEquationsUnknown,
                        "The image CodingEquations is not a known coding equations label.",
                    )
                    .with_detail(format!("Unrecognized CodingEquations UL: {}", ce))
                    .with_location(loc.clone()),
                );
            }
            None => {
                issues.extend(
                    self.issue(
                        &st2067_21::CodingEquationsMissing,
                        "The image descriptor has no CodingEquations, which YCbCr images need.",
                    )
                    .with_location(loc.clone()),
                );
            }
            _ => {}
        }

        // ── Table 12: CDCI Descriptor ────────────────────────────────────────

        // Table 12: ComponentDepth shall be present. Its value shall be the
        // pixel bit depth, which Table 3 constrains per column; the value is
        // checked by `validate_image_characteristics`.
        if cdci.component_depth.is_none() {
            issues.extend(
                self.issue(
                    &st2067_21::ComponentDepth,
                    "The image descriptor has no ComponentDepth.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 12: HorizontalSubsampling — §6.4.2
        // 1 = 4:4:4, 2 = 4:2:2
        match cdci.horizontal_subsampling {
            Some(hs) if hs != 1 && hs != 2 => {
                issues.extend(
                    self.issue(
                        &st2067_21::HorizontalSubsampling, format!("The image HorizontalSubsampling is {hs}; it must be 1 (4:4:4) or 2 (4:2:2)."),
                    )
.with_detail(format!(
                            "HorizontalSubsampling shall be 1 (4:4:4) or 2 (4:2:2), found: {}",
                            hs
                        ))
                    .with_location(loc.clone()),
                );
            }
            None => {
                issues.extend(
                    self.issue(&st2067_21::HorizontalSubsampling, "The image descriptor has no HorizontalSubsampling; it must be 1 (4:4:4) or 2 (4:2:2).",
                    )
                    .with_location(loc.clone()),
                );
            }
            _ => {}
        }

        // Table 12 (2026 Table 11): "Vertical Subsampling | Shall be 01h."
        // The row has no "Shall be present" (unlike Color Siting below), and
        // ST 377-1:2019 G.2.28 defaults an absent item to one, so only a
        // present value other than 1 is reported.
        if let Some(vs) = cdci.vertical_subsampling.filter(|&vs| vs != 1) {
            issues.extend(
                self.issue(
                    &st2067_21::VerticalSubsampling,
                    format!("The image VerticalSubsampling is {vs}; it must be 1."),
                )
                .with_detail(format!("VerticalSubsampling shall be 1, found: {}", vs))
                .with_location(loc.clone()),
            );
        }

        // Table 12: ColorSiting shall be present and 0
        match cdci.color_siting {
            Some(cs) if cs != 0 => {
                issues.extend(
                    self.issue(
                        &st2067_21::ColorSiting,
                        format!("The image ColorSiting is {cs}; it must be 0."),
                    )
                    .with_detail(format!("ColorSiting shall be 0, found: {}", cs))
                    .with_location(loc.clone()),
                );
            }
            None => {
                issues.extend(
                    self.issue(
                        &st2067_21::ColorSiting,
                        "The image descriptor has no ColorSiting; it must be 0.",
                    )
                    .with_location(loc.clone()),
                );
            }
            _ => {}
        }

        // Table 12: ReversedByteOrder — shall not be present
        if cdci.reversed_byte_order.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::ReversedByteOrder,
                    "The image descriptor has ReversedByteOrder, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 12: PaddingBits — shall not be present
        if cdci.padding_bits.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::PaddingBits,
                    "The image descriptor has PaddingBits, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 12: AlphaSampleDepth — shall not be present
        if cdci.alpha_sample_depth.is_some() {
            issues.extend(
                self.issue(
                    &st2067_21::AlphaSampleDepth,
                    "The image descriptor has AlphaSampleDepth, which is not allowed.",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 12 (2026 Table 11): Black Ref Level, White Ref level and
        // Color Range "Shall be present"; their values are Table 13's.
        for (item, value) in [
            ("BlackRefLevel", cdci.black_ref_level),
            ("WhiteRefLevel", cdci.white_ref_level),
            ("ColorRange", cdci.color_range),
        ] {
            if value.is_none() {
                issues.extend(
                    self.issue(
                        &st2067_21::RefLevelMissing,
                        format!("The image descriptor has no {item}."),
                    )
                    .with_location(loc.clone()),
                );
            }
        }

        // ── Table 13: Black/White Ref Level and Color Range ──────────────────

        // Determine the color system to look up correct reference values
        if let (Some(cp), Some(tc), Some(ce)) = (
            &cdci.color_primaries,
            &cdci.transfer_characteristic,
            &cdci.coding_equations,
        ) {
            // Table 3: Validate colorimetry system triplet
            let color_sys = ColorSystem::from_components(cp, tc, Some(ce));
            if let Some(ref cs) = color_sys {
                // Table 13: Validate Black/White Ref Level and Color Range.
                // ST 2067-20 §6.1.2.3.3 Table 12 gives 8 and 10 bit values
                // for its own systems (COLOR.1/2/3); App #2E systems carry
                // the values of ST 2067-21.
                let depth = cdci.component_depth.filter(|d| {
                    !self.applies_st2067_20()
                        || (matches!(d, 8 | 10)
                            && matches!(
                                cs,
                                ColorSystem::Color1 | ColorSystem::Color2 | ColorSystem::Color3
                            ))
                });
                if let Some(depth) = depth {
                    if let Some((exp_black, exp_white, exp_range)) = cdci_ref_values(cs, depth) {
                        if let Some(black) = cdci.black_ref_level {
                            if black != exp_black {
                                issues.extend(
                                    self.issue(
                                        &st2067_21::BlackRefLevel, format!("The image BlackRefLevel is {black}; {cs} at {depth} bits needs {exp_black}."),
                                    )
.with_detail(format!(
                                            "BlackRefLevel={} for {} at {}-bit; expected {}",
                                            black, cs, depth, exp_black
                                        ))
                                    .with_location(loc.clone()),
                                );
                            }
                        }
                        if let Some(white) = cdci.white_ref_level {
                            if white != exp_white {
                                issues.extend(
                                    self.issue(
                                        &st2067_21::WhiteRefLevel, format!("The image WhiteRefLevel is {white}; {cs} at {depth} bits needs {exp_white}."),
                                    )
.with_detail(format!(
                                            "WhiteRefLevel={} for {} at {}-bit; expected {}",
                                            white, cs, depth, exp_white
                                        ))
                                    .with_location(loc.clone()),
                                );
                            }
                        }
                        if let Some(range) = cdci.color_range {
                            if range != exp_range {
                                issues.extend(
                                    self.issue(
                                        &st2067_21::ColorRange, format!("The image ColorRange is {range}; {cs} at {depth} bits needs {exp_range}."),
                                    )
.with_detail(format!(
                                            "ColorRange={} for {} at {}-bit; expected {}",
                                            range, cs, depth, exp_range
                                        ))
                                    .with_location(loc.clone()),
                                );
                            }
                        }
                    }
                }
            } else if !matches!(cp, ColorPrimaries::Unknown(_))
                && !matches!(tc, TransferCharacteristic::Unknown(_))
                && !matches!(ce, CodingEquations::Unknown(_))
            {
                issues.extend(
                    self.issue(
                        &st2067_21::ColorSystem, "The image ColorPrimaries, TransferCharacteristic and CodingEquations form no known color system.",
                    )
.with_detail(format!(
                            "ColorPrimaries={} + TransferCharacteristic={} + CodingEquations={} \
                             does not form a recognized Color System",
                            cp, tc, ce
                        ))
                    .with_location(loc.clone()),
                );
            }
        }

        // MaxCLL/MaxFALL for PQ-based systems (2020/2023 §7.5, 2026 §8.3.3)
        self.check_hdr_metadata(cdci.transfer_characteristic.as_ref(), cpl, &loc, issues);

        // ── Table 14: JPEG 2000 Picture Sub Descriptor ────────────────────────
        self.validate_j2k_sub_descriptor(
            cdci.sub_descriptors.as_ref(),
            cdci.picture_compression.as_ref(),
            ColorComponents::YCbCr,
            cdci.component_depth,
            &loc,
            issues,
        );
    }

    /// MaxCLL and MaxFALL for PQ (ST 2084) content: 2016 §7.2, 2020/2023
    /// §7.5, 2026 §8.3.3 give them 0..1 cardinality for COLOR.6/COLOR.7
    /// (the PQ-based systems). They are OPTIONAL, not required.
    /// We emit an informational note when they are absent. Whether they
    /// are prohibited for other colour systems is not decided, so their
    /// presence there is not reported. Open SMPTE issue:
    /// https://github.com/SMPTE/st2067-21/issues/4
    fn check_hdr_metadata(
        &self,
        tc: Option<&TransferCharacteristic>,
        cpl: &CompositionPlaylist,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        if let Some(TransferCharacteristic::PqSt2084) = tc {
            let has_hdr_metadata = cpl
                .extension_properties
                .as_ref()
                .map(|ext| ext.max_cll.is_some() && ext.max_fall.is_some())
                .unwrap_or(false);
            if !has_hdr_metadata {
                issues.extend(
                    self.issue(
                        &st2067_21::MaxCLLMaxFALL,
                        "This PQ (HDR) image has no MaxCLL and MaxFALL; they are optional.",
                    )
                    .with_detail(
                        "MaxCLL and MaxFALL are not present for PQ (ST 2084) content; \
                         they are optional (0..1 cardinality)",
                    )
                    .with_location(loc.clone())
                    .with_suggestion("Consider adding MaxCLL and MaxFALL to ExtensionProperties"),
                );
            }
        }
    }

    /// Table 14: JPEG 2000 Picture Sub Descriptor validation.
    ///
    /// Shared between RGBA and CDCI descriptor validation. `components` is
    /// the descriptor's sampling (R'G'B' for RGBA, Y'C'BC'R for CDCI) and
    /// `bit_depth` its pixel bit depth, when known.
    fn validate_j2k_sub_descriptor(
        &self,
        sub_descriptors: Option<&crate::cpl::VideoSubDescriptors>,
        picture_compression: Option<&crate::cpl::VideoCodec>,
        components: ColorComponents,
        bit_depth: Option<u32>,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        // Only validate J2K sub-descriptor if codec is JPEG 2000
        let is_j2k = picture_compression
            .map(|pc| pc.is_jpeg2000_family())
            .unwrap_or(false);
        if !is_j2k {
            return;
        }

        let j2k_sub = sub_descriptors.and_then(|sd| sd.jpeg2000_sub_descriptor.as_ref());

        let j2k_sub = match j2k_sub {
            Some(sub) => sub,
            None => {
                // Table 14 says it shall be present, but it might not be serialized in CPL
                // (it's an MXF concept). Emit warning to make this normative gap visible.
                issues.extend(
                    self.issue(&st2067_21::Jpeg2000SubDescriptor, "The image descriptor has no JPEG 2000 sub-descriptor, which JPEG 2000 images need.",
                    )
.with_detail("JPEG2000SubDescriptor is missing; it is required for JPEG 2000 picture essence")
                    .with_location(loc.clone())
                    .with_suggestion("Include JPEG2000SubDescriptor metadata in CPL/mapping when available"),
                );
                return;
            }
        };

        // Table 14: CodingStyleDefault (Coding Style) — shall be present
        if j2k_sub.coding_style_default.is_none() {
            issues.extend(
                self.issue(
                    &st2067_21::CodingStyle,
                    "The image descriptor has no JPEG 2000 coding style (CodingStyleDefault).",
                )
                .with_location(loc.clone()),
            );
        }

        // Table 14: J2CLayout — shall be present; §6.5.2 fixes its value.
        match &j2k_sub.j2c_layout {
            None => issues.extend(
                self.issue(
                    &st2067_21::J2CLayout,
                    "The image descriptor has no J2CLayout.",
                )
                .with_location(loc.clone()),
            ),
            Some(layout) => self.check_j2c_layout(layout, components, bit_depth, loc, issues),
        }

        // Table 14: J2KExtendedCapabilities — shall be present if ISO/IEC
        // 15444-15 coding is used: signalled by Rsiz bit 14 (0x4000) or by
        // the HT-J2K Picture Essence Coding label.
        let ht = is_ht(picture_compression) || j2k_sub.rsiz.is_some_and(|r| r & 0x4000 != 0);
        if ht && j2k_sub.j2k_extended_capabilities.is_none() {
            issues.extend(
                self.issue(
                    &st2067_21::J2KExtendedCapabilities, "The image descriptor has no J2KExtendedCapabilities, which HT-J2K coding needs.",
                )
                .with_location(loc.clone()),
            );
        }
        if ht && self.edition.allows_ht() {
            self.check_ht_constraints(j2k_sub, loc, issues);
        }

        self.check_ht_irv_parameter_b(j2k_sub, loc, issues);
    }

    /// Component Max Ref / Min Ref against the edition's table (2016 §6.2
    /// Table 6 with ST 2067-20 Table 10; 2020/2023 §6.3.2 Table 11, 2026
    /// §7.3.2 Table 10; ST 2067-20 §6.1.2.2.2 Table 10). The quantization
    /// system follows from the values: QE.2 has MinRef 0 at every bit
    /// depth, QE.1 more.
    fn check_component_ref_values(
        &self,
        min_ref: Option<u32>,
        max_ref: Option<u32>,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        if let (Some(min_ref), Some(max_ref)) = (min_ref, max_ref) {
            let qe = if min_ref == 0 {
                QuantizationSystem::Qe2
            } else {
                QuantizationSystem::Qe1
            };
            // Determine bit depth from max_ref
            let bit_depth = match max_ref {
                235 | 255 => Some(8u32),
                940 | 1023 => Some(10),
                3760 | 4095 => Some(12),
                60160 | 65535 => Some(16),
                _ => None,
            }
            // ST 2067-20 Table 10 has 8 and 10 bit only.
            .filter(|bd| !self.applies_st2067_20() || matches!(bd, 8 | 10));
            if let Some(bd) = bit_depth {
                if let Some((expected_min, expected_max)) = component_ref_values(qe, bd) {
                    if min_ref != expected_min || max_ref != expected_max {
                        issues.extend(
                            self.issue(
                                &st2067_21::ComponentRefValues, format!("The image ComponentMinRef {min_ref} and ComponentMaxRef {max_ref} do not match its bit depth."),
                            )
.with_detail(format!(
                                    "ComponentMinRef={}, ComponentMaxRef={} do not match \
                                     {:?} at {} bits (expected min={}, max={})",
                                    min_ref, max_ref, qe, bd, expected_min, expected_max
                                ))
                            .with_location(loc.clone()),
                        );
                    }
                }
            } else {
                // ComponentMaxRef is none of the tabulated values, so the
                // pair cannot be any row of the table.
                issues.extend(
                    self.issue(
                        &st2067_21::ComponentRefValues, format!("The image ComponentMinRef {min_ref} and ComponentMaxRef {max_ref} are not a valid pair."),
                    )
.with_detail(format!(
                            "ComponentMinRef={}, ComponentMaxRef={} are not a pair of {}; \
                             ComponentMaxRef shall be {}",
                            min_ref,
                            max_ref,
                            self.component_ref_table(),
                            if self.applies_st2067_20() {
                                "235/940 (QE.1) or 255/1023 (QE.2)"
                            } else {
                                "235/940/3760/60160 (QE.1) or 255/1023/4095/65535 (QE.2)"
                            }
                        ))
                    .with_location(loc.clone()),
                );
            }
        }
    }

    /// The Table 11 reference (2020/2023 §6.3.2 Table 11, 2026 §7.3.2
    /// Table 10).
    fn component_ref_table(&self) -> &'static str {
        if self.applies_st2067_20() {
            return "ST 2067-20 §6.1.2.2.2 Table 10";
        }
        match self.edition {
            App2EEdition::V2016 => "§6.2 Table 6 and ST 2067-20 Table 10",
            App2EEdition::V2026 => "§7.3.2 Table 10",
            _ => "§6.3.2 Table 11",
        }
    }

    /// DisplayF2Offset presence: 2020 Table 8 "Shall be present"; 2023
    /// Table 8 and 2026 Table 7 "Shall be present if interlaced structure is
    /// used and should not be present if progressive structure is used"
    /// (the progressive "should not" is not reported).
    fn check_display_f2_offset(
        &self,
        frame_layout: Option<&str>,
        display_f2_offset: Option<i32>,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        if display_f2_offset.is_some() {
            return;
        }
        let message = match self.edition {
            // ST 2067-20 Table 7: "Shall be present".
            _ if self.applies_st2067_20() => "The image descriptor has no DisplayF2Offset.",
            App2EEdition::V2020 => "The image descriptor has no DisplayF2Offset.",
            App2EEdition::V2023 | App2EEdition::V2026
                if frame_structure(frame_layout) == Some(FrameStructure::Interlaced) =>
            {
                "The image descriptor has no DisplayF2Offset, which interlaced images need."
            }
            _ => return,
        };
        issues.extend(
            self.issue(&st2067_21::DisplayF2Offset, message)
                .with_location(loc.clone()),
        );
    }

    /// 2020/2023 §6.5.2, 2026 §7.5.2: J2CLayout shall be { 'R', x, 'G', x,
    /// 'B', x, 0, ... } for R'G'B' or { 'Y', x, 'U', x, 'V', x, 0, ... } for
    /// Y'C'BC'R, x being the pixel bit depth. In RegXML the codes are
    /// CompRed/CompGreen/CompBlue, CompLuma/CompColorDifferenceU/
    /// CompColorDifferenceV and CompNull (ST 377-1 RGBALayout); trailing
    /// zero entries may be left out. The size is compared only when the
    /// bit depth is known (an unknown depth is reported by its own rule).
    fn check_j2c_layout(
        &self,
        layout: &crate::cpl::J2CLayout,
        components: ColorComponents,
        bit_depth: Option<u32>,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let (codes, sampling) = match components {
            ColorComponents::Rgb => (["CompRed", "CompGreen", "CompBlue"], "R'G'B'"),
            ColorComponents::YCbCr => (
                ["CompLuma", "CompColorDifferenceU", "CompColorDifferenceV"],
                "Y'C'BC'R",
            ),
        };
        let entries = &layout.components;
        let leading_ok = entries.len() >= 3
            && entries
                .iter()
                .zip(codes)
                .all(|(e, code)| e.code == code && bit_depth.is_none_or(|x| e.component_size == x));
        let trailing_ok = entries
            .iter()
            .skip(3)
            .all(|e| e.code == "CompNull" && e.component_size == 0);
        if leading_ok && trailing_ok {
            return;
        }
        let found = entries
            .iter()
            .map(|e| format!("{} {}", e.code, e.component_size))
            .collect::<Vec<_>>()
            .join(", ");
        let x = bit_depth.map_or("x".to_string(), |d| d.to_string());
        issues.extend(
            self.issue(
                &st2067_21::J2CLayoutValue,
                format!("The image J2CLayout does not match its {sampling} sampling."),
            )
            .with_detail(format!(
                "J2CLayout is {{ {found} }}; for {sampling} sampling it shall be \
                     {{ {} {x}, {} {x}, {} {x}, CompNull 0, ... }}",
                codes[0], codes[1], codes[2]
            ))
            .with_location(loc.clone()),
        );
    }

    /// HT-J2K codestream constraints (2023 Annex I Table I.1, 2026 Annex H
    /// Table H.1), as far as the JPEG 2000 sub-descriptor carries them: SIZ
    /// (Rsiz, sizes, origins, Csiz, Ssiz, XRsiz/YRsiz), CAP (Pcap, Ccap15)
    /// and COD (CodingStyleDefault). Rsiz bit 14 and the CAP marker are
    /// what ISO/IEC 15444-15 A.2 / A.3.1 require of an HTJ2K codestream.
    /// PPM/TLM/POC markers and tile-parts need the codestream and are not
    /// checked. One finding per broken row.
    fn check_ht_constraints(
        &self,
        j2k: &crate::cpl::JPEG2000SubDescriptor,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let table = match self.edition {
            App2EEdition::V2026 => "Table H.1",
            _ => "Table I.1",
        };
        let mut broken: Vec<String> = Vec::new();

        if let Some(rsiz) = j2k.rsiz {
            if rsiz & 0x4000 == 0 {
                broken.push(format!(
                    "Codestream: Rsiz {rsiz} does not have bit 14 set (ISO/IEC 15444-15 A.2)"
                ));
            }
        }

        let caps = j2k.j2k_extended_capabilities.as_ref();
        if let Some(pcap) = caps.and_then(|c| c.pcap) {
            if pcap != 1 << 17 {
                broken.push(format!(
                    "Capabilities: Pcap {pcap} shall have only Pcap15 set (131072)"
                ));
            }
        }
        let ccap15 = caps.and_then(|c| c.ccap15());
        if let Some(ccap15) = ccap15 {
            if ccap15 & 0xf800 != 0 {
                broken.push(format!(
                    "Capabilities: Ccap15 {ccap15:#06x} shall have bits 11-15 zero \
                     (HTONLY, SINGLEHT, RGNFREE, HOMOGENEOUS)"
                ));
            }
        }

        if let (Some(x), Some(y), Some(xt), Some(yt)) = (j2k.xsiz, j2k.ysiz, j2k.xt_siz, j2k.yt_siz)
        {
            let xto = j2k.xto_siz.unwrap_or(0);
            let yto = j2k.yto_siz.unwrap_or(0);
            if u64::from(xt) + u64::from(xto) < u64::from(x)
                || u64::from(yt) + u64::from(yto) < u64::from(y)
            {
                broken.push(format!(
                    "Tile: one tile for the whole image (XTsiz {xt} + XTOsiz {xto} >= Xsiz {x}, \
                     YTsiz {yt} + YTOsiz {yto} >= Ysiz {y})"
                ));
            }
        }
        let origins = [
            ("XOsiz", j2k.xo_siz),
            ("YOsiz", j2k.yo_siz),
            ("XTOsiz", j2k.xto_siz),
            ("YTOsiz", j2k.yto_siz),
        ];
        let non_zero: Vec<String> = origins
            .iter()
            .filter_map(|(name, v)| v.filter(|&v| v != 0).map(|v| format!("{name} {v}")))
            .collect();
        if !non_zero.is_empty() {
            broken.push(format!(
                "Image and tile origin: {} (shall be 0)",
                non_zero.join(", ")
            ));
        }

        if let Some(csiz) = j2k.csiz {
            if csiz > 4 {
                broken.push(format!("Number of components: Csiz {csiz} (shall be <= 4)"));
            }
        }
        let sizing = j2k
            .picture_component_sizing
            .as_ref()
            .map(|p| p.components.as_slice())
            .unwrap_or_default();
        let ssiz: Vec<u32> = sizing.iter().filter_map(|c| c.ssiz).collect();
        if ssiz.iter().any(|s| !(7..=15).contains(s)) || ssiz.windows(2).any(|w| w[0] != w[1]) {
            broken.push(format!(
                "Bitdepth: Ssiz {ssiz:?} (7 <= Ssiz <= 15, identical for all components)"
            ));
        }
        // Sub-sampling: (XRsiz = 1 for all i) or (XRsiz = 2 for i = {2, 3}
        // and 1 otherwise), YRsiz = 1 for all i. i counts from one: i = 2, 3
        // are C'B and C'R, components 1 and 2 of the component ordering
        // table (2023 Table 7, 2026 Table 6), which numbers them from zero
        // (Y' 0, C'B 1, C'R 2). Counted from zero, i = 2 would be C'R and
        // i = 3 a component three-component Y'C'BC'R does not have: no
        // usable layout.
        let xr: Vec<u32> = sizing.iter().map(|c| c.xr_siz.unwrap_or(1)).collect();
        let yr_ok = sizing.iter().all(|c| c.yr_siz.unwrap_or(1) == 1);
        let sub_sampled = xr
            .iter()
            .enumerate()
            .all(|(i, &v)| v == if i == 1 || i == 2 { 2 } else { 1 });
        let xr_ok = xr.iter().all(|&v| v == 1) || sub_sampled;
        if !(xr_ok && yr_ok) {
            let yr: Vec<u32> = sizing.iter().map(|c| c.yr_siz.unwrap_or(1)).collect();
            broken.push(format!("Sub-sampling: XRsiz {xr:?}, YRsiz {yr:?}"));
        }

        if let Some(cod) = j2k
            .coding_style_default
            .as_deref()
            .and_then(parse_hex_bytes)
            .filter(|b| b.len() >= 10)
        {
            let scod = cod[0];
            let progression = cod[1];
            let layers = u16::from_be_bytes([cod[2], cod[3]]);
            let levels = cod[5];
            let (xcb, ycb) = (u32::from(cod[6]) + 2, u32::from(cod[7]) + 2);
            let style = cod[8];
            let transform = cod[9];
            let precincts = &cod[10..];

            let progression_ok = match self.edition {
                App2EEdition::V2026 => progression == 2,
                _ => progression <= 4,
            };
            if !progression_ok {
                broken.push(format!(
                    "Progression order: {} ({})",
                    progression_name(progression),
                    if self.edition == App2EEdition::V2026 {
                        "shall be RPCL"
                    } else {
                        "shall be LRCP, RLCP, RPCL, PCRL or CPRL"
                    }
                ));
            }
            if layers != 1 {
                broken.push(format!("Number of layers: {layers} (shall be exactly 1)"));
            }
            if let (Some(x), Some(y)) = (j2k.xsiz, j2k.ysiz) {
                let max_levels = match x.max(y) {
                    0..=2048 => Some(5),
                    2049..=4096 => Some(6),
                    4097..=8192 => Some(7),
                    _ => None,
                };
                if let Some(max) = max_levels {
                    if !(1..=max).contains(&levels) {
                        broken.push(format!(
                            "Number of decomposition levels: NL {levels} for max(Xsiz, Ysiz) \
                             {} (shall be 1..={max})",
                            x.max(y)
                        ));
                    }
                }
            }
            // T.800 A.6.1: SPcod stores the code-block exponents minus 2.
            if !(5..=7).contains(&xcb) || !(5..=6).contains(&ycb) {
                broken.push(format!(
                    "Code-block size: xcb {xcb}, ycb {ycb} (5 <= xcb <= 7, 5 <= ycb <= 6)"
                ));
            }
            if style != 0x40 {
                broken.push(format!(
                    "Code-block style: {style:08b} (shall be 0100 0000)"
                ));
            }
            // Precinct size: PPx = PPy = 7 for the NLLL band, else 8;
            // user-defined precincts are signalled by Scod bit 0.
            let precincts_ok = scod & 1 == 1
                && precincts.len() == usize::from(levels) + 1
                && precincts
                    .iter()
                    .enumerate()
                    .all(|(i, &p)| p == if i == 0 { 0x77 } else { 0x88 });
            if !precincts_ok {
                broken.push(format!(
                    "Precinct size: Scod {scod:#04x}, precincts {} (PPx = PPy = 7 for the \
                     NLLL band, else 8; the LOCAL set also limits the lowest resolution \
                     level to PPx + PPy <= 14, ITU-T T.814 8.6, Annex {} NOTE 4)",
                    precincts
                        .iter()
                        .map(|p| format!("{p:02x}"))
                        .collect::<Vec<_>>()
                        .join(" "),
                    if self.edition == App2EEdition::V2026 {
                        "H"
                    } else {
                        "I"
                    }
                ));
            }
            // Transformation and Ccap15 bit 5 select one column: APP2.HT.REV
            // (5-3 reversible, bit 5 zero) or APP2.HT.IRV (9-7, bit 5 one).
            if let Some(ccap15) = ccap15 {
                let irv = ccap15 & (1 << 5) != 0;
                let reversible = transform == 1;
                if irv == reversible {
                    broken.push(format!(
                        "Transformation: {} with Ccap15 bit 5 = {} ({})",
                        if reversible {
                            "5-3 reversible"
                        } else {
                            "9-7 irreversible"
                        },
                        u8::from(irv),
                        "APP2.HT.REV is 5-3 with bit 5 zero, APP2.HT.IRV is 9-7 with bit 5 one"
                    ));
                }
            }
        }

        for row in broken {
            issues.extend(
                self.issue(
                    &st2067_21::HtCodestreamConstraints,
                    format!("The HT-J2K codestream breaks a constraint of {table}."),
                )
                .with_detail(format!("HT-J2K codestream breaks {table}: {row}"))
                .with_location(loc.clone()),
            );
        }
    }

    /// APP2.HT.IRV parameter B limits: 2026 Annex H Table H.1 says MAGB_P
    /// per parameter B "shall" be at most 31 and "should" be at most the
    /// Table H.3 value. This is the resolution of
    /// https://github.com/SMPTE/st2067-21/issues/7 (table values are
    /// maxima, not exact values). Only the 2026 edition has codes for these
    /// rules; the 2023 Annex I gives B as a calculated value instead.
    ///
    /// Interpretation: the APP2.HT.REV row still reads "calculated
    /// according to Table H.2", which gives a calculated value, not a
    /// limit, so no REV check is made. Issue 7 asked for maxima in both
    /// tables; for REV that is open
    /// (https://github.com/SMPTE/st2067-21/issues/7).
    ///
    /// MAGB_P is read from bits 0-4 of Ccap15 in the CPL descriptor's
    /// J2KExtendedCapabilities; bit 5 = 1 signals HTIRV (ISO/IEC
    /// 15444-15:2019 | ITU-T T.814 (06/2019) Table A.2, clauses A.3.6 and
    /// A.3.7).
    fn check_ht_irv_parameter_b(
        &self,
        j2k_sub: &crate::cpl::JPEG2000SubDescriptor,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(ccap15) = j2k_sub
            .j2k_extended_capabilities
            .as_ref()
            .and_then(|c| c.ccap15())
        else {
            return;
        };
        if ccap15 & (1 << 5) == 0 {
            return; // HTREV
        }
        let magb_p = ccap15 & 0x1f;

        if magb_p > magb_p_for_parameter_b(31) {
            issues.extend(
                self.issue(
                    &st2067_21::HtIrvParameterBMax,
                    "The HT-J2K codestream allows parameter B above 31, the limit for APP2.HT.IRV.",
                )
                .with_detail(format!(
                    "Ccap15 signals MAGB_P {magb_p} (parameter B = {}); \
                         APP2.HT.IRV requires parameter B of at most 31",
                    parameter_b(magb_p)
                ))
                .with_location(loc.clone()),
            );
            return;
        }

        // Table H.3: recommended B by Ssiz and SGcod.C (multiple component
        // transform). Skipped when either is unknown or Ssiz is not a row.
        let ssiz = j2k_sub.picture_component_sizing.as_ref().and_then(|pcs| {
            let first = pcs.components.first()?.ssiz?;
            pcs.components
                .iter()
                .all(|c| c.ssiz == Some(first))
                .then_some(first)
        });
        let mct = j2k_sub
            .coding_style_default
            .as_deref()
            .and_then(|cod| cod.as_bytes().get(8..10))
            .and_then(crate::assetmap::hex_byte);
        let (Some(ssiz), Some(mct)) = (ssiz, mct) else {
            return;
        };
        let recommended = match (ssiz, mct) {
            (7, 0) | (7, 1) => 9,
            (9, 0) | (9, 1) => 11,
            (11, 0) => 13,
            (11, 1) => 14,
            (15, 0) => 17,
            (15, 1) => 18,
            _ => return,
        };
        if magb_p > magb_p_for_parameter_b(recommended) {
            issues.extend(
                self.issue(
                    &st2067_21::HtIrvParameterBRecommended, format!("The HT-J2K codestream allows parameter B above {recommended}, the recommended limit."),
                )
.with_detail(format!(
                        "Ccap15 signals MAGB_P {magb_p} (parameter B = {}); \
                         for Ssiz {ssiz} and SGcod.C = {mct}, parameter B should be \
                         at most {recommended}",
                        parameter_b(magb_p)
                    ))
                .with_location(loc.clone()),
            );
        }
    }

    /// Homogeneous Image Essence (2020/2023 §7.2, 2026 §8.2): within a
    /// composition "all image essence characteristics specified in Section
    /// 5" (2026: Clause 6) and the JPEG 2000 profile and operating level
    /// (2020) / Encoding Constraints (2023, 2026) remain constant.
    ///
    /// Compared per image descriptor: frame size, colorimetry, pixel bit
    /// depth, frame structure, frame rate, sampling, colour components,
    /// quantization and the Picture Essence Coding profile. An unknown
    /// value is not compared. Interlaced frame rates compare equal when
    /// one SampleRate is the field rate of the other (working group #33).
    /// InstanceID, J2K default items and aspect-ratio spelling are not
    /// compared (working group #38). The CPL model keeps the
    /// profile of a Picture Essence Coding label but not its level, so
    /// levels of one profile are not told apart.
    fn validate_homogeneous_image_essence(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(edl) = &cpl.essence_descriptor_list else {
            return;
        };

        let mut ids = Vec::new();
        let frames: Vec<(ImageFrame, Option<&crate::cpl::VideoCodec>)> = edl
            .essence_descriptors
            .iter()
            .filter_map(|ed| {
                let (frame, _) = image_frame(ed)?;
                let codec = ed
                    .rgba_descriptor
                    .as_ref()
                    .and_then(|d| d.picture_compression.as_ref())
                    .or_else(|| {
                        ed.cdci_descriptor
                            .as_ref()
                            .and_then(|d| d.picture_compression.as_ref())
                    });
                ids.push(ed.id.to_string());
                Some((frame, codec))
            })
            .collect();

        fn differs<T: PartialEq>(values: impl Iterator<Item = Option<T>>) -> bool {
            let known: Vec<T> = values.flatten().collect();
            known.windows(2).any(|w| w[0] != w[1])
        }
        fn listed<T>(values: impl Iterator<Item = Option<T>>, f: impl Fn(&T) -> String) -> String {
            let mut names: Vec<String> = values.flatten().map(|v| f(&v)).collect();
            names.sort();
            names.dedup();
            names.join(", ")
        }

        let it = || frames.iter().map(|(f, _)| f);
        let mut differences: Vec<String> = Vec::new();
        if differs(it().map(|f| f.colorimetry)) {
            differences.push(format!(
                "colour system ({})",
                listed(it().map(|f| f.colorimetry), |c| c.to_string())
            ));
        }
        if differs(it().map(|f| f.width.zip(f.height))) {
            differences.push(format!(
                "image frame size ({})",
                listed(it().map(|f| f.width.zip(f.height)), |(w, h)| format!(
                    "{w}x{h}"
                ))
            ));
        }
        if differs(it().map(|f| f.bit_depth)) {
            differences.push(format!(
                "pixel bit depth ({})",
                listed(it().map(|f| f.bit_depth), |d| d.to_string())
            ));
        }
        if differs(it().map(|f| f.structure)) {
            differences.push("frame structure (progressive and interlaced)".to_string());
        }
        let rates: Vec<(u32, u32)> = it().filter_map(|f| f.frame_rate).collect();
        let interlaced = it().any(|f| f.structure == Some(FrameStructure::Interlaced));
        let same_rate = |a: (u32, u32), b: (u32, u32)| {
            a == b || (interlaced && (half_rate(a) == Some(b) || half_rate(b) == Some(a)))
        };
        if rates.windows(2).any(|w| !same_rate(w[0], w[1])) {
            differences.push(format!(
                "frame rate ({})",
                listed(rates.iter().map(|r| Some(*r)), rate_name)
            ));
        }
        if differs(it().map(|f| f.sampling)) {
            differences.push("sampling (4:2:2 and 4:4:4)".to_string());
        }
        if differs(it().map(|f| Some(f.components))) {
            differences.push("colour components (R'G'B' and Y'C'BC'R)".to_string());
        }
        if differs(it().map(|f| f.quantization)) {
            differences.push(format!(
                "quantization ({})",
                listed(it().map(|f| f.quantization), |q| format!("{q:?}"))
            ));
        }
        if differs(frames.iter().map(|(_, c)| *c)) {
            differences.push(format!(
                "JPEG 2000 profile ({})",
                listed(frames.iter().map(|(_, c)| *c), |c| c.to_string())
            ));
        }

        if !differences.is_empty() {
            // The first image descriptor that differs from the first one
            // (frame rate aside, which compares with the field rate), else
            // the last.
            let key = |(f, c): &(ImageFrame, Option<&crate::cpl::VideoCodec>)| {
                format!(
                    "{:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {}",
                    f.colorimetry,
                    f.width,
                    f.height,
                    f.bit_depth,
                    f.structure,
                    f.sampling,
                    f.components,
                    f.quantization,
                    c.map(|c| c.to_string()).unwrap_or_default()
                )
            };
            let odd = frames
                .iter()
                .position(|x| key(x) != key(&frames[0]))
                .unwrap_or(frames.len() - 1);
            issues.extend(
                self.issue(
                    &st2067_21::HomogeneousImageEssence, "The image track files of this composition do not all have the same image characteristics.",
                )
.with_detail(format!(
                        "Heterogeneous image essence: the image descriptors differ in {}; \
                         these shall remain constant within a composition",
                        differences.join("; ")
                    ))
                .with_location(Location::new().with_cpl(cpl.id).with_path(format!(
                    "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]",
                    ids[odd]
                ))),
            );
        }
    }

    /// Segment Duration (2020/2023 §7.4, 2026 §8.3.2): If the average number of audio samples per Composition
    /// Edit Unit is not an integer, the duration of each Segment shall be an integer
    /// multiple of 5/Composition Edit Rate (i.e., segment duration in edit units must
    /// be divisible by 5).
    fn validate_segment_duration(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        // Need Composition Edit Rate to compute samples-per-edit-unit.
        let edit_rate = match &cpl.edit_rate {
            Some(er) if er.numerator > 0 && er.denominator > 0 => er,
            _ => return,
        };

        // Collect audio sample rates from WAVEPCMDescriptors.
        let edl = match &cpl.essence_descriptor_list {
            Some(edl) => edl,
            None => return,
        };

        // (audio sample rate numerator, denominator) of the first audio
        // essence whose samples per Composition Edit Unit is not an integer.
        let mut non_integer_audio: Option<(u64, u64)> = None;
        for ed in &edl.essence_descriptors {
            if let Some(ref wave) = ed.wave_pcm_descriptor {
                if let Some(ref asr) = wave.audio_sample_rate {
                    // samples_per_edit_unit = (asr_num / asr_den) / (er_num / er_den)
                    //                       = (asr_num * er_den) / (asr_den * er_num)
                    // Non-integer if (asr_num * er_den) % (asr_den * er_num) != 0
                    let numerator = asr.numerator as u64 * edit_rate.denominator as u64;
                    let denominator = asr.denominator as u64 * edit_rate.numerator as u64;
                    if denominator > 0 && !numerator.is_multiple_of(denominator) {
                        non_integer_audio = Some((asr.numerator as u64, asr.denominator as u64));
                        break;
                    }
                }
            }
        }

        let Some((asr_num, asr_den)) = non_integer_audio else {
            return;
        };
        let samples_per_edit_unit = (asr_num as f64 * edit_rate.denominator as f64)
            / (asr_den as f64 * edit_rate.numerator as f64);

        // Constraint applies: each segment's duration (in edit units) must be divisible by 5.
        // The rule is about the Segment, not individual resources. ST 2067-3:
        // all Sequences of a Segment have the Segment's duration, and a
        // Sequence lasts the sum over its resources of SourceDuration
        // (default IntrinsicDuration - EntryPoint) x RepeatCount (default 1).
        // The first MainImageSequence is used; its edit rate is the
        // Composition Edit Rate.
        for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
            let segment_duration: u64 = segment
                .sequence_list
                .main_image_sequences
                .first()
                .map(|seq| {
                    seq.resource_list
                        .resources
                        .iter()
                        .map(|r| {
                            let source = r.source_duration.unwrap_or_else(|| {
                                r.intrinsic_duration
                                    .saturating_sub(r.entry_point.unwrap_or(0))
                            });
                            source.saturating_mul(r.repeat_count.unwrap_or(1))
                        })
                        .fold(0u64, u64::saturating_add)
                })
                .unwrap_or(0);

            if segment_duration > 0 && !segment_duration.is_multiple_of(5) {
                issues.extend(
                    self.issue(
                        &st2067_21::SegmentDurationMultiple, format!("Segment {} is not a multiple of 5 edit units long, as this audio sample rate needs.", seg_idx + 1),
                    )
.with_detail(format!(
                            "Segment {} duration ({} edit units) is not a multiple of 5; \
                             audio at {}/{} Hz and Composition Edit Rate {}/{} give {:.3} \
                             samples per edit unit (not an integer), so each Segment shall \
                             last an integer multiple of 5/Composition Edit Rate",
                            seg_idx + 1,
                            segment_duration,
                            asr_num,
                            asr_den,
                            edit_rate.numerator,
                            edit_rate.denominator,
                            samples_per_edit_unit,
                        ))
                    .with_location(Location::new().with_cpl(cpl.id).with_segment(seg_idx)),
                );
            }
        }
    }

    /// ST 2067-21 §6.2: Validate that required fields are present on essence descriptors.
    ///
    /// Image descriptors (RGBA/CDCI) must have: StoredWidth, StoredHeight, SampleRate,
    /// FrameLayout, ColorPrimaries, TransferCharacteristic, PictureCompression.
    fn validate_descriptor_completeness(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let edl = match &cpl.essence_descriptor_list {
            Some(edl) => edl,
            None => return,
        };

        for ed in &edl.essence_descriptors {
            let ed_loc = Location::new().with_cpl(cpl.id).with_path(format!(
                "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]",
                ed.id
            ));

            // Image descriptor required fields
            if let Some(ref rgba) = ed.rgba_descriptor {
                let mut push = |rule: &'static Rule<App2EEdition>, field: &'static str| {
                    issues.extend(
                        self.issue(rule, format!("The image descriptor has no {field}."))
                            .with_detail(format!(
                                "RGBADescriptor {}: required field {} is missing",
                                ed.id, field
                            ))
                            .with_location(ed_loc.clone()),
                    );
                };
                if rgba.stored_width.is_none() {
                    push(&st2067_21::RequiredStoredWidth, "StoredWidth");
                }
                if rgba.stored_height.is_none() {
                    push(&st2067_21::RequiredStoredHeight, "StoredHeight");
                }
                if rgba.sample_rate.is_none() {
                    push(&st2067_21::RequiredSampleRate, "SampleRate");
                }
                if rgba.frame_layout.is_none() {
                    push(&st2067_21::RequiredFrameLayout, "FrameLayout");
                }
                if rgba.color_primaries.is_none() {
                    push(&st2067_21::RequiredColorPrimaries, "ColorPrimaries");
                }
                if rgba.transfer_characteristic.is_none() {
                    push(
                        &st2067_21::RequiredTransferCharacteristic,
                        "TransferCharacteristic",
                    );
                }
                if rgba.picture_compression.is_none() {
                    push(&st2067_21::RequiredPictureCompression, "PictureCompression");
                }
            }

            if let Some(ref cdci) = ed.cdci_descriptor {
                let mut push = |rule: &'static Rule<App2EEdition>, field: &'static str| {
                    issues.extend(
                        self.issue(rule, format!("The image descriptor has no {field}."))
                            .with_detail(format!(
                                "CDCIDescriptor {}: required field {} is missing",
                                ed.id, field
                            ))
                            .with_location(ed_loc.clone()),
                    );
                };
                if cdci.stored_width.is_none() {
                    push(&st2067_21::RequiredStoredWidth, "StoredWidth");
                }
                if cdci.stored_height.is_none() {
                    push(&st2067_21::RequiredStoredHeight, "StoredHeight");
                }
                if cdci.sample_rate.is_none() {
                    push(&st2067_21::RequiredSampleRate, "SampleRate");
                }
                if cdci.frame_layout.is_none() {
                    push(&st2067_21::RequiredFrameLayout, "FrameLayout");
                }
                if cdci.color_primaries.is_none() {
                    push(&st2067_21::RequiredColorPrimaries, "ColorPrimaries");
                }
                if cdci.transfer_characteristic.is_none() {
                    push(
                        &st2067_21::RequiredTransferCharacteristic,
                        "TransferCharacteristic",
                    );
                }
                if cdci.picture_compression.is_none() {
                    push(&st2067_21::RequiredPictureCompression, "PictureCompression");
                }
                if cdci.component_depth.is_none() {
                    push(&st2067_21::RequiredComponentDepth, "ComponentDepth");
                }
            }
        }
    }

    /// Each image frame shall conform to one column of the edition's
    /// image-characteristics table (2020/2023 §5.2 Table 3, 2026 §6.2.1
    /// Table 2): all of its characteristics have to fit the same column.
    ///
    /// When no column fits, the closest column is the one with the fewest
    /// differing characteristics; ties go to a column with the descriptor's
    /// frame structure, then its colour components, then its colorimetry,
    /// then table order. Each
    /// differing characteristic is reported under the closest existing code:
    ///
    /// | Characteristic            | Code                    |
    /// |---------------------------|-------------------------|
    /// | image frame size          | `Resolution`            |
    /// | frame rate                | `FrameRate`             |
    /// | colorimetry               | `ColorSystem`           |
    /// | Y'C'BC'R vs R'G'B'        | `ColorSystem`           |
    /// | pixel bit depth (CDCI)    | `ComponentDepth`        |
    /// | pixel bit depth (RGBA)    | `ComponentRefValues`    |
    /// | quantization (RGBA)       | `ComponentRefValues`    |
    /// | progressive / interlaced  | `FrameLayoutInterlaced` |
    /// | 4:2:2 vs 4:4:4            | `HorizontalSubsampling` |
    fn validate_image_characteristics(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        // ST 2067-20 §5.1.2 Table 2, for an Application #2 CPL and, through
        // ST 2067-21:2014/2016 §4.1, for an App #2E 2014 or 2016 CPL, whose
        // frames may also fit that edition's own table instead.
        let mut also = None;
        let (name, table, columns) = match self.st2067_20 {
            Some(scope) => {
                if !scope.standalone {
                    also = self.edition.supported_images();
                }
                (scope.edition.name(), "§5.1.2 Table 2", TABLE_2_ST2067_20)
            }
            None => {
                let Some((table, columns)) = self.edition.image_characteristics() else {
                    return;
                };
                (self.edition.name(), table, columns)
            }
        };
        let Some(edl) = &cpl.essence_descriptor_list else {
            return;
        };

        let stereo = descriptor_extras::stereoscopic_descriptors(cpl);
        for ed in &edl.essence_descriptors {
            let Some((mut frame, kind)) = image_frame(ed) else {
                continue;
            };
            frame.stereoscopic = descriptor_extras::is_stereoscopic(&stereo, ed);

            let candidates: Vec<(usize, Vec<Characteristic>)> = columns
                .iter()
                .enumerate()
                .map(|(i, c)| (i, c.mismatches(&frame)))
                .collect();
            if candidates.iter().any(|(_, m)| m.is_empty())
                || also.is_some_and(|(_, own)| own.iter().any(|c| c.mismatches(&frame).is_empty()))
            {
                continue;
            }
            let Some((closest, differences)) = candidates.into_iter().min_by_key(|(i, m)| {
                (
                    m.len(),
                    m.contains(&Characteristic::Structure),
                    m.contains(&Characteristic::Components),
                    m.contains(&Characteristic::Colorimetry),
                    *i,
                )
            }) else {
                continue;
            };
            let column = &columns[closest];
            let loc = Location::new().with_cpl(cpl.id).with_path(format!(
                "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]",
                ed.id
            ));

            let mut found: Vec<(&'static Rule<App2EEdition>, String)> = Vec::new();
            for difference in differences {
                let (rule, detail) = match difference {
                    Characteristic::Size => (
                        &st2067_21::Resolution,
                        format!(
                            "image frame {}x{} is outside 1..{} x 1..{}",
                            frame.width.unwrap_or(0),
                            frame.height.unwrap_or(0),
                            column.max_width,
                            column.max_height
                        ),
                    ),
                    Characteristic::Colorimetry => (
                        &st2067_21::ColorSystem,
                        format!(
                            "colorimetry {} is not {}",
                            frame.colorimetry.map(|c| c.designator()).unwrap_or("?"),
                            names(column.colorimetry, |c| c.designator().to_string())
                        ),
                    ),
                    Characteristic::BitDepth => (
                        if kind == "CDCI" {
                            &st2067_21::ComponentDepth
                        } else {
                            &st2067_21::ComponentRefValues
                        },
                        format!(
                            "pixel bit depth {} is not {}",
                            frame.bit_depth.unwrap_or(0),
                            names(column.bit_depths, |d| d.to_string())
                        ),
                    ),
                    Characteristic::Structure => (
                        &st2067_21::FrameLayoutInterlaced,
                        format!(
                            "frame structure is {}, the column is {}",
                            match frame.structure {
                                Some(FrameStructure::Interlaced) => "interlaced",
                                _ => "progressive",
                            },
                            match column.structure {
                                FrameStructure::Interlaced => "interlaced",
                                FrameStructure::Progressive => "progressive",
                            }
                        ),
                    ),
                    Characteristic::FrameRate => (
                        &st2067_21::FrameRate,
                        format!(
                            "frame rate {} is not {}",
                            frame.frame_rate.as_ref().map(rate_name).unwrap_or_default(),
                            names(column.frame_rates, rate_name)
                        ),
                    ),
                    Characteristic::Sampling => (
                        &st2067_21::HorizontalSubsampling,
                        format!(
                            "sampling is {}, the column is {}",
                            match frame.sampling {
                                Some(Sampling::S422) => "4:2:2",
                                _ => "4:4:4",
                            },
                            match column.sampling {
                                Sampling::S422 => "4:2:2",
                                Sampling::S444 => "4:4:4",
                            }
                        ),
                    ),
                    Characteristic::Components => (
                        &st2067_21::ColorSystem,
                        format!(
                            "color components are {}, the column allows {}",
                            match frame.components {
                                ColorComponents::YCbCr => "Y'C'BC'R",
                                ColorComponents::Rgb => "R'G'B'",
                            },
                            names(column.components, |c| match c {
                                ColorComponents::YCbCr => "Y'C'BC'R".to_string(),
                                ColorComponents::Rgb => "R'G'B'".to_string(),
                            })
                        ),
                    ),
                    Characteristic::Stereoscopy => (
                        &st2067_21::StereoscopicInterlaced,
                        "the image is stereoscopic; only progressive columns allow \
                         stereoscopic images"
                            .to_string(),
                    ),
                    Characteristic::Quantization => (
                        &st2067_21::ComponentRefValues,
                        format!(
                            "quantization {:?} is not {}",
                            frame.quantization.unwrap_or(QuantizationSystem::Qe1),
                            names(column.quantization, |q| format!("{q:?}"))
                        ),
                    ),
                };
                found.push((rule, detail));
            }
            let message =
                format!("The image characteristics match no profile column of {name} {table}.");
            let detail = |what: &str| {
                format!(
                    "{kind} descriptor {}: image characteristics fit no column of {} {}{}; \
                     closest column \"{}\": {}",
                    ed.id,
                    name,
                    table,
                    also.map(|(own, _)| format!(" nor of {own}"))
                        .unwrap_or_default(),
                    column.label,
                    what
                )
            };
            match self.st2067_20 {
                // One ST 2067-20 rule for the whole table: one finding.
                Some(scope) => issues.push(
                    ValidationIssue::from_rule(
                        &st2067_20::ImageCharacteristics,
                        scope.edition,
                        message,
                    )
                    .with_detail(detail(
                        &found
                            .iter()
                            .map(|(_, d)| d.as_str())
                            .collect::<Vec<_>>()
                            .join("; "),
                    ))
                    .with_location(loc),
                ),
                None => {
                    for (rule, what) in found {
                        issues.extend(
                            self.issue(rule, message.clone())
                                .with_detail(detail(&what))
                                .with_location(loc.clone()),
                        );
                    }
                }
            }
        }
    }

    /// 2014 §6.1.1–6.1.4 and 2016 §6.1.1–6.1.3, §6.2, §6.3: the items an
    /// edition fixes for the colorimetry systems it defines.
    ///
    /// These editions extend ST 2067-20, which defines COLOR.1–COLOR.3; they
    /// only constrain descriptors using a system they define (2014:
    /// COLOR.4/5; 2016: COLOR.4–7). A system counts as used when the
    /// descriptor carries a UL that only that edition's systems use; all of
    /// the system's items then have to carry the edition's values, and the
    /// edition's reference-level tables apply.
    /// ST 2067-21:2016 §6.1.4: "The value of the Picture Essence Coding item
    /// shall reflect the JPEG 2000 profile and operating level used to
    /// encode the image essence." A JPEG 2000 node label (03010100, or the
    /// HT-J2K node 03010800) names neither. Other labels are left alone:
    /// 2016 has no profile table rules in imferno.
    fn check_picture_essence_coding_2016(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        use crate::cpl::VideoCodec;
        let Some(edl) = &cpl.essence_descriptor_list else {
            return;
        };
        for ed in &edl.essence_descriptors {
            let (kind, codec) = if let Some(ref rgba) = ed.rgba_descriptor {
                ("RGBADescriptor", rgba.picture_compression.as_ref())
            } else if let Some(ref cdci) = ed.cdci_descriptor {
                ("CDCIDescriptor", cdci.picture_compression.as_ref())
            } else {
                continue;
            };
            let label = match codec {
                Some(VideoCodec::Jpeg2000) => "JPEG 2000 node label (04010202.03010100)",
                Some(VideoCodec::Jpeg2000HtNode) => "HT-J2K node label (04010202.03010800)",
                _ => continue,
            };
            let loc = Location::new().with_cpl(cpl.id).with_path(format!(
                "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/{}",
                ed.id, kind
            ));
            issues.extend(
                self.issue(
                    &st2067_21::PictureEssenceCoding,
                    "The image coding label names no JPEG 2000 profile or level.",
                )
                .with_detail(format!(
                    "Picture Essence Coding is the {label}, which identifies no JPEG 2000 \
                         profile or operating level"
                ))
                .with_location(loc),
            );
        }
    }

    fn validate_colorimetry_items_2014_2016(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let systems: &[EditionColorSystem] = match self.edition {
            App2EEdition::V2014 => SYSTEMS_2014,
            App2EEdition::V2016 => SYSTEMS_2016,
            _ => return,
        };
        let Some(edl) = &cpl.essence_descriptor_list else {
            return;
        };

        for ed in &edl.essence_descriptors {
            let (kind, cp, tc, ce) = if let Some(ref rgba) = ed.rgba_descriptor {
                // Coding Equations do not apply to R'G'B' components.
                (
                    "RGBADescriptor",
                    rgba.color_primaries.as_ref(),
                    rgba.transfer_characteristic.as_ref(),
                    None,
                )
            } else if let Some(ref cdci) = ed.cdci_descriptor {
                (
                    "CDCIDescriptor",
                    cdci.color_primaries.as_ref(),
                    cdci.transfer_characteristic.as_ref(),
                    cdci.coding_equations.as_ref(),
                )
            } else {
                continue;
            };
            let loc = Location::new().with_cpl(cpl.id).with_path(format!(
                "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/{}",
                ed.id, kind
            ));

            let used: Vec<&EditionColorSystem> = systems
                .iter()
                .filter(|s| {
                    tc.is_some_and(|tc| s.indicates_tc && *tc == s.transfer)
                        || cp.is_some_and(|cp| s.indicates_cp && *cp == s.primaries)
                        || ce.is_some_and(|ce| {
                            s.coding.as_ref().is_some_and(|c| s.indicates_ce && ce == c)
                        })
                })
                .collect();
            if used.is_empty() {
                continue;
            }
            let matched = used.iter().find(|s| {
                tc.is_some_and(|tc| *tc == s.transfer)
                    && cp.is_some_and(|cp| *cp == s.primaries)
                    && match (ce, &s.coding) {
                        (Some(ce), Some(required)) => ce == required,
                        _ => true,
                    }
            });
            let Some(system) = matched else {
                issues.extend(
                    self.issue(
                        &st2067_21::ColorSystem,
                        format!(
                            "The image color values are not the ones {} requires.",
                            self.edition.name()
                        ),
                    )
                    .with_detail(format!(
                        "{kind} {}: ColorPrimaries={}, TransferCharacteristic={}{} do not \
                             carry the values {} requires for {}",
                        ed.id,
                        cp.map(|v| v.to_string()).unwrap_or_else(|| "absent".into()),
                        tc.map(|v| v.to_string()).unwrap_or_else(|| "absent".into()),
                        ce.map(|v| format!(", CodingEquations={v}"))
                            .unwrap_or_default(),
                        self.edition.name(),
                        used.iter().map(|s| s.name).collect::<Vec<_>>().join(" or ")
                    ))
                    .with_location(loc),
                );
                continue;
            };

            if let Some(ref cdci) = ed.cdci_descriptor {
                let Some(depth) = cdci.component_depth else {
                    continue;
                };
                let Some(&(_, black, white, range)) =
                    system.ref_levels.iter().find(|(d, ..)| *d == depth)
                else {
                    // The edition gives no values for this bit depth.
                    continue;
                };
                for (rule, item, value, expected) in [
                    (
                        &st2067_21::BlackRefLevel,
                        "BlackRefLevel",
                        cdci.black_ref_level,
                        black,
                    ),
                    (
                        &st2067_21::WhiteRefLevel,
                        "WhiteRefLevel",
                        cdci.white_ref_level,
                        white,
                    ),
                    (
                        &st2067_21::ColorRange,
                        "ColorRange",
                        cdci.color_range,
                        range,
                    ),
                ] {
                    if let Some(value) = value {
                        if value != expected {
                            issues.extend(
                                self.issue(rule, format!("The image {item} is {value}; {} at {depth} bits needs {expected}.", system.name),
                                )
.with_detail(format!(
                                        "{item}={value} for {} at {depth}-bit; {} requires {expected}",
                                        system.name,
                                        self.edition.name()
                                    ))
                                .with_location(loc.clone()),
                            );
                        }
                    }
                }
            }
        }
    }
}

/// The image-characteristics tuple of an RGBA or CDCI descriptor and the
/// descriptor kind, or `None` for other descriptors.
fn image_frame(ed: &crate::cpl::EssenceDescriptor) -> Option<(ImageFrame, &'static str)> {
    if let Some(ref rgba) = ed.rgba_descriptor {
        let (bit_depth, quantization) =
            rgba_depth_and_quantization(rgba.component_min_ref, rgba.component_max_ref);
        let colorimetry = match (&rgba.color_primaries, &rgba.transfer_characteristic) {
            (Some(cp), Some(tc)) => ColorSystem::from_components(cp, tc, None),
            _ => None,
        };
        return Some((
            ImageFrame {
                width: rgba.stored_width,
                height: rgba
                    .stored_height
                    .map(|h| image_frame_height(h, rgba.frame_layout.as_deref())),
                colorimetry,
                bit_depth,
                structure: frame_structure(rgba.frame_layout.as_deref()),
                frame_rate: rgba.sample_rate.as_ref().and_then(reduce_rate),
                sampling: Some(Sampling::S444),
                components: ColorComponents::Rgb,
                quantization,
                stereoscopic: false,
            },
            "RGBA",
        ));
    }
    let cdci = ed.cdci_descriptor.as_ref()?;
    let colorimetry = match (
        &cdci.color_primaries,
        &cdci.transfer_characteristic,
        &cdci.coding_equations,
    ) {
        (Some(cp), Some(tc), Some(ce)) => ColorSystem::from_components(cp, tc, Some(ce)),
        _ => None,
    };
    // 2020/2023 §6.4.2 (2026 §7.4.2): Horizontal Subsampling 01h
    // is 4:4:4 and 02h is 4:2:2; Vertical Subsampling is 01h.
    let sampling = match (cdci.horizontal_subsampling, cdci.vertical_subsampling) {
        (Some(1), Some(1) | None) => Some(Sampling::S444),
        (Some(2), Some(1) | None) => Some(Sampling::S422),
        _ => None,
    };
    Some((
        ImageFrame {
            width: cdci.stored_width,
            height: cdci
                .stored_height
                .map(|h| image_frame_height(h, cdci.frame_layout.as_deref())),
            colorimetry,
            bit_depth: cdci.component_depth,
            structure: frame_structure(cdci.frame_layout.as_deref()),
            frame_rate: cdci.sample_rate.as_ref().and_then(reduce_rate),
            sampling,
            components: ColorComponents::YCbCr,
            // Table 3 lists only QE.1 for Y'C'BC'R; the CDCI
            // descriptor does not carry the quantization
            // system (its ref levels are checked separately).
            quantization: None,
            stereoscopic: false,
        },
        "CDCI",
    ))
}

/// Whether Picture Essence Coding names ISO/IEC 15444-15 (HT-J2K) coding.
fn is_ht(codec: Option<&crate::cpl::VideoCodec>) -> bool {
    matches!(
        codec,
        Some(crate::cpl::VideoCodec::Jpeg2000Ht | crate::cpl::VideoCodec::Jpeg2000HtNode)
    )
}

/// Bytes of a hex string (CodingStyleDefault), or `None` if it is not hex.
fn parse_hex_bytes(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect()
}

/// ISO/IEC 15444-1 progression order names (SGcod).
fn progression_name(order: u8) -> String {
    match order {
        0 => "LRCP".to_string(),
        1 => "RLCP".to_string(),
        2 => "RPCL".to_string(),
        3 => "PCRL".to_string(),
        4 => "CPRL".to_string(),
        other => format!("{other} (unknown)"),
    }
}

fn frame_structure(frame_layout: Option<&str>) -> Option<FrameStructure> {
    match frame_layout {
        Some("FullFrame") => Some(FrameStructure::Progressive),
        Some("SeparateFields") => Some(FrameStructure::Interlaced),
        _ => None,
    }
}

/// A colorimetry system as defined by the 2014 or 2016 edition: the UL
/// values of §6.1.1–6.1.3 and the CDCI reference levels of 2014 §6.1.4
/// Table 4 / 2016 §6.3 Table 7 as `(bit depth, black, white, color range)`.
struct EditionColorSystem {
    name: &'static str,
    transfer: TransferCharacteristic,
    primaries: ColorPrimaries,
    coding: Option<CodingEquations>,
    /// Whether the item's value is used only by systems this edition
    /// defines (and so signals that one of them is used).
    indicates_tc: bool,
    indicates_cp: bool,
    indicates_ce: bool,
    ref_levels: &'static [(u32, u32, u32, u32)],
}

const REF_COLOR4: &[(u32, u32, u32, u32)] = &[(8, 16, 235, 254), (10, 64, 940, 1013)];

/// ST 2067-21:2014 §6.1.1–6.1.4 (p5–6). COLOR.5 uses the BT.709 Coding
/// Equations UL in this edition (§6.1.2), and Table 4 gives COLOR.5 values
/// for 10 bit only.
const SYSTEMS_2014: &[EditionColorSystem] = &[
    EditionColorSystem {
        name: "COLOR.4",
        transfer: TransferCharacteristic::XvYcc709,
        primaries: ColorPrimaries::Bt709,
        coding: Some(CodingEquations::Bt709),
        indicates_tc: true,
        indicates_cp: false,
        indicates_ce: false,
        ref_levels: REF_COLOR4,
    },
    EditionColorSystem {
        name: "COLOR.5",
        transfer: TransferCharacteristic::Bt2020,
        primaries: ColorPrimaries::Bt2020,
        coding: Some(CodingEquations::Bt709),
        indicates_tc: true,
        indicates_cp: true,
        indicates_ce: false,
        ref_levels: &[(10, 64, 940, 897)],
    },
];

const REF_COLOR5_7_2016: &[(u32, u32, u32, u32)] = &[
    (10, 64, 940, 897),
    (12, 256, 3760, 3585),
    (16, 4096, 60160, 57345),
];

/// ST 2067-21:2016 §6.1.1–6.1.3 and §6.3 Table 7 (p8–10). §6.1.2 gives no
/// Coding Equations value for COLOR.6 (R'G'B' only), and Table 7 has no
/// COLOR.6 entry.
const SYSTEMS_2016: &[EditionColorSystem] = &[
    EditionColorSystem {
        name: "COLOR.4",
        transfer: TransferCharacteristic::XvYcc709,
        primaries: ColorPrimaries::Bt709,
        coding: Some(CodingEquations::Bt709),
        indicates_tc: true,
        indicates_cp: false,
        indicates_ce: false,
        ref_levels: REF_COLOR4,
    },
    EditionColorSystem {
        name: "COLOR.5",
        transfer: TransferCharacteristic::Bt2020,
        primaries: ColorPrimaries::Bt2020,
        coding: Some(CodingEquations::Bt2020Ncl),
        indicates_tc: true,
        indicates_cp: true,
        indicates_ce: true,
        ref_levels: REF_COLOR5_7_2016,
    },
    EditionColorSystem {
        name: "COLOR.6",
        transfer: TransferCharacteristic::PqSt2084,
        primaries: ColorPrimaries::P3D65,
        coding: None,
        indicates_tc: true,
        indicates_cp: true,
        indicates_ce: false,
        ref_levels: &[],
    },
    EditionColorSystem {
        name: "COLOR.7",
        transfer: TransferCharacteristic::PqSt2084,
        primaries: ColorPrimaries::Bt2020,
        coding: Some(CodingEquations::Bt2020Ncl),
        indicates_tc: true,
        indicates_cp: true,
        indicates_ce: true,
        ref_levels: REF_COLOR5_7_2016,
    },
];

/// Parameter B of the MAGB_P set signalled by bits 0-4 of Ccap15, per
/// ISO/IEC 15444-15:2019 | ITU-T T.814 (06/2019) clause A.3.7 and Table 4:
/// 8 for P = 0, P + 8 for P < 20, 4(P - 19) + 27 for 20 <= P < 31, and 74
/// for P = 31. Clause 8.7.3 bounds the HT cleanup magnitudes of a set by
/// its B, so a larger B never admits fewer codestreams.
///
/// The smallest MAGB_P whose parameter B is at least `b`.
fn magb_p_for_parameter_b(b: u16) -> u16 {
    (0..=31).find(|&p| parameter_b(p) >= b).unwrap_or(31)
}

/// Parameter B of set MAGB_P (T.814 clause A.3.7, Table 4).
fn parameter_b(magb_p: u16) -> u16 {
    match magb_p {
        0 => 8,
        1..=19 => magb_p + 8,
        20..=30 => 4 * (magb_p - 19) + 27,
        _ => 74,
    }
}

/// Builder methods on a finding that may not exist in the validated edition
/// (see [`App2E::issue`]).
trait MaybeIssue {
    fn with_location(self, location: Location) -> Self;
    fn with_suggestion(self, suggestion: impl Into<String>) -> Self;
    fn with_detail(self, detail: impl Into<String>) -> Self;
}

impl MaybeIssue for Option<ValidationIssue> {
    fn with_location(self, location: Location) -> Self {
        self.map(|i| i.with_location(location))
    }
    fn with_suggestion(self, suggestion: impl Into<String>) -> Self {
        self.map(|i| i.with_suggestion(suggestion))
    }
    fn with_detail(self, detail: impl Into<String>) -> Self {
        self.map(|i| i.with_detail(detail))
    }
}

#[cfg(test)]
mod ht_parameter_b_tests {
    use super::*;
    use crate::cpl::parse_cpl;
    use crate::Severity;

    const HT_CPL: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-data/HT/IMP/CPL_67be5fc8-87f1-4172-8d52-819ca14c7a20.xml"
    ));

    /// The HT fixture is 12-bit (Ssiz 11), MCT on, HTIRV; its Ccap15 is 38
    /// (bit 5 set, MAGB_P 6, B = 14 = the Table H.3 value).
    fn issues_with_ccap15(edition: App2EEdition, ccap15: u16) -> Vec<ValidationIssue> {
        let xml = HT_CPL.replace(
            "<r2:UInt16>38</r2:UInt16>",
            &format!("<r2:UInt16>{ccap15}</r2:UInt16>"),
        );
        let cpl = parse_cpl(&xml).expect("HT fixture parses");
        App2E::new(edition).validate(&cpl)
    }

    fn has(issues: &[ValidationIssue], code: &str) -> bool {
        issues.iter().any(|i| i.code == code)
    }

    const MAX: &str = "ST2067-21:2026:H/HtIrvParameterBMax";
    const REC: &str = "ST2067-21:2026:H/HtIrvParameterBRecommended";

    #[test]
    fn magb_mapping_round_trips() {
        assert_eq!(magb_p_for_parameter_b(31), 20);
        assert_eq!(parameter_b(20), 31);
        assert_eq!(magb_p_for_parameter_b(14), 6);
        assert_eq!(parameter_b(21), 35);
        // T.814 Table 4 rows.
        let table4: [u16; 32] = [
            8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 31, 35,
            39, 43, 47, 51, 55, 59, 63, 67, 71, 74,
        ];
        for (p, b) in table4.iter().enumerate() {
            assert_eq!(parameter_b(p as u16), *b, "MAGB{p}");
            assert_eq!(magb_p_for_parameter_b(*b), p as u16, "B {b}");
        }
    }

    #[test]
    fn ccap15_is_read_from_cpl_descriptor() {
        let cpl = parse_cpl(HT_CPL).unwrap();
        let eds = &cpl
            .essence_descriptor_list
            .as_ref()
            .unwrap()
            .essence_descriptors;
        let ccap15 = eds.iter().find_map(|d| {
            let sd = d
                .rgba_descriptor
                .as_ref()
                .and_then(|r| r.sub_descriptors.as_ref())
                .or_else(|| {
                    d.cdci_descriptor
                        .as_ref()
                        .and_then(|c| c.sub_descriptors.as_ref())
                })?;
            sd.jpeg2000_sub_descriptor
                .as_ref()?
                .j2k_extended_capabilities
                .as_ref()?
                .ccap15()
        });
        assert_eq!(ccap15, Some(38));
    }

    #[test]
    fn table_value_passes() {
        let issues = issues_with_ccap15(App2EEdition::V2026, 38);
        assert!(!has(&issues, MAX) && !has(&issues, REC), "{issues:#?}");
    }

    #[test]
    fn above_table_value_warns() {
        // MAGB_P 7: B = 15 > 14 (Ssiz 11, SGcod.C = 1).
        let issues = issues_with_ccap15(App2EEdition::V2026, 32 | 7);
        assert!(!has(&issues, MAX), "{issues:#?}");
        let i = issues.iter().find(|i| i.code == REC).expect("warning");
        assert_eq!(i.severity, Severity::Warning);
    }

    #[test]
    fn b_31_is_allowed_but_above_is_an_error() {
        let at_31 = issues_with_ccap15(App2EEdition::V2026, 32 | 20);
        assert!(!has(&at_31, MAX), "{at_31:#?}");
        assert!(has(&at_31, REC));
        let above = issues_with_ccap15(App2EEdition::V2026, 32 | 21);
        let i = above.iter().find(|i| i.code == MAX).expect("max error");
        assert_eq!(i.severity, Severity::Error);
        assert!(!has(&above, REC));
    }

    #[test]
    fn htrev_is_not_checked() {
        let issues = issues_with_ccap15(App2EEdition::V2026, 25);
        assert!(!has(&issues, MAX) && !has(&issues, REC), "{issues:#?}");
    }

    #[test]
    fn not_reported_under_2023() {
        let issues = issues_with_ccap15(App2EEdition::V2023, 32 | 25);
        assert!(
            !issues.iter().any(|i| i.code.contains("ParameterB")),
            "{issues:#?}"
        );
    }
}

/// Review 2026-11, App #2E image: checks driven by the real HT fixture
/// (RGBA, 1920x1080, 12-bit QE.2, HT-J2K 03010801, CPRL, one layer, NL 5,
/// HTIRV) with one item changed per case.
#[cfg(test)]
mod image_item_tests {
    use super::*;
    use crate::cpl::parse_cpl;

    const HT_CPL: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-data/HT/IMP/CPL_67be5fc8-87f1-4172-8d52-819ca14c7a20.xml"
    ));

    const COD: &str = "01040001010503034000778888888888";

    fn issues(edition: App2EEdition, xml: &str) -> Vec<ValidationIssue> {
        App2E::new(edition).validate(&parse_cpl(xml).expect("fixture parses"))
    }

    /// Messages of `rule` reported for `edition` on `xml`.
    fn reported(edition: App2EEdition, xml: &str, rule: &Rule<App2EEdition>) -> Vec<String> {
        let code = rule.code(edition).expect("rule in edition");
        issues(edition, xml)
            .into_iter()
            .filter(|i| i.code == code)
            .map(|i| i.message)
            .collect()
    }

    fn edit(from: &str, to: &str) -> String {
        assert!(HT_CPL.contains(from), "fixture lacks {from}");
        HT_CPL.replacen(from, to, 1)
    }

    /// The J2CLayout of the JPEG 2000 sub-descriptor, which follows the
    /// top-level PixelLayout in the fixture.
    fn edit_j2c_layout(f: impl Fn(&str) -> String) -> String {
        let at = HT_CPL.find("<r1:J2CLayout>").unwrap();
        let (head, rest) = HT_CPL.split_at(at);
        format!("{head}{}", f(rest))
    }

    fn edit_cod(f: impl Fn(&mut Vec<u8>)) -> String {
        let mut b: Vec<u8> = (0..COD.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&COD[i..i + 2], 16).unwrap())
            .collect();
        f(&mut b);
        let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
        edit(COD, &hex)
    }

    const NULL_ENTRY: &str =
        "<r2:Code>CompNull</r2:Code>\n                <r2:ComponentSize>0</r2:ComponentSize>";

    /// The unmodified fixture (2023 AppId, progressive, CPRL) breaks none
    /// of the rules under 2023.
    #[test]
    fn fixture_is_clean_under_2023() {
        for rule in [
            &st2067_21::J2CLayoutValue,
            &st2067_21::PictureEssenceCoding,
            &st2067_21::HtCodestreamConstraints,
            &st2067_21::ComponentRefValues,
            &st2067_21::DisplayF2Offset,
            &st2067_21::HomogeneousImageEssence,
            &st2067_21::J2KExtendedCapabilities,
        ] {
            assert_eq!(
                reported(App2EEdition::V2023, HT_CPL, rule),
                Vec::<String>::new(),
                "{}",
                rule.name
            );
        }
    }

    // ── H43: J2CLayout value (2020/2023 §6.5.2, 2026 §7.5.2) ─────────────

    #[test]
    fn j2c_layout_size_must_be_the_pixel_bit_depth() {
        let xml = edit_j2c_layout(|rest| {
            rest.replacen(
                "<r2:ComponentSize>12</r2:ComponentSize>",
                "<r2:ComponentSize>8</r2:ComponentSize>",
                1,
            )
        });
        for e in [
            App2EEdition::V2020,
            App2EEdition::V2023,
            App2EEdition::V2026,
        ] {
            assert_eq!(
                reported(e, &xml, &st2067_21::J2CLayoutValue).len(),
                1,
                "{e:?}"
            );
        }
    }

    #[test]
    fn j2c_layout_codes_must_match_the_sampling() {
        // Y/U/V codes on an R'G'B' (RGBA) descriptor.
        let xml = edit_j2c_layout(|rest| {
            rest.replacen("CompRed", "CompLuma", 1)
                .replacen("CompGreen", "CompColorDifferenceU", 1)
                .replacen("CompBlue", "CompColorDifferenceV", 1)
        });
        assert_eq!(
            reported(App2EEdition::V2023, &xml, &st2067_21::J2CLayoutValue).len(),
            1
        );
        // A non-zero entry after the three components.
        let xml = edit_j2c_layout(|rest| {
            rest.replacen(
                NULL_ENTRY,
                "<r2:Code>CompAlpha</r2:Code>\n                <r2:ComponentSize>12</r2:ComponentSize>",
                1,
            )
        });
        assert_eq!(
            reported(App2EEdition::V2023, &xml, &st2067_21::J2CLayoutValue).len(),
            1
        );
    }

    // ── H44: RGBA ComponentMaxRef/MinRef (2020/2023 Table 11, 2026 Table 10)

    #[test]
    fn component_refs_outside_table_11_are_reported() {
        for (min, max) in [(0, 1000), (0, 4000), (16, 1019), (64, 4095)] {
            let xml = edit(
                "<r1:ComponentMinRef>0</r1:ComponentMinRef>\n        <r1:ComponentMaxRef>4095</r1:ComponentMaxRef>",
                &format!(
                    "<r1:ComponentMinRef>{min}</r1:ComponentMinRef>\n        <r1:ComponentMaxRef>{max}</r1:ComponentMaxRef>"
                ),
            );
            for e in [
                App2EEdition::V2020,
                App2EEdition::V2023,
                App2EEdition::V2026,
            ] {
                assert!(
                    !reported(e, &xml, &st2067_21::ComponentRefValues).is_empty(),
                    "{e:?}: MinRef {min} / MaxRef {max} is not a Table 11 pair"
                );
            }
        }
    }

    // ── H45: Picture Essence Coding (2020/2023 §6.2.5, 2026 §7.2.5) ─────

    const HT_LEAF: &str = "04010202.03010801";

    #[test]
    fn ht_node_label_is_not_the_ht_label() {
        let xml = edit(HT_LEAF, "04010202.03010800");
        for e in [App2EEdition::V2023, App2EEdition::V2026] {
            assert_eq!(
                reported(e, &xml, &st2067_21::PictureEssenceCoding).len(),
                1,
                "{e:?}"
            );
        }
        // 2020 has no HT-J2K at all; that stays J2KHtNotAllowed.
        assert_eq!(
            reported(App2EEdition::V2020, &xml, &st2067_21::J2KHtNotAllowed).len(),
            1
        );
    }

    #[test]
    fn jpeg2000_node_label_names_no_profile_or_level() {
        let xml = edit(HT_LEAF, "04010202.03010100");
        for e in [
            App2EEdition::V2020,
            App2EEdition::V2023,
            App2EEdition::V2026,
        ] {
            assert_eq!(
                reported(e, &xml, &st2067_21::PictureEssenceCoding).len(),
                1,
                "{e:?}"
            );
        }
    }

    /// ST 2067-21:2016 §6.1.4 has the same SHALL as 2020 §6.2.5: "The value
    /// of the Picture Essence Coding item shall reflect the JPEG 2000 profile
    /// and operating level used to encode the image essence."
    #[test]
    fn jpeg2000_node_label_names_no_profile_or_level_in_2016() {
        let xml = edit(HT_LEAF, "04010202.03010100");
        assert_eq!(
            reported(App2EEdition::V2016, &xml, &st2067_21::PictureEssenceCoding).len(),
            1
        );
        // A profile label (BCP Single Tile Level 1) reflects a profile and level.
        let xml = edit(HT_LEAF, "04010202.03010111");
        assert_eq!(
            reported(App2EEdition::V2016, &xml, &st2067_21::PictureEssenceCoding),
            Vec::<String>::new()
        );
    }

    // ── H40: HT-J2K constraints (2023 Table I.1, 2026 Table H.1) ─────────

    fn ht_findings(edition: App2EEdition, xml: &str) -> Vec<String> {
        reported(edition, xml, &st2067_21::HtCodestreamConstraints)
    }

    #[test]
    fn ht_constraints_violations_are_reported() {
        let cases: Vec<(&str, String)> = vec![
            (
                "Csiz 5",
                edit("<r1:Csiz>3</r1:Csiz>", "<r1:Csiz>5</r1:Csiz>"),
            ),
            (
                "extra Pcap bit",
                edit("<r2:Pcap>131072</r2:Pcap>", "<r2:Pcap>131073</r2:Pcap>"),
            ),
            (
                "Ccap15 bit 13 (MULTIHT)",
                edit("<r2:UInt16>38</r2:UInt16>", "<r2:UInt16>8230</r2:UInt16>"),
            ),
            (
                "HTREV with the 9-7 transform",
                edit("<r2:UInt16>38</r2:UInt16>", "<r2:UInt16>6</r2:UInt16>"),
            ),
            (
                "XOsiz 1",
                edit("<r1:XOsiz>0</r1:XOsiz>", "<r1:XOsiz>1</r1:XOsiz>"),
            ),
            (
                "tile smaller than the image",
                edit("<r1:XTsiz>1920</r1:XTsiz>", "<r1:XTsiz>960</r1:XTsiz>"),
            ),
            (
                "Ssiz 16",
                HT_CPL.replace("<r2:Ssiz>11</r2:Ssiz>", "<r2:Ssiz>16</r2:Ssiz>"),
            ),
            (
                "components with different Ssiz",
                edit("<r2:Ssiz>11</r2:Ssiz>", "<r2:Ssiz>9</r2:Ssiz>"),
            ),
            (
                "YRsiz 2",
                edit("<r2:YRSiz>1</r2:YRSiz>", "<r2:YRSiz>2</r2:YRSiz>"),
            ),
            ("2 layers", edit_cod(|b| b[3] = 2)),
            ("NL 6 for 1920x1080", edit_cod(|b| b[5] = 6)),
            ("code-block width exponent 8", edit_cod(|b| b[6] = 6)),
            ("code-block height exponent 7", edit_cod(|b| b[7] = 5)),
            ("code-block style 0", edit_cod(|b| b[8] = 0)),
            ("precinct 88 for the NLLL band", edit_cod(|b| b[10] = 0x88)),
        ];
        for (name, xml) in cases {
            for e in [App2EEdition::V2023, App2EEdition::V2026] {
                assert!(
                    !ht_findings(e, &xml).is_empty(),
                    "{e:?}: {name} must break the HT-J2K constraints"
                );
            }
        }
    }

    /// 2026 Table H.1 allows only RPCL; 2023 Table I.1 lists all five
    /// progression orders. The fixture is CPRL.
    #[test]
    fn progression_order_is_rpcl_in_2026_only() {
        assert_eq!(
            ht_findings(App2EEdition::V2023, HT_CPL),
            Vec::<String>::new()
        );
        assert_eq!(ht_findings(App2EEdition::V2026, HT_CPL).len(), 1);
        let rpcl = edit_cod(|b| b[1] = 2);
        assert_eq!(
            ht_findings(App2EEdition::V2026, &rpcl),
            Vec::<String>::new()
        );
    }

    /// The fixture with its PictureComponentSizing replaced by one entry
    /// per XRsiz value (Ssiz 11, YRsiz 1).
    fn with_xrsiz(xr: &[u32]) -> String {
        let start = HT_CPL.find("<r1:PictureComponentSizing>").unwrap();
        let end = HT_CPL.find("</r1:PictureComponentSizing>").unwrap()
            + "</r1:PictureComponentSizing>".len();
        let entries: String = xr
            .iter()
            .map(|x| {
                format!(
                    "<r2:J2KComponentSizing><r2:Ssiz>11</r2:Ssiz><r2:XRSiz>{x}</r2:XRSiz>\
                     <r2:YRSiz>1</r2:YRSiz></r2:J2KComponentSizing>"
                )
            })
            .collect();
        let mut xml = HT_CPL.to_string();
        xml.replace_range(
            start..end,
            &format!("<r1:PictureComponentSizing>{entries}</r1:PictureComponentSizing>"),
        );
        xml
    }

    /// Sub-sampling row "XRsiz = 2 for i = {2,3}": i counts from one, so
    /// i = 2, 3 are C'B and C'R (components 1 and 2 of the component
    /// ordering table, numbered from zero). The from-zero reading (C'R and
    /// a fourth component) is not accepted.
    #[test]
    fn ht_sub_sampling_counts_components_from_one() {
        for xr in [&[1, 1, 1][..], &[1, 2, 2], &[1, 2, 2, 1], &[1, 1, 1, 1]] {
            assert_eq!(
                ht_findings(App2EEdition::V2023, &with_xrsiz(xr)),
                Vec::<String>::new(),
                "XRsiz {xr:?}"
            );
        }
        for xr in [
            &[2, 1, 1][..],
            &[1, 2, 1],
            &[1, 1, 2],
            &[1, 1, 2, 2],
            &[1, 2, 2, 2],
            &[2, 2, 2],
            &[1, 3, 3],
        ] {
            assert_eq!(
                ht_findings(App2EEdition::V2023, &with_xrsiz(xr)).len(),
                1,
                "XRsiz {xr:?}"
            );
        }
    }

    /// Items the sub-descriptor does not carry are not checked: no COD, no
    /// CAP and no component sizing give no HtCodestreamConstraints finding.
    #[test]
    fn ht_constraints_skip_absent_items() {
        let mut xml = HT_CPL.to_string();
        for (open, close) in [
            ("<r1:CodingStyleDefault>", "</r1:CodingStyleDefault>"),
            (
                "<r1:J2KExtendedCapabilities>",
                "</r1:J2KExtendedCapabilities>",
            ),
            (
                "<r1:PictureComponentSizing>",
                "</r1:PictureComponentSizing>",
            ),
        ] {
            let start = xml
                .find(open)
                .unwrap_or_else(|| panic!("fixture lacks {open}"));
            let end = xml.find(close).unwrap() + close.len();
            xml.replace_range(start..end, "");
        }
        for e in [App2EEdition::V2023, App2EEdition::V2026] {
            assert_eq!(ht_findings(e, &xml), Vec::<String>::new(), "{e:?}");
        }
    }

    /// Sub-sampling row: XRsiz 2 for C'B and C'R (i = 2, 3 counted from
    /// one) and 1 otherwise, or XRsiz 1 everywhere; the first component is never sub-sampled.
    #[test]
    fn ht_sub_sampling() {
        const ONE: &str = "<r2:XRSiz>1</r2:XRSiz>";
        const TWO: &str = "<r2:XRSiz>2</r2:XRSiz>";
        let first = HT_CPL.find(ONE).unwrap() + ONE.len();
        let (head, rest) = HT_CPL.split_at(first);
        let xml = format!("{head}{}", rest.replace(ONE, TWO));
        assert_eq!(ht_findings(App2EEdition::V2023, &xml), Vec::<String>::new());
        // Sub-sampling the first component instead is not allowed.
        let xml = edit(ONE, TWO);
        assert_eq!(ht_findings(App2EEdition::V2023, &xml).len(), 1);
    }

    /// T.814 A.2/A.3.1: an HT-J2K codestream has Rsiz bit 14 set and a CAP
    /// marker; the PictureCompression HT label alone triggers the checks.
    #[test]
    fn ht_label_requires_rsiz_bit_14_and_extended_capabilities() {
        let xml = edit("<r1:Rsiz>16384</r1:Rsiz>", "<r1:Rsiz>0</r1:Rsiz>");
        assert_eq!(ht_findings(App2EEdition::V2023, &xml).len(), 1);
        let start = HT_CPL.find("<r1:J2KExtendedCapabilities>").unwrap();
        let end = HT_CPL.find("</r1:J2KExtendedCapabilities>").unwrap()
            + "</r1:J2KExtendedCapabilities>".len();
        let mut xml = HT_CPL.to_string();
        xml.replace_range(start..end, "");
        for e in [App2EEdition::V2023, App2EEdition::V2026] {
            assert_eq!(
                reported(e, &xml, &st2067_21::J2KExtendedCapabilities).len(),
                1,
                "{e:?}"
            );
        }
    }

    // ── H42: DisplayF2Offset (2020 Table 8 always; 2023/2026 interlaced) ──

    #[test]
    fn display_f2_offset_is_required_by_2020_for_progressive_too() {
        // The fixture is progressive and has no DisplayF2Offset.
        assert_eq!(
            reported(App2EEdition::V2020, HT_CPL, &st2067_21::DisplayF2Offset).len(),
            1
        );
        let xml = edit(
            "<r1:FrameLayout>FullFrame</r1:FrameLayout>",
            "<r1:FrameLayout>FullFrame</r1:FrameLayout>\n        <r1:DisplayF2Offset>0</r1:DisplayF2Offset>",
        );
        assert_eq!(
            reported(App2EEdition::V2020, &xml, &st2067_21::DisplayF2Offset),
            Vec::<String>::new()
        );
        // 2023/2026: "should not be present" for progressive, no SHALL.
        for e in [App2EEdition::V2023, App2EEdition::V2026] {
            assert_eq!(
                reported(e, HT_CPL, &st2067_21::DisplayF2Offset),
                Vec::<String>::new()
            );
        }
    }

    // ── Stored size, DisplayF2Offset on progressive images, stereoscopy ──

    #[test]
    fn stored_size_is_the_jpeg_2000_image_size() {
        for e in [
            App2EEdition::V2020,
            App2EEdition::V2023,
            App2EEdition::V2026,
        ] {
            assert!(
                reported(e, HT_CPL, &st2067_21::StoredSize).is_empty(),
                "{e:?}"
            );
        }
        let xml = edit("<r1:Ysiz>1080</r1:Ysiz>", "<r1:Ysiz>1088</r1:Ysiz>");
        assert_eq!(
            reported(App2EEdition::V2026, &xml, &st2067_21::StoredSize).len(),
            1
        );
        // The image offset is taken off: 1088 - 8 = 1080.
        let xml = edit("<r1:YOsiz>0</r1:YOsiz>", "<r1:YOsiz>8</r1:YOsiz>");
        let xml = xml.replacen("<r1:Ysiz>1080</r1:Ysiz>", "<r1:Ysiz>1088</r1:Ysiz>", 1);
        assert!(reported(App2EEdition::V2026, &xml, &st2067_21::StoredSize).is_empty());
        // Not in 2014 and 2016: ST 2067-20 reports it there.
        let xml = edit("<r1:Xsiz>1920</r1:Xsiz>", "<r1:Xsiz>1280</r1:Xsiz>");
        let found = issues(App2EEdition::V2016, &xml);
        assert!(found
            .iter()
            .any(|i| i.code == "ST2067-20:2016:6.1.2.1.2/StoredSize"));
        assert!(!found
            .iter()
            .any(|i| i.code.starts_with("ST2067-21") && i.code.ends_with("/StoredSize")));
    }

    #[test]
    fn display_f2_offset_should_not_be_on_progressive_images() {
        let xml = edit(
            "<r1:FrameLayout>FullFrame</r1:FrameLayout>",
            "<r1:FrameLayout>FullFrame</r1:FrameLayout>\n        <r1:DisplayF2Offset>0</r1:DisplayF2Offset>",
        );
        for e in [App2EEdition::V2023, App2EEdition::V2026] {
            assert!(reported(e, HT_CPL, &st2067_21::DisplayF2OffsetProgressive).is_empty());
            let found: Vec<_> = issues(e, &xml)
                .into_iter()
                .filter(|i| i.code.ends_with("/DisplayF2OffsetProgressive"))
                .collect();
            assert_eq!(found.len(), 1, "{e:?}");
            assert_eq!(found[0].severity, crate::diagnostics::Severity::Warning);
        }
        assert!(issues(App2EEdition::V2020, &xml)
            .iter()
            .all(|i| !i.code.ends_with("/DisplayF2OffsetProgressive")));
    }

    #[test]
    fn interlaced_stereoscopic_images_fit_no_column() {
        let frame = |stereoscopic| ImageFrame {
            width: Some(1920),
            height: Some(1080),
            colorimetry: Some(ColorSystem::Color3),
            bit_depth: Some(10),
            structure: Some(FrameStructure::Interlaced),
            frame_rate: Some((30000, 1001)),
            sampling: Some(Sampling::S422),
            components: ColorComponents::YCbCr,
            quantization: None,
            stereoscopic,
        };
        for e in [
            App2EEdition::V2020,
            App2EEdition::V2023,
            App2EEdition::V2026,
        ] {
            let (_, columns) = e.image_characteristics().unwrap();
            assert!(columns
                .iter()
                .any(|c| c.mismatches(&frame(false)).is_empty()));
            assert!(columns
                .iter()
                .all(|c| !c.mismatches(&frame(true)).is_empty()));
            let progressive = ImageFrame {
                structure: Some(FrameStructure::Progressive),
                frame_rate: Some((24, 1)),
                ..frame(true)
            };
            assert!(
                columns
                    .iter()
                    .any(|c| c.mismatches(&progressive).is_empty()),
                "{e:?}"
            );
        }
        assert!(TABLE_2_ST2067_20
            .iter()
            .all(|c| !c.mismatches(&frame(true)).is_empty()));
    }

    /// 2014 and 2016 do not replace ST 2067-20 §5.1.2: a frame that fits
    /// neither ST 2067-20 Table 2 nor the edition's own table is reported
    /// under ST 2067-20 §5.1.2; one that fits the edition's table is not.
    #[test]
    fn st2067_20_image_characteristics_apply_to_2014_and_2016() {
        let codes = |e: App2EEdition, xml: &str| -> Vec<String> {
            issues(e, xml)
                .into_iter()
                .map(|i| i.code)
                .filter(|c| c.ends_with("/ImageCharacteristics"))
                .collect()
        };
        // 1920x1080 R'G'B' COLOR.3 at 12 bit: in neither table.
        assert!(codes(App2EEdition::V2014, HT_CPL)
            .iter()
            .any(|c| c == "ST2067-20:2013:5.1.2/ImageCharacteristics"));
        assert!(codes(App2EEdition::V2016, HT_CPL)
            .iter()
            .any(|c| c == "ST2067-20:2016:5.1.2/ImageCharacteristics"));
        // At 10 bit it fits ST 2067-20 Table 2.
        let ten = edit(
            "<r1:ComponentMaxRef>4095</r1:ComponentMaxRef>",
            "<r1:ComponentMaxRef>1023</r1:ComponentMaxRef>",
        );
        assert!(codes(App2EEdition::V2014, &ten).is_empty());
        assert!(codes(App2EEdition::V2016, &ten).is_empty());
        // 3840x2160 R'G'B' COLOR.3 at 10 bit: only the 2016 table has it.
        let uhd = ten
            .replacen(
                "<r1:StoredWidth>1920</r1:StoredWidth>",
                "<r1:StoredWidth>3840</r1:StoredWidth>",
                1,
            )
            .replacen(
                "<r1:StoredHeight>1080</r1:StoredHeight>",
                "<r1:StoredHeight>2160</r1:StoredHeight>",
                1,
            );
        assert!(codes(App2EEdition::V2016, &uhd).is_empty());
        assert_eq!(
            codes(App2EEdition::V2014, &uhd),
            ["ST2067-20:2013:5.1.2/ImageCharacteristics"]
        );
    }

    /// An interlaced stereoscopic image has its own rule.
    #[test]
    fn interlaced_stereoscopic_images_are_reported() {
        let xml = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-data/Application2Extended/CPL_BLACKL_202_1080p_REC709_178_ENG_fe8cf2f4-1bcd-4145-8f72-6775af4038c4_Interlace.xml"
        ));
        let mono = "<SourceEncoding>urn:uuid:3d3a369d-bce0-4347-8c45-ac527451a0f2</SourceEncoding>\n              \
                    <TrackFileId>urn:uuid:ea05e7ab-5ee2-4ac7-ab41-6c3a2cf78a0b</TrackFileId>";
        let eye = "<SourceEncoding>urn:uuid:3d3a369d-bce0-4347-8c45-ac527451a0f2</SourceEncoding>\
                   <TrackFileId>urn:uuid:ea05e7ab-5ee2-4ac7-ab41-6c3a2cf78a0b</TrackFileId>";
        assert!(xml.contains(mono), "fixture layout changed");
        // StoredHeight is one field.
        let xml = &xml.replacen(
            "<m:StoredHeight>1080</m:StoredHeight>",
            "<m:StoredHeight>540</m:StoredHeight>",
            1,
        );
        let stereo = xml.replacen(
            mono,
            &format!("<LeftEye>{eye}</LeftEye><RightEye>{eye}</RightEye>"),
            1,
        );
        let mono_codes: Vec<String> = issues(App2EEdition::V2023, xml)
            .into_iter()
            .map(|i| i.code)
            .collect();
        assert!(
            !mono_codes
                .iter()
                .any(|c| c.ends_with("/FrameLayoutInterlaced")),
            "{mono_codes:?}"
        );
        assert!(!mono_codes
            .iter()
            .any(|c| c.ends_with("/StereoscopicInterlaced")));
        for (e, code) in [
            (
                App2EEdition::V2020,
                "ST2067-21:2020:5.2/StereoscopicInterlaced",
            ),
            (
                App2EEdition::V2023,
                "ST2067-21:2023:5.2/StereoscopicInterlaced",
            ),
            (
                App2EEdition::V2026,
                "ST2067-21:2026:6.2.1/StereoscopicInterlaced",
            ),
        ] {
            let found: Vec<String> = issues(e, &stereo).into_iter().map(|i| i.code).collect();
            assert!(found.iter().any(|c| c == code), "{e:?}: {found:?}");
            assert!(!found.iter().any(|c| c.ends_with("/FrameLayoutInterlaced")));
        }
    }

    /// A stereoscopic Resource marks the descriptors its eyes use.
    #[test]
    fn stereoscopic_resources_are_found() {
        let start = HT_CPL.find("<SourceEncoding>urn:uuid:8f05bbd7").unwrap();
        let end = HT_CPL[start..].find("</TrackFileId>").unwrap() + start + "</TrackFileId>".len();
        let eyes = "<LeftEye><SourceEncoding>urn:uuid:8f05bbd7-6528-493d-a521-061a866bb35f</SourceEncoding>\
                    <TrackFileId>urn:uuid:6ed567b7-c030-46d6-9c1c-0f09bab4b962</TrackFileId></LeftEye>\
                    <RightEye><SourceEncoding>urn:uuid:8f05bbd7-6528-493d-a521-061a866bb35f</SourceEncoding>\
                    <TrackFileId>urn:uuid:6ed567b7-c030-46d6-9c1c-0f09bab4b962</TrackFileId></RightEye>";
        let mut stereo = HT_CPL.to_string();
        stereo.replace_range(start..end, eyes);
        let cpl = parse_cpl(&stereo).expect("parses");
        let found = descriptor_extras::stereoscopic_descriptors(&cpl);
        assert_eq!(found.len(), 1);
        assert!(found.contains("8f05bbd7-6528-493d-a521-061a866bb35f"));
        assert!(
            descriptor_extras::stereoscopic_descriptors(&parse_cpl(HT_CPL).unwrap()).is_empty()
        );
    }

    /// The CPL's copy of the main image descriptor is a CDCI or an RGBA
    /// descriptor (2020 and 2023 §6.1.1, 2026 §7.1.2).
    #[test]
    fn main_image_descriptor_is_cdci_or_rgba() {
        let generic = HT_CPL
            .replace("<r0:RGBADescriptor>", "<r0:PictureDescriptor>")
            .replace("</r0:RGBADescriptor>", "</r0:PictureDescriptor>");
        for (e, code) in [
            (
                App2EEdition::V2020,
                "ST2067-21:2020:6.1.1/DescriptorNotCdciOrRgba",
            ),
            (
                App2EEdition::V2023,
                "ST2067-21:2023:6.1.1/DescriptorNotCdciOrRgba",
            ),
            (
                App2EEdition::V2026,
                "ST2067-21:2026:7.1.2/DescriptorNotCdciOrRgba",
            ),
        ] {
            let found: Vec<ValidationIssue> = issues(e, &generic)
                .into_iter()
                .filter(|i| i.code == code)
                .collect();
            assert_eq!(found.len(), 1, "{e:?}");
            assert!(found[0]
                .detail
                .as_deref()
                .unwrap_or_default()
                .contains("is a PictureDescriptor"));
            assert!(!issues(e, HT_CPL).iter().any(|i| i.code == code));
        }
        // 2014 and 2016 report it as the ST 2067-20 rule they apply
        // (§6.1.2), not as their own.
        for (e, code) in [
            (
                App2EEdition::V2014,
                "ST2067-20:2013:6.1.2/DescriptorNotCdciOrRgba",
            ),
            (
                App2EEdition::V2016,
                "ST2067-20:2016:6.1.2/DescriptorNotCdciOrRgba",
            ),
        ] {
            let codes: Vec<String> = issues(e, &generic)
                .into_iter()
                .map(|i| i.code)
                .filter(|c| c.ends_with("/DescriptorNotCdciOrRgba"))
                .collect();
            assert_eq!(codes, [code], "{e:?}");
        }
        // A MultipleDescriptor around one RGBA descriptor is read as that
        // one, as in the Track File.
        let multiple = HT_CPL
            .replace(
                "<r0:RGBADescriptor>",
                "<r0:MultipleDescriptor><r1:FileDescriptors><r0:RGBADescriptor>",
            )
            .replace(
                "</r0:RGBADescriptor>",
                "</r0:RGBADescriptor></r1:FileDescriptors></r0:MultipleDescriptor>",
            );
        assert!(!issues(App2EEdition::V2020, &multiple)
            .iter()
            .any(|i| i.code.ends_with("/DescriptorNotCdciOrRgba")));
        let classes = descriptor_extras::descriptor_classes(&multiple).unwrap();
        assert_eq!(
            classes
                .get("8f05bbd7-6528-493d-a521-061a866bb35f")
                .map(String::as_str),
            Some("RGBADescriptor")
        );
    }

    // ── L5: Required* presence rules cite where 2067-21 requires them ────

    /// Presence of these items comes from the ST 377-1 descriptor the
    /// Image Track File shall reference (2020/2023 §6.1.1, 2026 §7.1.2);
    /// the Table 8 rows (§6.2.1.x) only constrain values.
    #[test]
    fn required_item_rules_cite_the_descriptor_clause() {
        for rule in [
            &st2067_21::RequiredSampleRate,
            &st2067_21::RequiredStoredWidth,
            &st2067_21::RequiredStoredHeight,
            &st2067_21::RequiredFrameLayout,
        ] {
            assert_eq!(
                rule.code(App2EEdition::V2020).unwrap(),
                format!("ST2067-21:2020:6.1.1/{}", rule.name)
            );
            assert_eq!(
                rule.code(App2EEdition::V2023).unwrap(),
                format!("ST2067-21:2023:6.1.1/{}", rule.name)
            );
            assert_eq!(
                rule.code(App2EEdition::V2026).unwrap(),
                format!("ST2067-21:2026:7.1.2/{}", rule.name)
            );
        }
    }
}
