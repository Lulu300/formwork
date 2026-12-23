//! The watch thread: it holds the OS watch, gathers events and stops on demand.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use notify::event::{MetadataKind, ModifyKind};
use notify::{EventKind, RecommendedWatcher, Watcher as _};

use super::changes::{Changes, Hit, ProfilesChanged, gather, hits};
use super::own::is_own;
use super::places::{Places, Targets, WatchList};

/// How long the files must stay quiet before the changes are emitted.
pub(crate) const QUIET: Duration = Duration::from_millis(300);

/// The longest a change waits while events keep coming, e.g. during a large copy.
const MAX_WAIT: Duration = Duration::from_secs(2);

/// The longest a stop waits for the OS watch to let go of its folders.
const LET_GO: Duration = Duration::from_secs(1);

/// Whether an event can change what the app shows: reads and access times cannot.
fn changes_files(kind: &EventKind) -> bool {
    !matches!(
        kind,
        EventKind::Access(_) | EventKind::Modify(ModifyKind::Metadata(MetadataKind::AccessTime))
    )
}

/// What tells whether a file changed: its modification time and size; `None` when it is
/// gone.
type Stamp = Option<(SystemTime, u64)>;

pub(super) fn stamp(file: Option<&Path>) -> Stamp {
    let meta = fs::metadata(file?).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// A message to the watch thread.
pub(super) enum Msg {
    /// An OS file event.
    Event(notify::Result<notify::Event>),
    /// Read the targets again, e.g. after the pinned folders changed; ends a pause.
    Retarget,
    /// Watch this open file instead, or none.
    File(Option<PathBuf>),
    /// Read the targets again and watch them if they changed, e.g. a folder that answers
    /// again.
    Refresh,
    /// Stop watching until the next [`Msg::Retarget`], once the OS let go of every folder,
    /// then answer.
    Pause(Sender<()>),
    /// Stop watching, once the OS let go of every folder, until the same message with
    /// `false`, which reads everything again.
    Suspend(bool),
    /// End the thread.
    Stop,
}

/// The watch thread, which ends when this is dropped.
pub(crate) struct Watcher {
    pub(super) tx: Sender<Msg>,
}

impl Watcher {
    /// Starts watching what `targets` names (read again on each [`Watcher::retarget`]), and
    /// hands each batch of changes to `emit`; with `suspended`, stopped until
    /// [`Watcher::suspend`] with `false`.
    pub(crate) fn start(
        targets: impl Fn(&[PathBuf]) -> Targets + Send + 'static,
        emit: impl Fn(Changes) + Send + 'static,
        suspended: bool,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let events = tx.clone();
        thread::Builder::new()
            .name("formwork-watch".into())
            .spawn(move || run(&rx, &events, &targets, &emit, suspended))?;
        Ok(Self { tx })
    }

    /// Reads the targets again and watches them.
    pub(crate) fn retarget(&self) {
        let _ = self.tx.send(Msg::Retarget);
    }

    /// Watches the open file `file` instead of the previous one; `None` for none.
    pub(crate) fn watch_file(&self, file: Option<PathBuf>) {
        let _ = self.tx.send(Msg::File(file));
    }

    /// Watches what changed in the targets, e.g. a folder that answers again.
    pub(crate) fn refresh(&self) {
        let _ = self.tx.send(Msg::Refresh);
    }

    /// Stops watching, so that no folder is held open, e.g. before a folder moves; waits
    /// until the OS let go of the folders, at most two seconds. [`Watcher::retarget`]
    /// starts again.
    pub(crate) fn pause(&self) {
        let (done, wait) = mpsc::channel();
        if self.tx.send(Msg::Pause(done)).is_ok() {
            let _ = wait.recv_timeout(LET_GO * 2);
        }
    }

    /// Stops watching with `true`, whatever else asks, until the same call with `false`,
    /// which watches again and emits [`Changes::resumed`], with the open file if it changed
    /// meanwhile.
    #[cfg_attr(
        not(windows),
        allow(dead_code, reason = "only Windows stops the watch; tested on every OS")
    )]
    pub(crate) fn suspend(&self, stopped: bool) {
        let _ = self.tx.send(Msg::Suspend(stopped));
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
    }
}

/// What the watch thread keeps.
pub(super) struct Watch<'a> {
    pub(super) targets: &'a dyn Fn(&[PathBuf]) -> Targets,
    pub(super) events: &'a Sender<Msg>,
    pub(super) file: Option<PathBuf>,
    pub(super) places: Places,
    /// What the OS watches, as handed to it; empty while stopped.
    pub(super) list: WatchList,
    /// The OS watch, and what disconnects once its event handler is gone, which happens
    /// after it closed the folders.
    pub(super) os: Option<(RecommendedWatcher, Receiver<()>)>,
    /// Stopped until [`Msg::Retarget`].
    pub(super) paused: bool,
    /// Stopped until [`Msg::Suspend`] with `false`.
    pub(super) suspended: bool,
    /// The open file when the watch was suspended.
    pub(super) stamp: Stamp,
}

