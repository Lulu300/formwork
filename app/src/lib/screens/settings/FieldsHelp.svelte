<!-- A line of links from a profile page to Settings › Profiles and fields, each opening it
     at its anchor, e.g. "Mark it in your template: in Word · in LibreOffice". A link inside
     an in-app window closes the window first (`openSettingsAt`). -->
<script lang="ts">
  import { type FieldsAnchor, openSettingsAt } from "./help.svelte";
  import LinkButton from "$lib/ui/LinkButton.svelte";

  interface Props {
    /** The text before the links, if any. */
    lead?: string;
    links: { anchor: FieldsAnchor; label: string }[];
  }

  let { lead, links }: Props = $props();
</script>

<p class="help">
  {#if lead}<span>{lead}</span>{/if}
  {#each links as link, index (link.anchor)}
    {#if index > 0}<span aria-hidden="true">·</span>{/if}
    <LinkButton onclick={(event) => openSettingsAt("fields", link.anchor, event.currentTarget as Element)}>{link.label}</LinkButton>
  {/each}
</p>

<style>
  .help {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 6px;
    margin: 0;
    color: var(--muted);
    font-size: 12px;
    line-height: 1.5;
  }

  .help :global(.link) {
    font-size: 12px;
    white-space: normal;
    text-align: left;
  }
</style>
