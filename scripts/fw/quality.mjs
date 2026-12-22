// Advisory comparison of committed source only. Limits:
// https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/QUALITY.md
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { extname } from "node:path/posix";

const block = 13;
const threshold = 10;
const identifier = /[A-Za-z_$][\w$]*/g;
const decoder = new TextDecoder("utf8", { fatal: true, ignoreBOM: true });

function git(args, input) {
  return execFileSync("git", ["--no-optional-locks", "--no-replace-objects", "--no-lazy-fetch", ...args],
    { input, maxBuffer: 64 * 1024 * 1024 });
}

function sourceKind(path, unavailable) {
  if (/(^|\/)(samples|vendor|vendored|third[-_]?party|node_modules|target|dist|build|gen|generated|__generated__|\.svelte-kit)\//i.test(path) ||
      /^crates\/math\//.test(path) || /[/.](generated|gen)\.[^.]+$|\.min\.js$|\.d\.ts$/i.test(path)) return;
  if (path === "fw") return "sh";
  const kind = extname(path).slice(1);
  if (/^(crates\/[^/]+|app\/src-tauri)\/.*\.rs$/.test(path) ||
      /^app\/(src\/.*\.(ts|svelte|js)|[^/]+\.config\.js)$/.test(path)) return kind;
  if (/^(scripts|app\/src-tauri\/installer)\//.test(path)) {
    if (/^(m?js|ts|sh|ps1|awk)$/.test(kind)) return kind;
    if (!/^(png|bmp|xsd)$/.test(kind)) unavailable.push({ path, reason: "Unsupported tooling format" });
  }
}

function sources({ sha, unavailable }) {
  if (!/^(?:[0-9a-f]{40}|[0-9a-f]{64})$/.test(sha) ||
      git(["rev-parse", "--verify", sha + "^{commit}"]).toString().trim() !== sha) {
    throw new Error("Expected a full commit ID");
  }
  const tree = decoder.decode(git(["ls-tree", "-rz", "--full-tree", sha, "--", "crates", "app", "scripts", "fw"]));
  const files = [];
  for (const entry of tree.split("\0").filter(Boolean)) {
    const [meta, path] = entry.split(/\t(.*)/s);
    const kind = sourceKind(path, unavailable);
    if (!kind) continue;
    const [mode, type, oid] = meta.split(" ");
    if (!/^100(644|755)$/.test(mode) || type !== "blob") throw new Error("Not a regular source: " + path);
    files.push({ path, oid, kind });
  }
  if (!files.length) throw new Error("No supported sources at " + sha);

  // Only request approved object IDs. No checkout, filters, symlink traversal or candidate tools.
  const data = git(["cat-file", "--batch"], files.map(f => f.oid + "\n").join(""));
  let offset = 0;
  for (const file of files) {
    const end = data.indexOf(10, offset);
    const [oid, type, size] = data.toString("ascii", offset, end).split(" ");
    offset = end + 1;
    const bytes = data.subarray(offset, offset + Number(size));
    offset += bytes.length;
    if (oid !== file.oid || type !== "blob" || bytes.length !== Number(size) ||
        data[offset++] !== 10 || bytes.includes(0)) throw new Error("Invalid source blob: " + file.path);
    file.text = decoder.decode(bytes).replaceAll("\r\n", "\n");
  }
  if (offset !== data.length) throw new Error("Unexpected Git batch output");
  return files;
}

function duplicates(files, add) {
  const windows = new Map();
  for (const { path, text } of files) {
    const lines = text.split("\n").map((s, i) => ({ line: i + 1, code: s.trim() })).filter(l => l.code);
    for (let i = 0; i <= lines.length - block; i++) {
      const key = lines.slice(i, i + block).map(l => l.code).join("\n");
      if (!windows.has(key)) windows.set(key, []);
      windows.get(key).push({ path, lines, i });
    }
  }
  for (const [key, copies] of windows) {
    if (copies.length < 2) continue;
    // Collapse overlapping windows on the same run of identical lines.
    const same = delta => {
      const code = copies[0].lines[copies[0].i + delta]?.code;
      return code && copies.every(c => c.lines[c.i + delta]?.code === code);
    };
    if (same(-1)) continue;
    let length = block;
    while (same(length)) length++;
    const locations = copies.map(({ path, lines, i }) => ({
      path, line: lines[i].line, end: lines[i + length - 1].line,
    }));
    add("duplicate", createHash("sha256").update(key).digest("hex"),
      { value: length * (copies.length - 1), length, locations });
  }
}

// Keep offsets and line breaks intact for locations and indentation.
function mask(text, rust) {
  const literals = rust
    ? /\/\/[^\n]*|\/\*[\s\S]*?\*\/|r(#+)"[\s\S]*?"\1|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\\n])'/g
    : /\/\/[^\n]*|\/\*[\s\S]*?\*\/|(?<=[(=!:,]\s*)\/(?:\\.|[^/\\\n])+\/[a-z]*|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|\x60(?:\\.|[^\x60\\])*\x60/g;
  return text.replace(literals, match => match.replace(/[^\n]/g, " "));
}

function complexity(path, lines, coverage, add) {
  const rust = path.endsWith(".rs");
  const start = rust
    ? /^([ \t]*)(?:pub(?:\([^)]*\))? +)?(?:(?:async|unsafe|const) +)*fn +(\w+)\b/
    : /^([ \t]*)(?:export +)?(?:default +)?(?:async +)?function +([\w$]+)\b/;
  const branches = rust ? /\b(?:if|for|while|loop)\b|&&|\|\||=>/g : /\b(?:if|for|while|case|catch)\b|&&|\|\|/g;
  for (const [i, line] of lines.entries()) {
    const match = start.exec(line);
    if (!match) continue;
    const [, indent, name] = match;
    let open = i;
    while (open < lines.length && !/{|;\s*$/.test(lines[open])) open++;
    let end = open;
    if (lines[open]?.includes("{") && !lines[open].trimEnd().endsWith("}")) {
      while (end < lines.length && lines[end].trimEnd() !== indent + "}") end++;
    }
    if (!lines[open]?.includes("{") || !lines[end]?.trimEnd().endsWith("}")) {
      coverage.unavailable.push({ path, line: i + 1, name, reason: "No recognized function body" });
      continue;
    }
    coverage.functions++;
    const value = (lines.slice(open, end + 1).join("\n").match(branches) ?? []).length;
    if (value >= threshold) add("branchTokens", [path, name], { value, path, name, line: i + 1, end: end + 1 });
  }
}

function suppressions(path, code, coverage, add) {
  for (const match of code.matchAll(/#!?\s*\[[^\]]*\]/g)) {
    const [attr] = match;
    const clauses = attr.match(/\b(?:allow|expect)\s*\([^()]*\bdead_code\b[^()]*\)/g);
    if (!clauses) continue;
    const line = code.slice(0, match.index).split("\n").length;
    // Outer attributes share the following item, regardless of their order.
    const item = code.slice(match.index + attr.length).replace(/^(?:\s*#\s*\[[^[\]]*\])*/, "").trimStart();
    const target = attr.startsWith("#!") ? "module" :
      item.replace(/^pub\([^)]+\) /, "").split(/[\n({:;]/, 1)[0].trim();
    if (!/^\w/.test(target)) {
      coverage.unavailable.push({ path, line, reason: "No recognized dead_code target" });
      continue;
    }
    const conditional = /\bcfg_attr\b/.test(attr);
    for (const clause of clauses) {
      const reason = /\breason\s*=/.test(clause);
      const value = (conditional ? 1 : 3) + (reason ? 0 : 1);
      add("deadCode", [path, target], { value, path, line, target, conditional, reason });
    }
  }
}

function declarations(files, coverage, add) {
  const owners = new Map();
  const candidates = [];
  for (const { path, text, kind } of files) {
    if (!["rs", "js", "mjs", "ts", "svelte"].includes(kind)) continue;
    const rust = kind === "rs";
    const code = mask(text, rust);
    const lines = code.split("\n");
    complexity(path, lines, coverage, add);
    if (rust) suppressions(path, code, coverage, add);
    // Count exact name mentions conservatively, including imports, re-exports and markup.
    const names = new Map();
    for (const [name] of code.matchAll(identifier)) {
      names.set(name, (names.get(name) ?? 0) + 1);
    }
    for (const name of names.keys()) {
      owners.set(name, owners.has(name) ? null : path);
    }
    if (kind === "svelte" || /\/(routes\/|(?:index|api)\.)/.test(path) ||
        (rust && (/#!\s*\[cfg\b/.test(code) || /[\/_](windows|linux|macos|unix)\b/.test(path)))) continue;
    const bindings = code.match(/generate_handler!\s*\[[^\]]*\]|pub use [^;]*;|export\s*\{[^}]*\}/g) ?? [];
    const bound = new Set(bindings.join(" ").match(identifier));
    const exported = rust
      ? /^pub\((?:crate|super)\) (?:async )?(?:fn|struct|enum|const|type|trait|static) +(\w+)/
      : /^export (?:async )?(?:function|class|const|let|type|interface|enum) +([\w$]+)/;
    for (const [i, line] of lines.entries()) {
      const name = exported.exec(line)?.[1];
      if (!name || bound.has(name)) continue;
      if (rust && /#\s*\[(?:cfg|cfg_attr|tauri::command)\b/.test(
        lines.slice(0, i).join("\n").match(/(?:#\s*\[[^\]]*\]\s*)+$/)?.[0] ?? "")) continue;
      candidates.push({ path, name, line: i + 1, value: names.get(name) === 1 ? 2 : 1 });
    }
  }
  coverage.exports = candidates.length;
  for (const candidate of candidates) {
    const { path, name } = candidate;
    if (owners.get(name) === path) add("unusedExport", [path, name], candidate);
  }
}

function analyze(sha) {
  const coverage = { sha, files: {}, functions: 0, exports: 0, unavailable: [] };
  const files = sources(coverage);
  for (const { kind } of files) coverage.files[kind] = (coverage.files[kind] ?? 0) + 1;
  const findings = new Map();
  function add(category, key, finding) {
    const id = category + ":" + [key].flat().join(":");
    let n = 1;
    while (findings.has(id + "#" + n)) n++;
    findings.set(id + "#" + n, { category, finding });
  }
  duplicates(files, add);
  declarations(files, coverage, add);
  return { findings, coverage };
}

function compare(base, tip) {
  const counts = {};
  for (const category of ["duplicate", "branchTokens", "unusedExport", "deadCode"]) {
    counts[category] = { base: 0, tip: 0, added: 0, worsened: 0, unchanged: 0, improved: 0, resolved: 0 };
  }
  const findings = [];
  for (const id of new Set([...base.findings.keys(), ...tip.findings.keys()])) {
    const left = base.findings.get(id);
    const right = tip.findings.get(id);
    const { category } = left ?? right;
    const before = left?.finding ?? null;
    const after = right?.finding ?? null;
    const change = !before ? "added" : !after ? "resolved" : after.value > before.value ? "worsened"
      : after.value < before.value ? "improved" : "unchanged";
    if (before) counts[category].base++;
    if (after) counts[category].tip++;
    counts[category][change]++;
    findings.push({ category, id, change, before, after });
  }
  return { counts, base: base.coverage, tip: tip.coverage, findings };
}

try {
  if (process.argv.length !== 4) throw new Error("Usage: node scripts/fw/quality.mjs <base> <tip>");
  const report = compare(analyze(process.argv[2]), analyze(process.argv[3]));
  console.log(JSON.stringify(report, null, 2));
} catch (error) {
  console.error("Quality comparison unavailable:", error.message);
  process.exitCode = 1;
}
