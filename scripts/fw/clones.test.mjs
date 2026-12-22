import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { newClones } from "./clones.mjs";

const body = [
  "    let mut total = 0;", "    for item in items {", "        // Hidden items count for nothing.",
  "        total += item.width(scale, 2);", "    }", "    total",
];
const copy = name => ["fn " + name + "(items: &[Item]) -> usize {", ...body, "}"].join("\n") + "\n";
const other = "fn other() {}\n";
/** Whether the clone whose first place reads `fragment` is new. */
const isNew = (base, head, fragment = copy("first"), format = "rust") =>
  newClones([{ format, fragment }], base, head).length === 1;

test("a further copy is a new clone, whether the text was duplicated before or not", () => {
  const [one, two] = [copy("first"), copy("first") + other + copy("second")];
  assert.ok(isNew(one, two));
  assert.ok(isNew(other, two));
  assert.ok(isNew(two, two + copy("third")));
  assert.ok(!isNew(two, two));
  assert.ok(!isNew(two + copy("third"), two));
});

test("moving, indenting, reformatting, renaming or commenting the copies adds none", () => {
  const base = copy("first") + other + copy("second");
  const indented = "mod tests {\n" + copy("second").replace(/^(?=.)/gm, "    ") + "}\n";
  assert.ok(!isNew(base, indented + copy("first")));
  assert.ok(!isNew(indented + copy("first"), base));
  const wrapped = copy("second").replace("(scale, 2)", "(\n            scale,\n            2,\n        )");
  assert.ok(!isNew(base, copy("first") + wrapped));
  assert.ok(!isNew(base, base.replaceAll("total", "sum"), copy("first").replaceAll("total", "sum")));
  assert.ok(!isNew(base, base.replace("Hidden items", "They"), copy("first").replace("Hidden items", "They")));
});

test("the styles of Svelte components do not count", () => {
  const style = ".a {\n  color: red;\n  margin: 0;\n}\n";
  assert.ok(isNew(style, style + style, style));
  assert.ok(!isNew(style, style + style, style, "css"));
});

test("a shallow checkout and a missing base fail before the comparison", t => {
  const parent = mkdtempSync(join(tmpdir(), "formwork-clones-"));
  t.after(() => rmSync(parent, { recursive: true, force: true }));
  const git = (...args) => execFileSync("git", args, { cwd: parent });
  const run = dir => spawnSync(process.execPath, [join(import.meta.dirname, "clones.mjs")],
    { cwd: join(parent, dir), encoding: "utf8" });
  git("init", "-q", "-b", "main", "full");
  for (const message of ["first", "second"]) {
    git("-C", "full", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
      "commit", "--allow-empty", "--no-gpg-sign", "-qm", message);
  }
  git("clone", "--quiet", "--depth=1", "--no-local", "full", "shallow");
  for (const [dir, message] of [["full", /origin\/main/], ["shallow", /shallow checkout/]]) {
    const { status, stderr } = run(dir);
    assert.equal(status, 1);
    assert.match(stderr, message);
  }
});
