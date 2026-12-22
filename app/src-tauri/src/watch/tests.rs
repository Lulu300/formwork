//! Tests of the live changes: event mapping, own writes and the watch thread.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use formwork_core::home::{CONFIG_FILE, Config, default_profiles_dir, profiles_dir};
use formwork_ops::ProfileStore;
use notify::{EventKind, RecursiveMode};

use super::changes::{Changes, Hit, PreviewChange, gather, hits};
use super::own::{GRACE, Own, OwnWrites, Writes, own_write};
use super::places::{Place, Places, Targets, WatchList};
use super::thread::{Msg, QUIET, Watch, Watcher, stamp};
use super::*;

/// Places whose paths are already resolved.
fn places(root: &Path) -> Places {
    let place = |path: PathBuf| Place {
        given: path.clone(),
        real: path,
    };
    Places {
        profiles: Some(place(root.join("profiles"))),
        previews: Some(place(root.join("cache/previews"))),
        pinned: vec![place(root.join("specs"))],
        file: Some(place(root.join("specs/spec.md"))),
        config: Some(place(root.join("config.json"))),
    }
}

#[test]
fn a_folder_already_watched_is_kept_without_a_probe_and_the_others_must_answer() {
    let home = tempfile::tempdir().expect("home");
    let (kept, gone, open) = (
        home.path().join("kept"),
        home.path().join("gone"),
        home.path().join("open"),
    );
    fs::create_dir(&open).expect("open folder");
    let pinned = [&kept, &gone, &open].map(|path| crate::pinned::PinnedFolder {
        path: path.clone(),
        profile: None,
        output: Default::default(),
    });
    fs::write(
        home.path().join("pinned.json"),
        serde_json::to_vec(&pinned).expect("json"),
    )
    .expect("pinned.json");
    let store = ProfileStore::new(home.path().join("profiles"));

    // `kept` does not exist: only the watch's word keeps it.
    let targets = app_targets(home.path(), &store, std::slice::from_ref(&kept));
    assert_eq!(targets.pinned, [kept, open]);
}

/// A watch thread on `targets`, stopped with `suspended`, whose changes come out of the
/// returned receiver, once what the OS reports while it starts is forgotten.
fn watcher(
    targets: impl Fn(&[PathBuf]) -> Targets + Send + 'static,
    suspended: bool,
) -> (Watcher, Receiver<Changes>) {
    let (tx, rx) = mpsc::channel();
    let watcher = Watcher::start(
        targets,
        move |changes| {
            let _ = tx.send(changes);
        },
        suspended,
    )
    .expect("watch thread");
    while rx.recv_timeout(Duration::from_millis(500)).is_ok() {}
    (watcher, rx)
}

/// The file of the profile package `id` in `folder`.
fn package(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.formwork-profile"))
}

#[test]
fn events_map_to_the_changes_of_each_kind() {
    let root = Path::new("/home");
    let places = places(root);
    let changes = |list: &[&str]| {
        let hits: Vec<Hit> = list
            .iter()
            .flat_map(|path| hits(&places, &root.join(path)))
            .collect();
        gather(&hits)
    };
    let all = changes(&[
        "profiles/corp.formwork-profile",
        "profiles/.corp.formwork-profile.tmp",
        "cache/previews/corp/fr/abc/1.png",
        "cache/previews/memo/theme/en/1.png",
        "specs/spec.md",
        "specs/2026/notes.md",
        "specs/.git/index",
        "specs/~$spec.docx",
        "config.json",
    ]);
    let ids = all.profiles.expect("profiles").ids;
    assert_eq!(ids, ["corp"]);
    let lang = |id: &str, lang: &str| PreviewChange {
        id: id.into(),
        lang: Some(lang.into()),
    };
    let previews = all.previews.expect("previews").previews;
    assert_eq!(previews, [lang("corp", "fr"), lang("memo", "en")]);
    let pinned = all.pinned.expect("pinned");
    assert_eq!(pinned.folders, [root.join("specs")]);
    assert_eq!(pinned.dirs, [root.join("specs"), root.join("specs/2026")]);
    assert_eq!(all.file.expect("file").path, root.join("specs/spec.md"));
    assert!(!all.resumed);

    // The folder itself: every profile.
    let whole = changes(&["profiles"]);
    assert_eq!(whole.profiles.expect("profiles").ids, Vec::<String>::new());
    assert_eq!(hits(&places, &root.join("config.json")), [Hit::Config]);

    // The open file's folder is inside a pinned folder: one watch covers both.
    assert_eq!(
        places.watch_list(),
        [
            (root.join("profiles"), RecursiveMode::NonRecursive),
            (root.to_path_buf(), RecursiveMode::NonRecursive),
            (root.join("cache/previews"), RecursiveMode::Recursive),
            (root.join("specs"), RecursiveMode::Recursive),
        ]
    );
}

