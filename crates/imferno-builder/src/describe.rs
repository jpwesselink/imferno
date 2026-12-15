//! The changes of a rule mutation in words, for its description (see
//! [`crate::readme::mutation_description`]).
//!
//! An XML edit names its element by number (`cpl/0/Id#13`); the words name
//! what that element is in the package the mutation starts from: the Id
//! of the README in the Packing List, the SourceDuration of Resource 2 of
//! the MainAudioSequence in the CPL. The edits are applied one after the
//! other, as the builder applies them, so a later edit is read in the
//! document the earlier ones left. Numbers count from 1.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::recipe::{MutationSpec, Recipe};
use crate::xml_edit::{Doc, XmlOp};
use crate::Imp;

/// The XML documents of a base preset as built, and what each file of the
/// package is.
struct BaseDocs {
    cpls: Vec<String>,
    pkl: String,
    assetmap: String,
    opls: Vec<String>,
    scms: Vec<String>,
    /// File name → what it is (`the picture Track File`).
    files: Vec<(String, String)>,
    /// The base recipe (for the bounds of its documents).
    recipe: Recipe,
}

impl BaseDocs {
    fn build(name: &str, seed: u64) -> Option<BaseDocs> {
        let recipe = Recipe::preset(name, seed).ok()?;
        let imp = Imp::from_recipe(&recipe).ok()?;
        let docs = imp.documents();
        let written = imp.write_to_memory();
        let text = |pred: &dyn Fn(&str) -> bool| {
            written
                .iter()
                .find(|(n, _)| pred(n))
                .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        };
        let mut files = Vec::new();
        let ncpl = docs.cpls.len();
        for (k, (n, _)) in docs.cpls.iter().enumerate() {
            files.push((n.clone(), cpl_label(k, ncpl)));
        }
        for t in &imp.track_files {
            files.push((t.file_name.clone(), format!("the {}", track_file(&t.role))));
        }
        let mut opls = Vec::new();
        let mut scms = Vec::new();
        for (_, n, bytes, _) in &docs.other_assets {
            let t = String::from_utf8_lossy(bytes).into_owned();
            if n.starts_with("OPL_") {
                files.push((n.clone(), "the Output Profile List".into()));
                opls.push(t);
            } else if n.starts_with("SCM_") {
                files.push((n.clone(), "the Sidecar Composition Map".into()));
                scms.push(t);
            } else if n == crate::readme::FILE_NAME {
                files.push((n.clone(), "the README".into()));
            } else if let Some(role) = n
                .strip_prefix("SIDECAR_")
                .and_then(|r| r.strip_suffix(".txt"))
            {
                files.push((n.clone(), format!("the sidecar file {role}")));
            }
        }
        let pkl = text(&|n| n.starts_with("PKL_"))?;
        if let Some((n, _)) = written.iter().find(|(n, _)| n.starts_with("PKL_")) {
            files.push((n.clone(), "the Packing List".into()));
        }
        Some(BaseDocs {
            cpls: docs.cpls.into_iter().map(|(_, x)| x).collect(),
            pkl,
            assetmap: text(&|n| n == "ASSETMAP.xml")?,
            opls,
            scms,
            files,
            recipe,
        })
    }

    /// The base documents of preset `name` built with `seed`, built once.
    fn of(name: &str, seed: u64) -> Option<Arc<BaseDocs>> {
        type Cache = Mutex<HashMap<(String, u64), Arc<BaseDocs>>>;
        static CACHE: OnceLock<Cache> = OnceLock::new();
        let cache = CACHE.get_or_init(Default::default);
        let key = (name.to_string(), seed);
        if let Some(d) = cache.lock().ok()?.get(&key) {
            return Some(d.clone());
        }
        // Built outside the lock: building a package writes its README.
        let d = Arc::new(BaseDocs::build(name, seed)?);
        cache.lock().ok()?.insert(key, d.clone());
        Some(d)
    }

    fn doc(&self, d: Doc) -> Option<&String> {
        match d {
            Doc::Cpl(n) => self.cpls.get(n),
            Doc::Pkl => Some(&self.pkl),
            Doc::AssetMap => Some(&self.assetmap),
            Doc::Opl(n) => self.opls.get(n),
            Doc::Scm(n) => self.scms.get(n),
            Doc::SupplementalPkl | Doc::SupplementalAssetMap => None,
        }
    }

    fn doc_mut(&mut self, d: Doc) -> Option<&mut String> {
        match d {
            Doc::Cpl(n) => self.cpls.get_mut(n),
            Doc::Pkl => Some(&mut self.pkl),
            Doc::AssetMap => Some(&mut self.assetmap),
            Doc::Opl(n) => self.opls.get_mut(n),
            Doc::Scm(n) => self.scms.get_mut(n),
            Doc::SupplementalPkl | Doc::SupplementalAssetMap => None,
        }
    }

    fn doc_label(&self, d: Doc) -> String {
        match d {
            Doc::Cpl(n) => cpl_label(n, self.cpls.len()),
            Doc::Pkl => "the Packing List".into(),
            Doc::AssetMap => "the Asset Map".into(),
            Doc::Opl(_) => "the Output Profile List".into(),
            Doc::Scm(_) => "the Sidecar Composition Map".into(),
            Doc::SupplementalPkl => "the supplemental package's Packing List".into(),
            Doc::SupplementalAssetMap => "the supplemental package's Asset Map".into(),
        }
    }

    /// What the file `path` (an Asset Map Path or Original File Name) is.
    fn file_label(&self, path: &str) -> String {
        let name = path.trim().trim_start_matches("./");
        self.files
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| format!("the asset {name}"))
    }
}

fn cpl_label(n: usize, count: usize) -> String {
    if count == 1 {
        "the CPL".to_string()
    } else {
        format!("CPL {}", n + 1)
    }
}

/// `picture2` → `second picture Track File`, `sadm` → `S-ADM Track File`.
pub fn track_file(role: &str) -> String {
    let (base, second) = match role.strip_suffix('2') {
        Some(b) if !b.is_empty() => (b, true),
        _ => (role, false),
    };
    let name = match base {
        "picture" => "picture",
        "audio" => "audio",
        "audio-51" => "5.1 audio",
        "audiob" => return "audio Track File of the second audio Virtual Track".into(),
        "timed-text" => "timed text",
        "isxd" => "ISXD",
        "iab" => "IAB",
        "sadm" => "S-ADM",
        "adm" => "ADM",
        "anc" => "ancillary data",
        "cdp" => "CDP captions",
        "mpeg" => "MPEG video",
        "unplayed" => return "audio Track File that no CPL plays".into(),
        other => other,
    };
    if second {
        format!("second {name} Track File")
    } else {
        format!("{name} Track File")
    }
}

/// One element of an XML document.
struct Node {
    name: String,
    start: usize,
    parent: Option<usize>,
    /// Its number among the children of its parent of its name, from 0.
    nth: usize,
}

