import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";

const cli = new URL("../fw.mjs", import.meta.url);
const id = "WP-157";

// Substitute only the external build tools. Use real Git, Node and the trusted launcher.
const fake = `
import child from "node:child_process";
import { syncBuiltinESMExports } from "node:module";
import { resolve } from "node:path";
import { writeFileSync } from "node:fs";

const original = child.spawnSync;
child.spawnSync = (tool, args, options) => {
  if (!["cargo", "rustc", "npm", "cmd.exe"].includes(tool)) return original(tool, args, options);
  const ok = stdout => ({ stdout, status: 0, signal: null });
  if (args.includes("--version")) return ok("synthetic 1");
  if (args[0] === "metadata") {
    const packages = ["ops", "pdf", "formwork", "formwork-app"].map((name, id) => {
      const dir = ["crates/ops", "crates/pdf", "crates/cli", "app/src-tauri"][id];
      const binary = ["store", "libreoffice"][id];
      const targets = binary ? [{ name: binary, kind: ["test"], src_path: resolve(dir, "tests/" + binary + ".rs") }] : [];
      return { id, name, manifest_path: resolve(dir, "Cargo.toml"), targets, dependencies: [] };
    });
    return ok(JSON.stringify({ packages, workspace_members: [0,1,2,3], workspace_default_members: [0,1,2] }));
  }
  if (options.cwd === "app") return ok(" Tests  3 passed (3)");
  if (args[0] !== "test") return ok("");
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
  const header = { id, branch: "wp/157-verification", owns: ["fw"], dependsOn: [], spec: [], pitfalls: [] };
  write("docs/work/WP-157.md", [
    "# WP-157 synthetic", "## Owns and dependencies", "```json", JSON.stringify(header), "```",
    "## User decisions", "", "## Acceptance", "Run checks.",
  ].join("\n"));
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
  function run(scenario, command = "verify", target = id) {
    const env = { ...process.env, SCENARIO: scenario };
    delete env.NODE_TEST_CONTEXT;
    const args = ["--import", "./fake.mjs", "--input-type=module", "-e",
      'await import("' + cli.href + '")', "fw", command, target];
    if (command !== "gate") args.push("--base", base);
    return spawnSync(process.execPath, [...args, "--scratch", scratch], { cwd, env, encoding: "utf8" });
  }
  return { git, write, read, save, run, scratch };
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
  assert.equal(read("CI-app").checks.length, 6);
  assert.deepEqual(read(id), proof);
  assert.equal(run("ok", "suite", "unknown").status, 1);
  assert.equal(run("failed").status, 1);
  assert.match(readFileSync(join(scratch, id + ".log"), "utf8"), /MTH-01/);
  assert.equal(read(id).checks.at(-1).exit, 101);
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

test("gate requires all eight independent reports, integrated execution and current CI evidence", t => {
  const { git, read, save, run } = fixture(t);
  git("branch", "-m", "main");
  const result = run("ok", "verify", "WORKFLOW");
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const proof = read("WORKFLOW");
  const { base, tip, tree } = proof;
  const platform = { tip, status: "ok", executed: 2, unavailable: 0, report: "job 1" };
  const ledger = { base, tip, packages: {}, openFixes: [], requiredCI: ["platform"], ci: { platform } };
  const gate = () => run("ok", "gate", "WORKFLOW");
  for (const number of [156, 157, 158, 159, "159b", 160, 161, 162]) {
    const id = "WP-" + number;
    ledger.packages[id] = { base, tip, author: "A" };
    save(id, { ...proof, id });
    if (number !== "159b") save(id + ".review", { id, base, tip, tree, decision: "PASS", verifier: "V", report: "Reviewed" });
  }
  save("gate", ledger);
  assert.match(gate().stdout, /pending: WP-159b independent report/);
  save("WP-159b.review", { id: "WP-159b", base, tip, tree, decision: "PASS", verifier: "V", report: "Advisory findings" });
  assert.equal(gate().status, 0);
  save("gate", { ...ledger, openFixes: ["FIX-1"], ci: { platform: { ...platform, unavailable: 1 } } });
  save("WP-158", { ...proof, id: "WP-158", tree: base });
  save("WP-159", { ...proof, id: "WP-159", status: "failed" });
  save("WORKFLOW", { ...proof, checks: proof.checks.slice(0, -1) });
  const blocked = gate();
  assert.equal(blocked.status, 1);
  assert.match(blocked.stdout, /pending: .*WORKFLOW checks.*platform CI/);
  assert.match(blocked.stdout, /failed: .*FIX.*WP-159 checks/);
  assert.match(blocked.stdout, /stale: WP-158 checks/);
});
