//! A timed text (TTML) document validated on its own, not carried in a
//! Timed Text Track File.
//!
//! The document gets the checks the document of a Track File gets
//! ([`crate::mxf::ttml::TimedTextDocument`]) under the ST 2067-2 edition
//! that cites its IMSC version (IMSC 1.0: 2016, IMSC 1.1: 2020), with the
//! same rule codes. What a Track File gives those checks comes from
//! elsewhere:
//!
//! - **The IMSC version and profile** are given by the caller (`--imsc`,
//!   `--imsc-profile`), or read from the document's own signalling with the
//!   designators of each version ([`signalled`]). When the version is not
//!   known only well-formedness is checked; when the profile is not known
//!   the checks that depend on it do not run. Each is said in a
//!   `TimedTextDocumentNotChecked` notice.
//! - **The images** it references (smpte:backgroundImage, image@src) are
//!   read as paths relative to its folder ([`image_path`], [`ImageFiles`])
//!   in place of the Ancillary Resources; one that is not there is a
//!   `TimedTextImageMissing` warning, one imferno does not read (no
//!   relative path inside the folder) a `TimedTextImageNotRead` notice.
//!
//! The ST 2067-2 rules that compare the document with its Track File (the
//! Timed Text Descriptor, the Ancillary Resources, the Track File itself)
//! do not run, and a `PackageChecksNotRun` notice says so.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::imsc1::Imsc1Edition;
use crate::catalogue::st2067_2::St2067_2Edition;
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::ttml;
use crate::mxf::ttml_imsc::{self, Profile};
use crate::mxf::ttml_model::Summary;

/// The IMSC versions a timed text document on its own can be checked
/// against.
///
/// Extension point: IMSC 1.0.1 and IMSC 1.2 are not implemented. Adding one
/// takes a variant here, its designators ([`Self::designators`]), its
/// catalogue edition ([`Self::edition`]) and the edition of the checks
/// ([`Self::core_edition`]): the checks are keyed on the ST 2067-2 edition
/// that cites the IMSC version, and no ST 2067-2 edition cites 1.0.1 or
/// 1.2, so those checks would first take the IMSC edition on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ImscVersion {
    /// IMSC 1.0 (W3C Recommendation 2016); TTML1 Second Edition.
    V1_0,
    /// IMSC 1.1 (W3C Recommendation 2018); TTML2.
    V1_1,
}

impl ImscVersion {
    /// Every version, oldest first.
    pub const ALL: [ImscVersion; 2] = [ImscVersion::V1_0, ImscVersion::V1_1];

    /// `1.0`, `1.1`.
    pub fn label(self) -> &'static str {
        match self {
            ImscVersion::V1_0 => "1.0",
            ImscVersion::V1_1 => "1.1",
        }
    }

    /// The version of a label ([`Self::label`]).
    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.label() == label.trim())
    }

    /// The IMSC edition of the rule catalogue.
    pub fn edition(self) -> Imsc1Edition {
        match self {
            ImscVersion::V1_0 => Imsc1Edition::V1_0,
            ImscVersion::V1_1 => Imsc1Edition::V1_1,
        }
    }

    /// The ST 2067-2 edition that cites this version for the document of
    /// a Timed Text Track File (§5.4.2): the document on its own gets the
    /// checks of a Track File of that edition, so the TTML edition of its
    /// validity checks is the one this version builds on (1.0: TTML1
    /// Second Edition, 1.1: TTML2), as in a Track File.
    pub(crate) fn core_edition(self) -> St2067_2Edition {
        match self {
            ImscVersion::V1_0 => St2067_2Edition::V2016,
            ImscVersion::V1_1 => St2067_2Edition::V2020,
        }
    }

    /// The TTML edition this version builds on.
    pub fn ttml(self) -> &'static str {
        match self {
            ImscVersion::V1_0 => "TTML1 Second Edition",
            ImscVersion::V1_1 => "TTML2",
        }
    }

    /// The profile designators this version defines (IMSC 1.0 §7.1 and
    /// §8.1, IMSC 1.1 §8.1 and §9.1).
    fn designators(self) -> [(&'static str, Profile); 2] {
        match self {
            ImscVersion::V1_0 => [
                (ttml_imsc::TEXT_1_0, Profile::Text),
                (ttml_imsc::IMAGE_1_0, Profile::Image),
            ],
            ImscVersion::V1_1 => [
                (ttml_imsc::TEXT_1_1, Profile::Text),
                (ttml_imsc::IMAGE_1_1, Profile::Image),
            ],
        }
    }

    /// The version and profile a designator names.
    fn of_designator(value: &str) -> Option<(ImscVersion, Profile)> {
        Self::ALL.into_iter().find_map(|v| {
            v.designators()
                .into_iter()
                .find(|(d, _)| *d == value.trim())
                .map(|(_, p)| (v, p))
        })
    }
}

impl std::fmt::Display for ImscVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

impl std::str::FromStr for ImscVersion {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_label(s).ok_or_else(|| {
            format!(
                "unknown IMSC version '{s}', expected one of: {}",
                Self::ALL.map(|v| v.label()).join(", ")
            )
        })
    }
}

/// The IMSC profiles: the Text Profile and the Image Profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImscProfile {
    Text,
    Image,
}

impl ImscProfile {
    /// `text` or `image`.
    pub fn name(self) -> &'static str {
        profile_name(self.into())
    }

    /// The profile of a name ([`Self::name`]), any case.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "text" => Some(ImscProfile::Text),
            "image" => Some(ImscProfile::Image),
            _ => None,
        }
    }
}

impl From<ImscProfile> for Profile {
    fn from(p: ImscProfile) -> Self {
        match p {
            ImscProfile::Text => Profile::Text,
            ImscProfile::Image => Profile::Image,
        }
    }
}

impl std::str::FromStr for ImscProfile {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_name(s)
            .ok_or_else(|| format!("unknown IMSC profile '{s}', expected one of: text, image"))
    }
}

/// `text` or `image`.
fn profile_name(p: Profile) -> &'static str {
    match p {
        Profile::Text => "text",
        Profile::Image => "image",
    }
}

/// Where the IMSC version or profile a document is checked against comes
/// from.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Determined {
    /// Given by the caller (`--imsc`, `--imsc-profile`).
    Option,
    /// Signalled by the document itself.
    Document,
    /// Neither: the checks that depend on it did not run.
    Unknown,
}

/// What a timed text document validated on its own was checked against,
/// and a small picture of it (see [`crate::package::ValidationResult`]).
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TimedTextInfo {
    /// The IMSC version: `1.0` or `1.1`; `None` when not known.
    pub imsc: Option<String>,
    /// Where the version comes from.
    pub imsc_from: Determined,
    /// How it was found, or why it is not known.
    pub imsc_detail: String,
    /// The TTML edition of the validity checks, when the version is known.
    pub ttml: Option<String>,
    /// The profile: `text` or `image`; `None` when not known.
    pub profile: Option<String>,
    /// Where the profile comes from.
    pub profile_from: Determined,
    /// How it was found, or why it is not known.
    pub profile_detail: String,
    /// How many distinct images the document references.
    pub images_referenced: usize,
    /// How many of them were read; `None` when none was looked for: no
    /// image files were given (in memory, without them), or the IMSC
    /// version is not known.
    pub images_read: Option<usize>,
    /// The regions and timeline of the document ([`crate::mxf::ttml_model::summary`]);
    /// `None` when it is not well-formed XML.
    pub summary: Option<Summary>,
}

