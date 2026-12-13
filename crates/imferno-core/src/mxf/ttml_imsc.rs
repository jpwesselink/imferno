//! IMSC attribute and vocabulary checks on a timed text document (IMSC 1.0
//! under ST 2067-2:2016, IMSC 1.1 under :2020): the values of the IMSC
//! extension attributes, the units and limits of lengths, the extent of
//! regions, the vocabulary each profile leaves out, the image element and
//! text alternatives, the document's own profile signalling, progressive
//! decodability, and which content is timed. See the rules of
//! [`crate::catalogue::imsc1`] for what each reads.
//!
//! [`Scan`] is fed the elements of the document as the XML reader meets
//! them (start, text, end); it keeps at most [`MAX_PLACES`] places per rule
//! and a count, so its memory does not grow with the findings, only with
//! the nesting depth the reader already tracks (and, for a document that
//! says it is progressively decodable, with its xml:id values, at most
//! [`MAX_IDS`]).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::catalogue::imsc1::{self, Imsc1Edition};
use crate::catalogue::st2067_2::St2067_2Edition;
use crate::diagnostics::rule::Rule;
use crate::mxf::audio_mca::extract_field;
pub use crate::mxf::ttml_style::ImageSize;
use crate::mxf::ttml_style::Layout;

pub(crate) const TT_NS: &str = "http://www.w3.org/ns/ttml";
pub(crate) const TTS_NS: &str = "http://www.w3.org/ns/ttml#styling";
pub(crate) const TTP_NS: &str = "http://www.w3.org/ns/ttml#parameter";
/// IMSC 1.0 §6.3, IMSC 1.1 §7.3.
const ITTS_NS: &str = "http://www.w3.org/ns/ttml/profile/imsc1#styling";
const ITTP_NS: &str = "http://www.w3.org/ns/ttml/profile/imsc1#parameter";
const EBUTTS_NS: &str = "urn:ebu:tt:style";
/// The SMPTE-TT Extension namespace as IMSC 1.0 §6.3 and IMSC 1.1 §7.3
/// name it, and ST 2052-1:2010 Table 3 defines it.
pub(crate) const SMPTE_NS: &str = "http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt";
const TTM_NS: &str = "http://www.w3.org/ns/ttml#metadata";
/// IMSC 1.0 §6.3, IMSC 1.1 §7.3.
const ITTM_NS: &str = "http://www.w3.org/ns/ttml/profile/imsc1#metadata";
/// The namespace of ebuttm:conformsToStandard (EBU-TT Part M).
pub(crate) const EBUTTM_NS: &str = "urn:ebu:tt:metadata";
pub(crate) const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

/// The profile designators (IMSC 1.0 §7.1 and §8.1, IMSC 1.1 §8.1 and §9.1).
pub(crate) const TEXT_1_0: &str = "http://www.w3.org/ns/ttml/profile/imsc1/text";
pub(crate) const IMAGE_1_0: &str = "http://www.w3.org/ns/ttml/profile/imsc1/image";
pub(crate) const TEXT_1_1: &str = "http://www.w3.org/ns/ttml/profile/imsc1.1/text";
pub(crate) const IMAGE_1_1: &str = "http://www.w3.org/ns/ttml/profile/imsc1.1/image";
/// The URI IMSC 1.0 §6.9 gives for a document that also conforms to
/// EBU-TT-D, and the designator of SDP-US, whose ttp:profile element uses it.
const EBU_TT_D: &str = "urn:ebu:tt:distribution:2014-01";
const SDP_US: &str = "http://www.w3.org/ns/ttml/profile/sdp-us";

/// Most xml:id values, and most references not yet resolved, that the
/// progressive decodability check keeps; past either it records no more.
pub const MAX_IDS: usize = 65_536;
/// Most ebuttm:conformsToStandard values kept, and characters of each.
const MAX_CONFORMS: usize = 32;
const MAX_CONFORMS_CHARS: usize = 512;

/// Most places a finding names.
pub const MAX_PLACES: usize = 5;
/// Most characters of an attribute value a place shows.
const MAX_VALUE_CHARS: usize = 60;

/// The IMSC profile a Timed Text Descriptor names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Text,
    Image,
}

/// The profile of the document, from the NamespaceURI of the Timed Text
/// Descriptor (ST 2067-2 §5.4.2): IMSC 1.0 designators under 2016, and
/// under 2020 also those of IMSC 1.1 (whose profiles are strict supersets
/// of the IMSC 1.0 ones, IMSC 1.1 Annex I.6). `None` for any other value.
pub fn profile(regxml: &str, spec_ed: St2067_2Edition) -> Option<Profile> {
    let uri = extract_field(regxml, "NamespaceURI")?;
    let uri = uri.trim();
    let v1_1 = spec_ed == St2067_2Edition::V2020;
    match uri {
        "http://www.w3.org/ns/ttml/profile/imsc1/text" => Some(Profile::Text),
        "http://www.w3.org/ns/ttml/profile/imsc1/image" => Some(Profile::Image),
        "http://www.w3.org/ns/ttml/profile/imsc1.1/text" if v1_1 => Some(Profile::Text),
        "http://www.w3.org/ns/ttml/profile/imsc1.1/image" if v1_1 => Some(Profile::Image),
        _ => None,
    }
}

/// What each finding is about; one per rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    AspectRatio,
    ProgressivelyDecodable,
    ForcedDisplay,
    ActiveArea,
    FillLineGap,
    CellUnits,
    NegativeLength,
    ImageNegativeLength,
    OriginUnits,
    PositionUnits,
    WrongAxis,
    TextShadow,
    FontFamily,
    RegionExtent,
    RegionExtentFromStyle,
    ImageRegionExtent,
    TextImage,
    Anamorphic,
    Blurred,
    NestedDiv,
    BackgroundImageHv,
    SmpteImage,
    NotTimed,
    ImageFeature,
    AltTextInvalid,
    BackgroundImageAltText,
    ImageAltText,
    ImageParent,
    ImageMultiple,
    ImageNoSrc,
    ImageNoType,
    BackgroundImageWithImage,
}

impl Kind {
    fn rule(self) -> &'static Rule<Imsc1Edition> {
        match self {
            Kind::AspectRatio => &imsc1::AspectRatioInvalid,
            Kind::ProgressivelyDecodable => &imsc1::ProgressivelyDecodableInvalid,
            Kind::ForcedDisplay => &imsc1::ForcedDisplayInvalid,
            Kind::ActiveArea => &imsc1::ActiveAreaInvalid,
            Kind::FillLineGap => &imsc1::FillLineGapInvalid,
            Kind::CellUnits => &imsc1::CellUnitsOutsideLinePadding,
            Kind::NegativeLength => &imsc1::NegativeLength,
            Kind::ImageNegativeLength => &imsc1::ImageProfileNegativeLength,
            Kind::OriginUnits => &imsc1::OriginUnits,
            Kind::PositionUnits => &imsc1::PositionUnits,
            Kind::WrongAxis => &imsc1::RootContainerUnitsWrongAxis,
            Kind::TextShadow => &imsc1::TextShadowTooMany,
            Kind::FontFamily => &imsc1::FontFamilyWhiteSpace,
            Kind::RegionExtent => &imsc1::RegionExtent,
            Kind::RegionExtentFromStyle => &imsc1::RegionExtentFromStyle,
            Kind::ImageRegionExtent => &imsc1::ImageProfileRegionExtent,
            Kind::TextImage => &imsc1::TextProfileImage,
            Kind::Anamorphic => &imsc1::AnamorphicFontSize,
            Kind::Blurred => &imsc1::BlurredTextOutline,
            Kind::NestedDiv => &imsc1::ImageProfileNestedDiv,
            Kind::BackgroundImageHv => &imsc1::BackgroundImageHorizontalVertical,
            Kind::SmpteImage => &imsc1::SmpteImageElement,
            Kind::NotTimed => &imsc1::ContentNotTimed,
            Kind::ImageFeature => &imsc1::ImageProfileProhibitedFeature,
            Kind::AltTextInvalid => &imsc1::AltTextInvalid,
            Kind::BackgroundImageAltText => &imsc1::BackgroundImageAltTextMissing,
            Kind::ImageAltText => &imsc1::ImageAltTextMissing,
            Kind::ImageParent => &imsc1::ImageElementParent,
            Kind::ImageMultiple => &imsc1::ImageElementMultiple,
            Kind::ImageNoSrc => &imsc1::ImageElementMissingSrc,
            Kind::ImageNoType => &imsc1::ImageElementMissingType,
            Kind::BackgroundImageWithImage => &imsc1::BackgroundImageWithImage,
        }
    }

    /// The message of the finding, in plain words.
    fn message(self, ed: Imsc1Edition) -> String {
        let v = ed_label(ed);
        match self {
            Kind::AspectRatio => format!("The timed text document gives ittp:aspectRatio a value that is not two non-zero whole numbers, as IMSC {v} requires."),
            Kind::ProgressivelyDecodable => format!("The timed text document gives ittp:progressivelyDecodable a value other than true or false, which IMSC {v} does not allow."),
            Kind::ForcedDisplay => format!("The timed text document gives itts:forcedDisplay a value other than true or false, which IMSC {v} does not allow."),
            Kind::ActiveArea => format!("The timed text document gives ittp:activeArea a value that is not four percentages from 0% to 100%, as IMSC {v} requires."),
            Kind::FillLineGap => format!("The timed text document gives itts:fillLineGap a value other than true or false, which IMSC {v} does not allow."),
            Kind::CellUnits => format!("The timed text document uses c (cell) units outside ebutts:linePadding, which IMSC {v} does not allow."),
            Kind::NegativeLength => match ed {
                Imsc1Edition::V1_0 => "The timed text document uses negative lengths, which IMSC 1.0 does not allow.".to_string(),
                Imsc1Edition::V1_1 => "The timed text document uses negative lengths outside tts:disparity and tts:textShadow, which the IMSC 1.1 Text Profile does not allow.".to_string(),
            },
            Kind::ImageNegativeLength => format!("The timed text document uses negative lengths outside tts:disparity, which the IMSC {v} Image Profile does not allow."),
            Kind::OriginUnits => format!("The timed text document gives tts:origin in units other than px or %, which the IMSC {v} Text Profile does not allow."),
            Kind::PositionUnits => format!("The timed text document gives tts:position in units other than px, % or rw/rh, which the IMSC {v} Text Profile does not allow."),
            Kind::WrongAxis => format!("The timed text document uses rh for a width or horizontal offset, or rw for a height or vertical offset, which IMSC {v} does not allow."),
            Kind::TextShadow => format!("The timed text document gives tts:textShadow more than 4 shadows, which the IMSC {v} Text Profile does not allow."),
            Kind::FontFamily => format!("The timed text document has white space between the names of tts:fontFamily, which the IMSC {v} Text Profile recommends against."),
            Kind::RegionExtent => match ed {
                Imsc1Edition::V1_0 => "A region of the timed text document has no tts:extent in px or %, which the IMSC 1.0 Text Profile requires.".to_string(),
                Imsc1Edition::V1_1 => "A region of the timed text document has no tts:extent in px, % or rw/rh, which the IMSC 1.1 Text Profile requires.".to_string(),
            },
            Kind::RegionExtentFromStyle => format!("A region of the timed text document takes its tts:extent from a style or initial element, not its own attribute (IMSC {v} Text Profile)."),
            Kind::ImageRegionExtent => format!("A region of the timed text document has no tts:extent in px, which the IMSC {v} Image Profile requires."),
            Kind::TextImage => format!("The timed text document uses images, but its descriptor names the IMSC {v} Text Profile, which does not allow them."),
            Kind::Anamorphic => match ed {
                Imsc1Edition::V1_0 => "The timed text document gives tts:fontSize separate widths and heights, which the IMSC 1.0 Text Profile does not allow.".to_string(),
                Imsc1Edition::V1_1 => "The timed text document gives tts:fontSize separate widths and heights, which IMSC 1.1 does not allow.".to_string(),
            },
            Kind::Blurred => match ed {
                Imsc1Edition::V1_0 => "The timed text document gives tts:textOutline a blur radius, which the IMSC 1.0 Text Profile does not allow.".to_string(),
                Imsc1Edition::V1_1 => "The timed text document gives tts:textOutline a blur radius, which IMSC 1.1 does not allow.".to_string(),
            },
            Kind::NestedDiv => format!("The timed text document has a div inside another div, which the IMSC {v} Image Profile does not allow."),
            Kind::BackgroundImageHv => format!("The timed text document uses smpte:backgroundImageHorizontal or Vertical, which the IMSC {v} Image Profile does not allow."),
            Kind::SmpteImage => format!("The timed text document embeds an image with smpte:image, which the IMSC {v} Image Profile does not allow."),
            Kind::NotTimed => match ed {
                Imsc1Edition::V1_0 => "Some text or images of the timed text document have no begin and end on themselves or above them; IMSC 1.0 recommends both.".to_string(),
                Imsc1Edition::V1_1 => "Some text or images of the timed text document have no begin, or no end or dur, on themselves or above them; IMSC 1.1 recommends both.".to_string(),
            },
            // `finish` names the features instead.
            Kind::ImageFeature => format!("The timed text document uses text styling that the IMSC {v} Image Profile does not allow."),
            Kind::AltTextInvalid => format!("An ittm:altText of the timed text document is not plain text inside a metadata element, as IMSC {v} requires."),
            Kind::BackgroundImageAltText => format!("A div of the timed text document shows a background image with no text alternative; the IMSC {v} Image Profile recommends one."),
            Kind::ImageAltText => format!("A div of the timed text document holds an image with no altText metadata item; the IMSC {v} Image Profile recommends one."),
            Kind::ImageParent => format!("An image element of the timed text document is not a child of a div, which the IMSC {v} Image Profile requires."),
            Kind::ImageMultiple => format!("A div of the timed text document holds more than one image element, which the IMSC {v} Image Profile does not allow."),
            Kind::ImageNoSrc => format!("An image element of the timed text document has no src attribute, which the IMSC {v} Image Profile requires."),
            Kind::ImageNoType => format!("An image element of the timed text document has no type attribute, which the IMSC {v} Image Profile requires."),
            Kind::BackgroundImageWithImage => format!("A div of the timed text document with smpte:backgroundImage also holds an image element, which the IMSC {v} Image Profile does not allow."),
        }
    }
}

