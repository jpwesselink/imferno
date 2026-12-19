//! Output Profile List checks beyond the schema: the prose of SMPTE
//! ST 2067-100:2014 and the macros of ST 2067-101, ST 2067-102 and
//! ST 2067-103.
//!
//! The schemas of ST 2067-100 and of the macros of the other three are
//! checked by the XSD pass ([`crate::xsd::validate_opl_xml`]); the structure
//! of the macros is also checked here, as these checks read it. The
//! edition of a macro follows from its namespace (see the catalogue of each
//! spec). ST 2067-102:2017 and 2022 share a namespace: a FillColor type takes
//! the edition whose base ColorEncodingType is that of the enclosing crop
//! (2017 under ST 2067-101:2014, 2022 under ST 2067-101:2018); a
//! ColorEncoding URI is checked against 2022 and that choice is reported.
//! ST 2067-103 editions differ only in the MCA dictionary keyword, read
//! from macro and Alias Handles. The output element of a Pixel Encoder is
//! read as `OutputImageSequence` (Table 3 of ST 2067-101:2014), not
//! `OutputReferenceImageSequence` (the heading of its §8.1.2). What cannot be checked (macros of other specifications, Handles
//! of unknown forms, whether the macros fit the essence) is named in one
//! `IMFERNO:Package/OplNotFullyValidated` notice per OPL.

mod schemes;
mod xml;

use std::collections::{HashMap, HashSet};

use crate::assetmap::ImfUuid;
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_100::{self as s100, St2067_100Edition};
use crate::catalogue::st2067_101::{self as s101, St2067_101Edition};
use crate::catalogue::st2067_102::{self as s102, St2067_102Edition};
use crate::catalogue::st2067_103::{self as s103, St2067_103Edition};
use crate::diagnostics::ValidationIssue;
use xml::Element;

const OPL_NS: &str = "http://www.smpte-ra.org/schemas/2067-100/2014";
const DS_NS: &str = "http://www.w3.org/2000/09/xmldsig#";
const ARM_NS: &str = "http://www.smpte-ra.org/schemas/2067-103/2014";
const V100: St2067_100Edition = St2067_100Edition::V2014;

