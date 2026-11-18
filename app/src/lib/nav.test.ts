import { describe, expect, it } from "vitest";

import { Navigation, type View } from "./nav.svelte";

const editor: View = { name: "profile", id: "corp" };

describe("navigation", () => {
  it("starts on Convert, with each tab on its first view", () => {
    const nav = new Navigation();
    expect(nav.tab).toBe("convert");
    expect(nav.view("profiles").name).toBe("profiles");
    expect(nav.canGoBack("profiles")).toBe(false);
  });

  it("tells which tabs were shown, so their screens mount only then", () => {
    const nav = new Navigation();
    expect(nav.wasShown("convert")).toBe(true);
    expect(nav.wasShown("profiles")).toBe(false);
    nav.showTab("profiles");
    nav.showTab("convert");
    expect(nav.wasShown("profiles")).toBe(true);
    expect(nav.wasShown("settings")).toBe(false);
  });

  it("keeps a back stack per tab", async () => {
    const nav = new Navigation();
    expect(await nav.push(editor, "profiles")).toBe(true);
    expect(nav.view("profiles")).toEqual(editor);
    expect(nav.view("convert").name).toBe("convert");

    // Another tab and back: the view is still there.
    nav.showTab("settings");
    nav.showTab("profiles");
    expect(nav.view()).toEqual(editor);

    expect(await nav.back()).toBe(true);
    expect(nav.view().name).toBe("profiles");
    expect(await nav.back()).toBe(false);
  });

  it("lets a view with unsaved changes refuse to be left", async () => {
    const nav = new Navigation();
    await nav.push(editor, "profiles");
    let allow = false;
    let asked = 0;
    nav.block(async () => {
      asked += 1;
      return allow;
    }, "profiles");

    expect(await nav.back("profiles")).toBe(false);
    expect(await nav.reset("profiles")).toBe(false);
    expect(nav.view("profiles")).toEqual(editor);
    // Switching tabs keeps the view, so it is never blocked.
    nav.showTab("settings");
    expect(nav.tab).toBe("settings");

    allow = true;
    expect(await nav.back("profiles")).toBe(true);
    expect(asked).toBe(3);
    // The guard ended with its view.
    await nav.push(editor, "profiles");
    expect(await nav.back("profiles")).toBe(true);
    expect(asked).toBe(3);
  });

  it("drops a guard that is released", async () => {
    const nav = new Navigation();
    await nav.push(editor, "profiles");
    const release = nav.block(() => false, "profiles");
    release();
    expect(await nav.back("profiles")).toBe(true);
  });
});
