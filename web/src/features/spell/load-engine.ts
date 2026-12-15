import type { Artifact, EnglishIndexes } from "../../../scripts/english-indexes";
import init, { Engine } from "../../../wasm/spell_wasm.js";

declare const __ENGLISH_INDEXES__: EnglishIndexes;

async function fetchIndex({ url, integrity }: Artifact): Promise<Uint8Array> {
  try {
    const response = await fetch(url, { integrity });
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
    return new Uint8Array(await response.arrayBuffer());
  } catch (cause) {
    throw new Error(`Cannot load ${url}: ${cause}`, { cause });
  }
}

export async function loadEngine(): Promise<Engine> {
  const indexes = __ENGLISH_INDEXES__;
  if ("error" in indexes) {
    throw new Error(indexes.error);
  }

  const [lexicon, correction, completion] = await Promise.all([
    fetchIndex(indexes.lexicon),
    fetchIndex(indexes.correction),
    fetchIndex(indexes.completion),
    init(),
  ]);
  return new Engine(lexicon, correction, completion);
}
