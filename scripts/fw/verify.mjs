import { execFileSync, spawnSync } from "node:child_process";
import { appendFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { runChecks } from "./checks.mjs";
import { checkHistory } from "./tracked-paths.mjs";

const logFile = "target/fw.log";

function git(...args) {
  return execFileSync("git", args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trimEnd();
}

function requireClean() {
  if (git("rev-parse", "--show-prefix") ||
      git("status", "--porcelain", "--untracked-files=all", "--ignore-submodules=none")) {
    throw new Error("Run at the root of a clean worktree");
  }
}

function describe({ status, command, durationMs, counts, skips }) {
  const cases = counts ? "  " + Object.entries(counts).map(([key, n]) => n + " " + key).join(", ") : "";
  return [status + "  " + command + "  " + (durationMs / 1000).toFixed(1) + " s" + cases, ...skips ?? []].join("\n  ");
}

/** Run a selection on the committed tree with a temporary Formwork home, and print its summary. */
function run(selection) {
  requireClean();
  if (!selection.suite || selection.suite === "tooling") checkHistory();
  const head = git("rev-parse", "HEAD");
  mkdirSync("target", { recursive: true });
  writeFileSync(logFile, "");
  const home = mkdtempSync(join(tmpdir(), "formwork-home-"));
  const previous = process.env.FORMWORK_HOME;
  process.env.FORMWORK_HOME = home;
  let result;
  try {
    result = runChecks(selection, text => appendFileSync(logFile, text), check => console.log(describe(check)));
  } finally {
    if (previous === undefined) delete process.env.FORMWORK_HOME;
    else process.env.FORMWORK_HOME = previous;
    rmSync(home, { recursive: true, force: true });
  }
  requireClean();
  if (git("rev-parse", "HEAD") !== head) throw new Error("HEAD changed during the checks");
  if (result.error) console.log(result.error);
  console.log(Object.entries(result.versions).map(([tool, version]) => tool + ": " + version).join("\n"));
  console.log((result.ok ? "OK" : "FAILED") + "  " + result.suites.join(", ") + "  at " + head);
  return result.ok;
}

/** List the paths that differ between HEAD and the commit where it left origin/main. */
export function changedPaths() {
  return git("diff", "--name-only", "--no-renames", "-z", "origin/main...HEAD").split("\0").filter(Boolean);
}

/** Run the suites required by the committed changes since origin/main. */
export function verify() {
  const paths = changedPaths();
  if (!paths.length) throw new Error("No committed change since origin/main");
  const ok = run({ paths });
  if (!ok) {
    console.error(readFileSync(logFile, "utf8").split("\n").slice(-60).join("\n"));
    console.error("Full log: " + logFile);
  }
  return ok;
}

// The Git of the CI images lacks --no-lazy-fetch, which quality.mjs uses. Drop the option and
// deny every transport instead. Leave ordinary Git calls alone.
function offlineGit(dir) {
  if (spawnSync("git", ["--no-lazy-fetch", "--version"]).status === 0) return;
  if (process.platform === "win32") throw new Error("Update Git to support --no-lazy-fetch");
  writeFileSync(join(dir, "git"), `#!/bin/sh
PATH=\${PATH#*:}
if [ "$1" = --no-optional-locks ]; then
  export GIT_OPTIONAL_LOCKS=0
  shift
fi
if [ "$1" = --no-replace-objects ] && [ "$2" = --no-lazy-fetch ]; then
  export GIT_ALLOW_PROTOCOL='' GIT_NO_REPLACE_OBJECTS=1
  shift 2
fi
exec git "$@"
`, { mode: 0o700 });
  process.env.PATH = dir + delimiter + process.env.PATH;
}

/** Run one named suite, whatever changed. Only `tooling` needs the history since origin/main. */
export function ci(suite) {
  const dir = mkdtempSync(join(tmpdir(), "formwork-ci-"));
  const path = process.env.PATH;
  try {
    offlineGit(dir);
    const ok = run({ suite });
    if (!ok) process.stderr.write(readFileSync(logFile));
    return ok;
  } finally {
    process.env.PATH = path;
    rmSync(dir, { recursive: true, force: true });
  }
}
