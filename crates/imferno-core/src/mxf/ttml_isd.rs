//! The intermediate synchronic documents of a timed text document, for the
//! IMSC rules that need them: IMSC 1.0 (under ST 2067-2:2016) with the
//! construction of TTML1 §9.3.3, IMSC 1.1 (under :2020) with that of TTML2
//! §11.3.1.3.
//!
//! The timing of the body and of the regions comes from the model of the
//! document ([`crate::mxf::ttml_model::Model`]), the regions (their place
//! in the root container and their computed styles) from
//! [`crate::mxf::ttml_style::Layout`]. Between two times at which some
//! element becomes active or stops being active the document shows one
//! intermediate synchronic document (taken to be shown only while body is
//! active); what it holds is worked out per region from the content that
//! is active then:
//!
//! - **Selected content.** Text (an anonymous span), a `br` (which the
//!   construction never prunes), under IMSC 1.1 an `image` element (also
//!   one with no children), and
//!   under the Image Profile a `div` with smpte:backgroundImage (which
//!   IMSC 1.0 §8.2.3 and 1.1 §9.2.3 do not count as empty). It is selected
//!   into region R while it is active and R is active, when it or its
//!   nearest ancestor with a region attribute names R (the [associate
//!   region] procedure; its ancestors without a region attribute hold a
//!   descendant that names R, so they are associated with R too), or into
//!   the default region when the document has no regions.
//! - **Presented regions** (IMSC 1.0 §6.8.1, 1.1 §7.12.1.1). An active
//!   region whose computed tts:display is not none, tts:visibility not
//!   hidden and tts:opacity not 0, and that has content selected into it,
//!   or a tts:showBackground of always with a background colour that is
//!   not transparent.
//!
//! What cannot be decided is left out, so that what is reported holds
//! whatever the reading: a region whose styles are not resolved, that has
//! a set or animate child (or under IMSC 1.1 an animate or condition
//! attribute), or whose timing cannot be read is never counted as
//! presented; content under a condition attribute (IMSC 1.1), a set or
//! animate element, and text directly in an element that is in no region
//! are not counted as selected. A document that is not evaluated by the
//! timing model, has an inline region (TTML2 §11.3.1.2), or more than
//! [`crate::mxf::ttml_style::MAX_REGIONS`] regions is not checked; the
//! timing model bounds the number of nodes, and so of times, to
//! [`crate::mxf::ttml_timing::MAX_ELEMENTS`]. Overlap is tested for at most
//! [`MAX_PAIRS`] pairs of regions in all, and the divs of a region are
//! followed for at most [`MAX_DIV_SPANS`] pieces of content and divs above
//! them; past either, that rule reports nothing.

use std::collections::{BTreeMap, HashSet};

use crate::catalogue::imsc1::{self, Imsc1Edition};
use crate::mxf::ttml::start_tag;
use crate::mxf::ttml_imsc::{Finding, Places, Profile};
use crate::mxf::ttml_style::{IsdLayout, Show};
use crate::mxf::ttml_timing::{self, merge, Tag, TreeNode};

/// Most tests of a pair of regions for overlap, in all.
pub const MAX_PAIRS: usize = 1 << 22;
/// Most intervals kept of the divs that hold content (one per piece of
/// content and div above it), in all.
pub const MAX_DIV_SPANS: usize = 1 << 20;

/// An active interval; an end of `None` never comes.
pub(crate) type Span = (f64, Option<f64>);

/// The region a key stands for: an index into [`IsdLayout::regions`], or
/// the default region.
pub(crate) const DEFAULT: usize = usize::MAX;

/// What the intermediate synchronic documents give.
#[derive(Debug, Default)]
pub(crate) struct Isd {
    pub(crate) findings: Vec<Finding>,
    /// Where a document said to be progressively decodable shows a p
    /// after a p that comes later in the document (IMSC 1.0 §6.7.2, 1.1
    /// §7.8.2), and what.
    pub(crate) out_of_order: Option<(usize, String)>,
}

/// Where an element is flowed (TTML1 §9.3.3, TTML2 §11.3.1.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ctx {
    Default,
    Region(usize),
    /// Neither it nor an ancestor names a region, and the document has
    /// regions.
    Unassigned,
    /// It names another region than an ancestor does, or a region the
    /// document does not have.
    None,
}

