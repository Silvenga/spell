import { loadEngine } from "./load-engine";
import type { SuggestRequest, WorkerResponse } from "./spell-protocol";

function send(response: WorkerResponse) {
  self.postMessage(response);
}

function reportError(error: unknown) {
  send({ type: "error", message: error instanceof Error ? error.message : String(error) });
}

try {
  const engine = await loadEngine();
  self.onmessage = ({ data }: MessageEvent<SuggestRequest>) => {
    const { revision, input, limit } = data;
    try {
      send({ type: "result", revision, result: engine.suggest(input, limit) });
    } catch (error) {
      reportError(error);
    }
  };
  send({ type: "ready" });
} catch (error) {
  reportError(error);
}
