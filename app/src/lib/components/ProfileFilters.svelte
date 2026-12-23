<!-- How a list of profiles is grouped, and the "Outputs" filter that every list shares. The
     parts have no box of their own: they sit in the toolbar of the list. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import { outputsFilter } from "#lib/parts.svelte.ts";
  import type { GroupBy } from "../profiles/list";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";

  interface Props {
    groupBy: GroupBy;
    /**
     * For a toolbar with wide gaps, as the picker's: each caption moves closer to its
     * control, and a narrow window hides both captions, not only the second.
     */
    wide?: boolean;
  }

  let { groupBy = $bindable(), wide = false }: Props = $props();

  const id = $props.id();
</script>

<span class="caption" class:wide id="{id}-group">{t("profiles.groupBy")}</span>
<SegmentedControl
  options={[
    { value: "organization", label: t("profiles.byOrganization") },
    { value: "kind", label: t("profiles.byKind") },
  ]}
  bind:value={groupBy}
  labelledby="{id}-group"
/>
<span class="caption outputs" class:wide id="{id}-outputs">{t("parts.filter")}</span>
<SegmentedControl
  options={[
    { value: "all", label: t("parts.all") },
    { value: "word", label: t("parts.word") },
    { value: "theme", label: t("parts.theme") },
  ]}
  bind:value={outputsFilter.value}
  labelledby="{id}-outputs"
/>

<style>
  .caption {
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .wide {
    margin-right: -8px;
  }

  @media (max-width: 1099.98px) {
    .outputs,
    .wide {
      display: none;
    }
  }
</style>
