//! A reading of the TTML timing model, for ST 2067-2 §6.3.3 and the sparse
//! timed text annex (2013, 2016 Annex E; 2020 Annex D): the active
//! intervals of the elements of the body of a timed text document.
//!
//! The document is read as TTML1 §10 lays out timing, with the SMIL
//! semantics it refers to, for the subset TTML uses:
//!
//! - **Time containers** (§10.2.4): in a `par` container (the default) the
//!   `begin` and `end` of each child are offsets from the container's
//!   begin; in a `seq` container from the active end of the previous timed
//!   sibling (the container's begin for the first), as TTML1 Annex N.2.2
//!   gives the reference begin of a time expression. A child of a `seq`
//!   whose previous sibling never ends never begins. Every element is cut
//!   off at the end of its parent.
//! - **Active duration**: from `end` and `dur`, the lesser when both are
//!   given (§10.2.3); `indefinite` is no end.
//! - **Implicit durations** (§10.4): an anonymous span (text), a `br`, a
//!   `set` or a `span` whose children are only text is indefinite in a
//!   `par` container and zero in a `seq` container; a `body`, `div`, `p`
//!   or other `span` ends, in a `par` container, when the last of its
//!   timed children ends (endsync "all": indefinite when one of them is),
//!   and in a `seq` container when its last child ends. TTML2 (§12.4),
//!   which ST 2067-2:2020 reaches through IMSC 1.1, gives `animate`,
//!   `audio` and `image` the same implicit duration as an anonymous span;
//!   an `image` shows content. TTML1 has none of these elements, so
//!   reading them does not change a TTML1 document.
//! - **Time bases** (§6.2.11, Annex N): `media` time expressions are
//!   seconds of media time. With `smpte`, the clock-time expressions are
//!   ST 12-1 time codes, read in continuous marker mode as the synthetic
//!   SMPTE time base of Annex N.3 (frames counted at ttp:frameRate, less
//!   the frames ttp:dropMode drops, over the effective frame rate); in
//!   discontinuous marker mode they are markers that have no place on a
//!   timeline, and the document is not evaluated. With `clock`, they are
//!   seconds of the day (Annex N.1) and absolute: §10.4 makes them
//!   wall-clock times, and the Annex N.1 relation has no reference begin,
//!   so a `begin` or `end` is a time of day whatever its parent, while a
//!   `dur` still counts from the element's begin. Offset-time under
//!   `smpte`, and frames under `clock`, are not defined, so a document
//!   that uses them is not evaluated.
//!
//! That is the reading of the later TTML1 editions (the Third Edition of
//! 2018 is read; its Annex N is non-normative) and TTML2. ST 2067-2:2013
//! cites TTML 1.0, the Recommendation of 18 November 2010, which differs,
//! and [`Reading::Ttml10`] follows it:
//!
//! - A `span` is a time container whatever it holds, its text anonymous
//!   spans (§7.1.6, §10.4); only the later editions give a span of text
//!   alone the implicit duration of text.
//! - `br` has no timing attributes (§7.1.7) and no implicit duration
//!   (§10.4): it is not a timed element, and what it holds belongs to its
//!   parent's time container. `image`, `animate` and `audio` do not exist.
//! - `set` has no implicit duration in §10.4, and SMIL 2.1, which TTML 1.0
//!   leaves it to, is not read: a `set` with neither `end` nor `dur` is
//!   not evaluated ([`NotEvaluated::LeftToSmil`]), unless its duration
//!   cannot change the timing: its parent, or a `par` ancestor its parent
//!   ends within, has an `end` or `dur` that gives a time. Likewise a
//!   `dur` of zero, which only the later editions permit ("a deliberate
//!   divergence from SMIL 2.1").
//! - No endsync default is named (the later editions name `all`); SMIL
//!   2.1's applies, and a container is read as ending with the last of its
//!   children to end, which is what `all` gives for children that all
//!   begin, as the children of a TTML container do.
//! - A frame is one of ttp:frameRate divisions of a second of media time
//!   and a sub-frame one of ttp:subFrameRate divisions of a frame (§6.2.4,
//!   §6.2.9); the multiplier gives the effective frame rate, which only
//!   sets the default tick rate (§6.2.5, §6.2.10). The later editions
//!   count frames at the effective frame rate (Annex N.2).
//! - Under `clock`, frames are divisions of a second of the clock, the
//!   "media time" of that time base (§6.2.11); the later editions make
//!   them an error. Under `smpte` in continuous marker mode (the default,
//!   §6.2.6) every time expression is an offset (§10.4): the fraction of a
//!   clock-time and the offset-time form are read, which the later
//!   editions leave undefined; a time code's frames count as §6.2.3 gives
//!   them, over the effective frame rate.
//!
//! Text that is only XML white space (also when written as a character
//! reference) makes no anonymous span, so the line breaks between the
//! elements of a paragraph do not count as content.
//!
//! Times are kept on a grid of whole nanoseconds: each begin and end is
//! rounded to it as it is worked out, so that the same frame reached by
//! different sums (a begin plus a dur, an offset from a parent) is the same
//! time, and back-to-back content does not overlap by a rounding error.
//!
//! A document with a time expression that cannot be read, more than
//! [`MAX_ELEMENTS`] nodes (elements and anonymous spans) or more than
//! [`MAX_DEPTH`] levels is not evaluated.

const TT_NS: &str = "http://www.w3.org/ns/ttml";
const TTP_NS: &str = "http://www.w3.org/ns/ttml#parameter";
const SMPTE_NS: &str = "http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt";

/// Most nodes read: elements and anonymous spans.
pub const MAX_ELEMENTS: usize = 100_000;
/// Most nested elements.
pub const MAX_DEPTH: usize = 64;
/// Latest time accepted, in seconds (about 31 years).
const MAX_SECONDS: f64 = 1.0e9;

/// Why a document's timing was not evaluated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotEvaluated {
    /// The document is not well-formed XML or has no `tt` root.
    NotTtml,
    /// The `smpte` time base in discontinuous marker mode: its times are
    /// markers, not places on a timeline.
    DiscontinuousMarkers,
    /// A time expression or timing parameter that cannot be read.
    Expression(String),
    /// More elements or levels than are read.
    TooLarge,
    /// Under TTML 1.0 (2010), what the document's timing rests on that
    /// TTML 1.0 leaves to SMIL 2.1, which imferno does not read.
    LeftToSmil(&'static str),
}

impl std::fmt::Display for NotEvaluated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotEvaluated::NotTtml => f.write_str("the document is not a TTML document"),
            NotEvaluated::DiscontinuousMarkers => f.write_str(
                "the document uses the smpte time base in discontinuous marker mode, whose times \
                 are markers rather than places on a timeline",
            ),
            NotEvaluated::Expression(e) => write!(f, "the time expression '{e}' cannot be read"),
            NotEvaluated::TooLarge => write!(
                f,
                "the document has more than {MAX_ELEMENTS} nodes, including anonymous spans, or \
                 more than {MAX_DEPTH} levels of elements"
            ),
            NotEvaluated::LeftToSmil(what) => write!(
                f,
                "the document has {what}, which TTML 1.0 (2010), the edition ST 2067-2:2013 \
                 cites, leaves to SMIL 2.1, and imferno does not read SMIL 2.1"
            ),
        }
    }
}

/// The time base of a document (TTML1 §6.2.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeBase {
    Media,
    /// `smpte`, read in continuous marker mode. `marker_mode_given` tells
    /// whether the document says so: without a ttp:markerMode the mode is
    /// the default of the TTML edition that applies (continuous in TTML
    /// 1.0 of 2010, discontinuous in the later editions), which the caller
    /// decides.
    Smpte {
        marker_mode_given: bool,
    },
    /// `clock`: times of day.
    Clock,
}

impl TimeBase {
    /// The value of ttp:timeBase.
    pub fn name(self) -> &'static str {
        match self {
            TimeBase::Media => "media",
            TimeBase::Smpte { .. } => "smpte",
            TimeBase::Clock => "clock",
        }
    }
}

/// The TTML text the timing model follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reading {
    /// TTML 1.0, the W3C Recommendation of 18 November 2010, which ST
    /// 2067-2:2013 cites (through ST 2052-1:2010). See the module
    /// documentation for where it differs from the later editions.
    Ttml10,
    /// The later TTML1 editions (the Third Edition of 2018 is read), and
    /// TTML2 for the elements it adds.
    #[default]
    Later,
}

impl Reading {
    /// The reading for a timed text document under `ed`: TTML 1.0 (2010)
    /// under ST 2067-2:2013, the later editions under 2016 (TTML1 through
    /// IMSC 1.0) and 2020 (TTML2 through IMSC 1.1).
    pub fn for_edition(ed: crate::catalogue::st2067_2::St2067_2Edition) -> Reading {
        if ed == crate::catalogue::st2067_2::St2067_2Edition::V2013 {
            Reading::Ttml10
        } else {
            Reading::Later
        }
    }
}

/// An element that is active from `begin` and never ends.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenEnded {
    /// The element, e.g. `p xml:id="c1"`, or `text of p` for an anonymous
    /// span.
    pub element: String,
    pub begin: f64,
}