/// The elements of `xml` in document order, and the number of children
/// of each name of each element (`None`: of the document).
#[allow(clippy::type_complexity)]
fn nodes(xml: &str) -> (Vec<Node>, HashMap<(Option<usize>, String), usize>) {
    let mut out: Vec<Node> = Vec::new();
    let mut counts: HashMap<(Option<usize>, String), usize> = HashMap::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut i = 0;
    while let Some(off) = xml[i..].find('<') {
        let at = i + off;
        let rest = &xml[at..];
        if rest.starts_with("<!--") {
            i = at + rest.find("-->").map_or(rest.len(), |e| e + 3);
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            i = at + rest.find("]]>").map_or(rest.len(), |e| e + 3);
            continue;
        }
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[..=end];
        i = at + end + 1;
        if tag.starts_with("<?") || tag.starts_with("<!") {
            continue;
        }
        if let Some(close) = tag.strip_prefix("</") {
            let q = close.trim_end_matches('>').trim();
            let local = q.rsplit(':').next().unwrap_or(q);
            while let Some(top) = stack.pop() {
                if out[top].name == local {
                    break;
                }
            }
            continue;
        }
        let q_end = tag[1..]
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .map_or(tag.len(), |e| e + 1);
        let q = &tag[1..q_end];
        let local = q.rsplit(':').next().unwrap_or(q).to_string();
        let parent = stack.last().copied();
        let count = counts.entry((parent, local.clone())).or_insert(0);
        out.push(Node {
            name: local,
            start: at,
            parent,
            nth: *count,
        });
        *count += 1;
        if !tag.ends_with("/>") {
            stack.push(out.len() - 1);
        }
    }
    (out, counts)
}

/// The text of the first element named `name` at or after `from`.
fn text_after(xml: &str, from: usize, name: &str) -> Option<String> {
    let (ns, _) = nodes(&xml[from..]);
    let n = ns.iter().find(|n| n.name == name)?;
    let s = from + n.start;
    let open = s + xml[s..].find('>')? + 1;
    let close = open + xml[open..].find('<')?;
    Some(xml[open..close].trim().to_string())
}

/// Ancestors that add nothing when there is only one of them.
const TRANSPARENT: &[&str] = &["Segment", "SequenceList", "Signature", "SignedInfo"];

/// `the Resource` or `Resource 2`.
fn named(n: &Node, counts: &HashMap<(Option<usize>, String), usize>) -> String {
    let total = counts
        .get(&(n.parent, n.name.clone()))
        .copied()
        .unwrap_or(1);
    if total > 1 {
        format!("{} {}", n.name, n.nth + 1)
    } else {
        format!("the {}", n.name)
    }
}

/// Where an XML change is: `(what, document)`, rendered as `what in
/// document`; the document is `None` when `what` names it (`the Id of the
/// CPL`).
type Place = (String, Option<String>);

/// The element `element#occurrence` of document `d` in words.
fn place(base: &BaseDocs, d: Doc, element: &str, occurrence: usize) -> Place {
    let label = base.doc_label(d);
    let Some(xml) = base.doc(d) else {
        return (format!("the {element} element"), Some(label));
    };
    if element == "?xml" {
        return (format!("the XML declaration of {label}"), None);
    }
    let (ns, counts) = nodes(xml);
    let Some(idx) = ns
        .iter()
        .enumerate()
        .filter(|(_, n)| n.name == element)
        .nth(occurrence)
        .map(|(i, _)| i)
    else {
        return (
            format!("{element} element number {}", occurrence + 1),
            Some(label),
        );
    };
    let n = &ns[idx];
    let Some(parent) = n.parent else {
        return (label, None);
    };
    let file_of = |a: &Node| {
        text_after(
            xml,
            a.start,
            if d == Doc::Pkl {
                "OriginalFileName"
            } else {
                "Path"
            },
        )
        .map(|f| base.file_label(&f))
    };
    let asset = |a: &Node| a.name == "Asset" && matches!(d, Doc::Pkl | Doc::AssetMap);
    let what = match file_of(n).filter(|_| asset(n)) {
        Some(f) => format!("the entry of {f}"),
        None => named(n, &counts),
    };
    let mut chain: Vec<String> = Vec::new();
    let mut p = Some(parent);
    while let Some(pi) = p {
        let a = &ns[pi];
        if a.parent.is_none() || chain.len() == 3 {
            break;
        }
        let single = counts
            .get(&(a.parent, a.name.clone()))
            .is_none_or(|c| *c == 1);
        if asset(a) {
            chain.push(file_of(a).unwrap_or_else(|| named(a, &counts)));
        } else if !(a.name.ends_with("List") || single && TRANSPARENT.contains(&a.name.as_str())) {
            chain.push(named(a, &counts));
        }
        p = a.parent;
    }
    if chain.is_empty() && ns[parent].parent.is_none() {
        return (format!("{what} of {label}"), None);
    }
    let mut what = what;
    for c in chain {
        what.push_str(" of ");
        what.push_str(&c);
    }
    (what, Some(label))
}

/// `value` in quotes.
fn q(value: &str) -> String {
    format!("\"{value}\"")
}

/// The top-level elements of an XML fragment in words: `a MaxCLL element`,
/// `a Hash element with the text "AAAA"`.
fn fragment(frag: &str) -> String {
    let t = frag.trim();
    if !t.starts_with('<') {
        return q(t);
    }
    let (ns, _) = nodes(t);
    let top: Vec<&Node> = ns.iter().filter(|n| n.parent.is_none()).collect();
    match top.as_slice() {
        [] => q(t),
        [one] => {
            let children = ns.iter().any(|n| n.parent == Some(0));
            let text = text_after(t, one.start, &one.name).filter(|s| !s.is_empty());
            match text {
                Some(s) if !children && s.len() <= 40 => {
                    format!("{} element with the text {}", a_an(&one.name), q(&s))
                }
                _ if children => {
                    // The values it carries, without the Ids it is given.
                    let leaves: Vec<String> = ns
                        .iter()
                        .enumerate()
                        .filter(|(i, n)| {
                            !ns.iter().any(|c| c.parent == Some(*i))
                                && !["Id", "TrackId"].contains(&n.name.as_str())
                        })
                        .filter_map(|(_, n)| {
                            text_after(t, n.start, &n.name)
                                .filter(|s| !s.is_empty())
                                .map(|s| format!("{} {}", n.name, q(&s)))
                        })
                        .collect();
                    if leaves.is_empty() {
                        format!("{} element", a_an(&one.name))
                    } else {
                        format!("{} element with {}", a_an(&one.name), and_list(&leaves))
                    }
                }
                _ => format!("{} element", a_an(&one.name)),
            }
        }
        many => {
            let names: Vec<&str> = many.iter().map(|n| n.name.as_str()).collect();
            format!("{} elements", and_list(&names))
        }
    }
}

/// `a Hash`, `an Object`.
fn a_an(word: &str) -> String {
    if word.starts_with(['A', 'E', 'I', 'O', 'U', 'a', 'e', 'i', 'o', 'u']) {
        format!("an {word}")
    } else {
        format!("a {word}")
    }
}

