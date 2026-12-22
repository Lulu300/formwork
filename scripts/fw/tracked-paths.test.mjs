import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, renameSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { trackedPaths } from "./tracked-paths.mjs";

const parent = "cafe\u0301";

/** Enter a synthetic repository until the test ends. */
function repository(t) {
  const cwd = process.cwd();
  const dir = mkdtempSync(join(tmpdir(), "formwork-paths-"));
  process.chdir(dir);
  t.after(() => {
    process.chdir(cwd);
    rmSync(dir, { recursive: true, force: true });
  });
  const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim();
  function write(path) {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, "synthetic\n");
  }
  git("init", "-q");
  writeFileSync(".gitignore", "samples/\n*.ignored\n");
  for (const path of ["src/a.js", "outside.ignored", parent + "/inside.ignored"]) write(path);
  git("add", "-f", ".gitignore", "src", "outside.ignored", parent);
  return { git, write };
}

test("ordinary, ignored and decomposed names are listed, and local samples stay out", t => {
  const { write } = repository(t);
  write("samples/private");
  const paths = trackedPaths();
  assert.equal(paths.length, 4);
  assert.ok(paths.includes("src/a.js"));
});

test("a private path is rejected without naming it or reading its blob", t => {
  const { git } = repository(t);
  git("update-index", "--add", "--cacheinfo", "100644," + "1".repeat(40) + ",Samples/missing");
  assert.throws(trackedPaths, { message: "Private samples path detected" });
});

test("case-only moves of files and parents are found even when Git reports no change", t => {
  repository(t);
  for (const [from, to] of [["src/a.js", "src/A.js"], ["outside.ignored", "OUTSIDE.ignored"],
    [parent, "Cafe\u0301"]]) {
    renameSync(from, to);
    // The old name still opens on a case-insensitive disk and is missing elsewhere.
    assert.throws(trackedPaths, /Case alias|Missing or linked/);
    renameSync(to, from);
  }
  trackedPaths();
});

test("two index entries that differ only by case are aliases", t => {
  const { git, write } = repository(t);
  write("Src/other.js");
  git("update-index", "--add", "--cacheinfo", "100644," + git("rev-parse", ":src/a.js") + ",Src/other.js");
  assert.throws(trackedPaths, /alias/);
});

test("absent files, links and hidden index entries are rejected", { skip: process.platform === "win32" }, t => {
  const { git, write } = repository(t);
  rmSync("src/a.js");
  assert.throws(trackedPaths, /Missing or linked/);
  symlinkSync("../outside.ignored", "src/a.js");
  assert.throws(trackedPaths, /Missing or linked/);
  git("add", "src/a.js");
  assert.throws(trackedPaths, /Non-regular/);
  rmSync("src/a.js");
  write("src/a.js");
  git("add", "src/a.js");
  renameSync("src", "samples");
  symlinkSync("samples", "src");
  assert.throws(trackedPaths, /Missing or linked/);
  rmSync("src");
  renameSync("samples", "src");
  git("update-index", "--assume-unchanged", "src/a.js");
  assert.throws(trackedPaths, /hidden index/);
});
