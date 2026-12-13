import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const cli = fileURLToPath(new URL("./quality.mjs", import.meta.url));

function repository(t) {
  const cwd = mkdtempSync(join(tmpdir(), "formwork-quality-"));
  t.after(() => rmSync(cwd, { force: true, recursive: true }));
  const git = (...args) => execFileSync("git", args, { cwd, encoding: "utf8" }).trim();
  git("init", "-q");
  git("config", "core.hooksPath", join(cwd, "no-hooks"));
  function write(path, text) {
    mkdirSync(dirname(join(cwd, path)), { recursive: true });
    writeFileSync(join(cwd, path), text);
  }
  function commit() {
    git("add", "-f", ".");
    git("-c", "user.name=Test", "-c", "user.email=test@example.invalid",
      "commit", "--no-gpg-sign", "-qm", "test: create synthetic sources");
    return git("rev-parse", "HEAD");
  }
  function compare(...args) {
    return JSON.parse(execFileSync(process.execPath, [cli, ...args], { cwd, encoding: "utf8" }));
  }
  return { cwd, write, commit, compare, git };
}

test("each advisory tracks shifts, new, worse, better and resolved findings by identity", t => {
  const { write, commit, compare } = repository(t);
  function snapshot(tip) {
    for (const [name, before, after] of [
      ["shift", 1, 1], ["fresh", 0, 1], ["worse", 1, 2], ["better", 2, 1], ["fixed", 1, 0],
    ]) {
      const score = tip ? after : before;
      const prefix = tip ? "\n\n" : "";
      const path = "crates/demo/src/" + name;
      const calls = Array.from({ length: 11 }, (_, i) => "    " + name + "(" + i + ");");
      const copy = prefix + ["fn pair_" + name + "() {", ...calls, "}"].join("\n");
      for (let i = 0; i < 3; i++) write(path + i + ".rs", i <= score ? copy : "");
      const reason = score === 1 ? ', reason = "platform"' : "";
      const attr = score ? "#[cfg_attr(windows,\n allow(dead_code" + reason + "))]\n" : "";
      write(path + ".rs", prefix + attr + "fn " + name + "() {\n" +
        "    if check() {}\n".repeat(9 + score) + "}\n");
      const symbol = name + "Value";
      write("app/src/lib/" + name + ".ts", prefix + "export const " + symbol + " = 1;\n" +
        (score === 1 ? "use(" + symbol + ");" : ""));
      write("app/src/lib/" + name + ".svelte", score ? "" : "<p>{" + symbol + "}</p>");
    }
    return commit();
  }
  const result = compare(snapshot(false), snapshot(true));
  assert.deepEqual(Object.keys(result.counts), ["duplicate", "branchTokens", "unusedExport", "deadCode"]);
  for (const [category, counts] of Object.entries(result.counts)) {
    assert.deepEqual(counts, { base: 4, tip: 4, added: 1, worsened: 1, unchanged: 1, improved: 1, resolved: 1 });
    const rows = result.findings.filter(f => f.category === category);
    const shifted = rows.find(f => f.change === "unchanged");
    const location = f => f.locations?.[0] ?? f;
    assert.match(location(shifted.before).path, /shift/);
    assert.equal(location(shifted.after).line, location(shifted.before).line + 2);
    assert.equal(rows.find(f => f.change === "added").before, null);
    assert.equal(rows.find(f => f.change === "resolved").after, null);
    const worse = rows.find(f => f.change === "worsened");
    assert.match(location(worse.after).path, /worse/);
    assert.ok(worse.after.value > worse.before.value);
    if (category === "duplicate") {
      assert.equal(worse.before.length, 13);
      assert.equal(worse.after.locations.length, 3);
    }
  }
});

test("suppression identity follows the item through stacked attributes and earlier insertions", t => {
  const { write, commit, compare } = repository(t);
  const justified = '#[allow(dead_code, reason = "future")]\n';
  function snapshot(alpha, beta) {
    write("crates/demo/src/types.rs", [
      alpha + "#[derive(Debug)]", "struct Alpha;",
      beta + "#[derive(Debug)]", "struct Beta;",
      "#[allow(dead_code)]", "#[cfg(test)]", '#[path = "helpers.rs"]', "mod common;",
      "#[allow(dead_code)]", "#[custom([nested])]", "struct Unknown;",
    ].join("\n"));
    return commit();
  }
  const first = snapshot(justified, "");
  const moved = snapshot("", justified);
  const inserted = snapshot("#[allow(dead_code)]\n", justified);
  function changes(base, tip) {
    const result = compare(base, tip);
    assert.deepEqual(result.tip.unavailable.map(f => f.reason), ["No recognized dead_code target"]);
    return result.findings.map(f => [(f.after ?? f.before).target, f.change]).sort();
  }
  assert.deepEqual(changes(first, moved), [
    ["mod common", "unchanged"], ["struct Alpha", "resolved"], ["struct Beta", "added"],
  ]);
  assert.deepEqual(changes(moved, inserted), [
    ["mod common", "unchanged"], ["struct Alpha", "added"], ["struct Beta", "unchanged"],
  ]);
});

