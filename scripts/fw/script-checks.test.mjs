import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import {
  copyFileSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, symlinkSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { complete, runChecks } from "./checks.mjs";
import { scriptInputs, scriptTools, scriptVersion } from "./script-checks.mjs";

const workflow = name => readFileSync(new URL("../../.forgejo/workflows/" + name + ".yml", import.meta.url),
  "utf8").replaceAll("\r\n", "\n");
const unix = { skip: process.platform === "win32" && "Requires a POSIX host" };

function scratch(t) {
  const dir = mkdtempSync(join(tmpdir(), "formwork-scripts-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

test("Linux checks quote the package, drain long output and propagate producer failures", unix, () => {
  const linux = workflow("linux");
  const install = linux.match(/^ +apt-get install .*$/m)[0];
  const libraries = linux.match(/^ +ldd .*$/m)[0];
  const header = linux.match(/^ +header=\$\(printf .*\n +\| .+$/m)[0]
    .replace("/usr/bin/formwork render-diagrams", "render");
  assert.doesNotMatch(header, /\/usr\/bin\/formwork/);
  const run = script => spawnSync("bash", ["-c", "set -euo pipefail\n" + script], { encoding: "utf8" });
  const result = run(`version="one two"
    apt-get() { printf '<%s>\\n' "$@"; }
    ${install}`);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout, "<install>\n<-y>\n<-q>\n<./target/package/formwork_one two_amd64.deb>\n");
  for (const [producer, command] of [["ldd", libraries], ["render", header + '\ntest "$header" = libssl']]) {
    const simulate = code => run(`version=1
      ${producer}() { echo libssl; printf '%1048576s\\n' x; return ${code}; }
      ${command}`);
    assert.equal(simulate(0).status, 0);
    assert.equal(simulate(42).status, 42);
  }
  assert.equal(run("ldd() { echo unrelated; }\n" + libraries).status, 1);
});

function check() {
  const result = { checks: [] };
  let output = "";
  runChecks(result, [], "scripts", text => { output += text; });
  return { ...result, output, ok: complete(result, ["scripts"]) };
}

test("a missing or mismatched linter leaves the named suite unavailable", unix, t => {
  const dir = scratch(t);
  const path = process.env.PATH;
  t.after(() => { process.env.PATH = path; });
  process.env.PATH = dir;
  const tool = (name, version) => writeFileSync(join(dir, name), "#!/bin/sh\necho '" + version + "'\n",
    { mode: 0o700 });
  tool("git", "synthetic");
  assert.match(check().error, /Version unavailable: shellcheck/);
  tool("shellcheck", "version: 0.1.0");
  assert.match(check().error, /Required shellcheck .*found 0.1.0/);
  tool("shellcheck", "version: " + scriptTools.shellcheck);
  const result = check();
  assert.match(result.error, /Version unavailable: actionlint/);
  assert.equal(result.probe.status, "unavailable");
  assert.equal(result.ok, false);
});

test("tooling installs both pinned releases before the named scripts suite", () => {
  const job = workflow("ci").split("\n  tooling:\n")[1].split("\n  cli:\n")[0];
  for (const [name, version] of Object.entries(scriptTools)) {
    assert.ok(job.includes("/" + name + "/releases/download/v" + version + "/"));
    assert.match(job, new RegExp("[a-f0-9]{64}  " + name + "\\.tar\\.gz"));
  }
  assert.match(job, /sha256sum -c [\s\S]+tar -xzf[\s\S]+\.\/fw ci scripts/);
});

function pinned(t) {
  for (const [tool, version] of Object.entries(scriptTools)) {
    const probe = spawnSync(tool, ["--version"], { encoding: "utf8" });
    if (probe.status !== 0 || scriptVersion(tool, probe.stdout) !== version) {
      t.skip("Requires " + tool + " " + version + " on PATH");
      return false;
    }
  }
  return true;
}

const extra = ".forgejo/workflows/extra file.yaml";
const sample = run => "on: push\njobs:\n  example:\n    runs-on: ubuntu-latest\n    steps:\n      - " + run + "\n";

function fixture(t) {
  const cwd = process.cwd();
  const dir = scratch(t);
  const inputs = scriptInputs();
  for (const folder of ["scripts", "ci", ".forgejo/workflows"]) mkdirSync(join(dir, folder), { recursive: true });
  for (const path of [...inputs.workflows.files, "ci/actionlint.yaml"]) copyFileSync(path, join(dir, path));
  process.chdir(dir);
  t.after(() => process.chdir(cwd));
  const clean = '#!/bin/sh\necho "$1"\n';
  for (const path of ["fw", "scripts/package-paths.sh", "with spaces"]) writeFileSync(path, clean);
  writeFileSync("example.md", "# Example\n\n```sh\n" + clean + "```\n");
  writeFileSync(".gitignore", "samples/\n");
  mkdirSync("samples");
  writeFileSync(extra, sample("run: true"));
  const git = (...args) => execFileSync("git", args, { encoding: "utf8" });
  git("init", "-q");
  git("add", ".");
  return git;
}

test("private names, linked scripts, workflows, config and linked parents fail before input reads", unix, t => {
  const git = fixture(t);
  const marker = "SYNTHETIC_LINT_MARKER";
  const ignored = join(process.cwd(), "samples/fake.sh");
  writeFileSync(ignored, "#!/bin/sh\necho " + marker + " $1\n");
  git("add", "-f", "samples/fake.sh");
  assert.throws(scriptInputs, /Private samples path/);
  git("rm", "--cached", "-q", "samples/fake.sh");
  for (const file of ["scripts/package-paths.sh", extra, "ci/actionlint.yaml", "ci", ".forgejo/workflows"]) {
    renameSync(file, "saved");
    symlinkSync(ignored, file);
    assert.throws(scriptInputs, /Missing or linked/);
    rmSync(file);
    renameSync("saved", file);
  }
  symlinkSync(ignored, "scripts/link.sh");
  git("add", "scripts/link.sh");
  assert.throws(scriptInputs, /Non-regular lint input in index/);
  git("rm", "--cached", "-q", "scripts/link.sh");
  git("rm", "--cached", "-q", "ci/actionlint.yaml");
  assert.throws(scriptInputs, /Missing tracked actionlint config/);
});

test("ignored relative and absolute sources cannot change inline lint results", t => {
  if (!pinned(t)) return;
  const git = fixture(t);
  const ignored = "samples/fake.sh";
  writeFileSync(extra, sample('run: |\n          source samples/fake.sh\n          source "' +
    join(process.cwd(), ignored) + '"'));
  git("add", extra);
  const tree = git("write-tree");
  const absent = check();
  assert.equal(absent.ok, true, absent.output);
  for (const content of ["if SYNTHETIC_LINT_MARKER; then", "echo SYNTHETIC_LINT_MARKER"]) {
    writeFileSync(ignored, content);
    const result = check();
    assert.equal(result.ok, true, result.output);
    assert.equal(result.output, absent.output);
    assert.doesNotMatch(result.output, /SYNTHETIC_LINT_MARKER/);
    assert.equal(git("write-tree"), tree);
  }
});

test("real lint checks cover Forgejo exceptions, first-line launchers, inline shell and Mac eval", t => {
  if (!pinned(t)) return;
  fixture(t);
  const result = check();
  assert.equal(result.ok, true, result.output);
  assert.ok(result.checks[0].inputs.includes("with spaces"));
  assert.ok(!result.checks[0].inputs.includes("example.md"));
  assert.ok(result.checks[1].inputs.includes(extra));
  assert.equal(result.checks[2].inputs.length, 5);
  function rejects(path, content, message) {
    const previous = readFileSync(path);
    writeFileSync(path, content);
    const invalid = check();
    writeFileSync(path, previous);
    assert.equal(invalid.ok, false, invalid.output);
    assert.match(invalid.output, message);
  }
  rejects("with spaces", '#!/bin/sh\necho $1\n', /SC2086/);
  rejects(extra, sample("run: echo $1"), /SC2086/);
  rejects(extra, sample("run: true").replace("ubuntu-latest", "macos-typo"), /runner-label/);
  rejects(extra, sample("uses: actions/upload-artifact@v3"), /too old/);
  rejects(".forgejo/workflows/linux.yml", workflow("linux").replace("grep libssl", "grep -q libssl"), /SC2337/);
  rejects(".forgejo/workflows/linux.yml", workflow("linux").replace("artifact@v3", "artifact@v2"), /too old/);
  const mac = ".forgejo/workflows/macos.yml";
  rejects(mac, workflow("macos").replace("git init -q .", "echo $1"), /SC2086/);
  rejects(mac, workflow("macos").replace("git init -q .", "git init -q .\n\n    echo $1"), /SC2086/);
  writeFileSync(mac, workflow("macos").replace("MAC_CHECKOUT: |", "MAC_CHECKOUT: >"));
  assert.throws(scriptInputs, /Review Mac inline script: MAC_CHECKOUT/);
});
