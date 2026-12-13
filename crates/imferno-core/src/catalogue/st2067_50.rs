//! Rule table: SMPTE ST 2067-50 (Application #5 ACES).
//!
//! One edition is published, ST 2067-50:2018. It normatively references
//! ST 2065-5:2016 (§5.2: "An Image Track File shall conform to SMPTE ST
//! 2065-5"), ST 2067-2:2016 (§5.1) and ST 2067-21:2016 (§8.2.4.5–8.2.4.8).
//! Rules that rest on an ST 2065-5:2016 requirement carry the ST 2067-50
//! clause that makes it apply (§5.2, or §8.2.1 for frame wrapping) and say
//! which ST 2065-5:2016 table or clause they check.
//!
//! The descriptor rules are checked on the CPL copy of the Image Track
//! File's descriptor: ST 2067-2:2016 §6.8 requires the entire File
//! Descriptor, Sub Descriptors included, to be mapped into the CPL
//! EssenceDescriptor. What only the essence shows (the ACES images, the
//! Target Frame files) is not checked; the validator says so with
//! `IMFERNO:Cpl/ApplicationNotFullyValidated`.
//!
//! Every row checked against the text of ST 2067-50:2018 and ST
//! 2065-5:2016.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-50 (Application #5 ACES) imferno knows.
    pub enum St2067_50Edition for Spec::St2067_50 {
        V2018 => "2018",
    }
}

impl St2067_50Edition {
    /// Human-readable edition name.
    pub fn name(&self) -> &'static str {
        match self {
            Self::V2018 => "ST 2067-50:2018",
        }
    }

    /// The value §9.1 Table 15 requires ApplicationIdentification to include.
    pub fn application_identification_uri(&self) -> &'static str {
        match self {
            Self::V2018 => "http://www.smpte-ra.org/ns/2067-50/2017",
        }
    }

    /// The edition whose ApplicationIdentification value is `uri`.
    pub fn from_application_identification(uri: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|e| e.application_identification_uri() == uri)
    }
}

type E = St2067_50Edition;

/// The ApplicationIdentification does not include the Application #5 value.
pub static ApplicationIdentification: Rule<E> = Rule {
    name: "ApplicationIdentification",
    category: Category::Metadata,
    description: "The ApplicationIdentification element shall include the value of Table 15 (§9.1).",
    example: Some("<ApplicationIdentification>http://www.smpte-ra.org/schemas/2067-20/2016</ApplicationIdentification>  <!-- validated as Application #5 -->"),
    editions: &[checked(E::V2018, "9.1", Shall).interpret(
        "Reported only when Application #5 is validated for a CPL that does not list its value (the element absent, or the value not among its items): a CPL that lists it is the one that selects this validator.",
        None,
    )],
};

/// A Main Image Resource uses an essence descriptor other than RGBA.
pub static ImageDescriptorNotRgba: Rule<E> = Rule {
    name: "ImageDescriptorNotRgba",
    category: Category::Video,
    description: "The Top-Level File Package of an Image Track File shall reference an RGBA Picture Essence Descriptor (§8.2.1).",
    example: Some("<EssenceDescriptor><Id>…</Id><r0:CDCIDescriptor>…</r0:CDCIDescriptor></EssenceDescriptor>  <!-- used by a MainImageSequence Resource -->"),
    editions: &[checked(E::V2018, "8.2.1", Shall).interpret(
        "Checked on the EssenceDescriptor each MainImageSequence Resource (or stereoscopic eye) names in SourceEncoding. For such a descriptor only the essence container, the picture essence coding, the transfer characteristic and the color primaries are checked further; the other item rules describe how an ACES RGBA descriptor is filled in.",
        None,
    )],
};

/// The essence container is not frame-wrapped ACES.
pub static EssenceContainer: Rule<E> = Rule {
    name: "EssenceContainer",
    category: Category::Container,
    description: "The image essence shall be frame-wrapped as specified in ST 2065-5 (§8.2.1): the descriptor's ContainerFormat shall be the MXF-GC Frame-wrapped ACES Pictures label 060e2b34.0401010d.0d010301.02190100 (ST 2065-5:2016 §8.1, Table 5).",
    example: Some("<r1:ContainerFormat>urn:smpte:ul:060e2b34.0401010d.0d010301.02190200</r1:ContainerFormat>  <!-- clip-wrapped -->"),
    editions: &[checked(E::V2018, "8.2.1", Shall).interpret(
        "Byte 8 (registry version) of the label is not compared. An absent ContainerFormat is reported as well: the Essence Container item is required in every File Descriptor (ST 377-1) and ST 2067-2:2016 §6.8 maps the whole descriptor into the CPL.",
        None,
    )],
};

