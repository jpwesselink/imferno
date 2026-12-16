//! ST 2067-2 §5.3 audio essence rules, evaluated against the RegXML
//! produced by `mxf::metadata::parse_mxf_to_regxml`.
//!
//! Covers the MXF audio descriptor + its MCA (Multi-Channel Audio)
//! sub-descriptors per ST 2067-2 §5.3:
//!
//! - **§5.3.4.1** — sound essence MUST use a Wave Audio Essence
//!   Descriptor (`WAVEPCMDescriptor` or its subclass `AES3PCMDescriptor`).
//! - **§5.3.2.2** — `AudioSampleRate` ∈ {48 000, 96 000} Hz.
//! - **§5.3.2.3** — `QuantizationBits` = 24.
//! - **§5.3.6.2** — number of `AudioChannelLabelSubDescriptor`s equals
//!   the descriptor's `ChannelCount`.
//! - **§5.3.6.3** — exactly one `SoundfieldGroupLabelSubDescriptor`.
//!
//! The RegXML format is regular enough (machine-emitted by
//! `regxmllib-rs`) that targeted substring scans are sufficient and
//! avoid pulling another XML parser into the dependency graph. If the
//! emitter format changes meaningfully we'll switch to event-based
//! parsing via `quick_xml`.
//!
//! Native-only — same constraint as the rest of `mxf::essence` /
//! `mxf::metadata` (browser callers don't see MXF binaries).

use std::path::Path;

use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::catalogue::st377_4::{self, St377_4Edition};
use crate::diagnostics::{Location, ValidationIssue};

/// Walk a RegXML document for the WAVEPCMDescriptor and apply the
/// audio MCA rules. Returns a list of `ValidationIssue`s the caller
/// can fold into the unified `ValidationReport`.
///
/// `regxml` is the output of `mxf::metadata::parse_mxf_to_regxml`;
/// `path` is the source MXF file path used for `Location` attribution
/// and human-readable messages. When no audio descriptor is present
/// in the RegXML (the file is video or timed-text), this returns an
/// empty Vec — these checks only fire on sound essence.
/// `spec_ed` is the ST 2067-2 edition applied to the track file.
/// `st377_4` is the ST 377-4 edition of the track file (see
/// [`crate::validation::mxf_editions`]).
pub fn check_audio_mca(
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
    st377_4: St377_4Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    // The File Descriptor, for a finding about the sound descriptor.
    let desc = || Location::mxf_set(path, crate::mxf::places::file_descriptor(regxml));
    let labels = mca_labels(regxml);
    // The `n`-th (from 0) label of a kind, else the File Descriptor.
    let nth_label = |kind: McaLabelKind, n: usize| {
        labels
            .iter()
            .filter(|l| l.kind == kind)
            .nth(n)
            .map_or_else(desc, |l| Location::mxf_set(path, l.set()))
    };

    // ST 2067-203:2023 (S-ADM) audio is wrapped as MGA (Multichannel
    // Group Audio) per §6 and carries an `MGASoundEssenceDescriptor`
    // rather than a `WAVEPCMDescriptor`. ST 2067-2 §5.3.4.1's "must be
    // WAVE PCM" pre-dates that addition; when SMPTE introduced SADM/MGA
    // they explicitly opened a parallel audio essence path for IMF.
    // None of the §5.3.* MCA rules below apply to MGA tracks (they have
    // their own descriptor hierarchy + their own subdescriptors —
    // `MGAAudioMetadataSubDescriptor`, `MGASoundfieldGroupLabelSubDescriptor`,
    // and `SADMAudioMetadataSubDescriptor`). Skip the whole §5.3 audio
    // block here so ST 2067-203 packages don't get a false-positive
    // `SoundDescriptorNotWAVEPCM` plus a cascade of channel-count and
    // sample-rate mismatches.
    //
    // ST 2067-203 native validation is tracked separately; this branch
    // only suppresses the WAVE-PCM-specific rules that don't apply.
    //
    // ST 2067-201 (IAB) opens the same kind of parallel audio essence
    // path: IAB tracks carry an `IABEssenceDescriptor` (+
    // `IABSoundfieldLabelSubDescriptor`), not a WAVEPCMDescriptor —
    // confirmed against the real Atmos track in the IAB CompleteIMP
    // corpus fixture. The IAB descriptor has its own rule set in
    // `validation/iab.rs` (ST 2067-201 §5.9); the §5.3 WAVE PCM rules
    // below don't apply to it either. (Spec-conformance audit AUDIT-1.)
    if regxml.contains("MGASoundEssenceDescriptor") {
        return issues;
    }
    if regxml.contains("IABEssenceDescriptor") {
        // ST 2067-201 Annex C: the IAB Soundfield Label SubDescriptor is a
        // subclass of the ST 377-4 MCALabelSubDescriptor and carries "all
        // items in MCALabelSubDescriptor ... except Set Key, Length, and
        // MCA Channel ID" (Table C.1), so the ST 377-4 §6.3 item rules
        // apply to it. The plain MCA labels an IAB file must not carry
        // are reported by `iab_labeling`.
        let iab: Vec<&McaLabel> = labels
            .iter()
            .filter(|l| l.kind == McaLabelKind::IabSoundfield)
            .collect();
        check_st377_4_label_items(&iab, path, st377_4, &mut issues);
        return issues;
    }

    // §5.3.4.1 — sound essence uses a Wave Audio Essence Descriptor
    // (ST 382). The AES3 Audio Essence Descriptor is a subclass of it
    // (ST 382 §7.3), so it is accepted: reading §5.3.4.1 as "only the
    // WAVEPCMDescriptor class" is one of two readings and gets no Error.
    // If we see *any* audio-shaped surface but neither class, that's a
    // structural violation. We detect "audio-shaped" by the presence
    // of an AudioSampleRate element which only appears on sound
    // descriptors per ST 377-2.
    let has_audio_sample_rate = regxml.contains("AudioSampleRate");
    let has_wave_pcm = regxml.contains("WAVEPCMDescriptor") || regxml.contains("AES3PCMDescriptor");
    if has_audio_sample_rate && !has_wave_pcm {
        issues.push(
            ValidationIssue::from_rule(&st2067_2::SoundDescriptorNotWAVEPCM, spec_ed, "This audio track file is not WAVE PCM, which IMF requires.",
            )
.with_detail(format!(
                    "MXF {} carries audio essence but its descriptor is neither a WAVEPCMDescriptor nor its subclass AES3PCMDescriptor — ST 2067-2 §5.3.4.1 requires a Wave Audio Essence Descriptor (ST 382)",
                    path.display()
                ))
            .with_location(desc()),
        );
    }

    // Only run the rest of the checks if there's a sound descriptor.
    if !has_wave_pcm {
        return issues;
    }

    // §5.3.2.2 — AudioSampleRate ∈ {48 000, 96 000}. The RegXML
    // emits sample rates as `num/den` rationals.
    if let Some(rate) = extract_field(regxml, "AudioSampleRate") {
        if !is_acceptable_audio_rate(&rate) {
            issues.push(
                ValidationIssue::from_rule(&st2067_2::AudioSampleRateUnsupported, spec_ed, format!("This audio track file has a sample rate of {rate}; IMF allows 48 kHz or 96 kHz."),
                )
.with_detail(format!(
                        "MXF {} declares AudioSampleRate = {} — ST 2067-2 §5.3.2.2 requires 48000 Hz or 96000 Hz",
                        path.display(),
                        rate
                    ))
                .with_location(desc()),
            );
        }
    }

    // §5.3.2.3 — QuantizationBits = 24.
    if let Some(qb) = extract_field(regxml, "QuantizationBits") {
        if qb.trim() != "24" {
            issues.push(
                ValidationIssue::from_rule(&st2067_2::QuantizationBitsNot24, spec_ed, format!("This audio track file is {qb}-bit; IMF requires 24-bit audio."),
                )
.with_detail(format!(
                        "MXF {} declares QuantizationBits = {} — ST 2067-2 §5.3.2.3 requires 24-bit audio",
                        path.display(),
                        qb
                    ))
                .with_location(desc()),
            );
        }
    }

    // §5.3.4.1 and §5.3.3: the ST 382 items of the descriptor.
    check_wave_descriptor_items(regxml, path, spec_ed, &mut issues);

    // ST 2067-204 (ADM audio) carve-out — AUDIT-8.
    //
    // ST 2067-2 §5.3.6.2/.3 are unconditional for WAVE PCM audio: one
    // `AudioChannelLabelSubDescriptor` per channel plus exactly one
    // `SoundfieldGroupLabelSubDescriptor`. (`ChannelAssignment` is
    // mandatory on every audio file per §5.3.4.2, so its mere presence
    // proves nothing.) The legitimate exception is an ST 2067-204 ADM
    // audio track file: §5.1 identifies ADM essence via the ST 2131
    // ADM audio-labeling framework, and §5.4.1 explicitly prohibits
    // plain AudioChannelLabelSubDescriptors on such files — they carry
    // ADM* MCA sub-descriptors and/or the ST 2131 ADM label in
    // `ChannelAssignment` instead (mirroring the MGA/S-ADM and IAB
    // gates above).
    //
    // Detection, verified against the Fraunhofer SMPTE WG ST 2067-204
    // corpus (whose files carry ChannelAssignment =
    // urn:smpte:ul:060e2b34.0401010d.04020210.05010000 and empty
    // SubDescriptors): ADM sub-descriptor elements present, or the
    // ChannelAssignment UL is the ST 2131 ADM audio-labeling framework
    // label (bytes 9–13, 1-indexed, = 04.02.02.10.05).
    let channel_count =
        extract_field(regxml, "ChannelCount").and_then(|c| c.trim().parse::<u32>().ok());
    let channel_labels = count_elements(regxml, "AudioChannelLabelSubDescriptor");
    let soundfield_count = count_elements(regxml, "SoundfieldGroupLabelSubDescriptor");
    let is_adm_audio = is_adm_audio(regxml);

    if !is_adm_audio {
        // §5.3.6.2 — Mode B: number of AudioChannelLabelSubDescriptors
        // must equal ChannelCount on the WAVEPCMDescriptor.
        if let Some(cc) = channel_count {
            if (channel_labels as u32) != cc {
                issues.push(
                    ValidationIssue::from_rule(&st2067_2::ChannelLabelCountMismatch, spec_ed, format!("This audio track file has {cc} channels but {channel_labels} channel labels."),
                    )
.with_detail(format!(
                            "MXF {} declares ChannelCount = {} but carries {} AudioChannelLabelSubDescriptor(s) — \
                             ST 2067-2 §5.3.6.2 requires one label per channel",
                            path.display(),
                            cc,
                            channel_labels,
                        ))
                    .with_location(desc()),
                );
            }
        }

        // §5.3.6.3 — Mode B: exactly one SoundfieldGroupLabelSubDescriptor.
        if soundfield_count != 1 {
            issues.push(
                ValidationIssue::from_rule(&st2067_2::SoundFieldGroupLabelCount, spec_ed, format!("This audio track file has {soundfield_count} soundfield group labels instead of one."),
                )
.with_detail(format!(
                        "MXF {} carries {} SoundfieldGroupLabelSubDescriptor(s) — ST 2067-2 §5.3.6.3 requires exactly one",
                        path.display(),
                        soundfield_count,
                    ))
                .with_location(nth_label(McaLabelKind::SoundfieldGroup, 1)),
            );
        }

        // §5.3.6.4 — zero or one GroupOfSoundfieldGroupsLabelSubDescriptor.
        let groups = count_elements(regxml, "GroupOfSoundfieldGroupsLabelSubDescriptor");
        if groups > 1 {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::GroupOfSoundfieldGroupsLabelCount,
                    spec_ed,
                    format!(
                        "This audio track file has {groups} group-of-soundfield-groups labels; at most one is allowed."
                    ),
                )
                .with_detail(format!(
                    "MXF {} carries {groups} GroupOfSoundfieldGroupsLabelSubDescriptors",
                    path.display()
                ))
                .with_location(nth_label(McaLabelKind::GroupOfSoundfieldGroups, 1)),
            );
        }

        // §5.3.6.2 — each channel label names one channel (MCA Channel ID,
        // absent = 1 per Table 7) and no two labels name the same channel.
        let ids: Vec<(Option<u64>, &McaLabel)> = labels
            .iter()
            .filter(|l| l.kind == McaLabelKind::AudioChannel)
            .map(|l| {
                let id = match l.field("MCAChannelID") {
                    Some(v) => v.trim().parse::<u64>().ok(),
                    None => Some(1),
                };
                (id, l)
            })
            .collect();
        let mut seen: Vec<u64> = Vec::new();
        let mut problems: Vec<String> = Vec::new();
        let mut first: Option<&McaLabel> = None;
        for (id, label) in ids.iter().filter_map(|(id, l)| Some((id.as_ref()?, *l))) {
            if problems.is_empty() {
                first = Some(label);
            }
            if *id == 0 || channel_count.is_some_and(|cc| *id > u64::from(cc)) {
                problems.push(format!("MCAChannelID {id} is not a channel of the file"));
            } else if seen.contains(id) {
                problems.push(format!("channel {id} has more than one label"));
            } else {
                seen.push(*id);
            }
        }
        if !problems.is_empty() {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::MCAChannelIDConflict,
                    spec_ed,
                    "The channel labels of this audio track file do not name each channel once.",
                )
                .with_detail(format!("MXF {}: {}", path.display(), problems.join("; ")))
                .with_location(first.map_or_else(desc, |l| Location::mxf_set(path, l.set()))),
            );
        }
    }

    // ST 377-4 §6.3 item rules (MCALinkID present and unique, MCA Tag
    // Symbol syntax) on every AudioChannel, SoundfieldGroup and
    // GroupOfSoundfieldGroups label set, each read on its own.
    //
    // Skip for ADM (ST 2067-204) tracks — §5.4.1 prohibits the plain
    // MCA sub-descriptors these linking rules apply to.
    let plain: Vec<&McaLabel> = labels
        .iter()
        .filter(|l| l.kind != McaLabelKind::IabSoundfield)
        .collect();
    if !is_adm_audio {
        check_st377_4_label_items(&plain, path, st377_4, &mut issues);
    }

    // ST 2067-2 §5.3.6.5 Table 7 — SoundfieldGroupLinkID "Shall be
    // present" on every AudioChannelLabelSubDescriptor (see §5.3.6.3:
    // all channel labels reference the single SoundfieldGroup).
    // Counted like MCALinkID above; a deficit means at least one
    // channel label omits it. Skipped for ADM (ST 2067-204) tracks.
    let sf_link_count = count_elements(regxml, "SoundfieldGroupLinkID");
    if !is_adm_audio && sf_link_count < channel_labels {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::SoundfieldGroupLinkIDMissing,
                spec_ed,
                "Some channel labels of this audio track file do not name their soundfield group.",
            )
            .with_detail(format!(
                "MXF {} carries {} SoundfieldGroupLinkID(s) across {} \
                     AudioChannelLabelSubDescriptor(s) — every channel label shall carry a \
                     SoundfieldGroupLinkID per ST 2067-2 §5.3.6.5 Table 7.",
                path.display(),
                sf_link_count,
                channel_labels,
            ))
            .with_location(
                labels
                    .iter()
                    .find(|l| {
                        l.kind == McaLabelKind::AudioChannel
                            && l.field("SoundfieldGroupLinkID").is_none()
                    })
                    .map_or_else(desc, |l| Location::mxf_set(path, l.set())),
            ),
        );
    }

    // ST 377-4 §6.4.1 — each AudioChannelLabelSubDescriptor's
    // SoundfieldGroupLinkID shall be the MCA Link ID of the
    // SoundfieldGroupLabelSubDescriptor the channel belongs to; and
    // (2012 §5.1.2, 2021 §5.1.2.1) every SoundfieldGroupLabelSubDescriptor
    // shall be referenced by one or more AudioChannelLabelSubDescriptors.
    // The group's MCALinkID is read from its own set: ST 377-1 fixes no
    // order of the SubDescriptors array, and asdcplib / DaVinci write the
    // channels first. Skipped for ADM (ST 2067-204) tracks.
    if !is_adm_audio {
        let group_links: Vec<String> = plain
            .iter()
            .filter(|l| l.kind == McaLabelKind::SoundfieldGroup)
            .filter_map(|l| l.field("MCALinkID"))
            .collect();
        let channel_links: Vec<(String, &McaLabel)> = plain
            .iter()
            .filter(|l| l.kind == McaLabelKind::AudioChannel)
            .filter_map(|l| l.field("SoundfieldGroupLinkID").map(|v| (v, *l)))
            .collect();
        for (link, channel) in &channel_links {
            if !group_links.contains(link) {
                let groups = if group_links.is_empty() {
                    "no SoundfieldGroupLabelSubDescriptor in the file carries an MCALinkID"
                        .to_string()
                } else {
                    format!(
                        "the SoundfieldGroup MCALinkID(s) are {}",
                        group_links
                            .iter()
                            .map(|g| format!("'{g}'"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                issues.push(
                    ValidationIssue::from_rule(
                        &st377_4::SoundfieldGroupLinkIDMismatch,
                        st377_4, "A channel label of this audio track file points to the wrong soundfield group.",
                    )
.with_detail(format!(
                            "MXF {} carries {} with SoundfieldGroupLinkID '{link}', but {groups} \
                             (ST 377-4 §6.4.1).",
                            path.display(),
                            channel.describe(),
                        ))
                    .with_location(Location::mxf_set(path, channel.set())),
                );
            }
        }
        for group in &group_links {
            if !channel_links.iter().any(|(link, _)| link == group) {
                issues.push(
                    ValidationIssue::from_rule(
                        &st377_4::SoundfieldGroupUnreferenced,
                        st377_4, "A soundfield group label of this audio track file is not used by any channel.",
                    )
.with_detail(format!(
                            "MXF {} carries a SoundfieldGroupLabelSubDescriptor with MCALinkID \
                             '{group}' that no AudioChannelLabelSubDescriptor references — ST \
                             377-4 requires each SoundfieldGroupLabelSubDescriptor to be \
                             referenced by one or more AudioChannelLabelSubDescriptors.",
                            path.display(),
                        ))
                    .with_location(
                        plain
                            .iter()
                            .find(|l| {
                                l.kind == McaLabelKind::SoundfieldGroup
                                    && l.field("MCALinkID").as_ref() == Some(group)
                            })
                            .map_or_else(desc, |l| Location::mxf_set(path, l.set())),
                    ),
                );
            }
        }
    }

    // ST 2067-2 §5.3.6.5 Table 7 — MCAChannelID "Shall be present
    // unless the channel ID of the associated audio channel is equal
    // to 1, in which case the item may be omitted". So channels
    // 2..ChannelCount must each be identified by an MCAChannelID;
    // channel 1 is exempt (AUDIT-9 fixed the channel-1 false
    // positive). ADM (ST 2067-204) tracks skip — §5.4.1 prohibits
    // per-channel AudioChannelLabelSubDescriptors.
    // MCAChannelID is read by its decoded value (UInt32); its encoded
    // size is not checked because ST 377-4 Table 3 and the register
    // disagree on it. Open SMPTE issue:
    // https://github.com/SMPTE/ST377-4-Revision-and-ST377-41/issues/8
    // ST 2067-2:2013 Table 7 has no presence requirement ("if absent, a
    // value of 1 shall be assumed"), so the check runs only for editions
    // whose table contains the rule.
    if !is_adm_audio && st2067_2::MCAChannelIDMissing.in_edition(spec_ed) {
        if let Some(cc) = channel_count {
            let channel_ids: std::collections::HashSet<u32> =
                extract_all_fields(regxml, "MCAChannelID")
                    .into_iter()
                    .filter_map(|s| s.trim().parse::<u32>().ok())
                    .collect();
            for expected in 2..=cc {
                if !channel_ids.contains(&expected) {
                    issues.push(
                        ValidationIssue::from_rule(
                            &st2067_2::MCAChannelIDMissing,
                            spec_ed, format!("No channel label of this audio track file has MCAChannelID {expected}."),
                        )
.with_detail(format!(
                                "MXF {} declares ChannelCount = {} but no \
                                 AudioChannelLabelSubDescriptor carries MCAChannelID = {} — \
                                 channels 2..N shall be identified per ST 2067-2 §5.3.6.5 \
                                 Table 7 (only channel 1 may omit MCAChannelID).",
                                path.display(),
                                cc,
                                expected,
                            ))
                        .with_location(desc()),
                    );
                }
            }
        }
    }

    // ST 2067-2 §5.3.4.2 — "The Channel Assignment item shall be
    // present and shall be equal to the UL specified in Table 5":
    // 060e2b34.0401010d.04020210.04010000 (byte 13 = 04h identifies
    // ST 2067-2 sound channel labeling; AUDIT-10 replaced the loose
    // any-`04020210.*` prefix check that also admitted e.g. the ADM
    // label, byte 13 = 05h). The registry-version byte 8 is tolerated
    // per usual UL-comparison practice. ADM (ST 2067-204) tracks are
    // exempt — they carry the ST 2131 label instead.
    match extract_field(regxml, "ChannelAssignment") {
        None if !is_adm_audio => {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::ChannelAssignmentMissing,
                    spec_ed,
                    "This audio track file has no ChannelAssignment.",
                )
                .with_detail(format!(
                    "MXF {} sound descriptor has no ChannelAssignment — ST 2067-2 \
                         §5.3.4.2 requires the item to be present.",
                    path.display(),
                ))
                .with_location(desc()),
            );
        }
        Some(ca) if !is_adm_audio => {
            let ca = ca.trim();
            let table5_ok = parse_ul_bytes(ca).is_some_and(|b| {
                b[0..7] == [0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01]
                    && b[8..16] == [0x04, 0x02, 0x02, 0x10, 0x04, 0x01, 0x00, 0x00]
            });
            if !table5_ok {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::ChannelAssignmentNotMCA,
                        spec_ed, "The ChannelAssignment of this audio track file is not the IMF channel assignment label.",
                    )
.with_detail(format!(
                            "MXF {} declares ChannelAssignment = {ca} — ST 2067-2 §5.3.4.2 \
                             requires the Table 5 channel-assignment label \
                             (060e2b34.0401010d.04020210.04010000, byte 13 = 04h).",
                            path.display(),
                        ))
                    .with_location(desc()),
                );
            }
        }
        _ => {}
    }

    // ST 2067-2 §5.3.3 / ST 382:2007 §10 — audio essence MUST be
    // Wave Clip-Wrapped. The "wrapping" octet sits at byte 15
    // (1-indexed, = index 14 zero-indexed) of the ContainerFormat UL.
    // Confirmed by inspecting regxmllib-rs's audio1.mxf fixture, whose
    // UL `…0d010301.02060200` has 0x02 at index 14 — clip-wrapped.
    // Anything other than 0x02 is non-conformant for IMF audio.
    if let Some(cf) = extract_field(regxml, "ContainerFormat") {
        if let Some(bytes) = parse_ul_bytes(&cf) {
            if bytes[14] != 0x02 {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::AudioNotClipWrapped,
                        spec_ed,
                        "This audio track file is not clip-wrapped, as IMF requires.",
                    )
                    .with_detail(format!(
                        "MXF {} audio ContainerFormat UL byte 15 = 0x{:02x} \
                             — ST 2067-2 §5.3.3 / ST 382 §10 require Clip-Wrapped (0x02). \
                             ContainerFormat = {}",
                        path.display(),
                        bytes[14],
                        cf.trim(),
                    ))
                    .with_location(desc()),
                );
            }
        }
    }

    // ST 2067-2 §5.3 — sound essence SHOULD carry an RFC-5646 spoken
    // language tag (`RFC5646SpokenLanguage`). Most delivery pipelines
    // require it for routing; emitted as Warning so operators can
    // tighten via `RulesConfig` when their pipeline mandates it.
    // ST 2067-204:2026-05 §5.1: an ADM Audio Track File is not held to
    // the MCA labeling of §5.3.6; its labels are those of ST 2131.
    if !is_adm_audio && !regxml.contains(":RFC5646SpokenLanguage") {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::RFC5646SpokenLanguageMissing,
                spec_ed,
                "This audio track file does not state its spoken language.",
            )
            .with_detail(format!(
                "MXF {} sound descriptor is missing RFC5646SpokenLanguage — ST 2067-2 \
                     §5.3 recommends declaring the spoken-language BCP-47 tag.",
                path.display(),
            ))
            .with_location(nth_label(McaLabelKind::SoundfieldGroup, 0)),
        );
    }

    // ST 2067-2 §5.3.6.5 Table 7 (2013, 2016 and 2020 alike): MCA Tag
    // Name "Shall be present" in all three columns; MCA Audio Content
    // Kind, MCA Audio Element Kind, MCA Title and MCA Title Version
    // "Shall be present" in the SoundfieldGroup and GroupOfSoundfieldGroups
    // columns. Each label set is checked on its own items (AUDIT-11 made
    // the SoundfieldGroup items Errors). Not for an ADM Audio Track File,
    // which complies with ST 2067-2:2020 §5.1 and §5.3.2 to §5.3.5 only
    // (ST 2067-204:2026-05 §5.1).
    if !is_adm_audio {
        check_table7_items(&plain, path, spec_ed, &mut issues);
    }

    // §5.3.6.6 Table 8 and Table 3 membership, for the labels of ST
    // 2067-8's own tables. Skipped for ADM (ST 2067-204) tracks.
    if !is_adm_audio {
        check_table8(&plain, path, spec_ed, &mut issues);
    }

    issues
}

