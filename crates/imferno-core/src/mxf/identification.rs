//! ST 2067-2 Track File identification read from the RegXML produced by
//! `mxf::metadata`: the Package UID of the Top-level File Package.
//!
//! ST 2067-2 §6.5 equates a CPL TrackFileId with the material number of
//! that Package UID, and 2013 §7.2 Table 18 / 2016, 2020 §7.3.1 Table 19
//! the Packing List Asset Id of a Track File; §5.1.5 fixes the UMID form.
//!
//! The Top-level File Package is the File Package (RegXML `SourcePackage`)
//! that the Material Package's Source Clips reference (ST 377-1: the
//! Material Package is the output timeline, the File Packages it
//! references are the top-level ones). One linear pass over the RegXML.

use quick_xml::events::Event;

/// The first 16 bytes of an ST 2067-2 §5.1.5 Package UID: basic UMID
/// label, byte 11 0Fh (unidentified material), byte 12 20h (UUID/UL
/// material number, undefined instance method), length 13h, instance 0.
pub const IMF_UMID_PREFIX: [u8; 16] = [
    0x06, 0x0a, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x05, 0x01, 0x01, 0x0f, 0x20, 0x13, 0x00, 0x00, 0x00,
];

/// The Top-level File Package of a Track File, as far as it can be told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TopLevelPackage {
    /// Exactly one File Package referenced by the Material Package.
    One(Umid),
    /// None could be found (no Material Package, or it references no File
    /// Package in the file, or a Package UID did not parse).
    NotFound,
    /// The Material Package references more than one File Package.
    Several(Vec<Umid>),
}

/// A 32-byte basic UMID (ST 330).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Umid(pub [u8; 32]);

impl Umid {
    /// Parse the RegXML form `urn:smpte:umid:060a2b34.01010105.…` (64 hex
    /// digits in eight dot-separated groups).
    pub fn parse(s: &str) -> Option<Umid> {
        let hex = s.trim().strip_prefix("urn:smpte:umid:")?;
        let mut bytes = [0u8; 32];
        let mut n = 0usize;
        let mut high: Option<u8> = None;
        for c in hex.chars() {
            if c == '.' {
                continue;
            }
            let v = c.to_digit(16)? as u8;
            match high.take() {
                None => high = Some(v),
                Some(h) => {
                    *bytes.get_mut(n)? = (h << 4) | v;
                    n += 1;
                }
            }
        }
        (n == 32 && high.is_none()).then_some(Umid(bytes))
    }

    /// The material number (bytes 17-32) as a UUID.
    pub fn material_number(&self) -> uuid::Uuid {
        let mut m = [0u8; 16];
        m.copy_from_slice(&self.0[16..]);
        uuid::Uuid::from_bytes(m)
    }

    /// Whether the first 16 bytes are those §5.1.5 requires.
    pub fn has_imf_form(&self) -> bool {
        self.0[..16] == IMF_UMID_PREFIX
    }

    fn is_zero(&self) -> bool {
        self.0.iter().all(|b| *b == 0)
    }
}

