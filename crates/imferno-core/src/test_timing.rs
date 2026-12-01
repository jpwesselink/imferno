//! Timing checks for tests that guard against quadratic (or worse) blow-up
//! on hostile input.
//!
//! A wall-clock limit is flaky on a busy machine, so instead the same work
//! is timed at two sizes, `n` and `10 * n`, and the growth must look linear:
//! linear work grows about 10×, quadratic work about 100×. Time is the
//! thread's CPU time (on Unix), so waiting for a busy CPU does not count.
//! Runs alternate between the sizes and the fastest of each counts, so a
//! single slow run does not decide. A generous wall-clock cap only stops a
//! real hang.
//!
//! Also used by integration tests via `#[path]`.

use std::time::{Duration, Instant};

/// Allowed growth for 10× the input. Linear is ~10×, quadratic ~100×.
const MAX_GROWTH: f64 = 30.0;
/// Runs per size; the fastest counts.
const RUNS: usize = 3;
/// Any single run longer than this (wall clock) is a hang.
const HANG: Duration = Duration::from_secs(60);
/// Times below this are timer noise; a faster small run counts as this.
const NOISE: Duration = Duration::from_micros(500);

/// CPU time used by the calling thread so far.
#[cfg(unix)]
fn thread_cpu_time() -> Duration {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid, writable timespec.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0, "clock_gettime(CLOCK_THREAD_CPUTIME_ID)");
    Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32)
}

/// Elsewhere, wall-clock time since the first call.
#[cfg(not(unix))]
fn thread_cpu_time() -> Duration {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed()
}

/// Asserts that `run` grows about linearly with the input that `make`
/// builds for a size: `run(&make(10 * n))` may take at most `MAX_GROWTH`
/// times as long as `run(&make(n))`. `run` must do its work on the calling
/// thread. Choose `n` so the small run takes at least a few milliseconds.
/// Building the input is not timed.
pub fn assert_linear<I, T>(
    what: &str,
    n: usize,
    make: impl Fn(usize) -> I,
    mut run: impl FnMut(&I) -> T,
) {
    let sizes = [n, 10 * n];
    let inputs = sizes.map(&make);
    let mut best = [Duration::MAX; 2];
    for _ in 0..RUNS {
        for (i, input) in inputs.iter().enumerate() {
            let wall = Instant::now();
            let cpu = thread_cpu_time();
            std::hint::black_box(run(input));
            let took = thread_cpu_time().saturating_sub(cpu);
            let waited = wall.elapsed();
            assert!(waited < HANG, "{what}: size {} took {waited:?}", sizes[i]);
            best[i] = best[i].min(took);
        }
    }
    let growth = best[1].as_secs_f64() / best[0].max(NOISE).as_secs_f64();
    eprintln!("{what}: {:?} -> {:?} ({growth:.1}x)", best[0], best[1]);
    assert!(
        growth < MAX_GROWTH,
        "{what}: 10× the input took {growth:.1}× as long \
         (size {}: {:?}, size {}: {:?}); expected about 10× for linear work",
        sizes[0],
        best[0],
        sizes[1],
        best[1],
    );
}
