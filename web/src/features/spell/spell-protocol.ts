import type { SuggestionResult } from "../../../wasm/spell_wasm.js";

export type SuggestRequest = {
  revision: number;
  input: string;
  limit: number;
};

export type WorkerResponse =
  | { type: "ready" }
  | { type: "indexes-saved" }
  | { type: "error"; message: string }
  | { type: "result"; revision: number; result: SuggestionResult };

export type SpellSnapshot =
  | { readonly status: "loading"; readonly revision: number }
  | { readonly status: "error"; readonly revision: number; readonly message: string }
  | {
      readonly status: "ready";
      readonly revision: number;
      readonly result: SuggestionResult | null;
    };
