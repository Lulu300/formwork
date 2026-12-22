use std::cell::{Cell, RefCell};

use super::*;

#[test]
fn config_defaults_when_missing_and_round_trips() {
    let home = tempfile::tempdir().unwrap();
    assert_eq!(Config::load(home.path()).unwrap(), Config::default());
    assert_eq!(
        profiles_dir(home.path()).unwrap(),
        home.path().join("profiles")
    );

    let chosen = home.path().join("shared");
    fs::create_dir(&chosen).unwrap();
    let config = Config {
        profiles_dir: Some(chosen.clone()),
        ..Config::default()
    };
    config.save(home.path()).unwrap();
    assert_eq!(Config::load(home.path()).unwrap(), config);
    assert_eq!(profiles_dir(home.path()).unwrap(), chosen);
}

#[test]
fn a_full_flush_refused_as_unsupported_falls_back_to_a_plain_one_and_only_then() {
    let unsupported = || Err(io::Error::from(io::ErrorKind::Unsupported));
    let other = || Err(io::Error::from(io::ErrorKind::PermissionDenied));
    // A full flush that works never asks for the plain one.
    assert!(flush_with(|| Ok(()), || panic!("no fallback needed")).unwrap());
    // Refused as unsupported (ENOTSUP on an SMB share): the plain flush replaces it.
    assert!(!flush_with(unsupported, || Ok(())).unwrap());
    // The plain flush failing too is an error.
    let failed = flush_with(unsupported, other).unwrap_err();
    assert_eq!(failed.kind(), io::ErrorKind::PermissionDenied);
    // Any other error from the full flush fails without a fallback.
    let failed = flush_with(other, || panic!("no fallback for this error")).unwrap_err();
    assert_eq!(failed.kind(), io::ErrorKind::PermissionDenied);
}

#[test]
fn a_replaced_file_reports_a_full_flush_on_a_local_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.bin");
    fs::write(&path, b"old").unwrap();
    let written = write_keeping_flushed(&path, &b"new"[..], None)
        .unwrap()
        .unwrap();
    assert!(written.full_flush);
    assert_eq!(fs::read(&path).unwrap(), b"new");
    // The plain `fsync` system call itself works on a regular file.
    #[cfg(unix)]
    plain_fsync(&fs::File::open(&path).unwrap()).unwrap();
}

#[test]
fn font_watch_defaults_and_unknown_keys_survive_a_save() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join(CONFIG_FILE), r#"{"future": 7}"#).unwrap();
    assert_eq!(font_watch(home.path()), (true, Vec::new()));

    let mut config = Config::load(home.path()).unwrap();
    config.font_folders = Some(vec!["/fonts".into()]);
    config.save(home.path()).unwrap();
    assert_eq!(font_watch(home.path()), (true, vec!["/fonts".into()]));
    let saved = fs::read_to_string(home.path().join(CONFIG_FILE)).unwrap();
    assert!(saved.contains("\"future\": 7"), "{saved}");
}

#[test]
fn an_unreachable_profile_folder_is_an_error_naming_it() {
    let home = tempfile::tempdir().unwrap();
    let gone = home.path().join("offline");
    Config {
        profiles_dir: Some(gone.clone()),
        ..Config::default()
    }
    .save(home.path())
    .unwrap();
    let error = profiles_dir(home.path()).unwrap_err().to_string();
    assert!(error.contains(&gone.display().to_string()), "{error}");
}

#[test]
fn a_broken_config_is_an_error_naming_it() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join(CONFIG_FILE), "{ not json").unwrap();
    let error = Config::load(home.path()).unwrap_err().to_string();
    assert!(error.contains(CONFIG_FILE), "{error}");
}

#[test]
fn atomic_write_replaces_the_file_and_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub/a.txt");
    write_atomic(&path, b"one").unwrap();
    write_atomic(&path, b"two").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"two");
    let names: Vec<_> = fs::read_dir(dir.path().join("sub"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["a.txt"]);
}

