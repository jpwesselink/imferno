//! Rule table: SMPTE ST 2067-20 (Application #2).
//!
//! The 2013 and 2016 editions number their clauses alike and differ, for
//! these rules, only in the ApplicationIdentification value (§7.1 Table 14)
//! and in naming the J2CLayout item in §6.1.2.4.2 (2013 says "PixelLayout").
//!
//! The rules apply to Application #2 CPLs and, through ST 2067-21:2014 and
//! :2016 §4.1 ("The normative provisions of SMPTE ST 2067-20 shall apply in
//! addition to those specified herein unless specified otherwise"), to App
//! #2E 2014 CPLs (ST 2067-20:2013) and App #2E 2016 CPLs (ST 2067-20:2016).
//! Rules whose name matches an ST 2067-21 rule are checked by the same App
//! #2E check code (see [`shared`]).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{absent, checked, AnyRule, Rule};
use crate::diagnostics::{Category, Severity};

pub use crate::validation::App2Edition;

type E = App2Edition;

/// Both editions, same clause, "shall".
macro_rules! both {
    ($clause:literal) => {
        &[
            checked(E::V2013, $clause, Shall),
            checked(E::V2016, $clause, Shall),
        ]
    };
}

/// ApplicationIdentification is absent.
pub static ApplicationIdentification: Rule<E> = Rule {
    name: "ApplicationIdentification",
    category: Category::Metadata,
    description: "ApplicationIdentification is required for Application #2 compositions.",
    example: Some("<CompositionPlaylist>…</CompositionPlaylist>  <!-- ExtensionProperties has no <ApplicationIdentification> -->"),
    editions: both!("7.1"),
};

/// ApplicationIdentification does not include the edition's value.
pub static AppIdMismatch: Rule<E> = Rule {
    name: "AppIdMismatch",
    category: Category::Metadata,
    description: "ApplicationIdentification does not include the Application #2 value of the edition.",
    example: Some("<ApplicationIdentification>http://example.org/not-app2</ApplicationIdentification>"),
    editions: &[
        checked(E::V2013, "7.1", Shall).severity(Severity::Warning).reason("Reported when an edition is validated that the CPL does not declare; the CPL is then simply not an Application #2 CPL of that edition.").interpret("ApplicationIdentification is a list; the edition value only has to be among its items.", None),
        checked(E::V2016, "7.1", Shall).severity(Severity::Warning).reason("Reported when an edition is validated that the CPL does not declare; the CPL is then simply not an Application #2 CPL of that edition.").interpret("ApplicationIdentification is a list; the edition value only has to be among its items.", None),
    ],
};

/// An image frame fits no column of Table 2.
pub static ImageCharacteristics: Rule<E> = Rule {
    name: "ImageCharacteristics",
    category: Category::Video,
    description: "The image frame fits no combination of characteristics of Table 2 (frame size, bit depth, structure, frame rate, sampling, quantization, colour components, colorimetry).",
    example: Some("<StoredWidth>3840</StoredWidth>  <!-- Table 2 allows 1..1920 -->"),
    editions: &[
        checked(E::V2013, "5.1.2", Shall).interpret("Also applies to App #2E 2014 CPLs (ST 2067-21 §4.1), which do not replace this clause; for them a frame that fits ST 2067-21:2014 §5.1 Table 2 (what implementations shall support) is not reported either, since read literally this clause would forbid the very images that table lists. Stereoscopic means used by the LeftEye or RightEye of a stereoscopic Resource. For interlaced (SeparateFields) content SampleRate may be the frame rate or the field rate.", None),
        checked(E::V2016, "5.1.2", Shall).interpret("Also applies to App #2E 2016 CPLs (ST 2067-21 §4.1), which do not replace this clause; for them a frame that fits ST 2067-21:2016 §5.1 Table 3 (what implementations shall support) is not reported either, since read literally this clause would forbid the very images that table lists. Stereoscopic means used by the LeftEye or RightEye of a stereoscopic Resource. For interlaced (SeparateFields) content SampleRate may be the frame rate or the field rate.", None),
    ],
};

/// Transfer Characteristic is not the BT.709 value COLOR.1/2/3 use.
pub static TransferCharacteristic: Rule<E> = Rule {
    name: "TransferCharacteristic",
    category: Category::Video,
    description: "Transfer Characteristic is not ITU-R BT.709 (06.0E.2B.34.04.01.01.01.04.01.01.01.01.02.00.00), the value of COLOR.1, COLOR.2 and COLOR.3.",
    example: Some("<TransferCharacteristic>urn:smpte:ul:060e2b34.0401010d.04010101.010a0000</TransferCharacteristic>  <!-- PQ -->"),
    editions: &[
        checked(E::V2013, "6.1.2.1.5", Shall).interpret("Checked for Application #2 CPLs only, whose colorimetry Table 2 limits to COLOR.1, COLOR.2 and COLOR.3; App #2E defines further systems.", None),
        checked(E::V2016, "6.1.2.1.5", Shall).interpret("Checked for Application #2 CPLs only, whose colorimetry Table 2 limits to COLOR.1, COLOR.2 and COLOR.3; App #2E defines further systems.", None),
    ],
};

/// Coding Equations do not match the colorimetry system.
pub static CodingEquations: Rule<E> = Rule {
    name: "CodingEquations",
    category: Category::Video,
    description: "Coding Equations are not ITU BT-601 (COLOR.1, COLOR.2) or ITU BT-709 (COLOR.3) as the Color Primaries require.",
    example: Some("<ColorPrimaries>…03030000</ColorPrimaries><CodingEquations>…02010000</CodingEquations>  <!-- BT.709 primaries with BT.601 equations -->"),
    editions: &[
        checked(E::V2013, "6.1.2.1.6", Shall).interpret("Checked for Application #2 CPLs only (COLOR.1/2/3). The system is the one the Color Primaries name (170M: COLOR.2, BT.470 PAL: COLOR.1, BT.709: COLOR.3).", None),
        checked(E::V2016, "6.1.2.1.6", Shall).interpret("Checked for Application #2 CPLs only (COLOR.1/2/3). The system is the one the Color Primaries name (170M: COLOR.2, BT.470 PAL: COLOR.1, BT.709: COLOR.3).", None),
    ],
};

/// Color Primaries are none of the COLOR.1/2/3 values.
pub static ColorPrimaries: Rule<E> = Rule {
    name: "ColorPrimaries",
    category: Category::Video,
    description: "Color Primaries are not SMPTE 170M (COLOR.2), ITU-R BT.470 PAL (COLOR.1) or ITU-R BT.709 (COLOR.3).",
    example: Some("<ColorPrimaries>urn:smpte:ul:060e2b34.0401010d.04010101.03040000</ColorPrimaries>  <!-- BT.2020 -->"),
    editions: &[
        checked(E::V2013, "6.1.2.1.7", Shall).interpret("Checked for Application #2 CPLs only, whose colorimetry Table 2 limits to COLOR.1, COLOR.2 and COLOR.3.", None),
        checked(E::V2016, "6.1.2.1.7", Shall).interpret("Checked for Application #2 CPLs only, whose colorimetry Table 2 limits to COLOR.1, COLOR.2 and COLOR.3.", None),
    ],
};