fn ed_label(ed: Imsc1Edition) -> &'static str {
    match ed {
        Imsc1Edition::V1_0 => "1.0",
        Imsc1Edition::V1_1 => "1.1",
    }
}

/// Up to [`MAX_PLACES`] places (byte offset of the element, what is there)
/// and how many there are in all.
#[derive(Debug, Default)]
pub(crate) struct Places {
    pub(crate) shown: Vec<(usize, String)>,
    pub(crate) total: usize,
}

impl Places {
    pub(crate) fn add(&mut self, at: usize, what: impl FnOnce() -> String) {
        self.total += 1;
        if self.shown.len() < MAX_PLACES {
            self.shown.push((at, what()));
        }
    }
}

/// An attribute as the scan sees it: namespace (empty for none), local
/// name and normalized value.
pub struct Attr<'a> {
    pub ns: &'a str,
    pub local: &'a str,
    pub value: &'a str,
}

/// What the scan keeps of each open element.
#[derive(Debug)]
struct Frame {
    /// A content element of the TTML namespace (body, div, p, span, br).
    content: bool,
    /// begin, end and dur on this element or an ancestor.
    begin: bool,
    end: bool,
    dur: bool,
    /// A div of the TTML namespace is this element or an ancestor.
    in_div: bool,
    /// Already reported as not timed.
    reported: bool,
    at: usize,
    /// What the element is, as far as the checks below tell elements apart.
    el: El,
    /// A div with smpte:backgroundImage is this element or an ancestor.
    background_above: bool,
    /// The head element is this element or an ancestor.
    in_head: bool,
    /// A p element is an ancestor (not this element).
    in_p: bool,
    /// Of a div: its image children, and whether a metadata child holds an
    /// ittm:altText or an altText named metadata item.
    images: u32,
    alt_text: bool,
    alt_item: bool,
}

/// The elements the checks tell apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum El {
    /// A div of the TTML namespace; `true` with smpte:backgroundImage.
    Div(bool),
    /// The metadata element of the TTML namespace.
    Metadata,
    P,
    AltText,
    ConformsTo,
    Other,
}

/// A finding of the scan: the rule, its message and the places.
#[derive(Debug)]
pub struct Finding<E: crate::diagnostics::rule::Edition = Imsc1Edition> {
    pub rule: &'static Rule<E>,
    pub message: String,
    /// Places as `(byte offset, what)`, at most [`MAX_PLACES`].
    pub places: Vec<(usize, String)>,
    pub total: usize,
}

/// The IMSC attribute checks over one document.
#[derive(Debug)]
pub struct Scan {
    ed: Imsc1Edition,
    profile: Option<Profile>,
    found: BTreeMap<Kind, Places>,
    stack: Vec<Frame>,
    /// ttp:cellResolution on tt; the first length in c.
    root_cell_resolution: bool,
    cell: Places,
    /// ittp:aspectRatio and ttp:displayAspectRatio attributes (1.1).
    aspect_ratio: Places,
    display_aspect_ratio: Places,
    /// tts:origin and tts:position attributes (1.1 Text Profile).
    origin: Places,
    position: Places,
    /// Clock and offset time expressions (1.0).
    clock: Places,
    offset: Places,
    /// The Image Profile features the document uses.
    image_features: BTreeSet<&'static str>,
    /// ittm:altText elements and altText named metadata items (1.1).
    alt_texts: Places,
    alt_items: Places,
    /// Profile signalling: ttp:profile and ttp:contentProfiles on tt, the
    /// use attribute of each ttp:profile element, and the text of each
    /// ebuttm:conformsToStandard, with where each is.
    root_at: usize,
    tt_profile: Option<(usize, String)>,
    content_profiles: Option<(usize, String)>,
    profile_elements: Vec<(usize, String)>,
    conforms: Vec<(usize, String)>,
    /// The first ttp:profile or ebuttm:conformsToStandard element that
    /// claims the IMSC 1.0 Text and the Image Profile, kept whatever the
    /// number of elements (1.0 §6.9).
    claims_text: Option<(usize, String)>,
    claims_image: Option<(usize, String)>,
    /// The text of the open ebuttm:conformsToStandard, from its first
    /// character that is not white space, and its length in characters.
    capture: String,
    capture_chars: usize,
    /// ittp:progressivelyDecodable="true" on tt, and where the document is
    /// not progressively decodable.
    progressive: bool,
    not_progressive: Places,
    /// Which of the conditions of progressive decodability fail: timing in
    /// head, timing below p, a forward reference, the order of the
    /// intermediate synchronic documents.
    not_progressive_why: [bool; 4],
    /// The xml:id values met so far, and the references to ids not met
    /// yet (with where and what refers to them).
    ids: HashSet<String>,
    pending: HashMap<String, (usize, String)>,
    /// Computed style values and region geometry.
    layout: Layout,
    /// The open region element with no tts:extent of its own (1.1 Text
    /// Profile), whose extent may come from its styles.
    styled_region: Option<StyledRegion>,
    /// Such regions that ended before the head was read, judged once it
    /// has been (a region may name a style defined after it).
    head_regions: Vec<StyledRegion>,
}

/// A region element with no tts:extent of its own: its depth (the
/// elements open above it), where it is, its label, the styles it
/// references, the references and tts:extent of each nested style
/// element, and whether all of those were kept.
#[derive(Debug)]
struct StyledRegion {
    depth: usize,
    at: usize,
    label: String,
    refs: Vec<Box<str>>,
    nested: Vec<crate::mxf::ttml_style::NestedStyle>,
    complete: bool,
}

/// Most nested style elements of one region read for its extent; past
/// it the region's extent is not known and it is not judged.
const MAX_NESTED_STYLES: usize = 64;

/// Most regions kept to be judged once the head has been read; past it a
/// region is not judged.
const MAX_HEAD_REGIONS: usize = crate::mxf::ttml_style::MAX_REGIONS;

impl Scan {
    pub fn new(ed: Imsc1Edition, profile: Option<Profile>) -> Self {
        Scan {
            ed,
            profile,
            found: BTreeMap::new(),
            stack: Vec::new(),
            root_cell_resolution: false,
            cell: Places::default(),
            aspect_ratio: Places::default(),
            display_aspect_ratio: Places::default(),
            origin: Places::default(),
            position: Places::default(),
            clock: Places::default(),
            offset: Places::default(),
            image_features: BTreeSet::new(),
            alt_texts: Places::default(),
            alt_items: Places::default(),
            root_at: 0,
            tt_profile: None,
            content_profiles: None,
            profile_elements: Vec::new(),
            conforms: Vec::new(),
            claims_text: None,
            claims_image: None,
            capture: String::new(),
            capture_chars: 0,
            progressive: false,
            not_progressive: Places::default(),
            not_progressive_why: [false; 4],
            ids: HashSet::new(),
            pending: HashMap::new(),
            layout: Layout::new(ed, profile),
            styled_region: None,
            head_regions: Vec::new(),
        }
    }

    /// The IMSC edition the scan checks.
    pub fn edition(&self) -> Imsc1Edition {
        self.ed
    }

    fn v1_0(&self) -> bool {
        self.ed == Imsc1Edition::V1_0
    }

    fn text_profile(&self) -> bool {
        self.profile == Some(Profile::Text)
    }

    fn image_profile(&self) -> bool {
        self.profile == Some(Profile::Image)
    }

    fn add(&mut self, kind: Kind, at: usize, what: impl FnOnce() -> String) {
        self.found.entry(kind).or_default().add(at, what);
    }

