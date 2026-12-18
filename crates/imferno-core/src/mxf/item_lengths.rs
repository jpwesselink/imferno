//! ST 377-1: the length of each item of a header metadata set against
//! its type.
//!
//! The Len column of the set tables (§4.4: "the length of the value in
//! bytes where known") gives the length of every item of a type of fixed
//! size (§4.2 and §4.3): a UInt16 is 2 bytes, a Rational 8, a Timestamp 8,
//! a ProductVersion 10, a UL or UUID 16, a Package ID 32. An Array or a
//! Batch (§4.3) is an 8-byte header, the element count and the length of
//! each element, then the elements: `8+16n` for an Array of StrongRef.
//!
//! The type of an item is read from the SMPTE registers imferno reads the
//! header metadata with. The items checked are those of the set tables of
//! the edition: the items the registers give a class of Table 17 (keys
//! `06.0E.2B.34.02.53.01.01.0D.01.01.01.01.01.xx.00`) or a class it
//! derives from (the abstract groups of Table 19, and Source Reference),
//! less those the tables leave out ([`NOT_IN_TABLES`], and [`AMENDMENTS`]
//! in the 2011 edition without its amendments). Items other
//! specifications add to those classes, items of other classes, items and
//! sets the registers do not know (dark metadata, §6.7) are not checked.
//! Neither are sets of another local set form than 2-byte tags and
//! lengths.

use regxml_dict::definition::TypeDefinition;
use regxml_dict::{Definition, DefinitionResolver, MetaDictionary};
use smpte_klv::LocalSet;
use smpte_types::Auid;

use crate::catalogue::st377_1::St377_1Edition;

/// The byte 15 of the keys of the sets of Table 17 (byte 14 01h), the
/// same in the 2011 and 2019 editions.
const TABLE_17: [u8; 27] = [
    0x2f, 0x30, 0x18, 0x23, 0x36, 0x37, 0x3b, 0x39, 0x3a, 0x0f, 0x11, 0x14, 0x41, 0x45, 0x09, 0x60,
    0x25, 0x27, 0x28, 0x29, 0x42, 0x43, 0x44, 0x32, 0x33, 0x61, 0x62,
];

/// Items the registers give a class of ST 377-1 (or one it derives
/// from) that the set tables of every edition leave out: AAF properties,
/// the SMPTE 377M-2004 Byte Order, and items other specifications add.
const NOT_IN_TABLES: [&str; 36] = [
    "ByteOrder",
    "Dictionary",
    "APP_VTRErrorCount",
    "APP_PSEFailureCount",
    "APP_DigiBetaDropoutCount",
    "APP_TimecodeBreakCount",
    "Specification_Identifiers",
    "ConformsToSpecifications",
    "EssenceStream",
    "SampleIndex",
    "MarkIn",
    "MarkOut",
    "UserPosition",
    "FadeInLength",
    "FadeInType",
    "FadeOutLength",
    "FadeOutType",
    "ActiveHeight",
    "ActiveWidth",
    "ActiveXOffset",
    "ActiveYOffset",
    "AlternativeCenterCuts",
    "MasteringDisplayPrimaries",
    "MasteringDisplayWhitePointChromaticity",
    "MasteringDisplayMaximumLuminance",
    "MasteringDisplayMinimumLuminance",
    "ReferenceAudioAlignmentLevel",
    "ReferenceImageEditRate",
    "PackageUserComments",
    "PackageKLVData",
    "PackageAttributes",
    "PackageUsage",
    "ComponentKLVData",
    "ComponentUserComments",
    "ComponentAttributes",
    "AnnotationSource",
];

/// Items Amendment 1:2012 (Source Clip) and Amendment 2:2012 (Preface,
/// Essence Container Data) add, which the 2011 edition without them does
/// not have.
const AMENDMENTS: [&str; 7] = [
    "ChannelIDs",
    "MonoSourceTrackIDs",
    "IsRIPPresent",
    "PrecedingIndexTable",
    "FollowingIndexTable",
    "IsSparse",
    "SingularPartitionUsage",
];

/// The ProductReleaseType enumeration: the Release value of a
/// ProductVersion, a UInt16 in ST 377-1 §4.3 that the registers base on
/// UInt8.
const PRODUCT_RELEASE_TYPE: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x04, 0x01, 0x01, 0x02, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
];

