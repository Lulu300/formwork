<!-- The organization pill of the top bar (07-01): a menu with every organization and
     its profile count, the profiles without one, and no filter. The choice filters the
     profile lists everywhere and is saved. -->
<script lang="ts">
  import * as api from "#lib/api/results.ts";
  import { plural } from "#lib/screens/profiles/shared.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { NO_ORGANIZATION, organizationCounts } from "#lib/organization.ts";
  import { chooseOrganization, chosenOrganization } from "#lib/organization.svelte.ts";
  import { profileList } from "#lib/profiles.svelte.ts";
  import Icon from "#lib/ui/Icon.svelte";
  import Menu from "#lib/ui/Menu.svelte";
  import { showToast } from "#lib/ui/toasts.svelte.ts";

  const chosen = $derived(chosenOrganization());
  /** The choices: no filter, then each organization, then the profiles without one. */
  const choices = $derived([
    { value: null, label: t("organization.all"), hint: t("organization.noFilter") },
    ...organizationCounts(profileList.profiles).map(({ name, count }) => ({
      value: name ?? NO_ORGANIZATION,
      label: name ?? t("profiles.noOrganization"),
      hint: plural(count, "profiles.countOne", "profiles.countOther"),
    })),
  ]);

  async function choose(value: string | null) {
    try {
      await chooseOrganization(value);
    } catch (e) {
      showToast({ tone: "error", message: t("error.prefix", { message: api.commandError(e).message }) });
    }
  }
</script>

<Menu
  items={choices.map(({ value, label, hint }) => ({
    label,
    hint,
    checked: value === chosen,
    onselect: () => choose(value),
  }))}
  title={t("organization.heading")}
  heading={t("organization.heading")}
  footer={t("organization.note")}
  on={chosen !== null}
  width={270}
  align="right"
  firstApart
>
  {#snippet trigger()}
    <span class="icon" class:on={chosen !== null}><Icon name="building" size={14} /></span>
    {#if chosen === null}
      <span class="all">{t("organization.all")}</span><span class="short">{t("organization.allShort")}</span>
    {:else}
      <span class="chosen">{chosen === NO_ORGANIZATION ? t("profiles.noOrganization") : chosen}</span>
    {/if}
    <span class="icon"><Icon name="chevron" size={12} /></span>
  {/snippet}
</Menu>

<style>
  .icon {
    display: grid;
    flex: none;
    color: var(--muted);
  }

  .icon.on {
    color: var(--jade);
  }

  .chosen {
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .short {
    display: none;
  }

  @media (max-width: 1099.98px) {
    .all {
      display: none;
    }

    .short {
      display: inline;
    }

    .chosen {
      max-width: 100px;
    }
  }
</style>
