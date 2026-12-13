import { context } from "./fw/brief.mjs";
import { assignment, checkScope } from "./fw/scope.mjs";
import { gate, verify } from "./fw/evidence.mjs";
import { ci } from "./fw/route.mjs";

try {
  const [command, id, flag, value, option, scratch, extra] = process.argv.slice(2);
  if (command === "ci" && id && flag === undefined) {
    if (!ci(id)) process.exitCode = 1;
  } else if (command === "gate" && id === "WORKFLOW" && flag === "--scratch" && option === undefined) {
    if (!gate(value)) process.exitCode = 1;
  } else if (["verify", "suite"].includes(command) && flag === "--base" && value &&
      option === "--scratch" && scratch && extra === undefined) {
    if (command === "verify" && id === "CI") throw new Error("Use suite for CI");
    const ok = command === "suite" ? verify("CI", value, scratch, id) : verify(id, value, scratch);
    if (!ok) process.exitCode = 1;
  } else if (["context", "check"].includes(command) && flag === "--base" && value && option === undefined) {
    const { brief, sources } = assignment(id, value);
    if (command === "context") console.log(context(brief, sources));
    else console.log(id + " scope OK (" + checkScope(brief, value).length + " changed paths)");
  } else {
    throw new Error("Usage: fw <context|check|verify> <id> --base <sha> [--scratch <dir>], " +
      "fw suite <name> --base <sha> --scratch <dir>, fw ci <name>, fw gate WORKFLOW --scratch <dir>");
  }
} catch (error) {
  console.error("fw: " + error.message);
  process.exitCode = 1;
}
