//! Rule table: SMPTE ST 2067-201 (IAB Level 0 Plug-in).
//!
//! Every row checked against the text of its edition (C1/C4).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{Shall, Should};
use crate::diagnostics::rule::{absent, checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-201 (IAB Level 0 Plug-in) imferno knows.
    pub enum St2067_201Edition for Spec::St2067_201 {
        V2019 => "2019",
        V2021 => "2021",
        V2026 => "2026",
    }
}

type E = St2067_201Edition;

/// IABEssenceDescriptor: Codec item shall not be present (§5.9).
pub static CodecForbidden: Rule<E> = Rule {
    name: "CodecForbidden",
    category: Category::Audio,
    description: "IABEssenceDescriptor: Codec item shall not be present (§5.9).",
    example: Some(
        "IABEssenceDescriptor with a non-empty Codec UL — ST 2067-201 forbids the item entirely.",
    ),
    editions: &[
        checked(E::V2019, "5.9", Shall),
        checked(E::V2021, "5.9", Shall),
        checked(E::V2026, "5.9", Shall),
    ],
};

/// IABEssenceDescriptor: ElectrospatialFormulation, if present, shall be 15 — multi-channel mode default (§5.9).
pub static ElectrospatialFormulationInvalid: Rule<E> = Rule {
    name: "ElectrospatialFormulationInvalid",
    category: Category::Audio,
    description: "IABEssenceDescriptor: ElectrospatialFormulation, if present, shall be 15 — multi-channel mode default (§5.9).",
    example: Some("IABEssenceDescriptor with ElectrospatialFormulation = 1 instead of 15 (multi-channel mode default)."),
    editions: &[
        checked(E::V2019, "5.9", Shall),
        checked(E::V2021, "5.9", Shall),
        checked(E::V2026, "5.9", Shall),
    ],
};

/// IABEssenceDescriptor: QuantizationBits is missing; shall be 24.
pub static QuantizationBitsMissing: Rule<E> = Rule {
    name: "QuantizationBitsMissing",
    category: Category::Audio,
    description: "IABEssenceDescriptor: QuantizationBits is missing; shall be 24.",
    example: Some("IABEssenceDescriptor with no QuantizationBits item."),
    editions: &[
        checked(E::V2019, "5.9", Shall),
        checked(E::V2021, "5.9", Shall),
        checked(E::V2026, "5.9", Shall),
    ],
};

/// IABEssenceDescriptor: QuantizationBits shall be 24.
pub static QuantizationBitsInvalid: Rule<E> = Rule {
    name: "QuantizationBitsInvalid",
    category: Category::Audio,
    description: "IABEssenceDescriptor: QuantizationBits shall be 24.",
    example: Some("IABEssenceDescriptor with QuantizationBits = 16 instead of 24."),
    editions: &[
        checked(E::V2019, "5.9", Shall).interpret("Quantization Bits shall match the bitstream BitDepth (5.9), which 5.6 requires to be 24 bits.", None),
        checked(E::V2021, "5.9", Shall).interpret("Quantization Bits shall match the bitstream BitDepth (5.9), which 5.6 requires to be 24 bits.", None),
        checked(E::V2026, "5.9", Shall).interpret("Quantization Bits shall match the bitstream BitDepth (5.9), which 5.6 requires to be 24 bits.", None),
    ],
};

/// IABEssenceDescriptor: ContainerFormat is missing.
pub static ContainerFormatMissing: Rule<E> = Rule {
    name: "ContainerFormatMissing",
    category: Category::Audio,
    description: "IABEssenceDescriptor: ContainerFormat is missing.",
    example: Some("IABEssenceDescriptor with no ContainerFormat (EssenceContainer) UL."),
    editions: &[
        checked(E::V2019, "5.9", Shall),
        checked(E::V2021, "5.9", Shall),
        checked(E::V2026, "5.9", Shall),
    ],
};

/// IABEssenceDescriptor: ContainerFormat is not the required IAB container UL.
pub static EssenceContainerInvalid: Rule<E> = Rule {
    name: "EssenceContainerInvalid",
    category: Category::Audio,
    description: "IABEssenceDescriptor: ContainerFormat is not the required IAB container UL.",
    example: Some("IABEssenceDescriptor with ContainerFormat = `0d010301.020c0900` (WAV) instead of the IAB frame-wrapped UL."),
    editions: &[
        checked(E::V2019, "5.9", Shall),
        checked(E::V2021, "5.9", Shall),
        checked(E::V2026, "5.9", Shall),
    ],
};

/// IABEssenceDescriptor: AudioSampleRate shall be present (§5.9).
pub static AudioSamplingRateMissing: Rule<E> = Rule {
    name: "AudioSamplingRateMissing",
    category: Category::Audio,
    description: "IABEssenceDescriptor: AudioSampleRate shall be present (§5.9).",
    example: Some("IABEssenceDescriptor with no AudioSampleRate."),
    editions: &[
        checked(E::V2019, "5.9", Shall),
        checked(E::V2021, "5.9", Shall),
        checked(E::V2026, "5.9", Shall),
    ],
};

/// IABEssenceDescriptor: AudioSampleRate shall match the bitstream SampleRate — 48 kHz or 96 kHz per ST 2098-2.
pub static AudioSamplingRateInvalid: Rule<E> = Rule {
    name: "AudioSamplingRateInvalid",
    category: Category::Audio,
    description: "IABEssenceDescriptor: AudioSampleRate shall match the bitstream SampleRate — 48 kHz or 96 kHz per ST 2098-2.",
    example: Some("IABEssenceDescriptor with AudioSampleRate = 44100/1 — not an ST 2098-2 sampling rate (48000/1 or 96000/1)."),
    editions: &[
        checked(E::V2019, "5.9", Shall),
        checked(E::V2021, "5.9", Shall),
        checked(E::V2026, "5.9", Shall),
    ],
};

/// IABEssenceDescriptor: SoundCompression is missing.
pub static SoundCompressionMissing: Rule<E> = Rule {
    name: "SoundCompressionMissing",
    category: Category::Audio,
    description: "IABEssenceDescriptor: SoundCompression is missing.",
    example: Some("IABEssenceDescriptor with no SoundCompression UL."),
    editions: &[
        checked(E::V2019, "5.9", Shall),
        checked(E::V2021, "5.9", Shall),
        checked(E::V2026, "5.9", Shall),
    ],
};

/// IABEssenceDescriptor: SoundCompression is not the required IAB compression UL.
pub static SoundCompressionInvalid: Rule<E> = Rule {
    name: "SoundCompressionInvalid",
    category: Category::Audio,
    description: "IABEssenceDescriptor: SoundCompression is not the required IAB compression UL.",
    example: Some("IABEssenceDescriptor with SoundCompression = uncompressed PCM UL instead of the IAB compression UL."),
    editions: &[
        checked(E::V2019, "5.9", Shall),
        checked(E::V2021, "5.9", Shall),
        checked(E::V2026, "5.9", Shall),
    ],
};

/// IABEssenceDescriptor: ChannelCount shall be the distinguished value 0 (2019 edition).
pub static ChannelCountNotZero: Rule<E> = Rule {
    name: "ChannelCountNotZero",
    category: Category::Audio,
    description: "IABEssenceDescriptor: ChannelCount shall be the distinguished value 0 (2019 edition).",
    example: Some("IABEssenceDescriptor with ChannelCount = 2 — the 2019 edition mandates the distinguished value 0."),
    editions: &[
        checked(E::V2019, "5.9", Shall),
        absent(E::V2021).verified(),
        absent(E::V2026).verified(),
    ],
};

