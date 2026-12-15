import { Autocomplete } from "@base-ui/react/autocomplete";
import { CornerDownLeft } from "lucide-react";
import type { Suggestion } from "../../wasm/spell_wasm.js";

type SuggestionItemProps = {
  suggestion: Suggestion;
  onAccept?: (suggestion: Suggestion) => void;
};

export function SuggestionItem({ suggestion, onAccept }: SuggestionItemProps) {
  const className =
    "group hover:bg-tint/55 data-highlighted:bg-tint data-highlighted:text-accent mobile:min-h-[3.25rem] mobile:pl-9 mobile:text-[1.1rem] flex min-h-[3.35rem] cursor-pointer items-center rounded-[0.875rem] pr-[1.125rem] pl-14 text-xl tracking-[-0.015em] data-highlighted:inset-shadow-[3px_0_var(--color-accent)] motion-safe:transition-colors forced-colors:data-highlighted:outline";
  const content = (
    <>
      <span className="flex min-w-0 flex-1 pr-2">
        <span className="text-muted truncate whitespace-pre">
          {suggestion.text.slice(0, suggestion.selectionStart)}
        </span>
        <span className="max-w-full shrink-0 truncate font-[650]">{suggestion.word}</span>
      </span>
      <CornerDownLeft
        size={17}
        className="text-muted group-data-highlighted:text-accent shrink-0"
      />
    </>
  );

  if (!onAccept) {
    return <div className={className}>{content}</div>;
  }

  return (
    <Autocomplete.Item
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
