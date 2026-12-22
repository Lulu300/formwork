//! Tests of the idle countdown.

use super::*;

use std::sync::atomic::AtomicUsize;
use std::time::Instant;

static RELEASES: AtomicUsize = AtomicUsize::new(0);

fn count_release() {
    RELEASES.fetch_add(1, Ordering::SeqCst);
}

/// Two idle spells in a row release once, after the grace of the last one: the first
/// countdown, outdated, does nothing.
#[test]
fn only_the_last_idle_spell_releases() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    runtime.block_on(async {
        let handle = Handle::current();
        let grace = Duration::from_millis(30);
        count_down(&handle, grace, count_release);
        count_down(&handle, grace, count_release);
        let deadline = Instant::now() + Duration::from_secs(30);
        while RELEASES.load(Ordering::SeqCst) == 0 {
            assert!(Instant::now() < deadline, "no release");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });
    assert_eq!(RELEASES.load(Ordering::SeqCst), 1);
}
