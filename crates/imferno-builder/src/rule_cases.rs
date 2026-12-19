//! Requirement-targeted mutations: for a catalogue rule of one edition,
//! the recipe change that breaks exactly that rule in an otherwise valid
//! package.
//!
//! Each entry of [`RULE_MUTATIONS`] becomes a recipe named after its rule
//! in kebab-case, or by the name the entry gives ([`RuleMutation::name`]),
//! on its base preset ([`BASE`] unless it names another), committed as
//! `corpus/recipes/mutations/<spec>-<edition>/<name>.toml`
//! (e.g. `mutations/st2067-2-2020/application-identification-duplicate.toml`).
//! The corpus tests check
//! that each adds exactly its rule, with its severity, and nothing else.
//! The severity is a string (`Error`, `Warning`) so this crate does not
//! depend on the validator.

use crate::recipe::{MutationSpec, Recipe, RecipeError};

/// The name of the case of ST 429-9:2014 AssetMapFolderNameTooLong, and of
/// the folder its package is written in: 101 characters, one more than
/// Annex A.4 allows the folder that holds the Asset Map.
pub const LONG_FOLDER_NAME: &str =
    "asset-map-folder-name-too-long-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// The preset a mutation starts from unless its entry names another, and
/// its seed.
pub const BASE: (&str, u64) = ("app2e2020-base", 5);

/// The other base presets an entry can name, for a rule that exists only
/// in another edition (seeds as in [`CLEAN_PRESETS`]).
pub const APP2_2013: (&str, u64) = ("app2v2013-base", 1);
pub const APP2_2016: (&str, u64) = ("app2v2016-base", 2);
pub const APP2_2016_RGB: (&str, u64) = ("app2v2016-rgb", 2);
pub const APP2E_2020_YCC: (&str, u64) = ("app2e2020-ycc-p5994", 7);
pub const APP2E_2023: (&str, u64) = ("app2e2023-base", 8);
pub const APP2E_2023_HT: (&str, u64) = ("app2e2023-uhd-ht", 9);
pub const APP2E_2026: (&str, u64) = ("app2e2026-base", 10);
pub const APP2E_2026_HT: (&str, u64) = ("app2e2026-b12-ht-nott", 11);
/// App #2E 2020 with an Output Profile List.
pub const APP2E_2020_OPL: (&str, u64) = ("app2e2020-opl", 12);
/// App #2E 2020 with a Sidecar Composition Map.
pub const APP2E_2020_SCM: (&str, u64) = ("app2e2020-scm", 13);
/// App #2 2013 with an Output Profile List.
pub const APP2_2013_OPL: (&str, u64) = ("app2v2013-opl", 14);
/// App #2E 2020 with an ISXD Track File (ST 2067-202:2023).
pub const APP2E_2020_ISXD: (&str, u64) = ("app2e2020-isxd", 15);
/// App #2E 2020 with an IAB Track File, checked against ST 2067-201:2026
/// (the newest edition citing ST 2067-2:2020).
pub const APP2E_2020_IAB: (&str, u64) = ("app2e2020-iab", 16);
/// App #2E 2016 with an IAB Track File, checked against ST 2067-201:2019
/// (the edition citing ST 2067-2:2016).
pub const APP2E_2016_IAB: (&str, u64) = ("app2e2016-iab", 17);

/// A CPL edit of an `APP2E_2020_IAB` package that makes its IAB edition
/// ST 2067-201:2026 rather than assumed: the CPL copy of the IAB Essence
/// Descriptor carries a Max Object Count, an item only 2026 defines (§5.8.2;
/// 0, the most Object Definitions in the builder's frames). The IAB Track
/// File then follows ST 377-4:2021, which 2026 cites, as it does under the
/// assumed ST 2067-201:2026 without this edit.
pub const IAB_2026: (&str, &str) = (
    "cpl/0/ReferenceAudioAlignmentLevel#1",
    "insert-after:<ns2:IABMaxObjectCount xmlns:ns2=\"http://www.smpte-ra.org/reg/335/2012\">0</ns2:IABMaxObjectCount>",
);

/// App #2E 2020 with an MGA S-ADM Track File (ST 2067-203:2023).
pub const APP2E_2020_SADM: (&str, u64) = ("app2e2020-sadm", 18);
/// App #2E 2020 whose S-ADM Virtual Track plays two Track Files.
pub const APP2E_2020_SADM2: (&str, u64) = ("app2e2020-sadm-sadm2", 21);
/// App #2E 2026 with an ADM Audio Track File (ST 2067-204:2026-05).
pub const APP2E_2026_ADM: (&str, u64) = ("app2e2026-adm", 19);
/// App #2E 2026 whose ADM Audio Virtual Track plays two Track Files.
pub const APP2E_2026_ADM2: (&str, u64) = ("app2e2026-adm-adm2", 22);
/// Application #5 ACES (ST 2067-50:2018).
pub const APP5: (&str, u64) = ("app5v2018-base", 20);
/// Application #5 whose Main Image track plays two Track Files.
pub const APP5_SPLIT: (&str, u64) = ("app5v2018-picture2", 23);

/// App #2E 2020 whose CPL is signed (TEST-ONLY keys and certificates
/// derived from the seed, see [`crate::sign`]).
pub const APP2E_2020_SIGNED_CPL: (&str, u64) = ("app2e2020-signed-cpl", 24);
/// App #2E 2020 whose Packing List is signed.
pub const APP2E_2020_SIGNED_PKL: (&str, u64) = ("app2e2020-signed-pkl", 24);
/// App #2E 2020 whose CPL and Packing List are signed.
pub const APP2E_2020_SIGNED_BOTH: (&str, u64) = ("app2e2020-signed-cpl-signed-pkl", 24);
/// App #2E 2020 with a signed Sidecar Composition Map.
pub const APP2E_2020_SIGNED_SCM: (&str, u64) = ("app2e2020-scm-signed-scm", 24);

/// App #2E 2020 whose picture Track File is encrypted (ST 429-6,
/// AES-128-CBC with a TEST key derived from the seed, see [`crate::crypt`]).
pub const APP2E_2020_ENCRYPTED: (&str, u64) = ("app2e2020-encrypted", 28);
/// App #2E 2020 whose picture Track File carries frame integrity MICs
/// (ST 2067-2:2020 §5.2.4).
pub const APP2E_2020_INTEGRITY: (&str, u64) = ("app2e2020-integrity", 28);

/// App #2E 2020 whose ISXD Virtual Track plays two Track Files.
pub const APP2E_2020_ISXD2: (&str, u64) = ("app2e2020-isxd-isxd2", 29);
/// App #2E 2020 whose IAB Virtual Track plays two Track Files.
pub const APP2E_2020_IAB2: (&str, u64) = ("app2e2020-iab-iab2", 30);
/// App #2E 2020 whose ISXD Track File is encrypted (ST 429-6, AES-128-CBC
/// with a TEST key derived from the seed, see [`crate::crypt`]).
pub const APP2E_2020_ISXD_ENCRYPTED: (&str, u64) = ("app2e2020-isxd-encrypted", 45);
/// App #2E 2020 whose Main Image track plays two Track Files.
pub const APP2E_2020_PICTURE2: (&str, u64) = ("app2e2020-picture2", 31);
/// App #2 2016 whose Main Image track plays two Track Files.
pub const APP2_2016_PICTURE2: (&str, u64) = ("app2v2016-picture2", 32);

/// App #2E 2020 whose Main Image track plays a stereoscopic pair (ST 2067-2
/// Annex C).
pub const APP2E_2020_STEREO: (&str, u64) = ("app2e2020-stereo", 33);
/// App #2E 2020 with a stereoscopic Y'C'BC'R picture at 25 frames per
/// second: the rate and components of the interlaced column of §5.2
/// Table 3.
pub const APP2E_2020_YCC_STEREO: (&str, u64) = ("app2e2020-ycc-p25-stereo", 48);
/// App #2E 2020 with an interlaced Y'C'BC'R picture at 25 frames per
/// second (ST 422 I1: a field per essence element).
pub const APP2E_2020_YCC_I25: (&str, u64) = ("app2e2020-ycc-i25", 49);
/// App #2E 2020 with an Ancillary Data Track File (ST 2067-2 §5.5).
pub const APP2E_2020_ANC: (&str, u64) = ("app2e2020-anc", 34);
/// App #2E 2020 with a CDP Virtual Track (ST 2067-2 §6.3.5).
pub const APP2E_2020_CDP: (&str, u64) = ("app2e2020-cdp", 35);
/// App #2E 2020 whose audio Virtual Track plays two Track Files.
pub const APP2E_2020_AUDIO2: (&str, u64) = ("app2e2020-audio2", 36);
/// App #2E 2020 with two audio Virtual Tracks.
pub const APP2E_2020_AUDIOB: (&str, u64) = ("app2e2020-audiob", 37);
/// App #2E 2020 whose soundfield group is in a group of soundfield groups.
pub const APP2E_2020_GOSG: (&str, u64) = ("app2e2020-gosg", 38);
/// App #2E 2020 with an audio Track File no CPL plays.
pub const APP2E_2020_UNPLAYED: (&str, u64) = ("app2e2020-unplayed", 39);
/// App #2E 2020 with an Ancillary Data Track File no CPL plays.
pub const APP2E_2020_UNPLAYED_ANC: (&str, u64) = ("app2e2020-unplayed-anc", 42);
/// App #2 2013 with an Ancillary Data Track File no CPL plays.
pub const APP2_2013_UNPLAYED_ANC: (&str, u64) = ("app2v2013-unplayed-anc", 43);
/// App #2E 2020 with an MPEG-2 video Track File no CPL plays.
pub const APP2E_2020_UNPLAYED_MPEG: (&str, u64) = ("app2e2020-unplayed-mpeg", 50);
/// App #2 2013 with an MPEG-2 video Track File no CPL plays.
pub const APP2_2013_UNPLAYED_MPEG: (&str, u64) = ("app2v2013-unplayed-mpeg", 51);
/// App #2E 2020 whose timed text document uses a font it carries.
pub const APP2E_2020_TTFONT: (&str, u64) = ("app2e2020-ttfont", 40);
/// App #2E 2020 with a picture Track File alone: cases with minutes of
/// picture, whose audio would make the package large.
pub const APP2E_2020_PICTURE_ONLY: (&str, u64) = ("app2e2020-noaudio-nott", 41);
/// App #2E 2020 with 5.1 audio.
pub const APP2E_2020_PCM51: (&str, u64) = ("app2e2020-uhd-b12-pcm51", 6);

/// The presets that give a valid package, with their seeds: the corpus
/// tests check each validates without errors.
pub const CLEAN_PRESETS: &[(&str, u64)] = &[
    ("app2v2013-base", 1),
    ("app2v2016-base", 2),
    APP2_2016_RGB,
    ("app2e2014-base", 3),
    ("app2e2016-rgb-p25", 4),
    ("app2e2020-base", 5),
    ("app2e2020-uhd-b12-pcm51", 6),
    ("app2e2020-ycc-p5994", 7),
    ("app2e2023-base", 8),
    ("app2e2023-uhd-ht", 9),
    ("app2e2026-base", 10),
    ("app2e2026-b12-ht-nott", 11),
    APP2E_2020_SCM,
    APP2E_2020_ISXD,
    APP2E_2020_SIGNED_CPL,
    APP2E_2020_SIGNED_PKL,
    APP2E_2020_SIGNED_BOTH,
    APP2E_2020_SIGNED_SCM,
    APP2E_2020_INTEGRITY,
    APP2E_2020_ISXD2,
    APP2E_2020_PICTURE2,
    APP2_2016_PICTURE2,
    APP2E_2020_STEREO,
    APP2E_2020_YCC_STEREO,
    APP2E_2020_YCC_I25,
    APP2E_2020_AUDIO2,
    APP2E_2020_AUDIOB,
    APP2E_2020_GOSG,
    APP2E_2020_TTFONT,
    APP2E_2020_PICTURE_ONLY,
];

/// The presets with an IAB Track File, with their seeds: valid packages,
/// with two Info notices imferno gives every IAB package: the CPL names no
/// ST 2067-201 edition, so one is assumed; and under 2026 the IAB Channel
/// SubDescriptors it recommends per bed channel are absent, which it cannot
/// judge without decoding the bitstream. The corpus tests check each
/// validates without errors.
pub const IAB_PRESETS: &[(&str, u64)] = &[APP2E_2020_IAB, APP2E_2016_IAB, APP2E_2020_IAB2];

/// The presets with an Output Profile List, with their seeds: valid
/// packages, but not fully validated, as imferno says: it does not check
/// whether the macros fit the essence they apply to, nor the audio
/// channels MCA Handles select, and has no schemas for the macros of
/// ST 2067-101 and ST 2067-103. The corpus tests check each validates
/// without errors.
pub const OPL_PRESETS: &[(&str, u64)] = &[APP2E_2020_OPL, APP2_2013_OPL];

/// The presets with MGA S-ADM or ADM audio, of Application #5, or with
/// ancillary data, with their seeds: valid packages, not fully validated,
/// as imferno says: it does not read the S-ADM and ADM metadata nor the
/// ST 2131 label sets, nor the ANC packets of ancillary data
/// (ExtensionSequenceNotValidated), nor decode the ACES images
/// (ApplicationNotFullyValidated). The corpus tests check each validates
/// without errors.
pub const PLUGIN_PRESETS: &[(&str, u64)] = &[
    APP2E_2020_SADM,
    APP2E_2020_SADM2,
    APP2E_2026_ADM,
    APP2E_2026_ADM2,
    APP5,
    APP5_SPLIT,
    APP2E_2020_ANC,
    APP2E_2020_CDP,
];

/// The presets with an encrypted Track File, with their seeds: valid
/// packages, but not fully validated, as imferno says: without the key it
/// does not check the encrypted essence itself
/// (EncryptedEssenceNotChecked). The corpus tests check each validates
/// without errors.
pub const ENCRYPTED_PRESETS: &[(&str, u64)] = &[APP2E_2020_ENCRYPTED, APP2E_2020_ISXD_ENCRYPTED];

/// The presets with a Track File no CPL plays, with their seeds: valid
/// packages, with the Info notice that the Track File is not used. The
/// corpus tests check each validates without errors.
pub const UNPLAYED_PRESETS: &[(&str, u64)] = &[
    APP2E_2020_UNPLAYED,
    APP2E_2020_UNPLAYED_ANC,
    APP2_2013_UNPLAYED_ANC,
    APP2E_2020_UNPLAYED_MPEG,
    APP2_2013_UNPLAYED_MPEG,
];

/// The showcase presets, with their seeds: valid packages of two seconds
/// of a title card you can look at and a tone burst per audio channel
/// ([`crate::showcase`]), one per committed title card codestream. Their
/// cases are `showcase/<preset>`; they are no playground examples (their
/// essence is too large for the browser build). The corpus tests check
/// each validates without errors.
pub const SHOWCASE_PRESETS: &[(&str, u64)] = &[
    ("app2v2013-showcase", 44),
    ("app2e2020-ycc-showcase", 45),
    ("app2e2020-uhd-b12-pcm51-showcase", 46),
    ("app2e2023-uhd-ht-showcase", 47),
];

/// A finding: its code and severity.
pub type Finding = (&'static str, &'static str);

/// The presets that change one thing of [`BASE`] (same seed), with the
/// finding each adds to it, `(code, severity)`, or `None` when the change
/// is allowed. The corpus tests check each adds exactly that finding.
pub const PRESET_FAULTS: &[(&str, u64, Option<Finding>)] = &[
    (
        "app2e2020-kag512",
        5,
        Some(("ST2067-5:2020:5.2.5/KagSizeNotOne", "Error")),
    ),
    (
        "app2e2020-idx-missing",
        5,
        Some(("ST2067-5:2020:5.1.1/IndexTablesIncomplete", "Error")),
    ),
    (
        "app2e2020-idx-lead",
        5,
        Some(("ST2067-2:2020:5.1.4/IndexPartitionNotFollowing", "Error")),
    ),
    (
        "app2e2020-idx-footer",
        5,
        Some(("ST2067-5:2020:5.1.5/PartitionMixedContent", "Error")),
    ),
    (
        "app2e2020-rip-missing",
        5,
        Some(("ST2067-5:2020:5.1.5/RandomIndexPackMissing", "Error")),
    ),
    // An open header closed by a closed, complete footer is allowed.
    ("app2e2020-header-open", 5, None),
    (
        "app2e2020-rate-mismatch",
        5,
        Some(("ST2067-2:2020:6.3.1/MainImageEditRateMismatch", "Error")),
    ),
    (
        "app2e2020-index-rate-mismatch",
        5,
        Some(("ST377-1:2011:11.2.3/IndexEditRateNotTrackEditRate", "Error")),
    ),
    (
        "app2e2020-mcatitle-missing",
        5,
        Some((
            "ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCATitle",
            "Error",
        )),
    ),
];

/// The outcome a built-in preset is built for (the recipe's `expect`):
/// `valid` for the presets of the lists of valid packages above, the
/// finding of [`PRESET_FAULTS`] (or `valid` when the change is allowed);
/// `None` for any other preset.
pub fn preset_expect(name: &str) -> Option<String> {
    if let Some((_, _, fault)) = PRESET_FAULTS.iter().find(|(n, _, _)| *n == name) {
        return Some(match fault {
            Some((code, severity)) => format!("{code} {severity}"),
            None => "valid".to_string(),
        });
    }
    [
        CLEAN_PRESETS,
        IAB_PRESETS,
        OPL_PRESETS,
        PLUGIN_PRESETS,
        ENCRYPTED_PRESETS,
        UNPLAYED_PRESETS,
        SHOWCASE_PRESETS,
    ]
    .concat()
    .iter()
    .any(|(n, _)| *n == name)
    .then(|| "valid".to_string())
}

/// The seed a built-in preset is committed with under
/// `corpus/recipes/presets/` (the lists of valid presets above and
/// [`PRESET_FAULTS`]); `None` for a name that is not one of them.
pub fn committed_preset(name: &str) -> Option<u64> {
    PRESET_FAULTS
        .iter()
        .map(|(n, s, _)| (*n, *s))
        .chain(
            [
                CLEAN_PRESETS,
                IAB_PRESETS,
                OPL_PRESETS,
                PLUGIN_PRESETS,
                ENCRYPTED_PRESETS,
                UNPLAYED_PRESETS,
                SHOWCASE_PRESETS,
            ]
            .concat(),
        )
        .find(|(n, _)| *n == name)
        .map(|(_, s)| s)
}

/// The committed recipe of two CPLs, of App #2E 2023 and 2026, sharing
/// one picture Track File.
pub const TWO_EDITIONS: &str = r#"
format = 10
name = "app2e-two-editions"
case = "presets/app2e-two-editions"
seed = 7
description = "Two CPLs, one of App #2E 2023 and one of App #2E 2026, that share one HD picture Track File. The first plays stereo audio, the second 5.1 audio."
expect = "valid"

[[track_file]]
role = "picture"
kind = "picture"
app = "app2e2023"

[[track_file]]
role = "audio"
kind = "audio"

[[track_file]]
role = "audio-51"
kind = "audio"
channels = 6

[[cpl]]
app = "app2e2023"
track_files = ["picture", "audio"]

[[cpl]]
app = "app2e2026"
track_files = ["picture", "audio-51"]
"#;

/// One rule and the change that breaks it.
#[derive(Debug, Clone, Copy)]
pub struct RuleMutation {
    /// The finding code: `<SPEC>:<edition>:<clause>/<Name>`.
    pub code: &'static str,
    pub severity: &'static str,
    /// `(target, value)` mutations, see [`MutationSpec`].
    pub mutations: &'static [(&'static str, &'static str)],
    /// The preset the mutation starts from, and its seed: [`BASE`] unless
    /// the rule exists only in another edition.
    pub base: (&'static str, u64),
    /// The name of its case, given where the rule name in kebab-case
    /// ([`RuleMutation::slug`]) is taken by another entry in its folder
    /// ([`RuleMutation::named`]).
    pub name: Option<&'static str>,
    /// The codes that come with this entry's mutation by necessity, where
    /// they come with this mutation only and not with every mutation of
    /// its rule ([`RuleMutation::with`]); else those of [`COMPANIONS`].
    pub with: &'static [&'static str],
}

/// Findings that come with a rule mutation by necessity: (rule code, the
/// codes that come with it).
///
/// A Picture Essence Coding label of a profile, level or frame size the
/// JPEG 2000 table does not list (J2KProfileNotAllowed, J2K4KResolution,
/// J2KHtNotAllowed) is that of the codestream too, or the label does not
/// name the codestream's profile (PictureEssenceCodingRsiz): the codestream
/// is then outside the table as well (CodestreamProfileNotListed).
/// So is an image outside the frame size of the 2k IMF or Broadcast
/// Contribution column of a label of that profile (J2K2KResolution,
/// J2KBcpResolution): its StoredWidth and StoredHeight are the codestream's
/// image size (§6.2.1.1, or StoredSize fires). The 2k IMF profiles of ITU-T
/// T.800 allow no larger Xsiz or Ysiz than the 2k column either (Table
/// A.51, A.52), so a 2k codestream outside the column also breaks its
/// profile (CodestreamProfileConstraints); the Broadcast Contribution
/// profiles set no image size (Table A.48).
///
/// A soundfield group labelled as one with fewer channels than it has
/// (ST 2067-2 §5.3.6.6, SoundfieldChannelCount) also has channels that are
/// not channels of the group it is labelled as
/// (SoundfieldGroupChannelNotMember): 5.1 channels under Standard Stereo.
///
/// Two chunks that are each the whole asset are the only way to break
/// ST 429-9:2014 §6.4 alone (any split of the asset also breaks §7.3 and
/// §7.4); they do not join into one file, so imferno also says that the
/// asset as a whole was not checked (ChunksNotJoined, not fully validated).
///
/// A Track File that is not MXF (ST 377-1 §6.1.1) has no header metadata
/// to read the IDs of the file from, so imferno also says it skipped
/// checking the file against its IDs (TrackFileIdentityNotValidated, not
/// fully validated).
///
/// Essence after a partition pack whose BodySID is 0 (ST 377-1 §7.1,
/// EssenceWithoutBodySid) is not found by imferno's JPEG 2000 reader,
/// which takes the essence partitions by their BodySID, so imferno also
/// says it did not check the codestreams (CodestreamNotChecked).
///
/// A picture Track File of ST 2067-5:2020 labelled clip-wrapped
/// (PictureNotFrameWrapped, §5.1.7) is either labelled so over
/// frame-wrapped elements, which the label then does not correspond to
/// (§5.2.2, EssenceContainerLabelMismatch), or clip-wrapped indeed, which
/// breaks the P1 or I1 wrapping ST 2067-21:2020 and later ask of the
/// Image Track Files every Application of ST 2067-5:2020 plays (§6.1.1;
/// imferno reads a clip-wrapped element as one frame then, and reports
/// FrameNotOneCodestream). The case is the first. Either way the label
/// names mode Cn, not P1 or I1 (WrappingNotP1 for its progressive
/// picture).
///
/// A JPEG 2000 Picture Sub Descriptor missing from the Track File
/// (ST 2067-21 §6.5.1, Jpeg2000SubDescriptorMissing) is missing from the
/// CPL's copy of the descriptor too (Jpeg2000SubDescriptor), or that copy
/// is not the Track File's descriptor (ST 2067-2 §6.8,
/// EssenceDescriptorDiffersFromTrackFile). For the same reason a CPL copy
/// without one, its Track File in the package, comes with one of those
/// two. The cases leave both out.
///
/// The same holds for ST 2067-20 §6.1.2.4.1, which App #2 checks on the
/// Track File (Jpeg2000SubDescriptorMissing) and on the CPL's copy
/// (Jpeg2000SubDescriptor).
///
/// A Primary Package that names no set, or a set that is not a Package
/// (ST 377-1 §4.1, InFileWeakReferenceTargetMissing and
/// InFileWeakReferenceTargetType), does not name the top-level File
/// Package either (ST 2067-5 §5.1.1, PrimaryPackageNotFilePackage).
///
/// Those Jpeg2000SubDescriptor cases leave the Sub Descriptor set in the
/// Track File and take it out of the descriptor's SubDescriptors: the set
/// is then reached from no Strong Reference of the Preface (ST 377-1
/// §9.5.1, SetNotReachedFromPreface).
///
/// A Track File's Sample Rate other than its Audio Sample Rate is, under
/// ST 2067-2:2020, SampleRateNotAudioSampleRate (§5.3.4.1 Table 4) on the
/// Track File and on the CPL's copy of its descriptor, in place of the ST
/// 382 §7.2 warning (SampleRateNotAudioSamplingRate); so the ST 382 cases
/// are on App #2 packages of 2013 and 2016.
///
/// An interlaced frame of an odd number of lines (ST 2067-21 §5.2.2.4,
/// InterlacedLinesOdd) has fields of two heights. StoredHeight is the
/// height of a field (§6.2.1.1, StoredSize), and so is the Ysiz of the
/// JPEG 2000 sub-descriptor (§6.1.1, CodestreamSubDescriptorMismatch): one
/// value each, which one of the two fields does not have.
///
/// A 4:2:2 codestream whose full-resolution component is not component
/// 0 (ST 2067-21 §5.5.3, ComponentOrder) breaks the sub-sampling of every
/// JPEG 2000 profile of the edition's table, which puts the component
/// sampled at every pixel first (ITU-T T.800 Tables A.48, A.51, A.52:
/// CodestreamProfileConstraints).
///
/// A partition pack or Preface batch of an IMF Track File that leaves the
/// File Descriptor's Essence Container out (ST 377-1 §7.1, Annex A.2)
/// lists either one label, which then names another container than the
/// one used (ST 2067-5 §5.2.2, EssenceContainerLabelMismatch, compared
/// with the File Descriptor), or more or fewer than one
/// (EssenceContainerLabelNotSingle). The cases list one.
///
/// An Asset Map Path in another case than its file (ST 429-9:2014 A.2,
/// PathCase) resolves to no file on a file system that keeps case, as the
/// package files of the playground do: the asset is missing too
/// (FileNotFound). On a file system that ignores case the file is found
/// and PathCase comes alone.
///
/// A SoundfieldGroupLabelSubDescriptor no AudioChannelLabelSubDescriptor
/// references (ST 377-4 §5.1.2, SoundfieldGroupUnreferenced) breaks
/// ST 2067-2 §5.3.6.3 too: an Audio Track File has exactly one soundfield
/// group label, which all its channel labels reference. Either the group
/// is a second one (SoundFieldGroupLabelCount), or it is the only one and
/// the channels name no group (SoundfieldGroupLinkIDMissing) or another
/// (SoundfieldGroupLinkIDMismatch). The case adds a second one.
///
/// An IAB Track File whose Essence Track is not described by a single IAB
/// Essence Descriptor (ST 2067-201 §5.9, DescriptorNotSingle) has another
/// descriptor at the top of its File Package, and the CPL's copy of that
/// descriptor (ST 2067-2 §6.8) is then not an IAB Essence Descriptor,
/// which the IABSequence Resource's SourceEncoding has to reference
/// (IABSequenceSourceEncodingInvalid). The case puts the IAB Essence
/// Descriptor in a Multiple Descriptor, which ST 2067-5 §5.3 allows only
/// for VBI and ANC data (MultipleDescriptorNotAllowed).
///
/// The bitstream of an IAB Track File is 24 bits (ST 2067-201 §5.6.1),
/// and the Quantization Bits of its descriptor, which shall be 24, are
/// the bit depth of its first frame (§5.9): a first frame of another bit
/// depth breaks both rules (BitstreamBitDepthNot24,
/// QuantizationBitsNotBitstream), whichever the case is for.
///
/// No IA frame codes 16 fps (ST 2098-2 Table 17), so an IAB Track File at
/// 16 fps (EditRateNotIntegerMultiple) has frames coded another frame
/// rate than its descriptor's Sample Rate (§5.9,
/// SampleRateNotBitstreamFrameRate).
///
/// A set that uses a local tag the Primer Pack does not list (ST 377-1
/// §9.2.1, LocalTagNotInPrimer) cannot be read item by item, so the
/// readers pass it over: the case leaves out a tag of the Identification
/// set, whose Generation UID the other sets then name in vain (ST 2067-5
/// §5.3.1, GenerationIdNotResolved).
///
/// A second Source Package that no Material Package references (ST 377-1
/// §9.5.4, SourcePackageDescriptorMissing, whose case copies the File
/// Package) is a lower-level package, and its essence track keeps the
/// element's Track Number, which Annex B.6 says should be zero there
/// (TrackNumberNotZero).
///
/// The base Material Package has no timecode track, so the case for ST
/// 377-1 Annex E.1 (MaterialPackageTrackNumberNotZero) relabels its one
/// essence track a timecode track: the Material Package then has no
/// essence track (ST 2067-5 §5.1.3, EssenceTrackNotSingle) and names no
/// top-level File Package (ST 2067-5 §5.3, ContentStoragePackages).
///
/// A system item timecode the File Package has no track for (ST 2067-5
/// §5.2.3, SystemItemTimecodeNotInFilePackage) needs a system item, which
/// the same clause recommends against (SystemItemPresent).
///
/// A set two Strong References name (ST 377-1 §4.1,
/// StrongReferenceTargetShared) stops the RegXML conversion, which would
/// otherwise write the set once per reference: imferno says it skipped the
/// descriptor checks (RegXmlConversionFailed) and the ID check
/// (TrackFileIdentityNotValidated) of that file.
pub const COMPANIONS: &[(&str, &[&str])] = &[
    (
        "ST377-1:2011:4.1/InFileWeakReferenceTargetMissing",
        &["ST2067-5:2020:5.1.1/PrimaryPackageNotFilePackage"],
    ),
    (
        "ST377-1:2011:4.1/InFileWeakReferenceTargetType",
        &["ST2067-5:2020:5.1.1/PrimaryPackageNotFilePackage"],
    ),
    (
        "ST377-1:2011:4.1/StrongReferenceTargetShared",
        &[
            "IMFERNO:Mxf/RegXmlConversionFailed",
            "IMFERNO:Mxf/TrackFileIdentityNotValidated",
        ],
    ),
    (
        "ST2067-5:2020:5.2.3/SystemItemTimecodeNotInFilePackage",
        &["ST2067-5:2020:5.2.3/SystemItemPresent"],
    ),
    (
        "ST2067-5:2013:5.2.3/SystemItemTimecodeNotInFilePackage",
        &["ST2067-5:2013:5.2.3/SystemItemPresent"],
    ),
    // ST 2067-201:2026 §5.10.3 recommends both MCA Content and MCA Use
    // Class, so a label with only one of them also misses the other.
    (
        "ST377-4:2021:6.3.15/MCAContentWithoutUseClass",
        &["ST2067-201:2026:5.10.3/SoundfieldLabelItemMissing"],
    ),
    (
        "ST377-4:2021:6.3.16/MCAUseClassWithoutContent",
        &["ST2067-201:2026:5.10.3/SoundfieldLabelItemMissing"],
    ),
    (
        "ST2067-201:2026:5.9/QuantizationBitsNotBitstream",
        &["ST2067-201:2026:5.6.2/BitstreamBitDepthNot24"],
    ),
    (
        "ST2067-201:2026:5.6.2/BitstreamBitDepthNot24",
        &["ST2067-201:2026:5.9/QuantizationBitsNotBitstream"],
    ),
    // A Track File coded 96 kHz in an IAB Virtual Track at 48 kHz: its
    // descriptor says so (else §5.9 fires), and the CPL's copy of it.
    (
        "ST2067-201:2026:6.2.2/EssenceNotHomogeneous",
        &["ST2067-201:2026:6.2.2/BitstreamNotHomogeneous"],
    ),
    (
        "ST2067-201:2026:6.2.2/BitstreamNotHomogeneous",
        &["ST2067-201:2026:6.2.2/EssenceNotHomogeneous"],
    ),
    (
        "ST2067-201:2026:6.2.1/EditRateNotIntegerMultiple",
        &["ST2067-201:2026:5.9/SampleRateNotBitstreamFrameRate"],
    ),
    (
        "ST2067-21:2020:5.5.2/J2KProfileNotAllowed",
        &["ST2067-21:2020:5.5.2/CodestreamProfileNotListed"],
    ),
    (
        "ST2067-21:2020:5.5.2/J2K4KResolution",
        &["ST2067-21:2020:5.5.2/CodestreamProfileNotListed"],
    ),
    (
        "ST2067-21:2020:5.5.2/J2KHtNotAllowed",
        &["ST2067-21:2020:5.5.2/CodestreamProfileNotListed"],
    ),
    (
        "ST2067-21:2020:5.5.2/J2K2KResolution",
        &[
            "ST2067-21:2020:5.5.2/CodestreamProfileNotListed",
            "ST2067-21:2020:5.5.2/CodestreamProfileConstraints",
        ],
    ),
    (
        "ST2067-21:2020:5.5.2/J2KBcpResolution",
        &["ST2067-21:2020:5.5.2/CodestreamProfileNotListed"],
    ),
    (
        "ST2067-21:2026:6.5.2/J2K8KResolution",
        &["ST2067-21:2026:6.5.2/CodestreamProfileNotListed"],
    ),
    (
        "ST2067-2:2020:5.3.6.6/SoundfieldChannelCount",
        &["ST2067-2:2020:5.3.6.6/SoundfieldGroupChannelNotMember"],
    ),
    (
        "ST429-9:2014:6.4/ChunkCountNotOne",
        &["IMFERNO:Package/ChunksNotJoined"],
    ),
    // A document that is not well-formed XML: its timing is not
    // evaluated either.
    (
        "ST2067-2:2013:5.4.2/TimedTextDocumentNotWellFormed",
        &["IMFERNO:Mxf/TimedTextTimingNotChecked"],
    ),
    (
        "IMSC1:1.0:4/DocumentNotWellFormed",
        &["IMFERNO:Mxf/TimedTextTimingNotChecked"],
    ),
    (
        "IMSC1:1.1:7.1/DocumentNotWellFormed",
        &["IMFERNO:Mxf/TimedTextTimingNotChecked"],
    ),
    (
        "ST377-1:2011:6.1.1/NotMxf",
        &["IMFERNO:Mxf/TrackFileIdentityNotValidated"],
    ),
    (
        "ST377-1:2011:7.1/EssenceWithoutBodySid",
        &["IMFERNO:Mxf/CodestreamNotChecked"],
    ),
    (
        "ST377-1:2011:9.2.1/LocalTagNotInPrimer",
        &["ST2067-5:2020:5.3.1/GenerationIdNotResolved"],
    ),
    (
        "ST377-1:2011:9.5.4/SourcePackageDescriptorMissing",
        &["ST377-1:2011:B.6/TrackNumberNotZero"],
    ),
    (
        "ST377-1:2011:E.1/MaterialPackageTrackNumberNotZero",
        &[
            "ST2067-5:2020:5.1.3/EssenceTrackNotSingle",
            "ST2067-5:2020:5.3/ContentStoragePackages",
        ],
    ),
    (
        "ST2067-5:2020:5.1.7/PictureNotFrameWrapped",
        &[
            "ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch",
            "ST2067-21:2020:6.1.1/WrappingNotP1",
        ],
    ),
    (
        "ST2067-21:2020:6.5.1/Jpeg2000SubDescriptorMissing",
        &["ST2067-21:2020:6.5.1/Jpeg2000SubDescriptor"],
    ),
    (
        "ST2067-21:2020:6.5.1/Jpeg2000SubDescriptor",
        &[
            "ST2067-21:2020:6.5.1/Jpeg2000SubDescriptorMissing",
            "ST377-1:2011:9.5.1/SetNotReachedFromPreface",
        ],
    ),
    (
        "ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptorMissing",
        &["ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptor"],
    ),
    (
        "ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptor",
        &[
            "ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptorMissing",
            "ST377-1:2011:9.5.1/SetNotReachedFromPreface",
        ],
    ),
    (
        "ST2067-20:2016:5.1.3.3/InterlacedLinesOdd",
        &[
            "ST2067-20:2016:6.1.2.1.2/StoredSize",
            "ST2067-20:2016:6.1.2/CodestreamSubDescriptorMismatch",
        ],
    ),
    (
        "ST2067-21:2020:5.2.2.4/InterlacedLinesOdd",
        &[
            "ST2067-21:2020:6.2.1.1/StoredSize",
            "ST2067-21:2020:6.1.1/CodestreamSubDescriptorMismatch",
        ],
    ),
    (
        "ST2067-21:2020:5.5.3/ComponentOrder",
        &["ST2067-21:2020:5.5.2/CodestreamProfileConstraints"],
    ),
    (
        "ST377-1:2011:7.1/PartitionEssenceContainersIncomplete",
        &["ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch"],
    ),
    (
        "ST377-1:2011:7.1/OpenPartitionEssenceContainersIncomplete",
        &["ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch"],
    ),
    (
        "ST377-1:2011:A.2/PrefaceEssenceContainersIncomplete",
        &["ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch"],
    ),
    (
        "ST429-9:2014:A.2/PathCase",
        &["ST2067-2:2020:7.2/FileNotFound"],
    ),
    (
        "ST377-4:2012:5.1.2/SoundfieldGroupUnreferenced",
        &["ST2067-2:2020:5.3.6.3/SoundFieldGroupLabelCount"],
    ),
    (
        "ST2067-201:2019:5.9/DescriptorNotSingle",
        &[
            "ST2067-201:2019:6.2/IABSequenceSourceEncodingInvalid",
            "ST2067-5:2013:5.3/MultipleDescriptorNotAllowed",
        ],
    ),
];

