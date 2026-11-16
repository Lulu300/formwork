<!-- 01 File, in the source card of the work screen: the file open, and "Change…", which
     picks another one. -->
<script lang="ts">
  import { fileName, folderOf } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import PathField from "$lib/ui/PathField.svelte";

  interface Props {
    path: string;
    /** The file cannot change now (a conversion runs). */
    disabled: boolean;
    /** Opens the file dialog. */
    onchoose: () => void;
  }

  let { path, disabled, onchoose }: Props = $props();
</script>

<div class="cell">
  <h2 class="step-title"><span class="step">01</span>{t("file.heading")}</h2>
  <PathField name={fileName(path)} path={folderOf(path)}>
    <Button {disabled} onclick={onchoose}>{t("work.change")}</Button>
  </PathField>
</div>

<style>
  .cell {
    min-width: 0;
  }
</style>
