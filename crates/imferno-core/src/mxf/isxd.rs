//! The Essence Container UL of an ISXD Track File, evaluated against the
//! RegXML produced by `mxf::metadata::parse_mxf_to_regxml`.
//!
//! Each finding cites the clause whose SHALL it enforces:
//!
//! - ST 2067-202:2023 §9.1: "The value for the Essence Container UL shall be
//!   as defined in Table 3" (FrameWrappedISXDContainer). Checked on the
//!   ISXDDataEssenceDescriptor.
//! - ST 377-1 Annex F.2: the File Descriptor's Essence Container is a
//!   Required ("Req") item, which an encoder shall encode (§4.4 Table 3).
//! - ST 377-1 Annex A.2 (Preface) and §7.1 (Partition Pack): the
//!   EssenceContainers "Batch shall contain all values that appear in the
//!   Essence Container Property of all File Descriptors". [`check_isxd_track_file`]
//!   checks the Preface; [`partition_pack_issue`] checks the header
//!   partition pack batch the package pass reads.
//!
//! The ST 377-1 edition is the file's ([`crate::validation::mxf_editions`]).
//!
//! Native-only (same constraint as other `mxf::*` essence modules).

use std::path::Path;

use crate::catalogue::st2067_202::{self, St2067_202Edition};
use crate::catalogue::st377_1::{self, St377_1Edition};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::{extract_all_fields, extract_field};
use crate::validation::isxd::{ul_is, FRAME_WRAPPED_ISXD_CONTAINER};

/// Whether the RegXML is that of an ISXD Track File.
pub fn is_isxd(regxml: &str) -> bool {
    regxml.contains("ISXDDataEssenceDescriptor")
}

/// The Essence Container values (ContainerFormat) of the
/// ISXDDataEssenceDescriptors in the RegXML.
pub fn descriptor_containers(regxml: &str) -> Vec<String> {
    extract_all_fields(regxml, "ISXDDataEssenceDescriptor")
        .iter()
        .filter_map(|d| extract_field(d, "ContainerFormat"))
        .map(|ul| ul.trim().to_string())
        .filter(|ul| !ul.is_empty())
        .collect()
}

/// Whether two ULs are the same label (the version byte ignored).
fn same_ul(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim()) || ul_is(a, b)
}

/// The descriptor values that `batch` does not contain.
fn absent_from<'a>(batch: &[String], descriptor: &'a [String]) -> Vec<&'a str> {
    descriptor
        .iter()
        .filter(|d| !batch.iter().any(|b| same_ul(b, d)))
        .map(String::as_str)
        .collect()
}

fn on_file(issue: ValidationIssue, path: &Path) -> ValidationIssue {
    issue.with_location(Location::new().with_file(path.to_path_buf()))
}

fn quoted(uls: &[impl AsRef<str>]) -> String {
    if uls.is_empty() {
        return "no ULs".into();
    }
    uls.iter()
        .map(|u| format!("`{}`", u.as_ref()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Check the Essence Descriptor and the Preface of an ISXD Track File.
/// Returns an empty Vec for a file without an ISXDDataEssenceDescriptor.
pub fn check_isxd_track_file(
    regxml: &str,
    path: &Path,
    st377_1: St377_1Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if !is_isxd(regxml) {
        return issues;
    }

    for descriptor in extract_all_fields(regxml, "ISXDDataEssenceDescriptor") {
        match extract_field(&descriptor, "ContainerFormat")
            .map(|ul| ul.trim().to_string())
            .filter(|ul| !ul.is_empty())
        {
            None => issues.push(on_file(
                ValidationIssue::from_rule(
                    &st377_1::FileDescriptorEssenceContainerMissing,
                    st377_1,
                    "This ISXD track file does not state its essence container.",
                )
                .with_detail(format!(
                    "MXF {} ISXD Track File: the ISXDDataEssenceDescriptor carries no \
                         Essence Container UL (ContainerFormat), a Required File Descriptor \
                         item (ST 377-1 Annex F.2).",
                    path.display(),
                )),
                path,
            )),
            Some(ul) if !ul_is(&ul, FRAME_WRAPPED_ISXD_CONTAINER) => issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_202::EssenceContainerInvalid,
                    St2067_202Edition::V2023,
                    "This ISXD track file is not in the frame-wrapped ISXD container.",
                )
                .with_detail(format!(
                    "MXF {} ISXD Track File: the Essence Container UL in the Essence \
                         Descriptor is `{ul}`, not the Frame Wrapped ISXD Container UL \
                         {FRAME_WRAPPED_ISXD_CONTAINER} (ST 2067-202 §9.1 Table 3).",
                    path.display(),
                )),
                path,
            )),
            Some(_) => {}
        }
    }

    // The Preface batch shall contain the descriptors' values. The
    // Preface's EssenceContainers is the only element of that name.
    let descriptor = descriptor_containers(regxml);
    let batch = extract_field(regxml, "EssenceContainers")
        .map(|b| extract_all_fields(&b, "AUID"))
        .unwrap_or_default();
    let absent = absent_from(&batch, &descriptor);
    if !absent.is_empty() {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st377_1::PrefaceEssenceContainersIncomplete,
                st377_1,
                "The Preface of this ISXD track file does not list its essence container.",
            )
            .with_detail(format!(
                "MXF {} ISXD Track File: the Preface EssenceContainers batch ({}) does \
                     not contain the Essence Container UL {} of the Essence Descriptor \
                     (ST 377-1 Annex A.2).",
                path.display(),
                quoted(&batch),
                quoted(&absent),
            )),
            path,
        ));
    }

    issues
}