/// An image a document references, looked up by its path relative to the
/// document's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageLookup {
    /// It is there, of this many bytes.
    Found(u64),
    /// It is not there (or is no file): why. The document references a
    /// file that is not next to it: a `TimedTextImageMissing` warning.
    Missing(String),
    /// imferno does not read it (it leaves the folder through a symbolic
    /// link, the folder cannot be resolved) or cannot: why. A
    /// `TimedTextImageNotRead` notice.
    NotRead(String),
}

/// Where the images of a document on its own are read from.
pub trait ImageFiles {
    /// The image at `path`: a relative path of the document's folder,
    /// segments separated by `/`, none `.` or `..` ([`image_path`]).
    fn lookup(&mut self, path: &str) -> ImageLookup;
    /// The first `n` bytes of the image at `path` (fewer when it is
    /// shorter); `None` when it cannot be read.
    fn read(&mut self, path: &str, n: usize) -> Option<Vec<u8>>;
}

/// The images of a document read from the folder it is in. A path that
/// leaves that folder through a symbolic link is not read.
#[derive(Debug, Clone)]
pub struct DirImages {
    dir: PathBuf,
    /// The folder, its links resolved; `None` when it cannot be.
    canonical: Option<PathBuf>,
}

impl DirImages {
    /// The images next to a document in `dir`.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        let canonical = std::fs::canonicalize(&dir).ok();
        DirImages { dir, canonical }
    }

    /// The file of `path`, its links resolved; else what [`ImageFiles::lookup`]
    /// says of it.
    fn resolve(&self, path: &str) -> Result<PathBuf, ImageLookup> {
        let Some(root) = &self.canonical else {
            return Err(ImageLookup::NotRead(
                "the document's folder could not be resolved, so no image next to it was read"
                    .to_string(),
            ));
        };
        let full = path.split('/').fold(self.dir.clone(), |p, s| p.join(s));
        let real = std::fs::canonicalize(&full).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                ImageLookup::Missing("there is no such file next to the document".to_string())
            }
            _ => ImageLookup::NotRead(format!("it cannot be read: {e}")),
        })?;
        if !real.starts_with(root) {
            return Err(ImageLookup::NotRead(
                "it leaves the document's folder through a symbolic link, so it was not read"
                    .to_string(),
            ));
        }
        if !real.is_file() {
            return Err(ImageLookup::Missing("it is not a file".to_string()));
        }
        Ok(real)
    }
}

impl ImageFiles for DirImages {
    fn lookup(&mut self, path: &str) -> ImageLookup {
        match self.resolve(path) {
            Ok(real) => match std::fs::metadata(&real) {
                Ok(m) => ImageLookup::Found(m.len()),
                Err(e) => ImageLookup::NotRead(format!("it cannot be read: {e}")),
            },
            Err(why) => why,
        }
    }

    fn read(&mut self, path: &str, n: usize) -> Option<Vec<u8>> {
        use std::io::Read;
        let real = self.resolve(path).ok()?;
        let file = std::fs::File::open(real).ok()?;
        let mut out = Vec::new();
        file.take(n as u64).read_to_end(&mut out).ok()?;
        Some(out)
    }
}

/// The images of a document given in memory, by path relative to its
/// folder (as [`image_path`] gives it; a key is normalised the same way).
#[derive(Debug, Clone, Default)]
pub struct MemoryImages {
    files: HashMap<String, Vec<u8>>,
}

impl MemoryImages {
    /// The images, by path. A key that is no relative path of the folder
    /// ([`image_path`]) is left out.
    pub fn new(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        MemoryImages {
            files: files
                .into_iter()
                .filter_map(|(k, v)| image_path(&k).ok().map(|k| (k, v)))
                .collect(),
        }
    }
}

impl ImageFiles for MemoryImages {
    fn lookup(&mut self, path: &str) -> ImageLookup {
        match self.files.get(path) {
            Some(b) => ImageLookup::Found(b.len() as u64),
            None => ImageLookup::Missing("no file of that name was given".to_string()),
        }
    }

    fn read(&mut self, path: &str, n: usize) -> Option<Vec<u8>> {
        self.files.get(path).map(|b| b[..n.min(b.len())].to_vec())
    }
}

/// The path, relative to the document's folder, of the image a document
/// references by `uri`: its segments separated by `/`, percent-escapes
/// decoded, `.` and `..` steps resolved. An error says why it is none: a
/// URI with a scheme (`http:`, `urn:`, `file:`, a drive letter), an
/// absolute path, a query or fragment, a backslash, or `..` steps that leave
/// the folder.
pub fn image_path(uri: &str) -> Result<String, String> {
    let uri = uri.trim();
    if uri.is_empty() {
        return Err("it is empty".to_string());
    }
    let scheme_end = uri.find(':').filter(|&i| {
        let s = &uri[..i];
        s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    });
    if scheme_end.is_some() {
        return Err(
            "it is not a relative path (it has a scheme), and imferno reads only files next to the document"
                .to_string(),
        );
    }
    if uri.starts_with('/') {
        return Err(
            "it is an absolute path; only paths relative to the document are read".to_string(),
        );
    }
    if uri.contains(['?', '#']) {
        return Err("it has a query or fragment".to_string());
    }
    let decoded = percent_decode(uri).ok_or("it has a malformed percent-escape")?;
    if decoded.contains(['\\', '\0']) {
        return Err("it has a backslash or NUL character".to_string());
    }
    let mut out: Vec<&str> = Vec::new();
    for seg in decoded.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if out.pop().is_none() {
                    return Err(
                        "its .. steps leave the document's folder, so it was not read".to_string(),
                    );
                }
            }
            s => out.push(s),
        }
    }
    if out.is_empty() {
        return Err("it names the document's folder, not a file".to_string());
    }
    Ok(out.join("/"))
}

/// `s` with its percent-escapes decoded (RFC 3986 §2.1), as UTF-8; `None`
/// when an escape is malformed or the result is not UTF-8.
fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Most distinct images of one document that are read; past it the rest
/// are reported as not read.
pub const MAX_IMAGES: usize = 4096;

/// Most events of a document read for its profile signalling, which is in
/// its root element and head.
const MAX_SIGNAL_EVENTS: usize = 100_000;

/// A profile signal of the document: where, and the designator.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Signal {
    what: &'static str,
    value: String,
}