/// Picture essence is not JPEG 2000.
pub static J2KRequired: Rule<E> = Rule {
    name: "J2KRequired",
    category: Category::Encoding,
    description: "Picture Essence Coding is not JPEG 2000; Image Track Files shall conform to SMPTE ST 422 (JPEG 2000 in MXF). A label of the JPEG 2000 picture coding node (04010202.0301xxxx) is JPEG 2000 and not reported here, whatever profile it names, except the HT-J2K label (04010202.03010801): HT-J2K is ISO/IEC 15444-15, which neither edition cites, so it is reported. The rest of the node is not reported because the profile table (clause 5.1.4.1; ST 2067-21:2016 clause 5.3) is not checked: its profiles are those of ISO/IEC 15444-1:2004/Amd 3 (for ST 2067-21:2016, Amd 7), which imferno does not have.",
    example: Some("<PictureCompression>urn:smpte:ul:060e2b34.0401010a.04010202.01020500</PictureCompression>  <!-- not a JPEG 2000 UL -->"),
    editions: both!("6.1.2"),
};

/// Picture Essence Coding names no JPEG 2000 profile and level.
pub static PictureEssenceCoding: Rule<E> = Rule {
    name: "PictureEssenceCoding",
    category: Category::Encoding,
    description: "Picture Essence Coding is the JPEG 2000 node label, which reflects no profile and level.",
    example: Some("<PictureCompression>urn:smpte:ul:060e2b34.04010107.04010202.03010100</PictureCompression>  <!-- JPEG 2000 node label -->"),
    editions: &[
        checked(E::V2013, "6.1.2.1.8", Shall),
        checked(E::V2016, "6.1.2.1.8", Shall).interpret("Not reported for App #2E 2016 CPLs: ST 2067-21:2016 §6.1.4 has the same rule and reports it.", None),
    ],
};

/// Frame Layout is neither FULL_FRAME nor SEPARATE_FIELDS.
pub static FrameLayout: Rule<E> = Rule {
    name: "FrameLayout",
    category: Category::Video,
    description:
        "Frame Layout is not 00h (FULL_FRAME, progressive) or 01h (SEPARATE_FIELDS, interlaced).",
    example: Some("<FrameLayout>MixedFields</FrameLayout>"),
    editions: both!("6.1.2.1.4"),
};

