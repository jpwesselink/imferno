//! Which edition of a spec is applied to a CPL or a package.
//!
//! One rule for every spec ([`resolve`]): the candidates are the editions
//! the document's namespace allows; evidence in the document that only some
//! editions' text defines narrows them. When one edition is left it is
//! applied. Otherwise the newest remaining candidate is applied and the
//! choice is reported (`IMFERNO:Package/EditionAssumed`), naming the
//! namespace seen and the edition used.

use crate::catalogue::st2067_2::St2067_2Edition;
use crate::catalogue::st2067_201::St2067_201Edition;
use crate::catalogue::st2067_3::St2067_3Edition;
use crate::catalogue::st377_1::St377_1Edition;
use crate::catalogue::st377_4::St377_4Edition;
use crate::cpl::{CompositionPlaylist, CplNamespace};
use crate::diagnostics::rule::Edition;

use super::{App2EEdition, CoreSpecTarget};

/// The edition applied to a document, and whether it was assumed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditionChoice<E> {
    /// The edition applied.
    pub edition: E,
    /// The `IMFERNO:Package/EditionAssumed` message: why the edition was
    /// assumed (undetermined, so the newest was applied). `None` otherwise.
    pub assumed: Option<String>,
    /// The `IMFERNO:Package/EditionConflict` message: the namespace allows
    /// one edition and other evidence names another (the namespace's edition
    /// is applied). `None` when there is no such conflict.
    pub conflict: Option<String>,
    /// `true` when the namespace or the evidence leave one edition (also
    /// when contradicting evidence is reported), or a pin sets it; only a
    /// determined edition is evidence for another spec's edition.
    pub determined: bool,
    /// The `IMFERNO:Package/EditionPinned` message: the caller set the
    /// edition, by a pin or through the dated references of a pinned
    /// ST 2067-2 edition. `None` when no pin set it.
    pub pinned: Option<String>,
}

impl<E> EditionChoice<E> {
    /// `edition`, set by a pin; `message` is the EditionPinned message.
    pub fn pinned(edition: E, message: String) -> Self {
        Self {
            edition,
            assumed: None,
            conflict: None,
            determined: true,
            pinned: Some(message),
        }
    }
}

/// An option that pins an edition. Messages name it neutrally, as the API
/// option and the CLI flag, since the core is used from both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinOption {
    /// ST 2067-2 (`coreSpec` / `--core-spec`).
    Core,
    /// ST 2067-2 as a Core Constraints namespace URI
    /// (`ValidatorSelection::core_namespace_uri`, Rust API only).
    CoreNamespaceUri,
    /// ST 2067-3 (`cplSpec` / `--cpl-spec`).
    Cpl,
    /// ST 2067-201 (`iabSpec` / `--iab-spec`).
    Iab,
}

impl PinOption {
    /// `coreSpec / --core-spec`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Core => "coreSpec / --core-spec",
            Self::CoreNamespaceUri => "core_namespace_uri",
            Self::Cpl => "cplSpec / --cpl-spec",
            Self::Iab => "iabSpec / --iab-spec",
        }
    }
}

/// A ST 2067-2 edition pinned by the caller, and the option that pinned it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CorePin {
    /// The edition pinned.
    pub edition: St2067_2Edition,
    /// [`PinOption::Core`] or [`PinOption::CoreNamespaceUri`].
    pub option: PinOption,
}

impl CorePin {
    /// `edition` pinned by `coreSpec` / `--core-spec`.
    pub fn spec(edition: St2067_2Edition) -> Self {
        Self {
            edition,
            option: PinOption::Core,
        }
    }

    /// `ST 2067-2:2016 pin (coreSpec / --core-spec)`-style label parts.
    fn label(&self) -> String {
        format!("ST 2067-2:{}", self.edition.label())
    }
}

/// How a pinned edition came about: directly from its own option, or
/// through the dated references of a pinned edition of another spec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinSource {
    /// Pinned by the caller with this option.
    Direct(PinOption),
    /// Follows from these pins (`ST 2067-2:2016`, option).
    Follows(Vec<(String, PinOption)>),
}

impl PinSource {
    /// Follows from the pinned ST 2067-2 edition `core`.
    pub fn core(core: CorePin) -> Self {
        Self::Follows(vec![(core.label(), core.option)])
    }

    /// `pinned by the caller (…)` / `follows from the ST 2067-2:2016 pin (…)`
    /// (`follow` for several editions).
    fn describe(&self, plural: bool) -> String {
        match self {
            Self::Direct(o) => format!("pinned by the caller ({})", o.name()),
            Self::Follows(pins) => {
                let verb = if plural { "follow" } else { "follows" };
                let pins: Vec<String> = pins
                    .iter()
                    .map(|(e, o)| format!("the {e} pin ({})", o.name()))
                    .collect();
                format!("{verb} from {}", pins.join(" and "))
            }
        }
    }
}

/// The `IMFERNO:Package/EditionPinned` message for `applied` (one or more
/// specs' editions, e.g. `ST 2067-3:2016`) set by `source` on `subject`:
/// `declared` is the document's namespace (why it gives `own`, the editions
/// without any pin); `own_note` completes that sentence (what the unpinned
/// resolution would have reported); `notes` are further sentences.
pub fn pinned_message(
    applied: &[String],
    source: &PinSource,
    subject: &str,
    declared: &str,
    own: &[String],
    own_note: Option<&str>,
    notes: &[String],
) -> String {
    let and = |v: &[String]| match v {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    };
    let why = if declared.is_empty() {
        String::new()
    } else {
        format!(" ({declared})")
    };
    let without = if own == applied {
        format!("{} gives the same without pins{why}", capitalize(subject))
    } else {
        format!("Without pins, {subject} gives {}{why}", and(own))
    };
    let own_note = own_note.map(|n| format!(", {n}")).unwrap_or_default();
    let mut out = format!(
        "{} applied: {}. {without}{own_note}.",
        and(applied),
        source.describe(applied.len() > 1),
    );
    for n in notes {
        out.push(' ');
        out.push_str(n);
        out.push('.');
    }
    out
}

/// `this CPL` → `This CPL`.
fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// `This CPL` → `this CPL` (the first sentence of a notice, quoted inside
/// another sentence).
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The first sentence of a message (up to the first `". "`).
fn first_sentence(s: &str) -> &str {
    s.split(". ").next().unwrap_or(s).trim_end_matches('.')
}

/// The option that pins `E`'s spec, if any.
fn pin_option_of<E: Edition>() -> Option<PinOption> {
    use crate::diagnostics::rule::Spec;
    match E::SPEC {
        Spec::St2067_2 => Some(PinOption::Core),
        Spec::St2067_3 => Some(PinOption::Cpl),
        Spec::St2067_201 => Some(PinOption::Iab),
        _ => None,
    }
}

/// ` If you know the edition, pin it (cplSpec / --cpl-spec).` for a spec
/// with a pin option; empty otherwise.
fn pin_hint<E: Edition>() -> String {
    pin_option_of::<E>()
        .map(|o| format!(" If you know the edition, pin it ({}).", o.name()))
        .unwrap_or_default()
}

/// `ST 2067-3:2016`.
fn label_of<E: Edition>(e: E) -> String {
    format!("{}:{}", spec_name::<E>(), e.label())
}