/// The IMSC profile signalling of a document: the ttp:profile and
/// ttp:contentProfiles of its tt element, its ttp:profile elements and its
/// ebuttm:conformsToStandard elements, as far as the document is read
/// before its body (or an error).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Signals {
    /// The root element is tt in the TTML namespace.
    tt: bool,
    content_profiles: Option<String>,
    signals: Vec<Signal>,
}

fn read_signals(text: &str) -> Signals {
    use quick_xml::events::Event;
    use quick_xml::name::ResolveResult;
    let mut out = Signals::default();
    let mut reader = quick_xml::NsReader::from_str(text);
    let mut depth = 0usize;
    let mut in_conforms: Option<String> = None;
    for _ in 0..MAX_SIGNAL_EVENTS {
        let (ns, ev) = match reader.read_resolved_event() {
            Ok(x) => x,
            Err(_) => break,
        };
        let ns = match ns {
            ResolveResult::Bound(n) => n.as_ref().to_string(),
            _ => String::new(),
        };
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
                let local = e.local_name().as_ref().to_string();
                if depth == 0 {
                    if ns != ttml_imsc::TT_NS || local != "tt" {
                        return out;
                    }
                    out.tt = true;
                    for a in e.attributes().flatten() {
                        let (ans, alocal) = reader.resolver().resolve_attribute(a.key);
                        if !matches!(ans, ResolveResult::Bound(n) if n.as_ref() == ttml_imsc::TTP_NS)
                        {
                            continue;
                        }
                        let v = a
                            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                            .map(|v| v.into_owned())
                            .unwrap_or_default();
                        match alocal.as_ref() {
                            "profile" => out.signals.push(Signal {
                                what: "ttp:profile on tt",
                                value: v.trim().to_string(),
                            }),
                            "contentProfiles" => out.content_profiles = Some(v),
                            _ => {}
                        }
                    }
                } else if ns == ttml_imsc::TT_NS && local == "body" {
                    break;
                } else if ns == ttml_imsc::TTP_NS && local == "profile" {
                    let used = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == "use")
                        .and_then(|a| {
                            a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.trim().to_string())
                        });
                    if let Some(v) = used {
                        out.signals.push(Signal {
                            what: "a ttp:profile element",
                            value: v,
                        });
                    }
                } else if ns == ttml_imsc::EBUTTM_NS && local == "conformsToStandard" && !empty {
                    in_conforms = Some(String::new());
                }
                if !empty {
                    depth += 1;
                }
            }
            Event::Text(t) => {
                if let Some(c) = in_conforms.as_mut() {
                    if c.len() < 512 {
                        c.push_str(&t);
                    }
                }
            }
            Event::End(_) => {
                if let Some(v) = in_conforms.take() {
                    out.signals.push(Signal {
                        what: CONFORMS_TO,
                        value: v.trim().to_string(),
                    });
                }
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            Event::Eof => break,
            _ => {}
        }
        if out.signals.len() > 64 {
            break;
        }
    }
    out
}

/// The designators of a ttp:contentProfiles value: a list separated by
/// white space, optionally inside all( ) (TTML2 §6.2.1).
fn content_profiles(value: &str) -> Vec<&str> {
    let value = value.trim();
    let list = value
        .strip_prefix("all(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(value);
    list.split_whitespace().collect()
}

/// A value found and how, or why none.
type Found<T> = (Option<T>, String);

/// A designator the document names: where, the designator, and the
/// version and profile it names.
type Named<'s> = (&'s str, String, ImscVersion, Profile);

/// The IMSC designators the document names ([`read_signals`]), those of
/// ttp:contentProfiles first.
fn named_designators(s: &Signals) -> Vec<Named<'_>> {
    let mut named: Vec<Named<'_>> = Vec::new();
    if let Some(cp) = &s.content_profiles {
        for v in content_profiles(cp) {
            if let Some((ver, p)) = ImscVersion::of_designator(v) {
                named.push((CONTENT_PROFILES, v.to_string(), ver, p));
            }
        }
    }
    for sig in &s.signals {
        if let Some((ver, p)) = ImscVersion::of_designator(&sig.value) {
            named.push((sig.what, sig.value.clone(), ver, p));
        }
    }
    named
}

/// Where a ttp:contentProfiles designator is named.
const CONTENT_PROFILES: &str = "ttp:contentProfiles on tt";

/// Where an ebuttm:conformsToStandard designator is named.
const CONFORMS_TO: &str = "an ebuttm:conformsToStandard element";

/// What is said of a document whose only IMSC signals are IMSC 1.0
/// designators in ttp:profile (attribute or element), checked as IMSC 1.1.
const ASSUMED_1_1: &str = "a ttp:profile names the profile a processor needs, not what the document conforms to (TTML2 §6.2.7), and the IMSC 1.1 Text and Image Profiles include those of IMSC 1.0 (IMSC 1.1 Annex I.6), so a processor of the IMSC 1.1 profile presents it and it was checked as IMSC 1.1; --imsc 1.0 checks it as IMSC 1.0";

/// What is said of a document checked as IMSC 1.0 because an
/// ebuttm:conformsToStandard claims conformance to an IMSC 1.0 profile.
const CLAIMED_1_0: &str = "an ebuttm:conformsToStandard claims conformance to the profile it names (IMSC 1.0 §6.9), so it was checked as IMSC 1.0, also when a ttp:profile names the IMSC 1.0 processor profile; --imsc 1.1 checks it as IMSC 1.1";

/// The profile `named` names under `version`: the one its designators of
/// that version name; none when they name both or neither. Under IMSC 1.1,
/// when no 1.1 designator names a profile, the IMSC 1.0 designators (from
/// any source) name it: the 1.1 Text and Image Profiles are strict
/// supersets of the 1.0 ones (IMSC 1.1 Annex I.6), so a document of the
/// 1.0 Text Profile is one of the 1.1 Text Profile.
fn profile_for(named: &[Named<'_>], version: ImscVersion) -> Found<Profile> {
    let mut of_version: Vec<&Named<'_>> = named.iter().filter(|n| n.2 == version).collect();
    let mut by_1_0 = false;
    if of_version.is_empty() && version == ImscVersion::V1_1 {
        of_version = named.iter().filter(|n| n.2 == ImscVersion::V1_0).collect();
        by_1_0 = !of_version.is_empty();
    }
    let profiles: BTreeMap<&str, &Named<'_>> =
        of_version.iter().map(|n| (profile_name(n.3), *n)).collect();
    let mut values = profiles.values();
    match (values.next(), values.next()) {
        (Some(n), None) if by_1_0 => (
            Some(n.3),
            format!(
                "{} names {}, the IMSC 1.0 {} Profile, which the IMSC 1.1 one includes (IMSC 1.1 Annex I.6)",
                n.0,
                n.1,
                profile_title(n.3)
            ),
        ),
        (Some(n), None) => (Some(n.3), format!("{} names {}", n.0, n.1)),
        (None, _) => (
            None,
            match version {
                ImscVersion::V1_1 => {
                    "the document names no profile designator of IMSC 1.1 or 1.0".to_string()
                }
                v => format!(
                    "the document names no profile designator of IMSC {}",
                    v.label()
                ),
            },
        ),
        (Some(_), Some(_)) => (
            None,
            format!(
                "the document names both the Text and the Image Profile of IMSC {}",
                if by_1_0 { "1.0" } else { version.label() }
            ),
        ),
    }
}

/// `Text` or `Image`.
fn profile_title(p: Profile) -> &'static str {
    match p {
        Profile::Text => "Text",
        Profile::Image => "Image",
    }
}

