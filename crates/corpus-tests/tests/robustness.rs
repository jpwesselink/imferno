//! Hostile packages (`imferno_builder::hostile`): each is validated in a
//! child process, so a stack overflow, an abort or a runaway allocation
//! fails only its case. For every case: no panic or crash, done within the
//! time limit, peak memory under the limit, and a report with an Error or
//! a notice that not everything was validated (or a refusal to read the
//! package) — never a clean pass — among them a finding [`EXPECTED`] names
//! for that case. The valid stress cases pass cleanly.
//!
//! Heavy cases (large files, long debug-build runs) and the cases of known
//! bugs ([`KNOWN_BUGS`]) are `#[ignore]`d tests, run by the nightly job.
//!
//! The light cases run a second time through random access to the package
//! files (as the browser reads a dropped folder), under the same limits.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use imferno_builder::hostile::{HostileCase, CASES};
use imferno_core::package::{read_dir, Imferno, ValidationOptions};

/// CPU time limit (user and system) of a light case: CPU time, not wall
/// time, so a busy machine running other tests does not fail a case.
const TIME_LIMIT: Duration = Duration::from_secs(5);
/// CPU time limit of a heavy case.
const HEAVY_TIME_LIMIT: Duration = Duration::from_secs(120);
/// A debug build runs about ten times slower than a release build, and the
/// CI runners about twice as slow again as a developer machine, so a debug
/// build gives each case this many times its limit. The nightly robustness
/// workflow runs the light cases in release under the plain limit.
const DEBUG_TIME_FACTOR: u32 = 4;
/// A case still running after this many times its CPU time limit of wall
/// time is killed.
const WALL_FACTOR: u32 = 6;
/// Peak resident memory limit of the child process.
const MEMORY_LIMIT: u64 = 1 << 30;
const HEAVY_MEMORY_LIMIT: u64 = 4 << 30;

/// Cases that crash, hang or pass cleanly today, and why; not run on every
/// test run (see `hostile_known_bugs`).
const KNOWN_BUGS: &[(&str, &str)] = &[
    (
        "mxf-rip-length-lies",
        "a Random Index Pack whose overall length is wrong is not reported: the partitions are found back from the footer instead",
    ),
    (
        "mxf-local-set-lies",
        "a header set whose local item lengths run past its end, and a Primer Pack claiming 2^32-1 entries, are read without a finding",
    ),
    (
        "cpl-many-attributes",
        "the XML parser compares the attributes of an element pairwise: 100 000 attributes take about 45 s in a release build",
    ),
    (
        "cpl-100k-segments",
        "a valid CPL of 100 000 Segments is not validated: the schema pass stops (ValidationAborted) and the CPL is reported unparseable",
    ),
    (
        "mxf-byte-counts-huge",
        "HeaderByteCount and IndexByteCount of 2^64-1 in every partition pack are not reported (§7.1); the PrefaceNotRoot and ContentStorageNotSingle it gave before came from reading the essence as header metadata",
    ),
    (
        "mxf-ber-long",
        "BER length fields of 10 and 128 bytes (§6.3.4: not over 9 bytes) are not reported; the PrefaceNotRoot it gave before came from header metadata that could not be read",
    ),
];

/// Stands for a refusal to read the package in [`EXPECTED`].
const REJECTED: &str = "rejected";

