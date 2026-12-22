import { spawnSync } from "node:child_process";
import { lstatSync, readdirSync } from "node:fs";
import { dirname, relative, resolve, sep } from "node:path";
import { stripVTControlCharacters } from "node:util";
import { scriptTools, scriptVersion, withScriptFiles } from "./script-checks.mjs";

const cli = "formwork";
const app = "formwork-app";
// Native tests discover the CLI beside the test build. Two return silently without it.
const appSuites = ["cli", "app"];
const shear = "cargo-shear";
/** The exact versions that the suites require of the tools outside a lockfile. */
export const pins = { ...scriptTools, [shear]: "1.14.1" };
const missingCli = "skipped: the formwork CLI is not built";
const isolated = new Map([
  ["crates/ops/tests/store.rs", "store"],
  ["crates/pdf/tests/libreoffice.rs", "libreoffice"],
]);

/**
 * Paths that no product build or test reads. Any other path outside the packages selects every suite:
 * tests read docs/GUIDE.md, the docs/spec/mcp*.md pages and the pages of docs/pitfalls.
 */
export const buildsNothing = new RegExp([
  /^(?:scripts\/)?fw(?:\/|\.mjs$|$)/, /^scripts\/board\.mjs$/, /^(?:AGENTS|CLAUDE|README)\.md$/,
  /^docs\/(?:agents|assets|release)\//, /^docs\/(?:RELEASE|checks|ci|corpus-checks|machines)\.md$/,
  /^docs\/spec\/(?!mcp[-.])[^/]+\.md$/, /^docs\/pitfalls\/evidence\.json$/,
  /^\.forgejo\/(?:issue_template\/|pull_request_template\.md$)/,
].map(pattern => pattern.source).join("|"));
const linted = /^(?:scripts\/|ci\/|\.forgejo\/workflows\/|fw$)|\.(?:sh|bash|dash|ksh)$/;

/** Describe the workspace. It needs neither the network nor a build. */
export const metadataArgs = ["metadata", "--locked", "--offline", "--format-version", "1", "--no-deps"];

/** Check Cargo's actual test targets and follow local dependencies, including renamed ones. */
export function requiredSuites(metadata, paths) {
  const repoPath = path => relative(metadata.workspace_root ?? process.cwd(), path).split(sep).join("/");
  const members = metadata.workspace_members.map(id => metadata.packages.find(pkg => pkg.id === id));
  const pending = new Map(isolated);
  const roots = new Map();
  for (const pkg of members) {
    const dir = dirname(pkg.manifest_path);
    roots.set(dir, pkg);
    if (metadata.workspace_default_members.includes(pkg.id) === (pkg.name === app)) {
      throw new Error("Review default workspace membership: " + pkg.name);
    }
    for (const target of pkg.targets.filter(t => t.kind.includes("test"))) {
      if (target.name === "all" && target.src_path === resolve(dir, "tests/all/main.rs")) continue;
      const path = repoPath(target.src_path);
      if (pending.get(path) !== target.name) throw new Error("Review integration binary: " + path);
      pending.delete(path);
    }
  }
  if (pending.size) throw new Error("Missing integration binary: " + [...pending.keys()].join(", "));

  const changed = new Set();
  let both = false;
  for (const path of paths) {
    const dir = [...roots.keys()].find(dir => path.startsWith(repoPath(dir) + "/"));
    if (dir) changed.add(roots.get(dir));
    else if (path.startsWith("app/")) changed.add(members.find(pkg => pkg.name === app));
    // Unknown inputs include removed members, assets and lockfiles.
    else if (!buildsNothing.test(path)) both = true;
  }

  function affected(name) {
    const product = members.find(pkg => pkg.name === name);
    if (!product) throw new Error("Missing workspace member: " + name);
    const dependencies = new Set([product]);
    for (const pkg of dependencies) {
      for (const dep of pkg.dependencies) {
        if (roots.has(dep.path)) dependencies.add(roots.get(dep.path));
      }
    }
    return [...dependencies].some(pkg => changed.has(pkg));
  }
  const buildApp = affected(app) || both;
  const buildCli = affected(cli) || both;
  const rust = both || [...changed].some(pkg => pkg.name !== app);
  const suites = rust ? ["rust", "tooling"] : ["tooling"];
  if (paths.some(path => linted.test(path))) suites.push("scripts");
  if (buildApp) suites.push(...appSuites);
  else if (buildCli) suites.push("cli");
  return suites;
}