/// `a`, `a and b`, `a, b and c`.
fn and_list<S: AsRef<str>>(items: &[S]) -> String {
    match items {
        [] => String::new(),
        [one] => one.as_ref().to_string(),
        [rest @ .., last] => format!(
            "{} and {}",
            rest.iter()
                .map(|s| s.as_ref())
                .collect::<Vec<_>>()
                .join(", "),
            last.as_ref()
        ),
    }
}

/// `060e2b34.0401010d.0d010301.02250200` for 16 bytes.
fn ul(b: &[u8]) -> String {
    let h = hex_of(b);
    format!("{}.{}.{}.{}", &h[..8], &h[8..16], &h[16..24], &h[24..32])
}

fn hex_of(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(h: &str) -> Option<Vec<u8>> {
    if !h.len().is_multiple_of(2) {
        return None;
    }
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).ok())
        .collect()
}

/// A byte value in words: a UL, a batch of ULs, a UTF-16 or ASCII string,
/// or the bytes in hex.
fn bytes_words(b: &[u8]) -> String {
    let printable = |c: u8| (0x20..0x7f).contains(&c);
    if b.is_empty() {
        return "no bytes".into();
    }
    if b.len() >= 8 {
        let count = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
        let size = u32::from_be_bytes([b[4], b[5], b[6], b[7]]) as usize;
        if size > 0 && b.len() == 8 + count * size {
            if count == 0 {
                return "an empty batch".into();
            }
            // A 16-byte value of an SMPTE UL starts 060e2b34; any other is
            // a UUID (an InstanceUID a strong reference names).
            let uls = size == 16
                && b[8..]
                    .chunks(16)
                    .all(|c| c.starts_with(&[6, 0x0e, 0x2b, 0x34]));
            let items: Vec<String> = b[8..]
                .chunks(size)
                .map(|c| {
                    if uls {
                        ul(c)
                    } else if size == 16 {
                        uuid::Uuid::from_slice(c).map_or_else(|_| hex_of(c), |u| u.to_string())
                    } else {
                        hex_of(c)
                    }
                })
                .collect();
            let what = match (size, uls) {
                (16, true) => "UL",
                (16, false) => "UUID",
                _ => "item",
            };
            if count == 1 {
                return format!("a batch of one {what}, {}", items[0]);
            }
            return format!("a batch of {count} {what}s: {}", and_list(&items));
        }
    }
    if b.len() == 16 && b.starts_with(&[0x06, 0x0e, 0x2b, 0x34]) {
        return format!("the UL {}", ul(b));
    }
    if b.len().is_multiple_of(2)
        && b.chunks(2).all(|c| c[0] == 0 && printable(c[1]))
        && b.len() >= 4
    {
        let s: String = b.chunks(2).map(|c| c[1] as char).collect();
        return q(&s);
    }
    if b.len() >= 4 && b.iter().all(|c| printable(*c)) {
        return q(&String::from_utf8_lossy(b));
    }
    format!("the bytes {}", hex_of(b))
}

/// A value of a Track File item in words.
fn item_value(v: &str) -> String {
    for p in ["u8:", "u16:", "u32:", "u64:", "i64:", "rational:"] {
        if let Some(n) = v.strip_prefix(p) {
            return n.to_string();
        }
    }
    if let Some(h) = v.strip_prefix("hex:") {
        return unhex(h).map_or_else(|| q(h), |b| bytes_words(&b));
    }
    if let Some(s) = v.strip_prefix("urn:smpte:ul:") {
        return format!("the UL {s}");
    }
    if let Some(u) = v.strip_prefix("uuid:") {
        return u.to_string();
    }
    if let Some(d) = v.strip_prefix("date:") {
        return d.to_string();
    }
    if let Some(t) = v.strip_prefix("text:") {
        return q(t);
    }
    q(v)
}

/// A set of a Track File: `the File Descriptor`, `AudioChannelLabelSubDescriptor 2`.
fn set_words(set: &str) -> String {
    if set == "descriptor" {
        return "the File Descriptor".into();
    }
    match set.split_once('#') {
        Some((s, k)) => match k.parse::<usize>() {
            Ok(k) => format!("{s} {}", k + 1),
            Err(_) => format!("the {set}"),
        },
        None => format!("the {set}"),
    }
}

/// `the header partition`, `partition 2`, `the last partition`.
fn partition(n: &str) -> String {
    match n {
        "0" => "the header partition".into(),
        "last" => "the last partition".into(),
        k => match k.parse::<usize>() {
            Ok(k) => format!("partition {}", k + 1),
            Err(_) => format!("partition {k}"),
        },
    }
}

/// A partition pack field by its ST 377-1 name.
fn partition_field(f: &str) -> &str {
    match f {
        "major_version" => "Major Version",
        "minor_version" => "Minor Version",
        "op_qualifier" => "Operational Pattern qualifier (byte 15)",
        "kag_size" => "KAGSize",
        "this" => "ThisPartition",
        "previous" => "PreviousPartition",
        "footer" => "FooterPartition",
        "header_byte_count" => "HeaderByteCount",
        "index_byte_count" => "IndexByteCount",
        "index_sid" => "IndexSID",
        "body_offset" => "BodyOffset",
        "body_sid" => "BodySID",
        other => other,
    }
}

/// `open-complete` → `open and complete`.
fn status(v: &str) -> String {
    v.replace('-', " and ")
}

/// One change in words.
#[derive(Debug, Clone, PartialEq)]
enum Said {
    /// An XML change: where, and what happens (`is removed`).
    Xml { at: Place, what: String },
    /// A change of an item of a set of a Track File.
    Item {
        tf: String,
        set: String,
        item: String,
        /// `None`: removed.
        value: Option<String>,
    },
    /// A change of a Track File.
    Track { tf: String, what: String },
    /// Anything else.
    Plain(String),
}

/// A Track File change in words, for `the <role> Track File`.
/// A partition pack key in words (ST 377-1 Table 13: byte 14 the kind of
/// partition, byte 15 its status), with the UL.
fn partition_key(v: &str) -> String {
    let ul = v.trim_start_matches("urn:smpte:ul:");
    let hex: String = ul.chars().filter(char::is_ascii_hexdigit).collect();
    let byte = |i: usize| {
        hex.get(2 * i..2 * i + 2)
            .and_then(|b| u8::from_str_radix(b, 16).ok())
    };
    let kind = match byte(13) {
        Some(0x02) => Some("header"),
        Some(0x03) if byte(14) == Some(0x11) => Some("Generic Stream"),
        Some(0x03) => Some("body"),
        Some(0x04) => Some("footer"),
        _ => None,
    };
    let status = match byte(14) {
        Some(0x01) => Some("an Open Incomplete "),
        Some(0x02) => Some("a Closed Incomplete "),
        Some(0x03) => Some("an Open Complete "),
        Some(0x04) => Some("a Closed Complete "),
        Some(0x11) => Some("a "),
        _ => None,
    };
    match (
        kind,
        status,
        hex.len() == 32 && hex.starts_with("060e2b340205"),
    ) {
        (Some(kind), Some(status), true) => format!("{status}{kind} partition pack ({ul})"),
        _ => format!("the UL {ul}"),
    }
}

