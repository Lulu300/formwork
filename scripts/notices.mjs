// Writes THIRD_PARTY_NOTICES.txt, the licences of the third-party code inside Formwork's
// programs, which every installer ships beside them: the code and fonts copied into this
// repository (THIRD_PARTY.md), every Rust crate the CLI and the app link on the four
// targets Formwork ships (cargo about, about.toml), and every npm package the app's window
// bundles (the packages its built code comes from, by its source maps, and its
// dependencies, such as the fonts).
//
// The file is committed: run this script after a dependency change. CI runs it with
// `--check`, which fails when the committed file differs from the one it would write.
//
// Usage: node scripts/notices.mjs [--check]
// Needs: cargo-about 0.9 (on PATH, or its path in CARGO_ABOUT), Node and npm, and the app's
// npm packages (`npm ci` in app/). Downloads the crates (`cargo fetch`), the licence files
// that about.toml clarifies from the crates' git commits, and, through npx, the npm licence
// tool. Builds the front end with source maps in app/build.

import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const app = path.join(root, "app");
const notices = path.join(root, "THIRD_PARTY_NOTICES.txt");
const licenseChecker = "license-checker-rseidelsohn@5.0.1";
const rule = "=".repeat(80);
const thinRule = "-".repeat(80);

/** Runs `program` in `cwd` and returns what it prints. */
function run(program, args, cwd = root) {
  return execFileSync(program, args, {
    cwd,
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
    stdio: ["ignore", "pipe", "inherit"],
  });
}

/**
 * Like `run`, but fails when the program warns on stderr: cargo about warns, and exits 0,
 * when a clarification of about.toml could not be fetched or validated, which would leave
 * a licence text out of the file.
 */
function runStrict(program, args) {
  const result = spawnSync(program, args, { cwd: root, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
  if (result.error) throw result.error;
  process.stderr.write(result.stderr);
  if (result.status !== 0) throw new Error(`${program} failed (exit ${result.status})`);
  const warning = result.stderr.split("\n").find((line) => /warn/i.test(line) && /clarif/i.test(line));
  if (warning) throw new Error(`${program} could not use a clarification: ${warning.trim()}`);
  return result.stdout;
}

/** A section of the file: a title between rules, then its text. */
function section(title, text) {
  return `${rule}\n${title}\n${rule}\n\n${text.trim()}\n`;
}

/** A licence text, trimmed and with LF line ends. */
function clean(text) {
  return text
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((line) => line.trimEnd())
    .join("\n")
    .trim();
}

/** The licences of the code copied into the repository, in its own files. */
function copiedCode() {
  const fonts = fs
    .readdirSync(path.join(root, "assets/fonts"))
    .sort()
    .map((family) => `assets/fonts/${family}/OFL.txt`)
    .filter((file) => fs.existsSync(path.join(root, file)));
  const files = [
    "THIRD_PARTY.md",
    "crates/math/NOTICE",
    "crates/math/LICENSE",
    "crates/mermaid/fonts/LICENSE",
    ...fonts,
  ];
  return files
    .map((file) => `${thinRule}\n${file}\n${thinRule}\n\n${clean(fs.readFileSync(path.join(root, file), "utf8"))}\n`)
    .join("\n");
}

/**
 * The crates.io crates and their licences, as cargo about finds them; Formwork's own crates
 * are left out. Crates whose licence texts differ only in blanks share one copy.
 */
function rustCrates() {
  run("cargo", ["fetch", "--locked"]);
  const about = process.env.CARGO_ABOUT || "cargo-about";
  const report = JSON.parse(runStrict(about, ["generate", "--workspace", "--locked", "-c", "about.toml", "--format", "json"]));
  const groups = new Map();
  for (const license of report.licenses) {
    const text = clean(license.text);
    const key = `${license.id}\n${text.replace(/\s+/g, " ")}`;
    const group = groups.get(key) ?? { name: license.name, id: license.id, text, crates: new Set() };
    for (const { crate } of license.used_by) {
      if (crate.source) group.crates.add(`${crate.name} ${crate.version}`);
    }
    groups.set(key, group);
  }
  return [...groups.values()]
    .filter((group) => group.crates.size > 0)
    .map((group) => {
      const crates = [...group.crates].sort().map((name) => `  ${name}`);
      return `${thinRule}\n${group.name} (${group.id}), used by:\n${crates.join("\n")}\n\n${group.text}\n`;
    })
    .join("\n");
}

/** The name of the npm package a path inside node_modules belongs to. */
function packageOf(source) {
  const rest = source.slice(source.lastIndexOf("node_modules/") + "node_modules/".length);
  const parts = rest.split("/");
  return parts[0].startsWith("@") ? `${parts[0]}/${parts[1]}` : parts[0];
}

/** The files of `dir` and its folders. */
function walk(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const file = path.join(dir, entry.name);
    return entry.isDirectory() ? walk(file) : [file];
  });
}