/// What ST 2067-2 §6.2.1 and §6.3.2 compare across the Audio Track Files
/// of a Composition, read from one file's header metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AudioEssenceSummary {
    /// AudioSampleRate, reduced (Table 11 "Sampling Rate").
    pub(crate) sample_rate: Option<(u64, u64)>,
    /// QuantizationBits (Table 11 "Quantization").
    pub(crate) quantization_bits: Option<u32>,
    /// The AudioChannel, SoundfieldGroup and GroupOfSoundfieldGroups
    /// labels, by kind and MCA Label Dictionary ID, sorted.
    pub(crate) labels: Vec<(McaLabelKind, Option<String>)>,
}

/// Whether `regxml` is the header metadata of an ST 2067-204 ADM Audio
/// Track File: ADM sub-descriptors, or a ChannelAssignment that is the ST
/// 2131 ADM audio-labeling framework label (bytes 9 to 13 04.02.02.10.05).
pub(crate) fn is_adm_audio(regxml: &str) -> bool {
    let adm_channel_assignment = extract_field(regxml, "ChannelAssignment")
        .as_deref()
        .map(str::trim)
        .and_then(parse_ul_bytes)
        .is_some_and(|b| b[8..13] == [0x04, 0x02, 0x02, 0x10, 0x05]);
    regxml.contains("ADMSoundfieldGroupLabelSubDescriptor")
        || regxml.contains("ADMAudioMetadataSubDescriptor")
        || adm_channel_assignment
}

/// The [`AudioEssenceSummary`] of a WAVE PCM audio track file (Wave or
/// AES3 Audio Essence Descriptor; `None` for
/// any other essence, including IAB and MGA audio).
pub(crate) fn audio_essence_summary(regxml: &str) -> Option<AudioEssenceSummary> {
    if regxml.contains("MGASoundEssenceDescriptor")
        || regxml.contains("IABEssenceDescriptor")
        || !(regxml.contains("WAVEPCMDescriptor") || regxml.contains("AES3PCMDescriptor"))
    {
        return None;
    }
    let sample_rate = extract_field(regxml, "AudioSampleRate").and_then(|r| {
        let (n, d) = r.trim().split_once('/')?;
        let (n, d): (u64, u64) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
        if d == 0 {
            return None;
        }
        let g = gcd(n, d);
        Some((n / g, d / g))
    });
    let quantization_bits =
        extract_field(regxml, "QuantizationBits").and_then(|q| q.trim().parse().ok());
    let mut labels: Vec<(McaLabelKind, Option<String>)> = mca_labels(regxml)
        .into_iter()
        .filter(|l| l.kind != McaLabelKind::IabSoundfield)
        .map(|l| {
            let dict = l.field("MCALabelDictionaryID");
            (l.kind, dict)
        })
        .collect();
    labels.sort();
    Some(AudioEssenceSummary {
        sample_rate,
        quantization_bits,
        labels,
    })
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a.max(1)
    } else {
        gcd(b, a % b)
    }
}

/// ST 2067-2 §6.2.1 and §6.3.2 over the Audio Virtual Tracks
/// (MainAudioSequences) of `cpl`, from the summaries of the track files
/// whose header metadata was read (`files`; track files not in it are not
/// compared).
///
/// - §6.2.1: "Within a given a composition, the audio essence
///   characteristics listed in Table 11 shall remain constant" (Quantization,
///   Sampling Rate).
/// - §6.3.2: "All Audio Essence Track Files referenced by a given Virtual
///   Track shall have identical sets of GroupOfSoundfieldGroups-,
///   SoundfieldGroup- and AudioChannelLabelSubDescriptors instances." Checked
///   as a necessary condition: the labels by kind and MCA Label Dictionary
///   ID shall be the same multiset. MCALinkIDs are per-file UUIDs and are
///   not compared.
pub(crate) fn check_composition_audio(
    cpl: &crate::cpl::CompositionPlaylist,
    files: &std::collections::HashMap<crate::assetmap::ImfUuid, AudioEssenceSummary>,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    use crate::assetmap::ImfUuid;
    let mut issues = Vec::new();
    let loc = || Location::new().with_cpl(cpl.id);
    // The first MainAudioSequence Resource that plays Track File `id`.
    let at_file = |id: &ImfUuid| {
        cpl.segment_list
            .segments
            .iter()
            .flat_map(|s| &s.sequence_list.main_audio_sequences)
            .flat_map(|q| &q.resource_list.resources)
            .find(|r| r.track_file_id.as_ref() == Some(id))
            .map_or_else(loc, |r| loc().with_resource_id(r.id.to_string()))
    };

    // Track files per Audio Virtual Track, in timeline order, each once.
    let mut tracks: Vec<(ImfUuid, Vec<ImfUuid>)> = Vec::new();
    for segment in &cpl.segment_list.segments {
        for seq in &segment.sequence_list.main_audio_sequences {
            let at = match tracks.iter().position(|(t, _)| *t == seq.track_id) {
                Some(i) => i,
                None => {
                    tracks.push((seq.track_id, Vec::new()));
                    tracks.len() - 1
                }
            };
            for r in &seq.resource_list.resources {
                if let Some(id) = r.track_file_id {
                    if files.contains_key(&id) && !tracks[at].1.contains(&id) {
                        tracks[at].1.push(id);
                    }
                }
            }
        }
    }

    // §6.2.1 — one finding per Table 11 characteristic that varies.
    let all: Vec<ImfUuid> = {
        let mut v: Vec<ImfUuid> = Vec::new();
        for id in tracks.iter().flat_map(|(_, f)| f) {
            if !v.contains(id) {
                v.push(*id);
            }
        }
        v
    };
    let rates: Vec<(u64, u64)> = {
        let mut v = Vec::new();
        for r in all.iter().filter_map(|id| files[id].sample_rate) {
            if !v.contains(&r) {
                v.push(r);
            }
        }
        v
    };
    if rates.len() > 1 {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::AudioEssenceNotHomogeneous,
                spec_ed,
                "The audio track files of this CPL have different sample rates.",
            )
            .with_detail(format!(
                "The Audio Track Files of CPL {} have different AudioSampleRates ({}) — \
                     ST 2067-2 §6.2.1 requires the Sampling Rate to remain constant within a \
                     Composition.",
                cpl.id,
                rates
                    .iter()
                    .map(|(n, d)| format!("{n}/{d}"))
                    .collect::<Vec<_>>()
                    .join(", "),
            ))
            // The first Track File of another rate than the first.
            .with_location(
                all.iter()
                    .find(|id| files[*id].sample_rate.is_some_and(|r| r != rates[0]))
                    .map_or_else(loc, at_file),
            ),
        );
    }
    let bits: Vec<u32> = {
        let mut v = Vec::new();
        for b in all.iter().filter_map(|id| files[id].quantization_bits) {
            if !v.contains(&b) {
                v.push(b);
            }
        }
        v
    };
    if bits.len() > 1 {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::AudioEssenceNotHomogeneous,
                spec_ed,
                "The audio track files of this CPL have different bit depths.",
            )
            .with_detail(format!(
                "The Audio Track Files of CPL {} have different QuantizationBits ({}) — \
                     ST 2067-2 §6.2.1 requires the Quantization to remain constant within a \
                     Composition.",
                cpl.id,
                bits.iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", "),
            ))
            .with_location(
                all.iter()
                    .find(|id| files[*id].quantization_bits.is_some_and(|b| b != bits[0]))
                    .map_or_else(loc, at_file),
            ),
        );
    }

    // §6.3.2 — per Audio Virtual Track, against its first track file.
    for (track, ids) in &tracks {
        let Some((first, rest)) = ids.split_first() else {
            continue;
        };
        let reference = label_set_key(&files[first].labels);
        if let Some(other) = rest
            .iter()
            .find(|id| label_set_key(&files[*id].labels) != reference)
        {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::AudioVirtualTrackLabelsDiffer,
                    spec_ed,
                    "The track files of one audio Virtual Track have different channel labels.",
                )
                .with_detail(format!(
                    "Audio Virtual Track {track} references track files {first} and {other} \
                         whose MCA label sub-descriptors differ ({} vs {}) — ST 2067-2 §6.3.2 \
                         requires identical sets of GroupOfSoundfieldGroups, SoundfieldGroup and \
                         AudioChannel label sub-descriptors.",
                    describe_label_set(&files[first].labels),
                    describe_label_set(&files[other].labels),
                ))
                .with_location(at_file(other)),
            );
        }
    }
    issues
}

/// One MCA label as §6.3.2 compares it: a dictionary ID that parses as a
/// UL is compared with its registry-version byte (byte 8) masked, as for
/// ChannelAssignment above, so reels written by tools that register a
/// different UL version still match. Anything else compares raw.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum LabelKey<'a> {
    Ul([u8; 16]),
    Raw(&'a str),
    Missing,
}

/// The label set of one track file, normalised and sorted (the version
/// byte can change the raw sort order) for the §6.3.2 comparison.
fn label_set_key(labels: &[(McaLabelKind, Option<String>)]) -> Vec<(McaLabelKind, LabelKey<'_>)> {
    let mut keys: Vec<_> = labels
        .iter()
        .map(|(kind, id)| {
            let key = match id.as_deref() {
                None => LabelKey::Missing,
                Some(raw) => match parse_ul_bytes(raw) {
                    Some(mut b) => {
                        b[7] = 0;
                        LabelKey::Ul(b)
                    }
                    None => LabelKey::Raw(raw),
                },
            };
            (*kind, key)
        })
        .collect();
    keys.sort();
    keys
}

/// "1 SoundfieldGroup + 2 AudioChannel" style summary for messages.
fn describe_label_set(labels: &[(McaLabelKind, Option<String>)]) -> String {
    let count = |k: McaLabelKind| labels.iter().filter(|(kind, _)| *kind == k).count();
    let parts: Vec<String> = [
        (
            McaLabelKind::GroupOfSoundfieldGroups,
            "GroupOfSoundfieldGroups",
        ),
        (McaLabelKind::SoundfieldGroup, "SoundfieldGroup"),
        (McaLabelKind::AudioChannel, "AudioChannel"),
    ]
    .into_iter()
    .filter(|(k, _)| count(*k) > 0)
    .map(|(k, name)| format!("{} {name}", count(k)))
    .collect();
    if parts.is_empty() {
        "no labels".to_string()
    } else {
        parts.join(" + ")
    }
}

/// ST 377-4 §6.3 item rules on each label set in `labels`: MCALinkID is a
/// required item (Table 3) that shall uniquely identify the instance
/// (§6.3.2), and the MCA Tag Symbol shall be 2 to 8 alphanumeric
/// characters starting with an alpha character (§6.3.3).
fn check_st377_4_label_items(
    labels: &[&McaLabel],
    path: &Path,
    st377_4: St377_4Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let loc = |l: &McaLabel| Location::mxf_set(path, l.set());
    let mut seen: Vec<String> = Vec::new();
    let mut reported: Vec<String> = Vec::new();
    // §6.3 Table 3: the MCA Label Dictionary ID and the MCA Tag Symbol are
    // required on every label (Tables 4 to 6 take them in). The IAB label
    // is ST 2067-201's (MCALabelDictionaryIDMissing, MCATagSymbolMissing
    // there).
    for (item, rule, what) in [
        (
            "MCALabelDictionaryID",
            &st377_4::MCALabelDictionaryIDMissing,
            "Dictionary ID",
        ),
        ("MCATagSymbol", &st377_4::MCATagSymbolMissing, "Tag Symbol"),
    ] {
        let without: Vec<&McaLabel> = labels
            .iter()
            .copied()
            .filter(|l| l.kind != McaLabelKind::IabSoundfield && l.field(item).is_none())
            .collect();
        let Some(first) = without.first() else {
            continue;
        };
        let mut named: Vec<String> = without.iter().take(5).map(|l| l.describe()).collect();
        if without.len() > 5 {
            named.push(format!("and {} more", without.len() - 5));
        }
        let message = if without.len() == 1 {
            format!("An audio label of this track file has no MCA {what}.")
        } else {
            format!(
                "{} audio labels of this track file have no MCA {what}.",
                without.len()
            )
        };
        issues.push(
            ValidationIssue::from_rule(rule, st377_4, message)
                .with_detail(format!(
                    "MXF {} carries {} without an {item}: {}. ST 377-4 §6.3 Table 3 requires \
                     it on every MCA label sub-descriptor.",
                    path.display(),
                    if without.len() == 1 {
                        "one label".to_string()
                    } else {
                        format!("{} labels", without.len())
                    },
                    named.join(", "),
                ))
                .with_location(loc(first)),
        );
    }
    for label in labels {
        match label.field("MCALinkID") {
            None => issues.push(
                ValidationIssue::from_rule(
                    &st377_4::MCALinkIDMissing,
                    st377_4,
                    "An audio channel label of this track file has no MCALinkID.",
                )
                .with_detail(format!(
                    "MXF {} carries {} without an MCALinkID — ST 377-4 §6.3 Table 3 \
                         requires every MCA label sub-descriptor to carry one.",
                    path.display(),
                    label.describe(),
                ))
                .with_location(loc(label)),
            ),
            Some(link) if seen.contains(&link) => {
                if !reported.contains(&link) {
                    issues.push(
                        ValidationIssue::from_rule(
                            &st377_4::MCALinkIDNotUnique,
                            st377_4,
                            "Two audio channel labels of this track file have the same MCALinkID.",
                        )
                        .with_detail(format!(
                            "MXF {} carries more than one MCA label sub-descriptor with \
                                 MCALinkID '{link}' (the second is {}) — ST 377-4 §6.3.2: \
                                 the MCA Link ID shall uniquely identify the label instance.",
                            path.display(),
                            label.describe(),
                        ))
                        .with_location(loc(label)),
                    );
                    reported.push(link);
                }
            }
            Some(link) => seen.push(link),
        }
        // ST 377-4 §6.3.6: the spoken language is an RFC 5646 tag.
        if let Some(lang) = label.field("RFC5646SpokenLanguage") {
            if !crate::cpl::validate::is_well_formed_language_tag(lang.trim()) {
                issues.push(
                    ValidationIssue::from_rule(
                        &st377_4::RFC5646SpokenLanguageSyntax,
                        st377_4,
                        format!(
                            "The spoken language '{}' of an audio label in this track file is not a language tag.",
                            lang.trim()
                        ),
                    )
                    .with_detail(format!(
                        "MXF {} carries {} whose RFC5646SpokenLanguage '{}' is not a \
                         well-formed RFC 5646 language tag (ST 377-4 §6.3.6).{}",
                        path.display(),
                        label.kind.element(),
                        lang.trim(),
                        match label.kind {
                            McaLabelKind::AudioChannel | McaLabelKind::GroupOfSoundfieldGroups => {
                                " ST 2067-2 Table 7 tells readers to ignore this item on this \
                                 kind of label; that is an instruction to readers, not an \
                                 exemption for writers, so the value is still checked."
                            }
                            _ => "",
                        },
                    ))
                    .with_location(loc(label)),
                );
            }
        }
        if st377_4 == St377_4Edition::V2021 {
            check_st377_4_2021_items(label, path, issues);
        }
        if let Some(sym) = label.field("MCATagSymbol") {
            if !is_well_formed_tag_symbol(&sym) {
                issues.push(
                    ValidationIssue::from_rule(
                        &st377_4::MCATagSymbolSyntax,
                        st377_4, format!("The MCATagSymbol '{sym}' of this audio track file is not a valid tag symbol."),
                    )
.with_detail(format!(
                            "MXF {} carries {} whose MCATagSymbol '{sym}' is not 2 to 8 \
                             alphanumeric characters starting with an alpha character \
                             (ST 377-4 §6.3.3).",
                            path.display(),
                            label.kind.element(),
                        ))
                    .with_location(loc(label)),
                );
            }
        }
    }
}

