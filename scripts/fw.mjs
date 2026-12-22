import { ci, verify } from "./fw/verify.mjs";

try {
  const [command, suite, extra] = process.argv.slice(2);
  let ok;
  if (command === "verify" && suite === undefined) ok = verify();
  else if (command === "ci" && suite && extra === undefined) ok = ci(suite);
  else throw new Error("Usage: fw verify | fw ci <rust|tooling|scripts|cli|app>");
  if (!ok) process.exitCode = 1;
} catch (error) {
  console.error("fw: " + error.message);
  process.exitCode = 1;
}
