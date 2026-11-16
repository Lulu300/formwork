<!-- The default profile of Settings › Conversion: a compact line with its cover and
     "Change…", which opens the profile picker in full in "default" mode (06-05). The
     built-in `default` stands for no choice. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import { nav } from "$lib/nav.svelte";
  import { profileDetails } from "$lib/profiles";
  import { findProfile, profileList } from "$lib/profiles.svelte";
  import PickerScreen from "$lib/screens/picker/PickerScreen.svelte";
  import ProfileCover from "$lib/screens/profiles/ProfileCover.svelte";
  import { appSettings } from "$lib/settings.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { pickerHooks } from "$lib/work.svelte";
  import { save } from "./save.svelte";
  import SettingRow from "./SettingRow.svelte";

  const chosen = $derived(appSettings.settings.default_profile);
  /** The chosen profile is no longer installed, e.g. after deleting every profile. */
  const gone = $derived(
    appSettings.missing_profile ??
      (chosen && profileList.profiles.length > 0 && !findProfile(chosen) ? chosen : null),
  );
  const profile = $derived(findProfile(gone ? "default" : (chosen ?? "default")));
  const sub = $derived(
    profile ? profileDetails(profile) || profile.id : "",
  );

  function pick() {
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

<SettingRow label={t("settings.profileLabel")}>
  {#snippet children()}
    <div class="line">
      {#if profile}
        <span class="cover"><ProfileCover id={profile.id} lang={profile.default_lang} name={profile.name} /></span>
        <span class="text">
          <span class="name">{profile.id === "default" && !chosen ? t("settings.builtInDefault") : profile.name}</span>
          <span class="sub">{sub}</span>
        </span>
      {/if}
      <Button size="small" onclick={pick}>{t("work.change")}</Button>
    </div>
  {/snippet}
</SettingRow>
{#if gone}
  <p class="gone" role="status">{t("settings.profileGone", { id: gone })}</p>
{/if}

<style>
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .cover {
    flex: none;
    width: 30px;
  }

  .text {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    line-height: 1.3;
  }

  .name,
  .sub {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name {
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
  }

  .sub {
    color: var(--muted);
    font-size: 11.5px;
  }

  .gone {
    margin: 4px 0 0;
    color: var(--warn);
    font-size: 12px;
  }
</style>