/** The npm packages the app's window bundles: its built code's sources, and its dependencies. */
function bundledPackages() {
  run("npx", ["vite", "build", "--sourcemap", "true", "--logLevel", "error"], app);
  const names = new Set(Object.keys(JSON.parse(fs.readFileSync(path.join(app, "package.json"), "utf8")).dependencies));
  for (const file of walk(path.join(app, "build")).filter((file) => file.endsWith(".map"))) {
    for (const source of JSON.parse(fs.readFileSync(file, "utf8")).sources) {
      if (source.includes("node_modules/")) names.add(packageOf(source));
    }
  }
  return [...names].sort();
}

/** The bundled npm packages, each with its licence and the text of its licence files. */
function npmPackages() {
  const names = bundledPackages();
  const report = JSON.parse(
    run("npx", ["--yes", licenseChecker, "--json", "--includePackages", names.join(";")], app),
  );
  const found = Object.entries(report).sort(([a], [b]) => (a < b ? -1 : 1));
  const missing = names.filter((name) => !found.some(([id]) => id.startsWith(`${name}@`)));
  if (missing.length > 0) throw new Error(`no licence found for the npm packages ${missing.join(", ")}`);
  return found
    .map(([id, info]) => {
      // Every licence file: the tool picks one, sometimes a README, and some packages ship
      // one file per licence of a choice (LICENSE_MIT, LICENSE_APACHE-2.0).
      const files = fs
        .readdirSync(info.path)
        .filter((file) => /^(licen[cs]e|copying|notice)/i.test(file))
        .sort();
      if (files.length === 0) throw new Error(`the npm package ${id} has no licence file`);
      const texts = files.map((file) => clean(fs.readFileSync(path.join(info.path, file), "utf8")));
      const source = info.repository ? ` (${info.repository})` : "";
      return `${thinRule}\n${id}${source}: ${info.licenses}\n\n${texts.join(`\n\n${thinRule}\n\n`)}\n`;
    })
    .join("\n");
}

const text = [
  `Formwork third-party notices\n\nFormwork is licensed under MIT OR Apache-2.0 (LICENSE-MIT and LICENSE-APACHE in its\nsource code). Its programs contain the third-party code below, each part under its own\nlicence. This file is generated by scripts/notices.mjs.\n`,
  section("Code and fonts copied into Formwork", copiedCode()),
  section("Rust crates linked into the formwork command and the Formwork app", rustCrates()),
  section("npm packages bundled into the Formwork app's window", npmPackages()),
].join("\n");

if (process.argv.includes("--check")) {
  const committed = fs.existsSync(notices) ? fs.readFileSync(notices, "utf8") : "";
  if (committed !== text) {
    console.error("THIRD_PARTY_NOTICES.txt is out of date: run node scripts/notices.mjs and commit it");
    process.exit(1);
  }
  console.log("THIRD_PARTY_NOTICES.txt is up to date");
} else {
  fs.writeFileSync(notices, text);
  console.log(`wrote ${path.relative(root, notices)} (${Math.round(text.length / 1024)} KiB)`);
}
