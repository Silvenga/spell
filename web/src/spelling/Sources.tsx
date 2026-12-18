import { ArrowUpRight, BookOpen, ChevronDown } from "lucide-react";
import { memo } from "react";
import type { Database } from "../features/spell/spell-protocol";

const LINK =
  "text-accent underline decoration-current/40 underline-offset-2 hover:decoration-current";

export const Sources = memo(function Sources({ sources }: Pick<Database, "sources">) {
  return (
    <details className="group/sources border-line border-t pt-4">
      <summary className="flex cursor-pointer list-none items-center gap-2 font-semibold">
        <BookOpen size={16} />
        Sources
        <ChevronDown size={16} className="text-muted ml-auto group-open/sources:rotate-180" />
      </summary>
      <div className="mt-4 space-y-5 wrap-anywhere">
        {sources.map(([kind, records]) => (
          <section key={kind} className="mobile:block grid grid-cols-[7rem_1fr] gap-3">
            <h3 className="mobile:mb-2 font-semibold capitalize">{kind}</h3>
            <div className="space-y-4 select-text">
              {records.map((source) => (
                <div key={source.url}>
                  <p className="font-medium">{source.purpose}</p>
                  <a
                    className={LINK}
                    href={source.url}
                    draggable={false}
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    {source.name}
                    <ArrowUpRight className="ml-0.5 inline" size={14} />
                  </a>
                  {(source.revisions.length === 0 ||
                    !/^\d+ (?:source |verified )?revisions?$/.test(source.version)) && (
                    <p>{source.version}</p>
                  )}
                  <p className="text-muted mt-1 text-xs/5">
                    {source.attribution}{" "}
                    <a
                      className={`${LINK} inline-block`}
                      href={source.licenseUrl}
                      draggable={false}
                      target="_blank"
                      rel="noopener noreferrer"
                    >
                      {source.license}
                    </a>
                  </p>
                  {source.revisions.length > 0 && (
                    <details className="mt-2">
                      <summary className="text-accent cursor-pointer select-none">
                        {source.revisions.length === 1
                          ? "1 revision"
                          : `${source.revisions.length} revisions`}
                      </summary>
                      <ul className="mt-2 flex flex-wrap gap-x-4 gap-y-1">
                        {source.revisions.map((url) => (
                          <li key={url}>
                            <a
                              className={`${LINK} inline-block py-1`}
                              href={url}
                              draggable={false}
                              target="_blank"
                              rel="noopener noreferrer"
                            >
                              {url.split("/").at(-1) || url}
                            </a>
                          </li>
                        ))}
                      </ul>
                    </details>
                  )}
                </div>
              ))}
            </div>
          </section>
        ))}
      </div>
    </details>
  );
});
