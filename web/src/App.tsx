import { useLayoutEffect, useState } from "react";
import { AppearanceButton } from "./AppearanceButton";
import type { SpellClient } from "./features/spell/spell-client";
import { SettingsButton } from "./SettingsButton";
import mark from "./spell.svg";
import { SpellingSurface } from "./spelling/SpellingSurface";

export function App({ client }: { client: SpellClient }) {
  const [nerdMode, setNerdMode] = useState(() => {
    try {
      return localStorage.getItem("nerdMode") === "true";
    } catch {
      return false;
    }
  });

  useLayoutEffect(() => {
    client.setNerdMode(nerdMode);
  }, [client, nerdMode]);

  function changeNerdMode(enabled: boolean) {
    setNerdMode(enabled);
    try {
      localStorage.setItem("nerdMode", String(enabled));
    } catch {
      // Keep the choice for this page when storage is unavailable.
    }
  }

  return (
    <main
      data-nerd-mode={nerdMode || undefined}
      className="mobile:px-4 mobile:pt-[clamp(1rem,5svh,3rem)] mx-auto max-w-[43rem] px-5 pt-[clamp(2rem,14svh,9rem)] pb-6"
    >
      <header className="mobile:mb-5 mb-7 flex min-h-11 items-center justify-between">
        <h1 className="mobile:text-[1.875rem] flex items-center gap-[0.65rem] text-[2.15rem]/none font-[750] tracking-[-0.06em]">
          <img src={mark} alt="" className="mobile:size-9 size-[42px]" />
          Spell
        </h1>
        <div className="flex gap-1">
          <SettingsButton nerdMode={nerdMode} onChange={changeNerdMode} />
          <AppearanceButton />
        </div>
      </header>
      <SpellingSurface client={client} nerdMode={nerdMode} />
    </main>
  );
}
