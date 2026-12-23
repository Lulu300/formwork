<!-- Importing a profile file (08-06): each profile of the file, what it produces,
     new or already present with both modification dates; for a present one,
     Replace, Keep both or Skip. A profile whose theme carries custom Typst or CSS says so,
     with a note to import it only from someone trusted. The imported profiles get their
     missing previews in the background. -->
<script lang="ts">
  import type { BundleEntry, ImportChoice } from "#lib/api/profiles.ts";
  import * as profilesApi from "#lib/api/profiles.ts";
  import * as resultsApi from "#lib/api/results.ts";
  import { fileName } from "#lib/convert.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import PartsChip from "#lib/components/PartsChip.svelte";
  import { importChoices, importCount } from "#lib/profiles/files.ts";
  import { noteWarnings, reloadProfiles, renderMissingPreviews } from "#lib/profiles.svelte.ts";
  import Badge from "#lib/ui/Badge.svelte";
  import Banner from "#lib/ui/Banner.svelte";
  import Button from "#lib/ui/Button.svelte";
  import LangPills from "#lib/ui/LangPills.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import { showToast } from "#lib/ui/toasts.svelte.ts";
  import { plural } from "./shared";

  interface Props {
    /** The `.formwork-profile` or `.formwork-profiles` file. */
    file: string;
    /** Runs when the window closes, with the ids the profiles were installed under. */
    onclose: (installed: string[]) => void;
  }

  let { file, onclose }: Props = $props();

  let open = $state(true);
  let entries = $state<BundleEntry[]>([]);
  let picked = $state<Record<string, ImportChoice>>({});
  let error = $state<string | null>(null);
  /** The ids the import installed. */
  let installed: string[] = [];
  let busy = $state(true);

  const choices = $derived(importChoices(entries, picked));
  const count = $derived(importCount(entries, choices));
  const keptBoth = $derived(entries.find((entry) => choices[entry.id] === "keep_both"));
  const custom = $derived(entries.some((entry) => entry.custom_theme && choices[entry.id] !== "skip"));
  const CHOICES = $derived([
    { value: "replace" as const, label: t("import.replace") },
    { value: "keep_both" as const, label: t("import.keepBoth") },
    { value: "skip" as const, label: t("import.skip") },
  ]);

  $effect(() => {
    profilesApi
      .readBundle(file)
      .then((read) => {
        entries = read.value;
        noteWarnings(read.warnings);
      })
      .catch((e) => (error = resultsApi.commandError(e).message))
      .finally(() => (busy = false));
  });

  /** When a profile was modified, e.g. "modifié le 10/11", or that the date is unknown. */
  function modified(date: string | undefined): string {
    const parsed = new Date(date ?? "");
    if (Number.isNaN(parsed.getTime())) return t("import.modifiedUnknown");
    const day = parsed.toLocaleDateString(document.documentElement.lang || undefined, { day: "2-digit", month: "2-digit" });
    return t("import.modifiedOn", { date: day });
  }

  async function importAll() {
    busy = true;
    error = null;
    try {
      const done = await profilesApi.importProfiles(file, choices);
      await reloadProfiles();
      noteWarnings(done.warnings);
      installed = done.value.flatMap((profile) => profile.installed_as ?? []);
      for (const id of installed) await renderMissingPreviews(id);
      showToast({ message: plural(installed.length, "import.doneOne", "import.doneOther") });
      open = false;
    } catch (e) {
      error = resultsApi.commandError(e).message;
    } finally {
      busy = false;
    }
  }
</script>

<Modal
  bind:open
  title={t("import.title")}
  subtitle={t("import.subtitle", {
    file: fileName(file),
    profiles: plural(entries.length, "profiles.countOne", "profiles.countOther"),
  })}
  width="wide"
  onclose={() => onclose(installed)}
>
  <ul class="entries">
    {#each entries as entry (entry.id)}
      {@const present = entry.status === "installed"}
      <li class:present>
        <div class="about">
          <strong>{entry.name}</strong>
          <div class="line">
            <PartsChip parts={entry.parts} />
            {#if entry.organization}<span>{entry.organization} ·</span>{/if}
            <LangPills languages={entry.languages} label={t("profiles.languages")} />
            {#if entry.custom_theme}<Badge tone="warn">{t("import.customTheme")}</Badge>{/if}
          </div>
          {#if present}
            <p class="dates">
              {t("import.present", { theirs: modified(entry.modified), yours: modified(entry.installed_modified) })}
            </p>
          {/if}
        </div>
        {#if present}
          <SegmentedControl
            options={CHOICES}
            value={choices[entry.id]}
            onchange={(choice) => (picked = { ...picked, [entry.id]: choice })}
            label={t("import.choiceFor", { name: entry.name })}
          />
        {:else}
          <Badge tone="jade">{t("import.new")}</Badge>
        {/if}
      </li>
    {/each}
  </ul>
  {#if custom}
    <Banner tone="warn">{t("import.customThemeNote")}</Banner>
  {/if}
  {#if keptBoth}
    <p class="note">{t("import.keepBothNote", { name: keptBoth.name })}</p>
  {/if}
  {#if error}<Banner tone="error">{error}</Banner>{/if}
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button variant="primary" disabled={busy || count === 0} onclick={importAll}>
      {plural(count, "import.confirmOne", "import.confirmOther")}
    </Button>
  {/snippet}
</Modal>

<style>
  .entries {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 12px;
    border: 1px solid var(--rule-strong);
    border-radius: var(--radius);
  }

  li.present {
    border-color: var(--warn);
  }

  .about {
    min-width: 0;
  }

  strong {
    color: var(--head);
    font-weight: 500;
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-top: 3px;
    color: var(--muted);
    font-size: 12.5px;
  }

  .dates,
  .note {
    margin: 3px 0 0;
    color: var(--muted);
    font-size: 12px;
  }
</style>
