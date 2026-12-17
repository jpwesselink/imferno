//! ST 2067-3 normative constraint validation.
//!
//! Implements "shall" rules from SMPTE ST 2067-3 (editions 2013 and 2016;
//! clauses are the same in both unless noted).
//! Issue codes follow the canonical shape: `ST2067-3:{year}:{clause}/{cause}`
//!
//! Covered clauses:
//! - §6.1      CompositionPlaylistType schema (non-empty lists)
//! - §6.1.8    ContentKind vocabulary under the SMPTE scopes
//! - §6.1.9    ContentVersion/Id uniqueness within ContentVersionList
//! - §6.1.17 / §6.1.18 Signer and Signature present together
//! - §6.5.2    Locale language tags (RFC 5646 well-formed)
//! - §6.5.3    Locale region subtags
//! - §6.5.4    One ContentMaturityRating per Agency
//! - §6.8      ContentVersion Id / LabelText
//! - §6.9.3    TrackId uniqueness within a segment
//! - §6.12.1   SourceEncoding → EssenceDescriptor cross-reference
//! - §6.12.5 (2020) HashAlgorithm present exactly when Hash is
//! - §6.13     Marker offset bounds
//! - §6.14.2 (2013) / §6.14.1.2 (2016) Marker label vocabulary
//! - §7.3      Sequence duration integer edit units
//!
//! Note: §7.2 (segment duration homogeneity) is enforced by the core
//! structure validator, which handles edit-rate normalisation across all
//! track types and runs on every CPL regardless of application profile.

use std::collections::{HashMap, HashSet};

use crate::diagnostics::{Location, ValidationIssue};

use crate::catalogue::st2067_3::{self, St2067_3Edition};
use crate::cpl::{CompositionPlaylist, ContentKind, CONTENT_KIND_DEFAULT_SCOPE};

// ─── Public entry point ───────────────────────────────────────────────────────

/// Validate a `CompositionPlaylist` against the normative constraints of ST 2067-3.
///
/// Runs the normative rules listed in the module documentation, against
/// the edition [`crate::validation::cpl_edition`] resolves for the CPL.
pub fn validate_cpl(cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
    validate_cpl_for(
        cpl,
        crate::validation::cpl_edition(cpl, &crate::validation::Pins::default()).edition,
    )
}

/// [`validate_cpl`] against ST 2067-3 edition `spec_ed`.
pub fn validate_cpl_for(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    validate_content_kind_vocabulary(cpl, spec_ed, &mut issues);
    validate_source_encoding_refs(cpl, spec_ed, &mut issues);
    validate_content_versions(cpl, spec_ed, &mut issues);
    validate_content_version_uniqueness(cpl, spec_ed, &mut issues);
    validate_locale_language_tags(cpl, spec_ed, &mut issues);
    validate_locale_regions(cpl, spec_ed, &mut issues);
    validate_content_maturity_agencies(cpl, spec_ed, &mut issues);
    validate_signer_signature(cpl, spec_ed, &mut issues);
    validate_hash_algorithm_presence(cpl, spec_ed, &mut issues);
    validate_hash_length_2013(cpl, spec_ed, &mut issues);
    validate_encoding_declaration(cpl, spec_ed, &mut issues);
    validate_signer_x509(cpl, spec_ed, &mut issues);
    validate_composition_timecode(cpl, spec_ed, &mut issues);
    validate_track_id_uniqueness(cpl, spec_ed, &mut issues);
    validate_sequence_duration_integer_edit_units(cpl, spec_ed, &mut issues);
    validate_marker_offsets(cpl, spec_ed, &mut issues);
    validate_marker_labels(cpl, spec_ed, &mut issues);
    validate_content_title(cpl, spec_ed, &mut issues);
    validate_resource_lists_non_empty(cpl, spec_ed, &mut issues);
    validate_resource_types(cpl, spec_ed, &mut issues);
    validate_edit_rates_not_zero(cpl, spec_ed, &mut issues);

    issues
}

// ─── §6.1.12 / §6.11.3 Edit Rate not zero ────────────────────────────────────

/// ST 2067-3 §6.1.12 and §6.11.3: an Edit Unit lasts the multiplicative
/// inverse of its Edit Rate, so a rate of zero (a zero numerator; the schema
/// rejects a zero denominator) gives Edit Units no duration.
fn validate_edit_rates_not_zero(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cpl_id = cpl.id;
    if let Some(er) = cpl.edit_rate.filter(|e| e.numerator == 0) {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_3::CompositionEditRateZero,
                spec_ed,
                "The Composition Edit Rate is zero, so its Edit Units have no duration.",
            )
            .with_detail(format!("EditRate {} {}", er.numerator, er.denominator))
            .with_location(Location::cpl_element(cpl_id, "EditRate")),
        );
    }
    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        let sl = &segment.sequence_list;
        let mut seqs = sl.all_sequences_typed();
        for m in &sl.marker_sequences {
            seqs.push((m, "Marker"));
        }
        for e in &sl.extension_sequences {
            seqs.push((e, "Extension"));
        }
        for (seq, track_type) in seqs {
            for (res_idx, resource) in seq.resource_list().resources.iter().enumerate() {
                let Some(er) = resource.edit_rate.filter(|e| e.numerator == 0) else {
                    continue;
                };
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::ResourceEditRateZero,
                        spec_ed,
                        format!(
                            "A Resource of the {track_type} Sequence has an Edit Rate of zero, so its Edit Units have no duration."
                        ),
                    )
                    .with_detail(format!(
                        "Resource {}: EditRate {} {}",
                        resource.id, er.numerator, er.denominator
                    ))
                    .with_location(
                        Location::new()
                            .with_cpl(cpl_id)
                            .with_segment(seg_idx)
                            .with_sequence(seq.id().to_string())
                            .with_resource(res_idx),
                    ),
                );
            }
        }
    }
}

// ─── §6.10 / §6.9.3.1 Resource types ────────────────────────────────────────

const XSI_NS: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// A modelled Sequence of the source XML with the `xsi:type` of each of its
/// Resources, resolved to (namespace URI, local name); `None` when the
/// Resource has no `xsi:type` or its prefix is unbound.
pub(crate) struct RawSequence {
    pub(crate) segment: usize,
    pub(crate) name: String,
    pub(crate) namespace: Option<String>,
    pub(crate) types: Vec<Option<(String, String)>>,
}

/// The modelled Sequences of `xml` (`SegmentList/Segment/SequenceList/*`)
/// with their Resource types. `None` when the XML cannot be read.
pub(crate) fn raw_sequence_resource_types(xml: &str) -> Option<Vec<RawSequence>> {
    use quick_xml::events::Event;
    use quick_xml::name::{QName, ResolveResult};

    fn bound(r: ResolveResult<'_>) -> Option<String> {
        match r {
            ResolveResult::Bound(n) => Some(n.as_ref().to_string()),
            _ => None,
        }
    }

    let mut reader = quick_xml::NsReader::from_str(xml);
    let mut out = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut segment: Option<usize> = None;
    let mut open: Option<RawSequence> = None;
    loop {
        let (ns, event) = reader.read_resolved_event().ok()?;
        let is_start = matches!(event, Event::Start(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let local = e.local_name().as_ref().to_string();
                // Depth of this element (an empty element is not pushed).
                let depth = path.len() + 1;
                let in_segment = path.len() >= 2 && path[1] == "SegmentList";
                if is_start && in_segment && depth == 3 && local == "Segment" {
                    segment = Some(segment.map_or(0, |s| s + 1));
                }
                if is_start
                    && in_segment
                    && depth == 5
                    && path[2] == "Segment"
                    && path[3] == "SequenceList"
                    && crate::cpl::MODELLED_SEQUENCE_NAMES.contains(&local.as_str())
                {
                    open = Some(RawSequence {
                        segment: segment.unwrap_or(0),
                        name: local.clone(),
                        namespace: bound(ns),
                        types: Vec::new(),
                    });
                }
                if depth == 7 && local == "Resource" && path[5] == "ResourceList" {
                    if let Some(seq) = &mut open {
                        let ty = e
                            .attributes()
                            .flatten()
                            .find(|a| {
                                let (ans, alocal) = reader.resolver().resolve_attribute(a.key);
                                bound(ans).as_deref() == Some(XSI_NS) && alocal.as_ref() == "type"
                            })
                            .and_then(|a| {
                                let v = a
                                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                    .ok()?
                                    .trim()
                                    .to_string();
                                let (tns, tlocal) = reader.resolver().resolve(QName(&v), true);
                                Some((bound(tns)?, tlocal.as_ref().to_string()))
                            });
                        seq.types.push(ty);
                    }
                }
                if is_start {
                    path.push(local);
                }
            }
            Event::End(_) => {
                if path.len() == 5 {
                    if let Some(seq) = open.take() {
                        out.push(seq);
                    }
                }
                path.pop();
            }
            Event::Eof => return Some(out),
            _ => {}
        }
    }
}

/// ST 2067-3 §6.10 (2013, 2016, 2020): "All Resources elements within a
/// Sequence shall be of the same type, as defined in [XML Schema Part 1:
/// Structures]." §6.9.3.1: "The MarkerSequence element shall contain
/// Resources that are instances or subclasses of type MarkerResourceType."
///
/// Read from the source XML (types are `xsi:type` QNames, which the model
/// does not keep); no-op without it. Only the modelled Sequence kinds are
/// checked. A MarkerSequence Resource is flagged when its type is in the
/// namespace of the MarkerSequence element (the CPL namespace, which
/// defines no subclass of MarkerResourceType) and is not
/// MarkerResourceType; a type from another namespace may be a subclass.
fn validate_resource_types(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(seqs) = cpl
        .source_xml
        .as_deref()
        .and_then(raw_sequence_resource_types)
    else {
        return;
    };
    let fmt = |(ns, local): &(String, String)| format!("{{{ns}}}{local}");
    for seq in seqs {
        let loc = Location::new().with_cpl(cpl.id).with_segment(seq.segment);
        // Distinct types in first-seen order (a set for membership, so a
        // hostile Sequence with many types stays linear).
        let mut seen: std::collections::HashSet<&(String, String)> =
            std::collections::HashSet::new();
        let mut distinct: Vec<&(String, String)> = Vec::new();
        for t in seq.types.iter().flatten() {
            if seen.insert(t) {
                distinct.push(t);
            }
        }
        if distinct.len() > 1 {
            const SHOWN: usize = 10;
            let mut listed = distinct
                .iter()
                .take(SHOWN)
                .map(|t| fmt(t))
                .collect::<Vec<_>>()
                .join(", ");
            if distinct.len() > SHOWN {
                listed.push_str(&format!(" and {} more", distinct.len() - SHOWN));
            }
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_3::ResourceTypeMixed,
                    spec_ed,
                    format!(
                        "The {} of segment {} mixes Resource types.",
                        seq.name,
                        seq.segment + 1,
                    ),
                )
                .with_detail(format!("Resource types: {listed}"))
                .with_location(loc.clone()),
            );
        }
        if seq.name == "MarkerSequence" {
            for (res_idx, t) in seq.types.iter().enumerate() {
                let Some(t) = t else { continue };
                if Some(&t.0) == seq.namespace.as_ref() && t.1 != "MarkerResourceType" {
                    issues.push(
                        ValidationIssue::from_rule(
                            &st2067_3::MarkerSequenceResourceType,
                            spec_ed,
                            format!(
                                "A MarkerSequence Resource in segment {} is not a marker Resource.",
                                seq.segment + 1,
                            ),
                        )
                        .with_detail(format!(
                            "Resource {} is a {}, not a MarkerResourceType",
                            res_idx + 1,
                            t.1
                        ))
                        .with_location(loc.clone().with_resource(res_idx)),
                    );
                }
            }
        }
    }
}

// ─── §6.1.8 ContentKind vocabulary ────────────────────────────────────────

/// ST 2067-3:2013 / 2016 §6.1.8 Table 3: ContentKind values under the
/// default scope (identical in both editions).
const CONTENT_KINDS_TABLE_3: &[&str] = &[
    "advertisement",
    "feature",
    "psa",
    "rating",
    "short",
    "teaser",
    "test",
    "trailer",
    "transitional",
    "episode",
    "highlights",
    "event",
];

/// ST 2067-3:2016 §6.1.8 Table 4: ContentKind values under the
/// `2016#content-kind` scope. This scope does not exist in the 2013 edition.
const CONTENT_KINDS_TABLE_4_2016: &[&str] = &["supplemental", "documentary"];

const CONTENT_KIND_SCOPE_2016: &str = "http://www.smpte-ra.org/schemas/2067-3/2016#content-kind";

/// The CompositionPlaylist's top-level `ContentKind` element in the source XML.
enum RawContentKind {
    /// Element present; its text exactly as written (xs:string, untrimmed).
    Present(String),
    /// The root element closed without a `ContentKind` child.
    Absent,
    /// The XML could not be scanned.
    Unreadable,
}

fn raw_content_kind(xml: &str) -> RawContentKind {
    raw_content_kind_text(xml).unwrap_or(RawContentKind::Unreadable)
}

