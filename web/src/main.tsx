import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { SpellClient } from "./features/spell/spell-client";

const spellClient = new SpellClient();
import.meta.hot?.dispose(() => spellClient.dispose());

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App client={spellClient} />
  </StrictMode>,
);
