<!-- The organization pill of the top bar (07-01, D23): a menu with every organization and
     its profile count, the profiles without one, and no filter. The choice filters the
     profile lists everywhere and is saved. Keyboard: the arrows, Home and End move,
     Enter or Space chooses, Escape closes. -->
<script lang="ts">
  import * as api from "$lib/api";
  import { plural } from "$lib/screens/profiles/shared";
  import { t } from "$lib/i18n/current.svelte";
  import { NO_ORGANIZATION, organizationCounts } from "$lib/organization";
  import { chooseOrganization, chosenOrganization } from "$lib/organization.svelte";
  import { profileList } from "$lib/profiles.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { moveIndex } from "$lib/ui/listbox";
  import { showToast } from "$lib/ui/toasts.svelte";

  const menuId = $props.id();
  let open = $state(false);
  let button = $state<HTMLButtonElement>();
  let entries = $state<HTMLButtonElement[]>([]);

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
  const pill = $derived(
    chosen === null ? null : chosen === NO_ORGANIZATION ? t("profiles.noOrganization") : chosen,
  );

  function show() {
    open = true;
    const at = Math.max(
      choices.findIndex((choice) => choice.value === chosen),
      0,
    );
    // The items exist once the menu is drawn.
    setTimeout(() => entries[at]?.focus());
  }

  function close(refocus: boolean) {
    open = false;
    if (refocus) button?.focus();
  }

  async function choose(value: string | null) {
    close(true);
    try {
      await chooseOrganization(value);
    } catch (e) {
      showToast({ tone: "error", message: t("error.prefix", { message: api.commandError(e).message }) });
    }
  }

  function onmenukey(event: KeyboardEvent, index: number) {
    if (event.key === "Escape") {
      event.preventDefault();
      close(true);
      return;
    }
    if (event.key === "Tab") {
      open = false;
      return;
    }
    const next = moveIndex(event.key, index, choices.map(() => true));
    if (next === null) return;
    event.preventDefault();
    entries[next]?.focus();
  }

  function onfocusout(event: FocusEvent) {
    const next = event.relatedTarget as Node | null;
    if (!next || !(event.currentTarget as HTMLElement).contains(next)) open = false;
  }
</script>

<div class="organization" {onfocusout}>
  <button
    bind:this={button}
    type="button"
    class="pill"
    class:on={chosen !== null}
    aria-haspopup="menu"
    aria-expanded={open}
    aria-controls={open ? menuId : undefined}
    title={t("organization.heading")}
    onclick={() => (open ? close(false) : show())}
    onkeydown={(event) => {
      if (event.key === "ArrowDown") {
        event.preventDefault();
        show();
      }
    }}
  >
    <Icon name="building" size={14} />
    {#if pill === null}
      <span class="all">{t("organization.all")}</span><span class="short">{t("organization.allShort")}</span>
    {:else}
      <span class="chosen">{pill}</span>
    {/if}
    <Icon name="chevron" size={12} />
  </button>
  {#if open}
    <div id={menuId} class="menu" role="menu" aria-label={t("organization.heading")}>
      <p class="heading" aria-hidden="true">{t("organization.heading")}</p>
      {#each choices as choice, index (choice.value ?? "*")}
        {#if index === 1}<span class="separator" role="separator"></span>{/if}
        <button
          bind:this={entries[index]}
          type="button"
          role="menuitemradio"
          class="item"
          aria-checked={choice.value === chosen}
          tabindex="-1"
          onclick={() => choose(choice.value)}
          onkeydown={(event) => onmenukey(event, index)}
        >
          <span class="label">{choice.label}</span>
          <small>{choice.hint}</small>
          {#if choice.value === chosen}<Icon name="check" size={13} />{/if}
        </button>
      {/each}
      <p class="note">{t("organization.note")}</p>
    </div>
  {/if}
</div>

<style>
  .organization {
    position: relative;
    flex: none;
  }

  .pill {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    max-width: 260px;
    height: 30px;
    padding: 0 10px;
    border: 0;
    border-radius: 15px;
    background: var(--fld-bg);
    box-shadow: inset 0 0 0 1px var(--fld-edge);
    color: var(--ink);
    font-size: 12.5px;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
  }

  .pill > :global(svg) {
    color: var(--muted);
  }

  .pill.on,
  .pill[aria-expanded="true"] {
    box-shadow: inset 0 0 0 1.5px var(--jade);
  }

  .pill.on {
    color: var(--title);
  }

  .pill.on > :global(svg:first-child) {
    color: var(--jade);
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .pill.on {
    background: color-mix(in srgb, var(--jade) 12%, var(--card));
  }

  .chosen {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .short {
    display: none;
  }

  .menu {
    position: absolute;
    z-index: 60;
    top: calc(100% + 5px);
    right: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
    width: 270px;
    padding: 5px;
    border-radius: 10px;
    background: var(--menu-bg);
    box-shadow: var(--shadow-menu);
  }

  .heading {
    margin: 4px 10px;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }

  .separator {
    height: 1px;
    margin: 4px 6px;
    background: var(--rule);
  }

  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 30px;
    padding: 4px 10px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--ink);
    font-size: 13px;
    text-align: left;
    white-space: nowrap;
    cursor: pointer;
  }

  .item:hover,
  .item:focus-visible {
    outline: none;
    background: var(--menu-hover);
  }

  .item[aria-checked="true"] {
    color: var(--title);
    font-weight: 600;
  }

  .label {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .item small {
    flex: 1;
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 400;
    text-align: right;
  }

  .item > :global(svg) {
    color: var(--jade);
  }

  .note {
    margin: 4px 10px 6px;
    color: var(--muted);
    font-size: 11.5px;
    line-height: 1.4;
  }

  @media (max-width: 1099.98px) {
    .all {
      display: none;
    }

    .short {
      display: inline;
    }

    .pill {
      max-width: 160px;
    }
  }
</style>
