//! The app's own writes, whose events are dropped.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::changes::{Hit, PreviewChange};
use super::places::resolve;

/// How long after an own write its events still count as the app's: the OS may deliver
/// them a little late.
pub(super) const GRACE: Duration = Duration::from_millis(500);

/// What an own write writes, by name: the events of these names are the app's.
#[derive(Debug, Clone, Default)]
pub(crate) struct Writes {
    /// Every profile and preview, e.g. an import or a change of the profile folder.
    every_profile: bool,
    /// The profiles whose package is written, with their previews in every language.
    profiles: Vec<String>,
    /// The variants whose cached previews are written.
    previews: Vec<PreviewChange>,
    /// The files written in the user's folders, resolved as the OS reports their events.
    files: Vec<PathBuf>,
}

impl Writes {
    /// The package of the profile `id`, and its previews.
    pub(crate) fn profile(id: &str) -> Self {
        Self {
            profiles: vec![id.to_owned()],
            ..Self::default()
        }
    }

    /// Every profile and preview: the profile folder and the preview cache as a whole.
    pub(crate) fn every_profile() -> Self {
        Self {
            every_profile: true,
            ..Self::default()
        }
    }

    /// The cached previews of the variant `lang` of the profile `id`.
    pub(crate) fn preview(id: &str, lang: &str) -> Self {
        Self {
            previews: vec![PreviewChange {
                id: id.to_owned(),
                lang: Some(lang.to_owned()),
            }],
            ..Self::default()
        }
    }

    /// The files `paths`, and what is under them. A file the write could not name ahead
    /// gives an event, as an outside write does.
    pub(crate) fn files(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        Self {
            files: paths
                .into_iter()
                .map(|path| resolve(&path).unwrap_or(path))
                .collect(),
            ..Self::default()
        }
    }

    /// Whether `hit` may come from this write.
    pub(super) fn covers(&self, hit: &Hit) -> bool {
        let any_profile = self.every_profile || !self.profiles.is_empty();
        match hit {
            Hit::Profile(None) => any_profile,
            Hit::Profile(Some(id)) => self.every_profile || self.profiles.contains(id),
            Hit::Preview(None) => any_profile || !self.previews.is_empty(),
            Hit::Preview(Some(change)) => {
                self.every_profile
                    || self.profiles.contains(&change.id)
                    || self.previews.iter().any(|own| {
                        own.id == change.id
                            && (own.lang.is_none()
                                || change.lang.is_none()
                                || own.lang == change.lang)
                    })
            }
            Hit::Pinned { real, .. } | Hit::File { real, .. } => {
                self.files.iter().any(|file| real.starts_with(file))
            }
            Hit::Config | Hit::Resumed => false,
        }
    }
}

/// An own write: what it writes, and when it ended plus [`GRACE`] (`None` while it runs).
pub(super) struct Own {
    pub(super) id: u64,
    pub(super) writes: Writes,
    pub(super) until: Option<Instant>,
}

/// The own writes running or in their grace, and the id of the next one.
pub(super) struct OwnWrites {
    pub(super) next: u64,
    pub(super) list: Vec<Own>,
}

static OWN: Mutex<OwnWrites> = Mutex::new(OwnWrites {
    next: 0,
    list: Vec::new(),
});

fn own_writes() -> MutexGuard<'static, OwnWrites> {
    OWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An own write in progress: the events of what it writes are the app's until it is
/// dropped, and for [`GRACE`] after. Hold it for the whole command that writes.
#[must_use = "the write counts as the app's only while the guard lives"]
pub(crate) struct OwnWrite(u64);

/// Says that the app writes `writes` until the returned guard is dropped.
pub(crate) fn own_write(writes: Writes) -> OwnWrite {
    let mut own = own_writes();
    own.prune(Instant::now());
    let id = own.next;
    own.next += 1;
    own.list.push(Own {
        id,
        writes,
        until: None,
    });
    OwnWrite(id)
}

impl Drop for OwnWrite {
    fn drop(&mut self) {
        let now = Instant::now();
        let mut own = own_writes();
        own.prune(now);
        if let Some(own) = own.list.iter_mut().find(|own| own.id == self.0) {
            own.until = Some(now + GRACE);
        }
    }
}

impl OwnWrites {
    /// Forgets the writes whose grace ended before `now`: each write and each event
    /// prunes, so the names of a large write (the files of a conversion) do not stay
    /// until the next OS event.
    pub(super) fn prune(&mut self, now: Instant) {
        self.list
            .retain(|own| own.until.is_none_or(|until| now < until));
    }
}

/// Whether an own write running at `now`, or in its grace, covers `hit`.
pub(super) fn is_own(hit: &Hit, now: Instant) -> bool {
    let mut own = own_writes();
    own.prune(now);
    own.list.iter().any(|own| own.writes.covers(hit))
}
