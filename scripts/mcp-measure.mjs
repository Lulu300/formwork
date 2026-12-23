#!/usr/bin/env node
// Measures the `formwork mcp` server (SPEC §13): idle memory, memory after conversions that
// use syntax highlighting and an SVG, how fast it answers `ping` (and a cancel) while a
// multi-second PDF export runs, and memory and time per call over 100 conversions of a
// document with 10 pictures. The memory is the server's own, without its helper processes.
//
// Runs on macOS and Linux only, not on Windows: it starts the server in its own process
// group and kills the whole group at the end (`detached`, a negative pid), reads the memory
// and the child processes with `ps`, and on macOS uses `footprint` and `heap`.
//
// Usage: node scripts/mcp-measure.mjs [--cli PATH] [--pages N] [--json]
//   --cli    the formwork CLI (default: target/release/formwork of this checkout)
//   --pages  about how many sections the PDF export document has (default 80, a few seconds)
//   --json   print one JSON record instead of the tables
//   --verbose  log each step to stderr
//   --timeout  seconds before the run gives up and cleans up (default 150)
//
// It starts `formwork mcp` on stdio, in a process group of its own, with a temporary
// `FORMWORK_HOME` (empty: the built-in default profile, no network, no real profile) and
// synthetic files in a temporary folder, both removed at the end, also after an error, a
// timeout or an interrupt; the server's process group is killed then, and a helper process
// that still runs sees it and stops its `soffice`, so none outlives the run. The PDF export
// uses LibreOffice (`pdf_engine: libreoffice`), never Word. The memory is the
// server's RSS from `ps` and, on macOS, its physical footprint from `footprint` and its live
// heap from `heap` (what malloc holds for the program; the freed pages malloc keeps count in
// the footprint), in MB (10^6 bytes).
// The documents are fixed, so runs compare; the times vary with the machine and its load,
// which the record names (`loadBefore` and `loadAfter`: the 1, 5 and 15 minute load
// averages; `loadOk` is false when the 1 minute average ended above the core count, a run to
// repeat; `leftover` is true when a process of the server's group survived the kill).
// Run it on a quiet machine, a few times.
//
// Output record: `idle`, `afterConvert` (right after the first conversion), `settled` (2 s
// later), `afterFive` (after four more); `ping` (the latency of each ping sent every 100 ms
// during the export, in ms, with its `exportMs`); `cancel` (the same, with a
// `notifications/cancelled` sent 1 s into a second export; `replyMs` is the time from the
// cancel to the export's own reply, and `reply` is `none` when no reply came, which the
// protocol allows; `stopMs` is the time from the cancel until the server has no child
// process left, the end of the export's engine); `pictures` (the 100 conversions: their
// median time, `medianMs`, and the memory after the last).

import { spawn, execFile, execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, existsSync } from "node:fs";
import { tmpdir, loadavg, cpus, platform } from "node:os";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32, deflateSync } from "node:zlib";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(name);
  return at < 0 ? fallback : args[at + 1];
};
const cli = resolve(option("--cli", join(root, "target/release/formwork")));
const sections = Number(option("--pages", "80"));
const limit = Number(option("--timeout", "150"));
const asJson = args.includes("--json");
const verbose = args.includes("--verbose");
let step = "start";
const log = (text) => {
  step = text;
  if (verbose) console.error(`[${Math.round(performance.now())} ms] ${text}`);
};

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const mb = (bytes) => Math.round(bytes / 1e5) / 10;
const now = () => performance.now();

/** The server's RSS, and on macOS its physical footprint and its live heap (the bytes
 * malloc holds for the program, from `heap`), in MB. */
function memory(pid) {
  const rss = Number(execFileSync("ps", ["-o", "rss=", "-p", String(pid)]).toString().trim()) * 1024;
  const record = { rss: mb(rss) };
  if (platform() === "darwin") {
    const text = execFileSync("footprint", ["--noCategories", "-f", "bytes", "-p", String(pid)]).toString();
    record.footprint = mb(Number(/phys_footprint:\s+(\d+)/.exec(text)?.[1]));
    const heap = execFileSync("heap", ["-s", String(pid)], { maxBuffer: 1e8 }).toString();
    record.live = mb(Number(/All zones: \d+ nodes \((\d+) bytes\)/.exec(heap)?.[1]));
  }
  return record;
}