/// The active intervals of a document, in seconds of document time.
#[derive(Debug, Clone, PartialEq)]
pub struct Timing {
    pub time_base: TimeBase,
    /// The time after which no element of the body is active, as far as
    /// the ends are fixed: an element that never ends counts from its
    /// begin (see [`Timing::open_ended`]). `None` when no element is ever
    /// active.
    pub last: Option<f64>,
    /// The first element, in document order, that is active and never
    /// ends. An element that shows content (text or an image) is preferred;
    /// then a leaf that shows none (`br`, `set`, ...); a container only
    /// when no leaf is, and then the deepest.
    pub open_ended: Option<OpenEnded>,
    /// When content is shown: the union of the active intervals of the
    /// anonymous spans (text), the `image` elements and the `div` elements
    /// with a background image, sorted; an end of `None` never comes.
    pub content: Vec<(f64, Option<f64>)>,
}

impl Timing {
    /// Whether content is shown at some time in `[from, to)`. `from` and
    /// `to` are put on the whole-nanosecond grid of the document's times,
    /// so that a Resource that starts at the frame where content ends does
    /// not play it.
    pub fn shows_content_in(&self, from: f64, to: f64) -> bool {
        let (from, to) = (snap(from), snap(to));
        self.content
            .iter()
            .any(|(b, e)| *b < to && e.is_none_or(|e| e > from))
    }
}

/// ttp:dropMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DropMode {
    NonDrop,
    Ntsc,
    Pal,
}

/// The timing parameters of the root element.
#[derive(Debug, Clone, Copy)]
struct Params {
    /// ttp:frameRate.
    base_frame_rate: f64,
    /// Frames per second: ttp:frameRate times ttp:frameRateMultiplier.
    frame_rate: f64,
    sub_frame_rate: f64,
    tick_rate: f64,
    time_base: TimeBase,
    drop: DropMode,
    reading: Reading,
}

impl Default for Params {
    fn default() -> Self {
        // TTML1 §6.2: frameRate 30, subFrameRate 1, tickRate 1 when no
        // frameRate is given.
        Params {
            base_frame_rate: 30.0,
            frame_rate: 30.0,
            sub_frame_rate: 1.0,
            tick_rate: 1.0,
            time_base: TimeBase::Media,
            drop: DropMode::NonDrop,
            reading: Reading::Later,
        }
    }
}

fn number(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn digits(s: &str) -> Option<f64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    number(s)
}

/// A clock-time expression in its parts.
struct ClockTime {
    hours: f64,
    minutes: f64,
    /// Seconds, with the fraction when there is one.
    seconds: f64,
    fraction: bool,
    frames: f64,
    sub_frames: f64,
    with_frames: bool,
}

fn clock_time(v: &str) -> Option<ClockTime> {
    // hours ":" minutes ":" seconds (fraction | ":" frames ("." sub-frames)?)?
    let parts: Vec<&str> = v.split(':').collect();
    let (h, m, rest, frames) = match parts.as_slice() {
        [h, m, s] => (*h, *m, *s, None),
        [h, m, s, f] => (*h, *m, *s, Some(*f)),
        _ => return None,
    };
    if h.len() < 2 || m.len() != 2 {
        return None;
    }
    let (hours, minutes) = (digits(h)?, digits(m)?);
    let mut t = ClockTime {
        hours,
        minutes,
        seconds: 0.0,
        fraction: false,
        frames: 0.0,
        sub_frames: 0.0,
        with_frames: frames.is_some(),
    };
    match frames {
        None => {
            let (whole, frac) = rest.split_once('.').unwrap_or((rest, ""));
            if whole.len() != 2 || (rest.contains('.') && frac.is_empty()) {
                return None;
            }
            t.fraction = rest.contains('.');
            t.seconds = number(rest)?;
        }
        Some(f) => {
            if rest.len() != 2 {
                return None;
            }
            let (fr, sub) = f.split_once('.').map_or((f, None), |(a, b)| (a, Some(b)));
            t.seconds = digits(rest)?;
            t.frames = digits(fr)?;
            t.sub_frames = match sub {
                Some(s) => digits(s)?,
                None => 0.0,
            };
        }
    }
    (minutes < 60.0 && t.seconds < 61.0).then_some(t)
}

/// A TTML time expression, in seconds of the document's time base.
///
/// Under TTML 1.0 (2010) a frame is one of ttp:frameRate divisions of a
/// second of media time, and a sub-frame one of ttp:subFrameRate divisions
/// of a frame (§6.2.4, §6.2.9; the multiplier only gives the effective
/// frame rate, which sets the default tick rate, §6.2.5, §6.2.10), in the
/// clock time base too, whose "media time" is the real-time clock
/// (§6.2.11); and every time expression of the smpte time base in
/// continuous marker mode is an offset (§10.4), the fraction and the
/// offset-time form included. The later editions count frames at the
/// effective frame rate (Annex N.2), and leave frames under clock, and the
/// fraction and offset-time under smpte, undefined (§10.3.1).
fn time_expression(value: &str, p: &Params) -> Option<f64> {
    let v = value.trim();
    let ttml10 = p.reading == Reading::Ttml10;
    // Frames per second of media time, for the frames of a media or clock
    // time expression.
    let per_second = if ttml10 {
        p.base_frame_rate
    } else {
        p.frame_rate
    };
    let secs = if v.contains(':') {
        let t = clock_time(v)?;
        let whole = t.hours * 3600.0 + t.minutes * 60.0;
        match p.time_base {
            TimeBase::Media => {
                whole + t.seconds + (t.frames + t.sub_frames / p.sub_frame_rate) / per_second
            }
            TimeBase::Clock if ttml10 => {
                whole + t.seconds + (t.frames + t.sub_frames / p.sub_frame_rate) / per_second
            }
            // Annex N.1: frames do not apply.
            TimeBase::Clock if t.with_frames => return None,
            TimeBase::Clock => whole + t.seconds,
            // §10.3.1 (later editions): the fraction is not defined under
            // smpte. Annex N.3, and under TTML 1.0 §6.2.3 and §6.2.5:
            // frames counted at frameRate, less the dropped ones, over the
            // effective frame rate.
            TimeBase::Smpte { .. } => {
                if (t.fraction && !ttml10) || t.frames >= p.base_frame_rate {
                    return None;
                }
                let (h, m, s, f) = (t.hours, t.minutes, t.seconds, t.frames);
                // A frame code the drop mode drops is invalid (Annex N.3).
                let dropped_code = match p.drop {
                    DropMode::NonDrop => false,
                    DropMode::Ntsc => s == 0.0 && m % 10.0 != 0.0 && f < 2.0,
                    DropMode::Pal => s == 0.0 && m % 2.0 == 0.0 && m % 20.0 != 0.0 && f < 4.0,
                };
                if dropped_code {
                    return None;
                }
                let dropped = match p.drop {
                    DropMode::NonDrop => 0.0,
                    DropMode::Ntsc => (h * 54.0 + m - (m / 10.0).floor()) * 2.0,
                    DropMode::Pal => (h * 27.0 + (m / 2.0).floor() - (m / 20.0).floor()) * 4.0,
                };
                let counted = (whole + s) * p.base_frame_rate + f;
                (counted - dropped + t.sub_frames / p.sub_frame_rate) / p.frame_rate
            }
        }
    } else {
        // offset-time: time-count fraction? metric. §10.3.1 of the later
        // editions: not defined under smpte; TTML 1.0 §10.4 makes it an
        // offset there as in the media time base.
        if matches!(p.time_base, TimeBase::Smpte { .. }) && !ttml10 {
            return None;
        }
        let split = v.find(|c: char| c.is_ascii_alphabetic())?;
        let (count, metric) = v.split_at(split);
        let count = number(count)?;
        match metric {
            "h" => count * 3600.0,
            "m" => count * 60.0,
            "s" => count,
            "ms" => count / 1000.0,
            "f" if p.time_base == TimeBase::Clock && !ttml10 => return None,
            "f" => count / per_second,
            "t" => count / p.tick_rate,
            _ => return None,
        }
    };
    (secs.is_finite() && (0.0..=MAX_SECONDS).contains(&secs)).then_some(secs)
}

