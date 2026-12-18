//! Recipes and case names.
//!
//! A [`Recipe`] (`case.toml`) fully describes a package: the builder format,
//! the seed, the Core Constraints edition, the Track Files, the CPLs that
//! play them (several CPLs may share a Track File) and the changes
//! (mutations) applied to an otherwise valid package. It is the source of
//! truth: [`Imp::from_recipe`] builds the package from it, byte for byte.
//!
//! A committed recipe carries its case name in its `case` field: its path
//! under `corpus/recipes/` without `.toml`, e.g. `presets/app2e2020-base`
//! or `mutations/st2067-2-2020/active-area-outside-display`
//! ([`Recipe::case_name`]). The name is part of the recipe, so part of its
//! hash, and never depends on other recipes or on code tables. A recipe
//! without `case` is named by its `name`. The
//! recipe hash ([`Recipe::hash`]) is the first 8 hex digits of the SHA-256
//! of the normalized recipe (defaults filled in, keys sorted), seed and
//! format included: the package's README and CPL Annotation carry it, so
//! they say which recipe made the bytes. [`build_case`] reads
//! `<name>.toml` in a directory, checks that its `case` is that path, and
//! builds it. The built-in presets ([`Recipe::preset`]) are
//! named recipe constructors.
//!
//! ```toml
//! format = 10
//! name = "app2e-two-editions"
//! case = "presets/app2e-two-editions"
//! seed = 7
//! description = "Two CPLs, App #2E 2023 and 2026, that share one picture Track File."
//! expect = "valid"
//!
//! [[track_file]]
//! role = "picture"
//! kind = "picture"
//! app = "app2e2023"
//!
//! [[track_file]]
//! role = "audio"
//! kind = "audio"
//!
//! [[cpl]]
//! app = "app2e2023"
//! track_files = ["picture", "audio"]
//!
//! [[cpl]]
//! app = "app2e2026"
//! track_files = ["picture", "audio"]
//!
//! [[mutation]]
//! target = "trackfile/picture/kag_size"
//! value = "512"
//! ```
//!
//! An Output Profile List of the first CPL, and a Sidecar Composition Map
//! with one sidecar asset associated with every CPL:
//!
//! ```toml
//! [[opl]]
//! cpl = 0
//! macros = ["decode", "crop", "scale", "encode", "audio"]
//!
//! [[scm]]
//! [[scm.sidecar]]
//! role = "notes"
//! ```

use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::edit::{KlvOp, PartitionField, Selector};
use crate::edition::{App, App2, App2E, Core};
use crate::imp::{CplSpec, Imp};
use crate::klv::{val, BerLength, Ul};
use crate::mxf::{IndexPlacement, PartitionStatus, TrackFileModel};
use crate::opl_scm::{OplMacro, OplSpec, ScmSpec, SidecarSpec};
use crate::register::register;
use crate::track_file::{ColorModel, EssenceKind, TrackFile};
use crate::xml_edit::{Doc, XmlEdit, XmlOp};
use crate::Rate;

/// Most frames a Track File of a recipe has (about 14 minutes at 24 fps):
/// the whole package is held in memory.
pub const MAX_FRAMES: u64 = 20_000;

/// Version of the mapping from recipes to bytes. Raise it whenever the
/// same recipe would give different bytes; recipes of another format are
/// refused rather than silently built differently.
pub const FORMAT: u32 = 10;

/// The case a package was built from: its name and the hash of its recipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// The case name, e.g. `presets/app2e2020-base`.
    pub name: String,
    /// The recipe hash, 8 hex digits.
    pub hash: String,
}

/// The CPL Annotation of a package built from `case`:
/// `imferno-builder format <FORMAT> case <name> recipe <hash>`.
pub fn annotation(case: &Case) -> String {
    format!(
        "imferno-builder format {FORMAT} case {} recipe {}",
        case.name, case.hash
    )
}

/// The case in a CPL Annotation written by [`annotation`]; an error
/// ([`RecipeError::PackageFormat`]) when another builder format wrote it.
pub fn case_from_annotation(text: &str) -> Result<Case, RecipeError> {
    let bad = || RecipeError::Invalid(format!("not a builder annotation: {text:?}"));
    let rest = text
        .trim()
        .strip_prefix("imferno-builder format ")
        .ok_or_else(bad)?;
    let (format, case) = rest.split_once(" case ").ok_or_else(bad)?;
    let found: u32 = format.parse().map_err(|_| bad())?;
    if found != FORMAT {
        return Err(RecipeError::PackageFormat { found });
    }
    let (name, hash) = case.rsplit_once(" recipe ").ok_or_else(bad)?;
    Ok(Case {
        name: name.to_string(),
        hash: hash.to_string(),
    })
}

/// Why a recipe or case was not accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecipeError {
    /// Not TOML, or a field the recipe format does not have.
    Parse(String),
    /// A value the builder cannot build.
    Invalid(String),
    /// A recipe of another builder format.
    Format {
        found: u32,
    },
    /// A package built by another builder format (its CPL Annotation).
    PackageFormat {
        found: u32,
    },
    /// The recipe file of case `name` names another case in its `case`
    /// field (`None`: it has none).
    WrongCase {
        name: String,
        says: Option<String>,
    },
    Io(String),
}

impl fmt::Display for RecipeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecipeError::Parse(e) => write!(f, "recipe does not parse: {e}"),
            RecipeError::Invalid(e) => write!(f, "invalid recipe: {e}"),
            RecipeError::Format { found } => write!(
                f,
                "recipe of builder format {found}; this builder builds format {FORMAT}"
            ),
            RecipeError::PackageFormat { found } => write!(
                f,
                "package built by builder format {found}; this builder builds format {FORMAT}"
            ),
            RecipeError::WrongCase { name, says } => match says {
                Some(c) => write!(
                    f,
                    "the recipe file of case {name} says case = {c:?}; a committed recipe \
                     names its own path"
                ),
                None => write!(
                    f,
                    "the recipe file of case {name} has no case field; a committed recipe \
                     names its own path"
                ),
            },
            RecipeError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RecipeError {}

fn invalid(msg: impl Into<String>) -> RecipeError {
    RecipeError::Invalid(msg.into())
}

/// A package description.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// Builder format ([`FORMAT`]).
    pub format: u32,
    /// Lowercase letters, digits and hyphens.
    pub name: String,
    /// The case name of a committed recipe: its path under
    /// `corpus/recipes/` without `.toml`, folders of lowercase letters,
    /// digits and hyphens, the last part its `name` (e.g.
    /// `mutations/st2067-2-2020/active-area-outside-display`). Part of the
    /// hash; once committed, a case name is never given to another
    /// package. `None`: not committed, named by `name`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub case: Option<String>,
    pub seed: u64,
    /// What the package is, in one or two plain sentences, and for a fault
    /// case what was changed and which rule and clause it breaks. Written
    /// into the package's `README.md` ([`crate::readme`]).
    #[serde(default)]
    pub description: String,
    /// The outcome the package is built for: `valid`, or `<code>
    /// <Severity>` (the one finding it adds, e.g.
    /// `ST2067-5:2020:5.2.5/KagSizeNotOne Error`). Written into the
    /// `README.md`; the builder does not check it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect: Option<String>,
    /// Core Constraints edition of the package (`2013`, `2016`, `2020`);
    /// default: that of the first CPL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core: Option<String>,
    #[serde(default, rename = "track_file")]
    pub track_files: Vec<TrackSpec>,
    #[serde(default, rename = "cpl")]
    pub cpls: Vec<CplRecipe>,
    /// Output Profile Lists (ST 2067-100).
    #[serde(default, rename = "opl", skip_serializing_if = "Vec::is_empty")]
    pub opls: Vec<OplRecipe>,
    /// Sidecar Composition Maps (ST 2067-9).
    #[serde(default, rename = "scm", skip_serializing_if = "Vec::is_empty")]
    pub scms: Vec<ScmRecipe>,
    /// The documents signed, with TEST-ONLY keys and certificates derived
    /// from the seed ([`crate::sign`]): `cpl` (every CPL), `pkl` (the
    /// Packing List), `scm` (every Sidecar Composition Map).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signed: Vec<String>,
    /// The volumes the package spans (ST 429-9:2007); absent: one volume.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volumes: Option<VolumesRecipe>,
    /// A supplemental package written with its original; absent: one
    /// package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplemental: Option<SupplementalRecipe>,
    #[serde(default, rename = "mutation", skip_serializing_if = "Vec::is_empty")]
    pub mutations: Vec<MutationSpec>,
}

/// The volumes of a recipe's package (`[volumes]`): written as one folder
/// per volume, `vol1/`, `vol2/`, … (see [`crate::imp::Volumes`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VolumesRecipe {
    /// The VolumeCount, 2 to 16.
    pub count: u32,
    /// Track Files (by role) written whole on another volume than 1:
    /// `place = { audio = 2 }`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub place: std::collections::BTreeMap<String, u32>,
    /// Track Files (by role) split into chunks, one per volume listed, in
    /// order: `split = { picture = [1, 2] }`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub split: std::collections::BTreeMap<String, Vec<u32>>,
}

/// A supplemental package written with its original (`[supplemental]`;
/// see [`crate::imp::Supplemental`]): the original in `ov/`, the
/// supplemental package in `vf/`. The CPLs and Track Files it names are
/// the supplemental package's, the others the original's. Mutations
/// `pkl/…` and `assetmap/…` change the original's Packing List and Asset
/// Map, `supplemental/pkl/…` and `supplemental/assetmap/…` the
/// supplemental package's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplementalRecipe {
    /// The CPLs (numbers from 0) of the supplemental package.
    pub cpls: Vec<usize>,
    /// The Track Files (by role) of the supplemental package.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub track_files: Vec<String>,
    /// Track Files (by role) of the original that the supplemental
    /// package's Packing List lists too; not in its Asset Map, their file
    /// not in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lists: Vec<String>,
    /// Track Files (by role) of the original that the supplemental
    /// package carries a copy of, under the same Id, written again a year
    /// later: its bytes and Hash differ from the original's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<String>,
}

/// An Output Profile List of a recipe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OplRecipe {
    /// The number of the CPL it applies to, from 0.
    #[serde(default)]
    pub cpl: usize,
    /// Its macros, in order: `decode`, `crop`, `scale`, `encode` (the
    /// ST 2067-101 image chain of the CPL's first picture Track File, each
    /// taking the output of the one before), `audio` (ST 2067-103 routing of
    /// its first audio Track File), or `preset` alone (a Simple OPL,
    /// ST 2067-100 Annex B); default: all but `preset`.
    #[serde(default)]
    pub macros: Vec<String>,
}

/// A Sidecar Composition Map of a recipe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScmRecipe {
    /// The sidecar assets it lists; each is a small text file of the
    /// package.
    #[serde(rename = "sidecar")]
    pub sidecars: Vec<SidecarRecipe>,
}

/// A sidecar asset of a Sidecar Composition Map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SidecarRecipe {
    /// Its name; also its file name (`SIDECAR_<role>.txt`).
    pub role: String,
    /// The CPLs (numbers from 0) it is associated with; default: every
    /// CPL.
    #[serde(default)]
    pub cpls: Vec<usize>,
}

/// A Track File of a recipe. Fields that do not apply to its kind are
/// refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackSpec {
    /// Name CPLs refer to it by; also its role path (`trackfile/<role>`).
    pub role: String,
    /// `picture`, `audio`, `timed-text`, `isxd` (ST 2067-202 data),
    /// `iab` (ST 2067-201 immersive audio), `sadm` (ST 2067-203 MGA S-ADM
    /// audio), `adm` (ST 2067-204 PCM audio with ADM metadata), `aces`
    /// (ST 2065-5 ACES pictures for ST 2067-50), `anc` (ST 436-1 ancillary
    /// data, ST 2067-2 §5.5, in an AncillaryDataSequence), `cdp` (the
    /// same, in a CDPSequence whose parent is the first timed text track)
    /// or `mpeg` (ST 381-1 MPEG-2 video, 1920x1080 MP@HL I-frames).
    pub kind: String,
    /// Picture: the Application whose descriptor it is written for;
    /// default: that of the first CPL playing it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bits: Option<u8>,
    /// Picture: `rgb` or `ycc`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ht: Option<bool>,
    /// Picture: `interlaced` for frames of two fields, each field a
    /// codestream of half the frame height in an essence element of its
    /// own (ST 422 "I1"); absent: progressive. `height` is the frame's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// Picture and timed text: the edit rate; audio: the picture rate it
    /// syncs to. `24/1`, `25/1`, `60000/1001`, …
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<String>,
    /// Duration in frames of `rate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frames: Option<u64>,
    /// Audio: 2 or 6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<u16>,
    /// Picture: its frames in Encrypted Triplets (ST 429-6): `aes`
    /// (AES-128-CBC with a TEST key from the seed) or `integrity` (no
    /// cipher, the fixed key of ST 2067-2 §5.2.4); ISXD: its elements in
    /// Encrypted Triplets, `aes` only; see [`crate::crypt`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encryption: Option<String>,
    /// Picture and audio: `true` for essence you can look at and hear
    /// ([`crate::showcase`]): every frame a committed title card
    /// codestream of the picture's coding parameters, a tone burst per
    /// audio channel. Absent (or `false`): dummy frames and silence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub showcase: Option<bool>,
}

/// A CPL of a recipe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CplRecipe {
    pub app: String,
    /// Roles of the Track Files it plays, one Sequence each; `a+b` plays
    /// Track Files a and b one after the other in one Sequence.
    pub track_files: Vec<String>,
}

/// A change applied after building. `target` is one of:
///
/// - `trackfile/<role>/<field>`, with field `kag_size`, `index`
///   (`missing`, `lead`, `follow`, `footer`), `index_edit_rate`
///   (`<n>/<d>`), `random_index_pack`, `footer`, `footer_header_metadata`
///   (`true`/`false`),
///   `header_status`, `body_status`, `footer_status` (`open-incomplete`,
///   `closed-incomplete`, `open-complete`, `closed-complete`),
///   `operational_pattern` (a UL), `essence_containers` (ULs separated by
///   commas, or empty), `header_essence_containers` (the same, for the
///   header partition pack alone), `run_in` (`hex:<bytes>`), `element_length` (the
///   BER length of the essence elements: `shortest` or `<n>` bytes),
///   `remove_set` (a set symbol: every set of that class left out of the
///   header metadata), `encryption/<field>` (an encrypted Track File's
///   triplets, see [`crate::crypt::TripletEdits`]: `plaintext_offset` and `sequence_number#<k>`
///   (`u64:<n>`), `source_key` (a UL), `context_link#<k>` (`instance`,
///   `unknown`), `track_file_id#<k>` (`uuid:<uuid>`), `integrity_items`
///   (`none`), `mic_len` (`u64:<n>`), `mic_key` (`other`; `b128`: derived
///   from the Cipher Key with b = 128 instead of 160), `padding`
///   (`none`: frame integrity triplets without their padding block); `#<k>` is the
///   triplet, from 0),
///   `timed_text_resource` (a timed text Ancillary Resource: `image <uri>`,
///   a PNG whose id is the Type 5 UUID of the URI, or `font <family>`, an
///   OpenType font whose id is that of the family (ST 2067-2 §5.4.5,
///   §5.4.6), each `as <MIME type>` when not `image/png` or `font/otf`),
///   `add_sub_descriptor` (`<Set> from <Set>`: a new sub-descriptor of the
///   first class with the items of the second, its own InstanceID and
///   MCALinkID, referenced by the File Descriptor; `<Set>` alone: one with
///   only its InstanceID and LinkedGenerationID), `descriptor_class` (a
///   set symbol: the File Descriptor's set key becomes that class's),
///   `index_flags` (`u8:<n>`: the Flags of every Index Entry), `rate`
///   (`<n>/<d>`) and `frames` (`<n>`) (the Track File built at that edit
///   rate or duration), `width`, `height` (`<n>`) and `layout`
///   (`interlaced`, `progressive`) (a picture built with that frame size
///   or structure), `target_frames` (`<n>`: the ACES Target Frame
///   written n times, each in its own Generic Stream partition),
///   `generic_stream/<k>` (`hex:<bytes>`: the resource of Generic Stream
///   partition k, from 0),
///   `sample_rate` (`48000`, `96000`: an audio Track File built at that
///   rate), `group_of_soundfield_groups` (`main`: the soundfield group of
///   an audio Track File in a Main Program group of soundfield groups),
///   `filler` (`true`: a Filler component in the Sequence of the
///   Top-Level File Package), `essence_partitions` (`<n>`: frame-wrapped
///   essence in that many body partitions, each followed by its index;
///   `<n>,<n>,...`: in partitions of these edit units each), `index`
///   `after-first` (with `essence_partitions`: every index table segment
///   in one partition after the first essence partition),
///   `essence_key#<k>` (a UL: the key of essence element k, from 0),
///   `system_item` (`true`: a Generic Container system item before each
///   essence element; `timecode`: the same, each System Metadata Pack
///   carrying a creation date/time stamp of type 81h, timecode),
///   `index_units` (`<n>`: the VBR index of only the
///   first n elements), `second_container` (`<n>`: a second essence
///   container after the first, of a BodySID of its own, holding a copy of
///   the first n edit units and followed by their index table),
///   `index_table` (`entries`: a constant bit rate
///   index written as an index entry per edit unit; `cbr:<n>`: the index
///   written as a constant bit rate index of EditUnitByteCount n),
///   `locator` (`network <URL>` or `text <name>`: a Network or Text
///   Locator the File Descriptor references), `multiple_descriptor`
///   (`true`: the File Descriptor in a Multiple Descriptor),
///   `material_packages` (`2`: a second Material Package, a copy of the
///   first), `source_packages` (`2`: a second Source Package, a copy of
///   the Top-Level File Package without a Descriptor item, that no
///   Material Package references), `dm_track` (`static <Set>` or `event <Set>`, `<Set>` a set
///   symbol or a UL: a Static Track, or an Event Track over the file, in
///   the Top-Level File Package, whose DM Segment holds a set of that
///   class with only its InstanceID; a DMS-1 framework adds the label of
///   its scheme to the Preface DescriptiveSchemes; `<Set>` `none`: the
///   track has no Sequence, no TrackSegment item, and no sets below it),
///   `elements` (the essence bytes cut into `<n>` elements), `essence`
///   (`replace:<old>=><new>`: the first `<old>` in the text of the essence
///   elements, such as the timed text document or an ISXD document,
///   replaced by `<new>`), `essence_key` (a UL: the key of the essence
///   elements), `index_offsets` (`shift:<n>`: `<n>` added to every Stream
///   Offset of an index of the edit units of a clip, IAB, or of the VBR
///   index of frame-wrapped essence; `index_offsets#<k>` to those of entry
///   k on, from 0),
///   `iab_frame/<field>` or `iab_frame#<n>/<field>` (`u8:<code>`: the
///   SampleRate, BitDepth or FrameRate code, `<field>` `sample_rate`,
///   `bit_depth` or `frame_rate`, of every IA frame of an IAB Track File,
///   or of frame n, from 0; `<field>` `insert` or `remove` with
///   `bed:<MetaID>`, `object:<MetaID>`, `remap:<MetaID>`,
///   `pcm:<AudioDataID>` or `dlc:<AudioDataID>`: that sub-element added to
///   the IAFrame, or the first such removed, the sizes, counts and index
///   following; a bed or object takes options after its MetaID,
///   `,use_case=<n>`, `,channels=<id>+<id>…` (a bed), `,ad=<n>`,
///   `,text=<ASCII>` and `,child=<child>` (repeatable: `bed:<MetaID>`,
///   `object:<MetaID>`, either with `@<UseCase>` to be conditional,
///   `remap:<MetaID>`, `zone19` or `user`), numbers decimal or `0x` hex),
///   `content` (`text:<s>`: the file holds that text in place of
///   the MXF bytes, a file that is not MXF),
///   `omit` (`true`: the Track File is left out of the package
///   and its CPLs; `file`: only its file is not written, it stays listed
///   in the Packing List, Asset Map and CPLs), `file_name` (the
///   file's path in the package, `/` between folders), or
///   `item/<Set>/<Element>` (`<Element>` a register symbol, or a UL in
///   dotted hex) with value `remove`, `u8:`, `u16:`, `u32:`,
///   `u64:`, `i64:<n>`, `rational:<n>/<d>`, `hex:<bytes>`,
///   `patch:<offset>:<hex>` (bytes written over the value) or
///   `refs:<Set>#<k>,...` (a batch of those sets' InstanceIDs) or
///   `item-of:<Set>#<k>/<Element>` (the value of that item) or
///   `repeat` (the set holds the item a second time, same tag and
///   value, after its other items) (`<Set>`
///   `descriptor` is the File Descriptor, whatever its class; other names
///   are SMPTE register symbols; `<Set>#<k>` changes only the k-th set of
///   that class, from 0, in header metadata order);
/// - `trackfile/<role>/klv/<op>`: an edit of the written triplets, lengths
///   and offsets recomputed: `remove` or `duplicate` (value: a set symbol,
///   `descriptor` or `primer`), `move-after` (value `<A> after <B>`), or
///   `partition/<n|last>/<field>` (value `u64:<n>`; field `major_version`,
///   `minor_version`, `kag_size`, `this`, `previous`, `footer`,
///   `header_byte_count`, `index_byte_count`, `index_sid`, `body_offset`,
///   `body_sid`, `op_qualifier` (byte 15 of the Operational Pattern UL);
///   field `key`, value a UL: the key of the partition pack), `rip/<entry>`
///   (value `u64:<offset>`, or `remove`: the entry left out),
///   `rip/<entry>/body_sid` (value `u32:<sid>`), `rip/<entry>/swap`
///   (value `entry:<k>`: the two entries change places),
///   `index/<segment>/<tag>` (value `remove`: the item of that local tag,
///   in hex, left out of that index table segment, from 0; `hex:<bytes>`:
///   its value replaced; `patch:<offset>:<hex>`: bytes written over its
///   value from that offset), `ber/<item>` (value `bytes:<n>`: the length
///   field of the item written in the BER long form of n bytes in all,
///   2 to 128; `<item>` as for `length/`), or
///   `primer/<tag>` (`<tag>` a local tag in hex; value `remove`: the
///   entry left out of every Primer Pack, the sets still using the tag;
///   `duplicate`: the entry listed twice; `tag:<hex>`: the entry and every
///   item of the header metadata sets with it given that tag; `alias:<hex>`:
///   a second entry of that tag for the same UL; `ul:<UL>`: the entry maps
///   the tag to that UL), or
///   `length/<item>` (value
///   `u64:<n>`: the length field of the item says n bytes; `more:<n>`: n
///   bytes more than the item holds; `<item>` a set
///   symbol, `descriptor`, `primer` or `fill`, the first KLV Fill item),
///   which are written as given;
/// - `cpl/<n>/cert/…`, `pkl/cert/…` or `scm/<n>/cert/…`: a change to a
///   certificate the signed document is signed with, see
///   [`crate::sign::CertEdit::parse`]: `<root|signer>/<field>`;
/// - `cpl/<n>/<Element>`, `pkl/<Element>`, `assetmap/<Element>`,
///   `opl/<n>/<Element>` or `scm/<n>/<Element>`
///   (`<Element>#<k>` for the k-th, from 0): value `remove`, `duplicate`,
///   `text:<s>`,
///   `insert-after:<xml>`, `insert-before:<xml>`, `attr:<name>=<value>`
///   (element `?xml` is the XML declaration), `rename:<qname>` or
///   `text-of:<Element>#<k>` (the text of another element of the
///   document).
/// - `package/<what>`: a change to the files of the package as written,
///   made after every document is made, so no Packing List or Asset Map
///   entry changes: `package/volindex` (`omit`: no `VOLINDEX.xml`;
///   `truncate:<n>`: `VOLINDEX.xml` ends after its first n bytes),
///   `package/rename` (`<file> -> <new name>`: the file written under
///   another name), `package/copy` (`<file> -> <name of the copy>`: a
///   copy of the file written too, `/` between folders) or
///   `package/folder_name` (`<name>`: the folder the package is written
///   in, which must be the last part of the case name).

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MutationSpec {
    pub target: String,
    pub value: String,
}