fn raw_content_kind_text(xml: &str) -> Option<RawContentKind> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut depth = 0usize;
    let mut in_content_kind = false;
    let mut text = String::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => {
                depth += 1;
                if depth == 2 && e.local_name().as_ref() == "ContentKind" {
                    in_content_kind = true;
                }
            }
            Event::End(_) => {
                if in_content_kind && depth == 2 {
                    return Some(RawContentKind::Present(text));
                }
                if depth == 1 {
                    return Some(RawContentKind::Absent);
                }
                depth = depth.saturating_sub(1);
            }
            Event::Empty(e) => {
                if depth == 1 && e.local_name().as_ref() == "ContentKind" {
                    return Some(RawContentKind::Present(String::new()));
                }
            }
            Event::Text(t) if in_content_kind => {
                text.push_str(&quick_xml::escape::unescape(&t).ok()?);
            }
            Event::GeneralRef(r) if in_content_kind => {
                // Predefined and character references; anything else
                // makes the raw value unrecoverable here.
                let entity = format!("&{};", r.into_inner());
                text.push_str(&quick_xml::escape::unescape(&entity).ok()?);
            }
            Event::CData(c) if in_content_kind => {
                text.push_str(&c);
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

/// ST 2067-3 §6.1.8: under the default scope ContentKind shall match a value
/// of Table 3; under the 2016 scope (2016 edition only) a value of Table 4.
/// Any other scope is outside the specification.
fn validate_content_kind_vocabulary(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let scope = cpl.content_kind.effective_scope();
    let is_2013_edition = spec_ed == St2067_3Edition::V2013;
    let (allowed, table) = if scope == CONTENT_KIND_DEFAULT_SCOPE {
        (CONTENT_KINDS_TABLE_3, "Table 3")
    } else if scope == CONTENT_KIND_SCOPE_2016 && !is_2013_edition {
        (CONTENT_KINDS_TABLE_4_2016, "Table 4")
    } else {
        return;
    };

    use RawContentKind::{Absent, Present, Unreadable};
    // "shall match" is an exact, case-sensitive comparison. `ContentKind::parse`
    // folds case variants and synonyms ("Feature", "PSA", ...) into named
    // variants, so compare the raw element text from the source XML when
    // it is available. ContentKindType extends xs:string, so leading and
    // trailing whitespace is part of the value and is not trimmed.
    let raw = cpl
        .source_xml
        .as_deref()
        .map_or(RawContentKind::Unreadable, raw_content_kind);
    let value = match raw {
        Present(raw) => raw,
        // ContentKind is optional (minOccurs="0" in the 2013 and 2016
        // schemas): nothing to check.
        Absent => return,
        // No usable source XML (e.g. a CPL built in memory or deserialised
        // from JSON): best effort from the parsed variant. Folded
        // spellings cannot be recovered here, and the parser's default for
        // a missing element (`Other("unknown")`, no scope) is treated as
        // absent.
        Unreadable => match &cpl.content_kind.kind {
            ContentKind::Other(s) if s == "unknown" && cpl.content_kind.scope.is_none() => {
                return;
            }
            ContentKind::Feature => "feature".to_string(),
            ContentKind::Trailer => "trailer".to_string(),
            ContentKind::Test => "test".to_string(),
            ContentKind::Teaser => "teaser".to_string(),
            ContentKind::Advertisement => "advertisement".to_string(),
            ContentKind::Episode => "episode".to_string(),
            ContentKind::Short => "short".to_string(),
            ContentKind::PublicServiceAnnouncement => "psa".to_string(),
            ContentKind::Promo => "promo".to_string(),
            ContentKind::RatingBump => "rating-bump".to_string(),
            ContentKind::Commercial => "commercial".to_string(),
            ContentKind::Other(s) => s.clone(),
        },
    };

    if !allowed.contains(&value.as_str()) {
        use crate::diagnostics::Edition;
        let folded = near_miss(allowed, &value);
        let default_scope = if scope == CONTENT_KIND_DEFAULT_SCOPE {
            " (the default)"
        } else {
            ""
        };
        let mut issue = ValidationIssue::from_rule(&st2067_3::ContentKindUnknown, spec_ed, "")
            .with_location(Location::cpl_element(cpl.id, "ContentKind"));
        // The clause of the edition applied, from the rule table.
        issue.message = format!(
            "ContentKind {value:?} is not a value ST 2067-3:{} allows{folded}.",
            spec_ed.label(),
        );
        issue.detail = Some(format!(
            "{table} (§{}) values for scope {scope}{default_scope}: {}.",
            issue.clause,
            allowed.join(", "),
        ));
        issues.push(issue);
    }
}

// ─── §6.12.1 SourceEncoding cross-reference ───────────────────────────────────

/// ST 2067-3 §6.12.1: `SourceEncoding` shall reference an `EssenceDescriptor/Id` in the CPL.
fn validate_source_encoding_refs(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cpl_id = cpl.id;

    let ed_ids: HashSet<String> = cpl
        .essence_descriptor_list
        .as_ref()
        .map(|edl| {
            edl.essence_descriptors
                .iter()
                .map(|ed| ed.id.to_string())
                .collect()
        })
        .unwrap_or_default();

    let has_edl = cpl.essence_descriptor_list.is_some();

    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        let sl = &segment.sequence_list;

        let all_seqs = sl.all_sequences_typed();

        for (seq, track_type) in all_seqs {
            for (res_idx, resource) in seq.resource_list().resources.iter().enumerate() {
                if let Some(ref se) = resource.source_encoding {
                    let se_str = se.to_string();
                    let res_loc = Location::new()
                        .with_cpl(cpl_id)
                        .with_segment(seg_idx)
                        .with_sequence(seq.id().to_string())
                        .with_resource(res_idx);

                    if !has_edl {
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_3::SourceEncodingNoEssenceDescriptorList,
                                spec_ed,
                                format!(
                                    "A {track_type} Resource has a SourceEncoding, but the CPL \
                                     has no EssenceDescriptorList."
                                ),
                            )
                            .with_detail(format!(
                                "Resource {}; SourceEncoding {se_str}",
                                res_idx + 1
                            ))
                            .with_location(res_loc),
                        );
                    } else if !ed_ids.contains(&se_str) {
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_3::SourceEncodingUnresolved,
                                spec_ed,
                                format!(
                                    "A {track_type} Resource refers to an EssenceDescriptor the \
                                     CPL does not have."
                                ),
                            )
                            .with_detail(format!(
                                "Resource {}; SourceEncoding {se_str}",
                                res_idx + 1
                            ))
                            .with_location(res_loc),
                        );
                    }
                }
            }
        }
    }

    // Warn if EDL is present but empty
    if let Some(ref edl) = cpl.essence_descriptor_list {
        if edl.essence_descriptors.is_empty() {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_3::EssenceDescriptorListEmpty,
                    spec_ed,
                    "The EssenceDescriptorList is empty.",
                )
                .with_location(Location::cpl_element(cpl_id, "EssenceDescriptorList")),
            );
        }
    }
}

// ─── §6.1 / §6.8 ContentVersionList ─────────────────────────────────────────────────

/// ST 2067-3 §6.1 (schema) / §6.8: ContentVersionList, ContentVersion/Id and ContentVersion/LabelText constraints.
fn validate_content_versions(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cvl = match &cpl.content_version_list {
        Some(cvl) => cvl,
        None => return,
    };
    let at = |path: String| Location::cpl_element(cpl.id, format!("ContentVersionList{path}"));

    if cvl.content_versions.is_empty() {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_3::ContentVersionListEmpty,
                spec_ed,
                "The ContentVersionList is empty; it needs at least one ContentVersion.",
            )
            .with_location(at(String::new())),
        );
        return;
    }

    for (i, cv) in cvl.content_versions.iter().enumerate() {
        if cv.id.trim().is_empty() {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_3::ContentVersionIdInvalid,
                    spec_ed,
                    format!(
                        "ContentVersion {} has an empty Id; it must be a URI.",
                        i + 1
                    ),
                )
                .with_location(at(format!("/ContentVersion[{}]/Id", i + 1))),
            );
        }
        if cv.label_text.is_none() {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_3::ContentVersionLabelTextMissing,
                    spec_ed,
                    format!("ContentVersion {} has no LabelText.", i + 1),
                )
                .with_detail(format!("ContentVersion Id {}", cv.id))
                .with_location(at(format!("/ContentVersion[{}]", i + 1))),
            );
        }
    }
}

// ─── §6.5.2 Locale language tags ──────────────────────────────────────────────

/// ST 2067-3 §6.5.2: each Language "shall be a Language Tag as specified in
/// RFC 5646"; checked for well-formedness ([`is_well_formed_language_tag`]).
fn validate_locale_language_tags(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let ll = match &cpl.locale_list {
        Some(ll) => ll,
        None => return,
    };

    for (i, locale) in ll.locales.iter().enumerate() {
        if let Some(ref lang_list) = locale.language_list {
            for (k, tag) in lang_list.languages.iter().enumerate() {
                let s = tag.as_str();
                if !is_well_formed_language_tag(s) {
                    issues.push(
                        ValidationIssue::from_rule(
                            &st2067_3::LocaleLanguageTagInvalid,
                            spec_ed,
                            format!(
                                "Locale {} has language '{s}', which is not a valid language tag.",
                                i + 1
                            ),
                        )
                        .with_detail("Not a well-formed RFC 5646 Language-Tag")
                        .with_location(Location::cpl_element(
                            cpl.id,
                            format!(
                                "LocaleList/Locale[{}]/LanguageList/Language[{}]",
                                i + 1,
                                k + 1
                            ),
                        )),
                    );
                }
            }
        }
    }
}

/// RFC 5646 §2.1 irregular grandfathered tags (the regular ones also match
/// the `langtag` production).
const IRREGULAR_GRANDFATHERED: &[&str] = &[
    "en-GB-oed",
    "i-ami",
    "i-bnn",
    "i-default",
    "i-enochian",
    "i-hak",
    "i-klingon",
    "i-lux",
    "i-mingo",
    "i-navajo",
    "i-pwn",
    "i-tao",
    "i-tay",
    "i-tsu",
    "sgn-BE-FR",
    "sgn-BE-NL",
    "sgn-CH-DE",
];

/// `tag` is a well-formed `Language-Tag` per the RFC 5646 §2.1 ABNF
/// (`langtag / privateuse / grandfathered`, case-insensitive). Whether the
/// subtags are registered (a "valid" tag, §2.2.9) is not checked.
pub(crate) fn is_well_formed_language_tag(tag: &str) -> bool {
    if IRREGULAR_GRANDFATHERED
        .iter()
        .any(|g| g.eq_ignore_ascii_case(tag))
    {
        return true;
    }
    let subtags: Vec<&str> = tag.split('-').collect();
    if subtags
        .iter()
        .any(|s| s.is_empty() || s.len() > 8 || !s.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        return false;
    }
    let alpha = |s: &str| s.bytes().all(|b| b.is_ascii_alphabetic());
    // privateuse = "x" 1*("-" (1*8alphanum))
    let private_use = |rest: &[&str]| !rest.is_empty();

    let mut i = 0;
    let n = subtags.len();
    if subtags[0].eq_ignore_ascii_case("x") {
        return private_use(&subtags[1..]);
    }
    // language = 2*3ALPHA ["-" extlang] / 4ALPHA / 5*8ALPHA
    let lang = subtags[0];
    if !alpha(lang) || lang.len() < 2 {
        return false;
    }
    i += 1;
    if lang.len() <= 3 {
        // extlang = 3ALPHA *2("-" 3ALPHA)
        let mut ext = 0;
        while i < n && ext < 3 && subtags[i].len() == 3 && alpha(subtags[i]) {
            i += 1;
            ext += 1;
        }
    }
    // script = 4ALPHA
    if i < n && subtags[i].len() == 4 && alpha(subtags[i]) {
        i += 1;
    }
    // region = 2ALPHA / 3DIGIT
    if i < n && is_region_subtag(subtags[i]) {
        i += 1;
    }
    // variant = 5*8alphanum / (DIGIT 3alphanum)
    while i < n
        && (subtags[i].len() >= 5
            || (subtags[i].len() == 4 && subtags[i].as_bytes()[0].is_ascii_digit()))
    {
        i += 1;
    }
    // extension = singleton 1*("-" (2*8alphanum)); singleton is not "x"
    while i < n && subtags[i].len() == 1 && !subtags[i].eq_ignore_ascii_case("x") {
        i += 1;
        let start = i;
        while i < n && subtags[i].len() >= 2 {
            i += 1;
        }
        if i == start {
            return false;
        }
    }
    // ["-" privateuse]
    if i < n && subtags[i].eq_ignore_ascii_case("x") {
        return private_use(&subtags[i + 1..]);
    }
    i == n
}

/// `s` is a region subtag per RFC 5646 §2.1 (`2ALPHA / 3DIGIT`).
fn is_region_subtag(s: &str) -> bool {
    (s.len() == 2 && s.bytes().all(|b| b.is_ascii_alphabetic()))
        || (s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit()))
}

// ─── §6.5.3 Region subtags ────────────────────────────────────────────────────

/// ST 2067-3 §6.5.3: each Region shall be a valid region subtag of the
/// Language Subtag Registry. The syntax (2ALPHA / 3DIGIT) is checked; the
/// registry itself is not consulted.
fn validate_locale_regions(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(ll) = &cpl.locale_list else { return };
    for (i, locale) in ll.locales.iter().enumerate() {
        let Some(rl) = &locale.region_list else {
            continue;
        };
        for (k, region) in rl.regions.iter().enumerate() {
            if !is_region_subtag(region) {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::LocaleRegionInvalid,
                        spec_ed,
                        format!(
                            "Locale {} has region '{region}', which is not a valid region code.",
                            i + 1
                        ),
                    )
                    .with_detail("A region subtag is two letters or three digits (RFC 5646)")
                    .with_location(Location::cpl_element(
                        cpl.id,
                        format!("LocaleList/Locale[{}]/RegionList/Region[{}]", i + 1, k + 1),
                    )),
                );
            }
        }
    }
}

// ─── §6.5.4 One ContentMaturityRating per Agency ──────────────────────────────

/// ST 2067-3 §6.5.4: "There shall be only one ContentMaturityRating element
/// with a given value of the Agency element", within a Locale's
/// ContentMaturityRatingList.
fn validate_content_maturity_agencies(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(ll) = &cpl.locale_list else { return };
    for (i, locale) in ll.locales.iter().enumerate() {
        let Some(list) = &locale.content_maturity_rating_list else {
            continue;
        };
        let mut seen = HashSet::new();
        for (k, rating) in list.ratings.iter().enumerate() {
            // xs:anyURI collapses whitespace.
            let agency = rating
                .agency
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let at = || {
                Location::cpl_element(
                    cpl.id,
                    format!(
                        "LocaleList/Locale[{}]/ContentMaturityRatingList/ContentMaturityRating[{}]/Agency",
                        i + 1,
                        k + 1
                    ),
                )
            };
            if agency.is_empty() {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::ContentMaturityRatingAgencyEmpty,
                        spec_ed,
                        format!(
                            "A ContentMaturityRating of locale {} names no agency: its Agency is empty.",
                            i + 1
                        ),
                    )
                    .with_location(at()),
                );
                continue;
            }
            if !seen.insert(agency.clone()) {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::ContentMaturityRatingAgencyDuplicate,
                        spec_ed,
                        format!(
                            "Locale {} has two ContentMaturityRatings from the same agency.",
                            i + 1
                        ),
                    )
                    .with_detail(format!("Agency {agency}"))
                    .with_location(Location::cpl_element(
                        cpl.id,
                        format!(
                            "LocaleList/Locale[{}]/ContentMaturityRatingList/ContentMaturityRating[{}]",
                            i + 1,
                            k + 1
                        ),
                    )),
                );
            }
        }
    }
}

// ─── §6.1.17 / §6.1.18 Signer and Signature ───────────────────────────────────

/// ST 2067-3 §6.1.17: "If the Signer element is present, then the Signature
/// element shall also be present." §6.1.18: "If the Signature element is
/// present, then the Signer element shall be present."
fn validate_signer_signature(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    if cpl.has_signer && !cpl.has_signature {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_3::SignerWithoutSignature,
                spec_ed,
                "The CPL has a Signer but no Signature.",
            )
            .with_location(Location::cpl_element(cpl.id, "Signer")),
        );
    }
    if cpl.has_signature && !cpl.has_signer {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_3::SignatureWithoutSigner,
                spec_ed,
                "The CPL has a Signature but no Signer.",
            )
            .with_location(Location::cpl_element(cpl.id, "Signature")),
        );
    }
}

// ─── §6.12.5 HashAlgorithm ────────────────────────────────────────────────────

/// The Hash and HashAlgorithm children of one `Resource` element of a CPL's
/// source XML.
#[derive(Debug, Default)]
pub(crate) struct RawResourceHash {
    /// The Resource Id as written.
    pub id: String,
    /// The TrackFileId as written (empty when absent).
    pub track_file_id: String,
    /// The Hash text (trimmed), when the element is present.
    pub hash: Option<String>,
    /// The `Algorithm` attribute of HashAlgorithm (empty when the element has
    /// none), when the element is present.
    pub hash_algorithm: Option<String>,
}