/// Picture Essence Coding is not an ACES picture coding label.
pub static PictureEssenceCoding: Rule<E> = Rule {
    name: "PictureEssenceCoding",
    category: Category::Encoding,
    description: "An Image Track File shall conform to ST 2065-5 (§5.2), whose Picture Essence Coding item shall be present and shall be the ACES uncompressed monoscopic label without alpha (060e2b34.0401010d.04010202.03040100) or with alpha (….03040200) (ST 2065-5:2016 §8.2, Table 10).",
    example: Some("<r1:PictureCompression>urn:smpte:ul:060e2b34.0401010d.04010202.03010114</r1:PictureCompression>  <!-- JPEG 2000 -->"),
    editions: &[checked(E::V2018, "5.2", Shall).interpret(
        "Byte 8 (registry version) of the label is not compared. Whether the label's alpha matches the channels of the ACES images is not checked: the images are not read.",
        None,
    )],
};

/// Transfer Characteristic is absent or not linear.
pub static TransferCharacteristic: Rule<E> = Rule {
    name: "TransferCharacteristic",
    category: Category::Video,
    description: "An Image Track File shall conform to ST 2065-5 (§5.2), whose Transfer Characteristic item shall be present and shall be the linear label 060e2b34.04010106.04010101.01060000 (ST 2065-5:2016 §10.2.5, Table 10).",
    example: Some("<r1:TransferCharacteristic>urn:smpte:ul:060e2b34.04010101.04010101.01020000</r1:TransferCharacteristic>  <!-- BT.709 -->"),
    editions: &[checked(E::V2018, "5.2", Shall).interpret(
        "Byte 8 (registry version) of the label is not compared.",
        None,
    )],
};

/// Color Primaries are absent or not the ACES primaries.
pub static ColorPrimaries: Rule<E> = Rule {
    name: "ColorPrimaries",
    category: Category::Video,
    description: "An Image Track File shall conform to ST 2065-5 (§5.2), whose Color Primaries item shall be present and shall be the ACES label 060e2b34.0401010d.04010101.03070000 (ST 2065-5:2016 §10.2.6, Table 10); the RGB values are ACES tristimulus values (COLOR.APP5.AP0 of clause 6.3.6).",
    example: Some("<r1:ColorPrimaries>urn:smpte:ul:060e2b34.04010106.04010101.03030000</r1:ColorPrimaries>  <!-- BT.709 -->"),
    editions: &[checked(E::V2018, "5.2", Shall).interpret(
        "Byte 8 (registry version) of the label is not compared.",
        None,
    )],
};

/// A descriptor item ST 2065-5 does not allow is present.
pub static DescriptorItemNotAllowed: Rule<E> = Rule {
    name: "DescriptorItemNotAllowed",
    category: Category::Video,
    description: "An Image Track File shall conform to ST 2065-5 (§5.2), under which these descriptor items shall not be present: Signal Standard, StoredF2Offset, DisplayF2Offset, Active Format Descriptor, Alpha Transparency, Image Alignment Offset, Image Start Offset, Image End Offset, FieldDominance, Coding Equations (ST 2065-5:2016 Table 10) and Component Max Ref, Component Min Ref, Alpha Max Ref, Alpha Min Ref, Palette, PaletteLayout (Table 16).",
    example: Some("<r1:AlphaTransparency>MinValueTransparent</r1:AlphaTransparency>"),
    editions: &[checked(E::V2018, "5.2", Shall).interpret(
        "ST 2067-50:2018 references ST 2065-5:2016 (dated), so its Tables 10 and 16 apply; the 2023 edition of ST 2065-5 says Signal Standard, Active Format Descriptor and Coding Equations shall be ignored instead, but that edition is not the one Application #5 references.",
        None,
    )],
};

/// Frame Layout is not full frame.
pub static FrameLayout: Rule<E> = Rule {
    name: "FrameLayout",
    category: Category::Video,
    description: "An Image Track File shall conform to ST 2065-5 (§5.2), whose Frame Layout item shall be 00h, full frame (ST 2065-5:2016 Table 10).",
    example: Some("<r1:FrameLayout>SeparateFields</r1:FrameLayout>"),
    editions: &[checked(E::V2018, "5.2", Shall).interpret(
        "An absent Frame Layout is reported as well: ST 2065-5:2016 Table 10 requires the value 00h, so the item has to be there (ST 377-1 marks it Best Effort only), and ST 2067-2:2016 §6.8 maps the whole descriptor into the CPL.",
        None,
    )],
};