#[cfg(unix)]
#[test]
fn atomic_write_keeps_the_permissions_of_the_file_it_replaces_else_the_usual_ones() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let dir = tempfile::tempdir().unwrap();

    // A new file: what `fs::write` gives (0666 minus the umask), not always owner-only.
    // Under a umask of 077 both are 0600, so compare with `fs::write` only.
    let usual = dir.path().join("usual.txt");
    fs::write(&usual, "x").unwrap();
    let new = dir.path().join("new.txt");
    write_atomic(&new, b"x").unwrap();
    assert_eq!(mode(&new), mode(&usual));

    // A replaced file keeps its mode.
    let kept = dir.path().join("kept.txt");
    fs::write(&kept, "old").unwrap();
    fs::set_permissions(&kept, fs::Permissions::from_mode(0o640)).unwrap();
    write_atomic(&kept, b"new").unwrap();
    assert_eq!(mode(&kept), 0o640);
    assert_eq!(fs::read(&kept).unwrap(), b"new");
}

/// A file that another program holds is tried again, a bounded number of times, and
/// never once that program saved it; one refused for another reason fails at once.
#[test]
fn enc_06_a_held_file_is_tried_again_unless_it_was_saved() {
    /// Not a sharing violation: Windows gives it for a read-only file.
    const ACCESS_DENIED: i32 = 5;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.md");
    // Refuses with `code` this many times; the holder saves the file at the try `saved`.
    let replace = |code: i32, refusals: u32, saved: Option<u32>| {
        fs::write(&path, "old").unwrap();
        let (temp, ..) = stage(&path, &mut &b"new"[..], false).unwrap();
        let tries = Cell::new(0);
        let unchanged = |file: &Path| Ok(fs::read(file)? == b"old");
        let result = persist(temp, &path, Some(&unchanged), |temp, path| {
            tries.set(tries.get() + 1);
            if saved == Some(tries.get()) {
                fs::write(path, "saved")?;
            }
            if tries.get() <= refusals {
                return Err(io::Error::from_raw_os_error(code));
            }
            fs::rename(temp, path)
        });
        let result = result.map_err(|error| match error {
            Error::Io(error) => error.raw_os_error(),
            other => panic!("{other}"),
        });
        assert_eq!(names(dir.path()), ["doc.md"]);
        (result, tries.get(), fs::read_to_string(&path).unwrap())
    };
    let (held, for_good) = (SHARING_VIOLATION, u32::MAX);
    assert_eq!(replace(held, 3, None), (Ok(true), 4, "new".into()));
    assert_eq!(replace(held, 3, Some(2)), (Ok(false), 2, "saved".into()));
    assert_eq!(
        replace(held, for_good, None),
        (Err(Some(held)), TRIES, "old".into())
    );
    assert_eq!(
        replace(ACCESS_DENIED, for_good, None),
        (Err(Some(ACCESS_DENIED)), 1, "old".into())
    );
}

/// Windows replaces a file that is open for reading, says that a program holds one that
/// it does not share, keeps what that program saves, and refuses a read-only file as such.
#[cfg(windows)]
#[test]
fn enc_06_windows_tells_a_held_file_from_a_read_only_one() {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ_AND_WRITE: u32 = 3;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.md");
    let refusal = || match write_atomic(&path, b"new") {
        Err(Error::Io(error)) => error.raw_os_error(),
        other => panic!("{other:?}"),
    };
    fs::write(&path, "old").unwrap();
    let reader = fs::File::open(&path).unwrap();
    write_atomic(&path, b"read").unwrap();
    drop(reader);
    assert_eq!(fs::read(&path).unwrap(), b"read");

    let mut options = fs::OpenOptions::new();
    options.write(true).share_mode(SHARE_READ_AND_WRITE);
    let holder = RefCell::new(Some(options.open(&path).unwrap()));
    assert_eq!(refusal(), Some(SHARING_VIOLATION));
    // The holder saves the file and lets go before the second try.
    let compared = Cell::new(0);
    let unchanged = |file: &Path| {
        compared.set(compared.get() + 1);
        if compared.get() == 2 {
            io::Write::write_all(&mut holder.take().unwrap(), b"saved")?;
        }
        Ok(fs::read(file)? == b"read")
    };
    let written = write_keeping_flushed(&path, &b"new"[..], Some(&unchanged)).unwrap();
    assert!(written.is_none());
    assert_eq!(fs::read(&path).unwrap(), b"saved");

    let writable = fs::metadata(&path).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&path, read_only).unwrap();
    assert_eq!(refusal(), Some(5));
    fs::set_permissions(&path, writable).unwrap();
    assert_eq!(names(dir.path()), ["doc.md"]);
    assert_eq!(fs::read(&path).unwrap(), b"saved");
}

