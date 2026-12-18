import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";

// A-Z first so a duplicate on the machine-readable page keeps the alphabetical credit.
const MACHINE_REVISION = 1199637275;
const REVISIONS = [
  1336571550,
  1299953868,
  1379143841,
  1379145769,
  1197210270,
  1379146657,
  1288980058,
  1373338013,
  1297043490,
  1379145318,
  1367330480,
  1300932336,
  1379145148,
  1316640619,
  1319253120,
  1391760942,
  908604752,
  1327500748,
  1379144178,
  1341743277,
  1344505661,
  1345197844,
  1379146254,
  442603953,
  1161304441,
  1052234311,
  MACHINE_REVISION,
];
const WIKITEXT_SHA256 = "32c7f4bc48530636161c603c0673bb2540121a1d097c50614d6db0047b81ec0c";
const ESDB_SHA256 = "fe44d9ed8804beb4dfb78c10e1625e9a1f670f0b3074094c92e70bde6e6b0ac9";

// Split phrases, editorial rewrites, regional variants, and flagged false positives.
const EXCLUDED = new Set([
  "alot",
  "amonth",
  "arival",
  "dukeship",
  "geometrician",
  "geometricians",
  "idaeidae",
  "inspite",
  "mohammedans",
  "protem",
  "speciality",
  "tamborine",
  "tarif",
  "unconfortability",
  "unwieldly",
]);
const LABEL =
  / \[(?:plural|singular|possessive|contraction|American|Amer|American English|English)\]$/;
// Unlinked bullets on alphabetical pages document false positives.
const LINKED_ENTRY = /^\* *\{\{search link\|([^|\n]+)\|[^}\n]*\}\} *\(([^)\n]+)\)/gim;
const MACHINE_ENTRY = /^ ([^\n]+?)->(.+)$/gm;

type Revision = { revid: number; slots?: { main?: { content?: string } } };
type WikipediaResponse = {
  error?: { info: string };
  query?: { pages?: { revisions?: Revision[] }[] };
};

function normalize(word: string) {
  return word
    .trim()
    .toLowerCase()
    .replaceAll("\u2019", "'")
    .normalize("NFD")
    .replace(/\p{Mn}/gu, "");
}

async function fetchRevisions(ids: number[]) {
  const params = new URLSearchParams({
    action: "query",
    format: "json",
    formatversion: "2",
    prop: "revisions",
    revids: ids.join("|"),
    rvprop: "ids|content",
    rvslots: "main",
  });
  const response = await fetch(`https://en.wikipedia.org/w/api.php?${params}`, {
    headers: { "User-Agent": "Spell/1.0 (https://github.com/Silvenga/spell)" },
    signal: AbortSignal.timeout(60_000),
  });
  if (!response.ok) {
    throw new Error(`Wikipedia returned HTTP ${response.status} for revisions ${ids.join(", ")}`);
  }
  const data: WikipediaResponse = await response.json();
  if (data.error) {
    throw new Error(`Wikipedia: ${data.error.info}`);
  }
  const revisions = new Map<number, string>();
  for (const page of data.query?.pages ?? []) {
    for (const revision of page.revisions ?? []) {
      const text = revision.slots?.main?.content;
      if (typeof text === "string") {
        revisions.set(revision.revid, text);
      }
    }
  }
  return ids.map((id) => {
    const text = revisions.get(id);
    if (text == null) {
      throw new Error(`Wikipedia revision ${id} is missing or unavailable`);
    }
    return { id, text };
  });
}

const inventoryPath = ".cache/spell-gen/en_US.txt";
if (!existsSync(inventoryPath)) {
  throw new Error(`Missing ${inventoryPath}. Run crates/spell-gen/prepare.sh first.`);
}
const inventory = readFileSync(inventoryPath);
if (createHash("sha256").update(inventory).digest("hex") !== ESDB_SHA256) {
  throw new Error("Unexpected ESDB inventory. Run crates/spell-gen/prepare.sh first.");
}
const words = new Set(inventory.toString().split(/\r?\n/).filter(Boolean).map(normalize));
const pages = [];
const snapshot = createHash("sha256");
for (let start = 0; start < REVISIONS.length; start += 9) {
  const batch = await fetchRevisions(REVISIONS.slice(start, start + 9));
  for (const page of batch) {
    snapshot.update(page.text);
    pages.push(page);
  }
}
if (snapshot.digest("hex") !== WIKITEXT_SHA256) {
  throw new Error("Unexpected Wikipedia snapshot");
}

const pairs = new Map<string, number>();
const rejected = {
  unsupportedInput: 0,
  identity: 0,
  knownInput: 0,
  unknownTarget: 0,
  editorial: 0,
  duplicate: 0,
};
for (const { id, text } of pages) {
  const pattern = id === MACHINE_REVISION ? MACHINE_ENTRY : LINKED_ENTRY;
  for (const [, input, alternatives] of text.replace(/<!--.*?-->/gs, "").matchAll(pattern)) {
    if (!input || !alternatives) {
      continue;
    }
    const query = normalize(input.trim().replace(/^"+|"+$/g, ""));
    // A comma followed by ]] before the next bracket belongs to the link, not the list.
    for (const alternative of alternatives.split(/,(?![^[\]]*\]\])/)) {
      const word = alternative.replace(/\[\[(?:[^\]|]+\|)?([^\]]+)\]\]/g, "$1");
      const target = normalize(word.trim().replace(LABEL, ""));
      const pair = `${query}\t${target}`;
      if (!/^[a-z]+(?:'[a-z]+)*$/.test(query)) {
        rejected.unsupportedInput++;
      } else if (query === target) {
        rejected.identity++;
      } else if (words.has(query)) {
        rejected.knownInput++;
      } else if (!words.has(target)) {
        rejected.unknownTarget++;
      } else if (
        EXCLUDED.has(query) ||
        (/^ut[ai]l/.test(query) && (target === "use" || target === "used"))
      ) {
        rejected.editorial++;
      } else if (pairs.has(pair)) {
        rejected.duplicate++;
      } else {
        pairs.set(pair, id);
      }
    }
  }
}

const rows = [...pairs.keys()].sort().map((pair) => `${pairs.get(pair)}\t${pair}\n`);
mkdirSync("target", { recursive: true });
writeFileSync("target/spelling-pairs.tsv", rows.join(""));
console.log(`Wrote ${rows.length} pairs to target/spelling-pairs.tsv. Rejected:`, rejected);
