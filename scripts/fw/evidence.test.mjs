import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";

const cli = new URL("../fw.mjs", import.meta.url);
const id = "WP-157";
const phase = "4.13";
const listed = ["WP-156", "WP-157", "WP-158", "WP-159", "WP-159b", "WP-160", "WP-161", "WP-162"];

// Substitute only the external build tools. Use real Git, Node and the trusted launcher.
const fake = `
import child from "node:child_process";
import { syncBuiltinESMExports } from "node:module";
import { resolve } from "node:path";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";

const original = child.spawnSync;
child.spawnSync = (tool, args, options) => {
  if (!["cargo", "rustc", "npm", "cmd.exe"].includes(tool)) return original(tool, args, options);
  const ok = stdout => ({ stdout, status: 0, signal: null });
  if (args.includes("--version")) return ok("synthetic 1");
  if (args[0] === "metadata") {
    const workspace_root = resolve(options.cwd);
    const packages = ["ops", "pdf", "formwork", "formwork-app"].map((name, id) => {
      const dir = ["crates/ops", "crates/pdf", "crates/cli", "app/src-tauri"][id];
      const binary = ["store", "libreoffice"][id];
      const targets = binary ? [{ name: binary, kind: ["test"], src_path: resolve(workspace_root, dir, "tests/" + binary + ".rs") }] : [];
      // A later integrated commit drops the app's dependency on ops.
      const shared = id === 2 || (id === 3 && !existsSync(resolve(workspace_root, "new-graph")));
      const dependencies = shared ? [{ path: resolve(workspace_root, "crates/ops") }] : [];
      return { id, name, manifest_path: resolve(workspace_root, dir, "Cargo.toml"), targets, dependencies };
    });
    return ok(JSON.stringify({ workspace_root, packages, workspace_members: [0,1,2,3], workspace_default_members: [0,1,2] }));
  }
  if (options.cwd === "app") return ok(" Tests  3 passed (3)");
  if (args[0] === "build") {
    if (process.env.SCENARIO === "failed-cli") return { status: 101, stdout: "build failed" };
    if (process.env.SCENARIO !== "missing-cli") {
      mkdirSync("target/debug", { recursive: true });
      writeFileSync("target/debug/formwork" + (process.platform === "win32" ? ".exe" : ""), "synthetic");
    }
  }
  if (args[0] !== "test") return ok("");
  if (args.includes("formwork-app") && process.env.SCENARIO === "skip-cli") {
    return ok("skipped: the formwork CLI is not built\\ntest result: ok. 4 passed; 0 failed; 0 ignored;");
  }
  switch (process.env.SCENARIO) {
    case "failed": return { status: 101, stdout: "MTH-01 timing failure" };
    case "cancelled": return { status: null, signal: "SIGTERM" };
    case "missing": return { status: null, error: new Error("runner absent") };
    case "empty": return ok("test result: ok. 0 passed; 0 failed; 1 ignored;");
    case "skipped": return ok("skipped: engine unavailable\\ntest result: ok. 1 passed; 0 failed; 0 ignored;");
    case "dirty": writeFileSync("fw", "dirty"); break;
    case "changed": child.execFileSync("git", ["commit", "--allow-empty", "-qm", "test: move HEAD"]); break;
  }
  return ok("test result: ok. 2 passed; 0 failed; 1 ignored;");
};
syncBuiltinESMExports();
`;

