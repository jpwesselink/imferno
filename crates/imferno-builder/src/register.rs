//! The SMPTE registers (Groups, Elements, Labels) imferno embeds, read once:
//! every UL and static local tag the builder writes comes from here, looked
//! up by its register symbol.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::klv::Ul;

const GROUPS: &str = include_str!("../../imferno-core/resources/registers/Groups.xml");
const ELEMENTS: &str = include_str!("../../imferno-core/resources/registers/Elements.xml");
const LABELS: &str = include_str!("../../imferno-core/resources/registers/Labels.xml");

/// The SMPTE registers the builder takes its ULs and local tags from.
pub struct Register {
    groups: HashMap<String, Ul>,
    elements: HashMap<String, Ul>,
    labels: HashMap<String, Ul>,
    /// Static local tag by element UL (version byte cleared).
    tags: HashMap<[u8; 16], u16>,
}

/// The registers, read on first use.
pub fn register() -> &'static Register {
    static CELL: OnceLock<Register> = OnceLock::new();
    CELL.get_or_init(Register::load)
}

fn entries(xml: &str) -> impl Iterator<Item = &str> {
    xml.split("<Entry>")
        .skip(1)
        .map(|e| match e.find("</Entry>") {
            Some(end) => &e[..end],
            None => e,
        })
}

fn tag_text<'a>(s: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = s.find(&open)? + open.len();
    let end = s[start..].find(&close)? + start;
    Some(s[start..end].trim())
}

/// Clear the version byte (byte 8) of a UL, for matching.
pub(crate) fn unversioned(ul: &[u8; 16]) -> [u8; 16] {
    let mut k = *ul;
    k[7] = 0;
    k
}

impl Register {
    fn load() -> Self {
        let mut groups = HashMap::new();
        let mut tags = HashMap::new();
        for e in entries(GROUPS) {
            let head = e.split("<Contents>").next().unwrap_or(e);
            if let (Some(sym), Some(ul)) = (tag_text(head, "Symbol"), tag_text(head, "UL")) {
                if let Some(ul) = Ul::parse_urn(ul) {
                    groups.entry(sym.to_string()).or_insert(ul);
                }
            }
            if let Some(contents) = e.split("<Contents>").nth(1) {
                for rec in contents.split("<Record>").skip(1) {
                    let (Some(ul), Some(tag)) = (tag_text(rec, "UL"), tag_text(rec, "LocalTag"))
                    else {
                        continue;
                    };
                    if let (Some(ul), Ok(tag)) = (Ul::parse_urn(ul), u16::from_str_radix(tag, 16)) {
                        tags.entry(unversioned(&ul.0)).or_insert(tag);
                    }
                }
            }
        }
        let simple = |xml: &str| {
            let mut map = HashMap::new();
            for e in entries(xml) {
                if let (Some(sym), Some(ul)) = (tag_text(e, "Symbol"), tag_text(e, "UL")) {
                    if let Some(ul) = Ul::parse_urn(ul) {
                        map.entry(sym.to_string()).or_insert(ul);
                    }
                }
            }
            map
        };
        Register {
            groups,
            elements: simple(ELEMENTS),
            labels: simple(LABELS),
            tags,
        }
    }

    /// The register UL of the group (set or pack) `symbol`.
    pub fn group(&self, symbol: &str) -> Ul {
        *self
            .groups
            .get(symbol)
            .unwrap_or_else(|| panic!("group {symbol} is not in the SMPTE Groups register"))
    }

    /// The key of a local set of the group `symbol`: its register UL with
    /// byte 6 set to 53h (local set, 2-byte tags and lengths, ST 336).
    pub fn set_key(&self, symbol: &str) -> Ul {
        let mut ul = self.group(symbol);
        ul.0[5] = 0x53;
        ul
    }

    /// The key of a fixed-length pack of the group `symbol` (byte 6 05h).
    pub fn pack_key(&self, symbol: &str) -> Ul {
        let mut ul = self.group(symbol);
        ul.0[5] = 0x05;
        ul
    }

    /// The UL of the element `symbol`.
    pub fn element(&self, symbol: &str) -> Ul {
        *self
            .elements
            .get(symbol)
            .unwrap_or_else(|| panic!("element {symbol} is not in the SMPTE Elements register"))
    }

    /// Whether the Groups register has the group `symbol`.
    pub fn has_group(&self, symbol: &str) -> bool {
        self.groups.contains_key(symbol)
    }

    /// Whether the Elements register has the element `symbol`.
    pub fn has_element(&self, symbol: &str) -> bool {
        self.elements.contains_key(symbol)
    }

    /// The UL of the label `symbol`.
    pub fn label(&self, symbol: &str) -> Ul {
        *self
            .labels
            .get(symbol)
            .unwrap_or_else(|| panic!("label {symbol} is not in the SMPTE Labels register"))
    }

    /// The static local tag the Groups register gives the element `ul`.
    pub fn static_tag(&self, ul: &Ul) -> Option<u16> {
        self.tags.get(&unversioned(&ul.0)).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_up_symbols_and_tags() {
        let r = register();
        assert_eq!(
            r.set_key("Preface").to_string(),
            "060e2b34.02530101.0d010101.01012f00"
        );
        let iid = r.element("InstanceID");
        assert_eq!(r.static_tag(&iid), Some(0x3c0a));
        assert_eq!(
            r.label("MXFOP1aSingleItemSinglePackageUniTrackStreamInternal")
                .to_string(),
            "060e2b34.04010101.0d010201.01010100"
        );
    }
}
