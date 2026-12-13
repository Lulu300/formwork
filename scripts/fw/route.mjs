import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { verify } from "./evidence.mjs";

// Older Ubuntu Git lacks --no-lazy-fetch. Deny every transport for the offline
// probes, including those in tooling subprocesses. Leave ordinary Git calls alone.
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

/** Run one fixed CI job on the actual checkout, even at depth one or after a force push. */
export function ci(suite) {
  const head = execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim();
  const dir = mkdtempSync(join(tmpdir(), "formwork-ci-"));
  const path = process.env.PATH;
  try {
    offlineGit(dir);
    // A named suite never selects by diff. HEAD is always a valid evidence base.
    const ok = verify("CI", head, dir, suite);
    const file = join(dir, "CI-" + suite);
    process.stdout.write(readFileSync(file + ".json"));
    if (!ok && existsSync(file + ".log")) process.stderr.write(readFileSync(file + ".log"));
    return ok;
  } finally {
    process.env.PATH = path;
    rmSync(dir, { recursive: true, force: true });
  }
}