/// For each hostile case that is not valid and not a known bug, the
/// findings that show it was seen for what it is: rule names (the code
/// after its last `/`) of an Error, a Critical or a notice (Warning), or
/// [`REJECTED`]. One of them must be in the report.
const EXPECTED: &[(&str, &[&str])] = &[
    ("mxf-length-beyond-eof", &["KlvLengthOverrun"]),
    ("mxf-length-max-header", &["KlvLengthOverrun"]),
    ("mxf-length-max-essence", &["KlvLengthOverrun"]),
    ("mxf-length-max-index", &["KlvLengthOverrun"]),
    (
        "mxf-truncated-in-header",
        &["KlvLengthOverrun", "MxfFooterNotLocated"],
    ),
    (
        "mxf-truncated-in-essence",
        &["KlvLengthOverrun", "MxfFooterNotLocated"],
    ),
    (
        "mxf-truncated-in-key",
        &["KlvLengthOverrun", "MxfFooterNotLocated"],
    ),
    ("mxf-partition-self-loop", &["PreviousPartitionOffset"]),
    ("mxf-partition-cycle", &["PreviousPartitionOffset"]),
    (
        "mxf-footer-beyond-eof",
        &["MxfFooterNotLocated", "RegXmlConversionFailed"],
    ),
    ("mxf-rip-to-nowhere", &["RandomIndexPackOffset"]),
    (
        "mxf-duplicate-sets",
        &["PrefaceNotRoot", "ContentStorageNotSingle"],
    ),
    ("mxf-remove-sets", &["ContentStorageMissing"]),
    ("mxf-wrong-keys", &["PrimerPackNotFirst"]),
    (
        "mxf-zero-length-values",
        &["RandomIndexPackOffset", "MxfFooterNotLocated"],
    ),
    ("mxf-zero-bytes", &["NotMxf", "PartitionPackParseFailed"]),
    ("mxf-not-mxf", &["NotMxf", "PartitionPackParseFailed"]),
    ("cpl-deep-10k", &["ValidationAborted"]),
    ("cpl-deep-1m", &["ValidationAborted"]),
    ("cpl-32k-duplicate-resources", &["UniqueResourceId"]),
    ("assetmap-deep-10k", &["ValidationAborted"]),
    ("cpl-huge-text", &["UserTextTypeUnexpectedAttribute"]),
    (
        "cpl-huge-text-128m",
        &["UserTextTypeUnexpectedAttribute", "ValidationAborted"],
    ),
    ("path-dotdot", &["PathTraversal"]),
    ("path-dotdot-deep", &["PathTraversal"]),
    ("path-absolute", &["PathTraversal", "PathNotRelative"]),
    ("path-nul", &[REJECTED]),
    ("path-long", &["PathTooLong"]),
    (
        "path-many-segments",
        &["PathTooManySegments", "PathTooLong"],
    ),
    ("duplicate-ids", &["DuplicateUuid"]),
    ("pkl-lists-itself", &["SizeMismatch", "ChunkLengthMismatch"]),
    ("asset-loops", &["ElementMissing", "TrackFileMediaType"]),
    (
        "billion-laughs-cpl",
        &["ValidationAborted", "CplUnparseable"],
    ),
    ("billion-laughs-assetmap", &[REJECTED]),
    ("external-entity", &["ValidationAborted", "CplUnparseable"]),
    ("zero-byte-asset", &["NotMxf", "PartitionPackParseFailed"]),
    ("declared-4gib", &["SizeMismatch"]),
    (
        "descriptor-20k-sub-descriptors",
        &["EssenceDescriptorDiffersFromTrackFile"],
    ),
    (
        "sparse-4gib",
        &["SizeMismatch", "ChecksumMismatch", "RandomIndexPackMissing"],
    ),
    ("volumes-index-conflict", &["VolumeSetInconsistent"]),
    ("volumes-index-outside", &["VolumeSetInconsistent"]),
    ("volumes-index-missing", &["VolumeSetInconsistent"]),
    ("volumes-assetmap-differs", &["VolumeSetInconsistent"]),
    ("volumes-chunk-volume-outside", &["VolumeSetInconsistent"]),
    ("volumes-chunk-offset-huge", &["ChunksNotJoined"]),
    ("volumes-chunks-overlap", &["ChunksNotJoined"]),
    ("volumes-chunk-length-beyond", &["ChunksNotJoined"]),
    ("volumes-count-huge", &["VolumeCountNotOne"]),
    // The volume folders say they are no volume set (VolumeCount 0), and
    // the folder given holds no Asset Map.
    ("volumes-count-zero", &[REJECTED]),
    ("volumes-many-folders", &["VolumeSetInconsistent"]),
    ("volumes-index-contested", &["VolumeSetInconsistent"]),
    ("volumes-5k-chunks", &["ChunksNotJoined"]),
    ("volumes-100k-chunks", &["ChunksNotJoined"]),
];

