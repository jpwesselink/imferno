//! The packages of every builder recipe (`corpus/recipes`, the cases
//! `cargo xtask build-case --all` writes), validated from disk and through
//! random access to their files (as the browser validates a dropped
//! folder): the two reports are the same, finding for finding, and the
//! MXF checks read only part of each MXF file. A version file is validated
//! with its original version, the files of both read through random
//! access.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use corpus_tests::random_access::{package_files, validate_random_access, validate_with_files};
use imferno_builder::{Imp, Recipe};
use imferno_core::package::{read_dir, Imferno, ValidationOptions};
use imferno_core::ValidationReport;

fn recipes() -> Vec<(String, Recipe)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/recipes");
    let mut paths = Vec::new();
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).expect("corpus/recipes").flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "toml") {
                paths.push(p);
            }
        }
    }
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            let text = std::fs::read_to_string(&p).expect("read recipe");
            let recipe = Recipe::from_toml(&text).expect("recipe parses");
            let name = recipe.case_name().expect("case name");
            (name, recipe)
        })
        .collect()
}

/// Every finding, as JSON with sorted keys, sorted: the order of findings
/// across Packing Lists (and of context items) follows hash map order,
/// which differs between two runs.
fn findings(report: &ValidationReport) -> Vec<String> {
    let mut v: Vec<String> = [
        &report.critical,
        &report.errors,
        &report.warnings,
        &report.info,
        &report.suppressed,
    ]
    .iter()
    .flat_map(|l| l.iter())
    .map(|i| {
        serde_json::to_value(i)
            .expect("issue serialises")
            .to_string()
    })
    .collect();
    v.sort();
    v
}

/// The package in `dir` validated from disk and through random access to
/// the files under `files` (`dir`, or the folder that holds it and the
/// packages of `options.dependencies`).
fn compare(
    name: &str,
    dir: &Path,
    files: &Path,
    options: &ValidationOptions,
) -> Result<(), String> {
    let dir = dir.canonicalize().expect("canonical dir");
    let native = Imferno::parse(read_dir(&dir).expect("read package"))
        .map(|p| p.validate(options))
        .ok();
    let files = package_files(&files.canonicalize().expect("canonical dir"));
    let (random, stats) = validate_with_files(&dir, files, options);
    let (Some(native), Some(random)) = (native, random) else {
        return Err(format!("{name}: does not parse"));
    };
    let a = findings(&native);
    let b = findings(&random);
    if a != b || native.is_fully_validated != random.is_fully_validated {
        let only = |x: &[String], y: &[String]| -> Vec<String> {
            x.iter().filter(|i| !y.contains(i)).cloned().collect()
        };
        return Err(format!(
            "{name}: from disk only {:#?}\nrandom access only {:#?}",
            only(&a, &b),
            only(&b, &a)
        ));
    }
    if options.skip_hashes {
        // Nothing hashed, no read limit reached.
        for (path, s) in &stats {
            if s.limited || s.streamed > 0 {
                return Err(format!("{name}: {} read {s:?}", path.display()));
            }
        }
    }
    Ok(())
}

