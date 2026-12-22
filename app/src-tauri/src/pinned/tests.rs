//! Tests of the pinned folders: listing, statuses and the home snapshot.

use super::*;
use crate::history::{Entry as Conversion, FileState};
use formwork_ops::Format;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

fn pinned(path: &Path) -> PinnedFolder {
    PinnedFolder {
        path: path.to_path_buf(),
        profile: None,
        output: FolderOutput::default(),
    }
}

fn converted(input: &Path) -> Conversion {
    Conversion {
        input: input.to_path_buf(),
        time: 1,
        profile: "corp".into(),
        lang: "fr".into(),
        formats: vec![Format::Docx],
        output: input.with_extension("docx"),
        pdf: None,
        review: None,
        html: None,
        pdf_engine: None,
        theme: None,
        values: Default::default(),
        allow_missing: false,
        pdf_error: None,
        state: FileState::of(input).expect("input"),
    }
}

#[test]
fn pinned_folders_are_saved_and_read_back() {
    let home = tempfile::tempdir().expect("home");
    assert!(read(home.path()).is_empty());
    let folders = vec![
        pinned(Path::new("/work/notes")),
        PinnedFolder {
            path: "/nas/reports".into(),
            profile: Some(FolderProfile {
                id: "corp".into(),
                lang: Some("en".into()),
                theme: false,
            }),
            output: FolderOutput::Folder {
                path: "/nas/out".into(),
            },
        },
    ];
    json_file::write(&path(home.path()), &folders).expect("write");
    assert_eq!(read(home.path()), folders);
    // A built-in theme is marked; a profile keeps the file as 4.0 wrote it.
    let text = fs::read_to_string(path(home.path())).expect("file");
    assert!(!text.contains("theme"), "{text}");
    let theme: FolderProfile =
        serde_json::from_str(r#"{"id": "paper", "lang": null, "theme": true}"#).expect("JSON");
    assert!(theme.theme);
    // A folder saved without its settings takes the defaults.
    fs::write(path(home.path()), r#"[{"path": "/work/a"}]"#).expect("file");
    assert_eq!(read(home.path()), vec![pinned(Path::new("/work/a"))]);
}

#[test]
fn only_pinned_folders_and_their_subfolders_are_listed() {
    let folders = vec![pinned(Path::new("/work/notes"))];
    assert!(is_pinned(&folders, Path::new("/work/notes")));
    assert!(is_pinned(&folders, Path::new("/work/notes/2026/q4")));
    assert!(!is_pinned(&folders, Path::new("/work/notes-old")));
    assert!(!is_pinned(&folders, Path::new("/work")));
    assert!(!is_pinned(&folders, Path::new("/work/notes/../secrets")));
}

#[test]
fn a_listing_shows_one_level_of_folders_then_markdown_and_word_files() {
    let root = tempfile::tempdir().expect("root");
    let dir = root.path();
    for name in [
        "b.md",
        "A.docx",
        "c.markdown",
        "d.pdf",
        ".hidden.md",
        "~$lock.docx",
    ] {
        fs::write(dir.join(name), "x").expect("file");
    }
    for name in ["Zeta", "archive", ".git"] {
        fs::create_dir(dir.join(name)).expect("folder");
    }
    fs::write(dir.join("archive").join("deep.md"), "x").expect("deep");

    let listing = list(dir, &[], READ_TIMEOUT);
    assert_eq!(listing.access, Access::Available);
    let names: Vec<_> = listing
        .items
        .iter()
        .map(|item| item.name.as_str())
        .collect();
    assert_eq!(names, ["archive", "Zeta", "A.docx", "b.md", "c.markdown"]);
    assert!(listing.items[0].folder && listing.items[0].modified.is_some());

    // A subfolder is read only when asked for.
    let archive = list(&dir.join("archive"), &[], READ_TIMEOUT);
    assert_eq!(archive.items.len(), 1);
    assert_eq!(archive.items[0].name, "deep.md");
}

#[test]
fn a_listed_file_carries_its_last_conversion_and_status() {
    let root = tempfile::tempdir().expect("root");
    let file = root.path().join("a.md");
    fs::write(&file, "x").expect("file");
    fs::write(root.path().join("b.md"), "y").expect("file");
    let entries = vec![converted(&file)];

    let listing = list(root.path(), &entries, READ_TIMEOUT);
    let a = &listing.items[0];
    assert_eq!(
        a.conversion.as_ref().map(|recent| recent.status),
        Some(Status::UpToDate)
    );
    assert!(listing.items[1].conversion.is_none(), "never converted");

    fs::write(&file, "x, edited").expect("edit");
    let state = states(
        &[pinned(root.path())],
        &history::latest_by_input(&entries),
        READ_TIMEOUT,
    )
    .remove(0);
    assert_eq!(
        (state.access, state.files, state.modified),
        (Access::Available, 2, 1)
    );
}

#[test]
fn a_deeper_file_is_compared_with_the_disk_and_a_late_one_is_not() {
    let root = tempfile::tempdir().expect("root");
    fs::create_dir(root.path().join("sub")).expect("folder");
    let file = root.path().join("sub").join("a.md");
    fs::write(&file, "x").expect("file");
    let entries = vec![converted(&file)];
    fs::write(&file, "x, edited").expect("edit");
    let latest = history::latest_by_input(&entries);
    let reading = |folder: &Path| begin(folder, read_now);
    let count = |deadline| {
        let reading = wait(&reading(root.path()), READ_TIMEOUT);
        state(root.path(), reading, &latest, deadline).modified
    };
    assert_eq!(count(Instant::now() + READ_TIMEOUT), 1);
    assert_eq!(count(Instant::now()), 0, "no disk read after the deadline");
}

#[test]
fn a_folder_opens_without_reading_and_never_answers_for_a_full_reading() {
    let root = tempfile::tempdir().expect("root");
    fs::write(root.path().join("a.md"), "x").expect("file");
    let gone = root.path().join("unplugged");
    let dirs = [root.path().to_path_buf(), gone];
    assert_eq!(reachable(&dirs), [root.path().to_path_buf()]);
    // The full reading of the same folder still finds its file.
    let found = wait(&begin(root.path(), read_now), READ_TIMEOUT).expect("read");
    assert_eq!(found.len(), 1);
}

#[test]
fn an_unreachable_folder_shows_as_unavailable_not_empty() {
    let root = tempfile::tempdir().expect("root");
    let gone = root.path().join("unplugged");
    let listing = list(&gone, &[], READ_TIMEOUT);
    assert_eq!(listing.access, Access::Unreachable);
    let state = states(&[pinned(&gone)], &[], READ_TIMEOUT).remove(0);
    assert_eq!((state.access, state.files), (Access::Unreachable, 0));
}

static SLOW_READS: AtomicUsize = AtomicUsize::new(0);
static ANSWER: AtomicBool = AtomicBool::new(false);

/// A folder that answers only once `ANSWER` is set, e.g. a hung network volume.
fn slow(_: &Path) -> io::Result<Vec<Entry>> {
    SLOW_READS.fetch_add(1, Ordering::SeqCst);
    while !ANSWER.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(5));
    }
    Ok(Vec::new())
}

