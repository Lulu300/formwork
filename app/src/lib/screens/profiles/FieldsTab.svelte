<!-- The Fields tab of the editor (05-02, 05-06 to 05-08): the fields of the chosen variant
     with their label and key, place, format and state, in the order of the conversion form
     and the starter, each moved up or down by its arrows (Alt+↑ and Alt+↓ on a row too);
     one row opens to edit it. Below,
     the fields the template suggests, to add or to give to a field already there
     ("Associer à…", TPL-22); "Add a field" opens a window (08-12). A link under the intro
     opens the help on how Formwork finds and marks fields (Settings › Profiles and fields).
     Under the fields, the document properties with their link switch, enabled only when the
     engine can make the link, else off with the reason (TPL-40). -->
<script lang="ts">
  import LoadFailed from "#lib/ui/LoadFailed.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import { onDestroy, tick, untrack } from "svelte";

  import type { ProfileField } from "#lib/api/profile.ts";
  import type { ProfilePlace, PropertyLink } from "#lib/api/templates.ts";
  import * as templatesApi from "#lib/api/templates.ts";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { fieldLabel, t } from "#lib/i18n/current.svelte.ts";
  import { VERSION_FORMATS, fromLdml } from "#lib/profiles/formats.ts";
  import {
    type FieldRow,
    type FieldState,
    aliasKey,
    newRow,
    splitPlaces,
    toField,
    uniqueKey,
  } from "#lib/profiles/rows.ts";
  import { linkSwitch, listedProperties, propertyRow, targetKind, targetName } from "#lib/profiles/targets.ts";
  import FieldsHelp from "#lib/screens/settings/FieldsHelp.svelte";
  import Badge from "#lib/ui/Badge.svelte";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import IconButton from "#lib/ui/IconButton.svelte";
  import Menu from "#lib/ui/Menu.svelte";
  import Switch from "#lib/ui/Switch.svelte";
  import { showToast } from "#lib/ui/toasts.svelte.ts";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import FieldEditor from "./FieldEditor.svelte";
  import { dateExamples, PLACE_KINDS } from "./shared";
  import VariantSwitch from "./VariantSwitch.svelte";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
  }

  let { editor, attempt }: Props = $props();

  let places = $state.raw<ProfilePlace[]>([]);
  let suggestions = $state.raw<Record<string, Record<string, ProfileField>>>({});
  let opened = $state<number | null>(null);
  let highlighted = $state<number | null>(null);
  let adding = $state(false);
  let examples = $state.raw<Record<string, string>>({});
  let list = $state<HTMLElement>();
  /** Whether each listed property can be linked with the rows being edited, as the engine says. */
  let links = $state.raw<PropertyLink[]>([]);

  const lang = $derived(editor.lang);
  /** Only a language with a Word template has places in it: the column and the picker are hidden otherwise. */
  const word = $derived(editor.wordLanguages.includes(lang));
  const rows = $derived(editor.rows[lang] ?? []);
  const labels = $derived(Object.fromEntries(rows.map((row) => [row.key, label(row)])));
  const suggested = $derived(
    Object.entries(suggestions[lang] ?? {}).filter(
      ([, field]) => !rows.some((row) => row.target === field.target),
    ),
  );
  const STATES: Record<FieldState, { label: MessageKey; tone: "jade" | "neutral" }> = {
    required: { label: "fields.required", tone: "jade" },
    optional: { label: "fields.optional", tone: "neutral" },
    disabled: { label: "fields.disabled", tone: "neutral" },
  };

  /** The name a field shows: its label, else the usual name of its key. */
  function label(row: Pick<FieldRow, "key" | "label">): string {
    return row.label.trim() || fieldLabel(row.key);
  }

  /**
   * What decides which fields use which place: the keys and targets. A label, a default or
   * a format edit leaves it the same, so the places are not read again for it.
   */
  const usage = $derived(JSON.stringify(rows.map((row) => [row.key, row.target.trim()])));

  // The places of the variant's template, with the fields being edited that use them.
  $effect(() => {
    const from = editor.placesFrom;
    const current = lang;
    void usage;
    if (!from || !current) return;
    const fields = untrack(() => Object.fromEntries(rows.map((row) => [row.key, toField(row)])));
    let stale = false;
    const timer = setTimeout(() => {
      const request =
        "file" in from
          ? templatesApi.templatePlaces(from.file, fields)
          : templatesApi.profilePlaces(from.id, current, fields);
      request
        .then((read) => !stale && (places = read))
        .catch(() => !stale && (places = []));
    }, 150);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  });

  // The suggested fields of an installed profile; they change with its templates.
  $effect(() => {
    const id = editor.id;
    void Object.values(editor.saved.variants).map((variant) => variant.template);
    if (id === null) return;
    templatesApi
      .profileSuggestions(id)
      .then((read) => (suggestions = read))
      .catch(() => (suggestions = {}));
  });

  // The examples of the date formats in the list, written by the engine.
  $effect(() => {
    const formats = [...new Set(rows.map((row) => row.format).filter((format) => format && !isVersion(format)))];
    const current = lang;
    let stale = false;
    void dateExamples(formats, current).then((written) => !stale && (examples = written));
    return () => (stale = true);
  });

  const isVersion = (format: string) => VERSION_FORMATS.some((version) => version.format === format);

  /** What the place column says about a row: its kind, then its format. */
  function placeLine(row: FieldRow): string {
    const kind = targetKind(row.target);
    const parts = kind ? [t(PLACE_KINDS[kind].label)] : [];
    if (row.format) {
      const shown = isVersion(row.format)
        ? VERSION_FORMATS.find((version) => version.format === row.format)?.first
        : (examples[row.format] ?? fromLdml(row.format));
      parts.push(t("fields.formatExample", { example: shown ?? row.format }));
    }
    return parts.join(" · ");
  }

  /** What a row writes at its place, as the list shows it. */
  function placeText(row: Pick<FieldRow, "target" | "options">): string {
    if (!row.target) return "—";
    const kind = targetKind(row.target);
    if (kind === "choice" && row.options.length > 0) return row.options.join(" · ");
    return kind === "text" ? `« ${targetName(row.target)} »` : targetName(row.target);
  }

  /** Adds a row as optional, then shows it (08-12). */
  async function addRow(row: FieldRow) {
    editor.rows[lang] = [...rows, row];
    await show(row.uid);
  }

  let highlightTimer: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(highlightTimer));

  /** Scrolls to a row, opens it and highlights it for a moment. */
  async function show(uid: number) {
    opened = uid;
    highlighted = uid;
    await tick();
    list?.querySelector(`[data-row="${uid}"]`)?.scrollIntoView({ block: "center", behavior: "smooth" });
    clearTimeout(highlightTimer);
    highlightTimer = setTimeout(() => {
      if (highlighted === uid) highlighted = null;
    }, 1200);
  }

  // The fix "place this field again" of the check opens the row of its field.
  $effect(() => {
    const focus = editor.focus;
    if (focus?.kind !== "field") return;
    editor.focus = null;
    const row = rows.find((candidate) => candidate.key === focus.key);
    if (row) void show(row.uid);
  });

  /** The fields that can take a suggested place: the disabled ones, then the others of its kind. */
  function candidates(field: ProfileField): FieldRow[] {
    const kind = targetKind(field.target ?? "");
    const disabled = rows.filter((row) => row.state === "disabled");
    const same = rows.filter((row) => row.state !== "disabled" && targetKind(row.target) === kind);
    return [...disabled, ...same];
  }

  /** Gives the place of the suggested `field` to `row` (TPL-22), then shows it. */
  async function associate(row: FieldRow, field: ProfileField) {
    if (editor.associate(row.uid, field) === "differ") {
      const counts = { old: row.options.length, new: field.options?.length ?? 0 };
      showToast({ message: t("fields.associateOptions", { name: label(row), ...counts }) });
    }
    await show(row.uid);
  }

  /** Splits `row` into one field per place, then shows the first new one. */
  async function split(row: FieldRow, parts: ProfilePlace[]) {
    const [, added] = editor.split(row.uid, parts, label(row));
    if (added !== undefined) await show(added);
  }

  /** The properties the variant links, in the draft. */
  const linked = $derived(editor.family.variants[lang]?.linked_properties ?? []);
  /** The properties listed with their link (TPL-40). */
  const properties = $derived(listedProperties(rows, linked));
  /** What decides whether a property can be linked: the fields' keys, sources, targets and states. */
  const linkUsage = $derived(
    JSON.stringify([rows.map((row) => [row.key, row.source, row.target.trim(), row.state]), properties]),
  );

  // Whether each listed property can be linked in the variant's template, with the rows being edited.
  $effect(() => {
    const from = editor.placesFrom;
    const current = lang;
    void linkUsage;
    if (!from || !current || !word) return;
    const query = untrack(() => ({
      fields: Object.fromEntries(rows.map((row) => [row.key, toField(row)])),
      linked: [...linked],
      names: [...properties],
    }));
    let stale = false;
    const timer = setTimeout(() => {
      const request =
        "file" in from ? templatesApi.templateLinks(from.file, query) : templatesApi.profileLinks(from.id, current, query);
      request.then((read) => !stale && (links = read)).catch(() => !stale && (links = []));
    }, 150);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  });

  /** The link switch of the property `name`, from the engine's answer for it. */
  const switchOf = (name: string) =>
    linkSwitch(
      name,
      links.find((state) => state.property === name),
      linked,
      rows,
    );

  /** Adds the field that writes the property `name`, then shows it. */
  const addProperty = (name: string) => addRow(propertyRow(name, taken(), fieldLabel));

  function removeRow(uid: number) {
    editor.rows[lang] = rows.filter((row) => row.uid !== uid);
    opened = null;
  }

  const taken = (except?: number) => rows.filter((row) => row.uid !== except).map((row) => row.key);

  /** Moves a row one place up or down, keeping the focus on what moved it, else on the row once at an end. */
  async function move(uid: number, step: -1 | 1, focus: "row" | "up" | "down") {
    if (!editor.moveRow(uid, step)) return;
    await tick();
    const find = (name: string) => list?.querySelector<HTMLButtonElement>(`[data-row="${uid}"] [data-move="${name}"]`);
    const control = find(focus);
    (control && !control.disabled ? control : find("row"))?.focus();
  }

  /** Alt+↑ and Alt+↓ on a row move it. */
  function rowKey(event: KeyboardEvent, uid: number) {
    const step = event.altKey ? { ArrowUp: -1 as const, ArrowDown: 1 as const }[event.key] : undefined;
    if (!step) return;
    event.preventDefault();
    void move(uid, step, "row");
  }