function fixture(t) {
  const parent = mkdtempSync(join(tmpdir(), "formwork-evidence-"));
  t.after(() => rmSync(parent, { recursive: true, force: true }));
  const cwd = join(parent, "repo");
  const scratch = join(parent, "proof");
  const file = name => join(scratch, name + ".json");
  const read = name => JSON.parse(readFileSync(file(name), "utf8"));
  const save = (name, value) => writeFileSync(file(name), JSON.stringify(value));
  const git = (...args) => execFileSync("git", args, { cwd, encoding: "utf8" }).trim();
  function write(path, text) {
    mkdirSync(dirname(join(cwd, path)), { recursive: true });
    writeFileSync(join(cwd, path), text);
  }
  write(".gitignore", "target/\n");
  const header = { id, branch: "wp/157-verification", owns: ["fw", "app/test.ts"], dependsOn: [], spec: [], pitfalls: [] };
  // Every listed package needs a brief at the base. Only WP-157 is verified in the worktree.
  for (const name of listed) {
    const own = name === id ? header
      : { ...header, id: name, branch: "wp/" + name.slice(3) + "-other", owns: ["other/" + name] };
    write("docs/work/" + name + ".md", [
      "# " + name + " synthetic", "## Owns and dependencies", "```json", JSON.stringify(own), "```",
      "## User decisions", "", "## Acceptance", "Run checks.",
    ].join("\n"));
  }
  write("docs/work/phase.json", JSON.stringify({ phase, schedule: "docs/work/PHASE-4.13.md", packages: listed }));
  write("scripts/fw/example.test.mjs", 'import { test } from "node:test"; test("real execution", () => {});');
  write("fake.mjs", fake);
  git("init", "-q", "-b", header.branch);
  git("config", "user.name", "Test");
  git("config", "user.email", "test@example.invalid");
  git("config", "commit.gpgSign", "false");
  git("config", "core.hooksPath", join(parent, "no-hooks"));
  git("add", ".");
  git("commit", "-qm", "test: synthetic base");
  const base = git("rev-parse", "HEAD");
  write("fw", "candidate launcher must not run");
  git("add", "fw");
  git("commit", "-qm", "test: change launcher");
  function run(scenario, command = "verify", target = id, from = base) {
    const env = { ...process.env, SCENARIO: scenario };
    delete env.NODE_TEST_CONTEXT;
    delete env.CARGO_BUILD_TARGET;
    delete env.CARGO_TARGET_DIR;
    const args = ["--import", "./fake.mjs", "--input-type=module", "-e",
      'await import("' + cli.href + '")', "fw", command, target];
    if (command !== "gate") args.push("--base", from);
    return spawnSync(process.execPath, [...args, "--scratch", scratch], { cwd, env, encoding: "utf8" });
  }
  return { git, write, read, save, run, scratch, base };
}

test("trusted tool on a historical checkout records only execution and isolates partial suites", t => {
  const { git, read, run, scratch } = fixture(t);
  const result = run("ok");
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const proof = read(id);
  assert.equal(proof.status, "complete");
  assert.equal(proof.tip, git("rev-parse", "HEAD"));
  assert.equal(proof.tree, git("rev-parse", "HEAD^{tree}"));
  assert.equal(proof.checks.at(-1).counts.passed, 1);
  assert.ok(result.stdout.trim().split("\n").length <= 15);
  assert.doesNotMatch(result.stdout, /PASS/);
  assert.equal(run("ok", "suite", "app").status, 0);
  assert.equal(read("CI-app").status, "partial");
  assert.deepEqual(read("CI-app").required, ["cli", "app"]);
  assertNativeOrder(read("CI-app"));
  assert.deepEqual(read(id), proof);
  assert.equal(run("ok", "suite", "unknown").status, 1);
  const unknown = run("ok", "verify", "WP-999");
  assert.equal(unknown.status, 1);
  assert.match(unknown.stderr, /Unknown package/);
  assert.equal(run("failed").status, 1);
  assert.match(readFileSync(join(scratch, id + ".log"), "utf8"), /MTH-01/);
  assert.equal(read(id).checks.at(-1).exit, 101);
});

function assertNativeOrder(proof) {
  const commands = proof.checks.map(check => check.command);
  const build = "cargo build --locked -p formwork";
  assert.equal(commands.filter(cmd => cmd === build).length, 1);
  assert.ok(commands.indexOf(build) < commands.indexOf("cargo test --locked -p formwork-app"));
  assert.equal(proof.checks.at(-1).cliPresent, true);
}

