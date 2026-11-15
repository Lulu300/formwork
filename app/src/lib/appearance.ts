// Appearance rules that do not touch the window: which theme applies, and the interface
// size steps and their keyboard shortcuts (SPEC §14).

/** The theme setting: `auto` follows the OS. */
export type Theme = "auto" | "light" | "dark" | "oled";

/** The dark theme the automatic theme uses when the OS is dark. */
export type DarkVariant = "dark" | "oled";

/** The theme in effect, as `data-theme` on `<html>` names it. */
export type ResolvedTheme = "light" | "dark" | "oled";

/** The appearance settings (`settings::Settings` in the app backend). */
export interface Appearance {
  theme: Theme;
  dark_variant: DarkVariant;
  /** Interface size in percent: one of `UI_SCALES`. */
  ui_scale: number;
}

/** The appearance of a settings file that has none. */
export const DEFAULT_APPEARANCE: Appearance = { theme: "auto", dark_variant: "dark", ui_scale: 100 };

/** The interface sizes, in percent: small, normal, large, very large. */
export const UI_SCALES = [90, 100, 110, 120] as const;

/** The size `⌘0` / `Ctrl+0` comes back to. */
export const NORMAL_SCALE = 100;

/** What an interface size shortcut asks for. */
export type ZoomCommand = "in" | "out" | "reset";

/** The theme in effect for a setting, the dark variant chosen and the OS mode. */
export function resolveTheme(theme: Theme, variant: DarkVariant, systemDark: boolean): ResolvedTheme {
  if (theme !== "auto") return theme;
  return systemDark ? variant : "light";
}

/** The interface size step nearest to `value`, e.g. from a hand-edited settings file. */
export function snapScale(value: number): number {
  if (!Number.isFinite(value)) return NORMAL_SCALE;
  return UI_SCALES.reduce((best, step) =>
    Math.abs(step - value) < Math.abs(best - value) ? step : best,
  );
}

/** The interface size after `command`, from `current`; it stays within the steps. */
export function zoom(current: number, command: ZoomCommand): number {
  if (command === "reset") return NORMAL_SCALE;
  const index = UI_SCALES.indexOf(snapScale(current) as (typeof UI_SCALES)[number]);
  const next = command === "in" ? index + 1 : index - 1;
  return UI_SCALES[Math.min(Math.max(next, 0), UI_SCALES.length - 1)];
}

/** The parts of a key press a shortcut depends on. */
export interface KeyPress {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
}

/**
 * The interface size command of a key press: `⌘+`, `⌘−` and `⌘0` on macOS, `Ctrl` instead
 * of `⌘` elsewhere. `=` counts as `+` (the same key without Shift), and `_` as `-`.
 */
export function zoomShortcut(press: KeyPress, mac: boolean): ZoomCommand | null {
  const command = mac ? press.metaKey && !press.ctrlKey : press.ctrlKey && !press.metaKey;
  if (!command || press.altKey) return null;
  switch (press.key) {
    case "+":
    case "=":
      return "in";
    case "-":
    case "_":
      return "out";
    case "0":
      return "reset";
    default:
      return null;
  }
}

/** Whether the window runs on macOS, from the webview's user agent. */
export function isMac(userAgent: string): boolean {
  return /Macintosh|Mac OS X/.test(userAgent);
}