/// IABEssenceDescriptor: IABSoundfieldLabelSubDescriptor shall be present.
pub static SubDescriptorMissing: Rule<E> = Rule {
    name: "SubDescriptorMissing",
    category: Category::Audio,
    description: "IABEssenceDescriptor: IABSoundfieldLabelSubDescriptor shall be present.",
    example: Some("IABEssenceDescriptor with no IABSoundfieldLabelSubDescriptor in its SubDescriptors strong-ref list."),
    editions: &[
        checked(E::V2019, "5.10.2", Shall),
        checked(E::V2021, "5.10.2", Shall),
        checked(E::V2026, "5.10.2", Shall),
    ],
};

/// IABSoundfieldLabelSubDescriptor: MCATagSymbol is missing; shall be "IAB".
pub static MCATagSymbolMissing: Rule<E> = Rule {
    name: "MCATagSymbolMissing",
    category: Category::Audio,
    description: "IABSoundfieldLabelSubDescriptor: MCATagSymbol is missing; shall be \"IAB\".",
    example: Some("IABSoundfieldLabelSubDescriptor with no MCATagSymbol item."),
    editions: &[
        checked(E::V2019, "5.10.4", Shall),
        checked(E::V2021, "5.10.4", Shall),
        checked(E::V2026, "5.10.4", Shall),
    ],
};

/// IABSoundfieldLabelSubDescriptor: MCATagSymbol shall be "IAB".
pub static MCATagSymbolInvalid: Rule<E> = Rule {
    name: "MCATagSymbolInvalid",
    category: Category::Audio,
    description: "IABSoundfieldLabelSubDescriptor: MCATagSymbol shall be \"IAB\".",
    example: Some("IABSoundfieldLabelSubDescriptor with MCATagSymbol = \"71\" instead of \"IAB\"."),
    editions: &[
        checked(E::V2019, "5.10.4", Shall),
        checked(E::V2021, "5.10.4", Shall),
        checked(E::V2026, "5.10.4", Shall),
    ],
};

/// IABSoundfieldLabelSubDescriptor: MCATagName is missing; shall be "IAB".
pub static MCATagNameMissing: Rule<E> = Rule {
    name: "MCATagNameMissing",
    category: Category::Audio,
    description: "IABSoundfieldLabelSubDescriptor: MCATagName is missing; shall be \"IAB\".",
    example: Some("IABSoundfieldLabelSubDescriptor with no MCATagName item."),
    editions: &[
        checked(E::V2019, "5.10.3", Shall),
        checked(E::V2021, "5.10.3", Shall),
        checked(E::V2026, "5.10.3", Shall),
    ],
};

/// IABSoundfieldLabelSubDescriptor: MCATagName shall be "IAB".
pub static MCATagNameInvalid: Rule<E> = Rule {
    name: "MCATagNameInvalid",
    category: Category::Audio,
    description: "IABSoundfieldLabelSubDescriptor: MCATagName shall be \"IAB\".",
    example: Some("IABSoundfieldLabelSubDescriptor with MCATagName = \"Immersive Audio Bitstream\" instead of \"IAB\"."),
    editions: &[
        checked(E::V2019, "5.10.4", Shall),
        checked(E::V2021, "5.10.4", Shall),
        checked(E::V2026, "5.10.4", Shall),
    ],
};

/// IABSoundfieldLabelSubDescriptor: MCALabelDictionaryID is missing.
pub static MCALabelDictionaryIDMissing: Rule<E> = Rule {
    name: "MCALabelDictionaryIDMissing",
    category: Category::Audio,
    description: "IABSoundfieldLabelSubDescriptor: MCALabelDictionaryID is missing.",
    example: Some("IABSoundfieldLabelSubDescriptor with no MCALabelDictionaryID UL."),
    editions: &[
        checked(E::V2019, "5.10.4", Shall),
        checked(E::V2021, "5.10.4", Shall),
        checked(E::V2026, "5.10.4", Shall),
    ],
};

/// IABSoundfieldLabelSubDescriptor: MCALabelDictionaryID is not the required IAB label UL.
pub static MCALabelDictionaryIDInvalid: Rule<E> = Rule {
    name: "MCALabelDictionaryIDInvalid",
    category: Category::Audio,
    description: "IABSoundfieldLabelSubDescriptor: MCALabelDictionaryID is not the required IAB label UL.",
    example: Some("IABSoundfieldLabelSubDescriptor with MCALabelDictionaryID set to a 5.1 surround UL instead of the IAB label UL."),
    editions: &[
        checked(E::V2019, "5.10.4", Shall),
        checked(E::V2021, "5.10.4", Shall),
        checked(E::V2026, "5.10.4", Shall),
    ],
};

/// IABSequence shall contain at least one Resource (§6.2).
pub static IABSequenceNoResources: Rule<E> = Rule {
    name: "IABSequenceNoResources",
    category: Category::Audio,
    description: "IABSequence shall contain at least one Resource (§6.2).",
    example: Some("An IABSequence with an empty `<ResourceList>`."),
    editions: &[
        checked(E::V2019, "6.2", Shall),
        checked(E::V2021, "6.2", Shall),
        checked(E::V2026, "6.2.1", Shall),
    ],
};

/// IABSequence Resource.SourceEncoding does not reference an IABEssenceDescriptor (§6.2).
pub static IABSequenceSourceEncodingInvalid: Rule<E> = Rule {
    name: "IABSequenceSourceEncodingInvalid",
    category: Category::Audio,
    description: "IABSequence Resource.SourceEncoding does not reference an IABEssenceDescriptor (§6.2).",
    example: Some("An IABSequence Resource whose SourceEncoding references a WAVEPCMDescriptor instead of an IABEssenceDescriptor."),
    editions: &[
        checked(E::V2019, "6.2", Shall),
        checked(E::V2021, "6.2", Shall),
        checked(E::V2026, "6.2.1", Shall),
    ],
};

/// IAB Track File shall not contain AudioChannelLabel, SoundfieldGroupLabel or GroupOfSoundfieldGroupsLabel SubDescriptors (§5.10.2).
pub static ForbiddenMCASubDescriptor: Rule<E> = Rule {
    name: "ForbiddenMCASubDescriptor",
    category: Category::Audio,
    description: "IAB Track File shall not contain AudioChannelLabel, SoundfieldGroupLabel or GroupOfSoundfieldGroupsLabel SubDescriptors (§5.10.2).",
    example: Some("IAB Track File header metadata carrying an AudioChannelLabelSubDescriptor alongside the IABSoundfieldLabelSubDescriptor."),
    editions: &[
        checked(E::V2019, "5.10.2", Shall),
        checked(E::V2021, "5.10.2", Shall),
        checked(E::V2026, "5.10.2", Shall),
    ],
};

/// IAB Track File shall contain exactly one IABSoundfieldLabelSubDescriptor (§5.10.2).
pub static SubDescriptorDuplicate: Rule<E> = Rule {
    name: "SubDescriptorDuplicate",
    category: Category::Audio,
    description:
        "IAB Track File shall contain exactly one IABSoundfieldLabelSubDescriptor (§5.10.2).",
    example: Some(
        "IAB Track File header metadata with two IABSoundfieldLabelSubDescriptor instances.",
    ),
    editions: &[
        checked(E::V2019, "5.10.2", Shall),
        checked(E::V2021, "5.10.2", Shall),
        checked(E::V2026, "5.10.2", Shall),
    ],
};

/// MCAChannelID shall not be present in the IAB Soundfield Label SubDescriptor (Annex C.2).
pub static MCAChannelIDForbidden: Rule<E> = Rule {
    name: "MCAChannelIDForbidden",
    category: Category::Audio,
    description: "MCAChannelID shall not be present in the IAB Soundfield Label SubDescriptor (Annex C.2).",
    example: Some("IABSoundfieldLabelSubDescriptor carrying <MCAChannelID>1</MCAChannelID> — the item is excluded by Annex C Table C.1."),
    editions: &[
        checked(E::V2019, "C.2", Shall),
        checked(E::V2021, "C.2", Shall),
        checked(E::V2026, "C.2", Shall),
    ],
};