/// The namespace of a part of ST 2067-101 (`crop-macro`) in `edition`.
fn ns101(edition: St2067_101Edition, part: &str) -> String {
    match edition {
        St2067_101Edition::V2014 => format!("http://www.smpte-ra.org/schemas/2067-101/2014/{part}"),
        St2067_101Edition::V2018 => format!("http://www.smpte-ra.org/ns/2067-101/2018/{part}"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Image {
    Decoder,
    Encoder,
    Crop,
    Scale,
}

impl Image {
    const ALL: [(Image, &'static str, &'static str); 4] = [
        (Image::Decoder, "pixel-decoder", "PixelDecoderType"),
        (Image::Encoder, "pixel-encoder", "PixelEncoderType"),
        (Image::Crop, "crop-macro", "ImageCropMacroType"),
        (Image::Scale, "scale-macro", "ImageScaleMacroType"),
    ];

    fn label(self) -> &'static str {
        match self {
            Image::Decoder => "pixel decoder",
            Image::Encoder => "pixel encoder",
            Image::Crop => "image crop",
            Image::Scale => "image scale",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Preset,
    Image(Image, St2067_101Edition),
    AudioRouting,
    /// A type imferno does not know, as written.
    Unknown(String),
}

struct Macro<'a> {
    el: &'a Element,
    name: String,
    kind: Kind,
    /// Input Handles, for the macros imferno knows, with the element path
    /// of each.
    inputs: Vec<(String, String)>,
    /// Output Handles in the context of the macro; `None` when unknown.
    outputs: Option<Vec<String>>,
}

enum Resolved {
    /// The Handle names an entity; the macro producing it, if any.
    Found(Option<usize>),
    /// The Handle has a form imferno knows but names nothing.
    Missing(String),
    /// A form imferno does not know.
    Unknown,
}

/// What the checks of one OPL found.
struct Ctx<'a> {
    tracks: Option<&'a HashSet<ImfUuid>>,
    opl_id: String,
    issues: Vec<ValidationIssue>,
    /// What was not checked, for the OplNotFullyValidated notice.
    skipped: Vec<String>,
    aliases: Vec<(String, String)>,
    macros: Vec<Macro<'a>>,
    ed103: St2067_103Edition,
    mca_handles: usize,
    /// Handles of a form imferno does not know, with where they are used.
    unknown_handles: Vec<String>,
}

impl Ctx<'_> {
    fn add(&mut self, issue: ValidationIssue) {
        self.issues
            .push(issue.with_context("opl_id", self.opl_id.clone()));
    }

    fn skip(&mut self, what: String) {
        if !self.skipped.contains(&what) {
            self.skipped.push(what);
        }
    }

    fn macro_index(&self, name: &str) -> Option<usize> {
        self.macros.iter().position(|m| m.name == name)
    }

    /// What `handle` names in the context of the OPL (ST 2067-100 §8.2, §8.3;
    /// ST 2067-103 Clause 5), following aliases.
    fn resolve(&mut self, handle: &str) -> Resolved {
        let mut handle = handle.to_string();
        let mut visited: HashSet<String> = HashSet::new();
        while let Some(value) = handle.strip_prefix("alias/") {
            let exact = self.aliases.iter().find(|(_, v)| v == value);
            let Some((target, _)) = exact.cloned() else {
                // §8.2.1: other specifications may define more Handles, such
                // as a query or a sub-path on an alias.
                let extended = self.aliases.iter().any(|(_, v)| {
                    value
                        .strip_prefix(v.as_str())
                        .is_some_and(|rest| rest.starts_with(['?', '/']))
                });
                return if extended {
                    Resolved::Unknown
                } else {
                    Resolved::Missing(format!("no Alias has the value '{value}'"))
                };
            };
            if !visited.insert(value.to_string()) {
                return Resolved::Missing("the aliases refer to each other in a loop".into());
            }
            handle = target;
        }
        self.resolve_direct(&handle)
    }

    /// What a Handle other than an alias names.
    fn resolve_direct(&mut self, handle: &str) -> Resolved {
        if handle == "cpl" {
            return Resolved::Found(None);
        }
        if let Some(rest) = handle.strip_prefix("cpl/virtual-tracks/") {
            let (id, query) = match rest.split_once('?') {
                Some((id, q)) => (id, Some(q)),
                None => (rest, None),
            };
            if !is_uuid(id) {
                return Resolved::Unknown;
            }
            if let Some(q) = query {
                if !self.is_mca_query(q) {
                    return Resolved::Unknown;
                }
                self.mca_handles += 1;
            }
            let Some(tracks) = self.tracks else {
                self.skip(
                    "the CPL this OPL applies to is not in the package, so its virtual tracks \
                     were not looked up"
                        .into(),
                );
                return Resolved::Found(None);
            };
            let id = ImfUuid::parse(id).expect("checked uuid");
            return if tracks.contains(&id) {
                Resolved::Found(None)
            } else {
                Resolved::Missing(format!("the CPL has no virtual track {id}"))
            };
        }
        if let Some(rest) = handle.strip_prefix("macros/") {
            let parts: Vec<&str> = rest.splitn(3, '/').collect();
            let Some(i) = self.macro_index(parts[0]) else {
                return Resolved::Missing(format!("no macro is named '{}'", parts[0]));
            };
            // Only an output (§8.2.5) is something a macro uses from another
            // (§7); the macro instance itself (§8.2.4) is not.
            return match parts.as_slice() {
                [_] => Resolved::Found(None),
                [_, "outputs", local] => match &self.macros[i].outputs {
                    None => Resolved::Found(Some(i)),
                    Some(outs) if outs.iter().any(|o| o == local) => Resolved::Found(Some(i)),
                    Some(outs) if outs.is_empty() => {
                        Resolved::Missing(format!("macro '{}' exposes no outputs", parts[0]))
                    }
                    Some(outs) => Resolved::Missing(format!(
                        "macro '{}' has no output '{local}' (its outputs: {})",
                        parts[0],
                        outs.join(", ")
                    )),
                },
                _ => Resolved::Unknown,
            };
        }
        Resolved::Unknown
    }

    /// Whether `query` is an MCA Handle query of the ST 2067-103 edition
    /// applied (Clause 5).
    fn is_mca_query(&self, query: &str) -> bool {
        let dictionary = match self.ed103 {
            St2067_103Edition::V2014 => "MCADictionaryLabelID",
            St2067_103Edition::V2021 => "MCALabelDictionaryID",
        };
        let Some((key, value)) = query.split_once('=') else {
            return false;
        };
        if key == dictionary {
            let parts: Vec<&str> = value.split('.').collect();
            parts.len() == 8
                && parts
                    .iter()
                    .all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
        } else if key == "MCALinkID" {
            is_uuid(value)
        } else if key == "MCATagSymbol" {
            let mut c = value.chars();
            c.next().is_some_and(|f| f.is_ascii_alphabetic())
                && (2..=8).contains(&value.len())
                && c.all(|c| c.is_ascii_alphanumeric())
        } else {
            false
        }
    }

    /// Check one Handle used as input (or alias target): its form
    /// (ST 2067-100 §8.1) and what it names (§8.2); returns the macro it
    /// comes from.
    fn check_handle(&mut self, handle: &str, used_by: &str, at: &str) -> Option<usize> {
        if !is_relative_path(handle) {
            self.add(
                ValidationIssue::from_rule(
                    &s100::HandleNotRelativePath,
                    V100,
                    "A Handle in this OPL is not a relative path.",
                )
                .with_detail(format!("Handle '{handle}' ({used_by})"))
                .with_path(at),
            );
            return None;
        }
        match self.resolve(handle) {
            Resolved::Found(from) => from,
            Resolved::Missing(why) => {
                self.add(
                    ValidationIssue::from_rule(
                        &s100::HandleUnresolved,
                        V100,
                        "A Handle in this OPL points to nothing.",
                    )
                    .with_detail(format!("Handle '{handle}' ({used_by}): {why}"))
                    .with_path(at),
                );
                None
            }
            Resolved::Unknown => {
                self.unknown_handles.push(format!("'{handle}' ({used_by})"));
                None
            }
        }
    }
}

fn is_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}

/// A relative-path reference of RFC 3986 §4.2: URI characters only, no
/// scheme, not starting with `/`.
fn is_relative_path(h: &str) -> bool {
    if h.is_empty() || h.starts_with('/') {
        return false;
    }
    let first = h.split(['/', '?', '#']).next().unwrap_or("");
    if first.contains(':') {
        return false;
    }
    let b = h.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'%' {
            if i + 2 >= b.len() {
                return false;
            }
            if !(b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit()) {
                return false;
            }
            i += 3;
            continue;
        }
        let ok = c.is_ascii_alphanumeric() || b"-._~:/?#@!$&'()*+,;=".contains(&c);
        if !ok {
            return false;
        }
        i += 1;
    }
    true
}

/// `xs:nonNegativeInteger` / `xs:positiveInteger`.
fn is_integer(s: &str, positive: bool) -> bool {
    let d = s.trim().strip_prefix('+').unwrap_or(s.trim());
    !d.is_empty()
        && d.chars().all(|c| c.is_ascii_digit())
        && (!positive || d.chars().any(|c| c != '0'))
}

