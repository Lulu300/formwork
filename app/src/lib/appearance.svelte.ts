// The appearance of the window, kept in step with the settings (SPEC §14): the theme on
// `<html>` and on the native window, the interface size through the webview zoom, its
// keyboard shortcuts, and on macOS the menu entries for it.

import { Menu, MenuItem, PredefinedMenuItem, Submenu } from "@tauri-apps/api/menu";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";

import * as api from "./api/results";
import { type ZoomCommand, isMac, resolveTheme, snapScale, zoom, zoomShortcut } from "./appearance";
import { t } from "./i18n/current.svelte";
import { appSettings, changeSettings } from "./settings.svelte";
import { showToast } from "./ui/toasts.svelte";

/** The window runs on macOS: overlay title bar, `⌘` shortcuts, app menu. */
export const onMac = isMac(navigator.userAgent);

/** Whether the OS is in dark mode, kept up to date. */
const system = $state({ dark: false });

/**
 * Applies the appearance settings now, then follows them and the OS until the returned
 * function is called. Resolves once the first theme and zoom are applied, so the window
 * can be shown without a flash.
 */
export async function startAppearance(): Promise<() => void> {
  const query = matchMedia("(prefers-color-scheme: dark)");
  system.dark = query.matches;
  const follow = (event: MediaQueryListEvent) => (system.dark = event.matches);
  query.addEventListener("change", follow);
  window.addEventListener("keydown", onKey);

  const themeKey = () => `${appSettings.settings.theme}:${appSettings.settings.dark_variant}:${system.dark}`;
  let appliedTheme = themeKey();
  let appliedScale = appSettings.settings.ui_scale;
  await Promise.all([applyTheme(), applyZoom()]).catch(() => undefined);
  const stopEffects = $effect.root(() => {
    $effect(() => {
      const next = themeKey();
      if (next === appliedTheme) return;
      appliedTheme = next;
      void applyTheme().catch(() => undefined);
    });
    $effect(() => {
      const next = appSettings.settings.ui_scale;
      if (next === appliedScale) return;
      appliedScale = next;
      void applyZoom().catch(() => undefined);
    });
    // Follows the UI language, which `t` reads.
    if (onMac) $effect(() => void buildMacMenu(menuLabels()).catch(() => undefined));
  });

  return () => {
    stopEffects();
    query.removeEventListener("change", follow);
    window.removeEventListener("keydown", onKey);
  };
}

/** Sets the theme in effect on `<html>`, and on the native window unless it follows the OS. */
function applyTheme(): Promise<void> {
  const { theme, dark_variant } = appSettings.settings;
  const resolved = resolveTheme(theme, dark_variant, system.dark);
  document.documentElement.dataset.theme = resolved;
  return getCurrentWindow().setTheme(theme === "auto" ? null : resolved === "light" ? "light" : "dark");
}

/**
 * Zooms the webview to the interface size. `--zoom` on `<html>` lets the top bar keep the
 * size of the macOS window buttons, which do not zoom.
 */
function applyZoom(): Promise<void> {
  const factor = snapScale(appSettings.settings.ui_scale) / 100;
  document.documentElement.style.setProperty("--zoom", String(factor));
  return getCurrentWebview().setZoom(factor);
}

/** Changes the interface size and saves it; a failed save leaves it as it was. */
async function zoomBy(command: ZoomCommand): Promise<void> {
  const next = zoom(appSettings.settings.ui_scale, command);
  if (next === appSettings.settings.ui_scale) return;
  try {
    await changeSettings({ ui_scale: next });
  } catch (failure) {
    showToast({
      message: t("error.prefix", { message: api.commandError(failure).message }),
      tone: "error",
    });
  }
}

function onKey(event: KeyboardEvent) {
  const command = zoomShortcut(event, onMac);
  if (!command) return;
  // Handled here, so the menu entry of the same shortcut does not run it a second time.
  event.preventDefault();
  void zoomBy(command);
}

/** The labels of the interface size menu entries, in the UI language. */
function menuLabels() {
  return {
    view: t("menu.view"),
    in: t("menu.zoomIn"),
    out: t("menu.zoomOut"),
    reset: t("menu.zoomReset"),
  };
}

/** The default macOS app menu, with the interface size entries at the end of its View menu. */
async function buildMacMenu(labels: ReturnType<typeof menuLabels>): Promise<void> {
  const menu = await Menu.default();
  const entries = await Promise.all([
    PredefinedMenuItem.new({ item: "Separator" }),
    MenuItem.new({ text: labels.in, accelerator: "CmdOrCtrl+=", action: () => void zoomBy("in") }),
    MenuItem.new({ text: labels.out, accelerator: "CmdOrCtrl+-", action: () => void zoomBy("out") }),
    MenuItem.new({ text: labels.reset, accelerator: "CmdOrCtrl+0", action: () => void zoomBy("reset") }),
  ]);
  let view: Submenu | undefined;
  for (const item of await menu.items()) {
    if (item instanceof Submenu && (await item.text()) === "View") view = item;
  }
  if (view) await view.append(entries);
  else await menu.append(await Submenu.new({ text: labels.view, items: entries.slice(1) }));
  await menu.setAsAppMenu();
}
