import { build } from "vite";
import { offlineAssets } from "./offline-assets.ts";

const assets = offlineAssets("dist");
if (assets) {
  await build({
    configFile: false,
    publicDir: false,
    define: { __OFFLINE_ASSETS__: JSON.stringify(assets) },
    build: {
      emptyOutDir: false,
      lib: {
        entry: "src/service-worker.ts",
        name: "SpellWorker",
        formats: ["iife"],
        fileName: () => "sw.js",
      },
    },
  });
}
