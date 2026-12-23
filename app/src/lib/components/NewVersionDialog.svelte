<!-- "New version" of the work screen: the change note, the author (the newest
     history entry's, else the document's first author) and minor or major. It runs what
     `formwork version bump` runs: the next version, today's date and a history entry, written
     into the Markdown file with only those lines changed (ENC-06). -->
<script lang="ts">
  import type { BumpRequest } from "#lib/api/documents.ts";
  import type { Output } from "#lib/api/results.ts";
  import * as documentsApi from "#lib/api/documents.ts";
  import * as resultsApi from "#lib/api/results.ts";
  import { fileName } from "../convert";
  import { t } from "#lib/i18n/current.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";

  interface Props {
    /** The Markdown file. */
    input: string;
    /** The author the window starts with. */
    author: string;
    /** Runs with the bump's result once it is written. */
    ondone: (bumped: Output<string>) => void;
    onclose: () => void;
  }

  let { input, author, ondone, onclose }: Props = $props();

  const id = $props.id();
  let open = $state(true);
  let changes = $state("");
  // svelte-ignore state_referenced_locally
  let writer = $state(author);
  let kind = $state<"minor" | "major">("minor");
  let busy = $state(false);
  let failure = $state<string | null>(null);

  async function bump() {
    busy = true;
    failure = null;
    try {
      const request: BumpRequest = { changes: changes.trim(), major: kind === "major" };
      if (writer.trim()) request.author = writer.trim();
      const bumped = await documentsApi.bumpVersion(input, request);
      open = false;
      ondone(bumped);
    } catch (e) {
      failure = t("error.prefix", { message: resultsApi.commandError(e).message });
    } finally {
      busy = false;
    }
  }
</script>

<Modal bind:open title={t("version.title")} subtitle={fileName(input)} {onclose}>
  <label class="caption" for="{id}-changes">{t("version.changes")}</label>
  <textarea id="{id}-changes" rows="3" bind:value={changes} placeholder={t("version.changesHint")}></textarea>
  <label class="caption" for="{id}-author">{t("field.author")}</label>
  <input id="{id}-author" type="text" bind:value={writer} />
  <p class="caption" id="{id}-kind">{t("version.kind")}</p>
  <SegmentedControl
    options={[
      { value: "minor", label: t("version.minor") },
      { value: "major", label: t("version.major") },
    ]}
    bind:value={kind}
    labelledby="{id}-kind"
  />
  <p class="note">{t("version.note")}</p>
  {#if failure}<p class="failure" role="alert">{failure}</p>{/if}

  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button variant="primary" disabled={busy || !changes.trim()} onclick={bump}>{t("version.create")}</Button>
  {/snippet}
</Modal>

<style>
  .caption {
    margin: 4px 0 -4px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  textarea {
    min-height: 64px;
    resize: vertical;
  }

  .note,
  .failure {
    margin: 0;
    color: var(--muted);
    font-size: 12.5px;
  }

  .failure {
    color: var(--err);
  }
</style>
