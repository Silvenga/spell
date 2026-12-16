import type { SpellSnapshot, SuggestRequest, WorkerResponse } from "./spell-protocol";

export class SpellClient {
  private worker: Worker | null = null;
  private snapshot: SpellSnapshot = { status: "loading", revision: 0 };
  private readonly listeners = new Set<() => void>();
  private inFlight: number | null = null;
  private pending: SuggestRequest | null = null;

  constructor() {
    try {
      this.worker = new Worker(new URL("./spell.worker.ts", import.meta.url), { type: "module" });
      this.worker.onmessage = ({ data }: MessageEvent<WorkerResponse>) => this.receive(data);
      this.worker.onerror = (event) => this.fail(event.message || "Spelling worker failed to load");
      this.worker.onmessageerror = () => this.fail("Cannot read spelling worker response");
    } catch (error) {
      this.fail(error instanceof Error ? error.message : String(error));
    }
  }

  getSnapshot = (): SpellSnapshot => this.snapshot;

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  suggest(input: string, limit: number) {
    this.edit({ input, limit });
  }

  invalidate() {
    this.edit(null);
  }

  dispose() {
    this.stop();
    this.listeners.clear();
  }

  private stop() {
    this.worker?.terminate();
    this.worker = null;
    this.pending = null;
    this.inFlight = null;
  }

  private edit(request: Omit<SuggestRequest, "revision"> | null) {
    if (!this.worker) {
      return;
    }
    const revision = this.snapshot.revision + 1;
    this.pending = request && { ...request, revision };
    if (this.snapshot.status === "loading") {
      this.publish({ status: "loading", revision });
    } else {
      this.publish({ status: "ready", revision, result: null });
      this.dispatch();
    }
  }

  private dispatch() {
    if (!this.worker || this.inFlight !== null || !this.pending) {
      return;
    }
    this.inFlight = this.pending.revision;
    this.worker.postMessage(this.pending);
    this.pending = null;
  }

  private receive(response: WorkerResponse) {
    if (!this.worker) {
      return;
    }
    const { revision } = this.snapshot;
    switch (response.type) {
      case "indexes-saved":
        if ("serviceWorker" in navigator) {
          void navigator.serviceWorker.register("/sw.js").catch(() => undefined);
        }
        return;
      case "error":
        this.fail(response.message);
        return;
      case "ready":
        if (this.snapshot.status !== "loading") {
          return;
        }
        this.publish({ status: "ready", revision, result: null });
        break;
      case "result":
        if (response.revision !== this.inFlight) {
          return;
        }
        this.inFlight = null;
        if (response.revision === revision) {
          this.publish({ status: "ready", revision, result: response.result });
        }
        break;
    }
    this.dispatch();
  }

  private fail(message: string) {
    this.stop();
    this.publish({ status: "error", revision: this.snapshot.revision, message });
  }

  private publish(snapshot: SpellSnapshot) {
    this.snapshot = snapshot;
    for (const listener of this.listeners) {
      listener();
    }
  }
}
