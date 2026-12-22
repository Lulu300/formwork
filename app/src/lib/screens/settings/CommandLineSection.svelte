<!-- Settings › Command line and AI: what the CLI and the MCP server are for, where the CLI
     installed with the app is and whether it answers, the basic commands, and how to
     connect Claude Code, Claude Desktop or Codex, with the path of this computer filled in.
     Each card is rows of a text and its box to copy, on one grid for the whole section.
     It only shows and copies text: it edits no agent's configuration and calls no network.
     The CLI is looked up when the section is first shown. -->
<script lang="ts">
  import { untrack } from "svelte";

  import { t, uiLanguage } from "$lib/i18n/current.svelte";
  import { cliLookup } from "$lib/probes";
  import Badge from "$lib/ui/Badge.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import { CopyFeedback } from "$lib/ui/copy.svelte";
  import {
    type CommandLine,
    agentInstructions,
    agentSetups,
    basicCommands,
    cliState,
    unknownCommandLine,
  } from "./agents";
  import CopyBlock from "./CopyBlock.svelte";

  interface Props {
    /** The section is shown: the CLI is looked up the first time. */
    active: boolean;
  }

  let { active }: Props = $props();

  /** The CLI found; `null` while looking, `"failed"` when the look-up failed. */
  let found = $state<CommandLine | "failed" | null>(null);
  let looked = false;
  const instructions = new CopyFeedback();

  /** Without an answer from the app, the setups still show, with a placeholder path. */
  const shown = $derived<CommandLine>(
    found && found !== "failed" ? found : unknownCommandLine(navigator.userAgent),
  );
  const status = $derived(found && found !== "failed" ? cliState(found) : null);
  const setups = $derived(agentSetups(shown));
  const commands = $derived(basicCommands(uiLanguage()));

  $effect(() => {
    if (active && !looked) {
      looked = true;
      untrack(() => {
        cliLookup().then((value) => (found = value), () => (found = "failed"));
      });
    }
  });
</script>

<div class="help">
  <Card title={t("settings.cliWhatHeading")}>
    <div class="rows">
      <div class="row">
        <div class="text"><p>{t("settings.cliWhat")}</p></div>
        <div class="text">
          <p>{t("settings.cliTerminal")}</p>
          <p>{t("settings.cliMcp")}</p>
          <p class="muted">{t("settings.cliOffline")}</p>
        </div>
      </div>
    </div>
  </Card>
</div>

<div class="help">
  <Card title={t("settings.cliWhereHeading")}>
    {#snippet actions()}
      {#if status === "ready" || status === "link"}
        <Badge tone="jade">{shown.version}</Badge>
      {:else if status === "missing"}
        <Badge tone="warn">{t("settings.cliNotAnswering")}</Badge>
      {/if}
    {/snippet}
    {#if found === null}
      <p class="muted">{t("settings.cliLooking")}</p>
    {:else if found === "failed"}
      <Banner>{t("settings.cliFailed")}</Banner>
    {:else}
      {#if found.path}
        <div class="rows">
          <div class="row">
            <p class="say">{t("settings.cliPathHint")}</p>
            <CopyBlock text={found.path} label={t("settings.cliPathLabel")} />
          </div>
        </div>
      {/if}
      {#if status === "missing"}
        <div class="notice">
          <Banner tone="warn">
            {found.link
              ? t("settings.cliMissingMac", { link: found.link })
              : t("settings.cliMissing")}
          </Banner>
        </div>
      {:else if status === "link"}
        <div class="notice">
          <Banner tone="warn">{t("settings.cliLinkMissing", { link: found.link ?? "" })}</Banner>
        </div>
      {/if}
    {/if}
  </Card>
</div>

<div class="help">
  <Card title={t("settings.cliCommandsHeading")} note={t("settings.cliCommandsNote")}>
    <ul class="rows">
      {#each commands as item (item.command)}
        <li class="row">
          <p class="say">{t(item.hint)}</p>
          <CopyBlock kind="command" text={item.command} label={item.command} />
        </li>
      {/each}
    </ul>
  </Card>
</div>

<div class="help">
  <Card title={t("settings.cliAgentsHeading")} note={shown.path ? t("settings.cliAgentsNote") : undefined}>
    <div class="instructions">
      <Button variant="primary" onclick={() => instructions.copyText(agentInstructions(shown))}>
        {t(instructions.copied ? "settings.cliInstructionsCopied" : "settings.cliInstructions")}
      </Button>
      <span class="hint">{t("settings.cliInstructionsHint")}</span>
      <span class="sr-only" role="status">{instructions.copied ? t("settings.cliInstructionsCopied") : ""}</span>
    </div>
    <div class="rows ruled">
      <section class="row">
        <div>
          <h3>Claude Code</h3>
          <p class="hint">{t("settings.cliClaudeCodeHint")}</p>
        </div>
        <CopyBlock kind="command" text={setups.claudeCode} label="Claude Code" />
      </section>
      <section class="row">
        <div>
          <h3>Claude Desktop</h3>
          <p class="hint">{t("settings.cliClaudeDesktopHint", { file: setups.claudeDesktopFile })}</p>
        </div>
        <CopyBlock text={setups.claudeDesktop} label="Claude Desktop" />
      </section>
      <section class="row">
        <div>
          <h3>Codex</h3>
          <p class="hint">{t("settings.cliCodexHint", { file: setups.codexFile })}</p>
        </div>
        <CopyBlock text={setups.codex} label="Codex" />
      </section>
    </div>
    <p class="more hint">{t("settings.cliMore")}</p>
  </Card>
</div>

<style>
  p {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
  }

  .text p {
    margin-bottom: 8px;
  }

  .text p:last-child {
    margin-bottom: 0;
  }

  .muted {
    font-size: 12px;
  }

  .hint {
    color: var(--muted);
    font-size: 12px;
    line-height: 1.45;
  }

  /* One grid for the whole section: what it is on the left (two fifths), the text to copy
     on the right (three fifths). The cards have one width, so every code box starts and
     every Copy button sits at the same x, from the first card to the last. */
  .rows {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
    align-items: first baseline;
    column-gap: 24px;
    padding: 12px 0;
    border-top: 1px solid var(--rule);
  }

  .row:first-child {
    padding-top: 2px;
    border-top: 0;
  }

  .row:last-child {
    padding-bottom: 0;
  }

  .ruled {
    margin-top: 14px;
    padding-top: 2px;
    border-top: 1px solid var(--rule);
  }

  .ruled > .row:first-child {
    padding-top: 12px;
  }

  /* The warning under the path takes the whole width of the card. */
  .notice {
    user-select: text;
    -webkit-user-select: text;
  }

  .rows + .notice {
    margin-top: 12px;
  }

  /* `position` keeps the screen reader's status inside the row (FIX-29 S1). */
  .instructions {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 16px;
  }

  .instructions .hint {
    flex: 1 1 260px;
  }

  h3 {
    margin: 0 0 3px;
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
  }

  .more {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--rule);
  }

  /* Compact layout: the text above its box, which takes the whole width. */
  @media (max-width: 1099.98px) {
    .row {
      grid-template-columns: minmax(0, 1fr);
      row-gap: 8px;
    }
  }
</style>
