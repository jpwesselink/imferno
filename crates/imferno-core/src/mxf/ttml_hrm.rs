//! The Hypothetical Render Model of IMSC 1.0 §9 and IMSC 1.1 §10, run over
//! the intermediate synchronic documents of [`crate::mxf::ttml_isd`]
//! (IMSC 1.0 §6.10, 1.1 §7.10: the model runs over any sequence of
//! consecutive intermediate synchronic documents without error).
//!
//! The model is the same in both editions, but for the style properties
//! that tell glyphs apart (1.1 adds tts:textShadow) and the name of the
//! script of the faster glyph copy ("common" in 1.0, "base" in 1.1). Its
//! parameters: an initial painting delay (IPD) of 1 s, BDraw 12 per
//! second, GCpy 12 or 3, Ren 1.2 or 0.6, NGBS 1, ICpy 6, IDec 2^20 pixels
//! per second.
//!
//! What the text leaves open is read the way that makes painting fastest,
//! so that what is reported fails under every reading (each choice is
//! named where it is made):
//!
//! - glyphs are told apart by their character and computed font size only
//!   (the other style properties of the tuple are not resolved, and two
//!   glyphs that differ only there count as one), white space characters
//!   are left out, and a glyph or image is counted once per intermediate
//!   synchronic document however often it is drawn: Γr, Γc, Ic and Id are
//!   taken as sets, which undercounts the work (and so is more lenient)
//!   where the text means each drawing to count;
//! - a glyph copies at GCpy 3 only when its character lies in the
//!   hand-written list of [`crate::mxf::ttml_hrm_rates`] of scripts other
//!   than Latin, Greek, Cyrillic and Hebrew, and at 12 otherwise (imferno
//!   carries no Unicode Script data, so a character it does not place gets
//!   the faster copy); IMSC 1.1's "base" is read as 1.0's "common";
//! - NBG counts one per element that specifies tts:backgroundColor, also
//!   when it does so both inline and through a style;
//! - an intermediate synchronic document that presents no region is left
//!   out of the sequence, and one that holds the same glyphs and images as
//!   the one before is taken together with it;
//! - the first intermediate synchronic document is reported only when it
//!   fails both as the first one (1 s, no clearing) and after an empty one
//!   that starts at 0;
//! - lengths that cannot be put in a share of the root container (pixels
//!   without tts:extent on tt) count as 0, and so does an image whose size
//!   is not known; an image counts per axis by the smaller of its own size
//!   and that of its region, when both are known.
//!
//! The model is run only when everything it reads is known: under a
//! profile the Timed Text Descriptor names, with no set, animate or audio
//! element in body, (1.1) no condition attribute, no region whose styles
//! or timing are not read, no content that is in no region, and a
//! computed font size for all text; and at most [`MAX_WORK`] steps (a
//! character, an element above content, an image) are taken in all. Past
//! that nothing is reported.
//!
//! Reported as errors ([`imsc1::RenderModelExceeded`]): painting that does
//! not complete in time from the first intermediate synchronic document
//! on, and a glyph buffer that overflows. The model also applies to a
//! sequence that starts later, which paints its first document from
//! scratch within the initial painting delay; where only that fails it is
//! reported as a warning ([`imsc1::RenderModelLaterStart`]): "any
//! sequence" reads as any sequence starting at any intermediate synchronic
//! document, or as the sequence the document presents from its first
//! intermediate synchronic document on, and this fails only under the
//! first reading.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::catalogue::imsc1::{self, Imsc1Edition};
use crate::mxf::ttml_hrm_rates::{glyph_copy_rate, render_rate};
use crate::mxf::ttml_imsc::{Finding, Places};
use crate::mxf::ttml_isd::{events, label, secs, sweep, Span, DEFAULT};
use crate::mxf::ttml_style::{FontKey, IsdLayout, Show};
use crate::mxf::ttml_timing::{Tag, TreeNode};

/// Most steps the model takes in all.
pub const MAX_WORK: usize = 1 << 22;

const IPD: f64 = 1.0;
const BDRAW: f64 = 12.0;
const NGBS: f64 = 1.0;
const ICPY: f64 = 6.0;
const IDEC: f64 = (1u32 << 20) as f64;
/// Slack for rounding in the sums.
const EPS: f64 = 1e-9;

/// A glyph as the model tells it apart.
type Glyph = (char, FontKey);

/// An intermediate synchronic document, as the model reads it.
struct Doc {
    /// When it is presented.
    at: f64,
    /// Where it is in the document (an element it presents).
    place: usize,
    /// PAINT: the area painted for the backgrounds of its presented
    /// regions, as a share of the root container.
    paint: f64,
    /// Its glyphs, with NRGA, GCpy and Ren.
    glyphs: HashMap<Glyph, (f64, f64, f64)>,
    /// Its images by source, with NRGA and NSIZ when known.
    images: BTreeMap<String, (f64, f64)>,
}

