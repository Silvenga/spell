import { Activity, Database as DatabaseIcon, Files, Timer } from "lucide-react";
import { memo, useLayoutEffect, useRef } from "react";
import type { Database, QueryStats } from "../features/spell/spell-protocol";
import { Hint } from "./Hint";
import { Sources } from "./Sources";

type DiagnosticsProps = {
  database: Database | undefined;
  lastQuery: QueryStats | undefined;
};

const TIMING_GRID =
  "mobile:grid-cols-2 [&_dt]:text-muted grid grid-cols-4 gap-3 [&_dd]:mt-1 [&_dd]:font-medium";

const WORD_STATES: Record<QueryStats["spelling"], string> = {
  Known: "Found",
  Unknown: "Not found",
  NoWord: "None",
};

const COUNTS: Record<string, { label?: string; hint: string }> = {
  Words: { hint: "Distinct dictionary words, ignoring case and accents." },
  "Edit postings": {
    label: "Spelling links",
    hint: "Links between spelling patterns and words. A word can match many patterns.",
  },
  "Phonetic postings": {
    label: "Phonetic links",
    hint: "Links between phonetic codes and words. A word can have multiple codes.",
  },
  "Misspelling pairs": {
    label: "Listed corrections",
    hint: "Each misspelling and correction pair counts once. A misspelling can have several corrections.",
  },
  Contexts: { hint: "Distinct sequences of one or two preceding words." },
  Continuations: {
    label: "Phrases",
    hint: "Distinct two- and three-word phrases. Each stores its occurrence count.",
  },
};

const FILES: Record<string, string> = {
  lexicon: "Words and their frequencies. The other indexes reference each word by ID.",
  correction:
    "Spelling patterns, phonetic codes, listed corrections, and the learned edit model when present.",
  completion: "Contexts and phrase counts used to rank suggestions.",
};

function formatDuration(ms: number, decimals: number) {
  return `${Number(ms.toFixed(decimals))} ms`;
}

