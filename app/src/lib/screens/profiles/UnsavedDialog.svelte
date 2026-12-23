<!-- Leaving the editor with unsaved changes (08-08): what changed, then save, discard or stay. -->
<script lang="ts">
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import type { FieldPart } from "#lib/profiles/changes.ts";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import type { EditorChange } from "./layout";

  interface Props {
    name: string;
    changes: EditorChange[];
    /** A new profile: nothing is saved yet. */
    isNew: boolean;
    onanswer: (answer: "save" | "discard" | "stay") => void;
  }

  let { name, changes, isNew, onanswer }: Props = $props();

  let open = $state(true);
  let answer: "save" | "discard" | "stay" = "stay";

  const PARTS: Record<FieldPart, MessageKey> = {
    label: "changes.partLabel",
    source: "changes.partSource",
    place: "changes.partPlace",
    state: "changes.partState",
    format: "changes.partFormat",
    default: "changes.partDefault",
    options: "changes.partOptions",
    aliases: "changes.partAliases",
  };

  /** One change as a line of the list, before its punctuation. */
  function line(change: EditorChange): string {
    switch (change.kind) {
      case "field": {
        const parts = change.parts.map((part) => t(PARTS[part])).join(", ");
        return change.lang
          ? t("changes.fieldOf", { name: change.name, lang: change.lang.toUpperCase(), parts })
          : t("changes.field", { name: change.name, parts });
      }
      case "fieldAdded":
      case "fieldRemoved": {
        const key = change.kind === "fieldAdded" ? "changes.fieldAdded" : "changes.fieldRemoved";
        const where = change.lang ? t("changes.inVariant", { lang: change.lang.toUpperCase() }) : "";
        return t(key, { name: change.name, where });
      }
      case "typography":
      case "proofing":
      case "links":
      case "order":
      case "math":
      case "mermaid":
      case "layout":
      case "bake":
      case "themeText":
      case "themeWords":
      case "themeTypography":
      case "themePdf":
      case "advanced":
        return t(`changes.${change.kind}`, { lang: change.lang.toUpperCase() });
      default:
        return t(`changes.${change.kind}`);
    }
  }

  function close(reply: "save" | "discard" | "stay") {
    answer = reply;
    open = false;
  }
</script>

<Modal bind:open title={t("changes.title")} onclose={() => onanswer(answer)}>
  {#if isNew}
    <p>{t("changes.newProfile")}</p>
  {:else}
    <p>{t("changes.intro", { name })}</p>
    <ul>
      {#each changes as change, index (index)}
        <li>{t(index === changes.length - 1 ? "changes.lastLine" : "changes.line", { change: line(change) })}</li>
      {/each}
    </ul>
  {/if}
  {#snippet footer()}
    <span class="left">
      <Button variant="destructive" onclick={() => close("discard")}>{t("changes.discard")}</Button>
    </span>
    <Button onclick={() => close("stay")}>{t("dialog.cancel")}</Button>
    <Button variant="primary" onclick={() => close("save")}>{t("editor.save")}</Button>
  {/snippet}
</Modal>

<style>
  p {
    margin: 0;
  }

  ul {
    margin: 0;
    padding-left: 20px;
    color: var(--ink);
  }

  .left {
    margin-right: auto;
  }
</style>