/// IAB Track File Edit Rate shall be an integer multiple of the Main Image Virtual Track Edit Rate (§6.2).
pub static EditRateNotIntegerMultiple: Rule<E> = Rule {
    name: "EditRateNotIntegerMultiple",
    category: Category::Audio,
    description: "IAB Track File Edit Rate shall be an integer multiple of the Main Image Virtual Track Edit Rate (§6.2).",
    example: Some("IABSequence Resource with EditRate 25/1 against a 24/1 Main Image Virtual Track (25 is not an integer multiple of 24)."),
    editions: &[
        checked(E::V2019, "6.2", Shall),
        checked(E::V2021, "6.2", Shall),
        checked(E::V2026, "6.2.1", Shall),
    ],
};

/// IABSequence Resource EditRate differs from the Sample Rate of its IAB Essence Descriptor (§6.2, §5.4).
pub static ResourceEditRateNotSampleRate: Rule<E> = Rule {
    name: "ResourceEditRateNotSampleRate",
    category: Category::Audio,
    description: "The EditRate of an IABSequence Resource shall equal the Edit Rate of the Essence Track of the referenced IAB Track File (§6.2), which the Single Sound Essence Track clause sets to the Sample Rate of the IAB Essence Descriptor.",
    example: Some("IABSequence Resource with <EditRate>24000 1001</EditRate> whose IABEssenceDescriptor has <SampleRate>25/1</SampleRate>"),
    editions: &[
        checked(E::V2019, "6.2", Shall).interpret("The Essence Track Edit Rate is read through §5.4 as the SampleRate of the IABEssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's descriptor).", None),
        checked(E::V2021, "6.2", Shall).interpret("The Essence Track Edit Rate is read through §5.4 as the SampleRate of the IABEssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's descriptor).", None),
        checked(E::V2026, "6.2.1", Shall).interpret("The Essence Track Edit Rate is read through §5.4 as the SampleRate of the IABEssenceDescriptor the Resource's SourceEncoding references (the CPL copy of the Track File's descriptor).", None),
    ],
};

/// Track File should carry an IABChannelSubDescriptor for each channel of each BedDefinition (§5.10.2; set defined in Annex E).
pub static IabChannelSubDescriptorRecommended: Rule<E> = Rule {
    name: "IabChannelSubDescriptorRecommended",
    category: Category::Audio,
    description: "Track File should carry an IABChannelSubDescriptor for each channel of each BedDefinition (§5.10.2; set defined in Annex E).",
    example: Some("<IABEssenceDescriptor><SubDescriptors><IABSoundfieldLabelSubDescriptor/></SubDescriptors></IABEssenceDescriptor>  <!-- no <IABChannelSubDescriptor> entries -->"),
    editions: &[
        absent(E::V2019).verified(),
        absent(E::V2021).verified(),
        checked(E::V2026, "5.10.2", Should)
            .severity(Severity::Info)
            .reason("The recommendation is per channel of each BedDefinition in the Immersive Audio Bitstream, which imferno does not decode: zero IABChannelSubDescriptors meet it for an object-only bitstream. A notice that the count cannot be checked, not a finding that the recommendation is missed."),
    ],
};

/// The ConformsToSpecifications element (Annex B) shall be present in an IAB Track File (§5.2).
pub static ConformsToSpecificationsMissing: Rule<E> = Rule {
    name: "ConformsToSpecificationsMissing",
    category: Category::Audio,
    description: "IAB Track File: the ConformsToSpecifications element (Annex B) shall be present in the Preface (§5.2).",
    example: Some("IAB Track File whose Preface carries no ConformsToSpecifications batch."),
    editions: &[
        checked(E::V2019, "5.2", Shall),
        checked(E::V2021, "5.2", Shall),
        checked(E::V2026, "5.2", Shall),
    ],
};

/// ConformsToSpecifications shall contain a single instance of the IMF IAB Track File Level 0 UL (§5.2).
pub static ConformsToSpecificationsInvalid: Rule<E> = Rule {
    name: "ConformsToSpecificationsInvalid",
    category: Category::Audio,
    description: "IAB Track File: ConformsToSpecifications shall contain a single instance of the IMF IAB Track File Level 0 UL, urn:smpte:ul:060E2B34.0401010D.01010201.02000000 (§5.2).",
    example: Some("ConformsToSpecifications carrying urn:smpte:ul:060e2b34.0401010d.01010201.03000000 instead of the IMF_IABTrackFileLevel0 UL."),
    editions: &[
        checked(E::V2019, "5.2", Shall).interpret("Other ULs in the batch are allowed (Annex B: each UL identifies a specification the file conforms to); the IMF_IABTrackFileLevel0 UL shall occur exactly once, compared ignoring its version byte (byte 8): byte 8 is the registry version in which the label first appeared, and ST 377-1:2011 §6.3 notes that ST 336 lets parsers ignore the version number.", None),
        checked(E::V2021, "5.2", Shall).interpret("Other ULs in the batch are allowed (Annex B: each UL identifies a specification the file conforms to); the IMF_IABTrackFileLevel0 UL shall occur exactly once, compared ignoring its version byte (byte 8): byte 8 is the registry version in which the label first appeared, and ST 377-1:2019 §6.3 notes that ST 336 lets parsers ignore the version number.", None),
        checked(E::V2026, "5.2", Shall).interpret("Other ULs in the batch are allowed (Annex B: each UL identifies a specification the file conforms to); the IMF_IABTrackFileLevel0 UL shall occur exactly once, compared ignoring its version byte (byte 8): byte 8 is the registry version in which the label first appeared, and ST 377-1:2019 §6.3 notes that ST 336 lets parsers ignore the version number.", None),
    ],
};

/// BitDepth, FrameRate and SampleRate shall remain constant for all IAB Track Files referenced by one IAB Virtual Track (§6.2.1; 2026 §6.2.2).
pub static EssenceNotHomogeneous: Rule<E> = Rule {
    name: "EssenceNotHomogeneous",
    category: Category::Audio,
    description: "BitDepth, FrameRate and SampleRate shall remain constant for all IAB Track Files referenced by a given IAB Virtual Track (Homogeneous Essence).",
    example: Some("One IAB Virtual Track (TrackId) whose Resources reference IABEssenceDescriptors with AudioSampleRate 48000/1 and 96000/1."),
    editions: &[
        checked(E::V2019, "6.2.1", Shall).interpret("Checked on the CPL's IABEssenceDescriptors, which §5.9 ties to the bitstream: QuantizationBits (BitDepth), SampleRate (FrameRate) and AudioSampleRate (SampleRate).", None),
        checked(E::V2021, "6.2.1", Shall).interpret("Checked on the CPL's IABEssenceDescriptors, which §5.9 ties to the bitstream: QuantizationBits (BitDepth), SampleRate (FrameRate) and AudioSampleRate (SampleRate).", None),
        checked(E::V2026, "6.2.2", Shall).interpret("Checked on the CPL's IABEssenceDescriptors, which §5.9 ties to the bitstream: QuantizationBits (BitDepth), SampleRate (FrameRate) and AudioSampleRate (SampleRate).", None),
    ],
};

/// The Essence Track of an IAB Track File is not a Sound Essence Track (§5.4).
pub static EssenceTrackNotSound: Rule<E> = Rule {
    name: "EssenceTrackNotSound",
    category: Category::Audio,
    description: "The Essence Track referencing the Immersive Audio Bitstream shall be a Sound Essence Track (§5.4): the Data Definition of its Sequence is not the Sound Essence Track label.",
    example: Some("The Timeline Track of the top-level File Package has a Sequence whose DataDefinition is the Data Essence Track label."),
    editions: &[
        checked(E::V2019, "5.4", Shall).interpret(ESSENCE_TRACK, None),
        checked(E::V2021, "5.4", Shall).interpret(ESSENCE_TRACK, None),
        checked(E::V2026, "5.4", Shall).interpret(ESSENCE_TRACK, None),
    ],
};