/// The ST 2067-103 Gain type: a decimal from -20 to 20 with at most one
/// fraction digit (Table 4).
fn is_gain(s: &str) -> bool {
    let s = s.trim();
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    if (int.is_empty() && frac.is_empty())
        || !int.chars().all(|c| c.is_ascii_digit())
        || !frac.chars().all(|c| c.is_ascii_digit())
        || frac.trim_end_matches('0').len() > 1
    {
        return false;
    }
    s.parse::<f64>().is_ok_and(|v| (-20.0..=20.0).contains(&v))
}

/// The one child `name` of `el`; a problem when there is none or several.
/// What is wrong with the structure of a macro, and the element path of
/// the first fault (the element with a wrong value, or the one that lacks
/// a child or has too many).
#[derive(Default)]
struct Problems {
    list: Vec<String>,
    at: Option<String>,
}

impl Problems {
    fn push(&mut self, at: &Element, what: String) {
        if self.at.is_none() {
            self.at = Some(at.path());
        }
        self.list.push(what);
    }

    fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// `issue` with the problems as detail, at the first one.
    fn into_issue(self, issue: ValidationIssue) -> ValidationIssue {
        let issue = issue.with_detail(self.list.join("; "));
        match self.at {
            Some(at) => issue.with_path(at),
            None => issue,
        }
    }
}

fn one<'a>(
    el: &'a Element,
    ns: &'a str,
    name: &'a str,
    problems: &mut Problems,
) -> Option<&'a Element> {
    let v: Vec<&Element> = el.all(ns, name).collect();
    match v.len() {
        0 => {
            problems.push(el, format!("{} has no {name}", el.name));
            None
        }
        1 => Some(v[0]),
        n => {
            problems.push(el, format!("{} has {n} {name} elements", el.name));
            Some(v[0])
        }
    }
}

/// An optional child; a problem when there are several.
fn optional<'a>(
    el: &'a Element,
    ns: &'a str,
    name: &'a str,
    problems: &mut Problems,
) -> Option<&'a Element> {
    let v: Vec<&Element> = el.all(ns, name).collect();
    if v.len() > 1 {
        problems.push(el, format!("{} has {} {name} elements", el.name, v.len()));
    }
    v.first().copied()
}

/// The Handle of an input sequence element.
fn input_handle(
    seq: Option<&Element>,
    ns: &str,
    problems: &mut Problems,
    inputs: &mut Vec<(String, String)>,
) {
    if let Some(h) = seq.and_then(|s| one(s, ns, "Handle", problems)) {
        inputs.push((h.text.trim().to_string(), h.path()));
    }
}

/// Check the elements of an ST 2067-101 macro (its Table); returns its
/// input Handles.
fn image_macro(
    ctx: &mut Ctx,
    m: &Macro,
    kind: Image,
    ed: St2067_101Edition,
) -> Vec<(String, String)> {
    let el = m.el;
    let mut problems = Problems::default();
    let mut inputs = Vec::new();
    match kind {
        Image::Decoder => {
            let ns = ns101(ed, "pixel-decoder");
            let input = one(el, &ns, "InputImageSequence", &mut problems);
            input_handle(input, &ns, &mut problems, &mut inputs);
            one(el, &ns, "OutputReferenceImageSequence", &mut problems);
        }
        Image::Encoder => {
            let ns = ns101(ed, "pixel-encoder");
            let input = one(el, &ns, "InputReferenceImageSequence", &mut problems);
            input_handle(input, &ns, &mut problems, &mut inputs);
            let out = one(el, &ns, "OutputImageSequence", &mut problems);
            if let Some(enc) = out.and_then(|o| one(o, &ns, "ColorEncoding", &mut problems)) {
                color_encoding(ctx, m, ed, enc);
            }
        }
        Image::Crop => {
            let ns = ns101(ed, "crop-macro");
            let input = one(el, &ns, "InputImageSequence", &mut problems);
            input_handle(input, &ns, &mut problems, &mut inputs);
            if let Some(input) = input {
                if let Some(r) = one(input, &ns, "ReferenceRectangle", &mut problems) {
                    let v = r.text.trim();
                    if !["Stored", "Sampled", "Display", "Active"].contains(&v) {
                        problems.push(
                            r,
                            format!(
                                "ReferenceRectangle '{v}' is not Stored, Sampled, Display or Active"
                            ),
                        );
                    }
                }
                if let Some(inset) = one(input, &ns, "Inset", &mut problems) {
                    padding(inset, &ns, &mut problems);
                }
            }
            if let Some(out) = one(el, &ns, "OutputImageSequence", &mut problems) {
                if let Some(p) = one(out, &ns, "Padding", &mut problems) {
                    padding(p, &ns, &mut problems);
                }
                if let Some(fill) = one(out, &ns, "FillColor", &mut problems) {
                    fill_color(ctx, m, ed, fill);
                }
            }
        }
        Image::Scale => {
            let ns = ns101(ed, "scale-macro");
            let (input_name, output_name) = match ed {
                St2067_101Edition::V2014 => ("InputImageSequence", "OutputImageSequence"),
                St2067_101Edition::V2018 => (
                    "InputReferenceImageSequence",
                    "OutputReferenceImageSequence",
                ),
            };
            let input = one(el, &ns, input_name, &mut problems);
            input_handle(input, &ns, &mut problems, &mut inputs);
            if let Some(out) = one(el, &ns, output_name, &mut problems) {
                for dim in ["Height", "Width"] {
                    if let Some(d) = one(out, &ns, dim, &mut problems) {
                        if !is_integer(&d.text, true) {
                            problems.push(
                                d,
                                format!("{dim} '{}' is not a positive integer", d.text.trim()),
                            );
                        }
                    }
                }
                if let Some(b) = one(out, &ns, "BoundaryCondition", &mut problems) {
                    if b.text != "null" && b.text != "mirror" {
                        problems.push(
                            b,
                            format!("BoundaryCondition '{}' is not null or mirror", b.text),
                        );
                    }
                }
                if let Some(a) = one(out, &ns, "Algorithm", &mut problems) {
                    let lanczos = ns101(ed, "lanczos");
                    match &a.xsi_type {
                        None => problems.push(
                            a,
                            "Algorithm has no xsi:type naming a scaling algorithm".into(),
                        ),
                        Some((ns, local)) if *ns == lanczos && local == "LanczosType" => {
                            if let Some(p) = a.attr("parameterA") {
                                if !is_integer(p, true) {
                                    problems.push(
                                        a,
                                        format!(
                                            "Lanczos parameterA '{p}' is not a positive integer"
                                        ),
                                    );
                                }
                            }
                        }
                        Some(_) => ctx.skip(format!(
                            "the scaling algorithm {} of macro '{}'",
                            a.xsi_type_raw.as_deref().unwrap_or(""),
                            m.name
                        )),
                    }
                }
            }
        }
    }
    if !problems.is_empty() {
        let rule = match kind {
            Image::Decoder => &s101::PixelDecoderStructure,
            Image::Encoder => &s101::PixelEncoderStructure,
            Image::Crop => &s101::ImageCropStructure,
            Image::Scale => &s101::ImageScaleStructure,
        };
        let message = format!(
            "The {} macro '{}' is not built as its standard requires.",
            kind.label(),
            m.name
        );
        ctx.add(problems.into_issue(ValidationIssue::from_rule(rule, ed, message)));
    }
    inputs
}

