<!-- "Marquer les champs" for a profile made before marking (4.1): it says before acting
     that the previews are recreated and that the user's file is kept as given, lists the
     fields it can mark, and after the click lists the fields it marked. -->
<script lang="ts">
  import type { MarkReport } from "#lib/api/templates.ts";
  import * as resultsApi from "#lib/api/results.ts";
  import * as templatesApi from "#lib/api/templates.ts";
  import { fieldLabel, t } from "#lib/i18n/current.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import { plural } from "./shared";

  interface Props {
    editor: ProfileEditor;
    id: string;
    lang: string;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
    onclose: () => void;
  }

  let { editor, id, lang, attempt, onclose }: Props = $props();

  let open = $state(true);
  let busy = $state(false);
  let failure = $state<string | null>(null);
  /** What marking would do, from the dry run. */
  let plan = $state<MarkReport | null>(null);
  /** What marking did, once confirmed. */
  let done = $state<MarkReport | null>(null);

  const shown = $derived(done ?? plan);
  const names = $derived(
    (shown?.marked ?? []).map((key) => {
      const row = (editor.rows[lang] ?? []).find((candidate) => candidate.origKey === key);
      return row?.label.trim() || fieldLabel(key);
    }),
  );

  $effect(() => {
    templatesApi
      .markTemplate(id, lang, true)
      .then((dry) => (plan = dry.value))
      .catch((e) => (failure = resultsApi.commandError(e).message));
  });

  const confirm = () =>
    attempt(async () => {
      busy = true;
      try {
        done = (await editor.markTemplate(lang)) ?? null;
      } finally {
        busy = false;
      }
    });
</script>

<Modal bind:open title={t("mark.title", { lang: lang.toUpperCase() })} {onclose}>
  {#if failure}
    <p class="note">{t("mark.failed", { message: failure })}</p>
  {:else if !shown}
    <p class="note loading"><Spinner label={t("mark.loading")} />{t("mark.loading")}</p>
  {:else if done}
    <div class="item done">
      <Icon name="check" />
      <div>
        <span>
          {names.length === 0
            ? t("mark.doneNone")
            : plural(names.length, "mark.doneOne", "mark.doneOther", { names: names.join(", ") })}
        </span>
        <small>{t("mark.kept")}</small>
      </div>
    </div>
  {:else}
    <p>{t("mark.intro")}</p>
    <ul class="points">
      <li>{t("mark.original")}</li>
      <li>{t("mark.previews")}</li>
    </ul>
    <div class="item" class:done={names.length > 0}>
      <Icon name={names.length > 0 ? "check" : "warn"} />
      <span>
        {names.length === 0
          ? t("mark.willNone")
          : plural(names.length, "mark.willOne", "mark.willOther", { names: names.join(", ") })}
      </span>
    </div>
  {/if}
  {#snippet footer()}
    {#if done || failure}
      <Button variant="primary" onclick={() => (open = false)}>{t("dialog.close")}</Button>
    {:else}
      <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
      <Button variant="primary" disabled={busy || !plan || plan.marked.length === 0} onclick={confirm}>
        {t("mark.confirm")}
      </Button>
    {/if}
  {/snippet}
</Modal>

<style>
  p {
    margin: 0;
  }

  .points {
    margin: 0;
    padding-left: 18px;
  }

  .item {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 9px 12px;
    border: 1px solid var(--rule-strong);
    border-radius: var(--radius);
  }

  .item > div {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .item :global(svg) {
    color: var(--warn);
  }

  .done :global(svg) {
    color: var(--jade);
  }

  small,
  .note {
    color: var(--muted);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .loading {
    display: flex;
    align-items: center;
    gap: 8px;
  }
</style>
