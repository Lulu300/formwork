<!-- The Convert screen (SPEC §14): file → profile → fields → outputs → convert. -->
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
    DEFAULT_OUTPUTS,
    type DocumentFormat,
    INPUT_EXTENSIONS,
    type Outputs,
    extensions,
    fileName,
    folderOf,
    inFolder,
    inputFormat,
    missingFields,
    outputFormat,
    outputFormats,
    prefill,
    preselectProfile,
    toggleOutput,
  } from "$lib/convert";
  import type { MessageKey } from "$lib/i18n";
  import { t } from "$lib/i18n/current.svelte";
  import { profileList, reloadProfiles } from "$lib/profiles.svelte";
  import { appSettings } from "$lib/settings.svelte";

  interface Props {
    /** The screen is the one shown. */
    active: boolean;
    /** Shows this screen, e.g. when a file is dropped on another one. */
    onshow: () => void;
  }

  let { active, onshow }: Props = $props();

  let input = $state<string | null>(null);
  let format = $state<DocumentFormat | null>(null);
  let profile = $state("");
  /** A note under the profile, kept as a message so that it follows the UI language. */
  let profileNote = $state<{ key: MessageKey; params: Record<string, string> } | null>(null);
  let form = $state<api.Form | null>(null);
  let values = $state<Record<string, string>>({});
  let allowMissing = $state(false);
  let writeBack = $state(true);
  let outputs = $state<Outputs>({ ...DEFAULT_OUTPUTS });
  /** The output picked with the save dialog. */
  let picked = $state<string | null>(null);
  /** The files the conversion will write. */
  let planned = $state<string[]>([]);
  let dragging = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let result = $state<api.Output<api.Converted> | null>(null);
  let feedback = $state<HTMLElement>();

  const folder = $derived(appSettings.settings.output_folder);
  const missing = $derived(form ? missingFields(form.fields, values) : []);
  const canConvert = $derived(input !== null && !busy && (missing.length === 0 || allowMissing));
  const notes = $derived(
    profileNote ? [...profileList.notes, t(profileNote.key, profileNote.params)] : profileList.notes,
  );

  /** What the Convert button runs, without the output and `force`. */
  const request = $derived<api.ConvertRequest | null>(
    input && format
      ? {
          input,
          to: outputFormats(format, outputs),
          pdf_engine: appSettings.settings.pdf_engine ?? undefined,
          profile: profile || undefined,
          values: format === "md" ? { ...values } : undefined,
          allow_missing: allowMissing,
          write_back: format === "md" && writeBack,
        }
      : null,
  );

  // The exact files the conversion will write, from the same rules as the conversion;
  // unknown while the input cannot be read. A stale answer is ignored.
  $effect(() => {
    const current = request;
    const chosen = picked;
    const into = folder;
    if (!current) {
      planned = [];
      return;
    }
    let stale = false;
    outputsOf(current, chosen, into).then(
      (paths) => {
        if (!stale) planned = paths;
      },
      () => {
        if (!stale) planned = [];
      },
    );
    return () => {
      stale = true;
    };
  });

  // Bring a new result or error into view: they appear below the Convert button.
  $effect(() => {
    if (result || error) feedback?.scrollIntoView({ block: "nearest" });
  });

  onMount(() => {
    const unlisten = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "enter" || payload.type === "over") {
        dragging = true;
        return;
      }
      dragging = false;
      if (payload.type === "drop") {
        onshow();
        if (payload.paths.length === 1) choose(payload.paths[0]);
        else error = t("file.oneAtATime");
      }
    });
    return () => unlisten.then((stop) => stop());
  });

  /**
   * The files `current` writes: in the picked output's folder, else in the Settings folder
   * with the names ops computes, else next to the input.
   */
  async function outputsOf(
    current: api.ConvertRequest,
    chosen: string | null,
    into: string | null,
  ): Promise<string[]> {
    if (chosen) return api.outputPaths({ ...current, output: chosen });
    return inFolder(await api.outputPaths(current), into);
  }

  /** The text shown for a failed command. */
  function describe(failure: api.CommandError): string {
    return t("error.prefix", { message: failure.message });
  }

  /** Runs a command, showing its error instead of throwing. */
  async function attempt<T>(run: () => Promise<T>): Promise<T | undefined> {
    try {
      return await run();
    } catch (e) {
      error = describe(api.commandError(e));
      return undefined;
    }
  }

  /** Loads the form of the Markdown input for the chosen profile. */
  async function loadForm() {
    if (!input) return;
    const loaded = await attempt(() => api.form(input!, profile));
    form = loaded ?? null;
    if (loaded) values = prefill(loaded.fields, values);
  }

  async function choose(path: string) {
    error = null;
    const kind = inputFormat(path);
    if (!kind) {
      // The engine refuses the file and says why, in the UI language.
      await attempt(() => api.outputPaths({ input: path }));
      return;
    }
    input = path;
    format = kind;
    picked = null;
    planned = [];
    result = null;
    form = null;
    values = {};
    const named = (await attempt(() => api.documentProfile(path))) ?? null;
    const installed = profileList.profiles.map((p) => p.id);
    const chosen = preselectProfile(named, appSettings.settings.default_profile, installed);
    profile = chosen.profile;
    profileNote = chosen.missing
      ? { key: "profile.notInstalled", params: { id: chosen.missing, used: chosen.profile } }
      : null;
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
    profileNote = null;
    result = null;
    if (format === "md") await loadForm();
  }

  async function importProfile() {
    error = null;
    const file = await open({
      multiple: false,
      directory: false,
      filters: [{ name: t("profile.filter"), extensions: ["formwork-profile"] }],
    });
    if (!file) return;
    const imported = await attempt(async () => {
      try {
        return await api.importProfile(file);
      } catch (e) {
        const failure = api.commandError(e);
        if (failure.kind !== "profile_exists") throw e;
        const replace = await ask(t("profile.replaceQuestion", { id: failure.subject ?? "" }), {
          title: t("profile.replaceTitle"),
          kind: "warning",
          okLabel: t("overwrite.confirm"),
          cancelLabel: t("overwrite.cancel"),
        });
        return replace ? api.importProfile(file, true) : undefined;
      }
    });
    if (!imported) return;
    await attempt(reloadProfiles);
    if (input) await selectProfile(imported.id);
    profileNote = { key: "profile.imported", params: { name: imported.name } };
  }

  function toggle(box: keyof Outputs, checked: boolean) {
    outputs = toggleOutput(outputs, box, checked);
    // A picked name has the extension of the old main output.
    picked = null;
  }

  async function pickOutput() {
    if (!input || !format) return;
    const main = outputs.document ? outputFormat(format) : "pdf";
    const filter = { docx: "output.docx", md: "output.md", pdf: "output.pdf" } as const;
    const path = await save({
      defaultPath: picked ?? planned[0] ?? folder ?? folderOf(input),
      filters: [{ name: t(filter[main]), extensions: extensions(main) }],
    });
    if (path) picked = path;
  }

  async function convert(force = false) {
    if (!request) return;
    error = null;
    result = null;
    busy = true;
    let replace = false;
    try {
      // Computed again, so a click before the file list is shown writes where it says.
      const output = picked ?? (folder ? (await outputsOf(request, null, folder))[0] : undefined);
      result = await api.convert({ ...request, output, force });
    } catch (e) {
      const failure = api.commandError(e);
      if (!force && failure.kind === "output_exists" && failure.subject) {
        const existing = failure.subject;
        replace = await ask(
          t("overwrite.question", { name: fileName(existing), folder: folderOf(existing) }),
          {
            title: t("overwrite.title"),
            kind: "warning",
            okLabel: t("overwrite.confirm"),
            cancelLabel: t("overwrite.cancel"),
          },
        );
      } else {
        error = describe(failure);
      }
    } finally {
      busy = false;
    }
    if (replace) await convert(true);
  }
</script>

<FileSection path={input} dragging={dragging && active} onchoose={pickFile} />

{#if input && format}
  <ProfileSection
    profiles={profileList.profiles}
    selected={profile}
    {notes}
    onselect={selectProfile}
    onimport={importProfile}
  />

  {#if form}
    <FieldsSection fields={form.fields} bind:values {missing} bind:allowMissing bind:writeBack />
  {/if}

  <OutputSection
    format={outputFormat(format)}
    {outputs}
    folder={folder ?? folderOf(input)}
    {planned}
    picked={picked !== null}
    ontoggle={toggle}
    onchange={pickOutput}
    onreset={() => (picked = null)}
  />

  <div class="actions">
    {#if busy}
      <progress aria-label={t("convert.busy")}></progress>
      <span class="busy" role="status">{t(outputs.pdf ? "convert.busyPdf" : "convert.busy")}</span>
    {/if}
    <button type="button" class="primary" disabled={!canConvert} onclick={() => convert()}>
      {t("convert.button")}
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

<style>
  .actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 0.75rem;
    margin: 1.25rem 0;
  }

  .busy {
    color: var(--muted);
  }
</style>
