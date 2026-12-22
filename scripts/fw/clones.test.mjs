import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { hidesTooMuch, newClones } from "./clones.mjs";

const copy = name => [
  "fn " + name + "(items: &[Item]) -> usize {", "    let mut total = 0;", "    for item in items {",
  "        // Hidden items count for nothing.", "        total += item.width(scale, 2);", "    }",
  "    if total > LIMIT {", "        total = LIMIT;", "    }", "    total", "}",
].join("\n") + "\n";
const other = "fn other() {}\n";
const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim();

/** Write a tree, `null` for a removed file, and commit it. */
function commit(files) {
  for (const [name, text] of Object.entries(files)) {
    if (text === null) rmSync(name);
    else writeFileSync(name, text);
  }
  git("add", "-A");
  git("-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "--allow-empty", "--no-gpg-sign", "-qm", "test");
  return git("rev-parse", "HEAD");
}

/** The place of the function `name` in `path`, as jscpd reports it. */
function at(path, name) {
  const lines = readFileSync(path, "utf8").split("\n");
  const first = lines.findIndex(line => line.includes("fn " + name + "("));
  return { name: path, start: first + 1, end: lines.indexOf(lines[first].split("fn ")[0] + "}", first) + 1 };
}

/** Run in a new repository that holds `files`, whose commit is the base. */
function repository(t, files) {
  const cwd = process.cwd();
  const dir = mkdtempSync(join(tmpdir(), "formwork-clones-"));
  t.after(() => {
    process.chdir(cwd);
    rmSync(dir, { recursive: true, force: true });
  });
  process.chdir(dir);
  git("init", "-q", "-b", "main");
  const base = commit(files);
  return (firstFile, secondFile, format = "rust") => newClones([{ format, firstFile, secondFile }], base).length === 1;
}
const pair = { "a.rs": copy("first"), "b.rs": copy("second") + other };

test("a copy of single code, a further copy of an old clone and two added copies are new", t => {
  const isNew = repository(t, pair);
  assert.ok(!isNew(at("a.rs", "first"), at("b.rs", "second")));
  commit({ "c.rs": copy("third") });
  assert.ok(isNew(at("a.rs", "first"), at("c.rs", "third")));
  assert.ok(!isNew(at("a.rs", "first"), at("b.rs", "second")));
  const long = name => copy(name).replaceAll("LIMIT", "BOUND");
  commit({ "d.rs": long("fourth"), "e.rs": long("fifth") });
  assert.ok(isNew(at("d.rs", "fourth"), at("e.rs", "fifth")));
  assert.ok(!isNew(at("d.rs", "fourth"), at("e.rs", "fifth"), "css"));
});

test("a moved file and a test module moved out, reindented and reformatted, are not new", t => {
  const module = "mod tests {\n" + copy("second").replace(/^(?=.)/gm, "    ") + "}\n";
  const isNew = repository(t, { "a.rs": copy("first"), "b.rs": other + module });
  const wrapped = copy("second").replace("(scale, 2)", "(\n            scale,\n            2,\n        )");
  commit({ "b.rs": other + "mod tests;\n", "tests.rs": wrapped });
  assert.ok(!isNew(at("a.rs", "first"), at("tests.rs", "second")));
  commit({ "a.rs": null, "moved.rs": copy("first") });
  assert.ok(!isNew(at("moved.rs", "first"), at("tests.rs", "second")));
});

test("editing both places of an old clone in the same way is not a new clone", t => {
  const isNew = repository(t, pair);
  const edit = text => text.replace("    total\n", "    log(total);\n    total\n");
  commit({ "a.rs": edit(pair["a.rs"]), "b.rs": edit(pair["b.rs"]) });
  assert.ok(!isNew(at("a.rs", "first"), at("b.rs", "second")));
  const rename = text => text.replace(/\b(?:item|items|total|scale|LIMIT)\b/g, name => name + "_x");
  commit({ "a.rs": rename(pair["a.rs"]), "b.rs": rename(pair["b.rs"]) });
  assert.ok(!isNew(at("a.rs", "first"), at("b.rs", "second")));
});

test("a marker that hides code needs a reason and an end", () => {
  const [start, end] = ["// jscpd:" + "ignore-start", "// jscpd:" + "ignore-end"];
  assert.ok(!hidesTooMuch([start + ": two formats, one shape", "code", end].join("\n")));
  for (const lines of [[start, "code", end], ["/" + "* " + start.slice(3) + ": */", "code", end], [start + ":", "code", end], [start + ": a reason", "code"],
    [start + ": a reason", start + ": another", "code", end]]) assert.ok(hidesTooMuch(lines.join("\n")), lines[0]);
});

test("added code that resembles an old clone does not make that clone new", t => {
  const isNew = repository(t, pair);
  commit({ "c.rs": copy("third").replace(/\b(?:item|items|total|scale|LIMIT)\b/g, name => name + "_x") });
  assert.ok(!isNew(at("a.rs", "first"), at("b.rs", "second")));
});

test("a shallow checkout and a missing base fail before the comparison", t => {
  repository(t, pair);
  commit({ "c.rs": other });
  git("clone", "--quiet", "--depth=1", "--no-local", ".", "shallow");
  for (const [cwd, message] of [[".", /origin\/main/], ["shallow", /shallow checkout/]]) {
    const { status, stderr } = spawnSync(process.execPath, [join(import.meta.dirname, "clones.mjs")], { cwd, encoding: "utf8" });
    assert.equal(status, 1);
    assert.match(stderr, message);
  }
});
