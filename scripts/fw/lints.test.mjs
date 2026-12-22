import assert from "node:assert/strict";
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
