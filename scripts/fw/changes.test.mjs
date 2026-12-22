import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { allJobs, gateProblems, requiredJobs, testedByPullRequest } from "./changes.mjs";
import { workspace } from "./test-workspace.mjs";

const jobs = (...paths) => requiredJobs(workspace(), paths).join(" ");
const full = allJobs.join(" ");
const script = join(import.meta.dirname, "changes.mjs");

test("changed paths select the jobs, and anything unknown selects them all", () => {
  for (const [expected, ...paths] of [
    ["tooling", "docs/checks.md", "docs/ci.md", "docs/release/word.md", "docs/spec/cli.md", "docs/spec/template-fill.md",
      "docs/spec/cli-files.md", "README.md", "scripts/fw/docs.test.mjs", "scripts/board.mjs"],
    ["tooling app windows", "app/src/lib/api/app.ts", "docs/checks.md"],
    ["tooling app dependencies msrv windows", "app/package-lock.json"],
    ["tooling linux app windows", "crates/core/src/lib.rs"],
    ["tooling linux app windows", "docs/GUIDE.md"],
    ["tooling linux app windows", "docs/spec/mcp.md"],
    ["tooling linux app windows", "docs/spec/mcp-profiles.md"],
    ["tooling linux app windows", "docs/pitfalls/TPL.md"],
    ["tooling linux app windows", "docs/pitfalls/TPL-24.md"],
    ["tooling linux app windows", "tests/fixtures/hdg/input.md"],
    ["tooling linux windows", "crates/render/src/lib.rs"],
    [full, "crates/core/Cargo.toml"],
    [full, "CHANGELOG.md"],
    [full, "rust-toolchain.toml"],
    [full, "assets/fonts/inter/OFL.txt"],
    [full, "unknown"],
  ]) assert.equal(jobs(...paths), expected, paths[0]);
});

test("a change to the workflows, the CI image or the checks themselves runs everything", () => {
  for (const path of [".forgejo/workflows/linux.yml", "ci/Dockerfile", "fw", "scripts/fw.mjs", "scripts/fw/changes.mjs"]) {
    assert.equal(jobs("docs/checks.md", path), full, path);
  }
});

const needs = (selection, results = {}) => ({
  changes: { result: "success", outputs: { jobs: selection } },
  ...Object.fromEntries(allJobs.map(name =>
    [name, { result: selection.split(" ").includes(name) ? "success" : "skipped",
      outputs: name === "windows" && selection.includes(name) ? { checked: "true" } : {} }])),
  ...results,
});

test("the gate opens only when every job ended as selected", () => {
  for (const selection of [full, "tooling", "tooling app windows", "none"]) {
    assert.deepEqual(gateProblems(needs(selection)), []);
  }
  for (const result of ["failure", "cancelled", "skipped", "", undefined]) {
    assert.equal(gateProblems(needs(full, { windows: { result } })).length, 1, result);
  }
  for (const result of ["failure", "cancelled", "success"]) {
    assert.equal(gateProblems(needs("tooling", { linux: { result } })).length, 1, result);
  }
  // What Forgejo reports for a call of windows.yml that skipped every job.
  const hollow = { windows: { result: "success", outputs: { checked: "" } } };
  assert.deepEqual(gateProblems(needs("tooling", hollow)), []);
  assert.deepEqual(gateProblems(needs(full, hollow)), ["windows: skipped, expected success"]);
  const { app, ...withoutApp } = needs(full);
  assert.deepEqual(gateProblems(withoutApp), ["app: missing, expected success"]);
  assert.equal(gateProblems(needs(full, { added: { result: "failure" } })).length, 1);
});

test("the gate stays closed without a readable selection", () => {
  const skipped = needs("none");
  for (const changes of [undefined, { result: "failure", outputs: { jobs: "none" } }, { result: "cancelled" },
    { result: "skipped" }, { result: "success" }, { result: "success", outputs: {} },
    { result: "success", outputs: { jobs: "" } }, { result: "success", outputs: { jobs: "typo" } }]) {
    assert.notEqual(gateProblems({ ...skipped, changes }).length, 0, JSON.stringify(changes));
  }
  const run = NEEDS => spawnSync(process.execPath, [script, "gate"], { env: { ...process.env, NEEDS } }).status;
  assert.equal(run(JSON.stringify(skipped)), 0);
  assert.notEqual(run(JSON.stringify(needs(full, { linux: { result: "failure" } }))), 0);
  assert.notEqual(run(""), 0);
});