/// ST 377-1 §7.1 on the header partition pack's EssenceContainers batch of
/// an ISXD Track File: it shall contain the descriptors' Essence Container
/// values (`descriptor`, from [`descriptor_containers`]).
pub fn partition_pack_issue(
    essence_containers: &[String],
    descriptor: &[String],
    path: &Path,
    st377_1: St377_1Edition,
) -> Option<ValidationIssue> {
    if essence_containers.is_empty() {
        // An empty batch is ST 377-1 NoEssenceContainers.
        return None;
    }
    let absent = absent_from(essence_containers, descriptor);
    if absent.is_empty() {
        return None;
    }
    Some(on_file(
        ValidationIssue::from_rule(
            &st377_1::PartitionEssenceContainersIncomplete,
            st377_1,
            "The header partition of this ISXD track file does not list its essence container.",
        )
        .with_detail(format!(
            "MXF {} ISXD Track File: the header partition pack EssenceContainers batch \
                 ({}) does not contain the Essence Container UL {} of the Essence Descriptor \
                 (ST 377-1 §7.1).",
            path.display(),
            quoted(essence_containers),
            quoted(&absent),
        )),
        path,
    ))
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
    const ED: St377_1Edition = St377_1Edition::V2011;

    fn codes(issues: &[ValidationIssue]) -> Vec<&str> {
        issues.iter().map(|i| i.code.as_str()).collect()
    }

    #[test]
    fn conformant_and_version_byte_variant_pass() {
        let p = Path::new("/isxd.mxf");
        let ok = FRAME_WRAPPED_ISXD_CONTAINER;
        assert!(check_isxd_track_file(&regxml(Some(ok), ok), p, ED).is_empty());
        let v = "urn:smpte:ul:060e2b34.0401010d.0e090607.01010103";
        assert!(check_isxd_track_file(&regxml(Some(v), v), p, ED).is_empty());
        assert!(check_isxd_track_file(&regxml(Some(v), ok), p, ED).is_empty());
    }

    #[test]
    fn wrong_descriptor_ul_listed_in_the_preface_is_only_the_value() {
        let issues = check_isxd_track_file(&regxml(Some(WAV), WAV), Path::new("/isxd.mxf"), ED);
        assert_eq!(
            codes(&issues),
            ["ST2067-202:2023:9.1/EssenceContainerInvalid"]
        );
    }

    #[test]
    fn preface_without_the_descriptor_ul_fires() {
        let p = Path::new("/isxd.mxf");
        let issues = check_isxd_track_file(&regxml(Some(FRAME_WRAPPED_ISXD_CONTAINER), WAV), p, ED);
        assert_eq!(
            codes(&issues),
            ["ST377-1:2011:A.2/PrefaceEssenceContainersIncomplete"]
        );
        let issues = check_isxd_track_file(
            &regxml(Some(WAV), FRAME_WRAPPED_ISXD_CONTAINER),
            p,
            St377_1Edition::V2019,
        );
        assert_eq!(
            codes(&issues),
            [
                "ST2067-202:2023:9.1/EssenceContainerInvalid",
                "ST377-1:2019:A.2/PrefaceEssenceContainersIncomplete"
            ]
        );
    }

    #[test]
    fn missing_descriptor_ul_fires() {
        let issues = check_isxd_track_file(
            &regxml(None, FRAME_WRAPPED_ISXD_CONTAINER),
            Path::new("/isxd.mxf"),
            ED,
        );
        assert_eq!(
            codes(&issues),
            ["ST377-1:2011:F.2/FileDescriptorEssenceContainerMissing"]
        );
    }

    #[test]
    fn non_isxd_file_is_skipped() {
        let xml = r#"<ns1:Preface><ns2:EssenceContainers><ns3:AUID>urn:smpte:ul:060e2b34.0401010d.0d010301.02060200</ns3:AUID></ns2:EssenceContainers></ns1:Preface>"#;
        assert!(check_isxd_track_file(xml, Path::new("/a.mxf"), ED).is_empty());
    }

    #[test]
    fn partition_pack_batch() {
        let p = Path::new("/isxd.mxf");
        let isxd = [FRAME_WRAPPED_ISXD_CONTAINER.to_string()];
        let wav = [WAV.to_string()];
        assert!(partition_pack_issue(&isxd, &isxd, p, ED).is_none());
        assert!(partition_pack_issue(&wav, &wav, p, ED).is_none());
        assert!(partition_pack_issue(&[], &isxd, p, ED).is_none());
        assert!(partition_pack_issue(&wav, &[], p, ED).is_none());
        let issue = partition_pack_issue(&wav, &isxd, p, ED).expect("absent");
        assert_eq!(
            issue.code,
            "ST377-1:2011:7.1/PartitionEssenceContainersIncomplete"
        );
    }
}
