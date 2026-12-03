//! A bounded reading of the TTML timing model, for ST 2067-2 §6.3.3: the
//! time coordinate after which no element of a timed text document is
//! active, as far as the document fixes it.
//!
//! The document is read as TTML1 lays out timing for parallel time
//! containers (§10.4): the `begin`, `end` and `dur` of each element of the
//! body are offsets from the begin of its parent, and an element is cut
//! off at the end of its parent. Time expressions are clock-time
//! (`hh:mm:ss`, with a fraction or with frames and sub-frames) and
//! offset-time (`h`, `m`, `s`, `ms`, `f`, `t`), with the frame rate, frame
//! rate multiplier, sub-frame rate and tick rate of the root element.
//!
//! Only what the document fixes is used: an element without an `end` or
//! `dur` of its own (its end is implicit or indefinite) counts from its
//! begin only. The result is therefore a lower bound of the time after
//! which no element is active: a native duration below it is short in
//! every reading of the document.
//!
//! A document that uses a `seq` time container, a time base other than
//! `media`, a time expression that cannot be read, more than
//! [`MAX_ELEMENTS`] elements or more than [`MAX_DEPTH`] levels is not
//! evaluated.

const TT_NS: &str = "http://www.w3.org/ns/ttml";
const TTP_NS: &str = "http://www.w3.org/ns/ttml#parameter";

/// Most elements read.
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
    /// A `seq` time container.
    SeqContainer,
    /// A `ttp:timeBase` other than `media`.
    TimeBase(String),
    /// A time expression or timing parameter that cannot be read.
    Expression(String),
    /// More elements or levels than are read.
    TooLarge,
}

impl std::fmt::Display for NotEvaluated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotEvaluated::NotTtml => f.write_str("the document is not a TTML document"),
            NotEvaluated::SeqContainer => f.write_str("the document uses a seq time container"),
            NotEvaluated::TimeBase(b) => write!(f, "the document's timeBase is {b}, not media"),
            NotEvaluated::Expression(e) => write!(f, "the time expression '{e}' cannot be read"),
            NotEvaluated::TooLarge => write!(
                f,
                "the document has more than {MAX_ELEMENTS} elements or {MAX_DEPTH} levels"
            ),
        }
    }
}

/// The timing parameters of the root element.
#[derive(Debug, Clone, Copy)]
struct Params {
    /// Frames per second: ttp:frameRate times ttp:frameRateMultiplier.
    frame_rate: f64,
    sub_frame_rate: f64,
    tick_rate: f64,
}

