//! Theme previews and gallery tiles: their cache, their helper and its cancellation.

#[cfg(unix)]
use std::path::PathBuf;

#[cfg(unix)]
use formwork_ops::{Error, ProfileStore};
use formwork_ops::{remove_theme, set_theme};

use crate::common::{CORP, Home};
#[cfg(unix)]
use crate::themes::running;
use crate::themes::{PNG, acme, key};

#[test]
fn theme_previews_are_never_stored_and_word_previews_leave_their_cache_alone() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    // Without the CLI that compiles it, nothing is rendered nor stored.
    let error = formwork_ops::render_theme_preview(&store, home.root(), "acme", None, None);
    assert_eq!(key(error), "pdf.failed");
    assert!(store.load("acme").unwrap().previews.is_empty());
    assert_eq!(
        key(formwork_ops::render_theme_preview(
            &store,
            home.root(),
            CORP,
            None,
            None
        )),
        "usage.no-theme"
    );
    // A theme preview in the cache stays when the Word previews of the profile are shown.
    let cached = home
        .root()
        .join("cache/previews/acme/theme/fr/0123456789abcdef");
    std::fs::create_dir_all(&cached).unwrap();
    std::fs::write(cached.join("1.png"), PNG).unwrap();
    formwork_ops::preview_files(&store, home.root(), "acme", None).unwrap();
    assert!(cached.join("1.png").is_file());
}

#[test]
fn n7_theme_previews_of_a_removed_language_or_theme_go() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let cache = home.root().join("cache/previews/acme/theme");
    for lang in ["fr", "en", "de"] {
        std::fs::create_dir_all(cache.join(lang).join("key")).unwrap();
    }
    formwork_ops::preview_files(&store, home.root(), "acme", None).unwrap();
    assert!(cache.join("fr").is_dir() && cache.join("en").is_dir());
    assert!(!cache.join("de").exists(), "no such language");
    set_theme(&store, CORP, Some("memo".parse().unwrap()), None).unwrap();
    let corp = home
        .root()
        .join("cache/previews")
        .join(CORP)
        .join("theme/en");
    std::fs::create_dir_all(&corp).unwrap();
    remove_theme(&store, CORP).unwrap();
    formwork_ops::preview_files(&store, home.root(), CORP, None).unwrap();
    assert!(!corp.exists(), "no theme part");
}

/// The gallery's tiles of every theme go through one run of the helper, which gets one job
/// per theme and draws each tile at the width asked; no store is involved.
#[cfg(unix)]
#[test]
fn the_gallery_tiles_of_all_themes_are_drawn_by_one_helper_run() {
    use std::os::unix::fs::PermissionsExt;

    let home = Home::new();
    let runs = home.root().join("runs");
    let request = home.root().join("request.json");
    let cli = home.root().join("formwork");
    let page = home.root().join("page.png");
    std::fs::write(&page, PNG).unwrap();
    let themes: Vec<formwork_ops::ThemeId> = formwork_ops::BUILT_IN_THEMES
        .iter()
        .map(|theme| theme.id.parse().unwrap())
        .collect();
    // A helper that counts its runs, keeps its request, and answers each job in turn.
    let mut script = format!(
        "#!/bin/sh\nrequest=$(cat)\nprintf '%s' \"$request\" > '{}'\n\
         folder=$(printf '%s' \"$request\" | sed -n 's/.*\"folder\":\"\\([^\"]*\\)\".*/\\1/p')\n\
         echo run >> '{}'\n\
         echo '{{\"protocol\":{},\"version\":\"{}\"}}'\n",
        request.display(),
        runs.display(),
        formwork_ops::theme_pdf::PROTOCOL,
        env!("CARGO_PKG_VERSION"),
    );
    for n in 0..themes.len() {
        script.push_str(&format!(
            "cp '{}' \"$folder/made-{n}-0\"\necho '{{\"rendered\":{{\"files\":1,\"pages\":1,\"missing_fonts\":[]}}}}'\n",
            page.display()
        ));
    }
    std::fs::write(&cli, script).unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();

    let tiles = formwork_ops::theme_pdf::render_gallery_tiles(
        &themes,
        "en",
        280,
        Some(&cli),
        &formwork_ops::Cancel::default(),
    );
    assert_eq!(tiles.len(), themes.len());
    assert!(tiles.iter().all(|tile| tile.as_deref().ok() == Some(PNG)));
    assert_eq!(std::fs::read_to_string(&runs).unwrap(), "run\n");
    // One job per theme, each page drawn once at a width of 280 px (about 34 ppi per cm).
    let request: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&request).unwrap()).unwrap();
    let jobs = request["jobs"].as_array().unwrap();
    assert_eq!(jobs.len(), themes.len());
    let ppi = jobs[0]["render"]["png"]["ppi"].as_f64().unwrap();
    assert!((ppi - 280.0 / (210.0 / 25.4)).abs() < 0.01, "{ppi}");
    assert_eq!(jobs[0]["render"]["png"]["pages"], 1);
}

