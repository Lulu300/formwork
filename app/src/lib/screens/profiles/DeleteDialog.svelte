<!-- Deleting a profile (08-07): it names the profile by its name, as the title does, and
     its Word templates, or says it has none, and what else uses it, and offers to export
     it first. -->
<script lang="ts">
  import type * as api from "#lib/api/profile.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { wordLanguages } from "#lib/parts.ts";
  import { profileUsers } from "#lib/profiles.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import { plural } from "./shared";

  interface Props {
    profile: api.ProfileFamily;
    ondelete: () => void;
    onexport: () => void;
    onclose: () => void;
  }

  let { profile, ondelete, onexport, onclose }: Props = $props();

  let open = $state(true);
  let folders = $state<string[]>([]);

  /** The languages with a Word template: a theme-only language has none to remove. */
  const languages = $derived(wordLanguages(profile).map((lang) => lang.toUpperCase()));

  $effect(() => {
    void profileUsers.pinnedFolders(profile.id).then((names) => (folders = names));
  });
</script>

<Modal bind:open title={t("delete.title", { name: profile.name })} {onclose}>
  <div class="body">
    <span class="icon"><Icon name="warn" size={20} /></span>
    <div>
      <p>
        {#if languages.length > 0}
          {t("delete.text", {
            name: profile.name,
            templates: plural(languages.length, "delete.templatesOne", "delete.templatesOther"),
            languages: languages.join(", "),
          })}
        {:else}
          {t("delete.textNoTemplate", { name: profile.name })}
        {/if}
      </p>
      {#if profile.id === "default"}<p>{t("delete.builtInBack")}</p>{/if}
      {#each folders as folder (folder)}
        <p class="folder">{t("delete.pinnedFolder", { folder })}</p>
      {/each}
    </div>
  </div>
  {#snippet footer()}
    <span class="left"><Button onclick={onexport}>{t("delete.exportFirst")}</Button></span>
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button
      variant="destructive"
      onclick={() => {
        open = false;
        ondelete();
      }}
    >
      {t("delete.confirm")}
    </Button>
  {/snippet}
</Modal>

<style>
  .body {
    display: flex;
    gap: 12px;
  }

  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--warn-soft);
    color: var(--warn);
  }

  p {
    margin: 0 0 6px;
  }

  .folder {
    padding: 6px 10px;
    border-radius: var(--radius-sm);
    background: var(--fill);
    font-size: 13px;
  }

  .left {
    margin-right: auto;
  }
</style>
