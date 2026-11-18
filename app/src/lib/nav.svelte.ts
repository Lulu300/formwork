// Navigation (SPEC §14): the tab shown, a stack of views per tab with a way back, and the
// overlay slot above the screens. A screen stays mounted once its tab was shown, so
// switching tabs keeps what each one shows; a view with unsaved changes can only block
// leaving it within its tab.

import type { Component } from "svelte";

/** The tabs of the top bar, in order. */
export const TABS = ["convert", "profiles", "settings"] as const;

/** A tab of the top bar. */
export type Tab = (typeof TABS)[number];

/** A view of a tab; a tab shows the last view of its stack. */
export type View =
  | { name: "convert" }
  | { name: "profiles" }
  /** The profile editor: an installed profile by id, or a new profile (`null`). */
  | { name: "profile"; id: string | null }
  | { name: "settings" };

/** Says whether the current view may be left: it may ask the user first. */
export type Guard = () => boolean | Promise<boolean>;

/** A component shown in the overlay slot, above the screens and below the dialogs. */
export interface Overlay<Props extends Record<string, unknown> = Record<string, unknown>> {
  component: Component<Props>;
  props: Props;
  /** The tab it covers: it shows only while that tab is shown. */
  tab: Tab;
}

const ROOTS: Record<Tab, View> = {
  convert: { name: "convert" },
  profiles: { name: "profiles" },
  settings: { name: "settings" },
};

/** The navigation state of the window. */
export class Navigation {
  /** The tab shown. */
  tab = $state<Tab>("convert");
  /** What the overlay slot shows, if anything. */
  overlay = $state.raw<Overlay | null>(null);
  // Raw: the views are replaced, never changed in place, and keep plain objects.
  #stacks = $state.raw<Record<Tab, View[]>>({
    convert: [ROOTS.convert],
    profiles: [ROOTS.profiles],
    settings: [ROOTS.settings],
  });
  #guards: Partial<Record<Tab, Guard>> = {};
  // The tabs shown so far, the first one included.
  #shown = $state.raw<Tab[]>([this.tab]);

  /** The view `tab` shows. */
  view(tab: Tab = this.tab): View {
    const stack = this.#stacks[tab];
    return stack[stack.length - 1];
  }

  /** Whether `tab` has a view to go back to. */
  canGoBack(tab: Tab = this.tab): boolean {
    return this.#stacks[tab].length > 1;
  }

  /** Shows a tab. Its views stay as they were, so this is never blocked. */
  showTab(tab: Tab): void {
    this.tab = tab;
    if (!this.#shown.includes(tab)) this.#shown = [...this.#shown, tab];
  }

  /**
   * Whether `tab` was ever shown. A screen mounts at the first showing of its tab, so the
   * screens never opened take no memory.
   */
  wasShown(tab: Tab): boolean {
    return this.#shown.includes(tab);
  }

  /** Opens `view` in `tab`, above its current view. `false` when the current view refused. */
  async push(view: View, tab: Tab = this.tab): Promise<boolean> {
    if (!(await this.#mayLeave(tab))) return false;
    this.#stacks = { ...this.#stacks, [tab]: [...this.#stacks[tab], view] };
    return true;
  }

  /** Goes back to the previous view of `tab`. `false` when there is none or the view refused. */
  async back(tab: Tab = this.tab): Promise<boolean> {
    if (!this.canGoBack(tab) || !(await this.#mayLeave(tab))) return false;
    this.#stacks = { ...this.#stacks, [tab]: this.#stacks[tab].slice(0, -1) };
    return true;
  }

  /** Goes back to the first view of `tab`. `false` when the current view refused. */
  async reset(tab: Tab = this.tab): Promise<boolean> {
    if (!this.canGoBack(tab)) return true;
    if (!(await this.#mayLeave(tab))) return false;
    this.#stacks = { ...this.#stacks, [tab]: [ROOTS[tab]] };
    return true;
  }

  /**
   * Lets the current view of `tab` decide whether it may be left, e.g. while it has unsaved
   * changes. The guard ends when the view is left or when the returned function is called.
   */
  block(guard: Guard, tab: Tab = this.tab): () => void {
    this.#guards[tab] = guard;
    return () => {
      if (this.#guards[tab] === guard) delete this.#guards[tab];
    };
  }

  /** Shows `component` in the overlay slot over the tab shown, in place of what it showed. */
  openOverlay<Props extends Record<string, unknown>>(component: Component<Props>, props: Props): void {
    this.overlay = { component, props, tab: this.tab } as unknown as Overlay;
  }

  /** Empties the overlay slot. */
  closeOverlay(): void {
    this.overlay = null;
  }

  async #mayLeave(tab: Tab): Promise<boolean> {
    const guard = this.#guards[tab];
    if (guard && !(await guard())) return false;
    delete this.#guards[tab];
    return true;
  }
}

/** The navigation of the window. */
export const nav = new Navigation();