impl RuleMutation {
    /// The codes that come with this mutation: its own
    /// ([`RuleMutation::with`]), else those of its rule (see
    /// [`COMPANIONS`]).
    pub fn companions(&self) -> &'static [&'static str] {
        if !self.with.is_empty() {
            return self.with;
        }
        COMPANIONS
            .iter()
            .find(|(c, _)| *c == self.code)
            .map_or(&[], |(_, w)| *w)
    }

    /// This entry, with `codes` coming with its mutation by necessity
    /// (in place of the [`COMPANIONS`] of its rule).
    pub const fn with(self, codes: &'static [&'static str]) -> RuleMutation {
        RuleMutation {
            with: codes,
            ..self
        }
    }

    /// The case name of this entry, `mutations/<spec>-<edition>/<name>`.
    pub fn case_name(&self) -> String {
        format!("mutations/{}/{}", self.spec_edition(), self.name())
    }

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
    /// of the recipe under `corpus/recipes/mutations/`. A dot in the
    /// edition becomes a hyphen (`imsc1-1-1` for IMSC 1.1), as case names
    /// hold no dots.
    pub fn spec_edition(&self) -> String {
        let mut parts = self.code.split(':');
        let spec = parts.next().expect("spec");
        let edition = parts.next().expect("edition");
        format!("{spec}-{}", edition.replace('.', "-")).to_ascii_lowercase()
    }

    /// The name of its recipe file in `mutations/<spec>-<edition>/`: the
    /// name the entry gives, else the rule name in kebab-case
    /// ([`Self::slug`]). It depends on this entry alone, never on the
    /// others, so a new entry renames no case: an entry whose rule already
    /// has a case in that folder gives a name of its own, e.g.
    /// `asset-id-not-type5-scm`.
    pub fn name(&self) -> String {
        self.name.map_or_else(|| self.slug(), str::to_string)
    }

    /// This entry, its case named `name` ([`Self::name`]).
    pub const fn named(self, name: &'static str) -> RuleMutation {
        RuleMutation {
            name: Some(name),
            ..self
        }
    }

    /// The base preset with this mutation, named [`Self::name`].
    pub fn recipe(&self) -> Result<Recipe, RecipeError> {
        let mut r = Recipe::preset(self.base.0, self.base.1)?;
        r.name = self.name();
        r.case = Some(self.case_name());
        r.description = crate::readme::mutation_description(self);
        r.expect = Some(format!("{} {}", self.code, self.severity));
        // After the base preset's own changes (a preset such as
        // `app2e2020-gosg` is built with some).
        r.mutations
            .extend(self.mutations.iter().map(|(t, v)| MutationSpec {
                target: t.to_string(),
                value: v.to_string(),
            }));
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
        base: BASE,
        name: None,
        with: &[],
    }
}

/// [`m`] on another base preset.
const fn on(
    base: (&'static str, u64),
    code: &'static str,
    severity: &'static str,
    mutations: &'static [(&'static str, &'static str)],
) -> RuleMutation {
    RuleMutation {
        code,
        severity,
        mutations,
        base,
        name: None,
        with: &[],
    }
}

/// The Timed Text Descriptor names the IMSC 1.0 Image Profile (UTF-16).
const IMSC1_0_IMAGE: (&str, &str) = (
    "trackfile/timed-text/item/descriptor/NamespaceURI",
    "hex:0068007400740070003a002f002f007700770077002e00770033002e006f00720067002f006e0073002f00740074006d006c002f00700072006f00660069006c0065002f0069006d007300630031002f0069006d006100670065",
);
/// The Timed Text Descriptor names the IMSC 1.1 Image Profile (UTF-16).
const IMSC1_1_IMAGE: (&str, &str) = (
    "trackfile/timed-text/item/descriptor/NamespaceURI",
    "hex:0068007400740070003a002f002f007700770077002e00770033002e006f00720067002f006e0073002f00740074006d006c002f00700072006f00660069006c0065002f0069006d007300630031002e0031002f0069006d006100670065",
);
/// The document's own ttp:profile names the IMSC 1.0 Image Profile too
/// (IMSC 1.0 §6.9), as it does the Text Profile in the default document;
/// under IMSC 1.1 the 1.0 designator names the same profile (Annex I.6).
const IMAGE_DOC: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:profile/imsc1/text\"=>profile/imsc1/image\"",
);
/// The body of an Image Profile document: `div` in place of the default
/// one (whose paragraph is commented out, as the profile has no text).
macro_rules! image_body {
    ($div:expr) => {
        (
            "trackfile/timed-text/essence",
            concat!("replace:<body>=><body>", $div, "<!--"),
        )
    };
}
const IMAGE_BODY_END: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:</div></body>=></div>--></body>",
);
/// A root container of 1920 by 1080 pixels (tts:extent on tt), which a
/// document that uses px needs (IMSC 1.0 §6.11, IMSC 1.1 §7.12.6).
const ROOT_EXTENT: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" tts:extent=\"1920px 1080px\"",
);
/// Two regions with a black background that overlap (IMSC 1.0 §6.8.2,
/// IMSC 1.1 §7.12.1.2).
const TWO_REGIONS: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:</head>=><layout><region xml:id=\"r1\" tts:origin=\"0% 0%\" tts:extent=\"60% 50%\" tts:backgroundColor=\"black\"/><region xml:id=\"r2\" tts:origin=\"40% 0%\" tts:extent=\"60% 50%\" tts:backgroundColor=\"black\"/></layout></head>",
);
/// Five regions with a black background side by side (IMSC 1.0 §6.8.3,
/// IMSC 1.1 §7.12.1.3).
const FIVE_REGIONS: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:</head>=><layout><region xml:id=\"r1\" tts:origin=\"0% 0%\" tts:extent=\"20% 10%\" tts:backgroundColor=\"black\"/><region xml:id=\"r2\" tts:origin=\"20% 0%\" tts:extent=\"20% 10%\" tts:backgroundColor=\"black\"/><region xml:id=\"r3\" tts:origin=\"40% 0%\" tts:extent=\"20% 10%\" tts:backgroundColor=\"black\"/><region xml:id=\"r4\" tts:origin=\"60% 0%\" tts:extent=\"20% 10%\" tts:backgroundColor=\"black\"/><region xml:id=\"r5\" tts:origin=\"80% 0%\" tts:extent=\"20% 10%\" tts:backgroundColor=\"black\"/></layout></head>",
);
/// The paragraph of the default document at three times its font size
/// (IMSC 1.0 §6.10, IMSC 1.1 §7.10).
const HRM_LARGE_TEXT: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:tts:lineHeight=\"125%\">=>tts:lineHeight=\"125%\" tts:fontSize=\"300%\">",
);
/// A second paragraph from 2s with 12 spans that specify a background
/// colour (IMSC 1.0 §6.10, IMSC 1.1 §7.10).
const HRM_LATER: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:</p></div>=></p><p begin=\"2s\" end=\"3s\" tts:lineHeight=\"125%\"><span tts:backgroundColor=\"black\">a</span><span tts:backgroundColor=\"black\">b</span><span tts:backgroundColor=\"black\">c</span><span tts:backgroundColor=\"black\">d</span><span tts:backgroundColor=\"black\">e</span><span tts:backgroundColor=\"black\">f</span><span tts:backgroundColor=\"black\">g</span><span tts:backgroundColor=\"black\">h</span><span tts:backgroundColor=\"black\">i</span><span tts:backgroundColor=\"black\">j</span><span tts:backgroundColor=\"black\">k</span><span tts:backgroundColor=\"black\">l</span></p></div>",
);
/// An attribute whose prefix no declaration binds (TTML1 and TTML2 §3.1,
/// Namespaces in XML).
const TTML_UNDECLARED_PREFIX: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:<body><div>=><body><div foo:role=\"x\">",
);
/// A style attribute on head, which TTML1 does not define there.
const TTML_HEAD_STYLE: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:<head><metadata>=><head tts:color=\"white\"><metadata>",
);
/// layout before styling in head.
const TTML_HEAD_ORDER: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:</metadata></head>=></metadata><layout/><styling/></head>",
);
/// A ttm:agent without its type.
const TTML_AGENT_NO_TYPE: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:</ttm:copyright>=></ttm:copyright><ttm:agent xml:id=\"a1\"/>",
);
/// An xml:space that is neither default nor preserve.
const TTML_SPACE_VALUE: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:<body><div>=><body><div xml:space=\"keep\">",
);
/// Two elements with the same xml:id.
const TTML_DUPLICATE_ID: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:<body><div>=><body><div xml:id=\"d1\"><metadata xml:id=\"d1\"/>",
);
/// A style reference to no element.
const TTML_STYLE_NOWHERE: (&str, &str) = (
    "trackfile/timed-text/essence",
    "replace:<body><div>=><body><div style=\"nowhere\">",
);
/// An altText named metadata item (TTML2 §14.3.2) for a div's image.
macro_rules! alt_item {
    () => {
        "<metadata><ttm:item name=\"altText\">Imferno</ttm:item></metadata>"
    };
}

const CLIP_PARTITIONS: &[(&str, &str)] = &[
    ("trackfile/audio/index", "footer"),
    ("trackfile/audio/footer_header_metadata", "false"),
];

const ANC_WITHOUT_DESCRIPTOR: &[(&str, &str)] =
    &[("trackfile/anc/descriptor_class", "DataEssenceDescriptor")];
const VBI_WITHOUT_DESCRIPTOR: &[(&str, &str)] = &[
    (
        "trackfile/anc/essence_containers",
        "urn:smpte:ul:060e2b34.04010109.0d010301.020d0000",
    ),
    (
        "trackfile/anc/item/descriptor/ContainerFormat",
        "hex:060e2b34040101090d010301020d0000",
    ),
    (
        "trackfile/anc/item/Preface/EssenceContainers",
        "hex:0000000100000010060e2b34040101090d010301020d0000",
    ),
    ("trackfile/anc/descriptor_class", "DataEssenceDescriptor"),
    // ST 436-1: Frame-Wrapped VI Elements (key byte 15 01h), on track
    // number 17010101.
    (
        "trackfile/anc/essence_key",
        "060e2b34.01020101.0d010301.17010101",
    ),
    (
        "trackfile/anc/item/TimelineTrack#1/EssenceTrackNumber",
        "u32:385941761",
    ),
];

const MPEG_WITHOUT_MAX_GOP: &[(&str, &str)] =
    &[("trackfile/mpeg/item/descriptor/MaxGOP", "remove")];

const PRIVATE_SCHEME: &[(&str, &str)] = &[(
    "trackfile/picture/dm_track",
    "event urn:smpte:ul:060e2b34.02530101.0e7f0101.01020300",
)];

const E: &str = "Error";
const W: &str = "Warning";
const I: &str = "Info";

