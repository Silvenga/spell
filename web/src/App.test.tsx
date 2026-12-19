import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "./App";
import { SpellClient } from "./features/spell/spell-client";
import type { SuggestRequest, WorkerResponse } from "./features/spell/spell-protocol";

const worker = {
  postMessage: vi.fn<(request: SuggestRequest) => void>(),
  onmessage: vi.fn<(event: { data: WorkerResponse }) => void>(),
};

const synth = Object.assign(new EventTarget(), {
  getVoices: vi.fn<() => { lang: string; localService: boolean }[]>(),
  speak: vi.fn<SpeechSynthesis["speak"]>(),
  cancel: vi.fn<SpeechSynthesis["cancel"]>(),
});

beforeEach(() => {
  synth.getVoices.mockReturnValue([]);
  vi.stubGlobal("speechSynthesis", synth);
  vi.stubGlobal(
    "SpeechSynthesisUtterance",
    class {
      constructor(public text: string) {}
    },
  );
  vi.stubGlobal(
    "Worker",
    vi.fn(function () {
      return worker;
    }),
  );
  render(<App client={new SpellClient()} />);
  act(() => worker.onmessage({ data: { type: "ready" } }));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
  localStorage.clear();
  history.replaceState(null, "", "/");
});

function respond(precedingText: string, originalWord: string, words: string[]) {
  const { revision, input, explain } = worker.postMessage.mock.lastCall![0];
  const metadata: [string, string][] = [["Shared sound", "true"]];
  act(() =>
    worker.onmessage({
      data: {
        type: "result",
        revision,
        result: {
          spelling: words.includes(originalWord) ? "Known" : "Unknown",
          edit: { input, precedingText, originalWord },
          ...(explain && { engineMs: 0 }),
          suggestions: words.map((word) => ({
            text: precedingText + word,
            word,
            selectionStart: precedingText.length,
            selectionEnd: precedingText.length + word.length,
            ...(explain && { metadata }),
          })),
        },
      },
    }),
  );
}

test("When the app opens then the heading should identify Spell", () => {
  expect(screen.getByRole("heading").textContent).toBe("Spell");
});

