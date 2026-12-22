import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";

const launcher = new URL("../fw.mjs", import.meta.url).href;

// Substitute only the external build tools. Git, Node and the launcher are real.
const fake = `
import child from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { resolve } from "node:path";

const original = child.spawnSync;
const scenario = process.env.SCENARIO;
child.spawnSync = (tool, args, options) => {
  if (!["cargo", "rustc", "npm", "cmd.exe"].includes(tool)) return original(tool, args, options);
  const ok = stdout => ({ stdout, status: 0, signal: null });
  if (args.includes("--version")) return ok("synthetic 1");
  if (args[0] === "metadata") {
    const packages = [["ops", "crates/ops", "store"], ["pdf", "crates/pdf", "libreoffice"],
      ["formwork", "crates/cli"], ["formwork-app", "app/src-tauri"]].map(([name, dir, binary], id) => ({
      id, name, manifest_path: resolve(dir, "Cargo.toml"), dependencies: [],
      targets: binary ? [{ name: binary, kind: ["test"], src_path: resolve(dir, "tests/" + binary + ".rs") }] : [],
    }));
    return ok(JSON.stringify({ packages, workspace_members: [0, 1, 2, 3], workspace_default_members: [0, 1, 2] }));
  }
  if (options.cwd === "app") return ok(" Tests  3 passed (3)");
  if (args[0] === "build") {
    if (scenario === "failed-cli") return { status: 101, stdout: "build failed" };
    if (scenario !== "missing-cli") {
      mkdirSync("target/debug", { recursive: true });
      writeFileSync("target/debug/formwork" + (process.platform === "win32" ? ".exe" : ""), "synthetic");
    }
  }
  if (args[0] !== "test") return ok("");
  if (args.includes("formwork-app") && scenario === "skip-cli") {
    return ok("skipped: the formwork CLI is not built\\ntest result: ok. 4 passed; 0 failed; 0 ignored;");
  }
  switch (scenario) {
    case "failed": return { status: 101, stdout: "MTH-01 timing failure" };
    case "cancelled": return { status: null, signal: "SIGTERM" };
    case "missing": return { status: null, error: new Error("runner absent") };
    case "empty": return ok("test result: ok. 0 passed; 0 failed; 1 ignored;");
    case "skipped": return ok("skipped: engine unavailable\\ntest result: ok. 1 passed; 0 failed; 0 ignored;");
    case "dirty": writeFileSync("AGENTS.md", "dirty"); break;
    case "changed": child.execFileSync("git", ["commit", "--allow-empty", "-qm", "test: move HEAD"]); break;
  }
  return ok("skipped: optional engine\\ntest result: ok. 3 passed; 0 failed; 1 ignored;");
};
syncBuiltinESMExports();
`;

/** A synthetic repository whose origin/main is the first commit. */
function fixture(t) {
  const parent = mkdtempSync(join(tmpdir(), "formwork-verify-"));
  t.after(() => rmSync(parent, { recursive: true, force: true }));
  const cwd = join(parent, "repo");
  const git = (...args) => execFileSync("git", args, { cwd, encoding: "utf8" }).trim();
  function commit(path, text) {
    mkdirSync(dirname(join(cwd, path)), { recursive: true });
    writeFileSync(join(cwd, path), text);
    git("add", ".");
    git("commit", "-qm", "test: change " + path);
  }
  mkdirSync(cwd);
  git("init", "-q", "-b", "main");
  git("config", "user.name", "Test");
  git("config", "user.email", "test@example.invalid");
  git("config", "commit.gpgSign", "false");
  git("config", "core.hooksPath", join(parent, "no-hooks"));
  writeFileSync(join(cwd, ".gitignore"), "target/\n");
  writeFileSync(join(cwd, "fake.mjs"), fake);
  commit("scripts/fw/example.test.mjs", `import { execFileSync } from "node:child_process";
import { test } from "node:test";
test("offline Git", () => execFileSync("git",
  ["--no-optional-locks", "--no-replace-objects", "--no-lazy-fetch", "rev-parse", "HEAD"]));`);
  git("update-ref", "refs/remotes/origin/main", "HEAD");
  function fw(args, scenario = "ok", options = {}) {
    const env = { ...process.env, SCENARIO: scenario, ...options.env };
    for (const name of ["NODE_TEST_CONTEXT", "CARGO_BUILD_TARGET", "CARGO_TARGET_DIR"]) delete env[name];
    const result = spawnSync(process.execPath, ["--import", "./fake.mjs", "--input-type=module", "-e",
      `await import("${launcher}")`, "fw", ...args], { cwd: options.cwd ?? cwd, env, encoding: "utf8" });
    return { status: result.status, summary: result.stdout, output: result.stdout + result.stderr };
  }
  return { parent, cwd, git, commit, fw };
}

test("verify selects suites from the committed diff and prints counts", t => {
  const { git, commit, fw } = fixture(t);
  assert.match(fw(["verify"]).output, /No committed change since origin\/main/);
  commit("AGENTS.md", "synthetic");
  const small = fw(["verify"]);
  assert.equal(small.status, 0, small.output);
  assert.ok(small.output.includes("OK  tooling  at " + git("rev-parse", "HEAD")));
  assert.match(small.output, /node --test .+ 1 passed, 0 failed/);
  commit("crates/ops/lib.rs", "synthetic");
  const engine = fw(["verify"]);
  assert.equal(engine.status, 0, engine.output);
  assert.match(engine.output, /OK {2}rust, tooling {2}at/);
  assert.match(engine.output, /cargo test --locked  [\d.]+ s  2 passed, 0 failed, 1 ignored, 1 unavailable\n  skipped: optional/);
  commit("app/test.ts", "synthetic");
  const full = fw(["verify"]);
  assert.equal(full.status, 0, full.output);
  assert.match(full.output, /OK {2}rust, tooling, cli, app/);
  assert.ok(full.output.indexOf("cargo build --locked -p formwork ") <
    full.output.indexOf("cargo test --locked -p formwork-app"));
});

