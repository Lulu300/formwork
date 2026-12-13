import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

/** Exact versions of the release archives installed by the tooling job. */
export const scriptTools = { shellcheck: "0.12.0", actionlint: "1.7.12" };

/** Read each tool's version field, excluding distributor and compiler information. */
export function scriptVersion(tool, output) {
  return tool === "shellcheck" ? /^version: (.+)$/m.exec(output)?.[1] : output.split(/\r?\n/)[0];
}

function tracked(...args) {
  return execFileSync("git", args, { encoding: "utf8" }).split("\0").filter(Boolean);
}

// actionlint checks the eval calls but cannot see through the Mac runner's indirection.
// Accept the three scalar forms used here. Fail visibly when that convention changes.
function macScripts() {
  const yaml = readFileSync(".forgejo/workflows/macos.yml", "utf8").replaceAll("\r\n", "\n");
  const names = new Set(Array.from(yaml.matchAll(/run: eval "\$(\w+)"/g), match => match[1]));
  if (!names.size) throw new Error("Review Mac inline script selection");
  const scripts = [];
  for (const name of names) {
    const match = new RegExp("^  " + name + ": (.+)\\n((?:    .*\\n)*)", "m").exec(yaml);
    if (!match) throw new Error("Missing Mac inline script: " + name);
    const [, value, block] = match;
    const script = value === "|" ? block : value.replace(/^'(.*)'$/, "$1");
    if (!script || /^[>|"]/.test(script)) throw new Error("Review Mac inline script: " + name);
    scripts.push("# " + name + "\n" + script.replace(/\$\{\{[^}]+\}\}/g, "expression"));
  }
  return { input: scripts.join("\n"), files: [...names] };
}

/** Select tracked inputs only, including extensionless shell launchers and both YAML suffixes. */
export function scriptInputs() {
  const workflows = tracked("ls-files", "-z", "--", ".forgejo/workflows").filter(path => /\.ya?ml$/.test(path));
  for (const name of ["ci-image", "ci", "linux", "macos", "windows"]) {
    if (!workflows.includes(".forgejo/workflows/" + name + ".yml")) throw new Error("Missing workflow: " + name);
  }
  const scripts = new Set([
    ...tracked("ls-files", "-z", "--", "*.sh", "*.bash", "*.dash", "*.ksh"),
    ...tracked("grep", "-IlzE", "^#!.*[ /](ba|da|k)?sh([[:space:]]|$)"),
  ]);
  if (!scripts.has("fw") || !scripts.has("scripts/package-paths.sh")) throw new Error("Missing shell inputs");
  return { standalone: { files: [...scripts].sort() }, workflows: { files: workflows }, mac: macScripts() };
}
