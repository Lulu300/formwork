import { execFileSync } from "node:child_process";
import { lstatSync, readdirSync } from "node:fs";

// A malformed UTF-8 name must never be confused with a literal replacement character.
const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

function git(args, input) {
  return decoder.decode(execFileSync("git", args, { input, maxBuffer: 32 * 1024 * 1024 }));
}

function alias(path) {
  return path.normalize("NFC").toLowerCase();
}

function checkPrivate(path) {
  if (alias(path).split("/").includes("samples")) throw new Error("Private samples path detected");
}

function checkAlias(names, path) {
  const key = alias(path);
  if (names.has(key) && names.get(key) !== path) {
    throw new Error("Case or Unicode alias: " + JSON.stringify(path));
  }
  names.set(key, path);
}

// Git can miss a case change on a case-insensitive disk. Compare every component with its
// directory listing, read once and only below verified parents.
function checkPath(path, names, directories) {
  let prefix = "";
  for (const part of path.split("/")) {
    const parent = prefix || ".";
    prefix = prefix ? prefix + "/" + part : part;
    if (prefix !== path) checkAlias(names, prefix);
    const stat = lstatSync(prefix, { throwIfNoEntry: false });
    if (!(prefix === path ? stat?.isFile() && stat.nlink === 1 : stat?.isDirectory())) {
      throw new Error("Missing or linked file: " + JSON.stringify(prefix));
    }
    if (!directories.has(parent)) {
      directories.set(parent, new Set(readdirSync(parent).map(name => name.normalize("NFC"))));
    }
    if (!directories.get(parent).has(part.normalize("NFC"))) {
      throw new Error("Case alias for tracked path: " + JSON.stringify(prefix));
    }
  }
}

/**
 * List the tracked files of the current checkout from their names alone. Reject private paths,
 * aliases, links, hidden or unmerged index entries and absent files before any content is read.
 */
export function trackedPaths() {
  const names = new Map();
  const directories = new Map();
  const entries = git(["--no-optional-locks", "-c", "core.fsmonitor=false", "ls-files", "-z", "-v", "--stage"])
    .split("\0").filter(Boolean);
  return entries.map(entry => {
    const path = entry.slice(entry.indexOf("\t") + 1);
    checkPrivate(path);
    checkAlias(names, path);
    if (!entry.startsWith("H ")) throw new Error("Cannot verify unmerged or hidden index entries");
    if (!/^H 100(?:644|755) /.test(entry)) throw new Error("Non-regular file in the index");
    checkPath(path, names, directories);
    return path;
  });
}

/** Fail when the checkout may lack commits since origin/main. */
export function requireHistory() {
  if (git(["rev-parse", "--is-shallow-repository"]).trim() !== "false") {
    throw new Error("Cannot check the commits since origin/main in a shallow checkout");
  }
}

/**
 * Reject a private path in any commit since origin/main, even one that a later commit removed:
 * a merge would still publish it. Fail when the checkout lacks that history.
 */
export function checkHistory() {
  requireHistory();
  const commits = git(["rev-list", "origin/main..HEAD"]);
  // -m compares a merge with each parent, so that a path added by the merge itself shows.
  const names = git(["diff-tree", "--stdin", "-r", "-m", "--root", "--no-commit-id", "--name-only",
    "--no-renames", "-z"], commits);
  names.split("\0").forEach(checkPrivate);
}
