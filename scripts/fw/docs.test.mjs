import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path/posix";
import { test } from "node:test";

const tracked = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" }).split("\0").filter(Boolean);

/** The targets of a page's links. Code is not a link. */
function links(text) {
  const prose = text.replace(/^( *)(```|~~~)[\s\S]*?^\1\2.*$/gm, "").replace(/`[^`\n]*`/g, "");
  return [...prose.matchAll(/\]\(\s*<?([^)>\s]+)|^ *\[(?!\^)[^\]]+\]: *<?([^>\s]+)/gm)].map(m => m[1] ?? m[2]);
}

/** Links to a path that is neither a tracked file nor a folder of one. */
function brokenLinks(files, path, text) {
  return links(text).filter(target => {
    if (/^(?:[a-z][a-z\d+.-]*:|\/\/|#)/i.test(target)) return false;
    const file = join(dirname(path), decodeURIComponent(target.split("#")[0])).replace(/\/$/, "");
    return file !== "." && !files.some(name => name === file || name.startsWith(file + "/"));
  });
}

/** The anchors of a page's headings, as Forgejo and GitHub make them. A repeated one gets a number. */
function anchors(text) {
  const seen = new Map();
  return [...text.replace(/^(```|~~~)[\s\S]*?^\1.*$/gm, "").matchAll(/^#+ (.+)$/gm)].map(([, title]) => {
    const anchor = title.toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, "").replaceAll(" ", "-");
    const count = seen.get(anchor) ?? 0;
    seen.set(anchor, count + 1);
    return count ? anchor + "-" + count : anchor;
  });
}

// Fixtures are converter inputs, with broken links on purpose.
const pages = tracked.filter(path => path.endsWith(".md") &&
  (!path.startsWith("tests/fixtures/") || path.endsWith("/README.md")));
// A brief names one page per topic.
const topics = tracked.filter(path => /^docs\/(?:spec|release|pitfalls)\/.+\.md$/.test(path));
const indexes = { "docs/spec/README.md": "docs/spec/", "docs/RELEASE.md": "docs/release/",
  "docs/pitfalls/README.md": "docs/pitfalls/" };

test("the pages every agent reads stay short", () => {
  const limits = { "AGENTS.md": 2000, "docs/checks.md": 4000, "docs/ci.md": 6000 };
  for (const path of topics) limits[path] = 12000;
  for (const path of Object.keys(indexes)) limits[path] = 5000;
  const roles = ["implementer", "verifier", "coordinator"].map(role => "docs/agents/" + role + ".md");
  for (const path of [...roles, ...tracked.filter(path => path.startsWith("docs/agents/"))]) limits[path] = 2000;
  for (const [path, limit] of Object.entries(limits)) {
    const { size } = statSync(path);
    assert.ok(size <= limit, path + " has " + size + " bytes, over its limit of " + limit);
  }
});

test("broken links are found in prose, and code, anchors and web addresses are left alone", () => {
  const files = ["README.md", "docs/a.md", "docs/sub/b c.md"];
  const text = "[a](a.md#part) [b](<sub/b%20c.md>) [folder](sub/) [root](../) [web](https://example.org/x.md) [here](#x)\n" +
    "`[code](no.md)`\n```md\n[code](no.md)\n```\n[gone](gone.md) ![image](../no.png)\n\n[ref]: missing.md\n[^1]: Footnote\n";
  assert.deepEqual(brokenLinks(files, "docs/a.md", text), ["gone.md", "../no.png", "missing.md"]);
});

test("tracked Markdown files have no broken relative link", () => {
  const broken = pages.flatMap(path => brokenLinks(tracked, path, readFileSync(path, "utf8")).map(link => path + ": " + link));
  assert.deepEqual(broken, []);
});

test("each index lists its pages, and links between pages reach a heading", () => {
  const read = path => readFileSync(path, "utf8");
  for (const [index, folder] of Object.entries(indexes)) {
    const missing = tracked.filter(path => path.startsWith(folder) && path !== index &&
      !read(index).includes("](" + path.slice(dirname(index).length + 1) + ")"));
    assert.deepEqual(missing, [], index);
  }
  const lost = pages.flatMap(path =>
    links(read(path)).filter(link => /^[^:]*#/.test(link)).filter(link => {
      const [file, anchor] = decodeURIComponent(link).split("#");
      return !anchors(read(file ? join(dirname(path), file) : path)).includes(anchor);
    }).map(link => path + ": " + link));
  assert.deepEqual(lost, []);
});

// AGENTS.md and the pitfall index tell where an ID is: on the last page of its category named after an ID up to it.
test("each pitfall ID is once, on the page its number leads to, and the index gives the numbers of a split category", () => {
  const names = tracked.filter(path => /^docs\/pitfalls\/(?!README).+\.md$/.test(path)).map(path => path.slice(14, -3)).sort();
  const index = readFileSync("docs/pitfalls/README.md", "utf8");
  const seen = new Set();
  for (const name of names) {
    const ids = [...readFileSync("docs/pitfalls/" + name + ".md", "utf8").matchAll(/^\| ([A-Z]{3}-\d+[a-z]?) /gm)].map(m => m[1]);
    assert.ok(ids.length, name + " holds no ID");
    for (const id of ids) {
      assert.equal(names.findLast(page => page.slice(0, 3) === id.slice(0, 3) && page <= id), name, id);
      assert.ok(!seen.has(id), id + " has two rows");
      seen.add(id);
    }
    if (names.filter(page => page.startsWith(name.slice(0, 3))).length > 1) {
      const [first, last] = [ids[0], ids.at(-1)].map(id => id.slice(4));
      assert.ok(index.includes("](" + name + ".md) (" + first + " to " + last + ")"), name + ": " + first + " to " + last);
    }
  }
});
