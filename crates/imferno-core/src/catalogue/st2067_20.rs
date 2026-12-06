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
    description: "Picture Essence Coding is not JPEG 2000; Image Track Files shall conform to SMPTE ST 422 (JPEG 2000 in MXF). A label of the JPEG 2000 picture coding node (04010202.0301xxxx) is JPEG 2000 and not reported here, whatever profile it names: the profile table (clause 5.1.4.1; ST 2067-21:2016 clause 5.3) is not checked, because its profiles are those of ISO/IEC 15444-1:2004/Amd 3 (for ST 2067-21:2016, Amd 7), which imferno does not have.",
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

/// StoredWidth / StoredHeight disagree with the JPEG 2000 image size.
pub static StoredSize: Rule<E> = Rule {
    name: "StoredSize",
    category: Category::Video,
    description: "StoredWidth or StoredHeight is not the image size the JPEG 2000 sub-descriptor gives (Xsiz - XOsiz, Ysiz - YOsiz): the frame size for progressive images, the field size for interlaced ones (Table 8).",
    example: Some("<FrameLayout>SeparateFields</FrameLayout><StoredHeight>1080</StoredHeight>  <!-- each field codestream is 540 lines -->"),
    editions: &[
        checked(E::V2013, "6.1.2.1.2", Shall).interpret("Compared with the image size of the JPEG 2000 sub-descriptor (Xsiz - XOsiz by Ysiz - YOsiz), which carries the codestream's SIZ values: each frame (progressive) or field (interlaced) is one codestream (§5.1.4.1). Not reported when the CPL descriptor has no sub-descriptor.", None),
        checked(E::V2016, "6.1.2.1.2", Shall).interpret("Compared with the image size of the JPEG 2000 sub-descriptor (Xsiz - XOsiz by Ysiz - YOsiz), which carries the codestream's SIZ values: each frame (progressive) or field (interlaced) is one codestream (§5.1.4.1). Not reported when the CPL descriptor has no sub-descriptor.", None),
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

/// The rules the App #2E check code reports, by name (see
/// [`crate::validation::App2E`]): a check that reports the ST 2067-21 rule
/// `name` reports this rule when ST 2067-20 is applied.
static SHARED: &[&Rule<E>] = &[
    &StoredSize,
    &J2KRequired,
    &PictureEssenceCoding,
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
];