impl Default for Params {
    fn default() -> Self {
        // TTML1 §6.2: frameRate 30, subFrameRate 1, tickRate 1 when no
        // frameRate is given.
        Params {
            frame_rate: 30.0,
            sub_frame_rate: 1.0,
            tick_rate: 1.0,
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

/// A TTML time expression, in seconds.
fn time_expression(value: &str, p: &Params) -> Option<f64> {
    let v = value.trim();
    let secs = if v.contains(':') {
        // clock-time: hours ":" minutes ":" seconds (fraction | ":" frames
        // ("." sub-frames)?)?
        let parts: Vec<&str> = v.split(':').collect();
        let (h, m, rest, frames) = match parts.as_slice() {
            [h, m, s] => (*h, *m, *s, None),
            [h, m, s, f] => (*h, *m, *s, Some(*f)),
            _ => return None,
        };
        if h.len() < 2 || m.len() != 2 {
            return None;
        }
        let (h, m) = (digits(h)?, digits(m)?);
        let s = match frames {
            None => {
                let (whole, frac) = rest.split_once('.').unwrap_or((rest, ""));
                if whole.len() != 2 || (rest.contains('.') && frac.is_empty()) {
                    return None;
                }
                number(rest)?
            }
            Some(f) => {
                if rest.len() != 2 {
                    return None;
                }
                let (fr, sub) = f.split_once('.').map_or((f, None), |(a, b)| (a, Some(b)));
                let frames = digits(fr)?;
                let sub = match sub {
                    Some(s) => digits(s)?,
                    None => 0.0,
                };
                digits(rest)? + frames / p.frame_rate + sub / (p.frame_rate * p.sub_frame_rate)
            }
        };
        if m >= 60.0 || s >= 61.0 {
            return None;
        }
        h * 3600.0 + m * 60.0 + s
    } else {
        // offset-time: time-count fraction? metric.
        let split = v.find(|c: char| c.is_ascii_alphabetic())?;
        let (count, metric) = v.split_at(split);
        let count = number(count)?;
        match metric {
            "h" => count * 3600.0,
            "m" => count * 60.0,
            "s" => count,
            "ms" => count / 1000.0,
            "f" => count / p.frame_rate,
            "t" => count / p.tick_rate,
            _ => return None,
        }
    };
    (secs.is_finite() && (0.0..=MAX_SECONDS).contains(&secs)).then_some(secs)
}

/// The timing parameters of the root element `tt`.
fn root_params(
    e: &quick_xml::events::BytesStart<'_>,
    reader: &quick_xml::NsReader<&[u8]>,
) -> Result<Params, NotEvaluated> {
    use quick_xml::name::ResolveResult;
    let mut frame_rate: Option<f64> = None;
    let mut multiplier = 1.0;
    let mut sub_frame_rate = 1.0;
    let mut tick_rate: Option<f64> = None;
    for a in e.attributes().flatten() {
        let (ns, local) = reader.resolver().resolve_attribute(a.key);
        if !matches!(ns, ResolveResult::Bound(n) if n.as_ref() == TTP_NS) {
            continue;
        }
        let value = a.value.trim().to_string();
        let bad = || NotEvaluated::Expression(value.clone());
        match local.as_ref() {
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
            "timeBase" if value != "media" => return Err(NotEvaluated::TimeBase(value)),
            _ => {}
        }
    }
    let base = frame_rate.unwrap_or(30.0);
    Ok(Params {
        frame_rate: base * multiplier,
        sub_frame_rate,
        // TTML1 §6.2.11: without a tickRate, the effective frame rate
        // (frameRate × frameRateMultiplier) × subFrameRate when a frameRate
        // is given, else 1. (TTML1 is read from the W3C Recommendation; it
        // is not in the local SMPTE spec cache.)
        tick_rate: tick_rate.unwrap_or(if frame_rate.is_some() {
            base * multiplier * sub_frame_rate
        } else {
            1.0
        }),
    })
}

/// One open element of the body.
#[derive(Debug, Clone, Copy)]
struct Open {
    /// Begin, in document time.
    begin: f64,
    /// The latest the element can end: its own `end` or `dur`, cut off at
    /// its ancestors'; `None` when none of them fixes one.
    cap: Option<f64>,
    /// The element is never active (it begins at or after its cap).
    inactive: bool,
}

/// The time, in seconds of document time, after which no element of the
/// body of `doc` is active, as far as the document fixes it (see the
/// module documentation); `Ok(None)` when no element of the body is active
/// at a time the document fixes.
pub fn last_active_time(doc: &str) -> Result<Option<f64>, NotEvaluated> {
    use quick_xml::events::Event;
    use quick_xml::name::ResolveResult;

    let mut reader = quick_xml::NsReader::from_str(doc);
    let mut params = Params::default();
    let mut seen_root = false;
    // Depth of the element tree, and the open elements of the body.
    let mut depth = 0usize;
    let mut body_depth: Option<usize> = None;
    let mut stack: Vec<Open> = Vec::new();
    let mut elements = 0usize;
    let mut last: Option<f64> = None;
    loop {
        let (ns, event) = reader
            .read_resolved_event()
            .map_err(|_| NotEvaluated::NotTtml)?;
        let in_tt = matches!(ns, ResolveResult::Bound(n) if n.as_ref() == TT_NS);
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(event, Event::Empty(_));
                elements += 1;
                if elements > MAX_ELEMENTS || depth >= MAX_DEPTH {
                    return Err(NotEvaluated::TooLarge);
                }
                let local = e.local_name();
                if !seen_root {
                    if !in_tt || local.as_ref() != "tt" {
                        return Err(NotEvaluated::NotTtml);
                    }
                    seen_root = true;
                    params = root_params(e, &reader)?;
                }
                let starts_body =
                    body_depth.is_none() && in_tt && local.as_ref() == "body" && depth == 1;
                if starts_body || body_depth.is_some() {
                    if starts_body {
                        body_depth = Some(depth);
                    }
                    let parent = stack.last().copied().unwrap_or(Open {
                        begin: 0.0,
                        cap: None,
                        inactive: false,
                    });
                    let mut begin_rel: Option<f64> = None;
                    let mut end_rel: Option<f64> = None;
                    let mut dur: Option<f64> = None;
                    for a in e.attributes().flatten() {
                        // Timing attributes are in no namespace.
                        if a.key.prefix().is_some() {
                            continue;
                        }
                        let value = a.value.to_string();
                        let read = |v: &str| {
                            time_expression(v, &params)
                                .ok_or_else(|| NotEvaluated::Expression(v.trim().to_string()))
                        };
                        match a.key.local_name().as_ref() {
                            "begin" => begin_rel = Some(read(&value)?),
                            "end" => {
                                // "indefinite" is no end the document fixes.
                                if value.trim() != "indefinite" {
                                    end_rel = Some(read(&value)?);
                                }
                            }
                            "dur" => {
                                if value.trim() != "indefinite" {
                                    dur = Some(read(&value)?);
                                }
                            }
                            "timeContainer" if value.trim() == "seq" => {
                                return Err(NotEvaluated::SeqContainer)
                            }
                            _ => {}
                        }
                    }
                    let begin = parent.begin + begin_rel.unwrap_or(0.0);
                    let own_end = match (end_rel.map(|e| parent.begin + e), dur.map(|d| begin + d))
                    {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    };
                    let cap = match (own_end, parent.cap) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    };
                    let inactive = parent.inactive || cap.is_some_and(|c| c <= begin);
                    if !inactive {
                        // Active from `begin`, until `cap` when that is
                        // fixed; with its end not fixed, at least at
                        // `begin`.
                        let t = cap.filter(|_| own_end.is_some()).unwrap_or(begin);
                        if own_end.is_some() || begin_rel.is_some() {
                            last = Some(last.map_or(t, |l: f64| l.max(t)));
                        }
                    }
                    if !empty {
                        stack.push(Open {
                            begin,
                            cap,
                            inactive,
                        });
                    }
                }
                if !empty {
                    depth += 1;
                } else if starts_body {
                    body_depth = None;
                }
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if let Some(b) = body_depth {
                    stack.pop();
                    if depth == b {
                        body_depth = None;
                    }
                }
            }
            Event::Eof => {
                return if seen_root {
                    Ok(last)
                } else {
                    Err(NotEvaluated::NotTtml)
                };
            }
            _ => {}
        }
    }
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