#[test]
fn ended_own_writes_are_forgotten_once_their_grace_is_over() {
    let now = Instant::now();
    let own = |id, until| Own {
        id,
        writes: Writes::files([PathBuf::from("/work/out.docx")]),
        until,
    };
    let mut writes = OwnWrites {
        next: 3,
        list: vec![own(0, None), own(1, Some(now)), own(2, Some(now + GRACE))],
    };
    writes.prune(now + GRACE / 2);
    let ids: Vec<u64> = writes.list.iter().map(|own| own.id).collect();
    assert_eq!(ids, [0, 2], "running and in grace stay");
    writes.prune(now + GRACE * 2);
    assert_eq!(writes.list.len(), 1, "only the running write stays");
}

#[test]
fn an_own_write_covers_only_what_it_names() {
    let root = Path::new("/home");
    let places = places(root);
    let hit = |path: &str| hits(&places, &root.join(path)).remove(0);
    let corp = Writes::profile("corp");
    assert!(corp.covers(&hit("profiles/corp.formwork-profile")));
    assert!(corp.covers(&hit("cache/previews/corp/fr/abc/1.png")));
    assert!(corp.covers(&hit("profiles")));
    assert!(!corp.covers(&hit("profiles/memo.formwork-profile")));
    assert!(!corp.covers(&hit("cache/previews/memo/fr/abc/1.png")));
    assert!(!corp.covers(&hit("specs/spec.md")));

    let preview = Writes::preview("corp", "fr");
    assert!(preview.covers(&hit("cache/previews/corp/fr/abc/1.png")));
    assert!(preview.covers(&hit("cache/previews/corp")));
    assert!(!preview.covers(&hit("cache/previews/corp/en/abc/1.png")));
    assert!(!preview.covers(&hit("profiles/corp.formwork-profile")));

    let every = Writes::every_profile();
    assert!(every.covers(&hit("profiles/memo.formwork-profile")));
    assert!(every.covers(&hit("cache/previews")));
    assert!(!every.covers(&hit("specs/notes.md")));

    let files = Writes::files([root.join("specs/out.docx")]);
    assert!(files.covers(&hit("specs/out.docx")));
    assert!(!files.covers(&hit("specs/spec.md")));
    assert!(!files.covers(&hit("config.json")));
}

#[test]
fn a_write_gives_one_debounced_event_and_an_own_write_only_hides_its_own() {
    let dir = tempfile::tempdir().expect("temp dir");
    let profiles = dir.path().join("profiles");
    fs::create_dir(&profiles).expect("profile folder");
    let targets = Targets {
        profiles: Some(profiles.clone()),
        ..Targets::default()
    };
    let (_watcher, rx) = watcher(move |_: &[PathBuf]| targets.clone(), false);
    let ids = |rx: &Receiver<Changes>| {
        let changes = rx.recv_timeout(Duration::from_secs(5)).expect("an event");
        changes.profiles.expect("profiles").ids
    };

    fs::write(package(&profiles, "own-a"), "1").expect("write");
    fs::write(package(&profiles, "own-a"), "2").expect("write again");
    fs::write(package(&profiles, "own-b"), "1").expect("write another");
    assert_eq!(ids(&rx), ["own-a", "own-b"]);
    assert!(rx.recv_timeout(QUIET * 3).is_err(), "a second event");

    // An outside write of another profile while the app writes one: only it shows.
    {
        let _own = own_write(Writes::profile("own-a"));
        fs::write(package(&profiles, "own-a"), "3").expect("own write");
        fs::write(package(&profiles, "own-b"), "2").expect("outside write");
        assert_eq!(ids(&rx), ["own-b"]);
    }
    // Once the grace is over, the written profile's events pass again.
    thread::sleep(GRACE);
    fs::write(package(&profiles, "own-a"), "4").expect("outside write after");
    assert_eq!(ids(&rx), ["own-a"]);
}