test("When Nerd Mode is enabled then the app should restore it on the next visit", async () => {
  expect(screen.queryByRole("region", { name: "Diagnostics" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  fireEvent.click(await screen.findByRole("menuitemcheckbox"));
  cleanup();

  render(<App client={new SpellClient()} />);
  act(() => worker.onmessage({ data: { type: "ready" } }));
  fireEvent.change(screen.getByRole("combobox"), { target: { value: "mistory" } });

  expect(worker.postMessage).toHaveBeenLastCalledWith(
    expect.objectContaining({ input: "mistory", explain: true }),
  );
});

test("When Spell opens with #nerd then it should enable diagnostics without saving a preference", async () => {
  cleanup();
  history.replaceState(null, "", "#nerd");

  render(<App client={new SpellClient()} />);
  act(() => worker.onmessage({ data: { type: "ready" } }));

  expect(screen.getByRole("region", { name: "Diagnostics" })).toBeDefined();
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  expect((await screen.findByRole("menuitemcheckbox")).getAttribute("aria-checked")).toBe("true");
  expect(localStorage.getItem("nerdMode")).toBeNull();
});

test("When navigating into and out of #nerd then the app should preserve the input and preference", () => {
  const input = screen.getByRole<HTMLInputElement>("combobox");
  fireEvent.change(input, { target: { value: "mistory" } });

  history.replaceState(null, "", "#nerd");
  fireEvent(window, new HashChangeEvent("hashchange"));
  expect(screen.getByRole("region", { name: "Diagnostics" })).toBeDefined();

  history.replaceState(null, "", "#other");
  fireEvent(window, new HashChangeEvent("hashchange"));
  expect(screen.queryByRole("region", { name: "Diagnostics" })).toBeNull();
  expect(screen.getByRole<HTMLInputElement>("combobox").value).toBe("mistory");
  expect(localStorage.getItem("nerdMode")).toBeNull();
});

test("When switching off with #nerd then Settings should remove the override and save the choice", async () => {
  cleanup();
  localStorage.setItem("nerdMode", "true");
  history.replaceState(null, "", "/?source=bookmark#nerd");
  const historyLength = history.length;
  render(<App client={new SpellClient()} />);
  act(() => worker.onmessage({ data: { type: "ready" } }));

  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  fireEvent.click(await screen.findByRole("menuitemcheckbox"));

  expect(location.hash).toBe("");
  expect(location.search).toBe("?source=bookmark");
  expect(history.length).toBe(historyLength);
  expect(screen.queryByRole("region", { name: "Diagnostics" })).toBeNull();
  expect(localStorage.getItem("nerdMode")).toBe("false");
});

test("When inspecting a different database then Nerd Mode should use its language and source links", async () => {
  const source = {
    name: "Sample dictionary",
    purpose: "Inventory",
    version: "2026",
    url: "https://example.org/dictionary",
    attribution: "Example authors",
    license: "Sample license",
    licenseUrl: "https://example.org/license",
    revisions: ["https://example.org/revision/42"],
  };
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  fireEvent.click(await screen.findByRole("menuitemcheckbox"));

  act(() =>
    worker.onmessage({
      data: {
        type: "database",
        database: {
          version: 1,
          language: "fr",
          sources: [["lexicon", [source]]],
          counts: [],
          decodedBytes: { lexicon: 2097152, correction: 0, completion: 0 },
          files: [{ name: "lexicon", bytes: 524288, digest: "a".repeat(64) }],
          startupMs: 1,
          indexLoadMs: 1,
          wasmInitMs: 1,
          constructionMs: 1,
        },
      },
    }),
  );
  fireEvent.click(screen.getByText("Sources"));
  fireEvent.click(screen.getByText("1 revision"));

  expect(screen.getByText("fr", { selector: "dd" })).toBeDefined();
  expect(screen.getByText(source.version)).toBeDefined();
  fireEvent.click(screen.getByText("0.50 MiB packed"));
  expect(await screen.findByText(/2\.00 MiB decoded/)).toBeDefined();
  expect(screen.getByRole("link", { name: source.name }).getAttribute("href")).toBe(source.url);
  expect(screen.getByRole("link", { name: source.license }).getAttribute("href")).toBe(
    source.licenseUrl,
  );
  expect(screen.getByRole("link", { name: "42" }).getAttribute("href")).toBe(source.revisions[0]);
  expect(worker.postMessage).toHaveBeenCalledExactlyOnceWith("inspect");
});

test("When storage is blocked then Nerd Mode should start off and still work for the page", async () => {
  cleanup();
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new DOMException();
  });
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new DOMException();
  });
  render(<App client={new SpellClient()} />);
  act(() => worker.onmessage({ data: { type: "ready" } }));
  fireEvent.change(screen.getByRole("combobox"), { target: { value: "mistory" } });
  expect(worker.postMessage).toHaveBeenCalledExactlyOnceWith({
    input: "mistory",
    limit: 6,
    revision: 1,
  });
  respond("", "mistory", ["history", "mystery"]);

  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  fireEvent.click(await screen.findByRole("menuitemcheckbox"));

  expect(worker.postMessage).toHaveBeenLastCalledWith({
    input: "mistory",
    limit: 6,
    revision: 2,
    explain: true,
  });
});

test("When Nerd Mode changes then suggestions should stay available in order without requerying on disable", async () => {
  const input = screen.getByRole<HTMLInputElement>("combobox");
  const words = ["flight", "flint"];
  fireEvent.change(input, { target: { value: "fligt" } });
  respond("", "fligt", words);

  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  fireEvent.click(await screen.findByRole("menuitemcheckbox"));

  expect(screen.getAllByRole("option").map((row) => row.ariaLabel)).toEqual(words);
  expect(input.value).toBe("fligt");
  act(() => input.focus());
  fireEvent.keyDown(input, { key: "ArrowDown" });
  const first = screen.getAllByRole("option")[0]!;
  expect(input.getAttribute("aria-activedescendant")).toBe(first.id);

  respond("", "fligt", words);

  expect(input.getAttribute("aria-activedescendant")).toBe(first.id);
  expect(screen.getAllByRole("option").map((row) => row.ariaLabel)).toEqual(words);
  expect(screen.getAllByRole("button", { name: /^Details for/ })).toHaveLength(2);
  worker.postMessage.mockClear();

  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  fireEvent.click(await screen.findByRole("menuitemcheckbox"));

  expect(worker.postMessage).not.toHaveBeenCalled();
  expect(screen.getAllByRole("option").map((row) => row.textContent)).toEqual(words);
  expect(screen.queryByRole("button", { name: /^Details for/ })).toBeNull();
  expect(input.value).toBe("fligt");
});