/// `Against the pin, this CPL points to ST 2067-201:2019: …` for the pieces
/// of `evidence` that name none of `editions`; `None` when there are none.
fn against<E: Edition>(subject: &str, editions: &[E], evidence: &[Evidence<E>]) -> Option<String> {
    let contra: Vec<&Evidence<E>> = evidence
        .iter()
        .filter(|ev| !ev.editions.iter().any(|e| editions.contains(e)))
        .collect();
    if contra.is_empty() {
        return None;
    }
    let mut named: Vec<E> = contra
        .iter()
        .flat_map(|ev| ev.editions.iter().copied())
        .collect();
    named.sort_by_key(|e| e.label());
    named.dedup();
    let whats: Vec<&str> = contra.iter().map(|ev| ev.what.as_str()).collect();
    Some(format!(
        "Against the pin, {subject} points to {}: {}",
        labels(&named),
        whats.join("; ")
    ))
}

/// `edition`, set by `source` on `subject`: the EditionPinned choice.
///
/// `declared` names the document's namespace, the reason for `own`, the
/// unpinned resolution (whose conflict or assumption, if any, completes that
/// sentence). The `evidence` (what the document itself says, without pins)
/// is split into what supports the pin and what points elsewhere (the pin
/// wins, no EditionConflict), each its own note. `notes` are added after.
pub fn pinned_choice<E: Edition>(
    edition: E,
    source: &PinSource,
    subject: &str,
    declared: &str,
    evidence: &[Evidence<E>],
    own: &EditionChoice<E>,
    mut notes: Vec<String>,
) -> EditionChoice<E> {
    let own_note = if let Some(c) = &own.conflict {
        Some(format!(
            "with an EditionConflict: {}",
            lower_first(first_sentence(c))
        ))
    } else {
        own.assumed
            .as_ref()
            .map(|a| format!("assumed: {}", lower_first(first_sentence(a))))
    };
    let pro: Vec<&str> = evidence
        .iter()
        .filter(|ev| ev.editions.contains(&edition))
        .map(|ev| ev.what.as_str())
        .collect();
    let mut before = Vec::new();
    if !pro.is_empty() {
        before.push(format!("Supporting the pin: {}", pro.join("; ")));
    }
    before.extend(against(subject, &[edition], evidence));
    before.append(&mut notes);
    EditionChoice::pinned(
        edition,
        pinned_message(
            &[label_of(edition)],
            source,
            subject,
            declared,
            &[label_of(own.edition)],
            own_note.as_deref(),
            &before,
        ),
    )
}

/// The ST 2067-3 edition pinned by the caller (`cplSpec`) for a CPL.
pub fn cpl_edition_pinned(
    cpl: &CompositionPlaylist,
    edition: St2067_3Edition,
) -> EditionChoice<St2067_3Edition> {
    cpl_st2067_3_pinned(cpl, edition, &PinSource::Direct(PinOption::Cpl))
}

/// `edition` of ST 2067-3 set by `source` on a CPL.
fn cpl_st2067_3_pinned(
    cpl: &CompositionPlaylist,
    edition: St2067_3Edition,
    source: &PinSource,
) -> EditionChoice<St2067_3Edition> {
    pinned_choice(
        edition,
        source,
        "this CPL",
        &cpl_namespace_declared(cpl),
        &cpl_evidence(cpl, None, None),
        &cpl_edition(cpl, None, None),
        Vec::new(),
    )
}

/// `its namespace …`, for an EditionPinned message.
fn cpl_namespace_declared(cpl: &CompositionPlaylist) -> String {
    match &cpl.namespace {
        CplNamespace::Unknown(ns) if ns.is_empty() => "it has no namespace".into(),
        ns => format!("its namespace `{ns}`"),
    }
}

/// The ST 2067-2 edition pinned by the caller (`coreSpec`) for a CPL.
pub fn cpl_core_edition_pinned(
    cpl: &CompositionPlaylist,
    edition: St2067_2Edition,
) -> EditionChoice<St2067_2Edition> {
    cpl_core_edition_pinned_by(cpl, CorePin::spec(edition))
}

/// The ST 2067-2 edition `pin` for a CPL.
pub fn cpl_core_edition_pinned_by(
    cpl: &CompositionPlaylist,
    pin: CorePin,
) -> EditionChoice<St2067_2Edition> {
    let own = cpl_core_edition(cpl).unwrap_or_else(|| {
        resolve(
            "this CPL",
            &format!("its namespace `{}`", cpl.namespace),
            &[],
            &[],
        )
    });
    pinned_choice(
        pin.edition,
        &PinSource::Direct(pin.option),
        "this CPL",
        &cpl_namespace_declared(cpl),
        &cpl_core_evidence(cpl),
        &own,
        Vec::new(),
    )
}

/// Something in a document that only some editions' text defines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence<E> {
    /// The editions whose text defines it.
    pub editions: Vec<E>,
    /// What it is, for the report ("it declares the … namespace").
    pub what: String,
}

impl<E> Evidence<E> {
    /// Evidence for one edition.
    pub fn one(edition: E, what: impl Into<String>) -> Self {
        Self {
            editions: vec![edition],
            what: what.into(),
        }
    }
}

/// `ST2067-2` → `ST 2067-2`.
fn spec_name<E: Edition>() -> String {
    E::SPEC.id().replacen("ST", "ST ", 1)
}