#[test]
fn a_new_profile_folder_in_config_json_moves_the_watch() {
    let home = tempfile::tempdir().expect("temp dir");
    let home = home.path().to_path_buf();
    let (old, new) = (default_profiles_dir(&home), home.join("shared"));
    fs::create_dir(&old).expect("old folder");
    fs::create_dir(&new).expect("new folder");
    let targets = {
        let home = home.clone();
        move |_: &[PathBuf]| Targets {
            profiles: profiles_dir(&home).ok(),
            config: Some(home.join(CONFIG_FILE)),
            ..Targets::default()
        }
    };
    let (_watcher, rx) = watcher(targets, false);

    let config = Config {
        profiles_dir: Some(new.clone()),
        ..Config::default()
    };
    config.save(&home).expect("config");
    let changes = rx.recv_timeout(Duration::from_secs(5)).expect("an event");
    assert_eq!(
        changes.profiles.expect("profiles").ids,
        Vec::<String>::new()
    );

    fs::write(package(&old, "cfg-old"), "1").expect("write in the old folder");
    fs::write(package(&new, "cfg-new"), "1").expect("write in the new folder");
    let changes = rx.recv_timeout(Duration::from_secs(5)).expect("an event");
    assert_eq!(changes.profiles.expect("profiles").ids, ["cfg-new"]);
}

#[test]
fn a_suspended_or_paused_watch_holds_no_folder_until_it_starts_again() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("spec.md");
    fs::write(&file, "1").expect("open file");
    let config = dir.path().join(CONFIG_FILE);
    let targets = {
        let (profiles, config) = (dir.path().to_path_buf(), config.clone());
        move |_: &[PathBuf]| Targets {
            profiles: Some(profiles.clone()),
            config: Some(config.clone()),
            ..Targets::default()
        }
    };
    let (events, _rx) = mpsc::channel();
    // The window was minimized before the watch started.
    let mut watch = Watch {
        targets: &targets,
        events: &events,
        file: Some(file.clone()),
        places: Places::default(),
        list: WatchList::new(),
        os: None,
        paused: false,
        suspended: true,
        stamp: stamp(Some(&file)),
    };
    let mut pending = Vec::new();
    let watching = |watch: &Watch| watch.os.is_some() || !watch.list.is_empty();
    watch.start();
    assert!(!watching(&watch));

    // Suspended: nothing asks it to watch again, not a new target, a pause that ends, a
    // late event or a change of `config.json`.
    let (done, _answered) = mpsc::channel();
    let late = notify::Event::new(EventKind::Any).add_path(config.clone());
    for msg in [
        Msg::Retarget,
        Msg::Refresh,
        Msg::File(Some(file.clone())),
        Msg::Pause(done),
        Msg::Retarget,
        Msg::Event(Ok(late)),
        Msg::Suspend(true),
    ] {
        watch.handle(msg, &mut pending);
        assert!(!watching(&watch));
    }
    assert!(!watch.follow_config());
    assert!(!watching(&watch));
    pending.clear();

    // Shown: it watches and reads everything again.
    watch.handle(Msg::Suspend(false), &mut pending);
    assert!(watching(&watch));
    assert_eq!(
        gather(&pending),
        Changes {
            resumed: true,
            ..Changes::default()
        }
    );
    pending.clear();

    // Minimized again: the open file changed meanwhile comes with the resume.
    watch.handle(Msg::Suspend(true), &mut pending);
    assert!(!watching(&watch));
    fs::write(&file, "changed").expect("change meanwhile");
    watch.handle(Msg::Suspend(false), &mut pending);
    assert!(watching(&watch));
    let changes = gather(&pending);
    assert!(changes.resumed);
    assert_eq!(changes.file.expect("file").path, file);

    // Paused: stopped until a retarget.
    let (done, answered) = mpsc::channel();
    watch.handle(Msg::Pause(done), &mut pending);
    answered.try_recv().expect("an answer");
    assert!(!watching(&watch));
    watch.handle(Msg::Refresh, &mut pending);
    assert!(!watching(&watch));
    watch.handle(Msg::Retarget, &mut pending);
    assert!(watching(&watch));
}

#[test]
fn a_watch_started_suspended_gives_no_event_until_resumed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let profiles = dir.path().to_path_buf();
    let targets = {
        let profiles = profiles.clone();
        move |_: &[PathBuf]| Targets {
            profiles: Some(profiles.clone()),
            ..Targets::default()
        }
    };
    let (watcher, rx) = watcher(targets, true);
    fs::write(package(&profiles, "hidden"), "1").expect("write while suspended");
    assert!(
        rx.recv_timeout(QUIET * 3).is_err(),
        "an event while suspended"
    );

    watcher.suspend(false);
    let changes = rx.recv_timeout(Duration::from_secs(5)).expect("resumed");
    assert!(changes.resumed);
    fs::write(package(&profiles, "shown"), "1").expect("write once shown");
    let changes = rx.recv_timeout(Duration::from_secs(5)).expect("an event");
    assert_eq!(changes.profiles.expect("profiles").ids, ["shown"]);
}