const APPS: &[(&str, App)] = &[
    ("app2v2013", App::App2(App2::V2013)),
    ("app2v2016", App::App2(App2::V2016)),
    ("app2e2014", App::App2E(App2E::V2014)),
    ("app2e2016", App::App2E(App2E::V2016)),
    ("app2e2020", App::App2E(App2E::V2020)),
    ("app2e2023", App::App2E(App2E::V2023)),
    ("app2e2026", App::App2E(App2E::V2026)),
    ("app5v2018", App::App5),
];

fn app(name: &str) -> Result<App, RecipeError> {
    APPS.iter()
        .find(|(n, _)| *n == name)
        .map(|(_, a)| *a)
        .ok_or_else(|| {
            invalid(format!(
                "unknown application {name:?}; known: {}",
                APPS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
            ))
        })
}

/// Whether CPL `c` plays the Track File `role` (an entry `a+b` plays both).
fn plays(c: &CplRecipe, role: &str) -> bool {
    c.track_files
        .iter()
        .any(|g| g.split(['+', '|']).any(|r| r == role))
}

fn app_name(a: App) -> &'static str {
    APPS.iter()
        .find(|(_, x)| *x == a)
        .map(|(n, _)| *n)
        .expect("every App is listed")
}

fn core(name: &str) -> Result<Core, RecipeError> {
    match name {
        "2013" => Ok(Core::V2013),
        "2016" => Ok(Core::V2016),
        "2020" => Ok(Core::V2020),
        _ => Err(invalid(format!(
            "unknown core edition {name:?}; known: 2013, 2016, 2020"
        ))),
    }
}

fn core_name(c: Core) -> &'static str {
    match c {
        Core::V2013 => "2013",
        Core::V2016 => "2016",
        Core::V2020 => "2020",
    }
}

fn rate(s: &str) -> Result<Rate, RecipeError> {
    let bad = || invalid(format!("rate {s:?} is not <num>/<den>"));
    let (n, d) = s.split_once('/').ok_or_else(bad)?;
    let (n, d): (i32, i32) = (n.parse().map_err(|_| bad())?, d.parse().map_err(|_| bad())?);
    if n <= 0 || d <= 0 {
        return Err(bad());
    }
    Ok(Rate::new(n, d))
}

fn check_name(name: &str) -> Result<(), RecipeError> {
    let ok = !name.is_empty()
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if ok {
        Ok(())
    } else {
        Err(invalid(format!(
            "name {name:?}: lowercase letters, digits and single hyphens only"
        )))
    }
}

/// JSON with object keys sorted, no whitespace: the bytes the case hash is
/// taken over.
fn canonical(v: &serde_json::Value, out: &mut String) {
    match v {
        serde_json::Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::Value::String((*k).clone()).to_string());
                out.push(':');
                canonical(&m[*k], out);
            }
            out.push('}');
        }
        serde_json::Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canonical(x, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// The first 8 bytes of the SHA-256 of the canonical JSON of `v`, in hex.
fn spec_hash(v: &serde_json::Value) -> String {
    let mut text = String::new();
    canonical(v, &mut text);
    Sha256::digest(text.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl Recipe {
    /// Parse a `case.toml`.
    pub fn from_toml(text: &str) -> Result<Recipe, RecipeError> {
        let r: Recipe = toml::from_str(text).map_err(|e| RecipeError::Parse(e.to_string()))?;
        r.normalized()?;
        Ok(r)
    }

    /// The recipe as TOML.
    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("a recipe serializes")
    }

    /// The recipe with every default filled in, after checking it.
    pub fn normalized(&self) -> Result<Recipe, RecipeError> {
        if self.format != FORMAT {
            return Err(RecipeError::Format { found: self.format });
        }
        check_name(&self.name)?;
        if let Some(c) = &self.case {
            let parts: Vec<&str> = c.split('/').collect();
            if parts.len() < 2 {
                return Err(invalid(format!(
                    "case {c:?}: a folder and a name, e.g. presets/{}",
                    self.name
                )));
            }
            for p in &parts {
                check_name(p).map_err(|_| {
                    invalid(format!(
                        "case {c:?}: lowercase letters, digits and single hyphens between /"
                    ))
                })?;
            }
            if parts.last() != Some(&self.name.as_str()) {
                return Err(invalid(format!(
                    "case {c:?} does not end in its name {:?}",
                    self.name
                )));
            }
        }
        if let Some(e) = &self.expect {
            crate::readme::Expect::parse(e)?;
        }
        if self.cpls.is_empty() {
            return Err(invalid("a recipe needs at least one [[cpl]]"));
        }
        let mut r = self.clone();
        let first_app = app(&r.cpls[0].app)?;
        r.core = Some(match &r.core {
            Some(c) => core_name(core(c)?).to_string(),
            None => core_name(first_app.core()).to_string(),
        });
        for c in &r.cpls {
            app(&c.app)?;
            for role in c.track_files.iter().flat_map(|g| g.split(['+', '|'])) {
                if !r.track_files.iter().any(|t| t.role == role) {
                    return Err(invalid(format!(
                        "CPL {} plays Track File {role:?}, which the recipe does not have",
                        c.app
                    )));
                }
            }
        }
        let cpls = r.cpls.clone();
        let mut roles = std::collections::BTreeSet::new();
        for t in &mut r.track_files {
            check_name(&t.role)?;
            if !roles.insert(t.role.clone()) {
                return Err(invalid(format!("Track File role {:?} twice", t.role)));
            }
            let player = cpls
                .iter()
                .find(|c| plays(c, &t.role))
                .map(|c| app(&c.app))
                .transpose()?
                .unwrap_or(first_app);
            let not_for = |field: &str, set: bool| -> Result<(), RecipeError> {
                if set {
                    Err(invalid(format!(
                        "Track File {:?}: {field} does not apply to {}",
                        t.role, t.kind
                    )))
                } else {
                    Ok(())
                }
            };
            // `false` is the default, left out so that the hash of a recipe
            // without showcase essence does not change.
            if t.showcase == Some(false) {
                t.showcase = None;
            }
            if t.kind != "picture" && t.kind != "audio" {
                not_for("showcase", t.showcase.is_some())?;
            }
            let r0 = rate(t.rate.as_deref().unwrap_or("24/1"))?;
            t.rate = Some(format!("{}/{}", r0.num, r0.den));
            t.frames = Some(t.frames.unwrap_or(if r0.den == 1001 { 5 } else { 3 }));
            match t.frames {
                Some(0) => return Err(invalid(format!("Track File {:?}: no frames", t.role))),
                Some(n) if n > MAX_FRAMES => {
                    return Err(invalid(format!(
                        "Track File {:?}: {n} frames; at most {MAX_FRAMES} are built",
                        t.role
                    )))
                }
                _ => {}
            }
            match t.kind.as_str() {
                "picture" => {
                    not_for("channels", t.channels.is_some())?;
                    if let Some(m) = &t.encryption {
                        if crate::crypt::Mode::parse(m).is_none() {
                            return Err(invalid(format!(
                                "Track File {:?}: encryption {m:?}; known: aes, integrity",
                                t.role
                            )));
                        }
                    }
                    let a = match &t.app {
                        Some(a) => app(a)?,
                        None => player,
                    };
                    t.app = Some(app_name(a).to_string());
                    t.width = Some(t.width.unwrap_or(1920));
                    t.height = Some(t.height.unwrap_or(1080));
                    for (what, n) in [("width", t.width), ("height", t.height)] {
                        if n == Some(0) {
                            return Err(invalid(format!("Track File {:?}: {what} 0", t.role)));
                        }
                    }
                    let bits = t.bits.unwrap_or(10);
                    if !(8..=16).contains(&bits) {
                        return Err(invalid(format!("Track File {:?}: {bits} bits", t.role)));
                    }
                    t.bits = Some(bits);
                    let default = if a.imf_j2k_profiles() { "rgb" } else { "ycc" };
                    let color = t.color.clone().unwrap_or(default.into());
                    if color != "rgb" && color != "ycc" {
                        return Err(invalid(format!(
                            "Track File {:?}: color {color:?}; known: rgb, ycc",
                            t.role
                        )));
                    }
                    t.color = Some(color);
                    t.ht = Some(t.ht.unwrap_or(false));
                    // `progressive` is the default, left out so that the
                    // hash of a progressive picture does not change.
                    if t.layout.as_deref() == Some("progressive") {
                        t.layout = None;
                    }
                    match t.layout.as_deref() {
                        None => {}
                        Some("interlaced") => {}
                        Some(other) => {
                            return Err(invalid(format!(
                                "Track File {:?}: layout {other:?}; known: progressive, \
                                 interlaced",
                                t.role
                            )))
                        }
                    }
                    if t.showcase == Some(true) {
                        let p = TrackFile::picture_j2k(a)
                            .width(t.width.expect("set"))
                            .height(t.height.expect("set"))
                            .bit_depth(bits)
                            .color(if t.color.as_deref() == Some("rgb") {
                                ColorModel::Rgb444
                            } else {
                                ColorModel::YCbCr422
                            })
                            .ht(t.ht == Some(true));
                        if p.showcase_card().is_none() {
                            return Err(invalid(format!(
                                "Track File {:?}: {}",
                                t.role,
                                p.no_card()
                            )));
                        }
                    }
                }
                "aces" => {
                    for (f, set) in [
                        ("encryption", t.encryption.is_some()),
                        ("app", t.app.is_some()),
                        ("bits", t.bits.is_some()),
                        ("color", t.color.is_some()),
                        ("ht", t.ht.is_some()),
                        ("layout", t.layout.is_some()),
                        ("channels", t.channels.is_some()),
                    ] {
                        not_for(f, set)?;
                    }
                    t.width = Some(t.width.unwrap_or(1920));
                    t.height = Some(t.height.unwrap_or(1080));
                    for (what, n) in [("width", t.width), ("height", t.height)] {
                        if n == Some(0) {
                            return Err(invalid(format!("Track File {:?}: {what} 0", t.role)));
                        }
                    }
                }
                "audio" | "timed-text" | "isxd" | "iab" | "sadm" | "adm" | "anc" | "cdp"
                | "mpeg" => {
                    if let Some(m) = &t.encryption {
                        // ST 429-6 wraps each element in an Encrypted
                        // Triplet, each ISXD frame. Not an IAB clip: its
                        // index points at each edit unit inside the one
                        // element, and §10.3 asks each entry to point at a
                        // triplet.
                        if t.kind != "isxd"
                            || crate::crypt::Mode::parse(m) != Some(crate::crypt::Mode::Aes)
                        {
                            return Err(invalid(format!(
                                "Track File {:?}: encryption {m:?}; built for picture (aes, \
                                 integrity) and ISXD (aes) Track Files",
                                t.role
                            )));
                        }
                    }
                    for (f, set) in [
                        ("app", t.app.is_some()),
                        ("width", t.width.is_some()),
                        ("height", t.height.is_some()),
                        ("bits", t.bits.is_some()),
                        ("color", t.color.is_some()),
                        ("ht", t.ht.is_some()),
                        ("layout", t.layout.is_some()),
                    ] {
                        not_for(f, set)?;
                    }
                    if t.kind == "audio" || t.kind == "adm" {
                        let ch = t.channels.unwrap_or(2);
                        if ch != 2 && ch != 6 {
                            return Err(invalid(format!(
                                "Track File {:?}: {ch} channels; 2 and 6 are built",
                                t.role
                            )));
                        }
                        t.channels = Some(ch);
                    } else {
                        not_for("channels", t.channels.is_some())?;
                    }
                }
                other => {
                    return Err(invalid(format!(
                        "Track File {:?}: kind {other:?}; known: picture, audio, timed-text, \
                         isxd, iab, sadm, adm, aces, anc, cdp, mpeg",
                        t.role
                    )))
                }
            }
        }
        let kinds_of = |n: usize| -> Vec<&str> {
            r.cpls[n]
                .track_files
                .iter()
                .flat_map(|g| g.split(['+', '|']))
                .filter_map(|role| r.track_files.iter().find(|t| t.role == role))
                .map(|t| t.kind.as_str())
                .collect()
        };
        let mut opls = r.opls.clone();
        for o in &mut opls {
            if o.cpl >= r.cpls.len() {
                return Err(invalid(format!("OPL of CPL {}: no such CPL", o.cpl)));
            }
            if o.macros.is_empty() {
                o.macros = OplMacro::DEFAULT.iter().map(|m| m.to_string()).collect();
            }
            let kinds = kinds_of(o.cpl);
            for name in &o.macros {
                let m = OplMacro::from_name(name).ok_or_else(|| {
                    invalid(format!(
                        "OPL macro {name:?}; known: decode, crop, scale, encode, audio, preset"
                    ))
                })?;
                let needs = match m.needs() {
                    Some(EssenceKind::Picture) => Some("picture"),
                    Some(EssenceKind::Audio) => Some("audio"),
                    _ => None,
                };
                if let Some(k) = needs.filter(|k| !kinds.contains(k)) {
                    return Err(invalid(format!(
                        "OPL macro {name:?}: CPL {} plays no {k} Track File",
                        o.cpl
                    )));
                }
            }
            if o.macros.len() > 1 && o.macros.iter().any(|m| m == "preset") {
                return Err(invalid(
                    "an OPL with a preset macro has no other macros (ST 2067-100 Annex B)",
                ));
            }
        }
        r.opls = opls;
        let mut sidecar_roles = std::collections::BTreeSet::new();
        for s in &r.scms {
            if s.sidecars.is_empty() {
                return Err(invalid("an [[scm]] needs at least one [[scm.sidecar]]"));
            }
            for sc in &s.sidecars {
                check_name(&sc.role)?;
                if !sidecar_roles.insert(sc.role.clone()) {
                    return Err(invalid(format!("sidecar role {:?} twice", sc.role)));
                }
                if let Some(c) = sc.cpls.iter().find(|c| **c >= r.cpls.len()) {
                    return Err(invalid(format!("sidecar {:?}: no CPL {c}", sc.role)));
                }
            }
        }
        let mut kinds = std::collections::BTreeSet::new();
        for s in &r.signed {
            match s.as_str() {
                "cpl" | "pkl" => {}
                "scm" if !r.scms.is_empty() => {}
                "scm" => return Err(invalid("signed scm: the recipe has no [[scm]]")),
                other => return Err(invalid(format!("signed {other:?}; known: cpl, pkl, scm"))),
            }
            if !kinds.insert(s.as_str()) {
                return Err(invalid(format!("signed {s:?} twice")));
            }
        }
        if let Some(v) = &r.volumes {
            if !(2..=16).contains(&v.count) {
                return Err(invalid(format!(
                    "volumes: count {} (2 to 16; one volume needs no [volumes])",
                    v.count
                )));
            }
            let check = |role: &str, vol: u32| -> Result<(), RecipeError> {
                if !r.track_files.iter().any(|t| t.role == role) {
                    return Err(invalid(format!(
                        "volumes: no Track File {role:?} in the recipe"
                    )));
                }
                if !(1..=v.count).contains(&vol) {
                    return Err(invalid(format!(
                        "volumes: Track File {role:?} on volume {vol}, not 1 to {}",
                        v.count
                    )));
                }
                Ok(())
            };
            for (role, vol) in &v.place {
                check(role, *vol)?;
            }
            for (role, vols) in &v.split {
                if vols.len() < 2 {
                    return Err(invalid(format!(
                        "volumes: Track File {role:?} split into fewer than 2 chunks"
                    )));
                }
                if v.place.contains_key(role) {
                    return Err(invalid(format!(
                        "volumes: Track File {role:?} both placed and split"
                    )));
                }
                for vol in vols {
                    check(role, *vol)?;
                }
            }
        }
        if let Some(sup) = &r.supplemental {
            let bad = |why: String| Err(invalid(format!("supplemental: {why}")));
            if r.volumes.is_some()
                || !r.opls.is_empty()
                || !r.scms.is_empty()
                || !r.signed.is_empty()
            {
                return bad(
                    "not built with [volumes], [[opl]], [[scm]] or signed documents".into(),
                );
            }
            let mut cpls = std::collections::BTreeSet::new();
            for n in &sup.cpls {
                if *n >= r.cpls.len() {
                    return bad(format!("no CPL {n}"));
                }
                if !cpls.insert(*n) {
                    return bad(format!("CPL {n} twice"));
                }
            }
            if cpls.is_empty() || cpls.len() == r.cpls.len() {
                return bad("each package needs at least one CPL".into());
            }
            let mut roles = std::collections::BTreeSet::new();
            for role in sup.track_files.iter().chain(&sup.lists).chain(&sup.copies) {
                if !r.track_files.iter().any(|t| t.role == *role) {
                    return bad(format!("no Track File {role:?} in the recipe"));
                }
                if !roles.insert(role) {
                    return bad(format!("Track File {role:?} twice"));
                }
            }
            // A CPL of the original plays only the original's Track Files.
            for (n, c) in r.cpls.iter().enumerate() {
                if cpls.contains(&n) {
                    continue;
                }
                if let Some(role) = sup.track_files.iter().find(|role| plays(c, role)) {
                    return bad(format!(
                        "CPL {n} of the original plays {role:?} of the supplemental package"
                    ));
                }
            }
        }
        for m in &r.mutations {
            parse_mutation(m, &r)?;
        }
        Ok(r)
    }

    /// The first 8 hex digits of the SHA-256 of the normalized recipe.
    pub fn hash(&self) -> Result<String, RecipeError> {
        let n = self.normalized()?;
        let mut text = String::new();
        canonical(
            &serde_json::to_value(&n).expect("a recipe serializes"),
            &mut text,
        );
        Ok(Sha256::digest(text.as_bytes())[..4]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect())
    }

    /// The case name: its `case` (the path of a committed recipe under
    /// `corpus/recipes/` without `.toml`), else its `name`.
    pub fn case_name(&self) -> Result<String, RecipeError> {
        self.normalized()?;
        Ok(self.case.clone().unwrap_or_else(|| self.name.clone()))
    }

    /// The case name and recipe hash.
    pub fn case(&self) -> Result<Case, RecipeError> {
        Ok(Case {
            name: self.case_name()?,
            hash: self.hash()?,
        })
    }

    /// Write the recipe as `<dir>/<case name>.toml` (a committed recipe in
    /// its folder); returns the case name.
    pub fn save(&self, dir: impl AsRef<Path>) -> Result<String, RecipeError> {
        let name = self.case_name()?;
        let path = dir.as_ref().join(format!("{name}.toml"));
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| RecipeError::Io(e.to_string()))?;
        }
        std::fs::write(&path, self.to_toml()).map_err(|e| RecipeError::Io(e.to_string()))?;
        Ok(name)
    }

    /// A built-in preset: `<application>-<variant…>` (`base` for none),
    /// e.g. `app2e2020-uhd-pcm51` or `app2e2020-idx-missing`. Variant
    /// tokens: `uhd`, `rgb`/`ycc`, `b12`, `p25`/`p5994`, `ht`, `pcm51`,
    /// `nott` (no timed text), and one mutation: `kag512`, `idx-missing`,
    /// `idx-lead`, `idx-footer`, `rip-missing`, `header-open`,
    /// `rate-mismatch` (the picture's edit rate, sample rate and index edit
    /// rate 25/1 under a 24/1 CPL), `index-rate-mismatch` (the index edit
    /// rate alone), `mcatitle-missing`; `opl` (an Output Profile List
    /// of the CPL with every macro but `preset`) and `scm` (a Sidecar
    /// Composition Map with one sidecar asset, `notes`); and `isxd`, `iab`,
    /// `sadm` and `adm` (an ISXD, IAB, MGA S-ADM or ADM Audio Track File,
    /// its role the kind, after the others); `picture2`, `isxd2`, `iab2`,
    /// `sadm2`, `adm2` (a second Track File of that kind, played after the
    /// first in its Sequence); `signed-cpl`, `signed-pkl`, `signed-scm`
    /// (the document signed with TEST-ONLY keys, see [`crate::sign`]);
    /// `encrypted`, `integrity` (the picture in Encrypted Triplets, see
    /// [`crate::crypt`]); `isxd-encrypted` (an ISXD Track File as `isxd`, its
    /// elements in Encrypted Triplets); `showcase` (two seconds of a title
    /// card you can look at and a tone per audio channel, see
    /// [`crate::showcase`]). The name is the preset; the case is
    /// `presets/<preset>` (`showcase/<preset>` for those of
    /// [`crate::rule_cases::SHOWCASE_PRESETS`]) when `seed` is the seed it
    /// is committed with ([`crate::rule_cases::committed_preset`]), none
    /// otherwise.
    pub fn preset(preset: &str, seed: u64) -> Result<Recipe, RecipeError> {
        let parts: Vec<&str> = preset.split('-').collect();
        let a = app(parts[0])?;
        let mut picture = TrackSpec {
            role: "picture".into(),
            kind: "picture".into(),
            app: None,
            width: None,
            height: None,
            bits: None,
            color: None,
            ht: None,
            layout: None,
            rate: None,
            frames: None,
            channels: None,
            encryption: None,
            showcase: None,
        };
        let mut audio = TrackSpec {
            role: "audio".into(),
            kind: "audio".into(),
            ..picture.clone()
        };
        let mut tt = true;
        let mut with_audio = true;
        let mut extra = Vec::new();
        let mut split: Vec<String> = Vec::new();
        let mut mutations = Vec::new();
        let mut opls = Vec::new();
        let mut scms = Vec::new();
        let mut signed = Vec::new();
        let mut stereo = false;
        let mut unplayed = false;
        let mut unplayed_anc = false;
        let mut unplayed_mpeg = false;
        let mut encrypted_extra: Vec<String> = Vec::new();
        let mut showcase = false;
        let m = |field: &str, value: &str| MutationSpec {
            target: format!("trackfile/picture/{field}"),
            value: value.into(),
        };
        let tokens = &parts[1..];
        if tokens.is_empty() {
            return Err(invalid(format!(
                "preset {preset:?} has no variant (use base)"
            )));
        }
        let mut i = 0;
        while i < tokens.len() {
            let two = tokens.get(i + 1).map(|n| format!("{}-{n}", tokens[i]));
            let three = tokens
                .get(i + 2)
                .map(|n| format!("{}-{n}", two.as_deref().unwrap()));
            let (tok, used) = match (three.as_deref(), two.as_deref()) {
                (Some("index-rate-mismatch"), _) => ("index-rate-mismatch".to_string(), 3),
                (
                    _,
                    Some(
                        t @ ("idx-missing" | "idx-lead" | "idx-footer" | "rip-missing"
                        | "header-open" | "rate-mismatch" | "mcatitle-missing" | "signed-cpl"
                        | "signed-pkl" | "signed-scm" | "unplayed-anc" | "unplayed-mpeg"
                        | "isxd-encrypted"),
                    ),
                ) => (t.to_string(), 2),
                _ => (tokens[i].to_string(), 1),
            };
            match tok.as_str() {
                "base" if tokens.len() == 1 => {}
                "uhd" => {
                    picture.width = Some(3840);
                    picture.height = Some(2160);
                }
                "rgb" => picture.color = Some("rgb".into()),
                "ycc" => picture.color = Some("ycc".into()),
                "b12" => picture.bits = Some(12),
                "p25" => picture.rate = Some("25/1".into()),
                "p5994" => picture.rate = Some("60000/1001".into()),
                // Interlaced at 25 frames per second: two fields a frame,
                // ST 422 I1.
                "i25" => {
                    picture.rate = Some("25/1".into());
                    picture.layout = Some("interlaced".into());
                }
                "ht" => picture.ht = Some(true),
                "pcm51" => audio.channels = Some(6),
                "encrypted" => picture.encryption = Some("aes".into()),
                "integrity" => picture.encryption = Some("integrity".into()),
                // An ISXD Track File (as `isxd`) encrypted with AES-128.
                k @ "isxd-encrypted" => {
                    let kind = k.trim_end_matches("-encrypted").to_string();
                    encrypted_extra.push(kind.clone());
                    extra.push(kind);
                }
                "nott" => tt = false,
                // A title card you can look at and a tone per audio
                // channel, for two seconds ([`crate::showcase`]).
                "showcase" => showcase = true,
                // No audio Track File: with `nott`, a package of picture
                // alone, small enough to hold minutes of it.
                "noaudio" => with_audio = false,
                // A Track File of the kind in a Virtual Track of its own
                // (`audiob`: a second audio Virtual Track).
                k @ ("isxd" | "iab" | "sadm" | "adm" | "anc" | "cdp" | "audiob") => {
                    extra.push(k.to_string())
                }
                // A second Track File of the kind, played after the first in
                // its Sequence: the first two thirds, the second the rest.
                k @ ("sadm2" | "adm2" | "picture2" | "isxd2" | "iab2" | "audio2") => {
                    split.push(k.to_string())
                }
                // The picture a stereoscopic pair: a second picture Track
                // File the right eye of each Resource (ST 2067-2 Annex C).
                "stereo" => stereo = true,
                // An audio Track File of the package no CPL plays.
                "unplayed" => unplayed = true,
                // An Ancillary Data Track File of ST 436-1 ANC packets in
                // the package that no CPL plays.
                "unplayed-anc" => unplayed_anc = true,
                // An MPEG-2 video Track File (ST 381-1) in the package that
                // no CPL plays.
                "unplayed-mpeg" => unplayed_mpeg = true,
                // The audio's soundfield group in a group of soundfield
                // groups (Main Program, ST 2067-2 §5.3.6.4).
                "gosg" => mutations.push(MutationSpec {
                    target: "trackfile/audio/group_of_soundfield_groups".into(),
                    value: "main".into(),
                }),
                // A font the timed text document uses, carried as an
                // Ancillary Resource (ST 2067-2 §5.4.6).
                "ttfont" => {
                    mutations.push(MutationSpec {
                        target: "trackfile/timed-text/timed_text_resource".into(),
                        value: "font Monoid".into(),
                    });
                    mutations.push(MutationSpec {
                        target: "trackfile/timed-text/essence".into(),
                        value: "replace:<p begin==><p tts:fontFamily=\"Monoid\" begin=".into(),
                    });
                }
                "opl" => opls.push(OplRecipe {
                    cpl: 0,
                    macros: Vec::new(),
                }),
                "scm" => scms.push(ScmRecipe {
                    sidecars: vec![SidecarRecipe {
                        role: "notes".into(),
                        cpls: Vec::new(),
                    }],
                }),
                "signed-cpl" => signed.push("cpl".to_string()),
                "signed-pkl" => signed.push("pkl".to_string()),
                "signed-scm" => signed.push("scm".to_string()),
                "kag512" => mutations.push(m("kag_size", "512")),
                "idx-missing" => mutations.push(m("index", "missing")),
                "idx-lead" => mutations.push(m("index", "lead")),
                "idx-footer" => mutations.push(m("index", "footer")),
                "rip-missing" => mutations.push(m("random_index_pack", "false")),
                "header-open" => mutations.push(m("header_status", "open-incomplete")),
                "rate-mismatch" => {
                    mutations.push(m("item/TimelineTrack/EditRate", "rational:25/1"));
                    mutations.push(m("item/descriptor/SampleRate", "rational:25/1"));
                    mutations.push(m("index_edit_rate", "25/1"));
                }
                "index-rate-mismatch" => mutations.push(m("index_edit_rate", "25/1")),
                "mcatitle-missing" => mutations.push(MutationSpec {
                    target: "trackfile/audio/item/SoundfieldGroupLabelSubDescriptor/MCATitle"
                        .into(),
                    value: "remove".into(),
                }),
                other => {
                    return Err(invalid(format!(
                        "preset {preset:?}: unknown variant {other:?}"
                    )))
                }
            }
            i += used;
        }
        // Application #5: an ACES Image Track File (ST 2067-50:2018 §8).
        if a == App::App5 {
            picture.kind = "aces".into();
        }
        audio.rate = picture.rate.clone();
        let mut track_files = vec![picture, audio];
        if tt {
            track_files.push(TrackSpec {
                role: "timed-text".into(),
                kind: "timed-text".into(),
                rate: track_files[0].rate.clone(),
                ..track_files[1].clone()
            });
            track_files[2].channels = None;
        }
        for role in extra {
            let kind = if role == "audiob" {
                "audio".to_string()
            } else {
                role.clone()
            };
            track_files.push(TrackSpec {
                role,
                channels: (kind == "adm" || kind == "audio").then_some(2),
                encryption: encrypted_extra.contains(&kind).then(|| "aes".into()),
                kind,
                rate: track_files[0].rate.clone(),
                ..track_files[1].clone()
            });
        }
        if unplayed {
            track_files.push(TrackSpec {
                role: "unplayed".into(),
                ..track_files[1].clone()
            });
        }

        if unplayed_anc {
            track_files.push(TrackSpec {
                role: "anc".into(),
                kind: "anc".into(),
                channels: None,
                rate: track_files[0].rate.clone(),
                ..track_files[1].clone()
            });
        }

        if unplayed_mpeg {
            track_files.push(TrackSpec {
                role: "mpeg".into(),
                kind: "mpeg".into(),
                channels: None,
                rate: track_files[0].rate.clone(),
                ..track_files[1].clone()
            });
        }

        let mut roles: Vec<String> = track_files
            .iter()
            .map(|t| t.role.clone())
            .filter(|r| {
                r != "unplayed" && !(unplayed_anc && r == "anc") && !(unplayed_mpeg && r == "mpeg")
            })
            .collect();
        if stereo {
            let mut right = track_files[0].clone();
            right.role = "picture2".into();
            track_files.push(right);
            roles[0] = "picture|picture2".into();
        }
        for second in split {
            let first = second.trim_end_matches('2').to_string();
            let at = track_files
                .iter()
                .position(|t| t.role == first)
                .ok_or_else(|| invalid(format!("preset {preset:?}: {second} without {first}")))?;
            let total = if track_files[at]
                .rate
                .as_deref()
                .is_some_and(|r| r.ends_with("/1001"))
            {
                5
            } else {
                3
            };
            track_files[at].frames = Some(total - 1);
            let mut t = track_files[at].clone();
            t.role = second.clone();
            t.frames = Some(1);
            track_files.push(t);
            let g = roles.iter_mut().find(|r| **r == first).expect("listed");
            *g = format!("{first}+{second}");
        }
        if !with_audio {
            track_files.retain(|t| t.role != "audio");
            roles.retain(|r| r != "audio");
        }
        if showcase {
            for t in &mut track_files {
                // Two seconds: 48 frames at 24 fps.
                let q = rate(t.rate.as_deref().unwrap_or("24/1"))?;
                t.frames = Some((2 * q.num as u64).div_ceil(q.den as u64));
                if t.kind == "picture" || t.kind == "audio" {
                    t.showcase = Some(true);
                }
            }
        }

        let recipe = Recipe {
            format: FORMAT,
            name: preset.to_string(),
            case: (crate::rule_cases::committed_preset(preset) == Some(seed)).then(|| {
                let folder = if crate::rule_cases::SHOWCASE_PRESETS
                    .iter()
                    .any(|(n, _)| *n == preset)
                {
                    "showcase"
                } else {
                    "presets"
                };
                format!("{folder}/{preset}")
            }),
            seed,
            description: crate::readme::preset_description(preset)
                .unwrap_or_default()
                .to_string(),
            expect: crate::rule_cases::preset_expect(preset),
            core: None,
            cpls: vec![CplRecipe {
                app: app_name(a).into(),
                track_files: roles,
            }],
            track_files,
            opls,
            scms,
            signed,
            volumes: None,
            supplemental: None,
            mutations,
        };
        recipe.normalized()?;
        Ok(recipe)
    }
}

