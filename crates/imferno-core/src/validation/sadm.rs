//! SMPTE ST 2067-203 (MGA S-ADM Audio Plug-in) and ST 2067-204 (Audio with
//! ADM Metadata Plug-in): CPL-level validators.
//!
//! Each spec is checked against exactly its own edition: ST 2067-203:2023
//! and ST 2067-204:2026-05 (the only published edition of ST 2067-204).
//! Both define, in Clause 6, an Extension Sequence (`MGASADMSignalSequence`
//! / `ADMAudioSequence`, of `cpl:SequenceType`) and a per-Virtual-Track
//! parameter set under `ExtensionProperties`
//! (`MGASADMVirtualTrackParameterSet` / `ADMAudioVirtualTrackParameterSet`),
//! in namespaces whose year stays `/2022/`.
//!
//! The Sequences come from the CPL model's Extension Sequences
//! (`SequenceList::extension_sequences`, matched by namespace and local
//! name). The parameter sets are read from the CPL source XML by
//! namespace, since the model strips namespaces.
//!
//! The Track Files (Clause 5, §7.2.2: MXF descriptors and labels) are
//! checked by `mxf::sadm_track_file` in the package pass, which reads the
//! Resources through `track_file_uses`; the audio metadata (ITU-R BS.2076 /
//! BS.2125) is not checked (issue #117, layer 3).
//!
//! ST 2067-203 and -204 do not reference ST 2067-21: the App #2E rules come
//! from the validator the CPL's ApplicationIdentification selects.

use std::collections::{HashMap, HashSet};

use crate::assetmap::ImfUuid;
use crate::catalogue::st2067_203::{self, St2067_203Edition};
use crate::catalogue::st2067_204::{self, St2067_204Edition};
use crate::cpl::{CompositionPlaylist, EditRate};
use crate::diagnostics::rule::{Edition, Rule};
use crate::diagnostics::{Location, ValidationIssue};
use crate::validation::{ConstraintsValidator, ExtensionCoverage};

/// Namespace of ST 2067-203:2023 (§6.3.1 Table 4).
pub const URI_2067_203_2022: &str = "http://www.smpte-ra.org/ns/2067-203/2022";
/// Namespace of ST 2067-204:2026-05 (§6.3.1 Table 3).
pub const URI_2067_204_2022: &str = "http://www.smpte-ra.org/ns/2067-204/2022";

// ── Public API ───────────────────────────────────────────────────────────────

/// ST 2067-203:2023 MGA S-ADM Audio Plug-in validator (CPL level).
pub struct AppSadmPlugin2023;

impl ConstraintsValidator for AppSadmPlugin2023 {
    fn spec_id(&self) -> &str {
        "ST 2067-203:2023 (MGA S-ADM Audio Plug-in)"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        validate(cpl, &SADM, St2067_203Edition::V2023, &mut issues);
        issues
    }

    fn extension_coverage(&self, cpl: &CompositionPlaylist) -> Option<ExtensionCoverage> {
        coverage(cpl, &SADM)
    }
}

/// ST 2067-204:2026-05 Audio with ADM Metadata Plug-in validator (CPL level).
pub struct AppAdmPlugin2026;

impl ConstraintsValidator for AppAdmPlugin2026 {
    fn spec_id(&self) -> &str {
        "ST 2067-204:2026-05 (Audio with ADM Metadata Plug-in)"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        validate(cpl, &ADM, St2067_204Edition::V2026_05, &mut issues);
        issues
    }

    fn extension_coverage(&self, cpl: &CompositionPlaylist) -> Option<ExtensionCoverage> {
        coverage(cpl, &ADM)
    }
}

/// Whether the CPL uses the plug-in of namespace `ns`: an Extension
/// Sequence of its kind, or (by a cheap text test) a parameter set.
pub(crate) fn cpl_uses(cpl: &CompositionPlaylist, ns: &str) -> bool {
    let p = match ns {
        URI_2067_203_2022 => &SADM.names,
        URI_2067_204_2022 => &ADM.names,
        _ => return false,
    };
    let has_sequence = cpl.segment_list.segments.iter().any(|s| {
        let sl = &s.sequence_list;
        sl.extension_sequences
            .iter()
            .any(|e| p.is_sequence(e.namespace.as_deref(), &e.name))
            || sl
                .unreadable_extension_sequences
                .iter()
                .any(|e| p.is_sequence(e.namespace.as_deref(), &e.name))
    });
    has_sequence
        || cpl
            .source_xml
            .as_deref()
            .is_some_and(|x| x.contains(p.parameter_set) && x.contains(p.ns))
}

/// The Ids of the EssenceDescriptors that only Resources of ADM Audio
/// Sequences use (ST 2067-204:2026-05 §6.3.2), as `ImfUuid::to_string`
/// gives them: those of ADM Audio Track Files, which ST 2067-204 §5.1
/// exempts from the MCA labeling of ST 2067-2:2020 §5.3.6.
pub(crate) fn adm_only_descriptors(cpl: &CompositionPlaylist) -> HashSet<String> {
    let mut adm = HashSet::new();
    let mut other = HashSet::new();
    for segment in &cpl.segment_list.segments {
        let sl = &segment.sequence_list;
        for seq in &sl.extension_sequences {
            let is_adm = ADM.names.is_sequence(seq.namespace.as_deref(), &seq.name);
            for r in &seq.resource_list.resources {
                if let Some(e) = r.source_encoding {
                    if is_adm {
                        adm.insert(e.to_string());
                    } else {
                        other.insert(e.to_string());
                    }
                }
            }
        }
        for seq in &sl.main_audio_sequences {
            for r in &seq.resource_list.resources {
                if let Some(e) = r.source_encoding {
                    other.insert(e.to_string());
                }
            }
        }
    }
    adm.retain(|e| !other.contains(e));
    adm
}

