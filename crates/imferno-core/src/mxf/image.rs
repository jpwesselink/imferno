//! ST 2067-2 rules on the header metadata of Image Track Files, evaluated
//! against the RegXML produced by `mxf::metadata::parse_mxf_to_regxml`:
//!
//! - **Active Area Rectangle** (2013, 2016 Annex H; 2020 Annex G): the
//!   active area with its offsets fits in the Display Rectangle, and the
//!   offsets are not negative.
//! - **§5.2.4** (2016, 2020): an Image Track File that uses ST 429-6 for
//!   frame integrity has no cipher, the HMAC-SHA1 MIC algorithm and the
//!   fixed Cryptographic Key ID.
//!
//! Native-only, like the other `mxf::*` header-metadata modules.

use std::path::Path;

use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::{extract_field, parse_ul_bytes};

/// Whether the RegXML is that of an Image Track File: it carries a picture
/// descriptor. The Generic Picture Essence Descriptor of ST 377-1 is the
/// set `PictureDescriptor` of the Groups register.
pub fn is_image(regxml: &str) -> bool {
    [
        ":RGBADescriptor",
        ":CDCIDescriptor",
        ":PictureDescriptor",
        ":GenericPictureEssenceDescriptor",
    ]
    .iter()
    .any(|d| regxml.contains(d))
}

/// §5.2.4: the Cryptographic Key ID of an Image Track File that uses
/// ST 429-6 for frame integrity.
const FRAME_INTEGRITY_KEY_ID: &str = "42b5ea14-233d-415c-b7d8-8b2dbd95ad39";

/// §5.2.4: HMAC-SHA1 with 128-bit key; byte 8 (registry version) is not
/// compared.
const HMAC_SHA1_UL: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x07, 0x02, 0x09, 0x02, 0x02, 0x01, 0x00, 0x00, 0x00,
];

/// Whether the Image Track File whose RegXML is `regxml` uses ST 429-6 for
/// frame integrity under `spec_ed` (2016, 2020 §5.2.4): its
/// CryptographicContext names no cipher or the fixed Cryptographic Key ID.
pub fn uses_frame_integrity(regxml: &str, spec_ed: St2067_2Edition) -> bool {
    if !st2067_2::FrameIntegrityMicMissing.in_edition(spec_ed) || !is_image(regxml) {
        return false;
    }
    let key_id = extract_field(regxml, "CryptographicKeyID").map(|v| {
        let v = v.trim().to_ascii_lowercase();
        v.strip_prefix("urn:uuid:").unwrap_or(&v).to_string()
    });
    let no_cipher = extract_field(regxml, "CipherAlgorithm")
        .as_deref()
        .and_then(parse_ul_bytes)
        .is_some_and(|b| b == [0u8; 16]);
    no_cipher || key_id.as_deref() == Some(FRAME_INTEGRITY_KEY_ID)
}

/// §5.2.4 (2016, 2020) on the encrypted triplets of an Image Track File
/// that uses ST 429-6 for frame integrity (see [`uses_frame_integrity`]):
/// the MIC item is present and the Plaintext Offset equals the Source
/// Length. One finding per rule, naming the first triplet that breaks it.
pub fn check_frame_integrity_triplets(
    triplets: &[crate::mxf::partitions::EncryptedTriplet],
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    // `at`: the triplet the finding is about.
    let on_file =
        |at: u64, issue: ValidationIssue| issue.with_location(Location::at_offset(path, at));
    let n = triplets.len();
    let no_mic: Vec<_> = triplets
        .iter()
        .filter(|t| t.mic_len.is_none_or(|l| l == 0))
        .collect();
    if let Some(t) = no_mic.first() {
        issues.push(on_file(
            t.at,
            ValidationIssue::from_rule(
                &st2067_2::FrameIntegrityMicMissing,
                spec_ed,
                "The frames of this image track file carry no integrity check value (MIC).",
            )
            .with_detail(format!(
                "MXF {}: {} of the first {n} encrypted triplets have no MIC item; the first \
                 at byte {} {}",
                path.display(),
                no_mic.len(),
                t.at,
                if t.mic_len.is_some() {
                    "has an empty MIC"
                } else {
                    "ends before its MIC item"
                }
            )),
        ));
    }
    let offset: Vec<_> = triplets
        .iter()
        .filter(|t| t.plaintext_offset != t.source_length)
        .collect();
    if let Some(t) = offset.first() {
        issues.push(on_file(
            t.at,
            ValidationIssue::from_rule(
                &st2067_2::FrameIntegrityPlaintextOffset,
                spec_ed,
                "Part of the frames of this image track file is encrypted, where frame integrity needs them in plaintext.",
            )
            .with_detail(format!(
                "MXF {}: {} of the first {n} encrypted triplets have a Plaintext Offset other \
                 than their Source Length; the first, at byte {}, has Plaintext Offset {} and \
                 Source Length {}",
                path.display(),
                offset.len(),
                t.at,
                t.plaintext_offset,
                t.source_length
            )),
        ));
    }
    issues
}

