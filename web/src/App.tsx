import { useState } from "react";
import { AppearanceButton } from "./AppearanceButton";
import { EMPTY, FIXTURES, POPULATED, type Fixture } from "./fixtures";
import mark from "./spell.svg";
import { KeyboardHints } from "./spelling/KeyboardHints";
import { SpellingStatus } from "./spelling/SpellingStatus";
import { SpellingSurface } from "./spelling/SpellingSurface";

export function App() {
  const [fixture, setFixture] = useState(EMPTY);
  const [value, setValue] = useState("");
  const result = value === fixture.input ? fixture : null;

  function showFixture(next: Fixture) {
    setFixture(next);
    setValue(next.input);
  }

  return (
    <main className="mobile:px-4 mobile:pt-[clamp(1rem,5svh,3rem)] mx-auto max-w-[43rem] px-5 pt-[clamp(2rem,14svh,9rem)] pb-6">
      <header className="mobile:mb-5 mb-7 flex min-h-11 items-center justify-between">
        <h1 className="mobile:text-[1.875rem] flex items-center gap-[0.65rem] text-[2.15rem]/none font-[750] tracking-[-0.06em]">
          <img src={mark} alt="" className="mobile:size-9 size-[42px]" />
          Spell
        </h1>
        <AppearanceButton />
      </header>
      <SpellingSurface
        key={fixture.label}
        value={value}
        onValueChange={setValue}
        edit={result?.edit ?? null}
        suggestions={result?.suggestions ?? []}
        focus={fixture.focus ?? false}
        highlight={fixture.highlight ?? false}
      />
      <SpellingStatus
        feedback={value ? result?.feedback : "empty"}
        word={result?.edit?.originalWord}
        onRetry={() => showFixture(POPULATED)}
      />
      <KeyboardHints />
      <label className="text-muted mt-8 flex items-center justify-center gap-2 text-sm">
        Fixture
        <select
          className="border-line bg-paper text-ink min-h-11 rounded-xl border px-3"
          value={result?.label ?? ""}
          onChange={(event) => showFixture(FIXTURES[event.target.selectedIndex]!)}
        >
          {FIXTURES.map(({ label }) => (
            <option key={label}>{label}</option>
          ))}
          <option hidden disabled value="">
            Custom
          </option>
        </select>
      </label>
    </main>
  );
}
