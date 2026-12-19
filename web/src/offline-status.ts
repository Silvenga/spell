import { CHECK_OFFLINE } from "./offline";

type Inventory = "ready" | "missing" | "unknown" | "checking";
type OfflineSnapshot = {
  current: Inventory | "unsupported" | "preparing" | "failed";
  update: Inventory | "none" | "preparing" | "failed";
};

export function reopeningStatus({ current, update }: OfflineSnapshot) {
  // A waiting worker replaces the current version when the last client closes, even after eviction.
  if (update === "missing" || update === "unknown" || update === "checking") {
    return update;
  }
  return current;
}

function checkInventory(worker: ServiceWorker, signal: AbortSignal) {
  return new Promise<Inventory>((resolve) => {
    const { port1, port2 } = new MessageChannel();
    // A previous release may have no status handler.
    const timeout = window.setTimeout(cancel, 2500);
    function cancel() {
      finish("unknown");
    }
    function finish(result: Inventory) {
      window.clearTimeout(timeout);
      signal.removeEventListener("abort", cancel);
      port1.close();
      resolve(result);
    }
    signal.addEventListener("abort", cancel);
    port1.onmessage = ({ data }: MessageEvent<unknown>) => {
      finish(typeof data === "boolean" ? (data ? "ready" : "missing") : "unknown");
    };
    try {
      worker.postMessage(CHECK_OFFLINE, [port2]);
    } catch {
      port2.close();
      cancel();
    }
  });
}

export class OfflineStatus {
  private snapshot: OfflineSnapshot = { current: "checking", update: "none" };
  private readonly listeners = new Set<() => void>();
  private readonly inventories = new WeakMap<ServiceWorker, Inventory>();
  private readonly lifetime = new AbortController();
  private watch = new AbortController();
  private unregistered: "preparing" | "failed" | "missing" = "preparing";
  private updateFailed = false;
  private revision = 0;

  constructor() {
    if (!import.meta.env.PROD || !("serviceWorker" in navigator) || !("caches" in window)) {
      this.snapshot = { current: "unsupported", update: "none" };
      return;
    }
    const { signal } = this.lifetime;
    try {
      navigator.serviceWorker.addEventListener("controllerchange", this.refresh, { signal });
      document.addEventListener(
        "visibilitychange",
        () => {
          if (!document.hidden) {
            void this.refresh();
          }
        },
        { signal },
      );
      void this.refresh();
    } catch {
      this.snapshot = { current: "unknown", update: "none" };
    }
  }

  getSnapshot = () => this.snapshot;

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  dispose() {
    this.lifetime.abort();
    this.watch.abort();
    this.listeners.clear();
  }

  preparationFailed() {
    if (this.unregistered === "preparing") {
      this.unregistered = "failed";
    }
    void this.refresh();
  }

  async register() {
    if (this.snapshot.current === "unsupported") {
      return;
    }
    try {
      const registration = await navigator.serviceWorker.register("/sw.js");
      this.observe(registration);
    } catch {
      this.preparationFailed();
    }
  }

  refresh = async () => {
    if (this.snapshot.current === "unsupported") {
      return;
    }
    const revision = ++this.revision;
    try {
      const registration = await navigator.serviceWorker.getRegistration();
      if (revision === this.revision) {
        this.observe(registration);
      }
    } catch {
      if (revision === this.revision && !this.lifetime.signal.aborted) {
        this.watch.abort();
        this.publish({ current: "unknown", update: "none" });
      }
    }
  };

  private observe(registration: ServiceWorkerRegistration | undefined) {
    if (this.lifetime.signal.aborted) {
      return;
    }
    this.revision++;
    this.watch.abort();
    this.watch = new AbortController();
    const { signal } = this.watch;
    if (!registration) {
      this.publish({ current: this.unregistered, update: "none" });
      return;
    }

    const { active, installing, waiting } = registration;
    if (installing || waiting) {
      this.updateFailed = false;
    }
    const changed = () => {
      if (installing?.state === "redundant" && !registration.waiting && !registration.installing) {
        if (active) {
          this.updateFailed = true;
        } else {
          this.unregistered = "failed";
        }
      }
      this.observe(registration);
    };
    registration.addEventListener("updatefound", changed, { signal });
    for (const worker of [active, installing, waiting]) {
      worker?.addEventListener("statechange", changed, { signal });
    }

    if (!active) {
      const current = installing || waiting ? "preparing" : this.unregistered;
      this.publish({ current, update: "none" });
      return;
    }
    this.unregistered = "missing";
    const next: OfflineSnapshot = {
      current:
        active.state === "activated" ? (this.inventories.get(active) ?? "checking") : "preparing",
      update: this.updateFailed ? "failed" : "none",
    };
    if (waiting) {
      next.update = this.inventories.get(waiting) ?? "checking";
      this.check(waiting, "update", signal);
    } else if (installing) {
      next.update = "preparing";
    }
    if (active.state === "activated") {
      this.check(active, "current", signal);
    }
    this.publish(next);
  }

  private check(worker: ServiceWorker, key: keyof OfflineSnapshot, signal: AbortSignal) {
    void checkInventory(worker, signal)
      .catch(() => "unknown" as const)
      .then((state) => {
        if (!signal.aborted) {
          this.inventories.set(worker, state);
          this.publish({ ...this.snapshot, [key]: state });
        }
      });
  }

  private publish(snapshot: OfflineSnapshot) {
    if (snapshot.current === this.snapshot.current && snapshot.update === this.snapshot.update) {
      return;
    }
    this.snapshot = snapshot;
    for (const listener of this.listeners) {
      listener();
    }
  }
}