/// One Resource of an S-ADM / ADM Sequence that references a Track File,
/// for the Track File checks of the MXF pass.
#[derive(Debug, Clone)]
pub(crate) struct TrackFileUse {
    /// Normalised TrackId of the Virtual Track.
    pub track_id: String,
    pub resource_id: ImfUuid,
    pub track_file_id: ImfUuid,
    pub source_encoding: Option<ImfUuid>,
    /// Resource EditRate, else the Composition's.
    pub edit_rate: Option<EditRate>,
    pub segment: usize,
    /// Id of the Sequence and position of the Resource in it.
    pub sequence_id: String,
    pub resource_index: usize,
    /// The Operational Mode URIs the Virtual Track's parameter sets name
    /// (empty when none was read).
    pub modes: Vec<String>,
    /// The link IDs of the soundfield group selectors for this Resource.
    pub selected_link_ids: Vec<String>,
    /// The element path of the first soundfield group selector for this
    /// Resource, if any.
    pub selector_path: Option<String>,
}

/// The Resources of the plug-in Sequences of `ns` in `cpl` that reference a
/// Track File, in document order.
pub(crate) fn track_file_uses(cpl: &CompositionPlaylist, ns: &str) -> Vec<TrackFileUse> {
    let names = match ns {
        URI_2067_203_2022 => &SADM.names,
        URI_2067_204_2022 => &ADM.names,
        _ => return Vec::new(),
    };
    let sets = cpl
        .source_xml
        .as_deref()
        .and_then(|x| parameter_sets(x, names))
        .unwrap_or_default();
    let mut out = Vec::new();
    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        for seq in segment
            .sequence_list
            .extension_sequences
            .iter()
            .filter(|s| names.is_sequence(s.namespace.as_deref(), &s.name))
        {
            let track_id = norm(&seq.track_id.to_string());
            let of_track: Vec<(usize, &ParameterSet)> = sets
                .iter()
                .enumerate()
                .filter(|(_, s)| s.track_id.iter().any(|t| norm(t) == track_id))
                .collect();
            let modes: Vec<String> = of_track
                .iter()
                .flat_map(|(_, s)| s.operational_mode.iter().map(|m| m.trim().to_string()))
                .collect();
            for (resource_index, r) in seq.resource_list.resources.iter().enumerate() {
                let Some(track_file_id) = r.track_file_id else {
                    continue;
                };
                let rid = norm(&r.id.to_string());
                let selected_link_ids = of_track
                    .iter()
                    .flat_map(|(_, s)| s.selectors.iter())
                    .filter(|sel| norm(&sel.resource_id) == rid)
                    .flat_map(|sel| sel.link_ids.iter().map(|l| l.trim().to_string()))
                    .collect();
                let selector_path = of_track.iter().find_map(|(i, s)| {
                    let n = s
                        .selectors
                        .iter()
                        .position(|sel| norm(&sel.resource_id) == rid)?;
                    Some(format!(
                        "CompositionPlaylist/ExtensionProperties/{}[{}]/{}[{}]",
                        names.parameter_set,
                        i + 1,
                        names.selector,
                        n + 1
                    ))
                });
                out.push(TrackFileUse {
                    track_id: track_id.clone(),
                    resource_id: r.id,
                    track_file_id,
                    source_encoding: r.source_encoding,
                    edit_rate: r.edit_rate.or(cpl.edit_rate),
                    segment: seg_idx,
                    sequence_id: seq.id.to_string(),
                    resource_index,
                    modes: modes.clone(),
                    selected_link_ids,
                    selector_path,
                });
            }
        }
    }
    out
}

/// Operational Mode A of ST 2067-203:2023 (§7.2.3).
pub(crate) const SADM_MODE_A: &str = "http://www.smpte-ra.org/ns/2067-203/2022#Operational-Mode-A";

// ── Per-spec tables ──────────────────────────────────────────────────────────

/// Element names of one plug-in.
struct Names {
    ns: &'static str,
    sequence: &'static str,
    parameter_set: &'static str,
    operational_mode: &'static str,
    selector: &'static str,
    link_id: &'static str,
    virtual_track: &'static str,
    /// Plain name of the audio kind in messages ("S-ADM audio").
    label: &'static str,
    /// The Operational Modes this document defines (§7.2.3).
    modes: &'static [&'static str],
}

impl Names {
    fn is_sequence(&self, ns: Option<&str>, name: &str) -> bool {
        ns == Some(self.ns) && name == self.sequence
    }
}