/// The Edit Rate of the Essence Track differs from the Sample Rate of the IAB Essence Descriptor (§5.4).
pub static EssenceTrackEditRateNotSampleRate: Rule<E> = Rule {
    name: "EssenceTrackEditRateNotSampleRate",
    category: Category::Audio,
    description: "The Edit Rate of the Essence Track of an IAB Track File shall equal the Sample Rate of its IAB Essence Descriptor (§5.4).",
    example: Some("A Timeline Track with EditRate 24/1 and an IABEssenceDescriptor with SampleRate 48/1."),
    editions: &[
        checked(E::V2019, "5.4", Shall).interpret(ESSENCE_TRACK, None),
        checked(E::V2021, "5.4", Shall).interpret(ESSENCE_TRACK, None),
        checked(E::V2026, "5.4", Shall).interpret(ESSENCE_TRACK, None),
    ],
};

/// The essence of an IAB Track File is not one Sound Element with the IAB Essence Element Key (§5.5).
pub static EssenceElementInvalid: Rule<E> = Rule {
    name: "EssenceElementInvalid",
    category: Category::Audio,
    description: "The Immersive Audio Bitstream shall be contained in a single Sound Element whose Essence Element Key is IMF_IABEssenceClipWrappedElement, urn:smpte:ul:060E2B34.01020101.0D010301.16cc0Dnn (§5.5): the essence holds another element, no IAB element, or more than one.",
    example: Some("An essence partition holding a WAVE PCM element (…0D010301.16010101) instead of the IAB element."),
    editions: &[
        checked(E::V2019, "5.5", Shall).interpret(ELEMENT_KEY, None),
        checked(E::V2021, "5.5", Shall).interpret(ELEMENT_KEY, None),
        checked(E::V2026, "5.5", Shall).interpret(ELEMENT_KEY, None),
    ],
};

/// The Index Edit Rate of an IAB Track File differs from the Edit Rate of its Essence Track (§5.7).
pub static IndexEditRateMismatch: Rule<E> = Rule {
    name: "IndexEditRateMismatch",
    category: Category::Audio,
    description: "The Index Edit Rate of the index table segments of an IAB Track File shall equal the Edit Rate of its Essence Track (§5.7; 2026: §5.7.1).",
    example: Some("An index table segment with IndexEditRate 48000/1 in a file whose Essence Track has EditRate 24/1."),
    editions: &[
        checked(E::V2019, "5.7", Shall).interpret(INDEX, None),
        checked(E::V2021, "5.7", Shall).interpret(INDEX, None),
        checked(E::V2026, "5.7.1", Shall).interpret(INDEX, None),
    ],
};

/// The index of an IAB Track File does not count the KL of the essence element in the Stream Offset (2026 §5.7.2).
pub static IndexStreamOffsetWithoutKL: Rule<E> = Rule {
    name: "IndexStreamOffsetWithoutKL",
    category: Category::Audio,
    description: "Each Index Entry shall mark the start of an Edit Unit including the Key and Length at the start of the Essence Container (§5.7.2): the Stream Offset of an edit unit is not where its IA frame starts, counted from the start of the Key of the IAB element.",
    example: Some("A clip-wrapped IAB element with a 20-byte key and length, indexed with Stream Offset 0 for the first edit unit."),
    editions: &[
        absent(E::V2019).verified(),
        absent(E::V2021).verified(),
        checked(E::V2026, "5.7.2", Shall).interpret("Checked on every Index Entry: the one of edit unit 0 shall give the size of the Key and Length of the IAB element, and the one of each later edit unit the start of its IA frame (its Preamble tag) plus that size. The frame starts are read by walking the IA frames by their lengths (see BitstreamCharacteristicsChange); an edit unit whose frame was not read is not compared, and edit unit 0 is compared also when no frame was read. Reported once per Track File, at the first edit unit that breaks it. Not checked on an encrypted Track File: its Index Entries point at encrypted triplets (ST 429-6 §10.3), which do not hold the Key and Length of the plaintext element, and §5.7.2 does not say which Stream Offset it asks for there.", None),
    ],
};

/// More than one essence descriptor is associated with the Essence Track of an IAB Track File (§5.9).
pub static DescriptorNotSingle: Rule<E> = Rule {
    name: "DescriptorNotSingle",
    category: Category::Audio,
    description: "A single IAB Essence Descriptor shall be associated with the Essence Track (§5.9): the top-level File Package describes its essence with another descriptor, a Multiple Descriptor, or more than one IAB Essence Descriptor.",
    example: Some("A MultipleDescriptor holding an IABEssenceDescriptor and a WAVEPCMDescriptor."),
    editions: &[
        checked(E::V2019, "5.9", Shall).interpret(TOP_DESCRIPTOR, None),
        checked(E::V2021, "5.9", Shall).interpret(TOP_DESCRIPTOR, None),
        checked(E::V2026, "5.9", Shall).interpret(TOP_DESCRIPTOR, None),
    ],
};

/// The Sample Rate of the IAB Essence Descriptor is not the frame rate of the first FrameRate of the bitstream (§5.9).
pub static SampleRateNotBitstreamFrameRate: Rule<E> = Rule {
    name: "SampleRateNotBitstreamFrameRate",
    category: Category::Audio,
    description: "The Sample Rate item of the IAB Essence Descriptor shall be the frame rate of the code value of the first FrameRate in the Immersive Audio Bitstream (§5.9): the first IA frame is coded another frame rate, or a reserved code.",
    example: Some("An IABEssenceDescriptor with SampleRate 24/1 over a bitstream whose first IAFrame has FrameRate code 1 (25 fps)."),
    editions: &[
        checked(E::V2019, "5.9", Shall).interpret(FIRST_FRAME_2019, None),
        checked(E::V2021, "5.9", Shall).interpret(FIRST_FRAME, None),
        checked(E::V2026, "5.9", Shall).interpret(FIRST_FRAME, None),
    ],
};

/// The Audio Sampling Rate of the IAB Essence Descriptor is not the sampling frequency of the first SampleRate of the bitstream (§5.9).
pub static AudioSamplingRateNotBitstream: Rule<E> = Rule {
    name: "AudioSamplingRateNotBitstream",
    category: Category::Audio,
    description: "The Audio Sampling Rate item of the IAB Essence Descriptor shall be the sampling frequency of the code value of the first SampleRate in the Immersive Audio Bitstream (§5.9): the first IA frame is coded another sampling frequency, or a reserved code.",
    example: Some("An IABEssenceDescriptor with AudioSampleRate 48000/1 over a bitstream whose first IAFrame has SampleRate code 1 (96 kHz)."),
    editions: &[
        checked(E::V2019, "5.9", Shall).interpret(FIRST_FRAME_HZ_2019, None),
        checked(E::V2021, "5.9", Shall).interpret(FIRST_FRAME_HZ, None),
        checked(E::V2026, "5.9", Shall).interpret(FIRST_FRAME_HZ, None),
    ],
};

/// The Quantization Bits of the IAB Essence Descriptor are not the bit depth of the first BitDepth of the bitstream (§5.9).
pub static QuantizationBitsNotBitstream: Rule<E> = Rule {
    name: "QuantizationBitsNotBitstream",
    category: Category::Audio,
    description: "The Quantization Bits item of the IAB Essence Descriptor shall be the bit depth of the code value of the first BitDepth in the Immersive Audio Bitstream (§5.9): the first IA frame is coded another bit depth, or a reserved code.",
    example: Some("An IABEssenceDescriptor with QuantizationBits 24 over a bitstream whose first IAFrame has BitDepth code 0 (16 bits)."),
    editions: &[
        checked(E::V2019, "5.9", Shall).interpret(FIRST_FRAME_BITS_2019, None),
        checked(E::V2021, "5.9", Shall).interpret(FIRST_FRAME_BITS, None),
        checked(E::V2026, "5.9", Shall).interpret(FIRST_FRAME_BITS, None),
    ],
};

