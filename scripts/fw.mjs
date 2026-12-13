import { context } from "./fw/brief.mjs";
import { assignment, checkScope } from "./fw/scope.mjs";

try {
  const [command, id, flag, base, extra] = process.argv.slice(2);
  if (!["context", "check"].includes(command) || flag !== "--base" || !base || extra !== undefined) {
    throw new Error("Usage: fw <context|check> WP-156 --base <full commit SHA>");
  }
  const { brief, sources } = assignment(id, base);
  if (command === "context") {
    console.log(context(brief, sources));
  } else {
    const paths = checkScope(brief, base);
    console.log(id + " scope OK (" + paths.length + " changed paths)");
  }
} catch (error) {
  console.error("fw: " + error.message);
  process.exitCode = 1;
}
