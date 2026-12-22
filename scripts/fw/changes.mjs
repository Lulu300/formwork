import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { buildsNothing, metadataArgs, requiredSuites } from "./checks.mjs";
import { changedPaths } from "./verify.mjs";

// Usage in ci.yml: `changes.mjs plan` writes the output `jobs`, and `changes.mjs gate` checks the results.
const linuxJobs = ["tooling", "linux", "app", "dependencies", "msrv"];
/** The jobs that `plan` can select and that `gate` waits for. */
export const allJobs = [...linuxJobs, "windows"];

// They decide what runs, and how. A mistake there must not skip its own check.
const runsChecks = /^(?:\.forgejo\/workflows|ci)\/|^fw$|^scripts\/fw\.mjs$|^scripts\/fw\/(?!.*\.test\.mjs$)/;
// Dependencies, licence texts and the Rust version. Outside these folders, any path may matter to them.
const manifest = /(?:^|\/)(?:Cargo\.(?:toml|lock)|package(?:-lock)?\.json|NOTICE|LICENSE[^/]*)$/;
const ownFolders = /^(?:app|crates|docs|profiles|tests)\//;

/** Select the jobs of a pull request from its changed paths, with the rules of `./fw verify`. */
export function requiredJobs(metadata, paths) {
  if (paths.some(path => runsChecks.test(path))) return allJobs;
  const suites = requiredSuites(metadata, paths);
  const [rust, app] = ["rust", "app"].map(suite => suites.includes(suite));
  const selected = {
    tooling: true,
    // The CLI can only change with a crate: the corpus of this job is made with the CLI built alone.
    linux: rust,
    app,
    dependencies: paths.some(path => !buildsNothing.test(path) && (manifest.test(path) || !ownFolders.test(path))),
    windows: rust || app,
  };
  selected.msrv = selected.dependencies;
  return allJobs.filter(job => selected[job]);
}

/**
 * Tell whether HEAD merges a pull request whose own run passed on the very same tree. Pull request runs
 * check out the head of the pull request, which is the second parent of the merge commit.
 */
export async function testedByPullRequest(env, request = fetch) {
  const git = rev => execFileSync("git", ["rev-parse", "--verify", rev], { encoding: "utf8" }).trim();
  try {
    if (git("HEAD^{tree}") !== git("HEAD^2^{tree}")) return false;
    const url = env.GITHUB_API_URL + "/repos/" + env.GITHUB_REPOSITORY + "/commits/" + git("HEAD^2") + "/status?limit=50";
    const response = await request(url, {
      headers: { authorization: "token " + env.TOKEN }, signal: AbortSignal.timeout(20_000),
    });
    if (!response.ok) throw new Error("HTTP " + response.status);
    const { statuses } = await response.json();
    return statuses.find(({ context }) => context === "CI / gate (pull_request)")?.status === "success";
  } catch (error) {
    console.log("No proof of an earlier run: " + error.message);
    return false;
  }
}

/** Select the jobs of the current event. Anything unexpected selects them all. */
async function plan(env) {
  switch (env.GITHUB_EVENT_NAME) {
    case "pull_request": {
      const metadata = JSON.parse(execFileSync("cargo", metadataArgs, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 }));
      return requiredJobs(metadata, changedPaths());
    }
    case "push": return await testedByPullRequest(env) ? ["none"] : allJobs;
    // Windows has its own manual workflow.
    case "workflow_dispatch": return env.MANUAL_JOBS === "lint" ? ["linux", "app"] : linuxJobs;
    default: return allJobs;
  }
}

/**
 * List what keeps the gate closed, from the `needs` context. Every selected job must have succeeded, and
 * every other job must have been skipped. A missing selection or an unknown name counts as a failure.
 */
export function gateProblems({ changes, ...jobs }) {
  if (changes?.result !== "success") return ["changes: " + changes?.result];
  const selected = (changes.outputs?.jobs ?? "").split(" ").filter(name => name !== "none");
  return [...new Set([...allJobs, ...Object.keys(jobs), ...selected])].flatMap(name => {
    const expected = selected.includes(name) ? "success" : "skipped";
    let result = jobs[name]?.result ?? "missing";
    // Forgejo reports a called workflow as successful even when all of its jobs were skipped.
    if (name === "windows" && result === "success" && jobs[name].outputs?.checked !== "true") result = "skipped";
    return result === expected ? [] : [name + ": " + result + ", expected " + expected];
  });
}

// Not `import.meta.main`: a Node without it would leave the gate open.
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv[2] === "plan") {
    const jobs = (await plan(process.env)).join(" ");
    console.log("Jobs: " + jobs);
    appendFileSync(process.env.GITHUB_OUTPUT, "jobs=" + jobs + "\n");
  } else if (process.argv[2] === "gate") {
    const problems = gateProblems(JSON.parse(process.env.NEEDS));
    console.log(problems.join("\n") || "Every selected job succeeded");
    if (problems.length) process.exitCode = 1;
  } else {
    throw new Error("Usage: changes.mjs plan | gate");
  }
}