test("app-only and named jobs reject a missing or failed CLI and never count silent skips", t => {
  const { run, read, write, git } = fixture(t);
  write("app/test.ts", "synthetic");
  git("add", "app");
  git("commit", "-qm", "test: change frontend");
  for (const [command, target, key] of [["suite", "app", "CI-app"], ["verify", id, id]]) {
    for (const scenario of ["missing-cli", "failed-cli"]) {
      assert.equal(run(scenario, command, target).status, 1);
      const proof = read(key);
      assert.equal(proof.status, scenario === "missing-cli" ? "unavailable" : "failed");
      assert.equal(proof.checks.at(-1).counts, undefined);
      assert.equal(proof.checks.at(-1).exit, scenario === "missing-cli" ? null : 101);
    }
  }
  assert.equal(run("skip-cli", "suite", "app").status, 1);
  assert.equal(read("CI-app").checks.at(-1).counts, undefined);
  assert.equal(run("ok").status, 0);
  assertNativeOrder(read(id));
});

test("cancelled, unavailable, skipped and empty selections cannot pass", t => {
  const { run, read } = fixture(t);
  for (const scenario of ["cancelled", "missing", "skipped", "empty"]) {
    assert.equal(run(scenario).status, 1);
    assert.equal(read(id).status, scenario === "cancelled" ? "cancelled" : "unavailable");
  }
});

test("reject dirty input, tracked changes on exit and even a same-tree HEAD change", t => {
  const { run, git, write, read } = fixture(t);
  write("fw", "dirty input");
  assert.equal(run("ok").status, 1);
  assert.equal(read(id).checks.length, 0);
  git("restore", "fw");
  assert.equal(run("changed").status, 1);
  assert.match(read(id).error, /HEAD changed/);
  assert.equal(run("dirty").status, 1);
  assert.equal(read(id).status, "stale");
});

test("gate requires all listed independent reports, integrated execution and current CI evidence", t => {
  const { git, read, save, run, write } = fixture(t);
  git("branch", "-m", "main");
  const history = {};
  const paths = { 158: "crates/ops/src/lib.rs", 159: "app/test.ts", 160: "crates/cli/src/main.rs", 161: "new-graph" };
  for (const [number, path] of Object.entries(paths)) {
    const base = git("rev-parse", "HEAD");
    write(path, "synthetic");
    git("add", path);
    git("commit", "-qm", "test: change " + path);
    history[number] = { base, tip: git("rev-parse", "HEAD"), tree: git("rev-parse", "HEAD^{tree}") };
  }
  const result = run("ok", "verify", phase);
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const proof = read("PHASE-4.13");
  assertNativeOrder(proof);
  const { base, tip } = proof;
  const platform = { tip, status: "ok", executed: 2, unavailable: 0, report: "job 1" };
  const ledger = { base, tip, packages: {}, openFixes: [], requiredCI: ["platform"], ci: { platform } };
  const gate = () => run("ok", "gate", phase);
  const wrong = run("ok", "gate", "9.9");
  assert.equal(wrong.status, 1);
  assert.match(wrong.stderr, /names phase 4\.13/);
  const tooling = { base, tip: history[158].base, tree: git("rev-parse", history[158].base + "^{tree}") };
  for (const number of listed.map(name => name.slice(3))) {
    const id = "WP-" + number;
    const revision = history[number] ?? tooling;
    const required = history[number] ? [...proof.required] : ["rust", "tooling"];
    if (number === "160") required.pop(); // CLI only
    const checks = proof.checks.filter(check => required.includes(check.suite));
    ledger.packages[id] = { ...revision, author: "A" };
    save(id, { ...proof, id, ...revision, required, checks });
    if (number !== "159b") save(id + ".review", { id, ...revision, decision: "PASS", verifier: "V", report: "Reviewed" });
  }
  save("gate", ledger);
  assert.match(gate().stdout, /pending: WP-159b independent report/);
  save("WP-159b.review", { id: "WP-159b", ...tooling, decision: "PASS", verifier: "V", report: "Advisory findings" });
  // Unavailable optional engines stay separate from the required platform job.
  const optional = read("WP-156");
  optional.checks.find(check => check.command === "cargo test --locked").counts.unavailable = 1;
  save("WP-156", optional);
  const ready = gate();
  assert.equal(ready.status, 0, ready.stderr + ready.stdout);

  // Removing the plan entry as well as all of its results must still block.
  for (const omissions of [{ 158: "app", 159: "app", 160: "cli" }, { 158: "cli", 159: "cli" }]) {
    const originals = new Map();
    for (const [number, suite] of Object.entries(omissions)) {
      const key = "WP-" + number;
      const original = read(key);
      originals.set(key, original);
      save(key, { ...original, required: original.required.filter(name => name !== suite),
        checks: original.checks.filter(check => check.suite !== suite) });
    }
    const incomplete = gate();
    assert.equal(incomplete.status, 1);
    for (const [key, original] of originals) {
      assert.ok(incomplete.stdout.includes(key + " checks"), incomplete.stdout);
      save(key, original);
    }
  }
  save("gate", { ...ledger, openFixes: ["FIX-1"], ci: { platform: { ...platform, unavailable: 1 } } });
  save("WP-158", { ...proof, id: "WP-158", tree: base });
  save("WP-159", { ...read("WP-159"), status: "failed" });
  const missing = read("WP-161");
  delete missing.checks.at(-1).cliPresent;
  save("WP-161", missing);
  save("PHASE-4.13", { ...proof, checks: proof.checks.slice(0, -1) });
  const blocked = gate();
  assert.equal(blocked.status, 1);
  assert.match(blocked.stdout, /pending: .*WP-161 checks.*PHASE-4.13 checks.*platform CI/);
  assert.match(blocked.stdout, /failed: .*FIX.*WP-159 checks/);
  assert.match(blocked.stdout, /stale: WP-158 checks/);
});