/// The table. Targets are spelled out in full so each line reads alone.
/// A rule has more than one entry where one case cannot show all it
/// checks (each entry is its own case).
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
    // The index table of the clip-wrapped audio only in the footer, which
    // carries no header metadata: no body partition with the index table.
    m("ST2067-5:2020:5.1.5/ClipWrappedPartitions", E, CLIP_PARTITIONS),
    m("ST2067-5:2020:5.1.8/AudioIndexNotCalculated", E, &[("trackfile/audio/index_table", "entries")]),
    m("ST2067-5:2020:5.2.3/SystemItemPresent", W, &[("trackfile/picture/system_item", "true")]),
    // The system item carries a timecode; the File Package has no
    // timecode track (and the system item is there at all).
    m("ST2067-5:2020:5.2.3/SystemItemTimecodeNotInFilePackage", W, &[("trackfile/picture/system_item", "timecode")]),
    m("ST2067-5:2020:5.3/MultipleDescriptorNotAllowed", E, &[("trackfile/picture/multiple_descriptor", "true")]),
    m("ST2067-5:2020:5.3/LocatorPresent", W, &[("trackfile/picture/locator", "network https://example.com/picture.mxf")]),
    m("ST2067-5:2020:5.3/ContentStoragePackages", E, &[("trackfile/picture/material_packages", "2")]),
    // 2 664 frames at 24/1 in partitions of 56 s, 54 s and 1 s: each but
    // the last within the 60 +- 6 s of ST 2067-2 §5.1.3, varying by 2 s.
    on(APP2E_2020_PICTURE_ONLY, "ST2067-5:2020:5.1.5/BodyPartitionsIrregular", E, &[
        ("trackfile/picture/frames", "2664"),
        ("trackfile/picture/essence_partitions", "1344,1296,24"),
    ]),
    // A second essence container after the first, of a BodySID of its own
    // with its own index table: a copy of the first two frames.
    m("ST2067-5:2020:5.1.4/InterleavedEssenceContainers", E, &[("trackfile/picture/second_container", "2")]),
    // An ANC data Track File that no CPL plays, described by a Data
    // Essence Descriptor instead of an ANC Data Descriptor.
    on(APP2E_2020_UNPLAYED_ANC, "ST2067-5:2020:5.3/AncDescriptorMissing", E, ANC_WITHOUT_DESCRIPTOR),
    // The same Track File labelled as VBI data, described by a Data
    // Essence Descriptor instead of a VBI Data Descriptor.
    on(APP2E_2020_UNPLAYED_ANC, "ST2067-5:2020:5.3/VbiDescriptorMissing", E, VBI_WITHOUT_DESCRIPTOR),
    // An MPEG-2 video Track File that no CPL plays, its MPEG Video
    // Descriptor without the MaxGOP item.
    on(APP2E_2020_UNPLAYED_MPEG, "ST2067-5:2020:5.3/MpegDescriptorItemMissing", E, MPEG_WITHOUT_MAX_GOP),
    // A DMS-1 Production Framework on a Static Track of the file package.
    m("ST2067-5:2020:5.3/StaticTrackMetadata", W, &[("trackfile/picture/dm_track", "static ProductionFramework")]),
    // A framework set of a private scheme (a key under the private-use
    // node, byte 9 0Eh, that no register lists) on an Event Track, with
    // the Preface DescriptiveSchemes left empty.
    m("ST2067-5:2020:5.4.1/DescriptiveSchemeNotListed", E, PRIVATE_SCHEME),
    // IAB frames of different sizes, indexed as if each were 2000 bytes.
    on(APP2E_2020_IAB, "ST2067-5:2020:5.1.8/AudioIndexNotVariable", E, &[("trackfile/iab/index_table", "cbr:2000")]),
    // ── ST 2067-5:2013, under an App #2 2013 package ──
    on(APP2_2013, "ST2067-5:2013:5.1.1/PrimaryPackageNotFilePackage", E, &[("trackfile/picture/item/Preface/PrimaryPackage", "remove")]),
    on(APP2_2013, "ST2067-5:2013:5.3/TrackEditRate", E, &[("trackfile/picture/item/TimelineTrack#0/EditRate", "rational:25/1")]),
    on(APP2_2013, "ST2067-5:2013:5.1.5/ClipWrappedPartitions", E, CLIP_PARTITIONS),
    on(APP2_2013, "ST2067-5:2013:5.1.8/AudioIndexNotCalculated", E, &[("trackfile/audio/index_table", "entries")]),
    on(APP2_2013, "ST2067-5:2013:5.2.3/SystemItemPresent", W, &[("trackfile/picture/system_item", "true")]),
    on(APP2_2013, "ST2067-5:2013:5.2.3/SystemItemTimecodeNotInFilePackage", W, &[("trackfile/picture/system_item", "timecode")]),
    on(APP2_2013, "ST2067-5:2013:5.3/MultipleDescriptorNotAllowed", E, &[("trackfile/picture/multiple_descriptor", "true")]),
    on(APP2_2013, "ST2067-5:2013:5.3/LocatorPresent", W, &[("trackfile/picture/locator", "text Vault 7, shelf 3")]),
    on(APP2_2013, "ST2067-5:2013:5.3/ContentStoragePackages", E, &[("trackfile/picture/material_packages", "2")]),
    on(APP2_2013, "ST2067-5:2013:5.3/StaticTrackMetadata", W, &[("trackfile/picture/dm_track", "static ProductionFramework")]),
    on(APP2_2013, "ST2067-5:2013:5.4.1/DescriptiveSchemeNotListed", E, PRIVATE_SCHEME),
    on(APP2_2013, "ST2067-5:2013:5.1.4/InterleavedEssenceContainers", E, &[("trackfile/picture/second_container", "2")]),
    on(APP2_2013_UNPLAYED_ANC, "ST2067-5:2013:5.3/AncDescriptorMissing", E, ANC_WITHOUT_DESCRIPTOR),
    on(APP2_2013_UNPLAYED_ANC, "ST2067-5:2013:5.3/VbiDescriptorMissing", E, VBI_WITHOUT_DESCRIPTOR),
    on(APP2_2013_UNPLAYED_MPEG, "ST2067-5:2013:5.3/MpegDescriptorItemMissing", E, MPEG_WITHOUT_MAX_GOP),
    // App #2E 2016 references ST 2067-5:2013.
    on(APP2E_2016_IAB, "ST2067-5:2013:5.1.8/AudioIndexNotVariable", E, &[("trackfile/iab/index_table", "cbr:2000")]),
    // ── ST 377-1:2011 (MXF) ──
    // A Lower-Level Source Package, a copy of the file package that no
    // Material Package references, without a Descriptor item.
    m("ST377-1:2011:9.5.4/SourcePackageDescriptorMissing", E, &[("trackfile/picture/source_packages", "2")]),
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
    // The entry of the essence partition (BodySID 1) gives BodySID 7.
    m(
        "ST377-1:2011:12.2/RandomIndexPackBodySid",
        E,
        &[("trackfile/picture/klv/rip/1/body_sid", "u32:7")],
    ),
    // The index partition carries a header partition pack key.
    m(
        "ST377-1:2011:6.2.5/HeaderPartitionNotSingle",
        E,
        &[("trackfile/picture/klv/partition/2/key", "urn:smpte:ul:060e2b34.02050101.0d010201.01020400")],
    ),
    // The index partition carries a footer partition pack key, before the
    // footer.
    m(
        "ST377-1:2011:6.2.7/FooterPartitionNotLast",
        E,
        &[("trackfile/picture/klv/partition/2/key", "urn:smpte:ul:060e2b34.02050101.0d010201.01040400")],
    ),
    // The reserved last byte of the essence partition pack key is 01h.
    m(
        "ST377-1:2011:7.1/PartitionPackKeyInvalid",
        E,
        &[("trackfile/picture/klv/partition/1/key", "urn:smpte:ul:060e2b34.02050101.0d010201.01030401")],
    ),
    // The essence partition pack key gives Partition Status 05h, which
    // neither Table 7 nor ST 410 defines.
    m(
        "ST377-1:2011:7.3.1/PartitionStatusUnknown",
        W,
        &[("trackfile/picture/klv/partition/1/key", "urn:smpte:ul:060e2b34.02050101.0d010201.01030500")],
    ),
    m(
        "ST377-1:2011:12.2/RandomIndexPackOrder",
        E,
        &[("trackfile/picture/klv/rip/1/swap", "entry:2")],
    ),
    // The index partition pack gives version 1.2, the others 1.3.
    m(
        "ST377-1:2011:7.1/PartitionVersionMismatch",
        E,
        &[("trackfile/picture/klv/partition/2/minor_version", "u64:2")],
    ),
    m(
        "ST377-1:2011:7.1/PartitionMajorVersion",
        E,
        &[
            ("trackfile/picture/klv/partition/0/major_version", "u64:2"),
            ("trackfile/picture/klv/partition/1/major_version", "u64:2"),
            ("trackfile/picture/klv/partition/2/major_version", "u64:2"),
            ("trackfile/picture/klv/partition/last/major_version", "u64:2"),
        ],
    ),
    m(
        "ST377-1:2011:7.1/PartitionMinorVersion",
        W,
        &[
            ("trackfile/picture/klv/partition/0/minor_version", "u64:2"),
            ("trackfile/picture/klv/partition/1/minor_version", "u64:2"),
            ("trackfile/picture/klv/partition/2/minor_version", "u64:2"),
            ("trackfile/picture/klv/partition/last/minor_version", "u64:2"),
        ],
    ),
    // The footer names OP1a with qualifier 09h, the header 01h.
    m(
        "ST377-1:2011:7.1/PartitionOperationalPatternMismatch",
        E,
        &[("trackfile/picture/klv/partition/last/op_qualifier", "u64:9")],
    ),
    m(
        "ST377-1:2011:7.1/FooterPartitionOffset",
        E,
        &[("trackfile/picture/klv/partition/last/footer", "u64:1")],
    ),
    // A Closed body partition pack gives FooterPartition 0, which
    // Amendment 2:2012 allows in §7.3.2 and §6.2.7 does not.
    on(
        APP2_2013,
        "ST377-1:2011-Am1-Am2:6.2.7/ClosedPartitionFooterPartitionZero",
        W,
        &[("trackfile/picture/klv/partition/1/footer", "u64:0")],
    ),
    m(
        "ST377-1:2011:7.4.2/FooterPartitionBodyNotZero",
        E,
        &[("trackfile/picture/klv/partition/last/body_sid", "u64:1")],
    ),
    // The index partition, which holds no essence, gives BodySID 1.
    m(
        "ST377-1:2011:7.1/BodySidWithoutEssence",
        E,
        &[("trackfile/picture/klv/partition/2/body_sid", "u64:1")],
    ),
    m(
        "ST377-1:2011:7.1/EssenceWithoutBodySid",
        E,
        &[("trackfile/picture/klv/partition/1/body_sid", "u64:0")],
    ),
    m(
        "ST377-1:2011:7.1/PartitionIndexSidMismatch",
        E,
        &[("trackfile/picture/klv/partition/2/index_sid", "u64:5")],
    ),
    m(
        "ST377-1:2011:11.2.1/IndexSegmentStreamIdMissing",
        E,
        &[("trackfile/picture/klv/index/0/3f07", "remove")],
    ),
    // The Essence Container Data gives BodySID 3; the partitions use 1.
    m(
        "ST377-1:2011:9.4.3/EssenceContainerDataSidMismatch",
        E,
        &[("trackfile/picture/item/EssenceData/EssenceStreamID", "hex:00000003")],
    ),
    // The Essence Container Data links IndexSID 9 with BodySID 1; the
    // index table segments give IndexSID 2 for BodySID 1.
    m(
        "ST377-1:2011:6.2.1/EssenceContainerDataIndexSidMismatch",
        E,
        &[("trackfile/picture/item/EssenceData/IndexStreamID", "hex:00000009")],
    ),
    m(
        "ST377-1:2011:7.1/BodyOffsetDiscontinuous",
        E,
        &[("trackfile/picture/klv/partition/1/body_offset", "u64:7")],
    ),
    // 2 904 frames at 24/1 in partitions of 60 s, 60 s and 1 s, the Stream
    // Offsets of the index from edit unit 1 on 5 bytes later than the
    // essence: the second and third essence partitions start inside an
    // edit unit the index gives.
    on(APP2E_2020_PICTURE_ONLY, "ST377-1:2011:6.2.6/BodyPartitionNotOnEditUnit", E, &[
        ("trackfile/picture/frames", "2904"),
        ("trackfile/picture/essence_partitions", "1440,1440,24"),
        ("trackfile/picture/index_offsets#1", "shift:5"),
    ]),
    // ContainerDuration 255 for the 3 frames the index tables index.
    m(
        "ST377-1:2011:9.5.5/ContainerDurationMismatch",
        E,
        &[("trackfile/picture/item/descriptor/EssenceLength", "hex:00000000000000ff")],
    ),
    // The File Descriptor's Locators item names a set the file does not
    // have.
    m(
        "ST377-1:2011:4.1/StrongReferenceTargetMissing",
        E,
        &[(
            "trackfile/picture/item/descriptor/Locators",
            "hex:0000000100000010a1a2a3a4a5a6a7a8a9aaabacadaeafb0",
        )],
    ),
    // The Content Storage lists its one Essence Container Data set twice.
    m(
        "ST377-1:2011:4.1/StrongReferenceTargetShared",
        E,
        &[(
            "trackfile/picture/item/ContentStorage/EssenceDataObjects",
            "refs:EssenceData#0,EssenceData#0",
        )],
    ),
    // The Preface's Primary Package names a set the file does not have.
    m(
        "ST377-1:2011:4.1/InFileWeakReferenceTargetMissing",
        E,
        &[(
            "trackfile/picture/item/Preface/PrimaryPackage",
            "hex:a1a2a3a4a5a6a7a8a9aaabacadaeafb0",
        )],
    ),
    // The Preface's Primary Package names the Content Storage.
    m(
        "ST377-1:2011:4.1/InFileWeakReferenceTargetType",
        E,
        &[(
            "trackfile/picture/item/Preface/PrimaryPackage",
            "item-of:ContentStorage/InstanceID",
        )],
    ),
    // The Preface's Version (Version Type, 2 bytes) is written as 1 byte.
    m(
        "ST377-1:2011:4.4/ItemLengthMismatch",
        E,
        &[("trackfile/picture/item/Preface/FormatVersion", "hex:01")],
    ),
    // The Preface's DM Schemes batch says it holds one UL and holds none.
    m(
        "ST377-1:2011:4.3/ArrayLengthMismatch",
        E,
        &[(
            "trackfile/picture/item/Preface/DescriptiveSchemes",
            "hex:0000000100000010",
        )],
    ),
    // A copy of the Identification set, which the Preface does not list.
    m(
        "ST377-1:2011:9.5.1/SetNotReachedFromPreface",
        E,
        &[("trackfile/picture/copy_set", "Identification#0")],
    ),
    m(
        "ST377-1:2011:6.1.1/MissingHeaderMetadata",
        E,
        &[("trackfile/picture/klv/partition/0/header_byte_count", "u64:0")],
    ),
    m(
        "ST377-1:2011:11.2.3/IndexEditRateNotTrackEditRate",
        E,
        &[("trackfile/picture/index_edit_rate", "25/1")],
    ),
    // The picture file holds text: nothing in it can be read, so imferno
    // also says what it skipped (see COMPANIONS).
    m(
        "ST377-1:2011:6.1.1/NotMxf",
        E,
        &[("trackfile/picture/content", "text:This is not an MXF file.")],
    ),
    // The header partition pack carries the key of a Closed Complete body
    // partition pack: the file starts with a body partition.
    m(
        "ST377-1:2011:6.2.5/NonHeaderFirstPartition",
        E,
        &[(
            "trackfile/picture/klv/partition/0/key",
            "urn:smpte:ul:060e2b34.02050101.0d010201.01030400",
        )],
    ),
    // The KLV Fill after the header metadata declares one byte more than
    // it has: it runs into the body partition pack. HeaderByteCount
    // still counts the bytes written, one short of what the fill declares
    // (see the interpretation of the rule).
    m(
        "ST377-1:2011:6.3.1/KlvLengthOverrun",
        E,
        &[("trackfile/picture/klv/length/fill", "more:1")],
    ),
    // The entry of the body partition that holds the essence is left out.
    m(
        "ST377-1:2011:12.2/RandomIndexPackIncomplete",
        E,
        &[("trackfile/picture/klv/rip/1", "remove")],
    ),
    // The batches of the picture Track File list the frame-wrapped MPEG-2
    // video container of ST 381 (060e2b34.04010102.0d010301.02046001),
    // the File Descriptor the "P1" JPEG 2000 container. Not another
    // JPEG 2000 wrapping: ST 2067-21:2014 (§4.1, through ST 2067-20:2013
    // §6.1.2) and the later editions (§6.1.1) ask ST 422 wrapping mode P1
    // of progressive essence, and ST 422 prohibits "FU" (2013 and 2014
    // §5.3); imferno reads the mode from the File Descriptor's label
    // (WrappingNotP1, 2020 and later), not from the batches. A label of
    // another mapping over these elements breaks ST 2067-5 §5.2.2 only
    // (see COMPANIONS).
    m(
        "ST377-1:2011:7.1/PartitionEssenceContainersIncomplete",
        E,
        &[(
            "trackfile/picture/essence_containers",
            "urn:smpte:ul:060e2b34.04010102.0d010301.02046001",
        )],
    ),
    // An Open header partition (a Closed, Complete footer carries the
    // header metadata) whose batch alone lists the MPEG-2 video container.
    m(
        "ST377-1:2011:7.1/OpenPartitionEssenceContainersIncomplete",
        W,
        &[
            ("trackfile/picture/header_status", "open-incomplete"),
            (
                "trackfile/picture/header_essence_containers",
                "urn:smpte:ul:060e2b34.04010102.0d010301.02046001",
            ),
        ],
    ),
    // An Event Track of descriptive metadata in the file package, written
    // without a Sequence and so without the sets a Sequence would hold.
    m(
        "ST377-1:2011:B.6/TrackSequenceMissing",
        E,
        &[("trackfile/picture/dm_track", "event none")],
    ),
    // The Material Package track (TimelineTrack#0) loses its Track ID.
    m(
        "ST377-1:2011:B.7/TrackIdMissing",
        E,
        &[("trackfile/picture/item/TimelineTrack#0/TrackID", "remove")],
    ),
    m(
        "ST377-1:2011:B.7/TrackIdZero",
        E,
        &[("trackfile/picture/item/TimelineTrack#0/TrackID", "u32:0")],
    ),
    // The Cryptographic Framework's Static Track of the File Package takes
    // the Track ID of the picture track.
    on(
        APP2E_2020_ENCRYPTED,
        "ST377-1:2011:B.7/PackageTrackIdNotUnique",
        E,
        &[("trackfile/picture/item/StaticTrack/TrackID", "u32:2")],
    ),
    // The Material Package Source Clip names track 9 of the File Package,
    // which has tracks 2 (picture) and, when encrypted, 3.
    m(
        "ST377-1:2011:9.5.7/SourceClipTrackUnresolved",
        E,
        &[("trackfile/picture/item/SourceClip#0/SourceTrackID", "u32:9")],
    ),
    // The Material Package Source Clip names the Cryptographic Framework's
    // Static Track.
    on(
        APP2E_2020_ENCRYPTED,
        "ST377-1:2011:9.5.3/MaterialPackageClipNotEssence",
        E,
        &[("trackfile/picture/item/SourceClip#0/SourceTrackID", "item-of:StaticTrack#0/TrackID")],
    ),
    // The File Package Source Clip ends the chain with a zero
    // SourcePackageID and SourceTrackID 1.
    m(
        "ST377-1:2011:9.5.7/SourceClipChainEnd",
        E,
        &[("trackfile/picture/item/SourceClip#1/SourceTrackID", "u32:1")],
    ),
    m(
        "ST377-1:2011:9.5.3/MaterialPackageOriginNotZero",
        E,
        &[("trackfile/picture/item/TimelineTrack#0/Origin", "i64:1")],
    ),
    // The Material Package references the File Descriptor too.
    m(
        "ST377-1:2011:9.5.3/MaterialPackageDescriptor",
        E,
        &[("trackfile/picture/item/MaterialPackage/EssenceDescription", "item-of:SourcePackage#0/EssenceDescription")],
    ),
    // The Material Package picture track carries the element number
    // 15010801h.
    m(
        "ST377-1:2011:B.6/TrackNumberNotZero",
        W,
        &[("trackfile/picture/item/TimelineTrack#0/EssenceTrackNumber", "u32:352389121")],
    ),
    // The Material Package track is relabelled a timecode track (its
    // Sequence's Data Definition) and given Track Number 2.
    m(
        "ST377-1:2011:E.1/MaterialPackageTrackNumberNotZero",
        W,
        &[
            ("trackfile/picture/item/Sequence#0/ComponentDataDefinition", "hex:060e2b34040101010103020101000000"),
            ("trackfile/picture/item/TimelineTrack#0/EssenceTrackNumber", "u32:2"),
        ],
    ),
    // The File Package picture track gives 15010901h; the elements are
    // 15010801h.
    m(
        "ST377-1:2011:9.5.7/EssenceTrackNumberMismatch",
        E,
        &[("trackfile/picture/item/TimelineTrack#1/EssenceTrackNumber", "u32:352389377")],
    ),
    // The Primer Pack leaves out local tag 3C.01h (the Identification's
    // CompanyName), which the Identification set still uses.
    m(
        "ST377-1:2011:9.2.1/LocalTagNotInPrimer",
        E,
        &[("trackfile/picture/klv/primer/3c01", "remove")],
    ),
    m(
        "ST377-1:2011:9.2/LocalTagListedTwice",
        E,
        &[("trackfile/picture/klv/primer/3c01", "duplicate")],
    ),
    // Dynamic tag FFF0h is a second tag for the item of FFFFh.
    m(
        "ST377-1:2011:9.2/DynamicLocalTagNotSingle",
        E,
        &[("trackfile/picture/klv/primer/ffff", "alias:fff0")],
    ),
    // The item of dynamic tag FFFFh is given tag 0000h, in the Primer Pack
    // and in the sets.
    m(
        "ST377-1:2011:9.2.2/LocalTagZero",
        E,
        &[("trackfile/picture/klv/primer/ffff", "tag:0")],
    ),
    // The item of dynamic tag FFFFh is given static tag 7F00h, which Table
    // H.1 does not list.
    m(
        "ST377-1:2011:H/StaticLocalTagUnknown",
        E,
        &[("trackfile/picture/klv/primer/ffff", "tag:7f00")],
    ),
    // Static tag 3C.01h is mapped to a made-up item, not CompanyName.
    m(
        "ST377-1:2011:H/StaticLocalTagMismatch",
        E,
        &[("trackfile/picture/klv/primer/3c01", "ul:urn:smpte:ul:060e2b34.0101010e.0f000000.00000001")],
    ),
    // The header partition's HeaderByteCount stops at the last header
    // metadata set and leaves out the KLV Fill item right after it.
    m(
        "ST377-1:2011:7.1/HeaderByteCountMismatch",
        E,
        &[("trackfile/picture/klv/partition/0/header_byte_count", "u64:4154")],
    ),
    // The index partition's IndexByteCount is one byte more than its index
    // table segment, so it ends inside the footer partition pack.
    m(
        "ST377-1:2011:7.1/IndexByteCountMismatch",
        E,
        &[("trackfile/picture/klv/partition/2/index_byte_count", "u64:174")],
    ),
    // The header metadata's KLV Fill item declares 100 bytes fewer than it
    // holds: those 100 zero bytes are no KLV item.
    m(
        "ST377-1:2011:6.3.1/KlvNotContiguous",
        E,
        &[("trackfile/picture/klv/length/fill", "u64:8072")],
    ),
    // The KLV Fill item's length field is 10 bytes long (8Ah ...).
    m(
        "ST377-1:2011:6.3.4/KlvLengthForm",
        E,
        &[("trackfile/picture/klv/ber/fill", "bytes:10")],
    ),
    m(
        "ST377-1:2011:6.3.3/KlvFillAdjacent",
        W,
        &[("trackfile/picture/klv/duplicate", "fill")],
    ),
    m(
        "ST377-1:2011:11.2.3/IndexSegmentItemMissing",
        E,
        &[("trackfile/picture/klv/index/0/3c0a", "remove")],
    ),
    // Index Duration 0 for three index entries, without an Edit Unit Byte
    // Count.
    m(
        "ST377-1:2011:11.2.3/IndexDurationMismatch",
        E,
        &[("trackfile/picture/klv/index/0/3f0d", "hex:0000000000000000")],
    ),
    // Index Duration 5 999 for the 6 000 audio samples of 6 bytes.
    m(
        "ST377-1:2011:11.1.9/CbrIndexDurationMismatch",
        E,
        &[("trackfile/audio/klv/index/0/3f0d", "hex:000000000000176f")],
    ),
    // The first index entry of the JPEG 2000 picture gives Flags A0h:
    // random access and forward prediction.
    m(
        "ST377-1:2011:11.2.3/IndexPredictionFlags",
        E,
        &[("trackfile/picture/klv/index/0/3f0a", "patch:10:a0")],
    ),
    // The index partition holds its index table segment twice.
    m(
        "ST377-1:2011:11.2.1/IndexSegmentsOverlap",
        E,
        &[("trackfile/picture/klv/duplicate", "IndexTableSegment")],
    ),
    // The timed text index table segment, repeated in the footer, gives
    // Stream Offset 5 for edit unit 0 there.
    m(
        "ST377-1:2011:11.2.1/IndexRepeatOffsetMismatch",
        E,
        &[("trackfile/timed-text/klv/index/1/3f0a", "patch:11:0000000000000005")],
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
        &[("trackfile/picture/item/TimelineTrack#1/Origin", "i64:1")],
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
    // A plain Sound Descriptor, not a Wave one, under a container label
    // that is not PCM (here MGA, clip-wrapped): ST 2067-5 §5.3 asks a
    // Wave descriptor only under the PCM labels, so this rule is the
    // only one broken. The class is changed last, after the items of the
    // Wave descriptor.
    m(
        "ST2067-2:2020:5.3.4.1/SoundDescriptorNotWAVEPCM",
        E,
        &[
            ("trackfile/audio/item/descriptor/ContainerFormat", "hex:060e2b340401010d0d01030102250200"),
            ("trackfile/audio/essence_containers", "urn:smpte:ul:060e2b34.0401010d.0d010301.02250200"),
            ("trackfile/audio/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010d0d01030102250200"),
            ("trackfile/audio/descriptor_class", "SoundDescriptor"),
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
    // The EssenceDescriptor of the picture with the variant bits 0001
    // (its Resource's SourceEncoding follows).
    m(
        "ST2067-2:2020:4.2/UuidNotRfc4122",
        E,
        &[
            ("cpl/0/Id#2", "text:urn:uuid:6f1c2a52-5b0e-4c55-1f43-3a1d2b8e7c01"),
            ("cpl/0/SourceEncoding#0", "text:urn:uuid:6f1c2a52-5b0e-4c55-1f43-3a1d2b8e7c01"),
        ],
    )
    .named("uuid-not-rfc4122-essence-descriptor"),
    // The MCALinkID of the first audio channel label, variant bits 0001.
    m(
        "ST2067-2:2020:4.2/UuidNotRfc4122",
        E,
        &[(
            "trackfile/audio/item/AudioChannelLabelSubDescriptor#0/MCALinkID",
            "hex:6f1c2a525b0e4c551f433a1d2b8e7c01",
        )],
    )
    .named("uuid-not-rfc4122-mca-link-id"),
    // The TimedTextResourceID of the document and the descriptor's
    // ResourceID, both variant bits 0001 (2013: the builder writes the
    // element there).
    on(
        APP2_2013,
        "ST2067-2:2013:4.2/UuidNotRfc4122",
        E,
        &[
            ("trackfile/timed-text/essence", "replace:urn:uuid:=>urn:uuid:6f1c2a52-5b0e-4c55-1f43-3a1d2b8e7c01<!--"),
            ("trackfile/timed-text/essence", "replace:</TimedTextResourceID>=>--></TimedTextResourceID>"),
            ("trackfile/timed-text/item/descriptor/ResourceID", "hex:6f1c2a525b0e4c551f433a1d2b8e7c01"),
        ],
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
        "ST2067-3:2020:6.6.1/ContentMaturityRatingAgencyEmpty",
        E,
        &[(
            "cpl/0/ExtensionProperties",
            "insert-before:<LocaleList><Locale><ContentMaturityRatingList><ContentMaturityRating><Agency></Agency><Rating>R</Rating></ContentMaturityRating></ContentMaturityRatingList></Locale></LocaleList>",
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
    // A drop-frame timecode at 30000/1001 starting on a frame number
    // drop-frame counting leaves out (minute 01, frame 00).
    m(
        "ST2067-3:2020:8/TimecodeStartAddressDropped",
        E,
        &[
            (
                "cpl/0/EssenceDescriptorList",
                "insert-after:<CompositionTimecode><TimecodeDropFrame>true</TimecodeDropFrame><TimecodeRate>30</TimecodeRate><TimecodeStartAddress>00:01:00;00</TimecodeStartAddress></CompositionTimecode>",
            ),
            ("trackfile/picture/rate", "30000/1001"),
            ("trackfile/audio/rate", "30000/1001"),
            ("trackfile/timed-text/rate", "30000/1001"),
            // Five frames: a whole number of audio samples (ST 2067-21 §7.4).
            ("trackfile/picture/frames", "5"),
            ("trackfile/audio/frames", "5"),
            ("trackfile/timed-text/frames", "5"),
        ],
    ),
    // The same for the frame pairs of 60000/1001 (frame pair 01).
    on(
        APP2E_2020_YCC,
        "ST2067-3:2020:8/TimecodeStartAddressDroppedPair",
        W,
        &[(
            "cpl/0/EssenceDescriptorList",
            "insert-after:<CompositionTimecode><TimecodeDropFrame>true</TimecodeDropFrame><TimecodeRate>60</TimecodeRate><TimecodeStartAddress>00:01:00;01</TimecodeStartAddress></CompositionTimecode>",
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
    m("ST429-9:2014:8/VolindexMissing", I, &[("package/volindex", "omit")]),
    // VOLINDEX.xml cut before the end tag of its VolumeIndex element.
    m("ST429-9:2014:8/MalformedXml", I, &[("package/volindex", "truncate:126")]),
    m("ST429-9:2014:A.4/AssetMapFileName", E, &[("package/rename", "ASSETMAP.xml -> assetmap.xml")]),
    m("ST429-9:2014:A.4/AssetMapFolderNameTooLong", E, &[("package/folder_name", LONG_FOLDER_NAME)]).named(LONG_FOLDER_NAME),
    // The picture Track File in a folder, which holds a copy of the Asset Map.
    m("ST429-9:2014:5/MultipleAssetMaps", E, &[("package/copy", "ASSETMAP.xml -> picture/ASSETMAP.xml"), ("trackfile/picture/file_name", "picture/picture_5bc8a99d-65fb-44d3-9f6b-309d410537a2.mxf")]),
    m("ST429-9:2014:A.2/PathCase", E, &[("package/rename", "picture_5bc8a99d-65fb-44d3-9f6b-309d410537a2.mxf -> PICTURE_5bc8a99d-65fb-44d3-9f6b-309d410537a2.mxf")]),
    // The timed text asset mapped twice, at the same Path.
    m("ST429-9:2014:A.2/PathDuplicate", E, &[("assetmap/Asset#2", "insert-after:<Asset><Id>urn:uuid:707b2d02-9d59-463f-97a2-cb98b2e2f7f5</Id><ChunkList><Chunk><Path>timed_text_707b2d02-9d59-463f-97a2-cb98b2e2f7f5.mxf</Path></Chunk></ChunkList></Asset>")]),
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
    // The R'G'B' 24 fps picture built interlaced (ST 422 I1: two field
    // elements a frame); the table has no interlaced column for it. This
    // replaces a case that set FrameLayout alone over P1 essence, which
    // also breaks the I1 wrapping of §6.1.1 (WrappingNotI1).
    m("ST2067-21:2020:5.2/FrameLayoutInterlaced", E, &[("trackfile/picture/layout", "interlaced")]).named("frame-layout-interlaced-fields"),
    m("ST2067-21:2020:6.2.1.1/StoredSize", E, &[("trackfile/picture/item/descriptor/StoredWidth", "u32:1000"), ("trackfile/picture/item/descriptor/SampledWidth", "remove"), ("trackfile/picture/item/descriptor/DisplayWidth", "u32:1000")]),
    m("ST2067-21:2020:6.3.1/ComponentMaxRef", E, &[("trackfile/picture/item/descriptor/ComponentMaxRef", "remove")]),
    m("ST2067-21:2020:6.3.1/ComponentMinRef", E, &[("trackfile/picture/item/descriptor/ComponentMinRef", "remove")]),
    m("ST2067-21:2020:6.3.2/ComponentRefValues", E, &[("trackfile/picture/item/descriptor/ComponentMaxRef", "u32:1000")]),
    m("ST2067-21:2020:6.3.1/AlphaMaxRef", E, &[("trackfile/picture/item/descriptor/AlphaMaxRef", "u32:1")]),
    m("ST2067-21:2020:6.3.1/AlphaMinRef", E, &[("trackfile/picture/item/descriptor/AlphaMinRef", "u32:1")]),
    m("ST2067-21:2020:6.3.1/ScanningDirection", E, &[("trackfile/picture/item/descriptor/ScanningDirection", "u8:1")]),
    m("ST2067-21:2020:6.3.1/Palette", E, &[("trackfile/picture/item/descriptor/Palette", "hex:00000000")]),
    m("ST2067-21:2020:6.3.1/PaletteLayout", E, &[("trackfile/picture/item/descriptor/PaletteLayout", "hex:00000000000000000000000000000000")]),
    // DCI P3 primaries with the BT.709 transfer: no COLOR system.
    m("ST2067-21:2020:6.2/ColorSystem", E, &[("trackfile/picture/item/descriptor/ColorPrimaries", "hex:060e2b34040101060401010103050000")]),
    m("ST2067-21:2020:6.2.4/ColorPrimariesUnknown", E, &[("trackfile/picture/item/descriptor/ColorPrimaries", "hex:060e2b340401010604010101037f0000")]),
    // COLOR.6 (P3 D65, PQ) with two MaxCLL in the CPL.
    m("ST2067-21:2020:7.5/MaxCLLMaxFALLRepeated", E, &[("cpl/0/ApplicationIdentification", "insert-after:<MaxCLL xmlns=\"http://www.smpte-ra.org/schemas/2067-21/2016\">1000</MaxCLL><MaxCLL xmlns=\"http://www.smpte-ra.org/schemas/2067-21/2016\">800</MaxCLL><MaxFALL xmlns=\"http://www.smpte-ra.org/schemas/2067-21/2016\">400</MaxFALL>"), ("trackfile/picture/item/descriptor/ColorPrimaries", "hex:060e2b340401010d0401010103060000"), ("trackfile/picture/item/descriptor/TransferCharacteristic", "hex:060e2b340401010d04010101010a0000")]),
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
    // One byte more than whole sample frames in the audio clip.
    m("ST2067-2:2020:5.3.3/WaveClipNotWholeSamples", E, &[("trackfile/audio/essence_element/0", "append:hex:00")]),
    // Every audio element key says Wave Frame-Wrapped (byte 15 01h).
    // The File Package track gives the Track Number of the new key
    // (ST 377-1 §9.5.7), as a writer of such elements would.
    m("ST2067-2:2020:5.3.3/AudioElementNotClipWrapped", E, &[("trackfile/audio/essence_key", "060e2b34.01020101.0d010301.16010101"), ("trackfile/audio/item/TimelineTrack#1/EssenceTrackNumber", "u32:369164545")]),
    m("ST2067-2:2020:5.3.4.1/ChannelCount", E, &[("trackfile/audio/item/descriptor/ChannelCount", "remove")]),
    // The Uncompressed Sound Coding label, which ST 382 says should be absent.
    m("ST2067-2:2020:5.3.3/SoundEssenceCodingPresent", W, &[("trackfile/audio/item/descriptor/SoundCompression", "hex:060e2b340401010a040202017f000000")]),
    // A constant bit rate index for the clip-wrapped Timed Text Resource.
    m("ST2067-2:2020:5.4.2/TimedTextIndexNotSingleEntry", E, &[("trackfile/timed-text/index_table", "cbr:1")]),
    m("ST2067-2:2020:5.4.2/TimedTextMappingKindNot0x13", E, &[("trackfile/timed-text/item/descriptor/ContainerFormat", "hex:060e2b340401010a0d01030102140101"), ("trackfile/timed-text/essence_containers", "urn:smpte:ul:060e2b34.0401010a.0d010301.02140101"), ("trackfile/timed-text/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010a0d01030102140101")]),
    m("ST2067-2:2020:6.8/EssenceDescriptorDiffersFromTrackFile", E, &[("cpl/0/ImageAspectRatio", "text:4/3")]).named("essence-descriptor-differs-from-track-file-image-aspect-ratio"),
    // §6.8 maps the entire File Descriptor structure: items of a
    // SubDescriptor and items outside a fixed list differ too.
    m("ST2067-2:2020:6.8/EssenceDescriptorDiffersFromTrackFile", E, &[("cpl/0/MCATagName", "text:Links")]).named("essence-descriptor-differs-from-track-file-mca-tag-name"),
    m("ST2067-2:2020:6.8/EssenceDescriptorDiffersFromTrackFile", E, &[("cpl/0/RFC5646SpokenLanguage", "text:fr")]).named("essence-descriptor-differs-from-track-file-rfc5646-spoken-language"),
    m("ST2067-2:2020:6.8/EssenceDescriptorDiffersFromTrackFile", E, &[("cpl/0/EssenceLength#1", "text:4")]).named("essence-descriptor-differs-from-track-file-essence-length"),
    on(APP2_2016, "ST2067-2:2016:6.8/EssenceDescriptorDiffersFromTrackFile", E, &[("cpl/0/ReferenceAudioAlignmentLevel", "text:-18")]),
    m("ST377-4:2012:6.3/MCALinkIDMissing", E, &[("trackfile/audio/item/AudioChannelLabelSubDescriptor#0/MCALinkID", "remove")]),
    // The group of soundfield groups label, which ST 2067-2 Table 8 does
    // not list, without the item.
    on(APP2E_2020_GOSG, "ST377-4:2012:6.3/MCALabelDictionaryIDMissing", E, &[("trackfile/audio/item/GroupOfSoundfieldGroupsLabelSubDescriptor/MCALabelDictionaryID", "remove")]),
    // The group of soundfield groups label given a Dictionary ID outside
    // the ST 2067-8 range (which ST 2067-2 Table 8 does not compare) and
    // no Tag Symbol.
    on(APP2E_2020_GOSG, "ST377-4:2012:6.3/MCATagSymbolMissing", E, &[("trackfile/audio/item/GroupOfSoundfieldGroupsLabelSubDescriptor/MCALabelDictionaryID", "hex:060e2b340401010d0f01010100000000"), ("trackfile/audio/item/GroupOfSoundfieldGroupsLabelSubDescriptor/MCATagSymbol", "remove")]),
    // ── ST 382:2007 (Wave audio), cited by ST 2067-2:2016 and :2020 ──
    // Every sound element numbered 81h (key byte 16), the Track Number of
    // the essence track following it.
    m("ST382:2007:6.5.4/WaveElementNumber", E, &[("trackfile/audio/essence_key", "060e2b34.01020101.0d010301.16010281"), ("trackfile/audio/item/TimelineTrack#1/EssenceTrackNumber", "u32:369164929")]),
    // The audio descriptor's Sample Rate set to the picture's frame rate.
    // ST 2067-2:2016 (unlike :2020) does not compare it, so App #2 2016.
    on(APP2_2016, "ST382:2007:7.2/SampleRateNotAudioSamplingRate", W, &[("trackfile/audio/item/descriptor/SampleRate", "rational:24/1")]),
    on(APP2_2013, "ST382:2007-Am1-Am2:7.2/SampleRateNotAudioSamplingRate", W, &[("trackfile/audio/item/descriptor/SampleRate", "rational:24/1")]),
    m("ST377-4:2012:6.3.2/MCALinkIDNotUnique", E, &[("trackfile/audio/item/AudioChannelLabelSubDescriptor/MCALinkID", "hex:00112233445546778899aabbccddeeff")]),
    m("ST377-4:2012:6.4.1/SoundfieldGroupLinkIDMismatch", E, &[("trackfile/audio/item/AudioChannelLabelSubDescriptor#0/SoundfieldGroupLinkID", "hex:00112233445566778899aabbccddeeff")]),
    // A second soundfield group label, a copy of the first with its own
    // MCALinkID, that no channel references (see COMPANIONS).
    m("ST377-4:2012:5.1.2/SoundfieldGroupUnreferenced", E, &[("trackfile/audio/add_sub_descriptor", "SoundfieldGroupLabelSubDescriptor from SoundfieldGroupLabelSubDescriptor")]),
    // UTF-16 "1x": starts with a digit. The label's UL and its group's
    // are ones no table lists, so its Table 8 symbol and its membership of
    // the group are not compared too.
    m("ST377-4:2012:6.3.3/MCATagSymbolSyntax", E, &[
        ("trackfile/audio/item/AudioChannelLabelSubDescriptor#0/MCATagSymbol", "hex:00310078"),
        ("trackfile/audio/item/AudioChannelLabelSubDescriptor#0/MCALabelDictionaryID", "hex:060e2b340401010d0302011000000000"),
        ("trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/MCALabelDictionaryID", "hex:060e2b340401010d0302021000000000"),
    ]),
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
    m("ST2067-5:2020:5.3/MaterialPackageSourceClipNotSingle", E, &[("trackfile/picture/copy_set", "SourceClip#0"), ("trackfile/picture/item/Sequence#0/ComponentObjects", "refs:SourceClip#0,SourceClip#1"), ("trackfile/picture/item/Sequence#0/ComponentLength", "i64:6")]),
    m("ST2067-5:2020:5.3/DurationNotAccurate", E, &[("trackfile/picture/item/SourceClip/ComponentLength", "i64:2"), ("trackfile/picture/item/Sequence/ComponentLength", "i64:2")]),
    m("ST2067-5:2020:5.3/DurationUnknown", E, &[("trackfile/picture/item/SourceClip#1/ComponentLength", "i64:-1"), ("trackfile/picture/item/Sequence#1/ComponentLength", "i64:-1")]),
    m("ST2067-5:2020:5.3/EssenceContainerDataNotSingle", E, &[("trackfile/picture/item/ContentStorage/EssenceDataObjects", "refs:"), ("trackfile/picture/remove_set", "EssenceData")]),
    m("ST2067-5:2020:5.3/EssenceContainerDataStreamIds", E, &[("trackfile/picture/item/EssenceData/IndexStreamID", "u32:1")]),
    // The File Package track's sequence holds timecode, not picture.
    m("ST2067-5:2020:5.1.3/EssenceTrackNotSingle", E, &[("trackfile/picture/item/Sequence#1/ComponentDataDefinition", "hex:060e2b34040101010103020101000000")]),
    m("ST2067-5:2020:5.3.1/GenerationIdNotResolved", E, &[("trackfile/picture/item/Identification/GenerationID", "hex:00112233445566778899aabbccddeeff")]),
    m("ST2067-5:2020:5.1.7/PictureNotFrameWrapped", E, &[("trackfile/picture/item/descriptor/ContainerFormat", "hex:060e2b340401010d0d010301020c0200"), ("trackfile/picture/essence_containers", "urn:smpte:ul:060e2b34.0401010d.0d010301.020c0200"), ("trackfile/picture/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010d0d010301020c0200")]),
    m("ST2067-5:2020:5.3/TrackEditRate", E, &[("trackfile/picture/item/TimelineTrack#0/EditRate", "rational:25/1")]),
    // ── Other editions: ST 429-8:2007 under an App #2 2013 package ──
    on(APP2_2013, "ST429-8:2007:6.3/ChecksumMismatch", E, &[("pkl/Hash", "text:AAAAAAAAAAAAAAAAAAAAAAAAAAA=")]),
    on(APP2_2013, "ST429-8:2007:6.4/SizeMismatch", E, &[("pkl/Size", "text:1")]),
    // ── ST 2067-2 and ST 2067-3, 2013 and 2016 ──
    on(APP2_2013, "ST2067-2:2013:5.3.5/ReferenceImageEditRateMismatch", E, &[("trackfile/audio/item/descriptor/ReferenceImageEditRate", "rational:25/1")]),
    on(APP2_2013, "ST2067-2:2013:5.4.3/TimedTextResourceIdMissing", E, &[("trackfile/timed-text/essence", "replace:<metadata><TimedTextResourceID=><metadata><TimedTextResourceIDx"), ("trackfile/timed-text/essence", "replace:</TimedTextResourceID>=></TimedTextResourceIDx>")]),
    // Another id, the document's own one commented out.
    on(APP2_2013, "ST2067-2:2013:5.4.3/TimedTextResourceIdMismatch", E, &[("trackfile/timed-text/essence", "replace:urn:uuid:=>urn:uuid:ffffffff-ffff-4fff-8fff-ffffffffffff<!--"), ("trackfile/timed-text/essence", "replace:</TimedTextResourceID>=>--></TimedTextResourceID>")]),
    on(APP2_2013, "ST2067-3:2013:6.12.4/ResourceHashLength", E, &[("cpl/0/TrackFileId", "insert-after:<Hash>AAAA</Hash>")]),
    // Drop-frame start addresses ST 12-1:2008 §5.2.2 leaves out (cited by
    // ST 2067-3:2013): frame 00 of minute 01 at 30000/1001, and frame pair
    // 01 at 60000/1001. Five frames: a whole number of audio samples.
    on(APP2_2013, "ST2067-3:2013:8/TimecodeStartAddressDropped", E, &[("cpl/0/EssenceDescriptorList", "insert-after:<CompositionTimecode><TimecodeDropFrame>true</TimecodeDropFrame><TimecodeRate>30</TimecodeRate><TimecodeStartAddress>00:01:00;00</TimecodeStartAddress></CompositionTimecode>"), ("trackfile/picture/rate", "30000/1001"), ("trackfile/audio/rate", "30000/1001"), ("trackfile/timed-text/rate", "30000/1001"), ("trackfile/picture/frames", "5"), ("trackfile/audio/frames", "5"), ("trackfile/timed-text/frames", "5")]),
    on(APP2_2013, "ST2067-3:2013:8/TimecodeStartAddressDroppedPair", W, &[("cpl/0/EssenceDescriptorList", "insert-after:<CompositionTimecode><TimecodeDropFrame>true</TimecodeDropFrame><TimecodeRate>60</TimecodeRate><TimecodeStartAddress>00:01:00;01</TimecodeStartAddress></CompositionTimecode>"), ("trackfile/picture/rate", "60000/1001"), ("trackfile/audio/rate", "60000/1001"), ("trackfile/timed-text/rate", "60000/1001"), ("trackfile/picture/frames", "5"), ("trackfile/audio/frames", "5"), ("trackfile/timed-text/frames", "5")]),
    on(APP2_2016, "ST2067-2:2016:6.3.2/AudioVirtualTrackMissing", E, &[("trackfile/audio/omit", "true")]),
    on(APP2_2016, "ST2067-2:2016:6.7/ContentVersionMissing", E, &[("cpl/0/ContentVersionList", "remove")]),
    // Drop-frame start addresses ST 12-1:2008 §5.2.2 leaves out (cited by
    // ST 2067-3:2016): frame 00 of minute 01 at 30000/1001, and frame pair
    // 01 at 60000/1001. Five frames: a whole number of audio samples.
    on(APP2_2016, "ST2067-3:2016:8/TimecodeStartAddressDropped", E, &[("cpl/0/EssenceDescriptorList", "insert-after:<CompositionTimecode><TimecodeDropFrame>true</TimecodeDropFrame><TimecodeRate>30</TimecodeRate><TimecodeStartAddress>00:01:00;00</TimecodeStartAddress></CompositionTimecode>"), ("trackfile/picture/rate", "30000/1001"), ("trackfile/audio/rate", "30000/1001"), ("trackfile/timed-text/rate", "30000/1001"), ("trackfile/picture/frames", "5"), ("trackfile/audio/frames", "5"), ("trackfile/timed-text/frames", "5")]),
    on(APP2_2016, "ST2067-3:2016:8/TimecodeStartAddressDroppedPair", W, &[("cpl/0/EssenceDescriptorList", "insert-after:<CompositionTimecode><TimecodeDropFrame>true</TimecodeDropFrame><TimecodeRate>60</TimecodeRate><TimecodeStartAddress>00:01:00;01</TimecodeStartAddress></CompositionTimecode>"), ("trackfile/picture/rate", "60000/1001"), ("trackfile/audio/rate", "60000/1001"), ("trackfile/timed-text/rate", "60000/1001"), ("trackfile/picture/frames", "5"), ("trackfile/audio/frames", "5"), ("trackfile/timed-text/frames", "5")]),
    // NamespaceURI http://example.com/tt (UTF-16).
    on(APP2_2016, "ST2067-2:2016:5.4.2/TimedTextNamespaceNotIMSC", E, &[("trackfile/timed-text/item/descriptor/NamespaceURI", "hex:0068007400740070003a002f002f006500780061006d0070006c0065002e0063006f006d002f00740074")]),
    // ── ST 2067-2:2020, timed text ──
    m("ST2067-2:2020:5.4.3/TimedTextRootLanguage", E, &[("trackfile/timed-text/essence", "replace:xml:lang=\"=>xml:lang=\"fr-")]),
    // A paragraph in French; the descriptor lists English only.
    m("ST2067-2:2020:5.4.4/TimedTextLanguageNotListed", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p xml:lang=\"fr\" begin=")]),
    // The first phrase of the paragraph in French; the descriptor lists
    // English only.
    m("ST2067-2:2020:5.4.4/TimedTextSpanLanguageNotListed", W, &[("trackfile/timed-text/essence", "replace:<span tts:color==><span xml:lang=\"fr\" tts:color=")]),
    // The descriptor lists en,fr (UTF-16); all text is English.
    m("ST2067-2:2020:5.4.4/TimedTextListedLanguageUnused", W, &[("trackfile/timed-text/item/descriptor/RFC5646LanguageTagList", "hex:0065006e002c00660072")]),
    m("ST2067-2:2020:5.4.2/TimedTextImscProhibitedParameter", E, &[("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" ttp:dropMode=\"dropNTSC\"")]),
    // Frames used, the frame rate gone.
    m("ST2067-2:2020:5.4.2/TimedTextImscParameterMissing", E, &[("trackfile/timed-text/essence", "replace:ttp:frameRate=>ttp:tickRate")]),
    // The IMSC 1.1 Image profile for a text document (whose ttp:profile
    // says so too). Its text colours are text styling the Image Profile
    // prohibits as well.
    m("ST2067-2:2020:5.4.2/TimedTextImscImageProfileText", E, &[IMAGE_DOC, ("trackfile/timed-text/item/descriptor/NamespaceURI", "hex:0068007400740070003a002f002f007700770077002e00770033002e006f00720067002f006e0073002f00740074006d006c002f00700072006f00660069006c0065002f0069006d007300630031002e0031002f0069006d006100670065")])
        .with(&["IMSC1:1.1:6/ImageProfileProhibitedFeature", "IMSC1:1.1:9.2.2/ImageProfileRegionDivs"]),
    // An Image Profile document (the paragraph commented out) whose div
    // shows a.png, which the track file does not carry.
    m("ST2067-2:2020:5.4.5/TimedTextImageResourceMissing", E, &[IMSC1_1_IMAGE, IMAGE_DOC, ("trackfile/timed-text/essence", "replace:<body>=><body><div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"a.png\" begin=\"0f\" end=\"1f\"><metadata><ttm:item name=\"altText\">Imferno</ttm:item></metadata></div><!--"), ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>")]),
    m("ST2067-2:2020:5.4.6/TimedTextFontResourceMissing", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:fontFamily=\"Monoid\" begin=")]),
    // en-! (UTF-16).
    m("ST2067-2:2020:H/TimedTextMalformedLanguageTag", E, &[("trackfile/timed-text/item/descriptor/RFC5646LanguageTagList", "hex:0065006e002d0021")]),
    // ── Timed text documents that are not well-formed XML: the paragraph
    // closes with </div> (2013: SMPTE-TT; 2016: IMSC 1.0; 2020: IMSC 1.1) ──
    on(APP2_2013, "ST2067-2:2013:5.4.2/TimedTextDocumentNotWellFormed", E, &[("trackfile/timed-text/essence", "replace:</p>=></div>")]),
    on(APP2_2016, "IMSC1:1.0:4/DocumentNotWellFormed", E, &[("trackfile/timed-text/essence", "replace:</p>=></div>")]),
    m("IMSC1:1.1:7.1/DocumentNotWellFormed", E, &[("trackfile/timed-text/essence", "replace:</p>=></div>")]),
    // ── IMSC 1.1 §7.1: an entity declaration in the document type
    // declaration ──
    m("IMSC1:1.1:7.1/EntityDeclaredOrReferenced", W, &[("trackfile/timed-text/essence", "replace:<tt =><!DOCTYPE tt [<!ENTITY imf \"IMF\">]>\n<tt ")]),
    // ── IMSC images: in an Image Profile document (the paragraph
    // commented out, as the Text Profile has no images), a div shows
    // a.png, carried as an image resource ──
    // Its resource holds the start of a JPEG file (2020: IMSC 1.1 §9.4.5.1;
    // 2016 is ST 2067-2 TimedTextImageNotPng).
    m("IMSC1:1.1:9.4.5.1/ImageNotPng", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        IMSC1_1_IMAGE, IMAGE_DOC,
        ("trackfile/timed-text/essence", "replace:<body>=><body><div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"a.png\" begin=\"0f\" end=\"1f\"><metadata><ttm:item name=\"altText\">Imferno</ttm:item></metadata></div><!--"),
        ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>"),
        ("trackfile/timed-text/generic_stream/0", "hex:ffd8ffe000104a464946000101"),
    ]),
    // The same JPEG, shown by a TTML2 image element (IMSC 1.1 §9.4.4), in
    // an Image Profile document: the Text Profile has no image element
    // (TextProfileImage), so the descriptor names the Image Profile and the
    // paragraph is commented out.
    m("IMSC1:1.1:9.4.5.1/ImageNotPng", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        IMSC1_1_IMAGE, IMAGE_DOC, ROOT_EXTENT,
        ("trackfile/timed-text/essence", "replace:<body>=><body><div><metadata><ttm:item name=\"altText\">Imferno</ttm:item></metadata><image tts:extent=\"1px 1px\" src=\"a.png\" type=\"image/png\" begin=\"0f\" end=\"1f\"/></div><!--"),
        ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>"),
        ("trackfile/timed-text/generic_stream/0", "hex:ffd8ffe000104a464946000101"),
    ])
    .named("image-not-png-image-element"),
    // A 1x1 PNG whose pHYs chunk gives 2835 pixels per metre across and
    // 3780 down.
    on(APP2_2016, "IMSC1:1.0:8.3/ImagePixelsNotSquare", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        IMSC1_0_IMAGE, IMAGE_DOC,
        ("trackfile/timed-text/essence", "replace:<body>=><body><div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"a.png\" begin=\"0f\" end=\"1f\"><metadata><ittm:altText xmlns:ittm=\"http://www.w3.org/ns/ttml/profile/imsc1#metadata\">Imferno</ittm:altText></metadata></div><!--"),
        ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>"),
        ("trackfile/timed-text/generic_stream/0", "hex:89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de000000097048597300000b1300000ec401c8280d2b0000000c49444154789c63606060000000040001f61738550000000049454e44ae426082"),
    ]),
    m("IMSC1:1.1:9.3/ImagePixelsNotSquare", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        IMSC1_1_IMAGE, IMAGE_DOC,
        ("trackfile/timed-text/essence", "replace:<body>=><body><div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"a.png\" begin=\"0f\" end=\"1f\"><metadata><ttm:item name=\"altText\">Imferno</ttm:item></metadata></div><!--"),
        ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>"),
        ("trackfile/timed-text/generic_stream/0", "hex:89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de000000097048597300000b1300000ec401c8280d2b0000000c49444154789c63606060000000040001f61738550000000049454e44ae426082"),
    ]),
    // ── IMSC attribute checks (IMSC 1.0 under 2016, 1.1 under 2020):
    // values of the extension attributes, lengths, region extents, the
    // image vocabulary each profile leaves out, and timing ──
    // A colon in ittp:aspectRatio.
    on(APP2_2016, "IMSC1:1.0:6.7.1/AspectRatioInvalid", E, &[("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" xmlns:ittp=\"http://www.w3.org/ns/ttml/profile/imsc1#parameter\" ittp:aspectRatio=\"16:9\"")]),
    // ittp:progressivelyDecodable neither true nor false.
    on(APP2_2016, "IMSC1:1.0:6.7.2/ProgressivelyDecodableInvalid", E, &[("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" xmlns:ittp=\"http://www.w3.org/ns/ttml/profile/imsc1#parameter\" ittp:progressivelyDecodable=\"yes\"")]),
    // A capital T in itts:forcedDisplay.
    on(APP2_2016, "IMSC1:1.0:6.7.3/ForcedDisplayInvalid", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p xmlns:itts=\"http://www.w3.org/ns/ttml/profile/imsc1#styling\" itts:forcedDisplay=\"True\" begin=")]),
    // A colon in ittp:aspectRatio.
    m("IMSC1:1.1:7.8.1/AspectRatioInvalid", E, &[("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" xmlns:ittp=\"http://www.w3.org/ns/ttml/profile/imsc1#parameter\" ittp:aspectRatio=\"16:9\"")]),
    // ittp:progressivelyDecodable neither true nor false.
    m("IMSC1:1.1:7.8.2/ProgressivelyDecodableInvalid", E, &[("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" xmlns:ittp=\"http://www.w3.org/ns/ttml/profile/imsc1#parameter\" ittp:progressivelyDecodable=\"yes\"")]),
    // A capital T in itts:forcedDisplay.
    m("IMSC1:1.1:7.8.3/ForcedDisplayInvalid", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p xmlns:itts=\"http://www.w3.org/ns/ttml/profile/imsc1#styling\" itts:forcedDisplay=\"True\" begin=")]),
    // An active area 120% wide.
    m("IMSC1:1.1:7.8.5/ActiveAreaInvalid", E, &[("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" xmlns:ittp=\"http://www.w3.org/ns/ttml/profile/imsc1#parameter\" ittp:activeArea=\"10% 10% 120% 80%\"")]),
    // itts:fillLineGap neither true nor false.
    m("IMSC1:1.1:7.8.6/FillLineGapInvalid", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p xmlns:itts=\"http://www.w3.org/ns/ttml/profile/imsc1#styling\" itts:fillLineGap=\"1\" begin=")]),
    // Both aspect ratio attributes on tt.
    m("IMSC1:1.1:7.12.4/AspectRatioWithDisplayAspectRatio", E, &[("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" xmlns:ittp=\"http://www.w3.org/ns/ttml/profile/imsc1#parameter\" ittp:aspectRatio=\"16 9\" ttp:displayAspectRatio=\"16 9\"")]),
    // A font size in c (with ttp:cellResolution on tt).
    on(APP2_2016, "IMSC1:1.0:6.11/CellUnitsOutsideLinePadding", E, &[("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" ttp:cellResolution=\"32 15\""), ("trackfile/timed-text/essence", "replace:<p begin==><p tts:fontSize=\"1c\" begin=")]),
    // A font size in c.
    m("IMSC1:1.1:7.12.8/CellUnitsOutsideLinePadding", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:fontSize=\"1c\" begin=")]),
    // Line padding in c, no ttp:cellResolution on tt.
    on(APP2_2016, "IMSC1:1.0:6.11/CellResolutionMissing", W, &[("trackfile/timed-text/essence", "replace:<p begin==><p xmlns:ebutts=\"urn:ebu:tt:style\" ebutts:linePadding=\"0.5c\" begin=")]),
    // A negative padding.
    on(APP2_2016, "IMSC1:1.0:6.11/NegativeLength", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:padding=\"-5%\" begin=")]),
    // A negative padding.
    m("IMSC1:1.1:8.4.5/NegativeLength", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:padding=\"-5%\" begin=")]),
    // An origin in em.
    on(APP2_2016, "IMSC1:1.0:7.4/OriginUnits", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:origin=\"1em 1em\" begin=")]),
    // An origin in em.
    m("IMSC1:1.1:8.4.7/OriginUnits", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:origin=\"1em 1em\" begin=")]),
    // Both tts:origin and tts:position.
    m("IMSC1:1.1:8.4.7/OriginWithPosition", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:origin=\"10% 10%\" tts:position=\"center\" begin=")]),
    // A position in em.
    m("IMSC1:1.1:8.4.8/PositionUnits", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:position=\"2em 2em\" begin=")]),
    // rh for the horizontal offset of tts:position.
    m("IMSC1:1.1:7.12.9/RootContainerUnitsWrongAxis", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:position=\"10rh 10rh\" begin=")]),
    // Five text shadows.
    m("IMSC1:1.1:8.4.11/TextShadowTooMany", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:textShadow=\"1% 1%, 1% 1%, 1% 1%, 1% 1%, 1% 1%\" begin=")]),
    // A space after the comma in tts:fontFamily.
    m("IMSC1:1.1:8.4.4/FontFamilyWhiteSpace", W, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:fontFamily=\"monospaceSerif, proportionalSansSerif\" begin=")]),
    // A region without tts:extent (auto, the whole root container).
    on(APP2_2016, "IMSC1:1.0:7.4/RegionExtent", E, &[("trackfile/timed-text/essence", "replace:</head>=><layout><region xml:id=\"r1\"/></layout></head>")]),
    // A region without tts:extent (auto, the whole root container).
    m("IMSC1:1.1:8.4.2/RegionExtent", E, &[("trackfile/timed-text/essence", "replace:</head>=><layout><region xml:id=\"r1\"/></layout></head>")]),
    // A region whose tts:extent comes only from a nested style.
    m("IMSC1:1.1:8.4.2/RegionExtentFromStyle", W, &[("trackfile/timed-text/essence", "replace:</head>=><layout><region xml:id=\"r1\"><style tts:extent=\"80% 10%\"/></region></layout></head>")]),
    // A background image in a Text Profile document.
    on(APP2_2016, "IMSC1:1.0:7.4/TextProfileImage", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"#i1\" begin=")]),
    // A background image in a Text Profile document.
    m("IMSC1:1.1:6/TextProfileImage", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"#i1\" begin=")]),
    // Two font sizes.
    on(APP2_2016, "IMSC1:1.0:7.4/AnamorphicFontSize", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:fontSize=\"80% 100%\" begin=")]),
    // Two font sizes.
    m("IMSC1:1.1:6/AnamorphicFontSize", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:fontSize=\"80% 100%\" begin=")]),
    // An outline with a blur radius.
    on(APP2_2016, "IMSC1:1.0:7.4/BlurredTextOutline", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:textOutline=\"black 5% 2%\" begin=")]),
    // An outline with a blur radius.
    m("IMSC1:1.1:6/BlurredTextOutline", E, &[("trackfile/timed-text/essence", "replace:<p begin==><p tts:textOutline=\"black 5% 2%\" begin=")]),
    // A clock time beside an offset time.
    on(APP2_2016, "IMSC1:1.0:6.11/MixedTimeExpressions", W, &[("trackfile/timed-text/essence", "replace:begin=\"0f\"=>begin=\"00:00:00:00\"")]),
    // The paragraph has begin and dur, no end (IMSC 1.0 asks for end).
    on(APP2_2016, "IMSC1:1.0:6.11/ContentNotTimed", W, &[("trackfile/timed-text/essence", "replace: end=\"=> dur=\"")]),
    // The paragraph has an end, no begin.
    m("IMSC1:1.1:7.12.13/ContentNotTimed", W, &[("trackfile/timed-text/essence", "replace:<p begin=\"0f\" =><p ")]),
    // An Image Profile region whose extent is in %.
    on(APP2_2016, "IMSC1:1.0:8.4/ImageProfileRegionExtent", E, &[IMSC1_0_IMAGE, IMAGE_DOC, ("trackfile/timed-text/essence", "replace:<body>=><body><div/><!--"), ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>"), ("trackfile/timed-text/essence", "replace:</head>=><layout><region xml:id=\"r1\" tts:extent=\"50% 10%\"/></layout></head>")]),
    // A div in a div of an Image Profile document.
    on(APP2_2016, "IMSC1:1.0:8.4/ImageProfileNestedDiv", E, &[IMSC1_0_IMAGE, IMAGE_DOC, ("trackfile/timed-text/essence", "replace:<body>=><body><div><div/></div><!--"), ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>")]),
    // smpte:backgroundImageHorizontal in an Image Profile document.
    on(APP2_2016, "IMSC1:1.0:8.4/BackgroundImageHorizontalVertical", E, &[IMSC1_0_IMAGE, IMAGE_DOC, ("trackfile/timed-text/essence", "replace:<body>=><body><div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImageHorizontal=\"left\"/><!--"), ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>")]),
    // An image embedded with smpte:image in an Image Profile document.
    on(APP2_2016, "IMSC1:1.0:8.4/SmpteImageElement", E, &[IMSC1_0_IMAGE, IMAGE_DOC, ("trackfile/timed-text/essence", "replace:<body>=><body><div><smpte:image xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" imagetype=\"PNG\" encoding=\"Base64\">iVBORw0KGgo=</smpte:image></div><!--"), ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>")]),
    // An Image Profile region whose extent is in %.
    m("IMSC1:1.1:9.4.2/ImageProfileRegionExtent", E, &[IMSC1_1_IMAGE, IMAGE_DOC, ("trackfile/timed-text/essence", "replace:<body>=><body><div/><!--"), ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>"), ("trackfile/timed-text/essence", "replace:</head>=><layout><region xml:id=\"r1\" tts:extent=\"50% 10%\"/></layout></head>")]),
    // A div in a div of an Image Profile document.
    m("IMSC1:1.1:6/ImageProfileNestedDiv", E, &[IMSC1_1_IMAGE, IMAGE_DOC, ("trackfile/timed-text/essence", "replace:<body>=><body><div><div/></div><!--"), ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>")]),
    // smpte:backgroundImageHorizontal in an Image Profile document.
    m("IMSC1:1.1:9.4.5.2/BackgroundImageHorizontalVertical", E, &[IMSC1_1_IMAGE, IMAGE_DOC, ("trackfile/timed-text/essence", "replace:<body>=><body><div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImageHorizontal=\"left\"/><!--"), ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>")]),
    // An image embedded with smpte:image in an Image Profile document.
    m("IMSC1:1.1:9.4.5.3/SmpteImageElement", E, &[IMSC1_1_IMAGE, IMAGE_DOC, ("trackfile/timed-text/essence", "replace:<body>=><body><div><smpte:image xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" imagetype=\"PNG\" encoding=\"Base64\">iVBORw0KGgo=</smpte:image></div><!--"), ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>")]),
    // A negative origin in an Image Profile document (tts:padding would be
    // #padding, which the profile prohibits).
    m("IMSC1:1.1:9.4.3/ImageProfileNegativeLength", E, &[IMSC1_1_IMAGE, IMAGE_DOC, ("trackfile/timed-text/essence", "replace:<body>=><body><div tts:origin=\"-5% 0%\"/><!--"), ("trackfile/timed-text/essence", "replace:</div></body>=></div>--></body>")]),
    // A text colour in an Image Profile document.
    on(APP2_2016, "IMSC1:1.0:8.4/ImageProfileProhibitedFeature", E, &[IMSC1_0_IMAGE, IMAGE_DOC, image_body!("<div tts:color=\"yellow\"/>"), IMAGE_BODY_END]),
    m("IMSC1:1.1:6/ImageProfileProhibitedFeature", E, &[IMSC1_1_IMAGE, IMAGE_DOC, image_body!("<div tts:color=\"yellow\"/>"), IMAGE_BODY_END]),
    // ── IMSC profile signalling ──
    // No ttp:profile on tt.
    on(APP2_2016, "IMSC1:1.0:6.9/ProfileSignalling", W, &[("trackfile/timed-text/essence", "replace:ttp:profile=\"http://www.w3.org/ns/ttml/profile/imsc1/text\" =>")]),
    // ttp:contentProfiles names the Image Profile; the descriptor the Text
    // Profile.
    m("IMSC1:1.1:7.9.1/ProfileSignalling", W, &[("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" ttp:contentProfiles=\"http://www.w3.org/ns/ttml/profile/imsc1.1/image\"")]),
    // ebuttm:conformsToStandard claims both profiles. The Image claim
    // disagrees with the descriptor, which ProfileSignalling reports.
    on(APP2_2016, "IMSC1:1.0:6.9/ProfileSignalBothProfiles", E, &[("trackfile/timed-text/essence", "replace:</metadata></head>=><ebuttm:conformsToStandard xmlns:ebuttm=\"urn:ebu:tt:metadata\">http://www.w3.org/ns/ttml/profile/imsc1/text</ebuttm:conformsToStandard><ebuttm:conformsToStandard xmlns:ebuttm=\"urn:ebu:tt:metadata\">http://www.w3.org/ns/ttml/profile/imsc1/image</ebuttm:conformsToStandard></metadata></head>")])
        .with(&["IMSC1:1.0:6.9/ProfileSignalling"]),
    // ── IMSC text alternatives ──
    // An ittm:altText straight in a div, not in metadata.
    on(APP2_2016, "IMSC1:1.0:6.7.4/AltTextInvalid", E, &[("trackfile/timed-text/essence", "replace:<div><p begin==><div><ittm:altText xmlns:ittm=\"http://www.w3.org/ns/ttml/profile/imsc1#metadata\">Imferno</ittm:altText><p begin=")]),
    m("IMSC1:1.1:7.8.4/AltTextInvalid", E, &[("trackfile/timed-text/essence", "replace:<div><p begin==><div><ittm:altText xmlns:ittm=\"http://www.w3.org/ns/ttml/profile/imsc1#metadata\">Imferno</ittm:altText><p begin=")]),
    // An ittm:altText and an altText metadata item in one document.
    m("IMSC1:1.1:7.12.2/AltTextWithAltTextItem", E, &[("trackfile/timed-text/essence", "replace:<div><p begin==><div><metadata><ittm:altText xmlns:ittm=\"http://www.w3.org/ns/ttml/profile/imsc1#metadata\">Imferno</ittm:altText><ttm:item name=\"altText\">Imferno</ttm:item></metadata><p begin=")]),
    // A background image with no text alternative (a fragment, so no
    // image resource is needed).
    on(APP2_2016, "IMSC1:1.0:8.3/BackgroundImageAltTextMissing", W, &[IMSC1_0_IMAGE, IMAGE_DOC, image_body!("<div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"#i1\" begin=\"0f\" end=\"1f\"/>"), IMAGE_BODY_END]),
    m("IMSC1:1.1:9.4.5.1/BackgroundImageAltTextMissing", W, &[IMSC1_1_IMAGE, IMAGE_DOC, image_body!("<div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"#i1\" begin=\"0f\" end=\"1f\"/>"), IMAGE_BODY_END]),
    // An image element with no altText metadata item.
    m("IMSC1:1.1:9.4.4/ImageAltTextMissing", W, &[IMSC1_1_IMAGE, IMAGE_DOC, image_body!("<div><image tts:extent=\"1px 1px\" src=\"#i1\" type=\"image/png\" begin=\"0f\" end=\"1f\"/></div>"), IMAGE_BODY_END, ROOT_EXTENT]),
    // ── The IMSC 1.1 image element ──
    // An image in head, not in a div.
    m("IMSC1:1.1:9.4.4/ImageElementParent", E, &[IMSC1_1_IMAGE, IMAGE_DOC, image_body!("<div/>"), IMAGE_BODY_END, ("trackfile/timed-text/essence", "replace:</metadata></head>=></metadata><resources><image xml:id=\"i1\" src=\"#i0\" type=\"image/png\"/></resources></head>")]),
    // Two images in one div.
    m("IMSC1:1.1:9.4.4/ImageElementMultiple", E, &[IMSC1_1_IMAGE, IMAGE_DOC, image_body!(concat!("<div>", alt_item!(), "<image tts:extent=\"1px 1px\" src=\"#i1\" type=\"image/png\" begin=\"0f\" end=\"1f\"/><image tts:extent=\"1px 1px\" src=\"#i2\" type=\"image/png\" begin=\"0f\" end=\"1f\"/></div>")), IMAGE_BODY_END, ROOT_EXTENT]),
    // An image without src, and one without type.
    m("IMSC1:1.1:9.4.4/ImageElementMissingSrc", E, &[IMSC1_1_IMAGE, IMAGE_DOC, image_body!(concat!("<div>", alt_item!(), "<image tts:extent=\"1px 1px\" type=\"image/png\" begin=\"0f\" end=\"1f\"/></div>")), IMAGE_BODY_END, ROOT_EXTENT]),
    m("IMSC1:1.1:9.4.4/ImageElementMissingType", E, &[IMSC1_1_IMAGE, IMAGE_DOC, image_body!(concat!("<div>", alt_item!(), "<image tts:extent=\"1px 1px\" src=\"#i1\" begin=\"0f\" end=\"1f\"/></div>")), IMAGE_BODY_END, ROOT_EXTENT]),
    // An image inside a div with a background image.
    m("IMSC1:1.1:9.4.5.1/BackgroundImageWithImage", E, &[IMSC1_1_IMAGE, IMAGE_DOC, image_body!(concat!("<div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"#i1\" begin=\"0f\" end=\"1f\">", alt_item!(), "<image tts:extent=\"1px 1px\" src=\"#i2\" type=\"image/png\"/></div>")), IMAGE_BODY_END, ROOT_EXTENT]),
    // An image element without tts:extent (IMSC 1.1 §9.4.4).
    m("IMSC1:1.1:9.4.4/ImageElementExtent", E, &[IMSC1_1_IMAGE, IMAGE_DOC, image_body!(concat!("<div>", alt_item!(), "<image src=\"#i1\" type=\"image/png\" begin=\"0f\" end=\"1f\"/></div>")), IMAGE_BODY_END]),
    // A div shows a.png (1 by 1 pixels) in a region of 2 by 1 pixels
    // (IMSC 1.0 §8.3, IMSC 1.1 §9.4.5.1).
    on(APP2_2016, "IMSC1:1.0:8.3/BackgroundImageSize", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        IMSC1_0_IMAGE, IMAGE_DOC, ROOT_EXTENT,
        ("trackfile/timed-text/essence", "replace:</head>=><layout><region xml:id=\"r1\" tts:extent=\"2px 1px\"/></layout></head>"),
        image_body!("<div region=\"r1\" xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"a.png\" begin=\"0f\" end=\"1f\"><metadata><ittm:altText xmlns:ittm=\"http://www.w3.org/ns/ttml/profile/imsc1#metadata\">Imferno</ittm:altText></metadata></div>"),
        IMAGE_BODY_END,
    ]),
    m("IMSC1:1.1:9.4.5.1/BackgroundImageSize", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        IMSC1_1_IMAGE, IMAGE_DOC, ROOT_EXTENT,
        ("trackfile/timed-text/essence", "replace:</head>=><layout><region xml:id=\"r1\" tts:extent=\"2px 1px\"/></layout></head>"),
        image_body!(concat!("<div region=\"r1\" xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"a.png\" begin=\"0f\" end=\"1f\">", alt_item!(), "</div>")),
        IMAGE_BODY_END,
    ]),
    // ── Computed style values and region geometry (IMSC 1.0 under 2016,
    // 1.1 under 2020) ──
    // A region from 50% to 110% across.
    on(APP2_2016, "IMSC1:1.0:6.8.2/RegionOutsideRootContainer", E, &[("trackfile/timed-text/essence", "replace:</head>=><layout><region xml:id=\"r1\" tts:origin=\"50% 80%\" tts:extent=\"60% 10%\"/></layout></head>")]),
    m("IMSC1:1.1:7.12.1.2/RegionOutsideRootContainer", E, &[("trackfile/timed-text/essence", "replace:</head>=><layout><region xml:id=\"r1\" tts:origin=\"50% 80%\" tts:extent=\"60% 10%\"/></layout></head>")]),
    // The paragraph's line height set to normal, or not set.
    on(APP2_2016, "IMSC1:1.0:7.4/LineHeightNormal", W, &[("trackfile/timed-text/essence", "replace:tts:lineHeight=\"125%\"=>tts:lineHeight=\"normal\"")]),
    on(APP2_2016, "IMSC1:1.0:7.4/ParagraphLineHeight", W, &[("trackfile/timed-text/essence", "replace: tts:lineHeight=\"125%\"=>")]),
    m("IMSC1:1.1:8.4.6/ParagraphLineHeight", W, &[("trackfile/timed-text/essence", "replace:tts:lineHeight=\"125%\"=>tts:lineHeight=\"normal\"")]),
    // An outline of a fifth of the font size.
    on(APP2_2016, "IMSC1:1.0:7.4/TextOutlineTooThick", E, &[("trackfile/timed-text/essence", "replace:<span tts:color==><span tts:textOutline=\"black 20%\" tts:color=")]),
    m("IMSC1:1.1:8.4.10/TextOutlineTooThick", E, &[("trackfile/timed-text/essence", "replace:<span tts:color==><span tts:textOutline=\"black 20%\" tts:color=")]),
    // A ruby container aligned at the start.
    m("IMSC1:1.1:8.4.9/RubyAlignValue", E, &[("trackfile/timed-text/essence", "replace:<span tts:color==><span tts:ruby=\"container\" tts:rubyAlign=\"start\" tts:color=")]),
    // ── Intermediate synchronic documents (IMSC 1.0 under 2016, 1.1
    // under 2020) ──
    // Two regions with a black background, from 0% to 60% and from 40% to
    // 100% across: both presented all the time, they overlap.
    on(APP2_2016, "IMSC1:1.0:6.8.2/PresentedRegionsOverlap", E, &[TWO_REGIONS]),
    m("IMSC1:1.1:7.12.1.2/PresentedRegionsOverlap", E, &[TWO_REGIONS]),
    // Five regions with a black background side by side.
    on(APP2_2016, "IMSC1:1.0:6.8.3/TooManyPresentedRegions", E, &[FIVE_REGIONS]),
    m("IMSC1:1.1:7.12.1.3/TooManyPresentedRegions", E, &[FIVE_REGIONS]),
    // Two divs with an image in one region at the same time.
    on(APP2_2016, "IMSC1:1.0:8.2.2/ImageProfileRegionDivs", E, &[
        IMSC1_0_IMAGE, IMAGE_DOC, ROOT_EXTENT,
        ("trackfile/timed-text/essence", "replace:</head>=><layout><region xml:id=\"r1\" tts:extent=\"1px 1px\"/></layout></head>"),
        image_body!(concat!(
            "<div region=\"r1\" xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"#i1\" begin=\"0f\" end=\"1f\"><metadata><ittm:altText xmlns:ittm=\"http://www.w3.org/ns/ttml/profile/imsc1#metadata\">Imferno</ittm:altText></metadata></div>",
            "<div region=\"r1\" xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"#i2\" begin=\"0f\" end=\"1f\"><metadata><ittm:altText xmlns:ittm=\"http://www.w3.org/ns/ttml/profile/imsc1#metadata\">Imferno</ittm:altText></metadata></div>",
        )),
        IMAGE_BODY_END,
    ]),
    m("IMSC1:1.1:9.2.2/ImageProfileRegionDivs", E, &[
        IMSC1_1_IMAGE, IMAGE_DOC, ROOT_EXTENT,
        ("trackfile/timed-text/essence", "replace:</head>=><layout><region xml:id=\"r1\" tts:extent=\"1px 1px\"/></layout></head>"),
        image_body!(concat!(
            "<div region=\"r1\" xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"#i1\" begin=\"0f\" end=\"1f\">", alt_item!(), "</div>",
            "<div region=\"r1\" xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"#i2\" begin=\"0f\" end=\"1f\">", alt_item!(), "</div>",
        )),
        IMAGE_BODY_END,
    ]),
    // ── Hypothetical Render Model (IMSC 1.0 under 2016, 1.1 under 2020) ──
    // The paragraph at three times the size: its 33 glyphs take 1.32 of
    // the glyph buffer of 1, and 1.1s to render.
    on(APP2_2016, "IMSC1:1.0:6.10/RenderModelExceeded", E, &[HRM_LARGE_TEXT]),
    m("IMSC1:1.1:7.10/RenderModelExceeded", E, &[HRM_LARGE_TEXT]),
    // A second paragraph 2s later with 12 spans that each paint the root
    // container: in time after the first, but over 1s from scratch.
    // The paragraph ends after the 3 frames of the track file, which the
    // timed text resource does not cover.
    on(APP2_2016, "IMSC1:1.0:6.10/RenderModelLaterStart", W, &[HRM_LATER])
        .with(&["ST2067-2:2016:6.3.3/TimedTextResourceDurationShort"]),
    m("IMSC1:1.1:7.10/RenderModelLaterStart", W, &[HRM_LATER])
        .with(&["ST2067-2:2020:6.3.3/TimedTextResourceDurationShort"]),
    // ── TTML validity: TTML1 under IMSC 1.0 (2016), TTML2 under IMSC 1.1
    // (2020) ──
    on(APP2_2016, "IMSC1:1.0:4/TtmlNamespaceError", E, &[TTML_UNDECLARED_PREFIX]),
    m("IMSC1:1.1:4/TtmlNamespaceError", E, &[TTML_UNDECLARED_PREFIX]),
    // TTML2 prunes an attribute the element does not define: 1.0 only.
    on(APP2_2016, "IMSC1:1.0:4/TtmlAttributeNotAllowed", W, &[TTML_HEAD_STYLE]),
    on(APP2_2016, "IMSC1:1.0:4/TtmlContentModelViolation", E, &[TTML_HEAD_ORDER]),
    m("IMSC1:1.1:4/TtmlContentModelViolation", E, &[TTML_HEAD_ORDER]),
    on(APP2_2016, "IMSC1:1.0:4/TtmlAttributeMissing", E, &[TTML_AGENT_NO_TYPE]),
    m("IMSC1:1.1:4/TtmlAttributeMissing", E, &[TTML_AGENT_NO_TYPE]),
    on(APP2_2016, "IMSC1:1.0:4/TtmlAttributeValueInvalid", E, &[TTML_SPACE_VALUE]),
    m("IMSC1:1.1:4/TtmlAttributeValueInvalid", E, &[TTML_SPACE_VALUE]),
    on(APP2_2016, "IMSC1:1.0:4/TtmlIdInvalid", E, &[TTML_DUPLICATE_ID]),
    m("IMSC1:1.1:4/TtmlIdInvalid", E, &[TTML_DUPLICATE_ID]),
    on(APP2_2016, "IMSC1:1.0:4/TtmlReferenceInvalid", E, &[TTML_STYLE_NOWHERE]),
    m("IMSC1:1.1:4/TtmlReferenceInvalid", E, &[TTML_STYLE_NOWHERE]),
    // ── SMPTE-TT (ST 2052-1:2010) under 2013: TTML 1.0 validity ──
    on(APP2_2013, "ST2052-1:2010:5.8/TtmlNamespaceError", E, &[TTML_UNDECLARED_PREFIX]),
    on(APP2_2013, "ST2052-1:2010:5.8/TtmlAttributeNotAllowed", W, &[TTML_HEAD_STYLE]),
    on(APP2_2013, "ST2052-1:2010:5.8/TtmlContentModelViolation", E, &[TTML_HEAD_ORDER]),
    on(APP2_2013, "ST2052-1:2010:5.8/TtmlAttributeMissing", E, &[TTML_AGENT_NO_TYPE]),
    on(APP2_2013, "ST2052-1:2010:5.8/TtmlAttributeValueInvalid", E, &[TTML_SPACE_VALUE]),
    on(APP2_2013, "ST2052-1:2010:5.8/TtmlIdInvalid", E, &[TTML_DUPLICATE_ID]),
    on(APP2_2013, "ST2052-1:2010:5.8/TtmlReferenceInvalid", E, &[TTML_STYLE_NOWHERE]),
    // ── SMPTE-TT (ST 2052-1:2010) under 2013: its own vocabulary ──
    // smpte:data inside a p, neither in head nor in a metadata element.
    on(APP2_2013, "ST2052-1:2010:5.7.2.1/DataPlacement", E, &[("trackfile/timed-text/essence", "replace:<span tts:color==><smpte:data xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" encoding=\"Base64\" datatype=\"x-imferno\">AAAA</smpte:data><span tts:color=")]),
    // smpte:image directly in a div.
    on(APP2_2013, "ST2052-1:2010:5.7.3.1/ImagePlacement", E, &[("trackfile/timed-text/essence", "replace:<body><div>=><body><div><smpte:image xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" imagetype=\"PNG\" encoding=\"Base64\">iVBORw0KGgo=</smpte:image>")]),
    // smpte:information in body.
    on(APP2_2013, "ST2052-1:2010:5.7.4.1/InformationPlacement", E, &[("trackfile/timed-text/essence", "replace:<body><div>=><body><div><smpte:information xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" mode=\"Preserved\"/>")]),
    // A smpte:image in head whose Base64 text is three characters long.
    on(APP2_2013, "ST2052-1:2010:5.7.2/EncodedContentInvalid", E, &[("trackfile/timed-text/essence", "replace:</ttm:copyright>=></ttm:copyright><smpte:image xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" imagetype=\"PNG\" encoding=\"Base64\">AAA</smpte:image>")]),
    // smpte:information in head with a mode SMPTE-TT does not define.
    on(APP2_2013, "ST2052-1:2010:5.7.4.1/InformationValueInvalid", E, &[("trackfile/timed-text/essence", "replace:<head><metadata>=><head><smpte:information xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" mode=\"Fast\"/><metadata>")]),
    on(APP2_2013, "ST2052-1:2010:5.5.2/BackgroundImageValueInvalid", E, &[("trackfile/timed-text/essence", "replace:<body><div>=><body><div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImageHorizontal=\"middle\">")]),
    // A fragment that names no element.
    on(APP2_2013, "ST2052-1:2010:5.5.5/BackgroundImageReference", E, &[("trackfile/timed-text/essence", "replace:<body><div>=><body><div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"#nowhere\">")]),
    // An external image named .jpg, which the Track File does not carry.
    on(APP2_2013, "ST2052-1:2010:5.5.5/BackgroundImageExtension", E, &[("trackfile/timed-text/essence", "replace:<body><div>=><body><div xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" smpte:backgroundImage=\"a.jpg\">")])
        .with(&["ST2067-2:2013:5.4.5/TimedTextImageResourceMissing"]),
    // The TTML dfxp-full profile instead of the SMPTE-TT one.
    on(APP2_2013, "ST2052-1:2010:5.8/ProfileDesignator", W, &[("trackfile/timed-text/essence", "replace:http://www.smpte-ra.org/schemas/2052-1/2010/profiles/smpte-tt-full=>http://www.w3.org/ns/ttml/profile/dfxp-full")]),
    // ── IMSC progressive decodability: marked so, with a span timed
    // inside the paragraph ──
    on(APP2_2016, "IMSC1:1.0:6.7.2/NotProgressivelyDecodable", E, &[("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" xmlns:ittp=\"http://www.w3.org/ns/ttml/profile/imsc1#parameter\" ittp:progressivelyDecodable=\"true\""), ("trackfile/timed-text/essence", "replace:<span tts:color==><span begin=\"0f\" tts:color=")]),
    m("IMSC1:1.1:7.8.2/NotProgressivelyDecodable", E, &[("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"media\" xmlns:ittp=\"http://www.w3.org/ns/ttml/profile/imsc1#parameter\" ittp:progressivelyDecodable=\"true\""), ("trackfile/timed-text/essence", "replace:<span tts:color==><span begin=\"0f\" tts:color=")]),
    // ── ST 2067-20:2016 (App #2), picture descriptor ──
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/StoredF2Offset", E, &[("trackfile/picture/item/descriptor/StoredF2Offset", "u32:1")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/SampledWidth", E, &[("trackfile/picture/item/descriptor/SampledWidth", "u32:1000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/SampledHeight", E, &[("trackfile/picture/item/descriptor/SampledHeight", "u32:1000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/SampledXOffset", E, &[("trackfile/picture/item/descriptor/SampledXOffset", "u32:1")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/SampledYOffset", E, &[("trackfile/picture/item/descriptor/SampledYOffset", "u32:1")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/ImageStartOffset", E, &[("trackfile/picture/item/descriptor/ImageStartOffset", "u32:1")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/ImageEndOffset", E, &[("trackfile/picture/item/descriptor/ImageEndOffset", "u32:1")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/ImageAlignmentOffset", E, &[("trackfile/picture/item/descriptor/ImageAlignmentFactor", "u32:1")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/DisplayF2Offset", E, &[("trackfile/picture/item/descriptor/DisplayF2Offset", "remove")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/FieldDominance", E, &[("trackfile/picture/item/descriptor/FieldDominance", "u8:1")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/AlphaTransparency", E, &[("trackfile/picture/item/descriptor/AlphaTransparency", "u8:1")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/TransferCharacteristicMissing", E, &[("trackfile/picture/item/descriptor/TransferCharacteristic", "remove")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/ColorPrimariesMissing", E, &[("trackfile/picture/item/descriptor/ColorPrimaries", "remove")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/CodingEquationsMissing", E, &[("trackfile/picture/item/descriptor/CodingEquations", "remove")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.1/RequiredPictureCompression", E, &[("trackfile/picture/item/descriptor/PictureCompression", "remove")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.4/FrameLayout", E, &[("trackfile/picture/item/descriptor/FrameLayout", "u8:2")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.2/StoredSize", E, &[("trackfile/picture/item/descriptor/StoredWidth", "u32:1000"), ("trackfile/picture/item/descriptor/SampledWidth", "remove"), ("trackfile/picture/item/descriptor/DisplayWidth", "u32:1000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.5/TransferCharacteristic", E, &[("trackfile/picture/item/descriptor/TransferCharacteristic", "hex:060e2b340401010d04010101010a0000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.7/ColorPrimaries", E, &[("trackfile/picture/item/descriptor/ColorPrimaries", "hex:060e2b34040101060401010103050000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.6/CodingEquations", E, &[("trackfile/picture/item/descriptor/CodingEquations", "hex:060e2b34040101010401010102010000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.8/PictureEssenceCoding", E, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b34040101070401020203010100")]),
    // A JPEG 2000 Part 1 label over an HT-J2K codestream: Rsiz bit 14 in
    // the codestream and in the sub-descriptor (else
    // CodestreamSubDescriptorMismatch fires).
    on(APP2_2013, "ST2067-20:2013:6.1.2.1.8/PictureEssenceCodingRsiz", E, &[("trackfile/picture/codestream/patch/SIZ", "patch:0:4000"), ("trackfile/picture/item/JPEG2000SubDescriptor/Rsiz", "hex:4000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.1.8/PictureEssenceCodingRsiz", E, &[("trackfile/picture/codestream/patch/SIZ", "patch:0:4000"), ("trackfile/picture/item/JPEG2000SubDescriptor/Rsiz", "hex:4000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2/J2KRequired", E, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b34040101010401020101020000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.3.1/ComponentDepth", E, &[("trackfile/picture/item/descriptor/ComponentDepth", "remove")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.3.2/HorizontalSubsampling", E, &[("trackfile/picture/item/descriptor/HorizontalSubsampling", "u32:4")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.3.1/VerticalSubsampling", E, &[("trackfile/picture/item/descriptor/VerticalSubsampling", "u32:2")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.3.1/ColorSiting", E, &[("trackfile/picture/item/descriptor/ColorSiting", "u8:3")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.3.1/ReversedByteOrder", E, &[("trackfile/picture/item/descriptor/ReversedByteOrder", "u8:1")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.3.1/PaddingBits", E, &[("trackfile/picture/item/descriptor/PaddingBits", "u16:1")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.3.1/AlphaSampleDepth", E, &[("trackfile/picture/item/descriptor/AlphaSampleDepth", "u32:8")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.3.1/RefLevelMissing", E, &[("trackfile/picture/item/descriptor/BlackRefLevel", "remove")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.3.3/BlackRefLevel", E, &[("trackfile/picture/item/descriptor/BlackRefLevel", "u32:0")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.3.3/WhiteRefLevel", E, &[("trackfile/picture/item/descriptor/WhiteRefLevel", "u32:1000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.3.3/ColorRange", E, &[("trackfile/picture/item/descriptor/ColorRange", "u32:1000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.4.1/CodingStyle", E, &[("trackfile/picture/item/JPEG2000SubDescriptor/CodingStyleDefault", "remove")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.4.1/J2CLayout", E, &[("trackfile/picture/item/JPEG2000SubDescriptor/J2CLayout", "remove")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.4.2/J2CLayoutValue", E, &[("trackfile/picture/item/JPEG2000SubDescriptor/J2CLayout", "hex:52084708420800000000000000000000")]),
    // ST 2067-20 on the Track File itself: its wrapping (ST 422), File
    // Descriptor class and sub-descriptor, and its codestreams' SIZ.
    on(APP2_2016, "ST2067-20:2016:6.1.2/WrappingNotP1", E, &[("trackfile/picture/item/descriptor/ContainerFormat", "hex:060e2b340401010d0d010301020c0100"), ("trackfile/picture/essence_containers", "urn:smpte:ul:060e2b34.0401010d.0d010301.020c0100"), ("trackfile/picture/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010d0d010301020c0100")]),
    on(APP2_2013, "ST2067-20:2013:6.1.2/WrappingNotP1", E, &[("trackfile/picture/item/descriptor/ContainerFormat", "hex:060e2b340401010d0d010301020c0100"), ("trackfile/picture/essence_containers", "urn:smpte:ul:060e2b34.0401010d.0d010301.020c0100"), ("trackfile/picture/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010d0d010301020c0100")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2/PictureElementNumber", E, &[("trackfile/picture/essence_key", "060e2b34.01020101.0d010301.15010881"), ("trackfile/picture/item/TimelineTrack#1/EssenceTrackNumber", "u32:352389249")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2/DescriptorNotCdciOrRgba", E, &[("trackfile/picture/descriptor_class", "PictureDescriptor")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptorMissing", E, &[("trackfile/picture/item/descriptor/SubDescriptors", "refs:"), ("trackfile/picture/remove_set", "JPEG2000SubDescriptor")]),
    on(APP2_2016, "ST2067-20:2016:5.1.3.9/Sampling444", E, &[("trackfile/picture/item/descriptor/HorizontalSubsampling", "u32:1")]),
    on(APP2_2016, "ST2067-20:2016:5.1.3.9/Sampling422", E, &[("trackfile/picture/codestream/patch/SIZ", "patch:36:090101090101090101"), ("trackfile/picture/item/JPEG2000SubDescriptor/PictureComponentSizing", "hex:0000000300000003090101090101090101")]),
    on(APP2_2016, "ST2067-20:2016:5.1.4.2/ComponentOrder", E, &[("trackfile/picture/codestream/patch/SIZ", "patch:36:090201090101090201"), ("trackfile/picture/item/JPEG2000SubDescriptor/PictureComponentSizing", "hex:0000000300000003090201090101090201")]),
    on(APP2_2016_RGB, "ST2067-20:2016:6.1.2/RgbaDescriptorSubsampled", E, &[("trackfile/picture/codestream/patch/SIZ", "patch:36:090101090201090201"), ("trackfile/picture/item/JPEG2000SubDescriptor/PictureComponentSizing", "hex:0000000300000003090101090201090201")]),
    // The package rebuilt at 25 frames per second, the picture interlaced
    // (two fields a frame), the second field of the first frame 539 lines
    // high, the first 540.
    on(APP2_2016, "ST2067-20:2016:5.1.3.3/InterlacedLinesOdd", E, &[("trackfile/picture/layout", "interlaced"), ("trackfile/picture/rate", "25/1"), ("trackfile/audio/rate", "25/1"), ("trackfile/timed-text/rate", "25/1"), ("trackfile/picture/codestream#1/patch/SIZ", "patch:6:0000021b")]),
    // The same package, its interlaced picture labelled "P1" everywhere.
    on(APP2_2016, "ST2067-20:2016:6.1.2/WrappingNotI1", E, &[("trackfile/picture/layout", "interlaced"), ("trackfile/picture/rate", "25/1"), ("trackfile/audio/rate", "25/1"), ("trackfile/timed-text/rate", "25/1"), ("trackfile/picture/item/descriptor/ContainerFormat", "hex:060e2b340401010d0d010301020c0600"), ("trackfile/picture/essence_containers", "urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600"), ("trackfile/picture/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010d0d010301020c0600")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptor", W, &[("trackfile/picture/item/descriptor/SubDescriptors", "refs:")]),
    // A UHD frame: no column of Table 2.
    on(APP2_2016, "ST2067-20:2016:5.1.2/ImageCharacteristics", E, &[("trackfile/picture/item/descriptor/StoredWidth", "u32:3840"), ("trackfile/picture/item/descriptor/StoredHeight", "u32:2160"), ("trackfile/picture/item/descriptor/SampledWidth", "u32:3840"), ("trackfile/picture/item/descriptor/SampledHeight", "u32:2160"), ("trackfile/picture/item/descriptor/DisplayWidth", "u32:3840"), ("trackfile/picture/item/descriptor/DisplayHeight", "u32:2160"), ("trackfile/picture/item/JPEG2000SubDescriptor/Xsiz", "u32:3840"), ("trackfile/picture/item/JPEG2000SubDescriptor/Ysiz", "u32:2160"), ("trackfile/picture/item/JPEG2000SubDescriptor/XTsiz", "u32:3840"), ("trackfile/picture/item/JPEG2000SubDescriptor/YTsiz", "u32:2160"), ("trackfile/picture/codestream/patch/SIZ", "patch:2:00000f0000000870"), ("trackfile/picture/codestream/patch/SIZ", "patch:18:00000f0000000870")]),
    on(APP2_2016_RGB, "ST2067-20:2016:6.1.2.2.1/ComponentMaxRef", E, &[("trackfile/picture/item/descriptor/ComponentMaxRef", "remove")]),
    on(APP2_2016_RGB, "ST2067-20:2016:6.1.2.2.1/ComponentMinRef", E, &[("trackfile/picture/item/descriptor/ComponentMinRef", "remove")]),
    on(APP2_2016_RGB, "ST2067-20:2016:6.1.2.2.2/ComponentRefValues", E, &[("trackfile/picture/item/descriptor/ComponentMaxRef", "u32:1000")]),
    on(APP2_2016_RGB, "ST2067-20:2016:6.1.2.2.1/AlphaMaxRef", E, &[("trackfile/picture/item/descriptor/AlphaMaxRef", "u32:1")]),
    on(APP2_2016_RGB, "ST2067-20:2016:6.1.2.2.1/AlphaMinRef", E, &[("trackfile/picture/item/descriptor/AlphaMinRef", "u32:1")]),
    on(APP2_2016_RGB, "ST2067-20:2016:6.1.2.2.1/ScanningDirection", E, &[("trackfile/picture/item/descriptor/ScanningDirection", "u8:1")]),
    on(APP2_2016_RGB, "ST2067-20:2016:6.1.2.2.1/Palette", E, &[("trackfile/picture/item/descriptor/Palette", "hex:00000000")]),
    on(APP2_2016_RGB, "ST2067-20:2016:6.1.2.2.1/PaletteLayout", E, &[("trackfile/picture/item/descriptor/PaletteLayout", "hex:00000000000000000000000000000000")]),
    // ── ST 2067-21 (App #2E): 2020 descriptor items, 2023 and 2026 ──
    m("ST2067-21:2020:6.2.1/ImageAlignmentOffset", E, &[("trackfile/picture/item/descriptor/ImageAlignmentFactor", "u32:1")]),
    m("ST2067-21:2020:6.2.1/RequiredPictureCompression", E, &[("trackfile/picture/item/descriptor/PictureCompression", "remove")]),
    m("ST2067-21:2020:6.1.1/RequiredFrameLayout", E, &[("trackfile/picture/item/descriptor/FrameLayout", "remove")]),
    m("ST2067-21:2020:6.1.1/RequiredStoredWidth", E, &[("trackfile/picture/item/descriptor/StoredWidth", "remove")]),
    m("ST2067-21:2020:6.1.1/RequiredStoredHeight", E, &[("trackfile/picture/item/descriptor/StoredHeight", "remove")]),
    m("ST2067-21:2020:6.2.5/PictureEssenceCoding", E, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b34040101070401020203010100")]),
    m("ST2067-21:2020:6.2.5/J2KRequired", E, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b34040101010401020101020000")]),
    // The label, the codestream's Rsiz and the sub-descriptor's Rsiz name
    // one profile (else PictureEssenceCodingRsiz or
    // CodestreamSubDescriptorMismatch fires): an 8k IMF profile, which the
    // 2020 table does not list; a 4k IMF profile at HD, outside the 4k
    // column; HT-J2K, which 2020 does not list. Mainlevel 3 Sublevel 1, as
    // Mainlevel 1 allows less than the 149.3 MSamples/s of the picture
    // (OperatingLevelSamplingRate).
    m("ST2067-21:2020:5.5.2/J2KProfileNotAllowed", W, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b340401010d0401020203010407"), ("trackfile/picture/codestream/patch/SIZ", "patch:0:0613"), ("trackfile/picture/item/JPEG2000SubDescriptor/Rsiz", "hex:0613")]),
    m("ST2067-21:2020:5.5.2/J2K4KResolution", W, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b340401010d0401020203010307"), ("trackfile/picture/codestream/patch/SIZ", "patch:0:0513"), ("trackfile/picture/item/JPEG2000SubDescriptor/Rsiz", "hex:0513")]),
    // A 1920x1600 picture (rebuilt: descriptor and codestream) labelled 2k
    // IMF Mainlevel 6 Sublevel 3, taller than the 2k column; and a 1920x2200
    // one labelled Broadcast Contribution Single Tile Level 5, taller than
    // its column (both in the R'G'B' 1..4096 x 1..3112 image column).
    m("ST2067-21:2020:5.5.2/J2K2KResolution", W, &[("trackfile/picture/height", "1600"), ("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b340401010d0401020203010212"), ("trackfile/picture/codestream/patch/SIZ", "patch:0:0436"), ("trackfile/picture/item/JPEG2000SubDescriptor/Rsiz", "hex:0436")]),
    m("ST2067-21:2020:5.5.2/J2KBcpResolution", W, &[("trackfile/picture/height", "2200"), ("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b340401010d0401020203010115"), ("trackfile/picture/codestream/patch/SIZ", "patch:0:0105"), ("trackfile/picture/item/JPEG2000SubDescriptor/Rsiz", "hex:0105")]),
    m("ST2067-21:2020:5.5.2/J2KHtNotAllowed", W, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b340401010d0401020203010801"), ("trackfile/picture/codestream/patch/SIZ", "patch:0:4000"), ("trackfile/picture/item/JPEG2000SubDescriptor/Rsiz", "hex:4000")]),
    m("ST2067-21:2020:6.5.1/CodingStyle", E, &[("trackfile/picture/item/JPEG2000SubDescriptor/CodingStyleDefault", "remove")]),
    m("ST2067-21:2020:6.5.1/J2CLayout", E, &[("trackfile/picture/item/JPEG2000SubDescriptor/J2CLayout", "remove")]),
    m("ST2067-21:2020:6.5.1/Jpeg2000SubDescriptor", W, &[("trackfile/picture/item/descriptor/SubDescriptors", "refs:")]),
    // COLOR.6 with mastering display items; the CPL copy lists two primaries.
    on(APP2E_2023, "ST2067-21:2023:6.2.1/DisplayF2OffsetProgressive", W, &[("trackfile/picture/item/descriptor/DisplayF2Offset", "hex:00000000")]),
    on(APP2E_2023_HT, "ST2067-21:2023:6.5.1/J2KExtendedCapabilities", E, &[("trackfile/picture/item/JPEG2000SubDescriptor/J2KExtendedCapabilities", "remove")]),
    // Two quality layers.
    on(APP2E_2023_HT, "ST2067-21:2023:I/HtCodestreamConstraints", E, &[("trackfile/picture/item/JPEG2000SubDescriptor/CodingStyleDefault", "patch:2:0002"), ("trackfile/picture/codestream/patch/COD", "patch:2:0002")]),
    // An 8k IMF profile (label, codestream and sub-descriptor) at HD.
    on(APP2E_2026, "ST2067-21:2026:6.5.2/J2K8KResolution", W, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b340401010d0401020203010407"), ("trackfile/picture/codestream/patch/SIZ", "patch:0:0613"), ("trackfile/picture/item/JPEG2000SubDescriptor/Rsiz", "hex:0613")]),
    // Ccap15: HTIRV, MAGB_P 31 (B 74).
    on(APP2E_2026_HT, "ST2067-21:2026:H/HtIrvParameterBMax", E, &[("trackfile/picture/item/JPEG2000SubDescriptor/J2KExtendedCapabilities", "hex:000200000000000100000002003f"), ("trackfile/picture/codestream/patch/CAP", "patch:4:003f")]),
    // Ccap15: HTIRV, MAGB_P 7 (B 15), above 14 for 12 bits with the colour transform.
    on(APP2E_2026_HT, "ST2067-21:2026:H/HtIrvParameterBRecommended", W, &[("trackfile/picture/item/JPEG2000SubDescriptor/J2KExtendedCapabilities", "hex:0002000000000001000000020027"), ("trackfile/picture/codestream/patch/CAP", "patch:4:0027")]),
    // ── The JPEG 2000 codestream of each frame ──
    // Bytes after the EOC marker of each frame's codestream.
    m("ST2067-21:2020:5.5.1/FrameNotOneCodestream", E, &[("trackfile/picture/codestream/trailing", "hex:ff4fffd9")]),
    on(APP2_2013, "ST2067-20:2013:5.1.4.1/FrameNotOneCodestream", E, &[("trackfile/picture/codestream/trailing", "hex:ff4fffd9")]),
    // Every frame is read, not only the first: the same breaks in the
    // third frame only (the first two are as they were).
    m("ST2067-21:2020:5.5.1/FrameNotOneCodestream", E, &[("trackfile/picture/codestream#2/trailing", "hex:ff4fffd9")]).named("frame-not-one-codestream-third-frame"),
    on(APP2_2013, "ST2067-20:2013:5.1.4.1/FrameNotOneCodestream", E, &[("trackfile/picture/codestream#2/trailing", "hex:ff4fffd9")]).named("frame-not-one-codestream-third-frame"),
    on(APP2E_2023_HT, "ST2067-21:2023:I/HtTlmMissing", E, &[("trackfile/picture/codestream#2/TLM", "remove")]).named("ht-tlm-missing-third-frame"),
    on(APP2E_2026_HT, "ST2067-21:2026:H/HtPpmPresent", E, &[("trackfile/picture/codestream#1/PPM", "add:hex:0000000000")]).named("ht-ppm-present-second-frame"),
    // The sub-descriptor's QuantizationDefault gives another first step size.
    m("ST2067-21:2020:6.1.1/CodestreamSubDescriptorMismatch", E, &[("trackfile/picture/item/JPEG2000SubDescriptor/QuantizationDefault", "patch:1:0000")]),
    on(APP2_2016, "ST2067-20:2016:6.1.2/CodestreamSubDescriptorMismatch", E, &[("trackfile/picture/item/JPEG2000SubDescriptor/QuantizationDefault", "patch:1:0000")]),
    // 12-bit components (codestream and sub-descriptor); ComponentDepth 10.
    on(APP2E_2020_YCC, "ST2067-21:2020:6.4.1/ComponentDepthValue", E, &[("trackfile/picture/codestream/patch/SIZ", "patch:36:0b01010b02010b0201"), ("trackfile/picture/item/JPEG2000SubDescriptor/PictureComponentSizing", "hex:00000003000000030b01010b02010b0201")]),
    on(APP2_2013, "ST2067-20:2013:6.1.2.3.1/ComponentDepthValue", E, &[("trackfile/picture/codestream/patch/SIZ", "patch:36:0b01010b02010b0201"), ("trackfile/picture/item/JPEG2000SubDescriptor/PictureComponentSizing", "hex:00000003000000030b01010b02010b0201")]),
    on(APP2E_2023_HT, "ST2067-21:2023:I/HtTlmMissing", E, &[("trackfile/picture/codestream/TLM", "remove")]),
    // The IMF profiles require a TLM marker segment (ITU-T T.800 Table A.51).
    m("ST2067-21:2020:5.5.2/CodestreamProfileConstraints", E, &[("trackfile/picture/codestream/TLM", "remove")]),
    // The operating levels (ITU-T T.800 Tables A.53, A.54): label,
    // codestream and sub-descriptor name 2k IMF Mainlevel 1 Sublevel 1
    // (Rsiz 0411h, label 03010203), at most 65 MSamples/s, for 1920x1080
    // 4:4:4 at 24 frames per second (149.3 MSamples/s); and Mainlevel 3
    // Sublevel 1 (Rsiz 0413h, label 03010207), at most 200 Mbit/s or
    // 1 041 666 bytes a frame at 24 frames per second, with a second frame
    // of 1 100 000 bytes of tile data.
    m("ST2067-21:2020:5.5.2/OperatingLevelSamplingRate", E, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b340401010d0401020203010203"), ("trackfile/picture/codestream/patch/SIZ", "patch:0:0411"), ("trackfile/picture/item/JPEG2000SubDescriptor/Rsiz", "hex:0411")]),
    m("ST2067-21:2020:5.5.2/OperatingLevelBitRate", E, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b340401010d0401020203010207"), ("trackfile/picture/codestream/patch/SIZ", "patch:0:0413"), ("trackfile/picture/item/JPEG2000SubDescriptor/Rsiz", "hex:0413"), ("trackfile/picture/codestream#1/tile_data", "1100000")]),
    // Interlaced: the second field of the first frame 539 lines high, the
    // first 540: a frame of 1079 lines.
    on(APP2E_2020_YCC_I25, "ST2067-21:2020:5.2.2.4/InterlacedLinesOdd", E, &[("trackfile/picture/codestream#1/patch/SIZ", "patch:6:0000021b")]),
    // The label names Sublevel 2 (03010211) for a codestream of Mainlevel 6
    // Sublevel 3 (Rsiz 0436h).
    m("ST2067-21:2020:6.2.5/PictureEssenceCodingRsiz", E, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b340401010d0401020203010211")]),
    // A progression order change: RPCL for the first layer, resolutions 0 to 2.
    on(APP2E_2023_HT, "ST2067-21:2023:I/HtPocPresent", E, &[("trackfile/picture/codestream/POC", "add:hex:00000001030302")]),
    on(APP2E_2026_HT, "ST2067-21:2026:H/HtPpmPresent", E, &[("trackfile/picture/codestream/PPM", "add:hex:0000000000")]),
    // RPCL with 5 levels in one tile-part instead of 6.
    on(APP2E_2026_HT, "ST2067-21:2026:H/HtTileParts", E, &[("trackfile/picture/codestream/tile_parts", "one")]),
    // 10 bits, colour transform: Table I.3 gives B 11 (MAGB_P 3); 4 gives B 12, 2 gives B 10.
    on(APP2E_2023_HT, "ST2067-21:2023:I/HtParameterBAboveTable", E, &[("trackfile/picture/codestream/patch/CAP", "patch:4:0024"), ("trackfile/picture/item/JPEG2000SubDescriptor/J2KExtendedCapabilities", "hex:0002000000000001000000020024")]),
    on(APP2E_2023_HT, "ST2067-21:2023:I/HtParameterBBelowTable", W, &[("trackfile/picture/codestream/patch/CAP", "patch:4:0022"), ("trackfile/picture/item/JPEG2000SubDescriptor/J2KExtendedCapabilities", "hex:0002000000000001000000020022")]),
    // ── ST 2067-21:2020, Y'C'BC'R picture descriptor ──
    // The image rebuilt 4096x2160 (descriptor and codestream, 4k IMF
    // profile): wider than the 4:2:2 Y'C'BC'R columns (1..3840); only the
    // R'G'B' columns reach 4096.
    on(APP2E_2020_YCC, "ST2067-21:2020:5.2/Resolution", E, &[("trackfile/picture/width", "4096"), ("trackfile/picture/height", "2160")]),
    // The picture rebuilt at 48 frames per second, a rate no column lists.
    on(APP2E_2020_PICTURE_ONLY, "ST2067-21:2020:5.2/FrameRate", E, &[("trackfile/picture/rate", "48/1")]),
    // Both eyes rebuilt interlaced (ST 422 I1, two 1920x540 fields a
    // frame): the interlaced column but for stereoscopy.
    on(APP2E_2020_YCC_STEREO, "ST2067-21:2020:5.2/StereoscopicInterlaced", E, &[("trackfile/picture/layout", "interlaced"), ("trackfile/picture2/layout", "interlaced")]),
    // A progressive picture labelled "FU" (frame-wrapped, interlace
    // undefined) in the File Descriptor, the partition packs and the
    // Preface: ST 422:2014 §5.3 labels progressive frames "P1".
    m("ST2067-21:2020:6.1.1/WrappingNotP1", E, &[("trackfile/picture/item/descriptor/ContainerFormat", "hex:060e2b340401010d0d010301020c0100"), ("trackfile/picture/essence_containers", "urn:smpte:ul:060e2b34.0401010d.0d010301.020c0100"), ("trackfile/picture/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010d0d010301020c0100")]),
    // An interlaced picture (two field elements a frame) labelled "P1"
    // everywhere.
    on(APP2E_2020_YCC_I25, "ST2067-21:2020:6.1.1/WrappingNotI1", E, &[("trackfile/picture/item/descriptor/ContainerFormat", "hex:060e2b340401010d0d010301020c0600"), ("trackfile/picture/essence_containers", "urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600"), ("trackfile/picture/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010d0d010301020c0600")]),
    // The Track File's File Descriptor written as a Generic Picture
    // Essence Descriptor, its items and JPEG 2000 sub-descriptor kept.
    m("ST2067-21:2020:6.1.1/DescriptorNotCdciOrRgba", E, &[("trackfile/picture/descriptor_class", "PictureDescriptor")]),
    // The Track File's sub-descriptor removed; the CPL's copy of the
    // descriptor, being a copy, has none either (see COMPANIONS).
    m("ST2067-21:2020:6.5.1/Jpeg2000SubDescriptorMissing", E, &[("trackfile/picture/item/descriptor/SubDescriptors", "refs:"), ("trackfile/picture/remove_set", "JPEG2000SubDescriptor")]),
    // 4:4:4 described (HorizontalSubsampling 1) over 4:2:2 components.
    on(APP2E_2020_YCC, "ST2067-21:2020:5.2.2.8/Sampling444", E, &[("trackfile/picture/item/descriptor/HorizontalSubsampling", "u32:1")]),
    // 4:2:2 described over components all sampled at every pixel, the
    // sub-descriptor carrying the codestream's values.
    on(APP2E_2020_YCC, "ST2067-21:2020:5.2.2.8/Sampling422", E, &[("trackfile/picture/codestream/patch/SIZ", "patch:36:090101090101090101"), ("trackfile/picture/item/JPEG2000SubDescriptor/PictureComponentSizing", "hex:0000000300000003090101090101090101")]),
    // 4:2:2 with the full-resolution component second (see COMPANIONS).
    on(APP2E_2020_YCC, "ST2067-21:2020:5.5.3/ComponentOrder", E, &[("trackfile/picture/codestream/patch/SIZ", "patch:36:090201090101090201"), ("trackfile/picture/item/JPEG2000SubDescriptor/PictureComponentSizing", "hex:0000000300000003090201090101090201")]),
    // An RGBA picture whose codestream halves the second and third
    // components horizontally.
    m("ST2067-21:2020:6.1.1/RgbaDescriptorSubsampled", E, &[("trackfile/picture/codestream/patch/SIZ", "patch:36:090101090201090201"), ("trackfile/picture/item/JPEG2000SubDescriptor/PictureComponentSizing", "hex:0000000300000003090101090201090201")]),
    // Every picture element numbered 81h (key byte 16), the Track Number
    // of the essence track following it.
    m("ST2067-21:2020:6.1.1/PictureElementNumber", E, &[("trackfile/picture/essence_key", "060e2b34.01020101.0d010301.15010881"), ("trackfile/picture/item/TimelineTrack#1/EssenceTrackNumber", "u32:352389249")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.2.1/CodingEquationsMissing", E, &[("trackfile/picture/item/descriptor/CodingEquations", "remove")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.2.3/CodingEquationsUnknown", E, &[("trackfile/picture/item/descriptor/CodingEquations", "hex:060e2b340401010104010101027f0000")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.4.3/BlackRefLevel", E, &[("trackfile/picture/item/descriptor/BlackRefLevel", "u32:0")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.4.3/WhiteRefLevel", E, &[("trackfile/picture/item/descriptor/WhiteRefLevel", "u32:1000")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.4.3/ColorRange", E, &[("trackfile/picture/item/descriptor/ColorRange", "u32:1000")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.4.1/RefLevelMissing", E, &[("trackfile/picture/item/descriptor/BlackRefLevel", "remove")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.4.1/ColorSiting", E, &[("trackfile/picture/item/descriptor/ColorSiting", "u8:3")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.4.2/HorizontalSubsampling", E, &[("trackfile/picture/item/descriptor/HorizontalSubsampling", "u32:4")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.4.1/VerticalSubsampling", E, &[("trackfile/picture/item/descriptor/VerticalSubsampling", "u32:2")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.4.1/PaddingBits", E, &[("trackfile/picture/item/descriptor/PaddingBits", "u16:1")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.4.1/ReversedByteOrder", E, &[("trackfile/picture/item/descriptor/ReversedByteOrder", "u8:1")]),
    on(APP2E_2020_YCC, "ST2067-21:2020:6.4.1/AlphaSampleDepth", E, &[("trackfile/picture/item/descriptor/AlphaSampleDepth", "u32:8")]),
    // ── ST 2067-100:2014 (Output Profile List) ──
    on(APP2E_2020_OPL, "ST2067-100:2014:5.2.9/DuplicateAlias", E, &[("opl/0/Alias", "duplicate")]),
    // The audio macro takes the name of the scale macro: no Handle names it.
    on(APP2E_2020_OPL, "ST2067-100:2014:5.2.10/DuplicateMacroName", E, &[("opl/0/Name#4", "text:scale")]),
    on(APP2E_2020_OPL, "ST2067-100:2014:5.2.11/SignerWithoutSignature", E, &[("opl/0/MacroList", "insert-after:\n  <Signer><ds:KeyName xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\">imferno</ds:KeyName></Signer>")]),
    on(APP2E_2020_OPL, "ST2067-100:2014:5.2.12/SignatureWithoutSigner", E, &[("opl/0/MacroList", "insert-after:\n  <ds:Signature xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\"><ds:SignedInfo><ds:CanonicalizationMethod Algorithm=\"http://www.w3.org/TR/2001/REC-xml-c14n-20010315\"/><ds:SignatureMethod Algorithm=\"http://www.w3.org/2001/04/xmldsig-more#rsa-sha256\"/><ds:Reference URI=\"\"><ds:DigestMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#sha256\"/><ds:DigestValue>AAAA</ds:DigestValue></ds:Reference></ds:SignedInfo><ds:SignatureValue>AAAA</ds:SignatureValue></ds:Signature>")]),
    // The crop takes the output of the encoder, listed after it.
    on(APP2E_2020_OPL, "ST2067-100:2014:7/MacroOrder", E, &[("opl/0/Handle#1", "text:macros/encode/outputs/images")]),
    on(APP2E_2020_OPL, "ST2067-100:2014:8.1/HandleNotRelativePath", E, &[("opl/0/Handle#0", "text:urn:imferno:picture")]),
    on(APP2E_2020_OPL, "ST2067-100:2014:8.2/HandleUnresolved", E, &[("opl/0/Handle#0", "text:macros/missing/outputs/images")]),
    on(APP2E_2020_OPL, "ST2067-100:2014:B/PresetNotAlone", E, &[("opl/0/Macro#4", "insert-after:\n    <Macro xsi:type=\"PresetMacroType\">\n      <Name>preset</Name>\n      <Preset>urn:imferno:preset:preset</Preset>\n    </Macro>")]),
    // ── ST 2067-101:2014 (image macros) ──
    // The macro schema reports the same fault: its missing element (and,
    // for the decoder, the element after it as unexpected) or its value.
    on(APP2E_2020_OPL, "ST2067-101:2014:7.1/PixelDecoderStructure", E, &[("opl/0/InputImageSequence", "remove")])
        .with(&["ST2067-101:2014:7.1/PixelDecoderTypeElementMissing", "ST2067-101:2014:7.1/PixelDecoderTypeUnexpectedElement"]),
    on(APP2E_2020_OPL, "ST2067-101:2014:8.1/PixelEncoderStructure", E, &[("opl/0/ColorEncoding", "remove")])
        .with(&["ST2067-101:2014:8.1/PixelEncoderOutputImageSequenceElementMissing"]),
    on(APP2E_2020_OPL, "ST2067-101:2014:9.1/ImageCropStructure", E, &[("opl/0/ReferenceRectangle", "text:Diagonal")])
        .with(&["ST2067-101:2014:9.1/ImageCropInputImageSequenceValueInvalid"]),
    on(APP2E_2020_OPL, "ST2067-101:2014:10.1/ImageScaleStructure", E, &[("opl/0/Width", "text:0")])
        .with(&["ST2067-101:2014:10.1/ImageScaleOutputImageSequenceValueInvalid"]),
    on(APP2E_2020_OPL, "ST2067-101:2014:8.1.2.2/ColorEncodingUnknown", E, &[("opl/0/ColorEncoding", "text:http://www.smpte-ra.org/schemas/2067-102/2014#REC709-RGB-11")]),
    // A FillColor without an xsi:type names no scheme. (A type the
    // ST 2067-102 schema does not declare would be a schema error too.)
    on(APP2E_2020_OPL, "ST2067-101:2014:9.2.4.3/FillColorUnknown", E, &[
        ("opl/0/FillColor", "remove"),
        ("opl/0/Padding", "insert-after:\n        <crop:FillColor>0 0 0</crop:FillColor>"),
    ]),
    // ── ST 2067-102 (pixel color schemes) ──
    // The schema of the scheme reports the value too.
    on(APP2E_2020_OPL, "ST2067-102:2014:4.2/PixelValueOutOfRange", E, &[("opl/0/FillColor", "text:0 0 1024")])
        .with(&["ST2067-102:2014:4.1/REC709RGB10ColorEncodingTypeValueInvalid"]),
    // The crop follows ST 2067-101:2018, so its FillColor type of the 2017
    // namespace is one of ST 2067-102:2022, where xvYCC is deprecated.
    on(APP2E_2020_OPL, "ST2067-102:2022:10/DeprecatedColorScheme", W, &[
        ("opl/0/Macro#1", "attr:xmlns:crop=http://www.smpte-ra.org/ns/2067-101/2018/crop-macro"),
        ("opl/0/Macro#1", "attr:xmlns:cs=http://www.smpte-ra.org/schemas/2067-102/2017"),
        ("opl/0/FillColor", "attr:xsi:type=cs:xvYCC-YCbCr-10-ColorEncodingType"),
    ]),
    // ── ST 2067-103:2021 (audio routing; the MCA Tag Symbol Handles leave the
    // edition open, and the newest is applied) ──
    on(APP2E_2020_OPL, "ST2067-103:2021:6.2/AudioRoutingStructure", E, &[("opl/0/Gain", "text:99")])
        .with(&["ST2067-103:2021:6.2/InputEntityTypeValueInvalid"]),
    on(APP2E_2020_OPL, "ST2067-103:2021:6.2.1/DuplicateOutputChannelHandle", E, &[("opl/0/OutputAudioChannel", "duplicate")]),
    on(APP2E_2020_OPL, "ST2067-103:2021:6.3.3/DuplicateInputEntityHandle", E, &[("opl/0/InputEntity", "duplicate")]),
    // ── ST 2067-9:2018 (Sidecar Composition Map) ──
    // A second sidecar asset: the picture Track File, which the CPL plays.
    on(APP2E_2020_SCM, "ST2067-9:2018:5/SidecarAssetReferencedByVirtualTrack", E, &[
        ("scm/0/SidecarAsset", "duplicate"),
        ("scm/0/Id#2", "text:urn:uuid:f8dc3d52-0066-459b-8100-cfae2b8219a0"),
    ]),
    on(APP2E_2020_SCM, "ST2067-9:2018:7.2.3/DuplicateAssetId", E, &[("scm/0/SidecarAsset", "duplicate")]),
    on(APP2E_2020_SCM, "ST2067-9:2018:7.2.4/SignerWithoutSignature", E, &[("scm/0/SidecarAssetList", "insert-after:\n  <Signer><ds:KeyName xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\">imferno</ds:KeyName></Signer>")]),
    on(APP2E_2020_SCM, "ST2067-9:2018:8/SidecarAssetNotFound", E, &[
        ("scm/0/SidecarAsset", "duplicate"),
        ("scm/0/Id#2", "text:urn:uuid:5d1e3c0a-7b2f-4e6a-9c4d-2a8b1f0e6d73"),
    ]),
    on(APP2E_2020_SCM, "ST2067-9:2018:7.3.1.1/CplNotFound", W, &[("scm/0/CPLId", "text:urn:uuid:5d1e3c0a-7b2f-4e6a-9c4d-2a8b1f0e6d73")]),
    on(APP2E_2020_SCM, "ST2067-9:2018:7.3.1.1/DuplicateCplId", E, &[("scm/0/CPLId", "duplicate")]),
    // ── ST 429-8:2007 (2013 Packing List) ──
    // The OPL's own Id is not the Id the Packing List lists it under.
    on(APP2_2013_OPL, "ST429-8:2007:6.1/AssetIdNotFromAsset", E, &[("opl/0/Id", "text:urn:uuid:5d1e3c0a-7b2f-4e6a-9c4d-2a8b1f0e6d73")]),
    // ── ST 2067-202:2023 (ISXD) ──
    on(APP2E_2020_ISXD, "ST2067-202:2023:9.2/NamespaceUriMissing", E, &[("trackfile/isxd/item/descriptor/060e2b34.01010105.0e090400.00000000", "remove")]),
    on(APP2E_2020_ISXD, "ST2067-202:2023:9.3/DataEssenceCodingMissing", E, &[("trackfile/isxd/item/descriptor/DataEssenceCoding", "remove")]),
    on(APP2E_2020_ISXD, "ST2067-202:2023:9.3/DataEssenceCodingInvalid", E, &[("trackfile/isxd/item/descriptor/DataEssenceCoding", "hex:060e2b340401010d0403030100000000")]),
    on(APP2E_2020_ISXD, "ST2067-202:2023:9.1/EssenceContainerInvalid", E, &[("cpl/0/ContainerFormat#3", "text:urn:smpte:ul:060e2b34.0401010a.0d010301.02130101")]),
    on(APP2E_2020_ISXD, "ST2067-202:2023:7.1/ContainerConstraintsSubDescriptorMissing", E, &[
        ("trackfile/isxd/remove_set", "ContainerConstraintsSubDescriptor"),
        ("trackfile/isxd/item/descriptor/SubDescriptors", "remove"),
    ]),
    // The File Package track gives the Track Number of the new key
    // (ST 377-1 §9.5.7).
    on(APP2E_2020_ISXD, "ST2067-202:2023:8.1/DataElementKeyInvalid", E, &[("trackfile/isxd/essence_key", "060e2b34.01020101.0d010301.17010b01"), ("trackfile/isxd/item/TimelineTrack#1/EssenceTrackNumber", "u32:385944321")]),
    on(APP2E_2020_ISXD, "ST2067-202:2023:7.4/DataItemNotSingleElement", E, &[("trackfile/isxd/essence_key", "060e2b34.01020105.0e090502.01020101")]),
    on(APP2E_2020_ISXD, "ST2067-202:2023:5.3/DocumentNotXml", E, &[("trackfile/isxd/essence", "replace:</Frame>=>")]),
    on(APP2E_2020_ISXD, "ST2067-202:2023:5.3/DocumentRootNotIdentical", E, &[
        ("trackfile/isxd/essence", "replace:<Frame =><Other "),
        ("trackfile/isxd/essence", "replace:</Frame>=></Other>"),
    ]),
    on(APP2E_2020_ISXD, "ST2067-202:2023:8.3/DocumentNamespaceMismatch", E, &[("trackfile/isxd/item/descriptor/060e2b34.01010105.0e090400.00000000", "hex:75726e3a696d6665726e6f3a6f74686572")]),
    on(APP2E_2020_ISXD, "ST2067-202:2023:6/EditRateMismatch", E, &[
        ("cpl/0/EditRate#4", "text:48 1"),
        ("cpl/0/IntrinsicDuration#3", "text:6"),
        ("cpl/0/SourceDuration#3", "text:6"),
    ]),
    on(APP2E_2020_ISXD, "ST2067-2:2020:6.8/EssenceDescriptorContainerFormatMissing", E, &[("cpl/0/ContainerFormat#3", "remove")]),
    // ── ST 2067-201 (IAB): 2026 under ST 2067-2:2020, 2019 under 2016 ──
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/CodecForbidden", E, &[("trackfile/iab/item/descriptor/Codec", "hex:060e2b340401010d0403030100000000")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/ElectrospatialFormulationInvalid", E, &[("trackfile/iab/item/descriptor/ElectrospatialFormulation", "u8:1")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/QuantizationBitsMissing", E, &[("trackfile/iab/item/descriptor/QuantizationBits", "remove")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/QuantizationBitsInvalid", E, &[("trackfile/iab/item/descriptor/QuantizationBits", "u32:16")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/ContainerFormatMissing", E, &[("cpl/0/ContainerFormat#3", "remove")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/EssenceContainerInvalid", E, &[("cpl/0/ContainerFormat#3", "text:urn:smpte:ul:060e2b34.0401010a.0d010301.02130101")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/AudioSamplingRateMissing", E, &[("trackfile/iab/item/descriptor/AudioSampleRate", "remove")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/AudioSamplingRateInvalid", E, &[("trackfile/iab/item/descriptor/AudioSampleRate", "rational:44100/1")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/SoundCompressionMissing", E, &[("trackfile/iab/item/descriptor/SoundCompression", "remove")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/SoundCompressionInvalid", E, &[("trackfile/iab/item/descriptor/SoundCompression", "hex:060e2b340401010d0403030100000000")]),
    // The IA frame headers: the descriptor says 24 fps, 48 kHz and 24 bits.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/SampleRateNotBitstreamFrameRate", E, &[("trackfile/iab/iab_frame/frame_rate", "u8:1")]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.9/SampleRateNotBitstreamFrameRate", E, &[("trackfile/iab/iab_frame/frame_rate", "u8:1")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/AudioSamplingRateNotBitstream", E, &[("trackfile/iab/iab_frame/sample_rate", "u8:1")]),
    // A first frame of another bit depth than 24 is not 24 bits either
    // (see COMPANIONS).
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/QuantizationBitsNotBitstream", E, &[("trackfile/iab/iab_frame/bit_depth", "u8:2")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.1/BitstreamCharacteristicsChange", E, &[("trackfile/iab/iab_frame#2/frame_rate", "u8:1")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.2/BitstreamBitDepthNot24", E, &[("trackfile/iab/iab_frame/bit_depth", "u8:0")]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.9/ChannelCountNotZero", E, &[("trackfile/iab/item/descriptor/ChannelCount", "u32:2")]),
    // The IAB Essence Descriptor inside a Multiple Descriptor (see
    // COMPANIONS). Under 2019, where the 2026 notice on IAB Channel
    // SubDescriptors, which reads the CPL's top-level descriptor, is absent.
    on(APP2E_2016_IAB, "ST2067-201:2019:5.9/DescriptorNotSingle", E, &[("trackfile/iab/multiple_descriptor", "true")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.2/SubDescriptorMissing", E, &[
        ("trackfile/iab/remove_set", "IABSoundfieldLabelSubDescriptor"),
        ("trackfile/iab/item/descriptor/SubDescriptors", "remove"),
    ]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.4/MCATagSymbolMissing", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCATagSymbol", "remove")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.4/MCATagSymbolInvalid", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCATagSymbol", "hex:004900410058")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.3/MCATagNameMissing", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCATagName", "remove")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.4/MCATagNameInvalid", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCATagName", "hex:004900410058")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.4/MCALabelDictionaryIDMissing", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCALabelDictionaryID", "remove")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.4/MCALabelDictionaryIDInvalid", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCALabelDictionaryID", "hex:060e2b340401010d0302010100000000")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.2/SubDescriptorDuplicate", E, &[("trackfile/iab/add_sub_descriptor", "IABSoundfieldLabelSubDescriptor from IABSoundfieldLabelSubDescriptor")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.2/ForbiddenMCASubDescriptor", E, &[("trackfile/iab/add_sub_descriptor", "AudioChannelLabelSubDescriptor from IABSoundfieldLabelSubDescriptor")]),
    // An IAB Track File at 16 fps, two of its frames played: as long as
    // the three frames of picture at 24 fps, but not a multiple of 24.
    on(APP2E_2020_IAB, "ST2067-201:2026:6.2.1/EditRateNotIntegerMultiple", E, &[
        ("cpl/0/EditRate#4", "text:16 1"),
        ("cpl/0/SourceDuration#3", "text:2"),
        ("trackfile/iab/item/TimelineTrack/EditRate", "rational:16/1"),
        ("trackfile/iab/item/descriptor/SampleRate", "rational:16/1"),
        ("trackfile/iab/index_edit_rate", "16/1"),
    ]),

    on(APP2E_2020_IAB, "ST2067-201:2026:C.2/MCAChannelIDForbidden", E,
 &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCAChannelID", "u32:1")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.2/ConformsToSpecificationsMissing", E, &[("trackfile/iab/item/Preface/ConformsToSpecifications", "remove")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.2/ConformsToSpecificationsInvalid", E, &[("trackfile/iab/item/Preface/ConformsToSpecifications", "hex:0000000200000010060e2b340401010d0101020102000000060e2b340401010d0101020102000000")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.4/EssenceTrackNotSound", E, &[("trackfile/iab/item/Sequence/ComponentDataDefinition", "hex:060e2b34040101010103020203000000")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.4/EssenceTrackEditRateNotSampleRate", E, &[
        ("trackfile/iab/item/TimelineTrack/EditRate", "rational:48/1"),
        ("trackfile/iab/index_edit_rate", "48/1"),
    ]),
    // The File Package track gives the Track Number of the new key
    // (ST 377-1 §9.5.7).
    on(APP2E_2020_IAB, "ST2067-201:2026:5.5/EssenceElementInvalid", E, &[("trackfile/iab/essence_key", "060e2b34.01020101.0d010301.16010101"), ("trackfile/iab/item/TimelineTrack#1/EssenceTrackNumber", "u32:369164545")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.7.1/IndexEditRateMismatch", E, &[("trackfile/iab/index_edit_rate", "25/1")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.7.2/IndexStreamOffsetWithoutKL", E, &[("trackfile/iab/index_offsets", "shift:-24")]),
    // Edit unit 2 and later indexed at their frames, without the key and
    // length; edit unit 1 with them.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.7.2/IndexStreamOffsetWithoutKL", E, &[("trackfile/iab/index_offsets#1", "shift:-24")]).named("index-stream-offset-without-kl-later"),
    // One IA frame more than the Essence Track's Duration.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.4/EditUnitNotOneFrame", E, &[("trackfile/iab/essence_element/0", "append:hex:0100000000020000000708060110000009")]),
    // Edit unit 2 and later indexed 3 bytes into their frames.
    on(APP2E_2016_IAB, "ST2067-201:2019:5.4/EditUnitNotOneFrame", E, &[("trackfile/iab/index_offsets#1", "shift:3")]),
    // Bytes after the last IA frame that are no frame.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.3/BitstreamFrameInvalid", E, &[("trackfile/iab/essence_element/0", "append:hex:00ff00000000")]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.3/BitstreamFrameInvalid", E, &[("trackfile/iab/essence_element/0", "append:hex:00ff00000000")]),
    // PCM audio in every IA frame, and a DLC element in frame 2.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.2/AudioDataNotPCM", E, &[("trackfile/iab/iab_frame/insert", "pcm:1"), ("trackfile/iab/iab_frame#1/insert", "dlc:2")]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.6.1/AudioDataNotPCM", E, &[("trackfile/iab/iab_frame/insert", "pcm:1"), ("trackfile/iab/iab_frame#1/insert", "dlc:2")]),
    // A bed in IA frame 1 only.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.3.2/BedCountChanges", E, &[("trackfile/iab/iab_frame#0/insert", "bed:1")]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.6.2.1/BedCountChanges", E, &[("trackfile/iab/iab_frame#0/insert", "bed:1")]),
    // A bed in every IA frame, with MetaID 2 in frame 2 and 1 in the others.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.3.2/BedMetaIDNotMatched", E, &[
        ("trackfile/iab/iab_frame/insert", "bed:1"),
        ("trackfile/iab/iab_frame#1/remove", "bed:1"),
        ("trackfile/iab/iab_frame#1/insert", "bed:2"),
    ]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.6.2.1/BedMetaIDNotMatched", E, &[
        ("trackfile/iab/iab_frame/insert", "bed:1"),
        ("trackfile/iab/iab_frame#1/remove", "bed:1"),
        ("trackfile/iab/iab_frame#1/insert", "bed:2"),
    ]),
    // IABMaxObjectCount 1 (ST 2067-201:2026 Table 3), two objects in IA
    // frame 1.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.8.2/MaxObjectCountExceeded", E, &[
        ("trackfile/iab/item/descriptor/060e2b34.0101010e.0402030c.05000000", "u16:1"),
        ("trackfile/iab/iab_frame#0/insert", "object:1"),
        ("trackfile/iab/iab_frame#0/insert", "object:2"),
    ]),
    // A bed in every IA frame, conditional (Always Use) in frame 2 only.
    // (2026: no channels, which would want IAB Channel SubDescriptors.)
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.3.2/BedFieldsDiffer", E, &[
        ("trackfile/iab/iab_frame/insert", "bed:1"),
        ("trackfile/iab/iab_frame#1/remove", "bed:1"),
        ("trackfile/iab/iab_frame#1/insert", "bed:1,use_case=0xff"),
    ]),
    // Two channels in every IA frame, one in frame 2.
    on(APP2E_2016_IAB, "ST2067-201:2019:5.6.2.1/BedFieldsDiffer", E, &[
        ("trackfile/iab/iab_frame/insert", "bed:1,channels=1+2"),
        ("trackfile/iab/iab_frame#1/remove", "bed:1"),
        ("trackfile/iab/iab_frame#1/insert", "bed:1,channels=1"),
    ]),
    // An object described as dialog in every IA frame, as music in frame 2.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.3.5/ObjectFieldsDiffer", E, &[
        ("trackfile/iab/iab_frame/insert", "object:1,ad=2"),
        ("trackfile/iab/iab_frame#1/remove", "object:1"),
        ("trackfile/iab/iab_frame#1/insert", "object:1,ad=4"),
    ]),
    // A bed holding another bed, not conditional.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.3.2/DefinitionChildUsed", E, &[("trackfile/iab/iab_frame/insert", "bed:1,child=bed:2")]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.6.2.1/DefinitionChildUsed", E, &[("trackfile/iab/iab_frame/insert", "bed:1,child=bed:2")]),
    // A bed holding a conditional bed with UseCase Always Use.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.3.2/DefinitionChildPresent", W, &[("trackfile/iab/iab_frame/insert", "bed:1,child=bed:2@0xff")]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.6.2.1/DefinitionChildPresent", W, &[("trackfile/iab/iab_frame/insert", "bed:1,child=bed:2@0xff")]),
    // A bed holding a BedRemap.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.3.3/BedRemapPresent", E, &[("trackfile/iab/iab_frame/insert", "bed:1,child=remap:2")]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.6.2.2/BedRemapPresent", E, &[("trackfile/iab/iab_frame/insert", "bed:1,child=remap:2")]),
    // A bed conditional with UseCase 01h (5.1).
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.3.4/ConditionalNotAlwaysUse", E, &[("trackfile/iab/iab_frame/insert", "bed:1,use_case=1")]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.6.2.3/ConditionalNotAlwaysUse", E, &[("trackfile/iab/iab_frame/insert", "bed:1,use_case=1")]),
    // A bed conditional with UseCase 40h, a code ST 2098-2 Table 1 does
    // not list: a decoder ignores it.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.3.4/ConditionalUseCaseUnlisted", W, &[("trackfile/iab/iab_frame/insert", "bed:1,use_case=0x40")]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.6.2.3/ConditionalUseCaseUnlisted", W, &[("trackfile/iab/iab_frame/insert", "bed:1,use_case=0x40")]),
    // A bed holding a conditional bed with UseCase 40h: never activated,
    // so only Warnings, and the nested bed is conditional with a code
    // Table 1 does not list too.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.6.3.2/DefinitionChildPresent", W, &[("trackfile/iab/iab_frame/insert", "bed:1,child=bed:2@0x40")])
        .named("definition-child-present-unlisted-use-case")
        .with(&["ST2067-201:2026:5.6.3.4/ConditionalUseCaseUnlisted"]),
    on(APP2E_2016_IAB, "ST2067-201:2019:5.6.2.1/DefinitionChildPresent", W, &[("trackfile/iab/iab_frame/insert", "bed:1,child=bed:2@0x40")])
        .named("definition-child-present-unlisted-use-case")
        .with(&["ST2067-201:2019:5.6.2.3/ConditionalUseCaseUnlisted"]),
    // A two-channel bed in every IA frame, no IAB Channel SubDescriptor.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.2/IabChannelSubDescriptorsNotPerChannel", W, &[("trackfile/iab/iab_frame/insert", "bed:1,channels=1+2")]),
    // IABMaxObjectCount 2, no object in any IA frame.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.8.2/MaxObjectCountAboveFrames", W, &[("trackfile/iab/item/descriptor/060e2b34.0101010e.0402030c.05000000", "u16:2")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.9/ReferenceItemMissing", W, &[("trackfile/iab/item/descriptor/ReferenceImageEditRate", "remove")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.3/SoundfieldLabelItemMissing", W, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCATitle", "remove")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.3/MCAContentInvalid", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCAContent", "hex:005100510051")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.3/MCAUseClassInvalid", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCAUseClass", "hex:0051005100510051")]),
    // PRM with ICMP: ST 377-41:2023 Table 4 allows FCMP or SMPL.
    on(APP2E_2020_IAB, "ST2067-201:2026:5.10.3/MCAUseClassNotForContent", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCAUseClass", "hex:00490043004d0050")]),
    on(APP2E_2020_IAB, "ST2067-201:2026:B/ConformsToSpecificationsRepeated", E, &[("trackfile/iab/item/Preface/ConformsToSpecifications", "repeat")]),
    // ST 377-4:2021 (cited by ST 2067-201:2026 §5.10.1) on the IAB
    // Soundfield Label, with the CPL's descriptor naming ST 2067-201:2026
    // (IAB_2026). "REEL" and "ORIGINAL" are ST 377-41:2023 symbols.
    on(APP2E_2020_IAB, "ST377-4:2021:6.3.12/MCAPartitionNumberKindUnpaired", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCAPartitionKind", "hex:005200450045004c"), IAB_2026]),
    // The same under an assumed ST 2067-201:2026 (no IAB_2026): the file
    // is checked against what the assumed edition cites, ST 377-4:2021.
    on(APP2E_2020_IAB, "ST377-4:2021:6.3.12/MCAPartitionNumberKindUnpaired", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCAPartitionKind", "hex:005200450045004c")]).named("mca-partition-number-kind-unpaired-iab-assumed"),
    on(APP2E_2020_IAB, "ST377-4:2021:6.3.15/MCAContentWithoutUseClass", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCAUseClass", "remove"), IAB_2026]),
    on(APP2E_2020_IAB, "ST377-4:2021:6.3.16/MCAUseClassWithoutContent", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCAContent", "remove"), IAB_2026]),
    on(APP2E_2020_IAB, "ST377-4:2021:6.3.19/SpokenLanguageAttributeWithoutLanguage", E, &[
        ("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/RFC5646SpokenLanguage", "remove"),
        ("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCASpokenLanguageAttribute", "hex:4f524947494e414c"),
        IAB_2026,
    ]),
    on(APP2E_2020_IAB, "ST377-4:2021:6.3.20/AdditionalSpokenLanguagesWithoutLanguage", E, &[
        ("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/RFC5646SpokenLanguage", "remove"),
        ("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/RFC5646AdditionalSpokenLanguages", "hex:6672"),
        IAB_2026,
    ]),
    // "fr en_US": the second entry is not an RFC 5646 tag.
    on(APP2E_2020_IAB, "ST377-4:2021:6.3.20/AdditionalSpokenLanguagesSyntax", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/RFC5646AdditionalSpokenLanguages", "hex:667220656e5f5553"), IAB_2026]),
    on(APP2E_2020_IAB, "ST377-4:2021:6.3.21/AdditionalLanguageAttributesWithoutLanguages", E, &[("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCAAdditionalLanguageAttributes", "hex:4f524947494e414c"), IAB_2026]),
    // "fr de" with one attribute.
    on(APP2E_2020_IAB, "ST377-4:2021:6.3.21/AdditionalLanguageAttributesCount", W, &[
        ("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/RFC5646AdditionalSpokenLanguages", "hex:6672206465"),
        ("trackfile/iab/item/IABSoundfieldLabelSubDescriptor/MCAAdditionalLanguageAttributes", "hex:4f524947494e414c"),
        IAB_2026,
    ]),
    on(APP2E_2020_IAB, "ST2067-201:2026:6.2.1/ResourceEditRateNotSampleRate", E, &[
        ("cpl/0/EditRate#4", "text:48 1"),
        ("cpl/0/IntrinsicDuration#3", "text:6"),
        ("cpl/0/SourceDuration#3", "text:6"),
    ]),
    // ── ST 2067-203:2023 (MGA S-ADM) ──
    // The last frame of the track played from a second Resource that is a
    // MarkerResourceType.
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.2/SequenceResourceNotTrackFile", E, &[
        ("cpl/0/Resource#3", "duplicate"),
        ("cpl/0/Id#16", "text:urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c6e"),
        ("cpl/0/SourceDuration#3", "text:2"),
        ("cpl/0/EntryPoint#4", "text:2"),
        ("cpl/0/SourceDuration#4", "text:1"),
        ("cpl/0/Resource#4", "attr:xsi:type=MarkerResourceType"),
        ("cpl/0/SourceEncoding#4", "remove"),
        ("cpl/0/TrackFileId#4", "remove"),
    ]),
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetMissing", E, &[("cpl/0/MGASADMVirtualTrackParameterSet", "remove")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetDuplicate", E, &[
        ("cpl/0/MGASADMVirtualTrackParameterSet", "duplicate"),
        ("cpl/0/Id#7", "text:urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c61"),
    ]),
    // A second S-ADM Virtual Track playing the same Track File, and a
    // parameter set for it with the Id of the first one's.
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.4.2/VirtualTrackParameterSetIdDuplicate", E, &[
        ("cpl/0/MGASADMSignalSequence", "duplicate"),
        ("cpl/0/Id#16", "text:urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c62"),
        ("cpl/0/Id#17", "text:urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c63"),
        ("cpl/0/TrackId#5", "text:urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c64"),
        ("cpl/0/MGASADMVirtualTrackParameterSet", "duplicate"),
        ("cpl/0/TrackId#1", "text:urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c64"),
        ("cpl/0/ResourceId#1", "text:urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c63"),
    ]),
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.4.3/VirtualTrackParameterSetOrphaned", E, &[
        ("cpl/0/MGASADMVirtualTrackParameterSet", "duplicate"),
        ("cpl/0/Id#7", "text:urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c65"),
        ("cpl/0/TrackId#1", "text:urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c66"),
    ]),
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.1/MGASADMVirtualTrackParameterSetValueInvalid", E, &[("cpl/0/Id#6", "text:parameter-set-1")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.4.4/OperationalModeUnknown", E, &[("cpl/0/MGASADMOperationalMode", "text:http://www.smpte-ra.org/ns/2067-203/2022#Operational-Mode-B")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:7.1/OperationalModeNotRecognized", W, &[("cpl/0/MGASADMOperationalMode", "text:urn:imferno:operational-mode-x")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.4.5/SoundfieldGroupSelectorDuplicate", E, &[("cpl/0/MGASADMSoundfieldGroupSelector", "duplicate")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.5.2/SoundfieldGroupSelectorResourceIdOrphaned", E, &[("cpl/0/ResourceId", "text:urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c67")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.4.5/SoundfieldGroupLinkIdDuplicate", E, &[("cpl/0/MGASoundfieldGroupLinkID", "duplicate")]),
    // The second Track File of the S-ADM track at 48 fps (its two frames
    // as long as one at 24).
    on(APP2E_2020_SADM2, "ST2067-203:2023:6.3.3/EditRateNotHomogeneous", E, &[
        ("trackfile/sadm2/rate", "48/1"),
        ("trackfile/sadm2/frames", "2"),
    ]),
    // The S-ADM Track File at 16 fps, two frames: as long as the three
    // frames of picture at 24 fps, but not a multiple of 24.
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.2/EditRateNotMultipleOfMainImage", E, &[
        ("trackfile/sadm/rate", "16/1"),
        ("trackfile/sadm/frames", "2"),
    ]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.5.1/TrackFileAudioSampleRate", E, &[("trackfile/sadm/item/descriptor/AudioSampleRate", "rational:44100/1")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.5.1/TrackFileQuantizationBits", E, &[("trackfile/sadm/item/descriptor/QuantizationBits", "u32:16")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.5.1/TrackFileSoundCompression", E, &[("trackfile/sadm/item/descriptor/SoundCompression", "hex:060e2b340401010d0403030100000000")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.5.1/TrackFileReferenceItemMissing", W, &[("trackfile/sadm/item/descriptor/ReferenceImageEditRate", "remove")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.5.1/TrackFileElectrospatialFormulation", E, &[("trackfile/sadm/item/descriptor/ElectrospatialFormulation", "u8:1")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.2/IndexTableRandomAccess", E, &[("trackfile/sadm/index_flags", "u8:0")]),
    // The essence container labels of frame-wrapped MGA.
    on(APP2E_2020_SADM, "ST2067-203:2023:5.4/TrackFileNotClipWrapped", E, &[
        ("trackfile/sadm/item/descriptor/ContainerFormat", "hex:060e2b340401010d0d01030102250100"),
        ("trackfile/sadm/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010d0d01030102250100"),
        ("trackfile/sadm/essence_containers", "060e2b34.0401010d.0d010301.02250100"),
    ]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.1/ContainerConstraintsSubDescriptorMissing", E, &[
        ("trackfile/sadm/remove_set", "ContainerConstraintsSubDescriptor"),
        ("trackfile/sadm/item/descriptor/SubDescriptors", "refs:MGAAudioMetadataSubDescriptor#0,SADMAudioMetadataSubDescriptor#0,MGASoundfieldGroupLabelSubDescriptor#0"),
    ]),
    // A second S-ADM section, with its own S-ADM Audio Metadata
    // SubDescriptor.
    on(APP2E_2020_SADM, "ST2067-203:2023:4.2/SADMSectionCount", E, &[
        ("trackfile/sadm/add_sub_descriptor", "MGAAudioMetadataSubDescriptor from MGAAudioMetadataSubDescriptor"),
        ("trackfile/sadm/add_sub_descriptor", "SADMAudioMetadataSubDescriptor from SADMAudioMetadataSubDescriptor"),
    ]),
    on(APP2E_2020_SADM, "ST2067-203:2023:4.2/SADMSectionIdentifier", E, &[("trackfile/sadm/item/MGAAudioMetadataSubDescriptor/MGAAudioMetadataIdentifier", "u8:3")]),
    // The label no longer names the section, which would otherwise be a
    // supplemental one it may not describe.
    on(APP2E_2020_SADM, "ST2067-203:2023:4.2/SADMSectionNotFirst", E, &[
        ("trackfile/sadm/item/MGAAudioMetadataSubDescriptor/MGAAudioMetadataIndex", "u8:2"),
        ("trackfile/sadm/item/MGASoundfieldGroupLabelSubDescriptor/MGAMetadataSectionLinkID", "remove"),
    ]),
    // A supplemental section (index 2) of an Audio Metadata Pack, without
    // the S-ADM payload UL.
    on(APP2E_2020_SADM, "ST2067-203:2023:4.2/AudioMetadataPackUsed", E, &[
        ("trackfile/sadm/add_sub_descriptor", "MGAAudioMetadataSubDescriptor from MGAAudioMetadataSubDescriptor"),
        ("trackfile/sadm/item/MGAAudioMetadataSubDescriptor#1/MGALinkID", "hex:6a0c3b1e2f4d4a8b9c1e0d2f3a4b5c68"),
        ("trackfile/sadm/item/MGAAudioMetadataSubDescriptor#1/MGAAudioMetadataIndex", "u8:2"),
        ("trackfile/sadm/item/MGAAudioMetadataSubDescriptor#1/MGAAudioMetadataIdentifier", "u8:1"),
        ("trackfile/sadm/item/MGAAudioMetadataSubDescriptor#1/MGAAudioMetadataPayloadULArray", "hex:0000000000000010"),
    ]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.1/SADMSubDescriptorMismatch", E, &[("trackfile/sadm/item/SADMAudioMetadataSubDescriptor/SADMMetadataSectionLinkID", "hex:6a0c3b1e2f4d4a8b9c1e0d2f3a4b5c69")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.5.2/SADMProfileLevelULBatchMissing", W, &[("trackfile/sadm/item/SADMAudioMetadataSubDescriptor/SADMProfileLevelULBatch", "remove")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.6.1/ForbiddenMCASubDescriptor", E, &[("trackfile/sadm/add_sub_descriptor", "AudioChannelLabelSubDescriptor")]),
    // A supplemental section (index 2) without the S-ADM payload UL, and
    // the label of the soundfield linked to it.
    on(APP2E_2020_SADM, "ST2067-203:2023:5.6.1/SoundfieldGroupLabelForSupplementalSection", E, &[
        ("trackfile/sadm/add_sub_descriptor", "MGAAudioMetadataSubDescriptor from MGAAudioMetadataSubDescriptor"),
        ("trackfile/sadm/item/MGAAudioMetadataSubDescriptor#1/MGALinkID", "hex:6a0c3b1e2f4d4a8b9c1e0d2f3a4b5c6a"),
        ("trackfile/sadm/item/MGAAudioMetadataSubDescriptor#1/MGAAudioMetadataIndex", "u8:2"),
        ("trackfile/sadm/item/MGAAudioMetadataSubDescriptor#1/MGAAudioMetadataPayloadULArray", "hex:0000000000000010"),
        ("trackfile/sadm/item/MGASoundfieldGroupLabelSubDescriptor/MGAMetadataSectionLinkID", "hex:6a0c3b1e2f4d4a8b9c1e0d2f3a4b5c6a"),
    ]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.6.2/SoundfieldGroupLabelValue", E, &[("trackfile/sadm/item/MGASoundfieldGroupLabelSubDescriptor/MCATagSymbol", "hex:004d00470041")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.6.2/MCATagNameMissing", E, &[("trackfile/sadm/item/MGASoundfieldGroupLabelSubDescriptor/MCATagName", "remove")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.6.2/MCAChannelIDPresent", E, &[("trackfile/sadm/item/MGASoundfieldGroupLabelSubDescriptor/MCAChannelID", "u32:1")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:5.6.2/SoundfieldGroupLabelItemMissing", W, &[("trackfile/sadm/item/MGASoundfieldGroupLabelSubDescriptor/MCAContent", "remove")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.2/ResourceEditRateNotTrackFile", E, &[
        ("cpl/0/EditRate#4", "text:48 1"),
        ("cpl/0/IntrinsicDuration#3", "text:6"),
        ("cpl/0/SourceDuration#3", "text:6"),
    ]),
    on(APP2E_2020_SADM2, "ST2067-203:2023:6.3.3/AudioSampleRateNotHomogeneous", E, &[("trackfile/sadm2/item/descriptor/AudioSampleRate", "rational:96000/1")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:6.3.5.3/SoundfieldGroupLinkIdNotInTrackFile", E, &[("cpl/0/MGASoundfieldGroupLinkID", "text:urn:uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c6b")]),
    on(APP2E_2020_SADM, "ST2067-203:2023:7.2.2/OperationalModeALabelItems", E, &[("trackfile/sadm/item/MGASoundfieldGroupLabelSubDescriptor/ADMAudioProgrammeID", "remove")]),
    // ── ST 2067-204:2026-05 (ADM audio) ──
    // The last frame of the track played from a second Resource that is a
    // MarkerResourceType.
    on(APP2E_2026_ADM, "ST2067-204:2026-05:6.3.2/SequenceResourceNotTrackFile", E, &[
        ("cpl/0/Resource#3", "duplicate"),
        ("cpl/0/Id#16", "text:urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d79"),
        ("cpl/0/SourceDuration#3", "text:4000"),
        ("cpl/0/EntryPoint#4", "text:4000"),
        ("cpl/0/SourceDuration#4", "text:2000"),
        ("cpl/0/Resource#4", "attr:xsi:type=MarkerResourceType"),
        ("cpl/0/SourceEncoding#4", "remove"),
        ("cpl/0/TrackFileId#4", "remove"),
    ]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:6.3.4.1/VirtualTrackParameterSetMissing", E, &[("cpl/0/ADMAudioVirtualTrackParameterSet", "remove")]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:6.3.4.1/VirtualTrackParameterSetDuplicate", E, &[
        ("cpl/0/ADMAudioVirtualTrackParameterSet", "duplicate"),
        ("cpl/0/Id#7", "text:urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d71"),
    ]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:6.3.4.2/VirtualTrackParameterSetIdDuplicate", E, &[
        ("cpl/0/ADMAudioSequence", "duplicate"),
        ("cpl/0/Id#16", "text:urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d72"),
        ("cpl/0/Id#17", "text:urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d73"),
        ("cpl/0/TrackId#5", "text:urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d74"),
        ("cpl/0/ADMAudioVirtualTrackParameterSet", "duplicate"),
        ("cpl/0/TrackId#1", "text:urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d74"),
    ]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:6.3.4.3/VirtualTrackParameterSetOrphaned", E, &[
        ("cpl/0/ADMAudioVirtualTrackParameterSet", "duplicate"),
        ("cpl/0/Id#7", "text:urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d75"),
        ("cpl/0/TrackId#1", "text:urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d76"),
    ]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:6.3.1/ADMAudioVirtualTrackParameterSetValueInvalid", E, &[("cpl/0/Id#6", "text:parameter-set-1")]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:6.3.4.4/OperationalModeUnknown", E, &[("cpl/0/ADMOperationalMode", "text:http://www.smpte-ra.org/ns/2067-204/2022#Operational-Mode-B")]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:7.1/OperationalModeNotRecognized", W, &[("cpl/0/ADMOperationalMode", "text:urn:imferno:operational-mode-x")]),
    // A selector of an ADM soundfield group of the Resource (the label it
    // names is in the ST 2131 SubDescriptors imferno does not read).
    on(APP2E_2026_ADM, "ST2067-204:2026-05:6.3.4.5/SoundfieldGroupSelectorDuplicate", E, &[
        ("cpl/0/ADMOperationalMode", "insert-after:<adm:ADMSoundfieldGroupSelector><adm:ResourceId>urn:uuid:00000000-0000-4000-8000-000000000000</adm:ResourceId><adm:ADMSoundfieldGroupLinkID>urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d77</adm:ADMSoundfieldGroupLinkID></adm:ADMSoundfieldGroupSelector>"),
        ("cpl/0/ResourceId", "text-of:Id#15"),
        ("cpl/0/ADMSoundfieldGroupSelector", "duplicate"),
    ]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:6.3.5.2/SoundfieldGroupSelectorResourceIdOrphaned", E, &[("cpl/0/ADMOperationalMode", "insert-after:<adm:ADMSoundfieldGroupSelector><adm:ResourceId>urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d78</adm:ResourceId><adm:ADMSoundfieldGroupLinkID>urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d77</adm:ADMSoundfieldGroupLinkID></adm:ADMSoundfieldGroupSelector>")]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:6.3.4.5/SoundfieldGroupLinkIdDuplicate", E, &[
        ("cpl/0/ADMOperationalMode", "insert-after:<adm:ADMSoundfieldGroupSelector><adm:ResourceId>urn:uuid:00000000-0000-4000-8000-000000000000</adm:ResourceId><adm:ADMSoundfieldGroupLinkID>urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d77</adm:ADMSoundfieldGroupLinkID></adm:ADMSoundfieldGroupSelector>"),
        ("cpl/0/ResourceId", "text-of:Id#15"),
        ("cpl/0/ADMSoundfieldGroupLinkID", "duplicate"),
    ]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:5.1/TrackFileChannelAssignment", E, &[("trackfile/adm/item/descriptor/ChannelAssignment", "hex:060e2b340401010d0402021005020000")]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:5.4.1/ForbiddenMCASubDescriptor", E, &[("trackfile/adm/add_sub_descriptor", "AudioChannelLabelSubDescriptor")]),
    on(APP2E_2026_ADM, "ST2067-204:2026-05:6.3.2/ResourceEditRateNotTrackFile", E, &[
        ("cpl/0/EditRate#4", "text:96000 1"),
        ("cpl/0/IntrinsicDuration#3", "text:12000"),
        ("cpl/0/SourceDuration#3", "text:12000"),
    ]),
    // ── Signed documents (TEST-ONLY keys and certificates, see crate::sign) ──
    // ST 2067-2:2020 §6.9 and ST 2067-3:2020 §6.1.17/§6.1.18 on a signed CPL.
    on(APP2E_2020_SIGNED_CPL, "ST2067-2:2020:6.9/SignatureNotEnveloped", E, &[("cpl/0/KeyInfo", "insert-after:<ds:Object/>")]),
    on(APP2E_2020_SIGNED_CPL, "ST2067-2:2020:6.9/SignatureDigestMethod", E, &[("cpl/0/DigestMethod", "attr:Algorithm=http://www.w3.org/2000/09/xmldsig#sha1")]),
    on(APP2E_2020_SIGNED_CPL, "ST2067-2:2020:6.9/SignatureTransform", E, &[("cpl/0/Transform", "insert-after:<ds:Transform Algorithm=\"http://www.w3.org/TR/2001/REC-xml-c14n-20010315\"/>")]),
    on(APP2E_2020_SIGNED_CPL, "ST2067-2:2020:6.9/SignatureCanonicalizationMethod", E, &[("cpl/0/CanonicalizationMethod", "attr:Algorithm=http://www.w3.org/TR/2001/REC-xml-c14n-20010315#WithComments")]),
    on(APP2E_2020_SIGNED_CPL, "ST2067-2:2020:6.9/SignatureMethod", E, &[("cpl/0/SignatureMethod", "attr:Algorithm=http://www.w3.org/2000/09/xmldsig#rsa-sha1")]),
    // The signer's X509Data of KeyInfo without its X509IssuerSerial.
    on(APP2E_2020_SIGNED_CPL, "ST2067-2:2020:6.9/SignatureX509Data", E, &[("cpl/0/X509IssuerSerial#1", "remove")]),
    // The root certificate left out of KeyInfo.
    on(APP2E_2020_SIGNED_CPL, "ST2067-2:2020:6.9/SignatureChainIncomplete", E, &[("cpl/0/X509Data#2", "remove")]),
    on(APP2E_2020_SIGNED_CPL, "ST2067-2:2020:6.9/SignatureIssuerSerialMismatch", E, &[("cpl/0/X509SerialNumber#2", "text:12345")]),
    on(APP2E_2020_SIGNED_CPL, "ST2067-2:2020:6.9/SignatureIssuerName", E, &[("cpl/0/X509IssuerName#0", "text:not a name")]),
    // The Signer's issuer name as the builder writes it, with a space
    // after each comma: it still names the root certificate.
    on(APP2E_2020_SIGNED_CPL, "ST2067-2:2020:6.9/SignatureIssuerNameNotStrict", W, &[("cpl/0/X509IssuerName#0", "text:dnQualifier=Uyn/OYHrliKkkluimm/9Lc8G3Zc=, CN=.test-only-root, OU=test-only.imferno, O=test-only.imferno")]),
    // The DigestValue signed as written: the signature verifies, the digest does not.
    on(APP2E_2020_SIGNED_CPL, "ST2067-3:2020:6.1.18/SignatureDigestMismatch", E, &[("cpl/0/DigestValue", "text:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=")]),
    on(APP2E_2020_SIGNED_CPL, "ST2067-3:2020:6.1.18/SignatureValueInvalid", E, &[("cpl/0/SignatureValue", "text:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=")]),
    on(APP2E_2020_SIGNED_CPL, "ST2067-3:2020:6.1.17/SignerNotSigningCertificate", E, &[("cpl/0/X509SerialNumber#0", "text:42")]),
    on(APP2E_2020_SIGNED_CPL, "ST2067-3:2020:6.1.18/SignatureWithoutSigner", E, &[("cpl/0/Signer", "remove")]),
    on(APP2E_2020_SIGNED_CPL, "ST2067-3:2020:6.1.17/SignerX509Data", E, &[("cpl/0/X509IssuerSerial#0", "duplicate")]),
    // ST 429-8:2007 §5.9/§5.10 on a signed Packing List (SHA-1 digest).
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.10/SignatureNotEnveloped", E, &[("pkl/KeyInfo", "insert-after:<ds:Object/>")]),
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.10/SignatureDigestMethod", E, &[("pkl/DigestMethod", "attr:Algorithm=http://www.w3.org/2001/04/xmlenc#sha256")]),
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.10/SignatureTransform", E, &[("pkl/Transform", "insert-after:<ds:Transform Algorithm=\"http://www.w3.org/TR/2001/REC-xml-c14n-20010315\"/>")]),
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.10/SignatureCanonicalizationMethod", E, &[("pkl/CanonicalizationMethod", "attr:Algorithm=http://www.w3.org/TR/2001/REC-xml-c14n-20010315#WithComments")]),
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.10/SignatureMethod", E, &[("pkl/SignatureMethod", "attr:Algorithm=http://www.w3.org/2000/09/xmldsig#rsa-sha1")]),
    // The signer's X509Data of KeyInfo without its X509IssuerSerial.
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.10/SignatureX509Data", E, &[("pkl/X509IssuerSerial#1", "remove")]),
    // The root certificate left out of KeyInfo.
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.10/SignatureChainIncomplete", E, &[("pkl/X509Data#2", "remove")]),
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.10/SignatureIssuerSerialMismatch", E, &[("pkl/X509SerialNumber#2", "text:12345")]),
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.10/SignatureDigestMismatch", E, &[("pkl/DigestValue", "text:AAAAAAAAAAAAAAAAAAAAAAAAAAA=")]),
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.10/SignatureValueInvalid", E, &[("pkl/SignatureValue", "text:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=")]),
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.9/SignerNotSigningCertificate", E, &[("pkl/X509SerialNumber#0", "text:42")]),
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.10/SignatureWithoutSigner", E, &[("pkl/Signer", "remove")]),
    on(APP2E_2020_SIGNED_PKL, "ST429-8:2007:5.9/SignerX509Data", E, &[("pkl/X509IssuerSerial#0", "duplicate")]),
    // ST 2067-9:2018 §7.2.4/§7.2.5 on a signed SCM.
    on(APP2E_2020_SIGNED_SCM, "ST2067-9:2018:7.2.5/SignatureDigestMismatch", E, &[("scm/0/DigestValue", "text:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=")]),
    on(APP2E_2020_SIGNED_SCM, "ST2067-9:2018:7.2.5/SignatureValueInvalid", E, &[("scm/0/SignatureValue", "text:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=")]),
    on(APP2E_2020_SIGNED_SCM, "ST2067-9:2018:7.2.4/SignerNotSigningCertificate", E, &[("scm/0/X509SerialNumber#0", "text:42")]),
    on(APP2E_2020_SIGNED_SCM, "ST2067-9:2018:7.2.5/SignatureWithoutSigner", E, &[("scm/0/Signer", "remove")]),
    on(APP2E_2020_SIGNED_SCM, "ST2067-9:2018:7.2.4/SignerX509Data", E, &[("scm/0/X509IssuerSerial#0", "duplicate")]),
    // ST 430-2:2017 (ST 2067-2:2020 §6.10, §7.3.2): the signer's
    // certificate of the CPL, issued anew by the root with one change.
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:5.2/CertificateNotVersion3", E, &[("cpl/0/cert/signer/version", "u8:1")]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:5.2/CertificateSignatureAlgorithm", E, &[("cpl/0/cert/signer/signature_algorithm", "sha1")]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:5.2/CertificatePublicKey", E, &[("cpl/0/cert/signer/key", "bits:1024")]),
    // A serial number of 10 bytes.
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:5.2/CertificateSerialNumber", E, &[("cpl/0/cert/signer/serial", "hex:0102030405060708090a")]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:5.2/CertificateValidityEncoding", E, &[("cpl/0/cert/signer/not_after_encoding", "generalized")]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:5.2/CertificateRequiredExtensionMissing", E, &[("cpl/0/cert/signer/basic_constraints", "remove")]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:6.2/CertificateUnknownCriticalExtension", W, &[("cpl/0/cert/signer/extension", "unknown-critical")]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:5.2/CertificateBasicConstraints", E, &[("cpl/0/cert/signer/basic_constraints", "leaf-pathlen:1")]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:6.2/CertificateKeyUsage", E, &[("cpl/0/cert/signer/key_usage", "dataEncipherment")]),
    // The signer a CA (keyCertSign only, as a CA has).
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:B/CertificateSigningCertificateIsCa", I, &[
        ("cpl/0/cert/signer/basic_constraints", "ca-pathlen:0"),
        ("cpl/0/cert/signer/key_usage", "keyCertSign"),
    ]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:5.3/CertificateNameAttributes", E, &[("cpl/0/cert/signer/subject/C", "text:NL")]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:5.3.2/CertificateOrganizationNameMismatch", E, &[("cpl/0/cert/signer/subject/O", "text:other.test-only")]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:5.3.4/CertificateCommonNameRoles", E, &[("cpl/0/cert/signer/subject/CN", "text:test-only-signer")]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:5.3.1/CertificateDnQualifier", E, &[("cpl/0/cert/signer/subject/dnQualifier", "text:AAAAAAAAAAAAAAAAAAAAAAAAAAA=")]),
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:6.2/CertificateAuthorityKeyIdentifier", E, &[("cpl/0/cert/signer/authority_key_id", "other")]),
    // Valid after the root's notAfter (2049-12-31).
    on(APP2E_2020_SIGNED_CPL, "ST430-2:2017:6.2/CertificateValidityNotNested", E, &[("cpl/0/cert/signer/not_after", "date:2050-06-01")]),
    // The root of the Packing List's chain (ST 2067-2:2020 §7.3.2: every
    // certificate of the chain) with cRLSign.
    on(APP2E_2020_SIGNED_PKL, "ST430-2:2017:5.2/CertificateCaCrlSign", W, &[("pkl/cert/root/key_usage", "keyCertSign,cRLSign")]),
    // The CPL signed with another key under the serial number and subject
    // name of the Packing List's signer.
    on(APP2E_2020_SIGNED_BOTH, "ST430-2:2017:5.2/CertificateNotUnique", W, &[("cpl/0/cert/signer/key", "other")]),
    // ── Encrypted Track Files (ST 429-6:2006, TEST key, see crate::crypt) ──
    // The partition packs name the plaintext container in place of the
    // encrypted one (reported alone: PlaintextContainerLabelListed is for a
    // batch that lists both); the Preface still the encrypted one.
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:4/EncryptedContainerLabelMissing", E, &[("trackfile/picture/essence_containers", "060e2b34.0401010d.0d010301.020c0600")]),
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:4/FileDescriptorContainerEncrypted", E, &[("trackfile/picture/item/descriptor/ContainerFormat", "hex:060e2b34040101070d010301020b0100")]),
    // The Cryptographic Context names FU as the source container; the File
    // Descriptor keeps P1.
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:4/FileDescriptorContainerNotSource", E, &[("trackfile/picture/item/CryptographicContext/SourceContainerFormat", "hex:060e2b340401010d0d010301020c0100")]),
    // A Cryptographic Key ID of 4 bytes.
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:6.7/CryptographicKeyIdNotUuid", E, &[("trackfile/picture/item/CryptographicContext/CryptographicKeyID", "hex:01020304")]),
    // An empty DescriptiveSchemes batch.
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:5/CryptographicFrameworkLabelMissing", E, &[("trackfile/picture/item/Preface/DescriptiveSchemes", "hex:0000000000000010")]),
    // The Cryptographic Context set removed, and with it the Cryptographic
    // Framework's reference to it (else that reference names a set the
    // file does not have: ST 377-1 StrongReferenceTargetMissing).
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:5/CryptographicContextMissing", E, &[
        ("trackfile/picture/remove_set", "CryptographicContext"),
        ("trackfile/picture/item/CryptographicFramework/CryptographicContextObject", "remove"),
    ]),
    // AES-128 in another mode (byte 13 02h).
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:6.5/CipherAlgorithmNotListed", E, &[("trackfile/picture/item/CryptographicContext/CipherAlgorithm", "hex:060e2b34040101070209020102000000")]),
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:6.6/MicAlgorithmNotListed", E, &[("trackfile/picture/item/CryptographicContext/MICAlgorithm", "hex:060e2b34040101070209020202000000")]),
    // Every triplet links to a context the file does not have.
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:7.3/ContextLinkUnknown", W, &[
        ("trackfile/picture/encryption/context_link#0", "unknown"),
        ("trackfile/picture/encryption/context_link#1", "unknown"),
        ("trackfile/picture/encryption/context_link#2", "unknown"),
    ]),
    // The second triplet names the context by its InstanceID, the others
    // by its Context ID: one context, two links.
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:8.1/TripletContextsDiffer", E, &[("trackfile/picture/encryption/context_link#1", "instance")]),
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:7.4/PlaintextOffsetBeyondSourceLength", E, &[("trackfile/picture/encryption/plaintext_offset", "u64:99999999")]),
    // Frame integrity triplets without their padding block.
    on(APP2E_2020_INTEGRITY, "ST429-6:2006:7.7/EncryptedSourceValueLength", E, &[("trackfile/picture/encryption/padding", "none")]),
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:7.5/SourceKeyNotEssenceElement", W, &[("trackfile/picture/encryption/source_key", "060e2b34.01020101.0f010101.01010100")]),
    // A MIC of 16 bytes.
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:7.8/TripletOptionalItems", E, &[("trackfile/picture/encryption/mic_len", "u64:16")]),
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:7.8/TrackFileIdNotConstant", E, &[("trackfile/picture/encryption/track_file_id#1", "uuid:6a0c3b1e-2f4d-4a8b-9c1e-0d2f3a4b5c6d")]),
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:7.9/SequenceNumberNotIncrementing", E, &[("trackfile/picture/encryption/sequence_number#2", "u64:5")]),
    on(APP2E_2020_ENCRYPTED, "ST429-6:2006:7.9/SequenceNumberFirstNotOne", W, &[
        ("trackfile/picture/encryption/sequence_number#0", "u64:2"),
        ("trackfile/picture/encryption/sequence_number#1", "u64:3"),
        ("trackfile/picture/encryption/sequence_number#2", "u64:4"),
    ]),
    // Frame integrity MICs keyed with the Cipher Key taken as a 128-bit
    // seed key: they verify, but not under the common reading of §7.10.
    on(APP2E_2020_INTEGRITY, "ST429-6:2006:7.10/MicKeyDerivation", W, &[("trackfile/picture/encryption/mic_key", "b128")]),
    on(APP2E_2020_ENCRYPTED, "ST2067-3:2020:6.12.3/KeyIdMissing", E, &[("cpl/0/KeyId", "remove")]),
    // The Cryptographic Framework DM track is static (ST 429-6 §8.2); its
    // Sequence and DM Segment have no Duration (ST 377-1 Annex B).
    on(APP2E_2020_ENCRYPTED, "ST377-1:2011:B.8/StaticTrackComponentDuration", E, &[("trackfile/picture/item/Sequence#2/ComponentLength", "i64:3")]),
    on(APP2E_2020_ENCRYPTED, "ST377-1:2011:B.27/StaticTrackDmComponentDuration", E, &[("trackfile/picture/item/DescriptiveMarker/ComponentLength", "i64:3")]),
    // ── Frame integrity (ST 2067-2:2020 §5.2.4) ──
    on(APP2E_2020_INTEGRITY, "ST2067-2:2020:5.2.4/FrameIntegrityCipherAlgorithm", E, &[("trackfile/picture/item/CryptographicContext/CipherAlgorithm", "hex:060e2b34040101070209020101000000")]),
    on(APP2E_2020_INTEGRITY, "ST2067-2:2020:5.2.4/FrameIntegrityMicAlgorithm", E, &[("trackfile/picture/item/CryptographicContext/MICAlgorithm", "hex:00000000000000000000000000000000")]),
    on(APP2E_2020_INTEGRITY, "ST2067-2:2020:5.2.4/FrameIntegrityKeyId", E, &[("trackfile/picture/item/CryptographicContext/CryptographicKeyID", "hex:6a0c3b1e2f4d4a8b9c1e0d2f3a4b5c6d")]),
    // No Track File ID, Sequence Number and MIC items (each empty).
    on(APP2E_2020_INTEGRITY, "ST2067-2:2020:5.2.4/FrameIntegrityMicMissing", E, &[("trackfile/picture/encryption/integrity_items", "none")]),
    on(APP2E_2020_INTEGRITY, "ST2067-2:2020:5.2.4/FrameIntegrityPlaintextOffset", E, &[("trackfile/picture/encryption/plaintext_offset", "u64:0")]),
    // MICs made with a key that is not derived from the fixed Cipher Key.
    on(APP2E_2020_INTEGRITY, "ST2067-2:2020:5.2.4/FrameIntegrityCipherKey", E, &[("trackfile/picture/encryption/mic_key", "other")]),
    // ── Two Track Files in one Virtual Track ──
    // The second ISXD Track File in namespace urn:imferno:isxd2 (UTF-8),
    // its document too.
    on(APP2E_2020_ISXD2, "ST2067-202:2023:6/NamespaceUriMismatch", E, &[
        ("trackfile/isxd2/item/descriptor/060e2b34.01010105.0e090400.00000000", "hex:75726e3a696d6665726e6f3a6973786432"),
        ("trackfile/isxd2/essence", "replace:urn:imferno:isxd\"=>urn:imferno:isxd2\""),
    ]),
    // The second IAB Track File at 96 kHz, its frames coded so (see
    // COMPANIONS: the CPL's descriptors and the bitstreams both differ).
    on(APP2E_2020_IAB2, "ST2067-201:2026:6.2.2/EssenceNotHomogeneous", E, &[
        ("trackfile/iab2/item/descriptor/AudioSampleRate", "rational:96000/1"),
        ("trackfile/iab2/iab_frame/sample_rate", "u8:1"),
    ]),
    on(APP2E_2020_IAB2, "ST2067-201:2026:6.2.2/BitstreamNotHomogeneous", E, &[
        ("trackfile/iab2/item/descriptor/AudioSampleRate", "rational:96000/1"),
        ("trackfile/iab2/iab_frame/sample_rate", "u8:1"),
    ]),
    // The second picture Track File 1280x720.
    on(APP2E_2020_PICTURE2, "ST2067-21:2020:7.2/HomogeneousImageEssence", E, &[
        ("trackfile/picture2/width", "1280"),
        ("trackfile/picture2/height", "720"),
    ]),
    on(APP2_2016_PICTURE2, "ST2067-20:2016:7.2.1/HomogeneousImageEssence", E, &[
        ("trackfile/picture2/width", "1280"),
        ("trackfile/picture2/height", "720"),
    ]),
    // ── ST 2067-50:2018 and ST 2065-5:2016 (App #5 ACES) ──
    // The File Package track gives the Track Number of the new key
    // (ST 377-1 §9.5.7).
    on(APP5, "ST2065-5:2016:7.1/PictureElementKey", E, &[("trackfile/picture/essence_key", "060e2b34.01020101.0d010301.15011301"), ("trackfile/picture/item/TimelineTrack#1/EssenceTrackNumber", "u32:352391937")]),
    on(APP5, "ST2065-5:2016:6/ImageSizeNotConstant", E, &[("trackfile/picture/essence", "replace:v/1=>v/1/")]),
    on(APP5, "ST2067-50:2018:8.2.1/ImageDescriptorNotRgba", E, &[("trackfile/picture/descriptor_class", "CDCIDescriptor")]),
    // The essence container labels of ACES pictures of no wrapping.
    on(APP5, "ST2067-50:2018:8.2.1/EssenceContainer", E, &[
        ("trackfile/picture/item/descriptor/ContainerFormat", "hex:060e2b340401010d0d01030102190000"),
        ("trackfile/picture/item/Preface/EssenceContainers", "hex:0000000100000010060e2b340401010d0d01030102190000"),
        ("trackfile/picture/essence_containers", "060e2b34.0401010d.0d010301.02190000"),
    ]),
    on(APP5, "ST2067-50:2018:5.2/PictureEssenceCoding", E, &[("trackfile/picture/item/descriptor/PictureCompression", "hex:060e2b340401010d0401020203010112")]),
    on(APP5, "ST2067-50:2018:5.2/TransferCharacteristic", E, &[("trackfile/picture/item/descriptor/TransferCharacteristic", "hex:060e2b34040101010401010101020000")]),
    on(APP5, "ST2067-50:2018:5.2/ColorPrimaries", E, &[("trackfile/picture/item/descriptor/ColorPrimaries", "hex:060e2b34040101060401010103030000")]),
    on(APP5, "ST2067-50:2018:5.2/DescriptorItemNotAllowed", E, &[("trackfile/picture/item/descriptor/DisplayF2Offset", "u32:0")]),
    on(APP5, "ST2067-50:2018:5.2/FrameLayout", E, &[("trackfile/picture/item/descriptor/FrameLayout", "u8:1")]),
    on(APP5, "ST2067-50:2018:5.2/SampledArea", E, &[("trackfile/picture/item/descriptor/SampledXOffset", "u32:8")]),
    on(APP5, "ST2067-50:2018:5.2/VideoLineMap", E, &[("trackfile/picture/item/descriptor/VideoLineMap", "hex:00000002000000040000002a00000000")]),
    on(APP5, "ST2067-50:2018:5.2/ScanningDirection", E, &[("trackfile/picture/item/descriptor/ScanningDirection", "u8:1")]),
    on(APP5, "ST2067-50:2018:5.2/PixelLayout", E, &[("trackfile/picture/item/descriptor/PixelLayout", "hex:52fd47fd42fd00000000000000000000")]),
    on(APP5, "ST2067-50:2018:5.2/ContainerConstraintsSubDescriptorMissing", E, &[
        ("trackfile/picture/remove_set", "ContainerConstraintsSubDescriptor"),
        ("trackfile/picture/item/descriptor/SubDescriptors", "refs:ACESPictureSubDescriptor#0,TargetFrameSubDescriptor#0"),
    ]),
    // The second image Track File of the Main Image track 2048 wide.
    on(APP5_SPLIT, "ST2067-50:2018:9.2/HomogeneousImageEssence", E, &[
        ("trackfile/picture2/item/descriptor/StoredWidth", "u32:2048"),
        ("trackfile/picture2/item/descriptor/DisplayWidth", "u32:2048"),
    ]),
    on(APP5, "ST2067-50:2018:8.2.4.1/MasteringDisplayItems", E, &[("trackfile/picture/item/ACESPictureSubDescriptor/ACESMasteringDisplayMinimumLuminance", "remove")]),
    // 501 Target Frames, each in its own Generic Stream partition.
    on(APP5, "ST2067-50:2018:8.2.1/TargetFrameCount", E, &[("trackfile/picture/target_frames", "501")]),
    on(APP5, "ST2067-50:2018:8.2.5.3/TargetFrameItemsMissing", E, &[("trackfile/picture/item/TargetFrameSubDescriptor/TargetFrameComponentMinRef", "remove")]),
    on(APP5, "ST2067-50:2018:8.2.5.4/TargetFrameAncillaryResourceId", E, &[("trackfile/picture/item/TargetFrameSubDescriptor/TargetFrameAncillaryResourceID", "hex:6a0c3b1e2f4d4a8b9c1e0d2f3a4b5c6c")]),
    on(APP5, "ST2067-50:2018:8.2.5.6/TargetFrameIndex", E, &[("trackfile/picture/item/TargetFrameSubDescriptor/TargetFrameIndex", "u64:3")]),
    on(APP5, "ST2067-50:2018:8.2.5.9/TargetFrameAcesReference", E, &[("trackfile/picture/item/TargetFrameSubDescriptor/ACESPictureSubDescriptorInstanceID", "hex:6a0c3b1e2f4d4a8b9c1e0d2f3a4b5c6d")]),
    on(APP5, "ST2067-50:2018:8.2.5.10/TargetFrameViewingEnvironment", E, &[("trackfile/picture/item/TargetFrameSubDescriptor/TargetFrameViewingEnvironment", "hex:060e2b340401010d0410010101040000")]),
    on(APP5, "ST2067-50:2018:8.2.1/TargetFrameStreamMissing", E, &[("trackfile/picture/item/TargetFrameSubDescriptor/TargetFrameEssenceStreamID", "u32:9")]),
    on(APP5, "ST2067-50:2018:8.2.5.1/TargetFrameSubDescriptorCount", E, &[
        ("trackfile/picture/remove_set", "TargetFrameSubDescriptor"),
        ("trackfile/picture/item/descriptor/SubDescriptors", "refs:ContainerConstraintsSubDescriptor#0,ACESPictureSubDescriptor#0"),
    ]),
    on(APP5, "ST2067-50:2018:7.2/TargetFrameFileFormat", E, &[("trackfile/picture/generic_stream/0", "hex:474946383961010001000000002c00000000010001000002003b")]),
    // A 1x1 PNG of 8-bit samples (otherwise a valid PNG file).
    on(APP5, "ST2067-50:2018:B.2/TargetFramePng", E, &[("trackfile/picture/generic_stream/0", "hex:89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000c4944415478da63606060000000040001c8eaebf90000000049454e44ae426082")]),
    // A 1x1 PNG of 16-bit RGB whose IDAT chunk has a wrong CRC (its last
    // byte flipped).
    on(APP5, "ST2067-50:2018:B.1/TargetFrameNotPng", E, &[("trackfile/picture/generic_stream/0", "hex:89504e470d0a1a0a0000000d4948445200000001000000011002000000c0e78f9d0000000b4944415478da6360000300000700012122dbec0000000049454e44ae426082")])
        .named("target-frame-not-png-bad-crc"),
    // The same PNG with its image data cut off in the middle of the zlib
    // datastream (the chunk CRCs are right).
    on(APP5, "ST2067-50:2018:B.1/TargetFrameNotPng", E, &[("trackfile/picture/generic_stream/0", "hex:89504e470d0a1a0a0000000d4948445200000001000000011002000000c0e78f9d000000054944415478da636000e3abb5e40000000049454e44ae426082")])
        .named("target-frame-not-png-truncated-idat"),
    // A little-endian TIFF.
    on(APP5, "ST2067-50:2018:C.1/TargetFrameTiffHeader", E, &[
        ("trackfile/picture/generic_stream/0", "hex:49492a000800000000000000"),
        ("trackfile/picture/item/TargetFrameSubDescriptor/MediaType", "hex:0069006d006100670065002f0074006900660066"),
    ]),
    // A big-endian TIFF whose one directory has no fields.
    on(APP5, "ST2067-50:2018:C.2/TargetFrameTiffFields", E, &[
        ("trackfile/picture/generic_stream/0", "hex:4d4d002a00000008000000000000"),
        ("trackfile/picture/item/TargetFrameSubDescriptor/MediaType", "hex:0069006d006100670065002f0074006900660066"),
    ]),
    // ── ST 2067-2:2020, package and Resources ──
    // The Asset Map and Packing List list the timed text Track File, but
    // its file is not in the package.
    m("ST2067-2:2020:7.2/FileNotFound", E, &[("trackfile/timed-text/omit", "file")]),
    // The Packing List lists the Track File no CPL plays under another Id,
    // which the Asset Map does not list. (One a CPL plays would also be
    // named as not checked: its file is not in the package.)
    on(APP2E_2020_UNPLAYED, "ST2067-2:2020:8.3/UnresolvedUuid", W, &[
        ("pkl/Id#4", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"),
    ]),
    m("ST2067-2:2020:7.3.1/CplIdAssetMapMismatch", E, &[("cpl/0/Id#0", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa")]),
    // The CPL's Id, and the Packing List and Asset Map Ids of the CPL, a
    // version 1 UUID.
    m("ST2067-2:2020:4.2/UuidNotVersion4", E, &[
        ("cpl/0/Id#0", "text:urn:uuid:aaaaaaaa-aaaa-1aaa-8aaa-aaaaaaaaaaaa"),
        ("pkl/Id#4", "text:urn:uuid:aaaaaaaa-aaaa-1aaa-8aaa-aaaaaaaaaaaa"),
        ("assetmap/Id#4", "text:urn:uuid:aaaaaaaa-aaaa-1aaa-8aaa-aaaaaaaaaaaa"),
    ]),
    // The sidecar file's Id a version 4 UUID in the Packing List, Asset Map
    // and SCM.
    on(APP2E_2020_SCM, "ST2067-2:2020:7.3.1/AssetIdNotType5", E, &[("pkl/Id#5", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"), ("assetmap/Id#5", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"), ("scm/0/Id#1", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa")]).named("asset-id-not-type5-scm"),
    // The README's Id a version 4 UUID in the Packing List and Asset Map
    // (the README is the last asset of each, after the Packing List in the
    // Asset Map).
    m("ST2067-2:2020:7.3.1/AssetIdNotType5", E, &[("pkl/Id#5", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"), ("assetmap/Id#6", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa")]),
    on(APP2_2016, "ST2067-2:2016:7.3.1/AssetIdNotType5", E, &[("pkl/Id#5", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"), ("assetmap/Id#6", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa")]),
    // ST 2067-2:2013 §4.2: every UUID is version 4, the README's too; a
    // Type 5 Id (as 2016 and 2020 §7.3.1 give it) is not.
    on(APP2_2013, "ST2067-2:2013:4.2/UuidNotVersion4", E, &[("pkl/Id#5", "text:urn:uuid:aaaaaaaa-aaaa-5aaa-8aaa-aaaaaaaaaaaa"), ("assetmap/Id#6", "text:urn:uuid:aaaaaaaa-aaaa-5aaa-8aaa-aaaaaaaaaaaa")]),
    on(APP2E_2020_OPL, "ST2067-2:2020:7.3.1/AssetIdDocumentIdMismatch", E, &[("opl/0/Id#0", "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa")]),
    // Each Sequence plays its Resource twice; the second Resource of the
    // Main Image track plays the timed text Track File.
    m("ST2067-2:2020:6.3.1/MainImageResourceNotImageTrackFile", E, &[
        ("cpl/0/Resource#0", "duplicate"),
        ("cpl/0/Id#8", "text:urn:uuid:11111111-1111-4111-8111-111111111111"),
        ("cpl/0/Resource#2", "duplicate"),
        ("cpl/0/Id#11", "text:urn:uuid:22222222-2222-4222-8222-222222222222"),
        ("cpl/0/Resource#4", "duplicate"),
        ("cpl/0/Id#14", "text:urn:uuid:33333333-3333-4333-8333-333333333333"),
        ("cpl/0/SourceEncoding#1", "text-of:SourceEncoding#5"),
        ("cpl/0/TrackFileId#1", "text-of:TrackFileId#5"),
    ]),
    // The second Resource of the audio track plays the picture Track File.
    m("ST2067-2:2020:6.3.2/AudioResourceNotAudioTrackFile", E, &[
        ("cpl/0/Resource#0", "duplicate"),
        ("cpl/0/Id#8", "text:urn:uuid:11111111-1111-4111-8111-111111111111"),
        ("cpl/0/Resource#2", "duplicate"),
        ("cpl/0/Id#11", "text:urn:uuid:22222222-2222-4222-8222-222222222222"),
        ("cpl/0/Resource#4", "duplicate"),
        ("cpl/0/Id#14", "text:urn:uuid:33333333-3333-4333-8333-333333333333"),
        ("cpl/0/SourceEncoding#3", "text-of:SourceEncoding#0"),
        ("cpl/0/TrackFileId#3", "text-of:TrackFileId#0"),
    ]),
    // The second Resource of the subtitles track plays the picture Track File.
    m("ST2067-2:2020:6.3.3/TimedTextResourceNotTimedTextTrackFile", E, &[
        ("cpl/0/Resource#0", "duplicate"),
        ("cpl/0/Id#8", "text:urn:uuid:11111111-1111-4111-8111-111111111111"),
        ("cpl/0/Resource#2", "duplicate"),
        ("cpl/0/Id#11", "text:urn:uuid:22222222-2222-4222-8222-222222222222"),
        ("cpl/0/Resource#4", "duplicate"),
        ("cpl/0/Id#14", "text:urn:uuid:33333333-3333-4333-8333-333333333333"),
        ("cpl/0/SourceEncoding#5", "text-of:SourceEncoding#0"),
        ("cpl/0/TrackFileId#5", "text-of:TrackFileId#0"),
    ]),
    // A captions track plays the timed text Track File; the subtitles
    // track's Resource is a MarkerResourceType.
    m("ST2067-2:2020:6.3.3/TimedTextResourceNotTrackFile", E, &[
        ("cpl/0/SubtitlesSequence", "duplicate"),
        ("cpl/0/SubtitlesSequence#1", "rename:cc:HearingImpairedCaptionsSequence"),
        ("cpl/0/Id#12", "text:urn:uuid:11111111-1111-4111-8111-111111111111"),
        ("cpl/0/TrackId#3", "text:urn:uuid:22222222-2222-4222-8222-222222222222"),
        ("cpl/0/Id#13", "text:urn:uuid:33333333-3333-4333-8333-333333333333"),
        ("cpl/0/Resource#2", "attr:xsi:type=MarkerResourceType"),
        ("cpl/0/SourceEncoding#2", "remove"),
        ("cpl/0/TrackFileId#2", "remove"),
    ]),
    // A timed text Resource 27 frames shorter than the paragraph of its
    // document.
    m("ST2067-2:2020:6.3.3/TimedTextResourceDurationShort", E, &[("trackfile/timed-text/essence", "replace:end=\"3f\"=>end=\"30f\"")]),
    // The paragraph has no end: its text is active indefinitely. Under
    // 2013, which has no IMSC rule on untimed content.
    on(APP2_2013, "ST2067-2:2013:6.3.3/TimedTextActiveWithoutEnd", W, &[("trackfile/timed-text/essence", "replace: end=\"3f\"=>")]),
    // A document of the smpte time base whose paragraph runs from time
    // code 10:00:00:00: 10 hours past the 3-frame Resource, read from 0.
    on(APP2_2013, "ST2067-2:2013:6.3.3/TimedTextNonMediaDurationShort", W, &[
        ("trackfile/timed-text/essence", "replace:ttp:timeBase=\"media\"=>ttp:timeBase=\"smpte\" ttp:markerMode=\"continuous\""),
        ("trackfile/timed-text/essence", "replace:begin=\"0f\" end=\"3f\"=>begin=\"10:00:00:00\" end=\"10:00:00:03\""),
    ]),
    // The subtitles track plays two Resources, frame 0 and frames 1 to 2
    // of a document whose only paragraph is never active.
    m("ST2067-2:2020:D/SparseTimedTextNotSingleResource", W, &[
        ("trackfile/timed-text/essence", "replace:begin=\"0f\" end=\"3f\"=>begin=\"3f\" end=\"3f\""),
        ("cpl/0/Resource#2", "duplicate"),
        ("cpl/0/Id#11", "text:urn:uuid:11111111-1111-4111-8111-111111111111"),
        ("cpl/0/SourceDuration#2", "text:1"),
        ("cpl/0/EntryPoint#3", "text:1"),
        ("cpl/0/SourceDuration#3", "text:2"),
    ]),
    // A font of the older media type, used by the document.
    m("ST2067-2:2020:5.4.6/FontMediaTypeLegacy", I, &[
        ("trackfile/timed-text/timed_text_resource", "font Monoid as application/x-font-opentype"),
        ("trackfile/timed-text/essence", "replace:<p begin==><p tts:fontFamily=\"Monoid\" begin="),
    ]),
    // An image resource of type image/jpeg.
    m("ST2067-2:2020:5.4.5/TimedTextResourceMIMETypeUnsupported", E, &[("trackfile/timed-text/timed_text_resource", "image a.png as image/jpeg")]),
    // Two image resources of one URI.
    on(APP2_2016, "ST2067-2:2016:5.4.5/TimedTextImageUriDuplicate", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
    ]),
    // ── ST 2067-2:2020, stereoscopic image (Annex C) ──
    // The stereoscopic Resource played twice: the first with the left eye
    // twice, the second with the right eye twice (the other Sequences
    // played twice too).
    on(APP2E_2020_STEREO, "ST2067-2:2020:C/StereoEyesSameTrackFile", E, &[
        ("cpl/0/Resource#0", "duplicate"),
        ("cpl/0/Id#11", "text:urn:uuid:11111111-1111-4111-8111-111111111111"),
        ("cpl/0/Id#12", "text:urn:uuid:22222222-2222-4222-8222-222222222222"),
        ("cpl/0/Id#13", "text:urn:uuid:33333333-3333-4333-8333-333333333333"),
        ("cpl/0/Resource#2", "duplicate"),
        ("cpl/0/Id#16", "text:urn:uuid:44444444-4444-4444-8444-444444444444"),
        ("cpl/0/Resource#4", "duplicate"),
        ("cpl/0/Id#19", "text:urn:uuid:55555555-5555-4555-8555-555555555555"),
        ("cpl/0/TrackFileId#1", "text-of:TrackFileId#0"),
        ("cpl/0/SourceEncoding#1", "text-of:SourceEncoding#0"),
        ("cpl/0/TrackFileId#2", "text-of:TrackFileId#3"),
        ("cpl/0/SourceEncoding#2", "text-of:SourceEncoding#3"),
    ]),
    // The stereoscopic Resource played twice, the second time with its
    // eyes swapped (the other Sequences played twice too).
    on(APP2E_2020_STEREO, "ST2067-2:2020:C/StereoTrackFileBothEyes", E, &[
        ("cpl/0/Resource#0", "duplicate"),
        ("cpl/0/Id#11", "text:urn:uuid:11111111-1111-4111-8111-111111111111"),
        ("cpl/0/Id#12", "text:urn:uuid:22222222-2222-4222-8222-222222222222"),
        ("cpl/0/Id#13", "text:urn:uuid:33333333-3333-4333-8333-333333333333"),
        ("cpl/0/Resource#2", "duplicate"),
        ("cpl/0/Id#16", "text:urn:uuid:44444444-4444-4444-8444-444444444444"),
        ("cpl/0/Resource#4", "duplicate"),
        ("cpl/0/Id#19", "text:urn:uuid:55555555-5555-4555-8555-555555555555"),
        ("cpl/0/TrackFileId#2", "text-of:TrackFileId#1"),
        ("cpl/0/SourceEncoding#2", "text-of:SourceEncoding#1"),
        ("cpl/0/TrackFileId#3", "text-of:TrackFileId#0"),
        ("cpl/0/SourceEncoding#3", "text-of:SourceEncoding#0"),
    ]),
    // A second segment whose Main Image Resource is a plain
    // TrackFileResourceType on the left eye's Track File (its eyes
    // removed, its other Ids made new).
    on(APP2E_2020_STEREO, "ST2067-2:2020:6.3.1/MonoscopicResourceInStereoscopicComposition", W, &[
        ("cpl/0/Segment", "duplicate"),
        ("cpl/0/Id#15", "text:urn:uuid:11111111-1111-4111-8111-111111111111"),
        ("cpl/0/Id#16", "text:urn:uuid:22222222-2222-4222-8222-222222222222"),
        ("cpl/0/Id#17", "text:urn:uuid:33333333-3333-4333-8333-333333333333"),
        ("cpl/0/Id#20", "text:urn:uuid:44444444-4444-4444-8444-444444444444"),
        ("cpl/0/Id#21", "text:urn:uuid:55555555-5555-4555-8555-555555555555"),
        ("cpl/0/Id#22", "text:urn:uuid:66666666-6666-4666-8666-666666666666"),
        ("cpl/0/Id#23", "text:urn:uuid:77777777-7777-4777-8777-777777777777"),
        ("cpl/0/LeftEye#1", "remove"),
        ("cpl/0/RightEye#1", "remove"),
        ("cpl/0/Resource#3", "attr:xsi:type=TrackFileResourceType"),
        ("cpl/0/SourceDuration#5", "insert-after:<SourceEncoding/><TrackFileId/>"),
        ("cpl/0/SourceEncoding#4", "text-of:SourceEncoding#0"),
        ("cpl/0/TrackFileId#4", "text-of:TrackFileId#0"),
    ]),
    // The right eye plays 2 of the Resource's 3 frames.
    on(APP2E_2020_STEREO, "ST2067-2:2020:C/StereoResourceTiming", E, &[("cpl/0/SourceDuration#2", "text:2")]),
    // ── ST 2067-2:2020, ancillary data and captions (§5.5, §6.3.4, §6.3.5) ──
    // The ANC data under another (unknown) ST 436 mapping label.
    on(APP2E_2020_ANC, "ST2067-2:2020:5.5/AncillaryDataContainerLabel", E, &[
        ("trackfile/anc/item/descriptor/ContainerFormat", "hex:060e2b34040101090d010301020e7f00"),
        ("trackfile/anc/item/Preface/EssenceContainers", "hex:0000000100000010060e2b34040101090d010301020e7f00"),
        ("trackfile/anc/essence_containers", "060e2b34.04010109.0d010301.020e7f00"),
    ]),
    // The first ANC element announces one packet and ends there.
    on(APP2E_2020_ANC, "ST2067-2:2020:5.5/AncillaryElementMalformed", E, &[("trackfile/anc/essence_element/0", "hex:0001")]),
    // ── ST 429-5:2017 (through ST 2067-2:2020 §5.4.2) ──
    // The font's sub-descriptor names stream 99; the font is in stream 16.
    on(APP2E_2020_TTFONT, "ST429-5:2017:7.5/AncillaryResourceStreamMismatch", E, &[("trackfile/timed-text/item/DCTimedTextResourceSubDescriptor/EssenceStreamID", "hex:00000063")]),
    // ── ST 436-1:2013 (through ST 2067-2 §5.5) ──
    // An 8-bit packet on line 9 with Data Count 2 and a Payload Sample
    // Count of 6: one word more than DID, SDID, DC and two user data words.
    on(APP2E_2020_ANC, "ST436-1:2013:7.2/AncPacketSampleCount", E, &[(
        "trackfile/anc/essence_element/0",
        "hex:000100090404000600000008000000014105021122000000",
    )]),
    // Two packets of a progressive frame, on line 9 and then line 8.
    on(APP2E_2020_ANC, "ST436-1:2013:5.1/StructuresNotInLineOrder", E, &[(
        "trackfile/anc/essence_element/0",
        "hex:00020009040400050000000800000001410502112200000000080404000500000008000000014105021122000000",
    )]),
    // The second ANC element's key gives registry version 02h (byte 8);
    // the Track Number (bytes 13 to 16) stays.
    on(APP2E_2020_ANC, "ST436-1:2013:7.1/AncElementKeyNotConstant", E, &[("trackfile/anc/essence_key#1", "urn:smpte:ul:060e2b34.01020102.0d010301.17010201")]),
    // The first frame's packet has DID 41h, SDID 05h (not a CDP).
    on(APP2E_2020_CDP, "ST2067-2:2020:5.6/CDPTrackFileNonCdpPacket", E, &[(
        "trackfile/cdp/essence_element/0",
        "hex:000100090404000e000000100000000141050b96690b2f010000740000520000",
    )]),
    // A second ancillary data track plays the timed text Track File.
    on(APP2E_2020_ANC, "ST2067-2:2020:6.3.4/AncillaryResourceNotAncillaryTrackFile", E, &[
        ("cpl/0/SubtitlesSequence", "duplicate"),
        ("cpl/0/SubtitlesSequence#1", "rename:cc:AncillaryDataSequence"),
        ("cpl/0/Id#13", "text:urn:uuid:11111111-1111-4111-8111-111111111111"),
        ("cpl/0/TrackId#3", "text:urn:uuid:22222222-2222-4222-8222-222222222222"),
        ("cpl/0/Id#14", "text:urn:uuid:33333333-3333-4333-8333-333333333333"),
    ]),
    // A second caption data track, of the subtitles, plays the timed text
    // Track File.
    on(APP2E_2020_CDP, "ST2067-2:2020:6.3.5/CDPResourceNotAncillaryTrackFile", E, &[
        ("cpl/0/SubtitlesSequence", "duplicate"),
        ("cpl/0/SubtitlesSequence#1", "rename:cc:CDPSequence"),
        ("cpl/0/Id#13", "text:urn:uuid:11111111-1111-4111-8111-111111111111"),
        ("cpl/0/TrackId#3", "text:urn:uuid:22222222-2222-4222-8222-222222222222"),
        ("cpl/0/Id#14", "text:urn:uuid:33333333-3333-4333-8333-333333333333"),
        ("cpl/0/ResourceList#3", "insert-after:<cc:ParentTrackID>urn:uuid:00000000-0000-4000-8000-000000000000</cc:ParentTrackID>"),
        ("cpl/0/ParentTrackID#0", "text-of:TrackId#2"),
    ]),
    // The caption data track's parent is the audio track.
    on(APP2E_2020_CDP, "ST2067-2:2020:6.3.5/CDPParentTrackIdNotTimedText", E, &[("cpl/0/ParentTrackID", "text-of:TrackId#1")]),
    // The timed text track carries captions for the hearing impaired, and
    // has two caption data tracks.
    on(APP2E_2020_CDP, "ST2067-2:2020:6.3.5/CDPVirtualTrackCount", E, &[
        ("cpl/0/SubtitlesSequence", "rename:cc:HearingImpairedCaptionsSequence"),
        ("cpl/0/CDPSequence", "duplicate"),
        ("cpl/0/Id#15", "text:urn:uuid:11111111-1111-4111-8111-111111111111"),
        ("cpl/0/TrackId#4", "text:urn:uuid:22222222-2222-4222-8222-222222222222"),
        ("cpl/0/Id#16", "text:urn:uuid:33333333-3333-4333-8333-333333333333"),
    ]),
    // ── ST 2067-2:2020, audio (§5.3.6, §6.2.1, §6.3.2) ──
    // The second audio track at 96 kHz.
    on(APP2E_2020_AUDIOB, "ST2067-2:2020:6.2.1/AudioEssenceNotHomogeneous", E, &[("trackfile/audiob/sample_rate", "96000")]),
    // The second Track File of the audio track in a group of soundfield
    // groups, the first not.
    on(APP2E_2020_AUDIO2, "ST2067-2:2020:6.3.2/AudioVirtualTrackLabelsDiffer", E, &[("trackfile/audio2/group_of_soundfield_groups", "main")]),
    // The LFE channel of the 5.1 group (both ST 428-12) with the symbol
    // chLF.
    on(APP2E_2020_PCM51, "ST2067-2:2020:5.3.6.6/MCALabelNotPerTable8", E, &[
        ("trackfile/audio/item/AudioChannelLabelSubDescriptor#3/MCATagSymbol", "hex:00630068004c0046"),
    ]).named("mca-label-not-per-table8-428-12"),
    // The second channel of the stereo group labelled Center (ST 428-12),
    // which Standard Stereo (L, R) does not have.
    m("ST2067-2:2020:5.3.6.6/SoundfieldGroupChannelNotMember", E, &[
        ("trackfile/audio/item/AudioChannelLabelSubDescriptor#1/MCALabelDictionaryID", "hex:060e2b340401010d0302010300000000"),
        ("trackfile/audio/item/AudioChannelLabelSubDescriptor#1/MCATagSymbol", "hex:006300680043"),
        ("trackfile/audio/item/AudioChannelLabelSubDescriptor#1/MCATagName", "hex:00430065006e007400650072"),
    ]).named("soundfield-group-channel-not-member-center"),
    // The second channel of the stereo group labelled with a UL neither
    // ST 2067-8 nor ST 428-12 lists.
    m("ST2067-2:2020:5.3.6.6/SoundfieldGroupChannelNotMember", E, &[
        ("trackfile/audio/item/AudioChannelLabelSubDescriptor#1/MCALabelDictionaryID", "hex:060e2b340401010d0302011000000000"),
    ]).named("soundfield-group-channel-not-member-unlisted"),
    // The second channel of the stereo group labelled Mono One.
    m("ST2067-2:2020:5.3.6.6/SoundfieldGroupChannelNotMember", E, &[
        ("trackfile/audio/item/AudioChannelLabelSubDescriptor#1/MCALabelDictionaryID", "hex:060e2b340401010d0302012001000000"),
        ("trackfile/audio/item/AudioChannelLabelSubDescriptor#1/MCATagSymbol", "hex:00630068004d0031"),
        ("trackfile/audio/item/AudioChannelLabelSubDescriptor#1/MCATagName", "hex:004d006f006e006f0020004f006e0065"),
    ]),
    // A second stereo soundfield group label, the second channel in it.
    m("ST2067-2:2020:5.3.6.3/SoundFieldGroupLabelCount", E, &[
        ("trackfile/audio/add_sub_descriptor", "SoundfieldGroupLabelSubDescriptor from SoundfieldGroupLabelSubDescriptor"),
        ("trackfile/audio/item/AudioChannelLabelSubDescriptor#1/SoundfieldGroupLinkID", "item-of:SoundfieldGroupLabelSubDescriptor#1/MCALinkID"),
    ]),
    on(APP2E_2020_GOSG, "ST2067-2:2020:5.3.6.4/GroupOfSoundfieldGroupsLabelCount", E, &[("trackfile/audio/add_sub_descriptor", "GroupOfSoundfieldGroupsLabelSubDescriptor from GroupOfSoundfieldGroupsLabelSubDescriptor")]),
    on(APP2E_2020_GOSG, "ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitle", E, &[("trackfile/audio/item/GroupOfSoundfieldGroupsLabelSubDescriptor/MCATitle", "remove")]),
    on(APP2E_2020_GOSG, "ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitleVersion", E, &[("trackfile/audio/item/GroupOfSoundfieldGroupsLabelSubDescriptor/MCATitleVersion", "remove")]),
    on(APP2E_2020_GOSG, "ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioContentKind", E, &[("trackfile/audio/item/GroupOfSoundfieldGroupsLabelSubDescriptor/MCAAudioContentKind", "remove")]),
    on(APP2E_2020_GOSG, "ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioElementKind", E, &[("trackfile/audio/item/GroupOfSoundfieldGroupsLabelSubDescriptor/MCAAudioElementKind", "remove")]),
    // The 5.1 soundfield group labelled Standard Stereo: four of its six
    // channels are not channels of Standard Stereo either (a companion).
    on(APP2E_2020_PCM51, "ST2067-2:2020:5.3.6.6/SoundfieldChannelCount", E, &[
        ("trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/MCALabelDictionaryID", "hex:060e2b340401010d0302022001000000"),
        ("trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/MCATagSymbol", "hex:0073006700530054"),
        ("trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/MCATagName", "hex:005300740061006e0064006100720064002000530074006500720065006f"),
    ]),
    // ── ST 2067-2:2020, Track File structure (§5.1) ──
    m("ST2067-2:2020:5.1.8/TopLevelFilePackageFiller", E, &[("trackfile/picture/filler", "true")]),
    // The 3 frames in two body partitions, 2 and 1 frames long.
    m("ST2067-2:2020:5.1.3/BodyPartitionSpacing", E, &[("trackfile/picture/essence_partitions", "2")]),
    // The Package UID of the Track File no CPL plays differs from its
    // Packing List Id (the material number's last byte).
    on(APP2E_2020_UNPLAYED, "ST2067-2:2020:7.3.1/AssetIdPackageUidMismatch", E, &[
        ("trackfile/unplayed/item/SourcePackage/PackageID", "patch:31:ff"),
        ("trackfile/unplayed/item/EssenceData/LinkedPackageID", "patch:31:ff"),
        ("trackfile/unplayed/item/SourceClip#0/SourcePackageID", "patch:31:ff"),
    ]),
    // An image resource whose stream holds the start of a JPEG file.
    on(APP2_2016, "ST2067-2:2016:5.4.5/TimedTextImageNotPng", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        ("trackfile/timed-text/generic_stream/0", "hex:ffd8ffe000104a464946000101"),
    ]),
    // A 1x1 PNG whose IDAT chunk has a wrong CRC (its last byte flipped).
    on(APP2_2016, "ST2067-2:2016:5.4.5/TimedTextImageNotPng", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        ("trackfile/timed-text/generic_stream/0", "hex:89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000c49444154789c63606060000000040001f61738aa0000000049454e44ae426082"),
    ])
    .named("timed-text-image-not-png-bad-crc"),
    // A 1x1 PNG whose image data stops in the middle of its zlib
    // datastream (the chunk CRCs are right).
    on(APP2_2016, "ST2067-2:2016:5.4.5/TimedTextImageNotPng", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        ("trackfile/timed-text/generic_stream/0", "hex:89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000649444154789c636060608a7ac54f0000000049454e44ae426082"),
    ])
    .named("timed-text-image-not-png-truncated-idat"),
    // A 1x1 PNG whose IHDR asks for a 16-bit palette image, which PNG
    // does not allow (the chunk CRCs are right).
    on(APP2_2016, "ST2067-2:2016:5.4.5/TimedTextImageNotPng", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        ("trackfile/timed-text/generic_stream/0", "hex:89504e470d0a1a0a0000000d4948445200000001000000011003000000785be8f80000000c49444154789c63606060000000040001f61738550000000049454e44ae426082"),
    ])
    .named("timed-text-image-not-png-bad-ihdr"),
    // 2013: the same PNG with a wrong IDAT CRC.
    on(APP2_2013, "ST2067-2:2013:5.4.5/TimedTextImageNotPng", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        ("trackfile/timed-text/generic_stream/0", "hex:89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000c49444154789c63606060000000040001f61738aa0000000049454e44ae426082"),
    ])
    .named("timed-text-image-not-png-bad-crc"),
    // An image resource whose PNG declares linear gamma (gAMA 1.0) and
    // no sRGB chunk.
    m("ST2067-2:2020:5.4.5/TimedTextImageNotSrgb", E, &[
        ("trackfile/timed-text/timed_text_resource", "image a.png"),
        ("trackfile/timed-text/generic_stream/0", "hex:89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000467414d41000186a031e8965f0000000c49444154789c63606060000000040001f61738550000000049454e44ae426082"),
    ]),
    // A font resource the document uses whose stream holds the start of a
    // WOFF file.
    m("ST2067-2:2020:5.4.6/TimedTextFontNotOpenType", E, &[
        ("trackfile/timed-text/timed_text_resource", "font Monoid"),
        ("trackfile/timed-text/essence", "replace:<p begin==><p tts:fontFamily=\"Monoid\" begin="),
        ("trackfile/timed-text/generic_stream/0", "hex:774f46460001000000000000"),
    ]),
    // The picture Track File declares stereoscopic essence (a
    // StereoscopicPictureSubDescriptor) but is played by a plain Resource.
    m("ST2067-2:2020:6.3.1/StereoscopicTrackFileInMonoscopicResource", E, &[("trackfile/picture/add_sub_descriptor", "StereoscopicPictureSubDescriptor")]),
    // The right eye's Track File declares stereoscopic essence.
    on(APP2E_2020_STEREO, "ST2067-2:2020:C/StereoEyeNotMonoscopic", E, &[("trackfile/picture2/add_sub_descriptor", "StereoscopicPictureSubDescriptor")]),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Each entry has a case name of its own, and that name is where its
    /// recipe is committed.
    #[test]
    fn every_entry_builds_a_recipe_with_a_unique_name() {
        let mut names = std::collections::BTreeSet::new();
        for e in RULE_MUTATIONS {
            let r = e.recipe().unwrap_or_else(|err| panic!("{}: {err}", e.code));
            let name = r.case_name().unwrap();
            assert_eq!(
                name,
                format!("mutations/{}/{}", e.spec_edition(), e.name()),
                "{}",
                e.code
            );
            assert!(names.insert(name.clone()), "{name}: two entries");
            assert!(e.mutations.iter().all(|(t, _)| !t.is_empty()));
        }
    }

    /// A case name depends on its entry alone: in a table with more
    /// entries, even of the same rules on the same presets, every existing
    /// entry keeps its name, and that name is the `case` of its committed
    /// recipe.
    #[test]
    fn a_new_entry_renames_no_case() {
        let names = |table: &[RuleMutation]| -> Vec<String> {
            table
                .iter()
                .map(|e| e.recipe().unwrap().case_name().unwrap())
                .collect()
        };
        let before = names(RULE_MUTATIONS);
        let mut more = RULE_MUTATIONS.to_vec();
        more.extend(RULE_MUTATIONS.iter().map(|e| e.named("new-entry")));
        assert_eq!(names(&more[..RULE_MUTATIONS.len()]), before);
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus/recipes");
        for name in &before {
            let text = std::fs::read_to_string(format!("{dir}/{name}.toml"))
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            let r = Recipe::from_toml(&text).unwrap();
            assert_eq!(r.case.as_deref(), Some(name.as_str()));
        }
    }

    /// The README cases pick the README's Id by its number in the Packing
    /// List and the Asset Map: those numbers must name the README of the
    /// preset each starts from.
    #[test]
    fn readme_id_cases_change_the_readme() {
        let readme = [("pkl/Id#5", ""), ("assetmap/Id#6", "")];
        let mut n = 0;
        for e in RULE_MUTATIONS {
            let targets: Vec<&str> = e.mutations.iter().map(|(t, _)| *t).collect();
            if targets != readme.map(|(t, _)| t) {
                continue;
            }
            n += 1;
            let said = crate::describe::changes(e.base, e.mutations);
            assert_eq!(said.len(), 1, "{}: {said:?}", e.code);
            assert!(
                said[0].starts_with("the Id of the README in the Packing List and the Asset Map"),
                "{} on {}: {}",
                e.code,
                e.base.0,
                said[0]
            );
        }
        assert_eq!(n, 3);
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
