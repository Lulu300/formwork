import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path/posix";
import { test } from "node:test";

const tracked = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" }).split("\0").filter(Boolean);

/** Links to a path that is neither a tracked file nor a folder of one. Code is not a link. */
function brokenLinks(files, path, text) {
  const prose = text.replace(/^( *)(```|~~~)[\s\S]*?^\1\2.*$/gm, "").replace(/`[^`\n]*`/g, "");
  const targets = [...prose.matchAll(/\]\(\s*<?([^)>\s]+)|^ *\[(?!\^)[^\]]+\]: *<?([^>\s]+)/gm)].map(m => m[1] ?? m[2]);
  return targets.filter(target => {
    if (/^(?:[a-z][a-z\d+.-]*:|\/\/|#)/i.test(target)) return false;
    const file = join(dirname(path), decodeURIComponent(target.split("#")[0])).replace(/\/$/, "");
    return file !== "." && !files.some(name => name === file || name.startsWith(file + "/"));
  });
}

test("the pages every agent reads stay short", () => {
  const limits = { "AGENTS.md": 2000, "docs/checks.md": 4000 };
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

// Fixtures are converter inputs, with broken links on purpose.
test("tracked Markdown files have no broken relative link", () => {
  const pages = tracked.filter(path => path.endsWith(".md") &&
    (!path.startsWith("tests/fixtures/") || path.endsWith("/README.md")));
  const broken = pages.flatMap(path => brokenLinks(tracked, path, readFileSync(path, "utf8")).map(link => path + ": " + link));
  assert.deepEqual(broken, []);
});
