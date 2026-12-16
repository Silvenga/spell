import type { Artifact, EnglishIndexes } from "../../../scripts/english-indexes";
import init, { Engine } from "../../../wasm/spell_wasm.js";
import { openOfflineCache } from "../../offline";

declare const __ENGLISH_INDEXES__: EnglishIndexes;

async function measure<T>(operation: () => Promise<T>) {
  const start = performance.now();
  const value = await operation();
  return { value, ms: performance.now() - start };
}

async function fetchIndex({ url, integrity }: Artifact) {
  try {
    const response = await fetch(url, { integrity });
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
    return { url, bytes: new Uint8Array(await response.arrayBuffer()) };
  } catch (cause) {
    throw new Error(`Cannot load ${url}: ${cause}`, { cause });
  }
}

async function saveIndexes(indexes: { url: string; bytes: Uint8Array<ArrayBuffer> }[]) {
  const { cache, urls } = await openOfflineCache();
  for (const { url, bytes } of indexes) {
    if (!urls.has(self.location.origin + url)) {
      const response = new Response(bytes, {
        headers: { "Content-Type": "application/octet-stream" },
      });
      await cache.put(url, response);
    }
  }
}

export async function loadEngine() {
  const start = performance.now();
  const indexes = __ENGLISH_INDEXES__;
  if ("error" in indexes) {
    throw new Error(indexes.error);
  }

  const [loading, wasm] = await Promise.all([
    measure(() =>
      Promise.all([
        fetchIndex(indexes.lexicon),
        fetchIndex(indexes.correction),
        fetchIndex(indexes.completion),
      ]),
    ),
    measure(init),
  ]);
  const [lexicon, correction, completion] = loading.value;
  const constructionStart = performance.now();
  const engine = new Engine(lexicon.bytes, correction.bytes, completion.bytes);
  const end = performance.now();
  const timings = {
    startupMs: end - start,
    indexLoadMs: loading.ms,
    wasmInitMs: wasm.ms,
    constructionMs: end - constructionStart,
  };
  const saved = import.meta.env.PROD ? saveIndexes([lexicon, correction, completion]) : undefined;
  const sizes = {
    lexicon: lexicon.bytes.byteLength,
    correction: correction.bytes.byteLength,
    completion: completion.bytes.byteLength,
  };
  return {
    engine,
    saved,
    inspect() {
      const files = (["lexicon", "correction", "completion"] as const).map((name) => ({
        name,
        bytes: sizes[name],
        digest: indexes[name].url.split(".")[1]!,
      }));
      return { ...engine.statistics(), files, ...timings };
    },
  };
}
