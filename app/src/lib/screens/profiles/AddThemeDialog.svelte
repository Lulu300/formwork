<!-- Adding a theme to a profile with Word templates only (V4-D12): the built-in theme it
     starts from, chosen in the gallery. The theme is saved at once; its look is then set in
     Appearance. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import { DEFAULT_THEME } from "$lib/parts";
  import Button from "$lib/ui/Button.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import ThemeGallery from "./ThemeGallery.svelte";

  interface Props {
    /** The profile name. */
    name: string;
    onadd: (base: string) => void;
    onclose: () => void;
  }

  let { name, onadd, onclose }: Props = $props();

  let open = $state(true);
  let base = $state(DEFAULT_THEME);
</script>

<Modal bind:open title={t("addTheme.title")} subtitle={name} width="large" {onclose}>
  <p class="hint">{t("addTheme.intro")}</p>
  <ThemeGallery selected={base} onselect={(id) => (base = id)} purposes label={t("appearance.base")} />
  <p class="hint">{t("editor.savedAtOnce")}</p>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button
      variant="primary"
      onclick={() => {
        open = false;
        onadd(base);
      }}
    >
      {t("addTheme.add")}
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
