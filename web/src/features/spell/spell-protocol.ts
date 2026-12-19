import type { DatabaseStats, SuggestionResult } from "../../../wasm/spell_wasm.js";

export type SuggestRequest = {
  revision: number;
  input: string;
  limit: number;
  explain?: true;
};

export type Database = DatabaseStats & {
  startupMs: number;
  indexLoadMs: number;
  wasmInitMs: number;
  constructionMs: number;
  files: { name: keyof DatabaseStats["decodedBytes"]; bytes: number; digest: string }[];
};

export type QueryStats = {
  spelling: SuggestionResult["spelling"];
  engineMs: number;
  roundTripMs: number;
  receivedAt: number;
};

export type WorkerResponse =
  | { type: "ready" }
  | { type: "indexes-saved" }
  | { type: "indexes-not-saved" }
  | { type: "database"; database: Database }
  | { type: "error"; message: string }
  | { type: "result"; revision: number; result: SuggestionResult };

export type SpellSnapshot =
  | { readonly status: "loading"; readonly revision: number }
  | {
      readonly status: "error";
      readonly revision: number;
      readonly message: string;
      readonly phase: "startup" | "runtime";
    }
  | {
      readonly status: "ready";
      readonly revision: number;
      readonly result: SuggestionResult | null;
      readonly database?: Database;
      readonly lastQuery?: QueryStats | undefined;
    };
