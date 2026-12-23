<!-- A profile in the list (04-01): its cover with what it produces, name,
     organization · kind and languages. On hover or keyboard focus the cover shows
     "Preview", "Edit", "Export…" and "Delete…". -->
<script lang="ts">
  import type * as api from "#lib/api/profile.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import PartsChip from "#lib/components/PartsChip.svelte";
  import { familyParts } from "#lib/parts.ts";
  import { profileDetails } from "#lib/profiles/list.ts";
  import { renderOf } from "#lib/profiles.svelte.ts";
  import Icon from "#lib/ui/Icon.svelte";
  import LangPills from "#lib/ui/LangPills.svelte";
  import ProfileCover from "./ProfileCover.svelte";

  interface Props {
    profile: api.ProfileFamily;
    onpreview: () => void;
    onedit: () => void;
    onexport: () => void;
    ondelete: () => void;
  }

  let { profile, onpreview, onedit, onexport, ondelete }: Props = $props();

  const languages = $derived(Object.keys(profile.variants));
  const rendering = $derived(languages.filter((lang) => renderOf(profile.id, lang)?.status === "running"));
  const details = $derived(profileDetails(profile));
  const parts = $derived(familyParts(profile));
</script>

<article class="card" aria-label={profile.name}>
  <div class="cover">
    <ProfileCover id={profile.id} lang={profile.default_lang} name={profile.name} />
    <span class="parts"><PartsChip {parts} /></span>
    <div class="actions">
      <button type="button" onclick={onpreview}><Icon name="eye" size={14} />{t("profiles.preview")}</button>
      <button type="button" onclick={onedit}><Icon name="pencil" size={14} />{t("profiles.edit")}</button>
      <button type="button" onclick={onexport}><Icon name="export" size={14} />{t("profiles.export")}</button>
      <button type="button" onclick={ondelete}><Icon name="trash" size={14} />{t("profiles.delete")}</button>
    </div>
  </div>
  <h3 class="name" title={profile.name}>{profile.name}</h3>
  {#if details}<p class="details" title={details}>{details}</p>{/if}
  <LangPills {languages} marked={rendering} label={t("profiles.languages")} />
</article>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    max-width: var(--list-card);
  }

  .cover {
    position: relative;
    margin-bottom: 8px;
  }

  /* What the profile produces, over the page's top left corner. */
  .parts {
    position: absolute;
    top: 6px;
    left: 6px;
    z-index: 1;
    display: flex;
    border-radius: 10px;
    box-shadow: 0 2px 6px rgb(0 0 0 / 18%);
  }

  .actions {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    gap: 7px;
    padding: 10px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--ink) 18%, transparent);
    opacity: 0;
    transition: opacity 0.12s;
  }

  .cover:hover .actions,
  .cover:focus-within .actions {
    opacity: 1;
  }

  .actions button {
    display: inline-flex;
    justify-content: center;
    align-items: center;
    gap: 6px;
    width: min(100%, 112px);
    height: 28px;
    border: 0;
    border-radius: var(--radius-sm);
    background: var(--card);
    box-shadow: var(--shadow-menu);
    color: var(--head);
    font-size: 12.5px;
    cursor: pointer;
  }

  .actions button:hover {
    background: var(--menu-hover);
  }

  .name {
    margin: 0;
    overflow: hidden;
    font-size: 13.5px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Two lines at most, so a long organization or kind keeps the card as tall as the others. */
  .details {
    display: -webkit-box;
    margin: 0 0 3px;
    overflow: hidden;
    color: var(--muted);
    font-size: 12px;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }
</style>
