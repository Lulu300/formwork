import assert from "node:assert/strict";
import { execFile, execFileSync, spawnSync } from "node:child_process";
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import {
  appendFileSync, chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync,
  readFileSync, renameSync, rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

// The release preflight (docs/RELEASE.md, "Check the release folder") on synthetic packages,
// signed with a key made for each run. Nothing here installs, tags or publishes: `gh` is a
// mock that records its calls.

const version = "9.8.7";
const sha = data => createHash("sha256").update(data).digest("hex");
// The release files, written out here rather than read from package-paths.sh.
const packageNames = named => [`Formwork-${named}-macos-universal.pkg`, `Formwork-${named}-windows-x64-setup.exe`,
  `formwork_${named}_amd64.deb`, `Formwork-${named}-linux-x86_64.AppImage`, `formwork-${named}-linux-x64.tar.gz`];
const packages = packageNames(version);
const [, setup, deb, appimage, cli] = packages;
const macUpdate = `Formwork-${version}-macos-universal.app.tar.gz`;
const updates = [macUpdate, setup, deb, appimage];
const routes = {
  "darwin-aarch64": macUpdate, "darwin-x86_64": macUpdate, "windows-x86_64": setup,
  "linux-x86_64": deb, "linux-x86_64-deb": deb, "linux-x86_64-appimage": appimage,
};
const runs = ["ci-linux", "ci-macos", "ci-windows", "package-macos", "package-windows", "package-linux",
  "word-macos", "word-windows"];
const download = `https://github.com/Lulu300/formwork/releases/download/v${version}/`;
const scripts = ["release-preflight.sh", "publish-github-release.sh", "write-latest-json.sh", "package-paths.sh",
  "changelog-entry.awk"];

// The scripts need bash, git and Node, as every runner has them.
const options = { skip: process.platform === "win32" && "Requires a POSIX host" };

/** A disposable minisign key pair, with its public key as tauri.conf.json holds it. */
function keyPair(id = randomBytes(8)) {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const raw = Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url");
  const text = "untrusted comment: minisign public key: " + id.toString("hex").toUpperCase() + "\n" +
    Buffer.concat([Buffer.from("Ed"), id, raw]).toString("base64") + "\n";
  return { id, privateKey, pubkey: Buffer.from(text).toString("base64") };
}

/** A .sig file as the Tauri signer writes it: base64 of a prehashed minisign signature. */
function signature(key, data, comment) {
  const signed = sign(null, createHash("blake2b512").update(data).digest(), key.privateKey);
  const global = sign(null, Buffer.concat([signed, Buffer.from(comment)]), key.privateKey);
  const text = "untrusted comment: signature from tauri secret key\n" +
    Buffer.concat([Buffer.from("ED"), key.id, signed]).toString("base64") + "\n" +
    "trusted comment: " + comment + "\n" + global.toString("base64") + "\n";
  return Buffer.from(text).toString("base64");
}
const comment = (file, named = version) => `timestamp:1781000000\tfile:${file}\tversion:${named}`;

/**
 * A synthetic checkout holding the release scripts, with the release source (version bump)
 * and the dated CHANGELOG on top, and a complete release folder with its evidence.
 */
function release(t) {
  const dir = mkdtempSync(join(tmpdir(), "formwork-release-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const repo = join(dir, "repo");
  const folder = join(dir, "folder");
  const bin = join(dir, "bin");
  const log = join(dir, "gh.log");
  for (const path of [join(repo, "scripts"), join(repo, "app/src-tauri"), folder, bin, join(dir, "gh")]) {
    mkdirSync(path, { recursive: true });
  }
  for (const name of scripts) {
    copyFileSync(join("scripts", name), join(repo, "scripts", name));
    chmodSync(join(repo, "scripts", name), 0o755);
  }
  // A mock publisher: it records each call and answers as GitHub would for a new release.
  writeFileSync(join(bin, "gh"), "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FORMWORK_GH_LOG\"\n" +
    "[ \"$1 $2\" != 'release view' ]\n", { mode: 0o755 });
  // jq and openssl fail and leave a line in the same log: the scripts must not need them.
  for (const tool of ["jq", "openssl"]) {
    writeFileSync(join(bin, tool), `#!/bin/sh\necho ${tool} >> "$FORMWORK_GH_LOG"\nexit 127\n`, { mode: 0o755 });
  }
  const env = {
    ...process.env, PATH: bin + ":" + process.env.PATH, FORMWORK_GH_LOG: log, GH_CONFIG_DIR: join(dir, "gh"),
    GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1", GIT_AUTHOR_NAME: "Formwork test",
    GIT_AUTHOR_EMAIL: "test@example.invalid", GIT_COMMITTER_NAME: "Formwork test",
    GIT_COMMITTER_EMAIL: "test@example.invalid",
  };
  for (const name of ["GH_TOKEN", "GITHUB_TOKEN", "GH_ENTERPRISE_TOKEN", "GH_HOST"]) delete env[name];
  const git = (...args) => execFileSync("git", ["-c", "init.defaultBranch=main", ...args],
    { cwd: repo, env, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
  const commit = message => {
    git("add", "-A");
    git("commit", "-q", "-m", message);
    return git("rev-parse", "HEAD");
  };

  const key = keyPair();
  const write = (path, text) => writeFileSync(join(repo, path), text);
  const changelog = date => `# Changelog\n\n## [${version}] - ${date}\n\n### Added\n\n- A synthetic release.\n\n` +
    "## [9.8.6] - 2026-01-01\n\n- An older one.\n";
  const cargo = named => `[workspace]\nmembers = []\n\n[workspace.package]\nversion = "${named}"\n`;
  write("app/src-tauri/tauri.conf.json", JSON.stringify({ plugins: { updater: { pubkey: key.pubkey } } }));
  write("Cargo.toml", cargo("9.8.6"));
  write("CHANGELOG.md", changelog("unreleased"));
  git("init", "-q");
  const older = commit("release: 9.8.6");
  write("Cargo.toml", cargo(version));
  const source = commit("release: " + version);
  write("CHANGELOG.md", changelog("2026-12-16"));
  commit(`docs: date the ${version} changelog`);

  for (const name of [...packages, macUpdate]) writeFileSync(join(folder, name), "synthetic " + name + "\n");
  for (const name of packages) {
    writeFileSync(join(folder, name + ".sha256"), sha(readFileSync(join(folder, name))) + "  " + name + "\n");
  }
  for (const name of updates) {
    writeFileSync(join(folder, name + ".sig"), signature(key, readFileSync(join(folder, name)), comment(name)));
  }
  const script = (name, ...args) => spawnSync("bash", [join(repo, "scripts", name), ...args],
    { cwd: dir, env, encoding: "utf8" });
  // The same, without blocking, so that the many failure cases run side by side.
  const started = (name, ...args) => new Promise(resolve => execFile("bash", [join(repo, "scripts", name), ...args],
    { cwd: dir, env }, (error, stdout, stderr) => resolve({ status: error ? error.code : 0, stdout, stderr })));
  const written = script("write-latest-json.sh", version, folder);
  assert.equal(written.status, 0, written.stderr);

  const record = { status: "pass", source, report: "synthetic run" };
  const evidence = {
    version, source,
    tests: Object.fromEntries(runs.map(run => [run, { ...record }])),
    installs: Object.fromEntries(packages.map(name =>
      [name, { ...record, sha256: sha(readFileSync(join(folder, name))) }])),
  };
  const evidencePath = join(dir, "evidence.json");
  const save = (value = evidence, path = evidencePath) => {
    writeFileSync(path, JSON.stringify(value));
    return path;
  };
  save();
  return {
    dir, repo, folder, key, evidence, evidencePath, save, git, commit, write, older, log, env, script,
    preflight: (...args) => script("release-preflight.sh", version, ...args),
    checks: (...args) => started("release-preflight.sh", version, ...args),
  };
}

/** A copy of the release folder, changed by `change`. */
function variant(fixture, name, change) {
  const copy = join(fixture.dir, "case-" + name);
  cpSync(fixture.folder, copy, { recursive: true });
  change(copy);
  return copy;
}
/** Starts every case side by side, then checks that each failed with its message and `final`. */
async function failures(cases, start, final) {
  const entries = Object.entries(cases);
  const results = await Promise.all(entries.map(([name, [change]]) => start(name.replaceAll(" ", "-"), change)));
  entries.forEach(([name, [, message]], i) => {
    assert.equal(results[i].status, 1, name + "\n" + results[i].stdout);
    assert.match(results[i].stderr, message, name);
    assert.match(results[i].stderr, final, name);
  });
}
const editJson = (path, change) => {
  const value = JSON.parse(readFileSync(path, "utf8"));
  change(value);
  writeFileSync(path, JSON.stringify(value));
};

test("a complete release folder of the 16 files the package rules name passes with its evidence", options, t => {
  const fixture = release(t);
  assert.equal(readdirSync(fixture.folder).length, 16);
  const latest = JSON.parse(readFileSync(join(fixture.folder, "latest.json"), "utf8"));
  assert.equal(latest.version, version);
  assert.deepEqual(Object.fromEntries(Object.entries(latest.platforms).map(([platform, { url }]) =>
    [platform, url.replace(download, "")])), routes);

  const alone = fixture.preflight(fixture.folder);
  assert.equal(alone.status, 0, alone.stderr);
  assert.match(alone.stdout, /16 files of Formwork 9\.8\.7/);
  assert.match(alone.stdout, /the folder alone was checked\. Do not publish yet\./);
  const full = fixture.preflight(fixture.folder, fixture.evidencePath);
  assert.equal(full.status, 0, full.stderr);
  assert.match(full.stdout, /Ready to publish\./);

  // The example of RELEASE.md names every record the preflight requires.
  const section = readFileSync("docs/RELEASE.md", "utf8").split("### Release evidence\n")[1];
  const example = JSON.parse(/```json\n([\s\S]*?)```/.exec(section)[1]);
  assert.deepEqual(Object.keys(example.tests), runs);
  assert.deepEqual(Object.keys(example.installs), packageNames(example.version));
  for (const entry of [...Object.values(example.tests), ...Object.values(example.installs)]) {
    assert.deepEqual(Object.keys(entry).filter(key => key !== "sha256"), ["status", "source", "report"]);
  }
});

test("missing, extra, mixed-version, altered, wrongly signed and wrongly routed files fail", options, async t => {
  const fixture = release(t);
  const resign = (folder, name, key, named = version) =>
    writeFileSync(join(folder, name + ".sig"), signature(key, readFileSync(join(folder, name)), comment(name, named)));
  const latest = (folder, change) => editJson(join(folder, "latest.json"), change);
  const cases = {
    "missing signature": [folder => rmSync(join(folder, appimage + ".sig")), /AppImage\.sig is missing/],
    "missing latest.json": [folder => rmSync(join(folder, "latest.json")), /latest\.json is missing/],
    "extra file": [folder => writeFileSync(join(folder, "notes.txt"), "x"), /unexpected file 'notes\.txt'/],
    "extra folder": [folder => mkdirSync(join(folder, "more")), /unexpected file 'more'/],
    "linked file": [folder => {
      renameSync(join(folder, cli), join(fixture.dir, "outside"));
      execFileSync("ln", ["-s", join(fixture.dir, "outside"), join(folder, cli)]);
    }, /'formwork-9\.8\.7-linux-x64\.tar\.gz' is not a regular file/],
    "package of another version": [folder => {
      for (const suffix of ["", ".sha256", ".sig"]) {
        renameSync(join(folder, deb + suffix), join(folder, "formwork_9.8.6_amd64.deb" + suffix));
      }
    }, /unexpected file 'formwork_9\.8\.6_amd64\.deb'[\s\S]*formwork_9\.8\.7_amd64\.deb is missing/],
    "signature bound to another version": [folder => resign(folder, deb, fixture.key, "9.8.6"),
      /amd64\.deb\.sig is not bound to 9\.8\.7/],
    "latest.json of another version": [folder => latest(folder, value => { value.version = "9.8.6"; }),
      /latest\.json names version 9\.8\.6/],
    "latest.json that is not JSON": [folder => writeFileSync(join(folder, "latest.json"), "{"),
      /latest\.json is not a JSON object with platforms/],
    "other notes": [folder => latest(folder, value => { value.notes = "Other notes."; }),
      /notes of latest\.json are not the CHANGELOG entry/],
    "altered package": [folder => appendFileSync(join(folder, cli), "x"), /linux-x64\.tar\.gz does not match/],
    "checksum line for another name": [folder => writeFileSync(join(folder, cli + ".sha256"),
      sha(readFileSync(join(folder, cli))) + "  other.tar.gz\n"), /tar\.gz\.sha256 is not one/],
    "altered update file": [folder => {
      appendFileSync(join(folder, setup), "x");
      writeFileSync(join(folder, setup + ".sha256"), sha(readFileSync(join(folder, setup))) + "  " + setup + "\n");
    }, /setup\.exe\.sig does not verify/],
    "altered trusted comment": [folder => {
      const text = Buffer.from(readFileSync(join(folder, macUpdate + ".sig"), "utf8"), "base64").toString()
        .replace("timestamp:1781000000", "timestamp:1781000001");
      writeFileSync(join(folder, macUpdate + ".sig"), Buffer.from(text).toString("base64"));
    }, /trusted comment of Formwork-9\.8\.7-macos-universal\.app\.tar\.gz\.sig does not verify/],
    "another key": [folder => resign(folder, appimage, keyPair()), /AppImage\.sig is signed by another key/],
    "another key with the same id": [folder => resign(folder, appimage, keyPair(fixture.key.id)),
      /AppImage\.sig does not verify/],
    "not a signature": [folder => writeFileSync(join(folder, deb + ".sig"), "bm90IGEgc2lnbmF0dXJl"),
      /amd64\.deb\.sig is not a prehashed minisign signature/],
    "macOS routed to Windows": [folder => latest(folder, value => {
      value.platforms["darwin-aarch64"] = value.platforms["windows-x86_64"];
    }), /routes darwin-aarch64 to ".*setup\.exe"/],
    "AppImage signature on the deb": [folder => latest(folder, value => {
      value.platforms["linux-x86_64-appimage"].signature = value.platforms["linux-x86_64-deb"].signature;
    }), /linux-x86_64-appimage signature of latest\.json is not/],
    "missing platform": [folder => latest(folder, value => { delete value.platforms["windows-x86_64"]; }),
      /latest\.json lists the platforms/],
    "extra platform": [folder => latest(folder, value => {
      value.platforms["linux-aarch64"] = value.platforms["linux-x86_64"];
    }), /latest\.json lists the platforms/],
  };
  await failures(cases, (name, change) => fixture.checks(variant(fixture, name, change), fixture.evidencePath),
    /problems in .*: do not publish it/);
});

test("a failed install, missing evidence or another release source blocks publication", options, async t => {
  const fixture = release(t);
  const cases = {
    "failed install": [value => { value.installs[deb].status = "fail"; }, /installs "formwork_9\.8\.7_amd64\.deb" is fail/],
    "no install": [value => { delete value.installs[appimage]; }, /installs "Formwork-9\.8\.7-linux-x86_64\.AppImage" is absent/],
    "install of another file": [value => { value.installs[setup].sha256 = sha("another build"); },
      /install of Formwork-9\.8\.7-windows-x64-setup\.exe was of another file/],
    "pending test": [value => { value.tests["word-windows"].status = "pending"; }, /tests "word-windows" is pending/],
    "test without report": [value => { delete value.tests["ci-macos"].report; }, /tests "ci-macos" names no report/],
    "test of another commit": [value => { value.tests["ci-linux"].source = fixture.older; },
      /tests "ci-linux" ran on another commit/],
    "older release source": [value => {
      value.source = fixture.older;
      for (const group of [value.tests, value.installs]) for (const entry of Object.values(group)) entry.source = fixture.older;
    }, /release source has version 9\.8\.6[\s\S]*changes more than CHANGELOG\.md/],
  };
  await failures(cases, (name, change) => {
    const value = structuredClone(fixture.evidence);
    change(value);
    return fixture.checks(fixture.folder, fixture.save(value, join(fixture.dir, name + ".json")));
  }, /problems in the evidence: do not publish/);

  // The tag, when it exists, is what is published: it may add only the dated CHANGELOG.
  fixture.write("Cargo.toml", readFileSync(join(fixture.repo, "Cargo.toml"), "utf8") + "# changed\n");
  fixture.commit("an unreviewed change");
  fixture.git("tag", "v" + version);
  const tagged = fixture.preflight(fixture.folder, fixture.evidencePath);
  assert.equal(tagged.status, 1);
  assert.match(tagged.stderr, /changes more than CHANGELOG\.md since the release source: Cargo\.toml/);
});

test("a publication rehearsal calls the mocked publisher zero times", options, t => {
  const fixture = release(t);
  const publish = (...args) => fixture.script("publish-github-release.sh", ...args);
  const calls = () => existsSync(fixture.log) ? readFileSync(fixture.log, "utf8").trim().split("\n") : [];
  const resolved = spawnSync("bash", ["-c", "command -v gh"], { env: fixture.env, encoding: "utf8" });
  assert.equal(resolved.stdout.trim(), join(fixture.dir, "bin", "gh"));

  const rehearsal = publish("--dry-run", version, fixture.folder, fixture.evidencePath);
  assert.equal(rehearsal.status, 0, rehearsal.stderr);
  assert.match(rehearsal.stdout, /Rehearsal: would create the release Formwork 9\.8\.7 from v9\.8\.7 .* 16 files/);
  assert.match(rehearsal.stdout, /A synthetic release\.[\s\S]*### SHA-256/);
  assert.deepEqual(calls(), []);

  const broken = variant(fixture, "broken", folder => rmSync(join(folder, deb + ".sig")));
  const refused = publish(version, broken, fixture.evidencePath);
  assert.equal(refused.status, 1);
  assert.match(refused.stderr, /preflight failed: nothing was published/);
  const failed = structuredClone(fixture.evidence);
  failed.installs[packages[0]].status = "fail";
  fixture.save(failed);
  assert.equal(publish("--dry-run", version, fixture.folder, fixture.evidencePath).status, 1);
  assert.equal(publish(version, fixture.folder, fixture.evidencePath).status, 1);
  assert.deepEqual(calls(), []);

  // The mock does receive the calls of a real publication, so the counts above are meaningful.
  fixture.save();
  const published = publish(version, fixture.folder, fixture.evidencePath);
  assert.equal(published.status, 0, published.stderr);
  assert.deepEqual(calls().map(call => call.split(" ").slice(0, 2).join(" ")),
    ["release view", "api repos/Lulu300/formwork/git/ref/tags/v9.8.7", "release create"]);
});