/// ST 377-4:2021 §6.3.12 to §6.3.21: the items of one label that only
/// make sense together.
fn check_st377_4_2021_items(label: &McaLabel, path: &Path, issues: &mut Vec<ValidationIssue>) {
    let ed = St377_4Edition::V2021;
    let what = label.describe();
    let file = path.display();
    let mut push = |rule: &'static crate::diagnostics::rule::Rule<St377_4Edition>,
                    message: String,
                    detail: String| {
        issues.push(
            ValidationIssue::from_rule(rule, ed, message)
                .with_detail(detail)
                .with_location(Location::mxf_set(path, label.set())),
        );
    };
    let has = |item: &str| label.field(item).is_some();
    // White-space separated entries (space, tab, CR, LF).
    let entries = |v: &str| -> usize {
        v.split([' ', '\t', '\r', '\n'])
            .filter(|e| !e.is_empty())
            .count()
    };

    // §6.3.12: Partition Number if and only if Partition Kind.
    let (kind, number) = (has("MCAPartitionKind"), has("MCAPartitionNumber"));
    if kind != number {
        let (with, without) = if kind {
            ("MCAPartitionKind", "MCAPartitionNumber")
        } else {
            ("MCAPartitionNumber", "MCAPartitionKind")
        };
        push(
            &st377_4::MCAPartitionNumberKindUnpaired,
            format!("An audio label of this track file has {with} but no {without}."),
            format!(
                "MXF {file} carries {what} with {with} and without {without}; ST 377-4:2021 \
                 §6.3.12: MCA Partition Number shall be present if and only if MCA Partition \
                 Kind is present."
            ),
        );
    }
    // §6.3.15 / §6.3.16: MCA Content and MCA Use Class come together.
    match (has("MCAContent"), has("MCAUseClass")) {
        (true, false) => push(
            &st377_4::MCAContentWithoutUseClass,
            "An audio label of this track file has MCAContent but no MCAUseClass.".into(),
            format!(
                "MXF {file} carries {what} with MCAContent and without MCAUseClass; ST 377-4:2021 \
                 §6.3.15: MCA Content shall only be present when the MCA Use Class item is present."
            ),
        ),
        (false, true) => push(
            &st377_4::MCAUseClassWithoutContent,
            "An audio label of this track file has MCAUseClass but no MCAContent.".into(),
            format!(
                "MXF {file} carries {what} with MCAUseClass and without MCAContent; ST 377-4:2021 \
                 §6.3.16: MCA Use Class shall only be present when the MCA Content item is present."
            ),
        ),
        _ => {}
    }
    let language = label.field("RFC5646SpokenLanguage");
    // §6.3.19: no Spoken Language Attribute without a spoken language
    // (absent or null).
    if language.as_deref().is_none_or(str::is_empty) && has("MCASpokenLanguageAttribute") {
        push(
            &st377_4::SpokenLanguageAttributeWithoutLanguage,
            "An audio label of this track file has a spoken language attribute but no spoken language."
                .into(),
            format!(
                "MXF {file} carries {what} with MCASpokenLanguageAttribute and an absent or empty \
                 RFC5646SpokenLanguage; ST 377-4:2021 §6.3.19: the attribute shall not be present \
                 then."
            ),
        );
    }
    // §6.3.20: Additional Spoken Languages only with a spoken language,
    // each entry an RFC 5646 tag.
    let additional = label.field("RFC5646AdditionalSpokenLanguages");
    if let Some(list) = additional.as_deref() {
        if language.is_none() {
            push(
                &st377_4::AdditionalSpokenLanguagesWithoutLanguage,
                "An audio label of this track file lists additional spoken languages but no spoken language."
                    .into(),
                format!(
                    "MXF {file} carries {what} with RFC5646AdditionalSpokenLanguages '{list}' and \
                     without RFC5646SpokenLanguage; ST 377-4:2021 §6.3.20: the additional languages \
                     shall not be present then."
                ),
            );
        }
        let bad: Vec<&str> = list
            .split([' ', '\t', '\r', '\n'])
            .filter(|e| !e.is_empty() && !crate::cpl::validate::is_well_formed_language_tag(e))
            .collect();
        if !bad.is_empty() {
            push(
                &st377_4::AdditionalSpokenLanguagesSyntax,
                format!(
                    "The additional spoken languages of an audio label in this track file include '{}', which is not a language tag.",
                    bad.join("', '")
                ),
                format!(
                    "MXF {file} carries {what} with RFC5646AdditionalSpokenLanguages '{list}'; \
                     ST 377-4:2021 §6.3.20: each entry, separated by white space, shall conform \
                     to RFC 5646."
                ),
            );
        }
    }
    // §6.3.21: Additional Language Attributes only with additional
    // languages, and (read as) one entry per additional language.
    if let Some(attrs) = label.field("MCAAdditionalLanguageAttributes") {
        match additional.as_deref() {
            None => push(
                &st377_4::AdditionalLanguageAttributesWithoutLanguages,
                "An audio label of this track file has additional language attributes but no additional spoken languages."
                    .into(),
                format!(
                    "MXF {file} carries {what} with MCAAdditionalLanguageAttributes '{attrs}' and \
                     without RFC5646AdditionalSpokenLanguages; ST 377-4:2021 §6.3.21: the \
                     attributes shall not be present then."
                ),
            ),
            Some(list) => {
                let (n_lang, n_attr) = (entries(list), entries(&attrs));
                if n_lang != n_attr {
                    push(
                        &st377_4::AdditionalLanguageAttributesCount,
                        format!(
                            "An audio label of this track file lists {n_lang} additional spoken languages but {n_attr} attributes for them."
                        ),
                        format!(
                            "MXF {file} carries {what} with RFC5646AdditionalSpokenLanguages \
                             '{list}' and MCAAdditionalLanguageAttributes '{attrs}'; ST 377-4:2021 \
                             §6.3.21 asks for an entry for each additional spoken language. The \
                             sentence names the MCA Spoken Language Attribute; it is read as the \
                             additional attributes the subclause is about."
                        ),
                    );
                }
            }
        }
    }
}

/// ST 2067-2 §5.3.6.5 Table 7 presence rules, per label set.
fn check_table7_items(
    labels: &[&McaLabel],
    path: &Path,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    use crate::diagnostics::Rule;
    type Items = [(&'static str, &'static Rule<St2067_2Edition>); 4];
    const SG: Items = [
        ("MCATitle", &st2067_2::SoundfieldGroupMissingMCATitle),
        (
            "MCATitleVersion",
            &st2067_2::SoundfieldGroupMissingMCATitleVersion,
        ),
        (
            "MCAAudioContentKind",
            &st2067_2::SoundfieldGroupMissingMCAAudioContentKind,
        ),
        (
            "MCAAudioElementKind",
            &st2067_2::SoundfieldGroupMissingMCAAudioElementKind,
        ),
    ];
    const GOSG: Items = [
        (
            "MCATitle",
            &st2067_2::GroupOfSoundfieldGroupsMissingMCATitle,
        ),
        (
            "MCATitleVersion",
            &st2067_2::GroupOfSoundfieldGroupsMissingMCATitleVersion,
        ),
        (
            "MCAAudioContentKind",
            &st2067_2::GroupOfSoundfieldGroupsMissingMCAAudioContentKind,
        ),
        (
            "MCAAudioElementKind",
            &st2067_2::GroupOfSoundfieldGroupsMissingMCAAudioElementKind,
        ),
    ];
    let loc = |l: &McaLabel| Location::mxf_set(path, l.set());
    for label in labels {
        if label.field("MCATagName").is_none() {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::MCATagNameMissing,
                    spec_ed,
                    "An audio label of this track file has no MCATagName.",
                )
                .with_detail(format!(
                    "MXF {} carries {} without MCATagName — ST 2067-2 §5.3.6.5 Table 7 \
                         requires the item on every MCA label sub-descriptor.",
                    path.display(),
                    label.describe(),
                ))
                .with_location(loc(label)),
            );
        }
        let items: &Items = match label.kind {
            McaLabelKind::SoundfieldGroup => &SG,
            McaLabelKind::GroupOfSoundfieldGroups => &GOSG,
            _ => continue,
        };
        for (required, rule) in items {
            if label.field(required).is_none() {
                issues.push(
                    ValidationIssue::from_rule(
                        *rule,
                        spec_ed,
                        format!("An audio label of this track file has no {required}."),
                    )
                    .with_detail(format!(
                        "MXF {} {} is missing {required} — ST 2067-2 §5.3.6.5 Table 7 \
                             requires the item on the {} label.",
                        path.display(),
                        label.describe(),
                        label.kind.element(),
                    ))
                    .with_location(loc(label)),
                );
            }
        }
    }
}

/// A sampling rate written as RegXML writes a rational (`48000/1`), when it
/// is a whole number of samples per second.
fn whole_rate(text: &str) -> Option<u64> {
    let mut parts = text.trim().split('/');
    let num = parts.next()?.trim().parse::<u64>().ok()?;
    let den = match parts.next() {
        Some(d) => d.trim().parse::<u64>().ok()?,
        None => 1,
    };
    (den != 0 && parts.next().is_none() && num % den == 0).then(|| num / den)
}

/// §5.3.4.1 and §5.3.3 on the items of a Wave Audio Essence Descriptor
/// that ST 382:2007 §7.2 and §7.2.1 define: Block Align and Average Bytes
/// Per Second of uncompressed PCM, and Sound Essence Coding.
fn check_wave_descriptor_items(
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let loc = || Location::mxf_set(path, crate::mxf::places::file_descriptor(regxml));
    let file = path.display();
    let num = |name: &str| extract_field(regxml, name).and_then(|v| v.trim().parse::<u64>().ok());
    let block_align = num("BlockAlign");
    if let (Some(cc), Some(qb), Some(ba)) =
        (num("ChannelCount"), num("QuantizationBits"), block_align)
    {
        if let Some(expected) = cc
            .checked_mul(qb.saturating_add(7) / 8)
            .filter(|e| *e != ba)
        {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::WaveBlockAlign,
                    spec_ed,
                    "The block alignment of this audio track file does not fit its channels and bit depth.",
                )
                .with_detail(format!(
                    "MXF {file}: BlockAlign {ba}; ChannelCount {cc} × {} bytes per sample \
                     (QuantizationBits {qb}) is {expected}",
                    qb.saturating_add(7) / 8
                ))
                .with_location(loc()),
            );
        }
    }
    let rate = extract_field(regxml, "AudioSampleRate").and_then(|r| whole_rate(&r));
    if let (Some(rate), Some(ba), Some(avg)) = (rate, block_align, num("AverageBytesPerSecond")) {
        if let Some(expected) = rate.checked_mul(ba).filter(|e| *e != avg) {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::WaveAverageBytesPerSecond,
                    spec_ed,
                    "The data rate this audio track file declares does not match its sample rate and block alignment.",
                )
                .with_detail(format!(
                    "MXF {file}: AverageBytesPerSecond {avg}; AudioSampleRate {rate} × BlockAlign \
                     {ba} is {expected}"
                ))
                .with_location(loc()),
            );
        }
    }
    if let Some(coding) = extract_field(regxml, "SoundCompression") {
        // ST 382 §7.2.1: the item names another coding than uncompressed
        // PCM packed as AES31-2 (04.02.02.01.01.00.00.00, what decoders
        // assume when it is absent) when it is a compressed coding
        // (04.02.02.02) or the big-endian AIFF one (04.02.02.01.7e). Other
        // uncompressed labels (the node 04.02.02.01.00, 'undefined' 7f) name
        // no other packing; the item should then still be left out.
        let other = parse_ul_bytes(&coding)
            .is_none_or(|b| b[8..11] != [0x04, 0x02, 0x02] || b[11] != 0x01 || b[12] == 0x7e);
        let (rule, message) = if !other {
            (
                &st2067_2::SoundEssenceCodingPresent,
                "This audio track file carries a sound coding item, which should be left out for PCM audio.",
            )
        } else {
            (
                &st2067_2::SoundEssenceCodingNotPcm,
                "This audio track file declares a sound coding other than the uncompressed PCM IMF requires.",
            )
        };
        issues.push(
            ValidationIssue::from_rule(rule, spec_ed, message)
                .with_detail(format!("MXF {file}: SoundCompression {}", coding.trim()))
                .with_location(loc()),
        );
    }
}

/// ST 2067-8:2013 Table 1: the audio channels of its own UL range, by UL
/// byte 13, with their Name and Symbol (08h, the Numbered Source Channel,
/// takes its number from byte 14).
const ST2067_8_CHANNELS: [(u8, &str, &str); 7] = [
    (0x01, "Mono One", "M1"),
    (0x02, "Mono Two", "M2"),
    (0x03, "Left Total", "Lt"),
    (0x04, "Right Total", "Rt"),
    (0x05, "Left Surround Total", "Lst"),
    (0x06, "Right Surround Total", "Rst"),
    (0x07, "Surround", "S"),
];

/// ST 2067-8:2013 Table 3: the soundfield groups, by UL byte 13, with
/// their Name, Symbol and Audio Channels (Discrete Numbered Sources: the
/// Numbered Source Channels, listed empty).
const ST2067_8_GROUPS: [(u8, &str, &str, &[&str]); 12] = [
    (0x01, "Standard Stereo", "ST", &["L", "R"]),
    (0x02, "Dual Mono", "DM", &["M1", "M2"]),
    (0x03, "Discrete Numbered Sources", "DNS", &[]),
    (0x04, "3.0", "30", &["L", "C", "R"]),
    (0x05, "4.0", "40", &["L", "C", "R", "S"]),
    (0x06, "5.0", "50", &["L", "C", "R", "Ls", "Rs"]),
    (0x07, "6.0", "60", &["L", "C", "R", "Ls", "Rs", "Cs"]),
    // The text lists "Rls", a channel no table defines; ST 428-12 has
    // Lrs (Left Rear Surround), the channel 7.1DS has where 7.0DS has
    // Rls. Both are accepted: no Error on either reading.
    (
        0x08,
        "7.0DS",
        "70",
        &["L", "C", "R", "Lss", "Rss", "Rls", "Lrs", "Rrs"],
    ),
    (0x09, "Lt-Rt", "LtRt", &["Lt", "Rt"]),
    (0x0a, "5.1EX", "51EX", &["L", "C", "R", "Lst", "Rst", "LFE"]),
    (0x0b, "Hearing Accessibility", "HA", &["HI"]),
    (0x0c, "Visual Accessibility", "VA", &["VIN"]),
];

/// ST 2067-8:2013 Table 5: the groups of soundfield groups, by UL byte 13,
/// with their Name and Symbol.
const ST2067_8_GROUPS_OF_GROUPS: [(u8, &str, &str); 3] = [
    (0x01, "Main Program", "MPg"),
    (0x02, "Descriptive Video Service", "DVS"),
    (0x03, "Dialog Centric Mix", "Dcm"),
];

/// ST 428-12:2013 Table 1: the audio channels, by UL byte 12, with their
/// Name and Symbol. ST 2067-8:2013 §5.1 includes them.
const ST428_12_CHANNELS: [(u8, &str, &str); 15] = [
    (0x01, "Left", "L"),
    (0x02, "Right", "R"),
    (0x03, "Center", "C"),
    (0x04, "LFE", "LFE"),
    (0x05, "Left Surround", "Ls"),
    (0x06, "Right Surround", "Rs"),
    (0x07, "Left Side Surround", "Lss"),
    (0x08, "Right Side Surround", "Rss"),
    (0x09, "Left Rear Surround", "Lrs"),
    (0x0a, "Right Rear Surround", "Rrs"),
    (0x0b, "Left Center", "Lc"),
    (0x0c, "Right Center", "Rc"),
    (0x0d, "Center Surround", "Cs"),
    (0x0e, "Hearing Impaired", "HI"),
    (0x0f, "Visually Impaired-Narrative", "VIN"),
];

/// ST 428-12:2013 Table 3: the soundfield groups, by UL byte 12, with
/// their Name, Symbol and Audio Channels. ST 2067-8:2013 §6 includes them.
const ST428_12_GROUPS: [(u8, &str, &str, &[&str]); 5] = [
    (0x01, "5.1", "51", &["L", "C", "R", "Ls", "Rs", "LFE"]),
    (
        0x02,
        "7.1DS",
        "71",
        &["L", "C", "R", "Lss", "Rss", "Lrs", "Rrs", "LFE"],
    ),
    (
        0x03,
        "7.1SDS",
        "SDS",
        &["L", "Lc", "C", "Rc", "R", "Ls", "Rs", "LFE"],
    ),
    (
        0x04,
        "6.1",
        "61",
        &["L", "R", "C", "Lss", "Rss", "Cs", "LFE"],
    ),
    (0x05, "1.0 Monaural", "M", &["C"]),
];

/// What ST 2067-8:2013 says of a label UL: one in its own range (Tables
/// 2, 4 and 6: 060e2b34.0401010x.0302ff20, ff the essence facet), or one
/// of the channels and soundfield groups it takes from ST 428-12:2013
/// (Tables 2 and 4: 060e2b34.0401010x.0302ffnn.00000000, nn listed in
/// Tables 1 and 3).
#[derive(Debug, Clone, PartialEq, Eq)]
enum St2067_8Label {
    /// Neither in ST 2067-8's own range nor a listed ST 428-12 label.
    Outside,
    /// In the range but listed in no table, or of another kind of label.
    NotListed(String),
    /// A listed label: its kind, Name and Symbol (without the prefix) and,
    /// for a soundfield group, its Audio Channels.
    Listed {
        kind: McaLabelKind,
        name: String,
        symbol: String,
        channels: Option<&'static [&'static str]>,
    },
}

fn st2067_8_label(ul: &[u8; 16]) -> St2067_8Label {
    if ul[..7] != [0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01] || ul[8..10] != [0x03, 0x02] {
        return St2067_8Label::Outside;
    }
    if ul[11] != 0x20 {
        return st428_12_label(ul);
    }
    let (b13, b14, rest) = (ul[12], ul[13], &ul[14..]);
    let not_listed = |what: &str| St2067_8Label::NotListed(format!("no {what} of ST 2067-8"));
    match ul[10] {
        0x01 => {
            if rest != [0, 0] {
                return not_listed("audio channel");
            }
            if b13 == 0x08 && (1..=127).contains(&b14) {
                return St2067_8Label::Listed {
                    kind: McaLabelKind::AudioChannel,
                    name: format!("Numbered Source Channel {b14:03}"),
                    symbol: format!("NSC{b14:03}"),
                    channels: None,
                };
            }
            match ST2067_8_CHANNELS.iter().find(|(b, _, _)| *b == b13) {
                Some((_, name, symbol)) if b14 == 0 => St2067_8Label::Listed {
                    kind: McaLabelKind::AudioChannel,
                    name: (*name).to_string(),
                    symbol: (*symbol).to_string(),
                    channels: None,
                },
                _ => not_listed("audio channel"),
            }
        }
        0x02 => match ST2067_8_GROUPS.iter().find(|(b, ..)| *b == b13) {
            Some((_, name, symbol, channels)) if b14 == 0 && rest == [0, 0] => {
                St2067_8Label::Listed {
                    kind: McaLabelKind::SoundfieldGroup,
                    name: (*name).to_string(),
                    symbol: (*symbol).to_string(),
                    channels: Some(channels),
                }
            }
            _ => not_listed("soundfield group"),
        },
        0x03 => match ST2067_8_GROUPS_OF_GROUPS.iter().find(|(b, ..)| *b == b13) {
            Some((_, name, symbol)) if b14 == 0 && rest == [0, 0] => St2067_8Label::Listed {
                kind: McaLabelKind::GroupOfSoundfieldGroups,
                name: (*name).to_string(),
                symbol: (*symbol).to_string(),
                channels: None,
            },
            _ => not_listed("group of soundfield groups"),
        },
        _ => not_listed("label"),
    }
}

/// A channel or soundfield group of ST 428-12:2013 (byte 11 the essence
/// facet, byte 12 the designator, bytes 13 to 16 zero); any other UL,
/// and a designator the tables do not list, is `Outside`: later
/// registrations use the same range.
fn st428_12_label(ul: &[u8; 16]) -> St2067_8Label {
    if ul[12..] != [0, 0, 0, 0] {
        return St2067_8Label::Outside;
    }
    match ul[10] {
        0x01 => ST428_12_CHANNELS
            .iter()
            .find(|(b, ..)| *b == ul[11])
            .map_or(St2067_8Label::Outside, |(_, name, symbol)| {
                St2067_8Label::Listed {
                    kind: McaLabelKind::AudioChannel,
                    name: (*name).to_string(),
                    symbol: (*symbol).to_string(),
                    channels: None,
                }
            }),
        0x02 => ST428_12_GROUPS.iter().find(|(b, ..)| *b == ul[11]).map_or(
            St2067_8Label::Outside,
            |(_, name, symbol, channels)| St2067_8Label::Listed {
                kind: McaLabelKind::SoundfieldGroup,
                name: (*name).to_string(),
                symbol: (*symbol).to_string(),
                channels: Some(channels),
            },
        ),
        _ => St2067_8Label::Outside,
    }
}

/// ST 2067-2 §4.2: the MCALinkID of each MCA label set (audio channel,
/// soundfield group, group of soundfield groups; ST 377-4 §6.3) is a UUID
/// laid out as RFC 4122 specifies (variant 10xx, version 1 to 5). The
/// SoundfieldGroupLinkID and GroupOfSoundfieldGroupsLinkID items reference
/// these values (ST377-4 SoundfieldGroupLinkIDMismatch), and the CPL's
/// copy of the descriptor repeats them (EssenceDescriptorDiffersFromTrackFile),
/// so the MCALinkIDs of the Track File are the ones read. One finding per
/// Track File, at the first label whose MCALinkID is not, naming each.
pub fn check_mca_link_id_form(
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let mut seen = std::collections::BTreeSet::new();
    let mut bad: Vec<String> = Vec::new();
    let mut first: Option<String> = None;
    for l in mca_labels(regxml)
        .iter()
        .filter(|l| l.kind != McaLabelKind::IabSoundfield)
    {
        let Some(v) = l.field("MCALinkID") else {
            continue;
        };
        let v = v.trim().to_ascii_lowercase();
        let Ok(id) = uuid::Uuid::parse_str(v.strip_prefix("urn:uuid:").unwrap_or(&v)) else {
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        if let Some(problem) = crate::validation::rfc4122_form_problem(&id) {
            first.get_or_insert_with(|| l.set());
            bad.push(format!(
                "{} MCALinkID urn:uuid:{id}: {problem}",
                l.describe()
            ));
        }
    }
    let Some(set) = first else {
        return Vec::new();
    };
    vec![ValidationIssue::from_rule(
        &st2067_2::UuidNotRfc4122,
        spec_ed,
        "An MCALinkID of an audio label of this track file is not an RFC 4122 UUID.",
    )
    .with_detail(format!("MXF {}: {}", path.display(), bad.join("; ")))
    .with_location(Location::mxf_set(path, set))]
}

/// The Table 8 prefix of the MCA Tag Symbol of a label kind.
fn symbol_prefix(kind: McaLabelKind) -> &'static str {
    match kind {
        McaLabelKind::AudioChannel => "ch",
        McaLabelKind::SoundfieldGroup => "sg",
        McaLabelKind::GroupOfSoundfieldGroups => "gg",
        McaLabelKind::IabSoundfield => "",
    }
}

