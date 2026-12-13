import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { context, loadBriefs, references } from "./brief.mjs";
import { checkOverlap } from "./scope.mjs";

const root = new URL("../../", import.meta.url);
const read = path => readFileSync(new URL(path, root), "utf8").replaceAll("\r\n", "\n");
const paths = readdirSync(new URL("docs/work/", root)).map(name => "docs/work/" + name);
const template = read("docs/work/WP-156.md");
const id = "WP-156";
const brief = loadBriefs(paths, read).get(id);

function parse(text) {
  return loadBriefs(["docs/work/WP-156.md"], () => text).get(id);
}

function checkHeaders(files, readHeader) {
  const expected = new Set();
  for (const path of files) {
    const match = /^docs\/work\/(WP-(\d+)[a-z]?)\.md$/.exec(path);
    if (match && Number(match[2]) >= 156 && Number(match[2]) <= 165) expected.add(match[1]);
  }
  const briefs = loadBriefs(files, path => {
    assert.doesNotMatch(path, /WP-155/);
    return readHeader(path);
  });
  assert.deepEqual(new Set(briefs.keys()), expected);
  for (const item of briefs.values()) {
    assert.equal(references(item, read).length, item.spec.length + item.pitfalls.length);
  }
  return briefs;
}

test("all discovered current headers resolve, including subsections and empty lists", () => {
  const briefs = checkHeaders(paths, read);
  assert.match(references(briefs.get("WP-163b"), read)[0], /front-matter\.md:\d+ ### 6\.2 /);
  assert.throws(() => references({ spec: ["§55"], pitfalls: [] }, read), /cannot uniquely resolve/);
  assert.throws(() => references({ spec: [], pitfalls: ["ENC-99"] }, read), /cannot uniquely resolve/);
});

test("an additional WP-159b can depend on an existing brief and resolve its references", () => {
  const path = "docs/work/WP-159b.md";
  const extra = template.replaceAll("WP-156", "WP-159b")
    .replace("wp/156-brief-checks", "wp/159b-synthetic")
    .replace('"dependsOn": []', '"dependsOn": ["WP-159"]');
  const extended = checkHeaders(new Set([...paths, path]), name => name === path ? extra : read(name));
  const added = extended.get("WP-159b");
  assert.deepEqual(added.dependsOn, ["WP-159"]);
  assert.deepEqual(references(added, read), references(brief, read));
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
  assert.throws(() => loadBriefs(paths, path => path.endsWith("WP-156.md")
    ? template.replace("[]", '["WP-160"]') : read(path)), /cycle/);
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
  const briefs = loadBriefs(paths, read);
  for (const [a, b] of [[157, 158], [157, 159], [158, 159]]) {
    checkOverlap(briefs.get("WP-" + a), briefs.get("WP-" + b));
  }
});
