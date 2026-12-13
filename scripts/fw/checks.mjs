import { spawnSync } from "node:child_process";
import { lstatSync, readdirSync } from "node:fs";
import { dirname, relative, resolve, sep } from "node:path";
import { stripVTControlCharacters } from "node:util";
import { scriptTools, scriptVersion, withScriptFiles } from "./script-checks.mjs";

const cli = "formwork";
const app = "formwork-app";
// Native tests discover the CLI beside the test build. Two return silently without it.
const appSuites = ["cli", "app"];
const missingCli = "skipped: the formwork CLI is not built";
const isolated = new Map([
  ["crates/ops/tests/store.rs", "store"],
  ["crates/pdf/tests/libreoffice.rs", "libreoffice"],
]);

/** Check Cargo's actual test targets and follow local dependencies, including renamed ones. */
export function requiredSuites(metadata, paths, integrated) {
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
  let both = integrated;
  for (const path of paths) {
    const dir = [...roots.keys()].find(dir => path.startsWith(repoPath(dir) + "/"));
    if (dir) changed.add(roots.get(dir));
    else if (path.startsWith("app/")) changed.add(members.find(pkg => pkg.name === app));
    else if (!/^(docs\/work\/|scripts\/fw(?:\/|\.mjs$)|fw$|AGENTS\.md$|CLAUDE\.md$)/.test(path)) {
      // Unknown inputs (including removed members, assets and lockfiles) can affect both products.
      both = true;
    }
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
  const suites = ["rust", "tooling"];
  if (buildApp) suites.push(...appSuites);
  else if (buildCli) suites.push("cli");
  return suites;
}

// A named CI job uses exactly the same commands as local verification.
const commands = {
  rust: [
    ["cargo fmt --all -- --check"],
    ["cargo clippy --locked --all-targets -- -D warnings"],
    ["cargo test --locked", "cargo"],
  ],
  tooling: [["node --test --test-reporter=tap", "node"]],
  scripts: [
    ["shellcheck --norc --", undefined, "standalone"],
    ["actionlint -config-file ci/actionlint.yaml -shellcheck ./inline-shellcheck", undefined, "workflows"],
    ["shellcheck --norc -s bash -", undefined, "mac"],
  ],
  cli: [["cargo build --locked -p formwork"]],
  app: [
    ["npm ci"], ["npm run check"], ["npm test", "vitest"], ["npm run build"],
    ["cargo clippy --locked -p formwork-app --all-targets -- -D warnings"],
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
  const record = { exit: result.status, signal: result.signal, durationMs, status };
  return { record, output, stdout: result.stdout };
}

/** Probe the workspace at an explicit revision without resolving external dependencies. */
export function cargoMetadata(cwd, log) {
  return execute("cargo", ["metadata", "--locked", "--offline", "--format-version", "1", "--no-deps"], cwd, log);
}

function cliPresent(target) {
  const name = process.platform === "win32" ? "formwork.exe" : "formwork";
  const path = resolve(target, process.env.CARGO_BUILD_TARGET ?? "", "debug", name);
  return lstatSync(path, { throwIfNoEntry: false })?.isFile() === true;
}

/** Run the plan at the caller's worktree root, retaining partial evidence on failure. */
export function runChecks(result, paths, selection, log) {
  if (selection !== undefined && !Object.hasOwn(commands, selection)) {
    throw new Error("Unknown or empty suite: " + selection);
  }
  let target = process.env.CARGO_TARGET_DIR ?? "target";
  if (!selection || selection === "rust" || selection === "app") {
    const probe = cargoMetadata(".", log);
    result.metadata = probe.record;
    if (probe.record.status !== "ok") return;
    const metadata = JSON.parse(probe.stdout);
    target = metadata.target_directory ?? target;
    result.required = requiredSuites(metadata, paths, result.id === "WORKFLOW");
    result.metadata.isolated = Object.fromEntries(isolated);
  }
  if (selection) result.required = selection === "app" ? appSuites : [selection];
  const suites = result.required;
  result.versions = { node: process.version };
  const tools = ["git"];
  if (selection === "scripts") tools.push(...Object.keys(scriptTools));
  else if (selection !== "tooling") tools.push("cargo", "rustc");
  if (suites.includes("app")) tools.push("npm");
  for (const tool of tools) {
    const version = launch(tool, ["--version"], log);
    if (version.record.status !== "ok" || !version.stdout.trim()) {
      result.error = "Version unavailable: " + tool;
      result.probe = { ...version.record, status: version.record.signal ? "cancelled" : "unavailable" };
      return;
    }
    if (Object.hasOwn(scriptTools, tool)) {
      result.versions[tool] = scriptVersion(tool, version.stdout);
      if (result.versions[tool] !== scriptTools[tool]) {
        result.error = "Required " + tool + " " + scriptTools[tool] + ", found " + result.versions[tool];
        result.probe = { ...version.record, status: "unavailable" };
        return;
      }
    } else result.versions[tool] = version.stdout.trim().split("\n")[0];
  }
  if (selection === "scripts") {
    return withScriptFiles((dir, scripts) => runPlan(result, target, log, dir, scripts));
  }
  runPlan(result, target, log);
}

function runPlan(result, target, log, dir, scripts) {
  for (const suite of result.required) {
    for (const [command, runner, group] of commands[suite]) {
      const [tool, ...args] = command.split(" ");
      const source = scripts?.[group];
      if (source && !source.input) args.push(...source.files);
      if (runner === "node") {
        const files = readdirSync("scripts/fw").filter(name => name.endsWith(".test.mjs"));
        if (!files.length) throw new Error("Empty tooling selection");
        args.push(...files.map(name => "scripts/fw/" + name));
      }
      const native = suite === "app" && runner === "cargo";
      if (native && !cliPresent(target)) {
        result.error = "Missing standalone formwork CLI before native app tests";
        result.checks.push({ suite, command, status: "unavailable", exit: null, durationMs: 0 });
        return;
      }
      const { record, output } = source ? execute(tool, args, dir, log, source.input) : launch(tool, args, log);
      if (source) record.inputs = source.files;
      if (native) {
        record.cliPresent = cliPresent(target) && !output.includes(missingCli);
        if (!record.cliPresent) {
          result.error = "Standalone formwork CLI unavailable during native app tests";
          if (record.status === "ok") record.status = "unavailable";
        }
      }
      if (runner && record.cliPresent !== false) {
        record.counts = counts(runner, output);
        if (runner === "cargo" && record.counts.unavailable) {
          record.skips = [...new Set(output.match(skipped))];
        }
        if (record.status === "ok") {
          if (record.counts.failed) record.status = "failed";
          else if (runner === "node" && record.counts.unavailable) record.status = "cancelled";
          else if (!record.counts.passed) record.status = "unavailable";
        }
      }
      result.checks.push({ suite, command, ...record });
      if (record.status !== "ok") return;
    }
  }
}

function launch(tool, args, log) {
  if (tool === "npm" && process.platform === "win32") {
    return execute("cmd.exe", ["/d", "/c", "npm", ...args], "app", log);
  }
  return execute(tool === "node" ? process.execPath : tool, args, tool === "npm" ? "app" : ".", log);
}

/** Require every command in order, even when reading a previously saved result. */
export function complete(result, suites) {
  if (!suites?.length || suites.some(name => !Object.hasOwn(commands, name))) return false;
  const expected = suites.flatMap(suite => commands[suite].map(([command, runner]) => ({ suite, command, runner })));
  return result.checks.length === expected.length && expected.every(({ suite, command, runner }, i) => {
    const check = result.checks[i];
    if (suite === "app" && runner === "cargo" &&
        (check.cliPresent !== true || check.skips?.includes(missingCli))) return false;
    return check.suite === suite && check.command === command && check.status === "ok" &&
      check.exit === 0 && !check.signal && Number.isFinite(check.durationMs) && check.durationMs >= 0 &&
      (!runner || (check.counts?.passed > 0 && check.counts.failed === 0 &&
        ["passed", "ignored", "unavailable"].every(key =>
          Number.isSafeInteger(check.counts[key]) && check.counts[key] >= 0)));
  });
}
