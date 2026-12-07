// A measuring tour (`scripts/app-memory.sh --tour`): with no one at the keyboard, it walks
// the app's own navigation through the screens `FORMWORK_TOUR` names, then goes back to the
// home page. Only that variable starts it, and a normal run never loads this module.

import { history } from "./history.svelte";
import { nav } from "./nav.svelte";
import { pinned } from "./pinned.svelte";
import { profileList } from "./profiles.svelte";
import { homeView } from "./screens/home/view.svelte";
import { openSettingsAt } from "./screens/settings/help.svelte";
import { SECTIONS } from "./screens/settings/sections";
import { closeFile, openFile, useProfile } from "./work.svelte";

const pause = (seconds = 3) => new Promise((done) => setTimeout(done, seconds * 1000));
const click = (selector: string, index = 0) => document.querySelectorAll<HTMLElement>(selector)[index]?.click();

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
    click(".actions button");
    await pause(5);
    document.querySelector<HTMLDialogElement>("dialog[open]")?.close();
    const themed = profileList.profiles.find((profile) => profile.theme) ?? profileList.profiles[0];
    await nav.push({ name: "profile", id: themed.id }, "profiles");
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
  async settings() {
    for (const section of SECTIONS) {
      openSettingsAt(section);
      await pause(2);
    }
  },
};

/** Waits past the idle measure, visits each screen of `steps` (comma-separated), then shows the home page. */
export async function run(steps: string): Promise<void> {
  await pause(15);
  for (const step of steps.split(",")) await STEPS[step]?.();
  nav.showTab("convert");
}
