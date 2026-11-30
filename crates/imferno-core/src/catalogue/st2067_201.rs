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
];