fn intersect(a: Span, b: Span) -> Option<Span> {
    let begin = a.0.max(b.0);
    let end = match (a.1, b.1) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (x, y) => x.or(y),
    };
    (end.is_none_or(|e| e > begin)).then_some((begin, end))
}

/// A time in a finding, in seconds.
pub(crate) fn secs(t: f64) -> String {
    let s = format!("{t:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("{s}s")
}

/// The begin and end of each span of `spans`, as events for `key`.
pub(crate) fn events(spans: &[Span], key: usize, out: &mut Vec<(f64, bool, usize)>) {
    for (b, e) in spans {
        out.push((*b, true, key));
        if let Some(e) = e {
            out.push((*e, false, key));
        }
    }
}

/// Sort events by time; each group of one time is handed to `f` with the
/// time once its events are applied to the multiset `on`.
pub(crate) fn sweep(
    mut ev: Vec<(f64, bool, usize)>,
    on: &mut BTreeMap<usize, usize>,
    mut f: impl FnMut(f64, &BTreeMap<usize, usize>, &[usize]) -> bool,
) {
    ev.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut i = 0;
    let mut added = Vec::new();
    while i < ev.len() {
        let t = ev[i].0;
        added.clear();
        while i < ev.len() && ev[i].0 == t {
            let (_, add, key) = ev[i];
            if add {
                *on.entry(key).or_default() += 1;
                added.push(key);
            } else if let Some(n) = on.get_mut(&key) {
                *n -= 1;
                if *n == 0 {
                    on.remove(&key);
                }
            }
            i += 1;
        }
        added.retain(|k| on.contains_key(k));
        if !f(t, on, &added) {
            return;
        }
    }
}

/// What the intermediate synchronic documents are made of: the content
/// selected into each region and when each region is active.
pub(crate) struct Selection {
    /// Where each node of the tree is flowed.
    ctx: Vec<Ctx>,
    /// The interval in which each region is active, within that of body;
    /// `None` when its timing cannot be read.
    pub(crate) times: Vec<Option<Option<Span>>>,
    /// The content selected into each region: (node, region, interval).
    pub(crate) selected: Vec<(usize, usize, Span)>,
}

/// The content selected into the regions of `layout` from `tree`, and when
/// the regions are active; `None` when the document is not checked (an
/// inline region, or regions the layout did not keep).
pub(crate) fn select(
    tree: &ttml_timing::Tree,
    ed: Imsc1Edition,
    profile: Option<Profile>,
    layout: &IsdLayout,
) -> Option<Selection> {
    if tree.inline_region || tree.regions.len() != layout.regions.len() {
        return None;
    }
    let v1_1 = ed == Imsc1Edition::V1_1;
    let image = profile == Some(Profile::Image);
    let nodes = &tree.nodes;
    let no_regions = layout.regions.is_empty();

    // Where each node is flowed, and whether a condition is on it or an
    // ancestor (parents come before children).
    let mut ctx = Vec::with_capacity(nodes.len());
    let mut cond = Vec::with_capacity(nodes.len());
    for n in nodes {
        let parent = n.parent.map(|p| ctx[p]);
        let c = match (parent, n.region.as_deref()) {
            (Some(Ctx::None), _) => Ctx::None,
            (_, Some(id)) => match layout.ids.get(id) {
                Some(&i) => match parent {
                    Some(Ctx::Region(j)) if j != i => Ctx::None,
                    _ => Ctx::Region(i),
                },
                None => Ctx::None,
            },
            (Some(c), None) => c,
            (None, None) if no_regions => Ctx::Default,
            (None, None) => Ctx::Unassigned,
        };
        ctx.push(c);
        cond.push(v1_1 && (n.condition || n.parent.is_some_and(|p| cond[p])));
    }

    // The interval in which a region is active, when it is known, within
    // that of body: no document is taken to be shown while body is not
    // active.
    let body = nodes
        .first()
        .filter(|n| n.tag == Tag::Body)
        .and_then(|n| n.active);
    let within = |a: Option<Span>| a.and_then(|a| body.and_then(|b| intersect(a, b)));
    let times: Vec<Option<Option<Span>>> = tree
        .regions
        .iter()
        .map(|r| r.read.then(|| within(r.active)))
        .collect();
    let region_time = |key: usize| -> Option<Option<Span>> {
        if key == DEFAULT {
            Some(within(Some((0.0, None))))
        } else {
            times[key]
        }
    };

    // The content selected into each region: (node, region, interval).
    let mut selected: Vec<(usize, usize, Span)> = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        let content = match n.tag {
            Tag::Text | Tag::Br => true,
            Tag::Image => v1_1,
            Tag::Div => image && n.background_image,
            _ => false,
        };
        let key = match ctx[i] {
            Ctx::Default => DEFAULT,
            Ctx::Region(r) => r,
            _ => continue,
        };
        let (true, false, Some(span)) = (content, cond[i], n.active) else {
            continue;
        };
        if let Some(Some(active)) = region_time(key) {
            if let Some(s) = intersect(span, active) {
                selected.push((i, key, s));
            }
        }
    }
    Some(Selection {
        ctx,
        times,
        selected,
    })
}