fn track_change(role: &str, field: &str, value: &str) -> Said {
    let tf = format!("the {}", track_file(role));
    let v = value;
    let track = |what: String| Said::Track {
        tf: tf.clone(),
        what,
    };
    let yes = v == "true";
    if let Some(rest) = field.strip_prefix("item/") {
        let (set, item) = rest.split_once('/').unwrap_or((rest, ""));
        let item = item.to_string();
        let set = set_words(set);
        if v == "repeat" {
            return track(format!("{set} carries its {item} item twice"));
        }
        let mut item = item;
        let value = if v == "remove" {
            None
        } else if let Some(p) = v.strip_prefix("patch:") {
            let (at, h) = p.split_once(':').unwrap_or((p, ""));
            let at: usize = at.parse().unwrap_or(0);
            let n = h.len() / 2;
            item = if n == 1 {
                format!("byte {} of the {item}", at + 1)
            } else {
                format!("bytes {} to {} of the {item}", at + 1, at + n)
            };
            Some(h.to_string())
        } else if let Some(from) = v.strip_prefix("item-of:") {
            let (s, e) = from.split_once('/').unwrap_or((from, ""));
            Some(format!("the value of the {e} of {}", set_words(s)))
        } else if let Some(list) = v.strip_prefix("refs:") {
            let refs: Vec<String> = list
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .map(set_words)
                .collect();
            Some(if refs.is_empty() {
                "an empty list".to_string()
            } else {
                format!("a list of {}", and_list(&refs))
            })
        } else {
            Some(item_value(v))
        };
        return Said::Item {
            tf,
            set,
            item,
            value,
        };
    }
    if let Some(enc) = field.strip_prefix("encryption/") {
        let (f, k) = match enc.split_once('#') {
            Some((f, k)) => (f, k.parse::<usize>().ok()),
            None => (enc, None),
        };
        let triplet = |k: Option<usize>| match k {
            Some(k) => format!("encrypted triplet {}", k + 1),
            None => "the encrypted triplets".into(),
        };
        return track(match (f, v) {
            ("plaintext_offset", _) => format!(
                "the PlaintextOffset of the encrypted triplets is set to {}",
                item_value(v)
            ),
            ("source_key", _) => format!(
                "the SourceKey of the encrypted triplets is set to the UL {}",
                v.trim_start_matches("urn:smpte:ul:")
            ),
            ("context_link", "unknown") => format!(
                "{} refers to a cryptographic context that is not in the file",
                triplet(k)
            ),
            ("context_link", _) => format!(
                "{} refers to its cryptographic context by the context's InstanceID",
                triplet(k)
            ),
            ("track_file_id", _) => format!(
                "the TrackFileID of {} is set to {}",
                triplet(k),
                item_value(v)
            ),
            ("sequence_number", _) => format!(
                "the SequenceNumber of {} is set to {}",
                triplet(k),
                item_value(v)
            ),
            ("integrity_items", _) => {
                "the encrypted triplets carry no integrity items (no MIC)".into()
            }
            ("mic_len", _) => format!("the MIC of each triplet is {} bytes long", item_value(v)),
            ("mic_key", "b128") => "the MIC is computed with a 128-bit key".into(),
            ("mic_key", _) => "the MIC is computed with another key".into(),
            ("padding", _) => "the encrypted data is not padded".into(),
            _ => format!("the {f} of the encryption is set to {}", item_value(v)),
        });
    }
    if let Some(klv) = field.strip_prefix("klv/") {
        return track(match klv {
            "remove" => format!("the {v} set is removed"),
            "duplicate" => format!("the {v} set is written twice"),
            "move-after" => {
                let (a, b) = v.split_once(" after ").unwrap_or((v, "?"));
                format!("the {a} set is moved after the {b} set")
            }
            p if p.starts_with("partition/") => {
                let mut it = p["partition/".len()..].splitn(2, '/');
                let n = it.next().unwrap_or("?");
                let f = it.next().unwrap_or("?");
                let p = partition(n);
                if f == "key" {
                    format!("{p}'s partition pack gets the key of {}", partition_key(v))
                } else {
                    format!(
                        "the {} of {p}'s partition pack is set to {}",
                        partition_field(f),
                        item_value(v)
                    )
                }
            }
            p if p.starts_with("rip/") && p.ends_with("/body_sid") => {
                let k: usize = p["rip/".len()..p.len() - "/body_sid".len()]
                    .parse()
                    .unwrap_or(0);
                format!(
                    "the BodySID of entry {} of the Random Index Pack is set to {}",
                    k + 1,
                    item_value(v)
                )
            }
            p if p.starts_with("rip/") && v == "remove" => {
                let k: usize = p["rip/".len()..].parse().unwrap_or(0);
                format!("entry {} of the Random Index Pack is left out", k + 1)
            }
            p if p.starts_with("rip/") && p.ends_with("/swap") => {
                let a: usize = p["rip/".len()..p.len() - "/swap".len()]
                    .parse()
                    .unwrap_or(0);
                let b: usize = v
                    .strip_prefix("entry:")
                    .and_then(|x| x.parse().ok())
                    .unwrap_or(0);
                format!(
                    "entries {} and {} of the Random Index Pack change places",
                    a + 1,
                    b + 1
                )
            }
            p if p.starts_with("index/") => {
                let (n, tag) = p["index/".len()..].split_once('/').unwrap_or(("0", "?"));
                let n: usize = n.parse().unwrap_or(0);
                let item = match tag {
                    "3c0a" => "Instance UID".to_string(),
                    "3f06" => "IndexSID".to_string(),
                    "3f07" => "BodySID".to_string(),
                    "3f0a" => "Index Entry Array".to_string(),
                    "3f0b" => "Index Edit Rate".to_string(),
                    "3f0c" => "Index Start Position".to_string(),
                    "3f0d" => "Index Duration".to_string(),
                    t => format!("local tag {t}"),
                };
                let n = n + 1;
                if v == "remove" {
                    format!("the {item} item is left out of index table segment {n}")
                } else if let Some(h) = v.strip_prefix("hex:") {
                    format!("the {item} item of index table segment {n} is set to {h}h")
                } else {
                    let (at, h) = v
                        .strip_prefix("patch:")
                        .and_then(|x| x.split_once(':'))
                        .unwrap_or(("?", v));
                    format!(
                        "bytes {h}h are written over the {item} item of index table segment {n} from its byte {at}"
                    )
                }
            }
            p if p.starts_with("ber/") => {
                let item = match &p["ber/".len()..] {
                    "fill" => "the first KLV Fill item".to_string(),
                    "primer" => "the Primer Pack".to_string(),
                    "descriptor" => "the File Descriptor".to_string(),
                    s => format!("the {s} set"),
                };
                format!(
                    "the length field of {item} is written in {} bytes",
                    v.strip_prefix("bytes:").unwrap_or(v)
                )
            }
            p if p.starts_with("length/") => {
                let item = match &p["length/".len()..] {
                    "fill" => "the first KLV Fill item".to_string(),
                    "primer" => "the Primer Pack".to_string(),
                    "descriptor" => "the File Descriptor".to_string(),
                    s => format!("the {s} set"),
                };
                match v.strip_prefix("more:").and_then(|n| n.parse::<u64>().ok()) {
                    Some(1) => {
                        format!("the length field of {item} says one byte more than the item holds")
                    }
                    Some(n) => format!(
                        "the length field of {item} says {n} bytes more than the item holds"
                    ),
                    None => format!("the length field of {item} says {} bytes", item_value(v)),
                }
            }
            p if p.starts_with("rip/") => {
                let k: usize = p["rip/".len()..].parse().unwrap_or(0);
                format!(
                    "the byte offset of entry {} of the Random Index Pack is set to {}",
                    k + 1,
                    item_value(v)
                )
            }
            other => format!("the {other} is set to {}", item_value(v)),
        });
    }
    if let Some(k) = field.strip_prefix("index_offsets#") {
        let k: usize = k.parse().unwrap_or(0);
        return track(format!(
            "the StreamOffset of edit unit {} and later of the index table is shifted by {} bytes",
            k + 1,
            v.trim_start_matches("shift:")
        ));
    }
    if let Some(k) = field.strip_prefix("essence_element/") {
        let k: usize = k.parse().unwrap_or(0);
        return track(match v.strip_prefix("append:") {
            Some(rest) => format!(
                "{} is appended to essence element {}",
                item_value(rest),
                k + 1
            ),
            None => format!("essence element {} is set to {}", k + 1, item_value(v)),
        });
    }
    let one = field
        .strip_prefix("iab_frame#")
        .and_then(|r| r.split_once('/'))
        .and_then(|(n, f)| Some((n.parse::<usize>().ok()?, f)));
    if let Some((only, f)) = one
        .map(|(n, f)| (Some(n), f))
        .or_else(|| field.strip_prefix("iab_frame/").map(|f| (None, f)))
    {
        let each = only.map_or_else(
            || "every IA frame".to_string(),
            |n| format!("IA frame {}", n + 1),
        );
        if f == "insert" || f == "remove" {
            let what = crate::track_file::IabElement::parse(v)
                .map_or_else(|| v.to_string(), |e| e.describe());
            return track(if f == "insert" {
                format!("{what} is added to {each} of the bitstream")
            } else {
                format!("{what} is removed from {each} of the bitstream")
            });
        }
        let code: u8 = v.trim_start_matches("u8:").parse().unwrap_or(u8::MAX);
        let (name, meaning) = match f {
            "sample_rate" => (
                "SampleRate",
                match code {
                    0 => "48 kHz".to_string(),
                    1 => "96 kHz".to_string(),
                    _ => "reserved".to_string(),
                },
            ),
            "bit_depth" => (
                "BitDepth",
                match code {
                    0 => "16 bits".to_string(),
                    1 => "24 bits".to_string(),
                    _ => "reserved".to_string(),
                },
            ),
            _ => (
                "FrameRate",
                match code {
                    0 => "24 fps",
                    1 => "25 fps",
                    2 => "30 fps",
                    3 => "48 fps",
                    4 => "50 fps",
                    5 => "60 fps",
                    6 => "96 fps",
                    7 => "100 fps",
                    8 => "120 fps",
                    9 => "24000/1001 fps",
                    _ => "reserved",
                }
                .to_string(),
            ),
        };
        return track(format!(
            "the {name} code of {each} of the bitstream is set to {code} ({meaning})"
        ));
    }
    let one = field
        .strip_prefix("codestream#")
        .and_then(|r| r.split_once('/'))
        .and_then(|(n, op)| Some((n.parse::<usize>().ok()?, op)));
    if let Some((only, op)) = one
        .map(|(n, op)| (Some(n), op))
        .or_else(|| field.strip_prefix("codestream/").map(|op| (None, op)))
    {
        let each = only.map_or_else(
            || "each JPEG 2000 codestream".to_string(),
            |n| format!("the JPEG 2000 codestream of essence element {}", n + 1),
        );
        let bytes = |h: &str| {
            h.as_bytes()
                .chunks(2)
                .map(|c| std::str::from_utf8(c).unwrap_or("??").to_ascii_uppercase())
                .collect::<Vec<_>>()
                .join(" ")
        };
        return track(match (op, v) {
            ("tile_parts", "one") => {
                format!("{each} holds all its tile data in one tile-part")
            }
            ("tile_parts", n) => {
                format!("{each} holds its tile data in {n} tile-parts")
            }
            ("tile_data", n) => format!("{each} holds {n} bytes of tile data"),
            ("trailing", _) => format!(
                "{each} is followed by the bytes {} in its picture element",
                bytes(v.trim_start_matches("hex:"))
            ),
            (m, _) if m.starts_with("patch/") => {
                let p = v.trim_start_matches("patch:");
                let (at, h) = p.split_once(':').unwrap_or((p, ""));
                let at: usize = at.parse().unwrap_or(0);
                let n = h.len() / 2;
                format!(
                    "{} of the {} marker segment of {each} {} set to {}",
                    if n == 1 {
                        format!("byte {} of the body", at + 1)
                    } else {
                        format!("bytes {} to {} of the body", at + 1, at + n)
                    },
                    &m["patch/".len()..],
                    if n == 1 { "is" } else { "are" },
                    bytes(h)
                )
            }
            (m, "remove") => {
                format!("the {m} marker segment is left out of {each}")
            }
            (m, _) => format!(
                "{each} has a {m} marker segment in its main header, of the body {}",
                bytes(v.trim_start_matches("add:hex:"))
            ),
        });
    }
    if let Some(k) = field.strip_prefix("essence_key#") {
        let k: usize = k.parse().unwrap_or(0);
        return track(format!(
            "essence element {} is written with the key {}",
            k + 1,
            v.trim_start_matches("urn:smpte:ul:")
        ));
    }
    if let Some(k) = field.strip_prefix("generic_stream/") {
        let k: usize = k.parse().unwrap_or(0);
        return track(format!(
            "the resource of Generic Stream partition {} is set to {}",
            k + 1,
            item_value(v)
        ));
    }
    match field {
        "omit" if v == "file" => Said::Plain(format!("the file of {tf} is not written")),
        "omit" => Said::Plain(format!("{tf} is left out")),
        _ => track(match field {
            "kag_size" => format!("the KAG size is set to {v}"),
            "index" => match v {
                "missing" => "the index table is left out".into(),
                "lead" => "the index table is placed before the essence".into(),
                "follow" => "the index table is placed after the essence".into(),
                "footer" => "the index table is placed in the footer partition".into(),
                "after-first" => {
                    "all index table segments are placed in one partition, after the first essence partition".into()
                }
                _ => format!("the index table is placed {v}"),
            },
            "index_edit_rate" => format!("the index table's IndexEditRate is set to {v}"),
            "random_index_pack" if yes => "a Random Index Pack is written".into(),
            "random_index_pack" => "the Random Index Pack is left out".into(),
            "footer" if yes => "a footer partition is written".into(),
            "footer" => "the footer partition is left out".into(),
            "footer_header_metadata" if yes => {
                "the footer partition repeats the header metadata".into()
            }
            "footer_header_metadata" => "the footer partition carries no header metadata".into(),
            "header_status" => format!("the header partition is marked {}", status(v)),
            "body_status" => format!("the body partitions are marked {}", status(v)),
            "footer_status" => format!("the footer partition is marked {}", status(v)),
            "operational_pattern" => format!(
                "the operational pattern is set to the UL {}",
                v.trim_start_matches("urn:smpte:ul:")
            ),
            "essence_containers" | "header_essence_containers" => {
                let uls: Vec<&str> = v
                    .split(',')
                    .map(|s| s.trim().trim_start_matches("urn:smpte:ul:"))
                    .filter(|s| !s.is_empty())
                    .collect();
                let (list, which) = if field == "essence_containers" {
                    ("the list of essence containers", "the essence containers")
                } else {
                    (
                        "the header partition's list of essence containers",
                        "the essence containers of the header partition",
                    )
                };
                match uls.as_slice() {
                    [] => format!("{list} is emptied"),
                    [one] => format!("{which} are set to the UL {one}"),
                    many => format!("{which} are set to the ULs {}", and_list(many)),
                }
            }
            "file_name" => format!("the file is named {}", q(v)),
            "content" => format!(
                "the file holds the text {} in place of the MXF bytes",
                q(v.strip_prefix("text:").unwrap_or(v))
            ),
            "run_in" => {
                let n = v.strip_prefix("hex:").map_or(0, |h| h.len() / 2);
                format!("a run-in of {n} bytes is written before the header partition")
            }
            "element_length" if v == "shortest" => {
                "the essence element lengths are written in the shortest BER form".into()
            }
            "element_length" => format!("the essence element lengths are written in {v} bytes"),
            "essence" => {
                let r = v.strip_prefix("replace:").unwrap_or(v);
                let (a, b) = r.split_once("=>").unwrap_or((r, ""));
                format!("in the essence, {} is replaced with {}", q(a), q(b))
            }
            "essence_key" => format!(
                "the essence element key is set to the UL {}",
                v.trim_start_matches("urn:smpte:ul:")
            ),
            "remove_set" => format!("the {v} set is removed"),
            "copy_set" => format!("a copy of {} is added, with its own InstanceID", set_words(v)),
            "timed_text_resource" => {
                let (what, rest) = v.split_once(' ').unwrap_or((v, ""));
                let (name, ty) = match rest.split_once(" as ") {
                    Some((n, t)) => (n, format!(" (as {t})")),
                    None => (rest, String::new()),
                };
                match what {
                    "font" => format!("a font resource for the family {}{ty} is added", q(name)),
                    _ => format!("an {what} resource {}{ty} is added", q(name)),
                }
            }
            "add_sub_descriptor" => match v.split_once(" from ") {
                Some((a, b)) if a.trim() == b.trim() => {
                    format!("a second {} is added, a copy of the first", a.trim())
                }
                Some((a, b)) => format!(
                    "a new {} with the items of the {} is added to the File Descriptor",
                    a.trim(),
                    b.trim()
                ),
                None => format!("a new, empty {} is added to the File Descriptor", v.trim()),
            },
            "descriptor_class" => format!("the File Descriptor is written as a {v}"),
            "width" => format!("the frame width is set to {v} pixels"),
            "height" => format!("the frame height is set to {v} pixels"),
            "rate" => format!("the edit rate is set to {v}"),
            "layout" if v == "interlaced" => "the picture is built interlaced: each frame two \
                fields of half its height, each field a JPEG 2000 codestream in an essence \
                element of its own (ST 422 I1 wrapping)"
                .into(),
            "layout" => format!("the picture is built {v}"),
            "sample_rate" => format!("the audio is sampled at {v} Hz"),
            "group_of_soundfield_groups" => {
                "the soundfield group is put in a Main Program group of soundfield groups".into()
            }
            "filler" => "a Filler is added to the Sequence of the Top-Level File Package".into(),
            "essence_partitions" if v.contains(',') => {
                let units: Vec<&str> = v.split(',').map(str::trim).collect();
                format!(
                    "the essence is written in {} body partitions of {} edit units",
                    units.len(),
                    and_list(&units)
                )
            }
            "essence_partitions" => format!("the essence is written in {v} body partitions"),
            "system_item" if v == "timecode" => "each essence element is preceded by a Generic Container system item whose System Metadata Pack carries a timecode".into(),
            "system_item" => "each essence element is preceded by a Generic Container system item".into(),
            "second_container" => format!(
                "a second essence container, of a BodySID of its own, holds a copy of the first {v} edit units and is indexed in the partition after it"
            ),
            "index_units" if v == "1" => "the index table indexes only the first essence element".into(),
            "index_units" => format!("the index table indexes only the first {v} essence elements"),
            "index_table" if v == "entries" => {
                "the index table lists an index entry per edit unit instead of an EditUnitByteCount".into()
            }
            "index_table" => format!(
                "the index table gives an EditUnitByteCount of {} and no index entries",
                v.trim_start_matches("cbr:")
            ),
            "locator" => match v.split_once(' ') {
                Some(("network", url)) => format!(
                    "the File Descriptor references a Network Locator with the URL {}",
                    q(url)
                ),
                Some((_, name)) => format!(
                    "the File Descriptor references a Text Locator named {}",
                    q(name)
                ),
                None => format!("the File Descriptor references a locator {}", q(v)),
            },
            "multiple_descriptor" => {
                "the File Descriptor is put in a Multiple Descriptor, which the file package references".into()
            }
            "dm_track" => {
                let (kind, framework) = v.split_once(' ').unwrap_or(("event", v));
                let track = if kind == "static" {
                    "a Static Track"
                } else {
                    "an Event Track over the whole file"
                };
                if framework == "none" {
                    format!("{track} without a Sequence is added to the file package")
                } else {
                    let framework = if framework.starts_with("urn:") {
                        format!(
                            "a set of a private scheme (key {})",
                            framework.trim_start_matches("urn:smpte:ul:")
                        )
                    } else {
                        format!("a {framework}")
                    };
                    format!("{track} whose DM Segment holds {framework} is added to the file package")
                }
            }
            "material_packages" => {
                "a second Material Package, a copy of the first, is added to the Content Storage".into()
            }
            "source_packages" => {
                "a second Source Package, a copy of the top-level file package that no Material Package references and that has no Descriptor item, is added to the Content Storage".into()
            }
            "frames" => format!("the Track File holds {v} frames"),
            "index_flags" => format!(
                "the flags of the index table entries are set to {}",
                item_value(v)
            ),
            "target_frames" => format!("the Target Frame is written {v} times"),
            "index_offsets" => format!(
                "every StreamOffset of the index table is shifted by {} bytes",
                v.trim_start_matches("shift:")
            ),
            "elements" => format!("the essence is cut into {v} elements"),
            other => format!(
                "the {} is set to {}",
                other.replace('_', " "),
                item_value(v)
            ),
        }),
    }
}