/// The IMSC version and profile the document signals ([`read_signals`]):
///
/// - ttp:contentProfiles (IMSC 1.1 §7.9.1), a TTML2 attribute, names IMSC
///   1.1, whichever IMSC designator it gives.
/// - ttp:profile on tt, a ttp:profile element and ebuttm:conformsToStandard
///   (IMSC 1.0 §6.9; 1.1 §7.9.2 for conformsToStandard) name the profile of
///   the designator they give.
///
/// A 1.1 designator anywhere (or ttp:contentProfiles) makes it IMSC 1.1,
/// whatever else is named. Otherwise only IMSC 1.0 designators are named:
///
/// - When one is in ebuttm:conformsToStandard, it is IMSC 1.0. That
///   element claims the document conforms to the profile (IMSC 1.0 §6.9),
///   and a claim of what the document is wins over a ttp:profile next to
///   it, which only names what a processor needs.
/// - When they are all in ttp:profile (attribute or element), it is IMSC
///   1.1: a ttp:profile names a processor profile, not what the document
///   conforms to (TTML2 §6.2.7), and the IMSC 1.1 profiles include the
///   IMSC 1.0 ones (IMSC 1.1 Annex I.6), so an IMSC 1.1 processor presents
///   the document; `--imsc 1.0` checks it as IMSC 1.0.
///
/// The profile is the one [`profile_for`] gives. The third value is
/// whether the version was assumed (the second case).
fn signalled(s: &Signals) -> (Found<ImscVersion>, Found<Profile>, bool) {
    if !s.tt {
        let why = "its root element is not tt in the TTML namespace".to_string();
        return ((None, why.clone()), (None, why), false);
    }
    let named = named_designators(s);
    let cp_names = named.iter().any(|n| n.0 == CONTENT_PROFILES);
    if named.is_empty() {
        let why = "the document names no IMSC 1.0 or 1.1 profile designator (in ttp:contentProfiles, ttp:profile or ebuttm:conformsToStandard)".to_string();
        return ((None, why.clone()), (None, why), false);
    }
    let only_1_0 = !cp_names && named.iter().all(|n| n.2 == ImscVersion::V1_0);
    let claims_1_0 = only_1_0 && named.iter().any(|n| n.0 == CONFORMS_TO);
    let assumed = only_1_0 && !claims_1_0;
    let version = if claims_1_0 {
        ImscVersion::V1_0
    } else {
        ImscVersion::V1_1
    };
    // How the version was found: the first signal of that version (for
    // 1.1, by ttp:contentProfiles first; for a 1.0 claim, the claim).
    let first = named
        .iter()
        .find(|n| n.2 == version && (!claims_1_0 || n.0 == CONFORMS_TO))
        .or_else(|| named.first())
        .map(|n| format!("{} names {}", n.0, n.1))
        .unwrap_or_default();
    let others: Vec<&str> = ImscVersion::ALL
        .iter()
        .filter(|v| **v != version && named.iter().any(|n| n.2 == **v))
        .map(|v| v.label())
        .collect();
    let version_how = if assumed {
        format!("{first}; {ASSUMED_1_1}")
    } else if claims_1_0 {
        format!("{first}; {CLAIMED_1_0}")
    } else if others.is_empty() {
        first
    } else {
        format!(
            "{first}; it also names IMSC {} (give --imsc to check against that)",
            others.join(", ")
        )
    };
    (
        (Some(version), version_how),
        profile_for(&named, version),
        assumed,
    )
}

/// Images that were not read: how many, and why for the first
/// [`ttml_imsc::MAX_PLACES`] reasons.
#[derive(Default)]
struct Unread {
    /// Every image.
    count: usize,
    /// The images `places` covers.
    described: usize,
    places: Vec<String>,
}

impl Unread {
    fn add(&mut self, why: String) {
        self.add_many(1, why);
    }

    /// `n` images, `why` said once.
    fn add_many(&mut self, n: usize, why: String) {
        self.count += n;
        if self.places.len() < ttml_imsc::MAX_PLACES {
            self.places.push(why);
            self.described += n;
        }
    }

    /// The finding of `rule` naming them; `None` when there are none.
    /// `many` follows the count.
    fn issue(
        &self,
        rule: &'static crate::diagnostics::rule::Rule<ImfernoEdition>,
        name: &str,
        one: &str,
        many: &str,
        suggestion: &str,
    ) -> Option<ValidationIssue> {
        let more = match self.count - self.described {
            0 => String::new(),
            n => format!(" (and {n} more)"),
        };
        let message = match self.count {
            0 => return None,
            1 => one.to_string(),
            n => format!("{n} {many}"),
        };
        Some(
            ValidationIssue::from_rule(rule, ImfernoEdition::Current, message)
                .with_detail(format!("{name}: {}{more}", self.places.join("; ")))
                .with_suggestion(suggestion),
        )
    }
}

/// What the caller gives a standalone check: the version and profile, when
/// known, and where its images are (`None`: not given, none is read).
pub struct Standalone<'i> {
    pub imsc: Option<ImscVersion>,
    pub profile: Option<ImscProfile>,
    pub images: Option<&'i mut dyn ImageFiles>,
}

/// Whether `text` is a timed text document: its root element is `tt` in
/// the TTML namespace.
pub fn is_timed_text_document(text: &str) -> bool {
    read_signals(text.strip_prefix('\u{feff}').unwrap_or(text)).tt
}

/// The rules of ST 2067-2 the document of a Track File gets that need the
/// Track File, the CPL or the package: the notice of what was not checked
/// names them.
const NOT_CHECKED: &str = "the ST 2067-2 rules that compare it with a Timed Text Track File: the Timed Text Descriptor (its profile designator, which a document of the Image Profile holding text contradicts; its language list, which xml:lang is compared with; its Resource ID, which TimedTextResourceID is compared with), the Ancillary Resources (that each image and font is carried with its Type 5 id, that no two images share a URI, that fonts are OpenType files) and the Track File itself (its partitions, the durations of the Resources that play it)";