test("failed, cancelled, unavailable, skipped and empty runs cannot pass, and a failure shows the log", t => {
  const { cwd, commit, fw } = fixture(t);
  commit("crates/ops/lib.rs", "synthetic");
  for (const scenario of ["failed", "cancelled", "missing", "skipped", "empty"]) {
    const { status, output } = fw(["verify"], scenario);
    assert.equal(status, 1, output);
    assert.match(output, /FAILED/);
    if (scenario === "failed") assert.match(output, /MTH-01 timing failure[\s\S]+Full log: target\/fw\.log/);
  }
  assert.match(readFileSync(join(cwd, "target/fw.log"), "utf8"), /\$ cargo test --locked/);
});

test("the app suite rejects a missing or failed CLI and never counts silent skips", t => {
  const { fw } = fixture(t);
  assert.equal(fw(["ci", "app"], "missing-cli").status, 1);
  assert.equal(fw(["ci", "app"], "failed-cli").status, 1);
  const { status, summary } = fw(["ci", "app"], "skip-cli");
  assert.equal(status, 1);
  assert.match(summary, /CLI unavailable during native app tests/);
  assert.doesNotMatch(summary, /4 passed/);
  assert.equal(fw(["ci", "app"]).status, 0);
});

test("a dirty tree, and a tree or HEAD changed by the checks, are rejected", t => {
  const { cwd, git, commit, fw } = fixture(t);
  commit("AGENTS.md", "synthetic");
  commit("crates/ops/lib.rs", "synthetic");
  writeFileSync(join(cwd, "untracked"), "");
  assert.match(fw(["verify"]).output, /clean worktree/);
  rmSync(join(cwd, "untracked"));
  assert.match(fw(["verify"], "dirty").output, /clean worktree/);
  git("restore", "AGENTS.md");
  assert.match(fw(["verify"], "changed").output, /HEAD changed/);
});

test("named suites run on a detached checkout with an older Git, and tooling rejects a shallow one", t => {
  const { parent, cwd: repo, commit, fw } = fixture(t);
  commit("README.md", "Prose");
  const cwd = join(parent, "checkout");
  const shallow = join(parent, "shallow");
  execFileSync("git", ["clone", "--quiet", "--no-local", repo, cwd]);
  execFileSync("git", ["clone", "--quiet", "--depth=1", "--no-local", repo, shallow]);
  for (const dir of [cwd, shallow]) execFileSync("git", ["checkout", "--detach", "-q"], { cwd: dir });
  const env = {};
  if (process.platform !== "win32") {
    writeFileSync(join(parent, "git"), '#!/bin/sh\ncase " $* " in *" --no-lazy-fetch "*) exit 129;; esac\n' +
      'PATH=${PATH#*:} exec git "$@"\n', { mode: 0o700 });
    env.PATH = parent + ":" + process.env.PATH;
  }
  const { status, output } = fw(["ci", "tooling"], "ok", { cwd, env });
  assert.equal(status, 0, output);
  assert.match(output, /1 passed/);
  const cli = fw(["ci", "cli"], "ok", { cwd: shallow, env });
  assert.equal(cli.status, 0, cli.output);
  const tooling = fw(["ci", "tooling"], "ok", { cwd: shallow, env });
  assert.equal(tooling.status, 1);
  assert.match(tooling.output, /shallow checkout/);
  assert.match(fw(["ci", "unknown"], "ok", { cwd, env }).output, /Unknown suite/);
  assert.match(fw(["ci"], "ok", { cwd, env }).output, /Usage/);
});

test("a private path stops verify and tooling even after a later commit removed it", t => {
  const { git, commit, fw } = fixture(t);
  commit("AGENTS.md", "synthetic");
  commit("docs/Samples/synthetic name.txt", "synthetic");
  git("rm", "-q", "docs/Samples/synthetic name.txt");
  git("commit", "-qm", "test: remove the private path");
  commit("AGENTS.md", "later");
  for (const args of [["verify"], ["ci", "tooling"]]) {
    const { status, output } = fw(args);
    assert.equal(status, 1);
    assert.match(output, /Private samples path/);
    assert.doesNotMatch(output, /synthetic name/);
  }
  git("update-ref", "-d", "refs/remotes/origin/main");
  assert.equal(fw(["ci", "tooling"]).status, 1);
});

test("a private path that only a merge commit adds is found", t => {
  const { cwd, git, commit, fw } = fixture(t);
  git("checkout", "-qb", "side");
  commit("side.md", "synthetic");
  git("checkout", "-q", "main");
  commit("AGENTS.md", "synthetic");
  git("merge", "-q", "--no-commit", "--no-ff", "side");
  mkdirSync(join(cwd, "samples"));
  writeFileSync(join(cwd, "samples/a"), "synthetic");
  git("add", ".");
  git("commit", "-qm", "test: merge");
  git("rm", "-q", "samples/a");
  git("commit", "-qm", "test: remove the private path");
  assert.match(fw(["ci", "tooling"]).output, /Private samples path/);
});
