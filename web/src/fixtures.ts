import type { Feedback } from "./spelling/SpellingStatus";
import type { Edit, Suggestion } from "./spelling/types";

export type Fixture = {
  label: string;
  input: string;
  edit?: Edit;
  suggestions?: Suggestion[];
  feedback?: Feedback;
  focus?: boolean;
  highlight?: boolean;
};

function example(precedingText: string, originalWord: string, words: string[] = []) {
  const input = precedingText + originalWord;
  const edit: Edit = { input, precedingText, originalWord };
  const suggestions: Suggestion[] = words.map((word) => ({
    text: precedingText + word,
    word,
    selectionStart: precedingText.length,
    selectionEnd: precedingText.length + word.length,
  }));
  return { input, edit, suggestions };
}

const ranked = example("time of ", "flit", [
  "flitting",
  "flits",
  "flit",
  "flight",
  "fit",
  "flights",
]);
const corrected = example("time of ", "flight", ["flight", "flights", "light"]);

export const EMPTY: Fixture = { label: "Empty", input: "" };
export const POPULATED: Fixture = { label: "Populated", ...ranked };

export const FIXTURES: Fixture[] = [
  EMPTY,
  { label: "Typing", ...example("time of ", "fligt") },
  {
    label: "Ghost completion",
    ...example("time of ", "f", ["flight", "fun", "fame"]),
    focus: true,
  },
  POPULATED,
  { label: "Highlighted", ...ranked, highlight: true },
  {
    label: "Long content",
    ...example("We arrived at the airport just in time for our connecting ", "fligt", [
      "flight",
      "flights",
      "fight",
      "light",
      "flint",
      "flit",
      "flat",
      "fit",
      "lift",
      "flying",
    ]),
  },
  {
    label: "Unicode and spaces",
    ...example("\u{1F6EB} caf\u00e9  ", "fligt", ["flight", "flights"]),
  },
  { label: "Next word", ...example("time of ", "", ["flight", "day", "year"]) },
  { label: "Loading", input: ranked.input, feedback: "loading" },
  { label: "No results", input: "zxqv", feedback: "no-results" },
  { label: "Error", input: ranked.input, feedback: "error" },
  { label: "Copied", ...corrected, feedback: "copied" },
  { label: "Copy failed", ...corrected, feedback: "copy-failed" },
];