/// A certificate change in words, for `doc` (`the CPL`).
fn cert_change(doc: &str, path: &str, value: &str) -> Said {
    let (which, field) = path.split_once('/').unwrap_or((path, ""));
    let cert = format!("the {which} certificate of the chain that signs {doc}");
    let v = value;
    Said::Plain(match field {
        "key_usage" => format!("{cert} has the key usage {v}"),
        "authority_key_id" => format!("{cert} names another key as its authority key"),
        "basic_constraints" if v == "remove" => {
            format!("{cert} has no basic constraints extension")
        }
        "basic_constraints" => match v.split_once(':') {
            Some(("leaf-pathlen", n)) => {
                format!("{cert} is not a CA but has a path length constraint of {n}")
            }
            Some(("ca-pathlen", n)) => format!("{cert} is a CA with a path length of {n}"),
            _ => format!("{cert} has the basic constraints {v}"),
        },
        "key" => match v.strip_prefix("bits:") {
            Some(n) => format!("{cert} has a {n}-bit RSA key"),
            None => format!("{cert} carries another public key"),
        },
        "version" => format!("{cert} has the version number {}", item_value(v)),
        "serial" => format!(
            "{cert} has the serial number {}",
            v.trim_start_matches("hex:")
        ),
        "signature_algorithm" => format!("{cert} is signed with {v}"),
        "extension" if v == "unknown-critical" => {
            format!("{cert} has an unknown critical extension")
        }
        "extension" => format!("{cert} has the extension {v}"),
        "not_after_encoding" if v == "generalized" => {
            format!("{cert} writes its notAfter date as GeneralizedTime")
        }
        "not_after_encoding" => format!("{cert} writes its notAfter date as {v}"),
        "not_after" => format!("{cert} expires on {}", item_value(v)),
        f if f.starts_with("subject/") => format!(
            "the {} of the subject of {cert} is set to {}",
            &f["subject/".len()..],
            item_value(v)
        ),
        _ => format!("{cert} has its {field} set to {}", item_value(v)),
    })
}