/// For the volume cases, exactly how many findings of a rule (by name) the
/// report has: each problem once, and at most 10 of a kind listed, the
/// rest counted in one more (10 + 1).
const EXPECTED_COUNTS: &[(&str, &[(&str, usize)])] = &[
    (
        "volumes-index-conflict",
        &[("VolumeSetInconsistent", 1), ("MultiVolumePackage", 0)],
    ),
    (
        "volumes-index-contested",
        &[
            ("VolumeSetInconsistent", 1),
            ("VolumesNotGiven", 1),
            ("FileNotFound", 0),
        ],
    ),
    (
        "volumes-index-outside",
        &[("VolumeSetInconsistent", 1), ("VolumesNotGiven", 1)],
    ),
    (
        "volumes-index-missing",
        &[("VolumeSetInconsistent", 1), ("VolumesNotGiven", 1)],
    ),
    (
        "volumes-assetmap-differs",
        &[("VolumeSetInconsistent", 1), ("MultiVolumePackage", 1)],
    ),
    (
        "volumes-chunk-volume-outside",
        &[("VolumeSetInconsistent", 1)],
    ),
    ("volumes-chunk-offset-huge", &[("ChunksNotJoined", 1)]),
    ("volumes-chunks-overlap", &[("ChunksNotJoined", 1)]),
    ("volumes-chunk-length-beyond", &[("ChunksNotJoined", 1)]),
    ("volumes-5k-chunks", &[("ChunksNotJoined", 1)]),
    ("volumes-100k-chunks", &[("ChunksNotJoined", 1)]),
    // 997 more folders: 256 are looked at; 10 findings listed (the first
    // that the rest were not looked at), 1 counting the others.
    ("volumes-many-folders", &[("VolumeSetInconsistent", 11)]),
];

const DIR_VAR: &str = "IMFERNO_HOSTILE_DIR";
/// Set in the child: validate through random access to the package files.
const RANDOM_ACCESS_VAR: &str = "IMFERNO_HOSTILE_RANDOM_ACCESS";
const MARK: &str = "HOSTILE-RESULT ";

/// The child: validate the package of `IMFERNO_HOSTILE_DIR` and print the
/// outcome. Run only by [`run_case`].
#[test]
#[ignore = "run by the hostile case tests in a child process"]
fn hostile_child() {
    let Ok(dir) = std::env::var(DIR_VAR) else {
        return;
    };
    let random_access = std::env::var(RANDOM_ACCESS_VAR).is_ok_and(|v| v == "1");
    let outcome = match read_dir(&dir) {
        Err(e) => format!("rejected read: {e}"),
        Ok(files) => match Imferno::parse(files) {
            Err(e) => format!("rejected parse: {e}"),
            Ok(p) => {
                let options = ValidationOptions::default();
                let r = if random_access {
                    corpus_tests::random_access::validate_random_access(Path::new(&dir), &options)
                        .0
                        .unwrap_or_else(|| p.validate(&options))
                } else {
                    p.validate(&options)
                };
                let names = |issues: &[imferno_core::diagnostics::ValidationIssue]| {
                    let mut v: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
                    v.dedup();
                    if v.is_empty() {
                        "-".to_string()
                    } else {
                        v.join(",")
                    }
                };
                let errors: Vec<_> = r.critical.iter().chain(&r.errors).cloned().collect();
                // How many findings of each rule (by name), every severity.
                let mut per_rule = std::collections::BTreeMap::<&str, usize>::new();
                for i in r
                    .critical
                    .iter()
                    .chain(&r.errors)
                    .chain(&r.warnings)
                    .chain(&r.info)
                {
                    let name = i.code.rsplit('/').next().unwrap_or(&i.code);
                    *per_rule.entry(name).or_insert(0) += 1;
                }
                let per_rule: Vec<String> =
                    per_rule.iter().map(|(n, c)| format!("{n}:{c}")).collect();
                format!(
                    "report critical={} errors={} warnings={} fully_validated={} codes=[{}] notices=[{}] counts=[{}]",
                    r.critical.len(),
                    r.errors.len(),
                    r.warnings.len(),
                    r.is_fully_validated,
                    names(&errors),
                    names(&r.warnings),
                    per_rule.join(","),
                )
            }
        },
    };
    println!("{MARK}{outcome}");
}