/// A mutation, parsed.
enum Mutation {
    /// The Track File role and what to do to it.
    Track(String, Change),
    Xml(XmlEdit),
    /// A change to a certificate a signed document is signed with.
    Cert(Doc, crate::sign::CertEdit),
    /// A change to the files of the package as written.
    Package(crate::imp::PackageEdit),
}

/// What to do to a Track File.
enum Change {
    /// A change to every JPEG 2000 codestream of a picture Track File, or
    /// to that of one essence element.
    Codestream(Option<usize>, crate::j2k::CodestreamEdit),
    Status(Which, PartitionStatus),
    OperationalPattern(Ul),
    EssenceContainers(Vec<Ul>),
    HeaderEssenceContainers(Vec<Ul>),
    RunIn(Vec<u8>),
    ElementLength(BerLength),
    Elements(usize),
    SecondContainer(usize),
    Essence(String, String),
    EssenceKey(Ul),
    /// `.0` added to the Stream Offset of every Index Entry from entry
    /// `.1` on.
    IndexShift(i64, usize),
    /// A header code of every IA frame of an IAB Track File, or of frame
    /// `.0` only: SampleRate, BitDepth or FrameRate set to `.2`.
    IabFrame(Option<usize>, crate::track_file::IabField, u8),
    /// A change to the sub-elements of every IAFrame, or of frame `.0`
    /// only.
    IabSub(Option<usize>, crate::track_file::IabSubEdit),
    /// A new sub-descriptor of class `.0` with the items of the first
    /// `.1` set, its own InstanceID (and MCALinkID), added to the File
    /// Descriptor's SubDescriptors.
    AddSubDescriptor(String, String),
    /// A new sub-descriptor of class `.0` with only its InstanceID, added
    /// to the File Descriptor's SubDescriptors.
    AddBareSubDescriptor(String),
    /// A timed text Ancillary Resource (ST 429-5 §5.3, ST 2067-2 §5.4.5,
    /// §5.4.6): a DCTimedTextResourceSubDescriptor and the resource in a
    /// Generic Stream partition of its own.
    TimedTextResource(crate::track_file::TimedTextResource),
    /// Every set of class `.0` left out of the header metadata (of the
    /// header and the footer partition alike).
    RemoveSet(String),
    /// A copy of the `.1`-th set of class `.0` with its own InstanceID,
    /// right after it in the header metadata (so it is set `.1 + 1` of
    /// its class). Nothing references the copy.
    CopySet(String, usize),
    /// The File Descriptor's set key becomes that of class `.0`.
    DescriptorClass(String),
    /// The Flags byte of every Index Entry.
    IndexFlags(u8),
    /// The bytes of Generic Stream resource `.0` (from 0).
    GenericStreamData(usize, Vec<u8>),
    /// The value of essence element `.0` (from 0): replaced by `.2`, or
    /// with `.2` appended when `.1`.
    EssenceElement(usize, bool, Vec<u8>),
    /// The ACES Target Frame and its sub-descriptor written `.0` times.
    TargetFrames(usize),
    /// The Track File built at another edit rate (before the others).
    Rate(Rate),
    /// A change to the Encrypted Triplets (applied when they are made).
    Encryption(TripletEdit),
    /// The picture built with another width or height (before the others).
    Width(u32),
    Height(u32),
    /// The picture built interlaced (`true`) or progressive (before the
    /// others).
    Layout(bool),
    /// The Track File built with another duration (before the others).
    Frames(u64),
    /// Audio: the Track File built at another sample rate (before the
    /// others).
    SampleRate(u32),
    /// Audio: its soundfield group in a group of soundfield groups (Main
    /// Program, ST 2067-2 §5.3.6.4).
    GroupOfGroups,
    /// A Filler component in the Sequence of the Top-Level File Package.
    Filler,
    /// The essence written in this many body partitions, each followed by
    /// its index table partition.
    EssencePartitions(usize),
    /// The essence written in body partitions of these edit units each.
    PartitionUnits(Vec<usize>),
    /// Essence element `.0` (from 0) written with the key `.1`.
    ElementKey(usize, Ul),
    /// A Generic Container system item in front of each essence element.
    SystemItem,
    /// A system item in front of each essence element, its System
    /// Metadata Pack carrying a timecode.
    SystemItemTimecode,
    /// The VBR index lists only the first `.0` essence elements.
    IndexUnits(usize),
    /// A constant bit rate index written with an index entry per edit
    /// unit (no EditUnitByteCount).
    IndexEntries,
    /// The index written as a constant bit rate index of this
    /// EditUnitByteCount (no index entries).
    IndexCbr(u32),
    /// A Locator set (`.0`: NetworkLocator or TextLocator) whose item
    /// `.1` is the text `.2`, referenced by the File Descriptor's
    /// Locators.
    Locator(&'static str, &'static str, String),
    /// The File Descriptor in a Multiple Descriptor, which the Top-Level
    /// File Package references instead.
    MultipleDescriptor,
    /// A second Material Package, a copy of the first with its own
    /// identity, tracks, Sequences and Source Clips, in the Content
    /// Storage.
    SecondMaterialPackage,
    /// A second Source Package, a copy of the Top-Level File Package with
    /// its own identity, tracks, Sequences and Source Clips and without a
    /// Descriptor item, in the Content Storage: no Material Package
    /// references it (a Lower-Level Source Package).
    LowerLevelPackage,
    /// A descriptive metadata track in the Top-Level File Package: a
    /// Static Track (`.0` true) or an Event Track over the whole file,
    /// whose Sequence holds one DM Segment (DescriptiveMarker) of the
    /// framework set with key `.1`; `None`: a track without a Sequence
    /// (no TrackSegment item), and no sets below it.
    DmTrack(bool, Option<Ul>),
    Omit,
    /// Listed in the Packing List, Asset Map and CPLs, but its file is not
    /// written.
    OmitFile,
    FileName(String),
    Content(Vec<u8>),
    Klv(KlvChange),
    Kag(u32),
    Index(Option<IndexPlacement>),
    IndexEditRate(Rate),
    Rip(bool),
    Footer(bool),
    FooterHeaderMetadata(bool),
    Header(PartitionStatus),
    Item {
        set: String,
        /// `None`: every set of that class.
        instance: Option<usize>,
        element: String,
        value: ItemValue,
    },
}

/// A change to the Encrypted Triplets of a Track File.
enum TripletEdit {
    PlaintextOffset(u64),
    SourceKey(Ul),
    Link(usize, crate::crypt::Link),
    TrackFileId(usize, uuid::Uuid),
    SequenceNumber(usize, u64),
    NoIntegrityItems,
    MicLen(usize),
    OtherMicKey,
    B128MicKey,
    NoPadding,
}