struct Plugin<E: Edition + 'static> {
    names: Names,
    /// The document and edition, as named in the not-validated notice.
    spec: &'static str,
    /// What the notice lists as not validated.
    not_checked: &'static str,
    resource_not_track_file: &'static Rule<E>,
    missing: &'static Rule<E>,
    duplicate: &'static Rule<E>,
    id_duplicate: &'static Rule<E>,
    orphaned: &'static Rule<E>,
    invalid: &'static Rule<E>,
    mode_unknown: &'static Rule<E>,
    mode_not_recognized: &'static Rule<E>,
    selector_duplicate: &'static Rule<E>,
    selector_orphaned: &'static Rule<E>,
    link_duplicate: &'static Rule<E>,
    edit_rate_homogeneous: &'static Rule<E>,
    /// ST 2067-203 §6.3.2 only; ST 2067-204 has no such rule.
    edit_rate_multiple: Option<&'static Rule<E>>,
}

const NOT_VALIDATED_203: &str = "the MGA S-ADM Track Files (ST 2067-203 Clause 5 and §7.2.2: \
     MGA Sound Essence Descriptor, S-ADM Audio Metadata SubDescriptor, MGA Soundfield Group \
     Label SubDescriptors, wrapping and index table; and from Clause 6 the Resource EditRate \
     against the Track File, a constant audio sampling rate, and each \
     MGASoundfieldGroupLinkID against the Track File's MCALinkIDs) and the S-ADM metadata \
     they carry (ITU-R BS.2076 / BS.2125, including the audioProgramme rules of Operational \
     Mode A)";
const NOT_VALIDATED_204: &str = "the ADM Audio Track Files (ST 2067-204 Clause 5 and §7.2.2: \
     ADMAudioMetadataSubDescriptor and ADMSoundfieldGroupLabelSubDescriptors; and from \
     Clause 6 the Resource EditRate against the Track File, a constant audio sampling rate, \
     and each ADMSoundfieldGroupLinkID against the Track File's MCALinkIDs) and the ADM \
     metadata they carry (ITU-R BS.2076, including the audioProgramme rules of Operational \
     Mode A)";

/// What the Track File checks of the MXF pass cover, for the narrowed notice.
pub(crate) const TRACK_FILES_CHECKED_203: &str = "the MXF header metadata of its MGA S-ADM Track \
     Files (ST 2067-203:2023 §4.2 as the MGA Audio Metadata SubDescriptors show it, Clause 5: \
     MGA Sound Essence Descriptor, ContainerConstraintsSubDescriptor, clip wrapping, S-ADM Audio \
     Metadata SubDescriptor, MGA Soundfield Group Label SubDescriptor items; the Resource \
     EditRate, constant audio sampling rate and MGASoundfieldGroupLinkID references of Clause 6; \
     the label items of §7.2.2 Table 8) and, of ST 2067-2 §6.8, only these items of the CPL \
     EssenceDescriptors against the File Descriptor of the top-level File Package: the kind of \
     descriptor, AudioSampleRate, ChannelCount, QuantizationBits, the kinds of SubDescriptors, \
     the File Descriptors of a Multiple Descriptor, and of each MGA Soundfield Group Label \
     SubDescriptor matched by MCALinkID its MCATagSymbol, MCATagName, MCATitle, \
     MCATitleVersion, MCAContent, MCAUseClass and ADMAudioProgrammeID";
/// What stays unchecked once the Track Files were read.
pub(crate) const NOT_VALIDATED_203_AFTER_TRACK_FILES: &str = "the S-ADM metadata (ITU-R BS.2076 \
     / BS.2125: S-ADM frame types of §4.2, one MGA Soundfield Group Label SubDescriptor per \
     soundfield group or audioProgramme (§5.6.1, §7.2.2), RFC5646SpokenLanguage, the \
     ADMAudioProgrammeID and MCATitle values of Operational Mode A) and what only the essence \
     shows (constant sections of §4.3, the index table of §5.2, ChannelCount and AudioSampleRate \
     against the MGA Audio Essence)";
pub(crate) const TRACK_FILES_CHECKED_204: &str = "the MXF header metadata of its ADM Audio Track \
     Files as far as imferno reads it (ST 2067-204:2026-05 §5.1 Wave Audio Essence Descriptor and \
     Channel Assignment, §5.4.1 forbidden labels; the Resource EditRate and constant audio \
     sampling rate of Clause 6)";
pub(crate) const NOT_VALIDATED_204_AFTER_TRACK_FILES: &str = "the ST 2131 SubDescriptors of the \
     ADM Audio Track Files (ADMAudioMetadataSubDescriptor, ADMSoundfieldGroupLabelSubDescriptors \
     and the Operational Mode A rules on them, and each ADMSoundfieldGroupLinkID against their \
     MCALinkIDs: the SMPTE registers imferno embeds do not define these sets) and the ADM \
     metadata they carry (ITU-R BS.2076)";

