<!-- Where the body starts in the Word template of one language, from its card's WORD "⋯"
     or the check's "Changer le début du corps" (4.2). The choice is a draft until Save. -->
<script lang="ts">
  import type * as api from "#lib/api/profile.ts";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import Select from "#lib/ui/Select.svelte";

  interface Props {
    /** The profile name. */
    name: string;
    lang: string;
    /** Where the body starts now. */
    start: api.BodyStart;
    onapply: (start: api.BodyStart) => void;
    onclose: () => void;
  }

  let { name, lang, start, onapply, onclose }: Props = $props();

  /** The places a body can start at, in the order of the list. */
  const BODY_STARTS: { value: api.BodyStart; label: MessageKey }[] = [
    { value: "marker", label: "body.marker" },
    { value: "after-toc", label: "body.afterToc" },
    { value: "first-heading", label: "body.firstHeading" },
    { value: "replace-all", label: "body.replaceAll" },
  ];

  let open = $state(true);
  // svelte-ignore state_referenced_locally
  let chosen = $state(start);
</script>

<Modal bind:open title={t("body.heading")} subtitle={`${name} · ${lang.toUpperCase()}`} {onclose}>
  <p class="hint" id="body-start-hint">{t("body.hint")}</p>
  <Select
    id="body-start"
    labelledby="body-start-hint"
    options={BODY_STARTS.map((item) => ({ value: item.value, label: t(item.label) }))}
    value={chosen}
    onchange={(value) => (chosen = value as api.BodyStart)}
  />
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button
      variant="primary"
      onclick={() => {
        open = false;
        onapply(chosen);
      }}
    >
      {t("body.apply")}
    </Button>
  {/snippet}
</Modal>

<style>
  .hint {
    margin: 0;
    color: var(--muted);
    font-size: 12.5px;
  }
</style>
