<!-- "Add a field" (08-12): the label, the key made from it (editable) and the place. The
     field is added as optional. -->
<script lang="ts">
  import { onDestroy } from "svelte";

  import * as api from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import { uniqueKey } from "$lib/profiles";
  import Button from "$lib/ui/Button.svelte";
  import { debounced } from "$lib/ui/debounce";
  import Modal from "$lib/ui/Modal.svelte";
  import PlacePicker from "./PlacePicker.svelte";
  import { SLUG_DELAY } from "./shared";

  interface Props {
    places: api.ProfilePlace[];
    /** The keys of the variant's fields. */
    taken: string[];
    labels: Record<string, string>;
    lang: string;
    /** The profile name, for the subtitle. */
    profile: string;
    onadd: (field: { key: string; label: string; target: string }) => void;
    onclose: () => void;
  }

  let { places, taken, labels, lang, profile, onadd, onclose }: Props = $props();

  let open = $state(true);
  let label = $state("");
  let key = $state("");
  let target = $state("");
  let keyTyped = false;

  const valid = $derived(label.trim() !== "" && key.trim() !== "" && target.trim() !== "" && !taken.includes(key.trim()));

  // The key follows the label once typing pauses: the engine writes the slug.
  const suggestKey = debounced(async () => {
    const typed = label;
    const slug = uniqueKey(await api.slug(typed), taken);
    if (!keyTyped && label === typed) key = slug;
  }, SLUG_DELAY);
  onDestroy(suggestKey.cancel);

  function labelTyped() {
    if (!keyTyped) suggestKey();
  }
</script>

<Modal
  bind:open
  title={t("addField.title")}
  subtitle={t("addField.subtitle", { lang: lang.toUpperCase(), profile })}
  width="wide"
  {onclose}
>
  <div class="pair">
    <div class="field">
      <label for="new-field-label">{t("fields.label")}</label>
      <input id="new-field-label" type="text" bind:value={label} oninput={labelTyped} />
    </div>
    <div class="field">
      <label for="new-field-key">{t("fields.key")}</label>
      <input id="new-field-key" class="mono" type="text" bind:value={key} oninput={() => (keyTyped = true)} />
      <p class="hint">
        {taken.includes(key.trim()) ? t("fields.errorDuplicateKey", { key: key.trim() }) : t("addField.keyHint")}
      </p>
    </div>
  </div>
  <span class="caption">{t("fields.place")}</span>
  <PlacePicker {places} {target} self="" {labels} {lang} onchange={(next) => (target = next)} />
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button
      variant="primary"
      disabled={!valid}
      onclick={() => {
        open = false;
        onadd({ key: key.trim(), label: label.trim(), target });
      }}
    >
      {t("addField.confirm")}
    </Button>
  {/snippet}
</Modal>

<style>
  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  label,
  .caption {
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .hint {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }
</style>
