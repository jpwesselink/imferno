//! Requirement-targeted mutations: for a catalogue rule of one edition,
//! the recipe change that breaks exactly that rule in an otherwise valid
//! package.
//!
//! Each entry of [`RULE_MUTATIONS`] becomes a recipe named after its rule
//! in kebab-case on the base preset ([`BASE`]), committed as
//! `corpus/recipes/mutations/<spec>-<edition>/<rule slug>-<hash>.toml`
//! (e.g. `mutations/st2067-2-2020/application-identification-duplicate-<hash>.toml`).
//! The corpus tests check
//! that each adds exactly its rule, with its severity, and nothing else.
//! The severity is a string (`Error`, `Warning`) so this crate does not
//! depend on the validator.

use crate::recipe::{MutationSpec, Recipe, RecipeError};

/// The preset every mutation starts from, and its seed.
pub const BASE: (&str, u64) = ("app2e2020-base", 5);

/// The presets that give a valid package, with their seeds: the corpus
/// tests check each validates without errors.
pub const CLEAN_PRESETS: &[(&str, u64)] = &[
    ("app2v2013-base", 1),
    ("app2v2016-base", 2),
    ("app2e2014-base", 3),
    ("app2e2016-rgb-p25", 4),
    ("app2e2020-base", 5),
    ("app2e2020-uhd-b12-pcm51", 6),
    ("app2e2020-ycc-p5994", 7),
    ("app2e2023-base", 8),
    ("app2e2023-uhd-ht", 9),
    ("app2e2026-base", 10),
    ("app2e2026-b12-ht-nott", 11),
];

/// One rule and the change that breaks it.
#[derive(Debug, Clone, Copy)]
pub struct RuleMutation {
    /// The finding code: `<SPEC>:<edition>:<clause>/<Name>`.
    pub code: &'static str,
    pub severity: &'static str,
    /// `(target, value)` mutations, see [`MutationSpec`].
    pub mutations: &'static [(&'static str, &'static str)],
}

impl RuleMutation {
    /// The catalogue rule id, `<SPEC>/<Name>`.
    pub fn rule_id(&self) -> String {
        let (head, name) = self.code.rsplit_once('/').expect("code has a name");
        let spec = head.split(':').next().expect("code has a spec");
        format!("{spec}/{name}")
    }

    /// The rule name in kebab-case, e.g. `kag-size-not-one`.
    pub fn slug(&self) -> String {
        let (_, name) = self.code.rsplit_once('/').expect("code has a name");
        kebab(name)
    }

    /// `<spec>-<edition>` in lowercase, e.g. `st2067-5-2020`: the folder
    /// of the recipe under `corpus/recipes/mutations/`.
    pub fn spec_edition(&self) -> String {
        let mut parts = self.code.split(':');
        let spec = parts.next().expect("spec");
        let edition = parts.next().expect("edition");
        format!("{spec}-{edition}").to_ascii_lowercase()
    }

    /// The base preset with this mutation, named [`Self::slug`].
    pub fn recipe(&self) -> Result<Recipe, RecipeError> {
        let mut r = Recipe::preset(BASE.0, BASE.1)?;
        r.name = self.slug();
        r.mutations = self
            .mutations
            .iter()
            .map(|(t, v)| MutationSpec {
                target: t.to_string(),
                value: v.to_string(),
            })
            .collect();
        r.normalized()?;
        Ok(r)
    }
}

