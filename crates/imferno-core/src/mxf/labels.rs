//! Names of the SMPTE labels an MXF outline shows (Operational Patterns,
//! Essence Containers, Data Definitions, the ST 2067-2 Channel Assignment),
//! from the SMPTE Labels register (`resources/registers/Labels.xml`).
//!
//! The register itself is not embedded (it is 2 MB); this is the part of it
//! the Track Files imferno reads carry. A test checks every name against
//! the register. The version byte (byte 8) is ignored when matching, as the
//! register asks (ST 400).

/// (UL without its version byte, as 15 bytes, register name).
const NAMES: &[([u8; 15], &str)] = &[
    // Operational Patterns (ST 378).
    (
        ul(0x0d010201, 0x01010100),
        "MXF OP1a SingleItem SinglePackage UniTrack Stream Internal",
    ),
    (
        ul(0x0d010201, 0x01010300),
        "MXF OP1a SingleItem SinglePackage UniTrack Stream External",
    ),
    (
        ul(0x0d010201, 0x01010500),
        "MXF OP1a SingleItem SinglePackage UniTrack NonStream Internal",
    ),
    (
        ul(0x0d010201, 0x01010700),
        "MXF OP1a SingleItem SinglePackage UniTrack NonStream External",
    ),
    (
        ul(0x0d010201, 0x01010900),
        "MXF OP1a SingleItem SinglePackage MultiTrack Stream Internal",
    ),
    (
        ul(0x0d010201, 0x01010b00),
        "MXF OP1a SingleItem SinglePackage MultiTrack Stream External",
    ),
    (
        ul(0x0d010201, 0x01010d00),
        "MXF OP1a SingleItem SinglePackage MultiTrack NonStream Internal",
    ),
    (
        ul(0x0d010201, 0x01010f00),
        "MXF OP1a SingleItem SinglePackage MultiTrack NonStream External",
    ),
    (
        ul(0x0d010201, 0x10010000),
        "MXF-OP Atom 1 Track N SourceClips",
    ),
    (
        ul(0x0d010201, 0x10020000),
        "MXF-OP Atom N Tracks 1 SourceClip",
    ),
    // Essence Containers.
    (
        ul(0x0d010301, 0x02060100),
        "MXF-GC Frame-wrapped Broadcast Wave audio data",
    ),
    (
        ul(0x0d010301, 0x02060200),
        "MXF-GC Clip-wrapped Broadcast Wave audio data",
    ),
    (
        ul(0x0d010301, 0x02060300),
        "MXF-GC Frame-wrapped AES3 audio data",
    ),
    (
        ul(0x0d010301, 0x02060400),
        "MXF-GC Clip-wrapped AES3 audio data",
    ),
    (
        ul(0x0d010301, 0x020b0100),
        "MXF-GC Frame-wrapped Encrypted Data",
    ),
    (
        ul(0x0d010301, 0x020b0200),
        "MXF-GC Clip-wrapped Encrypted Data",
    ),
    (
        ul(0x0d010301, 0x020c0100),
        "MXF-GC FU Frame-wrapped Undefined Interlace Picture Element",
    ),
    (
        ul(0x0d010301, 0x020c0200),
        "MXF-GC Cn Clip-wrapped Picture Element",
    ),
    (
        ul(0x0d010301, 0x020c0300),
        "MXF-GC I1 Interlaced Frame 1 field/KLV",
    ),
    (
        ul(0x0d010301, 0x020c0400),
        "MXF-GC I2 Interlaced Frame 2 fields/KLV",
    ),
    (
        ul(0x0d010301, 0x020c0500),
        "MXF-GC F1 Field-Wrapped Picture Element",
    ),
    (
        ul(0x0d010301, 0x020c0600),
        "MXF-GC P1 Frame-Wrapped Picture Element",
    ),
    (
        ul(0x0d010301, 0x020e0000),
        "MXF-GC Generic ANC Data Mapping Undefined Payload",
    ),
    (
        ul(0x0d010301, 0x02110100),
        "MXF-GC Frame-wrapped VC-3 Pictures",
    ),
    (
        ul(0x0d010301, 0x02110200),
        "MXF-GC Clip-wrapped VC-3 Pictures",
    ),
    (
        ul(0x0d010301, 0x02130101),
        "MXF-GC D-Cinema Timed Text Stream",
    ),
    (
        ul(0x0d010301, 0x02130201),
        "MXF-GC D-Cinema Aux Data Essence",
    ),
    (
        ul(0x0d010301, 0x02190100),
        "MXF-GC Frame-wrapped ACES Pictures",
    ),
    (
        ul(0x0d010301, 0x02190200),
        "MXF-GC Clip-wrapped ACES Pictures",
    ),
    (
        ul(0x0d010301, 0x021a0100),
        "MXF-GC Frame-Wrapped DMCVT Data",
    ),
    (
        ul(0x0d010301, 0x021c0100),
        "MXF-GC Frame-Wrapped Essence Container ProRes Picture",
    ),
    (
        ul(0x0d010301, 0x021d0101),
        "IMF Clip-Wrapped IAB Essence Container",
    ),
    (ul(0x0d010301, 0x02250100), "MXF-GC Frame-wrapped MGA"),
    (ul(0x0d010301, 0x02250200), "MXF-GC Clip-wrapped MGA"),
    (
        ul(0x0d010301, 0x027f0100),
        "MXF-GC Generic Essence Multiple Mappings",
    ),
    (ul(0x0e090607, 0x01010103), "Frame Wrapped ISXD Container"),
    // Data Definitions.
    (
        ul(0x01030201, 0x01000000),
        "SMPTE-12M Timecode Track Inactive User Bits",
    ),
    (
        ul(0x01030201, 0x02000000),
        "SMPTE-12M Timecode Track Active User Bits",
    ),
    (
        ul(0x01030201, 0x03000000),
        "SMPTE-309M Timecode Track Datecode User Bits",
    ),
    (ul(0x01030201, 0x10000000), "Descriptive Metadata Track"),
    (ul(0x01030202, 0x01000000), "Picture Essence Track"),
    (ul(0x01030202, 0x02000000), "Sound Essence Track"),
    (ul(0x01030202, 0x03000000), "Data Essence Track"),
    (ul(0x01030203, 0x01000000), "Auxiliary Data Track"),
    (ul(0x01030203, 0x02000000), "Parsed Text Track"),
    // Channel Assignment.
    (
        ul(0x04020210, 0x04010000),
        "SMPTE ST 2067-2 Application of the MXF Multichannel Audio Framework",
    ),
];

