//! A check that work grows linearly with its input, shared by the unit tests and the
//! integration tests (`tests/all/main.rs` includes this file).

/// The fewest and the most measures of each size.
const PAIRS: std::ops::RangeInclusive<usize> = 2..=16;

/// Asserts that `run(2 n)` costs about twice as much as `run(n)`, not four times.
///
/// The cost is the CPU time of the calling thread, so `run` must do its work on that
/// thread. A busy machine takes the processor away without adding to it. It can still
/// slow the work down (shared caches, slower cores), and in a virtual machine it counts
/// what the host takes, so the two sizes are measured in turn and the cheapest measure
/// of each is compared, until they agree or [`PAIRS`] ends.
pub(crate) fn assert_linear(n: usize, run: impl Fn(usize)) {
    let cost = |n: usize| {
        let start = thread_cpu();
        run(n);
        thread_cpu() - start
    };
    run(n / 10);
    let (mut small, mut large) = (u64::MAX, u64::MAX);
    for pair in 1..=*PAIRS.end() {
        small = small.min(cost(n));
        large = large.min(cost(2 * n));
        if pair >= *PAIRS.start() && large < small.saturating_mul(3) {
            return;
        }
    }
    panic!("not linear: {small} then {large} units of CPU time");
}

/// The CPU time the calling thread has used, in nanoseconds.
#[cfg(unix)]
fn thread_cpu() -> u64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is a valid `timespec` for the call to write to.
    let status = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &raw mut time) };
    assert_eq!(status, 0, "no CPU clock for the thread");
    let part = |value| u64::try_from(value).expect("a CPU time is not negative");
    part(time.tv_sec) * 1_000_000_000 + part(i64::from(time.tv_nsec))
}

/// The CPU time the calling thread has used, in processor cycles: `GetThreadTimes`
/// only moves every 16 ms, too coarse for these measures.
#[cfg(windows)]
fn thread_cpu() -> u64 {
    use windows_sys::Win32::System::Threading::GetCurrentThread;
    use windows_sys::Win32::System::WindowsProgramming::QueryThreadCycleTime;

    let mut cycles = 0;
    // SAFETY: the pseudo handle of the current thread is always valid, and `cycles` is a
    // valid `u64` for the call to write to.
    let ok = unsafe { QueryThreadCycleTime(GetCurrentThread(), &raw mut cycles) };
    assert_ne!(ok, 0, "no cycle count for the thread");
    cycles
}
