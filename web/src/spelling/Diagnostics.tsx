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

const COUNTS: Record<string, string> = {
  Words:
    "Distinct words in the dictionary after normalization. Spell looks up words without case or accent differences.",
  "Edit postings":
    "Links from spelling patterns to possible corrections. A word can appear under many patterns.",
  "Phonetic postings":
    "Links from phonetic codes to words. Spell uses these to find suggestions with a shared sound.",
  "Misspelling pairs":
    "Each pair links a spelling to one possible correction. A spelling can have several corrections.",
  Contexts:
    "Distinct sequences of one or two preceding words that Spell can use to look up a phrase.",
  Continuations:
    "Distinct links from a context to a word that followed it. Each link stores a context count.",
};

const FILES: Record<string, string> = {
  lexicon:
    "The dictionary of words and their frequencies. The other indexes refer to these words by number.",
  correction:
    "Spelling patterns, phonetic codes, and curated spelling pairs used to find corrections.",
  completion:
    "Contexts and their continuations. Spell uses these to match phrases and rank suggestions.",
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
      className="bg-paper border-line mobile:p-4 mt-6 space-y-5 rounded-2xl border p-5 text-sm tabular-nums pointer-coarse:mt-0"
    >
      <div>
        <h2 className="mb-3 flex items-center gap-2 font-semibold">
          <Activity size={16} />
          Last query
        </h2>
        <dl className={TIMING_GRID}>
          <div>
            <dt>
              <Hint text="Whether the final word of the last completed query is in the dictionary. None means there was no word to check.">
                Input word
              </Hint>
            </dt>
            <dd>{lastQuery?.spelling === "NoWord" ? "None" : (lastQuery?.spelling ?? "-")}</dd>
          </div>
          <div>
            <dt>
              <Hint text="Time the engine spent finding and ranking suggestions and preparing the evidence. This excludes conversion to JavaScript.">
                Engine
              </Hint>
            </dt>
            <dd>{lastQuery ? formatDuration(lastQuery.engineMs, 2) : "-"}</dd>
          </div>
          <div>
            <dt>
              <Hint text="Time from sending the query to the worker until its reply arrives. This includes engine time and message handling.">
                Worker round trip
              </Hint>
            </dt>
            <dd>{lastQuery ? formatDuration(lastQuery.roundTripMs, 2) : "-"}</dd>
          </div>
          <div>
            <dt>
              <Hint text="Time from receiving the worker reply until React updates the page. The browser paints the result afterward.">
                UI update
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
                  <Hint text="Time from the start of loading until the engine is ready for queries. Index loading and WASM initialization run in parallel, so their overlap counts only once.">
                    Total
                  </Hint>
                </dt>
                <dd>{formatDuration(database.startupMs, 1)}</dd>
              </div>
              <div>
                <dt>
                  <Hint text="Time to fetch all three indexes in parallel, verify their integrity, and read their contents into memory. Cached files can shorten this time.">
                    Load indexes
                  </Hint>
                </dt>
                <dd>{formatDuration(database.indexLoadMs, 1)}</dd>
              </div>
              <div>
                <dt>
                  <Hint text="Time to load and initialize the WebAssembly module before it can run the spelling engine.">
                    Initialize WASM
                  </Hint>
                </dt>
                <dd>{formatDuration(database.wasmInitMs, 1)}</dd>
              </div>
              <div>
                <dt>
                  <Hint text="Time to copy the index buffers into WebAssembly memory, then open and validate the indexes.">
                    Build engine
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
                  <Hint text="The binary file format and version verified by the engine when it opened the indexes.">
                    Format
                  </Hint>
                </dt>
                <dd>SPELLIDX v{database.version}</dd>
              </div>
              <div>
                <dt>
                  <Hint text="The language tag stored in the loaded indexes.">Language</Hint>
                </dt>
                <dd>{database.language}</dd>
              </div>
              {database.counts.map(([label, count]) => (
                <div key={label}>
                  <dt>{COUNTS[label] ? <Hint text={COUNTS[label]}>{label}</Hint> : label}</dt>
                  <dd>{count.toLocaleString()}</dd>
                </div>
              ))}
            </dl>
          </div>
          <div className="border-line border-t pt-4">
            <h2 className="mb-3 flex items-center gap-2 font-semibold">
              <Files size={16} />
              Index files
            </h2>
            <table className="[&_th]:text-muted w-full text-left [&_th]:font-normal max-[22rem]:[&_tr+tr]:pt-3 min-[22rem]:[&_tr+tr>*]:pt-2">
              <thead className="sr-only">
                <tr>
                  <th scope="col">File</th>
                  <th scope="col">SHA-256</th>
                  <th scope="col">Size</th>
                </tr>
              </thead>
              <tbody>
                {database.files.map(({ name, bytes, digest }) => (
                  <tr key={name} className="max-[22rem]:grid max-[22rem]:grid-cols-2">
                    <th scope="row" className="capitalize">
                      {FILES[name] ? <Hint text={FILES[name]}>{name}</Hint> : name}
                    </th>
                    <td className="text-center font-mono text-xs max-[22rem]:col-span-2 max-[22rem]:row-start-2 max-[22rem]:text-left">
                      <Hint text={digest}>{`${digest.slice(0, 8)}...${digest.slice(-8)}`}</Hint>
                    </td>
                    <td className="text-right">
                      <Hint
                        text={`${bytes.toLocaleString()} bytes`}
                      >{`${(bytes / 1_048_576).toFixed(2)} MiB`}</Hint>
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
