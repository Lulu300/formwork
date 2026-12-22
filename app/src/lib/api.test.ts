import { invoke } from "@tauri-apps/api/core";
import { describe, expect, it, vi } from "vitest";

import { onFocusBack } from "./api/events";
import { homeSnapshot } from "./api/home";
import { commandError } from "./api/results";
import { exportTemplate, markTemplate, templateStyles } from "./api/templates";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => ({ value: null, warnings: [] })) }));

/** The focus and `watch:resumed` handlers `onFocusBack` registers. */
const handlers = vi.hoisted(() => ({
  focus: (_: { payload: boolean }) => {},
  resumed: () => {},
  /** How many listeners were started and stopped. */
  started: 0,
  stopped: 0,
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    onFocusChanged: async (handler: typeof handlers.focus) => {
      handlers.focus = handler;
      handlers.started += 1;
      return () => {
        handlers.stopped += 1;
      };
    },
  }),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (_: string, handler: () => void) => {
    handlers.resumed = handler;
    handlers.started += 1;
    return () => {
      handlers.stopped += 1;
    };
  },
}));

describe("command errors", () => {
  it("keeps the kind and subject of a rejected command", () => {
    const rejected = {
      message: "/docs/a.docx already exists",
      kind: "output_exists",
      subject: "/docs/a.docx",
    };
    expect(commandError(rejected)).toEqual(rejected);
  });

  it("reads any other error as kind other", () => {
    expect(commandError(new Error("boom"))).toEqual({ message: "boom", kind: "other", subject: null });
    expect(commandError("lost")).toEqual({ message: "lost", kind: "other", subject: null });
  });
});

describe("marking commands", () => {
  it("exports the marked copy unless the original is asked for", async () => {
    await exportTemplate("acme", "fr", "/out/a.docx");
    expect(invoke).toHaveBeenLastCalledWith("export_template", { id: "acme", lang: "fr", original: false, out: "/out/a.docx" });
    await exportTemplate("acme", "fr", "/out/b.docx", true);
    expect(invoke).toHaveBeenLastCalledWith("export_template", { id: "acme", lang: "fr", original: true, out: "/out/b.docx" });
  });

  it("marks with a dry run first", async () => {
    await markTemplate("acme", "fr", true);
    expect(invoke).toHaveBeenLastCalledWith("mark_template", { id: "acme", lang: "fr", dryRun: true });
  });
});

describe("template styles", () => {
  it("reads the styles of an installed variant's template", async () => {
    await templateStyles("acme", "fr");
    expect(invoke).toHaveBeenLastCalledWith("template_styles", { id: "acme", lang: "fr" });
  });
});

describe("home snapshot", () => {
  it("reads the history and the pinned folders with one command", async () => {
    await homeSnapshot(20);
    expect(invoke).toHaveBeenLastCalledWith("home_snapshot", { limit: 20 });
  });
});

describe("focus back", () => {
  it("reads again once when the window shows again and gets the focus", async () => {
    const handler = vi.fn();
    const stop = await onFocusBack(handler);
    handlers.focus({ payload: true });
    expect(handler).not.toHaveBeenCalled();

    handlers.focus({ payload: false });
    handlers.resumed();
    handlers.focus({ payload: true });
    expect(handler).toHaveBeenCalledTimes(1);

    handlers.focus({ payload: false });
    handlers.focus({ payload: true });
    handlers.resumed();
    expect(handler).toHaveBeenCalledTimes(2);
    stop();
  });

  it("serves every handler with one pair of listeners, which stop with the last", async () => {
    const [first, second] = [vi.fn(), vi.fn()];
    handlers.started = handlers.stopped = 0;
    const stopFirst = await onFocusBack(first);
    const stopSecond = await onFocusBack(second);
    expect(handlers.started).toBe(2);
    handlers.focus({ payload: false });
    handlers.focus({ payload: true });
    expect(first).toHaveBeenCalledTimes(1);
    expect(second).toHaveBeenCalledTimes(1);

    stopFirst();
    handlers.focus({ payload: false });
    handlers.focus({ payload: true });
    expect(first).toHaveBeenCalledTimes(1);
    expect(second).toHaveBeenCalledTimes(2);
    expect(handlers.stopped).toBe(0);
    stopSecond();
    await vi.waitFor(() => expect(handlers.stopped).toBe(2));
  });
});
