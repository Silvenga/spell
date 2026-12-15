export type Feedback = "empty" | "loading" | "no-results" | "error" | "copied" | "copy-failed";

type SpellingStatusProps = {
  feedback: Feedback | undefined;
  word: string | undefined;
  onRetry: () => void;
};

export function SpellingStatus({ feedback, word, onRetry }: SpellingStatusProps) {
  return (
    <output className="text-muted flex min-h-[2.6rem] items-center justify-center gap-2 text-center text-sm">
      {feedback === "empty" && 'Try "recieve" or "time of fligt"'}
      {feedback === "loading" && "Loading dictionary..."}
      {feedback === "no-results" && "No suggestions found"}
      {feedback === "error" && (
        <>
          Couldn't load the dictionary.
          <button
            type="button"
            className="text-accent min-h-[2.6rem] px-1 font-semibold underline underline-offset-2"
            onClick={onRetry}
          >
            Retry
          </button>
        </>
      )}
      {feedback === "copied" && `Copied "${word}"`}
      {feedback === "copy-failed" && "Couldn't copy. Copy the word manually."}
    </output>
  );
}