/// The intermediate synchronic documents of `doc` and what the rules ask
/// of them (see the module documentation). `tree` gives the timed body of
/// `doc` and the timing of its regions. `image_size` gives the size in
/// pixels of the image a URI names, when known, for the Hypothetical
/// Render Model.
pub(crate) fn check(
    doc: &str,
    tree: &dyn Fn() -> Result<ttml_timing::Tree, ttml_timing::NotEvaluated>,
    ed: Imsc1Edition,
    profile: Option<Profile>,
    layout: Option<IsdLayout>,
    progressive: bool,
    image_size: &dyn Fn(&str) -> Option<(u32, u32)>,
) -> Isd {
    let mut out = Isd::default();
    let Some(layout) = layout else {
        return out;
    };
    let Ok(tree) = tree() else {
        return out;
    };
    let Some(Selection {
        ctx,
        times,
        selected,
    }) = select(&tree, ed, profile, &layout)
    else {
        return out;
    };
    let v1_1 = ed == Imsc1Edition::V1_1;
    let image = profile == Some(Profile::Image);
    let nodes = &tree.nodes;
    let no_regions = layout.regions.is_empty();
    let show = |key: usize| {
        if key == DEFAULT {
            layout.default_show
        } else {
            layout.regions[key].show
        }
    };

    if !no_regions {
        presented_regions(&layout, &times, &selected, ed, &mut out, &show);
    }
    if image {
        divs(doc, nodes, &layout, &selected, ed, &mut out, &show, v1_1);
    }
    if progressive {
        out.out_of_order = order(doc, nodes, &selected);
    }
    // The Hypothetical Render Model (IMSC 1.0 §6.10, 1.1 §7.10), when all
    // it reads is known: no animation, (1.1) no condition, every region
    // read, no content in no region.
    let known = profile.is_some()
        && !nodes
            .iter()
            .any(|n| n.tag == Tag::Other || (v1_1 && n.condition))
        && (0..layout.regions.len()).all(|k| times[k].is_some() && show(k) != Show::Unknown)
        && (!no_regions || layout.default_show != Show::Unknown)
        && nodes.iter().enumerate().all(|(i, n)| {
            let content = match n.tag {
                Tag::Text | Tag::Br => true,
                Tag::Image => v1_1,
                Tag::Div => image && n.background_image,
                _ => false,
            };
            !content || n.active.is_none() || matches!(ctx[i], Ctx::Default | Ctx::Region(_))
        });
    if known {
        crate::mxf::ttml_hrm::check(
            nodes,
            &layout,
            &selected,
            &times,
            &show,
            ed,
            image_size,
            &mut out.findings,
        );
    }
    out
}

