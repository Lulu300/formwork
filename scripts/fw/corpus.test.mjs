import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { appendFileSync, chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync,
  symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { setTimeout } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { crc32 } from "node:zlib";

// WP-164a: the corpus scripts account for every document. WP-164b: a shared corpus is
// sealed, checked before and after each check reads it, and rejected when partial, made at
// another revision or changed. These tests use synthetic archives, logs and stand-ins for
// cargo and soffice; no conversion runs, no schema is downloaded and no private sample is read.

const root = fileURLToPath(new URL("../..", import.meta.url));
const convert = join(root, "scripts/convert-fixtures.sh");
const schema = join(root, "scripts/schema-check.sh");
const libreoffice = join(root, "scripts/libreoffice-check.sh");
const unix = { skip: process.platform === "win32" && "Requires a POSIX host" };
const tools = ["unzip", "xmllint", "xsltproc", "curl"];
const withTools = {
  skip: (process.platform === "win32" || tools.some(tool => spawnSync(tool, ["--version"]).error))
    && "Requires a POSIX host with unzip, xmllint, xsltproc and curl",
};

/** A private folder, removed after the test even when a sealed corpus made it read-only. */
function scratch(t) {
  const dir = mkdtempSync(join(tmpdir(), "formwork-corpus-"));
  t.after(() => {
    spawnSync("chmod", ["-R", "u+w", dir]);
    rmSync(dir, { recursive: true, force: true });
  });
  return dir;
}

/** A ZIP with stored entries, enough for `unzip` to list and test. */
function zip(entries) {
  const locals = [];
  const central = [];
  let offset = 0;
  for (const [name, text] of Object.entries(entries)) {
    const path = Buffer.from(name);
    const data = Buffer.from(text);
    const header = Buffer.alloc(30);
    header.writeUInt32LE(0x04034b50, 0);
    header.writeUInt16LE(10, 4);
    header.writeUInt32LE(crc32(data), 14);
    header.writeUInt32LE(data.length, 18);
    header.writeUInt32LE(data.length, 22);
    header.writeUInt16LE(path.length, 26);
    const entry = Buffer.concat([header, path, data]);
    const index = Buffer.alloc(46);
    index.writeUInt32LE(0x02014b50, 0);
    index.writeUInt16LE(10, 4);
    index.writeUInt16LE(10, 6);
    index.writeUInt32LE(crc32(data), 16);
    index.writeUInt32LE(data.length, 20);
    index.writeUInt32LE(data.length, 24);
    index.writeUInt16LE(path.length, 28);
    index.writeUInt32LE(offset, 42);
    central.push(Buffer.concat([index, path]));
    locals.push(entry);
    offset += entry.length;
  }
  const directory = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(central.length, 8);
  end.writeUInt16LE(central.length, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...locals, directory, end]);
}

const valid = zip({ "word/document.xml": "<w:document/>", "[Content_Types].xml": "<Types/>" });

/** Runs `body` with the functions of convert-fixtures.sh loaded. */
function bash(body, env = process.env) {
  return spawnSync("bash", ["-c", `set -euo pipefail\nsource "$1"\n${body}`, "bash", convert], { encoding: "utf8", env });
}

/**
 * A corpus of synthetic documents sealed at the current revision, as `--corpus` leaves it,
 * with the other files a producer writes beside them (`others`, by relative path).
 */
function sealedCorpus(t, documents, others = {}) {
  const folder = join(scratch(t), "corpus");
  mkdirSync(folder);
  for (const [name, bytes] of Object.entries(documents)) writeFileSync(join(folder, `${name}.docx`), bytes);
  for (const [path, text] of Object.entries(others)) {
    mkdirSync(join(folder, path, ".."), { recursive: true });
    writeFileSync(join(folder, path), text);
  }
  const sealed = bash(`seal_corpus ${JSON.stringify(folder)} "$(corpus_revision)"`);
  assert.equal(sealed.status, 0, sealed.stderr);
  return folder;
}

/** Makes <path> writable again, as root could write it anyway. */
function writable(path) {
  chmodSync(path, 0o755);
  return path;
}

/**
 * The script and environment of a LibreOffice check of <corpus> with <jobs> workers, a stand-in
 * soffice that behaves as <mode> says, and its own temp folder.
 */
