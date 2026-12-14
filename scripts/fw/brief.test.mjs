import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { context, loadBriefs, references } from "./brief.mjs";
import { checkOverlap } from "./scope.mjs";

const root = new URL("../../", import.meta.url);
const read = path => readFileSync(new URL(path, root), "utf8").replaceAll("\r\n", "\n");
const template = read("docs/work/WP-156.md");
const id = "WP-156";
const phaseText = packages => JSON.stringify({ phase: "4.13", schedule: "docs/work/PHASE-4.13.md", packages });
const phaseSource = (packages, files = {}) => path => path === "docs/work/phase.json"
  ? phaseText(packages) : (files[path] ?? read(path));
const current = loadBriefs(read);

// Parse the historical WP-156 template as the only listed package.
function parse(text) {
  return loadBriefs(phaseSource([id], { "docs/work/WP-156.md": text })).briefs.get(id);
}

const brief = parse(template);

test("the repository's phase file lists briefs that all resolve, including subsections and empty lists", () => {
  const phase = JSON.parse(read("docs/work/phase.json"));
  assert.equal(current.phase, phase.phase);
  assert.deepEqual(current.packages, phase.packages);
  assert.deepEqual([...current.briefs.keys()], phase.packages);
  for (const item of current.briefs.values()) {
    assert.equal(references(item, read).length, item.spec.length + item.pitfalls.length);
  }
  assert.match(references({ spec: ["§6.2"], pitfalls: [] }, read)[0], /front-matter\.md:\d+ ### 6\.2 /);
  assert.throws(() => references({ spec: ["§55"], pitfalls: [] }, read), /cannot uniquely resolve/);
  assert.throws(() => references({ spec: [], pitfalls: ["ENC-99"] }, read), /cannot uniquely resolve/);
});

test("only listed briefs are read and FIX, CHECK and suffixed IDs follow their branch prefix", () => {
  const swap = (newId, branch, dep = id) => template.replaceAll("WP-156", newId)
    .replace("wp/156-brief-checks", branch).replace('"dependsOn": []', '"dependsOn": ["' + dep + '"]');
  const files = {
    "docs/work/FIX-73.md": swap("FIX-73", "fix/73-synthetic"),
    "docs/work/FIX-412c.md": swap("FIX-412c", "fix/412c-synthetic", "FIX-73"),
    "docs/work/CHECK-167.md": swap("CHECK-167", "check/167-synthetic"),
    "docs/work/WP-159b.md": swap("WP-159b", "wp/159b-synthetic"),
  };
  const listed = [id, ...Object.keys(files).map(path => /([\w-]+)\.md$/.exec(path)[1])];
  const loaded = loadBriefs(path => {
    assert.doesNotMatch(path, /WP-155|WP-157/);
    return phaseSource(listed, files)(path);
  });
  assert.deepEqual([...loaded.briefs.keys()], listed);
  assert.deepEqual(loaded.briefs.get("FIX-412c").dependsOn, ["FIX-73"]);
  assert.deepEqual(references(loaded.briefs.get("CHECK-167"), read), references(loaded.briefs.get(id), read));
  for (const [path, text] of [
    ["FIX-73", swap("FIX-73", "wp/73-synthetic")], ["CHECK-167", swap("CHECK-167", "fix/167-synthetic")],
    ["WP-159b", swap("WP-159b", "wp/159-synthetic")], ["FIX-1", swap("FIX-1", "fix/1-synthetic")],
  ]) {
    assert.throws(() => loadBriefs(phaseSource([id, path], { ["docs/work/" + path + ".md"]: text })), path);
  }
});

test("a phase file that is missing, malformed, empty or repeating, or a listed ID without a brief, fails closed", () => {
  const bad = [
    [() => { throw new Error("absent"); }, /Missing or malformed/],
    [() => "{", /Missing or malformed/],
    [() => "[]", /Invalid/],
    [() => phaseText([]), /no packages/],
    [() => phaseText([id, id]), /repeats/],
    [() => phaseText(["WP-1566"]), /Invalid/],
    [() => phaseText(["WP-156/../x"]), /Invalid/],
    [() => phaseText(["WP-156", "WP-999"]), /no brief: WP-999/],
    [() => JSON.stringify({ phase: "4.13", schedule: "s", packages: [id], extra: 1 }), /Invalid/],
    [() => JSON.stringify({ phase: "four", schedule: "s", packages: [id] }), /Invalid/],
  ];
  for (const [phase, pattern] of bad) {
    assert.throws(() => loadBriefs(path => path === "docs/work/phase.json" ? phase() : read(path)), pattern);
  }
  assert.throws(() => loadBriefs(phaseSource([id, "WP-157"], { "docs/work/WP-157.md": "# nothing" })), /WP-157/);
});

test("context retains instructions and exact dated quotes once, with only requested sources", () => {
  const result = context(brief, references(brief, read));
  for (const line of template.split("\n").filter(line => line.startsWith("- 20"))) {
    assert.equal(result.split(line).length, 2);
  }
  assert.match(result, /Give an implementer/);
  assert.match(result, /## Acceptance/);
  assert.match(result, /Out of scope/);
  assert.match(result, /§5 docs\/spec\/README.md:\d+ ## 5\. Architecture/);
  assert.match(result, /§15 docs\/spec\/README.md:\d+ ## 15\. Quality/);
  assert.match(result, /docs\/pitfalls\/ENC.md:\d+ \| ENC-06 \|/);
  assert.doesNotMatch(result, /ENC-05|§14|```json/);
  assert.equal(result.split("scripts/fw.mjs").length, 2);
});

test("missing, malformed, repeated and misplaced headers fail closed", () => {
  for (const bad of [
    template.replace("```json", "```"),
    template.replace("Owns and dependencies", "Owns"),
    template + "\n```json\n{}\n```",
    template.replace('"id"', '"extra": [], "id"'),
    template.replace('"id"', '"owns": ["*"], "id"'),
    template.replace('"id": "WP-156"', '"id": "WP-156xyz"'),
    template.replace("wp/156-", "wp/157-"),
    template.replace("wp/156-", "wp/156-../"),
    template.replace('"spec"', '"oops"'),
    template.replace('"§5"', '"5"'),
    template.replace('"ENC-06"', '"../ENC-06"'),
    template.replace('"dependsOn": []', '"dependsOn": "WP-157"'),
    template.replace('[]', '["WP-155"]'),
    template.replace('[]', '["WP-156"]'),
    template.replace("2026-12-13", "undated"),
    template.replace('"branch"', '{'),
  ]) assert.throws(() => parse(bad));
  const cycle = { "docs/work/WP-156.md": template.replace("[]", '["WP-157"]'),
    "docs/work/WP-157.md": template.replaceAll("WP-156", "WP-157").replace("wp/157-brief-checks", "wp/157-b")
      .replace("wp/156-brief-checks", "wp/157-b").replace("[]", '["WP-156"]') };
  assert.throws(() => loadBriefs(phaseSource([id, "WP-157"], cycle)), /cycle/);
});

test("patterns are portable, relative and bounded by whole path components", () => {
  for (const pattern of [
    "", "a//b", "/", "/tmp/a", "C:/a", "a\\b", "a/../b", "./a", "a/", ".git/config",
    "Samples/a", "a/**", "a/***.js", "a**/b", "a?b", "a[1]", "a{b}", "a\0b",
  ]) {
    assert.throws(() => parse(template.replace('"fw"', JSON.stringify(pattern))), pattern);
  }
  const cargo = parse(template.replace('"fw"', '"crates/*/Cargo.toml"'));
  assert.ok(cargo.owns.includes("Cargo.lock"));
});

test("concurrent assignments account for wildcards, case aliases and future files", () => {
  const other = owns => ({ id: "WP-157", owns });
  const a = other(["src/**/use*.rs", "app/*/index.*"]);
  for (const path of ["src/user.rs", "SRC/a/b/*r.rs", "app/**/index.ts", "src/**/use*.rs"]) {
    assert.throws(() => checkOverlap(a, { id, owns: [path] }), /overlaps/);
  }
  checkOverlap(a, { id, owns: ["src/**/base.rs", "app/a/b/index.ts", "src/use.rs.bak"] });
});
