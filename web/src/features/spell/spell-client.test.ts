import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { SuggestionResult } from "../../../wasm/spell_wasm.js";
import { SpellClient } from "./spell-client";
import type { SuggestRequest, WorkerResponse } from "./spell-protocol";

const worker = {
  postMessage: vi.fn<(request: SuggestRequest) => void>(),
  terminate: vi.fn<() => void>(),
  onmessage: vi.fn<(event: { data: WorkerResponse }) => void>(),
  onerror: vi.fn<(event: { message: string }) => void>(),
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
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

const result: SuggestionResult = { spelling: "NoWord", edit: null, suggestions: [] };

test("When saving indexes fails then spelling should keep the current query and skip registration", async () => {
  vi.stubEnv("PROD", true);
  const register = vi.fn<ServiceWorkerContainer["register"]>();
  const serviceWorker = Object.assign(new EventTarget(), {
    register,
    getRegistration: () => Promise.resolve(undefined),
  });
  vi.stubGlobal("navigator", { serviceWorker });
  vi.stubGlobal("caches", {});
  const client = new SpellClient();
  worker.onmessage({ data: { type: "ready" } });
  client.suggest("mist", 5);
  const snapshot = client.getSnapshot();

  worker.onmessage({ data: { type: "indexes-not-saved" } });
  await Promise.resolve();

  expect(register).not.toHaveBeenCalled();
  expect(client.offline.getSnapshot().current).toBe("failed");
  expect(client.getSnapshot()).toBe(snapshot);
  client.dispose();
});

test("When Nerd Mode changes mid-query then the client should refresh only the latest edit and discard stale evidence", () => {
  const client = new SpellClient();
  worker.onmessage({ data: { type: "ready" } });
  client.suggest("mistor", 6);
  client.suggest("mistory", 6);

  client.setNerdMode(true);
  worker.onmessage({ data: { type: "result", revision: 1, result } });

  expect(worker.postMessage).toHaveBeenLastCalledWith({
    input: "mistory",
    limit: 6,
    revision: 3,
    explain: true,
  });
  expect(client.getSnapshot()).toMatchObject({ result: null });

  client.setNerdMode(false);
  worker.onmessage({ data: { type: "result", revision: 3, result: { ...result, engineMs: 1 } } });

  expect(worker.postMessage).toHaveBeenLastCalledWith({ input: "mistory", limit: 6, revision: 4 });
  expect(client.getSnapshot()).toMatchObject({ result: null });
});

test("When Nerd Mode is canceled during a refresh then late evidence should be discarded without another query", () => {
  const client = new SpellClient();
  worker.onmessage({ data: { type: "ready" } });
  client.suggest("mistory", 6);
  worker.onmessage({ data: { type: "result", revision: 1, result } });
  client.setNerdMode(true);
  worker.postMessage.mockClear();

  client.setNerdMode(false);
  worker.onmessage({ data: { type: "result", revision: 2, result: { ...result, engineMs: 1 } } });

  expect(worker.postMessage).not.toHaveBeenCalled();
  expect(client.getSnapshot()).toMatchObject({ result, lastQuery: undefined });
});

test("When edits precede readiness then only the latest input should be sent", () => {
  const client = new SpellClient();
  client.suggest("fl", 5);
  client.suggest("f", 0);
  expect(worker.postMessage).not.toHaveBeenCalled();

  worker.onmessage({ data: { type: "ready" } });

  expect(worker.postMessage).toHaveBeenCalledExactlyOnceWith({ revision: 2, input: "f", limit: 0 });
});

test("When replies arrive out of order then only the active request should release the next edit", () => {
  const client = new SpellClient();
  worker.onmessage({ data: { type: "ready" } });
  client.suggest("a", 1);
  client.suggest("ab", 1);
  client.suggest("a", 1);
  const waiting = client.getSnapshot();

  worker.onmessage({ data: { type: "result", revision: 3, result } });
  expect(worker.postMessage).toHaveBeenCalledTimes(1);
  worker.onmessage({ data: { type: "result", revision: 1, result } });
  expect(worker.postMessage).toHaveBeenLastCalledWith({ revision: 3, input: "a", limit: 1 });
  expect(client.getSnapshot()).toBe(waiting);

  client.suggest("", 1);
  worker.onmessage({ data: { type: "result", revision: 1, result } });
  expect(worker.postMessage).toHaveBeenCalledTimes(2);
  worker.onmessage({ data: { type: "result", revision: 3, result } });
  worker.onmessage({ data: { type: "result", revision: 4, result } });

  expect(client.getSnapshot()).toEqual({ status: "ready", revision: 4, result });
});

test("When editing after a result then the previous selection should be invalid immediately", () => {
  const client = new SpellClient();
  worker.onmessage({ data: { type: "ready" } });
  client.suggest("", 5);
  worker.onmessage({ data: { type: "result", revision: 1, result } });

  client.suggest("a", 5);

  expect(client.getSnapshot()).toEqual({ status: "ready", revision: 2, result: null });
});

test("When invalidated while busy then the pending query and active reply should be discarded", () => {
  const client = new SpellClient();
  worker.onmessage({ data: { type: "ready" } });
  client.suggest("a", 1);
  client.suggest("ab", 1);

  client.invalidate();
  worker.onmessage({ data: { type: "result", revision: 1, result } });

  expect(worker.postMessage).toHaveBeenCalledTimes(1);
  expect(client.getSnapshot()).toEqual({ status: "ready", revision: 3, result: null });
});

test("When initialization fails then subsequent edits should preserve the error until reload", () => {
  const client = new SpellClient();
  const listener = vi.fn<() => void>();
  client.subscribe(listener);

  worker.onmessage({ data: { type: "error", message: "Missing lexicon" } });
  client.suggest("f", 5);

  expect(client.getSnapshot()).toMatchObject({
    status: "error",
    phase: "startup",
    message: "Missing lexicon",
  });
  expect(listener).toHaveBeenCalledOnce();
  expect(worker.terminate).toHaveBeenCalledOnce();
});

test("When the worker crashes then former subscribers should not be notified", () => {
  const client = new SpellClient();
  worker.onmessage({ data: { type: "ready" } });
  const listener = vi.fn<() => void>();
  const unsubscribe = client.subscribe(listener);
  unsubscribe();

  worker.onerror({ message: "Worker crashed" });

  expect(client.getSnapshot()).toMatchObject({
    status: "error",
    phase: "runtime",
    message: "Worker crashed",
  });
  expect(listener).not.toHaveBeenCalled();
});

test("When disposed then the worker should terminate and late replies should be ignored", () => {
  const client = new SpellClient();
  const listener = vi.fn<() => void>();
  client.subscribe(listener);

  client.dispose();
  worker.onmessage({ data: { type: "ready" } });

  expect(worker.terminate).toHaveBeenCalledOnce();
  expect(client.getSnapshot().status).toBe("loading");
  expect(listener).not.toHaveBeenCalled();
});
