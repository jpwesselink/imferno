//! SMPTE ST 2067-201 IAB Level 0 Plug-in validator.
//!
//! Implements the IAB (Immersive Audio Bitstream) plug-in constraints for
//! SMPTE ST 2067-201:2019 and ST 2067-201:2021.
//!
//! The plug-in validators apply only IAB constraints. ST 2067-201 does not
//! reference ST 2067-21; App #2E rules come from the App #2E validator the
//! CPL's ApplicationIdentification selects, in that edition.

// codes live in iab_codes.rs (declared from validation/mod.rs)

use std::collections::{HashMap, HashSet};

use crate::catalogue::st2067_201::{self, St2067_201Edition};
use crate::cpl::{CompositionPlaylist, IABEssenceDescriptor, McaTagSymbol};
use crate::diagnostics::{Location, ValidationIssue};
use crate::validation::ConstraintsValidator;

// ── Public API ───────────────────────────────────────────────────────────────

/// ST 2067-201:2019 IAB Level 0 Plug-in validator.
///
/// Applies the ST 2067-201:2019 IAB constraints.
/// In the 2019 edition ChannelCount shall be the distinguished value 0.
pub struct AppIabPlugin2019;

impl ConstraintsValidator for AppIabPlugin2019 {
    fn spec_id(&self) -> &str {
        "ST 2067-201:2019 (IAB Level 0 Plug-in)"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        validate_iab(cpl, St2067_201Edition::V2019)
    }
}

/// ST 2067-201:2021 IAB Level 0 Plug-in validator.
///
/// Applies the ST 2067-201:2021 IAB constraints.
/// In the 2021 edition ChannelCount is ignored (not checked).
///
/// **Selected by explicit caller request, not by document namespace.**
/// Real-world IAB documents — including those validated against the
/// 2021 prose — declare the 2019 namespace
/// `http://www.smpte-ra.org/ns/2067-201/2019` (verified firsthand from
/// the 2021 PDF line 642 and the 2026 publication's inline schema).
/// Callers wanting the 2021 channel-count-off semantics select
/// `AppIabPlugin2021` explicitly via
/// `ValidatorSelection::app_specs = vec![AppSpecTarget::St2067_201_2021]`.
pub struct AppIabPlugin2021;

impl ConstraintsValidator for AppIabPlugin2021 {
    fn spec_id(&self) -> &str {
        "ST 2067-201:2021 (IAB Level 0 Plug-in)"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        validate_iab(cpl, St2067_201Edition::V2021)
    }
}

/// ST 2067-201:2026 IAB Level 0 Plug-in validator.
///
/// Runs the 2021 base validation verbatim (no normative changes to
/// any existing rule between 2021 and 2026 per the spec-diff), then
/// adds the single Annex E recommendation introduced in the 2026
/// revision: every IAB Track File should expose `IABChannelSubDescriptor`
/// entries mirroring the channels of each `BedDefinition`. The check
/// fires at Warning severity and **only fires from this validator** —
/// 2019 and 2021 documents are not held to the recommendation.
///
/// Like `AppIabPlugin2021`, this is selected by explicit caller
/// request (`ValidatorSelection::app_specs`), not by namespace —
/// the 2026 publication continues to declare
/// `http://www.smpte-ra.org/ns/2067-201/2019` per its inline HTML
/// schema (firsthand-confirmed 2026-06-13).
pub struct AppIabPlugin2026;

impl ConstraintsValidator for AppIabPlugin2026 {
    fn spec_id(&self) -> &str {
        "ST 2067-201:2026 (IAB Level 0 Plug-in)"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        let mut issues = validate_iab(cpl, St2067_201Edition::V2026);
        validate_iab_channel_sub_descriptor_recommendation(cpl, &mut issues);
        issues
    }
}

/// The checks every edition shares, reported against `spec_ed`.
/// ChannelCount is checked only where the edition contains the rule (2019).
fn validate_iab(cpl: &CompositionPlaylist, spec_ed: St2067_201Edition) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let check_channel_count = st2067_201::ChannelCountNotZero.in_edition(spec_ed);
    validate_iab_descriptors(cpl, spec_ed, check_channel_count, &mut issues);
    validate_iab_sequences(cpl, spec_ed, &mut issues);
    validate_iab_homogeneous_essence(cpl, spec_ed, &mut issues);
    issues
}