const median = (values) => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];
const summary = (values) => ({
  count: values.length,
  min: Math.round(Math.min(...values)),
  median: Math.round(median(values)),
  max: Math.round(Math.max(...values)),
});

/** A small document: highlighted code in three languages and an SVG picture. */
const smallDocument = () => `---
title: MCP measure
author: Measure
lang: en
---

# Highlighted code and a picture

\`\`\`rust
fn main() {
    let total: u64 = (1..=10).map(|n| n * n).sum();
    println!("{total}");
}
\`\`\`

\`\`\`python
def fib(n):
    return n if n < 2 else fib(n - 1) + fib(n - 2)
\`\`\`

\`\`\`json
{"name": "formwork", "tags": ["a", "b"], "n": 3}
\`\`\`

![A circle and a bar](figure.svg)
`;

const SVG = `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="120" viewBox="0 0 320 120">
<rect width="320" height="120" fill="#f4f4f4"/><circle cx="60" cy="60" r="40" fill="#3366cc"/>
<rect x="130" y="40" width="160" height="40" fill="#cc6633"/>
<text x="140" y="66" font-family="Arial" font-size="16" fill="#ffffff">Synthetic</text></svg>
`;

/** A long document for the PDF export: paragraphs, a table and a code block per section. */
function bigDocument(count) {
  const words = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau";
  const paragraph = `${Array.from({ length: 12 }, () => words).join(" ")}.`;
  let text = "---\ntitle: Export measure\nlang: en\n---\n\n";
  for (let n = 1; n <= count; n++) {
    text += `# Section ${n}\n\n${paragraph}\n\n${paragraph}\n\n`;
    text += "| Item | Value | Note |\n|---|---:|---|\n";
    for (let row = 1; row <= 8; row++) text += `| row ${row} | ${row * n} | ${words.slice(0, 20)} |\n`;
    text += `\n\`\`\`rust\nfn section_${n}() -> u32 {\n    ${n} * 2\n}\n\`\`\`\n\n${paragraph}\n\n`;
  }
  return text;
}

/** A PNG picture of 800x600 noisy pixels, about 700 KB, the same at each run for a `seed`. */
function picture(seed) {
  const [width, height] = [800, 600];
  const row = width * 3 + 1; // a filter byte, then RGB
  const pixels = Buffer.alloc(row * height);
  for (let at = 0; at < pixels.length; at++) {
    seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
    if (at % row) pixels[at] = (seed >> 8) % 11;
  }
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    length.writeUInt32BE(data.length);
    sum.writeUInt32BE(crc32(body));
    return Buffer.concat([length, body, sum]);
  };
  const header = Buffer.from([0, 0, 0, 0, 0, 0, 0, 0, 8, 2, 0, 0, 0]); // 8 bits, RGB
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  const signature = Buffer.from("89504e470d0a1a0a", "hex");
  const end = chunk("IEND", Buffer.alloc(0));
  return Buffer.concat([signature, chunk("IHDR", header), chunk("IDAT", deflateSync(pixels)), end]);
}

/** Whether the process `pid` has a child process, such as the `soffice` of an export;
 * asynchronous, so that the pings around it keep their timing. */
const hasChildren = (pid) =>
  new Promise((done) => execFile("pgrep", ["-P", String(pid)], (error, stdout) => done(!error && stdout.trim() !== "")));

/** The 1, 5 and 15 minute load averages. */
const load = () => loadavg().map((value) => value.toFixed(2));

/** A client of the server on stdio: newline-delimited JSON-RPC. */
class Client {
  constructor(home) {
    // `detached`: the server leads a process group of its own, which `close` kills whole.
    this.child = spawn(cli, ["mcp"], {
      env: { ...process.env, FORMWORK_HOME: home },
      stdio: ["pipe", "pipe", "inherit"],
      detached: true,
    });
    this.pid = this.child.pid;
    this.pending = new Map();
    this.next = 1;
    this.buffer = "";
    this.child.stdout.on("data", (chunk) => {
      this.buffer += chunk;
      for (let end; (end = this.buffer.indexOf("\n")) >= 0; ) {
        const line = this.buffer.slice(0, end);
        this.buffer = this.buffer.slice(end + 1);
        if (!line.trim()) continue;
        const message = JSON.parse(line);
        const waiter = this.pending.get(message.id);
        if (waiter) {
          this.pending.delete(message.id);
          waiter(message, now());
        }
      }
    });
    this.child.on("exit", () => this.pending.forEach((waiter) => waiter({ error: { message: "server exited" } }, now())));
  }

