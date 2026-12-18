//! Rule table: SMPTE ST 2067-21 (Application #2E).
//!
//! Every row checked against the text of its edition (C1/C4); rows left
//! unverified are listed in the C1 report.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{May, Shall, Should};
use crate::diagnostics::rule::{absent, checked, AnyRule, Rule};
use crate::diagnostics::{Category, Severity};

pub use crate::validation::App2EEdition;

type E = App2EEdition;

/// Why the JPEG 2000 table rules report a Warning (C5).
const SHALL_SUPPORT: &str = "The table is worded as the combinations implementations shall support, not as the only combinations a file may use: a combination outside it is not explicitly forbidden. imferno reads the table as the combinations a file is expected to use and reports one outside it as a Warning, not an Error; the strength is an interpretation, an open question.";

/// How the JPEG 2000 table rules on the CPL's descriptor read the table.
const TABLE_READING: &str = "The table is worded as the combinations implementations shall support; imferno reads it as the combinations of profile, operating level, sublevel and image frame dimensions a file is expected to use. Checked on the Picture Essence Coding label and the StoredWidth and StoredHeight of the CPL's image descriptor; the codestream itself has CodestreamProfileNotListed.";

/// How MaxCLLMaxFALLRepeated counts the instances.
const INSTANCES: &str = "Counted in the CPL document: the MaxCLL and MaxFALL children of ExtensionProperties in the namespace of the edition's schema (http://www.smpte-ra.org/schemas/2067-21/2016). The Main Image is COLOR.6 or COLOR.7 when an image descriptor of the CPL has ColorPrimaries, TransferCharacteristic and, for Y'C'BC'R, CodingEquations of one of those systems (P3 D65 or BT.2020 primaries with the ST 2084 PQ transfer). When the CPL is read from JSON rather than XML, the instances are not counted.";

/// Color system designator is not in the permitted set.
pub static ColorSystem: Rule<E> = Rule {
    name: "ColorSystem",
    category: Category::Video,
    description: "Color system designator is not in the permitted set.",
    example: Some("ColorPrimaries + TransferCharacteristic + CodingEquations triple doesn't map to a permitted App2E ColorN system"),
    editions: &[
        checked(E::V2014, "6.1", Shall),
        checked(E::V2016, "6.1", Shall),
        checked(E::V2020, "6.2", Shall),
        checked(E::V2023, "6.2", Shall),
        checked(E::V2026, "7.2", Shall),
    ],
};

/// BlackRefLevel value is inconsistent with ComponentDepth.
pub static BlackRefLevel: Rule<E> = Rule {
    name: "BlackRefLevel",
    category: Category::Video,
    description: "BlackRefLevel value is inconsistent with ComponentDepth.",
    example: Some("<ComponentDepth>10</ComponentDepth><BlackRefLevel>16</BlackRefLevel>  <!-- expected 64 for 10-bit -->"),
    editions: &[
        checked(E::V2014, "6.1.4", Shall),
        checked(E::V2016, "6.3", Shall),
        checked(E::V2020, "6.4.3", Shall),
        checked(E::V2023, "6.4.3", Shall),
        checked(E::V2026, "7.4.3", Shall),
    ],
};

/// WhiteRefLevel value is inconsistent with ComponentDepth.
pub static WhiteRefLevel: Rule<E> = Rule {
    name: "WhiteRefLevel",
    category: Category::Video,
    description: "WhiteRefLevel value is inconsistent with ComponentDepth.",
    example: Some("<ComponentDepth>10</ComponentDepth><WhiteRefLevel>235</WhiteRefLevel>  <!-- expected 940 for 10-bit -->"),
    editions: &[
        checked(E::V2014, "6.1.4", Shall),
        checked(E::V2016, "6.3", Shall),
        checked(E::V2020, "6.4.3", Shall),
        checked(E::V2023, "6.4.3", Shall),
        checked(E::V2026, "7.4.3", Shall),
    ],
};

/// ColorRange value is not in the permitted set.
pub static ColorRange: Rule<E> = Rule {
    name: "ColorRange",
    category: Category::Video,
    description: "ColorRange value is not in the permitted set.",
    example: Some("<ComponentDepth>10</ComponentDepth><ColorRange>1019</ColorRange>  <!-- not in permitted set -->"),
    editions: &[
        checked(E::V2014, "6.1.4", Shall),
        checked(E::V2016, "6.3", Shall),
        checked(E::V2020, "6.4.3", Shall),
        checked(E::V2023, "6.4.3", Shall),
        checked(E::V2026, "7.4.3", Shall),
    ],
};

/// ApplicationIdentification is required for App2E compositions.
pub static ApplicationIdentification: Rule<E> = Rule {
    name: "ApplicationIdentification",
    category: Category::Metadata,
    description: "ApplicationIdentification is required for App2E compositions.",
    example: Some("<CompositionPlaylist>…</CompositionPlaylist>  <!-- ExtensionProperties has no <ApplicationIdentification> -->"),
    editions: &[
        checked(E::V2014, "7", Shall),
        checked(E::V2016, "7.1", Shall),
        checked(E::V2020, "7.1", Shall),
        checked(E::V2023, "7.1", Shall),
        checked(E::V2026, "8.1", Shall),
    ],
};

/// ApplicationIdentification in CPL ExtensionProperties does not include the expected App2E URI.
pub static AppIdMismatch: Rule<E> = Rule {
    name: "AppIdMismatch",
    category: Category::Metadata,
    description: "ApplicationIdentification in CPL ExtensionProperties does not include the expected App2E URI.",
    example: Some("<ApplicationIdentification>http://example.org/not-app2e</ApplicationIdentification>"),
    editions: &[
        checked(E::V2014, "7", Shall).severity(Severity::Warning).reason("Reported when an edition is validated that the CPL does not declare; the CPL is then simply not an App #2E CPL of that edition.").interpret("ApplicationIdentification is a list; the edition value only has to be among its items.", None),
        checked(E::V2016, "7.1", Shall).severity(Severity::Warning).reason("Reported when an edition is validated that the CPL does not declare; the CPL is then simply not an App #2E CPL of that edition.").interpret("ApplicationIdentification is a list; the edition value only has to be among its items.", None),
        checked(E::V2020, "7.1", Shall).severity(Severity::Warning).reason("Reported when an edition is validated that the CPL does not declare; the CPL is then simply not an App #2E CPL of that edition.").interpret("ApplicationIdentification is a list; the edition value only has to be among its items.", None),
        checked(E::V2023, "7.1", Shall).severity(Severity::Warning).reason("Reported when an edition is validated that the CPL does not declare; the CPL is then simply not an App #2E CPL of that edition.").interpret("ApplicationIdentification is a list; the edition value only has to be among its items.", None),
        checked(E::V2026, "8.1", Shall).severity(Severity::Warning).reason("Reported when an edition is validated that the CPL does not declare; the CPL is then simply not an App #2E CPL of that edition.").interpret("ApplicationIdentification is a list; the edition value only has to be among its items.", None),
    ],
};

/// Component max/min reference values are inconsistent with bit depth.
pub static ComponentRefValues: Rule<E> = Rule {
    name: "ComponentRefValues",
    category: Category::Video,
    description: "Component max/min reference values are inconsistent with bit depth.",
    example: Some("<ComponentDepth>10</ComponentDepth><ComponentMaxRef>4096</ComponentMaxRef>  <!-- 4096 > (2^10)-1 -->"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "6.2", Shall),
        checked(E::V2020, "6.3.2", Shall),
        checked(E::V2023, "6.3.2", Shall),
        checked(E::V2026, "7.3.2", Shall),
    ],
};

/// MaxCLL / MaxFALL HDR metadata is absent; recommended for HDR content.
pub static MaxCLLMaxFALL: Rule<E> = Rule {
    name: "MaxCLLMaxFALL",
    category: Category::Video,
    description: "MaxCLL / MaxFALL HDR metadata is absent; recommended for HDR content.",
    example: Some("HDR content (PQ TransferCharacteristic) with no <MaxCLL> / <MaxFALL> in ExtensionProperties"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "7.2", May).interpret("Absence of MaxCLL/MaxFALL is allowed (zero or one); the Info notes it for PQ. Presence with non-PQ systems is open in the working group.", Some("https://github.com/SMPTE/st2067-21/issues/4")),
        checked(E::V2020, "7.5", May).interpret("Absence of MaxCLL/MaxFALL is allowed (zero or one); the Info notes it for PQ. Presence with non-PQ systems is open in the working group.", Some("https://github.com/SMPTE/st2067-21/issues/4")),
        checked(E::V2023, "7.5", May).interpret("Absence of MaxCLL/MaxFALL is allowed (zero or one); the Info notes it for PQ. Presence with non-PQ systems is open in the working group.", Some("https://github.com/SMPTE/st2067-21/issues/4")),
        checked(E::V2026, "8.3.3", May).interpret("Absence of MaxCLL/MaxFALL is allowed (zero or one); the Info notes it for PQ. Presence with non-PQ systems is open in the working group.", Some("https://github.com/SMPTE/st2067-21/issues/4")),
    ],
};

/// MaxCLL or MaxFALL appears more than once in the CPL of a COLOR.6 or COLOR.7 image.
pub static MaxCLLMaxFALLRepeated: Rule<E> = Rule {
    name: "MaxCLLMaxFALLRepeated",
    category: Category::Video,
    description: "The Main Image is COLOR.6 or COLOR.7, and the CPL's ExtensionProperties holds MaxCLL or MaxFALL more than once: zero or one of each is allowed.",
    example: Some("<MaxCLL>1000</MaxCLL><MaxCLL>800</MaxCLL>  <!-- in the ExtensionProperties of a CPL whose image is BT.2020 / PQ -->"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "7.2", Shall).verified().interpret(INSTANCES, None),
        checked(E::V2020, "7.5", Shall).verified().interpret(INSTANCES, None),
        checked(E::V2023, "7.5", Shall).verified().interpret(INSTANCES, None),
        checked(E::V2026, "8.3.3", Shall).verified().interpret(INSTANCES, None),
    ],
};

/// Frame rate is not in the permitted set for App2E.
pub static FrameRate: Rule<E> = Rule {
    name: "FrameRate",
    category: Category::Video,
    description: "Frame rate is not in the permitted set for App2E.",
    example: Some("<SampleRate>48/1</SampleRate>  <!-- 48 fps is not in Table 3 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "5.2", Shall).interpret("For interlaced (SeparateFields) content SampleRate may be the frame rate or the field rate (ST 377-1 G.2.2: the rate of Stored Rectangles, here fields); the frame rate checked against the table is then half the SampleRate.", None),
        checked(E::V2023, "5.2", Shall).interpret("For interlaced (SeparateFields) content SampleRate may be the frame rate or the field rate (ST 377-1 G.2.2: the rate of Stored Rectangles, here fields); the frame rate checked against the table is then half the SampleRate.", None),
        checked(E::V2026, "6.2.1", Shall).interpret("For interlaced (SeparateFields) content SampleRate may be the frame rate or the field rate (ST 377-1 G.2.2: the rate of Stored Rectangles, here fields); the frame rate checked against the table is then half the SampleRate.", None),
    ],
};

/// Image resolution is not in the permitted set for App2E.
pub static Resolution: Rule<E> = Rule {
    name: "Resolution",
    category: Category::Video,
    description: "Image resolution is not in the permitted set for App2E.",
    example: Some("<StoredWidth>9000</StoredWidth><StoredHeight>7000</StoredHeight>  <!-- larger than every image-characteristics column -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "5.2", Shall),
        checked(E::V2023, "5.2", Shall),
        checked(E::V2026, "6.2.1", Shall),
    ],
};