// Rewrite history so that the base predates the phase file, which the head still carries.
function predatePhase({ git, base }) {
  const head = git("rev-parse", "HEAD");
  git("checkout", "-q", "-B", "main", base);
  git("rm", "-q", "docs/work/phase.json");
  git("commit", "-qm", "test: base without phase file");
  const old = git("rev-parse", "HEAD");
  git("checkout", "-q", head, "--", ".");
  git("commit", "-qm", "test: add phase file");
  return old;
}

test("integrated run reads the phase from HEAD for a base that predates it, on main or detached", t => {
  const fx = fixture(t);
  const { git, read, run, save } = fx;
  const old = predatePhase(fx);
  assert.equal(run("ok", "verify", phase, old).status, 0);
  assert.equal(read("PHASE-4.13").branch, "main");
  assert.equal(read("PHASE-4.13").base, old);
  git("checkout", "-q", "--detach");
  const detached = run("ok", "verify", phase, old);
  assert.equal(detached.status, 0, detached.stderr + detached.stdout);
  assert.equal(read("PHASE-4.13").branch, null);
  assert.equal(read("PHASE-4.13").tip, git("rev-parse", "HEAD"));
  // Ownership still comes from the base, which has no briefs, and packages keep the assigned branch.
  const pkg = run("ok", "verify", id, old);
  assert.equal(pkg.status, 1);
  assert.match(pkg.stderr, /Missing or malformed|Unknown package/);
  // The gate reads the phase the same way.
  save("gate", { base: old, tip: git("rev-parse", "HEAD"), packages: {}, openFixes: [], requiredCI: [], ci: {} });
  const gated = run("ok", "gate", phase);
  assert.equal(gated.status, 1);
  assert.equal(gated.stderr, "");
  assert.match(gated.stdout, /pending: .*WP-157 assignment/);
});

test("integrated run still fails closed without a phase file, on a feature branch and for packages when detached", t => {
  const fx = fixture(t);
  const { git, run } = fx;
  const old = predatePhase(fx);
  git("checkout", "-q", "-b", "feature");
  const feature = run("ok", "verify", phase);
  assert.equal(feature.status, 1);
  assert.match(feature.stderr + feature.stdout, /on main or a detached checkout/);
  git("checkout", "-q", "main");
  // A phase file present at the base is not replaced by the head.
  assert.equal(run("ok", "verify", phase).status, 0);
  git("rm", "-q", "docs/work/phase.json");
  git("commit", "-qm", "test: drop phase file");
  const missing = run("ok", "verify", phase, old);
  assert.equal(missing.status, 1);
  assert.match(missing.stderr, /Missing or malformed docs\/work\/phase.json/);
  git("checkout", "-q", "--detach");
  const pkg = run("ok", "verify", id);
  assert.equal(pkg.status, 1);
  assert.match(pkg.stderr + pkg.stdout, /assigned worktree|clean/);
});