impl TripletEdit {
    fn apply(self, e: &mut crate::crypt::TripletEdits) {
        match self {
            TripletEdit::PlaintextOffset(n) => e.plaintext_offset = Some(n),
            TripletEdit::SourceKey(k) => e.source_key = Some(k),
            TripletEdit::Link(k, l) => e.links.push((k, l)),
            TripletEdit::TrackFileId(k, id) => e.track_file_ids.push((k, id)),
            TripletEdit::SequenceNumber(k, n) => e.sequence_numbers.push((k, n)),
            TripletEdit::NoIntegrityItems => e.no_integrity_items = true,
            TripletEdit::MicLen(n) => e.mic_len = Some(n),
            TripletEdit::OtherMicKey => e.other_mic_key = true,
            TripletEdit::B128MicKey => e.b128_mic_key = true,
            TripletEdit::NoPadding => e.no_padding = true,
        }
    }
}

/// The new value of a local set item.
enum ItemValue {
    Remove,
    Bytes(Vec<u8>),
    /// These bytes written over the item's value from this offset.
    Patch(usize, Vec<u8>),
    /// A batch of the InstanceIDs of these sets (`<Set>#<k>`).
    Refs(Vec<(String, usize)>),
    /// The value of item `.2` of the `.1`-th set of class `.0`.
    CopyOf(String, usize, String),
    /// A second item with the same local tag and value, after the set's
    /// other items (a set that holds the item twice).
    Repeat,
}

#[derive(Clone, Copy)]
enum Which {
    Body,
    Footer,
}

/// A KLV edit with selectors by symbol.
enum KlvChange {
    Remove(String),
    Duplicate(String),
    MoveAfter(String, String),
    Partition(Option<usize>, PartitionField, u64),
    Rip(usize, u64),
    RipBodySid(usize, u32),
    RipRemove(usize),
    RipSwap(usize, usize),
    /// Index table segment, local tag.
    IndexItemRemove(usize, u16),
    /// Index table segment, local tag, and the bytes written over its
    /// value from an offset (the whole value from 0 with `hex:`).
    IndexItemPatch(usize, u16, usize, Vec<u8>, bool),
    /// The item, and the bytes of its BER long-form length field.
    LongBer(String, u8),
    PartitionKey(Option<usize>, Ul),
    /// The item, the length, and whether it is that many bytes more than
    /// the item holds.
    DeclaredLength(String, u64, bool),
    /// A Primer Pack entry, by its local tag.
    Primer(u16, crate::edit::PrimerChange),
}

pub(crate) fn hex(h: &str) -> Option<Vec<u8>> {
    if !h.len().is_multiple_of(2) {
        return None;
    }
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).ok())
        .collect()
}

fn status(v: &str) -> Option<PartitionStatus> {
    Some(match v {
        "open-incomplete" => PartitionStatus::OpenIncomplete,
        "closed-incomplete" => PartitionStatus::ClosedIncomplete,
        "open-complete" => PartitionStatus::OpenComplete,
        "closed-complete" => PartitionStatus::ClosedComplete,
        _ => return None,
    })
}

pub(crate) fn parse_xml_mutation(
    m: &MutationSpec,
    r: &Recipe,
) -> Result<Option<XmlEdit>, RecipeError> {
    let bad = |why: &str| invalid(format!("mutation {:?} = {:?}: {why}", m.target, m.value));
    let (doc, element) = if let Some(rest) = m.target.strip_prefix("cpl/") {
        let (n, e) = rest
            .split_once('/')
            .ok_or_else(|| bad("cpl/<n>/<Element>"))?;
        let n: usize = n.parse().map_err(|_| bad("CPL number"))?;
        if n >= r.cpls.len() {
            return Err(bad("no CPL of that number"));
        }
        (Doc::Cpl(n), e)
    } else if let Some(rest) = m.target.strip_prefix("opl/") {
        let (n, e) = rest
            .split_once('/')
            .ok_or_else(|| bad("opl/<n>/<Element>"))?;
        let n: usize = n.parse().map_err(|_| bad("OPL number"))?;
        if n >= r.opls.len() {
            return Err(bad("no OPL of that number"));
        }
        (Doc::Opl(n), e)
    } else if let Some(rest) = m.target.strip_prefix("scm/") {
        let (n, e) = rest
            .split_once('/')
            .ok_or_else(|| bad("scm/<n>/<Element>"))?;
        let n: usize = n.parse().map_err(|_| bad("SCM number"))?;
        if n >= r.scms.len() {
            return Err(bad("no SCM of that number"));
        }
        (Doc::Scm(n), e)
    } else if let Some(e) = m.target.strip_prefix("pkl/") {
        (Doc::Pkl, e)
    } else if let Some(e) = m.target.strip_prefix("assetmap/") {
        (Doc::AssetMap, e)
    } else if let Some(rest) = m.target.strip_prefix("supplemental/") {
        if r.supplemental.is_none() {
            return Err(bad("the recipe has no [supplemental]"));
        }
        if let Some(e) = rest.strip_prefix("pkl/") {
            (Doc::SupplementalPkl, e)
        } else if let Some(e) = rest.strip_prefix("assetmap/") {
            (Doc::SupplementalAssetMap, e)
        } else {
            return Err(bad(
                "supplemental/pkl/<Element> or supplemental/assetmap/<Element>",
            ));
        }
    } else {
        return Ok(None);
    };
    let (element, occurrence) = match element.split_once('#') {
        Some((e, k)) => (e, k.parse().map_err(|_| bad("#<k> is not a number"))?),
        None => (element, 0),
    };
    if element.is_empty() || element.contains(['/', '<', '>', ' ']) {
        return Err(bad("not an element name"));
    }
    let v = m.value.as_str();
    let op = if v == "remove" {
        XmlOp::Remove
    } else if let Some((el, k)) = v.strip_prefix("text-of:").map(|t| match t.split_once('#') {
        Some((el, k)) => (el, k.parse().ok()),
        None => (t, Some(0)),
    }) {
        let k = k.filter(|_| !el.is_empty()).ok_or_else(|| {
            invalid(format!(
                "mutation {:?} = {:?}: text-of:<Element>#<k>",
                m.target, m.value
            ))
        })?;
        XmlOp::TextOf(el.to_string(), k)
    } else if let Some(t) = v.strip_prefix("text:") {
        XmlOp::Text(t.to_string())
    } else if let Some(t) = v.strip_prefix("insert-after:") {
        XmlOp::InsertAfter(t.to_string())
    } else if let Some(t) = v.strip_prefix("insert-before:") {
        XmlOp::InsertBefore(t.to_string())
    } else if v == "duplicate" {
        XmlOp::Duplicate
    } else if let Some(t) = v.strip_prefix("attr:") {
        let (name, value) = t
            .split_once('=')
            .ok_or_else(|| bad("attr:<name>=<value>"))?;
        XmlOp::Attr(name.to_string(), value.to_string())
    } else if let Some(t) = v
        .strip_prefix("rename:")
        .filter(|t| !t.is_empty() && !t.contains(['/', '<', '>', ' ']))
    {
        XmlOp::Rename(t.to_string())
    } else {
        return Err(bad(
            "value is remove, duplicate, text:, insert-after:, insert-before:, attr: or \
             rename:",
        ));
    };
    Ok(Some(XmlEdit {
        doc,
        element: element.to_string(),
        occurrence,
        op,
    }))
}

/// A `package/<what>` mutation of value `v`.
fn parse_package_edit(what: &str, v: &str) -> Result<crate::imp::PackageEdit, &'static str> {
    use crate::imp::PackageEdit;
    // A file of the package: a relative path of plain names.
    let file = |s: &str| {
        let s = s.trim();
        (!s.is_empty()
            && !s.starts_with('/')
            && !s.contains(['\\', ':'])
            && s.split('/').all(|p| !p.is_empty() && p != "." && p != ".."))
        .then(|| s.to_string())
    };
    let pair = |v: &str| {
        let (from, to) = v.split_once("->")?;
        Some((file(from)?, file(to)?)).filter(|(f, t)| f != t)
    };
    match what {
        "volindex" => match v {
            "omit" => Ok(PackageEdit::OmitVolindex),
            _ => v
                .strip_prefix("truncate:")
                .and_then(|n| n.parse().ok())
                .map(PackageEdit::TruncateVolindex)
                .ok_or("value is omit or truncate:<n>"),
        },
        "rename" => pair(v)
            .map(|(f, t)| PackageEdit::Rename(f, t))
            .ok_or("value is <file> -> <new name>"),
        "copy" => pair(v)
            .map(|(f, t)| PackageEdit::Copy(f, t))
            .ok_or("value is <file> -> <name of the copy>"),
        "folder_name" => file(v)
            .filter(|n| !n.contains('/'))
            .map(PackageEdit::FolderName)
            .ok_or("value is a folder name"),
        _ => Err("package/volindex, package/rename, package/copy or package/folder_name"),
    }
}

