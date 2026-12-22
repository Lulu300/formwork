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

/** Keep what a formatter and a renaming leave unchanged: no line comment, name, line break, indentation, comma or brace. */
function bare(text) {
  return text.replace(/(^|\s)(?:\/\/|#\s).*/gm, "").replace(/\w+/g, "_").replace(/[\s,{}]/g, "");
}

function occurrences(text, part) {
  let count = 0;
  for (let at = text.indexOf(part); at >= 0; at = text.indexOf(part, at + 1)) count++;
  return count;
}

/** Whether HEAD added most of these lines since `base`, apart from their indentation. */
function mostlyAdded(base, path, start, end) {
  // `blame` follows a renamed file and starts the lines that `base` already had with "^".
  const lines = git(["blame", "-s", "-w", "-L", start + "," + end, base + "..HEAD", "--", path]).trimEnd().split("\n");
  return lines.filter(line => !line.startsWith("^")).length * 2 > lines.length;
}

/**
 * Keep the clones of a jscpd report that the commits since `base` made: one of the two places is mostly added
 * lines, and its text occurs more often than before, so that it did not just move. jscpd's own baseline also
 * fails when an old clone, or the code around it, is edited.
 */
export function newClones(clones, base) {
  const [before, after] = [bare(sources(base)), bare(sources("HEAD"))];
  const isNew = ({ name, start, end }) => {
    // The first and last lines may hold code from outside the clone.
    const text = bare(readFileSync(name, "utf8").split("\n").slice(start, end - 1).join("\n"));
    return occurrences(after, text) > occurrences(before, text) && mostlyAdded(base, name, start + 1, end - 1);
  };
  // Svelte scopes the styles of each component, which repeats a shared look by design.
  return clones.filter(({ format, firstFile, secondFile }) => format !== "css" && [firstFile, secondFile].some(isNew));
}

// In two parts, or jscpd would skip the rest of this file.
const ignore = "jscpd:" + "ignore-";
const openMarker = new RegExp(ignore + "start(?!: *[^\\s`\"'](?:(?!" + ignore + "start)[^])*?" + ignore + "end)");

/** Whether a marker that hides code from jscpd has no reason, or no end: it would hide the rest of the file. */
export function hidesTooMuch(text) {
  return openMarker.test(text);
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
  const hidden = git(["ls-files", "-z"]).split("\0")
    .filter(path => source.test(path) && hidesTooMuch(readFileSync(path, "utf8")));
  for (const path of hidden) console.log(path + ": write `" + ignore + "start: <reason>` and close it with `" + ignore + "end`");
  const clones = findClones();
  const added = newClones(clones, base);
  const place = ({ name, start, end }) => name + ":" + start + "-" + end;
  for (const { firstFile, secondFile } of added) console.log("New clone: " + place(firstFile) + " and " + place(secondFile));
  console.log(added.length + " new of " + clones.length + " clones since " + base);
  if (added.length) {
    console.log("Share the code, or put a justified copy between `" + ignore + "start: <reason>` and `" + ignore + "end` comments.");
  }
  if (added.length || hidden.length) process.exitCode = 1;
}
