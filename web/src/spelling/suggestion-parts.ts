const SEGMENTER = new Intl.Segmenter("en");

function letters(word: string) {
  return Array.from(SEGMENTER.segment(word), ({ segment }) => ({
    text: segment,
    key: segment
      .toLowerCase()
      .normalize("NFD")
      .replace(/\p{Mn}/gu, ""),
  }));
}

export function suggestionParts(originalWord: string, word: string) {
  const original = letters(originalWord);
  const suggested = letters(word);
  const matches = new Set<number>();

  function isSwap(i: number, j: number) {
    return original[i]!.key === suggested[j + 1]?.key && original[i + 1]?.key === suggested[j]!.key;
  }

  // Suffix distances let us walk forward and keep the earliest match for repeated letters.
  const costs = Array.from(
    { length: original.length + 1 },
    () => new Uint32Array(suggested.length + 1),
  );
  for (let i = original.length; i >= 0; i--) {
    const row = costs[i]!;
    for (let j = suggested.length; j >= 0; j--) {
      if (i === original.length) {
        row[j] = suggested.length - j;
      } else if (j === suggested.length) {
        row[j] = original.length - i;
      } else if (original[i]!.key === suggested[j]!.key) {
        row[j] = costs[i + 1]![j + 1]!;
      } else {
        const next = costs[i + 1]!;
        const swap = isSwap(i, j) ? costs[i + 2]![j + 2]! : Infinity;
        row[j] = 1 + Math.min(next[j + 1]!, row[j + 1]!, next[j]!, swap);
      }
    }
  }

  let i = 0;
  let j = 0;
  while (i < original.length && j < suggested.length) {
    const remaining = costs[i]![j]! - 1;
    if (original[i]!.key === suggested[j]!.key) {
      matches.add(j);
      i++;
      j++;
    } else if (isSwap(i, j) && costs[i + 2]![j + 2] === remaining) {
      i += 2;
      j += 2;
    } else if (costs[i + 1]![j + 1] === remaining) {
      i++;
      j++;
    } else if (costs[i]![j + 1] === remaining) {
      j++;
    } else {
      // A deletion emphasizes the entire remaining suffix.
      break;
    }
  }

  const parts: { text: string; changed: boolean }[] = [];
  for (const [index, { text }] of suggested.entries()) {
    const changed = !matches.has(index);
    const last = parts.at(-1);
    if (last?.changed === changed) {
      last.text += text;
    } else {
      parts.push({ text, changed });
    }
  }
  return parts;
}
