import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { crc32 } from "node:zlib";

// WP-164a: the corpus scripts account for every document. These tests use synthetic
// archives and logs; no conversion runs, no schema is downloaded and no private sample is read.

const root = fileURLToPath(new URL("../..", import.meta.url));
const convert = join(root, "scripts/convert-fixtures.sh");
const schema = join(root, "scripts/schema-check.sh");
const unix = { skip: process.platform === "win32" && "Requires a POSIX host" };
const tools = ["unzip", "xmllint", "xsltproc", "curl"];
const withTools = {
  skip: (process.platform === "win32" || tools.some(tool => spawnSync(tool, ["--version"]).error))
    && "Requires a POSIX host with unzip, xmllint, xsltproc and curl",
};

function scratch(t) {
  const dir = mkdtempSync(join(tmpdir(), "formwork-corpus-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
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
function bash(body) {
  return spawnSync("bash", ["-c", `set -euo pipefail\nsource "$1"\n${body}`, "bash", convert], { encoding: "utf8" });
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

test("the schema check stops on an incomplete corpus before reading any schema", withTools, t => {
  const folder = scratch(t);
  writeFileSync(join(folder, "valid-document.docx"), valid);
  writeFileSync(join(folder, "corrupt-document.docx"), "not a zip");
  writeFileSync(join(folder, "headless-document.docx"), zip({ "word/styles.xml": "<w:styles/>" }));
  const result = spawnSync("bash", [schema], {
    encoding: "utf8",
    env: { ...process.env, FORMWORK_DOCX_FOLDER: folder },
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /^FAIL corrupt-document: not a readable ZIP archive$/m);
  assert.match(result.stderr, /^FAIL headless-document: the archive has no word\/document\.xml$/m);
  assert.doesNotMatch(result.stderr, /valid-document/);
  assert.doesNotMatch(result.stdout, /Downloading/);
});
