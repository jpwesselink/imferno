//! ST 2067-202:2023 §9.1 on the ISXD Track File itself, evaluated against
//! the RegXML produced by `mxf::metadata::parse_mxf_to_regxml`.
//!
//! §9.1: "The value for the Essence Container UL shall be as defined in
//! Table 3" (FrameWrappedISXDContainer), and "The Essence Container UL is
//! used within a batch of ULs in Partition Packs and the Preface set and on
//! its own in the Essence Descriptor." This module checks the Essence
//! Descriptor and the Preface; [`partition_pack_issue`] checks the header
//! partition pack batch the package pass reads.
//!
//! Native-only (same constraint as other `mxf::*` essence modules).

use std::path::Path;

use crate::catalogue::st2067_202::{self, St2067_202Edition};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::{extract_all_fields, extract_field};
use crate::validation::isxd::{ul_is, FRAME_WRAPPED_ISXD_CONTAINER};

/// Whether the RegXML is that of an ISXD Track File.
pub fn is_isxd(regxml: &str) -> bool {
    regxml.contains("ISXDDataEssenceDescriptor")
}

fn invalid(path: &Path, place: &str, found: &str) -> ValidationIssue {
    ValidationIssue::from_rule(
        &st2067_202::EssenceContainerInvalid,
        St2067_202Edition::V2023,
        format!(
            "MXF {} ISXD Track File: the Essence Container UL in the {place} is {found}, not \
             the Frame Wrapped ISXD Container UL {FRAME_WRAPPED_ISXD_CONTAINER} \
             (ST 2067-202 §9.1 Table 3).",
            path.display(),
        ),
    )
    .with_location(Location::new().with_file(path.to_path_buf()))
}

/// Apply §9.1 to the Essence Descriptor and the Preface of an ISXD Track
/// File. Returns an empty Vec for a file without an
/// ISXDDataEssenceDescriptor.
pub fn check_isxd_track_file(regxml: &str, path: &Path) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if !is_isxd(regxml) {
        return issues;
    }

    for descriptor in extract_all_fields(regxml, "ISXDDataEssenceDescriptor") {
        match extract_field(&descriptor, "ContainerFormat") {
            None => issues.push(
                ValidationIssue::from_rule(
                    &st2067_202::ContainerFormatMissing,
                    St2067_202Edition::V2023,
                    format!(
                        "MXF {} ISXD Track File: the ISXDDataEssenceDescriptor carries no \
                         Essence Container UL (ContainerFormat); ST 2067-202 §9.1 requires \
                         {FRAME_WRAPPED_ISXD_CONTAINER}.",
                        path.display(),
                    ),
                )
                .with_location(Location::new().with_file(path.to_path_buf())),
            ),
            Some(ul) if !ul_is(&ul, FRAME_WRAPPED_ISXD_CONTAINER) => {
                issues.push(invalid(path, "Essence Descriptor", &format!("`{ul}`")));
            }
            Some(_) => {}
        }
    }

    // The Preface batch: the ISXD container shall be among its ULs. The
    // Preface's EssenceContainers is the only element of that name.
    if let Some(batch) = extract_field(regxml, "EssenceContainers") {
        let uls = extract_all_fields(&batch, "AUID");
        if !uls.iter().any(|ul| ul_is(ul, FRAME_WRAPPED_ISXD_CONTAINER)) {
            issues.push(invalid(
                path,
                "Preface EssenceContainers batch",
                &listed(&uls),
            ));
        }
    }

    issues
}

/// §9.1 on the header partition pack's EssenceContainers batch of an ISXD
/// Track File.
pub fn partition_pack_issue(essence_containers: &[String], path: &Path) -> Option<ValidationIssue> {
    if essence_containers.is_empty()
        || essence_containers
            .iter()
            .any(|ul| ul_is(ul, FRAME_WRAPPED_ISXD_CONTAINER))
    {
        // An empty batch is ST 377-1 NoEssenceContainers.
        return None;
    }
    Some(invalid(
        path,
        "header partition pack EssenceContainers batch",
        &listed(essence_containers),
    ))
}

fn listed(uls: &[String]) -> String {
    if uls.is_empty() {
        "missing (empty batch)".into()
    } else {
        format!(
            "absent (the batch lists {})",
            uls.iter()
                .map(|u| format!("`{u}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regxml(descriptor_ul: Option<&str>, preface_ul: &str) -> String {
        let cf = descriptor_ul
            .map(|u| format!("<ns2:ContainerFormat>{u}</ns2:ContainerFormat>"))
            .unwrap_or_default();
        format!(
            r#"<ns1:Preface><ns1:SourcePackage><ns2:EssenceDescription>
            <ns4:ISXDDataEssenceDescriptor>{cf}
              <ns2:DataEssenceCoding>urn:smpte:ul:060e2b34.04010105.0e090606.00000000</ns2:DataEssenceCoding>
            </ns4:ISXDDataEssenceDescriptor></ns2:EssenceDescription></ns1:SourcePackage>
            <ns2:EssenceContainers>
              <ns3:AUID>urn:smpte:ul:060e2b34.04010103.0d010301.027f0100</ns3:AUID>
              <ns3:AUID>{preface_ul}</ns3:AUID>
            </ns2:EssenceContainers></ns1:Preface>"#
        )
    }

    const WAV: &str = "urn:smpte:ul:060e2b34.0401010d.0d010301.02060200";

    #[test]
    fn conformant_and_version_byte_variant_pass() {
        let p = Path::new("/isxd.mxf");
        assert!(check_isxd_track_file(
            &regxml(
                Some(FRAME_WRAPPED_ISXD_CONTAINER),
                FRAME_WRAPPED_ISXD_CONTAINER
            ),
            p
        )
        .is_empty());
        let v = "urn:smpte:ul:060e2b34.0401010d.0e090607.01010103";
        assert!(check_isxd_track_file(&regxml(Some(v), v), p).is_empty());
    }

    #[test]
    fn wrong_descriptor_and_preface_uls_fire() {
        let issues = check_isxd_track_file(&regxml(Some(WAV), WAV), Path::new("/isxd.mxf"));
        assert_eq!(issues.len(), 2, "{issues:#?}");
        assert!(issues
            .iter()
            .all(|i| i.code == "ST2067-202:2023:9.1/EssenceContainerInvalid"));
    }

    #[test]
    fn missing_descriptor_ul_fires() {
        let issues = check_isxd_track_file(
            &regxml(None, FRAME_WRAPPED_ISXD_CONTAINER),
            Path::new("/isxd.mxf"),
        );
        assert_eq!(issues.len(), 1, "{issues:#?}");
        assert_eq!(issues[0].code, "ST2067-202:2023:9.1/ContainerFormatMissing");
    }

    #[test]
    fn non_isxd_file_is_skipped() {
        let xml = r#"<ns1:Preface><ns2:EssenceContainers><ns3:AUID>urn:smpte:ul:060e2b34.0401010d.0d010301.02060200</ns3:AUID></ns2:EssenceContainers></ns1:Preface>"#;
        assert!(check_isxd_track_file(xml, Path::new("/a.mxf")).is_empty());
    }

    #[test]
    fn partition_pack_batch() {
        let p = Path::new("/isxd.mxf");
        assert!(partition_pack_issue(&[FRAME_WRAPPED_ISXD_CONTAINER.into()], p).is_none());
        assert!(partition_pack_issue(&[], p).is_none());
        assert!(partition_pack_issue(&[WAV.into()], p).is_some());
    }
}
