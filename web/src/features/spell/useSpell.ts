import { useRef, useSyncExternalStore } from "react";
import type { SpellClient } from "./spell-client";
import type { SpellSnapshot } from "./spell-protocol";

export function useSpell(client: SpellClient, limit: number) {
  const snapshot = useSyncExternalStore(client.subscribe, client.getSnapshot);
  const composing = useRef(false);
  const committed = useRef<{ input: string; snapshot: SpellSnapshot } | null>(null);

  function onCompositionStart() {
    composing.current = true;
    committed.current = null;
    client.invalidate();
  }

  function onCompositionEnd(input: string) {
    composing.current = false;
    client.suggest(input, limit);
    committed.current = { input, snapshot: client.getSnapshot() };
  }

  function onBlur() {
    composing.current = false;
    committed.current = null;
  }

  function onEdit(input: string) {
    if (composing.current) {
      client.invalidate();
      return;
    }

    // Some browsers emit the committed input again after compositionend.
    const duplicate =
      committed.current?.input === input && committed.current.snapshot === client.getSnapshot();
    committed.current = null;
    if (!duplicate) {
      client.suggest(input, limit);
    }
  }

  return { snapshot, onEdit, onCompositionStart, onCompositionEnd, onBlur };
}
