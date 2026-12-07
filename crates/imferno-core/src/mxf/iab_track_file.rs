//! ST 2067-201 rules on an IAB Track File beyond its labels
//! ([`crate::mxf::iab_labeling`]): read from the header metadata (RegXML),
//! the index table segments and the keys of the essence packets. The
//! Immersive Audio Bitstream itself is not decoded.
//!
//! - **§5.4** — the Essence Track is a Sound Essence Track whose Edit Rate
//!   is the Sample Rate of the IAB Essence Descriptor.
//! - **§5.5** — the essence is a single element with the IAB element key
//!   (all editions).
//! - **§5.7** (2026: §5.7.1, §5.7.2) — the Index Edit Rate is the Edit
//!   Rate of the Essence Track; (2026) the Stream Offset counts the key and
//!   length of the element.
//! - **§5.9** — one IAB Essence Descriptor; the Reference Image Edit Rate
//!   and Reference Audio Alignment Level should be present.
//! - **§5.10.3** — the items of the IAB Soundfield Label SubDescriptor the
//!   edition recommends; (2026) MCA Content and MCA Use Class values of
//!   ST 377-41:2023.
//!
//! Native-only (same constraint as other `mxf::*` essence modules).

use std::path::Path;

use crate::catalogue::st2067_201::{self, St2067_201Edition};
use crate::diagnostics::rule::{Edition, Rule};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::parse_ul_bytes;
use crate::mxf::partitions::{is_fill_key, EssenceKlv, IndexSummary};
use crate::mxf::sadm_track_file::{rational, same_rate, TrackFileHeader};

/// ST 377-1 Sound Essence Track data definition (`SoundEssenceTrack`).
const SOUND_ESSENCE_TRACK: &str = "urn:smpte:ul:060e2b34.04010101.01030202.02000000";

/// ST 377-41:2023 Table 2: the MCA Content symbols (besides `x-` private
/// tags).
const MCA_CONTENT: &[&str] = &[
    "PRM", "SAP", "HI", "DV", "DX", "MX", "FX", "FFX", "ME", "OP", "MESP", "DME", "NDME", "PNAR",
    "ONAR", "VO", "VI", "CM", "LCM", "MOS", "ADR", "GRP", "WLA", "CRD", "VOC", "FOL", "BG",
];

/// ST 377-41:2023 Table 3: the MCA Use Class symbols.
const MCA_USE_CLASS: &[&str] = &["FCMP", "ICMP", "SMPL", "SING"];

/// ST 377-41:2023 §5.5.2 Table 4: the MCA Use Class values allowed for an
/// MCA Content value. Every Table 2 symbol has a row.
fn use_classes_for(content: &str) -> Option<&'static [&'static str]> {
    Some(match content {
        "PRM" | "SAP" | "MOS" => &["FCMP", "SMPL"],
        "HI" | "DV" => &["FCMP"],
        "CM" => &["FCMP", "SING"],
        "DX" | "MX" | "FX" | "ME" | "OP" | "MESP" | "DME" | "NDME" | "FFX" | "VOC" => {
            &["ICMP", "SMPL"]
        }
        "PNAR" | "ONAR" | "LCM" | "VO" | "VI" => &["SING"],
        "ADR" | "GRP" | "CRD" | "WLA" | "FOL" | "BG" => &["ICMP"],
        _ => return None,
    })
}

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

/// Whether `v` is an MCA Content value of ST 377-41:2023 §5.4.
fn mca_content_ok(v: &str) -> bool {
    MCA_CONTENT.contains(&v)
        || v.strip_prefix("x-")
            .is_some_and(|t| (1..=4).contains(&t.chars().count()))
}

/// The items §5.10.3 says should be present in the IAB Soundfield Label
/// SubDescriptor, in `spec_ed`.
fn recommended_label_items(spec_ed: St2067_201Edition) -> &'static [&'static str] {
    match spec_ed {
        St2067_201Edition::V2019 | St2067_201Edition::V2021 => &[
            "MCAAudioContentKind",
            "MCAAudioElementKind",
            "MCATitle",
            "MCATitleVersion",
        ],
        St2067_201Edition::V2026 => &["MCATitle", "MCATitleVersion", "MCAContent", "MCAUseClass"],
    }
}