test("only the dead_code clause's own reason improves a conditional suppression", t => {
  const { write, commit, compare } = repository(t);
  function snapshot(sibling, own) {
    const other = sibling ? ', reason = "unrelated"' : "";
    const reason = own ? ', reason = "platform"' : "";
    write("crates/demo/src/lib.rs", [
      "#[cfg_attr(unix, allow(dead_code" + reason + "), allow(unused_variables" + other + "))]",
      "fn alpha() {}",
      "#[cfg_attr(unix, allow(unused_variables" + other + "), expect(dead_code" + reason + "))]",
      "fn beta() {}",
    ].join("\n"));
    return commit();
  }
  const initial = snapshot(false, false);
  const sibling = snapshot(true, false);
  const both = snapshot(true, true);
  for (const [from, to, change, value] of [[initial, sibling, "unchanged", 2], [sibling, both, "improved", 1]]) {
    const rows = compare(from, to).findings;
    assert.deepEqual(rows.map(f => f.after.target), ["fn alpha", "fn beta"]);
    for (const row of rows) {
      assert.equal(row.change, change);
      assert.equal(row.before.value, 2);
      assert.equal(row.after.value, value);
    }
  }
});

test("registration, API boundaries, platforms, re-exports and Svelte use are conservative", t => {
  const { write, commit, compare } = repository(t);
  write("app/src-tauri/src/commands.rs", [
    "#![expect(dead_code)]",
    "#[tauri::command(async)]", "pub(crate) async fn greet() {}",
    "pub(crate) fn registered() {}", "tauri::generate_handler![registered];",
    "#[cfg(target_os = \"windows\")]", "pub(crate) fn native_only() {}",
    "pub fn public_api() {}", "pub use internal::api;",
    "// #[allow(dead_code)]", 'const TEXT: &str = "#[allow(dead_code)]";',
    "pub(crate) fn forgotten() {}",
  ].join("\n"));
  write("app/src-tauri/src/watch_windows.rs", "pub(crate) fn platform_only() {}");
  write("app/src/lib/values.ts", [
    "export const visible = 1;", "export const relayed = 2;", "export const Widget = create();",
    "export const alias = 1;", "export { alias as another };",
  ].join("\n"));
  write("app/src/lib/index.ts", 'export { relayed as other } from "./values";\nexport const publicEntry = 0;');
  write("app/src/routes/+page.svelte", [
    "<script>", "export let prop;", "function decide() {",
    '  const text = "if if if if if if if if if if";', "  // if && ||", "  if (ok) {}".repeat(10),
    "}", "</script>", "<Widget>{visible}</Widget>",
  ].join("\n"));
  const sha = commit();
  const { findings } = compare(sha, sha);
  assert.deepEqual(findings.map(f => f.after.name ?? f.after.target).sort(), ["decide", "forgotten", "module"]);
  assert.equal(findings.find(f => f.category === "branchTokens").after.value, 10);
});

test("only committed first-party sources are read and unsupported tooling is visible", t => {
  const { write, commit, compare, git } = repository(t);
  for (const path of [
    "samples/private.rs", "app/src/samples/private.ts", "crates/math/src/lib.rs",
    "crates/demo/vendor/lib.rs", "scripts/third-party/a.js", "app/src/generated/a.ts",
    "scripts/node_modules/x.js", "scripts/unknown.py", "app/src/gen.ts.generated.ts",
  ]) write(path, Buffer.from([255]));
  write("scripts/clean.sh", "echo clean");
  write("scripts/check.mjs", "export function review() {}");
  const sha = commit();
  write("scripts/check.mjs", "throw Error()");
  write("scripts/new.mjs", "export function unstaged() {}");
  const status = git("status", "--porcelain");
  const result = compare(sha, sha);
  assert.deepEqual(result.tip.files, { sh: 1, mjs: 1 });
  assert.deepEqual(result.tip.unavailable.map(f => f.path), ["scripts/unknown.py"]);
  assert.deepEqual(result.findings.map(f => f.before.name), ["review"]);
  assert.equal(git("status", "--porcelain"), status);
});

test("invalid arguments, missing Git, empty scope and corrupt source never return a report", t => {
  const { cwd, write, commit } = repository(t);
  write("notes.md", "nothing to measure");
  const empty = commit();
  write("scripts/run.js", "run();");
  const valid = commit();
  write("scripts/run.js", Buffer.from([255]));
  const invalid = commit();
  function reject(args, env = process.env) {
    const result = spawnSync(process.execPath, [cli, ...args], { cwd, encoding: "utf8", env });
    assert.equal(result.status, 1);
    assert.equal(result.stdout, "");
    assert.match(result.stderr, /comparison unavailable/);
  }
  reject([valid]);
  reject(["HEAD", valid]);
  reject([valid, "0".repeat(40)]);
  reject([valid, empty]);
  reject([invalid, valid]);
  reject([valid, valid], { ...process.env, PATH: cwd });
});
