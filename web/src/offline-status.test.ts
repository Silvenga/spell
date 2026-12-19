import { afterEach, expect, test, vi } from "vitest";
import { OfflineStatus, reopeningStatus } from "./offline-status";

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
});

test("When a waiting version loses an asset then reopening should reflect the incomplete replacement", () => {
  const status = reopeningStatus({ current: "ready", update: "missing" });

  expect(status).toBe("missing");
});

test("When an update fails to install then reopening should use the current version", () => {
  const status = reopeningStatus({ current: "ready", update: "failed" });

  expect(status).toBe("ready");
});

test("When an inventory check outlives the client then its reply should be ignored", async () => {
  vi.useFakeTimers();
  vi.stubEnv("PROD", true);
  vi.stubGlobal("caches", {});
  const request = Promise.withResolvers<MessagePort>();
  const active = Object.assign(new EventTarget(), {
    state: "activated",
    postMessage: (_request: string, [port]: MessagePort[]) => request.resolve(port!),
  });
  const registration = Object.assign(new EventTarget(), { active });
  const serviceWorker = Object.assign(new EventTarget(), { getRegistration: () => registration });
  vi.stubGlobal("navigator", { serviceWorker });
  const status = new OfflineStatus();
  const port = await request.promise;
  const snapshot = status.getSnapshot();

  status.dispose();
  port.postMessage(true);
  await vi.runAllTimersAsync();

  expect(status.getSnapshot()).toBe(snapshot);
});

test("When the waiting worker never replies then reopening should remain uncertain after timeout", async () => {
  vi.useFakeTimers();
  vi.stubEnv("PROD", true);
  vi.stubGlobal("caches", {});
  const active = Object.assign(new EventTarget(), {
    state: "activated",
    postMessage: (_request: string, [port]: MessagePort[]) => port!.postMessage(true),
  });
  const waiting = Object.assign(new EventTarget(), {
    state: "installed",
    postMessage: () => undefined,
  });
  const registration = Object.assign(new EventTarget(), { active, waiting });
  const serviceWorker = Object.assign(new EventTarget(), { getRegistration: () => registration });
  vi.stubGlobal("navigator", { serviceWorker });
  const status = new OfflineStatus();
  const ready = Promise.withResolvers<void>();
  status.subscribe(() => {
    if (status.getSnapshot().current === "ready") {
      ready.resolve();
    }
  });

  await ready.promise;
  const checking = reopeningStatus(status.getSnapshot());
  await vi.runAllTimersAsync();

  expect(checking).toBe("checking");
  expect(status.getSnapshot()).toEqual({ current: "ready", update: "unknown" });
  expect(reopeningStatus(status.getSnapshot())).toBe("unknown");
  status.dispose();
});
