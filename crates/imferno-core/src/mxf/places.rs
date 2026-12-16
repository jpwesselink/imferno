//! Where a finding about an MXF file is: the byte offset of the header
//! metadata set it names.
//!
//! A rule on the header metadata names the set it is about by its class
//! (the RegXML element name), in the `path` of its location (see
//! [`Location::mxf_set`]). After the checks of a file, [`Places::locate`]
//! turns that name into the byte offset of the set's key, found by its
//! InstanceUID in the partition the RegXML conversion read the header
//! metadata from (the footer partition, or the header partition when the
//! footer one has none). Header metadata the conversion refused is read for
//! its sets as written. A set that cannot be found gives the start of that
//! header metadata.
//!
//! Rules on partitions, index table segments, essence items and the Random
//! Index Pack know their offset and set it themselves.
//!
//! Only bytes the checks already read are read again: the partition packs
//! and the header metadata.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};

use crate::diagnostics::Location;

use super::metadata::MetadataPartition;
use super::partitions as parts;

/// The header metadata sets of one MXF file and where they are.
#[derive(Debug, Default)]
pub(crate) struct Places {
    /// Where the header partition pack starts.
    header_partition: Option<u64>,
    /// Start of the header metadata the RegXML was converted from.
    header_metadata: Option<u64>,
    /// The InstanceIDs (lowercase `urn:uuid:…`) of the sets of each class,
    /// in the order of the RegXML.
    sets: HashMap<String, Vec<String>>,
    /// Offset and length of each set by its InstanceID.
    located: HashMap<String, (u64, u64)>,
}

impl Places {
    /// The places of the MXF file `r` reads, its header metadata converted
    /// to `regxml` (`None` when it could not be) from the partition `used`.
    pub(crate) fn read<R: Read + Seek>(
        r: &mut R,
        regxml: Option<&str>,
        used: MetadataPartition,
    ) -> Self {
        let mut out = Places::default();
        let Ok(file_size) = r.seek(SeekFrom::End(0)) else {
            return out;
        };
        let Some(header_at) = r
            .rewind()
            .ok()
            .and_then(|_| smpte_mxf::seek_header_partition(r).ok())
            .filter(|at| *at < file_size)
        else {
            return out;
        };
        out.header_partition = Some(header_at);
        let Some(header) = parts::read_pack(r, header_at, file_size) else {
            return out;
        };
        let source = super::outline::used_footer(r, &header, used, &[], file_size);
        let source = source.as_ref().unwrap_or(&header);
        if source.header_byte_count == 0 {
            return out;
        }
        out.header_metadata = Some(source.end);
        out.sets = match regxml {
            Some(xml) => by_class(sets_of(xml)),
            // Header metadata the conversion refused: its sets as written.
            None => by_class(
                super::essence_component::raw_nodes(r, source.at)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|n| (n.class, super::outline::uuid_text(&n.instance)))
                    .collect(),
            ),
        };
        out.located = super::outline::locate_sets(
            r,
            source.end,
            source
                .end
                .saturating_add(source.header_byte_count)
                .min(file_size),
        );
        out
    }

    /// Where the header metadata the RegXML is converted from starts.
    pub(crate) fn header_metadata(&self) -> Option<u64> {
        self.header_metadata
    }

    /// Where the header partition pack starts, when found.
    pub(crate) fn header_partition(&self) -> Option<u64> {
        self.header_partition
    }

    /// The offset of the set `path` names: `Class`, `Class[n]` (the n-th,
    /// from 1, of that class in the RegXML) or `Class[InstanceID=urn:uuid:…]`.
    fn set_offset(&self, path: &str) -> Option<u64> {
        let (class, which) = match path.split_once('[') {
            Some((c, rest)) => (c, Some(rest.strip_suffix(']')?)),
            None => (path, None),
        };
        let of_class = || self.sets.get(class);
        let instance = match which {
            Some(w) if w.starts_with("InstanceID=") => {
                w["InstanceID=".len()..].to_ascii_lowercase()
            }
            Some(n) => {
                let n: usize = n.parse().ok()?;
                of_class()?.get(n.checked_sub(1)?)?.clone()
            }
            None => of_class()?.first()?.clone(),
        };
        self.located.get(&instance).map(|(at, _)| *at)
    }

    /// Give `loc` (a finding about this file) the offset of the set its
    /// path names, or the start of the header metadata when that set is
    /// not found. A location with an offset or no path is left as it is.
    /// A path by InstanceID is shortened to the class.
    pub(crate) fn locate(&self, loc: &mut Location) {
        if loc.offset.is_some() || loc.line.is_some() {
            return;
        }
        let Some(path) = loc.path.as_deref() else {
            return;
        };
        loc.offset = self.set_offset(path).or(self.header_metadata);
        if let Some((class, _)) = path
            .split_once("[InstanceID=")
            .map(|(c, rest)| (c.to_string(), rest))
        {
            loc.path = Some(class);
        }
    }
}