fn run(options: &ValidationOptions) {
    let mut failures = Vec::new();
    let recipes = recipes();
    assert!(recipes.len() > 100, "corpus/recipes has the builder cases");
    for (name, recipe) in recipes {
        let imp = Imp::from_recipe(&recipe).unwrap_or_else(|e| panic!("{name}: {e}"));
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir: PathBuf = tmp.path().join(&name);
        imp.write_to_dir(&dir).expect("write package");
        // A version file, validated with its original.
        let (package, options) = if recipe.supplemental.is_some() {
            let original = dir.join(imferno_builder::imp::ORIGINAL_DIR);
            let original = Imferno::parse(read_dir(&original).expect("read package"))
                .expect("the original parses");
            (
                dir.join(imferno_builder::imp::SUPPLEMENTAL_DIR),
                ValidationOptions {
                    dependencies: vec![Arc::new(original)],
                    ..options.clone()
                },
            )
        } else {
            (dir.clone(), options.clone())
        };
        if let Err(e) = compare(&name, &package, &dir, &options) {
            failures.push(e);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn random_access_gives_the_findings_of_disk() {
    run(&ValidationOptions::default());
}

#[test]
fn random_access_without_hashes_reads_part_of_the_files() {
    run(&ValidationOptions {
        skip_hashes: true,
        ..Default::default()
    });
}

/// A real package with large Track Files (`test-data/IAB/CompleteIMP`, run
/// where its MXF files are present): through random access the MXF checks
/// read their partitions, header metadata and index tables, a small part
/// of each file, and give the findings of disk, less those of the scans
/// of the essence item by item, which the `EssenceChecksNotRun` notice
/// names, and of the IA frames after the first, which the
/// `IabFramesNotChecked` notice names.
#[test]
fn large_track_files_are_read_in_part() {
    let dir = corpus_tests::corpus_dir().join("IAB/CompleteIMP");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mxf: BTreeMap<PathBuf, u64> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "mxf"))
        .map(|p| {
            let len = std::fs::metadata(&p).map_or(0, |m| m.len());
            (p.canonicalize().unwrap(), len)
        })
        .collect();
    if mxf.len() < 3 {
        return;
    }
    let options = ValidationOptions {
        skip_hashes: true,
        ..Default::default()
    };
    let dir = dir.canonicalize().unwrap();
    let native = Imferno::parse(read_dir(&dir).unwrap())
        .unwrap()
        .validate(&options);
    let start = std::time::Instant::now();
    let (report, stats) = validate_random_access(&dir, &options);
    let elapsed = start.elapsed();
    let report = report.expect("parses");
    let total: u64 = mxf.values().sum();
    let read: u64 = stats
        .iter()
        .filter(|(p, _)| mxf.contains_key(p))
        .map(|(_, s)| s.bytes)
        .sum();
    println!("read {read} of {total} bytes of MXF in {elapsed:?}");
    for (path, s) in &stats {
        if let Some(len) = mxf.get(path) {
            println!("  {}: {s:?} of {len}", path.display());
            assert!(!s.limited && s.bytes < *len / 4, "{}", path.display());
        }
    }
    let a = findings(&native);
    let b = findings(&report);
    let only_random: Vec<&String> = b.iter().filter(|i| !a.contains(i)).collect();
    assert!(
        only_random
            .iter()
            .all(|i| i.contains("EssenceChecksNotRun") || i.contains("IabFramesNotChecked")),
        "{only_random:#?}"
    );
    let only_disk: Vec<&String> = a.iter().filter(|i| !b.contains(i)).collect();
    println!("only from disk: {only_disk:#?}");
}

/// A Track File larger than the browser scans item by item: its bytes,
/// then zeros up to `len`.
struct Padded {
    bytes: Vec<u8>,
    len: u64,
}

impl imferno_core::storage::package_files::RandomAccessFile for Padded {
    fn len(&self) -> u64 {
        self.len
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = (buf.len() as u64).min(self.len.saturating_sub(offset)) as usize;
        for (i, b) in buf[..n].iter_mut().enumerate() {
            *b = self.bytes.get(offset as usize + i).copied().unwrap_or(0);
        }
        Ok(n)
    }
}

/// Over 64 MiB, a Track File read by random access is not scanned item by
/// item, and the report says so.
#[test]
fn large_track_file_essence_scans_are_reported_not_run() {
    let (name, recipe) = recipes()
        .into_iter()
        .find(|(n, _)| n.starts_with("presets/app2e2016-rgb"))
        .expect("a preset");
    let imp = Imp::from_recipe(&recipe).unwrap_or_else(|e| panic!("{name}: {e}"));
    let tmp = tempfile::tempdir().expect("tempdir");
    imp.write_to_dir(tmp.path().join(&name)).expect("write");
    let dir = tmp.path().join(&name).canonicalize().unwrap();
    let mut files = corpus_tests::random_access::package_files(&dir);
    let mxf = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "mxf"))
        .expect("an MXF file");
    files.insert(
        mxf.clone(),
        Box::new(Padded {
            bytes: std::fs::read(&mxf).unwrap(),
            len: 80 * 1024 * 1024,
        }),
    );
    let options = ValidationOptions {
        skip_hashes: true,
        ..Default::default()
    };
    let (report, _) = corpus_tests::random_access::validate_with_files(&dir, files, &options);
    let report = report.expect("parses");
    let notices: Vec<_> = report
        .info
        .iter()
        .filter(|i| i.code == "IMFERNO:Mxf/EssenceChecksNotRun")
        .collect();
    assert_eq!(notices.len(), 1, "{:#?}", findings(&report));
    assert!(!report.is_fully_validated);
}

