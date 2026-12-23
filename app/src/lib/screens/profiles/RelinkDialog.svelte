<!-- The question before a language's theme typography follows Word again (4.2): the rules
     whose value changes, from the theme's own to Word's. Relink drops the theme's rules; the
     change is a draft until Save. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import Modal from "#lib/ui/Modal.svelte";

  interface Props {
    /** The profile name. */
    name: string;
    /** The language, as a sentence names it, e.g. "français". */
    language: string;
    /** Each rule that changes: its title, the theme's value, Word's value. */
    changes: { title: string; from: string; to: string }[];
    onrelink: () => void;
    onclose: () => void;
  }

  let { name, language, changes, onrelink, onclose }: Props = $props();

  let open = $state(true);
</script>

<Modal
  bind:open
  title={t("relink.title", { language })}
  subtitle={t("relink.subtitle", { name })}
  {onclose}
>
  {#if changes.length > 0}
    <p>{t("relink.text", { language })}</p>
    <ul class="changes">
      {#each changes as change (change.title)}
        <li>
          <span class="title">{change.title}</span>
          <span>{change.from}</span>
          <Icon name="chevron-right" size={13} />
          <span>{change.to}</span>
        </li>
      {/each}
    </ul>
    <p class="hint">{t("relink.othersSame")}</p>
  {:else}
    <p>{t("relink.same")}</p>
  {/if}
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button
      variant="primary"
      onclick={() => {
        open = false;
        onrelink();
      }}
    >
      {t("relink.confirm")}
    </Button>
  {/snippet}
</Modal>

<style>
  p {
    margin: 0;
  }

  .hint {
    color: var(--muted);
    font-size: 12px;
  }

  .changes {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 10px 12px;
    border-radius: var(--radius);
    background: var(--fill);
    list-style: none;
    font-size: 13px;
  }

  .changes li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto auto;
    align-items: center;
    gap: 10px;
  }

  .changes :global(svg) {
    color: var(--muted);
  }

  .title {
    color: var(--head);
  }
</style>
