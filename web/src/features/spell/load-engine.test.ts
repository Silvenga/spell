import { afterEach, expect, test, vi } from "vitest";
import { loadEngine } from "./load-engine";

vi.mock("../../../wasm/spell_wasm.js", () => ({
  default: () => new Promise((resolve) => setTimeout(resolve, 30)),
  Engine: class {
    constructor() {
      vi.advanceTimersByTime(5);
    }

    statistics() {
      return { version: 1, counts: [] };
    }
  },
}));

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test.each([
  { indexMs: 50, totalMs: 55 },
  { indexMs: 20, totalMs: 35 },
])(
  "When the last index body takes $indexMs ms then late inspection should report independent startup timings",
  async ({ indexMs, totalMs }) => {
    vi.useFakeTimers();
    vi.stubGlobal("__ENGLISH_INDEXES__", {
      lexicon: { url: "lexicon.a.index" },
      correction: { url: "correction.b.index" },
      completion: { url: "completion.c.index" },
    });
    vi.stubGlobal("fetch", async (url: string) => ({
      ok: true,
      async arrayBuffer() {
        const delay = url === "correction.b.index" ? indexMs : 10;
        await new Promise((resolve) => setTimeout(resolve, delay));
        return new ArrayBuffer(1);
      },
    }));

    const loading = loadEngine();
    await vi.runAllTimersAsync();
    const { inspect } = await loading;
    vi.advanceTimersByTime(1000);

    expect(inspect()).toMatchObject({
      startupMs: totalMs,
      indexLoadMs: indexMs,
      wasmInitMs: 30,
      constructionMs: 5,
    });
  },
);
