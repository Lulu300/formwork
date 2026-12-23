<!-- "Inspect a Word template" (SPEC §14): what the engine finds in a template file before
     any profile exists, read-only: the fields it proposes, the places of the template, the
     styles it names and its warnings. Nothing is saved; "Create a profile from it" hands
     the same file to the creation flow. -->
<script lang="ts">
  import type { BodyStart, ProfileField } from "#lib/api/profile.ts";
  import type { ProfilePlace } from "#lib/api/templates.ts";
  import * as resultsApi from "#lib/api/results.ts";
  import WarningList from "#lib/components/WarningList.svelte";
  import { fileName } from "#lib/convert.ts";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { fieldLabel, t } from "#lib/i18n/current.svelte.ts";
  import { languageName } from "#lib/profiles/list.ts";
  import { targetKind, targetName } from "#lib/profiles/targets.ts";
  import Banner from "#lib/ui/Banner.svelte";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import { type Inspection, inspectFile, namedStyles } from "./inspect";
  import { PLACE_KINDS } from "./shared";

  interface Props {
    /** The template file to read. */
    file: string;
    /** Starts a new profile from the file. */
    oncreate: (file: string) => void;
    onclose: () => void;
  }

  let { file, oncreate, onclose }: Props = $props();

  const BODY_STARTS: Record<BodyStart, MessageKey> = {
    marker: "body.marker",
    "after-toc": "body.afterToc",
    "first-heading": "body.firstHeading",
    "replace-all": "body.replaceAll",
  };
  const PARTS: Record<ProfilePlace["part"], MessageKey> = {
    cover: "place.cover",
    header: "place.header",
    footer: "place.footer",
  };

  let open = $state(true);
  let found = $state<Inspection | null>(null);
  let failure = $state<string | null>(null);

  $effect(() => {
    inspectFile(file)
      .then((inspection) => (found = inspection))
      .catch((e) => (failure = resultsApi.commandError(e).message));
  });

  const fields = $derived(Object.entries(found?.variant.fields ?? {}));
  const styles = $derived(found ? namedStyles(found.variant) : []);
  const bodyStart = $derived(found?.variant.body?.start);

  /** The text shown for a field: its label, else the usual name of its key. */
  const label = (key: string, field: ProfileField) => field.label?.trim() || fieldLabel(key);

  /** Where a place is: its part, the label next to it, and its rank among identical texts. */
  function where(place: ProfilePlace): string {
    const named = place.label && place.label !== place.text ? `, ${place.label}` : "";
    const rank = place.occurrence > 1 ? ` · #${place.occurrence}` : "";
    return `${t(PARTS[place.part])}${named}${rank}`;
  }

  function create() {
    open = false;
    oncreate(file);
  }
</script>

<Modal
  bind:open
  title={t("inspect.title")}
  subtitle={found
    ? t("inspect.subtitle", { file: fileName(file), language: languageName(found.lang) })
    : fileName(file)}
  width="large"
  {onclose}
>
  {#if failure}
    <Banner tone="error">{t("inspect.failed", { message: failure })}</Banner>
  {:else if !found}
    <p class="note loading"><Spinner label={t("inspect.loading")} />{t("inspect.loading")}</p>
  {:else}
    <p class="note">{t("inspect.readOnly")}</p>

    <section aria-labelledby="inspect-fields">
      <h3 id="inspect-fields">
        {t("inspect.fields")}<span class="count">{fields.length}</span>
      </h3>
      {#if fields.length === 0}
        <p class="note">{t("inspect.noFields")}</p>
      {:else}
        <ul class="rows">
          {#each fields as [key, field] (key)}
            {@const kind = field.target ? targetKind(field.target) : null}
            <li class:off={field.disabled}>
              <strong>{label(key, field)}</strong>
              <code class="key">{key}</code>
              <span class="target">
                {#if kind && field.target}
                  <Icon name={PLACE_KINDS[kind].icon} size={14} />
                  <span title={field.target}>{targetName(field.target)}</span>
                {:else}
                  {t("inspect.noPlace")}
                {/if}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section aria-labelledby="inspect-places">
      <h3 id="inspect-places">
        {t("inspect.places")}<span class="count">{found.places.length}</span>
      </h3>
      {#if found.places.length === 0}
        <p class="note">{t("inspect.noPlaces")}</p>
      {:else}
        <ul class="rows">
          {#each found.places as place (place.target)}
            {@const kind = targetKind(place.target)}
            <li>
              <span class="target">
                {#if kind}<Icon name={PLACE_KINDS[kind].icon} size={14} />{/if}
                <span>{place.kind === "text" ? `« ${place.text} »` : place.text || targetName(place.target)}</span>
              </span>
              <span class="where">{where(place)}</span>
              <span class="used">
                {place.used_by.length > 0
                  ? t("inspect.usedBy", {
                      names: place.used_by.map((key) => found?.variant.fields[key]?.label?.trim() || fieldLabel(key)).join(", "),
                    })
                  : place.proposed
                    ? t("inspect.proposed")
                    : ""}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section aria-labelledby="inspect-styles">
      <h3 id="inspect-styles">{t("inspect.styles")}</h3>
      {#if bodyStart}<p class="line">{t("inspect.bodyStart", { where: t(BODY_STARTS[bodyStart]) })}</p>{/if}
      {#if styles.length === 0}
        <p class="note">{t("inspect.noStyles")}</p>
      {:else}
        <ul class="rows">
          {#each styles as [role, name] (role)}
            <li>
              <strong>{t(`advanced.role.${role}`)}</strong>
              <span class="where">{name}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <WarningList warnings={found.warnings} />
  {/if}
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.close")}</Button>
    <Button variant="primary" disabled={!found} onclick={create}>{t("inspect.create")}</Button>
  {/snippet}
</Modal>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  h3 {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 6px 0 0;
    font-size: 14px;
    font-weight: 600;
  }

  .count {
    color: var(--muted);
    font-size: 12.5px;
    font-weight: 500;
  }

  .note,
  .line {
    margin: 0;
    color: var(--muted);
    font-size: 12.5px;
  }

  .loading {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .rows {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0;
    border-radius: 9px;
    box-shadow: inset 0 0 0 1px var(--rule);
    list-style: none;
    font-size: 13px;
  }

  .rows li {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr) minmax(0, 1fr);
    align-items: center;
    gap: 4px 12px;
    padding: 7px 12px;
    overflow-wrap: anywhere;
  }

  .rows li + li {
    border-top: 1px solid var(--rule);
  }

  .rows li.off {
    color: var(--muted);
  }

  .key {
    color: var(--muted);
    font-family: var(--font-mono);
    font-size: 11.5px;
  }

  .target {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .target :global(svg) {
    flex: none;
    color: var(--muted);
  }

  .where,
  .used {
    color: var(--muted);
    font-size: 12px;
  }
</style>
