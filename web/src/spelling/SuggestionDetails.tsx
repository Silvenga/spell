import { Popover } from "@base-ui/react/popover";
import { Info, X } from "lucide-react";
import { Hint } from "./Hint";

const RANKINGS: Record<string, string> = {
  "Exact prefix":
    "The suggestion starts with the letters you typed. Spell checks matching phrases first. After a space, it suggests the next word.",
  "Context-aware fuzzy":
    "Spell compared your input with both the whole word and its prefix. A matching phrase reduces the edit cost.",
  "Conventional correction":
    "Spell compared whole words using curated spelling pairs, edit distance, shared sound, and frequency. This ranking does not use phrase context.",
};

const EVIDENCE: Record<string, string> = {
  Ranking: "The method Spell used to select this suggestion.",
  Context:
    "The preceding one or two words that formed a known phrase with this suggestion. Global means Spell used no matching phrase.",
  "Context count":
    "How often this suggestion followed the displayed context in the source text. This is the evidence behind the Phrase cue.",
  "Shared sound":
    "The Sound cue means the input and suggestion share a phonetic code. They may sound alike even when their spelling differs.",
  "Mapped misspelling":
    "Mapped means the dictionary lists this word as a possible correction for what you typed. Spell gives these matches priority when ranking corrections.",
  "Word distance":
    "The number of edits needed to turn the input word into the suggestion. Adding, deleting, or replacing a letter costs one edit, as does swapping two adjacent letters.",
  "Prefix distance":
    "The smallest edit distance between your input word and any prefix of the suggestion. Untyped letters at the end cost nothing.",
  "Adjusted cost (half-edits)":
    "Spell uses the lower of word distance and prefix distance plus half an edit. A one-word context saves two half-edits. A two-word context saves three. Lower is better.",
  Frequency:
    "How often the word appeared in the source text across all contexts. A dictionary word can have a frequency of zero.",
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
              <Popover.Title className="text-lg font-semibold wrap-anywhere">{word}</Popover.Title>
              <Popover.Close aria-label="Close details" className="icon-button -mr-2 shrink-0">
                <X size={18} />
              </Popover.Close>
            </div>
            <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-2 tabular-nums max-[23rem]:grid-cols-[1.4fr_1fr]">
              {metadata.map(([label, value]) => {
                const hint =
                  label === "Ranking" ? (RANKINGS[value] ?? EVIDENCE.Ranking) : EVIDENCE[label];
                return (
                  <div key={label} className="contents">
                    <dt className="text-muted">
                      {hint ? <Hint text={hint}>{label}</Hint> : label}
                    </dt>
                    <dd className="text-right wrap-anywhere">{value}</dd>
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
