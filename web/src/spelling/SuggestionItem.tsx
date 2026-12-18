import { Autocomplete } from "@base-ui/react/autocomplete";
import { AudioLines, BookCheck, CornerDownLeft, Quote } from "lucide-react";
import type { Suggestion } from "../../wasm/spell_wasm.js";
import { suggestionParts } from "./suggestion-parts";

type SuggestionItemProps = {
  suggestion: Suggestion;
  originalWord: string | undefined;
  onAccept?: (suggestion: Suggestion) => void;
};

const SIGNALS = [
  { field: "Context count", label: "Phrase", description: "Phrase match", icon: Quote },
  {
    field: "Mapped misspelling",
    label: "Listed correction",
    description: "Listed correction",
    icon: BookCheck,
  },
  { field: "Shared sound", label: "Phonetic", description: "Phonetic match", icon: AudioLines },
];

// Reserve the word's width first. Fall back to icons if the full set of labels won't fit.
const SIGNAL_LABELS: Record<number, string> = {
  1: "@max-[9rem]:hidden",
  2: "@max-[15rem]:hidden",
  3: "@max-[19rem]:hidden",
};

export function SuggestionItem({ suggestion, originalWord, onAccept }: SuggestionItemProps) {
  const parts = suggestionParts(originalWord ?? suggestion.word, suggestion.word);
  const evidence = suggestion.metadata && new Map(suggestion.metadata);
  const signals =
    evidence &&
    SIGNALS.filter(({ field }) =>
      field === "Context count" ? evidence.has(field) : evidence.get(field) === "true",
    );
  const content = (
    <span className="flex min-w-0 pr-2">
      <span className="text-muted truncate whitespace-pre">
        {suggestion.text.slice(0, suggestion.selectionStart)}
      </span>
      <span className="max-w-full shrink-0 truncate font-normal">
        {parts.map(({ text, changed }, index) =>
          changed ? (
            <span key={index} className="text-accent font-bold">
              {text}
            </span>
          ) : (
            text
          ),
        )}
      </span>
    </span>
  );

  return (
    <div
      role="none"
      className={`group hover:bg-tint/55 has-data-highlighted:bg-tint relative flex min-h-(--row-height) cursor-pointer items-center rounded-[0.875rem] pr-[1.125rem] pl-[calc(var(--text-inset)-var(--list-inset))] has-data-highlighted:inset-shadow-[3px_0_var(--color-accent)] motion-safe:transition-colors forced-colors:has-data-highlighted:outline ${signals ? "mobile:pr-0" : ""}`}
    >
      {onAccept ? (
        <Autocomplete.Item
          aria-label={suggestion.text}
          aria-description={signals?.map(({ description }) => description).join(", ") || undefined}
          value={suggestion}
          onClick={(event) => {
            event.preventBaseUIHandler();
            onAccept(suggestion);
          }}
          className="flex min-w-0 items-center self-stretch after:absolute after:inset-0"
        >
          {content}
        </Autocomplete.Item>
      ) : (
        content
      )}
      {signals && signals.length > 0 && (
        <span
          aria-hidden="true"
          className="text-muted mobile:gap-1.5 mobile:min-w-0 mobile:flex-none mobile:[container-type:normal] @container pointer-events-none ml-auto flex min-w-18 flex-1 items-center justify-end gap-3 text-sm font-medium"
        >
          {signals.map(({ field, label, icon: Icon }) => (
            <span
              key={field}
              className={`flex items-center gap-1 max-[22rem]:not-first:hidden ${field === "Context count" ? "text-accent" : ""}`}
            >
              <Icon size={16} />
              <span className={`mobile:hidden ${SIGNAL_LABELS[signals.length]}`}>{label}</span>
            </span>
          ))}
        </span>
      )}
      {!signals && (
        <CornerDownLeft
          size={17}
          className="text-muted group-has-data-highlighted:text-accent pointer-events-none ml-auto shrink-0"
        />
      )}
    </div>
  );
}
