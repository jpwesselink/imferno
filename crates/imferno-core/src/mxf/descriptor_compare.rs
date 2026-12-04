//! ST 2067-2 §6.8 (2013, 2016 and 2020 alike): "The entire File Descriptor
//! structure (including Sub Descriptors) referenced by the top-level File
//! Package of each Track File referenced by the Composition Playlist shall
//! be mapped to [...] a single EssenceDescriptor element [...] as a single
//! RegXML fragment".
//!
//! [`compare`] holds a CPL EssenceDescriptor against the RegXML of that File
//! Descriptor, item by item and set by set:
//!
//! - every item of the descriptor, in both directions (an item one side has
//!   and the other lacks is a difference), except those of [`MAY_DIFFER`];
//! - the sets of a strong reference collection (`SubDescriptors`, the
//!   `FileDescriptors` of a Multiple Descriptor, and any other collection of
//!   sets) as a multiset by class: their order is not significant, as §6.8
//!   asks for the structure, not for an order of it. Within a class, sets
//!   are paired first where they are equal, then by `MCALinkID`, then in
//!   order; each pair is compared recursively;
//! - an item that occurs more than once in a set as a multiset of values;
//! - values as [`canon_item`] gives them, so that encodings of one value
//!   compare equal (see [`MAY_DIFFER`] and [`canon`] for what is not a
//!   difference).
//!
//! RegXML carries names only. A name the SMPTE registers imferno embeds do
//! not define may be another register version's name for an item or set
//! the other side has, so a CPL element with such a name, and what the
//! Track File has that it might stand for, are not compared (they are
//! listed as not compared). So are the items of the Track File the
//! registers do not name (dark items among them): ST 2001-1 (2013 and
//! 2015 alike) would have them written with definitions in an extension
//! meta dictionary of the document (§7.4, §7.7), which a fragment in a CPL
//! has no place for. The RegXML of the Track File leaves them out.
//!
//! Notations ST 2001-1 §8.7 allows for one value compare equal: integers
//! in decimal or `0x` hexadecimal (rule 5.6), bytes with or without
//! whitespace or as one element per byte (rules 5.4.2, 5.7, 5.14.2), the
//! elements of a set in any order (rule 5.10). The ObjectClass of a set
//! may be omitted (rule 3); where the CPL gives it, it is held against the
//! class its element names. A weak reference the CPL gives as a name
//! rather than an identifier (rule 5.15 (1), or a URI and a name, (2)) is
//! looked up by symbol in the SMPTE registers imferno embeds (Labels, then
//! Groups, Elements and Types), and the UL found is compared. ST 2001-1
//! has a name target a `reg:uid` in its own document, which a CPL fragment
//! does not hold, so the lookup is imferno's reading: a name the registers
//! do not give is not compared. An empty value, or a value of neither
//! form, is a difference.

use std::collections::{HashMap, VecDeque};

use regxml_dict::{Definition, DefinitionResolver, TypeDefinition};
use smpte_types::Auid;

use crate::mxf::audio_mca::parse_ul_bytes;
use crate::mxf::sadm_track_file::{in_register, rational, Node};

/// Items that may differ between the CPL EssenceDescriptor and the File
/// Descriptor, or be absent from either, with why.
pub(crate) const MAY_DIFFER: &[(&str, &str)] = &[
    (
        "InstanceID",
        "ST 377-1:2011 §6.3.9 and §7.5.2: the Instance UID identifies a set within the \
         header metadata it is encoded in, for references to it; changing it does not \
         modify the set",
    ),
    (
        "LinkedGenerationID",
        "ST 377-1:2011 §7.5.2 (Generation UID): a reference to the Identification Set that \
         last modified the set; that set is not part of the File Descriptor structure",
    ),
    (
        "ObjectClass",
        "ST 2001-1:2013 and :2015 §8.5 rule 3: the InterchangeObject::ObjectClass property \
         is implied by the name of the element and may be omitted (the class is compared \
         by that name; an ObjectClass the CPL gives is held against it)",
    ),
];

/// Whether `item` is one of [`MAY_DIFFER`].
fn may_differ(item: &str) -> bool {
    MAY_DIFFER.iter().any(|(n, _)| *n == item)
}

/// Collections of sets of a File Descriptor.
const COLLECTIONS: &[&str] = &["SubDescriptors", "FileDescriptors"];

/// The most names a list in a text spells out ("and 12 more").
const LIST_NAMES: usize = 10;

/// One difference between the CPL EssenceDescriptor and the File
/// Descriptor.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Difference {
    /// The element of the CPL descriptor where it is, relative to the
    /// EssenceDescriptor (e.g. `WAVEPCMDescriptor/SubDescriptors/
    /// AudioChannelLabelSubDescriptor[3]/MCATagName`): the item, or the set
    /// that lacks it.
    pub path: String,
    /// What differs, in words (e.g. `MCATagName of
    /// AudioChannelLabelSubDescriptor 3 is "Left" in the CPL, "Links" in
    /// the Track File`).
    pub text: String,
    /// What differs, in a few words (e.g. `MCATagName of
    /// AudioChannelLabelSubDescriptor 3`), for the message.
    pub short: String,
}

/// What [`compare`] found.
#[derive(Debug, Default)]
pub(crate) struct Comparison {
    pub diffs: Vec<Difference>,
    /// What could not be compared, and why.
    pub not_compared: Vec<String>,
}

const NOT_IN_REGISTERS: &str = "which the SMPTE registers imferno embeds do not name";

/// Compare the CPL EssenceDescriptor `cpl` (the element inside
/// `EssenceDescriptor`) with the File Descriptor `file`. The time it takes
/// grows with the number of elements of both, not with its square.
pub(crate) fn compare(cpl: &Node, file: &Node) -> Comparison {
    let mut c = Comparison::default();
    let path = cpl.name.clone();
    compare_set(cpl, file, &path, &cpl.name, &mut c);
    check_object_classes(cpl, &path, &mut c);
    c
}

/// ST 2001-1 rule 3: the ObjectClass of a set is implied by the name of
/// its element. Every ObjectClass the CPL gives, in the set `n` at `path`
/// and the sets it holds, is held against the class that name stands for.
/// Each element is looked at once.
fn check_object_classes(n: &Node, path: &str, c: &mut Comparison) {
    if let Some(class) = class_ul(&n.name) {
        let what = set_name(path);
        for oc in n.children.iter().filter(|ch| ch.name == "ObjectClass") {
            let given = if oc.children.is_empty() {
                class_ref(&oc.text)
            } else {
                None
            };
            if given.is_some_and(|g| same_class(&g, &class)) {
                continue;
            }
            c.diffs.push(Difference {
                path: format!("{path}/ObjectClass"),
                short: format!("ObjectClass of {what}"),
                text: format!(
                    "ObjectClass of {what} is {} in the CPL, which is not the class {} its \
                     element names ({})",
                    quote(&display(oc)),
                    n.name,
                    ul_text(&class)
                ),
            });
        }
    }
    for item in &n.children {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for s in item.children.iter().filter(|s| class_ul(&s.name).is_some()) {
            let k = seen.entry(s.name.as_str()).or_insert(0);
            *k += 1;
            check_object_classes(s, &format!("{path}/{}/{}[{k}]", item.name, s.name), c);
        }
    }
}

/// The UL of the class the registers name `symbol`.
fn class_ul(symbol: &str) -> Option<[u8; 16]> {
    match dict()?.get_definition_by_symbol(symbol)? {
        Definition::Class(cd) => parse_ul_bytes(&cd.identification.to_string()),
        _ => None,
    }
}

/// Whether two class ULs name one class: bytes 6 (the coding of the set,
/// ST 336) and 8 (the registry version) aside.
fn same_class(a: &[u8; 16], b: &[u8; 16]) -> bool {
    let mask = |u: &[u8; 16]| {
        let mut u = *u;
        u[5] = 0;
        u[7] = 0;
        u
    };
    mask(a) == mask(b)
}

fn ul_text(u: &[u8; 16]) -> String {
    let h: Vec<String> = u
        .chunks(4)
        .map(|c| c.iter().map(|b| format!("{b:02x}")).collect())
        .collect();
    format!("urn:smpte:ul:{}", h.join("."))
}