static SADM: Plugin<St2067_203Edition> = Plugin {
    names: Names {
        ns: URI_2067_203_2022,
        sequence: "MGASADMSignalSequence",
        parameter_set: "MGASADMVirtualTrackParameterSet",
        operational_mode: "MGASADMOperationalMode",
        selector: "MGASADMSoundfieldGroupSelector",
        link_id: "MGASoundfieldGroupLinkID",
        virtual_track: "MGA S-ADM Virtual Track",
        label: "S-ADM audio",
        modes: &["http://www.smpte-ra.org/ns/2067-203/2022#Operational-Mode-A"],
    },
    spec: "ST 2067-203:2023",
    not_checked: NOT_VALIDATED_203,
    resource_not_track_file: &st2067_203::SequenceResourceNotTrackFile,
    missing: &st2067_203::VirtualTrackParameterSetMissing,
    duplicate: &st2067_203::VirtualTrackParameterSetDuplicate,
    id_duplicate: &st2067_203::VirtualTrackParameterSetIdDuplicate,
    orphaned: &st2067_203::VirtualTrackParameterSetOrphaned,
    invalid: &st2067_203::VirtualTrackParameterSetInvalid,
    mode_unknown: &st2067_203::OperationalModeUnknown,
    mode_not_recognized: &st2067_203::OperationalModeNotRecognized,
    selector_duplicate: &st2067_203::SoundfieldGroupSelectorDuplicate,
    selector_orphaned: &st2067_203::SoundfieldGroupSelectorResourceIdOrphaned,
    link_duplicate: &st2067_203::SoundfieldGroupLinkIdDuplicate,
    edit_rate_homogeneous: &st2067_203::EditRateNotHomogeneous,
    edit_rate_multiple: Some(&st2067_203::EditRateNotMultipleOfMainImage),
};

static ADM: Plugin<St2067_204Edition> = Plugin {
    names: Names {
        ns: URI_2067_204_2022,
        sequence: "ADMAudioSequence",
        parameter_set: "ADMAudioVirtualTrackParameterSet",
        operational_mode: "ADMOperationalMode",
        selector: "ADMSoundfieldGroupSelector",
        link_id: "ADMSoundfieldGroupLinkID",
        virtual_track: "ADM Audio Virtual Track",
        label: "ADM audio",
        modes: &["http://www.smpte-ra.org/ns/2067-204/2022#Operational-Mode-A"],
    },
    spec: "ST 2067-204:2026-05",
    not_checked: NOT_VALIDATED_204,
    resource_not_track_file: &st2067_204::SequenceResourceNotTrackFile,
    missing: &st2067_204::VirtualTrackParameterSetMissing,
    duplicate: &st2067_204::VirtualTrackParameterSetDuplicate,
    id_duplicate: &st2067_204::VirtualTrackParameterSetIdDuplicate,
    orphaned: &st2067_204::VirtualTrackParameterSetOrphaned,
    invalid: &st2067_204::VirtualTrackParameterSetInvalid,
    mode_unknown: &st2067_204::OperationalModeUnknown,
    mode_not_recognized: &st2067_204::OperationalModeNotRecognized,
    selector_duplicate: &st2067_204::SoundfieldGroupSelectorDuplicate,
    selector_orphaned: &st2067_204::SoundfieldGroupSelectorResourceIdOrphaned,
    link_duplicate: &st2067_204::SoundfieldGroupLinkIdDuplicate,
    edit_rate_homogeneous: &st2067_204::EditRateNotHomogeneous,
    edit_rate_multiple: None,
};

/// What `validate` checks of `cpl` for plug-in `p`, for the narrowed
/// not-validated notice: only what actually ran. `None` without the source
/// XML (nothing is claimed of a CPL built in code).
fn coverage<E: Edition>(cpl: &CompositionPlaylist, p: &Plugin<E>) -> Option<ExtensionCoverage> {
    let names = &p.names;
    let xml = cpl.source_xml.as_deref()?;
    let sets_read = parameter_sets(xml, names).is_some();
    let unreadable = cpl.segment_list.segments.iter().any(|s| {
        s.sequence_list
            .unreadable_extension_sequences
            .iter()
            .any(|u| names.is_sequence(u.namespace.as_deref(), &u.name))
    });
    let mut checked = if sets_read {
        format!(
            "the CPL-level constraints of {} (Clause 6: Virtual Track Parameter Sets, \
             Operational Mode, soundfield group selectors, Edit Rate) were checked",
            p.spec
        )
    } else {
        format!(
            "the CPL-level constraints of {} on the Resource type and Edit Rate (Clause 6) were \
             checked; the Virtual Track Parameter Sets could not be read, so they (with the \
             Operational Mode and soundfield group selectors) were not checked",
            p.spec
        )
    };
    if unreadable {
        checked.push_str(&format!(
            "; an {seq} could not be read, so its Resources and Edit Rate were not checked",
            seq = names.sequence
        ));
        if sets_read {
            checked.push_str(
                ", nor whether each Virtual Track Parameter Set's TrackId names a Virtual Track \
                 and each soundfield group selector's ResourceId one of its Resources",
            );
        }
    }
    Some(ExtensionCoverage {
        namespace: names.ns,
        name: names.sequence,
        checked,
        not_checked: p.not_checked,
        missing: "its track files and audio metadata",
    })
}

// ── Parameter sets, read from the source XML by namespace ────────────────────

#[derive(Debug, Default)]
struct Selector {
    resource_id: String,
    link_ids: Vec<String>,
}

/// One parameter set element, as read: its children in the plug-in
/// namespace (others are the xs:any extension point and are skipped).
#[derive(Debug, Default)]
struct ParameterSet {
    /// Local names of the children in the plug-in namespace, in order.
    children: Vec<String>,
    id: Vec<String>,
    track_id: Vec<String>,
    operational_mode: Vec<String>,
    selectors: Vec<Selector>,
    /// Local names of the children of each selector in the plug-in namespace.
    selector_children: Vec<Vec<String>>,
}

