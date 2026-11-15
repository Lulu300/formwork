import { describe, expect, it } from "vitest";

import { alerts, answer, confirm } from "./alerts.svelte";

describe("confirm", () => {
  it("resolves with the answer, and shows the questions one after the other", async () => {
    const first = confirm({ title: "Replace?", message: "a.docx exists.", confirmLabel: "Replace" });
    const second = confirm({ title: "Remove?", message: "Remove corp?", confirmLabel: "Remove" });
    expect(alerts.current?.title).toBe("Replace?");
    expect(alerts.waiting).toHaveLength(1);

    answer(true);
    expect(await first).toBe(true);
    expect(alerts.current?.title).toBe("Remove?");

    answer(false);
    expect(await second).toBe(false);
    expect(alerts.current).toBeNull();
  });

  it("ignores an answer with no question", () => {
    expect(() => answer(true)).not.toThrow();
    expect(alerts.current).toBeNull();
  });
});
