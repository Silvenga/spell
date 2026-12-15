import { Autocomplete } from "@base-ui/react/autocomplete";
import { Search, X } from "lucide-react";
import { SpellingInput } from "./SpellingInput";
import { SuggestionItem } from "./SuggestionItem";
import type { Edit, Suggestion } from "./types";

type SpellingSurfaceProps = {
  value: string;
  onValueChange: (value: string) => void;
  edit: Edit | null;
  suggestions: Suggestion[];
  focus: boolean;
  highlight: boolean;
};

export function SpellingSurface({
  value,
  onValueChange,
  edit,
  suggestions,
  focus,
  highlight,
}: SpellingSurfaceProps) {
  const first = suggestions[0]?.text;
  const suffix = first?.startsWith(value) ? first.slice(value.length) : "";

  return (
    <Autocomplete.Root
      inline
      open
      value={value}
      onValueChange={onValueChange}
      items={suggestions}
      itemToStringValue={(item) => item.text}
      filter={null}
      autoHighlight={highlight ? "always" : false}
      highlightItemOnHover={false}
    >
      <div className="border-line bg-paper shadow-surface has-[input:focus]:border-accent has-[input:focus]:ring-accent/10 rounded-3xl border has-[input:focus]:ring-4 motion-safe:transition-colors forced-colors:has-[input:focus]:outline-2">
        <div className="mobile:h-[4.15rem] mobile:gap-2.5 mobile:pr-12 mobile:pl-4 relative flex h-20 items-center gap-[1.125rem] pr-16 pl-6">
          <Search className="text-accent mobile:size-[1.15rem] size-6 shrink-0" />
          <SpellingInput edit={edit} suffix={suffix} focus={focus} />
          <Autocomplete.Clear
            aria-label="Clear"
            className="icon-button mobile:right-1 absolute right-3"
          >
            <X size={20} />
          </Autocomplete.Clear>
        </div>
        <Autocomplete.List
          aria-label="Spelling suggestions"
          className="border-line max-h-[min(22rem,48svh)] overflow-y-auto overscroll-contain border-t p-2.5 empty:hidden"
        >
          {(suggestion: Suggestion) => (
            <SuggestionItem key={suggestion.text} suggestion={suggestion} />
          )}
        </Autocomplete.List>
      </div>
    </Autocomplete.Root>
  );
}
