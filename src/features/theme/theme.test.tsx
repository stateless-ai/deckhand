import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { ThemeSwitch } from "./ThemeSwitch";
import { loadTheme } from "./theme";

afterEach(() => {
  cleanup();
  localStorage.clear();
  delete document.documentElement.dataset.theme;
});

it("follows the Mac until a choice is made", () => {
  render(<ThemeSwitch />);
  expect(screen.getByRole("radio", { name: "System" })).toBeChecked();
});

it("applies a choice at once and remembers it", () => {
  const { unmount } = render(<ThemeSwitch />);
  fireEvent.click(screen.getByRole("radio", { name: "Dark" }));
  expect(document.documentElement).toHaveAttribute("data-theme", "dark");
  unmount();
  render(<ThemeSwitch />);
  expect(screen.getByRole("radio", { name: "Dark" })).toBeChecked();
});

it("ignores a saved value it does not know", () => {
  localStorage.setItem("theme", "purple");
  expect(loadTheme()).toBe("system");
});