/// The UL `060e2b34.040101vv.<a>.<b>` without its version byte `vv`.
const fn ul(a: u32, b: u32) -> [u8; 15] {
    let a = a.to_be_bytes();
    let b = b.to_be_bytes();
    [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3],
    ]
}

/// The register name of a label, version byte ignored.
pub(crate) fn name(ul: &[u8; 16]) -> Option<&'static str> {
    let mut key = [0u8; 15];
    key[..7].copy_from_slice(&ul[..7]);
    key[7..].copy_from_slice(&ul[8..]);
    NAMES.iter().find(|(k, _)| *k == key).map(|(_, n)| *n)
}

/// The register name of a label written `urn:smpte:ul:060e2b34.…`.
pub(crate) fn name_of_urn(urn: &str) -> Option<&'static str> {
    name(&crate::mxf::audio_mca::parse_ul_bytes(urn)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every name is the register's, for the UL the register gives.
    #[test]
    fn names_are_the_registers() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/registers/Labels.xml"
        );
        let text = std::fs::read_to_string(path).expect("Labels.xml");
        for entry in text.split("<Entry>").skip(1) {
            let field = |tag: &str| {
                let open = format!("<{tag}>");
                let start = entry.find(&open)? + open.len();
                let end = entry[start..].find(&format!("</{tag}>"))? + start;
                Some(entry[start..end].trim().to_string())
            };
            let (Some(urn), Some(reg_name)) = (field("UL"), field("Name")) else {
                continue;
            };
            let Some(ul) = crate::mxf::audio_mca::parse_ul_bytes(&urn) else {
                continue;
            };
            if let Some(ours) = name(&ul) {
                assert_eq!(ours, reg_name, "{urn}");
            }
        }
        // And every entry of the table is in the register.
        for (key, n) in NAMES {
            assert!(
                text.contains(&format!("<Name>{n}</Name>")),
                "{n} ({key:02x?}) is not in the register"
            );
        }
    }

    #[test]
    fn the_version_byte_is_ignored() {
        assert_eq!(
            name_of_urn("urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600"),
            Some("MXF-GC P1 Frame-Wrapped Picture Element")
        );
        assert_eq!(
            name_of_urn("urn:smpte:ul:060e2b34.04010107.0d010301.020c0600"),
            Some("MXF-GC P1 Frame-Wrapped Picture Element")
        );
        assert_eq!(
            name_of_urn("urn:smpte:ul:060e2b34.04010101.0d010301.020c0700"),
            None
        );
    }
}