/// The names in `dir`, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The new bytes are complete beside the file before `unchanged` runs and before the file
/// is touched. A file with another name, on every platform (link count from
/// `GetFileInformationByHandle` on Windows), is then written in place, so both names
/// see them; a file alone is replaced. `unchanged` saying no leaves either alone.
#[test]
fn enc_06_guarded_writes_stage_beside_then_replace_or_copy_over_hard_links() {
    for linked in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.md");
        let other = dir.path().join("other.md");
        fs::write(&path, b"old and longer").unwrap();
        if linked {
            fs::hard_link(&path, &other).unwrap();
        }
        let before = names(dir.path());

        let refused = write_keeping_flushed(&path, &b"new"[..], Some(&|_| Ok(false))).unwrap();
        assert!(refused.is_none());
        assert_eq!(fs::read(&path).unwrap(), b"old and longer");
        assert_eq!(names(dir.path()), before);

        let staged = RefCell::new(None);
        let unchanged = |file: &Path| {
            if file != path {
                // The second time, on the replaced file.
                return Ok(fs::read(file)? == b"old and longer");
            }
            let temp = names(dir.path())
                .into_iter()
                .find(|name| name.starts_with(".formwork-"))
                .expect("the new bytes are staged beside the file");
            staged.replace(Some(fs::read(dir.path().join(temp)).unwrap()));
            assert_eq!(fs::read(&path).unwrap(), b"old and longer");
            Ok(true)
        };
        let kept = write_keeping_flushed(&path, &b"new"[..], Some(&unchanged)).unwrap();
        assert_eq!(kept.map(|written| written.lost), Some(Vec::new()));
        assert_eq!(staged.take().as_deref(), Some(&b"new"[..]));
        assert_eq!(fs::read(&path).unwrap(), b"new");
        if linked {
            assert_eq!(fs::read(&other).unwrap(), b"new");
        }
        assert_eq!(names(dir.path()), before);
    }
}

/// A replacement of `doc.md`, read as `old`, by `new`, through [`exchange`].
#[cfg(any(target_os = "linux", target_os = "macos"))]
struct Exchange {
    dir: tempfile::TempDir,
    path: PathBuf,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl Exchange {
    fn new() -> Self {
        let dir = tempfile::Builder::new()
            .prefix("formwork-")
            .tempdir()
            .unwrap();
        let path = dir.path().join("doc.md");
        fs::write(&path, "old").unwrap();
        Self { dir, path }
    }

    /// Saves `text` as an editor does: through a rename when `atomic`, else in place.
    fn save(&self, text: &str, atomic: bool) {
        if atomic {
            let saving = self.dir.path().join("saving");
            fs::write(&saving, text).unwrap();
            fs::rename(saving, &self.path).unwrap();
        } else {
            fs::write(&self.path, text).unwrap();
        }
    }

    fn run(&self, swap: impl Fn(&Path, &Path) -> io::Result<()>) -> Result<bool, Error> {
        self.compare(&|file| Ok(fs::read(file)? == b"old"), swap)
            .map(|written| written.is_some())
    }

    fn compare(
        &self,
        unchanged: &Unchanged<'_>,
        swap: impl Fn(&Path, &Path) -> io::Result<()>,
    ) -> Result<Option<Written>, Error> {
        let (temp, lost, full_flush) = stage(&self.path, &mut &b"new"[..], true).unwrap();
        let written = Written {
            lost,
            full_flush,
            left: None,
        };
        exchange(temp, &self.path, unchanged, swap, written)
    }

    /// The contents of `doc.md`, then of the other files: what a crash would leave now.
    fn contents(&self) -> Vec<String> {
        let mut names = names(self.dir.path());
        names.sort_by_key(|name| name != "doc.md");
        let read = |name| fs::read_to_string(self.dir.path().join(name)).unwrap();
        names.into_iter().map(read).collect()
    }
}

/// A save made after the last comparison, just before the swap, is put back, and every
/// step leaves both versions complete on disk, as a crash there would.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn enc_06_a_save_just_before_the_swap_is_put_back() {
    for saved in [None, Some(false), Some(true)] {
        let doc = Exchange::new();
        let steps = RefCell::new(Vec::new());
        let done = doc.run(|a, b| {
            if let (Some(atomic), true) = (saved, steps.borrow().is_empty()) {
                doc.save("saved", atomic);
            }
            steps.borrow_mut().push(doc.contents());
            swap(a, b)?;
            steps.borrow_mut().push(doc.contents());
            Ok(())
        });
        let steps = steps.into_inner();
        if saved.is_some() {
            assert!(!done.unwrap());
            let (theirs, ours) = (["saved", "new"], ["new", "saved"]);
            assert_eq!(steps, [theirs, ours, ours, theirs]);
            assert_eq!(doc.contents(), ["saved"]);
        } else {
            assert!(done.unwrap());
            assert_eq!(steps, [["old", "new"], ["new", "old"]]);
            assert_eq!(doc.contents(), ["new"]);
        }
    }
}