/// What the length of an item's value has to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    /// A value of this many bytes.
    Fixed(usize),
    /// An Array or Batch (§4.3) of elements of this many bytes.
    Array(usize),
}

/// What is wrong with the length of an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Mismatch {
    /// A value of a fixed-size type that is `len` bytes, not `want`.
    Fixed { len: usize, want: usize },
    /// An Array or Batch shorter than its 8-byte header.
    NoHeader { len: usize },
    /// An Array or Batch whose header gives elements of `size` bytes where
    /// its type's are `want`.
    ElementSize { size: u32, want: usize },
    /// An Array or Batch whose header (`count` elements of `size` bytes)
    /// does not add up to its length.
    Count { count: u32, size: u32, len: usize },
}

/// An item whose length does not fit its type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemLength {
    /// The class of the set, by its register symbol.
    pub class: String,
    /// The InstanceUID of the set, when it has one.
    pub instance: Option<[u8; 16]>,
    /// The item, by its register symbol.
    pub item: String,
    /// The item's type, by its register symbol.
    pub type_name: String,
    pub mismatch: Mismatch,
}

fn ul_bytes(a: &Auid) -> Option<[u8; 16]> {
    a.as_ul().map(|u| *u.as_bytes())
}

/// The classes of the sets of ST 377-1 Table 17 and every class they
/// derive from (the abstract groups of Table 19, and the abstract classes
/// the registers put between them, such as Source Reference).
pub(crate) fn st377_1_classes(dict: &MetaDictionary) -> Vec<[u8; 16]> {
    let mut out = Vec::new();
    for b in TABLE_17 {
        let mut class = match dict.get_definition(&Auid::from_bytes(class_key(b))) {
            Some(Definition::Class(c)) => Some(c),
            _ => None,
        };
        // The class hierarchy is a few levels deep; the bound guards a cycle.
        for _ in 0..32 {
            let Some(c) = class else { break };
            if let Some(k) = ul_bytes(&c.identification).map(|k| unversioned(&k)) {
                if !out.contains(&k) {
                    out.push(k);
                }
            }
            class = match c.parent_class.as_ref().and_then(|p| dict.get_definition(p)) {
                Some(Definition::Class(parent)) => Some(parent),
                _ => None,
            };
        }
    }
    out
}

/// The key of the class of Table 17 with byte 15 `b`.
fn class_key(b: u8) -> [u8; 16] {
    [
        0x06, 0x0e, 0x2b, 0x34, 0x02, 0x7f, 0x01, 0x01, 0x0d, 0x01, 0x01, 0x01, 0x01, 0x01, b, 0x00,
    ]
}

/// Whether the property `symbol` of a class of ST 377-1 is in the set
/// tables of edition `ed`.
fn in_tables(symbol: &str, ed: St377_1Edition) -> bool {
    !NOT_IN_TABLES.contains(&symbol)
        && !(ed == St377_1Edition::V2011 && AMENDMENTS.contains(&symbol))
}

fn type_of<'d>(dict: &'d MetaDictionary, id: &Auid) -> Option<&'d TypeDefinition> {
    match dict.get_definition(id) {
        Some(Definition::Type(t)) => Some(t),
        _ => None,
    }
}

/// The size in bytes of a value of type `t`, when the type fixes it.
pub(crate) fn fixed_size(dict: &MetaDictionary, t: &TypeDefinition) -> Option<usize> {
    fixed_size_at(dict, t, 0)
}

fn fixed_size_at(dict: &MetaDictionary, t: &TypeDefinition, depth: u8) -> Option<usize> {
    // Types nest a few levels deep; the bound guards a cycle.
    if depth > 16 {
        return None;
    }
    let of = |id: &Auid| type_of(dict, id).and_then(|t| fixed_size_at(dict, t, depth + 1));
    match t {
        TypeDefinition::Integer(d) => Some(usize::from(d.size)),
        TypeDefinition::Float(d) => Some(usize::from(d.size)),
        TypeDefinition::Enumeration(d) => {
            if ul_bytes(&d.identification).map(|k| unversioned(&k))
                == Some(unversioned(&PRODUCT_RELEASE_TYPE))
            {
                Some(2)
            } else {
                of(&d.element_type)
            }
        }
        // A UL (§4.2).
        TypeDefinition::ExtendibleEnumeration(_) => Some(16),
        // An InstanceUID, or the AUID of a definition.
        TypeDefinition::StrongReference(_) | TypeDefinition::WeakReference(_) => Some(16),
        TypeDefinition::Rename(d) => of(&d.renamed_type),
        TypeDefinition::Record(d) => d
            .members
            .iter()
            .try_fold(0usize, |n, m| n.checked_add(of(&m.field_type)?)),
        TypeDefinition::FixedArray(d) => {
            of(&d.element_type)?.checked_mul(usize::try_from(d.element_count).ok()?)
        }
        // Strings, opaque and indirect values, streams, arrays and batches.
        TypeDefinition::Character(_)
        | TypeDefinition::String(_)
        | TypeDefinition::Opaque(_)
        | TypeDefinition::Indirect(_)
        | TypeDefinition::Stream(_)
        | TypeDefinition::LensSerialFloat(_)
        | TypeDefinition::Set(_)
        | TypeDefinition::VariableArray(_) => None,
    }
}

