import { execFileSync } from "node:child_process";
import { appendFileSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { join, sep } from "node:path";
import { assignment, checkScope, phaseOf, plan } from "./scope.mjs";
import { cargoMetadata, complete, requiredSuites, runChecks } from "./checks.mjs";

const integrated = ["rust", "tooling", "cli", "app"];

function git(...args) {
  return execFileSync("git", ["--no-replace-objects", "--no-lazy-fetch", "-c", "core.fsmonitor=false", ...args],
    { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], maxBuffer: 32 * 1024 * 1024 }).trimEnd();
}

function revision(base, tip = git("rev-parse", "HEAD")) {
  for (const sha of [base, tip]) {
    if (!/^(?:[0-9a-f]{40}|[0-9a-f]{64})$/.test(sha) || git("rev-parse", sha + "^{commit}") !== sha) {
      throw new Error("Expected a full commit SHA");
    }
  }
  git("merge-base", "--is-ancestor", base, tip);
  return { base, tip, tree: git("rev-parse", tip + "^{tree}") };
}

// Evidence of the integrated phase run is stored as PHASE-<phase>.
const stem = (id, main) => main ? "PHASE-" + id : id;

/**
 * Require a clean worktree root. With `main` also require main or a detached HEAD at an exact commit.
 * With a package ID and base, check its scope and return the changed paths.
 */
function clean(id, base, main) {
  if (git("rev-parse", "--show-prefix") ||
      git("status", "--porcelain=v1", "--untracked-files=all", "--ignore-submodules=none") ||
      git("ls-files", "-v").split("\n").some(entry => !entry.startsWith("H "))) {
    throw new Error("Run at a clean worktree root");
  }
  if (main && !["main", ""].includes(git("branch", "--show-current"))) {
    throw new Error("Verify the integrated revision on main or a detached checkout");
  }
  return id ? checkScope(assignment(id, base).brief, base) : [];
}

function directory(scratch) {
  if (!scratch) throw new Error("Supply --scratch <directory> outside the worktree");
  mkdirSync(scratch, { recursive: true });
  const dir = realpathSync(scratch);
  if (dir === process.cwd() || dir.startsWith(process.cwd() + sep)) {
    throw new Error("Keep evidence outside the worktree");
  }
  return dir;
}

function summary(result) {
  const { id, status, base, tip, tree, checks, durationMs, error } = result;
  const lines = [
    id + " " + status + " (" + durationMs + " ms), independent review required",
    "base " + base, "tip " + tip, "tree " + tree,
  ];
  for (const check of checks) {
    if (check.counts || check.status !== "ok" || check.suite === "cli") {
      lines.push(check.command + " " + check.status + (check.counts ? " " + JSON.stringify(check.counts) : ""));
    }
  }
  if (error) lines.push(error.split("\n")[0]);
  return lines.join("\n") + "\n";
}

/** Run full worktree checks or one CI suite. Neither mode can issue a reviewer decision. */
export function verify(id, base, scratch, selection) {
  // The listed packages and the phase itself (the integrated run) are the only valid IDs.
  const phase = id === "CI" ? null : phaseOf(base).phase;
  const main = id === phase;
  if (id !== "CI" && !main && !plan(base).briefs.has(id)) throw new Error("Unknown package");
  const scoped = id === "CI" || main ? null : id;
  const dir = directory(scratch);
  const name = id === "CI" ? "CI-" + selection : stem(id, main);
  if (!/^\w+(?:[.-]\w+)*$/.test(name)) throw new Error("Invalid suite name");
  const file = join(dir, name);
  const start = performance.now();
  const branch = git("branch", "--show-current") || null;
  const result = { id, integrated: main, branch, ...revision(base), selection: selection ?? null, checks: [], status: "incomplete" };
  const save = () => writeFileSync(file + ".json", JSON.stringify(result, null, 2) + "\n");
  // Invalidate a previous run before invoking any candidate code.
  save();
  writeFileSync(file + ".log", "");
  const previous = process.env.FORMWORK_HOME;
  const home = mkdtempSync(join(dir, "formwork-home-"));
  process.env.FORMWORK_HOME = home;
  try {
    const paths = clean(scoped, base, main);
    if (!selection && !paths.length && !main) throw new Error("Empty package change");
    runChecks(result, paths, selection, text => appendFileSync(file + ".log", text));
    if (complete(result, result.required)) {
      result.status = selection ? "partial" : "complete";
    } else {
      const last = result.probe ?? result.checks.at(-1) ?? result.metadata;
      result.status = last?.status === "ok" ? "incomplete" : last?.status ?? "unavailable";
    }
  } catch (error) {
    result.error = error.message;
    result.status = "failed";
  } finally {
    if (previous === undefined) delete process.env.FORMWORK_HOME;
    else process.env.FORMWORK_HOME = previous;
    rmSync(home, { recursive: true, force: true });
    try {
      if (git("rev-parse", "HEAD") !== result.tip) throw new Error("HEAD changed during verification");
      clean(scoped, base, main);
    } catch (error) {
      result.status = "stale";
      result.error = error.message;
    }
    result.durationMs = Math.round(performance.now() - start);
    save();
    const text = summary(result);
    writeFileSync(file + ".txt", text);
    process.stdout.write(text);
  }
  return ["partial", "complete"].includes(result.status);
}

