import { Popover } from "@base-ui/react/popover";
import { Info, X } from "lucide-react";
import { Hint } from "./Hint";

const METHODS: Record<string, { name: string; hint: string }> = {
  "Exact prefix": {
    name: "Exact prefix",
    hint: "Matches the letters you typed, prioritizing known phrases. After a space, suggests the next word.",
  },
  "Context-aware fuzzy": {
    name: "Fuzzy match",
    hint: "Compares both the whole word and its prefix. Phrase matches reduce the cost.",
  },
  "Conventional correction": {
    name: "Whole-word correction",
    hint: "Ranks whole words by listed corrections, edit distance, phonetic match, and word frequency. Ignores context.",
  },
};

const BOOLEAN_VALUES = new Map([
  ["true", "Yes"],
  ["false", "No"],
]);

type Evidence = { label?: string; hint: string; values?: Map<string, string> };

const EVIDENCE: Record<string, Evidence> = {
  Ranking: { label: "Method", hint: "How this suggestion was ranked." },
  Context: {
    hint: "The one or two preceding words that match a known phrase.",
    values: new Map([["Global", "None"]]),
  },
  "Context count": {
    label: "Phrase count",
    hint: "How often the complete phrase appeared in the source text.",
  },
  "Shared sound": {
    label: "Phonetic match",
    hint: "Whether the words share a phonetic code.",
    values: BOOLEAN_VALUES,
  },
  "Mapped misspelling": {
    label: "Listed correction",
    hint: "Whether this is a documented correction for the entered spelling. Listed corrections take priority.",
    values: BOOLEAN_VALUES,
  },
  "Word distance": {
    hint: "Edits needed to match the whole word. Each insertion, deletion, substitution, or swap of adjacent letters counts as one.",
  },
  "Prefix distance": {
    hint: "Fewest edits needed to match any prefix. Untyped letters at the end don't count.",
  },
  "Adjusted cost (half-edits)": {
    label: "Cost (half-edits)",
    hint: "Lower is better. min(2 x word distance, 2 x prefix distance + 1) minus 2 for a one-word context or 3 for a two-word context.",
  },
  Frequency: {
    label: "Word frequency",
    hint: "How often the word appeared in the source text, regardless of context.",
  },
};

type SuggestionDetailsProps = {
  word: string;
  metadata: [string, string][];
};

export function SuggestionDetails({ word, metadata }: SuggestionDetailsProps) {
  return (
    <Popover.Root>
      <div className="flex h-(--row-height) shrink-0 items-center">
        <Popover.Trigger
          aria-label={`Details for ${word}`}
          className="icon-button data-popup-open:bg-tint data-popup-open:text-accent"
        >
          <Info size={18} />
        </Popover.Trigger>
      </div>
      <Popover.Portal>
        <Popover.Positioner align="end" sideOffset={4} collisionPadding={16} className="z-10">
          <Popover.Popup className="border-line bg-paper shadow-surface max-h-(--available-height) w-[min(22rem,calc(100vw-2rem))] overflow-y-auto rounded-2xl border px-4 pt-1 pb-4 text-sm">
            <div className="flex items-center justify-between gap-2">
              <Popover.Title className="text-lg font-semibold wrap-anywhere select-text">
                {word}
              </Popover.Title>
              <Popover.Close aria-label="Close" className="icon-button -mr-2 shrink-0">
                <X size={18} />
              </Popover.Close>
            </div>
            <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-2 tabular-nums max-[23rem]:grid-cols-[1.4fr_1fr]">
              {metadata.map(([field, value]) => {
                const evidence = EVIDENCE[field];
                const method = field === "Ranking" ? METHODS[value] : undefined;
                const label = evidence?.label ?? field;
                const hint = method?.hint ?? evidence?.hint;
                return (
                  <div key={field} className="contents">
                    <dt className="text-muted">
                      {hint ? <Hint text={hint}>{label}</Hint> : label}
                    </dt>
                    <dd className="text-right wrap-anywhere select-text">
                      {method?.name ?? evidence?.values?.get(value) ?? value}
                    </dd>
                  </div>
                );
              })}
            </dl>
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
