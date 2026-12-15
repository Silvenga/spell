import { defineConfig } from "oxfmt";

export default defineConfig({
  ignorePatterns: ["*.md", "web/dist", "web/wasm", "web/public/indexes"],
  sortImports: { newlinesBetween: false },
  sortTailwindcss: { functions: ["twMerge", "twJoin"] },
  sortPackageJson: true,
});
