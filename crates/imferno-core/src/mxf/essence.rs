//! MXF essence-header validation backed by `smpte-mxf` (the
//! SMPTE-reference `regxmllib` port, verified semantically identical
//! to its Java counterpart across 75 real-world IMF MXFs).
//!
//! This module covers the partition-pack layer: the operational pattern
//! (ST 2067-2 §5.1.1, ST 2067-5 §5.2.1, ST 377-1 §8.3.3 marker bit), the
//! partition order and status (ST 377-1 §6.2.4, §6.2.5), the Run-In
//! (§6.2.1), the footer partition (§6.2.7), the EssenceContainers batches
//! against the File Descriptors (§7.1), and the KAG size and essence
//! container label of an IMF Essence Component (ST 2067-5 §5.2.5, §5.2.2).
//!
//! Full header-metadata-set parsing (Preface, MaterialPackage,
//! AudioChannelLabelSubDescriptor, etc.) lives in `mxf::metadata`
//! which pulls in the `regxml` crate; this module is partition-only
//! so the integration shape and dependency surface stay small.

use std::io::{Read, Seek};
use std::path::Path;

use smpte_klv::KlvStream;
use smpte_mxf::{
    is_partition_pack_key, seek_header_partition, MxfError, PartitionKind, PartitionPack,
    PartitionStatus,
};
use smpte_types::Ul;

use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::catalogue::st2067_5::{self, St2067_5Edition};
use crate::catalogue::st377_1::{self, St377_1Edition};
use crate::diagnostics::{Location, ValidationIssue};

/// SMPTE Operational Pattern 1A UL — bytes per ST 378:2004 §6.
///
/// IMF mandates OP1a via ST 2067-2 §5.1.1 (Track Files conform to
/// ST 2067-5); ST 377-1:2011 §8.3.3 defines the OP UL.
const OP1A_UL_BYTES: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x01, 0x01, 0x00,
];

/// Mask used when comparing an OP UL against OP1a. Ignored bytes (1-based):
/// 6 (registry designator) and 8 (version) vary across SMPTE registry
/// revisions; 15 carries the qualifier bits, checked separately against
/// ST 2067-5 §5.2.1 (see [`OP_QUALIFIER_IMF`]); 16 is reserved. The OP
/// identity is bytes 13-14 (item and package complexity 01 01).
const OP_UL_MATCH_MASK: u128 = 0xffff_ffff_ff00_ff00_ffff_ffff_ffff_0000;

/// The Operational Pattern UL `op` is OP1a (compared under
/// [`OP_UL_MATCH_MASK`]).
pub(crate) fn is_op1a(op: &[u8; 16]) -> bool {
    let op1a = u128::from_be_bytes(OP1A_UL_BYTES);
    (u128::from_be_bytes(*op) & OP_UL_MATCH_MASK) == (op1a & OP_UL_MATCH_MASK)
}

/// The OP UL byte 15 bits ST 2067-5 §5.2.1 sets to 0 for an IMF Essence
/// Component: bit 1 (internal essence), bit 2 (stream file) and bit 3
/// (uni-track). Bit 0 is the ST 377-1 Table 11 marker bit, checked under
/// ST 377-1; bits 4-7 are reserved and not checked.
const OP_QUALIFIER_IMF_BITS: u8 = 0x0e;

/// Whether an OP UL is a Generalized Operational Pattern (ST 377-1 §8.3.3
/// Table 10): the OP label prefix (byte 8, the version, ignored) and bytes
/// 13 and 14 (item and package complexity) in 01h-03h.
fn is_generalized_op(ul: &[u8; 16]) -> bool {
    const PREFIX: [u8; 12] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x0d, 0x01, 0x02, 0x01,
    ];
    ul[..12]
        .iter()
        .zip(PREFIX)
        .enumerate()
        .all(|(i, (a, b))| i == 7 || *a == b)
        && (1..=3).contains(&ul[12])
        && (1..=3).contains(&ul[13])
}

/// The Generic Container multiple-wrappings label
/// (060e2b34.0401010x.0d010301.027f01xx) some writers list next to the
/// specific essence container label; it names no container of its own.
fn is_multiple_wrappings_label(ul: &[u8; 16]) -> bool {
    const PREFIX: [u8; 15] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x00, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x7f, 0x01,
    ];
    ul[..15]
        .iter()
        .zip(PREFIX)
        .enumerate()
        .all(|(i, (a, b))| i == 7 || *a == b)
}

/// A Generic Container mapping label (ST 379-1/-2 essence container
/// labels, 060e2b34.0401010x.0d010301.02xxxxxx), byte 8 (the version)
/// ignored.
fn is_generic_container_label(ul: &[u8; 16]) -> bool {
    ul[..7] == [0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01]
        && ul[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x02]
}

/// An essence container label under the SMPTE essence container node
/// (060e2b34.0401010x.0d010301, ST 379-2 Table 4 bytes 9-12): byte 13 then
/// names the container kind, 02h being the MXF Generic Container.
fn is_essence_container_node_label(ul: &[u8; 16]) -> bool {
    ul[..7] == [0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01] && ul[8..12] == [0x0d, 0x01, 0x03, 0x01]
}

/// Essence container labels that IMF plug-in specifications prescribe for
/// their Generic Container mappings outside the 0d010301.02 node, byte 8
/// (the version) ignored. ST 2067-202:2023 §9.1 Table 3 (ISXD,
/// frame-wrapped), which §7 maps into the MXF Generic Container. The IAB
/// label of ST 2067-201 (0d010301.021d0101) is under the Generic Container
/// node, and ST 2067-203 and ST 2067-204 use the labels of ST 2127-1 and
/// ST 382, which are under it too.
const PLUG_IN_GC_LABELS: &[[u8; 16]] = &[[
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x05, 0x0e, 0x09, 0x06, 0x07, 0x01, 0x01, 0x01, 0x03,
]];

/// Whether an essence container label names a Generic Container mapping:
/// `Some(true)` for the ST 379-2 Generic Container labels and the labels
/// of [`PLUG_IN_GC_LABELS`], `Some(false)` for another container kind under
/// the essence container node (ST 379-2 Table 4 byte 13 other than 02h),
/// `None` for a label imferno does not know.
pub(crate) fn generic_container_mapping(ul: &[u8; 16]) -> Option<bool> {
    if is_generic_container_label(ul) || PLUG_IN_GC_LABELS.iter().any(|l| same_label(l, ul)) {
        Some(true)
    } else if is_essence_container_node_label(ul) {
        Some(false)
    } else {
        None
    }
}

/// Two ULs are the same label, the version byte (byte 8) ignored (ST 377-1
/// §6.3 notes ST 336 allows it).
fn same_label(a: &[u8; 16], b: &[u8; 16]) -> bool {
    a.iter()
        .zip(b)
        .enumerate()
        .all(|(i, (x, y))| i == 7 || x == y)
}

/// ST 377-1 §6.2.1 (Run-In) and §6.2.7 (Footer Partition), and the
/// coverage notice when the footer could not be located.
fn check_file_structure(
    path: &Path,
    header_offset: u64,
    pack: &PartitionPack,
    footer: &FooterSearch,
    st377_1: St377_1Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    // `at`: the Run-In or the header partition pack.
    let on_file = |at: u64, i: ValidationIssue| i.with_location(Location::at_offset(path, at));
    let generalized = is_generalized_op(pack.operational_pattern.as_bytes());
    if generalized && header_offset > 0 {
        issues.push(on_file(
            0,
            ValidationIssue::from_rule(
                &st377_1::RunInPresent,
                st377_1,
                format!(
                    "This MXF file starts with {header_offset} bytes before its header partition."
                ),
            )
            .with_suggestion("Remove the bytes in front of the header partition.")
            .with_detail(format!(
                "MXF file at {} has a {header_offset}-byte Run-In before the Header Partition; \
                 ST 377-1 §6.2.1: a Run-In shall not be present in Generalized Operational \
                 Patterns (OP UL {})",
                path.display(),
                format_ul(pack.operational_pattern.as_bytes()),
            )),
        ));
    }
    match footer {
        // The header partition pack, whose FooterPartition names none.
        FooterSearch::Absent if generalized => issues.push(on_file(
            header_offset,
            ValidationIssue::from_rule(
                &st377_1::FooterPartitionMissing,
                st377_1,
                "This MXF file has no footer partition.",
            )
            .with_suggestion("The file may be truncated; re-export or re-transfer it.")
            .with_detail(format!(
                "MXF file at {}: no Footer Partition was found (FooterPartition item, Random \
                 Index Pack and a walk of the KLV items to the end of the file); ST 377-1 §6.2.7 \
                 requires it for Generalized Operational Patterns",
                path.display(),
            )),
        )),
        FooterSearch::Unknown => issues.push(on_file(
            header_offset,
            ValidationIssue::from_rule(
                &imferno::MxfFooterNotLocated,
                ImfernoEdition::Current,
                "Skipped the footer checks of this MXF file: its footer partition could not be found.",
            )
            .with_detail(format!(
                "MXF file at {}: the FooterPartition item and the Random Index Pack do not \
                 point at a footer partition pack, and the KLV items could not be walked to the \
                 end of the file. Footer presence (ST 377-1 §6.2.7), its essence container \
                 batch (§7.1) and KAG size (ST 2067-5 §5.2.5) were not checked",
                path.display(),
            )),
        )),
        _ => {}
    }
    issues
}

