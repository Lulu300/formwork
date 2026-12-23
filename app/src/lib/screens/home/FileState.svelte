<!-- The state of a file in the lists of the home page: a coloured dot and its text, cut when
     there is no room for it. -->
<script lang="ts">
  import type * as api from "#lib/api/home.ts";
  import { t, uiLanguage } from "#lib/i18n/current.svelte.ts";
  import { statusText, statusTone } from "./home";

  interface Props {
    conversion: api.Conversion | null;
    /** The file a conversion wrote this one from. */
    source?: string | null;
    /** A narrow window shows the dot alone. */
    shrinks?: boolean;
  }

  let { conversion, source = null, shrinks = false }: Props = $props();

  const text = $derived.by(() => {
    const { key, params } = statusText(conversion, uiLanguage(), source);
    return t(key, params);
  });
</script>

<span class="status {statusTone(conversion)}" class:shrinks title={text}><span class="text">{text}</span></span>

<style>
  .status {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 7px;
    min-width: 0;
    overflow: hidden;
    color: var(--muted);
    font-size: 12.5px;
    white-space: nowrap;
  }

  .text {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .status::before {
    content: "";
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--line-in);
  }

  .status.ok::before {
    background: var(--jade);
  }

  .status.changed {
    color: var(--ink);
  }

  .status.changed::before {
    background: var(--warn);
  }

  /* T0: the dot alone, so the file name keeps its room. */
  @media (max-width: 1099.98px) {
    .shrinks {
      gap: 0;
      font-size: 0;
    }
  }
</style>