struct Outcome {
    elapsed: Duration,
    /// CPU time of the child, where the platform gives it.
    cpu: Option<Duration>,
    peak_rss: Option<u64>,
    /// The child's result line, or why there is none.
    result: Result<String, String>,
}

/// What [`wait_child`] saw: why there is no result, peak RSS, CPU time.
type Waited = (Option<String>, Option<u64>, Option<Duration>);

/// Wait for `pid` up to `wall` of wall time, killing it after; exit
/// status, peak RSS and CPU time (user and system).
#[cfg(unix)]
fn wait_child(child: &mut std::process::Child, wall: Duration) -> Waited {
    let pid = child.id() as libc::pid_t;
    let start = Instant::now();
    loop {
        let mut status = 0;
        let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
        // SAFETY: wait4 on our own child, with valid out-pointers.
        let r = unsafe { libc::wait4(pid, &mut status, libc::WNOHANG, &mut usage) };
        if r == pid {
            // ru_maxrss is in bytes on macOS, in KiB elsewhere.
            let rss = usage.ru_maxrss as u64;
            let rss = if cfg!(target_os = "macos") {
                rss
            } else {
                rss * 1024
            };
            let tv = |t: libc::timeval| {
                Duration::from_secs(t.tv_sec as u64) + Duration::from_micros(t.tv_usec as u64)
            };
            let cpu = tv(usage.ru_utime) + tv(usage.ru_stime);
            let why = if libc::WIFSIGNALED(status) {
                Some(format!("killed by signal {}", libc::WTERMSIG(status)))
            } else if libc::WEXITSTATUS(status) != 0 {
                Some(format!("exit status {}", libc::WEXITSTATUS(status)))
            } else {
                None
            };
            return (why, Some(rss), Some(cpu));
        }
        if start.elapsed() > wall {
            let _ = child.kill();
            let _ = child.wait();
            return (
                Some(format!("no result within {wall:?} of wall time")),
                None,
                None,
            );
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(not(unix))]
fn wait_child(child: &mut std::process::Child, wall: Duration) -> Waited {
    let start = Instant::now();
    loop {
        if let Some(s) = child.try_wait().expect("wait") {
            return ((!s.success()).then(|| format!("{s}")), None, None);
        }
        if start.elapsed() > wall {
            let _ = child.kill();
            let _ = child.wait();
            return (
                Some(format!("no result within {wall:?} of wall time")),
                None,
                None,
            );
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn run_child(dir: &Path, wall: Duration, random_access: bool) -> Outcome {
    let start = Instant::now();
    let mut child = Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "hostile_child",
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(DIR_VAR, dir)
        .env(RANDOM_ACCESS_VAR, if random_access { "1" } else { "" })
        .env("RUST_BACKTRACE", "0")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn the test binary");
    // The child prints a few lines; a reader thread keeps the pipe drained.
    let mut stdout = child.stdout.take().expect("stdout");
    let mut stderr = child.stderr.take().expect("stderr");
    let out = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.read_to_string(&mut s);
        s
    });
    let err = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });
    let (why, peak_rss, cpu) = wait_child(&mut child, wall);
    let elapsed = start.elapsed();
    let out = out.join().unwrap_or_default();
    let err = err.join().unwrap_or_default();
    let line = out
        .lines()
        .find_map(|l| l.find(MARK).map(|i| l[i + MARK.len()..].to_string()));
    let result = match (why, line) {
        (None, Some(l)) => Ok(l),
        (why, _) => {
            let panic = err
                .lines()
                .chain(out.lines())
                .find(|l| l.contains("panicked") || l.contains("overflow"))
                .unwrap_or("");
            Err(format!(
                "{} {panic}",
                why.unwrap_or_else(|| "no result line".into())
            ))
        }
    };
    Outcome {
        elapsed,
        cpu,
        peak_rss,
        result,
    }
}

/// Write, validate in a child, and check one case; `Err` says what went
/// wrong.
fn run_case(case: &HostileCase, random_access: bool) -> Result<String, String> {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join(case.name);
    case.write(&dir)
        .map_err(|e| format!("writing the package: {e}"))?;
    let (time, memory) = if case.heavy {
        (HEAVY_TIME_LIMIT, HEAVY_MEMORY_LIMIT)
    } else {
        (TIME_LIMIT, MEMORY_LIMIT)
    };
    let time = if cfg!(debug_assertions) {
        time * DEBUG_TIME_FACTOR
    } else {
        time
    };
    // A slower machine may give itself more time.
    let time = std::env::var("IMFERNO_HOSTILE_TIME_LIMIT_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .map_or(time, Duration::from_secs);
    let o = run_child(&dir, time * WALL_FACTOR, random_access);
    let line = o.result?;
    // CPU time where the platform gives it, else wall time.
    let used = o.cpu.unwrap_or(o.elapsed);
    let summary = format!(
        "{:>6} ms cpu, {:>6} ms, peak {:>5} MiB: {line}",
        used.as_millis(),
        o.elapsed.as_millis(),
        o.peak_rss
            .map_or("?".to_string(), |b| (b >> 20).to_string())
    );
    if used > time {
        return Err(format!("took {used:?} of CPU time ({summary})"));
    }
    if o.peak_rss.is_some_and(|b| b > memory) {
        return Err(format!("peak memory over {} MiB ({summary})", memory >> 20));
    }
    let clean = line.contains("critical=0 errors=0") && line.contains("fully_validated=true");
    if case.valid {
        return if clean {
            Ok(summary)
        } else {
            Err(format!("a valid package does not pass cleanly ({summary})"))
        };
    }
    if clean {
        return Err(format!("clean pass ({summary})"));
    }
    if let Some(expected) = expected(case) {
        let found = findings(&line);
        if !expected.iter().any(|e| found.contains(e)) {
            return Err(format!(
                "none of the expected findings {expected:?} ({summary})"
            ));
        }
    }
    for (rule, want) in expected_counts(case) {
        let got = count_of(&line, rule);
        if got != *want {
            return Err(format!("{got} findings of {rule}, not {want} ({summary})"));
        }
    }
    Ok(summary)
}

fn expected(case: &HostileCase) -> Option<&'static [&'static str]> {
    EXPECTED
        .iter()
        .find(|(n, _)| *n == case.name)
        .map(|(_, e)| *e)
}

fn expected_counts(case: &HostileCase) -> &'static [(&'static str, usize)] {
    EXPECTED_COUNTS
        .iter()
        .find(|(n, _)| *n == case.name)
        .map_or(&[], |(_, e)| *e)
}