impl Watch<'_> {
    /// The folders the OS watches now, as given: the targets need not check that they
    /// answer. None while stopped, or when the OS refused the watch.
    fn watched(&self) -> Vec<PathBuf> {
        if self.os.is_none() {
            return Vec::new();
        }
        let places = &self.places;
        (places.profiles.iter().chain(&places.pinned))
            .map(|place| place.given.clone())
            .collect()
    }

    /// The targets, with the open file.
    fn targets(&self) -> Targets {
        let mut targets = (self.targets)(&self.watched());
        targets.file = self.file.clone();
        targets
    }

    /// Reads the targets and hands them to the OS, replacing the previous watch; nothing
    /// while paused or suspended.
    pub(super) fn start(&mut self) {
        if self.paused || self.suspended {
            self.stop(false);
        } else {
            let places = Places::new(self.targets());
            self.watch(places);
        }
    }

    /// Hands `places` to the OS, replacing the previous watch.
    fn watch(&mut self, places: Places) {
        // Windows hears of the folders held once, below.
        self.os = None;
        self.list.clear();
        self.places = places;
        let list = self.places.watch_list();
        let events = self.events.clone();
        let (alive, gone) = mpsc::channel::<()>();
        if let Ok(mut os) = notify::recommended_watcher(move |event| {
            let _alive = &alive;
            let _ = events.send(Msg::Event(event));
        }) {
            let mut paths = os.paths_mut();
            for (path, mode) in &list {
                // A folder that cannot be watched relies on the reading on focus.
                let _ = paths.add(path, *mode);
            }
            if paths.commit().is_ok() {
                self.os = Some((os, gone));
                self.list = list;
            }
        }
        self.hold();
    }

    /// Stops the OS watch; with `wait`, until it let go of every folder, at most
    /// [`LET_GO`].
    fn stop(&mut self, wait: bool) {
        if let Some((os, gone)) = self.os.take() {
            drop(os);
            if wait {
                let _ = gone.recv_timeout(LET_GO);
            }
        }
        if !self.list.is_empty() {
            self.list.clear();
            self.hold();
        }
    }

    /// Tells Windows which folders the watch holds, so that it lets go of a drive to eject.
    fn hold(&self) {
        #[cfg(windows)]
        crate::watch_windows::holding(self.list.iter().map(|(path, _)| path.as_path()));
    }

    /// Watches the profile folder `config.json` names now; whether it moved.
    pub(super) fn follow_config(&mut self) -> bool {
        if self.paused || self.suspended {
            return false;
        }
        let places = Places::new(self.targets());
        if places.profile_folder() == self.places.profile_folder() {
            return false;
        }
        self.watch(places);
        true
    }

    /// Handles `msg`; the event paths it brings, once those of own writes are left out,
    /// join `pending`. Returns `false` to end the thread.
    pub(super) fn handle(&mut self, msg: Msg, pending: &mut Vec<Hit>) -> bool {
        match msg {
            Msg::Event(Ok(event)) if changes_files(&event.kind) => {
                let now = Instant::now();
                for path in &event.paths {
                    let hits = hits(&self.places, path).into_iter();
                    pending.extend(hits.filter(|hit| !is_own(hit, now)));
                }
            }
            Msg::Event(_) => {}
            Msg::Retarget => {
                self.paused = false;
                self.start();
            }
            Msg::File(file) => {
                self.file = file;
                self.start();
            }
            Msg::Refresh if self.paused || self.suspended => {}
            Msg::Refresh => {
                let places = Places::new(self.targets());
                if places.watch_list() != self.list {
                    self.watch(places);
                }
            }
            Msg::Pause(done) => {
                self.paused = true;
                self.stop(true);
                let _ = done.send(());
            }
            Msg::Suspend(true) if !self.suspended => {
                self.suspended = true;
                self.stamp = stamp(self.file.as_deref());
                self.stop(true);
            }
            Msg::Suspend(false) if self.suspended => {
                self.suspended = false;
                self.start();
                if let Some(place) = &self.places.file
                    && stamp(self.file.as_deref()) != self.stamp
                {
                    pending.push(Hit::File {
                        path: place.given.clone(),
                        real: place.real.clone(),
                    });
                }
                pending.push(Hit::Resumed);
            }
            Msg::Suspend(_) => {}
            Msg::Stop => return false,
        }
        true
    }
}

/// The watch thread: waits for an event without a timeout, so it costs nothing while
/// nothing changes, then gathers events until [`QUIET`] passes without one.
fn run(
    rx: &Receiver<Msg>,
    events: &Sender<Msg>,
    targets: &dyn Fn(&[PathBuf]) -> Targets,
    emit: &dyn Fn(Changes),
    suspended: bool,
) {
    let mut watch = Watch {
        targets,
        events,
        file: None,
        places: Places::default(),
        list: WatchList::new(),
        os: None,
        paused: false,
        suspended,
        stamp: None,
    };
    watch.start();
    let mut pending = Vec::new();
    while let Ok(msg) = rx.recv() {
        if !watch.handle(msg, &mut pending) {
            return;
        }
        if pending.is_empty() {
            continue;
        }
        let deadline = Instant::now() + MAX_WAIT;
        loop {
            let wait = QUIET.min(deadline.saturating_duration_since(Instant::now()));
            match rx.recv_timeout(wait) {
                Ok(msg) => {
                    if !watch.handle(msg, &mut pending) {
                        return;
                    }
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        let moved = pending.contains(&Hit::Config) && watch.follow_config();
        let mut changes = gather(&pending);
        pending.clear();
        if moved {
            changes.profiles = Some(ProfilesChanged { ids: Vec::new() });
        }
        if !changes.is_empty() {
            emit(changes);
        }
    }
}