/// ST 2067-201:2026 §5.10.2: "An IAB Track File should contain one instance
/// of an IAB Channel SubDescriptor, as defined in Annex E, for each channel
/// of each BedDefinition."
///
/// The BedDefinitions are in the Immersive Audio Bitstream, which the CPL
/// does not carry (and the 2026 descriptor's ChannelCount "shall be
/// ignored"), so here zero `IABChannelSubDescriptor` entries cannot be told
/// apart from an object-only bitstream, which meets the recommendation
/// with none. (The package pass compares the Track File's SubDescriptors
/// with the bitstream: `IabChannelSubDescriptorsNotPerChannel`.) The
/// catalogue row is an Info notice saying so, not a Warning (review A5-9);
/// one or more entries are taken to meet it.
fn validate_iab_channel_sub_descriptor_recommendation(
    cpl: &CompositionPlaylist,
    issues: &mut Vec<ValidationIssue>,
) {
    let edl = match &cpl.essence_descriptor_list {
        Some(edl) => edl,
        None => return,
    };

    for ed in &edl.essence_descriptors {
        let iab = match &ed.iab_essence_descriptor {
            Some(iab) => iab,
            None => continue,
        };

        let n = iab
            .sub_descriptors
            .as_ref()
            .map(|sd| sd.iab_channel_sub_descriptors.len())
            .unwrap_or(0);
        if n == 0 {
            let ed_loc = Location::new().with_cpl(cpl.id).with_path(format!(
                "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]",
                ed.id
            ));
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_201::IabChannelSubDescriptorRecommended,
                    St2067_201Edition::V2026, "The IAB descriptor has no channel labels; ST 2067-201:2026 recommends one per bed channel.",
                )
.with_detail(format!(
                        "IABEssenceDescriptor {}: no <IABChannelSubDescriptor> entries. \
                         ST 2067-201:2026 §5.10.2 recommends one per channel of each \
                         BedDefinition (Annex E); the Immersive Audio Bitstream is not \
                         decoded, so whether it has any is unknown. With no BedDefinition \
                         (object-only) none are needed.",
                        ed.id,
                    ))
                .with_location(ed_loc),
            );
        }
    }
}

// ── Namespace URIs ────────────────────────────────────────────────────────────
//
// Both the `/ns/` and `/schemas/` forms appear on SMPTE-RA — the `/schemas/`
// path is the older convention; `/ns/` is the modern one used by ST 2067-201
// since the 2019 publication. Both URIs identify the same logical namespace
// and IAB documents use either interchangeably in xmlns declarations.
//
// **There is no separate 2021 URI.** The 2021 publication
// (`st2067-201-20201109-pub.zip`) embeds a schema with
// `targetNamespace="http://www.smpte-ra.org/ns/2067-201/2019"`, and the 2026
// publication's inline HTML schema does the same. Every IAB document in our
// corpus declares the 2019 URI regardless of which spec edition's rules
// authored it. The previously-exported `URI_2021` / `URI_2021_SCHEMAS`
// consts were removed — they never matched any real document.

pub const URI_2019: &str = "http://www.smpte-ra.org/ns/2067-201/2019";
pub const URI_2019_SCHEMAS: &str = "http://www.smpte-ra.org/schemas/2067-201/2019";

// ── Internal helpers ──────────────────────────────────────────────────────────