/// Check a timed text document on its own. `text` is the document, `name`
/// its file name as the findings name it. Returns the findings (with the
/// rule codes the document of a Track File gets) and what it was checked
/// against.
pub fn check(
    text: &str,
    name: &str,
    given: Standalone<'_>,
) -> (Vec<ValidationIssue>, TimedTextInfo) {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let signals = read_signals(body);
    let ((sig_version, version_how), (sig_profile, profile_how), sig_assumed) = signalled(&signals);

    let (version, imsc_from, imsc_detail) = match (given.imsc, sig_version) {
        (Some(v), _) => (
            Some(v),
            Determined::Option,
            "given by the caller".to_string(),
        ),
        (None, Some(v)) => (Some(v), Determined::Document, version_how),
        (None, None) => (None, Determined::Unknown, version_how),
    };
    let (profile, profile_from, profile_detail) = match (given.profile, version) {
        (Some(p), _) => (
            Some(Profile::from(p)),
            Determined::Option,
            "given by the caller".to_string(),
        ),
        (None, Some(v)) if given.imsc.is_some() => {
            // The version given: read the profile with its designators.
            let (p, how) = signalled_for(&signals, v);
            match p {
                Some(p) => (Some(p), Determined::Document, how),
                None => (None, Determined::Unknown, how),
            }
        }
        (None, Some(_)) => match sig_profile {
            Some(p) => (Some(p), Determined::Document, profile_how),
            None => (None, Determined::Unknown, profile_how),
        },
        (None, None) => (
            None,
            Determined::Unknown,
            "the IMSC version is not known, so neither is its profile".to_string(),
        ),
    };

    let path = Path::new(name);
    let on_file =
        |i: ValidationIssue| i.with_location(Location::new().with_file(path.to_path_buf()));
    let mut issues = Vec::new();
    let images_referenced: usize;
    let mut images_read = given.images.is_some().then_some(0usize);

    let summary = match version {
        None => {
            // Only well-formedness: the IMSC rules, the TTML validity and
            // the images depend on the version.
            match ttml::not_well_formed(body) {
                Some((place, what, true)) => issues.push(on_file(
                    ValidationIssue::from_rule(
                        &imferno::TimedTextDocumentNotChecked,
                        ImfernoEdition::Current,
                        "Skipped the checks of the timed text document: it passes a limit of imferno's XML reader.",
                    )
                    .with_detail(format!("{name}: {place}: {what}")),
                )),
                Some((place, what, false)) => issues.push(on_file(
                    ValidationIssue::from_rule(
                        &imferno::ParseError,
                        ImfernoEdition::Current,
                        "The timed text document is not well-formed XML, so it was not validated further.",
                    )
                    .with_detail(format!("{name}: {place}: {what}"))
                    .with_suggestion("Fix the XML; give its IMSC version (--imsc 1.0 or 1.1) to have it checked under IMSC."),
                )),
                None => {}
            }
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &imferno::TimedTextDocumentNotChecked,
                    ImfernoEdition::Current,
                    "The IMSC version of the timed text document is not known, so only its well-formedness was checked.",
                )
                .with_detail(format!(
                    "{name}: {imsc_detail}. Not checked: its TTML validity, the IMSC rules and the images it references."
                ))
                .with_suggestion("Give the IMSC version (--imsc 1.0 or 1.1, and --imsc-profile text or image)."),
            ));
            // Not checked: how many there are, read with the image
            // element (IMSC 1.1) counted.
            images_referenced =
                ttml::image_uris(body, St2067_2Edition::V2020).map_or(0, |u| u.len());
            images_read = None;
            crate::mxf::ttml_model::summary_of(body, St2067_2Edition::V2020, None, None)
        }
        Some(v) => {
            let spec_ed = v.core_edition();
            let doc = ttml::TimedTextDocument::read_standalone(text.as_bytes(), spec_ed, profile);
            // The images, as the Ancillary Resources of a Track File would
            // carry them: one stream each.
            let uris: Vec<String> = ttml::image_uris(body, spec_ed)
                .map(|s| s.into_iter().collect())
                .unwrap_or_default();
            images_referenced = uris.len();
            // (id, uri, relative path, length) of each image read.
            let mut found: Vec<(String, String, String, u64)> = Vec::new();
            // The images imferno does not read, and those that are not
            // there: how many, and why (at most MAX_PLACES of each).
            let mut not_read = Unread::default();
            let mut missing = Unread::default();
            let mut sizes: HashMap<String, (u32, u32)> = HashMap::new();
            let mut files = given.images;
            if let Some(files) = &mut files {
                for (i, uri) in uris.iter().enumerate() {
                    if i >= MAX_IMAGES {
                        let more = uris.len() - MAX_IMAGES;
                        not_read.add_many(
                            more,
                            format!(
                                "{more} more image(s): imferno reads at most {MAX_IMAGES} images of a document"
                            ),
                        );
                        break;
                    }
                    let rel = match image_path(uri) {
                        Ok(rel) => rel,
                        Err(why) => {
                            not_read.add(format!("{uri}: {why}"));
                            continue;
                        }
                    };
                    match files.lookup(&rel) {
                        ImageLookup::Found(len) => {
                            let id = ttml::image_resource_id(uri);
                            if let Some(size) = files
                                .read(&rel, 24)
                                .as_deref()
                                .and_then(ttml::png_dimensions)
                            {
                                sizes.insert(id.clone(), size);
                            }
                            found.push((id, uri.clone(), rel, len));
                        }
                        ImageLookup::Missing(why) => missing.add(format!("{uri}: {why}")),
                        ImageLookup::NotRead(why) => not_read.add(format!("{uri}: {why}")),
                    }
                }
                images_read = Some(found.len());
            }
            let (doc_images, mut found_issues) = doc.finish(path, &sizes);
            if let Some(files) = &mut files {
                let streams: Vec<(u32, u64, u64)> = found
                    .iter()
                    .enumerate()
                    .map(|(i, f)| (i as u32 + 1, 0, f.3))
                    .collect();
                let resources: Vec<(String, Option<String>, Option<u32>)> = found
                    .iter()
                    .enumerate()
                    .map(|(i, f)| {
                        (
                            f.0.clone(),
                            Some("image/png".to_string()),
                            Some(i as u32 + 1),
                        )
                    })
                    .collect();
                let paths: Vec<String> = found.iter().map(|f| f.2.clone()).collect();
                let mut read =
                    |i: usize, n: usize| -> Option<Vec<u8>> { files.read(paths.get(i)?, n) };
                found_issues.extend(ttml::resource_formats(
                    resources,
                    &streams,
                    &mut read,
                    doc_images.as_ref(),
                    path,
                    spec_ed,
                ));
            }
            let names: Vec<(String, String)> =
                found.iter().map(|f| (f.0.clone(), f.1.clone())).collect();
            issues.extend(found_issues.into_iter().map(|i| reword(i, name, &names)));
            if let Some(i) = missing.issue(
                &imferno::TimedTextImageMissing,
                name,
                "An image the timed text document references is not next to it, so it was not checked.",
                "images the timed text document references are not next to it, so they were not checked.",
                "Put the images next to the document, at the relative paths it references.",
            ) {
                issues.push(on_file(i));
            }
            if let Some(i) = not_read.issue(
                &imferno::TimedTextImageNotRead,
                name,
                "An image the timed text document references was not read, so it was not checked.",
                "images the timed text document references were not read, so they were not checked.",
                "imferno reads an image only as a relative path inside the document's folder; check such images apart.",
            ) {
                issues.push(on_file(i));
            }
            if profile.is_none() {
                issues.push(on_file(
                    ValidationIssue::from_rule(
                        &imferno::TimedTextDocumentNotChecked,
                        ImfernoEdition::Current,
                        "The IMSC profile of the timed text document is not known, so the checks that depend on it did not run.",
                    )
                    .with_detail(format!(
                        "{name}: {profile_detail}. Not checked: the rules of the Text or the Image Profile alone, the profile signalling and the image sizes."
                    ))
                    .with_suggestion("Give the profile (--imsc-profile text or image)."),
                ));
            }
            if given.imsc.is_none() && sig_assumed {
                // IMSC 1.0 designators in ttp:profile alone: checked as
                // IMSC 1.1.
                issues.push(on_file(
                    ValidationIssue::from_rule(
                        &imferno::TimedTextImscVersionAssumed,
                        ImfernoEdition::Current,
                        "The timed text document names only an IMSC 1.0 processor profile, so it was checked as IMSC 1.1, whose profiles include those of IMSC 1.0.",
                    )
                    .with_detail(format!("{name}: {imsc_detail}."))
                    .with_suggestion("Give --imsc 1.0 to check it as IMSC 1.0."),
                ));
            }
            crate::mxf::ttml_model::summary_of(body, spec_ed, Some(v.edition()), profile)
        }
    };

    // What a Track File would give the checks and a document on its own
    // does not have.
    let images_note = match (images_read, images_referenced, version) {
        (None, n, Some(_)) if n > 0 => {
            format!("; nor the {n} image(s) it references: no image files were given")
        }
        _ => String::new(),
    };
    issues.push(on_file(
        ValidationIssue::from_rule(
            &imferno::PackageChecksNotRun,
            ImfernoEdition::Current,
            format!(
                "Validated the timed text document '{}' on its own: the checks that need its Track File did not run.",
                crate::diagnostics::short_name(name)
            ),
        )
        .with_detail(format!("Not checked: {NOT_CHECKED}{images_note}."))
        .with_suggestion("Validate the package that carries it in a Timed Text Track File to run every check."),
    ));

    let info = TimedTextInfo {
        imsc: version.map(|v| v.label().to_string()),
        imsc_from,
        imsc_detail,
        ttml: version.map(|v| v.ttml().to_string()),
        profile: profile.map(|p| profile_name(p).to_string()),
        profile_from,
        profile_detail,
        images_referenced,
        images_read,
        summary,
    };
    (issues, info)
}