/// Over 64 MiB, the browser reads only the first frame of an Image Track
/// File, and the CodestreamNotChecked notice names the frames it did not
/// read; on disk every frame is read and there is no notice.
#[test]
fn large_image_track_files_have_their_first_frame_read() {
    let (name, recipe) = recipes()
        .into_iter()
        .find(|(n, _)| n.starts_with("presets/app2e2020-base"))
        .expect("a preset");
    let imp = Imp::from_recipe(&recipe).unwrap_or_else(|e| panic!("{name}: {e}"));
    let tmp = tempfile::tempdir().expect("tempdir");
    imp.write_to_dir(tmp.path().join(&name)).expect("write");
    let dir = tmp.path().join(&name).canonicalize().unwrap();
    let options = ValidationOptions {
        skip_hashes: true,
        ..Default::default()
    };
    let notice = "IMFERNO:Mxf/CodestreamNotChecked";
    let native = Imferno::parse(read_dir(&dir).unwrap())
        .unwrap()
        .validate(&options);
    assert!(native.info.iter().all(|i| i.code != notice));
    let mut files = corpus_tests::random_access::package_files(&dir);
    for mxf in std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "mxf"))
    {
        files.insert(
            mxf.clone(),
            Box::new(Padded {
                bytes: std::fs::read(&mxf).unwrap(),
                len: 80 * 1024 * 1024,
            }),
        );
    }
    let (report, _) = corpus_tests::random_access::validate_with_files(&dir, files, &options);
    let report = report.expect("parses");
    let notices: Vec<_> = report.info.iter().filter(|i| i.code == notice).collect();
    assert_eq!(notices.len(), 1, "{:#?}", findings(&report));
    let detail = notices[0].detail.as_deref().unwrap_or_default();
    assert!(
        detail.contains(
            "the frames after the first 1 were not read: the browser reads only the first frame"
        ),
        "{detail}"
    );
    assert!(!report.is_fully_validated);
}