/// The Hash / HashAlgorithm children of every `Resource` element of `xml`,
/// in document order (imferno's parsed Resource has no HashAlgorithm).
/// `None` when the XML cannot be read.
pub(crate) fn raw_resource_hashes(xml: &str) -> Option<Vec<RawResourceHash>> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut out = Vec::new();
    let mut depth = 0usize;
    // (depth of the open Resource, its record)
    let mut cur: Option<(usize, RawResourceHash)> = None;
    // Local name of the open direct child of the Resource.
    let mut child: Option<String> = None;
    let mut text = String::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => {
                depth += 1;
                let local = e.local_name().as_ref().to_string();
                match &mut cur {
                    None if local == "Resource" => cur = Some((depth, RawResourceHash::default())),
                    Some((d, r)) if depth == *d + 1 => {
                        if local == "HashAlgorithm" {
                            r.hash_algorithm = Some(algorithm_attr(&e));
                        }
                        child = Some(local);
                        text.clear();
                    }
                    _ => {}
                }
            }
            Event::Empty(e) => {
                let local = e.local_name();
                if let Some((d, r)) = &mut cur {
                    if depth == *d {
                        match local.as_ref() {
                            "HashAlgorithm" => r.hash_algorithm = Some(algorithm_attr(&e)),
                            "Hash" => r.hash = Some(String::new()),
                            _ => {}
                        }
                    }
                }
            }
            Event::Text(t) if child.is_some() => {
                text.push_str(&quick_xml::escape::unescape(&t).ok()?);
            }
            Event::End(_) => {
                if let Some((d, r)) = &mut cur {
                    if depth == *d + 1 {
                        match child.take().as_deref() {
                            Some("Id") => r.id = text.trim().to_string(),
                            Some("TrackFileId") => r.track_file_id = text.trim().to_string(),
                            Some("Hash") => r.hash = Some(text.trim().to_string()),
                            _ => {}
                        }
                    } else if depth == *d {
                        out.push(cur.take().expect("open Resource").1);
                    }
                }
                depth = depth.saturating_sub(1);
            }
            Event::Eof => return Some(out),
            _ => {}
        }
    }
}

fn algorithm_attr(e: &quick_xml::events::BytesStart<'_>) -> String {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == "Algorithm")
        .and_then(|a| {
            a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(|v| v.trim().to_string())
        })
        .unwrap_or_default()
}

/// ST 2067-3:2020 §6.12.5: "The HashAlgorithm element shall be present if
/// the Hash element is present, and shall be absent otherwise." 2013 has no
/// HashAlgorithm; the 2016 sentence ("if the Hash algorithm is present") is
/// not checked (see the catalogue row).
fn validate_hash_algorithm_presence(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    if !st2067_3::HashAlgorithmMissing.in_edition(spec_ed)
        && !st2067_3::HashAlgorithmWithoutHash.in_edition(spec_ed)
    {
        return;
    }
    let Some(resources) = cpl.source_xml.as_deref().and_then(raw_resource_hashes) else {
        return;
    };
    for r in resources {
        let (rule, what): (&'static crate::diagnostics::rule::Rule<St2067_3Edition>, _) =
            match (&r.hash, &r.hash_algorithm) {
                (Some(_), None) => (
                    &st2067_3::HashAlgorithmMissing,
                    "A CPL Resource has a Hash but no HashAlgorithm.",
                ),
                (None, Some(_)) => (
                    &st2067_3::HashAlgorithmWithoutHash,
                    "A CPL Resource has a HashAlgorithm but no Hash.",
                ),
                _ => continue,
            };
        if !rule.in_edition(spec_ed) {
            continue;
        }
        issues.push(
            ValidationIssue::from_rule(rule, spec_ed, what)
                .with_detail(format!("Resource {}", r.id))
                .with_location(Location::new().with_cpl(cpl.id).with_resource_id(&r.id)),
        );
    }
}

// ─── §6.12.4 (2013) Hash length ──────────────────────────────────────────────

/// ST 2013 §6.12.4 names SHA-256 but a 160-bit result: a Hash that is
/// neither 160 nor 256 bits long is wrong under either reading.
fn validate_hash_length_2013(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    use base64::Engine;
    if !st2067_3::ResourceHashLength.in_edition(spec_ed) {
        return;
    }
    let Some(resources) = cpl.source_xml.as_deref().and_then(raw_resource_hashes) else {
        return;
    };
    for r in resources {
        let Some(hash) = &r.hash else { continue };
        let written: String = hash.split_whitespace().collect();
        // Not Base64 at all: the schema reports it.
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&written) else {
            continue;
        };
        if bytes.len() == 20 || bytes.len() == 32 {
            continue;
        }
        issues.push(
            ValidationIssue::from_rule(
                &st2067_3::ResourceHashLength,
                spec_ed,
                "A CPL Resource Hash has the wrong length for its digest.",
            )
            .with_detail(format!(
                "Resource {}: Hash '{written}' is {} bits; 160 or 256 bits expected",
                r.id,
                bytes.len() * 8
            ))
            .with_location(Location::new().with_cpl(cpl.id).with_resource_id(&r.id)),
        );
    }
}

// ─── §5.2 Character encoding ─────────────────────────────────────────────────

/// ST 2067-3 §5.2: the CPL is encoded in UTF-8; a declaration naming
/// another encoding says it is not.
fn validate_encoding_declaration(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let detail = if cpl.utf16 {
        "It is encoded in UTF-16; it was decoded to read it".to_string()
    } else if cpl.not_utf8 {
        "It holds bytes that are not UTF-8 text; they were replaced to read the rest".to_string()
    } else {
        let Some(encoding) = cpl
            .source_xml
            .as_deref()
            .and_then(crate::assetmap::declares_other_than_utf8)
        else {
            return;
        };
        format!("Its XML declaration names the encoding '{encoding}'")
    };
    issues.push(
        ValidationIssue::from_rule(
            &st2067_3::CplNotUtf8,
            spec_ed,
            "The CPL is not encoded in UTF-8.",
        )
        .with_detail(detail)
        .with_location(Location::new().with_cpl(cpl.id)),
    );
}

// ─── §6.1.17 Signer with X.509 ───────────────────────────────────────────────

/// ST 2067-3 §6.1.17: with X.509 certificates, the Signer holds one
/// X509Data with one X509IssuerSerial.
fn validate_signer_x509(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    if !cpl.has_signer {
        return;
    }
    let Some(form) = cpl.source_xml.as_deref().map(crate::dsig::read) else {
        return;
    };
    if form.too_deep {
        issues.push(
            ValidationIssue::from_rule(
                &crate::catalogue::imferno::SignatureNotValidated,
                crate::catalogue::imferno::ImfernoEdition::Current,
                "Skipped checking the Signer of the CPL.",
            )
            .with_detail(format!(
                "Its elements nest deeper than {} levels",
                crate::dsig::MAX_DEPTH
            ))
            .with_location(Location::new().with_cpl(cpl.id)),
        );
        return;
    }
    if !form.signer || !form.uses_x509() || form.signer_has_one_issuer_serial() {
        return;
    }
    issues.push(
        ValidationIssue::from_rule(
            &st2067_3::SignerX509Data,
            spec_ed,
            "The CPL Signer does not name one certificate.",
        )
        .with_detail(format!(
            "Signer holds {} X509Data element(s) with {} X509IssuerSerial element(s); one of \
             each is required when X.509 certificates are used",
            form.signer_x509.len(),
            form.signer_x509
                .iter()
                .map(|x| x.issuer_serials)
                .sum::<usize>()
        ))
        .with_location(Location::cpl_element(cpl.id, "Signer")),
    );
}

// ─── §6.2.1.2 / §6.3 Composition timecode ────────────────────────────────────

/// ST 2067-3 §6.2.1.2 and §6.3 with Clause 8: TimecodeRate is the nearest
/// integer to the Composition Edit Rate, and the TimecodeStartAddress
/// fields are those of a timecode at that rate.
fn validate_composition_timecode(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(tc) = &cpl.composition_timecode else {
        return;
    };
    let Some(rate) = tc.timecode_rate.filter(|r| (1..=60).contains(r)) else {
        return;
    };
    let at = |el: &str| Location::cpl_element(cpl.id, format!("CompositionTimecode/{el}"));
    if let Some(er) = cpl.edit_rate.filter(|e| e.denominator != 0) {
        let (n, d) = (u64::from(er.numerator), u64::from(er.denominator));
        // Nearest integer of n/d, unless exactly halfway.
        let (q, r) = (n / d, n % d);
        let nearest = match (2 * r).cmp(&d) {
            std::cmp::Ordering::Less => Some(q),
            std::cmp::Ordering::Greater => Some(q + 1),
            std::cmp::Ordering::Equal => None,
        };
        if let Some(nearest) = nearest.filter(|v| *v != u64::from(rate)) {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_3::TimecodeRateMismatch,
                    spec_ed,
                    "The CPL TimecodeRate does not match its Edit Rate.",
                )
                .with_detail(format!(
                    "TimecodeRate {rate}; the Composition Edit Rate {}/{} rounds to {nearest}",
                    er.numerator, er.denominator
                ))
                .with_location(at("TimecodeRate")),
            );
        }
    }
    let Some(address) = tc.timecode_start_address.as_deref() else {
        return;
    };
    let fields: Vec<u32> = address
        .trim()
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|f| f.parse().ok())
        .collect();
    let [hours, minutes, seconds, frames] = fields.as_slice() else {
        return; // the schema reports the form
    };
    let counts = if rate <= 30 { rate } else { rate.div_ceil(2) };
    let mut wrong = Vec::new();
    if *hours > 23 {
        wrong.push(format!("hours {hours} (0 to 23)"));
    }
    if *frames >= counts {
        wrong.push(format!("frames {frames} (0 to {})", counts - 1));
    }
    if !wrong.is_empty() {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_3::TimecodeStartAddressOutOfRange,
                spec_ed,
                "The CPL TimecodeStartAddress is not a valid timecode.",
            )
            .with_detail(format!(
                "TimecodeStartAddress {address} at TimecodeRate {rate}: {}",
                wrong.join(", ")
            ))
            .with_location(at("TimecodeStartAddress")),
        );
    }
    // Drop-frame counting (ST 12-1:2014 §5.2.2): frame numbers 00 and 01
    // are left out at the start of every minute except minutes 00, 10, 20,
    // 30, 40 and 50. At TimecodeRate 30 Clause 8 makes the count subject to
    // those rules; at 60 the timecode counts frame pairs, which ST 12-1 says
    // the same counting "may" be applied to.
    let dropped = tc.timecode_drop_frame == Some(true)
        && *seconds == 0
        && *frames < 2
        && *minutes % 10 != 0
        && *minutes < 60;
    let rule = match rate {
        30 => Some((&st2067_3::TimecodeStartAddressDropped, "frames 00 and 01")),
        60 => Some((
            &st2067_3::TimecodeStartAddressDroppedPair,
            "frame pairs 00 and 01 (frames 00 to 03)",
        )),
        _ => None,
    };
    if let Some((rule, skipped)) = rule.filter(|(rule, _)| dropped && rule.in_edition(spec_ed)) {
        issues.push(
            ValidationIssue::from_rule(
                rule,
                spec_ed,
                "The CPL TimecodeStartAddress is a frame that drop-frame timecode skips.",
            )
            .with_detail(format!(
                "TimecodeStartAddress {address} at TimecodeRate {rate} with TimecodeDropFrame \
                 true: drop-frame counting leaves out {skipped} at the start of minute \
                 {minutes:02}, as of every minute not divisible by 10"
            ))
            .with_location(at("TimecodeStartAddress")),
        );
    }
}

// ─── §6.12.3 KeyId ───────────────────────────────────────────────────────────

/// Whether `ul` is the MXF-GC Frame-wrapped Encrypted Data essence
/// container label (any version byte).
pub(crate) fn is_encrypted_container(ul: &str) -> bool {
    let hex: String = ul
        .trim()
        .to_ascii_lowercase()
        .trim_start_matches("urn:smpte:ul:")
        .chars()
        .filter(|c| *c != '.')
        .collect();
    hex.len() == 32 && hex.starts_with("060e2b34040101") && &hex[16..] == "0d010301020b0100"
}

/// How a Track File was seen to be encrypted, for ST 2067-3 §6.12.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrackFileEncryption {
    /// The header partition pack lists the encrypted essence container.
    Header,
    /// The essence holds an encrypted triplet (ST 429-6), its key at this
    /// offset.
    Triplet(u64),
}

/// How Track File `track_file` is encrypted: from `containers`, the
/// Essence Container labels of its header partition pack, else from
/// `first_triplet`, the offset of the first encrypted triplet of its
/// essence (called only when the header says nothing and some Resource of
/// `cpls` uses the Track File without a KeyId).
pub(crate) fn track_file_encryption<'a>(
    cpls: impl IntoIterator<Item = &'a CompositionPlaylist>,
    track_file: crate::assetmap::ImfUuid,
    containers: &[String],
    first_triplet: impl FnOnce() -> Option<u64>,
) -> Option<TrackFileEncryption> {
    if containers.iter().any(|c| is_encrypted_container(c)) {
        return Some(TrackFileEncryption::Header);
    }
    let without_key_id = cpls.into_iter().any(|cpl| {
        cpl.segment_list.segments.iter().any(|segment| {
            segment
                .sequence_list
                .referencing_sequences()
                .iter()
                .any(|seq| {
                    seq.resource_list()
                        .resources
                        .iter()
                        .any(|r| r.track_file_id == Some(track_file) && r.key_id.is_none())
                })
        })
    });
    if !without_key_id {
        return None;
    }
    first_triplet().map(TrackFileEncryption::Triplet)
}

/// ST 2067-3 §6.12.3: KeyId is present when any part of the Track File is
/// encrypted. `encryption` says how Track File `track_file` was seen to be
/// encrypted (`None`: it was not); the Resources of `cpl` that use it
/// without a KeyId are reported.
pub(crate) fn key_id_missing(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    track_file: crate::assetmap::ImfUuid,
    encryption: Option<TrackFileEncryption>,
) -> Vec<ValidationIssue> {
    let Some(encryption) = encryption else {
        return Vec::new();
    };
    let how = match encryption {
        TrackFileEncryption::Header => {
            format!("the header of Track File {track_file} lists the encrypted essence container")
        }
        TrackFileEncryption::Triplet(at) => format!(
            "the essence of Track File {track_file} holds an encrypted triplet at byte {at}"
        ),
    };
    let mut out = Vec::new();
    for segment in &cpl.segment_list.segments {
        for seq in segment.sequence_list.referencing_sequences() {
            for r in &seq.resource_list().resources {
                if r.track_file_id == Some(track_file) && r.key_id.is_none() {
                    out.push(
                        ValidationIssue::from_rule(
                            &st2067_3::KeyIdMissing,
                            spec_ed,
                            "A CPL Resource uses an encrypted Track File but has no KeyId.",
                        )
                        .with_detail(format!("Resource {}: {how}", r.id))
                        .with_location(
                            Location::new()
                                .with_cpl(cpl.id)
                                .with_resource_id(r.id.to_string()),
                        )
                        .with_context("asset_uuid", track_file.to_string()),
                    );
                }
            }
        }
    }
    out
}

