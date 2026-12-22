import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { board, column } from "../board.mjs";

const issue = (number, state, ...labels) => ({ id: number + 100, number, state, labels: labels.map(name => ({ name })) });

test("the closed state wins over labels, and an issue without a state label is to do", () => {
  assert.equal(column(issue(1, "closed", "state/review")), "Done");
  assert.equal(column(issue(1, "open", "type/fix", "state/review")), "Review");
  assert.equal(column(issue(1, "open", "state/in-progress")), "In progress");
  assert.equal(column(issue(1, "open", "state/ready")), "To do");
  assert.equal(column(issue(1, "open")), "To do");
});

test("cards hold internal IDs in issue order", () => {
  assert.deepEqual(board([issue(9, "open"), issue(2, "open"), issue(3, "closed")]),
    { "To do": [102, 109], "In progress": [], "Review": [], "Done": [103] });
});

test("a missing milestone or token prints the usage", () => {
  const script = fileURLToPath(new URL("../board.mjs", import.meta.url));
  for (const [args, token] of [[[], "synthetic"], [["1.0.0"], ""]]) {
    const result = spawnSync(process.execPath, [script, ...args],
      { encoding: "utf8", env: { ...process.env, FORGEJO_TOKEN: token } });
    assert.equal(result.status, 1);
    assert.match(result.stderr, /^Usage: /);
  }
});
