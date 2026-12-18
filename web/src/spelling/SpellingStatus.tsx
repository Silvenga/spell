import type { SpellSnapshot } from "../features/spell/spell-protocol";

export type CopyFeedback = { status: "copied"; word: string } | { status: "failed" };

type SpellingStatusProps = {
  snapshot: SpellSnapshot;
  isEmpty: boolean;
  copyFeedback: CopyFeedback | null;
  compact: boolean;
};

export function SpellingStatus({ snapshot, isEmpty, copyFeedback, compact }: SpellingStatusProps) {
  const count = snapshot.status === "ready" ? snapshot.result?.suggestions.length : undefined;
  return (
    <output
      className={`text-muted flex min-h-[2.6rem] items-center justify-center gap-2 text-center text-sm wrap-anywhere ${compact ? "not-pointer-coarse:min-h-6" : ""}`}
    >
      {snapshot.status === "ready" && isEmpty && (
        <span>
          Try "<span className="select-text">recieve</span>" or "
          <span className="select-text">time of fligt</span>"
        </span>
      )}
      {snapshot.status === "ready" &&
        copyFeedback?.status === "copied" &&
        `Copied "${copyFeedback.word}"`}
      {snapshot.status === "ready" && copyFeedback?.status === "failed" && (
        <span className="select-text">Couldn't copy. Copy manually.</span>
      )}
      {snapshot.status === "loading" && "Loading indexes..."}
      {!isEmpty && !copyFeedback && count === 0 && "No suggestions"}
      {!copyFeedback && count != null && count > 0 && (
        <span className="sr-only">{count === 1 ? "1 suggestion" : `${count} suggestions`}</span>
      )}
      {snapshot.status === "error" && (
        <>
          <span className="select-text">
            {snapshot.phase === "startup"
              ? "Failed to load indexes."
              : "Failed to get suggestions."}
          </span>
          <button
            type="button"
            className="text-accent min-h-[2.6rem] px-1 font-semibold underline underline-offset-2"
            onClick={() => window.location.reload()}
          >
            Reload
          </button>
        </>
      )}
    </output>
  );
}