// ─── §6.1.7 ContentTitle ─────────────────────────────────────────────────────

/// ST 2067-3 §6.1.7: ContentTitle shall contain a human-readable title; an
/// empty (or whitespace-only) value contains none.
fn validate_content_title(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    if cpl.content_title.text.trim().is_empty() {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_3::ContentTitleEmpty,
                spec_ed,
                "The CPL ContentTitle is empty; it needs a human-readable title.",
            )
            .with_location(Location::cpl_element(cpl.id, "ContentTitle")),
        );
    }
}

// ─── §6.10 ResourceList ──────────────────────────────────────────────────────

/// ST 2067-3 §6.10 (SequenceType schema): ResourceList holds one or more
/// Resource elements. The runtime XSD layer does not see this: sequences sit
/// in an `xs:any namespace="##other" processContents="lax"` slot.
fn validate_resource_lists_non_empty(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        let sl = &segment.sequence_list;
        let mut all_seqs = sl.all_sequences_typed();
        for s in &sl.marker_sequences {
            all_seqs.push((s, "MarkerSequence"));
        }
        for (seq, track_type) in all_seqs {
            if seq.resource_list().resources.is_empty() {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::ResourceListEmpty,
                        spec_ed,
                        format!(
                            "A {track_type} in segment {} has no Resources.",
                            seg_idx + 1
                        ),
                    )
                    .with_location(
                        Location::new()
                            .with_cpl(cpl.id)
                            .with_segment(seg_idx)
                            .with_sequence(seq.id().to_string()),
                    ),
                );
            }
        }
    }
}

// ─── §6.9.3 TrackId uniqueness ──────────────────────────────────────────────────

/// ST 2067-3 §6.9.3: TrackId values shall be unique within each segment.
fn validate_track_id_uniqueness(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cpl_id = cpl.id;

    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        let sl = &segment.sequence_list;
        let mut seen: HashSet<String> = HashSet::new();

        // Include marker sequences for track ID uniqueness check
        let mut all_seqs = sl.all_sequences_typed();
        for s in &sl.marker_sequences {
            all_seqs.push((s, "MarkerSequence"));
        }

        // How many Sequences of each Id came so far: the path names the
        // n-th of an Id (a duplicated Sequence has its Id too).
        let mut ids: HashMap<String, usize> = HashMap::new();
        for (seq, track_type) in all_seqs {
            let id = seq.track_id().to_string();
            let seq_id = seq.id().to_string();
            let nth = ids.entry(seq_id.clone()).or_default();
            *nth += 1;
            let nth = *nth;
            if !seen.insert(id.clone()) {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::TrackIdNotUnique,
                        spec_ed,
                        format!(
                            "Two Sequences in segment {seg} have the same TrackId.",
                            seg = seg_idx + 1,
                        ),
                    )
                    .with_detail(format!("TrackId {id} ({track_type})"))
                    .with_location(Location::cpl_element(
                        cpl_id,
                        format!(
                            "SegmentList/Segment[{}]/SequenceList/*[Id={seq_id}#{nth}]",
                            seg_idx + 1
                        ),
                    )),
                );
            }
        }
    }
}

// ─── §6.13 Marker offset bounds ──────────────────────────────────────────────

/// ST 2067-3 §6.13: a Marker Offset shall not exceed the IntrinsicDuration of its resource.
fn validate_marker_offsets(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cpl_id = cpl.id;

    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        for seq in &segment.sequence_list.marker_sequences {
            for (res_idx, resource) in seq.resource_list.resources.iter().enumerate() {
                // §6.13: IntrinsicDuration shall be equal or larger than the
                // largest marker Offset. EntryPoint/SourceDuration (the
                // playable region) do not constrain Offset.
                let intrinsic_duration = resource.intrinsic_duration;

                for marker in &resource.markers {
                    if marker.offset > intrinsic_duration {
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_3::MarkerOffsetOutOfRange,
                                spec_ed,
                                format!(
                                    "Marker '{}' is placed after the end of its Resource.",
                                    marker.label,
                                ),
                            )
                            .with_detail(format!(
                                "Offset {} exceeds the Resource IntrinsicDuration {}",
                                marker.offset, intrinsic_duration
                            ))
                            .with_location(
                                Location::new()
                                    .with_cpl(cpl_id)
                                    .with_segment(seg_idx)
                                    .with_sequence(seq.id.to_string())
                                    .with_resource(res_idx),
                            ),
                        );
                    }
                }
            }
        }
    }
}

// ─── Marker label vocabulary (§6.14.2 / §6.14.1.2) ───────────────────────────

const SMPTE_MARKER_SCOPE: &str = "http://www.smpte-ra.org/schemas/2067-3/2013#standard-markers";

const SMPTE_MARKER_SCOPE_2016: &str =
    "http://www.smpte-ra.org/schemas/2067-3/2016#standard-markers";

/// Labels for the default `2013#standard-markers` scope: ST 2067-3:2013
/// §6.14.2 Table 19, repeated unchanged in ST 2067-3:2016 §6.14.1.2 Table 21.
const STANDARD_MARKER_LABELS_2013: &[&str] = &[
    "FFBT", "FFCB", "FFCL", "FFDL", "FFEC", "FFHS", "FFMC", "FFOB", "FFOC", "FFOI", "FFSP", "FFTC",
    "FFTS", "FTXC", "FTXE", "FTXM", "LFBT", "LFCB", "LFCL", "LFDL", "LFEC", "LFHS", "LFMC", "LFOB",
    "LFOC", "LFOI", "LFSP", "LFTC", "LFTS", "LTXC", "LTXE", "LTXM", "FPCI", "FFCO", "LFCO", "FFOA",
    "LFOA",
];

/// Labels for the `2016#standard-markers` scope: ST 2067-3:2016 §6.14.1.2
/// Table 21. This scope does not exist in the 2013 edition.
const STANDARD_MARKER_LABELS_2016: &[&str] = &["FFDC", "LFDC"];

/// Labels for the `2020#standard-markers` scope: ST 2067-3:2020 §6.14.1.2
/// Table 21. This scope exists only in the 2020 edition.
const STANDARD_MARKER_LABELS_2020: &[&str] = &["FFEI", "FFER", "FFUN", "LFEI", "LFER", "LFUN"];

/// What to write instead of `value`, when it differs from an allowed value
/// only in surrounding whitespace or in case: both are part of an
/// `xs:string` value, so " feature" and "Feature" are not "feature".
fn near_miss(allowed: &[&str], value: &str) -> String {
    if let Some(a) = allowed.iter().find(|a| **a == value.trim()) {
        return format!(" (whitespace around the value counts: use {a:?})");
    }
    allowed
        .iter()
        .find(|a| a.eq_ignore_ascii_case(value.trim()))
        .map(|a| format!(" (values are case-sensitive: use {a:?})"))
        .unwrap_or_default()
}

/// ST 2067-3:2013 §6.14.2 / 2016 and 2020 §6.14.1.2: labels under the SMPTE
/// standard-marker scopes of the applied edition are checked against its
/// Table 19 / Table 21. Other scopes are outside the specification: the 2016
/// scope does not exist in 2013, the 2020 scope exists only in 2020.
fn validate_marker_labels(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cpl_id = cpl.id;
    let check_2016_scope = spec_ed != St2067_3Edition::V2013;
    let check_2020_scope = spec_ed == St2067_3Edition::V2020;
    let mut unknown_scopes = std::collections::BTreeSet::new();

    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        for seq in &segment.sequence_list.marker_sequences {
            for (res_idx, resource) in seq.resource_list.resources.iter().enumerate() {
                for marker in &resource.markers {
                    let scope = marker.label.effective_scope();
                    let (allowed, which) = if scope == SMPTE_MARKER_SCOPE {
                        (STANDARD_MARKER_LABELS_2013, "SMPTE standard marker")
                    } else if scope == SMPTE_MARKER_SCOPE_2016 && check_2016_scope {
                        (STANDARD_MARKER_LABELS_2016, "SMPTE 2016 standard marker")
                    } else if scope == crate::validation::edition::MARKER_SCOPE_2020
                        && check_2020_scope
                    {
                        (STANDARD_MARKER_LABELS_2020, "SMPTE 2020 standard marker")
                    } else {
                        // 2016 and 2020: the scope determines the permitted
                        // values, which imferno does not know for this one.
                        // 2013: another scope is outside the edition.
                        if spec_ed != St2067_3Edition::V2013 {
                            unknown_scopes.insert(scope.to_string());
                        }
                        continue;
                    };
                    let label = marker.label.label.to_string();
                    if !allowed.contains(&label.as_str()) {
                        let hint = near_miss(allowed, &label);
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_3::MarkerLabelUnknown,
                                spec_ed,
                                format!("Marker label {label:?} is not a {which} label{hint}."),
                            )
                            .with_detail(format!("Allowed: {}", allowed.join(", ")))
                            .with_location(
                                Location::new()
                                    .with_cpl(cpl_id)
                                    .with_segment(seg_idx)
                                    .with_sequence(seq.id.to_string())
                                    .with_resource(res_idx),
                            ),
                        );
                    }
                }
            }
        }
    }
    if !unknown_scopes.is_empty() {
        let list: Vec<String> = unknown_scopes.into_iter().collect();
        issues.push(
            ValidationIssue::from_rule(
                &crate::catalogue::imferno::MarkerLabelScopeNotValidated,
                crate::catalogue::imferno::ImfernoEdition::Current,
                "Skipped checking Marker Labels of this CPL: their scope is not one imferno knows.",
            )
            .with_detail(format!(
                "Scope {}; under ST 2067-3:{} the scope determines the permitted Label values",
                list.join(", "),
                crate::diagnostics::Edition::label(spec_ed)
            ))
            .with_location(Location::new().with_cpl(cpl_id)),
        );
    }
}

// ─── §6.1.9 ContentVersion Id uniqueness ──────────────────────────────────────

/// ST 2067-3 §6.1.9: No two ContentVersion elements shall have identical Id values.
fn validate_content_version_uniqueness(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cvl = match &cpl.content_version_list {
        Some(cvl) => cvl,
        None => return,
    };
    let mut seen: HashSet<String> = HashSet::new();
    for (i, cv) in cvl.content_versions.iter().enumerate() {
        let id = cv.id.trim().to_string();
        if id.is_empty() {
            continue; // already reported by validate_content_versions
        }
        if !seen.insert(id.clone()) {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_3::ContentVersionIdDuplicate,
                    spec_ed,
                    format!(
                        "ContentVersion {} has the same Id as another ContentVersion.",
                        i + 1
                    ),
                )
                .with_detail(format!("ContentVersion Id {id}"))
                .with_location(Location::cpl_element(
                    cpl.id,
                    format!("ContentVersionList/ContentVersion[{}]/Id", i + 1),
                )),
            );
        }
    }
}

// ─── §7.3 Sequence duration integer edit units ────────────────────────────────

/// ST 2067-3 §7.3: The duration of a Sequence shall be an integer number of Composition Edit Units.
/// §7.4: the duration of a Resource is SourceDuration × RepeatCount.
///
/// When a resource carries a resource-level `EditRate` different from the Composition `EditRate`,
/// the resource's contribution to the sequence duration (in Composition Edit Units) is:
///
///   `source_duration × repeat_count × cpl_er.numerator × res_er.denominator`
///   ─────────────────────────────────────────────────────────
///   `res_er.numerator × cpl_er.denominator`
///
/// The sum across all resources must reduce to an integer (denominator = 1 after GCD reduction).
fn validate_sequence_duration_integer_edit_units(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cpl_er = match &cpl.edit_rate {
        Some(er) => *er,
        None => return,
    };

    let cpl_id = cpl.id;

    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        let sl = &segment.sequence_list;

        // §7.3 holds for every Sequence, MarkerSequence included.
        let mut all_seqs = sl.all_sequences_typed();
        for s in &sl.marker_sequences {
            all_seqs.push((s, "Marker"));
        }

        for (seq, track_type) in all_seqs {
            // The sum of the Resource durations in Composition Edit Units, as a
            // reduced fraction. `None` when it cannot be computed: an Edit Rate
            // with a zero numerator, or numbers too large to add exactly. The
            // rule is then not decided for this Sequence rather than guessed.
            let mut sum: Option<(u128, u128)> = Some((0, 1));
            let mut has_cross_rate = false;

            for resource in &seq.resource_list().resources {
                let res_er = resource.edit_rate.unwrap_or(cpl_er);
                if res_er.numerator != cpl_er.numerator || res_er.denominator != cpl_er.denominator
                {
                    has_cross_rate = true;
                }

                // §7.4: the duration of a Resource is SourceDuration × RepeatCount.
                let src_dur = resource
                    .source_duration
                    .unwrap_or_else(|| {
                        resource
                            .intrinsic_duration
                            .saturating_sub(resource.entry_point.unwrap_or(0))
                    })
                    .saturating_mul(resource.repeat_count.unwrap_or(1));

                sum = sum.and_then(|(sum_num, sum_den)| {
                    let contrib_num = (src_dur as u128)
                        .checked_mul(cpl_er.numerator as u128)?
                        .checked_mul(res_er.denominator as u128)?;
                    let contrib_den =
                        (res_er.numerator as u128).checked_mul(cpl_er.denominator as u128)?;
                    if contrib_den == 0 {
                        return None;
                    }
                    let l = lcm_u128(sum_den, contrib_den)?;
                    let num = sum_num
                        .checked_mul(l / sum_den)?
                        .checked_add(contrib_num.checked_mul(l / contrib_den)?)?;
                    // `l` is non-zero (both denominators are), so `g` is too.
                    let g = gcd_u128(num, l);
                    Some((num / g, l / g))
                });
            }

            let Some((sum_num, sum_den)) = sum else {
                continue;
            };
            if has_cross_rate && sum_den != 1 {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::SegmentDurationIntegerEditUnits,
                        spec_ed,
                        format!(
                            "The {track_type} of segment {seg} does not end on a whole \
                             Composition Edit Unit.",
                            seg = seg_idx + 1,
                        ),
                    )
                    .with_detail(format!(
                        "Duration {sum_num}/{sum_den} Composition Edit Units"
                    ))
                    // The last Resource, where the Sequence ends.
                    .with_location({
                        let loc = Location::new()
                            .with_cpl(cpl_id)
                            .with_segment(seg_idx)
                            .with_sequence(seq.id().to_string());
                        match seq.resource_list().resources.last() {
                            Some(last) => loc.with_resource_id(last.id.to_string()),
                            None => loc,
                        }
                    }),
                );
            }
        }
    }
}