fn parse_mutation(m: &MutationSpec, r: &Recipe) -> Result<Mutation, RecipeError> {
    if let Some((doc, path)) = m.target.split_once("/cert/") {
        let bad = |why: &str| invalid(format!("mutation {:?} = {:?}: {why}", m.target, m.value));
        let doc = match doc {
            "pkl" => Doc::Pkl,
            d => match d.split_once('/') {
                Some(("cpl", n)) => Doc::Cpl(n.parse().map_err(|_| bad("CPL number"))?),
                Some(("scm", n)) => Doc::Scm(n.parse().map_err(|_| bad("SCM number"))?),
                _ => return Err(bad("cpl/<n>/cert/, pkl/cert/ or scm/<n>/cert/")),
            },
        };
        let kind = match doc {
            Doc::Cpl(n) if n < r.cpls.len() => "cpl",
            Doc::Scm(n) if n < r.scms.len() => "scm",
            Doc::Pkl => "pkl",
            _ => return Err(bad("no such document")),
        };
        if !r.signed.iter().any(|s| s == kind) {
            return Err(bad("the document is not signed"));
        }
        let edit = crate::sign::CertEdit::parse(path, &m.value).map_err(|e| bad(&e))?;
        return Ok(Mutation::Cert(doc, edit));
    }
    if let Some(x) = parse_xml_mutation(m, r)? {
        return Ok(Mutation::Xml(x));
    }
    let bad = |why: &str| invalid(format!("mutation {:?} = {:?}: {why}", m.target, m.value));
    if let Some(what) = m.target.strip_prefix("package/") {
        return parse_package_edit(what, &m.value)
            .map(Mutation::Package)
            .map_err(bad);
    }
    let rest = m.target.strip_prefix("trackfile/").ok_or_else(|| {
        bad("target is not trackfile/, cpl/, pkl/, assetmap/, opl/, scm/, package/ or supplemental/")
    })?;
    let (role, field) = rest.split_once('/').ok_or_else(|| bad("no field"))?;
    if !r.track_files.iter().any(|t| t.role == role) {
        return Err(bad("no Track File of that role"));
    }
    let boolean = |v: &str| match v {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(bad("value is not true or false")),
    };
    let v = m.value.as_str();
    let change = match field {
        "kag_size" => Change::Kag(v.parse().map_err(|_| bad("not a u32"))?),
        "index" => Change::Index(match v {
            "missing" => None,
            "lead" => Some(IndexPlacement::LeadEssence),
            "follow" => Some(IndexPlacement::FollowEssence),
            "footer" => Some(IndexPlacement::Footer),
            "after-first" => Some(IndexPlacement::AfterFirstEssence),
            _ => return Err(bad("index is missing, lead, follow, footer or after-first")),
        }),
        "index_edit_rate" => Change::IndexEditRate(rate(v).map_err(|_| bad("not <n>/<d>"))?),
        "random_index_pack" => Change::Rip(boolean(v)?),
        "footer" => Change::Footer(boolean(v)?),
        "footer_header_metadata" => Change::FooterHeaderMetadata(boolean(v)?),
        "header_status" => {
            Change::Header(status(v).ok_or_else(|| bad("unknown partition status"))?)
        }
        "body_status" => Change::Status(
            Which::Body,
            status(v).ok_or_else(|| bad("unknown partition status"))?,
        ),
        "footer_status" => Change::Status(
            Which::Footer,
            status(v).ok_or_else(|| bad("unknown partition status"))?,
        ),
        "operational_pattern" => {
            Change::OperationalPattern(Ul::parse_urn(v).ok_or_else(|| bad("not a UL"))?)
        }
        "essence_containers" | "header_essence_containers" => {
            let uls = v
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .map(|s| Ul::parse_urn(s).ok_or_else(|| bad("not a UL")))
                .collect::<Result<_, _>>()?;
            if field == "essence_containers" {
                Change::EssenceContainers(uls)
            } else {
                Change::HeaderEssenceContainers(uls)
            }
        }
        "file_name" if !v.is_empty() => Change::FileName(v.to_string()),
        "content" => Change::Content(
            v.strip_prefix("text:")
                .map(|t| t.as_bytes().to_vec())
                .ok_or_else(|| bad("text:<s>"))?,
        ),
        "run_in" => Change::RunIn(
            v.strip_prefix("hex:")
                .and_then(hex)
                .ok_or_else(|| bad("hex:<bytes>"))?,
        ),
        "element_length" => Change::ElementLength(match v {
            "shortest" => BerLength::Shortest,
            n => BerLength::Fixed(
                n.parse()
                    .ok()
                    .filter(|n| (1..=9).contains(n))
                    .ok_or_else(|| bad("shortest or 1 to 9 bytes"))?,
            ),
        }),
        "omit" if v == "true" => Change::Omit,
        "omit" if v == "file" => Change::OmitFile,
        "essence" => {
            let (old, new) = v
                .strip_prefix("replace:")
                .and_then(|t| t.split_once("=>"))
                .filter(|(old, _)| !old.is_empty())
                .ok_or_else(|| bad("replace:<old>=><new>"))?;
            Change::Essence(old.to_string(), new.to_string())
        }
        "essence_key" => Change::EssenceKey(Ul::parse_urn(v).ok_or_else(|| bad("not a UL"))?),
        f if f.starts_with("iab_frame/") || f.starts_with("iab_frame#") => {
            use crate::track_file::IabField;
            if r.track_files
                .iter()
                .find(|t| t.role == role)
                .is_none_or(|t| t.kind != "iab")
            {
                return Err(bad(
                    "iab_frame/ and iab_frame#<n>/ apply to an IAB Track File",
                ));
            }
            // `iab_frame/<field>` changes every frame, `iab_frame#<n>/<field>`
            // frame n only.
            let (only, field) = match f.strip_prefix("iab_frame#") {
                Some(rest) => {
                    let (n, field) = rest
                        .split_once('/')
                        .and_then(|(n, op)| Some((n.parse::<usize>().ok()?, op)))
                        .ok_or_else(|| bad("iab_frame#<n>/<field>"))?;
                    (Some(n), field)
                }
                None => (None, &f["iab_frame/".len()..]),
            };
            if field == "insert" || field == "remove" {
                use crate::track_file::{IabElement, IabSubEdit};
                let e = IabElement::parse(v).ok_or_else(|| {
                    bad(
                        "bed:<MetaID>[,<option>…], object:<MetaID>[,<option>…], remap:<MetaID>, \
                         pcm:<AudioDataID> or dlc:<AudioDataID>",
                    )
                })?;
                let edit = if field == "insert" {
                    IabSubEdit::Insert(e)
                } else {
                    IabSubEdit::Remove(e)
                };
                return Ok(Mutation::Track(
                    role.to_string(),
                    Change::IabSub(only, edit),
                ));
            }
            let field = match field {
                "sample_rate" => IabField::SampleRate,
                "bit_depth" => IabField::BitDepth,
                "frame_rate" => IabField::FrameRate,
                _ => return Err(bad("sample_rate, bit_depth, frame_rate, insert or remove")),
            };
            let code = v
                .strip_prefix("u8:")
                .and_then(|n| n.parse::<u8>().ok())
                .filter(|n| *n <= field.max())
                .ok_or_else(|| bad("u8:<code> that fits the field"))?;
            Change::IabFrame(only, field, code)
        }
        f if f.starts_with("codestream/") || f.starts_with("codestream#") => {
            use crate::j2k::{marker_by_name, CodestreamEdit};
            if r.track_files
                .iter()
                .find(|t| t.role == role)
                .is_none_or(|t| t.kind != "picture")
            {
                return Err(bad(
                    "codestream/ and codestream#<n>/ apply to a picture Track File",
                ));
            }
            let marker = |name: &str| {
                marker_by_name(name).ok_or_else(|| {
                    bad("a marker: SIZ, CAP, COD, COC, TLM, QCD, QCC, RGN, POC, PPM or COM")
                })
            };
            // `codestream/<op>` changes every codestream,
            // `codestream#<n>/<op>` that of essence element n only.
            let (only, op) = match f.strip_prefix("codestream#") {
                Some(rest) => {
                    let (n, op) = rest
                        .split_once('/')
                        .and_then(|(n, op)| Some((n.parse::<usize>().ok()?, op)))
                        .ok_or_else(|| bad("codestream#<n>/<op>"))?;
                    (Some(n), op)
                }
                None => (None, &f["codestream/".len()..]),
            };
            Change::Codestream(
                only,
                match op {
                    "tile_parts" => CodestreamEdit::TileParts(match v {
                        "one" => 1,
                        n => n
                            .parse()
                            .ok()
                            .filter(|n| (1..=65_535).contains(n))
                            .ok_or_else(|| bad("one, or a number of tile-parts from 1 to 65535"))?,
                    }),
                    "tile_data" => CodestreamEdit::TileData(
                        v.parse()
                            .ok()
                            .filter(|n| *n <= 1 << 26)
                            .ok_or_else(|| bad("a number of bytes of tile data, at most 64 MiB"))?,
                    ),
                    "trailing" => CodestreamEdit::Trailing(
                        v.strip_prefix("hex:")
                            .and_then(hex)
                            .ok_or_else(|| bad("hex:<bytes>"))?,
                    ),
                    m if m.starts_with("patch/") => {
                        let (off, bytes) = v
                            .strip_prefix("patch:")
                            .and_then(|t| t.split_once(':'))
                            .and_then(|(o, b)| Some((o.parse().ok()?, hex(b)?)))
                            .ok_or_else(|| bad("patch:<offset>:<hex bytes>"))?;
                        CodestreamEdit::Patch(marker(&m["patch/".len()..])?, off, bytes)
                    }
                    m if v == "remove" => CodestreamEdit::Remove(marker(m)?),
                    m => CodestreamEdit::Add(
                        marker(m)?,
                        v.strip_prefix("add:hex:")
                            .and_then(hex)
                            .ok_or_else(|| bad("remove or add:hex:<segment body>"))?,
                    ),
                },
            )
        }
        "remove_set" => {
            let class = v.trim();
            if !register().has_group(class) {
                return Err(bad(&format!(
                    "{class} is not a set of the SMPTE Groups register"
                )));
            }
            Change::RemoveSet(class.to_string())
        }
        "copy_set" => {
            let (class, k) = v.trim().split_once('#').ok_or_else(|| bad("<Set>#<k>"))?;
            if !register().has_group(class) {
                return Err(bad(&format!(
                    "{class} is not a set of the SMPTE Groups register"
                )));
            }
            Change::CopySet(class.to_string(), k.parse().map_err(|_| bad("<Set>#<k>"))?)
        }
        "timed_text_resource" => {
            Change::TimedTextResource(crate::track_file::TimedTextResource::parse(v).ok_or_else(
                || bad("image <uri> or font <family>, optionally followed by as <MIME type>"),
            )?)
        }
        "add_sub_descriptor" if !v.contains(" from ") => {
            let class = v.trim();
            if !register().has_group(class) {
                return Err(bad(&format!(
                    "{class} is not a set of the SMPTE Groups register"
                )));
            }
            Change::AddBareSubDescriptor(class.to_string())
        }
        "descriptor_class" => {
            let class = v.trim();
            if !register().has_group(class) {
                return Err(bad(&format!(
                    "{class} is not a set of the SMPTE Groups register"
                )));
            }
            Change::DescriptorClass(class.to_string())
        }
        f if f.starts_with("encryption/") => {
            if r.track_files
                .iter()
                .find(|t| t.role == role)
                .is_none_or(|t| t.encryption.is_none())
            {
                return Err(bad("the Track File is not encrypted"));
            }
            let (field, k) = match f["encryption/".len()..].split_once('#') {
                Some((f, k)) => (f, Some(k.parse::<usize>().map_err(|_| bad("#<k>"))?)),
                None => (&f["encryption/".len()..], None),
            };
            let num = |p: &str| -> Result<u64, RecipeError> {
                v.strip_prefix(p)
                    .and_then(|n| n.parse().ok())
                    .ok_or_else(|| bad(&format!("{p}<n>")))
            };
            let per = |e: TripletEdit| -> Result<TripletEdit, RecipeError> {
                match (k, &e) {
                    (
                        None,
                        TripletEdit::Link(..)
                        | TripletEdit::TrackFileId(..)
                        | TripletEdit::SequenceNumber(..),
                    ) => Err(bad("this field is per triplet: <field>#<k>")),
                    _ => Ok(e),
                }
            };
            let k0 = k.unwrap_or(0);
            Change::Encryption(per(match field {
                "plaintext_offset" => TripletEdit::PlaintextOffset(num("u64:")?),
                "source_key" => {
                    TripletEdit::SourceKey(Ul::parse_urn(v).ok_or_else(|| bad("not a UL"))?)
                }
                "context_link" => TripletEdit::Link(
                    k0,
                    match v {
                        "instance" => crate::crypt::Link::InstanceId,
                        "unknown" => crate::crypt::Link::Unknown,
                        _ => return Err(bad("instance or unknown")),
                    },
                ),
                "track_file_id" => TripletEdit::TrackFileId(
                    k0,
                    uuid::Uuid::parse_str(v.strip_prefix("uuid:").unwrap_or(""))
                        .map_err(|_| bad("uuid:<uuid>"))?,
                ),
                "sequence_number" => TripletEdit::SequenceNumber(k0, num("u64:")?),
                "integrity_items" if v == "none" => TripletEdit::NoIntegrityItems,
                "mic_len" => TripletEdit::MicLen(
                    usize::try_from(num("u64:")?)
                        .ok()
                        .filter(|n| *n <= 20)
                        .ok_or_else(|| bad("0 to 20 bytes"))?,
                ),
                "mic_key" if v == "other" => TripletEdit::OtherMicKey,
                "mic_key" if v == "b128" => TripletEdit::B128MicKey,
                "padding" if v == "none" => TripletEdit::NoPadding,
                _ => return Err(bad("unknown encryption field")),
            })?)
        }
        "width" | "height" => {
            if r.track_files
                .iter()
                .find(|t| t.role == role)
                .is_none_or(|t| t.kind != "picture")
            {
                return Err(bad("width and height apply to a picture Track File"));
            }
            let n: u32 = v
                .parse()
                .ok()
                .filter(|n| (16..=8192).contains(n))
                .ok_or_else(|| bad("16 to 8192"))?;
            if field == "width" {
                Change::Width(n)
            } else {
                Change::Height(n)
            }
        }
        "layout" => {
            if r.track_files
                .iter()
                .find(|t| t.role == role)
                .is_none_or(|t| t.kind != "picture")
            {
                return Err(bad("layout applies to a picture Track File"));
            }
            Change::Layout(match v {
                "interlaced" => true,
                "progressive" => false,
                _ => return Err(bad("interlaced or progressive")),
            })
        }
        "rate" => Change::Rate(rate(v).map_err(|_| bad("not <n>/<d>"))?),
        "sample_rate" => Change::SampleRate(match v {
            "48000" => 48_000,
            "96000" => 96_000,
            _ => return Err(bad("48000 or 96000")),
        }),
        "group_of_soundfield_groups" if v == "main" => Change::GroupOfGroups,
        "filler" if v == "true" => Change::Filler,
        "essence_partitions" if v.contains(',') => Change::PartitionUnits(
            v.split(',')
                .map(|n| n.trim().parse().ok().filter(|n| *n > 0))
                .collect::<Option<Vec<usize>>>()
                .filter(|u| u.len() <= 1000)
                .ok_or_else(|| bad("<n>,<n>,...: the edit units of each partition"))?,
        ),
        "essence_partitions" => Change::EssencePartitions(
            v.parse()
                .ok()
                .filter(|n| (1..=1000).contains(n))
                .ok_or_else(|| bad("1 to 1000 partitions"))?,
        ),
        f if f.starts_with("essence_key#") => Change::ElementKey(
            f["essence_key#".len()..]
                .parse()
                .map_err(|_| bad("essence_key#<k>"))?,
            Ul::parse_urn(v).ok_or_else(|| bad("not a UL"))?,
        ),
        "system_item" if v == "true" => Change::SystemItem,
        "system_item" if v == "timecode" => Change::SystemItemTimecode,
        "second_container" => Change::SecondContainer(
            v.parse()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| bad("a number of edit units"))?,
        ),
        "index_units" => Change::IndexUnits(
            v.parse()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| bad("a number of elements"))?,
        ),
        "index_table" if v == "entries" => Change::IndexEntries,
        "index_table" => Change::IndexCbr(
            v.strip_prefix("cbr:")
                .and_then(|n| n.parse().ok())
                .filter(|n| *n > 0)
                .ok_or_else(|| bad("entries or cbr:<EditUnitByteCount>"))?,
        ),
        "locator" => {
            let (kind, text) = v
                .split_once(' ')
                .filter(|(_, t)| !t.trim().is_empty())
                .ok_or_else(|| bad("network <URL> or text <name>"))?;
            let (class, item) = match kind {
                "network" => ("NetworkLocator", "URL"),
                "text" => ("TextLocator", "LocationName"),
                _ => return Err(bad("network <URL> or text <name>")),
            };
            Change::Locator(class, item, text.trim().to_string())
        }
        "multiple_descriptor" if v == "true" => Change::MultipleDescriptor,
        "material_packages" if v == "2" => Change::SecondMaterialPackage,
        "source_packages" if v == "2" => Change::LowerLevelPackage,
        "dm_track" => {
            let (kind, framework) = v
                .split_once(' ')
                .ok_or_else(|| bad("static <Set> or event <Set>; <Set> may be a UL"))?;
            let framework = framework.trim();
            let key = if framework == "none" {
                None
            } else if register().has_group(framework) {
                Some(register().set_key(framework))
            } else {
                Some(Ul::parse_urn(framework).ok_or_else(|| {
                    bad(&format!(
                        "{framework} is neither a set of the SMPTE Groups register nor a UL"
                    ))
                })?)
            };
            match kind {
                "static" => Change::DmTrack(true, key),
                "event" => Change::DmTrack(false, key),
                _ => return Err(bad("static <Set> or event <Set>")),
            }
        }
        "frames" => Change::Frames(
            v.parse()
                .ok()
                .filter(|n| (1..=MAX_FRAMES).contains(n))
                .ok_or_else(|| bad("1 to MAX_FRAMES frames"))?,
        ),
        "index_flags" => Change::IndexFlags(
            v.strip_prefix("u8:")
                .and_then(|n| n.parse().ok())
                .ok_or_else(|| bad("u8:<n>"))?,
        ),
        "target_frames" => Change::TargetFrames(
            v.parse()
                .ok()
                .filter(|n| (1..=1000).contains(n))
                .ok_or_else(|| bad("1 to 1000 Target Frames"))?,
        ),
        f if f.starts_with("essence_element/") => {
            let k = f["essence_element/".len()..]
                .parse()
                .map_err(|_| bad("essence_element/<n>"))?;
            let (append, v) = match v.strip_prefix("append:") {
                Some(rest) => (true, rest),
                None => (false, v),
            };
            Change::EssenceElement(
                k,
                append,
                v.strip_prefix("hex:")
                    .and_then(hex)
                    .ok_or_else(|| bad("hex:<bytes> or append:hex:<bytes>"))?,
            )
        }
        f if f.starts_with("generic_stream/") => Change::GenericStreamData(
            f["generic_stream/".len()..]
                .parse()
                .map_err(|_| bad("generic_stream/<n>"))?,
            v.strip_prefix("hex:")
                .and_then(hex)
                .ok_or_else(|| bad("hex:<bytes>"))?,
        ),
        "add_sub_descriptor" => {
            let (class, from) = v
                .split_once(" from ")
                .ok_or_else(|| bad("<Set> from <Set>"))?;
            let (class, from) = (class.trim(), from.trim());
            for s in [class, from] {
                if !register().has_group(s) {
                    return Err(bad(&format!(
                        "{s} is not a set of the SMPTE Groups register"
                    )));
                }
            }
            Change::AddSubDescriptor(class.to_string(), from.to_string())
        }
        f if f == "index_offsets" || f.starts_with("index_offsets#") => Change::IndexShift(
            v.strip_prefix("shift:")
                .and_then(|n| n.parse().ok())
                .ok_or_else(|| bad("shift:<n>"))?,
            match f.strip_prefix("index_offsets#") {
                Some(k) => k.parse().map_err(|_| bad("index_offsets#<k>"))?,
                None => 0,
            },
        ),
        "elements" => Change::Elements(
            v.parse()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| bad("a number of elements"))?,
        ),
        f if f.starts_with("klv/") => {
            let op = &f["klv/".len()..];
            let symbol = |s: &str| -> Result<String, RecipeError> {
                let s = s.trim();
                if s == "primer" || s == "descriptor" || s == "fill" || register().has_group(s) {
                    Ok(s.to_string())
                } else {
                    Err(bad(&format!(
                        "{s} is not primer, descriptor, fill or a set symbol"
                    )))
                }
            };
            Change::Klv(match op {
                "remove" => KlvChange::Remove(symbol(v)?),
                "duplicate" => KlvChange::Duplicate(symbol(v)?),
                "move-after" => {
                    let (a, b) = v
                        .split_once(" after ")
                        .ok_or_else(|| bad("<A> after <B>"))?;
                    KlvChange::MoveAfter(symbol(a)?, symbol(b)?)
                }
                p if p.starts_with("partition/") => {
                    let (n, field) = p["partition/".len()..]
                        .split_once('/')
                        .ok_or_else(|| bad("partition/<n>/<field>"))?;
                    let n = match n {
                        "last" => None,
                        n => Some(n.parse().map_err(|_| bad("partition number"))?),
                    };
                    if field == "key" {
                        KlvChange::PartitionKey(n, Ul::parse_urn(v).ok_or_else(|| bad("not a UL"))?)
                    } else {
                        let field = PartitionField::from_name(field)
                            .ok_or_else(|| bad("unknown partition field"))?;
                        let value = v
                            .strip_prefix("u64:")
                            .and_then(|x| x.parse().ok())
                            .ok_or_else(|| bad("u64:<n>"))?;
                        KlvChange::Partition(n, field, value)
                    }
                }
                p if p.starts_with("rip/") && p.ends_with("/body_sid") => {
                    let n = p["rip/".len()..p.len() - "/body_sid".len()]
                        .parse()
                        .map_err(|_| bad("rip/<entry>/body_sid"))?;
                    let value = v
                        .strip_prefix("u32:")
                        .and_then(|x| x.parse().ok())
                        .ok_or_else(|| bad("u32:<n>"))?;
                    KlvChange::RipBodySid(n, value)
                }
                p if p.starts_with("rip/") && v == "remove" => {
                    KlvChange::RipRemove(p["rip/".len()..].parse().map_err(|_| bad("rip/<entry>"))?)
                }
                p if p.starts_with("rip/") && p.ends_with("/swap") => {
                    let a = p["rip/".len()..p.len() - "/swap".len()]
                        .parse()
                        .map_err(|_| bad("rip/<entry>/swap"))?;
                    let b = v
                        .strip_prefix("entry:")
                        .and_then(|x| x.parse().ok())
                        .ok_or_else(|| bad("entry:<n>"))?;
                    KlvChange::RipSwap(a, b)
                }
                p if p.starts_with("index/") && v == "remove" => {
                    let (n, tag) = p["index/".len()..]
                        .split_once('/')
                        .ok_or_else(|| bad("index/<segment>/<local tag>"))?;
                    KlvChange::IndexItemRemove(
                        n.parse().map_err(|_| bad("index table segment number"))?,
                        u16::from_str_radix(tag, 16).map_err(|_| bad("a local tag in hex"))?,
                    )
                }
                p if p.starts_with("index/") => {
                    let (n, tag) = p["index/".len()..]
                        .split_once('/')
                        .ok_or_else(|| bad("index/<segment>/<local tag>"))?;
                    let (at, bytes, whole) = if let Some(h) = v.strip_prefix("hex:") {
                        (0, hex(h).ok_or_else(|| bad("hex bytes"))?, true)
                    } else if let Some((at, h)) =
                        v.strip_prefix("patch:").and_then(|x| x.split_once(':'))
                    {
                        (
                            at.parse().map_err(|_| bad("patch:<offset>:<hex>"))?,
                            hex(h).ok_or_else(|| bad("hex bytes"))?,
                            false,
                        )
                    } else {
                        return Err(bad("remove, hex:<bytes> or patch:<offset>:<hex>"));
                    };
                    KlvChange::IndexItemPatch(
                        n.parse().map_err(|_| bad("index table segment number"))?,
                        u16::from_str_radix(tag, 16).map_err(|_| bad("a local tag in hex"))?,
                        at,
                        bytes,
                        whole,
                    )
                }
                p if p.starts_with("ber/") => KlvChange::LongBer(
                    symbol(&p["ber/".len()..])?,
                    v.strip_prefix("bytes:")
                        .and_then(|x| x.parse().ok())
                        .filter(|n| (2..=128).contains(n))
                        .ok_or_else(|| bad("bytes:<2 to 128>"))?,
                ),
                p if p.starts_with("length/") => {
                    let (more, n) = match v.strip_prefix("more:") {
                        Some(n) => (true, n),
                        None => (false, v.strip_prefix("u64:").unwrap_or("")),
                    };
                    KlvChange::DeclaredLength(
                        symbol(&p["length/".len()..])?,
                        n.parse().map_err(|_| bad("u64:<n> or more:<n>"))?,
                        more,
                    )
                }
                p if p.starts_with("primer/") => {
                    use crate::edit::PrimerChange;
                    let tag =
                        |h: &str| u16::from_str_radix(h, 16).map_err(|_| bad("a local tag in hex"));
                    let at = tag(&p["primer/".len()..])?;
                    let change = if v == "remove" {
                        PrimerChange::Remove
                    } else if v == "duplicate" {
                        PrimerChange::Duplicate
                    } else if let Some(t) = v.strip_prefix("tag:") {
                        PrimerChange::Retag(tag(t)?)
                    } else if let Some(t) = v.strip_prefix("alias:") {
                        PrimerChange::Alias(tag(t)?)
                    } else if let Some(u) = v.strip_prefix("ul:") {
                        PrimerChange::Ul(Ul::parse_urn(u).ok_or_else(|| bad("not a UL"))?)
                    } else {
                        return Err(bad("remove, duplicate, tag:<hex>, alias:<hex> or ul:<UL>"));
                    };
                    KlvChange::Primer(at, change)
                }
                p if p.starts_with("rip/") => {
                    let n = p["rip/".len()..].parse().map_err(|_| bad("rip/<entry>"))?;
                    let value = v
                        .strip_prefix("u64:")
                        .and_then(|x| x.parse().ok())
                        .ok_or_else(|| bad("u64:<n>"))?;
                    KlvChange::Rip(n, value)
                }
                _ => return Err(bad("unknown KLV edit")),
            })
        }
        f if f.starts_with("item/") => {
            let (set, element) = f["item/".len()..]
                .split_once('/')
                .ok_or_else(|| bad("item/<Set>/<Element>"))?;
            let (set, instance) = match set.split_once('#') {
                Some((s, k)) => (s, Some(k.parse().map_err(|_| bad("#<k> is not a number"))?)),
                None => (set, None),
            };
            let reg = register();
            if set != "descriptor" && !reg.has_group(set) {
                return Err(bad(&format!(
                    "{set} is not a set of the SMPTE Groups register"
                )));
            }
            if element_ul(element).is_none() {
                return Err(bad(&format!(
                    "{element} is not an element of the SMPTE Elements register"
                )));
            }
            let hex_bytes = |h: &str| {
                if !h.len().is_multiple_of(2) {
                    return Err(bad("odd number of hex digits"));
                }
                (0..h.len() / 2)
                    .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16))
                    .collect::<Result<Vec<u8>, _>>()
                    .map_err(|_| bad("not hex"))
            };
            let value = if let Some(p) = v.strip_prefix("patch:") {
                let (at, h) = p
                    .split_once(':')
                    .ok_or_else(|| bad("patch:<offset>:<hex>"))?;
                let at = at
                    .parse()
                    .map_err(|_| bad("patch offset is not a number"))?;
                ItemValue::Patch(at, hex_bytes(h)?)
            } else if let Some(from) = v.strip_prefix("item-of:") {
                let (set_k, el) = from
                    .split_once('/')
                    .ok_or_else(|| bad("item-of:<Set>#<k>/<Element>"))?;
                let (s, k) = set_k.split_once('#').unwrap_or((set_k, "0"));
                if !reg.has_group(s) {
                    return Err(bad(&format!("{s} is not a set symbol")));
                }
                ItemValue::CopyOf(
                    s.to_string(),
                    k.parse().map_err(|_| bad("#<k>"))?,
                    el.to_string(),
                )
            } else if v == "repeat" {
                ItemValue::Repeat
            } else if let Some(list) = v.strip_prefix("refs:") {
                ItemValue::Refs(
                    list.split(',')
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| {
                            let (s, k) = s.trim().split_once('#').unwrap_or((s.trim(), "0"));
                            if !reg.has_group(s) {
                                return Err(bad(&format!("{s} is not a set symbol")));
                            }
                            Ok((s.to_string(), k.parse().map_err(|_| bad("#<k>"))?))
                        })
                        .collect::<Result<_, _>>()?,
                )
            } else {
                match plain_item_value(v, &bad)? {
                    Some(b) => ItemValue::Bytes(b),
                    None => ItemValue::Remove,
                }
            };
            if let ItemValue::Bytes(b) | ItemValue::Patch(_, b) = &value {
                if b.len() > usize::from(u16::MAX) {
                    return Err(bad("a local set item holds at most 65535 bytes"));
                }
            }
            Change::Item {
                set: set.to_string(),
                instance,
                element: element.to_string(),
                value,
            }
        }
        _ => return Err(bad("unknown field")),
    };
    Ok(Mutation::Track(role.to_string(), change))
}

/// `remove` (None) or the bytes of a `u8:` … `hex:` value.
fn plain_item_value(
    v: &str,
    bad: &dyn Fn(&str) -> RecipeError,
) -> Result<Option<Vec<u8>>, RecipeError> {
    let value = if v == "remove" {
        None
    } else if let Some(n) = v.strip_prefix("u32:") {
        Some(val::u32(n.parse().map_err(|_| bad("not a u32"))?))
    } else if let Some(n) = v.strip_prefix("u8:") {
        Some(val::u8(n.parse().map_err(|_| bad("not a u8"))?))
    } else if let Some(n) = v.strip_prefix("u16:") {
        Some(val::u16(n.parse().map_err(|_| bad("not a u16"))?))
    } else if let Some(n) = v.strip_prefix("u64:") {
        Some(val::u64(n.parse().map_err(|_| bad("not a u64"))?))
    } else if let Some(n) = v.strip_prefix("i64:") {
        Some(val::i64(n.parse().map_err(|_| bad("not an i64"))?))
    } else if let Some(q) = v.strip_prefix("rational:") {
        let q = rate(q).map_err(|_| bad("not <n>/<d>"))?;
        Some(val::rational(q.num, q.den))
    } else if let Some(h) = v.strip_prefix("hex:") {
        if h.len() % 2 != 0 {
            return Err(bad("odd number of hex digits"));
        }
        Some(
            (0..h.len() / 2)
                .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16))
                .collect::<Result<Vec<u8>, _>>()
                .map_err(|_| bad("not hex"))?,
        )
    } else {
        return Err(bad(
            "value is remove, u8:, u16:, u32:, u64:, i64:, rational: or hex:",
        ));
    };
    Ok(value)
}

/// The class of the File Descriptor of `model`.
/// The UL of an item: an element symbol of the SMPTE Elements register,
/// or a UL in dotted hex (for an element whose symbol names another
/// element first, such as the ISXD NamespaceURI).
fn element_ul(element: &str) -> Option<Ul> {
    let reg = register();
    if reg.has_element(element) {
        Some(reg.element(element))
    } else if element.contains('.') {
        Ul::parse_urn(element)
    } else {
        None
    }
}

/// Add `id` to the SubDescriptors of the File Descriptor.
fn add_sub_descriptor_ref(model: &mut TrackFileModel, id: uuid::Uuid) {
    let reg = register();
    let e = |s: &str| reg.element(s);
    let dkey = reg.set_key(descriptor_symbol(model));
    let d = model
        .header_metadata
        .iter_mut()
        .find(|s| s.key == dkey)
        .expect("a File Descriptor");
    let mut ids: Vec<uuid::Uuid> = d
        .get(&e("SubDescriptors"))
        .map(|b| {
            b.get(8..)
                .unwrap_or_default()
                .as_chunks::<16>()
                .0
                .iter()
                .map(|c| uuid::Uuid::from_bytes(*c))
                .collect()
        })
        .unwrap_or_default();
    ids.push(id);
    d.set(e("SubDescriptors"), val::uuid_batch(&ids));
}

