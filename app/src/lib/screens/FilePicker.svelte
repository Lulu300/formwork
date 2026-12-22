<!-- The picker stage of the Convert tab (D19): the profile picker on the file just opened, or
     on the file of the work screen to change its profile. What it picks starts the work screen. -->
<script lang="ts">
  import { inputFormat } from "$lib/convert";
  import { builtInThemes } from "$lib/parts.svelte";
  import { profileList } from "$lib/profiles.svelte";
  import { appSettings } from "$lib/settings.svelte";
  import { closePicker, pickerHooks, useProfile, work, type OpenedFile } from "$lib/work.svelte";
  import ProfilePicker from "./picker/ProfilePicker.svelte";
  import { preselect } from "./picker/picker";

  interface Props {
    file: OpenedFile;
    /** "Change…" in the header: picks another file. */
    onchangefile: () => void;
  }

  let { file, onchangefile }: Props = $props();

  const markdown = $derived(inputFormat(file.path) === "md");
  /** The profile in use, while its file changes profile. */
  const current = $derived(work.changing ? work.session?.profile : undefined);

  /** The profile the picker shows first (D19): the file's, the folder's, else the default one. */
  const preselected = $derived(
    preselect({
      named: file.named,
      namedLang: file.detected && file.detected.source !== "guess" ? file.detected.lang : undefined,
      namedTheme: file.namedTheme,
      markdown,
      folder: file.folderProfile,
      defaultProfile: appSettings.settings.default_profile,
      available: profileList.profiles.map((profile) => profile.id),
      themes: builtInThemes().map((theme) => theme.id),
    }),
  );

  /** Why `id` is used: the reason it was preselected, else the user's choice. */
  const reasonOf = (id: string, theme: boolean) =>
    preselected?.id === id && !!preselected.theme === theme ? preselected.reason : "picked";
</script>

<ProfilePicker
  mode="use"
  file={file.path}
  detected={file.detected}
  {preselected}
  current={current && !current.theme ? current.id : null}
  mostUsed={pickerHooks.mostUsed()}
  currentTheme={current?.theme ? current.id : null}
  onpick={(id, lang) => useProfile({ id, lang, reason: reasonOf(id, false) })}
  onpicktheme={markdown
    ? (id) => useProfile({ id, lang: file.detected?.lang ?? "", theme: true, reason: reasonOf(id, true) })
    : undefined}
  onclose={closePicker}
  {onchangefile}
/>