  /** Sends a request; resolves with `{ message, at, id }` once the reply is in. */
  send(method, params) {
    const id = this.next++;
    const sent = now();
    const reply = new Promise((done) => this.pending.set(id, (message, at) => done({ message, at, ms: at - sent })));
    this.child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id, method, params })}\n`);
    return { id, reply };
  }

  notify(method, params) {
    this.child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", method, params })}\n`);
  }

  call(name, argumentsObject) {
    return this.send("tools/call", { name, arguments: argumentsObject });
  }

  /** Stops the server and every process it started, such as a running `soffice`. */
  close() {
    this.child.stdin.end();
    try {
      process.kill(-this.pid, "SIGKILL");
    } catch {
      // the group is already gone
    }
  }

  /** Whether any process of the server's group is still alive. */
  groupAlive() {
    try {
      process.kill(-this.pid, 0);
      return true;
    } catch {
      return false;
    }
  }
}

/** Pings every 100 ms until `done` settles; the latency of each ping in ms. */
async function pingDuring(client, done) {
  const latencies = [];
  const waits = [];
  let over = false;
  done.then(() => (over = true));
  while (!over) {
    waits.push(client.send("ping").reply.then((reply) => latencies.push(reply.ms)));
    await sleep(100);
  }
  await Promise.all(waits);
  return latencies;
}

async function main() {
  if (!existsSync(cli)) throw new Error(`no formwork CLI at ${cli}; build it with: cargo build --release -p formwork`);
  const work = mkdtempSync(join(tmpdir(), "formwork-mcp-measure-"));
  let client;
  const cleanup = () => {
    client?.close();
    rmSync(work, { recursive: true, force: true });
  };
  const watchdog = setTimeout(() => {
    console.error(`error: no progress after ${limit} s, at step "${step}"`);
    cleanup();
    process.exit(1);
  }, limit * 1000);
  for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
    process.on(signal, () => {
      cleanup();
      process.exit(130);
    });
  }
  // Last resort for any other way out (an uncaught error, `process.exit`): the group dies too.
  process.on("exit", cleanup);
  try {
    const home = join(work, "home");
    const docs = join(work, "docs");
    mkdirSync(home);
    mkdirSync(docs);
    writeFileSync(join(docs, "small.md"), smallDocument());
    writeFileSync(join(docs, "figure.svg"), SVG);
    writeFileSync(join(docs, "big.md"), bigDocument(sections));
    const shown = Array.from({ length: 10 }, (_, n) => `picture-${n}.png`);
    shown.forEach((name, n) => writeFileSync(join(docs, name), picture(n + 1)));
    const pictures = shown.map((name) => `![Noise](${name})\n\n`).join("");
    writeFileSync(join(docs, "pictures.md"), `---\ntitle: Pictures\nlang: en\n---\n\n${pictures}`);
    const record = { cli, sections, cores: cpus().length, loadBefore: load() };

    client = new Client(home);
    const init = await client.send("initialize", {
      protocolVersion: "2025-03-26",
      capabilities: {},
      clientInfo: { name: "formwork-mcp-measure", version: "1" },
    }).reply;
    if (init.message.error) throw new Error(`initialize failed: ${JSON.stringify(init.message.error)}`);
    record.server = init.message.result?.serverInfo;
    client.notify("notifications/initialized");
    log("initialized");
    await client.send("tools/list").reply;
    await sleep(2000);
    record.idle = memory(client.pid);
    log("idle measured");

    const convert = async (name, input = "small.md") => {
      log(`conversion ${name}`);
      const reply = await client.call("convert_markdown", { path: join(docs, input), output: join(docs, `${name}.docx`), force: true }).reply;
      if (reply.message.error || reply.message.result?.isError) throw new Error(`conversion failed: ${JSON.stringify(reply.message)}`);
      return reply.ms;
    };
    record.convertMs = Math.round(await convert("one"));
    record.afterConvert = memory(client.pid);
    await sleep(2000);
    record.settled = memory(client.pid);
    for (let n = 2; n <= 5; n++) await convert(`n${n}`);
    record.afterFive = memory(client.pid);
    log("five conversions done");

    const exportArgs = (name) => ({
      path: join(docs, "big.md"),
      output: join(docs, name),
      formats: ["pdf"],
      pdf_engine: "libreoffice",
      force: true,
    });
    log("starting the PDF export");
    const started = now();
    const first = client.call("convert_markdown", exportArgs("big1.pdf"));
    const latencies = await pingDuring(client, first.reply);
    const result = await first.reply;
    if (result.message.error || result.message.result?.isError) throw new Error(`PDF export failed: ${JSON.stringify(result.message)}`);
    record.ping = { exportMs: Math.round(result.at - started), ...summary(latencies) };
    record.afterExport = memory(client.pid);

    log("export done; starting the second");
    const startedCancel = now();
    const second = client.call("convert_markdown", exportArgs("big2.pdf"));
    await sleep(1000);
    log("sending the cancel");
    const cancelledAt = now();
    client.notify("notifications/cancelled", { requestId: second.id, reason: "measure" });
    // The export's engine has ended when the server has no child process left.
    const stopped = (async () => {
      while (await hasChildren(client.pid)) await sleep(20);
      return now();
    })();
    // MCP lets a server drop the reply of a cancelled request: wait for it until 2 s after
    // the engine stopped, at most 20 s.
    const finished = Promise.race([
      second.reply,
      stopped.then(() => sleep(2000)).then(() => null),
      sleep(20000).then(() => null),
    ]);
    const cancelLatencies = await pingDuring(client, finished);
    const cancelled = await finished;
    const stoppedAt = await Promise.race([stopped, sleep(5000).then(() => null)]);
    record.cancel = {
      exportMs: cancelled ? Math.round(cancelled.at - startedCancel) : null,
      replyMs: cancelled ? Math.round(cancelled.at - cancelledAt) : null,
      reply: !cancelled ? "none" : cancelled.message.error ? "error" : cancelled.message.result?.isError ? "tool error" : "result",
      stopMs: stoppedAt ? Math.round(stoppedAt - cancelledAt) : null,
      ...summary(cancelLatencies),
    };
    const times = [];
    for (let n = 1; n <= 100; n++) times.push(await convert("pictures", "pictures.md"));
    record.pictures = { medianMs: Math.round(median(times)), ...memory(client.pid) };
    record.loadAfter = load();
    record.loadOk = Number(record.loadAfter[0]) <= record.cores;
    client.close();
    await sleep(200);
    record.leftover = client.groupAlive();
    return record;
  } finally {
    clearTimeout(watchdog);
    cleanup();
  }
}

