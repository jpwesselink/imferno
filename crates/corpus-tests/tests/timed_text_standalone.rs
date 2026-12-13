//! A timed text document validated on its own gets the findings its Timed
//! Text Track File gets for it, with the same rule codes: the document of a
//! builder Track File, checked both ways.

use std::collections::BTreeMap;

use imferno_builder::{App, App2E, Imp, TrackFile};
use imferno_core::mxf::ttml_standalone::{ImscProfile, ImscVersion};
use imferno_core::package::{read_dir, validate_timed_text, Imferno, ValidationOptions};
use imferno_core::{ValidationIssue, ValidationReport};

fn all(report: &ValidationReport) -> Vec<&ValidationIssue> {
    report
        .critical
        .iter()
        .chain(&report.errors)
        .chain(&report.warnings)
        .chain(&report.info)
        .collect()
}

/// The ST 2067-2 rules on the document that need nothing of the Track
/// File: a document on its own gets them too.
const DOCUMENT_RULES: &[&str] = &[
    "XmlDocumentNotUtf8",
    "TimedTextImscProhibitedParameter",
    "TimedTextImscParameterMissing",
];

/// The findings a document on its own has and its Track File does not:
/// what was not checked.
const STANDALONE_ONLY: &[&str] = &[
    "PackageChecksNotRun",
    "TimedTextImageNotRead",
    "TimedTextImageMissing",
    "TimedTextDocumentNotChecked",
];

fn counts<'a>(issues: impl Iterator<Item = &'a ValidationIssue>) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for i in issues {
        *m.entry(i.code.clone()).or_insert(0) += 1;
    }
    m
}

/// App #2E 2020 (ST 2067-2:2020, which cites IMSC 1.1).
#[test]
fn standalone_findings_equal_the_track_file_findings() {
    compare(App::App2E(App2E::V2020), ImscVersion::V1_1, "ST2067-2:2020");
}

/// App #2E 2016 (ST 2067-2:2016, which cites IMSC 1.0).
#[test]
fn standalone_findings_equal_the_track_file_findings_imsc_1_0() {
    compare(App::App2E(App2E::V2016), ImscVersion::V1_0, "ST2067-2:2016");
}

/// The document of a builder Track File of `app`, validated in its package
/// and on its own as IMSC `version`: the same findings. `core` is the
/// ST 2067-2 edition the findings name.
fn compare(app: App, version: ImscVersion, core: &str) {
    let builder = TrackFile::timed_text().seed(7).for_app(app).frames(48);
    // The builder's default document, with what IMSC and ST 2067-2 report:
    // a px length without tts:extent on tt, a parameter IMSC prohibits, a
    // paragraph without a line height.
    let doc = builder
        .default_document()
        .replacen(
            "ttp:timeBase=\"media\"",
            "ttp:timeBase=\"media\" ttp:clockMode=\"local\"",
            1,
        )
        .replacen(" tts:lineHeight=\"125%\"", " tts:fontSize=\"20px\"", 1);
    let tf = builder.document(doc.clone()).build();
    let file_name = tf.file_name.clone();
    let imp = Imp::new(app)
        .seed(7)
        .add_track_file(TrackFile::picture_j2k(app).seed(7).frames(48).build())
        .add_track_file(tf);
    let tmp = tempfile::tempdir().unwrap();
    imp.write_to_dir(tmp.path()).unwrap();
    let report = Imferno::parse(read_dir(tmp.path()).unwrap())
        .unwrap()
        .validate(&ValidationOptions::default());
    let in_mxf: Vec<&ValidationIssue> = all(&report)
        .into_iter()
        .filter(|i| {
            i.location
                .file
                .as_ref()
                .is_some_and(|f| f.ends_with(&file_name))
        })
        .filter(|i| {
            i.code.starts_with("IMSC1:")
                || DOCUMENT_RULES
                    .iter()
                    .any(|r| i.code.ends_with(&format!("/{r}")))
        })
        .collect();

    // The descriptor names the IMSC 1 Text Profile; the ST 2067-2 edition
    // of the app cites `version`.
    let options = ValidationOptions {
        imsc: Some(version),
        imsc_profile: Some(ImscProfile::Text),
        ..Default::default()
    };
    let alone = validate_timed_text(Some("subtitles.ttml"), &doc, None, &options);
    let standalone: Vec<&ValidationIssue> = all(&alone.validation)
        .into_iter()
        .filter(|i| {
            !STANDALONE_ONLY
                .iter()
                .any(|r| i.code.ends_with(&format!("/{r}")))
        })
        .collect();

    let a = counts(in_mxf.iter().copied());
    let b = counts(standalone.iter().copied());
    assert!(
        a.keys().any(|c| c.starts_with(core)) && a.keys().any(|c| c.starts_with("IMSC1")),
        "the document should have findings of both: {a:?}"
    );
    assert_eq!(a, b);
    // Severities agree too.
    for i in &in_mxf {
        let j = standalone.iter().find(|j| j.code == i.code).unwrap();
        assert_eq!(i.severity, j.severity, "{}", i.code);
    }
    // The document signals only IMSC 1.0 (ttp:profile): read alone without
    // --imsc it is checked as IMSC 1.1 (whose profiles include those of
    // 1.0), says so in a notice, and that --imsc 1.0 checks it as 1.0. The
    // comparison above gives the version, so it holds for the 2016 case.
    let auto = validate_timed_text(None, &doc, None, &ValidationOptions::default());
    let tt = auto.timed_text.as_ref().unwrap();
    assert_eq!(tt.imsc.as_deref(), Some("1.1"));
    assert_eq!(tt.profile.as_deref(), Some("text"));
    assert!(tt.imsc_detail.contains("--imsc 1.0"), "{}", tt.imsc_detail);
    let notice = all(&auto.validation)
        .into_iter()
        .find(|i| i.code.ends_with("/TimedTextImscVersionAssumed"))
        .expect("the notice that it was checked as IMSC 1.1");
    assert_eq!(notice.severity, imferno_core::Severity::Info);
    assert!(all(&auto.validation)
        .iter()
        .all(|i| !i.code.starts_with("IMSC1:1.0:")));
    // Under IMSC 1.1 without the profile given, the 1.0 designator names
    // the Text Profile.
    let as_1_1 = ValidationOptions {
        imsc: Some(ImscVersion::V1_1),
        ..Default::default()
    };
    let tt = validate_timed_text(None, &doc, None, &as_1_1)
        .timed_text
        .unwrap();
    assert_eq!(tt.profile.as_deref(), Some("text"));
}
