import { ArrowDown, ArrowRight, ArrowUp, CornerDownLeft } from "lucide-react";

export function KeyboardHints() {
  return (
    <div
      id="keyboard-hints"
      className="text-muted flex flex-wrap justify-center gap-x-5 gap-y-2 text-sm pointer-coarse:hidden"
    >
      <span className="flex items-center gap-1">
        <kbd>
          <span className="sr-only">Up arrow</span>
          <ArrowUp size={14} />
        </kbd>
        <kbd>
          <span className="sr-only">Down arrow</span>
          <ArrowDown size={14} />
        </kbd>
        Navigate
      </span>
      <span className="flex items-center gap-1">
        <kbd>
          <span className="sr-only">Enter</span>
          <CornerDownLeft size={14} />
        </kbd>
        Accept &amp; copy
      </span>
      <span className="flex items-center gap-1">
        <kbd>
          <span className="sr-only">Right arrow</span>
          <ArrowRight size={14} />
        </kbd>
        Complete
      </span>
    </div>
  );
}
