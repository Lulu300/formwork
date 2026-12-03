<!-- Settings › Command line and AI: what the CLI and the MCP server are for, where the CLI
     installed with the app is and whether it answers, the basic commands, and how to
     connect Claude Code, Claude Desktop or Codex, with the path of this computer filled in.
     It only shows and copies text: it edits no agent's configuration and calls no network.
     The CLI is looked up when the section is first shown. -->
<script lang="ts">
  import { untrack } from "svelte";

  import { t, uiLanguage } from "$lib/i18n/current.svelte";
  import Badge from "$lib/ui/Badge.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import {
    type CommandLine,
    GUIDE_URL,
    MACOS_LINK,
    agentInstructions,
    agentSetups,
    basicCommands,
    cliState,
    commandLine,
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
  let copied = $state(false);

  /** Without an answer from the app, the setups still show, with a placeholder path. */
  const shown = $derived<CommandLine>(
    found && found !== "failed"
      ? found
      : { path: null, version: null, link_missing: false, os: "" },
  );
  const status = $derived(found && found !== "failed" ? cliState(found) : null);
  const setups = $derived(agentSetups(shown));
  const commands = $derived(basicCommands(uiLanguage()));

  $effect(() => {
    if (active && !looked) {
      looked = true;
      untrack(() => commandLine().then((value) => (found = value), () => (found = "failed")));
    }
  });

  async function copyInstructions() {
    copied = await navigator.clipboard.writeText(agentInstructions(shown)).then(
      () => true,
      () => false,
    );
    setTimeout(() => (copied = false), 2500);
  }
</script>

<Card title={t("settings.cliWhatHeading")}>
  <div class="text">
    <p>{t("settings.cliWhat")}</p>
    <p>{t("settings.cliMcp")}</p>
    <p class="muted">{t("settings.cliOffline")}</p>
  </div>
</Card>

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
      <p class="hint">{t("settings.cliPathHint")}</p>
      <CopyBlock text={found.path} label={t("settings.cliPathLabel")} />
    {/if}
    {#if status === "missing"}
      <div class="notice">
        <Banner tone="warn">
          {t(found.os === "macos" ? "settings.cliMissingMac" : "settings.cliMissing", { link: MACOS_LINK })}
        </Banner>
      </div>
    {:else if status === "link"}
      <div class="notice">
        <Banner tone="warn">{t("settings.cliLinkMissing", { link: MACOS_LINK })}</Banner>
      </div>
    {/if}
  {/if}
</Card>

<div class="full">
  <Card title={t("settings.cliCommandsHeading")} note={t("settings.cliCommandsNote")}>
    <ul class="commands">
      {#each commands as item (item.command)}
        <li>
          <span class="hint">{t(item.hint)}</span>
          <CopyBlock text={item.command} label={item.command} />
        </li>
      {/each}
    </ul>
  </Card>
</div>

<div class="full">
  <Card title={t("settings.cliAgentsHeading")} note={t("settings.cliAgentsNote")}>
    <div class="instructions">
      <Button variant="primary" onclick={copyInstructions}>
        {t(copied ? "settings.cliInstructionsCopied" : "settings.cliInstructions")}
      </Button>
      <span class="hint">{t("settings.cliInstructionsHint")}</span>
      <span class="sr-only" role="status">{copied ? t("settings.cliInstructionsCopied") : ""}</span>
    </div>
    <div class="agents">
      <section>
        <h3>Claude Code</h3>
        <p class="hint">{t("settings.cliClaudeCodeHint")}</p>
        <CopyBlock text={setups.claudeCode} label="Claude Code" />
      </section>
      <section>
        <h3>Claude Desktop</h3>
        <p class="hint">{t("settings.cliClaudeDesktopHint", { file: setups.claudeDesktopFile })}</p>
        <CopyBlock text={setups.claudeDesktop} label="Claude Desktop" />
      </section>
      <section>
        <h3>Codex</h3>
        <p class="hint">{t("settings.cliCodexHint", { file: setups.codexFile })}</p>
        <CopyBlock text={setups.codex} label="Codex" />
      </section>
    </div>
    <div class="guide">
      <p class="hint">{t("settings.cliGuide")}</p>
      <CopyBlock text={GUIDE_URL} label={t("settings.cliGuideLabel")} />
    </div>
  </Card>
</div>

<style>
  .text p {
    margin: 0 0 8px;
    font-size: 13px;
    line-height: 1.5;
  }

  .text p:last-child {
    margin-bottom: 0;
  }

  .text .muted {
    font-size: 12px;
  }

  .hint {
    margin: 0 0 6px;
    color: var(--muted);
    font-size: 12px;
    line-height: 1.4;
  }

  .notice {
    margin-top: 10px;
    user-select: text;
    -webkit-user-select: text;
  }

  .commands {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 300px), 1fr));
    gap: 12px 16px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .commands li {
    min-width: 0;
  }

  .commands .hint {
    margin-bottom: 4px;
  }

  /* `position` keeps the screen reader's status inside the row (FIX-29 S1). */
  .instructions {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 14px;
    margin-bottom: 14px;
  }

  .instructions .hint {
    flex: 1 1 240px;
    margin: 0;
  }

  .agents {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 300px), 1fr));
    gap: 14px 16px;
    padding-top: 12px;
    border-top: 1px solid var(--rule);
  }

  .agents section {
    min-width: 0;
  }

  h3 {
    margin: 0 0 3px;
    color: var(--head);
    font-size: 13px;
    font-weight: 600;
  }

  .guide {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--rule);
  }
</style>