fn descriptor_symbol(model: &TrackFileModel) -> &'static str {
    [
        "RGBADescriptor",
        "CDCIDescriptor",
        "WAVEPCMDescriptor",
        "DCTimedTextDescriptor",
        "ANCDataDescriptor",
        "ISXDDataEssenceDescriptor",
        "IABEssenceDescriptor",
        "MGASoundEssenceDescriptor",
        "MPEGVideoDescriptor",
    ]
    .into_iter()
    .find(|s| model.sets(s).next().is_some())
    .expect("a File Descriptor")
}

/// A copy of the first package of class `class` (MaterialPackage or
/// SourcePackage) with its own identity, tracks, Sequences and components,
/// added to the Content Storage after the first Material Package's sets
/// (`field`: the recipe field, for messages; `label`: the root of the
/// copy's identities). A Source Package copy, which no Material Package
/// references (a Lower-Level Source Package), goes after the other sets
/// and has no Descriptor item.
fn copy_package(
    tf: &mut TrackFile,
    class: &str,
    field: &str,
    label: &str,
) -> Result<(), RecipeError> {
    let model = &mut tf.model;
    let reg = register();
    let e = |s: &str| reg.element(s);
    let ids = |b: Option<&[u8]>| -> Vec<uuid::Uuid> {
        b.map(|b| {
            b.get(8..)
                .unwrap_or_default()
                .as_chunks::<16>()
                .0
                .iter()
                .map(|c| uuid::Uuid::from_bytes(*c))
                .collect()
        })
        .unwrap_or_default()
    };
    let one = |b: Option<&[u8]>| b.and_then(|b| uuid::Uuid::from_slice(b).ok());
    let root = label;
    let fresh = |label: &str| crate::derived_uuid(tf.seed, &format!("{}/{root}/{label}", tf.id));
    let by_id = |id: uuid::Uuid| {
        model
            .header_metadata
            .iter()
            .find(|s| one(s.get(&e("InstanceID"))) == Some(id))
            .cloned()
    };
    let mut mp = model
        .sets(class)
        .next()
        .cloned()
        .ok_or_else(|| invalid(format!("{field}: the Track File has no {class}")))?;
    let mut added = Vec::new();
    let mut tracks = Vec::new();
    for (k, track_id) in ids(mp.get(&e("PackageTracks"))).into_iter().enumerate() {
        let mut track = by_id(track_id)
            .ok_or_else(|| invalid(format!("{field}: a track is not in the file")))?;
        let track_new = fresh(&format!("track{k}"));
        track.set(e("InstanceID"), val::uuid(track_new));
        if let Some(seq_id) = one(track.get(&e("TrackSegment"))) {
            let mut seq = by_id(seq_id)
                .ok_or_else(|| invalid(format!("{field}: a Sequence is not in the file")))?;
            let seq_new = fresh(&format!("track{k}/sequence"));
            seq.set(e("InstanceID"), val::uuid(seq_new));
            let mut clips = Vec::new();
            for (j, clip_id) in ids(seq.get(&e("ComponentObjects"))).into_iter().enumerate() {
                let mut clip = by_id(clip_id)
                    .ok_or_else(|| invalid(format!("{field}: a component is not in the file")))?;
                let clip_new = fresh(&format!("track{k}/component{j}"));
                clip.set(e("InstanceID"), val::uuid(clip_new));
                clips.push(clip_new);
                added.push(clip);
            }
            seq.set(e("ComponentObjects"), val::uuid_batch(&clips));
            track.set(e("TrackSegment"), val::uuid(seq_new));
            added.push(seq);
        }
        tracks.push(track_new);
        added.push(track);
    }
    let mp_new = fresh("instance");
    mp.set(e("InstanceID"), val::uuid(mp_new));
    mp.set(e("PackageID"), crate::track_file::umid(fresh("package")));
    mp.set(e("PackageTracks"), val::uuid_batch(&tracks));
    let storage = reg.set_key("ContentStorage");
    let cs = model
        .header_metadata
        .iter_mut()
        .find(|s| s.key == storage)
        .ok_or_else(|| invalid(format!("{field}: the Track File has no Content Storage")))?;
    let mut packages = ids(cs.get(&e("Packages")));
    packages.push(mp_new);
    cs.set(e("Packages"), val::uuid_batch(&packages));
    // A Material Package after the first Material Package's sets; a
    // Source Package last.
    let at = if class == "SourcePackage" {
        mp.remove(&e("EssenceDescription"));
        model.header_metadata.len()
    } else {
        model
            .header_metadata
            .iter()
            .position(|s| s.key == reg.set_key("SourcePackage"))
            .unwrap_or(model.header_metadata.len())
    };
    let mut sets = vec![mp];
    sets.extend(added);
    model.header_metadata.splice(at..at, sets);
    Ok(())
}

fn apply(tf: &mut TrackFile, change: Change) -> Result<(), RecipeError> {
    let model = &mut tf.model;
    let reg = register();
    match change {
        Change::Status(Which::Body, s) => model.body_status = s,
        Change::Status(Which::Footer, s) => model.footer_status = s,
        Change::OperationalPattern(ul) => model.operational_pattern = ul,
        Change::EssenceContainers(uls) => model.essence_containers = uls,
        Change::HeaderEssenceContainers(uls) => model.header_essence_containers = Some(uls),
        Change::RunIn(b) => model.run_in = b,
        Change::ElementLength(l) => model.essence.length = l,
        Change::Elements(n) => {
            // The same bytes, cut into `n` elements of (nearly) equal size.
            let bytes: Vec<u8> = model.essence.elements.concat();
            let size = bytes.len().div_ceil(n).max(1);
            model.essence.elements = bytes.chunks(size).map(<[u8]>::to_vec).collect();
        }
        Change::Essence(old, new) => {
            // The first element whose text holds `old`; the others as
            // they are (frame-wrapped essence keeps its elements).
            let (k, text) = model
                .essence
                .elements
                .iter()
                .enumerate()
                .find_map(|(k, e)| {
                    let t = std::str::from_utf8(e).ok()?;
                    t.contains(&old).then(|| (k, t.to_string()))
                })
                .ok_or_else(|| invalid(format!("essence: no {old:?} in the essence text")))?;
            model.essence.elements[k] = text.replacen(&old, &new, 1).into_bytes();
        }
        Change::EssenceKey(key) => model.essence.key = key,
        Change::IabFrame(only, field, code) => {
            let bytes = model.essence.elements.first_mut().ok_or_else(|| {
                invalid("iab_frame: the Track File has no essence element".to_string())
            })?;
            let n = crate::track_file::set_iab_frame_code(bytes, only, field, code);
            if n == 0 || only.is_some_and(|k| n <= k) {
                return Err(invalid(format!(
                    "iab_frame: the IAB element has no frame {}",
                    only.unwrap_or_default()
                )));
            }
        }
        Change::IabSub(only, edit) => {
            let bytes = model.essence.elements.first_mut().ok_or_else(|| {
                invalid("iab_frame: the Track File has no essence element".to_string())
            })?;
            let grew = crate::track_file::edit_iab_sub_elements(bytes, only, edit)
                .map_err(|why| invalid(format!("iab_frame: {why}")))?;
            // The Index Entries of the frames after one that grew move.
            if let Some(crate::mxf::IndexTable::VbrUnits { offsets, .. }) = &mut model.index {
                let mut by = 0i64;
                for (o, g) in offsets.iter_mut().zip(grew) {
                    *o = o.checked_add_signed(by).ok_or_else(|| {
                        invalid("iab_frame: an index offset out of range".to_string())
                    })?;
                    by += g;
                }
            }
        }
        Change::Codestream(only, e) => {
            if only.is_some_and(|n| n >= model.essence.elements.len()) {
                return Err(invalid(format!(
                    "codestream#{}: the Track File has no such element",
                    only.unwrap_or_default()
                )));
            }
            for (k, frame) in model.essence.elements.iter_mut().enumerate() {
                if only.is_some_and(|n| n != k) {
                    continue;
                }
                *frame = crate::j2k::edit(frame, &e).ok_or_else(|| {
                    invalid(format!(
                        "codestream: essence element {k} has no main header {e:?} applies to"
                    ))
                })?;
            }
        }
        Change::AddSubDescriptor(class, from) => {
            let e = |s: &str| reg.element(s);
            let mut set = model
                .sets(&from)
                .next()
                .ok_or_else(|| invalid(format!("the Track File has no {from} set")))?
                .clone();
            set.key = reg.set_key(&class);
            let fresh = |label: &str| {
                crate::derived_uuid(tf.seed, &format!("{}/added/{class}/{label}", tf.id))
            };
            let id = fresh("instance");
            set.set(e("InstanceID"), val::uuid(id));
            if set.get(&e("MCALinkID")).is_some() {
                set.set(e("MCALinkID"), val::uuid(fresh("link")));
            }
            add_sub_descriptor_ref(model, id);
            model.header_metadata.push(set);
        }
        Change::AddBareSubDescriptor(class) => {
            let e = |s: &str| reg.element(s);
            let id = crate::derived_uuid(tf.seed, &format!("{}/added/{class}/instance", tf.id));
            let mut set =
                crate::klv::LocalSet::new(reg.set_key(&class)).with(e("InstanceID"), val::uuid(id));
            // The generation of the File Descriptor.
            let dkey = reg.set_key(descriptor_symbol(model));
            if let Some(g) = model
                .header_metadata
                .iter()
                .find(|s| s.key == dkey)
                .and_then(|d| d.get(&e("LinkedGenerationID")))
            {
                set.set(e("LinkedGenerationID"), g.to_vec());
            }
            add_sub_descriptor_ref(model, id);
            model.header_metadata.push(set);
        }
        Change::TimedTextResource(r) => {
            if tf.kind != crate::track_file::EssenceKind::TimedText {
                return Err(invalid(
                    "timed_text_resource: the Track File is not a timed text Track File",
                ));
            }
            let k = model.generic_streams.len();
            let id = crate::derived_uuid(tf.seed, &format!("{}/tt-resource/{k}", tf.id));
            let sid = crate::track_file::TT_RESOURCE_FIRST_SID + k as u32;
            let mut set = r.sub_descriptor(id, sid);
            // The generation of the File Descriptor.
            let e = |s: &str| reg.element(s);
            let dkey = reg.set_key(descriptor_symbol(model));
            if let Some(g) = model
                .header_metadata
                .iter()
                .find(|s| s.key == dkey)
                .and_then(|d| d.get(&e("LinkedGenerationID")))
            {
                set.set(e("LinkedGenerationID"), g.to_vec());
            }
            add_sub_descriptor_ref(model, id);
            model.header_metadata.push(set);
            model.generic_streams.push(crate::mxf::GenericStream {
                body_sid: sid,
                data: r.data(),
            });
        }
        Change::RemoveSet(class) => {
            let key = reg.set_key(&class);
            if !model.header_metadata.iter().any(|s| s.key == key) {
                return Err(invalid(format!(
                    "remove_set: the Track File has no {class} set"
                )));
            }
            model.header_metadata.retain(|s| s.key != key);
        }
        Change::CopySet(class, k) => {
            let key = reg.set_key(&class);
            let at = model
                .header_metadata
                .iter()
                .enumerate()
                .filter(|(_, s)| s.key == key)
                .nth(k)
                .map(|(i, _)| i)
                .ok_or_else(|| {
                    invalid(format!("copy_set: the Track File has no {class} set #{k}"))
                })?;
            let mut set = model.header_metadata[at].clone();
            let id = crate::derived_uuid(tf.seed, &format!("{}/copy/{class}/{k}", tf.id));
            set.set(reg.element("InstanceID"), val::uuid(id));
            model.header_metadata.insert(at + 1, set);
        }
        Change::DescriptorClass(class) => {
            let dkey = reg.set_key(descriptor_symbol(model));
            let d = model
                .header_metadata
                .iter_mut()
                .find(|s| s.key == dkey)
                .expect("a File Descriptor");
            d.key = reg.set_key(&class);
        }
        // Applied when the Track File was built.
        Change::GroupOfGroups => {
            let e = |s: &str| reg.element(s);
            let sg = model
                .sets("SoundfieldGroupLabelSubDescriptor")
                .next()
                .cloned()
                .ok_or_else(|| {
                    invalid("group_of_soundfield_groups: the Track File has no soundfield group")
                })?;
            let fresh = |label: &str| {
                crate::derived_uuid(tf.seed, &format!("{}/group-of-groups/{label}", tf.id))
            };
            let (id, link) = (fresh("instance"), fresh("link"));
            let mut gg =
                crate::klv::LocalSet::new(reg.set_key("GroupOfSoundfieldGroupsLabelSubDescriptor"))
                    .with(e("InstanceID"), val::uuid(id))
                    .with(
                        e("MCALabelDictionaryID"),
                        val::ul(reg.label("SMPTEST20678MainProgram")),
                    )
                    .with(e("MCALinkID"), val::uuid(link))
                    .with(e("MCATagSymbol"), val::utf16("ggMPg"))
                    .with(e("MCATagName"), val::utf16("Main Program"));
            // ST 2067-2 §5.3.6.5 Table 7: as the soundfield group's.
            for item in [
                "LinkedGenerationID",
                "MCATitle",
                "MCATitleVersion",
                "MCAAudioContentKind",
                "MCAAudioElementKind",
            ] {
                if let Some(v) = sg.get(&e(item)) {
                    gg.set(e(item), v.to_vec());
                }
            }
            let sg_key = reg.set_key("SoundfieldGroupLabelSubDescriptor");
            for s in model.header_metadata.iter_mut().filter(|s| s.key == sg_key) {
                s.set(e("GroupOfSoundfieldGroupsLinkID"), val::uuid_batch(&[link]));
            }
            add_sub_descriptor_ref(model, id);
            model.header_metadata.push(gg);
        }
        Change::Filler => {
            let e = |s: &str| reg.element(s);
            // The Sequence of the Top-Level File Package: the second one
            // (the Material Package's comes first).
            let clip = model
                .sets("SourceClip")
                .nth(1)
                .cloned()
                .ok_or_else(|| invalid("filler: the Track File has no file package clip"))?;
            let id = crate::derived_uuid(tf.seed, &format!("{}/filler", tf.id));
            let mut filler = crate::klv::LocalSet::new(reg.set_key("Filler"))
                .with(e("InstanceID"), val::uuid(id))
                .with(e("ComponentLength"), val::i64(0));
            for item in ["ComponentDataDefinition", "LinkedGenerationID"] {
                if let Some(v) = clip.get(&e(item)) {
                    filler.set(e(item), v.to_vec());
                }
            }
            let seq_key = reg.set_key("Sequence");
            let seq = model
                .header_metadata
                .iter_mut()
                .filter(|s| s.key == seq_key)
                .nth(1)
                .ok_or_else(|| invalid("filler: the Track File has no file package Sequence"))?;
            let mut ids: Vec<uuid::Uuid> = seq
                .get(&e("ComponentObjects"))
                .map(|b| {
                    b.get(8..)
                        .unwrap_or_default()
                        .as_chunks::<16>()
                        .0
                        .iter()
                        .map(|c| uuid::Uuid::from_bytes(*c))
                        .collect()
                })
                .unwrap_or_default();
            ids.push(id);
            seq.set(e("ComponentObjects"), val::uuid_batch(&ids));
            model.header_metadata.push(filler);
        }
        Change::EssencePartitions(n) => model.essence_partitions = n,
        Change::PartitionUnits(units) => {
            let total: usize = units.iter().sum();
            if total != model.essence.elements.len() {
                return Err(invalid(format!(
                    "essence_partitions: {total} edit units, the essence has {}",
                    model.essence.elements.len()
                )));
            }
            model.partition_units = units;
        }
        Change::ElementKey(k, key) => {
            if k >= model.essence.elements.len() {
                return Err(invalid(format!(
                    "essence_key#{k}: the Track File has no such element"
                )));
            }
            model.element_keys.push((k, key));
        }
        Change::SystemItem => model.system_item = true,
        Change::SystemItemTimecode => {
            model.system_item = true;
            model.system_item_timecode = true;
        }
        Change::SecondContainer(n) => {
            if model.essence.wrapping != crate::mxf::Wrapping::Frame
                || !matches!(model.index, Some(crate::mxf::IndexTable::Vbr { .. }))
                || n > model.essence.elements.len()
            {
                return Err(invalid(
                    "second_container: needs frame-wrapped essence with a VBR index and at most as many edit units as it has",
                ));
            }
            model.second_container = n;
        }
        Change::IndexUnits(n) => {
            if !matches!(model.index, Some(crate::mxf::IndexTable::Vbr { .. }))
                || n >= model.essence.elements.len()
            {
                return Err(invalid(
                    "index_units: needs a VBR index and fewer units than essence elements",
                ));
            }
            model.index_units = Some(n);
        }
        Change::IndexEntries => {
            let Some(crate::mxf::IndexTable::Cbr {
                edit_unit_byte_count,
            }) = model.index
            else {
                return Err(invalid("index_table: the Track File has no CBR index"));
            };
            if model.essence.wrapping != crate::mxf::Wrapping::Clip {
                return Err(invalid("index_table: the essence is not clip-wrapped"));
            }
            let units = model.duration();
            let bytes: usize = model.essence.elements.iter().map(Vec::len).sum();
            let kl = crate::klv::Klv {
                key: model.essence.key,
                length: model.essence.length,
                value: vec![0u8; bytes],
            }
            .encoded_len()
                - bytes as u64;
            // Each edit unit at its offset in the essence container,
            // after the key and length of the clip element.
            model.index = Some(crate::mxf::IndexTable::VbrUnits {
                flags: 0x80,
                offsets: (0..units)
                    .map(|i| kl + i * u64::from(edit_unit_byte_count))
                    .collect(),
            });
        }
        Change::IndexCbr(n) => {
            if model.index.is_none() {
                return Err(invalid("index_table: the Track File has no index"));
            }
            model.index = Some(crate::mxf::IndexTable::Cbr {
                edit_unit_byte_count: n,
            });
        }
        Change::Locator(class, item, text) => {
            let e = |s: &str| reg.element(s);
            let id = crate::derived_uuid(tf.seed, &format!("{}/locator/{class}", tf.id));
            let dkey = reg.set_key(descriptor_symbol(model));
            let d = model
                .header_metadata
                .iter_mut()
                .find(|s| s.key == dkey)
                .expect("a File Descriptor");
            let mut set =
                crate::klv::LocalSet::new(reg.set_key(class)).with(e("InstanceID"), val::uuid(id));
            if let Some(g) = d.get(&e("LinkedGenerationID")) {
                set.set(e("LinkedGenerationID"), g.to_vec());
            }
            set.set(e(item), val::utf16(&text));
            let mut ids: Vec<uuid::Uuid> = d
                .get(&e("Locators"))
                .map(|b| {
                    b.get(8..)
                        .unwrap_or_default()
                        .as_chunks::<16>()
                        .0
                        .iter()
                        .map(|c| uuid::Uuid::from_bytes(*c))
                        .collect()
                })
                .unwrap_or_default();
            ids.push(id);
            d.set(e("Locators"), val::uuid_batch(&ids));
            model.header_metadata.push(set);
        }
        Change::MultipleDescriptor => {
            let e = |s: &str| reg.element(s);
            let dkey = reg.set_key(descriptor_symbol(model));
            let at = model
                .header_metadata
                .iter()
                .position(|s| s.key == dkey)
                .expect("a File Descriptor");
            let d = &model.header_metadata[at];
            let inner = d.get(&e("InstanceID")).expect("InstanceID").to_vec();
            let id = crate::derived_uuid(tf.seed, &format!("{}/multiple-descriptor", tf.id));
            let mut set = crate::klv::LocalSet::new(reg.set_key("MultipleDescriptor"))
                .with(e("InstanceID"), val::uuid(id));
            // The File Descriptor items of the essence it describes.
            for item in [
                "LinkedGenerationID",
                "SampleRate",
                "EssenceLength",
                "ContainerFormat",
            ] {
                if let Some(v) = d.get(&e(item)) {
                    set.set(e(item), v.to_vec());
                }
            }
            set.set(
                e("FileDescriptors"),
                val::uuid_batch(&[uuid::Uuid::from_slice(&inner).expect("16 bytes")]),
            );
            let package = reg.set_key("SourcePackage");
            for p in model
                .header_metadata
                .iter_mut()
                .filter(|s| s.key == package && s.get(&e("EssenceDescription")) == Some(&inner[..]))
            {
                p.set(e("EssenceDescription"), val::uuid(id));
            }
            model.header_metadata.insert(at, set);
        }
        Change::DmTrack(is_static, framework_key) => {
            let e = |s: &str| reg.element(s);
            let fresh =
                |label: &str| crate::derived_uuid(tf.seed, &format!("{}/dm-track/{label}", tf.id));
            let (track_id, seq_id, marker_id, framework_id) = (
                fresh("track"),
                fresh("sequence"),
                fresh("marker"),
                fresh("framework"),
            );
            let generation = model.header_metadata[0]
                .get(&e("LinkedGenerationID"))
                .map(<[u8]>::to_vec);
            let package_key = reg.set_key("SourcePackage");
            let package = model
                .header_metadata
                .iter_mut()
                .find(|s| s.key == package_key)
                .ok_or_else(|| invalid("dm_track: the Track File has no File Package"))?;
            let mut tracks: Vec<uuid::Uuid> = package
                .get(&e("PackageTracks"))
                .map(|b| {
                    b.get(8..)
                        .unwrap_or_default()
                        .as_chunks::<16>()
                        .0
                        .iter()
                        .map(|c| uuid::Uuid::from_bytes(*c))
                        .collect()
                })
                .unwrap_or_default();
            tracks.push(track_id);
            package.set(e("PackageTracks"), val::uuid_batch(&tracks));
            let rate = model
                .sets("TimelineTrack")
                .next()
                .and_then(|t| t.get(&e("EditRate")))
                .map(<[u8]>::to_vec)
                .ok_or_else(|| invalid("dm_track: the Track File has no Timeline Track"))?;
            let duration = val::i64(tf.duration as i64);
            let dm = val::ul(reg.label("DescriptiveMetadataTrack"));
            let mut track = if is_static {
                crate::klv::LocalSet::new(reg.set_key("StaticTrack"))
            } else {
                crate::klv::LocalSet::new(reg.set_key("EventTrack"))
                    .with(e("EventTrackEditRate"), rate)
                    .with(e("EventTrackOrigin"), val::i64(0))
            };
            track.set(e("InstanceID"), val::uuid(track_id));
            track.set(e("TrackID"), val::u32(3));
            track.set(e("TrackName"), val::utf16("Descriptive Metadata"));
            let Some(framework_key) = framework_key else {
                // A track without a Sequence, and so without the sets
                // below it.
                if let Some(g) = &generation {
                    track.set(e("LinkedGenerationID"), g.clone());
                }
                model.header_metadata.push(track);
                return Ok(());
            };
            track.set(e("TrackSegment"), val::uuid(seq_id));
            // ST 377-1 Annex A.1: the Preface DM Schemes lists every
            // Descriptive Metadata Scheme the file uses. The DMS-1
            // frameworks (ST 380) without an extension are of the standard
            // scheme of their kind; a scheme of another framework is not
            // known here (a private scheme is listed by its own case).
            let dms1 = [
                ("ProductionFramework", "MXFDMS1ProductionFrameworkStandard"),
                ("ClipFramework", "MXFDMS1ClipFrameworkStandard"),
                ("SceneFramework", "MXFDMS1SceneFrameworkStandard"),
            ];
            if let Some((_, scheme)) = dms1
                .iter()
                .find(|(set, _)| reg.set_key(set) == framework_key)
            {
                let preface = model
                    .set_mut("Preface")
                    .ok_or_else(|| invalid("dm_track: the Track File has no Preface"))?;
                let schemes =
                    val::ul_batch_with(preface.get(&e("DescriptiveSchemes")), reg.label(scheme));
                preface.set(e("DescriptiveSchemes"), schemes);
            }
            let mut sequence = crate::klv::LocalSet::new(reg.set_key("Sequence"))
                .with(e("InstanceID"), val::uuid(seq_id))
                .with(e("ComponentDataDefinition"), dm.clone())
                .with(e("ComponentObjects"), val::uuid_batch(&[marker_id]));
            let mut marker = crate::klv::LocalSet::new(reg.set_key("DescriptiveMarker"))
                .with(e("InstanceID"), val::uuid(marker_id))
                .with(e("ComponentDataDefinition"), dm)
                .with(e("DescribedTrackIDs"), val::batch(&[val::u32(2)], 4))
                .with(e("DescriptiveFrameworkObject"), val::uuid(framework_id));
            if !is_static {
                sequence.set(e("ComponentLength"), duration.clone());
                marker.set(e("ComponentLength"), duration);
                marker.set(e("EventPosition"), val::i64(0));
            }
            let framework = crate::klv::LocalSet::new(framework_key)
                .with(e("InstanceID"), val::uuid(framework_id));
            for mut s in [track, sequence, marker, framework] {
                if let Some(g) = &generation {
                    s.set(e("LinkedGenerationID"), g.clone());
                }
                model.header_metadata.push(s);
            }
        }
        Change::SecondMaterialPackage => copy_package(
            tf,
            "MaterialPackage",
            "material_packages",
            "material-package-2",
        )?,
        Change::LowerLevelPackage => {
            copy_package(tf, "SourcePackage", "source_packages", "source-package-2")?
        }
        Change::Rate(_)
        | Change::SampleRate(_)
        | Change::Frames(_)
        | Change::Width(_)
        | Change::Height(_)
        | Change::Layout(_)
        | Change::Encryption(_) => {}
        Change::IndexFlags(f) => match &mut model.index {
            Some(crate::mxf::IndexTable::Vbr { flags, .. })
            | Some(crate::mxf::IndexTable::VbrUnits { flags, .. }) => *flags = f,
            _ => return Err(invalid("index_flags: the Track File has no VBR index")),
        },
        Change::EssenceElement(k, append, bytes) => {
            let e = model.essence.elements.get_mut(k).ok_or_else(|| {
                invalid(format!(
                    "essence_element/{k}: the Track File has no such element"
                ))
            })?;
            if append {
                e.extend_from_slice(&bytes);
            } else {
                *e = bytes;
            }
        }
        Change::GenericStreamData(k, data) => {
            let g = model.generic_streams.get_mut(k).ok_or_else(|| {
                invalid(format!(
                    "generic_stream/{k}: the Track File has no such stream"
                ))
            })?;
            g.data = data;
        }
        Change::TargetFrames(n) => {
            let key = reg.set_key("TargetFrameSubDescriptor");
            let e = |s: &str| reg.element(s);
            let first = model
                .header_metadata
                .iter()
                .find(|s| s.key == key)
                .cloned()
                .ok_or_else(|| invalid("target_frames: the Track File has no Target Frame"))?;
            let stream =
                model.generic_streams.first().cloned().ok_or_else(|| {
                    invalid("target_frames: the Track File has no Generic Stream")
                })?;
            let sid = stream.body_sid;
            for k in 1..n {
                let mut set = first.clone();
                let id = crate::derived_uuid(tf.seed, &format!("{}/target-frame/{k}", tf.id));
                set.set(e("InstanceID"), val::uuid(id));
                set.set(e("TargetFrameEssenceStreamID"), val::u32(sid + k as u32));
                add_sub_descriptor_ref(model, id);
                model.header_metadata.push(set);
                model.generic_streams.push(crate::mxf::GenericStream {
                    body_sid: sid + k as u32,
                    data: stream.data.clone(),
                });
            }
        }
        Change::IndexShift(n, from) => match &mut model.index {
            Some(crate::mxf::IndexTable::VbrUnits { offsets, .. }) => {
                for o in offsets.iter_mut().skip(from) {
                    *o = o.checked_add_signed(n).ok_or_else(|| {
                        invalid("index_offsets: an offset out of range".to_string())
                    })?;
                }
            }
            // A frame-wrapped VBR index, computed from the essence when
            // written: shifted then.
            Some(crate::mxf::IndexTable::Vbr { .. }) => model.index_shift = Some((n, from as u64)),
            _ => {
                return Err(invalid(
                    "index_offsets: the Track File has no per-unit index of a clip",
                ))
            }
        },
        Change::Omit | Change::OmitFile => unreachable!("applied to the package"),
        Change::FileName(n) => tf.file_name = n,
        Change::Content(b) => tf.content = Some(b),
        Change::Klv(k) => {
            let sel = |s: &str| match s {
                "primer" => Selector::Primer,
                "fill" => Selector::Fill,
                "descriptor" => Selector::Set(reg.set_key(descriptor_symbol(model))),
                s => Selector::Set(reg.set_key(s)),
            };
            let op = match k {
                KlvChange::Remove(s) => KlvOp::Remove(sel(&s)),
                KlvChange::Duplicate(s) => KlvOp::Duplicate(sel(&s)),
                KlvChange::MoveAfter(a, b) => KlvOp::MoveAfter(sel(&a), sel(&b)),
                KlvChange::Partition(partition, field, value) => KlvOp::Partition {
                    partition,
                    field,
                    value,
                },
                KlvChange::Rip(entry, offset) => KlvOp::RipOffset { entry, offset },
                KlvChange::RipBodySid(entry, body_sid) => KlvOp::RipBodySid { entry, body_sid },
                KlvChange::RipRemove(entry) => KlvOp::RipRemove(entry),
                KlvChange::RipSwap(a, b) => KlvOp::RipSwap(a, b),
                KlvChange::IndexItemRemove(segment, tag) => KlvOp::IndexItemRemove { segment, tag },
                KlvChange::IndexItemPatch(segment, tag, at, bytes, whole) => {
                    KlvOp::IndexItemPatch {
                        segment,
                        tag,
                        at,
                        bytes,
                        whole,
                    }
                }
                KlvChange::LongBer(s, n) => KlvOp::LongBer(sel(&s), n),
                KlvChange::PartitionKey(n, key) => KlvOp::PartitionKey(n, key),
                KlvChange::DeclaredLength(s, n, false) => KlvOp::DeclaredLength(sel(&s), n),
                KlvChange::DeclaredLength(s, n, true) => KlvOp::DeclaredLengthMore(sel(&s), n),
                KlvChange::Primer(tag, change) => KlvOp::PrimerEntry { tag, change },
            };
            tf.klv_ops.push(op);
            // An item, partition or Random Index Pack entry the file does
            // not have is a recipe error, not a panic when it is written.
            crate::edit::try_apply_ops(&tf.model.write(), &tf.klv_ops).map_err(invalid)?;
        }
        Change::Kag(k) => model.kag_size = k,
        Change::Index(None) => model.index = None,
        Change::Index(Some(p)) => model.index_placement = p,
        Change::IndexEditRate(q) => model.index_edit_rate = (q.num, q.den),
        Change::Rip(b) => model.random_index_pack = b,
        Change::Footer(b) => model.footer = b,
        Change::FooterHeaderMetadata(b) => model.footer_header_metadata = b,
        Change::Header(s) => model.header_status = s,
        Change::Item {
            set,
            instance,
            element,
            value,
        } => {
            let set = if set == "descriptor" {
                descriptor_symbol(model).to_string()
            } else {
                set
            };
            if model.sets(&set).next().is_none() {
                return Err(invalid(format!("the Track File has no {set} set")));
            }
            let ul = element_ul(&element).expect("checked when parsed");
            let key = reg.set_key(&set);
            if instance.is_some_and(|k| model.sets(&set).nth(k).is_none()) {
                return Err(invalid(format!(
                    "the Track File has no {set} set #{instance:?}"
                )));
            }
            let refs = match &value {
                ItemValue::Refs(list) => {
                    let mut ids = Vec::new();
                    for (symbol, k) in list {
                        let id = model
                            .sets(symbol)
                            .nth(*k)
                            .and_then(|s| s.get(&reg.element("InstanceID")))
                            .and_then(|b| uuid::Uuid::from_slice(b).ok())
                            .ok_or_else(|| {
                                invalid(format!("the Track File has no {symbol} set #{k}"))
                            })?;
                        ids.push(id);
                    }
                    Some(val::uuid_batch(&ids))
                }
                ItemValue::CopyOf(symbol, k, el) => {
                    let from =
                        element_ul(el).ok_or_else(|| invalid(format!("{el} is not an element")))?;
                    Some(
                        model
                            .sets(symbol)
                            .nth(*k)
                            .and_then(|s| s.get(&from))
                            .ok_or_else(|| {
                                invalid(format!("the Track File has no {symbol} #{k} {el}"))
                            })?
                            .to_vec(),
                    )
                }
                _ => None,
            };
            for (_, s) in model
                .header_metadata
                .iter_mut()
                .filter(|s| s.key == key)
                .enumerate()
                .filter(|(i, _)| instance.is_none_or(|k| k == *i))
            {
                match &value {
                    ItemValue::Bytes(v) => {
                        s.set(ul, v.clone());
                    }
                    ItemValue::Remove => {
                        s.remove(&ul);
                    }
                    ItemValue::Refs(_) | ItemValue::CopyOf(..) => {
                        s.set(ul, refs.clone().expect("refs resolved"));
                    }
                    ItemValue::Repeat => {
                        let value = s
                            .get(&ul)
                            .ok_or_else(|| invalid(format!("the {set} set has no {element}")))?
                            .to_vec();
                        s.items.push(crate::klv::Item { ul, value });
                    }
                    ItemValue::Patch(at, bytes) => {
                        let mut v = s
                            .get(&ul)
                            .ok_or_else(|| invalid(format!("the {set} set has no {element}")))?
                            .to_vec();
                        if at + bytes.len() > v.len() {
                            return Err(invalid(format!(
                                "the patch runs past the {} bytes of {element}",
                                v.len()
                            )));
                        }
                        v[*at..at + bytes.len()].copy_from_slice(bytes);
                        s.set(ul, v);
                    }
                }
            }
        }
    }
    Ok(())
}