/// Runs `render` while a fake helper that tells its pid and then waits is the CLI, cancels
#[cfg(unix)]
#[test]
fn a_theme_preview_rendered_before_shows_again_from_the_zip_directories_alone() {
    use std::os::unix::fs::PermissionsExt;

    let home = Home::new();
    let store = home.store();
    acme(&store);
    let mut package = store.load("acme").unwrap();
    package.theme_files.insert(
        "theme/logo.svg".into(),
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".repeat(9),
    );
    package
        .unknown_files
        .insert("notes.txt".into(), b"kept as it is".repeat(9));
    store.save(&package).unwrap();
    // A helper that counts its runs and draws one page, a copy of `page`, into the
    // exchange folder its request names.
    let runs = home.root().join("runs");
    let cli = home.root().join("formwork");
    let page = home.root().join("page.png");
    std::fs::write(&page, PNG).unwrap();
    let script = format!(
        "#!/bin/sh\nfolder=$(sed -n 's/.*\"folder\":\"\\([^\"]*\\)\".*/\\1/p')\n\
         echo run >> '{}'\ncp '{}' \"$folder/made-0-0\"\n\
         echo '{{\"protocol\":{},\"version\":\"{}\"}}'\n\
         echo '{{\"rendered\":{{\"files\":1,\"pages\":1,\"missing_fonts\":[]}}}}'\n",
        runs.display(),
        page.display(),
        formwork_ops::theme_pdf::PROTOCOL,
        env!("CARGO_PKG_VERSION"),
    );
    std::fs::write(&cli, script).unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    let render = || {
        let cancel = formwork_ops::Cancel::default();
        formwork_ops::render_theme_pages(&store, home.root(), "acme", None, Some(&cli), 1, &cancel)
            .unwrap()
    };
    let first = render();
    assert_eq!(first.value.files.len(), 1);
    // Damaged where only a whole read looks: a load fails, the render made before shows.
    let file = store.dir().unwrap().join("acme.formwork-profile");
    for entry in ["theme/logo.svg", "notes.txt"] {
        crate::previews::damage(&file, entry);
    }
    assert!(store.load("acme").is_err());
    assert_eq!(render(), first);
    assert_eq!(std::fs::read_to_string(&runs).unwrap(), "run\n");
}

/// it once the helper started, and checks that the helper is killed and that no file
/// named `cached` (the render's cache entry) was kept.
#[cfg(unix)]
fn cancelled_render_kills_its_helper(
    cached: &str,
    render: impl FnOnce(
        &ProfileStore,
        &std::path::Path,
        &std::path::Path,
        &formwork_ops::Cancel,
    ) -> Result<(), Error>
    + Send,
) {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    let home = Home::new();
    let store = home.store();
    acme(&store);
    let started = home.root().join("helper.pid");
    let cli = home.root().join("formwork");
    std::fs::write(
        &cli,
        format!(
            "#!/bin/sh\necho $$ > '{}'\nexec sleep 60\n",
            started.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();

    let cancel = formwork_ops::Cancel::default();
    let outcome = std::thread::scope(|scope| {
        let run = scope.spawn(|| render(&store, home.root(), &cli, &cancel));
        let deadline = Instant::now() + Duration::from_secs(10);
        while !std::fs::read_to_string(&started).is_ok_and(|pid| !pid.trim().is_empty()) {
            assert!(Instant::now() < deadline, "the helper never started");
            std::thread::sleep(Duration::from_millis(10));
        }
        cancel.cancel();
        run.join().unwrap()
    });
    assert!(formwork_ops::Cancel::caused(&outcome.unwrap_err()));
    let pid = std::fs::read_to_string(&started).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while running(pid.trim()) {
        assert!(Instant::now() < deadline, "the helper was not killed");
        std::thread::sleep(Duration::from_millis(10));
    }
    let kept = files_under(&home.root().join("cache/previews/acme"));
    assert!(!kept.iter().any(|path| path.ends_with(cached)), "{kept:?}");
}

/// The files anywhere under `folder`, none when it does not exist.
#[cfg(unix)]
fn files_under(folder: &std::path::Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .flat_map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => files_under(&entry.path()),
            _ => vec![entry.path()],
        })
        .collect()
}

#[cfg(unix)]
#[test]
fn a_cancelled_theme_render_kills_its_helper_and_fails_quietly() {
    cancelled_render_kills_its_helper("render.json", |store, home, cli, cancel| {
        formwork_ops::render_theme_pages(store, home, "acme", None, Some(cli), 1, cancel).map(drop)
    });
}

#[cfg(unix)]
#[test]
fn a_cancelled_web_page_render_kills_its_helper_and_is_never_cached() {
    cancelled_render_kills_its_helper("page.html", |store, home, cli, cancel| {
        formwork_ops::render_theme_page_cached(store, home, "acme", None, Some(cli), cancel)
            .map(drop)
    });
}