/// Normalize a SMPTE UL by zeroing byte 8 (ST 298M version byte) before comparison.
fn ul_matches(provided: &str, canonical: &str) -> bool {
    fn parse_ul(s: &str) -> Option<[u8; 16]> {
        let hex = s.strip_prefix("urn:smpte:ul:")?;
        let groups: Vec<&str> = hex.split('.').collect();
        if groups.len() != 4 {
            return None;
        }
        let mut bytes = [0u8; 16];
        let mut idx = 0;
        for group in &groups {
            if group.len() != 8 {
                return None;
            }
            // Bytes, not `&group[i..i + 2]`: an 8-byte group can hold a
            // multi-byte character, and a str slice through it panics.
            for pair in group.as_bytes().as_chunks::<2>().0 {
                bytes[idx] = crate::assetmap::hex_byte(pair)?;
                idx += 1;
            }
        }
        bytes[7] = 0; // zero byte 8 (ST 298M: version byte shall be ignored)
        Some(bytes)
    }
    match (parse_ul(provided), parse_ul(canonical)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// ST 2067-201 §5.9: Validate IABEssenceDescriptor constraints.
///
/// `spec_ed`: the ST 2067-201 edition applied.
/// `check_channel_count`: true for 2019 (ChannelCount shall be 0);
///                        false for 2021 (ChannelCount is ignored).
fn validate_iab_descriptors(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_201Edition,
    check_channel_count: bool,
    issues: &mut Vec<ValidationIssue>,
) {
    const IAB_CONTAINER_FORMAT: &str = "urn:smpte:ul:060e2b34.0401010d.0d010301.021d0101";
    const IAB_SOUND_COMPRESSION: &str = "urn:smpte:ul:060e2b34.04010105.0e090604.00000000";
    const IAB_MCA_LABEL_DICT_ID: &str = "urn:smpte:ul:060e2b34.0401010d.03020221.00000000";

    let edl = match &cpl.essence_descriptor_list {
        Some(edl) => edl,
        None => return,
    };

    for ed in &edl.essence_descriptors {
        let iab = match &ed.iab_essence_descriptor {
            Some(iab) => iab,
            None => continue,
        };

        // The descriptor, and one of its items (ST 2067-3 §6.1.10: the
        // RegXML of the File Descriptor in the EssenceDescriptor).
        let desc_at = format!(
            "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/IABEssenceDescriptor",
            ed.id
        );
        let desc_loc = Location::new().with_cpl(cpl.id).with_path(desc_at.clone());
        let item_loc = |item: &str| {
            Location::new()
                .with_cpl(cpl.id)
                .with_path(format!("{desc_at}/{item}"))
        };

        // §5.9: Codec item shall NOT be present.
        if iab.codec.is_some() {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_201::CodecForbidden,
                    spec_ed,
                    "The IAB descriptor has a Codec item, which is not allowed.",
                )
                .with_detail(format!(
                    "IABEssenceDescriptor {}: Codec item shall not be present \
                         (ST 2067-201 §5.9)",
                    ed.id,
                ))
                .with_location(item_loc("Codec")),
            );
        }

        // §5.9: "If present, the Electro-Spatial Formulation item of the
        // IAB Essence Descriptor shall be set to a value of 15
        // (multi-channel mode default)." Presence is legal (AUDIT-15
        // fixed the inverted shall-not-be-present check).
        if let Some(esf) = iab.electrospatial_formulation.as_deref() {
            if iab.electrospatial_formulation_value() != Some(15) {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::ElectrospatialFormulationInvalid,
                        spec_ed,
                        format!(
                            "The IAB ElectrospatialFormulation is {}, not 15.",
                            esf.trim()
                        ),
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: ElectrospatialFormulation {} shall be 15 \
                             — multi-channel mode default (ST 2067-201 §5.9)",
                        ed.id,
                        esf.trim(),
                    ))
                    .with_location(item_loc("ElectrospatialFormulation")),
                );
            }
        }

        // §5.9: QuantizationBits shall be 24.
        match iab.quantization_bits {
            None => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::QuantizationBitsMissing,
                        spec_ed,
                        "The IAB descriptor has no QuantizationBits; it must be 24.",
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: QuantizationBits is missing; \
                             ST 2067-201 §5.9 requires 24",
                        ed.id,
                    ))
                    .with_location(desc_loc.clone()),
                );
            }
            Some(qb) if qb != 24 => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::QuantizationBitsInvalid,
                        spec_ed,
                        format!("The IAB QuantizationBits is {qb}, not 24."),
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: QuantizationBits {} shall be 24 \
                             (ST 2067-201 §5.9)",
                        ed.id, qb,
                    ))
                    .with_location(item_loc("QuantizationBits")),
                );
            }
            _ => {}
        }

        // §5.9 Table 4.5: ContainerFormat shall be the IAB essence container UL.
        match &iab.container_format {
            None => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::ContainerFormatMissing,
                        spec_ed,
                        "The IAB descriptor has no ContainerFormat.",
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: ContainerFormat is missing; \
                             should be {IAB_CONTAINER_FORMAT}",
                        ed.id,
                    ))
                    .with_location(desc_loc.clone()),
                );
            }
            Some(cf) if !ul_matches(cf, IAB_CONTAINER_FORMAT) => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::EssenceContainerInvalid,
                        spec_ed,
                        "The IAB ContainerFormat is not the IAB essence container label.",
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: ContainerFormat `{cf}` is not the \
                             required IAB container UL {IAB_CONTAINER_FORMAT} \
                             (ST 2067-201 §5.9 Table 4.5)",
                        ed.id,
                    ))
                    .with_location(item_loc("ContainerFormat")),
                );
            }
            _ => {}
        }

        // §5.9: "The Audio Sampling Rate item of the IAB Essence
        // Descriptor shall be present and shall be set to a value
        // corresponding to ... the first instance of SampleRate in the
        // Immersive Audio Bitstream" (ST 2098-2 §10.2.2). The bitstream
        // is not parsed at CPL level, so the value check constrains to
        // the ST 2098-2 sampling rates: 48 kHz and 96 kHz (AUDIT-16
        // removed the 48000/1 hardcode; Missing is a SHALL → Error).
        match &iab.audio_sample_rate {
            None => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::AudioSamplingRateMissing,
                        spec_ed,
                        "The IAB descriptor has no AudioSampleRate.",
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: AudioSampleRate is missing; \
                             ST 2067-201 §5.9 requires it to be present",
                        ed.id,
                    ))
                    .with_location(desc_loc.clone()),
                );
            }
            Some(rate)
                if rate.denominator != 1
                    || (rate.numerator != 48000 && rate.numerator != 96000) =>
            {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::AudioSamplingRateInvalid,
                        spec_ed,
                        format!(
                            "The IAB AudioSampleRate {}/{} is not 48 kHz or 96 kHz.",
                            rate.numerator, rate.denominator
                        ),
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: AudioSampleRate {}/{} is not an \
                             ST 2098-2 sampling rate (48000/1 or 96000/1) \
                             (ST 2067-201 §5.9)",
                        ed.id, rate.numerator, rate.denominator,
                    ))
                    .with_location(item_loc("AudioSampleRate")),
                );
            }
            _ => {}
        }

        // §5.9: SoundCompression shall be the IAB compression UL.
        match &iab.sound_compression {
            None => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::SoundCompressionMissing,
                        spec_ed,
                        "The IAB descriptor has no SoundCompression.",
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: SoundCompression is missing; \
                             should be {IAB_SOUND_COMPRESSION}",
                        ed.id,
                    ))
                    .with_location(desc_loc.clone()),
                );
            }
            Some(sc) if !ul_matches(sc, IAB_SOUND_COMPRESSION) => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::SoundCompressionInvalid,
                        spec_ed,
                        "The IAB SoundCompression is not the IAB compression label.",
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: SoundCompression `{sc}` is not the \
                             required IAB UL {IAB_SOUND_COMPRESSION} (ST 2067-201 §5.9)",
                        ed.id,
                    ))
                    .with_location(item_loc("SoundCompression")),
                );
            }
            _ => {}
        }

        // §5.9: ChannelCount shall be the distinguished value 0 (2019 only).
        if check_channel_count {
            match iab.channel_count {
                Some(cc) if cc != 0 => {
                    issues.push(
                        ValidationIssue::from_rule(
                            &st2067_201::ChannelCountNotZero,
                            spec_ed,
                            format!("The IAB ChannelCount is {cc}, not 0."),
                        )
                        .with_detail(format!(
                            "IABEssenceDescriptor {}: ChannelCount {cc} shall be the \
                                 distinguished value 0 (ST 2067-201 §5.9, ST 377-1 Annex F.5)",
                            ed.id,
                        ))
                        .with_location(item_loc("ChannelCount")),
                    );
                }
                _ => {}
            }
        }

        // §5.10.2: exactly one IABSoundfieldLabelSubDescriptor shall be present.
        let soundfield = iab
            .sub_descriptors
            .as_ref()
            .and_then(|sd| sd.iab_soundfield_label_sub_descriptor.as_ref());

        if soundfield.is_none() {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_201::SubDescriptorMissing,
                    spec_ed, "The IAB descriptor has no IAB soundfield label (IABSoundfieldLabelSubDescriptor).",
                )