/// The sampled area is not the stored area.
pub static SampledArea: Rule<E> = Rule {
    name: "SampledArea",
    category: Category::Video,
    description: "An Image Track File shall conform to ST 2065-5 (§5.2), under which Sampled Width and Sampled Height shall be absent or equal to Stored Width and Stored Height, and SampledXOffset and SampledYOffset absent or 0 (ST 2065-5:2016 Table 10).",
    example: Some("<r1:StoredWidth>3840</r1:StoredWidth><r1:SampledWidth>3820</r1:SampledWidth>"),
    editions: &[checked(E::V2018, "5.2", Shall)],
};

/// Video Line Map is absent or not {0, 0}.
pub static VideoLineMap: Rule<E> = Rule {
    name: "VideoLineMap",
    category: Category::Video,
    description: "An Image Track File shall conform to ST 2065-5 (§5.2), whose Video Line Map item shall be present and equal to {00h, 00h} (ST 2065-5:2016 Table 10).",
    example: Some("<r1:VideoLineMap><r2:Int32>1</r2:Int32><r2:Int32>0</r2:Int32></r1:VideoLineMap>"),
    editions: &[checked(E::V2018, "5.2", Shall).interpret(
        "ST 2067-50:2018 references ST 2065-5:2016, so its Table 10 applies; the 2023 edition of ST 2065-5 says the item shall be ignored instead, but that edition is not the one Application #5 references.",
        None,
    )],
};

/// Scanning Direction is absent or not 00h.
pub static ScanningDirection: Rule<E> = Rule {
    name: "ScanningDirection",
    category: Category::Video,
    description: "An Image Track File shall conform to ST 2065-5 (§5.2), whose ScanningDirection item shall be present and equal to 00h, left to right and top to bottom (ST 2065-5:2016 Table 16).",
    example: Some("<r0:RGBADescriptor>…</r0:RGBADescriptor>  <!-- no ScanningDirection -->"),
    editions: &[checked(E::V2018, "5.2", Shall)],
};

/// Pixel Layout is not the B, G, R or A, B, G, R half-float layout.
pub static PixelLayout: Rule<E> = Rule {
    name: "PixelLayout",
    category: Category::Video,
    description: "An Image Track File shall conform to ST 2065-5 (§5.2), whose PixelLayout item shall be {'B',253,'G',253,'R',253,0,…} for ACES images with channels B, G, R, or {'A',253,'B',253,'G',253,'R',253,0,…} with channels A, B, G, R (ST 2065-5:2016 §10.3.1).",
    example: Some("<r1:PixelLayout><r2:RGBAComponent><r2:Code>CompRed</r2:Code><r2:ComponentSize>16</r2:ComponentSize></r2:RGBAComponent>…</r1:PixelLayout>"),
    editions: &[checked(E::V2018, "5.2", Shall).interpret(
        "Checked against the two layouts; whether the layout matches the channels of the ACES images is not checked, the images are not read. Trailing CompNull entries of size 0 stand for the zero bytes. An absent PixelLayout is reported as well: ST 2065-5:2016 §10.3.1 requires one of the two values, so the item has to be there (ST 377-1 marks it Best Effort only), and ST 2067-2:2016 §6.8 maps the whole descriptor into the CPL.",
        None,
    )],
};

/// No ContainerConstraintsSubDescriptor on the image descriptor.
pub static ContainerConstraintsSubDescriptorMissing: Rule<E> = Rule {
    name: "ContainerConstraintsSubDescriptorMissing",
    category: Category::Container,
    description: "An Image Track File shall conform to ST 2065-5 (§5.2), whose essence container shall conform to ST 379-2 (ST 2065-5:2016 §5); an ST 379-2 encoder shall add a ContainerConstraintsSubDescriptor to the SubDescriptors of the top-most File Descriptor (ST 379-2:2010 §7).",
    example: Some("<r1:SubDescriptors><r0:ACESPictureSubDescriptor>…</r0:ACESPictureSubDescriptor></r1:SubDescriptors>"),
    editions: &[checked(E::V2018, "5.2", Shall).interpret(
        "Checked on the CPL copy of the descriptor: ST 2067-2:2016 §6.8 maps the File Descriptor including its Sub Descriptors into the CPL, so a sub-descriptor missing there is missing in the Track File or was left out of the CPL; either breaks a shall.",
        None,
    )],
};