/// The UL a class reference `v` gives: as a URN (rule 5.15 (3)), or as the
/// symbol of a class (1, 2).
fn class_ref(v: &str) -> Option<[u8; 16]> {
    let v = v.trim();
    parse_ul_bytes(&v.to_ascii_lowercase()).or_else(|| class_ul(weak_ref_name(v)?))
}

/// The first `max` of `items` joined with `sep`, and how many more there
/// are.
pub(crate) fn capped<S: AsRef<str>>(items: &[S], max: usize, sep: &str) -> String {
    let mut s = items
        .iter()
        .take(max)
        .map(|i| i.as_ref())
        .collect::<Vec<_>>()
        .join(sep);
    if items.len() > max {
        s.push_str(&format!("{sep}and {} more", items.len() - max));
    }
    s
}

/// `names` without repeats, in their order, at most [`LIST_NAMES`] of them.
fn name_list<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let mut seen = std::collections::HashSet::new();
    let unique: Vec<&str> = names.into_iter().filter(|n| seen.insert(*n)).collect();
    capped(&unique, LIST_NAMES, ", ")
}

/// A set as a reader names it: its class, and its number among the sets of
/// that class of its collection (`AudioChannelLabelSubDescriptor 3`).
fn set_name(path: &str) -> String {
    let last = path.rsplit('/').next().unwrap_or(path);
    match last.split_once('[') {
        Some((class, n)) => format!("{class} {}", n.trim_end_matches(']')),
        None => last.to_string(),
    }
}

fn quote(v: &str) -> String {
    if v.chars().count() > 120 {
        let cut: String = v.chars().take(117).collect();
        format!("\"{cut}...\"")
    } else {
        format!("\"{v}\"")
    }
}

/// The elements of `n` by name: the names in their first order, and the
/// elements of each.
fn by_name(n: &Node) -> (Vec<&str>, HashMap<&str, Vec<&Node>>) {
    let mut order = Vec::new();
    let mut map: HashMap<&str, Vec<&Node>> = HashMap::new();
    for ch in &n.children {
        map.entry(ch.name.as_str())
            .or_insert_with(|| {
                order.push(ch.name.as_str());
                Vec::new()
            })
            .push(ch);
    }
    (order, map)
}

fn times(n: usize) -> String {
    match n {
        1 => "once".to_string(),
        n => format!("{n} times"),
    }
}

/// Compare the sets `cpl` and `file`, at `path` in the CPL; `what` names
/// the set for a reader.
fn compare_set(cpl: &Node, file: &Node, path: &str, what: &str, c: &mut Comparison) {
    if cpl.name != file.name {
        if in_register(&cpl.name) {
            c.diffs.push(Difference {
                path: path.to_string(),
                short: format!("the class of {what}"),
                text: format!(
                    "{what} is a {} in the CPL, a {} in the Track File",
                    cpl.name, file.name
                ),
            });
        } else {
            c.not_compared.push(format!(
                "{what} (the CPL names it {}, {NOT_IN_REGISTERS})",
                cpl.name
            ));
        }
        return;
    }
    let (a_order, a_items) = by_name(cpl);
    let (b_order, b_items) = by_name(file);
    let unknown: Vec<&str> = a_order
        .iter()
        .copied()
        .filter(|n| !in_register(n))
        .collect();
    // Items only the file has.
    let file_only: Vec<&str> = b_order
        .iter()
        .copied()
        .filter(|n| !a_items.contains_key(n) && !may_differ(n))
        .collect();
    if !unknown.is_empty() {
        // A CPL item the registers do not name may stand for an item only
        // the file has: those are not compared.
        c.not_compared.push(if file_only.is_empty() {
            format!(
                "{} of {what} (in the CPL only, {NOT_IN_REGISTERS})",
                name_list(unknown.iter().copied())
            )
        } else {
            format!(
                "{} of {what} (in the Track File only; the CPL has {}, {NOT_IN_REGISTERS})",
                name_list(file_only.iter().copied()),
                name_list(unknown.iter().copied())
            )
        });
    } else {
        // Items of the file the registers do not name (dark items among
        // them) cannot be told apart from another register version's name
        // for a CPL item: not compared.
        let dark: Vec<&str> = file_only
            .iter()
            .copied()
            .filter(|n| !in_register(n))
            .collect();
        if !dark.is_empty() {
            c.not_compared.push(format!(
                "{} of {what} (in the Track File only, {NOT_IN_REGISTERS})",
                name_list(dark)
            ));
        }
    }
    let names = a_order
        .iter()
        .chain(file_only.iter())
        .copied()
        .filter(|n| !may_differ(n) && in_register(n));
    for name in names {
        let xs = a_items.get(name).map_or(&[][..], |v| v.as_slice());
        let ys = b_items.get(name).map_or(&[][..], |v| v.as_slice());
        if !unknown.is_empty() && xs.is_empty() {
            continue;
        }
        compare_items(name, xs, ys, path, what, c);
    }
}

/// The elements named `name` of a set: `xs` in the CPL, `ys` in the Track
/// File; one of them is not empty. An item that occurs more than once is
/// compared as a multiset of values.
fn compare_items(
    name: &str,
    xs: &[&Node],
    ys: &[&Node],
    path: &str,
    what: &str,
    c: &mut Comparison,
) {
    let item_path = format!("{path}/{name}");
    let collection = xs.iter().chain(ys).any(|n| is_collection(n));
    let short = format!("{name} of {what}");
    match (xs, ys) {
        ([a], [b]) if collection => compare_collection(a, b, &item_path, c),
        ([a], [b]) => {
            let (ca, cb) = (canon_node(a), canon_node(b));
            if ca == cb {
                return;
            }
            // ST 2001-1 rule 5.15 (1), (2): the CPL may give a weak
            // reference as a name. The Track File's RegXML gives the
            // identifier (3), so only the CPL side is read as a name.
            let named = (matches!(value_kind(name), ValueKind::WeakRef) && a.children.is_empty())
                .then(|| weak_ref_name(&a.text))
                .flatten();
            let (va, vb) = (quote(&display(a)), quote(&display(b)));
            let text = match named.map(|n| (n, resolve_name(n))) {
                Some((_, ids)) if ids.iter().any(|i| canon(i) == cb) => return,
                // ST 2001-1 has a name target a reg:uid in its own document,
                // which a CPL fragment does not hold; looking the name up in
                // the registers is imferno's reading, so a name they do not
                // give is no difference.
                Some((_, ids)) if ids.is_empty() => {
                    c.not_compared.push(format!(
                        "{name} of {what} ({va} in the CPL, a name the SMPTE registers imferno \
                         embeds do not give, so the identifier it stands for is not known)"
                    ));
                    return;
                }
                Some((_, ids)) => format!(
                    "{name} of {what} is {va} in the CPL (which the SMPTE registers give as {}), \
                     {vb} in the Track File",
                    ids.join(" or ")
                ),
                None => format!("{name} of {what} is {va} in the CPL, {vb} in the Track File"),
            };
            c.diffs.push(Difference {
                path: item_path,
                short,
                text,
            });
        }
        ([a], []) => c.diffs.push(Difference {
            path: item_path,
            short,
            text: if collection {
                format!("{what} has {name} in the CPL, none in the Track File")
            } else {
                format!(
                    "{name} of {what} is {} in the CPL and absent from the Track File",
                    quote(&display(a))
                )
            },
        }),
        ([], [b]) => c.diffs.push(Difference {
            path: path.to_string(),
            short,
            text: if collection {
                format!(
                    "{what} has {name} ({} {}: {}) in the Track File, none in the CPL",
                    b.children.len(),
                    if b.children.len() == 1 { "set" } else { "sets" },
                    name_list(b.children.iter().map(|s| s.name.as_str()))
                )
            } else {
                format!(
                    "{name} of {what} is absent from the CPL, {} in the Track File",
                    quote(&display(b))
                )
            },
        }),
        _ => {
            // An item more than once in a set (or once on one side, more
            // than once on the other).
            if collection {
                for (k, (a, b)) in xs.iter().zip(ys).enumerate() {
                    compare_collection(a, b, &format!("{item_path}[{}]", k + 1), c);
                }
            } else {
                let mut ca: Vec<String> = xs.iter().map(|n| canon_node(n)).collect();
                let mut cb: Vec<String> = ys.iter().map(|n| canon_node(n)).collect();
                ca.sort_unstable();
                cb.sort_unstable();
                if xs.len() == ys.len() && ca == cb {
                    return;
                }
            }
            if xs.len() == ys.len() && collection {
                return;
            }
            let values = |ns: &[&Node]| {
                let v: Vec<String> = ns.iter().map(|n| quote(&display(n))).collect();
                capped(&v, LIST_NAMES, ", ")
            };
            let side = |ns: &[&Node]| match ns.len() {
                0 => "absent".to_string(),
                n if collection => times(n),
                n => format!("{} ({})", times(n), values(ns)),
            };
            c.diffs.push(Difference {
                path: if xs.is_empty() {
                    path.to_string()
                } else {
                    item_path
                },
                short,
                text: if xs.len() == ys.len() {
                    format!(
                        "{name} of {what} is {} in the CPL, {} in the Track File",
                        values(xs),
                        values(ys)
                    )
                } else {
                    format!(
                        "{name} of {what} occurs {} in the CPL, {} in the Track File",
                        side(xs),
                        side(ys)
                    )
                },
            });
        }
    }
}

