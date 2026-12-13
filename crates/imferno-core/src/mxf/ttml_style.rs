//! Computed style values and region geometry of a timed text document, for
//! the IMSC rules that need them: IMSC 1.0 (under ST 2067-2:2016) with the
//! style resolution of TTML1 §8.4, IMSC 1.1 (under :2020) with that of
//! TTML2 §10.4.
//!
//! [`Layout`] is fed the elements of the document as the XML reader meets
//! them, by [`crate::mxf::ttml_imsc::Scan`]. It keeps the style elements of
//! `head/styling` (by xml:id), the `initial` elements (IMSC 1.1), the
//! regions of `head/layout` with their nested style elements, and the root
//! container (`tt` tts:extent and ttp:cellResolution). TTML puts head before
//! body, so when body starts every style and region is known: the specified
//! style set of an element (referential styling through `style`, chained
//! through the styles it references, nested styling for a region, then
//! inline styling) is worked out as the element starts, and its computed
//! values from those of its parent, or for body from those of the region
//! the content is flowed into (region style inheritance), whose own come
//! from its specified style set and the initial values.
//!
//! Only the properties the rules need are resolved: tts:fontSize,
//! tts:lineHeight, tts:textOutline, tts:rubyAlign and tts:ruby, and for
//! regions and images tts:extent, tts:origin and tts:position. Lengths are
//! kept as a sum of pixels, root container widths and root container
//! heights ([`Lin`]); with a tts:extent on tt the two collapse into pixels,
//! without one a comparison is made only when it holds for any size of the
//! root container (and any size of a pixel).
//!
//! Memory and time are bounded: at most [`MAX_STYLES`] style elements and
//! [`MAX_REGIONS`] regions are kept, a `style` attribute is followed for at
//! most [`MAX_REFS`] references and a chain of style references to a depth
//! of [`MAX_CHAIN`] (a loop is not followed), each value is kept to
//! [`MAX_VALUE_CHARS`] characters, and at most [`MAX_STEPS`] computed style
//! sets are worked out in all. An element whose styles cannot be resolved
//! within these bounds is not checked.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use crate::catalogue::imsc1::{self, Imsc1Edition};
use crate::diagnostics::rule::Rule;
use crate::mxf::ttml_imsc::{
    clip, element_label, parts, Attr, Finding, Places, Profile, SMPTE_NS, TTP_NS, TTS_NS, TT_NS,
    XML_NS,
};

/// Most style elements kept; a reference to a style past them is not
/// resolved, and the element that makes it is not checked.
pub const MAX_STYLES: usize = 4096;
/// Most regions kept.
pub const MAX_REGIONS: usize = 1024;
/// Most references of one `style` attribute followed.
pub const MAX_REFS: usize = 64;
/// Most nested style elements of one region kept.
const MAX_NESTED: usize = 64;
/// Deepest chain of style references followed.
pub const MAX_CHAIN: usize = 64;
/// Longest value of a style attribute kept, in bytes.
pub const MAX_VALUE_CHARS: usize = 256;
/// Most computed style sets worked out for one document.
pub const MAX_STEPS: usize = 1 << 22;
/// Computed style sets kept per element (one per region it is resolved for).
const MAX_CACHE: usize = 4;
/// Most image sizes kept for the checks of the image resources.
pub const MAX_IMAGES: usize = 4096;
/// Most content elements whose font size, background colour, characters
/// and image are kept for the Hypothetical Render Model.
pub const MAX_HRM_ELEMENTS: usize = 1 << 18;
/// Most characters of text kept for the Hypothetical Render Model.
pub const MAX_HRM_CHARS: usize = 1 << 22;

/// The style properties resolved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum P {
    FontSize,
    LineHeight,
    TextOutline,
    RubyAlign,
    Ruby,
    Extent,
    Origin,
    Position,
    Display,
    Visibility,
    Opacity,
    ShowBackground,
    BackgroundColor,
}

const NAMES: [(&str, P); 13] = [
    ("fontSize", P::FontSize),
    ("lineHeight", P::LineHeight),
    ("textOutline", P::TextOutline),
    ("rubyAlign", P::RubyAlign),
    ("ruby", P::Ruby),
    ("extent", P::Extent),
    ("origin", P::Origin),
    ("position", P::Position),
    ("display", P::Display),
    ("visibility", P::Visibility),
    ("opacity", P::Opacity),
    ("showBackground", P::ShowBackground),
    ("backgroundColor", P::BackgroundColor),
];

/// A style set: the value as written (trimmed) of each property it holds.
#[derive(Clone, Default, Debug)]
struct Props([Option<Arc<str>>; 13]);

impl Props {
    fn get(&self, p: P) -> Option<&str> {
        self.0[p as usize].as_deref()
    }

    /// Style set merging (TTML1 §8.4.4.1, TTML2 §10.4.4.1): each property
    /// of `o` replaces the one of `self`.
    fn merge(&mut self, o: &Props) {
        for (a, b) in self.0.iter_mut().zip(&o.0) {
            if b.is_some() {
                a.clone_from(b);
            }
        }
    }

    /// The properties an element specifies by inline styling.
    fn inline(attrs: &[Attr]) -> Props {
        let mut out = Props::default();
        for a in attrs.iter().filter(|a| a.ns == TTS_NS) {
            if let Some((_, p)) = NAMES.iter().find(|(n, _)| *n == a.local) {
                let v = a.value.trim();
                // A value too long to be one is kept as one that does not
                // parse.
                let v = if v.len() > MAX_VALUE_CHARS {
                    "\u{fffd}"
                } else {
                    v
                };
                out.0[*p as usize] = Some(Arc::from(v));
            }
        }
        out
    }
}

/// A style element nested in a region, as [`Layout::styled_extent`] reads
/// it: the styles it references, and its own tts:extent.
pub(crate) type NestedStyle = (Vec<Box<str>>, Option<Box<str>>);

/// What [`Layout::styled_extent`] finds for a region with no tts:extent of
/// its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StyledExtent {
    /// The extent, and whether it comes from an initial element (no
    /// referenced or nested style gives one).
    Found { value: String, initial: bool },
    /// No style and no initial element gives one.
    None,
    /// Not known: a style could not be resolved or was not kept.
    Unknown,
}

/// The references of the `style` attribute (in no namespace), and whether
/// all of them are kept.
pub(crate) fn style_refs(attrs: &[Attr]) -> (Vec<Box<str>>, bool) {
    match attrs.iter().find(|a| a.ns.is_empty() && a.local == "style") {
        None => (Vec::new(), true),
        Some(a) => {
            let all: Vec<&str> = a.value.split_whitespace().collect();
            let kept = all.iter().take(MAX_REFS).map(|r| Box::from(*r)).collect();
            (kept, all.len() <= MAX_REFS)
        }
    }
}

fn attr<'a>(attrs: &'a [Attr], ns: &str, local: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|a| a.ns == ns && a.local == local)
        .map(|a| a.value.trim())
}

/// A length as a sum of pixels (`px`), root container widths (`w`) and
/// root container heights (`h`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Lin {
    px: f64,
    w: f64,
    h: f64,
}

impl Lin {
    const ZERO: Lin = Lin {
        px: 0.0,
        w: 0.0,
        h: 0.0,
    };

    fn px(v: f64) -> Lin {
        Lin { px: v, ..Lin::ZERO }
    }

    fn w(v: f64) -> Lin {
        Lin { w: v, ..Lin::ZERO }
    }

    fn h(v: f64) -> Lin {
        Lin { h: v, ..Lin::ZERO }
    }

    fn plus(self, o: Lin) -> Lin {
        Lin {
            px: self.px + o.px,
            w: self.w + o.w,
            h: self.h + o.h,
        }
    }

    fn minus(self, o: Lin) -> Lin {
        self.plus(o.times(-1.0))
    }

    fn times(self, k: f64) -> Lin {
        Lin {
            px: self.px * k,
            w: self.w * k,
            h: self.h * k,
        }
    }
}

/// A number with a unit: `[+-]? (digits [. digits] | . digits) unit`.
fn num_unit(s: &str) -> Option<(f64, &str)> {
    let (neg, rest) = match s.as_bytes().first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    let n = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    let (num, unit) = rest.split_at(n);
    if num.matches('.').count() > 1
        || num.ends_with('.')
        || !num.chars().any(|c| c.is_ascii_digit())
    {
        return None;
    }
    if !matches!(unit, "px" | "em" | "c" | "%" | "rw" | "rh") {
        return None;
    }
    let v: f64 = num.parse().ok()?;
    v.is_finite().then_some((if neg { -v } else { v }, unit))
}

/// A number as written in a finding: whole, or with up to two decimals.
fn num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round())
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// The root container: its size in pixels when tt has a tts:extent in px,
/// and the cell resolution.
#[derive(Debug, Clone, Copy)]
struct Root {
    size: Option<(f64, f64)>,
    cols: f64,
    rows: f64,
}

impl Root {
    fn collapse(&self, l: Lin) -> Lin {
        match self.size {
            Some((w, h)) => Lin::px(l.px + l.w * w + l.h * h),
            None => l,
        }
    }

    /// `a` is greater than `b` for any size of a root container whose size
    /// is not known (and of a pixel): every term of `a - b` is at least
    /// zero and one is above.
    fn exceeds(&self, a: Lin, b: Lin) -> bool {
        let (a, b) = (self.collapse(a), self.collapse(b));
        let d = a.minus(b);
        let tol = |x: f64, y: f64| 1e-6 * (1.0 + x.abs().max(y.abs()));
        let terms = [
            (d.px, tol(a.px, b.px)),
            (d.w, tol(a.w, b.w)),
            (d.h, tol(a.h, b.h)),
        ];
        terms.iter().all(|(v, t)| *v >= -t) && terms.iter().any(|(v, t)| *v > *t)
    }

    /// The width and height of a cell (TTML1 §6.2.1, TTML2 §7.2.1).
    fn cell(&self) -> [Lin; 2] {
        [Lin::w(1.0 / self.cols), Lin::h(1.0 / self.rows)]
    }

    /// A length in a finding: pixels, or a share of the root container.
    fn show(&self, l: Lin) -> String {
        let l = self.collapse(l);
        let mut out = Vec::new();
        if l.px != 0.0 {
            out.push(format!("{}px", num(l.px)));
        }
        if l.w != 0.0 {
            out.push(format!("{}% of the root container width", num(l.w * 100.0)));
        }
        if l.h != 0.0 {
            out.push(format!(
                "{}% of the root container height",
                num(l.h * 100.0)
            ));
        }
        if out.is_empty() {
            "0px".to_string()
        } else {
            out.join(" + ")
        }
    }

    /// The pixel size of a length, when it is known.
    fn pixels(&self, l: Lin) -> Option<f64> {
        let l = self.collapse(l);
        (l.w == 0.0 && l.h == 0.0 && l.px.is_finite()).then_some(l.px)
    }
}

/// Where the content of an element is flowed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ctx {
    /// The default region: the document has no regions.
    Default,
    /// The region it or an ancestor names.
    Region(usize),
    /// No region yet: neither it nor an ancestor names one, and the
    /// document has regions.
    Unassigned,
    /// It names another region than an ancestor does, so it is flowed into
    /// none.
    Pruned,
    /// It or an ancestor names no region the document has.
    Unknown,
}

impl Ctx {
    fn presented(self) -> bool {
        matches!(self, Ctx::Default | Ctx::Region(_))
    }
}

/// The computed tts:lineHeight, as far as the rules need it: specified
/// (by the element, an ancestor or its region), or the initial value, and
/// whether it is normal.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Lh {
    Specified { normal: bool },
    Initial { normal: bool },
    Unknown,
}