function libreofficeSetup(t, corpus, mode, jobs) {
  const dir = scratch(t);
  const soffice = join(dir, "soffice");
  writeFileSync(soffice, `#!/usr/bin/env bash
# Stands in for soffice -env:UserInstallation=file://<profile> --convert-to pdf --outdir <out> <docx>.
profile=\${1#*file://}
while [[ $# -gt 1 ]]; do [[ $1 == --outdir ]] && out=$2; shift; done
name=$(basename "$1" .docx)
# A second soffice in a used profile hands its document over and writes no PDF.
mkdir -p "$profile" && mkdir "$profile/in-use" || exit 9
case "$FAKE_SOFFICE:$name" in
  halfway:second) exit 1 ;;
  tamper:first) chmod u+w "$1"; echo changed >>"$1" ;;
  slow:second|interrupted:*) echo $$ >"$STARTED/$name"; exec sleep 60 ;;
  lost:second)
    worker=$PPID
    command -v timeout >/dev/null && worker=$(ps -o ppid= -p "$PPID")
    kill -KILL $worker
    exit 1 ;;
  together:*)
    # Ends only when a second conversion runs beside this one.
    : >"$STARTED/$name"
    until [[ $(ls "$STARTED" | wc -l) -ge 2 ]]; do sleep 0.05; done ;;
esac
echo %PDF >"$out/$name.pdf"
rmdir "$profile/in-use"
`, { mode: 0o755 });
  const [temp, started] = ["temp", "started"].map(name => join(dir, name));
  mkdirSync(temp);
  mkdirSync(started);
  return { temp, started, env: { ...process.env, FORMWORK_CORPUS: corpus, SOFFICE: soffice, FAKE_SOFFICE: mode,
    STARTED: started, TMPDIR: temp, LIBREOFFICE_JOBS: String(jobs),
    LIBREOFFICE_TIMEOUT: mode === "slow" ? "2" : "30" } };
}

/** Runs the LibreOffice check of libreofficeSetup to its end. */
function libreofficeCheck(t, corpus, mode, jobs = 2) {
  const { env, temp } = libreofficeSetup(t, corpus, mode, jobs);
  const result = spawnSync("bash", [libreoffice], { encoding: "utf8", env });
  return { ...result, leftovers: readdirSync(temp) };
}

test("an invalid archive among valid documents fails and is named", withTools, t => {
  const folder = scratch(t);
  writeFileSync(join(folder, "good-one.docx"), valid);
  writeFileSync(join(folder, "good-two.docx"), valid);
  writeFileSync(join(folder, "broken-archive.docx"), "not a zip at all");
  const result = bash(`verify_archives ${JSON.stringify(folder)}`);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /^FAIL broken-archive: not a readable ZIP archive$/m);
  assert.doesNotMatch(result.stderr, /good-/);
});

test("an archive without its main part fails and is named", withTools, t => {
  const folder = scratch(t);
  writeFileSync(join(folder, "good.docx"), valid);
  writeFileSync(join(folder, "no-main-part.docx"), zip({ "word/styles.xml": "<w:styles/>" }));
  const result = bash(`verify_archives ${JSON.stringify(folder)}`);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /^FAIL no-main-part: the archive has no word\/document\.xml$/m);
  assert.doesNotMatch(result.stderr, /good/);
});

test("an empty corpus fails", withTools, t => {
  const result = bash(`verify_archives ${JSON.stringify(scratch(t))}`);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /^FAIL corpus: no document in /m);
});

test("a duplicate synthetic output name fails and is named", unix, t => {
  const folder = scratch(t);
  const stage = scratch(t);
  writeFileSync(join(folder, "same-name.docx"), valid);
  writeFileSync(join(folder, "other.docx"), valid);
  writeFileSync(join(stage, "same-name.docx"), valid);
  writeFileSync(join(stage, "fresh.docx"), valid);
  const merged = bash(`merge_stage ${JSON.stringify(stage)} ${JSON.stringify(folder)}`);
  assert.notEqual(merged.status, 0);
  assert.match(merged.stderr, /^FAIL same-name: duplicate output name/m);
  const claimed = bash(`claim_output ${JSON.stringify(folder)} other`);
  assert.notEqual(claimed.status, 0);
  assert.match(claimed.stderr, /^FAIL other: duplicate output name/m);
  assert.equal(bash(`claim_output ${JSON.stringify(folder)} new-name`).status, 0);
});