/// RGBA/CDCI descriptor is missing the required StoredWidth field.
pub static RequiredStoredWidth: Rule<E> = Rule {
    name: "RequiredStoredWidth",
    category: Category::Encoding,
    description: "RGBA/CDCI descriptor is missing the required StoredWidth field.",
    example: Some("<RGBADescriptor>…</RGBADescriptor>  <!-- no <StoredWidth> child -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.1.1", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
        checked(E::V2023, "6.1.1", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
        checked(E::V2026, "7.1.2", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
    ],
};

/// RGBA/CDCI descriptor is missing the required StoredHeight field.
pub static RequiredStoredHeight: Rule<E> = Rule {
    name: "RequiredStoredHeight",
    category: Category::Encoding,
    description: "RGBA/CDCI descriptor is missing the required StoredHeight field.",
    example: Some("<RGBADescriptor>…</RGBADescriptor>  <!-- no <StoredHeight> child -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.1.1", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
        checked(E::V2023, "6.1.1", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
        checked(E::V2026, "7.1.2", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
    ],
};

/// RGBA/CDCI descriptor is missing the required SampleRate field.
pub static RequiredSampleRate: Rule<E> = Rule {
    name: "RequiredSampleRate",
    category: Category::Encoding,
    description: "RGBA/CDCI descriptor is missing the required SampleRate field.",
    example: Some("<RGBADescriptor>…</RGBADescriptor>  <!-- no <SampleRate> child -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.1.1", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
        checked(E::V2023, "6.1.1", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
        checked(E::V2026, "7.1.2", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
    ],
};

/// RGBA/CDCI descriptor is missing the required FrameLayout field.
pub static RequiredFrameLayout: Rule<E> = Rule {
    name: "RequiredFrameLayout",
    category: Category::Encoding,
    description: "RGBA/CDCI descriptor is missing the required FrameLayout field.",
    example: Some("<RGBADescriptor>…</RGBADescriptor>  <!-- no <FrameLayout> child -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.1.1", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
        checked(E::V2023, "6.1.1", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
        checked(E::V2026, "7.1.2", Shall).interpret("Presence comes from the ST 377-1 picture descriptor the Image Track File shall reference (ST 377-1: Sample Rate Required; Frame Layout, Stored Width and Stored Height Best Effort, which shall be encoded); the Generic Picture Essence Descriptor table only constrains the values.", None),
    ],
};

/// RGBA/CDCI descriptor is missing the required ColorPrimaries field.
pub static RequiredColorPrimaries: Rule<E> = Rule {
    name: "RequiredColorPrimaries",
    category: Category::Encoding,
    description: "RGBA/CDCI descriptor is missing the required ColorPrimaries field.",
    example: Some("<RGBADescriptor>…</RGBADescriptor>  <!-- no <ColorPrimaries> UL child -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// RGBA/CDCI descriptor is missing the required TransferCharacteristic field.
pub static RequiredTransferCharacteristic: Rule<E> = Rule {
    name: "RequiredTransferCharacteristic",
    category: Category::Encoding,
    description: "RGBA/CDCI descriptor is missing the required TransferCharacteristic field.",
    example: Some(
        "<RGBADescriptor>…</RGBADescriptor>  <!-- no <TransferCharacteristic> UL child -->",
    ),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// RGBA/CDCI descriptor is missing the required PictureCompression field.
pub static RequiredPictureCompression: Rule<E> = Rule {
    name: "RequiredPictureCompression",
    category: Category::Encoding,
    description: "RGBA/CDCI descriptor is missing the required PictureCompression field.",
    example: Some("<RGBADescriptor>…</RGBADescriptor>  <!-- no <PictureCompression> UL child -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// CDCI descriptor is missing the required ComponentDepth field.
pub static RequiredComponentDepth: Rule<E> = Rule {
    name: "RequiredComponentDepth",
    category: Category::Encoding,
    description: "CDCI descriptor is missing the required ComponentDepth field.",
    example: Some("<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <ComponentDepth> child -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.4.1", Shall),
        checked(E::V2023, "6.4.1", Shall),
        checked(E::V2026, "7.4.1", Shall),
    ],
};

/// Alpha transparency mode is not permitted in App2E.
pub static AlphaTransparency: Rule<E> = Rule {
    name: "AlphaTransparency",
    category: Category::Video,
    description: "Alpha transparency mode is not permitted in App2E.",
    example: Some("<AlphaTransparency>true</AlphaTransparency>  <!-- App2E disallows alpha -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        absent(E::V2026).verified(),
    ],
};

/// CodingEquations field is absent from the picture descriptor.
pub static CodingEquationsMissing: Rule<E> = Rule {
    name: "CodingEquationsMissing",
    category: Category::Video,
    description: "CodingEquations field is absent from the picture descriptor.",
    example: Some("<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <CodingEquations> UL child -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// ColorPrimaries field is absent from the picture descriptor.
pub static ColorPrimariesMissing: Rule<E> = Rule {
    name: "ColorPrimariesMissing",
    category: Category::Video,
    description: "ColorPrimaries field is absent from the picture descriptor.",
    example: Some("<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <ColorPrimaries> UL child -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// FieldDominance value is not permitted for the declared FrameLayout.
pub static FieldDominance: Rule<E> = Rule {
    name: "FieldDominance",
    category: Category::Video,
    description: "FieldDominance value is not permitted for the declared FrameLayout.",
    example: Some("<FieldDominance>2</FieldDominance> on <FrameLayout>FullFrame</FrameLayout>"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// FrameLayout value is not in the permitted set for App2E.
pub static FrameLayout: Rule<E> = Rule {
    name: "FrameLayout",
    category: Category::Video,
    description: "FrameLayout value is not in the permitted set for App2E.",
    example: Some("<FrameLayout>MixedFields</FrameLayout>  <!-- not in {FullFrame,SeparateFields,SingleField} -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1.3", Shall),
        checked(E::V2023, "6.2.1.3", Shall),
        checked(E::V2026, "7.2.1.4", Shall),
    ],
};

/// Image frame structure (progressive or interlaced) does not fit the closest permitted column of the edition's image-characteristics table.
pub static FrameLayoutInterlaced: Rule<E> = Rule {
    name: "FrameLayoutInterlaced",
    category: Category::Video,
    description: "Image frame structure (progressive or interlaced) does not fit the closest permitted column of the edition's image-characteristics table.",
    example: Some("<FrameLayout>SeparateFields</FrameLayout> with <SampleRate>24/1</SampleRate>  <!-- interlaced only at 25, 30 or 30000/1001 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "5.2", Shall),
        checked(E::V2023, "5.2", Shall),
        checked(E::V2026, "6.2.1", Shall),
    ],
};

/// A stereoscopic image has an interlaced frame structure.
pub static StereoscopicInterlaced: Rule<E> = Rule {
    name: "StereoscopicInterlaced",
    category: Category::Video,
    description: "A stereoscopic image (used by the LeftEye or RightEye of a stereoscopic Resource) is interlaced; the edition's image-characteristics table allows stereoscopic images only in its progressive columns.",
    example: Some("<FrameLayout>SeparateFields</FrameLayout>  <!-- descriptor of a LeftEye SourceEncoding -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "5.2", Shall).interpret("Stereoscopic means used by the LeftEye or RightEye of a stereoscopic Resource in a Main Image Sequence; the descriptor does not record it otherwise.", None),
        checked(E::V2023, "5.2", Shall).interpret("Stereoscopic means used by the LeftEye or RightEye of a stereoscopic Resource in a Main Image Sequence; the descriptor does not record it otherwise.", None),
        checked(E::V2026, "6.2.1", Shall).interpret("Stereoscopic means used by the LeftEye or RightEye of a stereoscopic Resource in a Main Image Sequence; the descriptor does not record it otherwise.", None),
    ],
};

/// ImageAlignmentOffset must be zero.
pub static ImageAlignmentOffset: Rule<E> = Rule {
    name: "ImageAlignmentOffset",
    category: Category::Video,
    description: "ImageAlignmentOffset must be zero.",
    example: Some("<ImageAlignmentOffset>16</ImageAlignmentOffset>  <!-- must be 0 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// ImageEndOffset must be zero.
pub static ImageEndOffset: Rule<E> = Rule {
    name: "ImageEndOffset",
    category: Category::Video,
    description: "ImageEndOffset must be zero.",
    example: Some("<ImageEndOffset>32</ImageEndOffset>  <!-- must be 0 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// ImageStartOffset must be zero.
pub static ImageStartOffset: Rule<E> = Rule {
    name: "ImageStartOffset",
    category: Category::Video,
    description: "ImageStartOffset must be zero.",
    example: Some("<ImageStartOffset>16</ImageStartOffset>  <!-- must be 0 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// SampledHeight must equal StoredHeight.
pub static SampledHeight: Rule<E> = Rule {
    name: "SampledHeight",
    category: Category::Video,
    description: "SampledHeight must equal StoredHeight.",
    example: Some("<StoredHeight>1080</StoredHeight><SampledHeight>1056</SampledHeight>"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// SampledWidth must equal StoredWidth.
pub static SampledWidth: Rule<E> = Rule {
    name: "SampledWidth",
    category: Category::Video,
    description: "SampledWidth must equal StoredWidth.",
    example: Some("<StoredWidth>1920</StoredWidth><SampledWidth>1872</SampledWidth>"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// SampledXOffset must be zero.
pub static SampledXOffset: Rule<E> = Rule {
    name: "SampledXOffset",
    category: Category::Video,
    description: "SampledXOffset must be zero.",
    example: Some("<SampledXOffset>4</SampledXOffset>  <!-- must be 0 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// SampledYOffset must be zero.
pub static SampledYOffset: Rule<E> = Rule {
    name: "SampledYOffset",
    category: Category::Video,
    description: "SampledYOffset must be zero.",
    example: Some("<SampledYOffset>4</SampledYOffset>  <!-- must be 0 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// StoredF2Offset must be zero.
pub static StoredF2Offset: Rule<E> = Rule {
    name: "StoredF2Offset",
    category: Category::Video,
    description: "StoredF2Offset must be zero.",
    example: Some("<StoredF2Offset>1</StoredF2Offset>  <!-- must be 0 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// TransferCharacteristic field is absent from the picture descriptor.
pub static TransferCharacteristicMissing: Rule<E> = Rule {
    name: "TransferCharacteristicMissing",
    category: Category::Video,
    description: "TransferCharacteristic field is absent from the picture descriptor.",
    example: Some(
        "<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <TransferCharacteristic> UL child -->",
    ),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// TransferCharacteristic UL is present but not a recognized value.
pub static TransferCharacteristicUnknown: Rule<E> = Rule {
    name: "TransferCharacteristicUnknown",
    category: Category::Video,
    description: "TransferCharacteristic UL is present but not a recognized value.",
    example: Some("<TransferCharacteristic>urn:smpte:ul:060e2b34.04010101.04010101.01010500</TransferCharacteristic>  <!-- UL not in §6.2.2 table -->"),
    editions: &[
        absent(E::V2014),
        absent(E::V2016),
        checked(E::V2020, "6.2.2", Shall),
        checked(E::V2023, "6.2.2", Shall),
        checked(E::V2026, "7.2.2", Shall),
    ],
};

/// CodingEquations UL is present but not a recognized value.
pub static CodingEquationsUnknown: Rule<E> = Rule {
    name: "CodingEquationsUnknown",
    category: Category::Video,
    description: "CodingEquations UL is present but not a recognized value.",
    example: Some("<CodingEquations>urn:smpte:ul:060e2b34.04010101.04010101.02020500</CodingEquations>  <!-- UL not in §6.2.3 table -->"),
    editions: &[
        absent(E::V2014),
        absent(E::V2016),
        checked(E::V2020, "6.2.3", Shall),
        checked(E::V2023, "6.2.3", Shall),
        checked(E::V2026, "7.2.3", Shall),
    ],
};

/// ColorPrimaries UL is present but not a recognized value.
pub static ColorPrimariesUnknown: Rule<E> = Rule {
    name: "ColorPrimariesUnknown",
    category: Category::Video,
    description: "ColorPrimaries UL is present but not a recognized value.",
    example: Some("<ColorPrimaries>urn:smpte:ul:060e2b34.04010101.04010101.03030500</ColorPrimaries>  <!-- UL not in §6.2.4 table -->"),
    editions: &[
        absent(E::V2014),
        absent(E::V2016),
        checked(E::V2020, "6.2.4", Shall),
        checked(E::V2023, "6.2.4", Shall),
        checked(E::V2026, "7.2.4", Shall),
    ],
};

/// Video essence is not JPEG 2000 encoded as required by App2E.
pub static J2KRequired: Rule<E> = Rule {
    name: "J2KRequired",
    category: Category::Encoding,
    description: "Video essence is not JPEG 2000 encoded as required by App2E.",
    example: Some("<PictureCompression>urn:smpte:ul:060e2b34.04010101.04010202.01020500</PictureCompression>  <!-- not a JPEG-2000 UL -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016),
        checked(E::V2020, "6.2.5", Shall),
        checked(E::V2023, "6.2.5", Shall),
        checked(E::V2026, "7.2.5", Shall),
    ],
};

/// AlphaMaxRef value is not permitted.
pub static AlphaMaxRef: Rule<E> = Rule {
    name: "AlphaMaxRef",
    category: Category::Video,
    description: "AlphaMaxRef value is not permitted.",
    example: Some(
        "<AlphaMaxRef>1024</AlphaMaxRef>  <!-- outside permitted depth-derived range -->",
    ),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.3.1", Shall),
        checked(E::V2023, "6.3.1", Shall),
        checked(E::V2026, "7.3.1", Shall),
    ],
};

/// AlphaMinRef value is not permitted.
pub static AlphaMinRef: Rule<E> = Rule {
    name: "AlphaMinRef",
    category: Category::Video,
    description: "AlphaMinRef value is not permitted.",
    example: Some("<AlphaMinRef>-1</AlphaMinRef>  <!-- outside permitted depth-derived range -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.3.1", Shall),
        checked(E::V2023, "6.3.1", Shall),
        checked(E::V2026, "7.3.1", Shall),
    ],
};

/// ComponentMaxRef value is not in the permitted range.
pub static ComponentMaxRef: Rule<E> = Rule {
    name: "ComponentMaxRef",
    category: Category::Video,
    description: "ComponentMaxRef value is not in the permitted range.",
    example: Some("<ComponentMaxRef>9999</ComponentMaxRef>  <!-- beyond (2^ComponentDepth)-1 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.3.1", Shall),
        checked(E::V2023, "6.3.1", Shall),
        checked(E::V2026, "7.3.1", Shall),
    ],
};

/// ComponentMinRef value is not in the permitted range.
pub static ComponentMinRef: Rule<E> = Rule {
    name: "ComponentMinRef",
    category: Category::Video,
    description: "ComponentMinRef value is not in the permitted range.",
    example: Some("<ComponentMinRef>-5</ComponentMinRef>  <!-- must be ≥ 0 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.3.1", Shall),
        checked(E::V2023, "6.3.1", Shall),
        checked(E::V2026, "7.3.1", Shall),
    ],
};

/// Palette is present; palette images are not permitted in App2E.
pub static Palette: Rule<E> = Rule {
    name: "Palette",
    category: Category::Video,
    description: "Palette is present; palette images are not permitted in App2E.",
    example: Some("<Palette>…</Palette>  <!-- palette images forbidden in App2E -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.3.1", Shall),
        checked(E::V2023, "6.3.1", Shall),
        checked(E::V2026, "7.3.1", Shall),
    ],
};

/// PaletteLayout is present; palette layout is not permitted in App2E.
pub static PaletteLayout: Rule<E> = Rule {
    name: "PaletteLayout",
    category: Category::Video,
    description: "PaletteLayout is present; palette layout is not permitted in App2E.",
    example: Some("<PaletteLayout>…</PaletteLayout>  <!-- forbidden in App2E -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.3.1", Shall),
        checked(E::V2023, "6.3.1", Shall),
        checked(E::V2026, "7.3.1", Shall),
    ],
};

/// ScanningDirection value is not in the permitted set.
pub static ScanningDirection: Rule<E> = Rule {
    name: "ScanningDirection",
    category: Category::Video,
    description: "ScanningDirection value is not in the permitted set.",
    example: Some("<ScanningDirection>5</ScanningDirection>  <!-- not in permitted set -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.3.1", Shall),
        checked(E::V2023, "6.3.1", Shall),
        checked(E::V2026, "7.3.1", Shall),
    ],
};

/// AlphaSampleDepth value is not permitted.
pub static AlphaSampleDepth: Rule<E> = Rule {
    name: "AlphaSampleDepth",
    category: Category::Video,
    description: "AlphaSampleDepth value is not permitted.",
    example: Some("<AlphaSampleDepth>7</AlphaSampleDepth>  <!-- not in {8,10,12,16} -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.4.1", Shall),
        checked(E::V2023, "6.4.1", Shall),
        checked(E::V2026, "7.4.1", Shall),
    ],
};

/// ColorSiting value is not in the permitted set.
pub static ColorSiting: Rule<E> = Rule {
    name: "ColorSiting",
    category: Category::Video,
    description: "ColorSiting value is not in the permitted set.",
    example: Some("<ColorSiting>9</ColorSiting>  <!-- not in permitted set -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.4.1", Shall),
        checked(E::V2023, "6.4.1", Shall),
        checked(E::V2026, "7.4.1", Shall),
    ],
};

/// ComponentDepth is missing, or the pixel bit depth is not permitted for the image characteristics.
pub static ComponentDepth: Rule<E> = Rule {
    name: "ComponentDepth",
    category: Category::Video,
    description: "ComponentDepth is missing, or the pixel bit depth is not permitted for the image characteristics.",
    example: Some("<ComponentDepth>9</ComponentDepth>  <!-- not in {8,10,12,16} -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.4.1", Shall),
        checked(E::V2023, "6.4.1", Shall),
        checked(E::V2026, "7.4.1", Shall),
    ],
};

/// HorizontalSubsampling value is not in the permitted set.
pub static HorizontalSubsampling: Rule<E> = Rule {
    name: "HorizontalSubsampling",
    category: Category::Video,
    description: "HorizontalSubsampling value is not in the permitted set.",
    example: Some("<HorizontalSubsampling>3</HorizontalSubsampling>  <!-- not in {1,2,4} -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.4.2", Shall),
        checked(E::V2023, "6.4.2", Shall),
        checked(E::V2026, "7.4.2", Shall),
    ],
};

/// PaddingBits must be zero.
pub static PaddingBits: Rule<E> = Rule {
    name: "PaddingBits",
    category: Category::Video,
    description: "PaddingBits must be zero.",
    example: Some("<PaddingBits>4</PaddingBits>  <!-- must be 0 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.4.1", Shall),
        checked(E::V2023, "6.4.1", Shall),
        checked(E::V2026, "7.4.1", Shall),
    ],
};

/// ReversedByteOrder flag is set; byte reversal is not permitted.
pub static ReversedByteOrder: Rule<E> = Rule {
    name: "ReversedByteOrder",
    category: Category::Video,
    description: "ReversedByteOrder flag is set; byte reversal is not permitted.",
    example: Some("<ReversedByteOrder>true</ReversedByteOrder>  <!-- byte reversal forbidden -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.4.1", Shall),
        checked(E::V2023, "6.4.1", Shall),
        checked(E::V2026, "7.4.1", Shall),
    ],
};

/// VerticalSubsampling is present with a value other than 01h.
pub static VerticalSubsampling: Rule<E> = Rule {
    name: "VerticalSubsampling",
    category: Category::Video,
    description:
        "VerticalSubsampling is present with a value other than 01h (an absent item defaults to 1).",
    example: Some("<VerticalSubsampling>2</VerticalSubsampling>  <!-- shall be 01h -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.4.1", Shall),
        checked(E::V2023, "6.4.1", Shall),
        checked(E::V2026, "7.4.1", Shall),
    ],
};

/// JPEG 2000 codestream coding style is not compliant.
pub static CodingStyle: Rule<E> = Rule {
    name: "CodingStyle",
    category: Category::Encoding,
    description: "JPEG 2000 codestream coding style is not compliant.",
    example: Some(
        "JPEG2000SubDescriptor CodingStyleDefault Scod byte declares non-compliant entropy coding",
    ),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.5.1", Shall),
        checked(E::V2023, "6.5.1", Shall),
        checked(E::V2026, "7.5.1", Shall),
    ],
};

/// JPEG 2000 codestream layout does not meet App2E requirements.
pub static J2CLayout: Rule<E> = Rule {
    name: "J2CLayout",
    category: Category::Encoding,
    description: "JPEG 2000 codestream layout does not meet App2E requirements.",
    example: Some("JPEG2000SubDescriptor declares >1 layer or unsupported precinct sizes"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.5.1", Shall),
        checked(E::V2023, "6.5.1", Shall),
        checked(E::V2026, "7.5.1", Shall),
    ],
};

/// JPEG2000SubDescriptor is absent or incomplete.
pub static Jpeg2000SubDescriptor: Rule<E> = Rule {
    name: "Jpeg2000SubDescriptor",
    category: Category::Encoding,
    description: "JPEG2000SubDescriptor is absent or incomplete.",
    example: Some(
        "<PictureDescriptor>…</PictureDescriptor>  <!-- no JPEG2000SubDescriptor child -->",
    ),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.5.1", Shall).severity(Severity::Warning).reason("Checked on the CPL EssenceDescriptor, where the JPEG 2000 Picture Sub Descriptor is often not mapped; a missing copy is not proof the Track File lacks it."),
        checked(E::V2023, "6.5.1", Shall).severity(Severity::Warning).reason("Checked on the CPL EssenceDescriptor, where the JPEG 2000 Picture Sub Descriptor is often not mapped; a missing copy is not proof the Track File lacks it."),
        checked(E::V2026, "7.5.1", Shall).severity(Severity::Warning).reason("Checked on the CPL EssenceDescriptor, where the JPEG 2000 Picture Sub Descriptor is often not mapped; a missing copy is not proof the Track File lacks it."),
    ],
};

/// JPEG 2000 HT (ISO 15444-15) is not permitted by App2E 2020.
pub static J2KHtNotAllowed: Rule<E> = Rule {
    name: "J2KHtNotAllowed",
    category: Category::Encoding,
    description: "JPEG 2000 HT (ISO 15444-15) is not permitted by App2E 2020.",
    example: Some("JPEG2000SubDescriptor Profile field declares HTJ2K (ISO 15444-15)"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016),
        checked(E::V2020, "5.5.2", Shall)
            .severity(Severity::Warning)
            .reason(SHALL_SUPPORT)
            .interpret(TABLE_READING, None),
        absent(E::V2023).verified(),
        absent(E::V2026).verified(),
    ],
};

/// JPEG 2000 IMF 4K Profile: stored resolution is outside the permitted range.
pub static J2K4KResolution: Rule<E> = Rule {
    name: "J2K4KResolution",
    category: Category::Encoding,
    description: "JPEG 2000 IMF 4K Profile: stored resolution is outside the permitted range.",
    example: Some("<StoredWidth>5000</StoredWidth>  <!-- IMF 4K profile caps width at 4096 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016),
        checked(E::V2020, "5.5.2", Shall)
            .severity(Severity::Warning)
            .reason(SHALL_SUPPORT)
            .interpret(TABLE_READING, None),
        checked(E::V2023, "5.5.2", Shall)
            .severity(Severity::Warning)
            .reason(SHALL_SUPPORT)
            .interpret(TABLE_READING, None),
        checked(E::V2026, "6.5.2", Shall)
            .severity(Severity::Warning)
            .reason(SHALL_SUPPORT)
            .interpret(TABLE_READING, None),
    ],
};

/// JPEG 2000 IMF 2K Profile: stored resolution is outside the permitted range.
pub static J2K2KResolution: Rule<E> = Rule {
    name: "J2K2KResolution",
    category: Category::Encoding,
    description: "JPEG 2000 IMF 2K Profile: stored resolution is outside the permitted range.",
    example: Some("<StoredWidth>2400</StoredWidth>  <!-- IMF 2K profile caps width at 2048 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016),
        checked(E::V2020, "5.5.2", Shall)
            .severity(Severity::Warning)
            .reason(SHALL_SUPPORT)
            .interpret(TABLE_READING, None),
        checked(E::V2023, "5.5.2", Shall)
            .severity(Severity::Warning)
            .reason(SHALL_SUPPORT)
            .interpret(TABLE_READING, None),
        checked(E::V2026, "6.5.2", Shall)
            .severity(Severity::Warning)
            .reason(SHALL_SUPPORT)
            .interpret(TABLE_READING, None),
    ],
};

/// JPEG 2000 Broadcast Contribution Profile: stored resolution is outside the permitted range.
pub static J2KBcpResolution: Rule<E> = Rule {
    name: "J2KBcpResolution",
    category: Category::Encoding,
    description: "JPEG 2000 Broadcast Contribution Profile: stored resolution is outside the permitted range.",
    example: Some("<StoredWidth>4096</StoredWidth> with a Broadcast Contribution profile  <!-- profile column is 1..3840 x 1..2160 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016),
        checked(E::V2020, "5.5.2", Shall).severity(Severity::Warning).reason(SHALL_SUPPORT).interpret(TABLE_READING, None),
        checked(E::V2023, "5.5.2", Shall).severity(Severity::Warning).reason(SHALL_SUPPORT).interpret(TABLE_READING, None),
        checked(E::V2026, "6.5.2", Shall).severity(Severity::Warning).reason(SHALL_SUPPORT).interpret(TABLE_READING, None),
    ],
};

/// The JPEG 2000 profile is not listed in the edition's JPEG 2000 profile table.
pub static J2KProfileNotAllowed: Rule<E> = Rule {
    name: "J2KProfileNotAllowed",
    category: Category::Encoding,
    description: "The Picture Essence Coding label names a JPEG 2000 profile, operating level or sublevel that the edition's JPEG 2000 table does not list: an 8K IMF profile before 2026, a Mainlevel above the column's (2k: 6, 4k: 8, 8k: 10), a lossy IMF profile at Sublevel 0 or a reversible one at another Sublevel, a Broadcast Contribution level the table leaves out, or another JPEG 2000 profile label of the SMPTE Labels register.",
    example: Some("<PictureCompression>urn:smpte:ul:060e2b34.0401010d.04010202.03010403</PictureCompression>  <!-- 8K IMF profile, not in the 2023 table -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016),
        checked(E::V2020, "5.5.2", Shall).severity(Severity::Warning).reason(SHALL_SUPPORT).interpret(TABLE_READING, None),
        checked(E::V2023, "5.5.2", Shall).severity(Severity::Warning).reason(SHALL_SUPPORT).interpret(TABLE_READING, None),
        checked(E::V2026, "6.5.2", Shall).severity(Severity::Warning).reason(SHALL_SUPPORT).interpret(TABLE_READING, None),
    ],
};

/// Image essence characteristics or the JPEG 2000 profile differ within a composition.
pub static HomogeneousImageEssence: Rule<E> = Rule {
    name: "HomogeneousImageEssence",
    category: Category::Video,
    description: "Image essence characteristics or the JPEG 2000 profile differ between the image descriptors of one composition.",
    example: Some(
        "Composition mixes Color1 (BT.709) and Color3 (BT.2020) resources across segments",
    ),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "7.2", Shall).interpret("Compared per image descriptor: frame size, colorimetry, pixel bit depth, frame structure, frame rate (an interlaced SampleRate may be the field rate), sampling, colour components, quantization and the JPEG 2000 profile of Picture Essence Coding; the operating level is not, as the CPL model keeps only the profile. InstanceID, J2K defaults and aspect-ratio spelling are not compared.", None),
        checked(E::V2023, "7.2", Shall).interpret("Compared per image descriptor: frame size, colorimetry, pixel bit depth, frame structure, frame rate (an interlaced SampleRate may be the field rate), sampling, colour components, quantization and the JPEG 2000 profile of Picture Essence Coding; the operating level is not, as the CPL model keeps only the profile. InstanceID, J2K defaults and aspect-ratio spelling are not compared.", None),
        checked(E::V2026, "8.2", Shall).interpret("Compared per image descriptor: frame size, colorimetry, pixel bit depth, frame structure, frame rate (an interlaced SampleRate may be the field rate), sampling, colour components, quantization and the JPEG 2000 profile of Picture Essence Coding; the operating level is not, as the CPL model keeps only the profile. InstanceID, J2K defaults and aspect-ratio spelling are not compared.", None),
    ],
};

/// Segment duration must be an integer multiple of 5 edit units.
pub static SegmentDurationMultiple: Rule<E> = Rule {
    name: "SegmentDurationMultiple",
    category: Category::Timing,
    description: "Segment duration must be an integer multiple of 5 edit units.",
    example: Some(
        "<Resource><SourceDuration>7</SourceDuration></Resource>  <!-- not a multiple of 5 -->",
    ),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "7.4", Shall).interpret("Segment duration per resource is (SourceDuration or IntrinsicDuration - EntryPoint) x RepeatCount.", None),
        checked(E::V2023, "7.4", Shall).interpret("Segment duration per resource is (SourceDuration or IntrinsicDuration - EntryPoint) x RepeatCount.", None),
        checked(E::V2026, "8.3.2", Shall).interpret("Segment duration per resource is (SourceDuration or IntrinsicDuration - EntryPoint) x RepeatCount.", None),
    ],
};

/// J2KExtendedCapabilities shall be present when ISO/IEC 15444-15 (HTJ2K) coding is used, but it is missing.
pub static J2KExtendedCapabilities: Rule<E> = Rule {
    name: "J2KExtendedCapabilities",
    category: Category::Encoding,
    description: "J2KExtendedCapabilities shall be present when ISO/IEC 15444-15 (HTJ2K) coding is used, but it is missing.",
    example: Some("<JPEG2000SubDescriptor><Rsiz>16384</Rsiz>…</JPEG2000SubDescriptor>  <!-- HTJ2K (Rsiz bit 14) but no <J2KExtendedCapabilities> -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        checked(E::V2023, "6.5.1", Shall).interpret("J2KExtendedCapabilities shall be present when HTJ2K (ISO/IEC 15444-15) coding is used.", Some("https://github.com/SMPTE/st2067-21/issues/2")),
        checked(E::V2026, "7.5.1", Shall).interpret("J2KExtendedCapabilities shall be present when HTJ2K (ISO/IEC 15444-15) coding is used.", Some("https://github.com/SMPTE/st2067-21/issues/2")),
    ],
};

/// HTJ2K irreversible (APP2.HT.IRV) codestream: the MAGB_P set signalled in Ccap15 allows parameter B above 31. APP2.HT.REV is not checked: Table H.1 gives its B as a value calculated per Table H.2, not a limit (SMPTE st2067-21 issue 7, open for REV).
pub static HtIrvParameterBMax: Rule<E> = Rule {
    name: "HtIrvParameterBMax",
    category: Category::Encoding,
    description: "HTJ2K irreversible (APP2.HT.IRV) codestream: the MAGB_P set signalled in Ccap15 allows parameter B above 31. APP2.HT.REV is not checked: Table H.1 gives its B as a value calculated per Table H.2, not a limit (SMPTE st2067-21 issue 7, open for REV).",
    example: Some("<J2KExtendedCapabilities><Pcap>131072</Pcap><Ccapi><UInt16>53</UInt16></Ccapi></J2KExtendedCapabilities>  <!-- HTIRV, MAGB_P 21: B = 35 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        absent(E::V2023).verified(),
        checked(E::V2026, "H", Shall).interpret("Table values are maxima; B shall not exceed 31.", Some("https://github.com/SMPTE/st2067-21/issues/7")),
    ],
};

/// HTJ2K irreversible (APP2.HT.IRV) codestream: the MAGB_P set signalled in Ccap15 allows parameter B above the recommended value for its bit depth and multiple component transform.
pub static HtIrvParameterBRecommended: Rule<E> = Rule {
    name: "HtIrvParameterBRecommended",
    category: Category::Encoding,
    description: "HTJ2K irreversible (APP2.HT.IRV) codestream: the MAGB_P set signalled in Ccap15 allows parameter B above the recommended value for its bit depth and multiple component transform.",
    example: Some("<Ssiz>9</Ssiz> … <Ccapi><UInt16>36</UInt16></Ccapi>  <!-- 10-bit HTIRV, MAGB_P 4: B = 12, table value 11 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        absent(E::V2023).verified(),
        checked(E::V2026, "H", Should).interpret("APP2.HT.IRV: parameter B (from the Ccap15 MAGB_P set) should not exceed the Table H.3 value for the bit depth and multiple component transform; the values are maxima, not exact values.", Some("https://github.com/SMPTE/st2067-21/issues/7")),
    ],
};

/// JPEG 2000 IMF 8K Profile: stored resolution is outside the permitted range.
pub static J2K8KResolution: Rule<E> = Rule {
    name: "J2K8KResolution",
    category: Category::Encoding,
    description: "JPEG 2000 IMF 8K Profile: stored resolution is outside the permitted range.",
    example: Some("<StoredWidth>3840</StoredWidth> with an 8K IMF profile  <!-- profile column is 4097..8192 x 1..6224 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        absent(E::V2023).verified(),
        checked(E::V2026, "6.5.2", Shall).severity(Severity::Warning).reason(SHALL_SUPPORT).interpret(TABLE_READING, None),
    ],
};

/// Black Ref Level, White Ref Level or Color Range is absent from a CDCI descriptor.
pub static RefLevelMissing: Rule<E> = Rule {
    name: "RefLevelMissing",
    category: Category::Video,
    description:
        "Black Ref Level, White Ref Level or Color Range is absent from a CDCI descriptor.",
    example: Some("<CDCIDescriptor>…</CDCIDescriptor>  <!-- no <BlackRefLevel> child -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.4.1", Shall),
        checked(E::V2023, "6.4.1", Shall),
        checked(E::V2026, "7.4.1", Shall),
    ],
};

/// DisplayF2Offset is absent where the edition requires it.
pub static DisplayF2Offset: Rule<E> = Rule {
    name: "DisplayF2Offset",
    category: Category::Video,
    description: "DisplayF2Offset is absent where the edition requires it (2020: always; 2023 and 2026: interlaced structure).",
    example: Some("<FrameLayout>SeparateFields</FrameLayout>  <!-- and no <DisplayF2Offset> -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1", Shall),
        checked(E::V2023, "6.2.1", Shall),
        checked(E::V2026, "7.2.1.1", Shall),
    ],
};

/// J2CLayout value does not match the sampling and pixel bit depth.
pub static J2CLayoutValue: Rule<E> = Rule {
    name: "J2CLayoutValue",
    category: Category::Encoding,
    description: "J2CLayout is not { 'R', x, 'G', x, 'B', x, 0, ... } (R'G'B') or { 'Y', x, 'U', x, 'V', x, 0, ... } (Y'C'BC'R), where x is the pixel bit depth.",
    example: Some("<RGBAComponent><Code>CompRed</Code><ComponentSize>8</ComponentSize></RGBAComponent>  <!-- 12-bit image -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.5.2", Shall),
        checked(E::V2023, "6.5.2", Shall),
        checked(E::V2026, "7.5.2", Shall),
    ],
};

/// Picture Essence Coding does not identify a JPEG 2000 profile and level, or is not the HT-J2K label.
pub static PictureEssenceCoding: Rule<E> = Rule {
    name: "PictureEssenceCoding",
    category: Category::Encoding,
    description: "Picture Essence Coding is a JPEG 2000 node label that identifies no profile and operating level, or (2023, 2026) an HT-J2K label other than 06.0E.2B.34.04.01.01.0D.04.01.02.02.03.01.08.01.",
    example: Some("<PictureCompression>urn:smpte:ul:060e2b34.04010107.04010202.03010100</PictureCompression>  <!-- JPEG 2000 node label -->"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "6.1.4", Shall).interpret("2016 has the same SHALL as later editions; only the JPEG 2000 node labels (03010100, 03010800), which name no profile or level, are reported. Whether another JPEG 2000 label names a profile and operating level of Section 5.3, and the one the codestream uses, is not checked: the profiles are those of ISO/IEC 15444-1:2004/Amd 7, folded into ITU-T T.800 (11/2015), and imferno reads that text for 2020 and later only. Such a label is JPEG 2000 and is not reported as another coding.", None),
        checked(E::V2020, "6.2.5", Shall),
        checked(E::V2023, "6.2.5", Shall),
        checked(E::V2026, "7.2.5", Shall),
    ],
};

/// HT-J2K codestream parameters carried by the JPEG 2000 sub-descriptor break the HT-J2K constraints table.
pub static HtCodestreamConstraints: Rule<E> = Rule {
    name: "HtCodestreamConstraints",
    category: Category::Encoding,
    description: "HT-J2K codestream parameters (Rsiz, CAP, SIZ, COD, COC), as the JPEG 2000 sub-descriptor of the CPL carries them or as the main header of the codestream has them, break the HT-J2K constraints table (2023 Table I.1, 2026 Table H.1).",
    example: Some("<Csiz>5</Csiz>  <!-- Csiz <= 4 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        checked(E::V2023, "I", Shall).interpret("Checked on the JPEG 2000 sub-descriptor of the CPL, and on the main header of the codestream of every frame of each Image Track File the CPL's Main Image Virtual Track plays, reported once per Track File at the first frame that breaks a row, with how many do (an encrypted Track File is read where its frames are plaintext: no cipher, or a Plaintext Offset equal to the Source Length; a frame not read is named in IMFERNO:Mxf/CodestreamNotChecked or IMFERNO:Package/EncryptedEssenceNotChecked). In the codestream the COC marker segments are held to the same table rows as COD (the same decomposition levels and code-block size for all components, code-block style, transform and precincts), and an RGN marker breaks the RGNFREE set; a main header without a CAP marker segment breaks the Capabilities row (Pcap15 = 1) and the Codestream row (ISO/IEC 15444-15:2019 A.3.1: \"The CAP marker segment shall be present.\"), as the sub-descriptor without J2KExtendedCapabilities has J2KExtendedCapabilities. The PPM, TLM and POC markers and the tile-parts have rules of their own. Sub-sampling \"XRsiz = 2 for i = {2,3}\": i counts from one, so i = 2, 3 are C'B and C'R. The component ordering table (§5.5.3 Table 7) numbers the components from zero (Y' or R' 0, C'B 1, C'R 2); counted from zero, i = 2 would be C'R and i = 3 a component that three-component Y'C'BC'R does not have, which gives no usable layout. A layout only the from-zero reading would accept is reported. Precinct size PPx = PPy = 7 for the NLLL band is required as written: the table also requires the LOCAL codestream set, which ITU-T T.814 8.6 defines with PPx + PPy <= 14 at the lowest resolution level (Annex I NOTE 4).", None),
        checked(E::V2026, "H", Shall).interpret("Checked on the JPEG 2000 sub-descriptor of the CPL, and on the main header of the codestream of every frame of each Image Track File the CPL's Main Image Virtual Track plays, reported once per Track File at the first frame that breaks a row, with how many do (an encrypted Track File is read where its frames are plaintext: no cipher, or a Plaintext Offset equal to the Source Length; a frame not read is named in IMFERNO:Mxf/CodestreamNotChecked or IMFERNO:Package/EncryptedEssenceNotChecked). In the codestream the COC marker segments are held to the same table rows as COD (the same decomposition levels and code-block size for all components, code-block style, transform and precincts), and an RGN marker breaks the RGNFREE set; a main header without a CAP marker segment breaks the Capabilities row (Pcap15 = 1) and the Codestream row (ISO/IEC 15444-15:2019 A.3.1: \"The CAP marker segment shall be present.\"), as the sub-descriptor without J2KExtendedCapabilities has J2KExtendedCapabilities. The PPM, TLM and POC markers and the tile-parts have rules of their own. Sub-sampling \"XRsiz = 2 for i = {2,3}\": i counts from one, so i = 2, 3 are C'B and C'R. The component ordering table (§6.5.3 Table 6) numbers the components from zero (Y' or R' 0, C'B 1, C'R 2); counted from zero, i = 2 would be C'R and i = 3 a component that three-component Y'C'BC'R does not have, which gives no usable layout. A layout only the from-zero reading would accept is reported. Precinct size PPx = PPy = 7 for the NLLL band is required as written: the table also requires the LOCAL codestream set, which ITU-T T.814 8.6 defines with PPx + PPy <= 14 at the lowest resolution level (Annex H NOTE 4).", None),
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

/// The value of a frame-wrapped picture element is not one JPEG 2000 codestream.
pub static FrameNotOneCodestream: Rule<E> = Rule {
    name: "FrameNotOneCodestream",
    category: Category::Encoding,
    description: "A picture element of an Image Track File is not one JPEG 2000 codestream: it does not start with SOC, its main header or tile-parts cannot be followed to an EOC marker, it has no tile-part, or bytes follow that EOC.",
    example: Some("picture element: SOC … EOC, then 3 more bytes"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "5.5.1", Shall).verified().interpret(every_frame!("Each frame (progressive) or field (interlaced) is one codestream, which the ST 422 wrapping these editions require (P1, or I1: one field per element) puts in one picture element: the element value is read as one codestream from SOC to EOC, following the tile-parts by their Psot."), None),
        checked(E::V2023, "5.5.1", Shall).verified().interpret(every_frame!("Each frame (progressive) or field (interlaced) is one codestream, which the ST 422 wrapping these editions require (P1, or I1: one field per element) puts in one picture element: the element value is read as one codestream from SOC to EOC, following the tile-parts by their Psot."), None),
        checked(E::V2026, "6.5.1", Shall).verified().interpret(every_frame!("Each frame (progressive) or field (interlaced) is one codestream, which the ST 422 wrapping these editions require (P1, or I1: one field per element) puts in one picture element: the element value is read as one codestream from SOC to EOC, following the tile-parts by their Psot."), None),
    ],
};

/// The JPEG 2000 sub-descriptor of the Track File does not carry the codestream's values.
pub static CodestreamSubDescriptorMismatch: Rule<E> = Rule {
    name: "CodestreamSubDescriptorMismatch",
    category: Category::Encoding,
    description: "An item of the JPEG 2000 Picture Sub Descriptor in the Track File header (Rsiz, Xsiz to YTOsiz, Csiz, PictureComponentSizing, CodingStyleDefault, QuantizationDefault, J2KExtendedCapabilities) differs from the value in the main header of the codestream.",
    example: Some("<Rsiz>1283</Rsiz>  <!-- the codestream's SIZ has Rsiz 0507h (1287) -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.1.1", Shall).verified().interpret(every_frame!("Image Track Files conform to ST 422, whose sub-descriptor (ST 422:2014 8.2) holds the values of the codestream's main header: each item present is compared with the SIZ, COD, QCD and CAP marker segments. An item that is absent is not compared."), None),
        checked(E::V2023, "6.1.1", Shall).verified().interpret(every_frame!("Image Track Files conform to ST 422:2019, whose sub-descriptor (8.2) holds the values of the codestream's main header: each item present is compared with the SIZ, COD, QCD and CAP marker segments. An item that is absent is not compared."), None),
        checked(E::V2026, "7.1.2", Shall).verified().interpret(every_frame!("Image Track Files conform to ST 422:2019, whose sub-descriptor (8.2) holds the values of the codestream's main header: each item present is compared with the SIZ, COD, QCD and CAP marker segments. An item that is absent is not compared."), None),
    ],
};

/// ComponentDepth is not the pixel bit depth of the codestream.
pub static ComponentDepthValue: Rule<E> = Rule {
    name: "ComponentDepthValue",
    category: Category::Video,
    description: "The ComponentDepth of the CDCI descriptor in the Track File header is not the bit depth of the codestream's components (Ssiz + 1).",
    example: Some("<ComponentDepth>10</ComponentDepth>  <!-- the codestream's SIZ has Ssiz 11: 12 bits -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.4.1", Shall).verified().interpret(every_frame!("The pixel bit depth used is that of the codestream's components (low 7 bits of Ssiz, plus one); each component is compared."), None),
        checked(E::V2023, "6.4.1", Shall).verified().interpret(every_frame!("The pixel bit depth used is that of the codestream's components (low 7 bits of Ssiz, plus one); each component is compared."), None),
        checked(E::V2026, "7.4.1", Shall).verified().interpret(every_frame!("The pixel bit depth used is that of the codestream's components (low 7 bits of Ssiz, plus one); each component is compared."), None),
    ],
};

/// How the wrapping rules read the wrapping mode, per edition.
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

/// Progressive image essence whose essence container label is not P1.
pub static WrappingNotP1: Rule<E> = Rule {
    name: "WrappingNotP1",
    category: Category::Encoding,
    description: "The picture is progressive (FrameLayout FullFrame), but the essence container label of the Image Track File does not name ST 422 wrapping mode P1 (frame-wrapped): it names FU, Cn, I1, I2 or F1.",
    example: Some("<FrameLayout>FullFrame</FrameLayout><ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0d010301.020c0100</ContainerFormat>  <!-- FU, not P1 (…020c0600) -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.1.1", Shall).verified().interpret(wrapping!("ST 422:2014", "ST 422:2014 §5.3, the edition this one cites, says progressive-scanned frames are labelled P1 and prohibits the FU label, so an FU label is reported too."), None),
        checked(E::V2023, "6.1.1", Shall).verified().interpret(wrapping!("ST 422:2019", "ST 422:2019 §5.5, the edition this one cites, says progressive-scanned frames are labelled P1 and prohibits the FU label, so an FU label is reported too."), None),
        checked(E::V2026, "7.1.2", Shall).verified().interpret(wrapping!("ST 422:2019", "ST 422:2019 §5.5, the edition this one cites, says progressive-scanned frames are labelled P1 and prohibits the FU label, so an FU label is reported too."), None),
    ],
};

/// Interlaced image essence that is not wrapped in mode I1.
pub static WrappingNotI1: Rule<E> = Rule {
    name: "WrappingNotI1",
    category: Category::Encoding,
    description: "The picture is interlaced (FrameLayout SeparateFields), but the essence container label of the Image Track File does not name ST 422 wrapping mode I1 (one field per KLV element), or the key of its first picture element counts its elements one per picture element, not two.",
    example: Some("<FrameLayout>SeparateFields</FrameLayout><ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600</ContainerFormat>  <!-- P1, not I1 (…020c0300) -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.1.1", Shall).verified().interpret(wrapping!("ST 422:2014", "With an I1 label, the Essence Element Count (byte 14) of the key of the first picture element is checked to be even: ST 422:2014 §6.1.3 counts two elements for each picture element in I1. The key is not read for encrypted essence, whose elements are encrypted triplets."), None),
        checked(E::V2023, "6.1.1", Shall).verified().interpret(wrapping!("ST 422:2019", "With an I1 label, the Essence Element Count (byte 14) of the key of the first picture element is checked to be even: ST 422:2019 §6.1.1.3 counts two elements for each picture element in I1. The key is not read for encrypted essence, whose elements are encrypted triplets."), None),
        checked(E::V2026, "7.1.2", Shall).verified().interpret(wrapping!("ST 422:2019", "With an I1 label, the Essence Element Count (byte 14) of the key of the first picture element is checked to be even: ST 422:2019 §6.1.1.3 counts two elements for each picture element in I1. The key is not read for encrypted essence, whose elements are encrypted triplets."), None),
    ],
};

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

/// The picture element numbers of ST 422.
pub static PictureElementNumber: Rule<E> = Rule {
    name: "PictureElementNumber",
    category: Category::Encoding,
    description: "The Essence Element Number (key byte 16) of a JPEG 2000 picture element of the Image Track File is above 7Fh, or the picture elements carry more different numbers than the Essence Element Count (key byte 14) leaves room for, so a number does not stay the same throughout the container.",
    example: Some("picture element keys …15010801 then …15010802  <!-- one picture element, two numbers -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.1.1", Shall).verified().interpret(element_number!("ST 422:2014 §6.1.3"), None),
        checked(E::V2023, "6.1.1", Shall).verified().interpret(element_number!("ST 422:2019 §6.1.1.3"), None),
        checked(E::V2026, "7.1.2", Shall).verified().interpret(element_number!("ST 422:2019 §6.1.1.3"), None),
    ],
};

/// The Track File header has no JPEG 2000 Picture Sub Descriptor.
pub static Jpeg2000SubDescriptorMissing: Rule<E> = Rule {
    name: "Jpeg2000SubDescriptorMissing",
    category: Category::Encoding,
    description: "The File Descriptor of the Image Track File's Top-Level File Package has no JPEG 2000 Picture Sub Descriptor among its SubDescriptors. (Jpeg2000SubDescriptor checks the CPL's copy of the descriptor.)",
    example: Some("CDCIDescriptor with SubDescriptors: (empty)  <!-- PictureCompression is a JPEG 2000 label -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.5.1", Shall).verified().interpret("Checked in the header metadata of each Image Track File the CPL's Main Image Virtual Track plays whose File Descriptor imferno reads as JPEG 2000 (a JPEG 2000 Picture Essence Coding label, or a JPEG 2000 sub-descriptor), also when imferno does not read its frames and when the essence is encrypted (ST 429-6 leaves the header metadata in the clear).", None),
        checked(E::V2023, "6.5.1", Shall).verified().interpret("Checked in the header metadata of each Image Track File the CPL's Main Image Virtual Track plays whose File Descriptor imferno reads as JPEG 2000 (a JPEG 2000 Picture Essence Coding label, or a JPEG 2000 sub-descriptor), also when imferno does not read its frames and when the essence is encrypted (ST 429-6 leaves the header metadata in the clear).", None),
        checked(E::V2026, "7.5.1", Shall).verified().interpret("Checked in the header metadata of each Image Track File the CPL's Main Image Virtual Track plays whose File Descriptor imferno reads as JPEG 2000 (a JPEG 2000 Picture Essence Coding label, or a JPEG 2000 sub-descriptor), also when imferno does not read its frames and when the essence is encrypted (ST 429-6 leaves the header metadata in the clear).", None),
    ],
};

/// The Track File's picture descriptor is neither CDCI nor RGBA.
pub static DescriptorNotCdciOrRgba: Rule<E> = Rule {
    name: "DescriptorNotCdciOrRgba",
    category: Category::Video,
    description: "The File Descriptor of the Image Track File's Top-Level File Package is neither a CDCI Picture Essence Descriptor (Y'C'BC'R) nor an RGBA Picture Essence Descriptor (R'G'B'), for example a Generic Picture Essence Descriptor.",
    example: Some("GenericPictureEssenceDescriptor with a JPEG2000SubDescriptor  <!-- the File Descriptor of the Top-Level File Package -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.1.1", Shall).verified().interpret("Checked on the class of the File Descriptor of the Top-Level File Package of each Image Track File the CPL's Main Image Virtual Track plays whose File Descriptor imferno reads as JPEG 2000 (a JPEG 2000 Picture Essence Coding label, or a JPEG 2000 sub-descriptor), also when the essence is encrypted, and on the CPL's copy of it (ST 2067-2 §6.8), the EssenceDescriptor each MainImageSequence Resource (or stereoscopic eye) names in SourceEncoding: it is a CDCIDescriptor or an RGBADescriptor (a Multiple Descriptor around one of them, in the Track File, is read as that one). Which of the two the colour components call for is checked as far as the files show it (RgbaDescriptorSubsampled, J2CLayoutValue); whether the pixel values of a 4:4:4 image are R'G'B' or Y'C'BC'R is not recorded in the files and is not checked.", None),
        checked(E::V2023, "6.1.1", Shall).verified().interpret("Checked on the class of the File Descriptor of the Top-Level File Package of each Image Track File the CPL's Main Image Virtual Track plays whose File Descriptor imferno reads as JPEG 2000 (a JPEG 2000 Picture Essence Coding label, or a JPEG 2000 sub-descriptor), also when the essence is encrypted, and on the CPL's copy of it (ST 2067-2 §6.8), the EssenceDescriptor each MainImageSequence Resource (or stereoscopic eye) names in SourceEncoding: it is a CDCIDescriptor or an RGBADescriptor (a Multiple Descriptor around one of them, in the Track File, is read as that one). Which of the two the colour components call for is checked as far as the files show it (RgbaDescriptorSubsampled, J2CLayoutValue); whether the pixel values of a 4:4:4 image are R'G'B' or Y'C'BC'R is not recorded in the files and is not checked.", None),
        checked(E::V2026, "7.1.2", Shall).verified().interpret("Checked on the class of the File Descriptor of the Top-Level File Package of each Image Track File the CPL's Main Image Virtual Track plays whose File Descriptor imferno reads as JPEG 2000 (a JPEG 2000 Picture Essence Coding label, or a JPEG 2000 sub-descriptor), also when the essence is encrypted, and on the CPL's copy of it (ST 2067-2 §6.8), the EssenceDescriptor each MainImageSequence Resource (or stereoscopic eye) names in SourceEncoding: it is a CDCIDescriptor or an RGBADescriptor (a Multiple Descriptor around one of them, in the Track File, is read as that one). Which of the two the colour components call for is checked as far as the files show it (RgbaDescriptorSubsampled, J2CLayoutValue); whether the pixel values of a 4:4:4 image are R'G'B' or Y'C'BC'R is not recorded in the files and is not checked.", None),
    ],
};

/// A 4:4:4 picture whose codestream sub-samples a component.
pub static Sampling444: Rule<E> = Rule {
    name: "Sampling444",
    category: Category::Video,
    description: "The CDCI descriptor of the Image Track File gives 4:4:4 sampling (HorizontalSubsampling 1), but a component of the codestream is sub-sampled: its XRsiz or YRsiz is not 1.",
    example: Some("<HorizontalSubsampling>1</HorizontalSubsampling>  <!-- the codestream's SIZ has (XRsiz, YRsiz) (1, 1) (2, 1) (2, 1) -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "5.2.2.8", Shall).verified().interpret(every_frame!("A component sampled once at each pixel has XRsiz = YRsiz = 1 in SIZ (ISO/IEC 15444-1 A.5.1). Applies to a CDCI descriptor with HorizontalSubsampling 1 (§6.4.2: 01h for 4:4:4). An RGBA descriptor over sub-sampled components is reported as RgbaDescriptorSubsampled."), None),
        checked(E::V2023, "5.2.2.8", Shall).verified().interpret(every_frame!("A component sampled once at each pixel has XRsiz = YRsiz = 1 in SIZ (ISO/IEC 15444-1 A.5.1). Applies to a CDCI descriptor with HorizontalSubsampling 1 (§6.4.2: 01h for 4:4:4). An RGBA descriptor over sub-sampled components is reported as RgbaDescriptorSubsampled."), None),
        checked(E::V2026, "6.2.3.8", Shall).verified().interpret(every_frame!("A component sampled once at each pixel has XRsiz = YRsiz = 1 in SIZ (ISO/IEC 15444-1 A.5.1). Applies to a CDCI descriptor with HorizontalSubsampling 1 (§7.4.2: 01h for 4:4:4). An RGBA descriptor over sub-sampled components is reported as RgbaDescriptorSubsampled."), None),
    ],
};

/// A 4:2:2 picture whose codestream is not sampled 4:2:2 with co-sited colour difference samples.
pub static Sampling422: Rule<E> = Rule {
    name: "Sampling422",
    category: Category::Video,
    description: "The CDCI descriptor of the Image Track File gives 4:2:2 sampling (HorizontalSubsampling 2), but the codestream does not have one component at every pixel and the others halved horizontally (XRsiz 2, YRsiz 1), or its XOsiz is odd, which puts the colour difference samples on odd-numbered Y' samples.",
    example: Some("<HorizontalSubsampling>2</HorizontalSubsampling>  <!-- the codestream's SIZ has (XRsiz, YRsiz) (1, 1) (1, 1) (1, 1) -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "5.2.2.8", Shall).verified().interpret(every_frame!("Applies to a CDCI descriptor with HorizontalSubsampling 2 (§6.4.2: 02h for 4:2:2). In SIZ (ISO/IEC 15444-1 A.5.1, B.2) one component has XRsiz = YRsiz = 1 (Y') and every other XRsiz = 2, YRsiz = 1 (C'B, C'R). A component with XRsiz 2 has its samples at the even columns of the reference grid; the Y' samples are numbered from XOsiz, so they fall on the even-numbered Y' samples only when XOsiz is even. Which component is Y' is ComponentOrder."), None),
        checked(E::V2023, "5.2.2.8", Shall).verified().interpret(every_frame!("Applies to a CDCI descriptor with HorizontalSubsampling 2 (§6.4.2: 02h for 4:2:2). In SIZ (ISO/IEC 15444-1 A.5.1, B.2) one component has XRsiz = YRsiz = 1 (Y') and every other XRsiz = 2, YRsiz = 1 (C'B, C'R). A component with XRsiz 2 has its samples at the even columns of the reference grid; the Y' samples are numbered from XOsiz, so they fall on the even-numbered Y' samples only when XOsiz is even. Which component is Y' is ComponentOrder."), None),
        checked(E::V2026, "6.2.3.8", Shall).verified().interpret(every_frame!("Applies to a CDCI descriptor with HorizontalSubsampling 2 (§7.4.2: 02h for 4:2:2). In SIZ (ISO/IEC 15444-1 A.5.1, B.2) one component has XRsiz = YRsiz = 1 (Y') and every other XRsiz = 2, YRsiz = 1 (C'B, C'R). A component with XRsiz 2 has its samples at the even columns of the reference grid; the Y' samples are numbered from XOsiz, so they fall on the even-numbered Y' samples only when XOsiz is even. Which component is Y' is ComponentOrder."), None),
    ],
};

/// The full-resolution component of a sub-sampled codestream is not component 0.
pub static ComponentOrder: Rule<E> = Rule {
    name: "ComponentOrder",
    category: Category::Encoding,
    description: "The codestream's components are sampled differently (Y'C'BC'R 4:2:2), but component 0 is not the one sampled at every pixel: the component ordering table puts Y' at index 0, before C'B and C'R.",
    example: Some("SIZ (XRsiz, YRsiz): (2, 1) (1, 1) (2, 1)  <!-- Y' is component 1 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "5.5.3", Shall).verified().interpret(every_frame!("Table 7. In a codestream whose components do not all have the same XRsiz and YRsiz, Y' is the component sampled at every pixel (§5.2.2.8), so component 0 has the smallest XRsiz and YRsiz. Not checked, as nothing in the files tells it: which component holds which colour when all are sampled alike (R'G'B', or Y'C'BC'R 4:4:4), and whether C'B comes before C'R. SIZ gives only bit depth and sub-sampling per component (ISO/IEC 15444-1 A.5.1), and an MXF picture element carries no JP2 channel definition box."), None),
        checked(E::V2023, "5.5.3", Shall).verified().interpret(every_frame!("Table 7. In a codestream whose components do not all have the same XRsiz and YRsiz, Y' is the component sampled at every pixel (§5.2.2.8), so component 0 has the smallest XRsiz and YRsiz. Not checked, as nothing in the files tells it: which component holds which colour when all are sampled alike (R'G'B', or Y'C'BC'R 4:4:4), and whether C'B comes before C'R. SIZ gives only bit depth and sub-sampling per component (ISO/IEC 15444-1 A.5.1), and an MXF picture element carries no JP2 channel definition box."), None),
        checked(E::V2026, "6.5.3", Shall).verified().interpret(every_frame!("Table 6. In a codestream whose components do not all have the same XRsiz and YRsiz, Y' is the component sampled at every pixel (§6.2.3.8), so component 0 has the smallest XRsiz and YRsiz. Not checked, as nothing in the files tells it: which component holds which colour when all are sampled alike (R'G'B', or Y'C'BC'R 4:4:4), and whether C'B comes before C'R. SIZ gives only bit depth and sub-sampling per component (ISO/IEC 15444-1 A.5.1), and an MXF picture element carries no JP2 channel definition box."), None),
    ],
};

/// An RGBA descriptor over a codestream with sub-sampled components.
pub static RgbaDescriptorSubsampled: Rule<E> = Rule {
    name: "RgbaDescriptorSubsampled",
    category: Category::Video,
    description: "The Image Track File has an RGBA descriptor (R'G'B'), but a component of its codestream is sub-sampled (XRsiz or YRsiz not 1). Only Y'C'BC'R is sub-sampled (4:2:2), and Y'C'BC'R images have a CDCI descriptor.",
    example: Some("RGBADescriptor; the codestream's SIZ has (XRsiz, YRsiz) (1, 1) (2, 1) (2, 1)"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.1.1", Shall).verified().interpret(every_frame!("R'G'B' components are sampled 4:4:4 (§5.2 Table 3, §5.2.2.8): every component at every pixel, XRsiz = YRsiz = 1 in SIZ. A sub-sampled component makes the image Y'C'BC'R 4:2:2, which takes a CDCI descriptor. That the J2CLayout codes (R, G, B or Y, U, V) agree with the descriptor class is J2CLayoutValue. Whether the pixel values of a 4:4:4 image are R'G'B' or Y'C'BC'R is not recorded in the files and is not checked."), None),
        checked(E::V2023, "6.1.1", Shall).verified().interpret(every_frame!("R'G'B' components are sampled 4:4:4 (§5.2 Table 3, §5.2.2.8): every component at every pixel, XRsiz = YRsiz = 1 in SIZ. A sub-sampled component makes the image Y'C'BC'R 4:2:2, which takes a CDCI descriptor. That the J2CLayout codes (R, G, B or Y, U, V) agree with the descriptor class is J2CLayoutValue. Whether the pixel values of a 4:4:4 image are R'G'B' or Y'C'BC'R is not recorded in the files and is not checked."), None),
        checked(E::V2026, "7.1.2", Shall).verified().interpret(every_frame!("R'G'B' components are sampled 4:4:4 (§6.2 Table 2, §6.2.3.8): every component at every pixel, XRsiz = YRsiz = 1 in SIZ. A sub-sampled component makes the image Y'C'BC'R 4:2:2, which takes a CDCI descriptor. That the J2CLayout codes (R, G, B or Y, U, V) agree with the descriptor class is J2CLayoutValue. Whether the pixel values of a 4:4:4 image are R'G'B' or Y'C'BC'R is not recorded in the files and is not checked."), None),
    ],
};

/// HT-J2K codestream without a TLM marker.
pub static HtTlmMissing: Rule<E> = Rule {
    name: "HtTlmMissing",
    category: Category::Encoding,
    description: "The HT-J2K codestream has no TLM marker segment in its main header (2023 Table I.1, 2026 Table H.1).",
    example: Some("main header: SIZ CAP COD QCD  <!-- no TLM -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        checked(E::V2023, "I", Shall).verified().interpret(every_frame!("Applies to an HT-J2K codestream: Rsiz bit 14 set."), None),
        checked(E::V2026, "H", Shall).verified().interpret(every_frame!("Applies to an HT-J2K codestream: Rsiz bit 14 set."), None),
    ],
};

/// HT-J2K codestream with a POC marker.
pub static HtPocPresent: Rule<E> = Rule {
    name: "HtPocPresent",
    category: Category::Encoding,
    description: "The HT-J2K codestream has a POC marker segment, in its main header or a tile-part header (2023 Table I.1, 2026 Table H.1).",
    example: Some("main header: SIZ CAP COD QCD POC TLM"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        checked(E::V2023, "I", Shall).verified().interpret(every_frame!("Applies to an HT-J2K codestream: Rsiz bit 14 set."), None),
        checked(E::V2026, "H", Shall).verified().interpret(every_frame!("Applies to an HT-J2K codestream: Rsiz bit 14 set."), None),
    ],
};

/// HT-J2K codestream with a PPM marker.
pub static HtPpmPresent: Rule<E> = Rule {
    name: "HtPpmPresent",
    category: Category::Encoding,
    description: "The HT-J2K codestream has a PPM marker segment in its main header (2023 Table I.1, 2026 Table H.1).",
    example: Some("main header: SIZ CAP COD QCD TLM PPM"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        checked(E::V2023, "I", Shall).verified().interpret(every_frame!("Applies to an HT-J2K codestream: Rsiz bit 14 set."), None),
        checked(E::V2026, "H", Shall).verified().interpret(every_frame!("Applies to an HT-J2K codestream: Rsiz bit 14 set."), None),
    ],
};

/// HT-J2K codestream divided into the wrong number of tile-parts.
pub static HtTileParts: Rule<E> = Rule {
    name: "HtTileParts",
    category: Category::Encoding,
    description: "The HT-J2K codestream does not have the tile-parts its progression order requires: one per resolution (number of decomposition levels plus one) for LRCP, RLCP and RPCL, one per component for CPRL (2023 Table I.1); one per resolution (2026 Table H.1).",
    example: Some("RPCL, 6 decomposition levels, 1 tile-part  <!-- 7 required -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        checked(E::V2023, "I", Shall).verified().interpret(every_frame!("Applies to an HT-J2K codestream: Rsiz bit 14 set. The tile-parts of the one tile are counted; the number of decomposition levels is that of COD. Whether each tile-part holds exactly one resolution or component is not checked (that needs the packets). PCRL (one tile-part per position, at the precinct rows of the top resolution) is not checked."), None),
        checked(E::V2026, "H", Shall).verified().interpret(every_frame!("Applies to an HT-J2K codestream: Rsiz bit 14 set. The tile-parts of the one tile are counted; the number of decomposition levels is that of COD. Whether each tile-part holds exactly one resolution is not checked (that needs the packets)."), None),
    ],
};

/// The MAGB_P of Ccap15 signals a parameter B above the value of the table.
pub static HtParameterBAboveTable: Rule<E> = Rule {
    name: "HtParameterBAboveTable",
    category: Category::Encoding,
    description: "The MAGB_P set of the HT-J2K codestream's Ccap15 gives a parameter B above the value the table gives for its bit depth, multiple component transform and (reversible) number of decomposition levels: 2023 Tables I.2 (APP2.HT.REV) and I.3 (APP2.HT.IRV), 2026 Table H.2 (APP2.HT.REV).",
    example: Some("APP2.HT.IRV, Ssiz 9, SGcod.C 1, Ccap15 0024h: MAGB_P 4, B = 12  <!-- Table I.3 gives 11 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        checked(E::V2023, "I", Shall).verified().interpret(every_frame!("Ccap15 bit 5 picks the table: zero Table I.2 (APP2.HT.REV), one Table I.3 (APP2.HT.IRV); a COD transform that does not match it (5-3 for REV, 9-7 for IRV) is reported as HtCodestreamConstraints. The table row of Ssiz (7, 9, 11 or 15, the same for all components) gives B; MAGB_P (bits 0-4 of Ccap15) gives B as ITU-T T.814 A.3.7 says. A B above the table value is reported: that breaks both readings of \"MAGB_P per parameter B calculated according to\" the table, the exact value the text gives and the maximum an open interpretation question asks for. Another Ssiz has no row and is not checked."), None),
        checked(E::V2026, "H", Shall).verified().interpret(every_frame!("APP2.HT.REV only, as Ccap15 bit 5 zero says (a COD transform other than 5-3 with it is reported as HtCodestreamConstraints): the Table H.2 row of Ssiz (7, 9, 11 or 15, the same for all components) and the column of SGcod.C and the number of decomposition levels give B; MAGB_P (bits 0-4 of Ccap15) gives B as ITU-T T.814 A.3.7 says. The header of Table H.2 is malformed (four column headings over three columns of values, the SGcod.C = 1 headings in the other order); the column order of 2023 Table I.2 is assumed: SGcod.C = 0 and NL <= 5; SGcod.C = 0 and NL > 5 or SGcod.C = 1 and NL <= 5; SGcod.C = 1 and NL > 5. A B above the table value is reported: that breaks both the exact value the text gives and the maximum an open interpretation question asks for. APP2.HT.IRV has its own rules (HtIrvParameterBMax, HtIrvParameterBRecommended). Another Ssiz has no row and is not checked."), None),
    ],
};

/// The MAGB_P of Ccap15 signals a parameter B below the value of the table.
pub static HtParameterBBelowTable: Rule<E> = Rule {
    name: "HtParameterBBelowTable",
    category: Category::Encoding,
    description: "The MAGB_P set of the HT-J2K codestream's Ccap15 gives a parameter B below the value the table gives for its bit depth, multiple component transform and (reversible) number of decomposition levels: 2023 Tables I.2 (APP2.HT.REV) and I.3 (APP2.HT.IRV), 2026 Table H.2 (APP2.HT.REV).",
    example: Some("APP2.HT.IRV, Ssiz 9, SGcod.C 1, Ccap15 0020h: MAGB_P 0, B = 8  <!-- Table I.3 gives 11 -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        checked(E::V2023, "I", Shall).verified().severity(Severity::Warning).reason("The text gives B as a value \"calculated according to\" the table; an open interpretation question asks that the table values be maxima, which a smaller B meets. Until the reading is settled for this edition a smaller B is not an Error.").interpret(every_frame!("Ccap15 bit 5 picks the table: zero Table I.2 (APP2.HT.REV), one Table I.3 (APP2.HT.IRV); a COD transform that does not match it (5-3 for REV, 9-7 for IRV) is reported as HtCodestreamConstraints. The table row of Ssiz (7, 9, 11 or 15, the same for all components) gives B; MAGB_P (bits 0-4 of Ccap15) gives B as ITU-T T.814 A.3.7 says. Another Ssiz has no row and is not checked."), None),
        checked(E::V2026, "H", Shall).verified().severity(Severity::Warning).reason("The text gives the APP2.HT.REV B as a value \"calculated according to\" Table H.2; an open interpretation question asks that the table values be maxima, which a smaller B meets, and this edition made that change for APP2.HT.IRV only. Until the reading is settled a smaller B is not an Error.").interpret(every_frame!("APP2.HT.REV only, as Ccap15 bit 5 zero says (a COD transform other than 5-3 with it is reported as HtCodestreamConstraints): the Table H.2 row of Ssiz (7, 9, 11 or 15, the same for all components) and the column of SGcod.C and the number of decomposition levels give B; MAGB_P (bits 0-4 of Ccap15) gives B as ITU-T T.814 A.3.7 says. The header of Table H.2 is malformed (four column headings over three columns of values, the SGcod.C = 1 headings in the other order); the column order of 2023 Table I.2 is assumed: SGcod.C = 0 and NL <= 5; SGcod.C = 0 and NL > 5 or SGcod.C = 1 and NL <= 5; SGcod.C = 1 and NL > 5. Another Ssiz has no row and is not checked."), None),
    ],
};

