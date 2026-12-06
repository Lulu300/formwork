import { render } from "svelte/server";
import { describe, expect, it } from "vitest";

import Menu from "./Menu.svelte";
import Select from "./Select.svelte";

describe("a closed Select and Menu", () => {
  it("draw no option nor item", () => {
    const options = Array.from({ length: 50 }, (_, n) => ({ value: `${n}`, label: `Font ${n}` }));
    const select = render(Select, { props: { options, value: "1" } }).body;
    expect(select).toContain("Font 1");
    expect(select).not.toContain('role="option"');
    expect(select).toContain('aria-expanded="false"');
    const menu = render(Menu, { props: { items: [{ label: "Delete", onselect: () => {} }], trigger: (() => {}) as never } }).body;
    expect(menu).not.toContain('role="menuitem"');
  });
});