test("a torture filter that selects no test, or prints no selection, fails", unix, t => {
  const dir = scratch(t);
  const log = (name, text) => {
    writeFileSync(join(dir, name), text);
    return bash(`require_tests_ran ${JSON.stringify(join(dir, name))}`);
  };
  const none = log("none.log", "running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored\n");
  assert.notEqual(none.status, 0);
  assert.match(none.stderr, /^FAIL torture corpus: the test filter ran no test$/m);
  const silent = log("silent.log", "test result: ok. 1 passed; 0 failed\n");
  assert.match(silent.stderr, /no selection line/);
  assert.notEqual(silent.status, 0);
  const good = log("good.log", "torture corpus: 86 documents, 2 known failures still failing, 0 failures\ntest result: ok. 1 passed; 0 failed\n");
  assert.equal(good.status, 0, good.stderr);
  assert.match(good.stdout, /^torture corpus: 86 documents/m);
});

test("torture exports: known exclusions are listed, a missing output is named", unix, t => {
  const corpus = scratch(t);
  const folder = scratch(t);
  for (const name of ["alpha", "beta", "gamma"]) writeFileSync(join(corpus, `${name}.md`), "x");
  writeFileSync(join(corpus, "README.md"), "x");
  writeFileSync(join(corpus, "alpha.default.md"), "x");
  writeFileSync(join(corpus, "beta.expect"), "known: libreoffice@torture LAY-01 renders badly\n");
  writeFileSync(join(corpus, "delta.md"), "x");
  writeFileSync(join(corpus, "delta.expect"), "convert-error: missing required fields: title\n");
  for (const output of ["alpha-default", "alpha-torture", "beta-default", "gamma-default"]) {
    writeFileSync(join(folder, `torture-${output}.docx`), valid);
  }
  const check = () => bash(`check_torture_exports ${JSON.stringify(folder)} ${JSON.stringify(corpus)}`);
  const missing = check();
  assert.notEqual(missing.status, 0);
  assert.match(missing.stderr, /^FAIL torture-gamma-torture: no output and no expected failure in gamma\.expect$/m);
  assert.doesNotMatch(missing.stderr, /beta|alpha/);
  assert.match(missing.stdout, /^Excluded by an expected failure: torture-beta-torture$/m);
  assert.match(missing.stdout, /4 documents x 2 profiles: 4 exported, 3 excluded/);
  writeFileSync(join(folder, "torture-gamma-torture.docx"), valid);
  assert.equal(check().status, 0);
  const empty = bash(`check_torture_exports ${JSON.stringify(folder)} ${JSON.stringify(scratch(t))}`);
  assert.match(empty.stderr, /^FAIL torture corpus: no document in /m);
});

test("the conversion script keeps its standalone usage", unix, () => {
  const result = spawnSync("bash", [convert], { encoding: "utf8" });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /usage: scripts\/convert-fixtures\.sh <folder>/);
});

test("a failing example stops the conversion, and an unknown fixture fails by name without any example", unix, t => {
  const dir = scratch(t);
  // Builds succeed and examples fail.
  writeFileSync(join(dir, "cargo"), "#!/bin/sh\n[ \"$1\" = build ]\n", { mode: 0o755 });
  const run = (...names) => spawnSync("bash", [convert, join(dir, "out"), ...names], {
    encoding: "utf8", env: { ...process.env, PATH: `${dir}:${process.env.PATH}` },
  });
  const example = run();
  assert.notEqual(example.status, 0);
  assert.doesNotMatch(example.stdout, /Converting|Building/);
  const unknown = run("no-such-fixture");
  assert.notEqual(unknown.status, 0);
  assert.match(unknown.stderr, /^FAIL no-such-fixture: no fixture at tests\/fixtures\/\*\/no-such-fixture\/input\.md$/m);
  assert.match(unknown.stdout, /^Building/m);
});