main().then(
  (record) => {
    if (asJson) return console.log(JSON.stringify(record, null, 2));
    const row = (label, m) =>
      console.log(`${label.padEnd(24)} RSS ${String(m.rss).padStart(6)} MB   footprint ${m.footprint ?? "n/a"} MB   live heap ${m.live ?? "n/a"} MB`);
    console.log(`formwork mcp ${record.server?.version ?? "?"}, ${record.cores} cores, load ${record.loadBefore.join(" ")} -> ${record.loadAfter.join(" ")}${record.loadOk ? "" : " (above the core count: repeat this run)"}${record.leftover ? " (a process of the server's group survived)" : ""}`);
    row("idle", record.idle);
    row("after 1 conversion", record.afterConvert);
    row("+2 s", record.settled);
    row("after 5 conversions", record.afterFive);
    row("after PDF export", record.afterExport);
    row("after 100 with pictures", record.pictures);
    console.log(`document with 10 pictures: median ${record.pictures.medianMs} ms per conversion`);
    const p = record.ping;
    console.log(`PDF export ${p.exportMs} ms; ping during it: ${p.count} sent, min ${p.min} / median ${p.median} / max ${p.max} ms`);
    const c = record.cancel;
    console.log(`cancel at 1 s: reply (${c.reply}) ${c.replyMs ?? "-"} ms later, engine stopped ${c.stopMs ?? "-"} ms later, export ${c.exportMs ?? "-"} ms; ping min ${c.min} / median ${c.median} / max ${c.max} ms`);
  },
  (error) => {
    console.error(`error: ${error.message}`);
    process.exit(1);
  },
);
