import { act, cleanup, renderHook } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SpellClient } from "./spell-client";
import type { SuggestRequest, WorkerResponse } from "./spell-protocol";
import { useSpell } from "./useSpell";

const worker = {
  postMessage: vi.fn<(request: SuggestRequest) => void>(),
  terminate: vi.fn<() => void>(),
  onmessage: vi.fn<(event: { data: WorkerResponse }) => void>(),
};

beforeEach(() => {
  vi.stubGlobal(
    "Worker",
    vi.fn(function () {
      return worker;
    }),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

test("When composing then only the committed text should be queried once", () => {
  const client = new SpellClient();
  const { result } = renderHook(() => useSpell(client, 5));
  act(() => worker.onmessage({ data: { type: "ready" } }));

  act(() => {
    result.current.onCompositionStart();
    result.current.onEdit("e");
    result.current.onEdit("é");
  });
  expect(worker.postMessage).not.toHaveBeenCalled();

  act(() => {
    result.current.onCompositionEnd("é");
    result.current.onEdit("é");
    worker.onmessage({
      data: {
        type: "result",
        revision: client.getSnapshot().revision,
        result: { spelling: "Known", edit: null, suggestions: [] },
      },
    });
  });

  expect(worker.postMessage).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ input: "é", limit: 5 }),
  );
  expect(result.current.snapshot).toMatchObject({ status: "ready", result: { spelling: "Known" } });
});

test("When blur interrupts composition then the next edit should resume suggestions", () => {
  const client = new SpellClient();
  const { result } = renderHook(() => useSpell(client, 5));
  act(() => {
    worker.onmessage({ data: { type: "ready" } });
    result.current.onCompositionStart();
    result.current.onEdit("e");
  });

  act(() => result.current.onBlur());
  expect(worker.postMessage).not.toHaveBeenCalled();
  act(() => result.current.onEdit("flight"));

  expect(worker.postMessage).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ input: "flight" }),
  );
});

test("When a replacement follows composition then the hook should submit the new text", () => {
  const client = new SpellClient();
  const { result } = renderHook(() => useSpell(client, 1));

  act(() => {
    result.current.onCompositionStart();
    result.current.onCompositionEnd("résume");
    result.current.onEdit("résumé");
    worker.onmessage({ data: { type: "ready" } });
  });

  expect(worker.postMessage).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ input: "résumé" }),
  );
});

test("When an exact match is accepted after composition then the same input should refresh", () => {
  const client = new SpellClient();
  const { result } = renderHook(() => useSpell(client, 1));
  act(() => {
    worker.onmessage({ data: { type: "ready" } });
    result.current.onCompositionStart();
    result.current.onCompositionEnd("flight");
    worker.onmessage({
      data: {
        type: "result",
        revision: client.getSnapshot().revision,
        result: {
          spelling: "Known",
          edit: { input: "flight", precedingText: "", originalWord: "flight" },
          suggestions: [{ text: "flight", word: "flight", selectionStart: 0, selectionEnd: 6 }],
        },
      },
    });
  });

  act(() => result.current.onEdit("flight"));

  expect(worker.postMessage).toHaveBeenCalledTimes(2);
  expect(result.current.snapshot).toMatchObject({ status: "ready", result: null });
});

test("When StrictMode remounts then the hook should reuse the client and observe startup failures", () => {
  const client = new SpellClient();
  const { result, unmount } = renderHook(() => useSpell(client, 5), { wrapper: StrictMode });
  expect(result.current.snapshot.status).toBe("loading");

  act(() => worker.onmessage({ data: { type: "error", message: "Invalid data" } }));

  expect(result.current.snapshot).toMatchObject({ status: "error", message: "Invalid data" });
  unmount();
  expect(Worker).toHaveBeenCalledOnce();
});