fn labels<E: Edition>(editions: &[E]) -> String {
    let spec = spec_name::<E>();
    let names: Vec<String> = editions
        .iter()
        .map(|e| format!("{spec}:{}", e.label()))
        .collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// The edition of `E`'s spec applied to `subject`.
///
/// `candidates` are the editions its namespace allows (`namespace` describes
/// that namespace for the report); an empty list allows every edition.
/// Every piece of `evidence` keeps only the candidates it names. One edition
/// left: it is applied. Several left, or the evidence contradicts itself or
/// the namespace: the newest is applied and [`EditionChoice::assumed`] says
/// why.
pub fn resolve<E: Edition + Ord>(
    subject: &str,
    namespace: &str,
    candidates: &[E],
    evidence: &[Evidence<E>],
) -> EditionChoice<E> {
    let spec = spec_name::<E>();
    // An empty list: the namespace is not one of any edition of the spec.
    let names_none = candidates.is_empty();
    let mut candidates: Vec<E> = if names_none {
        E::all().to_vec()
    } else {
        candidates.to_vec()
    };
    candidates.sort();
    candidates.dedup();
    if let [only] = candidates.as_slice() {
        // The namespace decides; evidence that names another edition is
        // reported, not followed.
        let against: Vec<&Evidence<E>> = evidence
            .iter()
            .filter(|ev| !ev.editions.contains(only))
            .collect();
        let mut named: Vec<E> = against
            .iter()
            .flat_map(|ev| ev.editions.iter().copied())
            .collect();
        named.sort();
        named.dedup();
        let whats: Vec<&str> = against.iter().map(|ev| ev.what.as_str()).collect();
        return EditionChoice {
            edition: *only,
            determined: true,
            assumed: None,
            pinned: None,
            conflict: (!against.is_empty()).then(|| {
                format!(
                    "The namespace of {subject} means {spec}:{ed}, but its contents point to {}; \
                     checked against {spec}:{ed}. {} allows only {spec}:{ed}; {}.{}",
                    labels(&named),
                    capitalize(namespace),
                    whats.join("; "),
                    pin_hint::<E>(),
                    ed = only.label(),
                )
            }),
        };
    }
    let left: Vec<E> = candidates
        .iter()
        .copied()
        .filter(|c| evidence.iter().all(|ev| ev.editions.contains(c)))
        .collect();
    if let [only] = left.as_slice() {
        return EditionChoice {
            edition: *only,
            determined: true,
            conflict: None,
            assumed: None,
            pinned: None,
        };
    }
    let ns = if namespace.is_empty() {
        format!(
            "it carries no namespace, so it could be any of {}",
            labels(&candidates)
        )
    } else if names_none {
        format!("{namespace} is not the namespace of any {spec} edition")
    } else {
        format!("{namespace} is used by {}", labels(&candidates))
    };
    let (edition, why) = if left.is_empty() {
        let seen: Vec<String> = evidence
            .iter()
            .map(|ev| format!("{} ({})", ev.what, labels(&ev.editions)))
            .collect();
        (
            *candidates.last().expect("at least two candidates"),
            format!("{ns}, and the evidence does not agree: {}", seen.join("; ")),
        )
    } else if evidence.is_empty() {
        (
            *left.last().expect("at least two left"),
            format!("{ns}, and nothing in it tells them apart"),
        )
    } else {
        let seen: Vec<&str> = evidence.iter().map(|ev| ev.what.as_str()).collect();
        (
            *left.last().expect("at least two left"),
            format!(
                "{ns}; {}. That leaves {}, and nothing in it tells them apart",
                seen.join("; "),
                labels(&left)
            ),
        )
    };
    EditionChoice {
        edition,
        determined: false,
        conflict: None,
        pinned: None,
        assumed: Some(format!(
            "Could not tell which {spec} edition {subject} follows; checked against {spec}:{} \
             (the newest). {}.{}",
            edition.label(),
            capitalize(&why),
            pin_hint::<E>(),
        )),
    }
}

/// Marker Label scope that only ST 2067-3:2020 defines (§6.14.1.2 Table 21).
pub(crate) const MARKER_SCOPE_2020: &str =
    "http://www.smpte-ra.org/schemas/2067-3/2020#standard-markers";

/// What names an ST 2067-3 edition for a CPL:
/// - the ST 2067-3 edition its ST 2067-2 edition cites: `core_checked`, the
///   edition of a Core Constraints validator chosen by namespace (an
///   ApplicationIdentification URI, or the validator used directly; this is
///   evidence, not a caller pin), else the CPL's Core Constraints edition
///   when determined ([`cpl_core_edition`]);
/// - for a CPL with IAB Virtual Tracks, the ST 2067-3 edition its
///   ST 2067-201 edition cites, when that edition is pinned or determined;
/// - a Marker Label in the `2020#standard-markers` scope, which only
///   ST 2067-3:2020 defines.
///
/// An assumed edition is not evidence.
pub fn cpl_evidence(
    cpl: &CompositionPlaylist,
    core_checked: Option<St2067_2Edition>,
    iab_pin: Option<St2067_201Edition>,
) -> Vec<Evidence<St2067_3Edition>> {
    let mut out = Vec::new();
    let core = core_checked.map(|e| (e, "the checked")).or_else(|| {
        cpl_core_edition(cpl)
            .filter(|c| c.determined)
            .map(|c| (c.edition, "its"))
    });
    if let Some((core, whose)) = core {
        let e = st2067_3_of_core(core);
        out.push(Evidence::one(
            e,
            format!(
                "{whose} ST 2067-2 edition, ST 2067-2:{}, cites ST 2067-3:{}",
                core.label(),
                e.label()
            ),
        ));
    }
    let has_iab = cpl
        .segment_list
        .segments
        .iter()
        .any(|s| !s.sequence_list.iab_sequences.is_empty());
    if has_iab {
        let iab = cpl_iab_edition(cpl, None, iab_pin);
        if iab.determined {
            let e = st2067_3_of_iab(iab.edition);
            out.push(Evidence::one(
                e,
                format!(
                    "its ST 2067-201 edition, ST 2067-201:{}, cites ST 2067-3:{}",
                    iab.edition.label(),
                    e.label()
                ),
            ));
        }
    }
    if uses_marker_scope_2020(cpl) {
        out.push(Evidence::one(
            St2067_3Edition::V2020,
            format!("it uses the Marker Label scope `{MARKER_SCOPE_2020}`, which only ST 2067-3:2020 defines"),
        ));
    }
    out
}

/// The ST 2067-3 edition whose rules are applied to a CPL when the caller
/// pins none (see [`resolve`]).
///
/// A ST 2067-2 edition pinned by the caller (`core_pin`) pins the
/// ST 2067-3 edition it cites, over the CPL's namespace and contents (one
/// pin for everything; a separate ST 2067-3 pin is applied by the caller
/// instead of this). Only a caller pin does this: a Core Constraints
/// validator's own edition is evidence ([`cpl_edition_checked_with`]).
///
/// Otherwise: the 2013 namespace is ST 2067-3:2013; 2016 and 2020 share the
/// 2016 namespace; an ST 429-7 (DCI) or unknown namespace is not an
/// ST 2067-3 namespace, so every edition is a candidate and the newest is
/// applied, announced.
pub fn cpl_edition(
    cpl: &CompositionPlaylist,
    core_pin: Option<St2067_2Edition>,
    iab_pin: Option<St2067_201Edition>,
) -> EditionChoice<St2067_3Edition> {
    cpl_edition_by(cpl, core_pin.map(CorePin::spec), iab_pin)
}

/// [`cpl_edition`] with the ST 2067-2 pin and the option that set it.
pub fn cpl_edition_by(
    cpl: &CompositionPlaylist,
    core_pin: Option<CorePin>,
    iab_pin: Option<St2067_201Edition>,
) -> EditionChoice<St2067_3Edition> {
    match core_pin {
        Some(core) => {
            cpl_st2067_3_pinned(cpl, st2067_3_of_core(core.edition), &PinSource::core(core))
        }
        None => cpl_edition_checked_with(cpl, None, iab_pin),
    }
}

/// The ST 2067-3 edition of a CPL checked by the Core Constraints validator
/// of ST 2067-2 edition `core_checked` (chosen by namespace, not pinned by
/// the caller): that edition is evidence for the ST 2067-3 edition it cites,
/// and the CPL's namespace still decides ([`cpl_evidence`], [`resolve`]).
pub fn cpl_edition_checked_with(
    cpl: &CompositionPlaylist,
    core_checked: Option<St2067_2Edition>,
    iab_pin: Option<St2067_201Edition>,
) -> EditionChoice<St2067_3Edition> {
    use St2067_3Edition::{V2013, V2016, V2020};
    let candidates: &[St2067_3Edition] = match &cpl.namespace {
        CplNamespace::Smpte2067_3_2013 => &[V2013],
        CplNamespace::Smpte2067_3_2016 => &[V2016, V2020],
        CplNamespace::Dci429_7 | CplNamespace::Unknown(_) => &[],
    };
    let namespace = match &cpl.namespace {
        CplNamespace::Dci429_7 => format!("its namespace `{}` (ST 429-7)", cpl.namespace),
        CplNamespace::Unknown(ns) if ns.is_empty() => "its (empty) namespace".into(),
        ns => format!("its namespace `{ns}`"),
    };
    resolve(
        "this CPL",
        &namespace,
        candidates,
        &cpl_evidence(cpl, core_checked, iab_pin),
    )
}

/// The ST 2067-3 edition an ST 2067-2 edition cites (2013 §6.1 uses the
/// 2067-3:2013 namespace; 2016 and 2020 §3 cite ST 2067-3:2016 / :2020).
fn st2067_3_of_core(core: St2067_2Edition) -> St2067_3Edition {
    match core {
        St2067_2Edition::V2013 => St2067_3Edition::V2013,
        St2067_2Edition::V2016 => St2067_3Edition::V2016,
        St2067_2Edition::V2020 => St2067_3Edition::V2020,
    }
}

/// The ST 2067-3 edition an ST 2067-201 edition cites (2019 §3:
/// ST 2067-3:2016; 2021 and 2026: ST 2067-3:2020).
fn st2067_3_of_iab(iab: St2067_201Edition) -> St2067_3Edition {
    match iab {
        St2067_201Edition::V2019 => St2067_3Edition::V2016,
        St2067_201Edition::V2021 | St2067_201Edition::V2026 => St2067_3Edition::V2020,
    }
}

/// The ST 377-1 and ST 377-4 editions applied to an MXF track file.
///
/// MXF carries no namespace; the editions come from the dated normative
/// references of the specs whose rules apply to the file: ST 2067-2 (every
/// edition references ST 377-1:2011; 2020 references ST 377-4:2012, 2013
/// and 2016 reference "ST 377-4:2011", read as ST 377-4:2012) and, for an IAB track file, ST 2067-201 (2019: 377-1:2011 and
/// 377-4:2012; 2021: 377-1:2019 and 377-4:2012; 2026: 377-1:2019 and
/// 377-4:2021). See [`resolve`].
pub fn mxf_editions(
    subject: &str,
    cores: &[St2067_2Edition],
    iab: Option<St2067_201Edition>,
) -> (EditionChoice<St377_1Edition>, EditionChoice<St377_4Edition>) {
    use St2067_201Edition as Iab;
    let mut cores = cores.to_vec();
    cores.sort();
    cores.dedup();
    let mut e1 = Vec::new();
    let mut e4 = Vec::new();
    if cores.is_empty() {
        // No determined ST 2067-2 edition is known, but the file is in an
        // IMP and every ST 2067-2 edition cites the same editions.
        e1.push(Evidence::one(
            St377_1Edition::V2011,
            "every ST 2067-2 edition references ST 377-1:2011",
        ));
        e4.push(Evidence::one(
            St377_4Edition::V2012,
            "every ST 2067-2 edition references ST 377-4:2012 (2013 and 2016 as \"2011\")",
        ));
    }
    // ST 2067-2:2020 cites ST 377-4:2012. ST 2067-2:2013 and :2016 cite
    // "ST 377-4:2011", which never existed: ST 377-4 was approved on
    // 14 March 2012 and :2012 is its first edition, so the citation is read
    // as ST 377-4:2012 (JP, C17). It determines the edition; no notice.
    for core in cores {
        let core_label = core.label();
        e1.push(Evidence::one(
            St377_1Edition::V2011,
            format!("ST 2067-2:{core_label} references ST 377-1:2011"),
        ));
        let e4_what = if core == St2067_2Edition::V2020 {
            "ST 2067-2:2020 references ST 377-4:2012".to_string()
        } else {
            format!(
                "ST 2067-2:{core_label} references \"ST 377-4:2011\", read as ST 377-4:2012 \
                 (the only edition that existed)"
            )
        };
        e4.push(Evidence::one(St377_4Edition::V2012, e4_what));
    }
    if let Some(iab) = iab {
        let (one, four) = match iab {
            Iab::V2019 => (St377_1Edition::V2011, St377_4Edition::V2012),
            Iab::V2021 => (St377_1Edition::V2019, St377_4Edition::V2012),
            Iab::V2026 => (St377_1Edition::V2019, St377_4Edition::V2021),
        };
        let iab_label = iab.label();
        e1.push(Evidence::one(
            one,
            format!(
                "ST 2067-201:{iab_label} references ST 377-1:{}",
                one.label()
            ),
        ));
        e4.push(Evidence::one(
            four,
            format!(
                "ST 2067-201:{iab_label} references ST 377-4:{}",
                four.label()
            ),
        ));
    }
    (
        resolve(subject, "", St377_1Edition::ALL, &e1),
        resolve(subject, "", St377_4Edition::ALL, &e4),
    )
}

/// The ST 2067-201 edition of the IAB rules applied to a CPL (and to the
/// track files its IAB Virtual Tracks reference): `pin` when the caller
/// gives one. A pinned ST 2067-2 edition (`core_pin`) leaves only the
/// editions that cite it (ST 2067-201:2019 §3 cites ST 2067-2:2016, :2021
/// and :2026 cite :2020): one pin for everything. Every edition (2019, 2021,
/// 2026) uses the 2019 namespace; the evidence is:
/// - the CPL's ST 2067-2 edition when determined and none is pinned;
/// - the ST 2067-3 edition when the `2020#standard-markers` scope names it
///   (2021 and 2026 cite ST 2067-3:2020). The IAB-derived ST 2067-3 edition
///   is never fed back;
/// - an `IABMaxObjectCount` item or an `IABChannelSubDescriptor` in the CPL's
///   IAB essence descriptor, which only ST 2067-201:2026 defines (absence
///   says nothing).
pub fn cpl_iab_edition(
    cpl: &CompositionPlaylist,
    core_pin: Option<St2067_2Edition>,
    pin: Option<St2067_201Edition>,
) -> EditionChoice<St2067_201Edition> {
    cpl_iab_edition_by(cpl, core_pin.map(CorePin::spec), pin)
}

/// [`cpl_iab_edition`] with the ST 2067-2 pin and the option that set it.
pub fn cpl_iab_edition_by(
    cpl: &CompositionPlaylist,
    core_pin: Option<CorePin>,
    pin: Option<St2067_201Edition>,
) -> EditionChoice<St2067_201Edition> {
    use St2067_201Edition::{V2019, V2021, V2026};
    // A pinned edition: announced with what the CPL itself says (its own
    // core edition included) and gives without pins.
    let pinned = |edition: St2067_201Edition, source: &PinSource, notes: Vec<String>| {
        pinned_choice(
            edition,
            source,
            "this CPL",
            &format!(
                "its IAB namespace `{}`, which every ST 2067-201 edition uses",
                super::iab::URI_2019
            ),
            &iab_evidence(cpl, true),
            &cpl_iab_edition_by(cpl, None, None),
            notes,
        )
    };
    if let Some(edition) = pin {
        return pinned(edition, &PinSource::Direct(PinOption::Iab), Vec::new());
    }
    // The editions that cite a pinned ST 2067-2 edition are the only
    // candidates (one pin for everything); no edition cites ST 2067-2:2013.
    let narrowed = match core_pin {
        Some(core) => match core.edition {
            St2067_2Edition::V2016 => Some((core, &[V2019][..])),
            St2067_2Edition::V2020 => Some((core, &[V2021, V2026][..])),
            St2067_2Edition::V2013 => None,
        },
        None => None,
    };
    let Some((core, candidates)) = narrowed else {
        return resolve(
            "this CPL",
            &format!("its IAB namespace `{}`", super::iab::URI_2019),
            St2067_201Edition::ALL,
            &iab_evidence(cpl, true),
        );
    };
    let source = PinSource::core(core);
    if let [only] = candidates {
        return pinned(*only, &source, Vec::new());
    }
    // The pin leaves several editions; the CPL's own evidence (its core
    // edition aside: the pin replaces it) may pick one.
    let evidence = iab_evidence(cpl, false);
    let left: Vec<St2067_201Edition> = candidates
        .iter()
        .copied()
        .filter(|c| evidence.iter().all(|ev| ev.editions.contains(c)))
        .collect();
    if let [only] = left.as_slice() {
        let note = format!(
            "The {} pin leaves {}; the CPL decides between them",
            core.label(),
            labels(candidates)
        );
        return pinned(*only, &source, vec![note]);
    }
    let edition = *candidates.last().expect("several candidates");
    let seen: Vec<&str> = evidence.iter().map(|ev| ev.what.as_str()).collect();
    let tells = if seen.is_empty() {
        "nothing in the CPL tells them apart".to_string()
    } else {
        format!("{} does not tell them apart", seen.join("; "))
    };
    // Evidence the pin overrides (the CPL's own core edition) is named too.
    let against = against("this CPL", candidates, &iab_evidence(cpl, true))
        .map(|a| format!(" {a}."))
        .unwrap_or_default();
    EditionChoice {
        edition,
        determined: false,
        conflict: None,
        pinned: None,
        assumed: Some(format!(
            "Could not tell which ST 2067-201 edition this CPL follows; checked against \
             ST 2067-201:{} (the newest). The pinned {} ({}) is cited only by {}, and \
             {tells}.{against}{}",
            edition.label(),
            core.label(),
            core.option.name(),
            labels(candidates),
            pin_hint::<St2067_201Edition>(),
        )),
    }
}

/// What in a CPL names an ST 2067-201 edition (see [`cpl_iab_edition`]);
/// `with_core`: include the CPL's own determined ST 2067-2 edition.
fn iab_evidence(cpl: &CompositionPlaylist, with_core: bool) -> Vec<Evidence<St2067_201Edition>> {
    use St2067_201Edition::{V2019, V2021, V2026};
    let mut evidence = Vec::new();
    if with_core {
        match cpl_core_edition(cpl)
            .filter(|c| c.determined)
            .map(|c| c.edition)
        {
            Some(St2067_2Edition::V2016) => evidence.push(Evidence::one(
                V2019,
                "its ST 2067-2 edition is ST 2067-2:2016, which ST 2067-201:2019 cites",
            )),
            Some(St2067_2Edition::V2020) => evidence.push(Evidence {
                editions: vec![V2021, V2026],
                what: "its ST 2067-2 edition is ST 2067-2:2020, which ST 2067-201:2021 and :2026 \
                       cite"
                    .into(),
            }),
            _ => {}
        }
    }
    if uses_marker_scope_2020(cpl) {
        evidence.push(Evidence {
            editions: vec![V2021, V2026],
            what: format!(
                "it uses the Marker Label scope `{MARKER_SCOPE_2020}` (ST 2067-3:2020), which \
                 ST 2067-201:2021 and :2026 cite"
            ),
        });
    }
    if let Some(item) = cpl.source_xml.as_deref().and_then(iab_2026_item) {
        evidence.push(Evidence::one(
            V2026,
            format!(
                "its IAB essence descriptor carries {item}, which only ST 2067-201:2026 defines"
            ),
        ));
    }
    evidence
}

/// The ST 2067-201 editions that cite ST 2067-2 edition `core` (2019 §3:
/// ST 2067-2:2016; 2021 and 2026: :2020); every edition when none is given
/// or none cites it (ST 2067-2:2013).
pub fn iab_editions_citing(core: Option<St2067_2Edition>) -> Vec<St2067_201Edition> {
    use St2067_201Edition::{V2019, V2021, V2026};
    match core {
        Some(St2067_2Edition::V2016) => vec![V2019],
        Some(St2067_2Edition::V2020) => vec![V2021, V2026],
        Some(St2067_2Edition::V2013) | None => St2067_201Edition::ALL.to_vec(),
    }
}

/// Whether a CPL uses the Marker Label scope only ST 2067-3:2020 defines.
fn uses_marker_scope_2020(cpl: &CompositionPlaylist) -> bool {
    cpl.segment_list.segments.iter().any(|s| {
        s.sequence_list.marker_sequences.iter().any(|seq| {
            seq.resource_list
                .resources
                .iter()
                .flat_map(|r| r.markers.iter())
                .any(|m| m.label.effective_scope() == MARKER_SCOPE_2020)
        })
    })
}

/// The first ST 2067-201:2026-only IAB descriptor element in `xml`
/// (`IABMaxObjectCount`, `IABChannelSubDescriptor`), by local name.
fn iab_2026_item(xml: &str) -> Option<&'static str> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) | Event::Empty(e) => {
                for item in ["IABMaxObjectCount", "IABChannelSubDescriptor"] {
                    if e.local_name().as_ref() == item {
                        return Some(item);
                    }
                }
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

/// The ST 2067-2 editions a CPL namespace allows: ST 2067-2:2013 uses
/// ST 2067-3:2013 (2013 §6.1); 2016 and 2020 both use the ST 2067-3:2016
/// namespace. `None` for a namespace that is not an ST 2067-3 namespace (no
/// Core Constraints validator runs).
fn core_candidates(ns: &CplNamespace) -> Option<&'static [St2067_2Edition]> {
    use St2067_2Edition::{V2013, V2016, V2020};
    match ns {
        CplNamespace::Smpte2067_3_2013 => Some(&[V2013]),
        CplNamespace::Smpte2067_3_2016 => Some(&[V2016, V2020]),
        CplNamespace::Dci429_7 | CplNamespace::Unknown(_) => None,
    }
}

