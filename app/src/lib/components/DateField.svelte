<!-- A date field of the conversion form: the text the user types, kept as typed (FMT-09), and
     a calendar that writes the picked day in the field's format (FMT-07). An unedited
     `{date: ...}` default is an ISO day in the form's value and shows in the field's format. -->
<script lang="ts">
  import type { FormField } from "#lib/api/documents.ts";
  import { isDefaultShown } from "../form-values";
  import { isoOf, writeDay } from "#lib/form-dates.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import DatePicker from "#lib/ui/DatePicker.svelte";

  interface Props {
    id: string;
    field: FormField;
    /** The date format of the field. */
    format: string;
    value: string;
    /** The language of the day and month names. */
    lang: string;
    invalid?: boolean;
  }

  let { id, field, format, value = $bindable(), lang, invalid = false }: Props = $props();

  /** What the text box shows: the value, or the unedited default in the field's format. */
  let text = $state("");

  $effect(() => {
    const current = value;
    if (!isDefaultShown(field, current) || !isoOf(current)) return void (text = current);
    void writeDay(current, format, lang).then((written) => {
      if (value === current) text = written;
    });
  });

  /** The last picked day and the text written for it, to mark it again while the text stays. */
  let picked = $state({ day: "", text: "" });
  const marked = $derived(isoOf(value) ?? (value === picked.text ? picked.day : ""));

  async function pick(day: string) {
    value = await writeDay(day, format, lang);
    picked = { day, text: value };
  }
</script>

<div class="date">
  <input
    {id}
    type="text"
    value={text}
    oninput={(event) => (value = event.currentTarget.value)}
    required={field.required && !field.default}
    aria-invalid={invalid}
  />
  <DatePicker value={marked} {lang} onpick={pick} label={t("form.pickDate")} />
</div>

<style>
  .date {
    display: flex;
    gap: 6px;
  }
</style>
