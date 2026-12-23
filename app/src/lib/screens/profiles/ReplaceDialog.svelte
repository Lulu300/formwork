<!-- Replacing a variant's Word template (08-09): what comparing the new template with
     the old one found before anything changes: the fields found, the ones matched at the
     same position (TPL-22), the ones lost (they will be disabled), the new texts
     (suggested), and a body start the new template lacks (TPL-21). The first Word
     template of a language that had the theme only (`first`) lists instead the
     fields it has no place for, which will be disabled. A copy of another language's
     template (`from`, TPL-36) asks its question first, then lists the same. -->
<script lang="ts">
  import type { Output } from "#lib/api/results.ts";
  import type { TemplateReport } from "#lib/api/templates.ts";
  import { fileName } from "#lib/convert.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { targetName } from "#lib/profiles/targets.ts";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import { replaceSummary } from "./replace";
  import { plural } from "./shared";

  interface Props {
    lang: string;
    /** The new template file; absent for a copy. */
    file?: string;
    /** The language whose template is copied, instead of a file. */
    from?: string;
    /** What the dry run of the replace found, with its warnings. */
    dryRun: Output<TemplateReport>;
    /** The label of each field, by key. */
    labels: Record<string, string>;
    /** The language has no Word template yet: this is its first. */
    first?: boolean;
    onconfirm: () => void;
    onclose: () => void;
  }

  let { lang, file, from, dryRun, labels, first = false, onconfirm, onclose }: Props = $props();

  const codes = $derived({ lang: lang.toUpperCase(), from: from?.toUpperCase() ?? "" });
  const title = $derived(t(from ? "copy.title" : first ? "replace.firstTitle" : "replace.title", codes));
  const intro = $derived(t(from ? "copy.question" : first ? "replace.firstIntro" : "replace.intro", codes));
  const confirmLabel = $derived(t(from ? "copy.confirm" : first ? "replace.firstConfirm" : "replace.confirm"));

  let open = $state(true);
  const report = $derived(dryRun.value);
  const summary = $derived(replaceSummary(lang, dryRun, labels));
  const newTexts = $derived(Object.values(report.new).map((field) => `« ${targetName(field.target ?? "")} »`));
  const lostNames = $derived(report.lost.map((field) => labels[field.key] ?? field.key).join(", "));
  const disabled = $derived(report.disabled ?? []);
</script>

<Modal bind:open {title} subtitle={file && fileName(file)} width="wide" {onclose}>
  <p>{intro}</p>
  <div class="item done">
    <Icon name="check" />
    <span>{plural(report.found.length, "replace.foundOne", "replace.foundOther")}</span>
  </div>
  {#if report.matched.length > 0}
    <div class="item done">
      <Icon name="check" />
      <div>
        <span>
          {plural(report.matched.length, "replace.matchedOne", "replace.matchedOther", {
            names: summary?.matched.map((field) => field.label).join(", ") ?? "",
          })}
        </span>
        <small>{t("replace.matchedHint")}</small>
      </div>
    </div>
  {/if}
  {#if report.lost.length > 0}
    <div class="item lost">
      <Icon name="warn" />
      <div>
        <span>
          {plural(report.lost.length, "replace.lostOne", "replace.lostOther", {
            names: lostNames,
          })}
        </span>
        <small>
          {report.lost.map((field) => field.target).join(" · ")} · {t("replace.lostHint")}
        </small>
      </div>
    </div>
  {/if}
  {#if disabled.length > 0}
    <div class="item lost">
      <Icon name="warn" />
      <div>
        <span>
          {plural(disabled.length, "replace.noPlaceOne", "replace.noPlaceOther", {
            names: disabled.map((key) => labels[key] ?? key).join(", "),
          })}
        </span>
        <small>{t("replace.noPlaceHint")}</small>
      </div>
    </div>
  {/if}
  {#each summary?.bodyStart ?? [] as missing, index (index)}
    <div class="item lost">
      <Icon name="warn" />
      <span>{missing}</span>
    </div>
  {/each}
  {#if newTexts.length > 0}
    <div class="item new">
      <Icon name="plus" />
      <div>
        <span>{plural(newTexts.length, "replace.newOne", "replace.newOther")}</span>
        <small>{newTexts.join(", ")} · {t("replace.newHint")}</small>
      </div>
    </div>
  {/if}
  <!-- The preview would fail without the body start (TPL-21). -->
  {#if !summary?.bodyStart.length}
    <p class="note">{t("replace.preview")}</p>
  {/if}
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button
      variant="primary"
      onclick={() => {
        open = false;
        onconfirm();
      }}
    >
      {confirmLabel}
    </Button>
  {/snippet}
</Modal>

<style>
  p {
    margin: 0;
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

  .done :global(svg),
  .new :global(svg) {
    color: var(--jade);
  }

  .lost :global(svg) {
    color: var(--warn);
  }

  small,
  .note {
    color: var(--muted);
    font-size: 12px;
    overflow-wrap: anywhere;
  }
</style>