/// The computed thickness of tts:textOutline.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Outline {
    None,
    Thick(Lin),
    Unknown,
}

/// The computed tts:rubyAlign: center or spaceAround, another value, or
/// one that is not read.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Align {
    Ok,
    Bad(&'static str),
    Unknown,
}

fn align(v: &str) -> Align {
    match v {
        "center" | "spaceAround" => Align::Ok,
        "start" => Align::Bad("start"),
        "end" => Align::Bad("end"),
        "spaceBetween" => Align::Bad("spaceBetween"),
        "withBase" => Align::Bad("withBase"),
        _ => Align::Unknown,
    }
}

/// The computed values of an element.
#[derive(Clone, Copy, Debug)]
struct Computed {
    /// Width and height of the font size; `None` when not known.
    fs: Option<[Lin; 2]>,
    lh: Lh,
    outline: Outline,
    align: Align,
    /// The font size of the nearest ruby container (IMSC 1.1).
    ruby_fs: Option<[Lin; 2]>,
}

impl Computed {
    const UNKNOWN: Computed = Computed {
        fs: None,
        lh: Lh::Unknown,
        outline: Outline::Unknown,
        align: Align::Unknown,
        ruby_fs: None,
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CEl {
    Body,
    Div,
    P,
    Span,
    Br,
    Image,
}

/// An open content element.
#[derive(Debug)]
struct CFrame {
    el: CEl,
    /// Byte offset of the start tag.
    at: usize,
    /// Its specified style set without inheritance; `None` when it could
    /// not be resolved.
    own: Option<Props>,
    ctx: Ctx,
    cache: Vec<(Ctx, Computed)>,
}

/// What an open element is, for the elements the layout reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Open {
    Root,
    Head,
    Styling,
    Layout,
    Region(Option<usize>),
    Content,
    Other,
}

#[derive(Debug)]
struct StyleDef {
    props: Props,
    refs: Vec<Box<str>>,
    complete: bool,
}

#[derive(Debug)]
struct RegionDef {
    at: usize,
    label: String,
    inline: Props,
    refs: Vec<Box<str>>,
    /// The references and inline styles of each nested style element.
    nested: Vec<(Vec<Box<str>>, Props)>,
    complete: bool,
    /// A set or animate child, or (IMSC 1.1) an animate or condition
    /// attribute: what it styles or whether it counts may change in time.
    varies: bool,
}

/// What a style reference gives.
#[derive(Clone, Debug)]
enum Lookup {
    Found(Box<Props>),
    Missing,
    /// A loop, a chain too deep, or a style past the ones kept.
    Incomplete,
}

/// An image the document shows, and the size in pixels it should have.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageSize {
    /// The URI as written in smpte:backgroundImage or src.
    pub uri: String,
    /// An image element (IMSC 1.1 §9.4.4), or else smpte:backgroundImage.
    pub element: bool,
    pub width: f64,
    pub height: f64,
    /// Byte offset of the element.
    pub at: usize,
    /// The element and where the size comes from.
    pub what: String,
}

/// What each finding is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Outside,
    LineHeightNormal,
    ParagraphLineHeight,
    Outline,
    RubyAlign,
    ImageExtent,
}

impl Kind {
    fn rule(self) -> &'static Rule<Imsc1Edition> {
        match self {
            Kind::Outside => &imsc1::RegionOutsideRootContainer,
            Kind::LineHeightNormal => &imsc1::LineHeightNormal,
            Kind::ParagraphLineHeight => &imsc1::ParagraphLineHeight,
            Kind::Outline => &imsc1::TextOutlineTooThick,
            Kind::RubyAlign => &imsc1::RubyAlignValue,
            Kind::ImageExtent => &imsc1::ImageElementExtent,
        }
    }

    fn message(self, ed: Imsc1Edition) -> String {
        let v = match ed {
            Imsc1Edition::V1_0 => "1.0",
            Imsc1Edition::V1_1 => "1.1",
        };
        match self {
            Kind::Outside => format!("A region of the timed text document reaches outside the root container, which IMSC {v} does not allow."),
            Kind::LineHeightNormal => "The timed text document sets tts:lineHeight to normal, which the IMSC 1.0 Text Profile recommends against.".to_string(),
            Kind::ParagraphLineHeight => match ed {
                Imsc1Edition::V1_0 => "Some paragraphs of the timed text document have no tts:lineHeight set; the IMSC 1.0 Text Profile recommends one.".to_string(),
                Imsc1Edition::V1_1 => "Some paragraphs of the timed text document have a line height of normal; the IMSC 1.1 Text Profile recommends another.".to_string(),
            },
            Kind::Outline => format!("A span of the timed text document has a text outline thicker than 10% of its font size, which IMSC {v} does not allow."),
            Kind::RubyAlign => "Ruby in the timed text document is aligned other than center or spaceAround, which IMSC 1.1 does not allow.".to_string(),
            Kind::ImageExtent => "An image element of the timed text document has no tts:extent or not that of its region, which IMSC 1.1 requires.".to_string(),
        }
    }
}

/// When an active region is a presented region (IMSC 1.0 §6.8.1, IMSC 1.1
/// §7.12.1.1), from the computed values of the region.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Show {
    /// tts:display none, tts:visibility hidden or tts:opacity 0: never.
    Never,
    /// Not known: a value that is not read, styles that could not be
    /// resolved, or styles that may change in time.
    Unknown,
    /// When content is selected into it.
    WithContent,
    /// Always: tts:showBackground always with a background colour that
    /// is not transparent.
    Always,
}

/// A region of head/layout as the intermediate synchronic documents need
/// it.
#[derive(Debug, Clone)]
pub(crate) struct IsdRegion {
    pub(crate) at: usize,
    pub(crate) label: String,
    /// x, y, width and height; `None` when not read.
    rect: Option<[Lin; 4]>,
    /// Width and height; `None` when not read.
    ext: Option<[Lin; 2]>,
    pub(crate) show: Show,
    /// tts:backgroundColor is specified on the region element (its own
    /// attribute, a style it references or a nested style).
    pub(crate) bg: bool,
}

/// What the Hypothetical Render Model reads of a content element.
#[derive(Debug, Clone, Default)]
pub(crate) struct HrmEl {
    /// The computed font size; `None` when not known.
    fs: Option<[Lin; 2]>,
    /// tts:backgroundColor is specified on it (its own attribute or a
    /// style it references).
    pub(crate) bg: bool,
    /// The characters of the text directly in it, white space left out.
    pub(crate) chars: Vec<char>,
    /// The image it shows: the smpte:backgroundImage of a div, the src of
    /// an image element.
    pub(crate) image: Option<String>,
}

/// A computed font size as a glyph of the Hypothetical Render Model tells
/// it apart: each part of each length, on a grid of 10^-12.
pub(crate) type FontKey = [i64; 6];

/// The regions of a document for the intermediate synchronic documents.
#[derive(Debug, Clone)]
pub(crate) struct IsdLayout {
    /// The regions of head/layout, in document order.
    pub(crate) regions: Vec<IsdRegion>,
    /// The first region with each xml:id.
    pub(crate) ids: HashMap<Box<str>, usize>,
    /// The default region, for a document without regions.
    pub(crate) default_show: Show,
    root: Root,
    /// What the Hypothetical Render Model reads of each content element,
    /// by the byte offset of its start tag; `None` when elements were
    /// left out past [`MAX_HRM_ELEMENTS`] or characters past
    /// [`MAX_HRM_CHARS`].
    pub(crate) hrm: Option<HashMap<usize, HrmEl>>,
}

impl IsdLayout {
    /// Regions `a` and `b` share an area (not only an edge), for any size
    /// of a root container whose size is not known.
    pub(crate) fn overlap(&self, a: usize, b: usize) -> bool {
        let (Some(Some(ra)), Some(Some(rb))) = (
            self.regions.get(a).map(|r| r.rect),
            self.regions.get(b).map(|r| r.rect),
        ) else {
            return false;
        };
        let r = self.root;
        (0..2).all(|k| {
            let (pa, ea, pb, eb) = (ra[k], ra[k + 2], rb[k], rb[k + 2]);
            r.exceeds(ea, Lin::ZERO)
                && r.exceeds(eb, Lin::ZERO)
                && r.exceeds(pa.plus(ea), pb)
                && r.exceeds(pb.plus(eb), pa)
        })
    }

    /// The share of the root container a length across (`axis` 0) or down
    /// (1) is, as far as it is known; a part that cannot be put in that
    /// share (pixels or the other axis, without tts:extent on tt) counts
    /// as 0, so the share is never more than it is.
    fn share(&self, l: Lin, axis: usize) -> f64 {
        let l = self.root.collapse(l);
        let v = match (self.root.size, axis) {
            (Some((w, _)), 0) => l.px / w,
            (Some((_, h)), _) => l.px / h,
            (None, 0) => l.w,
            (None, _) => l.h,
        };
        if v.is_finite() {
            v.max(0.0)
        } else {
            0.0
        }
    }

    /// NSIZE of region `i` (IMSC 1.0 §9.3, 1.1 §10.3): its area as a share
    /// of that of the root container, at least; `None` is the default
    /// region, the root container itself.
    pub(crate) fn region_area(&self, i: Option<usize>) -> f64 {
        let Some(i) = i else {
            return 1.0;
        };
        match self.regions.get(i).and_then(|r| r.ext) {
            Some([w, h]) => self.share(w, 0) * self.share(h, 1),
            None => 0.0,
        }
    }

    /// NRGA of a glyph of font size `fs` (IMSC 1.0 §9.5, 1.1 §10.5): the
    /// square of its font size as a share of the root container height,
    /// at least. A font size of two lengths counts by the smaller.
    pub(crate) fn glyph_area(&self, fs: [Lin; 2]) -> f64 {
        let s = self.share(fs[0], 1).min(self.share(fs[1], 1));
        s * s
    }

    /// The size in pixels at which an image of `w` by `h` pixels counts in
    /// region `i` (`None`: the default region, the root container): per
    /// axis the smaller of the image's size and the region's, when
    /// tts:extent on tt gives the region's size in pixels; else the
    /// image's own size. An image larger than its region is clipped to
    /// it, so this is never more than the image's own size.
    pub(crate) fn image_extent(&self, i: Option<usize>, w: u32, h: u32) -> (f64, f64) {
        let (w, h) = (f64::from(w), f64::from(h));
        let Some((rw, rh)) = self.root.size else {
            return (w, h);
        };
        let region = match i {
            None => Some((rw, rh)),
            Some(i) => self
                .regions
                .get(i)
                .and_then(|r| r.ext)
                .map(|[a, b]| (self.share(a, 0) * rw, self.share(b, 1) * rh)),
        };
        match region {
            Some((a, b)) if a.is_finite() && b.is_finite() => (w.min(a), h.min(b)),
            _ => (w, h),
        }
    }

    /// NRGA of an image of `w` by `h` pixels (IMSC 1.0 §9.4, 1.1 §10.4):
    /// its area as a share of that of the root container, when tts:extent
    /// on tt gives that in pixels; else 0 (and 0 for a result that is not
    /// finite).
    pub(crate) fn image_area(&self, w: f64, h: f64) -> f64 {
        let v = match self.root.size {
            Some((rw, rh)) => (w * h) / (rw * rh),
            None => 0.0,
        };
        if v.is_finite() {
            v.max(0.0)
        } else {
            0.0
        }
    }

    /// The computed font size of a content element for the Hypothetical
    /// Render Model, and how its glyphs tell it apart.
    pub(crate) fn font(&self, el: &HrmEl) -> Option<([Lin; 2], FontKey)> {
        let fs = el.fs?;
        let q = |v: f64| (v * 1e12).round() as i64;
        let [a, b] = fs.map(|l| self.root.collapse(l));
        Some((fs, [q(a.px), q(a.w), q(a.h), q(b.px), q(b.w), q(b.h)]))
    }

