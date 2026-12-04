// The sizing rules of the in-app windows, read from their styles: a jsdom has no layout,
// and the window that broke was a WebKit one (FIX-27). The screenshots of the gate check
// the result.

import { describe, expect, it } from "vitest";

import detail from "$lib/components/TechnicalDetail.svelte?raw";
import modal from "./Modal.svelte?raw";

/** The declarations of the CSS rule `selector` in the `<style>` of a component. */
function rule(source: string, selector: string): Record<string, string> {
  const style = source.slice(source.indexOf("<style>"));
  const body = style.match(new RegExp(`\\n  ${selector.replace(".", "\\.")} \\{([^}]*)\\}`))?.[1];
  expect(body, `${selector} rule`).toBeDefined();
  return Object.fromEntries(
    (body ?? "")
      .split(";")
      .map((line) => line.trim().split(/:\s*/))
      .filter(([name]) => name),
  );
}

describe("modal sizing", () => {
  it("lets the content take its own height and scroll as a whole, never a one-line strip", () => {
    const body = rule(modal, ".body");
    // A 0 basis (`flex: 1`) made the content a strip of one line in a WebKit webview.
    expect(body.flex).toBe("0 1 auto");
    expect(body["min-height"]).toBe("0");
    expect(body.overflow).toBe("auto");
    const dialog = rule(modal, ".modal");
    expect(dialog["max-height"]).toBe("calc(100% - 32px)");
    expect(dialog["flex-direction"]).toBe("column");
  });

  it("opens the technical detail to its full text, with no scroll box of its own", () => {
    const pre = rule(detail, "pre");
    expect(pre["max-height"]).toBeUndefined();
    expect(pre.overflow).toBeUndefined();
    expect(detail).not.toContain("max-height");
  });
});