/// The codestream's JPEG 2000 profile and frame size are not a combination of the edition's table.
pub static CodestreamProfileNotListed: Rule<E> = Rule {
    name: "CodestreamProfileNotListed",
    category: Category::Encoding,
    description: "The JPEG 2000 profile, operating level and sublevel the Rsiz of the codestream gives (ITU-T T.800 Table A.10), with the image size of the codestream, are not a combination of the edition's JPEG 2000 table (2020 and 2023 Table 6, 2026 Table 5). In 2023 and 2026 an HT-J2K codestream (Rsiz bit 14, and Pcap15 in the CAP marker segment) is in the HT-J2K entries; an Rsiz with bit 14 set and no CAP marker segment, or one without Pcap15, names extended capabilities other than HT-J2K, which the table does not list. In 2020 an Rsiz with bit 14 set is a value its ITU-T T.800 (11/2015) Table A.10 reserves, and the table has no HT-J2K. In 2016 its table is Table 5, its profiles those of ISO/IEC 15444-1:2004/Amd 7 (read as ITU-T T.800 Amendment 7 (10/2014)).",
    example: Some("Rsiz 0611h (8k IMF Single Tile Lossy Profile Mainlevel 1 Sublevel 1) in a Track File of an App #2E 2020 CPL"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "5.3", Shall).severity(Severity::Warning).reason(SHALL_SUPPORT).interpret(every_frame!("The profile, Mainlevel and Sublevel are read from Rsiz as Table A.10 of ISO/IEC 15444-1:2004/Amd 7:2015, read as its twin text ITU-T T.800 (2002) Amendment 7 (10/2014) gives them; its rows for the Broadcast Contribution and IMF profiles, and its Tables A.49 to A.54, are those of ITU-T T.800 (11/2015). An Rsiz with bit 14 or 15 set is a value that table reserves: this edition cites no ISO/IEC 15444-15. Table 5 has the combinations of the 2020 table (Broadcast Contribution Single Tile Levels 1 to 5 and Multi-tile Reversible Levels 6 and 7 up to 3840x2160, 2k IMF Mainlevels 1 to 6 up to 2048x1556, 4k IMF Mainlevels 1 to 8 from 2049 wide up to 4096x3112). The image is Xsiz - XOsiz by Ysiz - YOsiz: the frame, or for interlaced essence the field (one per codestream), which is held to the column as it is. A column lists a lossy IMF profile at the Sublevels Table A.53 allows at its Mainlevel, except Sublevel 0, and a reversible one at Sublevel 0 only. The table is worded as the combinations implementations shall support; it is read as the combinations a file is expected to use. Only the codestream is held to the table: the Picture Essence Coding label of the CPL's descriptor is not (J2KProfileNotAllowed and the resolution rules apply from 2020 on)."), None),
        checked(E::V2020, "5.5.2", Shall).verified().severity(Severity::Warning).reason(SHALL_SUPPORT).interpret(every_frame!("The profile, Mainlevel and Sublevel are read from Rsiz as ITU-T T.800 (11/2015) | ISO/IEC 15444-1:2016 Table A.10 gives them; an Rsiz with bit 14 or 15 set is a value that table reserves (\"All other values reserved\"), named as such: this edition cites neither the 2019 text, which gives those bits a meaning, nor ISO/IEC 15444-15. The image is Xsiz - XOsiz by Ysiz - YOsiz: the frame, or for interlaced essence the field (one per codestream), which is held to the column as it is (a frame twice as high is not checked against the column height; the frame layout has rules of its own). A column lists a lossy IMF profile at the Sublevels Table A.53 allows at its Mainlevel, except Sublevel 0, and a reversible one at Sublevel 0 only. The table is worded as the combinations implementations shall support; it is read as the combinations a file is expected to use."), None),
        checked(E::V2023, "5.5.2", Shall).verified().severity(Severity::Warning).reason(SHALL_SUPPORT).interpret(every_frame!("The profile, Mainlevel and Sublevel are read from Rsiz as ITU-T T.800 (06/2019) | ISO/IEC 15444-1:2019 Table A.10 gives them. An Rsiz with bit 14 set (and bit 15 clear) is an HT-J2K codestream, listed in each column, when the CAP marker segment identifies the extended capabilities as ISO/IEC 15444-15 (Pcap15 set; ITU-T T.800 (06/2019) Table A.10 NOTE 1, ISO/IEC 15444-15:2019 A.2 and A.3.1); without a CAP marker segment, or with one without Pcap15, it names other extended capabilities, which the table does not list (the HT-J2K constraints table reports the missing CAP marker or Pcap15). The image is Xsiz - XOsiz by Ysiz - YOsiz: the frame, or for interlaced essence the field (one per codestream), which is held to the column as it is (a frame twice as high is not checked against the column height; the frame layout has rules of its own). A column lists a lossy IMF profile at the Sublevels Table A.53 allows at its Mainlevel, except Sublevel 0, and a reversible one at Sublevel 0 only. The table is worded as the combinations implementations shall support; it is read as the combinations a file is expected to use."), None),
        checked(E::V2026, "6.5.2", Shall).verified().severity(Severity::Warning).reason(SHALL_SUPPORT).interpret(every_frame!("The profile, Mainlevel and Sublevel are read from Rsiz as ITU-T T.800 (06/2019) | ISO/IEC 15444-1:2019 Table A.10 gives them. An Rsiz with bit 14 set (and bit 15 clear) is an HT-J2K codestream, listed in each column, when the CAP marker segment identifies the extended capabilities as ISO/IEC 15444-15 (Pcap15 set; ITU-T T.800 (06/2019) Table A.10 NOTE 1, ISO/IEC 15444-15:2019 A.2 and A.3.1); without a CAP marker segment, or with one without Pcap15, it names other extended capabilities, which the table does not list (the HT-J2K constraints table reports the missing CAP marker or Pcap15). The image is Xsiz - XOsiz by Ysiz - YOsiz: the frame, or for interlaced essence the field (one per codestream), which is held to the column as it is (a frame twice as high is not checked against the column height; the frame layout has rules of its own). A column lists a lossy IMF profile at the Sublevels Table A.53 allows at its Mainlevel, except Sublevel 0, and a reversible one at Sublevel 0 only. The table is worded as the combinations implementations shall support; it is read as the combinations a file is expected to use."), None),
    ],
};