/// `at`: the set, index table segment or essence item the finding is about.
fn issue(
    rule: &'static Rule<St2067_201Edition>,
    spec_ed: St2067_201Edition,
    at: Location,
    message: String,
    detail: String,
) -> ValidationIssue {
    ValidationIssue::from_rule(rule, spec_ed, message)
        .with_detail(detail)
        .with_location(at)
}

/// §5.4, §5.9 and §5.10.3 on the header metadata `h` of an IAB Track
/// File (read with [`read_header`]).
pub fn check_iab_track_file(
    h: &TrackFileHeader,
    path: &Path,
    spec_ed: St2067_201Edition,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let file = path.display();
    let mut push = |set: String, rule, message, detail| {
        out.push(issue(
            rule,
            spec_ed,
            Location::mxf_set(path, set),
            message,
            detail,
        ))
    };

    // §5.9: a single IAB Essence Descriptor for the Essence Track.
    if h.top.name != "IABEssenceDescriptor" {
        push(
            h.top.set(),
            &st2067_201::DescriptorNotSingle,
            "The IAB essence of this track file is not described by one IAB descriptor.".into(),
            format!(
                "MXF {file}: the top-level File Package references a {}, not a single \
                 IABEssenceDescriptor (ST 2067-201 §5.9).",
                h.top.name
            ),
        );
    }
    let d = &h.descriptor;
    if d.name != "IABEssenceDescriptor" {
        return out;
    }

    // §5.4: a Sound Essence Track whose Edit Rate is the Sample Rate.
    if let Some(dd) = h.data_definition.as_deref() {
        if !(same_ul(dd, SOUND_ESSENCE_TRACK) || dd == "SoundEssenceTrack") {
            push(
                h.segment_set.clone().unwrap_or_else(|| "Sequence".into()),
                &st2067_201::EssenceTrackNotSound,
                "The essence track of this IAB track file is not a sound track.".into(),
                format!(
                    "MXF {file}: the Sequence of the Essence Track has DataDefinition `{dd}`, \
                     not the Sound Essence Track label {SOUND_ESSENCE_TRACK} (ST 2067-201 §5.4)."
                ),
            );
        }
    }
    if let (Some(t), Some(s)) = (h.edit_rate.as_deref(), d.value("SampleRate")) {
        if let (Some(tr), Some(sr)) = (rational(t), rational(s)) {
            if !same_rate(tr, sr) {
                push(
                    h.track_set
                        .clone()
                        .unwrap_or_else(|| "TimelineTrack".into()),
                    &st2067_201::EssenceTrackEditRateNotSampleRate,
                    format!(
                        "The essence track of this IAB track file runs at {t}, but its descriptor's sample rate is {s}."
                    ),
                    format!(
                        "MXF {file}: Essence Track EditRate {t}, IABEssenceDescriptor SampleRate \
                         {s}; ST 2067-201 §5.4 requires them to be equal."
                    ),
                );
            }
        }
    }

    // §5.9: the Reference Image Edit Rate and the Reference Audio Alignment
    // Level should be present.
    let missing: Vec<&str> = ["ReferenceImageEditRate", "ReferenceAudioAlignmentLevel"]
        .into_iter()
        .filter(|i| d.child(i).is_none())
        .collect();
    if !missing.is_empty() {
        push(
            d.set(),
            &st2067_201::ReferenceItemMissing,
            format!(
                "The IAB descriptor of this track file has no {}.",
                missing.join(" or ")
            ),
            format!(
                "MXF {file}: IABEssenceDescriptor without {}; ST 2067-201 §5.9: these items \
                 should be present.",
                missing.join(", ")
            ),
        );
    }

    // §5.10.3: the items of the IAB Soundfield Label SubDescriptor.
    for label in d.subs_named("IABSoundfieldLabelSubDescriptor") {
        let missing: Vec<&str> = recommended_label_items(spec_ed)
            .iter()
            .copied()
            .filter(|i| label.child(i).is_none())
            .collect();
        if !missing.is_empty() {
            push(
                label.set(),
                &st2067_201::SoundfieldLabelItemMissing,
                format!(
                    "The IAB soundfield label of this track file has no {}.",
                    missing.join(", ")
                ),
                format!(
                    "MXF {file}: IABSoundfieldLabelSubDescriptor without {}; ST 2067-201:{} \
                     §5.10.3: these items should be present.",
                    missing.join(", "),
                    spec_ed.label()
                ),
            );
        }
        if spec_ed != St2067_201Edition::V2026 {
            continue;
        }
        if let Some(v) = label.value("MCAContent").filter(|v| !mca_content_ok(v)) {
            push(
                label.set(),
                &st2067_201::MCAContentInvalid,
                format!("The IAB soundfield label's MCAContent \"{v}\" is not an ST 377-41 value."),
                format!(
                    "MXF {file}: IABSoundfieldLabelSubDescriptor MCAContent = \"{v}\"; ST \
                     2067-201:2026 §5.10.3 requires a value of ST 377-41:2023 §5.4 (Table 2, \
                     or x- with a tag of 1 to 4 characters)."
                ),
            );
        }
        if let Some(v) = label
            .value("MCAUseClass")
            .filter(|v| !MCA_USE_CLASS.contains(v))
        {
            push(
                label.set(),
                &st2067_201::MCAUseClassInvalid,
                format!(
                    "The IAB soundfield label's MCAUseClass \"{v}\" is not an ST 377-41 value."
                ),
                format!(
                    "MXF {file}: IABSoundfieldLabelSubDescriptor MCAUseClass = \"{v}\"; ST \
                     2067-201:2026 §5.10.3 requires a value of ST 377-41:2023 §5.5 Table 3 \
                     (FCMP, ICMP, SMPL, SING)."
                ),
            );
        }
        // ST 377-41:2023 §5.5.2: the use class goes with the content as
        // Table 4 says. A private (x-) content has no row: not checked.
        if let (Some(content), Some(class)) =
            (label.value("MCAContent"), label.value("MCAUseClass"))
        {
            if let Some(allowed) = use_classes_for(content) {
                if MCA_USE_CLASS.contains(&class) && !allowed.contains(&class) {
                    push(
                        label.set(),
                        &st2067_201::MCAUseClassNotForContent,
                        format!(
                            "The IAB soundfield label pairs MCAContent \"{content}\" with MCAUseClass \"{class}\", which ST 377-41 does not allow."
                        ),
                        format!(
                            "MXF {file}: IABSoundfieldLabelSubDescriptor MCAContent = \"{content}\", \
                             MCAUseClass = \"{class}\"; ST 2067-201:2026 §5.10.3 requires MCA Use \
                             Class to be set according to ST 377-41:2023 §5.5, whose Table 4 allows \
                             only {} for {content}.",
                            allowed.join(" or ")
                        ),
                    );
                }
            }
        }
    }
    out
}