/// What an XML edit does, after `at`.
fn xml_what(base: &BaseDocs, d: Doc, op: &XmlOp) -> String {
    match op {
        XmlOp::Remove => "is removed".into(),
        XmlOp::Duplicate => "is duplicated".into(),
        XmlOp::Text(t) if t.is_empty() => "is emptied".into(),
        XmlOp::Text(t) => format!("is set to {}", q(t)),
        XmlOp::InsertAfter(f) => format!("gets {} after it", fragment(f)),
        XmlOp::InsertBefore(f) => format!("gets {} before it", fragment(f)),
        XmlOp::Attr(n, v) => format!("gets the attribute {n}={}", q(v)),
        XmlOp::Rename(n) => format!("is renamed to {n}"),
        XmlOp::TextOf(e, k) => {
            let (what, doc) = place(base, d, e, *k);
            match doc {
                Some(doc) => format!("is given the text of {what} in {doc}"),
                None => format!("is given the text of {what}"),
            }
        }
    }
}

/// The changes `mutations` of preset `base` in words, one per change or
/// group of changes.
pub fn changes(base: (&str, u64), mutations: &[(&str, &str)]) -> Vec<String> {
    let docs = BaseDocs::of(base.0, base.1);
    let mut work = docs.as_deref().map(|d| BaseDocs {
        cpls: d.cpls.clone(),
        pkl: d.pkl.clone(),
        assetmap: d.assetmap.clone(),
        opls: d.opls.clone(),
        scms: d.scms.clone(),
        files: d.files.clone(),
        recipe: d.recipe.clone(),
    });
    let mut said: Vec<Said> = Vec::new();
    // The copy an earlier `duplicate` made: (document, element, number);
    // new Ids given inside it are said once.
    let mut copy: Option<(Doc, String, usize)> = None;
    let mut copy_ids = 0;
    for (target, value) in mutations {
        let spec = MutationSpec {
            target: target.to_string(),
            value: value.to_string(),
        };
        if let Some((doc, path)) = target.split_once("/cert/") {
            let label = match doc {
                "pkl" => "the Packing List".to_string(),
                d => match d.split_once('/') {
                    Some(("cpl", n)) => cpl_label(
                        n.parse().unwrap_or(0),
                        work.as_ref().map_or(1, |w| w.cpls.len()),
                    ),
                    Some(("scm", _)) => "the Sidecar Composition Map".into(),
                    _ => d.to_string(),
                },
            };
            said.push(cert_change(&label, path, value));
            copy = None;
            continue;
        }
        if let Some(rest) = target.strip_prefix("trackfile/") {
            let (role, field) = rest.split_once('/').unwrap_or((rest, ""));
            said.push(track_change(role, field, value));
            copy = None;
            continue;
        }
        if let Some(what) = target.strip_prefix("package/") {
            said.push(Said::Plain(package_change(what, value)));
            copy = None;
            continue;
        }
        let Some(w) = work.as_mut() else {
            said.push(Said::Plain(format!("{target} is changed")));
            continue;
        };
        let edit = match crate::recipe::parse_xml_mutation(&spec, &w.recipe) {
            Ok(Some(e)) => e,
            _ => {
                said.push(Said::Plain(format!("{target} is changed")));
                continue;
            }
        };
        // A new Id inside the copy just made.
        let in_copy = match (&copy, &edit.op) {
            (Some((cd, ce, ck)), XmlOp::Text(_))
                if *cd == edit.doc && ["Id", "TrackId"].contains(&edit.element.as_str()) =>
            {
                w.doc(edit.doc)
                    .is_some_and(|xml| inside(xml, ce, *ck, &edit.element, edit.occurrence))
            }
            _ => false,
        };
        if in_copy {
            copy_ids += 1;
        } else {
            if copy_ids > 0 {
                if let Some(Said::Xml { what, .. }) = said.last_mut() {
                    what.push_str(", and the copy gets new Ids");
                }
            }
            copy = None;
            copy_ids = 0;
            let at = place(w, edit.doc, &edit.element, edit.occurrence);
            let what = xml_what(w, edit.doc, &edit.op);
            said.push(Said::Xml { at, what });
            if edit.op == XmlOp::Duplicate {
                copy = Some((edit.doc, edit.element.clone(), edit.occurrence + 1));
            }
        }
        if let Some(xml) = w.doc_mut(edit.doc) {
            if let Some(next) =
                crate::xml_edit::apply(xml, &edit.element, edit.occurrence, &edit.op)
            {
                *xml = next;
            }
        }
    }
    if copy_ids > 0 {
        if let Some(Said::Xml { what, .. }) = said.last_mut() {
            what.push_str(", and the copy gets new Ids");
        }
    }
    render(said)
}

