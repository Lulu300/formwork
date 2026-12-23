<!-- The values a field offers, one per line: each can be renamed in place, moved up or
     down, or removed, and a last line adds one (Enter). -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import IconButton from "#lib/ui/IconButton.svelte";
  import { addTag, moveTag, removeTag } from "#lib/ui/tags.ts";

  interface Props {
    values: string[];
    /** The id of the line that adds a value, for a `<label for>`. */
    id: string;
  }

  let { values = $bindable(), id }: Props = $props();

  let draft = $state("");

  function add() {
    values = addTag(values, draft);
    draft = "";
  }

  function rename(at: number, value: string) {
    values = values.map((old, index) => (index === at ? value : old));
  }
</script>

<ul class="options">
  {#each values as value, at (at)}
    <li>
      <input
        type="text"
        aria-label={t("fields.optionName", { number: String(at + 1) })}
        {value}
        oninput={(event) => rename(at, event.currentTarget.value)}
      />
      <span class="up">
        <IconButton
          icon="chevron"
          size="small"
          label={t("fields.optionUp", { value })}
          disabled={at === 0}
          onclick={() => (values = moveTag(values, at, at - 1))}
        />
      </span>
      <IconButton
        icon="chevron"
        size="small"
        label={t("fields.optionDown", { value })}
        disabled={at === values.length - 1}
        onclick={() => (values = moveTag(values, at, at + 1))}
      />
      <IconButton
        icon="close"
        size="small"
        label={t("tags.remove", { value })}
        onclick={() => (values = removeTag(values, at))}
      />
    </li>
  {/each}
  <li>
    <input
      {id}
      type="text"
      placeholder={t("fields.optionsPlaceholder")}
      bind:value={draft}
      onkeydown={(event) => {
        if (event.key !== "Enter") return;
        event.preventDefault();
        add();
      }}
    />
    <IconButton icon="plus" size="small" label={t("fields.optionAdd")} disabled={!draft.trim()} onclick={add} />
  </li>
</ul>

<style>
  .options {
    display: flex;
    flex-direction: column;
    gap: 5px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  input {
    flex: 1;
    min-width: 0;
  }

  .up :global(svg) {
    transform: rotate(180deg);
  }
</style>