/// The codestream breaks a constraint of the JPEG 2000 profile its Rsiz names.
pub static CodestreamProfileConstraints: Rule<E> = Rule {
    name: "CodestreamProfileConstraints",
    category: Category::Encoding,
    description: "The main header or a tile-part header of the codestream breaks a codestream restriction of the Broadcast Contribution or IMF profile its Rsiz names (ITU-T T.800 Tables A.48 to A.54): the operating level or sublevel, image size, tiles, image and tile origin, sub-sampling, number of components, bit depth, RGN, PPM and PPT markers, COD, COC, QCD and QCC outside the main header, decomposition levels, layers, code-block size and style, transform, precincts, progression order, POC marker, tile-parts or TLM marker. The maximum components sampling rate and compressed bit rate of the level are OperatingLevelSamplingRate and OperatingLevelBitRate. In 2016, whose profiles are those of ISO/IEC 15444-1:2004/Amd 7, the Broadcast Contribution restrictions (Table A.48, from Amd 3) are not checked.",
    example: Some("Rsiz 0436h (2k IMF Single Tile Lossy Profile), COD with progression order RPCL  <!-- the profile has CPRL -->"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "5.3", Shall).interpret(every_frame!("The JPEG 2000 profiles are those of ISO/IEC 15444-1:2004/Amd 7:2015, read as its twin text ITU-T T.800 (2002) Amendment 7 (10/2014): the restrictions of Tables A.51 and A.52 (the IMF profiles) that the main header and tile-part headers show, and the levels and sublevels of Tables A.49, A.50 and A.53, are checked for the profile the Rsiz names, whether or not Table 5 lists it. Amd 7 has no Table A.48: the restrictions of the Broadcast Contribution profiles are those of Amd 3, which this edition does not cite, and are not checked. Sub-sampling \"XRsiz1 = 1, XRsizi = 2 for remaining components\": the components count from one, XRsiz1 being the first component (Y' or R'). The reversible IMF profiles bound the decomposition levels by XTsiz from 1024 up; for a tile narrower than 1024 no row applies and only NL >= 1 is checked. The maximum components sampling rate and compressed bit rate (Tables A.49, A.50, A.53, A.54) are OperatingLevelSamplingRate and OperatingLevelBitRate. Not checked: that every image of the codestream has the same decomposition levels."), None),
        checked(E::V2020, "5.5.2", Shall).verified().interpret(every_frame!("The JPEG 2000 profiles are those of ISO/IEC 15444-1:2016 (ITU-T T.800 (11/2015)): the restrictions of Tables A.48, A.51 and A.52 that the main header and tile-part headers show, and the levels and sublevels of Tables A.49, A.50 and A.53, are checked for the profile the Rsiz names, whether or not the edition's table lists it. Sub-sampling \"XRsiz1 = 1, XRsizi = 2 for remaining components\" (Broadcast Contribution also \"XRsiz4 = 1\"): the components count from one, XRsiz1 being the first component (Y' or R'). The component ordering table (§5.5.3 Table 7) numbers the components from zero; counted from zero, XRsiz1 would be C'B and Y' would be sub-sampled, which gives no usable layout. A layout only the from-zero reading would accept is reported. The reversible IMF profiles bound the decomposition levels by XTsiz from 1024 up; for a tile narrower than 1024 no row applies and only NL >= 1 is checked. The maximum components sampling rate and compressed bit rate (Tables A.49, A.50, A.53, A.54) are OperatingLevelSamplingRate and OperatingLevelBitRate. Not checked: that every image of the codestream has the same decomposition levels."), None),
        checked(E::V2023, "5.5.2", Shall).verified().interpret(every_frame!("The JPEG 2000 profiles are those of ISO/IEC 15444-1:2019 (ITU-T T.800 (06/2019)): the restrictions of Tables A.48, A.51 and A.52 that the main header and tile-part headers show, and the levels and sublevels of Tables A.49, A.50 and A.53, are checked for the profile the Rsiz names (bits 14 and 15 clear), whether or not the edition's table lists it. Sub-sampling \"XRsiz1 = 1, XRsizi = 2 for remaining components\" (Broadcast Contribution also \"XRsiz4 = 1\"): the components count from one, XRsiz1 being the first component (Y' or R'). The component ordering table (§5.5.3 Table 7) numbers the components from zero; counted from zero, XRsiz1 would be C'B and Y' would be sub-sampled, which gives no usable layout. A layout only the from-zero reading would accept is reported. The reversible IMF profiles bound the decomposition levels by XTsiz from 1024 up; for a tile narrower than 1024 no row applies and only NL >= 1 is checked. The maximum components sampling rate and compressed bit rate (Tables A.49, A.50, A.53, A.54) are OperatingLevelSamplingRate and OperatingLevelBitRate. Not checked: that every image of the codestream has the same decomposition levels. HT-J2K codestreams have the Annex I rules."), None),
        checked(E::V2026, "6.5.2", Shall).verified().interpret(every_frame!("The JPEG 2000 profiles are those of ISO/IEC 15444-1:2019 (ITU-T T.800 (06/2019)): the restrictions of Tables A.48, A.51 and A.52 that the main header and tile-part headers show, and the levels and sublevels of Tables A.49, A.50 and A.53, are checked for the profile the Rsiz names (bits 14 and 15 clear), whether or not the edition's table lists it. Sub-sampling \"XRsiz1 = 1, XRsizi = 2 for remaining components\" (Broadcast Contribution also \"XRsiz4 = 1\"): the components count from one, XRsiz1 being the first component (Y' or R'). The component ordering table (§6.5.3 Table 6) numbers the components from zero; counted from zero, XRsiz1 would be C'B and Y' would be sub-sampled, which gives no usable layout. A layout only the from-zero reading would accept is reported. The reversible IMF profiles bound the decomposition levels by XTsiz from 1024 up; for a tile narrower than 1024 no row applies and only NL >= 1 is checked. The maximum components sampling rate and compressed bit rate (Tables A.49, A.50, A.53, A.54) are OperatingLevelSamplingRate and OperatingLevelBitRate. Not checked: that every image of the codestream has the same decomposition levels. HT-J2K codestreams have the Annex H rules."), None),
    ],
};