/// The parameter sets of `ns` among the children of
/// `CompositionPlaylist/ExtensionProperties`, in document order. `None`
/// when the XML cannot be read to its end (it is reported elsewhere).
fn parameter_sets(xml: &str, names: &Names) -> Option<Vec<ParameterSet>> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::NsReader::from_str(xml);
    // (namespace, local name) per open element.
    let mut path: Vec<(Option<String>, String)> = Vec::new();
    let mut out: Vec<ParameterSet> = Vec::new();
    let mut text = String::new();
    loop {
        let from = reader.buffer_position() as usize;
        let (ns, event) = reader.read_resolved_event().ok()?;
        let ns = match ns {
            quick_xml::name::ResolveResult::Bound(n) => Some(n.as_ref().to_string()),
            _ => None,
        };
        let to = reader.buffer_position() as usize;
        let raw = &xml[from..to];
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let local = e.local_name().as_ref().to_string();
                let in_ns = ns.as_deref() == Some(names.ns);
                let depth = path.len() + 1;
                // depth 1 CompositionPlaylist, 2 ExtensionProperties,
                // 3 parameter set, 4 its children, 5 selector children.
                let in_set = depth >= 3
                    && path.get(1).is_some_and(|(_, n)| n == "ExtensionProperties")
                    && (depth == 3
                        || path.get(2).is_some_and(|(pns, n)| {
                            pns.as_deref() == Some(names.ns) && n == names.parameter_set
                        }));
                if in_set && in_ns {
                    if depth == 3 && local == names.parameter_set {
                        out.push(ParameterSet::default());
                    } else if depth == 4 {
                        if let Some(set) = out.last_mut() {
                            set.children.push(local.clone());
                            if local == names.selector {
                                set.selectors.push(Selector::default());
                                set.selector_children.push(Vec::new());
                            }
                        }
                    } else if depth == 5
                        && path.get(3).is_some_and(|(pns, n)| {
                            pns.as_deref() == Some(names.ns) && n == names.selector
                        })
                    {
                        if let Some(c) = out.last_mut().and_then(|s| s.selector_children.last_mut())
                        {
                            c.push(local.clone());
                        }
                    }
                }
                text.clear();
                if empty {
                    record(&mut out, &path, ns.as_deref(), &local, "", names);
                } else {
                    path.push((ns, local));
                }
            }
            Event::End(_) => {
                if let Some((ns, local)) = path.pop() {
                    let value = std::mem::take(&mut text);
                    record(&mut out, &path, ns.as_deref(), &local, &value, names);
                }
            }
            Event::Text(t) => {
                if let Ok(v) = quick_xml::escape::unescape(&t) {
                    text.push_str(&v);
                }
            }
            Event::GeneralRef(_) => {
                if let Ok(v) = quick_xml::escape::unescape(raw) {
                    text.push_str(&v);
                }
            }
            Event::CData(c) => {
                let value: &str = &c;
                text.push_str(value);
            }
            Event::Eof => return Some(out),
            _ => {}
        }
    }
}