/// The timing parameters of the root element `tt`, read as `reading`
/// gives.
fn root_params(attrs: &[TAttr], reading: Reading) -> Result<Params, NotEvaluated> {
    let mut frame_rate: Option<f64> = None;
    let mut multiplier = 1.0;
    let mut sub_frame_rate = 1.0;
    let mut tick_rate: Option<f64> = None;
    let mut time_base = "media".to_string();
    let mut marker_mode: Option<String> = None;
    let mut drop = DropMode::NonDrop;
    for a in attrs {
        if a.ns != TTP_NS {
            continue;
        }
        let value = a.raw.trim().to_string();
        let bad = || NotEvaluated::Expression(value.clone());
        match a.local {
            "frameRate" => frame_rate = Some(digits(&value).filter(|v| *v > 0.0).ok_or_else(bad)?),
            "frameRateMultiplier" => {
                let mut it = value.split_whitespace();
                let (n, d) = (it.next().and_then(digits), it.next().and_then(digits));
                match (n, d, it.next()) {
                    (Some(n), Some(d), None) if n > 0.0 && d > 0.0 => multiplier = n / d,
                    _ => return Err(bad()),
                }
            }
            "subFrameRate" => {
                sub_frame_rate = digits(&value).filter(|v| *v > 0.0).ok_or_else(bad)?
            }
            "tickRate" => tick_rate = Some(digits(&value).filter(|v| *v > 0.0).ok_or_else(bad)?),
            "timeBase" => time_base = value.clone(),
            "markerMode" => marker_mode = Some(value.clone()),
            "dropMode" => {
                drop = match value.as_str() {
                    "nonDrop" => DropMode::NonDrop,
                    "dropNTSC" => DropMode::Ntsc,
                    "dropPAL" => DropMode::Pal,
                    _ => return Err(bad()),
                }
            }
            _ => {}
        }
    }
    let time_base = match time_base.as_str() {
        "media" => TimeBase::Media,
        "clock" => TimeBase::Clock,
        "smpte" => match marker_mode.as_deref() {
            None => TimeBase::Smpte {
                marker_mode_given: false,
            },
            Some("continuous") => TimeBase::Smpte {
                marker_mode_given: true,
            },
            Some("discontinuous") => return Err(NotEvaluated::DiscontinuousMarkers),
            Some(other) => return Err(NotEvaluated::Expression(other.to_string())),
        },
        other => return Err(NotEvaluated::Expression(other.to_string())),
    };
    let base = frame_rate.unwrap_or(30.0);
    Ok(Params {
        base_frame_rate: base,
        frame_rate: base * multiplier,
        sub_frame_rate,
        // TTML1 §6.2.10: without a tickRate, the effective frame rate
        // (frameRate × frameRateMultiplier) × subFrameRate when a frameRate
        // is given, else 1.
        tick_rate: tick_rate.unwrap_or(if frame_rate.is_some() {
            base * multiplier * sub_frame_rate
        } else {
            1.0
        }),
        time_base,
        drop,
        reading,
    })
}

/// What a timed element is, for its implicit duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `body`, `div`, `p`: a time container.
    Container,
    /// `span`: a container when it has an element child, else like text.
    Span,
    /// An anonymous span, `br`, `set`, or (TTML2) `animate`, `audio` or
    /// `image`.
    Leaf,
}

/// A time given on an element: an offset or duration, or `indefinite`.
type Given = Option<Option<f64>>;

#[derive(Debug)]
struct Node {
    label: String,
    kind: Kind,
    begin: Option<f64>,
    end: Given,
    dur: Given,
    seq: bool,
    has_element_child: bool,
    /// A `p` or `span`: its text makes anonymous spans.
    holds_text: bool,
    content: bool,
    children: Vec<usize>,
    /// What the ISD construction needs (see [`tree`]).
    extra: Extra,
}

/// What [`tree`] keeps of a node besides its timing.
#[derive(Debug, Clone, Default)]
struct Extra {
    tag: Tag,
    at: usize,
    parent: Option<usize>,
    region: Option<Box<str>>,
    background_image: bool,
    image_child: bool,
    condition: bool,
    /// The node of the [`crate::mxf::ttml_model::Model`] it was read from
    /// ([`NO_SOURCE`] when read straight from the text).
    src: usize,
}

/// The `src` of a node read straight from the text of a document.
pub(crate) const NO_SOURCE: usize = usize::MAX;

/// The element a node of [`Tree`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Tag {
    Body,
    Div,
    P,
    Span,
    Br,
    /// An anonymous span.
    Text,
    /// A TTML2 image element.
    Image,
    /// `set`, or (TTML2) `animate` or `audio`.
    #[default]
    Other,
}

/// A timed node of the body, for the intermediate synchronic documents.
#[derive(Debug, Clone)]
pub(crate) struct TreeNode {
    pub(crate) tag: Tag,
    /// Byte offset of the start tag (of the parent, for an anonymous span).
    pub(crate) at: usize,
    pub(crate) parent: Option<usize>,
    /// The region attribute (in no namespace), trimmed.
    pub(crate) region: Option<Box<str>>,
    /// smpte:backgroundImage, in the SMPTE-TT namespace.
    pub(crate) background_image: bool,
    /// An image element of the TTML namespace is a child.
    pub(crate) image_child: bool,
    /// A condition attribute (in no namespace).
    pub(crate) condition: bool,
    /// The active interval, cut off at the ends of the ancestors; `None`
    /// when the element is never active (or only for no time).
    pub(crate) active: Option<(f64, Option<f64>)>,
    /// The node of the [`crate::mxf::ttml_model::Model`] it was read from:
    /// the element, or for an anonymous span its text; [`NO_SOURCE`] when
    /// read straight from the text.
    pub(crate) src: usize,
}

/// The active interval of a region element of head/layout.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RegionTime {
    /// `None` when never active.
    pub(crate) active: Option<(f64, Option<f64>)>,
    /// The begin, end and dur of the region could be read.
    pub(crate) read: bool,
}

/// The timed body of a document and the timing of its regions, for the
/// intermediate synchronic documents.
#[derive(Debug, Clone)]
pub(crate) struct Tree {
    /// In document order: a parent comes before its children.
    pub(crate) nodes: Vec<TreeNode>,
    /// The region elements of head/layout, in document order.
    pub(crate) regions: Vec<RegionTime>,
    /// A region element in body (an inline region, TTML2 §11.3.1.2).
    pub(crate) inline_region: bool,
}

impl Node {
    /// Whether the element is a time container whose implicit end follows
    /// its children, rather than a leaf.
    fn is_container(&self) -> bool {
        match self.kind {
            Kind::Container => true,
            Kind::Span => self.has_element_child,
            Kind::Leaf => false,
        }
    }
}

/// `t` on a grid of whole nanoseconds. Every time the timing model works
/// out (a begin, an end, an offset added to its reference) is snapped, so
/// that times reached by different sums are equal when they should be:
/// at 24 frames per second, a begin of 00:00:01:07 plus a dur of
/// 00:00:02:09 gives 3.666666666666667 and a begin of 00:00:03:16 gives
/// 3.6666666666666665, the same frame. No time expression is finer than a
/// nanosecond in practice (a tick rate or frame rate past 10^9 per
/// second); a time too large for the grid is left as it is.
pub(crate) fn snap(t: f64) -> f64 {
    let ns = t * 1e9;
    if ns.abs() < 9.0e15 {
        ns.round() / 1e9
    } else {
        t
    }
}

/// The lesser of two ends, `None` being never.
fn min_end(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Begin and end of `idx` (not yet cut off at its parent's end), and of
/// its descendants, into `out`; `None` for an element that never begins.
/// `reference` is the time its offsets count from.
///
/// With `clock` (the clock time base), a given `begin` or `end` is a time
/// of day, not an offset (TTML1 §10.4, Annex N.1); a `dur` still counts
/// from the element's begin.
fn resolve(
    nodes: &[Node],
    idx: usize,
    reference: Option<f64>,
    parent_seq: bool,
    clock: bool,
    out: &mut [Option<(f64, Option<f64>)>],
) -> Option<(f64, Option<f64>)> {
    let n = &nodes[idx];
    let Some(r) = reference else {
        for &c in &n.children {
            resolve(nodes, c, None, n.seq, clock, out);
        }
        return None;
    };
    // The time a given begin or end counts from.
    let base = if clock { 0.0 } else { r };
    let begin = n.begin.map_or(r, |b| snap(base + b));
    let container = n.is_container();
    // The children, always (the text of a span that is not a container
    // is active as the span is); their ends make the implicit end of a
    // container.
    let children_end = if n.seq {
        let mut prev = Some(begin);
        for &c in &n.children {
            prev = resolve(nodes, c, prev, true, clock, out).and_then(|(_, e)| e);
        }
        prev
    } else {
        let mut end = Some(begin);
        for &c in &n.children {
            if let Some((_, e)) = resolve(nodes, c, Some(begin), false, clock, out) {
                end = e.and_then(|e| end.map(|x: f64| x.max(e)));
            }
        }
        end
    };
    let implicit = if container {
        children_end
    } else if parent_seq {
        Some(begin)
    } else {
        None
    };
    let given_end = n.end.map(|e| e.map(|e| snap(base + e)));
    let given_dur = n.dur.map(|d| d.map(|d| snap(begin + d)));
    let end = match (given_end, given_dur) {
        (None, None) => implicit,
        (Some(a), None) | (None, Some(a)) => a,
        (Some(a), Some(b)) => min_end(a, b),
    };
    let resolved = (begin, end.map(|e| e.max(begin)));
    out[idx] = Some(resolved);
    Some(resolved)
}

/// Fill `t` from `idx` and its descendants, cut off at `window`. Of the
/// open-ended elements that show no content, the first leaf goes to
/// `open_leaf`, and the deepest container (the first of that depth) to
/// `open_container`, with its depth.
#[allow(clippy::too_many_arguments)]
fn emit(
    nodes: &[Node],
    resolved: &[Option<(f64, Option<f64>)>],
    idx: usize,
    depth: usize,
    window: (f64, Option<f64>),
    t: &mut Timing,
    open_leaf: &mut Option<OpenEnded>,
    open_container: &mut Option<(OpenEnded, usize)>,
) {
    let Some((b, e)) = resolved[idx] else {
        return;
    };
    let b = b.max(window.0);
    let e = min_end(e, window.1);
    if e.is_some_and(|e| e <= b) {
        return;
    }
    let n = &nodes[idx];
    let reach = e.unwrap_or(b);
    t.last = Some(t.last.map_or(reach, |l| l.max(reach)));
    if n.content {
        t.content.push((b, e));
    }
    if e.is_none() {
        let found = OpenEnded {
            element: n.label.clone(),
            begin: b,
        };
        if n.content {
            t.open_ended.get_or_insert(found);
        } else if n.is_container() {
            if open_container.as_ref().is_none_or(|(_, d)| depth > *d) {
                *open_container = Some((found, depth));
            }
        } else {
            open_leaf.get_or_insert(found);
        }
    }
    for &c in &n.children {
        emit(
            nodes,
            resolved,
            c,
            depth + 1,
            (b, e),
            t,
            open_leaf,
            open_container,
        );
    }
}

/// The union of `v`, sorted.
pub(crate) fn merge(mut v: Vec<(f64, Option<f64>)>) -> Vec<(f64, Option<f64>)> {
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, Option<f64>)> = Vec::new();
    for (b, e) in v {
        match out.last_mut() {
            Some(last) if last.1.is_none_or(|le| b <= le) => {
                last.1 = match (last.1, e) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    _ => None,
                };
            }
            _ => out.push((b, e)),
        }
    }
    out
}