/// An interlaced frame whose two fields have an odd number of lines together.
pub static InterlacedLinesOdd: Rule<E> = Rule {
    name: "InterlacedLinesOdd",
    category: Category::Video,
    description: "An interlaced frame has an odd number of lines: the image heights (Ysiz - YOsiz) of the codestreams of its two fields add up to an odd number.",
    example: Some("field 1 Ysiz 540, field 2 Ysiz 539  <!-- a frame of 1079 lines -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "5.2.2.4", Shall).verified().interpret(every_frame!("The frame's lines are those of its two fields, each one codestream in an I1 Track File (§5.5.1, §6.1.1): Ysiz - YOsiz of the first plus that of the second. The descriptor cannot show an odd frame: StoredHeight is the height of a field."), None),
        checked(E::V2023, "5.2.2.4", Shall).verified().interpret(every_frame!("The frame's lines are those of its two fields, each one codestream in an I1 Track File (§5.5.1, §6.1.1): Ysiz - YOsiz of the first plus that of the second. The descriptor cannot show an odd frame: StoredHeight is the height of a field."), None),
        checked(E::V2026, "6.2.3.4", Shall).verified().interpret(every_frame!("The frame's lines are those of its two fields, each one codestream in an I1 Track File (§6.5.1, §7.1.2): Ysiz - YOsiz of the first plus that of the second. The descriptor cannot show an odd frame: StoredHeight is the height of a field."), None),
    ],
};

