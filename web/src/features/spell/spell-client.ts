import { OfflineStatus } from "../../offline-status";
import type { SpellSnapshot, SuggestRequest, WorkerResponse } from "./spell-protocol";

export class SpellClient {
  readonly offline = new OfflineStatus();
  private worker: Worker | null = null;
  private snapshot: SpellSnapshot = { status: "loading", revision: 0 };
  private readonly listeners = new Set<() => void>();
  private inFlight: number | null = null;
  private pending: SuggestRequest | null = null;
  private latest: { input: string; limit: number } | null = null;
  private nerdMode = false;
  private sentAt = 0;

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

  setNerdMode(enabled: boolean) {
    if (this.nerdMode === enabled) {
      return;
    }
    this.nerdMode = enabled;
    if (enabled && this.snapshot.status === "ready" && !this.snapshot.database) {
      this.worker?.postMessage("inspect");
    }
    if (!this.latest) {
      return;
    }
    if (this.snapshot.status !== "ready" || !this.snapshot.result) {
      this.edit(this.latest);
      return;
    }

    // Invalidate older explanations without invalidating the current replacements.
    const revision = this.snapshot.revision + 1;
    this.pending = enabled ? { ...this.latest, revision } : null;
    let result = this.snapshot.result;
    if (!enabled && result.engineMs != null) {
      result = {
        spelling: result.spelling,
        edit: result.edit,
        suggestions: result.suggestions.map(({ metadata: _metadata, ...suggestion }) => suggestion),
      };
    }
    this.publish({ ...this.snapshot, revision, result, lastQuery: undefined });
    this.dispatch();
  }

  invalidate() {
    this.edit(null);
  }

  dispose() {
    this.stop();
    this.offline.dispose();
    this.listeners.clear();
  }

  private stop() {
    this.worker?.terminate();
    this.worker = null;
    this.pending = null;
    this.latest = null;
    this.inFlight = null;
  }

  private edit(request: { input: string; limit: number } | null) {
    if (!this.worker) {
      return;
    }
    const revision = this.snapshot.revision + 1;
    this.latest = request;
    this.pending = request && { ...request, revision };
    if (this.snapshot.status === "ready") {
      const lastQuery = this.nerdMode ? this.snapshot.lastQuery : undefined;
      this.publish({ ...this.snapshot, revision, result: null, lastQuery });
      this.dispatch();
    } else {
      this.publish({ status: "loading", revision });
    }
  }

  private dispatch() {
    if (!this.worker || this.inFlight !== null || !this.pending) {
      return;
    }
    this.inFlight = this.pending.revision;
    if (this.nerdMode) {
      this.pending.explain = true;
      this.sentAt = performance.now();
    }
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
        void this.offline.register();
        return;
      case "indexes-not-saved":
        this.offline.preparationFailed();
        return;
      case "error":
        this.fail(response.message);
        return;
      case "ready":
        if (this.snapshot.status !== "loading") {
          return;
        }
        this.publish({ status: "ready", revision, result: null });
        if (this.nerdMode) {
          this.worker.postMessage("inspect");
        }
        break;
      case "database":
        if (this.snapshot.status === "ready") {
          this.publish({ ...this.snapshot, database: response.database });
        }
        return;
      case "result":
        if (response.revision !== this.inFlight) {
          return;
        }
        this.inFlight = null;
        if (response.revision === revision && this.snapshot.status === "ready") {
          const { result } = response;
          let lastQuery;
          if (result.engineMs != null) {
            const receivedAt = performance.now();
            lastQuery = {
              spelling: result.spelling,
              engineMs: result.engineMs,
              roundTripMs: receivedAt - this.sentAt,
              receivedAt,
            };
          }
          this.publish({ ...this.snapshot, result, lastQuery });
        }
        break;
    }
    this.dispatch();
  }

  private fail(message: string) {
    this.stop();
    this.offline.preparationFailed();
    const phase = this.snapshot.status === "loading" ? "startup" : "runtime";
    this.publish({ status: "error", revision: this.snapshot.revision, message, phase });
  }

  private publish(snapshot: SpellSnapshot) {
    this.snapshot = snapshot;
    for (const listener of this.listeners) {
      listener();
    }
  }
}