/// A change `package/<what>` to `value` in words.
fn package_change(what: &str, value: &str) -> String {
    let pair = || {
        value
            .split_once("->")
            .map_or((value, ""), |(f, t)| (f.trim(), t.trim()))
    };
    match what {
        "volindex" if value == "omit" => "no Volume Index (VOLINDEX.xml) is written".into(),
        "volindex" => format!(
            "the Volume Index (VOLINDEX.xml) ends after its first {} bytes",
            value.strip_prefix("truncate:").unwrap_or(value)
        ),
        "rename" => {
            let (from, to) = pair();
            format!("the file {} is named {}", q(from), q(to))
        }
        "copy" => {
            let (from, to) = pair();
            format!("a copy of the file {} is written as {}", q(from), q(to))
        }
        "folder_name" => format!("the package folder is named {}", q(value)),
        _ => format!("package/{what} is changed"),
    }
}

/// Whether `element#k` of `xml` lies inside `outer#ok`.
fn inside(xml: &str, outer: &str, ok: usize, element: &str, k: usize) -> bool {
    let (ns, _) = nodes(xml);
    let Some(o) = ns
        .iter()
        .enumerate()
        .filter(|(_, n)| n.name == outer)
        .nth(ok)
        .map(|(i, _)| i)
    else {
        return false;
    };
    let Some(e) = ns
        .iter()
        .enumerate()
        .filter(|(_, n)| n.name == element)
        .nth(k)
        .map(|(i, _)| i)
    else {
        return false;
    };
    let mut p = ns[e].parent;
    while let Some(pi) = p {
        if pi == o {
            return true;
        }
        p = ns[pi].parent;
    }
    false
}

