<!-- Step 1: the file to convert, dropped on the window or picked with a dialog. -->
<script lang="ts">
  import { fileName } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import DropZone from "$lib/ui/DropZone.svelte";
  import PathField from "$lib/ui/PathField.svelte";

  interface Props {
    /** The chosen file, if any. */
    path: string | null;
    /** A file is being dragged over the window. */
    dragging: boolean;
    /** The file cannot change now (a conversion runs). */
    disabled: boolean;
    /** Opens the file dialog. */
    onchoose: () => void;
  }

  let { path, dragging, disabled, onchoose }: Props = $props();
</script>

<Card title={t("file.heading")} step="01">
  {#if path && !dragging}
    <PathField name={fileName(path)} {path}>
      <Button {disabled} onclick={onchoose}>{t("file.change")}</Button>
    </PathField>
  {:else}
    <DropZone {dragging} title={t("file.drop")}>
      <Button variant={path ? "outline" : "primary"} {disabled} onclick={onchoose}>
        {path ? t("file.change") : t("file.choose")}
      </Button>
    </DropZone>
  {/if}
</Card>
