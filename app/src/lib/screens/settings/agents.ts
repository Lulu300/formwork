// The pure rules of Settings › Command line and AI: the CLI the app found, the basic
// commands and where they may wrap, the setup of each AI agent with the real path filled in,
// and the text an agent can follow to set itself up. The section only shows and copies these texts: it never
// edits an agent's configuration.

import { invoke } from "@tauri-apps/api/core";

import type { Language, MessageKey } from "#lib/i18n/index.ts";

/** The `formwork` CLI installed with the app (the `command_line` command). */
export interface CommandLine {
  /** The CLI to name in commands and agent settings; `null` when the OS cannot say. */
  path: string | null;
  /** What `formwork --version` printed; `null` when the CLI is missing or does not answer. */
  version: string | null;
  /** macOS only: the link the installer makes on the terminal's `PATH`; `null` elsewhere. */
  link: string | null;
  /** The link is missing or leads to another copy, so a terminal does not find this CLI. */
  link_missing: boolean;
  /** `macos`, `windows` or `linux`. */
  os: string;
}

/** Looks up the CLI installed with the app and whether it answers. */
export const commandLine = () => invoke<CommandLine>("command_line");

/**
 * What the window knows when the look-up fails: no path, and the OS its user agent names,
 * so that the setups still name the right files.
 */
export function unknownCommandLine(userAgent: string): CommandLine {
  const os = /Windows/.test(userAgent) ? "windows" : /Macintosh|Mac OS X/.test(userAgent) ? "macos" : "linux";
  return { path: null, version: null, link: null, link_missing: false, os };
}

/** Stands for the CLI path when the OS cannot say where the app is. */
const UNKNOWN_PATH = "<path to formwork>";

/** A basic command and what it does. */
export interface BasicCommand {
  command: string;
  hint: MessageKey;
}

/** The commands an app user starts with, each with one line on what it does. */
export function basicCommands(lang: Language): BasicCommand[] {
  const file = lang === "fr" ? "rapport" : "report";
  return [
    { command: `formwork convert ${file}.md --profile <id>`, hint: "settings.cliConvertHint" },
    { command: `formwork convert ${file}.docx --to md`, hint: "settings.cliBackHint" },
    { command: `formwork check ${file}.md`, hint: "settings.cliCheckHint" },
    { command: "formwork profile list", hint: "settings.cliListHint" },
    { command: `formwork new ${file}.md --profile <id>`, hint: "settings.cliNewHint" },
    { command: "formwork --help", hint: "settings.cliHelpHint" },
  ];
}

/** What a terminal state of the CLI calls for: nothing, its missing link, or a reinstall. */
export function cliState(found: CommandLine): "ready" | "link" | "missing" {
  if (!found.path || !found.version) return "missing";
  return found.link_missing ? "link" : "ready";
}

/** `path` as one shell word: quoted when it holds a space or a shell character. */
export function shellWord(path: string, os: string): string {
  if (/^[\w@%+=:,./\\-]+$/.test(path)) return path;
  return os === "windows" ? `"${path}"` : `'${path.replaceAll("'", `'\\''`)}'`;
}

/**
 * The arguments of a shell command, the places where a narrow box may wrap it: the words
 * outside quotes, each option kept with the value after it (`--profile <id>`, `-- /path`).
 * A flag before a plain word is taken as its option too; that only moves a wrap.
 */
export function commandArgs(command: string): string[] {
  const words: string[] = [];
  let word = "";
  let quote = "";
  let escaped = false;
  for (const char of command) {
    if (!quote && !escaped && /\s/.test(char)) {
      if (word) words.push(word);
      word = "";
      continue;
    }
    if (escaped) escaped = false;
    else if (quote) quote = char === quote ? "" : quote;
    else if (char === "'" || char === '"') quote = char;
    else escaped = char === "\\";
    word += char;
  }
  if (word) words.push(word);

  const args: string[] = [];
  for (let index = 0; index < words.length; index++) {
    const next = words[index + 1];
    if (words[index].startsWith("-") && next !== undefined && !next.startsWith("-")) {
      args.push(`${words[index]} ${next}`);
      index++;
    } else {
      args.push(words[index]);
    }
  }
  return args;
}

/** The setup of each AI agent for the CLI at `path`. */
export interface AgentSetups {
  /** The command that adds the server to Claude Code. */
  claudeCode: string;
  /** The block of `claude_desktop_config.json`. */
  claudeDesktop: string;
  /** Where `claude_desktop_config.json` is on this OS. */
  claudeDesktopFile: string;
  /** The block of Codex's `config.toml`. */
  codex: string;
  /** Where Codex's `config.toml` is on this OS. */
  codexFile: string;
}

/** The setups of Claude Code, Claude Desktop and Codex, with the real CLI path filled in. */
export function agentSetups(found: CommandLine): AgentSetups {
  const path = found.path ?? UNKNOWN_PATH;
  const windows = found.os === "windows";
  // A JSON string is also a TOML basic string: both escape `\` and `"` the same way.
  const quoted = JSON.stringify(path);
  return {
    // User scope: the server is there in every folder, not only the one the terminal is in.
    claudeCode: `claude mcp add --scope user formwork -- ${shellWord(path, found.os)} mcp`,
    claudeDesktop: [
      "{",
      '  "mcpServers": {',
      '    "formwork": {',
      `      "command": ${quoted},`,
      '      "args": ["mcp"]',
      "    }",
      "  }",
      "}",
    ].join("\n"),
    claudeDesktopFile: windows
      ? "%APPDATA%\\Claude\\claude_desktop_config.json"
      : found.os === "macos"
        ? "~/Library/Application Support/Claude/claude_desktop_config.json"
        : "~/.config/Claude/claude_desktop_config.json",
    codex: `[mcp_servers.formwork]\ncommand = ${quoted}\nargs = ["mcp"]`,
    codexFile: windows ? "%USERPROFILE%\\.codex\\config.toml" : "~/.codex/config.toml",
  };
}

/**
 * The English text an AI agent can follow as is to connect itself to Formwork's MCP
 * server: what Formwork is, where its CLI is, the setup of each agent, and how to use it.
 */
export function agentInstructions(found: CommandLine): string {
  const path = found.path ?? UNKNOWN_PATH;
  const setups = agentSetups(found);
  const indent = (text: string) => text.replaceAll("\n", "\n   ");
  return [
    "Formwork is installed on this computer. It converts Markdown to Word documents that " +
      "follow company templates, to PDF and to web pages made from a theme, and Word " +
      "documents back to Markdown, offline. It has a command line (CLI) and an MCP server " +
      "for AI agents.",
    "",
    `The Formwork CLI is: ${path}`,
    `Run \`${shellWord(path, found.os)} --help\` to list its commands.`,
    "",
    "Add the Formwork MCP server to your own configuration, in the part for the agent you " +
      "are, and keep the servers already there:",
    `- Claude Code: run \`${setups.claudeCode}\`. The server shows up in a new Claude Code session.`,
    `- Claude Desktop: in ${setups.claudeDesktopFile}, merge this into "mcpServers" and keep ` +
      "the other entries, then ask the user to restart Claude Desktop. If you cannot edit " +
      "that file, give this block to the user:",
    `   ${indent(setups.claudeDesktop)}`,
    `- Codex: in ${setups.codexFile}, add this table, or replace the existing [mcp_servers.formwork] table:`,
    `   ${indent(setups.codex)}`,
    "",
    "When you use Formwork:",
    "- Give every tool absolute paths.",
    "- Read the resource formwork://guide before you write Markdown for Formwork.",
    "- Run check_markdown before convert_markdown.",
  ].join("\n");
}
