//! Host-process memory bounds for the desktop app (SPEC §15): a slim Tokio runtime so
//! Tauri does not keep one idle worker thread per CPU core, active-job tracking so
//! conversions finish safely before caches or the Windows web view suspend, and an OS
//! heap trim after large transient operations.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// Bounds for the app's Tokio worker pool: enough concurrency for parallel preview and
/// UI commands without keeping one idle worker thread per core on many-core machines.
const MIN_WORKERS: usize = 2;
const MAX_WORKERS: usize = 4;

/// Maximum blocking threads (e.g. DNS lookups during update checks) and how quickly they
/// retire once idle.
const MAX_BLOCKING_THREADS: usize = 8;
const BLOCKING_KEEP_ALIVE: Duration = Duration::from_secs(5);

/// Number of long-running conversions or preview renders currently in progress.
static ACTIVE_JOBS: AtomicUsize = AtomicUsize::new(0);

/// Sticky flag set whenever a job that touches heavy engine caches runs, so overlapping
/// non-cache jobs never skip [`formwork_ops::release_caches`] once the last job exits.
static RELEASE_PENDING: AtomicBool = AtomicBool::new(false);

/// Clamps `available` CPU parallelism to the app's worker pool bounds.
fn worker_count(available: usize) -> usize {
    available.clamp(MIN_WORKERS, MAX_WORKERS)
}

/// Builds the bounded Tokio runtime installed as Tauri's global async runtime.
pub fn build_runtime() -> tokio::runtime::Runtime {
    let available = std::thread::available_parallelism().map_or(MIN_WORKERS, usize::from);
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(worker_count(available))
        .max_blocking_threads(MAX_BLOCKING_THREADS)
        .thread_keep_alive(BLOCKING_KEEP_ALIVE)
        .enable_all()
        .build()
        .expect("tokio runtime")
}

/// RAII guard counting an active conversion or preview render. When the last active job
/// finishes, any pending cache release drops heavy engine tables (`syntect`, system fonts)
/// and trims the OS heap.
pub struct ActiveJob;

impl Drop for ActiveJob {
    fn drop(&mut self) {
        let remaining = ACTIVE_JOBS.fetch_sub(1, Ordering::AcqRel) - 1;
        if remaining == 0 && RELEASE_PENDING.swap(false, Ordering::AcqRel) {
            formwork_ops::release_caches();
        }
        trim_heap();
    }
}

/// Marks a background conversion or render as active until the returned guard is dropped.
/// When `release_caches` is true, heavy engine caches (`syntect` syntaxes and `usvg`
/// fontdb) are released once no active job remains.
pub fn track_job(release_caches: bool) -> ActiveJob {
    if release_caches {
        RELEASE_PENDING.store(true, Ordering::Release);
    }
    ACTIVE_JOBS.fetch_add(1, Ordering::AcqRel);
    ActiveJob
}

/// Whether at least one conversion or preview render is currently running.
#[cfg_attr(
    not(windows),
    allow(
        dead_code,
        reason = "only WebView2 checks for active jobs before suspending"
    )
)]
pub fn has_active_jobs() -> bool {
    ACTIVE_JOBS.load(Ordering::Acquire) > 0
}

/// Asks the platform C allocator to return unused pages to the OS after a large transient
/// allocation (startup profile scan, conversion, preview render, font scan).
pub fn trim_heap() {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::c_void;
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut c_void, goal: usize) -> usize;
        }
        // SAFETY: Passing NULL relieves all malloc zones; goal 0 releases as much as
        // possible without touching live allocations (macOS <malloc/malloc.h>).
        unsafe {
            malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
        }
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        use std::ffi::c_int;
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> c_int;
        }
        // SAFETY: Public glibc API; returns free top-of-heap/arena pages to the kernel.
        unsafe {
            malloc_trim(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_count_stays_bounded() {
        assert_eq!(worker_count(1), 2);
        assert_eq!(worker_count(2), 2);
        assert_eq!(worker_count(4), 4);
        assert_eq!(worker_count(18), 4);
    }

    #[test]
    fn active_job_tracks_nested_work_and_clears_on_drop() {
        let before = ACTIVE_JOBS.load(Ordering::Acquire);
        {
            let first = track_job(true);
            assert!(has_active_jobs());
            {
                let _second = track_job(false);
                assert_eq!(ACTIVE_JOBS.load(Ordering::Acquire), before + 2);
            }
            assert_eq!(ACTIVE_JOBS.load(Ordering::Acquire), before + 1);
            drop(first);
        }
        assert_eq!(ACTIVE_JOBS.load(Ordering::Acquire), before);
        assert!(!RELEASE_PENDING.load(Ordering::Acquire));

        // Overlapping order: cache-using job finishes while another job still runs; the
        // sticky flag stays pending until the last job finishes.
        let cache_job = track_job(true);
        let other_job = track_job(false);
        drop(cache_job);
        assert!(RELEASE_PENDING.load(Ordering::Acquire));
        drop(other_job);
        assert!(!RELEASE_PENDING.load(Ordering::Acquire));
    }

    #[test]
    fn trim_heap_runs_without_error() {
        let scratch = vec![0u8; 256 * 1024];
        drop(scratch);
        trim_heap();
    }
}