function matches(record, id, revision) {
  return record.id === id && record.base === revision.base &&
    record.tip === revision.tip && record.tree === revision.tree;
}

// Rebuild the plan from Git, including reverted changes, with the trusted selector.
// Workspace membership and dependency edges may have changed since that package.
function packageSuites(dir, { base, tip }) {
  const paths = git("log", "--format=", "--name-only", "-z", "--no-renames", "--diff-merges=first-parent",
    base + ".." + tip).split("\0").filter(Boolean);
  if (!paths.length) throw new Error("Empty package change");
  const work = mkdtempSync(join(dir, "formwork-plan-"));
  try {
    const archive = join(work, "source.tar");
    git("archive", "--prefix=source/", "--output=" + archive, tip, "--", ".", ":(exclude)samples");
    execFileSync("tar", ["-xf", archive, "-C", work]);
    const probe = cargoMetadata(join(work, "source"), () => {});
    if (probe.record.status !== "ok") throw new Error("Cargo metadata " + probe.record.status);
    return requiredSuites(JSON.parse(probe.stdout), paths, false);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

function proofIssue(dir, proof, id, expected, main) {
  if (!proof) return "pending";
  if (!matches(proof, id, expected) || proof.status === "stale") return "stale";
  if (proof.status === "failed") return "failed";
  if (proof.status !== "complete" || proof.selection !== null ||
      proof.metadata?.status !== "ok" || proof.metadata.exit !== 0 ||
      !proof.versions?.cargo || !proof.versions.node || !proof.versions.rustc || !proof.versions.git ||
      !Array.isArray(proof.required) || !Array.isArray(proof.checks)) return "pending";
  let required;
  try {
    required = main ? integrated : packageSuites(dir, expected);
  } catch (error) {
    console.error(id + " plan unavailable: " + error.message);
    return "pending";
  }
  if (proof.required.length !== required.length || required.some((name, i) => proof.required[i] !== name) ||
      (required.includes("app") && !proof.versions.npm) || !complete(proof, required)) return "pending";
}

function read(dir, name) {
  try {
    return JSON.parse(readFileSync(join(dir, name + ".json"), "utf8"));
  } catch (error) {
    if (error.code === "ENOENT") return null;
    throw error;
  }
}

/** Audit the coordinator's selected revisions and independent reports without granting PASS. */
export function gate(phaseId, scratch) {
  const dir = directory(scratch);
  const ledger = read(dir, "gate");
  clean(null, null, true);
  const head = git("rev-parse", "HEAD");
  const issues = { pending: [], failed: [], stale: [] };
  // The ledger's base fixes the phase and its package list, as for every other check.
  const { phase, packages } = phaseOf(ledger?.base ?? head);
  if (phase !== phaseId) throw new Error("The phase file at the base names phase " + phase);
  if (!Array.isArray(ledger?.openFixes)) issues.pending.push("FIX register");
  else if (ledger.openFixes.length) issues.failed.push("unresolved FIX");
  for (const id of [...packages, phase]) {
    const main = id === phase;
    const label = stem(id, main);
    const assigned = main ? ledger : ledger?.packages?.[id];
    if (!assigned?.base || !assigned.tip) {
      issues.pending.push(label + " assignment");
      continue;
    }
    let expected;
    try {
      expected = revision(assigned.base, assigned.tip);
      git("merge-base", "--is-ancestor", expected.tip, head);
      if (main ? head !== expected.tip : expected.base === expected.tip) {
        throw new Error("Revision mismatch");
      }
    } catch {
      issues.stale.push(label + " revision");
      continue;
    }
    const issue = proofIssue(dir, read(dir, label), id, expected, main);
    if (issue) issues[issue].push(label + " checks");
    if (main) continue;
    const review = read(dir, id + ".review");
    if (review && !matches(review, id, expected)) issues.stale.push(id + " review");
    else if (review?.decision === "FIX") issues.failed.push(id + " FIX");
    else if (review?.decision !== "PASS" || !review.verifier?.trim() || !review.report?.trim() ||
        !assigned.author?.trim() || assigned.author.trim() === review.verifier.trim()) {
      issues.pending.push(id + " independent report");
    }
  }
  if (!Array.isArray(ledger?.requiredCI) || !ledger.requiredCI.length) issues.pending.push("CI selection");
  else for (const name of ledger.requiredCI) {
    const job = ledger.ci?.[name];
    if (!name?.trim() || !job) issues.pending.push(name + " CI");
    else if (job.tip !== head) issues.stale.push(name + " CI");
    else if (job.status === "failed") issues.failed.push(name + " CI");
    else if (job.status !== "ok" || !job.report?.trim() || !Number.isSafeInteger(job.executed) ||
        job.executed <= 0 || job.unavailable !== 0) issues.pending.push(name + " CI");
  }
  for (const [status, names] of Object.entries(issues)) console.log(status + ": " + (names.join(", ") || "none"));
  const ready = Object.values(issues).every(names => !names.length);
  if (ready) console.log("Evidence ready for coordinator decision");
  return ready;
}
