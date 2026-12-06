<!-- Adding a theme to a profile with Word templates only (V4-D12): the built-in theme it
     starts from, chosen in the gallery. The theme is saved at once; its look is then set in
     Appearance. The same gallery starts a new profile from a theme (4.2), as a draft. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import { DEFAULT_THEME } from "$lib/parts";
  import Button from "$lib/ui/Button.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import ThemeGallery from "./ThemeGallery.svelte";

  interface Props {
    /** The profile name. */
    name: string;
    /** The theme starts a new profile, not saved yet. */
    start?: boolean;
    onadd: (base: string) => void;
    onclose: () => void;
  }

  let { name, start = false, onadd, onclose }: Props = $props();

  let open = $state(true);
  let base = $state(DEFAULT_THEME);
</script>

<Modal
  bind:open
  title={t(start ? "start.themeTitle" : "addTheme.title")}
  subtitle={name || undefined}
  width="large"
  {onclose}
>
  <p class="hint">{t(start ? "start.themeIntro" : "addTheme.intro")}</p>
  <ThemeGallery selected={base} onselect={(id) => (base = id)} purposes label={t("appearance.base")} />
  {#if !start}<p class="hint">{t("editor.savedAtOnce")}</p>{/if}
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button
      variant="primary"
      onclick={() => {
        open = false;
        onadd(base);
      }}
    >
      {t(start ? "start.themeChoose" : "addTheme.add")}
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
