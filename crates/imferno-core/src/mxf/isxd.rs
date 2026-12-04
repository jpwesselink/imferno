//! The Essence Container UL of an ISXD Track File, evaluated against the
//! RegXML produced by `mxf::metadata::parse_mxf_to_regxml`.
//!
//! Each finding cites the clause whose SHALL it enforces:
//!
//! - ST 2067-202:2023 §9.1: "The value for the Essence Container UL shall be
//!   as defined in Table 3" (FrameWrappedISXDContainer). Checked on the
//!   ISXDDataEssenceDescriptor.
//!
//! The presence of the Essence Container (ST 377-1 Annex F.2) and the
//! Preface batch (Annex A.2) are checked for every Track File by
//! `mxf::essence_container_items`.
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

/// `issue` about the header metadata set `set` (see `Location::mxf_set`).
fn on_file(issue: ValidationIssue, path: &Path, set: &str) -> ValidationIssue {
    issue.with_location(Location::mxf_set(path, set))
}

/// Check the Essence Descriptor of an ISXD Track File. Returns an empty
/// Vec for a file without an ISXDDataEssenceDescriptor.
pub fn check_isxd_track_file(regxml: &str, path: &Path) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if !is_isxd(regxml) {
        return issues;
    }

    for (k, descriptor) in extract_all_fields(regxml, "ISXDDataEssenceDescriptor")
        .into_iter()
        .enumerate()
    {
        let set = format!("ISXDDataEssenceDescriptor[{}]", k + 1);
        // §7.1: frame wrapping "as specified in SMPTE ST 379-2"; ST 379-2:2010
        // §7: encoders "shall add a ContainerConstraintSubDescriptor" to the
        // top-most File Descriptor.
        if !descriptor.contains("ContainerConstraintsSubDescriptor") {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_202::ContainerConstraintsSubDescriptorMissing,
                    St2067_202Edition::V2023,
                    "This ISXD track file has no container constraints sub-descriptor.",
                )
                .with_detail(format!(
                    "MXF {} ISXD Track File: the SubDescriptors of the \
                     ISXDDataEssenceDescriptor hold no ContainerConstraintsSubDescriptor; \
                     ST 2067-202:2023 §7.1 (frame wrapping as specified in ST 379-2) and \
                     ST 379-2:2010 §7: encoders \"shall add a ContainerConstraintSubDescriptor\".",
                    path.display(),
                )),
                path,
                &set,
            ));
        }
        match extract_field(&descriptor, "ContainerFormat")
            .map(|ul| ul.trim().to_string())
            .filter(|ul| !ul.is_empty())
        {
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
                &set,
            )),
            _ => {}
        }
    }

    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regxml(descriptor_ul: Option<&str>, preface_ul: &str) -> String {
        regxml_with(descriptor_ul, preface_ul, true)
    }

    fn regxml_with(descriptor_ul: Option<&str>, preface_ul: &str, constraints: bool) -> String {
        let subs = if constraints {
            "<ns2:SubDescriptors><ns4:ContainerConstraintsSubDescriptor/></ns2:SubDescriptors>"
        } else {
            ""
        };
        let cf = descriptor_ul
            .map(|u| format!("<ns2:ContainerFormat>{u}</ns2:ContainerFormat>"))
            .unwrap_or_default();
        format!(
            r#"<ns1:Preface><ns1:SourcePackage><ns2:EssenceDescription>
            <ns4:ISXDDataEssenceDescriptor>{cf}{subs}
              <ns2:DataEssenceCoding>urn:smpte:ul:060e2b34.04010105.0e090606.00000000</ns2:DataEssenceCoding>
            </ns4:ISXDDataEssenceDescriptor></ns2:EssenceDescription></ns1:SourcePackage>
            <ns2:EssenceContainers>
              <ns3:AUID>urn:smpte:ul:060e2b34.04010103.0d010301.027f0100</ns3:AUID>
              <ns3:AUID>{preface_ul}</ns3:AUID>
            </ns2:EssenceContainers></ns1:Preface>"#
        )
    }

    const WAV: &str = "urn:smpte:ul:060e2b34.0401010d.0d010301.02060200";

    fn codes(issues: &[ValidationIssue]) -> Vec<&str> {
        issues.iter().map(|i| i.code.as_str()).collect()
    }

    #[test]
    fn conformant_and_version_byte_variant_pass() {
        let p = Path::new("/isxd.mxf");
        let ok = FRAME_WRAPPED_ISXD_CONTAINER;
        assert!(check_isxd_track_file(&regxml(Some(ok), ok), p).is_empty());
        let v = "urn:smpte:ul:060e2b34.0401010d.0e090607.01010103";
        assert!(check_isxd_track_file(&regxml(Some(v), v), p).is_empty());
        assert!(check_isxd_track_file(&regxml(Some(v), ok), p).is_empty());
    }

    #[test]
    fn wrong_descriptor_ul_listed_in_the_preface_is_only_the_value() {
        let issues = check_isxd_track_file(&regxml(Some(WAV), WAV), Path::new("/isxd.mxf"));
        assert_eq!(
            codes(&issues),
            ["ST2067-202:2023:9.1/EssenceContainerInvalid"]
        );
    }

    #[test]
    fn missing_container_constraints_sub_descriptor_fires() {
        let ok = FRAME_WRAPPED_ISXD_CONTAINER;
        let issues =
            check_isxd_track_file(&regxml_with(Some(ok), ok, false), Path::new("/isxd.mxf"));
        assert_eq!(
            codes(&issues),
            ["ST2067-202:2023:7.1/ContainerConstraintsSubDescriptorMissing"]
        );
    }

    #[test]
    fn non_isxd_file_is_skipped() {
        let xml = r#"<ns1:Preface><ns2:EssenceContainers><ns3:AUID>urn:smpte:ul:060e2b34.0401010d.0d010301.02060200</ns3:AUID></ns2:EssenceContainers></ns1:Preface>"#;
        assert!(check_isxd_track_file(xml, Path::new("/a.mxf")).is_empty());
    }
}