#[allow(clippy::manual_checked_ops)]
fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Least common multiple of two non-zero values; `None` on overflow.
fn lcm_u128(a: u128, b: u128) -> Option<u128> {
    (a / gcd_u128(a, b)).checked_mul(b)
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assetmap::ImfUuid;
    use crate::cpl::CplNamespace;
    use crate::cpl::{
        ContentKind, ContentKindElement, ContentVersion, ContentVersionList, EditRate,
        LanguageString, MainImageSequence, Resource, ResourceList, Segment, SegmentList,
        SequenceList,
    };

    fn dummy_uuid() -> ImfUuid {
        ImfUuid::parse("urn:uuid:00000000-0000-0000-0000-000000000001").unwrap()
    }

    fn empty_sequence_list() -> SequenceList {
        SequenceList {
            marker_sequences: vec![],
            main_image_sequences: vec![],
            main_audio_sequences: vec![],
            subtitles_sequences: vec![],
            hearing_impaired_captions_sequences: vec![],
            visually_impaired_text_sequences: vec![],
            commentary_sequences: vec![],
            karaoke_sequences: vec![],
            forced_narrative_sequences: vec![],
            iab_sequences: vec![],
            isxd_sequences: vec![],
            extension_sequences: vec![],
            unreadable_extension_sequences: vec![],
        }
    }

    fn minimal_cpl() -> CompositionPlaylist {
        CompositionPlaylist {
            id: dummy_uuid(),
            namespace: CplNamespace::Smpte2067_3_2016,
            annotation: None,
            issue_date: String::new(),
            issuer: None,
            creator: None,
            content_originator: None,
            content_title: LanguageString::default(),
            content_kind: ContentKindElement {
                kind: ContentKind::Other("unknown".to_string()),
                scope: None,
            },
            content_version_list: None,
            essence_descriptor_list: None,
            edit_rate: Some(EditRate::new(24, 1)),
            total_running_time: None,
            locale_list: None,
            extension_properties: None,
            composition_timecode: None,
            has_signer: false,
            has_signature: false,
            assetmap_asset_id: None,
            source_xml: None,
            extension_sequence_scan_error: None,
            not_utf8: false,
            utf16: false,
            segment_list: SegmentList { segments: vec![] },
        }
    }

    fn make_resource(
        intrinsic_duration: u64,
        source_duration: Option<u64>,
        edit_rate: Option<EditRate>,
    ) -> Resource {
        Resource {
            id: dummy_uuid(),
            annotation: None,
            edit_rate,
            intrinsic_duration,
            entry_point: None,
            source_duration,
            source_encoding: None,
            track_file_id: None,
            repeat_count: None,
            key_id: None,
            hash: None,
            left_eye: None,
            right_eye: None,
            markers: vec![],
        }
    }

    fn image_segment_with_resources(resources: Vec<Resource>) -> Segment {
        let mut sl = empty_sequence_list();
        sl.main_image_sequences = vec![MainImageSequence {
            id: dummy_uuid(),
            track_id: dummy_uuid(),
            resource_list: ResourceList { resources },
        }];
        Segment {
            id: dummy_uuid(),
            sequence_list: sl,
        }
    }

    // ── ContentVersionIdDuplicate ────────────────────────────────────────────

    #[test]
    fn content_version_duplicate_id_emits_error() {
        let mut cpl = minimal_cpl();
        cpl.content_version_list = Some(ContentVersionList {
            content_versions: vec![
                ContentVersion {
                    id: "urn:uuid:aaa".to_string(),
                    label_text: None,
                },
                ContentVersion {
                    id: "urn:uuid:aaa".to_string(),
                    label_text: None,
                },
            ],
        });
        let issues = validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("ContentVersionIdDuplicate")),
            "expected ContentVersionIdDuplicate, got: {issues:?}",
        );
    }

    #[test]
    fn content_version_distinct_ids_ok() {
        let mut cpl = minimal_cpl();
        cpl.content_version_list = Some(ContentVersionList {
            content_versions: vec![
                ContentVersion {
                    id: "urn:uuid:aaa".to_string(),
                    label_text: None,
                },
                ContentVersion {
                    id: "urn:uuid:bbb".to_string(),
                    label_text: None,
                },
            ],
        });
        let issues = validate_cpl(&cpl);
        assert!(
            !issues
                .iter()
                .any(|i| i.code.contains("ContentVersionIdDuplicate")),
            "unexpected ContentVersionIdDuplicate",
        );
    }

    // ── SegmentDurationIntegerEditUnits ──────────────────────────────────────

    #[test]
    fn sequence_non_integer_edit_units_emits_error() {
        // Composition ER = 24/1, resource ER = 48000/1.
        // source_duration = 47999 → 47999 × 24 / 48000 = non-integer.
        let mut cpl = minimal_cpl();
        cpl.segment_list = SegmentList {
            segments: vec![image_segment_with_resources(vec![make_resource(
                48000,
                Some(47999),
                Some(EditRate::new(48000, 1)),
            )])],
        };
        let issues = validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("SegmentDurationIntegerEditUnits")),
            "expected SegmentDurationIntegerEditUnits, got: {issues:?}",
        );
    }

    #[test]
    fn sequence_duration_with_zero_or_huge_edit_rates_does_not_panic() {
        // A zero numerator (the parser accepts it; a zero denominator is
        // rejected there), or values whose products overflow, must not crash
        // the cross-rate duration sum.
        for (er, cpl_er) in [
            (EditRate::new(0, 1), EditRate::new(24, 1)),
            (EditRate::new(48000, 1), EditRate::new(0, 1)),
            (
                EditRate::new(u32::MAX, u32::MAX - 1),
                EditRate::new(u32::MAX - 2, u32::MAX - 3),
            ),
        ] {
            let mut cpl = minimal_cpl();
            cpl.edit_rate = Some(cpl_er);
            cpl.segment_list = SegmentList {
                segments: vec![image_segment_with_resources(vec![
                    make_resource(u64::MAX, Some(u64::MAX), Some(er)),
                    make_resource(7, Some(7), Some(EditRate::new(u32::MAX - 4, 3))),
                ])],
            };
            let _ = validate_cpl(&cpl);
        }
    }

    #[test]
    fn sequence_integer_edit_units_ok() {
        // Composition ER = 24/1, resource ER = 48000/1.
        // source_duration = 48000 → exactly 1 composition frame.
        let mut cpl = minimal_cpl();
        cpl.segment_list = SegmentList {
            segments: vec![image_segment_with_resources(vec![make_resource(
                48000,
                Some(48000),
                Some(EditRate::new(48000, 1)),
            )])],
        };
        let issues = validate_cpl(&cpl);
        assert!(
            !issues
                .iter()
                .any(|i| i.code.contains("SegmentDurationIntegerEditUnits")),
            "unexpected SegmentDurationIntegerEditUnits",
        );
    }

    #[test]
    fn sequence_duration_counts_repeat_count() {
        // ST 2067-3 §7.4: "The duration of a Resource shall be SourceDuration
        // times RepeatCount." Composition ER 24/1, resource ER 48000/1,
        // SourceDuration 1000 × RepeatCount 48 = 48000 samples = 24 CEU.
        let mut res = make_resource(1000, Some(1000), Some(EditRate::new(48000, 1)));
        res.repeat_count = Some(48);
        let mut cpl = minimal_cpl();
        cpl.segment_list = SegmentList {
            segments: vec![image_segment_with_resources(vec![res])],
        };
        let issues = validate_cpl(&cpl);
        assert!(
            !issues
                .iter()
                .any(|i| i.code.contains("SegmentDurationIntegerEditUnits")),
            "RepeatCount must be part of the resource duration, got: {issues:?}",
        );
    }

    #[test]
    fn sequence_duration_repeat_count_can_make_it_non_integer() {
        // 1001 samples × RepeatCount 3 = 3003 at 48000/1 against 24/1 =
        // 1.5015 CEU: still not an integer once RepeatCount is applied.
        let mut res = make_resource(1001, Some(1001), Some(EditRate::new(48000, 1)));
        res.repeat_count = Some(3);
        let mut cpl = minimal_cpl();
        cpl.segment_list = SegmentList {
            segments: vec![image_segment_with_resources(vec![res])],
        };
        let issues = validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("SegmentDurationIntegerEditUnits")),
            "expected SegmentDurationIntegerEditUnits, got: {issues:?}",
        );
    }

    // ── MarkerLabelUnknown 2016 scope ────────────────────────────────────────

    #[test]
    fn marker_label_unknown_2016_scope_emits_warning() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2016"
                     xmlns:cc="http://www.smpte-ra.org/ns/2067-2/2020">
  <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
  <IssueDate>2024-01-01T00:00:00Z</IssueDate>
  <ContentTitle>Test</ContentTitle>
  <EditRate>24 1</EditRate>
  <ContentKind>feature</ContentKind>
  <SegmentList>
    <Segment>
      <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
      <SequenceList>
        <MarkerSequence>
          <Id>urn:uuid:00000000-0000-0000-0000-000000000003</Id>
          <TrackId>urn:uuid:00000000-0000-0000-0000-000000000004</TrackId>
          <ResourceList>
            <Resource>
              <Id>urn:uuid:00000000-0000-0000-0000-000000000005</Id>
              <IntrinsicDuration>100</IntrinsicDuration>
              <Marker>
                <Label scope="http://www.smpte-ra.org/schemas/2067-3/2016#standard-markers">UNKNOWN_LABEL</Label>
                <Offset>0</Offset>
              </Marker>
            </Resource>
          </ResourceList>
        </MarkerSequence>
      </SequenceList>
    </Segment>
  </SegmentList>
</CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml).expect("parse failed");
        let issues = validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| i.code.contains("MarkerLabelUnknown")
                    && i.full_text().contains("FFDC, LFDC")),
            "expected 2016 MarkerLabelUnknown, got: {issues:?}",
        );
    }

    // ── MarkerLabelUnknown vocabulary (ST 2067-3:2013 Table 19,
    //    ST 2067-3:2016 Table 21) ────────────────────────────────────────────

    fn cpl_with_marker(ns: &str, scope: Option<&str>, label: &str) -> CompositionPlaylist {
        let scope_attr = scope
            .map(|s| format!(r#" scope="{s}""#))
            .unwrap_or_default();
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="{ns}">
  <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
  <IssueDate>2024-01-01T00:00:00Z</IssueDate>
  <ContentTitle>Test</ContentTitle>
  <EditRate>24 1</EditRate>
  <ContentKind>feature</ContentKind>
  <SegmentList>
    <Segment>
      <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
      <SequenceList>
        <MarkerSequence>
          <Id>urn:uuid:00000000-0000-0000-0000-000000000003</Id>
          <TrackId>urn:uuid:00000000-0000-0000-0000-000000000004</TrackId>
          <ResourceList>
            <Resource>
              <Id>urn:uuid:00000000-0000-0000-0000-000000000005</Id>
              <IntrinsicDuration>100</IntrinsicDuration>
              <Marker>
                <Label{scope_attr}>{label}</Label>
                <Offset>0</Offset>
              </Marker>
            </Resource>
          </ResourceList>
        </MarkerSequence>
      </SequenceList>
    </Segment>
  </SegmentList>
</CompositionPlaylist>"#
        );
        crate::cpl::parse_cpl(&xml).expect("parse failed")
    }

    const NS_2013: &str = "http://www.smpte-ra.org/schemas/2067-3/2013";
    const NS_2016: &str = "http://www.smpte-ra.org/schemas/2067-3/2016";

    /// Label is an xs:string: " FFOC " is not the Table 19 value FFOC.
    #[test]
    fn marker_label_with_surrounding_whitespace_is_not_standard() {
        let cpl = cpl_with_marker(NS_2013, None, " FFOC ");
        assert_ne!(
            cpl.segment_list.segments[0].sequence_list.marker_sequences[0]
                .resource_list
                .resources[0]
                .markers[0]
                .label,
            crate::cpl::MarkerLabel::Ffoc
        );
        let issues = validate_cpl(&cpl);
        let unknown: Vec<_> = issues
            .iter()
            .filter(|i| i.code.ends_with("/MarkerLabelUnknown"))
            .collect();
        assert_eq!(unknown.len(), 1, "{issues:#?}");
        assert!(
            unknown[0].message.contains(r#"" FFOC ""#)
                && unknown[0]
                    .message
                    .contains("whitespace around the value counts"),
            "{}",
            unknown[0].message
        );
        assert!(!has_marker_label_unknown(&cpl_with_marker(
            NS_2013, None, "FFOC"
        )));
    }
    const SCOPE_2013: &str = "http://www.smpte-ra.org/schemas/2067-3/2013#standard-markers";
    const SCOPE_2016: &str = "http://www.smpte-ra.org/schemas/2067-3/2016#standard-markers";

    fn has_marker_label_unknown(cpl: &CompositionPlaylist) -> bool {
        validate_cpl(cpl)
            .iter()
            .any(|i| i.code.contains("MarkerLabelUnknown"))
    }

    #[test]
    fn marker_labels_from_spec_table_are_accepted() {
        for ns in [NS_2013, NS_2016] {
            for label in [
                "FFOC", "LFOC", "FFEC", "LFEC", "FFTC", "FPCI", "FTXM", "LTXM", "FFOA", "LFOA",
                "FFCO", "LFCO",
            ] {
                for scope in [None, Some(SCOPE_2013)] {
                    let cpl = cpl_with_marker(ns, scope, label);
                    assert!(
                        !has_marker_label_unknown(&cpl),
                        "{label} (ns {ns}, scope {scope:?}) is in the spec table and must not be flagged",
                    );
                }
            }
        }
    }

    #[test]
    fn marker_labels_not_in_spec_table_are_flagged() {
        for ns in [NS_2013, NS_2016] {
            for label in ["FFAC", "LFAC", "FFHC", "LFHC", "FFDC"] {
                let cpl = cpl_with_marker(ns, None, label);
                assert!(
                    has_marker_label_unknown(&cpl),
                    "{label} (ns {ns}) is not in the default-scope table and must be flagged",
                );
            }
        }
    }

    #[test]
    fn marker_labels_2016_scope_accepts_ffdc_lfdc() {
        for label in ["FFDC", "LFDC"] {
            let cpl = cpl_with_marker(NS_2016, Some(SCOPE_2016), label);
            assert!(
                !has_marker_label_unknown(&cpl),
                "{label} under the 2016 scope must not be flagged",
            );
        }
        let cpl = cpl_with_marker(NS_2016, Some(SCOPE_2016), "FFOC");
        assert!(
            has_marker_label_unknown(&cpl),
            "FFOC is not listed under the 2016 scope",
        );
    }

    /// ST 2067-3:2013 §6.14.2: a non-default scope is outside the scope of
    /// the 2013 edition, so the 2016 scope is not checked on 2013 CPLs.
    #[test]
    fn marker_labels_2016_scope_not_checked_on_2013_cpl() {
        let cpl = cpl_with_marker(NS_2013, Some(SCOPE_2016), "UNKNOWN_LABEL");
        assert!(!has_marker_label_unknown(&cpl));
    }

    const SCOPE_2020: &str = "http://www.smpte-ra.org/schemas/2067-3/2020#standard-markers";

    fn marker_label_unknown_codes(cpl: &CompositionPlaylist, ed: St2067_3Edition) -> Vec<String> {
        validate_cpl_for(cpl, ed)
            .into_iter()
            .filter(|i| i.code.contains("MarkerLabelUnknown"))
            .map(|i| i.code)
            .collect()
    }

    /// ST 2067-3:2020 §6.14.1.2 Table 21 adds the `2020#standard-markers`
    /// scope; it is checked under 2020 only.
    #[test]
    fn marker_labels_2020_scope_checked_under_2020_only() {
        for label in ["FFEI", "FFER", "FFUN", "LFEI", "LFER", "LFUN"] {
            let cpl = cpl_with_marker(NS_2016, Some(SCOPE_2020), label);
            assert!(marker_label_unknown_codes(&cpl, St2067_3Edition::V2020).is_empty());
        }
        let cpl = cpl_with_marker(NS_2016, Some(SCOPE_2020), "FFOC");
        assert_eq!(
            marker_label_unknown_codes(&cpl, St2067_3Edition::V2020),
            ["ST2067-3:2020:6.14.1.2/MarkerLabelUnknown"]
        );
        // Outside the scope of the 2016 text.
        assert!(marker_label_unknown_codes(&cpl, St2067_3Edition::V2016).is_empty());
        // The 2020 scope names the edition: auto applies 2020.
        assert_eq!(
            validate_cpl(&cpl)
                .into_iter()
                .filter(|i| i.code.contains("MarkerLabelUnknown"))
                .map(|i| i.code)
                .collect::<Vec<_>>(),
            ["ST2067-3:2020:6.14.1.2/MarkerLabelUnknown"]
        );
    }

    // ── ContentKindUnknown vocabulary (ST 2067-3 §6.1.8 Tables 3 and 4) ─────

    /// Parse a CPL from XML so the raw ContentKind text is available, as in
    /// real packages.
    fn cpl_with_content_kind(
        ns: CplNamespace,
        scope: Option<&str>,
        value: &str,
    ) -> CompositionPlaylist {
        let ns_uri = match ns {
            CplNamespace::Smpte2067_3_2013 => "http://www.smpte-ra.org/schemas/2067-3/2013",
            CplNamespace::Smpte2067_3_2016 => "http://www.smpte-ra.org/schemas/2067-3/2016",
            other => panic!("unsupported namespace in test helper: {other:?}"),
        };
        let scope_attr = scope
            .map(|s| format!(r#" scope="{s}""#))
            .unwrap_or_default();
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="{ns_uri}">
  <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
  <IssueDate>2024-01-01T00:00:00Z</IssueDate>
  <ContentTitle>Test</ContentTitle>
  <ContentKind{scope_attr}>{value}</ContentKind>
  <EditRate>24 1</EditRate>
  <SegmentList>
    <Segment>
      <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
      <SequenceList/>
    </Segment>
  </SegmentList>
</CompositionPlaylist>"#
        );
        let cpl = crate::cpl::parse_cpl(&xml).expect("parse failed");
        assert_eq!(cpl.namespace, ns);
        cpl
    }

    fn has_content_kind_unknown(cpl: &CompositionPlaylist) -> bool {
        validate_cpl(cpl)
            .iter()
            .any(|i| i.code.contains("ContentKindUnknown"))
    }

    const CK_SCOPE_2016: &str = "http://www.smpte-ra.org/schemas/2067-3/2016#content-kind";

    #[test]
    fn content_kind_table_3_values_are_accepted() {
        for ns in [
            CplNamespace::Smpte2067_3_2013,
            CplNamespace::Smpte2067_3_2016,
        ] {
            for value in [
                "advertisement",
                "feature",
                "psa",
                "rating",
                "short",
                "teaser",
                "test",
                "trailer",
                "transitional",
                "episode",
                "highlights",
                "event",
            ] {
                let cpl = cpl_with_content_kind(ns.clone(), None, value);
                assert!(
                    !has_content_kind_unknown(&cpl),
                    "'{value}' ({ns:?}) is in Table 3 and must not be flagged",
                );
            }
        }
    }

    #[test]
    fn content_kind_values_not_in_table_3_are_flagged() {
        for ns in [
            CplNamespace::Smpte2067_3_2013,
            CplNamespace::Smpte2067_3_2016,
        ] {
            for value in ["promo", "rating-bump", "commercial", "supplemental"] {
                let cpl = cpl_with_content_kind(ns.clone(), None, value);
                assert!(
                    has_content_kind_unknown(&cpl),
                    "'{value}' ({ns:?}) is not in Table 3 and must be flagged",
                );
            }
        }
    }

    /// ContentKindType is an extension of xs:string (ST 2067-3:2013 and 2016
    /// schema), so whitespace is part of the value and " feature " does not
    /// "match" the Table 3 value "feature".
    #[test]
    fn content_kind_with_surrounding_whitespace_is_flagged() {
        for ns in [
            CplNamespace::Smpte2067_3_2013,
            CplNamespace::Smpte2067_3_2016,
        ] {
            for value in [" feature ", "feature ", " feature", "\nfeature\n"] {
                let cpl = cpl_with_content_kind(ns.clone(), None, value);
                assert!(
                    has_content_kind_unknown(&cpl),
                    "{value:?} ({ns:?}) is not exactly a Table 3 value and must be flagged",
                );
            }
        }
        let cpl = cpl_with_content_kind(
            CplNamespace::Smpte2067_3_2016,
            Some(CK_SCOPE_2016),
            " documentary",
        );
        assert!(has_content_kind_unknown(&cpl));
    }

    /// ST 2067-3 §6.1.8: a case-only difference is not a match. MERIDIAN's
    /// "Test" is not Table 3's "test"; it is an Error in both editions.
    #[test]
    fn content_kind_case_only_difference_is_an_error() {
        for ns in [
            CplNamespace::Smpte2067_3_2013,
            CplNamespace::Smpte2067_3_2016,
        ] {
            let cpl = cpl_with_content_kind(ns.clone(), None, "Test");
            let issues = validate_cpl(&cpl);
            let ck: Vec<_> = issues
                .iter()
                .filter(|i| i.code.contains("ContentKindUnknown"))
                .collect();
            assert_eq!(ck.len(), 1, "'Test' ({ns:?}) must be flagged: {issues:#?}");
            assert_eq!(ck[0].severity, crate::diagnostics::Severity::Error);
            let ok = cpl_with_content_kind(ns.clone(), None, "test");
            assert!(!has_content_kind_unknown(&ok), "'test' is a Table 3 value");
        }
    }

    /// ST 2067-3 §6.1.8: the value "shall match" a Table 3 value (2013 p11,
    /// 2016 p10). Matching is exact, so case variants and synonyms that the
    /// parser used to fold are not Table 3 values.
    #[test]
    fn content_kind_requires_exact_table_3_token() {
        for ns in [
            CplNamespace::Smpte2067_3_2013,
            CplNamespace::Smpte2067_3_2016,
        ] {
            for value in [
                "Feature",
                "RATING",
                "Episode",
                "PSA",
                "public-service-announcement",
                "PublicServiceAnnouncement",
                "RatingBump",
            ] {
                let cpl = cpl_with_content_kind(ns.clone(), None, value);
                assert!(
                    has_content_kind_unknown(&cpl),
                    "'{value}' ({ns:?}) is not an exact Table 3 value and must be flagged",
                );
            }
        }
        let cpl = cpl_with_content_kind(
            CplNamespace::Smpte2067_3_2016,
            Some(CK_SCOPE_2016),
            "Documentary",
        );
        assert!(
            has_content_kind_unknown(&cpl),
            "'Documentary' is not a Table 4 value"
        );
    }

    /// ContentKindType extends xs:string: whitespace around the value is part
    /// of it, so " feature " is not "feature", and the finding says so
    /// rather than calling it a case difference.
    #[test]
    fn content_kind_with_surrounding_whitespace_is_not_a_table_3_value() {
        let cpl = cpl_with_content_kind(CplNamespace::Smpte2067_3_2016, None, " feature ");
        let issues = validate_cpl(&cpl);
        let ck: Vec<_> = issues
            .iter()
            .filter(|i| i.code.ends_with("/ContentKindUnknown"))
            .collect();
        assert_eq!(ck.len(), 1, "{issues:#?}");
        assert!(
            ck[0].message.contains("whitespace around the value counts"),
            "{}",
            ck[0].message
        );
    }

    /// ContentKind is optional (minOccurs="0" in the ST 2067-3:2013 and
    /// 2016 CompositionPlaylistType schema), so an absent element is not
    /// an unknown value.
    #[test]
    fn content_kind_absent_is_not_flagged() {
        for ns_uri in [
            "http://www.smpte-ra.org/schemas/2067-3/2013",
            "http://www.smpte-ra.org/schemas/2067-3/2016",
        ] {
            let xml = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="{ns_uri}">
  <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
  <IssueDate>2024-01-01T00:00:00Z</IssueDate>
  <ContentTitle>Test</ContentTitle>
  <EditRate>24 1</EditRate>
  <SegmentList>
    <Segment>
      <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
      <SequenceList/>
    </Segment>
  </SegmentList>
</CompositionPlaylist>"#
            );
            let cpl = crate::cpl::parse_cpl(&xml).expect("parse failed");
            assert!(
                !has_content_kind_unknown(&cpl),
                "absent ContentKind ({ns_uri}) must not be flagged",
            );
        }

        // Same for an in-memory CPL left at the parser's default.
        let mut cpl = minimal_cpl();
        cpl.content_kind = crate::cpl::ContentKindElement {
            kind: ContentKind::Other("unknown".to_string()),
            scope: None,
        };
        assert!(!has_content_kind_unknown(&cpl));
    }

    #[test]
    fn content_kind_2016_scope_uses_table_4() {
        for value in ["supplemental", "documentary"] {
            let cpl =
                cpl_with_content_kind(CplNamespace::Smpte2067_3_2016, Some(CK_SCOPE_2016), value);
            assert!(!has_content_kind_unknown(&cpl), "'{value}' is in Table 4");
        }
        let cpl = cpl_with_content_kind(
            CplNamespace::Smpte2067_3_2016,
            Some(CK_SCOPE_2016),
            "feature",
        );
        assert!(
            has_content_kind_unknown(&cpl),
            "'feature' is not in Table 4 (2016 scope)",
        );
        // The 2016 scope does not exist in the 2013 edition: out of scope.
        let cpl = cpl_with_content_kind(
            CplNamespace::Smpte2067_3_2013,
            Some(CK_SCOPE_2016),
            "anything",
        );
        assert!(!has_content_kind_unknown(&cpl));
    }

    // ── MarkerOffsetOutOfRange (ST 2067-3 §6.13) ─────────────────────────────

    fn cpl_with_marker_offsets(
        intrinsic_duration: u64,
        entry_point: Option<u64>,
        source_duration: Option<u64>,
        offsets: &[u64],
    ) -> CompositionPlaylist {
        use crate::cpl::{MarkerInfo, MarkerLabel, MarkerLabelElement, MarkerSequence};
        let mut resource = make_resource(intrinsic_duration, source_duration, None);
        resource.entry_point = entry_point;
        resource.markers = offsets
            .iter()
            .map(|&offset| MarkerInfo {
                annotation: None,
                label: MarkerLabelElement::from(MarkerLabel::Ffoc),
                offset,
            })
            .collect();
        let mut sl = empty_sequence_list();
        sl.marker_sequences.push(MarkerSequence {
            id: dummy_uuid(),
            track_id: dummy_uuid(),
            resource_list: ResourceList {
                resources: vec![resource],
            },
        });
        let mut cpl = minimal_cpl();
        cpl.segment_list = SegmentList {
            segments: vec![Segment {
                id: dummy_uuid(),
                sequence_list: sl,
            }],
        };
        cpl
    }

    fn has_marker_offset_out_of_range(cpl: &CompositionPlaylist) -> bool {
        validate_cpl(cpl)
            .iter()
            .any(|i| i.code.contains("MarkerOffsetOutOfRange"))
    }

    /// §6.13: IntrinsicDuration shall be equal or larger than the largest
    /// Offset, so Offset == IntrinsicDuration is allowed.
    #[test]
    fn marker_offset_equal_to_intrinsic_duration_ok() {
        let cpl = cpl_with_marker_offsets(100, None, None, &[0, 100]);
        assert!(!has_marker_offset_out_of_range(&cpl));
    }

    /// §6.13 bounds Offset by IntrinsicDuration only; markers outside the
    /// EntryPoint/SourceDuration playable region are not flagged.
    #[test]
    fn marker_offset_outside_playable_region_ok() {
        let cpl = cpl_with_marker_offsets(100, Some(10), Some(20), &[0, 5, 50, 99]);
        assert!(!has_marker_offset_out_of_range(&cpl));
    }

    #[test]
    fn marker_offset_beyond_intrinsic_duration_flagged() {
        let cpl = cpl_with_marker_offsets(100, None, None, &[101]);
        assert!(has_marker_offset_out_of_range(&cpl));
    }

    // ── CPL documents for the XML-level rules ────────────────────────────────

    /// A one-segment CPL in the 2013 or 2016 namespace with `head` after
    /// EditRate, `res` inside the image Resource and `tail` after SegmentList.
    fn xml_cpl(year: &str, head: &str, res: &str, tail: &str) -> CompositionPlaylist {
        let core = if year == "2013" { "2013" } else { "2016" };
        let xml = format!(
            r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/{year}" xmlns:cc="http://www.smpte-ra.org/schemas/2067-2/{core}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>2024-01-01T00:00:00Z</IssueDate>
            <ContentTitle>T</ContentTitle>
            <EditRate>24 1</EditRate>{head}
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList><cc:MainImageSequence>
                    <Id>urn:uuid:00000000-0000-0000-0000-000000000010</Id>
                    <TrackId>urn:uuid:00000000-0000-0000-0000-000000000011</TrackId>
                    <ResourceList><Resource xsi:type="TrackFileResourceType">
                        <Id>urn:uuid:00000000-0000-0000-0000-000000000020</Id>
                        <IntrinsicDuration>24</IntrinsicDuration>
                        <SourceEncoding>urn:uuid:00000000-0000-0000-0000-000000000021</SourceEncoding>
                        <TrackFileId>urn:uuid:00000000-0000-0000-0000-000000000022</TrackFileId>{res}
                    </Resource></ResourceList>
                </cc:MainImageSequence></SequenceList>
            </Segment></SegmentList>{tail}
        </CompositionPlaylist>"#
        );
        crate::cpl::parse_cpl(&xml).expect("test CPL parses")
    }

    fn codes_for(cpl: &CompositionPlaylist, ed: St2067_3Edition, rule: &str) -> Vec<String> {
        validate_cpl_for(cpl, ed)
            .into_iter()
            .map(|i| i.code)
            .filter(|c| c.ends_with(&format!("/{rule}")))
            .collect()
    }

    const ALL_EDITIONS: [St2067_3Edition; 3] = [
        St2067_3Edition::V2013,
        St2067_3Edition::V2016,
        St2067_3Edition::V2020,
    ];

    fn locale(inner: &str) -> String {
        format!("<LocaleList><Locale>{inner}</Locale></LocaleList>")
    }

    // ── §6.5.4 one ContentMaturityRating per Agency ──────────────────────────

    fn rating(agency: &str, value: &str) -> String {
        format!(
            "<ContentMaturityRating><Agency>{agency}</Agency><Rating>{value}</Rating></ContentMaturityRating>"
        )
    }

    #[test]
    fn two_ratings_from_one_agency_in_a_locale_are_flagged() {
        let mpaa = "http://www.mpaa.org/2003-ratings";
        let head = locale(&format!(
            "<ContentMaturityRatingList>{}{}</ContentMaturityRatingList>",
            rating(mpaa, "R"),
            rating(mpaa, "PG-13")
        ));
        let cpl = xml_cpl("2016", &head, "", "");
        for ed in ALL_EDITIONS {
            assert_eq!(
                codes_for(&cpl, ed, "ContentMaturityRatingAgencyDuplicate").len(),
                1,
                "{ed:?}"
            );
        }
    }

    /// §6.6.1: "The Agency element shall uniquely identify the agency
    /// issuing the rating." An empty Agency (also after xs:anyURI
    /// whitespace collapsing) identifies none. Two empty Agencies are that
    /// cause twice, not also a duplicate.
    #[test]
    fn an_empty_agency_is_flagged() {
        let head = locale(&format!(
            "<ContentMaturityRatingList>{}{}</ContentMaturityRatingList>",
            rating("", "R"),
            rating("  ", "PG-13")
        ));
        let cpl = xml_cpl("2016", &head, "", "");
        for ed in ALL_EDITIONS {
            assert_eq!(
                codes_for(&cpl, ed, "ContentMaturityRatingAgencyEmpty").len(),
                2,
                "{ed:?}"
            );
            assert!(
                codes_for(&cpl, ed, "ContentMaturityRatingAgencyDuplicate").is_empty(),
                "{ed:?}"
            );
        }
        let named = xml_cpl(
            "2016",
            &locale(&format!(
                "<ContentMaturityRatingList>{}</ContentMaturityRatingList>",
                rating("http://www.mpaa.org/2003-ratings", "R")
            )),
            "",
            "",
        );
        assert!(codes_for(
            &named,
            St2067_3Edition::V2020,
            "ContentMaturityRatingAgencyEmpty"
        )
        .is_empty());
    }

    #[test]
    fn ratings_from_different_agencies_or_locales_are_not_flagged() {
        let head = locale(&format!(
            "<ContentMaturityRatingList>{}{}</ContentMaturityRatingList>",
            rating("http://www.mpaa.org/2003-ratings", "R"),
            rating("http://www.bbfc.co.uk", "12")
        ));
        let cpl = xml_cpl("2016", &head, "", "");
        assert!(codes_for(
            &cpl,
            St2067_3Edition::V2020,
            "ContentMaturityRatingAgencyDuplicate"
        )
        .is_empty());
        // The same Agency in two Locales: one per list.
        let one = format!(
            "<ContentMaturityRatingList>{}</ContentMaturityRatingList>",
            rating("http://www.mpaa.org/2003-ratings", "R")
        );
        let head = format!("<LocaleList><Locale>{one}</Locale><Locale>{one}</Locale></LocaleList>");
        let cpl = xml_cpl("2016", &head, "", "");
        assert!(codes_for(
            &cpl,
            St2067_3Edition::V2020,
            "ContentMaturityRatingAgencyDuplicate"
        )
        .is_empty());
    }

    // ── §6.1.17 / §6.1.18 Signer and Signature together ──────────────────────

    const SIGNER: &str =
        "<Signer><ds:X509Data><ds:X509SubjectName>CN=x</ds:X509SubjectName></ds:X509Data></Signer>";
    const SIGNATURE: &str = "<ds:Signature><ds:SignedInfo/></ds:Signature>";

    #[test]
    fn signer_without_signature_is_flagged() {
        let cpl = xml_cpl("2013", "", "", SIGNER);
        for ed in ALL_EDITIONS {
            assert_eq!(codes_for(&cpl, ed, "SignerWithoutSignature").len(), 1);
            assert!(codes_for(&cpl, ed, "SignatureWithoutSigner").is_empty());
        }
    }

    #[test]
    fn signature_without_signer_is_flagged() {
        let cpl = xml_cpl("2016", "", "", SIGNATURE);
        for ed in ALL_EDITIONS {
            assert_eq!(codes_for(&cpl, ed, "SignatureWithoutSigner").len(), 1);
            assert!(codes_for(&cpl, ed, "SignerWithoutSignature").is_empty());
        }
    }

    #[test]
    fn signer_and_signature_together_or_absent_are_not_flagged() {
        let both = xml_cpl("2016", "", "", &format!("{SIGNER}{SIGNATURE}"));
        let none = xml_cpl("2016", "", "", "");
        for cpl in [&both, &none] {
            assert!(codes_for(cpl, St2067_3Edition::V2020, "SignerWithoutSignature").is_empty());
            assert!(codes_for(cpl, St2067_3Edition::V2020, "SignatureWithoutSigner").is_empty());
        }
    }

    /// Only the CPL's own Signer and Signature children count: an
    /// extension element named Signer, or the word in an Annotation, does not.
    #[test]
    fn signer_is_detected_as_a_root_child_only() {
        let head =
            r#"<ExtensionProperties><x:Signer xmlns:x="urn:x">me</x:Signer></ExtensionProperties>"#;
        let cpl = xml_cpl("2016", head, "", "");
        assert!(!cpl.has_signer);
        assert!(codes_for(&cpl, St2067_3Edition::V2020, "SignerWithoutSignature").is_empty());
        let head = "<Annotation>see &lt;Signer and x:Signature</Annotation>";
        let cpl = xml_cpl("2016", head, "", "");
        assert!(!cpl.has_signer && !cpl.has_signature);
    }

    // ── §6.5.2 Language tags (RFC 5646) ──────────────────────────────────────

    fn language_codes(tag: &str) -> Vec<String> {
        let head = locale(&format!(
            "<LanguageList><Language>{tag}</Language></LanguageList>"
        ));
        let cpl = xml_cpl("2016", &head, "", "");
        codes_for(&cpl, St2067_3Edition::V2020, "LocaleLanguageTagInvalid")
    }

    #[test]
    fn malformed_language_tags_are_flagged() {
        for tag in [
            "en_US",
            "e",
            "en-",
            "fr--CA",
            "1en",
            "en-US-",
            "abcdefghi",
            "en-a",
            "x",
            "en-x",
            "en-US-a-",
            "en-GB-oed-x",
            "de-1",
        ] {
            assert_eq!(language_codes(tag).len(), 1, "{tag}");
        }
    }

    /// Well-formed per the RFC 5646 ABNF. Whether a tag must also be valid
    /// (registered subtags) is an open question, so "english" (5*8ALPHA) passes.
    #[test]
    fn well_formed_language_tags_are_accepted() {
        for tag in [
            "en",
            "EN-us",
            "de-CH-1996",
            "zh-Hant-TW",
            "sr-Latn-RS",
            "es-419",
            "zh-yue-HK",
            "sl-rozaj-biske",
            "en-a-bbb-x-a-ccc",
            "x-whatever",
            "i-klingon",
            "en-GB-oed",
            "art-lojban",
            "qaa",
            "english",
        ] {
            assert!(language_codes(tag).is_empty(), "{tag}");
        }
    }

    // ── §6.5.3 Region subtags ────────────────────────────────────────────────

    fn region_codes(region: &str, ed: St2067_3Edition) -> Vec<String> {
        let head = locale(&format!(
            "<RegionList><Region>{region}</Region></RegionList>"
        ));
        let cpl = xml_cpl("2016", &head, "", "");
        codes_for(&cpl, ed, "LocaleRegionInvalid")
    }

    #[test]
    fn malformed_region_subtags_are_flagged() {
        for region in ["USA", "United States", "1", "U", "12", "1234", "U1"] {
            for ed in ALL_EDITIONS {
                assert_eq!(region_codes(region, ed).len(), 1, "{region}");
            }
        }
    }

    #[test]
    fn region_subtags_are_accepted() {
        for region in ["US", "nl", "419", "001"] {
            assert!(
                region_codes(region, St2067_3Edition::V2020).is_empty(),
                "{region}"
            );
        }
    }

    // ── §6.12.5 HashAlgorithm with Hash (2020) ───────────────────────────────

    const HASH: &str = "\n<Hash>yCsxE1M6xmEGkVoXAWWjvfq2VHM=</Hash>";
    const HASH_ALGORITHM: &str =
        "\n<HashAlgorithm Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\"/>";

    #[test]
    fn hash_without_hash_algorithm_is_flagged_in_2020() {
        let cpl = xml_cpl("2016", "", HASH, "");
        assert_eq!(
            codes_for(&cpl, St2067_3Edition::V2020, "HashAlgorithmMissing"),
            ["ST2067-3:2020:6.12.5/HashAlgorithmMissing"]
        );
        let cpl = xml_cpl("2016", "", HASH_ALGORITHM, "");
        assert_eq!(
            codes_for(&cpl, St2067_3Edition::V2020, "HashAlgorithmWithoutHash"),
            ["ST2067-3:2020:6.12.5/HashAlgorithmWithoutHash"]
        );
    }

    #[test]
    fn hash_with_hash_algorithm_or_neither_is_accepted() {
        for res in [format!("{HASH}{HASH_ALGORITHM}"), String::new()] {
            let cpl = xml_cpl("2016", "", &res, "");
            assert!(codes_for(&cpl, St2067_3Edition::V2020, "HashAlgorithmMissing").is_empty());
            assert!(codes_for(&cpl, St2067_3Edition::V2020, "HashAlgorithmWithoutHash").is_empty());
        }
    }

    /// 2013 has no HashAlgorithm element. 2016: a Hash without
    /// HashAlgorithm breaks §6.12.4 (the Hash is computed with the
    /// HashAlgorithm's algorithm); a HashAlgorithm without Hash is not
    /// reported, as §6.12.5 does not name the Hash element.
    #[test]
    fn hash_algorithm_presence_in_2013_and_2016() {
        let cpl = xml_cpl("2016", "", HASH, "");
        assert!(codes_for(&cpl, St2067_3Edition::V2013, "HashAlgorithmMissing").is_empty());
        assert_eq!(
            codes_for(&cpl, St2067_3Edition::V2016, "HashAlgorithmMissing"),
            ["ST2067-3:2016:6.12.4/HashAlgorithmMissing"]
        );
        let cpl = xml_cpl("2016", "", HASH_ALGORITHM, "");
        for ed in [St2067_3Edition::V2013, St2067_3Edition::V2016] {
            assert!(codes_for(&cpl, ed, "HashAlgorithmWithoutHash").is_empty());
        }
    }

    // ── §6.12.4 (2013) Hash length ───────────────────────────────────────────

    #[test]
    fn hash_of_another_length_is_flagged_in_2013() {
        // 16 bytes: neither 160 nor 256 bits.
        let cpl = xml_cpl("2013", "", "<Hash>1B2M2Y8AsgTpgAmY7PhCfg==</Hash>", "");
        assert_eq!(
            codes_for(&cpl, St2067_3Edition::V2013, "ResourceHashLength"),
            ["ST2067-3:2013:6.12.4/ResourceHashLength"]
        );
        // 20 and 32 bytes are both readings of the text.
        for hash in [
            "<Hash>yCsxE1M6xmEGkVoXAWWjvfq2VHM=</Hash>",
            "<Hash>47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=</Hash>",
        ] {
            let cpl = xml_cpl("2013", "", hash, "");
            assert!(codes_for(&cpl, St2067_3Edition::V2013, "ResourceHashLength").is_empty());
        }
    }

    // ── §5.2 UTF-8 ───────────────────────────────────────────────────────────

    fn with_declaration(decl: &str) -> CompositionPlaylist {
        let mut cpl = xml_cpl("2016", "", "", "");
        let src = cpl.source_xml.take().unwrap();
        cpl.source_xml = Some(format!("{decl}\n{src}"));
        cpl
    }

    #[test]
    fn cpl_declaring_another_encoding_is_flagged() {
        let cpl = with_declaration(r#"<?xml version="1.0" encoding="ISO-8859-1"?>"#);
        for ed in ALL_EDITIONS {
            assert_eq!(codes_for(&cpl, ed, "CplNotUtf8").len(), 1);
        }
        let mut cpl = with_declaration("");
        cpl.not_utf8 = true;
        assert_eq!(
            codes_for(&cpl, St2067_3Edition::V2016, "CplNotUtf8").len(),
            1
        );
        for decl in [
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            r#"<?xml version='1.0' encoding='utf-8' standalone='yes'?>"#,
            r#"<?xml version="1.0"?>"#,
            "",
        ] {
            let cpl = with_declaration(decl);
            assert!(
                codes_for(&cpl, St2067_3Edition::V2020, "CplNotUtf8").is_empty(),
                "{decl}"
            );
        }
    }

    // ── §6.1.17 Signer with X.509 ────────────────────────────────────────────

    #[test]
    fn x509_signer_names_one_certificate() {
        // SIGNER holds an X509Data without X509IssuerSerial.
        let cpl = xml_cpl("2016", "", "", &format!("{SIGNER}{SIGNATURE}"));
        for ed in ALL_EDITIONS {
            assert_eq!(codes_for(&cpl, ed, "SignerX509Data").len(), 1);
        }
        let good = "<Signer><ds:X509Data><ds:X509IssuerSerial><ds:X509IssuerName>CN=a</ds:X509IssuerName><ds:X509SerialNumber>1</ds:X509SerialNumber></ds:X509IssuerSerial></ds:X509Data></Signer>";
        let cpl = xml_cpl("2016", "", "", &format!("{good}{SIGNATURE}"));
        assert!(codes_for(&cpl, St2067_3Edition::V2020, "SignerX509Data").is_empty());
        let key_name = "<Signer><ds:KeyName>k</ds:KeyName></Signer>";
        let cpl = xml_cpl("2016", "", "", &format!("{key_name}{SIGNATURE}"));
        assert!(codes_for(&cpl, St2067_3Edition::V2020, "SignerX509Data").is_empty());
    }

    /// A Signer whose content nests deeper than the reader goes is not
    /// checked, quickly, and the CPL is reported as not fully validated.
    #[test]
    fn deeply_nested_signer_is_not_validated() {
        let mut cpl = xml_cpl("2016", "", "", &format!("{SIGNER}{SIGNATURE}"));
        let xml = cpl.source_xml.take().unwrap();
        let at = xml.find("<Signer>").unwrap() + "<Signer>".len();
        cpl.source_xml = Some(format!(
            "{}<x:a xmlns:x=\"urn:x\">{}{}",
            &xml[..at],
            "<x:a>".repeat(200_000),
            &xml[at..]
        ));
        let start = std::time::Instant::now();
        let codes: Vec<String> = validate_cpl_for(&cpl, St2067_3Edition::V2020)
            .into_iter()
            .map(|i| i.code)
            .collect();
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
        assert!(
            codes.iter().any(|c| c.ends_with("/SignatureNotValidated")),
            "{codes:?}"
        );
        assert!(!codes.iter().any(|c| c.ends_with("/SignerX509Data")));
    }

    // ── §6.2.1.2 / §6.3 Composition timecode ────────────────────────────────

    fn timecode(edit_rate: &str, rate: u32, address: &str) -> CompositionPlaylist {
        let head = format!(
            "<CompositionTimecode><TimecodeDropFrame>false</TimecodeDropFrame>\
             <TimecodeRate>{rate}</TimecodeRate><TimecodeStartAddress>{address}</TimecodeStartAddress>\
             </CompositionTimecode>"
        );
        let mut cpl = xml_cpl("2016", &head, "", "");
        let (n, d) = edit_rate.split_once(' ').unwrap();
        cpl.edit_rate = Some(EditRate::new(n.parse().unwrap(), d.parse().unwrap()));
        cpl
    }

    #[test]
    fn timecode_rate_is_the_nearest_integer_edit_rate() {
        for (rate, tc) in [
            ("24 1", 24),
            ("24000 1001", 24),
            ("30000 1001", 30),
            ("50 1", 50),
            ("60000 1001", 60),
            ("120 1", 120),
        ] {
            let cpl = timecode(rate, tc, "01:00:00:00");
            assert!(
                codes_for(&cpl, St2067_3Edition::V2020, "TimecodeRateMismatch").is_empty(),
                "{rate} {tc}"
            );
        }
        for (rate, tc) in [("24 1", 25), ("25 1", 50), ("48 1", 24), ("120 1", 60)] {
            let cpl = timecode(rate, tc, "01:00:00:00");
            for ed in ALL_EDITIONS {
                assert_eq!(
                    codes_for(&cpl, ed, "TimecodeRateMismatch").len(),
                    1,
                    "{rate} {tc}"
                );
            }
        }
    }

    #[test]
    fn timecode_start_address_fields_are_in_range() {
        for (tc, address) in [
            (24, "23:59:59:23"),
            (50, "00:00:00:24"),
            (60, "10:00:00;29"),
            (120, "29:00:00:59"),
        ] {
            let rate = format!("{tc} 1");
            let cpl = timecode(&rate, tc, address);
            assert!(
                codes_for(
                    &cpl,
                    St2067_3Edition::V2020,
                    "TimecodeStartAddressOutOfRange"
                )
                .is_empty(),
                "{tc} {address}"
            );
        }
        for (tc, address) in [
            (24, "24:00:00:00"),
            (24, "01:00:00:24"),
            (25, "01:00:00:25"),
            (50, "00:00:00:25"),
            (60, "00:00:00:30"),
        ] {
            let rate = format!("{tc} 1");
            let cpl = timecode(&rate, tc, address);
            for ed in ALL_EDITIONS {
                assert_eq!(
                    codes_for(&cpl, ed, "TimecodeStartAddressOutOfRange").len(),
                    1,
                    "{tc} {address}"
                );
            }
        }
    }

    fn drop_frame(rate: u32, address: &str) -> CompositionPlaylist {
        let head = format!(
            "<CompositionTimecode><TimecodeDropFrame>true</TimecodeDropFrame>\
             <TimecodeRate>{rate}</TimecodeRate><TimecodeStartAddress>{address}</TimecodeStartAddress>\
             </CompositionTimecode>"
        );
        let mut cpl = xml_cpl("2016", &head, "", "");
        let n = if rate == 30 { 30000 } else { 60000 };
        cpl.edit_rate = Some(EditRate::new(n, 1001));
        cpl
    }

    #[test]
    fn drop_frame_start_address_is_not_a_skipped_frame() {
        for (rate, address, code) in [
            (
                30,
                "01:01:00;00",
                "ST2067-3:2020:8/TimecodeStartAddressDropped",
            ),
            (
                30,
                "00:59:00;01",
                "ST2067-3:2020:8/TimecodeStartAddressDropped",
            ),
            (
                60,
                "01:01:00;01",
                "ST2067-3:2020:8/TimecodeStartAddressDroppedPair",
            ),
        ] {
            let cpl = drop_frame(rate, address);
            let issues: Vec<_> = validate_cpl_for(&cpl, St2067_3Edition::V2020)
                .into_iter()
                .filter(|i| i.code.contains("/TimecodeStartAddressDropped"))
                .collect();
            let found: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
            assert_eq!(found, [code], "{rate} {address}");
            let detail = issues[0].detail.as_deref().unwrap_or_default();
            let skipped = if rate == 30 {
                "frames 00 and 01 at"
            } else {
                "frame pairs 00 and 01 (frames 00 to 03)"
            };
            assert!(detail.contains(skipped), "{detail}");
            // 2013 and 2016 cite ST 12-1:2008, whose §5.2.2 drops the same
            // frame numbers and allows the same counting for frame pairs.
            let rule = code.rsplit('/').next().unwrap();
            for (ed, year) in [
                (St2067_3Edition::V2013, "2013"),
                (St2067_3Edition::V2016, "2016"),
            ] {
                assert_eq!(
                    codes_for(&cpl, ed, rule),
                    [format!("ST2067-3:{year}:8/{rule}")],
                    "{year} {rate} {address}"
                );
            }
        }
        for (rate, address) in [
            (30, "01:00:00;00"),
            (30, "01:10:00;01"),
            (30, "01:01:00;02"),
            (30, "01:01:01;00"),
            (60, "01:20:00;00"),
            (60, "01:01:00;02"),
        ] {
            let cpl = drop_frame(rate, address);
            assert!(
                validate_cpl_for(&cpl, St2067_3Edition::V2020)
                    .iter()
                    .all(|i| !i.code.contains("/TimecodeStartAddressDropped")),
                "{rate} {address}"
            );
        }
        // Not drop-frame, or a rate without drop-frame counting.
        let non_drop = timecode("30000 1001", 30, "01:01:00:00");
        assert!(validate_cpl_for(&non_drop, St2067_3Edition::V2020)
            .iter()
            .all(|i| !i.code.contains("/TimecodeStartAddressDropped")));
        let mut at_24 = drop_frame(30, "01:01:00;00");
        at_24.composition_timecode.as_mut().unwrap().timecode_rate = Some(24);
        at_24.edit_rate = Some(EditRate::new(24, 1));
        assert!(validate_cpl_for(&at_24, St2067_3Edition::V2020)
            .iter()
            .all(|i| !i.code.contains("/TimecodeStartAddressDropped")));
    }

    // ── §6.12.3 KeyId ────────────────────────────────────────────────────────

    #[test]
    fn encrypted_track_file_needs_a_key_id() {
        let track_file = ImfUuid::parse("urn:uuid:00000000-0000-0000-0000-000000000022").unwrap();
        let encrypted = vec!["urn:smpte:ul:060e2b34.04010107.0d010301.020b0100".to_string()];
        let plain = vec!["urn:smpte:ul:060e2b34.0401010d.0d010301.020c0100".to_string()];
        let cpl = xml_cpl("2016", "", "", "");
        let with_key = xml_cpl(
            "2016",
            "",
            "<KeyId>urn:uuid:00000000-0000-0000-0000-000000000099</KeyId>",
            "",
        );
        let other = ImfUuid::parse("urn:uuid:00000000-0000-0000-0000-000000000023").unwrap();
        let codes = |cpl: &CompositionPlaylist, c: &[String], triplet: Option<u64>| {
            let encryption = track_file_encryption([cpl], track_file, c, || triplet);
            key_id_missing(cpl, St2067_3Edition::V2020, track_file, encryption)
                .into_iter()
                .map(|i| (i.code, i.detail.unwrap_or_default()))
                .collect::<Vec<_>>()
        };
        // The header lists the encrypted essence container.
        let found = codes(&cpl, &encrypted, None);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "ST2067-3:2020:6.12.3/KeyIdMissing");
        assert!(found[0].1.contains("header"), "{}", found[0].1);
        // The header does not, but the essence holds an encrypted triplet.
        let found = codes(&cpl, &plain, Some(4096));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "ST2067-3:2020:6.12.3/KeyIdMissing");
        assert!(
            found[0].1.contains("triplet at byte 4096"),
            "{}",
            found[0].1
        );
        // Neither.
        assert!(codes(&cpl, &plain, None).is_empty());
        // A Resource with a KeyId: the essence is not read.
        assert_eq!(
            track_file_encryption([&with_key], track_file, &plain, || panic!("read")),
            None
        );
        assert!(codes(&with_key, &encrypted, None).is_empty());
        // A Track File no Resource uses.
        assert!(key_id_missing(
            &cpl,
            St2067_3Edition::V2020,
            other,
            Some(TrackFileEncryption::Header)
        )
        .is_empty());
    }

    // ── §6.1.12 / §6.11.3 Edit Rate of zero ──────────────────────────────────

    #[test]
    fn a_composition_edit_rate_of_zero_is_flagged() {
        let mut cpl = xml_cpl("2016", "", "", "");
        cpl.edit_rate = Some(crate::cpl::EditRate {
            numerator: 0,
            denominator: 1,
        });
        for (ed, code) in [
            (
                St2067_3Edition::V2013,
                "ST2067-3:2013:6.1.12/CompositionEditRateZero",
            ),
            (
                St2067_3Edition::V2016,
                "ST2067-3:2016:6.1.12/CompositionEditRateZero",
            ),
            (
                St2067_3Edition::V2020,
                "ST2067-3:2020:6.1.12/CompositionEditRateZero",
            ),
        ] {
            assert_eq!(codes_for(&cpl, ed, "CompositionEditRateZero"), [code]);
        }
    }

    #[test]
    fn a_resource_edit_rate_of_zero_is_flagged() {
        let cpl = xml_cpl("2016", "", "\n<EditRate>0 1001</EditRate>", "");
        for (ed, code) in [
            (
                St2067_3Edition::V2013,
                "ST2067-3:2013:6.11.3/ResourceEditRateZero",
            ),
            (
                St2067_3Edition::V2016,
                "ST2067-3:2016:6.11.3/ResourceEditRateZero",
            ),
            (
                St2067_3Edition::V2020,
                "ST2067-3:2020:6.11.3/ResourceEditRateZero",
            ),
        ] {
            assert_eq!(codes_for(&cpl, ed, "ResourceEditRateZero"), [code]);
        }
    }

    #[test]
    fn a_resource_edit_rate_of_zero_in_an_extension_sequence_is_flagged() {
        let xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2016" xmlns:x="urn:example:ext" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>2024-01-01T00:00:00Z</IssueDate>
            <ContentTitle>T</ContentTitle>
            <EditRate>24 1</EditRate>
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList><x:DataSequence>
                    <Id>urn:uuid:00000000-0000-0000-0000-000000000010</Id>
                    <TrackId>urn:uuid:00000000-0000-0000-0000-000000000011</TrackId>
                    <ResourceList><Resource xsi:type="TrackFileResourceType">
                        <Id>urn:uuid:00000000-0000-0000-0000-000000000020</Id>
                        <EditRate>0 1</EditRate>
                        <IntrinsicDuration>24</IntrinsicDuration>
                        <SourceEncoding>urn:uuid:00000000-0000-0000-0000-000000000021</SourceEncoding>
                        <TrackFileId>urn:uuid:00000000-0000-0000-0000-000000000022</TrackFileId>
                    </Resource></ResourceList>
                </x:DataSequence></SequenceList>
            </Segment></SegmentList>
        </CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml).expect("test CPL parses");
        assert_eq!(
            cpl.segment_list.segments[0]
                .sequence_list
                .extension_sequences
                .len(),
            1
        );
        for ed in ALL_EDITIONS {
            assert_eq!(codes_for(&cpl, ed, "ResourceEditRateZero").len(), 1);
        }
    }

    #[test]
    fn edit_rates_above_zero_are_accepted() {
        let cpl = xml_cpl("2016", "", "\n<EditRate>24000 1001</EditRate>", "");
        for ed in ALL_EDITIONS {
            assert!(codes_for(&cpl, ed, "CompositionEditRateZero").is_empty());
            assert!(codes_for(&cpl, ed, "ResourceEditRateZero").is_empty());
        }
    }

    // ── Marker Label of an unknown scope ─────────────────────────────────────

    fn scope_notices(cpl: &CompositionPlaylist, ed: St2067_3Edition) -> Vec<String> {
        validate_cpl_for(cpl, ed)
            .into_iter()
            .map(|i| i.code)
            .filter(|c| c.ends_with("/MarkerLabelScopeNotValidated"))
            .collect()
    }

    /// 2016 and 2020: the scope determines the permitted values, unknown to
    /// imferno for this scope, so the Label is reported as not checked.
    #[test]
    fn a_marker_label_of_an_unknown_scope_is_reported_as_not_checked() {
        let cpl = cpl_with_marker(NS_2016, Some("http://example.com/markers"), "SCENE");
        for ed in [St2067_3Edition::V2016, St2067_3Edition::V2020] {
            assert_eq!(
                scope_notices(&cpl, ed),
                ["IMFERNO:Cpl/MarkerLabelScopeNotValidated"],
                "{ed:?}"
            );
        }
    }

    /// 2013 §6.14.2: a Label of another scope is outside the edition; a
    /// standard-marker scope the edition knows is checked, not skipped.
    #[test]
    fn known_scopes_and_2013_raise_no_scope_notice() {
        let cpl = cpl_with_marker(NS_2016, Some("http://example.com/markers"), "SCENE");
        assert!(scope_notices(&cpl, St2067_3Edition::V2013).is_empty());
        let cpl = cpl_with_marker(NS_2016, Some(SCOPE_2016), "FFDC");
        for ed in [St2067_3Edition::V2016, St2067_3Edition::V2020] {
            assert!(scope_notices(&cpl, ed).is_empty());
        }
        let cpl = cpl_with_marker(NS_2016, None, "FFOC");
        for ed in ALL_EDITIONS {
            assert!(scope_notices(&cpl, ed).is_empty());
        }
    }

    // ── §6.12.1 SourceEncoding without an EssenceDescriptorList ──────────────

    #[test]
    fn source_encoding_without_essence_descriptor_list_is_flagged() {
        // The test CPL has a SourceEncoding and no EssenceDescriptorList.
        let cpl = xml_cpl("2016", "", "", "");
        for (ed, code) in [
            (
                St2067_3Edition::V2013,
                "ST2067-3:2013:6.12.1/SourceEncodingNoEssenceDescriptorList",
            ),
            (
                St2067_3Edition::V2016,
                "ST2067-3:2016:6.12.1/SourceEncodingNoEssenceDescriptorList",
            ),
            (
                St2067_3Edition::V2020,
                "ST2067-3:2020:6.12.1/SourceEncodingNoEssenceDescriptorList",
            ),
        ] {
            assert_eq!(
                codes_for(&cpl, ed, "SourceEncodingNoEssenceDescriptorList"),
                [code]
            );
        }
    }
}
