import { parse } from "svelte/compiler";

/**
 * A component as knip reads it: its scripts, then what its markup uses of the imported
 * modules (`api.openPath`, `import("./Dialog.svelte")`), which knip does not see by itself.
 */
function componentCode(text) {
  const { module, instance, fragment } = parse(text, { modern: true });
  const source = (node) => text.slice(node.start, node.end);
  const code = [module, instance].flatMap((script) => (script ? [source(script.content)] : []));
  const visit = (node) => {
    if (typeof node !== "object" || node === null) return;
    if (node.type === "MemberExpression" || node.type === "ImportExpression") code.push(`${source(node)};`);
    else if (node.type === "TSQualifiedName") code.push(`{ let _: ${source(node)}; }`);
    else Object.values(node).forEach(visit);
  };
  visit(fragment);
  return code.join("\n");
}

/** The packages a style sheet takes files from, such as the fonts. */
const styleImports = (text) => [...text.matchAll(/url\("(@[^"]+)"\)/g)].map(([, file]) => `import "${file}";`).join("\n");

/** @type {import("knip").KnipConfig} */
export default {
  // `theme-catalog.test.ts` builds it by its path and calls what it exports.
  entry: ["src/lib/screens/profiles/theme-catalog.harness.svelte.ts"],
  compilers: { svelte: componentCode, css: styleImports },
};