/// Whether `n` is a collection of sets rather than a value: one of
/// [`COLLECTIONS`], or an element whose children are sets (they carry an
/// InstanceID).
fn is_collection(n: &Node) -> bool {
    COLLECTIONS.contains(&n.name.as_str())
        || (!n.children.is_empty() && n.children.iter().any(|s| s.child("InstanceID").is_some()))
}

/// How a CPL set of a class was paired with a Track File set.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pairing {
    /// With an equal set.
    Equal,
    /// With set `j` of the Track File, to be compared item by item.
    With(usize),
    /// With none.
    Unpaired,
}

/// Pair the CPL sets `xs` of one class with the Track File sets `ys` of
/// it: equal sets first, then sets of one MCALinkID, then the rest in
/// order (those that both have an MCALinkID or both lack it first). Each
/// set's value is worked out once, and the sets are found by it in a map,
/// so the time grows with the number of sets, not with its square.
fn pair_sets(xs: &[&Node], ys: &[&Node]) -> (Vec<Pairing>, usize) {
    let mut out = vec![Pairing::Unpaired; xs.len()];
    let mut used = vec![false; ys.len()];
    let cy: Vec<String> = ys.iter().map(|y| canon_node(y)).collect();
    let mut by_value: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (j, v) in cy.iter().enumerate() {
        by_value.entry(v.as_str()).or_default().push_back(j);
    }
    let mut rest: Vec<usize> = Vec::new();
    for (i, x) in xs.iter().enumerate() {
        match by_value
            .get_mut(canon_node(x).as_str())
            .and_then(|q| q.pop_front())
        {
            Some(j) => {
                used[j] = true;
                out[i] = Pairing::Equal;
            }
            None => rest.push(i),
        }
    }
    drop(by_value);
    // By MCALinkID.
    let link = |n: &Node| n.value("MCALinkID").map(canon);
    let ly: Vec<Option<String>> = ys.iter().map(|y| link(y)).collect();
    let lx: Vec<Option<String>> = xs.iter().map(|x| link(x)).collect();
    let mut by_link: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (j, l) in ly.iter().enumerate() {
        if let (false, Some(l)) = (used[j], l) {
            by_link.entry(l.as_str()).or_default().push_back(j);
        }
    }
    let mut unpaired: Vec<usize> = Vec::new();
    for i in rest {
        match lx[i]
            .as_deref()
            .and_then(|l| by_link.get_mut(l))
            .and_then(|q| q.pop_front())
        {
            Some(j) => {
                used[j] = true;
                out[i] = Pairing::With(j);
            }
            None => unpaired.push(i),
        }
    }
    // In order: the sets that both have an MCALinkID or both lack it, then
    // any free pair.
    let free = |with: bool, used: &[bool]| -> VecDeque<usize> {
        (0..ys.len())
            .filter(|&j| !used[j] && ly[j].is_some() == with)
            .collect()
    };
    let mut free_by = [free(false, &used), free(true, &used)];
    let mut left: Vec<usize> = Vec::new();
    for i in unpaired {
        match free_by[usize::from(lx[i].is_some())].pop_front() {
            Some(j) => {
                used[j] = true;
                out[i] = Pairing::With(j);
            }
            None => left.push(i),
        }
    }
    let mut any = (0..ys.len()).filter(|&j| !used[j]).collect::<VecDeque<_>>();
    for i in left {
        if let Some(j) = any.pop_front() {
            used[j] = true;
            out[i] = Pairing::With(j);
        }
    }
    let missing = used.iter().filter(|u| !**u).count();
    (out, missing)
}

/// The sets of the collections `a` (CPL) and `b` (Track File), as a
/// multiset by class.
fn compare_collection(a: &Node, b: &Node, path: &str, c: &mut Comparison) {
    let (a_order, a_sets) = by_name(a);
    let (b_order, b_sets) = by_name(b);
    let unknown: Vec<&str> = a_order
        .iter()
        .copied()
        .filter(|n| !in_register(n))
        .collect();
    if !unknown.is_empty() {
        let mut u = unknown.clone();
        u.sort_unstable();
        c.not_compared.push(format!(
            "{} (the CPL has {}, {NOT_IN_REGISTERS})",
            a.name,
            name_list(u)
        ));
    }
    let classes = a_order
        .iter()
        .chain(b_order.iter().filter(|n| !a_sets.contains_key(*n)));
    for &class in classes {
        let xs = a_sets.get(class).map_or(&[][..], |v| v.as_slice());
        let ys = b_sets.get(class).map_or(&[][..], |v| v.as_slice());
        if !in_register(class) {
            if xs.is_empty() {
                // A class the registers do not name, in the file only.
                c.not_compared.push(format!(
                    "{} {class} of the Track File's {} ({NOT_IN_REGISTERS})",
                    ys.len(),
                    b.name
                ));
            }
            continue; // or listed above
        }
        let (pairs, missing) = pair_sets(xs, ys);
        for (k, (x, p)) in xs.iter().zip(pairs).enumerate() {
            let set_path = format!("{path}/{class}[{}]", k + 1);
            match p {
                Pairing::Equal => {}
                Pairing::With(j) => compare_set(x, ys[j], &set_path, &set_name(&set_path), c),
                Pairing::Unpaired => c.diffs.push(Difference {
                    short: format!("an extra {class}"),
                    text: format!(
                        "{} is in the CPL and not in the Track File",
                        set_name(&set_path)
                    ),
                    path: set_path,
                }),
            }
        }
        if missing > 0 {
            if unknown.is_empty() {
                c.diffs.push(Difference {
                    path: path.to_string(),
                    short: format!("a missing {class}"),
                    text: format!(
                        "{} has {missing} {class}{} more than the CPL",
                        if b.name == "FileDescriptors" {
                            "the Track File's Multiple Descriptor"
                        } else {
                            "the Track File"
                        },
                        if missing == 1 { "" } else { "s" }
                    ),
                });
            } else {
                c.not_compared.push(format!(
                    "{missing} {class} of the Track File (the CPL has {}, {NOT_IN_REGISTERS})",
                    name_list(unknown.iter().copied())
                ));
            }
        }
    }
}