/// No two presented regions overlap (1.0 §6.8.2, 1.1 §7.12.1.2), and at
/// most 4 are presented (1.0 §6.8.3, 1.1 §7.12.1.3).
fn presented_regions(
    layout: &IsdLayout,
    times: &[Option<Option<Span>>],
    selected: &[(usize, usize, Span)],
    ed: Imsc1Edition,
    out: &mut Isd,
    show: &dyn Fn(usize) -> Show,
) {
    let mut content: Vec<Vec<Span>> = vec![Vec::new(); layout.regions.len()];
    for (_, key, s) in selected {
        if *key != DEFAULT {
            content[*key].push(*s);
        }
    }
    let mut ev = Vec::new();
    for (key, spans) in content.into_iter().enumerate() {
        let Some(Some(active)) = times[key] else {
            continue;
        };
        match show(key) {
            Show::Always => events(&[active], key, &mut ev),
            Show::WithContent => events(&merge(spans), key, &mut ev),
            Show::Never | Show::Unknown => {}
        }
    }
    let (mut many, mut overlaps) = (Places::default(), Places::default());
    let mut tested: HashSet<(usize, usize)> = HashSet::new();
    let mut pairs = 0usize;
    let mut capped = false;
    let mut on = BTreeMap::new();
    sweep(ev, &mut on, |t, on, added| {
        if on.len() > 4 {
            let at = added
                .last()
                .or(on.keys().next())
                .map_or(0, |k| layout.regions[*k].at);
            many.add(at, || {
                let names: Vec<&str> = on
                    .keys()
                    .take(8)
                    .map(|k| layout.regions[*k].label.as_str())
                    .collect();
                let more = if on.len() > names.len() { ", …" } else { "" };
                format!(
                    "from {}, {} regions are presented: {}{more}",
                    secs(t),
                    on.len(),
                    names.join(", ")
                )
            });
        }
        if !capped {
            for &a in added {
                for &b in on.keys() {
                    pairs += 1;
                    if pairs > MAX_PAIRS {
                        capped = true;
                        return true;
                    }
                    let pair = (a.min(b), a.max(b));
                    if a == b || !tested.insert(pair) {
                        continue;
                    }
                    if layout.overlap(pair.0, pair.1) {
                        let (first, second) = (&layout.regions[pair.0], &layout.regions[pair.1]);
                        overlaps.add(second.at, || {
                            format!(
                                "{} ({}) and {} ({}) overlap, both presented from {}",
                                first.label,
                                layout.place(pair.0),
                                second.label,
                                layout.place(pair.1),
                                secs(t)
                            )
                        });
                    }
                }
            }
        }
        true
    });
    let v = label(ed);
    if overlaps.total > 0 && !capped {
        out.findings.push(Finding {
            rule: &imsc1::PresentedRegionsOverlap,
            message: format!("Regions of the timed text document that are presented at the same time overlap, which IMSC {v} does not allow."),
            places: overlaps.shown,
            total: overlaps.total,
        });
    }
    if many.total > 0 {
        out.findings.push(Finding {
            rule: &imsc1::TooManyPresentedRegions,
            message: format!("The timed text document presents more than 4 regions at the same time, which IMSC {v} does not allow."),
            places: many.shown,
            total: many.total,
        });
    }
}

pub(crate) fn label(ed: Imsc1Edition) -> &'static str {
    match ed {
        Imsc1Edition::V1_0 => "1.0",
        Imsc1Edition::V1_1 => "1.1",
    }
}