    /// An element starts at byte offset `at`. `ns` is its namespace
    /// (empty for none), `empty` whether it has no content (`<x/>`).
    pub fn start(&mut self, at: usize, ns: &str, local: &str, attrs: &[Attr], empty: bool) {
        self.layout.start(at, ns, local, attrs);
        if self.layout.frozen() && !self.head_regions.is_empty() {
            for r in std::mem::take(&mut self.head_regions) {
                self.judge_styled_region(r);
            }
        }
        let tt = ns == TT_NS;
        let root = self.stack.is_empty();
        let label = || element_label(ns, local, attrs);
        let parent = self.stack.last();
        let (mut begin, mut end, mut dur) =
            parent.map(|p| (p.begin, p.end, p.dur)).unwrap_or_default();
        let parent_in_div = parent.is_some_and(|p| p.in_div);
        let parent_el = parent.map_or(El::Other, |p| p.el);
        let parent_background = parent.is_some_and(|p| p.background_above);
        let in_head = parent.is_some_and(|p| p.in_head) || (tt && local == "head");
        let in_p = parent.is_some_and(|p| p.in_p || p.el == El::P);
        let mut background_image = false;
        let mut extent: Option<&str> = None;
        let span = tt && local == "span";
        let region = tt && local == "region";
        let content_el = tt && matches!(local, "body" | "div" | "p" | "span");

        if root {
            self.root_at = at;
            self.progressive = attrs.iter().any(|a| {
                a.ns == ITTP_NS && a.local == "progressivelyDecodable" && a.value.trim() == "true"
            });
        }
        if self.progressive {
            self.references(at, ns, local, attrs, &label);
        }
        // Inside ittm:altText: text only (1.0 §6.7.4, 1.1 §7.8.4).
        if parent_el == El::AltText {
            self.add(Kind::AltTextInvalid, at, || {
                format!("{} inside ittm:altText", label())
            });
        }

        for a in attrs {
            let shown = || format!("{} {}=\"{}\"", label(), qname(a.ns, a.local), clip(a.value));
            if self.image_profile() {
                let features = image_features(self.ed, span, region, content_el, a);
                if !features.is_empty() {
                    self.image_features.extend(features.iter().copied());
                    self.add(Kind::ImageFeature, at, || {
                        format!("{} ({})", shown(), features.join(", "))
                    });
                }
            }
            if root {
                match (a.ns, a.local) {
                    (TTP_NS, "profile") => self.tt_profile = Some((at, a.value.trim().to_string())),
                    (TTP_NS, "contentProfiles") => {
                        self.content_profiles = Some((at, a.value.trim().to_string()))
                    }
                    _ => {}
                }
            }
            // The TTML timing vocabulary (TTML1 §10.2, TTML2 §12.2).
            if tt
                && self.progressive
                && a.ns.is_empty()
                && matches!(a.local, "begin" | "end" | "dur" | "timeContainer")
            {
                if in_head {
                    self.not_progressive_why[0] = true;
                    self.not_progressive
                        .add(at, || format!("{} in head", shown()));
                } else if in_p {
                    self.not_progressive_why[1] = true;
                    self.not_progressive
                        .add(at, || format!("{} below a p", shown()));
                }
            }
            match (a.ns, a.local) {
                (ITTP_NS, "aspectRatio") => {
                    if !aspect_ratio_ok(a.value) {
                        self.add(Kind::AspectRatio, at, shown);
                    }
                    self.aspect_ratio.add(at, shown);
                }
                (ITTP_NS, "progressivelyDecodable") if !boolean(a.value) => {
                    self.add(Kind::ProgressivelyDecodable, at, shown)
                }
                (ITTS_NS, "forcedDisplay") if !boolean(a.value) => {
                    self.add(Kind::ForcedDisplay, at, shown)
                }
                (ITTP_NS, "activeArea") if !self.v1_0() && !active_area_ok(a.value) => {
                    self.add(Kind::ActiveArea, at, shown)
                }
                (ITTS_NS, "fillLineGap") if !self.v1_0() && !boolean(a.value) => {
                    self.add(Kind::FillLineGap, at, shown)
                }
                (TTP_NS, "displayAspectRatio") => self.display_aspect_ratio.add(at, shown),
                (TTS_NS, "fontFamily")
                    if !self.v1_0() && self.text_profile() && font_family_spaced(a.value) =>
                {
                    self.add(Kind::FontFamily, at, shown)
                }
                (TTP_NS, "cellResolution") if root => self.root_cell_resolution = true,
                (SMPTE_NS, "backgroundImage") => {
                    background_image = true;
                    if self.text_profile() {
                        self.add(Kind::TextImage, at, shown);
                    }
                }
                (SMPTE_NS, "backgroundImageHorizontal" | "backgroundImageVertical") => {
                    if self.text_profile() {
                        self.add(Kind::TextImage, at, shown);
                    } else if self.image_profile() {
                        self.add(Kind::BackgroundImageHv, at, shown);
                    }
                }
                ("", "begin" | "end" | "dur") => {
                    match a.local {
                        "begin" => begin = true,
                        "end" => end = true,
                        _ => dur = true,
                    }
                    if self.v1_0() {
                        match time_syntax(a.value) {
                            Some(TimeSyntax::Clock) => self.clock.add(at, shown),
                            Some(TimeSyntax::Offset) => self.offset.add(at, shown),
                            None => {}
                        }
                    }
                }
                _ => {}
            }
            let length_attr = (a.ns == TTS_NS && LENGTH_ATTRS.contains(&a.local))
                || (a.ns == EBUTTS_NS && a.local == "linePadding");
            if length_attr {
                if a.ns == TTS_NS && a.local == "extent" {
                    extent = Some(a.value);
                }
                self.lengths(at, a, &shown);
            }
        }

        let depth = self.stack.len();
        if let Some(r) = self.styled_region.as_mut() {
            // A style element that is a child of the open region.
            if tt && local == "style" && depth == r.depth + 1 {
                if r.nested.len() < MAX_NESTED_STYLES {
                    let (refs, all) = crate::mxf::ttml_style::style_refs(attrs);
                    r.complete &= all;
                    let extent = attrs
                        .iter()
                        .find(|a| a.ns == TTS_NS && a.local == "extent")
                        .map(|a| Box::from(a.value.trim()));
                    r.nested.push((refs, extent));
                } else {
                    r.complete = false;
                }
            }
        }
        if tt && local == "region" {
            // 1.1 Text Profile: an extent may reach the region through its
            // styles or an initial element; known when the region ends and
            // the head has been read.
            let styled = extent.is_none()
                && !self.v1_0()
                && self.text_profile()
                && self.styled_region.is_none();
            if styled {
                let (refs, complete) = crate::mxf::ttml_style::style_refs(attrs);
                self.styled_region = Some(StyledRegion {
                    depth,
                    at,
                    label: label(),
                    refs,
                    nested: Vec::new(),
                    complete,
                });
            } else {
                self.region(at, extent, &label);
            }
        }
        if ns == SMPTE_NS && local == "image" {
            if self.text_profile() {
                self.add(Kind::TextImage, at, label);
            } else if self.image_profile() {
                self.add(Kind::SmpteImage, at, label);
            }
        } else if tt && local == "image" && !self.v1_0() && self.text_profile() {
            self.add(Kind::TextImage, at, label);
        } else if tt && local == "image" && !self.v1_0() && self.image_profile() {
            self.image_element(at, attrs, parent_el, parent_background, &label);
        }
        if tt && local == "initial" && !self.v1_0() && self.image_profile() {
            self.image_features.insert("#initial");
            self.add(Kind::ImageFeature, at, || format!("{} (#initial)", label()));
        }
        let is_div = tt && local == "div";
        if is_div && parent_in_div && self.image_profile() {
            self.add(Kind::NestedDiv, at, label);
        }
        let el = if is_div {
            El::Div(background_image)
        } else if tt && local == "metadata" {
            El::Metadata
        } else if tt && local == "p" {
            El::P
        } else if ns == ITTM_NS && local == "altText" {
            El::AltText
        } else if ns == EBUTTM_NS && local == "conformsToStandard" {
            self.capture.clear();
            self.capture_chars = 0;
            El::ConformsTo
        } else {
            El::Other
        };
        if el == El::AltText {
            self.alt_text_element(at, attrs, parent_el, &label);
        }
        if ns == TTM_NS
            && local == "item"
            && attrs
                .iter()
                .any(|a| a.ns.is_empty() && a.local == "name" && a.value.trim() == "altText")
        {
            self.alt_items.add(at, label);
            if parent_el == El::Metadata {
                self.mark_div_above(|d| d.alt_item = true);
            }
        }
        if ns == TTP_NS && local == "profile" {
            let used = attrs
                .iter()
                .find(|a| a.ns.is_empty() && a.local == "use")
                .map(|a| a.value.trim().to_string())
                .unwrap_or_default();
            self.claim(at, &used);
            if self.profile_elements.len() < MAX_CONFORMS {
                self.profile_elements.push((at, used));
            }
        }

        let content = tt && matches!(local, "body" | "div" | "p" | "span" | "br");
        let mut frame = Frame {
            content,
            begin,
            end,
            dur,
            in_div: parent_in_div || is_div,
            reported: false,
            at,
            el,
            background_above: parent_background || (is_div && background_image),
            in_head,
            in_p,
            images: 0,
            alt_text: false,
            alt_item: false,
        };
        // An element with a background image holds an image.
        if content && background_image && !self.timed(&frame) {
            frame.reported = true;
            self.add(Kind::NotTimed, at, String::new);
        }
        // A br is held by its parent.
        if tt && local == "br" {
            self.content_held();
        }
        self.stack.push(frame);
        if empty {
            self.end();
        }
    }

    /// Text that is not only white space, in the current element.
    pub fn text(&mut self) {
        self.content_held();
    }

    /// The characters of text in the current element, white space
    /// included (character references resolved), for the elements whose
    /// text is read.
    pub fn chars(&mut self, s: &str) {
        self.layout.chars(s);
        if self.stack.last().is_some_and(|f| f.el == El::ConformsTo) {
            // White space before the value does not take up the room.
            let s = if self.capture_chars == 0 {
                s.trim_start()
            } else {
                s
            };
            let room = MAX_CONFORMS_CHARS - self.capture_chars;
            for c in s.chars().take(room) {
                self.capture.push(c);
                self.capture_chars += 1;
            }
        }
    }

    /// The current element ends.
    pub fn end(&mut self) {
        self.layout.end();
        let Some(f) = self.stack.pop() else {
            return;
        };
        if self
            .styled_region
            .as_ref()
            .is_some_and(|r| r.depth == self.stack.len())
        {
            if let Some(r) = self.styled_region.take() {
                self.styled_region_ends(r);
            }
        }
        match f.el {
            El::ConformsTo => {
                let value = self.capture.trim().to_string();
                self.claim(f.at, &value);
                if self.conforms.len() < MAX_CONFORMS {
                    self.conforms.push((f.at, value));
                }
                self.capture.clear();
                self.capture_chars = 0;
            }
            El::Div(background) if self.image_profile() => {
                // 1.0 §8.3, 1.1 §9.4.5.1; under 1.1 an altText named
                // metadata item, which §7.8.4 gives the same meaning, also
                // counts.
                let described = f.alt_text || (!self.v1_0() && f.alt_item);
                if background && !described {
                    self.add(Kind::BackgroundImageAltText, f.at, String::new);
                }
                // 1.1 §9.4.4.
                if !self.v1_0() && f.images > 0 && !f.alt_item {
                    self.add(Kind::ImageAltText, f.at, String::new);
                }
            }
            _ => {}
        }
    }

    /// A ttp:profile or ebuttm:conformsToStandard element at `at` with
    /// this value: keep the first that claims each IMSC 1.0 profile.
    fn claim(&mut self, at: usize, value: &str) {
        if !self.v1_0() {
            return;
        }
        let slot = match designator(value, self.ed) {
            Some(Profile::Text) => &mut self.claims_text,
            Some(Profile::Image) => &mut self.claims_image,
            None => return,
        };
        if slot.is_none() {
            *slot = Some((at, value.trim().to_string()));
        }
    }

