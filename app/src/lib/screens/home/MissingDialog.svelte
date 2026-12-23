<!-- A recent file that was moved or deleted (08-04): remove it from the list, or locate it,
     so its conversions follow it. Closing the window changes nothing. -->
<script lang="ts">
  import { open as chooseFile } from "@tauri-apps/plugin-dialog";

  import { INPUT_EXTENSIONS, fileName, folderOf } from "#lib/convert.ts";
  import { forgetFile, relocateFile } from "#lib/history.svelte.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { showFailure } from "#lib/screens/settings/save.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";

  interface Props {
    /** The window is shown. */
    open: boolean;
    /** The file that cannot be found. */
    path: string;
  }

  let { open = $bindable(), path }: Props = $props();

  async function remove() {
    open = false;
    await forgetFile(path).catch(showFailure);
  }

  async function locate() {
    const found = await chooseFile({
      multiple: false,
      directory: false,
      defaultPath: folderOf(path),
      filters: [{ name: t("file.filter"), extensions: INPUT_EXTENSIONS }],
    });
    if (!found) return;
    open = false;
    await relocateFile(path, found).catch(showFailure);
  }
</script>

<Modal bind:open title={t("home.missingTitle", { name: fileName(path) })}>
  <p>{t("home.missingText")}</p>
  <p class="folder mono">{folderOf(path)}</p>

  {#snippet footer()}
    <Button onclick={remove}>{t("home.removeFromList")}</Button>
    <Button variant="primary" onclick={locate}>{t("home.locate")}</Button>
  {/snippet}
</Modal>

<style>
  p {
    margin: 0;
    font-size: 13px;
  }

  .folder {
    overflow: hidden;
    color: var(--muted);
    font-size: 11.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
