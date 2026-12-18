//! SMPTE ST 2067 Constraints Validation Framework
//!
//! Implements the factory + trait pattern for normative IMF constraints validation:
//! one validator struct per SMPTE spec edition, dispatched by namespace URI.
//!
//! Each SMPTE spec version gets its own validator struct. The factory dispatches
//! by namespace URI. Multiple validators run per CPL — typically one for core
//! constraints and one (or more) for application profiles.
//!
//! ## Validation Architecture
//!
//! ```text
//! CPL namespaces ──→ Factory ──→ [CoreConstraints2020, App2E2023, ...]
//!                                  │                    │
//!                             validate_cpl()       validate_cpl()
//!                                  │                    │
//!                          Vec<ValidationIssue>  Vec<ValidationIssue>
//!                                  └────── merge ───────┘
//! ```
//!
//! ## Implemented Specs
//!
//! - **ST 2067-2:2020** Core Constraints (`CoreConstraints2020`)
//! - **ST 2067-2:2016** Core Constraints (`CoreConstraints2016`)
//! - **ST 2067-2:2013** Core Constraints (`CoreConstraints2013`)
//! - **ST 2067-20:2013/2016** Application #2 (`App2_2013`, `App2_2016`)
//! - **ST 2067-21:2014/2016/2020 (+Am1)/2023/2026** Application Profile #2E
//!   (`App2E2014`, `App2E2016`, `App2E2020`, `App2E2023`, `App2E2026`), each
//!   against its own edition's text
//! - **ST 2067-50:2018** Application #5 ACES (`App5_2018`), on the CPL only
//! - **ST 2067-201:2019/2021** IAB Level 0 Plug-in (`AppIabPlugin2019`, `AppIabPlugin2021`)
//! - **ST 2067-202:2023** ISXD Plug-in (`AppIsxdPlugin2023`)
//! - **ST 2067-203:2023** MGA S-ADM Audio Plug-in, CPL level (`AppSadmPlugin2023`)
//! - **ST 2067-204:2026-05** Audio with ADM Metadata Plug-in, CPL level (`AppAdmPlugin2026`)

mod app2;
mod app2e;
pub(crate) mod app5;
pub(crate) mod core_cpl;
pub(crate) mod edition;
pub mod iab;
pub mod isxd;
pub mod sadm;
#[cfg(test)]
mod sequence_coverage_tests;

pub use app2::{App2, App2Edition, App2_2013, App2_2016};
pub(crate) use app2e::codestream_issues;
pub use app2e::{
    read_image_essence, App2E, App2E2014, App2E2016, App2E2020, App2E2023, App2E2026, App2EEdition,
    Frame, Frames, ImageEssence, Wrapped,
};
pub use app5::{App5, App5_2018};
pub use edition::{
    any_has_iab, application_claims, application_identification_core_edition,
    applications_outside_namespace, core_pin_sources, cpl_core_edition, cpl_core_edition_with,
    cpl_core_evidence, cpl_edition, cpl_edition_checked_with, cpl_evidence, cpl_iab_edition,
    declared_core_constraints_editions, iab_editions_citing, mxf_editions,
    package_core_edition_with, pinned_choice, pinned_message, resolve as resolve_edition,
    ApplicationClaim, CorePin, EditionChoice, Evidence, MxfPlugin, PinOption, PinSource, Pins,
};
pub use iab::{AppIabPlugin2019, AppIabPlugin2021, AppIabPlugin2026, URI_2019, URI_2019_SCHEMAS};
pub use isxd::{AppIsxdPlugin2023, URI_2022};
pub use sadm::{AppAdmPlugin2026, AppSadmPlugin2023, URI_2067_203_2022, URI_2067_204_2022};

use std::collections::{HashMap, HashSet};

use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::catalogue::st2067_201::St2067_201Edition;
use crate::catalogue::st2067_3::{self, St2067_3Edition};
use crate::catalogue::st2067_50::St2067_50Edition;
use crate::cpl::CompositionPlaylist;
use crate::cpl::{CodingEquations, ColorPrimaries, EditRate, TransferCharacteristic};
use crate::diagnostics::{Location, ValidationIssue};

// ═════════════════════════════════════════════════════════════════════════════
// Trait
// ═════════════════════════════════════════════════════════════════════════════

/// A normative constraints validator, dispatched by namespace URI.
///
/// Each SMPTE spec version implements this trait. Multiple validators
/// run per CPL — one for core constraints, one for CPL schema, and one
/// (or more) for application profiles.
pub trait ConstraintsValidator {
    /// Human-readable specification identifier, e.g. "ST 2067-2:2020 Core Constraints".
    fn spec_id(&self) -> &str;

    /// Validate a CPL against this constraint set.
    /// Returns a list of validation issues (may be empty for compliant content).
    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue>;

    /// The Extension Sequence kind whose CPL-level constraints this
    /// validator checks for `cpl`, if any. The runner then narrows that
    /// kind's `IMFERNO:Cpl/ExtensionSequenceNotValidated` notice to what is
    /// still not validated (it stays a notice: the package is still not
    /// fully validated).
    fn extension_coverage(&self, _cpl: &CompositionPlaylist) -> Option<ExtensionCoverage> {
        None
    }

    /// The ST 2067-21 (App #2E) edition this validator checks, if it is an
    /// App #2E validator. The ST 2067-21 schema findings of the CPL are
    /// reported in that edition (see [`run_validators`]).
    fn st2067_21_edition(&self) -> Option<App2EEdition> {
        None
    }
}

/// What a plug-in validator checks of an Extension Sequence kind, and what
/// it leaves unchecked (see [`ConstraintsValidator::extension_coverage`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionCoverage {
    /// Namespace URI of the Sequence element.
    pub namespace: &'static str,
    /// Local name of the Sequence element.
    pub name: &'static str,
    /// What was checked (only what actually ran for this CPL).
    pub checked: String,
    /// What was not validated.
    pub not_checked: &'static str,
    /// What was not validated, in a few plain words for the message
    /// (`its track files and audio metadata`).
    pub missing: &'static str,
}

/// The location path of the `ExtensionSequenceNotValidated` notice of a
/// Sequence kind: `{namespace}name`.
fn extension_kind_path(namespace: Option<&str>, name: &str) -> String {
    format!("{{{}}}{}", namespace.unwrap_or(""), name)
}

/// Run `validators` on `cpl`, then narrow the `ExtensionSequenceNotValidated`
/// notice of each Extension Sequence kind a validator covered at CPL level.
fn run_validators(
    validators: &[Box<dyn ConstraintsValidator>],
    cpl: &CompositionPlaylist,
) -> Vec<ValidationIssue> {
    let mut all_issues = Vec::new();
    let mut covered: Vec<ExtensionCoverage> = Vec::new();
    for v in validators {
        // A finding another validator already reported is not repeated: a
        // CPL listing both ST 2067-20:2016 and ST 2067-21:2016 gets the
        // ST 2067-20 findings from both validators.
        let before = all_issues.len();
        for issue in v.validate_cpl(cpl) {
            let same = |i: &&ValidationIssue| {
                i.code == issue.code
                    && i.message == issue.message
                    && i.detail == issue.detail
                    && i.location == issue.location
            };
            if !all_issues[..before].iter().any(|i| same(&i)) {
                all_issues.push(issue);
            }
        }
        covered.extend(v.extension_coverage(cpl));
    }
    // The MaxCLL / MaxFALL schema findings were made against the vendored
    // ST 2067-21:2016 schema; the 2020, 2023 and 2026 editions declare the
    // same elements in the same namespace. They are reported in the App #2E
    // edition(s) the CPL is validated against, when that edition has them.
    let mut app2e: Vec<App2EEdition> = Vec::new();
    for e in validators.iter().filter_map(|v| v.st2067_21_edition()) {
        if !app2e.contains(&e) {
            app2e.push(e);
        }
    }
    if !app2e.is_empty() {
        let mut out = Vec::with_capacity(all_issues.len());
        for issue in all_issues {
            let vendored = issue.spec == crate::diagnostics::rule::Spec::St2067_21
                && issue.category == crate::diagnostics::Category::Schema
                && issue.edition == "2016";
            let moved: Vec<ValidationIssue> = if vendored {
                app2e
                    .iter()
                    .filter_map(|e| {
                        crate::xsd::in_edition(&issue, crate::diagnostics::Edition::label(*e))
                    })
                    .collect()
            } else {
                Vec::new()
            };
            if moved.is_empty() {
                out.push(issue);
            } else {
                for m in moved {
                    let same = |i: &ValidationIssue| {
                        i.code == m.code && i.detail == m.detail && i.location == m.location
                    };
                    if !out.iter().any(same) {
                        out.push(m);
                    }
                }
            }
        }
        all_issues = out;
    }
    for c in covered {
        let path = extension_kind_path(Some(c.namespace), c.name);
        for issue in all_issues.iter_mut().filter(|i| {
            i.rule == imferno::ExtensionSequenceNotValidated.id()
                && i.location.path.as_deref() == Some(path.as_str())
        }) {
            let kind = extension_kind_label(Some(c.namespace), c.name, 1);
            issue.message = format!(
                "Only partly checked: the {kind} in this CPL; {} are not checked yet.",
                c.missing
            );
            issue.detail = Some(format!(
                "{} (namespace {}): {}; not checked yet: {}. The package is not fully \
                 validated.",
                c.name, c.namespace, c.checked, c.not_checked
            ));
        }
    }
    all_issues
}

/// What an `ExtensionSequenceNotValidated` message calls `count` Extension
/// Sequences of one kind: `S-ADM audio (ST 2067-203)` for the kinds with a
/// plain name, else the element name (`AncillaryDataSequence Sequence`).
fn extension_kind_label(namespace: Option<&str>, name: &str, count: usize) -> String {
    let plain = [
        (
            "http://www.smpte-ra.org/ns/2067-203/",
            "S-ADM audio (ST 2067-203)",
        ),
        (
            "http://www.smpte-ra.org/ns/2067-204/",
            "ADM audio (ST 2067-204)",
        ),
    ];
    if let Some((_, label)) =
        namespace.and_then(|ns| plain.iter().find(|(prefix, _)| ns.starts_with(prefix)))
    {
        return (*label).to_string();
    }
    let sequences = if count == 1 { "Sequence" } else { "Sequences" };
    match namespace.and_then(extension_namespace_spec) {
        Some(spec) => format!("{name} {sequences} ({spec})"),
        None => format!("{name} {sequences}"),
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// Factory
// ═════════════════════════════════════════════════════════════════════════════

/// Registry abstraction for resolving validators by namespace/profile URIs.
pub trait ValidatorRegistry {
    /// Resolve a single validator by namespace URI.
    fn resolve_namespace(&self, namespace_uri: &str) -> Option<Box<dyn ConstraintsValidator>>;

    /// Resolve all applicable validators for a CPL.
    fn resolve_for_cpl(&self, cpl: &CompositionPlaylist) -> Vec<Box<dyn ConstraintsValidator>> {
        if is_not_imf_cpl(cpl) {
            return vec![Box::new(NotImfCpl { core_pin: None })];
        }
        let mut validators: Vec<Box<dyn ConstraintsValidator>> = Vec::new();

        if let Some(core) = cpl_core_edition(cpl) {
            // The ST 2067-3 rules run inside the Core Constraints validator.
            let cpl_choice = cpl_edition(cpl, &Pins::default());
            let v: Box<dyn ConstraintsValidator> = Box::new(CoreConstraints {
                edition: core.edition,
                cpl: Some(cpl_choice.edition),
            });
            let notices: Vec<Notice> = notices_of(&core)
                .into_iter()
                .chain(notices_of(&cpl_choice))
                .collect();
            validators.push(EditionNotices::wrap(v, notices));
        }

        let pins = Pins::default();
        push_application_validators(
            cpl,
            |uri| resolve_in_cpl(cpl, uri, pins, |u| self.resolve_namespace(u)),
            &mut validators,
        );

        push_sequence_presence_plugins(cpl, pins, &mut validators);

        validators
    }
}

/// Resolve the CPL's ApplicationIdentification URIs (an `xs:list`) to
/// validators. When the element is absent, a URI does not resolve, or no
/// URI is an application profile (plug-in URIs such as IAB or ISXD only),
/// a validator emitting `IMFERNO:Package/ApplicationProfileNotValidated`
/// is added, so a CPL whose application profile was not checked is not
/// reported as if it passed.
/// Plug-in validators still run.
fn push_application_validators(
    cpl: &CompositionPlaylist,
    resolve: impl Fn(&str) -> Option<Box<dyn ConstraintsValidator>>,
    validators: &mut Vec<Box<dyn ConstraintsValidator>>,
) {
    let uris: Vec<&str> = cpl
        .extension_properties
        .as_ref()
        .and_then(|ext| ext.application_identification.as_deref())
        .map(|ids| ids.split_whitespace().collect())
        .unwrap_or_default();
    let mut unrecognised = Vec::new();
    // URIs that are no application profile: plug-in URIs (their
    // validators run) and Core Constraints URIs (no validator: evidence for
    // the one Core Constraints edition, see below).
    let mut not_app_profile = Vec::new();
    let mut any_app_profile = false;
    for uri in &uris {
        // A Core Constraints namespace is evidence for the one Core
        // Constraints validator (cpl_core_evidence), not a second validator
        // that would bypass the caller's pins and the edition notices.
        if CoreSpecTarget::from_namespace_uri(uri).is_some() {
            not_app_profile.push(uri.to_string());
            continue;
        }
        match resolve(uri) {
            Some(v) => {
                if App2EEdition::from_application_identification(uri).is_some()
                    || App2Edition::from_application_identification(uri).is_some()
                    || St2067_50Edition::from_application_identification(uri).is_some()
                {
                    any_app_profile = true;
                } else {
                    not_app_profile.push(uri.to_string());
                }
                validators.push(v);
            }
            None => unrecognised.push(uri.to_string()),
        }
    }
    if uris.is_empty() || !any_app_profile || !unrecognised.is_empty() {
        validators.push(Box::new(ApplicationProfileNotValidated {
            any_validated: any_app_profile,
            unrecognised,
            not_app_profile,
        }));
    }
}

/// Whether a CPL is outside IMF: its namespace is not an ST 2067-3
/// namespace (a D-Cinema ST 429-7 CPL, or an unknown namespace).
fn is_not_imf_cpl(cpl: &CompositionPlaylist) -> bool {
    !crate::cpl::is_imf_cpl_namespace(&cpl.namespace)
}

/// What a CPL outside IMF has instead of an ST 2067-3 namespace, for the
/// `ST2067-2/NotImfCompositionPlaylist` message.
pub(crate) fn not_imf_namespace_phrase(namespace: &crate::cpl::CplNamespace) -> String {
    match namespace {
        crate::cpl::CplNamespace::Dci429_7 => {
            format!("the D-Cinema ST 429-7 Composition Playlist namespace {namespace}")
        }
        crate::cpl::CplNamespace::Unknown(ns) if ns.is_empty() => "no namespace".into(),
        ns => format!("the namespace {ns}, which is not an ST 2067-3 namespace"),
    }
}

/// The ST 2067-3 edition a CPL is validated against under `selection`: the
/// caller's `cpl_spec` pin, else the edition resolved from the CPL and the
/// core and IAB pins. `None` for a CPL outside IMF (no ST 2067-3 rule
/// applies). Shared by the validator registry and the package-level CPL
/// checks so the two resolve the same edition.
pub(crate) fn selected_cpl_edition(
    cpl: &CompositionPlaylist,
    selection: &ValidatorSelection,
) -> Option<EditionChoice<St2067_3Edition>> {
    if is_not_imf_cpl(cpl) {
        return None;
    }
    Some(cpl_edition(cpl, &selection.pins()))
}

/// Reports `ST2067-2/NotImfCompositionPlaylist` for a CPL outside IMF (the
/// only validator such a CPL gets), against the pinned ST 2067-2 edition,
/// else the newest, announced.
struct NotImfCpl {
    core_pin: Option<CorePin>,
}

impl ConstraintsValidator for NotImfCpl {
    fn spec_id(&self) -> &str {
        "imferno IMF CPL check"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        let pinned = self.core_pin.and_then(|pin| {
            cpl_core_edition_with(
                cpl,
                &Pins {
                    core: Some(pin),
                    ..Pins::default()
                },
            )
        });
        let choice = match pinned {
            Some(choice) => choice,
            None => resolve_edition(
                "this CPL",
                &format!("its namespace `{}`", cpl.namespace),
                &[],
                &[],
            ),
        };
        let seen = not_imf_namespace_phrase(&cpl.namespace);
        let loc = Location::new().with_cpl(cpl.id);
        let mut out: Vec<ValidationIssue> = notices_of(&choice)
            .into_iter()
            .map(|(rule, n)| {
                ValidationIssue::from_notice(rule, ImfernoEdition::Current, &n)
                    .with_location(loc.clone())
            })
            .collect();
        out.push(
            ValidationIssue::from_rule(
                &st2067_2::NotImfCompositionPlaylist,
                choice.edition,
                "This CPL is not an IMF Composition Playlist, so no IMF rules were applied to it.",
            )
            .with_detail(format!("CPL {}: it has {seen}.", cpl.id))
            .with_location(loc),
        );
        out
    }
}

/// An edition notice: `IMFERNO:Package/EditionPinned`, `EditionAssumed` or
/// `EditionConflict`, and its message.
type Notice = (&'static crate::diagnostics::Rule<ImfernoEdition>, String);

/// The notices of an edition choice: pinned (set by the caller), assumed
/// (undetermined, newest applied) and conflict (namespace vs evidence).
fn notices_of<E>(c: &EditionChoice<E>) -> Vec<Notice> {
    c.pinned
        .iter()
        .map(|m| (&imferno::EditionPinned, m.clone()))
        .chain(
            c.assumed
                .iter()
                .map(|m| (&imferno::EditionAssumed, m.clone())),
        )
        .chain(
            c.conflict
                .iter()
                .map(|m| (&imferno::EditionConflict, m.clone())),
        )
        .collect()
}

/// Notices about the caller's selection, reported with a CPL validated on
/// its own (`IMFERNO:Package/PinNotApplied`).
struct CplNotices(Vec<Notice>);

impl ConstraintsValidator for CplNotices {
    fn spec_id(&self) -> &str {
        "imferno selection notices"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        self.0
            .iter()
            .map(|(rule, n)| {
                ValidationIssue::from_notice(rule, ImfernoEdition::Current, n)
                    .with_location(Location::new().with_cpl(cpl.id))
            })
            .collect()
    }
}

/// Emits the edition notices of a CPL (see [`edition::resolve`]) before
/// the findings of the validator whose editions they concern.
struct EditionNotices {
    /// The validator the notices concern.
    inner: Box<dyn ConstraintsValidator>,
    notices: Vec<Notice>,
}

impl EditionNotices {
    /// `inner`, reporting `notices` before its findings (`inner` itself
    /// when there are none).
    fn wrap(
        inner: Box<dyn ConstraintsValidator>,
        notices: Vec<Notice>,
    ) -> Box<dyn ConstraintsValidator> {
        if notices.is_empty() {
            inner
        } else {
            Box::new(Self { inner, notices })
        }
    }
}

impl ConstraintsValidator for EditionNotices {
    fn spec_id(&self) -> &str {
        self.inner.spec_id()
    }

    fn extension_coverage(&self, cpl: &CompositionPlaylist) -> Option<ExtensionCoverage> {
        self.inner.extension_coverage(cpl)
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        let mut issues: Vec<ValidationIssue> = self
            .notices
            .iter()
            .map(|(rule, n)| {
                ValidationIssue::from_notice(rule, ImfernoEdition::Current, n)
                    .with_location(Location::new().with_cpl(cpl.id))
            })
            .collect();
        issues.extend(self.inner.validate_cpl(cpl));
        issues
    }
}

/// Emits `IMFERNO:Package/ApplicationProfileNotValidated` (see
/// [`push_application_validators`]).
struct ApplicationProfileNotValidated {
    /// An application-profile validator ran for some URI.
    any_validated: bool,
    /// URIs with no validator.
    unrecognised: Vec<String>,
    /// URIs whose (plug-in or core) validator ran but which are not an
    /// application profile.
    not_app_profile: Vec<String>,
}

impl ConstraintsValidator for ApplicationProfileNotValidated {
    fn spec_id(&self) -> &str {
        "imferno application-profile dispatch"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        let (message, detail) = if self.unrecognised.is_empty() && self.not_app_profile.is_empty() {
            (
                "Skipped the application rules: the CPL does not name the application it follows.",
                None,
            )
        } else if !self.any_validated && self.unrecognised.is_empty() {
            (
                "Skipped the application rules: the CPL's ApplicationIdentification names no \
                 application, only add-on or core specifications.",
                Some(format!(
                    "ApplicationIdentification lists only {}, which were checked",
                    self.not_app_profile.join(" ")
                )),
            )
        } else if self.any_validated {
            (
                "Skipped the rules of an application this CPL names: imferno does not support it \
                 yet.",
                Some(format!(
                    "ApplicationIdentification lists, without a validator: {}",
                    self.unrecognised.join(" ")
                )),
            )
        } else {
            (
                "Skipped the application rules: imferno does not support the application this \
                 CPL names yet.",
                Some(format!(
                    "No validator for: {}{}",
                    self.unrecognised.join(" "),
                    if self.not_app_profile.is_empty() {
                        String::new()
                    } else {
                        format!("; add-on or core only: {}", self.not_app_profile.join(" "))
                    }
                )),
            )
        };
        let issue = ValidationIssue::from_rule(
            &imferno::ApplicationProfileNotValidated,
            ImfernoEdition::Current,
            message,
        );
        let issue = match detail {
            Some(d) => issue.with_detail(d),
            None => issue,
        };
        vec![issue.with_location(crate::diagnostics::Location::new().with_cpl(cpl.id))]
    }
}

/// Add plug-in validators signaled by sequence presence rather than by
/// `ApplicationIdentification`.
///
/// ST 2067-201 (IAB) and ST 2067-202 (ISXD) are *plug-ins* on top of an
/// application profile: real-world CPLs declare the application (e.g.
/// App2E `.../2067-21/2016`) in `ApplicationIdentification` and signal
/// plug-in usage by the presence of `iab:IABSequence` / `isxd:ISXDSequence`
/// elements in the segment sequence lists — the plug-in namespace often
/// never appears in `ApplicationIdentification` at all (this is exactly
/// how the IAB/ISXD corpus fixtures are authored). Before this dispatch
/// existed, the IAB/ISXD plugins were only reachable by direct
/// construction — `imferno validate` never ran them.
///
/// Skips a plug-in if a validator for its spec was already selected via
/// URI resolution, so a CPL that both declares the URI and carries the
/// sequences doesn't get validated twice.
fn push_sequence_presence_plugins(
    cpl: &CompositionPlaylist,
    pins: Pins,
    validators: &mut Vec<Box<dyn ConstraintsValidator>>,
) {
    let has_iab = cpl
        .segment_list
        .segments
        .iter()
        .any(|s| !s.sequence_list.iab_sequences.is_empty());
    // ISXD also when an EssenceDescriptor is an ISXD one: ST 2067-202 §6
    // asks a CPL that references an ISXD Track File for an ISXD Virtual
    // Track, which only the plug-in can report missing.
    let has_isxd = cpl
        .segment_list
        .segments
        .iter()
        .any(|s| !s.sequence_list.isxd_sequences.is_empty())
        || cpl.essence_descriptor_list.as_ref().is_some_and(|l| {
            l.essence_descriptors
                .iter()
                .any(|d| d.isxd_data_essence_descriptor.is_some())
        });

    let already = |needle: &str, validators: &[Box<dyn ConstraintsValidator>]| {
        validators.iter().any(|v| v.spec_id().contains(needle))
    };

    // Every published ST 2067-201 edition (2019/2021/2026) reuses the 2019
    // namespace URI, so the sequence itself can't tell editions apart.
    // `cpl_iab_edition` chooses: a pin (iabSpec, or the edition a coreSpec or
    // cplSpec pin cites), else the ST 2067-2 edition the CPL itself names
    // (2016 → 2019; 2020 → 2021 or 2026) and 2026-only items, announced when
    // inferred or assumed.
    if has_iab && !already("2067-201", validators) {
        validators.push(iab_for_cpl(cpl, pins));
    }
    if has_isxd && !already("2067-202", validators) {
        validators.push(Box::new(AppIsxdPlugin2023));
    }
    // ST 2067-203 / -204: an Extension Sequence of the plug-in's kind, or a
    // Virtual Track Parameter Set of its namespace (one without a Sequence
    // is itself a finding, §6.3.4.3).
    if sadm::cpl_uses(cpl, sadm::URI_2067_203_2022) && !already("2067-203", validators) {
        validators.push(Box::new(AppSadmPlugin2023));
    }
    if sadm::cpl_uses(cpl, sadm::URI_2067_204_2022) && !already("2067-204", validators) {
        validators.push(Box::new(AppAdmPlugin2026));
    }
}

/// The IAB plug-in validator of `edition`.
pub fn iab_validator(edition: St2067_201Edition) -> Box<dyn ConstraintsValidator> {
    match edition {
        St2067_201Edition::V2019 => Box::new(AppIabPlugin2019),
        St2067_201Edition::V2021 => Box::new(AppIabPlugin2021),
        St2067_201Edition::V2026 => Box::new(AppIabPlugin2026),
    }
}

/// The IAB plug-in validator for `cpl`, in the edition
/// [`cpl_iab_edition`] chooses, announcing it when assumed.
/// The IAB plug-in for a URI resolved without a CPL: it chooses the
/// ST 2067-201 edition per CPL when it validates (no pins).
struct IabPerCpl;

impl ConstraintsValidator for IabPerCpl {
    fn spec_id(&self) -> &str {
        "ST 2067-201 (IAB Level 0 Plug-in, edition per CPL)"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        iab_for_cpl(cpl, Pins::default()).validate_cpl(cpl)
    }
}

fn iab_for_cpl(cpl: &CompositionPlaylist, pins: Pins) -> Box<dyn ConstraintsValidator> {
    let choice = cpl_iab_edition(cpl, &pins);
    EditionNotices::wrap(iab_validator(choice.edition), notices_of(&choice))
}

/// Resolve an ApplicationIdentification URI of `cpl`: an IAB namespace URI
/// gets the CPL's IAB edition ([`iab_for_cpl`]), anything else `resolve`.
fn resolve_in_cpl(
    cpl: &CompositionPlaylist,
    uri: &str,
    pins: Pins,
    resolve: impl Fn(&str) -> Option<Box<dyn ConstraintsValidator>>,
) -> Option<Box<dyn ConstraintsValidator>> {
    if uri == iab::URI_2019 || uri == iab::URI_2019_SCHEMAS {
        Some(iab_for_cpl(cpl, pins))
    } else {
        resolve(uri)
    }
}

/// Built-in namespace/profile resolver for supported SMPTE validators.
pub struct BuiltinValidatorRegistry;

impl ValidatorRegistry for BuiltinValidatorRegistry {
    fn resolve_namespace(&self, namespace_uri: &str) -> Option<Box<dyn ConstraintsValidator>> {
        // ST 2067-21: each edition's own ApplicationIdentification value
        // (2014 §7 Table 5, 2016 §7.1 Table 8, 2020 and 2023 §7.1 Table 15,
        // 2026 §8.1 Figure 2) selects that edition. The 2023 edition's value
        // is `.../ns/2067-21/2021`; no edition defines `.../2067-21/2015` or
        // `.../ns/2067-21/2023`.
        if let Some(edition) = App2EEdition::from_application_identification(namespace_uri) {
            return Some(app2e_validator(edition));
        }
        // ST 2067-20 §7.1 Table 14: each edition's value selects it.
        match App2Edition::from_application_identification(namespace_uri) {
            Some(App2Edition::V2013) => return Some(Box::new(App2_2013)),
            Some(App2Edition::V2016) => return Some(Box::new(App2_2016)),
            None => {}
        }
        // ST 2067-50:2018 §9.1 Table 15.
        if let Some(St2067_50Edition::V2018) =
            St2067_50Edition::from_application_identification(namespace_uri)
        {
            return Some(Box::new(App5_2018));
        }
        match namespace_uri {
            "http://www.smpte-ra.org/schemas/2067-2/2013" => Some(Box::new(CoreConstraints2013)),
            "http://www.smpte-ra.org/schemas/2067-2/2016" => Some(Box::new(CoreConstraints2016)),
            "http://www.smpte-ra.org/ns/2067-2/2020" => Some(Box::new(CoreConstraints2020)),
            // ST 2067-201 IAB Level 0 plug-in. Every published edition
            // (2019/2021/2026) reuses the 2019 namespace URI, so the URI
            // alone names no edition: the validator chooses it per CPL
            // ([`cpl_iab_edition`]) and announces an assumed one.
            iab::URI_2019 | iab::URI_2019_SCHEMAS => Some(Box::new(IabPerCpl)),
            // ST 2067-202 ISXD plug-in.
            isxd::URI_2022 => Some(Box::new(AppIsxdPlugin2023)),
            // ST 2067-203:2023 and ST 2067-204:2026-05 (namespace year /2022/).
            sadm::URI_2067_203_2022 => Some(Box::new(AppSadmPlugin2023)),
            sadm::URI_2067_204_2022 => Some(Box::new(AppAdmPlugin2026)),
            _ => None,
        }
    }
}

/// The App #2E validator of `edition`.
pub fn app2e_validator(edition: App2EEdition) -> Box<dyn ConstraintsValidator> {
    match edition {
        App2EEdition::V2014 => Box::new(App2E2014),
        App2EEdition::V2016 => Box::new(App2E2016),
        App2EEdition::V2020 => Box::new(App2E2020),
        App2EEdition::V2023 => Box::new(App2E2023),
        App2EEdition::V2026 => Box::new(App2E2026),
    }
}

/// Optional validator selection overrides for registry-driven dispatch.
///
/// This allows callers (e.g. CLI) to pin the validator namespace(s) used during
/// dispatch instead of relying solely on CPL-declared namespaces/app IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreSpecTarget {
    St2067_2_2013,
    St2067_2_2016,
    St2067_2_2020,
}

impl CoreSpecTarget {
    /// The edition this target selects.
    pub fn edition(&self) -> St2067_2Edition {
        match self {
            Self::St2067_2_2013 => St2067_2Edition::V2013,
            Self::St2067_2_2016 => St2067_2Edition::V2016,
            Self::St2067_2_2020 => St2067_2Edition::V2020,
        }
    }

    /// The target of `edition`.
    pub fn of(edition: St2067_2Edition) -> Self {
        match edition {
            St2067_2Edition::V2013 => Self::St2067_2_2013,
            St2067_2Edition::V2016 => Self::St2067_2_2016,
            St2067_2Edition::V2020 => Self::St2067_2_2020,
        }
    }

    /// The target whose Core Constraints namespace is `uri`.
    pub fn from_namespace_uri(uri: &str) -> Option<Self> {
        [
            Self::St2067_2_2013,
            Self::St2067_2_2016,
            Self::St2067_2_2020,
        ]
        .into_iter()
        .find(|t| t.namespace_uri() == uri)
    }

    pub fn namespace_uri(&self) -> &'static str {
        match self {
            Self::St2067_2_2013 => "http://www.smpte-ra.org/schemas/2067-2/2013",
            Self::St2067_2_2016 => "http://www.smpte-ra.org/schemas/2067-2/2016",
            Self::St2067_2_2020 => "http://www.smpte-ra.org/ns/2067-2/2020",
        }
    }
}

impl std::str::FromStr for CoreSpecTarget {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "v2013" => Ok(Self::St2067_2_2013),
            "v2016" => Ok(Self::St2067_2_2016),
            "v2020" => Ok(Self::St2067_2_2020),
            other => Err(format!(
                "Unsupported coreSpec '{}'. Use auto|v2013|v2016|v2020",
                other
            )),
        }
    }
}

/// An ST 2067-3 (Composition Playlist) edition to validate CPLs against.
/// ST 2067-3:2016 and :2020 share one namespace, so a CPL does not always
/// tell them apart (see [`cpl_edition`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CplSpecTarget {
    St2067_3_2013,
    St2067_3_2016,
    St2067_3_2020,
}

impl CplSpecTarget {
    /// The edition this target selects.
    pub fn edition(&self) -> St2067_3Edition {
        match self {
            Self::St2067_3_2013 => St2067_3Edition::V2013,
            Self::St2067_3_2016 => St2067_3Edition::V2016,
            Self::St2067_3_2020 => St2067_3Edition::V2020,
        }
    }
}

impl std::str::FromStr for CplSpecTarget {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "v2013" => Ok(Self::St2067_3_2013),
            "v2016" => Ok(Self::St2067_3_2016),
            "v2020" => Ok(Self::St2067_3_2020),
            other => Err(format!(
                "Unsupported cplSpec '{}'. Use auto|v2013|v2016|v2020",
                other
            )),
        }
    }
}

/// Parse a CPL spec string, handling `"auto"` as `None` (resolve per CPL).
pub fn parse_cpl_spec_target(s: &str) -> Result<Option<CplSpecTarget>, String> {
    match s {
        "auto" => Ok(None),
        other => Ok(Some(other.parse()?)),
    }
}

/// An ST 2067-201 (IAB Level 0 plug-in) edition to validate against. Every
/// edition uses the 2019 namespace, so a CPL does not tell them apart (see
/// [`cpl_iab_edition`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IabSpecTarget {
    St2067_201_2019,
    St2067_201_2021,
    St2067_201_2026,
}

impl IabSpecTarget {
    /// The edition this target selects.
    pub fn edition(&self) -> St2067_201Edition {
        match self {
            Self::St2067_201_2019 => St2067_201Edition::V2019,
            Self::St2067_201_2021 => St2067_201Edition::V2021,
            Self::St2067_201_2026 => St2067_201Edition::V2026,
        }
    }
}

impl std::str::FromStr for IabSpecTarget {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "v2019" => Ok(Self::St2067_201_2019),
            "v2021" => Ok(Self::St2067_201_2021),
            "v2026" => Ok(Self::St2067_201_2026),
            other => Err(format!(
                "Unsupported iabSpec '{}'. Use auto|v2019|v2021|v2026",
                other
            )),
        }
    }
}

/// Parse an IAB spec string, handling `"auto"` as `None` (resolve per CPL).
pub fn parse_iab_spec_target(s: &str) -> Result<Option<IabSpecTarget>, String> {
    match s {
        "auto" => Ok(None),
        other => Ok(Some(other.parse()?)),
    }
}

/// An ST 2067-21 (App #2E) edition to validate against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppSpecTarget {
    St2067_21_2014,
    St2067_21_2016,
    /// ST 2067-21:2020 including Amendment 1:2020.
    St2067_21_2020,
    St2067_21_2023,
    St2067_21_2026,
}

impl AppSpecTarget {
    /// The edition this target selects.
    pub fn edition(&self) -> App2EEdition {
        match self {
            Self::St2067_21_2014 => App2EEdition::V2014,
            Self::St2067_21_2016 => App2EEdition::V2016,
            Self::St2067_21_2020 => App2EEdition::V2020,
            Self::St2067_21_2023 => App2EEdition::V2023,
            Self::St2067_21_2026 => App2EEdition::V2026,
        }
    }

    /// The ApplicationIdentification value the edition defines.
    pub fn application_identification_uri(&self) -> &'static str {
        self.edition().application_identification_uri()
    }
}

impl std::str::FromStr for AppSpecTarget {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "v2014" => Ok(Self::St2067_21_2014),
            "v2016" => Ok(Self::St2067_21_2016),
            "v2020" => Ok(Self::St2067_21_2020),
            "v2023" => Ok(Self::St2067_21_2023),
            "v2026" => Ok(Self::St2067_21_2026),
            other => Err(format!(
                "Unsupported app2eSpec '{}'. Use auto|none|v2014|v2016|v2020|v2023|v2026",
                other
            )),
        }
    }
}

/// Parse a core spec string, handling `"auto"` as `None` (auto-detect).
pub fn parse_core_spec_target(s: &str) -> Result<Option<CoreSpecTarget>, String> {
    match s {
        "auto" => Ok(None),
        other => Ok(Some(other.parse()?)),
    }
}

/// Parse an app2e spec string, handling `"auto"` as `None` (auto-detect)
/// and `"none"` as an empty list (skip app validation).
pub fn parse_app_spec_targets(s: &str) -> Result<Option<Vec<AppSpecTarget>>, String> {
    match s {
        "auto" => Ok(None),
        "none" => Ok(Some(vec![])),
        other => Ok(Some(vec![other.parse()?])),
    }
}

#[derive(Debug, Clone, Default)]
pub struct ValidatorSelection {
    /// ST 2067-2 edition pin. It also pins the editions it cites: ST 2067-3
    /// ([`cpl_edition`]), ST 2067-201 ([`cpl_iab_edition`]) and ST 377-1/-4
    /// ([`mxf_editions`]), unless `cpl_spec` / `iab_spec` pin them.
    pub core_spec: Option<CoreSpecTarget>,

    /// ST 2067-3 edition for the CPL rules (wins over the one `core_spec`
    /// implies); `None` resolves it per CPL ([`cpl_edition`]).
    pub cpl_spec: Option<CplSpecTarget>,

    /// ST 2067-201 edition for the IAB plug-in rules (wins over the one
    /// `core_spec` implies); `None` resolves it per CPL ([`cpl_iab_edition`]).
    pub iab_spec: Option<IabSpecTarget>,

    /// Preferred typed app profile selection.
    ///
    /// When set, these app specs are used instead of CPL `ApplicationIdentification`.
    pub app_specs: Option<Vec<AppSpecTarget>>,

    /// The ST 2067-2 edition pin as a Core Constraints namespace URI: the
    /// same full pin as `core_spec` (package, CPLs, MXF, IAB), which wins
    /// when both are set. A URI that is no Core Constraints namespace pins
    /// nothing.
    ///
    /// Example: `http://www.smpte-ra.org/schemas/2067-2/2016`
    ///
    /// Prefer `core_spec` for strongly typed selection.
    pub core_namespace_uri: Option<String>,

    /// Override for ApplicationIdentification namespace URIs.
    ///
    /// When set, these URIs are used instead of CPL `ApplicationIdentification`
    /// (application profiles and plug-ins). A Core Constraints namespace URI
    /// here is not applied (no validator, no pin, no evidence) and is
    /// reported as `IMFERNO:Package/PinNotApplied`: pin the ST 2067-2 edition
    /// with `core_spec` or `core_namespace_uri`.
    /// Prefer `app_specs` for strongly typed selection.
    pub application_identification_uris: Option<Vec<String>>,
}

impl ValidatorSelection {
    /// The editions pinned: [`Self::core_pin`], `cpl_spec` and `iab_spec`.
    pub fn pins(&self) -> Pins {
        Pins {
            core: self.core_pin(),
            cpl: self.cpl_spec.map(|t| t.edition()),
            iab: self.iab_spec.map(|t| t.edition()),
        }
    }

    /// The ST 2067-2 edition pinned by the caller and the option that set
    /// it: `core_spec`, else `core_namespace_uri` when it is a Core
    /// Constraints namespace.
    pub fn core_pin(&self) -> Option<CorePin> {
        self.core_spec
            .map(|t| CorePin::spec(t.edition()))
            .or_else(|| {
                self.core_namespace_uri
                    .as_deref()
                    .and_then(CoreSpecTarget::from_namespace_uri)
                    .map(|t| CorePin {
                        edition: t.edition(),
                        option: PinOption::CoreNamespaceUri,
                    })
            })
    }

    /// `IMFERNO:Package/PinNotApplied` messages for the pins that could not
    /// be applied: a `core_namespace_uri` that is no Core Constraints
    /// namespace, or one that disagrees with `core_spec` (which wins); a Core
    /// Constraints URI in `application_identification_uris`.
    pub fn pins_not_applied(&self) -> Vec<String> {
        use crate::diagnostics::Edition;
        let uri = self.core_namespace_uri.as_deref().unwrap_or_default();
        match (
            self.core_namespace_uri
                .as_deref()
                .map(CoreSpecTarget::from_namespace_uri),
            self.core_spec,
        ) {
            (None, _) => Vec::new(),
            (Some(None), None) => vec![format!(
                "The core_namespace_uri option was ignored: it is not a Core Constraints \
                 namespace. URI `{uri}`; the ST 2067-2 edition was taken from the documents."
            )],
            (Some(None), Some(spec)) => vec![format!(
                "The core_namespace_uri option was ignored: it is not a Core Constraints \
                 namespace. URI `{uri}`; ST 2067-2:{} from coreSpec / --core-spec was applied.",
                spec.edition().label()
            )],
            (Some(Some(t)), Some(spec)) if t != spec => vec![format!(
                "The core_namespace_uri and coreSpec options disagree; coreSpec wins. \
                 core_namespace_uri `{uri}` means ST 2067-2:{}, coreSpec / --core-spec \
                 ST 2067-2:{}; ST 2067-2:{} was applied.",
                t.edition().label(),
                spec.edition().label(),
                spec.edition().label()
            )],
            _ => Vec::new(),
        }
        .into_iter()
        .chain(
            self.application_identification_uris
                .iter()
                .flatten()
                .filter(|u| CoreSpecTarget::from_namespace_uri(u).is_some())
                .map(|u| {
                    format!(
                        "A Core Constraints namespace in application_identification_uris was \
                         ignored: it names no application. `{u}` selects no checks and no \
                         edition there. Pin the \
                         ST 2067-2 edition with coreSpec / --core-spec or core_namespace_uri \
                         instead."
                    )
                }),
        )
        .collect()
    }
}

/// Registry that applies caller-provided selection overrides, then resolves
/// resulting URIs via built-in validator mappings.
pub struct ConfigurableValidatorRegistry {
    selection: ValidatorSelection,
}

impl ConfigurableValidatorRegistry {
    pub fn new(selection: ValidatorSelection) -> Self {
        Self { selection }
    }
}

impl ValidatorRegistry for ConfigurableValidatorRegistry {
    fn resolve_namespace(&self, namespace_uri: &str) -> Option<Box<dyn ConstraintsValidator>> {
        BuiltinValidatorRegistry.resolve_namespace(namespace_uri)
    }

    fn resolve_for_cpl(&self, cpl: &CompositionPlaylist) -> Vec<Box<dyn ConstraintsValidator>> {
        let mut validators: Vec<Box<dyn ConstraintsValidator>> = Vec::new();

        let pins = self.selection.pins();
        let core_pin = pins.core;
        // Pins that could not be applied: reported with the CPL when it is
        // validated on its own (package validation reports them once for
        // the package instead and drops these).
        let pin_notices: Vec<Notice> = self
            .selection
            .pins_not_applied()
            .into_iter()
            .map(|m| (&imferno::PinNotApplied, m))
            .collect();
        if !pin_notices.is_empty() {
            validators.push(Box::new(CplNotices(pin_notices)));
        }
        let Some(cpl_choice) = selected_cpl_edition(cpl, &self.selection) else {
            validators.push(Box::new(NotImfCpl { core_pin }));
            return validators;
        };
        let mut notices = Vec::new();
        notices.extend(notices_of(&cpl_choice));
        let cpl_ed = cpl_choice.edition;
        let core_of = |edition| -> Box<dyn ConstraintsValidator> {
            Box::new(CoreConstraints {
                edition,
                cpl: Some(cpl_ed),
            })
        };
        // The ST 2067-2 edition: a coreSpec pin, else the one a cplSpec or
        // iabSpec pin cites, else the CPL's own.
        let core = cpl_core_edition_with(cpl, &pins).map(|core| {
            notices.splice(0..0, notices_of(&core));
            core_of(core.edition)
        });

        if let Some(v) = core {
            // The ST 2067-3 rules run inside the Core Constraints validator.
            validators.push(EditionNotices::wrap(v, notices));
        }

        if let Some(ref app_specs) = self.selection.app_specs {
            for spec in app_specs {
                if let Some(v) = self.resolve_namespace(spec.application_identification_uri()) {
                    validators.push(v);
                }
            }
        } else if let Some(ref app_uris) = self.selection.application_identification_uris {
            // A Core Constraints URI here adds no second Core Constraints
            // validator (see push_application_validators); pin the core
            // edition with `core_spec` / `core_namespace_uri` instead.
            for uri in app_uris
                .iter()
                .filter(|u| CoreSpecTarget::from_namespace_uri(u).is_none())
            {
                if let Some(v) = resolve_in_cpl(cpl, uri, pins, |u| self.resolve_namespace(u)) {
                    validators.push(v);
                }
            }
        }
        if self.selection.app_specs.is_none()
            && self.selection.application_identification_uris.is_none()
        {
            // Auto mode — no caller-pinned app selection: resolve from the
            // CPL's declared ApplicationIdentification.
            push_application_validators(
                cpl,
                |uri| resolve_in_cpl(cpl, uri, pins, |u| self.resolve_namespace(u)),
                &mut validators,
            );
        }
        // Plug-ins signalled by their Sequences (IAB, ISXD) run whatever the
        // application-profile selection: an app pin (or `none`) replaces the
        // application-profile validators only, never the plug-ins' rules.
        push_sequence_presence_plugins(cpl, pins, &mut validators);

        validators
    }
}

/// Look up a single validator by namespace URI.
///
/// Returns `None` for unrecognized namespaces.
pub fn get_validator(namespace_uri: &str) -> Option<Box<dyn ConstraintsValidator>> {
    BuiltinValidatorRegistry.resolve_namespace(namespace_uri)
}

/// Collect all applicable validators for a CPL.
///
/// Collects namespace URIs from:
/// 1. CPL root namespace → maps to core constraints version
/// 2. ApplicationIdentification → maps to application profile
pub fn get_validators_for_cpl(cpl: &CompositionPlaylist) -> Vec<Box<dyn ConstraintsValidator>> {
    BuiltinValidatorRegistry.resolve_for_cpl(cpl)
}

/// Run all applicable validators on a CPL and collect issues.
///
/// This is the main entry point for validation.
pub fn validate_cpl(cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
    validate_cpl_with_builtin_registry(cpl)
}

/// Run all applicable built-in validators on a CPL and collect issues.
pub fn validate_cpl_with_builtin_registry(cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
    run_validators(&get_validators_for_cpl(cpl), cpl)
}

/// Run all applicable validators from a provided registry on a CPL.
///
/// This is designed to plug directly into the package validator's
/// `validate_package_structure_with_cpl_validator` seam.
pub fn validate_cpl_with_registry(
    cpl: &CompositionPlaylist,
    registry: &dyn ValidatorRegistry,
) -> Vec<ValidationIssue> {
    run_validators(&registry.resolve_for_cpl(cpl), cpl)
}

// ═════════════════════════════════════════════════════════════════════════════
// Colorimetry — ST 2067-21 colorimetry systems (2020/2023 §5.3 Table 4)
// ═════════════════════════════════════════════════════════════════════════════

/// Named colorimetry systems per ST 2067-21:2023 Table 3.
///
/// Each system is a normative combination of ColorPrimaries, TransferCharacteristic,
/// and CodingEquations. The validator identifies a color system from the descriptor's
/// UL values, then checks it against the allowed set for the image characteristic row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorSystem {
    /// COLOR.1: BT.601-625 primaries, BT.709 TC, BT.601 CE (SD PAL)
    Color1,
    /// COLOR.2: BT.601-525 primaries, BT.709 TC, BT.601 CE (SD NTSC)
    Color2,
    /// COLOR.3: BT.709 primaries, BT.709 TC, BT.709 CE (HD SDR)
    Color3,
    /// COLOR.4: BT.709 primaries, xvYCC 709 TC, BT.709 CE (extended gamut)
    Color4,
    /// COLOR.5: BT.2020 primaries, BT.2020 TC, BT.2020 NCL CE (UHD SDR)
    Color5,
    /// COLOR.6: P3 D65 primaries, PQ TC, None/RGB (HDR RGB)
    Color6,
    /// COLOR.7: BT.2020 primaries, PQ TC, BT.2020 NCL CE (HDR10)
    Color7,
    /// COLOR.8: BT.2020 primaries, HLG TC, BT.2020 NCL CE (HLG)
    Color8,
}

impl ColorSystem {
    /// Resolve a colorimetry system from its component ULs.
    ///
    /// Returns `None` if the combination does not match any defined Color System.
    /// For COLOR.6 (RGB), `coding_eq` should be `None`.
    pub fn from_components(
        primaries: &ColorPrimaries,
        transfer: &TransferCharacteristic,
        coding_eq: Option<&CodingEquations>,
    ) -> Option<Self> {
        // Match CDCI (Y'C'BC'R) descriptors — CodingEquations is present.
        // Match RGBA (R'G'B') descriptors — CodingEquations is None.
        // For RGB content, the color system is determined by ColorPrimaries + TransferCharacteristic only.
        match (primaries, transfer, coding_eq) {
            // CDCI matches (explicit CodingEquations)
            (
                ColorPrimaries::Bt601_625,
                TransferCharacteristic::Bt709,
                Some(CodingEquations::Bt601),
            ) => Some(Self::Color1),
            (
                ColorPrimaries::Bt601_525,
                TransferCharacteristic::Bt709,
                Some(CodingEquations::Bt601),
            ) => Some(Self::Color2),
            (
                ColorPrimaries::Bt709,
                TransferCharacteristic::Bt709,
                Some(CodingEquations::Bt709),
            ) => Some(Self::Color3),
            (
                ColorPrimaries::Bt709,
                TransferCharacteristic::XvYcc709,
                Some(CodingEquations::Bt709),
            ) => Some(Self::Color4),
            (
                ColorPrimaries::Bt2020,
                TransferCharacteristic::Bt2020,
                Some(CodingEquations::Bt2020Ncl),
            ) => Some(Self::Color5),
            (
                ColorPrimaries::Bt2020,
                TransferCharacteristic::PqSt2084,
                Some(CodingEquations::Bt2020Ncl),
            ) => Some(Self::Color7),
            (
                ColorPrimaries::Bt2020,
                TransferCharacteristic::Hlg,
                Some(CodingEquations::Bt2020Ncl),
            ) => Some(Self::Color8),
            // RGB matches (CodingEquations not applicable for R'G'B' content)
            (ColorPrimaries::Bt601_625, TransferCharacteristic::Bt709, None) => Some(Self::Color1),
            (ColorPrimaries::Bt601_525, TransferCharacteristic::Bt709, None) => Some(Self::Color2),
            (ColorPrimaries::Bt709, TransferCharacteristic::Bt709, None) => Some(Self::Color3),
            (ColorPrimaries::Bt709, TransferCharacteristic::XvYcc709, None) => Some(Self::Color4),
            (ColorPrimaries::Bt2020, TransferCharacteristic::Bt2020, None) => Some(Self::Color5),
            (ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084, None) => Some(Self::Color6),
            (ColorPrimaries::Bt2020, TransferCharacteristic::PqSt2084, None) => Some(Self::Color7),
            (ColorPrimaries::Bt2020, TransferCharacteristic::Hlg, None) => Some(Self::Color8),
            _ => None,
        }
    }

    /// The system's designator, e.g. `"COLOR.3"`.
    pub fn designator(&self) -> &'static str {
        match self {
            Self::Color1 => "COLOR.1",
            Self::Color2 => "COLOR.2",
            Self::Color3 => "COLOR.3",
            Self::Color4 => "COLOR.4",
            Self::Color5 => "COLOR.5",
            Self::Color6 => "COLOR.6",
            Self::Color7 => "COLOR.7",
            Self::Color8 => "COLOR.8",
        }
    }

    /// Returns `true` for HDR color systems (PQ or HLG based).
    pub fn is_hdr(&self) -> bool {
        matches!(self, Self::Color6 | Self::Color7 | Self::Color8)
    }

    /// Returns `true` for PQ-based systems that require MaxCLL/MaxFALL.
    /// Per ST 2067-21:2023 section 8.3.3.
    pub fn requires_hdr_metadata(&self) -> bool {
        matches!(self, Self::Color6 | Self::Color7)
    }
}

impl std::fmt::Display for ColorSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Color1 => write!(f, "COLOR.1 (BT.601-625 / BT.709 / BT.601)"),
            Self::Color2 => write!(f, "COLOR.2 (BT.601-525 / BT.709 / BT.601)"),
            Self::Color3 => write!(f, "COLOR.3 (BT.709 / BT.709 / BT.709)"),
            Self::Color4 => write!(f, "COLOR.4 (BT.709 / xvYCC 709 / BT.709)"),
            Self::Color5 => write!(f, "COLOR.5 (BT.2020 / BT.2020 / BT.2020 NCL)"),
            Self::Color6 => write!(f, "COLOR.6 (P3 D65 / PQ / RGB)"),
            Self::Color7 => write!(f, "COLOR.7 (BT.2020 / PQ / BT.2020 NCL)"),
            Self::Color8 => write!(f, "COLOR.8 (BT.2020 / HLG / BT.2020 NCL)"),
        }
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// Core Constraints — ST 2067-2
//
// Shared validation logic used by all core constraints versions.
// ST 2067-2 core constraints — shared abstract base for 2013/2016/2020 editions.
// ═════════════════════════════════════════════════════════════════════════════

// xs:dateTime, TimecodeType pattern, and TotalRunningTime regex helpers were
// gutted along with their XSD-overlap emission sites — see the runtime-XSD
// architecture spike (uppsala-based) for the replacement path.

// An empty ResourceList violates the ST 2067-3 schema (Resource has
// minOccurs 1). The runtime XSD layer does not catch it — sequences sit in
// an `xs:any ##other lax` slot — so cpl::validate reports it
// (ST2067-3/ResourceListEmpty).

/// ST 2067-2 §6.3.1: exactly one Main Image Virtual Track; §6.3.2 (2013,
/// 2016): one or more Audio Virtual Tracks (2020: zero or more).
fn validate_required_virtual_tracks(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let loc = Location::new().with_cpl(cpl.id);
    let segments = &cpl.segment_list.segments;
    let image: HashSet<String> = segments
        .iter()
        .flat_map(|s| s.sequence_list.main_image_sequences.iter())
        .map(|s| s.track_id.to_string())
        .collect();
    if image.len() != 1 {
        // More than one: the first Main Image Sequence of a second track.
        let first_track = segments
            .iter()
            .flat_map(|s| s.sequence_list.main_image_sequences.first())
            .map(|s| s.track_id)
            .next();
        let second = segments.iter().enumerate().find_map(|(i, s)| {
            s.sequence_list
                .main_image_sequences
                .iter()
                .find(|q| Some(q.track_id) != first_track)
                .map(|q| (i, q.id))
        });
        let location = match second {
            Some((seg, id)) => Location::cpl_element(
                cpl.id,
                format!("SegmentList/Segment[{}]/SequenceList/*[Id={id}]", seg + 1),
            ),
            None => loc.clone(),
        };
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::MainImageVirtualTrackCount,
                spec_ed,
                format!(
                    "The composition has {} Main Image Virtual Tracks instead of exactly one.",
                    image.len()
                ),
            )
            .with_location(location),
        );
    }
    let audio_absent = segments
        .iter()
        .all(|s| s.sequence_list.main_audio_sequences.is_empty());
    if audio_absent && st2067_2::AudioVirtualTrackMissing.in_edition(spec_ed) {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::AudioVirtualTrackMissing,
                spec_ed,
                "The composition has no audio Virtual Track; at least one is required.",
            )
            .with_location(loc),
        );
    }
}

/// ST 2067-2 §6.1 (2013, 2016, 2020): "The ExtensionProperties element of
/// the Composition Playlist instance shall include a single instance of the
/// ApplicationIdentification element specified in Table 10." Counted in the
/// source XML; a CPL without source XML (built in code or read from JSON)
/// counts its parsed element. The `IMFERNO:Package/ApplicationProfileNotValidated`
/// notice (decision B11) is separate: it says which profile was not checked.
fn validate_application_identification_count(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let count = match &cpl.source_xml {
        Some(xml) => crate::cpl::count_application_identification(xml),
        None => usize::from(
            cpl.extension_properties
                .as_ref()
                .is_some_and(|e| e.application_identification.is_some()),
        ),
    };
    let loc = Location::cpl_element(cpl.id, "ExtensionProperties");
    match count {
        1 => {}
        0 => issues.push(
            ValidationIssue::from_rule(
                &st2067_2::ApplicationIdentificationMissing,
                spec_ed,
                "The CPL has no ApplicationIdentification; exactly one is required.",
            )
            .with_detail(if cpl.extension_properties.is_none() {
                "The CPL has no ExtensionProperties element."
            } else {
                "ExtensionProperties has no ApplicationIdentification element."
            })
            .with_location(loc),
        ),
        n => issues.push(
            ValidationIssue::from_rule(
                &st2067_2::ApplicationIdentificationDuplicate,
                spec_ed,
                format!("The CPL has {n} ApplicationIdentification elements instead of one."),
            )
            .with_location(Location::cpl_element(
                cpl.id,
                "ExtensionProperties/ApplicationIdentification[2]",
            )),
        ),
    }
}

/// `ST2067-2/ApplicationCplMismatch`, a Warning (an interpretation, see the
/// catalogue): once per listed Application whose ST 2067-2 edition cites
/// another ST 2067-3 edition than the CPL's namespace. The CPL's editions
/// (`core`, `cpl_ed`) are those its own contents name; the detail says so.
fn application_cpl_mismatch(
    cpl: &CompositionPlaylist,
    core: St2067_2Edition,
    cpl_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    use crate::diagnostics::Edition;
    let format = match cpl.namespace {
        crate::cpl::CplNamespace::Smpte2067_3_2013 => "2013",
        _ => "2016",
    };
    for app in applications_outside_namespace(cpl) {
        let expects = app.core.label();
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::ApplicationCplMismatch,
                core,
                format!(
                    "This CPL claims {} but uses the {format} CPL format; {} expects the \
                     {expects} format.",
                    app.short, app.short
                ),
            )
            .with_suggestion(format!(
                "Check that the CPL conforms to {}: write it in the {expects} CPL format, or \
                 list only the Applications it conforms to.",
                app.short
            ))
            .with_detail(format!(
                "Its ApplicationIdentification lists {}, which applies ST 2067-2:{expects}, which \
                 cites ST 2067-3:{expects}; its namespace `{}` is not that of ST 2067-3:{expects}. \
                 No edition of ST 2067-2 says the CPL shall be an instance of the ST 2067-3 \
                 edition it cites, so this is an interpretation and reported as a Warning. The \
                 CPL was checked against ST 2067-2:{} and ST 2067-3:{}, the editions its own \
                 contents name.",
                app.spec,
                cpl.namespace,
                core.label(),
                cpl_ed.label(),
            ))
            .with_location(Location::new().with_cpl(cpl.id)),
        );
    }
}

/// Shared core structure checks applied by all spec versions.
fn validate_core_structure(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    cpl_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    // Runtime XSD pre-pass: run the schema-level validator before the
    // semantic checks so structural diagnostics fire first (later
    // checks may have been induced by them). No-op only when
    // source_xml is None (e.g., the CPL was constructed manually in
    // tests rather than parsed from XML).
    issues.extend(crate::xsd::validate_parsed_cpl_as(cpl, Some(cpl_ed)));

    // ───────────────────────────────────────────────────────────────────────────
    // XSD-overlap structural checks (ContentTitle, TotalRunningTime,
    // SegmentList, Segment-has-sequences, EditRate, IssueDate,
    // CompositionTimecode completeness and formats, LocaleList, ResourceList)
    // are reported by the runtime XSD layer (the named schema rules). They are ST 2067-3 schema
    // constraints; their never-emitted ST 2067-2 rules were removed in C1.
    // ───────────────────────────────────────────────────────────────────────────

    // TimecodeRate is the timecode's own rate (ST 2067-3 §6.2.1.2) and may
    // differ from the Composition EditRate (§8), so it is not compared.

    // ST 2067-3 constraints (see cpl::validate for the clauses)
    issues.extend(crate::cpl::validate::validate_cpl_for(cpl, cpl_ed));

    // ApplicationIdentification: a single instance (ST 2067-2 §6.1)
    validate_application_identification_count(cpl, spec_ed, issues);

    // Main Image / Audio Virtual Track presence (ST 2067-2 §6.3)
    validate_required_virtual_tracks(cpl, spec_ed, issues);

    // UUID uniqueness
    validate_uuid_uniqueness(cpl, cpl_ed, issues);

    // Resource constraints (duration, timing)
    validate_resource_constraints(cpl, cpl_ed, issues);

    // Virtual track continuity across segments
    validate_virtual_track_continuity(cpl, cpl_ed, issues);

    // Virtual track edit rate consistency
    validate_virtual_track_edit_rates(cpl, spec_ed, issues);

    // Edit rates against the essence and the Composition Edit Rate
    // (§6.3.1, §6.3.2, §6.4, §5.3.5 Table 6)
    validate_essence_edit_rates(cpl, spec_ed, issues);

    // ContentVersion (2013/2016 §6.7) and UUID versions (§4.2)
    validate_content_version_present(cpl, spec_ed, issues);
    validate_cpl_uuid_versions(cpl, spec_ed, issues);
    validate_cpl_uuid_form(cpl, spec_ed, issues);

    // Sequences, Resources and descriptor items (ST 2067-2 §5.3.4.1, §5.3.5,
    // §6.3.3, §6.3.5, §6.3.6, §6.6, stereoscopic Resource annex)
    core_cpl::validate(cpl, spec_ed, issues);

    // Audio MCA label validation
    validate_audio_mca_labels(cpl, spec_ed, issues);

    // Timed text descriptor constraints (ST 2067-2 §5.4.2, §5.4.4)
    validate_timed_text_extended(cpl, spec_ed, issues);

    // Segment track duration consistency
    validate_segment_track_durations(cpl, cpl_ed, issues);

    // Digital Signature (ST 2067-2 §6.9, ST 2067-3 §6.1.17, §6.1.18)
    issues.extend(crate::cpl::signature::issues(cpl, spec_ed, cpl_ed));

    // ST 2067-3 §6.1.10.1: Every EssenceDescriptor must be referenced by at least one Resource.
    // Applies to all spec versions (no-op when EDL is absent).
    validate_dangling_essence_descriptors(cpl, cpl_ed, issues);

    // Asset Identification: CPL Id vs the AssetMap asset Id it was loaded under.
    validate_cpl_id_matches_assetmap(cpl, spec_ed, issues);

    // SequenceList children that are not of SequenceType, and a SequenceList
    // that could not be read to its end, are reported, not dropped.
    report_unreadable_extension_sequences(cpl, cpl_ed, issues);

    // Content imferno does not validate is said so (review H8).
    report_extension_sequences_not_validated(cpl, issues);
}

/// `ST2067-3/ExtensionSequenceNotSequenceType` (§6.9.3): one Error per
/// SequenceList child imferno does not model that could not be read as
/// SequenceType; `IMFERNO:Cpl/SequenceListUnreadable` when the source XML
/// could not be read to its end while they were collected.
fn report_unreadable_extension_sequences(
    cpl: &CompositionPlaylist,
    cpl_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    // Positions of the XSD pre-pass's errors (run first, same `issues`).
    let xsd_errors = xsd_error_offsets(cpl, issues);
    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        for seq in &segment.sequence_list.unreadable_extension_sequences {
            // Of SequenceType, only not readable into imferno's model: no
            // requirement is violated; ExtensionSequenceNotValidated says
            // it went unchecked.
            let Some(problem) = &seq.not_sequence_type else {
                continue;
            };
            // A known Extension Sequence whose schema is vendored: the XSD
            // pass validated its content and already reports what is wrong
            // inside it. One report per cause.
            if any_offset_in(&xsd_errors, &seq.span) {
                continue;
            }
            let ns = match &seq.namespace {
                Some(ns) => format!("namespace {ns}"),
                None => "no namespace".to_string(),
            };
            let refs = seq.source_encodings.len() + seq.track_file_ids.len();
            let unrecovered = match seq.unrecovered_references {
                0 => String::new(),
                n => format!("; {n} SourceEncoding/TrackFileId value(s) are not UUIDs"),
            };
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_3::ExtensionSequenceNotSequenceType,
                    cpl_ed,
                    format!(
                        "Sequence '{}' is not built like a CPL Sequence, as every Sequence \
                         must be.",
                        seq.name
                    ),
                )
                .with_detail(format!(
                    "{} ({ns}): {problem} (in the CPL namespace). Each element in SequenceList \
                     shall be derived from SequenceType. {refs} SourceEncoding/TrackFileId \
                     reference(s) were recovered from it; they only keep the referenced \
                     EssenceDescriptors and Track Files from being reported as \
                     unreferenced{unrecovered}.",
                    seq.name
                ))
                .with_location(Location::new().with_cpl(cpl.id).with_segment(seg_idx)),
            );
        }
    }
    if let Some(err) = &cpl.extension_sequence_scan_error {
        issues.push(
            ValidationIssue::from_rule(
                &imferno::SequenceListUnreadable,
                ImfernoEdition::Current,
                "Skipped some Sequences of this CPL: its XML is not well-formed.",
            )
            .with_detail(format!(
                "{err}. Extension Sequences after that point and their references are unknown, \
                 so unreferenced EssenceDescriptors were not checked."
            ))
            .with_location(Location::new().with_cpl(cpl.id)),
        );
    }
}

/// Byte offsets in the CPL source XML of the XSD pre-pass's Error findings
/// (their detail ends in "(at line L, column C)", 1-based; uppsala's
/// columns count bytes), sorted.
fn xsd_error_offsets(cpl: &CompositionPlaylist, issues: &[ValidationIssue]) -> Vec<usize> {
    use std::sync::LazyLock;
    static AT: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\(at line (\d+), column (\d+)\)$").unwrap());
    let Some(xml) = &cpl.source_xml else {
        return Vec::new();
    };
    let lines = crate::xsd::LineIndex::new(xml);
    let mut offsets: Vec<usize> = issues
        .iter()
        .filter(|i| {
            i.source == crate::diagnostics::IssueSource::XsdLayer
                && matches!(
                    i.severity,
                    crate::Severity::Error | crate::Severity::Critical
                )
        })
        .filter_map(|i| {
            let c = AT.captures(i.detail.as_deref()?)?;
            lines.offset(c[1].parse().ok()?, c[2].parse().ok()?)
        })
        .collect();
    offsets.sort_unstable();
    offsets
}

/// Whether a sorted offset falls in `span`, in O(log n).
fn any_offset_in(sorted: &[usize], span: &std::ops::Range<usize>) -> bool {
    let i = sorted.partition_point(|&at| at < span.start);
    sorted.get(i).is_some_and(|&at| at < span.end)
}

/// The specification behind a known Extension Sequence namespace, for the
/// notice text.
fn extension_namespace_spec(namespace: &str) -> Option<&'static str> {
    [
        (
            "http://www.smpte-ra.org/ns/2067-203/",
            "ST 2067-203 MGA S-ADM",
        ),
        ("http://www.smpte-ra.org/ns/2067-204/", "ST 2067-204 ADM"),
        ("http://www.smpte-ra.org/schemas/2067-2/", "ST 2067-2"),
        ("http://www.smpte-ra.org/ns/2067-2/", "ST 2067-2"),
    ]
    .into_iter()
    .find(|(prefix, _)| namespace.starts_with(prefix))
    .map(|(_, spec)| spec)
}

/// `IMFERNO:Cpl/ExtensionSequenceNotValidated`: one Warning per Extension
/// Sequence kind (element name and namespace) in the CPL. Their references
/// are counted (§6.1.10.1), but nothing about their essence or the
/// specification that defines them is checked, so the report must not read
/// as fully validated (the rule clears `is_fully_validated`).
fn report_extension_sequences_not_validated(
    cpl: &CompositionPlaylist,
    issues: &mut Vec<ValidationIssue>,
) {
    /// ((namespace, name), count, first segment), in first-seen order.
    type Kind<'a> = ((Option<&'a str>, &'a str), usize, usize);
    let mut kinds: Vec<Kind> = Vec::new();
    let mut index: HashMap<(Option<&str>, &str), usize> = HashMap::new();
    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        let sl = &segment.sequence_list;
        // Those that could not be read as SequenceType were not validated
        // either (they are also reported as ExtensionSequenceNotSequenceType).
        let keys = sl
            .extension_sequences
            .iter()
            .map(|s| (s.namespace.as_deref(), s.name.as_str()))
            .chain(
                sl.unreadable_extension_sequences
                    .iter()
                    .map(|s| (s.namespace.as_deref(), s.name.as_str())),
            );
        for key in keys {
            match index.get(&key) {
                Some(&i) => kinds[i].1 += 1,
                None => {
                    index.insert(key, kinds.len());
                    kinds.push((key, 1, seg_idx));
                }
            }
        }
    }
    for ((namespace, name), count, first_segment) in kinds {
        let ns = match namespace {
            Some(ns) => format!("namespace {ns}"),
            None => "no namespace".to_string(),
        };
        let kind = extension_kind_label(namespace, name, count);
        let sequences = if count == 1 { "Sequence" } else { "Sequences" };
        // A ForcedNarrativeSequence outside the 2020 namespace: ST 2067-2
        // declares the element from 2020 on only, so it is not Forced
        // Narrative (cpl::is_modelled_forced_narrative).
        let (summary, why) = if name == "ForcedNarrativeSequence" {
            (
                "Skipped a ForcedNarrativeSequence in this CPL: only ST 2067-2:2020 has this \
                 element, and this one is in another namespace."
                    .to_string(),
                format!(
                    " ForcedNarrativeSequence is in Table 14 of ST 2067-2:2020 only, in the \
                     namespace {}; the earlier editions declare no such element, so it was not \
                     read as Forced Narrative.",
                    crate::cpl::ST2067_2_2020_NS
                ),
            )
        } else {
            (
                format!("Skipped the {kind} in this CPL: imferno cannot check this kind yet."),
                String::new(),
            )
        };
        issues.push(
            ValidationIssue::from_rule(
                &imferno::ExtensionSequenceNotValidated,
                ImfernoEdition::Current,
                summary,
            )
            .with_detail(format!(
                "{count} {name} {sequences} ({ns}): their references to EssenceDescriptors and \
                 Track Files are counted, but their essence, their Track Files and the rules of \
                 the specification that defines them were not checked.{why}"
            ))
            .with_location(
                Location::new()
                    .with_cpl(cpl.id)
                    .with_segment(first_segment)
                    .with_path(extension_kind_path(namespace, name)),
            ),
        );
    }
}

/// Asset Identification (ST 2067-2:2013 §7.2 Table 18; 2016 and 2020 §7.3.1
/// Table 19): a CPL asset is identified by the Id element of the
/// CompositionPlaylist, and ST 429-9 maps those asset Ids to files. When the
/// AssetMap asset that locates the CPL file carries another Id, every lookup
/// by Id resolves to the wrong composition. Runs only for CPLs loaded
/// through a package (`assetmap_asset_id` set); the code carries the clause
/// of the edition being validated against.
fn validate_cpl_id_matches_assetmap(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(asset_id) = cpl.assetmap_asset_id else {
        return;
    };
    if asset_id != cpl.id {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::CplIdAssetMapMismatch,
                spec_ed,
                "The Asset Map Id of this CPL is not the CPL's own Id.",
            )
            .with_detail(format!("Asset Map Id {asset_id}; CPL Id {}", cpl.id))
            .with_location(Location::cpl_element(cpl.id, "Id"))
            .with_context("asset_id", asset_id.to_string()),
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// UUID uniqueness validation
// ─────────────────────────────────────────────────────────────────────────────

/// `urn:uuid:ABC…` (any case) → `abc…`.
fn normalise_uuid(s: &str) -> String {
    s.trim()
        .to_ascii_lowercase()
        .trim_start_matches("urn:uuid:")
        .to_string()
}

/// The distinct canonical forms of the `Resource` elements of a CPL's
/// source XML, by Resource Id. The canonical form names elements and
/// attributes by namespace URI and local name, drops namespace
/// declarations, sorts attributes, and keeps the text (character data,
/// CDATA, character and predefined entity references, resolved) trimmed per
/// run, so whitespace, prefixes and escaping do not matter. Values are
/// compared lexically (`01` is not `1`) and QName-valued attributes such as
/// `xsi:type` are not resolved. `None` when the XML cannot be read.
fn raw_resource_forms(xml: &str) -> Option<HashMap<String, HashSet<String>>> {
    let mut out: HashMap<String, HashSet<String>> = HashMap::new();
    for (id, form, _) in raw_element_forms(xml, |_, local| local == "Resource")? {
        out.entry(id).or_default().insert(form);
    }
    Some(out)
}

/// The (normalised Id, canonical form, parent) of every element of `xml`
/// that `select(parent local name, local name)` picks, in document order
/// (an element inside a picked one is not picked); `parent` numbers the
/// parent elements in document order, so elements with one parent share
/// it. The canonical form is the one [`raw_resource_forms`] describes.
/// `None` when the XML cannot be read.
fn raw_element_forms(
    xml: &str,
    select: impl Fn(&str, &str) -> bool,
) -> Option<Vec<(String, String, usize)>> {
    use quick_xml::events::Event;
    use quick_xml::name::ResolveResult;

    fn uri(r: &ResolveResult<'_>) -> String {
        match r {
            ResolveResult::Bound(n) => n.as_ref().to_string(),
            _ => String::new(),
        }
    }

    struct Open {
        parent: usize,
        depth: usize,
        form: String,
        id: String,
        in_id: bool,
        text: String,
    }
    impl Open {
        fn flush(&mut self) {
            let t = self.text.trim();
            if !t.is_empty() {
                if self.in_id {
                    // A UUID (RFC 4122 compares hex digits case-insensitively).
                    self.id.push_str(t);
                    self.form.push_str(&normalise_uuid(t));
                } else {
                    self.form.push_str(t);
                }
            }
            self.text.clear();
        }
    }

    let mut reader = quick_xml::NsReader::from_str(xml);
    let mut out: Vec<(String, String, usize)> = Vec::new();
    let mut cur: Option<Open> = None;
    let mut depth = 0usize;
    // Local names and numbers of the open elements outside a picked one.
    let mut open: Vec<(String, usize)> = Vec::new();
    let mut opened = 0usize;
    loop {
        let (ns, event) = reader.read_resolved_event().ok()?;
        let ns = uri(&ns);
        let is_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let local = e.local_name().as_ref().to_string();
                let mut attrs: Vec<String> = e
                    .attributes()
                    .flatten()
                    .filter(|a| {
                        let k = a.key.as_ref();
                        k != "xmlns" && !k.starts_with("xmlns:")
                    })
                    .map(|a| {
                        let (ans, alocal) = reader.resolver().resolve_attribute(a.key);
                        let v = a
                            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                            .map(|v| v.into_owned())
                            .unwrap_or_default();
                        format!("{{{}}}{}={v}", uri(&ans), alocal.as_ref())
                    })
                    .collect();
                attrs.sort();
                let tag = format!("<{{{ns}}}{local} {}>", attrs.join(" "));
                depth += 1;
                let (parent, parent_no) = open
                    .last()
                    .map_or(("", usize::MAX), |(n, i)| (n.as_str(), *i));
                match &mut cur {
                    None if select(parent, &local) => {
                        cur = Some(Open {
                            parent: parent_no,
                            depth,
                            form: tag,
                            id: String::new(),
                            in_id: false,
                            text: String::new(),
                        });
                    }
                    Some(o) => {
                        o.flush();
                        o.in_id = local == "Id" && depth == o.depth + 1;
                        o.form.push_str(&tag);
                    }
                    None => {}
                }
                if is_empty {
                    // An empty element opens and closes here.
                    if let Some(o) = &mut cur {
                        o.in_id = false;
                        o.form.push_str("</>");
                        if depth == o.depth {
                            let o = cur.take().expect("open element");
                            out.push((normalise_uuid(&o.id), o.form, o.parent));
                        }
                    }
                    depth -= 1;
                } else if cur.is_none() {
                    open.push((local, opened));
                    opened += 1;
                }
            }
            Event::Text(t) => {
                if let Some(o) = &mut cur {
                    o.text.push_str(&quick_xml::escape::unescape(&t).ok()?);
                }
            }
            Event::CData(c) => {
                if let Some(o) = &mut cur {
                    o.text.push_str(&c);
                }
            }
            Event::GeneralRef(r) => {
                if let Some(o) = &mut cur {
                    let entity = format!("&{};", r.into_inner());
                    o.text.push_str(&quick_xml::escape::unescape(&entity).ok()?);
                }
            }
            Event::End(_) => {
                if let Some(o) = &mut cur {
                    o.flush();
                    o.in_id = false;
                    o.form.push_str("</>");
                    if depth == o.depth {
                        let o = cur.take().expect("open element");
                        out.push((normalise_uuid(&o.id), o.form, o.parent));
                    }
                } else {
                    open.pop();
                }
                depth = depth.saturating_sub(1);
            }
            Event::Eof => return Some(out),
            _ => {}
        }
    }
}

/// All Segment, Sequence, EssenceDescriptor and Resource Ids shall be unique within a CPL.
///
/// ST 2067-3 §6.9.1 (Segment), §6.10.1 (Sequence), §6.7.1 (EssenceDescriptor),
/// §6.11.1 (Resource):
/// each Id element "shall uniquely identify" its element.
fn validate_uuid_uniqueness<'c>(
    cpl: &'c CompositionPlaylist,
    cpl_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let cpl_loc = Location::new().with_cpl(cpl.id);

    // Segment ID uniqueness
    let mut segment_ids: HashMap<String, usize> = HashMap::new();
    for (i, segment) in cpl.segment_list.segments.iter().enumerate() {
        let id_str = segment.id.to_string();
        if let Some(&first) = segment_ids.get(&id_str) {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_3::UniqueSegmentId,
                    cpl_ed,
                    format!(
                        "Segment {} has the same Id as segment {}.",
                        i + 1,
                        first + 1
                    ),
                )
                .with_detail(format!("Segment Id {id_str}"))
                .with_location(cpl_loc.clone().with_segment(i)),
            );
        } else {
            segment_ids.insert(id_str, i);
        }
    }

    // Sequence ID uniqueness (§6.10.1). 2020 allows the same Id on
    // Sequences that are identical. Every child of a SequenceList is a
    // Sequence, so the source XML (when kept) also covers types imferno does
    // not parse; "identical" is judged on those raw elements.
    // (Id, form, the Segment's SequenceList it is in).
    let sequences: Vec<(String, String, usize)> = match cpl
        .source_xml
        .as_deref()
        .and_then(|xml| raw_element_forms(xml, |parent, _| parent == "SequenceList"))
    {
        Some(raw) => raw,
        None => {
            use crate::cpl::SequenceAccess;
            let mut v = Vec::new();
            for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
                let sl = &segment.sequence_list;
                let mut all: Vec<(&dyn SequenceAccess, String)> = sl
                    .modelled_sequences()
                    .into_iter()
                    .map(|(s, kind)| (s, kind.to_string()))
                    .collect();
                // Extension Sequences (§6.9.3) are Sequences too; their kind
                // is the element name in its namespace.
                all.extend(sl.extension_sequences.iter().map(|s| {
                    let kind = format!("{{{}}}{}", s.namespace.as_deref().unwrap_or(""), s.name);
                    (s as &dyn SequenceAccess, kind)
                }));
                for (seq, kind) in all {
                    v.push((
                        normalise_uuid(&seq.id().to_string()),
                        format!("{kind}|{}|{:?}", seq.track_id(), seq.resource_list()),
                        seg_idx,
                    ));
                }
            }
            v
        }
    };
    let identical_allowed = cpl_ed == St2067_3Edition::V2020;
    let mut sequence_forms: HashMap<&str, &str> = HashMap::new();
    // The n-th Sequence of an Id in its SequenceList, which (in document
    // order) is that of the k-th Segment.
    let mut occurrences: HashMap<(usize, &str), usize> = HashMap::new();
    let mut lists: HashMap<usize, usize> = HashMap::new();
    for (id, form, list) in &sequences {
        let next = lists.len();
        let seg = *lists.entry(*list).or_insert(next);
        // A Sequence without an Id is a schema error, not a duplicate.
        if id.is_empty() {
            continue;
        }
        let nth = occurrences.entry((seg, id.as_str())).or_default();
        *nth += 1;
        let nth = *nth;
        let duplicate = match sequence_forms.get(id.as_str()) {
            None => {
                sequence_forms.insert(id, form);
                false
            }
            Some(first) => !(identical_allowed && first == form),
        };
        if duplicate {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_3::UniqueSequenceId,
                    cpl_ed,
                    "Two Sequences have the same Id.",
                )
                .with_detail(format!("Sequence Id urn:uuid:{id}"))
                .with_location(Location::cpl_element(
                    cpl.id,
                    format!(
                        "SegmentList/Segment[{}]/SequenceList/*[Id={id}#{nth}]",
                        seg + 1
                    ),
                )),
            );
        }
    }

    // EssenceDescriptor ID uniqueness
    // (empty EDL is reported by st2067-3::validate_cpl_constraints as 6.4.2/EssenceDescriptorListEmpty)
    if let Some(ref edl) = cpl.essence_descriptor_list {
        let mut ed_ids: HashMap<String, usize> = HashMap::new();
        for (i, ed) in edl.essence_descriptors.iter().enumerate() {
            let id_str = ed.id.to_string();
            if let Some(&first) = ed_ids.get(&id_str) {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::UniqueEssenceDescriptorId,
                        cpl_ed,
                        format!(
                            "EssenceDescriptor {} has the same Id as EssenceDescriptor {}.",
                            i + 1,
                            first + 1
                        ),
                    )
                    .with_detail(format!("EssenceDescriptor Id {id_str}"))
                    .with_location(Location::cpl_element(
                        cpl.id,
                        format!("EssenceDescriptorList/EssenceDescriptor[{}]", i + 1),
                    )),
                );
            } else {
                ed_ids.insert(id_str, i);
            }
        }
    }

    // Resource ID uniqueness (across all segments and sequences). 2020
    // §6.11.1 allows the same Id on Resources that are identical.
    let identical_allowed = cpl_ed == St2067_3Edition::V2020;
    // "Identical" is judged on the raw Resource elements when the source XML
    // was kept (parsed Resources omit content imferno does not parse).
    let raw = if identical_allowed {
        cpl.source_xml.as_deref().and_then(raw_resource_forms)
    } else {
        None
    };
    let identical = |id: &str, a: &crate::cpl::Resource, b: &crate::cpl::Resource| match &raw {
        Some(forms) => forms.get(&normalise_uuid(id)).is_some_and(|f| f.len() == 1),
        None => a == b,
    };
    let mut resource_ids: HashMap<String, (&crate::cpl::Resource, usize, String)> = HashMap::new();
    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        let mut check_resources = |resources: &'c [crate::cpl::Resource],
                                   track_type: &str,
                                   sequence_id: String| {
            for (res_idx, resource) in resources.iter().enumerate() {
                let id_str = resource.id.to_string();
                let first_seen = match resource_ids.get(&id_str) {
                    None => {
                        resource_ids
                            .insert(id_str.clone(), (resource, seg_idx, track_type.to_string()));
                        None
                    }
                    Some((first, first_seg, first_track)) => (!(identical_allowed
                        && identical(&id_str, first, resource)))
                    .then_some((*first_seg, first_track.clone())),
                };
                if let Some((first_seg, first_track)) = first_seen {
                    issues.push(
                        ValidationIssue::from_rule(
                            &st2067_3::UniqueResourceId,
                            cpl_ed,
                            format!(
                                "A Resource in the {} track of segment {} has the same Id as \
                                 one in the {} track of segment {}.",
                                track_type,
                                seg_idx + 1,
                                first_track,
                                first_seg + 1,
                            ),
                        )
                        .with_detail(format!("Resource Id {id_str}"))
                        .with_location(
                            cpl_loc.clone().with_segment(seg_idx).with_path(format!(
                                "CompositionPlaylist/SegmentList/Segment[{}]/SequenceList/\
                                     *[Id={sequence_id}]/ResourceList/Resource[{}]",
                                seg_idx + 1,
                                res_idx + 1
                            )),
                        ),
                    );
                }
            }
        };

        for (seq, track_type) in segment.sequence_list.modelled_sequences() {
            check_resources(
                &seq.resource_list().resources,
                track_type,
                seq.id().to_string(),
            );
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Resource constraints validation
// ─────────────────────────────────────────────────────────────────────────────

/// Validate individual resource constraints.
///
/// ST 2067-3 §6.11 / §6.12:
/// - If EntryPoint is present, EntryPoint + SourceDuration <= IntrinsicDuration.
/// - If RepeatCount is present, it shall be greater than 0.
/// - Non-marker resources shall have TrackFileId and SourceEncoding.
fn validate_resource_constraints(
    cpl: &CompositionPlaylist,
    cpl_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    use crate::cpl::SequenceAccess;

    // The Resources whose xsi:type is the CPL namespace's
    // MarkerResourceType, by (segment, Sequence element name, occurrence of
    // that name in the segment): they are not TrackFileResourceType, so the
    // §6.12 elements are not asked of them (a Resource of the wrong type in
    // its Sequence is ST 2067-2's finding, and mixed types §6.10's).
    let cpl_ns = cpl.namespace.to_string();
    let mut marker_typed: HashMap<(usize, String, usize), Vec<bool>> = HashMap::new();
    if let Some(raw) = cpl
        .source_xml
        .as_deref()
        .and_then(crate::cpl::validate::raw_sequence_resource_types)
    {
        let mut nth: HashMap<(usize, String), usize> = HashMap::new();
        for seq in raw {
            let n = nth.entry((seq.segment, seq.name.clone())).or_insert(0);
            let flags = seq
                .types
                .iter()
                .map(|t| {
                    t.as_ref()
                        .is_some_and(|(ns, local)| *ns == cpl_ns && local == "MarkerResourceType")
                })
                .collect();
            marker_typed.insert((seq.segment, seq.name, *n), flags);
            *n += 1;
        }
    }

    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        // Helper: validate resources within a sequence
        let validate_resources =
            |seq: &dyn SequenceAccess,
             track_type: &str,
             is_marker: bool,
             marker_typed: Option<&Vec<bool>>,
             issues: &mut Vec<ValidationIssue>| {
                for (res_idx, resource) in seq.resource_list().resources.iter().enumerate() {
                    let is_marker = is_marker
                        || marker_typed
                            .and_then(|m| m.get(res_idx))
                            .copied()
                            .unwrap_or(false);
                    let res_loc = Location::new()
                        .with_cpl(cpl.id)
                        .with_segment(seg_idx)
                        .with_sequence(seq.id().to_string())
                        .with_resource(res_idx);

                    // B: EntryPoint <= IntrinsicDuration (ST 2067-3 §6.11.6:
                    // SourceDuration lies between 0 and IntrinsicDuration -
                    // EntryPoint, so EntryPoint == IntrinsicDuration with a
                    // zero SourceDuration is allowed; a larger EntryPoint
                    // leaves no valid SourceDuration).
                    let entry_point = resource.entry_point.unwrap_or(0);
                    if entry_point > resource.intrinsic_duration {
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_3::EntryPoint,
                                cpl_ed,
                                format!(
                                    "A {} Resource starts after the end of its track file.",
                                    track_type,
                                ),
                            )
                            .with_detail(format!(
                                "Resource {}: EntryPoint {} exceeds IntrinsicDuration {}",
                                resource.id, entry_point, resource.intrinsic_duration,
                            ))
                            .with_location(res_loc.clone()),
                        );
                    }

                    // A: EntryPoint + SourceDuration <= IntrinsicDuration
                    // (ST 2067-3 §6.11.6). The lower bound is 0, inclusive:
                    // a SourceDuration of 0 is allowed and not flagged.
                    if let Some(source_duration) = resource.source_duration {
                        if entry_point + source_duration > resource.intrinsic_duration {
                            issues.push(
                                ValidationIssue::from_rule(
                                    &st2067_3::ResourceDuration,
                                    cpl_ed,
                                    format!(
                                        "A {} Resource runs past the end of its track file.",
                                        track_type,
                                    ),
                                )
                                .with_detail(format!(
                                    "Resource {}: EntryPoint {} + SourceDuration {} = {} exceeds \
                                     IntrinsicDuration {}",
                                    resource.id,
                                    entry_point,
                                    source_duration,
                                    entry_point + source_duration,
                                    resource.intrinsic_duration,
                                ))
                                .with_location(res_loc.clone()),
                            );
                        }
                    }

                    // RepeatCount > 0 (if present)
                    if let Some(repeat_count) = resource.repeat_count {
                        if repeat_count == 0 {
                            issues.push(
                                ValidationIssue::from_rule(
                                    &st2067_3::RepeatCount,
                                    cpl_ed,
                                    format!("A {} Resource has a RepeatCount of 0.", track_type),
                                )
                                .with_detail(format!(
                                    "Resource {}: RepeatCount shall be greater than 0",
                                    resource.id
                                ))
                                .with_location(res_loc.clone()),
                            );
                        }
                    }

                    // Non-marker resources shall have SourceEncoding
                    // (§6.12: required in TrackFileResourceType) and a
                    // TrackFileId. A stereo resource (ST 2067-2
                    // StereoImageTrackFileResourceType) carries both inside
                    // each of its LeftEye / RightEye, which are
                    // TrackFileResourceType themselves.
                    if !is_marker {
                        let eyes = resource.stereo_eyes();
                        let holders: Vec<(String, Option<_>, Option<_>)> = if eyes.is_empty() {
                            vec![(
                                String::new(),
                                resource.source_encoding,
                                resource.track_file_id,
                            )]
                        } else {
                            eyes.iter()
                                .map(|(name, eye)| {
                                    (format!(" ({name})"), eye.source_encoding, eye.track_file_id)
                                })
                                .collect()
                        };
                        for (what, source_encoding, track_file_id) in holders {
                            if source_encoding.is_none() {
                                issues.push(
                                    ValidationIssue::from_rule(
                                        &st2067_3::SourceEncodingMissing,
                                        cpl_ed,
                                        format!(
                                            "A {track_type} Resource{what} has no SourceEncoding."
                                        ),
                                    )
                                    .with_detail(format!("Resource {}", resource.id))
                                    .with_location(res_loc.clone()),
                                );
                            }
                            if track_file_id.is_none() {
                                issues.push(
                                    ValidationIssue::from_rule(
                                        &st2067_3::TrackFileId,
                                        cpl_ed,
                                        format!(
                                            "A {track_type} Resource{what} has no TrackFileId."
                                        ),
                                    )
                                    .with_detail(format!("Resource {}", resource.id))
                                    .with_location(res_loc.clone()),
                                );
                            }
                        }
                    }
                }
            };

        let mut nth: HashMap<&str, usize> = HashMap::new();
        for (seq, track_type) in segment.sequence_list.modelled_sequences() {
            let n = nth.entry(track_type).or_insert(0);
            let typed = marker_typed.get(&(seg_idx, track_type.to_string(), *n));
            *n += 1;
            validate_resources(
                seq,
                track_type,
                track_type == "MarkerSequence",
                typed,
                issues,
            );
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Virtual track continuity
// ─────────────────────────────────────────────────────────────────────────────

/// Helper: collect all (TrackId, Sequence element name) pairs from a
/// segment's modelled sequences, markers included (ST 2067-3 §6.9.3 applies
/// to every Sequence; MarkerSequence is one).
fn collect_track_ids(segment: &crate::cpl::Segment) -> HashMap<String, &'static str> {
    segment
        .sequence_list
        .modelled_sequences()
        .into_iter()
        .map(|(seq, kind)| (seq.track_id().to_string(), kind))
        .collect()
}

/// Virtual track continuity: a TrackId used in one segment must be used in
/// all segments, by the same kind of Sequence.
///
/// ST 2067-3 §6.9.3 (2013, 2016, 2020): "if used in one Segment, it shall be
/// used by exactly one Sequence in all other Segments", and "Each Sequence
/// and Virtual Track shall be associated with a single aspect of the
/// presentation and therefore a single kind of essence."
fn validate_virtual_track_continuity(
    cpl: &CompositionPlaylist,
    cpl_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let segments = &cpl.segment_list.segments;
    if segments.len() < 2 {
        return; // Nothing to check with 0 or 1 segments
    }

    // Collect the union of all essence-bearing TrackIds across all segments
    let mut all_track_ids: HashMap<String, &'static str> = HashMap::new();
    let mut per_segment_tracks: Vec<HashSet<String>> = Vec::new();

    for (seg_idx, segment) in segments.iter().enumerate() {
        let tracks = collect_track_ids(segment);
        let track_set: HashSet<String> = tracks.keys().cloned().collect();
        let mut sorted: Vec<_> = tracks.iter().collect();
        sorted.sort();
        for (id, tt) in sorted {
            let first = *all_track_ids.entry(id.clone()).or_insert(tt);
            if first != *tt {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::VirtualTrackSequenceKind,
                        cpl_ed,
                        format!(
                            "A Virtual Track is a {tt} in segment {} but a {first} earlier.",
                            seg_idx + 1,
                        ),
                    )
                    .with_detail(format!(
                        "TrackId {id}: all Sequences with equal TrackId shall belong to the same \
                         Virtual Track, of a single kind of essence"
                    ))
                    .with_location(Location::new().with_cpl(cpl.id).with_segment(seg_idx)),
                );
            }
        }
        per_segment_tracks.push(track_set);
    }

    // Check that every track ID appears in every segment
    for (track_id, track_type) in &all_track_ids {
        for (seg_idx, seg_tracks) in per_segment_tracks.iter().enumerate() {
            if !seg_tracks.contains(track_id) {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::VirtualTrackContinuity,
                        cpl_ed,
                        format!(
                            "A {} Virtual Track is missing from segment {}; it must be in every segment.",
                            track_type,
                            seg_idx + 1,
                        ),
                    )
                    .with_detail(format!("TrackId {track_id}"))
                    .with_location(Location::new().with_cpl(cpl.id).with_segment(seg_idx)),
                );
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Virtual track edit rate consistency
// ─────────────────────────────────────────────────────────────────────────────

/// All resources in a virtual track shall have the same edit rate.
///
/// Applies to image, audio, IAB and ISXD virtual tracks. Timed Text virtual
/// tracks are excluded (ST 2067-2:2020 §6.3.3: any edit rate).
fn validate_virtual_track_edit_rates(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    use crate::cpl::SequenceAccess;

    // Map: TrackId → first-seen resolved EditRate.
    // None on a resource means "inherit the CPL's edit rate" per ST 2067-3 §6.9.3,
    // so we resolve it to the CPL value before recording or comparing.
    let mut track_edit_rates: HashMap<String, EditRate> = HashMap::new();

    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        let check_sequence =
            |seq: &dyn SequenceAccess,
             track_type: &str,
             issues: &mut Vec<ValidationIssue>,
             track_edit_rates: &mut HashMap<String, EditRate>| {
                let track_id = seq.track_id().to_string();
                for resource in &seq.resource_list().resources {
                    // Resolve: absent EditRate inherits the CPL's edit rate.
                    // If neither resource nor CPL has an edit rate, skip this resource.
                    let resolved_er = match resource.edit_rate.or(cpl.edit_rate) {
                        Some(er) => er,
                        None => continue,
                    };
                    match track_edit_rates.get(&track_id) {
                        None => {
                            // First resource for this track — record its resolved edit rate
                            track_edit_rates.insert(track_id.clone(), resolved_er);
                        }
                        Some(&first_er) => {
                            // Subsequent resource — compare resolved values
                            if !resolved_er.same_rate(first_er) {
                                issues.push(
                                ValidationIssue::from_rule(&st2067_2::VirtualTrackEditRate, spec_ed,
                                    format!(
                                        "The Resources of a {} Virtual Track have different edit rates.",
                                        track_type,
                                    ),
                                )
                                .with_detail(format!(
                                    "TrackId {}: Resource {} has EditRate {}/{}, earlier \
                                     Resources {}/{}",
                                    track_id, resource.id,
                                    resolved_er.numerator, resolved_er.denominator,
                                    first_er.numerator, first_er.denominator,
                                ))
                                .with_location(
                                    Location::new()
                                        .with_cpl(cpl.id)
                                        .with_segment(seg_idx),
                                ),
                            );
                            }
                        }
                    }
                }
            };

        let sl = &segment.sequence_list;
        for seq in &sl.main_image_sequences {
            check_sequence(seq, "MainImageSequence", issues, &mut track_edit_rates);
        }
        for seq in &sl.main_audio_sequences {
            check_sequence(seq, "MainAudioSequence", issues, &mut track_edit_rates);
        }
        // Timed Text virtual tracks (Subtitles, HearingImpairedCaptions,
        // VisuallyImpairedText, Commentary, Karaoke, ForcedNarrative) are
        // not checked: ST 2067-2:2020 §6.3.3 lets their
        // Resource edit rate be any value, and 2013/2016 §6.3.3 set no
        // edit-rate constraint on these tracks.
        for seq in &sl.iab_sequences {
            check_sequence(seq, "IABSequence", issues, &mut track_edit_rates);
        }
        // AUDIT-21: ISXD sequences were missing from this loop, so
        // ST 2067-202 §6 ("The Edit Rate of an ISXD Virtual Track shall
        // be equal to the Edit Rate of the Main Image Virtual Track")
        // violations went undetected at the generic per-track level.
        for seq in &sl.isxd_sequences {
            check_sequence(seq, "ISXDSequence", issues, &mut track_edit_rates);
        }
    }
}

/// ST 2067-2 §6.4, §6.3.1, §6.3.2 and §5.3.5 Table 6: the Resource EditRates
/// against the essence their SourceEncoding describes (the CPL copy of the
/// Track File's descriptor, §6.8), and the Composition Edit Rate against the
/// Main Image edit rate. Rates are compared as rationals.
fn validate_essence_edit_rates(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let descriptors: HashMap<crate::assetmap::ImfUuid, &crate::cpl::EssenceDescriptor> = cpl
        .essence_descriptor_list
        .iter()
        .flat_map(|edl| &edl.essence_descriptors)
        .map(|ed| (ed.id, ed))
        .collect();
    let loc = |seg_idx: usize| Location::new().with_cpl(cpl.id).with_segment(seg_idx);

    // §6.4: one finding per distinct differing Main Image rate.
    let mut composition_reported: Vec<EditRate> = Vec::new();
    // §5.3.5: each sound descriptor once.
    let mut sound_seen: HashSet<crate::assetmap::ImfUuid> = HashSet::new();

    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        for seq in &segment.sequence_list.main_image_sequences {
            for resource in &seq.resource_list.resources {
                let Some(er) = resource.edit_rate.or(cpl.edit_rate) else {
                    continue;
                };
                if let (Some(own), Some(comp)) = (resource.edit_rate, cpl.edit_rate) {
                    if !own.same_rate(comp)
                        && !composition_reported.iter().any(|r| r.same_rate(own))
                    {
                        composition_reported.push(own);
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_2::CompositionEditRateMismatch,
                                spec_ed,
                                format!(
                                    "The Composition Edit Rate {comp} is not the main image \
                                     edit rate {own}."
                                ),
                            )
                            .with_detail(format!("Main Image Resource {}", resource.id))
                            .with_location(Location::cpl_element(cpl.id, "EditRate")),
                        );
                    }
                }
                let encodings: Vec<crate::assetmap::ImfUuid> = resource
                    .source_encoding
                    .into_iter()
                    .chain(
                        resource
                            .stereo_eyes()
                            .into_iter()
                            .filter_map(|(_, eye)| eye.source_encoding),
                    )
                    .collect();
                for se in encodings {
                    let Some(ed) = descriptors.get(&se) else {
                        continue;
                    };
                    let (sample_rate, frame_layout) = if let Some(d) = &ed.rgba_descriptor {
                        (d.sample_rate, d.frame_layout.as_deref())
                    } else if let Some(d) = &ed.cdci_descriptor {
                        (d.sample_rate, d.frame_layout.as_deref())
                    } else {
                        continue;
                    };
                    let Some(sr) = sample_rate else { continue };
                    // ST 377-1 G.2.2: SeparateFields essence may carry the
                    // field rate (working-group resolution).
                    let field_rate = EditRate {
                        numerator: er.numerator.saturating_mul(2),
                        denominator: er.denominator,
                    };
                    let fields = frame_layout == Some("SeparateFields")
                        && er.numerator.checked_mul(2).is_some()
                        && sr.same_rate(field_rate);
                    if !sr.same_rate(er) && !fields {
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_2::MainImageEditRateMismatch,
                                spec_ed,
                                format!(
                                    "A main image Resource has EditRate {er}, but its essence \
                                     has SampleRate {sr}."
                                ),
                            )
                            .with_detail(format!(
                                "Resource {}; EssenceDescriptor {se}",
                                resource.id
                            ))
                            .with_location(loc(seg_idx).with_path(format!(
                                "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={se}]"
                            ))),
                        );
                    }
                }
            }
        }
        for seq in &segment.sequence_list.main_audio_sequences {
            for resource in &seq.resource_list.resources {
                let Some(se) = resource.source_encoding else {
                    continue;
                };
                let Some(wave) = descriptors
                    .get(&se)
                    .and_then(|ed| ed.wave_pcm_descriptor.as_ref())
                else {
                    continue;
                };
                if let (Some(er), Some(asr)) =
                    (resource.edit_rate.or(cpl.edit_rate), wave.audio_sample_rate)
                {
                    if !er.same_rate(asr) {
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_2::AudioEditRateMismatch,
                                spec_ed,
                                format!(
                                    "An audio Resource has EditRate {er}, but its essence has \
                                     AudioSampleRate {asr}."
                                ),
                            )
                            .with_detail(format!(
                                "Resource {}; EssenceDescriptor {se}",
                                resource.id
                            ))
                            .with_location(loc(seg_idx).with_resource_id(resource.id.to_string())),
                        );
                    }
                }
                if !sound_seen.insert(se) {
                    continue;
                }
                match wave.reference_image_edit_rate {
                    None => {
                        // The parser reads an unparseable value as absent;
                        // name it (the XSD pass does not check descriptors).
                        let raw = cpl
                            .source_xml
                            .as_deref()
                            .and_then(|xml| raw_reference_image_edit_rate(xml, &se.to_string()));
                        let what = match raw {
                            Some(raw) => format!(
                                "An audio EssenceDescriptor has ReferenceImageEditRate {raw:?}, \
                                 which is not an edit rate."
                            ),
                            None => "An audio EssenceDescriptor has no ReferenceImageEditRate."
                                .to_string(),
                        };
                        issues.push(
                            ValidationIssue::from_rule(
                                &st2067_2::ReferenceImageEditRateMissing,
                                spec_ed,
                                what,
                            )
                            .with_detail(format!("EssenceDescriptor {se}; §5.3.5 Table 6"))
                            .with_location(loc(seg_idx).with_path(format!(
                                "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={se}]"
                            ))),
                        )
                    }
                    Some(rier) => {
                        if let Some(comp) = cpl.edit_rate {
                            if st2067_2::ReferenceImageEditRateMismatch.in_edition(spec_ed)
                                && !rier.same_rate(comp)
                            {
                                issues.push(
                                    ValidationIssue::from_rule(
                                        &st2067_2::ReferenceImageEditRateMismatch,
                                        spec_ed,
                                        format!(
                                            "An audio ReferenceImageEditRate is {rier}, not the \
                                             Composition Edit Rate {comp}."
                                        ),
                                    )
                                    .with_detail(format!("EssenceDescriptor {se}"))
                                    .with_location(loc(seg_idx).with_path(format!(
                                        "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={se}]"
                                    ))),
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

/// ST 2067-2:2013 and 2016 §6.7: at least one ContentVersion element (2020
/// dropped the requirement).
fn validate_content_version_present(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    if !st2067_2::ContentVersionMissing.in_edition(spec_ed) {
        return;
    }
    let versions = cpl
        .content_version_list
        .as_ref()
        .map_or(0, |l| l.content_versions.len());
    if versions == 0 {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::ContentVersionMissing,
                spec_ed,
                "The CPL has no ContentVersion; at least one is required.",
            )
            .with_detail(format!("CPL {}", cpl.id))
            // Where a ContentVersion belongs: the (empty) list, else the
            // CPL element that lacks one.
            .with_location(Location::new().with_cpl(cpl.id).with_path(
                if cpl.content_version_list.is_some() {
                    "CompositionPlaylist/ContentVersionList"
                } else {
                    "CompositionPlaylist"
                },
            )),
        );
    }
}

/// What in `id` is not laid out as RFC 4122 §4.1 specifies: the variant
/// field is 10xx and the version field 1 to 5. `None` when both are.
pub(crate) fn rfc4122_form_problem(id: &uuid::Uuid) -> Option<String> {
    let variant = id.as_bytes()[8] >> 4;
    if variant & 0b1100 != 0b1000 {
        return Some(format!(
            "its variant bits are {:02b}xx, not the RFC 4122 variant 10xx",
            variant >> 2
        ));
    }
    let version = id.get_version_num();
    (!(1..=5).contains(&version))
        .then(|| format!("its version field is {version}, not one of the RFC 4122 versions 1 to 5"))
}

/// The element that holds an identifier named `what` (`Resource Id` →
/// `Id`, `TrackFileId` → `TrackFileId`).
fn id_element(what: &str) -> &str {
    match what.rsplit(' ').next().unwrap_or(what) {
        w @ ("TrackId" | "TrackFileId" | "KeyId" | "SourceEncoding") => w,
        _ => "Id",
    }
}

/// ST 2067-2 §4.2: the UUIDs of the CPL are generated as RFC 4122
/// specifies; their variant and version fields are what can be seen.
fn validate_cpl_uuid_form(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut ids: Vec<(&'static str, crate::assetmap::ImfUuid)> = vec![("CPL Id", cpl.id)];
    if let Some(edl) = &cpl.essence_descriptor_list {
        ids.extend(
            edl.essence_descriptors
                .iter()
                .map(|d| ("EssenceDescriptor Id", d.id)),
        );
    }
    for segment in &cpl.segment_list.segments {
        ids.push(("Segment Id", segment.id));
        for seq in segment.sequence_list.all_sequences() {
            ids.push(("Sequence Id", *seq.id()));
            ids.push(("TrackId", *seq.track_id()));
            for resource in &seq.resource_list().resources {
                ids.push(("Resource Id", resource.id));
                ids.extend(resource.track_file_id.map(|id| ("TrackFileId", id)));
                ids.extend(resource.key_id.map(|id| ("KeyId", id)));
                for (_, eye) in resource.stereo_eyes() {
                    ids.extend(eye.track_file_id.map(|id| ("TrackFileId", id)));
                    ids.extend(eye.key_id.map(|id| ("KeyId", id)));
                }
            }
        }
    }
    let mut seen: HashSet<crate::assetmap::ImfUuid> = HashSet::new();
    for (what, id) in ids {
        if !seen.insert(id) {
            continue;
        }
        if let Some(problem) = rfc4122_form_problem(&id.0) {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::UuidNotRfc4122,
                    spec_ed,
                    format!("The {what} is not an RFC 4122 UUID: {problem}."),
                )
                .with_detail(format!("{what} {id}"))
                .with_location(Location::cpl_element(
                    cpl.id,
                    format!("//{}[.={id}]", id_element(what)),
                )),
            );
        }
    }
}

/// ST 2067-2 §4.2: UUIDs that identify assets (the CPL Id) or cryptographic
/// information (KeyIds) have Version 4. Packing List Asset Ids are checked
/// with the package.
fn validate_cpl_uuid_versions(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut report = |what: String, id: crate::assetmap::ImfUuid| {
        let version = id.0.get_version_num();
        if version != 4 {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::UuidNotVersion4,
                    spec_ed,
                    format!("The {what} is a version {version} UUID; it must be version 4."),
                )
                .with_detail(format!("{what} {id}"))
                .with_location(Location::cpl_element(
                    cpl.id,
                    format!("//{}[.={id}]", id_element(&what)),
                )),
            );
        }
    };
    report("CPL Id".to_string(), cpl.id);
    let mut keys: Vec<crate::assetmap::ImfUuid> = Vec::new();
    let mut seen: HashSet<crate::assetmap::ImfUuid> = HashSet::new();
    for segment in &cpl.segment_list.segments {
        for seq in segment.sequence_list.all_sequences() {
            for resource in &seq.resource_list().resources {
                let eyes = resource.stereo_eyes();
                for key in resource
                    .key_id
                    .into_iter()
                    .chain(eyes.iter().filter_map(|(_, eye)| eye.key_id))
                {
                    if seen.insert(key) {
                        keys.push(key);
                    }
                }
            }
        }
    }
    for key in keys {
        report("KeyId".to_string(), key);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Timed text extended validation (ST 2067-2 §5.4)
// ─────────────────────────────────────────────────────────────────────────────

/// Extended validation for DCTimedTextDescriptor beyond NamespaceURI.
///
/// ST 2067-2 §5.4.2 (ST 429-5 descriptor): SampleRate shall be present.
/// The RFC5646LanguageTagList as written: its items joined by commas.
fn raw_list(tags: &[crate::cpl::LanguageTag]) -> String {
    tags.iter()
        .map(|t| t.as_str())
        .collect::<Vec<_>>()
        .join(",")
}

/// §5.4.4: RFC 5646 language tags.
/// The RFC5646LanguageTagList follows `Language-Tag *( "," Language-Tag )`
/// (2013, 2016 Annex I; 2020 Annex H): one or more tags, no empty item, no
/// whitespace.
fn validate_timed_text_extended(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let edl = match &cpl.essence_descriptor_list {
        Some(edl) => edl,
        None => return,
    };

    for ed in &edl.essence_descriptors {
        let tt = match &ed.dc_timed_text_descriptor {
            Some(tt) => tt,
            None => continue,
        };

        let ed_loc = Location::new().with_cpl(cpl.id).with_path(format!(
            "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]",
            ed.id
        ));

        // SampleRate should be present for timed text
        if tt.sample_rate.is_none() {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextSampleRate,
                    spec_ed,
                    "A timed text descriptor has no SampleRate, needed for frame-accurate timing.",
                )
                .with_detail(format!("DCTimedTextDescriptor {}", ed.id))
                .with_location(ed_loc.clone()),
            );
        }

        // Validate language tags look well-formed (basic structural check)
        for tag in &tt.rfc5646_language_tag_list {
            let s = tag.as_str();
            if s.is_empty() {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::TimedTextEmptyLanguageTag,
                        spec_ed,
                        "A timed text descriptor has an empty language tag.",
                    )
                    .with_detail(format!(
                        "DCTimedTextDescriptor {}: RFC5646LanguageTagList '{}' has an empty \
                         item (the list is empty, or two commas or a comma at the start or end \
                         have nothing between them)",
                        ed.id,
                        raw_list(&tt.rfc5646_language_tag_list),
                    ))
                    .with_location(ed_loc.clone()),
                );
            } else if !crate::cpl::validate::is_well_formed_language_tag(s) {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::TimedTextMalformedLanguageTag,
                        spec_ed,
                        format!("The timed text language tag '{s}' is not a valid language tag."),
                    )
                    .with_detail(format!(
                        "DCTimedTextDescriptor {}: '{s}' is not a well-formed RFC 5646 \
                         Language-Tag{}",
                        ed.id,
                        if s.chars().any(char::is_whitespace) {
                            " (the list syntax allows no spaces around the commas)"
                        } else {
                            ""
                        },
                    ))
                    .with_location(ed_loc.clone()),
                );
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Audio MCA label validation
// ─────────────────────────────────────────────────────────────────────────────

/// Validate audio MCA (Multi-Channel Audio) labels in essence descriptors.
///
/// Checks per ST 377-4 / ST 2067-2:
/// - WAVEPCMDescriptor with ChannelCount > 0 should have MCA sub-descriptors
/// - SoundfieldGroupLabelSubDescriptor should have MCATagSymbol
/// - WAVEPCMDescriptor.ChannelCount should not exceed the soundfield group size
///   (a subset is allowed, ST 2067-2 §5.3.6.6)
/// - Audio sample rate should be present
fn validate_audio_mca_labels(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let edl = match &cpl.essence_descriptor_list {
        Some(edl) => edl,
        None => return,
    };

    let adm_only = sadm::adm_only_descriptors(cpl);
    for ed in &edl.essence_descriptors {
        let Some(ref wave) = ed.wave_pcm_descriptor else {
            continue;
        };

        let ed_loc = Location::new().with_cpl(cpl.id).with_path(format!(
            "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]",
            ed.id
        ));

        // Audio sample rate should be present
        if wave.audio_sample_rate.is_none() && wave.sample_rate.is_none() {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::AudioSampleRate,
                    spec_ed,
                    "An audio descriptor has no sample rate.",
                )
                .with_detail(format!(
                    "WAVEPCMDescriptor {}: no AudioSampleRate or SampleRate",
                    ed.id
                ))
                .with_location(ed_loc.clone()),
            );
        }

        // ChannelCount should be present and > 0
        let channel_count = match wave.channel_count {
            Some(0) => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::ChannelCountZero,
                        spec_ed,
                        "An audio descriptor has a ChannelCount of 0.",
                    )
                    .with_detail(format!("WAVEPCMDescriptor {}", ed.id))
                    .with_location(ed_loc.clone()),
                );
                continue;
            }
            Some(n) => n,
            None => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::ChannelCount,
                        spec_ed,
                        "An audio descriptor has no ChannelCount.",
                    )
                    .with_detail(format!("WAVEPCMDescriptor {}", ed.id))
                    .with_location(ed_loc.clone()),
                );
                continue;
            }
        };

        // An ADM Audio Track File complies with ST 2067-2:2020 §5.1 and
        // §5.3.2 to §5.3.5, not with the MCA labeling of §5.3.6: it is
        // labelled with the ST 2131 framework (ST 2067-204:2026-05 §5.1,
        // §5.4.1).
        if adm_only.contains(&ed.id.to_string()) {
            continue;
        }

        // Check for MCA sub-descriptors
        let sub = match &wave.sub_descriptors {
            Some(sub) => sub,
            None => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::MCASubDescriptors,
                        spec_ed,
                        "An audio descriptor has no channel labels (MCA SubDescriptors).",
                    )
                    .with_detail(format!(
                        "WAVEPCMDescriptor {} ({} channels)",
                        ed.id, channel_count
                    ))
                    .with_location(ed_loc.clone()),
                );
                continue;
            }
        };

        let sf = match &sub.soundfield_group_label_sub_descriptor {
            Some(sf) => sf,
            None => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::SoundfieldGroup,
                        spec_ed,
                        "An audio descriptor has no soundfield group label.",
                    )
                    .with_detail(format!(
                        "WAVEPCMDescriptor {} ({} channels) has SubDescriptors but no \
                         SoundfieldGroupLabelSubDescriptor",
                        ed.id, channel_count
                    ))
                    .with_location(ed_loc.clone()),
                );
                continue;
            }
        };

        // MCATagSymbol should be present
        let tag = match &sf.mca_tag_symbol {
            Some(tag) => tag,
            None => {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::MCATagSymbol,
                        spec_ed,
                        "An audio soundfield group label has no MCATagSymbol.",
                    )
                    .with_detail(format!("WAVEPCMDescriptor {}", ed.id))
                    .with_location(ed_loc.clone()),
                );
                continue;
            }
        };

        // Channel count vs soundfield group. ST 2067-2 §5.3.6.6: not all
        // channels of the soundfield group need be present in the track
        // file, so only a ChannelCount above the group size is flagged.
        if let Some(expected) = tag.channel_count() {
            if channel_count > expected {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::SoundfieldChannelCount,
                        spec_ed,
                        format!(
                            "An audio track has {} channels, but its soundfield '{}' has {}.",
                            channel_count, tag, expected,
                        ),
                    )
                    .with_detail(format!("WAVEPCMDescriptor {}", ed.id))
                    .with_location(ed_loc),
                );
            }
        }
    }
}

/// A count of edit units, exact: "96", "96.5" (a fraction with a finite
/// decimal form, every decimal written), or "100 1000/1001" (a whole
/// part and a fraction in lowest terms when the decimals do not end).
fn fmt_eu((num, den): (i128, i128)) -> String {
    fn gcd(a: i128, b: i128) -> i128 {
        if b == 0 {
            a.abs()
        } else {
            gcd(b, a % b)
        }
    }
    if den == 0 {
        return "?".to_string();
    }
    let g = gcd(num, den).max(1);
    let (num, den) = if den < 0 {
        (-num / g, -den / g)
    } else {
        (num / g, den / g)
    };
    let sign = if num < 0 { "-" } else { "" };
    let (whole, rest) = (num.abs() / den, num.abs() % den);
    if rest == 0 {
        return format!("{sign}{whole}");
    }
    // A finite decimal when the denominator has no prime factor but 2
    // and 5: scale the fraction to a power of ten.
    let (mut d, mut twos, mut fives) = (den, 0u32, 0u32);
    while d % 2 == 0 {
        d /= 2;
        twos += 1;
    }
    while d % 5 == 0 {
        d /= 5;
        fives += 1;
    }
    if d == 1 {
        let places = twos.max(fives);
        if let Some(scaled) = 10i128
            .checked_pow(places)
            .and_then(|p| rest.checked_mul(p / den))
        {
            return format!("{sign}{whole}.{scaled:0width$}", width = places as usize)
                .trim_end_matches('0')
                .to_string();
        }
    }
    if whole == 0 {
        format!("{sign}{rest}/{den}")
    } else {
        format!("{sign}{whole} {rest}/{den}")
    }
}

/// Validate timeline duration consistency within each segment.
///
/// Per ST 2067-3 §7.2, within a single segment all Sequences (markers included)
/// must span the same total duration. The effective duration of a resource is:
///   effective = (SourceDuration or (IntrinsicDuration - EntryPoint)) × RepeatCount
fn validate_segment_track_durations(
    cpl: &CompositionPlaylist,
    seg_dur_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    use crate::cpl::SequenceAccess;

    /// Exact sequence duration in Composition Edit Units, as a reduced
    /// fraction (numerator, denominator). Each resource contributes
    /// duration × RepeatCount × (CompositionEditRate / ResourceEditRate).
    /// None without a usable Composition Edit Rate or Resource Edit Rate.
    fn sequence_duration_ceu(
        seq: &dyn SequenceAccess,
        cpl_edit_rate: Option<&EditRate>,
    ) -> Option<(i128, i128)> {
        fn gcd(a: i128, b: i128) -> i128 {
            if b == 0 {
                a.abs()
            } else {
                gcd(b, a % b)
            }
        }
        let cer = cpl_edit_rate?;
        let (cn, cd) = (cer.numerator as i128, cer.denominator as i128);
        if cn == 0 || cd == 0 {
            return None;
        }
        let (mut num, mut den) = (0_i128, 1_i128);
        for r in &seq.resource_list().resources {
            let er = r.edit_rate.as_ref().unwrap_or(cer);
            let (rn, rd) = (er.numerator as i128, er.denominator as i128);
            if rn == 0 || rd == 0 {
                return None;
            }
            let dur = match r.source_duration {
                Some(d) => d as i128,
                None => r.intrinsic_duration as i128 - r.entry_point.unwrap_or(0) as i128,
            };
            let repeat = r.repeat_count.unwrap_or(1).max(1) as i128;
            // dur × repeat resource edit units = dur × repeat × rd/rn s
            // = dur × repeat × rd × cn / (rn × cd) composition edit units.
            let (n, d) = (dur * repeat * rd * cn, rn * cd);
            num = num.checked_mul(d)?.checked_add(n.checked_mul(den)?)?;
            den = den.checked_mul(d)?;
            let g = gcd(num, den).max(1);
            num /= g;
            den /= g;
        }
        Some((num, den))
    }

    /// Compute the total effective duration of a sequence in real seconds (f64).
    ///
    /// Each resource's frame count is divided by its edit rate (falling back to
    /// the CPL's edit rate when absent). This normalises across track types that
    /// use different edit rates (e.g. video at 24/1 and audio at 48000/1).
    /// Returns None if no edit rate is available to normalise with.
    fn sequence_duration_seconds(
        seq: &dyn SequenceAccess,
        cpl_edit_rate: Option<&EditRate>,
    ) -> Option<f64> {
        let total: f64 = seq
            .resource_list()
            .resources
            .iter()
            .map(|r| {
                let er = r.edit_rate.as_ref().or(cpl_edit_rate)?;
                let numer = er.numerator as f64;
                let denom = er.denominator as f64;
                if numer == 0.0 || denom == 0.0 {
                    return Some(0.0);
                }
                let fps = numer / denom;
                let entry = r.entry_point.unwrap_or(0) as f64;
                let dur = r
                    .source_duration
                    .map(|d| d as f64)
                    .unwrap_or_else(|| (r.intrinsic_duration as f64) - entry);
                let repeat = r.repeat_count.unwrap_or(1).max(1) as f64;
                Some((dur / fps) * repeat)
            })
            .try_fold(0.0_f64, |acc, v| v.map(|x| acc + x))?;
        Some(total)
    }

    // Two durations are considered equal if they differ by less than 1 ms.
    // This tolerates minor rounding in edit-rate arithmetic while still catching
    // genuine mismatches (which are always off by at least one full frame).
    const TOLERANCE_SECONDS: f64 = 0.001;

    for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
        let sl = &segment.sequence_list;
        let seg_urn = format!("urn:uuid:{}", segment.id);
        let seg_loc = Location::new()
            .with_cpl(cpl.id)
            .with_segment(seg_idx)
            .with_segment_id(seg_urn.clone());

        let er = cpl.edit_rate.as_ref();

        // Collect (track_type, track_id, duration_seconds, duration in
        // Composition Edit Units) for all sequences, markers last. Skip
        // sequences where no edit rate is available to normalise with.
        type TrackDuration<'a> = (&'a str, String, f64, Option<(i128, i128)>);
        let mut track_durations: Vec<TrackDuration> = Vec::new();

        let push = |v: &mut Vec<TrackDuration>, label: &'static str, seq: &dyn SequenceAccess| {
            if let Some(secs) = sequence_duration_seconds(seq, er) {
                v.push((
                    label,
                    seq.track_id().to_string(),
                    secs,
                    sequence_duration_ceu(seq, er),
                ));
            }
        };

        for seq in &sl.main_image_sequences {
            push(&mut track_durations, "MainImage", seq);
        }
        for seq in &sl.main_audio_sequences {
            push(&mut track_durations, "MainAudio", seq);
        }
        for seq in &sl.subtitles_sequences {
            push(&mut track_durations, "Subtitles", seq);
        }
        for seq in &sl.hearing_impaired_captions_sequences {
            push(&mut track_durations, "HICaptions", seq);
        }
        for seq in &sl.visually_impaired_text_sequences {
            push(&mut track_durations, "VisuallyImpairedText", seq);
        }
        for seq in &sl.commentary_sequences {
            push(&mut track_durations, "Commentary", seq);
        }
        for seq in &sl.karaoke_sequences {
            push(&mut track_durations, "Karaoke", seq);
        }
        for seq in &sl.forced_narrative_sequences {
            push(&mut track_durations, "ForcedNarrative", seq);
        }
        for seq in &sl.iab_sequences {
            push(&mut track_durations, "IAB", seq);
        }
        for seq in &sl.isxd_sequences {
            push(&mut track_durations, "ISXD", seq);
        }
        // §7.2 holds for every Sequence, MarkerSequence included.
        for seq in &sl.marker_sequences {
            push(&mut track_durations, "Marker", seq);
        }

        if track_durations.len() < 2 {
            continue; // Nothing to compare
        }

        // All tracks in a segment should have the same real-time duration
        let first_secs = track_durations[0].2;
        let first_ceu = track_durations[0].3;
        for (track_type, track_id, duration_secs, ceu) in &track_durations[1..] {
            if (duration_secs - first_secs).abs() > TOLERANCE_SECONDS {
                // "151442 EU (6316.393 s)", or "6316.393 s" when the
                // Composition Edit Rate is unknown.
                let (this, first, delta) = match (ceu, first_ceu) {
                    (Some((n, d)), Some((fn_, fd))) => (
                        format!("{} EU ({:.3} s)", fmt_eu((*n, *d)), duration_secs),
                        format!("{} EU ({:.3} s)", fmt_eu((fn_, fd)), first_secs),
                        format!(", delta {} EU", fmt_eu((n * fd - fn_ * d, d * fd))),
                    ),
                    _ => (
                        format!("{duration_secs:.3} s"),
                        format!("{first_secs:.3} s"),
                        String::new(),
                    ),
                };
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_3::SegmentDuration,
                        seg_dur_ed,
                        format!(
                            "In segment {}, the {} track is not as long as the {} track.",
                            seg_idx + 1,
                            track_type,
                            track_durations[0].0,
                        ),
                    )
                    .with_detail(format!(
                        "Segment {}: {} track {} lasts {}, {} track {} lasts {}{}. All Virtual \
                         Tracks in a segment shall have equal duration.",
                        seg_urn,
                        track_type,
                        &track_id[..8.min(track_id.len())],
                        this,
                        track_durations[0].0,
                        &track_durations[0].1[..8.min(track_durations[0].1.len())],
                        first,
                        delta,
                    ))
                    .with_location(seg_loc.clone()),
                );
            }
        }
    }
}

/// ST 2067-3 §6.1.10.1 (2013, 2016, 2020): Every EssenceDescriptor in the EssenceDescriptorList shall be
/// referenced by at least one Resource's SourceEncoding element.
///
/// An ED that exists in the EDL but is not referenced by any Resource is a
/// "dangling" descriptor — it occupies space and implies metadata but has no
/// corresponding essence in the composition. ST 2067-3 forbids it.
fn validate_dangling_essence_descriptors(
    cpl: &CompositionPlaylist,
    cpl_ed: St2067_3Edition,
    issues: &mut Vec<ValidationIssue>,
) {
    let edl = match &cpl.essence_descriptor_list {
        Some(edl) => edl,
        None => return,
    };

    // The references of an incompletely read SequenceList are unknown; that
    // is reported as SequenceListUnreadable instead of guessing here.
    if cpl.extension_sequence_scan_error.is_some() {
        return;
    }

    // Collect the set of all SourceEncoding UUIDs referenced by any Resource,
    // Extension Sequences included (§6.9.3): a Sequence kind imferno does not
    // model still references its descriptors, also one that could not be
    // read as SequenceType (its recovered references).
    let referenced: HashSet<String> = cpl
        .segment_list
        .segments
        .iter()
        .flat_map(|segment| segment.sequence_list.possibly_referenced_source_encodings())
        .map(|se| se.to_string())
        .collect();
    let unrecovered: usize = cpl
        .segment_list
        .segments
        .iter()
        .flat_map(|segment| &segment.sequence_list.unreadable_extension_sequences)
        .map(|s| s.unrecovered_references)
        .sum();
    let note = if unrecovered > 0 {
        format!(
            "; {unrecovered} SourceEncoding/TrackFileId value(s) in Sequences that could not \
             be read as SequenceType are not UUIDs and could not be read as references"
        )
    } else {
        String::new()
    };

    // Any ED whose ID is not in the referenced set is dangling.
    for ed in &edl.essence_descriptors {
        let id = ed.id.to_string();
        if !referenced.contains(&id) {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_3::DanglingEssenceDescriptor,
                    cpl_ed,
                    "An EssenceDescriptor is not used by any Resource.",
                )
                .with_detail(format!(
                    "EssenceDescriptor {id} is in EssenceDescriptorList but no Resource's \
                     SourceEncoding references it{note}"
                ))
                .with_location(Location::cpl_element(
                    cpl.id,
                    format!("EssenceDescriptorList/EssenceDescriptor[Id={id}]"),
                )),
            );
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ST 2067-2 Core Constraints
// ─────────────────────────────────────────────────────────────────────────────

/// The Core Constraints of one ST 2067-2 edition, with the ST 2067-3 rules
/// of edition `cpl` when the registry sets it (pinned or resolved), else of
/// the edition [`cpl_edition_checked_with`] resolves for the CPL with this
/// validator's edition as evidence, not as a pin: the CPL namespace decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoreConstraints {
    /// ST 2067-2 edition.
    pub edition: St2067_2Edition,
    /// ST 2067-3 edition set by the registry (the caller's pin, or the
    /// resolution announced next to it); `None` resolves it per CPL with
    /// this validator's edition as evidence.
    pub cpl: Option<St2067_3Edition>,
}

impl ConstraintsValidator for CoreConstraints {
    fn spec_id(&self) -> &str {
        match self.edition {
            St2067_2Edition::V2013 => "ST 2067-2:2013",
            St2067_2Edition::V2016 => "ST 2067-2:2016",
            St2067_2Edition::V2020 => "ST 2067-2:2020",
        }
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        use crate::diagnostics::Edition;
        let mut issues = Vec::new();
        // Chosen by namespace (or used directly), the validator's own
        // edition is evidence for the ST 2067-3 edition, not a caller pin:
        // the CPL's namespace still decides.
        let cpl_ed = match self.cpl {
            Some(e) => e,
            None => {
                // Announce the choice (assumed / conflict) instead of
                // dropping it.
                let choice = cpl_edition_checked_with(cpl, Some(self.edition));
                issues.extend(notices_of(&choice).into_iter().map(|(rule, m)| {
                    ValidationIssue::from_notice(rule, ImfernoEdition::Current, &m)
                        .with_location(Location::new().with_cpl(cpl.id))
                }));
                choice.edition
            }
        };

        application_cpl_mismatch(cpl, self.edition, cpl_ed, &mut issues);
        validate_core_structure(cpl, self.edition, cpl_ed, &mut issues);

        // §6.8 (every edition): the File Descriptor of each Track File the
        // CPL references shall be mapped to an EssenceDescriptor, so the
        // EssenceDescriptorList is required once a Resource references a
        // Track File (in any Sequence, Extension Sequences included); ST
        // 2067-3 makes it optional otherwise. References recovered from
        // Sequences imferno could not read into its model do not count:
        // they suppress findings, never raise them. SourceEncoding references are
        // checked by the ST 2067-3 rules (cpl::validate).
        let references_track_files = cpl.segment_list.segments.iter().any(|segment| {
            let sl = &segment.sequence_list;
            !sl.referenced_track_file_ids().is_empty()
                || sl.marker_sequences.iter().any(|seq| {
                    seq.resource_list
                        .resources
                        .iter()
                        .any(|r| r.track_file_id.is_some())
                })
        });
        if cpl.essence_descriptor_list.is_none() && references_track_files {
            issues.push(
                ValidationIssue::from_rule(
                    &st2067_2::EssenceDescriptorList,
                    self.edition,
                    "The CPL has no EssenceDescriptorList, which is required once it references track files.",
                )
                .with_detail(format!("Required by ST 2067-2:{} §6.8", self.edition.label()))
                .with_location(Location::new().with_cpl(cpl.id)),
            );
        }

        // §6.8: "The entire File Descriptor structure ... shall be mapped"
        // to the EssenceDescriptor, and the File Descriptor's Essence
        // Container is Required (ST 377-1 Annex F.2): a mapped
        // ISXDDataEssenceDescriptor carries ContainerFormat.
        for ed in cpl
            .essence_descriptor_list
            .iter()
            .flat_map(|list| &list.essence_descriptors)
        {
            let Some(isxd) = ed.isxd_data_essence_descriptor.as_ref() else {
                continue;
            };
            if isxd
                .container_format
                .as_deref()
                .is_none_or(|ul| ul.trim().is_empty())
            {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::EssenceDescriptorContainerFormatMissing,
                        self.edition,
                        "An ISXD EssenceDescriptor has no Essence Container label (ContainerFormat).",
                    )
                    .with_detail(format!(
                        "EssenceDescriptor {}: the Essence Container UL is a Required File \
                         Descriptor item (ST 377-1 Annex F.2) that the mapping of the entire File \
                         Descriptor carries (ST 2067-2:{} §6.8).",
                        ed.id,
                        self.edition.label()
                    ))
                    .with_location(Location::new().with_cpl(cpl.id).with_path(format!(
                        "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/ISXDDataEssenceDescriptor",
                        ed.id
                    ))),

                );
            }
        }

        issues
    }
}

/// ST 2067-2:2020 Core Constraints ([`CoreConstraints`] with the CPL's own
/// ST 2067-3 edition: chosen by namespace or used directly, the validator's
/// edition is evidence for it, not a caller pin).
pub struct CoreConstraints2020;

impl ConstraintsValidator for CoreConstraints2020 {
    fn spec_id(&self) -> &str {
        "ST 2067-2:2020"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        CoreConstraints {
            edition: St2067_2Edition::V2020,
            cpl: None,
        }
        .validate_cpl(cpl)
    }
}

/// ST 2067-2:2016 Core Constraints ([`CoreConstraints`] with the CPL's own
/// ST 2067-3 edition: chosen by namespace or used directly, the validator's
/// edition is evidence for it, not a caller pin).
pub struct CoreConstraints2016;

impl ConstraintsValidator for CoreConstraints2016 {
    fn spec_id(&self) -> &str {
        "ST 2067-2:2016"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        CoreConstraints {
            edition: St2067_2Edition::V2016,
            cpl: None,
        }
        .validate_cpl(cpl)
    }
}

/// ST 2067-2:2013 Core Constraints ([`CoreConstraints`] with the CPL's own
/// ST 2067-3 edition: chosen by namespace or used directly, the validator's
/// edition is evidence for it, not a caller pin).
pub struct CoreConstraints2013;

impl ConstraintsValidator for CoreConstraints2013 {
    fn spec_id(&self) -> &str {
        "ST 2067-2:2013"
    }

    fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        CoreConstraints {
            edition: St2067_2Edition::V2013,
            cpl: None,
        }
        .validate_cpl(cpl)
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// Quantization — ST 2067-21:2023 Table 5 / Table 11 / Table 13
// ═════════════════════════════════════════════════════════════════════════════

/// Quantization system per ST 2067-21:2023 Table 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuantizationSystem {
    /// QE.1: Narrow range (BT.709/BT.601 quantization)
    /// R'G'B': D = INT((219 * X + 16) * 2^(n-8))
    Qe1,
    /// QE.2: Full range
    /// R'G'B': D = INT(X * (2^n - 1))
    Qe2,
}

/// Table 11: Component Max Ref and Component Min Ref values (RGBA).
///
/// Returns `(min_ref, max_ref)` for the given quantization system and bit depth.
pub fn component_ref_values(qe: QuantizationSystem, bit_depth: u32) -> Option<(u32, u32)> {
    match (qe, bit_depth) {
        // QE.1: narrow range
        (QuantizationSystem::Qe1, 8) => Some((16, 235)),
        (QuantizationSystem::Qe1, 10) => Some((64, 940)),
        (QuantizationSystem::Qe1, 12) => Some((256, 3760)),
        (QuantizationSystem::Qe1, 16) => Some((4096, 60160)),
        // QE.2: full range
        (QuantizationSystem::Qe2, 8) => Some((0, 255)),
        (QuantizationSystem::Qe2, 10) => Some((0, 1023)),
        (QuantizationSystem::Qe2, 12) => Some((0, 4095)),
        (QuantizationSystem::Qe2, 16) => Some((0, 65535)),
        _ => None,
    }
}

/// Table 13: Black Ref Level, White Ref Level, and Color Range (CDCI).
///
/// Returns `(black_ref, white_ref, color_range)` for the given color system and bit depth.
pub fn cdci_ref_values(color_sys: &ColorSystem, bit_depth: u32) -> Option<(u32, u32, u32)> {
    match (color_sys, bit_depth) {
        // COLOR.1, COLOR.2, COLOR.3
        (ColorSystem::Color1 | ColorSystem::Color2 | ColorSystem::Color3, 8) => {
            Some((16, 235, 225))
        }
        (ColorSystem::Color1 | ColorSystem::Color2 | ColorSystem::Color3, 10) => {
            Some((64, 940, 897))
        }
        (ColorSystem::Color1 | ColorSystem::Color2 | ColorSystem::Color3, 12) => {
            Some((256, 3760, 3585))
        }
        (ColorSystem::Color1 | ColorSystem::Color2 | ColorSystem::Color3, 16) => {
            Some((4096, 60160, 57345))
        }
        // COLOR.4
        (ColorSystem::Color4, 8) => Some((16, 235, 254)),
        (ColorSystem::Color4, 10) => Some((64, 940, 1013)),
        // COLOR.5, COLOR.7, COLOR.8
        (ColorSystem::Color5 | ColorSystem::Color7 | ColorSystem::Color8, 10) => {
            Some((64, 940, 897))
        }
        (ColorSystem::Color5 | ColorSystem::Color7 | ColorSystem::Color8, 12) => {
            Some((256, 3760, 3585))
        }
        (ColorSystem::Color5 | ColorSystem::Color7 | ColorSystem::Color8, 16) => {
            Some((4096, 60160, 57345))
        }
        _ => None,
    }
}

// Application Profile #2E (ST 2067-21) lives in `app2e.rs`.

// ═════════════════════════════════════════════════════════════════════════════
// Tests
// ═════════════════════════════════════════════════════════════════════════════

// ── FromStr / parse helper tests ─────────────────────────────────────────────

#[cfg(test)]
mod spec_target_tests {
    use super::*;

    #[test]
    fn core_spec_target_from_str_valid() {
        assert_eq!(
            "v2013".parse::<CoreSpecTarget>().unwrap(),
            CoreSpecTarget::St2067_2_2013
        );
        assert_eq!(
            "v2016".parse::<CoreSpecTarget>().unwrap(),
            CoreSpecTarget::St2067_2_2016
        );
        assert_eq!(
            "v2020".parse::<CoreSpecTarget>().unwrap(),
            CoreSpecTarget::St2067_2_2020
        );
    }

    #[test]
    fn core_spec_target_from_str_invalid() {
        assert!("v2099".parse::<CoreSpecTarget>().is_err());
        assert!("auto".parse::<CoreSpecTarget>().is_err());
        assert!("".parse::<CoreSpecTarget>().is_err());
    }

    #[test]
    fn app_spec_target_from_str_valid() {
        assert_eq!(
            "v2020".parse::<AppSpecTarget>().unwrap(),
            AppSpecTarget::St2067_21_2020
        );
        assert_eq!(
            "v2014".parse::<AppSpecTarget>().unwrap(),
            AppSpecTarget::St2067_21_2014
        );
        assert_eq!(
            "v2016".parse::<AppSpecTarget>().unwrap(),
            AppSpecTarget::St2067_21_2016
        );
        assert_eq!(
            "v2023".parse::<AppSpecTarget>().unwrap(),
            AppSpecTarget::St2067_21_2023
        );
        assert_eq!(
            "v2026".parse::<AppSpecTarget>().unwrap(),
            AppSpecTarget::St2067_21_2026
        );
    }

    #[test]
    fn app_spec_target_from_str_invalid() {
        assert!("none".parse::<AppSpecTarget>().is_err());
        assert!("garbage".parse::<AppSpecTarget>().is_err());
        // There is no 2021 edition of ST 2067-21 (the 2023 edition's
        // ApplicationIdentification value merely ends in /2021).
        assert!("v2021".parse::<AppSpecTarget>().is_err());
    }

    #[test]
    fn parse_core_spec_target_auto() {
        assert_eq!(parse_core_spec_target("auto").unwrap(), None);
    }

    #[test]
    fn parse_core_spec_target_specific() {
        assert_eq!(
            parse_core_spec_target("v2020").unwrap(),
            Some(CoreSpecTarget::St2067_2_2020),
        );
    }

    #[test]
    fn parse_app_spec_targets_auto() {
        assert_eq!(parse_app_spec_targets("auto").unwrap(), None);
    }

    #[test]
    fn parse_app_spec_targets_none() {
        assert_eq!(parse_app_spec_targets("none").unwrap(), Some(vec![]));
    }

    #[test]
    fn parse_app_spec_targets_specific() {
        assert_eq!(
            parse_app_spec_targets("v2023").unwrap(),
            Some(vec![AppSpecTarget::St2067_21_2023]),
        );
    }

    #[test]
    fn parse_app_spec_targets_invalid() {
        assert!(parse_app_spec_targets("garbage").is_err());
    }
}

/// The text of the ReferenceImageEditRate item inside the CPL
/// EssenceDescriptor whose Id is `id`, read from the CPL source: the parser
/// reads an unparseable value as absent, and the finding names it.
fn raw_reference_image_edit_rate(xml: &str, id: &str) -> Option<String> {
    const TAG: &str = "ReferenceImageEditRate>";
    let lower = xml.to_ascii_lowercase();
    let id = id.to_ascii_lowercase();
    let tag = TAG.to_ascii_lowercase();
    for (at, _) in lower.match_indices(&id) {
        let rest = &lower[at..];
        let end = rest.find("essencedescriptor>").unwrap_or(rest.len());
        let Some(open) = rest[..end].find(&tag) else {
            continue;
        };
        let start = at + open + tag.len();
        let len = xml[start..].find('<').unwrap_or(0);
        return Some(xml[start..start + len].trim().to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assetmap::ImfUuid;
    use crate::catalogue::st2067_21::{self, App2EEdition};
    use crate::cpl::CplNamespace;
    use crate::cpl::{
        CDCIDescriptor, CompositionTimecode, ContentKindElement, ContentMaturityRating,
        ContentMaturityRatingList, ContentVersion, ContentVersionList, DCTimedTextDescriptor,
        EssenceDescriptor, EssenceDescriptorList, ExtensionProperties, ForcedNarrativeSequence,
        HearingImpairedCaptionsSequence, LanguageList, LanguageString, Locale, LocaleList,
        MainAudioSequence, MainImageSequence, MarkerInfo, MarkerLabelElement, MarkerSequence,
        RGBADescriptor, RegionList, Resource, ResourceList, Segment, SegmentList, SequenceList,
        SubtitlesSequence, WAVEPCMDescriptor,
    };
    use crate::cpl::{ContentKind, EditRate, LanguageTag, MarkerLabel, VideoCodec};
    use crate::Severity;

    /// The finding names `s` in its code or (XSD findings) its element path.
    fn mentions(i: &ValidationIssue, s: &str) -> bool {
        i.code.contains(s) || i.location.path.as_deref().is_some_and(|p| p.contains(s))
    }

    /// ST 2067-21:2023 §7.1 Table 15 value.
    const APP2E_APPLICATION_IDENTIFICATION: &str = "http://www.smpte-ra.org/ns/2067-21/2021";

    // ── Helpers ──────────────────────────────────────────────────────────────

    fn uuid(n: u8) -> ImfUuid {
        ImfUuid::parse(&format!("00000000-0000-0000-0000-{:012}", n)).unwrap()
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

    fn make_resource(source_encoding: Option<ImfUuid>) -> Resource {
        Resource {
            id: uuid(99),
            annotation: None,
            edit_rate: None,
            intrinsic_duration: 100,
            entry_point: None,
            source_duration: None,
            source_encoding,
            track_file_id: Some(uuid(50)),
            repeat_count: None,
            key_id: None,
            hash: None,
            left_eye: None,
            right_eye: None,
            markers: vec![],
        }
    }

    fn minimal_cpl() -> CompositionPlaylist {
        CompositionPlaylist {
            namespace: CplNamespace::Smpte2067_3_2016,
            id: uuid(1),
            annotation: None,
            issue_date: "2024-01-01T00:00:00Z".to_string(),
            issuer: None,
            creator: None,
            content_originator: None,
            content_title: LanguageString {
                text: "Test".to_string(),
                language: Some(LanguageTag::new("en")),
            },
            content_kind: ContentKindElement::from(ContentKind::Feature),
            content_version_list: None,
            locale_list: None,
            essence_descriptor_list: None,
            edit_rate: None,
            total_running_time: None,
            extension_properties: None,
            composition_timecode: None,
            segment_list: SegmentList {
                segments: vec![Segment {
                    id: uuid(2),
                    sequence_list: empty_sequence_list(),
                }],
            },
            has_signer: false,
            has_signature: false,
            assetmap_asset_id: None,
            source_xml: None,
            extension_sequence_scan_error: None,
            not_utf8: false,
            utf16: false,
        }
    }

    fn cpl_with_cdci_descriptor(
        primaries: ColorPrimaries,
        transfer: TransferCharacteristic,
        coding_eq: CodingEquations,
        depth: u32,
    ) -> CompositionPlaylist {
        let ed_id = uuid(10);
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: None,
                cdci_descriptor: Some(CDCIDescriptor {
                    container_format: None,
                    instance_id: None,
                    stored_width: Some(1920),
                    stored_height: Some(1080),
                    display_width: Some(1920),
                    display_height: Some(1080),
                    sample_rate: Some(EditRate::new(24, 1)),
                    image_aspect_ratio: None,
                    color_primaries: Some(primaries),
                    transfer_characteristic: Some(transfer),
                    coding_equations: Some(coding_eq),
                    picture_compression: Some(VideoCodec::Jpeg2000Broadcast),
                    component_depth: Some(depth),
                    frame_layout: Some("FullFrame".to_string()),
                    display_f2_offset: None,
                    horizontal_subsampling: Some(2),
                    vertical_subsampling: Some(1),
                    color_siting: Some(0),
                    black_ref_level: Some(64),
                    white_ref_level: Some(940),
                    color_range: Some(897),
                    stored_f2_offset: None,
                    sampled_width: None,
                    sampled_height: None,
                    sampled_x_offset: None,
                    sampled_y_offset: None,
                    alpha_transparency: None,
                    image_alignment_offset: None,
                    image_start_offset: None,
                    image_end_offset: None,
                    field_dominance: None,
                    reversed_byte_order: None,
                    padding_bits: None,
                    alpha_sample_depth: None,
                    linked_track_id: None,
                    active_width: None,
                    active_height: None,
                    sub_descriptors: None,
                }),
                wave_pcm_descriptor: None,
                dc_timed_text_descriptor: None,
                iab_essence_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });
        let mut sl = empty_sequence_list();
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![make_resource(Some(ed_id))],
            },
        });
        sl.main_audio_sequences.push(MainAudioSequence {
            id: uuid(5),
            track_id: uuid(6),
            resource_list: ResourceList {
                resources: vec![make_resource(Some(uuid(11)))],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;
        cpl.essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors
            .push(EssenceDescriptor {
                id: uuid(11),
                rgba_descriptor: None,
                cdci_descriptor: None,
                wave_pcm_descriptor: Some(WAVEPCMDescriptor {
                    instance_id: None,
                    sample_rate: None,
                    audio_sample_rate: None,
                    channel_count: Some(6),
                    quantization_bits: Some(24),
                    linked_track_id: None,
                    reference_image_edit_rate: None,
                    reference_audio_alignment_level: None,
                    sub_descriptors: None,
                }),
                dc_timed_text_descriptor: None,
                iab_essence_descriptor: None,
                isxd_data_essence_descriptor: None,
            });
        cpl
    }

    fn cpl_with_rgba_descriptor(
        primaries: ColorPrimaries,
        transfer: TransferCharacteristic,
    ) -> CompositionPlaylist {
        let ed_id = uuid(10);
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: Some(RGBADescriptor {
                    signal_standard: None,
                    active_format_descriptor: None,
                    video_line_map: None,
                    container_format: None,
                    pixel_layout: None,
                    instance_id: None,
                    display_width: Some(1920),
                    display_height: Some(1080),
                    stored_width: Some(1920),
                    stored_height: Some(1080),
                    sample_rate: Some(EditRate::new(24, 1)),
                    image_aspect_ratio: None,
                    color_primaries: Some(primaries),
                    transfer_characteristic: Some(transfer),
                    coding_equations: None,
                    picture_compression: Some(VideoCodec::Jpeg2000Ht),
                    frame_layout: Some("FullFrame".to_string()),
                    display_f2_offset: None,
                    component_max_ref: Some(1023),
                    component_min_ref: Some(0),
                    scanning_direction: Some(
                        "ScanningDirection_LeftToRightTopToBottom".to_string(),
                    ),
                    stored_f2_offset: None,
                    sampled_width: None,
                    sampled_height: None,
                    sampled_x_offset: None,
                    sampled_y_offset: None,
                    alpha_transparency: None,
                    image_alignment_offset: None,
                    image_start_offset: None,
                    image_end_offset: None,
                    field_dominance: None,
                    alpha_max_ref: None,
                    alpha_min_ref: None,
                    palette: None,
                    palette_layout: None,
                    linked_track_id: None,
                    sub_descriptors: None,
                }),
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                dc_timed_text_descriptor: None,
                iab_essence_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });
        let mut sl = empty_sequence_list();
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![make_resource(Some(ed_id))],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;
        cpl
    }

    // ── Trait + Factory Tests ────────────────────────────────────────────────

    #[test]
    fn factory_returns_core_2020_for_namespace() {
        let v = get_validator("http://www.smpte-ra.org/ns/2067-2/2020");
        assert!(v.is_some());
        assert_eq!(v.unwrap().spec_id(), "ST 2067-2:2020");
    }

    #[test]
    fn factory_returns_core_2016_for_namespace() {
        let v = get_validator("http://www.smpte-ra.org/schemas/2067-2/2016");
        assert!(v.is_some());
        assert_eq!(v.unwrap().spec_id(), "ST 2067-2:2016");
    }

    #[test]
    fn factory_returns_core_2013_for_namespace() {
        let v = get_validator("http://www.smpte-ra.org/schemas/2067-2/2013");
        assert!(v.is_some());
        assert_eq!(v.unwrap().spec_id(), "ST 2067-2:2013");
    }

    #[test]
    fn factory_returns_app2e_for_2021_namespace() {
        let v = get_validator("http://www.smpte-ra.org/ns/2067-21/2021");
        assert!(v.is_some());
        assert_eq!(v.unwrap().spec_id(), "ST 2067-21:2023 (App2E)");
    }

    /// Each edition's own ApplicationIdentification value selects that
    /// edition: 2014 §7 Table 5 (p6), 2016 §7.1 Table 8 (p10), 2020 §7.1
    /// Table 15 (p17), 2023 §7.1 Table 15 (p20), 2026 §8.1 Figure 2.
    #[test]
    fn factory_routes_each_app2e_edition_uri_to_its_own_validator() {
        for (uri, spec_id) in [
            (
                "http://www.smpte-ra.org/schemas/2067-21/2014",
                "ST 2067-21:2014 (App2E)",
            ),
            (
                "http://www.smpte-ra.org/schemas/2067-21/2016",
                "ST 2067-21:2016 (App2E)",
            ),
            (
                "http://www.smpte-ra.org/ns/2067-21/2020",
                "ST 2067-21:2020 (App2E)",
            ),
            (
                "http://www.smpte-ra.org/ns/2067-21/2021",
                "ST 2067-21:2023 (App2E)",
            ),
            (
                "http://www.smpte-ra.org/ns/2067-21/5ED",
                "ST 2067-21:2026 (App2E)",
            ),
        ] {
            let v = get_validator(uri).unwrap_or_else(|| panic!("{uri} not routed"));
            assert_eq!(v.spec_id(), spec_id, "{uri}");
        }
    }

    /// No edition defines `.../schemas/2067-21/2015` or
    /// `.../ns/2067-21/2023`, so neither selects an App #2E validator.
    #[test]
    fn factory_does_not_route_app2e_uris_no_edition_defines() {
        for uri in [
            "http://www.smpte-ra.org/schemas/2067-21/2015",
            "http://www.smpte-ra.org/ns/2067-21/2023",
        ] {
            assert!(get_validator(uri).is_none(), "{uri} must not be routed");
        }
    }

    #[test]
    fn factory_returns_none_for_unknown() {
        assert!(get_validator("http://example.com/unknown").is_none());
    }

    #[test]
    fn registry_resolves_core_namespace() {
        let registry = BuiltinValidatorRegistry;
        let v = registry.resolve_namespace("http://www.smpte-ra.org/ns/2067-2/2020");
        assert!(v.is_some());
        assert_eq!(v.unwrap().spec_id(), "ST 2067-2:2020");
    }

    #[test]
    fn registry_returns_none_for_unknown_namespace() {
        let registry = BuiltinValidatorRegistry;
        assert!(registry
            .resolve_namespace("http://example.com/unknown")
            .is_none());
    }

    // `get_validators_for_cpl_returns_core_2020` was removed alongside
    // `CplNamespace::Smpte2067_3_2020`; the 2016 equivalent below now covers
    // the same dispatch path (minimal_cpl uses Smpte2067_3_2016).

    #[test]
    fn get_validators_for_cpl_returns_core_plus_app2e() {
        let mut cpl = minimal_cpl();
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some("http://www.smpte-ra.org/ns/2067-21/2021".to_string()),
            max_cll: None,
            max_fall: None,
        });
        let validators = get_validators_for_cpl(&cpl);
        assert_eq!(validators.len(), 2);
        // App #2E 2023 normatively references ST 2067-2:2020.
        assert_eq!(validators[0].spec_id(), "ST 2067-2:2020");
        assert_eq!(validators[1].spec_id(), "ST 2067-21:2023 (App2E)");
    }

    fn not_validated_issues(cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        validate_cpl(cpl)
            .into_iter()
            .filter(|i| i.code == "IMFERNO:Package/ApplicationProfileNotValidated")
            .collect()
    }

    fn with_app_id(app_id: Option<&str>) -> CompositionPlaylist {
        let mut cpl = minimal_cpl();
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: app_id.map(str::to_string),
            max_cll: None,
            max_fall: None,
        });
        cpl
    }

    /// The ST 2067-2 / ST 2067-3 editions the findings were reported for.
    fn editions_of(issues: &[ValidationIssue], spec: crate::diagnostics::Spec) -> Vec<String> {
        let mut v: Vec<String> = issues
            .iter()
            .filter(|i| i.spec == spec)
            .map(|i| i.edition.clone())
            .collect();
        v.sort();
        v.dedup();
        v
    }

    fn core_validator_count(validators: &[Box<dyn ConstraintsValidator>]) -> usize {
        validators
            .iter()
            .filter(|v| v.spec_id().starts_with("ST 2067-2:"))
            .count()
    }

    /// A Core Constraints URI in ApplicationIdentification adds no second
    /// Core Constraints validator: it is evidence for the one validator, so
    /// a caller pin wins over it and the choice is announced.
    #[test]
    fn core_uri_in_application_identification_respects_a_core_pin() {
        use crate::diagnostics::Spec;
        let mut cpl = with_app_id(Some("http://www.smpte-ra.org/ns/2067-2/2020"));
        // An ST 2067-3 finding, to see which ST 2067-3 edition ran.
        cpl.content_kind = ContentKindElement::from(ContentKind::Other("Banana".to_string()));
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
            core_spec: Some(CoreSpecTarget::St2067_2_2016),
            ..Default::default()
        });
        assert_eq!(core_validator_count(&registry.resolve_for_cpl(&cpl)), 1);
        let issues = validate_cpl_with_registry(&cpl, &registry);
        assert_eq!(
            editions_of(&issues, Spec::St2067_2),
            ["2016"],
            "{issues:#?}"
        );
        assert_eq!(
            editions_of(&issues, Spec::St2067_3),
            ["2016"],
            "{issues:#?}"
        );
        let pinned: Vec<String> = issues
            .iter()
            .filter(|i| i.is(&imferno::EditionPinned))
            .map(|i| i.full_text())
            .collect();
        assert!(
            pinned
                .iter()
                .any(|m| m.starts_with("ST 2067-2:2016 applied")
                    && m.contains("Against the pin, this CPL points to ST 2067-2:2020")),
            "{pinned:#?}"
        );
    }

    /// With only ST 2067-3 pinned, the Core Constraints edition follows the
    /// pin (ST 2067-3:2016 is cited by ST 2067-2:2016 only), announced with
    /// the listed Core Constraints URI as the evidence against it (review
    /// 2026-11 M26: pins narrow the other specs in every direction).
    #[test]
    fn core_uri_in_application_identification_under_a_cpl_pin() {
        use crate::diagnostics::Spec;
        let mut cpl = with_app_id(Some("http://www.smpte-ra.org/ns/2067-2/2020"));
        // An ST 2067-3 finding, to see which ST 2067-3 edition ran.
        cpl.content_kind = ContentKindElement::from(ContentKind::Other("Banana".to_string()));
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
            cpl_spec: Some(CplSpecTarget::St2067_3_2016),
            ..Default::default()
        });
        assert_eq!(core_validator_count(&registry.resolve_for_cpl(&cpl)), 1);
        let issues = validate_cpl_with_registry(&cpl, &registry);
        assert_eq!(
            editions_of(&issues, Spec::St2067_2),
            ["2016"],
            "{issues:#?}"
        );
        assert!(issues.iter().any(|i| {
            i.is(&imferno::EditionPinned)
            && i.message.starts_with(
                "ST 2067-2:2016 applied: follows from the ST 2067-3:2016 pin (cplSpec / --cpl-spec)"
            )
            && i.full_text()
                .contains("Against the pin, this CPL points to ST 2067-2:2020")
        }));
        assert_eq!(
            editions_of(&issues, Spec::St2067_3),
            ["2016"],
            "{issues:#?}"
        );
        assert!(issues.iter().any(|i| i.is(&imferno::EditionPinned)
            && i.message
                .starts_with("ST 2067-3:2016 applied: pinned by the caller")));
    }

    /// Unpinned: a 2013-namespace CPL listing the 2016 Core Constraints URI
    /// runs the 2013 rules once and reports the contradiction.
    #[test]
    fn core_uri_in_application_identification_unpinned_is_a_conflict() {
        use crate::diagnostics::Spec;
        let mut cpl = with_app_id(Some("http://www.smpte-ra.org/schemas/2067-2/2016"));
        cpl.namespace = CplNamespace::Smpte2067_3_2013;
        assert_eq!(core_validator_count(&get_validators_for_cpl(&cpl)), 1);
        let issues = validate_cpl(&cpl);
        assert_eq!(
            editions_of(&issues, Spec::St2067_2),
            ["2013"],
            "{issues:#?}"
        );
        assert!(
            issues.iter().any(
                |i| i.is(&imferno::EditionConflict) && i.full_text().contains("ST 2067-2:2016")
            ),
            "{issues:#?}"
        );
    }

    /// A Core Constraints URI in the ApplicationIdentification adds no
    /// validator: it is evidence for the one Core Constraints edition. A
    /// CoreConstraints validator used directly is no caller pin either: its
    /// edition is evidence for ST 2067-3. Either way the CPL's namespace
    /// decides (2013 namespace → ST 2067-3:2013) and the contradiction is
    /// reported as an EditionConflict.
    #[test]
    fn a_core_validator_by_namespace_is_evidence_not_a_pin() {
        let mut cpl = with_app_id(Some("http://www.smpte-ra.org/schemas/2067-2/2016"));
        cpl.namespace = CplNamespace::Smpte2067_3_2013;
        cpl.content_kind = ContentKindElement::from(ContentKind::Other("Banana".to_string()));
        for issues in [validate_cpl(&cpl), CoreConstraints2016.validate_cpl(&cpl)] {
            let st3: Vec<_> = issues
                .iter()
                .filter(|i| i.spec == crate::diagnostics::Spec::St2067_3)
                .collect();
            assert!(!st3.is_empty(), "{issues:#?}");
            for i in st3 {
                assert_eq!(i.edition, "2013", "{}", i.code);
            }
            assert!(!issues.iter().any(|i| i.is(&imferno::EditionPinned)));
            assert!(
                issues.iter().any(|i| i.is(&imferno::EditionConflict)),
                "the namespace-vs-evidence contradiction is reported: {issues:#?}"
            );
        }
    }

    /// A Core Constraints URI in an `application_identification_uris`
    /// selection is not applied (no validator, no pin, no evidence): reported
    /// once, naming the options that do pin the core edition.
    #[test]
    fn a_core_uri_in_application_identification_uris_is_reported() {
        let cpl = minimal_cpl();
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
            application_identification_uris: Some(vec![
                "http://www.smpte-ra.org/schemas/2067-2/2016".to_string(),
            ]),
            ..Default::default()
        });
        let issues = validate_cpl_with_registry(&cpl, &registry);
        let n: Vec<_> = issues
            .iter()
            .filter(|i| i.is(&imferno::PinNotApplied))
            .collect();
        assert_eq!(n.len(), 1, "{issues:#?}");
        assert!(
            n[0].message.contains("application_identification_uris"),
            "{}",
            n[0].message
        );
        // What to do is the suggestion; the detail is only the evidence.
        let suggestion = n[0].suggestion.as_deref().unwrap_or_default();
        assert!(
            suggestion.contains("coreSpec / --core-spec")
                && suggestion.contains("core_namespace_uri"),
            "{suggestion}"
        );
        assert!(
            n[0].detail
                .as_deref()
                .is_some_and(|d| !d.contains("coreSpec")),
            "{:?}",
            n[0].detail
        );
    }

    /// A pin that is not applied is reported for a non-IMF CPL too.
    #[test]
    fn pin_not_applied_is_reported_for_a_non_imf_cpl() {
        let mut cpl = minimal_cpl();
        cpl.namespace = CplNamespace::Dci429_7;
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
            core_namespace_uri: Some("urn:example".into()),
            ..Default::default()
        });
        let issues = validate_cpl_with_registry(&cpl, &registry);
        assert_eq!(
            issues
                .iter()
                .filter(|i| i.is(&imferno::PinNotApplied))
                .count(),
            1,
            "{issues:#?}"
        );
    }

    /// A CPL whose application
    /// profile was not validated must say so instead of passing silently.
    #[test]
    fn missing_application_identification_is_reported() {
        for cpl in [minimal_cpl(), with_app_id(None), with_app_id(Some("  "))] {
            let issues = not_validated_issues(&cpl);
            assert_eq!(issues.len(), 1, "{issues:#?}");
            assert_eq!(issues[0].severity, Severity::Warning);
            assert!(issues[0]
                .full_text()
                .contains("does not name the application"));
        }
    }

    #[test]
    fn unrecognised_application_identification_is_reported_with_uri() {
        let issues = not_validated_issues(&with_app_id(Some("http://example.com/unknown-app")));
        assert_eq!(issues.len(), 1, "{issues:#?}");
        assert!(issues[0]
            .full_text()
            .contains("http://example.com/unknown-app"));
        assert!(issues[0]
            .full_text()
            .contains("Skipped the application rules"));

        // Partly recognised: the App #2E part runs, the rest is named.
        let issues = not_validated_issues(&with_app_id(Some(
            "http://www.smpte-ra.org/ns/2067-21/2021 http://example.com/unknown-app",
        )));
        assert_eq!(issues.len(), 1, "{issues:#?}");
        assert!(issues[0]
            .full_text()
            .contains("http://example.com/unknown-app"));
        assert!(!issues[0].full_text().contains("2067-21/2021"));
    }

    #[test]
    fn recognised_application_identification_is_not_reported() {
        let cpl = with_app_id(Some("http://www.smpte-ra.org/ns/2067-21/2021"));
        assert!(not_validated_issues(&cpl).is_empty());
    }

    /// Plug-in URIs (IAB, ISXD) are not application profiles: the plug-in
    /// validator runs, but the CPL still gets the notice.
    #[test]
    fn plugin_only_application_identification_is_reported() {
        for uri in [isxd::URI_2022, iab::URI_2019] {
            let cpl = with_app_id(Some(uri));
            let issues = not_validated_issues(&cpl);
            assert_eq!(issues.len(), 1, "{uri}: {issues:#?}");
            assert!(issues[0].full_text().contains(uri), "{}", issues[0].message);
            let ids: Vec<_> = get_validators_for_cpl(&cpl)
                .iter()
                .map(|v| v.spec_id().to_string())
                .collect();
            assert!(
                ids.iter()
                    .any(|id| id.contains("Plug-in") || id.contains("IAB")),
                "plug-in validator still runs: {ids:?}"
            );
        }
        // App profile plus plug-in: nothing to report.
        let cpl = with_app_id(Some(&format!(
            "http://www.smpte-ra.org/ns/2067-21/2021 {}",
            isxd::URI_2022
        )));
        assert!(not_validated_issues(&cpl).is_empty());
    }

    #[test]
    fn pinned_app_selection_does_not_report() {
        // The caller chose the app profiles (here: none), so nothing is
        // left unvalidated by imferno's choice.
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
            app_specs: Some(vec![]),
            ..Default::default()
        });
        let issues = validate_cpl_with_registry(&minimal_cpl(), &registry);
        assert!(!issues
            .iter()
            .any(|i| i.code == "IMFERNO:Package/ApplicationProfileNotValidated"));
        // Auto mode reports.
        let auto = ConfigurableValidatorRegistry::new(ValidatorSelection::default());
        let issues = validate_cpl_with_registry(&minimal_cpl(), &auto);
        assert!(issues
            .iter()
            .any(|i| i.code == "IMFERNO:Package/ApplicationProfileNotValidated"));
    }

    #[test]
    fn registry_resolve_for_cpl_handles_multiple_app_uris() {
        let mut cpl = minimal_cpl();
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some(
                "http://www.smpte-ra.org/ns/2067-21/2021 http://example.com/unknown".to_string(),
            ),
            max_cll: None,
            max_fall: None,
        });
        let registry = BuiltinValidatorRegistry;
        let validators = registry.resolve_for_cpl(&cpl);
        assert_eq!(validators.len(), 3);
        // App #2E 2023 normatively references ST 2067-2:2020.
        assert_eq!(validators[0].spec_id(), "ST 2067-2:2020");
        assert_eq!(validators[1].spec_id(), "ST 2067-21:2023 (App2E)");
        assert_eq!(
            validators[2].spec_id(),
            "imferno application-profile dispatch"
        );
    }

    #[test]
    fn registry_and_factory_have_same_resolution() {
        let mut cpl = minimal_cpl();
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some("http://www.smpte-ra.org/ns/2067-21/2021".to_string()),
            max_cll: None,
            max_fall: None,
        });

        let via_factory = get_validators_for_cpl(&cpl);
        let registry = BuiltinValidatorRegistry;
        let via_registry = registry.resolve_for_cpl(&cpl);

        let factory_ids: Vec<_> = via_factory
            .iter()
            .map(|v| v.spec_id().to_string())
            .collect();
        let registry_ids: Vec<_> = via_registry
            .iter()
            .map(|v| v.spec_id().to_string())
            .collect();
        assert_eq!(factory_ids, registry_ids);
    }

    #[test]
    fn configurable_registry_overrides_core_namespace_version() {
        let cpl = minimal_cpl();
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
            core_spec: Some(CoreSpecTarget::St2067_2_2016),
            ..Default::default()
        });

        let validators = registry.resolve_for_cpl(&cpl);
        assert_eq!(validators.len(), 2); // + no-AppId notice
        assert_eq!(
            validators[1].spec_id(),
            "imferno application-profile dispatch"
        );
        assert_eq!(validators[0].spec_id(), "ST 2067-2:2016");
    }

    #[test]
    fn configurable_registry_overrides_application_identification_uris() {
        let cpl = minimal_cpl();
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
            app_specs: Some(vec![AppSpecTarget::St2067_21_2023]),
            ..Default::default()
        });

        let validators = registry.resolve_for_cpl(&cpl);
        // The core edition comes from the CPL: nothing in it names one, so
        // the newest the 2016 namespace allows, announced.
        let ids: Vec<&str> = validators.iter().map(|v| v.spec_id()).collect();
        assert_eq!(ids, ["ST 2067-2:2020", "ST 2067-21:2023 (App2E)"]);
    }

    #[test]
    fn validate_cpl_with_registry_matches_manual_merge() {
        let mut cpl = minimal_cpl();
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some("http://www.smpte-ra.org/ns/2067-21/2021".to_string()),
            max_cll: None,
            max_fall: None,
        });

        let registry = BuiltinValidatorRegistry;
        let via_helper = validate_cpl_with_registry(&cpl, &registry);

        let validators = registry.resolve_for_cpl(&cpl);
        let mut manual = Vec::new();
        for v in &validators {
            manual.extend(v.validate_cpl(&cpl));
        }

        assert_eq!(via_helper.len(), manual.len());
    }

    // ── Registry auto-detection — older namespaces ───────────────────────────

    /// The 2016 CPL namespace is used by ST 2067-2:2016 and :2020; with
    /// nothing in the CPL naming one, the newest is applied and announced.
    #[test]
    fn get_validators_for_cpl_assumes_core_2020_for_a_bare_2016_namespace() {
        let mut cpl = minimal_cpl();
        cpl.namespace = CplNamespace::Smpte2067_3_2016;
        let validators = get_validators_for_cpl(&cpl);
        let ids: Vec<&str> = validators.iter().map(|v| v.spec_id()).collect();
        assert_eq!(
            ids,
            ["ST 2067-2:2020", "imferno application-profile dispatch"]
        );
        let notices = edition_notices(&validators[0].validate_cpl(&cpl));
        // ST 2067-2 and ST 2067-3 both share the 2016 namespace with 2020.
        assert_eq!(notices.len(), 2, "{notices:?}");
        for n in &notices {
            assert!(
                n.contains("http://www.smpte-ra.org/schemas/2067-3/2016"),
                "{n}"
            );
        }
        assert!(notices[0].contains("checked against ST 2067-2:2020"));
        assert!(notices[1].contains("checked against ST 2067-3:2020"));
    }

    fn edition_notices(issues: &[ValidationIssue]) -> Vec<String> {
        issues
            .iter()
            .filter(|i| i.is(&imferno::EditionAssumed))
            .map(|i| i.full_text())
            .collect()
    }

    /// App #2E 2016 references ST 2067-20:2016, which references
    /// ST 2067-2:2016: that names the edition.
    #[test]
    fn get_validators_for_cpl_returns_core_2016_for_app2e_2016() {
        let mut cpl = minimal_cpl();
        cpl.namespace = CplNamespace::Smpte2067_3_2016;
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some(
                "http://www.smpte-ra.org/schemas/2067-21/2016".to_string(),
            ),
            max_cll: None,
            max_fall: None,
        });
        let validators = get_validators_for_cpl(&cpl);
        assert_eq!(validators[0].spec_id(), "ST 2067-2:2016");
        // ST 2067-2:2016 cites ST 2067-3:2016: nothing is assumed.
        let notices = edition_notices(&validators[0].validate_cpl(&cpl));
        assert!(notices.is_empty(), "{notices:?}");
    }

    /// A pinned ST 2067-3 edition applies to the CPL rules, without a notice.
    #[test]
    fn configurable_registry_pins_the_cpl_edition() {
        let mut cpl = minimal_cpl();
        cpl.content_title.text = String::new();
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
            core_spec: Some(CoreSpecTarget::St2067_2_2020),
            cpl_spec: Some(CplSpecTarget::St2067_3_2016),
            ..Default::default()
        });
        let issues = validate_cpl_with_registry(&cpl, &registry);
        assert!(edition_notices(&issues).is_empty(), "{issues:#?}");
        assert!(issues
            .iter()
            .any(|i| i.code == "ST2067-3:2016:6.1.7/ContentTitleEmpty"));
    }

    /// ST 2067-3:2020 §6.11.1: two Resources may share an Id when they are
    /// identical; 2013 and 2016 require it to be unique.
    #[test]
    fn identical_resources_may_share_an_id_in_2020_only() {
        let mut cpl = cpl_with_image_and_audio(100, 192_000);
        // The same Resource as the image resource of the helper.
        let copy = Resource {
            id: uuid(50),
            annotation: None,
            edit_rate: None,
            intrinsic_duration: 100,
            entry_point: None,
            source_duration: Some(100),
            source_encoding: None,
            track_file_id: Some(uuid(60)),
            repeat_count: None,
            key_id: None,
            hash: None,
            left_eye: None,
            right_eye: None,
            markers: vec![],
        };
        let seq = &mut cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences[0];
        assert!(seq.resource_list.resources[0] == copy);
        seq.resource_list.resources.push(copy);
        let codes = |cpl: &CompositionPlaylist, ed| {
            let mut issues = Vec::new();
            validate_uuid_uniqueness(cpl, ed, &mut issues);
            issues.into_iter().map(|i| i.code).collect::<Vec<_>>()
        };
        assert!(codes(&cpl, St2067_3Edition::V2020).is_empty());
        assert_eq!(
            codes(&cpl, St2067_3Edition::V2016),
            ["ST2067-3:2016:6.11.1/UniqueResourceId"]
        );
        let seq = &mut cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences[0];
        seq.resource_list.resources[1].intrinsic_duration += 1;
        assert_eq!(
            codes(&cpl, St2067_3Edition::V2020),
            ["ST2067-3:2020:6.11.1/UniqueResourceId"]
        );
    }

    #[test]
    fn get_validators_for_cpl_returns_core_2013_for_2013_namespace() {
        let mut cpl = minimal_cpl();
        cpl.namespace = CplNamespace::Smpte2067_3_2013;
        let validators = get_validators_for_cpl(&cpl);
        assert_eq!(validators.len(), 2); // + no-AppId notice
        assert_eq!(
            validators[1].spec_id(),
            "imferno application-profile dispatch"
        );
        assert_eq!(validators[0].spec_id(), "ST 2067-2:2013");
    }

    #[test]
    fn non_imf_cpl_namespaces_are_bounced_without_other_rules() {
        // A DCI (ST 429-7) or unknown-namespace CPL is not an IMF CPL: one
        // finding, and no ST 2067-3, Core Constraints or application rules,
        // also when the core edition is pinned.
        for (ns, needle) in [
            (CplNamespace::Dci429_7, "D-Cinema ST 429-7"),
            (CplNamespace::Unknown("urn:example".into()), "urn:example"),
        ] {
            let mut cpl = minimal_cpl();
            cpl.namespace = ns;
            cpl.content_title.text = String::new(); // would be ContentTitleEmpty
            let pinned = ConfigurableValidatorRegistry::new(ValidatorSelection {
                core_spec: Some(CoreSpecTarget::St2067_2_2016),
                ..Default::default()
            });
            for issues in [
                validate_cpl(&cpl),
                validate_cpl_with_registry(&cpl, &pinned),
            ] {
                let bounce: Vec<_> = issues
                    .iter()
                    .filter(|i| i.is(&st2067_2::NotImfCompositionPlaylist))
                    .collect();
                assert_eq!(bounce.len(), 1, "{issues:#?}");
                assert_eq!(bounce[0].severity, crate::diagnostics::Severity::Error);
                assert!(
                    bounce[0].full_text().contains(needle),
                    "{}",
                    bounce[0].message
                );
                assert!(
                    issues
                        .iter()
                        .all(|i| i.is(&st2067_2::NotImfCompositionPlaylist)
                            || i.is(&imferno::EditionAssumed)
                            || i.is(&imferno::EditionPinned)),
                    "{issues:#?}"
                );
            }
        }
    }

    #[test]
    fn get_validators_for_cpl_auto_detects_old_style_app2e_2016_namespace() {
        // Old-style App2E URIs using the "schemas" path (pre-2020) should also resolve.
        let mut cpl = minimal_cpl();
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some(
                "http://www.smpte-ra.org/schemas/2067-21/2016".to_string(),
            ),
            max_cll: None,
            max_fall: None,
        });
        let validators = get_validators_for_cpl(&cpl);
        assert_eq!(validators.len(), 2);
        assert_eq!(validators[0].spec_id(), "ST 2067-2:2016");
        assert_eq!(validators[1].spec_id(), "ST 2067-21:2016 (App2E)");
    }

    #[test]
    fn configurable_registry_empty_app_specs_suppresses_app_profile() {
        // --app2e-spec none: empty vec means no app validators even if CPL declares one.
        let mut cpl = minimal_cpl();
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some("http://www.smpte-ra.org/ns/2067-21/2021".to_string()),
            max_cll: None,
            max_fall: None,
        });
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
            app_specs: Some(vec![]),
            ..Default::default()
        });
        let validators = registry.resolve_for_cpl(&cpl);
        assert_eq!(
            validators.len(),
            1,
            "empty app_specs should suppress app profile"
        );
        // The CPL's App #2E 2023 identification still selects ST 2067-2:2020
        // as its core edition.
        assert_eq!(validators[0].spec_id(), "ST 2067-2:2020");
    }

    #[test]
    fn configurable_registry_raw_string_core_uri_override() {
        // Raw string URI override for callers that need to target an unlisted namespace.
        let mut cpl = minimal_cpl();
        cpl.namespace = CplNamespace::Smpte2067_3_2016;
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
            core_namespace_uri: Some("http://www.smpte-ra.org/schemas/2067-2/2016".to_string()),
            ..Default::default()
        });
        let validators = registry.resolve_for_cpl(&cpl);
        assert_eq!(validators.len(), 2); // + no-AppId notice
        assert_eq!(
            validators[1].spec_id(),
            "imferno application-profile dispatch"
        );
        assert_eq!(validators[0].spec_id(), "ST 2067-2:2016");
    }

    #[test]
    fn configurable_registry_raw_string_app_uri_override() {
        let cpl = minimal_cpl();
        let registry = ConfigurableValidatorRegistry::new(ValidatorSelection {
            application_identification_uris: Some(vec![
                "http://www.smpte-ra.org/ns/2067-21/2021".to_string()
            ]),
            ..Default::default()
        });
        let validators = registry.resolve_for_cpl(&cpl);
        // The core edition comes from the CPL: nothing in it names one, so
        // the newest the 2016 namespace allows, announced.
        let ids: Vec<&str> = validators.iter().map(|v| v.spec_id()).collect();
        assert_eq!(ids, ["ST 2067-2:2020", "ST 2067-21:2023 (App2E)"]);
    }

    // ── ColorSystem Tests ────────────────────────────────────────────────────

    #[test]
    fn color_system_color1_bt601_625() {
        let cs = ColorSystem::from_components(
            &ColorPrimaries::Bt601_625,
            &TransferCharacteristic::Bt709,
            Some(&CodingEquations::Bt601),
        );
        assert_eq!(cs, Some(ColorSystem::Color1));
        assert!(!cs.unwrap().is_hdr());
    }

    #[test]
    fn color_system_color2_bt601_525() {
        let cs = ColorSystem::from_components(
            &ColorPrimaries::Bt601_525,
            &TransferCharacteristic::Bt709,
            Some(&CodingEquations::Bt601),
        );
        assert_eq!(cs, Some(ColorSystem::Color2));
    }

    #[test]
    fn color_system_color3_bt709() {
        let cs = ColorSystem::from_components(
            &ColorPrimaries::Bt709,
            &TransferCharacteristic::Bt709,
            Some(&CodingEquations::Bt709),
        );
        assert_eq!(cs, Some(ColorSystem::Color3));
        assert!(!cs.unwrap().is_hdr());
    }

    #[test]
    fn color_system_color4_xvycc() {
        let cs = ColorSystem::from_components(
            &ColorPrimaries::Bt709,
            &TransferCharacteristic::XvYcc709,
            Some(&CodingEquations::Bt709),
        );
        assert_eq!(cs, Some(ColorSystem::Color4));
    }

    #[test]
    fn color_system_color5_bt2020_sdr() {
        let cs = ColorSystem::from_components(
            &ColorPrimaries::Bt2020,
            &TransferCharacteristic::Bt2020,
            Some(&CodingEquations::Bt2020Ncl),
        );
        assert_eq!(cs, Some(ColorSystem::Color5));
        assert!(!cs.unwrap().is_hdr());
    }

    #[test]
    fn color_system_color6_p3_pq_rgb() {
        let cs = ColorSystem::from_components(
            &ColorPrimaries::P3D65,
            &TransferCharacteristic::PqSt2084,
            None,
        );
        assert_eq!(cs, Some(ColorSystem::Color6));
        assert!(cs.unwrap().is_hdr());
        assert!(cs.unwrap().requires_hdr_metadata());
    }

    #[test]
    fn color_system_color7_bt2020_pq() {
        let cs = ColorSystem::from_components(
            &ColorPrimaries::Bt2020,
            &TransferCharacteristic::PqSt2084,
            Some(&CodingEquations::Bt2020Ncl),
        );
        assert_eq!(cs, Some(ColorSystem::Color7));
        assert!(cs.unwrap().is_hdr());
        assert!(cs.unwrap().requires_hdr_metadata());
    }

    #[test]
    fn color_system_color8_hlg() {
        let cs = ColorSystem::from_components(
            &ColorPrimaries::Bt2020,
            &TransferCharacteristic::Hlg,
            Some(&CodingEquations::Bt2020Ncl),
        );
        assert_eq!(cs, Some(ColorSystem::Color8));
        assert!(cs.unwrap().is_hdr());
        assert!(!cs.unwrap().requires_hdr_metadata());
    }

    #[test]
    fn color_system_invalid_combination_returns_none() {
        // BT.709 primaries + PQ transfer + BT.601 coding = not a valid system
        let cs = ColorSystem::from_components(
            &ColorPrimaries::Bt709,
            &TransferCharacteristic::PqSt2084,
            Some(&CodingEquations::Bt601),
        );
        assert_eq!(cs, None);
    }

    // ── Core Constraints Tests ───────────────────────────────────────────────

    #[test]
    fn core_2020_requires_essence_descriptor_list() {
        let mut cpl = minimal_cpl(); // no EDL
                                     // §6.8 needs the EDL once a Resource references a Track File.
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![make_resource(None)],
                },
            });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        let edl_issues: Vec<_> = issues
            .iter()
            .filter(|i| mentions(i, "EssenceDescriptorList"))
            .collect();
        assert!(
            !edl_issues.is_empty(),
            "Should flag missing EssenceDescriptorList"
        );
    }

    #[test]
    fn core_2013_requires_essence_descriptor_list() {
        let mut cpl = minimal_cpl();
        cpl.namespace = CplNamespace::Smpte2067_3_2013;
        // Add a sequence so no "empty segment" error
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![make_resource(None)],
                },
            });
        let v = CoreConstraints2013;
        let issues = v.validate_cpl(&cpl);
        let edl_issues: Vec<_> = issues
            .iter()
            .filter(|i| mentions(i, "EssenceDescriptorList"))
            .collect();
        assert_eq!(
            edl_issues
                .iter()
                .map(|i| i.code.as_str())
                .collect::<Vec<_>>(),
            vec!["ST2067-2:2013:6.8/EssenceDescriptorList"],
            "ST 2067-2:2013 §6.8 requires the EssenceDescriptorList"
        );
    }

    /// ContentTitle is `dcml:UserTextType`, so the XSD permits the empty
    /// string; ST 2067-3 §6.1.7 ("shall contain a human-readable title")
    /// does not. Reported as ST2067-3/ContentTitleEmpty.
    #[test]
    fn core_flags_empty_content_title() {
        let mut cpl = minimal_cpl();
        cpl.content_title.text = "".to_string();
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "ContentTitle")),
            "Should flag empty ContentTitle"
        );
    }

    /// XSD §57: `SegmentList` requires `Segment maxOccurs=unbounded`
    /// with default `minOccurs=1` — an empty SegmentList trips the
    /// schema-level validator (`ElementMissing/Segment`).
    #[test]
    fn core_flags_empty_segment_list() {
        let xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>2024-01-01T00:00:00Z</IssueDate>
            <ContentTitle>Test</ContentTitle>
            <EditRate>24 1</EditRate>
            <SegmentList/>
        </CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml).expect("should parse despite empty SegmentList");
        let issues = CoreConstraints2013.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "Segment")),
            "Empty SegmentList should be flagged: {:#?}",
            issues,
        );
    }

    /// The ST 2067-3 schema allows an empty SequenceList (`xs:any
    /// minOccurs=0`); ST 2067-2 §6.3.1 does not, since a Composition shall
    /// contain exactly one Main Image Virtual Track.
    #[test]
    fn core_flags_segment_with_no_sequences() {
        let cpl = minimal_cpl(); // has one segment with empty sequence list
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| i.is(&st2067_2::MainImageVirtualTrackCount)),
            "Should flag a Composition with no Main Image Virtual Track"
        );
    }

    #[test]
    fn core_2020_flags_unresolved_source_encoding() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        // Remove the audio descriptor to create a dangling SourceEncoding reference
        cpl.essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors
            .retain(|ed| ed.wave_pcm_descriptor.is_none());
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "SourceEncoding")),
            "Should flag unresolved SourceEncoding"
        );
    }

    // ── App2E Tests ──────────────────────────────────────────────────────────

    /// Add the ST 2067-21:2023 Table 15 ApplicationIdentification, which
    /// ST 2067-2 §6.1 requires, so "no errors" fixtures are conforming.
    fn with_app2e_app_id(mut cpl: CompositionPlaylist) -> CompositionPlaylist {
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some(APP2E_APPLICATION_IDENTIFICATION.to_string()),
            max_cll: None,
            max_fall: None,
        });
        cpl
    }

    #[test]
    fn app2e_validates_valid_color3_hd() {
        let cpl = with_app2e_app_id(cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        ));
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        // COLOR.3 with 10-bit J2K should have no App2E errors
        let errors: Vec<_> = issues
            .iter()
            .filter(|i| i.severity == Severity::Error || i.severity == Severity::Critical)
            .collect();
        assert!(
            errors.is_empty(),
            "Valid COLOR.3 HD should pass App2E: {:?}",
            errors
        );
    }

    #[test]
    fn app2e_flags_invalid_color_system() {
        // BT.709 primaries + PQ transfer + BT.601 coding = not a valid system
        let cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::PqSt2084,
            CodingEquations::Bt601,
            10,
        );
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2/ColorSystem")),
            "Should flag invalid color system combination"
        );
    }

    #[test]
    fn app2e_flags_non_j2k_codec() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        // Change codec to H.265
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.picture_compression = Some(VideoCodec::H265);
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2.5")),
            "Should flag non-JPEG-2000 codec"
        );
    }

    #[test]
    fn app2e_flags_invalid_bit_depth() {
        let cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            14, // Not an allowed depth
        );
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.4.1/ComponentDepth")),
            "Should flag invalid bit depth"
        );
    }

    #[test]
    fn app2e_notes_missing_hdr_metadata_for_pq() {
        // COLOR.7 (BT.2020 + PQ + BT.2020 NCL) — MaxCLL/MaxFALL are optional (0..1)
        // per ST 2067-21:2023 §7.5, so absence is Info, not Error.
        let cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt2020,
            TransferCharacteristic::PqSt2084,
            CodingEquations::Bt2020Ncl,
            10,
        );
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        let hdr_issues: Vec<_> = issues.iter().filter(|i| mentions(i, "7.5")).collect();
        assert!(
            !hdr_issues.is_empty(),
            "Should note absent MaxCLL/MaxFALL for PQ content"
        );
        assert!(
            hdr_issues.iter().all(|i| i.severity == Severity::Info),
            "Missing MaxCLL/MaxFALL should be Info, not Error (0..1 cardinality per §7.5)"
        );
    }

    #[test]
    fn app2e_passes_hdr_with_metadata() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt2020,
            TransferCharacteristic::PqSt2084,
            CodingEquations::Bt2020Ncl,
            10,
        );
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some("http://www.smpte-ra.org/ns/2067-21/2021".to_string()),
            max_cll: Some(1000),
            max_fall: Some(400),
        });
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "7.5")),
            "Should not flag HDR metadata when MaxCLL/MaxFALL are present"
        );
    }

    #[test]
    fn app2e_hlg_does_not_require_hdr_metadata() {
        // COLOR.8 (HLG) does NOT require MaxCLL/MaxFALL
        let cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt2020,
            TransferCharacteristic::Hlg,
            CodingEquations::Bt2020Ncl,
            10,
        );
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "8.3.3")),
            "HLG should not require MaxCLL/MaxFALL"
        );
    }

    /// COLOR.8 (BT.2020 / HLG) is added to ST 2067-21:2020 by Amendment
    /// 1:2020 (§3.2 Table 3, §3.3 6.2.2–6.2.4, p3–4) and is in the 2023
    /// Table 3 (p7). The 2020 validator applies the amendment, so both
    /// accept it.
    #[test]
    fn color8_is_accepted_by_app2e_2020_with_am1_and_2023() {
        let cdci = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt2020,
            TransferCharacteristic::Hlg,
            CodingEquations::Bt2020Ncl,
            10,
        );
        let rgba = cpl_with_rgba_descriptor(ColorPrimaries::Bt2020, TransferCharacteristic::Hlg);
        for cpl in [&cdci, &rgba] {
            for issues in [App2E2020.validate_cpl(cpl), App2E2023.validate_cpl(cpl)] {
                assert!(
                    !issues.iter().any(|i| i.code.ends_with("/ColorSystem")),
                    "COLOR.8 is permitted: {issues:#?}",
                );
            }
        }
    }

    #[test]
    fn app2e_flags_missing_color_primaries() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        // Remove color primaries
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.color_primaries = None;
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2.1/ColorPrimaries")),
            "Should flag missing ColorPrimaries"
        );
    }

    #[test]
    fn app2e_flags_heterogeneous_color_systems() {
        let ed_id_1 = uuid(10);
        let ed_id_2 = uuid(11);
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![
                // First descriptor: COLOR.3 (BT.709)
                EssenceDescriptor {
                    id: ed_id_1,
                    rgba_descriptor: None,
                    cdci_descriptor: Some(CDCIDescriptor {
                        container_format: None,
                        instance_id: None,
                        stored_width: Some(1920),
                        stored_height: Some(1080),
                        display_width: Some(1920),
                        display_height: Some(1080),
                        sample_rate: None,
                        image_aspect_ratio: None,
                        color_primaries: Some(ColorPrimaries::Bt709),
                        transfer_characteristic: Some(TransferCharacteristic::Bt709),
                        coding_equations: Some(CodingEquations::Bt709),
                        picture_compression: Some(VideoCodec::Jpeg2000),
                        component_depth: Some(10),
                        frame_layout: Some("FullFrame".to_string()),
                        display_f2_offset: None,
                        horizontal_subsampling: Some(2),
                        vertical_subsampling: Some(1),
                        color_siting: Some(0),
                        black_ref_level: Some(64),
                        white_ref_level: Some(940),
                        color_range: Some(897),
                        stored_f2_offset: None,
                        sampled_width: None,
                        sampled_height: None,
                        sampled_x_offset: None,
                        sampled_y_offset: None,
                        alpha_transparency: None,
                        image_alignment_offset: None,
                        image_start_offset: None,
                        image_end_offset: None,
                        field_dominance: None,
                        reversed_byte_order: None,
                        padding_bits: None,
                        alpha_sample_depth: None,
                        linked_track_id: None,
                        active_width: None,
                        active_height: None,
                        sub_descriptors: None,
                    }),
                    wave_pcm_descriptor: None,
                    dc_timed_text_descriptor: None,
                    iab_essence_descriptor: None,
                    isxd_data_essence_descriptor: None,
                },
                // Second descriptor: COLOR.5 (BT.2020 SDR)
                EssenceDescriptor {
                    id: ed_id_2,
                    rgba_descriptor: None,
                    cdci_descriptor: Some(CDCIDescriptor {
                        container_format: None,
                        instance_id: None,
                        stored_width: Some(3840),
                        stored_height: Some(2160),
                        display_width: Some(3840),
                        display_height: Some(2160),
                        sample_rate: None,
                        image_aspect_ratio: None,
                        color_primaries: Some(ColorPrimaries::Bt2020),
                        transfer_characteristic: Some(TransferCharacteristic::Bt2020),
                        coding_equations: Some(CodingEquations::Bt2020Ncl),
                        picture_compression: Some(VideoCodec::Jpeg2000),
                        component_depth: Some(10),
                        frame_layout: Some("FullFrame".to_string()),
                        display_f2_offset: None,
                        horizontal_subsampling: Some(2),
                        vertical_subsampling: Some(1),
                        color_siting: Some(0),
                        black_ref_level: Some(64),
                        white_ref_level: Some(940),
                        color_range: Some(897),
                        stored_f2_offset: None,
                        sampled_width: None,
                        sampled_height: None,
                        sampled_x_offset: None,
                        sampled_y_offset: None,
                        alpha_transparency: None,
                        image_alignment_offset: None,
                        image_start_offset: None,
                        image_end_offset: None,
                        field_dominance: None,
                        reversed_byte_order: None,
                        padding_bits: None,
                        alpha_sample_depth: None,
                        linked_track_id: None,
                        active_width: None,
                        active_height: None,
                        sub_descriptors: None,
                    }),
                    wave_pcm_descriptor: None,
                    dc_timed_text_descriptor: None,
                    iab_essence_descriptor: None,
                    isxd_data_essence_descriptor: None,
                },
            ],
        });
        let mut sl = empty_sequence_list();
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![make_resource(Some(ed_id_1))],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;

        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "7.2/HomogeneousImageEssence")),
            "Should flag heterogeneous color systems"
        );
    }

    // ── Integration: validate_cpl ────────────────────────────────────────────

    #[test]
    fn validate_cpl_dispatches_both_core_and_app2e() {
        let mut cpl = minimal_cpl(); // No EDL → core will flag it
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some("http://www.smpte-ra.org/ns/2067-21/2021".to_string()),
            max_cll: None,
            max_fall: None,
        });
        let validators = get_validators_for_cpl(&cpl);
        assert_eq!(validators.len(), 2, "Should dispatch both core and app2e");
        // App #2E 2023 normatively references ST 2067-2:2020.
        assert_eq!(validators[0].spec_id(), "ST 2067-2:2020");
        assert_eq!(validators[1].spec_id(), "ST 2067-21:2023 (App2E)");

        // validate_cpl should run both and merge issues
        let issues = validate_cpl(&cpl);
        let has_core = issues.iter().any(|i| i.code.starts_with("ST2067-2:2020:"));
        assert!(
            has_core,
            "Core validator should produce issues for CPL without EDL"
        );
    }

    #[test]
    fn color_system_display() {
        assert_eq!(
            ColorSystem::Color3.to_string(),
            "COLOR.3 (BT.709 / BT.709 / BT.709)"
        );
        assert_eq!(
            ColorSystem::Color7.to_string(),
            "COLOR.7 (BT.2020 / PQ / BT.2020 NCL)"
        );
    }

    #[test]
    fn app2e_validates_j2k_sub_with_all_table14_fields() {
        use crate::cpl::{
            J2CLayout, J2KExtendedCapabilities, JPEG2000SubDescriptor, RGBADescriptor,
            RGBALayoutComponent, VideoSubDescriptors,
        };

        let ed_id = uuid(10);
        let mut cpl = with_app2e_app_id(minimal_cpl());
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: Some(RGBADescriptor {
                    signal_standard: None,
                    active_format_descriptor: None,
                    video_line_map: None,
                    container_format: None,
                    pixel_layout: None,
                    instance_id: None,
                    display_width: Some(1920),
                    display_height: Some(1080),
                    stored_width: Some(1920),
                    stored_height: Some(1080),
                    sample_rate: Some(EditRate::new(24, 1)),
                    image_aspect_ratio: None,
                    color_primaries: Some(ColorPrimaries::P3D65),
                    transfer_characteristic: Some(TransferCharacteristic::PqSt2084),
                    coding_equations: None,
                    picture_compression: Some(VideoCodec::Jpeg2000Ht),
                    frame_layout: Some("FullFrame".to_string()),
                    display_f2_offset: None,
                    component_max_ref: Some(1023),
                    component_min_ref: Some(0),
                    scanning_direction: Some(
                        "ScanningDirection_LeftToRightTopToBottom".to_string(),
                    ),
                    stored_f2_offset: None,
                    sampled_width: None,
                    sampled_height: None,
                    sampled_x_offset: None,
                    sampled_y_offset: None,
                    alpha_transparency: None,
                    image_alignment_offset: None,
                    image_start_offset: None,
                    image_end_offset: None,
                    field_dominance: None,
                    alpha_max_ref: None,
                    alpha_min_ref: None,
                    palette: None,
                    palette_layout: None,
                    linked_track_id: None,
                    sub_descriptors: Some(VideoSubDescriptors {
                        container_constraints_sub_descriptor: None,
                        aces_picture_sub_descriptors: Vec::new(),
                        target_frame_sub_descriptors: Vec::new(),
                        phdr_metadata_track_sub_descriptor: None,
                        jpeg2000_sub_descriptor: Some(JPEG2000SubDescriptor {
                            instance_id: None,
                            rsiz: Some(16384), // HTJ2K
                            xsiz: Some(1920),
                            ysiz: Some(1080),
                            xo_siz: Some(0),
                            yo_siz: Some(0),
                            xt_siz: Some(1920),
                            yt_siz: Some(1080),
                            xto_siz: Some(0),
                            yto_siz: Some(0),
                            csiz: Some(3),
                            coding_style_default: Some("01020001".to_string()),
                            quantization_default: Some("2060".to_string()),
                            j2c_layout: Some(J2CLayout {
                                components: vec![
                                    RGBALayoutComponent {
                                        code: "CompRed".to_string(),
                                        component_size: 10,
                                    },
                                    RGBALayoutComponent {
                                        code: "CompGreen".to_string(),
                                        component_size: 10,
                                    },
                                    RGBALayoutComponent {
                                        code: "CompBlue".to_string(),
                                        component_size: 10,
                                    },
                                ],
                            }),
                            j2k_extended_capabilities: Some(J2KExtendedCapabilities {
                                pcap: Some(131072),
                                ccapi: None,
                            }),
                            picture_component_sizing: None,
                        }),
                    }),
                }),
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                dc_timed_text_descriptor: None,
                iab_essence_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });
        let mut sl = empty_sequence_list();
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![make_resource(Some(ed_id))],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;

        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        let errors: Vec<_> = issues
            .iter()
            .filter(|i| i.severity == Severity::Error || i.severity == Severity::Critical)
            .collect();
        assert!(
            errors.is_empty(),
            "Valid J2K sub descriptor should pass: {:?}",
            errors
        );
    }

    #[test]
    fn app2e_flags_j2k_missing_coding_style() {
        use crate::cpl::{
            J2CLayout, J2KExtendedCapabilities, JPEG2000SubDescriptor, RGBADescriptor,
            RGBALayoutComponent, VideoSubDescriptors,
        };

        let ed_id = uuid(10);
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: Some(RGBADescriptor {
                    signal_standard: None,
                    active_format_descriptor: None,
                    video_line_map: None,
                    container_format: None,
                    pixel_layout: None,
                    instance_id: None,
                    display_width: Some(1920),
                    display_height: Some(1080),
                    stored_width: Some(1920),
                    stored_height: Some(1080),
                    sample_rate: Some(EditRate::new(24, 1)),
                    image_aspect_ratio: None,
                    color_primaries: Some(ColorPrimaries::P3D65),
                    transfer_characteristic: Some(TransferCharacteristic::PqSt2084),
                    coding_equations: None,
                    picture_compression: Some(VideoCodec::Jpeg2000Ht),
                    frame_layout: Some("FullFrame".to_string()),
                    display_f2_offset: None,
                    component_max_ref: Some(1023),
                    component_min_ref: Some(0),
                    scanning_direction: Some(
                        "ScanningDirection_LeftToRightTopToBottom".to_string(),
                    ),
                    stored_f2_offset: None,
                    sampled_width: None,
                    sampled_height: None,
                    sampled_x_offset: None,
                    sampled_y_offset: None,
                    alpha_transparency: None,
                    image_alignment_offset: None,
                    image_start_offset: None,
                    image_end_offset: None,
                    field_dominance: None,
                    alpha_max_ref: None,
                    alpha_min_ref: None,
                    palette: None,
                    palette_layout: None,
                    linked_track_id: None,
                    sub_descriptors: Some(VideoSubDescriptors {
                        container_constraints_sub_descriptor: None,
                        aces_picture_sub_descriptors: Vec::new(),
                        target_frame_sub_descriptors: Vec::new(),
                        phdr_metadata_track_sub_descriptor: None,
                        jpeg2000_sub_descriptor: Some(JPEG2000SubDescriptor {
                            instance_id: None,
                            rsiz: Some(16384),
                            xsiz: Some(1920),
                            ysiz: Some(1080),
                            xo_siz: None,
                            yo_siz: None,
                            xt_siz: None,
                            yt_siz: None,
                            xto_siz: None,
                            yto_siz: None,
                            csiz: None,
                            coding_style_default: None, // Missing!
                            quantization_default: None,
                            j2c_layout: Some(J2CLayout {
                                components: vec![RGBALayoutComponent {
                                    code: "CompRed".to_string(),
                                    component_size: 10,
                                }],
                            }),
                            j2k_extended_capabilities: Some(J2KExtendedCapabilities {
                                pcap: Some(131072),
                                ccapi: None,
                            }),
                            picture_component_sizing: None,
                        }),
                    }),
                }),
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                dc_timed_text_descriptor: None,
                iab_essence_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });
        let mut sl = empty_sequence_list();
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![make_resource(Some(ed_id))],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;

        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.5.1/CodingStyle")),
            "Should flag missing CodingStyleDefault: {:#?}",
            issues
        );
    }

    #[test]
    fn app2e_flags_j2k_missing_j2c_layout() {
        use crate::cpl::{
            J2KExtendedCapabilities, JPEG2000SubDescriptor, RGBADescriptor, VideoSubDescriptors,
        };

        let ed_id = uuid(10);
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: Some(RGBADescriptor {
                    signal_standard: None,
                    active_format_descriptor: None,
                    video_line_map: None,
                    container_format: None,
                    pixel_layout: None,
                    instance_id: None,
                    display_width: Some(1920),
                    display_height: Some(1080),
                    stored_width: Some(1920),
                    stored_height: Some(1080),
                    sample_rate: Some(EditRate::new(24, 1)),
                    image_aspect_ratio: None,
                    color_primaries: Some(ColorPrimaries::P3D65),
                    transfer_characteristic: Some(TransferCharacteristic::PqSt2084),
                    coding_equations: None,
                    picture_compression: Some(VideoCodec::Jpeg2000Ht),
                    frame_layout: Some("FullFrame".to_string()),
                    display_f2_offset: None,
                    component_max_ref: Some(1023),
                    component_min_ref: Some(0),
                    scanning_direction: Some(
                        "ScanningDirection_LeftToRightTopToBottom".to_string(),
                    ),
                    stored_f2_offset: None,
                    sampled_width: None,
                    sampled_height: None,
                    sampled_x_offset: None,
                    sampled_y_offset: None,
                    alpha_transparency: None,
                    image_alignment_offset: None,
                    image_start_offset: None,
                    image_end_offset: None,
                    field_dominance: None,
                    alpha_max_ref: None,
                    alpha_min_ref: None,
                    palette: None,
                    palette_layout: None,
                    linked_track_id: None,
                    sub_descriptors: Some(VideoSubDescriptors {
                        container_constraints_sub_descriptor: None,
                        aces_picture_sub_descriptors: Vec::new(),
                        target_frame_sub_descriptors: Vec::new(),
                        phdr_metadata_track_sub_descriptor: None,
                        jpeg2000_sub_descriptor: Some(JPEG2000SubDescriptor {
                            instance_id: None,
                            rsiz: Some(16384),
                            xsiz: Some(1920),
                            ysiz: Some(1080),
                            xo_siz: None,
                            yo_siz: None,
                            xt_siz: None,
                            yt_siz: None,
                            xto_siz: None,
                            yto_siz: None,
                            csiz: None,
                            coding_style_default: Some("01020001".to_string()),
                            quantization_default: None,
                            j2c_layout: None, // Missing!
                            j2k_extended_capabilities: Some(J2KExtendedCapabilities {
                                pcap: Some(131072),
                                ccapi: None,
                            }),
                            picture_component_sizing: None,
                        }),
                    }),
                }),
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                dc_timed_text_descriptor: None,
                iab_essence_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });
        let mut sl = empty_sequence_list();
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![make_resource(Some(ed_id))],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;

        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.5.1/J2CLayout")),
            "Should flag missing J2CLayout: {:#?}",
            issues
        );
    }

    #[test]
    fn app2e_flags_j2k_missing_extended_capabilities_for_htj2k() {
        use crate::cpl::{
            J2CLayout, JPEG2000SubDescriptor, RGBADescriptor, RGBALayoutComponent,
            VideoSubDescriptors,
        };

        let ed_id = uuid(10);
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: Some(RGBADescriptor {
                    signal_standard: None,
                    active_format_descriptor: None,
                    video_line_map: None,
                    container_format: None,
                    pixel_layout: None,
                    instance_id: None,
                    display_width: Some(1920),
                    display_height: Some(1080),
                    stored_width: Some(1920),
                    stored_height: Some(1080),
                    sample_rate: Some(EditRate::new(24, 1)),
                    image_aspect_ratio: None,
                    color_primaries: Some(ColorPrimaries::P3D65),
                    transfer_characteristic: Some(TransferCharacteristic::PqSt2084),
                    coding_equations: None,
                    picture_compression: Some(VideoCodec::Jpeg2000Ht),
                    frame_layout: Some("FullFrame".to_string()),
                    display_f2_offset: None,
                    component_max_ref: Some(1023),
                    component_min_ref: Some(0),
                    scanning_direction: Some(
                        "ScanningDirection_LeftToRightTopToBottom".to_string(),
                    ),
                    stored_f2_offset: None,
                    sampled_width: None,
                    sampled_height: None,
                    sampled_x_offset: None,
                    sampled_y_offset: None,
                    alpha_transparency: None,
                    image_alignment_offset: None,
                    image_start_offset: None,
                    image_end_offset: None,
                    field_dominance: None,
                    alpha_max_ref: None,
                    alpha_min_ref: None,
                    palette: None,
                    palette_layout: None,
                    linked_track_id: None,
                    sub_descriptors: Some(VideoSubDescriptors {
                        container_constraints_sub_descriptor: None,
                        aces_picture_sub_descriptors: Vec::new(),
                        target_frame_sub_descriptors: Vec::new(),
                        phdr_metadata_track_sub_descriptor: None,
                        jpeg2000_sub_descriptor: Some(JPEG2000SubDescriptor {
                            instance_id: None,
                            rsiz: Some(16384), // HTJ2K = bit 14 set
                            xsiz: Some(1920),
                            ysiz: Some(1080),
                            xo_siz: None,
                            yo_siz: None,
                            xt_siz: None,
                            yt_siz: None,
                            xto_siz: None,
                            yto_siz: None,
                            csiz: None,
                            coding_style_default: Some("01020001".to_string()),
                            quantization_default: None,
                            j2c_layout: Some(J2CLayout {
                                components: vec![RGBALayoutComponent {
                                    code: "CompRed".to_string(),
                                    component_size: 10,
                                }],
                            }),
                            j2k_extended_capabilities: None, // Missing for HTJ2K!
                            picture_component_sizing: None,
                        }),
                    }),
                }),
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                dc_timed_text_descriptor: None,
                iab_essence_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });
        let mut sl = empty_sequence_list();
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![make_resource(Some(ed_id))],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;

        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "6.5.1/J2KExtendedCapabilities")),
            "Should flag missing J2KExtendedCapabilities for HTJ2K: {:#?}",
            issues
        );
    }

    #[test]
    fn app2e_warns_j2k_sub_descriptor_missing() {
        let cpl = cpl_with_rgba_descriptor(ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084);

        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);

        assert!(
            issues.iter().any(|i| {
                i.code.contains("6.5.1/Jpeg2000SubDescriptor") && i.severity == Severity::Warning
            }),
            "Should warn when JPEG2000SubDescriptor is missing: {:#?}",
            issues
        );
    }

    /// ST 2067-20 §6.1.2.4.1 on the CPL's copy of the descriptor, a
    /// warning in both editions.
    #[test]
    fn app2_warns_j2k_sub_descriptor_missing() {
        let cpl = cpl_with_rgba_descriptor(ColorPrimaries::Bt709, TransferCharacteristic::Bt709);
        for (issues, code) in [
            (
                App2_2013.validate_cpl(&cpl),
                "ST2067-20:2013:6.1.2.4.1/Jpeg2000SubDescriptor",
            ),
            (
                App2_2016.validate_cpl(&cpl),
                "ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptor",
            ),
        ] {
            assert!(
                issues
                    .iter()
                    .any(|i| i.code == code && i.severity == Severity::Warning),
                "{issues:#?}"
            );
        }
    }

    #[test]
    fn app2e_sampled_x_offset_non_zero() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.sampled_x_offset = Some(1);
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2.1/SampledXOffset")),
            "Should flag SampledXOffset != 0: {:#?}",
            issues
        );
    }

    // ── ST 2067-3 §7.2: Sequences in a Segment have the same duration ──────

    /// Composition at 24/1 with one Segment (Id uuid(70)) holding a
    /// MainImage resource of `image_eu` edit units at 24/1 and a MainAudio
    /// resource of `audio_samples` samples at 48000/1.
    fn cpl_with_image_and_audio(image_eu: u64, audio_samples: u64) -> CompositionPlaylist {
        let resource = |id: u8, edit_rate: Option<EditRate>, dur: u64| Resource {
            id: uuid(id),
            annotation: None,
            edit_rate,
            intrinsic_duration: dur,
            entry_point: None,
            source_duration: Some(dur),
            source_encoding: None,
            track_file_id: Some(uuid(id + 10)),
            repeat_count: None,
            key_id: None,
            hash: None,
            left_eye: None,
            right_eye: None,
            markers: vec![],
        };
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        let mut sl = empty_sequence_list();
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(30),
            track_id: uuid(40),
            resource_list: ResourceList {
                resources: vec![resource(50, None, image_eu)],
            },
        });
        sl.main_audio_sequences.push(MainAudioSequence {
            id: uuid(31),
            track_id: uuid(41),
            resource_list: ResourceList {
                resources: vec![resource(51, Some(EditRate::new(48000, 1)), audio_samples)],
            },
        });
        cpl.segment_list = SegmentList {
            segments: vec![Segment {
                id: uuid(70),
                sequence_list: sl,
            }],
        };
        cpl
    }

    fn segment_duration_issues(cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        validate_segment_track_durations(
            cpl,
            cpl_edition(cpl, &Pins::default()).edition,
            &mut issues,
        );
        issues
            .into_iter()
            .filter(|i| i.code.ends_with("/SegmentDuration"))
            .collect()
    }

    /// The SegmentDuration finding names the Segment by its Id as well as
    /// its ordinal, in the message and in the location.
    /// https://github.com/jpwesselink/imferno/issues/86
    #[test]
    fn segment_duration_names_segment_id() {
        let issues = segment_duration_issues(&cpl_with_image_and_audio(100, 192_000));
        assert_eq!(issues.len(), 1, "{issues:#?}");
        let seg_id = uuid(70).to_string();
        assert!(
            issues[0].message.starts_with("In segment 1,"),
            "{}",
            issues[0].message
        );
        assert!(
            issues[0]
                .full_text()
                .contains(&format!("Segment urn:uuid:{seg_id}:")),
            "{}",
            issues[0].full_text()
        );
        assert_eq!(issues[0].location.segment, Some(0));
        assert_eq!(
            issues[0].location.segment_id.as_deref(),
            Some(format!("urn:uuid:{seg_id}").as_str())
        );
    }

    /// The SegmentDuration finding gives both durations in Composition Edit
    /// Units next to seconds, and the difference in edit units.
    /// https://github.com/jpwesselink/imferno/issues/85
    #[test]
    fn segment_duration_reports_edit_units() {
        // 192000 samples at 48 kHz = 4 s = 96 EU at 24/1, against 100 EU.
        let issues = segment_duration_issues(&cpl_with_image_and_audio(100, 192_000));
        assert_eq!(issues.len(), 1, "{issues:#?}");
        let msg = &issues[0].full_text();
        assert!(msg.contains("lasts 96 EU (4.000 s)"), "{msg}");
        assert!(msg.contains("lasts 100 EU (4.167 s)"), "{msg}");
        assert!(msg.contains("delta -4 EU"), "{msg}");

        // 1000 samples = 0.5 EU: a non-integer count is shown as a decimal.
        let issues = segment_duration_issues(&cpl_with_image_and_audio(100, 193_000));
        assert!(
            issues[0].full_text().contains("lasts 96.5 EU"),
            "{issues:#?}"
        );
        assert!(
            issues[0].full_text().contains("delta -3.5 EU"),
            "{issues:#?}"
        );
    }

    /// Edit unit counts are shown exactly: never rounded to a whole number
    /// or to 3 decimals.
    #[test]
    fn edit_unit_counts_are_exact() {
        assert_eq!(fmt_eu((96, 1)), "96");
        assert_eq!(fmt_eu((193, 2)), "96.5");
        assert_eq!(fmt_eu((-7, 2)), "-3.5");
        // 100.9996: not "101".
        assert_eq!(fmt_eu((252_499, 2_500)), "100.9996");
        assert_eq!(fmt_eu((1, 3200)), "0.0003125");
        // A fraction whose decimals do not end.
        assert_eq!(fmt_eu((101_100, 1001)), "100 1000/1001");
        assert_eq!(fmt_eu((-1000, 1001)), "-1000/1001");
        assert_eq!(fmt_eu((4, -2)), "-2");
    }

    // ── §7.4 Segment Duration ──────────────────────────────────────────────

    /// Helper: build a CPL with audio at the given sample rate and composition edit rate,
    /// with a single segment containing a main image resource of the given duration.
    fn cpl_with_audio_and_segment_duration(
        audio_sample_rate: EditRate,
        composition_edit_rate: EditRate,
        segment_durations: &[u64],
    ) -> CompositionPlaylist {
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(composition_edit_rate);

        // Audio essence descriptor with the given sample rate.
        let audio_ed_id = uuid(20);
        let video_ed_id = uuid(10);

        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![
                EssenceDescriptor {
                    id: video_ed_id,
                    rgba_descriptor: None,
                    cdci_descriptor: None,
                    wave_pcm_descriptor: None,
                    dc_timed_text_descriptor: None,
                    iab_essence_descriptor: None,
                    isxd_data_essence_descriptor: None,
                },
                EssenceDescriptor {
                    id: audio_ed_id,
                    rgba_descriptor: None,
                    cdci_descriptor: None,
                    wave_pcm_descriptor: Some(WAVEPCMDescriptor {
                        instance_id: None,
                        sample_rate: None,
                        audio_sample_rate: Some(audio_sample_rate),
                        channel_count: Some(2),
                        quantization_bits: Some(24),
                        linked_track_id: None,
                        reference_image_edit_rate: None,
                        reference_audio_alignment_level: None,
                        sub_descriptors: None,
                    }),
                    dc_timed_text_descriptor: None,
                    iab_essence_descriptor: None,
                    isxd_data_essence_descriptor: None,
                },
            ],
        });

        let mut segments = Vec::new();
        for (i, &dur) in segment_durations.iter().enumerate() {
            let mut sl = empty_sequence_list();
            sl.main_image_sequences.push(MainImageSequence {
                id: uuid(30 + i as u8),
                track_id: uuid(40),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(50 + i as u8),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: dur,
                        entry_point: None,
                        source_duration: Some(dur),
                        source_encoding: Some(video_ed_id),
                        track_file_id: Some(uuid(60 + i as u8)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
            segments.push(Segment {
                id: uuid(70 + i as u8),
                sequence_list: sl,
            });
        }
        cpl.segment_list = SegmentList { segments };

        cpl
    }

    /// §7.4: 48kHz audio at 30000/1001 fps → 1601.6 samples/edit unit (non-integer).
    /// Segment duration of 7 edit units is not divisible by 5 → should flag.
    #[test]
    fn app2e_flags_segment_duration_not_multiple_of_5() {
        let cpl = cpl_with_audio_and_segment_duration(
            EditRate::new(48000, 1),    // 48kHz audio
            EditRate::new(30000, 1001), // 29.97 fps — 1601.6 samples/EU (non-integer)
            &[7],                       // 7 edit units, not divisible by 5
        );
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "7.4")),
            "Should flag segment duration not multiple of 5: {:#?}",
            issues
        );
    }

    /// Segment duration is the Sequence duration: per resource SourceDuration
    /// (default IntrinsicDuration - EntryPoint) x RepeatCount, summed
    /// over the Segment's resources.
    fn segment_issues_for_resource(
        intrinsic: u64,
        entry_point: Option<u64>,
        source_duration: Option<u64>,
        repeat_count: Option<u64>,
    ) -> usize {
        let mut cpl = cpl_with_audio_and_segment_duration(
            EditRate::new(48000, 1),
            EditRate::new(30000, 1001),
            &[intrinsic],
        );
        let r = &mut cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences[0]
            .resource_list
            .resources[0];
        r.entry_point = entry_point;
        r.source_duration = source_duration;
        r.repeat_count = repeat_count;
        App2E2023
            .validate_cpl(&cpl)
            .iter()
            .filter(|i| i.rule.0 == "ST2067-21/SegmentDurationMultiple")
            .count()
    }

    /// Hand check for imferno issue 88: 48 kHz at 24000/1001 is 2002
    /// samples per edit unit (an integer), so §7.4 does not apply and 3761
    /// or 2433 edit units are fine. At 30000/1001 (1601.6 samples per edit
    /// unit, 5 x 1601.6 = 8008) neither is a multiple of 5.
    #[test]
    fn app2e_segment_duration_hand_checks() {
        for (rate, durations, expected) in [
            (EditRate::new(24000, 1001), [3761, 2433], 0),
            (EditRate::new(30000, 1001), [3761, 2433], 2),
            (EditRate::new(30000, 1001), [3760, 2435], 0),
        ] {
            let cpl =
                cpl_with_audio_and_segment_duration(EditRate::new(48000, 1), rate, &durations);
            let issues: Vec<_> = App2E2023
                .validate_cpl(&cpl)
                .into_iter()
                .filter(|i| i.rule.0 == "ST2067-21/SegmentDurationMultiple")
                .collect();
            assert_eq!(
                issues.len(),
                expected,
                "{rate:?} {durations:?}: {issues:#?}"
            );
            if let Some(i) = issues.first() {
                assert!(
                    i.full_text().contains("1601.600 samples per edit unit"),
                    "{}",
                    i.message
                );
            }
        }
    }

    #[test]
    fn app2e_segment_duration_subtracts_entry_point() {
        // Intrinsic 12, EntryPoint 2, no SourceDuration: 10 edit units.
        assert_eq!(segment_issues_for_resource(12, Some(2), None, None), 0);
        // Intrinsic 10, EntryPoint 2: 8 edit units.
        assert_eq!(segment_issues_for_resource(10, Some(2), None, None), 1);
    }

    #[test]
    fn app2e_segment_duration_multiplies_repeat_count() {
        // SourceDuration 3 x RepeatCount 5 = 15.
        assert_eq!(segment_issues_for_resource(3, None, Some(3), Some(5)), 0);
        // SourceDuration 5 x RepeatCount 2 = 10, EntryPoint ignored when
        // SourceDuration is present.
        assert_eq!(segment_issues_for_resource(9, Some(4), Some(5), Some(2)), 0);
        // SourceDuration 4 x RepeatCount 2 = 8.
        assert_eq!(segment_issues_for_resource(4, None, Some(4), Some(2)), 1);
    }

    #[test]
    fn app2e_segment_duration_uses_one_sequence_not_the_sum() {
        // ST 2067-3: Sequences in a Segment share its duration, so the
        // Segment duration is one Sequence's, not the sum over Sequences.
        // Sequences of 6 and 4 sum to 10, but the Segment is 6 long.
        let mut cpl = cpl_with_audio_and_segment_duration(
            EditRate::new(48000, 1),
            EditRate::new(30000, 1001),
            &[6, 4],
        );
        let second = cpl.segment_list.segments.remove(1);
        let seq = second.sequence_list.main_image_sequences.into_iter().next();
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .extend(seq);
        let n = App2E2023
            .validate_cpl(&cpl)
            .iter()
            .filter(|i| i.rule.0 == "ST2067-21/SegmentDurationMultiple")
            .count();
        assert_eq!(n, 1);
    }

    /// §7.4: Same non-integer sample rate, but segment duration is 10 (multiple of 5) → pass.
    #[test]
    fn app2e_allows_segment_duration_multiple_of_5() {
        let cpl = cpl_with_audio_and_segment_duration(
            EditRate::new(48000, 1),    // 48kHz audio
            EditRate::new(30000, 1001), // 29.97 fps — non-integer samples/EU
            &[10],                      // 10 edit units, divisible by 5
        );
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "7.4")),
            "Should NOT flag segment duration that is a multiple of 5: {:#?}",
            issues
        );
    }

    /// §7.4: 48kHz audio at 24 fps → 2000 samples/edit unit (integer).
    /// Constraint does not apply, so any segment duration is fine.
    #[test]
    fn app2e_allows_any_duration_when_integer_samples() {
        let cpl = cpl_with_audio_and_segment_duration(
            EditRate::new(48000, 1), // 48kHz audio
            EditRate::new(24, 1),    // 24 fps — 2000 samples/EU (integer)
            &[7], // 7 edit units, not divisible by 5 — but constraint doesn't apply
        );
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "7.4")),
            "Should NOT flag when audio samples per EU is integer: {:#?}",
            issues
        );
    }

    /// §7.4: Multiple segments — one compliant, one not. Only the non-compliant one is flagged.
    #[test]
    fn app2e_flags_only_non_compliant_segments() {
        let cpl = cpl_with_audio_and_segment_duration(
            EditRate::new(48000, 1),    // 48kHz audio
            EditRate::new(30000, 1001), // 29.97 fps — non-integer
            &[10, 7, 15],               // 10=ok, 7=bad, 15=ok
        );
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        let seg_issues: Vec<_> = issues.iter().filter(|i| mentions(i, "7.4")).collect();
        assert_eq!(
            seg_issues.len(),
            1,
            "Should flag exactly 1 segment: {:#?}",
            seg_issues
        );
        assert!(
            seg_issues[0].full_text().contains("Segment 2"),
            "Should flag segment 2 (the one with duration 7): {}",
            seg_issues[0].message
        );
    }

    /// §7.4: 48kHz at 24000/1001 fps → 2002 samples/EU (integer). No constraint.
    #[test]
    fn app2e_allows_any_duration_at_23_976fps() {
        let cpl = cpl_with_audio_and_segment_duration(
            EditRate::new(48000, 1),    // 48kHz audio
            EditRate::new(24000, 1001), // 23.976 fps — 2002 samples/EU (integer)
            &[13],                      // Not divisible by 5, but constraint doesn't apply
        );
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "7.4")),
            "Should NOT flag at 23.976 fps (integer samples/EU): {:#?}",
            issues
        );
    }

    // ════════════════════════════════════════════════════════════════════════
    // Core constraints tests — resource & timeline validation (ST 2067-2)
    // ════════════════════════════════════════════════════════════════════════

    #[test]
    fn core_rejects_duplicate_segment_ids() {
        use crate::cpl::Segment;

        let mut cpl = minimal_cpl();
        // Add a second segment with the same ID as the first
        cpl.segment_list.segments.push(Segment {
            id: cpl.segment_list.segments[0].id,
            sequence_list: empty_sequence_list(),
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "UniqueSegmentId")),
            "Duplicate segment IDs should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_rejects_entry_plus_duration_exceeds_intrinsic() {
        let mut cpl = minimal_cpl();
        let ed_id = uuid(10);
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(99),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: Some(50),
                        source_duration: Some(60), // 50 + 60 = 110 > 100
                        source_encoding: Some(ed_id),
                        track_file_id: Some(uuid(50)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "ResourceDuration")),
            "EntryPoint + SourceDuration > IntrinsicDuration should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_valid_entry_plus_duration() {
        let mut cpl = minimal_cpl();
        let ed_id = uuid(10);
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(99),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: Some(50),
                        source_duration: Some(50), // 50 + 50 = 100 == IntrinsicDuration
                        source_encoding: Some(ed_id),
                        track_file_id: Some(uuid(50)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "ResourceDuration")),
            "Valid EntryPoint + SourceDuration should not be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_rejects_zero_repeat_count() {
        let mut cpl = minimal_cpl();
        let ed_id = uuid(10);
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(99),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: None,
                        source_encoding: Some(ed_id),
                        track_file_id: Some(uuid(50)),
                        repeat_count: Some(0), // Invalid!
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "RepeatCount")),
            "Zero RepeatCount should be flagged: {:#?}",
            issues,
        );
    }

    // ── A: SourceDuration 0 is permitted ─────────────────────────────────────

    /// ST 2067-3 §6.11.6 (2013, 2016 and 2020 alike) allows SourceDuration
    /// from 0 (zero) up to IntrinsicDuration - EntryPoint, and the XSD types
    /// it as xs:nonNegativeInteger. ST 2067-2 adds no lower bound. A
    /// zero-length Resource is therefore legal and must not be flagged.
    /// https://github.com/jpwesselink/imferno/issues/89
    #[test]
    fn core_accepts_zero_source_duration() {
        for edition in [
            &CoreConstraints2013 as &dyn ConstraintsValidator,
            &CoreConstraints2016,
            &CoreConstraints2020,
        ] {
            let mut cpl = minimal_cpl();
            let ed_id = uuid(10);
            cpl.segment_list.segments[0]
                .sequence_list
                .main_image_sequences
                .push(MainImageSequence {
                    id: uuid(3),
                    track_id: uuid(4),
                    resource_list: ResourceList {
                        resources: vec![Resource {
                            id: uuid(99),
                            annotation: None,
                            edit_rate: None,
                            intrinsic_duration: 24,
                            entry_point: None,
                            source_duration: Some(0),
                            source_encoding: Some(ed_id),
                            track_file_id: Some(uuid(50)),
                            repeat_count: None,
                            key_id: None,
                            hash: None,
                            left_eye: None,
                            right_eye: None,
                            markers: vec![],
                        }],
                    },
                });
            let issues = edition.validate_cpl(&cpl);
            assert!(
                !issues
                    .iter()
                    .any(|i| mentions(i, "SourceDuration") || i.code.contains("ResourceDuration")),
                "{}: SourceDuration 0 is allowed by ST 2067-3 6.11.6: {:#?}",
                edition.spec_id(),
                issues,
            );
        }
    }

    /// ST 2067-3 §6.1.10.1 requires each EssenceDescriptor to be referenced
    /// through its Id by at least one TrackFileResource. A Resource with
    /// SourceDuration 0 is still such a Resource, so the descriptor it
    /// references is not dangling. A descriptor nobody references is.
    /// https://github.com/jpwesselink/imferno/issues/82
    #[test]
    fn dangling_essence_descriptor_counts_zero_duration_resource_as_reference() {
        let empty_ed = |id| EssenceDescriptor {
            id,
            rgba_descriptor: None,
            cdci_descriptor: None,
            wave_pcm_descriptor: None,
            dc_timed_text_descriptor: None,
            iab_essence_descriptor: None,
            isxd_data_essence_descriptor: None,
        };
        let slate_ed = uuid(10);
        let unused_ed = uuid(11);
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![empty_ed(slate_ed), empty_ed(unused_ed)],
        });
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(99),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 24,
                        entry_point: None,
                        source_duration: Some(0),
                        source_encoding: Some(slate_ed),
                        track_file_id: Some(uuid(50)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        for edition in [
            &CoreConstraints2013 as &dyn ConstraintsValidator,
            &CoreConstraints2016,
            &CoreConstraints2020,
        ] {
            let dangling: Vec<_> = edition
                .validate_cpl(&cpl)
                .into_iter()
                .filter(|i| i.code.ends_with("/DanglingEssenceDescriptor"))
                .collect();
            assert_eq!(dangling.len(), 1, "{}: {dangling:#?}", edition.spec_id());
            assert!(
                dangling[0].full_text().contains(&unused_ed.to_string()),
                "{}: only the unreferenced descriptor is dangling: {dangling:#?}",
                edition.spec_id(),
            );
        }
    }

    #[test]
    fn core_accepts_nonzero_source_duration() {
        let mut cpl = minimal_cpl();
        let ed_id = uuid(10);
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(99),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: Some(50),
                        source_encoding: Some(ed_id),
                        track_file_id: Some(uuid(50)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "SourceDuration")),
            "Valid SourceDuration should not be flagged: {:#?}",
            issues,
        );
    }

    // ── B: EntryPoint < IntrinsicDuration ───────────────────────────────────

    #[test]
    fn core_entry_point_equal_to_intrinsic_is_allowed_greater_is_not() {
        let mut cpl = minimal_cpl();
        let ed_id = uuid(10);
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(99),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: Some(100), // Equal: SourceDuration 0, allowed (§6.11.6)
                        source_duration: None,
                        source_encoding: Some(ed_id),
                        track_file_id: Some(uuid(50)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| i.is(&st2067_3::EntryPoint)),
            "EntryPoint == IntrinsicDuration (SourceDuration 0) is allowed: {:#?}",
            issues,
        );
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences[0]
            .resource_list
            .resources[0]
            .entry_point = Some(101);
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| i.is(&st2067_3::EntryPoint)),
            "EntryPoint > IntrinsicDuration should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_entry_point_less_than_intrinsic() {
        let mut cpl = minimal_cpl();
        let ed_id = uuid(10);
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(99),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: Some(99), // Valid: 99 < 100
                        source_duration: Some(1),
                        source_encoding: Some(ed_id),
                        track_file_id: Some(uuid(50)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "EntryPoint")),
            "Valid EntryPoint should not be flagged: {:#?}",
            issues,
        );
    }

    // ── C: Duplicate TrackId within a segment ───────────────────────────────

    #[test]
    fn core_rejects_duplicate_track_id_within_segment() {
        let mut cpl = minimal_cpl();
        let ed_id = uuid(10);
        let shared_track_id = uuid(4);
        let make_seq = |seq_id: u8, res_id: u8| MainImageSequence {
            id: uuid(seq_id),
            track_id: shared_track_id,
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: uuid(res_id),
                    annotation: None,
                    edit_rate: None,
                    intrinsic_duration: 48,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: Some(ed_id),
                    track_file_id: Some(uuid(50)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        };
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(make_seq(3, 99));
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(make_seq(5, 98));
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "TrackIdNotUnique")),
            "Duplicate TrackId in same segment should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_same_track_id_in_different_segments() {
        let mut cpl = minimal_cpl();
        let ed_id = uuid(10);
        let shared_track_id = uuid(4);
        let make_res = |res_id: u8| Resource {
            id: uuid(res_id),
            annotation: None,
            edit_rate: None,
            intrinsic_duration: 48,
            entry_point: None,
            source_duration: None,
            source_encoding: Some(ed_id),
            track_file_id: Some(uuid(50)),
            repeat_count: None,
            key_id: None,
            hash: None,
            left_eye: None,
            right_eye: None,
            markers: vec![],
        };
        let mut sl1 = empty_sequence_list();
        sl1.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: shared_track_id,
            resource_list: ResourceList {
                resources: vec![make_res(99)],
            },
        });
        let mut sl2 = empty_sequence_list();
        sl2.main_image_sequences.push(MainImageSequence {
            id: uuid(7),
            track_id: shared_track_id,
            resource_list: ResourceList {
                resources: vec![make_res(98)],
            },
        });
        cpl.segment_list.segments = vec![
            Segment {
                id: uuid(2),
                sequence_list: sl1,
            },
            Segment {
                id: uuid(6),
                sequence_list: sl2,
            },
        ];
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "TrackIdNotUnique")),
            "Same TrackId in different segments (virtual track) should not be flagged: {:#?}",
            issues,
        );
    }

    // ── D: Locale tag validation at core level ───────────────────────────────

    #[test]
    fn core_warns_malformed_locale_language_tag() {
        let mut cpl = minimal_cpl();
        cpl.locale_list = Some(crate::cpl::LocaleList {
            locales: vec![crate::cpl::Locale {
                language_list: Some(crate::cpl::LanguageList {
                    languages: vec![crate::cpl::LanguageTag::new("123invalid")],
                }),
                region_list: None,
                content_maturity_rating_list: None,
            }],
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "LocaleLanguageTagInvalid")),
            "Malformed language tag should be flagged at core level: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_valid_locale() {
        let mut cpl = minimal_cpl();
        cpl.locale_list = Some(crate::cpl::LocaleList {
            locales: vec![crate::cpl::Locale {
                language_list: Some(crate::cpl::LanguageList {
                    languages: vec![
                        crate::cpl::LanguageTag::new("nl"),
                        crate::cpl::LanguageTag::new("en"),
                    ],
                }),
                region_list: Some(crate::cpl::RegionList {
                    regions: vec!["NL".to_string(), "US".to_string()],
                }),
                content_maturity_rating_list: None,
            }],
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "Locale")),
            "Valid locale should not be flagged: {:#?}",
            issues,
        );
    }

    // ── F: core_2016 requires EssenceDescriptorList ─────────────────────────

    #[test]
    fn core_2016_requires_essence_descriptor_list() {
        let mut cpl = minimal_cpl();
        cpl.namespace = CplNamespace::Smpte2067_3_2016;
        cpl.essence_descriptor_list = None; // Missing — 2016 requires it
                                            // §6.8 needs the EDL once a Resource references a Track File.
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![make_resource(None)],
                },
            });
        let issues = CoreConstraints2016.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "EssenceDescriptorList")),
            "ST 2067-2:2016 should require EssenceDescriptorList: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_2016_accepts_present_essence_descriptor_list() {
        let mut cpl = minimal_cpl();
        cpl.namespace = CplNamespace::Smpte2067_3_2016;
        // EDL must be present AND non-empty per XSD (minOccurs=1 on EssenceDescriptor)
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: uuid(99),
                rgba_descriptor: None,
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                dc_timed_text_descriptor: None,
                iab_essence_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });
        let issues = CoreConstraints2016.validate_cpl(&cpl);
        assert!(
            !issues
                .iter()
                .any(|i| i.code.contains("EssenceDescriptorList")),
            "Present non-empty EDL should not be flagged: {:#?}",
            issues,
        );
    }

    // ── H: ContentVersion.Id non-empty ──────────────────────────────────────

    #[test]
    fn core_flags_empty_content_version_id() {
        let mut cpl = minimal_cpl();
        cpl.content_version_list = Some(crate::cpl::ContentVersionList {
            content_versions: vec![crate::cpl::ContentVersion {
                id: "".to_string(),
                label_text: Some(crate::cpl::LanguageString {
                    text: "Version 1".to_string(),
                    language: None,
                }),
            }],
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "ContentVersionIdInvalid")),
            "Empty ContentVersion Id should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_nonempty_content_version_id() {
        let mut cpl = minimal_cpl();
        cpl.content_version_list = Some(crate::cpl::ContentVersionList {
            content_versions: vec![crate::cpl::ContentVersion {
                id: "urn:uuid:00000000-0000-0000-0000-000000000001".to_string(),
                label_text: Some(crate::cpl::LanguageString {
                    text: "Version 1".to_string(),
                    language: None,
                }),
            }],
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues
                .iter()
                .any(|i| mentions(i, "ContentVersionIdInvalid")),
            "Non-empty ContentVersion Id should not be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_rejects_missing_track_file_id() {
        let mut cpl = minimal_cpl();
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(99),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: None,
                        source_encoding: Some(uuid(10)),
                        track_file_id: None, // Missing!
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| i.is(&st2067_3::TrackFileId)),
            "Missing TrackFileId should be flagged: {:#?}",
            issues,
        );
    }

    /// ST 2067-3 §6.12 (2013, 2016, 2020): SourceEncoding is a required
    /// element of TrackFileResourceType (review H31, A2-7).
    #[test]
    fn core_rejects_missing_source_encoding() {
        let mut cpl = minimal_cpl();
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(99),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: None,
                        source_encoding: None, // Missing!
                        track_file_id: Some(uuid(11)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        let found: Vec<_> = issues
            .iter()
            .filter(|i| i.is(&st2067_3::SourceEncodingMissing))
            .collect();
        assert_eq!(found.len(), 1, "{issues:#?}");
        assert_eq!(found[0].clause, "6.12");
    }

    #[test]
    fn core_detects_virtual_track_discontinuity() {
        use crate::cpl::Segment;

        let mut cpl = minimal_cpl();
        let track_a = uuid(4);
        let track_b = uuid(5);

        // Segment 1: has track_a and track_b
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(10),
                track_id: track_a,
                resource_list: ResourceList {
                    resources: vec![make_resource(Some(uuid(20)))],
                },
            });
        cpl.segment_list.segments[0]
            .sequence_list
            .main_audio_sequences
            .push(MainAudioSequence {
                id: uuid(11),
                track_id: track_b,
                resource_list: ResourceList {
                    resources: vec![make_resource(Some(uuid(21)))],
                },
            });

        // Segment 2: only has track_a (track_b missing = discontinuity)
        cpl.segment_list.segments.push(Segment {
            id: uuid(30),
            sequence_list: SequenceList {
                main_image_sequences: vec![MainImageSequence {
                    id: uuid(12),
                    track_id: track_a,
                    resource_list: ResourceList {
                        resources: vec![make_resource(Some(uuid(22)))],
                    },
                }],
                main_audio_sequences: vec![],
                subtitles_sequences: vec![],
                hearing_impaired_captions_sequences: vec![],
                visually_impaired_text_sequences: vec![],
                commentary_sequences: vec![],
                karaoke_sequences: vec![],
                forced_narrative_sequences: vec![],
                marker_sequences: vec![],
                iab_sequences: vec![],
                isxd_sequences: vec![],
                extension_sequences: vec![],
                unreadable_extension_sequences: vec![],
            },
        });

        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "VirtualTrackContinuity")),
            "Missing virtual track in segment 2 should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_continuous_virtual_tracks() {
        use crate::cpl::Segment;

        let mut cpl = minimal_cpl();
        let track_a = uuid(4);

        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(10),
                track_id: track_a,
                resource_list: ResourceList {
                    resources: vec![make_resource(Some(uuid(20)))],
                },
            });

        // Segment 2: same track_a present
        cpl.segment_list.segments.push(Segment {
            id: uuid(30),
            sequence_list: SequenceList {
                main_image_sequences: vec![MainImageSequence {
                    id: uuid(12),
                    track_id: track_a,
                    resource_list: ResourceList {
                        resources: vec![make_resource(Some(uuid(22)))],
                    },
                }],
                main_audio_sequences: vec![],
                subtitles_sequences: vec![],
                hearing_impaired_captions_sequences: vec![],
                visually_impaired_text_sequences: vec![],
                commentary_sequences: vec![],
                karaoke_sequences: vec![],
                forced_narrative_sequences: vec![],
                marker_sequences: vec![],
                iab_sequences: vec![],
                isxd_sequences: vec![],
                extension_sequences: vec![],
                unreadable_extension_sequences: vec![],
            },
        });

        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "VirtualTrackContinuity")),
            "Continuous virtual tracks should not be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_detects_edit_rate_mismatch_in_virtual_track() {
        use crate::cpl::Segment;

        let mut cpl = minimal_cpl();
        let track_a = uuid(4);

        // Segment 1: resource at 24fps
        let mut res1 = make_resource(Some(uuid(20)));
        res1.id = uuid(91);
        res1.edit_rate = Some(EditRate::new(24, 1));

        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(10),
                track_id: track_a,
                resource_list: ResourceList {
                    resources: vec![res1],
                },
            });

        // Segment 2: same track, resource at 25fps (mismatch!)
        let mut res2 = make_resource(Some(uuid(22)));
        res2.id = uuid(92);
        res2.edit_rate = Some(EditRate::new(25, 1));

        cpl.segment_list.segments.push(Segment {
            id: uuid(30),
            sequence_list: SequenceList {
                main_image_sequences: vec![MainImageSequence {
                    id: uuid(12),
                    track_id: track_a,
                    resource_list: ResourceList {
                        resources: vec![res2],
                    },
                }],
                main_audio_sequences: vec![],
                subtitles_sequences: vec![],
                hearing_impaired_captions_sequences: vec![],
                visually_impaired_text_sequences: vec![],
                commentary_sequences: vec![],
                karaoke_sequences: vec![],
                forced_narrative_sequences: vec![],
                marker_sequences: vec![],
                iab_sequences: vec![],
                isxd_sequences: vec![],
                extension_sequences: vec![],
                unreadable_extension_sequences: vec![],
            },
        });

        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "VirtualTrackEditRate")),
            "Edit rate mismatch in virtual track should be flagged: {:#?}",
            issues,
        );
    }

    /// ST 2067-2:2020 §6.3.3: Timed Text resource edit rates may be any
    /// value (2013/2016 §6.3.3 set no edit-rate constraint on these tracks
    /// either), so mixed edit rates in a Subtitles / HearingImpairedCaptions /
    /// ForcedNarrative virtual track are not flagged.
    #[test]
    fn core_accepts_mixed_edit_rates_in_timed_text_virtual_track() {
        use crate::cpl::{
            ForcedNarrativeSequence, HearingImpairedCaptionsSequence, Segment, SubtitlesSequence,
        };

        let resource = |id: u8, er: u32| {
            let mut r = make_resource(None);
            r.id = uuid(id);
            r.edit_rate = Some(EditRate::new(er, 1));
            r
        };
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        let mut sl1 = empty_sequence_list();
        let mut sl2 = empty_sequence_list();
        sl1.subtitles_sequences.push(SubtitlesSequence {
            id: uuid(10),
            track_id: uuid(40),
            resource_list: ResourceList {
                resources: vec![resource(90, 24), resource(91, 1000)],
            },
        });
        sl2.subtitles_sequences.push(SubtitlesSequence {
            id: uuid(11),
            track_id: uuid(40),
            resource_list: ResourceList {
                resources: vec![resource(92, 25)],
            },
        });
        sl1.hearing_impaired_captions_sequences
            .push(HearingImpairedCaptionsSequence {
                id: uuid(12),
                track_id: uuid(41),
                resource_list: ResourceList {
                    resources: vec![resource(93, 24), resource(94, 30)],
                },
            });
        sl1.forced_narrative_sequences
            .push(ForcedNarrativeSequence {
                id: uuid(13),
                track_id: uuid(42),
                resource_list: ResourceList {
                    resources: vec![resource(95, 24), resource(96, 60)],
                },
            });
        cpl.segment_list.segments = vec![
            Segment {
                id: uuid(30),
                sequence_list: sl1,
            },
            Segment {
                id: uuid(31),
                sequence_list: sl2,
            },
        ];

        for issues in [
            CoreConstraints2013.validate_cpl(&cpl),
            CoreConstraints2016.validate_cpl(&cpl),
            CoreConstraints2020.validate_cpl(&cpl),
        ] {
            assert!(
                !issues.iter().any(|i| mentions(i, "VirtualTrackEditRate")),
                "Timed text edit rates must not be flagged: {:#?}",
                issues,
            );
        }
    }

    /// ST 2067-3 §6.9.3 / XSD: Resource EditRate is optional (minOccurs="0").
    /// Absent EditRate means "inherit the CPL's EditRate". A resource with no
    /// explicit EditRate in the same virtual track as resources with an explicit
    /// EditRate equal to the CPL's EditRate must NOT be flagged.
    #[test]
    fn core_accepts_absent_edit_rate_when_matches_cpl_rate() {
        use crate::cpl::Segment;

        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        let track_a = uuid(4);

        // Segment 1: resource with explicit 24fps (matches CPL)
        let mut res1 = make_resource(Some(uuid(20)));
        res1.id = uuid(91);
        res1.edit_rate = Some(EditRate::new(24, 1));

        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(10),
                track_id: track_a,
                resource_list: ResourceList {
                    resources: vec![res1],
                },
            });

        // Segment 2: same track, resource with NO explicit EditRate (inherits CPL 24fps)
        let mut res2 = make_resource(Some(uuid(22)));
        res2.id = uuid(92);
        res2.edit_rate = None;

        cpl.segment_list.segments.push(Segment {
            id: uuid(30),
            sequence_list: SequenceList {
                main_image_sequences: vec![MainImageSequence {
                    id: uuid(12),
                    track_id: track_a,
                    resource_list: ResourceList {
                        resources: vec![res2],
                    },
                }],
                main_audio_sequences: vec![],
                subtitles_sequences: vec![],
                hearing_impaired_captions_sequences: vec![],
                visually_impaired_text_sequences: vec![],
                commentary_sequences: vec![],
                karaoke_sequences: vec![],
                forced_narrative_sequences: vec![],
                marker_sequences: vec![],
                iab_sequences: vec![],
                isxd_sequences: vec![],
                extension_sequences: vec![],
                unreadable_extension_sequences: vec![],
            },
        });

        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "VirtualTrackEditRate")),
            "Absent EditRate matching CPL rate must not be flagged: {:#?}",
            issues,
        );
    }

    /// SegmentDuration normalization: audio at 48000/1 and video at 24/1 with
    /// the same real-time duration must NOT be flagged.
    ///
    /// ST 2067-3 §7.2 requires equal real-time duration across all virtual
    /// tracks in a segment, not equal raw frame counts.
    #[test]
    fn core_accepts_equal_real_time_duration_across_edit_rates() {
        let mut cpl = minimal_cpl();
        let mut sl = empty_sequence_list();
        let er_video = EditRate {
            numerator: 24,
            denominator: 1,
        };
        let er_audio = EditRate {
            numerator: 48_000,
            denominator: 1,
        };
        // Video: 240 frames at 24/1 = 10.0 s
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: uuid(20),
                    annotation: None,
                    edit_rate: Some(er_video),
                    intrinsic_duration: 240,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: None,
                    track_file_id: Some(uuid(50)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        // Audio: 480000 frames at 48000/1 = 10.0 s (same real time)
        sl.main_audio_sequences.push(MainAudioSequence {
            id: uuid(5),
            track_id: uuid(6),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: uuid(21),
                    annotation: None,
                    edit_rate: Some(er_audio),
                    intrinsic_duration: 480_000,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: None,
                    track_file_id: Some(uuid(51)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;

        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "SegmentDuration")),
            "Equal real-time duration across different edit rates must not be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_rejects_marker_offset_beyond_duration() {
        use crate::cpl::MarkerLabel;
        use crate::cpl::{MarkerInfo, MarkerLabelElement, MarkerSequence};

        let mut cpl = minimal_cpl();
        cpl.segment_list.segments[0]
            .sequence_list
            .marker_sequences
            .push(MarkerSequence {
                id: uuid(60),
                track_id: uuid(61),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(62),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: Some(10),
                        source_duration: Some(50),
                        source_encoding: None,
                        track_file_id: None,
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![MarkerInfo {
                            annotation: None,
                            label: MarkerLabelElement::from(MarkerLabel::Ffoc),
                            // ST 2067-3 §6.13 bounds Offset by IntrinsicDuration
                            // (100), not by SourceDuration.
                            offset: 120,
                        }],
                    }],
                },
            });

        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "MarkerOffset")),
            "Marker offset beyond resource duration should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_marker_at_valid_offset() {
        use crate::cpl::MarkerLabel;
        use crate::cpl::{MarkerInfo, MarkerLabelElement, MarkerSequence};

        let mut cpl = minimal_cpl();
        cpl.segment_list.segments[0]
            .sequence_list
            .marker_sequences
            .push(MarkerSequence {
                id: uuid(60),
                track_id: uuid(61),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(62),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: Some(100),
                        source_encoding: None,
                        track_file_id: None,
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![MarkerInfo {
                            annotation: None,
                            label: MarkerLabelElement::from(MarkerLabel::Ffoc),
                            offset: 0, // First frame — valid
                        }],
                    }],
                },
            });

        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "MarkerOffset")),
            "Marker at offset 0 should not be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_rejects_duplicate_essence_descriptor_ids() {
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![
                EssenceDescriptor {
                    id: uuid(10),
                    rgba_descriptor: None,
                    cdci_descriptor: None,
                    wave_pcm_descriptor: None,
                    dc_timed_text_descriptor: None,
                    iab_essence_descriptor: None,
                    isxd_data_essence_descriptor: None,
                },
                EssenceDescriptor {
                    id: uuid(10), // Duplicate!
                    rgba_descriptor: None,
                    cdci_descriptor: None,
                    wave_pcm_descriptor: None,
                    dc_timed_text_descriptor: None,
                    iab_essence_descriptor: None,
                    isxd_data_essence_descriptor: None,
                },
            ],
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "UniqueEssenceDescriptorId")),
            "Duplicate EssenceDescriptor IDs should be flagged: {:#?}",
            issues,
        );
    }

    // ════════════════════════════════════════════════════════════════════════
    // Segment track duration consistency tests
    // ════════════════════════════════════════════════════════════════════════

    #[test]
    fn core_accepts_equal_track_durations_in_segment() {
        let mut cpl = minimal_cpl();
        let mut sl = empty_sequence_list();
        // Video: 100 frames
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: uuid(20),
                    annotation: None,
                    edit_rate: None,
                    intrinsic_duration: 100,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: None,
                    track_file_id: Some(uuid(50)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        // Audio: also 100 frames
        sl.main_audio_sequences.push(MainAudioSequence {
            id: uuid(5),
            track_id: uuid(6),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: uuid(21),
                    annotation: None,
                    edit_rate: None,
                    intrinsic_duration: 100,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: None,
                    track_file_id: Some(uuid(51)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;

        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "SegmentDuration")),
            "Equal durations should not produce duration mismatch: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_detects_mismatched_track_durations_in_segment() {
        let mut cpl = minimal_cpl();
        let mut sl = empty_sequence_list();
        let er_video = EditRate {
            numerator: 24,
            denominator: 1,
        };
        let er_audio = EditRate {
            numerator: 48000,
            denominator: 1,
        };
        // Video: 100 frames at 24/1 = ~4.167 s
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: uuid(20),
                    annotation: None,
                    edit_rate: Some(er_video),
                    intrinsic_duration: 100,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: None,
                    track_file_id: Some(uuid(50)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        // Audio: 96000 frames at 48000/1 = 2.0 s — genuinely different real-time duration
        sl.main_audio_sequences.push(MainAudioSequence {
            id: uuid(5),
            track_id: uuid(6),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: uuid(21),
                    annotation: None,
                    edit_rate: Some(er_audio),
                    intrinsic_duration: 96_000,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: None,
                    track_file_id: Some(uuid(51)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;

        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "SegmentDuration")),
            "Mismatched durations should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accounts_for_entry_point_and_source_duration() {
        let mut cpl = minimal_cpl();
        let mut sl = empty_sequence_list();
        // Video: intrinsic=200, entry=50, source=100 → effective = 100
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: uuid(20),
                    annotation: None,
                    edit_rate: None,
                    intrinsic_duration: 200,
                    entry_point: Some(50),
                    source_duration: Some(100),
                    source_encoding: None,
                    track_file_id: Some(uuid(50)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        // Audio: intrinsic=100 → effective = 100 (matches)
        sl.main_audio_sequences.push(MainAudioSequence {
            id: uuid(5),
            track_id: uuid(6),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: uuid(21),
                    annotation: None,
                    edit_rate: None,
                    intrinsic_duration: 100,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: None,
                    track_file_id: Some(uuid(51)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;

        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "SegmentDuration")),
            "Entry point + source duration should compute correct effective duration: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accounts_for_repeat_count_in_duration() {
        let mut cpl = minimal_cpl();
        let mut sl = empty_sequence_list();
        // Video: 50 × repeat 2 = 100
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: uuid(20),
                    annotation: None,
                    edit_rate: None,
                    intrinsic_duration: 50,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: None,
                    track_file_id: Some(uuid(50)),
                    repeat_count: Some(2),
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        // Audio: 100 (matches 50 × 2)
        sl.main_audio_sequences.push(MainAudioSequence {
            id: uuid(5),
            track_id: uuid(6),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: uuid(21),
                    annotation: None,
                    edit_rate: None,
                    intrinsic_duration: 100,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: None,
                    track_file_id: Some(uuid(51)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;

        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "SegmentDuration")),
            "RepeatCount should be factored into duration: {:#?}",
            issues,
        );
    }

    // ════════════════════════════════════════════════════════════════════════
    // Audio MCA validation tests
    // ════════════════════════════════════════════════════════════════════════

    fn cpl_with_audio(wave: WAVEPCMDescriptor) -> CompositionPlaylist {
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: uuid(10),
                rgba_descriptor: None,
                cdci_descriptor: None,
                wave_pcm_descriptor: Some(wave),
                dc_timed_text_descriptor: None,
                iab_essence_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });
        cpl
    }

    #[test]
    fn audio_warns_missing_mca_sub_descriptors() {
        let cpl = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: None,
            audio_sample_rate: Some(EditRate::new(48000, 1)),
            channel_count: Some(6),
            quantization_bits: Some(24),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: None, // Missing!
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "MCASubDescriptors")),
            "Missing MCA sub-descriptors should produce warning: {:#?}",
            issues,
        );
    }

    #[test]
    fn audio_warns_missing_soundfield_group() {
        use crate::cpl::AudioSubDescriptors;

        let cpl = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: None,
            audio_sample_rate: Some(EditRate::new(48000, 1)),
            channel_count: Some(6),
            quantization_bits: Some(24),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: Some(AudioSubDescriptors {
                soundfield_group_label_sub_descriptor: None, // Missing!
            }),
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "SoundfieldGroup")),
            "Missing soundfield group should produce warning: {:#?}",
            issues,
        );
    }

    /// An audio descriptor with neither AudioSampleRate nor SampleRate is
    /// reported.
    #[test]
    fn audio_descriptor_without_a_sample_rate_is_reported() {
        let cpl = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: None,
            audio_sample_rate: None,
            channel_count: Some(2),
            quantization_bits: Some(24),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: None,
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| i.is(&crate::catalogue::st2067_2::AudioSampleRate)),
            "{issues:#?}"
        );
    }

    /// A soundfield group label without an MCATagSymbol is reported.
    #[test]
    fn soundfield_group_without_mca_tag_symbol_is_reported() {
        use crate::cpl::{AudioSubDescriptors, SoundfieldGroupLabelSubDescriptor};

        let cpl = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: None,
            audio_sample_rate: Some(EditRate::new(48000, 1)),
            channel_count: Some(2),
            quantization_bits: Some(24),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: Some(AudioSubDescriptors {
                soundfield_group_label_sub_descriptor: Some(SoundfieldGroupLabelSubDescriptor {
                    mca_tag_symbol: None,
                    mca_tag_name: Some("Standard Stereo".to_string()),
                    mca_audio_content_kind: None,
                    rfc5646_spoken_language: None,
                }),
            }),
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| i.is(&crate::catalogue::st2067_2::MCATagSymbol)),
            "{issues:#?}"
        );
    }

    /// ST 2067-2 §5.3.6.6 (2013, 2016, 2020): not all channels of a
    /// soundfield group need be present in an Audio Track File, so fewer
    /// channels than the soundfield implies is not an error.
    #[test]
    fn audio_accepts_partial_soundfield_channel_count() {
        use crate::cpl::McaTagSymbol;
        use crate::cpl::{AudioSubDescriptors, SoundfieldGroupLabelSubDescriptor};

        let cpl = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: None,
            audio_sample_rate: Some(EditRate::new(48000, 1)),
            channel_count: Some(2), // subset of a 5.1 soundfield
            quantization_bits: Some(24),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: Some(AudioSubDescriptors {
                soundfield_group_label_sub_descriptor: Some(SoundfieldGroupLabelSubDescriptor {
                    mca_tag_symbol: Some(McaTagSymbol::Sg51), // 5.1 expects 6 channels
                    mca_tag_name: Some("5.1".to_string()),
                    mca_audio_content_kind: None,
                    rfc5646_spoken_language: None,
                }),
            }),
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "SoundfieldChannelCount")),
            "Partial soundfield (fewer channels) should not be flagged: {:#?}",
            issues,
        );
    }

    /// More channels than the soundfield group defines is still flagged.
    #[test]
    fn audio_flags_channel_count_exceeding_soundfield() {
        use crate::cpl::McaTagSymbol;
        use crate::cpl::{AudioSubDescriptors, SoundfieldGroupLabelSubDescriptor};

        let cpl = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: None,
            audio_sample_rate: Some(EditRate::new(48000, 1)),
            channel_count: Some(8),
            quantization_bits: Some(24),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: Some(AudioSubDescriptors {
                soundfield_group_label_sub_descriptor: Some(SoundfieldGroupLabelSubDescriptor {
                    mca_tag_symbol: Some(McaTagSymbol::Sg51),
                    mca_tag_name: Some("5.1".to_string()),
                    mca_audio_content_kind: None,
                    rfc5646_spoken_language: None,
                }),
            }),
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "SoundfieldChannelCount")),
            "8 channels under a 5.1 soundfield should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn audio_accepts_correct_51_channel_count() {
        use crate::cpl::McaTagSymbol;
        use crate::cpl::{AudioSubDescriptors, SoundfieldGroupLabelSubDescriptor};

        let cpl = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: None,
            audio_sample_rate: Some(EditRate::new(48000, 1)),
            channel_count: Some(6), // Correct for 5.1
            quantization_bits: Some(24),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: Some(AudioSubDescriptors {
                soundfield_group_label_sub_descriptor: Some(SoundfieldGroupLabelSubDescriptor {
                    mca_tag_symbol: Some(McaTagSymbol::Sg51),
                    mca_tag_name: Some("5.1".to_string()),
                    mca_audio_content_kind: None,
                    rfc5646_spoken_language: None,
                }),
            }),
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "SoundfieldChannelCount")),
            "Correct 5.1 channel count should not be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn audio_flags_zero_channel_count() {
        let cpl = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: None,
            audio_sample_rate: Some(EditRate::new(48000, 1)),
            channel_count: Some(0), // Invalid
            quantization_bits: Some(24),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: None,
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| i.code == "ST2067-2:2020:5.3.2.1/ChannelCountZero"
                    && i.severity == Severity::Error),
            "Zero ChannelCount should be an error: {:#?}",
            issues,
        );
    }

    /// §5.3.4.1 Table 4: the Wave Audio Essence Descriptor carries a
    /// Channel Count; zero channels is §5.3.2.1.
    #[test]
    fn audio_flags_missing_channel_count() {
        let cpl = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: None,
            audio_sample_rate: Some(EditRate::new(48000, 1)),
            channel_count: None,
            quantization_bits: Some(24),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: None,
        });
        for (issues, code) in [
            (
                CoreConstraints2013.validate_cpl(&cpl),
                "ST2067-2:2013:5.3.4.1/ChannelCount",
            ),
            (
                CoreConstraints2016.validate_cpl(&cpl),
                "ST2067-2:2016:5.3.4.1/ChannelCount",
            ),
            (
                CoreConstraints2020.validate_cpl(&cpl),
                "ST2067-2:2020:5.3.4.1/ChannelCount",
            ),
        ] {
            assert!(issues.iter().any(|i| i.code == code), "{code}: {issues:#?}");
        }
    }

    #[test]
    fn audio_accepts_stereo_with_correct_channel_count() {
        use crate::cpl::McaTagSymbol;
        use crate::cpl::{AudioSubDescriptors, SoundfieldGroupLabelSubDescriptor};

        let cpl = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: None,
            audio_sample_rate: Some(EditRate::new(48000, 1)),
            channel_count: Some(2),
            quantization_bits: Some(24),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: Some(AudioSubDescriptors {
                soundfield_group_label_sub_descriptor: Some(SoundfieldGroupLabelSubDescriptor {
                    mca_tag_symbol: Some(McaTagSymbol::SgSt),
                    mca_tag_name: Some("Stereo".to_string()),
                    mca_audio_content_kind: None,
                    rfc5646_spoken_language: None,
                }),
            }),
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "SoundfieldChannelCount")),
            "Correct Stereo channel count should not be flagged: {:#?}",
            issues,
        );
    }

    // ════════════════════════════════════════════════════════════════════════
    // App2E QuantizationBits tests
    // ════════════════════════════════════════════════════════════════════════

    // ── Image resolution validation (Table 3) ───────────────────────────────

    /// HT-J2K (ISO/IEC 15444-15) is permitted by ST 2067-21:2023
    /// (§5.5.2 Table 6, Annex I) but not by the 2020 edition, whose §5.5.2
    /// lists only ISO/IEC 15444-1 profiles. J2K-HT-Not-Allowed must only
    /// fire under the 2020 validator.
    #[test]
    fn j2k_ht_not_allowed_only_fires_for_app2e_2020() {
        let mut cpl = cpl_with_image_resolution(1920, 1080, Some(EditRate::new(24, 1)));
        cpl.essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors[0]
            .cdci_descriptor
            .as_mut()
            .unwrap()
            .picture_compression = Some(VideoCodec::Jpeg2000Ht);
        let ht = st2067_21::J2KHtNotAllowed
            .code(App2EEdition::V2020)
            .unwrap();

        let issues_2023 = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues_2023.iter().any(|i| mentions(i, "J2KHtNotAllowed")),
            "HT-J2K must be accepted by App2E 2023: {issues_2023:#?}",
        );

        let issues_2020 = App2E2020.validate_cpl(&cpl);
        assert!(
            issues_2020.iter().any(|i| i.code == ht),
            "HT-J2K must be rejected by App2E 2020: {issues_2020:#?}",
        );
    }

    /// ST 2067-2:2020 §6.1 Table 10: ApplicationIdentification is a list of
    /// URIs; ST 2067-21 §7.1 (2020, 2023) only requires it to include the
    /// Table 15 value. A list containing it must not raise AppIdMismatch.
    #[test]
    fn app_id_mismatch_accepts_list_including_table_15_value() {
        let with_app_id = |app_id: &str| {
            let mut cpl = minimal_cpl();
            cpl.extension_properties = Some(ExtensionProperties {
                application_identification: Some(app_id.to_string()),
                max_cll: None,
                max_fall: None,
            });
            cpl
        };
        let mismatch =
            |issues: &[ValidationIssue], code: &str| issues.iter().any(|i| i.code == code);
        let code_2023 = st2067_21::AppIdMismatch.code(App2EEdition::V2023).unwrap();
        let code_2020 = st2067_21::AppIdMismatch.code(App2EEdition::V2020).unwrap();

        let both = "http://example.com/other-app \
                    http://www.smpte-ra.org/ns/2067-21/2020\n\
                    http://www.smpte-ra.org/ns/2067-21/2021";
        assert!(!mismatch(
            &App2E2023.validate_cpl(&with_app_id(both)),
            &code_2023
        ));
        assert!(!mismatch(
            &App2E2020.validate_cpl(&with_app_id(both)),
            &code_2020
        ));

        // A list that does not include the Table 15 value is still flagged.
        let other = "http://example.com/other-app http://www.smpte-ra.org/ns/2067-21/2020";
        assert!(mismatch(
            &App2E2023.validate_cpl(&with_app_id(other)),
            &code_2023
        ));
        let other = "http://example.com/other-app http://www.smpte-ra.org/ns/2067-21/2021";
        assert!(mismatch(
            &App2E2020.validate_cpl(&with_app_id(other)),
            &code_2020
        ));
    }

    fn cpl_with_image_resolution(
        width: u32,
        height: u32,
        rate: Option<EditRate>,
    ) -> CompositionPlaylist {
        let ed_id = uuid(10);
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: None,
                cdci_descriptor: Some(CDCIDescriptor {
                    container_format: None,
                    instance_id: None,
                    stored_width: Some(width),
                    stored_height: Some(height),
                    display_width: Some(width),
                    display_height: Some(height),
                    sample_rate: rate,
                    image_aspect_ratio: None,
                    color_primaries: Some(ColorPrimaries::Bt709),
                    transfer_characteristic: Some(TransferCharacteristic::Bt709),
                    coding_equations: Some(CodingEquations::Bt709),
                    picture_compression: Some(VideoCodec::Jpeg2000),
                    component_depth: Some(10),
                    frame_layout: Some("FullFrame".to_string()),
                    display_f2_offset: None,
                    horizontal_subsampling: Some(2),
                    vertical_subsampling: Some(1),
                    color_siting: Some(0),
                    black_ref_level: Some(64),
                    white_ref_level: Some(940),
                    color_range: Some(897),
                    stored_f2_offset: None,
                    sampled_width: None,
                    sampled_height: None,
                    sampled_x_offset: None,
                    sampled_y_offset: None,
                    alpha_transparency: None,
                    image_alignment_offset: None,
                    image_start_offset: None,
                    image_end_offset: None,
                    field_dominance: None,
                    reversed_byte_order: None,
                    padding_bits: None,
                    alpha_sample_depth: None,
                    linked_track_id: None,
                    active_width: None,
                    active_height: None,
                    sub_descriptors: None,
                }),
                wave_pcm_descriptor: None,
                dc_timed_text_descriptor: None,
                iab_essence_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });
        let mut sl = empty_sequence_list();
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![make_resource(Some(ed_id))],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;
        cpl
    }

    /// A conforming 1080i CDCI descriptor: ST 2067-21 Table 9 stores each
    /// field, so StoredWidth×StoredHeight = 1920×540 for a 1920×1080 frame;
    /// Table 3 interlaced column: 25 / 30 / 30000/1001, 4:2:2 Y'C'BC'R,
    /// COLOR.1-3, 8 or 10 bit. FieldDominance and DisplayF2Offset are
    /// present as Table 8 requires for interlaced.
    fn cpl_1080i(rate: EditRate) -> CompositionPlaylist {
        let mut cpl = cpl_with_image_resolution(1920, 540, Some(rate));
        let cdci = cpl
            .essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors[0]
            .cdci_descriptor
            .as_mut()
            .unwrap();
        cdci.frame_layout = Some("SeparateFields".to_string());
        cdci.field_dominance = Some(1);
        cdci.display_f2_offset = Some(0);
        // A JPEG 2000 profile label (§6.2.5); BCP covers 1920x1080.
        cdci.picture_compression = Some(VideoCodec::Jpeg2000Broadcast);
        cpl
    }

    fn cdci_mut(cpl: &mut CompositionPlaylist) -> &mut CDCIDescriptor {
        cpl.essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors[0]
            .cdci_descriptor
            .as_mut()
            .unwrap()
    }

    /// ST 2067-21 §6.2.1 Table 9 (2020 p13, 2023 p15): for interlaced
    /// content StoredHeight is the frame height / 2, so the image frame is
    /// 1920×1080 and must pass the resolution rule.
    #[test]
    fn app2e_resolution_accepts_1080i_stored_per_field() {
        for rate in [
            EditRate::new(25, 1),
            EditRate::new(30, 1),
            EditRate::new(30000, 1001),
        ] {
            let issues = App2E2023.validate_cpl(&cpl_1080i(rate));
            assert!(
                !issues
                    .iter()
                    .any(|i| i.code == st2067_21::Resolution.code(App2EEdition::V2023).unwrap()),
                "1080i (stored 1920x540) should pass the resolution rule: {issues:#?}",
            );
        }
    }

    #[test]
    fn app2e_accepts_1920x1080() {
        let cpl = cpl_with_image_resolution(1920, 1080, Some(EditRate::new(24, 1)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "Resolution")),
            "1920x1080 should be accepted: {:#?}",
            issues,
        );
    }

    #[test]
    fn app2e_accepts_2048x1080() {
        let cpl = cpl_with_image_resolution(2048, 1080, Some(EditRate::new(25, 1)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "Resolution")),
            "2048x1080 should be accepted: {:#?}",
            issues,
        );
    }

    #[test]
    fn app2e_accepts_3840x2160() {
        let cpl = cpl_with_image_resolution(3840, 2160, Some(EditRate::new(24, 1)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "Resolution")),
            "3840x2160 should be accepted: {:#?}",
            issues,
        );
    }

    #[test]
    fn app2e_accepts_4096x2160() {
        // Table 3: sizes above 3840x2160 exist only in the R'G'B' column.
        let cpl = cpl_with_rgba_size(4096, 2160);
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "Resolution")),
            "4096x2160 R'G'B' should be accepted: {:#?}",
            issues,
        );
    }

    /// ST 2067-21 §5.2 Table 3 (2020 p6, 2023 p7): the largest image frame
    /// is 4096x3112; 7680x4320 is outside every column.
    #[test]
    fn app2e_rejects_7680x4320() {
        let cpl = cpl_with_image_resolution(7680, 4320, Some(EditRate::new(24, 1)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "Resolution")),
            "7680x4320 should be rejected: {:#?}",
            issues,
        );
    }

    /// Table 3 gives ranges ("a..b ... including a and b"), not exact sizes:
    /// 1280x720 is within 1..1920 x 1..1080.
    #[test]
    fn app2e_accepts_1280x720() {
        let cpl = cpl_with_image_resolution(1280, 720, Some(EditRate::new(24, 1)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "Resolution")),
            "1280x720 should be accepted: {:#?}",
            issues,
        );
    }

    /// 1920x800 is within 1..1920 x 1..1080 (Table 3 ranges).
    #[test]
    fn app2e_accepts_1920x800() {
        let cpl = cpl_with_image_resolution(1920, 800, Some(EditRate::new(24, 1)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "Resolution")),
            "1920x800 should be accepted: {:#?}",
            issues,
        );
    }

    /// Table 3 range edges: 4096x3112 is the largest frame; one more pixel
    /// in either direction is outside every column. Same in 2020 and 2023.
    #[test]
    fn app2e_resolution_uses_table_3_range_edges() {
        let flagged = |cpl: CompositionPlaylist| {
            let a = App2E2023
                .validate_cpl(&cpl)
                .iter()
                .any(|i| i.code == st2067_21::Resolution.code(App2EEdition::V2023).unwrap());
            let b = App2E2020
                .validate_cpl(&cpl)
                .iter()
                .any(|i| i.code == st2067_21::Resolution.code(App2EEdition::V2020).unwrap());
            assert_eq!(a, b, "2020 and 2023 Table 3 are identical");
            a
        };
        let cdci = |w, h| cpl_with_image_resolution(w, h, Some(EditRate::new(24, 1)));

        // R'G'B' (RGBA): up to 1..4096 x 1..3112 (Table 3 R'G'B' column).
        assert!(!flagged(cpl_with_rgba_size(4096, 3112)));
        assert!(!flagged(cpl_with_rgba_size(3996, 2160)));
        assert!(flagged(cpl_with_rgba_size(4097, 2160)));
        assert!(flagged(cpl_with_rgba_size(4096, 3113)));

        // Y'C'BC'R (CDCI): every column allowing it stops at 3840x2160.
        assert!(!flagged(cdci(1, 1)));
        assert!(!flagged(cdci(3840, 2160)));
        assert!(flagged(cdci(3841, 2160)));
        assert!(flagged(cdci(3840, 2161)));
        assert!(flagged(cdci(3996, 2160)));
        assert!(flagged(cdci(4096, 2160)));
        assert!(flagged(cdci(4096, 3112)));
    }

    /// RGBA (R'G'B') COLOR.3 descriptor with the given stored size.
    fn cpl_with_rgba_size(width: u32, height: u32) -> CompositionPlaylist {
        let mut cpl =
            cpl_with_rgba_descriptor(ColorPrimaries::Bt709, TransferCharacteristic::Bt709);
        let rgba = cpl
            .essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors[0]
            .rgba_descriptor
            .as_mut()
            .unwrap();
        rgba.stored_width = Some(width);
        rgba.stored_height = Some(height);
        rgba.display_width = Some(width);
        rgba.display_height = Some(height);
        cpl
    }

    // ── Image frame rate validation (Table 3) ───────────────────────────────

    #[test]
    fn app2e_accepts_24fps() {
        let cpl = cpl_with_image_resolution(1920, 1080, Some(EditRate::new(24, 1)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "FrameRate")),
            "24 fps should be accepted: {:#?}",
            issues,
        );
    }

    #[test]
    fn app2e_accepts_23976fps() {
        let cpl = cpl_with_image_resolution(1920, 1080, Some(EditRate::new(24000, 1001)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "FrameRate")),
            "23.976 fps should be accepted: {:#?}",
            issues,
        );
    }

    #[test]
    fn app2e_accepts_25fps() {
        let cpl = cpl_with_image_resolution(1920, 1080, Some(EditRate::new(25, 1)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "FrameRate")),
            "25 fps should be accepted: {:#?}",
            issues,
        );
    }

    #[test]
    fn app2e_accepts_60fps() {
        let cpl = cpl_with_image_resolution(3840, 2160, Some(EditRate::new(60, 1)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "FrameRate")),
            "60 fps should be accepted: {:#?}",
            issues,
        );
    }

    #[test]
    fn app2e_accepts_5994fps() {
        let cpl = cpl_with_image_resolution(3840, 2160, Some(EditRate::new(60000, 1001)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "FrameRate")),
            "59.94 fps should be accepted: {:#?}",
            issues,
        );
    }

    /// Table 3: 120 fps is only in the R'G'B' column, so a Y'C'BC'R (CDCI)
    /// descriptor at 120 fps is rejected.
    #[test]
    fn app2e_rejects_120fps() {
        let cpl = cpl_with_image_resolution(1920, 1080, Some(EditRate::new(120, 1)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "FrameRate")),
            "120 fps should be rejected: {:#?}",
            issues,
        );
    }

    /// ST 2067-21 §5.2 Table 3 (2020 p6, 2023 p7): no column lists 48 or
    /// 48000/1001.
    #[test]
    fn app2e_rejects_48fps() {
        for rate in [EditRate::new(48, 1), EditRate::new(48000, 1001)] {
            let cpl = cpl_with_image_resolution(1920, 1080, Some(rate));
            for (issues, code) in [
                (
                    App2E2023.validate_cpl(&cpl),
                    st2067_21::FrameRate.code(App2EEdition::V2023).unwrap(),
                ),
                (
                    App2E2020.validate_cpl(&cpl),
                    st2067_21::FrameRate.code(App2EEdition::V2020).unwrap(),
                ),
            ] {
                assert!(
                    issues.iter().any(|i| i.code == code),
                    "{rate:?} should be rejected: {issues:#?}",
                );
            }
        }
    }

    /// Table 3: 120 fps is listed only in the 1..4096 x 1..3112 R'G'B'
    /// 4:4:4 column, so it is accepted on an RGBA descriptor.
    #[test]
    fn app2e_accepts_120fps_rgb() {
        let mut cpl =
            cpl_with_rgba_descriptor(ColorPrimaries::Bt709, TransferCharacteristic::Bt709);
        cpl.essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors[0]
            .rgba_descriptor
            .as_mut()
            .unwrap()
            .sample_rate = Some(EditRate::new(120, 1));
        for issues in [App2E2023.validate_cpl(&cpl), App2E2020.validate_cpl(&cpl)] {
            assert!(
                !issues
                    .iter()
                    .any(|i| i.code == st2067_21::FrameRate.code(App2EEdition::V2023).unwrap()),
                "120 fps R'G'B' should be accepted: {issues:#?}",
            );
        }
    }

    #[test]
    fn app2e_rejects_15fps() {
        let cpl = cpl_with_image_resolution(1920, 1080, Some(EditRate::new(15, 1)));
        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "FrameRate")),
            "15 fps should be rejected: {:#?}",
            issues,
        );
    }

    // ── Audio sample rate validation (§6.5) ────────────────────────────────

    // ════════════════════════════════════════════════════════════════════════
    // Essence descriptor completeness (§6.2)
    // ════════════════════════════════════════════════════════════════════════

    #[test]
    fn app2e_flags_cdci_missing_sample_rate() {
        let ed_id = uuid(10);
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: None,
                cdci_descriptor: Some(CDCIDescriptor {
                    container_format: None,
                    instance_id: None,
                    stored_width: Some(1920),
                    stored_height: Some(1080),
                    sample_rate: None, // Missing!
                    image_aspect_ratio: None,
                    color_primaries: Some(ColorPrimaries::Bt709),
                    transfer_characteristic: Some(TransferCharacteristic::Bt709),
                    coding_equations: Some(CodingEquations::Bt709),
                    picture_compression: Some(VideoCodec::Jpeg2000),
                    component_depth: Some(10),
                    frame_layout: Some("FullFrame".to_string()),
                    display_width: None,
                    display_height: None,
                    display_f2_offset: None,
                    horizontal_subsampling: Some(2),
                    vertical_subsampling: Some(1),
                    color_siting: Some(0),
                    black_ref_level: Some(64),
                    white_ref_level: Some(940),
                    color_range: Some(897),
                    stored_f2_offset: None,
                    sampled_width: None,
                    sampled_height: None,
                    sampled_x_offset: None,
                    sampled_y_offset: None,
                    alpha_transparency: None,
                    image_alignment_offset: None,
                    image_start_offset: None,
                    image_end_offset: None,
                    field_dominance: None,
                    reversed_byte_order: None,
                    padding_bits: None,
                    alpha_sample_depth: None,
                    linked_track_id: None,
                    active_width: None,
                    active_height: None,
                    sub_descriptors: None,
                }),
                wave_pcm_descriptor: None,
                dc_timed_text_descriptor: None,
                iab_essence_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });

        let issues = App2E2023.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| i.code
                == st2067_21::RequiredSampleRate
                    .code(App2EEdition::V2023)
                    .unwrap()),
            "Missing SampleRate should be flagged: {:#?}",
            issues,
        );
    }

    // ── XSD structural validation tests ─────────────────────────────────────
    // Helper-direct tests (xs_datetime_valid/invalid_formats, timecode_address_*,
    // total_running_time_*) were deleted along with the helper functions
    // they exercised — these were pure XSD-overlap checks now slated for
    // runtime-XSD validation.

    /// XSD §35: EditRate is required on the composition (no minOccurs="0").
    ///
    /// Uses the 2013 namespace because the vendored 2020 XSD's
    /// `targetNamespace` is still `schemas/2067-3/2016` (SMPTE kept the
    /// 2016 URI for the 2020 edition); the parser-internal `ns/2067-3/2020`
    /// URI doesn't match any vendored XSD. 2013 is the most self-consistent
    /// edition for XSD-pre-pass tests.
    #[test]
    fn core_flags_missing_edit_rate() {
        let xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>2024-01-01T00:00:00Z</IssueDate>
            <ContentTitle>Test</ContentTitle>
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList/>
            </Segment></SegmentList>
        </CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml).expect("should parse despite missing EditRate");
        let issues = CoreConstraints2013.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "EditRate")),
            "Missing EditRate should be flagged: {:#?}",
            issues,
        );
    }

    /// XSD §88: EditRate present passes.
    #[test]
    fn core_accepts_present_edit_rate() {
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        // Add a sequence so no "empty segment" error
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(3),
                track_id: uuid(4),
                resource_list: ResourceList {
                    resources: vec![make_resource(None)],
                },
            });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "-EditRate")),
            "Present EditRate should not be flagged: {:#?}",
            issues,
        );
    }

    /// XSD §13: IssueDate is `xs:dateTime` — "not-a-date" fails the
    /// built-in lexical-space check and surfaces as `XSD/TypeInvalid`.
    #[test]
    fn core_warns_invalid_issue_date_format() {
        let xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>not-a-date</IssueDate>
            <ContentTitle>Test</ContentTitle>
            <EditRate>24 1</EditRate>
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList/>
            </Segment></SegmentList>
        </CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml).expect("should parse despite invalid IssueDate");
        let issues = CoreConstraints2013.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "IssueDate")),
            "Invalid IssueDate format should be flagged: {:#?}",
            issues,
        );
    }

    /// XSD §13: Empty IssueDate also fails the `xs:dateTime` lexical check.
    #[test]
    fn core_flags_empty_issue_date() {
        let xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate></IssueDate>
            <ContentTitle>Test</ContentTitle>
            <EditRate>24 1</EditRate>
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList/>
            </Segment></SegmentList>
        </CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml).expect("should parse despite empty IssueDate");
        let issues = CoreConstraints2013.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "IssueDate")),
            "Empty IssueDate should be flagged: {:#?}",
            issues,
        );
    }

    /// XSD §68-74: `CompositionTimecodeType` requires
    /// `TimecodeDropFrame`, `TimecodeRate`, and `TimecodeStartAddress`
    /// (none with `minOccurs="0"`). Missing the drop-frame and
    /// start-address fields should trip element-missing diagnostics
    /// for each.
    #[test]
    fn core_flags_incomplete_composition_timecode() {
        let xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>2024-01-01T00:00:00Z</IssueDate>
            <ContentTitle>Test</ContentTitle>
            <CompositionTimecode>
                <TimecodeRate>24</TimecodeRate>
            </CompositionTimecode>
            <EditRate>24 1</EditRate>
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList/>
            </Segment></SegmentList>
        </CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml)
            .expect("should parse despite incomplete CompositionTimecode");
        let issues = CoreConstraints2013.validate_cpl(&cpl);
        assert!(
            issues.iter().any(
                |i| mentions(i, "TimecodeDropFrame") || i.code.contains("TimecodeStartAddress")
            ),
            "Missing TimecodeDropFrame/StartAddress should be flagged: {:#?}",
            issues,
        );
    }

    /// XSD §164-170: `ResourceList` declares
    /// `Resource maxOccurs=unbounded` with default `minOccurs=1`, so
    /// an empty ResourceList inside a `MarkerSequence` (the only
    /// sequence type the CPL XSD knows directly) trips
    /// `ElementMissing/Resource`.
    #[test]
    fn core_flags_empty_resource_list() {
        let xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>2024-01-01T00:00:00Z</IssueDate>
            <ContentTitle>Test</ContentTitle>
            <EditRate>24 1</EditRate>
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList>
                    <MarkerSequence>
                        <Id>urn:uuid:00000000-0000-0000-0000-000000000003</Id>
                        <TrackId>urn:uuid:00000000-0000-0000-0000-000000000004</TrackId>
                        <ResourceList/>
                    </MarkerSequence>
                </SequenceList>
            </Segment></SegmentList>
        </CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml).expect("should parse despite empty ResourceList");
        let issues = CoreConstraints2013.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "Resource")),
            "Empty ResourceList should be flagged: {:#?}",
            issues,
        );
    }

    // ── #49: ContentVersion.LabelText required validation ────────────────

    /// ContentVersion with LabelText present should not be flagged.
    #[test]
    fn core_accepts_content_version_with_label_text() {
        let mut cpl = minimal_cpl();
        cpl.content_version_list = Some(ContentVersionList {
            content_versions: vec![ContentVersion {
                id: "urn:uuid:00000000-0000-0000-0000-000000000099".to_string(),
                label_text: Some(LanguageString {
                    text: "Version 1".to_string(),
                    language: Some(LanguageTag::new("en")),
                }),
            }],
        });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues
                .iter()
                .any(|i| mentions(i, "ContentVersionLabelTextMissing")),
            "ContentVersion with LabelText should not be flagged: {:#?}",
            issues,
        );
    }

    /// ContentVersion missing LabelText should be flagged.
    #[test]
    fn core_flags_content_version_missing_label_text() {
        let mut cpl = minimal_cpl();
        cpl.content_version_list = Some(ContentVersionList {
            content_versions: vec![ContentVersion {
                id: "urn:uuid:00000000-0000-0000-0000-000000000099".to_string(),
                label_text: None,
            }],
        });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "ContentVersionLabelTextMissing")),
            "Missing LabelText should be flagged: {:#?}",
            issues,
        );
    }

    // ── #52: Marker label vocabulary validation ──────────────────────────

    /// Recognized SMPTE marker labels (FFOC, LFOC) should not be flagged.
    #[test]
    fn core_accepts_recognized_marker_labels() {
        let mut cpl = minimal_cpl();
        cpl.segment_list.segments[0]
            .sequence_list
            .marker_sequences
            .push(MarkerSequence {
                id: uuid(20),
                track_id: uuid(21),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(22),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: None,
                        source_encoding: None,
                        track_file_id: None,
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![
                            MarkerInfo {
                                annotation: None,
                                label: MarkerLabelElement::from(MarkerLabel::Ffoc),
                                offset: 0,
                            },
                            MarkerInfo {
                                annotation: None,
                                label: MarkerLabelElement::from(MarkerLabel::Lfoc),
                                offset: 99,
                            },
                        ],
                    }],
                },
            });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "MarkerLabelUnknown")),
            "Recognized marker labels should not be flagged: {:#?}",
            issues,
        );
    }

    /// Unrecognized marker label under SMPTE scope should be flagged.
    #[test]
    fn core_flags_unrecognized_marker_label_under_smpte_scope() {
        let mut cpl = minimal_cpl();
        cpl.segment_list.segments[0]
            .sequence_list
            .marker_sequences
            .push(MarkerSequence {
                id: uuid(20),
                track_id: uuid(21),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(22),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: None,
                        source_encoding: None,
                        track_file_id: None,
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![MarkerInfo {
                            annotation: None,
                            label: MarkerLabelElement::from(MarkerLabel::Other(
                                "CUSTOM_MARKER".to_string(),
                            )),
                            offset: 0,
                        }],
                    }],
                },
            });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "MarkerLabelUnknown")),
            "Unrecognized marker label under SMPTE scope should be flagged: {:#?}",
            issues,
        );
    }

    /// Custom marker label under custom (non-SMPTE) scope should not be flagged.
    #[test]
    fn core_accepts_custom_marker_label_under_custom_scope() {
        let mut cpl = minimal_cpl();
        cpl.segment_list.segments[0]
            .sequence_list
            .marker_sequences
            .push(MarkerSequence {
                id: uuid(20),
                track_id: uuid(21),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(22),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: None,
                        source_encoding: None,
                        track_file_id: None,
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![MarkerInfo {
                            annotation: None,
                            label: MarkerLabelElement {
                                label: MarkerLabel::Other("VENDOR_MARKER".to_string()),
                                scope: Some("http://example.com/markers".to_string()),
                            },
                            offset: 0,
                        }],
                    }],
                },
            });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "MarkerLabelUnknown")),
            "Custom marker under custom scope should not be flagged: {:#?}",
            issues,
        );
    }

    // ── #55: FrameLayout progressive constraint ──────────────────────────

    /// App2E: FullFrame (progressive) FrameLayout should be accepted.
    #[test]
    fn app2e_accepts_progressive_frame_layout() {
        let cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| i.code
                == st2067_21::FrameLayoutInterlaced
                    .code(App2EEdition::V2023)
                    .unwrap()),
            "FullFrame FrameLayout should not be flagged: {:#?}",
            issues,
        );
    }

    /// App2E: a conforming 1080i image is accepted. ST 2067-21 §5.2.2,
    /// §5.2 Table 3 interlaced column (2020 p6, 2023 p7), §6.2.1 Table 9 and
    /// the Frame Layout clause (01h if interlaced).
    #[test]
    fn app2e_accepts_interlaced_frame_layout() {
        let v = App2E2023;
        for rate in [
            EditRate::new(25, 1),
            EditRate::new(30, 1),
            EditRate::new(30000, 1001),
        ] {
            let issues = v.validate_cpl(&with_app2e_app_id(cpl_1080i(rate)));
            let errors: Vec<_> = issues
                .iter()
                .filter(|i| matches!(i.severity, Severity::Error | Severity::Critical))
                .collect();
            assert!(
                errors.is_empty(),
                "conforming 1080i at {rate:?} should have no errors: {errors:#?}",
            );
        }
        let mut cpl = cpl_1080i(EditRate::new(25, 1));

        // A layout outside {FullFrame, SeparateFields} is still rejected by
        // the §6.2.1.3 FrameLayout rule.
        cpl.essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors[0]
            .cdci_descriptor
            .as_mut()
            .unwrap()
            .frame_layout = Some("MixedFields".to_string());
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| i.code == st2067_21::FrameLayout.code(App2EEdition::V2023).unwrap()),
            "MixedFields FrameLayout should be flagged for App2E: {:#?}",
            issues,
        );
    }

    /// Interlaced image whose SampleRate is the field rate. ST 377-1:2019
    /// G.2.2: "Sample Rate shall equal to the rate of Stored Rectangles ...
    /// typically either the rate of fields or frames"; with SeparateFields
    /// the Stored Rectangle is one field (ST 2067-21 §6.2.1 Table 9), and
    /// §5.2.2 makes the field rate twice the frame rate. Working group #33
    /// resolution, regression R20: no rate error. The frame rate checked
    /// against the Table 3 (2026: Table 2) interlaced column is then half
    /// the SampleRate.
    #[test]
    fn app2e_accepts_interlaced_sample_rate_at_field_rate() {
        for (frame, field) in [
            (EditRate::new(25, 1), EditRate::new(50, 1)),
            (EditRate::new(30, 1), EditRate::new(60, 1)),
            (EditRate::new(30000, 1001), EditRate::new(60000, 1001)),
        ] {
            let mut cpl = cpl_1080i(frame);
            cdci_mut(&mut cpl).sample_rate = Some(field);
            for v in [
                &App2E2020 as &dyn ConstraintsValidator,
                &App2E2023,
                &App2E2026,
            ] {
                let rate_issues: Vec<_> = v
                    .validate_cpl(&cpl)
                    .into_iter()
                    .filter(|i| i.code.ends_with("/FrameRate"))
                    .collect();
                assert!(
                    rate_issues.is_empty(),
                    "{}: interlaced SampleRate {field:?} (field rate of {frame:?}) \
                     must not be a FrameRate error: {rate_issues:#?}",
                    v.spec_id()
                );
            }
        }
    }

    /// ST 2067-21 §5.2 Table 3 (2020 p6, 2023 p7): the only interlaced
    /// column is <=1920x1080, COLOR.1/2/3, 8 or 10 bit, 25 / 30 / 30000/1001,
    /// 4:2:2 Y'C'BC'R. Interlaced content outside it fits no column; the
    /// differing characteristic is reported against the interlaced column
    /// (closest, frame structure preferred on ties) under its own code.
    #[test]
    fn app2e_rejects_interlaced_outside_table_3_column() {
        let flagged_with = |cpl: &CompositionPlaylist, suffix: &str| {
            App2E2023
                .validate_cpl(cpl)
                .iter()
                .any(|i| i.code.starts_with("ST2067-21:2023:") && i.code.ends_with(suffix))
                && App2E2020
                    .validate_cpl(cpl)
                    .iter()
                    .any(|i| i.code.starts_with("ST2067-21:2020:") && i.code.ends_with(suffix))
        };
        let table_3_errors = |cpl: &CompositionPlaylist| {
            App2E2023
                .validate_cpl(cpl)
                .into_iter()
                .filter(|i| i.full_text().contains("Table 3"))
                .collect::<Vec<_>>()
        };
        let base = || cpl_1080i(EditRate::new(25, 1));
        assert!(
            table_3_errors(&base()).is_empty(),
            "conforming 1080i must not be flagged"
        );

        type Mutation = Box<dyn Fn(&mut CDCIDescriptor)>;
        let cases: Vec<(&str, &str, Mutation)> = vec![
            (
                "24 fps",
                "/FrameRate",
                Box::new(|c| c.sample_rate = Some(EditRate::new(24, 1))),
            ),
            (
                // Neither a frame rate nor a field rate of the column
                // (48 / 2 = 24).
                "48 fps",
                "/FrameRate",
                Box::new(|c| c.sample_rate = Some(EditRate::new(48, 1))),
            ),
            (
                "frame height 2160 (stored 1080 per field)",
                "/Resolution",
                Box::new(|c| c.stored_height = Some(1080)),
            ),
            (
                "width 3840",
                "/Resolution",
                Box::new(|c| c.stored_width = Some(3840)),
            ),
            (
                "12-bit",
                "/ComponentDepth",
                Box::new(|c| c.component_depth = Some(12)),
            ),
            (
                "4:4:4",
                "/HorizontalSubsampling",
                Box::new(|c| c.horizontal_subsampling = Some(1)),
            ),
            (
                "COLOR.5",
                "/ColorSystem",
                Box::new(|c| {
                    c.color_primaries = Some(ColorPrimaries::Bt2020);
                    c.transfer_characteristic = Some(TransferCharacteristic::Bt2020);
                    c.coding_equations = Some(CodingEquations::Bt2020Ncl);
                }),
            ),
        ];
        for (name, suffix, mutate) in cases {
            let mut cpl = base();
            mutate(cdci_mut(&mut cpl));
            assert!(
                flagged_with(&cpl, suffix),
                "interlaced {name} must be flagged with {suffix}: {:#?}",
                table_3_errors(&cpl)
            );
        }

        // R'G'B' (RGBA descriptor) is never permitted with interlaced: the
        // closest column is the 1..1920 progressive 4:4:4 one.
        let mut cpl =
            cpl_with_rgba_descriptor(ColorPrimaries::Bt709, TransferCharacteristic::Bt709);
        let rgba = cpl
            .essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors[0]
            .rgba_descriptor
            .as_mut()
            .unwrap();
        rgba.frame_layout = Some("SeparateFields".to_string());
        rgba.stored_height = Some(540);
        rgba.sample_rate = Some(EditRate::new(25, 1));
        rgba.field_dominance = Some(1);
        assert!(
            flagged_with(&cpl, "/FrameLayoutInterlaced"),
            "RGBA + SeparateFields must be flagged: {:#?}",
            table_3_errors(&cpl)
        );
    }

    // ── #56: CompositionTimecode rate cross-validation ───────────────────

    /// CompositionTimecode.TimecodeRate matching EditRate should not be flagged.
    #[test]
    fn core_accepts_matching_timecode_rate() {
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        cpl.composition_timecode = Some(CompositionTimecode {
            timecode_drop_frame: Some(false),
            timecode_rate: Some(24),
            timecode_start_address: Some("00:00:00:00".to_string()),
        });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "RateMismatch")),
            "Matching TimecodeRate and EditRate should not be flagged: {:#?}",
            issues,
        );
    }

    /// CompositionTimecode.TimecodeRate matching non-integer EditRate (23.976).
    #[test]
    fn core_accepts_timecode_rate_for_23976fps() {
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24000, 1001)); // 23.976 fps
        cpl.composition_timecode = Some(CompositionTimecode {
            timecode_drop_frame: Some(true),
            timecode_rate: Some(24), // Rounds to 24
            timecode_start_address: Some("00:00:00;00".to_string()),
        });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "RateMismatch")),
            "TimecodeRate 24 should match EditRate 24000/1001 (23.976 fps): {:#?}",
            issues,
        );
    }

    // ── #44: SourceEncoding cross-reference validation ───────────────────

    /// SourceEncoding referencing a valid EssenceDescriptor should not be flagged.
    #[test]
    fn core_accepts_valid_source_encoding_ref() {
        let ed_id = uuid(10);
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: None,
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                iab_essence_descriptor: None,
                dc_timed_text_descriptor: Some(DCTimedTextDescriptor {
                    instance_id: None,
                    linked_track_id: None,
                    sample_rate: None,
                    namespace_uri: Some("http://www.w3.org/ns/ttml".to_string()),
                    rfc5646_language_tag_list: vec![],
                }),
                isxd_data_essence_descriptor: None,
            }],
        });
        cpl.segment_list.segments[0]
            .sequence_list
            .subtitles_sequences
            .push(SubtitlesSequence {
                id: uuid(20),
                track_id: uuid(21),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(22),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: None,
                        source_encoding: Some(ed_id),
                        track_file_id: Some(uuid(50)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "SourceEncoding")),
            "Valid SourceEncoding ref should not be flagged: {:#?}",
            issues,
        );
    }

    /// SourceEncoding referencing a non-existent EssenceDescriptor should be flagged.
    #[test]
    fn core_flags_unresolved_source_encoding_ref() {
        let ed_id = uuid(10);
        let bad_ref = uuid(99); // Does not exist in EDL
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: None,
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                iab_essence_descriptor: None,
                dc_timed_text_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences
            .push(MainImageSequence {
                id: uuid(20),
                track_id: uuid(21),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(22),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: None,
                        source_encoding: Some(bad_ref),
                        track_file_id: Some(uuid(50)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "SourceEncodingUnresolved")),
            "Unresolved SourceEncoding should be flagged: {:#?}",
            issues,
        );
    }

    // ── #54: ContentKind vocabulary validation ───────────────────────────

    /// Known ContentKind under SMPTE scope should not be flagged.
    #[test]
    fn core_accepts_known_content_kind() {
        let mut cpl = minimal_cpl();
        cpl.content_kind = ContentKindElement::from(ContentKind::Feature);
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "ContentKindUnknown")),
            "Known ContentKind should not be flagged: {:#?}",
            issues,
        );
    }

    /// Unknown ContentKind under SMPTE scope should be flagged.
    #[test]
    fn core_flags_unknown_content_kind_under_smpte_scope() {
        let mut cpl = minimal_cpl();
        cpl.content_kind =
            ContentKindElement::from(ContentKind::Other("SomeFutureKind".to_string()));
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "ContentKindUnknown")),
            "Unknown ContentKind under SMPTE scope should be flagged: {:#?}",
            issues,
        );
    }

    /// Unknown ContentKind under custom scope should NOT be flagged.
    #[test]
    fn core_accepts_custom_content_kind_under_custom_scope() {
        let mut cpl = minimal_cpl();
        cpl.content_kind = ContentKindElement {
            kind: ContentKind::Other("VendorSpecific".to_string()),
            scope: Some("http://example.com/content-kinds".to_string()),
        };
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "ContentKindUnknown")),
            "Custom ContentKind under custom scope should not be flagged: {:#?}",
            issues,
        );
    }

    // ── #50: Audio channel homogeneity ───────────────────────────────────

    /// All audio descriptors with same channel count should not be flagged.
    #[test]
    fn app2e_accepts_homogeneous_audio_channels() {
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some(APP2E_APPLICATION_IDENTIFICATION.to_string()),
            max_cll: None,
            max_fall: None,
        });
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![
                EssenceDescriptor {
                    id: uuid(10),
                    rgba_descriptor: None,
                    cdci_descriptor: None,
                    wave_pcm_descriptor: Some(WAVEPCMDescriptor {
                        instance_id: None,
                        sample_rate: Some(EditRate::new(48000, 1)),
                        audio_sample_rate: None,
                        quantization_bits: Some(24),
                        channel_count: Some(6),
                        linked_track_id: None,
                        reference_image_edit_rate: None,
                        reference_audio_alignment_level: None,
                        sub_descriptors: None,
                    }),
                    iab_essence_descriptor: None,
                    dc_timed_text_descriptor: None,
                    isxd_data_essence_descriptor: None,
                },
                EssenceDescriptor {
                    id: uuid(11),
                    rgba_descriptor: None,
                    cdci_descriptor: None,
                    wave_pcm_descriptor: Some(WAVEPCMDescriptor {
                        instance_id: None,
                        sample_rate: Some(EditRate::new(48000, 1)),
                        audio_sample_rate: None,
                        quantization_bits: Some(24),
                        channel_count: Some(6),
                        linked_track_id: None,
                        reference_image_edit_rate: None,
                        reference_audio_alignment_level: None,
                        sub_descriptors: None,
                    }),
                    iab_essence_descriptor: None,
                    dc_timed_text_descriptor: None,
                    isxd_data_essence_descriptor: None,
                },
            ],
        });
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "AudioHomogeneity")),
            "Homogeneous audio channels should not be flagged: {:#?}",
            issues,
        );
    }

    /// A CPL with separate 5.1 and stereo audio tracks must NOT be flagged.
    /// §7.3 homogeneity applies within a virtual track, not across tracks.
    #[test]
    fn app2e_accepts_mixed_channel_count_across_tracks() {
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some(APP2E_APPLICATION_IDENTIFICATION.to_string()),
            max_cll: None,
            max_fall: None,
        });
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![
                EssenceDescriptor {
                    id: uuid(10),
                    rgba_descriptor: None,
                    cdci_descriptor: None,
                    wave_pcm_descriptor: Some(WAVEPCMDescriptor {
                        instance_id: None,
                        sample_rate: Some(EditRate::new(48000, 1)),
                        audio_sample_rate: None,
                        quantization_bits: Some(24),
                        channel_count: Some(6), // 5.1
                        linked_track_id: None,
                        reference_image_edit_rate: None,
                        reference_audio_alignment_level: None,
                        sub_descriptors: None,
                    }),
                    iab_essence_descriptor: None,
                    dc_timed_text_descriptor: None,
                    isxd_data_essence_descriptor: None,
                },
                EssenceDescriptor {
                    id: uuid(11),
                    rgba_descriptor: None,
                    cdci_descriptor: None,
                    wave_pcm_descriptor: Some(WAVEPCMDescriptor {
                        instance_id: None,
                        sample_rate: Some(EditRate::new(48000, 1)),
                        audio_sample_rate: None,
                        quantization_bits: Some(24),
                        channel_count: Some(2), // Stereo — different!
                        linked_track_id: None,
                        reference_image_edit_rate: None,
                        reference_audio_alignment_level: None,
                        sub_descriptors: None,
                    }),
                    iab_essence_descriptor: None,
                    dc_timed_text_descriptor: None,
                    isxd_data_essence_descriptor: None,
                },
            ],
        });
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "AudioHomogeneity")),
            "Mixed channel counts across separate audio tracks must not be flagged: {:#?}",
            issues,
        );
    }

    // ── #51: HIC/FN caption constraints ─────────────────────────────────

    /// HearingImpaired captions referencing timed text descriptor should be accepted.
    #[test]
    fn app2e_accepts_hic_with_timed_text() {
        let ed_id = uuid(10);
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some(APP2E_APPLICATION_IDENTIFICATION.to_string()),
            max_cll: None,
            max_fall: None,
        });
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: None,
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                iab_essence_descriptor: None,
                dc_timed_text_descriptor: Some(DCTimedTextDescriptor {
                    instance_id: None,
                    linked_track_id: None,
                    sample_rate: None,
                    namespace_uri: Some("http://www.w3.org/ns/ttml".to_string()),
                    rfc5646_language_tag_list: vec![LanguageTag::new("en")],
                }),
                isxd_data_essence_descriptor: None,
            }],
        });
        cpl.segment_list.segments[0]
            .sequence_list
            .hearing_impaired_captions_sequences
            .push(HearingImpairedCaptionsSequence {
                id: uuid(20),
                track_id: uuid(21),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(22),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: None,
                        source_encoding: Some(ed_id),
                        track_file_id: Some(uuid(50)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "5.6-HIC")),
            "HIC with timed text should not be flagged: {:#?}",
            issues,
        );
    }

    /// The HearingImpairedCaptions / ForcedNarrative timed-text requirement
    /// is ST 2067-2 §6.3.3 (2020 p20), not an ST 2067-21 provision: no
    /// edition of ST 2067-21 (2014–2026) mentions these sequences. The App
    /// #2E validator therefore does not report it.
    #[test]
    fn app2e_does_not_report_hic_timed_text_rule_from_st_2067_2() {
        let ed_id = uuid(10);
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some(APP2E_APPLICATION_IDENTIFICATION.to_string()),
            max_cll: None,
            max_fall: None,
        });
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: None,
                cdci_descriptor: None,
                wave_pcm_descriptor: Some(WAVEPCMDescriptor {
                    instance_id: None,
                    sample_rate: Some(EditRate::new(48000, 1)),
                    quantization_bits: Some(24),
                    channel_count: Some(2),
                    audio_sample_rate: None,
                    linked_track_id: None,
                    reference_image_edit_rate: None,
                    reference_audio_alignment_level: None,
                    sub_descriptors: None,
                }),
                iab_essence_descriptor: None,
                dc_timed_text_descriptor: None, // No timed text!
                isxd_data_essence_descriptor: None,
            }],
        });
        cpl.segment_list.segments[0]
            .sequence_list
            .hearing_impaired_captions_sequences
            .push(HearingImpairedCaptionsSequence {
                id: uuid(20),
                track_id: uuid(21),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(22),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: None,
                        source_encoding: Some(ed_id),
                        track_file_id: Some(uuid(50)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "TimedText")),
            "not an ST 2067-21 rule: {:#?}",
            issues,
        );
    }

    /// See `app2e_does_not_report_hic_timed_text_rule_from_st_2067_2`.
    #[test]
    fn app2e_does_not_report_fn_timed_text_rule_from_st_2067_2() {
        let ed_id = uuid(10);
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some(APP2E_APPLICATION_IDENTIFICATION.to_string()),
            max_cll: None,
            max_fall: None,
        });
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: ed_id,
                rgba_descriptor: None,
                cdci_descriptor: None,
                wave_pcm_descriptor: Some(WAVEPCMDescriptor {
                    instance_id: None,
                    sample_rate: Some(EditRate::new(48000, 1)),
                    quantization_bits: Some(24),
                    channel_count: Some(2),
                    linked_track_id: None,
                    reference_image_edit_rate: None,
                    reference_audio_alignment_level: None,
                    sub_descriptors: None,
                    audio_sample_rate: None,
                }),
                iab_essence_descriptor: None,
                dc_timed_text_descriptor: None,
                isxd_data_essence_descriptor: None,
            }],
        });
        cpl.segment_list.segments[0]
            .sequence_list
            .forced_narrative_sequences
            .push(ForcedNarrativeSequence {
                id: uuid(20),
                track_id: uuid(21),
                resource_list: ResourceList {
                    resources: vec![Resource {
                        id: uuid(22),
                        annotation: None,
                        edit_rate: None,
                        intrinsic_duration: 100,
                        entry_point: None,
                        source_duration: None,
                        source_encoding: Some(ed_id),
                        track_file_id: Some(uuid(50)),
                        repeat_count: None,
                        key_id: None,
                        hash: None,
                        left_eye: None,
                        right_eye: None,
                        markers: vec![],
                    }],
                },
            });
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "TimedText")),
            "not an ST 2067-21 rule: {:#?}",
            issues,
        );
    }

    // ── #46: ContentMaturityRating / ApplicationIdentification ───────────

    /// App2E: Missing ApplicationIdentification should be flagged.
    #[test]
    fn app2e_flags_missing_application_identification() {
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: None,
            max_cll: None,
            max_fall: None,
        });
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "7.1/ApplicationIdentification")),
            "Missing ApplicationIdentification should be flagged: {:#?}",
            issues,
        );
    }

    /// ST 2067-2:2020 §6.1 (p18): ExtensionProperties "shall include a
    /// single instance" of ApplicationIdentification, and ST 2067-21 §7.1
    /// requires it to include the Table 15 value. A CPL with no
    /// ExtensionProperties at all therefore lacks it too.
    #[test]
    fn app2e_flags_missing_extension_properties() {
        let mut cpl = minimal_cpl();
        cpl.edit_rate = Some(EditRate::new(24, 1));
        cpl.extension_properties = None;
        for (issues, code) in [
            (
                App2E2023.validate_cpl(&cpl),
                st2067_21::ApplicationIdentification
                    .code(App2EEdition::V2023)
                    .unwrap(),
            ),
            (
                App2E2020.validate_cpl(&cpl),
                st2067_21::ApplicationIdentification
                    .code(App2EEdition::V2020)
                    .unwrap(),
            ),
        ] {
            assert!(
                issues.iter().any(|i| i.code == code),
                "Missing ExtensionProperties/ApplicationIdentification should be flagged: {issues:#?}",
            );
        }
    }

    // ── #47: LocaleList / RFC 5646 / ISO 3166-1 validation ──────────────

    // ── #48: Timed text extended validation ──────────────────────────────

    /// Timed text descriptor missing SampleRate should be warned.
    #[test]
    fn core_warns_timed_text_missing_sample_rate() {
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: uuid(10),
                rgba_descriptor: None,
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                iab_essence_descriptor: None,
                dc_timed_text_descriptor: Some(DCTimedTextDescriptor {
                    instance_id: None,
                    linked_track_id: None,
                    sample_rate: None, // Missing!
                    namespace_uri: Some("http://www.w3.org/ns/ttml".to_string()),
                    rfc5646_language_tag_list: vec![LanguageTag::new("en")],
                }),
                isxd_data_essence_descriptor: None,
            }],
        });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "TimedTextSampleRate")),
            "Missing timed text SampleRate should be warned: {:#?}",
            issues,
        );
    }

    /// Timed text descriptor with valid SampleRate should not be warned.
    #[test]
    fn core_accepts_timed_text_with_sample_rate() {
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: uuid(10),
                rgba_descriptor: None,
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                iab_essence_descriptor: None,
                dc_timed_text_descriptor: Some(DCTimedTextDescriptor {
                    instance_id: None,
                    linked_track_id: None,
                    sample_rate: Some(EditRate::new(24, 1)),
                    namespace_uri: Some("http://www.w3.org/ns/ttml".to_string()),
                    rfc5646_language_tag_list: vec![LanguageTag::new("en")],
                }),
                isxd_data_essence_descriptor: None,
            }],
        });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "TimedTextSampleRate")),
            "Valid timed text SampleRate should not be warned: {:#?}",
            issues,
        );
    }

    /// Empty language tag in timed text should be warned.
    #[test]
    fn core_warns_timed_text_empty_language_tag() {
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![EssenceDescriptor {
                id: uuid(10),
                rgba_descriptor: None,
                cdci_descriptor: None,
                wave_pcm_descriptor: None,
                iab_essence_descriptor: None,
                dc_timed_text_descriptor: Some(DCTimedTextDescriptor {
                    instance_id: None,
                    linked_track_id: None,
                    sample_rate: Some(EditRate::new(24, 1)),
                    namespace_uri: Some("http://www.w3.org/ns/ttml".to_string()),
                    rfc5646_language_tag_list: vec![LanguageTag::new("")],
                }),
                isxd_data_essence_descriptor: None,
            }],
        });
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "TimedTextEmptyLanguageTag")),
            "Empty language tag should be warned: {:#?}",
            issues,
        );
    }

    /// 2020 Annex H: each tag of the list is an RFC 5646 Language-Tag, not
    /// only a tag that starts with a letter.
    #[test]
    fn core_reports_timed_text_language_tag_not_well_formed() {
        let tagged = |tag: &str| {
            let mut cpl = minimal_cpl();
            cpl.essence_descriptor_list = Some(EssenceDescriptorList {
                essence_descriptors: vec![EssenceDescriptor {
                    id: uuid(10),
                    rgba_descriptor: None,
                    cdci_descriptor: None,
                    wave_pcm_descriptor: None,
                    iab_essence_descriptor: None,
                    dc_timed_text_descriptor: Some(DCTimedTextDescriptor {
                        instance_id: None,
                        linked_track_id: None,
                        sample_rate: Some(EditRate::new(24, 1)),
                        namespace_uri: Some("http://www.w3.org/ns/ttml".to_string()),
                        rfc5646_language_tag_list: vec![LanguageTag::new(tag)],
                    }),
                    isxd_data_essence_descriptor: None,
                }],
            });
            CoreConstraints2020
                .validate_cpl(&cpl)
                .into_iter()
                .filter(|i| i.code.ends_with("/TimedTextMalformedLanguageTag"))
                .map(|i| i.code)
                .collect::<Vec<_>>()
        };
        assert!(tagged("en-US").is_empty());
        assert!(tagged("zh-Hant-TW").is_empty());
        for bad in ["123-en", "en_US", "e", "en--US", "en-x"] {
            assert_eq!(
                tagged(bad),
                ["ST2067-2:2020:H/TimedTextMalformedLanguageTag"],
                "{bad}"
            );
        }
    }

    /// §4.2: the variant (10xx) and version (1 to 5) fields of RFC 4122.
    #[test]
    fn rfc4122_form_of_uuids() {
        let form = |s: &str| super::rfc4122_form_problem(&uuid::Uuid::parse_str(s).unwrap());
        assert!(form("6ba7b810-9dad-41d1-80b4-00c04fd430c8").is_none());
        assert!(form("6ba7b810-9dad-51d1-b0b4-00c04fd430c8").is_none());
        assert!(form("6ba7b810-9dad-11d1-80b4-00c04fd430c8").is_none());
        // Variant 110x (Microsoft) and 0xxx (NCS), and versions 0 and 6.
        assert!(form("6ba7b810-9dad-41d1-c0b4-00c04fd430c8").is_some());
        assert!(form("00000000-0000-0000-0000-000000000001").is_some());
        assert!(form("6ba7b810-9dad-01d1-80b4-00c04fd430c8").is_some());
        assert!(form("6ba7b810-9dad-61d1-80b4-00c04fd430c8").is_some());
        let mut cpl = minimal_cpl();
        cpl.id = ImfUuid::parse("6ba7b810-9dad-41d1-c0b4-00c04fd430c8").unwrap();
        let codes: Vec<_> = CoreConstraints2020
            .validate_cpl(&cpl)
            .into_iter()
            .filter(|i| i.message.starts_with("The CPL Id is not an RFC 4122 UUID"))
            .map(|i| i.code)
            .collect();
        assert_eq!(codes, ["ST2067-2:2020:4.2/UuidNotRfc4122"]);
    }

    /// 2020 Annex H: RFC5646LanguageTagList = Language-Tag *( "," Language-Tag ).
    /// The list is read as written: a space around a comma, an empty item and
    /// an empty list do not follow that syntax.
    #[test]
    fn core_reports_timed_text_language_tag_list_syntax() {
        let listed = |list: &str| {
            let xml = format!(
                "<DCTimedTextDescriptor><RFC5646LanguageTagList>{list}</RFC5646LanguageTagList>\
                 </DCTimedTextDescriptor>"
            );
            let tt: DCTimedTextDescriptor = quick_xml::de::from_str(&xml).unwrap();
            let mut cpl = minimal_cpl();
            cpl.essence_descriptor_list = Some(EssenceDescriptorList {
                essence_descriptors: vec![EssenceDescriptor {
                    id: uuid(10),
                    rgba_descriptor: None,
                    cdci_descriptor: None,
                    wave_pcm_descriptor: None,
                    iab_essence_descriptor: None,
                    dc_timed_text_descriptor: Some(DCTimedTextDescriptor {
                        sample_rate: Some(EditRate::new(24, 1)),
                        ..tt
                    }),
                    isxd_data_essence_descriptor: None,
                }],
            });
            let mut codes: Vec<_> = CoreConstraints2020
                .validate_cpl(&cpl)
                .into_iter()
                .filter(|i| i.code.contains("LanguageTag"))
                .map(|i| i.code)
                .collect();
            codes.sort();
            codes.dedup();
            codes
        };
        const EMPTY: &str = "ST2067-2:2020:H/TimedTextEmptyLanguageTag";
        const MALFORMED: &str = "ST2067-2:2020:H/TimedTextMalformedLanguageTag";
        assert!(listed("en").is_empty());
        assert!(listed("en,fr-CA").is_empty());
        assert_eq!(listed("en, fr"), [MALFORMED]);
        assert_eq!(listed("en,,fr"), [EMPTY]);
        assert_eq!(listed("en,"), [EMPTY]);
        assert_eq!(listed(""), [EMPTY]);
    }

    // ── #43: Digital Signatures notice ───────────────────────────────────

    /// Asset Identification is ST 2067-2:2013 §7.2 (Table 18) and
    /// ST 2067-2:2016/2020 §7.3.1 (Table 19). The CplIdAssetMapMismatch code
    /// carries the clause of the edition validated against, and only fires
    /// for a CPL loaded through an AssetMap under another Id.
    /// https://github.com/jpwesselink/imferno/issues/81
    #[test]
    fn cpl_id_assetmap_mismatch_code_is_edition_exact() {
        for (edition, expected) in [
            (
                &CoreConstraints2013 as &dyn ConstraintsValidator,
                "ST2067-2:2013:7.2/CplIdAssetMapMismatch",
            ),
            (
                &CoreConstraints2016,
                "ST2067-2:2016:7.3.1/CplIdAssetMapMismatch",
            ),
            (
                &CoreConstraints2020,
                "ST2067-2:2020:7.3.1/CplIdAssetMapMismatch",
            ),
        ] {
            let mismatches = |cpl: &CompositionPlaylist| {
                edition
                    .validate_cpl(cpl)
                    .into_iter()
                    .filter(|i| i.code.ends_with("/CplIdAssetMapMismatch"))
                    .collect::<Vec<_>>()
            };
            let mut cpl = minimal_cpl();
            assert!(
                mismatches(&cpl).is_empty(),
                "{}: standalone CPL",
                edition.spec_id()
            );
            cpl.assetmap_asset_id = Some(cpl.id);
            assert!(
                mismatches(&cpl).is_empty(),
                "{}: same Id",
                edition.spec_id()
            );
            cpl.assetmap_asset_id = Some(uuid(200));
            let found = mismatches(&cpl);
            assert_eq!(found.len(), 1, "{}: {found:#?}", edition.spec_id());
            assert_eq!(found[0].code, expected);
            assert_eq!(found[0].severity, Severity::Error);
        }
    }

    // ═════════════════════════════════════════════════════════════════════════
    // Normative-claim gap closure: CDCI Table 8
    // ═════════════════════════════════════════════════════════════════════════

    /// Table 8: SampledHeight ≠ StoredHeight shall be flagged.
    #[test]
    fn app2e_flags_cdci_sampled_height_mismatch() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.sampled_height = Some(720); // ≠ stored_height (1080)
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2.1/SampledHeight")),
            "Should flag SampledHeight ≠ StoredHeight: {:#?}",
            issues,
        );
    }

    /// Table 8: SampledYOffset non-zero shall be flagged.
    #[test]
    fn app2e_flags_cdci_sampled_y_offset_nonzero() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.sampled_y_offset = Some(1);
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2.1/SampledYOffset")),
            "Should flag SampledYOffset ≠ 0: {:#?}",
            issues,
        );
    }

    /// Table 8: SampledXOffset non-zero shall be flagged.
    #[test]
    fn app2e_flags_cdci_sampled_x_offset_nonzero() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.sampled_x_offset = Some(5);
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2.1/SampledXOffset")),
            "Should flag SampledXOffset ≠ 0: {:#?}",
            issues,
        );
    }

    /// Table 8: Missing CodingEquations shall be flagged.
    #[test]
    fn app2e_flags_cdci_coding_equations_missing() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.coding_equations = None;
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2.1/CodingEquations")),
            "Should flag missing CodingEquations: {:#?}",
            issues,
        );
    }

    /// §6.2.3: Unrecognized CodingEquations UL shall be flagged.
    #[test]
    fn app2e_flags_cdci_coding_equations_unknown() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.coding_equations = Some(CodingEquations::Unknown(
                        "06.0e.2b.34.04.01.01.0d.04.01.01.01.ff.00.00.00".to_string(),
                    ));
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2.3")),
            "Should flag unknown CodingEquations UL: {:#?}",
            issues,
        );
    }

    /// Table 8: Missing TransferCharacteristic shall be flagged.
    #[test]
    fn app2e_flags_cdci_transfer_characteristic_missing() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.transfer_characteristic = None;
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "6.2.1/TransferCharacteristic")),
            "Should flag missing TransferCharacteristic: {:#?}",
            issues,
        );
    }

    /// §6.2.2: Unrecognized TransferCharacteristic UL shall be flagged.
    #[test]
    fn app2e_flags_cdci_transfer_characteristic_unknown() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.transfer_characteristic = Some(TransferCharacteristic::Unknown(
                        "06.0e.2b.34.04.01.01.0d.04.01.01.01.ff.00.00.00".to_string(),
                    ));
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2.2")),
            "Should flag unknown TransferCharacteristic UL: {:#?}",
            issues,
        );
    }

    /// Table 8: Missing ColorPrimaries shall be flagged.
    #[test]
    fn app2e_flags_cdci_color_primaries_missing() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.color_primaries = None;
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2.1/ColorPrimaries")),
            "Should flag missing ColorPrimaries: {:#?}",
            issues,
        );
    }

    /// §6.2.4: Unrecognized ColorPrimaries UL shall be flagged.
    #[test]
    fn app2e_flags_cdci_color_primaries_unknown() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.color_primaries = Some(ColorPrimaries::Unknown(
                        "06.0e.2b.34.04.01.01.0d.04.01.01.01.ff.00.00.00".to_string(),
                    ));
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.2.4")),
            "Should flag unknown ColorPrimaries UL: {:#?}",
            issues,
        );
    }

    // ═════════════════════════════════════════════════════════════════════════
    // Normative-claim gap closure: CDCI Table 12
    // ═════════════════════════════════════════════════════════════════════════

    /// Table 12: HorizontalSubsampling ≠ {1,2} shall be flagged.
    #[test]
    fn app2e_flags_cdci_horizontal_subsampling_invalid() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.horizontal_subsampling = Some(3);
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "6.4.2/HorizontalSubsampling")),
            "Should flag HorizontalSubsampling=3: {:#?}",
            issues,
        );
    }

    /// Table 12: Missing HorizontalSubsampling shall be flagged.
    #[test]
    fn app2e_flags_cdci_horizontal_subsampling_missing() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.horizontal_subsampling = None;
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "6.4.2/HorizontalSubsampling")),
            "Should flag missing HorizontalSubsampling: {:#?}",
            issues,
        );
    }

    /// Table 12: ColorSiting non-zero shall be flagged.
    #[test]
    fn app2e_flags_cdci_color_siting_nonzero() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.color_siting = Some(3);
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.4.1/ColorSiting")),
            "Should flag ColorSiting ≠ 0: {:#?}",
            issues,
        );
    }

    /// Table 12: Missing ColorSiting shall be flagged.
    #[test]
    fn app2e_flags_cdci_color_siting_missing() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.color_siting = None;
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.4.1/ColorSiting")),
            "Should flag missing ColorSiting: {:#?}",
            issues,
        );
    }

    /// Table 12: VerticalSubsampling ≠ 1 shall be flagged.
    #[test]
    fn app2e_flags_cdci_vertical_subsampling_invalid() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.vertical_subsampling = Some(2);
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "6.4.1/VerticalSubsampling")),
            "Should flag VerticalSubsampling ≠ 1: {:#?}",
            issues,
        );
    }

    /// Table 12 (2020/2023; 2026 Table 11): "Black Ref Level | Shall be
    /// present", likewise White Ref level and Color Range. An absent item is
    /// reported under §6.4.1 (2026 §7.4.1) whatever the colour system.
    #[test]
    fn app2e_flags_cdci_ref_levels_missing() {
        type Mutation = fn(&mut CDCIDescriptor);
        let cases: [(&str, Mutation); 3] = [
            ("BlackRefLevel", |c| c.black_ref_level = None),
            ("WhiteRefLevel", |c| c.white_ref_level = None),
            ("ColorRange", |c| c.color_range = None),
        ];
        for (item, mutate) in cases {
            let mut cpl = cpl_with_cdci_descriptor(
                ColorPrimaries::Bt709,
                TransferCharacteristic::Bt709,
                CodingEquations::Bt709,
                10,
            );
            mutate(cdci_mut(&mut cpl));
            for (v, code) in [
                (
                    &App2E2020 as &dyn ConstraintsValidator,
                    "ST2067-21:2020:6.4.1/RefLevelMissing",
                ),
                (&App2E2023, "ST2067-21:2023:6.4.1/RefLevelMissing"),
                (&App2E2026, "ST2067-21:2026:7.4.1/RefLevelMissing"),
            ] {
                let found: Vec<_> = v
                    .validate_cpl(&cpl)
                    .into_iter()
                    .filter(|i| i.code == code)
                    .collect();
                assert!(
                    found.len() == 1 && found[0].full_text().contains(item),
                    "{}: missing {item} must be reported once: {found:#?}",
                    v.spec_id()
                );
            }
        }
    }

    /// 2023 Table 8 / 2026 Table 7: DisplayF2Offset "Shall be present if
    /// interlaced structure is used".
    #[test]
    fn app2e_flags_interlaced_without_display_f2_offset() {
        let mut cpl = cpl_1080i(EditRate::new(25, 1));
        assert!(!App2E2023
            .validate_cpl(&cpl)
            .iter()
            .any(|i| i.code.ends_with("/DisplayF2Offset")));
        cdci_mut(&mut cpl).display_f2_offset = None;
        for (v, code) in [
            (
                &App2E2020 as &dyn ConstraintsValidator,
                "ST2067-21:2020:6.2.1/DisplayF2Offset",
            ),
            (&App2E2023, "ST2067-21:2023:6.2.1/DisplayF2Offset"),
            (&App2E2026, "ST2067-21:2026:7.2.1.1/DisplayF2Offset"),
        ] {
            assert!(
                v.validate_cpl(&cpl).iter().any(|i| i.code == code),
                "{}: interlaced without DisplayF2Offset must give {code}",
                v.spec_id()
            );
        }
    }

    /// ST 2067-21:2020/2023 §7.2 (2026 §8.2): "all image essence
    /// characteristics specified in Section 5" and the JPEG 2000 profile
    /// (2020) / Encoding Constraints (2023, 2026) remain constant within a
    /// composition. Two image descriptors of the same colour system that
    /// differ in another Section 5 characteristic, or in JPEG 2000 profile,
    /// are heterogeneous.
    #[test]
    fn app2e_homogeneous_image_essence_compares_section_5_characteristics() {
        let two = |second: &dyn Fn(&mut CDCIDescriptor)| {
            let mut cpl = cpl_with_cdci_descriptor(
                ColorPrimaries::Bt709,
                TransferCharacteristic::Bt709,
                CodingEquations::Bt709,
                10,
            );
            let first = cpl
                .essence_descriptor_list
                .as_ref()
                .unwrap()
                .essence_descriptors[0]
                .clone();
            let mut other = first.clone();
            other.id = uuid(11);
            second(other.cdci_descriptor.as_mut().unwrap());
            cpl.essence_descriptor_list
                .as_mut()
                .unwrap()
                .essence_descriptors
                .push(other);
            cpl.segment_list.segments[0]
                .sequence_list
                .main_image_sequences[0]
                .resource_list
                .resources
                .push(make_resource(Some(uuid(11))));
            cpl
        };
        let flagged = |cpl: &CompositionPlaylist| {
            [
                (
                    &App2E2020 as &dyn ConstraintsValidator,
                    "ST2067-21:2020:7.2/HomogeneousImageEssence",
                ),
                (&App2E2023, "ST2067-21:2023:7.2/HomogeneousImageEssence"),
                (&App2E2026, "ST2067-21:2026:8.2/HomogeneousImageEssence"),
            ]
            .iter()
            .all(|(v, code)| v.validate_cpl(cpl).iter().any(|i| i.code == *code))
        };
        let clean = |cpl: &CompositionPlaylist| {
            !App2E2023
                .validate_cpl(cpl)
                .iter()
                .any(|i| i.code.ends_with("/HomogeneousImageEssence"))
        };

        // Identical apart from InstanceID: homogeneous.
        assert!(clean(&two(&|c| c.instance_id = Some("x".into()))));

        type Mutation = Box<dyn Fn(&mut CDCIDescriptor)>;
        let cases: Vec<(&str, Mutation)> = vec![
            (
                "frame size",
                Box::new(|c| {
                    c.stored_width = Some(1280);
                    c.stored_height = Some(720);
                }),
            ),
            ("bit depth", Box::new(|c| c.component_depth = Some(12))),
            ("sampling", Box::new(|c| c.horizontal_subsampling = Some(1))),
            (
                "frame rate",
                Box::new(|c| c.sample_rate = Some(EditRate::new(25, 1))),
            ),
            (
                "frame structure",
                Box::new(|c| {
                    c.frame_layout = Some("SeparateFields".into());
                    c.stored_height = Some(540);
                }),
            ),
            (
                "JPEG 2000 profile",
                Box::new(|c| c.picture_compression = Some(VideoCodec::Jpeg2000Imf2k)),
            ),
        ];
        for (name, mutate) in cases {
            assert!(
                flagged(&two(mutate.as_ref())),
                "image descriptors differing in {name} are heterogeneous"
            );
        }
    }

    /// Two interlaced descriptors of one composition, one giving SampleRate
    /// as the frame rate (25) and one as the field rate (50): ST 377-1 G.2.2
    /// allows both (working group #33), so the frame rate is the same and
    /// the composition is homogeneous.
    #[test]
    fn app2e_homogeneous_image_essence_equates_interlaced_field_and_frame_rate() {
        let mut cpl = cpl_1080i(EditRate::new(25, 1));
        cdci_mut(&mut cpl).sample_rate = Some(EditRate::new(25, 1));
        let mut other = cpl
            .essence_descriptor_list
            .as_ref()
            .unwrap()
            .essence_descriptors[0]
            .clone();
        other.id = uuid(11);
        other.cdci_descriptor.as_mut().unwrap().sample_rate = Some(EditRate::new(50, 1));
        cpl.essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors
            .push(other);
        cpl.segment_list.segments[0]
            .sequence_list
            .main_image_sequences[0]
            .resource_list
            .resources
            .push(make_resource(Some(uuid(11))));
        for v in [
            &App2E2020 as &dyn ConstraintsValidator,
            &App2E2023,
            &App2E2026,
        ] {
            let issues = v.validate_cpl(&cpl);
            assert!(
                !issues
                    .iter()
                    .any(|i| i.code.ends_with("/HomogeneousImageEssence")),
                "{}: SampleRate 25 vs 50 on interlaced descriptors is one frame rate: {issues:#?}",
                v.spec_id()
            );
        }
    }

    /// Table 12 (2020/2023; 2026 Table 11) says only "Vertical Subsampling
    /// | Shall be 01h." -- unlike Color Siting and the ref levels it has no
    /// "Shall be present". ST 377-1:2019 G.2.28 gives the item a default of
    /// one and G.2.27 lists 4:4:4 / 4:2:2 as "1 (or omitted)", so an absent
    /// item carries 01h and conforms. Its value is still checked when present.
    #[test]
    fn app2e_accepts_cdci_vertical_subsampling_missing() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        cdci_mut(&mut cpl).vertical_subsampling = None;
        for v in [
            &App2E2020 as &dyn ConstraintsValidator,
            &App2E2023,
            &App2E2026,
        ] {
            let issues = v.validate_cpl(&cpl);
            assert!(
                !issues
                    .iter()
                    .any(|i| i.code.ends_with("/VerticalSubsampling")),
                "{}: absent VerticalSubsampling (default 1) must not be flagged: {issues:#?}",
                v.spec_id()
            );
        }
    }

    /// Table 12: ComponentDepth not in {8,10,12,16} shall be flagged.
    #[test]
    fn app2e_flags_cdci_component_depth_invalid() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.component_depth = Some(14);
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.4.1/ComponentDepth")),
            "Should flag ComponentDepth=14: {:#?}",
            issues,
        );
    }

    /// Table 12: Missing ComponentDepth shall be flagged.
    #[test]
    fn app2e_flags_cdci_component_depth_missing() {
        let mut cpl = cpl_with_cdci_descriptor(
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
            10,
        );
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut cdci) = ed.cdci_descriptor {
                    cdci.component_depth = None;
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.4.1/ComponentDepth")),
            "Should flag missing ComponentDepth: {:#?}",
            issues,
        );
    }

    // ═════════════════════════════════════════════════════════════════════════
    // Normative-claim gap closure: RGBA Table 10/11
    // ═════════════════════════════════════════════════════════════════════════

    /// Table 10: Missing ComponentMaxRef shall be flagged.
    #[test]
    fn app2e_flags_rgba_component_max_ref_missing() {
        let mut cpl =
            cpl_with_rgba_descriptor(ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084);
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut rgba) = ed.rgba_descriptor {
                    rgba.component_max_ref = None;
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.3.1/ComponentMaxRef")),
            "Should flag missing ComponentMaxRef: {:#?}",
            issues,
        );
    }

    /// Table 10: Missing ComponentMinRef shall be flagged.
    #[test]
    fn app2e_flags_rgba_component_min_ref_missing() {
        let mut cpl =
            cpl_with_rgba_descriptor(ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084);
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut rgba) = ed.rgba_descriptor {
                    rgba.component_min_ref = None;
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.3.1/ComponentMinRef")),
            "Should flag missing ComponentMinRef: {:#?}",
            issues,
        );
    }

    /// Table 10: Missing ScanningDirection shall be flagged.
    #[test]
    fn app2e_flags_rgba_scanning_direction_missing() {
        let mut cpl =
            cpl_with_rgba_descriptor(ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084);
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut rgba) = ed.rgba_descriptor {
                    rgba.scanning_direction = None;
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "6.3.1/ScanningDirection")),
            "Should flag missing ScanningDirection: {:#?}",
            issues,
        );
    }

    /// Table 10: Wrong ScanningDirection shall be flagged.
    #[test]
    fn app2e_flags_rgba_scanning_direction_wrong() {
        let mut cpl =
            cpl_with_rgba_descriptor(ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084);
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut rgba) = ed.rgba_descriptor {
                    rgba.scanning_direction =
                        Some("ScanningDirection_RightToLeftBottomToTop".to_string());
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "6.3.1/ScanningDirection")),
            "Should flag wrong ScanningDirection: {:#?}",
            issues,
        );
    }

    /// Table 11: ComponentMinRef/MaxRef mismatch for QE.1 / QE.2 shall be flagged.
    #[test]
    fn app2e_flags_rgba_table11_ref_mismatch() {
        let mut cpl =
            cpl_with_rgba_descriptor(ColorPrimaries::Bt709, TransferCharacteristic::Bt709);
        if let Some(ref mut edl) = cpl.essence_descriptor_list {
            for ed in &mut edl.essence_descriptors {
                if let Some(ref mut rgba) = ed.rgba_descriptor {
                    // min_ref=0 → QE.2 at 10-bit expects max=1023,
                    // but set max=940 which is QE.1 → mismatch.
                    rgba.component_min_ref = Some(0);
                    rgba.component_max_ref = Some(940);
                }
            }
        }
        let v = App2E2023;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "6.3.2/")),
            "Should flag Table11 ref mismatch: {:#?}",
            issues,
        );
    }

    // ═════════════════════════════════════════════════════════════════════════
    // Normative-claim gap closure: UniqueResourceId
    // ═════════════════════════════════════════════════════════════════════════

    /// Duplicate Resource Id across sequences shall be flagged.
    #[test]
    fn core_flags_duplicate_resource_id() {
        let mut cpl = minimal_cpl();
        let dup_id = uuid(42);
        let mut sl = empty_sequence_list();
        sl.main_image_sequences.push(MainImageSequence {
            id: uuid(3),
            track_id: uuid(4),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: dup_id,
                    annotation: None,
                    edit_rate: None,
                    intrinsic_duration: 100,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: Some(uuid(10)),
                    track_file_id: Some(uuid(50)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        sl.main_audio_sequences.push(MainAudioSequence {
            id: uuid(5),
            track_id: uuid(6),
            resource_list: ResourceList {
                resources: vec![Resource {
                    id: dup_id, // Same ID as above → duplicate
                    annotation: None,
                    edit_rate: None,
                    intrinsic_duration: 100,
                    entry_point: None,
                    source_duration: None,
                    source_encoding: Some(uuid(11)),
                    track_file_id: Some(uuid(51)),
                    repeat_count: None,
                    key_id: None,
                    hash: None,
                    left_eye: None,
                    right_eye: None,
                    markers: vec![],
                }],
            },
        });
        cpl.segment_list.segments[0].sequence_list = sl;
        let v = CoreConstraints2020;
        let issues = v.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "UniqueResourceId")),
            "Should flag duplicate resource ID: {:#?}",
            issues,
        );
    }

    /// Regression guard: emitted validator codes should never fall back to :General paragraph.
    #[test]
    fn emitted_codes_do_not_use_general_fallback() {
        let mut cpl = minimal_cpl();
        cpl.edit_rate = None;
        cpl.issue_date = "invalid-date".to_string();

        let core_issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !core_issues.iter().any(|i| mentions(i, ":General/")),
            "Core validator emitted :General fallback codes: {:#?}",
            core_issues,
        );

        let app2e_issues = App2E2023.validate_cpl(&cpl);
        assert!(
            !app2e_issues.iter().any(|i| mentions(i, ":General/")),
            "App2E validator emitted :General fallback codes: {:#?}",
            app2e_issues,
        );
    }

    // ── XSD constraint helpers ────────────────────────────────────────────────
    // helper_timecode_address_* and helper_total_running_time_* were deleted
    // along with the helper functions they exercised (gutted as part of the
    // runtime-XSD migration).

    // ── XSD: TotalRunningTime pattern ────────────────────────────────────────

    /// XSD §37-41: `TotalRunningTime` carries pattern
    /// `[0-9][0-9]:[0-5][0-9]:[0-5][0-9]` — "2:30:00" fails it (missing
    /// leading zero on the hours field).
    #[test]
    fn core_flags_invalid_total_running_time() {
        let xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>2024-01-01T00:00:00Z</IssueDate>
            <ContentTitle>Test</ContentTitle>
            <EditRate>24 1</EditRate>
            <TotalRunningTime>2:30:00</TotalRunningTime>
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList/>
            </Segment></SegmentList>
        </CompositionPlaylist>"#;
        let cpl =
            crate::cpl::parse_cpl(xml).expect("should parse despite invalid TotalRunningTime");
        let issues = CoreConstraints2013.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "TotalRunningTime")),
            "Invalid TotalRunningTime format should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_valid_total_running_time() {
        let mut cpl = minimal_cpl();
        cpl.total_running_time = Some("02:30:00".to_string());
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "TotalRunningTime")),
            "Valid TotalRunningTime should be accepted: {:#?}",
            issues,
        );
    }

    // ── XSD: TimecodeRate > 0 ────────────────────────────────────────────────

    /// XSD §71: `TimecodeRate` is `xs:positiveInteger` — zero fails the
    /// built-in derived-type lower bound (`positive` = ≥ 1).
    #[test]
    fn core_flags_timecode_rate_zero() {
        let xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>2024-01-01T00:00:00Z</IssueDate>
            <ContentTitle>Test</ContentTitle>
            <CompositionTimecode>
                <TimecodeDropFrame>false</TimecodeDropFrame>
                <TimecodeRate>0</TimecodeRate>
                <TimecodeStartAddress>00:00:00:00</TimecodeStartAddress>
            </CompositionTimecode>
            <EditRate>24 1</EditRate>
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList/>
            </Segment></SegmentList>
        </CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml).expect("should parse despite zero TimecodeRate");
        let issues = CoreConstraints2013.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "TimecodeRate")),
            "TimecodeRate of 0 should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_positive_timecode_rate() {
        let mut cpl = minimal_cpl();
        cpl.composition_timecode = Some(CompositionTimecode {
            timecode_drop_frame: Some(false),
            timecode_rate: Some(24),
            timecode_start_address: Some("00:00:00:00".to_string()),
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues
                .iter()
                .any(|i| mentions(i, "CompositionTimecodeRateZero")),
            "Positive TimecodeRate should be accepted: {:#?}",
            issues,
        );
    }

    // ── XSD: TimecodeStartAddress format ─────────────────────────────────────

    /// XSD §72/75-81: `TimecodeStartAddress` is `cpl:TimecodeType` —
    /// a `xs:string` restricted to a four-field timecode pattern.
    /// "10:00:00" lacks the fourth field and fails the pattern facet.
    #[test]
    fn core_flags_invalid_timecode_start_address() {
        let xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>2024-01-01T00:00:00Z</IssueDate>
            <ContentTitle>Test</ContentTitle>
            <CompositionTimecode>
                <TimecodeDropFrame>false</TimecodeDropFrame>
                <TimecodeRate>24</TimecodeRate>
                <TimecodeStartAddress>10:00:00</TimecodeStartAddress>
            </CompositionTimecode>
            <EditRate>24 1</EditRate>
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList/>
            </Segment></SegmentList>
        </CompositionPlaylist>"#;
        let cpl =
            crate::cpl::parse_cpl(xml).expect("should parse despite invalid TimecodeStartAddress");
        let issues = CoreConstraints2013.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "TimecodeStartAddress")),
            "Invalid TimecodeStartAddress format should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_valid_timecode_start_address() {
        let mut cpl = minimal_cpl();
        cpl.composition_timecode = Some(CompositionTimecode {
            timecode_drop_frame: Some(false),
            timecode_rate: Some(24),
            timecode_start_address: Some("10:00:00:00".to_string()),
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues
                .iter()
                .any(|i| mentions(i, "CompositionTimecodeStartAddressFormat")),
            "Valid TimecodeStartAddress should be accepted: {:#?}",
            issues,
        );
    }

    // ── XSD: ContentVersionList non-empty ────────────────────────────────────

    #[test]
    fn core_flags_empty_content_version_list() {
        let mut cpl = minimal_cpl();
        cpl.content_version_list = Some(ContentVersionList {
            content_versions: vec![],
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "ContentVersionListEmpty")),
            "Empty ContentVersionList should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_non_empty_content_version_list() {
        let mut cpl = minimal_cpl();
        cpl.content_version_list = Some(ContentVersionList {
            content_versions: vec![ContentVersion {
                id: "urn:uuid:00000000-0000-0000-0000-000000000001".to_string(),
                label_text: Some(LanguageString {
                    text: "v1".to_string(),
                    language: None,
                }),
            }],
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues
                .iter()
                .any(|i| mentions(i, "ContentVersionListEmpty")),
            "Non-empty ContentVersionList should be accepted: {:#?}",
            issues,
        );
    }

    // ── XSD: LocaleList non-empty ─────────────────────────────────────────────

    /// XSD §43-49: `LocaleList` requires `Locale maxOccurs=unbounded`
    /// with default `minOccurs=1`, so an empty LocaleList trips
    /// `ElementMissing/Locale` at the schema level.
    #[test]
    fn core_flags_empty_locale_list() {
        let xml = r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>2024-01-01T00:00:00Z</IssueDate>
            <ContentTitle>Test</ContentTitle>
            <EditRate>24 1</EditRate>
            <LocaleList/>
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList/>
            </Segment></SegmentList>
        </CompositionPlaylist>"#;
        let cpl = crate::cpl::parse_cpl(xml).expect("should parse despite empty LocaleList");
        let issues = CoreConstraints2013.validate_cpl(&cpl);
        assert!(
            issues.iter().any(|i| mentions(i, "Locale")),
            "Empty LocaleList should be flagged: {:#?}",
            issues,
        );
    }

    #[test]
    fn core_accepts_non_empty_locale_list() {
        let mut cpl = minimal_cpl();
        cpl.locale_list = Some(LocaleList {
            locales: vec![Locale {
                language_list: None,
                region_list: None,
                content_maturity_rating_list: None,
            }],
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            !issues.iter().any(|i| mentions(i, "LocaleListNonEmpty")),
            "Non-empty LocaleList should be accepted: {:#?}",
            issues,
        );
    }

    // ── XSD: EssenceDescriptorList non-empty ─────────────────────────────────

    #[test]
    fn core_flags_empty_essence_descriptor_list() {
        let mut cpl = minimal_cpl();
        cpl.essence_descriptor_list = Some(EssenceDescriptorList {
            essence_descriptors: vec![],
        });
        let issues = CoreConstraints2020.validate_cpl(&cpl);
        assert!(
            issues
                .iter()
                .any(|i| mentions(i, "EssenceDescriptorListEmpty")),
            "Empty EssenceDescriptorList should be flagged: {:#?}",
            issues,
        );
    }

    // ── XSD: ContentMaturityRating.Agency as xs:anyURI ───────────────────────

    // ── Per-edition App #2E: image-characteristics columns ───────────────
    //
    // Fixture values below are taken from the spec tables, not from the
    // validator's constants: ST 2067-21:2020 Table 3 (p6) + Am1:2020 Table 3
    // (p4), ST 2067-21:2023 Table 3 (p7), ST 2067-21:2026 Table 2 (§6.2.1).

    const C1: (ColorPrimaries, TransferCharacteristic, CodingEquations) = (
        ColorPrimaries::Bt601_625,
        TransferCharacteristic::Bt709,
        CodingEquations::Bt601,
    );
    const C2: (ColorPrimaries, TransferCharacteristic, CodingEquations) = (
        ColorPrimaries::Bt601_525,
        TransferCharacteristic::Bt709,
        CodingEquations::Bt601,
    );
    const C3: (ColorPrimaries, TransferCharacteristic, CodingEquations) = (
        ColorPrimaries::Bt709,
        TransferCharacteristic::Bt709,
        CodingEquations::Bt709,
    );
    const C4: (ColorPrimaries, TransferCharacteristic, CodingEquations) = (
        ColorPrimaries::Bt709,
        TransferCharacteristic::XvYcc709,
        CodingEquations::Bt709,
    );
    const C5: (ColorPrimaries, TransferCharacteristic, CodingEquations) = (
        ColorPrimaries::Bt2020,
        TransferCharacteristic::Bt2020,
        CodingEquations::Bt2020Ncl,
    );
    const C7: (ColorPrimaries, TransferCharacteristic, CodingEquations) = (
        ColorPrimaries::Bt2020,
        TransferCharacteristic::PqSt2084,
        CodingEquations::Bt2020Ncl,
    );
    const C8: (ColorPrimaries, TransferCharacteristic, CodingEquations) = (
        ColorPrimaries::Bt2020,
        TransferCharacteristic::Hlg,
        CodingEquations::Bt2020Ncl,
    );

    /// A CDCI descriptor. `height` is the image frame height; for
    /// interlaced the stored height is one field (Table 9).
    #[allow(clippy::too_many_arguments)]
    fn cdci_frame(
        width: u32,
        height: u32,
        interlaced: bool,
        rate: (u32, u32),
        color: (ColorPrimaries, TransferCharacteristic, CodingEquations),
        depth: u32,
        h_sub: u32,
    ) -> CompositionPlaylist {
        let stored_h = if interlaced { height / 2 } else { height };
        let mut cpl =
            cpl_with_image_resolution(width, stored_h, Some(EditRate::new(rate.0, rate.1)));
        let c = cdci_mut(&mut cpl);
        c.frame_layout = Some(
            if interlaced {
                "SeparateFields"
            } else {
                "FullFrame"
            }
            .to_string(),
        );
        if interlaced {
            c.field_dominance = Some(1);
        }
        c.color_primaries = Some(color.0);
        c.transfer_characteristic = Some(color.1);
        c.coding_equations = Some(color.2);
        c.component_depth = Some(depth);
        c.horizontal_subsampling = Some(h_sub);
        c.picture_compression = Some(VideoCodec::Jpeg2000);
        cpl
    }

    /// An RGBA descriptor; `refs` is (ComponentMinRef, ComponentMaxRef).
    fn rgba_frame(
        width: u32,
        height: u32,
        rate: (u32, u32),
        color: (ColorPrimaries, TransferCharacteristic),
        refs: (u32, u32),
    ) -> CompositionPlaylist {
        let mut cpl = cpl_with_rgba_descriptor(color.0, color.1);
        let r = cpl
            .essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors[0]
            .rgba_descriptor
            .as_mut()
            .unwrap();
        r.stored_width = Some(width);
        r.stored_height = Some(height);
        r.sample_rate = Some(EditRate::new(rate.0, rate.1));
        r.component_min_ref = Some(refs.0);
        r.component_max_ref = Some(refs.1);
        r.picture_compression = Some(VideoCodec::Jpeg2000);
        cpl
    }

    fn codes_of(issues: Vec<ValidationIssue>) -> Vec<String> {
        issues.into_iter().map(|i| i.code).collect()
    }

    /// Codes of the ST 2067-21 findings (App #2E 2014/2016 also report the
    /// ST 2067-20 rules they incorporate).
    fn app2e_codes_of(issues: Vec<ValidationIssue>) -> Vec<String> {
        issues
            .into_iter()
            .map(|i| i.code)
            .filter(|c| c.starts_with("ST2067-21:"))
            .collect()
    }

    /// Codes of the image-characteristics findings (all columns differ).
    fn column_findings(v: &dyn ConstraintsValidator, cpl: &CompositionPlaylist) -> Vec<String> {
        v.validate_cpl(cpl)
            .into_iter()
            .filter(|i| i.full_text().contains("fit no column"))
            .map(|i| i.code)
            .collect()
    }

    /// One frame per column of the 2023 Table 3 (and of the 2020 table with
    /// Am1): each fits its column, under both editions.
    #[test]
    fn app2e_table_3_every_column_accepts_a_conforming_frame() {
        let frames = [
            // 1..1920 x 1..1080, interlaced, COLOR.1/2/3, 8/10, 25/30/30000/1001, 4:2:2
            cdci_frame(1920, 1080, true, (30000, 1001), C2, 8, 2),
            cdci_frame(720, 576, true, (25, 1), C1, 10, 2),
            // 1..1920 x 1..1080, progressive, COLOR.1/2/3, 8/10, 24..60, 4:4:4 Y'C'BC'R
            cdci_frame(1920, 1080, false, (50, 1), C1, 10, 1),
            // ... or R'G'B' (QE.1)
            rgba_frame(1920, 1080, (60000, 1001), (C3.0, C3.1), (16, 235)),
            // 1..3840 x 1..2160 4:2:2: COLOR.4 8/10, COLOR.3 8..16, COLOR.5/8 10/12, COLOR.7 10/12/16
            cdci_frame(3840, 2160, false, (24, 1), C4, 10, 2),
            cdci_frame(3840, 2160, false, (60, 1), C3, 16, 2),
            cdci_frame(3840, 2160, false, (25, 1), C5, 12, 2),
            cdci_frame(3840, 2160, false, (24000, 1001), C8, 10, 2),
            cdci_frame(3840, 2160, false, (30, 1), C7, 16, 2),
            // 1..4096 x 1..3112 R'G'B' 4:4:4: COLOR.3 8..16, COLOR.5/8 10/12,
            // COLOR.6/7 10/12/16, 24..60 and 120, QE.1/QE.2
            rgba_frame(4096, 3112, (120, 1), (C3.0, C3.1), (0, 255)),
            rgba_frame(4096, 2160, (24, 1), (C5.0, C5.1), (0, 4095)),
            rgba_frame(
                4096,
                2160,
                (24, 1),
                (ColorPrimaries::Bt2020, TransferCharacteristic::Hlg),
                (64, 940),
            ),
            rgba_frame(
                3996,
                2160,
                (48, 2),
                (ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084),
                (0, 65535),
            ),
            rgba_frame(4096, 1716, (120, 1), (C7.0, C7.1), (256, 3760)),
        ];
        for cpl in &frames {
            assert_eq!(column_findings(&App2E2023, cpl), Vec::<String>::new());
            assert_eq!(column_findings(&App2E2020, cpl), Vec::<String>::new());
        }
    }

    /// Characteristics each allowed somewhere in Table 3 but not together in
    /// one column are rejected, with the differing characteristic's code.
    #[test]
    fn app2e_table_3_rejects_combinations_that_fit_no_single_column() {
        let cases = [
            // COLOR.4 is 8/10 bit only.
            (
                cdci_frame(3840, 2160, false, (24, 1), C4, 12, 2),
                "6.4.1/ComponentDepth",
            ),
            // COLOR.5 has no 8-bit column.
            (
                cdci_frame(3840, 2160, false, (24, 1), C5, 8, 2),
                "6.4.1/ComponentDepth",
            ),
            // Progressive 4:2:2 with COLOR.1 (only COLOR.3 has a 4:2:2
            // progressive column among COLOR.1/2/3).
            (
                cdci_frame(1920, 1080, false, (25, 1), C1, 10, 2),
                "6.4.2/HorizontalSubsampling",
            ),
            // 120 fps exists only for R'G'B'.
            (
                cdci_frame(3840, 2160, false, (120, 1), C3, 10, 2),
                "5.2/FrameRate",
            ),
            // R'G'B' COLOR.1 is QE.1 only (1..1920 column).
            (
                rgba_frame(1920, 1080, (24, 1), (C1.0, C1.1), (0, 1023)),
                "6.3.2/ComponentRefValues",
            ),
            // R'G'B' COLOR.4: no R'G'B' column lists COLOR.4.
            (
                rgba_frame(1920, 1080, (24, 1), (C4.0, C4.1), (64, 940)),
                "6.2/ColorSystem",
            ),
            // Y'C'BC'R 4:4:4 exists only for COLOR.1/2/3 (1..1920 column).
            (
                cdci_frame(1920, 1080, false, (24, 1), C5, 10, 1),
                "6.4.2/HorizontalSubsampling",
            ),
        ];
        for (cpl, suffix) in &cases {
            for (v, label) in [
                (&App2E2023 as &dyn ConstraintsValidator, "ST2067-21:2023:"),
                (&App2E2020, "ST2067-21:2020:"),
            ] {
                let found = column_findings(v, cpl);
                assert!(
                    found.iter().any(|c| *c == format!("{label}{suffix}")),
                    "expected {label}{suffix}, got {found:?}",
                );
            }
        }
    }

    /// ST 2067-21:2026 Table 2 (§6.2.1): 4:2:2 Y'C'BC'R COLOR.3/5/7/8 up to
    /// 1..7680 x 1..4320, R'G'B' up to 1..8192 x 1..6224, COLOR.4 still
    /// 1..3840 x 1..2160, and a 1..1920 progressive 4:2:2 COLOR.1/2/3 column.
    /// None of these fit the 2023 table.
    #[test]
    fn app2e_2026_table_2_columns_differ_from_2023() {
        let only_2026 = [
            cdci_frame(7680, 4320, false, (24, 1), C7, 12, 2),
            cdci_frame(7680, 4320, false, (60, 1), C3, 8, 2),
            rgba_frame(
                8192,
                6224,
                (120, 1),
                (ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084),
                (0, 65535),
            ),
            cdci_frame(1920, 1080, false, (25, 1), C1, 10, 2),
        ];
        for cpl in &only_2026 {
            assert_eq!(column_findings(&App2E2026, cpl), Vec::<String>::new());
            assert!(!column_findings(&App2E2023, cpl).is_empty());
        }
        let c4_8k = cdci_frame(7680, 4320, false, (24, 1), C4, 10, 2);
        assert!(column_findings(&App2E2026, &c4_8k)
            .contains(&"ST2067-21:2026:6.2.1/Resolution".to_string()));
        let too_big = cdci_frame(7681, 4320, false, (24, 1), C3, 10, 2);
        assert!(column_findings(&App2E2026, &too_big)
            .contains(&"ST2067-21:2026:6.2.1/Resolution".to_string()));
    }

    /// 2026 Table 7 (§7.2.1.1): Alpha Transparency "Shall be ignored";
    /// 2020/2023 Table 8: "Shall not be present".
    #[test]
    fn app2e_alpha_transparency_is_ignored_in_2026_only() {
        let mut cpl = cdci_frame(1920, 1080, false, (24, 1), C3, 10, 2);
        cdci_mut(&mut cpl).alpha_transparency = Some("0".to_string());
        let has = |issues: Vec<ValidationIssue>| {
            issues
                .iter()
                .any(|i| i.code.ends_with("/AlphaTransparency"))
        };
        assert!(has(App2E2023.validate_cpl(&cpl)));
        assert!(has(App2E2020.validate_cpl(&cpl)));
        assert!(!has(App2E2026.validate_cpl(&cpl)));
    }

    /// Every code a validator emits carries its own edition's label; rules
    /// that are not in an edition's text are not reported under it.
    #[test]
    fn app2e_validators_emit_only_their_own_edition_codes() {
        let mut broken = cdci_frame(9000, 9000, true, (48, 1), C5, 9, 3);
        {
            let c = cdci_mut(&mut broken);
            c.stored_f2_offset = Some(1);
            c.alpha_transparency = Some("1".to_string());
            c.black_ref_level = Some(1);
            c.picture_compression = Some(VideoCodec::Jpeg2000Ht);
        }
        let mut broken_rgba = rgba_frame(9000, 9000, (48, 1), (C4.0, C4.1), (1, 2));
        broken_rgba
            .essence_descriptor_list
            .as_mut()
            .unwrap()
            .essence_descriptors[0]
            .rgba_descriptor
            .as_mut()
            .unwrap()
            .palette = Some("x".to_string());
        broken.locale_list = Some(LocaleList {
            locales: vec![Locale {
                language_list: Some(LanguageList {
                    languages: vec![LanguageTag::new("")],
                }),
                content_maturity_rating_list: None,
                region_list: Some(RegionList {
                    regions: vec!["usa".to_string()],
                }),
            }],
        });
        // 2014 and 2016 also apply the ST 2067-20 edition they reference
        // (§4.1): ST 2067-20:2013 and :2016.
        for (v, label, st2067_20) in [
            (
                &App2E2014 as &dyn ConstraintsValidator,
                "ST2067-21:2014:",
                Some("ST2067-20:2013:"),
            ),
            (&App2E2016, "ST2067-21:2016:", Some("ST2067-20:2016:")),
            (&App2E2020, "ST2067-21:2020:", None),
            (&App2E2023, "ST2067-21:2023:", None),
            (&App2E2026, "ST2067-21:2026:", None),
        ] {
            for cpl in [&broken, &broken_rgba, &minimal_cpl()] {
                let issues = v.validate_cpl(cpl);
                assert!(!issues.is_empty());
                for i in &issues {
                    assert!(
                        i.code.starts_with(label)
                            || st2067_20.is_some_and(|p| i.code.starts_with(p)),
                        "{} emitted {}",
                        v.spec_id(),
                        i.code
                    );
                }
            }
        }
    }

    // ── ST 2067-21:2014 / 2016 ───────────────────────────────────────────

    fn with_app_id_uri(mut cpl: CompositionPlaylist, uri: &str) -> CompositionPlaylist {
        cpl.extension_properties = Some(ExtensionProperties {
            application_identification: Some(uri.to_string()),
            max_cll: None,
            max_fall: None,
        });
        cpl
    }

    /// ST 2067-21:2014 §6.1.2 (p6): Coding Equations shall be the BT.709 UL
    /// (…02.02.00.00) if COLOR.4 or COLOR.5 is used; §6.1.4 Table 4: COLOR.5
    /// at 10 bit is 64 / 940 / 897.
    #[test]
    fn app2e_2014_color5_uses_bt709_coding_equations() {
        let uri = "http://www.smpte-ra.org/schemas/2067-21/2014";
        let bt709_ce = (
            ColorPrimaries::Bt2020,
            TransferCharacteristic::Bt2020,
            CodingEquations::Bt709,
        );
        let ok = with_app_id_uri(
            cdci_frame(3840, 2160, false, (24, 1), bt709_ce.clone(), 10, 2),
            uri,
        );
        assert_eq!(
            app2e_codes_of(App2E2014.validate_cpl(&ok)),
            Vec::<String>::new()
        );

        // The BT.2020 NCL coding equations of later editions are not the
        // 2014 COLOR.5 value.
        let ncl = with_app_id_uri(cdci_frame(3840, 2160, false, (24, 1), C5, 10, 2), uri);
        assert_eq!(
            app2e_codes_of(App2E2014.validate_cpl(&ncl)),
            vec!["ST2067-21:2014:6.1/ColorSystem"]
        );

        let mut wrong_range = with_app_id_uri(
            cdci_frame(3840, 2160, false, (24, 1), bt709_ce.clone(), 10, 2),
            uri,
        );
        cdci_mut(&mut wrong_range).color_range = Some(1013);
        assert_eq!(
            app2e_codes_of(App2E2014.validate_cpl(&wrong_range)),
            vec!["ST2067-21:2014:6.1.4/ColorRange"]
        );
    }

    /// The 2014 edition only constrains COLOR.4/5 descriptors itself; the
    /// descriptor items governed by ST 2067-20 are reported under
    /// ST 2067-20:2013 (2014 §4.1), never under a later App #2E edition.
    /// ST 2067-20 Table 2 is not applied: ST 2067-21 extends it.
    #[test]
    fn app2e_2014_does_not_apply_later_edition_rules() {
        let uri = "http://www.smpte-ra.org/schemas/2067-21/2014";
        let mut cpl = with_app_id_uri(cdci_frame(4096, 3112, true, (48, 1), C3, 12, 1), uri);
        cdci_mut(&mut cpl).stored_f2_offset = Some(3);
        cdci_mut(&mut cpl).picture_compression = Some(VideoCodec::Mpeg2);
        cdci_mut(&mut cpl).display_f2_offset = Some(0);
        assert_eq!(
            codes_of(App2E2014.validate_cpl(&cpl)),
            vec![
                "ST2067-20:2013:6.1.2/J2KRequired",
                "ST2067-20:2013:6.1.2.1.1/StoredF2Offset",
                // 4096x3112 at 12 bit and 48 frames per second fits neither
                // ST 2067-20 Table 2 nor ST 2067-21:2014 Table 2.
                "ST2067-20:2013:5.1.2/ImageCharacteristics"
            ]
        );
    }

    /// A JPEG 2000 label the codec table does not know (the 2k Digital
    /// Cinema profile, 04010202.03010103) is JPEG 2000: not J2KRequired in
    /// 2014 and 2016, whose profile tables are not checked (ISO/IEC
    /// 15444-1:2004/Amd 3 and Amd 7). Another coding still is.
    #[test]
    fn app2e_2016_jpeg2000_label_is_jpeg2000() {
        for (validator, uri) in [
            (
                &App2E2014 as &dyn ConstraintsValidator,
                "http://www.smpte-ra.org/schemas/2067-21/2014",
            ),
            (&App2E2016, "http://www.smpte-ra.org/schemas/2067-21/2016"),
        ] {
            let mut cpl = with_app_id_uri(cdci_frame(1920, 1080, false, (24, 1), C3, 10, 2), uri);
            cdci_mut(&mut cpl).picture_compression = Some(VideoCodec::Unknown(
                "urn:smpte:ul:060e2b34.0401010d.04010202.03010103".into(),
            ));
            let codes = codes_of(validator.validate_cpl(&cpl));
            assert!(
                !codes.iter().any(|c| c.ends_with("/J2KRequired")),
                "{uri}: {codes:?}"
            );
            cdci_mut(&mut cpl).picture_compression = Some(VideoCodec::Mpeg2);
            let codes = codes_of(validator.validate_cpl(&cpl));
            assert!(
                codes.iter().any(|c| c.ends_with("/J2KRequired")),
                "{uri}: {codes:?}"
            );
        }
    }

    /// The HT-J2K label (04010202.03010801, ISO/IEC 15444-15) is not the
    /// JPEG 2000 of ST 2067-20:2013/2016 and ST 2067-21:2014/2016: they
    /// cite SMPTE ST 422 and ISO/IEC 15444-1 only. J2KRequired.
    #[test]
    fn ht_label_is_not_jpeg2000_before_2020() {
        let ht = "urn:smpte:ul:060e2b34.0401010d.04010202.03010801";
        for (validator, uri) in [
            (
                &App2_2013 as &dyn ConstraintsValidator,
                "http://www.smpte-ra.org/schemas/2067-20/2013",
            ),
            (&App2_2016, "http://www.smpte-ra.org/schemas/2067-20/2016"),
            (&App2E2014, "http://www.smpte-ra.org/schemas/2067-21/2014"),
            (&App2E2016, "http://www.smpte-ra.org/schemas/2067-21/2016"),
        ] {
            let mut cpl = with_app_id_uri(cdci_frame(1920, 1080, false, (24, 1), C3, 10, 2), uri);
            cdci_mut(&mut cpl).picture_compression = Some(VideoCodec::Unknown(ht.into()));
            let codes = codes_of(validator.validate_cpl(&cpl));
            assert!(
                codes.iter().any(|c| c.ends_with("/J2KRequired")),
                "{uri}: {codes:?}"
            );
        }
    }

    /// ST 2067-21:2016 §6.1.1–6.1.3 (p8–9): COLOR.5 and COLOR.7 use the
    /// BT.2020 NCL coding equations; COLOR.6 uses P3D65 primaries with the
    /// ST 2084 transfer characteristic. §6.3 Table 7 (p10): COLOR.5/7 at
    /// 12 bit are 256 / 3760 / 3585.
    #[test]
    fn app2e_2016_colorimetry_items() {
        let uri = "http://www.smpte-ra.org/schemas/2067-21/2016";
        let color7_12_bit = || {
            let mut c7 = with_app_id_uri(cdci_frame(3840, 2160, false, (24, 1), C7, 12, 2), uri);
            {
                let c = cdci_mut(&mut c7);
                c.black_ref_level = Some(256);
                c.white_ref_level = Some(3760);
                c.color_range = Some(3585);
                // §6.1.4: a profile label, not the JPEG 2000 node label.
                c.picture_compression = Some(VideoCodec::Jpeg2000Broadcast);
            }
            c7.extension_properties.as_mut().unwrap().max_cll = Some(1000);
            c7.extension_properties.as_mut().unwrap().max_fall = Some(400);
            c7
        };
        assert_eq!(
            app2e_codes_of(App2E2016.validate_cpl(&color7_12_bit())),
            Vec::<String>::new()
        );

        let bt709_ce = (
            ColorPrimaries::Bt2020,
            TransferCharacteristic::PqSt2084,
            CodingEquations::Bt709,
        );
        let wrong = with_app_id_uri(cdci_frame(3840, 2160, false, (24, 1), bt709_ce, 12, 2), uri);
        assert!(App2E2016
            .validate_cpl(&wrong)
            .iter()
            .any(|i| i.code == "ST2067-21:2016:6.1/ColorSystem"));

        let mut wrong_white = color7_12_bit();
        cdci_mut(&mut wrong_white).white_ref_level = Some(940);
        assert!(App2E2016
            .validate_cpl(&wrong_white)
            .iter()
            .any(|i| i.code == "ST2067-21:2016:6.3/WhiteRefLevel"));

        let c6 = with_app_id_uri(
            rgba_frame(
                4096,
                2160,
                (24, 1),
                (ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084),
                (256, 3760),
            ),
            uri,
        );
        let issues = App2E2016.validate_cpl(&c6);
        assert!(
            !issues.iter().any(|i| i.code.ends_with("/ColorSystem")),
            "{issues:#?}"
        );
        // §7.2: MaxCLL / MaxFALL are 0..1 for COLOR.6/7 — informational.
        assert!(issues
            .iter()
            .any(|i| i.code == "ST2067-21:2016:7.2/MaxCLLMaxFALL" && i.severity == Severity::Info));
    }

    /// 2016 §7.2, 2020 and 2023 §7.5, 2026 §8.3.3: with COLOR.6 or COLOR.7,
    /// zero or one MaxCLL and zero or one MaxFALL, counted in the CPL
    /// document; a repeat no longer stops the CPL from being read.
    #[test]
    fn max_cll_and_max_fall_are_not_repeated() {
        let ns = crate::cpl::ST2067_21_NAMESPACE;
        let doc = |cll: usize, fall: usize| {
            format!(
                "<CompositionPlaylist xmlns=\"http://www.smpte-ra.org/schemas/2067-3/2016\">\
                 <ExtensionProperties>{}{}<MaxCLL>5</MaxCLL></ExtensionProperties>\
                 </CompositionPlaylist>",
                format!("<MaxCLL xmlns=\"{ns}\">1000</MaxCLL>").repeat(cll),
                format!("<n:MaxFALL xmlns:n=\"{ns}\">400</n:MaxFALL>").repeat(fall),
            )
        };
        // The unprefixed MaxCLL in the CPL namespace is not ST 2067-21's.
        assert_eq!(crate::cpl::count_max_cll_max_fall(&doc(2, 1)), (2, 1));
        assert_eq!(crate::cpl::count_max_cll_max_fall(&doc(0, 3)), (0, 3));
        // An ExtensionProperties outside the CPL namespace of the document
        // is not the CPL's: its MaxCLL and MaxFALL are not counted.
        let foreign = format!(
            "<CompositionPlaylist xmlns=\"http://www.smpte-ra.org/schemas/2067-3/2016\">\
             <x:ExtensionProperties xmlns:x=\"urn:other\">\
             <MaxCLL xmlns=\"{ns}\">1</MaxCLL><MaxCLL xmlns=\"{ns}\">2</MaxCLL>\
             <MaxFALL xmlns=\"{ns}\">3</MaxFALL><MaxFALL xmlns=\"{ns}\">4</MaxFALL>\
             </x:ExtensionProperties></CompositionPlaylist>"
        );
        assert_eq!(crate::cpl::count_max_cll_max_fall(&foreign), (0, 0));
        // Nor is one in a CPL namespace other than the document's.
        let other_cpl_ns =
            foreign.replace("urn:other", "http://www.smpte-ra.org/schemas/2067-3/2013");
        assert_eq!(crate::cpl::count_max_cll_max_fall(&other_cpl_ns), (0, 0));
        // The same elements in the document's own namespace are counted.
        let own = foreign.replace("urn:other", "http://www.smpte-ra.org/schemas/2067-3/2016");
        assert_eq!(crate::cpl::count_max_cll_max_fall(&own), (2, 2));
        let ext: ExtensionProperties = quick_xml::de::from_str(
            "<ExtensionProperties><MaxCLL>9</MaxCLL><MaxCLL>8</MaxCLL><MaxFALL>7</MaxFALL></ExtensionProperties>",
        )
        .expect("a repeat is read");
        assert_eq!((ext.max_cll, ext.max_fall), (Some(9), Some(7)));

        let uri = "http://www.smpte-ra.org/schemas/2067-21/2016";
        let c6 = |uri: &str, cll: usize, fall: usize| {
            let mut cpl = with_app_id_uri(
                rgba_frame(
                    4096,
                    2160,
                    (24, 1),
                    (ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084),
                    (0, 4095),
                ),
                uri,
            );
            cpl.source_xml = Some(doc(cll, fall));
            cpl
        };
        let repeated = |v: &dyn ConstraintsValidator, cpl: &CompositionPlaylist| -> Vec<String> {
            v.validate_cpl(cpl)
                .into_iter()
                .map(|i| i.code)
                .filter(|c| c.ends_with("/MaxCLLMaxFALLRepeated"))
                .collect()
        };
        let cases: [(&dyn ConstraintsValidator, &str); 4] = [
            (&App2E2016, "ST2067-21:2016:7.2/MaxCLLMaxFALLRepeated"),
            (&App2E2020, "ST2067-21:2020:7.5/MaxCLLMaxFALLRepeated"),
            (&App2E2023, "ST2067-21:2023:7.5/MaxCLLMaxFALLRepeated"),
            (&App2E2026, "ST2067-21:2026:8.3.3/MaxCLLMaxFALLRepeated"),
        ];
        // None at all is the MaxCLLMaxFALL notice (0..1: optional).
        let mut none = c6(uri, 0, 0);
        none.source_xml = None;
        for (v, code) in [
            (
                &App2E2020 as &dyn ConstraintsValidator,
                "ST2067-21:2020:7.5/MaxCLLMaxFALL",
            ),
            (&App2E2023, "ST2067-21:2023:7.5/MaxCLLMaxFALL"),
            (&App2E2026, "ST2067-21:2026:8.3.3/MaxCLLMaxFALL"),
        ] {
            assert!(v
                .validate_cpl(&none)
                .iter()
                .any(|i| i.code == code && i.severity == Severity::Info));
        }
        for (v, code) in cases {
            assert_eq!(repeated(v, &c6(uri, 2, 1)), [code]);
            assert_eq!(repeated(v, &c6(uri, 1, 2)), [code]);
            assert!(repeated(v, &c6(uri, 1, 1)).is_empty());
            assert!(repeated(v, &c6(uri, 0, 0)).is_empty());
        }
        // COLOR.7 too; not COLOR.3, which this clause leaves alone.
        let c7 = |color| {
            let mut cpl =
                with_app_id_uri(cdci_frame(3840, 2160, false, (24, 1), color, 12, 2), uri);
            cpl.source_xml = Some(doc(2, 2));
            cpl
        };
        let bt2020_pq = (
            ColorPrimaries::Bt2020,
            TransferCharacteristic::PqSt2084,
            CodingEquations::Bt2020Ncl,
        );
        let bt709 = (
            ColorPrimaries::Bt709,
            TransferCharacteristic::Bt709,
            CodingEquations::Bt709,
        );
        assert_eq!(
            repeated(&App2E2020, &c7(bt2020_pq)),
            ["ST2067-21:2020:7.5/MaxCLLMaxFALLRepeated"]
        );
        assert!(repeated(&App2E2020, &c7(bt709)).is_empty());
        // 2014 has no such clause.
        let c6_2014 = c6("http://www.smpte-ra.org/schemas/2067-21/2014", 2, 2);
        assert!(repeated(&App2E2014, &c6_2014).is_empty());

        // The Main Image's descriptor decides, not the first in the list: a
        // COLOR.6 descriptor no Main Image Resource uses does not count.
        let mut not_main = c6(uri, 2, 2);
        let edl = not_main.essence_descriptor_list.as_mut().unwrap();
        let mut c3 = edl.essence_descriptors[0].clone();
        c3.id = uuid(77);
        let r = c3.rgba_descriptor.as_mut().unwrap();
        r.color_primaries = Some(ColorPrimaries::Bt709);
        r.transfer_characteristic = Some(TransferCharacteristic::Bt709);
        edl.essence_descriptors.push(c3);
        not_main.segment_list.segments[0]
            .sequence_list
            .main_image_sequences[0]
            .resource_list
            .resources[0]
            .source_encoding = Some(uuid(77));
        assert!(repeated(&App2E2020, &not_main).is_empty());
        // ...and the same CPL with the Main Image on the COLOR.6 one is.
        not_main.segment_list.segments[0]
            .sequence_list
            .main_image_sequences[0]
            .resource_list
            .resources[0]
            .source_encoding = Some(uuid(10));
        assert_eq!(
            repeated(&App2E2020, &not_main),
            ["ST2067-21:2020:7.5/MaxCLLMaxFALLRepeated"]
        );
    }

    /// ST 2067-21:2016 §6.2 Table 6 (p10): 12-bit R'G'B' is 256/3760 (QE.1)
    /// or 0/4095 (QE.2).
    #[test]
    fn app2e_2016_component_ref_values_12_bit() {
        let uri = "http://www.smpte-ra.org/schemas/2067-21/2016";
        let c = (ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084);
        for refs in [(256, 3760), (0, 4095)] {
            let cpl = with_app_id_uri(rgba_frame(4096, 2160, (24, 1), c.clone(), refs), uri);
            assert!(!App2E2016
                .validate_cpl(&cpl)
                .iter()
                .any(|i| i.code.ends_with("/ComponentRefValues")));
        }
        let cpl = with_app_id_uri(rgba_frame(4096, 2160, (24, 1), c, (0, 3760)), uri);
        assert!(App2E2016
            .validate_cpl(&cpl)
            .iter()
            .any(|i| i.code == "ST2067-21:2016:6.2/ComponentRefValues"));
    }

    /// Pinning an edition against a CPL that declares another edition's
    /// value reports that edition's own clause and value.
    #[test]
    fn app2e_app_id_mismatch_names_the_validated_edition() {
        let cpl = with_app_id_uri(
            cdci_frame(1920, 1080, false, (24, 1), C3, 10, 2),
            "http://www.smpte-ra.org/ns/2067-21/2021",
        );
        let issues = App2E2026.validate_cpl(&cpl);
        let mismatch = issues
            .iter()
            .find(|i| i.code == "ST2067-21:2026:8.1/AppIdMismatch")
            .expect("2026 AppIdMismatch");
        assert!(mismatch
            .full_text()
            .contains("http://www.smpte-ra.org/ns/2067-21/5ED"));
        assert!(App2E2014
            .validate_cpl(&cpl)
            .iter()
            .any(|i| i.code == "ST2067-21:2014:7/AppIdMismatch"));
    }

    /// ST 2067-21:2026 §6.5.2 Table 5 adds a 4097..8192 x 1..6224 column
    /// with the 8K IMF Single/Multi Tile Reversible (Sublevel 0 only) and
    /// 8K IMF Single Tile Lossy (no Sublevel 0) profiles, Mainlevels 1–10.
    /// ULs from the vendored SMPTE Labels register (Labels.xml):
    /// `…04010202.03010403` "8K IMF Single Tile Lossy Profile (Mainlevel 1
    /// Sublevel 1)", `…04010202.03010702` "8K IMF Single/Multi-Tile
    /// Reversible Profile (Mainlevel 1 Sublevel 0)". The 2023 Table 6 has no
    /// 8K column.
    #[test]
    fn app2e_8k_imf_profiles_are_2026_only() {
        for ul in [
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010403",
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010729",
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010702",
        ] {
            let mut cpl = cdci_frame(7680, 4320, false, (24, 1), C3, 10, 2);
            cdci_mut(&mut cpl).picture_compression = Some(VideoCodec::from_ul(ul));
            let j2k = |issues: Vec<ValidationIssue>| {
                issues
                    .into_iter()
                    .filter(|i| mentions(i, "/J2K"))
                    .map(|i| i.code)
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                j2k(App2E2026.validate_cpl(&cpl)),
                Vec::<String>::new(),
                "{ul} at 7680x4320 is a 2026 Table 5 profile"
            );
            assert_eq!(
                j2k(App2E2023.validate_cpl(&cpl)),
                vec!["ST2067-21:2023:5.5.2/J2KProfileNotAllowed".to_string()],
                "{ul}: no 8K profile in 2023 Table 6"
            );

            assert_eq!(
                j2k(App2E2020.validate_cpl(&cpl)),
                vec!["ST2067-21:2020:5.5.2/J2KProfileNotAllowed".to_string()],
                "{ul}: no 8K profile in 2020 Table 6"
            );

            // 8K profiles cover 4097..8192 x 1..6224 only.
            let mut small = cdci_frame(3840, 2160, false, (24, 1), C3, 10, 2);
            cdci_mut(&mut small).picture_compression = Some(VideoCodec::from_ul(ul));
            assert_eq!(
                j2k(App2E2026.validate_cpl(&small)),
                vec!["ST2067-21:2026:6.5.2/J2K8KResolution".to_string()],
            );
        }
        // A lossy IMF profile at Sublevel 0, which no column lists.
        let mut cpl = cdci_frame(1920, 1080, false, (24, 1), C3, 10, 2);
        cdci_mut(&mut cpl).picture_compression = Some(VideoCodec::from_ul(
            "urn:smpte:ul:060e2b34.0401010d.04010202.03010201",
        ));
        let codes: Vec<String> = App2E2026
            .validate_cpl(&cpl)
            .into_iter()
            .map(|i| i.code)
            .filter(|c| c.contains("/J2K"))
            .collect();
        assert_eq!(codes, ["ST2067-21:2026:6.5.2/J2KProfileNotAllowed"]);
    }

    /// Language tags, region codes, ContentMaturityRating and audio sample
    /// rate / quantization are not provisions of ST 2067-21:2023: §5.3 is
    /// Colorimetry (p9), §6.5 the JPEG 2000 Picture Sub Descriptor (p19) and
    /// §7.1 ApplicationIdentification (p20). The App #2E validator does not
    /// report them under any edition.
    #[test]
    fn app2e_does_not_report_rules_from_other_documents() {
        let mut cpl = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: Some(EditRate::new(44100, 1)),
            quantization_bits: None,
            channel_count: None,
            audio_sample_rate: Some(EditRate::new(44100, 1)),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: None,
        });
        let mut wave16 = cpl_with_audio(WAVEPCMDescriptor {
            instance_id: None,
            sample_rate: Some(EditRate::new(48000, 1)),
            quantization_bits: Some(16),
            channel_count: Some(2),
            audio_sample_rate: Some(EditRate::new(48000, 1)),
            linked_track_id: None,
            reference_image_edit_rate: None,
            reference_audio_alignment_level: None,
            sub_descriptors: None,
        });
        for c in [&mut cpl, &mut wave16] {
            c.locale_list = Some(LocaleList {
                locales: vec![Locale {
                    language_list: Some(LanguageList {
                        languages: vec![LanguageTag::new(""), LanguageTag::new("1en")],
                    }),
                    content_maturity_rating_list: Some(ContentMaturityRatingList {
                        ratings: vec![
                            ContentMaturityRating {
                                agency: String::new(),
                                rating: Some("R".to_string()),
                                audience: None,
                            },
                            ContentMaturityRating {
                                agency: "not a uri".to_string(),
                                rating: Some("R".to_string()),
                                audience: None,
                            },
                        ],
                    }),
                    region_list: Some(RegionList {
                        regions: vec!["usa".to_string()],
                    }),
                }],
            });
        }
        let gone = [
            "/EmptyLanguageTag",
            "/MalformedLanguageTag",
            "/RegionCode",
            "/AudioSampleRate",
            "/QuantizationBits",
            "/Required-ChannelCount",
            "/Required-QuantizationBits",
            "/ContentMaturityRating-Agency",
            "/ContentMaturityRating-Agency-URI",
        ];
        for v in [
            &App2E2014 as &dyn ConstraintsValidator,
            &App2E2016,
            &App2E2020,
            &App2E2023,
            &App2E2026,
        ] {
            for c in [&cpl, &wave16] {
                for i in v.validate_cpl(c) {
                    assert!(
                        !gone.iter().any(|g| i.code.ends_with(g)),
                        "{} emitted {}",
                        v.spec_id(),
                        i.code
                    );
                }
            }
        }
        for g in gone {
            assert!(
                !st2067_21::ALL
                    .iter()
                    .filter_map(|r| r.edition_rows().into_iter().nth(3).and_then(|e| e.code))
                    .any(|c| c.ends_with(g)),
                "{g} still in the 2023 code set"
            );
        }
    }

    // ── C1 review: re-emitted structure rules ────────────────────────────────

    /// A CPL in the ST 2067-3 `year` namespace with `title` and `sequences`
    /// in its single Segment.
    fn c1_cpl(year: &str, title: &str, sequences: &str) -> CompositionPlaylist {
        let core = if year == "2013" { "2013" } else { "2016" };
        let xml = format!(
            r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/{year}" xmlns:cc="http://www.smpte-ra.org/schemas/2067-2/{core}">
            <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
            <IssueDate>2024-01-01T00:00:00Z</IssueDate>
            <ContentTitle>{title}</ContentTitle>
            <EditRate>24 1</EditRate>
            <SegmentList><Segment>
                <Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
                <SequenceList>{sequences}</SequenceList>
            </Segment></SegmentList>
        </CompositionPlaylist>"#
        );
        crate::cpl::parse_cpl(&xml).expect("test CPL parses")
    }

    const C1_IMAGE_EMPTY_RESOURCES: &str = r#"<cc:MainImageSequence>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000010</Id>
            <TrackId>urn:uuid:00000000-0000-0000-0000-000000000011</TrackId>
            <ResourceList/>
        </cc:MainImageSequence>"#;

    /// 2016 Core Constraints with the ST 2067-3:2016 rules (a 2016-namespace
    /// CPL alone resolves to ST 2067-3:2020).
    const CORE_2016_CPL_2016: CoreConstraints = CoreConstraints {
        edition: St2067_2Edition::V2016,
        cpl: Some(St2067_3Edition::V2016),
    };

    /// 2020 §6.11.1 "unless they are identical": Resources that parse the
    /// same but differ in content imferno does not parse are not identical.
    #[test]
    fn identical_resources_are_compared_on_their_raw_xml() {
        let res = |extra: &str| {
            format!(
                r#"<Resource xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:type="TrackFileResourceType">
                <Id>urn:uuid:00000000-0000-0000-0000-000000000020</Id>
                <IntrinsicDuration>24</IntrinsicDuration>{extra}
                <SourceEncoding>urn:uuid:00000000-0000-0000-0000-000000000021</SourceEncoding>
                <TrackFileId>urn:uuid:00000000-0000-0000-0000-000000000022</TrackFileId>
            </Resource>"#
            )
        };
        let seq = |a: &str, b: &str| {
            format!(
                r#"<cc:MainImageSequence>
            <Id>urn:uuid:00000000-0000-0000-0000-000000000010</Id>
            <TrackId>urn:uuid:00000000-0000-0000-0000-000000000011</TrackId>
            <ResourceList>{a}{b}</ResourceList>
        </cc:MainImageSequence>"#
            )
        };
        let codes = |cpl: &CompositionPlaylist| {
            let mut issues = Vec::new();
            validate_uuid_uniqueness(cpl, St2067_3Edition::V2020, &mut issues);
            issues.into_iter().map(|i| i.code).collect::<Vec<_>>()
        };
        let same = c1_cpl("2016", "T", &seq(&res(""), &res("")));
        assert!(codes(&same).is_empty());
        let differ = c1_cpl(
            "2016",
            "T",
            &seq(&res(""), &res("<x:Ext xmlns:x=\"urn:x\">1</x:Ext>")),
        );
        let r = &differ.segment_list.segments[0]
            .sequence_list
            .main_image_sequences[0]
            .resource_list
            .resources;
        assert!(r[0] == r[1], "the difference is in unparsed content");
        assert_eq!(codes(&differ), ["ST2067-3:2020:6.11.1/UniqueResourceId"]);

        // The same content written with CDATA, character and predefined
        // entity references, another prefix for the same namespace, or an
        // upper-case Id is identical.
        let id = |r: String, id: &str| {
            r.replace(
                "urn:uuid:00000000-0000-0000-0000-000000000020",
                &format!("urn:uuid:00000000-0000-0000-0000-0000000000{id}"),
            )
        };
        let a = id(res(r#"<x:Ext xmlns:x="urn:x">A&amp;B</x:Ext>"#), "ab");
        let b = id(
            res(r#"<y:Ext xmlns:y="urn:x"><![CDATA[A&B]]></y:Ext>"#),
            "ab",
        );
        let c = id(res(r#"<x:Ext xmlns:x="urn:x">&#65;&amp;B</x:Ext>"#), "AB");
        let same = c1_cpl("2016", "T", &seq(&a, &format!("{b}{c}")));
        assert!(codes(&same).is_empty(), "{:?}", codes(&same));
        // Same local name in another namespace is a different element.
        let d = id(res(r#"<x:Ext xmlns:x="urn:other">A&amp;B</x:Ext>"#), "ab");
        let differ = c1_cpl("2016", "T", &seq(&a, &d));
        assert_eq!(codes(&differ), ["ST2067-3:2020:6.11.1/UniqueResourceId"]);
    }

    /// A Sequence element `kind` (prefixed `cc:` unless it carries its own
    /// prefix) with Sequence Id `id` and one Resource of `dur` edit units.
    fn sequence_xml(kind: &str, id: &str, dur: u32) -> String {
        let kind = if kind.contains(':') {
            kind.to_string()
        } else {
            format!("cc:{kind}")
        };
        let xmlns = if kind.starts_with("x:") {
            r#" xmlns:x="urn:x""#
        } else {
            ""
        };
        format!(
            r#"<{kind}{xmlns}>
            <Id>urn:uuid:00000000-0000-0000-0000-0000000000{id}</Id>
            <TrackId>urn:uuid:00000000-0000-0000-0000-0000000001{id}</TrackId>
            <ResourceList><Resource xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:type="TrackFileResourceType">
                <Id>urn:uuid:00000000-0000-0000-0000-0000000002{id}</Id>
                <IntrinsicDuration>{dur}</IntrinsicDuration>
                <SourceEncoding>urn:uuid:00000000-0000-0000-0000-000000000021</SourceEncoding>
                <TrackFileId>urn:uuid:00000000-0000-0000-0000-000000000022</TrackFileId>
            </Resource></ResourceList>
        </{kind}>"#
        )
    }

    fn sequence_id_codes(cpl: &CompositionPlaylist, ed: St2067_3Edition) -> Vec<String> {
        let mut issues = Vec::new();
        validate_uuid_uniqueness(cpl, ed, &mut issues);
        issues
            .into_iter()
            .map(|i| i.code)
            .filter(|c| c.ends_with("/UniqueSequenceId"))
            .collect()
    }

    /// ST 2067-3 §6.10.1: "The Id element shall uniquely identify the
    /// Sequence" (2013, 2016); 2020: "No two Sequences shall have the same Id
    /// value unless they are identical."
    #[test]
    fn two_sequences_with_one_id_are_flagged() {
        let image = sequence_xml("MainImageSequence", "10", 24);
        let audio = sequence_xml("MainAudioSequence", "10", 24);
        let cpl = c1_cpl("2016", "T", &format!("{image}{audio}"));
        for (ed, code) in [
            (
                St2067_3Edition::V2013,
                "ST2067-3:2013:6.10.1/UniqueSequenceId",
            ),
            (
                St2067_3Edition::V2016,
                "ST2067-3:2016:6.10.1/UniqueSequenceId",
            ),
            (
                St2067_3Edition::V2020,
                "ST2067-3:2020:6.10.1/UniqueSequenceId",
            ),
        ] {
            assert_eq!(sequence_id_codes(&cpl, ed), [code]);
        }
        let other = sequence_xml("MainAudioSequence", "12", 24);
        let cpl = c1_cpl("2016", "T", &format!("{image}{other}"));
        assert!(sequence_id_codes(&cpl, St2067_3Edition::V2016).is_empty());
    }

    #[test]
    fn identical_sequences_may_share_an_id_in_2020_only() {
        let image = sequence_xml("MainImageSequence", "10", 24);
        let same = c1_cpl("2016", "T", &format!("{image}{image}"));
        assert!(sequence_id_codes(&same, St2067_3Edition::V2020).is_empty());
        assert_eq!(sequence_id_codes(&same, St2067_3Edition::V2016).len(), 1);
        let longer = sequence_xml("MainImageSequence", "10", 48);
        let differ = c1_cpl("2016", "T", &format!("{image}{longer}"));
        assert_eq!(sequence_id_codes(&differ, St2067_3Edition::V2020).len(), 1);
    }

    /// Every child of a SequenceList is a Sequence, including types imferno
    /// does not parse.
    #[test]
    fn unparsed_sequence_types_count_for_sequence_id_uniqueness() {
        let image = sequence_xml("MainImageSequence", "10", 24);
        let ext = sequence_xml("x:DataSequence", "10", 24);
        let cpl = c1_cpl("2016", "T", &format!("{image}{ext}"));
        assert_eq!(sequence_id_codes(&cpl, St2067_3Edition::V2020).len(), 1);
    }

    /// A Sequence without an Id is a schema error, not a duplicate of
    /// another Sequence without one.
    #[test]
    fn sequences_without_an_id_are_no_duplicates() {
        let no_id = |id| {
            sequence_xml("x:DataSequence", id, 24).replace(
                &format!("<Id>urn:uuid:00000000-0000-0000-0000-0000000000{id}</Id>"),
                "",
            )
        };
        let image = sequence_xml("MainImageSequence", "10", 24);
        let cpl = c1_cpl(
            "2016",
            "T",
            &format!("{image}{}{}", no_id("11"), no_id("12")),
        );
        assert!(sequence_id_codes(&cpl, St2067_3Edition::V2016).is_empty());
    }

    /// Without the source XML, the parsed Sequences are compared.
    #[test]
    fn sequence_ids_are_checked_on_parsed_sequences_without_source_xml() {
        let image = sequence_xml("MainImageSequence", "10", 24);
        let audio = sequence_xml("MainAudioSequence", "10", 24);
        let mut cpl = c1_cpl("2016", "T", &format!("{image}{audio}"));
        cpl.source_xml = None;
        assert_eq!(sequence_id_codes(&cpl, St2067_3Edition::V2020).len(), 1);
        let mut same = c1_cpl("2016", "T", &format!("{image}{image}"));
        same.source_xml = None;
        assert!(sequence_id_codes(&same, St2067_3Edition::V2020).is_empty());
    }

    /// Without the source XML (a JSON-loaded CPL), Extension Sequences are
    /// still Sequences for §6.10.1: one sharing an Id with a modelled
    /// Sequence is flagged; two identical ones may share it in 2020.
    #[test]
    fn extension_sequence_ids_are_checked_without_source_xml() {
        let image = sequence_xml("MainImageSequence", "10", 24);
        let ext = sequence_xml("x:DataSequence", "10", 24);
        let mut cpl = c1_cpl("2016", "T", &format!("{image}{ext}"));
        assert_eq!(
            cpl.segment_list.segments[0]
                .sequence_list
                .extension_sequences
                .len(),
            1
        );
        cpl.source_xml = None;
        assert_eq!(sequence_id_codes(&cpl, St2067_3Edition::V2020).len(), 1);

        let ext11 = sequence_xml("x:DataSequence", "11", 24);
        let mut same = c1_cpl("2016", "T", &format!("{image}{ext11}{ext11}"));
        same.source_xml = None;
        assert!(sequence_id_codes(&same, St2067_3Edition::V2020).is_empty());
        assert_eq!(sequence_id_codes(&same, St2067_3Edition::V2016).len(), 1);
    }

    fn c1_codes(issues: &[ValidationIssue]) -> Vec<String> {
        issues.iter().map(|i| i.code.clone()).collect()
    }

    #[test]
    fn empty_content_title_is_flagged_in_2013_and_2016() {
        let i13 = CoreConstraints2013.validate_cpl(&c1_cpl("2013", "", ""));
        assert!(c1_codes(&i13).contains(&"ST2067-3:2013:6.1.7/ContentTitleEmpty".to_string()));
        let i16 = CORE_2016_CPL_2016.validate_cpl(&c1_cpl("2016", " ", ""));
        assert!(c1_codes(&i16).contains(&"ST2067-3:2016:6.1.7/ContentTitleEmpty".to_string()));
        let ok = CoreConstraints2016.validate_cpl(&c1_cpl("2016", "Title", ""));
        assert!(!ok.iter().any(|i| i.is(&st2067_3::ContentTitleEmpty)));
    }

    #[test]
    fn empty_resource_list_is_flagged_in_2013_and_2016() {
        let i13 = CoreConstraints2013.validate_cpl(&c1_cpl("2013", "T", C1_IMAGE_EMPTY_RESOURCES));
        assert!(
            c1_codes(&i13).contains(&"ST2067-3:2013:6.10/ResourceListEmpty".to_string()),
            "{:#?}",
            c1_codes(&i13)
        );
        let i16 = CORE_2016_CPL_2016.validate_cpl(&c1_cpl("2016", "T", C1_IMAGE_EMPTY_RESOURCES));
        assert!(c1_codes(&i16).contains(&"ST2067-3:2016:6.10/ResourceListEmpty".to_string()));
    }

    #[test]
    fn required_virtual_tracks_per_edition() {
        // Empty SequenceList: no Main Image and no Audio Virtual Track.
        let i13 = c1_codes(&CoreConstraints2013.validate_cpl(&c1_cpl("2013", "T", "")));
        assert!(i13.contains(&"ST2067-2:2013:6.3.1/MainImageVirtualTrackCount".to_string()));
        assert!(i13.contains(&"ST2067-2:2013:6.3.2/AudioVirtualTrackMissing".to_string()));
        let i16 = c1_codes(&CoreConstraints2016.validate_cpl(&c1_cpl("2016", "T", "")));
        assert!(i16.contains(&"ST2067-2:2016:6.3.1/MainImageVirtualTrackCount".to_string()));
        assert!(i16.contains(&"ST2067-2:2016:6.3.2/AudioVirtualTrackMissing".to_string()));
        // 2067-2:2020 §6.3.2: zero or more Audio Virtual Tracks.
        let i20 = CoreConstraints2020.validate_cpl(&c1_cpl("2016", "T", ""));
        assert!(i20
            .iter()
            .any(|i| i.is(&st2067_2::MainImageVirtualTrackCount)));
        assert!(!i20
            .iter()
            .any(|i| i.is(&st2067_2::AudioVirtualTrackMissing)));
        // One Main Image Virtual Track satisfies §6.3.1.
        let one = CoreConstraints2016.validate_cpl(&c1_cpl("2016", "T", C1_IMAGE_EMPTY_RESOURCES));
        assert!(!one
            .iter()
            .any(|i| i.is(&st2067_2::MainImageVirtualTrackCount)));
    }

    /// The image descriptor items of ST 2067-21:2023 and ST 2067-20:2016:
    /// one item set where it is not allowed, left out where it is
    /// required, or given an unknown label, on an otherwise clean
    /// descriptor, is reported under its rule by App #2E 2023 and, where
    /// ST 2067-20 has the rule, by Application #2 2016. The clean
    /// descriptor reports none of them.
    #[test]
    fn descriptor_items_are_reported_under_their_rule() {
        fn rgba(cpl: &mut CompositionPlaylist) -> &mut RGBADescriptor {
            cpl.essence_descriptor_list
                .as_mut()
                .unwrap()
                .essence_descriptors[0]
                .rgba_descriptor
                .as_mut()
                .unwrap()
        }
        fn cdci(cpl: &mut CompositionPlaylist) -> &mut CDCIDescriptor {
            cpl.essence_descriptor_list
                .as_mut()
                .unwrap()
                .essence_descriptors[0]
                .cdci_descriptor
                .as_mut()
                .unwrap()
        }
        let rgba_cpl =
            || cpl_with_rgba_descriptor(ColorPrimaries::P3D65, TransferCharacteristic::PqSt2084);
        let cdci_cpl = || {
            cpl_with_cdci_descriptor(
                ColorPrimaries::Bt709,
                TransferCharacteristic::Bt709,
                CodingEquations::Bt709,
                10,
            )
        };
        type Case = (
            &'static [&'static str],
            &'static [&'static str],
            fn(&mut CompositionPlaylist),
        );
        let rgba_cases: &[Case] = &[
            (
                &["ST2067-21/StoredF2Offset"],
                &["ST2067-20/StoredF2Offset"],
                |c| rgba(c).stored_f2_offset = Some(0),
            ),
            (
                &["ST2067-21/SampledWidth"],
                &["ST2067-20/SampledWidth"],
                |c| rgba(c).sampled_width = Some(1280),
            ),
            (
                &["ST2067-21/AlphaTransparency"],
                &["ST2067-20/AlphaTransparency"],
                |c| rgba(c).alpha_transparency = Some("False".into()),
            ),
            (
                &["ST2067-21/ImageAlignmentOffset"],
                &["ST2067-20/ImageAlignmentOffset"],
                |c| rgba(c).image_alignment_offset = Some(0),
            ),
            (
                &["ST2067-21/ImageStartOffset"],
                &["ST2067-20/ImageStartOffset"],
                |c| rgba(c).image_start_offset = Some(0),
            ),
            (
                &["ST2067-21/ImageEndOffset"],
                &["ST2067-20/ImageEndOffset"],
                |c| rgba(c).image_end_offset = Some(0),
            ),
            (
                &["ST2067-21/FieldDominance"],
                &["ST2067-20/FieldDominance"],
                |c| rgba(c).field_dominance = Some(1),
            ),
            (
                &["ST2067-21/AlphaMaxRef"],
                &["ST2067-20/AlphaMaxRef"],
                |c| rgba(c).alpha_max_ref = Some(1023),
            ),
            (
                &["ST2067-21/AlphaMinRef"],
                &["ST2067-20/AlphaMinRef"],
                |c| rgba(c).alpha_min_ref = Some(0),
            ),
            (&["ST2067-21/Palette"], &["ST2067-20/Palette"], |c| {
                rgba(c).palette = Some("00".into())
            }),
            (
                &["ST2067-21/PaletteLayout"],
                &["ST2067-20/PaletteLayout"],
                |c| rgba(c).palette_layout = Some("00".into()),
            ),
            (
                &["ST2067-21/SampledHeight"],
                &["ST2067-20/SampledHeight"],
                |c| rgba(c).sampled_height = Some(720),
            ),
            (
                &["ST2067-21/SampledXOffset"],
                &["ST2067-20/SampledXOffset"],
                |c| rgba(c).sampled_x_offset = Some(1),
            ),
            (
                &["ST2067-21/SampledYOffset"],
                &["ST2067-20/SampledYOffset"],
                |c| rgba(c).sampled_y_offset = Some(1),
            ),
            (&["ST2067-21/ColorPrimariesUnknown"], &[], |c| {
                rgba(c).color_primaries = Some(ColorPrimaries::Unknown("urn:x".into()))
            }),
            (&["ST2067-21/TransferCharacteristicUnknown"], &[], |c| {
                rgba(c).transfer_characteristic =
                    Some(TransferCharacteristic::Unknown("urn:x".into()))
            }),
            (
                &["ST2067-21/ComponentMaxRef"],
                &["ST2067-20/ComponentMaxRef"],
                |c| rgba(c).component_max_ref = None,
            ),
            (
                &["ST2067-21/ComponentMinRef"],
                &["ST2067-20/ComponentMinRef"],
                |c| rgba(c).component_min_ref = None,
            ),
            (
                &["ST2067-21/ScanningDirection"],
                &["ST2067-20/ScanningDirection"],
                |c| rgba(c).scanning_direction = None,
            ),
            (
                &[
                    "ST2067-21/ColorPrimariesMissing",
                    "ST2067-21/RequiredColorPrimaries",
                ],
                &["ST2067-20/ColorPrimariesMissing"],
                |c| rgba(c).color_primaries = None,
            ),
            (
                &[
                    "ST2067-21/TransferCharacteristicMissing",
                    "ST2067-21/RequiredTransferCharacteristic",
                ],
                &["ST2067-20/TransferCharacteristicMissing"],
                |c| rgba(c).transfer_characteristic = None,
            ),
        ];
        let cdci_cases: &[Case] = &[
            (
                &["ST2067-21/ReversedByteOrder"],
                &["ST2067-20/ReversedByteOrder"],
                |c| cdci(c).reversed_byte_order = Some("False".into()),
            ),
            (
                &["ST2067-21/PaddingBits"],
                &["ST2067-20/PaddingBits"],
                |c| cdci(c).padding_bits = Some(0),
            ),
            (
                &["ST2067-21/AlphaSampleDepth"],
                &["ST2067-20/AlphaSampleDepth"],
                |c| cdci(c).alpha_sample_depth = Some(0),
            ),
            (&["ST2067-21/RequiredComponentDepth"], &[], |c| {
                cdci(c).component_depth = None
            }),
            (&["ST2067-21/CodingEquationsUnknown"], &[], |c| {
                cdci(c).coding_equations = Some(CodingEquations::Unknown("urn:x".into()))
            }),
            (
                &["ST2067-21/ColorSiting"],
                &["ST2067-20/ColorSiting"],
                |c| cdci(c).color_siting = None,
            ),
            (
                &["ST2067-21/RequiredPictureCompression"],
                &["ST2067-20/RequiredPictureCompression"],
                |c| cdci(c).picture_compression = None,
            ),
            (
                &["ST2067-21/CodingEquationsMissing"],
                &["ST2067-20/CodingEquationsMissing"],
                |c| cdci(c).coding_equations = None,
            ),
        ];
        let rules = |cpl: &CompositionPlaylist, v: &dyn ConstraintsValidator| -> Vec<String> {
            v.validate_cpl(cpl).into_iter().map(|i| i.rule.0).collect()
        };
        for (cases, base) in [
            (rgba_cases, &rgba_cpl as &dyn Fn() -> CompositionPlaylist),
            (cdci_cases, &cdci_cpl),
        ] {
            let clean_2e = rules(&base(), &App2E2023);
            let clean_2 = rules(&base(), &App2_2016);
            for (app2e, app2, set) in cases {
                let mut cpl = base();
                set(&mut cpl);
                for (v, clean, expected) in [
                    (&App2E2023 as &dyn ConstraintsValidator, &clean_2e, app2e),
                    (&App2_2016, &clean_2, app2),
                ] {
                    let found = rules(&cpl, v);
                    for rule in expected.iter() {
                        assert!(
                            !clean.iter().any(|r| r == rule),
                            "{rule} on a clean descriptor"
                        );
                        assert!(found.iter().any(|r| r == rule), "{rule}: {found:?}");
                    }
                }
            }
        }
    }
}
