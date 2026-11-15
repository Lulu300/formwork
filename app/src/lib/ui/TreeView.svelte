<!-- A tree, such as folders (WAI-ARIA tree): the children of a branch are loaded when it is
     first expanded. Up and Down move, Right expands or goes to the first child, Left
     collapses or goes to the parent, Home and End jump, Enter chooses. -->
<script lang="ts" module>
  /** An item of a `TreeView`. */
  export interface TreeNode {
    /** Unique in the tree, e.g. a path. */
    id: string;
    label: string;
    /** The item can have children. */
    branch: boolean;
  }
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import { SvelteMap, SvelteSet } from "svelte/reactivity";

  import { t } from "$lib/i18n/current.svelte";
  import Icon from "./Icon.svelte";
  import Spinner from "./Spinner.svelte";

  interface Props {
    roots: TreeNode[];
    /** The children of a branch, read when it is first expanded. */
    load: (node: TreeNode) => Promise<TreeNode[]>;
    /** Names the tree for screen readers. */
    label: string;
    /** The id of the chosen item. */
    selected?: string | null;
    onselect?: (node: TreeNode) => void;
    /** Draws the content of an item; its label when absent. */
    item?: Snippet<[TreeNode]>;
  }

  let { roots, load, label, selected = null, onselect, item }: Props = $props();

  const expanded = new SvelteSet<string>();
  const loaded = new SvelteMap<string, TreeNode[]>();
  const loading = new SvelteSet<string>();
  const failed = new SvelteSet<string>();
  let focused = $state<string | null>(null);
  let rows = $state<Record<string, HTMLElement>>({});

  interface Row {
    node: TreeNode;
    level: number;
    parent: string | null;
    position: number;
    size: number;
  }

  /** The items shown, in order: the roots and the children of each expanded branch. */
  const visible = $derived.by(() => {
    const out: Row[] = [];
    const walk = (nodes: TreeNode[], level: number, parent: string | null) => {
      nodes.forEach((node, index) => {
        out.push({ node, level, parent, position: index + 1, size: nodes.length });
        const children = loaded.get(node.id);
        if (expanded.has(node.id) && children) walk(children, level + 1, node.id);
      });
    };
    walk(roots, 1, null);
    return out;
  });

  const current = $derived(focused ?? selected ?? visible[0]?.node.id ?? null);

  async function expand(node: TreeNode) {
    if (!node.branch || expanded.has(node.id)) return;
    expanded.add(node.id);
    if (loaded.has(node.id) || loading.has(node.id)) return;
    loading.add(node.id);
    failed.delete(node.id);
    try {
      loaded.set(node.id, await load(node));
    } catch {
      failed.add(node.id);
    } finally {
      loading.delete(node.id);
    }
  }

  function toggle(node: TreeNode) {
    if (expanded.has(node.id)) expanded.delete(node.id);
    else void expand(node);
  }

  function focus(id: string | undefined | null) {
    if (!id) return;
    focused = id;
    rows[id]?.focus();
  }

  function onkeydown(event: KeyboardEvent, row: Row, index: number) {
    const { node } = row;
    let handled = true;
    switch (event.key) {
      case "ArrowDown":
        focus(visible[index + 1]?.node.id);
        break;
      case "ArrowUp":
        focus(visible[index - 1]?.node.id);
        break;
      case "Home":
        focus(visible[0]?.node.id);
        break;
      case "End":
        focus(visible[visible.length - 1]?.node.id);
        break;
      case "ArrowRight":
        if (!node.branch) break;
        if (!expanded.has(node.id)) void expand(node);
        else focus(loaded.get(node.id)?.[0]?.id);
        break;
      case "ArrowLeft":
        if (node.branch && expanded.has(node.id)) expanded.delete(node.id);
        else focus(row.parent);
        break;
      case "Enter":
      case " ":
        onselect?.(node);
        break;
      default:
        handled = false;
    }
    if (handled) event.preventDefault();
  }
</script>

<ul class="tree" role="tree" aria-label={label}>
  {#each visible as row, index (row.node.id)}
    {@const node = row.node}
    {@const open = expanded.has(node.id)}
    <!-- The keyboard acts on the focused item, in `onkeydown`. -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <li
      bind:this={rows[node.id]}
      class="row level-{Math.min(row.level, 8)}"
      class:selected={node.id === selected}
      role="treeitem"
      aria-level={row.level}
      aria-posinset={row.position}
      aria-setsize={row.size}
      aria-expanded={node.branch ? open : undefined}
      aria-selected={node.id === selected}
      aria-busy={loading.has(node.id) || undefined}
      tabindex={node.id === current ? 0 : -1}
      onfocus={() => (focused = node.id)}
      onclick={() => {
        focused = node.id;
        onselect?.(node);
      }}
      onkeydown={(event) => onkeydown(event, row, index)}
    >
      {#if node.branch}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <span
          class="twisty"
          class:open
          onclick={(event) => {
            event.stopPropagation();
            toggle(node);
          }}
        >
          <Icon name="chevron-right" size={12} />
        </span>
      {:else}
        <span class="twisty"></span>
      {/if}
      <span class="content">
        {#if item}{@render item(node)}{:else}{node.label}{/if}
      </span>
      {#if loading.has(node.id)}
        <Spinner label={t("tree.loading")} />
      {:else if failed.has(node.id) && open}
        <span class="failed">{t("tree.failed")}</span>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .tree {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding-right: 10px;
    border-radius: 6px;
    cursor: pointer;
  }

  .row:hover {
    background: var(--hover);
  }

  .row.selected {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
  }

  .row:focus-visible {
    outline-offset: -2px;
  }

  /* Indentation by level, without inline styles (the CSP forbids them). */
  .level-1 { padding-left: 4px; }
  .level-2 { padding-left: 22px; }
  .level-3 { padding-left: 40px; }
  .level-4 { padding-left: 58px; }
  .level-5 { padding-left: 76px; }
  .level-6 { padding-left: 94px; }
  .level-7 { padding-left: 112px; }
  .level-8 { padding-left: 130px; }

  .twisty {
    display: grid;
    flex: none;
    place-items: center;
    width: 16px;
    height: 16px;
    color: var(--muted);
    transition: transform 0.12s;
  }

  .twisty.open {
    transform: rotate(90deg);
  }

  .content {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .failed {
    color: var(--warn);
    font-size: 12px;
  }
</style>