/// The profile the document signals for the version `v` given by the
/// caller ([`profile_for`]). Under IMSC 1.0, ttp:contentProfiles (a TTML2
/// attribute) is not read.
fn signalled_for(s: &Signals, v: ImscVersion) -> Found<Profile> {
    let named: Vec<Named<'_>> = named_designators(s)
        .into_iter()
        .filter(|n| v == ImscVersion::V1_1 || (n.0 != CONTENT_PROFILES && n.2 == v))
        .collect();
    profile_for(&named, v)
}

/// A finding of the Track File checks reworded for a document on its own:
/// no track file or descriptor, and the images named by their URI rather
/// than their Ancillary Resource id.
fn reword(mut i: ValidationIssue, name: &str, images: &[(String, String)]) -> ValidationIssue {
    let fix = |s: &str| -> String {
        let mut s = s
            .replace(
                " of this timed text track file",
                " the timed text document references",
            )
            .replace(
                "The timed text document of this track file",
                "The timed text document",
            )
            .replace(
                "timed text document of this track file",
                "timed text document",
            )
            .replace("its descriptor names the", "it is checked against the")
            .replace("the descriptor names ", "checked against ")
            .replace("image/png Ancillary Resource ", "image ");
        for (id, uri) in images {
            s = s.replace(&format!("urn:uuid:{id}"), uri);
        }
        s
    };
    i.message = fix(&i.message);
    if let Some(d) = i.detail.take() {
        let d = d.strip_prefix("MXF ").map(str::to_string).unwrap_or(d);
        i.detail = Some(fix(&d));
    }
    i.location.offset = None;
    i.with_location(Location::new().with_file(PathBuf::from(name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_paths() {
        assert_eq!(image_path("a.png"), Ok("a.png".to_string()));
        assert_eq!(image_path("./x/../a%20b.png"), Ok("a b.png".to_string()));
        assert_eq!(image_path("sub//a.png"), Ok("sub/a.png".to_string()));
        for bad in [
            "",
            "/etc/passwd",
            "../a.png",
            "x/../../a.png",
            "http://example.com/a.png",
            "file:///a.png",
            "C:/a.png",
            "a.png?x",
            "a\\b.png",
            "%2e%2e/a.png",
            "%zz",
            ".",
        ] {
            assert!(image_path(bad).is_err(), "{bad}");
        }
    }

    fn tt(attrs: &str, head: &str) -> String {
        format!(
            "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttp=\"http://www.w3.org/ns/ttml#parameter\" \
             xmlns:ebuttm=\"urn:ebu:tt:metadata\" {attrs}><head>{head}</head><body/></tt>"
        )
    }

    fn detect(doc: &str) -> (Option<ImscVersion>, Option<Profile>) {
        let ((v, _), (p, _), _) = signalled(&read_signals(doc));
        (v, p)
    }

    #[test]
    fn signalling_tells_version_and_profile() {
        use ImscVersion::*;
        assert_eq!(
            detect(&tt(
                "ttp:contentProfiles=\"http://www.w3.org/ns/ttml/profile/imsc1.1/text\"",
                ""
            )),
            (Some(V1_1), Some(Profile::Text))
        );
        assert_eq!(
            detect(&tt(
                "ttp:contentProfiles=\"all(http://www.w3.org/ns/ttml/profile/imsc1.1/image)\"",
                ""
            )),
            (Some(V1_1), Some(Profile::Image))
        );
        // 1.0 designator in contentProfiles: 1.1, that profile.
        assert_eq!(
            detect(&tt(
                "ttp:contentProfiles=\"http://www.w3.org/ns/ttml/profile/imsc1/text\"",
                ""
            )),
            (Some(V1_1), Some(Profile::Text))
        );
        assert_eq!(
            detect(&tt(
                "ttp:profile=\"http://www.w3.org/ns/ttml/profile/imsc1/image\"",
                ""
            )),
            (Some(V1_1), Some(Profile::Image))
        );
        assert_eq!(
            detect(&tt(
                "",
                "<ttp:profile use=\"http://www.w3.org/ns/ttml/profile/imsc1/text\"/>"
            )),
            (Some(V1_1), Some(Profile::Text))
        );
        assert_eq!(
            detect(&tt(
                "",
                "<metadata><ebuttm:conformsToStandard> http://www.w3.org/ns/ttml/profile/imsc1/text </ebuttm:conformsToStandard></metadata>"
            )),
            (Some(V1_0), Some(Profile::Text))
        );
        // A 1.0 claim of conformance next to a 1.0 ttp:profile: the claim
        // wins, 1.0.
        assert_eq!(
            detect(&tt(
                "ttp:profile=\"http://www.w3.org/ns/ttml/profile/imsc1/text\"",
                "<metadata><ebuttm:conformsToStandard>http://www.w3.org/ns/ttml/profile/imsc1/text</ebuttm:conformsToStandard></metadata>"
            )),
            (Some(V1_0), Some(Profile::Text))
        );
        // A 1.1 designator next to a 1.0 claim: 1.1.
        assert_eq!(
            detect(&tt(
                "",
                "<metadata><ebuttm:conformsToStandard>http://www.w3.org/ns/ttml/profile/imsc1/text</ebuttm:conformsToStandard><ebuttm:conformsToStandard>http://www.w3.org/ns/ttml/profile/imsc1.1/text</ebuttm:conformsToStandard></metadata>"
            )),
            (Some(V1_1), Some(Profile::Text))
        );
        // Both profiles of 1.0: version (1.1) known, profile not.
        assert_eq!(
            detect(&tt(
                "ttp:profile=\"http://www.w3.org/ns/ttml/profile/imsc1/image\"",
                "<ttp:profile use=\"http://www.w3.org/ns/ttml/profile/imsc1/text\"/>"
            )),
            (Some(V1_1), None)
        );
        assert_eq!(detect(&tt("", "")), (None, None));
        assert_eq!(detect("<x/>"), (None, None));
        assert!(!is_timed_text_document("<tt/>"));
        assert!(is_timed_text_document(&tt("", "")));
    }

    #[test]
    fn unknown_version_checks_well_formedness_only() {
        let (issues, info) = check(
            &tt("", ""),
            "a.ttml",
            Standalone {
                imsc: None,
                profile: None,
                images: None,
            },
        );
        assert_eq!(info.imsc, None);
        assert_eq!(info.imsc_from, Determined::Unknown);
        let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
        assert!(
            codes
                .iter()
                .any(|c| c.ends_with("TimedTextDocumentNotChecked")),
            "{codes:?}"
        );
        assert!(
            codes.iter().any(|c| c.ends_with("PackageChecksNotRun")),
            "{codes:?}"
        );
        assert_eq!(codes.len(), 2, "{codes:?}");

        let (issues, _) = check(
            "<tt xmlns=\"http://www.w3.org/ns/ttml\"><body>",
            "a.ttml",
            Standalone {
                imsc: None,
                profile: None,
                images: None,
            },
        );
        assert!(issues.iter().any(|i| i.code.ends_with("ParseError")));
    }

    #[test]
    fn images_read_from_memory() {
        let doc = tt(
            "xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" \
             ttp:contentProfiles=\"http://www.w3.org/ns/ttml/profile/imsc1.1/image\"",
            "",
        )
        .replace(
            "<body/>",
            "<body><div smpte:backgroundImage=\"a.png\"/><div smpte:backgroundImage=\"../b.png\"/><div smpte:backgroundImage=\"c.png\"/></body>",
        );
        let mut files = MemoryImages::new([("a.png".to_string(), b"not a png".to_vec())]);
        let (issues, info) = check(
            &doc,
            "a.ttml",
            Standalone {
                imsc: None,
                profile: None,
                images: Some(&mut files),
            },
        );
        assert_eq!(info.images_referenced, 3);
        assert_eq!(info.images_read, Some(1));
        let not_read = issues
            .iter()
            .find(|i| i.code.ends_with("TimedTextImageNotRead"))
            .expect("not read");
        assert_eq!(not_read.severity, crate::diagnostics::Severity::Info);
        let d = not_read.detail.as_deref().unwrap();
        assert_eq!(
            d,
            "a.ttml: ../b.png: its .. steps leave the document's folder, so it was not read"
        );
        let missing = issues
            .iter()
            .find(|i| i.code.ends_with("TimedTextImageMissing"))
            .expect("missing");
        assert_eq!(missing.severity, crate::diagnostics::Severity::Warning);
        let d = missing.detail.as_deref().unwrap();
        assert_eq!(d, "a.ttml: c.png: no file of that name was given");
        let png = issues
            .iter()
            .find(|i| i.code.ends_with("ImageNotPng"))
            .expect("not png");
        let d = png.detail.as_deref().unwrap();
        assert!(d.starts_with("a.ttml: image a.png "), "{d}");
    }

    fn profile_given(doc: &str, v: ImscVersion) -> (Option<Profile>, String) {
        signalled_for(&read_signals(doc), v)
    }

    /// Under IMSC 1.1 (given) the 1.0 designators name the profile when no
    /// 1.1 one does, from any source (IMSC 1.1 Annex I.6).
    #[test]
    fn imsc_1_1_reads_the_profile_from_1_0_designators() {
        use ImscVersion::*;
        let text = "http://www.w3.org/ns/ttml/profile/imsc1/text";
        let image = "http://www.w3.org/ns/ttml/profile/imsc1/image";
        for doc in [
            tt(&format!("ttp:profile=\"{text}\""), ""),
            tt("", &format!("<ttp:profile use=\"{text}\"/>")),
            tt(
                "",
                &format!("<metadata><ebuttm:conformsToStandard>{text}</ebuttm:conformsToStandard></metadata>"),
            ),
            tt(&format!("ttp:contentProfiles=\"{text}\""), ""),
        ] {
            let (p, how) = profile_given(&doc, V1_1);
            assert_eq!(p, Some(Profile::Text), "{doc}");
            assert!(how.contains("the IMSC 1.0 Text Profile, which the IMSC 1.1 one includes"), "{how}");
            // Under 1.0 the same designators (not ttp:contentProfiles).
            let (p, _) = profile_given(&doc, V1_0);
            assert_eq!(p, (!doc.contains("contentProfiles")).then_some(Profile::Text), "{doc}");
        }
        // A 1.1 designator wins over a 1.0 one of the other profile.
        let doc = tt(
            &format!("ttp:profile=\"{text}\" ttp:contentProfiles=\"http://www.w3.org/ns/ttml/profile/imsc1.1/image\""),
            "",
        );
        assert_eq!(profile_given(&doc, V1_1).0, Some(Profile::Image));
        assert_eq!(detect(&doc), (Some(V1_1), Some(Profile::Image)));
        // Both 1.0 profiles: none.
        let doc = tt(
            &format!("ttp:profile=\"{text}\""),
            &format!("<ttp:profile use=\"{image}\"/>"),
        );
        let (p, how) = profile_given(&doc, V1_1);
        assert_eq!(p, None);
        assert!(
            how.contains("both the Text and the Image Profile of IMSC 1.0"),
            "{how}"
        );
        assert_eq!(
            profile_given(&tt("", ""), V1_1).1,
            "the document names no profile designator of IMSC 1.1 or 1.0"
        );
    }

    /// IMSC 1.0 designators alone: checked as IMSC 1.1, with a notice that
    /// says so; given --imsc 1.0, as IMSC 1.0 and no notice.
    #[test]
    fn imsc_1_0_designators_alone_are_checked_as_imsc_1_1() {
        // A TTML validity finding: a tts:fontSize value of no syntax.
        let doc = tt(
            "ttp:profile=\"http://www.w3.org/ns/ttml/profile/imsc1/text\"",
            "",
        )
        .replace("<body/>", "<body><div><p begin=\"0s\" end=\"1s\" tts:fontSize=\"bad\" xmlns:tts=\"http://www.w3.org/ns/ttml#styling\">x</p></div></body>");
        let (issues, info) = check(
            &doc,
            "a.ttml",
            Standalone {
                imsc: None,
                profile: None,
                images: None,
            },
        );
        assert_eq!(info.imsc.as_deref(), Some("1.1"));
        assert_eq!(info.imsc_from, Determined::Document);
        assert_eq!(info.profile.as_deref(), Some("text"));
        assert!(
            info.imsc_detail.contains("(TTML2 §6.2.7)")
                && info.imsc_detail.contains("(IMSC 1.1 Annex I.6)")
                && info
                    .imsc_detail
                    .contains("--imsc 1.0 checks it as IMSC 1.0"),
            "{}",
            info.imsc_detail
        );
        let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
        let note = issues
            .iter()
            .find(|i| i.code.ends_with("/TimedTextImscVersionAssumed"))
            .unwrap_or_else(|| panic!("{codes:?}"));
        assert_eq!(note.severity, crate::diagnostics::Severity::Info);
        assert!(
            note.detail
                .as_deref()
                .unwrap_or_default()
                .starts_with("a.ttml: ttp:profile on tt names"),
            "{:?}",
            note.detail
        );
        assert!(
            codes.contains(&"IMSC1:1.1:4/TtmlAttributeValueInvalid"),
            "{codes:?}"
        );
        assert!(
            !codes.iter().any(|c| c.starts_with("IMSC1:1.0:")),
            "{codes:?}"
        );
        // Given, it is checked as 1.0, and the notice is not given.
        let (issues, info) = check(
            &doc,
            "a.ttml",
            Standalone {
                imsc: Some(ImscVersion::V1_0),
                profile: None,
                images: None,
            },
        );
        assert_eq!(info.imsc.as_deref(), Some("1.0"));
        assert_eq!(info.profile.as_deref(), Some("text"));
        assert!(issues
            .iter()
            .any(|i| i.code == "IMSC1:1.0:4/TtmlAttributeValueInvalid"));
        assert!(!issues
            .iter()
            .any(|i| i.code.ends_with("/TimedTextImscVersionAssumed")));
        // A 1.1 designator: no notice.
        let doc11 = doc.replace("imsc1/text", "imsc1.1/text");
        let (issues, info) = check(
            &doc11,
            "a.ttml",
            Standalone {
                imsc: None,
                profile: None,
                images: None,
            },
        );
        assert_eq!(info.imsc.as_deref(), Some("1.1"));
        assert!(!issues
            .iter()
            .any(|i| i.code.ends_with("/TimedTextImscVersionAssumed")));
    }

    /// Checked on its own with no --imsc: the version an IMSC 1.0
    /// designator gives by where it is, and whether the notice is given.
    #[test]
    fn imsc_1_0_designators_by_where_they_are() {
        const TEXT: &str = "http://www.w3.org/ns/ttml/profile/imsc1/text";
        let claim = format!(
            "<metadata><ebuttm:conformsToStandard>{TEXT}</ebuttm:conformsToStandard></metadata>"
        );
        let element = format!("<ttp:profile use=\"{TEXT}\"/>");
        let attr = format!("ttp:profile=\"{TEXT}\"");
        let run = |doc: &str| {
            let (issues, info) = check(
                doc,
                "a.ttml",
                Standalone {
                    imsc: None,
                    profile: None,
                    images: None,
                },
            );
            let notice = issues
                .iter()
                .any(|i| i.code.ends_with("/TimedTextImscVersionAssumed"));
            (info.imsc, notice, info.imsc_detail)
        };
        // A ttp:profile element alone, like the attribute: 1.1 and the
        // notice.
        let (v, notice, _) = run(&tt("", &element));
        assert_eq!((v.as_deref(), notice), (Some("1.1"), true));
        // A conformance claim alone: 1.0, no notice.
        let (v, notice, how) = run(&tt("", &claim));
        assert_eq!((v.as_deref(), notice), (Some("1.0"), false));
        assert!(
            how.starts_with("an ebuttm:conformsToStandard element names")
                && how.contains("(IMSC 1.0 §6.9)")
                && !how.contains("§6.2.7"),
            "{how}"
        );
        // A claim next to the attribute or the element: the claim wins.
        for doc in [tt(&attr, &claim), tt("", &format!("{element}{claim}"))] {
            let (v, notice, how) = run(&doc);
            assert_eq!((v.as_deref(), notice), (Some("1.0"), false), "{doc}");
            assert!(
                how.starts_with("an ebuttm:conformsToStandard element names"),
                "{how}"
            );
        }
    }

    /// Past MAX_IMAGES the images are counted, not one per reason.
    #[test]
    fn images_past_the_limit_are_counted() {
        let n = MAX_IMAGES + 5;
        let divs: String = (0..n)
            .map(|i| format!("<div smpte:backgroundImage=\"i{i}.png\"/>"))
            .collect();
        let doc = tt(
            "xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\" \
             ttp:contentProfiles=\"http://www.w3.org/ns/ttml/profile/imsc1.1/image\"",
            "",
        )
        .replace("<body/>", &format!("<body>{divs}</body>"));
        let mut files = MemoryImages::default();
        let (issues, info) = check(
            &doc,
            "a.ttml",
            Standalone {
                imsc: None,
                profile: None,
                images: Some(&mut files),
            },
        );
        assert_eq!(info.images_referenced, n);
        let msg = |code: &str| {
            issues
                .iter()
                .find(|i| i.code.ends_with(code))
                .map(|i| (i.message.clone(), i.detail.clone().unwrap_or_default()))
                .unwrap_or_else(|| panic!("no {code}"))
        };
        let (m, d) = msg("TimedTextImageMissing");
        assert!(m.starts_with(&format!("{MAX_IMAGES} images")), "{m}");
        assert!(
            d.ends_with(&format!(
                " (and {} more)",
                MAX_IMAGES - ttml_imsc::MAX_PLACES
            )),
            "{d}"
        );
        let (m, d) = msg("TimedTextImageNotRead");
        assert!(m.starts_with("5 images"), "{m}");
        assert!(d.contains("5 more image(s): imferno reads at most"), "{d}");
        assert!(!d.contains("(and"), "{d}");
    }
}