/// BitDepth, FrameRate or SampleRate of the bitstream change within the Essence Container (§5.6; 2026 §5.6.1).
pub static BitstreamCharacteristicsChange: Rule<E> = Rule {
    name: "BitstreamCharacteristicsChange",
    category: Category::Audio,
    description: "BitDepth, FrameRate and SampleRate of the Immersive Audio Bitstream shall remain constant in the Essence Container (§5.6; 2026: §5.6.1): an IA frame is coded another value of one of them than the first frame.",
    example: Some("A bitstream whose third IAFrame has FrameRate code 1 (25 fps) after two frames coded 0 (24 fps)."),
    editions: &[
        checked(E::V2019, "5.6", Shall).interpret(EVERY_FRAME, None),
        checked(E::V2021, "5.6", Shall).interpret(EVERY_FRAME, None),
        checked(E::V2026, "5.6.1", Shall).interpret(EVERY_FRAME, None),
    ],
};

/// The bit depth of the bitstream is not 24 bits (§5.6.1; 2026 §5.6.2).
pub static BitstreamBitDepthNot24: Rule<E> = Rule {
    name: "BitstreamBitDepthNot24",
    category: Category::Audio,
    description: "The Bit Depth of the Immersive Audio Bitstream shall be 24 bits (§5.6.1; 2026: §5.6.2): an IA frame has a BitDepth code other than 1 (24 bits per audio sample, ST 2098-2 §10.2.3 Table 16).",
    example: Some("A bitstream whose IAFrames have BitDepth code 0 (16 bits)."),
    editions: &[
        checked(E::V2019, "5.6.1", Shall).interpret(EVERY_FRAME, None),
        checked(E::V2021, "5.6.1", Shall).interpret(EVERY_FRAME, None),
        checked(E::V2026, "5.6.2", Shall).interpret(EVERY_FRAME, None),
    ],
};

/// The essence of an IAB Track File is not a run of whole IA frames (§5.3).
pub static BitstreamFrameInvalid: Rule<E> = Rule {
    name: "BitstreamFrameInvalid",
    category: Category::Audio,
    description: "The Essence Container of an IAB Track File shall hold a single Immersive Audio Bitstream of ST 2098-2 (§5.3): a run of IABitstream frames, each a Preamble segment (tag 01h, a 32-bit length) and an IAFrame segment (tag 02h, a 32-bit length) holding an IAFrame element (ElementID 08h), with nothing after the last. A frame of the IAB element is not one, or the element holds no frame.",
    example: Some("An IAB element whose last bytes, after its last whole IA frame, are 00h FFh: no Preamble tag."),
    editions: &[
        checked(E::V2019, "5.3", Shall).interpret(FRAME_STRUCTURE, None),
        checked(E::V2021, "5.3", Shall).interpret(FRAME_STRUCTURE, None),
        checked(E::V2026, "5.3", Shall).interpret(FRAME_STRUCTURE, None),
    ],
};

/// An Edit Unit of an IAB Track File is not one complete IA frame (§5.4).
pub static EditUnitNotOneFrame: Rule<E> = Rule {
    name: "EditUnitNotOneFrame",
    category: Category::Audio,
    description: "An Edit Unit of the Essence Track of an IAB Track File shall be a single complete frame of the Immersive Audio Bitstream (§5.4): the bitstream holds another number of IA frames than the Essence Track has edit units, or an Index Entry gives a Stream Offset where no IA frame starts.",
    example: Some("An IAB element of 6 IA frames in a Track File whose Essence Track has Duration 5."),
    editions: &[
        checked(E::V2019, "5.4", Shall).interpret(EDIT_UNITS_2019, None),
        checked(E::V2021, "5.4", Shall).interpret(EDIT_UNITS_IAFRAME, None),
        checked(E::V2026, "5.4", Shall).interpret(EDIT_UNITS_IAFRAME, None),
    ],
};

/// The IAB Track Files of one IAB Virtual Track are coded another SampleRate, BitDepth or FrameRate (§6.2.1; 2026 §6.2.2).
pub static BitstreamNotHomogeneous: Rule<E> = Rule {
    name: "BitstreamNotHomogeneous",
    category: Category::Audio,
    description: "BitDepth, FrameRate and SampleRate of the Immersive Audio Bitstream shall remain constant for all IAB Track Files referenced by a given IAB Virtual Track (§6.2.1; 2026: §6.2.2): the IA frames of one of its Track Files are coded other values than those of its first Track File.",
    example: Some("An IAB Virtual Track playing a Track File whose IA frames are coded 48 kHz and one whose IA frames are coded 96 kHz."),
    editions: &[
        checked(E::V2019, "6.2.1", Shall).interpret(VIRTUAL_TRACK, None),
        checked(E::V2021, "6.2.1", Shall).interpret(VIRTUAL_TRACK, None),
        checked(E::V2026, "6.2.2", Shall).interpret(VIRTUAL_TRACK, None),
    ],
};

/// An IAFrame of an IAB Track File holds an AudioDataDLC element (§5.6.1; 2026 §5.6.2).
pub static AudioDataNotPCM: Rule<E> = Rule {
    name: "AudioDataNotPCM",
    category: Category::Audio,
    description: "The audio in an IAB Track File must be plain PCM, not losslessly compressed. An IAFrame holds an AudioDataDLC element (ElementID 200h) where only AudioDataPCM is allowed (§5.6.1; 2026: §5.6.2).",
    example: Some("An IAB element whose second IA frame holds an AudioDataDLC element next to its AudioDataPCM elements."),
    editions: &[
        checked(E::V2019, "5.6.1", Shall).interpret(AUDIO_DATA, None),
        checked(E::V2021, "5.6.1", Shall).interpret(AUDIO_DATA, None),
        checked(E::V2026, "5.6.2", Shall).interpret(AUDIO_DATA, None),
    ],
};

/// The IAFrames of an IAB Track File hold different numbers of BedDefinitions (§5.6.2.1; 2026 §5.6.3.2).
pub static BedCountChanges: Rule<E> = Rule {
    name: "BedCountChanges",
    category: Category::Audio,
    description: "The number of beds must not change from frame to frame. An IAFrame holds a different number of BedDefinition elements than the first IAFrame (§5.6.2.1; 2026: §5.6.3.2).",
    example: Some("An IAB element whose first IA frame holds one BedDefinition and whose later frames hold none."),
    editions: &[
        checked(E::V2019, "5.6.2.1", Shall).interpret(BED_COUNT, None),
        checked(E::V2021, "5.6.2.1", Shall).interpret(BED_COUNT, None),
        checked(E::V2026, "5.6.3.2", Shall).interpret(BED_COUNT, None),
    ],
};

/// The BedDefinitions of the IAFrames of an IAB Track File do not match one to one by MetaID (§5.6.2.1; 2026 §5.6.3.2).
pub static BedMetaIDNotMatched: Rule<E> = Rule {
    name: "BedMetaIDNotMatched",
    category: Category::Audio,
    description: "Every frame must carry the same beds, identified by MetaID. An IAFrame has as many BedDefinitions as the first IAFrame, but their MetaIDs do not pair up one to one with those of the first (§5.6.2.1; 2026: §5.6.3.2).",
    example: Some("An IAB element whose first IA frame holds a BedDefinition with MetaID 1 and whose second frame holds one with MetaID 2."),
    editions: &[
        checked(E::V2019, "5.6.2.1", Shall).interpret(BED_META_ID, None),
        checked(E::V2021, "5.6.2.1", Shall).interpret(BED_META_ID, None),
        checked(E::V2026, "5.6.3.2", Shall).interpret(BED_META_ID, None),
    ],
};

