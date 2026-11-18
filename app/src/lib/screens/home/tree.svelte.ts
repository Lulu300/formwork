// The folder tree of a pinned folder (D20): each level is read only when it is opened, the
// opened folders stay open when the tree is read again, and a level that cannot be read
// says so instead of looking empty.

import { SvelteMap, SvelteSet } from "svelte/reactivity";

import type * as api from "$lib/api";
import { oneAtATime } from "./home";

/** A line of the tree: an item and its depth, from 0 for the pinned folder's own items. */
export interface TreeRow {
  item: api.FolderItem;
  level: number;
  /** The folder the item lies in. */
  parent: string;
}

/** The tree of one pinned folder. */
export class FolderTree {
  /** The pinned folder. */
  readonly root: string;
  /** The subfolders shown open. */
  readonly expanded = new SvelteSet<string>();
  /** Each level read so far, by folder. */
  readonly listings = new SvelteMap<string, api.Listing>();
  /** The levels being read. */
  readonly loading = new SvelteSet<string>();
  readonly #load: (dir: string) => Promise<api.Listing>;

  constructor(root: string, load: (dir: string) => Promise<api.Listing>) {
    this.root = root;
    this.#load = load;
  }

  /** The rows shown, in order: the items of the pinned folder and of each open subfolder. */
  get rows(): TreeRow[] {
    const rows: TreeRow[] = [];
    const walk = (dir: string, level: number) => {
      for (const item of this.listings.get(dir)?.items ?? []) {
        rows.push({ item, level, parent: dir });
        if (item.folder && this.expanded.has(item.path)) walk(item.path, level + 1);
      }
    };
    walk(this.root, 0);
    return rows;
  }

  /** Opens a subfolder, reading it the first time. */
  async open(dir: string): Promise<void> {
    this.expanded.add(dir);
    if (!this.listings.has(dir)) await this.#read(dir);
  }

  /** Closes a subfolder; it is read again when opened after the next refresh. */
  close(dir: string): void {
    this.expanded.delete(dir);
  }

  /** Opens a closed subfolder, closes an open one. */
  async toggle(dir: string): Promise<void> {
    if (this.expanded.has(dir)) this.close(dir);
    else await this.open(dir);
  }

  /**
   * Reads the pinned folder and every open subfolder again, e.g. when the window gets the
   * focus. The folders still there stay open; the closed ones are read again when opened.
   * One reading at a time: a call while one runs reads once more after it.
   */
  readonly refresh = oneAtATime(() => this.#readAll());

  async #readAll(): Promise<void> {
    const shown = new Set([this.root, ...this.expanded]);
    for (const dir of [...this.listings.keys()]) if (!shown.has(dir)) this.listings.delete(dir);
    await this.#read(this.root);
    // Read level by level, so a folder that went away is closed before its children.
    let level = [this.root];
    while (level.length > 0) {
      const next = level.flatMap((dir) =>
        (this.listings.get(dir)?.items ?? [])
          .filter((item) => item.folder && this.expanded.has(item.path))
          .map((item) => item.path),
      );
      await Promise.all(next.map((dir) => this.#read(dir)));
      level = next;
    }
    const reachable = new Set(this.rows.map((row) => row.item.path));
    for (const dir of [...this.expanded]) if (!reachable.has(dir)) this.expanded.delete(dir);
  }

  /** Reads one level; a failure shows as an unreachable folder. */
  async #read(dir: string): Promise<void> {
    this.loading.add(dir);
    try {
      this.listings.set(dir, await this.#load(dir));
    } catch {
      this.listings.set(dir, { access: "unreachable", items: [] });
    } finally {
      this.loading.delete(dir);
    }
  }
}