    /// x, y, width and height of region `i`, in pixels when tts:extent on
    /// tt gives the size of the root container, else in percent of it;
    /// `None` when not read or (without that size) given in part in
    /// pixels or in the other axis.
    pub(crate) fn rect_of(&self, i: usize) -> Option<([f64; 4], &'static str)> {
        let rect = self.regions.get(i)?.rect?;
        let r = self.root;
        if r.size.is_some() {
            let mut out = [0.0; 4];
            for (o, l) in out.iter_mut().zip(rect) {
                *o = r.pixels(l)?;
            }
            return Some((out, "px"));
        }
        let mut out = [0.0; 4];
        for (k, (o, l)) in out.iter_mut().zip(rect).enumerate() {
            let (share, other) = if k % 2 == 0 { (l.w, l.h) } else { (l.h, l.w) };
            let percent = share * 100.0;
            if l.px != 0.0 || other != 0.0 || !percent.is_finite() {
                return None;
            }
            *o = percent;
        }
        Some((out, "%"))
    }

    /// Where a region lies, as written in a finding.
    pub(crate) fn place(&self, i: usize) -> String {
        match self.regions.get(i).and_then(|r| r.rect) {
            Some([x, y, w, h]) => format!(
                "at {}, {} with a size of {} by {}",
                self.root.show(x),
                self.root.show(y),
                self.root.show(w),
                self.root.show(h)
            ),
            None => String::new(),
        }
    }
}

/// Whether a colour (TTML1 §8.3.2, TTML2 §10.3.5) is not fully
/// transparent; `None` when it is not read.
fn opaque(v: &str) -> Option<bool> {
    let v = v.trim();
    if let Some(h) = v.strip_prefix('#') {
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        return match h.len() {
            6 => Some(true),
            8 => Some(&h[6..] != "00"),
            _ => None,
        };
    }
    let args = |name: &str| {
        v.strip_prefix(name)
            .and_then(|r| r.trim_start().strip_prefix('('))
            .and_then(|r| r.strip_suffix(')'))
            .map(|r| {
                r.split(',')
                    .map(|c| c.trim().parse::<u32>().ok().filter(|c| *c <= 255))
                    .collect::<Option<Vec<u32>>>()
            })
    };
    if let Some(c) = args("rgba") {
        return c.filter(|c| c.len() == 4).map(|c| c[3] > 0);
    }
    if let Some(c) = args("rgb") {
        return c.filter(|c| c.len() == 3).map(|_| true);
    }
    match v {
        "transparent" => Some(false),
        "black" | "silver" | "gray" | "white" | "maroon" | "red" | "purple" | "fuchsia"
        | "magenta" | "green" | "lime" | "olive" | "yellow" | "navy" | "blue" | "teal" | "aqua"
        | "cyan" => Some(true),
        _ => None,
    }
}

/// The style resolution and layout checks over one document.
#[derive(Debug)]
pub(crate) struct Layout {
    ed: Imsc1Edition,
    profile: Option<Profile>,
    open: Vec<Open>,
    root: Root,
    styles: HashMap<Box<str>, StyleDef>,
    /// A style element was left out past [`MAX_STYLES`].
    styles_full: bool,
    /// Each style resolved, and the longest chain of references below it.
    memo: HashMap<Box<str>, (Lookup, usize)>,
    regions: Vec<RegionDef>,
    region_ids: HashMap<Box<str>, usize>,
    regions_full: bool,
    /// The initial values the `initial` elements give (IMSC 1.1).
    initial: Props,
    frozen: bool,
    /// The specified style set of each region; `None` when it could not
    /// be resolved.
    region_sss: Vec<Option<Props>>,
    region_css: Vec<Option<Option<Computed>>>,
    content: Vec<CFrame>,
    steps: usize,
    found: BTreeMap<Kind, Places>,
    images: Vec<ImageSize>,
    /// What the Hypothetical Render Model reads of each content element,
    /// by the byte offset of its start tag, and the characters kept.
    hrm: HashMap<usize, HrmEl>,
    hrm_chars: usize,
    hrm_full: bool,
}

impl Layout {
    pub(crate) fn new(ed: Imsc1Edition, profile: Option<Profile>) -> Self {
        Layout {
            ed,
            profile,
            open: Vec::new(),
            root: Root {
                size: None,
                cols: 32.0,
                rows: 15.0,
            },
            styles: HashMap::new(),
            styles_full: false,
            memo: HashMap::new(),
            regions: Vec::new(),
            region_ids: HashMap::new(),
            regions_full: false,
            initial: Props::default(),
            frozen: false,
            region_sss: Vec::new(),
            region_css: Vec::new(),
            content: Vec::new(),
            steps: 0,
            found: BTreeMap::new(),
            images: Vec::new(),
            hrm: HashMap::new(),
            hrm_chars: 0,
            hrm_full: false,
        }
    }

    fn v1_1(&self) -> bool {
        self.ed == Imsc1Edition::V1_1
    }

    fn text(&self) -> bool {
        self.profile == Some(Profile::Text)
    }

    fn image(&self) -> bool {
        self.profile == Some(Profile::Image)
    }

    fn add(&mut self, kind: Kind, at: usize, what: impl FnOnce() -> String) {
        self.found.entry(kind).or_default().add(at, what);
    }

    /// An element starts at byte offset `at`.
    pub(crate) fn start(&mut self, at: usize, ns: &str, local: &str, attrs: &[Attr]) {
        let tt = ns == TT_NS;
        // 1.0 §7.4: tts:lineHeight is not set to normal, on any element.
        if !self.v1_1() && self.text() {
            if let Some(v) = attr(attrs, TTS_NS, "lineHeight").filter(|v| *v == "normal") {
                self.add(Kind::LineHeightNormal, at, || {
                    format!("{} tts:lineHeight=\"{v}\"", element_label(ns, local, attrs))
                });
            }
        }
        let open = match self.open.last().copied() {
            None => {
                self.root_attrs(attrs);
                Open::Root
            }
            Some(Open::Root) if tt && local == "head" => Open::Head,
            Some(Open::Head) if tt && local == "styling" => Open::Styling,
            Some(Open::Head) if tt && local == "layout" => Open::Layout,
            Some(Open::Styling) if tt && local == "style" => {
                self.style_def(attrs);
                Open::Other
            }
            Some(Open::Styling) if tt && local == "initial" => {
                // TTML2 §10.1.1; TTML1 has no initial element.
                if self.v1_1() {
                    self.initial.merge(&Props::inline(attrs));
                }
                Open::Other
            }
            Some(Open::Layout) if tt && local == "region" => {
                Open::Region(self.region_def(at, ns, local, attrs))
            }
            Some(Open::Region(Some(i))) if tt && matches!(local, "set" | "animate") => {
                self.regions[i].varies = true;
                Open::Other
            }
            Some(Open::Region(Some(i))) if tt && local == "style" => {
                let region = &mut self.regions[i];
                if region.nested.len() < MAX_NESTED {
                    let (refs, all) = style_refs(attrs);
                    region.complete &= all;
                    region.nested.push((refs, Props::inline(attrs)));
                } else {
                    region.complete = false;
                }
                Open::Other
            }
            Some(Open::Root) if tt && local == "body" => {
                self.freeze();
                if self.profile.is_some() {
                    self.content_start(at, CEl::Body, ns, local, attrs);
                    Open::Content
                } else {
                    Open::Other
                }
            }
            Some(Open::Content) if tt => match local {
                "div" => self.content_el(at, CEl::Div, ns, local, attrs),
                "p" => self.content_el(at, CEl::P, ns, local, attrs),
                "span" => self.content_el(at, CEl::Span, ns, local, attrs),
                "br" => self.content_el(at, CEl::Br, ns, local, attrs),
                "image" if self.v1_1() => self.content_el(at, CEl::Image, ns, local, attrs),
                _ => Open::Other,
            },
            _ => Open::Other,
        };
        self.open.push(open);
    }

    /// The current element ends.
    pub(crate) fn end(&mut self) {
        if self.open.pop() == Some(Open::Content) {
            self.content.pop();
        }
    }

    /// Characters of text in the current element (white space included,
    /// character references resolved): kept for the Hypothetical Render
    /// Model when the element is a p or span of body.
    pub(crate) fn chars(&mut self, s: &str) {
        if self.open.last() != Some(&Open::Content) {
            return;
        }
        let Some(f) = self.content.last() else {
            return;
        };
        if !matches!(f.el, CEl::P | CEl::Span) {
            return;
        }
        let at = f.at;
        if !self.hrm_full {
            if let Some(el) = self.hrm.get_mut(&at) {
                for c in s.chars().filter(|c| !c.is_whitespace()) {
                    if self.hrm_chars >= MAX_HRM_CHARS {
                        self.hrm_full = true;
                        break;
                    }
                    self.hrm_chars += 1;
                    el.chars.push(c);
                }
            }
        }
    }

    fn content_el(&mut self, at: usize, el: CEl, ns: &str, local: &str, attrs: &[Attr]) -> Open {
        self.content_start(at, el, ns, local, attrs);
        Open::Content
    }

    /// tts:extent (two lengths in px, TTML1 §8.2.7, TTML2 §10.2.16) and
    /// ttp:cellResolution (two non-zero whole numbers, else 32 by 15) of
    /// tt.
    fn root_attrs(&mut self, attrs: &[Attr]) {
        if let Some(v) = attr(attrs, TTS_NS, "extent") {
            let px: Vec<f64> = v
                .split_whitespace()
                .filter_map(|t| num_unit(t).filter(|(n, u)| *u == "px" && *n > 0.0))
                .map(|(n, _)| n)
                .collect();
            if let ([w, h], 2) = (px.as_slice(), v.split_whitespace().count()) {
                self.root.size = Some((*w, *h));
            }
        }
        if let Some(v) = attr(attrs, TTP_NS, "cellResolution") {
            let n: Vec<u32> = v
                .split_whitespace()
                .filter_map(|t| t.parse().ok())
                .filter(|n| *n > 0)
                .collect();
            if let ([c, r], 2) = (n.as_slice(), v.split_whitespace().count()) {
                self.root.cols = f64::from(*c);
                self.root.rows = f64::from(*r);
            }
        }
    }

    /// A style element of styling, which referential styling can name.
    fn style_def(&mut self, attrs: &[Attr]) {
        let Some(id) = attr(attrs, XML_NS, "id") else {
            return;
        };
        if self.styles.contains_key(id) {
            return;
        }
        if self.styles.len() >= MAX_STYLES {
            self.styles_full = true;
            return;
        }
        let (refs, complete) = style_refs(attrs);
        self.styles.insert(
            Box::from(id),
            StyleDef {
                props: Props::inline(attrs),
                refs,
                complete,
            },
        );
    }

    fn region_def(&mut self, at: usize, ns: &str, local: &str, attrs: &[Attr]) -> Option<usize> {
        if self.regions.len() >= MAX_REGIONS {
            self.regions_full = true;
            return None;
        }
        let id = attr(attrs, XML_NS, "id").unwrap_or_default();
        let (refs, complete) = style_refs(attrs);
        let i = self.regions.len();
        if !id.is_empty() {
            self.region_ids.entry(Box::from(id)).or_insert(i);
        }
        self.regions.push(RegionDef {
            at,
            label: element_label(ns, local, attrs),
            inline: Props::inline(attrs),
            refs,
            nested: Vec::new(),
            complete,
            varies: self.v1_1()
                && attrs
                    .iter()
                    .any(|a| a.ns.is_empty() && matches!(a.local, "animate" | "condition")),
        });
        Some(i)
    }

