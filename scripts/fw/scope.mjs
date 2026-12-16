import { execFileSync } from "node:child_process";
import { lstatSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import { loadBriefs, loadPhase, references } from "./brief.mjs";

const phaseFile = "docs/work/phase.json";

// A malformed UTF-8 name must never be confused with a literal replacement character.
const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

function git(...args) {
  return decoder.decode(execFileSync("git", [
    "--no-optional-locks", "--no-replace-objects", "--no-lazy-fetch",
    "-c", "core.fsmonitor=false", "-c", "core.ignorecase=false",
    "-c", "diff.autoRefreshIndex=false", ...args,
  ], { maxBuffer: 32 * 1024 * 1024 }));
}

function records(...args) {
  return git(...args).split("\0").filter(Boolean);
}

// The same wildcard rule applies to characters (*) and whole directories (**).
// For a literal filename, only the ownership side may consume a wildcard.
function intersects(left, right, wildcard, literal, compatible) {
  const seen = new Set();
  function visit(i, j) {
    if (i === left.length && j === right.length) return true;
    const key = i + "," + j;
    if (seen.has(key)) return false;
    seen.add(key);
    if (left[i] === wildcard) {
      return visit(i + 1, j) || (j < right.length && visit(i, j + 1));
    }
    if (!literal && right[j] === wildcard) {
      return visit(i, j + 1) || (i < left.length && visit(i + 1, j));
    }
    return i < left.length && j < right.length &&
      compatible(left[i], right[j]) && visit(i + 1, j + 1);
  }
  return visit(0, 0);
}

function matches(pattern, other, literal) {
  return intersects(pattern.split("/"), other.split("/"), "**", literal,
    (a, b) => intersects(a, b, "*", literal, (x, y) => x === y));
}

function alias(path) {
  return path.normalize("NFC").toLowerCase();
}

/** Reject conflicting assignments even when the shared file does not exist yet. */
export function checkOverlap(brief, other) {
  for (const pattern of brief.owns) {
    for (const candidate of other.owns) {
      if (matches(alias(pattern), alias(candidate), false)) {
        throw new Error(brief.id + " overlaps " + other.id + ": " + pattern + " / " + candidate);
      }
    }
  }
}

function checkWorktree(brief, briefs) {
  const branch = "branch refs/heads/" + brief.branch;
  const trees = git("worktree", "list", "--porcelain", "-z").split("\0\0")
    .map(entry => entry.split("\0"));
  const assigned = trees.filter(tree => tree.includes(branch));
  if (assigned.length !== 1 || resolve(assigned[0][0].slice("worktree ".length)) !== process.cwd() ||
      git("symbolic-ref", "--quiet", "HEAD").trim() !== "refs/heads/" + brief.branch) {
    throw new Error("Run at the root of the assigned worktree on " + brief.branch);
  }
  for (const other of briefs.values()) {
    if (other !== brief && trees.some(tree => tree.includes("branch refs/heads/" + other.branch))) {
      checkOverlap(brief, other);
    }
  }
}

// Git can miss an unstaged case change when the new spelling is ignored.
// List only verified parents of tracked entries, once per directory.
function checkPath(path, { pattern = false, directories, regular = false, names } = {}) {
  let prefix = "";
  for (const part of path.split("/")) {
    if (pattern && part.includes("*")) break;
    const parent = prefix || ".";
    prefix = prefix ? prefix + "/" + part : part;
    if (regular && prefix !== path) checkAlias(names, prefix);
    const stat = lstatSync(prefix, { throwIfNoEntry: false });
    if (regular && !(prefix === path ? stat?.isFile() && stat.nlink === 1 : stat?.isDirectory())) {
      throw new Error("Missing or linked lint input: " + JSON.stringify(prefix));
    }
    if (!stat) break;
    if (directories) {
      if (!directories.has(parent)) {
        directories.set(parent, new Set(readdirSync(parent).map(name => name.normalize("NFC"))));
      }
      if (!directories.get(parent).has(part.normalize("NFC"))) {
        throw new Error("Case alias for tracked path: " + JSON.stringify(prefix));
      }
      // Only changed leaf links are rejected. Never descend through a parent link.
      if (prefix === path) break;
    }
    if (stat.isSymbolicLink()) throw new Error("Symlink in scope: " + JSON.stringify(prefix));
    if (!stat.isDirectory()) break;
  }
}

function validateBase(base) {
  if (!/^(?:[0-9a-f]{40}|[0-9a-f]{64})$/.test(base) ||
      git("rev-parse", "--verify", base + "^{commit}").trim() !== base) {
    throw new Error("Supply a full base commit SHA");
  }
  git("merge-base", "--is-ancestor", base, "HEAD");
}

const blob = (revision, path) => git("cat-file", "blob", revision + ":" + path).replaceAll("\r\n", "\n");

/** Validate the immutable base and read the active phase with its listed briefs from Git objects. */
export function plan(base) {
  validateBase(base);
  const cache = new Map();
  function read(path) {
    if (!cache.has(path)) cache.set(path, blob(base, path));
    return cache.get(path);
  }
  return { ...loadBriefs(read), read };
}

/**
 * Read the phase and its package list for an integrated run or gate. A base that predates the
 * phase file falls back to the committed HEAD. A phase file present at the base is never
 * overridden, and a missing or malformed one at HEAD still fails closed.
 */
export function phaseOf(base) {
  validateBase(base);
  const atBase = git("ls-tree", "--name-only", base, "--", phaseFile).trim() !== "";
  return loadPhase(path => blob(atBase ? base : "HEAD", path));
}

/** Validate the base, current worktree and assignment of one listed package before either command. */
export function assignment(id, base) {
  const { briefs, read } = plan(base);
  const brief = briefs.get(id);
  if (!brief) throw new Error("Unknown current package: " + id);
  checkWorktree(brief, briefs);
  for (const pattern of brief.owns) checkPath(pattern, { pattern: true });
  return { brief, sources: references(brief, read) };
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

function record(changes, path, origin) {
  checkPrivate(path);
  if (path.endsWith("/")) throw new Error("Untracked directory: " + JSON.stringify(path));
  if (!changes.has(path)) changes.set(path, new Set());
  changes.get(path).add(origin);
}

// With rename detection disabled Git emits separate deletion and addition records.
function collect(changes, origin, ...args) {
  const entries = records(...args, "--raw", "-z", "--no-renames", "--no-ext-diff", "--no-textconv");
  for (let i = 0; i < entries.length; i += 2) {
    const modes = /^:(\d{6}) (\d{6}) /.exec(entries[i]);
    const path = entries[i + 1];
    if (!modes || !path) throw new Error("Unexpected Git record in " + origin);
    record(changes, path, origin);
    if (modes.slice(1).some(mode => mode === "120000" || mode === "160000")) {
      throw new Error("Symlink or gitlink in " + origin + ": " + JSON.stringify(path));
    }
  }
}

/** Validate names before reading content. Lint requires regular files even for unchanged entries. */
export function trackedPaths({ names = new Map(), regular = false } = {}) {
  const directories = new Map();
  return records("ls-files", "-z", "-v", "--stage").map(entry => {
    const path = entry.slice(entry.indexOf("\t") + 1);
    checkPrivate(path);
    checkAlias(names, path);
    if (!entry.startsWith("H ")) throw new Error("Cannot verify unmerged or hidden index entries");
    if (regular && !/^H 100(?:644|755) /.test(entry)) throw new Error("Non-regular lint input in index");
    checkPath(path, { directories, regular, names });
    return path;
  });
}

/** Check all layers separately so later edits cannot hide an earlier violation. */
export function checkScope(brief, base) {
  const changes = new Map();
  const names = new Map();
  collect(changes, "history", "log", "--format=", "--root", "--diff-merges=first-parent", base + "..HEAD");
  collect(changes, "index", "diff-index", "--cached", "HEAD");
  // Reject private entries before any comparison that might open a working file.
  trackedPaths({ names });
  collect(changes, "working tree", "diff");
  for (const path of records("ls-files", "-z", "--others", "--exclude-standard")) {
    record(changes, path, "untracked");
  }

  const errors = [];
  for (const [path, origins] of changes) {
    checkPath(path);
    checkAlias(names, path);
    if (!brief.owns.some(pattern => matches(pattern, path, true))) {
      errors.push("Outside " + brief.id + " (" + [...origins].join(", ") + "): " + JSON.stringify(path));
    }
  }
  if (errors.length) throw new Error(errors.join("\n"));
  return [...changes.keys()];
}