impl Imp {
    /// The package of `recipe`: every identifier, date and payload byte
    /// derived from its seed under the role paths `trackfile/<role>/<hash>`
    /// and `imp/…`, then its mutations applied. Named by the recipe's case
    /// name ([`Recipe::case_name`]).
    ///
    /// The hash in a label is that of the spec of the object the
    /// identifier names: a Track File's normalized `[[track_file]]`, the
    /// Application it is written for and its mutations; a CPL's `[[cpl]]`,
    /// the hashes of its Track Files and the recipe hash; the recipe hash
    /// for the Packing List and Asset Map. Two recipes
    /// of one seed thus give different Ids to different bytes, and adding a
    /// Track File leaves the Ids of the others as they were.
    pub fn from_recipe(recipe: &Recipe) -> Result<Imp, RecipeError> {
        let r = recipe.normalized()?;
        let case = recipe.case()?;
        let seed = r.seed;
        let package_core = core(r.core.as_deref().expect("normalized"))?;
        let mut imp = Imp::new(app(&r.cpls[0].app)?).seed(seed);
        imp.core = Some(package_core);
        let mut track_hashes = std::collections::BTreeMap::new();
        for t in &r.track_files {
            let mut q = rate(t.rate.as_deref().expect("normalized"))?;
            let mut frames = t.frames.expect("normalized");
            let (mut width, mut height) = (t.width, t.height);
            let mut interlaced = t.layout.as_deref() == Some("interlaced");
            let mut sample_rate = 48_000;
            // `rate` and `frames` mutations build the Track File anew.
            for m in &r.mutations {
                match parse_mutation(m, &r)? {
                    Mutation::Track(role, Change::Rate(x)) if role == t.role => q = x,
                    Mutation::Track(role, Change::Frames(n)) if role == t.role => frames = n,
                    Mutation::Track(role, Change::SampleRate(n)) if role == t.role => {
                        sample_rate = n
                    }
                    Mutation::Track(role, Change::Width(n)) if role == t.role => width = Some(n),
                    Mutation::Track(role, Change::Height(n)) if role == t.role => height = Some(n),
                    Mutation::Track(role, Change::Layout(b)) if role == t.role => interlaced = b,
                    _ => {}
                }
            }
            if interlaced {
                let h = height.unwrap_or(0);
                if h % 2 != 0 || t.encryption.is_some() || t.showcase == Some(true) {
                    return Err(invalid(format!(
                        "Track File {:?}: an interlaced picture is built of an even height, \
                         without encryption or showcase essence",
                        t.role
                    )));
                }
            }
            let player = r
                .cpls
                .iter()
                .find(|c| plays(c, &t.role))
                .map(|c| app(&c.app))
                .transpose()?
                .unwrap_or(imp.app);
            let prefix = format!("trackfile/{}/", t.role);
            let hash = spec_hash(&serde_json::json!({
                "track_file": t,
                "player": app_name(player),
                "mutations": r
                    .mutations
                    .iter()
                    .filter(|m| m.target.starts_with(&prefix))
                    .collect::<Vec<_>>(),
            }));
            let role = format!("trackfile/{}/{hash}", t.role);
            track_hashes.insert(t.role.clone(), hash);
            let mut tf = match t.kind.as_str() {
                "picture" => {
                    let a = app(t.app.as_deref().expect("normalized"))?;
                    TrackFile::picture_j2k(a)
                        .seed(seed)
                        .role(role)
                        .width(width.expect("normalized"))
                        .height(height.expect("normalized"))
                        .bit_depth(t.bits.expect("normalized"))
                        .color(if t.color.as_deref() == Some("rgb") {
                            ColorModel::Rgb444
                        } else {
                            ColorModel::YCbCr422
                        })
                        .ht(t.ht.expect("normalized"))
                        .interlaced(interlaced)
                        .showcase(t.showcase == Some(true))
                        .edit_rate(q.num, q.den)
                        .frames(u32::try_from(frames).map_err(|_| invalid("too many frames"))?)
                        .build()
                }
                "audio" => TrackFile::audio_pcm(sample_rate, t.channels.expect("normalized"))
                    .seed(seed)
                    .role(role)
                    .showcase(t.showcase == Some(true))
                    .frames_at(frames, q)
                    .build(),
                "isxd" => TrackFile::isxd()
                    .seed(seed)
                    .role(role)
                    .edit_rate(q.num, q.den)
                    .frames(frames)
                    .build(),
                "iab" => TrackFile::iab()
                    .seed(seed)
                    .role(role)
                    .for_app(player)
                    .edit_rate(q.num, q.den)
                    .frames(frames)
                    .build(),
                "aces" => TrackFile::aces()
                    .seed(seed)
                    .role(role)
                    .width(t.width.expect("normalized"))
                    .height(t.height.expect("normalized"))
                    .edit_rate(q.num, q.den)
                    .frames(frames)
                    .build(),
                "sadm" => TrackFile::sadm()
                    .seed(seed)
                    .role(role)
                    .edit_rate(q.num, q.den)
                    .frames(frames)
                    .build(),
                k @ ("anc" | "cdp") => TrackFile::ancillary()
                    .cdp(k == "cdp")
                    .seed(seed)
                    .role(role)
                    .edit_rate(q.num, q.den)
                    .frames(frames)
                    .build(),
                "mpeg" => TrackFile::mpeg_video()
                    .seed(seed)
                    .role(role)
                    .edit_rate(q.num, q.den)
                    .frames(frames)
                    .build(),
                "adm" => TrackFile::audio_pcm(48_000, t.channels.expect("normalized"))
                    .adm(true)
                    .seed(seed)
                    .role(role)
                    .frames_at(frames, q)
                    .build(),
                _ => TrackFile::timed_text()
                    .seed(seed)
                    .role(role)
                    .for_app(player)
                    .edit_rate(q.num, q.den)
                    .frames(frames)
                    .build(),
            };
            if let Some(mode) = t.encryption.as_deref().and_then(crate::crypt::Mode::parse) {
                let mut edits = crate::crypt::TripletEdits::default();
                for m in &r.mutations {
                    if let Mutation::Track(role, Change::Encryption(e)) = parse_mutation(m, &r)? {
                        if role == t.role {
                            e.apply(&mut edits);
                        }
                    }
                }
                crate::crypt::encrypt(&mut tf.model, seed, tf.id, mode, &edits);
            }
            tf.role = t.role.clone();
            imp.track_files.push(tf);
        }
        for c in &r.cpls {
            imp.cpls.push(CplSpec {
                app: app(&c.app)?,
                track_files: c.track_files.clone(),
            });
            imp.cpl_salts.push(spec_hash(&serde_json::json!({
                "cpl": c,
                "track_files": c
                    .track_files
                    .iter()
                    .flat_map(|g| g.split(['+', '|']))
                    .map(|role| &track_hashes[role])
                    .collect::<Vec<_>>(),
                "recipe": case.hash,
            })));
        }
        imp.package_salt = Some(case.hash.clone());
        for o in &r.opls {
            imp.opls.push(OplSpec {
                cpl: o.cpl,
                macros: o
                    .macros
                    .iter()
                    .map(|m| OplMacro::from_name(m).expect("normalized"))
                    .collect(),
            });
        }
        for s in &r.scms {
            imp.scms.push(ScmSpec {
                sidecars: s
                    .sidecars
                    .iter()
                    .map(|sc| SidecarSpec {
                        role: sc.role.clone(),
                        cpls: sc.cpls.clone(),
                    })
                    .collect(),
            });
        }
        for m in &r.mutations {
            match parse_mutation(m, &r)? {
                Mutation::Track(role, Change::Omit) => {
                    imp.track_files.retain(|t| t.role != role);
                    for c in &mut imp.cpls {
                        c.track_files.retain(|r| *r != role);
                    }
                }
                Mutation::Track(role, Change::OmitFile) => imp.unwritten.push(role),
                Mutation::Track(role, change) => {
                    let tf = imp
                        .track_files
                        .iter_mut()
                        .find(|t| t.role == role)
                        .expect("checked");
                    apply(tf, change)?;
                }
                Mutation::Xml(e) => imp.xml_edits.push(e),
                Mutation::Cert(doc, e) => imp.cert_edits.push((doc, e)),
                Mutation::Package(e) => imp.package_edits.push(e),
            }
        }
        // A split into essence partitions that cannot be written is an
        // error, whatever mutation came last, not a file in one partition.
        for tf in &imp.track_files {
            tf.model
                .partition_split()
                .map_err(|e| invalid(format!("trackfile/{}: {e}", tf.role)))?;
        }
        // The KLV edits on the file as the last mutation leaves it: a
        // later mutation may take away what an edit names (the Random
        // Index Pack, a partition), which is an error here, not a panic
        // when the file is written.
        for tf in imp.track_files.iter().filter(|t| t.content.is_none()) {
            if !tf.klv_ops.is_empty() {
                crate::edit::try_apply_ops(&tf.model.write(), &tf.klv_ops)
                    .map_err(|e| invalid(format!("trackfile/{}: {e}", tf.role)))?;
            }
        }
        for s in &r.signed {
            match s.as_str() {
                "cpl" => imp.signed.extend((0..imp.cpls.len()).map(Doc::Cpl)),
                "pkl" => imp.signed.push(Doc::Pkl),
                _ => imp.signed.extend((0..imp.scms.len()).map(Doc::Scm)),
            }
        }
        imp.volumes = r.volumes.as_ref().map(|v| crate::imp::Volumes {
            count: v.count,
            placed: v.place.iter().map(|(r, n)| (r.clone(), *n)).collect(),
            split: v
                .split
                .iter()
                .map(|(r, n)| (r.clone(), n.clone()))
                .collect(),
        });
        imp.supplemental = r.supplemental.as_ref().map(|s| crate::imp::Supplemental {
            cpls: s.cpls.clone(),
            track_files: s.track_files.clone(),
            lists: s.lists.clone(),
            copies: s.copies.clone(),
        });
        // The folder a package is written in is named after its case.
        if let Some(folder) = imp.folder_name() {
            if case.name.rsplit('/').next() != Some(folder) {
                return Err(invalid(format!(
                    "package/folder_name {folder:?}: the case {:?} is not named so",
                    case.name
                )));
            }
        }
        imp.readme = Some(crate::readme::readme(&r, &case));
        imp.case = Some(case);
        imp.check_package_edits().map_err(invalid)?;
        Ok(imp)
    }
}

