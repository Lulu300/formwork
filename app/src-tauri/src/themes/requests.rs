//! The latest request of each theme render, so that a newer one stops the older.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use formwork_ops::Cancel;

/// Entry for one active theme render request, keyed by `(kind, profile_id, lang)`.
#[derive(Debug)]
pub(super) struct ActiveRequest {
    generation: u64,
    edit: String,
    cancel: Cancel,
    waiters: usize,
}

/// The latest active request of each kind of theme render, so that a newer one stops the
/// older. Entries are removed as soon as their last waiter finishes, so no edited profile
/// JSON stays in memory after rendering. A clone shares the requests.
#[derive(Debug, Clone, Default)]
pub struct ThemeRequests {
    pub(super) active: Arc<Mutex<BTreeMap<RequestKey, ActiveRequest>>>,
    next_generation: Arc<AtomicU64>,
}

/// The kind of render, the profile id and the language of a request.
type RequestKey = (&'static str, String, String);

/// RAII handle to an active request in [`ThemeRequests`]; drops the stored entry when the
/// last waiter for that generation finishes.
pub(super) struct RequestGuard {
    active: Arc<Mutex<BTreeMap<RequestKey, ActiveRequest>>>,
    key: RequestKey,
    generation: u64,
    cancel: Cancel,
}

impl RequestGuard {
    pub(super) fn cancel(&self) -> &Cancel {
        &self.cancel
    }
}

impl Drop for RequestGuard {
    fn drop(&mut self) {
        let mut latest = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = latest.get_mut(&self.key)
            && entry.generation == self.generation
        {
            entry.waiters = entry.waiters.saturating_sub(1);
            if entry.waiters == 0 {
                latest.remove(&self.key);
            }
        }
    }
}

impl ThemeRequests {
    /// Starts a request of `kind` for the profile named by `edit["id"]` in `lang`, and
    /// stops the previous one of that profile and language if it came with another `edit`:
    /// the older render has been superseded, and its helper is killed. The same edit twice
    /// shares one [`Cancel`], e.g. a cover and the editor asking for one profile as saved.
    pub(super) fn start(
        &self,
        kind: &'static str,
        edit: &serde_json::Value,
        lang: &str,
    ) -> RequestGuard {
        let id = edit["id"].as_str().unwrap_or_default().to_owned();
        let edit = edit.to_string();
        let key = (kind, id, lang.to_owned());
        let mut latest = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = latest.entry(key.clone()).or_insert_with(|| ActiveRequest {
            generation: self.next_generation.fetch_add(1, Ordering::Relaxed),
            edit: edit.clone(),
            cancel: Cancel::default(),
            waiters: 0,
        });
        if entry.edit != edit || entry.cancel.is_cancelled() {
            // Every request of the older edit shares the one cancel.
            entry.cancel.cancel();
            entry.generation = self.next_generation.fetch_add(1, Ordering::Relaxed);
            entry.edit = edit;
            entry.cancel = Cancel::default();
            entry.waiters = 0;
        }
        entry.waiters += 1;
        RequestGuard {
            active: Arc::clone(&self.active),
            key,
            generation: entry.generation,
            cancel: entry.cancel.clone(),
        }
    }
}
