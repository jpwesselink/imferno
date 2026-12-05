//! Writes small, structurally complete IMF Track Files (MXF) and whole IMF
//! packages (CPL, PKL, Asset Map, Volume Index) for imferno's tests.
//!
//! Every UL and static local tag comes from the SMPTE registers imferno
//! embeds ([`register`]). Every identifier, date and payload byte is
//! derived from a seed and a role path (SHA-256), never from the clock or
//! system randomness, so the same calls give the same bytes, and adding a
//! Track File does not change the identifiers of the others.
//!
//! A [`Recipe`] (`case.toml`) describes a whole package. A committed
//! recipe is named by its path under `corpus/recipes/`, e.g.
//! `presets/app2e2020-uhd-b12-pcm51`, which its `case` field states, and
//! [`build_case`] rebuilds it byte for byte from the recipe file. The
//! README and the CPL Annotation record the case name, the recipe hash and
//! the builder format ([`FORMAT`]).
//!
//! Three layers, each usable on its own:
//! - [`klv`]: KLV triplets, BER lengths, local sets, Primer Pack.
//! - [`mxf`]: the model of a Track File ([`mxf::TrackFileModel`]) and its
//!   serialization with partition offsets, index tables and the Random
//!   Index Pack recomputed on each write.
//! - [`track_file`] and [`imp`]: edition-aware presets and the package
//!   writer; [`recipe`]: recipes and case names.
//!
//! Signed documents ([`sign`]) and encrypted Track Files ([`crypt`]) use
//! keys derived from the seed: TEST values that anyone can derive, never
//! to be used for anything real.
//!
//! For tests that break things: [`edit`] reads a written MXF file back as
//! KLV triplets and changes it, keeping it consistent or making it lie;
//! [`xml_edit`] edits the package's XML documents; [`rule_cases`] maps
//! catalogue rules to the recipe change that breaks each; [`hostile`]
//! writes packages made to hurt a validator.
//!
//! ```no_run
//! use imferno_builder::{Imp, TrackFile, App, App2E};
//!
//! let app = App::App2E(App2E::V2020);
//! let picture = TrackFile::picture_j2k(app).seed(42).role("trackfile/0").build();
//! let audio = TrackFile::audio_pcm(48_000, 2).seed(42).role("trackfile/1").frames(3).build();
//! Imp::new(app).seed(42).add_track_file(picture).add_track_file(audio)
//!     .write_to_dir("/tmp/imp").unwrap();
//!
//! // A preset recipe; the package goes to /tmp/<case name>.
//! let recipe = imferno_builder::Recipe::preset("app2e2020-uhd-pcm51", 42).unwrap();
//! Imp::from_recipe(&recipe).unwrap().write_to_parent("/tmp").unwrap();
//! ```

pub mod crypt;
pub mod describe;
pub mod edit;
pub mod edition;
pub mod hostile;
pub mod imp;
pub mod j2k;
pub mod klv;
pub mod mxf;
pub mod opl_scm;
pub mod readme;
pub mod recipe;
pub mod register;
pub mod rule_cases;
pub mod showcase;
pub mod sign;
pub mod supplemental_cases;
pub mod track_file;
pub mod volume_cases;
pub mod xml_edit;

pub use edition::{App, App2, App2E, Core};
pub use imp::{CplSpec, Imp, PackageFiles, Supplemental, Volumes, WrittenImp};
pub use recipe::{
    build_case, build_case_in_memory, case_names, find_recipe, matching_cases, Case, Recipe,
    RecipeError, FORMAT,
};
pub use track_file::{EssenceKind, TrackFile};

use sha2::{Digest, Sha256};

/// A date and time (UTC), as MXF Timestamps and XML dateTimes carry it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timestamp {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Timestamp {
    /// A date between 2020 and 2027, to the second, derived from `seed`:
    /// the same seed gives the same date.
    pub fn from_seed(seed: u64) -> Timestamp {
        let b = derived_uuid(seed, "timestamp");
        let n = u64::from_be_bytes(b.as_bytes()[..8].try_into().expect("8 bytes"));
        let day = (n % (8 * 336)) as u32;
        let secs = ((n >> 16) % 86_400) as u32;
        Timestamp {
            year: 2020 + (day / 336) as u16,
            month: (day % 336 / 28 + 1) as u8,
            day: (day % 28 + 1) as u8,
            hour: (secs / 3600) as u8,
            minute: (secs / 60 % 60) as u8,
            second: (secs % 60) as u8,
        }
    }

    /// `xs:dateTime` with a UTC offset.
    pub fn xml(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}+00:00",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

/// A version 4 (random) UUID derived from `seed` and the role path
/// `label` (SHA-256 of both, version and variant bits set): the same pair
/// always gives the same UUID, and another label never shifts it.
pub fn derived_uuid(seed: u64, label: &str) -> uuid::Uuid {
    let mut h = Sha256::new();
    h.update(seed.to_be_bytes());
    h.update(label.as_bytes());
    let d = h.finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&d[..16]);
    uuid::Builder::from_random_bytes(b).into_uuid()
}

/// A rational edit rate or sample rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    pub num: i32,
    pub den: i32,
}

impl Rate {
    pub const fn new(num: i32, den: i32) -> Self {
        Rate { num, den }
    }

    /// `num den`, as the CPL EditRate carries it.
    pub fn cpl(&self) -> String {
        format!("{} {}", self.num, self.den)
    }
}
