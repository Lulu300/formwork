<!-- The Convert screen (SPEC §14): file → profile → fields → output → convert. -->
<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { ask, open, save } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";

  import * as api from "$lib/api";
  import FieldsSection from "$lib/components/FieldsSection.svelte";
  import FileSection from "$lib/components/FileSection.svelte";
  import OutputSection from "$lib/components/OutputSection.svelte";
  import ProfileSection from "$lib/components/ProfileSection.svelte";
  import ResultSection from "$lib/components/ResultSection.svelte";
  import {
    type Format,
    INPUT_EXTENSIONS,
    extensions,
    fileName,
    folderOf,
    inputFormat,
    missingFields,
    outputFormat,
    prefill,
  } from "$lib/convert";
  import { pickLanguage } from "$lib/i18n";
  import { setLanguage, t } from "$lib/i18n/current.svelte";

  let input = $state<string | null>(null);
  let format = $state<Format | null>(null);
  let profiles = $state<api.Profile[]>([]);
  let profile = $state("");
  let profileNotes = $state<string[]>([]);
  let form = $state<api.Form | null>(null);
  let values = $state<Record<string, string>>({});
  let allowMissing = $state(false);
  let writeBack = $state(true);
  let output = $state<string | null>(null);
  let dragging = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let result = $state<api.Output<api.Converted> | null>(null);
  let feedback = $state<HTMLElement>();

  const missing = $derived(form ? missingFields(form.fields, values) : []);
  const canConvert = $derived(input !== null && !busy && (missing.length === 0 || allowMissing));

  // Bring a new result or error into view: they appear below the Convert button.
  $effect(() => {
    if (result || error) feedback?.scrollIntoView({ block: "nearest" });
  });

  onMount(() => {
    api.locale().then((tag) => setLanguage(pickLanguage(tag)));
    loadProfiles();
    const unlisten = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "enter" || payload.type === "over") {
        dragging = true;
        return;
      }
      dragging = false;
      if (payload.type === "drop") {
        if (payload.paths.length === 1) choose(payload.paths[0]);
        else error = t("file.oneAtATime");
      }
    });
    return () => unlisten.then((stop) => stop());
  });

  /** Runs a command, showing its error instead of throwing. */
  async function attempt<T>(run: () => Promise<T>): Promise<T | undefined> {
    try {
      return await run();
    } catch (e) {
      error = t("error.prefix", { message: api.errorMessage(e) });
      return undefined;
    }
  }

  async function loadProfiles() {
    const listed = await attempt(api.listProfiles);
    if (!listed) return;
    profiles = listed.value;
    profileNotes = listed.warnings.map((w) => `${w.id}: ${w.message}`);
  }

  /** Loads the form of the Markdown input for `id`, or for the document's own profile. */
  async function loadForm(id?: string) {
    if (!input) return;
    const loaded = await attempt(() => api.form(input!, id));
    form = loaded ?? null;
    if (loaded) {
      profile = loaded.profile;
      values = prefill(loaded.fields, values);
    }
  }

  async function choose(path: string) {
    error = null;
    const kind = inputFormat(path);
    if (!kind) {
      error = t("file.unsupported", { name: fileName(path) });
      return;
    }
    input = path;
    format = kind;
    output = null;
    result = null;
    form = null;
    values = {};
    profile = "";
    if (kind === "md") await loadForm();
  }

  async function pickFile() {
    const path = await open({
      multiple: false,
      directory: false,
      filters: [{ name: t("file.filter"), extensions: INPUT_EXTENSIONS }],
    });
    if (path) await choose(path);
  }

  async function selectProfile(id: string) {
    error = null;
    profile = id;
    result = null;
    if (format === "md") await loadForm(id);
  }

  async function importProfile() {
    error = null;
    const file = await open({
      multiple: false,
      directory: false,
      filters: [{ name: t("profile.filter"), extensions: ["formwork-profile"] }],
    });
    if (!file) return;
    const imported = await attempt(() => api.importProfile(file));
    if (!imported) return;
    await loadProfiles();
    profileNotes = [...profileNotes, t("profile.imported", { name: imported.name })];
    if (input) await selectProfile(imported.id);
  }

  async function pickOutput() {
    if (!input || !format) return;
    const to = outputFormat(format);
    const path = await save({
      defaultPath: folderOf(input),
      filters: [{ name: t(to === "docx" ? "output.docx" : "output.md"), extensions: extensions(to) }],
    });
    if (path) output = path;
  }

  async function convert(force = false) {
    if (!input) return;
    error = null;
    result = null;
    busy = true;
    let replace = false;
    try {
      result = await api.convert({
        input,
        output: output ?? undefined,
        profile: profile || undefined,
        values: format === "md" ? values : undefined,
        allow_missing: allowMissing,
        write_back: format === "md" && writeBack,
        force,
      });
    } catch (e) {
      if (!force && api.isAlreadyExists(e)) {
        replace = await ask(t("overwrite.question", { message: e.message }), {
          title: t("overwrite.title"),
          kind: "warning",
          okLabel: t("overwrite.confirm"),
          cancelLabel: t("overwrite.cancel"),
        });
      } else {
        error = t("error.prefix", { message: api.errorMessage(e) });
      }
    } finally {
      busy = false;
    }
    if (replace) await convert(true);
  }
</script>

<main>
  <header>
    <h1>Formwork</h1>
    <p>{t("app.tagline")}</p>
  </header>

  <FileSection path={input} {dragging} onchoose={pickFile} />

  {#if input && format}
    <ProfileSection
      {profiles}
      selected={profile}
      fromDocument={format === "docx" || !form}
      notes={profileNotes}
      onselect={selectProfile}
      onimport={importProfile}
    />

    {#if form}
      <FieldsSection fields={form.fields} bind:values {missing} bind:allowMissing bind:writeBack />
    {/if}

    <OutputSection
      {input}
      format={outputFormat(format)}
      {output}
      onchange={pickOutput}
      onreset={() => (output = null)}
    />

    <div class="actions">
      <button type="button" class="primary" disabled={!canConvert} onclick={() => convert()}>
        {busy ? t("convert.busy") : t("convert.button")}
      </button>
    </div>
  {/if}

  <div bind:this={feedback} aria-live="polite">
    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}
    {#if result && input}
      <ResultSection
        {result}
        {input}
        onopen={(path) => attempt(() => api.openPath(path))}
        onreveal={(path) => attempt(() => api.revealPath(path))}
      />
    {/if}
  </div>
</main>

<style>
  main {
    max-width: 44rem;
    margin: 0 auto;
    padding: 1.5rem 1.5rem 2rem;
  }

  header h1 {
    margin: 0;
    font-size: 1.5rem;
  }

  header p {
    margin: 0.25rem 0 1.25rem;
    color: var(--muted);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    margin: 1.25rem 0;
  }

  .error {
    padding: 0.75rem 1rem;
    border-radius: var(--radius);
    background: var(--danger-soft);
    color: var(--danger);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