/// The ST 2067-2 edition an App #2E edition references: ST 2067-21:2014 and
/// :2016 apply ST 2067-20:2013 / :2016, which reference ST 2067-2:2013 /
/// :2016; ST 2067-21:2020, :2023 and :2026 reference ST 2067-2:2020.
fn core_edition_of_app2e(app: App2EEdition) -> St2067_2Edition {
    match app {
        App2EEdition::V2014 => St2067_2Edition::V2013,
        App2EEdition::V2016 => St2067_2Edition::V2016,
        App2EEdition::V2020 | App2EEdition::V2023 | App2EEdition::V2026 => St2067_2Edition::V2020,
    }
}

/// What in a CPL names an ST 2067-2 edition:
/// - the namespace of its `ApplicationIdentification` element (ST 2067-2
///   §6.1 defines it in its edition's Core Constraints namespace), else every
///   Core Constraints namespace it declares;
/// - every App #2E edition its `ApplicationIdentification` lists, by the
///   ST 2067-2 edition that edition references.
pub fn cpl_core_evidence(cpl: &CompositionPlaylist) -> Vec<Evidence<St2067_2Edition>> {
    let mut out = Vec::new();
    if let Some(e) = application_identification_core_edition(cpl) {
        out.push(Evidence::one(
            e,
            format!(
                "its ApplicationIdentification element is in the ST 2067-2:{} Core Constraints \
                 namespace",
                e.label()
            ),
        ));
    } else {
        for e in declared_core_constraints_editions(cpl) {
            out.push(Evidence::one(
                e,
                format!(
                    "it declares the ST 2067-2:{} Core Constraints namespace",
                    e.label()
                ),
            ));
        }
    }
    let app_ids = cpl
        .extension_properties
        .as_ref()
        .and_then(|e| e.application_identification.as_deref())
        .unwrap_or_default();
    // A Core Constraints namespace listed as an ApplicationIdentification
    // value names that edition (no second Core Constraints validator runs
    // for it: see `push_application_validators`).
    for e in app_ids
        .split_whitespace()
        .filter_map(core_edition_of_namespace)
    {
        out.push(Evidence::one(
            e,
            format!(
                "its ApplicationIdentification lists the ST 2067-2:{} Core Constraints namespace",
                e.label()
            ),
        ));
    }
    for app in app_ids
        .split_whitespace()
        .filter_map(App2EEdition::from_application_identification)
    {
        let e = core_edition_of_app2e(app);
        out.push(Evidence::one(
            e,
            format!(
                "its ApplicationIdentification lists ST 2067-21:{}, which references \
                 ST 2067-2:{}",
                app.label(),
                e.label()
            ),
        ));
    }
    out
}

