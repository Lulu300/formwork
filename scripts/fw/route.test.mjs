import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const launcher = fileURLToPath(new URL("../fw.mjs", import.meta.url));
const workflow = name => readFileSync(new URL("../../.forgejo/workflows/" + name + ".yml", import.meta.url),
  "utf8").replaceAll("\r\n", "\n");
const ci = workflow("ci");
const linux = workflow("linux");
const windows = workflow("windows");
const full = "github.event_name != 'workflow_dispatch' || github.event.inputs.jobs == 'linux'";

// Check the actual trigger and suite steps. No path or history classifier is allowed
// to skip even a prose-only event while cancellation can hide earlier changes.
test("push and PR run all suites with one supported Linux app and independent engine checks", () => {
  assert.ok(ci.includes('on:\n  push:\n    branches: [main, "release/**"]\n  pull_request:\n  workflow_dispatch:'));
  assert.ok(windows.includes("on:\n  pull_request:\n  workflow_dispatch:"));
  assert.ok(linux.includes("on:\n  workflow_dispatch:"));
  assert.doesNotMatch(linux, /^  (push|pull_request):/m);
  const jobs = Object.fromEntries(ci.split("\njobs:\n")[1].split(/\n(?=  \w+:\n)/).map(job => {
    const [name, ...lines] = job.split("\n");
    return [name.trim().slice(0, -1), lines.join("\n")];
  }));
  assert.deepEqual(Object.keys(jobs).sort(), ["app", "cli", "dependencies", "linux", "msrv", "tooling"]);
  for (const name of ["tooling", "cli", "dependencies", "msrv"]) {
    assert.ok(jobs[name].startsWith("    if: " + full + "\n"));
  }
  for (const name of ["linux", "app"]) {
    assert.match(jobs[name], /^    if: >-\n      github.event_name != 'workflow_dispatch'\n      \|\| contains\(fromJSON\('\["lint", "linux"\]'\), github.event.inputs.jobs\)/);
  }
  for (const name of ["tooling", "cli"]) assert.ok(jobs[name].includes("- run: ./fw ci " + name));
  for (const [name, suite] of [["linux", "rust"], ["app", "app"]]) {
    assert.ok(jobs[name].includes("- if: " + full + "\n        run: ./fw ci " + suite));
  }
  for (const app of [jobs.app, linux]) {
    assert.match(app, /formwork-ci:[\d.-]+-22\.04/);
    assert.doesNotMatch(app, /touch app\/build/);
  }
  for (const file of [ci, linux]) assert.equal(file.match(/\.\/fw ci app\b/g)?.length, 1);
  for (const command of ["libreoffice-check.sh", "schema-check.sh", "pdf-check.sh", "--example perf",
    "--test libreoffice", "corpus::"]) assert.ok(jobs.linux.includes(command));
  assert.match(jobs.dependencies, /cargo deny --workspace check advisories licenses[\s\S]+notices\.mjs --check/);
  assert.match(jobs.msrv, /cargo \+[\d.]+ check/);
});

test("manual runs share the runner and retain separate lint, tests and packaging selections", () => {
  for (const file of [ci, linux, windows]) {
    assert.match(file, /^  group: .*formwork-home-server/m);
    assert.doesNotMatch(file, /paths(-ignore)?:/);
  }
  assert.match(ci, /options: \[linux, lint\]/);
  assert.match(linux, /package:\n    if: github.event_name == 'workflow_dispatch'/);
  assert.match(windows, /options: \[all, lint, tests, package\]/);
  assert.match(windows, /github.event_name == 'pull_request'[\s\S]*\["all", "lint", "tests"\]/);
  assert.match(windows, /needs: windows[\s\S]*!cancelled\(\)[\s\S]*\["all", "package"\]/);
});

test("a detached shallow docs tip runs tooling without an event base, including on older Git", t => {
  const parent = mkdtempSync(join(tmpdir(), "formwork-route-"));
  t.after(() => rmSync(parent, { recursive: true, force: true }));
  const repo = join(parent, "repo");
  const cwd = join(parent, "checkout");
  const git = (...args) => execFileSync("git", args, { cwd: repo, encoding: "utf8" }).trim();
  mkdirSync(join(repo, "scripts/fw"), { recursive: true });
  git("init", "-q", "-b", "main");
  git("config", "core.hooksPath", join(parent, "no-hooks"));
  git("config", "commit.gpgSign", "false");
  git("config", "user.name", "Test");
  git("config", "user.email", "test@example.invalid");
  writeFileSync(join(repo, "scripts/fw/example.test.mjs"),
    'import { test } from "node:test"; test("integration", () => {});');
  git("add", ".");
  git("commit", "-qm", "test: code push cancelled");
  writeFileSync(join(repo, "README.md"), "Prose");
  git("add", ".");
  git("commit", "-qm", "docs: follow up");
  git("clone", "--quiet", "--depth=1", "--no-local", repo, cwd);
  execFileSync("git", ["checkout", "--detach", "-q"], { cwd });
  const env = { ...process.env, GITHUB_EVENT_PATH: join(parent, "missing"), GITHUB_SHA: "$(exit 1)" };
  delete env.NODE_TEST_CONTEXT;
  if (process.platform !== "win32") {
    writeFileSync(join(parent, "git"), '#!/bin/sh\ncase " $* " in *" --no-lazy-fetch "*) exit 129;; esac\n' +
      'PATH=${PATH#*:} exec git "$@"\n', { mode: 0o700 });
    env.PATH = parent + ":" + env.PATH;
  }
  const run = name => spawnSync(process.execPath, [launcher, "ci", name], { cwd, env, encoding: "utf8" });
  const result = run("tooling");
  assert.equal(result.status, 0, result.stderr + result.stdout);
  assert.ok(result.stdout.includes("base " + git("rev-parse", "HEAD")));
  assert.match(result.stdout, /"passed": 1/);
  assert.equal(run("unknown").status, 1);
});