.with_detail(format!(
                        "IABEssenceDescriptor {}: IABSoundfieldLabelSubDescriptor shall be \
                         present (ST 2067-201 §5.10.2)",
                        ed.id,
                    ))
                .with_location(desc_loc.clone()),
            );
            continue; // remaining sub-descriptor checks not applicable
        }

        let sf = soundfield.unwrap();
        let sub_loc = Location::new().with_cpl(cpl.id).with_path(format!(
            "{desc_at}/SubDescriptors/IABSoundfieldLabelSubDescriptor"
        ));

        // §5.10.4 Table 4.8: MCATagSymbol shall be "IAB".
        match &sf.mca_tag_symbol {
            None => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::MCATagSymbolMissing,
                        spec_ed,
                        "The IAB soundfield label has no MCATagSymbol; it must be \"IAB\".",
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: IABSoundfieldLabelSubDescriptor \
                             MCATagSymbol shall be \"IAB\" (ST 2067-201 §5.10.4)",
                        ed.id,
                    ))
                    .with_location(sub_loc.clone()),
                );
            }
            Some(sym) if *sym != McaTagSymbol::Iab => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::MCATagSymbolInvalid,
                        spec_ed,
                        format!(
                            "The IAB soundfield MCATagSymbol is {:?}, not \"IAB\".",
                            sym.symbol()
                        ),
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: IABSoundfieldLabelSubDescriptor \
                             MCATagSymbol shall be \"IAB\", got {:?} \
                             (ST 2067-201 §5.10.4)",
                        ed.id,
                        sym.symbol(),
                    ))
                    .with_location(sub_loc.clone()),
                );
            }
            _ => {}
        }

        // §5.10.3/§5.10.4: MCATagName shall be present, with value "IAB".
        match sf.mca_tag_name.as_deref() {
            None => {
                issues.push(
                    ValidationIssue::from_rule(&st2067_201::MCATagNameMissing, spec_ed, "The IAB soundfield label has no MCATagName; it must be \"IAB\".",
                    )
.with_detail(format!(
                            "IABEssenceDescriptor {}: IABSoundfieldLabelSubDescriptor \
                             MCATagName shall be present (ST 2067-201 §5.10.3) with value \"IAB\" (§5.10.4)",
                            ed.id,
                        ))
                    .with_location(sub_loc.clone()),
                );
            }
            Some(name) if name != "IAB" => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::MCATagNameInvalid,
                        spec_ed,
                        format!("The IAB soundfield MCATagName is \"{name}\", not \"IAB\"."),
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: IABSoundfieldLabelSubDescriptor \
                             MCATagName shall be \"IAB\", got \"{name}\" \
                             (ST 2067-201 §5.10.4)",
                        ed.id,
                    ))
                    .with_location(sub_loc.clone()),
                );
            }
            _ => {}
        }

        // §5.10.4 Table 4.9: MCALabelDictionaryID shall be the IAB Soundfield UL.
        match sf.mca_label_dictionary_id.as_deref() {
            None => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::MCALabelDictionaryIDMissing,
                        spec_ed,
                        "The IAB soundfield label has no MCALabelDictionaryID.",
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: IABSoundfieldLabelSubDescriptor \
                             MCALabelDictionaryID is missing; shall be {IAB_MCA_LABEL_DICT_ID} \
                             (ST 2067-201 §5.10.4)",
                        ed.id,
                    ))
                    .with_location(sub_loc.clone()),
                );
            }
            Some(id) if !ul_matches(id, IAB_MCA_LABEL_DICT_ID) => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::MCALabelDictionaryIDInvalid,
                        spec_ed,
                        "The IAB soundfield MCALabelDictionaryID is not the IAB label.",
                    )
                    .with_detail(format!(
                        "IABEssenceDescriptor {}: IABSoundfieldLabelSubDescriptor \
                             MCALabelDictionaryID `{id}` shall be {IAB_MCA_LABEL_DICT_ID} \
                             (ST 2067-201 §5.10.4)",
                        ed.id,
                    ))
                    .with_location(sub_loc.clone()),
                );
            }
            _ => {}
        }
    }
}

