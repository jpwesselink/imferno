//! The same package gives the same report every time: the same findings in
//! the same order, in every output form (JSON, SARIF, text), however the
//! file map handed to the validator happens to be ordered.
//!
//! Each package is validated several times in one process. Every file map
//! is a new `HashMap`, which iterates in a different order each time, and
//! is built from the file list in a different order on top of that, so
//! anything that depended on the order of the map, or of a map built from
//! it, shows up as a difference between two runs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use imferno_core::diagnostics::to_sarif;
use imferno_core::package::{
    format_validation_result, read_dir, validate_package, FormatOptions, ValidationOptions,
    ValidationResult,
};
use imferno_core::ValidationIssue;

const RUNS: usize = 6;

fn test_data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-data")
        .join(name)
}

/// The file map of `dir`, its entries inserted in an order that differs
/// with `run`.
fn shuffled_files(dir: &Path, run: usize) -> HashMap<String, String> {
    let mut entries: Vec<(String, String)> =
        read_dir(dir).expect("read package").into_iter().collect();
    entries.sort();
    if !entries.is_empty() {
        let n = entries.len();
        entries.rotate_left(run % n);
    }
    if run % 2 == 1 {
        entries.reverse();
    }
    entries.into_iter().collect()
}

/// Every output form of one validation, the timestamp left out.
fn render(result: &mut ValidationResult) -> [String; 3] {
    result.validation.timestamp.clear();
    [
        serde_json::to_string_pretty(&*result).expect("JSON"),
        serde_json::to_string_pretty(&to_sarif(&result.validation)).expect("SARIF"),
        format_validation_result(result, &FormatOptions::default()),
    ]
}

fn assert_same_every_run(dir: &Path, options: &ValidationOptions) {
    let first = render(&mut validate_package(shuffled_files(dir, 0), options));
    for run in 1..RUNS {
        let next = render(&mut validate_package(shuffled_files(dir, run), options));
        for (form, (a, b)) in ["JSON", "SARIF", "text"]
            .iter()
            .zip(first.iter().zip(&next))
        {
            if a != b {
                let line = a
                    .lines()
                    .zip(b.lines())
                    .position(|(x, y)| x != y)
                    .unwrap_or(0);
                panic!(
                    "{}: the {form} report of run {run} differs from run 0, from line {}:\n{}\n---\n{}",
                    dir.display(),
                    line + 1,
                    a.lines().skip(line).take(6).collect::<Vec<_>>().join("\n"),
                    b.lines().skip(line).take(6).collect::<Vec<_>>().join("\n"),
                );
            }
        }
    }
}

/// Packages with several CPLs, Packing Lists and findings in many files:
/// the ones whose report order used to change from run to run.
#[test]
fn same_report_every_run() {
    for name in [
        "Application5/MultiAppIMP",
        "Plugfest_2015",
        "MissingFilesAndAssetMapEntries",
        "MERIDIAN_161006",
    ] {
        let dir = test_data(name);
        assert_same_every_run(&dir, &ValidationOptions::default());
        let unaggregated = ValidationOptions {
            aggregate_repeats: false,
            ..ValidationOptions::default()
        };
        assert_same_every_run(&dir, &unaggregated);
    }
}

/// The findings of each severity are in report order (see
/// `ValidationReport::sort_findings`): by file, the package as a whole
/// first, then by line and column, then by byte offset.
#[test]
fn findings_in_report_order() {
    fn place(i: &ValidationIssue) -> (Option<&Path>, Option<usize>, Option<usize>, Option<u64>) {
        let l = &i.location;
        (l.file.as_deref(), l.line, l.column, l.offset)
    }
    for name in ["Application5/MultiAppIMP", "Plugfest_2015"] {
        let options = ValidationOptions {
            aggregate_repeats: false,
            ..ValidationOptions::default()
        };
        let result = validate_package(read_dir(test_data(name)).expect("read package"), &options);
        let v = &result.validation;
        assert!(v.total_issues() > 1, "{name}: too few findings to test");
        for bucket in [&v.critical, &v.errors, &v.warnings, &v.info] {
            for pair in bucket.windows(2) {
                assert!(
                    place(&pair[0]) <= place(&pair[1]),
                    "{name}: {} at {:?} is listed before {} at {:?}",
                    pair[0].code,
                    place(&pair[0]),
                    pair[1].code,
                    place(&pair[1]),
                );
            }
        }
    }
}
