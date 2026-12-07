import { describe, expect, it } from "vitest";

import {
  type CommandLine,
  agentInstructions,
  agentSetups,
  basicCommands,
  cliState,
  commandArgs,
  shellWord,
  unknownCommandLine,
} from "./agents";

const MAC: CommandLine = {
  path: "/usr/local/bin/formwork",
  version: "formwork 4.1.0",
  link: "/usr/local/bin/formwork",
  link_missing: false,
  os: "macos",
};
const WINDOWS: CommandLine = {
  path: "C:\\Users\\Jean Dupont\\AppData\\Local\\Formwork\\bin\\formwork.exe",
  version: "formwork 4.1.0",
  link: null,
  link_missing: false,
  os: "windows",
};
const LINUX: CommandLine = {
  path: "/usr/bin/formwork",
  version: "formwork 4.1.0",
  link: null,
  link_missing: false,
  os: "linux",
};

describe("cliState", () => {
  it("is ready when the CLI answers, and asks for the link on macOS when it is missing", () => {
    expect(cliState(MAC)).toBe("ready");
    expect(cliState({ ...MAC, path: "/Applications/Formwork.app/Contents/MacOS/formwork", link_missing: true })).toBe(
      "link",
    );
  });

  it("is missing when the CLI does not answer or cannot be found", () => {
    expect(cliState({ ...LINUX, version: null })).toBe("missing");
    expect(cliState({ ...LINUX, path: null, version: null })).toBe("missing");
    // A CLI that does not answer needs a reinstall, link or not.
    expect(cliState({ ...MAC, version: null, link_missing: true })).toBe("missing");
  });
});

describe("shellWord", () => {
  it("leaves a plain path alone and quotes one with spaces for the OS's shell", () => {
    expect(shellWord("/usr/bin/formwork", "linux")).toBe("/usr/bin/formwork");
    expect(shellWord("C:\\Formwork\\bin\\formwork.exe", "windows")).toBe("C:\\Formwork\\bin\\formwork.exe");
    expect(shellWord("/Users/jo/My Apps/formwork", "macos")).toBe("'/Users/jo/My Apps/formwork'");
    expect(shellWord("/home/o'neil/formwork", "linux")).toBe("'/home/o'\\''neil/formwork'");
    expect(shellWord(WINDOWS.path!, "windows")).toBe(`"${WINDOWS.path}"`);
  });
});

describe("commandArgs", () => {
  it("keeps each option with its value", () => {
    expect(commandArgs("formwork convert rapport.md --profile <id>")).toEqual([
      "formwork",
      "convert",
      "rapport.md",
      "--profile <id>",
    ]);
    expect(commandArgs("formwork convert rapport.docx --to md")).toEqual(["formwork", "convert", "rapport.docx", "--to md"]);
  });

  it("keeps `--` with the path after it", () => {
    expect(commandArgs(agentSetups(MAC).claudeCode)).toEqual([
      "claude",
      "mcp",
      "add",
      "--scope user",
      "formwork",
      "-- /usr/local/bin/formwork",
      "mcp",
    ]);
  });

  it("keeps a quoted path with spaces in one argument", () => {
    expect(commandArgs(agentSetups(WINDOWS).claudeCode).slice(-2)).toEqual([`-- "${WINDOWS.path}"`, "mcp"]);
    const quoted = shellWord("/home/o'neil/My Apps/formwork", "linux");
    expect(commandArgs(`${quoted} --help`)).toEqual([quoted, "--help"]);
  });

  it("splits a plain command at each word", () => {
    expect(commandArgs("formwork profile list")).toEqual(["formwork", "profile", "list"]);
    expect(commandArgs("formwork --help")).toEqual(["formwork", "--help"]);
  });
});