/// ST 2067-201 §6.2: Validate IABSequence constraints at the CPL timeline level.
///
/// - Each IABSequence shall contain at least one Resource.
/// - Each IABSequence Resource.SourceEncoding shall reference an IABEssenceDescriptor.
/// - The referenced IAB Track File Edit Rate shall be an integer multiple of the
///   Main Image Virtual Track Edit Rate (AUDIT-18; resource EditRate mirrors the
///   essence track rate per §6.2, absent EditRate inherits the CPL edit rate per
///   ST 2067-3 §6.9.3).
fn validate_iab_sequences(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_201Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let iab_ed_ids: HashSet<String> = cpl
        .essence_descriptor_list
        .as_ref()
        .map(|edl| {
            edl.essence_descriptors
                .iter()
                .filter(|ed| ed.iab_essence_descriptor.is_some())
                .map(|ed| ed.id.to_string())
                .collect()
        })
        .unwrap_or_default();
    // §5.4: the Essence Track Edit Rate equals the descriptor SampleRate.
    let iab_sample_rates: std::collections::HashMap<String, crate::cpl::EditRate> = cpl
        .essence_descriptor_list
        .iter()
        .flat_map(|edl| &edl.essence_descriptors)
        .filter_map(|ed| {
            let sr = ed.iab_essence_descriptor.as_ref()?.sample_rate?;
            Some((ed.id.to_string(), sr))
        })
        .collect();

    // §6.2: "The IAB Virtual Track shall reference an IAB Track File whose
    // Edit Rate ... is an integer multiple of the Edit Rate of the Main
    // Image Virtual Track." The Resource EditRate is constrained by §6.2 to
    // equal the essence track rate, so it is the CPL-visible proxy.
    let main_image_edit_rate = cpl
        .segment_list
        .segments
        .iter()
        .flat_map(|seg| &seg.sequence_list.main_image_sequences)
        .flat_map(|seq| &seq.resource_list.resources)
        .find_map(|r| r.edit_rate.or(cpl.edit_rate));

    for segment in &cpl.segment_list.segments {
        let sl = &segment.sequence_list;

        if sl.iab_sequences.is_empty() {
            continue;
        }

        for iab_seq in &sl.iab_sequences {
            let seq_loc = Location::new().with_cpl(cpl.id).with_path(format!(
                "CompositionPlaylist/SegmentList/Segment[Id={}]/SequenceList/IABSequence[Id={}]",
                segment.id, iab_seq.id
            ));

            // §6.2: IABSequence shall contain at least one Resource.
            if iab_seq.resource_list.resources.is_empty() {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_201::IABSequenceNoResources,
                        spec_ed,
                        "An IABSequence has no Resources.",
                    )
                    .with_detail(format!(
                        "IABSequence {}: shall contain at least one Resource \
                             (ST 2067-201 §6.2)",
                        iab_seq.id,
                    ))
                    .with_location(seq_loc.clone()),
                );
            }

            // §6.2: Each Resource.SourceEncoding shall reference an IABEssenceDescriptor.
            for resource in &iab_seq.resource_list.resources {
                let res_loc = Location::new().with_cpl(cpl.id).with_path(format!(
                    "CompositionPlaylist/SegmentList/Segment[Id={}]/SequenceList/IABSequence[Id={}]/ResourceList/Resource[Id={}]",
                    segment.id, iab_seq.id, resource.id
                ));
                // §6.2: IAB edit rate = integer multiple of Main Image edit rate.
                if let (Some(main_er), Some(iab_er)) =
                    (main_image_edit_rate, resource.edit_rate.or(cpl.edit_rate))
                {
                    let lhs = u64::from(iab_er.numerator) * u64::from(main_er.denominator);
                    let rhs = u64::from(main_er.numerator) * u64::from(iab_er.denominator);
                    let integer_multiple = rhs != 0 && lhs % rhs == 0 && lhs / rhs >= 1;
                    if !integer_multiple {
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_201::EditRateNotIntegerMultiple,
                                spec_ed, format!("An IAB Resource edit rate {}/{} is not a multiple of the image edit rate {}/{}.", iab_er.numerator, iab_er.denominator, main_er.numerator, main_er.denominator),
                            )
.with_detail(format!(
                                    "IABSequence {}: Resource {} EditRate {}/{} is not an \
                                     integer multiple of the Main Image Virtual Track Edit \
                                     Rate {}/{} (ST 2067-201 §6.2)",
                                    iab_seq.id,
                                    resource.id,
                                    iab_er.numerator,
                                    iab_er.denominator,
                                    main_er.numerator,
                                    main_er.denominator,
                                ))
                            .with_location(res_loc.clone()),
                        );
                    }
                }

                if let Some(ref se) = resource.source_encoding {
                    let se_str = se.to_string();
                    // §6.2 with §5.4: Resource EditRate = descriptor SampleRate.
                    if let (Some(er), Some(sr)) = (
                        resource.edit_rate.or(cpl.edit_rate),
                        iab_sample_rates.get(&se_str),
                    ) {
                        if !er.same_rate(*sr) {
                            issues.push(
                                ValidationIssue::from_rule(
                                    &st2067_201::ResourceEditRateNotSampleRate,
                                    spec_ed, format!("An IAB Resource has EditRate {er}, but its descriptor has SampleRate {sr}."),
                                )
.with_detail(format!(
                                        "IABSequence {}: Resource {} EditRate {er} differs from \
                                         the SampleRate {sr} of the IABEssenceDescriptor \
                                         {se_str} it references (ST 2067-201 §6.2, §5.4)",
                                        iab_seq.id, resource.id,
                                    ))
                                .with_location(res_loc.clone()),
                            );
                        }
                    }
                    if !iab_ed_ids.contains(&se_str) {
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_201::IABSequenceSourceEncodingInvalid,
                                spec_ed, "An IABSequence Resource does not point to an IAB EssenceDescriptor.",
                            )
.with_detail(format!(
                                    "IABSequence {}: Resource {} SourceEncoding {se_str} \
                                     does not reference an IABEssenceDescriptor \
                                     (ST 2067-201 §6.2)",
                                    iab_seq.id, resource.id,
                                ))
                            .with_location(res_loc.clone()),
                        );
                    }
                }
            }
        }
    }
}