/// ST 2067-5 §5.2.5 (KAG size 1, header and footer partition packs) and
/// §5.2.2 (one essence container label, header partition pack).
fn check_essence_component(
    path: &Path,
    header_offset: u64,
    header: &PartitionPack,
    footer: &FooterSearch,
    st2067_5_ed: St2067_5Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    // `at`: the Run-In or the partition pack the finding is about.
    let on_file = |at: u64, i: ValidationIssue| i.with_location(Location::at_offset(path, at));
    let generalized = is_generalized_op(header.operational_pattern.as_bytes());
    // §5.3: no run-in and a footer. (Header metadata in the header
    // partition is ST 377-1 §6.1.1, MissingHeaderMetadata.)
    // With a Generalized OP, ST 377-1 §6.2.1 and §6.2.7 report the run-in
    // and the missing footer (check_file_structure).
    if !generalized && header_offset > 0 {
        issues.push(on_file(
            0,
            ValidationIssue::from_rule(
                &st2067_5::HeaderPartitionNotAtStart,
                st2067_5_ed,
                format!(
                    "This MXF file starts with {header_offset} bytes before its header partition."
                ),
            )
            .with_suggestion("Remove the bytes in front of the header partition.")
            .with_detail(format!(
                "MXF file at {}: the header partition pack is at byte {header_offset}; \
                 ST 2067-5 §5.3: the header partition shall start at the first byte of the \
                 file, with no run-in",
                path.display(),
            )),
        ));
    }
    if !generalized && matches!(footer, FooterSearch::Absent) {
        issues.push(on_file(
            header_offset,
            ValidationIssue::from_rule(
                &st2067_5::FooterPartitionMissing,
                st2067_5_ed,
                "This MXF file has no footer partition.",
            )
            .with_suggestion("The file may be truncated; re-export or re-transfer it.")
            .with_detail(format!(
                "MXF file at {}: no footer partition was found (FooterPartition item, Random \
                 Index Pack and a walk of the KLV items to the end of the file); ST 2067-5 \
                 §5.3: all files shall have a footer partition",
                path.display(),
            )),
        ));
    }
    let footer = match footer {
        FooterSearch::Found(f, at) => Some((f, *at)),
        _ => None,
    };
    for (which, at, pack) in std::iter::once(("header", header_offset, header))
        .chain(footer.map(|(f, at)| ("footer", at, f)))
    {
        if pack.kag_size != 1 {
            issues.push(on_file(
                at,
                ValidationIssue::from_rule(
                    &st2067_5::KagSizeNotOne,
                    st2067_5_ed,
                    format!(
                        "The {which} partition of this MXF file uses a KAG size of {}; IMF requires 1.",
                        pack.kag_size
                    ),
                )
                .with_detail(format!(
                    "MXF file at {}: {which} partition pack KAGSize = {}; ST 2067-5 §5.2.5 \
                     requires a KAG size of 1",
                    path.display(),
                    pack.kag_size,
                )),
            ));
        }
    }
    // §5.3: a footer that carries header metadata is closed and complete.
    if let Some((f, at)) = footer.filter(|(f, _)| f.header_byte_count > 0) {
        if !matches!(f.status, PartitionStatus::ClosedComplete) {
            issues.push(on_file(
                at,
                ValidationIssue::from_rule(
                    &st2067_5::FooterNotClosedComplete,
                    st2067_5_ed,
                    "The footer partition of this MXF file carries header metadata but is not marked closed and complete.",
                )
                .with_detail(format!(
                    "MXF file at {}: footer partition pack {:?} with HeaderByteCount {}; \
                     ST 2067-5 §5.3: a footer with a copy of the header metadata shall be \
                     marked closed and complete",
                    path.display(),
                    f.status,
                    f.header_byte_count,
                )),
            ));
        }
    }
    let labels: Vec<&Ul> = header
        .essence_containers
        .iter()
        .filter(|ul| !is_multiple_wrappings_label(ul.as_bytes()))
        .collect();
    // §5.1.2: the essence is wrapped in the Generic Container. A label
    // imferno does not know is a coverage notice, not an Error.
    let (not_gc, unknown): (Vec<&Ul>, Vec<&Ul>) = labels
        .iter()
        .filter(|ul| generic_container_mapping(ul.as_bytes()) != Some(true))
        .partition(|ul| generic_container_mapping(ul.as_bytes()) == Some(false));
    let join = |uls: &[&Ul]| {
        uls.iter()
            .map(|ul| format_ul(ul.as_bytes()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if !not_gc.is_empty() {
        issues.push(on_file(
            header_offset,
            ValidationIssue::from_rule(
                &st2067_5::EssenceContainerNotGenericContainer,
                st2067_5_ed,
                "This MXF file lists an essence container that is not an MXF Generic Container mapping.",
            )
            .with_detail(format!(
                "MXF file at {}: header partition pack EssenceContainers {}; ST 2067-5 §5.1.2 \
                 requires the MXF Generic Container (ST 379-2 Table 4: byte 13 of the label \
                 is 02h)",
                path.display(),
                join(&not_gc),
            )),
        ));
    }
    if !unknown.is_empty() {
        issues.push(on_file(
            header_offset,
            ValidationIssue::from_rule(
                &imferno::EssenceContainerNotRecognised,
                imferno::ImfernoEdition::Current,
                "This MXF file lists an essence container label imferno does not know; its Generic Container wrapping was not checked.",
            )
            .with_detail(format!(
                "MXF file at {}: header partition pack EssenceContainers {}; not a Generic \
                 Container label (060e2b34.0401010x.0d010301.02...) nor an essence container \
                 label an IMF plug-in specification prescribes; ST 2067-5 §5.1.2 not checked \
                 for it",
                path.display(),
                join(&unknown),
            )),
        ));
    }
    // §5.1.8 and §5.1.1 item 4: PCM audio is clip-wrapped.
    let pcm_not_clip: Vec<String> = labels
        .iter()
        .filter(|ul| {
            let b = ul.as_bytes();
            is_generic_container_label(b)
                && crate::mxf::partitions::is_pcm_mapping(b)
                && crate::mxf::partitions::wrapping(b)
                    != Some(crate::mxf::partitions::Wrapping::Clip)
        })
        .map(|ul| format_ul(ul.as_bytes()))
        .collect();
    if !pcm_not_clip.is_empty() {
        issues.push(on_file(
            header_offset,
            ValidationIssue::from_rule(
                &st2067_5::PcmAudioNotClipWrapped,
                st2067_5_ed,
                "The PCM audio of this MXF file is not clip-wrapped.",
            )
            .with_detail(format!(
                "MXF file at {}: essence container label {}; ST 2067-5 §5.1.8: PCM audio files \
                 shall be clip-wrapped (byte 15 of the label 02h)",
                path.display(),
                pcm_not_clip.join(", "),
            )),
        ));
    }
    if labels.len() != 1 {
        issues.push(on_file(
            header_offset,
            ValidationIssue::from_rule(
                &st2067_5::EssenceContainerLabelNotSingle,
                st2067_5_ed,
                format!(
                    "This MXF file lists {} essence container labels; IMF requires one.",
                    labels.len()
                ),
            )
            .with_detail(format!(
                "MXF file at {}: the header partition pack EssenceContainers batch lists {}; \
                 ST 2067-5 §5.2.2: IMF Essence Components shall each specify one essence \
                 container label",
                path.display(),
                if labels.is_empty() {
                    "no label".to_string()
                } else {
                    join(&labels)
                },
            )),
        ));
    }
    issues
}

/// ST 2067-5 §5.3 (the header or the footer is marked closed and
/// complete) and §5.1.5 (a closed and complete file contains a Random
/// Index Pack). `footer` is the footer partition pack when it was found;
/// the caller skips this when the footer could not be located.
fn check_completion(
    path: &Path,
    (header_at, footer_at): (u64, u64),
    header: &PartitionPack,
    footer: Option<&PartitionPack>,
    has_rip: bool,
    ed: St2067_5Edition,
) -> Option<ValidationIssue> {
    let closed_complete = |p: &PartitionPack| matches!(p.status, PartitionStatus::ClosedComplete);
    let status = |p: Option<&PartitionPack>| {
        p.map_or_else(|| "absent".to_string(), |p| format!("{:?}", p.status))
    };
    let (issue, at) = if !closed_complete(header) && !footer.is_some_and(closed_complete) {
        let issue = ValidationIssue::from_rule(
            &st2067_5::NotClosedComplete,
            ed,
            "This MXF file is not marked as finished (closed and complete).",
        )
        .with_suggestion("The file may not have been finished; re-export it.")
        .with_detail(format!(
            "MXF file at {}: header partition {}, footer partition {}; ST 2067-5 §5.3: the \
             header or footer shall be marked closed and complete",
            path.display(),
            status(Some(header)),
            status(footer),
        ));
        (issue, header_at)
    } else if !has_rip {
        // Where the Random Index Pack belongs: after the footer partition.
        let issue = ValidationIssue::from_rule(
            &st2067_5::RandomIndexPackMissing,
            ed,
            "This MXF file has no Random Index Pack at its end.",
        )
        .with_suggestion("Re-export the file so that it ends with a Random Index Pack.")
        .with_detail(format!(
            "MXF file at {}: closed and complete, but no Random Index Pack (ST 377-1 §12) was \
             found at the end of the file; ST 2067-5 §5.1.5 requires one",
            path.display(),
        ));
        (issue, footer_at)
    } else {
        return None;
    };
    Some(issue.with_location(Location::at_offset(path, at)))
}

/// ST 377-1 §7.1: the EssenceContainers batch of a partition pack contains
/// every Essence Container value of the Top-Level File Packages' File
/// Descriptors (`descriptor`). Shall for a Closed partition, should for an
/// Open one. An empty batch is NoEssenceContainers; descriptor values that
/// are not ULs are not compared. `holds_triplets`: the essence holds
/// Encrypted Triplets (ST 429-6).
fn partition_batch_issue(
    location: Location,
    path: &Path,
    pack: &PartitionPack,
    descriptor: &[String],
    st377_1: St377_1Edition,
    holds_triplets: bool,
) -> Option<ValidationIssue> {
    // ST 429-6:2006 §4: in a Track File with Encrypted Triplets the
    // Encrypted Essence Container label replaces the label of the essence
    // in the partition packs; the File Descriptor keeps the plaintext one.
    // The label without triplets in the essence is compared as any other.
    if pack.essence_containers.is_empty()
        || (holds_triplets
            && pack
                .essence_containers
                .iter()
                .any(|b| crate::mxf::encryption::is_encrypted_container(b.as_bytes())))
    {
        return None;
    }
    let absent: Vec<&str> = descriptor
        .iter()
        .filter(|d| {
            crate::mxf::audio_mca::parse_ul_bytes(d).is_some_and(|d| {
                !pack
                    .essence_containers
                    .iter()
                    .any(|b| same_label(b.as_bytes(), &d))
            })
        })
        .map(String::as_str)
        .collect();
    if absent.is_empty() {
        return None;
    }
    let which = match pack.kind {
        PartitionKind::Header => "header",
        PartitionKind::Footer => "footer",
        _ => "body",
    };
    let rule = if is_open(pack.status) {
        &st377_1::OpenPartitionEssenceContainersIncomplete
    } else {
        &st377_1::PartitionEssenceContainersIncomplete
    };
    Some(
        ValidationIssue::from_rule(
            rule,
            st377_1,
            format!("The {which} partition of this MXF file does not list its essence container."),
        )
        .with_detail(format!(
            "MXF file at {}: the {which} partition pack ({:?}) EssenceContainers batch ({}) does \
             not contain the Essence Container {} of the File Descriptor (ST 377-1 §7.1)",
            path.display(),
            pack.status,
            pack.essence_containers
                .iter()
                .map(|ul| format_ul(ul.as_bytes()))
                .collect::<Vec<_>>()
                .join(", "),
            absent.join(", "),
        ))
        .with_location(location),
    )
}

/// ST 2067-5 §5.2.2: the one essence container label of a partition pack
/// (the multiple-wrappings label left out) corresponds to the essence
/// container used in the file, which the File Descriptor's Essence
/// Container (`descriptor`) names. Reported once, for the first of
/// `partitions` (the header and footer partition packs) whose one label is
/// none of the descriptor's ULs (the version byte ignored). A batch of
/// more or fewer labels is EssenceContainerLabelNotSingle. With Encrypted
/// Triplets (`holds_triplets`), the Encrypted Essence Container label
/// stands in the batch for the plaintext container (ST 429-6 §4) and is
/// not compared.
fn partition_label_mismatch(
    path: &Path,
    partitions: &[(u64, &PartitionPack)],
    descriptor: &[String],
    holds_triplets: bool,
    ed: St2067_5Edition,
) -> Option<ValidationIssue> {
    let descriptor: Vec<[u8; 16]> = descriptor
        .iter()
        .filter_map(|d| crate::mxf::audio_mca::parse_ul_bytes(d))
        .filter(|d| !is_multiple_wrappings_label(d))
        .collect();
    if descriptor.is_empty() {
        return None;
    }
    partitions.iter().find_map(|(at, pack)| {
        let [label] = pack
            .essence_containers
            .iter()
            .map(|ul| ul.as_bytes())
            .filter(|ul| !is_multiple_wrappings_label(ul))
            .collect::<Vec<_>>()[..]
        else {
            return None;
        };
        if (holds_triplets && crate::mxf::encryption::is_encrypted_container(label))
            || descriptor.iter().any(|d| same_label(label, d))
        {
            return None;
        }
        let which = match pack.kind {
            PartitionKind::Header => "header",
            PartitionKind::Footer => "footer",
            _ => "body",
        };
        Some(
            ValidationIssue::from_rule(
                &st2067_5::EssenceContainerLabelMismatch,
                ed,
                "The essence container label of this track file does not match its essence descriptor.",
            )
            .with_detail(format!(
                "MXF file at {}: the {which} partition pack lists the essence container label {}, \
                 while the File Descriptor gives the Essence Container {}; ST 2067-5 §5.2.2: the \
                 essence container label shall correspond to the essence container used",
                path.display(),
                format_ul(label),
                descriptor
                    .iter()
                    .map(format_ul)
                    .collect::<Vec<_>>()
                    .join(", "),
            ))
            .with_location(Location::at_offset(path, *at)),
        )
    })
}

/// Validate an MXF file against the partition-pack-level rules of
/// ST 2067-2 §5.1.1 and ST 377-1 §6. Returns a catalogue of
/// `ValidationIssue`s; the caller folds them into the usual
/// `ValidationReport`.
///
/// `spec_ed` is the ST 2067-2 edition applied to the track file and `st377_1`
/// its ST 377-1 edition (see [`crate::validation::mxf_editions`]).
pub fn validate_mxf_essence(
    path: &Path,
    spec_ed: St2067_2Edition,
    st377_1: St377_1Edition,
) -> Vec<ValidationIssue> {
    let reader = crate::storage::fs::open_regular_file(path).map(std::io::BufReader::new);
    validate_mxf_essence_from_reader(reader, path, spec_ed, st377_1, None)
}

/// [`validate_mxf_essence`] on a reader already opened on the file (or the
/// error opening it); `path` names the file in the findings. The package
/// validator opens each track file once, inside the package, and passes
/// that handle here.
///
/// `descriptor_containers` are the Essence Container values of the File
/// Descriptors of the Top-Level File Packages (from the header metadata,
/// [`crate::mxf::structural::Structure::top_level_containers`]); the
/// partition pack batches are compared with them (ST 377-1 §7.1). `None`
/// when the header metadata could not be read: the comparison is skipped.
pub fn validate_mxf_essence_from_reader<R: Read + Seek>(
    reader: std::io::Result<R>,
    path: &Path,
    spec_ed: St2067_2Edition,
    st377_1: St377_1Edition,
    descriptor_containers: Option<&[String]>,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let mut reader = match reader {
        Ok(r) => r,
        Err(e) => {
            issues.push(open_failure_issue(path, &e));
            return issues;
        }
    };
    match parse_header_pack(&mut reader) {
        Ok((header_offset, pack)) => {
            let footer = locate_footer(&mut reader, header_offset, &pack);
            // ST 377-1 §6.2.4: an Open header partition is fine when a
            // Closed footer partition carries header metadata. If the
            // footer cannot be located reliably, the file's status is
            // undetermined and the header is not flagged.
            let file_is_open = is_open(pack.status)
                && match &footer {
                    FooterSearch::Found(footer, _) => {
                        is_open(footer.status) || footer.header_byte_count == 0
                    }
                    FooterSearch::Absent => true,
                    FooterSearch::Unknown => false,
                };
            issues.extend(check_partition_pack(
                path,
                header_offset,
                &pack,
                file_is_open,
                spec_ed,
                st377_1,
            ));
            let (found, footer_offset) = match &footer {
                FooterSearch::Found(f, at) => (Some(f), *at),
                _ => (None, header_offset),
            };
            issues.extend(check_file_structure(
                path,
                header_offset,
                &pack,
                &footer,
                st377_1,
            ));
            issues.extend(check_essence_component(
                path,
                header_offset,
                &pack,
                &footer,
                St2067_5Edition::for_core(spec_ed),
            ));
            if !matches!(footer, FooterSearch::Unknown) {
                let has_rip = rip_last_partition_offset(&mut reader).is_some();
                issues.extend(check_completion(
                    path,
                    (header_offset, footer_offset),
                    &pack,
                    found,
                    has_rip,
                    St2067_5Edition::for_core(spec_ed),
                ));
            }
            if let Some(descriptor) = descriptor_containers {
                let partitions: Vec<(u64, &PartitionPack)> =
                    std::iter::once((header_offset, &pack))
                        .chain(found.map(|f| (footer_offset, f)))
                        .collect();
                let labelled = partitions.iter().any(|(_, p)| {
                    p.essence_containers
                        .iter()
                        .any(|b| crate::mxf::encryption::is_encrypted_container(b.as_bytes()))
                });
                let holds_triplets =
                    labelled && crate::mxf::partitions::starts_with_encrypted_triplet(&mut reader);
                for (at, partition) in &partitions {
                    issues.extend(partition_batch_issue(
                        Location::at_offset(path, *at),
                        path,
                        partition,
                        descriptor,
                        st377_1,
                        holds_triplets,
                    ));
                }
                // The body partition packs (Generic Stream partitions left
                // out), reported once, for the first that lacks a label.
                let file_len = reader.seek(std::io::SeekFrom::End(0)).unwrap_or(0);
                let body: Vec<u64> =
                    crate::mxf::partitions::partitions(&mut reader, header_offset, file_len)
                        .unwrap_or_default()
                        .iter()
                        .filter(|p| p.kind == 0x03 && p.status != 0x11)
                        .map(|p| p.at)
                        .collect();
                for at in body {
                    let Ok(Some(partition)) =
                        read_partition_pack_at(&mut reader, at, Some(64 * 1024))
                    else {
                        continue;
                    };
                    if let Some(issue) = partition_batch_issue(
                        Location::at_offset(path, at),
                        path,
                        &partition,
                        descriptor,
                        st377_1,
                        holds_triplets,
                    ) {
                        issues.push(issue);
                        break;
                    }
                }
                issues.extend(partition_label_mismatch(
                    path,
                    &partitions,
                    descriptor,
                    holds_triplets,
                    St2067_5Edition::for_core(spec_ed),
                ));
            }
        }
        Err(e) => {
            issues.push(parse_failure_issue(path, &e));
        }
    }
    issues
}

/// Returns the absolute byte offset of the header partition (after any
/// run-in) and its partition pack.
fn parse_header_pack<R: Read + Seek>(reader: &mut R) -> Result<(u64, PartitionPack), MxfError> {
    let header_offset = seek_header_partition(reader)?;
    let pack = read_partition_pack_at(
        reader,
        header_offset,
        Some(MAX_HEADER_PARTITION_PACK_VALUE_LEN),
    )?
    .ok_or(MxfError::Truncated(
        "first triplet was not a partition pack of a plausible size",
    ))?;
    Ok((header_offset, pack))
}

/// Upper bound for the header partition pack value. The header is found by
/// parsing, not from an offset in the file, so it gets more room than
/// `MAX_PARTITION_PACK_VALUE_LEN` (a batch of 65 000 essence container ULs),
/// but a corrupt BER length must still not allocate gigabytes.
const MAX_HEADER_PARTITION_PACK_VALUE_LEN: u64 = 1024 * 1024;

/// Upper bound for a partition pack value: 88 fixed bytes plus a batch
/// of 16-byte essence container ULs (ST 377-1 §7.1). Generous on purpose.
const MAX_PARTITION_PACK_VALUE_LEN: u64 = 64 * 1024;

/// Read the partition pack at `offset`. The 16-byte key is checked first,
/// so a non-partition KLV is rejected without reading its value.
/// `max_value_len` bounds the value (oversized: `Ok(None)`, unread); every
/// production caller passes one, since the declared length comes from the
/// file. In every case a value that would run past the end of the file is
/// rejected unread.
fn read_partition_pack_at<R: Read + Seek>(
    reader: &mut R,
    offset: u64,
    max_value_len: Option<u64>,
) -> Result<Option<PartitionPack>, MxfError> {
    reader.seek(std::io::SeekFrom::Start(offset))?;
    let mut key = [0u8; 16];
    reader.read_exact(&mut key)?;
    if !is_partition_pack_key(&Ul::from_bytes(key)) {
        return Ok(None);
    }
    let Some((len, len_size)) = read_ber_length(reader) else {
        return Err(MxfError::Truncated(
            "partition pack has an invalid BER length",
        ));
    };
    if max_value_len.is_some_and(|max| len > max) {
        return Ok(None);
    }
    // The declared length comes from the file: reject a value that runs past
    // the end of the file before reading (and allocating) it.
    let file_len = reader.seek(std::io::SeekFrom::End(0))?;
    let value_end = offset
        .checked_add(16 + len_size)
        .and_then(|v| v.checked_add(len));
    if value_end.is_none_or(|end| end > file_len) {
        return Err(MxfError::Truncated(
            "partition pack value runs past the end of the file",
        ));
    }
    reader.seek(std::io::SeekFrom::Start(offset))?;
    let mut stream = KlvStream::new(reader);
    let triplet = stream
        .read_triplet()
        .map_err(MxfError::from)?
        .ok_or(MxfError::Truncated("expected partition pack triplet"))?;
    PartitionPack::from_triplet(&triplet)
}

/// Random Index Pack key, ST 377-1:2011 §12.1 Table 29 (p110): structure
/// version 01h, structure kind 01h, pack kind 11h, version 01h, reserved
/// 00h. Byte 8 (registry version) is not compared.
///
/// smpte-mxf 0.1.1's own RIP key drops the structure-kind byte, so its
/// `RandomIndexPack::from_triplet` rejects real RIPs; the pack is parsed
/// here instead.
const RIP_KEY: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x11, 0x01, 0x00,
];

fn is_rip_key(key: &[u8; 16]) -> bool {
    key.iter()
        .zip(RIP_KEY.iter())
        .enumerate()
        .all(|(i, (a, b))| i == 7 || a == b)
}

/// Upper bound for a RIP value. ST 377-1 §12.2: 12 bytes per partition
/// (4-byte BodySID + 8-byte offset) plus the 4-byte overall length. IMF
/// track files have body partitions about every 60 s (ST 2067-2 §5.1.3),
/// i.e. a few thousand partitions even for very long files; 16 MiB allows
/// about 1.4 million entries.
const MAX_RIP_VALUE_LEN: u64 = 16 * 1024 * 1024;

/// Outcome of looking for the footer partition.
enum FooterSearch {
    /// The footer partition pack, and the byte offset of its key.
    Found(PartitionPack, u64),
    /// The whole file was walked and has no footer partition.
    Absent,
    /// The footer could not be located reliably (malformed KLV, I/O error).
    Unknown,
}

/// Locate the footer partition pack. ST 377-1:2011 §7.1 and §12.2: the
/// FooterPartition item and RIP offsets are relative to the start of the
/// Header Partition. §7.2.2: an Open header may carry FooterPartition = 0
/// even when a footer exists, and the RIP is optional (§12), so as a last
/// resort the KLV items are walked from the header partition.
fn locate_footer<R: Read + Seek>(
    reader: &mut R,
    header_offset: u64,
    header: &PartitionPack,
) -> FooterSearch {
    let footer_at = |reader: &mut R, rel: u64| -> Option<(PartitionPack, u64)> {
        let abs = header_offset.checked_add(rel)?;
        read_partition_pack_at(reader, abs, Some(MAX_PARTITION_PACK_VALUE_LEN))
            .ok()
            .flatten()
            .filter(|p| matches!(p.kind, PartitionKind::Footer))
            .map(|p| (p, abs))
    };

    if header.footer_partition != 0 {
        if let Some((footer, at)) = footer_at(reader, header.footer_partition) {
            return FooterSearch::Found(footer, at);
        }
    }
    if let Some(rel) = rip_last_partition_offset(reader) {
        if let Some((footer, at)) = footer_at(reader, rel) {
            return FooterSearch::Found(footer, at);
        }
    }
    walk_to_footer(reader, header_offset)
}

/// Offset (relative to the header partition) of the last partition listed
/// in a Random Index Pack at the end of the file, if there is one.
fn rip_last_partition_offset<R: Read + Seek>(reader: &mut R) -> Option<u64> {
    let file_len = reader.seek(std::io::SeekFrom::End(0)).ok()?;
    if file_len < 4 {
        return None;
    }
    reader.seek(std::io::SeekFrom::End(-4)).ok()?;
    let mut len_bytes = [0u8; 4];
    reader.read_exact(&mut len_bytes).ok()?;
    let rip_len = u64::from(u32::from_be_bytes(len_bytes));
    // Overall length = key (16) + BER length (at most 9) + value.
    if rip_len == 0 || rip_len > file_len || rip_len > 16 + 9 + MAX_RIP_VALUE_LEN {
        return None;
    }
    let rip_start = file_len - rip_len;
    // The trailing length may point at anything: check the RIP key and a
    // bounded BER length before reading the value.
    reader.seek(std::io::SeekFrom::Start(rip_start)).ok()?;
    let mut key = [0u8; 16];
    reader.read_exact(&mut key).ok()?;
    if !is_rip_key(&key) {
        return None;
    }
    let value_len = match read_ber_length(reader) {
        Some((len, len_size)) if len <= MAX_RIP_VALUE_LEN && 16 + len_size + len == rip_len => len,
        _ => return None,
    };
    // §12.2: (BodySID u32, ByteOffset u64) pairs, then the u32 overall length.
    if value_len < 4 + 12 || (value_len - 4) % 12 != 0 {
        return None;
    }
    let mut value = vec![0u8; usize::try_from(value_len).ok()?];
    reader.read_exact(&mut value).ok()?;
    let last_entry = &value[value.len() - 4 - 12..value.len() - 4];
    Some(u64::from_be_bytes(last_entry[4..12].try_into().ok()?))
}

/// Walk KLV items from the header partition to find the footer partition
/// pack, seeking over values without reading them.
fn walk_to_footer<R: Read + Seek>(reader: &mut R, header_offset: u64) -> FooterSearch {
    let Ok(file_len) = reader.seek(std::io::SeekFrom::End(0)) else {
        return FooterSearch::Unknown;
    };
    let mut pos = header_offset;
    while pos < file_len {
        if reader.seek(std::io::SeekFrom::Start(pos)).is_err() {
            return FooterSearch::Unknown;
        }
        let mut key = [0u8; 16];
        if reader.read_exact(&mut key).is_err() {
            return FooterSearch::Unknown;
        }
        let Some((len, len_size)) = read_ber_length(reader) else {
            return FooterSearch::Unknown;
        };
        if is_partition_pack_key(&Ul::from_bytes(key)) {
            // The length comes from the file: read no pack value larger than
            // a partition pack can plausibly be, so a corrupt BER length
            // does not allocate gigabytes. An oversized footer key leaves
            // the footer undetermined; any other is stepped over.
            if len > MAX_PARTITION_PACK_VALUE_LEN && key[13] == 0x04 {
                return FooterSearch::Unknown;
            }
            match read_partition_pack_at(reader, pos, Some(MAX_PARTITION_PACK_VALUE_LEN)) {
                Ok(Some(pack)) if matches!(pack.kind, PartitionKind::Footer) => {
                    return FooterSearch::Found(pack, pos);
                }
                Ok(_) => {}
                // A footer key whose pack does not parse: undetermined.
                Err(_) if key[13] == 0x04 => return FooterSearch::Unknown,
                // Another partition the parser does not model (a Generic
                // Stream Partition, 03h 11h, carries timed-text resources):
                // step over it like any other KLV item.
                Err(_) => {}
            }
        }
        let Some(next) = pos
            .checked_add(16 + len_size)
            .and_then(|p| p.checked_add(len))
        else {
            return FooterSearch::Unknown;
        };
        pos = next;
    }
    if pos == file_len {
        FooterSearch::Absent
    } else {
        FooterSearch::Unknown
    }
}

/// Read a BER definite length (ST 336). Returns (length, bytes consumed).
pub(crate) fn read_ber_length<R: Read>(reader: &mut R) -> Option<(u64, u64)> {
    let mut first = [0u8; 1];
    reader.read_exact(&mut first).ok()?;
    if first[0] < 0x80 {
        return Some((u64::from(first[0]), 1));
    }
    let n = usize::from(first[0] & 0x7f);
    if n == 0 || n > 8 {
        return None;
    }
    let mut buf = [0u8; 8];
    reader.read_exact(&mut buf[8 - n..]).ok()?;
    Some((u64::from_be_bytes(buf), 1 + n as u64))
}

fn is_open(status: PartitionStatus) -> bool {
    matches!(
        status,
        PartitionStatus::OpenIncomplete | PartitionStatus::OpenComplete
    )
}

/// `file_is_open`: the header is Open and no Closed footer partition with
/// header metadata exists (ST 377-1 §6.2.4).
fn check_partition_pack(
    path: &Path,
    at: u64,
    pack: &PartitionPack,
    file_is_open: bool,
    spec_ed: St2067_2Edition,
    st377_1: St377_1Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    // ST 2067-5:2013 §5.1.5 / ST 377-1 §6.2.5: the header partition MUST
    // be the first partition in the file.
    if !matches!(pack.kind, PartitionKind::Header) {
        issues.push(
            ValidationIssue::from_rule(&st377_1::NonHeaderFirstPartition, st377_1, format!("This MXF file starts with a {:?} partition instead of the header partition.", pack.kind),
            )
.with_detail(format!(
                    "First partition in MXF file at {} is {:?}, not the Header partition required by ST 377-1 §6.2.5",
                    path.display(),
                    pack.kind,
                ))
            .with_location(Location::at_offset(path, at)),
        );
    }

    // ST 2067-2 §5.1.1 (via ST 2067-5): IMF essence MXFs SHALL be
    // OP1a. Compare via the UL match mask so registry-byte and
    // version-byte revisions don't false-flag conformant files.
    if !is_op1a(pack.operational_pattern.as_bytes()) {
        issues.push(
            ValidationIssue::from_rule(&st2067_2::OperationalPatternNotOP1A, spec_ed, "This MXF file is not OP1a, which IMF requires.",
            )
.with_detail(format!(
                    "MXF file at {} uses Operational Pattern UL {} — ST 2067-2 §5.1.1 (via ST 2067-5) requires OP1a (ST 378:2004)",
                    path.display(),
                    format_ul(pack.operational_pattern.as_bytes()),
                ))
            .with_location(Location::at_offset(path, at)),
        );
    } else {
        // ST 2067-5 §5.2.1: qualifier bits 1-3 of an IMF Essence Component.
        let qualifier = pack.operational_pattern.as_bytes()[14];
        if qualifier & OP_QUALIFIER_IMF_BITS != 0 {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_5::OperationalPatternQualifier,
                    St2067_5Edition::for_core(spec_ed), format!("This MXF file has Operational Pattern qualifier {:#04x}; IMF requires a single internal stream.", qualifier),
                )
.with_detail(format!(
                        "MXF file at {} uses Operational Pattern qualifier {:#04x}; ST 2067-5 \
                         §5.2.1 requires internal essence, stream file and uni-track \
                         (bits 1-3 = 0)",
                        path.display(),
                        qualifier,
                    ))
                .with_location(Location::at_offset(path, at)),
            );
        }
    }

    // ST 377-1 §8.3.3 Table 11: bit 0 of byte 15 of a Generalized OP UL is
    // the marker bit, 1.
    let qualifier = pack.operational_pattern.as_bytes()[14];
    if is_generalized_op(pack.operational_pattern.as_bytes()) && qualifier & 0x01 == 0 {
        issues.push(
            ValidationIssue::from_rule(
                &st377_1::OperationalPatternMarkerBit,
                st377_1,
                "The Operational Pattern label of this MXF file has its marker bit cleared.",
            )
            .with_suggestion("Set bit 0 of byte 15 of the Operational Pattern label to 1.")
            .with_detail(format!(
                "MXF file at {} uses Operational Pattern UL {} with qualifier {:#04x}; \
                 ST 377-1 §8.3.3 Table 11 sets bit 0 (marker bit) to 1",
                path.display(),
                format_ul(pack.operational_pattern.as_bytes()),
                qualifier,
            ))
            .with_location(Location::at_offset(path, at)),
        );
    }

    // ST 377-1 §6.2.5: the Header Partition may be Open or Closed.
    // §6.2.4: a file is Closed if it has a Closed Header Partition or a
    // Closed Footer Partition containing Header Metadata; delivered
    // files shall be Closed. Flag only an Open header with no such
    // footer, i.e. an Open MXF file.
    if file_is_open {
        issues.push(
            ValidationIssue::from_rule(
                &st377_1::HeaderPartitionOpen,
                st377_1,
                "This MXF file is open: its header is not closed and no closed footer was found.",
            )
            .with_detail(format!(
                "Header partition in MXF file at {} is {:?} and no Closed footer partition \
                     with header metadata was found, so the file is Open (ST 377-1 §6.2.4)",
                path.display(),
                pack.status,
            ))
            .with_location(Location::at_offset(path, at)),
        );
    }

    // ST 377-1 §6.1.1: the IMF essence MXF MUST contain header
    // metadata in its header partition (header_byte_count > 0).
    if pack.header_byte_count == 0 {
        issues.push(
            ValidationIssue::from_rule(&st377_1::MissingHeaderMetadata, st377_1, "This MXF file has no header metadata in its header partition.",
            )
.with_detail(format!(
                    "Header partition in MXF file at {} has no header metadata (HeaderByteCount = 0) — \
                     IMF requires header metadata in the header partition",
                    path.display(),
                ))
            .with_location(Location::at_offset(path, at)),
        );
    }

    issues.push(
        ValidationIssue::from_rule(
            &imferno::EssenceContainersDetected,
            ImfernoEdition::Current,
            match pack.essence_containers.len() {
                1 => "This MXF file declares 1 essence container in its header.".to_string(),
                n => format!("This MXF file declares {n} essence containers in its header."),
            },
        )
        .with_detail(format!(
            "MXF file at {} declares {} essence container UL(s) in its header partition",
            path.display(),
            pack.essence_containers.len(),
        ))
        .with_location(Location::at_offset(path, at)),
    );

    issues
}