/// Only an APFS volume is asked for a swap on macOS: no other name, and none when the
/// question fails.
#[cfg(target_os = "macos")]
#[test]
fn enc_06_macos_swaps_on_apfs_only() {
    let named = |name: &str| {
        let mut field = [0; 16];
        for (to, from) in field.iter_mut().zip(name.bytes()) {
            *to = from.cast_signed();
        }
        is_apfs(Ok(field))
    };
    assert!(named("apfs"));
    for other in ["", "msdos", "exfat", "hfs", "smbfs", "nfs", "apfs2", "ntfs"] {
        assert!(!named(other), "{other}");
    }
    assert!(!is_apfs(Err(rustix::io::Errno::IO)));
    assert!(!known_to_swap(Path::new("/formwork-no-such-file")));
}

/// Only the errors that say the file system cannot swap lead to the plain rename; any
/// other leaves the file as it is and is reported.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn enc_06_only_a_file_system_without_a_swap_gets_the_plain_rename() {
    use rustix::io::Errno;
    let linux = cfg!(target_os = "linux");
    for (code, renamed) in [
        (Errno::NOTSUP, true),
        (Errno::NOSYS, true),
        (Errno::INVAL, linux),
        (Errno::XDEV, linux),
        (Errno::IO, false),
        (Errno::DQUOT, false),
        (Errno::PERM, false),
    ] {
        let doc = Exchange::new();
        let done = doc.run(|_, _| Err(code.into()));
        if renamed {
            assert!(done.unwrap());
            assert_eq!(doc.contents(), ["new"]);
        } else {
            let Err(Error::Io(error)) = done else {
                panic!("{code} is reported");
            };
            assert_eq!(error.raw_os_error(), Some(code.raw_os_error()));
            assert_eq!(doc.contents(), ["old"]);
        }
    }
}

/// A file removed just before the swap is left removed, as one removed earlier.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn enc_06_a_file_removed_just_before_the_swap_is_not_made_again() {
    let doc = Exchange::new();
    let done = doc.run(|a, b| {
        fs::remove_file(b)?;
        swap(a, b)
    });
    assert!(!done.unwrap());
    assert_eq!(doc.contents(), [""; 0]);
}

/// How a replacement goes wrong, and what is left.
#[cfg(any(target_os = "linux", target_os = "macos"))]
struct Mishap {
    /// The second comparison.
    compare: fn(&Exchange, &Path) -> io::Result<bool>,
    /// The swap, given its number, from 1.
    swap: fn(&Exchange, u32, &Path, &Path) -> io::Result<()>,
    /// The key of the error, `None` for the system's own.
    key: Option<&'static str>,
    /// The contents of `doc.md`, if it is there, then of the temporary file.
    left: &'static [&'static str],
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl Mishap {
    /// Replaces a file and checks what is left. The error names the file, and the
    /// temporary one only if it is there; its text is returned.
    fn check(&self) -> String {
        let doc = Exchange::new();
        let calls = RefCell::new(0);
        let error = doc
            .compare(&|file| (self.compare)(&doc, file), |a, b| {
                *calls.borrow_mut() += 1;
                (self.swap)(&doc, *calls.borrow(), a, b)
            })
            .unwrap_err();
        let text = error.to_string();
        assert_eq!(doc.contents(), self.left, "{text}");
        let key = match &error {
            Error::Usage(text) => Some(text.key()),
            _ => None,
        };
        assert_eq!(key, self.key, "{text}");
        assert_eq!(text.contains("doc.md"), key.is_some(), "{text}");
        let there = names(doc.dir.path());
        let kept = there.iter().any(|name| name.starts_with(".formwork-"));
        assert_eq!(text.contains(".formwork-"), kept, "{text}");
        text
    }
}

