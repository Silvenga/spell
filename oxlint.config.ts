import { defineConfig } from "oxlint";

export default defineConfig({
  plugins: ["react", "react-perf", "typescript", "jsx-a11y", "promise", "vitest"],
  env: { browser: true, es2020: true },
  ignorePatterns: ["web/dist", "web/wasm", "web/public/indexes"],
  categories: { correctness: "warn" },
});
