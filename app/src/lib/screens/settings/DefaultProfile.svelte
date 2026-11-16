<!-- The default profile control of Settings › Conversion: today a list of the installed
     profiles. WP-39 replaces this component with the compact line and the shared profile
     picker; the screen only places it. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import { profileList } from "$lib/profiles.svelte";
  import { appSettings } from "$lib/settings.svelte";
  import Select from "$lib/ui/Select.svelte";
  import { save } from "./save.svelte";
  import SettingRow from "./SettingRow.svelte";

  // `default` is what "Built-in default" stands for.
  const options = $derived([
    { value: "", label: t("settings.builtInDefault") },
    ...profileList.profiles
      .filter((profile) => profile.id !== "default")
      .map((profile) => ({ value: profile.id, label: `${profile.name} (${profile.id})` })),
  ]);
</script>

<SettingRow label={t("settings.profileLabel")}>
  {#snippet children(labelId)}
    <Select
      labelledby={labelId}
      {options}
      value={appSettings.settings.default_profile ?? ""}
      onchange={(id) => save({ default_profile: id || null })}
    />
  {/snippet}
</SettingRow>
{#if appSettings.missing_profile}
  <p class="gone" role="status">{t("settings.profileGone", { id: appSettings.missing_profile })}</p>
{/if}

<style>
  .gone {
    margin: 4px 0 0;
    color: var(--warn);
    font-size: 12px;
  }
</style>