/// `ApplicationIdentificationDuplicate` → `application-identification-duplicate`;
/// an acronym stays one word (`MCATagNameMissing` → `mca-tag-name-missing`,
/// `J2CLayoutValue` → `j2c-layout-value`).
pub fn kebab(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &ch) in c.iter().enumerate() {
        if i > 0 && ch.is_ascii_uppercase() {
            let prev = c[i - 1];
            let next_lower = c.get(i + 1).is_some_and(|n| n.is_ascii_lowercase());
            if prev.is_ascii_lowercase()
                || (next_lower && (prev.is_ascii_uppercase() || prev.is_ascii_digit()))
            {
                out.push('-');
            }
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}

const fn m(
    code: &'static str,
    severity: &'static str,
    mutations: &'static [(&'static str, &'static str)],
) -> RuleMutation {
    RuleMutation {
        code,
        severity,
        mutations,
    }
}

const E: &str = "Error";
const W: &str = "Warning";
const I: &str = "Info";

/// The table. Targets are spelled out in full so each line reads alone.
pub const RULE_MUTATIONS: &[RuleMutation] = &[
    // ── ST 2067-5:2020 (Essence Component) ──
    m(
        "ST2067-5:2020:5.2.1/OperationalPatternQualifier",
        E,
        &[(
            "trackfile/picture/operational_pattern",
            "urn:smpte:ul:060e2b34.04010101.0d010201.01010900",
        )],
    ),
    m(
        "ST2067-5:2020:5.2.5/KagSizeNotOne",
        E,
        &[("trackfile/picture/kag_size", "512")],
    ),
    m(
        "ST2067-5:2020:5.2.2/EssenceContainerLabelNotSingle",
        E,
        &[("trackfile/picture/essence_containers", "")],
    ),
    m(
        "ST2067-5:2020:5.1.5/RandomIndexPackMissing",
        E,
        &[("trackfile/picture/random_index_pack", "false")],
    ),
    m(
        "ST2067-5:2020:5.1.5/PartitionMixedContent",
        E,
        &[("trackfile/picture/index", "footer")],
    ),
    m(
        "ST2067-5:2020:5.1.1/IndexTablesIncomplete",
        E,
        &[("trackfile/picture/index", "missing")],
    ),
    m(
        "ST2067-5:2020:5.3/FooterNotClosedComplete",
        E,
        &[("trackfile/picture/footer_status", "closed-incomplete")],
    ),
    m(
        "ST2067-5:2020:5.3.1/GenerationIdMissing",
        W,
        &[("trackfile/picture/item/ContentStorage/LinkedGenerationID", "remove")],
    ),
    m(
        "ST2067-5:2020:5.1.1/PrimaryPackageNotFilePackage",
        E,
        &[("trackfile/picture/item/Preface/PrimaryPackage", "remove")],
    ),
    // ── ST 377-1:2011 (MXF) ──
    m(
        "ST377-1:2011:8.3.3/OperationalPatternMarkerBit",
        E,
        &[(
            "trackfile/picture/operational_pattern",
            "urn:smpte:ul:060e2b34.04010101.0d010201.01010000",
        )],
    ),
    m(
        "ST377-1:2011:B.8/StructuralComponentDurationMissing",
        E,
        &[("trackfile/picture/item/SourceClip/ComponentLength", "remove")],
    ),
    m(
        "ST377-1:2011:9.5.1/PrefaceNotRoot",
        E,
        &[("trackfile/picture/klv/move-after", "Preface after Identification")],
    ),
    m(
        "ST377-1:2011:9.5.1/ContentStorageNotSingle",
        E,
        &[("trackfile/picture/klv/duplicate", "ContentStorage")],
    ),
    m(
        "ST377-1:2011:7.1/ThisPartitionOffset",
        E,
        &[("trackfile/picture/klv/partition/1/this", "u64:12345")],
    ),
    m(
        "ST377-1:2011:7.2.2/HeaderPreviousPartitionNotZero",
        E,
        &[("trackfile/picture/klv/partition/0/previous", "u64:1")],
    ),
    m(
        "ST377-1:2011:7.1/PreviousPartitionOffset",
        E,
        &[("trackfile/picture/klv/partition/2/previous", "u64:7")],
    ),
    m(
        "ST377-1:2011:12.2/RandomIndexPackOffset",
        E,
        &[("trackfile/picture/klv/rip/1", "u64:7")],
    ),
    m(
        "ST377-1:2011:6.1.1/MissingHeaderMetadata",
        E,
        &[("trackfile/picture/klv/partition/0/header_byte_count", "u64:0")],
    ),
    m(
        "ST377-1:2011:11.2.3/IndexEditRateNotTrackEditRate",
        W,
        &[("trackfile/picture/index_edit_rate", "25/1")],
    ),
    // ── ST 2067-2:2020 (Core Constraints), Track Files ──
    m(
        "ST2067-2:2020:5.1.1/OperationalPatternNotOP1A",
        E,
        &[(
            "trackfile/picture/operational_pattern",
            "urn:smpte:ul:060e2b34.04010101.0d010201.01020100",
        )],
    ),
    m(
        "ST2067-2:2020:5.1.4/IndexPartitionNotFollowing",
        E,
        &[("trackfile/picture/index", "lead")],
    ),
    m(
        "ST2067-2:2020:5.1.7/TopLevelFilePackageOriginNotZero",
        E,
        &[("trackfile/picture/item/TimelineTrack/Origin", "i64:1")],
    ),
    m(
        "ST2067-2:2020:6.3.1/MainImageEditRateMismatch",
        E,
        &[
            ("trackfile/picture/item/TimelineTrack/EditRate", "rational:25/1"),
            ("trackfile/picture/item/descriptor/SampleRate", "rational:25/1"),
            ("trackfile/picture/index_edit_rate", "25/1"),
        ],
    ),
    m(
        "ST2067-2:2020:G/ActiveAreaOutsideDisplay",
        E,
        &[("trackfile/picture/item/descriptor/ActiveWidth", "u32:4000")],
    ),
    m(
        "ST2067-2:2020:5.3.2.3/QuantizationBitsNot24",
        E,
        &[
            ("trackfile/audio/item/descriptor/QuantizationBits", "u32:16"),
            ("trackfile/audio/item/descriptor/BlockAlign", "u16:4"),
            ("trackfile/audio/item/descriptor/AverageBytesPerSecond", "u32:192000"),
        ],
    ),
    m(
        "ST2067-2:2020:5.3.4.1/WaveBlockAlign",
        E,
        &[
            ("trackfile/audio/item/descriptor/BlockAlign", "u16:7"),
            ("trackfile/audio/item/descriptor/AverageBytesPerSecond", "u32:336000"),
        ],
    ),
    m(
        "ST2067-2:2020:5.3.4.1/WaveAverageBytesPerSecond",
        E,
        &[("trackfile/audio/item/descriptor/AverageBytesPerSecond", "u32:1")],
    ),
    m(
        "ST2067-2:2020:5.3.3/SoundEssenceCodingNotPcm",
        E,
        &[(
            "trackfile/audio/item/descriptor/SoundCompression",
            "hex:060e2b34040101010402020201000000",
        )],
    ),
    m(
        "ST2067-2:2020:5.3.4.2/ChannelAssignmentMissing",
        E,
        &[("trackfile/audio/item/descriptor/ChannelAssignment", "remove")],
    ),
    m(
        "ST2067-2:2020:5.3.4.2/ChannelAssignmentNotMCA",
        E,
        &[(
            "trackfile/audio/item/descriptor/ChannelAssignment",
            "hex:060e2b340401010d0402021003010000",
        )],
    ),
    m(
        "ST2067-2:2020:5.3.5/ReferenceAudioAlignmentLevelMissing",
        W,
        &[(
            "trackfile/audio/item/descriptor/ReferenceAudioAlignmentLevel",
            "remove",
        )],
    ),
    m(
        "ST2067-2:2020:5.3.5/ReferenceImageEditRateMissing",
        W,
        &[("trackfile/audio/item/descriptor/ReferenceImageEditRate", "remove")],
    ),
    m(
        "ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCATitle",
        E,
        &[(
            "trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/MCATitle",
            "remove",
        )],
    ),
    m(
        "ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCATitleVersion",
        E,
        &[(
            "trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/MCATitleVersion",
            "remove",
        )],
    ),
    m(
        "ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCAAudioContentKind",
        E,
        &[(
            "trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/MCAAudioContentKind",
            "remove",
        )],
    ),
    m(
        "ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCAAudioElementKind",
        E,
        &[(
            "trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/MCAAudioElementKind",
            "remove",
        )],
    ),
    m(
        "ST2067-2:2020:5.3.6.5/RFC5646SpokenLanguageMissing",
        W,
        &[(
            "trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/RFC5646SpokenLanguage",
            "remove",
        )],
    ),
    m(
        "ST2067-2:2020:5.3.6.5/MCATagNameMissing",
        E,
        &[(
            "trackfile/audio/item/AudioChannelLabelSubDescriptor/MCATagName",
            "remove",
        )],
    ),
    m(
        "ST2067-2:2020:5.3.6.6/MCALabelNotPerTable8",
        E,
        &[(
            "trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/MCATagSymbol",
            // UTF-16 "sgXX"
            "hex:0073006700580058",
        )],
    ),
    m(
        "ST2067-2:2020:4.3/TimedTextUCSEncodingNotUTF8",
        E,
        &[(
            "trackfile/timed-text/item/descriptor/UCSEncoding",
            // UTF-16 "UTF-16"
            "hex:005500540046002d00310036",
        )],
    ),
    m(
        "ST2067-2:2020:H/TimedTextEmptyLanguageTag",
        E,
        &[("trackfile/timed-text/item/descriptor/RFC5646LanguageTagList", "hex:")],
    ),
    m(
        "ST2067-2:2020:5.4.1/TimedTextDataEssenceCodingPresent",
        E,
        &[(
            "trackfile/timed-text/item/descriptor/DataEssenceCoding",
            "hex:060e2b34040101010402020201000000",
        )],
    ),
    // ── ST 2067-2:2020, CPL and Packing List ──
    m(
        "ST2067-2:2020:6.1/ApplicationIdentificationDuplicate",
        E,
        &[("cpl/0/ApplicationIdentification", "duplicate")],
    ),
    m(
        "ST2067-2:2020:4.2/UuidNotRfc4122",
        E,
        &[("cpl/0/Id#7", "text:urn:uuid:6f1c2a52-5b0e-4c55-1f43-3a1d2b8e7c01")],
    ),
    m(
        "ST2067-2:2020:5.1.6/TrackFileMediaType",
        E,
        &[("pkl/Type", "text:text/xml")],
    ),
    m(
        "ST2067-2:2020:J/ChecksumMismatch",
        E,
        &[("pkl/Hash", "text:AAAAAAAAAAAAAAAAAAAAAAAAAAA=")],
    ),
    m(
        "ST2067-2:2020:7.3.1/DuplicateUuid",
        E,
        &[("pkl/Asset", "duplicate")],
    ),
    m(
        "ST2067-2:2020:7.3.3/PackingListGroupIdPresent",
        W,
        &[(
            "pkl/Creator",
            "insert-after:<GroupId>urn:uuid:00000000-0000-4000-8000-000000000000</GroupId>",
        )],
    ),
    // ── ST 2067-3:2020 (CPL) ──
    m(
        "ST2067-3:2020:6.1.8/ContentKindUnknown",
        E,
        &[("cpl/0/ContentKind", "text:wibble")],
    ),
    m(
        "ST2067-3:2020:6.1.7/ContentTitleEmpty",
        E,
        &[("cpl/0/ContentTitle", "text:")],
    ),
    m(
        "ST2067-3:2020:6.1.9/ContentVersionIdDuplicate",
        E,
        &[("cpl/0/ContentVersion", "duplicate")],
    ),
    m(
        "ST2067-3:2020:6.9.1/UniqueSegmentId",
        E,
        &[("cpl/0/Segment", "duplicate")],
    ),
    m(
        "ST2067-3:2020:6.7.1/UniqueEssenceDescriptorId",
        E,
        &[("cpl/0/EssenceDescriptor", "duplicate")],
    ),
    m(
        "ST2067-3:2020:6.9.3/TrackIdNotUnique",
        E,
        &[("cpl/0/MainAudioSequence", "duplicate")],
    ),
    m(
        "ST2067-3:2020:7.2/SegmentDuration",
        E,
        &[("cpl/0/SourceDuration", "text:2")],
    ),
    m(
        "ST2067-3:2020:6.11.6/ResourceDuration",
        E,
        &[("cpl/0/IntrinsicDuration", "text:0")],
    ),
    m(
        "ST2067-3:2020:6.5.2/LocaleLanguageTagInvalid",
        E,
        &[(
            "cpl/0/ExtensionProperties",
            "insert-before:<LocaleList><Locale><LanguageList><Language>!!</Language></LanguageList></Locale></LocaleList>",
        )],
    ),
    m(
        "ST2067-3:2020:6.5.3/LocaleRegionInvalid",
        E,
        &[(
            "cpl/0/ExtensionProperties",
            "insert-before:<LocaleList><Locale><RegionList><Region>!!</Region></RegionList></Locale></LocaleList>",
        )],
    ),
    m(
        "ST2067-3:2020:6.5.4/ContentMaturityRatingAgencyDuplicate",
        E,
        &[(
            "cpl/0/ExtensionProperties",
            "insert-before:<LocaleList><Locale><ContentMaturityRatingList><ContentMaturityRating><Agency>http://www.mpaa.org/2003-ratings</Agency><Rating>R</Rating></ContentMaturityRating><ContentMaturityRating><Agency>http://www.mpaa.org/2003-ratings</Agency><Rating>PG</Rating></ContentMaturityRating></ContentMaturityRatingList></Locale></LocaleList>",
        )],
    ),
    m(
        "ST2067-3:2020:6.2.1.2/TimecodeRateMismatch",
        W,
        &[(
            "cpl/0/EssenceDescriptorList",
            "insert-after:<CompositionTimecode><TimecodeDropFrame>false</TimecodeDropFrame><TimecodeRate>25</TimecodeRate><TimecodeStartAddress>00:00:00:00</TimecodeStartAddress></CompositionTimecode>",
        )],
    ),
    m(
        "ST2067-3:2020:8/TimecodeStartAddressOutOfRange",
        E,
        &[(
            "cpl/0/EssenceDescriptorList",
            "insert-after:<CompositionTimecode><TimecodeDropFrame>false</TimecodeDropFrame><TimecodeRate>24</TimecodeRate><TimecodeStartAddress>00:00:00:30</TimecodeStartAddress></CompositionTimecode>",
        )],
    ),
    m(
        "ST2067-3:2020:6.12.5/HashAlgorithmMissing",
        E,
        &[(
            "cpl/0/TrackFileId",
            "insert-after:<Hash>AAAAAAAAAAAAAAAAAAAAAAAAAAA=</Hash>",
        )],
    ),
    m(
        "ST2067-3:2020:6.12.4/ResourceHashMismatch",
        E,
        &[(
            "cpl/0/TrackFileId",
            "insert-after:<Hash>AAAA</Hash><HashAlgorithm Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\"/>",
        )],
    ),
    m(
        "ST2067-3:2020:6.1.17/SignerWithoutSignature",
        E,
        &[(
            "cpl/0/SegmentList",
            "insert-after:<Signer><dsig:X509Data xmlns:dsig=\"http://www.w3.org/2000/09/xmldsig#\"><dsig:X509IssuerSerial><dsig:X509IssuerName>CN=x</dsig:X509IssuerName><dsig:X509SerialNumber>1</dsig:X509SerialNumber></dsig:X509IssuerSerial><dsig:X509SubjectName>CN=x</dsig:X509SubjectName></dsig:X509Data></Signer>",
        )],
    ),
    m(
        "ST2067-3:2020:5.3/CplMediaType",
        E,
        &[("pkl/Type#3", "text:application/octet-stream")],
    ),
    // ── ST 429-9:2014 (Asset Map) ──
    m(
        "ST429-9:2014:5.4/VolumeCountNotOne",
        E,
        &[("assetmap/VolumeCount", "text:2")],
    ),
    m(
        "ST429-9:2014:7.3/ChunkOffsetNotZero",
        E,
        &[("assetmap/Offset", "text:1")],
    ),
    m(
        "ST429-9:2014:7.2/ChunkVolumeIndexNotOne",
        E,
        &[("assetmap/VolumeIndex", "text:2")],
    ),
    m(
        "ST429-9:2014:7.4/ChunkLengthMismatch",
        E,
        &[("assetmap/Length", "text:1")],
    ),
    m(
        "ST429-9:2014:6.3/PklIdNotInAssetMap",
        E,
        &[(
            "assetmap/Id#5",
            "text:urn:uuid:6f1c2a52-5b0e-4c55-9f43-3a1d2b8e7c01",
        )],
    ),
    // ── ST 2067-21:2020 (App #2E), picture descriptor ──
    m(
        "ST2067-21:2020:6.2.1/AlphaTransparency",
        E,
        &[("trackfile/picture/item/descriptor/AlphaTransparency", "u8:1")],
    ),
    m(
        "ST2067-21:2020:6.2.2/TransferCharacteristicUnknown",
        E,
        &[(
            "trackfile/picture/item/descriptor/TransferCharacteristic",
            "hex:060e2b34040101060401010101010000",
        )],
    ),
    m(
        "ST2067-21:2020:6.5.2/J2CLayoutValue",
        E,
        &[("trackfile/picture/item/descriptor/ComponentMaxRef", "u32:4095")],
    ),
    // ── ST 2067-3:2020 (CPL), second batch ──
    m(
        "ST2067-3:2020:6.11.1/UniqueResourceId",
        E,
        &[("cpl/0/Id#7", "text:urn:uuid:11111111-1111-4111-8111-111111111111"), ("cpl/0/Id#9", "text:urn:uuid:11111111-1111-4111-8111-111111111111")],
    ),
    m(
        "ST2067-3:2020:6.10.1/UniqueSequenceId",
        E,
        &[("cpl/0/Id#6", "text:urn:uuid:11111111-1111-4111-8111-111111111111"), ("cpl/0/Id#8", "text:urn:uuid:11111111-1111-4111-8111-111111111111")],
    ),
    m(
        "ST2067-3:2020:6.8.1/ContentVersionIdInvalid",
        E,
        &[("cpl/0/Id#1", "text:")],
    ),
    m(
        "ST2067-3:2020:7.3/SegmentDurationIntegerEditUnits",
        E,
        &[("cpl/0/SourceDuration#1", "text:5999")],
    ),
    m(
        "ST2067-3:2020:6.12.5/HashAlgorithmWithoutHash",
        E,
        &[("cpl/0/TrackFileId#2", "insert-after:<HashAlgorithm Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\"/>")],
    ),
    m(
        "ST2067-3:2020:6.13/MarkerOffsetOutOfRange",
        E,
        &[("cpl/0/MainImageSequence", "insert-before:<MarkerSequence><Id>urn:uuid:11111111-1111-4111-8111-111111111111</Id><TrackId>urn:uuid:22222222-2222-4222-8222-222222222222</TrackId><ResourceList><Resource xsi:type=\"MarkerResourceType\"><Id>urn:uuid:33333333-3333-4333-8333-333333333333</Id><EditRate>24 1</EditRate><IntrinsicDuration>3</IntrinsicDuration><Marker><Label>FFOC</Label><Offset>4</Offset></Marker></Resource></ResourceList></MarkerSequence>")],
    ),
    m(
        "ST2067-3:2020:6.14.1.2/MarkerLabelUnknown",
        E,
        &[("cpl/0/MainImageSequence", "insert-before:<MarkerSequence><Id>urn:uuid:11111111-1111-4111-8111-111111111111</Id><TrackId>urn:uuid:22222222-2222-4222-8222-222222222222</TrackId><ResourceList><Resource xsi:type=\"MarkerResourceType\"><Id>urn:uuid:33333333-3333-4333-8333-333333333333</Id><EditRate>24 1</EditRate><IntrinsicDuration>3</IntrinsicDuration><Marker><Label>WIBL</Label><Offset>0</Offset></Marker></Resource></ResourceList></MarkerSequence>")],
    ),
    m(
        "ST2067-3:2020:6.1.10.1/DanglingEssenceDescriptor",
        E,
        &[("cpl/0/EssenceDescriptor#2", "duplicate"), ("cpl/0/Id#5", "text:urn:uuid:11111111-1111-4111-8111-111111111111")],
    ),
    // ── ST 2067-2:2020, second batch ──
    m("ST2067-2:2020:6.3.2/AudioEditRateMismatch", E, &[("cpl/0/EditRate#2", "text:96000 1"), ("cpl/0/IntrinsicDuration#1", "text:12000"), ("cpl/0/SourceDuration#1", "text:12000")]),
    m("ST2067-2:2020:6.4/CompositionEditRateMismatch", E, &[("cpl/0/EditRate#0", "text:48 1")]),
    m("ST2067-2:2020:5.3.4.1/SampleRateNotAudioSampleRate", E, &[("trackfile/audio/item/descriptor/SampleRate", "rational:96000/1")]),
    // ── Packing List, Asset Map and CPL structure ──
    m("ST429-8:2007:5.9/SignerWithoutSignature", E, &[("pkl/AssetList", "insert-after:<Signer><dsig:X509Data xmlns:dsig=\"http://www.w3.org/2000/09/xmldsig#\"><dsig:X509IssuerSerial><dsig:X509IssuerName>CN=x</dsig:X509IssuerName><dsig:X509SerialNumber>1</dsig:X509SerialNumber></dsig:X509IssuerSerial><dsig:X509SubjectName>CN=x</dsig:X509SubjectName></dsig:X509Data></Signer>")]),
    m("ST429-8:2007:6.5/TypeNotMime", E, &[("pkl/Type#3", "text:text/xml;bad")]),
    m("ST429-9:2014:6.4/ChunkCountNotOne", E, &[("assetmap/Chunk", "duplicate"), ("assetmap/Path#1", "text:./picture_5bc8a99d-65fb-44d3-9f6b-309d410537a2.mxf")]),
    m("ST429-9:2014:6.3/PackingListFlagNotPkl", E, &[("assetmap/Id#4", "insert-after:<PackingList>true</PackingList>")]),
    m("ST429-9:2014:A.2/PathCharacters", E, &[("trackfile/timed-text/file_name", "timed text.mxf")]),
    m("ST429-9:2014:A.2/PathTooLong", E, &[("trackfile/timed-text/file_name", "timed_text_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.mxf")]),
    m("ST429-9:2014:A.2/PathTooManySegments", E, &[("trackfile/timed-text/file_name", "a/b/c/d/e/f/g/h/i/j/timed_text.mxf")]),
    m("ST429-9:2014:A.3/AssetMapNotUtf8", E, &[("assetmap/?xml", "attr:encoding=ISO-8859-1")]),
    m("ST2067-2:2020:4.3/XmlDocumentNotUtf8", E, &[("pkl/?xml", "attr:encoding=ISO-8859-1")]),
    m("ST2067-2:2020:6.3.1/MainImageVirtualTrackCount", E, &[("cpl/0/MainImageSequence", "duplicate"), ("cpl/0/Id#8", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"), ("cpl/0/Id#9", "text:urn:uuid:bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb"), ("cpl/0/TrackId#1", "text:urn:uuid:cccccccc-cccc-4ccc-8ccc-cccccccccccc")]),
    m("ST2067-2:2020:6.6/SegmentShorterThanOneFrame", E, &[("cpl/0/SourceDuration#0", "text:0"), ("cpl/0/SourceDuration#1", "text:0"), ("cpl/0/SourceDuration#2", "text:0")]),
    m("ST2067-3:2020:6.9.3/VirtualTrackContinuity", E, &[("cpl/0/Segment", "duplicate"), ("cpl/0/Id#12", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"), ("cpl/0/Id#13", "text:urn:uuid:bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb"), ("cpl/0/Id#14", "text:urn:uuid:cccccccc-cccc-4ccc-8ccc-cccccccccccc"), ("cpl/0/Id#15", "text:urn:uuid:dddddddd-dddd-4ddd-8ddd-dddddddddddd"), ("cpl/0/Id#16", "text:urn:uuid:eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee"), ("cpl/0/Id#17", "text:urn:uuid:ffffffff-ffff-4fff-8fff-ffffffffffff"), ("cpl/0/Id#18", "text:urn:uuid:99999999-9999-4999-8999-999999999999"), ("cpl/0/SubtitlesSequence#1", "remove")]),
    m("ST2067-3:2020:6.9.3/VirtualTrackSequenceKind", E, &[("cpl/0/TrackId#0", "text:urn:uuid:11111111-1111-4111-8111-111111111111"), ("cpl/0/TrackId#1", "text:urn:uuid:22222222-2222-4222-8222-222222222222"), ("cpl/0/TrackId#2", "text:urn:uuid:33333333-3333-4333-8333-333333333333"), ("cpl/0/Segment", "duplicate"), ("cpl/0/Id#12", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"), ("cpl/0/Id#13", "text:urn:uuid:bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb"), ("cpl/0/Id#14", "text:urn:uuid:cccccccc-cccc-4ccc-8ccc-cccccccccccc"), ("cpl/0/Id#15", "text:urn:uuid:dddddddd-dddd-4ddd-8ddd-dddddddddddd"), ("cpl/0/Id#16", "text:urn:uuid:eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee"), ("cpl/0/Id#17", "text:urn:uuid:ffffffff-ffff-4fff-8fff-ffffffffffff"), ("cpl/0/Id#18", "text:urn:uuid:99999999-9999-4999-8999-999999999999"), ("cpl/0/TrackId#4", "text:urn:uuid:33333333-3333-4333-8333-333333333333"), ("cpl/0/TrackId#5", "text:urn:uuid:22222222-2222-4222-8222-222222222222")]),
    m("ST2067-3:2020:6.9.3.1/MarkerSequenceResourceType", E, &[("cpl/0/Id#4", "text:urn:uuid:eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee"), ("cpl/0/SourceEncoding#2", "text:urn:uuid:eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee"), ("cpl/0/MainImageSequence", "insert-before:<MarkerSequence><Id>urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa</Id><TrackId>urn:uuid:bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb</TrackId><ResourceList><Resource xsi:type=\"TrackFileResourceType\"><Id>urn:uuid:cccccccc-cccc-4ccc-8ccc-cccccccccccc</Id><EditRate>24 1</EditRate><IntrinsicDuration>3</IntrinsicDuration><EntryPoint>0</EntryPoint><SourceDuration>3</SourceDuration><SourceEncoding>urn:uuid:eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee</SourceEncoding><TrackFileId>urn:uuid:707b2d02-9d59-463f-97a2-cb98b2e2f7f5</TrackFileId></Resource></ResourceList></MarkerSequence>")]),
    // ── MXF items and structure, third batch ──
    m("ST2067-21:2020:6.2.1/StoredF2Offset", E, &[("trackfile/picture/item/descriptor/StoredF2Offset", "u32:1")]),
    m("ST2067-21:2020:6.2.1/SampledWidth", E, &[("trackfile/picture/item/descriptor/SampledWidth", "u32:1000")]),
    m("ST2067-21:2020:6.2.1/SampledHeight", E, &[("trackfile/picture/item/descriptor/SampledHeight", "u32:1000")]),
    m("ST2067-21:2020:6.2.1/SampledXOffset", E, &[("trackfile/picture/item/descriptor/SampledXOffset", "u32:1")]),
    m("ST2067-21:2020:6.2.1/SampledYOffset", E, &[("trackfile/picture/item/descriptor/SampledYOffset", "u32:1")]),
    m("ST2067-21:2020:6.2.1/ImageStartOffset", E, &[("trackfile/picture/item/descriptor/ImageStartOffset", "u32:1")]),
    m("ST2067-21:2020:6.2.1/ImageEndOffset", E, &[("trackfile/picture/item/descriptor/ImageEndOffset", "u32:1")]),
    m("ST2067-21:2020:6.2.1/DisplayF2Offset", E, &[("trackfile/picture/item/descriptor/DisplayF2Offset", "remove")]),
    m("ST2067-21:2020:6.2.1/FieldDominance", E, &[("trackfile/picture/item/descriptor/FieldDominance", "u8:1")]),
    m("ST2067-21:2020:6.2.1.3/FrameLayout", E, &[("trackfile/picture/item/descriptor/FrameLayout", "u8:2")]),
    m("ST2067-21:2020:5.2/FrameLayoutInterlaced", E, &[("trackfile/picture/item/descriptor/FrameLayout", "u8:1"), ("trackfile/picture/item/descriptor/FieldDominance", "u8:1")]),
    m("ST2067-21:2020:6.2.1.1/StoredSize", E, &[("trackfile/picture/item/descriptor/StoredWidth", "u32:1000"), ("trackfile/picture/item/descriptor/SampledWidth", "remove"), ("trackfile/picture/item/descriptor/DisplayWidth", "u32:1000")]),
    m("ST2067-21:2020:6.3.1/ComponentMaxRef", E, &[("trackfile/picture/item/descriptor/ComponentMaxRef", "remove")]),
    m("ST2067-21:2020:6.3.1/ComponentMinRef", E, &[("trackfile/picture/item/descriptor/ComponentMinRef", "remove")]),
    m("ST2067-21:2020:6.3.2/ComponentRefValues", E, &[("trackfile/picture/item/descriptor/ComponentMaxRef", "u32:1000")]),
    m("ST2067-21:2020:6.3.1/AlphaMaxRef", E, &[("trackfile/picture/item/descriptor/AlphaMaxRef", "u32:1")]),
    m("ST2067-21:2020:6.3.1/AlphaMinRef", E, &[("trackfile/picture/item/descriptor/AlphaMinRef", "u32:1")]),
    m("ST2067-21:2020:6.3.1/ScanningDirection", E, &[("trackfile/picture/item/descriptor/ScanningDirection", "u8:1")]),
    m("ST2067-21:2020:6.3.1/Palette", E, &[("trackfile/picture/item/descriptor/Palette", "hex:00000000")]),
    m("ST2067-21:2020:6.3.1/PaletteLayout", E, &[("trackfile/picture/item/descriptor/PaletteLayout", "hex:0000000000000000")]),
    // DCI P3 primaries with the BT.709 transfer: no COLOR system.
    m("ST2067-21:2020:6.2/ColorSystem", E, &[("trackfile/picture/item/descriptor/ColorPrimaries", "hex:060e2b34040101060401010103050000")]),
    m("ST2067-21:2020:6.2.4/ColorPrimariesUnknown", E, &[("trackfile/picture/item/descriptor/ColorPrimaries", "hex:060e2b340401010604010101037f0000")]),
    // COLOR.6 (P3 D65, PQ) without MaxCLL and MaxFALL in the CPL.
    m("ST2067-21:2020:7.5/MaxCLLMaxFALL", I, &[("trackfile/picture/item/descriptor/ColorPrimaries", "hex:060e2b340401010d0401010103060000"), ("trackfile/picture/item/descriptor/TransferCharacteristic", "hex:060e2b340401010d04010101010a0000")]),
    m("ST2067-21:2020:6.2.7/MasteringDisplayNotAllowed", E, &[("trackfile/picture/item/descriptor/MasteringDisplayPrimaries", "hex:8a4839d63a989c401d4c0fa0")]),
    m("ST2067-21:2020:6.2.7/MasteringDisplayAllOrNone", E, &[("trackfile/picture/item/descriptor/ColorPrimaries", "hex:060e2b340401010d0401010103060000"), ("trackfile/picture/item/descriptor/TransferCharacteristic", "hex:060e2b340401010d04010101010a0000"), ("trackfile/picture/item/descriptor/MasteringDisplayMaximumLuminance", "u32:1000"), ("cpl/0/ApplicationIdentification", "insert-after:<MaxCLL xmlns=\"http://www.smpte-ra.org/schemas/2067-21/2016\">1000</MaxCLL><MaxFALL xmlns=\"http://www.smpte-ra.org/schemas/2067-21/2016\">400</MaxFALL>")]),
    // Green first: the largest x is not the first primary.
    m("ST2067-21:2020:B.2/MasteringDisplayPrimariesOrder", W, &[("trackfile/picture/item/descriptor/ColorPrimaries", "hex:060e2b340401010d0401010103060000"), ("trackfile/picture/item/descriptor/TransferCharacteristic", "hex:060e2b340401010d04010101010a0000"), ("trackfile/picture/item/descriptor/MasteringDisplayMaximumLuminance", "u32:1000"), ("trackfile/picture/item/descriptor/MasteringDisplayMinimumLuminance", "u32:1"), ("trackfile/picture/item/descriptor/MasteringDisplayWhitePointChromaticity", "hex:3d1340a4"), ("trackfile/picture/item/descriptor/MasteringDisplayPrimaries", "hex:3a989c408a4839d61d4c0fa0"), ("cpl/0/ApplicationIdentification", "insert-after:<MaxCLL xmlns=\"http://www.smpte-ra.org/schemas/2067-21/2016\">1000</MaxCLL><MaxFALL xmlns=\"http://www.smpte-ra.org/schemas/2067-21/2016\">400</MaxFALL>")]),
    // Two ColorPrimary values instead of three: the third is absent.
    m("ST2067-21:2020:B.2/ColorPrimaryValue", E, &[("trackfile/picture/item/descriptor/ColorPrimaries", "hex:060e2b340401010d0401010103060000"), ("trackfile/picture/item/descriptor/TransferCharacteristic", "hex:060e2b340401010d04010101010a0000"), ("trackfile/picture/item/descriptor/MasteringDisplayMaximumLuminance", "u32:1000"), ("trackfile/picture/item/descriptor/MasteringDisplayMinimumLuminance", "u32:1"), ("trackfile/picture/item/descriptor/MasteringDisplayWhitePointChromaticity", "hex:3d1340a4"), ("trackfile/picture/item/descriptor/MasteringDisplayPrimaries", "hex:8a4839d63a989c40"), ("cpl/0/ApplicationIdentification", "insert-after:<MaxCLL xmlns=\"http://www.smpte-ra.org/schemas/2067-21/2016\">1000</MaxCLL><MaxFALL xmlns=\"http://www.smpte-ra.org/schemas/2067-21/2016\">400</MaxFALL>")]),
    m("ST2067-2:2020:5.1.5/PackageUidForm", E, &[("trackfile/picture/item/SourcePackage/PackageID", "patch:14:01"), ("trackfile/picture/item/EssenceData/LinkedPackageID", "patch:14:01"), ("trackfile/picture/item/SourceClip#0/SourcePackageID", "patch:14:01")]),
    m("ST2067-2:2020:5.3.3/WaveClipLengthNotEightBytes", E, &[("trackfile/audio/element_length", "4")]),
    m("ST2067-2:2020:5.3.4.1/ChannelCount", E, &[("trackfile/audio/item/descriptor/ChannelCount", "remove")]),
    // The Uncompressed Sound Coding label, which ST 382 says should be absent.
    m("ST2067-2:2020:5.3.3/SoundEssenceCodingPresent", W, &[("trackfile/audio/item/descriptor/SoundCompression", "hex:060e2b340401010a040202017f000000")]),
    m("ST2067-2:2020:5.4.2/TimedTextMappingKindNot0x13", E, &[("trackfile/timed-text/item/descriptor/ContainerFormat", "hex:060e2b340401010a0d01030102140101"), ("trackfile/timed-text/essence_containers", "urn:smpte:ul:060e2b34.0401010a.0d010301.02140101"), ("trackfile/timed-text/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010a0d01030102140101")]),
    m("ST2067-2:2020:6.8/EssenceDescriptorDiffersFromTrackFile", E, &[("cpl/0/ImageAspectRatio", "text:4/3")]),
    m("ST377-4:2012:6.3/MCALinkIDMissing", E, &[("trackfile/audio/item/AudioChannelLabelSubDescriptor#0/MCALinkID", "remove")]),
    m("ST377-4:2012:6.3.2/MCALinkIDNotUnique", E, &[("trackfile/audio/item/AudioChannelLabelSubDescriptor/MCALinkID", "hex:00112233445566778899aabbccddeeff")]),
    m("ST377-4:2012:6.4.1/SoundfieldGroupLinkIDMismatch", E, &[("trackfile/audio/item/AudioChannelLabelSubDescriptor#0/SoundfieldGroupLinkID", "hex:00112233445566778899aabbccddeeff")]),
    // UTF-16 "1x": starts with a digit.
    m("ST377-4:2012:6.3.3/MCATagSymbolSyntax", E, &[("trackfile/audio/item/AudioChannelLabelSubDescriptor#0/MCATagSymbol", "hex:00310078")]),
    // "!!" is no RFC 5646 tag.
    m("ST377-4:2012:6.3.6/RFC5646SpokenLanguageSyntax", E, &[("trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/RFC5646SpokenLanguage", "hex:2121")]),
    m("ST377-1:2011:B.9/SequenceDurationMismatch", E, &[("trackfile/picture/item/Sequence#0/ComponentLength", "i64:2")]),
    m("ST377-1:2011:F.2/FileDescriptorEssenceContainerMissing", E, &[("trackfile/picture/item/descriptor/ContainerFormat", "remove")]),
    m("ST377-1:2011:A.2/PrefaceEssenceContainersIncomplete", E, &[("trackfile/picture/item/Preface/EssenceContainers", "hex:0000000100000010060e2b34040101010d01030102060200")]),
    m("ST377-1:2011:6.2.7/FooterPartitionMissing", E, &[("trackfile/picture/footer", "false")]),
    m("ST377-1:2011:6.2.1/RunInPresent", E, &[("trackfile/picture/run_in", "hex:0000000000")]),
    // No Content Storage set: the Preface's reference resolves to nothing.
    m("ST377-1:2011:A.2/ContentStorageMissing", E, &[("trackfile/picture/klv/remove", "ContentStorage")]),
    // Identification, Primer Pack, Preface: a set before the Primer Pack.
    m("ST377-1:2011:9.1/PrimerPackNotFirst", E, &[("trackfile/picture/klv/move-after", "primer after Identification"), ("trackfile/picture/klv/move-after", "Preface after primer")]),
    m("ST377-1:2011:6.2.4/HeaderPartitionOpen", W, &[("trackfile/picture/header_status", "open-complete"), ("trackfile/picture/footer_header_metadata", "false")]),
    m("ST2067-5:2020:5.3/MaterialPackageDurationMismatch", E, &[("trackfile/picture/item/SourceClip#0/ComponentLength", "i64:2"), ("trackfile/picture/item/Sequence#0/ComponentLength", "i64:2")]),
    m("ST2067-5:2020:5.3/MaterialPackageSourceClipNotSingle", E, &[("trackfile/picture/item/Sequence#0/ComponentObjects", "refs:SourceClip#0,SourceClip#0"), ("trackfile/picture/item/Sequence#0/ComponentLength", "i64:6")]),
    m("ST2067-5:2020:5.3/DurationNotAccurate", E, &[("trackfile/picture/item/SourceClip/ComponentLength", "i64:2"), ("trackfile/picture/item/Sequence/ComponentLength", "i64:2")]),
    m("ST2067-5:2020:5.3/DurationUnknown", E, &[("trackfile/picture/item/SourceClip#1/ComponentLength", "i64:-1"), ("trackfile/picture/item/Sequence#1/ComponentLength", "i64:-1")]),
    m("ST2067-5:2020:5.3/EssenceContainerDataNotSingle", E, &[("trackfile/picture/item/ContentStorage/EssenceDataObjects", "refs:")]),
    m("ST2067-5:2020:5.3/EssenceContainerDataStreamIds", E, &[("trackfile/picture/item/EssenceData/IndexStreamID", "u32:1")]),
    // The File Package track's sequence holds timecode, not picture.
    m("ST2067-5:2020:5.1.3/EssenceTrackNotSingle", E, &[("trackfile/picture/item/Sequence#1/ComponentDataDefinition", "hex:060e2b34040101010103020101000000")]),
    m("ST2067-5:2020:5.3.1/GenerationIdNotResolved", E, &[("trackfile/picture/item/Identification/GenerationID", "hex:00112233445566778899aabbccddeeff")]),
    m("ST2067-5:2020:5.1.7/PictureNotFrameWrapped", E, &[("trackfile/picture/item/descriptor/ContainerFormat", "hex:060e2b340401010d0d010301020c0200"), ("trackfile/picture/essence_containers", "urn:smpte:ul:060e2b34.0401010d.0d010301.020c0200"), ("trackfile/picture/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010d0d010301020c0200")]),
    m("ST2067-5:2020:5.3/TrackEditRate", E, &[("trackfile/picture/item/TimelineTrack#0/EditRate", "rational:25/1")]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_builds_a_recipe_with_a_unique_place() {
        let mut places = std::collections::BTreeSet::new();
        for e in RULE_MUTATIONS {
            let r = e.recipe().unwrap_or_else(|err| panic!("{}: {err}", e.code));
            assert!(
                places.insert((e.spec_edition(), r.name.clone())),
                "{} twice",
                e.code
            );
            assert!(e.mutations.iter().all(|(t, _)| !t.is_empty()));
        }
    }

    #[test]
    fn rule_names_in_kebab_case() {
        // Made-up names: a real rule name here would count as a test of
        // that rule in the traceability scan.
        for (name, slug) in [
            ("SomeThingDuplicate", "some-thing-duplicate"),
            ("MCATagX", "mca-tag-x"),
            ("GroupMissingMCAAudioKind", "group-missing-mca-audio-kind"),
            ("J2CLayoutX", "j2c-layout-x"),
            ("RFC5646TagX", "rfc5646-tag-x"),
            ("PatternNotOP1A", "pattern-not-op1a"),
            ("EncodingNotUTF8", "encoding-not-utf8"),
            ("BitsNot24", "bits-not24"),
            ("UuidNotRfc9999", "uuid-not-rfc9999"),
        ] {
            assert_eq!(kebab(name), slug);
        }
    }
}
