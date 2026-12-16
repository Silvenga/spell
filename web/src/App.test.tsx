import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "./App";
import { SpellClient } from "./features/spell/spell-client";
import type { SuggestRequest, WorkerResponse } from "./features/spell/spell-protocol";

const worker = {
  postMessage: vi.fn<(request: SuggestRequest) => void>(),
  onmessage: vi.fn<(event: { data: WorkerResponse }) => void>(),
};

beforeEach(() => {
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
});

function respond(precedingText: string, originalWord: string, words: string[]) {
  const { revision, input } = worker.postMessage.mock.lastCall![0];
  act(() =>
    worker.onmessage({
      data: {
        type: "result",
        revision,
        result: {
          spelling: words.includes(originalWord) ? "Known" : "Unknown",
          edit: { input, precedingText, originalWord },
          suggestions: words.map((word) => ({
            text: precedingText + word,
            word,
            selectionStart: precedingText.length,
            selectionEnd: precedingText.length + word.length,
          })),
        },
      },
    }),
  );
}

test("When the app opens then the heading should identify Spell", () => {
  expect(screen.getByRole("heading").textContent).toBe("Spell");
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
