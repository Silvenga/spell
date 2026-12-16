import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { relative, resolve, sep } from "node:path";
import { englishIndexes, type Artifact } from "./english-indexes.ts";

export function offlineAssets(directory: string) {
  const assets: Record<string, Artifact> = {};
  const files = readdirSync(directory, { recursive: true, withFileTypes: true });
  for (const file of files) {
    if (!file.isFile()) {
      continue;
    }
    const path = resolve(file.parentPath, file.name);
    const url = `/${relative(directory, path).split(sep).join("/")}`;
    const digest = createHash("sha256").update(readFileSync(path)).digest();
    const immutable = /^\/(assets\/.+-[\w-]{8}\.\w+|indexes\/.+\.[a-f0-9]{64}\.index)$/.test(url);
    assets[url] = {
      url: immutable ? url : `${url}?v=${digest.toString("hex")}`,
      integrity: `sha256-${digest.toString("base64")}`,
    };
  }

  const indexes = englishIndexes(
    Object.keys(assets)
      .filter((url) => url.startsWith("/indexes/en/"))
      .map((url) => url.slice("/indexes/en/".length)),
  );
  if ("error" in indexes) {
    return undefined;
  }
  for (const { url, integrity } of Object.values(indexes)) {
    if (assets[url]?.integrity !== integrity) {
      throw new Error(`SHA-256 mismatch for ${url}`);
    }
  }
  return assets;
}