/// Whether `key` is the IAB essence element key of §5.5,
/// `060E2B34.01020101.0D010301.16cc0Dnn`, ignoring the version byte.
fn is_iab_element_key(key: &[u8; 16]) -> bool {
    key[..7] == [0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01]
        && key[8..13] == [0x0d, 0x01, 0x03, 0x01, 0x16]
        && key[14] == 0x0d
}

pub(crate) fn hex_ul(key: &[u8; 16]) -> String {
    let h: String = key.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "urn:smpte:ul:{}.{}.{}.{}",
        &h[..8],
        &h[8..16],
        &h[16..24],
        &h[24..]
    )
}

/// §5.5 and §5.7 on the essence and index of an IAB Track File:
/// `edit_rate` is the Edit Rate of its Essence Track, `index` what its
/// index table segments say, `klvs` the KLV packets of its essence
/// partitions (`None` when they could not be read: not checked) and
/// `starts` where its IA frames start in the IAB element
/// ([`crate::mxf::iab_bitstream::IabFrames::starts`]; empty when they
/// were not read: then only edit unit 0 is compared for §5.7.2).
pub fn check_iab_essence(
    edit_rate: Option<&str>,
    index: Option<&IndexSummary>,
    klvs: Option<&[EssenceKlv]>,
    starts: &[u64],
    path: &Path,
    spec_ed: St2067_201Edition,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let file = path.display();
    if let Some(klvs) = klvs {
        let elements: Vec<&EssenceKlv> = klvs.iter().filter(|k| !is_fill_key(&k.key)).collect();
        // An encrypted triplet (ST 429-6) is the element its Source Key
        // names. One whose Source Key cannot be read cannot be told apart:
        // then the elements are not checked.
        let unknown = elements.iter().any(|k| k.element_key().is_none());
        let is_iab = |k: &EssenceKlv| k.element_key().is_some_and(is_iab_element_key);
        let other: Vec<String> = elements
            .iter()
            .filter(|k| !is_iab(k))
            .map(|k| hex_ul(k.element_key().unwrap_or(&k.key)))
            .collect();
        let iab: Vec<&EssenceKlv> = elements.iter().copied().filter(|k| is_iab(k)).collect();
        // One clip-wrapped element (ST 379-2 §8.4.2: a single KLV), in
        // every edition: 2026 §5.5 keeps the single Sound Element, and the
        // "in each Partition" of §5.7.2 is about where Stream Offsets are
        // counted from (ST 377-1 §11.1.4), not a second element.
        if !unknown && (!other.is_empty() || iab.len() != 1) {
            let n = iab.len();
            // The first element that is not an IAB element, else the
            // second IAB element, else the first element.
            let at = elements
                .iter()
                .find(|k| !is_iab(k))
                .or(iab.get(1))
                .or(elements.first())
                .map(|k| k.value_at.saturating_sub(k.kl));
            let mut location = Location::new().with_file(path.to_path_buf());
            location.offset = at;
            out.push(issue(
                &st2067_201::EssenceElementInvalid,
                spec_ed,
                location,
                format!(
                    "The essence of this IAB track file is not one IAB element ({n} IAB, {} other).",
                    other.len()
                ),
                format!(
                    "MXF {file}: {} element(s) in the essence partitions, {n} with the IAB \
                     element key 060e2b34.01020101.0d010301.16cc0dnn{}; ST 2067-201:{} §5.5 \
                     requires a single Sound Element with that key.",
                    elements.len(),
                    if other.is_empty() {
                        String::new()
                    } else {
                        format!(", others: {}", other[..other.len().min(3)].join(", "))
                    },
                    spec_ed.label(),
                ),
            ));
        }
    }
    let Some(index) = index else {
        return out;
    };
    if let Some(track) = edit_rate.and_then(rational) {
        let off: Vec<(Option<u64>, String)> = index
            .rates
            .iter()
            .zip(
                index
                    .rate_at
                    .iter()
                    .map(Some)
                    .chain(std::iter::repeat(None)),
            )
            .filter(|((n, d), _)| {
                let ok = u64::try_from(*n)
                    .ok()
                    .zip(u64::try_from(*d).ok())
                    .is_some_and(|r| r.1 > 0 && same_rate(r, track));
                !ok
            })
            .map(|((n, d), at)| (at.copied(), format!("{n}/{d}")))
            .collect();
        if let Some((at, _)) = off.first() {
            let mut location = Location::new().with_file(path.to_path_buf());
            location.offset = *at;
            let off: Vec<String> = off.iter().map(|(_, s)| s.clone()).collect();
            let t = edit_rate.unwrap_or_default();
            out.push(issue(
                &st2067_201::IndexEditRateMismatch,
                spec_ed,
                location,
                format!(
                    "The index of this IAB track file runs at {}, not at the essence track's {t}.",
                    off.join(", ")
                ),
                format!(
                    "MXF {file}: Index Edit Rate {}, Essence Track Edit Rate {t}; ST 2067-201:{} \
                     §{} requires them to be equal.",
                    off.join(", "),
                    spec_ed.label(),
                    if spec_ed == St2067_201Edition::V2026 {
                        "5.7.1"
                    } else {
                        "5.7"
                    }
                ),
            ));
        }
    }
    if st2067_201::IndexStreamOffsetWithoutKL.in_edition(spec_ed) {
        // Not for an encrypted Track File: its index points at encrypted
        // triplets (ST 429-6 §10.3), which do not hold the key and length
        // of the plaintext element, so which Stream Offset §5.7.2 asks for
        // there is not settled.
        let first = klvs
            .and_then(|k| k.first())
            .filter(|k| !k.is_encrypted() && is_iab_element_key(&k.key));
        // Each Index Entry against the start of its frame (edit unit 0
        // starts the element): an entry at the frame start leaves out the
        // key and length. An entry elsewhere is EditUnitNotOneFrame's.
        let fallback: Vec<(i64, u64)>;
        let entries: &[(i64, u64)] = if index.offsets.is_empty() {
            fallback = index.first_offset.map(|o| (0, o)).into_iter().collect();
            &fallback
        } else {
            &index.offsets
        };
        let off = first.and_then(|first| {
            entries.iter().find_map(|&(unit, o)| {
                let k = usize::try_from(unit).ok()?;
                let s = if k == 0 { 0 } else { *starts.get(k)? };
                let want = s.checked_add(first.kl)?;
                (o == s && o != want).then_some((k, o, want))
            })
        });
        if let (Some(first), Some((k, offset, want))) = (first, off) {
            let mut location = Location::new().with_file(path.to_path_buf());
            location.offset = index.first_at;
            let message = if k == 0 {
                format!(
                    "The index of this IAB track file puts the first edit unit at byte {offset}, not after the {}-byte key and length.",
                    first.kl
                )
            } else {
                format!(
                    "The index of this IAB track file puts edit unit {} at byte {offset}, not after the key and length at byte {want}.",
                    k + 1
                )
            };
            out.push(issue(
                &st2067_201::IndexStreamOffsetWithoutKL,
                spec_ed,
                location,
                message,
                format!(
                    "MXF {file}: Stream Offset of edit unit {} (numbered from 1) is {offset}; \
                     its IA frame starts at byte {} of the IAB element, which starts with a \
                     {}-byte key and length that ST 2067-201:2026 §5.7.2 counts in the Stream \
                     Offset, so {want}. The first edit unit that breaks it is named.",
                    k + 1,
                    want - first.kl,
                    first.kl
                ),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const E19: St2067_201Edition = St2067_201Edition::V2019;
    const E26: St2067_201Edition = St2067_201Edition::V2026;

    fn regxml(descriptor: &str, items: &str, label: &str, data_def: &str) -> String {
        format!(
            r#"<r1:Preface><r2:ContentStorageObject><r1:ContentStorage><r2:Packages>
          <r1:SourcePackage><r2:PackageTracks><r1:TimelineTrack><r2:TrackID>2</r2:TrackID>
            <r2:EditRate>24/1</r2:EditRate><r2:TrackSegment><r1:Sequence>
            <r2:ComponentDataDefinition>{data_def}</r2:ComponentDataDefinition></r1:Sequence>
            </r2:TrackSegment></r1:TimelineTrack></r2:PackageTracks>
          <r2:EssenceDescription><r1:{descriptor}>
            <r2:LinkedTrackID>2</r2:LinkedTrackID>{items}
            <r2:SubDescriptors><r1:IABSoundfieldLabelSubDescriptor>{label}</r1:IABSoundfieldLabelSubDescriptor></r2:SubDescriptors>
          </r1:{descriptor}></r2:EssenceDescription></r1:SourcePackage>
        </r2:Packages></r1:ContentStorage></r2:ContentStorageObject></r1:Preface>"#
        )
    }

    const ITEMS: &str = "<r2:SampleRate>24/1</r2:SampleRate>\
        <r2:ReferenceImageEditRate>24/1</r2:ReferenceImageEditRate>\
        <r2:ReferenceAudioAlignmentLevel>-20</r2:ReferenceAudioAlignmentLevel>";
    const LABEL_2019: &str = "<r2:MCAAudioContentKind>PRM</r2:MCAAudioContentKind>\
        <r2:MCAAudioElementKind>FCMP</r2:MCAAudioElementKind>\
        <r2:MCATitle>T</r2:MCATitle><r2:MCATitleVersion>V</r2:MCATitleVersion>";
    const LABEL_2026: &str =
        "<r2:MCATitle>T</r2:MCATitle><r2:MCATitleVersion>V</r2:MCATitleVersion>\
        <r2:MCAContent>PRM</r2:MCAContent><r2:MCAUseClass>FCMP</r2:MCAUseClass>";

    fn names(issues: &[ValidationIssue]) -> Vec<&str> {
        issues
            .iter()
            .map(|i| i.code.rsplit('/').next().unwrap())
            .collect()
    }

    fn check(xml: &str, ed: St2067_201Edition) -> Vec<ValidationIssue> {
        let h = crate::mxf::sadm_track_file::read_header(xml).unwrap();
        check_iab_track_file(&h, Path::new("/iab.mxf"), ed)
    }

    #[test]
    fn a_conformant_header_passes() {
        let x = regxml(
            "IABEssenceDescriptor",
            ITEMS,
            LABEL_2019,
            SOUND_ESSENCE_TRACK,
        );
        assert!(check(&x, E19).is_empty());
        let x = regxml(
            "IABEssenceDescriptor",
            ITEMS,
            LABEL_2026,
            SOUND_ESSENCE_TRACK,
        );
        assert!(check(&x, E26).is_empty());
    }

    #[test]
    fn track_kind_and_rate_are_checked() {
        let data = "urn:smpte:ul:060e2b34.04010101.01030202.03000000";
        let x = regxml("IABEssenceDescriptor", ITEMS, LABEL_2019, data);
        let found = check(&x, E19);
        assert_eq!(names(&found), ["EssenceTrackNotSound"]);
        assert!(found[0].code.starts_with("ST2067-201:2019:5.4/"));
        let items = ITEMS.replace("<r2:SampleRate>24/1", "<r2:SampleRate>48/1");
        let x = regxml(
            "IABEssenceDescriptor",
            &items,
            LABEL_2019,
            SOUND_ESSENCE_TRACK,
        );
        assert_eq!(
            names(&check(&x, E19)),
            ["EssenceTrackEditRateNotSampleRate"]
        );
    }

    #[test]
    fn recommended_items_follow_the_edition() {
        let items = "<r2:SampleRate>24/1</r2:SampleRate>";
        let x = regxml(
            "IABEssenceDescriptor",
            items,
            LABEL_2019,
            SOUND_ESSENCE_TRACK,
        );
        let found = check(&x, E26);
        assert_eq!(
            names(&found),
            ["ReferenceItemMissing", "SoundfieldLabelItemMissing"]
        );
        assert!(found
            .iter()
            .all(|i| i.severity == crate::diagnostics::Severity::Warning));
        // The 2026 label lacks the 2019 items.
        let x = regxml(
            "IABEssenceDescriptor",
            ITEMS,
            LABEL_2026,
            SOUND_ESSENCE_TRACK,
        );
        assert_eq!(names(&check(&x, E19)), ["SoundfieldLabelItemMissing"]);
    }

    #[test]
    fn mca_content_and_use_class_values_are_checked_in_2026_only() {
        let label = LABEL_2026
            .replace(">PRM<", ">Main<")
            .replace(">FCMP<", ">FULL<");
        let x = regxml("IABEssenceDescriptor", ITEMS, &label, SOUND_ESSENCE_TRACK);
        assert_eq!(
            names(&check(&x, E26)),
            ["MCAContentInvalid", "MCAUseClassInvalid"]
        );
        let private = LABEL_2026.replace(">PRM<", ">x-abcd<");
        let x = regxml("IABEssenceDescriptor", ITEMS, &private, SOUND_ESSENCE_TRACK);
        assert!(check(&x, E26).is_empty());
        let label19 = format!("{LABEL_2019}<r2:MCAContent>Main</r2:MCAContent>");
        let x = regxml("IABEssenceDescriptor", ITEMS, &label19, SOUND_ESSENCE_TRACK);
        assert!(check(&x, E19).is_empty());
    }

    /// ST 377-41:2023 Table 4: the use class goes with the content.
    #[test]
    fn use_class_follows_table_4_of_st_377_41_in_2026_only() {
        let with = |content: &str, class: &str| {
            let label = LABEL_2026
                .replace(">PRM<", &format!(">{content}<"))
                .replace(">FCMP<", &format!(">{class}<"));
            regxml("IABEssenceDescriptor", ITEMS, &label, SOUND_ESSENCE_TRACK)
        };
        let codes =
            |x: &str, ed| -> Vec<String> { check(x, ed).into_iter().map(|i| i.code).collect() };
        for (content, class) in [
            ("PRM", "ICMP"),
            ("DX", "FCMP"),
            ("PNAR", "SMPL"),
            ("BG", "SMPL"),
            ("HI", "SMPL"),
        ] {
            assert_eq!(
                codes(&with(content, class), E26),
                ["ST2067-201:2026:5.10.3/MCAUseClassNotForContent"],
                "{content} {class}"
            );
        }
        for (content, class) in [
            ("PRM", "SMPL"),
            ("DX", "ICMP"),
            ("CM", "SING"),
            ("MOS", "SMPL"),
            ("FOL", "ICMP"),
        ] {
            assert!(
                codes(&with(content, class), E26).is_empty(),
                "{content} {class}"
            );
        }
        // No Table 4 row for a private content; an unknown use class is
        // MCAUseClassInvalid only.
        assert!(codes(&with("x-ab", "ICMP"), E26).is_empty());
        assert_eq!(
            codes(&with("PRM", "FULL"), E26),
            ["ST2067-201:2026:5.10.3/MCAUseClassInvalid"]
        );
        for ed in [E19, St2067_201Edition::V2021] {
            assert!(codes(&with("PRM", "ICMP"), ed)
                .iter()
                .all(|c| !c.ends_with("/MCAUseClassNotForContent")));
        }
    }

    #[test]
    fn a_multiple_descriptor_is_not_a_single_iab_descriptor() {
        let x = regxml("MultipleDescriptor", ITEMS, LABEL_2019, SOUND_ESSENCE_TRACK).replace(
            "<r1:SourcePackage>",
            "<r1:SourcePackage><r2:X>IABEssenceDescriptor</r2:X>",
        );
        assert_eq!(names(&check(&x, E19)), ["DescriptorNotSingle"]);
    }

    fn klv(key: [u8; 16], kl: u64) -> EssenceKlv {
        in_partition(key, kl, 0)
    }

    fn in_partition(key: [u8; 16], kl: u64, partition: u64) -> EssenceKlv {
        EssenceKlv {
            partition,
            key,
            value_at: kl,
            kl,
            len: 100,
            source_key: None,
        }
    }

    /// An encrypted triplet (ST 429-6) carrying an element of `source`
    /// (`None`: a Source Key that cannot be read).
    fn encrypted(source: Option<[u8; 16]>, kl: u64) -> EssenceKlv {
        EssenceKlv {
            source_key: source,
            ..klv(TRIPLET, kl)
        }
    }

    const TRIPLET: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x02, 0x04, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x7e, 0x01,
        0x00,
    ];

    const IAB: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x05, 0x0d, 0x01, 0x03, 0x01, 0x16, 0x01, 0x0d,
        0x01,
    ];
    const PCM: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x16, 0x01, 0x01,
        0x01,
    ];

    fn essence(
        klvs: &[EssenceKlv],
        index: &IndexSummary,
        ed: St2067_201Edition,
    ) -> Vec<ValidationIssue> {
        check_iab_essence(
            Some("24/1"),
            Some(index),
            Some(klvs),
            &[],
            Path::new("/iab.mxf"),
            ed,
        )
    }

    #[test]
    fn the_essence_is_one_iab_element() {
        let index = IndexSummary {
            rates: vec![(24, 1)],
            first_offset: Some(20),
            ..Default::default()
        };
        assert!(essence(&[klv(IAB, 20)], &index, E26).is_empty());
        assert_eq!(
            names(&essence(&[klv(PCM, 20)], &index, E19)),
            ["EssenceElementInvalid"]
        );
        assert_eq!(
            names(&essence(&[klv(IAB, 20), klv(IAB, 20)], &index, E19)),
            ["EssenceElementInvalid"]
        );
        assert_eq!(names(&essence(&[], &index, E26)), ["EssenceElementInvalid"]);
        assert!(check_iab_essence(Some("24/1"), None, None, &[], Path::new("/a"), E19).is_empty());
    }

    #[test]
    fn one_iab_element_in_the_file_in_every_edition() {
        let index = IndexSummary {
            rates: vec![(24, 1)],
            first_offset: Some(20),
            ..Default::default()
        };
        // One element in each of several partitions is more than one
        // Sound Element (§5.5), 2026 included: its §5.7.2 says where
        // Stream Offsets count from, not that each partition may hold one.
        let split = [in_partition(IAB, 20, 100), in_partition(IAB, 20, 900)];
        let three = [
            in_partition(IAB, 20, 100),
            in_partition(IAB, 20, 900),
            in_partition(IAB, 20, 1700),
        ];
        let fill = [
            0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x02, 0x03, 0x01, 0x02, 0x10, 0x01, 0x00,
            0x00, 0x00,
        ];
        let with_fill = [
            in_partition(IAB, 20, 100),
            in_partition(fill, 20, 100),
            in_partition(IAB, 20, 900),
        ];
        let twice = [in_partition(IAB, 20, 100), in_partition(IAB, 20, 100)];
        let foreign = [in_partition(IAB, 20, 100), in_partition(PCM, 20, 900)];
        for ed in [E19, St2067_201Edition::V2021, E26] {
            for klvs in [&split[..], &three, &with_fill, &twice, &foreign] {
                assert_eq!(
                    names(&essence(klvs, &index, ed)),
                    ["EssenceElementInvalid"],
                    "{ed:?}"
                );
            }
            // A fill item next to the one element is not a second one.
            let one_with_fill = [in_partition(IAB, 20, 100), in_partition(fill, 20, 100)];
            assert!(essence(&one_with_fill, &index, ed).is_empty(), "{ed:?}");
        }
        // The finding points at the key of the second IAB element.
        let second = EssenceKlv {
            value_at: 920,
            ..in_partition(IAB, 20, 900)
        };
        let found = essence(&[in_partition(IAB, 20, 100), second], &index, E26);
        assert_eq!(found[0].location.offset, Some(900));
    }

    /// ST 429-6: an encrypted IAB element is an encrypted triplet whose
    /// Source Key is the IAB element key; it is the one IAB element.
    #[test]
    fn an_encrypted_triplet_is_the_element_its_source_key_names() {
        let index = IndexSummary {
            rates: vec![(24, 1)],
            first_offset: Some(20),
            ..Default::default()
        };
        for ed in [E19, St2067_201Edition::V2021, E26] {
            assert!(
                essence(&[encrypted(Some(IAB), 20)], &index, ed).is_empty(),
                "{ed:?}"
            );
            // A triplet of another element is not an IAB element.
            let found = essence(&[encrypted(Some(PCM), 20)], &index, ed);
            assert_eq!(names(&found), ["EssenceElementInvalid"], "{ed:?}");
            assert!(found[0]
                .detail
                .as_deref()
                .is_some_and(|d| d.contains("060e2b34.01020101.0d010301.16010101")));
            assert_eq!(
                names(&essence(
                    &[encrypted(Some(IAB), 20), encrypted(Some(IAB), 20)],
                    &index,
                    E19
                )),
                ["EssenceElementInvalid"]
            );
            // A Source Key that cannot be read: not told apart, not
            // checked.
            assert!(essence(&[encrypted(None, 20)], &index, ed).is_empty());
        }
    }

    /// ST 429-6 §10.3: the index of an encrypted Track File points at the
    /// triplets, so the 2026 Stream Offset rule is not checked there.
    #[test]
    fn the_stream_offset_is_not_checked_on_encrypted_essence() {
        let index = IndexSummary {
            rates: vec![(24, 1)],
            first_offset: Some(0),
            ..Default::default()
        };
        assert_eq!(
            names(&essence(&[klv(IAB, 20)], &index, E26)),
            ["IndexStreamOffsetWithoutKL"]
        );
        assert!(essence(&[encrypted(Some(IAB), 20)], &index, E26).is_empty());
    }

    /// 2026 §5.7.2 on the later edit units: each at its frame's start
    /// plus the key and length.
    #[test]
    fn every_index_entry_counts_the_key_and_length() {
        let starts = [0u64, 100, 250, 400];
        let check = |offsets: &[u64], ed| {
            let index = IndexSummary {
                rates: vec![(24, 1)],
                first_offset: offsets.first().copied(),
                offsets: offsets
                    .iter()
                    .enumerate()
                    .map(|(i, o)| (i as i64, *o))
                    .collect(),
                ..Default::default()
            };
            check_iab_essence(
                Some("24/1"),
                Some(&index),
                Some(&[klv(IAB, 20)]),
                &starts,
                Path::new("/iab.mxf"),
                ed,
            )
        };
        assert!(check(&[20, 120, 270, 420], E26).is_empty());
        let found = check(&[20, 120, 250, 420], E26);
        assert_eq!(
            found.iter().map(|i| i.code.as_str()).collect::<Vec<_>>(),
            ["ST2067-201:2026:5.7.2/IndexStreamOffsetWithoutKL"]
        );
        assert!(found[0]
            .message
            .contains("edit unit 3 at byte 250, not after the key and length at byte 270"));
        // An entry inside its frame is not this rule's: EditUnitNotOneFrame
        // reports it.
        assert!(check(&[20, 120, 273, 420], E26).is_empty());
        // Edit unit 0 is named as before.
        let found = check(&[0, 100, 250, 400], E26);
        assert!(found[0].message.contains("first edit unit at byte 0"));
        // An entry past the frames read is not compared; 2019 has no rule.
        assert!(check(&[20, 120, 270, 420, 9], E26).is_empty());
        assert!(check(&[0, 100, 250, 400], E19).is_empty());
    }

    #[test]
    fn index_rate_and_stream_offset() {
        let index = IndexSummary {
            rates: vec![(48000, 1)],
            first_offset: Some(0),
            ..Default::default()
        };
        assert_eq!(
            names(&essence(&[klv(IAB, 20)], &index, E19)),
            ["IndexEditRateMismatch"]
        );
        assert_eq!(
            names(&essence(&[klv(IAB, 20)], &index, E26)),
            ["IndexEditRateMismatch", "IndexStreamOffsetWithoutKL"]
        );
    }
}