describe("agentSetups", () => {
  it("fills the macOS path in each agent's setup", () => {
    const setups = agentSetups(MAC);
    expect(setups.claudeCode).toBe("claude mcp add --scope user formwork -- /usr/local/bin/formwork mcp");
    expect(JSON.parse(setups.claudeDesktop)).toEqual({
      mcpServers: { formwork: { command: "/usr/local/bin/formwork", args: ["mcp"] } },
    });
    expect(setups.claudeDesktopFile).toBe("~/Library/Application Support/Claude/claude_desktop_config.json");
    expect(setups.codex).toBe('[mcp_servers.formwork]\ncommand = "/usr/local/bin/formwork"\nargs = ["mcp"]');
    expect(setups.codexFile).toBe("~/.codex/config.toml");
    expect(setups.claudeDesktop).toContain('"args": ["mcp"]');
  });

  it("escapes a Windows path in JSON and TOML, and quotes it in the command", () => {
    const setups = agentSetups(WINDOWS);
    expect(setups.claudeCode).toBe(`claude mcp add --scope user formwork -- "${WINDOWS.path}" mcp`);
    expect(JSON.parse(setups.claudeDesktop).mcpServers.formwork.command).toBe(WINDOWS.path);
    expect(setups.codex).toContain(
      'command = "C:\\\\Users\\\\Jean Dupont\\\\AppData\\\\Local\\\\Formwork\\\\bin\\\\formwork.exe"',
    );
    expect(setups.claudeDesktopFile).toBe("%APPDATA%\\Claude\\claude_desktop_config.json");
    expect(setups.codexFile).toBe("%USERPROFILE%\\.codex\\config.toml");
  });

  it("names the Linux path and config folders", () => {
    const setups = agentSetups(LINUX);
    expect(setups.claudeCode).toBe("claude mcp add --scope user formwork -- /usr/bin/formwork mcp");
    expect(setups.claudeDesktopFile).toBe("~/.config/Claude/claude_desktop_config.json");
  });

  it("shows a placeholder when the OS cannot say where the CLI is", () => {
    const setups = agentSetups({ path: null, version: null, link: null,
  link_missing: false, os: "linux" });
    expect(setups.claudeCode).toBe("claude mcp add --scope user formwork -- '<path to formwork>' mcp");
  });
});

describe("agentInstructions", () => {
  it("gives an agent the CLI path, the setup of each agent and how to use the tools", () => {
    const text = agentInstructions(MAC);
    expect(text).toContain("The Formwork CLI is: /usr/local/bin/formwork");
    expect(text).toContain("Claude Code: run `claude mcp add --scope user formwork -- /usr/local/bin/formwork mcp`");
    expect(text).toContain('"command": "/usr/local/bin/formwork"');
    expect(text).toContain("~/Library/Application Support/Claude/claude_desktop_config.json");
    expect(text).toContain('[mcp_servers.formwork]\n   command = "/usr/local/bin/formwork"\n   args = ["mcp"]');
    expect(text).toContain("shows up in a new Claude Code session");
    expect(text).toContain("give this block to the user");
    expect(text).toContain("or replace the existing [mcp_servers.formwork] table");
    expect(text).toContain("absolute paths");
    expect(text).toContain("formwork://guide");
  });

  it("uses the Windows path and files on Windows", () => {
    const text = agentInstructions(WINDOWS);
    expect(text).toContain(`The Formwork CLI is: ${WINDOWS.path}`);
    expect(text).toContain("%USERPROFILE%\\.codex\\config.toml");
    expect(text).not.toContain("/usr/local/bin");
  });
});

describe("unknownCommandLine", () => {
  it("takes the OS from the user agent when the look-up fails", () => {
    const mac = unknownCommandLine("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15");
    expect(mac).toMatchObject({ path: null, version: null, os: "macos" });
    expect(agentSetups(mac).claudeDesktopFile).toBe("~/Library/Application Support/Claude/claude_desktop_config.json");
    expect(unknownCommandLine("Mozilla/5.0 (Windows NT 10.0; Win64; x64)").os).toBe("windows");
  });
});

describe("basicCommands", () => {
  it("lists the commands an app user starts with, ending with the help", () => {
    const commands = basicCommands("fr").map((item) => item.command);
    expect(commands).toEqual([
      "formwork convert rapport.md --profile <id>",
      "formwork convert rapport.docx --to md",
      "formwork check rapport.md",
      "formwork profile list",
      "formwork new rapport.md --profile <id>",
      "formwork --help",
    ]);
    expect(basicCommands("en")[0].command).toBe("formwork convert report.md --profile <id>");
  });
});
