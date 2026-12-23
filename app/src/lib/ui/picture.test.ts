import { describe, expect, it } from "vitest";

import { nav } from "#lib/nav.svelte.ts";
import { picture } from "./picture.svelte";

/** An image in the panel `panel` of the top bar, or outside the tabs; only what `picture` uses. */
function image(panel: string | null) {
  return {
    src: "",
    closest: () => (panel ? { id: `panel-${panel}` } : null),
    removeAttribute(name: string) {
      if (name === "src") this.src = "";
    },
  };
}

describe("a preview picture", () => {
  it("lets its file go when it leaves the page", () => {
    const img = image(null);
    const release = picture("asset://page.png")(img as unknown as HTMLImageElement);
    expect(img.src).toBe("asset://page.png");
    (release as () => void)();
    expect(img.src).toBe("");
  });

  it("shows its file only while its tab is shown", () => {
    nav.showTab("profiles");
    const shown = image("profiles");
    const hidden = image("settings");
    picture("asset://a.png")(shown as unknown as HTMLImageElement);
    picture("asset://b.png")(hidden as unknown as HTMLImageElement);
    expect(shown.src).toBe("asset://a.png");
    expect(hidden.src).toBe("");
  });
});
