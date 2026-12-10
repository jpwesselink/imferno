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

use super::{App2EEdition, App2Edition, CoreSpecTarget};
use crate::catalogue::st2067_50::St2067_50Edition;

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

    /// The pinned edition, `ST 2067-2:2016` (the option is named apart).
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

/// The first sentence of a message, without its full stop (see
/// [`crate::diagnostics::first_sentence_end`]).
fn first_sentence(s: &str) -> &str {
    match crate::diagnostics::first_sentence_end(s) {
        Some(i) => &s[..i],
        None => s.trim_end_matches('.'),
    }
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
        own.assumed.as_ref().map(|a| {
            let why = first_sentence(a).split(", so").next().unwrap_or_default();
            format!(
                "but only as an assumption: imferno {}",
                lower_first(why.trim())
            )
        })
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

/// The editions the caller pinned, one per spec. Each pins its own spec
/// and, through the dated references between ST 2067-2, ST 2067-3 and
/// ST 2067-201, the editions of the others it cites or is cited by (see
/// [`apply_pins`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pins {
    /// ST 2067-2 (`coreSpec`, or `core_namespace_uri`).
    pub core: Option<CorePin>,
    /// ST 2067-3 (`cplSpec`).
    pub cpl: Option<St2067_3Edition>,
    /// ST 2067-201 (`iabSpec`); applies to CPLs with IAB Virtual Tracks.
    pub iab: Option<St2067_201Edition>,
}

/// The editions of one spec a pin of another spec leaves, through their
/// dated references (`ST 2067-201:2019` → ST 2067-2:2016).
struct Follow<E> {
    editions: Vec<E>,
    /// The pinned edition, `ST 2067-201:2019`.
    pin: String,
    option: PinOption,
}

impl<E: Edition> Follow<E> {
    fn new<P: Edition>(pinned: P, option: PinOption, editions: Vec<E>) -> Self {
        Self {
            editions,
            pin: label_of(pinned),
            option,
        }
    }

    /// `The ST 2067-201:2021 pin (iabSpec / --iab-spec) points to
    /// ST 2067-3:2020 instead; the ST 2067-2:2016 pin wins`.
    fn overridden(&self, winner: &str) -> String {
        format!(
            "The {} pin ({}) points to {} instead; the {winner} pin wins",
            self.pin,
            self.option.name(),
            labels(&self.editions)
        )
    }
}

