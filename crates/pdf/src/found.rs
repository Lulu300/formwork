//! What a search of the computer found, kept so that repeated exports do not search again
//! (a scan of `PATH` and the install folders, or a `reg.exe` run).

use std::sync::{Mutex, PoisonError};

/// The last result of a search, until the next search.
pub(crate) struct Found<T>(Mutex<Option<T>>);

impl<T: Clone> Found<T> {
    /// Nothing found yet: the first [`Found::get`] searches.
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// Searches now with `search`, and keeps the result.
    pub(crate) fn refresh(&self, search: impl FnOnce() -> T) -> T {
        let value = search();
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(value.clone());
        value
    }

    /// The kept result while `still_valid` says so, else a new search with `search`.
    pub(crate) fn get(&self, search: impl FnOnce() -> T, still_valid: impl Fn(&T) -> bool) -> T {
        let kept = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match kept {
            Some(value) if still_valid(&value) => value,
            _ => self.refresh(search),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn a_result_is_kept_until_it_is_no_longer_valid_or_refreshed() {
        let found = Found::new();
        let searches = Cell::new(0);
        let search = |value: u32| {
            searches.set(searches.get() + 1);
            value
        };
        assert_eq!(found.get(|| search(1), |_| true), 1);
        assert_eq!(found.get(|| search(2), |_| true), 1);
        assert_eq!(searches.get(), 1);
        assert_eq!(found.get(|| search(3), |value| *value != 1), 3);
        assert_eq!(found.refresh(|| search(4)), 4);
        assert_eq!(found.get(|| search(5), |_| true), 4);
        assert_eq!(searches.get(), 3);
    }
}
