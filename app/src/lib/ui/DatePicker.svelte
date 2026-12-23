<!-- A calendar in a popover, opened by a small button: a month at a time, the arrows of the
     keyboard move the day, Enter or Space picks it, Escape closes. It speaks ISO days only;
     the caller writes the picked day in its field's format. -->
<script lang="ts">
  import { tick } from "svelte";

  import { t } from "#lib/i18n/current.svelte.ts";
  import { monthYearUtc, weekdayUtc } from "#lib/intl.ts";
  import { placePopup, watchPopup } from "./popover";
  import { isoDay, monthWeeks, parseDay, shiftDay, weekStartOf } from "./calendar";
  import Icon from "./Icon.svelte";

  interface Props {
    /** The day marked as chosen, as an ISO day; any other text marks none. */
    value: string;
    /** The language of the month and day names. */
    lang: string;
    /** Today as an ISO day; the browser's day when not given. */
    today?: string;
    /** Runs with the ISO day the user picks. */
    onpick: (day: string) => void;
    /** The accessible name of the button. */
    label: string;
  }

  let { value, lang, today = isoDay(...localToday()), onpick, label }: Props = $props();

  /** Today in local time, as the arguments of `isoDay`. */
  function localToday(): [number, number, number] {
    const now = new Date();
    return [now.getFullYear(), now.getMonth(), now.getDate()];
  }

  let open = $state(false);
  let shown = $state({ year: 0, month: 0 });
  /** The day the keyboard is on. */
  let focused = $state("");
  let root = $state<HTMLDivElement>();
  let trigger = $state<HTMLButtonElement>();
  let popup = $state<HTMLDivElement>();
  let upwards = $state(false);

  /** Puts the calendar against the window under its button, aligned to the button's right edge. */
  function place() {
    if (trigger && popup) upwards = placePopup(trigger, popup, "end");
  }

  $effect(() => {
    if (open) return watchPopup(() => (open = false), place);
  });

  const locale = $derived(lang || "en");
  // Only an open calendar works out its month: a form has one per date field.
  const weeks = $derived(open ? monthWeeks(shown.year, shown.month, weekStartOf(locale)) : []);
  const title = $derived(open ? monthYearUtc(locale).format(new Date(Date.UTC(shown.year, shown.month, 1))) : "");
  const weekdays = $derived(
    open && weeks.length > 0 ? weeks[0].map((day) => weekdayUtc(locale).format(new Date(`${day}T00:00:00Z`))) : [],
  );

  async function toggle() {
    if (open) return close();
    const at = parseDay(value) ?? parseDay(today);
    if (!at) return;
    shown = { year: at.year, month: at.month };
    focused = isoDay(at.year, at.month, at.day);
    open = true;
    await tick();
    place();
    focusDay();
  }

  function close(refocus = true) {
    open = false;
    if (refocus) trigger?.focus();
  }

  function focusDay() {
    root?.querySelector<HTMLElement>(`[data-day="${focused}"]`)?.focus({ preventScroll: true });
  }

  /** Shows the month of `day` and puts the keyboard on it. */
  async function go(day: string) {
    const at = parseDay(day);
    if (!at) return;
    focused = day;
    shown = { year: at.year, month: at.month };
    await tick();
    place();
    focusDay();
  }

  /** Moves by whole months, keeping the day when the month has it. */
  function month(by: number) {
    const at = parseDay(focused);
    if (!at) return;
    const last = new Date(Date.UTC(at.year, at.month + by + 1, 0)).getUTCDate();
    void go(isoDay(at.year, at.month + by, Math.min(at.day, last)));
  }

  function pick(day: string) {
    onpick(day);
    close();
  }

  const MOVES: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 };

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      close();
    } else if (event.key in MOVES) {
      event.preventDefault();
      void go(shiftDay(focused, MOVES[event.key]));
    } else if (event.key === "PageUp" || event.key === "PageDown") {
      event.preventDefault();
      month(event.key === "PageUp" ? -1 : 1);
    }
  }

  function onfocusout(event: FocusEvent) {
    const next = event.relatedTarget as Node | null;
    if (open && next && !root?.contains(next)) open = false;
  }
</script>

<div class="picker" bind:this={root} onfocusout={onfocusout}>
  <button
    bind:this={trigger}
    type="button"
    class="trigger"
    aria-label={label}
    title={label}
    aria-haspopup="dialog"
    aria-expanded={open}
    onclick={toggle}
  >
    <Icon name="calendar" size={15} />
  </button>
  {#if open}
    <div bind:this={popup} class="popup" class:upwards role="dialog" aria-label={label} tabindex="-1" {onkeydown}>
      <div class="bar">
        <button type="button" class="step" aria-label={t("form.previousMonth")} onclick={() => month(-1)}>
          <Icon name="chevron-left" size={14} />
        </button>
        <span class="month" aria-live="polite">{title}</span>
        <button type="button" class="step" aria-label={t("form.nextMonth")} onclick={() => month(1)}>
          <Icon name="chevron-right" size={14} />
        </button>
      </div>
      <div class="days" role="grid" aria-label={title}>
        <div class="row names" role="row">
          {#each weekdays as name (name)}<span role="columnheader">{name}</span>{/each}
        </div>
        {#each weeks as week (week[0])}
          <div class="row" role="row">
            {#each week as day (day)}
              <button
                type="button"
                role="gridcell"
                class="day"
                class:outside={Number(day.slice(5, 7)) - 1 !== shown.month}
                class:today={day === today}
                aria-selected={day === value}
                aria-current={day === today ? "date" : undefined}
                data-day={day}
                tabindex={day === focused ? 0 : -1}
                onclick={() => pick(day)}>{Number(day.slice(8))}</button
              >
            {/each}
          </div>
        {/each}
      </div>
      <button type="button" class="now" onclick={() => pick(today)}>{t("form.today")}</button>
    </div>
  {/if}
</div>

<style>
  .picker {
    flex: none;
  }

  .trigger {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius);
    background: var(--fld-bg);
    color: var(--jade);
    cursor: pointer;
  }

  .trigger:hover {
    border-color: var(--fld-hot);
  }

  .trigger:focus-visible,
  .trigger[aria-expanded="true"] {
    outline: none;
    border-color: var(--jade);
    box-shadow: 0 0 0 3px var(--jade-soft);
  }

  .popup {
    position: fixed;
    z-index: 60;
    top: var(--list-top);
    left: var(--list-left);
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 252px;
    max-width: calc(100vw - 32px);
    padding: 10px;
    border-radius: 10px;
    background: var(--menu-bg);
    box-shadow: var(--shadow-menu);
  }

  .popup.upwards {
    top: auto;
    bottom: var(--list-bottom);
  }

  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .month {
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
    text-transform: capitalize;
  }

  .step {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--ink);
    cursor: pointer;
  }

  .step:hover,
  .day:hover,
  .now:hover {
    background: var(--menu-hover);
  }

  .row {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 2px;
  }

  .names span {
    padding: 4px 0;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    text-align: center;
    text-transform: uppercase;
  }

  .day {
    height: 30px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--ink);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }

  .day.outside {
    color: var(--muted);
    opacity: 0.6;
  }

  .day.today {
    box-shadow: inset 0 0 0 1px var(--jade);
  }

  .day[aria-selected="true"] {
    background: var(--jade);
    color: #fff;
    font-weight: 600;
    opacity: 1;
  }

  .now {
    padding: 6px;
    border: 0;
    border-top: 1px solid var(--rule);
    border-radius: 0 0 6px 6px;
    background: none;
    color: var(--jade);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }
</style>