fn open_failure_issue(path: &Path, err: &std::io::Error) -> ValidationIssue {
    ValidationIssue::from_rule(
        &imferno::OpenFailed,
        ImfernoEdition::Current,
        "Skipped this MXF file: it could not be opened.",
    )
    .with_detail(format!(
        "Could not open MXF file {}: {}",
        path.display(),
        err
    ))
    .with_location(Location::new().with_file(path.to_path_buf()))
}

fn parse_failure_issue(path: &Path, err: &MxfError) -> ValidationIssue {
    ValidationIssue::from_rule(
        &imferno::PartitionPackParseFailed,
        ImfernoEdition::Current,
        "Skipped this MXF file: its header partition could not be read.",
    )
    .with_detail(format!(
        "Failed to parse the header partition pack of {}: {}",
        path.display(),
        err
    ))
    .with_location(Location::new().with_file(path.to_path_buf()))
}

fn format_ul(bytes: &[u8; 16]) -> String {
    let mut s = String::with_capacity(48);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && i % 4 == 0 {
            s.push('.');
        }
        s.push_str(&format!("{:02x}", b));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The checks under ST 377-1:2011, the edition ST 2067-2:2016 and
    /// :2020 cite.
    fn validate_mxf_essence(path: &Path, spec_ed: St2067_2Edition) -> Vec<ValidationIssue> {
        super::validate_mxf_essence(path, spec_ed, St377_1Edition::V2011)
    }
    use crate::diagnostics::Severity;

    /// ST 377-1 §6.2.5: a file that starts with a body partition. Both
    /// editions.
    #[test]
    fn a_file_starting_with_a_body_partition_is_reported() {
        let mut buf = Vec::new();
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x03, 0x04);
        write_klv(
            &mut buf,
            &key,
            &synthetic_header_partition(&OP1A_UL_BYTES, 1024),
        );
        let tmp = dump_to_temp(&buf);
        for (ed, code) in [
            (
                St377_1Edition::V2011,
                "ST377-1:2011:6.2.5/NonHeaderFirstPartition",
            ),
            (
                St377_1Edition::V2019,
                "ST377-1:2019:6.2.5/NonHeaderFirstPartition",
            ),
        ] {
            let issues = super::validate_mxf_essence(tmp.path(), St2067_2Edition::V2020, ed);
            assert!(issues.iter().any(|i| i.code == code), "{issues:#?}");
        }
    }

    fn write_partition_key(buf: &mut Vec<u8>, kind_byte: u8, status_byte: u8) {
        // ST 377-1 partition pack key with the partition-kind nibble
        // (byte 14) and status (byte 15) varied per call.
        buf.extend_from_slice(&[
            0x06,
            0x0e,
            0x2b,
            0x34,
            0x02,
            0x05,
            0x01,
            0x01,
            0x0d,
            0x01,
            0x02,
            0x01,
            0x01,
            kind_byte,
            status_byte,
            0x00,
        ]);
    }

    /// A minimal header partition pack value with OP1a UL and one
    /// essence container UL. Used to keep tests independent of any
    /// real MXF fixture (which we don't vendor).
    fn synthetic_header_partition(op_ul: &[u8; 16], header_byte_count: u64) -> Vec<u8> {
        synthetic_partition(op_ul, header_byte_count, 0)
    }

    /// Partition pack value with an explicit FooterPartition offset.
    fn synthetic_partition(
        op_ul: &[u8; 16],
        header_byte_count: u64,
        footer_partition: u64,
    ) -> Vec<u8> {
        let mut value = Vec::new();
        value.extend_from_slice(&0x0102u16.to_be_bytes()); // major.minor
        value.extend_from_slice(&0u16.to_be_bytes()); // minor (unused; major-minor laid out as u16 pair)
        value.extend_from_slice(&1u32.to_be_bytes()); // kag_size
        value.extend_from_slice(&0u64.to_be_bytes()); // this_partition
        value.extend_from_slice(&0u64.to_be_bytes()); // previous_partition
        value.extend_from_slice(&footer_partition.to_be_bytes());
        value.extend_from_slice(&header_byte_count.to_be_bytes());
        value.extend_from_slice(&0u64.to_be_bytes()); // index_byte_count
        value.extend_from_slice(&0u32.to_be_bytes()); // index_sid
        value.extend_from_slice(&0u64.to_be_bytes()); // body_offset
        value.extend_from_slice(&0u32.to_be_bytes()); // body_sid
        value.extend_from_slice(op_ul);
        // essence_containers: BatchHeader{count=1, item_len=16}+one UL
        value.extend_from_slice(&1u32.to_be_bytes());
        value.extend_from_slice(&16u32.to_be_bytes());
        value.extend_from_slice(&WAV_CLIP);
        value
    }

    fn write_klv(out: &mut Vec<u8>, key: &[u8], value: &[u8]) {
        out.extend_from_slice(key);
        // BER long form, 4-byte length
        out.push(0x84);
        out.extend_from_slice(&(value.len() as u32).to_be_bytes());
        out.extend_from_slice(value);
    }

    fn dump_to_temp(buf: &[u8]) -> tempfile::NamedTempFile {
        use std::io::Write;
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(buf).unwrap();
        f.flush().unwrap();
        f
    }

    #[test]
    fn validate_mxf_essence_clean_header_emits_only_info_diagnostic() {
        // Synthetic Closed-Complete header partition with OP1a UL +
        // non-zero header metadata count → should fire only the
        // informational "essence containers detected" diagnostic.
        // A footer partition follows (ST 377-1 §6.2.7).
        let mut buf = Vec::new();
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x02, 0x04); // header, closed+complete
        let header_len = synthetic_header_partition(&OP1A_UL_BYTES, 1024).len();
        let footer_at = (16 + 5 + header_len) as u64;
        let value = synthetic_partition(&OP1A_UL_BYTES, 1024, footer_at);
        write_klv(&mut buf, &key, &value);
        let mut footer_key = Vec::new();
        write_partition_key(&mut footer_key, 0x04, 0x04); // footer, closed+complete
        write_klv(
            &mut buf,
            &footer_key,
            &synthetic_partition(&OP1A_UL_BYTES, 0, footer_at),
        );
        append_rip(&mut buf, &[0, footer_at]);
        let tmp = dump_to_temp(&buf);
        let issues = validate_mxf_essence(tmp.path(), St2067_2Edition::V2016);
        let non_info: Vec<_> = issues
            .iter()
            .filter(|i| i.severity != Severity::Info)
            .collect();
        assert!(
            non_info.is_empty(),
            "Clean header should emit only Info diagnostics, got: {:#?}",
            issues
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("EssenceContainersDetected")),
            "expected EssenceContainersDetected info diagnostic"
        );
    }

    #[test]
    fn validate_mxf_essence_flags_non_op1a_pattern() {
        // Same partition pack but with an OP2a UL (byte 13 = 0x02).
        let mut op = OP1A_UL_BYTES;
        op[13] = 0x02;
        let mut buf = Vec::new();
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x02, 0x04);
        let value = synthetic_header_partition(&op, 1024);
        write_klv(&mut buf, &key, &value);
        let tmp = dump_to_temp(&buf);
        let issues = validate_mxf_essence(tmp.path(), St2067_2Edition::V2016);
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("OperationalPatternNotOP1A")),
            "expected OperationalPatternNotOP1A, got: {:#?}",
            issues
        );
    }

    #[test]
    fn validate_mxf_essence_flags_zero_header_byte_count() {
        let mut buf = Vec::new();
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x02, 0x04);
        let value = synthetic_header_partition(&OP1A_UL_BYTES, 0); // no metadata
        write_klv(&mut buf, &key, &value);
        let tmp = dump_to_temp(&buf);
        let issues = validate_mxf_essence(tmp.path(), St2067_2Edition::V2016);
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("MissingHeaderMetadata")),
            "expected MissingHeaderMetadata, got: {:#?}",
            issues
        );
    }

    /// Build a file with an Open header partition followed by a footer
    /// partition pack with the given status byte and HeaderByteCount.
    fn open_header_with_footer(footer_status: u8, footer_header_bytes: u64) -> Vec<u8> {
        open_header_with_footer_opts(footer_status, footer_header_bytes, 0, true)
    }

    /// `run_in`: bytes of run-in before the header partition.
    /// `header_points_to_footer`: whether the Open header's FooterPartition
    /// is set (relative to the header partition) or left at 0.
    fn open_header_with_footer_opts(
        footer_status: u8,
        footer_header_bytes: u64,
        run_in: usize,
        header_points_to_footer: bool,
    ) -> Vec<u8> {
        // Header value length is fixed, so compute the header KLV size
        // first to know where the footer starts.
        let header_len = {
            let mut probe = Vec::new();
            let mut key = Vec::new();
            write_partition_key(&mut key, 0x02, 0x01);
            write_klv(
                &mut probe,
                &key,
                &synthetic_partition(&OP1A_UL_BYTES, 1024, 0),
            );
            probe.len() as u64
        };
        let mut buf = vec![0xAAu8; run_in];
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x02, 0x01); // header, open+incomplete
        let header_footer_field = if header_points_to_footer {
            header_len
        } else {
            0
        };
        write_klv(
            &mut buf,
            &key,
            &synthetic_partition(&OP1A_UL_BYTES, 1024, header_footer_field),
        );
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x04, footer_status); // footer
        write_klv(
            &mut buf,
            &key,
            &synthetic_partition(&OP1A_UL_BYTES, footer_header_bytes, header_len),
        );
        buf
    }

    fn has_header_partition_open(issues: &[ValidationIssue]) -> bool {
        issues
            .iter()
            .any(|i| i.code.contains("HeaderPartitionOpen"))
    }

    /// ST 377-1:2011 §6.2.5: the Header Partition may be Open; §6.2.4: a
    /// file is Closed if it has a Closed Footer Partition with Header
    /// Metadata. Such a file must not be flagged.
    #[test]
    fn open_header_with_closed_footer_metadata_is_not_flagged() {
        let tmp = dump_to_temp(&open_header_with_footer(0x04, 2048));
        let issues = validate_mxf_essence(tmp.path(), St2067_2Edition::V2016);
        assert!(
            !has_header_partition_open(&issues),
            "Open header + Closed footer with header metadata is a Closed file: {issues:#?}",
        );
    }

    /// ST 377-1:2011 §6.2.4: without a Closed Header Partition or a Closed
    /// Footer Partition containing Header Metadata the file is Open.
    #[test]
    fn open_header_without_closed_footer_metadata_is_flagged() {
        // Closed footer but no header metadata in it.
        let tmp = dump_to_temp(&open_header_with_footer(0x04, 0));
        assert!(has_header_partition_open(&validate_mxf_essence(
            tmp.path(),
            St2067_2Edition::V2016
        )));

        // No footer at all.
        let mut buf = Vec::new();
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x02, 0x01);
        write_klv(
            &mut buf,
            &key,
            &synthetic_header_partition(&OP1A_UL_BYTES, 1024),
        );
        let tmp = dump_to_temp(&buf);
        assert!(has_header_partition_open(&validate_mxf_essence(
            tmp.path(),
            St2067_2Edition::V2016
        )));
    }

    /// ST 377-1:2011 §7.2.2 (p45): an Open Header Partition Pack may carry
    /// FooterPartition = 0 even when a footer exists, and §12 (p110) makes the
    /// RIP optional. Such a file with a Closed footer carrying header
    /// metadata is Closed (§6.2.4) and must not be flagged.
    #[test]
    fn open_header_with_zero_footer_offset_and_no_rip_is_not_flagged() {
        let tmp = dump_to_temp(&open_header_with_footer_opts(0x04, 2048, 0, false));
        let issues = validate_mxf_essence(tmp.path(), St2067_2Edition::V2016);
        assert!(
            !has_header_partition_open(&issues),
            "footer found by walking partitions; file is Closed: {issues:#?}",
        );
    }

    /// ST 377-1:2011 §7.1 (p43): FooterPartition is relative to the start of
    /// the Header Partition, so a run-in shifts the absolute position.
    #[test]
    fn open_header_with_run_in_finds_footer_relative_to_header() {
        let tmp = dump_to_temp(&open_header_with_footer_opts(0x04, 2048, 100, true));
        let issues = validate_mxf_essence(tmp.path(), St2067_2Edition::V2016);
        assert!(
            !has_header_partition_open(&issues),
            "footer offset is relative to the header partition: {issues:#?}",
        );
    }

    /// Read+Seek wrapper counting the bytes actually read.
    struct CountingReader {
        inner: std::io::Cursor<Vec<u8>>,
        bytes_read: usize,
    }

    impl Read for CountingReader {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.inner.read(buf)?;
            self.bytes_read += n;
            Ok(n)
        }
    }

    impl Seek for CountingReader {
        fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
            self.inner.seek(pos)
        }
    }

    /// A FooterPartition offset (or RIP entry) may point at arbitrary
    /// bytes. A non-partition KLV there with a huge declared length must be
    /// rejected from its 16-byte key, without reading its value.
    #[test]
    fn footer_offset_at_huge_non_partition_klv_is_not_read() {
        let mut header = Vec::new();
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x02, 0x01); // header, open
        write_klv(
            &mut header,
            &key,
            &synthetic_partition(&OP1A_UL_BYTES, 1024, 0),
        );
        let junk_offset = header.len() as u64;
        // Rebuild the header with FooterPartition pointing at the junk KLV.
        let mut buf = Vec::new();
        write_klv(
            &mut buf,
            &key,
            &synthetic_partition(&OP1A_UL_BYTES, 1024, junk_offset),
        );
        assert_eq!(buf.len() as u64, junk_offset);
        // Non-partition key, declared length 32 MiB, 1 MiB actually present.
        buf.extend_from_slice(&[0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01]);
        buf.extend_from_slice(&[0x0d, 0x01, 0x03, 0x01, 0x15, 0x01, 0x05, 0x00]);
        buf.push(0x84);
        buf.extend_from_slice(&(32u32 << 20).to_be_bytes());
        buf.extend(std::iter::repeat_n(0u8, 1 << 20));

        let mut reader = CountingReader {
            inner: std::io::Cursor::new(buf),
            bytes_read: 0,
        };
        let header_pack = read_partition_pack_at(&mut reader, 0, None)
            .unwrap()
            .unwrap();
        reader.bytes_read = 0;
        let result = locate_footer(&mut reader, 0, &header_pack);
        assert!(matches!(result, FooterSearch::Unknown));
        assert!(
            reader.bytes_read < 64 * 1024,
            "footer lookup read {} bytes; the junk value must not be read",
            reader.bytes_read
        );
    }

    /// The trailing 4 bytes of a file give the RIP's overall length
    /// (ST 377-1 §12.2) but may point at anything. A non-RIP KLV there with
    /// a huge declared length must be rejected from its key, unread.
    #[test]
    fn rip_length_at_huge_non_rip_klv_is_not_read() {
        let mut buf = Vec::new();
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x02, 0x01);
        write_klv(
            &mut buf,
            &key,
            &synthetic_partition(&OP1A_UL_BYTES, 1024, 0),
        );
        let junk_start = buf.len();
        buf.extend_from_slice(&[0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01]);
        buf.extend_from_slice(&[0x0d, 0x01, 0x03, 0x01, 0x15, 0x01, 0x05, 0x00]);
        buf.push(0x84);
        buf.extend_from_slice(&(32u32 << 20).to_be_bytes());
        buf.extend(std::iter::repeat_n(0u8, 1 << 20));
        let trailing = (buf.len() + 4 - junk_start) as u32;
        buf.extend_from_slice(&trailing.to_be_bytes());

        let mut reader = CountingReader {
            inner: std::io::Cursor::new(buf),
            bytes_read: 0,
        };
        assert_eq!(rip_last_partition_offset(&mut reader), None);
        assert!(
            reader.bytes_read < 64 * 1024,
            "RIP lookup read {} bytes; the junk value must not be read",
            reader.bytes_read
        );
    }

    /// A genuine RIP (ST 377-1 §12) is still found after the key check.
    #[test]
    fn rip_last_partition_offset_reads_valid_rip() {
        let mut buf = open_header_with_footer_opts(0x04, 2048, 0, false);
        let rip_start = buf.len();
        let mut value = Vec::new();
        for (sid, off) in [(0u32, 0u64), (0, 12345)] {
            value.extend_from_slice(&sid.to_be_bytes());
            value.extend_from_slice(&off.to_be_bytes());
        }
        // Overall length: key 16 + BER 5 + entries + 4-byte length field.
        let overall = (16 + 5 + value.len() + 4) as u32;
        value.extend_from_slice(&overall.to_be_bytes());
        // ST 377-1:2011 §12.1 Table 29 (p110), bytes 1-16 as listed there.
        let key = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x11,
            0x01, 0x00,
        ];
        write_klv(&mut buf, &key, &value);
        assert_eq!(buf.len() - rip_start, overall as usize);
        let mut reader = std::io::Cursor::new(buf);
        assert_eq!(rip_last_partition_offset(&mut reader), Some(12345));
    }

    /// Real MXF files from the test fixtures end with a RIP; the RIP lookup
    /// alone must find the footer partition.
    #[test]
    fn rip_lookup_finds_footer_in_real_mxf_fixtures() {
        let fixtures: [(&str, &[u8]); 4] = [
            (
                "audio1",
                include_bytes!("../../tests/fixtures/mxf/audio1.mxf"),
            ),
            (
                "audio2",
                include_bytes!("../../tests/fixtures/mxf/audio2.mxf"),
            ),
            (
                "video1",
                include_bytes!("../../tests/fixtures/mxf/video1.mxf"),
            ),
            (
                "video2",
                include_bytes!("../../tests/fixtures/mxf/video2.mxf"),
            ),
        ];
        for (name, bytes) in fixtures {
            let mut reader = std::io::Cursor::new(bytes.to_vec());
            let header_offset = seek_header_partition(&mut reader).unwrap();
            let rel = rip_last_partition_offset(&mut reader)
                .unwrap_or_else(|| panic!("{name}: RIP not found"));
            let footer = read_partition_pack_at(
                &mut reader,
                header_offset + rel,
                Some(MAX_PARTITION_PACK_VALUE_LEN),
            )
            .unwrap()
            .unwrap_or_else(|| panic!("{name}: no partition pack at RIP offset"));
            assert!(
                matches!(footer.kind, PartitionKind::Footer),
                "{name}: RIP's last entry is not the footer"
            );
        }
    }

    /// A partition pack whose declared length runs past the end of the file
    /// (here ~256 MiB in a ~1 KiB file) is rejected from the key and length
    /// alone: the value is never read, so nothing is allocated for it.
    #[test]
    fn partition_pack_length_past_eof_is_rejected_unread() {
        let mut buf = Vec::new();
        write_partition_key(&mut buf, 0x02, 0x04); // header, closed+complete
        buf.push(0x84);
        buf.extend_from_slice(&(256u32 << 20).to_be_bytes());
        buf.extend(std::iter::repeat_n(0u8, 1000));

        let mut reader = CountingReader {
            inner: std::io::Cursor::new(buf.clone()),
            bytes_read: 0,
        };
        assert!(read_partition_pack_at(&mut reader, 0, None).is_err());
        assert!(
            reader.bytes_read <= 16 + 9,
            "read {} bytes; only the key and length may be read",
            reader.bytes_read
        );

        // End to end: reported as a parse failure, no panic.
        let tmp = dump_to_temp(&buf);
        let issues = validate_mxf_essence(tmp.path(), St2067_2Edition::V2016);
        assert!(issues
            .iter()
            .any(|i| i.code.contains("PartitionPackParseFailed")));
    }

    /// The header partition pack is at a trusted position (the start of the
    /// file), so a valid pack with a large essence-container batch (over
    /// the 64 KiB cap used for untrusted footer offsets) must still parse.
    #[test]
    fn oversized_valid_header_partition_pack_still_parses() {
        let mut value = synthetic_header_partition(&OP1A_UL_BYTES, 1024);
        // Replace the one-entry essence container batch with 5000 entries.
        let batch_at = value.len() - 24;
        value.truncate(batch_at);
        let count: u32 = 5000;
        value.extend_from_slice(&count.to_be_bytes());
        value.extend_from_slice(&16u32.to_be_bytes());
        for _ in 0..count {
            value.extend_from_slice(&OP1A_UL_BYTES);
        }
        assert!(value.len() as u64 > 64 * 1024);
        let mut buf = Vec::new();
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x02, 0x04); // header, closed+complete
        write_klv(&mut buf, &key, &value);
        let tmp = dump_to_temp(&buf);
        let issues = validate_mxf_essence(tmp.path(), St2067_2Edition::V2016);
        assert!(
            !issues
                .iter()
                .any(|i| i.code.contains("PartitionPackParseFailed")),
            "valid oversized header pack must parse: {issues:#?}",
        );
        assert!(issues
            .iter()
            .any(|i| i.code.contains("EssenceContainersDetected")));
    }

    /// A header partition pack whose batch claims four billion essence
    /// container labels: smpte-mxf refuses the count before allocating,
    /// and the report says the pack could not be parsed.
    #[test]
    fn batch_count_larger_than_the_pack_is_a_finding() {
        let mut value = synthetic_header_partition(&OP1A_UL_BYTES, 1024);
        let batch_at = value.len() - 24;
        value.truncate(batch_at);
        value.extend_from_slice(&u32::MAX.to_be_bytes());
        value.extend_from_slice(&16u32.to_be_bytes());
        value.extend_from_slice(&OP1A_UL_BYTES);
        let mut buf = Vec::new();
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x02, 0x04); // header, closed+complete
        write_klv(&mut buf, &key, &value);
        let tmp = dump_to_temp(&buf);
        let issues = validate_mxf_essence(tmp.path(), St2067_2Edition::V2016);
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("PartitionPackParseFailed")),
            "{issues:#?}",
        );
    }

    /// A virtual file: `head` at offset 0, `tail` at `tail_at`, zeros
    /// elsewhere, `len` bytes long. Records the largest read requested.
    struct SparseReader {
        head: Vec<u8>,
        tail: Vec<u8>,
        tail_at: u64,
        len: u64,
        pos: u64,
        largest_read: usize,
    }

    impl Read for SparseReader {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.largest_read = self.largest_read.max(buf.len());
            if buf.len() > 16 << 20 {
                return Err(std::io::Error::other("read too large"));
            }
            let n = (buf.len() as u64).min(self.len.saturating_sub(self.pos)) as usize;
            for (i, b) in buf[..n].iter_mut().enumerate() {
                let at = self.pos + i as u64;
                *b = if (at as usize) < self.head.len() {
                    self.head[at as usize]
                } else if at >= self.tail_at && at - self.tail_at < self.tail.len() as u64 {
                    self.tail[(at - self.tail_at) as usize]
                } else {
                    0
                };
            }
            self.pos += n as u64;
            Ok(n)
        }
    }

    impl Seek for SparseReader {
        fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
            self.pos = match pos {
                std::io::SeekFrom::Start(p) => p,
                std::io::SeekFrom::End(d) => self.len.checked_add_signed(d).unwrap(),
                std::io::SeekFrom::Current(d) => self.pos.checked_add_signed(d).unwrap(),
            };
            Ok(self.pos)
        }
    }

    /// A body partition key whose BER length (200 MiB, within the file and under the KLV reader's 256 MiB cap) is
    /// corrupt must be stepped over in the footer walk without reading or
    /// allocating its value; the footer behind it is still found.
    #[test]
    fn walk_steps_over_huge_body_partition_unread() {
        let ecs = [WAV_CLIP];
        let mut head = Vec::new();
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x02, 0x04);
        write_klv(&mut head, &key, &pack_value(1, 0, &ecs));
        write_partition_key(&mut head, 0x03, 0x04); // body, closed+complete
        head.push(0x88);
        let body_len: u64 = 200 << 20;
        head.extend_from_slice(&body_len.to_be_bytes());
        let tail_at = head.len() as u64 + body_len;
        let mut tail = Vec::new();
        let mut footer = Vec::new();
        write_partition_key(&mut footer, 0x04, 0x04);
        write_klv(&mut tail, &footer, &pack_value(1, tail_at, &ecs));
        let mut reader = SparseReader {
            len: tail_at + tail.len() as u64,
            head,
            tail,
            tail_at,
            pos: 0,
            largest_read: 0,
        };
        let result = walk_to_footer(&mut reader, 0);
        assert!(matches!(result, FooterSearch::Found(..)));
        assert!(
            reader.largest_read <= 64 * 1024,
            "walk requested a {} byte read",
            reader.largest_read
        );
    }

    /// The header partition pack with a corrupt BER length (within the
    /// file) is a parse failure, not a gigabyte allocation.
    #[test]
    fn huge_header_partition_pack_is_rejected_unread() {
        let mut head = Vec::new();
        write_partition_key(&mut head, 0x02, 0x04);
        head.push(0x88);
        head.extend_from_slice(&(200u64 << 20).to_be_bytes());
        let mut reader = SparseReader {
            len: head.len() as u64 + (200 << 20),
            head,
            tail: Vec::new(),
            tail_at: 0,
            pos: 0,
            largest_read: 0,
        };
        assert!(parse_header_pack(&mut reader).is_err());
        assert!(reader.largest_read <= 1 << 20);
    }

    #[test]
    fn validate_mxf_essence_handles_missing_file_gracefully() {
        let issues = validate_mxf_essence(
            std::path::Path::new("/nonexistent/imferno-mxf-test.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues.iter().any(|i| i.code == "IMFERNO:Mxf/OpenFailed"),
            "missing file should produce OpenFailed, got: {:#?}",
            issues
        );
    }

    const WAV_CLIP: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x06, 0x02,
        0x00,
    ];
    const J2K_FRAME: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x07, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x0c, 0x01,
        0x00,
    ];
    const MULTIPLE_WRAPPINGS: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x03, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x7f, 0x01,
        0x00,
    ];

    /// Partition pack value: `kag`, FooterPartition `footer`, OP1a, `ecs`.
    fn pack_value(kag: u32, footer: u64, ecs: &[[u8; 16]]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&1u16.to_be_bytes());
        v.extend_from_slice(&3u16.to_be_bytes());
        v.extend_from_slice(&kag.to_be_bytes());
        v.extend_from_slice(&0u64.to_be_bytes()); // this
        v.extend_from_slice(&0u64.to_be_bytes()); // previous
        v.extend_from_slice(&footer.to_be_bytes());
        v.extend_from_slice(&1024u64.to_be_bytes()); // header byte count
        v.extend_from_slice(&0u64.to_be_bytes());
        v.extend_from_slice(&0u32.to_be_bytes());
        v.extend_from_slice(&0u64.to_be_bytes());
        v.extend_from_slice(&0u32.to_be_bytes());
        v.extend_from_slice(&OP1A_QUALIFIED);
        v.extend_from_slice(&(ecs.len() as u32).to_be_bytes());
        v.extend_from_slice(&16u32.to_be_bytes());
        for ec in ecs {
            v.extend_from_slice(ec);
        }
        v
    }

    /// OP1a with the IMF qualifier (marker bit set, bits 1-3 clear).
    const OP1A_QUALIFIED: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x01, 0x01,
        0x00,
    ];

    /// A header partition (status byte `status`) and a Closed Complete
    /// footer partition, both with `ecs` and `kag`, optionally after a
    /// Generic Stream Partition.
    fn track_file(status: u8, kag: u32, ecs: &[[u8; 16]], generic_stream: bool) -> Vec<u8> {
        let header_len = 16 + 5 + pack_value(kag, 0, ecs).len();
        let gs_len = if generic_stream { 16 + 5 + 104 } else { 0 };
        let footer_at = (header_len + gs_len) as u64;
        let mut buf = Vec::new();
        let mut key = Vec::new();
        write_partition_key(&mut key, 0x02, status);
        write_klv(&mut buf, &key, &pack_value(kag, footer_at, ecs));
        if generic_stream {
            let mut gs = Vec::new();
            write_partition_key(&mut gs, 0x03, 0x11);
            write_klv(&mut buf, &gs, &[0u8; 104]);
        }
        let mut footer = Vec::new();
        write_partition_key(&mut footer, 0x04, 0x04);
        write_klv(&mut buf, &footer, &pack_value(kag, footer_at, ecs));
        append_rip(&mut buf, &[0, footer_at]);
        buf
    }

    /// A Random Index Pack listing the partitions at `offsets` (ST 377-1
    /// §12.2), with the overall length at the end.
    fn append_rip(buf: &mut Vec<u8>, offsets: &[u64]) {
        let mut value = Vec::new();
        for (i, at) in offsets.iter().enumerate() {
            value.extend_from_slice(&(i as u32).to_be_bytes());
            value.extend_from_slice(&at.to_be_bytes());
        }
        let overall = (16 + 5 + value.len() + 4) as u32;
        value.extend_from_slice(&overall.to_be_bytes());
        write_klv(buf, &RIP_KEY, &value);
    }

    /// The length of a RIP of two entries, as [`track_file`] appends it.
    const RIP_LEN: usize = 16 + 5 + 2 * 12 + 4;

    /// ST 2067-5 §5.1.5: a closed and complete file ends with a RIP.
    #[test]
    fn random_index_pack_missing() {
        let bytes = track_file(0x04, 1, &[WAV_CLIP], false);
        let without = bytes[..bytes.len() - RIP_LEN].to_vec();
        assert_eq!(
            codes(&run(without, &[WAV_CLIP])),
            ["ST2067-5:2020:5.1.5/RandomIndexPackMissing"]
        );
    }

    /// ST 2067-5 §5.3: the header or the footer is closed and complete.
    #[test]
    fn neither_partition_closed_and_complete() {
        let mut bytes = track_file(0x02, 1, &[WAV_CLIP], false);
        let footer_at = 16 + 5 + pack_value(1, 0, &[WAV_CLIP]).len();
        assert_eq!(bytes[footer_at + 14], 0x04);
        assert!(run(bytes.clone(), &[WAV_CLIP]).is_empty());
        bytes[footer_at + 14] = 0x02;
        // The footer carries header metadata, so it is reported as well.
        assert_eq!(
            codes(&run(bytes, &[WAV_CLIP])),
            [
                "ST2067-5:2020:5.3/FooterNotClosedComplete",
                "ST2067-5:2020:5.3/NotClosedComplete"
            ]
        );
    }

    fn run(bytes: Vec<u8>, descriptor: &[[u8; 16]]) -> Vec<ValidationIssue> {
        let descriptor: Vec<String> = descriptor
            .iter()
            .map(|ul| format!("urn:smpte:ul:{}", format_ul(ul)))
            .collect();
        validate_mxf_essence_from_reader(
            Ok(std::io::Cursor::new(bytes)),
            Path::new("t.mxf"),
            St2067_2Edition::V2020,
            St377_1Edition::V2011,
            Some(&descriptor),
        )
        .into_iter()
        .filter(|i| i.severity != Severity::Info)
        .collect()
    }

    fn codes(issues: &[ValidationIssue]) -> Vec<&str> {
        issues.iter().map(|i| i.code.as_str()).collect()
    }

    /// ST 377-1 §7.1: the EssenceContainers batch of a body partition pack
    /// holds the File Descriptor's label too: a shall when the partition is
    /// Closed, a should when it is Open. Every edition.
    #[test]
    fn body_partition_packs_list_the_essence_container() {
        let file = |status: u8, ecs: &[[u8; 16]]| {
            let header_len = 16 + 5 + pack_value(1, 0, &[WAV_CLIP]).len();
            let body_len = 16 + 5 + pack_value(1, 0, ecs).len();
            let footer_at = (header_len + body_len) as u64;
            let mut buf = Vec::new();
            for (kind, status, ecs) in [
                (0x02, 0x04, &[WAV_CLIP][..]),
                (0x03, status, ecs),
                (0x04, 0x04, &[WAV_CLIP][..]),
            ] {
                let mut key = Vec::new();
                write_partition_key(&mut key, kind, status);
                write_klv(&mut buf, &key, &pack_value(1, footer_at, ecs));
            }
            append_rip(&mut buf, &[0, header_len as u64, footer_at]);
            buf
        };
        let codes_of = |bytes: Vec<u8>, ed: St377_1Edition| -> Vec<String> {
            let descriptor = [format!("urn:smpte:ul:{}", format_ul(&WAV_CLIP))];
            validate_mxf_essence_from_reader(
                Ok(std::io::Cursor::new(bytes)),
                Path::new("t.mxf"),
                St2067_2Edition::V2020,
                ed,
                Some(&descriptor),
            )
            .into_iter()
            .filter(|i| i.severity != Severity::Info)
            .map(|i| i.code)
            .collect()
        };
        assert!(codes_of(file(0x04, &[WAV_CLIP]), St377_1Edition::V2011).is_empty());
        for (ed, closed, open) in [
            (
                St377_1Edition::V2011,
                "ST377-1:2011:7.1/PartitionEssenceContainersIncomplete",
                "ST377-1:2011:7.1/OpenPartitionEssenceContainersIncomplete",
            ),
            (
                St377_1Edition::V2011Am1Am2,
                "ST377-1:2011-Am1-Am2:7.1/PartitionEssenceContainersIncomplete",
                "ST377-1:2011-Am1-Am2:7.1/OpenPartitionEssenceContainersIncomplete",
            ),
            (
                St377_1Edition::V2019,
                "ST377-1:2019:7.1/PartitionEssenceContainersIncomplete",
                "ST377-1:2019:7.1/OpenPartitionEssenceContainersIncomplete",
            ),
        ] {
            assert_eq!(codes_of(file(0x04, &[J2K_FRAME]), ed), [closed]);
            assert_eq!(codes_of(file(0x03, &[J2K_FRAME]), ed), [open]);
        }
    }

    #[test]
    fn conformant_track_file_passes() {
        assert!(run(track_file(0x04, 1, &[WAV_CLIP], false), &[WAV_CLIP]).is_empty());
    }

    /// ST 377-1 §7.1: Closed partitions shall list the descriptor's
    /// container (header and footer); an Open header should.
    #[test]
    fn partition_batch_against_the_descriptor() {
        let issues = run(track_file(0x04, 1, &[WAV_CLIP], false), &[J2K_FRAME]);
        assert_eq!(
            codes(&issues),
            [
                "ST377-1:2011:7.1/PartitionEssenceContainersIncomplete",
                "ST377-1:2011:7.1/PartitionEssenceContainersIncomplete",
                "ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch"
            ]
        );
        assert!(issues.iter().all(|i| i.severity == Severity::Error));
        // Open Complete header (03h), Closed footer.
        let issues = run(track_file(0x03, 1, &[WAV_CLIP], false), &[J2K_FRAME]);
        assert_eq!(
            codes(&issues),
            [
                "ST377-1:2011:7.1/OpenPartitionEssenceContainersIncomplete",
                "ST377-1:2011:7.1/PartitionEssenceContainersIncomplete",
                "ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch"
            ]
        );
        assert_eq!(issues[0].severity, Severity::Warning);
    }

    /// ST 429-6:2006 §4: the partition packs of a Track File with
    /// Encrypted Triplets carry the Encrypted Essence Container label in
    /// place of the label of the essence, which only the File Descriptor
    /// keeps. Without triplets the label stands for nothing.
    #[test]
    fn partition_batch_of_an_encrypted_file() {
        let encrypted = crate::mxf::encryption::ENCRYPTED_CONTAINER;
        let bytes = track_file(0x04, 1, &[encrypted], false);
        let mut r = std::io::Cursor::new(bytes.clone());
        let (_, pack) = parse_header_pack(&mut r).unwrap();
        let descriptor = [format!("urn:smpte:ul:{}", format_ul(&WAV_CLIP))];
        let ed = St377_1Edition::V2011;
        let at = || Location::at_offset("t.mxf", 0);
        assert!(
            partition_batch_issue(at(), Path::new("t.mxf"), &pack, &descriptor, ed, true).is_none()
        );
        assert_eq!(
            partition_batch_issue(at(), Path::new("t.mxf"), &pack, &descriptor, ed, false)
                .map(|i| i.code),
            Some("ST377-1:2011:7.1/PartitionEssenceContainersIncomplete".to_string())
        );
        // The essence of `track_file` holds no triplets.
        assert_eq!(
            codes(&run(bytes, &[WAV_CLIP])),
            [
                "ST377-1:2011:7.1/PartitionEssenceContainersIncomplete",
                "ST377-1:2011:7.1/PartitionEssenceContainersIncomplete",
                "ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch"
            ]
        );
        // With triplets, the encrypted label corresponds to the container
        // the descriptor names (ST 2067-5 §5.2.2 with ST 429-6 §4).
        let packs = [(0, &pack)];
        let ed = St2067_5Edition::V2020;
        assert!(
            partition_label_mismatch(Path::new("t.mxf"), &packs, &descriptor, true, ed).is_none()
        );
        assert!(
            partition_label_mismatch(Path::new("t.mxf"), &packs, &descriptor, false, ed).is_some()
        );
    }

    /// ST 2067-5 §5.2.2: the one label of a partition pack is the File
    /// Descriptor's, the version byte and the multiple-wrappings label
    /// aside; a batch of two labels is EssenceContainerLabelNotSingle, not
    /// compared here. Reported once, under the edition of the file.
    #[test]
    fn the_one_partition_label_is_the_descriptors() {
        let multiple = [
            0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x03, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x7f,
            0x01, 0x00,
        ];
        let mismatch = |batch: &[[u8; 16]], descriptor: &[[u8; 16]]| {
            let bytes = track_file(0x04, 1, batch, false);
            let mut r = std::io::Cursor::new(bytes);
            let (_, pack) = parse_header_pack(&mut r).unwrap();
            let descriptor: Vec<String> = descriptor
                .iter()
                .map(|ul| format!("urn:smpte:ul:{}", format_ul(ul)))
                .collect();
            partition_label_mismatch(
                Path::new("t.mxf"),
                &[(0, &pack)],
                &descriptor,
                false,
                St2067_5Edition::V2013,
            )
            .map(|i| i.code)
        };
        let mut v = J2K_FRAME;
        v[7] ^= 0x0f;
        assert_eq!(mismatch(&[J2K_FRAME], &[v]), None);
        assert_eq!(mismatch(&[multiple, J2K_FRAME], &[J2K_FRAME]), None);
        assert_eq!(mismatch(&[J2K_FRAME], &[multiple, J2K_FRAME]), None);
        assert_eq!(mismatch(&[WAV_CLIP, J2K_FRAME], &[J2K_FRAME]), None);
        assert_eq!(mismatch(&[WAV_CLIP], &[]), None);
        assert_eq!(
            mismatch(&[multiple, WAV_CLIP], &[J2K_FRAME]).as_deref(),
            Some("ST2067-5:2013:5.2.2/EssenceContainerLabelMismatch")
        );
    }

    /// The version byte (byte 8) is not compared.
    #[test]
    fn partition_batch_ignores_the_version_byte() {
        let mut v = WAV_CLIP;
        v[7] = 0x0d;
        assert!(run(track_file(0x04, 1, &[WAV_CLIP], false), &[v]).is_empty());
    }

    /// ST 2067-5 §5.2.5: KAG size 1, in the header and the footer.
    #[test]
    fn kag_size_not_one() {
        let issues = run(track_file(0x04, 512, &[WAV_CLIP], false), &[WAV_CLIP]);
        assert_eq!(
            codes(&issues),
            [
                "ST2067-5:2020:5.2.5/KagSizeNotOne",
                "ST2067-5:2020:5.2.5/KagSizeNotOne"
            ]
        );
    }

    /// ST 2067-5 §5.2.2: one essence container label; the multiple-wrappings
    /// label is not counted.
    #[test]
    fn one_essence_container_label() {
        let issues = run(
            track_file(0x04, 1, &[WAV_CLIP, J2K_FRAME], false),
            &[WAV_CLIP],
        );
        assert_eq!(
            codes(&issues),
            ["ST2067-5:2020:5.2.2/EssenceContainerLabelNotSingle"]
        );
        let ok = track_file(0x04, 1, &[MULTIPLE_WRAPPINGS, WAV_CLIP], false);
        assert!(run(ok, &[WAV_CLIP]).is_empty());
    }

    /// ST 2067-5 §5.2.2: an empty header partition pack batch specifies no
    /// label. Both editions.
    #[test]
    fn an_empty_essence_container_batch_is_reported() {
        let issues = run(track_file(0x04, 1, &[], false), &[]);
        assert_eq!(
            codes(&issues),
            ["ST2067-5:2020:5.2.2/EssenceContainerLabelNotSingle"]
        );
        let issues = run(track_file(0x04, 1, &[MULTIPLE_WRAPPINGS], false), &[]);
        assert!(issues[0]
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("no label"));
        let tmp = dump_to_temp(&track_file(0x04, 1, &[], false));
        let issues = validate_mxf_essence(tmp.path(), St2067_2Edition::V2013);
        assert!(issues
            .iter()
            .any(|i| i.code == "ST2067-5:2013:5.2.2/EssenceContainerLabelNotSingle"));
    }

    /// ST 2067-5 §5.3: a footer with header metadata is closed and complete.
    #[test]
    fn footer_with_header_metadata_is_closed_complete() {
        let mut bytes = track_file(0x04, 1, &[WAV_CLIP], false);
        let footer_at = 16 + 5 + pack_value(1, 0, &[WAV_CLIP]).len();
        bytes[footer_at + 14] = 0x03; // Open Complete
        assert_eq!(
            codes(&run(bytes, &[WAV_CLIP])),
            ["ST2067-5:2020:5.3/FooterNotClosedComplete"]
        );
    }

    /// ST 2067-5 §5.1.2: the essence container is a Generic Container
    /// mapping.
    #[test]
    fn essence_container_is_a_generic_container_mapping() {
        let mut other = WAV_CLIP;
        other[12] = 0x03; // 0d010301.03: another container kind
        assert_eq!(
            codes(&run(track_file(0x04, 1, &[other], false), &[other])),
            ["ST2067-5:2020:5.1.2/EssenceContainerNotGenericContainer"]
        );
    }

    /// A label imferno does not know is a coverage notice, not an Error.
    #[test]
    fn unknown_essence_container_label_is_not_validated() {
        let mut other = WAV_CLIP;
        other[11] = 0x02; // 0d010302: outside the essence container node
        assert_eq!(
            codes(&run(track_file(0x04, 1, &[other], false), &[other])),
            ["IMFERNO:Mxf/EssenceContainerNotRecognised"]
        );
    }

    /// ST 2067-202:2023 §9.1: the ISXD essence container label is a
    /// Generic Container mapping (§7).
    #[test]
    fn isxd_essence_container_label_is_a_generic_container_mapping() {
        let isxd = PLUG_IN_GC_LABELS[0];
        assert_eq!(generic_container_mapping(&isxd), Some(true));
        let mut v13 = isxd;
        v13[7] = 0x0d;
        assert_eq!(generic_container_mapping(&v13), Some(true));
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/ISXD/CompleteIMP/ISXD_TEST_1_01_dovi_isxd.mxf");
        if !path.exists() {
            // The MXF test data is not checked in (scripts/fetch-test-data.sh).
            assert!(
                std::env::var_os("CI").is_none(),
                "fixture {} is missing in CI",
                path.display()
            );
            return;
        }
        let issues = validate_mxf_essence(&path, St2067_2Edition::V2020);
        assert!(
            !issues
                .iter()
                .any(|i| i.code.contains("EssenceContainerNot")),
            "{:?}",
            codes(&issues)
        );
    }

    /// A Generic Stream Partition (03h 11h) does not stop the walk to the
    /// footer: with the FooterPartition item pointing nowhere, the footer is
    /// still found.
    #[test]
    fn footer_found_past_a_generic_stream_partition() {
        let mut bytes = track_file(0x04, 1, &[WAV_CLIP], true);
        // FooterPartition item (value offset 24) points past the file.
        bytes[21 + 24..21 + 32].copy_from_slice(&u64::MAX.to_be_bytes());
        assert!(run(bytes, &[WAV_CLIP]).is_empty());
    }

    /// ST 377-1 §6.2.7 and the coverage notice when the footer cannot be
    /// located.
    #[test]
    fn footer_missing_or_not_located() {
        let bytes = track_file(0x04, 1, &[WAV_CLIP], false);
        let header_len = 16 + 5 + pack_value(1, 0, &[WAV_CLIP]).len();
        let issues = run(bytes[..header_len].to_vec(), &[WAV_CLIP]);
        assert_eq!(
            codes(&issues),
            [
                "ST377-1:2011:6.2.7/FooterPartitionMissing",
                "ST2067-5:2020:5.1.5/RandomIndexPackMissing"
            ]
        );
        let issues = run(bytes[..header_len + 10].to_vec(), &[WAV_CLIP]);
        assert_eq!(codes(&issues), ["IMFERNO:Mxf/MxfFooterNotLocated"]);
    }

    /// ST 377-1 §6.2.1: no Run-In with a Generalized OP.
    #[test]
    fn run_in_is_reported() {
        let mut bytes = vec![0u8; 100];
        let mut file = track_file(0x04, 1, &[WAV_CLIP], false);
        // The offsets in the file are relative to the header partition.
        bytes.append(&mut file);
        let issues = run(bytes, &[WAV_CLIP]);
        assert_eq!(codes(&issues), ["ST377-1:2011:6.2.1/RunInPresent"]);
    }

    /// OP-Atom (ST 390), not a Generalized Operational Pattern.
    const OP_ATOM: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x02, 0x0d, 0x01, 0x02, 0x01, 0x10, 0x00, 0x00,
        0x00,
    ];

    /// Put the operational pattern `op` in the header partition pack (and
    /// the footer partition pack, when there is one) of `bytes`.
    fn with_op(mut bytes: Vec<u8>, op: [u8; 16], header_at: usize) -> Vec<u8> {
        let at = header_at + 21 + 64;
        bytes[at..at + 16].copy_from_slice(&op);
        let footer_at = header_at + 16 + 5 + pack_value(1, 0, &[WAV_CLIP]).len();
        if bytes.len() > footer_at + 21 + 80 {
            bytes[footer_at + 21 + 64..footer_at + 21 + 80].copy_from_slice(&op);
        }
        bytes
    }

    /// ST 2067-5 §5.3: no run-in. With a Generalized OP the ST 377-1 rule
    /// reports it, otherwise the ST 2067-5 one.
    #[test]
    fn run_in_without_a_generalized_op_is_reported() {
        let mut bytes = vec![0u8; 100];
        bytes.append(&mut track_file(0x04, 1, &[WAV_CLIP], false));
        let issues = run(with_op(bytes, OP_ATOM, 100), &[WAV_CLIP]);
        let codes = codes(&issues);
        assert!(
            codes.contains(&"ST2067-5:2020:5.3/HeaderPartitionNotAtStart"),
            "{codes:?}"
        );
        assert!(
            !codes.contains(&"ST377-1:2011:6.2.1/RunInPresent"),
            "{codes:?}"
        );
    }

    /// ST 2067-5 §5.3: a footer partition, reported under ST 2067-5 when
    /// ST 377-1 does not ask for one.
    #[test]
    fn missing_footer_without_a_generalized_op_is_reported() {
        let bytes = track_file(0x04, 1, &[WAV_CLIP], false);
        let header_len = 16 + 5 + pack_value(1, 0, &[WAV_CLIP]).len();
        let bytes = with_op(bytes[..header_len].to_vec(), OP_ATOM, 0);
        let issues = run(bytes, &[WAV_CLIP]);
        let codes = codes(&issues);
        assert!(
            codes.contains(&"ST2067-5:2020:5.3/FooterPartitionMissing"),
            "{codes:?}"
        );
        assert!(
            !codes.contains(&"ST377-1:2011:6.2.7/FooterPartitionMissing"),
            "{codes:?}"
        );
    }

    /// ST 2067-5:2013 §5.1.8 (through ST 2067-2:2016): PCM audio is
    /// clip-wrapped.
    #[test]
    fn frame_wrapped_pcm_is_reported_under_2013() {
        let mut frame = WAV_CLIP;
        frame[14] = 0x01;
        let descriptor = vec![format!("urn:smpte:ul:{}", format_ul(&frame))];
        let issues: Vec<ValidationIssue> = validate_mxf_essence_from_reader(
            Ok(std::io::Cursor::new(track_file(0x04, 1, &[frame], false))),
            Path::new("t.mxf"),
            St2067_2Edition::V2016,
            St377_1Edition::V2011,
            Some(&descriptor),
        )
        .into_iter()
        .filter(|i| i.severity != Severity::Info)
        .collect();
        assert_eq!(
            codes(&issues),
            ["ST2067-5:2013:5.1.8/PcmAudioNotClipWrapped"]
        );
    }

    /// ST 2067-5 §5.1.8: PCM audio is clip-wrapped.
    #[test]
    fn frame_wrapped_pcm_is_reported() {
        let mut frame = WAV_CLIP;
        frame[14] = 0x01;
        assert_eq!(
            codes(&run(track_file(0x04, 1, &[frame], false), &[frame])),
            ["ST2067-5:2020:5.1.8/PcmAudioNotClipWrapped"]
        );
        // Clip-wrapped AES3 (04h) is clip-wrapped too.
        let mut aes3 = WAV_CLIP;
        aes3[14] = 0x04;
        assert_eq!(
            codes(&run(track_file(0x04, 1, &[aes3], false), &[aes3])),
            Vec::<&str>::new()
        );
    }

    /// Bit 0 of the qualifier is an ST 377-1 matter, bits 1-3 ST 2067-5.
    #[test]
    fn qualifier_and_marker_bit() {
        let qualifier_at = 21 + 64 + 14;
        let mut bytes = track_file(0x04, 1, &[WAV_CLIP], false);
        bytes[qualifier_at] = 0x00;
        assert_eq!(
            codes(&run(bytes, &[WAV_CLIP])),
            ["ST377-1:2011:8.3.3/OperationalPatternMarkerBit"]
        );
        let mut bytes = track_file(0x04, 1, &[WAV_CLIP], false);
        bytes[qualifier_at] = 0x09;
        assert_eq!(
            codes(&run(bytes, &[WAV_CLIP])),
            ["ST2067-5:2020:5.2.1/OperationalPatternQualifier"]
        );
    }

    /// A batch count the partition pack cannot hold is a parse failure, not
    /// an allocation of count × 16 bytes.
    #[test]
    fn huge_batch_count_is_rejected_unallocated() {
        let mut bytes = track_file(0x04, 1, &[WAV_CLIP], false);
        bytes[21 + 80..21 + 84].copy_from_slice(&0xff00_0001u32.to_be_bytes());
        let issues = validate_mxf_essence_from_reader(
            Ok(std::io::Cursor::new(bytes)),
            Path::new("t.mxf"),
            St2067_2Edition::V2020,
            St377_1Edition::V2011,
            None,
        );
        assert_eq!(codes(&issues), ["IMFERNO:Mxf/PartitionPackParseFailed"]);
    }

    /// Truncations and byte flips of a track file never panic.
    #[test]
    fn partition_checks_are_total() {
        let file = track_file(0x03, 1, &[WAV_CLIP, MULTIPLE_WRAPPINGS], true);
        for end in 0..file.len() {
            let _ = run(file[..end].to_vec(), &[J2K_FRAME]);
        }
        for at in 0..file.len() {
            let mut flipped = file.clone();
            flipped[at] ^= 0xff;
            let _ = run(flipped, &[J2K_FRAME]);
        }
    }
}
