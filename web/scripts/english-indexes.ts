import { Buffer } from "node:buffer";

export type Artifact = { url: string; integrity: string };

export type EnglishIndexes =
  | { lexicon: Artifact; correction: Artifact; completion: Artifact }
  | { error: string };

export function englishIndexes(files: string[]): EnglishIndexes {
  const artifacts = new Map<string, Artifact>();
  for (const name of files) {
    const [, kind, digest] =
      /^(lexicon|correction|completion)\.([a-f0-9]{64})\.index$/.exec(name) ?? [];
    if (!kind || !digest) {
      continue;
    }
    if (artifacts.has(kind)) {
      return { error: `Multiple ${kind} indexes in /indexes/en/` };
    }

    artifacts.set(kind, {
      url: `/indexes/en/${name}`,
      integrity: `sha256-${Buffer.from(digest, "hex").toString("base64")}`,
    });
  }

  const lexicon = artifacts.get("lexicon");
  const correction = artifacts.get("correction");
  const completion = artifacts.get("completion");
  if (!lexicon) {
    return { error: "Missing lexicon index in /indexes/en/" };
  }
  if (!correction) {
    return { error: "Missing correction index in /indexes/en/" };
  }
  if (!completion) {
    return { error: "Missing completion index in /indexes/en/" };
  }
  return { lexicon, correction, completion };
}