/// ST 2067-201 §6.2.1 (2019, 2021; 2026 §6.2.2) Homogeneous Essence: "The
/// following characteristics of the Immersive Audio Bitstream shall remain
/// constant for all IAB Track Files referenced by a given IAB Virtual
/// Track: BitDepth, FrameRate, SampleRate".
///
/// §5.9 sets the descriptor items from the first instance of each in the
/// bitstream: QuantizationBits (BitDepth), SampleRate (FrameRate) and
/// AudioSampleRate (SampleRate). The descriptors the Resources of one
/// Virtual Track (TrackId, across Segments) reference are compared on
/// these items; an item absent from a descriptor is not compared (its
/// absence is reported by the §5.9 rules). One finding per Virtual Track.
fn validate_iab_homogeneous_essence(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_201Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    type Item = (
        &'static str,
        fn(&IABEssenceDescriptor) -> Option<(u64, u64)>,
    );
    const ITEMS: [Item; 3] = [
        ("QuantizationBits (BitDepth)", |d| {
            d.quantization_bits.map(|q| (u64::from(q), 1))
        }),
        ("SampleRate (FrameRate)", |d| {
            d.sample_rate
                .map(|r| (u64::from(r.numerator), u64::from(r.denominator)))
        }),
        ("AudioSampleRate (SampleRate)", |d| {
            d.audio_sample_rate
                .map(|r| (u64::from(r.numerator), u64::from(r.denominator)))
        }),
    ];

    let Some(edl) = &cpl.essence_descriptor_list else {
        return;
    };
    let descriptors: HashMap<String, &IABEssenceDescriptor> = edl
        .essence_descriptors
        .iter()
        .filter_map(|ed| Some((ed.id.to_string(), ed.iab_essence_descriptor.as_ref()?)))
        .collect();

    // TrackId → the IAB descriptors its Resources reference, in CPL order.
    let mut tracks: Vec<(String, Vec<String>)> = Vec::new();
    for segment in &cpl.segment_list.segments {
        for seq in &segment.sequence_list.iab_sequences {
            let track = seq.track_id.to_string();
            let at = match tracks.iter().position(|(t, _)| *t == track) {
                Some(at) => at,
                None => {
                    tracks.push((track, Vec::new()));
                    tracks.len() - 1
                }
            };
            for resource in &seq.resource_list.resources {
                let Some(se) = resource.source_encoding.as_ref().map(|s| s.to_string()) else {
                    continue;
                };
                if descriptors.contains_key(&se) && !tracks[at].1.contains(&se) {
                    tracks[at].1.push(se);
                }
            }
        }
    }

    for (track, eds) in tracks {
        if eds.len() < 2 {
            continue;
        }
        // The first descriptor whose value differs from the first's.
        let mut odd: Option<String> = None;
        let differing: Vec<String> = ITEMS
            .iter()
            .filter_map(|&(item, value)| {
                let values: Vec<(&String, (u64, u64))> = eds
                    .iter()
                    .filter_map(|ed| Some((ed, value(descriptors[ed])?)))
                    .collect();
                let &(_, (n0, d0)) = values.first()?;
                // Rationals compare by value: 48000/1 equals 96000/2.
                let same = |&(n, d): &(u64, u64)| {
                    u128::from(n) * u128::from(d0) == u128::from(n0) * u128::from(d)
                };
                let first_odd = values.iter().find(|(_, v)| !same(v))?;
                odd.get_or_insert_with(|| first_odd.0.clone());
                let shown: Vec<String> = values
                    .iter()
                    .map(|(ed, (n, d))| match item {
                        "QuantizationBits (BitDepth)" => format!("{n} (EssenceDescriptor {ed})"),
                        _ => format!("{n}/{d} (EssenceDescriptor {ed})"),
                    })
                    .collect();
                Some(format!("{item}: {}", shown.join(", ")))
            })
            .collect();
        if differing.is_empty() {
            continue;
        }
        issues.push(
            ValidationIssue::from_rule(
                &st2067_201::EssenceNotHomogeneous,
                spec_ed, "The IAB track files of one Virtual Track differ in bit depth, frame rate or sample rate.",
            )
.with_detail(format!(
                    "IAB Virtual Track {track}: the CPL EssenceDescriptors of the IAB Track \
                     Files it references differ in {}. BitDepth, FrameRate and SampleRate \
                     shall remain constant for all IAB Track Files of an IAB Virtual Track \
                     (ST 2067-201 Homogeneous Essence). The CPL descriptors are compared, so \
                     either the bitstreams differ or a CPL descriptor does not match its \
                     Track File.",
                    differing.join("; "),
                ))
            // The CPL EssenceDescriptor that differs.
            .with_location(Location::new().with_cpl(cpl.id).with_path(match &odd {
                Some(ed) => format!(
                    "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={ed}]"
                ),
                None => format!("IABSequence[TrackId={track}]"),
            })),
        );
    }
}