    /// The specified style set of the style `id` (its references in
    /// order, then its own attributes), memoized. A style is incomplete
    /// when it is in or reaches a loop, reaches a style that was not kept,
    /// or starts a chain of references longer than [`MAX_CHAIN`]: what it
    /// gives depends only on the style, never on which style was resolved
    /// first. Worked out without recursion, so a long chain cannot exhaust
    /// the stack.
    fn style_sss(&mut self, id: &str) -> Lookup {
        /// A style being resolved: its definition, the next reference to
        /// follow, what it gives so far, and the longest chain below it.
        struct Frame {
            id: Box<str>,
            refs: Vec<Box<str>>,
            inline: Props,
            next: usize,
            out: Props,
            ok: bool,
            height: usize,
        }
        if let Some((found, _)) = self.memo.get(id) {
            return found.clone();
        }
        let missing = if self.styles_full {
            Lookup::Incomplete
        } else {
            // A reference to no style adds nothing.
            Lookup::Missing
        };
        let frame = |l: &Layout, id: &str| {
            l.styles.get(id).map(|def| Frame {
                id: Box::from(id),
                refs: def.refs.clone(),
                inline: def.props.clone(),
                next: 0,
                out: Props::default(),
                ok: def.complete,
                height: 0,
            })
        };
        let Some(first) = frame(self, id) else {
            return missing;
        };
        /// Add what a reference gives, and the chain below it, to `f`.
        fn apply(f: &mut Frame, found: &Lookup, height: usize) {
            match found {
                Lookup::Found(p) => f.out.merge(p),
                Lookup::Missing => {}
                Lookup::Incomplete => f.ok = false,
            }
            f.height = f.height.max(height);
        }
        let mut stack = vec![first];
        while let Some(top) = stack.last_mut() {
            if let Some(r) = top.refs.get(top.next).cloned() {
                top.next += 1;
                let step = if let Some((found, h)) = self.memo.get(&r) {
                    Some((found.clone(), h + 1))
                } else if stack.iter().any(|f| f.id == r) {
                    // A loop is an error (TTML1 §8.4.1.3, TTML2
                    // §10.4.1.3): what it would give is not known.
                    Some((Lookup::Incomplete, 0))
                } else if let Some(f) = frame(self, &r) {
                    stack.push(f);
                    None
                } else {
                    Some((missing.clone(), 0))
                };
                if let (Some((found, h)), Some(top)) = (step, stack.last_mut()) {
                    apply(top, &found, h);
                }
                continue;
            }
            let Some(mut done) = stack.pop() else {
                break;
            };
            done.out.merge(&done.inline);
            let res = if done.ok && done.height < MAX_CHAIN {
                Lookup::Found(Box::new(done.out))
            } else {
                Lookup::Incomplete
            };
            self.memo.insert(done.id, (res.clone(), done.height));
            match stack.last_mut() {
                Some(parent) => apply(parent, &res, done.height + 1),
                None => return res,
            }
        }
        Lookup::Incomplete
    }

    /// Merge the styles `refs` name into `out`; `false` when one could not
    /// be resolved.
    fn merge_refs(&mut self, refs: &[Box<str>], out: &mut Props) -> bool {
        let mut ok = true;
        for r in refs {
            match self.style_sss(r) {
                Lookup::Found(p) => out.merge(&p),
                Lookup::Missing => {}
                Lookup::Incomplete => ok = false,
            }
        }
        ok
    }

    /// Whether the head has been read and the regions resolved: the
    /// styles a region can name are all known.
    pub(crate) fn frozen(&self) -> bool {
        self.frozen
    }

    /// The tts:extent a region element with none of its own gets, worked
    /// out once the head has been read (a region may name a style defined
    /// after it): by referential and then nested styling, in that order
    /// (TTML2 §10.4.4.2), the styles `refs` names, then each nested style
    /// element (the styles it names, then its own tts:extent); failing
    /// those, under IMSC 1.1, the one an initial element gives (the last
    /// step of §10.4.4.2). `complete` is whether all the region's
    /// references and nested styles were kept. [`StyledExtent::Unknown`]
    /// when a style could not be resolved (a loop, a chain past
    /// [`MAX_CHAIN`], a style past [`MAX_STYLES`]) or something was not
    /// kept.
    pub(crate) fn styled_extent(
        &mut self,
        refs: &[Box<str>],
        complete: bool,
        nested: &[NestedStyle],
    ) -> StyledExtent {
        debug_assert!(self.frozen, "resolved before the head was read");
        let mut sss = Props::default();
        let mut ok = complete && self.merge_refs(refs, &mut sss);
        for (nrefs, extent) in nested {
            let mut n = Props::default();
            ok &= self.merge_refs(nrefs, &mut n);
            if let Some(e) = extent {
                n.0[P::Extent as usize] = Some(Arc::from(&**e));
            }
            sss.merge(&n);
        }
        if !ok {
            return StyledExtent::Unknown;
        }
        if let Some(v) = sss.get(P::Extent) {
            return StyledExtent::Found {
                value: v.to_string(),
                initial: false,
            };
        }
        match self.initial.get(P::Extent) {
            Some(v) if self.v1_1() => StyledExtent::Found {
                value: v.to_string(),
                initial: true,
            },
            _ => StyledExtent::None,
        }
    }

    /// Head is done: resolve the regions and check where they lie.
    pub(crate) fn freeze(&mut self) {
        if self.frozen {
            return;
        }
        self.frozen = true;
        for i in 0..self.regions.len() {
            let refs = std::mem::take(&mut self.regions[i].refs);
            let nested = std::mem::take(&mut self.regions[i].nested);
            let mut sss = Props::default();
            let mut ok = self.regions[i].complete && self.merge_refs(&refs, &mut sss);
            for (nrefs, nprops) in &nested {
                let mut n = Props::default();
                ok &= self.merge_refs(nrefs, &mut n);
                n.merge(nprops);
                sss.merge(&n);
            }
            sss.merge(&self.regions[i].inline);
            if self.v1_1() {
                self.initial_geometry(&mut sss);
            }
            self.region_sss.push(ok.then_some(sss));
        }
        self.region_css = vec![None; self.regions.len()];
        for i in 0..self.regions.len() {
            self.check_region(i);
        }
    }

    /// TTML2 §10.4.4.2: a non-inheritable property that applies to a
    /// region and that the region does not specify takes the value an
    /// initial element gives. tts:position from an initial element would
    /// win over the region's own tts:origin, so it is taken only when the
    /// region has no tts:origin.
    fn initial_geometry(&self, sss: &mut Props) {
        let own_origin = sss.get(P::Origin).is_some();
        for p in [P::Extent, P::Origin, P::Position] {
            if sss.get(p).is_none() && !(p == P::Position && own_origin) {
                sss.0[p as usize].clone_from(&self.initial.0[p as usize]);
            }
        }
    }