/// The Left, Right, Top and Bottom of an Inset or Padding (Table 4).
fn padding(el: &Element, ns: &str, problems: &mut Problems) {
    for side in ["Left", "Right", "Top", "Bottom"] {
        if let Some(v) = optional(el, ns, side, problems) {
            if !is_integer(&v.text, false) {
                problems.push(
                    v,
                    format!(
                        "{} {side} '{}' is not a non-negative integer",
                        el.name,
                        v.text.trim()
                    ),
                );
            }
        }
    }
}

/// The ST 2067-102 edition of a ColorEncoding URI namespace. The URI is an
/// `xs:anyURI`, so nothing ties it to an edition of ST 2067-101; 2017 and
/// 2022 share their namespace and the newer one is applied (reported as
/// EditionAssumed).
fn ed102(ns: &str) -> Option<St2067_102Edition> {
    match ns {
        schemes::NS_2014 => Some(St2067_102Edition::V2014),
        schemes::NS_2017 => Some(St2067_102Edition::V2022),
        _ => None,
    }
}

/// The ST 2067-102 edition of a FillColor type in namespace `ns` inside a
/// crop of ST 2067-101 edition `ed101`. The types of a 2067-102 edition
/// derive from the ColorEncodingType of one 2067-101 edition (each
/// edition's §4 schema): 2014 and 2017 from 2067-101:2014, 2022 from
/// 2067-101:2018. `Err` when the namespace is a 2067-102 one but no
/// edition of it fits `ed101`.
fn fill_ed102(ns: &str, ed101: St2067_101Edition) -> Option<Result<St2067_102Edition, ()>> {
    use St2067_101Edition as A;
    use St2067_102Edition as B;
    match (ns, ed101) {
        (schemes::NS_2014, A::V2014) => Some(Ok(B::V2014)),
        (schemes::NS_2017, A::V2014) => Some(Ok(B::V2017)),
        (schemes::NS_2017, A::V2018) => Some(Ok(B::V2022)),
        (schemes::NS_2014, A::V2018) => Some(Err(())),
        _ => None,
    }
}

fn deprecated(ctx: &mut Ctx, ed: St2067_102Edition, scheme: &str, m: &Macro, at: &Element) {
    if ed == St2067_102Edition::V2022 && schemes::DEPRECATED_2022.contains(&scheme) {
        ctx.add(
            ValidationIssue::from_rule(
                &s102::DeprecatedColorScheme,
                ed,
                format!("Macro '{}' uses a deprecated color scheme.", m.name),
            )
            .with_detail(format!(
                "{scheme}; ST 2067-102:2022 recommends its VideoDataRange variant"
            ))
            .with_path(at.path()),
        );
    }
}

/// ST 2067-101 §9.2.4.3 and ST 2067-102 §4.2: the FillColor of a crop.
fn fill_color(ctx: &mut Ctx, m: &Macro, ed: St2067_101Edition, fill: &Element) {
    let unknown = |ctx: &mut Ctx, why: String| {
        ctx.add(
            ValidationIssue::from_rule(
                &s101::FillColorUnknown,
                ed,
                format!(
                    "The fill color of macro '{}' names no pixel color scheme.",
                    m.name
                ),
            )
            .with_detail(why)
            .with_path(fill.path()),
        );
    };
    let Some((ns, local)) = &fill.xsi_type else {
        return unknown(ctx, "FillColor has no xsi:type".into());
    };
    let raw = fill.xsi_type_raw.clone().unwrap_or_default();
    let e102 = match fill_ed102(ns, ed) {
        None => {
            ctx.skip(format!("the fill color type {raw} of macro '{}'", m.name));
            return;
        }
        Some(Err(())) => {
            return unknown(
                ctx,
                format!(
                    "FillColor type {raw} is a type of ST 2067-102:2014, derived from the \
                     ColorEncodingType of ST 2067-101:2014, not of ST 2067-101:{} that this \
                     macro follows",
                    e101_label(ed)
                ),
            );
        }
        Some(Ok(e)) => e,
    };
    let Some(scheme) = schemes::type_scheme(local) else {
        return unknown(
            ctx,
            format!(
                "FillColor type {raw} is not a type of ST 2067-102:{}",
                e102_label(e102)
            ),
        );
    };
    let Some(levels) = schemes::levels(e102, scheme) else {
        return unknown(
            ctx,
            format!(
                "FillColor type {raw} is not a type of ST 2067-102:{}",
                e102_label(e102)
            ),
        );
    };
    let values: Vec<&str> = fill.text.split_whitespace().collect();
    let ok = values.len() == 3
        && values.iter().all(|v| {
            let d = v.strip_prefix('+').unwrap_or(v);
            !d.is_empty()
                && d.chars().all(|c| c.is_ascii_digit())
                && d.parse::<u64>().is_ok_and(|n| n < u64::from(levels))
        });
    if !ok {
        ctx.add(
            ValidationIssue::from_rule(
                &s102::PixelValueOutOfRange,
                e102,
                format!(
                    "The fill color of macro '{}' is not a valid pixel value.",
                    m.name
                ),
            )
            .with_detail(format!(
                "FillColor '{}' of type {raw}: three integers from 0 to {} expected",
                fill.text.trim(),
                levels - 1
            ))
            .with_path(fill.path()),
        );
    }
    deprecated(ctx, e102, scheme, m, fill);
}