/// The model over the intermediate synchronic documents: `selected` is the
/// content selected into each region (node, region, interval), `times` the
/// interval each region is active (within body); the caller has checked
/// that all of it is known (see the module documentation). `image_size`
/// gives the size in pixels of the image a URI names, when known.
#[allow(clippy::too_many_arguments)]
pub(crate) fn check(
    nodes: &[TreeNode],
    layout: &IsdLayout,
    selected: &[(usize, usize, Span)],
    times: &[Option<Option<Span>>],
    show: &dyn Fn(usize) -> Show,
    ed: Imsc1Edition,
    image_size: &dyn Fn(&str) -> Option<(u32, u32)>,
    out: &mut Vec<Finding>,
) {
    let Some(els) = layout.hrm.as_ref() else {
        return;
    };
    let shown = |key: usize| matches!(show(key), Show::WithContent | Show::Always);
    // Content of presented regions, and regions presented whatever they
    // hold.
    let content: Vec<&(usize, usize, Span)> =
        selected.iter().filter(|(_, key, _)| shown(*key)).collect();
    let n = content.len();
    let mut ev = Vec::new();
    for (i, (_, _, s)) in content.iter().enumerate() {
        events(&[*s], i, &mut ev);
    }
    for (key, t) in times.iter().enumerate() {
        if let (Show::Always, Some(Some(active))) = (show(key), t) {
            events(&[*active], n + key, &mut ev);
        }
    }
    if layout.regions.is_empty() && layout.default_show == Show::Always {
        // The default region of a document without regions.
        if let Some(body) = nodes.first().and_then(|b| b.active) {
            events(&[body], n + layout.regions.len(), &mut ev);
        }
    }
    let region_of = |k: usize| -> usize {
        if k == n + layout.regions.len() {
            DEFAULT
        } else {
            k - n
        }
    };

    let mut work = 0usize;
    let mut over = false;
    let mut docs: Vec<Doc> = Vec::new();
    let mut on = BTreeMap::new();
    sweep(ev, &mut on, |t, on, _| {
        let mut regions: BTreeSet<usize> = BTreeSet::new();
        let mut painted: HashSet<(usize, usize)> = HashSet::new();
        let mut texts: HashSet<usize> = HashSet::new();
        let mut doc = Doc {
            at: t,
            place: usize::MAX,
            paint: 0.0,
            glyphs: HashMap::new(),
            images: BTreeMap::new(),
        };
        let mut bgs: BTreeMap<usize, usize> = BTreeMap::new();
        for &k in on.keys() {
            if k >= n {
                let key = region_of(k);
                regions.insert(key);
                if key != DEFAULT {
                    doc.place = doc.place.min(layout.regions[key].at);
                }
                continue;
            }
            let (i, key, _) = *content[k];
            regions.insert(key);
            let node = &nodes[i];
            doc.place = doc.place.min(node.at);
            // The elements flowed into the region with it, for NBG.
            let mut at = Some(i);
            while let Some(j) = at {
                work += 1;
                let nj = &nodes[j];
                if matches!(nj.tag, Tag::Div | Tag::P | Tag::Span | Tag::Br)
                    && painted.insert((key, j))
                    && els.get(&nj.at).is_some_and(|e| e.bg)
                {
                    *bgs.entry(key).or_default() += 1;
                }
                at = nj.parent;
            }
            match node.tag {
                Tag::Text if texts.insert(node.at) => {
                    let Some(el) = els.get(&node.at) else {
                        over = true;
                        return false;
                    };
                    let Some((fs, fk)) = layout.font(el) else {
                        over = true;
                        return false;
                    };
                    let area = layout.glyph_area(fs);
                    for &c in &el.chars {
                        work += 1;
                        doc.glyphs
                            .entry((c, fk))
                            .or_insert_with(|| (area, glyph_copy_rate(c), render_rate(c)));
                    }
                }
                Tag::Div | Tag::Image => {
                    work += 1;
                    if let Some(uri) = els.get(&node.at).and_then(|e| e.image.as_ref()) {
                        // NSIZ and NRGA: per axis the smaller of the
                        // PNG's size and its region's, when both are known
                        // (the faster reading for an image larger than
                        // its region).
                        let region = (key != DEFAULT).then_some(key);
                        let (area, size) = image_size(uri).map_or((0.0, 0.0), |(w, h)| {
                            let (w, h) = layout.image_extent(region, w, h);
                            (layout.image_area(w, h), w * h)
                        });
                        doc.images.insert(uri.clone(), (area, size));
                    }
                }
                _ => {}
            }
        }
        if work > MAX_WORK {
            over = true;
            return false;
        }
        for key in &regions {
            let region_bg = *key != DEFAULT && layout.regions[*key].bg;
            let nbg = bgs.get(key).copied().unwrap_or(0) + usize::from(region_bg);
            let area = layout.region_area((*key != DEFAULT).then_some(*key));
            doc.paint += area * nbg as f64;
        }
        if doc.place == usize::MAX {
            doc.place = nodes.first().map_or(0, |b| b.at);
        }
        if !regions.is_empty() {
            docs.push(doc);
        }
        true
    });
    if over {
        return;
    }

    let v = label(ed);
    let (mut late, mut buffer, mut later) =
        (Places::default(), Places::default(), Places::default());
    let mut prev: Option<&Doc> = None;
    for doc in &docs {
        if let Some(p) = prev {
            let same = p.images.len() == doc.images.len()
                && p.images.keys().eq(doc.images.keys())
                && p.glyphs.len() == doc.glyphs.len()
                && doc.glyphs.keys().all(|g| p.glyphs.contains_key(g));
            if same {
                continue;
            }
        }
        let held: f64 = doc.glyphs.values().map(|(a, _, _)| a).sum();
        let rendered: f64 = doc.glyphs.values().map(|(a, _, ren)| a / ren).sum();
        let decoded: f64 = doc.images.values().map(|(_, size)| size / IDEC).sum();
        let scratch = doc.paint / BDRAW + rendered + decoded;
        if held > NGBS + EPS {
            buffer.add(doc.place, || {
                format!(
                    "from {}: its glyphs take at least {} of the glyph buffer, whose size is 1",
                    secs(doc.at),
                    num(held)
                )
            });
        }
        match prev {
            None => {
                let first = scratch > IPD + EPS;
                let after_empty = doc.at <= 0.0 || scratch + 1.0 / BDRAW > doc.at + EPS;
                if first && after_empty {
                    late.add(doc.place, || {
                        format!(
                            "from {}, the first: painting it takes at least {}s, more than the initial painting delay of 1s",
                            secs(doc.at),
                            num(scratch)
                        )
                    });
                }
            }
            Some(p) => {
                let text: f64 = doc
                    .glyphs
                    .iter()
                    .map(|(g, (a, copy, ren))| {
                        if p.glyphs.contains_key(g) {
                            a / copy
                        } else {
                            a / ren
                        }
                    })
                    .sum();
                let images: f64 = doc
                    .images
                    .iter()
                    .map(|(uri, (area, size))| {
                        if p.images.contains_key(uri) {
                            area / ICPY
                        } else {
                            size / IDEC
                        }
                    })
                    .sum();
                let dur = (1.0 + doc.paint) / BDRAW + text + images;
                let room = doc.at - p.at;
                if dur > room + EPS {
                    late.add(doc.place, || {
                        format!(
                            "from {}: painting it takes at least {}s, but the one before is presented from {}, {}s earlier",
                            secs(doc.at),
                            num(dur),
                            secs(p.at),
                            num(room)
                        )
                    });
                } else if scratch > IPD + EPS {
                    later.add(doc.place, || {
                        format!(
                            "from {}: painting it from scratch takes at least {}s",
                            secs(doc.at),
                            num(scratch)
                        )
                    });
                }
            }
        }
        prev = Some(doc);
    }
    let message = match (late.total > 0, buffer.total > 0) {
        (true, true) => format!("The IMSC {v} Hypothetical Render Model cannot paint the timed text document in time, and its glyph buffer overflows."),
        (true, false) => format!("The IMSC {v} Hypothetical Render Model cannot paint some of the timed text document in time."),
        (false, true) => format!("The glyph buffer of the IMSC {v} Hypothetical Render Model overflows on the timed text document."),
        (false, false) => String::new(),
    };
    if !message.is_empty() {
        let total = late.total + buffer.total;
        let mut places = late.shown;
        places.extend(buffer.shown);
        places.sort_by_key(|(at, _)| *at);
        places.truncate(crate::mxf::ttml_imsc::MAX_PLACES);
        out.push(Finding {
            rule: &imsc1::RenderModelExceeded,
            message,
            places,
            total,
        });
    }
    if later.total > 0 {
        out.push(Finding {
            rule: &imsc1::RenderModelLaterStart,
            message: format!("Parts of the timed text document take over 1s to paint from scratch, so the IMSC {v} Hypothetical Render Model fails if started there."),
            places: later.shown,
            total: later.total,
        });
    }
}

/// A number in a finding: up to three decimals.
fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}