/// The class of the File Descriptor of a RegXML document (the set the
/// first EssenceDescription holds), to name it in a location; the Source
/// Package that should hold it when there is none.
pub(crate) fn file_descriptor(regxml: &str) -> String {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(regxml);
    let mut inside = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name().into_inner().to_string();
                if inside {
                    return name;
                }
                inside = name == "EssenceDescription";
            }
            Ok(Event::Empty(e)) if inside => {
                return e.local_name().into_inner().to_string();
            }
            Ok(Event::Eof) | Err(_) => return "SourcePackage".to_string(),
            Ok(_) => {}
        }
    }
}

/// The InstanceIDs of the sets of each class, in the order given.
fn by_class(sets: Vec<(String, String)>) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for (class, instance) in sets {
        out.entry(class).or_default().push(instance);
    }
    out
}

/// Class and InstanceID of each set of a RegXML document (Preface root),
/// in document order. Even depths are sets (the root, and each value of a
/// strong reference property); odd depths their properties. A value
/// without an InstanceID (an item of an array) is not a set.
fn sets_of(regxml: &str) -> Vec<(String, String)> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(regxml);
    // Per open element: its name, and for a set its index in `found`.
    let mut stack: Vec<(String, Option<usize>)> = Vec::new();
    let mut found: Vec<(String, Option<String>)> = Vec::new();
    let mut text = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name().into_inner().to_string();
                let set = stack.len().is_multiple_of(2).then(|| {
                    found.push((name.clone(), None));
                    found.len() - 1
                });
                stack.push((name, set));
                text.clear();
            }
            Ok(Event::Text(t)) => {
                if text.len() < 128 {
                    let s: &str = &t;
                    text.push_str(s);
                }
            }
            Ok(Event::End(_)) => {
                let Some((name, _)) = stack.pop() else { break };
                // A property (odd depth) of the set below it.
                if name == "InstanceID" && !stack.len().is_multiple_of(2) {
                    if let Some(i) = stack.last().and_then(|(_, s)| *s) {
                        found[i].1 = Some(text.trim().to_ascii_lowercase());
                    }
                }
                text.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    found
        .into_iter()
        .filter_map(|(c, i)| Some((c, i?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<Preface><InstanceID>urn:uuid:00000000-0000-0000-0000-000000000001</InstanceID>
<ContentStorageObject><ContentStorage><InstanceID>urn:uuid:00000000-0000-0000-0000-000000000002</InstanceID>
<Packages><SourcePackage><InstanceID>urn:uuid:00000000-0000-0000-0000-000000000003</InstanceID>
<EssenceDescription><CDCIDescriptor><InstanceID>URN:UUID:00000000-0000-0000-0000-000000000004</InstanceID>
<SubDescriptors><Sub><InstanceID>urn:uuid:00000000-0000-0000-0000-000000000005</InstanceID></Sub>
<Sub><InstanceID>urn:uuid:00000000-0000-0000-0000-000000000006</InstanceID></Sub></SubDescriptors>
</CDCIDescriptor></EssenceDescription></SourcePackage></Packages></ContentStorage></ContentStorageObject>
<EssenceContainers><AUID>urn:smpte:ul:060e2b34.04010101.0d010301.020c0100</AUID></EssenceContainers>
</Preface>"#;

    fn places() -> Places {
        let ids = |n: u8| format!("urn:uuid:00000000-0000-0000-0000-00000000000{n}");
        Places {
            header_partition: Some(0),
            header_metadata: Some(1000),
            sets: by_class(sets_of(XML)),
            located: (1..=6)
                .map(|n| (ids(n), (1000 + 100 * u64::from(n), 50)))
                .collect(),
        }
    }

    #[test]
    fn sets_are_read_in_document_order_without_array_items() {
        let classes: Vec<String> = sets_of(XML).into_iter().map(|(c, _)| c).collect();
        assert_eq!(
            classes,
            [
                "Preface",
                "ContentStorage",
                "SourcePackage",
                "CDCIDescriptor",
                "Sub",
                "Sub"
            ]
        );
    }

    #[test]
    fn a_set_is_found_by_class_position_or_instance() {
        let p = places();
        let at = |path: &str| {
            let mut loc = Location::mxf_set("a.mxf", path);
            p.locate(&mut loc);
            (loc.offset, loc.path.unwrap_or_default())
        };
        assert_eq!(at("CDCIDescriptor"), (Some(1400), "CDCIDescriptor".into()));
        assert_eq!(at("Sub"), (Some(1500), "Sub".into()));
        assert_eq!(at("Sub[2]"), (Some(1600), "Sub[2]".into()));
        assert_eq!(
            at("Sub[InstanceID=urn:uuid:00000000-0000-0000-0000-000000000006]"),
            (Some(1600), "Sub".into())
        );
        // Not there: the start of the header metadata.
        assert_eq!(at("Sub[3]"), (Some(1000), "Sub[3]".into()));
        assert_eq!(at("RGBADescriptor"), (Some(1000), "RGBADescriptor".into()));
    }

    #[test]
    fn a_location_with_an_offset_or_without_a_path_is_kept() {
        let p = places();
        let mut loc = Location::at_offset("a.mxf", 7);
        loc.path = Some("Preface".into());
        p.locate(&mut loc);
        assert_eq!(loc.offset, Some(7));
        let mut loc = Location::new().with_file("a.mxf".into());
        p.locate(&mut loc);
        assert_eq!(loc.offset, None);
    }

    /// A footer partition whose header metadata has no Primer Pack: the
    /// conversion reads the header partition, and the sets are found there,
    /// not in the footer partition's copy.
    #[test]
    fn sets_are_found_in_the_partition_the_conversion_read() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/mxf/audio1.mxf");
        let mut bytes = std::fs::read(path).unwrap();
        let size = bytes.len() as u64;
        let header = parts::read_pack(&mut std::io::Cursor::new(&bytes), 0, size).unwrap();
        let footer =
            parts::read_pack(&mut std::io::Cursor::new(&bytes), header.footer, size).unwrap();
        assert!(
            footer.header_byte_count > 0,
            "the fixture has a footer copy"
        );
        // The footer's Primer Pack becomes a fill item.
        const PRIMER: [u8; 13] = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01,
        ];
        let start = usize::try_from(footer.end).unwrap();
        let at = start
            + bytes[start..]
                .windows(16)
                .position(|w| w[..13] == PRIMER && w[13] == 0x05)
                .unwrap();
        bytes[at..at + 16].copy_from_slice(&[
            0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x02, 0x03, 0x01, 0x02, 0x10, 0x01, 0x00,
            0x00, 0x00,
        ]);
        let mut r = std::io::Cursor::new(&bytes);
        let (xml, used) =
            crate::mxf::metadata::regxml_with_partition_fallback(&mut r, regxml::RootMode::Preface);
        let xml = xml.expect("the header partition converts");
        assert_eq!(used, MetadataPartition::Header);
        let p = Places::read(&mut r, Some(&xml), used);
        assert_eq!(p.header_metadata(), Some(header.end));
        let mut loc = Location::mxf_set("a.mxf", "Preface");
        p.locate(&mut loc);
        let preface = loc.offset.unwrap();
        assert!(
            preface > header.end && preface < header.end + header.header_byte_count,
            "Preface at {preface}, in the header partition's header metadata"
        );
    }
}
