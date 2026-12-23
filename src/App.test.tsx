import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { App } from "./App";
import { APP_NAME } from "./lib/app";

afterEach(cleanup);

it("starts empty, then fills the deck with demo sessions", () => {
  render(<App />);
  expect(screen.getByRole("heading", { name: APP_NAME })).toBeInTheDocument();
  expect(screen.queryByText("Demo data")).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Try demo mode" }));
  expect(screen.getAllByRole("article")).toHaveLength(9);
  expect(screen.getByText("Demo data")).toBeInTheDocument();
});