/// What the registers say a value is, as far as [`canon_value`] needs it:
/// the type categories whose RegXML (ST 2001-1:2013 and :2015 §8.7, rule
/// 5) has more than one notation, or whose elements are typed by it.
#[derive(Clone, Copy, Debug)]
enum ValueKind {
    /// A floating point number of that many bytes.
    Float(u8),
    /// xs:boolean: `true`/`1`, `false`/`0`.
    Boolean,
    /// A string: compared as written (trimmed).
    Text,
    /// Rule 5.6: decimal, or hexadecimal with `0x`.
    Integer,
    /// An array of bytes (UInt8 elements): rule 5.14.2 writes a DataValue
    /// as hexadecimal digits with or without whitespace between bytes,
    /// rule 5.4.2 any other as one element per byte (rule 5.6, either
    /// notation); RegXML writers also give those as hexadecimal digits.
    Bytes,
    /// Rule 5.10.2: a set of values, one element each; a set has no order.
    Set(&'static Auid),
    /// Rules 5.4.2 and 5.14: an array of values, one element each, in order.
    Array(&'static Auid),
    /// Rule 5.8 (2): a record, one element per member.
    Record(&'static [regxml_dict::definition::RecordMember]),
    /// Rule 5.15: a weak reference, written as the target's identifier
    /// (3), or as a name that targets a `reg:uid` (1, 2).
    WeakRef,
    /// Anything else, or not a type the registers name.
    Other,
}

fn dict() -> Option<&'static regxml_dict::MetaDictionary> {
    crate::mxf::metadata::dictionaries()
}

/// The kind of value of item `item` (a property the registers name).
fn value_kind(item: &str) -> ValueKind {
    match dict().and_then(|d| d.get_definition_by_symbol(item)) {
        Some(Definition::Property(p)) => type_kind(&p.property_type),
        _ => ValueKind::Other,
    }
}

/// The kind of value of the type `t`, through its renames.
fn type_kind(t: &Auid) -> ValueKind {
    let Some(d) = dict() else {
        return ValueKind::Other;
    };
    let mut t = t;
    for _ in 0..8 {
        let Some(Definition::Type(td)) = d.get_definition(t) else {
            return ValueKind::Other;
        };
        // The registers give the float types as Integer of their size.
        match td.symbol() {
            "Boolean" => return ValueKind::Boolean,
            "HalfFloat" | "LensSerialHalfFloat" | "Float" | "SingleFloat" => {
                return ValueKind::Float(4)
            }
            s if s.ends_with("Float") => return ValueKind::Float(8),
            _ => {}
        }
        return match td {
            TypeDefinition::Rename(r) => {
                t = &r.renamed_type;
                continue;
            }
            TypeDefinition::Float(f) => ValueKind::Float(f.size),
            TypeDefinition::LensSerialFloat(_) => ValueKind::Float(8),
            TypeDefinition::String(_) | TypeDefinition::Character(_) => ValueKind::Text,
            TypeDefinition::Integer(_) => ValueKind::Integer,
            TypeDefinition::Opaque(_) => ValueKind::Bytes,
            TypeDefinition::VariableArray(a) if is_byte(&a.element_type) => ValueKind::Bytes,
            TypeDefinition::VariableArray(a) => ValueKind::Array(&a.element_type),
            TypeDefinition::FixedArray(a) => ValueKind::Array(&a.element_type),
            TypeDefinition::Set(s) => ValueKind::Set(&s.element_type),
            TypeDefinition::Record(r) => ValueKind::Record(&r.members),
            TypeDefinition::WeakReference(_) => ValueKind::WeakRef,
            _ => ValueKind::Other,
        };
    }
    ValueKind::Other
}

/// Whether `t` is an unsigned integer of one byte (the elements of a
/// DataValue or a UInt8Array). An Int8 array is an array of numbers: `-1`
/// is not the byte `ff`.
fn is_byte(t: &Auid) -> bool {
    let Some(d) = dict() else { return false };
    let mut t = t;
    for _ in 0..8 {
        match d.get_definition(t) {
            Some(Definition::Type(TypeDefinition::Rename(r))) => t = &r.renamed_type,
            Some(Definition::Type(TypeDefinition::Integer(i))) => {
                return i.size == 1 && !i.is_signed
            }
            _ => return false,
        }
    }
    false
}

/// An integer in decimal or in hexadecimal with `0x` (rule 5.6): at most
/// one sign, then digits (after `0x`, hexadecimal digits) and nothing else.
///
/// A negative number of a signed type and its two's complement in
/// hexadecimal (`-1` and `0xFFFFFFFF` for an Int32) are different values
/// here: rule 5.6 allows either notation but does not say whether the
/// hexadecimal one is of the bits or of the number.
fn integer(v: &str) -> Option<i128> {
    let v = v.trim();
    let (neg, rest) = match v.as_bytes().first() {
        Some(b'-') => (true, &v[1..]),
        Some(b'+') => (false, &v[1..]),
        _ => (false, v),
    };
    let (digits, radix) = match rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        Some(hex) => (hex, 16),
        None => (rest, 10),
    };
    if digits.is_empty() || !digits.chars().all(|ch| ch.is_digit(radix)) {
        return None;
    }
    let n = i128::from_str_radix(digits, radix).ok()?;
    Some(if neg { -n } else { n })
}

/// Bytes written as hexadecimal digits, with or without whitespace between
/// bytes (rules 5.7 and 5.14.2: space, line feed, tab, carriage return), in
/// lower case without the whitespace. Whitespace inside a byte is not
/// allowed: each run of digits is whole bytes.
fn hex_text(v: &str) -> Option<String> {
    let mut s = String::with_capacity(v.len());
    for t in v.split([' ', '\n', '\t', '\r']).filter(|t| !t.is_empty()) {
        if !t.len().is_multiple_of(2) || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        s.push_str(t);
    }
    (!s.is_empty()).then(|| s.to_ascii_lowercase())
}

/// A value as compared, whatever its item: trimmed; a UL in lower case
/// without its byte 8 (the registry version, ST 377-1 §6.3 / ST 336); a
/// UUID in lower case without `urn:uuid:`; a UMID, and bytes written as
/// hexadecimal digits, in lower case; a rational in lowest terms (`16/9`
/// is `1920/1080`, `48000/1` is `48000`; `0/0` stays as it is); a Boolean
/// in lower case. Anything else as written: whitespace inside a value is
/// not touched (`Left  Surround` is not `Left Surround`).
pub(crate) fn canon(v: &str) -> String {
    let v = v.trim();
    let lower = v.to_ascii_lowercase();
    if let Some(mut ul) = parse_ul_bytes(&lower) {
        ul[7] = 0;
        let hex: String = ul.iter().map(|b| format!("{b:02x}")).collect();
        return format!("ul:{hex}");
    }
    let bare = lower.strip_prefix("urn:uuid:").unwrap_or(&lower);
    if is_uuid(bare) {
        return format!("uuid:{bare}");
    }
    if lower.starts_with("urn:smpte:umid:") {
        return lower;
    }
    if lower == "true" || lower == "false" {
        return lower;
    }
    if v.len().is_multiple_of(2) && !v.is_empty() && v.bytes().all(|b| b.is_ascii_hexdigit()) {
        return lower;
    }
    if v.contains('/') {
        if let Some((n, d)) = rational(v) {
            let g = gcd(n, d);
            return match (n / g, d / g) {
                (n, 1) => n.to_string(),
                (n, d) => format!("{n}/{d}"),
            };
        }
    }
    v.to_string()
}

/// The value `v` of item `item` as compared (see [`canon_text`]).
#[cfg(test)]
fn canon_item(item: &str, v: &str) -> String {
    canon_text(value_kind(item), v)
}

/// A value written as text, of kind `kind`, as compared: as its register
/// type says (a float as a number of its size, a Boolean as `true` or
/// `false`, an integer in decimal, bytes as hexadecimal digits without
/// whitespace, a string as written but trimmed), else [`canon`]. An
/// integer or bytes in neither notation are compared as written (trimmed),
/// not as [`canon`] would read them (`20/2` is not `10`).
fn canon_text(kind: ValueKind, v: &str) -> String {
    match kind {
        ValueKind::Integer => match integer(v) {
            Some(n) => n.to_string(),
            None => v.trim().to_string(),
        },
        ValueKind::Bytes => match hex_text(v) {
            Some(h) => format!("bytes:{h}"),
            None => v.trim().to_string(),
        },
        ValueKind::Text => v.trim().to_string(),
        ValueKind::Boolean => match v.trim().to_ascii_lowercase().as_str() {
            "1" | "true" => "true".to_string(),
            "0" | "false" => "false".to_string(),
            _ => canon(v),
        },
        ValueKind::Float(size) => {
            let t = v.trim().to_ascii_lowercase();
            let f = if size == 4 {
                t.parse::<f32>().ok().map(f64::from)
            } else {
                t.parse::<f64>().ok()
            };
            match f {
                // -0 is 0 (-0 + 0 is 0); NaN stays as written.
                Some(f) if !f.is_nan() => format!("float:{:?}", f + 0.0),
                _ => canon(v),
            }
        }
        _ => canon(v),
    }
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.char_indices().all(|(i, ch)| match i {
            8 | 13 | 18 | 23 => ch == '-',
            _ => ch.is_ascii_hexdigit(),
        })
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a.max(1)
    } else {
        gcd(b, a % b)
    }
}

