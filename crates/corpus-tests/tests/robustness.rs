//! Hostile packages (`imferno_builder::hostile`): each is validated in a
//! child process, so a stack overflow, an abort or a runaway allocation
//! fails only its case. For every case: no panic or crash, done within the
//! time limit, peak memory under the limit, and a report with an Error or
//! a notice that not everything was validated (or a refusal to read the
//! package) — never a clean pass.
//!
//! Heavy cases (large files, long debug-build runs) and the cases of known
//! bugs ([`KNOWN_BUGS`]) are `#[ignore]`d tests, run by the nightly job.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use imferno_builder::hostile::{HostileCase, CASES};
use imferno_core::package::{read_dir, Imferno, ValidationOptions};

/// Time limit of a light case.
const TIME_LIMIT: Duration = Duration::from_secs(5);
/// Time limit of a heavy case.
const HEAVY_TIME_LIMIT: Duration = Duration::from_secs(120);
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
];

const DIR_VAR: &str = "IMFERNO_HOSTILE_DIR";
const MARK: &str = "HOSTILE-RESULT ";

/// The child: validate the package of `IMFERNO_HOSTILE_DIR` and print the
/// outcome. Run only by [`run_case`].
#[test]
#[ignore = "run by the hostile case tests in a child process"]
fn hostile_child() {
    let Ok(dir) = std::env::var(DIR_VAR) else {
        return;
    };
    let outcome = match read_dir(&dir) {
        Err(e) => format!("rejected read: {e}"),
        Ok(files) => match Imferno::parse(files) {
            Err(e) => format!("rejected parse: {e}"),
            Ok(p) => {
                let r = p.validate(&ValidationOptions::default());
                let first = r
                    .critical
                    .iter()
                    .chain(&r.errors)
                    .next()
                    .map(|i| i.code.as_str())
                    .unwrap_or("-");
                format!(
                    "report critical={} errors={} warnings={} fully_validated={} first={first}",
                    r.critical.len(),
                    r.errors.len(),
                    r.warnings.len(),
                    r.is_fully_validated
                )
            }
        },
    };
    println!("{MARK}{outcome}");
}

struct Outcome {
    elapsed: Duration,
    peak_rss: Option<u64>,
    /// The child's result line, or why there is none.
    result: Result<String, String>,
}

/// Wait for `pid` up to `limit`, killing it after; exit status and peak RSS.
#[cfg(unix)]
fn wait_child(child: &mut std::process::Child, limit: Duration) -> (Option<String>, Option<u64>) {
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
            let why = if libc::WIFSIGNALED(status) {
                Some(format!("killed by signal {}", libc::WTERMSIG(status)))
            } else if libc::WEXITSTATUS(status) != 0 {
                Some(format!("exit status {}", libc::WEXITSTATUS(status)))
            } else {
                None
            };
            return (why, Some(rss));
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return (Some(format!("no result within {limit:?}")), None);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(not(unix))]
fn wait_child(child: &mut std::process::Child, limit: Duration) -> (Option<String>, Option<u64>) {
    let start = Instant::now();
    loop {
        if let Some(s) = child.try_wait().expect("wait") {
            return ((!s.success()).then(|| format!("{s}")), None);
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return (Some(format!("no result within {limit:?}")), None);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn run_child(dir: &Path, limit: Duration) -> Outcome {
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
    let (why, peak_rss) = wait_child(&mut child, limit);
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
        peak_rss,
        result,
    }
}

/// Write, validate in a child, and check one case; `Err` says what went
/// wrong.
fn run_case(case: &HostileCase) -> Result<String, String> {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join(case.name);
    case.write(&dir)
        .map_err(|e| format!("writing the package: {e}"))?;
    let (time, memory) = if case.heavy {
        (HEAVY_TIME_LIMIT, HEAVY_MEMORY_LIMIT)
    } else {
        (TIME_LIMIT, MEMORY_LIMIT)
    };
    // A slower machine may give itself more time.
    let time = std::env::var("IMFERNO_HOSTILE_TIME_LIMIT_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .map_or(time, Duration::from_secs);
    let o = run_child(&dir, time);
    let line = o.result?;
    let summary = format!(
        "{:>6} ms, peak {:>5} MiB: {line}",
        o.elapsed.as_millis(),
        o.peak_rss
            .map_or("?".to_string(), |b| (b >> 20).to_string())
    );
    if o.elapsed > time {
        return Err(format!("took {:?} ({summary})", o.elapsed));
    }
    if o.peak_rss.is_some_and(|b| b > memory) {
        return Err(format!("peak memory over {} MiB ({summary})", memory >> 20));
    }
    let clean = line.contains("critical=0 errors=0") && line.contains("fully_validated=true");
    if clean && !case.valid {
        return Err(format!("clean pass ({summary})"));
    }
    Ok(summary)
}

/// Run the cases, a few child processes at a time (heavy cases one at a
/// time, so their memory peaks do not add up).
fn run_all(cases: impl Iterator<Item = &'static HostileCase>) {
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
                .map(|c| s.spawn(move || (*c, run_case(c))))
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

#[test]
fn hostile_cases() {
    let only = std::env::var("IMFERNO_HOSTILE_ONLY").ok();
    run_all(CASES.iter().filter(|c| {
        !c.heavy
            && !known_bug(c)
            && only
                .as_deref()
                .is_none_or(|o| o.split(',').any(|n| n == c.name))
    }));
}

#[test]
#[ignore = "heavy: large files and long debug-build runs; run nightly"]
fn hostile_cases_heavy() {
    run_all(CASES.iter().filter(|c| c.heavy && !known_bug(c)));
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
