//! Host-process memory and responsiveness bounds for the desktop app (SPEC §15): a slim
//! Tokio runtime so Tauri does not keep one idle worker thread per CPU core, and the one
//! way commands run their disk or engine work, on Tokio's blocking pool. The active-job
//! tracking and the heap trims are shared with the MCP server in
//! [`formwork_ops::memory`].

use std::time::Duration;

pub(crate) use formwork_ops::memory::{track_job, trim_heap};

/// Bounds for the app's Tokio worker pool: enough concurrency for parallel preview and
/// UI commands without keeping one idle worker thread per core on many-core machines.
const MIN_WORKERS: usize = 2;
const MAX_WORKERS: usize = 4;

/// Maximum blocking threads, which run the commands ([`blocking`]) and DNS lookups during
/// update checks, and how quickly they retire once idle, with the heap arenas they used.
const MAX_BLOCKING_THREADS: usize = 8;
const BLOCKING_KEEP_ALIVE: Duration = Duration::from_secs(5);

/// Clamps `available` CPU parallelism to the app's worker pool bounds.
fn worker_count(available: usize) -> usize {
    available.clamp(MIN_WORKERS, MAX_WORKERS)
}

/// Builds the bounded Tokio runtime installed as Tauri's global async runtime.
pub(crate) fn build_runtime() -> tokio::runtime::Runtime {
    let available = std::thread::available_parallelism().map_or(MIN_WORKERS, usize::from);
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(worker_count(available))
        .max_blocking_threads(MAX_BLOCKING_THREADS)
        .thread_keep_alive(BLOCKING_KEEP_ALIVE)
        .enable_all()
        .build()
        .expect("tokio runtime")
}

/// Runs `work`, a command's disk, network-share or engine work, on Tokio's blocking pool
/// and waits for it without holding an async worker: a slow command (a share that does not
/// answer, a preview render) never delays the short ones, the update check or the IPC
/// replies, and the heavy transient allocations stay on threads that retire after
/// [`BLOCKING_KEEP_ALIVE`]. A panic in `work` resumes in the caller, as it would inline.
pub(crate) async fn blocking<T, F>(work: F) -> T
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    // The pool of the runtime the command runs on: the app's, from `build_runtime`.
    match tokio::task::spawn_blocking(work).await {
        Ok(value) => value,
        Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
        // The runtime lives as long as the app, so a blocking task is never cancelled.
        Err(error) => panic!("blocking command failed: {error}"),
    }
}

/// [`blocking`] for a command that reads or rewrites a whole profile package or template
/// (ZIP inflate and deflate buffers, parsed XML): the OS heap is trimmed after `work`, on
/// the same thread, so those buffers do not stay resident.
pub(crate) async fn heavy<T, F>(work: F) -> T
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    blocking(move || {
        let value = work();
        trim_heap();
        value
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::mpsc;

    #[test]
    fn worker_count_stays_bounded() {
        assert_eq!(worker_count(1), 2);
        assert_eq!(worker_count(2), 2);
        assert_eq!(worker_count(4), 4);
        assert_eq!(worker_count(18), 4);
    }

    /// On a runtime with a single async worker, a long command in [`blocking`] waits for a
    /// short command that starts after it: had it held the worker, the short command could
    /// not run before the long one gave up.
    #[test]
    fn a_long_blocking_command_does_not_delay_a_short_one() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .max_blocking_threads(2)
            .enable_all()
            .build()
            .expect("runtime");
        let (done, short_done) = mpsc::channel::<()>();
        let long = runtime.spawn(blocking(move || {
            short_done.recv_timeout(Duration::from_secs(30)).is_ok()
        }));
        let short = runtime.spawn(async move {
            blocking(|| ()).await;
            done.send(()).expect("long command waits");
        });
        runtime.block_on(async {
            short.await.expect("short command");
            assert!(long.await.expect("long command"), "the short one ran first");
        });
    }

    #[test]
    fn a_panic_in_a_blocking_command_reaches_the_caller() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            runtime.block_on(blocking(|| -> () { panic!("boom") }))
        }));
        let payload = caught.expect_err("the panic comes back");
        assert_eq!(payload.downcast_ref::<&str>(), Some(&"boom"));
    }
}