/// The codestream samples more per second than the operating level of its JPEG 2000 profile allows.
pub static OperatingLevelSamplingRate: Rule<E> = Rule {
    name: "OperatingLevelSamplingRate",
    category: Category::Encoding,
    description: "The components sampling rate of the codestream, its samples times the codestreams per second, is above the maximum of the operating level its Rsiz names (ITU-T T.800 Tables A.49, A.50, A.53).",
    example: Some("Rsiz 0411h (2k IMF Mainlevel 1: at most 65 MSamples/s), 1920x1080 4:4:4 at 24 frames per second  <!-- 149.3 MSamples/s -->"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "5.3", Shall).verified().interpret(every_frame!("The operating levels are those of ISO/IEC 15444-1:2004/Amd 7:2015, read as its twin text ITU-T T.800 (2002) Amendment 7 (10/2014) (the same tables as ITU-T T.800 (11/2015)): the maximum components sampling rate of the level of a Broadcast Contribution profile (Tables A.49, A.50) or of the Mainlevel of an IMF profile (Table A.53), for the profile the Rsiz names; Mainlevel 0 (unspecified) is not checked, nor HT-J2K, which has no level. The sampling rate is the tables' formula: the average components per pixel (the sum of 1 / (XRsiz x YRsiz) over the components of SIZ: 2 for 4:2:2, 3 for 4:4:4, 4 for 4:4:4:4) times Xsiz - XOsiz times Ysiz - YOsiz times the codestreams per second. The image of the codestream is taken for the pixels per line and lines per frame, without blanking (the tables say total lines; a larger count would only raise the rate). The frame rate is the Edit Rate of the Track File's Essence Track (ST 422 Table A.1, P1 and I1); for an interlaced picture each field is a codestream, two per frame. A Track File whose Essence Track has no Edit Rate is not checked."), None),
        checked(E::V2020, "5.5.2", Shall).verified().interpret(every_frame!("The operating levels are those of ITU-T T.800 (11/2015) | ISO/IEC 15444-1:2016: the maximum components sampling rate of the level of a Broadcast Contribution profile (Tables A.49, A.50) or of the Mainlevel of an IMF profile (Table A.53), for the profile the Rsiz names; Mainlevel 0 (unspecified) is not checked, nor HT-J2K, which has no level. The sampling rate is the tables' formula: the average components per pixel (the sum of 1 / (XRsiz x YRsiz) over the components of SIZ: 2 for 4:2:2, 3 for 4:4:4, 4 for 4:4:4:4) times Xsiz - XOsiz times Ysiz - YOsiz times the codestreams per second. The image of the codestream is taken for the pixels per line and lines per frame, without blanking (the tables say total lines; a larger count would only raise the rate). The frame rate is the Edit Rate of the Track File's Essence Track (ST 422 Table A.1, P1 and I1); for an interlaced picture each field is a codestream, two per frame. A Track File whose Essence Track has no Edit Rate is not checked."), None),
        checked(E::V2023, "5.5.2", Shall).verified().interpret(every_frame!("The operating levels are those of ITU-T T.800 (06/2019) | ISO/IEC 15444-1:2019: the maximum components sampling rate of the level of a Broadcast Contribution profile (Tables A.49, A.50) or of the Mainlevel of an IMF profile (Table A.53), for the profile the Rsiz names; Mainlevel 0 (unspecified) is not checked, nor HT-J2K, which has no level. The sampling rate is the tables' formula: the average components per pixel (the sum of 1 / (XRsiz x YRsiz) over the components of SIZ: 2 for 4:2:2, 3 for 4:4:4, 4 for 4:4:4:4) times Xsiz - XOsiz times Ysiz - YOsiz times the codestreams per second. The image of the codestream is taken for the pixels per line and lines per frame, without blanking (the tables say total lines; a larger count would only raise the rate). The frame rate is the Edit Rate of the Track File's Essence Track (ST 422 Table A.1, P1 and I1); for an interlaced picture each field is a codestream, two per frame. A Track File whose Essence Track has no Edit Rate is not checked."), None),
        checked(E::V2026, "6.5.2", Shall).verified().interpret(every_frame!("The operating levels are those of ITU-T T.800 (06/2019) | ISO/IEC 15444-1:2019: the maximum components sampling rate of the level of a Broadcast Contribution profile (Tables A.49, A.50) or of the Mainlevel of an IMF profile (Table A.53), for the profile the Rsiz names; Mainlevel 0 (unspecified) is not checked, nor HT-J2K, which has no level. The sampling rate is the tables' formula: the average components per pixel (the sum of 1 / (XRsiz x YRsiz) over the components of SIZ: 2 for 4:2:2, 3 for 4:4:4, 4 for 4:4:4:4) times Xsiz - XOsiz times Ysiz - YOsiz times the codestreams per second. The image of the codestream is taken for the pixels per line and lines per frame, without blanking (the tables say total lines; a larger count would only raise the rate). The frame rate is the Edit Rate of the Track File's Essence Track (ST 422 Table A.1, P1 and I1); for an interlaced picture each field is a codestream, two per frame. A Track File whose Essence Track has no Edit Rate is not checked."), None),
    ],
};