fn e102_label(e: St2067_102Edition) -> &'static str {
    use crate::diagnostics::rule::Edition;
    e.label()
}

fn e101_label(e: St2067_101Edition) -> &'static str {
    use crate::diagnostics::rule::Edition;
    e.label()
}

/// ST 2067-101 §8.1.2.2: the ColorEncoding of a pixel encoder.
fn color_encoding(ctx: &mut Ctx, m: &Macro, ed: St2067_101Edition, at: &Element) {
    let uri = at.text.trim();
    let found = [schemes::NS_2014, schemes::NS_2017]
        .into_iter()
        .find_map(|ns| {
            uri.strip_prefix(ns)
                .and_then(|r| r.strip_prefix('#'))
                .map(|f| (ns, f))
        });
    let Some((ns, scheme)) = found else {
        ctx.skip(format!(
            "the color encoding '{uri}' of macro '{}' is not a scheme of ST 2067-102",
            m.name
        ));
        return;
    };
    let e102 = ed102(ns).expect("known namespace");
    if schemes::levels(e102, scheme).is_none() {
        ctx.add(
            ValidationIssue::from_rule(
                &s101::ColorEncodingUnknown,
                ed,
                format!(
                    "The color encoding of macro '{}' names no pixel color scheme.",
                    m.name
                ),
            )
            .with_detail(format!(
                "ColorEncoding '{uri}': ST 2067-102:{} defines no scheme '{scheme}'",
                e102_label(e102)
            ))
            .with_path(at.path()),
        );
        return;
    }
    deprecated(ctx, e102, scheme, m, at);
}

/// Check an ST 2067-103 Audio Routing and Mixing Macro (Tables 2-4,
/// §6.2.1, §6.3.3); returns its input Handles and its outputs.
fn audio_macro(ctx: &mut Ctx, m: &Macro) -> (Vec<(String, String)>, Vec<String>) {
    let ed = ctx.ed103;
    let mut problems = Problems::default();
    let mut inputs = Vec::new();
    let mut outputs: Vec<String> = Vec::new();
    let mut output_els: Vec<&Element> = Vec::new();
    if let Some(list) = one(m.el, ARM_NS, "OutputEntityList", &mut problems) {
        let channels: Vec<&Element> = list.all(ARM_NS, "OutputAudioChannel").collect();
        if channels.is_empty() {
            problems.push(list, "OutputEntityList has no OutputAudioChannel".into());
        }
        for ch in channels {
            if let Some(el) = one(ch, ARM_NS, "Handle", &mut problems) {
                let h = el.text.trim().to_string();
                if outputs.contains(&h) {
                    ctx.add(
                        ValidationIssue::from_rule(
                            &s103::DuplicateOutputChannelHandle,
                            ed,
                            format!(
                                "Two output channels of macro '{}' have the same Handle.",
                                m.name
                            ),
                        )
                        .with_detail(format!("Handle '{h}'"))
                        .with_path(el.path()),
                    );
                } else {
                    outputs.push(h);
                    output_els.push(el);
                }
            }
            let Some(list) = one(ch, ARM_NS, "InputEntityList", &mut problems) else {
                continue;
            };
            let entities: Vec<&Element> = list.all(ARM_NS, "InputEntity").collect();
            if entities.is_empty() {
                problems.push(list, "InputEntityList has no InputEntity".into());
            }
            let mut seen: Vec<String> = Vec::new();
            for e in entities {
                if let Some(el) = one(e, ARM_NS, "Handle", &mut problems) {
                    let h = el.text.trim().to_string();
                    if seen.contains(&h) {
                        ctx.add(
                            ValidationIssue::from_rule(
                                &s103::DuplicateInputEntityHandle,
                                ed,
                                format!(
                                    "An output channel of macro '{}' uses the same input twice.",
                                    m.name
                                ),
                            )
                            .with_detail(format!("Handle '{h}'"))
                            .with_path(el.path()),
                        );
                    } else {
                        seen.push(h.clone());
                        inputs.push((h, el.path()));
                    }
                }
                if let Some(g) = optional(e, ARM_NS, "Gain", &mut problems) {
                    if !is_gain(&g.text) {
                        problems.push(
                            g,
                            format!(
                                "Gain '{}' is not a decimal from -20 to 20 with at most one fraction digit",
                                g.text.trim()
                            ),
                        );
                    }
                }
            }
        }
    }
    for (h, el) in outputs.iter().zip(&output_els) {
        if !is_relative_path(h) {
            problems.push(el, format!("output Handle '{h}' is not a relative path"));
        }
    }
    if !problems.is_empty() {
        ctx.add(problems.into_issue(ValidationIssue::from_rule(
            &s103::AudioRoutingStructure,
            ed,
            format!(
                "The audio routing macro '{}' is not built as its standard requires.",
                m.name
            ),
        )));
    }
    (inputs, outputs)
}