</script>

<div class="head">
  <div>
    <h3>{t("fields.heading")}</h3>
  </div>
  {#if editor.languages.length > 0}
    <div class="tools">
      <VariantSwitch {editor} {attempt} />
      <Button size="small" variant="outline" onclick={() => (adding = true)}>
        <Icon name="plus" size={13} />{t("fields.add")}
      </Button>
    </div>
  {/if}
</div>
<p class="hint">{t("fields.intro")}</p>
<FieldsHelp links={[{ anchor: "auto", label: t("fields.help") }]} />

{#if editor.languages.length === 0}
  <p class="empty">{t("editor.templateFirst")}</p>
{:else}
  <div class="table" class:no-place={!word} bind:this={list}>
    <div class="row header" aria-hidden="true">
      <span>{t("fields.columnField")}</span>
      {#if word}<span>{t("fields.columnPlace")}</span>{/if}
      <span>{t("fields.columnState")}</span>
    </div>
    {#each rows as row, at (row.uid)}
      {@const kind = targetKind(row.target)}
      {@const open = opened === row.uid}
      <div class="item" class:open class:highlighted={highlighted === row.uid} data-row={row.uid}>
        <div class="line">
          <button
            type="button"
            class="row"
            class:disabled={row.state === "disabled"}
            aria-expanded={open}
            data-move="row"
            onclick={() => (opened = open ? null : row.uid)}
            onkeydown={(event) => rowKey(event, row.uid)}
          >
            <span class="name">
              <span>{label(row)}</span>
              <code>{row.key}</code>
            </span>
            {#if word}
              <span class="place">
                <span class="icon"><Icon name={kind ? PLACE_KINDS[kind].icon : "warn"} size={14} /></span>
                <span class="text">
                  <span>{placeText(row)}</span>
                  <small>{placeLine(row)}</small>
                </span>
              </span>
            {/if}
            <span class="state">
              <Badge tone={STATES[row.state].tone}>{t(STATES[row.state].label)}</Badge>
              <span class="chevron" class:turned={open}><Icon name="chevron-right" size={14} /></span>
            </span>
          </button>
          <span class="moves">
            <span class="up">
              <IconButton
                icon="chevron"
                size="small"
                label={t("fields.moveUp", { name: label(row) })}
                disabled={at === 0}
                data-move="up"
                onclick={() => move(row.uid, -1, "up")}
              />
            </span>
            <IconButton
              icon="chevron"
              size="small"
              label={t("fields.moveDown", { name: label(row) })}
              disabled={at === rows.length - 1}
              data-move="down"
              onclick={() => move(row.uid, 1, "down")}
            />
          </span>
        </div>
        {#if open}
          <FieldEditor
            {row}
            {rows}
            {word}
            {places}
            taken={taken(row.uid)}
            {labels}
            {lang}
            aliases={editor.family.variants[lang]?.option_aliases?.[aliasKey(row)]}
            onalias={(alias, option) => editor.addAlias(row, alias, option)}
            onunalias={(alias) => editor.removeAlias(row, alias)}
            onremove={() => removeRow(row.uid)}
          />
          {@const parts = splitPlaces(row, places)}
          {#if parts.length > 1}
            <div class="split">
              <p>{t("fields.splitText", { count: parts.length })}</p>
              <Button size="small" onclick={() => split(row, parts)}>{t("fields.split")}</Button>
            </div>
          {/if}
        {/if}
      </div>
    {/each}
  </div>

  {#if word && properties.length > 0}
    <h3 class="suggested-heading">{t("fields.properties")}</h3>
    <p class="hint">{t("fields.propertiesHint")}</p>
    <div class="properties">
      {#each properties as name (name)}
        {@const { checked, disabled, reason } = switchOf(name)}
        <div class="property">
          <Switch
            {checked}
            {disabled}
            onchange={(on) => editor.setLinked(lang, name, on)}
            hint={reason ? t(reason.key, reason.params) : undefined}
          >
            {t("fields.linkSwitch", { name })}
          </Switch>
          {#if reason?.add}
            <div class="add">
              <Button size="small" onclick={() => addProperty(name)}>
                <Icon name="plus" size={13} />{t("fields.linkAdd")}
              </Button>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  {#if suggested.length > 0}
    <h3 class="suggested-heading">
      {t("fields.suggested")} <span class="hint">{t("fields.suggestedHint")}</span>
    </h3>
    <div class="table">
      {#each suggested as [key, field] (key)}
        {@const kind = targetKind(field.target ?? "")}
        {@const shown = { key, label: field.label ?? "", target: field.target ?? "", options: field.options ?? [] }}
        <div class="row suggestion">
          <span class="name">
            <span>{label(shown)}</span>
            <code>{key}</code>
          </span>
          <span class="place">
            <span class="icon"><Icon name={kind ? PLACE_KINDS[kind].icon : "warn"} size={14} /></span>
            <span class="text">
              <span>{placeText(shown)}</span>
              <small>{kind ? t(PLACE_KINDS[kind].label) : ""}</small>
            </span>
          </span>
          <span class="state">
            <Badge>{t("fields.suggestedBadge")}</Badge>
            {#if candidates(field).length > 0}
              <Menu
                heading={t("fields.associateHeading")}
                note={t("fields.associateNote")}
                items={candidates(field).map((row) => ({
                  label: label(row),
                  hint: row.state === "disabled" ? t("fields.disabled") : placeText(row),
                  onselect: () => void associate(row, field),
                }))}
                align="right"
              >
                {#snippet trigger()}{t("fields.associate")}{/snippet}
              </Menu>
            {/if}
            <Button size="small" onclick={() => addRow(newRow(uniqueKey(key, taken()), field))}>
              <Icon name="plus" size={13} />{t("fields.use")}
            </Button>
          </span>
        </div>
      {/each}
    </div>
  {/if}
{/if}

{#if adding}
  {#await import("./AddFieldDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: AddFieldDialog }}
    <AddFieldDialog
      {places}
      taken={taken()}
      {labels}
      {lang}
      profile={editor.family.name}
      onadd={(field) =>
        addRow(newRow(field.key, { label: field.label, target: field.target, ...(field.format ? { format: field.format } : {}) }))}
      onclose={() => (adding = false)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
  }

  .tools {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  h3 {
    margin: 0;
    font-size: 14.5px;
    font-weight: 500;
  }

  .hint,
  .empty {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
    font-weight: 400;
  }

  .table {
    --field-columns: minmax(0, 0.9fr) minmax(0, 1.4fr) auto;
    display: flex;
    flex-direction: column;
  }

  .table.no-place {
    --field-columns: minmax(0, 1fr) auto;
  }

  .row {
    display: grid;
    grid-template-columns: var(--field-columns);
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 7px 8px;
    border: 0;
    border-bottom: 1px solid var(--rule);
    background: none;
    color: inherit;
    text-align: left;
  }

  button.row {
    cursor: pointer;
  }

  button.row:hover {
    background: var(--hover);
  }

  .header {
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .header span:last-child {
    padding-right: 26px;
  }

  /* The header lines up with the rows, whose arrows sit outside the row button. */
  .table {
    --moves-width: 56px;
  }

  .header {
    width: calc(100% - var(--moves-width));
  }

  .line {
    display: flex;
    align-items: center;
    border-bottom: 1px solid var(--rule);
  }

  .line .row {
    flex: 1;
    min-width: 0;
    border-bottom: 0;
  }

  /* The arrows that move a field: quiet until the row is hovered or one has the focus. */
  .moves {
    display: flex;
    flex: none;
    gap: 2px;
    width: var(--moves-width);
    justify-content: center;
    opacity: 0.45;
    transition: opacity 0.12s;
  }

  .line:hover .moves,
  .moves:focus-within {
    opacity: 1;
  }

  .moves :global(.icon-button) {
    width: 24px;
    height: 24px;
  }

  .moves .up :global(svg) {
    transform: rotate(180deg);
  }

  .item.open {
    border-radius: var(--radius);
    background: var(--fill);
  }

  .item.highlighted {
    box-shadow: 0 0 0 2px var(--jade);
    transition: box-shadow 0.3s;
  }

  .disabled {
    opacity: 0.55;
  }

  .name,
  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .name span,
  .text span {
    overflow: hidden;
    color: var(--head);
    font-size: 13.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name code,
  .text small {
    color: var(--muted);
    font-size: 11.5px;
  }

  .place {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--muted);
  }

  .state {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }

  .chevron {
    display: inline-flex;
    color: var(--muted);
    transition: transform 0.12s;
  }

  .chevron.turned {
    transform: rotate(90deg);
  }

  .suggested-heading {
    margin-top: 10px;
  }

  /* What splitting does, with its button, under the open field. */
  .split {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
    padding: 10px 14px;
    border-top: 1px solid var(--rule);
    background: var(--jade-tint);
  }

  .split p {
    flex: 1 1 240px;
    margin: 0;
    font-size: 12.5px;
  }

  /* One document property with its link switch, and the fix when it cannot be linked. */
  .properties {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 8px;
  }

  .property {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px;
    border: 1px solid var(--line-in);
    border-radius: var(--radius);
  }

  .add {
    align-self: flex-start;
  }

  .suggested-heading .hint {
    margin-left: 8px;
  }

  .suggestion {
    margin-top: 6px;
    border: 1.5px dashed var(--line-in);
    border-radius: var(--radius);
  }

  @media (max-width: 1099.98px) {
    .row {
      grid-template-columns: minmax(0, 1fr) auto;
    }

    .row .place {
      grid-column: 1 / -1;
      grid-row: 2;
    }

    .header span:nth-child(2) {
      display: none;
    }
  }
</style>
