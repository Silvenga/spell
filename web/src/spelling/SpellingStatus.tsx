import type { SpellSnapshot } from "../features/spell/spell-protocol";

type SpellingStatusProps = {
  snapshot: SpellSnapshot;
  isEmpty: boolean;
  copyFeedback: string;
  compact: boolean;
};

export function SpellingStatus({ snapshot, isEmpty, copyFeedback, compact }: SpellingStatusProps) {
  const count = snapshot.status === "ready" ? snapshot.result?.suggestions.length : undefined;
  return (
    <output
      className={`text-muted flex min-h-[2.6rem] items-center justify-center gap-2 text-center text-sm wrap-anywhere ${compact ? "not-pointer-coarse:min-h-6" : ""}`}
    >
      {snapshot.status === "ready" && isEmpty && 'Try "recieve" or "time of fligt"'}
      {snapshot.status === "ready" && copyFeedback}
      {snapshot.status === "loading" && "Loading dictionary..."}
      {!isEmpty && !copyFeedback && count === 0 && "No suggestions found"}
      {!copyFeedback && count != null && count > 0 && (
        <span className="sr-only">{count === 1 ? "1 suggestion" : `${count} suggestions`}</span>
      )}
      {snapshot.status === "error" && (
        <>
          Couldn't load the dictionary.
          <button
            type="button"
            className="text-accent min-h-[2.6rem] px-1 font-semibold underline underline-offset-2"
            onClick={() => window.location.reload()}
          >
            Retry
          </button>
        </>
      )}
    </output>
  );
}
