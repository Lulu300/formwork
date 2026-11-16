<!-- A custom date format (08-13, D9): typed with French letters (JJ, MM, AAAA…), each
     letter group insertable with a click, the result written by the engine in the
     variant's language; stored in LDML letters. -->
<script lang="ts">
  import * as api from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import { DATE_LETTERS, fromLdml, toLdml } from "$lib/profiles";
  import Button from "$lib/ui/Button.svelte";
  import Modal from "$lib/ui/Modal.svelte";

  interface Props {
    /** The format in LDML letters; empty for none yet. */
    format: string;
    /** The language of the variant: month and day names follow it. */
    lang: string;
    /** The field the format is for. */
    field: string;
    onuse: (format: string) => void;
    onclose: () => void;
  }

  let { format, lang, field, onuse, onclose }: Props = $props();

  let open = $state(true);
  // svelte-ignore state_referenced_locally
  let typed = $state(fromLdml(format || "dd/MM/yyyy"));
  let input = $state<HTMLInputElement>();
  let example = $state("");
  let letters = $state<Record<string, string>>({});
  const today = new Date().toISOString().slice(0, 10);

  $effect(() => {
    void Promise.all(
      DATE_LETTERS.map(async ([french, ldml]) => [french, (await api.dateExample(today, ldml, lang)).value]),
    ).then((pairs) => (letters = Object.fromEntries(pairs)));
  });

  $effect(() => {
    const ldml = toLdml(typed);
    const timer = setTimeout(() => {
      api
        .dateExample(today, ldml, lang)
        .then((written) => (example = written.value))
        .catch(() => (example = ""));
    }, 150);
    return () => clearTimeout(timer);
  });

  /** Inserts a letter group where the cursor is. */
  function insert(letter: string) {
    const start = input?.selectionStart ?? typed.length;
    const end = input?.selectionEnd ?? typed.length;
    typed = typed.slice(0, start) + letter + typed.slice(end);
    requestAnimationFrame(() => {
      input?.focus();
      input?.setSelectionRange(start + letter.length, start + letter.length);
    });
  }
</script>

<Modal
  bind:open
  title={t("dateFormat.title")}
  subtitle={t("dateFormat.subtitle", { field, lang: lang.toUpperCase() })}
  {onclose}
>
  <label for="date-format">{t("dateFormat.format")}</label>
  <input id="date-format" class="mono" type="text" bind:this={input} bind:value={typed} />
  <p class="caption">{t("dateFormat.insert")}</p>
  <div class="letters">
    {#each ["JJ", "J", "MM", "MMM", "MMMM", "AA", "AAAA", "JJJJ"] as french (french)}
      <button type="button" class="letter" onclick={() => insert(french)}>
        <code>{french}</code><span>{letters[french] ?? ""}</span>
      </button>
    {/each}
  </div>
  <p class="example">{t("editor.gives")} <strong>{example}</strong></p>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button
      variant="primary"
      disabled={!typed.trim()}
      onclick={() => {
        open = false;
        onuse(toLdml(typed.trim()));
      }}
    >
      {t("dateFormat.use")}
    </Button>
  {/snippet}
</Modal>

<style>
  label,
  .caption {
    margin: 0;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .letters {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .letter {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    padding: 4px 8px;
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius-sm);
    background: var(--fld-bg);
    color: var(--muted);
    font-size: 12px;
    cursor: pointer;
  }

  .letter code {
    color: var(--title);
  }

  .example {
    margin: 0;
    color: var(--muted);
  }

  .example strong {
    color: var(--head);
    font-weight: 500;
  }
</style>