export const Diagnostics = memo(function Diagnostics({ database, lastQuery }: DiagnosticsProps) {
  const commit = useRef<HTMLElement>(null);

  useLayoutEffect(() => {
    if (lastQuery && commit.current) {
      commit.current.textContent = formatDuration(performance.now() - lastQuery.receivedAt, 2);
    }
  }, [lastQuery]);

  return (
    <section
      aria-label="Diagnostics"
      className="bg-paper border-line mobile:p-4 mt-6 space-y-5 rounded-2xl border p-5 text-sm tabular-nums pointer-coarse:mt-0 [&_dd]:select-text"
    >
      <div>
        <h2 className="mb-3 flex items-center gap-2 font-semibold">
          <Activity size={16} />
          Query
        </h2>
        <dl className={TIMING_GRID}>
          <div>
            <dt>
              <Hint text="Whether the final word is in the dictionary. None means there's no word to check.">
                Word
              </Hint>
            </dt>
            <dd>{lastQuery ? WORD_STATES[lastQuery.spelling] : "-"}</dd>
          </div>
          <div>
            <dt>
              <Hint text="Finding and ranking suggestions and preparing evidence. Excludes conversion to JavaScript.">
                Engine
              </Hint>
            </dt>
            <dd>{lastQuery ? formatDuration(lastQuery.engineMs, 2) : "-"}</dd>
          </div>
          <div>
            <dt>
              <Hint text="From sending the query to receiving the worker's reply. Includes engine time and message handling.">
                Round trip
              </Hint>
            </dt>
            <dd>{lastQuery ? formatDuration(lastQuery.roundTripMs, 2) : "-"}</dd>
          </div>
          <div>
            <dt>
              <Hint text="From receiving the reply to React updating the page. Excludes browser paint.">
                UI
              </Hint>
            </dt>
            <dd ref={commit}>{lastQuery ? null : "-"}</dd>
          </div>
        </dl>
      </div>
      {database && (
        <>
          <div className="border-line border-t pt-4">
            <h2 className="mb-3 flex items-center gap-2 font-semibold">
              <Timer size={16} />
              Startup
            </h2>
            <dl className={TIMING_GRID}>
              <div>
                <dt>
                  <Hint text="From initial loading until the engine is ready. Indexes and WASM load in parallel, so their times overlap.">
                    Total
                  </Hint>
                </dt>
                <dd>{formatDuration(database.startupMs, 1)}</dd>
              </div>
              <div>
                <dt>
                  <Hint text="Loading all three indexes into memory in parallel, including integrity checks.">
                    Indexes
                  </Hint>
                </dt>
                <dd>{formatDuration(database.indexLoadMs, 1)}</dd>
              </div>
              <div>
                <dt>
                  <Hint text="Loading and initializing the WASM module.">WASM</Hint>
                </dt>
                <dd>{formatDuration(database.wasmInitMs, 1)}</dd>
              </div>
              <div>
                <dt>
                  <Hint text="Copying the indexes into WASM memory, then decompressing and validating them.">
                    Engine
                  </Hint>
                </dt>
                <dd>{formatDuration(database.constructionMs, 1)}</dd>
              </div>
            </dl>
          </div>
          <div className="border-line border-t pt-4">
            <h2 className="mb-3 flex items-center gap-2 font-semibold">
              <DatabaseIcon size={16} />
              Database
            </h2>
            <dl className="mobile:grid-cols-1 [&_dt]:text-muted grid grid-cols-2 gap-x-10 gap-y-2 [&>div]:flex [&>div]:justify-between">
              <div>
                <dt>
                  <Hint text="Binary format and version of the indexes.">Format</Hint>
                </dt>
                <dd>SPELLIDX v{database.version}</dd>
              </div>
              <div>
                <dt>
                  <Hint text="Language tag stored in the indexes.">Language</Hint>
                </dt>
                <dd>{database.language}</dd>
              </div>
              {database.counts.map(([field, count]) => {
                const metric = COUNTS[field];
                return (
                  <div key={field}>
                    <dt>
                      {metric ? <Hint text={metric.hint}>{metric.label ?? field}</Hint> : field}
                    </dt>
                    <dd>{count.toLocaleString()}</dd>
                  </div>
                );
              })}
            </dl>
          </div>
          <div className="border-line border-t pt-4">
            <h2 className="mb-3 flex items-center gap-2 font-semibold">
              <Files size={16} />
              Indexes
            </h2>
            <table className="[&_th]:text-muted w-full text-left [&_td_button]:select-text [&_th]:font-normal max-[22rem]:[&_tr+tr]:pt-3 min-[22rem]:[&_tr+tr>*]:pt-2">
              <thead className="sr-only">
                <tr>
                  <th scope="col">Index</th>
                  <th scope="col">SHA-256</th>
                  <th scope="col">Packed size</th>
                </tr>
              </thead>
              <tbody>
                {database.files.map(({ name, bytes, digest }) => (
                  <tr key={name} className="mobile:grid mobile:grid-cols-[1fr_auto]">
                    <th scope="row" className="capitalize">
                      {FILES[name] ? <Hint text={FILES[name]}>{name}</Hint> : name}
                    </th>
                    <td className="mobile:row-start-2 mobile:text-left text-center font-mono text-xs">
                      <Hint text={digest}>{`${digest.slice(0, 8)}...${digest.slice(-8)}`}</Hint>
                    </td>
                    <td className="mobile:col-start-2 mobile:row-span-2 mobile:row-start-1 text-right">
                      <Hint
                        text={`${bytes.toLocaleString()} bytes in the packed file. ${(database.decodedBytes[name] / 1_048_576).toFixed(2)} MiB decoded (${database.decodedBytes[name].toLocaleString()} bytes).`}
                      >
                        {`${(bytes / 1_048_576).toFixed(2)} MiB packed`}
                      </Hint>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <Sources sources={database.sources} />
        </>
      )}
    </section>
  );
});