    /// Set something on the div that holds the metadata element that holds
    /// the current element (the grandparent of a new element), if it is a
    /// div.
    fn mark_div_above(&mut self, set: impl FnOnce(&mut Frame)) {
        let n = self.stack.len();
        if n >= 2 && self.stack[n - 1].el == El::Metadata {
            if let El::Div(_) = self.stack[n - 2].el {
                set(&mut self.stack[n - 2]);
            }
        }
    }

    /// An ittm:altText element (1.0 §6.7.4, 1.1 §7.8.4): a child of
    /// metadata, with xml:id, xml:lang, xml:space and attributes in no TT
    /// or IMSC namespace (nor in no namespace) only.
    fn alt_text_element(
        &mut self,
        at: usize,
        attrs: &[Attr],
        parent: El,
        label: &dyn Fn() -> String,
    ) {
        self.alt_texts.add(at, label);
        if parent == El::Metadata {
            self.mark_div_above(|d| d.alt_text = true);
        } else {
            self.add(Kind::AltTextInvalid, at, || {
                format!("{} is not a child of metadata", label())
            });
        }
        for a in attrs {
            let bad = match a.ns {
                // A default namespace declaration is no attribute of the
                // infoset.
                "" => a.local != "xmlns",
                XML_NS => a.local == "space" && !matches!(a.value.trim(), "default" | "preserve"),
                ns => tt_namespace(ns),
            };
            if bad {
                self.add(Kind::AltTextInvalid, at, || {
                    format!("{} {}=\"{}\"", label(), qname(a.ns, a.local), clip(a.value))
                });
            }
        }
    }

    /// An image element of the TTML namespace in an IMSC 1.1 Image Profile
    /// document (§9.4.4, §9.4.5.1).
    fn image_element(
        &mut self,
        at: usize,
        attrs: &[Attr],
        parent: El,
        background_above: bool,
        label: &dyn Fn() -> String,
    ) {
        match parent {
            El::Div(_) => {
                let n = self.stack.len();
                self.stack[n - 1].images += 1;
                if self.stack[n - 1].images > 1 {
                    self.add(Kind::ImageMultiple, at, label);
                }
            }
            _ => self.add(Kind::ImageParent, at, label),
        }
        if background_above {
            self.add(Kind::BackgroundImageWithImage, at, label);
        }
        let has = |name: &str| attrs.iter().any(|a| a.ns.is_empty() && a.local == name);
        if !has("src") {
            self.add(Kind::ImageNoSrc, at, label);
        }
        if !has("type") {
            self.add(Kind::ImageNoType, at, label);
        }
    }

    /// The xml:id of an element and the elements it references, for the
    /// fourth condition of progressive decodability: no element references
    /// one whose start tag comes later (1.0 §6.7.2, 1.1 §7.8.2).
    fn references(
        &mut self,
        at: usize,
        ns: &str,
        local: &str,
        attrs: &[Attr],
        label: &dyn Fn() -> String,
    ) {
        if let Some(id) = attrs.iter().find(|a| a.ns == XML_NS && a.local == "id") {
            let id = id.value.trim();
            if let Some((from, what)) = self.pending.remove(id) {
                self.not_progressive_why[2] = true;
                self.not_progressive.add(from, || what);
            }
            if self.ids.len() < MAX_IDS {
                self.ids.insert(id.to_string());
            }
        }
        let tt = ns == TT_NS;
        let v1_1 = !self.v1_0();
        for a in attrs {
            let refs: Vec<&str> = match (a.ns, a.local) {
                ("", "style" | "region") if tt => a.value.split_whitespace().collect(),
                ("", "animate") if tt && v1_1 => a.value.split_whitespace().collect(),
                (TTM_NS, "agent") => a.value.split_whitespace().collect(),
                ("", "agent") if ns == TTM_NS && local == "actor" => {
                    a.value.split_whitespace().collect()
                }
                (SMPTE_NS, "backgroundImage") => {
                    a.value.trim().strip_prefix('#').into_iter().collect()
                }
                ("", "src") if tt && v1_1 && local == "image" => {
                    a.value.trim().strip_prefix('#').into_iter().collect()
                }
                _ => continue,
            };
            for r in refs {
                if r.is_empty() || self.ids.contains(r) || self.pending.contains_key(r) {
                    continue;
                }
                if self.pending.len() < MAX_IDS {
                    let what = format!(
                        "{} {}=\"{}\" refers to a later element",
                        label(),
                        qname(a.ns, a.local),
                        clip(a.value)
                    );
                    self.pending.insert(r.to_string(), (at, what));
                }
            }
        }
    }

    fn timed(&self, f: &Frame) -> bool {
        match self.ed {
            Imsc1Edition::V1_0 => f.begin && f.end,
            Imsc1Edition::V1_1 => f.begin && (f.end || f.dur),
        }
    }

    /// The current element holds text or a br: report it once when it is
    /// a content element that is not timed.
    fn content_held(&mut self) {
        let Some(f) = self.stack.last() else {
            return;
        };
        if !f.content || f.reported || self.timed(f) {
            return;
        }
        let at = f.at;
        if let Some(f) = self.stack.last_mut() {
            f.reported = true;
        }
        self.add(Kind::NotTimed, at, String::new);
    }

    /// The length checks of one attribute.
    fn lengths(&mut self, at: usize, a: &Attr, shown: &dyn Fn() -> String) {
        let parts = parts(a.value);
        let lens: Vec<Option<Length>> = parts.iter().map(|p| Length::parse(p)).collect();
        let line_padding = a.ns == EBUTTS_NS;
        let name = if line_padding { "linePadding" } else { a.local };
        let any = |f: &dyn Fn(&Length) -> bool| lens.iter().flatten().any(f);
        let has_c = any(&|l| l.unit == "c");
        if has_c && self.cell.total == 0 {
            self.cell.add(at, shown);
        }
        if has_c && !line_padding {
            self.add(Kind::CellUnits, at, shown);
        }
        if any(&|l| l.negative) {
            let kind = match (self.ed, self.profile) {
                (Imsc1Edition::V1_0, _) => Some(Kind::NegativeLength),
                (Imsc1Edition::V1_1, Some(Profile::Text))
                    if !matches!(name, "disparity" | "textShadow") =>
                {
                    Some(Kind::NegativeLength)
                }
                (Imsc1Edition::V1_1, Some(Profile::Image)) if name != "disparity" => {
                    Some(Kind::ImageNegativeLength)
                }
                _ => None,
            };
            if let Some(kind) = kind {
                self.add(kind, at, shown);
            }
        }
        if line_padding {
            return;
        }
        let v1_1 = !self.v1_0();
        match name {
            "origin" => {
                if v1_1 {
                    self.origin.add(at, shown);
                }
                // auto, the initial value, has no units; otherwise each
                // part a length in px or % (c is CellUnits).
                let bad = a.value.trim() != "auto"
                    && lens.iter().any(|l| {
                        !l.as_ref()
                            .is_some_and(|l| matches!(l.unit, "px" | "%" | "c"))
                    });
                if self.text_profile() && bad {
                    self.add(Kind::OriginUnits, at, shown);
                }
            }
            "position" if v1_1 => {
                self.position.add(at, shown);
                let bad = parts.iter().zip(&lens).any(|(p, l)| match l {
                    Some(l) => l.unit == "em",
                    None => !POSITION_KEYWORDS.contains(p),
                });
                if self.text_profile() && bad {
                    self.add(Kind::PositionUnits, at, shown);
                }
                if position_wrong_axis(&parts, &lens) {
                    self.add(Kind::WrongAxis, at, shown);
                }
            }
            "extent" if v1_1 => {
                // Width then height, each judged on its own: a keyword
                // (auto, fitContent, ...) in one does not excuse the other.
                let wrong = match lens.as_slice() {
                    [w, h] => {
                        w.as_ref().is_some_and(|w| w.unit == "rh")
                            || h.as_ref().is_some_and(|h| h.unit == "rw")
                    }
                    _ => false,
                };
                if wrong {
                    self.add(Kind::WrongAxis, at, shown);
                }
            }
            "fontSize" => {
                // TTML1 D.1.32: two lengths are the anamorphic form, also
                // when they are equal.
                let anamorphic = matches!(lens.as_slice(), [Some(_), Some(_)]);
                if anamorphic && (v1_1 || self.text_profile()) {
                    self.add(Kind::Anamorphic, at, shown);
                }
            }
            "textOutline" => {
                // [color] thickness [blur]: the second length is the blur.
                // TTML1 D.1.89: any blur radius, zero included.
                let blurred = lens.iter().flatten().nth(1).is_some();
                if blurred && (v1_1 || self.text_profile()) {
                    self.add(Kind::Blurred, at, shown);
                }
            }
            "textShadow" if v1_1 && self.text_profile() && shadows(a.value) > 4 => {
                self.add(Kind::TextShadow, at, shown);
            }
            _ => {}
        }
    }

    /// A region element with no tts:extent of its own ends (1.1 Text
    /// Profile): judged now when the head has been read, else kept until
    /// it has been.
    fn styled_region_ends(&mut self, r: StyledRegion) {
        if self.layout.frozen() {
            self.judge_styled_region(r);
        } else if self.head_regions.len() < MAX_HEAD_REGIONS {
            self.head_regions.push(r);
        }
    }

    /// Judge a region with no tts:extent of its own (1.1 Text Profile): an
    /// extent of px, %, rw or rh (or c) from its referenced or nested
    /// styles, or else from an initial element, is RegionExtentFromStyle;
    /// none, or another value, RegionExtent. Nothing when the extent is not
    /// known ([`StyledExtent::Unknown`]).
    fn judge_styled_region(&mut self, r: StyledRegion) {
        use crate::mxf::ttml_style::StyledExtent;
        let StyledRegion {
            at,
            label,
            refs,
            nested,
            complete,
            ..
        } = r;
        match self.layout.styled_extent(&refs, complete, &nested) {
            StyledExtent::Unknown => {}
            StyledExtent::None => self.add(Kind::RegionExtent, at, || {
                format!("{label} has no tts:extent")
            }),
            StyledExtent::Found { value, initial } => {
                let parts = parts(&value);
                let ok = !parts.is_empty()
                    && parts.iter().all(|p| {
                        Length::parse(p)
                            .is_some_and(|l| ["px", "%", "rw", "rh", "c"].contains(&l.unit))
                    });
                let kind = if ok {
                    Kind::RegionExtentFromStyle
                } else {
                    Kind::RegionExtent
                };
                let from = if initial {
                    "an initial element"
                } else {
                    "a style"
                };
                self.add(kind, at, || {
                    format!("{label} gets tts:extent=\"{}\" from {from}", clip(&value))
                });
            }
        }
    }

    /// The tts:extent of a region element.
    fn region(&mut self, at: usize, extent: Option<&str>, label: &dyn Fn() -> String) {
        let (kind, allowed): (Kind, &[&str]) = match (self.profile, self.ed) {
            (Some(Profile::Text), Imsc1Edition::V1_0) => (Kind::RegionExtent, &["px", "%", "c"]),
            (Some(Profile::Text), Imsc1Edition::V1_1) => {
                (Kind::RegionExtent, &["px", "%", "rw", "rh", "c"])
            }
            (Some(Profile::Image), _) => (Kind::ImageRegionExtent, &["px", "c"]),
            (None, _) => return,
        };
        match extent {
            None => self.add(kind, at, || format!("{} has no tts:extent", label())),
            Some(v) => {
                let parts = parts(v);
                let ok = !parts.is_empty()
                    && parts
                        .iter()
                        .all(|p| Length::parse(p).is_some_and(|l| allowed.contains(&l.unit)));
                if !ok {
                    self.add(kind, at, || {
                        format!("{} tts:extent=\"{}\"", label(), clip(v))
                    });
                }
            }
        }
    }