/// What the length of a value of type `t` has to be; `None` when the type
/// does not fix it.
pub(crate) fn shape(dict: &MetaDictionary, t: &TypeDefinition) -> Option<Shape> {
    let mut t = t;
    for _ in 0..16 {
        match t {
            TypeDefinition::Rename(d) => t = type_of(dict, &d.renamed_type)?,
            _ => break,
        }
    }
    if let Some(n) = fixed_size(dict, t) {
        return Some(Shape::Fixed(n));
    }
    let (element, raw_bytes) = match t {
        TypeDefinition::Set(d) => (&d.element_type, false),
        // An array of bytes is the bytes, without a header (a DataValue).
        TypeDefinition::VariableArray(d) => (&d.element_type, true),
        _ => return None,
    };
    let size = fixed_size(dict, type_of(dict, element)?)?;
    if raw_bytes && size == 1 {
        return None;
    }
    Some(Shape::Array(size))
}

/// What is wrong with a value of `len` bytes, `value`, of shape `shape`.
pub(crate) fn mismatch(shape: Shape, value: &[u8]) -> Option<Mismatch> {
    let len = value.len();
    match shape {
        Shape::Fixed(want) => (len != want).then_some(Mismatch::Fixed { len, want }),
        Shape::Array(want) => {
            let Some(head) = value.get(..8) else {
                return Some(Mismatch::NoHeader { len });
            };
            let count = u32::from_be_bytes([head[0], head[1], head[2], head[3]]);
            let size = u32::from_be_bytes([head[4], head[5], head[6], head[7]]);
            // No elements: 8 bytes is 8+16n with n = 0, and the element
            // length describes no element (writers put 0 there).
            if count == 0 && len == 8 {
                return None;
            }
            if usize::try_from(size).ok() != Some(want) {
                return Some(Mismatch::ElementSize { size, want });
            }
            let body = usize::try_from(count)
                .ok()
                .and_then(|c| c.checked_mul(want));
            (body != Some(len - 8)).then_some(Mismatch::Count { count, size, len })
        }
    }
}

fn unversioned(k: &[u8; 16]) -> [u8; 16] {
    let mut k = *k;
    k[7] = 0;
    k
}

/// The items of the ST 377-1 classes in `sets` whose length does not fit
/// their type, under edition `ed`. Sets of classes the registers do not
/// know are not read.
pub(crate) fn item_lengths(
    dict: &MetaDictionary,
    sets: &[LocalSet],
    ed: St377_1Edition,
) -> Vec<ItemLength> {
    let classes = st377_1_classes(dict);
    let mut out = Vec::new();
    for set in sets {
        let Some(class) = set_class(dict, &set.key) else {
            continue;
        };
        let instance = super::essence_component::set_instance_uid(set);
        for item in &set.items {
            let Some(Definition::Property(p)) = dict.get_definition(&item.key) else {
                continue;
            };
            let member_of = ul_bytes(&p.member_of).map(|k| unversioned(&k));
            if !member_of.is_some_and(|k| classes.contains(&k)) || !in_tables(&p.symbol, ed) {
                continue;
            }
            let Some(t) = type_of(dict, &p.property_type) else {
                continue;
            };
            let Some(m) = shape(dict, t).and_then(|s| mismatch(s, &item.value)) else {
                continue;
            };
            out.push(ItemLength {
                class: class.clone(),
                instance,
                item: p.symbol.clone(),
                type_name: t.symbol().to_string(),
                mismatch: m,
            });
        }
    }
    out
}