/// The frame rate is not n/d with n and d greater than zero.
pub static FrameRate: Rule<E> = Rule {
    name: "FrameRate",
    category: Category::Timing,
    description: "The frame rate shall be a rational number n/d, with n and d both UInt32 values greater than zero (§6.3.3).",
    example: Some("<r1:SampleRate>0/1</r1:SampleRate>"),
    editions: &[checked(E::V2018, "6.3.3", Shall).interpret(
        "Checked on the SampleRate of the image descriptor (ST 2065-5:2016 §10.2.1 sets it to the edit rate) and the Edit Rate of the MainImageSequence Resources.",
        None,
    )],
};

/// The image essence characteristics change within the composition.
pub static HomogeneousImageEssence: Rule<E> = Rule {
    name: "HomogeneousImageEssence",
    category: Category::Video,
    description: "Within a composition, all image essence characteristics of clause 6.2 shall remain constant (§9.2): frame width and height, pixel encoding, frame structure, stereoscopy, frame rate, sampling, colour components and colorimetry.",
    example: Some("Two Main Image Resources whose descriptors have StoredWidth 3840 and 4096."),
    editions: &[checked(E::V2018, "9.2", Shall).interpret(
        "Compared across the image descriptors the Main Image Resources use: Stored Width and Height, Frame Layout, SampleRate, PixelLayout (colour components and sampling), Picture Essence Coding, Transfer Characteristic and Color Primaries; and stereoscopic against monoscopic Resources. Items the Track Files carry but the CPL does not (the ACES image headers) are not compared.",
        None,
    )],
};

/// A Segment does not hold a whole number of audio samples.
pub static SegmentDuration: Rule<E> = Rule {
    name: "SegmentDuration",
    category: Category::Timing,
    description: "If the average number of audio samples per Composition Edit Unit is not an integer, each Segment shall last a whole number of audio samples (§9.4).",
    example: Some("<EditRate>30000 1001</EditRate>  <!-- 48 kHz audio, a 7-frame Segment holds 11211.2 samples -->"),
    editions: &[checked(E::V2018, "9.4", Shall).interpret(
        "The audio sample rates are the AudioSampleRate items of the WAVE PCM and IAB descriptors in the CPL; audio in other descriptors (MGA among them) is not considered. A Segment lasts as long as its first MainImageSequence: the sum over its Resources of (SourceDuration, or IntrinsicDuration minus EntryPoint) times RepeatCount.",
        None,
    )],
};

/// Some, but not all, ACES Mastering Display items are present.
pub static MasteringDisplayItems: Rule<E> = Rule {
    name: "MasteringDisplayItems",
    category: Category::Video,
    description: "Either all or none of ACES Mastering Display Primaries, White Point Chromaticity, Maximum Luminance and Minimum Luminance shall be present in an ACES Picture SubDescriptor (§8.2.4.1).",
    example: Some("<r0:ACESPictureSubDescriptor><r1:ACESMasteringDisplayMaximumLuminance>1000000</r1:ACESMasteringDisplayMaximumLuminance></r0:ACESPictureSubDescriptor>"),
    editions: &[checked(E::V2018, "8.2.4.1", Shall).interpret(
        "Presence only: the syntax and semantics of the values (ST 2067-21:2016 Mastering Display items, §8.2.4.5–8.2.4.8) are not checked.",
        None,
    )],
};

/// More than 500 Target Frames in one Image Track File.
pub static TargetFrameCount: Rule<E> = Rule {
    name: "TargetFrameCount",
    category: Category::Container,
    description: "There shall be no more than 500 Target Frames per Image Track File (§8.2.1).",
    example: Some("An RGBA descriptor with 501 TargetFrameSubDescriptors."),
    editions: &[checked(E::V2018, "8.2.1", Shall).interpret(
        "Counted as the TargetFrameSubDescriptors of the descriptor: there is one per Target Frame Ancillary Resource (§8.2.5.1). The Generic Stream Partitions themselves are not read.",
        None,
    )],
};

