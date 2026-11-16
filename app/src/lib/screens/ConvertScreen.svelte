<!-- The Convert screen (SPEC §14): the home page until a file is open, then file →
     profile → fields → outputs → convert. -->
<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open, save } from "@tauri-apps/plugin-dialog";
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
    folderOf,
    inputFormat,
    missingFields,
    newestOnly,
    onOpenFile,
    type OpenOptions,
    outputFormat,
    outputFormats,
    outputTarget,
    prefill,
    preselectProfile,
    toggleOutput,
  } from "$lib/convert";
  import { writeOrAsk } from "$lib/dialogs";
  import type { MessageKey } from "$lib/i18n";
  import { t } from "$lib/i18n/current.svelte";
  import { nav } from "$lib/nav.svelte";
  import { importProfileFile, profileList } from "$lib/profiles.svelte";
  import Home from "$lib/screens/home/Home.svelte";
  import { appSettings } from "$lib/settings.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";

  interface Props {
    /** The screen is the one shown. */
    active: boolean;
    /** Shows this screen, e.g. when a file is dropped on another one. */
    onshow: () => void;
  }

  let { active, onshow }: Props = $props();

  let input = $state<string | null>(null);
  let format = $state<DocumentFormat | null>(null);
  /** The chosen profile id; empty to let the conversion take the document's. */
  let profile = $state("");
  /** The profile the document names, installed or not. */
  let named = $state<string | null>(null);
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
  /** A conversion runs: the file cannot change until it ends. */
  let busy = $state(false);
  /** The running conversion exports a PDF. */
  let exporting = $state(false);
  let error = $state<string | null>(null);
  /** The last conversion, with the file it converted. */
  let result = $state<{ input: string; output: api.Output<api.Converted> } | null>(null);
  let feedback = $state<HTMLElement>();
  /** Drops the answers about a file or profile that is no longer the chosen one. */
  const loads = newestOnly();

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
    api.outputPaths({ ...current, ...outputTarget(chosen, into) }).then(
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

  // The home page and the other screens open files through `openFile`.
  onMount(() =>
    onOpenFile((path, options) => {
      onshow();
      void choose(path, options);
    }),
  );

  onMount(() => {
    const unlisten = getCurrentWebview().onDragDropEvent(({ payload }) => {
      // The home page takes the drops while no file is open.
      if (input === null) return;
      if (payload.type === "enter" || payload.type === "over") {
        dragging = true;
        return;
      }
      dragging = false;
      // The file cannot change while a conversion runs; the Profiles tab takes its own drops.
      if (payload.type === "drop" && !busy && nav.tab !== "profiles") {
        onshow();
        if (payload.paths.length === 1) choose(payload.paths[0]);
        else error = t("file.oneAtATime");
      }
    });
    return () => unlisten.then((stop) => stop());
  });

  /** The text shown for a failed command. */
  function describe(failure: api.CommandError): string {
    return t("error.prefix", { message: failure.message });
  }

  /**
   * Runs a command, showing its error instead of throwing. When `fresh` turns false meanwhile,
   * the answer is stale: its error is not shown.
   */
  async function attempt<T>(
    run: () => Promise<T>,
    fresh: () => boolean = () => true,
  ): Promise<T | undefined> {
    try {
      return await run();
    } catch (e) {
      if (fresh()) error = describe(api.commandError(e));
      return undefined;
    }
  }

  /** Loads the form of the Markdown input for the chosen profile, unless `fresh` turns false. */
  async function loadForm(fresh: () => boolean) {
    if (!input) return;
    const loaded = await attempt(() => api.form(input!, profile || undefined), fresh);
    if (!fresh()) return;
    form = loaded ?? null;
    if (loaded) values = prefill(loaded.fields, values);
  }

  async function choose(path: string, options?: OpenOptions) {
    if (busy) return;
    error = null;
    const fresh = loads.start();
    const kind = inputFormat(path);
    if (!kind) {
      // The engine refuses the file and says why, in the UI language.
      await attempt(() => api.outputPaths({ input: path }), fresh);
      return;
    }
    input = path;
    format = kind;
    picked = null;
    planned = [];
    result = null;
    form = null;
    values = {};
    profileNote = null;
    named = null;
    const document = (await attempt(() => api.documentProfile(path), fresh)) ?? null;
    if (!fresh()) return;
    named = document;
    const installed = profileList.profiles.map((p) => p.id);
    const fallback = options?.folderProfile?.id ?? appSettings.settings.default_profile;
    profile = preselectProfile(document, fallback, installed);
    if (kind === "md") await loadForm(fresh);
  }

  /** Closes the file and goes back to the home page. */
  function closeFile() {
    if (busy) return;
    loads.start();
    input = null;
    format = null;
    form = null;
    result = null;
    error = null;
    picked = null;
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
    if (format === "md") await loadForm(loads.start());
  }

  async function importProfile() {
    error = null;
    const [imported] = (await attempt(importProfileFile)) ?? [];
    if (!imported) return;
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

  async function convert() {
    if (!request) return;
    // Taken once: what changes on the screen meanwhile does not apply to this conversion.
    const asked: api.ConvertRequest = { ...request, ...outputTarget(picked, folder) };
    error = null;
    result = null;
    busy = true;
    exporting = asked.to?.includes("pdf") ?? false;
    try {
      const output = await convertOrAsk(asked);
      if (output) result = { input: asked.input, output };
    } catch (e) {
      error = describe(api.commandError(e));
    } finally {
      busy = false;
    }
  }

  /**
   * Converts `asked`. An existing output is replaced only after the user confirms, with the
   * same request and `force`; `null` when the user declines.
   */
  async function convertOrAsk(asked: api.ConvertRequest): Promise<api.Output<api.Converted> | null> {
    const written = await writeOrAsk((force) => api.convert(force ? { ...asked, force } : asked));
    return written?.value ?? null;
  }
</script>

{#if input === null}
  <Home {active} {onshow} />
{:else}
<div class="screen convert" class:empty={!format}>
  <div class="main">
    <div class="back">
      <Button size="small" disabled={busy} onclick={closeFile}>
        <Icon name="chevron-left" size={14} />
        {t("home.home")}
      </Button>
    </div>
    <FileSection path={input} dragging={dragging && active && !busy} disabled={busy} onchoose={pickFile} />

    {#if input && format}
      <ProfileSection
        profiles={profileList.profiles}
        selected={profile}
        fromDocument={named}
        {notes}
        onselect={selectProfile}
        onimport={importProfile}
      />

      {#if form}
        <FieldsSection fields={form.fields} bind:values {missing} bind:allowMissing bind:writeBack />
      {/if}
    {/if}
  </div>

  <div class="side">
    {#if input && format}
      <OutputSection
        format={outputFormat(format)}
        {outputs}
        folder={folder ?? folderOf(input)}
        {planned}
        picked={picked !== null}
        ontoggle={toggle}
        onchange={pickOutput}
        onreset={() => (picked = null)}
      >
        <Button variant="primary" size="large" disabled={!canConvert} onclick={() => convert()}>
          {t("convert.button")}
          <Icon name="arrow-right" size={18} />
        </Button>
        {#if busy}
          <p class="busy" role="status">
            <Spinner label={t("convert.busy")} />
            {t(exporting ? "convert.busyPdf" : "convert.busy")}
          </p>
        {/if}
      </OutputSection>
    {/if}

    <div class="feedback" bind:this={feedback} aria-live="polite">
      {#if error}
        <Banner tone="error">{error}</Banner>
      {/if}
      {#if result}
        <ResultSection
          result={result.output}
          input={result.input}
          onopen={(path) => attempt(() => api.openPath(path))}
          onreveal={(path) => attempt(() => api.revealPath(path))}
        />
      {/if}
    </div>
  </div>
</div>
{/if}

<style>
  .convert {
    display: grid;
    grid-template-columns: minmax(0, 1fr) var(--output-col);
    align-items: start;
  }

  /* Before a file is chosen: the drop zone alone, then what refused the file. */
  .convert.empty {
    grid-template-columns: minmax(0, 1fr);
    max-width: var(--simple-max);
    width: 100%;
    margin-inline: auto;
  }

  .main,
  .side {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    min-width: 0;
  }

  .back {
    display: flex;
  }

  .feedback {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
  }

  .feedback:empty {
    display: none;
  }

  .busy {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 12px 0 0;
    color: var(--muted);
    font-size: 13px;
  }
</style>