/// A frame is larger than the maximum compressed bit rate of its JPEG 2000 operating level allows.
pub static OperatingLevelBitRate: Rule<E> = Rule {
    name: "OperatingLevelBitRate",
    category: Category::Encoding,
    description: "A frame is larger than the operating level of its JPEG 2000 profile allows: the size of its codestream (both codestreams of an interlaced frame) times the frame rate is above the maximum compressed bit rate of the level or sublevel its Rsiz names (ITU-T T.800 Tables A.49, A.50, A.54).",
    example: Some("Rsiz 0413h (2k IMF Sublevel 1: at most 200 Mbit/s), a frame of 1 100 000 bytes at 24 frames per second  <!-- at most 1 041 666 bytes -->"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "5.3", Shall).verified().interpret(every_frame!("The operating levels are those of ISO/IEC 15444-1:2004/Amd 7:2015, read as its twin text ITU-T T.800 (2002) Amendment 7 (10/2014) (the same tables as ITU-T T.800 (11/2015)): the maximum compressed bit rate of the level of a Broadcast Contribution profile (Tables A.49, A.50) or of the Sublevel of an IMF profile (Table A.54), for the profile the Rsiz names; an unspecified one (Mainlevel 0, Table A.50 Level 7, Sublevel 0) is not checked, nor HT-J2K, which has no level. A note under each table makes it the maximum instantaneous bit rate, which is per frame: the size of the codestream of the frame times the frame rate (3.53; Tables A.48, A.51, A.52: the maximum codestream size is the maximum bit rate divided by the frame rate). So each frame is held to it, not an average. The size is the codestream from SOC to EOC; the frame rate is the Edit Rate of the Track File's Essence Track (ST 422 Table A.1, P1 and I1), and a Track File whose Essence Track has none is not checked. For an interlaced picture, one codestream per field, the two codestreams of a frame are added up and held to the frame rate: a frame over that is over the limit however the fields are counted (each field at the field rate, or the frame at the frame rate)."), None),
        checked(E::V2020, "5.5.2", Shall).verified().interpret(every_frame!("The operating levels are those of ITU-T T.800 (11/2015) | ISO/IEC 15444-1:2016: the maximum compressed bit rate of the level of a Broadcast Contribution profile (Tables A.49, A.50) or of the Sublevel of an IMF profile (Table A.54), for the profile the Rsiz names; an unspecified one (Mainlevel 0, Table A.50 Level 7, Sublevel 0) is not checked, nor HT-J2K, which has no level. A note under each table makes it the maximum instantaneous bit rate, which is per frame: the size of the codestream of the frame times the frame rate (3.53; Tables A.48, A.51, A.52: the maximum codestream size is the maximum bit rate divided by the frame rate). So each frame is held to it, not an average. The size is the codestream from SOC to EOC; the frame rate is the Edit Rate of the Track File's Essence Track (ST 422 Table A.1, P1 and I1), and a Track File whose Essence Track has none is not checked. For an interlaced picture, one codestream per field, the two codestreams of a frame are added up and held to the frame rate: a frame over that is over the limit however the fields are counted (each field at the field rate, or the frame at the frame rate)."), None),
        checked(E::V2023, "5.5.2", Shall).verified().interpret(every_frame!("The operating levels are those of ITU-T T.800 (06/2019) | ISO/IEC 15444-1:2019: the maximum compressed bit rate of the level of a Broadcast Contribution profile (Tables A.49, A.50) or of the Sublevel of an IMF profile (Table A.54), for the profile the Rsiz names; an unspecified one (Mainlevel 0, Table A.50 Level 7, Sublevel 0) is not checked, nor HT-J2K, which has no level. A note under each table makes it the maximum instantaneous bit rate, which is per frame: the size of the codestream of the frame times the frame rate (3.53; Tables A.48, A.51, A.52: the maximum codestream size is the maximum bit rate divided by the frame rate). So each frame is held to it, not an average. The size is the codestream from SOC to EOC; the frame rate is the Edit Rate of the Track File's Essence Track (ST 422 Table A.1, P1 and I1), and a Track File whose Essence Track has none is not checked. For an interlaced picture, one codestream per field, the two codestreams of a frame are added up and held to the frame rate: a frame over that is over the limit however the fields are counted (each field at the field rate, or the frame at the frame rate)."), None),
        checked(E::V2026, "6.5.2", Shall).verified().interpret(every_frame!("The operating levels are those of ITU-T T.800 (06/2019) | ISO/IEC 15444-1:2019: the maximum compressed bit rate of the level of a Broadcast Contribution profile (Tables A.49, A.50) or of the Sublevel of an IMF profile (Table A.54), for the profile the Rsiz names; an unspecified one (Mainlevel 0, Table A.50 Level 7, Sublevel 0) is not checked, nor HT-J2K, which has no level. A note under each table makes it the maximum instantaneous bit rate, which is per frame: the size of the codestream of the frame times the frame rate (3.53; Tables A.48, A.51, A.52: the maximum codestream size is the maximum bit rate divided by the frame rate). So each frame is held to it, not an average. The size is the codestream from SOC to EOC; the frame rate is the Edit Rate of the Track File's Essence Track (ST 422 Table A.1, P1 and I1), and a Track File whose Essence Track has none is not checked. For an interlaced picture, one codestream per field, the two codestreams of a frame are added up and held to the frame rate: a frame over that is over the limit however the fields are counted (each field at the field rate, or the frame at the frame rate)."), None),
    ],
};