#[cfg(test)]
thread_local! {
    /// How many times [`canon_node`] ran, for the test that the time grows
    /// with the size of the descriptors and not with its square.
    static CANON_NODE_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The value of an item (or a set) as compared: see [`canon_value`].
fn canon_node(n: &Node) -> String {
    canon_value(n, value_kind(&n.name))
}

/// The value `n` of kind `kind` as compared: [`canon_text`] of its text,
/// or, for a value with elements, those with their names, typed by the
/// registers: the bytes of a byte array as hexadecimal digits, the elements
/// of a set in sorted order (a set has no order), of an array or a record
/// in order; else (a set of items) the items in order, without
/// [`MAY_DIFFER`] items.
fn canon_value(n: &Node, kind: ValueKind) -> String {
    #[cfg(test)]
    CANON_NODE_CALLS.with(|c| c.set(c.get() + 1));
    if n.children.is_empty() {
        return canon_text(kind, &n.text);
    }
    let elements = |k: ValueKind| -> Vec<String> {
        n.children
            .iter()
            .map(|c| format!("{}={}", c.name, canon_value(c, k)))
            .collect()
    };
    let inner = match kind {
        ValueKind::Bytes => {
            // Rule 5.4.2: one element per byte.
            let bytes: Option<String> = n
                .children
                .iter()
                .map(|c| {
                    let b = integer(&c.text).filter(|b| (0..=255).contains(b));
                    b.filter(|_| c.children.is_empty())
                        .map(|b| format!("{b:02x}"))
                })
                .collect();
            if let Some(h) = bytes {
                return format!("bytes:{h}");
            }
            elements(ValueKind::Other)
        }
        ValueKind::Array(t) => elements(type_kind(t)),
        ValueKind::Set(t) => {
            let mut v = elements(type_kind(t));
            v.sort_unstable();
            v
        }
        ValueKind::Record(members) => n
            .children
            .iter()
            .map(|c| {
                let k = members
                    .iter()
                    .find(|m| m.name == c.name)
                    .map_or(ValueKind::Other, |m| type_kind(&m.field_type));
                format!("{}={}", c.name, canon_value(c, k))
            })
            .collect(),
        _ => n
            .children
            .iter()
            .filter(|c| !may_differ(&c.name))
            .map(|c| format!("{}={}", c.name, canon_node(c)))
            .collect(),
    };
    format!("{{{}}}", inner.join(","))
}

/// The name a weak reference `v` is written as, if it is one: a name token
/// that targets a `reg:uid` (rule 5.15 (1)), or a URI, one space and such
/// a name (2). An identifier (a URN, rule 5.15 (3)), an empty value, or
/// anything else is not a name.
fn weak_ref_name(v: &str) -> Option<&str> {
    let v = v.trim();
    if v.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("urn:")) {
        return None;
    }
    let name = match v.split_once(' ') {
        Some((uri, name)) if is_uri(uri) => name,
        Some(_) => return None,
        None => v,
    };
    is_name_token(name).then_some(name)
}

/// A name token: one or more letters, digits, `.`, `-`, `_` or `:`.
fn is_name_token(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|ch| ch.is_alphanumeric() || matches!(ch, '.' | '-' | '_' | ':'))
}

