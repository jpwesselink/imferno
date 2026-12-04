//! The Essence Container items of every Track File: the File Descriptor's
//! Essence Container (ContainerFormat, ST 377-1 Annex F.2, Required) and
//! the Preface EssenceContainers batch, which shall hold every value of
//! the File Descriptors of the Top-Level File Package (ST 377-1 Annex A.2).

use std::path::Path;

use crate::catalogue::st377_1::{self, St377_1Edition};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::{extract_all_fields, extract_field};
use crate::validation::isxd::ul_is;

/// Whether two ULs are the same label (the version byte ignored).
fn same_ul(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim()) || ul_is(a, b)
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

/// `issue` about the header metadata set `set` (see `Location::mxf_set`).
fn on_file(issue: ValidationIssue, path: &Path, set: &str) -> ValidationIssue {
    issue.with_location(Location::mxf_set(path, set))
}

/// Check the Essence Container items of the RegXML of a Track File's
/// header metadata (the Preface and what it references). A file without
/// an EssenceDescription is left to the rules about the descriptor.
/// `holds_triplets` tells whether the essence holds Encrypted Triplets
/// (ST 429-6); it is asked only when the Preface lists the Encrypted
/// Essence Container label.
pub fn check_essence_container_items(
    regxml: &str,
    path: &Path,
    st377_1: St377_1Edition,
    holds_triplets: impl FnOnce() -> bool,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    // No descriptor (or one the reference does not resolve to) is
    // reported by the rules about the descriptor.
    let Some(description) = extract_field(regxml, "EssenceDescription").filter(|d| d.contains('<'))
    else {
        return issues;
    };
    let descriptor: Vec<String> = extract_all_fields(&description, "ContainerFormat")
        .into_iter()
        .map(|ul| ul.trim().to_string())
        .filter(|ul| !ul.is_empty())
        .collect();
    if descriptor.is_empty() {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st377_1::FileDescriptorEssenceContainerMissing,
                st377_1,
                "This track file's essence descriptor does not state its essence container.",
            )
            .with_detail(format!(
                "MXF {}: the File Descriptor of the Top-Level File Package carries no \
                 Essence Container UL (ContainerFormat), a Required File Descriptor item \
                 (ST 377-1 Annex F.2).",
                path.display(),
            )),
            path,
            &crate::mxf::places::file_descriptor(regxml),
        ));
    }
    // The Preface's EssenceContainers is the only element of that name.
    let batch = extract_field(regxml, "EssenceContainers")
        .map(|b| extract_all_fields(&b, "AUID"))
        .unwrap_or_default();
    // ST 429-6:2006 §4: in a Track File with Encrypted Triplets the
    // Encrypted Essence Container label replaces the label of the essence
    // in the Preface, and the File Descriptor keeps the plaintext one.
    // The label without triplets in the essence is compared as any other.
    let encrypted = batch.iter().any(|b| {
        crate::mxf::audio_mca::parse_ul_bytes(b)
            .is_some_and(|l| crate::mxf::encryption::is_encrypted_container(&l))
    }) && holds_triplets();
    let absent: Vec<&str> = descriptor
        .iter()
        .filter(|d| !encrypted && !batch.iter().any(|b| same_ul(b, d)))
        .map(String::as_str)
        .collect();
    if !absent.is_empty() {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st377_1::PrefaceEssenceContainersIncomplete,
                st377_1,
                "The Preface of this track file does not list its essence container.",
            )
            .with_detail(format!(
                "MXF {}: the Preface EssenceContainers batch ({}) does not contain the \
                 Essence Container UL {} of the File Descriptor (ST 377-1 Annex A.2).",
                path.display(),
                quoted(&batch),
                quoted(&absent),
            )),
            path,
            "Preface",
        ));
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAV: &str = "urn:smpte:ul:060e2b34.0401010d.0d010301.02060200";
    const J2K: &str = "urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600";
    const ED: St377_1Edition = St377_1Edition::V2011;

    fn regxml(descriptor_ul: Option<&str>, preface_ul: &str) -> String {
        let cf = descriptor_ul
            .map(|u| format!("<ns2:ContainerFormat>{u}</ns2:ContainerFormat>"))
            .unwrap_or_default();
        format!(
            r#"<ns1:Preface><ns1:SourcePackage><ns2:EssenceDescription>
            <ns1:WAVEPCMDescriptor>{cf}</ns1:WAVEPCMDescriptor></ns2:EssenceDescription></ns1:SourcePackage>
            <ns2:EssenceContainers><ns3:AUID>{preface_ul}</ns3:AUID></ns2:EssenceContainers></ns1:Preface>"#
        )
    }

    fn codes(issues: &[ValidationIssue]) -> Vec<&str> {
        issues.iter().map(|i| i.code.as_str()).collect()
    }

    #[test]
    fn conformant_and_version_byte_variant_pass() {
        let p = Path::new("/a.mxf");
        assert!(check_essence_container_items(&regxml(Some(WAV), WAV), p, ED, || false).is_empty());
        let v = "urn:smpte:ul:060e2b34.04010101.0d010301.02060200";
        assert!(check_essence_container_items(&regxml(Some(v), WAV), p, ED, || false).is_empty());
    }

    /// ST 429-6 §4: the Encrypted Essence Container label stands for the
    /// label of the essence it encrypts, when the essence holds Encrypted
    /// Triplets.
    #[test]
    fn the_encrypted_label_replaces_the_plaintext_one() {
        let enc = "urn:smpte:ul:060e2b34.04010107.0d010301.020b0100";
        let p = Path::new("/a.mxf");
        assert!(check_essence_container_items(&regxml(Some(WAV), enc), p, ED, || true).is_empty());
        assert_eq!(
            codes(&check_essence_container_items(
                &regxml(Some(WAV), enc),
                p,
                ED,
                || false
            )),
            ["ST377-1:2011:A.2/PrefaceEssenceContainersIncomplete"]
        );
    }

    #[test]
    fn preface_without_the_descriptor_ul_fires() {
        let issues =
            check_essence_container_items(&regxml(Some(WAV), J2K), Path::new("/a.mxf"), ED, || {
                false
            });
        assert_eq!(
            codes(&issues),
            ["ST377-1:2011:A.2/PrefaceEssenceContainersIncomplete"]
        );
    }

    #[test]
    fn missing_descriptor_ul_fires() {
        let issues = check_essence_container_items(
            &regxml(None, WAV),
            Path::new("/a.mxf"),
            St377_1Edition::V2019,
            || false,
        );
        assert_eq!(
            codes(&issues),
            ["ST377-1:2019:F.2/FileDescriptorEssenceContainerMissing"]
        );
    }

    #[test]
    fn file_without_essence_description_is_skipped() {
        let xml = format!(
            "<ns1:Preface><ns2:EssenceContainers><ns3:AUID>{WAV}</ns3:AUID></ns2:EssenceContainers></ns1:Preface>"
        );
        assert!(check_essence_container_items(&xml, Path::new("/a.mxf"), ED, || false).is_empty());
    }
}
