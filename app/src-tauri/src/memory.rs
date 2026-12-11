//! Host-process memory bounds for the desktop app (SPEC §15): a slim Tokio runtime so
//! Tauri does not keep one idle worker thread per CPU core, and an OS heap trim after
//! large transient operations so freed allocator pages return to the system.

use std::time::Duration;

/// Bounds for the app's Tokio worker pool: enough concurrency for parallel preview and
/// UI commands without keeping one idle worker thread per core on many-core machines.
const MIN_WORKERS: usize = 2;
const MAX_WORKERS: usize = 4;

/// Maximum blocking threads (e.g. DNS lookups during update checks) and how quickly they
/// retire once idle.
const MAX_BLOCKING_THREADS: usize = 8;
const BLOCKING_KEEP_ALIVE: Duration = Duration::from_secs(5);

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
    fn trim_heap_runs_without_error() {
        let scratch = vec![0u8; 256 * 1024];
        drop(scratch);
        trim_heap();
    }
}
