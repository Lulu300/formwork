<!-- "Theme words" (4.2): the words the theme writes on its own (the contents title, "Page",
     the titles of the alerts…), one language at a time behind Variante. Each word has a plain
     label of where it shows, and an input whose placeholder is the default word; a changed
     word has a button to go back to it. The changes are a draft of this window until
     Apply, and of the editor until Save. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import { languageInText } from "#lib/profiles.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import IconButton from "#lib/ui/IconButton.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import SearchField from "#lib/ui/SearchField.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import Switch from "#lib/ui/Switch.svelte";
  import { plural } from "./shared";
  import { builtInTexts, builtInWords, hasBuiltInWords, loadBuiltInWords } from "./theme-catalog.svelte";
  import { changedWords, resetWord, WORD_GROUPS, wordLabel } from "./theme";

  interface Props {
    /** The profile name. */
    name: string;
    /** The profile's languages, behind Variante. */
    languages: string[];
    /** The language shown first. */
    lang: string;
    /** The words each language changes now, by language. */
    words: Record<string, Record<string, string>>;
    /** The draft of every language, when the user applies it. */
    onapply: (words: Record<string, Record<string, string>>) => void;
    onclose: () => void;
  }

  let { name, languages, lang: first, words, onapply, onclose }: Props = $props();

  let open = $state(true);
  // svelte-ignore state_referenced_locally
  let lang = $state(first);
  // svelte-ignore state_referenced_locally
  let draft = $state<Record<string, Record<string, string>>>(structuredClone($state.snapshot(words)));
  let query = $state("");
  let changedOnly = $state(false);

  $effect(() => languages.forEach(loadBuiltInWords));

  const own = $derived(draft[lang] ?? {});
  const defaults = $derived(Object.fromEntries((builtInWords.get(lang) ?? []).map((word) => [word.key, word.text])));
  const builtIn = $derived(hasBuiltInWords(lang));
  const language = $derived(languageInText(lang));
  const changed = $derived(changedWords(own, builtInTexts(lang)));
  const shown = (key: string) => own[key] || defaults[key] || "";

  /** The words of a group that the search and "Changed only" keep. */
  function visible(keys: string[]): string[] {
    const search = query.trim().toLocaleLowerCase();
    return keys.filter(
      (key) =>
        (!changedOnly || own[key]) &&
        (!search || [wordLabel(key), key, own[key] ?? "", defaults[key] ?? ""].some((text) => text.toLocaleLowerCase().includes(search))),
    );
  }

  const groups = $derived(WORD_GROUPS.map((group) => ({ ...group, keys: visible(group.keys) })).filter((group) => group.keys.length > 0));

  function edit(key: string, text: string) {
    draft[lang] = { ...own, [key]: text };
  }

  function apply() {
    open = false;
    onapply(draft);
  }
</script>

<Modal bind:open title={t("words.title")} subtitle={name} width="wide" {onclose}>
  {#snippet actions()}
    <span class="variant" id="words-variant">{t("editor.variant")}</span>
    <SegmentedControl
      options={languages.map((code) => ({ value: code, label: code.toUpperCase() }))}
      bind:value={lang}
      labelledby="words-variant"
    />
  {/snippet}

  <p class="hint">{t("words.intro")}</p>
  {#if !builtIn}
    <p class="note"><Icon name="warn" size={14} /><span><b>{t("words.noBuiltInTitle", { language })}</b> {t("words.noBuiltIn")}</span></p>
  {/if}
  <div class="toolbar">
    <div class="search"><SearchField bind:value={query} label={t("words.search")} /></div>
    <Switch bind:checked={changedOnly}>{t("words.changedOnly")}</Switch>
  </div>

  <div class="list">
    {#each groups as group (group.title)}
      <h3 class="caption">{t(group.title)}</h3>
      {#each group.keys as key (key)}
        {@const text = own[key] ?? ""}
        <div class="word">
          <label for="word-{key}" title={key}>{wordLabel(key)}</label>
          <input id="word-{key}" type="text" class:changed={text !== ""} placeholder={defaults[key]} value={text} oninput={(event) => edit(key, event.currentTarget.value)} />
          {#if text !== ""}
            <IconButton icon="refresh" size="small" label={t("words.reset")} onclick={() => (draft[lang] = resetWord(own, key))} />
          {/if}
        </div>
      {/each}
    {:else}
      <p class="hint">{t("words.none")}</p>
    {/each}
  </div>

  {#snippet footer()}
    <span class="status">
      {[
        ...(changed > 0 ? [plural(changed, "words.changedOne", "words.changedOther")] : []),
        t("words.example", { page: shown("page"), of: shown("of") }),
      ].join(" · ")}
    </span>
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button variant="primary" onclick={apply}>{t("words.apply")}</Button>
  {/snippet}
</Modal>

<style>
  .hint {
    margin: 0;
    color: var(--muted);
    font-size: 12.5px;
  }

  .caption {
    margin: 0;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .variant {
    color: var(--muted);
    font-size: 12.5px;
  }

  .note {
    display: flex;
    gap: 6px;
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  .note :global(svg) {
    flex: none;
    margin-top: 1px;
    color: var(--warn);
  }

  .note b {
    color: var(--head);
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .search {
    width: 280px;
  }

  /* The list scrolls under the search; the window keeps its height. */
  .list {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 220px 30px;
    column-gap: 12px;
    max-height: min(440px, 50vh);
    overflow: auto;
  }

  .list .caption {
    grid-column: 1 / -1;
    padding: 14px 0 6px;
  }

  .word {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: subgrid;
    align-items: center;
    padding: 4px 0;
    border-bottom: 1px solid var(--rule);
    font-size: 13.5px;
  }

  .word label {
    color: var(--head);
  }

  .word input.changed {
    border-color: var(--jade);
  }

  .status {
    margin-right: auto;
    color: var(--muted);
    font-size: 12.5px;
  }
</style>