/// ST 2067-2 §5.3.6.6 on the labels ST 2067-8:2013 lists itself: Table 8
/// (UL, MCA Tag Symbol, MCA Tag Name) and that a channel label references
/// only a soundfield group the channel belongs to (Table 3).
fn check_table8(
    labels: &[&McaLabel],
    path: &Path,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let loc = |l: &McaLabel| Location::mxf_set(path, l.set());
    let entry = |l: &McaLabel| {
        l.field("MCALabelDictionaryID")
            .as_deref()
            .and_then(parse_ul_bytes)
            .map_or(St2067_8Label::Outside, |ul| st2067_8_label(&ul))
    };
    let mut problems: Vec<String> = Vec::new();
    // The first label with a problem.
    let mut first: Option<&McaLabel> = None;
    for l in labels {
        if problems.is_empty() {
            first = Some(l);
        }
        let ul = l.field("MCALabelDictionaryID").unwrap_or_default();
        match entry(l) {
            St2067_8Label::Outside => {}
            St2067_8Label::NotListed(why) => {
                problems.push(format!("{}: {ul} is {why}", l.describe()));
            }
            St2067_8Label::Listed {
                kind, name, symbol, ..
            } => {
                if kind != l.kind {
                    problems.push(format!(
                        "{}: {ul} is the ST 2067-8 label of a {}",
                        l.describe(),
                        kind.element()
                    ));
                    continue;
                }
                let want = format!("{}{symbol}", symbol_prefix(kind));
                // An absent Tag Symbol is ST 377-4 MCATagSymbolMissing.
                if let Some(sym) = l.field("MCATagSymbol").filter(|s| *s != want) {
                    problems.push(format!(
                        "{}: MCATagSymbol '{sym}' for {ul}; Table 8 gives '{want}'",
                        l.describe(),
                    ));
                }
                let tag_name = l.field("MCATagName");
                if tag_name.as_deref().is_some_and(|n| n != name) {
                    problems.push(format!(
                        "{}: MCATagName '{}' for {ul}; Table 8 gives '{name}'",
                        l.describe(),
                        tag_name.unwrap_or_default()
                    ));
                }
            }
        }
    }
    if !problems.is_empty() {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::MCALabelNotPerTable8,
                spec_ed,
                "Audio labels of this track file do not use the identifiers, symbols or names ST 2067-8 gives them.",
            )
            .with_detail(format!("MXF {}: {}", path.display(), problems.join("; ")))
            .with_location(first.map_or_else(|| Location::new().with_file(path.into()), loc)),
        );
    }

    // Channels of a soundfield group the tables list (ST 2067-8 or
    // ST 428-12): a channel the tables list must be one of its channels,
    // and a channel they do not list is none of them.
    let mut strays: Vec<String> = Vec::new();
    let mut stray: Option<&McaLabel> = None;
    for ch in labels
        .iter()
        .filter(|l| l.kind == McaLabelKind::AudioChannel)
    {
        // A channel without a Dictionary ID says nothing of what channel it
        // is; ST 377-4 MCALabelDictionaryIDMissing reports it.
        let Some(ul) = ch.field("MCALabelDictionaryID") else {
            continue;
        };
        let symbol = match entry(ch) {
            St2067_8Label::Listed {
                kind: McaLabelKind::AudioChannel,
                symbol,
                ..
            } => Some(symbol),
            _ => None,
        };
        let Some(link) = ch.field("SoundfieldGroupLinkID") else {
            continue;
        };
        let group = labels.iter().find(|g| {
            g.kind == McaLabelKind::SoundfieldGroup
                && g.field("MCALinkID").as_deref() == Some(&link)
        });
        let Some(group) = group else {
            continue;
        };
        let St2067_8Label::Listed {
            symbol: group_symbol,
            channels: Some(members),
            ..
        } = entry(group)
        else {
            continue;
        };
        match symbol {
            Some(symbol) => {
                let belongs = if members.is_empty() {
                    symbol.starts_with("NSC")
                } else {
                    members.contains(&symbol.as_str())
                };
                if !belongs {
                    stray.get_or_insert(ch);
                    strays.push(format!(
                        "channel {symbol} references soundfield group {group_symbol}"
                    ));
                }
            }
            None => {
                stray.get_or_insert(ch);
                strays.push(format!(
                    "channel {}{ul}, which neither ST 2067-8 nor ST 428-12 lists as a channel, \
                     references soundfield group {group_symbol}",
                    ch.field("MCATagSymbol")
                        .map_or(String::new(), |s| format!("'{s}' ")),
                ));
            }
        }
    }
    if !strays.is_empty() {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::SoundfieldGroupChannelNotMember,
                spec_ed,
                "A channel of this audio track file is labelled as part of a soundfield group it does not belong to.",
            )
            .with_detail(format!(
                "MXF {}: {} (ST 2067-8 Table 3)",
                path.display(),
                strays.join("; ")
            ))
            .with_location(stray.map_or_else(|| Location::new().with_file(path.into()), loc)),
        );
    }
}

/// The MCALabelSubDescriptor subclasses whose sets the label rules read:
/// the three of ST 377-4 §5.1 and the ST 2067-201 Annex C IAB one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum McaLabelKind {
    AudioChannel,
    SoundfieldGroup,
    GroupOfSoundfieldGroups,
    IabSoundfield,
}

impl McaLabelKind {
    const ALL: [McaLabelKind; 4] = [
        McaLabelKind::AudioChannel,
        McaLabelKind::SoundfieldGroup,
        McaLabelKind::GroupOfSoundfieldGroups,
        McaLabelKind::IabSoundfield,
    ];

    /// The RegXML element (local) name of the set.
    pub(crate) fn element(self) -> &'static str {
        match self {
            McaLabelKind::AudioChannel => "AudioChannelLabelSubDescriptor",
            McaLabelKind::SoundfieldGroup => "SoundfieldGroupLabelSubDescriptor",
            McaLabelKind::GroupOfSoundfieldGroups => "GroupOfSoundfieldGroupsLabelSubDescriptor",
            McaLabelKind::IabSoundfield => "IABSoundfieldLabelSubDescriptor",
        }
    }
}

/// One MCA label sub-descriptor set: its kind and the RegXML between its
/// open and close tags (empty for a self-closing element).
#[derive(Debug, Clone)]
pub(crate) struct McaLabel {
    pub(crate) kind: McaLabelKind,
    body: String,
}

impl McaLabel {
    /// The trimmed value of item `name` in this set, if present.
    pub(crate) fn field(&self, name: &str) -> Option<String> {
        extract_field(&self.body, name)
    }

    /// This set, for a location (see `Location::mxf_set`).
    pub(crate) fn set(&self) -> String {
        match self.field("InstanceID") {
            Some(id) => format!("{}[InstanceID={id}]", self.kind.element()),
            None => self.kind.element().to_string(),
        }
    }

    /// A short name for messages: the kind and, when present, the tag symbol.
    fn describe(&self) -> String {
        match self.field("MCATagSymbol") {
            Some(sym) => format!("{} '{sym}'", self.kind.element()),
            None => self.kind.element().to_string(),
        }
    }
}

/// The tag that `xml[colon..]` (a `:LocalName` match) is the name of: the
/// byte offset of its `<` and whether it is a close tag. `None` when the
/// match is not in a tag name, e.g. in a text value (which holds no `<`:
/// RegXML escapes it). Only the namespace prefix before the colon is
/// walked back over, so the work per match is the length of that prefix,
/// and a prefix ends at the previous match's colon: linear in total.
fn tag_of(xml: &str, colon: usize) -> Option<(usize, bool)> {
    let bytes = xml.as_bytes();
    let mut at = colon;
    while at > 0 {
        let b = bytes[at - 1];
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.') || b >= 0x80 {
            at -= 1;
        } else {
            break;
        }
    }
    if at == colon || at == 0 {
        return None;
    }
    match bytes[at - 1] {
        b'<' => Some((at - 1, false)),
        b'/' if at >= 2 && bytes[at - 2] == b'<' => Some((at - 2, true)),
        _ => None,
    }
}

/// Every MCA label sub-descriptor set in `xml`, in document order, each
/// with its own items. Rules read items per set, never across the
/// document: ST 377-1 fixes no order for a SubDescriptors array, and
/// asdcplib / DaVinci Resolve write the channel labels before their
/// SoundfieldGroup.
///
/// The label sets are siblings inside SubDescriptors and do not nest,
/// so each body runs from the open tag to the next close tag of the same
/// name. The element names do not collide on `:<Name>` boundaries
/// (`ADMSoundfieldGroupLabelSubDescriptor` etc. carry another prefix).
pub(crate) fn mca_labels(xml: &str) -> Vec<McaLabel> {
    let mut found: Vec<(usize, McaLabel)> = Vec::new();
    for kind in McaLabelKind::ALL {
        let probe = format!(":{}", kind.element());
        let close = format!(":{}>", kind.element());
        let mut cursor = 0;
        while let Some(rel) = xml[cursor..].find(&probe) {
            let abs = cursor + rel;
            cursor = abs + probe.len();
            let next = xml.as_bytes().get(cursor).copied();
            if !matches!(next, Some(b'>' | b' ' | b'/' | b'\t' | b'\n' | b'\r')) {
                continue;
            }
            let Some((tag_start, false)) = tag_of(xml, abs) else {
                continue;
            };
            let Some(open_end) = xml[abs..].find('>').map(|r| abs + r) else {
                break;
            };
            let body = if xml.as_bytes()[open_end - 1] == b'/' {
                String::new()
            } else {
                let body_start = open_end + 1;
                // The next `</prefix:Name>` closes this set.
                let mut search = body_start;
                let mut end = None;
                while let Some(r) = xml[search..].find(&close) {
                    let at = search + r;
                    if let Some((lt, true)) = tag_of(xml, at) {
                        end = Some(lt);
                        break;
                    }
                    search = at + close.len();
                }
                match end {
                    Some(lt) => xml[body_start..lt].to_string(),
                    None => break,
                }
            };
            cursor = open_end + 1;
            found.push((tag_start, McaLabel { kind, body }));
        }
    }
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, l)| l).collect()
}

/// ST 377-4 §6.3.3 (2012 and 2021): "The MCA Tag Symbol shall consist of
/// a minimum of 2 and a maximum of 8 alphanumeric characters and start
/// with an alpha character."
fn is_well_formed_tag_symbol(sym: &str) -> bool {
    let n = sym.chars().count();
    (2..=8).contains(&n)
        && sym.chars().all(|c| c.is_ascii_alphanumeric())
        && sym.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
}

/// Extract the text content of every occurrence of a SMPTE field
/// element (`extract_field` returns only the first). Used for fields
/// that legitimately repeat per channel — e.g. `MCAChannelID`,
/// `SoundfieldGroupLinkID`.
///
/// Walks every `:<LocalName>` occurrence and probes whether it is the
/// open or close form via the preceding character. Handles open tags
/// with attributes (e.g. `<ns2:Foo xmlns:ns2="…">`) which the simple
/// `:Foo>` substring probe misses.
///
/// # Assumptions about the upstream RegXML serializer
///
/// This walker is byte-substring based, not event-driven, so it relies
/// on the `regxml` emitter producing output that follows a few rules.
/// They hold for `regxml` 0.x as integrated here; an upstream change
/// that violates any of these would silently mis-parse:
///
/// 1. **No CDATA sections** — `<![CDATA[ ... ]]>` blocks could contain
///    the literal `</…>` close-tag pattern and confuse the close-tag
///    detector. RegXML emits all values as plain escaped text.
/// 2. **No XML comments inside elements** — `<!-- … -->` could contain
///    `<` characters that the `<`-rewind logic misinterprets as a tag.
/// 3. **No `>` in attribute values** — the open-tag scan walks to the
///    first `>` after the local-name match. A literal `&gt;`-escaped
///    `>` is fine; a raw `>` inside an attribute would prematurely end
///    the open tag.
/// 4. **One root namespace style** — `regxml` consistently emits
///    `<nsN:LocalName>` with a single colon, never multiple prefixes
///    or DOM-style namespace overrides on every element.
///
/// If any of these change in a future `regxml` release, switch to an
/// event-driven `quick_xml::reader::Reader` pass — `quick_xml` already
/// powers the higher-level CPL/AssetMap deserialisers.
pub(crate) fn extract_all_fields(xml: &str, local_name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let probe = format!(":{local_name}");
    let close_form = format!(":{local_name}>");
    let mut cursor = 0;
    while let Some(rel) = xml[cursor..].find(&probe) {
        let abs = cursor + rel;
        // Boundary check: the char *after* the local name must be a
        // legal tag terminator. Otherwise we hit a name with this as
        // a prefix (e.g. `:MCAChannel` matched on `:MCAChannelID`).
        let next = xml.as_bytes().get(abs + probe.len()).copied();
        if !matches!(
            next,
            Some(b'>') | Some(b' ') | Some(b'/') | Some(b'\t') | Some(b'\n')
        ) {
            cursor = abs + probe.len();
            continue;
        }
        // Open, close, or not a tag at all (a name in a text value).
        match tag_of(xml, abs) {
            Some((_, false)) => {}
            Some((_, true)) => {
                cursor = abs + close_form.len();
                continue;
            }
            None => {
                cursor = abs + probe.len();
                continue;
            }
        }
        // Open tag — body starts after this tag's `>` (which may be
        // far past the local name if attributes are present).
        let Some(open_end_rel) = xml[abs..].find('>') else {
            break;
        };
        let body_start = abs + open_end_rel + 1;
        // Find the next close form `…:LocalName>` after the body.
        // The first close tag after the body; a `:LocalName>` in a text
        // value is skipped.
        let mut search = body_start;
        let mut close = None;
        while let Some(r) = xml[search..].find(&close_form) {
            let at = search + r;
            if let Some((lt, true)) = tag_of(xml, at) {
                close = Some((at, lt));
                break;
            }
            search = at + close_form.len();
        }
        let Some((close_abs, close_tag_start)) = close else {
            break;
        };
        // Body ends where the close tag STARTS (the `<` of `</…>`),
        // not where the `:LocalName>` substring lives mid-close-tag.
        let body = xml[body_start..close_tag_start].trim();
        out.push(body.to_string());
        cursor = close_abs + close_form.len();
    }
    out
}

/// Extract the text content of the first occurrence of a SMPTE field
/// element in the RegXML stream. Matches by local name (suffix after
/// the namespace prefix) so we don't depend on which prefix the
/// `regxml` emitter happens to pick.
///
/// Returns `None` if the field isn't found. Returns the trimmed text
/// (whitespace stripped) on success.
pub(crate) fn extract_field(xml: &str, local_name: &str) -> Option<String> {
    // `extract_all_fields` already does the heavier lifting with the
    // boundary check `extract_field` was missing (so `:Channel`
    // doesn't false-match on `:ChannelCount`). Reuse it and take the
    // first hit — cheaper than maintaining two near-identical walkers,
    // and removes a real bug where the original `extract_field`
    // accepted prefix-only matches and then failed to find a close
    // tag, returning `None` on perfectly valid input.
    extract_all_fields(xml, local_name).into_iter().next()
}

/// Count the number of occurrences of an element by local name. Uses
/// the same prefix-agnostic matching as `extract_field`. Counts open
/// tags only (so self-closing forms are also detected if the writer
/// emits them).
pub(crate) fn count_elements(xml: &str, local_name: &str) -> usize {
    let open_token = format!(":{local_name}");
    let mut count = 0;
    let mut search_from = 0;
    while let Some(rel) = xml[search_from..].find(&open_token) {
        let abs = search_from + rel;
        let next_char = xml.as_bytes().get(abs + open_token.len()).copied();
        // Match boundary so `:Channel` doesn't match `:ChannelCount`.
        if matches!(
            next_char,
            Some(b'>') | Some(b' ') | Some(b'/') | Some(b'\t') | Some(b'\n')
        ) {
            if let Some((_, false)) = tag_of(xml, abs) {
                count += 1;
            }
        }
        search_from = abs + open_token.len();
    }
    count
}

/// Decode a `urn:smpte:ul:XXXXXXXX.XXXXXXXX.XXXXXXXX.XXXXXXXX` UL into
/// a 16-byte array. Returns `None` for any unexpected shape (URN
/// prefix missing, wrong byte count, non-hex characters) so callers
/// can fall through to skipping the check rather than panicking on
/// malformed input.
pub(crate) fn parse_ul_bytes(urn: &str) -> Option<[u8; 16]> {
    let body = urn.trim().strip_prefix("urn:smpte:ul:")?;
    let hex: String = body.chars().filter(|c| *c != '.').collect();
    if hex.len() != 32 {
        return None;
    }
    let mut out = [0u8; 16];
    for (byte, pair) in out.iter_mut().zip(hex.as_bytes().as_chunks::<2>().0) {
        *byte = crate::assetmap::hex_byte(pair)?;
    }
    Some(out)
}

