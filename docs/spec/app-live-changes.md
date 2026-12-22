# 14. Desktop app: live changes

The app follows what the CLI, the MCP server or another window writes, without a restart and without polling.

## Watch

One thread waits on the OS file events (`notify`: FSEvents, inotify, ReadDirectoryChangesW) of the profile folder, the preview cache (`cache/previews/`), the pinned folders, the file open on the work screen and `config.json`. It costs nothing while nothing changes.

- Once 300 ms pass without a new event (at most 2 s while events keep coming), it sends the window one event per kind of change.
- The app reloads after its own writes, so each write names what it touches (profile ids, preview variants, files), and events about it are left out while it writes and for 500 ms after. An outside change to another profile or file meanwhile still shows.
- After "Change…" of the profile folder, or a new `profiles_dir` in `config.json` (`formwork profile dir --set`), the new folder is watched and every profile is read again.

The events, which `app/src-tauri/src/watch/mod.rs` documents:

| Event | Meaning |
|---|---|
| `watch:profiles` `{ ids }` | The profiles whose package was added, changed or removed. Empty when the whole folder may have changed or the profile folder moved |
| `watch:previews` `{ previews: [{ id, lang }] }` | The variants whose cached Word or theme pages changed, `lang` `null` for every language. Empty when the whole cache may have changed |
| `watch:pinned` `{ folders, dirs }` | The pinned folders where something changed, and the folders under them whose listing changed. `dirs` is empty past 50: read every level again. Hidden files and folders and Word lock files do not count |
| `watch:file` `{ path, exists }` | The open file (`watch_open_file`) was written, replaced or removed |
| `watch:resumed` | The watch started again after it stopped (Windows, the window shown again). The window reads everything again, as on focus |

## What follows

- **Lists.** The Profiles list and its covers, the preview images, the picker, "Most used", the organization filter and the Settings default profile follow at once. Only the profiles that changed read their images again, and the old images stay on screen until the new ones are read. Images live in a folder named from their content, so new ones never show from an old cache. A default profile removed elsewhere falls back to `default`, and comes back with the profile.
- **Profile editor.** It reloads a profile changed elsewhere in place when nothing is unsaved. With unsaved changes it keeps them and shows "This profile was changed elsewhere" with "Reload", and saving over a profile that is newer on disk asks first. A profile removed elsewhere closes the editor when nothing is unsaved; else the editor stays, with a banner.
- **Work screen.** It reads the open Markdown file again when it changes on disk. The fields the user typed in keep their values, the others take the file's new ones, and a file that is gone says so. A change of the chosen profile reloads the form.
- **Home page.** It reads the pinned folders and their lists again on `watch:pinned`.

## Focus, the fallback

The profile list, and the lists and badges of the home page, are read again when the window gets the focus. The home page also reads them when the Convert tab shows it again, one reading of each at a time. This covers what gives no events: a profile folder or pinned folder on a network share changed by another computer, and a folder that did not answer within 4 s when the watch started, which is not watched until a focus finds it answering. The preview cache relies on events alone.

A focus must cost little:

- One listener serves every screen. The folders already watched are not probed again. The others are only opened (no file is read nor `stat`ed), at the same time and within the same 4 s.
- The profile list is read again only when the profile folder changed (file names, modification times and sizes), and replaces the list in the window only when a profile changed.
- The home page reads its lists once. A file at the top level of a pinned folder is compared with the listing already read; a deeper one is read from the disk only within the 4 s. Choosing another place in the folder column reads that place's listing, not the lists again.

## Windows

A watched folder stays open there, which blocks renaming its parent or ejecting its drive. The watch stops while the window is minimized or hidden, and starts again when it shows, with `watch:resumed`, and `watch:file` when the open file changed meanwhile. It lets go of a drive as soon as Windows asks to eject it, and watches it again if the eject fails, or on a focus once the drive is back. While the window shows, renaming or deleting the parent of a watched folder may still be refused.