    /// The sizes the images the document shows should have, for the
    /// checks of the image resources; the other findings are dropped.
    pub fn finish_images(self) -> Vec<ImageSize> {
        self.layout.finish().1
    }

    /// The findings, in a fixed order. `doc` is the document the scan was
    /// fed, for its intermediate synchronic documents.
    #[cfg(test)]
    pub fn finish(self, doc: &str) -> Vec<Finding> {
        self.finish_with(doc, &|| crate::mxf::ttml_timing::tree(doc), &|_| None)
            .0
    }

    /// The regions of the document for its intermediate synchronic
    /// documents (see [`Layout::isd_layout`]).
    pub(crate) fn isd_layout(&mut self) -> Option<crate::mxf::ttml_style::IsdLayout> {
        self.layout.isd_layout()
    }

    /// [`Scan::finish`], with the timed body of the document (`tree`, read
    /// only when needed) and the size in pixels of the image each URI of
    /// the document names, where known, for the Hypothetical Render Model;
    /// and the sizes the images the document shows should have
    /// ([`Scan::finish_images`]).
    pub(crate) fn finish_with(
        mut self,
        doc: &str,
        tree: &dyn Fn() -> Result<
            crate::mxf::ttml_timing::Tree,
            crate::mxf::ttml_timing::NotEvaluated,
        >,
        image_size: &dyn Fn(&str) -> Option<(u32, u32)>,
    ) -> (Vec<Finding>, Vec<ImageSize>) {
        // The whole document has been read: the regions kept until the
        // head was, and one left open (a document cut short), are judged.
        self.layout.freeze();
        let mut regions = std::mem::take(&mut self.head_regions);
        regions.extend(self.styled_region.take());
        for r in regions {
            self.judge_styled_region(r);
        }
        let ed = self.ed;
        let mut out = Vec::new();
        let isd = crate::mxf::ttml_isd::check(
            doc,
            tree,
            ed,
            self.profile,
            self.layout.isd_layout(),
            self.progressive,
            image_size,
        );
        if let Some((at, what)) = isd.out_of_order {
            self.not_progressive_why[3] = true;
            self.not_progressive.add(at, || what);
        }
        if self.v1_0() && self.cell.total > 0 && !self.root_cell_resolution {
            let places = std::mem::take(&mut self.cell.shown);
            out.push(Finding {
                rule: &imsc1::CellResolutionMissing,
                message: "The timed text document uses c (cell) units without ttp:cellResolution on its tt element; IMSC 1.0 recommends one.".to_string(),
                places,
                total: 1,
            });
        }
        if !self.v1_0() && self.aspect_ratio.total > 0 && self.display_aspect_ratio.total > 0 {
            out.push(both(
                &imsc1::AspectRatioWithDisplayAspectRatio,
                "The timed text document has both ittp:aspectRatio and ttp:displayAspectRatio, which IMSC 1.1 does not allow.",
                std::mem::take(&mut self.aspect_ratio),
                std::mem::take(&mut self.display_aspect_ratio),
            ));
        }
        if !self.v1_0() && self.text_profile() && self.origin.total > 0 && self.position.total > 0 {
            out.push(both(
                &imsc1::OriginWithPosition,
                "The timed text document has both tts:origin and tts:position, which the IMSC 1.1 Text Profile does not allow.",
                std::mem::take(&mut self.origin),
                std::mem::take(&mut self.position),
            ));
        }
        if self.v1_0() && self.clock.total > 0 && self.offset.total > 0 {
            let (c, o) = (self.clock.total, self.offset.total);
            let mut places = Vec::new();
            places.extend(self.clock.shown.drain(..).take(1));
            places.extend(self.offset.shown.drain(..).take(1));
            places.sort_by_key(|(at, _)| *at);
            out.push(Finding {
                rule: &imsc1::MixedTimeExpressions,
                message: format!("The timed text document mixes clock times ({c}) and offset times ({o}), where IMSC 1.0 recommends one syntax."),
                places,
                total: 2,
            });
        }
        if !self.v1_0() && self.alt_texts.total > 0 && self.alt_items.total > 0 {
            out.push(both(
                &imsc1::AltTextWithAltTextItem,
                "The timed text document has both ittm:altText elements and altText metadata items, which IMSC 1.1 does not allow.",
                std::mem::take(&mut self.alt_texts),
                std::mem::take(&mut self.alt_items),
            ));
        }
        if self.progressive && self.not_progressive.total > 0 {
            let why: Vec<&str> = [
                "timing in head",
                "timing inside a p",
                "a forward reference",
                "paragraphs shown out of document order",
            ]
            .into_iter()
            .zip(self.not_progressive_why)
            .filter_map(|(w, on)| on.then_some(w))
            .collect();
            let places = std::mem::take(&mut self.not_progressive);
            let say = |what: String| {
                format!("The timed text document says it is progressively decodable but is not: it has {what}.")
            };
            // All of them when that is short enough, else the first.
            let all = say(join_or(&why, "and"));
            let message = if all.chars().count() <= crate::diagnostics::MESSAGE_MAX_CHARS {
                all
            } else {
                say(format!("{} and {} more faults", why[0], why.len() - 1))
            };
            out.push(Finding {
                rule: &imsc1::NotProgressivelyDecodable,
                message,
                places: places.shown,
                total: places.total,
            });
        }
        out.extend(self.profile_findings());
        for (kind, places) in std::mem::take(&mut self.found) {
            let message = if kind == Kind::ImageFeature {
                let features: Vec<&str> = self.image_features.iter().copied().collect();
                let say = |what: String| {
                    format!(
                        "The timed text document uses {what}, which the IMSC {} Image Profile does not allow.",
                        ed_label(ed)
                    )
                };
                // All of them when that is short enough, else the first.
                let all = say(join_or(&features, "and"));
                if all.chars().count() <= crate::diagnostics::MESSAGE_MAX_CHARS {
                    all
                } else {
                    say(format!(
                        "{} and {} more features",
                        features[0],
                        features.len() - 1
                    ))
                }
            } else {
                kind.message(ed)
            };
            out.push(Finding {
                rule: kind.rule(),
                message,
                places: places.shown,
                total: places.total,
            });
        }
        let (layout, images) = self.layout.finish();
        out.extend(layout);
        out.extend(isd.findings);
        (out, images)
    }

    /// The profile signalling of the document (1.0 §6.9; 1.1 §7.9.1), as
    /// warnings, and (1.0 §6.9) the elements that claim both profiles.
    fn profile_findings(&mut self) -> Vec<Finding> {
        let mut out = Vec::new();
        let ed = self.ed;
        let v = ed_label(ed);
        // 1.0: the ttp:profile and ebuttm:conformsToStandard elements claim
        // the Image and the Text Profile both. Elements only: the clause
        // names the elements, not the ttp:profile attribute.
        if self.v1_0() {
            if let (Some(t), Some(i)) = (&self.claims_text, &self.claims_image) {
                let mut places = vec![
                    (t.0, format!("the Text Profile: {}", clip(&t.1))),
                    (i.0, format!("the Image Profile: {}", clip(&i.1))),
                ];
                places.sort_by_key(|(at, _)| *at);
                out.push(Finding {
                    rule: &imsc1::ProfileSignalBothProfiles,
                    message: "The timed text document claims both the Text and the Image Profile in its profile elements, which IMSC 1.0 does not allow.".to_string(),
                    places,
                    total: 2,
                });
            }
        }
        let Some(profile) = self.profile else {
            return out;
        };
        let name = |p: Profile| match p {
            Profile::Text => "Text",
            Profile::Image => "Image",
        };
        let other = match profile {
            Profile::Text => Profile::Image,
            Profile::Image => Profile::Text,
        };
        let own = match (ed, profile) {
            (Imsc1Edition::V1_0, Profile::Text) => TEXT_1_0,
            (Imsc1Edition::V1_0, Profile::Image) => IMAGE_1_0,
            (Imsc1Edition::V1_1, Profile::Text) => TEXT_1_1,
            (Imsc1Edition::V1_1, Profile::Image) => IMAGE_1_1,
        };
        let mut n = Notes::default();
        let root = self.root_at;
        // Any signal that names the other profile.
        let wrong = |n: &mut Notes, at: usize, what: &str, value: &str| {
            if designator(value, ed) == Some(other) {
                n.note(
                    at,
                    format!(
                        "The timed text document names the {} Profile in its own signalling, but its descriptor names the {} Profile.",
                        name(other),
                        name(profile)
                    ),
                    format!("{what} names the {} Profile: {}", name(other), clip(value)),
                );
            }
        };
        match ed {
            Imsc1Edition::V1_0 => {
                // 1.0 §6.9 names ttp:profile and ebuttm:conformsToStandard;
                // 1.1 §7.9.1 names ttp:contentProfiles only (and 1.1
                // §7.9.2, on ebuttm:conformsToStandard, is not checked).
                if let Some((at, value)) = &self.tt_profile {
                    wrong(&mut n, *at, "ttp:profile on tt", value);
                }
                for (at, value) in &self.profile_elements {
                    wrong(&mut n, *at, "a ttp:profile element", value);
                }
                for (at, value) in &self.conforms {
                    wrong(&mut n, *at, "an ebuttm:conformsToStandard element", value);
                }
                let ebu = self.conforms.iter().any(|(_, v)| v == EBU_TT_D);
                let sdp = self.profile_elements.iter().any(|(_, v)| v == SDP_US);
                if ebu {
                    // No ttp:profile at all, and both URIs in
                    // ebuttm:conformsToStandard.
                    if let Some((at, _)) = &self.tt_profile {
                        n.note(
                            *at,
                            "The timed text document claims EBU-TT-D but has ttp:profile, which IMSC 1.0 recommends against.".to_string(),
                            "ttp:profile on tt in a document that claims EBU-TT-D".to_string(),
                        );
                    }
                    for (at, _) in &self.profile_elements {
                        n.note(
                            *at,
                            "The timed text document claims EBU-TT-D but has ttp:profile, which IMSC 1.0 recommends against.".to_string(),
                            "a ttp:profile element in a document that claims EBU-TT-D".to_string(),
                        );
                    }
                    if !self.conforms.iter().any(|(_, v)| v == own) {
                        let at = self
                            .conforms
                            .iter()
                            .find(|(_, v)| v == EBU_TT_D)
                            .map_or(root, |c| c.0);
                        n.note(
                            at,
                            "The timed text document claims EBU-TT-D but no ebuttm:conformsToStandard names its IMSC 1.0 profile.".to_string(),
                            format!("no ebuttm:conformsToStandard names {own}"),
                        );
                    }
                } else {
                    match &self.tt_profile {
                        None if !sdp => n.note(
                            root,
                            "The tt element of the timed text document has no ttp:profile naming its profile, which IMSC 1.0 recommends.".to_string(),
                            format!("tt has no ttp:profile; the descriptor names {own}"),
                        ),
                        Some((at, value)) if sdp => n.note(
                            *at,
                            "The timed text document claims SDP-US but has a ttp:profile attribute, which IMSC 1.0 recommends against.".to_string(),
                            format!(
                                "ttp:profile=\"{}\" in a document that claims SDP-US",
                                clip(value)
                            ),
                        ),
                        Some((at, value))
                            if value != own && designator(value, ed) != Some(other) =>
                        {
                            n.note(
                                *at,
                                "The ttp:profile of the timed text document does not name its IMSC 1.0 profile, which IMSC 1.0 recommends.".to_string(),
                                format!(
                                    "ttp:profile=\"{}\"; the descriptor names {own}",
                                    clip(value)
                                ),
                            )
                        }
                        _ => {}
                    }
                    for (at, value) in &self.profile_elements {
                        if value != SDP_US {
                            n.note(
                                *at,
                                "The timed text document has a ttp:profile element, which IMSC 1.0 recommends against.".to_string(),
                                format!("a ttp:profile element use=\"{}\"", clip(value)),
                            );
                        }
                    }
                }
            }
            Imsc1Edition::V1_1 => {
                // When present: exactly one value is the designator of the
                // Text or the Image Profile, the descriptor's. An IMSC 1.0
                // designator of that profile alone is accepted (Annex I.6).
                // An absent ttp:contentProfiles is not reported.
                if let Some((at, value)) = &self.content_profiles {
                    let values = content_profiles(value);
                    let named: Vec<Profile> = values
                        .iter()
                        .filter(|v| matches!(**v, TEXT_1_1 | IMAGE_1_1))
                        .filter_map(|v| designator(v, ed))
                        .collect();
                    let older = values.iter().any(|v| {
                        matches!(*v, TEXT_1_0 | IMAGE_1_0) && designator(v, ed) == Some(profile)
                    });
                    let others = values.iter().any(|v| designator(v, ed) == Some(other));
                    let ok = match named.as_slice() {
                        [p] => *p == profile,
                        [] => older,
                        _ => false,
                    };
                    if others {
                        n.note(
                            *at,
                            format!(
                                "The timed text document names the {} Profile in its own signalling, but its descriptor names the {} Profile.",
                                name(other),
                                name(profile)
                            ),
                            format!(
                                "ttp:contentProfiles names the {} Profile: {}",
                                name(other),
                                clip(value)
                            ),
                        );
                    } else if !ok {
                        n.note(
                            *at,
                            "The ttp:contentProfiles of the timed text document does not name its IMSC 1.1 profile exactly once, as recommended.".to_string(),
                            format!("ttp:contentProfiles=\"{}\"", clip(value)),
                        );
                    }
                }
            }
        }
        if n.places.total > 0 {
            out.push(Finding {
                rule: &imsc1::ProfileSignalling,
                message: match n.why.as_slice() {
                    [one] => one.clone(),
                    more => format!(
                        "The timed text document does not signal its own profile as IMSC {v} recommends, in {} ways.",
                        more.len()
                    ),
                },
                places: n.places.shown,
                total: n.places.total,
            });
        }
        out
    }
}

