//! Edition pins (coreSpec, cplSpec, iabSpec, app2eSpec) and the editions
//! they set, follow-on and per track file: review 2026-11, theme 11.
//!
//! Every pin is applied to its own spec and, through the dated references
//! between ST 2067-2, ST 2067-3 and ST 2067-201, to the others; every
//! edition a pin sets is announced (EditionPinned), and an application
//! profile pin replaces only the application profile, never the plug-ins.

use std::collections::HashMap;
use std::path::PathBuf;

use imferno_core::catalogue::imferno;
use imferno_core::package::ValidationOptions;
use imferno_core::package::{parse_binding_options, read_dir, Imferno, OptionScope};
use imferno_core::validation::{
    AppSpecTarget, CoreSpecTarget, CplSpecTarget, IabSpecTarget, ValidatorRegistry,
    ValidatorSelection,
};
use imferno_core::ValidationIssue;

const IAB_CPL: &str = "CPL_e0265fda-cb35-4e35-a4e4-4f44d82d2a52.xml";
const APP2E_2016: &str = "http://www.smpte-ra.org/schemas/2067-21/2016";
const APP2E_2020: &str = "http://www.smpte-ra.org/ns/2067-21/2020";
const CC_2016: &str = "http://www.smpte-ra.org/schemas/2067-2/2016";
const CC_2020: &str = "http://www.smpte-ra.org/ns/2067-2/2020";

fn dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-data")
        .join(name)
        .canonicalize()
        .expect("fixture dir")
}

/// The XML files of `name`, by absolute path (the MXF stay on disk).
fn files(name: &str) -> HashMap<String, String> {
    read_dir(dir(name)).expect("read fixture")
}

fn key(files: &HashMap<String, String>, file: &str) -> String {
    files
        .keys()
        .find(|k| k.ends_with(file))
        .unwrap_or_else(|| panic!("{file} in {:?}", files.keys()))
        .clone()
}

/// IAB/CompleteIMP with its CPL rewritten by `edit`.
fn iab_package(edit: impl Fn(String) -> String) -> Imferno {
    let mut f = files("IAB/CompleteIMP");
    let k = key(&f, IAB_CPL);
    let xml = edit(f.remove(&k).unwrap());
    f.insert(k, xml);
    Imferno::parse(f).expect("package parses")
}