// Tests may unwrap, and their helpers are `pub` across test modules: production targets only.
const production = " -- -D warnings -D unreachable_pub -D clippy::unwrap_used";
// Agents follow the links between comments, private ones included.
const docLinks = ["cargo doc --locked --no-deps --document-private-items --config build.rustdocflags=[\"-Drustdoc::broken_intra_doc_links\"]"];
// The whole workspace in both suites: with a package selection, cargo-shear skips [workspace.dependencies].
const unusedDependencies = ["cargo shear --locked --deny-warnings"];
// CI jobs and local verification run exactly these commands, in this order.
export const commands = {
  rust: [
    ["cargo fmt --all -- --check"],
    ["cargo clippy --locked --all-targets -- -D warnings"],
    ["cargo clippy --locked" + production],
    docLinks,
    unusedDependencies,
    ["cargo test --locked", "cargo"],
  ],
  tooling: [
    ["node --test --test-reporter=tap", "node"],
    // npm runs in app/. The tools of these checks have their own lockfile.
    ["npm ci --prefix ../scripts/fw --ignore-scripts --prefer-offline"],
    ["node scripts/fw/clones.mjs"],
  ],
  scripts: [
    ["shellcheck --norc --", undefined, "standalone"],
    ["actionlint -config-file ci/actionlint.yaml -shellcheck ./inline-shellcheck", undefined, "workflows"],
    ["shellcheck --norc -s bash -", undefined, "mac"],
  ],
  cli: [["cargo build --locked -p formwork"]],
  app: [
    ["npm ci"], ["npm run check"], ["npm test", "vitest"], ["npm run build"],
    ["cargo fmt -p formwork-app -- --check"],
    ["cargo clippy --locked -p formwork-app --all-targets -- -D warnings"],
    ["cargo clippy --locked -p formwork-app" + production],
    [docLinks[0] + " -p formwork-app"],
    unusedDependencies,
    ["cargo test --locked -p formwork-app", "cargo"],
  ],
};

const skipped = /skipped: [^\n]+/g;