/// Record the text of a closed element at `parent_path` + (ns, local).
fn record(
    out: &mut [ParameterSet],
    parent_path: &[(Option<String>, String)],
    ns: Option<&str>,
    local: &str,
    value: &str,
    names: &Names,
) {
    if ns != Some(names.ns) {
        return;
    }
    let in_ext = parent_path
        .get(1)
        .is_some_and(|(_, n)| n == "ExtensionProperties");
    let parent_is = |i: usize, name: &str| {
        parent_path
            .get(i)
            .is_some_and(|(pns, n)| pns.as_deref() == Some(names.ns) && n == name)
    };
    let Some(set) = out.last_mut() else {
        return;
    };
    if !in_ext || !parent_is(2, names.parameter_set) {
        return;
    }
    let value = value.to_string();
    match parent_path.len() {
        3 => match local {
            "Id" => set.id.push(value),
            "TrackId" => set.track_id.push(value),
            l if l == names.operational_mode => set.operational_mode.push(value),
            _ => {}
        },
        4 if parent_is(3, names.selector) => {
            if let Some(sel) = set.selectors.last_mut() {
                match local {
                    "ResourceId" => sel.resource_id = value,
                    l if l == names.link_id => sel.link_ids.push(value),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn is_uuid(s: &str) -> bool {
    crate::cpl::is_uuid_type(s)
}

fn norm(s: &str) -> String {
    s.trim()
        .to_ascii_lowercase()
        .trim_start_matches("urn:uuid:")
        .to_string()
}

/// What is wrong with a parameter set's structure (Table 6 / Table 7),
/// `None` when it is as defined.
fn structure_problem(set: &ParameterSet, names: &Names) -> Option<String> {
    let order = [
        "Id".to_string(),
        "TrackId".to_string(),
        names.operational_mode.to_string(),
    ];
    let head: Vec<&String> = set.children.iter().take(3).collect();
    if head.len() < 3 || head.iter().zip(order.iter()).any(|(a, b)| *a != b) {
        return Some(format!(
            "its children in the {} namespace are [{}]; Id, TrackId and {} are required, \
             exactly once and in that order",
            names.ns,
            set.children.join(", "),
            names.operational_mode
        ));
    }
    if let Some(other) = set.children[3..].iter().find(|c| *c != names.selector) {
        return Some(format!(
            "{other} is not an element of the {} (after {} only {} elements may follow)",
            names.parameter_set, names.operational_mode, names.selector
        ));
    }
    if !is_uuid(&set.id[0]) {
        return Some(format!("Id '{}' is not a urn:uuid UUID", set.id[0].trim()));
    }
    if !is_uuid(&set.track_id[0]) {
        return Some(format!(
            "TrackId '{}' is not a urn:uuid UUID",
            set.track_id[0].trim()
        ));
    }
    for (i, (sel, children)) in set.selectors.iter().zip(&set.selector_children).enumerate() {
        let n = i + 1;
        let ok_order = children.first().is_some_and(|c| c == "ResourceId")
            && children.len() >= 2
            && children[1..].iter().all(|c| c == names.link_id);
        if !ok_order {
            return Some(format!(
                "{} {n} has children [{}]; one ResourceId followed by one or more {} is required",
                names.selector,
                children.join(", "),
                names.link_id
            ));
        }
        if !is_uuid(&sel.resource_id) {
            return Some(format!(
                "{} {n} ResourceId '{}' is not a urn:uuid UUID",
                names.selector,
                sel.resource_id.trim()
            ));
        }
        if let Some(bad) = sel.link_ids.iter().find(|l| !is_uuid(l)) {
            return Some(format!(
                "{} {n} {} '{}' is not a urn:uuid UUID",
                names.selector,
                names.link_id,
                bad.trim()
            ));
        }
    }
    None
}

// ── Validation ───────────────────────────────────────────────────────────────

/// One Virtual Track of the plug-in's Sequence kind.
#[derive(Default)]
struct VirtualTrack {
    /// Resource Ids (normalised), in order.
    resources: HashSet<String>,
    /// Resolved Edit Rates with the Resource Id that first has each.
    edit_rates: Vec<(EditRate, String)>,
}

fn validate<E: Edition>(
    cpl: &CompositionPlaylist,
    p: &Plugin<E>,
    ed: E,
    issues: &mut Vec<ValidationIssue>,
) {
    let names = &p.names;
    let loc = || Location::new().with_cpl(cpl.id);

    // Virtual Tracks of this kind, by TrackId, in first-seen order.
    let mut tracks: Vec<(String, VirtualTrack)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut unreadable = false;
    for segment in &cpl.segment_list.segments {
        let sl = &segment.sequence_list;
        unreadable |= sl
            .unreadable_extension_sequences
            .iter()
            .any(|s| names.is_sequence(s.namespace.as_deref(), &s.name));
        for seq in sl
            .extension_sequences
            .iter()
            .filter(|s| names.is_sequence(s.namespace.as_deref(), &s.name))
        {
            let key = norm(&seq.track_id.to_string());
            let i = *index.entry(key.clone()).or_insert_with(|| {
                tracks.push((key.clone(), VirtualTrack::default()));
                tracks.len() - 1
            });
            let track = &mut tracks[i].1;
            for r in &seq.resource_list.resources {
                let rid = norm(&r.id.to_string());
                track.resources.insert(rid.clone());
                // §6.3.2: Resources of type TrackFileResourceType.
                let missing: Vec<&str> = [
                    ("TrackFileId", r.track_file_id.is_none()),
                    ("SourceEncoding", r.source_encoding.is_none()),
                ]
                .into_iter()
                .filter_map(|(n, absent)| absent.then_some(n))
                .collect();
                if !missing.is_empty() {
                    issues.push(
                        ValidationIssue::from_rule(
                            p.resource_not_track_file,
                            ed,
                            format!(
                                "An {} Resource has no {}.",
                                names.label,
                                missing.join(" and no ")
                            ),
                        )
                        .with_suggestion("Give each Resource a TrackFileId and a SourceEncoding.")
                        .with_detail(format!(
                            "{} {}: Resource {} has no {}; Resources of an {} shall be of type \
                             TrackFileResourceType.",
                            names.sequence,
                            seq.id,
                            r.id,
                            missing.join(" and no "),
                            names.sequence
                        ))
                        .with_location(loc().with_resource_id(r.id.to_string())),
                    );
                }
                if let Some(er) = r.edit_rate.or(cpl.edit_rate) {
                    if !track.edit_rates.iter().any(|(e, _)| e.same_rate(er)) {
                        track.edit_rates.push((er, r.id.to_string()));
                    }
                }
            }
        }
    }

    // §6.3.3 EditRate constant within a Virtual Track.
    for (track_id, t) in &tracks {
        if let [(first, _), rest @ ..] = t.edit_rates.as_slice() {
            for (er, rid) in rest {
                issues.push(
                    ValidationIssue::from_rule(
                        p.edit_rate_homogeneous,
                        ed,
                        format!(
                            "The edit rate changes from {}/{} to {}/{} within an {} track.",
                            first.numerator,
                            first.denominator,
                            er.numerator,
                            er.denominator,
                            names.label
                        ),
                    )
                    .with_suggestion("Use one edit rate for every Resource of the track.")
                    .with_detail(format!(
                        "{} urn:uuid:{track_id}: Resource {rid} has Edit Rate {}/{}, but earlier \
                         Resources have {}/{}; the EditRate shall remain constant within the \
                         Virtual Track.",
                        names.virtual_track,
                        er.numerator,
                        er.denominator,
                        first.numerator,
                        first.denominator
                    ))
                    .with_location(loc().with_resource_id(rid.clone())),
                );
            }
        }
    }

    // ST 2067-203 §6.3.2: integer multiple of the Main Image Edit Rate.
    if let Some(rule) = p.edit_rate_multiple {
        let main_image = cpl
            .segment_list
            .segments
            .iter()
            .flat_map(|s| &s.sequence_list.main_image_sequences)
            .flat_map(|s| &s.resource_list.resources)
            .find_map(|r| r.edit_rate.or(cpl.edit_rate));
        if let Some(img) = main_image {
            for (track_id, t) in &tracks {
                for (er, rid) in &t.edit_rates {
                    // A zero rate is no evidence about this rule.
                    if [er.numerator, er.denominator, img.numerator, img.denominator].contains(&0) {
                        continue;
                    }
                    // er / img = (er.n * img.d) / (er.d * img.n) must be an integer.
                    let num = er.numerator as u64 * img.denominator as u64;
                    let den = er.denominator as u64 * img.numerator as u64;
                    if !num.is_multiple_of(den) {
                        issues.push(
                            ValidationIssue::from_rule(
                                rule,
                                ed,
                                format!(
                                    "The {} edit rate {}/{} is not a whole multiple of the image \
                                     edit rate {}/{}.",
                                    names.label,
                                    er.numerator,
                                    er.denominator,
                                    img.numerator,
                                    img.denominator
                                ),
                            )
                            .with_detail(format!(
                                "{} urn:uuid:{track_id}: Resource {rid} has Edit Rate {}/{}, which \
                                 is not an integer multiple of the Main Image Virtual Track Edit \
                                 Rate {}/{}.",
                                names.virtual_track,
                                er.numerator,
                                er.denominator,
                                img.numerator,
                                img.denominator
                            ))
                            .with_location(loc().with_resource_id(rid.clone())),
                        );
                    }
                }
            }
        }
    }

    // Parameter sets: only with the source XML (a CPL built in code has
    // none to read, so nothing about them is claimed).
    let Some(xml) = cpl.source_xml.as_deref() else {
        return;
    };
    let Some(sets) = parameter_sets(xml, names) else {
        return;
    };
    let path = |i: usize| {
        format!(
            "CompositionPlaylist/ExtensionProperties/{}[{}]",
            names.parameter_set,
            i + 1
        )
    };
    let selector_path = |i: usize, n: usize| format!("{}/{}[{}]", path(i), names.selector, n + 1);

    // §6.3.4.1 Table 6 / §6.3.5.1 Table 7: structure. Only well-formed
    // sets take part in the cross-reference checks.
    let mut good: Vec<(usize, &ParameterSet)> = Vec::new();
    for (i, set) in sets.iter().enumerate() {
        match structure_problem(set, names) {
            Some(problem) => issues.push(
                ValidationIssue::from_rule(
                    p.invalid,
                    ed,
                    format!("{} parameter set {} is malformed.", names.label, i + 1),
                )
                .with_detail(format!("{} {}: {problem}.", names.parameter_set, i + 1))
                .with_location(loc().with_path(path(i))),
            ),
            None => good.push((i, set)),
        }
    }

    // §6.3.4.2 unique Id.
    let mut ids: HashMap<String, usize> = HashMap::new();
    for (i, set) in &good {
        let id = norm(&set.id[0]);
        if let Some(first) = ids.get(&id) {
            issues.push(
                ValidationIssue::from_rule(
                    p.id_duplicate,
                    ed,
                    format!(
                        "{} parameter sets {} and {} have the same Id.",
                        names.label,
                        first + 1,
                        i + 1
                    ),
                )
                .with_suggestion("Give each parameter set its own Id.")
                .with_detail(format!(
                    "{} {} has Id {}, as {} {} has; no two shall have the same Id.",
                    names.parameter_set,
                    i + 1,
                    set.id[0].trim(),
                    names.parameter_set,
                    first + 1
                ))
                .with_location(loc().with_path(path(*i))),
            );
        } else {
            ids.insert(id, *i);
        }
    }

    // §6.3.4.3 TrackId names a Virtual Track of this kind; §6.3.4.1 at
    // most one per Virtual Track.
    // A set that is otherwise invalid but names its Virtual Track by a
    // UUID TrackId still counts toward that track (Missing / Duplicate):
    // its defect is reported once, as Invalid.
    let mut by_track: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, set) in sets.iter().enumerate() {
        if good.iter().any(|(g, _)| *g == i) {
            continue;
        }
        if let [tid] = set.track_id.as_slice() {
            let tid = norm(tid);
            if is_uuid(set.track_id[0].as_str()) && index.contains_key(&tid) {
                by_track.entry(tid).or_default().push(i);
            }
        }
    }
    for (i, set) in &good {
        let tid = norm(&set.track_id[0]);
        if !index.contains_key(&tid) {
            // A Sequence of this kind that could not be read may carry it.
            if !unreadable {
                issues.push(
                    ValidationIssue::from_rule(
                        p.orphaned,
                        ed,
                        format!(
                            "{} parameter set {} belongs to no {} track of the composition.",
                            names.label,
                            i + 1,
                            names.label
                        ),
                    )
                    .with_detail(format!(
                        "{} {} has TrackId {}, which is the TrackId of no {} in the \
                         Composition.",
                        names.parameter_set,
                        i + 1,
                        set.track_id[0].trim(),
                        names.sequence
                    ))
                    .with_location(loc().with_path(path(*i))),
                );
            }
            continue;
        }
        by_track.entry(tid).or_default().push(*i);
    }
    for v in by_track.values_mut() {
        v.sort_unstable();
    }
    for (track_id, _) in &tracks {
        match by_track.get(track_id).map(Vec::as_slice) {
            None | Some([]) => issues.push(
                ValidationIssue::from_rule(
                    p.missing,
                    ed,
                    format!("An {} track has no parameter set.", names.label),
                )
                .with_suggestion(format!(
                    "Add one {} for the track to ExtensionProperties.",
                    names.parameter_set
                ))
                .with_detail(format!(
                    "{} urn:uuid:{track_id} has no {} in ExtensionProperties; exactly one is \
                     required per {}.",
                    names.virtual_track, names.parameter_set, names.virtual_track
                ))
                .with_location(loc().with_path("CompositionPlaylist/ExtensionProperties")),
            ),
            Some([_]) => {}
            Some(many) => issues.push(
                ValidationIssue::from_rule(
                    p.duplicate,
                    ed,
                    format!(
                        "An {} track has {} parameter sets; exactly one is allowed.",
                        names.label,
                        many.len()
                    ),
                )
                .with_detail(format!(
                    "{} urn:uuid:{track_id} has {} {} elements ({}); exactly one is required.",
                    names.virtual_track,
                    many.len(),
                    names.parameter_set,
                    many.iter()
                        .map(|i| format!("#{}", i + 1))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
                .with_location(loc().with_path(path(many[1]))),
            ),
        }
    }

    for (i, set) in &good {
        // §6.3.4.4 / §7: the Operational Mode.
        let mode = set.operational_mode[0].trim();
        if !names.modes.contains(&mode) {
            let (rule, message, why) = if mode.is_empty() || mode.starts_with(names.ns) {
                (
                    p.mode_unknown,
                    format!(
                        "{} parameter set {} names an Operational Mode that does not exist.",
                        names.label,
                        i + 1
                    ),
                    format!(
                        "names no Operational Mode this document defines (defined: {})",
                        names.modes.join(", ")
                    ),
                )
            } else {
                (
                    p.mode_not_recognized,
                    format!(
                        "Skipped the Operational Mode rules of {} parameter set {}: imferno does \
                         not know that mode.",
                        names.label,
                        i + 1
                    ),
                    "names an Operational Mode imferno does not know; conformance to it was not \
                     checked"
                        .to_string(),
                )
            };
            issues.push(
                ValidationIssue::from_rule(rule, ed, message)
                    .with_detail(format!(
                        "{} {}: {} '{mode}' {why}.",
                        names.parameter_set,
                        i + 1,
                        names.operational_mode
                    ))
                    .with_location(loc().with_path(path(*i))),
            );
        }

        // §6.3.4.5 / §6.3.5.2: selectors.
        let track = index.get(&norm(&set.track_id[0])).map(|&t| &tracks[t].1);
        let mut seen: HashSet<String> = HashSet::new();
        for (n, sel) in set.selectors.iter().enumerate() {
            let rid = norm(&sel.resource_id);
            if !seen.insert(rid.clone()) {
                issues.push(
                    ValidationIssue::from_rule(
                        p.selector_duplicate,
                        ed,
                        format!(
                            "{} parameter set {} has two soundfield group selectors for one \
                             Resource.",
                            names.label,
                            i + 1
                        ),
                    )
                    .with_detail(format!(
                        "{} {}: {} {} selects from Resource {}, as an earlier one does; zero or \
                         one is allowed per Resource.",
                        names.parameter_set,
                        i + 1,
                        names.selector,
                        n + 1,
                        sel.resource_id.trim()
                    ))
                    .with_location(loc().with_path(selector_path(*i, n))),
                );
            }
            if let Some(t) = track {
                if !unreadable && !t.resources.contains(&rid) {
                    issues.push(
                        ValidationIssue::from_rule(
                            p.selector_orphaned,
                            ed,
                            format!(
                                "A soundfield group selector of {} parameter set {} names a \
                                 Resource that is not in its track.",
                                names.label,
                                i + 1
                            ),
                        )
                        .with_detail(format!(
                            "{} {}: {} {} has ResourceId {}, which is the Id of no Resource of \
                             {} urn:uuid:{}.",
                            names.parameter_set,
                            i + 1,
                            names.selector,
                            n + 1,
                            sel.resource_id.trim(),
                            names.virtual_track,
                            norm(&set.track_id[0])
                        ))
                        .with_location(loc().with_path(selector_path(*i, n))),
                    );
                }
            }
            let mut links: HashSet<String> = HashSet::new();
            for l in &sel.link_ids {
                if !links.insert(norm(l)) {
                    issues.push(
                        ValidationIssue::from_rule(
                            p.link_duplicate,
                            ed,
                            format!(
                                "A soundfield group selector of {} parameter set {} lists a link \
                                 ID twice.",
                                names.label,
                                i + 1
                            ),
                        )
                        .with_detail(format!(
                            "{} {}: {} {} lists {} {} more than once.",
                            names.parameter_set,
                            i + 1,
                            names.selector,
                            n + 1,
                            names.link_id,
                            l.trim()
                        ))
                        .with_location(loc().with_path(selector_path(*i, n))),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "sadm_tests.rs"]
mod tests;