/// The problems of the profile signalling, and where each is: one place
/// per element or attribute, the first problem found there (a ttp:profile
/// element that names the other profile is also one IMSC 1.0 recommends
/// against, and is shown once).
#[derive(Default)]
struct Notes {
    why: Vec<String>,
    places: Places,
    seen: BTreeSet<usize>,
}

impl Notes {
    fn note(&mut self, at: usize, why: String, what: String) {
        if !self.why.contains(&why) {
            self.why.push(why);
        }
        if self.seen.insert(at) {
            self.places.add(at, || what);
        }
    }
}

/// `a`, `a and b`, `a, b and c`.
fn join_or(items: &[&str], and: &str) -> String {
    match items {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} {and} {last}", rest.join(", ")),
    }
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

/// The profile a designator names: the IMSC 1.0 designators, and under
/// IMSC 1.1 also its own (an IMSC 1.0 document of a profile conforms to
/// that IMSC 1.1 profile, IMSC 1.1 Annex I.6).
fn designator(value: &str, ed: Imsc1Edition) -> Option<Profile> {
    match (value.trim(), ed) {
        (TEXT_1_0, _) | (TEXT_1_1, Imsc1Edition::V1_1) => Some(Profile::Text),
        (IMAGE_1_0, _) | (IMAGE_1_1, Imsc1Edition::V1_1) => Some(Profile::Image),
        _ => None,
    }
}

/// A TT namespace (TTML and its parameter, styling, metadata, profile,
/// feature and extension namespaces) or an IMSC namespace: the namespace
/// http://www.w3.org/ns/ttml and those below it.
fn tt_namespace(ns: &str) -> bool {
    ns.strip_prefix(TT_NS)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('#') || rest.starts_with('/'))
}

/// The generic family names of TTML1 (§8.3.6); TTML2 (§10.3.15) adds emoji.
fn generic_family(name: &str, ed: Imsc1Edition) -> bool {
    let spec_ed = match ed {
        Imsc1Edition::V1_0 => St2067_2Edition::V2016,
        Imsc1Edition::V1_1 => St2067_2Edition::V2020,
    };
    crate::mxf::ttml::is_generic_family(name, spec_ed)
}

/// The Image Profile features (1.0 §8.4, 1.1 §6) an attribute uses, by
/// the feature definitions of TTML1 Annex D (1.0) and TTML2 Annex E (1.1).
/// A tts:fontSize of two lengths and a tts:textOutline with a blur radius
/// are left to AnamorphicFontSize and BlurredTextOutline under IMSC 1.1,
/// which reports them in both profiles; the tts:extent of a region to
/// ImageProfileRegionExtent. `content` is a body, div, p or span of the
/// TTML namespace.
fn image_features(
    ed: Imsc1Edition,
    span: bool,
    region: bool,
    content: bool,
    a: &Attr,
) -> Vec<&'static str> {
    let v1_1 = ed == Imsc1Edition::V1_1;
    let value = a.value.trim();
    let parts = parts(value);
    let lens: Vec<Option<Length>> = parts.iter().map(|p| Length::parse(p)).collect();
    let mut out: Vec<&'static str> = Vec::new();
    let has = |words: &[&str]| parts.iter().any(|p| words.contains(p));
    match (a.ns, a.local) {
        (TTS_NS, "backgroundColor") if span => out.push("#backgroundColor-inline"),
        (TTS_NS, "visibility") if span => out.push("#visibility-inline"),
        (TTS_NS, "color") => out.push("#color"),
        (TTS_NS, "direction") => {
            out.push("#direction");
            if v1_1 {
                out.push("#bidi");
            }
        }
        (TTS_NS, "unicodeBidi") => {
            out.push("#unicodeBidi");
            if v1_1 {
                out.push("#bidi");
                if value == "isolate" {
                    out.extend(["#unicodeBidi-version-2", "#bidi-version-2"]);
                }
            }
        }
        (TTS_NS, "displayAlign") => {
            out.push("#displayAlign");
            if v1_1 {
                if region {
                    out.push("#displayAlign-region");
                }
                if has(&["before", "center", "after"]) {
                    out.push("#displayAlign-relative");
                }
                if has(&["justify"]) {
                    out.push("#displayAlign-version-2");
                }
            }
        }
        (TTS_NS, "fontFamily") => {
            out.push("#fontFamily");
            let (mut generic, mut named) = (false, false);
            for f in value.split(',').map(str::trim).filter(|f| !f.is_empty()) {
                let quoted = f.starts_with('"') || f.starts_with('\'');
                if !quoted && generic_family(f, ed) {
                    generic = true;
                } else {
                    named = true;
                }
            }
            if generic {
                out.push("#fontFamily-generic");
            }
            if named {
                out.push("#fontFamily-non-generic");
            }
        }
        (TTS_NS, "fontSize") => {
            let anamorphic = matches!(lens.as_slice(), [Some(_), Some(_)]);
            if anamorphic && v1_1 {
                return out;
            }
            out.push("#fontSize");
            out.push(if anamorphic {
                "#fontSize-anamorphic"
            } else {
                "#fontSize-isomorphic"
            });
        }
        (TTS_NS, "fontStyle") => {
            out.push("#fontStyle");
            if value == "italic" {
                out.push("#fontStyle-italic");
            }
            if value == "oblique" {
                out.push("#fontStyle-oblique");
            }
        }
        (TTS_NS, "fontWeight") => {
            out.push("#fontWeight");
            if value == "bold" {
                out.push("#fontWeight-bold");
            }
        }
        (TTS_NS, "lineHeight") => out.push("#lineHeight"),
        (TTS_NS, "padding") => {
            out.push("#padding");
            match parts.len() {
                1 => out.push("#padding-1"),
                2 => out.push("#padding-2"),
                3 => out.push("#padding-3"),
                4 => out.push("#padding-4"),
                _ => {}
            }
            if v1_1 && region {
                out.push("#padding-region");
            }
            // TTML1 applies tts:padding to regions only; on a content
            // element it is #padding-block or #padding-inline, which
            // #padding-version-2 adds (TTML2 E.1.157, E.1.158, E.1.160).
            if v1_1 && content {
                out.push("#padding-version-2");
            }
        }
        (TTS_NS, "textAlign") => {
            out.push("#textAlign");
            if has(&["left", "center", "right"]) {
                out.push("#textAlign-absolute");
            }
            if has(&["start", "center", "end"]) {
                out.push("#textAlign-relative");
            }
            if v1_1 && has(&["justify"]) {
                out.push("#textAlign-version-2");
            }
        }
        (TTS_NS, "textDecoration") => {
            out.push("#textDecoration");
            if has(&["overline", "noOverline"]) {
                out.push("#textDecoration-over");
            }
            if has(&["lineThrough", "noLineThrough"]) {
                out.push("#textDecoration-through");
            }
            if has(&["underline", "noUnderline"]) {
                out.push("#textDecoration-under");
            }
        }
        (TTS_NS, "textOutline") => {
            // [color] thickness [blur]: a second length is the blur radius.
            let blurred = lens.iter().flatten().nth(1).is_some();
            if blurred && v1_1 {
                return out;
            }
            out.push("#textOutline");
            out.push(if blurred {
                "#textOutline-blurred"
            } else {
                "#textOutline-unblurred"
            });
        }
        (TTS_NS, "wrapOption") => out.push("#wrapOption"),
        (TTS_NS, "writingMode") if matches!(value, "tbrl" | "tblr" | "tb") => {
            out.push("#writingMode-vertical")
        }
        (TTS_NS, "position") if v1_1 => out.push("#position"),
        (TTS_NS, "ruby") if v1_1 => out.push("#ruby"),
        (TTS_NS, "rubyAlign") if v1_1 => {
            out.push("#rubyAlign");
            if matches!(
                value,
                "start" | "center" | "end" | "spaceAround" | "spaceBetween"
            ) {
                out.push("#rubyAlign-minimal");
            }
            // withBase is #rubyAlign-withBase, the part of #ruby-full that
            // IMSC 1.1 §6 does not list as partial support (TTML2 E.1.180,
            // E.1.183).
            if value == "withBase" {
                out.push("#ruby-full");
            }
        }
        (TTS_NS, "rubyPosition") if v1_1 => out.push("#rubyPosition"),
        (TTS_NS, "rubyReserve") if v1_1 => out.push("#rubyReserve"),
        (TTS_NS, "shear") if v1_1 => out.push("#shear"),
        (TTS_NS, "textCombine") if v1_1 => out.push("#textCombine"),
        (TTS_NS, "textEmphasis") if v1_1 => {
            out.push("#textEmphasis");
            // No colour and no quoted string: keywords only (TTML2
            // E.1.216, §10.3.12, §10.3.13).
            if !parts.is_empty() && parts.iter().all(|p| EMPHASIS_KEYWORDS.contains(p)) {
                out.push("#textEmphasis-minimal");
            }
        }
        (TTS_NS, "textShadow") if v1_1 => out.push("#textShadow"),
        (ITTS_NS, "fillLineGap") if v1_1 => out.push("#fillLineGap"),
        _ => {}
    }
    let length_attr = (a.ns == TTS_NS && LENGTH_ATTRS.contains(&a.local))
        || (a.ns == EBUTTS_NS && a.local == "linePadding");
    if length_attr && !(region && a.ns == TTS_NS && a.local == "extent") {
        let any = |units: &[&str]| lens.iter().flatten().any(|l| units.contains(&l.unit));
        if any(&["em"]) {
            out.push("#length-em");
        }
        if v1_1 && any(&["rw", "rh"]) {
            out.push("#length-root-container-relative");
        }
    }
    out
}