/// Apply the image rules to the RegXML of a Track File. Empty when the file
/// carries no picture descriptor.
pub fn check_image(regxml: &str, path: &Path, spec_ed: St2067_2Edition) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if !is_image(regxml) {
        return issues;
    }
    // `set`: the header metadata set the finding is about.
    let on_file =
        |set: &str, issue: ValidationIssue| issue.with_location(Location::mxf_set(path, set));
    let descriptor = crate::mxf::places::file_descriptor(regxml);
    let num = |name: &str| extract_field(regxml, name).and_then(|v| v.trim().parse::<i64>().ok());

    // Active Area Rectangle.
    let (x, y) = (num("ActiveXOffset"), num("ActiveYOffset"));
    let negative: Vec<String> = [("ActiveXOffset", x), ("ActiveYOffset", y)]
        .into_iter()
        .filter_map(|(n, v)| v.filter(|v| *v < 0).map(|v| format!("{n} = {v}")))
        .collect();
    if !negative.is_empty() {
        issues.push(on_file(
            &descriptor,
            ValidationIssue::from_rule(
                &st2067_2::ActiveAreaOffsetNegative,
                spec_ed,
                "The active area of this image track file has a negative offset.",
            )
            .with_detail(format!("MXF {}: {}", path.display(), negative.join(", "))),
        ));
    }
    let any_active = [
        "ActiveWidth",
        "ActiveHeight",
        "ActiveXOffset",
        "ActiveYOffset",
    ]
    .iter()
    .any(|n| extract_field(regxml, n).is_some());
    if let (true, Some(dw), Some(dh)) = (any_active, num("DisplayWidth"), num("DisplayHeight")) {
        let aw = num("ActiveWidth").unwrap_or(dw);
        let ah = num("ActiveHeight").unwrap_or(dh);
        let (x, y) = (x.unwrap_or(0).max(0), y.unwrap_or(0).max(0));
        let mut over: Vec<String> = Vec::new();
        if x + aw > dw {
            over.push(format!(
                "ActiveXOffset {x} + ActiveWidth {aw} > DisplayWidth {dw}"
            ));
        }
        if y + ah > dh {
            over.push(format!(
                "ActiveYOffset {y} + ActiveHeight {ah} > DisplayHeight {dh}"
            ));
        }
        if !over.is_empty() {
            issues.push(on_file(
                &descriptor,
                ValidationIssue::from_rule(
                    &st2067_2::ActiveAreaOutsideDisplay,
                    spec_ed,
                    "The active area of this image track file does not fit in its display area.",
                )
                .with_detail(format!(
                    "MXF {}: {}",
                    path.display(),
                    over.join("; ")
                )),
            ));
        }
    }

    // §5.2.4 frame integrity (2016, 2020).
    if st2067_2::FrameIntegrityKeyId.in_edition(spec_ed) {
        let key_id = extract_field(regxml, "CryptographicKeyID").map(|v| {
            let v = v.trim().to_ascii_lowercase();
            v.strip_prefix("urn:uuid:").unwrap_or(&v).to_string()
        });
        let cipher = extract_field(regxml, "CipherAlgorithm");
        let no_cipher = cipher
            .as_deref()
            .and_then(parse_ul_bytes)
            .is_some_and(|b| b == [0u8; 16]);
        let fixed_key = key_id.as_deref() == Some(FRAME_INTEGRITY_KEY_ID);
        if no_cipher || fixed_key {
            if fixed_key && !no_cipher {
                if let Some(c) = &cipher {
                    issues.push(on_file(
                        "CryptographicContext",
                        ValidationIssue::from_rule(
                            &st2067_2::FrameIntegrityCipherAlgorithm,
                            spec_ed,
                            "This image track file uses frame integrity checks but names a cipher.",
                        )
                        .with_detail(format!(
                            "MXF {}: CipherAlgorithm {}",
                            path.display(),
                            c.trim()
                        )),
                    ));
                }
            }
            if no_cipher && !fixed_key {
                issues.push(on_file(
                    "CryptographicContext",
                    ValidationIssue::from_rule(
                        &st2067_2::FrameIntegrityKeyId,
                        spec_ed,
                        "This image track file uses frame integrity checks without the fixed key ID.",
                    )
                    .with_detail(format!(
                        "MXF {}: CryptographicKeyID {}; expected {FRAME_INTEGRITY_KEY_ID}",
                        path.display(),
                        key_id.as_deref().unwrap_or("absent")
                    )),
                ));
            }
            let mic = extract_field(regxml, "MICAlgorithm");
            let hmac = mic.as_deref().and_then(parse_ul_bytes).is_some_and(|b| {
                b.iter()
                    .zip(HMAC_SHA1_UL.iter())
                    .enumerate()
                    .all(|(i, (a, e))| i == 7 || a == e)
            });
            if !hmac {
                issues.push(on_file(
                    "CryptographicContext",
                    ValidationIssue::from_rule(
                        &st2067_2::FrameIntegrityMicAlgorithm,
                        spec_ed,
                        "This image track file uses frame integrity checks without the HMAC-SHA1 algorithm.",
                    )
                    .with_detail(format!(
                        "MXF {}: MICAlgorithm {}",
                        path.display(),
                        mic.as_deref().map(str::trim).unwrap_or("absent")
                    )),
                ));
            }
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::Edition;
    use crate::mxf::partitions::EncryptedTriplet;

    fn rgba(items: &str) -> String {
        format!(
            r#"<ns1:SourcePackage xmlns:ns1="a" xmlns:ns2="b"><ns2:EssenceDescription><ns1:RGBADescriptor>
            <ns2:StoredWidth>1920</ns2:StoredWidth><ns2:StoredHeight>1080</ns2:StoredHeight>
            <ns2:DisplayWidth>1920</ns2:DisplayWidth><ns2:DisplayHeight>1080</ns2:DisplayHeight>
            {items}
            </ns1:RGBADescriptor></ns2:EssenceDescription></ns1:SourcePackage>"#
        )
    }

    fn context(cipher: &str, mic: &str, key: &str) -> String {
        format!(
            r#"<ns1:CryptographicContext>
            <ns2:CipherAlgorithm>urn:smpte:ul:{cipher}</ns2:CipherAlgorithm>
            <ns2:MICAlgorithm>urn:smpte:ul:{mic}</ns2:MICAlgorithm>
            <ns2:CryptographicKeyID>urn:uuid:{key}</ns2:CryptographicKeyID>
            </ns1:CryptographicContext>"#
        )
    }

    const NONE: &str = "00000000.00000000.00000000.00000000";
    const AES: &str = "060e2b34.04010107.02090201.01000000";
    const HMAC: &str = "060e2b34.04010107.02090202.01000000";
    const KEY: &str = "42b5ea14-233d-415c-b7d8-8b2dbd95ad39";
    const OTHER_KEY: &str = "8a3b9f6e-1c2d-4e5f-8a9b-0c1d2e3f4a5b";

    fn codes(xml: &str, ed: St2067_2Edition) -> Vec<String> {
        check_image(xml, Path::new("/v.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    const ALL: [St2067_2Edition; 3] = [
        St2067_2Edition::V2013,
        St2067_2Edition::V2016,
        St2067_2Edition::V2020,
    ];

    #[test]
    fn active_area_inside_the_display_is_accepted() {
        let xml = rgba("<ns2:ActiveWidth>1920</ns2:ActiveWidth><ns2:ActiveHeight>800</ns2:ActiveHeight><ns2:ActiveYOffset>140</ns2:ActiveYOffset>");
        for ed in ALL {
            assert!(codes(&xml, ed).is_empty());
        }
    }

    #[test]
    fn active_area_beyond_the_display_is_reported() {
        // Width defaults to DisplayWidth, so any X offset overflows.
        let xml = rgba("<ns2:ActiveXOffset>10</ns2:ActiveXOffset>");
        for ed in ALL {
            let clause = if ed == St2067_2Edition::V2020 {
                "G"
            } else {
                "H"
            };
            assert_eq!(
                codes(&xml, ed),
                [format!(
                    "ST2067-2:{}:{clause}/ActiveAreaOutsideDisplay",
                    ed.label()
                )]
            );
        }
    }

    #[test]
    fn negative_active_offset_is_reported() {
        let xml = rgba(
            "<ns2:ActiveWidth>1900</ns2:ActiveWidth><ns2:ActiveXOffset>-8</ns2:ActiveXOffset>",
        );
        assert_eq!(
            codes(&xml, St2067_2Edition::V2016),
            ["ST2067-2:2016:H/ActiveAreaOffsetNegative"]
        );
    }

    #[test]
    fn frame_integrity_context_is_checked_from_2016() {
        let good = rgba(&context(NONE, HMAC, KEY));
        let cipher = rgba(&context(AES, HMAC, KEY));
        let mic = rgba(&context(NONE, NONE, KEY));
        let key = rgba(&context(NONE, HMAC, OTHER_KEY));
        // Encrypted for protection: not a frame integrity file.
        let protected = rgba(&context(AES, HMAC, OTHER_KEY));
        for ed in [St2067_2Edition::V2016, St2067_2Edition::V2020] {
            let l = ed.label();
            assert!(codes(&good, ed).is_empty());
            assert!(codes(&protected, ed).is_empty());
            assert_eq!(
                codes(&cipher, ed),
                [format!("ST2067-2:{l}:5.2.4/FrameIntegrityCipherAlgorithm")]
            );
            assert_eq!(
                codes(&mic, ed),
                [format!("ST2067-2:{l}:5.2.4/FrameIntegrityMicAlgorithm")]
            );
            assert_eq!(
                codes(&key, ed),
                [format!("ST2067-2:{l}:5.2.4/FrameIntegrityKeyId")]
            );
        }
        assert!(codes(&cipher, St2067_2Edition::V2013).is_empty());
    }

    fn triplet(
        plaintext_offset: u64,
        source_length: u64,
        mic_len: Option<u64>,
    ) -> EncryptedTriplet {
        EncryptedTriplet {
            at: 1024,
            plaintext_offset,
            source_length,
            mic_len,
            ..Default::default()
        }
    }

    fn triplet_codes(t: &[EncryptedTriplet], ed: St2067_2Edition) -> Vec<String> {
        check_frame_integrity_triplets(t, Path::new("/v.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    #[test]
    fn frame_integrity_triplets_are_checked_from_2016() {
        let good = [triplet(100, 100, Some(20)), triplet(80, 80, Some(20))];
        let no_mic = [triplet(100, 100, Some(20)), triplet(80, 80, None)];
        let empty_mic = [triplet(100, 100, Some(0))];
        let encrypted = [triplet(0, 100, Some(20))];
        for ed in [St2067_2Edition::V2016, St2067_2Edition::V2020] {
            assert!(triplet_codes(&good, ed).is_empty());
        }
        assert_eq!(
            triplet_codes(&no_mic, St2067_2Edition::V2016),
            ["ST2067-2:2016:5.2.4/FrameIntegrityMicMissing"]
        );
        assert_eq!(
            triplet_codes(&empty_mic, St2067_2Edition::V2020),
            ["ST2067-2:2020:5.2.4/FrameIntegrityMicMissing"]
        );
        assert_eq!(
            triplet_codes(&encrypted, St2067_2Edition::V2016),
            ["ST2067-2:2016:5.2.4/FrameIntegrityPlaintextOffset"]
        );
        assert_eq!(
            triplet_codes(&encrypted, St2067_2Edition::V2020),
            ["ST2067-2:2020:5.2.4/FrameIntegrityPlaintextOffset"]
        );
    }

    #[test]
    fn frame_integrity_is_recognised_from_the_context() {
        let good = rgba(&context(NONE, HMAC, KEY));
        let protected = rgba(&context(AES, HMAC, OTHER_KEY));
        assert!(uses_frame_integrity(&good, St2067_2Edition::V2016));
        assert!(uses_frame_integrity(&good, St2067_2Edition::V2020));
        assert!(!uses_frame_integrity(&good, St2067_2Edition::V2013));
        assert!(!uses_frame_integrity(&protected, St2067_2Edition::V2020));
    }

    #[test]
    fn sound_track_files_are_skipped() {
        let xml = "<ns1:WAVEPCMDescriptor><ns2:ActiveXOffset>-1</ns2:ActiveXOffset></ns1:WAVEPCMDescriptor>";
        assert!(codes(xml, St2067_2Edition::V2020).is_empty());
    }
}
