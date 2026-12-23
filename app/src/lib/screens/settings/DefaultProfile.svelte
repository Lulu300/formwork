<!-- The default profile of Settings › Conversion (06-03): a compact line with its cover,
     name, organization · kind and languages, "Back to the built-in profile" when another
     one is chosen, and "Change…", which opens the profile picker in full in "default"
     mode (06-05). The built-in `default` stands for no choice. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import { nav } from "#lib/nav.svelte.ts";
  import { profileDetails } from "#lib/profiles/list.ts";
  import { profileList } from "#lib/profiles.svelte.ts";
  import ProfileCover from "#lib/screens/profiles/ProfileCover.svelte";
  import { appSettings } from "#lib/settings.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import LangPills from "#lib/ui/LangPills.svelte";
  import { pickerHooks } from "#lib/work.svelte.ts";
  import LinkButton from "#lib/ui/LinkButton.svelte";
  import { save } from "./save.svelte";
  import { defaultProfileRow } from "./sections";

  const row = $derived(
    defaultProfileRow(appSettings.settings.default_profile, appSettings.missing_profile, profileList.profiles),
  );
  const profile = $derived(row.profile);
  const builtIn = $derived(profile?.id === "default" && profileList.builtInDefault);
  const details = $derived(profile ? profileDetails(profile) : "");

  async function pick() {
    const { default: PickerScreen } = await import("#lib/screens/picker/PickerScreen.svelte");
    nav.openOverlay(PickerScreen, {
      mode: "default" as const,
      current: profile?.id ?? "default",
      mostUsed: pickerHooks.mostUsed(),
      onpick: (id: string) => {
        nav.closeOverlay();
        void save({ default_profile: id === "default" ? null : id });
      },
      onclose: () => nav.closeOverlay(),
    });
  }
</script>

<div class="line">
  {#if profile}
    <span class="cover"><ProfileCover id={profile.id} lang={profile.default_lang} name={profile.name} /></span>
    <span class="text">
      <b class="name">{builtIn ? t("settings.builtInDefault") : profile.name}</b>
      <span class="sub">
        {#if details}<span class="details">{details}</span>{/if}
        <LangPills languages={row.languages} label={t("profiles.languages")} />
      </span>
    </span>
  {/if}
  {#if row.chosenOther}
    <LinkButton onclick={() => save({ default_profile: null })}>{t("settings.profileBuiltIn")}</LinkButton>
  {/if}
  <Button size="small" onclick={pick}>{t("work.change")}</Button>
</div>
{#if row.gone}
  <p class="gone" role="status">{t("settings.profileGone", { id: row.gone })}</p>
{/if}

<style>
  .line {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    padding: 8px 10px 8px 8px;
    border-radius: 10px;
    box-shadow: inset 0 0 0 1px var(--line-in);
  }

  .cover {
    flex: none;
    width: 34px;
    overflow: hidden;
    border-radius: 3px;
    box-shadow: 0 0 0 1px var(--rule);
  }

  .text {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .name,
  .details {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name {
    color: var(--head);
    font-size: 14px;
    font-weight: 600;
  }

  .sub {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .details {
    color: var(--muted);
    font-size: 12px;
  }

  /* The pills stay on one line after the details, which give way first. */
  .sub > :global(.pills) {
    flex: none;
    flex-wrap: nowrap;
  }

  .line :global(.link) {
    margin-right: 6px;
  }

  .gone {
    margin: 6px 0 0;
    color: var(--warn);
    font-size: 12px;
  }
</style>
