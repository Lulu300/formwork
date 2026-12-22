import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const forbidUnsafe = ["fonts", "html-fonts", "html-writer", "math", "mermaid", "typst-engine", "typst-writer"];
const root = readFileSync("Cargo.toml", "utf8");

/** The entries of the TOML tables `name` and `name.*`, one `table key = value` per line, sorted. */
function lints(manifest, name) {
  let table;
  const entries = [];
  for (const line of manifest.split(/\r?\n/)) {
    const header = /^\s*\[+([^\]]+)\]/.exec(line)?.[1].trim();
    if (header !== undefined) {
      table = header === name || header.startsWith(name + ".") ? header.slice(name.length + 1) : undefined;
    } else if (table !== undefined && /^\s*[^#\s]/.test(line)) {
      entries.push((table + " " + line.replace(/\s+#.*$/, "").trim()).trim());
    }
  }
  return entries.sort();
}

/** What the member at `path` must hold: the workspace lints, or their copy with `unsafe_code` forbidden. */
function expected(path) {
  const strict = [...lints(root, "workspace.lints"), 'rust unsafe_code = "forbid"'].sort();
  return forbidUnsafe.some(name => path === "crates/" + name) ? strict : ["workspace = true"];
}

test("every crate has the workspace lints, and the copies of the crates that forbid unsafe code match", () => {
  const members = [.../^members = \[(.*)\]$/m.exec(root)[1].matchAll(/"([^"]+)"/g)].map(m => m[1]);
  assert.ok(lints(root, "workspace.lints").length > 1);
  for (const name of forbidUnsafe) assert.ok(members.includes("crates/" + name), name);
  for (const path of members) {
    assert.deepEqual(lints(readFileSync(path + "/Cargo.toml", "utf8"), "lints"), expected(path), path);
  }
});

test("a lint missing, added or changed in a copy is found", () => {
  const manifest = readFileSync("crates/math/Cargo.toml", "utf8");
  const change = (from, to) => {
    assert.ok(manifest.includes(from), from);
    assert.notDeepEqual(lints(manifest.replace(from, to), "lints"), expected("crates/math"));
  };
  change('todo = "warn"\n', "");
  change('todo = "warn"', 'todo = "allow"');
  change('unsafe_code = "forbid"\n', "");
  change("[lints.clippy]\n", '[lints.clippy]\nunwrap_used = "warn"\n');
});

const tracked = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" }).split("\0").filter(Boolean);

/** The lines that cite a work package, a fix, a study or a decision by number, as `path:line`. */
function taskNumbers(path, text) {
  const number = /\b(?:WP|FIX|STUDY)-\d|\bV\d[- ][DF]\d|[(,] ?D\d{1,2}[,)]/;
  return text.split("\n").flatMap((line, i) => number.test(line) ? [path + ":" + (i + 1)] : []);
}

test("a comment or a page states its purpose, not the task or decision it came from", () => {
  const written = /(?:\.(?:md|expect|rs|ts|svelte|js|mjs|css|typ|awk|sh|ps1|nsh|toml|ya?ml|html)|(?:^|\/)(?:fw|Dockerfile))$/;
  // Change logs tell the past.
  const logs = ["CHANGELOG.md", "crates/math/CHANGES.md"];
  const sample = ["// See WP-" + "12b.", "// TPL-07", "fn a() {} // FIX-" + "3", "Kept (" + "D18).", "As V4-" + "D3 says", "(STUDY-" + "7)", "(TPL-28, " + "D5)", "=SUM(D2:D9)"];
  assert.deepEqual(taskNumbers("a", sample.join("\n")), ["a:1", "a:3", "a:4", "a:5", "a:6", "a:7"]);
  const files = tracked.filter(path => written.test(path) && !logs.includes(path));
  assert.deepEqual(files.flatMap(path => taskNumbers(path, readFileSync(path, "utf8"))), []);
});

/** The source files that stay over the limit, each with its reason. */
const longFiles = {
  "crates/core/src/message.rs": "one catalog: every message with its texts, looked up by key",
  "crates/core/src/message/tests.rs": "one table: each message with its expected English text",
};

/** What is wrong with the length of the `files` (path to line count): over the limit, or allowed for nothing. */
function lengthProblems(files, allowed, limit = 1000) {
  const long = Object.keys(files).filter(path => files[path] > limit && !(path in allowed));
  const stale = Object.keys(allowed).filter(path => !(files[path] > limit));
  return [...long.map(path => path + " has " + files[path] + " lines: split it, or give a reason in longFiles"),
    ...stale.map(path => path + " is not over " + limit + " lines: remove it from longFiles")];
}

test("a source file has at most 1,000 lines, or a reason to have more", () => {
  const problems = lengthProblems({ "a.rs": 1001, "b.rs": 1000, "c.rs": 1001, "d.rs": 9 }, { "c.rs": "why", "d.rs": "why", "e.rs": "why" });
  assert.deepEqual(problems.map(text => text.split(" ")[0]), ["a.rs", "d.rs", "e.rs"]);
  const files = Object.fromEntries(tracked.filter(path => /\.(?:rs|ts|svelte|js|mjs)$/.test(path))
    .map(path => [path, readFileSync(path, "utf8").split("\n").length - 1]));
  assert.ok(Object.values(longFiles).every(reason => reason.trim()));
  assert.deepEqual(lengthProblems(files, longFiles), []);
});
