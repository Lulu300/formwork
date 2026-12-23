<!-- Where a field writes in the template: the kind of place, then a click in the list
     of the places of that kind the template has, each with its part and the fields that
     already use it, or a typed name (a new custom property, a text, `#n` for its n-th
     occurrence), checked as the profile reader checks it. The raw target stays visible,
     small. Links lead to the help on marking a place in Word or LibreOffice. -->
<script lang="ts">
  import type * as api from "#lib/api/templates.ts";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import {
    placeTargetKind,
    TARGET_KINDS,
    type TargetKind,
    targetError,
    targetKind,
    targetName,
  } from "#lib/profiles/targets.ts";
  import FieldsHelp from "#lib/screens/settings/FieldsHelp.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import { PLACE_KINDS } from "./shared";

  interface Props {
    places: api.ProfilePlace[];
    target: string;
    /** The key of the field being edited: it does not count as using its own place. */
    self: string;
    /** The label of each field, by key, for "used by". */
    labels: Record<string, string>;
    /** The language of the variant, for the list heading. */
    lang: string;
    onchange: (target: string) => void;
  }

  let { places, target, self, labels, lang, onchange }: Props = $props();

  const PARTS: Record<api.ProfilePlace["part"], MessageKey> = {
    cover: "place.cover",
    header: "place.header",
    footer: "place.footer",
  };

  const id = $props.id();
  // svelte-ignore state_referenced_locally
  let kind = $state<TargetKind>(targetKind(target) ?? "text");
  const shown = $derived(places.filter((place) => placeTargetKind(place.kind) === kind));
  /** The target is a name typed for this kind, not a place of the list. */
  const typedTarget = $derived(targetKind(target) === kind && !shown.some((place) => place.target === target));
  /** The target the box last sent and its text: the box keeps it while typing, even when it names a listed place. */
  let sent = $state<{ target: string; text: string } | null>(null);
  const typed = $derived(
    sent?.target === target && targetKind(target) === kind
      ? sent.text
      : typedTarget
        ? target.trim().slice(kind.length + 1)
        : "",
  );
  const error = $derived(typedTarget ? targetError(target.trim()) : null);

  function type(text: string) {
    sent = { target: text ? `${kind}:${text}` : "", text };
    onchange(sent.target);
  }

  /** Where a place is: its part, the label next to it, and its rank among identical texts. */
  function where(place: api.ProfilePlace): string {
    const label = place.label && place.label !== place.text ? `, ${place.label}` : "";
    const rank = place.occurrence > 1 ? ` · #${place.occurrence}` : "";
    return `${t(PARTS[place.part])}${label}${rank}`;
  }

  /** The other fields that write to a place. */
  const users = (place: api.ProfilePlace) => place.used_by.filter((key) => key !== self);
</script>

<div class="kinds" role="radiogroup" aria-label={t("place.kind")}>
  {#each TARGET_KINDS as option (option)}
    <button
      type="button"
      role="radio"
      aria-checked={kind === option}
      class="kind"
      onclick={() => (kind = option)}
    >
      <Icon name={PLACE_KINDS[option].icon} size={15} />
      {t(PLACE_KINDS[option].label)}
    </button>
  {/each}
</div>

{#if shown.length > 0}
  <div class="places">
    <p class="heading">{t("place.listHeading", { lang: lang.toUpperCase() })}</p>
    <ul role="listbox" aria-label={t("place.listHeading", { lang: lang.toUpperCase() })}>
      {#each shown as place (place.target)}
        {@const taken = users(place)}
        <li>
          <button
            type="button"
            role="option"
            aria-selected={place.target === target}
            class="place"
            onclick={() => onchange(place.target)}
          >
            <span class="text">{kind === "text" ? `« ${place.text} »` : place.text || targetName(place.target)}</span>
            <span class="where">{where(place)}</span>
            {#if taken.length > 0}
              <span class="used">{t("place.usedBy", { names: taken.map((key) => labels[key] ?? key).join(", ") })}</span>
            {/if}
          </button>
        </li>
      {/each}
    </ul>
  </div>
{/if}
<div class="typed">
  <label for="{id}-name">{t(shown.length > 0 ? "place.nameOther" : "place.name")}</label>
  <input
    id="{id}-name"
    type="text"
    value={typed}
    aria-invalid={error !== null}
    aria-describedby={error ? `${id}-error` : kind === "text" ? `${id}-hint` : undefined}
    oninput={(event) => type(event.currentTarget.value)}
  />
  {#if error}
    <p class="error" id="{id}-error" role="alert">{t(error)}</p>
  {:else if kind === "text"}
    <p id="{id}-hint">{t("place.occurrenceHint")}</p>
  {/if}
</div>
<FieldsHelp
  lead={t("place.help")}
  links={[
    { anchor: "mark-word", label: t("place.helpWord") },
    { anchor: "mark-libreoffice", label: t("place.helpLibreOffice") },
  ]}
/>
{#if target}<code class="raw">{target}</code>{/if}

<style>
  .kinds {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 6px;
  }

  .kind {
    display: grid;
    justify-items: center;
    gap: 3px;
    padding: 7px 4px;
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius);
    background: var(--fld-bg);
    color: var(--muted);
    font-size: 11.5px;
    line-height: 1.2;
    cursor: pointer;
  }

  .kind[aria-checked="true"] {
    border-color: var(--jade);
    box-shadow: inset 0 0 0 1px var(--jade);
    color: var(--title);
  }

  .places {
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius);
  }

  .heading {
    margin: 0;
    padding: 6px 10px;
    border-bottom: 1px solid var(--rule);
    color: var(--muted);
    font-size: 11.5px;
  }

  /* A long list scrolls in its own box in a tall window; in a short one, where that box
     would leave a few rows, the page scrolls instead. */
  ul {
    max-height: 190px;
    margin: 0;
    padding: 4px;
    overflow: auto;
    list-style: none;
  }

  @media (max-height: 799.98px) {
    ul {
      max-height: none;
      overflow: visible;
    }
  }

  .place {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 10px;
    width: 100%;
    padding: 6px 8px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    text-align: left;
    cursor: pointer;
  }

  .place:hover {
    background: var(--hover);
  }

  .place[aria-selected="true"] {
    box-shadow: inset 0 0 0 1.5px var(--jade);
  }

  .text {
    color: var(--head);
    font-size: 13px;
  }

  .where {
    color: var(--muted);
    font-size: 12px;
  }

  .used {
    margin-left: auto;
    padding: 1px 6px;
    border-radius: 4px;
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--muted);
    font-size: 11px;
  }

  .typed {
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--muted);
    font-size: 12px;
  }

  .typed p {
    margin: 0;
  }

  .typed .error {
    color: var(--warn);
  }

  .raw {
    color: var(--muted);
    font-size: 11px;
    overflow-wrap: anywhere;
  }
</style>