/// An IAFrame of an IAB Track File holds more ObjectDefinitions than its IABMaxObjectCount (2026 §5.8.2).
pub static MaxObjectCountExceeded: Rule<E> = Rule {
    name: "MaxObjectCountExceeded",
    category: Category::Audio,
    description: "A frame carries more audio objects than the descriptor says any frame has. An IAFrame holds more ObjectDefinition elements than the IABMaxObjectCount item of the IAB Essence Descriptor (§5.8.2).",
    example: Some("An IAB Essence Descriptor with IABMaxObjectCount 1 in a Track File whose first IA frame holds two ObjectDefinitions."),
    editions: &[
        absent(E::V2019).verified(),
        absent(E::V2021).verified(),
        checked(E::V2026, "5.8.2", Shall).interpret(MAX_OBJECTS, None),
    ],
};

/// No IAFrame of an IAB Track File holds as many ObjectDefinitions as its IABMaxObjectCount (2026 §5.8.2).
pub static MaxObjectCountAboveFrames: Rule<E> = Rule {
    name: "MaxObjectCountAboveFrames",
    category: Category::Audio,
    description: "The descriptor promises more audio objects than any frame carries. The IABMaxObjectCount item of the IAB Essence Descriptor is above the most ObjectDefinition elements any IAFrame holds (§5.8.2).",
    example: Some("An IAB Essence Descriptor with IABMaxObjectCount 3 in a Track File whose IA frames hold no ObjectDefinition."),
    editions: &[
        absent(E::V2019).verified(),
        absent(E::V2021).verified(),
        checked(E::V2026, "5.8.2", Shall).severity(Severity::Warning).reason("§5.8.2 can be read as the most Object Definitions any IAFrame holds, or as an upper bound on it; a value above the most is wrong only on the first reading.").interpret(MAX_OBJECTS, None),
    ],
};

/// The IAB Essence Descriptor of a Track File has no Reference Image Edit Rate or no Reference Audio Alignment Level (§5.9).
pub static ReferenceItemMissing: Rule<E> = Rule {
    name: "ReferenceItemMissing",
    category: Category::Audio,
    description: "The Reference Image Edit Rate and Reference Audio Alignment Level items (ST 2067-2 Annex F.1.2 and F.1.3; 2020: E.2 and E.3) should be present in the IAB Essence Descriptor (§5.9): one of them is absent.",
    example: Some("An IABEssenceDescriptor without ReferenceImageEditRate."),
    editions: &[
        checked(E::V2019, "5.9", Should).interpret(TRACK_FILE, None),
        checked(E::V2021, "5.9", Should).interpret(TRACK_FILE, None),
        checked(E::V2026, "5.9", Should).interpret(TRACK_FILE, None),
    ],
};

/// The IAB Soundfield Label SubDescriptor lacks an item §5.10.3 recommends.
pub static SoundfieldLabelItemMissing: Rule<E> = Rule {
    name: "SoundfieldLabelItemMissing",
    category: Category::Audio,
    description: "The items Table 4.7 (2026: Table 7) says should be present in the IAB Soundfield Label SubDescriptor (§5.10.3): 2019 and 2021 MCA Audio Content Kind, MCA Audio Element Kind, MCA Title and MCA Title Version; 2026 MCA Title, MCA Title Version, MCA Content and MCA Use Class. One of them is absent.",
    example: Some("An IABSoundfieldLabelSubDescriptor without MCATitle."),
    editions: &[
        checked(E::V2019, "5.10.3", Should).interpret(TRACK_FILE, None),
        checked(E::V2021, "5.10.3", Should).interpret(TRACK_FILE, None),
        checked(E::V2026, "5.10.3", Should).interpret(TRACK_FILE, None),
    ],
};

/// The MCA Content of the IAB Soundfield Label SubDescriptor is not a value of ST 377-41:2023 §5.4 (2026 §5.10.3).
pub static MCAContentInvalid: Rule<E> = Rule {
    name: "MCAContentInvalid",
    category: Category::Audio,
    description: "If present, MCA Content shall be set according to ST 377-41:2023 §5.4 (§5.10.3 Table 7): a symbol of its Table 2, or x- followed by a private tag of 1 to 4 characters.",
    example: Some("<MCAContent>Main</MCAContent>"),
    editions: &[
        absent(E::V2019).verified(),
        absent(E::V2021).verified(),
        checked(E::V2026, "5.10.3", Shall).interpret(TRACK_FILE, None),
    ],
};

/// The MCA Use Class of the IAB Soundfield Label SubDescriptor is not a value of ST 377-41:2023 §5.5 (2026 §5.10.3).
pub static MCAUseClassInvalid: Rule<E> = Rule {
    name: "MCAUseClassInvalid",
    category: Category::Audio,
    description: "If present, MCA Use Class shall be set according to ST 377-41:2023 §5.5 (§5.10.3 Table 7): one of FCMP, ICMP, SMPL and SING (Table 3).",
    example: Some("<MCAUseClass>FULL</MCAUseClass>"),
    editions: &[
        absent(E::V2019).verified(),
        absent(E::V2021).verified(),
        checked(E::V2026, "5.10.3", Shall).interpret("Checked on the IAB Soundfield Label SubDescriptor of the Track File, against the symbols of ST 377-41:2023 Table 3. Which use classes go with which MCA Content (§5.5.2 Table 4) is MCAUseClassNotForContent.", None),
    ],
};

