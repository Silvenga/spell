import { loadEngine } from "./load-engine";
import type { SuggestRequest, WorkerResponse } from "./spell-protocol";

function send(response: WorkerResponse) {
  self.postMessage(response);
}

function reportError(error: unknown) {
  send({ type: "error", message: error instanceof Error ? error.message : String(error) });
}

try {
  const { engine, saved, inspect } = await loadEngine();
  self.onmessage = ({ data }: MessageEvent<SuggestRequest | "inspect">) => {
    try {
      if (data === "inspect") {
        send({ type: "database", database: inspect() });
        return;
      }
      const { revision, input, limit, explain } = data;
      const result = explain ? engine.explain(input, limit) : engine.suggest(input, limit);
      send({ type: "result", revision, result });
    } catch (error) {
      reportError(error);
    }
  };
  send({ type: "ready" });
  if (saved) {
    void saved.then(
      () => send({ type: "indexes-saved" }),
      () => send({ type: "indexes-not-saved" }),
    );
  }
} catch (error) {
  reportError(error);
}