/// A finding for two attributes that may not both be present: the places
/// of each, at most [`MAX_PLACES`] together.
fn both(rule: &'static Rule<Imsc1Edition>, message: &str, a: Places, b: Places) -> Finding {
    // Some of each: the first of `b` always has room.
    let from_a = a.shown.len().min(MAX_PLACES - b.shown.len().min(2));
    let mut places: Vec<_> = a.shown.into_iter().take(from_a).collect();
    let room = MAX_PLACES - places.len();
    places.extend(b.shown.into_iter().take(room));
    places.sort_by_key(|(at, _)| *at);
    Finding {
        rule,
        message: message.to_string(),
        places,
        total: a.total + b.total,
    }
}

/// The ttp, tts and ebutts style attributes whose values hold lengths.
const LENGTH_ATTRS: &[&str] = &[
    "extent",
    "origin",
    "position",
    "fontSize",
    "lineHeight",
    "padding",
    "textOutline",
    "textShadow",
    "disparity",
    "rubyReserve",
    "letterSpacing",
    "bpd",
    "ipd",
    "border",
    "backgroundExtent",
    "backgroundPosition",
];

const POSITION_KEYWORDS: &[&str] = &["left", "center", "right", "top", "bottom"];

/// The keywords of tts:textEmphasis without a colour or a quoted string:
/// <emphasis-style> and <emphasis-position> (TTML2 §10.3.12, §10.3.13).
const EMPHASIS_KEYWORDS: &[&str] = &[
    "none", "auto", "filled", "open", "circle", "dot", "sesame", "outside", "before", "after",
];

/// A length as written: a number with a unit.
#[derive(Debug, PartialEq)]
struct Length<'a> {
    /// Below zero (a minus sign and a non-zero magnitude).
    negative: bool,
    unit: &'a str,
}

impl<'a> Length<'a> {
    /// `[+-]? (digits [. digits] | . digits) unit`, unit one of px, em, c,
    /// %, rw, rh.
    fn parse(s: &'a str) -> Option<Length<'a>> {
        let (minus, rest) = match s.as_bytes().first()? {
            b'-' => (true, &s[1..]),
            b'+' => (false, &s[1..]),
            _ => (false, s),
        };
        let n = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        let (number, unit) = rest.split_at(n);
        let digits = number.chars().filter(char::is_ascii_digit).count();
        let dots = number.matches('.').count();
        if digits == 0 || dots > 1 || number.ends_with('.') {
            return None;
        }
        if !matches!(unit, "px" | "em" | "c" | "%" | "rw" | "rh") {
            return None;
        }
        let zero = number.chars().all(|c| c == '0' || c == '.');
        Some(Length {
            negative: minus && !zero,
            unit,
        })
    }
}

/// The parts of a style value: split at white space, commas and
/// semicolons outside parentheses.
pub(crate) fn parts(value: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start: Option<usize> = None;
    for (i, c) in value.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        let sep = depth == 0 && (c.is_whitespace() || c == ',' || c == ';');
        match (sep, start) {
            (true, Some(s)) => {
                out.push(&value[s..i]);
                start = None;
            }
            (false, None) => start = Some(i),
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push(&value[s..]);
    }
    out
}

/// The shadows of a tts:textShadow value: its comma-separated parts
/// outside parentheses (none counts as zero).
fn shadows(value: &str) -> usize {
    if value.trim() == "none" {
        return 0;
    }
    let mut depth = 0usize;
    let mut n = 1;
    for c in value.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => n += 1,
            _ => {}
        }
    }
    n
}

/// Whether a tts:fontFamily value has white space next to a separating
/// comma, outside quotes.
pub(crate) fn font_family_spaced(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    let mut quote: Option<char> = None;
    for (i, &c) in chars.iter().enumerate() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == ',' => {
                let before = i > 0 && matches!(chars[i - 1], ' ' | '\t');
                let after = chars.get(i + 1).is_some_and(|n| matches!(n, ' ' | '\t'));
                if before || after {
                    return true;
                }
            }
            None => {}
        }
    }
    false
}

/// Whether a tts:position value uses rh for a horizontal or rw for a
/// vertical component (IMSC 1.1 §7.12.9), by the <position> forms of
/// TTML2 §10.3.33: one component is horizontal; two are horizontal then
/// vertical; with three or four, an offset follows its edge keyword.
fn position_wrong_axis(parts: &[&str], lens: &[Option<Length>]) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum Axis {
        H,
        V,
    }
    let wrong = |l: &Option<Length>, axis: Axis| {
        l.as_ref().is_some_and(|l| {
            (axis == Axis::H && l.unit == "rh") || (axis == Axis::V && l.unit == "rw")
        })
    };
    let edge = |p: &str| match p {
        "left" | "right" => Some(Axis::H),
        "top" | "bottom" => Some(Axis::V),
        _ => None,
    };
    match parts.len() {
        1 => wrong(&lens[0], Axis::H),
        // A horizontal then a vertical offset position; the other two
        // component form holds keywords only.
        2 => wrong(&lens[0], Axis::H) || wrong(&lens[1], Axis::V),
        3 | 4 => (1..parts.len()).any(|i| {
            lens[i].is_some() && edge(parts[i - 1]).is_some_and(|axis| wrong(&lens[i], axis))
        }),
        _ => false,
    }
}

/// `true` or `false`, ignoring white space around it.
fn boolean(value: &str) -> bool {
    matches!(value.trim(), "true" | "false")
}

/// Two runs of digits, separated by white space, neither all zeros.
fn aspect_ratio_ok(value: &str) -> bool {
    let mut it = value.split_whitespace();
    let (Some(n), Some(d), None) = (it.next(), it.next(), it.next()) else {
        return false;
    };
    let ok = |s: &str| s.chars().all(|c| c.is_ascii_digit()) && s.chars().any(|c| c != '0');
    ok(n) && ok(d)
}

/// Four percentages from 0 to 100.
fn active_area_ok(value: &str) -> bool {
    let parts: Vec<&str> = value.split_whitespace().collect();
    parts.len() == 4
        && parts.iter().all(|p| {
            let Some(n) = p.strip_suffix('%') else {
                return false;
            };
            // A minus sign only on zero (-0% is not negative, as for
            // NegativeLength).
            let (minus, n) = match n.strip_prefix('-') {
                Some(rest) => (true, rest),
                None => (false, n.strip_prefix('+').unwrap_or(n)),
            };
            let well_formed = !n.is_empty()
                && n.chars().all(|c| c.is_ascii_digit() || c == '.')
                && n.matches('.').count() <= 1
                && n.chars().any(|c| c.is_ascii_digit())
                && !n.ends_with('.');
            well_formed
                && n.parse::<f64>()
                    .is_ok_and(|v| (0.0..=100.0).contains(&v) && !(minus && v != 0.0))
        })
}

#[derive(Debug, PartialEq)]
enum TimeSyntax {
    Clock,
    Offset,
}

/// Clock time (with colons) or offset time (a number and a metric).
fn time_syntax(value: &str) -> Option<TimeSyntax> {
    let v = value.trim();
    if v.contains(':') {
        return Some(TimeSyntax::Clock);
    }
    let n = v
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(v.len());
    if n == 0 {
        return None;
    }
    matches!(&v[n..], "h" | "m" | "s" | "ms" | "f" | "t").then_some(TimeSyntax::Offset)
}

/// The prefix-free name of an attribute: the usual prefix of its
/// namespace, then the local name.
pub(crate) fn qname(ns: &str, local: &str) -> String {
    let prefix = match ns {
        "" => return local.to_string(),
        TTS_NS => "tts",
        TTP_NS => "ttp",
        ITTS_NS => "itts",
        ITTP_NS => "ittp",
        EBUTTS_NS => "ebutts",
        SMPTE_NS => "smpte",
        "http://www.w3.org/XML/1998/namespace" => "xml",
        _ => "",
    };
    if prefix.is_empty() {
        format!("{{{}}}{local}", clip(ns))
    } else {
        format!("{prefix}:{local}")
    }
}

/// `<region xml:id="r1">`: the element and its id, if any.
pub(crate) fn element_label(ns: &str, local: &str, attrs: &[Attr]) -> String {
    let name = match ns {
        SMPTE_NS => format!("smpte:{local}"),
        _ => local.to_string(),
    };
    match attrs
        .iter()
        .find(|a| a.ns == "http://www.w3.org/XML/1998/namespace" && a.local == "id")
    {
        Some(id) => format!("<{name} xml:id=\"{}\">", clip(id.value)),
        None => format!("<{name}>"),
    }
}

/// At most [`MAX_VALUE_CHARS`] characters of a value.
pub(crate) fn clip(v: &str) -> String {
    let mut out: String = v.chars().take(MAX_VALUE_CHARS).collect();
    if v.chars().nth(MAX_VALUE_CHARS).is_some() {
        out.push('…');
    }
    out
}