/// How many findings of `rule` (by name) a result line counts.
fn count_of(line: &str, rule: &str) -> usize {
    let Some(at) = line.find("counts=[") else {
        return 0;
    };
    let rest = &line[at + "counts=[".len()..];
    rest[..rest.find(']').unwrap_or(rest.len())]
        .split(',')
        .filter_map(|e| e.split_once(':'))
        .find(|(n, _)| *n == rule)
        .and_then(|(_, c)| c.parse().ok())
        .unwrap_or(0)
}

/// The rule names of the Errors, Criticals and notices of a result line,
/// or [`REJECTED`].
fn findings(line: &str) -> Vec<&str> {
    if line.starts_with("rejected") {
        return vec![REJECTED];
    }
    ["codes=[", "notices=["]
        .iter()
        .filter_map(|tag| {
            let rest = &line[line.find(tag)? + tag.len()..];
            Some(&rest[..rest.find(']')?])
        })
        .flat_map(|list| list.split(','))
        .filter(|c| *c != "-")
        .map(|c| c.rsplit('/').next().unwrap_or(c))
        .collect()
}

/// Run the cases, a few child processes at a time (heavy cases one at a
/// time, so their memory peaks do not add up).
fn run_all(cases: impl Iterator<Item = &'static HostileCase>) {
    run_all_with(cases, false)
}

