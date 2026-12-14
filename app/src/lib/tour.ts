// A tour with no one at the keyboard, which `FORMWORK_TOUR` starts. Only that variable
// starts it, and a normal run never loads this module.
// - Measuring (`scripts/app-memory.sh --tour`): it walks the app's own navigation through
//   the screens it names, then goes back to the home page.
// - Screenshots (`scripts/app-screenshots.sh`): `show:<screen>` goes to one screen and stays.

import type * as api from "./api";
import { history } from "./history.svelte";
import { t } from "./i18n/current.svelte";
import { nav } from "./nav.svelte";
import { pinned } from "./pinned.svelte";
import { profileList } from "./profiles.svelte";
import { homeView } from "./screens/home/view.svelte";
import { openSettingsAt } from "./screens/settings/help.svelte";
import { SECTIONS } from "./screens/settings/sections";
import { updates } from "./updates.svelte";
import { loadReleases } from "./whats-new";
import { closeFile, openFile, useProfile, work } from "./work.svelte";

const pause = (seconds = 3) => new Promise((done) => setTimeout(done, seconds * 1000));
const click = (selector: string, index = 0) => document.querySelectorAll<HTMLElement>(selector)[index]?.click();

/** The newest version of the what's-new file, for the update screens. */
const newestRelease = async () => (await loadReleases("en"))[0]?.version ?? "0.0.0";

const hasTemplate = (profile: api.ProfileFamily) =>
  Object.values(profile.variants).some((variant) => variant.template);

/** A theme-only profile, for the theme screens; else one with a theme, else the first one. */
const themed = () =>
  profileList.profiles.find((profile) => profile.theme && !hasTemplate(profile)) ??
  profileList.profiles.find((profile) => profile.theme) ??
  profileList.profiles[0];

/** A profile with a Word template, for the Word screens; else the first one. */
const word = () => profileList.profiles.find(hasTemplate) ?? profileList.profiles[0];

const STEPS: Record<string, () => Promise<void>> = {
  async convert() {
    nav.showTab("convert");
    homeView.place = pinned.folders[0]?.path ?? null;
    await pause();
    homeView.place = null;
    if (history.recents[0]) await openFile(history.recents[0].input);
    await pause();
    useProfile({ id: profileList.profiles[0]?.id ?? "default", lang: "en", reason: "picked" });
    await pause();
    closeFile();
  },
  async profiles() {
    nav.showTab("profiles");
    await pause(5);
    click("article.card .actions button");
    await pause(5);
    document.querySelector<HTMLDialogElement>("dialog[open]")?.close();
    await nav.push({ name: "profile", id: themed().id }, "profiles");
    await pause();
    click(".rail .section", document.querySelectorAll(".rail .section").length - 1);
    await pause(8);
    click(".modes [role=radio]", 1);
    await pause(5);
    click(".fonts .trigger");
    await pause(2);
    click(".fonts .trigger");
    await nav.back("profiles");
  },
  // The three steps below measure what a heavy view leaves behind: each opens it, waits for
  // it to fill, closes it and goes back to the list.
  /** `fonts`: opens each font menu of the Appearance section (the OS font list) and closes it. */
  async fonts() {
    await editor(themed().id, "appearance");
    await pause(6);
    for (let slot = 0; slot < 3; slot += 1) {
      click(".fonts .trigger", slot);
      await pause(2);
      click(".fonts .trigger", slot);
      await pause(1);
    }
    await nav.back("profiles");
  },
  /** `preview`: opens the preview window of the first three profiles of the list, one after the other. */
  async preview() {
    nav.showTab("profiles");
    await pause(4);
    for (let card = 0; card < 3; card += 1) {
      document.querySelectorAll("article.card")[card]?.querySelector<HTMLElement>(".actions button")?.click();
      await pause(4);
      document.querySelector<HTMLDialogElement>("dialog[open]")?.close();
      await pause(1);
    }
  },
  /** `page`: shows the web page preview of the Appearance section for a while. */
  async page() {
    await editor(themed().id, "appearance");
    await pause(4);
    click(".modes [role=radio]", 1);
    await pause(10);
    await nav.back("profiles");
  },
  async settings() {
    for (const section of SECTIONS) {
      openSettingsAt(section);
      await pause(2);
    }
  },
};

/** Opens the most recent Markdown file in the profile picker. */
async function openRecent(): Promise<void> {
  const file = history.recents.find((conversion) => conversion.input.endsWith(".md")) ?? history.recents[0];
  if (file) await openFile(file.input);
}

/** Opens the profile editor on the section `section` of `profile`'s id. */
async function editor(id: string, section: string): Promise<void> {
  nav.showTab("profiles");
  await nav.push({ name: "profile", id }, "profiles");
  await pause(1);
  click(`.rail [data-section="${section}"]`);
}