fn is_acceptable_audio_rate(rate_text: &str) -> bool {
    // RegXML emits rationals as `num/den`. Parse defensively — anything
    // we can't parse is flagged elsewhere (XSD layer catches malformed
    // RationalType); here we only judge supported rates.
    let parts: Vec<&str> = rate_text.trim().split('/').collect();
    let (num, den) = match parts.as_slice() {
        [n, d] => (n.trim().parse::<i64>().ok(), d.trim().parse::<i64>().ok()),
        [n] => (n.trim().parse::<i64>().ok(), Some(1)),
        _ => return false,
    };
    let (Some(n), Some(d)) = (num, den) else {
        return false;
    };
    if d == 0 {
        return false;
    }
    let hz = n / d;
    matches!(hz, 48_000 | 96_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A RegXML document with one real AudioChannelLabelSubDescriptor and
    /// a string value that repeats `<prefix>:<Name> ` `n` times. A value
    /// holds no `<` (it is escaped), so none of those are elements.
    fn hostile_value(n: usize) -> String {
        let fake = "a:AudioChannelLabelSubDescriptor a:MCATagSymbol a:MCATagSymbol> ".repeat(n);
        format!(
            "<r0:Preface><r0:Name>{fake}</r0:Name>\
             <r0:AudioChannelLabelSubDescriptor><r0:MCATagSymbol>chL</r0:MCATagSymbol>\
             </r0:AudioChannelLabelSubDescriptor></r0:Preface>"
        )
    }

    /// Tag names inside a text value are not elements.
    #[test]
    fn names_in_a_text_value_are_not_elements() {
        let xml = hostile_value(3);
        let labels = mca_labels(&xml);
        assert_eq!(labels.len(), 1);
        assert_eq!(labels[0].field("MCATagSymbol").as_deref(), Some("chL"));
        assert_eq!(count_elements(&xml, "AudioChannelLabelSubDescriptor"), 1);
        assert_eq!(
            extract_all_fields(&xml, "MCATagSymbol"),
            vec!["chL".to_string()]
        );
    }

    /// The text scans take time linear in the document, also when a value
    /// repeats a tag name many times.
    #[test]
    fn text_scans_are_linear() {
        use crate::test_timing::assert_linear;
        const N: usize = 4_000;
        assert_linear("mca_labels", N, hostile_value, |x| mca_labels(x).len());
        assert_linear("count_elements", N, hostile_value, |x| {
            count_elements(x, "AudioChannelLabelSubDescriptor")
        });
        assert_linear("extract_all_fields", N, hostile_value, |x| {
            extract_all_fields(x, "MCATagSymbol").len()
        });
    }

    /// The checks under ST 377-4:2012.
    fn check_audio_mca(
        regxml: &str,
        path: &Path,
        spec_ed: St2067_2Edition,
    ) -> Vec<ValidationIssue> {
        super::check_audio_mca(regxml, path, spec_ed, St377_4Edition::V2012)
    }
    use crate::diagnostics::{Edition, Severity};
    use crate::mxf::metadata::parse_mxf_to_regxml;
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        manifest.join("tests/fixtures/mxf").join(name)
    }

    fn audio1_regxml() -> (String, PathBuf) {
        let path = fixture("audio1.mxf");
        let opts = regxml::MxfFragmentOptions {
            partition: regxml::PartitionTarget::Header,
            ..Default::default()
        };
        let xml = parse_mxf_to_regxml(&path, opts).expect("audio1 → RegXML");
        (xml, path)
    }

    #[test]
    fn audio1_clean_fixture_passes_all_error_level_audio_mca_checks() {
        // audio1.mxf is a well-formed PCM stereo fixture for Error-level
        // §5.3 / ST 377-4 checks (WAVEPCM, sample rate, quant bits,
        // channel-label count, soundfield-group count, MCALinkID
        // presence, SoundfieldGroupLinkID match, MCAChannelID coverage).
        //
        // It lacks the §5.3.6.5 Table 7 SoundfieldGroup items (MCATitle
        // et al.) since it's a regxmllib test asset, not a full IMF
        // deliverable. Table 7 marks those SHALL (AUDIT-11), so they now
        // fire as Errors — they're asserted separately in
        // `audio1_fires_errors_for_missing_table7_sfg_items` and
        // excluded here.
        let (xml, path) = audio1_regxml();
        let issues = check_audio_mca(&xml, &path, St2067_2Edition::V2016);
        let errors: Vec<_> = issues
            .iter()
            .filter(|i| i.severity == Severity::Error || i.severity == Severity::Critical)
            .filter(|i| !i.code.contains("SoundfieldGroupMissing"))
            .collect();
        assert!(
            errors.is_empty(),
            "audio1.mxf should pass all other Error-level §5.3 checks. Got Errors: {:#?}",
            errors
        );
    }

    #[test]
    fn audio1_fires_errors_for_missing_table7_sfg_items() {
        // audio1.mxf doesn't carry MCATitle / MCATitleVersion /
        // MCAAudioContentKind / MCAAudioElementKind — §5.3.6.5 Table 7
        // marks all four "Shall be present" on the SoundfieldGroup
        // label, so they fire as Errors (AUDIT-11 corrected the former
        // Warning severity).
        let (xml, path) = audio1_regxml();
        let issues = check_audio_mca(&xml, &path, St2067_2Edition::V2016);
        for field in &[
            "MCATitle",
            "MCATitleVersion",
            "MCAAudioContentKind",
            "MCAAudioElementKind",
        ] {
            let hit = issues
                .iter()
                .find(|i| i.code.contains(&format!("SoundfieldGroupMissing{field}")));
            match hit {
                Some(i) => assert_eq!(
                    i.severity,
                    Severity::Error,
                    "SoundfieldGroupMissing{field} is a Table 7 SHALL — Error severity"
                ),
                None => panic!(
                    "expected SoundfieldGroupMissing{field} error on audio1.mxf, got: {issues:#?}"
                ),
            }
        }
    }

    #[test]
    fn extract_all_fields_returns_every_occurrence() {
        let xml = r#"
            <ns1:MCAChannelID>1</ns1:MCAChannelID>
            <ns1:MCAChannelID>2</ns1:MCAChannelID>
            <ns1:MCAChannelID>3</ns1:MCAChannelID>
        "#;
        let vs = extract_all_fields(xml, "MCAChannelID");
        assert_eq!(vs, vec!["1", "2", "3"]);
    }

    #[test]
    fn flags_soundfield_group_link_id_mismatch() {
        let xml = r#"<ns1:WAVEPCMDescriptor>
            <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
            <ns2:QuantizationBits>24</ns2:QuantizationBits>
            <ns2:ChannelCount>1</ns2:ChannelCount>
            <ns1:SoundfieldGroupLabelSubDescriptor>
                <ns2:MCALinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:MCALinkID>
            </ns1:SoundfieldGroupLabelSubDescriptor>
            <ns1:AudioChannelLabelSubDescriptor>
                <ns2:MCALinkID>urn:uuid:99999999-0000-0000-0000-000000000099</ns2:MCALinkID>
                <ns2:MCAChannelID>1</ns2:MCAChannelID>
                <ns2:SoundfieldGroupLinkID>urn:uuid:99999999-0000-0000-0000-000000000099</ns2:SoundfieldGroupLinkID>
            </ns1:AudioChannelLabelSubDescriptor>
        </ns1:WAVEPCMDescriptor>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/synth.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("SoundfieldGroupLinkIDMismatch")),
            "expected SoundfieldGroupLinkIDMismatch, got: {:#?}",
            issues
        );
    }

    #[test]
    fn flags_missing_mca_channel_id_in_range() {
        // ChannelCount=3 but only MCAChannelID=1 and 3 present — id 2 missing.
        let xml = r#"<ns1:WAVEPCMDescriptor>
            <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
            <ns2:QuantizationBits>24</ns2:QuantizationBits>
            <ns2:ChannelCount>3</ns2:ChannelCount>
            <ns1:SoundfieldGroupLabelSubDescriptor>
                <ns2:MCALinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:MCALinkID>
            </ns1:SoundfieldGroupLabelSubDescriptor>
            <ns1:AudioChannelLabelSubDescriptor>
                <ns2:MCALinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:MCALinkID>
                <ns2:MCAChannelID>1</ns2:MCAChannelID>
                <ns2:SoundfieldGroupLinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:SoundfieldGroupLinkID>
            </ns1:AudioChannelLabelSubDescriptor>
            <ns1:AudioChannelLabelSubDescriptor>
                <ns2:MCALinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:MCALinkID>
                <ns2:MCAChannelID>3</ns2:MCAChannelID>
                <ns2:SoundfieldGroupLinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:SoundfieldGroupLinkID>
            </ns1:AudioChannelLabelSubDescriptor>
            <ns1:AudioChannelLabelSubDescriptor>
                <ns2:MCALinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:MCALinkID>
                <ns2:MCAChannelID>3</ns2:MCAChannelID>
                <ns2:SoundfieldGroupLinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:SoundfieldGroupLinkID>
            </ns1:AudioChannelLabelSubDescriptor>
        </ns1:WAVEPCMDescriptor>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/synth.mxf"),
            St2067_2Edition::V2016,
        );
        let missing_ids: Vec<_> = issues
            .iter()
            .filter(|i| i.code.contains("MCAChannelIDMissing"))
            .collect();
        assert!(
            !missing_ids.is_empty(),
            "expected MCAChannelIDMissing for id 2, got: {:#?}",
            issues
        );
        assert!(
            missing_ids
                .iter()
                .any(|i| i.full_text().contains("MCAChannelID = 2")),
            "expected diagnostic to name channel id 2, got: {:#?}",
            missing_ids
        );
    }

    #[test]
    fn extract_field_handles_namespaced_tags() {
        let xml = r#"
            <ns2:ChannelCount xmlns:ns2="x">2</ns2:ChannelCount>
            <ns2:QuantizationBits xmlns:ns2="x">24</ns2:QuantizationBits>
        "#;
        assert_eq!(extract_field(xml, "ChannelCount").as_deref(), Some("2"));
        assert_eq!(
            extract_field(xml, "QuantizationBits").as_deref(),
            Some("24")
        );
        assert_eq!(extract_field(xml, "AbsentField"), None);
    }

    #[test]
    fn count_elements_respects_local_name_boundary() {
        let xml = r#"
            <ns1:AudioChannelLabelSubDescriptor/>
            <ns1:AudioChannelLabelSubDescriptor></ns1:AudioChannelLabelSubDescriptor>
            <ns1:ChannelCount>2</ns1:ChannelCount>
        "#;
        // `:ChannelCount` substring overlaps with `:AudioChannelLabelSubDescriptor`'s
        // `:Channel`; boundary check prevents the wrong count.
        assert_eq!(count_elements(xml, "AudioChannelLabelSubDescriptor"), 2);
        assert_eq!(count_elements(xml, "ChannelCount"), 1);
        assert_eq!(count_elements(xml, "Channel"), 0);
    }

    // ── FIX-20: pin the documented assumptions about RegXML output ──────────

    /// Open tags with attributes (e.g. `xmlns:nsN="…"`) must still match.
    /// The walker has to skip past the attribute payload to the `>` that
    /// terminates the open tag before scanning for the body.
    #[test]
    fn extract_field_handles_open_tag_with_attribute() {
        let xml = r#"<ns2:ChannelCount xmlns:ns2="http://example/ns">2</ns2:ChannelCount>"#;
        assert_eq!(extract_field(xml, "ChannelCount").as_deref(), Some("2"));
    }

    /// Self-closing forms must NOT register as content-bearing in
    /// `extract_field` (no body to extract). They are however legal in
    /// `count_elements`.
    #[test]
    fn extract_field_skips_self_closing_form() {
        let xml = r#"<ns1:SoundfieldGroupLabelSubDescriptor/>
            <ns1:ChannelCount>5</ns1:ChannelCount>"#;
        assert_eq!(
            extract_field(xml, "SoundfieldGroupLabelSubDescriptor"),
            None
        );
        assert_eq!(extract_field(xml, "ChannelCount").as_deref(), Some("5"));
        assert_eq!(count_elements(xml, "SoundfieldGroupLabelSubDescriptor"), 1);
    }

    /// Tag bodies surrounded by extra whitespace are trimmed.
    #[test]
    fn extract_field_trims_whitespace() {
        let xml = "<ns1:ChannelCount>   42\n  </ns1:ChannelCount>";
        assert_eq!(extract_field(xml, "ChannelCount").as_deref(), Some("42"));
    }

    /// Nested elements with the same local name are handled in order —
    /// `extract_all_fields` returns each occurrence's body, not the
    /// concatenated outer body.
    #[test]
    fn extract_all_fields_does_not_concatenate_siblings() {
        let xml = r#"
            <ns1:MCAChannelID>1</ns1:MCAChannelID>
            <ns1:MCAChannelID>2</ns1:MCAChannelID>
            <ns1:MCAChannelID>3</ns1:MCAChannelID>
        "#;
        assert_eq!(
            extract_all_fields(xml, "MCAChannelID"),
            vec!["1".to_string(), "2".to_string(), "3".to_string()]
        );
    }

    /// Tags that share a prefix with the queried local name (e.g.
    /// `:Channel` vs `:ChannelCount`) must not collide. This regression
    /// pins the boundary-check on the byte after the local name.
    #[test]
    fn extract_field_does_not_collide_on_prefix() {
        let xml = r#"<ns1:Channel>X</ns1:Channel>
            <ns1:ChannelCount>2</ns1:ChannelCount>"#;
        assert_eq!(extract_field(xml, "Channel").as_deref(), Some("X"));
        assert_eq!(extract_field(xml, "ChannelCount").as_deref(), Some("2"));
    }

    #[test]
    fn flags_quantization_other_than_24() {
        // Synthetic minimal RegXML carrying a 16-bit quant figure.
        // Should fire §5.3.2.3.
        let xml = r#"<ns1:WAVEPCMDescriptor>
            <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
            <ns2:QuantizationBits>16</ns2:QuantizationBits>
            <ns2:ChannelCount>1</ns2:ChannelCount>
            <ns1:SoundfieldGroupLabelSubDescriptor/>
            <ns1:AudioChannelLabelSubDescriptor/>
        </ns1:WAVEPCMDescriptor>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/synth.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("QuantizationBitsNot24")),
            "expected QuantizationBitsNot24, got: {:#?}",
            issues
        );
    }

    #[test]
    fn flags_unsupported_sample_rate() {
        let xml = r#"<ns1:WAVEPCMDescriptor>
            <ns2:AudioSampleRate>44100/1</ns2:AudioSampleRate>
            <ns2:QuantizationBits>24</ns2:QuantizationBits>
            <ns2:ChannelCount>1</ns2:ChannelCount>
            <ns1:SoundfieldGroupLabelSubDescriptor/>
            <ns1:AudioChannelLabelSubDescriptor/>
        </ns1:WAVEPCMDescriptor>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/synth.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("AudioSampleRateUnsupported")),
            "expected AudioSampleRateUnsupported, got: {:#?}",
            issues
        );
    }

    /// A two-channel stereo WAVE descriptor with `extra` inside it.
    fn stereo_descriptor(extra: &str) -> String {
        format!(
            r#"<ns1:WAVEPCMDescriptor>
            <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
            <ns2:QuantizationBits>24</ns2:QuantizationBits>
            <ns2:ChannelCount>2</ns2:ChannelCount>
            <ns1:SoundfieldGroupLabelSubDescriptor/>
            {extra}
        </ns1:WAVEPCMDescriptor>"#
        )
    }

    const LEFT_RIGHT: &str = "<ns1:AudioChannelLabelSubDescriptor><ns2:MCAChannelID>1</ns2:MCAChannelID></ns1:AudioChannelLabelSubDescriptor>\
        <ns1:AudioChannelLabelSubDescriptor><ns2:MCAChannelID>2</ns2:MCAChannelID></ns1:AudioChannelLabelSubDescriptor>";

    fn codes_of(xml: &str, ed: St2067_2Edition) -> Vec<String> {
        check_audio_mca(xml, std::path::Path::new("/synth.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    #[test]
    fn flags_more_than_one_group_of_soundfield_groups() {
        let one = stereo_descriptor(&format!(
            "{LEFT_RIGHT}<ns1:GroupOfSoundfieldGroupsLabelSubDescriptor/>"
        ));
        let two = stereo_descriptor(&format!(
            "{LEFT_RIGHT}<ns1:GroupOfSoundfieldGroupsLabelSubDescriptor/><ns1:GroupOfSoundfieldGroupsLabelSubDescriptor></ns1:GroupOfSoundfieldGroupsLabelSubDescriptor>"
        ));
        for ed in [
            St2067_2Edition::V2013,
            St2067_2Edition::V2016,
            St2067_2Edition::V2020,
        ] {
            assert!(!codes_of(&one, ed)
                .iter()
                .any(|c| c.contains("GroupOfSoundfieldGroupsLabelCount")));
            let found = codes_of(&two, ed);
            assert_eq!(
                found
                    .iter()
                    .filter(|c| c.ends_with(":5.3.6.4/GroupOfSoundfieldGroupsLabelCount"))
                    .count(),
                1,
                "{found:#?}"
            );
        }
    }

    #[test]
    fn flags_two_labels_on_one_channel_and_a_channel_out_of_range() {
        let ok = stereo_descriptor(LEFT_RIGHT);
        assert!(!codes_of(&ok, St2067_2Edition::V2016)
            .iter()
            .any(|c| c.contains("MCAChannelIDConflict")));
        // No MCAChannelID on either label: both name channel 1.
        let same = stereo_descriptor(
            "<ns1:AudioChannelLabelSubDescriptor/><ns1:AudioChannelLabelSubDescriptor/>",
        );
        let out_of_range = stereo_descriptor(&LEFT_RIGHT.replace(">2<", ">3<"));
        for xml in [same, out_of_range] {
            let found = codes_of(&xml, St2067_2Edition::V2020);
            assert_eq!(
                found
                    .iter()
                    .filter(|c| c.as_str() == "ST2067-2:2020:5.3.6.2/MCAChannelIDConflict")
                    .count(),
                1,
                "{found:#?}"
            );
        }
    }

    #[test]
    fn flags_channel_label_count_mismatch() {
        // ChannelCount=2 but only one AudioChannelLabelSubDescriptor.
        let xml = r#"<ns1:WAVEPCMDescriptor>
            <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
            <ns2:QuantizationBits>24</ns2:QuantizationBits>
            <ns2:ChannelCount>2</ns2:ChannelCount>
            <ns1:SoundfieldGroupLabelSubDescriptor/>
            <ns1:AudioChannelLabelSubDescriptor/>
        </ns1:WAVEPCMDescriptor>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/synth.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("ChannelLabelCountMismatch")),
            "expected ChannelLabelCountMismatch, got: {:#?}",
            issues
        );
    }

    #[test]
    fn flags_soundfield_group_label_count_not_one() {
        // Two SoundfieldGroupLabelSubDescriptors — must be exactly 1.
        let xml = r#"<ns1:WAVEPCMDescriptor>
            <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
            <ns2:QuantizationBits>24</ns2:QuantizationBits>
            <ns2:ChannelCount>2</ns2:ChannelCount>
            <ns1:SoundfieldGroupLabelSubDescriptor/>
            <ns1:SoundfieldGroupLabelSubDescriptor/>
            <ns1:AudioChannelLabelSubDescriptor/>
            <ns1:AudioChannelLabelSubDescriptor/>
        </ns1:WAVEPCMDescriptor>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/synth.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("SoundFieldGroupLabelCount")),
            "expected SoundFieldGroupLabelCount, got: {:#?}",
            issues
        );
    }

    #[test]
    fn flags_missing_mca_link_ids() {
        // 2 channel labels + 1 soundfield group → expected 3 MCALinkIDs.
        // This snippet has 0 → trips ST377-4 §6.3.2.
        let xml = r#"<ns1:WAVEPCMDescriptor>
            <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
            <ns2:QuantizationBits>24</ns2:QuantizationBits>
            <ns2:ChannelCount>2</ns2:ChannelCount>
            <ns1:SoundfieldGroupLabelSubDescriptor/>
            <ns1:AudioChannelLabelSubDescriptor/>
            <ns1:AudioChannelLabelSubDescriptor/>
        </ns1:WAVEPCMDescriptor>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/synth.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues.iter().any(|i| i.code.contains("MCALinkIDMissing")),
            "expected MCALinkIDMissing, got: {:#?}",
            issues
        );
    }

    #[test]
    fn parse_ul_bytes_decodes_canonical_urn() {
        // audio1.mxf's ContainerFormat: bytes by position are
        // 06 0e 2b 34 04 01 01 01 0d 01 03 01 02 06 02 00.
        let ul = "urn:smpte:ul:060e2b34.04010101.0d010301.02060200";
        let bytes = parse_ul_bytes(ul).unwrap();
        assert_eq!(bytes[0], 0x06);
        assert_eq!(
            bytes[14], 0x02,
            "byte 15 (1-indexed) is the wrapping octet — 0x02 = clip"
        );
        assert_eq!(bytes[15], 0x00);
    }

    #[test]
    fn parse_ul_bytes_rejects_malformed_input() {
        assert!(parse_ul_bytes("not-a-urn").is_none());
        assert!(parse_ul_bytes("urn:smpte:ul:short").is_none());
        assert!(parse_ul_bytes("urn:smpte:ul:zzzzzzzz.zzzzzzzz.zzzzzzzz.zzzzzzzz").is_none());
    }

    #[test]
    fn flags_audio_not_clip_wrapped() {
        // ContainerFormat UL byte 13 = 0x01 (frame-wrapped) — must trip.
        let xml = r#"<ns1:WAVEPCMDescriptor>
            <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
            <ns2:QuantizationBits>24</ns2:QuantizationBits>
            <ns2:ChannelCount>1</ns2:ChannelCount>
            <ns2:ChannelAssignment>urn:smpte:ul:060e2b34.0401010d.04020210.04010000</ns2:ChannelAssignment>
            <ns2:ContainerFormat>urn:smpte:ul:060e2b34.04010101.0d010301.02060001</ns2:ContainerFormat>
            <ns1:SoundfieldGroupLabelSubDescriptor>
                <ns2:MCALinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:MCALinkID>
            </ns1:SoundfieldGroupLabelSubDescriptor>
            <ns1:AudioChannelLabelSubDescriptor>
                <ns2:MCALinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:MCALinkID>
                <ns2:MCAChannelID>1</ns2:MCAChannelID>
                <ns2:SoundfieldGroupLinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:SoundfieldGroupLinkID>
            </ns1:AudioChannelLabelSubDescriptor>
        </ns1:WAVEPCMDescriptor>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/synth.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("AudioNotClipWrapped")),
            "expected AudioNotClipWrapped, got: {:#?}",
            issues
        );
    }

    #[test]
    fn flags_non_mca_channel_assignment_ul() {
        let xml = r#"<ns1:WAVEPCMDescriptor>
            <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
            <ns2:QuantizationBits>24</ns2:QuantizationBits>
            <ns2:ChannelCount>1</ns2:ChannelCount>
            <ns2:ChannelAssignment>urn:smpte:ul:060e2b34.0401010d.04020110.04010000</ns2:ChannelAssignment>
            <ns1:SoundfieldGroupLabelSubDescriptor>
                <ns2:MCALinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:MCALinkID>
            </ns1:SoundfieldGroupLabelSubDescriptor>
            <ns1:AudioChannelLabelSubDescriptor>
                <ns2:MCALinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:MCALinkID>
                <ns2:MCAChannelID>1</ns2:MCAChannelID>
                <ns2:SoundfieldGroupLinkID>urn:uuid:11111111-0000-0000-0000-000000000001</ns2:SoundfieldGroupLinkID>
            </ns1:AudioChannelLabelSubDescriptor>
        </ns1:WAVEPCMDescriptor>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/synth.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("ChannelAssignmentNotMCA")),
            "expected ChannelAssignmentNotMCA, got: {:#?}",
            issues
        );
    }

    #[test]
    fn video1_fixture_produces_zero_audio_mca_diagnostics() {
        // video1.mxf is a CDCI/JPEG2000 video — no audio descriptor
        // at all. The audio MCA pipeline must be silent: false-firing
        // on video assets would dump nonsensical channel/sample-rate
        // complaints on every video track of every IMF package.
        let path = fixture("video1.mxf");
        let opts = regxml::MxfFragmentOptions {
            partition: regxml::PartitionTarget::Header,
            ..Default::default()
        };
        let xml = parse_mxf_to_regxml(&path, opts).expect("video1 → RegXML");
        let issues = check_audio_mca(&xml, &path, St2067_2Edition::V2016);
        assert!(
            issues.is_empty(),
            "audio MCA pipeline must be silent on video1.mxf (no audio descriptor), got: {:#?}",
            issues
        );
    }

    #[test]
    fn fires_warning_when_rfc5646_spoken_language_missing() {
        // audio1 lacks RFC5646SpokenLanguage — should fire a Warning.
        let (xml, path) = audio1_regxml();
        let issues = check_audio_mca(&xml, &path, St2067_2Edition::V2016);
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("RFC5646SpokenLanguageMissing")),
            "expected RFC5646SpokenLanguageMissing on audio1, got: {:#?}",
            issues
        );
    }

    #[test]
    fn skips_when_no_sound_descriptor() {
        // Video-only RegXML — no audio fields. All audio checks
        // must be silent.
        let xml = r#"<ns1:Preface>
            <ns1:CDCIDescriptor>
                <ns2:SampleRate>24000/1001</ns2:SampleRate>
            </ns1:CDCIDescriptor>
        </ns1:Preface>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/synth.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues.is_empty(),
            "video-only RegXML should produce no audio diagnostics, got: {:#?}",
            issues
        );
    }

    #[test]
    fn skips_when_mga_sound_essence_descriptor_present() {
        // ST 2067-203 SADM/MGA audio uses `MGASoundEssenceDescriptor`
        // instead of `WAVEPCMDescriptor`. The §5.3 WAVE-PCM rules do
        // not apply — firing `SoundDescriptorNotWAVEPCM` (or any of the
        // channel-count / sample-rate cascade) would be a false positive
        // on every valid SADM IMF.
        let xml = r#"<ns1:Preface>
            <ns1:MGASoundEssenceDescriptor>
                <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
                <ns2:ChannelCount>2</ns2:ChannelCount>
                <ns2:SubDescriptors>
                    <ns1:MGAAudioMetadataSubDescriptor/>
                    <ns1:MGASoundfieldGroupLabelSubDescriptor/>
                    <ns1:SADMAudioMetadataSubDescriptor/>
                </ns2:SubDescriptors>
            </ns1:MGASoundEssenceDescriptor>
        </ns1:Preface>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/sadm.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues.is_empty(),
            "MGA/SADM RegXML should produce no audio diagnostics (WAVE PCM rules don't apply), got: {:#?}",
            issues
        );
    }

    #[test]
    fn skips_when_iab_essence_descriptor_present() {
        // ST 2067-201 IAB audio carries an `IABEssenceDescriptor`
        // (+ IABSoundfieldLabelSubDescriptor), not a WAVEPCMDescriptor.
        // Same false-positive class as the SADM case: the §5.3 rules
        // must not fire. Shape mirrors the RegXML emitted for the real
        // Atmos track in test-data/IAB/CompleteIMP. (AUDIT-1.)
        let xml = r#"<ns1:Preface>
            <ns1:IABEssenceDescriptor>
                <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
                <ns2:ChannelCount>0</ns2:ChannelCount>
                <ns2:SubDescriptors>
                    <ns1:IABSoundfieldLabelSubDescriptor>
                        <ns2:MCALinkID>urn:uuid:f3ebd314-3d98-43da-8b01-92de6efb31fc</ns2:MCALinkID>
                        <ns2:MCATagSymbol>IAB</ns2:MCATagSymbol>
                    </ns1:IABSoundfieldLabelSubDescriptor>
                </ns2:SubDescriptors>
            </ns1:IABEssenceDescriptor>
        </ns1:Preface>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/iab.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues.is_empty(),
            "IAB RegXML should produce no §5.3 audio diagnostics (WAVE PCM rules don't apply), got: {:#?}",
            issues
        );
    }

    /// An IAB Preface whose soundfield label carries `items`.
    fn iab_label(items: &str) -> String {
        format!(
            r#"<ns1:Preface><ns1:IABEssenceDescriptor><ns2:SubDescriptors>
            <ns1:IABSoundfieldLabelSubDescriptor>{items}</ns1:IABSoundfieldLabelSubDescriptor>
            </ns2:SubDescriptors></ns1:IABEssenceDescriptor></ns1:Preface>"#
        )
    }

    fn iab_codes(items: &str, four: St377_4Edition) -> Vec<String> {
        super::check_audio_mca(
            &iab_label(items),
            std::path::Path::new("/iab.mxf"),
            St2067_2Edition::V2020,
            four,
        )
        .into_iter()
        .map(|i| i.code)
        .collect()
    }

    const IAB_ITEMS: &str =
        "<ns2:MCALinkID>urn:uuid:f3ebd314-3d98-43da-8b01-92de6efb31fc</ns2:MCALinkID>\
        <ns2:MCATagSymbol>IAB</ns2:MCATagSymbol>\
        <ns2:RFC5646SpokenLanguage>en</ns2:RFC5646SpokenLanguage>\
        <ns2:MCAContent>PRM</ns2:MCAContent><ns2:MCAUseClass>FCMP</ns2:MCAUseClass>";

    /// ST 2067-201 §5.10.1: the ST 377-4 label rules run on the IAB
    /// Soundfield Label (2019 and 2021 cite ST 377-4:2012, 2026 ST 377-4:2021).
    #[test]
    fn st377_4_label_rules_run_on_the_iab_soundfield_label() {
        assert!(iab_codes(IAB_ITEMS, St377_4Edition::V2012).is_empty());
        assert!(iab_codes(IAB_ITEMS, St377_4Edition::V2021).is_empty());
        let bad = "<ns2:MCATagSymbol>5.1</ns2:MCATagSymbol>\
            <ns2:RFC5646SpokenLanguage>en_US</ns2:RFC5646SpokenLanguage>";
        assert_eq!(
            iab_codes(bad, St377_4Edition::V2012),
            [
                "ST377-4:2012:6.3/MCALinkIDMissing",
                "ST377-4:2012:6.3.6/RFC5646SpokenLanguageSyntax",
                "ST377-4:2012:6.3.3/MCATagSymbolSyntax",
            ]
        );
        assert_eq!(
            iab_codes(bad, St377_4Edition::V2021),
            [
                "ST377-4:2021:6.3/MCALinkIDMissing",
                "ST377-4:2021:6.3.6/RFC5646SpokenLanguageSyntax",
                "ST377-4:2021:6.3.3/MCATagSymbolSyntax",
            ]
        );
    }

    /// ST 377-4:2021 §6.3.12 to §6.3.21: items that go together. None of
    /// them is in ST 377-4:2012.
    #[test]
    fn st377_4_2021_item_pairs_are_checked_in_2021_only() {
        let without = |item: &str| {
            IAB_ITEMS
                .split("<ns2:")
                .filter(|s| !s.is_empty() && !s.starts_with(item))
                .map(|s| format!("<ns2:{s}"))
                .collect::<String>()
        };
        // A null (empty) spoken language counts as absent for §6.3.19.
        let null = format!(
            "{}<ns2:RFC5646SpokenLanguage></ns2:RFC5646SpokenLanguage>\
             <ns2:MCASpokenLanguageAttribute>ORIGINAL</ns2:MCASpokenLanguageAttribute>",
            without("RFC5646SpokenLanguage")
        );
        assert!(iab_codes(&null, St377_4Edition::V2021)
            .contains(&"ST377-4:2021:6.3.19/SpokenLanguageAttributeWithoutLanguage".to_string()));
        let cases: [(String, &str); 8] = [
            (
                format!("{IAB_ITEMS}<ns2:MCAPartitionKind>REEL</ns2:MCAPartitionKind>"),
                "ST377-4:2021:6.3.12/MCAPartitionNumberKindUnpaired",
            ),
            (
                format!("{IAB_ITEMS}<ns2:MCAPartitionNumber>3</ns2:MCAPartitionNumber>"),
                "ST377-4:2021:6.3.12/MCAPartitionNumberKindUnpaired",
            ),
            (
                without("MCAUseClass"),
                "ST377-4:2021:6.3.15/MCAContentWithoutUseClass",
            ),
            (
                without("MCAContent"),
                "ST377-4:2021:6.3.16/MCAUseClassWithoutContent",
            ),
            (
                format!(
                    "{}<ns2:MCASpokenLanguageAttribute>ORIGINAL</ns2:MCASpokenLanguageAttribute>",
                    without("RFC5646SpokenLanguage")
                ),
                "ST377-4:2021:6.3.19/SpokenLanguageAttributeWithoutLanguage",
            ),
            (
                format!(
                    "{}<ns2:RFC5646AdditionalSpokenLanguages>fr</ns2:RFC5646AdditionalSpokenLanguages>",
                    without("RFC5646SpokenLanguage")
                ),
                "ST377-4:2021:6.3.20/AdditionalSpokenLanguagesWithoutLanguage",
            ),
            (
                format!("{IAB_ITEMS}<ns2:RFC5646AdditionalSpokenLanguages>fr en_US</ns2:RFC5646AdditionalSpokenLanguages>"),
                "ST377-4:2021:6.3.20/AdditionalSpokenLanguagesSyntax",
            ),
            (
                format!("{IAB_ITEMS}<ns2:MCAAdditionalLanguageAttributes>ORIGINAL</ns2:MCAAdditionalLanguageAttributes>"),
                "ST377-4:2021:6.3.21/AdditionalLanguageAttributesWithoutLanguages",
            ),
        ];
        for (items, code) in &cases {
            assert_eq!(iab_codes(items, St377_4Edition::V2021), [*code], "{items}");
            assert!(
                iab_codes(items, St377_4Edition::V2012).is_empty(),
                "{items}"
            );
        }
        // Read as one attribute per additional language: a warning.
        let counted = format!(
            "{IAB_ITEMS}<ns2:RFC5646AdditionalSpokenLanguages>fr\tde</ns2:RFC5646AdditionalSpokenLanguages>\
             <ns2:MCAAdditionalLanguageAttributes>ORIGINAL</ns2:MCAAdditionalLanguageAttributes>"
        );
        let issues = super::check_audio_mca(
            &iab_label(&counted),
            std::path::Path::new("/iab.mxf"),
            St2067_2Edition::V2020,
            St377_4Edition::V2021,
        );
        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].code,
            "ST377-4:2021:6.3.21/AdditionalLanguageAttributesCount"
        );
        assert_eq!(issues[0].severity, crate::diagnostics::Severity::Warning);
        let paired = format!(
            "{IAB_ITEMS}<ns2:MCAPartitionKind>REEL</ns2:MCAPartitionKind>\
             <ns2:MCAPartitionNumber>3</ns2:MCAPartitionNumber>\
             <ns2:MCASpokenLanguageAttribute>ORIGINAL</ns2:MCASpokenLanguageAttribute>\
             <ns2:RFC5646AdditionalSpokenLanguages> fr de-AT </ns2:RFC5646AdditionalSpokenLanguages>\
             <ns2:MCAAdditionalLanguageAttributes>DUBBED ORIGINAL</ns2:MCAAdditionalLanguageAttributes>"
        );
        assert!(iab_codes(&paired, St377_4Edition::V2021).is_empty());
    }

    #[test]
    fn real_iab_fixture_produces_no_wave_pcm_false_positive() {
        // End-to-end against the real Atmos MXF from the IAB CompleteIMP
        // corpus package.
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/IAB/CompleteIMP/meridian_2398_Atmos_20190603_first10s.mxf");
        if !path.exists() {
            // Corpus MXFs are fetched via scripts/fetch-test-data.sh —
            // skip quietly when absent (same convention as the other
            // fixture-gated tests), but never in CI, which fetches them.
            assert!(
                std::env::var_os("CI").is_none(),
                "fixture {} is missing in CI",
                path.display()
            );
            return;
        }
        let xml = parse_mxf_to_regxml(
            &path,
            regxml::MxfFragmentOptions {
                partition: regxml::PartitionTarget::Header,
                ..Default::default()
            },
        )
        .expect("IAB Atmos MXF → RegXML");
        let issues = check_audio_mca(&xml, &path, St2067_2Edition::V2016);
        assert!(
            !issues
                .iter()
                .any(|i| i.code.contains("SoundDescriptorNotWAVEPCM")),
            "IAB essence must not fire SoundDescriptorNotWAVEPCM: {issues:#?}"
        );
    }

    /// Codes that must be gated off on ST 2067-204 ADM tracks (§5.4.1
    /// prohibits the plain MCA sub-descriptors they check for).
    fn mca_label_codes(
        issues: &[crate::diagnostics::ValidationIssue],
    ) -> Vec<&crate::diagnostics::ValidationIssue> {
        issues
            .iter()
            .filter(|i| {
                i.code.contains("ChannelLabelCountMismatch")
                    || i.code.contains("SoundFieldGroupLabelCount")
                    || i.code.contains("MCAChannelIDMissing")
                    || i.code.contains("MCALinkIDMissing")
                    || i.code.contains("SoundfieldGroupLinkIDMismatch")
            })
            .collect()
    }

    #[test]
    fn adm_channel_assignment_label_skips_mca_subdescriptor_rules() {
        // ST 2067-204 ADM audio (AUDIT-8): the WAVEPCMDescriptor carries
        // the ST 2131 ADM audio-labeling framework label in
        // ChannelAssignment (as the Fraunhofer ST 2067-204 corpus does:
        // urn:smpte:ul:060e2b34.0401010d.04020210.05010000, empty
        // SubDescriptors). -204 §5.4.1 prohibits plain
        // AudioChannelLabelSubDescriptors on such files, so the
        // §5.3.6.2/.3 + ST 377-4 rules must not fire.
        let xml = r#"<ns1:Preface>
            <ns1:WAVEPCMDescriptor>
                <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
                <ns2:QuantizationBits>24</ns2:QuantizationBits>
                <ns2:ChannelCount>5</ns2:ChannelCount>
                <ns2:ChannelAssignment>urn:smpte:ul:060e2b34.0401010d.04020210.05010000</ns2:ChannelAssignment>
                <ns2:RFC5646SpokenLanguage>en</ns2:RFC5646SpokenLanguage>
            </ns1:WAVEPCMDescriptor>
        </ns1:Preface>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/adm-label.mxf"),
            St2067_2Edition::V2016,
        );
        let gated = mca_label_codes(&issues);
        assert!(
            gated.is_empty(),
            "ST 2131 ADM ChannelAssignment label must gate off the plain-MCA \
             sub-descriptor rules: {gated:#?}"
        );
    }

    /// ST 2067-204:2026-05 §5.1: an ADM Audio Track File complies with ST
    /// 2067-2:2020 §5.1 and §5.3.2 to §5.3.5 only, so the label items of
    /// §5.3.6.5 (MCATagName, RFC5646SpokenLanguage) are not asked of it;
    /// the same file without the ADM label gets them.
    #[test]
    fn adm_audio_is_not_held_to_the_mca_label_items() {
        let xml = |assignment: &str| {
            format!(
                r#"<ns1:Preface>
            <ns1:WAVEPCMDescriptor>
                <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
                <ns2:QuantizationBits>24</ns2:QuantizationBits>
                <ns2:ChannelCount>1</ns2:ChannelCount>
                <ns2:ChannelAssignment>{assignment}</ns2:ChannelAssignment>
                <ns2:SubDescriptors>
                    <ns1:AudioChannelLabelSubDescriptor>
                        <ns2:MCALinkID>urn:uuid:7b1d4c2f-3a5e-4b9c-8d2f-1e3a4b5c6d70</ns2:MCALinkID>
                    </ns1:AudioChannelLabelSubDescriptor>
                </ns2:SubDescriptors>
            </ns1:WAVEPCMDescriptor>
        </ns1:Preface>"#
            )
        };
        let codes = |x: &str| -> Vec<String> {
            check_audio_mca(x, std::path::Path::new("/adm.mxf"), St2067_2Edition::V2020)
                .into_iter()
                .map(|i| i.code)
                .collect()
        };
        let items = [
            "5.3.6.5/MCATagNameMissing",
            "5.3.6.5/RFC5646SpokenLanguageMissing",
        ];
        let adm = codes(&xml("urn:smpte:ul:060e2b34.0401010d.04020210.05010000"));
        assert!(
            !adm.iter().any(|c| items.iter().any(|i| c.ends_with(i))),
            "{adm:?}"
        );
        let mca = codes(&xml("urn:smpte:ul:060e2b34.0401010d.04020210.04010000"));
        for i in items {
            assert!(mca.iter().any(|c| c.ends_with(i)), "{i}: {mca:?}");
        }
    }

    #[test]
    fn adm_subdescriptor_markers_skip_mca_subdescriptor_rules() {
        // Same ST 2067-204 gate, triggered by the ADM MCA sub-descriptors
        // themselves (ADMSoundfieldGroupLabelSubDescriptor /
        // ADMAudioMetadataSubDescriptor) rather than the ChannelAssignment
        // label value.
        let xml = r#"<ns1:Preface>
            <ns1:WAVEPCMDescriptor>
                <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
                <ns2:QuantizationBits>24</ns2:QuantizationBits>
                <ns2:ChannelCount>5</ns2:ChannelCount>
                <ns2:SubDescriptors>
                    <ns1:ADMSoundfieldGroupLabelSubDescriptor/>
                    <ns1:ADMAudioMetadataSubDescriptor/>
                </ns2:SubDescriptors>
                <ns2:RFC5646SpokenLanguage>en</ns2:RFC5646SpokenLanguage>
            </ns1:WAVEPCMDescriptor>
        </ns1:Preface>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/adm-subdesc.mxf"),
            St2067_2Edition::V2016,
        );
        let gated = mca_label_codes(&issues);
        assert!(
            gated.is_empty(),
            "ADM sub-descriptor markers must gate off the plain-MCA \
             sub-descriptor rules: {gated:#?}"
        );
    }

    #[test]
    fn channel_assignment_without_adm_label_still_fires_mca_rules() {
        // AUDIT-8 under-enforcement regression: ChannelAssignment is
        // mandatory on EVERY audio file (§5.3.4.2), so its presence alone
        // must not disable §5.3.6.2/.3. A WAVE PCM descriptor with a
        // non-ADM ChannelAssignment, no channel labels, and no ADM
        // markers is a plain §5.3.6.2 violation.
        let xml = r#"<ns1:Preface>
            <ns1:WAVEPCMDescriptor>
                <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
                <ns2:QuantizationBits>24</ns2:QuantizationBits>
                <ns2:ChannelCount>2</ns2:ChannelCount>
                <ns2:ChannelAssignment>urn:smpte:ul:060e2b34.0401010d.04020210.04010000</ns2:ChannelAssignment>
            </ns1:WAVEPCMDescriptor>
        </ns1:Preface>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/no-labels-ca.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("ChannelLabelCountMismatch")),
            "unlabeled non-ADM file with ChannelAssignment must fire §5.3.6.2: {issues:#?}"
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("SoundFieldGroupLabelCount")),
            "unlabeled non-ADM file with ChannelAssignment must fire §5.3.6.3: {issues:#?}"
        );
    }

    #[test]
    fn missing_labels_without_channel_assignment_still_fires_mca_rules() {
        // A WAVE PCM descriptor with NEITHER ChannelAssignment NOR
        // channel labels is a plain §5.3.6.2 violation — the MCA
        // labeling rules must fire.
        let xml = r#"<ns1:Preface>
            <ns1:WAVEPCMDescriptor>
                <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>
                <ns2:QuantizationBits>24</ns2:QuantizationBits>
                <ns2:ChannelCount>2</ns2:ChannelCount>
            </ns1:WAVEPCMDescriptor>
        </ns1:Preface>"#;
        let issues = check_audio_mca(
            xml,
            std::path::Path::new("/no-labels.mxf"),
            St2067_2Edition::V2016,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("ChannelLabelCountMismatch")),
            "missing labels with no ChannelAssignment must still fire §5.3.6.2: {issues:#?}"
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("SoundFieldGroupLabelCount")),
            "missing soundfield group must still fire §5.3.6.3: {issues:#?}"
        );
    }

    // ── Per-set MCA label checks (review 2026-11, theme 1) ──────────────

    /// One MCA label sub-descriptor element with the given child items.
    fn label(kind: &str, items: &[(&str, &str)]) -> String {
        let mut s = format!("<ns1:{kind}>");
        for (k, v) in items {
            s.push_str(&format!("<ns2:{k}>{v}</ns2:{k}>"));
        }
        s.push_str(&format!("</ns1:{kind}>"));
        s
    }

    /// A WAVEPCMDescriptor (48 kHz, 24 bit, Table 5 ChannelAssignment)
    /// whose SubDescriptors are `subs`, in that order.
    fn wave(channel_count: u32, subs: &[String]) -> String {
        format!(
            "<ns1:Preface><ns1:WAVEPCMDescriptor>\
             <ns2:AudioSampleRate>48000/1</ns2:AudioSampleRate>\
             <ns2:QuantizationBits>24</ns2:QuantizationBits>\
             <ns2:ChannelCount>{channel_count}</ns2:ChannelCount>\
             <ns2:ChannelAssignment>urn:smpte:ul:060e2b34.0401010d.04020210.04010000</ns2:ChannelAssignment>\
             <ns2:ContainerFormat>urn:smpte:ul:060e2b34.04010101.0d010301.02060200</ns2:ContainerFormat>\
             <ns2:RFC5646SpokenLanguage>en</ns2:RFC5646SpokenLanguage>\
             <ns2:SubDescriptors>{}</ns2:SubDescriptors>\
             </ns1:WAVEPCMDescriptor></ns1:Preface>",
            subs.concat()
        )
    }

    const SG: &str = "urn:uuid:a7c2e9f5-9c0a-4465-8a71-92db546928af";
    const GG: &str = "urn:uuid:99999999-0000-4000-8000-000000000099";
    const CH1: &str = "urn:uuid:bc2418a9-4652-4fde-a24c-60e7ddc0d9e5";
    const CH2: &str = "urn:uuid:11372bc6-a0b7-49f7-b9a9-056f3baaf79f";

    /// An MCA Label Dictionary ID outside the ST 2067-8 range, which no
    /// table rule compares.
    const DICT: &str = "urn:smpte:ul:060e2b34.0401010d.0f010101.00000000";

    fn chan(link: &str, id: u32, sym: &str) -> String {
        let id = id.to_string();
        label(
            "AudioChannelLabelSubDescriptor",
            &[
                ("MCALinkID", link),
                ("MCALabelDictionaryID", DICT),
                ("MCATagSymbol", sym),
                ("MCATagName", sym),
                ("SoundfieldGroupLinkID", SG),
                ("MCAChannelID", &id),
            ],
        )
    }

    fn sg(link: &str, extra: &[(&str, &str)]) -> String {
        let mut items = vec![("MCALinkID", link)];
        if !extra.iter().any(|(k, _)| *k == "MCALabelDictionaryID") {
            items.push(("MCALabelDictionaryID", DICT));
        }
        items.extend_from_slice(&[
            ("MCATagSymbol", "sgST"),
            ("MCATagName", "Standard Stereo"),
            ("MCATitle", "T"),
            ("MCATitleVersion", "V"),
            ("MCAAudioContentKind", "PRM"),
            ("MCAAudioElementKind", "FCMP"),
        ]);
        items.extend_from_slice(extra);
        label("SoundfieldGroupLabelSubDescriptor", &items)
    }

    fn gosg(items: &[(&str, &str)]) -> String {
        label("GroupOfSoundfieldGroupsLabelSubDescriptor", items)
    }

    fn full_gosg() -> String {
        gosg(&[
            ("MCALinkID", GG),
            ("MCALabelDictionaryID", DICT),
            ("MCATagSymbol", "ggMPg"),
            ("MCATagName", "Main Program"),
            ("MCATitle", "T"),
            ("MCATitleVersion", "V"),
            ("MCAAudioContentKind", "PRM"),
            ("MCAAudioElementKind", "FCMP"),
        ])
    }

    fn codes(issues: &[ValidationIssue]) -> Vec<String> {
        issues.iter().map(|i| i.code.clone()).collect()
    }

    fn has(issues: &[ValidationIssue], needle: &str) -> bool {
        issues.iter().any(|i| i.code.contains(needle))
    }

    fn errors(issues: &[ValidationIssue]) -> Vec<&ValidationIssue> {
        issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .collect()
    }

    /// `rel` is a path under test-data; `dir/*suffix` picks the file in
    /// `dir` whose name ends with `suffix`.
    fn real_regxml(rel: &str) -> Option<(String, PathBuf)> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-data");
        // With no match the path is `rel` as given, which does not exist.
        let path = match rel.split_once("/*") {
            Some((dir, suffix)) => std::fs::read_dir(root.join(dir))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .find(|p| p.to_string_lossy().ends_with(suffix))
                .unwrap_or_else(|| root.join(rel)),
            None => root.join(rel),
        };
        if !path.exists() {
            // Corpus MXFs come from scripts/fetch-test-data.sh.
            assert!(
                std::env::var_os("CI").is_none(),
                "fixture {} is missing in CI",
                path.display()
            );
            return None;
        }
        let xml = parse_mxf_to_regxml(
            &path,
            regxml::MxfFragmentOptions {
                partition: regxml::PartitionTarget::Header,
                ..Default::default()
            },
        )
        .expect("MXF → RegXML");
        Some((xml, path))
    }

    /// K1: asdcplib / DaVinci write the channel labels before the
    /// SoundfieldGroup. The group's MCALinkID is its own, not the first
    /// MCALinkID in the document.
    #[test]
    fn channels_before_soundfield_group_do_not_fire_link_mismatch() {
        let xml = wave(2, &[chan(CH1, 1, "chL"), chan(CH2, 2, "chR"), sg(SG, &[])]);
        let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
        assert!(errors(&issues).is_empty(), "{issues:#?}");
    }

    /// K1 on real material: MERIDIAN ENG-51 lists six channel labels and
    /// then the SoundfieldGroup (MCALinkID a7c2e9f5…), which every
    /// channel references.
    #[test]
    fn meridian_audio_has_no_link_id_mismatch() {
        let Some((xml, path)) = real_regxml("MERIDIAN_161006/*161006_ENG-51_00.mxf") else {
            return;
        };
        let issues = check_audio_mca(&xml, &path, St2067_2Edition::V2016);
        assert!(errors(&issues).is_empty(), "{issues:#?}");
    }

    /// K1, other direction: a channel that references an id no
    /// SoundfieldGroup carries still fires, whatever the order.
    #[test]
    fn link_to_unknown_soundfield_group_fires_after_the_group_too() {
        let bad = label(
            "AudioChannelLabelSubDescriptor",
            &[
                ("MCALinkID", CH2),
                ("MCATagSymbol", "chR"),
                ("MCATagName", "Right"),
                ("SoundfieldGroupLinkID", GG),
                ("MCAChannelID", "2"),
            ],
        );
        let xml = wave(2, &[sg(SG, &[]), chan(CH1, 1, "chL"), bad]);
        let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
        let hits: Vec<_> = issues
            .iter()
            .filter(|i| i.code.contains("SoundfieldGroupLinkIDMismatch"))
            .collect();
        assert_eq!(hits.len(), 1, "{issues:#?}");
        assert!(hits[0].full_text().contains(GG), "{hits:#?}");
    }

    /// M16: a GroupOfSoundfieldGroups label's MCALinkID must not hide a
    /// channel label without one.
    #[test]
    fn gosg_link_id_does_not_hide_a_channel_without_one() {
        let no_link = label(
            "AudioChannelLabelSubDescriptor",
            &[
                ("MCATagSymbol", "chR"),
                ("MCATagName", "Right"),
                ("SoundfieldGroupLinkID", SG),
                ("MCAChannelID", "2"),
            ],
        );
        let xml = wave(
            2,
            &[
                chan(CH1, 1, "chL"),
                no_link,
                sg(SG, &[("GroupOfSoundfieldGroupsLinkID", GG)]),
                full_gosg(),
            ],
        );
        let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
        assert!(has(&issues, "MCALinkIDMissing"), "{:#?}", codes(&issues));
    }

    /// ST 377-4 §6.3 Table 3 (2012 and 2021): every label carries an MCA
    /// Label Dictionary ID and an MCA Tag Symbol; one finding per item,
    /// naming at most five labels.
    #[test]
    fn st377_4_labels_carry_a_dictionary_id_and_a_tag_symbol() {
        let without = |item: &str, s: String| {
            s.replace(&format!("<ns2:{item}>"), "<ns2:X>")
                .replace(&format!("</ns2:{item}>"), "</ns2:X>")
        };
        let xml = wave(
            2,
            &[
                without("MCALabelDictionaryID", chan(CH1, 1, "chL")),
                chan(CH2, 2, "chR"),
                without("MCATagSymbol", sg(SG, &[])),
            ],
        );
        for (four, ed) in [
            (St377_4Edition::V2012, "2012"),
            (St377_4Edition::V2021, "2021"),
        ] {
            let issues =
                super::check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2020, four);
            let found: Vec<(String, String)> = issues
                .iter()
                .filter(|i| {
                    i.code.contains("/MCALabelDictionaryIDMissing")
                        || i.code.contains("/MCATagSymbolMissing")
                })
                .map(|i| (i.code.clone(), i.message.clone()))
                .collect();
            assert_eq!(
                found,
                [
                    (
                        format!("ST377-4:{ed}:6.3/MCALabelDictionaryIDMissing"),
                        "An audio label of this track file has no MCA Dictionary ID.".to_string()
                    ),
                    (
                        format!("ST377-4:{ed}:6.3/MCATagSymbolMissing"),
                        "An audio label of this track file has no MCA Tag Symbol.".to_string()
                    ),
                ],
                "{issues:#?}"
            );
        }
        // Seven channels without one: one finding, five named.
        let chans: Vec<String> = (1..=7)
            .map(|n| {
                without(
                    "MCALabelDictionaryID",
                    chan(
                        &format!("urn:uuid:00000000-0000-4000-8000-00000000000{n}"),
                        n,
                        &format!("ch{n}"),
                    ),
                )
            })
            .chain([sg(SG, &[])])
            .collect();
        let issues = check_audio_mca(
            &wave(7, &chans),
            Path::new("/synth.mxf"),
            St2067_2Edition::V2020,
        );
        let hits: Vec<&ValidationIssue> = issues
            .iter()
            .filter(|i| i.code == "ST377-4:2012:6.3/MCALabelDictionaryIDMissing")
            .collect();
        assert_eq!(hits.len(), 1, "{issues:#?}");
        assert!(hits[0].full_text().contains("and 2 more"), "{hits:#?}");
        assert!(hits[0].message.starts_with("7 audio labels"), "{hits:#?}");
        // A soundfield group label without a Tag Symbol, under 2021.
        let xml = wave(
            2,
            &[
                chan(CH1, 1, "chL"),
                chan(CH2, 2, "chR"),
                without("MCATagSymbol", sg(SG, &[])),
            ],
        );
        let issues = super::check_audio_mca(
            &xml,
            Path::new("/synth.mxf"),
            St2067_2Edition::V2020,
            St377_4Edition::V2021,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code == "ST377-4:2021:6.3/MCATagSymbolMissing"),
            "{issues:#?}"
        );
    }

    /// R17 (working-group issue #44): a GoSG on PCM audio is allowed and
    /// produces no link errors.
    #[test]
    fn gosg_on_pcm_audio_is_clean() {
        let xml = wave(
            2,
            &[
                chan(CH1, 1, "chL"),
                chan(CH2, 2, "chR"),
                sg(SG, &[("GroupOfSoundfieldGroupsLinkID", GG)]),
                full_gosg(),
            ],
        );
        let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
        assert!(errors(&issues).is_empty(), "{issues:#?}");
    }

    /// L3: a SoundfieldGroup no channel label references.
    #[test]
    fn flags_unreferenced_soundfield_group() {
        let orphan = "urn:uuid:0524bd7c-0000-4000-8000-000000000001";
        let xml = wave(
            2,
            &[
                chan(CH1, 1, "chL"),
                chan(CH2, 2, "chR"),
                sg(SG, &[]),
                sg(orphan, &[]),
            ],
        );
        let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
        let hits: Vec<_> = issues
            .iter()
            .filter(|i| i.code.contains("SoundfieldGroupUnreferenced"))
            .collect();
        assert_eq!(hits.len(), 1, "{:#?}", codes(&issues));
        assert!(hits[0].full_text().contains(orphan));
        assert!(
            hits[0].code.starts_with("ST377-4:2012:5.1.2/"),
            "{}",
            hits[0].code
        );
        let issues = super::check_audio_mca(
            &xml,
            Path::new("/synth.mxf"),
            St2067_2Edition::V2016,
            St377_4Edition::V2021,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code == "ST377-4:2021:5.1.2.1/SoundfieldGroupUnreferenced"),
            "{:#?}",
            codes(&issues)
        );
    }

    /// M12: two labels in one file sharing an MCALinkID.
    #[test]
    fn flags_duplicate_mca_link_id() {
        let xml = wave(2, &[chan(CH1, 1, "chL"), chan(CH1, 2, "chR"), sg(SG, &[])]);
        let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
        let hits: Vec<_> = issues
            .iter()
            .filter(|i| i.code.contains("MCALinkIDNotUnique"))
            .collect();
        assert_eq!(hits.len(), 1, "{:#?}", codes(&issues));
        assert!(hits[0].code.starts_with("ST377-4:2012:6.3.2/"));
    }

    /// M13: MCA Tag Symbol is 2 to 8 alphanumeric characters, alpha first.
    #[test]
    fn flags_malformed_mca_tag_symbol() {
        for bad in ["L", "5.1", "c51x5678z", "ch L", "1ch"] {
            let xml = wave(2, &[chan(CH1, 1, bad), chan(CH2, 2, "chR"), sg(SG, &[])]);
            let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
            assert!(
                issues
                    .iter()
                    .any(|i| i.code.starts_with("ST377-4:2012:6.3.3/MCATagSymbolSyntax")),
                "'{bad}' must fire: {:#?}",
                codes(&issues)
            );
        }
        for good in ["cL", "chLFE", "sg51", "ggMPg", "IAB", "c5678901"] {
            let xml = wave(2, &[chan(CH1, 1, good), chan(CH2, 2, "chR"), sg(SG, &[])]);
            let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
            assert!(
                !has(&issues, "MCATagSymbolSyntax"),
                "'{good}' is well-formed: {:#?}",
                codes(&issues)
            );
        }
    }

    /// ST 377-4 §6.3.6: the spoken language of a label is an RFC 5646
    /// tag; a malformed one is an Error under 2012 and a Warning under
    /// 2021, which states it without a shall.
    #[test]
    fn flags_malformed_spoken_language() {
        let xml = |lang: &str| {
            wave(
                2,
                &[
                    chan(CH1, 1, "chL"),
                    chan(CH2, 2, "chR"),
                    sg(SG, &[("RFC5646SpokenLanguage", lang)]),
                ],
            )
        };
        for bad in ["en_US", "e", "en--US", "toolongtag-x"] {
            let issues =
                check_audio_mca(&xml(bad), Path::new("/synth.mxf"), St2067_2Edition::V2016);
            let hit = issues
                .iter()
                .find(|i| i.code == "ST377-4:2012:6.3.6/RFC5646SpokenLanguageSyntax");
            assert!(hit.is_some(), "'{bad}' must fire: {:#?}", codes(&issues));
            assert_eq!(hit.unwrap().severity, Severity::Error);
            let issues = super::check_audio_mca(
                &xml(bad),
                Path::new("/synth.mxf"),
                St2067_2Edition::V2020,
                St377_4Edition::V2021,
            );
            let hit = issues
                .iter()
                .find(|i| i.code == "ST377-4:2021:6.3.6/RFC5646SpokenLanguageSyntax");
            assert!(hit.is_some(), "'{bad}' must fire: {:#?}", codes(&issues));
            assert_eq!(hit.unwrap().severity, Severity::Warning);
        }
        for good in ["en", "en-US", "de-CH-1996", "zh-Hant-TW", "x-private"] {
            let issues =
                check_audio_mca(&xml(good), Path::new("/synth.mxf"), St2067_2Edition::V2016);
            assert!(
                !has(&issues, "RFC5646SpokenLanguageSyntax"),
                "'{good}' is well-formed: {:#?}",
                codes(&issues)
            );
        }
    }

    /// §5.3.4.2: the Channel Assignment item shall be present.
    #[test]
    fn flags_missing_channel_assignment() {
        let xml = wave(2, &[chan(CH1, 1, "chL"), chan(CH2, 2, "chR"), sg(SG, &[])]).replace(
            "<ns2:ChannelAssignment>urn:smpte:ul:060e2b34.0401010d.04020210.04010000</ns2:ChannelAssignment>",
            "",
        );
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.3.4.2/ChannelAssignmentMissing",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.3.4.2/ChannelAssignmentMissing",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.3.4.2/ChannelAssignmentMissing",
            ),
        ] {
            let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), ed);
            assert!(
                issues.iter().any(|i| i.code == code),
                "{code}: {:#?}",
                codes(&issues)
            );
        }
    }

    /// §5.3.6.5 Table 7: every channel label carries a
    /// SoundfieldGroupLinkID.
    #[test]
    fn flags_channel_label_without_soundfield_group_link() {
        let unlinked = label(
            "AudioChannelLabelSubDescriptor",
            &[
                ("MCALinkID", CH2),
                ("MCATagSymbol", "chR"),
                ("MCATagName", "chR"),
                ("MCAChannelID", "2"),
            ],
        );
        let xml = wave(2, &[chan(CH1, 1, "chL"), unlinked, sg(SG, &[])]);
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.3.6.5/SoundfieldGroupLinkIDMissing",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.3.6.5/SoundfieldGroupLinkIDMissing",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.3.6.5/SoundfieldGroupLinkIDMissing",
            ),
        ] {
            let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), ed);
            assert!(
                issues.iter().any(|i| i.code == code),
                "{code}: {:#?}",
                codes(&issues)
            );
        }
    }

    fn sg_without_title() -> String {
        label(
            "SoundfieldGroupLabelSubDescriptor",
            &[
                ("MCALinkID", SG),
                ("MCATagSymbol", "sgST"),
                ("MCATagName", "Standard Stereo"),
                ("MCATitleVersion", "V"),
                ("MCAAudioContentKind", "PRM"),
                ("MCAAudioElementKind", "FCMP"),
            ],
        )
    }

    /// H26 (a): MCATitleVersion alone must not satisfy MCATitle.
    #[test]
    fn mca_title_version_does_not_satisfy_mca_title() {
        let xml = wave(
            2,
            &[chan(CH1, 1, "chL"), chan(CH2, 2, "chR"), sg_without_title()],
        );
        let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
        assert!(
            has(&issues, "/SoundfieldGroupMissingMCATitle")
                && !has(&issues, "SoundfieldGroupMissingMCATitleVersion"),
            "{:#?}",
            codes(&issues)
        );
    }

    /// A SoundfieldGroup with an MCATitle but no MCATitleVersion is
    /// reported (ST 2067-2 Table 7).
    #[test]
    fn soundfield_group_without_mca_title_version_is_reported() {
        let sg = label(
            "SoundfieldGroupLabelSubDescriptor",
            &[
                ("MCALinkID", SG),
                ("MCATagSymbol", "sgST"),
                ("MCATagName", "Standard Stereo"),
                ("MCATitle", "Title"),
                ("MCAAudioContentKind", "PRM"),
                ("MCAAudioElementKind", "FCMP"),
            ],
        );
        let xml = wave(2, &[chan(CH1, 1, "chL"), chan(CH2, 2, "chR"), sg]);
        let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
        assert!(
            issues
                .iter()
                .any(|i| i.is(&st2067_2::SoundfieldGroupMissingMCATitleVersion)),
            "{:#?}",
            codes(&issues)
        );
    }

    /// A sound descriptor that is not a Wave Audio Essence Descriptor is
    /// reported (ST 2067-2 §5.3.4.1); its subclass, the AES3 Audio
    /// Essence Descriptor, is not.
    #[test]
    fn sound_descriptor_that_is_not_wave_pcm_is_reported() {
        let base = wave(2, &[chan(CH1, 1, "chL"), chan(CH2, 2, "chR")]);
        let xml = base.replace("WAVEPCMDescriptor", "SoundDescriptor");
        let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
        assert!(
            issues
                .iter()
                .any(|i| i.is(&st2067_2::SoundDescriptorNotWAVEPCM)),
            "{:#?}",
            codes(&issues)
        );
        let aes3 = base.replace("WAVEPCMDescriptor", "AES3PCMDescriptor");
        let issues = check_audio_mca(&aes3, Path::new("/synth.mxf"), St2067_2Edition::V2016);
        assert!(
            !issues
                .iter()
                .any(|i| i.is(&st2067_2::SoundDescriptorNotWAVEPCM)),
            "{:#?}",
            codes(&issues)
        );
        assert_eq!(
            codes(&issues),
            codes(&check_audio_mca(
                &base,
                Path::new("/synth.mxf"),
                St2067_2Edition::V2016
            )),
            "an AES3 descriptor gets the checks of a WAVE PCM one"
        );
    }

    /// H26 (b): the items are checked on the SoundfieldGroup itself, so
    /// another label carrying MCATitle does not satisfy it.
    #[test]
    fn table7_items_are_checked_per_soundfield_group() {
        // The GoSG carries MCATitle; the SoundfieldGroup does not.
        let xml = wave(
            2,
            &[
                chan(CH1, 1, "chL"),
                chan(CH2, 2, "chR"),
                label(
                    "SoundfieldGroupLabelSubDescriptor",
                    &[
                        ("MCALinkID", SG),
                        ("MCATagSymbol", "sgST"),
                        ("MCATagName", "Standard Stereo"),
                        ("MCATitleVersion", "V"),
                        ("MCAAudioContentKind", "PRM"),
                        ("MCAAudioElementKind", "FCMP"),
                        ("GroupOfSoundfieldGroupsLinkID", GG),
                    ],
                ),
                full_gosg(),
            ],
        );
        let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), St2067_2Edition::V2016);
        assert!(
            issues
                .iter()
                .any(|i| i.code.ends_with("/SoundfieldGroupMissingMCATitle")),
            "{:#?}",
            codes(&issues)
        );
    }

    /// H26 (c): GoSG Table 7 items and MCA Tag Name on every label.
    #[test]
    fn flags_gosg_table7_items_and_missing_tag_name() {
        let ch_no_name = label(
            "AudioChannelLabelSubDescriptor",
            &[
                ("MCALinkID", CH2),
                ("MCATagSymbol", "chR"),
                ("SoundfieldGroupLinkID", SG),
                ("MCAChannelID", "2"),
            ],
        );
        let xml = wave(
            2,
            &[
                chan(CH1, 1, "chL"),
                ch_no_name,
                sg(SG, &[("GroupOfSoundfieldGroupsLinkID", GG)]),
                gosg(&[("MCALinkID", GG), ("MCATagSymbol", "ggMPg")]),
            ],
        );
        for ed in [
            St2067_2Edition::V2013,
            St2067_2Edition::V2016,
            St2067_2Edition::V2020,
        ] {
            let issues = check_audio_mca(&xml, Path::new("/synth.mxf"), ed);
            for item in [
                "MCATitle",
                "MCATitleVersion",
                "MCAAudioContentKind",
                "MCAAudioElementKind",
            ] {
                let code = format!(
                    "ST2067-2:{}:5.3.6.5/GroupOfSoundfieldGroupsMissing{item}",
                    ed.label()
                );
                assert!(
                    issues.iter().any(|i| i.code == code),
                    "{code}: {:#?}",
                    codes(&issues)
                );
            }
            // The channel without MCATagName and the GoSG without one.
            let tag_name = issues
                .iter()
                .filter(|i| i.code.ends_with("5.3.6.5/MCATagNameMissing"))
                .count();
            assert_eq!(tag_name, 2, "{:#?}", codes(&issues));
        }
    }

    /// M15: ST 2067-201 Annex C makes the IAB Soundfield Label an
    /// MCALabelSubDescriptor; its MCALinkID is required (ST 377-4 Table 3).
    #[test]
    fn iab_soundfield_label_without_mca_link_id_fires() {
        let xml = r#"<ns1:Preface><ns1:IABEssenceDescriptor>
            <ns2:SubDescriptors>
                <ns1:IABSoundfieldLabelSubDescriptor>
                    <ns2:MCALabelDictionaryID>urn:smpte:ul:060e2b34.0401010d.03020221.00000000</ns2:MCALabelDictionaryID>
                    <ns2:MCATagSymbol>IAB</ns2:MCATagSymbol>
                </ns1:IABSoundfieldLabelSubDescriptor>
            </ns2:SubDescriptors>
        </ns1:IABEssenceDescriptor></ns1:Preface>"#;
        let issues = super::check_audio_mca(
            xml,
            Path::new("/iab.mxf"),
            St2067_2Edition::V2020,
            St377_4Edition::V2021,
        );
        assert!(
            issues
                .iter()
                .any(|i| i.code == "ST377-4:2021:6.3/MCALinkIDMissing"),
            "{:#?}",
            codes(&issues)
        );
        // The WAVE PCM rules stay off for IAB essence.
        assert!(!has(&issues, "ST2067-2"), "{:#?}", codes(&issues));
    }

    /// M15 on real material: the IAB CompleteIMP label carries its
    /// MCALinkID, so nothing fires.
    #[test]
    fn real_iab_label_passes_st377_4_label_rules() {
        let Some((xml, path)) =
            real_regxml("IAB/CompleteIMP/meridian_2398_Atmos_20190603_first10s.mxf")
        else {
            return;
        };
        let issues = check_audio_mca(&xml, &path, St2067_2Edition::V2016);
        assert!(issues.is_empty(), "{issues:#?}");
    }

    // ── H25: ST 2067-2 §6.2.1 / §6.3.2 across track files ───────────────

    const HT_AUDIO: &str = "b285d8f3-0294-4207-8ea8-4f0b72314213";
    const OTHER_AUDIO: &str = "0eb3d1b9-0000-4000-8000-0000000000a2";

    /// The HT/IMP CPL with a second Resource appended to its one
    /// MainAudioSequence, referencing track file `second`.
    fn ht_cpl_with_second_audio_resource(second: &str) -> Option<crate::cpl::CompositionPlaylist> {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-data/HT/IMP");
        let cpl_path = std::fs::read_dir(&dir)
            .ok()?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("CPL_"))
            })?;
        let xml = std::fs::read_to_string(cpl_path).ok()?;
        let extra = format!(
            "<Resource xsi:type=\"TrackFileResourceType\">\
             <Id>urn:uuid:5b7e0c1d-0000-4000-8000-000000000001</Id>\
             <EditRate>48000 1</EditRate><IntrinsicDuration>64064</IntrinsicDuration>\
             <SourceEncoding>urn:uuid:9ba0f02b-24aa-4ba8-b2e5-72fbc15ca960</SourceEncoding>\
             <TrackFileId>urn:uuid:{second}</TrackFileId></Resource>"
        );
        let mut parts = xml.splitn(2, "</ResourceList>\n        </cc:MainAudioSequence>");
        let (head, tail) = (parts.next()?, parts.next()?);
        let xml = format!("{head}{extra}</ResourceList>\n        </cc:MainAudioSequence>{tail}");
        Some(crate::cpl::parse_cpl(&xml).expect("edited HT CPL parses"))
    }

    fn summary_of(rel: &str) -> Option<AudioEssenceSummary> {
        let (xml, _) = real_regxml(rel)?;
        Some(audio_essence_summary(&xml).expect("WAVE PCM audio"))
    }

    fn uuid(s: &str) -> crate::assetmap::ImfUuid {
        crate::assetmap::ImfUuid(uuid::Uuid::parse_str(s).unwrap())
    }

    /// §6.3.2: a stereo and a 5.1 track file in one Audio Virtual Track.
    #[test]
    fn flags_audio_virtual_track_mixing_label_sets() {
        let (Some(cpl), Some(stereo), Some(surround)) = (
            ht_cpl_with_second_audio_resource(OTHER_AUDIO),
            summary_of("HT/IMP/AUDIO_b285d8f3-0294-4207-8ea8-4f0b72314213.mxf"),
            summary_of("MERIDIAN_161006/*161006_ENG-51_00.mxf"),
        ) else {
            return;
        };
        // Control: the same stereo file twice is consistent.
        let same: HashMap<_, _> = [
            (uuid(HT_AUDIO), stereo.clone()),
            (uuid(OTHER_AUDIO), stereo.clone()),
        ]
        .into();
        let issues = check_composition_audio(&cpl, &same, St2067_2Edition::V2020);
        assert!(issues.is_empty(), "{issues:#?}");

        let mixed: HashMap<_, _> = [(uuid(HT_AUDIO), stereo), (uuid(OTHER_AUDIO), surround)].into();
        let issues = check_composition_audio(&cpl, &mixed, St2067_2Edition::V2020);
        assert_eq!(
            codes(&issues),
            vec!["ST2067-2:2020:6.3.2/AudioVirtualTrackLabelsDiffer".to_string()],
            "{issues:#?}"
        );
    }

    /// §6.3.2: two reels written by tools that differ only in the UL
    /// registry-version byte (byte 8) carry the same labels — no finding.
    /// A really different label still fires.
    #[test]
    fn audio_virtual_track_labels_ignore_ul_version_byte() {
        let (Some(cpl), Some(stereo)) = (
            ht_cpl_with_second_audio_resource(OTHER_AUDIO),
            summary_of("HT/IMP/AUDIO_b285d8f3-0294-4207-8ea8-4f0b72314213.mxf"),
        ) else {
            return;
        };
        // Rewrite byte 8 of every label's UL to a different version.
        let mut reel2 = stereo.clone();
        assert!(!reel2.labels.is_empty());
        for (_, id) in &mut reel2.labels {
            let s = id.as_mut().expect("HT labels carry a dictionary ID");
            let b = parse_ul_bytes(s).expect("dictionary ID is a UL");
            let v = if b[7] == 0x0d { 0x0e } else { 0x0d };
            // urn:smpte:ul:XXXXXXXX.XXXXXX|VV| — byte 8 is chars 28..30.
            assert_eq!(&s[..13], "urn:smpte:ul:");
            s.replace_range(28..30, &format!("{v:02x}"));
            assert_eq!(parse_ul_bytes(s).unwrap()[7], v);
        }
        assert_ne!(reel2.labels, stereo.labels);
        let files: HashMap<_, _> = [
            (uuid(HT_AUDIO), stereo.clone()),
            (uuid(OTHER_AUDIO), reel2.clone()),
        ]
        .into();
        let issues = check_composition_audio(&cpl, &files, St2067_2Edition::V2020);
        assert!(issues.is_empty(), "{issues:#?}");

        // A really different label (byte 14 changed) still fires.
        let s = reel2.labels[0].1.as_mut().unwrap();
        let b = parse_ul_bytes(s).unwrap();
        // The last dotted group holds bytes 13..16; byte 14 is its 2nd pair.
        let last = s.len() - 8;
        s.replace_range(last + 2..last + 4, &format!("{:02x}", b[13] ^ 0x7f));
        let files: HashMap<_, _> = [(uuid(HT_AUDIO), stereo), (uuid(OTHER_AUDIO), reel2)].into();
        let issues = check_composition_audio(&cpl, &files, St2067_2Edition::V2020);
        assert_eq!(
            codes(&issues),
            vec!["ST2067-2:2020:6.3.2/AudioVirtualTrackLabelsDiffer".to_string()],
            "{issues:#?}"
        );
    }

    /// §6.2.1 Table 11: a 48 kHz and a 96 kHz track file in one
    /// Composition.
    #[test]
    fn flags_audio_sample_rate_change_within_composition() {
        let (Some(cpl), Some(stereo)) = (
            ht_cpl_with_second_audio_resource(OTHER_AUDIO),
            summary_of("HT/IMP/AUDIO_b285d8f3-0294-4207-8ea8-4f0b72314213.mxf"),
        ) else {
            return;
        };
        let mut hi = stereo.clone();
        hi.sample_rate = Some((96000, 1));
        let files: HashMap<_, _> = [(uuid(HT_AUDIO), stereo), (uuid(OTHER_AUDIO), hi)].into();
        let issues = check_composition_audio(&cpl, &files, St2067_2Edition::V2016);
        assert_eq!(
            codes(&issues),
            vec!["ST2067-2:2016:6.2.1/AudioEssenceNotHomogeneous".to_string()],
            "{issues:#?}"
        );
    }

    /// A track file whose header was not read (absent, unreadable) is not
    /// compared.
    #[test]
    fn composition_audio_skips_unread_track_files() {
        let (Some(cpl), Some(stereo)) = (
            ht_cpl_with_second_audio_resource(OTHER_AUDIO),
            summary_of("HT/IMP/AUDIO_b285d8f3-0294-4207-8ea8-4f0b72314213.mxf"),
        ) else {
            return;
        };
        let files: HashMap<_, _> = [(uuid(HT_AUDIO), stereo)].into();
        assert!(check_composition_audio(&cpl, &files, St2067_2Edition::V2016).is_empty());
    }

    /// Self-closing label elements parse as empty sets without swallowing
    /// their siblings.
    #[test]
    fn self_closing_labels_are_separate_sets() {
        let xml = wave(
            2,
            &[
                "<ns1:AudioChannelLabelSubDescriptor/>".to_string(),
                chan(CH2, 2, "chR"),
                sg(SG, &[]),
            ],
        );
        let labels = mca_labels(&xml);
        assert_eq!(labels.len(), 3);
        assert_eq!(labels[0].field("MCALinkID"), None);
        assert_eq!(labels[1].field("MCALinkID").as_deref(), Some(CH2));
        assert_eq!(labels[2].kind, McaLabelKind::SoundfieldGroup);
    }

    // ── ST 382 descriptor items and ST 2067-8 labels (§5.3.3, §5.3.4.1,
    // §5.3.6.6) ─────────────────────────────────────────────────────────

    /// A one-channel WAVEPCMDescriptor with `items` and an ST 2067-8 Mono
    /// One channel in a Dual Mono soundfield group.
    fn wave_items(items: &str) -> String {
        let ch = label(
            "AudioChannelLabelSubDescriptor",
            &[
                ("MCALinkID", CH1),
                (
                    "MCALabelDictionaryID",
                    "urn:smpte:ul:060e2b34.0401010d.03020120.01000000",
                ),
                ("MCATagSymbol", "chM1"),
                ("MCATagName", "Mono One"),
                ("SoundfieldGroupLinkID", SG),
            ],
        );
        let group = sg(
            SG,
            &[(
                "MCALabelDictionaryID",
                "urn:smpte:ul:060e2b34.0401010d.03020220.02000000",
            )],
        )
        .replace("sgST", "sgDM")
        .replace("Standard Stereo", "Dual Mono");
        wave(1, &[ch, group]).replace(
            "<ns2:QuantizationBits>",
            &format!("{items}<ns2:QuantizationBits>"),
        )
    }

    fn new_codes(xml: &str, ed: St2067_2Edition) -> Vec<String> {
        codes_of(xml, ed)
            .into_iter()
            .filter(|c| {
                ["Wave", "EssenceCoding", "Table8", "NotMember"]
                    .iter()
                    .any(|n| c.contains(n))
            })
            .collect()
    }

    #[test]
    fn st382_block_align_and_data_rate_are_checked() {
        let good = wave_items(
            "<ns2:BlockAlign>3</ns2:BlockAlign><ns2:AverageBytesPerSecond>144000</ns2:AverageBytesPerSecond>",
        );
        let bad = wave_items(
            "<ns2:BlockAlign>4</ns2:BlockAlign><ns2:AverageBytesPerSecond>144000</ns2:AverageBytesPerSecond>",
        );
        // 4 is not 1 × 3 bytes; 144000 is not 48000 × 4.
        for (ed, expected) in [
            (
                St2067_2Edition::V2013,
                [
                    "ST2067-2:2013:5.3.4.1/WaveBlockAlign",
                    "ST2067-2:2013:5.3.4.1/WaveAverageBytesPerSecond",
                ],
            ),
            (
                St2067_2Edition::V2016,
                [
                    "ST2067-2:2016:5.3.4.1/WaveBlockAlign",
                    "ST2067-2:2016:5.3.4.1/WaveAverageBytesPerSecond",
                ],
            ),
            (
                St2067_2Edition::V2020,
                [
                    "ST2067-2:2020:5.3.4.1/WaveBlockAlign",
                    "ST2067-2:2020:5.3.4.1/WaveAverageBytesPerSecond",
                ],
            ),
        ] {
            assert!(
                new_codes(&good, ed).is_empty(),
                "{:?}",
                new_codes(&good, ed)
            );
            assert_eq!(new_codes(&bad, ed), expected);
        }
    }

    #[test]
    fn st382_sound_essence_coding_is_checked() {
        let pcm = wave_items(
            "<ns2:SoundCompression>urn:smpte:ul:060e2b34.0401010a.04020201.01000000</ns2:SoundCompression>",
        );
        let other = wave_items(
            "<ns2:SoundCompression>urn:smpte:ul:060e2b34.04010101.04020202.03010100</ns2:SoundCompression>",
        );
        for (ed, present, not_pcm) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.3.3/SoundEssenceCodingPresent",
                "ST2067-2:2013:5.3.3/SoundEssenceCodingNotPcm",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.3.3/SoundEssenceCodingPresent",
                "ST2067-2:2016:5.3.3/SoundEssenceCodingNotPcm",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.3.3/SoundEssenceCodingPresent",
                "ST2067-2:2020:5.3.3/SoundEssenceCodingNotPcm",
            ),
        ] {
            assert_eq!(new_codes(&pcm, ed), [present]);
            assert_eq!(new_codes(&other, ed), [not_pcm]);
        }
        let warning = check_audio_mca(&pcm, Path::new("/a.mxf"), St2067_2Edition::V2020)
            .into_iter()
            .find(|i| i.code.ends_with("SoundEssenceCodingPresent"))
            .unwrap();
        assert_eq!(warning.severity, crate::diagnostics::Severity::Warning);
    }

    #[test]
    fn st2067_8_labels_follow_table_8() {
        // The labels of `wave_items` follow Table 8.
        let good = wave_items("");
        let symbol = good.replace(">chM1<", ">M1<");
        let name = good.replace(">Dual Mono<", ">Dual mono<");
        let unlisted = good.replace("03020120.01000000", "03020120.09000000");
        let nsc = good
            .replace("03020120.01000000", "03020120.08070000")
            .replace(">chM1<", ">chNSC007<")
            .replace(">Mono One<", ">Numbered Source Channel 007<")
            .replace("03020220.02000000", "03020220.03000000")
            .replace(">sgDM<", ">sgDNS<")
            .replace(">Dual Mono<", ">Discrete Numbered Sources<");
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.3.6.6/MCALabelNotPerTable8",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.3.6.6/MCALabelNotPerTable8",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.3.6.6/MCALabelNotPerTable8",
            ),
        ] {
            assert!(
                new_codes(&good, ed).is_empty(),
                "{:?}",
                new_codes(&good, ed)
            );
            assert!(new_codes(&nsc, ed).is_empty(), "{:?}", new_codes(&nsc, ed));
            assert_eq!(new_codes(&symbol, ed), [code]);
            assert_eq!(new_codes(&name, ed), [code]);
            // An unlisted channel is also no channel of its group.
            assert_eq!(
                new_codes(&unlisted, ed),
                [
                    code.to_string(),
                    code.replace("MCALabelNotPerTable8", "SoundfieldGroupChannelNotMember")
                ]
            );
        }
    }

    #[test]
    fn st2067_8_channels_reference_only_their_soundfield_group() {
        // Mono One in a Lt-Rt group: not one of its channels (Table 3).
        let stray = wave_items("")
            .replace("03020220.02000000", "03020220.09000000")
            .replace(">sgDM<", ">sgLtRt<")
            .replace(">Dual Mono<", ">Lt-Rt<");
        // A channel whose UL no table lists, in ST 2067-8's range or
        // outside it, is not a channel of the group.
        let other = stray.replace("03020120.01000000", "03020120.7f000000");
        let outside = stray.replace("03020120.01000000", "03030101.00000000");
        // Left (ST 428-12) in a Lt-Rt group, and in a 5.1 group (ST
        // 428-12), where it belongs.
        let left = stray
            .replace("03020120.01000000", "03020101.00000000")
            .replace(">chM1<", ">chL<")
            .replace(">Mono One<", ">Left<");
        let in_51 = left
            .replace("03020220.09000000", "03020201.00000000")
            .replace(">sgLtRt<", ">sg51<")
            .replace(">Lt-Rt<", ">5.1<");
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.3.6.6/SoundfieldGroupChannelNotMember",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.3.6.6/SoundfieldGroupChannelNotMember",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.3.6.6/SoundfieldGroupChannelNotMember",
            ),
        ] {
            assert_eq!(new_codes(&stray, ed), [code]);
            assert_eq!(new_codes(&left, ed), [code]);
            assert!(
                new_codes(&in_51, ed).is_empty(),
                "{:?}",
                new_codes(&in_51, ed)
            );
            let other = new_codes(&other, ed);
            assert!(other.iter().any(|c| c == code), "{other:?}");
            assert_eq!(new_codes(&outside, ed), [code]);
        }
    }

    /// A label without an MCA Label Dictionary ID or an MCA Tag Symbol is
    /// ST 377-4's finding (MCALabelDictionaryIDMissing,
    /// MCATagSymbolMissing) only: the Table 8 and Table 3 checks of ST
    /// 2067-2 §5.3.6.6 skip what is absent.
    #[test]
    fn absent_label_items_are_reported_by_st377_4_only() {
        let labels = |xml: &str, ed: St2067_2Edition| -> Vec<String> {
            codes_of(xml, ed)
                .into_iter()
                .filter(|c| {
                    ["Table8", "NotMember", "Missing"]
                        .iter()
                        .any(|n| c.contains(n))
                })
                .collect()
        };
        let good = wave_items("");
        // A channel without a Dictionary ID, linked to the listed Dual Mono
        // group.
        let no_dict = good.replace(
            "<ns2:MCALabelDictionaryID>urn:smpte:ul:060e2b34.0401010d.03020120.01000000\
             </ns2:MCALabelDictionaryID>",
            "",
        );
        assert_ne!(no_dict, good);
        // A listed channel, and a listed group, without a Tag Symbol.
        let no_symbol = good.replace("<ns2:MCATagSymbol>chM1</ns2:MCATagSymbol>", "");
        assert_ne!(no_symbol, good);
        let group_no_symbol = good.replace("<ns2:MCATagSymbol>sgDM</ns2:MCATagSymbol>", "");
        assert_ne!(group_no_symbol, good);
        for ed in [
            St2067_2Edition::V2013,
            St2067_2Edition::V2016,
            St2067_2Edition::V2020,
        ] {
            assert!(labels(&good, ed).is_empty(), "{:?}", labels(&good, ed));
            assert_eq!(
                labels(&no_dict, ed),
                ["ST377-4:2012:6.3/MCALabelDictionaryIDMissing"]
            );
            assert_eq!(
                labels(&no_symbol, ed),
                ["ST377-4:2012:6.3/MCATagSymbolMissing"]
            );
            assert_eq!(
                labels(&group_no_symbol, ed),
                ["ST377-4:2012:6.3/MCATagSymbolMissing"]
            );
        }
    }

    #[test]
    fn st428_12_labels_follow_table_8() {
        let ul = |s: &str| parse_ul_bytes(s).unwrap();
        assert!(matches!(
            st2067_8_label(&ul("urn:smpte:ul:060e2b34.0401010d.03020101.00000000")),
            St2067_8Label::Listed { ref symbol, ref name, .. } if symbol == "L" && name == "Left"
        ));
        assert!(matches!(
            st2067_8_label(&ul("urn:smpte:ul:060e2b34.0401010d.0302020a.00000000")),
            St2067_8Label::Outside
        ));
        assert!(matches!(
            st2067_8_label(&ul("urn:smpte:ul:060e2b34.0401010d.03020202.00000000")),
            St2067_8Label::Listed { ref symbol, channels: Some(c), .. }
                if symbol == "71" && c.contains(&"Lrs")
        ));
        // A 428-12 channel with the symbol of another one.
        let wrong = wave_items("")
            .replace("03020120.01000000", "03020101.00000000")
            .replace(">Mono One<", ">Left<");
        let right = wrong.replace(">chM1<", ">chL<");
        for ed in [
            St2067_2Edition::V2013,
            St2067_2Edition::V2016,
            St2067_2Edition::V2020,
        ] {
            let code = format!("ST2067-2:{}:5.3.6.6/MCALabelNotPerTable8", ed.label());
            assert!(new_codes(&wrong, ed).contains(&code));
            assert!(!new_codes(&right, ed).contains(&code));
        }
    }

    #[test]
    fn rear_surround_of_7_0ds_is_accepted_under_both_names() {
        // ST 2067-8 Table 3 lists Rls for 7.0DS; ST 428-12 names the
        // channel Lrs. Neither is reported.
        let members = ST2067_8_GROUPS
            .iter()
            .find(|g| g.2 == "70")
            .map(|g| g.3)
            .unwrap();
        assert!(members.contains(&"Rls") && members.contains(&"Lrs"));
    }

    #[test]
    fn st2067_8_ranges_are_read_from_the_ul() {
        let ul = |s: &str| parse_ul_bytes(s).unwrap();
        assert_eq!(
            st2067_8_label(&ul("urn:smpte:ul:060e2b34.0401010d.03020110.00000000")),
            St2067_8Label::Outside
        );
        assert!(matches!(
            st2067_8_label(&ul("urn:smpte:ul:060e2b34.0401010d.03020120.08000000")),
            St2067_8Label::NotListed(_)
        ));
        assert!(matches!(
            st2067_8_label(&ul("urn:smpte:ul:060e2b34.0401010d.03020320.03000000")),
            St2067_8Label::Listed { ref symbol, .. } if symbol == "Dcm"
        ));
    }
}