test("a push skips the suites only for a merge whose tree the gate of its pull request passed", async t => {
  const dir = mkdtempSync(join(tmpdir(), "formwork-changes-"));
  const before = process.cwd();
  t.after(() => {
    process.chdir(before);
    rmSync(dir, { recursive: true, force: true });
  });
  process.chdir(dir);
  const git = (...args) => execFileSync("git", ["-c", "user.name=Test", "-c", "user.email=test@example.invalid",
    "-c", "commit.gpgSign=false", "-c", "core.hooksPath=/dev/null", ...args], { encoding: "utf8" }).trim();
  const commit = name => {
    writeFileSync(name, name);
    git("add", ".");
    git("commit", "-qm", name);
  };
  let calls = [];
  const env = { GITHUB_API_URL: "https://forge.invalid/api/v1", GITHUB_REPOSITORY: "o/r", TOKEN: "synthetic" };
  const proven = (status, context = "CI / gate (pull_request)", ok = true) => {
    calls = [];
    return testedByPullRequest(env, async (url, { headers }) => {
      calls.push([url, headers.authorization]);
      return { ok, status: 500, json: async () => ({ statuses: [{ context: "CI / linux (pull_request)", status: "success" },
        { context, status }] }) };
    });
  };
  git("init", "-q", "-b", "main");
  commit("base");
  assert.equal(await proven("success"), false, "not a merge");
  git("checkout", "-qb", "change");
  commit("change");
  const head = git("rev-parse", "HEAD");
  git("checkout", "-q", "main");
  git("merge", "-q", "--no-ff", "-m", "merge", "change");
  assert.equal(await proven("success"), true);
  assert.deepEqual(calls, [["https://forge.invalid/api/v1/repos/o/r/commits/" + head + "/status?limit=50", "token synthetic"]]);
  for (const status of ["failure", "pending", "skipped", "error", undefined]) assert.equal(await proven(status), false);
  assert.equal(await proven("success", "CI / gate (push)"), false);
  assert.equal(await proven("success", undefined, false), false, "HTTP error");
  assert.equal(await testedByPullRequest(env, async () => { throw new Error("offline"); }), false);

  // The pull request was behind main: nothing tested the merged tree.
  git("checkout", "-qb", "late", "change");
  commit("late");
  git("checkout", "-q", "main");
  commit("meanwhile");
  git("merge", "-q", "--no-ff", "-m", "merge", "late");
  assert.equal(await proven("success"), false);
  assert.deepEqual(calls, []);
});

test("each event writes a selection for the jobs to read", t => {
  const dir = mkdtempSync(join(tmpdir(), "formwork-plan-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const output = join(dir, "output");
  const plan = (event, manual = "") => {
    writeFileSync(output, "");
    // Outside a repository, so that a push proves nothing.
    const { status, stderr } = spawnSync(process.execPath, [script, "plan"], { cwd: dir, encoding: "utf8",
      env: { ...process.env, GITHUB_EVENT_NAME: event, MANUAL_JOBS: manual, GITHUB_OUTPUT: output } });
    return status === 0 ? readFileSync(output, "utf8") : stderr;
  };
  assert.equal(plan("schedule"), "jobs=" + full + "\n");
  assert.equal(plan("push"), "jobs=" + full + "\n");
  assert.equal(plan("unexpected"), "jobs=" + full + "\n");
  assert.equal(plan("workflow_dispatch", "linux"), "jobs=" + full.replace(" windows", "") + "\n");
  assert.equal(plan("workflow_dispatch", "lint"), "jobs=linux app\n");
  assert.doesNotMatch(plan("pull_request"), /^jobs=/);
});