/// A Target Frame SubDescriptor lacks a required item.
pub static TargetFrameItemsMissing: Rule<E> = Rule {
    name: "TargetFrameItemsMissing",
    category: Category::Container,
    description: "A Target Frame SubDescriptor shall contain the items of Table 7 (§8.2.5.3): Target Frame Ancillary Resource ID, Media Type, Target Frame Index, Target Frame Transfer Characteristic, Target Frame Color Primaries, Target Frame Component Max Ref, Target Frame Component Min Ref and Target Frame Essence Stream ID.",
    example: Some("<r0:TargetFrameSubDescriptor><r1:MediaType>image/tiff</r1:MediaType></r0:TargetFrameSubDescriptor>"),
    editions: &[checked(E::V2018, "8.2.5.3", Shall).interpret(
        "The items Table 7 marks required are checked; ACES Picture SubDescriptor Instance ID and Target Frame Viewing Environment are optional.",
        None,
    )],
};

/// The Ancillary Resource ID is not a version 5 UUID.
pub static TargetFrameAncillaryResourceId: Rule<E> = Rule {
    name: "TargetFrameAncillaryResourceId",
    category: Category::Container,
    description: "The Target Frame Ancillary Resource ID shall be a version 5 UUID (§8.2.5.4).",
    example: Some("<r1:TargetFrameAncillaryResourceID>urn:uuid:95bd2921-d072-4155-a5d3-4e36a2b8da6a</r1:TargetFrameAncillaryResourceID>  <!-- version 4 -->"),
    editions: &[checked(E::V2018, "8.2.5.4", Shall).interpret(
        "Only the UUID version is checked; that it is the SHA-1 name-based UUID of the Target Frame file is not, as the Ancillary Resource is not read.",
        None,
    )],
};

/// The Media Type is not image/tiff or image/png.
pub static TargetFrameMediaType: Rule<E> = Rule {
    name: "TargetFrameMediaType",
    category: Category::Container,
    description:
        "The Media Type of a Target Frame shall be image/tiff or image/png (§8.2.5.5, Table 8).",
    example: Some("<r1:MediaType>image/jpeg</r1:MediaType>"),
    editions: &[checked(E::V2018, "8.2.5.5", Shall)],
};

/// The Target Frame Index points past the image essence.
pub static TargetFrameIndex: Rule<E> = Rule {
    name: "TargetFrameIndex",
    category: Category::Container,
    description: "The Target Frame Index shall be the index, counted from zero, of a frame of the image essence (§8.2.5.6).",
    example: Some("<r1:TargetFrameIndex>4</r1:TargetFrameIndex>  <!-- the essence has 4 frames: 0 to 3 -->"),
    editions: &[checked(E::V2018, "8.2.5.6", Shall).interpret(
        "The essence length is the IntrinsicDuration of the Resources that use the descriptor. An index that is no number is reported as well.",
        None,
    )],
};

/// The ACES Picture SubDescriptor Instance ID names no ACES Picture SubDescriptor.
pub static TargetFrameAcesReference: Rule<E> = Rule {
    name: "TargetFrameAcesReference",
    category: Category::Reference,
    description: "If present, the ACES Picture SubDescriptor Instance ID of a Target Frame SubDescriptor shall be the Instance ID of an ACES Picture SubDescriptor (§8.2.5.9).",
    example: Some("<r1:ACESPictureSubDescriptorInstanceID>urn:uuid:00000000-0000-0000-0000-000000000000</r1:ACESPictureSubDescriptorInstanceID>"),
    editions: &[checked(E::V2018, "8.2.5.9", Shall).interpret(
        "Looked up among the ACES Picture SubDescriptors of the same descriptor.",
        None,
    )],
};

