//! Memory hygiene for the long-lived hosts of the engine, the desktop app and the MCP
//! server (SPEC §15): which conversions or renders are running, the release of the heavy
//! engine caches once the last one ends, and an OS heap trim after large transient work.
//!
//! The helpers are platform-neutral to call: what an OS lacks is skipped quietly. They
//! never start a thread or a timer; the host decides when it is idle.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// Number of long-running conversions or preview renders currently in progress.
static ACTIVE_JOBS: AtomicUsize = AtomicUsize::new(0);

/// Sticky flag set whenever a job that touches heavy engine caches runs, so overlapping
/// non-cache jobs never skip [`crate::release_caches`] once the last job exits.
static RELEASE_PENDING: AtomicBool = AtomicBool::new(false);

/// What the host runs each time the last active job ends ([`on_idle`]).
type IdleHook = Box<dyn Fn() + Send>;

/// The hook [`on_idle`] installed, if any.
static IDLE_HOOK: Mutex<Option<IdleHook>> = Mutex::new(None);

/// RAII guard counting an active conversion or preview render ([`track_job`]). When the
/// last active job finishes, any pending cache release drops the heavy engine tables
/// (`syntect`, system fonts), the OS heap is trimmed and the [`on_idle`] hook runs.
#[must_use = "the job counts as active only while the guard lives"]
pub struct ActiveJob;

impl Drop for ActiveJob {
    fn drop(&mut self) {
        let remaining = ACTIVE_JOBS.fetch_sub(1, Ordering::AcqRel) - 1;
        if remaining == 0 && RELEASE_PENDING.swap(false, Ordering::AcqRel) {
            crate::release_caches();
        }
        trim_heap();
        if remaining == 0 {
            let hook = IDLE_HOOK.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(hook) = hook.as_ref() {
                hook();
            }
        }
    }
}

/// Marks a conversion or render as active until the returned guard is dropped. When
/// `release_caches` is true, the heavy engine caches ([`crate::release_caches`]) are
/// released once no active job remains.
pub fn track_job(release_caches: bool) -> ActiveJob {
    if release_caches {
        RELEASE_PENDING.store(true, Ordering::Release);
    }
    ACTIVE_JOBS.fetch_add(1, Ordering::AcqRel);
    ActiveJob
}

/// Whether at least one conversion or preview render is currently running.
pub fn has_active_jobs() -> bool {
    ACTIVE_JOBS.load(Ordering::Acquire) > 0
}

/// Runs `hook` each time the last active job ends, on the thread that ends it, after the
/// cache release and the heap trim: e.g. to suspend a minimized window's web view that a
/// job kept awake, or to start an idle countdown. Replaces the hook installed before.
/// The hook must not start a job ([`track_job`]) itself.
pub fn on_idle(hook: impl Fn() + Send + 'static) {
    *IDLE_HOOK.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(hook));
}

/// Asks the platform C allocator to return unused pages to the OS after a large transient
/// allocation (profile scan, conversion, preview render, ZIP rewrite): every malloc zone
/// on macOS, the glibc arenas on Linux, the process heap on Windows (`HeapCompact`, which
/// also coalesces its free blocks). Live allocations are never touched.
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
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetProcessHeap() -> *mut c_void;
            fn HeapCompact(heap: *mut c_void, flags: u32) -> usize;
        }
        // SAFETY: GetProcessHeap returns the default heap of this process, which the Rust
        // allocator uses; HeapCompact with no flags only coalesces and decommits free
        // blocks (Win32 heapapi.h).
        unsafe {
            HeapCompact(GetProcessHeap(), 0);
        }
    }
}

/// Windows only: empties the working set of this process, so its pages count as memory
/// in use again only once they are touched. For a window that is minimized or idle: a
/// page touched again costs a soft fault. Does nothing on the other systems, whose
/// kernels keep no per-process working set to trim.
pub fn trim_working_set() {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut c_void;
            fn SetProcessWorkingSetSizeEx(
                process: *mut c_void,
                minimum: usize,
                maximum: usize,
                flags: u32,
            ) -> i32;
        }
        // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing; both
        // sizes at `usize::MAX` ((SIZE_T)-1) ask Windows to remove as many pages as
        // possible from the working set, with no limit flag (Win32 memoryapi.h).
        unsafe {
            SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn active_jobs_count_nested_work_release_once_and_call_the_idle_hook() {
        let idle = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&idle);
        on_idle(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        });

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

        // Overlapping order: the cache-using job ends while another job still runs; the
        // sticky flag stays pending until the last job ends.
        let cache_job = track_job(true);
        let other_job = track_job(false);
        drop(cache_job);
        assert!(RELEASE_PENDING.load(Ordering::Acquire));
        drop(other_job);
        assert!(!RELEASE_PENDING.load(Ordering::Acquire));

        // The hook ran once per return to no job, never while a job still ran.
        assert_eq!(idle.load(Ordering::SeqCst), 2);
        *IDLE_HOOK.lock().unwrap() = None;
    }

    #[test]
    fn trims_run_without_error() {
        let scratch = vec![0u8; 256 * 1024];
        drop(scratch);
        trim_heap();
        trim_working_set();
    }
}
