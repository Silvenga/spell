import { existsSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";
import { englishIndexes } from "./scripts/english-indexes.ts";

const directory = new URL("./public/indexes/en/", import.meta.url);
const indexes = englishIndexes(existsSync(directory) ? readdirSync(directory) : []);

export default defineConfig({
  plugins: [
    react(),
    tailwindcss(),
    {
      name: "preview-index-mime",
      configurePreviewServer({ config, middlewares }) {
        // Vite skips its missing-build check when a preview hook is registered.
        const { outDir } = config.build;
        if (!existsSync(resolve(config.root, outDir))) {
          throw new Error(`The directory "${outDir}" does not exist. Did you build your project?`);
        }

        middlewares.use("/indexes", (req, res, next) => {
          // Vite treats unknown MIME types as text and gzips them on every request.
          if (req.url?.split("?", 1)[0]?.endsWith(".index")) {
            res.setHeader("Content-Type", "application/octet-stream");
          }
          next();
        });
      },
    },
  ],
  server: {
    headers: {
      "Cross-Origin-Opener-Policy": "same-origin",
      "Cross-Origin-Embedder-Policy": "require-corp",
    },
  },
  define: { __ENGLISH_INDEXES__: JSON.stringify(indexes) },
  worker: {
    format: "es",
    // Workers cached before cross-origin isolation lack the required embedder policy.
    rolldownOptions: { output: { entryFileNames: "assets/workers/[name]-[hash].js" } },
  },
  test: { environment: "jsdom" },
});
