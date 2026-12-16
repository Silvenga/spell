import { Autocomplete } from "@base-ui/react/autocomplete";
import { AudioLines, LoaderCircle, Search, Volume2, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { Suggestion, SuggestionResult } from "../../wasm/spell_wasm.js";
import type { SpellClient } from "../features/spell/spell-client";
import { useSpell } from "../features/spell/useSpell";
import { Diagnostics } from "./Diagnostics";
import { KeyboardHints } from "./KeyboardHints";
import { SpellingInput } from "./SpellingInput";
import { SpellingStatus } from "./SpellingStatus";
import { SuggestionDetails } from "./SuggestionDetails";
import { SuggestionItem } from "./SuggestionItem";
import { usePronunciation } from "./usePronunciation";

const SUGGESTION_LIMIT = 6;
const ROW_HOLD_MS = 100;

export function SpellingSurface({ client, nerdMode }: { client: SpellClient; nerdMode: boolean }) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [value, setValue] = useState("");
  const [copyFeedback, setCopyFeedback] = useState("");
  const [previousResult, setPreviousResult] = useState<SuggestionResult | null>(null);
  const { snapshot, onEdit, onCompositionStart, onCompositionEnd, onBlur } = useSpell(
    client,
    SUGGESTION_LIMIT,
  );
  const result = snapshot.status === "ready" ? snapshot.result : null;
  const suggestions = result?.suggestions ?? [];
  const inactiveResult =
    snapshot.status === "ready" && !result && nerdMode === (previousResult?.engineMs != null)
      ? previousResult
      : null;
  const visibleSuggestions = inactiveResult?.suggestions ?? suggestions;
  const { available, isSpeaking, pronounce } = usePronunciation(value);
  const first = suggestions[0]?.text;
  const suffix = first?.startsWith(value) ? first.slice(value.length) : "";

  useEffect(() => {
    if (!previousResult) {
      return;
    }
    const timer = window.setTimeout(() => setPreviousResult(null), ROW_HOLD_MS);
    return () => window.clearTimeout(timer);
  }, [previousResult]);

  function onValueChange(input: string) {
    if (!input || result) {
      setPreviousResult(input && suggestions.length > 0 ? result : null);
    }
    setCopyFeedback("");
    setValue(input);
    onEdit(input);
  }

  function replaceFrom(start: number, insertion: string) {
    const field = inputRef.current;
    if (!field || client.getSnapshot() !== snapshot || field.value !== value) {
      return null;
    }

    field.focus({ preventScroll: true });
    if (insertion !== value.slice(start)) {
      field.setSelectionRange(start, value.length);
      // insertText participates in native undo and normally fires an input event.
      if (!document.execCommand?.("insertText", false, insertion)) {
        field.setRangeText(insertion, start, value.length, "end");
      }
    }
    if (client.getSnapshot() === snapshot) {
      onValueChange(field.value);
    }
    return field;
  }

  async function accept({ text, word, selectionStart, selectionEnd }: Suggestion) {
    const field = replaceFrom(0, text);
    if (!field) {
      return;
    }
    field.setSelectionRange(selectionStart, selectionEnd);

    const { revision } = client.getSnapshot();
    let feedback: string;
    try {
      await navigator.clipboard.writeText(word);
      feedback = `Copied "${word}"`;
    } catch {
      feedback = "Couldn't copy. Copy the word manually.";
    }
    if (client.getSnapshot().revision === revision) {
      setCopyFeedback(feedback);
    }
  }

  return (
    <Autocomplete.Root
      inline
      open
      value={value}
      onValueChange={onValueChange}
      items={suggestions}
      itemToStringValue={(item) => item.text}
      filter={null}
      autoHighlight={false}
      highlightItemOnHover={false}
    >
      <div className="spelling-surface border-line bg-paper shadow-surface has-[input:focus]:border-accent has-[input:focus]:ring-accent/10 rounded-3xl border has-[input:focus]:ring-4 motion-safe:transition-colors forced-colors:has-[input:focus]:outline-2">
        <div className="mobile:h-[4.15rem] mobile:pr-12 relative flex h-20 items-center pr-16 pl-(--text-inset)">
          <Search className="text-accent mobile:left-4 mobile:size-[1.15rem] absolute left-6 size-6" />
          <SpellingInput
            inputRef={inputRef}
            edit={result?.edit ?? null}
            suffix={suffix}
            onComplete={() => replaceFrom(value.length, suffix) != null}
            onCompositionStart={() => {
              setPreviousResult(null);
              setCopyFeedback("");
              onCompositionStart();
            }}
            onCompositionEnd={(input) => {
              setValue(input);
              onCompositionEnd(input);
            }}
            onBlur={onBlur}
          />
          {snapshot.status === "loading" && (
            <LoaderCircle
              aria-hidden="true"
              size={20}
              className={`text-accent pointer-events-none shrink-0 motion-safe:animate-spin ${value ? "mx-2" : "mobile:right-4 absolute right-6"}`}
            />
          )}
          {available && value.trim() !== "" && (
            <button
              type="button"
              aria-label="Pronounce input"
              className="icon-button shrink-0"
              onPointerDown={(event) => event.preventDefault()}
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => {
                if (inputRef.current?.value === value) {
                  pronounce();
                }
              }}
            >
              {isSpeaking ? (
                <AudioLines className="text-accent" size={20} />
              ) : (
                <Volume2 size={20} />
              )}
            </button>
          )}
          <Autocomplete.Clear
            aria-label="Clear"
            className="icon-button mobile:right-1 absolute right-3"
          >
            <X size={20} />
          </Autocomplete.Clear>
        </div>
        <div
          tabIndex={-1}
          className="border-line flex max-h-[min(24rem,48svh)] overflow-y-auto overscroll-contain border-t p-(--list-inset) has-[[role=listbox]:empty]:hidden"
        >
          <Autocomplete.List
            aria-label="Spelling suggestions"
            inert={inactiveResult != null}
            aria-hidden={inactiveResult != null}
            className="min-w-0 flex-1"
          >
            {inactiveResult
              ? inactiveResult.suggestions.map((suggestion) => (
                  <SuggestionItem
                    key={suggestion.text}
                    suggestion={suggestion}
                    originalWord={inactiveResult.edit?.originalWord}
                  />
                ))
              : (suggestion: Suggestion) => (
                  <SuggestionItem
                    key={suggestion.text}
                    suggestion={suggestion}
                    originalWord={result?.edit?.originalWord}
                    onAccept={accept}
                  />
                )}
          </Autocomplete.List>
          {nerdMode && visibleSuggestions.length > 0 && (
            <div
              className="flex shrink-0 flex-col"
              inert={inactiveResult != null}
              aria-hidden={inactiveResult != null}
            >
              {visibleSuggestions.map(
                (suggestion) =>
                  suggestion.metadata && (
                    <SuggestionDetails
                      key={`${snapshot.revision}:${suggestion.text}`}
                      word={suggestion.word}
                      metadata={suggestion.metadata}
                    />
                  ),
              )}
            </div>
          )}
        </div>
      </div>
      <SpellingStatus
        snapshot={snapshot}
        isEmpty={!value}
        copyFeedback={copyFeedback}
        compact={nerdMode && visibleSuggestions.length > 0}
      />
      <KeyboardHints />
      {nerdMode && snapshot.status === "ready" && (
        <Diagnostics database={snapshot.database} lastQuery={snapshot.lastQuery} />
      )}
    </Autocomplete.Root>
  );
}