test("When an explained query is pending then the last measurements should remain visible and old details should be inactive", async () => {
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  fireEvent.click(await screen.findByRole("menuitemcheckbox"));
  const input = screen.getByRole("combobox");
  fireEvent.change(input, { target: { value: "fligt" } });
  act(() =>
    worker.onmessage({
      data: {
        type: "result",
        revision: 1,
        result: {
          spelling: "Unknown",
          engineMs: 1.23,
          edit: { input: "fligt", precedingText: "", originalWord: "fligt" },
          suggestions: [
            {
              text: "flight",
              word: "flight",
              selectionStart: 0,
              selectionEnd: 6,
              metadata: [["Shared sound", "true"]],
            },
          ],
        },
      },
    }),
  );
  const diagnostics = screen.getByRole("region", { name: "Diagnostics" });
  const measurements = diagnostics.textContent;
  expect(measurements).toContain("1.23 ms");
  expect(screen.getByRole("button", { name: "Details for flight" })).toBeDefined();

  fireEvent.change(input, { target: { value: "flig" } });

  expect(diagnostics.textContent).toBe(measurements);
  expect(screen.queryByRole("button", { name: "Details for flight" })).toBeNull();
  expect(screen.getByLabelText("Details for flight").closest("[inert]")).not.toBeNull();
});

test("When composition ends then only the committed text should reach the worker", () => {
  const input = screen.getByRole("combobox");

  fireEvent.compositionStart(input);
  fireEvent.change(input, { target: { value: "e" } });
  fireEvent.keyDown(input, { key: "Enter" });
  fireEvent.change(input, { target: { value: "\u00e9" } });
  expect(worker.postMessage).not.toHaveBeenCalled();
  fireEvent.compositionEnd(input);

  expect(worker.postMessage).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ input: "\u00e9" }),
  );
});

test("When blur interrupts composition then the next change should reach the worker", () => {
  const input = screen.getByRole("combobox");
  fireEvent.compositionStart(input);
  fireEvent.change(input, { target: { value: "e" } });

  fireEvent.blur(input);
  fireEvent.focus(input);
  fireEvent.change(input, { target: { value: "ex" } });

  expect(worker.postMessage).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ input: "ex" }),
  );
});

test("When results include an exact match then the list should preserve engine order until the next edit", () => {
  const input = screen.getByRole("combobox");
  const words = ["flitting", "flits", "flit", "flight", "fit", "flights"];

  fireEvent.change(input, { target: { value: "flit" } });
  expect(worker.postMessage).toHaveBeenCalledExactlyOnceWith({
    input: "flit",
    limit: 6,
    revision: 1,
  });
  respond("", "flit", words);

  expect(screen.getAllByRole("option").map((option) => option.textContent)).toEqual(words);
  fireEvent.change(input, { target: { value: "fli" } });
  expect(screen.queryAllByRole("option")).toHaveLength(0);
});

test("When a reply is delayed then old rows should be immediately inactive and expire after 100 ms", () => {
  vi.useFakeTimers();
  const input = screen.getByRole<HTMLInputElement>("combobox");
  act(() => input.focus());
  fireEvent.change(input, { target: { value: "fligt" } });
  respond("", "fligt", ["flight"]);
  const list = screen.getByRole("listbox");
  fireEvent.keyDown(input, { key: "ArrowDown" });

  fireEvent.change(input, { target: { value: "flig" } });
  fireEvent.click(list.firstElementChild!);
  fireEvent.keyDown(input, { key: "Enter" });

  expect(input.value).toBe("flig");
  expect(screen.queryByRole("option")).toBeNull();
  act(() => vi.advanceTimersByTime(80));
  fireEvent.change(input, { target: { value: "fli" } });
  expect(list.textContent).toBe("flight");
  act(() => vi.advanceTimersByTime(20));
  expect(list.textContent).toBe("");
});

test("When navigating then the highlight should move without editing and reset on the next query", () => {
  const input = screen.getByRole<HTMLInputElement>("combobox");
  act(() => input.focus());
  fireEvent.change(input, { target: { value: "fligt" } });
  respond("", "fligt", ["flight", "flint"]);
  const [first, second] = screen.getAllByRole("option");
  input.setSelectionRange(2, 2);

  fireEvent.keyDown(input, { key: "Enter" });
  expect(input.hasAttribute("aria-activedescendant")).toBe(false);
  fireEvent.keyDown(input, { key: "ArrowDown" });
  expect(input.getAttribute("aria-activedescendant")).toBe(first!.id);
  fireEvent.keyDown(input, { key: "ArrowDown" });
  expect(input.getAttribute("aria-activedescendant")).toBe(second!.id);
  fireEvent.keyDown(input, { key: "ArrowUp" });

  expect(input.getAttribute("aria-activedescendant")).toBe(first!.id);
  expect(input.value).toBe("fligt");
  expect(input.selectionStart).toBe(2);
  expect(document.activeElement).toBe(input);
  fireEvent.change(input, { target: { value: "flig" } });
  respond("", "flig", ["flight"]);
  expect(input.hasAttribute("aria-activedescendant")).toBe(false);
});

