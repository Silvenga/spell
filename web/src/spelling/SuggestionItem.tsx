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
  { field: "Context count", label: "Phrase", description: "Found in context", icon: Quote },
  {
    field: "Mapped misspelling",
    label: "Mapped",
    description: "Dictionary correction",
    icon: BookCheck,
  },
  { field: "Shared sound", label: "Sound", description: "Shared sound", icon: AudioLines },
];

export function SuggestionItem({ suggestion, originalWord, onAccept }: SuggestionItemProps) {
  const className = `group hover:bg-tint/55 data-highlighted:bg-tint flex min-h-(--row-height) cursor-pointer items-center rounded-[0.875rem] pr-[1.125rem] pl-[calc(var(--text-inset)-var(--list-inset))] data-highlighted:inset-shadow-[3px_0_var(--color-accent)] motion-safe:transition-colors forced-colors:data-highlighted:outline ${suggestion.metadata ? "mobile:pr-0" : ""}`;
  const parts = suggestionParts(originalWord ?? suggestion.word, suggestion.word);
  const evidence = suggestion.metadata && new Map(suggestion.metadata);
  const signals =
    evidence &&
    SIGNALS.filter(({ field }) =>
      field === "Context count" ? evidence.has(field) : evidence.get(field) === "true",
    );
  const content = (
    <>
      <span className="flex min-w-0 flex-1 pr-2">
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
      {signals ? (
        <span
          aria-hidden="true"
          className="text-muted mobile:gap-1.5 flex shrink-0 items-center gap-3 text-sm font-medium"
        >
          {signals.map(({ field, label, icon: Icon }) => (
            <span
              key={field}
              className={`flex items-center gap-1 max-[22rem]:not-first:hidden ${field === "Context count" ? "text-accent" : ""}`}
            >
              <Icon size={16} />
              <span className="mobile:hidden">{label}</span>
            </span>
          ))}
        </span>
      ) : (
        <CornerDownLeft
          size={17}
          className="text-muted group-data-highlighted:text-accent shrink-0"
        />
      )}
    </>
  );

  if (!onAccept) {
    return <div className={className}>{content}</div>;
  }

  return (
    <Autocomplete.Item
      aria-label={suggestion.text}
      aria-description={signals?.map(({ description }) => description).join(", ") || undefined}
      value={suggestion}
      onClick={(event) => {
        event.preventBaseUIHandler();
        onAccept(suggestion);
      }}
      className={className}
    >
      {content}
    </Autocomplete.Item>
  );
}
