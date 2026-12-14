import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import {
  chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync,
  symlinkSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { trackedPaths } from "./scope.mjs";

const cli = fileURLToPath(new URL("../fw.mjs", import.meta.url));
const file = "docs/work/WP-156.md";
const branch = "wp/156-scope";
const owned = ["src/**/*.js", "top/*", "a café.js", "crates/*/Cargo.toml"];
const quote = '- 2026-12-13: "Do $(touch unexpected) once"';

function markdown(id, branch, owns) {
  const header = { id, branch, owns, dependsOn: [], spec: [], pitfalls: [] };
  return [
    "# " + id + " — Test", "Synthetic goal", "## Owns and dependencies", "```json",
    JSON.stringify(header), "```", "## User decisions", quote, "## Acceptance",
    "Check the paths.", "Out of scope — Everything else.",
  ].join("\n");
}

function phaseFile(packages) {
  return JSON.stringify({ phase: "4.13", schedule: "docs/work/PHASE-4.13.md", packages });
}

function repository(t) {
  const parent = mkdtempSync(join(tmpdir(), "formwork-scope-"));
  t.after(() => rmSync(parent, { recursive: true, force: true }));
  const cwd = join(parent, "repo");
  mkdirSync(cwd);
  const path = name => join(cwd, name);
  function write(name, value = "synthetic\n") {
    mkdirSync(dirname(path(name)), { recursive: true });
    writeFileSync(path(name), value);
  }
  const git = (...args) => execFileSync("git", args, { cwd, encoding: "utf8" }).trim();
  const head = () => git("rev-parse", "HEAD");
  const commit = () => git("commit", "-qm", "test: update synthetic fixture");
  git("init", "-q", "-b", branch);
  git("config", "user.name", "Test");
  git("config", "user.email", "test@example.invalid");
  git("config", "commit.gpgSign", "false");
  git("config", "core.hooksPath", path("no-hooks"));
  write(".gitignore", "samples/\n");
  write(file, markdown("WP-156", branch, owned));
  write("docs/work/WP-157.md", markdown("WP-157", "wp/157-other", ["src/*/future.js"]));
  write("docs/work/WP-155.md", "Legacy brief");
  write("docs/work/phase.json", phaseFile(["WP-156", "WP-157"]));
  write("outside");
  write("src/a.js");
  git("add", ".");
  commit();
  const base = head();

  function run(command = "check", sha = base, id = "WP-156") {
    return spawnSync(process.execPath, [cli, command, id, "--base", sha], { cwd, encoding: "utf8" });
  }
  function ok(...args) {
    const result = run(...args);
    assert.equal(result.status, 0, result.stderr);
    return result.stdout;
  }
  function fail(pattern, ...args) {
    const result = run(...args);
    assert.equal(result.status, 1, result.stdout);
    assert.match(result.stderr, pattern);
    return result.stderr;
  }
  return { path, git, head, write, commit, ok, fail, base };
}

test("all four layers accept owned changes, Unicode, spaces, zero or many directories and Cargo.lock", t => {
  const { write, git, commit, ok, fail } = repository(t);
  write("a café.js");
  git("add", ".");
  commit();
  write("src/nested/more/b.js");
  git("add", ".");
  write("src/a.js", "updated");
  write("Cargo.lock");
  write("top/new file");
  assert.match(ok(), /5 changed paths/);
  write("top/another/file");
  write("src/a.js.bak");
  const error = fail(/top\/another\/file/);
  assert.match(error, /src\/a\.js\.bak/);
});

test("staged deletion, unstaged change, untracked source and mode-only changes are visible", t => {
  const { write, git, fail } = repository(t);
  git("rm", "outside");
  fail(/index.*outside/);
  git("restore", "--staged", "--worktree", "outside");
  write("outside", "worktree");
  fail(/working tree.*outside/);
  git("restore", "outside");
  git("update-index", "--chmod=+x", "outside");
  fail(/index.*outside/);
  git("restore", "--staged", "outside");
  write("untracked source.js");
  fail(/untracked.*untracked source/);
});

test("renames check both names in the index and history", t => {
  const { git, fail, commit } = repository(t);
  git("mv", "src/a.js", "not owned");
  git("mv", "outside", "src/new.js");
  let error = fail(/index.*not owned/);
  assert.match(error, /index.*outside/);
  commit();
  error = fail(/history.*outside/);
  assert.match(error, /history.*not owned/);
});

test("case-only moves within a wildcard are aliases even on a folding filesystem", t => {
  const { git, fail, path } = repository(t);
  renameSync(path("src/a.js"), path("src/A.js"));
  fail(/alias/);
  renameSync(path("src/A.js"), path("src/a.js"));
  git("mv", "src/a.js", "src/temp.js");
  git("mv", "src/temp.js", "src/A.js");
  fail(/alias/);
});

test("unstaged case-only moves of tracked ignored files and parents cannot disappear", t => {
  const { git, path, head, write, commit, ok, fail } = repository(t);
  const parent = "cafe\u0301";
  write(".gitignore", "samples/\n*.ignored\n");
  write("outside.ignored");
  write(parent + "/inside.ignored");
  git("add", "-f", ".gitignore", "outside.ignored", parent + "/inside.ignored");
  commit();
  const base = head();
  ok("check", base);
  for (const [from, to] of [["outside.ignored", "OUTSIDE.ignored"], [parent, "Cafe\u0301"]]) {
    renameSync(path(from), path(to));
    const folding = existsSync(path(from));
    if (folding) {
      assert.equal(git("diff", "--name-only"), "");
      assert.equal(git("-c", "core.ignorecase=false", "ls-files", "--others", "--exclude-standard"), "");
      t.diagnostic("Git reported no change for " + from + " -> " + to);
    }
    fail(folding ? /alias/ : /Outside/, "check", base);
    renameSync(path(to), path(from));
  }
});

test("a hidden index entry cannot suppress the working copy check", t => {
  const { git, write, fail } = repository(t);
  git("update-index", "--assume-unchanged", "outside");
  write("outside", "changed");
  fail(/hidden index/);
});

test("Git names with newlines stay one record", { skip: process.platform === "win32" }, t => {
  const { write, git, commit, fail } = repository(t);
  write("outside\nsrc/a.js");
  git("add", ".");
  commit();
  fail(/history.*outside\\nsrc\/a\.js/);
});

test("a later revert cannot mask an unauthorized commit", t => {
  const { git, write, commit, fail } = repository(t);
  write("outside", "edit");
  git("add", ".");
  commit();
  git("revert", "--no-edit", "HEAD");
  fail(/history.*outside/);
});

test("FIX and CHECK briefs with a letter suffix use their own branch prefix", t => {
  const { write, git, commit, head, ok, fail } = repository(t);
  const extra = [["FIX-73", "fix/73-guard"], ["CHECK-167", "check/167-baseline"], ["WP-159b", "wp/159b-extra"],
    ["FIX-412c", "fix/412c-late"]];
  for (const [id, name] of extra) write("docs/work/" + id + ".md", markdown(id, name, ["src/**/*.js"]));
  write("docs/work/phase.json", phaseFile(["WP-156", "WP-157", ...extra.map(([id]) => id)]));
  git("add", ".");
  commit();
  const base = head();
  for (const [id, name] of extra) {
    git("branch", "-m", name);
    ok("check", base, id);
    assert.match(ok("context", base, id), new RegExp("Branch " + name));
  }
  // Another kind's prefix or the wrong number cannot pass.
  write("docs/work/FIX-74.md", markdown("FIX-74", "wp/74-wrong", ["src/**/*.js"]));
  write("docs/work/phase.json", phaseFile(["WP-156", "FIX-74"]));
  git("add", ".");
  commit();
  fail(/invalid id, branch/, "check", head(), "FIX-74");
});

test("only packages listed in the phase file at the base are known", t => {
  const { write, git, commit, head, ok, fail, base } = repository(t);
  write("docs/work/FIX-73.md", markdown("FIX-73", "fix/73-late", ["src/**/*.js"]));
  write("docs/work/phase.json", phaseFile(["WP-156", "WP-157", "FIX-73"]));
  git("add", ".");
  commit();
  fail(/Unknown current package: FIX-73/, "context", base, "FIX-73");
  fail(/Unknown current package: WP-199/, "context", head(), "WP-199");
  git("reset", "-q", "--hard", base);
  ok("context", base);
});

test("a missing, malformed, empty or repeating phase file and an absent brief fail closed", t => {
  const { write, git, commit, head, fail } = repository(t);
  const bases = [];
  for (const text of [
    "{", phaseFile(["WP-156", "WP-157", "WP-156"]), phaseFile([]), phaseFile(["WP-156", "WP-157", "WP-200"]),
    phaseFile(["WP-156", "WP-157", "wp-9"]), phaseFile(["WP-156", "WP-157", "../WP-157"]),
    JSON.stringify({ phase: "4.13", packages: ["WP-156"] }),
    JSON.stringify({ phase: "x/y", schedule: "s", packages: ["WP-156"] }),
    JSON.stringify({ phase: "4.13", schedule: "s", packages: ["WP-156"], extra: 1 }),
  ]) {
    write("docs/work/phase.json", text);
    git("add", ".");
    commit();
    bases.push(head());
  }
  git("rm", "-q", "docs/work/phase.json");
  commit();
  bases.push(head());
  const expected = [/malformed/, /repeats/, /no packages/, /no brief: WP-200/, /Invalid/, /Invalid/, /Invalid/,
    /Invalid/, /Invalid/, /Missing or malformed/];
  bases.forEach((sha, i) => fail(expected[i], "context", sha));
  write("docs/work/phase.json", phaseFile(["WP-156", "WP-157"]));
  write("docs/work/WP-157.md", "# not a brief");
  git("add", ".");
  commit();
  fail(/WP-157: expected one JSON header/, "context", head());
});

test("base, branch, package and concurrent worktree must match", t => {
  const { fail, git, base, path } = repository(t);
  fail(/full base/, "check", "HEAD");
  fail(/full base/, "check", base.slice(0, 10));
  fail(/Unknown current package/, "context", base, "WP-155");
  git("branch", "-m", "wrong");
  fail(/assigned worktree/);
  git("branch", "-m", branch);
  git("worktree", "add", "-qb", "wp/157-other", path("../other"));
  fail(/overlaps WP-157/);
});

test("an edited and committed brief cannot grant access or change the approved quote", t => {
  const { write, git, commit, ok, fail, path } = repository(t);
  write(file, markdown("WP-156", branch, ["outside", file]).replace(quote, '- 2026-12-13: "Changed"'));
  write("outside", "edit");
  for (const stage of [() => {}, () => git("add", "."), commit]) {
    stage();
    const result = ok("context");
    assert.equal(result.split(quote).length, 2);
    assert.doesNotMatch(result, /Changed/);
    const error = fail(/outside/);
    assert.ok(error.includes(file));
    assert.ok(!existsSync(path("unexpected")));
  }
});

test("a symlink cannot authorize a target outside the worktree", { skip: process.platform === "win32" }, t => {
  const { path, git, write, fail, commit } = repository(t);
  write("../target", "unchanged");
  symlinkSync(path("../target"), path("src/link.js"));
  fail(/Symlink/);
  git("add", ".");
  commit();
  git("rm", "src/link.js");
  commit();
  fail(/Symlink.*history/);
  assert.equal(readFileSync(path("../target"), "utf8"), "unchanged");
});

test("tracked spelling checks stop at symlinked parents outside the assignment", t => {
  const { path, fail } = repository(t);
  renameSync(path("docs"), path("../docs"));
  symlinkSync(path("../docs"), path("docs"), "junction");
  fail(/Symlink.*docs/);
});

test("an ancestor link is rejected even when Git only sees a missing file", t => {
  const { path, fail } = repository(t);
  renameSync(path("src"), path("../elsewhere"));
  symlinkSync(path("../elsewhere"), path("src"), "junction");
  fail(/Symlink/);
});

test("ignored samples stay local, forced additions and removed history are rejected by name", t => {
  const { write, path, git, commit, ok, fail } = repository(t);
  write("samples/private");
  ok();
  git("add", "-f", "samples/private");
  chmodSync(path("samples/private"), 0o000);
  const error = fail(/Private samples path/);
  assert.doesNotMatch(error, /samples\/private/);
  chmodSync(path("samples/private"), 0o600);
  commit();
  git("rm", "samples/private");
  commit();
  fail(/Private samples path/);
});

test("a private index entry needs no readable blob", t => {
  const { git, fail, base } = repository(t);
  const missing = "1".repeat(base.length);
  git("update-index", "--add", "--cacheinfo", "100644," + missing + ",samples/missing");
  fail(/Private samples path/);
});

test("strict lint inventory rejects absent and linked inputs while scope still permits owned deletions", t => {
  const { path, git, ok, write } = repository(t);
  const cwd = process.cwd();
  process.chdir(path("."));
  try {
    const inputs = () => trackedPaths({ regular: true });
    assert.ok(inputs().includes("src/a.js"));
    rmSync(path("src/a.js"));
    assert.throws(inputs, /Missing or linked/);
    assert.match(ok(), /1 changed path/);
    const oid = git("rev-parse", "HEAD:src/a.js");
    git("update-index", "--cacheinfo", "120000," + oid + ",src/a.js");
    assert.throws(inputs, /Non-regular lint input in index/);
    git("update-index", "--cacheinfo", "100644," + oid + ",src/a.js");
    write("src/a.js");
    write("Src/other.js");
    git("update-index", "--add", "--cacheinfo", "100644," + oid + ",Src/other.js");
    assert.throws(inputs, /alias/);
  } finally {
    process.chdir(cwd);
  }
});

test("repeated clean checks leave HEAD, index bytes and tracked files untouched", t => {
  const { git, head, path, ok } = repository(t);
  const tracked = git("ls-files", "-z").split("\0").filter(Boolean);
  const snapshot = () => [head(), ...[".git/index", ...tracked].map(p => readFileSync(path(p)))];
  const before = snapshot();
  assert.match(ok(), /0 changed paths/);
  ok();
  assert.deepEqual(snapshot(), before);
});
