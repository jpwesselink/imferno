//! IMSC attribute and vocabulary checks on a timed text document (IMSC 1.0
//! under ST 2067-2:2016, IMSC 1.1 under :2020): the values of the IMSC
//! extension attributes, the units and limits of lengths, the extent of
//! regions, the image vocabulary each profile leaves out, and which content
//! is timed. See the rules of [`crate::catalogue::imsc1`] for what each
//! reads.
//!
//! [`Scan`] is fed the elements of the document as the XML reader meets
//! them (start, text, end); it keeps at most [`MAX_PLACES`] places per rule
//! and a count, so its memory does not grow with the findings, only with
//! the nesting depth the reader already tracks.

use std::collections::BTreeMap;

use crate::catalogue::imsc1::{self, Imsc1Edition};
use crate::catalogue::st2067_2::St2067_2Edition;
use crate::diagnostics::rule::Rule;
use crate::mxf::audio_mca::extract_field;

const TT_NS: &str = "http://www.w3.org/ns/ttml";
const TTS_NS: &str = "http://www.w3.org/ns/ttml#styling";
const TTP_NS: &str = "http://www.w3.org/ns/ttml#parameter";
/// IMSC 1.0 §6.3, IMSC 1.1 §7.3.
const ITTS_NS: &str = "http://www.w3.org/ns/ttml/profile/imsc1#styling";
const ITTP_NS: &str = "http://www.w3.org/ns/ttml/profile/imsc1#parameter";
const EBUTTS_NS: &str = "urn:ebu:tt:style";
/// The SMPTE-TT Extension namespace as IMSC 1.0 §6.3 and IMSC 1.1 §7.3
/// name it, and ST 2052-1:2010 Table 3 defines it.
const SMPTE_NS: &str = "http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt";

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
    ImageRegionExtent,
    TextImage,
    Anamorphic,
    Blurred,
    NestedDiv,
    BackgroundImageHv,
    SmpteImage,
    NotTimed,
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
            Kind::ImageRegionExtent => &imsc1::ImageProfileRegionExtent,
            Kind::TextImage => &imsc1::TextProfileImage,
            Kind::Anamorphic => &imsc1::AnamorphicFontSize,
            Kind::Blurred => &imsc1::BlurredTextOutline,
            Kind::NestedDiv => &imsc1::ImageProfileNestedDiv,
            Kind::BackgroundImageHv => &imsc1::BackgroundImageHorizontalVertical,
            Kind::SmpteImage => &imsc1::SmpteImageElement,
            Kind::NotTimed => &imsc1::ContentNotTimed,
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
struct Places {
    shown: Vec<(usize, String)>,
    total: usize,
}

impl Places {
    fn add(&mut self, at: usize, what: impl FnOnce() -> String) {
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
}

/// A finding of the scan: the rule, its message and the places.
#[derive(Debug)]
pub struct Finding {
    pub rule: &'static Rule<Imsc1Edition>,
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
}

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
        }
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
        let tt = ns == TT_NS;
        let root = self.stack.is_empty();
        let label = || element_label(ns, local, attrs);
        let parent = self.stack.last();
        let (mut begin, mut end, mut dur) =
            parent.map(|p| (p.begin, p.end, p.dur)).unwrap_or_default();
        let parent_in_div = parent.is_some_and(|p| p.in_div);
        let mut background_image = false;
        let mut extent: Option<&str> = None;

        for a in attrs {
            let shown = || format!("{} {}=\"{}\"", label(), qname(a.ns, a.local), clip(a.value));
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

        if tt && local == "region" {
            self.region(at, extent, &label);
        }
        if ns == SMPTE_NS && local == "image" {
            if self.text_profile() {
                self.add(Kind::TextImage, at, label);
            } else if self.image_profile() {
                self.add(Kind::SmpteImage, at, label);
            }
        } else if tt && local == "image" && !self.v1_0() && self.text_profile() {
            self.add(Kind::TextImage, at, label);
        }
        let is_div = tt && local == "div";
        if is_div && parent_in_div && self.image_profile() {
            self.add(Kind::NestedDiv, at, label);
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

    /// The current element ends.
    pub fn end(&mut self) {
        self.stack.pop();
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

    /// The findings, in a fixed order.
    pub fn finish(mut self) -> Vec<Finding> {
        let ed = self.ed;
        let mut out = Vec::new();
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
        for (kind, places) in std::mem::take(&mut self.found) {
            out.push(Finding {
                rule: kind.rule(),
                message: kind.message(ed),
                places: places.shown,
                total: places.total,
            });
        }
        out
    }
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
fn parts(value: &str) -> Vec<&str> {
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
fn qname(ns: &str, local: &str) -> String {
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
fn element_label(ns: &str, local: &str, attrs: &[Attr]) -> String {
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
fn clip(v: &str) -> String {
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
