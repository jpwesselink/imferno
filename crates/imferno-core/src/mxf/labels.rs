//! The symbol of a SMPTE label in the Labels register, by UL: the reverse
//! of the generated symbol table ([`super::label_symbols`]), for the names
//! an MXF outline shows.
//!
//! The version byte (byte 8) is ignored when matching, as the register asks
//! (ST 400); an entry with the same version is preferred.

use super::label_symbols::LABEL_SYMBOLS;

/// The register symbol of a label.
pub(crate) fn symbol(ul: &[u8; 16]) -> Option<&'static str> {
    let same = |u: &[u8; 16]| u[..7] == ul[..7] && u[8..] == ul[8..];
    LABEL_SYMBOLS
        .iter()
        .find(|(_, u)| u == ul)
        .or_else(|| LABEL_SYMBOLS.iter().find(|(_, u)| same(u)))
        .map(|(s, _)| *s)
}

/// The register symbol of a label written `urn:smpte:ul:060e2b34.…`.
pub(crate) fn symbol_of_urn(urn: &str) -> Option<&'static str> {
    symbol(&crate::mxf::audio_mca::parse_ul_bytes(urn)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_byte_is_ignored() {
        assert_eq!(
            symbol_of_urn("urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600"),
            symbol_of_urn("urn:smpte:ul:060e2b34.04010107.0d010301.020c0600"),
        );
        assert!(symbol_of_urn("urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600").is_some());
        assert_eq!(
            symbol_of_urn("urn:smpte:ul:060e2b34.04010101.0d010301.020c0700"),
            None
        );
    }

    /// The labels of a picture descriptor are named: its Picture Essence
    /// Coding, Color Primaries and Transfer Characteristic.
    #[test]
    fn picture_labels_are_named() {
        for (urn, want) in [
            (
                "urn:smpte:ul:060e2b34.04010101.04010101.01020000",
                "TransferCharacteristic_ITU709",
            ),
            (
                "urn:smpte:ul:060e2b34.0401010d.04010101.010a0000",
                "TransferCharacteristic_SMPTEST2084",
            ),
        ] {
            assert_eq!(symbol_of_urn(urn), Some(want), "{urn}");
        }
        for urn in [
            // ColorPrimaries ITU-R BT.709.
            "urn:smpte:ul:060e2b34.04010106.04010101.03030000",
            // JPEG 2000 Broadcast Contribution Single Tile Profile level 1.
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010111",
        ] {
            assert!(symbol_of_urn(urn).is_some(), "{urn}");
        }
    }
}