/// The Viewing Environment is not one of the Table 12-14 labels.
pub static TargetFrameViewingEnvironment: Rule<E> = Rule {
    name: "TargetFrameViewingEnvironment",
    category: Category::Container,
    description: "If present, the Target Frame Viewing Environment shall be the label of Table 12 (theatrical), Table 13 (HDTV) or Table 14 (HDR) (§8.2.5.10).",
    example: Some("<r1:TargetFrameViewingEnvironment>urn:smpte:ul:060e2b34.0401010d.04100101.01000000</r1:TargetFrameViewingEnvironment>  <!-- the node label -->"),
    editions: &[checked(E::V2018, "8.2.5.10", Shall).interpret(
        "Byte 8 (registry version) of the label is not compared.",
        None,
    )],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &ApplicationIdentification,
    &ImageDescriptorNotRgba,
    &EssenceContainer,
    &PictureEssenceCoding,
    &TransferCharacteristic,
    &ColorPrimaries,
    &DescriptorItemNotAllowed,
    &FrameLayout,
    &SampledArea,
    &VideoLineMap,
    &ScanningDirection,
    &PixelLayout,
    &ContainerConstraintsSubDescriptorMissing,
    &FrameRate,
    &HomogeneousImageEssence,
    &SegmentDuration,
    &MasteringDisplayItems,
    &TargetFrameCount,
    &TargetFrameItemsMissing,
    &TargetFrameAncillaryResourceId,
    &TargetFrameMediaType,
    &TargetFrameIndex,
    &TargetFrameAcesReference,
    &TargetFrameViewingEnvironment,
    &TargetFrameStreamMissing,
    &TargetFrameSubDescriptorCount,
    &TargetFrameFileFormat,
    &TargetFrameNotPng,
    &TargetFramePng,
    &TargetFrameTiffHeader,
    &TargetFrameTiffFields,
];

/// A Target Frame SubDescriptor names no Generic Stream partition of its own.
pub static TargetFrameStreamMissing: Rule<E> = Rule {
    name: "TargetFrameStreamMissing",
    category: Category::Video,
    description: "Each Target Frame shall be an Ancillary Resource in its own Generic Stream Partition (§8.2.1).",
    example: Some("A Target Frame SubDescriptor with TargetFrameEssenceStreamID 3 in a Track File without a Generic Stream partition of BodySID 3."),
    editions: &[checked(E::V2018, "8.2.1", Shall).interpret(
        "Each Target Frame SubDescriptor's TargetFrameEssenceStreamID has to be the BodySID of a Generic Stream partition of the Track File, and no two SubDescriptors share one. Checked on the Image Track File's header metadata and partition packs; the Ancillary Resource wrapping inside the partition (ST 429-5) is not checked.",
        None,
    )],
};

/// The Track File has more or fewer Target Frame resources than SubDescriptors.
pub static TargetFrameSubDescriptorCount: Rule<E> = Rule {
    name: "TargetFrameSubDescriptorCount",
    category: Category::Video,
    description: "If the Track File contains Target Frame Ancillary Resources, the RGBA Picture Essence Descriptor shall contain the same number of strong references to Target Frame SubDescriptors (§8.2.5.1).",
    example: Some("An Image Track File with two Generic Stream partitions holding PNG Target Frames and one Target Frame SubDescriptor."),
    editions: &[checked(E::V2018, "8.2.5.1", Shall).interpret(
        "Every Generic Stream partition of an Image Track File is taken as a Target Frame Ancillary Resource (Application #5 defines no other). Their number has to equal the number of Target Frame SubDescriptors in the header metadata.",
        None,
    )],
};

/// A Target Frame is neither TIFF nor PNG, or not of its Media Type.
pub static TargetFrameFileFormat: Rule<E> = Rule {
    name: "TargetFrameFileFormat",
    category: Category::Video,
    description: "Target Frames shall be either encoded in TIFF, as defined in Annex C, or in PNG, as defined in Annex B (§7.2).",
    example: Some("A Target Frame resource that starts with the JPEG signature FF D8 FF."),
    editions: &[checked(E::V2018, "7.2", Shall).interpret(
        "The first bytes of each Target Frame resource are read: a PNG signature or a TIFF header (II or MM). The format found has to be the one the SubDescriptor's Media Type names (image/png, image/tiff). The requirements of Annexes B and C are TargetFrameNotPng, TargetFramePng, TargetFrameTiffHeader and TargetFrameTiffFields.",
        None,
    )],
};