/// What one reading of a document gives.
#[derive(Debug)]
pub(crate) struct Parsed {
    params: Params,
    nodes: Vec<Node>,
    body: Option<usize>,
    regions: Vec<RegionTime>,
    inline_region: bool,
}

/// The active intervals of the body of `doc` (see the module
/// documentation), read as the later TTML editions give them.
pub fn timing(doc: &str) -> Result<Timing, NotEvaluated> {
    timing_in(doc, Reading::Later)
}

/// [`timing`], read as `reading` gives.
pub fn timing_in(doc: &str, reading: Reading) -> Result<Timing, NotEvaluated> {
    parse_in(doc, reading).map(|p| timing_of(&p))
}

/// [`timing`] of a document already read.
pub(crate) fn timing_of(p: &Parsed) -> Timing {
    let Parsed {
        params,
        nodes,
        body,
        ..
    } = p;
    let mut t = Timing {
        time_base: params.time_base,
        last: None,
        open_ended: None,
        content: Vec::new(),
    };
    if let Some(body) = *body {
        let mut resolved = vec![None; nodes.len()];
        let clock = params.time_base == TimeBase::Clock;
        resolve(nodes, body, Some(0.0), false, clock, &mut resolved);
        let (mut open_leaf, mut open_container) = (None, None);
        emit(
            nodes,
            &resolved,
            body,
            0,
            (0.0, None),
            &mut t,
            &mut open_leaf,
            &mut open_container,
        );
        if t.open_ended.is_none() {
            t.open_ended = open_leaf.or(open_container.map(|(o, _)| o));
        }
        t.content = merge(std::mem::take(&mut t.content));
    }
    t
}

/// The timed body of `doc`, each node with its active interval cut off at
/// the ends of its ancestors, and the active intervals of the regions of
/// head/layout: a region is active from its begin (0 when it has none) to
/// its end or the end of its dur, the earlier, and without either never
/// ends (TTML1 §9.1.2, TTML2 §11.1.3: its times count from the begin of
/// the document; under the clock time base begin and end are times of
/// day). A region whose begin, end or dur cannot be read is kept with
/// `read` false.
#[cfg(test)]
pub(crate) fn tree(doc: &str) -> Result<Tree, NotEvaluated> {
    parse(doc).map(|p| tree_of(&p))
}

/// [`tree`] of a document already read.
pub(crate) fn tree_of(p: &Parsed) -> Tree {
    let Parsed {
        params,
        nodes,
        body,
        regions,
        inline_region,
    } = p;
    let mut active = vec![None; nodes.len()];
    if let Some(body) = *body {
        let mut resolved = vec![None; nodes.len()];
        let clock = params.time_base == TimeBase::Clock;
        resolve(nodes, body, Some(0.0), false, clock, &mut resolved);
        cut(nodes, &resolved, body, (0.0, None), &mut active);
    }
    let nodes = nodes
        .iter()
        .zip(active)
        .map(|(n, active)| TreeNode {
            tag: n.extra.tag,
            at: n.extra.at,
            parent: n.extra.parent,
            region: n.extra.region.clone(),
            background_image: n.extra.background_image,
            image_child: n.extra.image_child,
            condition: n.extra.condition,
            active,
            src: n.extra.src,
        })
        .collect();
    Tree {
        nodes,
        regions: regions.clone(),
        inline_region: *inline_region,
    }
}

/// The active interval of `idx` and its descendants, each cut off at
/// `window` (the interval of its parent), into `out`.
fn cut(
    nodes: &[Node],
    resolved: &[Option<(f64, Option<f64>)>],
    idx: usize,
    window: (f64, Option<f64>),
    out: &mut [Option<(f64, Option<f64>)>],
) {
    let Some((b, e)) = resolved[idx] else {
        return;
    };
    let b = b.max(window.0);
    let e = min_end(e, window.1);
    if e.is_some_and(|e| e <= b) {
        return;
    }
    out[idx] = Some((b, e));
    for &c in &nodes[idx].children {
        cut(nodes, resolved, c, (b, e), out);
    }
}

/// The begin, end and dur of a region element as its active interval
/// (see [`tree`]); `None` when one of them cannot be read, or when
/// `malformed`: an attribute of the element could not be read, which only
/// a document read straight from its text can have ([`parse`]; a model is
/// made only of a well-formed document).
fn region_time(
    attrs: &[TAttr],
    malformed: bool,
    params: &Params,
) -> Option<Option<(f64, Option<f64>)>> {
    // Nothing is read of a region with an attribute that cannot be read,
    // whatever the attributes that could be read give.
    if malformed {
        return None;
    }
    let (mut begin, mut end, mut dur): (Option<f64>, Given, Given) = (None, None, None);
    for a in attrs {
        if a.prefixed {
            continue;
        }
        let value = a.raw.trim().to_string();
        let given = |v: &str| -> Option<Given> {
            if v == "indefinite" {
                Some(Some(None))
            } else {
                Some(Some(Some(time_expression(v, params)?)))
            }
        };
        match a.local {
            "begin" => begin = Some(snap(time_expression(&value, params)?)),
            "end" => end = given(&value)?,
            "dur" => dur = given(&value)?,
            _ => {}
        }
    }
    let b = begin.unwrap_or(0.0);
    let end = end.map(|e| e.map(snap));
    let dur = dur.map(|d| d.map(|d| snap(b + d)));
    let e = match (end, dur) {
        (None, None) => None,
        (Some(a), None) | (None, Some(a)) => a,
        (Some(a), Some(c)) => min_end(a, c),
    };
    Some(if e.is_some_and(|e| e <= b) {
        None
    } else {
        Some((b, e))
    })
}

/// An attribute as the timing model reads it: its namespace (empty for
/// none), whether its name has a prefix, its local name and its value as
/// written (no references resolved).
#[derive(Debug, Clone, Copy)]
pub(crate) struct TAttr<'s> {
    pub(crate) ns: &'s str,
    pub(crate) prefixed: bool,
    pub(crate) local: &'s str,
    pub(crate) raw: &'s str,
}