    fn length(&self, t: &str) -> Option<(f64, &'static str)> {
        let (n, u) = num_unit(t)?;
        // rw and rh are TTML2 units.
        let u: &'static str = match u {
            "px" => "px",
            "em" => "em",
            "c" => "c",
            "%" => "%",
            "rw" if self.v1_1() => "rw",
            "rh" if self.v1_1() => "rh",
            _ => return None,
        };
        Some((n, u))
    }

    /// A length of tts:extent, tts:origin or tts:position along `axis` (0
    /// across, 1 down); em is not resolved.
    fn geo_len(&self, (n, u): (f64, &str), axis: usize) -> Option<Lin> {
        let full = [Lin::w(1.0), Lin::h(1.0)];
        Some(match u {
            "px" => Lin::px(n),
            "%" => full[axis].times(n / 100.0),
            "c" => self.root.cell()[axis].times(n),
            "rw" => Lin::w(n / 100.0),
            "rh" => Lin::h(n / 100.0),
            _ => return None,
        })
    }

    /// Two lengths (width and height, or x and y).
    fn geo_pair(&self, v: &str) -> Option<[Lin; 2]> {
        let t: Vec<&str> = v.split_whitespace().collect();
        let [a, b] = t.as_slice() else {
            return None;
        };
        Some([
            self.geo_len(self.length(a)?, 0)?,
            self.geo_len(self.length(b)?, 1)?,
        ])
    }

    /// The computed tts:extent of a region (auto is the root container).
    fn region_extent(&self, sss: &Props) -> Option<[Lin; 2]> {
        match sss.get(P::Extent) {
            None | Some("auto") => Some([Lin::w(1.0), Lin::h(1.0)]),
            Some(v) => self.geo_pair(v),
        }
    }

    /// The origin of a region whose extent is `ext`: tts:position (IMSC
    /// 1.1; it wins over tts:origin, TTML2 §10.2.34), else tts:origin
    /// (auto is the origin of the root container).
    fn region_origin(&self, sss: &Props, ext: [Lin; 2]) -> Option<[Lin; 2]> {
        if let (true, Some(v)) = (self.v1_1(), sss.get(P::Position)) {
            return self.position(v, ext);
        }
        match sss.get(P::Origin) {
            None | Some("auto") => Some([Lin::ZERO, Lin::ZERO]),
            Some(v) => self.geo_pair(v),
        }
    }

    /// A <position> (TTML2 §10.3.33) as the origin of a region of extent
    /// `ext`, by its four component equivalent: an offset from the left
    /// (or right) and top (or bottom) edge, a percentage of the root
    /// container less the region.
    fn position(&self, v: &str, ext: [Lin; 2]) -> Option<[Lin; 2]> {
        #[derive(Clone, Copy)]
        enum Tok {
            /// left (false) or right (true).
            H(bool),
            /// top (false) or bottom (true).
            V(bool),
            Center,
            Len((f64, &'static str)),
        }
        /// An offset: from the far edge, a percentage or a length.
        #[derive(Clone, Copy)]
        enum Off {
            Pct(f64),
            Len((f64, &'static str)),
        }
        let toks: Vec<Tok> = v
            .split_whitespace()
            .map(|t| match t {
                "left" => Some(Tok::H(false)),
                "right" => Some(Tok::H(true)),
                "top" => Some(Tok::V(false)),
                "bottom" => Some(Tok::V(true)),
                "center" => Some(Tok::Center),
                _ => self.length(t).map(Tok::Len),
            })
            .collect::<Option<_>>()?;
        let half = (false, Off::Pct(50.0));
        let kw_h = |t: Tok| match t {
            Tok::H(r) => Some((false, Off::Pct(if r { 100.0 } else { 0.0 }))),
            Tok::Center => Some(half),
            _ => None,
        };
        let kw_v = |t: Tok| match t {
            Tok::V(b) => Some((false, Off::Pct(if b { 100.0 } else { 0.0 }))),
            Tok::Center => Some(half),
            _ => None,
        };
        let len = |t: Tok| match t {
            Tok::Len(l) => Some((false, Off::Len(l))),
            _ => None,
        };
        // An edge with an offset, and a keyword of the other axis.
        let edge = |e: Tok, l: (f64, &'static str), k: Tok| match e {
            Tok::H(r) => Some(((r, Off::Len(l)), kw_v(k)?)),
            Tok::V(b) => Some((kw_h(k)?, (b, Off::Len(l)))),
            _ => None,
        };
        let (h, v) = match toks.as_slice() {
            [Tok::V(b)] => (half, (false, Off::Pct(if *b { 100.0 } else { 0.0 }))),
            [a] => (kw_h(*a).or(len(*a))?, half),
            [a, b] => match (kw_h(*a).or(len(*a)), kw_v(*b).or(len(*b))) {
                (Some(h), Some(v)) => (h, v),
                _ => (kw_h(*b)?, kw_v(*a)?),
            },
            [a, b, Tok::Len(l)] => edge(*b, *l, *a)?,
            [a, Tok::Len(l), c] => edge(*a, *l, *c)?,
            [a, Tok::Len(l1), c, Tok::Len(l2)] => match (a, c) {
                (Tok::H(r), Tok::V(b)) => ((*r, Off::Len(*l1)), (*b, Off::Len(*l2))),
                (Tok::V(b), Tok::H(r)) => ((*r, Off::Len(*l2)), (*b, Off::Len(*l1))),
                _ => return None,
            },
            _ => return None,
        };
        let full = [Lin::w(1.0), Lin::h(1.0)];
        let axis = |(far, off): (bool, Off), i: usize| -> Option<Lin> {
            let room = full[i].minus(ext[i]);
            let off = match off {
                Off::Pct(p) | Off::Len((p, "%")) => room.times(p / 100.0),
                Off::Len(l) => self.geo_len(l, i)?,
            };
            Some(if far { room.minus(off) } else { off })
        };
        Some([axis(h, 0)?, axis(v, 1)?])
    }

    /// 1.0 §6.8.2, 1.1 §7.12.1.2: the region lies within the root
    /// container.
    fn check_region(&mut self, i: usize) {
        let Some(sss) = self.region_sss[i].clone() else {
            return;
        };
        let Some(ext) = self.region_extent(&sss) else {
            return;
        };
        let Some([x, y]) = self.region_origin(&sss, ext) else {
            return;
        };
        let r = self.root;
        let mut edges = Vec::new();
        if r.exceeds(Lin::ZERO, x) {
            edges.push("left");
        }
        if r.exceeds(Lin::ZERO, y) {
            edges.push("top");
        }
        if r.exceeds(x.plus(ext[0]), Lin::w(1.0)) {
            edges.push("right");
        }
        if r.exceeds(y.plus(ext[1]), Lin::h(1.0)) {
            edges.push("bottom");
        }
        if edges.is_empty() {
            return;
        }
        let shown: Vec<String> = [
            ("origin", P::Origin),
            ("position", P::Position),
            ("extent", P::Extent),
        ]
        .iter()
        .filter_map(|(n, p)| sss.get(*p).map(|v| format!("tts:{n}=\"{}\"", clip(v))))
        .collect();
        let size = match r.size {
            Some((w, h)) => format!(" of {}px by {}px", num(w), num(h)),
            None => String::new(),
        };
        let what = format!(
            "{} {}: past the {} edge of the root container{size}",
            self.regions[i].label,
            shown.join(" "),
            edges.join(" and ")
        );
        let at = self.regions[i].at;
        self.add(Kind::Outside, at, || what);
    }

    fn content_start(&mut self, at: usize, el: CEl, ns: &str, local: &str, attrs: &[Attr]) {
        let (refs, mut ok) = style_refs(attrs);
        let mut own = Props::default();
        ok &= self.merge_refs(&refs, &mut own);
        own.merge(&Props::inline(attrs));
        let parent = self.content.last().map(|f| f.ctx);
        let ctx = self.ctx_of(parent, attr(attrs, "", "region"));
        self.content.push(CFrame {
            el,
            at,
            own: ok.then_some(own),
            ctx,
            cache: Vec::new(),
        });
        self.keep_hrm(at, el, attrs);
        let label = || element_label(ns, local, attrs);
        match el {
            CEl::P if self.text() => self.check_p(at, &label),
            CEl::Span if self.text() => self.check_span(at, &label),
            CEl::Div if self.image() => self.check_div(at, attrs, &label),
            CEl::Image if self.image() => self.check_image(at, attrs, &label),
            _ => {}
        }
    }

    /// What the Hypothetical Render Model reads of the content element
    /// that starts at `at`.
    fn keep_hrm(&mut self, at: usize, el: CEl, attrs: &[Attr]) {
        if self.hrm_full {
            return;
        }
        if self.hrm.len() >= MAX_HRM_ELEMENTS {
            self.hrm_full = true;
            return;
        }
        let fs = match el {
            CEl::P | CEl::Span => self.computed().and_then(|c| c.fs),
            _ => None,
        };
        let bg = self
            .content
            .last()
            .and_then(|f| f.own.as_ref())
            .is_some_and(|o| o.get(P::BackgroundColor).is_some());
        let image = match el {
            CEl::Div => attr(attrs, SMPTE_NS, "backgroundImage"),
            CEl::Image => attr(attrs, "", "src"),
            _ => None,
        }
        .map(str::to_string);
        self.hrm.insert(
            at,
            HrmEl {
                fs,
                bg,
                chars: Vec::new(),
                image,
            },
        );
    }

    /// Where an element with this `region` attribute is flowed, its parent
    /// flowed into `parent` (TTML1 §9.3.3, TTML2 §11.3.1.3): an element
    /// that names another region than an ancestor is in none.
    fn ctx_of(&self, parent: Option<Ctx>, region: Option<&str>) -> Ctx {
        match (parent, region) {
            (Some(Ctx::Pruned), _) => Ctx::Pruned,
            (Some(Ctx::Unknown), _) => Ctx::Unknown,
            (_, Some(id)) => match self.region_ids.get(id) {
                Some(&i) => match parent {
                    Some(Ctx::Region(j)) if j != i => Ctx::Pruned,
                    _ => Ctx::Region(i),
                },
                None => Ctx::Unknown,
            },
            (Some(c), None) => c,
            (None, None) if self.regions.is_empty() && !self.regions_full => Ctx::Default,
            (None, None) => Ctx::Unassigned,
        }
    }

    /// The computed values of the region `key` (TTML1 §8.4.4.2: an
    /// inheritable property a region does not specify takes its initial
    /// value; TTML2 §10.4.4.2: or the one an initial element gives).
    fn region_base(&mut self, key: Ctx) -> Option<Computed> {
        let i = match key {
            Ctx::Default => None,
            Ctx::Region(i) => Some(i),
            _ => return None,
        };
        if let Some(i) = i {
            if let Some(c) = self.region_css.get(i).copied().flatten() {
                return c;
            }
        }
        let sss = match i {
            None => Props::default(),
            Some(i) => self.region_sss.get(i)?.clone()?,
        };
        let v1_1 = self.v1_1();
        let init = |p: P| {
            sss.get(p)
                .map(|v| (v, true))
                .or(if v1_1 { self.initial.get(p) } else { None }.map(|v| (v, false)))
        };
        let fs = self.font_size(init(P::FontSize).map_or("1c", |(v, _)| v), None, true);
        let lh = match init(P::LineHeight) {
            Some((v, true)) => Lh::Specified {
                normal: v == "normal",
            },
            Some((v, false)) => Lh::Initial {
                normal: v == "normal",
            },
            None => Lh::Initial { normal: true },
        };
        let outline = match init(P::TextOutline) {
            Some((v, _)) => self.outline(v, fs),
            None => Outline::None,
        };
        let align = match init(P::RubyAlign) {
            Some((v, _)) if v1_1 => align(v),
            _ => Align::Ok,
        };
        let c = Computed {
            fs,
            lh,
            outline,
            align,
            ruby_fs: None,
        };
        if let Some(i) = i {
            self.region_css[i] = Some(Some(c));
        }
        Some(c)
    }

    /// The computed tts:fontSize of `v` (TTML1 §8.2.9, TTML2 §10.2.21):
    /// percentages and em of the parent's font size `reference`, or for a
    /// region of the cell size; one length is resolved against the height.
    fn font_size(&self, v: &str, reference: Option<[Lin; 2]>, region: bool) -> Option<[Lin; 2]> {
        let lens: Vec<(f64, &str)> = v
            .split_whitespace()
            .map(|t| self.length(t))
            .collect::<Option<_>>()?;
        let cell = self.root.cell();
        let reference = if region { Some(cell) } else { reference };
        let one = |(n, u): (f64, &str), axis: usize| -> Option<Lin> {
            Some(match u {
                "px" => Lin::px(n),
                "c" => cell[axis].times(n),
                "%" => reference?[axis].times(n / 100.0),
                "em" => reference?[axis].times(n),
                "rw" => Lin::w(n / 100.0),
                "rh" => Lin::h(n / 100.0),
                _ => return None,
            })
        };
        match lens.as_slice() {
            [a] => {
                let x = one(*a, 1)?;
                Some([x, x])
            }
            [a, b] => Some([one(*a, 0)?, one(*b, 1)?]),
            _ => None,
        }
    }

    /// The computed thickness of tts:textOutline `v` on an element whose
    /// font size is `fs` (TTML1 §8.2.20, TTML2 §10.2.46): relative lengths
    /// of the height of the font size, or of a cell.
    fn outline(&self, v: &str, fs: Option<[Lin; 2]>) -> Outline {
        if v == "none" {
            return Outline::None;
        }
        let Some((n, u)) = parts(v).iter().find_map(|p| self.length(p)) else {
            return Outline::Unknown;
        };
        let t = match u {
            "px" => Some(Lin::px(n)),
            "c" => Some(self.root.cell()[1].times(n)),
            "%" => fs.map(|f| f[1].times(n / 100.0)),
            "em" => fs.map(|f| f[1].times(n)),
            "rw" => Some(Lin::w(n / 100.0)),
            "rh" => Some(Lin::h(n / 100.0)),
            _ => None,
        };
        t.map_or(Outline::Unknown, Outline::Thick)
    }

    /// The computed values of content element `k` from those of its parent.
    fn derive(&self, parent: Computed, k: usize) -> Computed {
        let f = &self.content[k];
        let Some(own) = &f.own else {
            return Computed::UNKNOWN;
        };
        let ruby = own.get(P::Ruby);
        let parent_text_container = k > 0
            && self.content[k - 1]
                .own
                .as_ref()
                .and_then(|p| p.get(P::Ruby))
                == Some("textContainer");
        let fs = match own.get(P::FontSize) {
            Some(v) => self.font_size(v, parent.fs, false),
            // TTML2 §10.2.21.1: a ruby text container, and ruby text not in
            // an explicit one, take half the font size of the ruby
            // container.
            None if self.v1_1()
                && f.el == CEl::Span
                && (ruby == Some("textContainer")
                    || (ruby == Some("text") && !parent_text_container)) =>
            {
                parent.ruby_fs.map(|[w, h]| [w.times(0.5), h.times(0.5)])
            }
            None => parent.fs,
        };
        Computed {
            fs,
            lh: match own.get(P::LineHeight) {
                Some(v) => Lh::Specified {
                    normal: v == "normal",
                },
                None => parent.lh,
            },
            outline: match own.get(P::TextOutline) {
                Some(v) => self.outline(v, fs),
                None => parent.outline,
            },
            align: match own.get(P::RubyAlign) {
                Some(v) if self.v1_1() => align(v),
                _ => parent.align,
            },
            ruby_fs: if ruby == Some("container") {
                fs
            } else {
                parent.ruby_fs
            },
        }
    }

    /// The computed values of the innermost open content element, flowed
    /// into the region of its context; `None` when not presented or past
    /// [`MAX_STEPS`].
    fn computed(&mut self) -> Option<Computed> {
        let idx = self.content.len().checked_sub(1)?;
        let key = self.content[idx].ctx;
        if !key.presented() || self.steps >= MAX_STEPS {
            return None;
        }
        // The elements from `start` to `idx` are not yet resolved for this
        // region; `cur` holds the values of the one before.
        let mut start = idx + 1;
        let mut cur = None;
        while start > 0 {
            let f = &self.content[start - 1];
            if let Some((_, c)) = f.cache.iter().find(|(k, _)| *k == key) {
                cur = Some(*c);
                break;
            }
            start -= 1;
        }
        let mut cur = match cur {
            Some(c) => c,
            None => self.region_base(key)?,
        };
        for k in start..=idx {
            if self.steps >= MAX_STEPS {
                return None;
            }
            self.steps += 1;
            cur = self.derive(cur, k);
            let cache = &mut self.content[k].cache;
            if cache.len() >= MAX_CACHE {
                cache.remove(0);
            }
            cache.push((key, cur));
        }
        Some(cur)
    }

    /// 1.0 §7.4: each p has a tts:lineHeight not from the initial value;
    /// 1.1 §8.4.6: each p has a tts:lineHeight other than normal.
    fn check_p(&mut self, at: usize, label: &dyn Fn() -> String) {
        let Some(c) = self.computed() else {
            return;
        };
        let why = match (self.ed, c.lh) {
            (Imsc1Edition::V1_0, Lh::Initial { .. }) => {
                "no tts:lineHeight on it, its ancestors or its region"
            }
            (Imsc1Edition::V1_1, Lh::Specified { normal: true }) => "tts:lineHeight is normal",
            (Imsc1Edition::V1_1, Lh::Initial { normal: true }) => {
                "no tts:lineHeight on it, its ancestors or its region, so it is normal"
            }
            _ => return,
        };
        self.add(Kind::ParagraphLineHeight, at, || {
            format!("{}: {why}", label())
        });
    }

    /// 1.0 §7.4, 1.1 §8.4.10: the outline of a span is at most 10% of its
    /// font size; 1.1 §8.4.9: tts:rubyAlign computes to center or
    /// spaceAround (on a ruby container, where it applies).
    fn check_span(&mut self, at: usize, label: &dyn Fn() -> String) {
        let Some(c) = self.computed() else {
            return;
        };
        if let (Outline::Thick(t), Some([fw, fh])) = (c.outline, c.fs) {
            let r = self.root;
            // Above a tenth of both parts of the font size.
            if r.exceeds(t, fw.times(0.1)) && r.exceeds(t, fh.times(0.1)) {
                let what = format!(
                    "{}: an outline of {} on a font size of {}",
                    label(),
                    r.show(t),
                    r.show(fh)
                );
                self.add(Kind::Outline, at, || what);
            }
        }
        let container = self
            .content
            .last()
            .and_then(|f| f.own.as_ref())
            .and_then(|p| p.get(P::Ruby))
            == Some("container");
        if let (true, true, Align::Bad(v)) = (self.v1_1(), container, c.align) {
            self.add(Kind::RubyAlign, at, || {
                format!("{}: tts:rubyAlign computes to {v}", label())
            });
        }
    }

    /// The px tts:extent of the region of the innermost content element.
    fn region_px_extent(&self) -> Option<(usize, &str, f64, f64)> {
        let Ctx::Region(i) = self.content.last()?.ctx else {
            return None;
        };
        let v = self.region_sss.get(i)?.as_ref()?.get(P::Extent)?;
        let t: Vec<&str> = v.split_whitespace().collect();
        let [a, b] = t.as_slice() else {
            return None;
        };
        let (w, h) = (num_unit(a)?, num_unit(b)?);
        (w.1 == "px" && h.1 == "px").then_some((i, v, w.0, h.0))
    }

    fn keep_image(&mut self, size: ImageSize) {
        if self.images.len() < MAX_IMAGES {
            self.images.push(size);
        }
    }

    /// 1.0 §8.3, 1.1 §9.4.5.1: the image of smpte:backgroundImage has the
    /// size of the px tts:extent of the region its div is flowed into.
    fn check_div(&mut self, at: usize, attrs: &[Attr], label: &dyn Fn() -> String) {
        let Some(uri) = attr(attrs, SMPTE_NS, "backgroundImage") else {
            return;
        };
        if uri.is_empty() || uri.starts_with('#') {
            return;
        }
        let Some((i, v, w, h)) = self.region_px_extent() else {
            return;
        };
        let what = format!(
            "{} in {} tts:extent=\"{}\"",
            label(),
            self.regions[i].label,
            clip(v)
        );
        self.keep_image(ImageSize {
            uri: uri.to_string(),
            element: false,
            width: w,
            height: h,
            at,
            what,
        });
    }

    /// 1.1 §9.4.4: an image element has a tts:extent equal to that of its
    /// region and to the size of the image.
    fn check_image(&mut self, at: usize, attrs: &[Attr], label: &dyn Fn() -> String) {
        let Some(f) = self.content.last() else {
            return;
        };
        let ctx = f.ctx;
        let Some(own) = f.own.clone() else {
            return;
        };
        let Some(v) = own.get(P::Extent) else {
            self.add(Kind::ImageExtent, at, || {
                format!("{} has no tts:extent", label())
            });
            return;
        };
        let Some(ext) = self.geo_pair(v) else {
            return;
        };
        let r = self.root;
        if let Ctx::Region(i) = ctx {
            let region = self.region_sss.get(i).cloned().flatten();
            if let Some(rext) = region.as_ref().and_then(|s| self.region_extent(s)) {
                let differs =
                    (0..2).any(|k| r.exceeds(ext[k], rext[k]) || r.exceeds(rext[k], ext[k]));
                if differs {
                    let rv = region
                        .as_ref()
                        .and_then(|s| s.get(P::Extent))
                        .unwrap_or("auto")
                        .to_string();
                    let what = format!(
                        "{} tts:extent=\"{}\", but {} has tts:extent=\"{}\"",
                        label(),
                        clip(v),
                        self.regions[i].label,
                        clip(&rv)
                    );
                    self.add(Kind::ImageExtent, at, || what);
                }
            }
        }
        let Some(uri) = attr(attrs, "", "src") else {
            return;
        };
        let data = uri
            .get(..5)
            .is_some_and(|s| s.eq_ignore_ascii_case("data:"));
        if uri.is_empty() || uri.starts_with('#') || data {
            return;
        }
        if let (Some(w), Some(h)) = (r.pixels(ext[0]), r.pixels(ext[1])) {
            let what = format!("{} tts:extent=\"{}\"", label(), clip(v));
            self.keep_image(ImageSize {
                uri: uri.to_string(),
                element: true,
                width: w,
                height: h,
                at,
                what,
            });
        }
    }

    /// When a region whose specified style set is `sss` is presented: the
    /// computed tts:display, tts:visibility, tts:opacity, tts:showBackground
    /// and tts:backgroundColor, each its specified value, else (IMSC 1.1)
    /// the value an initial element gives, else its initial value (TTML1
    /// §8.4.4.2, TTML2 §10.4.4.2).
    fn show(&self, sss: &Props) -> Show {
        let v1_1 = self.v1_1();
        let get = |p: P| sss.get(p).or(if v1_1 { self.initial.get(p) } else { None });
        let mut known = true;
        match get(P::Display).unwrap_or("auto") {
            "none" => return Show::Never,
            "auto" => {}
            "inlineBlock" if v1_1 => {}
            _ => known = false,
        }
        match get(P::Visibility).unwrap_or("visible") {
            "hidden" => return Show::Never,
            "visible" => {}
            _ => known = false,
        }
        if let Some(o) = get(P::Opacity) {
            match o.parse::<f64>() {
                Ok(v) if v.is_finite() && v <= 0.0 => return Show::Never,
                Ok(v) if v.is_finite() => {}
                _ => known = false,
            }
        }
        if !known {
            return Show::Unknown;
        }
        let always = get(P::ShowBackground).unwrap_or("always") == "always";
        let colour = get(P::BackgroundColor).map_or(Some(false), opaque);
        if always && colour == Some(true) {
            Show::Always
        } else {
            Show::WithContent
        }
    }

    /// The regions for the intermediate synchronic documents; `None` when
    /// regions were left out past [`MAX_REGIONS`].
    pub(crate) fn isd_layout(&mut self) -> Option<IsdLayout> {
        self.freeze();
        if self.regions_full {
            return None;
        }
        let regions = (0..self.regions.len())
            .map(|i| {
                let def = &self.regions[i];
                let sss = self.region_sss.get(i).cloned().flatten();
                let (rect, ext, show, bg) = match sss {
                    Some(sss) if !def.varies => {
                        let ext = self.region_extent(&sss);
                        let rect = ext.and_then(|ext| {
                            let [x, y] = self.region_origin(&sss, ext)?;
                            Some([x, y, ext[0], ext[1]])
                        });
                        let bg = sss.get(P::BackgroundColor).is_some();
                        (rect, ext, self.show(&sss), bg)
                    }
                    _ => (None, None, Show::Unknown, false),
                };
                IsdRegion {
                    at: def.at,
                    label: def.label.clone(),
                    rect,
                    ext,
                    show,
                    bg,
                }
            })
            .collect();
        Some(IsdLayout {
            regions,
            ids: self.region_ids.clone(),
            default_show: self.show(&Props::default()),
            root: self.root,
            hrm: (!self.hrm_full).then(|| std::mem::take(&mut self.hrm)),
        })
    }

    /// The findings, in a fixed order, and the image sizes to check
    /// against the image resources.
    pub(crate) fn finish(mut self) -> (Vec<Finding>, Vec<ImageSize>) {
        self.freeze();
        let ed = self.ed;
        let found = std::mem::take(&mut self.found)
            .into_iter()
            .map(|(kind, places)| Finding {
                rule: kind.rule(),
                message: kind.message(ed),
                places: places.shown,
                total: places.total,
            })
            .collect();
        (found, self.images)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITTP: &str = "http://www.w3.org/ns/ttml/profile/imsc1#parameter";

    /// A tiny element tree: (namespace, local name, attributes, children).
    #[derive(Clone)]
    enum Node<'a> {
        El(
            &'a str,
            &'a str,
            Vec<(&'a str, &'a str, &'a str)>,
            Vec<Node<'a>>,
        ),
    }

    fn el<'a>(local: &'a str, attrs: &[(&'a str, &'a str)], kids: Vec<Node<'a>>) -> Node<'a> {
        let attrs = attrs
            .iter()
            .map(|(k, v)| match k.split_once(':') {
                Some(("tts", l)) => (TTS_NS, l, *v),
                Some(("ttp", l)) => (TTP_NS, l, *v),
                Some(("xml", l)) => (XML_NS, l, *v),
                Some(("smpte", l)) => (SMPTE_NS, l, *v),
                Some(("ittp", l)) => (ITTP, l, *v),
                _ => ("", *k, *v),
            })
            .collect();
        Node::El(TT_NS, local, attrs, kids)
    }

    fn feed(l: &mut Layout, n: &Node, at: &mut usize) {
        let Node::El(ns, local, attrs, kids) = n;
        let a: Vec<Attr> = attrs
            .iter()
            .map(|&(ns, local, value)| Attr { ns, local, value })
            .collect();
        *at += 1;
        l.start(*at, ns, local, &a);
        for k in kids {
            feed(l, k, at);
        }
        l.end();
    }

    fn run(
        ed: Imsc1Edition,
        profile: Profile,
        doc: Node,
    ) -> (Vec<&'static str>, Vec<Finding>, Vec<ImageSize>) {
        let mut l = Layout::new(ed, Some(profile));
        feed(&mut l, &doc, &mut 0);
        let (found, images) = l.finish();
        (found.iter().map(|f| f.rule.name).collect(), found, images)
    }

    fn tt<'a>(attrs: &[(&'a str, &'a str)], head: Vec<Node<'a>>, body: Vec<Node<'a>>) -> Node<'a> {
        el(
            "tt",
            attrs,
            vec![el("head", &[], head), el("body", &[], body)],
        )
    }

    use Imsc1Edition::{V1_0, V1_1};

    #[test]
    fn colours_that_show_a_background() {
        for (v, shows) in [
            ("transparent", Some(false)),
            ("black", Some(true)),
            ("#000000", Some(true)),
            ("#00000000", Some(false)),
            ("#000000aA", Some(true)),
            ("rgb(0, 0, 0)", Some(true)),
            ("rgba(0,0,0,0)", Some(false)),
            ("rgba(0, 0, 0, 1)", Some(true)),
            ("rgba(0,0,0)", None),
            ("rgba(0,0,0,256)", None),
            ("#0000", None),
            ("chartreuse", None),
        ] {
            assert_eq!(opaque(v), shows, "{v}");
        }
    }

    #[test]
    fn numbers_and_lengths() {
        assert_eq!(num_unit("-1.5em"), Some((-1.5, "em")));
        assert_eq!(num_unit(".5rw"), Some((0.5, "rw")));
        assert_eq!(num_unit("1.px"), None);
        assert_eq!(num_unit("px"), None);
        assert_eq!(num(2.0), "2");
        assert_eq!(num(2.126), "2.13");
        let r = Root {
            size: None,
            cols: 32.0,
            rows: 15.0,
        };
        // 10px + 100% is past the edge whatever the size; 10px + 90% may
        // not be.
        assert!(r.exceeds(Lin::px(10.0).plus(Lin::w(1.0)), Lin::w(1.0)));
        assert!(!r.exceeds(Lin::px(10.0).plus(Lin::w(0.9)), Lin::w(1.0)));
        assert!(!r.exceeds(Lin::w(0.1).plus(Lin::w(0.9)), Lin::w(1.0)));
        let known = Root {
            size: Some((100.0, 50.0)),
            ..r
        };
        assert!(known.exceeds(Lin::px(11.0).plus(Lin::w(0.9)), Lin::w(1.0)));
        assert_eq!(known.show(Lin::h(0.5)), "25px");
        assert_eq!(r.show(Lin::h(0.05)), "5% of the root container height");
    }

    /// covers: IMSC1:1.0:6.8.2/RegionOutsideRootContainer, IMSC1:1.1:7.12.1.2/RegionOutsideRootContainer
    #[test]
    fn regions_within_and_outside_the_root_container() {
        let region = |a: &[(&'static str, &'static str)]| {
            let mut attrs = vec![("xml:id", "r1")];
            attrs.extend_from_slice(a);
            el("layout", &[], vec![el("region", &attrs, vec![])])
        };
        for (ed, tt_attrs, a, outside) in [
            (
                V1_0,
                vec![],
                vec![("tts:origin", "10% 80%"), ("tts:extent", "80% 20%")],
                false,
            ),
            (
                V1_0,
                vec![],
                vec![("tts:origin", "10% 81%"), ("tts:extent", "80% 20%")],
                true,
            ),
            (
                V1_0,
                vec![],
                vec![("tts:origin", "-1% 0%"), ("tts:extent", "10% 20%")],
                true,
            ),
            // px against a root container of unknown size: not judged.
            (
                V1_0,
                vec![],
                vec![("tts:origin", "10px 10px"), ("tts:extent", "50% 50%")],
                false,
            ),
            (
                V1_0,
                vec![],
                vec![("tts:origin", "10px 10px"), ("tts:extent", "100% 50%")],
                true,
            ),
            (
                V1_0,
                vec![("tts:extent", "640px 480px")],
                vec![("tts:origin", "600px 10px"), ("tts:extent", "41px 20px")],
                true,
            ),
            (
                V1_0,
                vec![("tts:extent", "640px 480px")],
                vec![("tts:origin", "600px 10px"), ("tts:extent", "40px 20px")],
                false,
            ),
            // Cells: 32 by 15 by default, 10 by 10 here.
            (
                V1_0,
                vec![("ttp:cellResolution", "10 10")],
                vec![("tts:origin", "5c 5c"), ("tts:extent", "6c 1c")],
                true,
            ),
            (
                V1_0,
                vec![],
                vec![("tts:origin", "5c 5c"), ("tts:extent", "6c 1c")],
                false,
            ),
            // auto is the whole root container.
            (V1_0, vec![], vec![("tts:origin", "1% 0%")], true),
            // tts:position (1.1 only): a percentage of the room left.
            (
                V1_1,
                vec![],
                vec![
                    ("tts:position", "center bottom 10%"),
                    ("tts:extent", "80% 20%"),
                ],
                false,
            ),
            (
                V1_1,
                vec![],
                vec![("tts:position", "right -5% top"), ("tts:extent", "80% 20%")],
                true,
            ),
            (
                V1_1,
                vec![],
                vec![
                    ("tts:position", "left 10rw top"),
                    ("tts:extent", "95rw 20rh"),
                ],
                true,
            ),
            (
                V1_1,
                vec![],
                vec![
                    ("tts:position", "bottom 10px right 10px"),
                    ("tts:extent", "50% 50%"),
                ],
                false,
            ),
            (
                V1_1,
                vec![],
                vec![
                    ("tts:position", "bottom -10px right 10px"),
                    ("tts:extent", "50% 50%"),
                ],
                true,
            ),
            // Position wins over origin.
            (
                V1_1,
                vec![],
                vec![
                    ("tts:origin", "90% 90%"),
                    ("tts:position", "center"),
                    ("tts:extent", "50% 50%"),
                ],
                false,
            ),
            // Under 1.0 tts:position is no TTML1 attribute.
            (
                V1_0,
                vec![],
                vec![
                    ("tts:origin", "90% 90%"),
                    ("tts:position", "center"),
                    ("tts:extent", "50% 50%"),
                ],
                true,
            ),
        ] {
            let (rules, ..) = run(ed, Profile::Text, tt(&tt_attrs, vec![region(&a)], vec![]));
            assert_eq!(
                rules.contains(&"RegionOutsideRootContainer"),
                outside,
                "{ed:?} {tt_attrs:?} {a:?}: {rules:?}"
            );
        }
    }

    #[test]
    fn region_styles_come_from_referenced_and_nested_styles() {
        let head = vec![
            el(
                "styling",
                &[],
                vec![
                    el(
                        "style",
                        &[("xml:id", "s1"), ("tts:extent", "50% 50%")],
                        vec![],
                    ),
                    el(
                        "style",
                        &[("xml:id", "s2"), ("style", "s1"), ("tts:origin", "60% 0%")],
                        vec![],
                    ),
                ],
            ),
            el(
                "layout",
                &[],
                vec![
                    el("region", &[("xml:id", "r1"), ("style", "s2")], vec![]),
                    el(
                        "region",
                        &[("xml:id", "r2"), ("tts:origin", "0% 0%")],
                        vec![
                            el("style", &[("style", "s1")], vec![]),
                            el("style", &[("tts:origin", "0% 51%")], vec![]),
                        ],
                    ),
                ],
            ),
        ];
        let (_, found, _) = run(V1_0, Profile::Text, tt(&[], head, vec![]));
        assert_eq!(found.len(), 1);
        // r1 through the chain s2 -> s1; r2 has an inline origin that wins
        // over its nested one.
        assert_eq!(found[0].total, 1);
        assert!(found[0].places[0].1.contains("r1"), "{:?}", found[0].places);
    }

    #[test]
    fn loops_of_style_references_are_not_followed() {
        let head = vec![
            el(
                "styling",
                &[],
                vec![
                    el(
                        "style",
                        &[("xml:id", "a"), ("style", "b"), ("tts:extent", "200% 200%")],
                        vec![],
                    ),
                    el("style", &[("xml:id", "b"), ("style", "a")], vec![]),
                ],
            ),
            el(
                "layout",
                &[],
                vec![el("region", &[("xml:id", "r1"), ("style", "a")], vec![])],
            ),
        ];
        let (rules, ..) = run(V1_0, Profile::Text, tt(&[], head, vec![]));
        assert!(rules.is_empty(), "{rules:?}");
        // A long chain past MAX_CHAIN is not followed either.
        let ids: Vec<String> = (0..MAX_CHAIN + 5).map(|i| format!("s{i}")).collect();
        let mut styles = Vec::new();
        for i in 0..ids.len() {
            let mut a = vec![("xml:id", ids[i].as_str())];
            if i + 1 < ids.len() {
                a.push(("style", ids[i + 1].as_str()));
            } else {
                a.push(("tts:extent", "200% 200%"));
            }
            styles.push(el("style", &a, vec![]));
        }
        let head = vec![
            el("styling", &[], styles),
            el(
                "layout",
                &[],
                vec![el("region", &[("xml:id", "r1"), ("style", "s0")], vec![])],
            ),
        ];
        let (rules, ..) = run(V1_0, Profile::Text, tt(&[], head, vec![]));
        assert!(rules.is_empty(), "{rules:?}");
    }

    /// covers: IMSC1:1.0:7.4/ParagraphLineHeight, IMSC1:1.0:7.4/LineHeightNormal,
    /// IMSC1:1.1:8.4.6/ParagraphLineHeight
    /// A chain resolved part way first gives the same as resolved whole.
    #[test]
    fn style_chains_do_not_depend_on_resolution_order() {
        let ids: Vec<String> = (0..MAX_CHAIN + 5).map(|i| format!("s{i}")).collect();
        let mut styles = Vec::new();
        for i in 0..ids.len() {
            let mut a = vec![("xml:id", ids[i].as_str())];
            if i + 1 < ids.len() {
                a.push(("style", ids[i + 1].as_str()));
            } else {
                a.push(("tts:extent", "200% 200%"));
            }
            styles.push(el("style", &a, vec![]));
        }
        // r0 is past MAX_CHAIN and not judged; r1, from s10, is near
        // enough to the end and is past the root container, whichever
        // region is resolved first.
        for order in [["s0", "s10"], ["s10", "s0"]] {
            let head = vec![
                el("styling", &[], styles.clone()),
                el(
                    "layout",
                    &[],
                    vec![
                        el("region", &[("xml:id", "a"), ("style", order[0])], vec![]),
                        el("region", &[("xml:id", "b"), ("style", order[1])], vec![]),
                    ],
                ),
            ];
            let (_, found, _) = run(V1_0, Profile::Text, tt(&[], head, vec![]));
            assert_eq!(found.len(), 1, "{order:?}");
            assert_eq!(found[0].total, 1, "{order:?}");
        }
    }

    /// TTML2 §10.4.4.2: under 1.1 a region takes tts:extent, tts:origin and
    /// tts:position it does not specify from the initial elements.
    #[test]
    fn region_geometry_from_initial_elements() {
        let doc = |ed,
                   initial: &[(&'static str, &'static str)],
                   region: &[(&'static str, &'static str)]| {
            let mut ra = vec![("xml:id", "r1")];
            ra.extend_from_slice(region);
            let head = vec![
                el("styling", &[], vec![el("initial", initial, vec![])]),
                el("layout", &[], vec![el("region", &ra, vec![])]),
            ];
            run(ed, Profile::Text, tt(&[], head, vec![])).0
        };
        let outside = vec!["RegionOutsideRootContainer"];
        // Without the initial extent the region would be the whole root
        // container from 10% 80%: within with it.
        let r = doc(
            V1_1,
            &[("tts:extent", "80% 10%")],
            &[("tts:origin", "10% 80%")],
        );
        assert!(r.is_empty(), "{r:?}");
        // The initial extent puts the region past the bottom edge.
        let r = doc(
            V1_1,
            &[("tts:extent", "80% 30%")],
            &[("tts:origin", "10% 80%")],
        );
        assert_eq!(r, outside);
        // The initial origin, with the region's own extent.
        let r = doc(
            V1_1,
            &[("tts:origin", "50% 50%")],
            &[("tts:extent", "60% 10%")],
        );
        assert_eq!(r, outside);
        let r = doc(
            V1_1,
            &[("tts:origin", "10% 10%")],
            &[("tts:extent", "60% 10%")],
        );
        assert!(r.is_empty(), "{r:?}");
        // The initial position, when the region has no origin.
        let r = doc(
            V1_1,
            &[("tts:position", "right -5% top")],
            &[("tts:extent", "80% 20%")],
        );
        assert_eq!(r, outside);
        // Not over the region's own origin.
        let r = doc(
            V1_1,
            &[("tts:position", "right -5% top")],
            &[("tts:origin", "0% 0%"), ("tts:extent", "80% 20%")],
        );
        assert!(r.is_empty(), "{r:?}");
        // The region's own values win.
        let r = doc(
            V1_1,
            &[("tts:extent", "80% 30%")],
            &[("tts:origin", "10% 80%"), ("tts:extent", "80% 10%")],
        );
        assert!(r.is_empty(), "{r:?}");
    }

    #[test]
    fn line_height_of_paragraphs() {
        let p = |a: &[(&'static str, &'static str)]| el("div", &[], vec![el("p", a, vec![])]);
        // 1.0: not from the initial value; normal set is LineHeightNormal.
        let (rules, ..) = run(V1_0, Profile::Text, tt(&[], vec![], vec![p(&[])]));
        assert_eq!(rules, ["ParagraphLineHeight"]);
        let (rules, ..) = run(
            V1_0,
            Profile::Text,
            tt(&[], vec![], vec![p(&[("tts:lineHeight", "normal")])]),
        );
        assert_eq!(rules, ["LineHeightNormal"]);
        let (rules, ..) = run(
            V1_0,
            Profile::Text,
            tt(&[], vec![], vec![p(&[("tts:lineHeight", "125%")])]),
        );
        assert!(rules.is_empty());
        // Inherited from a region, or a referenced style.
        let head = vec![
            el(
                "styling",
                &[],
                vec![el(
                    "style",
                    &[("xml:id", "s"), ("tts:lineHeight", "120%")],
                    vec![],
                )],
            ),
            el(
                "layout",
                &[],
                vec![
                    el("region", &[("xml:id", "r1"), ("style", "s")], vec![]),
                    el("region", &[("xml:id", "r2")], vec![]),
                ],
            ),
        ];
        let body = vec![
            el("div", &[("region", "r1")], vec![el("p", &[], vec![])]),
            el(
                "div",
                &[("region", "r2")],
                vec![el("p", &[("style", "s")], vec![])],
            ),
            el("div", &[("region", "r2")], vec![el("p", &[], vec![])]),
            // In no region: not presented.
            el("div", &[], vec![el("p", &[], vec![])]),
        ];
        let (_, found, _) = run(V1_0, Profile::Text, tt(&[], head, body));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].total, 1);
        // 1.1: normal, from anywhere; an initial element counts.
        let (rules, ..) = run(
            V1_1,
            Profile::Text,
            tt(&[], vec![], vec![p(&[("tts:lineHeight", "normal")])]),
        );
        assert_eq!(rules, ["ParagraphLineHeight"]);
        let head = vec![el(
            "styling",
            &[],
            vec![el("initial", &[("tts:lineHeight", "120%")], vec![])],
        )];
        let (rules, ..) = run(V1_1, Profile::Text, tt(&[], head, vec![p(&[])]));
        assert!(rules.is_empty(), "{rules:?}");
        // Not under the Image Profile.
        let (rules, ..) = run(V1_1, Profile::Image, tt(&[], vec![], vec![p(&[])]));
        assert!(rules.is_empty());
    }

    /// covers: IMSC1:1.0:7.4/TextOutlineTooThick, IMSC1:1.1:8.4.10/TextOutlineTooThick
    #[test]
    fn text_outline_against_font_size() {
        let span = |p: &[(&'static str, &'static str)], s: &[(&'static str, &'static str)]| {
            el(
                "div",
                &[],
                vec![el(
                    "p",
                    &[&[("tts:lineHeight", "100%")], p].concat(),
                    vec![el("span", s, vec![])],
                )],
            )
        };
        for (ed, p, s, bad) in [
            (V1_0, vec![], vec![("tts:textOutline", "black 10%")], false),
            (V1_0, vec![], vec![("tts:textOutline", "black 11%")], true),
            (V1_0, vec![], vec![("tts:textOutline", "0.1em")], false),
            // 1c is the initial font size: 0.11c is more than a tenth.
            (V1_0, vec![], vec![("tts:textOutline", "0.11c")], true),
            // On the p, inherited by the span, then the span's font size
            // doubles: the outline stays.
            (
                V1_0,
                vec![("tts:fontSize", "50%"), ("tts:textOutline", "10%")],
                vec![("tts:fontSize", "200%")],
                false,
            ),
            (
                V1_0,
                vec![("tts:textOutline", "10%")],
                vec![("tts:fontSize", "50%")],
                true,
            ),
            // px against an unknown root: not judged.
            (V1_0, vec![], vec![("tts:textOutline", "2px")], false),
            (V1_1, vec![], vec![("tts:textOutline", "red 20% 0px")], true),
            (V1_1, vec![], vec![("tts:textOutline", "none")], false),
        ] {
            let (rules, ..) = run(ed, Profile::Text, tt(&[], vec![], vec![span(&p, &s)]));
            assert_eq!(
                rules.contains(&"TextOutlineTooThick"),
                bad,
                "{ed:?} {p:?} {s:?}: {rules:?}"
            );
        }
        // With a root of 640 by 480 and 15 rows, 1c is 32px.
        let (rules, ..) = run(
            V1_0,
            Profile::Text,
            tt(
                &[("tts:extent", "640px 480px")],
                vec![],
                vec![span(&[], &[("tts:textOutline", "4px")])],
            ),
        );
        assert_eq!(rules, ["TextOutlineTooThick"]);
        let (rules, ..) = run(
            V1_0,
            Profile::Text,
            tt(
                &[("tts:extent", "640px 480px")],
                vec![],
                vec![span(&[], &[("tts:textOutline", "3px")])],
            ),
        );
        assert!(rules.is_empty());
    }

    /// covers: IMSC1:1.1:8.4.9/RubyAlignValue
    #[test]
    fn ruby_align_of_ruby_containers() {
        let ruby = |a: &[(&'static str, &'static str)]| {
            el(
                "div",
                &[],
                vec![el(
                    "p",
                    &[("tts:lineHeight", "100%")],
                    vec![el(
                        "span",
                        &[&[("tts:ruby", "container")], a].concat(),
                        vec![
                            el("span", &[("tts:ruby", "base")], vec![]),
                            el("span", &[("tts:ruby", "text")], vec![]),
                        ],
                    )],
                )],
            )
        };
        let (rules, ..) = run(V1_1, Profile::Text, tt(&[], vec![], vec![ruby(&[])]));
        assert!(rules.is_empty(), "{rules:?}");
        let (rules, ..) = run(
            V1_1,
            Profile::Text,
            tt(&[], vec![], vec![ruby(&[("tts:rubyAlign", "spaceAround")])]),
        );
        assert!(rules.is_empty(), "{rules:?}");
        let (rules, ..) = run(
            V1_1,
            Profile::Text,
            tt(&[], vec![], vec![ruby(&[("tts:rubyAlign", "start")])]),
        );
        assert_eq!(rules, ["RubyAlignValue"]);
        // From an initial element.
        let head = vec![el(
            "styling",
            &[],
            vec![el("initial", &[("tts:rubyAlign", "withBase")], vec![])],
        )];
        let (rules, ..) = run(V1_1, Profile::Text, tt(&[], head, vec![ruby(&[])]));
        assert_eq!(rules, ["RubyAlignValue"]);
        // Ruby text takes half the size of its container: an outline of a
        // tenth of the container is a fifth of the text.
        let body = vec![el(
            "div",
            &[],
            vec![el(
                "p",
                &[("tts:lineHeight", "100%")],
                vec![el(
                    "span",
                    &[("tts:ruby", "container"), ("tts:textOutline", "0.1c")],
                    vec![el("span", &[("tts:ruby", "text")], vec![])],
                )],
            )],
        )];
        let (rules, ..) = run(V1_1, Profile::Text, tt(&[], vec![], body));
        assert_eq!(rules, ["TextOutlineTooThick"]);
    }

    #[test]
    fn image_sizes_come_from_the_region_or_the_image_element() {
        let head = vec![el(
            "layout",
            &[],
            vec![
                el(
                    "region",
                    &[("xml:id", "r1"), ("tts:extent", "200px 100px")],
                    vec![],
                ),
                el(
                    "region",
                    &[("xml:id", "r2"), ("tts:extent", "50% 10%")],
                    vec![],
                ),
            ],
        )];
        let body = vec![
            el(
                "div",
                &[("region", "r1"), ("smpte:backgroundImage", "a.png")],
                vec![],
            ),
            // Not in px: ImageProfileRegionExtent.
            el(
                "div",
                &[("region", "r2"), ("smpte:backgroundImage", "b.png")],
                vec![],
            ),
            el("div", &[("smpte:backgroundImage", "#frag")], vec![]),
        ];
        let (rules, _, images) = run(
            V1_0,
            Profile::Image,
            tt(&[("tts:extent", "1920px 1080px")], head.clone(), body),
        );
        assert!(rules.is_empty(), "{rules:?}");
        assert_eq!(images.len(), 1);
        assert_eq!(
            (
                images[0].uri.as_str(),
                images[0].width,
                images[0].height,
                images[0].element
            ),
            ("a.png", 200.0, 100.0, false)
        );
        // 1.1 image elements.
        let body = vec![
            el(
                "div",
                &[("region", "r1")],
                vec![el(
                    "image",
                    &[("src", "a.png"), ("tts:extent", "200px 100px")],
                    vec![],
                )],
            ),
            el(
                "div",
                &[("region", "r1")],
                vec![el(
                    "image",
                    &[("src", "b.png"), ("tts:extent", "201px 100px")],
                    vec![],
                )],
            ),
            el(
                "div",
                &[("region", "r1")],
                vec![el("image", &[("src", "c.png")], vec![])],
            ),
        ];
        let (_, found, images) = run(
            V1_1,
            Profile::Image,
            tt(&[("tts:extent", "1920px 1080px")], head, body),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rule.name, "ImageElementExtent");
        assert_eq!(found[0].total, 2);
        assert_eq!(images.len(), 2);
        assert!(images.iter().all(|i| i.element));
    }

    #[test]
    fn hostile_documents_stay_bounded() {
        // Styles each referencing all before it, in a chain just short of
        // MAX_CHAIN: some 2^60 paths, memoized.
        let n = MAX_CHAIN - 4;
        let ids: Vec<String> = (0..n).map(|i| format!("s{i}")).collect();
        let refs: Vec<String> = (0..n)
            .map(|i| ids[i.saturating_sub(MAX_REFS)..i].join(" "))
            .collect();
        let last = ids[n - 1].clone();
        let styles: Vec<Node> = (0..n)
            .map(|i| {
                el(
                    "style",
                    &[("xml:id", ids[i].as_str()), ("style", refs[i].as_str())],
                    vec![],
                )
            })
            .collect();
        // Deep nesting, then siblings in more regions than the cache holds.
        let regions: Vec<Node> = (0..8)
            .map(|i| {
                el(
                    "region",
                    &[(
                        "xml:id",
                        ["r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7"][i],
                    )],
                    vec![],
                )
            })
            .collect();
        let mut inner: Vec<Node> = (0..50)
            .map(|i| {
                el(
                    "p",
                    &[
                        (
                            "region",
                            ["r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7"][i % 8],
                        ),
                        ("style", last.as_str()),
                    ],
                    vec![],
                )
            })
            .collect();
        for _ in 0..200 {
            inner = vec![el("div", &[], inner)];
        }
        let doc = tt(
            &[],
            vec![el("styling", &[], styles), el("layout", &[], regions)],
            inner,
        );
        let (_, found, _) = run(V1_0, Profile::Text, doc);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].total, 50);
    }
}
