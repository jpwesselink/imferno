//! ST 2067-201 §5.2 identification and §5.10 / Annex C IAB labeling rules,
//! evaluated against the RegXML produced by `mxf::metadata::parse_mxf_to_regxml`
//! (AUDIT-18).
//!
//! - **§5.2** — "The ConformsToSpecifications element specified in Annex B
//!   shall be present and contain a single instance of the Universal Label
//!   (UL) specified in Table 4.1" (2026: Table 1), IMF_IABTrackFileLevel0
//!   `060E2B34.0401010D.01010201.02000000`. Other ULs in the batch are
//!   allowed (Annex B: each identifies a specification the file conforms
//!   to); the comparison ignores the version byte.
//!
//! Three labeling rules, all scoped to MXF files whose header metadata carries an
//! `IABEssenceDescriptor` (audio_mca.rs deliberately skips these files, so
//! this module is the IAB counterpart of its §5.3.6 checks):
//!
//! - **§5.10.2** — "An IAB Track File shall not contain instances of
//!   AudioChannelLabelSubDescriptor, SoundfieldGroupLabelSubDescriptor, or
//!   GroupOfSoundfieldGroupsLabelSubDescriptor."
//! - **§5.10.2** — "An IAB Track File shall contain exactly one instance of
//!   an IAB Soundfield Label SubDescriptor" — both the missing and the
//!   duplicate direction (the CPL-level validator can only see the missing
//!   direction: the EssenceDescriptorList model holds an `Option`).
//! - **Annex C.2** — "MCA Channel ID shall not be present in the IAB
//!   Soundfield Label SubDescriptor." Since §5.10.2 already bans every
//!   sub-descriptor type that could legitimately carry an MCAChannelID, any
//!   occurrence in an IAB file violates Annex C Table C.1.
//!
//! Codes carry the ST 2067-201 edition the package pass resolves for the
//! track file (`spec_ed`).
//!
//! Native-only (same constraint as other `mxf::*` essence modules).

use std::path::Path;

use crate::catalogue::st2067_201::{self, St2067_201Edition};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::{count_elements, extract_all_fields, extract_field, parse_ul_bytes};

/// ST 2067-201 §5.2 Table 4.1 (2026: Table 1) — IMF IAB Track File Level 0.
const IMF_IAB_TRACK_FILE_LEVEL_0: &str = "urn:smpte:ul:060e2b34.0401010d.01010201.02000000";

/// UL equality ignoring byte 8, the version byte (ST 377-1 §6.3).
fn same_ul(a: &str, b: &str) -> bool {
    match (parse_ul_bytes(a), parse_ul_bytes(b)) {
        (Some(mut a), Some(mut b)) => {
            a[7] = 0;
            b[7] = 0;
            a == b
        }
        _ => false,
    }
}