/// The ST 2067-2 edition a CPL's Core Constraints are checked against when
/// the caller pins none (see [`resolve`]); `None` when the CPL namespace is
/// not an ST 2067-3 namespace.
pub fn cpl_core_edition(cpl: &CompositionPlaylist) -> Option<EditionChoice<St2067_2Edition>> {
    let candidates = core_candidates(&cpl.namespace)?;
    Some(resolve(
        "this CPL",
        &format!("its namespace `{}`", cpl.namespace),
        candidates,
        &cpl_core_evidence(cpl),
    ))
}

/// The ST 2067-2 edition of a Core Constraints namespace URI.
fn core_edition_of_namespace(uri: &str) -> Option<St2067_2Edition> {
    [
        (CoreSpecTarget::St2067_2_2013, St2067_2Edition::V2013),
        (CoreSpecTarget::St2067_2_2016, St2067_2Edition::V2016),
        (CoreSpecTarget::St2067_2_2020, St2067_2Edition::V2020),
    ]
    .into_iter()
    .find(|(t, _)| t.namespace_uri() == uri)
    .map(|(_, e)| e)
}

/// The ST 2067-2 edition of the namespace of the CPL's
/// `ApplicationIdentification` element (ST 2067-2 §6.1 defines the element in
/// the Core Constraints namespace of its edition), or `None` when the element
/// is absent, its namespace cannot be resolved, or it is not a Core
/// Constraints namespace.
pub fn application_identification_core_edition(
    cpl: &CompositionPlaylist,
) -> Option<St2067_2Edition> {
    scan_namespaces(cpl.source_xml.as_deref()?)?
        .application_identification
        .as_deref()
        .and_then(core_edition_of_namespace)
}

