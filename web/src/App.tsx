import { useLayoutEffect, useState } from "react";
import { AppearanceButton } from "./AppearanceButton";
import type { SpellClient } from "./features/spell/spell-client";
import { OfflineButton } from "./OfflineButton";
import { SettingsButton } from "./SettingsButton";
import mark from "./spell.svg";
import { SpellingSurface } from "./spelling/SpellingSurface";

function hasNerdFragment() {
  return window.location.hash === "#nerd";
}

export function App({ client }: { client: SpellClient }) {
  const [nerdPreference, setNerdPreference] = useState(() => {
    try {
      return localStorage.getItem("nerdMode") === "true";
    } catch {
      return false;
    }
  });
  const [nerdOverride, setNerdOverride] = useState(hasNerdFragment);
  const nerdMode = nerdPreference || nerdOverride;

  useLayoutEffect(() => {
    function onHashChange() {
      setNerdOverride(hasNerdFragment());
    }
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  useLayoutEffect(() => {
    client.setNerdMode(nerdMode);
  }, [client, nerdMode]);

  function changeNerdMode(enabled: boolean) {
    if (!enabled && nerdOverride) {
      const url = new URL(window.location.href);
      url.hash = "";
      history.replaceState(history.state, "", url);
      setNerdOverride(false);
    }
    setNerdPreference(enabled);
    try {
      localStorage.setItem("nerdMode", String(enabled));
    } catch {
      // Keep the choice for this page when storage is unavailable.
    }
  }

  return (
    <div className="flex min-h-dvh flex-col">
      <main className="mobile:px-4 mobile:pt-[clamp(1rem,5svh,3rem)] mx-auto w-full max-w-[43rem] px-5 pt-[clamp(2rem,14svh,9rem)] pb-6">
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
      <footer className="mt-auto flex justify-center pb-6">
        {import.meta.env.PROD && <OfflineButton status={client.offline} />}
        <a
          href="https://github.com/Silvenga/spell"
          target="_blank"
          rel="noopener"
          aria-label="Source code"
          className="icon-button"
        >
          <svg aria-hidden="true" viewBox="0 0 24 24" fill="currentColor" className="size-5">
            <path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12" />
          </svg>
        </a>
      </footer>
    </div>
  );
}
