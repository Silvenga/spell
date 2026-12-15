import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { AppearanceButton } from "./AppearanceButton";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
  delete document.documentElement.dataset.appearance;
});

test("When the user chooses dark then the app should apply and save the preference", async () => {
  render(<AppearanceButton />);

  fireEvent.click(screen.getByRole("button"));
  fireEvent.click(await screen.findByRole("menuitemradio", { name: "Dark" }));

  expect(document.documentElement.dataset.appearance).toBe("dark");
  expect(localStorage.getItem("appearance")).toBe("dark");
});

test("When storage is blocked then the user should still be able to return to system appearance", async () => {
  document.documentElement.dataset.appearance = "light";
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new DOMException("Storage blocked");
  });
  render(<AppearanceButton />);

  fireEvent.click(screen.getByRole("button"));
  fireEvent.click(await screen.findByRole("menuitemradio", { name: "System" }));

  expect(document.documentElement.dataset.appearance).toBe("system");
});