    fn last(params: &str, body: &str) -> Result<Option<f64>, NotEvaluated> {
        last_active_time(&doc(params, body))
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
        let r = last("", r#"<div end="5s"><p begin="6s" end="9s">a</p></div>"#).unwrap();
        assert!(close(r, 5.0));
    }

    #[test]
    fn an_open_end_counts_from_the_begin_only() {
        let r = last("", r#"<p begin="8s">a</p>"#).unwrap();
        assert!(close(r, 8.0));
        let r = last("", r#"<p begin="1s" end="indefinite">a</p>"#).unwrap();
        assert!(close(r, 1.0));
        assert_eq!(last("", "<p>untimed</p>").unwrap(), None);
        assert_eq!(last("", "").unwrap(), None);
    }

    #[test]
    fn documents_that_are_not_evaluated() {
        assert_eq!(
            last("", r#"<div timeContainer="seq"><p dur="1s">a</p></div>"#),
            Err(NotEvaluated::SeqContainer)
        );
        assert_eq!(
            last(r#"ttp:timeBase="smpte""#, r#"<p begin="10:00:00:00">a</p>"#),
            Err(NotEvaluated::TimeBase("smpte".into()))
        );
        assert_eq!(
            last("", r#"<p begin="soon">a</p>"#),
            Err(NotEvaluated::Expression("soon".into()))
        );
        assert_eq!(last_active_time("<x/>"), Err(NotEvaluated::NotTtml));
        assert_eq!(last_active_time("<tt"), Err(NotEvaluated::NotTtml));
        let deep = format!("{}{}", "<span>".repeat(80), "</span>".repeat(80));
        assert_eq!(last("", &deep), Err(NotEvaluated::TooLarge));
    }
}