test("the schema check stops on an incomplete corpus before reading any schema", withTools, t => {
  const folder = sealedCorpus(t, {
    "valid-document": valid,
    "corrupt-document": "not a zip",
    "headless-document": zip({ "word/styles.xml": "<w:styles/>" }),
  });
  const result = spawnSync("bash", [schema], {
    encoding: "utf8",
    env: { ...process.env, FORMWORK_CORPUS: folder },
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /^FAIL corrupt-document: not a readable ZIP archive$/m);
  assert.match(result.stderr, /^FAIL headless-document: the archive has no word\/document\.xml$/m);
  assert.doesNotMatch(result.stderr, /valid-document/);
  assert.doesNotMatch(result.stdout, /Downloading/);
});

test("a sealed corpus is read-only and rejects another revision or profile and changed, missing or added files", unix, t => {
  const folder = sealedCorpus(t, { first: valid, second: valid, third: valid }, { "profiles/p/profile.yaml": "id: p" });
  const verify = env => bash(`verify_corpus ${JSON.stringify(folder)}`, { ...process.env, ...env });
  assert.equal(verify().status, 0, verify().stderr);
  // Root writes a read-only file anyway: the digests are what the checks rely on.
  if (process.getuid?.() !== 0) assert.throws(() => writeFileSync(join(folder, "first.docx"), "x"), /EACCES/);

  const profile = verify({ FORMWORK_CARGO_PROFILE: "other" });
  assert.notEqual(profile.status, 0);
  assert.match(profile.stderr, /^FAIL corpus: made with the cargo profile release, not other$/m);

  const seal = writable(join(folder, "formwork-corpus.seal"));
  const text = readFileSync(seal, "utf8");
  writeFileSync(seal, text.replace(/^revision .*$/m, "revision 0000000000000000000000000000000000000000"));
  const revision = verify();
  assert.notEqual(revision.status, 0);
  assert.match(revision.stderr, /^FAIL corpus: made at revision 0{40}, not at the checked-out [0-9a-f]{40}/m);
  writeFileSync(seal, text);
  assert.equal(verify().status, 0);

  writable(folder);
  appendFileSync(writable(join(folder, "first.docx")), "tampered");
  rmSync(join(folder, "second.docx"));
  writeFileSync(join(folder, "added.docx"), valid);
  writeFileSync(join(folder, "notes.txt"), "x");
  writeFileSync(writable(join(folder, "profiles/p/profile.yaml")), "id: changed");
  symlinkSync("first.docx", join(folder, "link.docx"));
  const changed = verify();
  assert.notEqual(changed.status, 0);
  assert.match(changed.stderr, /^FAIL first: changed since the corpus was sealed$/m);
  assert.match(changed.stderr, /^FAIL second: missing from the sealed corpus$/m);
  assert.match(changed.stderr, /^FAIL added: not in the sealed corpus$/m);
  assert.match(changed.stderr, /^FAIL notes\.txt: not in the sealed corpus$/m);
  assert.match(changed.stderr, /^FAIL profiles\/p\/profile\.yaml: changed since the corpus was sealed$/m);
  assert.match(changed.stderr, /^FAIL link\.docx: not in the sealed corpus$/m);
  assert.doesNotMatch(changed.stderr, /third/);

  rmSync(seal);
  const unsealed = verify();
  assert.notEqual(unsealed.status, 0);
  assert.match(unsealed.stderr, /^FAIL corpus: .* has no seal: a partial generation/m);
});

test("a generation that fails halfway leaves its documents unsealed, and a used folder is refused", unix, t => {
  const dir = scratch(t);
  const bin = join(dir, "bin");
  mkdirSync(bin);
  writeFileSync(join(dir, "synthetic.docx"), valid);
  // Builds succeed and each example writes a document; the torture test fails.
  writeFileSync(join(bin, "cargo"), `#!/usr/bin/env bash
case $1 in
  build) exit 0 ;;
  run) for last; do :; done; cp "$SYNTHETIC_DOCX" "$last/synthetic-$$.docx" ;;
  *) exit 1 ;;
esac
`, { mode: 0o755 });
  const folder = join(dir, "corpus");
  const run = () => spawnSync("bash", [convert, "--corpus", folder], {
    encoding: "utf8",
    env: {
      ...process.env,
      PATH: `${bin}:${process.env.PATH}`,
      FORMWORK_CARGO_PROFILE: "synthetic",
      SYNTHETIC_DOCX: join(dir, "synthetic.docx"),
    },
  });
  const partial = run();
  assert.notEqual(partial.status, 0);
  assert.match(partial.stderr, /^Shared corpus: the generation failed; the corpus is not sealed\.$/m);
  const written = readdirSync(folder);
  assert.equal(written.filter(name => name.startsWith("synthetic-")).length, 4);
  assert.ok(!existsSync(join(folder, "formwork-corpus.seal")));
  const rejected = spawnSync("bash", [libreoffice], {
    encoding: "utf8",
    env: { ...process.env, FORMWORK_CORPUS: folder, SOFFICE: "/bin/false" },
  });
  assert.equal(rejected.status, 1);
  assert.match(rejected.stderr, /has no seal: a partial generation/);
  assert.match(rejected.stderr, /is rejected; nothing was checked/);

  const used = run();
  assert.notEqual(used.status, 0);
  assert.match(used.stderr, /^FAIL corpus: .* is not empty$/m);
  assert.deepEqual(readdirSync(folder).sort(), written.sort());
});

test("a check failing halfway removes its work and leaves the corpus intact; one that changes it fails", unix, t => {
  const corpus = sealedCorpus(t, { first: valid, second: valid, third: valid });
  const halfway = libreofficeCheck(t, corpus, "halfway");
  assert.equal(halfway.status, 1);
  assert.match(halfway.stdout, /^Shared corpus: 3 sealed documents in /m);
  assert.match(halfway.stderr, /^FAIL second: soffice exited with 1$/m);
  assert.match(halfway.stdout, /^LibreOffice opened 2 of 3 documents with 2 workers; 1 failures\.$/m);
  assert.match(halfway.stdout, /^LibreOffice check: \d+ s, \d+ KiB in its work folder\.$/m);
  assert.deepEqual(halfway.leftovers, []);
  assert.equal(bash(`verify_corpus ${JSON.stringify(corpus)}`).status, 0);

  const tamper = libreofficeCheck(t, corpus, "tamper");
  assert.equal(tamper.status, 1);
  assert.match(tamper.stdout, /^LibreOffice opened 3 of 3 documents with 2 workers; 0 failures\.$/m);
  assert.match(tamper.stderr, /^FAIL first: changed since the corpus was sealed$/m);
  assert.match(tamper.stderr, /^LibreOffice check: the shared corpus changed during the check\.$/m);
  assert.deepEqual(tamper.leftovers, []);
});

test("the workers run side by side, each document once and each worker in its own profile", unix, t => {
  const documents = Object.fromEntries(["first", "second", "third", "fourth", "fifth"].map(name => [name, valid]));
  const result = libreofficeCheck(t, sealedCorpus(t, documents), "together");
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /^LibreOffice opened 5 of 5 documents with 2 workers; 0 failures\.$/m);
  for (const jobs of ["0", "many"]) {
    const wrong = libreofficeCheck(t, "unused", "together", jobs);
    assert.equal(wrong.status, 1);
    assert.match(wrong.stderr, /LIBREOFFICE_JOBS is not a number of workers/);
  }
});