fn run_all_with(cases: impl Iterator<Item = &'static HostileCase>, random_access: bool) {
    let cases: Vec<&HostileCase> = cases.collect();
    let width = if cases.iter().any(|c| c.heavy) {
        1
    } else {
        std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 4))
    };
    let mut results = Vec::new();
    for chunk in cases.chunks(width) {
        std::thread::scope(|s| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|c| s.spawn(move || (*c, run_case(c, random_access))))
                .collect();
            results.extend(handles.into_iter().map(|h| h.join().expect("case thread")));
        });
    }
    let mut failures = Vec::new();
    for (case, result) in results {
        match result {
            Ok(s) => println!("{:<28} {s}", case.name),
            Err(e) => {
                println!("{:<28} FAILED: {e}", case.name);
                failures.push(format!("{} ({}): {e}", case.name, case.what));
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn known_bug(case: &HostileCase) -> bool {
    KNOWN_BUGS.iter().any(|(n, _)| *n == case.name)
}

/// Whether `IMFERNO_HOSTILE_ONLY` (case names separated by commas), when
/// set, names `case`.
fn selected(case: &HostileCase) -> bool {
    std::env::var("IMFERNO_HOSTILE_ONLY")
        .ok()
        .is_none_or(|o| o.split(',').any(|n| n == case.name))
}

#[test]
fn hostile_cases() {
    run_all(
        CASES
            .iter()
            .filter(|c| !c.heavy && !known_bug(c) && selected(c)),
    );
}

/// The light cases through random access to the package files (the
/// browser's path): the same limits, outcomes and expected findings.
#[test]
fn hostile_cases_random_access() {
    run_all_with(
        CASES
            .iter()
            .filter(|c| !c.heavy && !known_bug(c) && selected(c)),
        true,
    );
}

#[test]
#[ignore = "heavy: large files and long debug-build runs; run nightly"]
fn hostile_cases_heavy() {
    run_all(
        CASES
            .iter()
            .filter(|c| c.heavy && !known_bug(c) && selected(c)),
    );
}

#[test]
#[ignore = "known bugs: see KNOWN_BUGS"]
fn hostile_known_bugs() {
    run_all(CASES.iter().filter(|c| known_bug(c)));
}

#[test]
fn known_bugs_name_cases() {
    for (name, why) in KNOWN_BUGS {
        assert!(!why.is_empty());
        assert!(
            CASES.iter().any(|c| c.name == *name),
            "no hostile case {name}"
        );
    }
}

/// Every hostile case that is not valid and not a known bug says what it
/// should be reported for, and only cases do.
#[test]
fn expected_findings_name_cases() {
    for (name, e) in EXPECTED {
        let case = CASES.iter().find(|c| c.name == *name);
        assert!(case.is_some_and(|c| !c.valid), "no hostile case {name}");
        assert!(!e.is_empty(), "{name}");
    }
    for c in CASES.iter().filter(|c| !c.valid && !known_bug(c)) {
        assert!(expected(c).is_some(), "{}: no expected findings", c.name);
    }
}
