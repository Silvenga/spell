import { expect, test } from "vitest";
import { suggestionParts } from "./suggestion-parts";

test.each([
  ["", "flight", ["flight"]],
  ["fli", "flight", ["ght"]],
  ["fligt", "flight", ["h"]],
  ["mistory", "mystery", ["y", "e"]],
  ["recieve", "receive", ["ei"]],
  ["comming", "coming", ["ing"]],
  ["xflight", "flight", ["flight"]],
  ["flightt", "flight", []],
  ["flight", "flight", []],
  ["FL\u00cd", "Flight", ["ght"]],
  ["Re\u0301sume\u0301", "resume", []],
  ["caf", "Cafe\u0301", ["e\u0301"]],
])("When comparing %j to %j then the changed parts should be %j", (original, word, changes) => {
  const parts = suggestionParts(original, word);

  expect(parts.map((part) => part.text).join("")).toBe(word);
  expect(parts.filter((part) => part.changed).map((part) => part.text)).toEqual(changes);
});