/// The recipe file of case `name` under `dir`: `<dir>/<name>.toml`.
pub fn find_recipe(name: &str, dir: impl AsRef<Path>) -> Option<std::path::PathBuf> {
    if name.is_empty()
        || name
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..")
    {
        return None;
    }
    let path = dir.as_ref().join(format!("{name}.toml"));
    path.is_file().then_some(path)
}

/// The names of the cases under `dir`: the path of each `*.toml` below it
/// without `.toml`, `/` between folders, sorted.
pub fn case_names(dir: impl AsRef<Path>) -> Vec<String> {
    let dir = dir.as_ref();
    let mut names = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for p in std::fs::read_dir(&d)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok().map(|e| e.path()))
        {
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "toml") {
                let rel = p.strip_prefix(dir).expect("below dir").with_extension("");
                let parts: Vec<String> = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().to_string())
                    .collect();
                names.push(parts.join("/"));
            }
        }
    }
    names.sort();
    names
}

/// The cases under `dir` that `query` names: the case of that full name,
/// else every case whose last part is `query` (`active-area-outside-display`
/// for `mutations/st2067-2-2020/active-area-outside-display`). More than
/// one: the short name is ambiguous.
pub fn matching_cases(query: &str, dir: impl AsRef<Path>) -> Vec<String> {
    // Compared as text, not looked up on disk: on a case-insensitive file
    // system `Presets/App2e2020-Base` would find a file too.
    let names = case_names(dir);
    if names.iter().any(|n| n == query) {
        return vec![query.to_string()];
    }
    names
        .into_iter()
        .filter(|n| n.rsplit('/').next() == Some(query))
        .collect()
}

/// The package of case `name`, from its recipe `<dir>/<name>.toml`, after
/// checking that the recipe's `case` is `name`.
pub fn build_case(name: &str, dir: impl AsRef<Path>) -> Result<Imp, RecipeError> {
    let path = find_recipe(name, &dir).unwrap_or_else(|| dir.as_ref().join(format!("{name}.toml")));
    let text = std::fs::read_to_string(&path)
        .map_err(|e| RecipeError::Io(format!("case {name}: {}: {e}", path.display())))?;
    let recipe = Recipe::from_toml(&text)?;
    if recipe.case.as_deref() != Some(name) {
        return Err(RecipeError::WrongCase {
            name: name.to_string(),
            says: recipe.case,
        });
    }
    Imp::from_recipe(&recipe)
}

/// A file of a package: its name and bytes.
pub type PackageFile = (String, Vec<u8>);

/// The package of a recipe (`case.toml` text), in memory: its case and
/// the file names and bytes [`Imp::write_to_dir`] would write. Needs no
/// file system, so it runs in a browser too.
pub fn build_case_in_memory(toml: &str) -> Result<(Case, Vec<PackageFile>), RecipeError> {
    let recipe = Recipe::from_toml(toml)?;
    let case = recipe.case()?;
    Ok((case, Imp::from_recipe(&recipe)?.write_to_memory()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &str = r#"
format = 10
name = "two-editions"
seed = 7

[[track_file]]
role = "picture"
kind = "picture"
app = "app2e2023"

[[track_file]]
role = "audio"
kind = "audio"

[[cpl]]
app = "app2e2023"
track_files = ["picture", "audio"]

[[cpl]]
app = "app2e2026"
track_files = ["picture", "audio"]
"#;

    #[test]
    fn toml_round_trip_keeps_the_case() {
        let r = Recipe::from_toml(TWO).unwrap();
        let back = Recipe::from_toml(&r.to_toml()).unwrap();
        assert_eq!(r, back);
        assert_eq!(r.case().unwrap(), back.case().unwrap());
        // Not committed: named by its name.
        assert_eq!(r.case_name().unwrap(), "two-editions");
        let hash = r.hash().unwrap();
        assert_eq!(hash.len(), 8);
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    }

    /// A committed recipe is named by its path under `corpus/recipes/`;
    /// the same preset of another seed is not committed.
    #[test]
    fn committed_recipes_are_named_by_their_path() {
        let base = Recipe::preset("app2e2020-base", 5).unwrap();
        assert_eq!(base.case_name().unwrap(), "presets/app2e2020-base");
        let other = Recipe::preset("app2e2020-base", 6).unwrap();
        assert_eq!(other.case_name().unwrap(), "app2e2020-base");
        let two = Recipe::from_toml(crate::rule_cases::TWO_EDITIONS).unwrap();
        assert_eq!(two.case_name().unwrap(), "presets/app2e-two-editions");
        let m = crate::rule_cases::RULE_MUTATIONS
            .iter()
            .find(|m| m.code == "ST429-8:2007:6.5/TypeNotMime")
            .unwrap();
        assert_eq!(
            m.recipe().unwrap().case_name().unwrap(),
            "mutations/st429-8-2007/type-not-mime"
        );
    }

    /// A KLV edit is checked on the file the last mutation leaves: an
    /// entry of the Random Index Pack a later mutation takes away with the
    /// whole pack is a recipe error, not a panic when the file is written.
    #[test]
    fn a_klv_edit_a_later_mutation_undoes_is_an_error() {
        let mut r = Recipe::preset("app2e2020-base", 5).unwrap();
        r.mutations.push(MutationSpec {
            target: "trackfile/picture/klv/rip/1".into(),
            value: "remove".into(),
        });
        assert!(Imp::from_recipe(&r).is_ok());
        r.mutations.push(MutationSpec {
            target: "trackfile/picture/random_index_pack".into(),
            value: "false".into(),
        });
        let e = Imp::from_recipe(&r).unwrap_err().to_string();
        assert!(e.contains("trackfile/picture"), "{e}");
    }

    #[test]
    fn explicit_defaults_hash_like_omitted_ones() {
        let r = Recipe::from_toml(TWO).unwrap();
        let n = r.normalized().unwrap();
        assert_eq!(r.hash().unwrap(), n.hash().unwrap());
    }

    #[test]
    fn every_field_changes_the_hash() {
        let base = Recipe::from_toml(TWO).unwrap();
        let hash = base.hash().unwrap();
        type Edit = Box<dyn Fn(&mut Recipe)>;
        let edits: Vec<Edit> = vec![
            Box::new(|r| r.seed = 8),
            Box::new(|r| r.core = Some("2016".into())),
            Box::new(|r| r.track_files[0].width = Some(3840)),
            Box::new(|r| r.track_files[0].height = Some(2160)),
            Box::new(|r| r.track_files[0].bits = Some(12)),
            Box::new(|r| r.track_files[0].color = Some("ycc".into())),
            Box::new(|r| r.track_files[0].ht = Some(true)),
            Box::new(|r| r.track_files[0].rate = Some("25/1".into())),
            Box::new(|r| r.track_files[0].frames = Some(4)),
            Box::new(|r| r.track_files[0].app = Some("app2e2020".into())),
            Box::new(|r| r.track_files[1].channels = Some(6)),
            Box::new(|r| r.cpls[1].app = "app2e2020".into()),
            Box::new(|r| {
                r.cpls[1].track_files.pop();
            }),
            Box::new(|r| {
                r.mutations.push(MutationSpec {
                    target: "trackfile/picture/kag_size".into(),
                    value: "512".into(),
                })
            }),
        ];
        for (i, edit) in edits.iter().enumerate() {
            let mut r = base.clone();
            edit(&mut r);
            assert_ne!(r.hash().unwrap(), hash, "edit {i}");
        }
        let mut renamed = base.clone();
        renamed.name = "other".into();
        assert_ne!(renamed.hash().unwrap(), hash);
        assert_eq!(renamed.case_name().unwrap(), "other");
        // The case name is part of the recipe, so of its hash.
        let mut committed = base.clone();
        committed.case = Some("presets/two-editions".into());
        assert_ne!(committed.hash().unwrap(), hash);
        assert_eq!(committed.case_name().unwrap(), "presets/two-editions");
    }

    #[test]
    fn bad_recipes_say_what_is_wrong() {
        let err = |t: &str| Recipe::from_toml(t).unwrap_err().to_string();
        assert!(err(&TWO.replace("seed = 7", "seed = 7\ncolour = 1")).contains("colour"));
        assert!(err(&TWO.replace("format = 10", "format = 2")).contains("format 2"));
        assert!(err(&TWO.replace("\"app2e2026\"", "\"app9\"")).contains("app9"));
        assert!(
            err(&TWO.replace("kind = \"audio\"", "kind = \"audio\"\nwidth = 3"))
                .contains("width does not apply")
        );
        assert!(
            err(&TWO.replace("kind = \"audio\"", "kind = \"audio\"\nchannels = 3"))
                .contains("3 channels")
        );
        assert!(err(&TWO.replace("name = \"two-editions\"", "name = \"Two\"")).contains("name"));
        let case = |c: &str| err(&TWO.replace("seed = 7", &format!("case = \"{c}\"\nseed = 7")));
        assert!(case("two-editions").contains("a folder and a name"));
        assert!(case("presets/other").contains("does not end in its name"));
        assert!(case("../two-editions").contains("lowercase letters"));
        assert!(case("Presets/two-editions").contains("lowercase letters"));
        assert!(err(&TWO.replace(
            "[\"picture\", \"audio\"]\n\n[[cpl]]",
            "[\"picture\", \"sound\"]\n\n[[cpl]]"
        ))
        .contains("sound"));
        assert!(err(&format!(
            "{TWO}\n[[mutation]]\ntarget = \"trackfile/picture/kag\"\nvalue = \"1\"\n"
        ))
        .contains("unknown field"));
        let volumes = |v: &str| err(&format!("{TWO}\n[volumes]\n{v}\n"));
        assert!(volumes("count = 1").contains("count 1"));
        assert!(volumes("count = 2\nplace = { sound = 2 }").contains("sound"));
        assert!(volumes("count = 2\nplace = { audio = 3 }").contains("volume 3"));
        assert!(volumes("count = 2\nsplit = { picture = [1] }").contains("fewer than 2"));
        assert!(
            volumes("count = 2\nplace = { picture = 2 }\nsplit = { picture = [1, 2] }")
                .contains("both placed and split")
        );
        let sup = |v: &str| err(&format!("{TWO}\n[supplemental]\n{v}\n"));
        assert!(sup("cpls = [2]").contains("no CPL 2"));
        assert!(sup("cpls = [1, 1]").contains("CPL 1 twice"));
        assert!(sup("cpls = []").contains("at least one CPL"));
        assert!(sup("cpls = [0, 1]").contains("at least one CPL"));
        assert!(sup("cpls = [1]\ntrack_files = [\"sound\"]").contains("sound"));
        assert!(sup("cpls = [1]\nlists = [\"sound\"]").contains("sound"));
        assert!(sup("cpls = [1]\ncopies = [\"sound\"]").contains("sound"));
        assert!(sup("cpls = [1]\nlists = [\"picture\"]\ncopies = [\"picture\"]").contains("twice"));
        assert!(sup("cpls = [1]\ntrack_files = [\"audio\"]")
            .contains("CPL 0 of the original plays \"audio\""));
        assert!(
            sup("cpls = [1]\ntrack_files = [\"picture\"]\nlists = [\"picture\"]").contains("twice")
        );
        assert!(err(&format!(
            "{TWO}\n[volumes]\ncount = 2\n\n[supplemental]\ncpls = [1]\n"
        ))
        .contains("not built with [volumes]"));
        assert!(err(&format!(
            "{TWO}\n[[mutation]]\ntarget = \"supplemental/pkl/Size\"\nvalue = \"text:1\"\n"
        ))
        .contains("no [supplemental]"));
        assert!(err(&format!(
            "{TWO}\n[supplemental]\ncpls = [1]\n\n[[mutation]]\ntarget = \"supplemental/cpl/Id\"\nvalue = \"text:1\"\n"
        ))
        .contains("supplemental/pkl/<Element>"));
        assert!(Recipe::preset("app2e2020-hdr", 1)
            .unwrap_err()
            .to_string()
            .contains("hdr"));
        assert!(Recipe::preset("app9-base", 1)
            .unwrap_err()
            .to_string()
            .contains("app9"));
    }

    #[test]
    fn recipes_that_would_not_build_are_refused() {
        let err = |t: &str| Recipe::from_toml(t).unwrap_err().to_string();
        let mutation = |target: &str, value: &str| {
            err(&format!(
                "{TWO}\n[[mutation]]\ntarget = \"trackfile/picture/{target}\"\nvalue = \"{value}\"\n"
            ))
        };
        assert!(mutation("item/NoSuchSet/EditRate", "u32:1").contains("NoSuchSet"));
        assert!(mutation("item/TimelineTrack/NoSuchElement", "u32:1").contains("NoSuchElement"));
        let big = format!("hex:{}", "00".repeat(65536));
        assert!(mutation("item/descriptor/StoredWidth", &big).contains("65535"));
        assert!(mutation("index_edit_rate", "25").contains("not <n>/<d>"));
        let picture = "kind = \"picture\"\napp = \"app2e2023\"";
        assert!(err(&TWO.replace(picture, &format!("{picture}\nwidth = 0"))).contains("width 0"));
        assert!(err(&TWO.replace(picture, &format!("{picture}\nheight = 0"))).contains("height 0"));
        let many = MAX_FRAMES + 1;
        assert!(
            err(&TWO.replace(picture, &format!("{picture}\nframes = {many}")))
                .contains(&format!("{many} frames"))
        );
    }

    /// The identifiers of one seed depend on what they name: different
    /// recipes give different Ids, and a Track File added to a recipe
    /// leaves the Ids of the others alone.
    #[test]
    fn ids_follow_the_spec_of_what_they_name() {
        let build = |r: &Recipe| Imp::from_recipe(r).unwrap();
        let a = build(&Recipe::preset("app2e2020-base", 3).unwrap());
        let b = build(&Recipe::preset("app2e2020-uhd", 3).unwrap());
        assert_ne!(a.cpl_id(), b.cpl_id());
        assert_ne!(a.track_files[0].id, b.track_files[0].id, "picture");
        // The audio and timed text of both recipes are the same.
        assert_eq!(a.track_files[1].id, b.track_files[1].id, "audio");
        assert_eq!(a.track_files[1].bytes(), b.track_files[1].bytes());
        // A mutation is part of the Track File it changes.
        let c = build(&Recipe::preset("app2e2020-kag512", 3).unwrap());
        assert_ne!(a.track_files[0].id, c.track_files[0].id);
        assert_eq!(a.track_files[1].id, c.track_files[1].id);

        let one = Recipe::from_toml(TWO).unwrap();
        let mut more = one.clone();
        more.track_files.push(TrackSpec {
            role: "audio-2".into(),
            kind: "audio".into(),
            ..one.track_files[1].clone()
        });
        more.cpls[0].track_files.push("audio-2".into());
        let (x, y) = (build(&one), build(&more));
        for (p, q) in x.track_files.iter().zip(&y.track_files) {
            assert_eq!(p.id, q.id, "{}", p.role);
        }
        assert_ne!(y.track_files[2].id, y.track_files[1].id);
        assert_ne!(x.cpl_id(), y.cpl_id());
        // Different Ids for the Packing Lists too.
        let (dx, dy) = (
            std::env::temp_dir().join(format!("imferno-builder-ids-x-{}", std::process::id())),
            std::env::temp_dir().join(format!("imferno-builder-ids-y-{}", std::process::id())),
        );
        let (wx, wy) = (x.write_to_dir(&dx).unwrap(), y.write_to_dir(&dy).unwrap());
        assert_ne!(wx.pkl_id, wy.pkl_id);
        std::fs::remove_dir_all(&dx).unwrap();
        std::fs::remove_dir_all(&dy).unwrap();
    }

    /// A committed recipe names its own path in its `case` field; a file
    /// whose `case` names another path, or none, is refused.
    #[test]
    fn recipe_file_must_name_its_own_path() {
        let dir =
            std::env::temp_dir().join(format!("imferno-builder-recipe-{}", std::process::id()));
        let r = Recipe::preset("app2e2020-base", 5).unwrap();
        let name = r.save(&dir).unwrap();
        assert_eq!(name, "presets/app2e2020-base");
        assert!(build_case(&name, &dir).is_ok());
        let path = dir.join(format!("{name}.toml"));
        let text = std::fs::read_to_string(&path).unwrap();
        let moved = dir.join("mutations/x-1/app2e2020-base.toml");
        std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
        std::fs::write(&moved, &text).unwrap();
        let e = build_case("mutations/x-1/app2e2020-base", &dir).unwrap_err();
        assert!(matches!(e, RecipeError::WrongCase { .. }), "{e}");
        assert!(e
            .to_string()
            .contains("says case = \"presets/app2e2020-base\""));
        std::fs::write(
            &path,
            text.replace("case = \"presets/app2e2020-base\"\n", ""),
        )
        .unwrap();
        let e = build_case(&name, &dir).unwrap_err();
        assert!(e.to_string().contains("has no case field"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A full name names one case; a short name every case it ends.
    #[test]
    fn cases_are_found_by_full_or_short_name() {
        let dir =
            std::env::temp_dir().join(format!("imferno-builder-names-{}", std::process::id()));
        for name in ["presets/a", "mutations/x-1/b", "mutations/y-2/b"] {
            let path = dir.join(format!("{name}.toml"));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        assert_eq!(
            case_names(&dir),
            ["mutations/x-1/b", "mutations/y-2/b", "presets/a"]
        );
        assert_eq!(matching_cases("presets/a", &dir), ["presets/a"]);
        assert_eq!(matching_cases("a", &dir), ["presets/a"]);
        assert_eq!(
            matching_cases("b", &dir),
            ["mutations/x-1/b", "mutations/y-2/b"]
        );
        assert!(matching_cases("c", &dir).is_empty());
        // Compared as text, even where the file system ignores case.
        assert!(matching_cases("Presets/A", &dir).is_empty());
        assert_eq!(find_recipe("../presets/a", &dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn annotation_carries_the_format_name_and_hash() {
        let case = Case {
            name: "mutations/st2067-2-2020/x".into(),
            hash: "12345678".into(),
        };
        assert_eq!(
            annotation(&case),
            format!(
                "imferno-builder format {FORMAT} case mutations/st2067-2-2020/x recipe 12345678"
            )
        );
        assert_eq!(case_from_annotation(&annotation(&case)).unwrap(), case);
        let old = case_from_annotation("imferno-builder format 2 case x-12345678").unwrap_err();
        assert_eq!(old, RecipeError::PackageFormat { found: 2 });
        assert_eq!(
            old.to_string(),
            format!("package built by builder format 2; this builder builds format {FORMAT}")
        );
    }
}