test("a document that times out or loses its worker fails by name, and the others are still opened", unix, t => {
  const corpus = sealedCorpus(t, { first: valid, second: valid, third: valid });
  for (const [mode, problem] of [["slow", "soffice timed out after 2 s"], ["lost", "no result: its worker stopped"]]) {
    const result = libreofficeCheck(t, corpus, mode);
    assert.equal(result.status, 1, mode);
    assert.deepEqual(result.stderr.match(/^FAIL .*$/gm), ["FAIL second: " + problem]);
    assert.match(result.stdout, /^LibreOffice opened 2 of 3 documents with 2 workers; 1 failures\.$/m);
    assert.deepEqual(result.leftovers, []);
  }
});

// Ctrl-C and a closed terminal signal the whole process group: the script and its workers at once.
for (const [signal, code, group] of [["SIGTERM", 143, false], ["SIGTERM", 143, true], ["SIGINT", 130, true],
  ["SIGHUP", 129, true]]) {
  const target = signal + " to " + (group ? "its process group" : "the script");
  test("a check interrupted by " + target + " fails, stops every LibreOffice and removes its work", unix, async t => {
    const corpus = sealedCorpus(t, { first: valid, second: valid, third: valid });
    const { env, temp, started } = libreofficeSetup(t, corpus, "interrupted", 2);
    const running = () => readdirSync(started).map(name => Number(readFileSync(join(started, name), "utf8")))
      .filter(pid => pid && spawnSync("kill", ["-0", String(pid)]).status === 0);
    // `detached` gives the check a process group of its own.
    const check = spawn("bash", [libreoffice], { env, stdio: "ignore", detached: true });
    const ended = once(check, "exit");
    try {
      while (running().length < 2) {
        assert.equal(check.exitCode, null, "the check ended by itself");
        await setTimeout(20);
      }
      process.kill(group ? -check.pid : check.pid, signal);
      assert.deepEqual(await ended, [code, null]);
      assert.deepEqual(running(), [], "a LibreOffice still runs");
    } finally {
      for (const pid of running()) process.kill(pid, "SIGKILL");
    }
    assert.deepEqual(readdirSync(temp), []);
    assert.equal(readdirSync(started).length, 2, "a worker took another document");
    assert.equal(bash(`verify_corpus ${JSON.stringify(corpus)}`).status, 0);
  });
}