/// Apply the §5.10.2 / Annex C.2 IAB labeling rules. Returns an empty Vec
/// when no `IABEssenceDescriptor` is present (the file is not IAB essence).
///
/// `preface_conforms_to` is the number of ConformsToSpecifications items
/// in the Preface local set (from the raw sets, since the RegXML keeps
/// only the first); `None` when the sets could not be read.
/// `spec_ed` is the ST 2067-201 edition applied to the track file.
pub fn check_iab_labeling(
    regxml: &str,
    preface_conforms_to: Option<usize>,
    path: &Path,
    spec_ed: St2067_201Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    if !regxml.contains("IABEssenceDescriptor") {
        return issues;
    }

    // The header metadata set the finding is about.
    let loc = |set: &str| Location::mxf_set(path, set);

    // Annex B — the Preface holds 0 or 1 ConformsToSpecifications items.
    if let Some(n) = preface_conforms_to.filter(|n| *n > 1) {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_201::ConformsToSpecificationsRepeated,
                spec_ed,
                format!("The Preface of this IAB track file has {n} ConformsToSpecifications items instead of at most one."),
            )
            .with_detail(format!(
                "MXF {} IAB Track File: the Preface local set carries the ConformsToSpecifications \
                 item {n} times; ST 2067-201 Annex B allows 0 or 1 instances in the Preface Set. \
                 Only the first is read for §5.2.",
                path.display(),
            ))
            .with_location(loc("Preface")),
        );
    }

    // §5.2 — ConformsToSpecifications (Preface, Annex B) shall be present
    // and contain a single instance of IMF_IABTrackFileLevel0.
    match extract_field(regxml, "ConformsToSpecifications") {
        None => issues.push(
            ValidationIssue::from_rule(
                &st2067_201::ConformsToSpecificationsMissing,
                spec_ed, "This IAB track file does not declare IAB Level 0 conformance (ConformsToSpecifications).",
            )
.with_detail(format!(
                    "MXF {} IAB Track File: the Preface carries no ConformsToSpecifications \
                     element; ST 2067-201 §5.2 requires it, with a single instance of the IMF \
                     IAB Track File Level 0 UL {IMF_IAB_TRACK_FILE_LEVEL_0}.",
                    path.display(),
                ))
            .with_location(loc("Preface")),
        ),
        Some(batch) => {
            let uls = extract_all_fields(&batch, "AUID");
            let n = uls
                .iter()
                .filter(|ul| same_ul(ul, IMF_IAB_TRACK_FILE_LEVEL_0))
                .count();
            if n != 1 {
                let listed = if uls.is_empty() {
                    "no UL".to_string()
                } else {
                    uls.iter()
                        .map(|u| format!("`{u}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::ConformsToSpecificationsInvalid,
                        spec_ed, format!("This IAB track file lists the IAB Level 0 label {n} times instead of once."),
                    )
.with_detail(format!(
                            "MXF {} IAB Track File: ConformsToSpecifications holds {listed}, \
                             with {n} instance(s) of the IMF IAB Track File Level 0 UL \
                             {IMF_IAB_TRACK_FILE_LEVEL_0}; ST 2067-201 §5.2 requires a single \
                             instance.",
                            path.display(),
                        ))
                    .with_location(loc("Preface")),
                );
            }
        }
    }

    // §5.10.2 — plain MCA label sub-descriptors are prohibited. The three
    // element names do not collide as substrings of each other or of
    // IABSoundfieldLabelSubDescriptor, and count_elements matches on
    // `:<LocalName>` boundaries.
    for forbidden in [
        "AudioChannelLabelSubDescriptor",
        "SoundfieldGroupLabelSubDescriptor",
        "GroupOfSoundfieldGroupsLabelSubDescriptor",
    ] {
        let n = count_elements(regxml, forbidden);
        if n > 0 {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_201::ForbiddenMCASubDescriptor,
                    spec_ed,
                    format!(
                        "This IAB track file has {n} {forbidden} labels, which IAB does not allow."
                    ),
                )
                .with_detail(format!(
                    "MXF {} IAB Track File carries {n} {forbidden} instance(s) — \
                         ST 2067-201 §5.10.2 prohibits AudioChannelLabel, SoundfieldGroupLabel \
                         and GroupOfSoundfieldGroupsLabel SubDescriptors in IAB Track Files.",
                    path.display(),
                ))
                .with_location(loc(forbidden)),
            );
        }
    }

    // §5.10.2 — exactly one IABSoundfieldLabelSubDescriptor.
    let sfl_count = count_elements(regxml, "IABSoundfieldLabelSubDescriptor");
    match sfl_count {
        0 => {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_201::SubDescriptorMissing,
                    spec_ed,
                    "This IAB track file has no IAB soundfield label.",
                )
                .with_detail(format!(
                    "MXF {} IAB Track File carries no IABSoundfieldLabelSubDescriptor — \
                         ST 2067-201 §5.10.2 requires exactly one instance.",
                    path.display(),
                ))
                .with_location(loc("IABEssenceDescriptor")),
            );
        }
        1 => {}
        n => {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_201::SubDescriptorDuplicate,
                    spec_ed,
                    format!("This IAB track file has {n} IAB soundfield labels instead of one."),
                )
                .with_detail(format!(
                    "MXF {} IAB Track File carries {n} IABSoundfieldLabelSubDescriptor \
                         instances — ST 2067-201 §5.10.2 requires exactly one.",
                    path.display(),
                ))
                .with_location(loc("IABSoundfieldLabelSubDescriptor[2]")),
            );
        }
    }

    // Annex C.2 — MCAChannelID shall not be present in the IAB Soundfield
    // Label SubDescriptor (Table C.1 excludes the item). With §5.10.2
    // banning every other MCA sub-descriptor type, any MCAChannelID in an
    // IAB file is a violation.
    let mca_channel_ids = count_elements(regxml, "MCAChannelID");
    if mca_channel_ids > 0 {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_201::MCAChannelIDForbidden,
                spec_ed,
                "This IAB track file has MCAChannelID items, which IAB does not allow.",
            )
            .with_detail(format!(
                "MXF {} IAB Track File carries {mca_channel_ids} MCAChannelID item(s) — \
                     ST 2067-201 Annex C.2 excludes MCAChannelID from the IAB Soundfield \
                     Label SubDescriptor.",
                path.display(),
            ))
            .with_location(loc("IABSoundfieldLabelSubDescriptor")),
        );
    }

    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_non_iab_mxf() {
        let xml = r#"<ns1:Preface><ns1:WAVEPCMDescriptor>
            <ns2:MCAChannelID>1</ns2:MCAChannelID>
        </ns1:WAVEPCMDescriptor></ns1:Preface>"#;
        let issues =
            check_iab_labeling(xml, None, Path::new("/synth.mxf"), St2067_201Edition::V2021);
        assert!(
            issues.is_empty(),
            "IAB labeling rules must be silent on non-IAB MXF, got: {issues:#?}"
        );
    }

    /// A conformant IAB Preface with `conforms` as its
    /// ConformsToSpecifications element.
    fn iab_preface(conforms: &str) -> String {
        format!(
            r#"<ns1:Preface><ns1:IABEssenceDescriptor>
            <ns2:SubDescriptors>
                <ns1:IABSoundfieldLabelSubDescriptor>
                    <ns2:MCATagSymbol>IAB</ns2:MCATagSymbol>
                </ns1:IABSoundfieldLabelSubDescriptor>
            </ns2:SubDescriptors>
        </ns1:IABEssenceDescriptor>{conforms}</ns1:Preface>"#
        )
    }

    fn conforms(uls: &[&str]) -> String {
        let auids: String = uls
            .iter()
            .map(|u| format!("<ns3:AUID>{u}</ns3:AUID>"))
            .collect();
        format!("<ns2:ConformsToSpecifications>{auids}</ns2:ConformsToSpecifications>")
    }

    fn codes(xml: &str) -> Vec<String> {
        check_iab_labeling(xml, None, Path::new("/iab.mxf"), St2067_201Edition::V2026)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    #[test]
    fn clean_iab_file_passes() {
        let xml = iab_preface(&conforms(&[IMF_IAB_TRACK_FILE_LEVEL_0]));
        let issues =
            check_iab_labeling(&xml, None, Path::new("/iab.mxf"), St2067_201Edition::V2021);
        assert!(
            issues.is_empty(),
            "conformant IAB labeling must produce no issues, got: {issues:#?}"
        );
    }

    /// §5.2: other specifications may be listed besides IMF IAB Level 0,
    /// and the version byte is ignored.
    #[test]
    fn conforms_to_specifications_with_other_uls_and_version_byte_passes() {
        let xml = iab_preface(&conforms(&[
            "urn:smpte:ul:060e2b34.04010101.0d010201.01010100",
            "urn:smpte:ul:060e2b34.04010105.01010201.02000000",
        ]));
        assert!(codes(&xml).is_empty(), "{:?}", codes(&xml));
    }

    #[test]
    fn conforms_to_specifications_missing_wrong_or_repeated_fires() {
        assert_eq!(
            codes(&iab_preface("")),
            ["ST2067-201:2026:5.2/ConformsToSpecificationsMissing"]
        );
        for uls in [
            &["urn:smpte:ul:060e2b34.0401010d.01010201.03000000"][..],
            &[][..],
            &[IMF_IAB_TRACK_FILE_LEVEL_0, IMF_IAB_TRACK_FILE_LEVEL_0][..],
        ] {
            assert_eq!(
                codes(&iab_preface(&conforms(uls))),
                ["ST2067-201:2026:5.2/ConformsToSpecificationsInvalid"],
                "{uls:?}"
            );
        }
    }

    /// Annex B: 0 or 1 ConformsToSpecifications items in the Preface.
    #[test]
    fn a_repeated_conforms_to_specifications_item_fires_in_every_edition() {
        let xml = iab_preface(&conforms(&[IMF_IAB_TRACK_FILE_LEVEL_0]));
        for (ed, code) in [
            (
                St2067_201Edition::V2019,
                "ST2067-201:2019:B/ConformsToSpecificationsRepeated",
            ),
            (
                St2067_201Edition::V2021,
                "ST2067-201:2021:B/ConformsToSpecificationsRepeated",
            ),
            (
                St2067_201Edition::V2026,
                "ST2067-201:2026:B/ConformsToSpecificationsRepeated",
            ),
        ] {
            let codes: Vec<String> = check_iab_labeling(&xml, Some(2), Path::new("/iab.mxf"), ed)
                .into_iter()
                .map(|i| i.code)
                .collect();
            assert_eq!(codes, [code]);
            for n in [None, Some(0), Some(1)] {
                assert!(check_iab_labeling(&xml, n, Path::new("/iab.mxf"), ed).is_empty());
            }
        }
    }

    #[test]
    fn flags_forbidden_plain_mca_subdescriptors() {
        let xml = r#"<ns1:Preface><ns1:IABEssenceDescriptor>
            <ns2:SubDescriptors>
                <ns1:IABSoundfieldLabelSubDescriptor/>
                <ns1:AudioChannelLabelSubDescriptor/>
                <ns1:SoundfieldGroupLabelSubDescriptor/>
                <ns1:GroupOfSoundfieldGroupsLabelSubDescriptor/>
            </ns2:SubDescriptors>
        </ns1:IABEssenceDescriptor></ns1:Preface>"#;
        let issues = check_iab_labeling(xml, None, Path::new("/iab.mxf"), St2067_201Edition::V2021);
        let hits = issues
            .iter()
            .filter(|i| i.code.contains("5.10.2/ForbiddenMCASubDescriptor"))
            .count();
        assert_eq!(
            hits, 3,
            "each of the three prohibited sub-descriptor types must fire: {issues:#?}"
        );
    }

    #[test]
    fn flags_missing_and_duplicate_soundfield_label() {
        let missing = r#"<ns1:Preface><ns1:IABEssenceDescriptor>
            <ns2:SubDescriptors/>
        </ns1:IABEssenceDescriptor></ns1:Preface>"#;
        let issues = check_iab_labeling(
            missing,
            None,
            Path::new("/iab.mxf"),
            St2067_201Edition::V2021,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("5.10.2/SubDescriptorMissing")),
            "zero IABSoundfieldLabelSubDescriptor must fire SubDescriptorMissing: {issues:#?}"
        );

        let duplicate = r#"<ns1:Preface><ns1:IABEssenceDescriptor>
            <ns2:SubDescriptors>
                <ns1:IABSoundfieldLabelSubDescriptor/>
                <ns1:IABSoundfieldLabelSubDescriptor/>
            </ns2:SubDescriptors>
        </ns1:IABEssenceDescriptor></ns1:Preface>"#;
        let issues = check_iab_labeling(
            duplicate,
            None,
            Path::new("/iab.mxf"),
            St2067_201Edition::V2021,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("5.10.2/SubDescriptorDuplicate")),
            "two IABSoundfieldLabelSubDescriptors must fire SubDescriptorDuplicate: {issues:#?}"
        );
    }

    #[test]
    fn flags_mca_channel_id_in_iab_soundfield_label() {
        let xml = r#"<ns1:Preface><ns1:IABEssenceDescriptor>
            <ns2:SubDescriptors>
                <ns1:IABSoundfieldLabelSubDescriptor>
                    <ns2:MCAChannelID>1</ns2:MCAChannelID>
                </ns1:IABSoundfieldLabelSubDescriptor>
            </ns2:SubDescriptors>
        </ns1:IABEssenceDescriptor></ns1:Preface>"#;
        let issues = check_iab_labeling(xml, None, Path::new("/iab.mxf"), St2067_201Edition::V2021);
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("C.2/MCAChannelIDForbidden")),
            "MCAChannelID inside the IAB SFL sub-descriptor must fire Annex C.2: {issues:#?}"
        );
    }
}