fn kind_of(el: &Element) -> Kind {
    let Some((ns, local)) = &el.xsi_type else {
        return Kind::Unknown("(no xsi:type)".into());
    };
    if ns == OPL_NS && local == "PresetMacroType" {
        return Kind::Preset;
    }
    if ns == ARM_NS && local == "AudioRoutingMixingMacroType" {
        return Kind::AudioRouting;
    }
    for ed in [St2067_101Edition::V2014, St2067_101Edition::V2018] {
        for (kind, part, ty) in Image::ALL {
            if *ns == ns101(ed, part) && local == ty {
                return Kind::Image(kind, ed);
            }
        }
    }
    Kind::Unknown(el.xsi_type_raw.clone().unwrap_or_default())
}

/// Whether the MCA Handles of the OPL (in audio routing macros and in Alias
/// handle attributes) use the ST 2067-103:2014 dictionary keyword
/// (`?MCADictionaryLabelID=`) and the 2021 one (`?MCALabelDictionaryID=`).
fn mca_keywords(all: &[&Element]) -> (bool, bool) {
    let handles: Vec<&str> = all
        .iter()
        .filter_map(|e| {
            if e.ns == ARM_NS && e.name == "Handle" {
                Some(e.text.trim())
            } else if e.ns == OPL_NS && e.name == "Alias" {
                e.attr("handle").map(str::trim)
            } else {
                None
            }
        })
        .collect();
    (
        handles.iter().any(|h| h.contains("?MCADictionaryLabelID=")),
        handles.iter().any(|h| h.contains("?MCALabelDictionaryID=")),
    )
}

/// The ST 2067-103 edition the OPL `xml` follows: 2014 when its MCA Handles
/// use only the 2014 dictionary keyword, else 2021 (the newest; the
/// editions share their namespace).
pub(crate) fn st2067_103_edition(xml: &str) -> St2067_103Edition {
    let Ok(root) = xml::parse(xml) else {
        return St2067_103Edition::V2021;
    };
    let mut all = Vec::new();
    walk(&root, &mut all);
    match mca_keywords(&all) {
        (true, false) => St2067_103Edition::V2014,
        _ => St2067_103Edition::V2021,
    }
}

/// Every element under `el`, depth first.
fn walk<'a>(el: &'a Element, out: &mut Vec<&'a Element>) {
    out.push(el);
    for c in &el.children {
        walk(c, out);
    }
}