impl std::fmt::Display for Umid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "urn:smpte:umid:")?;
        for (i, chunk) in self.0.chunks(4).enumerate() {
            if i > 0 {
                write!(f, ".")?;
            }
            for b in chunk {
                write!(f, "{b:02x}")?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Capture {
    FilePackageId,
    MaterialSourceId,
}

/// Find the Top-level File Package in a Preface RegXML document.
pub fn top_level_file_package(regxml: &str) -> TopLevelPackage {
    let mut reader = quick_xml::Reader::from_str(regxml);
    let mut stack: Vec<String> = Vec::new();
    // Depth (stack length) of the enclosing MaterialPackage, if any.
    let mut in_material: Option<usize> = None;
    let mut capture: Option<Capture> = None;
    let mut text = String::new();
    let mut file_packages: Vec<Umid> = Vec::new();
    let mut referenced: Vec<Umid> = Vec::new();
    let mut unparsed = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name().into_inner().to_string();
                let parent = stack.last().map(String::as_str);
                capture = match (name.as_str(), parent) {
                    ("PackageID", Some("SourcePackage")) => Some(Capture::FilePackageId),
                    ("SourcePackageID", _) if in_material.is_some() => {
                        Some(Capture::MaterialSourceId)
                    }
                    _ => None,
                };
                text.clear();
                if name == "MaterialPackage" && in_material.is_none() {
                    in_material = Some(stack.len());
                }
                stack.push(name);
            }
            Ok(Event::Text(t)) => {
                if capture.is_some() {
                    text.push_str(&t);
                }
            }
            Ok(Event::End(_)) => {
                if let Some(kind) = capture.take() {
                    match Umid::parse(&text) {
                        Some(u) if u.is_zero() => {}
                        Some(u) => match kind {
                            Capture::FilePackageId => file_packages.push(u),
                            Capture::MaterialSourceId => referenced.push(u),
                        },
                        None => unparsed = true,
                    }
                }
                stack.pop();
                if in_material == Some(stack.len()) {
                    in_material = None;
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }

    let referenced: std::collections::HashSet<Umid> = referenced.into_iter().collect();
    let mut top: Vec<Umid> = Vec::new();
    for p in file_packages {
        if referenced.contains(&p) && !top.contains(&p) {
            top.push(p);
        }
    }
    match top.len() {
        0 => TopLevelPackage::NotFound,
        1 if !unparsed => TopLevelPackage::One(top[0]),
        1 => TopLevelPackage::NotFound,
        _ => TopLevelPackage::Several(top),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UMID: &str =
        "urn:smpte:umid:060a2b34.01010105.01010f20.13000000.2d74e41a.176141d2.783ad3e5.ce3e3eb0";

    fn preface(file_ids: &[&str], material_refs: &[&str]) -> String {
        let files: String = file_ids
            .iter()
            .map(|id| {
                format!(
                    "<r:SourcePackage><r:PackageID>{id}</r:PackageID><r:PackageTracks>\
                     <r:TimelineTrack><r:TrackSegment><r:Sequence><r:ComponentObjects>\
                     <r:SourceClip><r:SourcePackageID>urn:smpte:umid:00000000.00000000.\
                     00000000.00000000.00000000.00000000.00000000.00000000</r:SourcePackageID>\
                     </r:SourceClip></r:ComponentObjects></r:Sequence></r:TrackSegment>\
                     </r:TimelineTrack></r:PackageTracks></r:SourcePackage>"
                )
            })
            .collect();
        let clips: String = material_refs
            .iter()
            .map(|id| {
                format!("<r:SourceClip><r:SourcePackageID>{id}</r:SourcePackageID></r:SourceClip>")
            })
            .collect();
        format!(
            "<r:Preface xmlns:r=\"urn:x\"><r:ContentStorage><r:Packages>{files}\
             <r:MaterialPackage><r:PackageID>urn:smpte:umid:060a2b34.01010105.01010f20.13000000.\
             60a7ae3a.f268481b.4862bf2d.4f8d46cb</r:PackageID><r:PackageTracks><r:TimelineTrack>\
             <r:TrackSegment><r:Sequence><r:ComponentObjects>{clips}</r:ComponentObjects>\
             </r:Sequence></r:TrackSegment></r:TimelineTrack></r:PackageTracks></r:MaterialPackage>\
             </r:Packages></r:ContentStorage></r:Preface>"
        )
    }

    #[test]
    fn umid_parses_and_gives_its_material_number() {
        let u = Umid::parse(UMID).unwrap();
        assert!(u.has_imf_form());
        assert_eq!(
            u.material_number().to_string(),
            "2d74e41a-1761-41d2-783a-d3e5ce3e3eb0"
        );
        assert_eq!(u.to_string(), UMID);
        assert!(Umid::parse("urn:smpte:umid:060a2b34").is_none());
        assert!(Umid::parse(&format!("{UMID}0")).is_none());
        assert!(Umid::parse(&UMID.replace("2d74", "2g74")).is_none());
    }

    #[test]
    fn the_file_package_the_material_package_references_is_top_level() {
        let other = UMID.replace("2d74e41a", "11111111");
        let xml = preface(&[UMID, &other], &[UMID]);
        assert_eq!(
            top_level_file_package(&xml),
            TopLevelPackage::One(Umid::parse(UMID).unwrap())
        );
    }

    #[test]
    fn no_or_several_top_level_packages_are_told_apart() {
        assert_eq!(
            top_level_file_package(&preface(&[UMID], &[])),
            TopLevelPackage::NotFound
        );
        let other = UMID.replace("2d74e41a", "11111111");
        assert!(matches!(
            top_level_file_package(&preface(&[UMID, &other], &[UMID, &other])),
            TopLevelPackage::Several(v) if v.len() == 2
        ));
        assert_eq!(
            top_level_file_package("not xml <"),
            TopLevelPackage::NotFound
        );
    }

    #[test]
    fn real_audio_track_file() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/mxf/audio1.mxf");
        let xml = crate::mxf::metadata::parse_mxf_to_regxml_with_partition_fallback(
            &path,
            regxml::RootMode::Preface,
        )
        .unwrap();
        assert_eq!(
            top_level_file_package(&xml),
            TopLevelPackage::One(Umid::parse(UMID).unwrap())
        );
    }
}