/// A comparison that fails after the swap puts the file back and gives its own error,
/// also when the file cannot be put back: both versions then stay, and are named.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn enc_06_a_comparison_that_fails_after_the_swap_reports_its_own_error() {
    use rustix::io::Errno;
    let unreadable = |_: &Exchange, _: &Path| Err(Errno::IO.into());
    let put_back = Mishap {
        compare: unreadable,
        swap: |_, _, a, b| swap(a, b),
        key: None,
        left: &["old"],
    };
    let refused_back = Mishap {
        compare: unreadable,
        swap: |_, call, a, b| match call {
            1 => swap(a, b),
            _ => Err(Errno::ACCESS.into()),
        },
        key: Some("usage.save-set-aside"),
        left: &["new", "old"],
    };
    for mishap in [put_back, refused_back] {
        let text = mishap.check();
        assert!(
            text.contains(&io::Error::from(Errno::IO).to_string()),
            "{text}"
        );
    }
}

/// Whatever goes wrong around the swap, no version but Formwork's own is removed.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn enc_06_an_error_around_the_swap_keeps_and_names_the_files_that_are_there() {
    use rustix::io::Errno;
    let mishaps = [
        // A save that cannot be put back.
        Mishap {
            compare: |_, _| Ok(false),
            swap: |_, call, a, b| match call {
                1 => swap(a, b),
                _ => Err(Errno::ACCESS.into()),
            },
            key: Some("usage.save-set-aside"),
            left: &["new", "old"],
        },
        // The swap took effect, yet reports an error.
        Mishap {
            compare: |_, _| Ok(true),
            swap: |_, _, a, b| swap(a, b).and(Err(Errno::IO.into())),
            key: Some("usage.save-set-aside"),
            left: &["new", "old"],
        },
        // A second save between the two swaps, as long as the new bytes, through a
        // rename or in place.
        Mishap {
            compare: |doc, _| {
                doc.save("2nd", true);
                Ok(false)
            },
            swap: |_, _, a, b| swap(a, b),
            key: Some("usage.two-saves"),
            left: &["old", "2nd"],
        },
        Mishap {
            compare: |doc, _| {
                doc.save("2nd", false);
                Ok(false)
            },
            swap: |_, _, a, b| swap(a, b),
            key: Some("usage.two-saves"),
            left: &["old", "2nd"],
        },
        // That second save holds the very bytes of the new version.
        Mishap {
            compare: |doc, _| {
                doc.save("new", true);
                Ok(false)
            },
            swap: |_, _, a, b| swap(a, b),
            key: Some("usage.two-saves"),
            left: &["old", "new"],
        },
        Mishap {
            compare: |doc, _| {
                doc.save("new", false);
                // Later, whatever the clock of the file system.
                let later = std::time::SystemTime::now() + std::time::Duration::from_secs(2);
                let file = fs::OpenOptions::new().write(true).open(&doc.path)?;
                file.set_modified(later).map(|()| false)
            },
            swap: |_, _, a, b| swap(a, b),
            key: Some("usage.two-saves"),
            left: &["old", "new"],
        },
        // The file is removed between the two swaps.
        Mishap {
            compare: |doc, _| fs::remove_file(&doc.path).map(|()| false),
            swap: |_, _, a, b| swap(a, b),
            key: Some("usage.only-copy"),
            left: &["old"],
        },
        // The replaced file is removed by another program.
        Mishap {
            compare: |_, replaced| fs::remove_file(replaced).map(|()| false),
            swap: |_, _, a, b| swap(a, b),
            key: Some("usage.replaced-gone"),
            left: &["new"],
        },
    ];
    for mishap in mishaps {
        mishap.check();
    }
}

/// A replaced file that cannot be removed is named, here with a folder in its place, as
/// permissions do not stop root.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn enc_06_a_replaced_file_that_cannot_be_removed_is_named() {
    let doc = Exchange::new();
    let blocked = |file: &Path| {
        fs::remove_file(file)?;
        fs::create_dir(file)?;
        Ok(true)
    };
    let left = doc.compare(&blocked, swap).unwrap().unwrap().left.unwrap();
    assert!(left.is_dir());
    assert_eq!(fs::read(&doc.path).unwrap(), b"new");
    // Removed by another program: nothing is left to name.
    let doc = Exchange::new();
    let removed = |file: &Path| fs::remove_file(file).map(|()| true);
    assert_eq!(doc.compare(&removed, swap).unwrap().unwrap().left, None);
}
