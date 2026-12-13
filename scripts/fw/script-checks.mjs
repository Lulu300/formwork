import {
  closeSync, copyFileSync, mkdirSync, mkdtempSync, openSync, readFileSync, readSync, rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { trackedPaths } from "./scope.mjs";

/** Exact versions of the release archives installed by the tooling job. */
export const scriptTools = { shellcheck: "0.12.0", actionlint: "1.7.12" };

/** Read each tool's version field, excluding distributor and compiler information. */
export function scriptVersion(tool, output) {
  return tool === "shellcheck" ? /^version: (.+)$/m.exec(output)?.[1] : output.split(/\r?\n/)[0];
}

// A fenced example is not a launcher. Inspect only a short prefix of validated files.
function shellScript(path) {
  if (/\.(?:sh|bash|dash|ksh)$/.test(path)) return true;
  const fd = openSync(path, "r");
  try {
    const prefix = Buffer.alloc(512);
    const bytes = readSync(fd, prefix);
    return /^#!.*[ /](ba|da|k)?sh(\s|$)/.test(prefix.toString("utf8", 0, bytes));
  } finally {
    closeSync(fd);
  }
}

const config = "ci/actionlint.yaml";
const workflowPath = name => ".forgejo/workflows/" + name + ".yml";
const text = path => readFileSync(path, "utf8").replaceAll("\r\n", "\n");

function workflowPaths(paths) {
  if (!paths.includes(config)) throw new Error("Missing tracked actionlint config");
  const workflows = paths.filter(path => /^\.forgejo\/workflows\/.*\.ya?ml$/s.test(path));
  for (const name of ["ci-image", "ci", "linux", "macos", "windows"]) {
    if (!workflows.includes(workflowPath(name))) throw new Error("Missing workflow: " + name);
  }
  return workflows;
}

/** Snapshot the test modules' own checkout before any fixture changes the working directory. */
export function workflowFixtures() {
  const cwd = process.cwd();
  try {
    process.chdir(resolve(import.meta.dirname, "../.."));
    const paths = workflowPaths(trackedPaths({ regular: true }));
    const files = Object.fromEntries([...paths, config].map(path => [path, text(path)]));
    return { files, workflow: name => files[workflowPath(name)] };
  } finally {
    process.chdir(cwd);
  }
}

// actionlint checks the eval calls but cannot see through the Mac runner's indirection.
// Accept the three scalar forms used here. Fail visibly when that convention changes.
function macScripts() {
  const yaml = text(workflowPath("macos")) + "\n";
  const names = new Set();
  for (const [, call] of yaml.matchAll(/^ +(?:- )?run: +(eval\b.*)$/gm)) {
    const name = /^eval "\$(\w+)"$/.exec(call)?.[1];
    if (!name) throw new Error("Review Mac inline script invocation");
    names.add(name);
  }
  if (!names.size) throw new Error("Review Mac inline script selection");
  const scripts = [];
  for (const name of names) {
    const match = new RegExp("^  " + name + ": +(.+)\\n((?: {3,}.*\\n| *\\n)*)", "m").exec(yaml);
    if (!match) throw new Error("Missing Mac inline script: " + name);
    const [, value, block] = match;
    let script;
    if (value === "|") {
      // YAML removes the first nonempty line's indentation, including on here-doc delimiters.
      const indent = /^ +(?=\S)/m.exec(block)?.[0];
      if (indent) script = block.replace(new RegExp("^" + indent, "gm"), "");
    } else if (!block.trim()) {
      if (/^'(?:[^']|'')*'$/.test(value)) script = value.slice(1, -1).replaceAll("''", "'");
      else if (/^[\w./-]/.test(value)) script = value;
    }
    if (!script?.trim()) throw new Error("Review Mac inline script: " + name);
    scripts.push("# " + name + "\n" + script.replace(/\$\{\{[^}]+\}\}/g, "expression"));
  }
  return { input: scripts.join("\n"), files: [...names] };
}

/** Select scripts only after validating the entire index and all on-disk path components. */
export function scriptInputs() {
  const paths = trackedPaths({ regular: true });
  const workflows = workflowPaths(paths);
  const scripts = paths.filter(shellScript);
  if (!scripts.includes("fw") || !scripts.includes("scripts/package-paths.sh")) throw new Error("Missing shell inputs");
  return { standalone: { files: scripts }, workflows: { files: workflows }, mac: macScripts() };
}

/** Keep ignored files out of tool discovery and deny even absolute external ShellCheck sources. */
export function withScriptFiles(run) {
  const inputs = scriptInputs();
  const dir = mkdtempSync(join(tmpdir(), "formwork-lint-"));
  try {
    for (const file of [...inputs.standalone.files, ...inputs.workflows.files, config]) {
      const dest = join(dir, file);
      mkdirSync(dirname(dest), { recursive: true });
      copyFileSync(file, dest);
    }
    // Preserve actionlint's script, dialect and diagnostics, dropping only its -x permission.
    writeFileSync(join(dir, "inline-shellcheck"), `#!/bin/sh
if [ "$1 $2 $3 $4" != "--norc -f json -x" ]; then
  echo "Unexpected actionlint ShellCheck options" >&2
  exit 2
fi
shift 4
exec shellcheck --norc -f json "$@"
`, { mode: 0o700, flag: "wx" });
    return run(dir, inputs);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