/// Check the OPL document `xml` beyond its schema. `cpl_virtual_tracks`
/// are the virtual track Ids of the CPL the OPL applies to, when that CPL
/// is available; without it, Handles into the CPL are not checked.
///
/// Returns nothing for a document that is not a well-formed ST 2067-100
/// OPL (the schema pass reports that).
pub fn validate_opl(
    xml: &str,
    cpl_virtual_tracks: Option<&HashSet<ImfUuid>>,
) -> Vec<ValidationIssue> {
    let root = match xml::parse(xml) {
        Ok(root) => root,
        Err(xml::ParseError::Malformed) => return Vec::new(),
        Err(xml::ParseError::TooDeep) => {
            return vec![ValidationIssue::from_rule(
                &imferno::OplNotFullyValidated,
                ImfernoEdition::Current,
                "Skipped part of this OPL that imferno cannot check.",
            )
            .with_detail(format!(
                "Not checked: the whole OPL, whose elements nest deeper than {} levels.",
                xml::MAX_DEPTH
            ))];
        }
    };
    if root.ns != OPL_NS || root.name != "OutputProfileList" {
        return Vec::new();
    }
    let opl_id = root
        .first(OPL_NS, "Id")
        .map(|e| e.text.trim().to_string())
        .unwrap_or_default();

    // Evidence for the editions of the shared namespaces.
    let mut all = Vec::new();
    walk(&root, &mut all);
    let (has14, has21) = mca_keywords(&all);
    let ed103 = if has14 && !has21 {
        St2067_103Edition::V2014
    } else {
        St2067_103Edition::V2021
    };
    // A ColorEncoding URI in the namespace 2017 and 2022 share; FillColor
    // types take their edition from the crop macro instead.
    let encodings_2017: Vec<&str> = all
        .iter()
        .filter(|e| e.name == "ColorEncoding")
        .filter_map(|e| {
            e.text
                .trim()
                .strip_prefix(schemes::NS_2017)
                .and_then(|r| r.strip_prefix('#'))
        })
        .collect();
    let uses_2017 = !encodings_2017.is_empty();
    let only_2022 = encodings_2017.iter().any(|s| schemes::only_2022(s));

    let mut ctx = Ctx {
        tracks: cpl_virtual_tracks,
        opl_id,
        issues: Vec::new(),
        skipped: Vec::new(),
        aliases: Vec::new(),
        macros: Vec::new(),
        ed103,
        mca_handles: 0,
        unknown_handles: Vec::new(),
    };

    // §5.2.11, §5.2.12: Signer and Signature together.
    let signer = root.first(OPL_NS, "Signer");
    let signature = root.first(DS_NS, "Signature");
    match (signer, signature) {
        (Some(s), None) => ctx.add(
            ValidationIssue::from_rule(
                &s100::SignerWithoutSignature,
                V100,
                "The OPL has a Signer but no Signature.",
            )
            .with_path(s.path()),
        ),
        (None, Some(s)) => ctx.add(
            ValidationIssue::from_rule(
                &s100::SignatureWithoutSigner,
                V100,
                "The OPL has a Signature but no Signer.",
            )
            .with_path(s.path()),
        ),
        _ => {}
    }

    // §5.2.9: aliases, no two with the same value.
    // The element path of each alias.
    let mut alias_at: Vec<String> = Vec::new();
    if let Some(list) = root.first(OPL_NS, "AliasList") {
        for a in list.all(OPL_NS, "Alias") {
            let pair = (
                a.attr("handle").unwrap_or("").trim().to_string(),
                a.text.trim().to_string(),
            );
            ctx.aliases.push(pair);
            alias_at.push(a.path());
        }
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for (_, v) in &ctx.aliases {
        *counts.entry(v.as_str()).or_default() += 1;
    }
    let mut dup_aliases: Vec<(String, usize)> = counts
        .into_iter()
        .filter(|(_, n)| *n > 1)
        .map(|(v, n)| (v.to_string(), n))
        .collect();
    dup_aliases.sort();
    for (v, n) in dup_aliases {
        // At the second alias of that name.
        let second = ctx
            .aliases
            .iter()
            .enumerate()
            .filter(|(_, (_, value))| *value == v)
            .nth(1)
            .map(|(i, _)| alias_at[i].clone());
        let issue = ValidationIssue::from_rule(
            &s100::DuplicateAlias,
            V100,
            "Two aliases in this OPL have the same name.",
        )
        .with_detail(format!("Alias '{v}' appears {n} times"));
        ctx.add(match second {
            Some(at) => issue.with_path(at),
            None => issue,
        });
    }

    // §5.2.10: macros, no two with the same Name.
    let macro_els: Vec<&Element> = root
        .first(OPL_NS, "MacroList")
        .map(|l| l.all(OPL_NS, "Macro").collect())
        .unwrap_or_default();
    let mut names: Vec<String> = Vec::new();
    let mut reported: HashSet<String> = HashSet::new();
    for el in macro_els {
        let name_el = el.first(OPL_NS, "Name");
        let name = name_el
            .map(|n| n.text.trim().to_string())
            .unwrap_or_default();
        if names.contains(&name) && !name.is_empty() && reported.insert(name.clone()) {
            ctx.add(
                ValidationIssue::from_rule(
                    &s100::DuplicateMacroName,
                    V100,
                    "Two macros in this OPL have the same name.",
                )
                .with_detail(format!("Macro name '{name}'"))
                .with_path(name_el.map_or_else(|| el.path(), |n| n.path())),
            );
        }
        names.push(name.clone());
        let kind = kind_of(el);
        let outputs = match &kind {
            // Annex B: "A Preset Macro instance does not expose outputs."
            Kind::Preset => Some(Vec::new()),
            // ST 2067-101 §7.3, §8.3, §9.4, §10.3.
            Kind::Image(..) => Some(vec!["images".to_string()]),
            Kind::AudioRouting => Some(Vec::new()),
            Kind::Unknown(_) => None,
        };
        ctx.macros.push(Macro {
            el,
            name,
            kind,
            inputs: Vec::new(),
            outputs,
        });
    }

    // Annex B: a Preset Macro is the only macro.
    let preset = ctx.macros.iter().find(|m| m.kind == Kind::Preset);
    if let Some(at) = preset.filter(|_| ctx.macros.len() > 1).map(|m| m.el.path()) {
        ctx.add(
            ValidationIssue::from_rule(
                &s100::PresetNotAlone,
                V100,
                "An OPL with a preset macro has other macros too.",
            )
            .with_detail(format!("{} macros in the MacroList", ctx.macros.len()))
            .with_path(at),
        );
    }

    // The macros of ST 2067-101 and ST 2067-103.
    let mut unknown = Vec::new();
    for i in 0..ctx.macros.len() {
        let m = &ctx.macros[i];
        let m = Macro {
            el: m.el,
            name: m.name.clone(),
            kind: m.kind.clone(),
            inputs: Vec::new(),
            outputs: None,
        };
        match m.kind.clone() {
            Kind::Image(kind, ed) => {
                ctx.macros[i].inputs = image_macro(&mut ctx, &m, kind, ed);
            }
            Kind::AudioRouting => {
                let (inputs, outputs) = audio_macro(&mut ctx, &m);
                ctx.macros[i].inputs = inputs;
                ctx.macros[i].outputs = Some(outputs);
            }
            Kind::Unknown(t) => unknown.push(format!("{t} ('{}')", m.name)),
            Kind::Preset => {}
        }
    }

    // §8: alias targets.
    for ((handle, value), at) in ctx.aliases.clone().into_iter().zip(alias_at) {
        let used_by = format!("Alias '{value}'");
        let alias_handle = format!("alias/{value}");
        if !is_relative_path(&alias_handle) {
            ctx.add(
                ValidationIssue::from_rule(
                    &s100::HandleNotRelativePath,
                    V100,
                    "A Handle in this OPL is not a relative path.",
                )
                .with_detail(format!("Handle '{alias_handle}' (the Alias value)"))
                .with_path(&at),
            );
        }
        // A missing handle attribute is a schema error (XSD pass).
        if !handle.is_empty() {
            ctx.check_handle(&handle, &used_by, &at);
        }
    }

    // §7, §8: macro inputs resolve to something listed before the macro.
    for i in 0..ctx.macros.len() {
        let name = ctx.macros[i].name.clone();
        for (h, at) in ctx.macros[i].inputs.clone() {
            let used_by = format!("input of macro '{name}'");
            if let Some(j) = ctx.check_handle(&h, &used_by, &at) {
                if j >= i {
                    ctx.add(
                        ValidationIssue::from_rule(
                            &s100::MacroOrder,
                            V100,
                            format!("Macro '{name}' uses the output of a macro that is not listed before it."),
                        )
                        .with_detail(format!(
                            "Handle '{h}' comes from macro '{}', at position {} of the MacroList; '{name}' is at position {}",
                            ctx.macros[j].name,
                            j + 1,
                            i + 1
                        ))
                        .with_path(&at),
                    );
                }
            }
        }
    }

    // What was not checked.
    if !unknown.is_empty() {
        ctx.skip(format!(
            "{} macro(s) of a type imferno does not know: {}",
            unknown.len(),
            unknown.join(", ")
        ));
    }
    if let Some(first) = ctx.unknown_handles.first() {
        let n = ctx.unknown_handles.len();
        ctx.skip(format!(
            "{n} Handle(s) of a form neither ST 2067-100 nor ST 2067-103 defines, the first {first}"
        ));
    }
    if ctx.mca_handles > 0 {
        ctx.skip(format!(
            "the audio channels {} MCA Handle(s) select, which are in the Track Files",
            ctx.mca_handles
        ));
    }
    if ctx
        .macros
        .iter()
        .any(|m| matches!(m.kind, Kind::Image(..) | Kind::AudioRouting))
    {
        ctx.skip(
            "whether the macros fit the essence they are applied to (image or audio, pixel \
             representation), which only the essence shows"
                .into(),
        );
    }

    // Editions of shared namespaces.
    // Only the MCA dictionary keyword differs between the editions of
    // ST 2067-103; without it no check depends on the edition.
    if has14 && has21 {
        ctx.add(ValidationIssue::from_notice(
            &imferno::EditionAssumed,
            ImfernoEdition::Current,
            &format!(
                "Could not tell which ST 2067-103 edition this OPL follows, so it was checked \
                 against ST 2067-103:2021. That is the newest; ST 2067-103:2014 and \
                 ST 2067-103:2021 share its namespace `{ARM_NS}`, and its MCA Handles use the \
                 dictionary keyword of both editions."
            ),
        ));
    }
    if uses_2017 && !only_2022 {
        ctx.add(ValidationIssue::from_notice(
            &imferno::EditionAssumed,
            ImfernoEdition::Current,
            &format!(
                "Could not tell which ST 2067-102 edition the ColorEncoding URIs of this OPL \
                 follow, so they were checked against ST 2067-102:2022. That is the newest; \
                 ST 2067-102:2017 and ST 2067-102:2022 share the namespace `{}`, and these \
                 URIs name no scheme only the 2022 edition defines.",
                schemes::NS_2017
            ),
        ));
    }

    if !ctx.skipped.is_empty() {
        let detail = format!("Not checked: {}.", ctx.skipped.join("; "));
        ctx.add(
            ValidationIssue::from_rule(
                &imferno::OplNotFullyValidated,
                ImfernoEdition::Current,
                "Skipped part of this OPL that imferno cannot check.",
            )
            .with_detail(detail),
        );
    }
    ctx.issues
}

/// Check every OPL of `pkg` ([`validate_opl`]) against its CPL, when the
/// package holds that CPL.
pub(crate) fn validate_package_opls(
    pkg: &crate::package::Imferno,
    report: &mut crate::diagnostics::ValidationReport,
) {
    let mut opls: Vec<_> = pkg.opl_xml_content.iter().collect();
    opls.sort_by_key(|(_, (file, _))| file.clone());
    for (asset_id, (file, xml)) in opls {
        let tracks = pkg
            .output_profile_lists
            .get(asset_id)
            .and_then(|opl| {
                pkg.composition_playlists
                    .iter()
                    .find(|(_, cpl)| cpl.id == opl.composition_playlist_id)
            })
            .and_then(|(cpl_asset, _)| pkg.cpl_xml_content.get(cpl_asset))
            .map(|cpl_xml| cpl_virtual_tracks(cpl_xml));
        for mut issue in validate_opl(xml, tracks.as_ref()) {
            issue.location.file = Some(std::path::PathBuf::from(file));
            report.add(issue);
        }
    }
}

/// The virtual track Ids (`TrackId` of every Sequence) of a CPL document.
pub(crate) fn cpl_virtual_tracks(cpl_xml: &str) -> HashSet<ImfUuid> {
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"<(?:[A-Za-z_][\w.-]*:)?TrackId>\s*([^<\s]+)\s*</").expect("regex")
    });
    RE.captures_iter(cpl_xml)
        .filter_map(|c| ImfUuid::parse(&c[1]).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths() {
        assert!(is_relative_path("macros/a-1/outputs/images"));
        assert!(is_relative_path("cpl/virtual-tracks/x?MCATagSymbol=chL"));
        assert!(is_relative_path("alias/MainAudio/L"));
        assert!(!is_relative_path("/macros/a"));
        assert!(!is_relative_path("urn:x"));
        assert!(!is_relative_path("a b"));
        assert!(!is_relative_path("a%2"));
        assert!(is_relative_path("a%20b"));
        assert!(!is_relative_path(""));
    }

    #[test]
    fn gains() {
        for ok in ["0", "-20", "20", "-1.3", "+6.0", "1.20", ".5"] {
            assert!(is_gain(ok), "{ok}");
        }
        for bad in ["-20.1", "21", "1.25", "x", "", "."] {
            assert!(!is_gain(bad), "{bad}");
        }
    }

    #[test]
    fn integers() {
        assert!(is_integer("0", false));
        assert!(!is_integer("0", true));
        assert!(is_integer(" +12 ", true));
        assert!(!is_integer("-1", false));
    }

    #[test]
    fn cpl_tracks_are_read_with_any_prefix() {
        let t = cpl_virtual_tracks(
            "<TrackId>urn:uuid:883f7e10-8923-4540-8e1d-b01b3ca177dd</TrackId>\
             <cc:TrackId> urn:uuid:54263c13-18ab-4456-8b66-2c48584da330 </cc:TrackId>",
        );
        assert_eq!(t.len(), 2);
    }
}