/** Read runner summaries only. Zero tests or a missing summary never proves execution. */
export function counts(runner, output) {
  const totals = { passed: 0, failed: 0, ignored: 0, unavailable: 0 };
  if (runner === "cargo") {
    for (const [, pass, fail, ignore] of output.matchAll(
      /^test result: .*? (\d+) passed; (\d+) failed; (\d+) ignored;/gm)) {
      totals.passed += Number(pass);
      totals.failed += Number(fail);
      totals.ignored += Number(ignore);
    }
    // Some engine tests return early and libtest still labels them successful.
    totals.unavailable = output.match(skipped)?.length ?? 0;
    totals.passed = Math.max(0, totals.passed - totals.unavailable);
  } else if (runner === "node") {
    for (const [, key, n] of output.matchAll(/^# (pass|fail|skipped|todo|cancelled) (\d+)\s*$/gm)) {
      if (key === "pass") totals.passed += Number(n);
      else if (key === "fail") totals.failed += Number(n);
      else if (key === "cancelled") totals.unavailable += Number(n);
      else totals.ignored += Number(n);
    }
  } else {
    const summary = /^\s*Tests\s+(.+)$/m.exec(output)?.[1] ?? "";
    for (const [, n, key] of summary.matchAll(/(\d+) (passed|failed|skipped|todo)/g)) {
      totals[["skipped", "todo"].includes(key) ? "ignored" : key] += Number(n);
    }
  }
  return totals;
}

function execute(command, args, cwd, log, input) {
  const start = performance.now();
  const result = spawnSync(command, args, {
    cwd, input, encoding: "utf8", maxBuffer: 64 * 1024 * 1024,
    env: { ...process.env, RUST_TEST_NOCAPTURE: "1", NO_COLOR: "1", SHELLCHECK_OPTS: "" },
  });
  const durationMs = Math.round(performance.now() - start);
  const output = stripVTControlCharacters([result.stdout, result.stderr, result.error?.message].join("\n"));
  log("$ " + [command, ...args].join(" ") + "\n" + output + "\n");
  const status = result.signal ? "cancelled" : result.error ? "unavailable" :
    result.status === 0 ? "ok" : "failed";
  return { record: { exit: result.status, durationMs, status }, output, stdout: result.stdout };
}

function cliPresent(target) {
  const name = process.platform === "win32" ? "formwork.exe" : "formwork";
  const path = resolve(target, process.env.CARGO_BUILD_TARGET ?? "", "debug", name);
  return lstatSync(path, { throwIfNoEntry: false })?.isFile() === true;
}

/**
 * Run one named suite, or the suites that the changed paths require, at the worktree root.
 * Stop at the first command that does not succeed. `report` receives each finished check.
 */
export function runChecks({ paths, suite }, log, report = () => {}) {
  if (suite !== undefined && !Object.hasOwn(commands, suite)) throw new Error("Unknown suite: " + suite);
  const result = { ok: false, suites: [], versions: { node: process.version }, checks: [] };
  let target = process.env.CARGO_TARGET_DIR ?? "target";
  if (!suite || suite === "rust" || suite === "app") {
    let text;
    const probe = execute("cargo", metadataArgs, ".", output => { text = output; });
    if (probe.record.status !== "ok") {
      log(text);
      result.error = "cargo metadata " + probe.record.status;
      return result;
    }
    const metadata = JSON.parse(probe.stdout);
    target = metadata.target_directory ?? target;
    result.suites = requiredSuites(metadata, paths ?? []);
  }
  if (suite) result.suites = suite === "app" ? appSuites : [suite];
  result.error = toolVersions(result, log);
  if (result.error) return result;
  const run = (dir, scripts) => runPlan(result, { target, log, report, dir, scripts });
  result.error = result.suites.includes("scripts") ? withScriptFiles(run) : run();
  result.ok = !result.error && result.checks.every(check => check.status === "ok");
  return result;
}

/** Record the tools of the selected suites. Return an error for a missing tool or a wrong pin. */
function toolVersions({ suites, versions }, log) {
  const tools = ["git"];
  if (suites.some(suite => ["rust", ...appSuites].includes(suite))) tools.push("cargo", "rustc");
  if (suites.includes("rust") || suites.includes("app")) tools.push(shear);
  if (suites.includes("tooling") || suites.includes("app")) tools.push("npm");
  if (suites.includes("scripts")) tools.push(...Object.keys(scriptTools));
  for (const tool of tools) {
    const { record, stdout } = launch(tool, ["--version"], log);
    const pin = pins[tool];
    const found = record.status === "ok" && (pin ? scriptVersion(tool, stdout) : stdout.trim().split("\n")[0]);
    versions[tool] = found || "none";
    if (!found && !pin) return "Version unavailable: " + tool;
    if (pin && found !== pin) {
      const install = tool === shear ? "run cargo install --locked " + tool + "@" + pin : "ci/Dockerfile names its release";
      return "Required " + tool + " " + pin + ", found " + versions[tool] + ": " + install;
    }
  }
}

/** Return the reason when the plan stops without running a command. */
function runPlan(result, { target, log, report, dir, scripts }) {
  for (const suite of result.suites) {
    for (const [command, runner, group] of commands[suite]) {
      const [tool, ...args] = command.split(" ");
      const source = scripts?.[group];
      if (source && !source.input) args.push(...source.files);
      if (runner === "node") {
        const files = readdirSync("scripts/fw").filter(name => name.endsWith(".test.mjs"));
        if (!files.length) return "Empty tooling selection";
        args.push(...files.map(name => "scripts/fw/" + name));
      }
      const native = suite === "app" && runner === "cargo";
      if (native && !cliPresent(target)) return "Missing standalone formwork CLI before native app tests";
      const { record, output } = source ? execute(tool, args, dir, log, source.input) : launch(tool, args, log);
      const check = { suite, command, ...record };
      if (source) check.inputs = source.files;
      result.checks.push(check);
      if (native && (!cliPresent(target) || output.includes(missingCli))) {
        // The counts would include tests that returned silently.
        if (check.status === "ok") check.status = "unavailable";
        report(check);
        return "Standalone formwork CLI unavailable during native app tests";
      }
      if (runner) {
        check.counts = counts(runner, output);
        if (runner === "cargo") check.skips = [...new Set(output.match(skipped))];
        if (check.status === "ok") {
          if (check.counts.failed) check.status = "failed";
          else if (runner === "node" && check.counts.unavailable) check.status = "cancelled";
          else if (!check.counts.passed) check.status = "unavailable";
        }
      }
      report(check);
      if (check.status !== "ok") return;
    }
  }
}

function launch(tool, args, log) {
  if (tool === "npm" && process.platform === "win32") {
    return execute("cmd.exe", ["/d", "/c", "npm", ...args], "app", log);
  }
  return execute(tool === "node" ? process.execPath : tool, args, tool === "npm" ? "app" : ".", log);
}
