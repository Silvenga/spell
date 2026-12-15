import { Autocomplete } from "@base-ui/react/autocomplete";
import { useLayoutEffect, useRef, useState, type RefObject, type SyntheticEvent } from "react";
import type { Edit } from "../../wasm/spell_wasm.js";

type SpellingInputProps = {
  inputRef: RefObject<HTMLInputElement | null>;
  edit: Edit | null;
  suffix: string;
  onComplete: () => boolean;
  onCompositionStart: () => void;
  onCompositionEnd: (input: string) => void;
  onBlur: () => void;
};

export function SpellingInput({
  inputRef,
  edit,
  suffix,
  onComplete,
  onCompositionStart,
  onCompositionEnd,
  onBlur,
}: SpellingInputProps) {
  const preview = useRef<HTMLSpanElement>(null);
  const [atEnd, setAtEnd] = useState(false);
  const [composing, setComposing] = useState(false);
  const [fits, setFits] = useState(false);

  function canComplete(field: HTMLInputElement) {
    return (
      document.activeElement === field &&
      field.selectionStart === field.value.length &&
      field.selectionEnd === field.value.length
    );
  }

  function checkCaret(event: SyntheticEvent<HTMLInputElement>) {
    setAtEnd(canComplete(event.currentTarget));
  }

  useLayoutEffect(() => {
    const field = inputRef.current!;
    const mirror = preview.current;
    if (!mirror || typeof ResizeObserver === "undefined") {
      return;
    }

    const forcedColors = window.matchMedia("(forced-colors: active)");
    const measure = () =>
      setFits(!forcedColors.matches && mirror.getBoundingClientRect().width < field.clientWidth);
    setAtEnd(canComplete(field));
    measure();
    forcedColors.addEventListener("change", measure);
    const observer = new ResizeObserver(measure);
    observer.observe(field);
    observer.observe(mirror);
    return () => {
      forcedColors.removeEventListener("change", measure);
      observer.disconnect();
    };
  }, [inputRef, edit, atEnd, suffix]);

  const showPreview = edit && fits && !composing;
  const showSuffix = showPreview && atEnd && suffix.length > 0;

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
      {showSuffix && (
        <span className="sr-only" id="completion">
          Right Arrow adds "{suffix}".
        </span>
      )}
      <Autocomplete.Input
        ref={inputRef}
        aria-label="Spelling"
        aria-describedby={showSuffix ? "keyboard-hints completion" : "keyboard-hints"}
        placeholder="Type a word or phrase..."
        spellCheck={false}
        autoCorrect="off"
        autoCapitalize="off"
        onKeyDown={(event) => {
          if (
            composing ||
            event.nativeEvent.isComposing ||
            event.keyCode === 229 ||
            event.key === "Home" ||
            event.key === "End" ||
            event.key === "Escape" ||
            event.ctrlKey ||
            event.shiftKey ||
            event.altKey ||
            event.metaKey
          ) {
            event.preventBaseUIHandler();
            return;
          }
          if (event.key === "ArrowRight") {
            event.preventBaseUIHandler();
            const field = event.currentTarget;
            const mirror = preview.current;
            if (
              showSuffix &&
              canComplete(field) &&
              mirror &&
              getComputedStyle(mirror).visibility === "visible" &&
              mirror.getBoundingClientRect().width < field.clientWidth &&
              onComplete()
            ) {
              event.preventDefault();
            }
          }
        }}
        onFocus={checkCaret}
        onSelect={checkCaret}
        onBlur={() => {
          setAtEnd(false);
          setComposing(false);
          onBlur();
        }}
        onCompositionStart={(event) => {
          // Base UI buffers composition until compositionend, which may never fire on blur.
          event.preventBaseUIHandler();
          setComposing(true);
          onCompositionStart();
        }}
        onCompositionEnd={(event) => {
          event.preventBaseUIHandler();
          setComposing(false);
          onCompositionEnd(event.currentTarget.value);
        }}
        className={`caret-accent placeholder:text-muted relative block w-full outline-none placeholder:text-[min(1em,8.8cqw)] ${showPreview ? "forced-colors:text-ink text-transparent selection:bg-[Highlight] selection:text-[HighlightText]" : ""}`}
      />
    </div>
  );
}