/// `A and B`.
fn and_list(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// The edition of `E`'s spec the pins set for `subject`, or `None` when no
/// pin bears on it (the caller then applies `own`, the unpinned choice).
///
/// - `direct`, the spec's own pin, wins; a pin of another spec that points
///   elsewhere is named in its notice.
/// - Otherwise the editions the other pins leave (`follows`, highest
///   precedence first: coreSpec, cplSpec, iabSpec) are intersected; a pin
///   whose editions share none with the higher ones is named in the notice
///   (the higher one wins). One edition left: it is applied, as following
///   from those pins. Several: `free`, the document's evidence the pins do
///   not replace, may pick one; else the newest is applied and announced
///   (EditionAssumed).
///
/// `evidence` is what the document says without pins; `declared` its
/// namespace (see [`pinned_choice`]).
#[allow(clippy::too_many_arguments)]
fn apply_pins<E: Edition + Ord>(
    direct: Option<(E, PinOption)>,
    follows: Vec<Follow<E>>,
    subject: &str,
    declared: &str,
    evidence: &[Evidence<E>],
    free: &[Evidence<E>],
    own: &EditionChoice<E>,
) -> Option<EditionChoice<E>> {
    if let Some((edition, option)) = direct {
        let winner = label_of(edition);
        let notes = follows
            .iter()
            .filter(|f| !f.editions.contains(&edition))
            .map(|f| f.overridden(&winner))
            .collect();
        return Some(pinned_choice(
            edition,
            &PinSource::Direct(option),
            subject,
            declared,
            evidence,
            own,
            notes,
        ));
    }
    let mut follows = follows.into_iter();
    let first = follows.next()?;
    let mut candidates = first.editions.clone();
    let mut sources = vec![(first.pin.clone(), first.option)];
    let mut notes = Vec::new();
    for f in follows {
        let both: Vec<E> = candidates
            .iter()
            .copied()
            .filter(|c| f.editions.contains(c))
            .collect();
        if both.is_empty() {
            notes.push(f.overridden(&first.pin));
        } else {
            candidates = both;
            sources.push((f.pin, f.option));
        }
    }
    candidates.sort();
    candidates.dedup();
    let source = PinSource::Follows(sources.clone());
    if let [only] = candidates.as_slice() {
        return Some(pinned_choice(
            *only, &source, subject, declared, evidence, own, notes,
        ));
    }
    // The pins leave several editions; the document's own evidence (what
    // the pins replace aside) may pick one.
    let left: Vec<E> = candidates
        .iter()
        .copied()
        .filter(|c| free.iter().all(|ev| ev.editions.contains(c)))
        .collect();
    let names: Vec<String> = sources.iter().map(|(p, _)| p.clone()).collect();
    if let [only] = left.as_slice() {
        let (pin, verb) = if names.len() > 1 {
            ("pins", "leave")
        } else {
            ("pin", "leaves")
        };
        notes.insert(
            0,
            format!(
                "The {} {pin} {verb} {}; the CPL decides between them",
                and_list(&names),
                labels(&candidates)
            ),
        );
        return Some(pinned_choice(
            *only, &source, subject, declared, evidence, own, notes,
        ));
    }
    let edition = *candidates.last().expect("several candidates");
    let seen: Vec<&str> = free.iter().map(|ev| ev.what.as_str()).collect();
    let tells = if seen.is_empty() {
        "nothing in the CPL tells them apart".to_string()
    } else {
        format!("{} does not tell them apart", seen.join("; "))
    };
    let pinned: Vec<String> = sources
        .iter()
        .map(|(p, o)| format!("{p} ({})", o.name()))
        .collect();
    let is = if pinned.len() > 1 { "are" } else { "is" };
    // Evidence the pins override (e.g. the CPL's own core edition) is named.
    let mut extra: String = against(subject, &candidates, evidence)
        .map(|a| format!(" {a}."))
        .unwrap_or_default();
    for n in notes {
        extra.push(' ');
        extra.push_str(&n);
        extra.push('.');
    }
    Some(EditionChoice {
        edition,
        determined: false,
        conflict: None,
        pinned: None,
        assumed: Some(format!(
            "Could not tell which {spec} edition {subject} follows, so it was checked against \
             {spec}:{}. That is the newest; the pinned {} {is} cited only by {}, and \
             {tells}.{extra}{}",
            edition.label(),
            and_list(&pinned),
            labels(&candidates),
            pin_hint::<E>(),
            spec = spec_name::<E>(),
        )),
    })
}

/// Whether the CPL has IAB Virtual Tracks (an ST 2067-201 pin applies).
fn has_iab(cpl: &CompositionPlaylist) -> bool {
    cpl.segment_list
        .segments
        .iter()
        .any(|s| !s.sequence_list.iab_sequences.is_empty())
}

/// `its namespace …`, for an EditionPinned message.
fn cpl_namespace_declared(cpl: &CompositionPlaylist) -> String {
    match &cpl.namespace {
        CplNamespace::Unknown(ns) if ns.is_empty() => "it has no namespace".into(),
        ns => format!("its namespace `{ns}`"),
    }
}

/// The ST 2067-2 edition of a CPL under `pins`: a coreSpec pin; else the
/// edition a cplSpec pin (ST 2067-3:2016 is cited by ST 2067-2:2016 only)
/// or, for a CPL with IAB Virtual Tracks, an iabSpec pin cites
/// (ST 2067-201:2019 §3: ST 2067-2:2016; 2021 and 2026: :2020), announced
/// (EditionPinned); else [`cpl_core_edition`]. `None` when the CPL
/// namespace is not an ST 2067-3 namespace and no coreSpec pin is given.
pub fn cpl_core_edition_with(
    cpl: &CompositionPlaylist,
    pins: &Pins,
) -> Option<EditionChoice<St2067_2Edition>> {
    let own = cpl_core_edition(cpl);
    let imf = own.is_some();
    let own = own.unwrap_or_else(|| {
        resolve(
            "this CPL",
            &format!("its namespace `{}`", cpl.namespace),
            &[],
            &[],
        )
    });
    let mut follows = Vec::new();
    // Outside IMF no Core Constraints validator runs: only a coreSpec pin
    // names the edition (NotImfCompositionPlaylist is reported against it).
    if imf {
        if let Some(c) = pins.cpl {
            follows.push(Follow::new(c, PinOption::Cpl, vec![core_of_st2067_3(c)]));
        }
        if let (Some(i), true) = (pins.iab, has_iab(cpl)) {
            follows.push(Follow::new(i, PinOption::Iab, vec![core_of_iab(i)]));
        }
    }
    match apply_pins(
        pins.core.map(|p| (p.edition, p.option)),
        follows,
        "this CPL",
        &cpl_namespace_declared(cpl),
        &cpl_core_evidence(cpl),
        &[],
        &own,
    ) {
        Some(choice) => Some(choice),
        None => imf.then_some(own),
    }
}

/// The ST 2067-2 edition of the package under `pins`, as for its CPLs
/// ([`cpl_core_edition_with`]): a coreSpec pin; else the edition a cplSpec
/// pin or (when `iab`: some CPL has IAB Virtual Tracks) an iabSpec pin
/// cites, announced as following from them (EditionPinned); `None` when no
/// pin bears on it (the caller applies `own`, the unpinned choice).
/// `declared` names its Packing List namespace, `evidence` the CPLs' own
/// editions.
pub fn package_core_edition_with(
    pins: &Pins,
    iab: bool,
    declared: &str,
    evidence: &[Evidence<St2067_2Edition>],
    own: &EditionChoice<St2067_2Edition>,
) -> Option<EditionChoice<St2067_2Edition>> {
    let mut follows = Vec::new();
    if let Some(c) = pins.cpl {
        follows.push(Follow::new(c, PinOption::Cpl, vec![core_of_st2067_3(c)]));
    }
    if let (Some(i), true) = (pins.iab, iab) {
        follows.push(Follow::new(i, PinOption::Iab, vec![core_of_iab(i)]));
    }
    apply_pins(
        pins.core.map(|p| (p.edition, p.option)),
        follows,
        "the package",
        declared,
        evidence,
        &[],
        own,
    )
}

/// Whether any of `cpls` has IAB Virtual Tracks.
pub fn any_has_iab<'a>(mut cpls: impl Iterator<Item = &'a CompositionPlaylist>) -> bool {
    cpls.any(has_iab)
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
                    "{}'s namespace says {spec}:{ed} but its contents say {}; checked against \
                     {spec}:{ed}. {} allows only {spec}:{ed}; {}.{}",
                    capitalize(subject),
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
            "Could not tell which {spec} edition {subject} follows, so it was checked against \
             {spec}:{}. That is the newest; {}.{}",
            edition.label(),
            why,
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
///   ST 2067-201 edition cites, when determined (a pinned ST 2067-201
///   edition is a pin, see [`cpl_edition`], not evidence);
/// - a Marker Label in the `2020#standard-markers` scope, which only
///   ST 2067-3:2020 defines.
///
/// An assumed edition is not evidence.
pub fn cpl_evidence(
    cpl: &CompositionPlaylist,
    core_checked: Option<St2067_2Edition>,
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
    if has_iab(cpl) {
        let iab = cpl_iab_edition(cpl, &Pins::default());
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

/// The ST 2067-3 edition whose rules are applied to a CPL under `pins`.
///
/// A cplSpec pin sets it. Otherwise the ST 2067-3 edition a pinned
/// ST 2067-2 edition cites, or (for a CPL with IAB Virtual Tracks) a pinned
/// ST 2067-201 edition cites, is applied over the CPL's namespace and
/// contents (one pin for everything) and announced as following from that
/// pin (EditionPinned); the coreSpec pin wins over the iabSpec pin. Only a
/// caller pin does this: a Core Constraints validator's own edition is
/// evidence ([`cpl_edition_checked_with`]).
///
/// Without pins ([`resolve`]): the 2013 namespace is ST 2067-3:2013; 2016
/// and 2020 share the 2016 namespace; an ST 429-7 (DCI) or unknown
/// namespace is not an ST 2067-3 namespace, so every edition is a
/// candidate and the newest is applied, announced.
pub fn cpl_edition(cpl: &CompositionPlaylist, pins: &Pins) -> EditionChoice<St2067_3Edition> {
    let own = cpl_edition_checked_with(cpl, None);
    let mut follows = Vec::new();
    if let Some(core) = pins.core {
        follows.push(Follow {
            editions: vec![st2067_3_of_core(core.edition)],
            pin: core.label(),
            option: core.option,
        });
    }
    if let (Some(i), true) = (pins.iab, has_iab(cpl)) {
        follows.push(Follow::new(i, PinOption::Iab, vec![st2067_3_of_iab(i)]));
    }
    apply_pins(
        pins.cpl.map(|e| (e, PinOption::Cpl)),
        follows,
        "this CPL",
        &cpl_namespace_declared(cpl),
        &cpl_evidence(cpl, None),
        &[],
        &own,
    )
    .unwrap_or(own)
}

/// The ST 2067-3 edition of a CPL checked by the Core Constraints validator
/// of ST 2067-2 edition `core_checked` (chosen by namespace, not pinned by
/// the caller): that edition is evidence for the ST 2067-3 edition it cites,
/// and the CPL's namespace still decides ([`cpl_evidence`], [`resolve`]).
pub fn cpl_edition_checked_with(
    cpl: &CompositionPlaylist,
    core_checked: Option<St2067_2Edition>,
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
        &cpl_evidence(cpl, core_checked),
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

/// The cplSpec / iabSpec pins that cite ST 2067-2 edition `core` for `cpl`
/// (its ST 2067-2 edition then follows from them; a coreSpec pin is not
/// listed): `(ST 2067-3:2020, cplSpec)`, `(ST 2067-201:2019, iabSpec)`.
pub fn core_pin_sources(
    cpl: &CompositionPlaylist,
    pins: &Pins,
    core: St2067_2Edition,
) -> Vec<(String, PinOption)> {
    let mut v = Vec::new();
    if let Some(c) = pins.cpl.filter(|c| core_of_st2067_3(*c) == core) {
        v.push((label_of(c), PinOption::Cpl));
    }
    if let Some(i) = pins.iab.filter(|i| has_iab(cpl) && core_of_iab(*i) == core) {
        v.push((label_of(i), PinOption::Iab));
    }
    v
}

/// The ST 2067-2 edition that cites ST 2067-3 edition `cpl` (2013 §6.1
/// uses the ST 2067-3:2013 namespace; 2016 and 2020 §3 cite
/// ST 2067-3:2016 / :2020): one per ST 2067-3 edition.
fn core_of_st2067_3(cpl: St2067_3Edition) -> St2067_2Edition {
    match cpl {
        St2067_3Edition::V2013 => St2067_2Edition::V2013,
        St2067_3Edition::V2016 => St2067_2Edition::V2016,
        St2067_3Edition::V2020 => St2067_2Edition::V2020,
    }
}

/// The ST 2067-2 edition an ST 2067-201 edition cites (2019 §3:
/// ST 2067-2:2016; 2021 and 2026: ST 2067-2:2020).
fn core_of_iab(iab: St2067_201Edition) -> St2067_2Edition {
    match iab {
        St2067_201Edition::V2019 => St2067_2Edition::V2016,
        St2067_201Edition::V2021 | St2067_201Edition::V2026 => St2067_2Edition::V2020,
    }
}

/// The ST 2067-201 editions that cite ST 2067-3 edition `cpl` (2019:
/// ST 2067-3:2016; 2021 and 2026: :2020); `None` for ST 2067-3:2013, which
/// none cites.
fn iab_editions_citing_st2067_3(cpl: St2067_3Edition) -> Option<Vec<St2067_201Edition>> {
    use St2067_201Edition::{V2019, V2021, V2026};
    match cpl {
        St2067_3Edition::V2013 => None,
        St2067_3Edition::V2016 => Some(vec![V2019]),
        St2067_3Edition::V2020 => Some(vec![V2021, V2026]),
    }
}

/// An ST 2067 plug-in whose rules apply to an MXF track file: a Virtual
/// Track of that plug-in references the file. Each cites ST 377-1:2019
/// (ST 2067-202:2023 and ST 2067-203:2023 dated; ST 2067-204:2026-05
/// undated, which it reads as the edition current at its publication:
/// ST 377-1:2019) and no ST 377-4 edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MxfPlugin {
    /// ST 2067-202:2023 (ISXD Track File).
    Isxd,
    /// ST 2067-203:2023 (MGA S-ADM Track File).
    Sadm,
    /// ST 2067-204:2026-05 (ADM Track File).
    Adm,
}

impl MxfPlugin {
    /// `ST 2067-202:2023`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Isxd => "ST 2067-202:2023",
            Self::Sadm => "ST 2067-203:2023",
            Self::Adm => "ST 2067-204:2026-05",
        }
    }
}

/// The specs that cite an edition of `E`'s spec for an MXF track file, for
/// the notice when they disagree.
struct Cites<E> {
    /// (spec that cites, edition it cites).
    by: Vec<(String, E)>,
    /// How a citation was read, when it is not a plain dated reference.
    notes: Vec<String>,
}

impl<E: Edition + Ord> Cites<E> {
    fn new() -> Self {
        Self {
            by: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn add(&mut self, by: impl Into<String>, edition: E) {
        self.by.push((by.into(), edition));
    }

    fn evidence(&self) -> Vec<Evidence<E>> {
        self.by
            .iter()
            .map(|(by, e)| Evidence::one(*e, format!("{by} references {}", label_of(*e))))
            .collect()
    }

    /// The edition for `subject`: the one they all cite, else the newest,
    /// announced in a plain sentence (`ST 377-1:2019 applied to this MXF
    /// file: ST 2067-202:2023 cites it and ST 2067-2:2020 cites :2011; the
    /// newer is used.`).
    fn resolve(&self, subject: &str) -> EditionChoice<E> {
        // Only the cited editions are candidates: when the citations
        // disagree the newest cited one is applied, not the newest edition
        // that exists.
        let cited: Vec<E> = self.by.iter().map(|(_, e)| *e).collect();
        let mut choice = resolve(subject, "", &cited, &self.evidence());
        if choice.determined {
            return choice;
        }
        let edition = choice.edition;
        let cite = |by: &[&str]| {
            let by: Vec<String> = by.iter().map(|s| s.to_string()).collect();
            let verb = if by.len() > 1 { "cite" } else { "cites" };
            format!("{} {verb}", and_list(&by))
        };
        let winners: Vec<&str> = self
            .by
            .iter()
            .filter(|(_, e)| *e == edition)
            .map(|(b, _)| b.as_str())
            .collect();
        let mut others: Vec<E> = self
            .by
            .iter()
            .map(|(_, e)| *e)
            .filter(|e| *e != edition)
            .collect();
        others.sort();
        others.dedup();
        let mut parts = vec![format!("{} it", cite(&winners))];
        for other in &others {
            let by: Vec<&str> = self
                .by
                .iter()
                .filter(|(_, e)| e == other)
                .map(|(b, _)| b.as_str())
                .collect();
            parts.push(format!("{} :{}", cite(&by), other.label()));
        }
        let mut message = format!(
            "{} applied to {subject}: {}; the {} is used.",
            label_of(edition),
            and_list(&parts),
            if others.len() > 1 { "newest" } else { "newer" },
        );
        for n in &self.notes {
            message.push(' ');
            message.push_str(n);
            message.push('.');
        }
        choice.assumed = Some(message);
        choice
    }
}

/// The ST 377-1 and ST 377-4 editions applied to an MXF track file.
///
/// MXF carries no namespace; the editions come from the dated normative
/// references of the specs whose rules apply to the file: ST 2067-2 (2013
/// references ST 377-1:2011 with its Amendments 1 and 2, `2011-Am1-Am2`;
/// 2016 and 2020 reference ST 377-1:2011 without them; 2020 references
/// ST 377-4:2012, 2013 and 2016 reference "ST 377-4:2011", read as
/// ST 377-4:2012), for an IAB
/// track file ST 2067-201 (2019: 377-1:2011 and 377-4:2012; 2021:
/// 377-1:2019 and 377-4:2012; 2026: 377-1:2019 and 377-4:2021), and for an
/// ISXD, S-ADM or ADM track file its plug-in ([`MxfPlugin`]: 377-1:2019).
/// When these disagree the newest is applied and
/// [`EditionChoice::assumed`] says which spec cites what (the caller
/// announces it when the file has findings of that spec).
///
/// `iab` is the ST 2067-201 edition and whether it is determined. An
/// assumed one still decides the editions it cites: the file is checked
/// against that one ST 2067-201 edition, so against what it cites. When
/// that changes an edition, one notice (on ST 377-1 when it changes, else
/// on ST 377-4) names the editions applied because of the assumption.
pub fn mxf_editions(
    subject: &str,
    cores: &[St2067_2Edition],
    iab: Option<(St2067_201Edition, bool)>,
    plugins: &[MxfPlugin],
) -> (EditionChoice<St377_1Edition>, EditionChoice<St377_4Edition>) {
    use St2067_201Edition as Iab;
    let mut cores = cores.to_vec();
    cores.sort();
    cores.dedup();
    let mut e1 = Cites::new();
    let mut e4 = Cites::new();
    if cores.is_empty() {
        // No determined ST 2067-2 edition is known. A CPL in the 2013
        // namespace always determines ST 2067-2:2013 (its namespace names
        // no other edition), so an undetermined one is 2016 or 2020, which
        // both cite ST 377-1:2011 without its amendments; every edition
        // cites (read as) ST 377-4:2012.
        e1.add("ST 2067-2:2016 and :2020", St377_1Edition::V2011);
        e4.add("every ST 2067-2 edition", St377_4Edition::V2012);
        e4.notes.push(
            "ST 2067-2:2013 and :2016 cite \"ST 377-4:2011\", read as ST 377-4:2012".to_string(),
        );
    }
    // ST 2067-2:2020 cites ST 377-4:2012. ST 2067-2:2013 and :2016 cite
    // "ST 377-4:2011", which never existed: ST 377-4 was approved on
    // 14 March 2012 and :2012 is its first edition, so the citation is read
    // as ST 377-4:2012 (JP, C17). It determines the edition; no notice.
    for core in cores {
        let by = format!("ST 2067-2:{}", core.label());
        // ST 2067-2:2013 §2 cites ST 377-1:2011 with Amendment 1:2012 and
        // Amendment 2:2012; :2016 and :2020 cite ST 377-1:2011 alone.
        let one = if core == St2067_2Edition::V2013 {
            St377_1Edition::V2011Am1Am2
        } else {
            St377_1Edition::V2011
        };
        e1.add(by.clone(), one);
        e4.add(by.clone(), St377_4Edition::V2012);
        if core != St2067_2Edition::V2020 {
            e4.notes.push(format!(
                "{by} cites \"ST 377-4:2011\", read as ST 377-4:2012"
            ));
        }
    }
    let mut plugins = plugins.to_vec();
    plugins.sort();
    plugins.dedup();
    for plugin in plugins {
        e1.add(plugin.label(), St377_1Edition::V2019);
        if plugin == MxfPlugin::Adm {
            e1.notes.push(
                "ST 2067-204:2026-05 cites ST 377-1 undated, read as ST 377-1:2019, the \
                 edition current at its publication"
                    .to_string(),
            );
        }
    }
    let Some((iab, iab_determined)) = iab else {
        return (e1.resolve(subject), e4.resolve(subject));
    };
    let (one, four) = match iab {
        Iab::V2019 => (St377_1Edition::V2011, St377_4Edition::V2012),
        Iab::V2021 => (St377_1Edition::V2019, St377_4Edition::V2012),
        Iab::V2026 => (St377_1Edition::V2019, St377_4Edition::V2021),
    };
    let iab_label = iab.label();
    let b1 = e1.resolve(subject);
    let b4 = e4.resolve(subject);
    e1.add(format!("ST 2067-201:{iab_label}"), one);
    e4.add(format!("ST 2067-201:{iab_label}"), four);
    let c1 = e1.resolve(subject);
    let c4 = e4.resolve(subject);
    if iab_determined {
        return (c1, c4);
    }
    // An assumed ST 2067-201 edition: an edition it does not change keeps
    // what the other specs give (and their notice); the ones it changes
    // share one notice that names the assumption.
    let (changed1, changed4) = (c1.edition != b1.edition, c4.edition != b4.edition);
    let mut applied = Vec::new();
    let mut otherwise = Vec::new();
    if changed1 {
        applied.push(label_of(c1.edition));
        otherwise.push(label_of(b1.edition));
    }
    if changed4 {
        applied.push(label_of(c4.edition));
        otherwise.push(label_of(b4.edition));
    }
    let message = (!applied.is_empty()).then(|| {
        format!(
            "{} {} applied to {subject} because ST 2067-201:{iab_label} is assumed for it and \
             cites {}. Without that assumption it would be checked against {}. Why \
             ST 2067-201:{iab_label} was assumed is in its own EditionAssumed notice; if you \
             know the edition, pin it ({}).",
            applied.join(" and "),
            if applied.len() > 1 { "were" } else { "was" },
            if applied.len() > 1 { "them" } else { "it" },
            otherwise.join(" and "),
            PinOption::Iab.name(),
        )
    });
    let out1 = if changed1 {
        EditionChoice {
            determined: false,
            assumed: message.clone(),
            ..c1
        }
    } else {
        b1
    };
    let out4 = if changed4 {
        EditionChoice {
            determined: false,
            // One notice for both.
            assumed: if changed1 { None } else { message },
            ..c4
        }
    } else {
        b4
    };
    (out1, out4)
}

/// The ST 2067-201 edition of the IAB rules applied to a CPL (and to the
/// track files its IAB Virtual Tracks reference) under `pins`.
///
/// An iabSpec pin sets it. Otherwise a pinned ST 2067-2 edition, then a
/// pinned ST 2067-3 edition, leaves only the editions that cite it
/// (ST 2067-201:2019 §3 cites ST 2067-2:2016 and ST 2067-3:2016; :2021 and
/// :2026 cite :2020; none cites the 2013 editions): one pin for everything,
/// see [`apply_pins`]. Every edition (2019, 2021, 2026) uses the 2019
/// namespace; without pins the evidence is:
/// - the CPL's ST 2067-2 edition when determined;
/// - the ST 2067-3 edition when the `2020#standard-markers` scope names it
///   (2021 and 2026 cite ST 2067-3:2020). The IAB-derived ST 2067-3 edition
///   is never fed back;
/// - an `IABMaxObjectCount` item or an `IABChannelSubDescriptor` in the CPL's
///   IAB essence descriptor, which only ST 2067-201:2026 defines (absence
///   says nothing).
///
/// An edition named only through the CPL's ST 2067-2 edition (its dated
/// reference) is applied but announced (EditionAssumed): the CPL itself
/// names no ST 2067-201 edition (an open interpretation question).
pub fn cpl_iab_edition(cpl: &CompositionPlaylist, pins: &Pins) -> EditionChoice<St2067_201Edition> {
    let own = cpl_iab_edition_unpinned(cpl);
    let mut follows = Vec::new();
    if let Some(core) = pins.core {
        if core.edition != St2067_2Edition::V2013 {
            follows.push(Follow {
                editions: iab_editions_citing(Some(core.edition)),
                pin: core.label(),
                option: core.option,
            });
        }
    }
    if let Some(c) = pins.cpl {
        if let Some(editions) = iab_editions_citing_st2067_3(c) {
            follows.push(Follow::new(c, PinOption::Cpl, editions));
        }
    }
    if pins.iab.is_none() && follows.is_empty() {
        // A pinned 2013 edition replaces the CPL's own ST 2067-2 edition,
        // but no ST 2067-201 edition cites it: only the rest of the CPL's
        // evidence is left.
        let mut uncited = Vec::new();
        if let Some(core) = pins.core.filter(|c| c.edition == St2067_2Edition::V2013) {
            uncited.push(format!("{} ({})", core.label(), core.option.name()));
        }
        if let Some(c) = pins.cpl.filter(|c| *c == St2067_3Edition::V2013) {
            uncited.push(format!("{} ({})", label_of(c), PinOption::Cpl.name()));
        }
        if !uncited.is_empty() {
            return iab_edition_under_uncited_pins(cpl, &uncited);
        }
    }
    apply_pins(
        pins.iab.map(|e| (e, PinOption::Iab)),
        follows,
        "this CPL",
        &format!(
            "its IAB namespace `{}`, which every ST 2067-201 edition uses",
            super::iab::URI_2019
        ),
        &iab_evidence(cpl, true),
        // The CPL's own core edition is what a core or CPL pin replaces.
        &iab_evidence(cpl, false),
        &own,
    )
    .unwrap_or(own)
}

/// [`cpl_iab_edition`] under pinned 2013 editions (`uncited`: `ST 2067-2:2013
/// (coreSpec / --core-spec)`), which no ST 2067-201 edition cites: the CPL's
/// evidence other than its own (overridden) ST 2067-2 edition decides; else
/// the newest left is applied, announced.
fn iab_edition_under_uncited_pins(
    cpl: &CompositionPlaylist,
    uncited: &[String],
) -> EditionChoice<St2067_201Edition> {
    let free = iab_evidence(cpl, false);
    let left: Vec<St2067_201Edition> = St2067_201Edition::ALL
        .iter()
        .copied()
        .filter(|c| free.iter().all(|ev| ev.editions.contains(c)))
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
    let candidates = if left.is_empty() {
        St2067_201Edition::ALL.to_vec()
    } else {
        left
    };
    let edition = *candidates.iter().max().expect("several candidates");
    let seen: Vec<&str> = free.iter().map(|ev| ev.what.as_str()).collect();
    let tells = if seen.is_empty() {
        "nothing in the CPL tells them apart".to_string()
    } else {
        format!("{} does not tell them apart", seen.join("; "))
    };
    EditionChoice {
        edition,
        determined: false,
        conflict: None,
        pinned: None,
        assumed: Some(format!(
            "Could not tell which ST 2067-201 edition this CPL follows, so it was checked \
             against ST 2067-201:{}. That is the newest; no ST 2067-201 edition cites the \
             pinned {}, so the pin names none of {}, and {tells}.{}",
            edition.label(),
            and_list(uncited),
            labels(&candidates),
            pin_hint::<St2067_201Edition>(),
        )),
    }
}

/// [`cpl_iab_edition`] without pins.
fn cpl_iab_edition_unpinned(cpl: &CompositionPlaylist) -> EditionChoice<St2067_201Edition> {
    let namespace = format!("its IAB namespace `{}`", super::iab::URI_2019);
    let mut choice = resolve(
        "this CPL",
        &namespace,
        St2067_201Edition::ALL,
        &iab_evidence(cpl, true),
    );
    if !choice.determined || choice.assumed.is_some() || choice.conflict.is_some() {
        return choice;
    }
    // Determined only through the CPL's ST 2067-2 edition: the dated
    // reference is imferno's reading, the CPL names no ST 2067-201 edition.
    let without_core = resolve(
        "this CPL",
        &namespace,
        St2067_201Edition::ALL,
        &iab_evidence(cpl, false),
    );
    if without_core.determined {
        return choice;
    }
    if let Some(core) = cpl_core_edition(cpl)
        .filter(|c| c.determined)
        .map(|c| c.edition)
    {
        // Assumed, so not evidence for the editions that follow from it
        // (the core edition it comes from already is).
        choice.determined = false;
        choice.assumed = Some(format!(
            "Could not tell which ST 2067-201 edition this CPL follows, so it was checked \
             against ST 2067-201:{ed}. Its core edition cites ST 2067-201:{ed}. Every \
             ST 2067-201 edition uses its IAB namespace `{uri}`, and nothing in the CPL names one. Its ST 2067-2 edition, \
             ST 2067-2:{core}, is cited only by ST 2067-201:{ed} (§3 Normative References); \
             imferno follows that dated reference, the CPL does not state it.{hint}",
            ed = choice.edition.label(),
            uri = super::iab::URI_2019,
            core = core.label(),
            hint = pin_hint::<St2067_201Edition>(),
        ));
    }
    choice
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

/// An Application a CPL lists in its ApplicationIdentification (App #2,
/// App #2E or App #5), and the ST 2067-2 edition its dated references apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationClaim {
    /// Its short name, `App #2E 2016`.
    pub short: String,
    /// Its spec and edition, `ST 2067-21:2016`.
    pub spec: String,
    /// The ST 2067-2 edition it references.
    pub core: St2067_2Edition,
}

/// The Applications (App #2, App #2E, App #5) the CPL's
/// ApplicationIdentification lists, in order.
pub fn application_claims(cpl: &CompositionPlaylist) -> Vec<ApplicationClaim> {
    let app_ids = cpl
        .extension_properties
        .as_ref()
        .and_then(|e| e.application_identification.as_deref())
        .unwrap_or_default();
    app_ids
        .split_whitespace()
        .filter_map(|uri| {
            if let Some(app) = St2067_50Edition::from_application_identification(uri) {
                return Some(ApplicationClaim {
                    short: format!("App #5 {}", app.label()),
                    spec: app.name().to_string(),
                    core: core_edition_of_app5(app),
                });
            }
            if let Some(app) = App2Edition::from_application_identification(uri) {
                let year = &app.name()["ST 2067-20:".len()..];
                return Some(ApplicationClaim {
                    short: format!("App #2 {year}"),
                    spec: app.name().to_string(),
                    core: core_edition_of_app2(app),
                });
            }
            let app = App2EEdition::from_application_identification(uri)?;
            let spec = app.name().split(' ').take(2).collect::<Vec<_>>().join(" ");
            let year = spec["ST 2067-21:".len()..].to_string();
            Some(ApplicationClaim {
                short: format!("App #2E {year}"),
                spec,
                core: core_edition_of_app2e(app),
            })
        })
        .collect()
}

/// The Applications the CPL lists whose ST 2067-2 edition its namespace
/// does not allow: each references an ST 2067-2 edition that cites another
/// ST 2067-3 edition (ST 2067-2:2013 → 2067-3:2013, 2016 → 2016, 2020 →
/// 2020) than the CPL's namespace. Reported as `ApplicationCplMismatch`, an
/// interpretation (a Warning); the CPL's edition is not changed by it.
/// Empty for a CPL outside IMF.
pub fn applications_outside_namespace(cpl: &CompositionPlaylist) -> Vec<ApplicationClaim> {
    let Some(allowed) = core_candidates(&cpl.namespace) else {
        return Vec::new();
    };
    application_claims(cpl)
        .into_iter()
        .filter(|c| !allowed.contains(&c.core))
        .collect()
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

/// The ST 2067-2 edition an Application #2 edition references: ST 2067-20
/// §3 lists ST 2067-2:2013 (2013 edition) and ST 2067-2:2016 (2016).
fn core_edition_of_app2(app: App2Edition) -> St2067_2Edition {
    match app {
        App2Edition::V2013 => St2067_2Edition::V2013,
        App2Edition::V2016 => St2067_2Edition::V2016,
    }
}

/// The ST 2067-2 edition Application #5 references: ST 2067-50:2018 §3
/// lists ST 2067-2:2016.
fn core_edition_of_app5(app: St2067_50Edition) -> St2067_2Edition {
    match app {
        St2067_50Edition::V2018 => St2067_2Edition::V2016,
    }
}

/// What in a CPL names an ST 2067-2 edition:
/// - the namespace of its `ApplicationIdentification` element (ST 2067-2
///   §6.1 defines it in its edition's Core Constraints namespace), else every
///   Core Constraints namespace it declares;
/// - every App #2E edition its `ApplicationIdentification` lists, by the
///   ST 2067-2 edition that edition references; likewise every Application
///   #2 edition.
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
        .filter_map(|uri| CoreSpecTarget::from_namespace_uri(uri).map(|t| t.edition()))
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
        .filter_map(St2067_50Edition::from_application_identification)
    {
        let e = core_edition_of_app5(app);
        out.push(Evidence::one(
            e,
            format!(
                "its ApplicationIdentification lists ST 2067-50:{}, which references \
                 ST 2067-2:{}",
                app.label(),
                e.label()
            ),
        ));
    }
    for app in app_ids
        .split_whitespace()
        .filter_map(App2Edition::from_application_identification)
    {
        let e = core_edition_of_app2(app);
        out.push(Evidence::one(
            e,
            format!(
                "its ApplicationIdentification lists ST 2067-20:{}, which references \
                 ST 2067-2:{}",
                app.label(),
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
        .and_then(|uri| CoreSpecTarget::from_namespace_uri(uri).map(|t| t.edition()))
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
        .filter_map(|uri| CoreSpecTarget::from_namespace_uri(uri).map(|t| t.edition()))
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
        let c = cpl_edition(&iab, &Pins::default());
        assert_eq!((c.edition, c.assumed), (St2067_3Edition::V2016, None));
        // A pinned ST 2067-201 edition pins the ST 2067-3 edition it cites
        // (2019: ST 2067-3:2016; 2021: :2020, against the 2016 core), as
        // following from that pin, never silently (C1-1).
        let c = cpl_edition(
            &iab,
            &Pins {
                iab: Some(St2067_201Edition::V2019),
                ..Default::default()
            },
        );
        assert_eq!((c.edition, c.assumed), (St2067_3Edition::V2016, None));
        let m = c.pinned.expect("pinned");
        assert!(
            m.starts_with(
                "ST 2067-3:2016 applied: follows from the ST 2067-201:2019 pin (iabSpec / --iab-spec)"
            ),
            "{m}"
        );
        let c = cpl_edition(
            &iab,
            &Pins {
                iab: Some(St2067_201Edition::V2021),
                ..Default::default()
            },
        );
        assert_eq!((c.edition, c.assumed), (St2067_3Edition::V2020, None));
        let m = c.pinned.expect("pinned");
        assert!(
            m.contains("Against the pin, this CPL points to ST 2067-3:2016"),
            "{m}"
        );
        // A CPL without IAB Virtual Tracks: the ST 2067-201 pin does not apply.
        let bare = with_namespace(CplNamespace::Smpte2067_3_2013);
        let c = cpl_edition(
            &bare,
            &Pins {
                iab: Some(St2067_201Edition::V2021),
                ..Default::default()
            },
        );
        assert_eq!((c.edition, c.pinned), (St2067_3Edition::V2013, None));

        let bare = with_namespace(CplNamespace::Smpte2067_3_2016);
        let c = cpl_edition(
            &bare,
            &Pins {
                core: Some(CorePin::spec(St2067_2Edition::V2016)),
                ..Default::default()
            },
        );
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
        let c = cpl_edition(&cpl, &Pins::default());
        assert_eq!((c.edition, c.assumed), (St2067_3Edition::V2020, None));
        // A pinned ST 2067-2 edition pins the ST 2067-3 edition it cites;
        // the document's evidence does not override the pin.
        let c = cpl_edition(
            &cpl,
            &Pins {
                core: Some(CorePin::spec(St2067_2Edition::V2016)),
                ..Default::default()
            },
        );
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
            let c = cpl_edition(
                &cpl,
                &Pins {
                    core: Some(CorePin::spec(core)),
                    ..Default::default()
                },
            );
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
        let c = cpl_iab_edition(&iab, &Pins::default());
        // Named only through the core edition's dated reference: announced
        // (A5-6) and not determined, so not evidence for other editions
        // (the core edition it comes from already is).
        assert_eq!((c.edition, c.determined), (St2067_201Edition::V2019, false));
        let ev = cpl_evidence(&iab, None);
        assert!(!ev.iter().any(|e| e.what.contains("ST 2067-201")), "{ev:?}");
        // The ST 2067-3 edition is the same: the core edition gives it.
        assert_eq!(
            cpl_edition(&iab, &Pins::default()).edition,
            St2067_3Edition::V2016
        );
        let why = c.assumed.expect("inferred from the core edition");
        assert!(
            why.starts_with(
                "Could not tell which ST 2067-201 edition this CPL follows, so it was checked \
                 against ST 2067-201:2019. Its core edition cites ST 2067-201:2019."
            ),
            "{why}"
        );
        // A pinned ST 2067-3 edition narrows it too (C1-6): 2016 is cited by
        // ST 2067-201:2019 only.
        let c = cpl_iab_edition(
            &iab,
            &Pins {
                cpl: Some(St2067_3Edition::V2016),
                ..Default::default()
            },
        );
        assert_eq!((c.edition, c.assumed), (St2067_201Edition::V2019, None));
        assert!(c
            .pinned
            .unwrap()
            .starts_with("ST 2067-201:2019 applied: follows from the ST 2067-3:2016 pin"));
        let c = cpl_iab_edition(
            &iab,
            &Pins {
                core: Some(CorePin::spec(St2067_2Edition::V2016)),
                ..Default::default()
            },
        );
        assert_eq!((c.edition, c.determined), (St2067_201Edition::V2019, true));
        assert_eq!((c.assumed, c.conflict), (None, None));
        let c = cpl_iab_edition(
            &iab,
            &Pins {
                core: Some(CorePin::spec(St2067_2Edition::V2020)),
                ..Default::default()
            },
        );
        assert_eq!(c.edition, St2067_201Edition::V2026);
        assert!(!c.determined);
        let why = c.assumed.expect("2021 and 2026 both cite ST 2067-2:2020");
        assert!(
            why.contains(
                "the pinned ST 2067-2:2020 (coreSpec / --core-spec) is cited only by \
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
        let c = cpl_iab_edition(
            &with_2026,
            &Pins {
                core: Some(CorePin::spec(St2067_2Edition::V2020)),
                ..Default::default()
            },
        );
        assert_eq!((c.edition, c.assumed), (St2067_201Edition::V2026, None));
        let m = c.pinned.expect("pinned");
        assert!(
            m.contains("The ST 2067-2:2020 pin leaves ST 2067-201:2021 and ST 2067-201:2026"),
            "{m}"
        );
        let c = cpl_iab_edition(
            &iab,
            &Pins {
                core: Some(CorePin::spec(St2067_2Edition::V2016)),
                iab: Some(St2067_201Edition::V2021),
                ..Default::default()
            },
        );
        assert_eq!(c.edition, St2067_201Edition::V2021);
    }

    #[test]
    fn st2067_3_2013_namespace_is_determined() {
        let c = cpl_edition(
            &with_namespace(CplNamespace::Smpte2067_3_2013),
            &Pins::default(),
        );
        assert_eq!(c.edition, St2067_3Edition::V2013);
        assert_eq!(c.assumed, None);
    }

    /// 2016 and 2020 share the namespace; nothing tells them apart.
    #[test]
    fn st2067_3_2016_namespace_assumes_2020_and_says_so() {
        let c = cpl_edition(
            &with_namespace(CplNamespace::Smpte2067_3_2016),
            &Pins::default(),
        );
        assert_eq!(c.edition, St2067_3Edition::V2020);
        let why = c.assumed.expect("announced");
        assert!(
            why.starts_with(
                "Could not tell which ST 2067-3 edition this CPL follows, so it was checked \
                 against ST 2067-3:2020. That is the newest; "
            ),
            "{why}"
        );
        assert!(
            why.contains("its namespace `http://www.smpte-ra.org/schemas/2067-3/2016` is used by ST 2067-3:2016 and ST 2067-3:2020"),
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
            let c = cpl_edition(&with_namespace(ns.clone()), &Pins::default());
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
        // ST 2067-2:2016 and :2020 reference ST 377-1:2011; 2020 references
        // ST 377-4:2012.
        for core in [St2067_2Edition::V2016, St2067_2Edition::V2020] {
            let (one, _) = mxf_editions("f", &[core], None, &[]);
            assert_eq!((one.edition, one.assumed), (St377_1Edition::V2011, None));
            assert!(one.determined);
        }
        let (one, four) = mxf_editions("f", &[St2067_2Edition::V2020], None, &[]);
        assert_eq!((one.edition, one.assumed), (St377_1Edition::V2011, None));
        assert_eq!((four.edition, four.assumed), (St377_4Edition::V2012, None));
        // ST 2067-2:2013 references ST 377-1:2011 with Amendments 1 and 2.
        let (one, _) = mxf_editions("f", &[St2067_2Edition::V2013], None, &[]);
        assert_eq!(
            (one.edition, one.assumed, one.determined),
            (St377_1Edition::V2011Am1Am2, None, true)
        );
        // 2013 and 2016 cite "ST 377-4:2011", read as ST 377-4:2012 (JP):
        // determined, no notice.
        for core in [St2067_2Edition::V2013, St2067_2Edition::V2016] {
            let (_, four) = mxf_editions("f", &[core], None, &[]);
            assert_eq!((four.edition, four.assumed), (St377_4Edition::V2012, None));
        }
        // IAB 2026 references ST 377-1:2019 / 377-4:2021; with ST 2067-2's
        // 377-1:2011 that conflicts: newest, announced.
        let (one, four) = mxf_editions(
            "f",
            &[St2067_2Edition::V2020],
            Some((Iab::V2026, true)),
            &[],
        );
        assert_eq!(one.edition, St377_1Edition::V2019);
        assert_eq!(
            one.assumed.as_deref(),
            Some(
                "ST 377-1:2019 applied to f: ST 2067-201:2026 cites it and ST 2067-2:2020 \
                 cites :2011; the newer is used."
            )
        );
        assert_eq!(four.edition, St377_4Edition::V2021);
        assert_eq!(
            four.assumed.as_deref(),
            Some(
                "ST 377-4:2021 applied to f: ST 2067-201:2026 cites it and ST 2067-2:2020 \
                 cites :2012; the newer is used."
            )
        );
        // IAB 2019 agrees with ST 2067-2:2020.
        let (one, four) = mxf_editions(
            "f",
            &[St2067_2Edition::V2020],
            Some((Iab::V2019, true)),
            &[],
        );
        assert_eq!((one.edition, one.assumed), (St377_1Edition::V2011, None));
        assert_eq!((four.edition, four.assumed), (St377_4Edition::V2012, None));
        // No determined ST 2067-2 edition: a 2013 CPL always determines
        // 2013, so it is 2016 or 2020, which cite ST 377-1:2011; every
        // edition cites (read as) ST 377-4:2012, so the file's editions are
        // still known.
        let (one, four) = mxf_editions("f", &[], None, &[]);
        assert_eq!((one.edition, one.determined), (St377_1Edition::V2011, true));
        assert_eq!(
            (four.edition, four.determined),
            (St377_4Edition::V2012, true)
        );
        // Referenced by CPLs of several ST 2067-2 editions: they all cite
        // (read as) ST 377-4:2012, but 2013 cites ST 377-1:2011 with its
        // amendments and 2016 and 2020 without: the amended text, announced.
        let all = [
            St2067_2Edition::V2013,
            St2067_2Edition::V2016,
            St2067_2Edition::V2020,
        ];
        let (one, four) = mxf_editions("f", &all, None, &[]);
        assert_eq!(one.edition, St377_1Edition::V2011Am1Am2);
        assert_eq!(
            one.assumed.as_deref(),
            Some(
                "ST 377-1:2011-Am1-Am2 applied to f: ST 2067-2:2013 cites it and \
                 ST 2067-2:2016 and ST 2067-2:2020 cite :2011; the newer is used."
            )
        );
        assert_eq!((four.edition, four.assumed), (St377_4Edition::V2012, None));
    }

    /// An assumed ST 2067-201 edition decides the ST 377 editions it cites,
    /// as a determined one does, with one notice naming them.
    #[test]
    fn assumed_iab_edition_applies_its_cited_mxf_editions() {
        use St2067_201Edition as Iab;
        let core = [St2067_2Edition::V2020];
        // Assumed :2026 cites ST 377-1:2019 and ST 377-4:2021: the same
        // editions as a determined :2026.
        let (one, four) = mxf_editions("f", &core, Some((Iab::V2026, false)), &[]);
        let (d1, d4) = mxf_editions("f", &core, Some((Iab::V2026, true)), &[]);
        assert_eq!((one.edition, four.edition), (d1.edition, d4.edition));
        assert_eq!(
            (one.edition, four.edition),
            (St377_1Edition::V2019, St377_4Edition::V2021)
        );
        assert!(!one.determined && !four.determined);
        // One notice for both, naming the editions and the assumption.
        let why = one.assumed.expect("announced");
        assert_eq!(four.assumed, None);
        assert!(
            why.starts_with(
                "ST 377-1:2019 and ST 377-4:2021 were applied to f because \
                 ST 2067-201:2026 is assumed for it"
            ),
            "{why}"
        );
        assert!(
            why.contains("checked against ST 377-1:2011 and ST 377-4:2012"),
            "{why}"
        );
        assert!(why.contains("iabSpec / --iab-spec"), "{why}");
        // Assumed :2021 changes only ST 377-1 (it cites ST 377-4:2012, as
        // ST 2067-2:2020 does).
        let (one, four) = mxf_editions("f", &core, Some((Iab::V2021, false)), &[]);
        assert_eq!(one.edition, St377_1Edition::V2019);
        let why = one.assumed.expect("announced");
        assert!(
            why.starts_with("ST 377-1:2019 was applied to f because ST 2067-201:2021"),
            "{why}"
        );
        assert_eq!((four.edition, four.assumed), (St377_4Edition::V2012, None));
        // Assumed :2019 cites what ST 2067-2 cites: nothing changes, no
        // notice.
        let (one, four) = mxf_editions(
            "f",
            &[St2067_2Edition::V2016],
            Some((Iab::V2019, false)),
            &[],
        );
        assert_eq!((one.edition, one.assumed), (St377_1Edition::V2011, None));
        assert_eq!((four.edition, four.assumed), (St377_4Edition::V2012, None));
        // No determined ST 2067-2 edition: an assumed :2026 still decides.
        let (one, four) = mxf_editions("f", &[], Some((Iab::V2026, false)), &[]);
        assert_eq!(
            (one.edition, four.edition),
            (St377_1Edition::V2019, St377_4Edition::V2021)
        );
    }

    /// ST 2067-202:2023, -203:2023 and -204:2026-05 cite ST 377-1:2019; with
    /// ST 2067-2's ST 377-1:2011 that disagrees: the newest, announced, as
    /// for a determined ST 2067-201:2026.
    #[test]
    fn plugin_track_files_follow_st377_1_2019() {
        for plugin in [MxfPlugin::Isxd, MxfPlugin::Sadm, MxfPlugin::Adm] {
            let (one, four) = mxf_editions("f", &[St2067_2Edition::V2020], None, &[plugin]);
            assert_eq!(one.edition, St377_1Edition::V2019, "{plugin:?}");
            let why = one.assumed.expect("announced");
            assert!(
                why.starts_with(&format!(
                    "ST 377-1:2019 applied to f: {} cites it and ST 2067-2:2020 cites :2011; \
                     the newer is used.",
                    plugin.label()
                )),
                "{why}"
            );
            // No plug-in cites ST 377-4.
            assert_eq!((four.edition, four.assumed), (St377_4Edition::V2012, None));
        }
        // ST 2067-204 cites ST 377-1 undated, read at its publication.
        let (one, _) = mxf_editions("f", &[], None, &[MxfPlugin::Adm]);
        assert!(one
            .assumed
            .unwrap()
            .contains("ST 2067-204:2026-05 cites ST 377-1 undated, read as ST 377-1:2019"));
        // With an assumed IAB edition that cites ST 377-1:2019 too, the
        // plug-in already set it: only ST 377-4 follows from the
        // assumption, and the ST 377-1 notice stays the plug-in's.
        let (one, four) = mxf_editions(
            "f",
            &[St2067_2Edition::V2020],
            Some((St2067_201Edition::V2026, false)),
            &[MxfPlugin::Isxd],
        );
        assert!(one.assumed.unwrap().contains("ST 2067-202:2023 cites it"));
        assert!(four
            .assumed
            .unwrap()
            .starts_with("ST 377-4:2021 was applied to f because ST 2067-201:2026"));
    }

    #[test]
    fn known_core_namespaces() {
        assert_eq!(
            CoreSpecTarget::from_namespace_uri(NS_2016).map(|t| t.edition()),
            Some(St2067_2Edition::V2016)
        );
        assert_eq!(
            CoreSpecTarget::from_namespace_uri("urn:x").map(|t| t.edition()),
            None
        );
    }
}
