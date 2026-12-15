import { Autocomplete } from "@base-ui/react/autocomplete";
import { useLayoutEffect, useRef, useState, type SyntheticEvent } from "react";
import type { Edit } from "./types";

type SpellingInputProps = {
  edit: Edit | null;
  suffix: string;
  focus: boolean;
};

export function SpellingInput({ edit, suffix, focus }: SpellingInputProps) {
  const input = useRef<HTMLInputElement>(null);
  const preview = useRef<HTMLSpanElement>(null);
  const [atEnd, setAtEnd] = useState(false);
  const [composing, setComposing] = useState(false);
  const [fits, setFits] = useState(false);

  function checkCaret(event: SyntheticEvent<HTMLInputElement>) {
    const field = event.currentTarget;
    setAtEnd(
      field.selectionStart === field.value.length && field.selectionEnd === field.value.length,
    );
  }

  useLayoutEffect(() => {
    if (focus) {
      input.current?.focus();
    }
  }, [focus]);

  useLayoutEffect(() => {
    const field = input.current!;
    const mirror = preview.current;
    if (!mirror || typeof ResizeObserver === "undefined") {
      return;
    }

    const measure = () => setFits(mirror.getBoundingClientRect().width < field.clientWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(field);
    observer.observe(mirror);
    return () => observer.disconnect();
  }, [edit, atEnd, suffix]);

  const showPreview = edit && fits && !composing;

  return (
    <div className="mobile:text-[clamp(1.125rem,6vw,1.6rem)] @container relative min-w-0 flex-1 overflow-hidden text-[1.875rem]/normal font-medium [font-kerning:none] [font-variant-ligatures:none]">
      {edit && (
        <span
          ref={preview}
          aria-hidden="true"
          className={`pointer-events-none absolute top-0 left-0 whitespace-pre forced-colors:invisible ${showPreview ? "" : "invisible"}`}
        >
          <span className="text-muted">{edit.precedingText}</span>
          {edit.originalWord}
          {atEnd && <span className="text-ghost">{suffix}</span>}
        </span>
      )}
      <Autocomplete.Input
        ref={input}
        aria-label="Spelling"
        aria-describedby="keyboard-hints"
        placeholder="Type a word or phrase..."
        spellCheck={false}
        autoCorrect="off"
        autoCapitalize="off"
        onKeyDown={(event) => {
          if (event.key === "Home" || event.key === "End" || event.nativeEvent.isComposing) {
            event.preventBaseUIHandler();
          }
        }}
        onFocus={checkCaret}
        onSelect={checkCaret}
        onBlur={() => setAtEnd(false)}
        onCompositionStart={() => setComposing(true)}
        onCompositionEnd={() => setComposing(false)}
        className={`caret-accent placeholder:text-muted relative block w-full outline-none placeholder:text-[min(1em,8.8cqw)] ${showPreview ? "forced-colors:text-ink text-transparent selection:bg-[Highlight] selection:text-[HighlightText]" : ""}`}
      />
    </div>
  );
}