/// An absolute URI, as far as telling it from a name goes: a scheme (a
/// letter, then letters, digits, `+`, `-` or `.`), `:`, and more, without
/// whitespace.
fn is_uri(s: &str) -> bool {
    s.split_once(':').is_some_and(|(scheme, rest)| {
        !rest.is_empty()
            && !s.contains(char::is_whitespace)
            && scheme.starts_with(|ch: char| ch.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
    })
}

/// The identifiers the registers imferno embeds give the symbol `name`:
/// the Labels register's, else the dictionary's (Groups, Elements, Types).
/// Empty if they do not give it.
fn resolve_name(name: &str) -> Vec<String> {
    let table = super::label_symbols::LABEL_SYMBOLS;
    let start = table.partition_point(|(s, _)| *s < name);
    let uls: Vec<String> = table[start..]
        .iter()
        .take_while(|(s, _)| *s == name)
        .map(|(_, ul)| ul_text(ul))
        .collect();
    if !uls.is_empty() {
        return uls;
    }
    dict()
        .and_then(|d| d.get_definition_by_symbol(name))
        .map(|d| vec![d.identification().to_string()])
        .unwrap_or_default()
}

/// The value of an item for a reader: its text, or its elements.
fn display(n: &Node) -> String {
    if n.children.is_empty() {
        return n.text.trim().to_string();
    }
    let inner: Vec<String> = n
        .children
        .iter()
        .filter(|c| !may_differ(&c.name))
        .map(|c| {
            if c.children.is_empty() {
                format!("{} {}", c.name, display(c))
            } else {
                format!("{} [{}]", c.name, display(c))
            }
        })
        .collect();
    inner.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(name: &str, text: &str) -> Node {
        Node {
            name: name.into(),
            text: text.into(),
            children: vec![],
        }
    }

    fn set(name: &str, children: Vec<Node>) -> Node {
        Node {
            name: name.into(),
            text: String::new(),
            children,
        }
    }

    fn label(symbol: &str, name: &str, link: &str, instance: &str) -> Node {
        set(
            "AudioChannelLabelSubDescriptor",
            vec![
                leaf("MCALinkID", link),
                leaf("MCATagSymbol", symbol),
                leaf("MCATagName", name),
                leaf("InstanceID", instance),
            ],
        )
    }

    fn wave(items: Vec<Node>, subs: Vec<Node>) -> Node {
        let mut c = items;
        c.push(set("SubDescriptors", subs));
        set("WAVEPCMDescriptor", c)
    }

    const L: &str = "urn:uuid:bc2418a9-4652-4fde-a24c-60e7ddc0d9e5";
    const R: &str = "urn:uuid:11372bc6-a0b7-49f7-b9a9-056f3baaf79f";
    const I1: &str = "urn:uuid:cdb97716-279e-40bc-9345-9f46fcff2213";
    const I2: &str = "urn:uuid:18b3ab79-8628-43db-a1d7-353560c94fd3";

    fn base() -> Node {
        wave(
            vec![leaf("SampleRate", "48000/1"), leaf("ChannelCount", "2")],
            vec![label("chL", "Left", L, I1), label("chR", "Right", R, I2)],
        )
    }

    #[test]
    fn the_same_descriptor_has_no_difference() {
        let c = compare(&base(), &base());
        assert!(c.diffs.is_empty() && c.not_compared.is_empty(), "{c:?}");
    }

    #[test]
    fn sub_descriptor_order_and_instance_ids_do_not_count() {
        let file = wave(
            vec![leaf("ChannelCount", "2"), leaf("SampleRate", "48000")],
            vec![
                label("chR", "Right", R, I1),
                label("chL", "Left", &L.to_uppercase(), I2),
            ],
        );
        let c = compare(&base(), &file);
        assert!(c.diffs.is_empty(), "{c:?}");
    }

    #[test]
    fn an_item_of_a_sub_descriptor_is_named_with_both_values() {
        let file = wave(
            vec![leaf("SampleRate", "48000/1"), leaf("ChannelCount", "2")],
            vec![label("chL", "Links", L, I1), label("chR", "Right", R, I2)],
        );
        let c = compare(&base(), &file);
        assert_eq!(c.diffs.len(), 1, "{c:?}");
        assert_eq!(
            c.diffs[0].path,
            "WAVEPCMDescriptor/SubDescriptors/AudioChannelLabelSubDescriptor[1]/MCATagName"
        );
        assert_eq!(
            c.diffs[0].text,
            "MCATagName of AudioChannelLabelSubDescriptor 1 is \"Left\" in the CPL, \"Links\" \
             in the Track File"
        );
    }

    #[test]
    fn items_one_side_lacks_are_differences_both_ways() {
        let mut file = base();
        file.children
            .push(leaf("ReferenceAudioAlignmentLevel", "-20"));
        let c = compare(&base(), &file);
        assert_eq!(c.diffs.len(), 1, "{c:?}");
        assert!(c.diffs[0]
            .text
            .contains("ReferenceAudioAlignmentLevel of WAVEPCMDescriptor is absent from the CPL"));
        assert_eq!(c.diffs[0].path, "WAVEPCMDescriptor");
        let c = compare(&file, &base());
        assert_eq!(c.diffs.len(), 1, "{c:?}");
        assert_eq!(
            c.diffs[0].path,
            "WAVEPCMDescriptor/ReferenceAudioAlignmentLevel"
        );
    }

    #[test]
    fn extra_and_missing_sub_descriptors_are_differences() {
        let mut more = base();
        more.children[2].children.push(label(
            "chC",
            "Center",
            "urn:uuid:1db3920f-f0f1-4126-addc-d655c3a67ab8",
            I1,
        ));
        let c = compare(&more, &base());
        assert_eq!(c.diffs.len(), 1, "{c:?}");
        assert_eq!(
            c.diffs[0].text,
            "AudioChannelLabelSubDescriptor 3 is in the CPL and not in the Track File"
        );
        let c = compare(&base(), &more);
        assert_eq!(c.diffs.len(), 1, "{c:?}");
        assert!(c.diffs[0]
            .text
            .contains("1 AudioChannelLabelSubDescriptor more"));
    }

    #[test]
    fn names_the_registers_do_not_define_are_not_compared() {
        let mut cpl = base();
        cpl.children.push(leaf("NotARegisteredItem", "1"));
        let mut file = base();
        file.children
            .push(leaf("ReferenceAudioAlignmentLevel", "-20"));
        let c = compare(&cpl, &file);
        assert!(c.diffs.is_empty(), "{c:?}");
        assert_eq!(c.not_compared.len(), 1, "{c:?}");
        assert!(c.not_compared[0].contains("ReferenceAudioAlignmentLevel"));
    }

    #[test]
    fn encodings_of_one_value_compare_equal() {
        assert_eq!(canon("16/9"), canon("1920/1080"));
        assert_eq!(canon("48000/1"), canon("48000"));
        assert_ne!(canon("48000/1001"), canon("48000"));
        assert_eq!(
            canon("urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600"),
            canon("URN:SMPTE:UL:060E2B34.04010101.0D010301.020C0600")
        );
        assert_eq!(canon(I1), canon(&I1[9..].to_uppercase()));
        assert_eq!(canon("True"), canon("true"));
        assert_eq!(canon(" Left Surround "), "Left Surround");
        assert_ne!(canon("Left"), canon("left"));
    }

    #[test]
    fn the_allow_list_has_a_reason_for_each_item() {
        for (item, why) in MAY_DIFFER {
            assert!(in_register(item), "{item}");
            assert!(why.contains("ST "), "{item}: {why}");
        }
    }

    #[test]
    fn notations_of_one_value_compare_equal_and_no_more() {
        // Bytes in hexadecimal, a UMID: case does not count.
        assert_eq!(canon("0A1B2C3D"), canon("0a1b2c3d"));
        assert_eq!(
            canon("urn:smpte:umid:060A2B34.01010105.01010F20.13000000.AABBCCDD"),
            canon("urn:smpte:umid:060a2b34.01010105.01010f20.13000000.aabbccdd")
        );
        // xs:boolean.
        assert_eq!(canon_item("Locked", "1"), canon_item("Locked", "true"));
        assert_eq!(canon_item("Locked", "0"), canon_item("Locked", "False"));
        assert_ne!(canon_item("Locked", "1"), canon_item("Locked", "0"));
        // A float by its value.
        assert_eq!(
            canon_item("integratedLoudness", "1.5E3"),
            canon_item("integratedLoudness", "1500")
        );
        assert_eq!(
            canon_item("integratedLoudness", "0.1"),
            canon_item("integratedLoudness", "0.10000000149011612")
        );
        assert_eq!(
            canon_item("integratedLoudness", "-0"),
            canon_item("integratedLoudness", "0.0")
        );
        assert_ne!(
            canon_item("integratedLoudness", "1.5"),
            canon_item("integratedLoudness", "1.25")
        );
        // Not more: whitespace inside a string, 0/0, a string that looks
        // like a number or a rational.
        assert_ne!(
            canon_item("MCATagName", "Left  Surround"),
            canon_item("MCATagName", "Left Surround")
        );
        assert_ne!(canon("Left  Surround"), canon("Left Surround"));
        assert_ne!(canon("0/0"), canon("0/1"));
        assert_eq!(canon("0/0"), "0/0");
        assert_ne!(
            canon_item("MCATagName", "16/9"),
            canon_item("MCATagName", "1920/1080")
        );
        assert_ne!(
            canon_item("MCATagName", "ABCD"),
            canon_item("MCATagName", "abcd")
        );
    }

    #[test]
    fn an_item_twice_in_a_set_is_compared_with_its_count() {
        let mut cpl = base();
        cpl.children.insert(2, leaf("ChannelCount", "6"));
        let c = compare(&cpl, &base());
        assert_eq!(c.diffs.len(), 1, "{c:?}");
        assert_eq!(
            c.diffs[0].text,
            "ChannelCount of WAVEPCMDescriptor occurs 2 times (\"2\", \"6\") in the CPL, once \
             (\"2\") in the Track File"
        );
        assert_eq!(c.diffs[0].path, "WAVEPCMDescriptor/ChannelCount");
        // The same values in another order are no difference.
        let mut file = base();
        file.children.insert(0, leaf("ChannelCount", "6"));
        assert!(compare(&cpl, &file).diffs.is_empty());
        // As many, other values.
        let mut other = base();
        other.children.insert(0, leaf("ChannelCount", "8"));
        let c = compare(&cpl, &other);
        assert_eq!(c.diffs.len(), 1, "{c:?}");
        assert!(
            c.diffs[0].text.contains("is \"2\", \"6\" in the CPL"),
            "{c:?}"
        );
    }

    #[test]
    fn a_cpl_without_mca_link_ids_is_paired_in_order() {
        let strip = |n: &Node| {
            let mut n = n.clone();
            for s in &mut n.children[2].children {
                s.children.retain(|i| i.name != "MCALinkID");
            }
            n
        };
        let mut file = base();
        file.children[2].children.push(label(
            "chC",
            "Center",
            "urn:uuid:1db3920f-f0f1-4126-addc-d655c3a67ab8",
            I1,
        ));
        let cpl = strip(&file);
        let c = compare(&cpl, &file);
        assert_eq!(c.diffs.len(), 3, "{c:?}");
        for (k, d) in c.diffs.iter().enumerate() {
            assert!(
                d.text.starts_with(&format!(
                    "MCALinkID of AudioChannelLabelSubDescriptor {} is absent from the CPL",
                    k + 1
                )),
                "{c:?}"
            );
        }
        // The other way round.
        let c = compare(&file, &cpl);
        assert_eq!(c.diffs.len(), 3, "{c:?}");
        assert!(c
            .diffs
            .iter()
            .all(|d| d.text.contains("absent from the Track File")));
    }

    #[test]
    fn items_of_the_file_the_registers_do_not_name_are_not_compared() {
        let mut file = base();
        file.children.push(leaf("DarkItem_060e2b34", "00ff"));
        file.children[2]
            .children
            .push(set("UnknownSubDescriptor", vec![leaf("InstanceID", I1)]));
        let c = compare(&base(), &file);
        assert!(c.diffs.is_empty(), "{c:?}");
        assert_eq!(c.not_compared.len(), 2, "{c:?}");
        assert!(c
            .not_compared
            .iter()
            .any(|n| n.contains("DarkItem_060e2b34")));
        assert!(c
            .not_compared
            .iter()
            .any(|n| n.contains("UnknownSubDescriptor")));
    }

    fn cdci(items: Vec<Node>) -> Node {
        set("CDCIDescriptor", items)
    }

    fn one_way_and_other(cpl: Vec<Node>, file: Vec<Node>) -> (Comparison, Comparison) {
        (
            compare(&cdci(cpl.clone()), &cdci(file.clone())),
            compare(&cdci(file), &cdci(cpl)),
        )
    }

    fn no_difference(cpl: Vec<Node>, file: Vec<Node>) {
        let (a, b) = one_way_and_other(cpl, file);
        assert!(a.diffs.is_empty() && a.not_compared.is_empty(), "{a:?}");
        assert!(b.diffs.is_empty() && b.not_compared.is_empty(), "{b:?}");
    }

    fn one_difference(cpl: Vec<Node>, file: Vec<Node>) {
        let (a, b) = one_way_and_other(cpl, file);
        assert_eq!(a.diffs.len(), 1, "{a:?}");
        assert_eq!(b.diffs.len(), 1, "{b:?}");
    }

    #[test]
    fn malformed_integers_are_compared_as_written() {
        for v in [
            "--5", "+-5", "-+5", "0x-5", "-0x-5", "0x+5", "0x", "-", "+", "", "5 5", "0x5g",
        ] {
            assert_eq!(integer(v), None, "{v:?}");
        }
        assert_eq!(integer(" -0x0A "), Some(-10));
        assert_eq!(integer("+10"), Some(10));
        one_difference(
            vec![leaf("ComponentDepth", "--5")],
            vec![leaf("ComponentDepth", "5")],
        );
        one_difference(
            vec![leaf("ComponentDepth", "0x-5")],
            vec![leaf("ComponentDepth", "-5")],
        );
        // Not read as a rational either.
        one_difference(
            vec![leaf("ComponentDepth", "20/2")],
            vec![leaf("ComponentDepth", "10")],
        );
        one_difference(
            vec![leaf("QuantizationDefault", "20/2")],
            vec![leaf("QuantizationDefault", "10/1")],
        );
    }

    #[test]
    fn a_negative_number_is_not_its_twos_complement() {
        // Rule 5.6 allows decimal or 0x hexadecimal but does not say whether
        // the hexadecimal notation of a signed integer is of its bits; read
        // as numbers, -1 and 0xFFFFFFFF of an Int32 differ. Left so.
        let line_map = |a: &str| set("VideoLineMap", vec![leaf("Int32", a), leaf("Int32", "0")]);
        one_difference(vec![line_map("-1")], vec![line_map("0xFFFFFFFF")]);
        no_difference(vec![line_map("-1")], vec![line_map("-0x1")]);
    }

    #[test]
    fn only_unsigned_bytes_are_bytes() {
        let ul = |s: &str| Auid::from_urn(s).unwrap();
        // UInt8, Int8.
        assert!(is_byte(&ul(
            "urn:smpte:ul:060e2b34.01040101.01010100.00000000"
        )));
        assert!(!is_byte(&ul(
            "urn:smpte:ul:060e2b34.01040101.01010500.00000000"
        )));
    }

    #[test]
    fn integers_compare_in_decimal_and_hexadecimal() {
        // ST 2001-1 rule 5.6: decimal or hexadecimal with 0x.
        no_difference(
            vec![leaf("ComponentDepth", "0x0A")],
            vec![leaf("ComponentDepth", "10")],
        );
        one_difference(
            vec![leaf("ComponentDepth", "0x10")],
            vec![leaf("ComponentDepth", "10")],
        );
        // The elements of an array, and the members of a record in one.
        let line_map =
            |a: &str, b: &str| set("VideoLineMap", vec![leaf("Int32", a), leaf("Int32", b)]);
        no_difference(vec![line_map("0x2A", "0")], vec![line_map("42", "0")]);
        one_difference(vec![line_map("0", "42")], vec![line_map("42", "0")]);
        let primaries = |x: &str| {
            set(
                "MasteringDisplayPrimaries",
                (0..3)
                    .map(|_| set("ColorPrimary", vec![leaf("X", x), leaf("Y", "16000")]))
                    .collect(),
            )
        };
        no_difference(vec![primaries("0x7d00")], vec![primaries("32000")]);
        one_difference(vec![primaries("0x7d01")], vec![primaries("32000")]);
        // Not in a string.
        assert_ne!(
            canon_item("MCATagName", "0x0A"),
            canon_item("MCATagName", "10")
        );
    }

    #[test]
    fn bytes_compare_with_or_without_whitespace_or_as_elements() {
        // ST 2001-1 rule 5.14.2 (DataValue): separators between bytes.
        no_difference(
            vec![leaf("QuantizationDefault", "4F 01\n\t02")],
            vec![leaf("QuantizationDefault", "4f0102")],
        );
        one_difference(
            vec![leaf("QuantizationDefault", "4f 01 03")],
            vec![leaf("QuantizationDefault", "4f0102")],
        );
        // Not inside a byte.
        one_difference(
            vec![leaf("QuantizationDefault", "4 F0 1")],
            vec![leaf("QuantizationDefault", "4f01")],
        );
        assert_eq!(hex_text("4 F0 1"), None);
        assert_eq!(hex_text("4F01 02"), Some("4f0102".into()));
        // Rule 5.4.2 (another UInt8 array): one element per byte.
        let elements = |bs: &[&str]| {
            set(
                "FixedChannelStatusData",
                bs.iter().map(|b| leaf("UInt8", b)).collect(),
            )
        };
        no_difference(
            vec![elements(&["1", "0x10", "255"])],
            vec![leaf("FixedChannelStatusData", "0110ff")],
        );
        one_difference(
            vec![elements(&["1", "16", "254"])],
            vec![leaf("FixedChannelStatusData", "0110ff")],
        );
    }

    #[test]
    fn the_elements_of_a_set_have_no_order() {
        // ST 2001-1 rule 5.10: AlternativeCenterCuts is an AUIDSet.
        const A: &str = "urn:smpte:ul:060e2b34.04010101.04010101.01010000";
        const B: &str = "urn:smpte:ul:060e2b34.04010101.04010101.01020000";
        let cuts = |xs: &[&str]| {
            set(
                "AlternativeCenterCuts",
                xs.iter().map(|x| leaf("AUID", x)).collect(),
            )
        };
        no_difference(vec![cuts(&[A, B])], vec![cuts(&[B, A])]);
        one_difference(vec![cuts(&[A, A])], vec![cuts(&[B, A])]);
        // As a multiset: {A, A, B} is not {A, B, B}.
        one_difference(vec![cuts(&[A, A, B])], vec![cuts(&[A, B, B])]);
        no_difference(vec![cuts(&[A, B, A])], vec![cuts(&[A, A, B])]);
        // An array keeps its order.
        let layout = |xs: &[&str]| {
            set(
                "VideoLineMap",
                xs.iter().map(|x| leaf("Int32", x)).collect(),
            )
        };
        one_difference(vec![layout(&["1", "2"])], vec![layout(&["2", "1"])]);
    }

    #[test]
    fn object_class_may_be_omitted() {
        // ST 2001-1 rule 3.
        no_difference(
            vec![leaf("ComponentDepth", "10")],
            vec![
                leaf("ComponentDepth", "10"),
                leaf(
                    "ObjectClass",
                    "urn:smpte:ul:060e2b34.02530101.0d010101.01012800",
                ),
            ],
        );
    }

    #[test]
    fn an_object_class_the_cpl_gives_is_held_against_its_element() {
        const CDCI: &str = "urn:smpte:ul:060e2b34.02530101.0d010101.01012800";
        const RGBA: &str = "urn:smpte:ul:060e2b34.02530101.0d010101.01012900";
        let oc = |v: &str| leaf("ObjectClass", v);
        // The class of the element, as a UL (any set coding or version) or
        // by name: no difference, whatever the Track File gives.
        for v in [
            CDCI,
            "urn:smpte:ul:060e2b34.027f0102.0d010101.01012800",
            "CDCIDescriptor",
        ] {
            let c = compare(&cdci(vec![oc(v)]), &cdci(vec![]));
            assert!(c.diffs.is_empty(), "{v}: {c:?}");
        }
        // Another class, as a UL or by name, or no class: a difference,
        // even where the Track File gives the same ObjectClass.
        for v in [RGBA, "RGBADescriptor", "NoSuchClass", ""] {
            let c = compare(&cdci(vec![oc(v)]), &cdci(vec![oc(v)]));
            assert_eq!(c.diffs.len(), 1, "{v}: {c:?}");
            assert_eq!(c.diffs[0].path, "CDCIDescriptor/ObjectClass");
            assert!(
                c.diffs[0].text.contains("not the class CDCIDescriptor"),
                "{c:?}"
            );
        }
        // The Track File's ObjectClass is not held against anything.
        assert!(compare(&cdci(vec![]), &cdci(vec![oc(RGBA)]))
            .diffs
            .is_empty());
        // In a sub-descriptor too, also where the sets are otherwise equal.
        let mut cpl = base();
        cpl.children[2].children[1]
            .children
            .push(oc("AudioChannelLabelSubDescriptor"));
        assert!(compare(&cpl, &base()).diffs.is_empty());
        cpl.children[2].children[1].children.push(oc(RGBA));
        let c = compare(&cpl, &base());
        assert_eq!(c.diffs.len(), 1, "{c:?}");
        assert_eq!(
            c.diffs[0].path,
            "WAVEPCMDescriptor/SubDescriptors/AudioChannelLabelSubDescriptor[2]/ObjectClass"
        );
    }

    #[test]
    fn a_weak_reference_by_name_is_looked_up_in_the_registers() {
        // MXFGCFUFrameWrappedUndefinedInterlacePictureElement in Labels.
        const JP2K: &str = "urn:smpte:ul:060e2b34.04010107.0d010301.020c0100";
        const NAME: &str = "MXFGCFUFrameWrappedUndefinedInterlacePictureElement";
        const OTHER: &str = "urn:smpte:ul:060e2b34.04010107.0d010301.02100100";
        let cf = |v: &str| leaf("ContainerFormat", v);
        // ST 2001-1 rule 5.15 (1): a name that targets a reg:uid; (2) a URI,
        // a space and such a name. The name gives the UL compared.
        let uri_name = format!("http://example.com/dict {NAME}");
        for by_name in [NAME, uri_name.as_str()] {
            let c = compare(&cdci(vec![cf(by_name)]), &cdci(vec![cf(JP2K)]));
            assert!(c.diffs.is_empty() && c.not_compared.is_empty(), "{c:?}");
            let c = compare(&cdci(vec![cf(by_name)]), &cdci(vec![cf(OTHER)]));
            assert_eq!(c.diffs.len(), 1, "{c:?}");
            assert!(c.diffs[0].text.contains("registers give as"), "{c:?}");
        }
        // A name the registers do not give: what it stands for is not
        // known, so it is not compared (ST 2001-1 resolves a name within
        // its own document, which a CPL fragment does not hold).
        for v in [
            "0",
            "x",
            "NotALabelSymbol",
            "http://example.com/dict NotALabelSymbol",
        ] {
            let c = compare(&cdci(vec![cf(v)]), &cdci(vec![cf(JP2K)]));
            assert!(c.diffs.is_empty(), "{v:?}: {c:?}");
            assert_eq!(c.not_compared.len(), 1, "{v:?}: {c:?}");
            assert!(
                c.not_compared[0].starts_with("ContainerFormat of CDCIDescriptor"),
                "{v:?}: {c:?}"
            );
        }
        // An empty value, or a value of neither form, is a difference.
        for v in [
            "",
            "   ",
            "http://example.com/dict  two spaces",
            "not a uri name",
            "Name!",
        ] {
            let c = compare(&cdci(vec![cf(v)]), &cdci(vec![cf(JP2K)]));
            assert_eq!(c.diffs.len(), 1, "{v:?}: {c:?}");
            assert!(c.not_compared.is_empty(), "{v:?}: {c:?}");
        }
        // Only the CPL side is read as a name: a name in the Track File's
        // RegXML (which writes identifiers, or hexadecimal digits for a
        // value that is no identifier) is a difference.
        for v in [NAME, "", "0a0b"] {
            let c = compare(&cdci(vec![cf(JP2K)]), &cdci(vec![cf(v)]));
            assert_eq!(c.diffs.len(), 1, "{v:?}: {c:?}");
            assert!(c.not_compared.is_empty(), "{v:?}: {c:?}");
        }
        // A URN that is no well-formed UL is still an identifier: compared.
        one_difference(
            vec![leaf("ContainerFormat", "urn:smpte:ul:060e2b34.0401")],
            vec![leaf("ContainerFormat", JP2K)],
        );
        // Rule 5.15 (3): the identifier, compared.
        no_difference(
            vec![leaf("ContainerFormat", JP2K)],
            vec![leaf("ContainerFormat", &JP2K.to_uppercase())],
        );
        one_difference(
            vec![leaf("ContainerFormat", OTHER)],
            vec![leaf("ContainerFormat", JP2K)],
        );
    }

    /// The table of Labels symbols holds the symbol and UL of each entry
    /// of `resources/registers/Labels.xml` that is not a NODE, sorted.
    /// Regenerate it with `cargo xtask generate-label-symbols`.
    #[test]
    fn the_label_symbols_are_those_of_the_labels_register() {
        use quick_xml::events::Event;
        let xml = include_str!("../../resources/registers/Labels.xml");
        let mut reader = quick_xml::Reader::from_str(xml);
        let mut want: Vec<(String, [u8; 16])> = Vec::new();
        let (mut field, mut sym, mut ul, mut kind) =
            (String::new(), String::new(), String::new(), String::new());
        loop {
            match reader.read_event().expect("Labels.xml parses") {
                Event::Start(e) => {
                    field = e.local_name().as_ref().to_string();
                    if field == "Entry" {
                        (sym, ul, kind) = (String::new(), String::new(), String::new());
                    }
                }
                Event::Text(t) => {
                    let t = t.trim().to_string();
                    match field.as_str() {
                        "Symbol" => sym = t,
                        "UL" => ul = t,
                        "Kind" => kind = t,
                        _ => {}
                    }
                }
                Event::End(e) => {
                    if e.local_name().as_ref() == "Entry" && kind != "NODE" {
                        let bytes = parse_ul_bytes(&ul.to_ascii_lowercase())
                            .unwrap_or_else(|| panic!("UL of {sym}: {ul:?}"));
                        want.push((sym.clone(), bytes));
                    }
                    field.clear();
                }
                Event::Eof => break,
                _ => {}
            }
        }
        want.sort();
        want.dedup();
        let have: Vec<(String, [u8; 16])> = super::super::label_symbols::LABEL_SYMBOLS
            .iter()
            .map(|(s, u)| (s.to_string(), *u))
            .collect();
        assert!(
            want.len() > 3000,
            "LEAF entries of Labels.xml: {}",
            want.len()
        );
        assert!(
            have == want,
            "label_symbols.rs is not the Labels register's: run `cargo xtask generate-label-symbols`"
        );
    }

    /// Labels `0..n` with a link and tag name of their own; `renamed`
    /// gives some another tag name.
    fn many(n: usize, renamed: impl Fn(usize) -> bool) -> Node {
        let subs = (0..n)
            .map(|i| {
                label(
                    &format!("ch{i}"),
                    if renamed(i) { "Other" } else { "Name" },
                    &format!("urn:uuid:00000000-0000-4000-8000-{i:012x}"),
                    I1,
                )
            })
            .rev()
            .collect();
        wave(vec![leaf("ChannelCount", &n.to_string())], subs)
    }

    fn canon_calls(cpl: &Node, file: &Node) -> (usize, Comparison) {
        CANON_NODE_CALLS.with(|c| c.set(0));
        let c = compare(cpl, file);
        (CANON_NODE_CALLS.with(|c| c.get()), c)
    }

    #[test]
    fn the_work_grows_with_the_number_of_sub_descriptors_not_its_square() {
        let nodes = |n: usize| n * 5 + 3;
        let mut per_node = Vec::new();
        for n in [1_000, 4_000, 20_000] {
            let (calls, c) = canon_calls(&many(n, |i| i % 3 == 0), &many(n, |_| false));
            assert_eq!(c.diffs.len(), n.div_ceil(3), "{n}");
            per_node.push(calls as f64 / nodes(n) as f64);
        }
        // About the same number of values worked out per element, whatever
        // the size (before: each CPL set against each set of the file).
        assert!(per_node.iter().all(|p| *p < 4.0), "{per_node:?}");
        let started = std::time::Instant::now();
        let (_, c) = canon_calls(&many(20_000, |i| i % 2 == 0), &many(20_000, |_| false));
        assert_eq!(c.diffs.len(), 10_000);
        assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
    }
}
