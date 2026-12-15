import { existsSync, readdirSync } from "node:fs";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";
import { englishIndexes } from "./scripts/english-indexes.ts";

const directory = new URL("./public/indexes/en/", import.meta.url);
const indexes = englishIndexes(existsSync(directory) ? readdirSync(directory) : []);

export default defineConfig({
  plugins: [react(), tailwindcss()],
  define: { __ENGLISH_INDEXES__: JSON.stringify(indexes) },
  worker: { format: "es" },
  test: { environment: "jsdom" },
});