/// The IAB CPL with no ApplicationIdentification and both the 2016 and the
/// 2020 Core Constraints namespaces declared: its ST 2067-2 edition is
/// undetermined (C1-1 scenario).
fn undetermined_core(xml: String) -> String {
    let start = xml.find("<cc:ApplicationIdentification").expect("AppId");
    let end = xml
        .find("</cc:ApplicationIdentification>")
        .expect("AppId end")
        + "</cc:ApplicationIdentification>".len();
    let xml = format!("{}{}", &xml[..start], &xml[end..]);
    xml.replacen(
        "<CompositionPlaylist ",
        &format!(r#"<CompositionPlaylist xmlns:cc20="{CC_2020}" "#),
        1,
    )
}

/// The IAB CPL with IABEssenceDescriptor QuantizationBits 16 (C2-5).
fn bad_quantization(xml: String) -> String {
    xml.replace("QuantizationBits>24<", "QuantizationBits>16<")
}

fn all(report: &imferno_core::ValidationReport) -> Vec<ValidationIssue> {
    report
        .critical
        .iter()
        .chain(&report.errors)
        .chain(&report.warnings)
        .chain(&report.info)
        .cloned()
        .collect()
}

fn run(pkg: &Imferno, options: ValidationOptions) -> Vec<ValidationIssue> {
    all(&pkg.validate(&ValidationOptions {
        skip_hashes: true,
        ..options
    }))
}

fn notices(
    issues: &[ValidationIssue],
    rule: &imferno_core::diagnostics::Rule<imferno::ImfernoEdition>,
) -> Vec<String> {
    issues
        .iter()
        .filter(|i| i.is(rule))
        .map(|i| i.full_text())
        .collect()
}

fn has(issues: &[ValidationIssue], rule: &str) -> bool {
    issues.iter().any(|i| i.rule.0 == rule)
}

// ── H3 (C2-5, C1-3): an application-profile pin keeps the plug-ins ───────────

/// Pinning the App #2E edition (or `none`) replaces the application-profile
/// validators only: the IAB plug-in, signalled by the IAB Sequences, still
/// runs, in the edition the CPL resolves to (ST 2067-201:2019 here).
#[test]
fn app_pin_keeps_the_iab_plugin() {
    let pkg = iab_package(bad_quantization);
    let auto = run(&pkg, ValidationOptions::default());
    assert!(
        has(&auto, "ST2067-201/QuantizationBitsInvalid"),
        "{auto:#?}"
    );
    for app in [
        vec![],
        vec![AppSpecTarget::St2067_21_2016],
        vec![AppSpecTarget::St2067_21_2020],
    ] {
        let issues = run(
            &pkg,
            ValidationOptions {
                app_specs: Some(app.clone()),
                ..Default::default()
            },
        );
        let q: Vec<_> = issues
            .iter()
            .filter(|i| i.rule.0 == "ST2067-201/QuantizationBitsInvalid")
            .collect();
        assert_eq!(q.len(), 1, "{app:?}: {issues:#?}");
        assert_eq!(q[0].code, "ST2067-201:2019:5.9/QuantizationBitsInvalid");
    }
    // application_identification_uris (Rust API): the same.
    let registry =
        imferno_core::validation::ConfigurableValidatorRegistry::new(ValidatorSelection {
            application_identification_uris: Some(vec![APP2E_2016.into()]),
            ..Default::default()
        });
    let cpl = pkg.composition_playlists.values().next().unwrap();
    let issues = imferno_core::validation::validate_cpl_with_registry(cpl, &registry);
    assert!(has(&issues, "ST2067-201/QuantizationBitsInvalid"));
    // An iabSpec pin is still honoured under an app pin.
    let issues = run(
        &pkg,
        ValidationOptions {
            app_specs: Some(vec![AppSpecTarget::St2067_21_2016]),
            iab_spec: Some(IabSpecTarget::St2067_201_2021),
            ..Default::default()
        },
    );
    assert!(issues
        .iter()
        .any(|i| i.code == "ST2067-201:2021:5.9/QuantizationBitsInvalid"));
}

/// The ISXD plug-in has no pin of its own; an app pin must not drop it.
#[test]
fn app_pin_keeps_the_isxd_plugin() {
    let xml = std::fs::read_to_string(dir("ISXD/CompleteIMP").join("CPL_ISXD_TEST_1.xml")).unwrap();
    let cpl = imferno_core::cpl::parse_cpl(&xml).unwrap();
    for selection in [
        ValidatorSelection {
            app_specs: Some(vec![]),
            ..Default::default()
        },
        ValidatorSelection {
            app_specs: Some(vec![AppSpecTarget::St2067_21_2020]),
            ..Default::default()
        },
        ValidatorSelection {
            application_identification_uris: Some(vec![APP2E_2016.into()]),
            ..Default::default()
        },
    ] {
        let ids: Vec<String> =
            imferno_core::validation::ConfigurableValidatorRegistry::new(selection.clone())
                .resolve_for_cpl(&cpl)
                .iter()
                .map(|v| v.spec_id().to_string())
                .collect();
        assert!(
            ids.iter().any(|id| id.contains("2067-202")),
            "{selection:?}: {ids:?}"
        );
    }
}

/// The JS bindings (NAPI, WASM) parse their options into the same
/// ValidationOptions as the CLI: `app2eSpec` keeps the plug-ins there too.
#[test]
fn bindings_app2e_spec_keeps_the_plugins() {
    let pkg = iab_package(bad_quantization);
    for app in ["none", "v2016", "v2020"] {
        let options = parse_binding_options(
            Some(&serde_json::json!({ "app2eSpec": app, "skipHashes": true })),
            OptionScope::Path,
        )
        .unwrap();
        let issues = all(&pkg.validate(&options));
        assert!(
            has(&issues, "ST2067-201/QuantizationBitsInvalid"),
            "{app}: {issues:#?}"
        );
    }
}

// ── H47 (C1-1): an iabSpec pin announces the ST 2067-3 edition it sets ───────

/// The ST 2067-3 edition that follows from an iabSpec pin is announced as
/// such: an EditionPinned naming the ST 2067-201 pin, never a silent switch.
#[test]
fn iab_pin_announces_the_st2067_3_edition_it_sets() {
    // Core undetermined: unpinned, ST 2067-3 is assumed 2020.
    let pkg = iab_package(undetermined_core);
    let auto = run(&pkg, ValidationOptions::default());
    assert!(
        notices(&auto, &imferno::EditionAssumed)
            .iter()
            .any(|m| m.starts_with("Could not tell which ST 2067-3 edition this CPL follows")),
        "{auto:#?}"
    );
    let pinned = run(
        &pkg,
        ValidationOptions {
            iab_spec: Some(IabSpecTarget::St2067_201_2019),
            ..Default::default()
        },
    );
    let p = notices(&pinned, &imferno::EditionPinned);
    let st3 = p
        .iter()
        .find(|m| m.starts_with("ST 2067-3:2016 applied"))
        .unwrap_or_else(|| panic!("ST 2067-3 notice: {p:#?}"));
    assert!(
        st3.contains("follows from the ST 2067-201:2019 pin (iabSpec / --iab-spec)"),
        "{st3}"
    );
    assert!(
        st3.contains("Without pins, this CPL gives ST 2067-3:2020"),
        "{st3}"
    );
    for i in pinned
        .iter()
        .filter(|i| i.spec == imferno_core::Spec::St2067_3)
    {
        assert_eq!(i.edition, "2016", "{}", i.code);
    }

    // Core determined 2016 (ST 2067-3:2016): pinning ST 2067-201:2021
    // (which cites ST 2067-3:2020) sets ST 2067-3:2020, announced with the
    // evidence it overrides, not as an assumption.
    let pkg = iab_package(|x| x);
    let pinned = run(
        &pkg,
        ValidationOptions {
            iab_spec: Some(IabSpecTarget::St2067_201_2021),
            ..Default::default()
        },
    );
    assert!(
        !notices(&pinned, &imferno::EditionAssumed)
            .iter()
            .any(|m| m.contains("ST 2067-3 edition")),
        "{pinned:#?}"
    );
    let p = notices(&pinned, &imferno::EditionPinned);
    let st3 = p
        .iter()
        .find(|m| m.starts_with("ST 2067-3:2020 applied"))
        .unwrap_or_else(|| panic!("ST 2067-3 notice: {p:#?}"));
    assert!(
        st3.contains("follows from the ST 2067-201:2021 pin (iabSpec / --iab-spec)"),
        "{st3}"
    );
    assert!(
        st3.contains("Against the pin, this CPL points to ST 2067-3:2016"),
        "{st3}"
    );
}

// ── M26 (C1-6): pins narrow the other specs in every direction ───────────────

/// iabSpec and cplSpec set the ST 2067-2 edition they cite (and cplSpec the
/// ST 2067-201 edition), announced; no CPL is checked against editions that
/// contradict each other's dated references.
#[test]
fn every_pin_sets_the_editions_it_cites() {
    let pkg = iab_package(undetermined_core);
    let editions = |issues: &[ValidationIssue], spec| -> Vec<String> {
        let mut v: Vec<String> = issues
            .iter()
            .filter(|i| i.spec == spec && i.location.cpl_id.is_some())
            .map(|i| i.edition.clone())
            .collect();
        v.sort();
        v.dedup();
        v
    };

    // iabSpec 2019 → ST 2067-2:2016 (ST 2067-201:2019 §3).
    let issues = run(
        &pkg,
        ValidationOptions {
            iab_spec: Some(IabSpecTarget::St2067_201_2019),
            ..Default::default()
        },
    );
    let p = notices(&issues, &imferno::EditionPinned);
    assert!(
        p.iter().any(|m| m.starts_with(
            "ST 2067-2:2016 applied: follows from the ST 2067-201:2019 pin (iabSpec / --iab-spec)"
        )),
        "{p:#?}"
    );
    assert!(
        !notices(&issues, &imferno::EditionAssumed)
            .iter()
            .any(|m| m.contains("ST 2067-2 edition this CPL")),
        "{issues:#?}"
    );
    let core = editions(&issues, imferno_core::Spec::St2067_2);
    assert!(core.iter().all(|e| e == "2016"), "{core:?}");

    // cplSpec 2016 → ST 2067-2:2016 and ST 2067-201:2019.
    let issues = run(
        &pkg,
        ValidationOptions {
            cpl_spec: Some(CplSpecTarget::St2067_3_2016),
            ..Default::default()
        },
    );
    let p = notices(&issues, &imferno::EditionPinned);
    assert!(
        p.iter().any(|m| m.starts_with(
            "ST 2067-2:2016 applied: follows from the ST 2067-3:2016 pin (cplSpec / --cpl-spec)"
        )),
        "{p:#?}"
    );
    assert!(
        p.iter().any(|m| m.starts_with(
            "ST 2067-201:2019 applied: follows from the ST 2067-3:2016 pin (cplSpec / --cpl-spec)"
        )),
        "{p:#?}"
    );
    let core = editions(&issues, imferno_core::Spec::St2067_2);
    assert!(core.iter().all(|e| e == "2016"), "{core:?}");

    // cplSpec 2020 → ST 2067-2:2020; ST 2067-201:2021 or :2026, assumed.
    let issues = run(
        &pkg,
        ValidationOptions {
            cpl_spec: Some(CplSpecTarget::St2067_3_2020),
            ..Default::default()
        },
    );
    assert!(
        notices(&issues, &imferno::EditionAssumed)
            .iter()
            .any(|m| m.contains(
                "the pinned ST 2067-3:2020 (cplSpec / --cpl-spec) is cited only by \
             ST 2067-201:2021 and ST 2067-201:2026"
            )),
        "{issues:#?}"
    );
}

/// Pins that disagree through their dated references: each is applied to
/// its own spec; for a spec two pins point to, the higher one (coreSpec,
/// then cplSpec, then iabSpec) wins and the EditionPinned says which pin
/// pointed elsewhere.
#[test]
fn disagreeing_pins_are_named() {
    let pkg = iab_package(|x| x);
    let issues = run(
        &pkg,
        ValidationOptions {
            core_spec: Some(CoreSpecTarget::St2067_2_2016),
            iab_spec: Some(IabSpecTarget::St2067_201_2021),
            ..Default::default()
        },
    );
    let p = notices(&issues, &imferno::EditionPinned);
    let st3 = p
        .iter()
        .find(|m| m.starts_with("ST 2067-3:2016 applied"))
        .unwrap_or_else(|| panic!("{p:#?}"));
    assert!(
        st3.contains(
            "The ST 2067-201:2021 pin (iabSpec / --iab-spec) points to ST 2067-3:2020 \
             instead; the ST 2067-2:2016 pin wins"
        ),
        "{st3}"
    );
    let iab = p
        .iter()
        .find(|m| m.starts_with("ST 2067-201:2021 applied"))
        .unwrap_or_else(|| panic!("{p:#?}"));
    assert!(
        iab.contains("pinned by the caller (iabSpec / --iab-spec)")
            && iab.contains(
                "The ST 2067-2:2016 pin (coreSpec / --core-spec) points to ST 2067-201:2019 \
                 instead; the ST 2067-201:2021 pin wins"
            ),
        "{iab}"
    );
}

// ── M1 (A5-6): an IAB edition inferred from the core edition is announced ────

/// ST 2067-201:2019 because only it cites the CPL's ST 2067-2:2016: the CPL
/// itself names no ST 2067-201 edition, so the inference is announced with
/// the pin to override it (an open interpretation question).
#[test]
fn iab_edition_inferred_from_the_core_is_announced() {
    let xml = std::fs::read_to_string(
        dir("IAB/CPL").join("IAB_CPL_valid_non_zero_essence_channelcount.xml"),
    )
    .unwrap();
    let cpl = imferno_core::cpl::parse_cpl(&xml).unwrap();
    let issues = imferno_core::validation::validate_cpl(&cpl);
    assert!(
        has(&issues, "ST2067-201/ChannelCountNotZero"),
        "{issues:#?}"
    );
    let a = notices(&issues, &imferno::EditionAssumed);
    let iab = a
        .iter()
        .find(|m| m.starts_with("Could not tell which ST 2067-201 edition this CPL follows"))
        .unwrap_or_else(|| panic!("{a:#?}"));
    assert!(iab.contains("checked against ST 2067-201:2019"), "{iab}");
    assert!(iab.contains("ST 2067-2:2016"), "{iab}");
    assert!(iab.contains("iabSpec / --iab-spec"), "{iab}");

    // Pinned, the inference is named as what the CPL gives without pins.
    let pkg = iab_package(|x| x);
    let issues = run(
        &pkg,
        ValidationOptions {
            iab_spec: Some(IabSpecTarget::St2067_201_2021),
            ..Default::default()
        },
    );
    assert!(!notices(&issues, &imferno::EditionAssumed)
        .iter()
        .any(|m| m.contains("ST 2067-201 edition this CPL")));
}

// ── M27 (C1-8), L9 (C1-9): track files follow their referencing CPLs ────────

/// IAB/CompleteIMP plus a second CPL (another Id, ST 2067-2:2020 by its
/// Core Constraints namespace and App #2E:2020 ApplicationIdentification,
/// and an ST 2067-201:2026-only item) referencing the same track files.
fn two_cpl_package() -> Imferno {
    let mut f = files("IAB/CompleteIMP");
    let k = key(&f, IAB_CPL);
    let xml = f[&k].clone();
    let second_id = "e0265fda-cb35-4e35-a4e4-4f44d82d2a99";
    let at = xml.rfind("</CompositionPlaylist>").unwrap();
    let second = format!(
        "{}<x:IABMaxObjectCount xmlns:x=\"urn:x\">1</x:IABMaxObjectCount>{}",
        &xml[..at],
        &xml[at..]
    )
    .replacen(
        "urn:uuid:e0265fda-cb35-4e35-a4e4-4f44d82d2a52",
        &format!("urn:uuid:{second_id}"),
        1,
    )
    .replace(CC_2016, CC_2020)
    .replace(APP2E_2016, APP2E_2020);
    let name = format!("CPL_{second_id}.xml");
    f.insert(k.replace(IAB_CPL, &name), second);
    let am = key(&f, "ASSETMAP.xml");
    let assetmap = f[&am].replacen(
        "<AssetList>",
        &format!(
            "<AssetList><Asset><Id>urn:uuid:{second_id}</Id><ChunkList><Chunk>\
             <Path>{name}</Path></Chunk></ChunkList></Asset>"
        ),
        1,
    );
    f.insert(am, assetmap);
    let pk = key(&f, "PKL_ea472ed7-fe1f-451d-b1fa-b2b9e7b7da98.xml");
    let pkl = f[&pk].replacen(
        "<AssetList>",
        &format!(
            "<AssetList><Asset><Id>urn:uuid:{second_id}</Id>\
             <Hash>AAAAAAAAAAAAAAAAAAAAAAAAAAA=</Hash><Size>1</Size><Type>text/xml</Type>\
             <HashAlgorithm Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\"/></Asset>"
        ),
        1,
    );
    f.insert(pk, pkl);
    let pkg = Imferno::parse(f).expect("package parses");
    assert_eq!(pkg.composition_playlists.len(), 2);
    pkg
}

/// A track file referenced by CPLs of different ST 2067-2 (and
/// ST 2067-201) editions is not silently checked against the package's or
/// the first CPL's edition: the disagreement is announced on the file.
#[test]
fn track_file_editions_follow_the_referencing_cpls() {
    let pkg = two_cpl_package();
    let issues = run(&pkg, ValidationOptions::default());
    let file_notices: Vec<&ValidationIssue> = issues
        .iter()
        .filter(|i| {
            i.is(&imferno::EditionAssumed)
                && i.location
                    .file
                    .as_deref()
                    .is_some_and(|f| f.extension().is_some_and(|e| e == "mxf"))
        })
        .collect();
    let core: Vec<_> = file_notices
        .iter()
        .filter(|i| {
            i.message
                .starts_with("Could not tell which ST 2067-2 edition this MXF file follows")
        })
        .collect();
    assert_eq!(core.len(), 3, "every track file: {file_notices:#?}");
    for n in &core {
        assert!(n.full_text().contains("is ST 2067-2:2016"), "{}", n.message);
        assert!(n.full_text().contains("is ST 2067-2:2020"), "{}", n.message);
    }
    let iab: Vec<_> = file_notices
        .iter()
        .filter(|i| {
            i.message
                .starts_with("Could not tell which ST 2067-201 edition this MXF file follows")
        })
        .collect();
    assert_eq!(iab.len(), 1, "the IAB file: {file_notices:#?}");
    assert!(
        iab[0].full_text().contains("ST 2067-201:2019"),
        "{}",
        iab[0].message
    );
    assert!(
        iab[0].full_text().contains("ST 2067-201:2026"),
        "{}",
        iab[0].message
    );
}

/// A cplSpec pin sets the ST 2067-2 edition of the CPL and so of the track
/// files it references, apart from the package's: announced on the file.
#[test]
fn track_files_follow_a_cpl_pin() {
    let pkg = iab_package(|x| x);
    let issues = run(
        &pkg,
        ValidationOptions {
            cpl_spec: Some(CplSpecTarget::St2067_3_2020),
            ..Default::default()
        },
    );
    let video: Vec<&ValidationIssue> = issues
        .iter()
        .filter(|i| {
            i.is(&imferno::EditionPinned)
                && i.location
                    .file
                    .as_ref()
                    .is_some_and(|f| f.to_string_lossy().contains("VIDEO_"))
        })
        .collect();
    assert_eq!(video.len(), 1, "{issues:#?}");
    let m = &video[0].full_text();
    assert!(
        m.starts_with("ST 2067-2:2020, ST 377-1:2011 and ST 377-4:2012 applied: follow from the ST 2067-3:2020 pin (cplSpec / --cpl-spec)"),
        "{m}"
    );
}

// ── L10 (C1-10): ST 429-9:2014 is cited by ST 2067-2:2016 and :2020 ──────────

/// ST 2067-2:2016 and :2020 cite ST 429-9:2014 (dated): their ST 429-9
/// findings carry no EditionAssumed.
#[test]
fn st429_9_edition_follows_the_package_edition() {
    let pkg = Imferno::parse(files("HT/IMP")).unwrap();
    let issues = run(
        &pkg,
        ValidationOptions {
            skip_disk_checks: true,
            ..Default::default()
        },
    );
    assert!(
        issues.iter().any(|i| i.spec == imferno_core::Spec::St429_9),
        "{issues:#?}"
    );
    assert!(
        !notices(&issues, &imferno::EditionAssumed)
            .iter()
            .any(|m| m.contains("ST 429-9 edition")),
        "{issues:#?}"
    );
}

// ── Review follow-up (PR #124) ───────────────────────────────────────────────

/// IAB/CompleteIMP with `edit` applied to the file ending in `file`.
fn edited(file: &str, edit: impl Fn(String) -> String) -> HashMap<String, String> {
    let mut f = files("IAB/CompleteIMP");
    let k = key(&f, file);
    let xml = edit(f.remove(&k).unwrap());
    f.insert(k, xml);
    f
}

/// The package-level notices: those without a file or CPL location.
fn package_notices(
    issues: &[ValidationIssue],
    rule: &imferno_core::diagnostics::Rule<imferno::ImfernoEdition>,
) -> Vec<String> {
    issues
        .iter()
        .filter(|i| i.is(rule) && i.location.file.is_none() && i.location.cpl_id.is_none())
        .map(|i| i.full_text())
        .collect()
}

/// A cplSpec pin sets the package's ST 2067-2 edition as it sets the CPLs':
/// PKL in the `2067-2/2016/PKL` namespace, CPL without Core Constraints
/// evidence, `--cpl-spec v2016` → the package is ST 2067-2:2016, pinned,
/// not assumed as 2020.
#[test]
fn package_edition_follows_a_cpl_pin() {
    let pkg = iab_package(undetermined_core);
    let issues = run(
        &pkg,
        ValidationOptions {
            skip_disk_checks: true,
            cpl_spec: Some(CplSpecTarget::St2067_3_2016),
            ..Default::default()
        },
    );
    assert!(
        !package_notices(&issues, &imferno::EditionAssumed)
            .iter()
            .any(|m| m.contains("ST 2067-2 edition the package follows")),
        "{issues:#?}"
    );
    let pinned = package_notices(&issues, &imferno::EditionPinned);
    assert!(
        pinned.iter().any(|m| m.starts_with(
            "ST 2067-2:2016 applied: follows from the ST 2067-3:2016 pin (cplSpec / --cpl-spec)"
        ) && m.contains("the package")),
        "{pinned:#?}"
    );
}

/// `--cpl-spec v2013` makes the package ST 2067-2:2013 too: its delivery
/// rules are not checked (DeliveryNotChecked), as for the CPLs.
#[test]
fn package_delivery_follows_a_cpl_2013_pin() {
    let pkg = iab_package(undetermined_core);
    let unpinned = run(
        &pkg,
        ValidationOptions {
            skip_disk_checks: true,
            ..Default::default()
        },
    );
    assert!(!has(&unpinned, "IMFERNO:Package/DeliveryNotChecked"));
    let issues = run(
        &pkg,
        ValidationOptions {
            skip_disk_checks: true,
            cpl_spec: Some(CplSpecTarget::St2067_3_2013),
            ..Default::default()
        },
    );
    assert!(
        notices(&issues, &imferno::DeliveryNotChecked).len() == 1,
        "{issues:#?}"
    );
    let pinned = package_notices(&issues, &imferno::EditionPinned);
    assert!(
        pinned.iter().any(|m| m.starts_with(
            "ST 2067-2:2013 applied: follows from the ST 2067-3:2013 pin (cplSpec / --cpl-spec)"
        )),
        "{pinned:#?}"
    );
}

/// No ST 2067-201 edition cites ST 2067-2:2013: under a coreSpec 2013 pin
/// the IAB notice says so, and does not name the CPL's own (overridden)
/// ST 2067-2:2016.
#[test]
fn iab_notice_under_a_core_2013_pin_is_truthful() {
    let pkg = iab_package(|x| x);
    let issues = run(
        &pkg,
        ValidationOptions {
            skip_disk_checks: true,
            core_spec: Some(CoreSpecTarget::St2067_2_2013),
            ..Default::default()
        },
    );
    let a = notices(&issues, &imferno::EditionAssumed);
    let iab = a
        .iter()
        .find(|m| m.starts_with("Could not tell which ST 2067-201 edition this CPL follows"))
        .unwrap_or_else(|| panic!("{a:#?}"));
    assert!(!iab.contains("ST 2067-2:2016"), "{iab}");
    assert!(
        iab.contains(
            "no ST 2067-201 edition cites the pinned ST 2067-2:2013 (coreSpec / --core-spec)"
        ),
        "{iab}"
    );
}

/// A track file whose referencing CPLs agree on an ST 2067-2 edition other
/// than the package's is checked against theirs, announced on the file.
#[test]
fn track_file_edition_other_than_the_package_is_announced() {
    // An ST 429-8 PKL makes the package ST 2067-2:2013; the CPL is 2016.
    let f = edited("PKL_ea472ed7-fe1f-451d-b1fa-b2b9e7b7da98.xml", |x| {
        x.replace(
            "http://www.smpte-ra.org/schemas/2067-2/2016/PKL",
            "http://www.smpte-ra.org/schemas/429-8/2007/PKL",
        )
    });
    let pkg = Imferno::parse(f).unwrap();
    let issues = run(&pkg, ValidationOptions::default());
    let video: Vec<&ValidationIssue> = issues
        .iter()
        .filter(|i| {
            i.is(&imferno::EditionAssumed)
                && i.location
                    .file
                    .as_ref()
                    .is_some_and(|f| f.to_string_lossy().contains("VIDEO_"))
        })
        .collect();
    assert_eq!(video.len(), 1, "{issues:#?}");
    let m = &video[0].full_text();
    assert!(
        m.starts_with(
            "This MXF file was checked against ST 2067-2:2016, the edition of the CPLs that use \
             it."
        ),
        "{m}"
    );
    assert!(m.contains("The package is ST 2067-2:2013"), "{m}");
}