/**
 * The screens a screenshot shows, by name: the Convert home page, a pinned folder, the
 * profile picker, the work screen of a profile or of a built-in theme, the Profiles list
 * and a preview window, each section of the editor (`editor-<section>`, `-theme` for the
 * theme-only profile, `editor-layout-end` for the end of Layout, `editor-layout-body` for
 * its body text and images), the bake window, the theme words window, the template texts
 * window, a template copy and its check, each Settings section (`settings-<section>`), and
 * the update banner at rest (`update`) and installing (`update-progress`) and the window after
 * an update (`updated`), for the newest version of the what's-new file, with no request.
 */
const SCREENS: Record<string, () => Promise<void>> = {
  home: async () => nav.showTab("convert"),
  folder: async () => {
    nav.showTab("convert");
    homeView.place = pinned.folders[0]?.path ?? null;
  },
  picker: openRecent,
  work: async () => {
    await openRecent();
    useProfile({ id: word().id, lang: word().default_lang, reason: "picked" });
  },
  "work-theme": async () => {
    await openRecent();
    useProfile({ id: "paper", lang: work.picking?.detected?.lang ?? "", reason: "picked", theme: true });
  },
  profiles: async () => nav.showTab("profiles"),
  preview: async () => {
    nav.showTab("profiles");
    await pause(2);
    click("article.card .actions button");
  },
  words: async () => {
    await editor(themed().id, "appearance");
    await pause(2);
    [...document.querySelectorAll("button")].find((button) => button.textContent?.trim() === t("card.words"))?.click();
  },
};
// A theme-only profile has no Layout section.
for (const section of ["general", "fields", "typography", "appearance"]) {
  SCREENS[`editor-${section}`] = () => editor(word().id, section);
  SCREENS[`editor-${section}-theme`] = () => editor(themed().id, section);
}
// The web page preview of the Appearance section, for a visual check of its frame.
SCREENS["editor-appearance-page"] = async () => {
  await editor(themed().id, "appearance");
  await pause(3);
  click(".modes [role=radio]", 1);
};
SCREENS["editor-layout"] = () => editor(word().id, "layout");
// The end of Layout: the TOC page break, the proofing language and the bake.
SCREENS["editor-layout-end"] = async () => {
  await editor(word().id, "layout");
  await pause(1);
  document.querySelector(".rule.bake")?.scrollIntoView({ block: "end" });
};
// The middle of Layout (4.7): the body text and images groups.
SCREENS["editor-layout-body"] = async () => {
  await editor(word().id, "layout");
  await pause(1);
  // Scrolls the editor's content pane only, so the window header stays in place.
  const group = document.querySelectorAll<HTMLElement>(".rules .group")[2];
  const pane = group?.closest<HTMLElement>("main.content");
  if (group && pane) pane.scrollTop += group.getBoundingClientRect().top - pane.getBoundingClientRect().top - 12;
};
SCREENS["layout-bake"] = async () => {
  await editor(word().id, "layout");
  await pause(2);
  click(".rule.bake button");
};

/** Chooses the item of the first language card's WORD "⋯" whose text is `label`. */
async function wordMenu(label: string): Promise<void> {
  await editor(word().id, "general");
  await pause(2);
  // The first card's menus: its language, then its Word template.
  click(".card .more button", 1);
  await pause(1);
  [...document.querySelectorAll<HTMLElement>("[role=menuitem]")].find((item) => item.textContent?.trim() === label)?.click();
}
SCREENS["template-texts"] = () => wordMenu(t("card.templateTexts"));
// Copies the template of another language into the first card's (the default language).
const copyLabel = () => {
  const other = Object.keys(word().variants).find((lang) => lang !== word().default_lang) ?? "";
  return t("card.copyTemplate", { lang: other.toUpperCase() });
};
SCREENS["copy-template"] = () => wordMenu(copyLabel());
// The check after the copy, with its texts left untranslated (TPL-36).
SCREENS["copy-check"] = async () => {
  await wordMenu(copyLabel());
  await pause(2);
  click("dialog[open] footer button:last-child");
};
for (const section of SECTIONS) {
  SCREENS[`settings-${section}`] = async () => openSettingsAt(section);
}
SCREENS.update = async () => {
  const version = await newestRelease();
  updates.offer = { version, notes_url: "", installs: true };
};
SCREENS["update-progress"] = async () => {
  await SCREENS.update();
  updates.installing = true;
  updates.step = { step: "download", received: 45, total: 100 };
};
SCREENS.updated = async () => {
  updates.note = { version: await newestRelease(), previous: null };
};

/**
 * With `show:<screen>`, goes to that screen once the lists are read and stays there.
 * Otherwise waits past the idle measure, visits each screen of `steps` (comma-separated),
 * then shows the home page.
 */
export async function run(steps: string): Promise<void> {
  if (steps.startsWith("show:")) {
    await pause(2);
    await SCREENS[steps.slice("show:".length)]?.();
    return;
  }
  await pause(15);
  for (const step of steps.split(",")) await STEPS[step]?.();
  nav.showTab("convert");
}
