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
//! - values as [`canon`] gives them, so that encodings of one value compare
//!   equal (see [`MAY_DIFFER`] and [`canon`] for what is not a difference).
//!
//! RegXML carries names only. A name the SMPTE registers imferno embeds do
//! not define may be another register version's name for an item or set
//! the other side has, so a CPL element with such a name, and what the
//! Track File has that it might stand for, are not compared (they are
//! listed as not compared).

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
];

/// Whether `item` is one of [`MAY_DIFFER`].
fn may_differ(item: &str) -> bool {
    MAY_DIFFER.iter().any(|(n, _)| *n == item)
}

/// Collections of sets of a File Descriptor.
const COLLECTIONS: &[&str] = &["SubDescriptors", "FileDescriptors"];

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
/// `EssenceDescriptor`) with the File Descriptor `file`.
pub(crate) fn compare(cpl: &Node, file: &Node) -> Comparison {
    let mut c = Comparison::default();
    let path = cpl.name.clone();
    compare_set(cpl, file, &path, &cpl.name, &mut c);
    c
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
    let unknown: Vec<&str> = cpl
        .children
        .iter()
        .map(|n| n.name.as_str())
        .filter(|n| !in_register(n))
        .collect();
    // Items in the order of the CPL, then those only the file has.
    let mut names: Vec<&str> = Vec::new();
    for n in cpl.children.iter().chain(&file.children) {
        if !names.contains(&n.name.as_str()) && !may_differ(&n.name) {
            names.push(&n.name);
        }
    }
    // A CPL item the registers do not name may stand for an item only the
    // file has: those are not compared.
    if !unknown.is_empty() {
        let file_only: Vec<&str> = names
            .iter()
            .copied()
            .filter(|n| cpl.child(n).is_none())
            .collect();
        c.not_compared.push(if file_only.is_empty() {
            format!(
                "{} of {what} (in the CPL only, {NOT_IN_REGISTERS})",
                unknown.join(", ")
            )
        } else {
            format!(
                "{} of {what} (in the Track File only; the CPL has {}, {NOT_IN_REGISTERS})",
                file_only.join(", "),
                unknown.join(", ")
            )
        });
    }
    for name in names {
        let (a, b) = (cpl.child(name), file.child(name));
        if !unknown.is_empty() && (a.is_none() || !in_register(name)) {
            continue;
        }
        let item_path = format!("{path}/{name}");
        match (a, b) {
            (Some(a), Some(b)) if is_collection(a) || is_collection(b) => {
                compare_collection(a, b, &item_path, c)
            }
            (Some(a), Some(b)) => {
                let (va, vb) = (canon_node(a), canon_node(b));
                if va != vb {
                    c.diffs.push(Difference {
                        path: item_path,
                        short: format!("{name} of {what}"),
                        text: format!(
                            "{name} of {what} is {} in the CPL, {} in the Track File",
                            quote(&display(a)),
                            quote(&display(b))
                        ),
                    });
                }
            }
            (Some(a), None) => c.diffs.push(Difference {
                path: item_path,
                short: format!("{name} of {what}"),
                text: if is_collection(a) {
                    format!("{what} has {name} in the CPL, none in the Track File")
                } else {
                    format!(
                        "{name} of {what} is {} in the CPL and absent from the Track File",
                        quote(&display(a))
                    )
                },
            }),
            (None, Some(b)) => c.diffs.push(Difference {
                path: path.to_string(),
                short: format!("{name} of {what}"),
                text: if is_collection(b) {
                    format!(
                        "{what} has {name} ({}) in the Track File, none in the CPL",
                        b.children
                            .iter()
                            .map(|s| s.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                } else {
                    format!(
                        "{name} of {what} is absent from the CPL, {} in the Track File",
                        quote(&display(b))
                    )
                },
            }),
            (None, None) => {}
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

/// The sets of the collections `a` (CPL) and `b` (Track File), as a
/// multiset by class.
fn compare_collection(a: &Node, b: &Node, path: &str, c: &mut Comparison) {
    let unknown: Vec<&str> = a
        .children
        .iter()
        .map(|s| s.name.as_str())
        .filter(|n| !in_register(n))
        .collect();
    if !unknown.is_empty() {
        let mut u = unknown.clone();
        u.sort();
        u.dedup();
        c.not_compared.push(format!(
            "{} (the CPL has {}, {NOT_IN_REGISTERS})",
            a.name,
            u.join(", ")
        ));
    }
    let mut classes: Vec<&str> = Vec::new();
    for s in a.children.iter().chain(&b.children) {
        if !classes.contains(&s.name.as_str()) {
            classes.push(&s.name);
        }
    }
    for class in classes {
        if !in_register(class) && a.children.iter().any(|s| s.name == class) {
            continue; // listed above
        }
        // The CPL sets of the class with their number among them.
        let xs: Vec<(usize, &Node)> = a
            .children
            .iter()
            .filter(|s| s.name == class)
            .enumerate()
            .map(|(i, s)| (i + 1, s))
            .collect();
        let ys: Vec<(usize, &Node)> = b
            .children
            .iter()
            .filter(|s| s.name == class)
            .enumerate()
            .map(|(i, s)| (i + 1, s))
            .collect();
        let mut used = vec![false; ys.len()];
        let mut pairs: Vec<(usize, &Node, Option<&Node>)> = Vec::new();
        let mut rest: Vec<(usize, &Node)> = Vec::new();
        // Equal sets first.
        for &(i, x) in &xs {
            let cx = canon_node(x);
            match (0..ys.len()).find(|&j| !used[j] && canon_node(ys[j].1) == cx) {
                Some(j) => used[j] = true,
                None => rest.push((i, x)),
            }
        }
        // Then by MCALinkID, then in order.
        let link = |n: &Node| n.value("MCALinkID").map(canon);
        let mut unpaired: Vec<(usize, &Node)> = Vec::new();
        for (i, x) in rest {
            let by_link = link(x).and_then(|l| {
                (0..ys.len()).find(|&j| !used[j] && link(ys[j].1).as_ref() == Some(&l))
            });
            match by_link {
                Some(j) => {
                    used[j] = true;
                    pairs.push((i, x, Some(ys[j].1)));
                }
                None => unpaired.push((i, x)),
            }
        }
        for (i, x) in unpaired {
            match (0..ys.len()).find(|&j| !used[j] && link(ys[j].1).is_none() == link(x).is_none())
            {
                Some(j) => {
                    used[j] = true;
                    pairs.push((i, x, Some(ys[j].1)));
                }
                None => pairs.push((i, x, None)),
            }
        }
        pairs.sort_by_key(|p| p.0);
        for (i, x, y) in pairs {
            let set_path = format!("{path}/{class}[{i}]");
            match y {
                Some(y) => compare_set(x, y, &set_path, &set_name(&set_path), c),
                None => c.diffs.push(Difference {
                    short: format!("an extra {class}"),
                    text: format!(
                        "{} is in the CPL and not in the Track File",
                        set_name(&set_path)
                    ),
                    path: set_path,
                }),
            }
        }
        let missing = used.iter().filter(|u| !**u).count();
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
                    unknown.join(", ")
                ));
            }
        }
    }
}

/// A value as compared: whitespace trimmed and runs of it as one space; a
/// UL in lower case without its byte 8 (the registry version, ST 377-1
/// §6.3 / ST 336); a UUID in lower case without `urn:uuid:`; a rational in
/// lowest terms (`16/9` is `1920/1080`, `48000/1` is `48000`); a Boolean
/// in lower case. Anything else as text.
pub(crate) fn canon(v: &str) -> String {
    let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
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
    if lower == "true" || lower == "false" {
        return lower;
    }
    if v.contains('/') {
        if let Some((n, d)) = rational(&v) {
            let g = gcd(n, d);
            return match (n / g, d / g) {
                (n, 1) => n.to_string(),
                (n, d) => format!("{n}/{d}"),
            };
        }
    }
    v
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

/// The value of an item as compared: [`canon`] of its text, or, for an
/// item with elements (an array or a compound value, or a set), those in
/// order with their names, without [`MAY_DIFFER`] items.
fn canon_node(n: &Node) -> String {
    if n.children.is_empty() {
        return canon(&n.text);
    }
    let inner: Vec<String> = n
        .children
        .iter()
        .filter(|c| !may_differ(&c.name))
        .map(|c| format!("{}={}", c.name, canon_node(c)))
        .collect();
    format!("{{{}}}", inner.join(","))
}

/// The value of an item for a reader: its text, or its elements.
fn display(n: &Node) -> String {
    if n.children.is_empty() {
        return n.text.split_whitespace().collect::<Vec<_>>().join(" ");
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
        assert_eq!(canon(" Left  Surround "), "Left Surround");
        assert_ne!(canon("Left"), canon("left"));
    }

    #[test]
    fn the_allow_list_has_a_reason_for_each_item() {
        for (item, why) in MAY_DIFFER {
            assert!(in_register(item), "{item}");
            assert!(why.contains("ST "), "{item}: {why}");
        }
    }
}
