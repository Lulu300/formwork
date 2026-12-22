import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { requireHistory } from "./tracked-paths.mjs";

// Usage: `clones.mjs` compares the committed tree with the commit where it left origin/main.
const jscpd = join(import.meta.dirname, "node_modules/jscpd/run-jscpd.js");
const formats = "rust,typescript,javascript,svelte,bash,powershell";
const source = /\.(?:rs|[jt]s|mjs|svelte|sh|ps1)$/;

function git(args, input) {
  return execFileSync("git", args, { input, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
}

/** Keep what a move leaves unchanged: neither names, comments nor the layout that a formatter decides. */
function shape(text) {
  return text.replace(/\/\/.*/g, "").replace(/\w+/g, "_").replace(/[\s,{}]/g, "");
}

function occurrences(text, part) {
  let count = 0;
  for (let at = text.indexOf(part); at >= 0; at = text.indexOf(part, at + 1)) count++;
  return count;
}

/**
 * Keep the clones of a jscpd report whose shape occurs more often in the source text `head` than in `base`.
 * Moving, renaming or reformatting a copy adds none. jscpd's own baseline compares the exact text of the
 * match, so it also fails when the code around an old clone, a name in it or its line breaks change.
 */
export function newClones(clones, base, head) {
  const [before, after] = [shape(base), shape(head)];
  return clones.filter(({ format, fragment }) => {
    // Svelte scopes the styles of each component, which repeats a shared look by design.
    if (format === "css") return false;
    // The first and last lines may hold code from outside the clone.
    const part = shape(fragment.split("\n").slice(1, -1).join("\n"));
    return occurrences(after, part) > occurrences(before, part);
  });
}

/** The text of every source file of a commit. The headers of `cat-file` keep the files apart. */
function sources(commit) {
  const paths = git(["ls-tree", "-rz", "--name-only", commit]).split("\0").filter(path => source.test(path));
  return git(["cat-file", "--batch"], paths.map(path => commit + ":" + path + "\n").join(""));
}

/** The clones that jscpd finds in the current folder, outside ignored files. */
function findClones() {
  const dir = mkdtempSync(join(tmpdir(), "formwork-clones-"));
  try {
    execFileSync(process.execPath, [jscpd, "--min-tokens", "70", "--min-lines", "8", "--format", formats,
      "--fail-on-empty", "--silent", "--reporters", "json", "--output", dir, "."], { stdio: ["ignore", "ignore", "inherit"] });
    return JSON.parse(readFileSync(join(dir, "jscpd-report.json"), "utf8")).duplicates;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  requireHistory();
  const base = git(["merge-base", "origin/main", "HEAD"]).trim();
  const clones = findClones();
  const added = newClones(clones, sources(base), sources("HEAD"));
  const place = ({ name, start, end }) => name + ":" + start + "-" + end;
  for (const { firstFile, secondFile } of added) console.log("New clone: " + place(firstFile) + " and " + place(secondFile));
  console.log(added.length + " new of " + clones.length + " clones since " + base);
  if (added.length) process.exitCode = 1;
}
