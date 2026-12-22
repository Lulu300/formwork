// Commands about the app itself: its language, version and updates.

import { Channel, invoke } from "@tauri-apps/api/core";

import type { Language } from "../i18n";

/** The OS language tag, e.g. `fr-FR`; empty when unknown. */
export const locale = () => invoke<string>("locale");

/** The screens a measuring tour visits (`FORMWORK_TOUR`); `null` in a normal run. */
export const tour = () => invoke<string | null>("tour");

/** Sets the language of the warnings and errors the commands return. */
export const setLanguage = (language: Language) => invoke<void>("set_language", { language });

/** The version of the app, e.g. `3.0.0`. */
export const appVersion = () => invoke<string>("app_version");

/** A newer version of Formwork (`updates::UpdateOffer`). */
export interface UpdateOffer {
  /** The new version, e.g. `4.6.1`. */
  version: string;
  /** Its release page, which says what is new. */
  notes_url: string;
  /** Whether the app installs it; else (Linux) the banner links to the release page. */
  installs: boolean;
}

/** Why an update failed (`updates::UpdateFailure`): `permission` when the app could not replace itself. */
export interface UpdateFailure {
  kind: "permission" | "other";
  /** What the updater reported, in English. */
  message: string;
}

/** Asks GitHub for the latest release: the newer version, or `null` when this one is the latest. */
export const checkUpdate = () => invoke<UpdateOffer | null>("check_update");

/**
 * A step of "Install and restart" (`updates::InstallStep`): the download, with its bytes
 * out of `total` when the server gives the size, then the install.
 */
export type InstallStep = { step: "download"; received: number; total: number | null } | { step: "install" };

/** Installs the version the last check found and restarts the app; `onStep` follows it. */
export function installUpdate(onStep: (step: InstallStep) => void): Promise<void> {
  const channel = new Channel<InstallStep>();
  channel.onmessage = onStep;
  return invoke<void>("install_update", { onStep: channel });
}

/** This start follows an update (`update_note::UpdateNote`). */
export interface UpdateNote {
  /** The version now running. */
  version: string;
  /** The version that ran before; `null` after 4.7.0, which did not record it. */
  previous: string | null;
}

/**
 * The note of an update, once per start, or `null`: with a note, the window comes to the
 * front. Never during a tour.
 */
export const updateNote = () => invoke<UpdateNote | null>("update_note");

/** Opens the release page of `version` in the browser. */
export const openReleasePage = (version: string) => invoke<void>("open_release_page", { version });