/// A file read past its read limits gives no findings from the incomplete
/// read (a Critical PartitionPackParseFailed, an Error RandomIndexPackMissing,
/// ...): only the `EssenceChecksNotRun` notice, and the report is not fully
/// validated.
#[test]
fn a_file_past_its_read_limits_gives_only_the_notice() {
    use imferno_core::storage::package_files::ReadLimits;
    let options = ValidationOptions::default();
    let limits = ReadLimits {
        bytes: 64 * 1024 * 1024,
        reads: 6,
    };
    // By code and place: a file read within its limits but only in part
    // (the first frame) words the same finding for what it read.
    let severe = |r: &ValidationReport| -> Vec<String> {
        let mut v: Vec<String> = r
            .critical
            .iter()
            .chain(&r.errors)
            .map(|i| {
                format!(
                    "{} {}",
                    i.code,
                    serde_json::to_value(&i.location).expect("location serialises")
                )
            })
            .collect();
        v.sort();
        v
    };
    let mut failures = Vec::new();
    let mut clean_checked = 0;
    for (name, recipe) in recipes() {
        let imp = Imp::from_recipe(&recipe).unwrap_or_else(|e| panic!("{name}: {e}"));
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = tmp.path().join(&name);
        imp.write_to_dir(&dir).expect("write package");
        let dir = dir.canonicalize().unwrap();
        let Ok(native) = Imferno::parse(read_dir(&dir).unwrap()).map(|p| p.validate(&options))
        else {
            continue;
        };
        let files = corpus_tests::random_access::package_files_limited(&dir, limits);
        let (report, stats) =
            corpus_tests::random_access::validate_with_files(&dir, files, &options);
        let report = report.expect("parses");
        let limited: Vec<&PathBuf> = stats
            .iter()
            .filter(|(_, s)| s.limited)
            .map(|(p, _)| p)
            .collect();
        if limited.is_empty() {
            continue;
        }
        // Nothing Critical or Error that disk does not give.
        let on_disk = severe(&native);
        let extra: Vec<String> = severe(&report)
            .into_iter()
            .filter(|i| !on_disk.contains(i))
            .collect();
        if !extra.is_empty() {
            failures.push(format!("{name}: {extra:#?}"));
        }
        let notices = report
            .info
            .iter()
            .filter(|i| i.code == "IMFERNO:Mxf/EssenceChecksNotRun")
            .count();
        if notices < limited.len() || report.is_fully_validated {
            failures.push(format!(
                "{name}: {notices} notices for {} limited files, fully validated {}",
                limited.len(),
                report.is_fully_validated
            ));
        }
        if on_disk.is_empty() {
            clean_checked += 1;
            if !severe(&report).is_empty() {
                failures.push(format!("{name}: {:#?}", severe(&report)));
            }
        }
    }
    assert!(
        clean_checked > 0,
        "a clean package was read past its limits"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// Audio Track Files of the package read past their read limits are not
/// compared through the CPL's copies of their descriptors (ST 2067-2
/// §6.2.1), a comparison for Track Files outside the package: the
/// `EssenceChecksNotRun` notice says they were not checked.
#[test]
fn audio_past_its_read_limits_is_not_compared_through_the_cpl() {
    use imferno_core::storage::package_files::ReadLimits;
    let recipe = imferno_builder::rule_cases::RULE_MUTATIONS
        .iter()
        .find(|m| {
            m.code.starts_with("ST2067-2:2020:") && m.code.ends_with("/AudioEssenceNotHomogeneous")
        })
        .expect("rule case")
        .recipe()
        .expect("recipe");
    let imp = Imp::from_recipe(&recipe).expect("builds");
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("audio");
    imp.write_to_dir(&dir).expect("write package");
    let dir = dir.canonicalize().unwrap();
    let options = ValidationOptions::default();
    let not_homogeneous = |r: &ValidationReport| -> Vec<String> {
        r.errors
            .iter()
            .filter(|i| i.code.ends_with("/AudioEssenceNotHomogeneous"))
            .map(|i| i.full_text())
            .collect()
    };
    // Read in full, the Track Files differ.
    let (full, _) = validate_random_access(&dir, &options);
    assert_eq!(not_homogeneous(&full.expect("parses")).len(), 1);
    // Every file past its limits at once: nothing is compared, and the
    // CPL's copies are not taken for Track Files outside the package.
    let limits = ReadLimits { bytes: 1, reads: 1 };
    let files = corpus_tests::random_access::package_files_limited(&dir, limits);
    let (report, stats) = corpus_tests::random_access::validate_with_files(&dir, files, &options);
    let report = report.expect("parses");
    assert!(stats
        .iter()
        .any(|(p, s)| s.limited && p.to_string_lossy().contains("audio")));
    assert!(
        not_homogeneous(&report).is_empty(),
        "{:#?}",
        not_homogeneous(&report)
    );
    assert!(report
        .info
        .iter()
        .any(|i| i.code == "IMFERNO:Mxf/EssenceChecksNotRun"));
}