/// The ST 2067-2 editions whose Core Constraints namespace the CPL declares
/// (`xmlns:cc="http://www.smpte-ra.org/ns/2067-2/2020"`), oldest first;
/// empty when it declares none or its source XML was not kept.
pub fn declared_core_constraints_editions(cpl: &CompositionPlaylist) -> Vec<St2067_2Edition> {
    let Some(ns) = cpl.source_xml.as_deref().and_then(scan_namespaces) else {
        return Vec::new();
    };
    let mut editions: Vec<St2067_2Edition> = ns
        .declared
        .iter()
        .filter_map(|uri| core_edition_of_namespace(uri))
        .collect();
    editions.sort();
    editions.dedup();
    editions
}

/// Namespace facts of an XML document, read with a namespace-aware parser.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct XmlNamespaces {
    /// Every namespace URI declared (`xmlns`, `xmlns:p`) in the document.
    declared: Vec<String>,
    /// The namespace of the first `ApplicationIdentification` element,
    /// resolved in that element's scope.
    application_identification: Option<String>,
}

/// Read the namespace declarations of `xml` and the namespace of its first
/// `ApplicationIdentification` element; `None` when the XML is not
/// well-formed.
fn scan_namespaces(xml: &str) -> Option<XmlNamespaces> {
    use quick_xml::events::Event;
    use quick_xml::name::ResolveResult;

    let mut reader = quick_xml::NsReader::from_str(xml);
    let mut out = XmlNamespaces::default();
    loop {
        match reader.read_resolved_event().ok()? {
            (ns, Event::Start(e)) | (ns, Event::Empty(e)) => {
                for attr in e.attributes().flatten() {
                    let key = attr.key.as_ref();
                    if key == "xmlns" || key.starts_with("xmlns:") {
                        if let Ok(v) = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0) {
                            out.declared.push(v.trim().to_string());
                        }
                    }
                }
                if out.application_identification.is_none()
                    && e.local_name().as_ref() == "ApplicationIdentification"
                {
                    if let ResolveResult::Bound(n) = ns {
                        out.application_identification = Some(n.as_ref().trim().to_string());
                    }
                }
            }
            (_, Event::Eof) => return Some(out),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpl(xml: &str) -> CompositionPlaylist {
        let mut c = crate::cpl::parse_cpl(BASE).expect("base CPL parses");
        c.source_xml = Some(xml.to_string());
        c
    }

    /// A minimal 2016-namespace CPL the parser accepts.
    const BASE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2016">
  <Id>urn:uuid:00000000-0000-0000-0000-000000000001</Id>
  <IssueDate>2024-01-01T00:00:00Z</IssueDate>
  <ContentTitle>T</ContentTitle>
  <EditRate>24 1</EditRate>
  <SegmentList><Segment><Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id><SequenceList/></Segment></SegmentList>
</CompositionPlaylist>"#;

    const NS_2016: &str = "http://www.smpte-ra.org/schemas/2067-2/2016";
    const NS_2020: &str = "http://www.smpte-ra.org/ns/2067-2/2020";

    fn with_ext(root_attrs: &str, ext: &str) -> String {
        format!(
            r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2016" {root_attrs}>
  <ExtensionProperties>{ext}</ExtensionProperties>
</CompositionPlaylist>"#
        )
    }

    #[test]
    fn app_id_namespace_from_a_double_quoted_prefix() {
        let xml = with_ext(
            &format!(r#"xmlns:cc="{NS_2020}""#),
            "<cc:ApplicationIdentification>x</cc:ApplicationIdentification>",
        );
        assert_eq!(
            application_identification_core_edition(&cpl(&xml)),
            Some(St2067_2Edition::V2020)
        );
    }

    #[test]
    fn app_id_namespace_from_a_single_quoted_prefix() {
        let xml = with_ext(
            &format!("xmlns:cc='{NS_2020}'"),
            "<cc:ApplicationIdentification>x</cc:ApplicationIdentification>",
        );
        assert_eq!(
            application_identification_core_edition(&cpl(&xml)),
            Some(St2067_2Edition::V2020)
        );
    }

    /// The prefix is resolved in the element's own scope, not from the
    /// first `xmlns:cc` in the document.
    #[test]
    fn app_id_prefix_is_resolved_in_scope() {
        let xml = with_ext(
            "",
            &format!(
                r#"<x:Other xmlns:x="urn:x" xmlns:cc="{NS_2016}"/>
<cc:ApplicationIdentification xmlns:cc="{NS_2020}">x</cc:ApplicationIdentification>"#
            ),
        );
        assert_eq!(
            application_identification_core_edition(&cpl(&xml)),
            Some(St2067_2Edition::V2020)
        );
        let xml = with_ext(
            "",
            &format!(
                r#"<x:Other xmlns:x="urn:x" xmlns:cc="{NS_2016}"><cc:Y/></x:Other>
<x:Wrap xmlns:x="urn:x" xmlns:cc="{NS_2020}"><cc:ApplicationIdentification>x</cc:ApplicationIdentification></x:Wrap>"#
            ),
        );
        assert_eq!(
            application_identification_core_edition(&cpl(&xml)),
            Some(St2067_2Edition::V2020)
        );
    }

    /// A default namespace on an ancestor applies to an unprefixed element.
    #[test]
    fn app_id_in_an_inherited_default_namespace() {
        let xml = with_ext(
            "",
            &format!(
                r#"<Wrap xmlns="{NS_2016}"><ApplicationIdentification>x</ApplicationIdentification></Wrap>"#
            ),
        );
        assert_eq!(
            application_identification_core_edition(&cpl(&xml)),
            Some(St2067_2Edition::V2016)
        );
    }

    /// Unprefixed in the CPL namespace: not a Core Constraints namespace.
    #[test]
    fn app_id_in_the_cpl_namespace_names_no_core_edition() {
        let xml = with_ext(
            "",
            "<ApplicationIdentification>x</ApplicationIdentification>",
        );
        assert_eq!(application_identification_core_edition(&cpl(&xml)), None);
    }

    #[test]
    fn declared_core_namespaces_in_either_quote_style() {
        let xml = with_ext(&format!(r#"xmlns:a='{NS_2016}' xmlns:b="{NS_2020}""#), "");
        assert_eq!(
            declared_core_constraints_editions(&cpl(&xml)),
            vec![St2067_2Edition::V2016, St2067_2Edition::V2020]
        );
    }

    fn with_namespace(ns: CplNamespace) -> CompositionPlaylist {
        let mut c = crate::cpl::parse_cpl(BASE).expect("base CPL parses");
        c.namespace = ns;
        c
    }

    /// ST 2067-2:2016 cites ST 2067-3:2016 and :2020 cites :2020: a CPL whose
    /// Core Constraints edition is determined (or pinned) determines its
    /// ST 2067-3 edition.
    #[test]
    fn st2067_3_follows_the_dated_core_reference() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-data/IAB/CompleteIMP/CPL_e0265fda-cb35-4e35-a4e4-4f44d82d2a52.xml"
        );
        let iab = crate::cpl::parse_cpl(&std::fs::read_to_string(path).unwrap()).unwrap();
        let c = cpl_edition(&iab, None, None);
        assert_eq!((c.edition, c.assumed), (St2067_3Edition::V2016, None));
        // ST 2067-201:2019 cites ST 2067-3:2016; :2021 cites :2020, against
        // the 2016 core: announced.
        let c = cpl_edition(&iab, None, Some(St2067_201Edition::V2019));
        assert_eq!((c.edition, c.assumed), (St2067_3Edition::V2016, None));
        let c = cpl_edition(&iab, None, Some(St2067_201Edition::V2021));
        assert_eq!(c.edition, St2067_3Edition::V2020);
        assert!(c
            .assumed
            .unwrap()
            .contains("ST 2067-201:2021, cites ST 2067-3:2020"));

        let bare = with_namespace(CplNamespace::Smpte2067_3_2016);
        let c = cpl_edition(&bare, Some(St2067_2Edition::V2016), None);
        assert_eq!((c.edition, c.assumed), (St2067_3Edition::V2016, None));
    }

    /// The 2020 marker scope names ST 2067-3:2020, unless the core is pinned.
    #[test]
    fn st2067_3_2020_marker_scope_yields_to_a_core_pin() {
        let mut bare = with_namespace(CplNamespace::Smpte2067_3_2016);
        bare.source_xml = None;
        let xml = BASE.replace(
            "<SequenceList/>",
            r#"<SequenceList><MarkerSequence><Id>urn:uuid:00000000-0000-0000-0000-000000000003</Id><TrackId>urn:uuid:00000000-0000-0000-0000-000000000004</TrackId><ResourceList><Resource><Id>urn:uuid:00000000-0000-0000-0000-000000000005</Id><IntrinsicDuration>10</IntrinsicDuration><Marker><Label scope="http://www.smpte-ra.org/schemas/2067-3/2020#standard-markers">FFEI</Label><Offset>0</Offset></Marker></Resource></ResourceList></MarkerSequence></SequenceList>"#,
        );
        let cpl = crate::cpl::parse_cpl(&xml).unwrap();
        let c = cpl_edition(&cpl, None, None);
        assert_eq!((c.edition, c.assumed), (St2067_3Edition::V2020, None));
        // A pinned ST 2067-2 edition pins the ST 2067-3 edition it cites;
        // the document's evidence does not override the pin.
        let c = cpl_edition(&cpl, Some(St2067_2Edition::V2016), None);
        assert_eq!(c.edition, St2067_3Edition::V2016);
        assert_eq!((c.assumed, c.conflict), (None, None));
        // The evidence the pin overrides is named in its notice.
        let m = c.pinned.expect("pinned");
        assert!(
            m.contains("Against the pin, this CPL points to ST 2067-3:2020: it uses the Marker Label scope"),
            "{m}"
        );
    }

    /// A pinned ST 2067-2 edition pins the ST 2067-3 edition it cites over
    /// the CPL namespace (2013 namespace, pinned 2016 core: ST 2067-3:2016).
    #[test]
    fn core_pin_overrides_the_cpl_namespace() {
        let cpl = with_namespace(CplNamespace::Smpte2067_3_2013);
        for (core, cpl_ed) in [
            (St2067_2Edition::V2013, St2067_3Edition::V2013),
            (St2067_2Edition::V2016, St2067_3Edition::V2016),
            (St2067_2Edition::V2020, St2067_3Edition::V2020),
        ] {
            let c = cpl_edition(&cpl, Some(core), None);
            assert_eq!(c.edition, cpl_ed, "{core:?}");
            assert_eq!((c.assumed, c.conflict), (None, None), "{core:?}");
        }
    }

    /// The ST 2067-201 edition follows a pinned ST 2067-2 edition: 2016 is
    /// cited only by ST 2067-201:2019; 2020 by :2021 and :2026, which the
    /// CPL may still tell apart. A separate ST 2067-201 pin wins.
    #[test]
    fn iab_edition_follows_the_core_pin() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-data/IAB/CompleteIMP/CPL_e0265fda-cb35-4e35-a4e4-4f44d82d2a52.xml"
        );
        let iab = crate::cpl::parse_cpl(&std::fs::read_to_string(path).unwrap()).unwrap();
        // The CPL's own core edition is 2016; pinning 2020 moves IAB along.
        let c = cpl_iab_edition(&iab, None, None);
        assert_eq!(c.edition, St2067_201Edition::V2019);
        let c = cpl_iab_edition(&iab, Some(St2067_2Edition::V2016), None);
        assert_eq!((c.edition, c.determined), (St2067_201Edition::V2019, true));
        assert_eq!((c.assumed, c.conflict), (None, None));
        let c = cpl_iab_edition(&iab, Some(St2067_2Edition::V2020), None);
        assert_eq!(c.edition, St2067_201Edition::V2026);
        assert!(!c.determined);
        let why = c.assumed.expect("2021 and 2026 both cite ST 2067-2:2020");
        assert!(
            why.contains(
                "The pinned ST 2067-2:2020 (coreSpec / --core-spec) is cited only by \
                 ST 2067-201:2021 and ST 2067-201:2026, and nothing in the CPL tells them apart"
            ),
            "{why}"
        );
        // The CPL's own core edition (2016 → ST 2067-201:2019) is what the
        // pin overrides: named.
        assert!(
            why.contains("Against the pin, this CPL points to ST 2067-201:2019"),
            "{why}"
        );
        // A 2026-only descriptor item then picks 2026: the pin's narrowing
        // is announced with it.
        let mut with_2026 = crate::cpl::parse_cpl(&std::fs::read_to_string(path).unwrap()).unwrap();
        let xml = with_2026.source_xml.clone().unwrap();
        let at = xml.rfind("</").unwrap();
        with_2026.source_xml = Some(format!(
            "{}<x:IABMaxObjectCount xmlns:x=\"urn:x\">1</x:IABMaxObjectCount>{}",
            &xml[..at],
            &xml[at..]
        ));
        let c = cpl_iab_edition(&with_2026, Some(St2067_2Edition::V2020), None);
        assert_eq!((c.edition, c.assumed), (St2067_201Edition::V2026, None));
        let m = c.pinned.expect("pinned");
        assert!(
            m.contains("The ST 2067-2:2020 pin leaves ST 2067-201:2021 and ST 2067-201:2026"),
            "{m}"
        );
        let c = cpl_iab_edition(
            &iab,
            Some(St2067_2Edition::V2016),
            Some(St2067_201Edition::V2021),
        );
        assert_eq!(c.edition, St2067_201Edition::V2021);
    }

    #[test]
    fn st2067_3_2013_namespace_is_determined() {
        let c = cpl_edition(&with_namespace(CplNamespace::Smpte2067_3_2013), None, None);
        assert_eq!(c.edition, St2067_3Edition::V2013);
        assert_eq!(c.assumed, None);
    }

    /// 2016 and 2020 share the namespace; nothing tells them apart.
    #[test]
    fn st2067_3_2016_namespace_assumes_2020_and_says_so() {
        let c = cpl_edition(&with_namespace(CplNamespace::Smpte2067_3_2016), None, None);
        assert_eq!(c.edition, St2067_3Edition::V2020);
        let why = c.assumed.expect("announced");
        assert!(
            why.starts_with(
                "Could not tell which ST 2067-3 edition this CPL follows; checked against \
                 ST 2067-3:2020 (the newest). "
            ),
            "{why}"
        );
        assert!(
            why.contains("Its namespace `http://www.smpte-ra.org/schemas/2067-3/2016` is used by ST 2067-3:2016 and ST 2067-3:2020"),
            "{why}"
        );
        assert!(
            why.ends_with("If you know the edition, pin it (cplSpec / --cpl-spec)."),
            "{why}"
        );
    }

    /// An ST 429-7 (DCI) or unknown namespace is not an ST 2067-3
    /// namespace: the newest edition, announced (was 2013 / 2016 silently).
    #[test]
    fn non_st2067_3_namespaces_assume_the_newest_and_say_so() {
        for ns in [
            CplNamespace::Dci429_7,
            CplNamespace::Unknown("urn:example".into()),
            CplNamespace::Unknown(String::new()),
        ] {
            let c = cpl_edition(&with_namespace(ns.clone()), None, None);
            assert_eq!(c.edition, St2067_3Edition::V2020, "{ns:?}");
            let why = c.assumed.expect("announced");
            assert!(
                why.contains("is not the namespace of any ST 2067-3 edition"),
                "{why}"
            );
        }
    }

    #[test]
    fn evidence_against_the_namespace_edition_is_announced() {
        use St2067_2Edition::{V2013, V2020};
        let c = resolve("X", "ns", &[V2013], &[Evidence::one(V2013, "a")]);
        assert_eq!((c.edition, c.assumed, c.conflict), (V2013, None, None));
        let c = resolve("X", "ns", &[V2013], &[Evidence::one(V2020, "b")]);
        assert_eq!(c.edition, V2013, "the namespace decides");
        assert!(c.determined, "the namespace still determines it");
        // A conflict, not an assumption (EditionConflict, not EditionAssumed).
        assert_eq!(c.assumed, None);
        let why = c.conflict.expect("the conflict is reported");
        assert!(
            why.contains("ST 2067-2:2013") && why.contains("ST 2067-2:2020"),
            "{why}"
        );
        assert!(why.contains("b"), "{why}");
        assert!(why.contains("checked against ST 2067-2:2013"), "{why}");
    }

    #[test]
    fn evidence_narrows_and_conflicts_are_announced() {
        use St2067_2Edition::{V2016, V2020};
        let c = resolve("X", "ns", &[V2016, V2020], &[Evidence::one(V2016, "a")]);
        assert_eq!((c.edition, c.assumed), (V2016, None));
        let c = resolve(
            "X",
            "ns",
            &[V2016, V2020],
            &[Evidence::one(V2016, "a"), Evidence::one(V2020, "b")],
        );
        assert_eq!(c.edition, V2020);
        let why = c.assumed.unwrap();
        assert!(
            why.contains("the evidence does not agree: a (ST 2067-2:2016); b (ST 2067-2:2020)"),
            "{why}"
        );
    }

    /// MXF editions come from the dated references of the specs that apply.
    #[test]
    fn mxf_editions_follow_the_dated_references() {
        use St2067_201Edition as Iab;
        // Every ST 2067-2 edition references ST 377-1:2011; 2020 references
        // ST 377-4:2012.
        let (one, four) = mxf_editions("f", &[St2067_2Edition::V2020], None);
        assert_eq!((one.edition, one.assumed), (St377_1Edition::V2011, None));
        assert_eq!((four.edition, four.assumed), (St377_4Edition::V2012, None));
        // 2013 and 2016 cite "ST 377-4:2011", read as ST 377-4:2012 (JP):
        // determined, no notice.
        for core in [St2067_2Edition::V2013, St2067_2Edition::V2016] {
            let (_, four) = mxf_editions("f", &[core], None);
            assert_eq!((four.edition, four.assumed), (St377_4Edition::V2012, None));
        }
        // IAB 2026 references ST 377-1:2019 / 377-4:2021; with ST 2067-2's
        // 377-1:2011 that conflicts: newest, announced.
        let (one, four) = mxf_editions("f", &[St2067_2Edition::V2020], Some(Iab::V2026));
        assert_eq!(one.edition, St377_1Edition::V2019);
        assert!(one.assumed.unwrap().contains("the evidence does not agree"));
        assert_eq!(four.edition, St377_4Edition::V2021);
        assert!(four.assumed.is_some());
        // IAB 2019 agrees with ST 2067-2:2020.
        let (one, four) = mxf_editions("f", &[St2067_2Edition::V2020], Some(Iab::V2019));
        assert_eq!((one.edition, one.assumed), (St377_1Edition::V2011, None));
        assert_eq!((four.edition, four.assumed), (St377_4Edition::V2012, None));
        // No determined ST 2067-2 edition: every edition cites ST 377-1:2011
        // and (read as) ST 377-4:2012, so the file's editions are still known.
        let (one, four) = mxf_editions("f", &[], None);
        assert_eq!((one.edition, one.determined), (St377_1Edition::V2011, true));
        assert_eq!(
            (four.edition, four.determined),
            (St377_4Edition::V2012, true)
        );
        // Referenced by CPLs of several ST 2067-2 editions: they all cite
        // ST 377-1:2011 and (read as) ST 377-4:2012.
        let all = [
            St2067_2Edition::V2013,
            St2067_2Edition::V2016,
            St2067_2Edition::V2020,
        ];
        let (one, four) = mxf_editions("f", &all, None);
        assert_eq!((one.edition, one.assumed), (St377_1Edition::V2011, None));
        assert_eq!((four.edition, four.assumed), (St377_4Edition::V2012, None));
    }

    #[test]
    fn known_core_namespaces() {
        assert_eq!(
            core_edition_of_namespace(NS_2016),
            Some(St2067_2Edition::V2016)
        );
        assert_eq!(core_edition_of_namespace("urn:x"), None);
    }
}