macro_rules! citation_2019 {
    () => {
        "ST 2067-201:2019 cites the codes as Section 9.3.2 (SampleRate), 9.3.3 (BitDepth) and 9.3.4 (FrameRate) of ST 2098-2. ST 2098-2:2019, the edition it references, has no such subclauses: its 9.3 is BedRemap Syntax. ST 2067-201:2021 corrects the same sentences to 10.2.2, 10.2.3 and 10.2.4 of ST 2098-2:2019, in the same order, so the 2019 references are read as those, and the rule applies as written."
    };
}
macro_rules! first_frame {
    () => {
        "Read from the IA frame headers of the IAB element of the Track File (ST 2098-2 §7, §9.1, §10.2: the Preamble and IAFrame tags and lengths, the IAFrame ElementID and ElementSize, Version, SampleRate, BitDepth and FrameRate), walking the frames by their lengths; the audio is not decoded. The code tables are those of ST 2098-2:2019 and :2022, which agree. An encrypted Track File (ST 429-6) is read where the IAB element is plaintext: no cipher, or a Plaintext Offset equal to the Source Length; another is named in IMFERNO:Package/EncryptedEssenceNotChecked. The walk ends at a frame that is not a whole IA frame (a wrong tag, a length past the element, no IAFrame element), which BitstreamFrameInvalid reports; the frames the browser does not read (of a Track File over 64 MiB only the first frame, of a smaller one the frames up to a quarter of what it reads of one file) are named in IMFERNO:Mxf/IabFramesNotChecked. Compared with the FrameRate code of the first IA frame (ST 2098-2 §10.2.4 Table 17); a reserved code is the frame rate of no Sample Rate. Not compared when the item is absent or not a rational."
    };
}
const FIRST_FRAME: &str = first_frame!();
const FIRST_FRAME_2019: &str = concat!(first_frame!(), " ", citation_2019!());
macro_rules! first_frame_hz {
    () => {
        "Read from the IA frame headers of the IAB element of the Track File (ST 2098-2 §7, §9.1, §10.2: the Preamble and IAFrame tags and lengths, the IAFrame ElementID and ElementSize, Version, SampleRate, BitDepth and FrameRate), walking the frames by their lengths; the audio is not decoded. The code tables are those of ST 2098-2:2019 and :2022, which agree. An encrypted Track File (ST 429-6) is read where the IAB element is plaintext: no cipher, or a Plaintext Offset equal to the Source Length; another is named in IMFERNO:Package/EncryptedEssenceNotChecked. The walk ends at a frame that is not a whole IA frame (a wrong tag, a length past the element, no IAFrame element), which BitstreamFrameInvalid reports; the frames the browser does not read (of a Track File over 64 MiB only the first frame, of a smaller one the frames up to a quarter of what it reads of one file) are named in IMFERNO:Mxf/IabFramesNotChecked. Compared with the SampleRate code of the first IA frame (ST 2098-2 §10.2.2 Table 15: 0 is 48 kHz, 1 is 96 kHz); a reserved code is the frequency of no Audio Sampling Rate. Not compared when the item is absent or not 48 or 96 kHz, which AudioSamplingRateMissing and AudioSamplingRateInvalid report."
    };
}
const FIRST_FRAME_HZ: &str = first_frame_hz!();
const FIRST_FRAME_HZ_2019: &str = concat!(first_frame_hz!(), " ", citation_2019!());
macro_rules! first_frame_bits {
    () => {
        "Read from the IA frame headers of the IAB element of the Track File (ST 2098-2 §7, §9.1, §10.2: the Preamble and IAFrame tags and lengths, the IAFrame ElementID and ElementSize, Version, SampleRate, BitDepth and FrameRate), walking the frames by their lengths; the audio is not decoded. The code tables are those of ST 2098-2:2019 and :2022, which agree. An encrypted Track File (ST 429-6) is read where the IAB element is plaintext: no cipher, or a Plaintext Offset equal to the Source Length; another is named in IMFERNO:Package/EncryptedEssenceNotChecked. The walk ends at a frame that is not a whole IA frame (a wrong tag, a length past the element, no IAFrame element), which BitstreamFrameInvalid reports; the frames the browser does not read (of a Track File over 64 MiB only the first frame, of a smaller one the frames up to a quarter of what it reads of one file) are named in IMFERNO:Mxf/IabFramesNotChecked. Compared with the BitDepth code of the first IA frame (ST 2098-2 §10.2.3 Table 16: 0 is 16 bits, 1 is 24 bits); a reserved code is the depth of no Quantization Bits. Not compared when the item is absent or not 24, which QuantizationBitsMissing and QuantizationBitsInvalid report. Since §5.6.1 requires the bitstream to be 24 bits, a first frame that breaks this rule breaks BitstreamBitDepthNot24 too."
    };
}
const FIRST_FRAME_BITS: &str = first_frame_bits!();
const FIRST_FRAME_BITS_2019: &str = concat!(first_frame_bits!(), " ", citation_2019!());
const EVERY_FRAME: &str = "Read from the IA frame headers of the IAB element of the Track File (ST 2098-2 §7, §9.1, §10.2: the Preamble and IAFrame tags and lengths, the IAFrame ElementID and ElementSize, Version, SampleRate, BitDepth and FrameRate), walking the frames by their lengths; the audio is not decoded. The code tables are those of ST 2098-2:2019 and :2022, which agree. An encrypted Track File (ST 429-6) is read where the IAB element is plaintext: no cipher, or a Plaintext Offset equal to the Source Length; another is named in IMFERNO:Package/EncryptedEssenceNotChecked. The walk ends at a frame that is not a whole IA frame (a wrong tag, a length past the element, no IAFrame element), which BitstreamFrameInvalid reports; the frames the browser does not read (of a Track File over 64 MiB only the first frame, of a smaller one the frames up to a quarter of what it reads of one file) are named in IMFERNO:Mxf/IabFramesNotChecked. Checked on the header of every IA frame of the Track File, reported once per Track File, at the first frame that breaks it (frames are numbered from 1). For constancy each frame is compared with the first.";
const FRAME_STRUCTURE: &str = "Read by walking the IA frames of the IAB element of the Track File by their Preamble and IAFrame lengths (ST 2098-2 §7, §8.1, §9.1); the audio is not decoded. Each frame shall start with Preamble tag 01h, its IAFrame segment with tag 02h, both lengths shall end within the element, and the IAFrame segment shall start with the IAFrame ElementID 08h and hold its ElementSize, Version, the SampleRate, BitDepth and FrameRate codes, MaxRendered and SubElementCount; each of its SubElementCount sub-elements shall end within the IAFrame element (ST 2098-2 §10.1.2), and a BedDefinition shall hold its MetaID. The last frame shall end where the element ends. An encrypted Track File (ST 429-6) is read where the IAB element is plaintext. Reported once per Track File, at the first frame that is not whole (frames are numbered from 1); the frames after it are not read. That there is one IAB element is EssenceElementInvalid (§5.5); that the IAFrame elements are as ST 2098-2 specifies them, beyond their headers and the sizes of their sub-elements, needs a decoder and is not checked.";
macro_rules! frame_citation_2019 {
    () => {
        "ST 2067-201:2019 cites the frame as Section 8 of ST 2098-2:2019, the IABitstream fields (Preamble and IAFrame): the frame read here, as written."
    };
}
macro_rules! edit_units {
    () => {
        "Read by walking the IA frames of the IAB element of the Track File by their lengths (see BitstreamFrameInvalid). An edit unit starts at the Preamble tag of its frame: the IABitstream frame is the smallest editable unit of ST 2098-2 (§4.2), and ST 2067-201:2026 §5.7.2 gives the first edit unit the Stream Offset of the start of the element. Two checks: when every frame was read, the number of frames is the Duration of the Sequence of the Essence Track; and the Stream Offset of each Index Entry is the start of its frame, counted from the start of the element's value (ST 377-1 §11.1.4) or from the start of its Key (as ST 2067-201:2026 §5.7.2 asks, which IndexStreamOffsetWithoutKL checks), either one. An Index Entry whose frame was not read is not compared. The Index Entries of an encrypted Track File point at encrypted triplets (ST 429-6), so they are not compared; the frame count is. Each check reports once per Track File, at the first edit unit that breaks it (numbered from 1)."
    };
}
const EDIT_UNITS_IAFRAME: &str = concat!(edit_units!(), " ST 2067-201:2021 and :2026 cite Clause 9 of ST 2098-2, the IAFrame; the edit unit is taken to start at the Preamble of that IAFrame's frame, per ST 2098-2 §4.2 and §7 (and, for :2026, its own §5.7.2 example).");
const EDIT_UNITS_2019: &str = concat!(edit_units!(), " ", frame_citation_2019!());
const VIRTUAL_TRACK: &str = "Read from the first IA frame of each IAB Track File of the package that the IAB Virtual Track (TrackId, across Segments) plays (see BitstreamCharacteristicsChange for how the frames are read): its SampleRate, BitDepth and FrameRate codes are compared with those of the first Track File the Virtual Track plays. A Track File whose first frame was not read, or that is not in the package, is left out. That the codes stay the same within a Track File is BitstreamCharacteristicsChange (§5.6); EssenceNotHomogeneous compares the CPL's IAB Essence Descriptors.";
macro_rules! sub_elements {
    () => {
        "Read by walking the IA frames of the IAB element of the Track File by their lengths (see BitstreamFrameInvalid) and, in each IAFrame element, its MaxRendered and SubElementCount and then each of its sub-elements by ElementID and ElementSize, skipping its value by its size (ST 2098-2 §9.1 Table 5, §10.1 Table 14; ST 2098-2:2019, which ST 2067-201:2019 and :2021 cite, and :2022, which :2026 cites, agree on these). Only the sub-elements of the IAFrame itself are read, not those of a BedDefinition or ObjectDefinition. A sub-element that runs past its IAFrame element makes the frame not whole, which BitstreamFrameInvalid reports. An encrypted Track File (ST 429-6) is read where the IAB element is plaintext. Reported once per Track File, at the first frame that breaks it (frames are numbered from 1); the frames not read (see IMFERNO:Mxf/IabFramesNotChecked) are not checked."
    };
}
const AUDIO_DATA: &str = concat!(sub_elements!(), " ST 2098-2 defines two AudioData elements, AudioDataDLC (ElementID 200h) and AudioDataPCM (400h), and allows them only as sub-elements of an IAFrame (Table 4), so the two sentences of the clause are one check: no IAFrame holds an AudioDataDLC element.");
const BED_COUNT: &str = concat!(sub_elements!(), " Counts the BedDefinition elements (ElementID 10h) of each IAFrame and compares the count with that of the first IAFrame. A BedDefinition inside another BedDefinition is not counted (see the child-element ban of the same clause).");
const BED_META_ID: &str = concat!(sub_elements!(), " Reads the MetaID of each BedDefinition element (its first field, Plex(8), ST 2098-2 §9.2 Table 6) and compares the MetaIDs of each IAFrame with those of the first: when both hold as many BedDefinitions, each MetaID shall be in both as often, and none twice in one IAFrame (two BedDefinitions with one MetaID would each have two matches in another IAFrame). An IAFrame with another number of BedDefinitions is reported by BedCountChanges instead. One IA frame alone does not break it.");
const MAX_OBJECTS: &str = concat!(sub_elements!(), " Counts the ObjectDefinition elements (ElementID 40h) of each IAFrame, not those inside another ObjectDefinition, and compares the most with the IABMaxObjectCount item (UL 060e2b34.0101010e.0402030c.05000000, Table 3) of the IAB Essence Descriptor of the Track File, read from its local set since the bundled registers do not list it; the copy in the CPL is not compared. Read as the actual maximum or as an upper bound, an IAFrame with more ObjectDefinitions than the item breaks §5.8.2: MaxObjectCountExceeded, an Error. A value above the most any IAFrame holds breaks only the first reading: MaxObjectCountAboveFrames, a Warning, reported only when every frame was read.");
/// If present, MCA Use Class shall be one that Table 4 of ST 377-41:2023 allows for the MCA Content (§5.10.3 Table 7).
pub static MCAUseClassNotForContent: Rule<E> = Rule {
    name: "MCAUseClassNotForContent",
    category: Category::Audio,
    description: "If present, MCA Use Class shall be set according to ST 377-41:2023 §5.5 (§5.10.3 Table 7), whose Table 4 (ST 377-41:2023 §5.5.2) allows only some use classes for each MCA Content: the label pairs an MCA Content with a use class Table 4 does not allow for it.",
    example: Some("<MCAContent>PRM</MCAContent> <MCAUseClass>ICMP</MCAUseClass>  <!-- PRM goes with FCMP or SMPL -->"),
    editions: &[
        absent(E::V2019).verified(),
        absent(E::V2021).verified(),
        checked(E::V2026, "5.10.3", Shall).interpret("Checked on the IAB Soundfield Label SubDescriptor of the Track File when it carries both items and both are symbols of ST 377-41:2023 (a value outside Table 2 or Table 3 is MCAContentInvalid or MCAUseClassInvalid). A private MCA Content (x-) has no row in Table 4, so no pairing is defined for it; it is not checked.", None),
    ],
};