/// The changes in sentences: one XML change done the same way in several
/// documents is said once (`the Id of the README in the Packing List and
/// the Asset Map is set to …`), and the items of one set of one Track File
/// changed one after the other are said together.
fn render(said: Vec<Said>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < said.len() {
        match &said[i] {
            Said::Xml { at, what } => {
                let mut docs: Vec<String> = at.1.iter().cloned().collect();
                let mut j = i + 1;
                while let Some(Said::Xml { at: a2, what: w2 }) = said.get(j) {
                    if a2.0 == at.0 && w2 == what && at.1.is_some() && a2.1.is_some() {
                        docs.extend(a2.1.iter().cloned());
                        j += 1;
                    } else {
                        break;
                    }
                }
                out.push(if docs.is_empty() {
                    format!("{} {what}", at.0)
                } else {
                    format!("{} in {} {what}", at.0, and_list(&docs))
                });
                i = j;
            }
            Said::Item { tf, .. } | Said::Track { tf, .. } => {
                // Every change of this Track File that follows, the items
                // of one set together.
                let mut parts: Vec<String> = Vec::new();
                let mut j = i;
                while j < said.len() {
                    match &said[j] {
                        Said::Item { tf: t2, set, .. } if t2 == tf => {
                            let mut group: Vec<(&String, &Option<String>)> = Vec::new();
                            while let Some(Said::Item {
                                tf: t3,
                                set: s3,
                                item,
                                value,
                            }) = said.get(j)
                            {
                                if t3 != tf || s3 != set {
                                    break;
                                }
                                group.push((item, value));
                                j += 1;
                            }
                            parts.push(items_words(set, &group));
                        }
                        Said::Track { tf: t2, what } if t2 == tf => {
                            parts.push(what.clone());
                            j += 1;
                        }
                        _ => break,
                    }
                }
                out.push(format!("in {tf}, {}", parts.join("; ")));
                i = j;
            }
            Said::Plain(s) => {
                out.push(s.clone());
                i += 1;
            }
        }
    }
    out
}

/// The items of `set` and their new values in words: `the A of the File
/// Descriptor is set to 1`, `the A and B of the File Descriptor are set to
/// 1 and 2`, `the C of the File Descriptor is removed`.
fn items_words(set: &str, group: &[(&String, &Option<String>)]) -> String {
    let removed: Vec<&str> = group
        .iter()
        .filter(|(_, v)| v.is_none())
        .map(|(i, _)| i.as_str())
        .collect();
    let (names, values): (Vec<&str>, Vec<&str>) = group
        .iter()
        .filter_map(|(i, v)| v.as_deref().map(|v| (i.as_str(), v)))
        .unzip();
    let verb = |n: usize| if n == 1 { "is" } else { "are" };
    let mut parts = Vec::new();
    if !names.is_empty() {
        let to = if values.len() > 1 && values.iter().all(|v| *v == values[0]) {
            let all = if values.len() == 2 { "both" } else { "all" };
            format!("{all} set to {}", values[0])
        } else {
            format!("set to {}", and_list(&values))
        };
        parts.push(format!(
            "the {} of {set} {} {to}",
            and_list(&names),
            verb(names.len())
        ));
    }
    if !removed.is_empty() {
        parts.push(format!(
            "the {} of {set} {} removed",
            and_list(&removed),
            verb(removed.len())
        ));
    }
    parts.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rule_cases::BASE;

    #[test]
    fn named_targets() {
        let c = changes(
            BASE,
            &[
                (
                    "pkl/Id#5",
                    "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
                ),
                (
                    "assetmap/Id#6",
                    "text:urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
                ),
            ],
        );
        assert_eq!(
            c,
            [
                "the Id of the README in the Packing List and the Asset Map is set to \
              \"urn:uuid:aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa\""
            ]
        );
        let c = changes(
            BASE,
            &[
                ("cpl/0/Id#0", "text:x"),
                ("cpl/0/SourceDuration#1", "text:3"),
            ],
        );
        assert_eq!(c[0], "the Id of the CPL is set to \"x\"");
        assert_eq!(
            c[1],
            "the SourceDuration of the Resource of the MainAudioSequence in the CPL is set to \"3\""
        );
    }

    #[test]
    fn values_without_recipe_syntax() {
        assert_eq!(bytes_words(&unhex("0073006700580058").unwrap()), "\"sgXX\"");
        assert_eq!(
            bytes_words(&unhex("0000000100000010060e2b340401010d0d01030102250200").unwrap()),
            "a batch of one UL, 060e2b34.0401010d.0d010301.02250200"
        );
        assert_eq!(
            bytes_words(&unhex("0000000000000010").unwrap()),
            "an empty batch"
        );
        let c = changes(BASE, &[("trackfile/picture/footer", "false")]);
        assert_eq!(
            c,
            ["in the picture Track File, the footer partition is left out"]
        );
        let c = changes(
            BASE,
            &[(
                "trackfile/audio/essence_containers",
                "060e2b34.04010109.0d010301.020e7f00",
            )],
        );
        assert_eq!(
            c,
            [
                "in the audio Track File, the essence containers are set to the UL \
              060e2b34.04010109.0d010301.020e7f00"
            ]
        );
        for c in changes(
            BASE,
            &[
                (
                    "cpl/0/ApplicationIdentification",
                    "insert-after:<MaxCLL xmlns=\"x\">1000</MaxCLL>",
                ),
                (
                    "trackfile/picture/item/descriptor/ColorPrimaries",
                    "hex:060e2b340401010d0401010103060000",
                ),
            ],
        ) {
            for bad in ["hex:", "replace:", "insert-after:", "text:", "<"] {
                assert!(!c.contains(bad), "{c}");
            }
        }
    }

    #[test]
    fn role_names() {
        assert_eq!(track_file("picture2"), "second picture Track File");
        assert_eq!(track_file("sadm"), "S-ADM Track File");
        assert_eq!(track_file("iab"), "IAB Track File");
        assert_eq!(track_file("isxd2"), "second ISXD Track File");
        assert_eq!(track_file("unplayed"), "audio Track File that no CPL plays");
    }
}