/// Image Profile: each presented region holds at most one div, and that
/// div is a presented image (1.0 §8.2.2, 1.1 §9.2.2). Every div above the
/// content counts, so a div around the image div is a second div (and one
/// without an image), as the text reads literally.
#[allow(clippy::too_many_arguments)]
fn divs(
    doc: &str,
    nodes: &[TreeNode],
    layout: &IsdLayout,
    selected: &[(usize, usize, Span)],
    ed: Imsc1Edition,
    out: &mut Isd,
    show: &dyn Fn(usize) -> Show,
    v1_1: bool,
) {
    // The intervals in which each div holds selected content, per region.
    let mut held: BTreeMap<(usize, usize), Vec<Span>> = BTreeMap::new();
    let mut kept = 0usize;
    for &(i, key, s) in selected {
        if !matches!(show(key), Show::WithContent | Show::Always) {
            continue;
        }
        let mut at = Some(i);
        while let Some(j) = at {
            if nodes[j].tag == Tag::Div {
                kept += 1;
                if kept > MAX_DIV_SPANS {
                    return;
                }
                held.entry((key, j)).or_default().push(s);
            }
            at = nodes[j].parent;
        }
    }
    let region_label = |key: usize| {
        if key == DEFAULT {
            "the default region".to_string()
        } else {
            layout.regions[key].label.clone()
        }
    };
    let (mut not_image, mut two) = (Places::default(), Places::default());
    let mut ev: BTreeMap<usize, Vec<(f64, bool, usize)>> = BTreeMap::new();
    for ((key, j), spans) in held {
        let spans = merge(spans);
        let n = &nodes[j];
        if !(n.background_image || (v1_1 && n.image_child)) {
            if let Some((b, _)) = spans.first() {
                let b = *b;
                not_image.add(n.at, || {
                    format!(
                        "{} in {} from {}: it shows no image",
                        start_tag(doc, n.at),
                        region_label(key),
                        secs(b)
                    )
                });
            }
        }
        events(&spans, j, ev.entry(key).or_default());
    }
    for (key, ev) in ev {
        let mut seen: HashSet<usize> = HashSet::new();
        let mut on = BTreeMap::new();
        sweep(ev, &mut on, |t, on, added| {
            if on.len() > 1 {
                for &d in added {
                    if !seen.insert(d) {
                        continue;
                    }
                    let other = on.keys().copied().find(|o| *o != d).unwrap_or(d);
                    two.add(nodes[d].at, || {
                        format!(
                            "{} and {} are both in {} from {}",
                            start_tag(doc, nodes[other].at),
                            start_tag(doc, nodes[d].at),
                            region_label(key),
                            secs(t)
                        )
                    });
                }
            }
            true
        });
    }
    let v = label(ed);
    let message = match (two.total > 0, not_image.total > 0) {
        (true, true) => format!("A region of the timed text document holds two divs at once, and a div with no image, which the IMSC {v} Image Profile does not allow."),
        (true, false) => format!("A region of the timed text document holds more than one div at the same time, which the IMSC {v} Image Profile does not allow."),
        (false, true) => format!("A region of the timed text document holds a div that shows no image, which the IMSC {v} Image Profile does not allow."),
        (false, false) => return,
    };
    let mut places = two.shown;
    places.extend(not_image.shown);
    places.sort_by_key(|(at, _)| *at);
    places.truncate(crate::mxf::ttml_imsc::MAX_PLACES);
    out.findings.push(Finding {
        rule: &imsc1::ImageProfileRegionDivs,
        message,
        places,
        total: two.total + not_image.total,
    });
}

/// The condition of progressive decodability on the order of the
/// intermediate synchronic documents (1.0 §6.7.2, 1.1 §7.8.2): of two
/// documents A and B, A does not start after B when A includes a p that
/// comes before the p elements B includes. Reported only where it fails
/// whichever way "any" is read: a p A surely includes (content selected
/// into a region) comes before every p that is active in B, B surely
/// includes a p, and B starts earlier.
fn order(
    doc: &str,
    nodes: &[TreeNode],
    selected: &[(usize, usize, Span)],
) -> Option<(usize, String)> {
    // Keys: the node index for a p that is active, past `n` for a p
    // that surely is included.
    let n = nodes.len();
    let mut ev = Vec::new();
    for (j, node) in nodes.iter().enumerate() {
        if let (Tag::P, Some(s)) = (node.tag, node.active) {
            events(&[s], j, &mut ev);
        }
    }
    let mut under: BTreeMap<usize, Vec<Span>> = BTreeMap::new();
    for &(i, _, s) in selected {
        let mut at = nodes[i].parent;
        while let Some(j) = at {
            if nodes[j].tag == Tag::P {
                under.entry(j).or_default().push(s);
                break;
            }
            at = nodes[j].parent;
        }
    }
    for (p, spans) in under {
        events(&merge(spans), n + p, &mut ev);
    }
    // The latest first p (as far as known) of the documents so far that
    // include a p, and when.
    let mut latest: Option<(usize, f64)> = None;
    let mut found = None;
    let mut on = BTreeMap::new();
    sweep(ev, &mut on, |t, on, _| {
        let included = on.range(n..).next().map(|(k, _)| k - n);
        let active = on.range(..n).next().map(|(k, _)| *k);
        if let (Some(a), Some((b, tb))) = (included, latest) {
            if a < b {
                found = Some((
                    nodes[a].at,
                    format!(
                        "{} is shown from {}, after {} (further on in the document) from {}",
                        start_tag(doc, nodes[a].at),
                        secs(t),
                        start_tag(doc, nodes[b].at),
                        secs(tb)
                    ),
                ));
                return false;
            }
        }
        // Only a document that surely includes a p has a first p; the
        // first active p is a lower bound of it.
        if let (Some(_), Some(b)) = (included, active) {
            if latest.is_none_or(|(l, _)| b > l) {
                latest = Some((b, t));
            }
        }
        true
    });
    found
}