/// A PNG Target Frame is not a PNG file as ISO 15948 defines it.
pub static TargetFrameNotPng: Rule<E> = Rule {
    name: "TargetFrameNotPng",
    category: Category::Video,
    description: "A Target Frame in PNG format shall be a PNG file as ISO/IEC 15948:2004 defines it (§B.1).",
    example: Some("A PNG Target Frame one of whose chunks has a wrong CRC."),
    editions: &[checked(E::V2018, "B.1", Shall).interpret(
        "ISO/IEC 15948:2004 is the ISO publication of the W3C PNG Specification, Second Edition; the W3C text names it ISO/IEC 15948:2003 and says the two have the same content apart from the cover page and boilerplate. Checked on each Target Frame resource that starts with the PNG signature (one that does not is TargetFrameFileFormat). Each is read whole up to 64 MiB; of a larger file only the first 64 MiB are checked: image data that does not end within them is not inflated, and the bytes after them are not read. Checked: each chunk's length, its type of four letters with an uppercase third letter, and its CRC; IHDR first, once, 13 bytes, with a non-zero size, compression and filter method 0; the order and counts Table 5.3 gives the critical chunks and the ancillary chunks it lists; no tRNS chunk for colour types 4 and 6; at least one IDAT chunk, all consecutive; IEND last, empty, with nothing after it; and the image data: the IDAT data together is one zlib datastream (deflate, a window of at most 32768 bytes, no preset dictionary, a matching Adler-32) that inflates to exactly the size IHDR gives, one filter type byte (0 to 4) per scanline. What Table 22 constrains is TargetFramePng and is not reported again here: a bit depth the colour type does not allow and an interlace method other than 0 and 1 (each only when Table 22 reports that field), the palette, and the order, count or content of a PLTE, gAMA, iCCP or sRGB chunk. A broken chunk is still reported here even when Table 22 forbids it: a wrong CRC, a bad length or type, or a resource that ends inside the chunk. Each fault in the IHDR fields is reported on its own. When the first chunk is not a complete IHDR chunk, Table 22 is not checked further, and everything this check finds is reported here. The field values of the ancillary chunks Table 22 allows are checked where PNG states them as a requirement or a limit (tRNS and bKGD sample values within the bit depth by §15.2.1), as ST2067-2 TimedTextImageNotPng checks them (at most 16 MiB of zTXt and iTXt data inflated per image); a field fault of a chunk Table 22 forbids is left to TargetFramePng. Not checked: the pixels themselves. Image data that inflates to more than 1 GiB is not checked to its end.",
        None,
    )],
};

/// A PNG Target Frame does not meet the constraints of Table 22 (Annex B.2).
pub static TargetFramePng: Rule<E> = Rule {
    name: "TargetFramePng",
    category: Category::Video,
    description: "PNG chunks shall be constrained as defined in Table 22: IHDR bit depth 16, colour type 2 or 6, no interlace; no PLTE, gAMA, iCCP or sRGB chunk (§B.2).",
    example: Some("A PNG Target Frame with bit depth 8 and an sRGB chunk."),
    editions: &[checked(E::V2018, "B.2", Shall).interpret(
        "The IHDR chunk and the chunk types of the PNG resource are read. A cHRM chunk is allowed (decoders ignore it). A resource whose first chunk is not a complete IHDR chunk is TargetFrameNotPng; Table 22 is then not checked further, neither the IHDR fields nor the chunk types.",
        None,
    )],
};

/// A TIFF Target Frame is not big-endian or has more than one image file directory.
pub static TargetFrameTiffHeader: Rule<E> = Rule {
    name: "TargetFrameTiffHeader",
    category: Category::Video,
    description: "A TIFF Target Frame shall use big-endian byte order (MM) and convey the main image in one image subfile with one Image File Directory (§C.1).",
    example: Some("A TIFF Target Frame that starts with II (little-endian)."),
    editions: &[checked(E::V2018, "C.1", Shall).interpret(
        "The TIFF header and the first Image File Directory are read: the byte order has to be MM and the offset of the next directory 0. Whether the image is mapped as a full color image of ISO 12639 is not checked beyond the fields of Table 23 (TargetFrameTiffFields).",
        None,
    )],
};

/// A TIFF Target Frame lacks a mandatory field or has another value.
pub static TargetFrameTiffFields: Rule<E> = Rule {
    name: "TargetFrameTiffFields",
    category: Category::Video,
    description: "The TIFF fields of Table 23 shall be included in the Image File Directory of a Target Frame, set to the indicated values (§C.2).",
    example: Some("A TIFF Target Frame whose Compression field is 5 (LZW)."),
    editions: &[checked(E::V2018, "C.2", Shall).interpret(
        "Checked on the first Image File Directory of a big-endian TIFF: ImageWidth and ImageLength present, BitsPerSample 16 for every sample, Compression 1, PhotometricInterpretation 2, Orientation 1, SamplesPerPixel 3 or 4, RowsPerStrip equal to ImageLength, StripByteCounts equal to ImageWidth x ImageLength x 2 x SamplesPerPixel, PlanarConfiguration 1. Whether additional fields affect the interpretation is not checked.",
        None,
    )],
};