macro_rules! table_7 {
    ($(#[$m:meta])* $name:ident, $desc:literal, $example:literal) => {
        $(#[$m])*
        pub static $name: Rule<E> = Rule {
            name: stringify!($name),
            category: Category::Video,
            description: $desc,
            example: Some($example),
            editions: both!("6.1.2.1.1"),
        };
    };
}

table_7!(
    /// Table 7: StoredF2Offset shall not be present.
    StoredF2Offset,
    "StoredF2Offset is present; Table 7 says it shall not be.",
    "<StoredF2Offset>0</StoredF2Offset>"
);
table_7!(
    /// Table 7: SampledWidth absent or equal to StoredWidth.
    SampledWidth,
    "SampledWidth is present and differs from StoredWidth.",
    "<StoredWidth>1920</StoredWidth><SampledWidth>1888</SampledWidth>"
);
table_7!(
    /// Table 7: SampledHeight absent or equal to StoredHeight.
    SampledHeight,
    "SampledHeight is present and differs from StoredHeight.",
    "<StoredHeight>1080</StoredHeight><SampledHeight>1050</SampledHeight>"
);
table_7!(
    /// Table 7: SampledXOffset absent or 0.
    SampledXOffset,
    "SampledXOffset is present and not 0.",
    "<SampledXOffset>16</SampledXOffset>"
);
table_7!(
    /// Table 7: SampledYOffset absent or 0.
    SampledYOffset,
    "SampledYOffset is present and not 0.",
    "<SampledYOffset>16</SampledYOffset>"
);
table_7!(
    /// Table 7: DisplayF2Offset shall be present.
    DisplayF2Offset,
    "DisplayF2Offset is absent; Table 7 says it shall be present.",
    "<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <DisplayF2Offset> -->"
);
table_7!(
    /// Table 7: Alpha Transparency shall not be present.
    AlphaTransparency,
    "AlphaTransparency is present; Table 7 says it shall not be.",
    "<AlphaTransparency>false</AlphaTransparency>"
);
table_7!(
    /// Table 7: Image Alignment Offset shall not be present.
    ImageAlignmentOffset,
    "ImageAlignmentOffset is present; Table 7 says it shall not be.",
    "<ImageAlignmentOffset>0</ImageAlignmentOffset>"
);
table_7!(
    /// Table 7: Image Start Offset shall not be present.
    ImageStartOffset,
    "ImageStartOffset is present; Table 7 says it shall not be.",
    "<ImageStartOffset>0</ImageStartOffset>"
);
table_7!(
    /// Table 7: Image End Offset shall not be present.
    ImageEndOffset,
    "ImageEndOffset is present; Table 7 says it shall not be.",
    "<ImageEndOffset>0</ImageEndOffset>"
);
table_7!(
    /// Table 7: FieldDominance present for interlaced, absent for progressive.
    FieldDominance,
    "FieldDominance is absent for an interlaced image, or present for a progressive one.",
    "<FrameLayout>SeparateFields</FrameLayout>  <!-- and no <FieldDominance> -->"
);
table_7!(
    /// Table 7: Transfer Characteristic shall be present.
    TransferCharacteristicMissing,
    "TransferCharacteristic is absent; Table 7 says it shall be present.",
    "<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <TransferCharacteristic> -->"
);
table_7!(
    /// Table 7: Color Primaries shall be present.
    ColorPrimariesMissing,
    "ColorPrimaries is absent; Table 7 says it shall be present.",
    "<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <ColorPrimaries> -->"
);
table_7!(
    /// Table 7: Coding Equations shall be present for Y'C'BC'R.
    CodingEquationsMissing,
    "CodingEquations is absent from a Y'C'BC'R (CDCI) descriptor; Table 7 says it shall be present.",
    "<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <CodingEquations> -->"
);
table_7!(
    /// Table 7: Picture Essence Coding shall be present.
    RequiredPictureCompression,
    "PictureCompression (Picture Essence Coding) is absent; Table 7 says it shall be present.",
    "<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <PictureCompression> -->"
);

macro_rules! table_9 {
    ($(#[$m:meta])* $name:ident, $desc:literal, $example:literal) => {
        $(#[$m])*
        pub static $name: Rule<E> = Rule {
            name: stringify!($name),
            category: Category::Video,
            description: $desc,
            example: Some($example),
            editions: both!("6.1.2.2.1"),
        };
    };
}

table_9!(
    /// Table 9: Component Max Ref shall be present.
    ComponentMaxRef,
    "ComponentMaxRef is absent from an RGBA descriptor.",
    "<RGBADescriptor>…</RGBADescriptor>  <!-- no <ComponentMaxRef> -->"
);
table_9!(
    /// Table 9: Component Min Ref shall be present.
    ComponentMinRef,
    "ComponentMinRef is absent from an RGBA descriptor.",
    "<RGBADescriptor>…</RGBADescriptor>  <!-- no <ComponentMinRef> -->"
);
table_9!(
    /// Table 9: Alpha Max Ref shall not be present.
    AlphaMaxRef,
    "AlphaMaxRef is present; Table 9 says it shall not be.",
    "<AlphaMaxRef>255</AlphaMaxRef>"
);
table_9!(
    /// Table 9: Alpha Min Ref shall not be present.
    AlphaMinRef,
    "AlphaMinRef is present; Table 9 says it shall not be.",
    "<AlphaMinRef>0</AlphaMinRef>"
);
table_9!(
    /// Table 9: ScanningDirection shall be present and 00h.
    ScanningDirection,
    "ScanningDirection is absent or not 00h (left to right, top to bottom).",
    "<ScanningDirection>ScanningDirection_RightToLeftTopToBottom</ScanningDirection>"
);
table_9!(
    /// Table 9: Palette shall not be present.
    Palette,
    "Palette is present; Table 9 says it shall not be.",
    "<Palette>…</Palette>"
);
table_9!(
    /// Table 9: PaletteLayout shall not be present.
    PaletteLayout,
    "PaletteLayout is present; Table 9 says it shall not be.",
    "<PaletteLayout>…</PaletteLayout>"
);

/// Table 10: Component Max Ref / Min Ref values.
pub static ComponentRefValues: Rule<E> = Rule {
    name: "ComponentRefValues",
    category: Category::Video,
    description: "ComponentMinRef / ComponentMaxRef are not a pair of Table 10 (QE.1 16/235, 64/940; QE.2 0/255, 0/1023).",
    example: Some("<ComponentMinRef>64</ComponentMinRef><ComponentMaxRef>1023</ComponentMaxRef>"),
    editions: &[
        checked(E::V2013, "6.1.2.2.2", Shall),
        checked(E::V2016, "6.1.2.2.2", Shall).interpret("Not reported for App #2E 2016 CPLs: ST 2067-21:2016 §6.2 sets the values from its Table 6 together with this table and reports them.", None),
    ],
};

macro_rules! table_11 {
    ($(#[$m:meta])* $name:ident, $desc:literal, $example:literal) => {
        $(#[$m])*
        pub static $name: Rule<E> = Rule {
            name: stringify!($name),
            category: Category::Video,
            description: $desc,
            example: Some($example),
            editions: both!("6.1.2.3.1"),
        };
    };
}

table_11!(
    /// Table 11: Component Depth shall be present.
    ComponentDepth,
    "ComponentDepth is absent from a CDCI descriptor.",
    "<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <ComponentDepth> -->"
);
table_11!(
    /// Table 11: Vertical Subsampling shall be 01h.
    VerticalSubsampling,
    "VerticalSubsampling is not 1.",
    "<VerticalSubsampling>2</VerticalSubsampling>"
);
table_11!(
    /// Table 11: Color Siting shall be present and 00h.
    ColorSiting,
    "ColorSiting is absent or not 0 (co-sited).",
    "<ColorSiting>3</ColorSiting>"
);
table_11!(
    /// Table 11: ReversedByteOrder shall not be present.
    ReversedByteOrder,
    "ReversedByteOrder is present; Table 11 says it shall not be.",
    "<ReversedByteOrder>false</ReversedByteOrder>"
);
table_11!(
    /// Table 11: PaddingBits shall not be present.
    PaddingBits,
    "PaddingBits is present; Table 11 says it shall not be.",
    "<PaddingBits>0</PaddingBits>"
);
table_11!(
    /// Table 11: Alpha Sample Depth shall not be present.
    AlphaSampleDepth,
    "AlphaSampleDepth is present; Table 11 says it shall not be.",
    "<AlphaSampleDepth>0</AlphaSampleDepth>"
);
table_11!(
    /// Table 11: Black Ref Level, White Ref level and Color Range shall be present.
    RefLevelMissing,
    "BlackRefLevel, WhiteRefLevel or ColorRange is absent from a CDCI descriptor.",
    "<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <BlackRefLevel> -->"
);

/// §6.1.2.3.2: Horizontal Subsampling 01h (4:4:4) or 02h (4:2:2).
pub static HorizontalSubsampling: Rule<E> = Rule {
    name: "HorizontalSubsampling",
    category: Category::Video,
    description: "HorizontalSubsampling is absent or neither 1 (4:4:4) nor 2 (4:2:2).",
    example: Some("<HorizontalSubsampling>4</HorizontalSubsampling>"),
    editions: both!("6.1.2.3.2"),
};

macro_rules! table_12 {
    ($(#[$m:meta])* $name:ident, $desc:literal, $example:literal) => {
        $(#[$m])*
        pub static $name: Rule<E> = Rule {
            name: stringify!($name),
            category: Category::Video,
            description: $desc,
            example: Some($example),
            editions: &[
                checked(E::V2013, "6.1.2.3.3", Shall).interpret("Table 12 gives values for 8 and 10 bit; they are checked for COLOR.1, COLOR.2 and COLOR.3 (the systems of ST 2067-20). App #2E systems use the values of ST 2067-21.", None),
                checked(E::V2016, "6.1.2.3.3", Shall).interpret("Table 12 gives values for 8 and 10 bit; they are checked for COLOR.1, COLOR.2 and COLOR.3 (the systems of ST 2067-20). App #2E systems use the values of ST 2067-21.", None),
            ],
        };
    };
}

table_12!(
    /// Table 12: Black Ref Level.
    BlackRefLevel,
    "BlackRefLevel is not the Table 12 value for the pixel bit depth (16 at 8 bit, 64 at 10 bit).",
    "<ComponentDepth>10</ComponentDepth><BlackRefLevel>16</BlackRefLevel>"
);
table_12!(
    /// Table 12: White Ref level.
    WhiteRefLevel,
    "WhiteRefLevel is not the Table 12 value for the pixel bit depth (235 at 8 bit, 940 at 10 bit).",
    "<ComponentDepth>10</ComponentDepth><WhiteRefLevel>235</WhiteRefLevel>"
);
table_12!(
    /// Table 12: Color Range.
    ColorRange,
    "ColorRange is not the Table 12 value for the pixel bit depth (225 at 8 bit, 897 at 10 bit).",
    "<ComponentDepth>10</ComponentDepth><ColorRange>1019</ColorRange>"
);

/// Table 13 / §6.1.2.4.1: the JPEG 2000 Picture Sub Descriptor.
pub static Jpeg2000SubDescriptor: Rule<E> = Rule {
    name: "Jpeg2000SubDescriptor",
    category: Category::Encoding,
    description: "The image descriptor has no JPEG 2000 Picture Sub Descriptor.",
    example: Some("<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <JPEG2000SubDescriptor> -->"),
    editions: &[
        checked(E::V2013, "6.1.2.4.1", Shall).severity(Severity::Warning).reason("Checked on the CPL EssenceDescriptor, where the JPEG 2000 Picture Sub Descriptor is often not mapped; a missing copy is not proof the Track File lacks it."),
        checked(E::V2016, "6.1.2.4.1", Shall).severity(Severity::Warning).reason("Checked on the CPL EssenceDescriptor, where the JPEG 2000 Picture Sub Descriptor is often not mapped; a missing copy is not proof the Track File lacks it."),
    ],
};

/// Table 13: Coding Style shall be present.
pub static CodingStyle: Rule<E> = Rule {
    name: "CodingStyle",
    category: Category::Encoding,
    description: "The JPEG 2000 Picture Sub Descriptor has no Coding Style (CodingStyleDefault).",
    example: Some(
        "<JPEG2000SubDescriptor>…</JPEG2000SubDescriptor>  <!-- no <CodingStyleDefault> -->",
    ),
    editions: both!("6.1.2.4.1"),
};

/// Table 13: J2CLayout shall be present.
pub static J2CLayout: Rule<E> = Rule {
    name: "J2CLayout",
    category: Category::Encoding,
    description: "The JPEG 2000 Picture Sub Descriptor has no J2CLayout.",
    example: Some("<JPEG2000SubDescriptor>…</JPEG2000SubDescriptor>  <!-- no <J2CLayout> -->"),
    editions: both!("6.1.2.4.1"),
};

/// §6.1.2.4.2: the J2CLayout value.
pub static J2CLayoutValue: Rule<E> = Rule {
    name: "J2CLayoutValue",
    category: Category::Encoding,
    description: "J2CLayout is not { 'R', x, 'G', x, 'B', x, 0, ... } (R'G'B') or { 'Y', x, 'U', x, 'V', x, 0, ... } (Y'C'BC'R), where x is the pixel bit depth.",
    example: Some("<RGBAComponent><Code>CompRed</Code><ComponentSize>8</ComponentSize></RGBAComponent>  <!-- 10-bit image -->"),
    editions: &[
        // 2013 §6.1.2.4.2, headed "J2CLayout", reads "The value of the
        // PixelLayout item shall be equal to"; which item it constrains is
        // left open (2016 names J2CLayout).
        absent(E::V2013),
        checked(E::V2016, "6.1.2.4.2", Shall),
    ],
};

/// §7.2.1: homogeneous image essence.
pub static HomogeneousImageEssence: Rule<E> = Rule {
    name: "HomogeneousImageEssence",
    category: Category::Video,
    description: "Image essence characteristics or the JPEG 2000 profile differ between the image descriptors of one composition.",
    example: Some("Composition mixes 1920x1080 and 1280x720 image track files"),
    editions: &[
        checked(E::V2013, "7.2.1", Shall).interpret("Compared per image descriptor: frame size, colorimetry, pixel bit depth, frame structure, frame rate (an interlaced SampleRate may be the field rate), sampling, colour components, quantization and the JPEG 2000 profile of Picture Essence Coding; the operating level is not, as the CPL model keeps only the profile.", None),
        checked(E::V2016, "7.2.1", Shall).interpret("Compared per image descriptor: frame size, colorimetry, pixel bit depth, frame structure, frame rate (an interlaced SampleRate may be the field rate), sampling, colour components, quantization and the JPEG 2000 profile of Picture Essence Coding; the operating level is not, as the CPL model keeps only the profile.", None),
    ],
};

/// §7.4: segment duration.
pub static SegmentDurationMultiple: Rule<E> = Rule {
    name: "SegmentDurationMultiple",
    category: Category::Timing,
    description: "Segment duration must be an integer multiple of 5 edit units when the audio samples per Composition Edit Unit are not an integer.",
    example: Some("<EditRate>30000 1001</EditRate>  <!-- 48 kHz audio, 7148-frame segment -->"),
    editions: &[
        checked(E::V2013, "7.4", Shall).interpret("Segment duration per resource is (SourceDuration or IntrinsicDuration - EntryPoint) x RepeatCount.", None),
        checked(E::V2016, "7.4", Shall).interpret("Segment duration per resource is (SourceDuration or IntrinsicDuration - EntryPoint) x RepeatCount.", None),
    ],
};

/// How StoredSize is compared, in both editions.
const STORED_SIZE: &str = "Each frame (progressive) or field (interlaced) is one codestream (§5.1.4.1), so StoredWidth and StoredHeight are its image size, Xsiz - XOsiz by Ysiz - YOsiz. Compared twice: on the CPL's descriptor, with the SIZ values its JPEG 2000 sub-descriptor carries (not when the CPL's descriptor has none); and on the File Descriptor of each Image Track File the CPL's Main Image Virtual Track plays, with the SIZ marker segment of the codestream of each of its frames, reported once per Track File at the first frame that differs, with how many do (a frame imferno does not read is named in IMFERNO:Mxf/CodestreamNotChecked, an encrypted Track File whose frames are not plaintext in IMFERNO:Package/EncryptedEssenceNotChecked).";

/// StoredWidth / StoredHeight disagree with the JPEG 2000 image size.
pub static StoredSize: Rule<E> = Rule {
    name: "StoredSize",
    category: Category::Video,
    description: "StoredWidth or StoredHeight is not the image size of the JPEG 2000 codestream (Xsiz - XOsiz, Ysiz - YOsiz): the frame size for progressive images, the field size for interlaced ones (Table 8). Checked on the CPL's descriptor against its JPEG 2000 sub-descriptor, and on the Track File's descriptor against the codestream of each of its frames.",
    example: Some("<FrameLayout>SeparateFields</FrameLayout><StoredHeight>1080</StoredHeight>  <!-- each field codestream is 540 lines -->"),
    editions: &[
        checked(E::V2013, "6.1.2.1.2", Shall).interpret(STORED_SIZE, None),
        checked(E::V2016, "6.1.2.1.2", Shall).interpret(STORED_SIZE, None),
    ],
};

/// How the codestream rules read the essence: said in each of them.
macro_rules! every_frame {
    ($text:literal) => {
        concat!(
            $text,
            " Read from the codestream of every frame (every field of an interlaced picture) of each Image Track File the CPL's Main Image Virtual Track plays: its main header and tile-part headers, not its tile data. A rule broken in several frames is reported once per Track File, at the first of them, with how many frames break it (frames are numbered from 1). A frame imferno does not read (a main header or tile-part header over 1 MiB, more than 4096 tile-parts, an item that cannot be read or runs past its partition, a partition whose HeaderByteCount and IndexByteCount run past it, frames of more than 1024 different headers or whose different headers take more than 64 MiB to keep) is named in IMFERNO:Mxf/CodestreamNotChecked. So are the frames the browser does not read: of a Track File over 64 MiB it reads only the first frame, of a smaller one the frames up to a quarter of what it reads of one file. An encrypted Track File (ST 429-6) is read where its frames are plaintext: every triplet when the CipherAlgorithm is all zeros (no cipher), else each triplet whose Plaintext Offset equals its Source Length; another is named in IMFERNO:Package/EncryptedEssenceNotChecked."
        )
    };
}

/// §5.1.4.1: each frame or field is one codestream.
pub static FrameNotOneCodestream: Rule<E> = Rule {
    name: "FrameNotOneCodestream",
    category: Category::Encoding,
    description: "A picture element of an Image Track File is not one JPEG 2000 codestream: it does not start with SOC, its main header or tile-parts cannot be followed to an EOC marker, it has no tile-part, or bytes follow that EOC.",
    example: Some("picture element: SOC … EOC, then 3 more bytes"),
    editions: &[
        checked(E::V2013, "5.1.4.1", Shall).verified().interpret(every_frame!("Each frame (progressive) or field (interlaced) is one codestream, which the ST 422 wrapping of §6.1.2 (frame wrapping, or one field per element) puts in one picture element: the element value is read as one codestream from SOC to EOC, following the tile-parts by their Psot."), None),
        checked(E::V2016, "5.1.4.1", Shall).verified().interpret(every_frame!("Each frame (progressive) or field (interlaced) is one codestream, which the ST 422 wrapping of §6.1.2 (frame wrapping, or one field per element) puts in one picture element: the element value is read as one codestream from SOC to EOC, following the tile-parts by their Psot."), None),
    ],
};

/// §6.1.2: the JPEG 2000 sub-descriptor holds the codestream's values.
pub static CodestreamSubDescriptorMismatch: Rule<E> = Rule {
    name: "CodestreamSubDescriptorMismatch",
    category: Category::Encoding,
    description: "An item of the JPEG 2000 Picture Sub Descriptor in the Track File header (Rsiz, Xsiz to YTOsiz, Csiz, PictureComponentSizing, CodingStyleDefault, QuantizationDefault) differs from the value in the main header of the codestream.",
    example: Some("<Csiz>4</Csiz>  <!-- the codestream's SIZ has 3 components -->"),
    editions: &[
        checked(E::V2013, "6.1.2", Shall).verified().interpret(every_frame!("Image Track Files conform to ST 422, whose sub-descriptor (ST 422:2013 8.2) holds the values of the codestream's main header: each item present is compared with the SIZ, COD, QCD and CAP marker segments. An item that is absent is not compared."), None),
        checked(E::V2016, "6.1.2", Shall).verified().interpret(every_frame!("Image Track Files conform to ST 422, whose sub-descriptor (ST 422:2014 8.2) holds the values of the codestream's main header: each item present is compared with the SIZ, COD, QCD and CAP marker segments. An item that is absent is not compared."), None),
    ],
};

/// Table 11: ComponentDepth equals the pixel bit depth used.
pub static ComponentDepthValue: Rule<E> = Rule {
    name: "ComponentDepthValue",
    category: Category::Video,
    description: "The ComponentDepth of the CDCI descriptor in the Track File header is not the bit depth of the codestream's components (Ssiz + 1).",
    example: Some("<ComponentDepth>8</ComponentDepth>  <!-- the codestream's SIZ has Ssiz 9: 10 bits -->"),
    editions: &[
        checked(E::V2013, "6.1.2.3.1", Shall).verified().interpret(every_frame!("The pixel bit depth used is that of the codestream's components (low 7 bits of Ssiz, plus one); each component is compared."), None),
        checked(E::V2016, "6.1.2.3.1", Shall).verified().interpret(every_frame!("The pixel bit depth used is that of the codestream's components (low 7 bits of Ssiz, plus one); each component is compared."), None),
    ],
};

/// How the wrapping rules read the Track File, per ST 422 edition.
macro_rules! wrapping {
    ($st422:literal, $mode:literal) => {
        concat!(
            "The wrapping mode is read from the essence container label of the Track File's File Descriptor: byte 15 of a JPEG 2000 label (",
            $st422,
            " Table 2: 01h FU, 02h Cn, 03h I1, 04h I2, 05h F1, 06h P1). The frame structure is the FrameLayout of that descriptor: FullFrame progressive, SeparateFields interlaced; another FrameLayout is not checked here. ",
            $mode,
            " A label that is not a JPEG 2000 label of ",
            $st422,
            " (an encrypted container, another mapping) is not checked here. Checked in the header metadata of each JPEG 2000 Image Track File the CPL's Main Image Virtual Track plays, also when imferno does not read its frames and when the essence is encrypted (ST 429-6 leaves the header metadata in the clear)."
        )
    };
}

/// How PictureElementNumber reads the keys, per ST 422 edition.
macro_rules! element_number {
    ($st422:literal) => {
        concat!(
            "Read from the key of every picture element of each Image Track File the CPL's Main Image Virtual Track plays (not from encrypted triplets, whose plaintext key is not compared here). ",
            $st422,
            " gives each element of an item its own number from 00h to 7Fh, the same throughout the container, and in I1 the two elements of one picture element the same number. So the keys carry at most as many different numbers as the item has picture elements: the Essence Element Count (byte 14) in P1 and the other wrappings, half of it in I1 (the wrapping read from the essence container label). The first element that breaks it is named, with how many do. Elements imferno does not reach are named in IMFERNO:Mxf/CodestreamNotChecked."
        )
    };
}

/// What the header rules of the Track File read.
const TRACK_FILE_HEADER: &str = "Checked in the header metadata of each Image Track File the CPL's Main Image Virtual Track plays whose File Descriptor imferno reads as JPEG 2000 (a JPEG 2000 Picture Essence Coding label, or a JPEG 2000 sub-descriptor), also when imferno does not read its frames and when the essence is encrypted (ST 429-6 leaves the header metadata in the clear).";

/// §6.1.2: progressive essence wrapped in ST 422 mode P1.
pub static WrappingNotP1: Rule<E> = Rule {
    name: "WrappingNotP1",
    category: Category::Encoding,
    description: "The picture is progressive (FrameLayout FullFrame), but the essence container label of the Image Track File does not name ST 422 wrapping mode P1 (frame-wrapped): it names FU, Cn, I1, I2 or F1.",
    example: Some("<FrameLayout>FullFrame</FrameLayout><ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0d010301.020c0100</ContainerFormat>  <!-- FU, not P1 (…020c0600) -->"),
    editions: &[
        checked(E::V2013, "6.1.2", Shall).verified().interpret(wrapping!("ST 422:2013", "ST 422:2013 §5.3, the edition this one cites, says progressive-scanned frames are labelled P1 and prohibits the FU label, so an FU label is reported too."), None),
        checked(E::V2016, "6.1.2", Shall).verified().interpret(wrapping!("ST 422:2014", "ST 422:2014 §5.3, the edition this one cites, says progressive-scanned frames are labelled P1 and prohibits the FU label, so an FU label is reported too."), None),
    ],
};

/// §6.1.2: interlaced essence wrapped in ST 422 mode I1.
pub static WrappingNotI1: Rule<E> = Rule {
    name: "WrappingNotI1",
    category: Category::Encoding,
    description: "The picture is interlaced (FrameLayout SeparateFields), but the essence container label of the Image Track File does not name ST 422 wrapping mode I1 (one field per KLV element), or the key of its first picture element counts its elements one per picture element, not two.",
    example: Some("<FrameLayout>SeparateFields</FrameLayout><ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600</ContainerFormat>  <!-- P1, not I1 (…020c0300) -->"),
    editions: &[
        checked(E::V2013, "6.1.2", Shall).verified().interpret(wrapping!("ST 422:2013", "With an I1 label, the Essence Element Count (byte 14) of the key of the first picture element is checked to be even: ST 422:2013 §6.1.3 counts two elements for each picture element in I1. The key is not read for encrypted essence, whose elements are encrypted triplets."), None),
        checked(E::V2016, "6.1.2", Shall).verified().interpret(wrapping!("ST 422:2014", "With an I1 label, the Essence Element Count (byte 14) of the key of the first picture element is checked to be even: ST 422:2014 §6.1.3 counts two elements for each picture element in I1. The key is not read for encrypted essence, whose elements are encrypted triplets."), None),
    ],
};

/// §6.1.2: the picture element numbers of ST 422.
pub static PictureElementNumber: Rule<E> = Rule {
    name: "PictureElementNumber",
    category: Category::Encoding,
    description: "The Essence Element Number (key byte 16) of a JPEG 2000 picture element of the Image Track File is above 7Fh, or the picture elements carry more different numbers than the Essence Element Count (key byte 14) leaves room for, so a number does not stay the same throughout the container.",
    example: Some("picture element keys …15010801 then …15010802  <!-- one picture element, two numbers -->"),
    editions: &[
        checked(E::V2013, "6.1.2", Shall).verified().interpret(element_number!("ST 422:2013 §6.1.3"), None),
        checked(E::V2016, "6.1.2", Shall).verified().interpret(element_number!("ST 422:2014 §6.1.3"), None),
    ],
};

/// What DescriptorNotCdciOrRgba reads.
const DESCRIPTOR_KIND: &str = "Checked on the class of the File Descriptor of the Top-Level File Package of each Image Track File the CPL's Main Image Virtual Track plays whose File Descriptor imferno reads as JPEG 2000 (a JPEG 2000 Picture Essence Coding label, or a JPEG 2000 sub-descriptor), also when the essence is encrypted, and on the CPL's copy of it, the EssenceDescriptor each MainImageSequence Resource names in SourceEncoding: it is a CDCIDescriptor or an RGBADescriptor (a Multiple Descriptor around one of them, in the Track File, is read as that one). Which of the two the colour components call for is checked as far as the files show it (RgbaDescriptorSubsampled, J2CLayoutValue); whether the pixel values of a 4:4:4 image are R'G'B' or Y'C'BC'R is not recorded in the files and is not checked.";

/// §6.1.2: the Top-Level File Package references a CDCI or RGBA descriptor.
pub static DescriptorNotCdciOrRgba: Rule<E> = Rule {
    name: "DescriptorNotCdciOrRgba",
    category: Category::Video,
    description: "The File Descriptor of the Image Track File's Top-Level File Package is neither a CDCI Picture Essence Descriptor (Y'C'BC'R) nor an RGBA Picture Essence Descriptor (R'G'B'), for example a Generic Picture Essence Descriptor.",
    example: Some("GenericPictureEssenceDescriptor with a JPEG2000SubDescriptor  <!-- the File Descriptor of the Top-Level File Package -->"),
    editions: &[
        checked(E::V2013, "6.1.2", Shall).verified().interpret(DESCRIPTOR_KIND, None),
        checked(E::V2016, "6.1.2", Shall).verified().interpret(DESCRIPTOR_KIND, None),
    ],
};

/// §6.1.2.4.1: the Track File's descriptor has a JPEG 2000 sub-descriptor.
pub static Jpeg2000SubDescriptorMissing: Rule<E> = Rule {
    name: "Jpeg2000SubDescriptorMissing",
    category: Category::Encoding,
    description: "The File Descriptor of the Image Track File's Top-Level File Package has no JPEG 2000 Picture Sub Descriptor among its SubDescriptors. (Jpeg2000SubDescriptor checks the CPL's copy of the descriptor.)",
    example: Some("CDCIDescriptor with SubDescriptors: (empty)  <!-- PictureCompression is a JPEG 2000 label -->"),
    editions: &[
        checked(E::V2013, "6.1.2.4.1", Shall).verified().interpret(TRACK_FILE_HEADER, None),
        checked(E::V2016, "6.1.2.4.1", Shall).verified().interpret(TRACK_FILE_HEADER, None),
    ],
};

/// §5.1.3.3: an interlaced frame has an even number of lines.
pub static InterlacedLinesOdd: Rule<E> = Rule {
    name: "InterlacedLinesOdd",
    category: Category::Video,
    description: "An interlaced frame has an odd number of lines: the image heights (Ysiz - YOsiz) of the codestreams of its two fields add up to an odd number.",
    example: Some("field 1 Ysiz 540, field 2 Ysiz 539  <!-- a frame of 1079 lines -->"),
    editions: &[
        checked(E::V2013, "5.1.3.3", Shall).verified().interpret(every_frame!("The frame's lines are those of its two fields, each one codestream in an I1 Track File (§5.1.4.1, §6.1.2): Ysiz - YOsiz of the first plus that of the second. The descriptor cannot show an odd frame: StoredHeight is the height of a field (Table 8)."), None),
        checked(E::V2016, "5.1.3.3", Shall).verified().interpret(every_frame!("The frame's lines are those of its two fields, each one codestream in an I1 Track File (§5.1.4.1, §6.1.2): Ysiz - YOsiz of the first plus that of the second. The descriptor cannot show an odd frame: StoredHeight is the height of a field (Table 8)."), None),
    ],
};

/// §5.1.3.9: 4:4:4 sampling.
pub static Sampling444: Rule<E> = Rule {
    name: "Sampling444",
    category: Category::Video,
    description: "The CDCI descriptor of the Image Track File gives 4:4:4 sampling (HorizontalSubsampling 1), but a component of the codestream is sub-sampled: its XRsiz or YRsiz is not 1.",
    example: Some("<HorizontalSubsampling>1</HorizontalSubsampling>  <!-- the codestream's SIZ has (XRsiz, YRsiz) (1, 1) (2, 1) (2, 1) -->"),
    editions: &[
        checked(E::V2013, "5.1.3.9", Shall).verified().interpret(every_frame!("A component sampled once at each pixel has XRsiz = YRsiz = 1 in SIZ (ISO/IEC 15444-1 A.5.1). Applies to a CDCI descriptor with HorizontalSubsampling 1 (§6.1.2.3.2: 01h for 4:4:4). An RGBA descriptor over sub-sampled components is reported as RgbaDescriptorSubsampled."), None),
        checked(E::V2016, "5.1.3.9", Shall).verified().interpret(every_frame!("A component sampled once at each pixel has XRsiz = YRsiz = 1 in SIZ (ISO/IEC 15444-1 A.5.1). Applies to a CDCI descriptor with HorizontalSubsampling 1 (§6.1.2.3.2: 01h for 4:4:4). An RGBA descriptor over sub-sampled components is reported as RgbaDescriptorSubsampled."), None),
    ],
};

/// §5.1.3.9: 4:2:2 sampling.
pub static Sampling422: Rule<E> = Rule {
    name: "Sampling422",
    category: Category::Video,
    description: "The CDCI descriptor of the Image Track File gives 4:2:2 sampling (HorizontalSubsampling 2), but the codestream does not have one component at every pixel and the others halved horizontally (XRsiz 2, YRsiz 1), or its XOsiz is odd, which puts the colour difference samples on odd-numbered Y' samples.",
    example: Some("<HorizontalSubsampling>2</HorizontalSubsampling>  <!-- the codestream's SIZ has (XRsiz, YRsiz) (1, 1) (1, 1) (1, 1) -->"),
    editions: &[
        checked(E::V2013, "5.1.3.9", Shall).verified().interpret(every_frame!("Applies to a CDCI descriptor with HorizontalSubsampling 2 (§6.1.2.3.2: 02h for 4:2:2). In SIZ (ISO/IEC 15444-1 A.5.1, B.2) one component has XRsiz = YRsiz = 1 (Y') and every other XRsiz = 2, YRsiz = 1 (C'B, C'R). A component with XRsiz 2 has its samples at the even columns of the reference grid; the Y' samples are numbered from XOsiz, so they fall on the even-numbered Y' samples only when XOsiz is even. Which component is Y' is ComponentOrder."), None),
        checked(E::V2016, "5.1.3.9", Shall).verified().interpret(every_frame!("Applies to a CDCI descriptor with HorizontalSubsampling 2 (§6.1.2.3.2: 02h for 4:2:2). In SIZ (ISO/IEC 15444-1 A.5.1, B.2) one component has XRsiz = YRsiz = 1 (Y') and every other XRsiz = 2, YRsiz = 1 (C'B, C'R). A component with XRsiz 2 has its samples at the even columns of the reference grid; the Y' samples are numbered from XOsiz, so they fall on the even-numbered Y' samples only when XOsiz is even. Which component is Y' is ComponentOrder."), None),
    ],
};

/// §5.1.4.2: Y' is component 0.
pub static ComponentOrder: Rule<E> = Rule {
    name: "ComponentOrder",
    category: Category::Encoding,
    description: "The codestream's components are sampled differently (Y'C'BC'R 4:2:2), but component 0 is not the one sampled at every pixel: Table 6 puts Y' at index 0, before C'B and C'R.",
    example: Some("SIZ (XRsiz, YRsiz): (2, 1) (1, 1) (2, 1)  <!-- Y' is component 1 -->"),
    editions: &[
        checked(E::V2013, "5.1.4.2", Shall).verified().interpret(every_frame!("Table 6. In a codestream whose components do not all have the same XRsiz and YRsiz, Y' is the component sampled at every pixel (§5.1.3.9), so component 0 has the smallest XRsiz and YRsiz. Not checked, as nothing in the files tells it: which component holds which colour when all are sampled alike (R'G'B', or Y'C'BC'R 4:4:4), and whether C'B comes before C'R. SIZ gives only bit depth and sub-sampling per component (ISO/IEC 15444-1 A.5.1), and an MXF picture element carries no JP2 channel definition box."), None),
        checked(E::V2016, "5.1.4.2", Shall).verified().interpret(every_frame!("Table 6. In a codestream whose components do not all have the same XRsiz and YRsiz, Y' is the component sampled at every pixel (§5.1.3.9), so component 0 has the smallest XRsiz and YRsiz. Not checked, as nothing in the files tells it: which component holds which colour when all are sampled alike (R'G'B', or Y'C'BC'R 4:4:4), and whether C'B comes before C'R. SIZ gives only bit depth and sub-sampling per component (ISO/IEC 15444-1 A.5.1), and an MXF picture element carries no JP2 channel definition box."), None),
    ],
};

/// §6.1.2: an RGBA descriptor over sub-sampled components.
pub static RgbaDescriptorSubsampled: Rule<E> = Rule {
    name: "RgbaDescriptorSubsampled",
    category: Category::Video,
    description: "The Image Track File has an RGBA descriptor (R'G'B'), but a component of its codestream is sub-sampled (XRsiz or YRsiz not 1). Only Y'C'BC'R is sub-sampled (4:2:2), and Y'C'BC'R images have a CDCI descriptor.",
    example: Some("RGBADescriptor; the codestream's SIZ has (XRsiz, YRsiz) (1, 1) (2, 1) (2, 1)"),
    editions: &[
        checked(E::V2013, "6.1.2", Shall).verified().interpret(every_frame!("R'G'B' components are sampled 4:4:4 (§5.1.2 Table 2, §5.1.3.9): every component at every pixel, XRsiz = YRsiz = 1 in SIZ. A sub-sampled component makes the image Y'C'BC'R 4:2:2, which takes a CDCI descriptor. That the J2CLayout codes (R, G, B or Y, U, V) agree with the descriptor class is J2CLayoutValue. Whether the pixel values of a 4:4:4 image are R'G'B' or Y'C'BC'R is not recorded in the files and is not checked."), None),
        checked(E::V2016, "6.1.2", Shall).verified().interpret(every_frame!("R'G'B' components are sampled 4:4:4 (§5.1.2 Table 2, §5.1.3.9): every component at every pixel, XRsiz = YRsiz = 1 in SIZ. A sub-sampled component makes the image Y'C'BC'R 4:2:2, which takes a CDCI descriptor. That the J2CLayout codes (R, G, B or Y, U, V) agree with the descriptor class is J2CLayoutValue. Whether the pixel values of a 4:4:4 image are R'G'B' or Y'C'BC'R is not recorded in the files and is not checked."), None),
    ],
};

/// A JPEG 2000 Part 1 label over an HT-J2K codestream.
pub static PictureEssenceCodingRsiz: Rule<E> = Rule {
    name: "PictureEssenceCodingRsiz",
    category: Category::Encoding,
    description: "The Picture Essence Coding of the Track File's image descriptor is a JPEG 2000 Part 1 label, but the codestream is HT-J2K (Rsiz bit 14 set, ISO/IEC 15444-15), so the label does not reflect the coding used.",
    example: Some("<PictureCompression>urn:smpte:ul:060e2b34.0401010d.04010202.03010113</PictureCompression>  <!-- the codestream's Rsiz is 4000h -->"),
    editions: &[
        checked(E::V2013, "6.1.2.1.8", Shall).interpret(every_frame!("Only the case that needs no profile table: a codestream whose Rsiz has bit 14 set is HT-J2K (ISO/IEC 15444-15, which this edition does not cite), so a JPEG 2000 Part 1 label (04010202.0301xxxx other than the HT-J2K label 04010202.03010801) over it does not reflect the coding used. Whether a Broadcast Contribution or IMF profile label names the profile and level the Rsiz gives is not compared: the profiles are those of ISO/IEC 15444-1:2004/Amd 3. The HT-J2K label itself is J2KRequired. The label of the Track File header's descriptor is compared; the finding points at the codestream."), None),
        checked(E::V2016, "6.1.2.1.8", Shall).interpret(every_frame!("Only the case that needs no profile table: a codestream whose Rsiz has bit 14 set is HT-J2K (ISO/IEC 15444-15, which this edition does not cite), so a JPEG 2000 Part 1 label (04010202.0301xxxx other than the HT-J2K label 04010202.03010801) over it does not reflect the coding used. Whether a Broadcast Contribution or IMF profile label names the profile and level the Rsiz gives is not compared: the profiles are those of ISO/IEC 15444-1:2004/Amd 3. The HT-J2K label itself is J2KRequired. The label of the Track File header's descriptor is compared; the finding points at the codestream. Not reported for App #2E 2016 CPLs: ST 2067-21:2016 §6.1.4 has the same rule and reports it."), None),
    ],
};

/// The rules the App #2E check code reports, by name (see
/// [`crate::validation::App2E`]): a check that reports the ST 2067-21 rule
/// `name` reports this rule when ST 2067-20 is applied.
static SHARED: &[&Rule<E>] = &[
    &StoredSize,
    &J2KRequired,
    &PictureEssenceCoding,
    &PictureEssenceCodingRsiz,
    &FrameLayout,
    &StoredF2Offset,
    &SampledWidth,
    &SampledHeight,
    &SampledXOffset,
    &SampledYOffset,
    &DisplayF2Offset,
    &AlphaTransparency,
    &ImageAlignmentOffset,
    &ImageStartOffset,
    &ImageEndOffset,
    &FieldDominance,
    &TransferCharacteristicMissing,
    &ColorPrimariesMissing,
    &CodingEquationsMissing,
    &RequiredPictureCompression,
    &ComponentMaxRef,
    &ComponentMinRef,
    &AlphaMaxRef,
    &AlphaMinRef,
    &ScanningDirection,
    &Palette,
    &PaletteLayout,
    &ComponentRefValues,
    &ComponentDepth,
    &VerticalSubsampling,
    &ColorSiting,
    &ReversedByteOrder,
    &PaddingBits,
    &AlphaSampleDepth,
    &RefLevelMissing,
    &HorizontalSubsampling,
    &BlackRefLevel,
    &WhiteRefLevel,
    &ColorRange,
    &Jpeg2000SubDescriptor,
    &CodingStyle,
    &J2CLayout,
    &J2CLayoutValue,
    &HomogeneousImageEssence,
    &SegmentDurationMultiple,
    &FrameNotOneCodestream,
    &CodestreamSubDescriptorMismatch,
    &ComponentDepthValue,
    &WrappingNotP1,
    &WrappingNotI1,
    &PictureElementNumber,
    &DescriptorNotCdciOrRgba,
    &Jpeg2000SubDescriptorMissing,
    &InterlacedLinesOdd,
    &Sampling444,
    &Sampling422,
    &ComponentOrder,
    &RgbaDescriptorSubsampled,
];

/// The ST 2067-20 rule an App #2E check of the same name reports.
pub(crate) fn shared(name: &str) -> Option<&'static Rule<E>> {
    SHARED.iter().copied().find(|r| r.name == name)
}

/// Every ST 2067-20 rule.
pub static ALL: &[&dyn AnyRule] = &[
    &ApplicationIdentification,
    &AppIdMismatch,
    &ImageCharacteristics,
    &TransferCharacteristic,
    &CodingEquations,
    &ColorPrimaries,
    &J2KRequired,
    &PictureEssenceCoding,
    &PictureEssenceCodingRsiz,
    &FrameLayout,
    &StoredF2Offset,
    &SampledWidth,
    &SampledHeight,
    &SampledXOffset,
    &SampledYOffset,
    &DisplayF2Offset,
    &AlphaTransparency,
    &ImageAlignmentOffset,
    &ImageStartOffset,
    &ImageEndOffset,
    &FieldDominance,
    &TransferCharacteristicMissing,
    &ColorPrimariesMissing,
    &CodingEquationsMissing,
    &RequiredPictureCompression,
    &ComponentMaxRef,
    &ComponentMinRef,
    &AlphaMaxRef,
    &AlphaMinRef,
    &ScanningDirection,
    &Palette,
    &PaletteLayout,
    &ComponentRefValues,
    &ComponentDepth,
    &VerticalSubsampling,
    &ColorSiting,
    &ReversedByteOrder,
    &PaddingBits,
    &AlphaSampleDepth,
    &RefLevelMissing,
    &HorizontalSubsampling,
    &BlackRefLevel,
    &WhiteRefLevel,
    &ColorRange,
    &Jpeg2000SubDescriptor,
    &CodingStyle,
    &J2CLayout,
    &J2CLayoutValue,
    &HomogeneousImageEssence,
    &SegmentDurationMultiple,
    &StoredSize,
    &FrameNotOneCodestream,
    &CodestreamSubDescriptorMismatch,
    &ComponentDepthValue,
    &WrappingNotP1,
    &WrappingNotI1,
    &PictureElementNumber,
    &DescriptorNotCdciOrRgba,
    &Jpeg2000SubDescriptorMissing,
    &InterlacedLinesOdd,
    &Sampling444,
    &Sampling422,
    &ComponentOrder,
    &RgbaDescriptorSubsampled,
];
