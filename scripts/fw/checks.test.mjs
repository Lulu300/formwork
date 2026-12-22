import assert from "node:assert/strict";
import { resolve } from "node:path";
import { test } from "node:test";
import { counts, requiredSuites } from "./checks.mjs";
import { workspace } from "./test-workspace.mjs";

test("actual workspace edges decide standalone, desktop and transitive shared builds", () => {
  const local = ["rust", "tooling"];
  const suites = (...paths) => requiredSuites(workspace(), paths);
  assert.deepEqual(suites("AGENTS.md", "README.md", "docs/agents/verifier.md", "docs/checks.md", "docs/RELEASE.md",
    "docs/ci.md", "docs/release/package.md", "docs/spec/app-home.md", "docs/spec/web-page.md",
    "docs/assets/banner-dark.png", "docs/spec/cli.md", "docs/pitfalls/evidence.json",
    ".forgejo/issue_template/task.md", ".forgejo/pull_request_template.md"), ["tooling"]);
  for (const path of ["fw", "scripts/fw.mjs", "scripts/fw/checks.mjs"]) {
    assert.deepEqual(suites(path), ["tooling", "scripts"]);
  }
  for (const path of ["scripts/pdf-check.sh", ".forgejo/workflows/ci.yml", "ci/actionlint.yaml"]) {
    assert.deepEqual(suites(path), [...local, "scripts", "cli", "app"]);
  }
  assert.deepEqual(suites("crates/render/src/lib.rs"), [...local, "cli"]);
  for (const path of ["app/src-tauri/src/lib.rs", "app/package-lock.json", "app/src/lib/api/app.ts"]) {
    assert.deepEqual(suites(path), ["tooling", "cli", "app"]);
  }
  for (const path of ["crates/core/src/lib.rs", "Cargo.lock", "crates/gone/Cargo.toml", "docs/spec/mcp.md",
    "docs/spec/mcp-profiles.md", "docs/GUIDE.md", "docs/pitfalls/TPL.md", "docs/pitfalls/TPL-24.md", "CHANGELOG.md", "tests/fixtures/hdg/input.md", "unknown"]) {
    assert.deepEqual(suites(path), [...local, "cli", "app"]);
  }
});

test("reject default-member drift, new binaries and renamed or missing isolated targets", () => {
  const check = change => {
    const metadata = workspace();
    change(metadata);
    assert.throws(() => requiredSuites(metadata, []), /binary|membership/);
  };
  check(m => m.workspace_default_members.push("formwork-app"));
  check(m => m.packages[1].targets.pop());
  check(m => m.packages[2].targets[1].name = "other");
  check(m => m.packages[0].targets.push({ kind: ["test"], name: "new", src_path: resolve("tests/new.rs") }));
});

test("count real cases across targets, separating unavailable engines from successful tests", () => {
  const output = [
    "skipped: LibreOffice not found",
    "test result: ok. 4 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out",
    "test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out",
  ].join("\n");
  assert.deepEqual(counts("cargo", output), { passed: 5, failed: 1, ignored: 1, unavailable: 1 });
  assert.deepEqual(counts("node", "# pass 2\n# fail 1\n# skipped 1\n# cancelled 1\n# todo 2"),
    { passed: 2, failed: 1, ignored: 3, unavailable: 1 });
  assert.deepEqual(counts("vitest", "Test Files  3 passed\n Tests  1 failed | 7 passed | 2 skipped (10)"),
    { passed: 7, failed: 1, ignored: 2, unavailable: 0 });
  assert.equal(counts("vitest", "No test files found").passed, 0);
});