/// The class symbol of a set key the registers know.
fn set_class(dict: &MetaDictionary, key: &Auid) -> Option<String> {
    let k = ul_bytes(key)?;
    let mut class_key = k;
    class_key[5] = 0x7f;
    match dict
        .get_definition(key)
        .or_else(|| dict.get_definition(&Auid::from_bytes(class_key)))
    {
        Some(Definition::Class(c)) => Some(c.symbol.clone()),
        _ => None,
    }
}

/// The text of a finding: what the item is and what its type needs.
pub(crate) fn describe(f: &ItemLength) -> String {
    let bytes = |n: usize| {
        if n == 1 {
            "1 byte".to_string()
        } else {
            format!("{n} bytes")
        }
    };
    let what = format!("The {} item of a {} set", f.item, f.class);
    match &f.mismatch {
        Mismatch::Fixed { len, want } => format!(
            "{what} is {}; its type {} needs {}.",
            bytes(*len),
            f.type_name,
            bytes(*want)
        ),
        Mismatch::NoHeader { len } => format!(
            "{what} is {}, too short for the 8-byte header of its type {}.",
            bytes(*len),
            f.type_name
        ),
        Mismatch::ElementSize { size, want } => format!(
            "{what} says its elements are {} each; the elements of its type {} are {}.",
            bytes(*size as usize),
            f.type_name,
            bytes(*want)
        ),
        Mismatch::Count { count, size, len } => format!(
            "{what} is {}, but its header says {count} elements of {} (8 + {count} × {size} bytes).",
            bytes(*len),
            bytes(*size as usize),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict() -> &'static MetaDictionary {
        crate::mxf::metadata::dictionaries().expect("registers")
    }

    fn type_named(symbol: &str) -> &'static TypeDefinition {
        match dict().get_definition_by_symbol(symbol) {
            Some(Definition::Type(t)) => t,
            other => panic!("{symbol}: {other:?}"),
        }
    }

    fn shape_of(symbol: &str) -> Option<Shape> {
        shape(dict(), type_named(symbol))
    }

    #[test]
    fn integers_enumerations_and_booleans_have_their_size() {
        assert_eq!(shape_of("UInt8"), Some(Shape::Fixed(1)));
        assert_eq!(shape_of("UInt16"), Some(Shape::Fixed(2)));
        assert_eq!(shape_of("Int32"), Some(Shape::Fixed(4)));
        assert_eq!(shape_of("UInt64"), Some(Shape::Fixed(8)));
        assert_eq!(shape_of("Boolean"), Some(Shape::Fixed(1)));
        assert_eq!(shape_of("LayoutType"), Some(Shape::Fixed(1)));
        assert_eq!(shape_of("LengthType"), Some(Shape::Fixed(8)));
        assert_eq!(shape_of("PositionType"), Some(Shape::Fixed(8)));
        assert_eq!(shape_of("VersionType"), Some(Shape::Fixed(2)));
    }

    #[test]
    fn records_and_fixed_arrays_add_up() {
        assert_eq!(shape_of("Rational"), Some(Shape::Fixed(8)));
        assert_eq!(shape_of("TimeStamp"), Some(Shape::Fixed(8)));
        // Five UInt16 (§4.3), the Release value included.
        assert_eq!(shape_of("ProductVersionType"), Some(Shape::Fixed(10)));
        assert_eq!(shape_of("UUID"), Some(Shape::Fixed(16)));
        assert_eq!(shape_of("AUID"), Some(Shape::Fixed(16)));
        assert_eq!(shape_of("PackageIDType"), Some(Shape::Fixed(32)));
        assert_eq!(shape_of("RGBALayout"), Some(Shape::Fixed(16)));
    }

    #[test]
    fn arrays_and_batches_have_an_element_size() {
        assert_eq!(shape_of("AUIDSet"), Some(Shape::Array(16)));
        assert_eq!(shape_of("UInt32Set"), Some(Shape::Array(4)));
        assert_eq!(shape_of("Int32Array"), Some(Shape::Array(4)));
        // Bytes: no header.
        assert_eq!(shape_of("DataValue"), None);
        assert_eq!(shape_of("UTF16String"), None);
    }

    #[test]
    fn a_fixed_value_of_another_length_is_reported() {
        assert_eq!(mismatch(Shape::Fixed(2), &[1, 3]), None);
        assert_eq!(
            mismatch(Shape::Fixed(2), &[1]),
            Some(Mismatch::Fixed { len: 1, want: 2 })
        );
        assert_eq!(
            mismatch(Shape::Fixed(16), &[0; 17]),
            Some(Mismatch::Fixed { len: 17, want: 16 })
        );
    }

    #[test]
    fn an_array_header_is_compared_with_the_length() {
        let array = |count: u32, size: u32, body: usize| {
            let mut v = count.to_be_bytes().to_vec();
            v.extend(size.to_be_bytes());
            v.extend(vec![0; body]);
            v
        };
        assert_eq!(mismatch(Shape::Array(16), &array(2, 16, 32)), None);
        assert_eq!(mismatch(Shape::Array(16), &array(0, 16, 0)), None);
        // An empty batch whose header gives no element length.
        assert_eq!(mismatch(Shape::Array(16), &array(0, 0, 0)), None);
        assert_eq!(
            mismatch(Shape::Array(16), &array(0, 0, 16)),
            Some(Mismatch::ElementSize { size: 0, want: 16 })
        );
        assert_eq!(
            mismatch(Shape::Array(16), &[0; 7]),
            Some(Mismatch::NoHeader { len: 7 })
        );
        assert_eq!(
            mismatch(Shape::Array(16), &array(2, 8, 16)),
            Some(Mismatch::ElementSize { size: 8, want: 16 })
        );
        assert_eq!(
            mismatch(Shape::Array(16), &array(3, 16, 32)),
            Some(Mismatch::Count {
                count: 3,
                size: 16,
                len: 40
            })
        );
        assert_eq!(
            mismatch(Shape::Array(4), &array(u32::MAX, 4, 4)),
            Some(Mismatch::Count {
                count: u32::MAX,
                size: 4,
                len: 12
            })
        );
    }

    #[test]
    fn st377_1_classes_are_those_of_table_17_and_their_parents() {
        let classes = st377_1_classes(dict());
        let has = |b: u8| classes.contains(&unversioned(&class_key(b)));
        // Preface, Interchange Object (A.1), Generic Package (B.1),
        // Structural Component (B.8).
        assert!(has(0x2f) && has(0x01) && has(0x34) && has(0x02));
        // JPEG 2000 Picture Sub-Descriptor (ST 422), WAVE descriptor (ST 382).
        assert!(!has(0x5a) && !has(0x48));
    }

    #[test]
    fn items_are_those_of_the_editions_tables() {
        use St377_1Edition::{V2011Am1Am2, V2011, V2019};
        for ed in [V2011, V2011Am1Am2, V2019] {
            assert!(in_tables("FormatVersion", ed));
            // ST 2067-21 adds it to the Generic Picture Essence Descriptor.
            assert!(!in_tables("MasteringDisplayPrimaries", ed));
            // SMPTE 377M-2004 only.
            assert!(!in_tables("ByteOrder", ed));
        }
        // Amendment 2 (Preface) and Amendment 1 (Source Clip).
        assert!(!in_tables("IsRIPPresent", V2011));
        assert!(in_tables("IsRIPPresent", V2011Am1Am2));
        assert!(!in_tables("ChannelIDs", V2011));
        assert!(in_tables("ChannelIDs", V2019));
        // Every name of the lists is a property of the registers.
        for symbol in NOT_IN_TABLES.iter().chain(&AMENDMENTS) {
            assert!(
                matches!(
                    dict().get_definition_by_symbol(symbol),
                    Some(Definition::Property(_))
                ),
                "{symbol}"
            );
        }
    }

    /// Every ST 377-1 item of the registers with the shape its type gives:
    /// `cargo test -p imferno-core item_lengths::tests::dump -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn dump() {
        let d = dict();
        for k in st377_1_classes(d) {
            let Some(Definition::Class(c)) = d.get_definition(&Auid::from_bytes(k)) else {
                continue;
            };
            for m in d.get_members_of(c) {
                let Some(Definition::Property(p)) = d.get_definition(&m) else {
                    continue;
                };
                let t = type_of(d, &p.property_type);
                println!(
                    "{}\t{}\t{}\t{:?}\t{:?}",
                    c.symbol,
                    p.symbol,
                    t.map_or("?", |t| t.symbol()),
                    t.and_then(|t| shape(d, t)),
                    [
                        St377_1Edition::V2011,
                        St377_1Edition::V2011Am1Am2,
                        St377_1Edition::V2019
                    ]
                    .map(|ed| in_tables(&p.symbol, ed))
                );
            }
        }
    }
}