#[cfg(test)]
mod namespace_tests {
    use super::*;

    /// Pin the firsthand-confirmed IAB namespace contract:
    /// - The `/ns/2067-201/2019` URI is the canonical IAB namespace declared by
    ///   2019, 2021, and 2026 IAB documents alike (firsthand-verified from the
    ///   2021 PDF line 642 and the 2026 publication's inline HTML schema).
    /// - The `/schemas/2067-201/2019` URI is the legacy form.
    /// - There is no 2021 or 2026 URI — both publications reuse 2019.
    #[test]
    fn iab_namespace_uris_match_pdf_evidence() {
        assert_eq!(URI_2019, "http://www.smpte-ra.org/ns/2067-201/2019");
        assert_eq!(
            URI_2019_SCHEMAS,
            "http://www.smpte-ra.org/schemas/2067-201/2019"
        );
    }
}

#[cfg(test)]
mod plugin_2026_tests {
    use super::*;
    use crate::cpl::parse_cpl;
    use crate::diagnostics::Severity;

    /// Minimal CPL embedding an IABEssenceDescriptor with the given
    /// `<SubDescriptors>` body. Picks a real-shape CPL skeleton (so
    /// `parse_cpl` succeeds) and substitutes the SubDescriptors body
    /// in. The CPL namespace doesn't matter for the Annex E check —
    /// the test exercises the per-validator dispatch directly.
    fn cpl_xml_with_iab_subdescriptors(subdescriptors_body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2016">
    <Id>urn:uuid:00000000-0000-0000-0000-000000000cc1</Id>
    <IssueDate>2026-06-13T12:00:00Z</IssueDate>
    <ContentTitle>T</ContentTitle>
    <EditRate>24 1</EditRate>
    <EssenceDescriptorList>
        <EssenceDescriptor>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000aaa</Id>
            <IABEssenceDescriptor>
                <SubDescriptors>
                    {subdescriptors_body}
                </SubDescriptors>
            </IABEssenceDescriptor>
        </EssenceDescriptor>
    </EssenceDescriptorList>
    <SegmentList/>
</CompositionPlaylist>"#,
        )
    }

    /// 2026 §5.10.2: "An IAB Track File should contain one instance of an
    /// IAB Channel SubDescriptor ... for each channel of each
    /// BedDefinition." With zero entries the descriptor meets that for an
    /// object-only bitstream (no BedDefinition) and misses it otherwise;
    /// the bitstream is not decoded, so this is a notice (Info) that says
    /// so, not a Warning that the recommendation is missed (review A5-9).
    #[test]
    fn plugin_2026_notes_when_iab_channel_subdescriptors_absent() {
        let xml = cpl_xml_with_iab_subdescriptors("<IABSoundfieldLabelSubDescriptor/>");
        let cpl = parse_cpl(&xml).expect("CPL should parse");
        let issues = AppIabPlugin2026.validate_cpl(&cpl);
        let hit = issues
            .iter()
            .find(|i| i.code == "ST2067-201:2026:5.10.2/IabChannelSubDescriptorRecommended")
            .unwrap_or_else(|| panic!("expected the §5.10.2 notice, got: {issues:#?}"));
        assert_eq!(hit.severity, Severity::Info);
        assert!(
            hit.full_text().contains("no BedDefinition"),
            "the notice names the object-only case: {}",
            hit.message
        );
    }

    /// 2026 does NOT fire the warning when at least one
    /// `IABChannelSubDescriptor` is present.
    #[test]
    fn plugin_2026_silent_when_iab_channel_subdescriptors_present() {
        let xml = cpl_xml_with_iab_subdescriptors(
            "<IABSoundfieldLabelSubDescriptor/>\
             <IABChannelSubDescriptor><IABBedMetaID>1</IABBedMetaID><IABChannelID>1</IABChannelID></IABChannelSubDescriptor>",
        );
        let cpl = parse_cpl(&xml).expect("CPL should parse");
        let issues = AppIabPlugin2026.validate_cpl(&cpl);
        assert!(
            !issues
                .iter()
                .any(|i| i.code.contains("IabChannelSubDescriptorRecommended")),
            "should NOT fire Annex E warning when ≥1 entry present, got: {issues:#?}"
        );
    }

    /// **The 2021 plugin must NOT fire the Annex E warning even when
    /// `IABChannelSubDescriptor` entries are absent** — the
    /// recommendation only exists in the 2026 prose.
    #[test]
    fn plugin_2021_silent_on_annex_e_recommendation() {
        let xml = cpl_xml_with_iab_subdescriptors("<IABSoundfieldLabelSubDescriptor/>");
        let cpl = parse_cpl(&xml).expect("CPL should parse");
        let issues = AppIabPlugin2021.validate_cpl(&cpl);
        assert!(
            !issues
                .iter()
                .any(|i| i.code.contains("IabChannelSubDescriptorRecommended")),
            "AppIabPlugin2021 must not emit the 2026-only Annex E code"
        );
    }

    /// Same bug as the parse_xml fuzz crash in `SmpteUl::parse`: an 8-byte
    /// group holding a 3-byte U+FEFF used to panic on a str slice. A
    /// non-hex UL must simply not match.
    #[test]
    fn ul_matches_multibyte_group_is_mismatch_not_panic() {
        let bad = "urn:smpte:ul:060e2b34.04010105.0d01\u{feff}0.01000000";
        assert_eq!(bad.split('.').nth(2).map(str::len), Some(8));
        let good = "urn:smpte:ul:060e2b34.0401010d.0d010301.021d0101";
        assert!(!ul_matches(bad, good));
        assert!(!ul_matches(good, bad));
    }

    /// A signed digit pair (`+f`) is not hex, though `from_str_radix` takes it.
    #[test]
    fn ul_matches_rejects_signed_pair() {
        let canonical = "urn:smpte:ul:060e2b34.0401010f.0d010301.02010000";
        let signed = "urn:smpte:ul:060e2b34.040101+f.0d010301.02010000";
        assert!(ul_matches(canonical, canonical));
        assert!(!ul_matches(signed, canonical));
    }
}