/// Whether text shows something: a byte that is not XML white space.
pub(crate) fn text_shows(t: &str) -> bool {
    t.bytes()
        .any(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

/// Whether a reference in text shows something: a character reference to
/// XML white space is white space; any other reference (an entity, or a
/// character reference that cannot be read) is taken as content.
pub(crate) fn reference_shows(r: &quick_xml::events::BytesRef<'_>) -> bool {
    !matches!(r.resolve_char_ref(), Ok(Some(' ' | '\t' | '\r' | '\n')))
}

/// The timed nodes of the body and the regions of head/layout, read from
/// the elements and text of a document in document order: by [`parse`]
/// straight from its text, or from a [`crate::mxf::ttml_model::Model`].
/// The caller stops at the first error.
#[derive(Debug)]
pub(crate) struct Builder {
    reading: Reading,
    params: Params,
    seen_root: bool,
    depth: usize,
    /// Elements and anonymous spans read.
    elements: usize,
    nodes: Vec<Node>,
    /// Per open element of the body: the timed node it is, or `None` for an
    /// element that is not timed (its subtree is skipped).
    stack: Vec<Option<usize>>,
    body: Option<usize>,
    body_done: bool,
    /// The anonymous span the last text went into, while no element came
    /// between.
    text_span: Option<usize>,
    /// head and head/layout are open.
    in_head: bool,
    in_layout: bool,
    regions: Vec<RegionTime>,
    inline_region: bool,
    /// Under TTML 1.0, the `set` elements with neither `end` nor `dur`,
    /// whose duration TTML 1.0 leaves to SMIL 2.1 (see [`set_cannot_matter`]).
    open_sets: Vec<usize>,
}

/// Whether the duration of the `set` element `idx` cannot change the
/// timing: going up from its parent, each container is a `par` (a `seq`
/// would begin the next child when the set ends) whose end follows its
/// children, and that shows no content, up to one whose own `end` or `dur`
/// gives a time. That one ends at that time whatever the set does, and
/// the set and the containers in between end within it; a set shows
/// nothing, and a `par` container that ends later because of it holds
/// nothing more than the set in that time.
fn set_cannot_matter(nodes: &[Node], idx: usize) -> bool {
    let mut up = nodes[idx].extra.parent;
    while let Some(p) = up {
        let n = &nodes[p];
        if n.seq {
            return false;
        }
        if matches!(n.end, Some(Some(_))) || matches!(n.dur, Some(Some(_))) {
            return true;
        }
        if n.content || n.end.is_some() || n.dur.is_some() {
            return false;
        }
        up = n.extra.parent;
    }
    false
}

impl Builder {
    pub(crate) fn new() -> Self {
        Self::with(Reading::Later)
    }

    /// A builder that reads the timing as `reading` gives.
    pub(crate) fn with(reading: Reading) -> Self {
        Builder {
            reading,
            params: Params {
                reading,
                ..Params::default()
            },
            seen_root: false,
            depth: 0,
            elements: 0,
            nodes: Vec::new(),
            stack: Vec::new(),
            body: None,
            body_done: false,
            text_span: None,
            in_head: false,
            in_layout: false,
            regions: Vec::new(),
            inline_region: false,
            open_sets: Vec::new(),
        }
    }

    /// An element starts at byte offset `at`: `in_tt` when it is in the
    /// TTML namespace, `empty` for `<x/>`; `malformed` when one of its
    /// attributes could not be read (and is left out of `attrs`). `src`
    /// is the node of the model it is.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn start(
        &mut self,
        at: usize,
        in_tt: bool,
        local: &str,
        empty: bool,
        attrs: &[TAttr],
        malformed: bool,
        src: usize,
    ) -> Result<(), NotEvaluated> {
        self.text_span = None;
        self.elements += 1;
        if self.elements > MAX_ELEMENTS || self.depth >= MAX_DEPTH {
            return Err(NotEvaluated::TooLarge);
        }
        let depth = self.depth;
        if !self.seen_root {
            if !in_tt || local != "tt" {
                return Err(NotEvaluated::NotTtml);
            }
            self.seen_root = true;
            self.params = root_params(attrs, self.reading)?;
        }
        let params = self.params;
        // The regions of head/layout, as `ttml_style` reads them.
        match (depth, in_tt, local) {
            (1, true, "head") => self.in_head = !empty,
            (2, true, "layout") if self.in_head => self.in_layout = !empty,
            (3, true, "region") if self.in_layout => {
                let time = region_time(attrs, malformed, &params);
                self.regions.push(RegionTime {
                    active: time.flatten(),
                    read: time.is_some(),
                });
            }
            _ => {}
        }
        if in_tt && local == "region" && !self.stack.is_empty() {
            self.inline_region = true;
        }
        let starts_body =
            !self.body_done && self.body.is_none() && in_tt && local == "body" && depth == 1;
        let parent = self.stack.last().copied();
        let ttml10 = self.reading == Reading::Ttml10;
        // TTML 1.0 gives br no timing attributes (§7.1.7) and no implicit
        // duration (§10.4): it is not a timed element, and what it holds
        // (set, metadata) belongs to its parent's time container.
        if ttml10 && in_tt && local == "br" {
            if let Some(Some(p)) = parent {
                self.nodes[p].has_element_child = true;
                if !empty {
                    self.stack.push(Some(p));
                    self.depth += 1;
                }
                return Ok(());
            }
        }
        if starts_body || parent.is_some() {
            let nodes = &mut self.nodes;
            if let Some(Some(p)) = parent {
                nodes[p].has_element_child = true;
            }
            let kind = match local {
                _ if !in_tt => None,
                "body" if starts_body => Some(Kind::Container),
                "div" | "p" => Some(Kind::Container),
                // TTML 1.0 §10.4: a span is a time container whatever it
                // holds; its text is anonymous spans (§7.1.6).
                "span" if ttml10 => Some(Kind::Container),
                "span" => Some(Kind::Span),
                // TTML 1.0 has no animate, audio or image element.
                "animate" | "audio" | "image" if ttml10 => None,
                // TTML2 §12.4: animate, audio and image have
                // the implicit duration of an anonymous span.
                "br" | "set" | "animate" | "audio" | "image" => Some(Kind::Leaf),
                _ => None,
            };
            let timed = match (kind, parent) {
                (Some(k), Some(Some(_))) | (Some(k), None) => Some(k),
                _ => None,
            };
            let idx = match timed {
                None => None,
                Some(kind) => {
                    let mut node = Node {
                        label: local.to_string(),
                        kind,
                        begin: None,
                        end: None,
                        dur: None,
                        seq: false,
                        has_element_child: false,
                        holds_text: matches!(local, "p" | "span"),
                        // A TTML2 image shows content.
                        content: local == "image",
                        children: Vec::new(),
                        extra: Extra {
                            tag: match local {
                                "body" => Tag::Body,
                                "div" => Tag::Div,
                                "p" => Tag::P,
                                "span" => Tag::Span,
                                "br" => Tag::Br,
                                "image" => Tag::Image,
                                _ => Tag::Other,
                            },
                            at,
                            parent: parent.flatten(),
                            src,
                            ..Extra::default()
                        },
                    };
                    for a in attrs {
                        let key = a.local;
                        if key == "backgroundImage" && a.ns == SMPTE_NS {
                            node.extra.background_image = true;
                        }
                        if a.prefixed {
                            // xml:id names the element; a
                            // background image is content.
                            if key == "id" {
                                node.label = format!("{local} xml:id=\"{}\"", a.raw);
                            } else if key == "backgroundImage" && local == "div" {
                                node.content = true;
                            }
                            continue;
                        }
                        let value = a.raw.trim().to_string();
                        let read = |v: &str| {
                            time_expression(v, &params)
                                .ok_or_else(|| NotEvaluated::Expression(v.to_string()))
                        };
                        let given = |v: &str| -> Result<Given, NotEvaluated> {
                            if v == "indefinite" {
                                Ok(Some(None))
                            } else {
                                Ok(Some(Some(read(v)?)))
                            }
                        };
                        match key {
                            "begin" => node.begin = Some(read(&value)?),
                            "end" => node.end = given(&value)?,
                            "dur" => {
                                node.dur = given(&value)?;
                                // The later editions permit a dur of zero
                                // "in a deliberate divergence from SMIL
                                // 2.1"; TTML 1.0 does not.
                                if ttml10 && node.dur == Some(Some(0.0)) {
                                    return Err(NotEvaluated::LeftToSmil("a dur of zero"));
                                }
                            }
                            "timeContainer" => node.seq = value == "seq",
                            "region" => node.extra.region = Some(Box::from(value.as_str())),
                            "condition" => node.extra.condition = true,
                            _ => {}
                        }
                    }
                    let i = nodes.len();
                    // TTML 1.0 §10.4 gives set no implicit duration: it is
                    // looked at once the document is read.
                    if ttml10 && local == "set" && node.end.is_none() && node.dur.is_none() {
                        self.open_sets.push(i);
                    }
                    let image = node.extra.tag == Tag::Image;
                    nodes.push(node);
                    if let Some(Some(p)) = parent {
                        nodes[p].children.push(i);
                        nodes[p].extra.image_child |= image;
                    }
                    if starts_body {
                        self.body = Some(i);
                    }
                    Some(i)
                }
            };
            if !empty {
                self.stack.push(idx);
            } else if starts_body {
                self.body_done = true;
            }
        }
        if !empty {
            self.depth += 1;
        }
        Ok(())
    }

    /// The open element ends.
    pub(crate) fn end(&mut self) {
        self.text_span = None;
        self.depth = self.depth.saturating_sub(1);
        match self.depth {
            1 => self.in_head = false,
            2 => self.in_layout = false,
            _ => {}
        }
        if self.body.is_some() && !self.body_done && self.depth >= 1 {
            self.stack.pop();
            if self.depth == 1 {
                self.body_done = true;
            }
        }
    }

    /// Text in the open element: an anonymous span when it is in a `p` or
    /// `span` of the body and shows something (one span for text that no
    /// element interrupts). `src` is the node of the model it is.
    pub(crate) fn text(&mut self, shows: bool, src: usize) -> Result<(), NotEvaluated> {
        let Some(&Some(p)) = self.stack.last() else {
            return Ok(());
        };
        let nodes = &mut self.nodes;
        if !shows || self.text_span.is_some() || !nodes[p].holds_text {
            return Ok(());
        }
        self.elements += 1;
        if self.elements > MAX_ELEMENTS {
            return Err(NotEvaluated::TooLarge);
        }
        let i = nodes.len();
        nodes.push(Node {
            label: format!("text of {}", nodes[p].label),
            kind: Kind::Leaf,
            begin: None,
            end: None,
            dur: None,
            seq: false,
            has_element_child: false,
            holds_text: false,
            content: true,
            children: Vec::new(),
            extra: Extra {
                tag: Tag::Text,
                at: nodes[p].extra.at,
                parent: Some(p),
                src,
                ..Extra::default()
            },
        });
        nodes[p].children.push(i);
        self.text_span = Some(i);
        Ok(())
    }

    /// What was read; [`NotEvaluated::NotTtml`] when no root element was.
    pub(crate) fn finish(self) -> Result<Parsed, NotEvaluated> {
        if !self.seen_root {
            return Err(NotEvaluated::NotTtml);
        }
        if !self
            .open_sets
            .iter()
            .all(|&i| set_cannot_matter(&self.nodes, i))
        {
            return Err(NotEvaluated::LeftToSmil(
                "a set element with neither end nor dur, whose implicit duration TTML 1.0 does not define",
            ));
        }
        Ok(Parsed {
            params: self.params,
            nodes: self.nodes,
            body: self.body,
            regions: self.regions,
            inline_region: self.inline_region,
        })
    }
}

/// Read the timed nodes of the body of `doc`, and the regions of
/// head/layout, straight from its text. A document the XML reader stops
/// on is not a TTML document.
pub(crate) fn parse(doc: &str) -> Result<Parsed, NotEvaluated> {
    parse_in(doc, Reading::Later)
}

/// [`parse`], reading the timing as `reading` gives.
pub(crate) fn parse_in(doc: &str, reading: Reading) -> Result<Parsed, NotEvaluated> {
    use quick_xml::events::Event;
    use quick_xml::name::ResolveResult;

    let mut reader = quick_xml::NsReader::from_str(doc);
    let mut b = Builder::with(reading);
    loop {
        let at = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
        let (ns, event) = reader
            .read_resolved_event()
            .map_err(|_| NotEvaluated::NotTtml)?;
        let in_tt = matches!(ns, ResolveResult::Bound(n) if n.as_ref() == TT_NS);
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(event, Event::Empty(_));
                let mut read = Vec::new();
                let mut malformed = false;
                for a in e.attributes() {
                    match a {
                        Ok(a) => read.push(a),
                        Err(_) => malformed = true,
                    }
                }
                let resolver = reader.resolver();
                let attrs: Vec<TAttr> = read
                    .iter()
                    .map(|a| {
                        let (ns, local) = resolver.resolve_attribute(a.key);
                        TAttr {
                            ns: match ns {
                                ResolveResult::Bound(n) => n.into_inner(),
                                _ => "",
                            },
                            prefixed: a.key.prefix().is_some(),
                            local: local.into_inner(),
                            raw: &a.value,
                        }
                    })
                    .collect();
                b.start(
                    at,
                    in_tt,
                    e.local_name().as_ref(),
                    empty,
                    &attrs,
                    malformed,
                    NO_SOURCE,
                )?;
            }
            Event::End(_) => b.end(),
            Event::Text(ref t) => b.text(text_shows(t), NO_SOURCE)?,
            Event::CData(ref t) => b.text(text_shows(t), NO_SOURCE)?,
            Event::GeneralRef(ref r) => b.text(reference_shows(r), NO_SOURCE)?,
            Event::Eof => break,
            _ => {}
        }
    }
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(params: &str, body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttp="http://www.w3.org/ns/ttml#parameter" {params}><head/><body>{body}</body></tt>"#
        )
    }

    fn times(params: &str, body: &str) -> Result<Timing, NotEvaluated> {
        timing(&doc(params, body))
    }

    fn last(params: &str, body: &str) -> Result<Option<f64>, NotEvaluated> {
        times(params, body).map(|t| t.last)
    }

    fn close(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-9)
    }

    #[test]
    fn clock_and_offset_times() {
        let p = Params::default();
        assert_eq!(time_expression("00:00:10", &p), Some(10.0));
        assert_eq!(time_expression("01:02:03.5", &p), Some(3723.5));
        assert_eq!(time_expression("00:00:01:15", &p), Some(1.5));
        assert_eq!(time_expression("1.5s", &p), Some(1.5));
        assert_eq!(time_expression("250ms", &p), Some(0.25));
        assert_eq!(time_expression("2m", &p), Some(120.0));
        assert_eq!(time_expression("60f", &p), Some(2.0));
        assert_eq!(time_expression("10t", &p), Some(10.0));
        for bad in ["10", "1:2:3", "00:00:1", "00:61:00", "x", "-1s", "1e3s", ""] {
            assert_eq!(time_expression(bad, &p), None, "{bad}");
        }
    }

    #[test]
    fn frame_and_tick_rates_of_the_root() {
        let r = last(
            r#"ttp:frameRate="24" ttp:frameRateMultiplier="1000 1001""#,
            r#"<p begin="0s" end="00:00:01:12">a</p>"#,
        )
        .unwrap();
        assert!(close(r, 1.0 + 12.0 / (24000.0 / 1001.0)));
        let r = last(
            r#"ttp:tickRate="10000000""#,
            r#"<p begin="0t" end="25000000t">a</p>"#,
        )
        .unwrap();
        assert!(close(r, 2.5));
        // Without a tickRate, frameRate × frameRateMultiplier ×
        // subFrameRate.
        let r = last(r#"ttp:frameRate="25""#, r#"<p end="50t">a</p>"#).unwrap();
        assert!(close(r, 2.0));
        let r = last(
            r#"ttp:frameRate="24" ttp:frameRateMultiplier="1000 1001" ttp:subFrameRate="2""#,
            r#"<p end="96t">a</p>"#,
        )
        .unwrap();
        assert!(close(r, 96.0 / (2.0 * 24000.0 / 1001.0)));
    }

    #[test]
    fn the_latest_end_of_a_timed_element() {
        let r = last(
            "",
            r#"<div><p begin="1s" end="3s">a</p><p begin="00:00:05" dur="2.5s">b</p></div>"#,
        )
        .unwrap();
        assert!(close(r, 7.5));
    }

    #[test]
    fn times_are_offsets_from_the_parent_and_cut_off_at_its_end() {
        let r = last("", r#"<div begin="10s"><p begin="1s" end="2s">a</p></div>"#).unwrap();
        assert!(close(r, 12.0));
        let r = last(
            "",
            r#"<div begin="0s" end="5s"><p begin="1s" end="20s">a</p></div>"#,
        )
        .unwrap();
        assert!(close(r, 5.0));
        // Never active: begins after its parent ends.
        let t = times("", r#"<div end="5s"><p begin="6s" end="9s">a</p></div>"#).unwrap();
        assert!(close(t.last, 5.0));
        assert!(t.content.is_empty());
        // end and dur: the lesser.
        let r = last("", r#"<p begin="1s" end="9s" dur="2s">a</p>"#).unwrap();
        assert!(close(r, 3.0));
        // An empty interval is not active; the body still lasts until the
        // paragraph's end.
        let t = times("", r#"<p begin="4s" dur="0s">a</p>"#).unwrap();
        assert!(close(t.last, 4.0));
        assert!(t.content.is_empty());
        let t = times("", r#"<p dur="0s">a</p>"#).unwrap();
        assert_eq!(t.last, None);
    }

    #[test]
    fn implicit_ends_follow_the_children() {
        // The div ends when its last child ends.
        let t = times(
            "",
            r#"<div><p begin="1s" end="2s">a</p><p begin="3s" end="4s">b</p></div>"#,
        )
        .unwrap();
        assert!(close(t.last, 4.0));
        assert_eq!(t.open_ended, None);
        assert_eq!(t.content, vec![(1.0, Some(2.0)), (3.0, Some(4.0))]);
        // A span of text in a timed paragraph ends with the paragraph.
        let t = times("", r#"<p begin="1s" end="2s"><span>a</span> b<br/>c</p>"#).unwrap();
        assert!(close(t.last, 2.0));
        assert_eq!(t.open_ended, None);
        // White space between elements is no content.
        let t = times("", "<div>\n  <p begin=\"1s\" end=\"2s\">a</p>\n</div>\n").unwrap();
        assert_eq!(t.open_ended, None);
    }

    #[test]
    fn text_in_a_parallel_container_never_ends() {
        let t = times("", "<p>untimed</p>").unwrap();
        assert!(close(t.last, 0.0));
        assert_eq!(
            t.open_ended,
            Some(OpenEnded {
                element: "text of p".into(),
                begin: 0.0
            })
        );
        let t = times("", r#"<p xml:id="c1" begin="8s">a</p>"#).unwrap();
        assert!(close(t.last, 8.0));
        assert_eq!(t.open_ended.unwrap().element, "text of p xml:id=\"c1\"");
        let t = times("", r#"<p begin="1s" end="indefinite">a</p>"#).unwrap();
        assert!(close(t.last, 1.0));
        assert!(t.open_ended.is_some());
        assert_eq!(t.content, vec![(1.0, None)]);
        // An empty body or untimed containers without text: nothing is
        // active after the begin.
        assert_eq!(times("", "").unwrap().last, None);
        let t = times("", "<div><p/></div>").unwrap();
        assert_eq!(t.open_ended, None);
        assert!(t.content.is_empty());
    }

    #[test]
    fn sequential_containers() {
        // Each child begins when the previous ends.
        let t = times(
            "",
            r#"<div timeContainer="seq"><p dur="1s">a</p><p begin="1s" dur="2s">b</p></div>"#,
        )
        .unwrap();
        assert!(close(t.last, 4.0));
        assert_eq!(t.content, vec![(0.0, Some(1.0)), (2.0, Some(4.0))]);
        // Text in a seq container has an implicit duration of zero.
        let t = times(
            "",
            r#"<p timeContainer="seq">Hello<span dur="2s">a</span></p>"#,
        )
        .unwrap();
        assert!(close(t.last, 2.0));
        assert_eq!(t.content, vec![(0.0, Some(2.0))]);
        assert_eq!(t.open_ended, None);
        // After a child that never ends, the next never begins.
        let t = times(
            "",
            r#"<div timeContainer="seq"><p>a</p><p dur="1s">b</p></div>"#,
        )
        .unwrap();
        assert_eq!(t.content, vec![(0.0, None)]);
        // The TTML1 §10.4 example: Hello and Allo are never shown.
        let t = times(
            "",
            r#"<div><p timeContainer="seq">Hello<span>Guten <span>Tag</span></span>Allo</p></div>"#,
        )
        .unwrap();
        assert_eq!(t.content, vec![(0.0, None)]);
        assert_eq!(t.open_ended.unwrap().element, "text of span");
    }

    #[test]
    fn ttml2_images_and_other_leaves() {
        // An untimed image in a par container is indefinite and shows
        // content.
        let t = times("", "<div><image/></div>").unwrap();
        assert_eq!(t.content, vec![(0.0, None)]);
        assert_eq!(t.open_ended.unwrap().element, "image");
        // A timed one shows content while it is active.
        let t = times(
            "",
            r##"<div><image xml:id="i1" begin="1s" end="2s" src="#png"/></div>"##,
        )
        .unwrap();
        assert_eq!(t.content, vec![(1.0, Some(2.0))]);
        assert_eq!(t.open_ended, None);
        assert!(t.shows_content_in(1.5, 3.0));
        assert!(!t.shows_content_in(2.0, 3.0));
        // In a seq container its implicit duration is zero.
        let t = times("", r#"<div timeContainer="seq"><image/></div>"#).unwrap();
        assert!(t.content.is_empty());
        assert_eq!(t.open_ended, None);
        // animate and audio are leaves that show no content.
        for leaf in ["animate", "audio"] {
            let t = times("", &format!("<div><{leaf}/></div>")).unwrap();
            assert!(t.content.is_empty(), "{leaf}");
            assert_eq!(t.open_ended.unwrap().element, leaf);
        }
    }

    #[test]
    fn an_open_ended_leaf_is_named_before_its_containers() {
        let t = times(
            "",
            r#"<div xml:id="d1"><p begin="1s" end="2s">a<br/></p><div><set begin="3s"/></div></div>"#,
        )
        .unwrap();
        assert_eq!(
            t.open_ended,
            Some(OpenEnded {
                element: "set".into(),
                begin: 3.0
            })
        );
        assert_eq!(t.content, vec![(1.0, Some(2.0))]);
        // Content still comes first.
        let t = times("", "<div><set/><p>a</p></div>").unwrap();
        assert_eq!(t.open_ended.unwrap().element, "text of p");
        // With no open-ended leaf, the container is named.
        let t = times(
            "",
            r#"<div xml:id="d1" end="indefinite"><p begin="1s" end="2s">a</p></div>"#,
        )
        .unwrap();
        assert_eq!(t.open_ended.unwrap().element, "div xml:id=\"d1\"");
    }

    #[test]
    fn content_in_a_played_region() {
        let t = times(
            "",
            r##"<div><p begin="2s" end="3s">a</p><div begin="5s" dur="1s" xmlns:s="urn:x" s:backgroundImage="#i"/></div>"##,
        )
        .unwrap();
        assert!(!t.shows_content_in(0.0, 2.0));
        assert!(t.shows_content_in(0.0, 2.5));
        assert!(!t.shows_content_in(3.0, 5.0));
        assert!(t.shows_content_in(5.5, 9.0));
        assert!(!t.shows_content_in(6.0, 9.0));
    }

    #[test]
    fn smpte_time_base() {
        let p = r#"ttp:timeBase="smpte" ttp:markerMode="continuous" ttp:frameRate="25""#;
        let t = times(p, r#"<p begin="10:00:00:00" end="10:00:01:05">a</p>"#).unwrap();
        assert_eq!(
            t.time_base,
            TimeBase::Smpte {
                marker_mode_given: true
            }
        );
        assert!(close(t.last, 36001.2));
        // Drop-frame NTSC: 00:01:00;02 is frame 1800.
        let p = r#"ttp:timeBase="smpte" ttp:frameRate="30" ttp:frameRateMultiplier="1000 1001" ttp:dropMode="dropNTSC""#;
        let t = times(p, r#"<p end="00:01:00:02">a</p>"#).unwrap();
        assert_eq!(
            t.time_base,
            TimeBase::Smpte {
                marker_mode_given: false
            }
        );
        assert!(close(t.last, 1800.0 / (30000.0 / 1001.0)));
        // A dropped frame code, offset-time and fractions are not read.
        for bad in ["00:01:00:00", "1s", "00:00:01.5"] {
            assert_eq!(
                last(p, &format!(r#"<p end="{bad}">a</p>"#)),
                Err(NotEvaluated::Expression(bad.into())),
                "{bad}"
            );
        }
        assert_eq!(
            last(
                r#"ttp:timeBase="smpte" ttp:markerMode="discontinuous""#,
                r#"<p begin="10:00:00:00">a</p>"#
            ),
            Err(NotEvaluated::DiscontinuousMarkers)
        );
    }

    #[test]
    fn clock_time_base() {
        let t = times(
            r#"ttp:timeBase="clock""#,
            r#"<p begin="12:00:00" end="12:00:02.5">a</p>"#,
        )
        .unwrap();
        assert_eq!(t.time_base, TimeBase::Clock);
        assert!(close(t.last, 43202.5));
        // Clock times are times of day, not offsets from the parent.
        let t = times(
            r#"ttp:timeBase="clock""#,
            r#"<div begin="12:00:00"><p begin="12:00:01" end="12:00:02">a</p></div>"#,
        )
        .unwrap();
        assert_eq!(t.content, vec![(43201.0, Some(43202.0))]);
        assert!(close(t.last, 43202.0));
        // An untimed child begins with its parent; dur counts from the
        // begin.
        let t = times(
            r#"ttp:timeBase="clock""#,
            r#"<div begin="12:00:00"><p dur="2s">a</p></div>"#,
        )
        .unwrap();
        assert_eq!(t.content, vec![(43200.0, Some(43202.0))]);
        // Frames do not apply to the clock time base.
        for bad in ["12:00:00:01", "3f"] {
            assert!(last(
                r#"ttp:timeBase="clock""#,
                &format!(r#"<p end="{bad}">a</p>"#)
            )
            .is_err());
        }
    }

    /// The same frame reached by different sums is the same time: at 24
    /// frames per second 00:00:01:07 plus 00:00:02:09 is 3.666666666666667
    /// in floating point, 00:00:03:16 (and 88 edit units at 24/1) is
    /// 3.6666666666666665.
    #[test]
    fn times_are_on_a_nanosecond_grid() {
        let fps = r#"ttp:frameRate="24""#;
        let sum = r#"<p begin="00:00:01:07" dur="00:00:02:09">a</p>"#;
        let direct = r#"<p begin="00:00:03:16" end="00:00:04:00">b</p>"#;
        // The end of the first text is the begin of the second: by begin
        // plus dur, through a seq container, and through nested offsets.
        for first in [
            sum,
            r#"<div timeContainer="seq"><p dur="00:00:01:07">a</p><p dur="00:00:02:09">a</p></div>"#,
            r#"<div begin="00:00:01:00"><div begin="00:00:00:07"><p dur="00:00:02:09">a</p></div></div>"#,
        ] {
            let tree = tree(&doc(fps, &format!("{first}{direct}"))).unwrap();
            let texts: Vec<(f64, Option<f64>)> = tree
                .nodes
                .iter()
                .filter(|n| n.tag == Tag::Text)
                .filter_map(|n| n.active)
                .collect();
            let (a, b) = (texts[texts.len() - 2], texts[texts.len() - 1]);
            assert_eq!(a.1, Some(b.0), "{first}");
        }
        // A Resource that starts at that frame plays none of the first p.
        let t = times(fps, sum).unwrap();
        assert!(!t.shows_content_in(88.0 / 24.0, 5.0));
        assert!(t.shows_content_in(87.0 / 24.0, 5.0));
        // Regions too.
        let d = format!(
            r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttp="http://www.w3.org/ns/ttml#parameter" {fps}><head><layout><region xml:id="r1" begin="00:00:01:07" dur="00:00:02:09"/></layout></head><body/></tt>"#
        );
        let r = tree(&d).unwrap().regions[0].active.unwrap();
        assert_eq!(r.1, Some(snap(88.0 / 24.0)));
        // Past the grid a time is left as it is.
        assert_eq!(snap(1e300), 1e300);
    }

    /// A character reference to white space is white space.
    #[test]
    fn white_space_character_references_show_nothing() {
        for ws in ["&#32;", "&#x20;", "&#9;", "&#xA;", "&#13;", " &#10; "] {
            let t = times("", &format!(r#"<p begin="1s" end="2s">{ws}</p>"#)).unwrap();
            assert!(t.content.is_empty(), "{ws}");
        }
        for shown in ["&#65;", "&#xA0;", "&amp;", "&lt;", " &#10;x"] {
            let t = times("", &format!(r#"<p begin="1s" end="2s">{shown}</p>"#)).unwrap();
            assert_eq!(t.content, vec![(1.0, Some(2.0))], "{shown}");
        }
    }

    #[test]
    fn the_tree_for_intermediate_synchronic_documents() {
        let d = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:smpte="http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt" xmlns:x="urn:x"><head><layout><region xml:id="r1"/><region xml:id="r2" begin="1s" dur="2s" end="5s"/><region xml:id="r3" begin="2s" end="2s"/><region xml:id="r4" begin="soon"/></layout></head><body region="r1" begin="0s" end="10s"><div smpte:backgroundImage="a.png" x:backgroundImage="b.png" begin="1s" end="20s"><image/></div><p condition="false">a<br/></p></body></tt>"#;
        let t = tree(d).unwrap();
        assert_eq!(
            t.regions,
            [
                RegionTime {
                    active: Some((0.0, None)),
                    read: true
                },
                RegionTime {
                    active: Some((1.0, Some(3.0))),
                    read: true
                },
                RegionTime {
                    active: None,
                    read: true
                },
                RegionTime {
                    active: None,
                    read: false
                },
            ]
        );
        assert!(!t.inline_region);
        let tags: Vec<Tag> = t.nodes.iter().map(|n| n.tag).collect();
        assert_eq!(
            tags,
            [Tag::Body, Tag::Div, Tag::Image, Tag::P, Tag::Text, Tag::Br]
        );
        let (body, div, p, text) = (&t.nodes[0], &t.nodes[1], &t.nodes[3], &t.nodes[4]);
        assert_eq!(body.region.as_deref(), Some("r1"));
        assert_eq!(body.active, Some((0.0, Some(10.0))));
        // Cut off at the end of body.
        assert_eq!(div.active, Some((1.0, Some(10.0))));
        assert!(div.background_image && div.image_child);
        assert!(p.condition && !p.background_image);
        assert_eq!((text.parent, text.at), (Some(3), p.at));
        assert!(d[p.at..].starts_with("<p "));
        // backgroundImage in another namespace is not smpte:backgroundImage.
        let other = d.replace(r#"smpte:backgroundImage="a.png" "#, "");
        assert!(!tree(&other).unwrap().nodes[1].background_image);
        // An inline region.
        let inline = d.replace("<image/>", r#"<region xml:id="i"/>"#);
        assert!(tree(&inline).unwrap().inline_region);
    }

    #[test]
    fn documents_that_are_not_evaluated() {
        assert_eq!(
            last("", r#"<p begin="soon">a</p>"#),
            Err(NotEvaluated::Expression("soon".into()))
        );
        assert_eq!(
            last(r#"ttp:timeBase="other""#, "<p>a</p>"),
            Err(NotEvaluated::Expression("other".into()))
        );
        assert_eq!(timing("<x/>"), Err(NotEvaluated::NotTtml));
        assert_eq!(timing("<tt"), Err(NotEvaluated::NotTtml));
        let deep = format!("{}{}", "<span>".repeat(80), "</span>".repeat(80));
        assert_eq!(last("", &deep), Err(NotEvaluated::TooLarge));
    }

    fn times10(params: &str, body: &str) -> Result<Timing, NotEvaluated> {
        timing_in(&doc(params, body), Reading::Ttml10)
    }

    fn last10(params: &str, body: &str) -> Result<Option<f64>, NotEvaluated> {
        times10(params, body).map(|t| t.last)
    }

    #[test]
    fn the_reading_follows_the_edition() {
        use crate::catalogue::st2067_2::St2067_2Edition as E;
        assert_eq!(Reading::for_edition(E::V2013), Reading::Ttml10);
        assert_eq!(Reading::for_edition(E::V2016), Reading::Later);
        assert_eq!(Reading::for_edition(E::V2020), Reading::Later);
    }

    #[test]
    fn ttml_1_0_frames_are_divisions_of_a_second_of_media_time() {
        // TTML 1.0 §6.2.4: F frames to a second of media time, F the
        // ttp:frameRate; the later editions count them at the effective
        // frame rate (Annex N.2).
        let p = r#"ttp:frameRate="30" ttp:frameRateMultiplier="1000 1001" ttp:subFrameRate="2""#;
        let body = r#"<p end="00:00:01:15.1">a</p>"#;
        assert!(close(last10(p, body).unwrap(), 1.0 + 15.5 / 30.0));
        assert!(close(
            last(p, body).unwrap(),
            1.0 + 15.5 / (30000.0 / 1001.0)
        ));
        assert!(close(last10(p, r#"<p end="45f">a</p>"#).unwrap(), 1.5));
        // Ticks: the default tick rate is the effective frame rate times
        // the sub-frame rate in both.
        let ticks = r#"<p end="120t">a</p>"#;
        assert!(close(last10(p, ticks).unwrap(), 120.0 / (60000.0 / 1001.0)));
        assert_eq!(last10(p, ticks), last(p, ticks));
    }

    #[test]
    fn ttml_1_0_reads_frames_under_clock_and_offsets_under_smpte() {
        // clock: TTML 1.0 does not leave frames out (the later editions
        // make them an error); a frame is a division of a second of the
        // clock (§6.2.4, §6.2.11).
        let clock = r#"ttp:timeBase="clock" ttp:frameRate="25""#;
        let body = r#"<p begin="10:00:00:05" end="10:00:01:00">a</p>"#;
        assert!(close(last10(clock, body).unwrap(), 36001.0));
        assert_eq!(
            last(clock, body),
            Err(NotEvaluated::Expression("10:00:00:05".into()))
        );
        assert!(close(
            last10(clock, r#"<p begin="10:00:00" dur="50f">a</p>"#).unwrap(),
            36002.0
        ));
        // smpte in continuous marker mode: offset-time and a fraction of a
        // second are offsets (§10.4), not left undefined.
        let smpte = r#"ttp:timeBase="smpte" ttp:frameRate="25""#;
        assert!(close(
            last10(smpte, r#"<p begin="00:00:01:00" dur="2s">a</p>"#).unwrap(),
            3.0
        ));
        assert!(close(
            last10(smpte, r#"<p end="00:00:01.5">a</p>"#).unwrap(),
            1.5
        ));
        assert!(close(last10(smpte, r#"<p end="50f">a</p>"#).unwrap(), 2.0));
        // Time codes count as in the later editions: drop frames less,
        // over the effective frame rate; a dropped code is not read.
        let ntsc = r#"ttp:timeBase="smpte" ttp:frameRate="30" ttp:frameRateMultiplier="1000 1001" ttp:dropMode="dropNTSC""#;
        let body = r#"<p end="00:01:00:02">a</p>"#;
        assert_eq!(last10(ntsc, body), last(ntsc, body));
        assert_eq!(
            last10(ntsc, r#"<p end="00:01:00:00">a</p>"#),
            Err(NotEvaluated::Expression("00:01:00:00".into()))
        );
    }

    #[test]
    fn ttml_1_0_spans_are_time_containers_and_br_is_not_timed() {
        // A span that holds only text, in a seq container: TTML 1.0 makes
        // the span a par container of its anonymous span, which never
        // ends; the later editions give the span the implicit duration of
        // text, zero in a seq container.
        let seq = r#"<div begin="1s" timeContainer="seq"><span>a</span></div>"#;
        assert_eq!(
            times10("", seq).unwrap().open_ended.map(|o| o.element),
            Some("text of span".into())
        );
        assert_eq!(times("", seq).unwrap().open_ended, None);
        // br has no timing in TTML 1.0: a p whose only timed child would be
        // a br ends when it begins; the later editions give br the
        // implicit duration of text, indefinite in a par container.
        let br = r#"<p begin="1s"><br/></p>"#;
        let t = times10("", br).unwrap();
        assert_eq!((t.last, t.open_ended), (Some(1.0), None));
        assert!(times("", br).unwrap().open_ended.is_some());
        // Text after a br is a new anonymous span of the same p.
        let t = times10("", r#"<p begin="1s" end="2s">a<br/>b</p>"#).unwrap();
        assert_eq!((t.last, t.content), (Some(2.0), vec![(1.0, Some(2.0))]));
        // TTML 1.0 has no image element: it is not timed.
        let img = r#"<div begin="1s" end="2s"><image begin="3s"/></div>"#;
        assert_eq!(times10("", img).unwrap().content, vec![]);
    }

    #[test]
    fn ttml_1_0_leaves_some_timing_to_smil() {
        for body in [
            r#"<p dur="0s">a</p>"#,
            r#"<div begin="1s" end="2s"><p dur="0s"/></div>"#,
            // A set whose duration could change the timing: in a seq
            // container it begins the next child when it ends; in a par
            // container with no end of its own, the set could make it end
            // later; up to the body; a container whose end is indefinite;
            // a container between that shows content.
            r#"<div timeContainer="seq" end="9s"><p><set/></p><p>a</p></div>"#,
            r#"<div><p><set/></p></div>"#,
            r#"<div end="indefinite"><p><set/>a</p></div>"#,
            r#"<div xmlns:smpte="http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt" end="5s"><div smpte:backgroundImage="a.png"><set/></div></div>"#,
        ] {
            assert!(
                matches!(last10("", body), Err(NotEvaluated::LeftToSmil(_))),
                "{body}"
            );
            assert!(last("", body).is_ok(), "{body}");
        }
        // A set whose parent ends at a time of its own, or ends within a
        // par ancestor that does, cannot change the timing: it shows
        // nothing, and is read as the later editions read it.
        for (body, end) in [
            (r#"<p begin="1s" end="2s"><set/>a</p>"#, 2.0),
            (r#"<p begin="1s" dur="3s"><set/>a</p>"#, 4.0),
            (r#"<div end="5s"><p><span><set/>a</span></p></div>"#, 5.0),
            (
                r#"<div timeContainer="seq"><p end="1s"><set/></p><p dur="1s">a</p></div>"#,
                2.0,
            ),
        ] {
            assert!(close(last10("", body).unwrap(), end), "{body}");
            assert_eq!(
                times10("", body).unwrap().content,
                times("", body).unwrap().content,
                "{body}"
            );
        }
        // A set with an end or a dur is timed as given.
        assert!(close(
            last10("", r#"<p begin="1s" end="2s"><set dur="1s"/>a</p>"#).unwrap(),
            2.0
        ));
        let why = NotEvaluated::LeftToSmil("a dur of zero").to_string();
        assert!(
            why.contains("TTML 1.0 (2010)") && why.contains("SMIL 2.1"),
            "{why}"
        );
    }
}