/// Waits until no reading of `dir` runs any more, at most 10 s.
fn wait_until_done(dir: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while RUNNING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .keys()
        .any(|(known, _)| known == dir)
    {
        assert!(Instant::now() < deadline, "the reading never ended");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_slow_folder_is_unreachable_and_read_once_at_a_time() {
    let dir = Path::new("/formwork-test/slow");
    let short = Duration::from_millis(20);
    assert_eq!(probe(dir, short, slow).err(), Some(Access::Unreachable));
    assert_eq!(probe(dir, short, slow).err(), Some(Access::Unreachable));
    assert_eq!(
        SLOW_READS.load(Ordering::SeqCst),
        1,
        "the second call joins the first"
    );
    // Once it answers, the reading ends; the next call reads it again.
    ANSWER.store(true, Ordering::SeqCst);
    wait_until_done(dir);
    assert!(probe(dir, Duration::from_secs(10), slow).is_ok());
    assert_eq!(SLOW_READS.load(Ordering::SeqCst), 2);
}

static HELD_GO: AtomicBool = AtomicBool::new(false);

fn held(_: &Path) -> io::Result<Vec<Entry>> {
    while !HELD_GO.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(2));
    }
    Ok(Vec::new())
}

#[test]
fn a_reading_is_forgotten_before_it_is_published() {
    let dir = Path::new("/formwork-test/held");
    let reading = begin(dir, held);
    // Holding `RUNNING` stands for a caller arriving as the reading lands.
    let running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    HELD_GO.store(true, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(150));
    assert!(
        reading.reading.lock().unwrap().is_none(),
        "published while still joinable"
    );
    drop(running);
    assert!(wait(&reading, Duration::from_secs(10)).is_ok());
    wait_until_done(dir);
}

#[test]
fn the_latest_conversion_names_the_source_of_a_shared_output() {
    let root = tempfile::tempdir().expect("root");
    let (old, new) = (root.path().join("a.md"), root.path().join("b.md"));
    fs::write(&old, "x").expect("a");
    fs::write(&new, "x").expect("b");
    let out = root.path().join("out.docx");
    fs::write(&out, "x").expect("out");
    let write = |input: &Path| Conversion {
        output: out.clone(),
        ..converted(input)
    };
    let entries = vec![write(&old), write(&new)];
    let listing = list(root.path(), &entries, READ_TIMEOUT);
    let item = listing.items.iter().find(|i| i.path == out).expect("out");
    assert_eq!(item.source.as_deref(), Some(new.as_path()));
}

#[test]
fn pinned_folders_are_read_at_the_same_time() {
    let root = tempfile::tempdir().expect("root");
    let folders: Vec<_> = ["a", "b", "c"]
        .iter()
        .map(|name| pinned(&root.path().join(name)))
        .collect();
    fs::create_dir(&folders[1].path).expect("folder");
    let found = states(&folders, &[], READ_TIMEOUT);
    let access: Vec<_> = found.iter().map(|state| state.access).collect();
    assert_eq!(
        access,
        [Access::Unreachable, Access::Available, Access::Unreachable]
    );
    assert_eq!(found[1].path, folders[1].path);
}