/// The Picture Essence Coding label names another profile, level or coding than the codestream.
pub static PictureEssenceCodingRsiz: Rule<E> = Rule {
    name: "PictureEssenceCodingRsiz",
    category: Category::Encoding,
    description: "The Picture Essence Coding of the Track File's image descriptor names a JPEG 2000 profile, operating level or sublevel other than the one the Rsiz of its codestream gives, or names HT-J2K for a codestream that is not HT-J2K (2023, 2026: Rsiz bit 14 with Pcap15 in the CAP marker segment; 2020, which cites no ISO/IEC 15444-15: an Rsiz without bit 14).",
    example: Some("<PictureCompression>urn:smpte:ul:060e2b34.0401010d.04010202.03010212</PictureCompression> (2k IMF Single Tile Lossy Mainlevel 6 Sublevel 3) for a codestream of Rsiz 0426h (Sublevel 2)"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "6.1.4", Shall).interpret(every_frame!("The Broadcast Contribution and IMF profile labels of the SMPTE Labels register (04010202.030101xx, xx 11h to 17h; 04010202.0301ppxx, pp 02h to 07h, xx numbering the Mainlevel and Sublevel combinations of Table A.53) are compared with the Rsiz of the codestream as Table A.10 of ISO/IEC 15444-1:2004/Amd 7:2015, read as its twin text ITU-T T.800 (2002) Amendment 7 (10/2014) gives it, where an Rsiz with bit 14 or 15 set is a value that table reserves. This edition cites no ISO/IEC 15444-15: the HT-J2K label 04010202.03010801 names no profile of its text, and is reported for a codestream whose Rsiz does not have bit 14 set; a JPEG 2000 Part 1 label over a codestream with bit 14 set (HT-J2K) does not name its Rsiz and is reported. Other labels (the JPEG 2000 node labels, the Digital Cinema profiles) are not compared. The label of the Track File header's descriptor is compared."), None),
        checked(E::V2020, "6.2.5", Shall).verified().interpret(every_frame!("The Broadcast Contribution and IMF profile labels of the SMPTE Labels register (04010202.030101xx, xx 11h to 17h; 04010202.0301ppxx, pp 02h to 07h, xx numbering the Mainlevel and Sublevel combinations of Table A.53) are compared with the Rsiz of the codestream as ITU-T T.800 (11/2015) | ISO/IEC 15444-1:2016 Table A.10 gives it, where an Rsiz with bit 14 or 15 set is a value that table reserves. This edition cites no ISO/IEC 15444-15: the HT-J2K label 04010202.03010801 names no profile of its text, and is reported for a codestream whose Rsiz does not have bit 14 set; with bit 14 set, a reserved value, it is not compared (J2KHtNotAllowed reports the label). Other labels (the JPEG 2000 node labels, the Digital Cinema profiles) are not compared. The label of the Track File header's descriptor is compared; the CPL copy has EssenceDescriptorDiffersFromTrackFile."), None),
        checked(E::V2023, "6.2.5", Shall).verified().interpret(every_frame!("The Broadcast Contribution and IMF profile labels of the SMPTE Labels register (04010202.030101xx, xx 11h to 17h; 04010202.0301ppxx, pp 02h to 07h, xx numbering the Mainlevel and Sublevel combinations of Table A.53) are compared with the Rsiz of the codestream as ITU-T T.800 (06/2019) | ISO/IEC 15444-1:2019 Table A.10 gives it, and the HT-J2K label 04010202.03010801 is held to an HT-J2K codestream: Rsiz bit 14 set, bit 15 clear, and a CAP marker segment with Pcap15 set (ITU-T T.800 (06/2019) Table A.10 NOTE 1, ISO/IEC 15444-15:2019 A.2 and A.3.1); other labels (the JPEG 2000 node labels, the Digital Cinema profiles) are not compared. The label of the Track File header's descriptor is compared; the CPL copy has EssenceDescriptorDiffersFromTrackFile."), None),
        checked(E::V2026, "7.2.5", Shall).verified().interpret(every_frame!("The Broadcast Contribution and IMF profile labels of the SMPTE Labels register (04010202.030101xx, xx 11h to 17h; 04010202.0301ppxx, pp 02h to 07h, xx numbering the Mainlevel and Sublevel combinations of Table A.53) are compared with the Rsiz of the codestream as ITU-T T.800 (06/2019) | ISO/IEC 15444-1:2019 Table A.10 gives it, and the HT-J2K label 04010202.03010801 is held to an HT-J2K codestream: Rsiz bit 14 set, bit 15 clear, and a CAP marker segment with Pcap15 set (ITU-T T.800 (06/2019) Table A.10 NOTE 1, ISO/IEC 15444-15:2019 A.2 and A.3.1); other labels (the JPEG 2000 node labels, the Digital Cinema profiles) are not compared. The label of the Track File header's descriptor is compared; the CPL copy has EssenceDescriptorDiffersFromTrackFile."), None),
    ],
};

/// StoredWidth / StoredHeight disagree with the JPEG 2000 image size.
pub static StoredSize: Rule<E> = Rule {
    name: "StoredSize",
    category: Category::Video,
    description: "StoredWidth or StoredHeight is not the image size of the JPEG 2000 codestream (Xsiz - XOsiz, Ysiz - YOsiz): the frame size for progressive images, the field size for interlaced ones. Checked on the CPL's descriptor against its JPEG 2000 sub-descriptor, and on the Track File's descriptor against the codestream of each of its frames.",
    example: Some("<FrameLayout>SeparateFields</FrameLayout><StoredHeight>1080</StoredHeight>  <!-- each field codestream is 540 lines -->"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        checked(E::V2020, "6.2.1.1", Shall).verified().interpret("Each frame (progressive) or field (interlaced) is one codestream, so StoredWidth and StoredHeight are its image size, Xsiz - XOsiz by Ysiz - YOsiz. Compared twice: on the CPL's descriptor, with the SIZ values its JPEG 2000 sub-descriptor carries (not when the CPL's descriptor has none); and on the File Descriptor of each Image Track File the CPL's Main Image Virtual Track plays, with the SIZ marker segment of the codestream of each of its frames, reported once per Track File at the first frame that differs, with how many do (a frame imferno does not read is named in IMFERNO:Mxf/CodestreamNotChecked, an encrypted Track File whose frames are not plaintext in IMFERNO:Package/EncryptedEssenceNotChecked).", None),
        checked(E::V2023, "6.2.1.1", Shall).verified().interpret("Each frame (progressive) or field (interlaced) is one codestream, so StoredWidth and StoredHeight are its image size, Xsiz - XOsiz by Ysiz - YOsiz. Compared twice: on the CPL's descriptor, with the SIZ values its JPEG 2000 sub-descriptor carries (not when the CPL's descriptor has none); and on the File Descriptor of each Image Track File the CPL's Main Image Virtual Track plays, with the SIZ marker segment of the codestream of each of its frames, reported once per Track File at the first frame that differs, with how many do (a frame imferno does not read is named in IMFERNO:Mxf/CodestreamNotChecked, an encrypted Track File whose frames are not plaintext in IMFERNO:Package/EncryptedEssenceNotChecked).", None),
        checked(E::V2026, "7.2.1.2", Shall).verified().interpret("Each frame (progressive) or field (interlaced) is one codestream, so StoredWidth and StoredHeight are its image size, Xsiz - XOsiz by Ysiz - YOsiz. Compared twice: on the CPL's descriptor, with the SIZ values its JPEG 2000 sub-descriptor carries (not when the CPL's descriptor has none); and on the File Descriptor of each Image Track File the CPL's Main Image Virtual Track plays, with the SIZ marker segment of the codestream of each of its frames, reported once per Track File at the first frame that differs, with how many do (a frame imferno does not read is named in IMFERNO:Mxf/CodestreamNotChecked, an encrypted Track File whose frames are not plaintext in IMFERNO:Package/EncryptedEssenceNotChecked).", None),
    ],
};

/// DisplayF2Offset is present for a progressive image.
pub static DisplayF2OffsetProgressive: Rule<E> = Rule {
    name: "DisplayF2OffsetProgressive",
    category: Category::Video,
    description: "DisplayF2Offset is present for a progressive image; the 2023 and 2026 descriptor tables say it should not be.",
    example: Some("<FrameLayout>FullFrame</FrameLayout><DisplayF2Offset>0</DisplayF2Offset>"),
    editions: &[
        absent(E::V2014).verified(),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
        checked(E::V2023, "6.2.1", Should),
        checked(E::V2026, "7.2.1.1", Should),
    ],
};

/// Some but not all of the mastering display items are present.
pub static MasteringDisplayAllOrNone: Rule<E> = Rule {
    name: "MasteringDisplayAllOrNone",
    category: Category::Video,
    description: "The image descriptor has some but not all of the four mastering display items (primaries, white point, maximum and minimum luminance).",
    example: Some("<MasteringDisplayPrimaries>…</MasteringDisplayPrimaries>  <!-- no white point or luminance items -->"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "6.1.5", Shall).interpret("Applies with COLOR.5, COLOR.6 and COLOR.7. With any other system no item is allowed at all, so some but not all items are reported whatever the system, also when it cannot be determined (the detail then says so).", None),
        checked(E::V2020, "6.2.7", Shall).interpret("Applies with COLOR.3, COLOR.5, COLOR.6, COLOR.7 and, by Amendment 1, COLOR.8. With any other system no item is allowed at all, so some but not all items are reported whatever the system, also when it cannot be determined (the detail then says so).", None),
        checked(E::V2023, "6.2.7", Shall).interpret("Applies with COLOR.3, COLOR.5, COLOR.6, COLOR.7 and COLOR.8. With any other system no item is allowed at all, so some but not all items are reported whatever the system, also when it cannot be determined (the detail then says so).", None),
        checked(E::V2026, "7.2.7", Shall).interpret("Applies with COLOR.3, COLOR.5, COLOR.6, COLOR.7 and COLOR.8. With any other system no item is allowed at all, so some but not all items are reported whatever the system, also when it cannot be determined (the detail then says so).", None),
    ],
};

/// A mastering display item is present with a COLOR system that allows none.
pub static MasteringDisplayNotAllowed: Rule<E> = Rule {
    name: "MasteringDisplayNotAllowed",
    category: Category::Video,
    description: "The image descriptor has a mastering display item, but its COLOR system is not one with which the edition allows them.",
    example: Some("<TransferCharacteristic>…01020000</TransferCharacteristic><MasteringDisplayMaximumLuminance>1000000</MasteringDisplayMaximumLuminance>  <!-- COLOR.3 in a 2016 CPL -->"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "6.1.5", Shall).interpret("Allowed with COLOR.5, COLOR.6 and COLOR.7 only. Not reported when the COLOR system cannot be determined.", None),
        checked(E::V2020, "6.2.7", Shall).interpret("Allowed with COLOR.5, COLOR.6, COLOR.7 and, by Amendment 1, COLOR.8. The 2020 text names COLOR.3 in the first sentence (all or none of the items) but not among the systems the next sentence exempts from \"no item specified in Annex B shall be present\"; that prohibition is applied as written, so the items are reported with COLOR.3 (the 2023 and 2026 texts add COLOR.3 to it). Not reported when the COLOR system cannot be determined.", None),
        checked(E::V2023, "6.2.7", Shall).interpret("Allowed with COLOR.3, COLOR.5, COLOR.6, COLOR.7 and COLOR.8. Not reported when the COLOR system cannot be determined.", None),
        checked(E::V2026, "7.2.7", Shall).interpret("Allowed with COLOR.3, COLOR.5, COLOR.6, COLOR.7 and COLOR.8. Not reported when the COLOR system cannot be determined.", None),
    ],
};

/// A ColorPrimary is not two UInt16 values.
pub static ColorPrimaryValue: Rule<E> = Rule {
    name: "ColorPrimaryValue",
    category: Category::Video,
    description: "A ColorPrimary of the mastering display primaries or white point does not have an X and a Y that are integers from 0 to 65535 (UInt16).",
    example: Some("<ColorPrimary><X>0.68</X><Y>0.32</Y></ColorPrimary>  <!-- units of 0.00002, so 34000 and 16000 -->"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "C.2", Shall),
        checked(E::V2020, "B.2", Shall),
        checked(E::V2023, "B.2", Shall),
        checked(E::V2026, "B.2", Shall),
    ],
};

/// MasteringDisplayPrimaries is not three ColorPrimary values.
pub static ThreeColorPrimariesCount: Rule<E> = Rule {
    name: "ThreeColorPrimariesCount",
    category: Category::Video,
    description: "MasteringDisplayPrimaries does not hold exactly three ColorPrimary values.",
    example: Some("<MasteringDisplayPrimaries><ColorPrimary>…</ColorPrimary><ColorPrimary>…</ColorPrimary></MasteringDisplayPrimaries>"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "C.2", Shall),
        checked(E::V2020, "B.2", Shall),
        checked(E::V2023, "B.2", Shall),
        checked(E::V2026, "B.2", Shall),
    ],
};

/// The mastering display primaries are not in the recommended order.
pub static MasteringDisplayPrimariesOrder: Rule<E> = Rule {
    name: "MasteringDisplayPrimariesOrder",
    category: Category::Video,
    description: "The three mastering display primaries are not ordered largest x first, largest y second, the other third.",
    example: Some("<MasteringDisplayPrimaries><ColorPrimary><X>7500</X><Y>3000</Y></ColorPrimary>…</MasteringDisplayPrimaries>  <!-- blue first -->"),
    editions: &[
        absent(E::V2014).verified(),
        checked(E::V2016, "C.2", Should),
        checked(E::V2020, "B.2", Should),
        checked(E::V2023, "B.2", Should),
        checked(E::V2026, "B.2", Should),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &ColorSystem,
    &BlackRefLevel,
    &WhiteRefLevel,
    &ColorRange,
    &ApplicationIdentification,
    &AppIdMismatch,
    &ComponentRefValues,
    &MaxCLLMaxFALL,
    &MaxCLLMaxFALLRepeated,
    &FrameRate,
    &Resolution,
    &RequiredStoredWidth,
    &RequiredStoredHeight,
    &RequiredSampleRate,
    &RequiredFrameLayout,
    &RequiredColorPrimaries,
    &RequiredTransferCharacteristic,
    &RequiredPictureCompression,
    &RequiredComponentDepth,
    &AlphaTransparency,
    &CodingEquationsMissing,
    &ColorPrimariesMissing,
    &FieldDominance,
    &FrameLayout,
    &FrameLayoutInterlaced,
    &StereoscopicInterlaced,
    &ImageAlignmentOffset,
    &ImageEndOffset,
    &ImageStartOffset,
    &SampledHeight,
    &SampledWidth,
    &SampledXOffset,
    &SampledYOffset,
    &StoredF2Offset,
    &TransferCharacteristicMissing,
    &TransferCharacteristicUnknown,
    &CodingEquationsUnknown,
    &ColorPrimariesUnknown,
    &J2KRequired,
    &AlphaMaxRef,
    &AlphaMinRef,
    &ComponentMaxRef,
    &ComponentMinRef,
    &Palette,
    &PaletteLayout,
    &ScanningDirection,
    &AlphaSampleDepth,
    &ColorSiting,
    &ComponentDepth,
    &HorizontalSubsampling,
    &PaddingBits,
    &ReversedByteOrder,
    &VerticalSubsampling,
    &CodingStyle,
    &J2CLayout,
    &Jpeg2000SubDescriptor,
    &J2KHtNotAllowed,
    &J2K4KResolution,
    &J2K2KResolution,
    &J2KBcpResolution,
    &J2KProfileNotAllowed,
    &HomogeneousImageEssence,
    &SegmentDurationMultiple,
    &J2KExtendedCapabilities,
    &HtIrvParameterBMax,
    &HtIrvParameterBRecommended,
    &J2K8KResolution,
    &RefLevelMissing,
    &DisplayF2Offset,
    &J2CLayoutValue,
    &PictureEssenceCoding,
    &HtCodestreamConstraints,
    &StoredSize,
    &FrameNotOneCodestream,
    &CodestreamSubDescriptorMismatch,
    &ComponentDepthValue,
    &WrappingNotP1,
    &WrappingNotI1,
    &PictureElementNumber,
    &Jpeg2000SubDescriptorMissing,
    &DescriptorNotCdciOrRgba,
    &Sampling444,
    &Sampling422,
    &ComponentOrder,
    &RgbaDescriptorSubsampled,
    &HtTlmMissing,
    &HtPocPresent,
    &HtPpmPresent,
    &HtTileParts,
    &HtParameterBAboveTable,
    &HtParameterBBelowTable,
    &CodestreamProfileNotListed,
    &CodestreamProfileConstraints,
    &OperatingLevelSamplingRate,
    &OperatingLevelBitRate,
    &InterlacedLinesOdd,
    &PictureEssenceCodingRsiz,
    &DisplayF2OffsetProgressive,
    &MasteringDisplayAllOrNone,
    &MasteringDisplayNotAllowed,
    &ColorPrimaryValue,
    &ThreeColorPrimariesCount,
    &MasteringDisplayPrimariesOrder,
];