test("When a suggestion is highlighted then pronunciation should read the entire input without accepting it", () => {
  const writeText = vi.fn<Clipboard["writeText"]>();
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  const input = screen.getByRole<HTMLInputElement>("combobox");
  act(() => input.focus());
  fireEvent.change(input, { target: { value: "time of fligt" } });
  respond("time of ", "fligt", ["flight", "flint"]);
  fireEvent.keyDown(input, { key: "ArrowDown" });
  input.setSelectionRange(8, 11);
  synth.getVoices.mockReturnValue([{ lang: "en", localService: true }]);
  act(() => synth.dispatchEvent(new Event("voiceschanged")));
  const button = screen.getByRole("button", { name: "Read aloud" });

  fireEvent.click(button);

  expect(synth.speak).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ text: "time of fligt" }),
  );
  expect(writeText).not.toHaveBeenCalled();
  expect(input.value).toBe("time of fligt");
  expect([input.selectionStart, input.selectionEnd]).toEqual([8, 11]);
  expect(document.activeElement).toBe(input);
  expect(input.getAttribute("aria-activedescendant")).toBe(screen.getAllByRole("option")[0]!.id);
  fireEvent.change(input, { target: { value: "time of flig" } });
  expect(synth.cancel).toHaveBeenCalledOnce();
  fireEvent.click(button);
  expect(synth.speak).toHaveBeenLastCalledWith(expect.objectContaining({ text: "time of flig" }));
});

test("When Enter accepts a correction then it should copy and select only the final word", async () => {
  const writeText = vi.fn<Clipboard["writeText"]>().mockResolvedValue(undefined);
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  const input = screen.getByRole<HTMLInputElement>("combobox");
  act(() => input.focus());
  fireEvent.change(input, { target: { value: "time of fligt" } });
  respond("time of ", "fligt", ["flight"]);

  fireEvent.keyDown(input, { key: "ArrowDown" });
  await act(async () => {
    fireEvent.keyDown(input, { key: "Enter" });
  });

  expect(input.value).toBe("time of flight");
  expect(writeText).toHaveBeenCalledExactlyOnceWith("flight");
  expect([input.selectionStart, input.selectionEnd]).toEqual([8, 14]);
  expect(document.activeElement).toBe(input);
  expect(worker.postMessage).toHaveBeenLastCalledWith({
    input: "time of flight",
    revision: 2,
    limit: 6,
  });
});

test("When copying fails then a clicked word should stay selected after Unicode context", async () => {
  vi.stubGlobal("navigator", { clipboard: undefined });
  const input = screen.getByRole<HTMLInputElement>("combobox");
  const context = "\u{1F6EB} caf\u00e9  ";
  fireEvent.change(input, { target: { value: context } });
  respond(context, "", ["flight"]);

  fireEvent.click(screen.getByRole("option"));

  expect(document.activeElement).toBe(input);
  expect(input.value).toBe(context + "flight");
  expect([input.selectionStart, input.selectionEnd]).toEqual([9, 15]);
  expect(screen.getByRole("status").textContent).toContain("manually");
});

test("When editing after exact acceptance then a late copy result should be ignored", async () => {
  const copy = Promise.withResolvers<void>();
  vi.stubGlobal("navigator", { clipboard: { writeText: () => copy.promise } });
  const input = screen.getByRole("combobox");
  fireEvent.change(input, { target: { value: "flight" } });
  respond("", "flight", ["flight"]);

  fireEvent.click(screen.getByRole("option"));
  expect(worker.postMessage).toHaveBeenCalledTimes(2);
  respond("", "flight", ["flight"]);
  fireEvent.change(input, { target: { value: "new" } });
  await act(async () => copy.resolve());

  expect(screen.getByRole("status").textContent).not.toContain("flight");
});

test("When the top result visibly extends the input then only unmodified Right should append without copying", () => {
  const writeText = vi.fn<Clipboard["writeText"]>();
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  vi.stubGlobal("matchMedia", () => new EventTarget());
  const input = screen.getByRole<HTMLInputElement>("combobox");
  vi.spyOn(input, "clientWidth", "get").mockReturnValue(400);
  act(() => input.focus());
  fireEvent.change(input, { target: { value: "time of flit" } });
  respond("time of ", "flit", ["flitting", "flits", "flit"]);

  fireEvent.keyDown(input, { key: "ArrowRight", ctrlKey: true });
  expect(input.value).toBe("time of flit");
  fireEvent.keyDown(input, { key: "ArrowRight" });

  expect(input.value).toBe("time of flitting");
  expect([input.selectionStart, input.selectionEnd]).toEqual([16, 16]);
  expect(writeText).not.toHaveBeenCalled();
  expect(worker.postMessage.mock.lastCall![0].input).toBe("time of flitting");
});
