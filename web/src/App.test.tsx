import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { App } from "./App";

test("When the app opens then the heading should identify Spell", () => {
  render(<App />);

  expect(screen.getByRole("heading").textContent).toBe("Spell");
});
