//! A check that work grows linearly with its input, shared by the unit tests and the
//! integration tests (`tests/all/main.rs` includes this file).

use std::time::Instant;

/// Asserts that `run(2 n)` takes about twice as long as `run(n)`, not four times: the best
/// of two runs each, with room for a busy machine. A load spike on a shared CI host can
/// still slow one measure, so the comparison gets three attempts; quadratic work fails
/// all three.
pub(crate) fn assert_linear(n: usize, run: impl Fn(usize)) {
    let time = |n: usize| {
        (0..2)
            .map(|_| {
                let start = Instant::now();
                run(n);
                start.elapsed().as_secs_f64()
            })
            .fold(f64::MAX, f64::min)
    };
    run(n / 10);
    let mut seen = Vec::new();
    for _ in 0..3 {
        let (small, large) = (time(n), time(2 * n));
        if large < small * 3.0 + 0.05 {
            return;
        }
        seen.push(format!("{small} s, then {large} s"));
    }
    panic!("not linear: {}", seen.join("; "));
}
