<!-- The column button of the top bar: shows or hides the folder column of the home page
     (the simplified view). It sits on the side of the column, so the top bar places one
     on each side and only the one of the column's side shows, on the home page. -->
<script lang="ts">
  import type { ColumnSide } from "#lib/api/settings.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { nav } from "#lib/nav.svelte.ts";
  import { appSettings } from "#lib/settings.svelte.ts";
  import Icon from "#lib/ui/Icon.svelte";
  import { columnShown, homeView, toggleColumn } from "./view.svelte";

  interface Props {
    side: ColumnSide;
  }

  let { side }: Props = $props();
</script>

{#if homeView.shown && nav.tab === "convert" && appSettings.settings.folder_column === side}
  <button
    type="button"
    class="toggle"
    class:right={side === "right"}
    aria-pressed={columnShown()}
    aria-label={t("home.column")}
    title={t("home.column")}
    onclick={toggleColumn}
  >
    <Icon name="sidebar" size={18} />
  </button>
{/if}

<style>
  .toggle {
    display: grid;
    flex: none;
    place-items: center;
    width: 30px;
    height: 28px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }

  .toggle:hover {
    background: var(--hover);
    color: var(--head);
  }

  .toggle.right :global(svg) {
    transform: scaleX(-1);
  }
</style>
