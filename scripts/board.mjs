// Prints the browser expression that mirrors a milestone's issues onto the project board of the
// same name. Forgejo has no projects API: run it on any page of the repository, in the host
// tool's integrated browser, for example
//   orca eval --page <id> --expression "$(node scripts/board.mjs 4.15.0)" --json
// The labels state/* and the closed state decide the column. FORGEJO_TOKEN reads the issues.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

/** The board column of an issue, from its state and labels. */
export function column({ state, labels }) {
  const names = labels.map(label => label.name);
  if (state === "closed") return "Done";
  if (names.includes("state/review")) return "Review";
  if (names.includes("state/in-progress")) return "In progress";
  return "To do";
}

/** The internal issue IDs of each column, by issue number. */
export function board(issues) {
  const cards = { "To do": [], "In progress": [], "Review": [], "Done": [] };
  for (const issue of [...issues].sort((a, b) => a.number - b.number)) cards[column(issue)].push(issue.id);
  return cards;
}

async function milestoneIssues(host, repo, milestone, token) {
  const query = new URLSearchParams({ state: "all", type: "issues", milestones: milestone, limit: "50" });
  const issues = [];
  for (let page = 1; ; page++) {
    const response = await fetch(`https://${host}/api/v1/repos/${repo}/issues?${query}&page=${page}`, {
      headers: { Authorization: `token ${token}` },
    });
    if (!response.ok) throw new Error(`Forgejo answered ${response.status}`);
    const batch = await response.json();
    issues.push(...batch);
    if (batch.length < 50) return issues;
  }
}

// Runs in the browser: it can use only its arguments.
async function mirror(base, title, cards) {
  const page = async path => new DOMParser().parseFromString(await (await fetch(base + path)).text(), "text/html");
  const post = async (path, options) => {
    const response = await fetch(base + path, { method: "POST", ...options });
    if (!response.ok) throw new Error(`${path}: ${response.status}`);
  };
  const link = [...(await page("/projects?state=open")).querySelectorAll('a[href*="/projects/"]')]
    .find(a => a.textContent.trim() === title);
  if (!link) throw new Error("No open board named " + title);
  const id = link.getAttribute("href").split("/").pop();
  const board = "/projects/" + id;
  const read = async () => [...(await page(board)).querySelectorAll(".project-column")].map(node => ({
    id: node.dataset.id,
    title: node.querySelector(".project-column-title-label").textContent.trim(),
    cards: [...node.querySelectorAll("[data-issue]")].map(card => Number(card.dataset.issue)),
  }));
  const present = (await read()).flatMap(node => node.cards);
  const missing = Object.values(cards).flat().filter(issue => !present.includes(issue));
  if (missing.length) {
    await post("/issues/projects", { body: new URLSearchParams({ issue_ids: missing.join(), id, action: "" }) });
  }
  for (const node of await read()) {
    const wanted = cards[node.title];
    if (!wanted) continue;
    if (wanted.length && wanted.join() !== node.cards.join()) {
      await post(`${board}/${node.id}/move`, {
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ issues: wanted.map((issueID, sorting) => ({ issueID, sorting })) }),
      });
    }
  }
  return JSON.stringify((await read()).map(node => `${node.title}: ${node.cards.length}`));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [milestone] = process.argv.slice(2);
  const token = process.env.FORGEJO_TOKEN;
  if (!milestone || !token) {
    console.error("Usage: FORGEJO_TOKEN=<token> node scripts/board.mjs <milestone>");
    process.exit(1);
  }
  const origin = new URL(execFileSync("git", ["remote", "get-url", "origin"], { encoding: "utf8" }).trim());
  const repo = origin.pathname.slice(1).replace(/\.git$/, "");
  const cards = board(await milestoneIssues(origin.hostname, repo, milestone, token));
  console.log(`(${mirror})(${["/" + repo, milestone, cards].map(value => JSON.stringify(value)).join(", ")})`);
}