/// `line L, column C` (both from 1) of each byte offset in `at`, in one
/// pass over `doc`.
pub fn line_columns(doc: &str, at: &[usize]) -> BTreeMap<usize, String> {
    let mut wanted: Vec<usize> = at.iter().map(|&a| a.min(doc.len())).collect();
    wanted.sort_unstable();
    wanted.dedup();
    let mut out = BTreeMap::new();
    let (mut line, mut col) = (1usize, 1usize);
    let mut next = wanted.into_iter().peekable();
    for (i, c) in doc.char_indices() {
        while next.peek().is_some_and(|&w| w <= i) {
            out.insert(
                next.next().unwrap_or_default(),
                format!("line {line}, column {col}"),
            );
        }
        if next.peek().is_none() {
            break;
        }
        if c == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    for w in next {
        out.insert(w, format!("line {line}, column {col}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_are_parsed_with_sign_and_unit() {
        let l = |s| Length::parse(s);
        assert_eq!(l("10px").map(|l| l.unit), Some("px"));
        assert!(l("-1.5em").is_some_and(|l| l.negative));
        assert!(l("-0%").is_some_and(|l| !l.negative));
        assert!(l("+2c").is_some_and(|l| !l.negative && l.unit == "c"));
        assert!(l(".5rw").is_some());
        for bad in ["px", "1", "1.px", "1..2px", "1pt", "auto", "-", ""] {
            assert!(l(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn values_are_split_outside_parentheses() {
        assert_eq!(
            parts(" rgb(1, 2, 3) 1px,2px;3px "),
            ["rgb(1, 2, 3)", "1px", "2px", "3px"]
        );
        assert_eq!(shadows("1px 1px rgba(0,0,0,1), 2px 2px"), 2);
        assert_eq!(shadows("none"), 0);
    }

    #[test]
    fn extension_values() {
        assert!(aspect_ratio_ok(" 16 9 "));
        for bad in ["16:9", "16", "0 9", "16 00", "1.5 1", "+4 3", "4 3 1", ""] {
            assert!(!aspect_ratio_ok(bad), "{bad}");
        }
        assert!(active_area_ok("0% 50.5% 100% +80%"));
        // -0 is zero, not negative.
        assert!(active_area_ok("-0% -0.0% 100% 100%"));
        for bad in [
            "10% 10% 120% 80%",
            "10% 10% 80%",
            "-5% 0% 10% 10%",
            "-0.1% 0% 10% 10%",
            "--0% 0% 10% 10%",
            "1 2 3 4",
            "a% 1% 1% 1%",
        ] {
            assert!(!active_area_ok(bad), "{bad}");
        }
        assert!(boolean(" true") && !boolean("True") && !boolean("1"));
    }

    #[test]
    fn font_family_white_space_is_found_between_names_only() {
        assert!(font_family_spaced("Arial, sans"));
        assert!(font_family_spaced("Arial ,sans"));
        assert!(!font_family_spaced("Times New Roman,serif"));
        assert!(!font_family_spaced("\"A, B\",serif"));
        assert!(!font_family_spaced(" Arial "));
    }

    #[test]
    fn position_axes() {
        let wrong = |v: &str| {
            let p = parts(v);
            let l: Vec<_> = p.iter().map(|s| Length::parse(s)).collect();
            position_wrong_axis(&p, &l)
        };
        assert!(wrong("10rh"));
        assert!(wrong("10rw 20rw"));
        assert!(!wrong("10rw 20rh"));
        assert!(!wrong("top 10rh") && wrong("10rh top"));
        assert!(wrong("left 10rh top 5rh") && !wrong("left 10rw top 5rh"));
        assert!(wrong("right top 10rw") && !wrong("center top 10rh"));
    }

    #[test]
    fn time_expression_syntax() {
        assert_eq!(time_syntax("00:00:01:12"), Some(TimeSyntax::Clock));
        assert_eq!(time_syntax("12f"), Some(TimeSyntax::Offset));
        assert_eq!(time_syntax("1.5s"), Some(TimeSyntax::Offset));
        assert_eq!(time_syntax("indefinite"), None);
    }

    #[test]
    fn image_profile_features_follow_the_feature_definitions() {
        let f = |ed, span, region, ns, local, value| {
            image_features(ed, span, region, false, &Attr { ns, local, value })
        };
        use Imsc1Edition::{V1_0, V1_1};
        assert_eq!(f(V1_0, false, false, TTS_NS, "color", "red"), ["#color"]);
        assert_eq!(
            f(V1_0, false, false, TTS_NS, "fontSize", "1px 2px"),
            ["#fontSize", "#fontSize-anamorphic"]
        );
        // AnamorphicFontSize and BlurredTextOutline report these in 1.1.
        assert!(f(V1_1, false, false, TTS_NS, "fontSize", "1px 2px").is_empty());
        assert!(f(V1_1, false, false, TTS_NS, "textOutline", "red 1px 1px").is_empty());
        assert_eq!(
            f(
                V1_0,
                false,
                false,
                TTS_NS,
                "fontFamily",
                "\"serif\",Arial,monospace"
            ),
            [
                "#fontFamily",
                "#fontFamily-generic",
                "#fontFamily-non-generic"
            ]
        );
        // Inline areas: on a span only.
        assert!(f(V1_0, false, false, TTS_NS, "backgroundColor", "red").is_empty());
        assert_eq!(
            f(V1_0, true, false, TTS_NS, "visibility", "hidden"),
            ["#visibility-inline"]
        );
        // Horizontal writing modes are permitted.
        assert!(f(V1_1, false, false, TTS_NS, "writingMode", "lrtb").is_empty());
        assert_eq!(
            f(V1_1, false, false, TTS_NS, "writingMode", "tbrl"),
            ["#writingMode-vertical"]
        );
        // Units: em in both editions, rw and rh in 1.1, not in a region's
        // extent (ImageProfileRegionExtent).
        assert_eq!(
            f(V1_0, false, false, TTS_NS, "origin", "1em 1em"),
            ["#length-em"]
        );
        assert_eq!(
            f(V1_1, false, false, TTS_NS, "origin", "1rw 1rh"),
            ["#length-root-container-relative"]
        );
        assert!(f(V1_1, false, true, TTS_NS, "extent", "1em 1rh").is_empty());
        // TTML2 vocabulary only under 1.1.
        assert!(f(V1_0, false, false, TTS_NS, "textShadow", "1px 1px").is_empty());
        assert_eq!(
            f(V1_1, false, false, TTS_NS, "direction", "rtl"),
            ["#direction", "#bidi"]
        );
        // The TTML2 features that extend others.
        assert_eq!(
            f(V1_1, false, false, TTS_NS, "rubyAlign", "withBase"),
            ["#rubyAlign", "#ruby-full"]
        );
        assert_eq!(
            f(V1_1, false, false, TTS_NS, "textEmphasis", "open dot after"),
            ["#textEmphasis", "#textEmphasis-minimal"]
        );
        assert_eq!(
            f(V1_1, false, false, TTS_NS, "textEmphasis", "\"*\" red"),
            ["#textEmphasis"]
        );
        let padding = |content| {
            image_features(
                V1_1,
                false,
                false,
                content,
                &Attr {
                    ns: TTS_NS,
                    local: "padding",
                    value: "1px",
                },
            )
        };
        assert!(padding(true).contains(&"#padding-version-2"));
        assert!(!padding(false).contains(&"#padding-version-2"));
    }

    #[test]
    fn designators_of_each_edition() {
        use Imsc1Edition::{V1_0, V1_1};
        assert_eq!(designator(TEXT_1_0, V1_0), Some(Profile::Text));
        assert_eq!(designator(IMAGE_1_1, V1_0), None);
        assert_eq!(
            designator(" http://www.w3.org/ns/ttml/profile/imsc1.1/image ", V1_1),
            Some(Profile::Image)
        );
        assert_eq!(designator(TEXT_1_0, V1_1), Some(Profile::Text));
        assert!(tt_namespace(ITTM_NS) && tt_namespace(TTS_NS) && tt_namespace(TT_NS));
        assert!(!tt_namespace("http://www.w3.org/ns/ttmlx") && !tt_namespace(EBUTTM_NS));
        assert_eq!(join_or(&["a", "b", "c"], "and"), "a, b and c");
    }

    /// Run a scan over a tt element with these attributes, then the
    /// elements of `children` (namespace, local name, use or text).
    fn signalling(
        ed: Imsc1Edition,
        profile: Profile,
        tt_attrs: &[(&str, &str, &str)],
        children: &[(&str, &str, &str)],
    ) -> Vec<Finding> {
        let mut scan = Scan::new(ed, Some(profile));
        let attrs: Vec<Attr> = tt_attrs
            .iter()
            .map(|&(ns, local, value)| Attr { ns, local, value })
            .collect();
        scan.start(0, TT_NS, "tt", &attrs, false);
        for (i, &(ns, local, value)) in children.iter().enumerate() {
            let at = 10 * (i + 1);
            if ns == TTP_NS {
                let a = [Attr {
                    ns: "",
                    local: "use",
                    value,
                }];
                scan.start(at, ns, local, &a, true);
            } else {
                scan.start(at, ns, local, &[], false);
                scan.chars(value);
                scan.end();
            }
        }
        scan.end();
        scan.finish("")
    }

    fn rules(findings: &[Finding]) -> Vec<&'static str> {
        findings.iter().map(|f| f.rule.name).collect()
    }

    #[test]
    fn content_profiles_in_the_all_form() {
        use Imsc1Edition::V1_1;
        for value in [
            TEXT_1_1,
            " all(http://www.w3.org/ns/ttml/profile/imsc1.1/text) ",
            "all( http://www.w3.org/ns/ttml/profile/imsc1.1/text urn:x )",
        ] {
            let found = signalling(
                V1_1,
                Profile::Text,
                &[(TTP_NS, "contentProfiles", value)],
                &[],
            );
            assert!(found.is_empty(), "{value}: {:?}", rules(&found));
        }
        let found = signalling(
            V1_1,
            Profile::Text,
            &[(
                TTP_NS,
                "contentProfiles",
                "all(http://www.w3.org/ns/ttml/profile/imsc1.1/image)",
            )],
            &[],
        );
        assert_eq!(rules(&found), ["ProfileSignalling"]);
    }

    #[test]
    fn imsc_1_1_signalling_reads_content_profiles_only() {
        use Imsc1Edition::V1_1;
        let found = signalling(
            V1_1,
            Profile::Text,
            &[(TTP_NS, "profile", IMAGE_1_0)],
            &[
                (TTP_NS, "profile", IMAGE_1_1),
                (EBUTTM_NS, "conformsToStandard", IMAGE_1_1),
            ],
        );
        assert!(found.is_empty(), "{:?}", rules(&found));
    }

    #[test]
    fn a_profile_element_is_one_place() {
        use Imsc1Edition::V1_0;
        let found = signalling(
            V1_0,
            Profile::Text,
            &[(TTP_NS, "profile", TEXT_1_0)],
            &[(TTP_NS, "profile", IMAGE_1_0)],
        );
        let f = found
            .iter()
            .find(|f| f.rule.name == "ProfileSignalling")
            .unwrap();
        assert_eq!(f.total, 1);
        assert_eq!(f.places.len(), 1);
    }

    #[test]
    fn both_profiles_past_the_kept_elements() {
        use Imsc1Edition::V1_0;
        let mut children = vec![(EBUTTM_NS, "conformsToStandard", "urn:x"); MAX_CONFORMS + 3];
        children.push((TTP_NS, "profile", TEXT_1_0));
        // White space past the characters kept does not hide the value.
        let padded = format!("{}{IMAGE_1_0}", " ".repeat(MAX_CONFORMS_CHARS + 10));
        children.push((EBUTTM_NS, "conformsToStandard", &padded));
        let found = signalling(
            V1_0,
            Profile::Text,
            &[(TTP_NS, "profile", TEXT_1_0)],
            &children,
        );
        assert!(
            rules(&found).contains(&"ProfileSignalBothProfiles"),
            "{:?}",
            rules(&found)
        );
        // Not under 1.1.
        let found = signalling(
            Imsc1Edition::V1_1,
            Profile::Text,
            &[],
            &[
                (TTP_NS, "profile", TEXT_1_0),
                (TTP_NS, "profile", IMAGE_1_0),
            ],
        );
        assert!(found.is_empty(), "{:?}", rules(&found));
    }

    #[test]
    fn places_are_counted_past_the_limit() {
        let mut p = Places::default();
        for i in 0..12 {
            p.add(i, || i.to_string());
        }
        assert_eq!((p.shown.len(), p.total), (MAX_PLACES, 12));
    }

    #[test]
    fn line_columns_in_one_pass() {
        let m = line_columns("ab\ncd\né\n", &[0, 4, 6, 99]);
        assert_eq!(m[&0], "line 1, column 1");
        assert_eq!(m[&4], "line 2, column 2");
        assert_eq!(m[&6], "line 3, column 1");
        assert!(m.contains_key(&9));
    }
}
