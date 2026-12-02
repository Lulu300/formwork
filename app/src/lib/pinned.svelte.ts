// The pinned folders of the home page (D20), shared by the folder column, the Settings
// Home section and the delete-profile window: each folder with its profile and output,
// and its state (reachable, files, files modified since their conversion).

import * as api from "./api";
import { fileName } from "./convert";
import { t } from "./i18n/current.svelte";
import { builtInThemes, findTheme } from "./parts.svelte";
import { profileList, profileUsers } from "./profiles.svelte";
import { appSettings } from "./settings.svelte";
import { type OpenOptions, openFile, reconvertFile } from "./convert";
import { folderHolding, folderProfile, openOptions, withPinned } from "./screens/home/home";
import { showFailure } from "./screens/settings/save.svelte";
import { showToast } from "./ui/toasts.svelte";

/** The pinned folders in column order, and the state of each by path. */
export const pinned = $state<{ folders: api.PinnedFolder[]; states: Record<string, api.FolderState> }>({
  folders: [],
  states: {},
});

/** The name a pinned folder shows: its last path component. */
export const folderName = (path: string) => fileName(path.replace(/[\\/]+$/, "")) || path;

/** Reads the pinned folders and their states again, e.g. when the window gets the focus. */
export async function reloadPinned(): Promise<void> {
  pinned.folders = await api.pinnedFolders();
  await reloadStates();
}

/** Reads the state of each pinned folder again: reachable, files, modified files. */
export async function reloadStates(): Promise<void> {
  const states = await api.pinnedStates();
  pinned.states = Object.fromEntries(states.map((state) => [state.path, state]));
}

async function save(folders: api.PinnedFolder[]): Promise<void> {
  await api.savePinnedFolders(folders);
  pinned.folders = folders;
  await reloadStates();
}

/** Pins a folder, or changes the profile and output of a pinned one. */
export function pinFolder(folder: api.PinnedFolder): Promise<void> {
  return save(withPinned(pinned.folders, folder));
}

/** Removes a folder from the column, with "Undo" in a message. */
export async function unpinFolder(path: string): Promise<void> {
  const before = $state.snapshot(pinned.folders);
  await save(before.filter((folder) => folder.path !== path));
  showToast({
    message: t("home.unpinned", { name: folderName(path) }),
    actions: [{ label: t("home.undo"), run: () => void save(before).catch(showFailure) }],
  });
}

/** The profile a file takes when nothing else names one: the Settings default, else the built-in `default`. */
export const defaultProfileId = () => appSettings.settings.default_profile ?? "default";

/** The ids of the listed profiles and of the built-in themes, which a pinned folder may name. */
function choices(): [profiles: string[], themes: string[]] {
  return [profileList.profiles.map((profile) => profile.id), builtInThemes().map((theme) => theme.id)];
}

/** How a file of the home page opens: with the profile and output of the pinned folder holding it. */
function homeOptions(path: string): OpenOptions {
  const holder = folderHolding(pinned.folders, path);
  return openOptions(holder, ...choices());
}

/** Opens a file from the home page, with the profile and output of the pinned folder holding it. */
export function openFromHome(path: string): Promise<void> {
  return openFile(path, homeOptions(path));
}

/**
 * Converts a file of the home page again ("Convert again"), where the output of the pinned
 * folder holding it is the default one.
 */
export function reconvertFromHome(conversion: api.Conversion): void {
  reconvertFile(conversion, homeOptions(conversion.input));
}

/** The profile a pinned folder gives its files; `null` for the default profile. */
export function profileOf(folder: api.PinnedFolder): api.FolderProfile | null {
  return folderProfile(folder, ...choices());
}

/** How the home page names a built-in theme: its name, and in the tooltip what it is. */
export function themeLabel(id: string): { name: string; title: string } {
  const name = findTheme(id)?.name ?? id;
  return { name, title: `${name} · ${t("work.builtInTheme")}` };
}

// The delete-profile window (WP-40) names the pinned folders that use the profile. Once
// the profile is gone they use the default profile (`profileOf`), and the folder keeps
// the id in case the profile comes back.
profileUsers.pinnedFolders = async (id) => {
  if (pinned.folders.length === 0) pinned.folders = await api.pinnedFolders();
  return pinned.folders
    .filter((folder) => folder.profile?.id === id && !folder.profile.theme)
    .map((folder) => folderName(folder.path));
};