/// The Preface shall contain 0 or 1 instances of the ConformsToSpecifications element (Annex B).
pub static ConformsToSpecificationsRepeated: Rule<E> = Rule {
    name: "ConformsToSpecificationsRepeated",
    category: Category::Audio,
    description: "The Preface Set shall contain 0 or 1 instances of the ConformsToSpecifications element (Annex B): the Preface of an IAB Track File carries the item more than once.",
    example: Some("A Preface local set with two items of local tag for ConformsToSpecifications (060E2B34.0101010E.01020210.02040000)."),
    editions: &[
        checked(E::V2019, "B", Shall).interpret(PREFACE_ITEMS, None),
        checked(E::V2021, "B", Shall).interpret(PREFACE_ITEMS, None),
        checked(E::V2026, "B", Shall).interpret(PREFACE_ITEMS, None),
    ],
};

const PREFACE_ITEMS: &str = "Checked on the local set of the Preface in the header metadata of an IAB Track File (the footer partition's copy when it has one, as the rest of the header metadata checks): the items whose local tag the Primer Pack maps to the ConformsToSpecifications UL are counted, ignoring the version byte. Not checked when the header metadata cannot be read set by set.";

const ESSENCE_TRACK: &str = "Checked on the Track File: the Timeline Track of the top-level File Package that the IAB Essence Descriptor's LinkedTrackID names (the only Timeline Track when there is no LinkedTrackID). The label is compared ignoring its version byte.";
const ELEMENT_KEY: &str = "Checked on the keys of the KLV packets in the essence partitions of the Track File (fill items aside): each is the IAB element key, compared ignoring the version byte and the cc and nn bytes, and there is one element, the single KLV of clip wrapping (ST 379-2 §8.4.2). An encrypted triplet (ST 429-6) counts as the element its Source Key names; when the Source Key of one cannot be read, the elements are not checked. Not checked when the partitions cannot be read.";
const INDEX: &str = "Checked against the Edit Rate of the Timeline Track of the top-level File Package that the IAB Essence Descriptor's LinkedTrackID names; every index table segment of the Track File is compared. Not checked when the partitions or the index tables cannot be read.";
const TOP_DESCRIPTOR: &str = "Checked on the File Descriptor the top-level File Package of the Track File references: it shall be one IABEssenceDescriptor.";
const TRACK_FILE: &str = "Checked on the IAB Essence Descriptor of the Track File and its IAB Soundfield Label SubDescriptor.";

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &CodecForbidden,
    &ElectrospatialFormulationInvalid,
    &QuantizationBitsMissing,
    &QuantizationBitsInvalid,
    &ContainerFormatMissing,
    &EssenceContainerInvalid,
    &AudioSamplingRateMissing,
    &AudioSamplingRateInvalid,
    &SoundCompressionMissing,
    &SoundCompressionInvalid,
    &ChannelCountNotZero,
    &SubDescriptorMissing,
    &MCATagSymbolMissing,
    &MCATagSymbolInvalid,
    &MCATagNameMissing,
    &MCATagNameInvalid,
    &MCALabelDictionaryIDMissing,
    &MCALabelDictionaryIDInvalid,
    &IABSequenceNoResources,
    &IABSequenceSourceEncodingInvalid,
    &ForbiddenMCASubDescriptor,
    &SubDescriptorDuplicate,
    &MCAChannelIDForbidden,
    &EditRateNotIntegerMultiple,
    &ResourceEditRateNotSampleRate,
    &IabChannelSubDescriptorRecommended,
    &ConformsToSpecificationsMissing,
    &ConformsToSpecificationsInvalid,
    &EssenceNotHomogeneous,
    &EssenceTrackNotSound,
    &EssenceTrackEditRateNotSampleRate,
    &EssenceElementInvalid,
    &IndexEditRateMismatch,
    &IndexStreamOffsetWithoutKL,
    &DescriptorNotSingle,
    &SampleRateNotBitstreamFrameRate,
    &AudioSamplingRateNotBitstream,
    &QuantizationBitsNotBitstream,
    &BitstreamCharacteristicsChange,
    &BitstreamBitDepthNot24,
    &BitstreamFrameInvalid,
    &EditUnitNotOneFrame,
    &BitstreamNotHomogeneous,
    &AudioDataNotPCM,
    &BedCountChanges,
    &BedMetaIDNotMatched,
    &MaxObjectCountExceeded,
    &MaxObjectCountAboveFrames,
    &ReferenceItemMissing,
    &SoundfieldLabelItemMissing,
    &MCAContentInvalid,
    &MCAUseClassInvalid,
    &MCAUseClassNotForContent,
    &ConformsToSpecificationsRepeated,
];
