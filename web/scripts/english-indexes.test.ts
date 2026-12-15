import { expect, test } from "vitest";
import { englishIndexes } from "./english-indexes";

const lexicon = "lexicon.ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad.index";
const correction = `correction.${"0".repeat(64)}.index`;
const completion = `completion.${"f".repeat(64)}.index`;

test("When all indexes exist then the mapping should include public URLs and SHA-256 integrity", () => {
  const indexes = englishIndexes([completion, "SOURCES.md", lexicon, correction]);

  expect(indexes).toEqual({
    lexicon: {
      url: `/indexes/en/${lexicon}`,
      integrity: "sha256-ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=",
    },
    correction: {
      url: `/indexes/en/${correction}`,
      integrity: "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
    },
    completion: {
      url: `/indexes/en/${completion}`,
      integrity: "sha256-//////////////////////////////////////////8=",
    },
  });
});

test("When a digest is malformed then discovery should report the missing index", () => {
  const indexes = englishIndexes([lexicon, correction, "completion.partial.index"]);

  expect(indexes).toEqual({ error: expect.stringContaining("completion") });
});

test("When two versions exist then discovery should reject the ambiguous kind", () => {
  const duplicate = `correction.${"1".repeat(64)}.index`;

  const indexes = englishIndexes([lexicon, correction, completion, duplicate]);

  expect(indexes).toEqual({ error: expect.stringContaining("correction") });
});
