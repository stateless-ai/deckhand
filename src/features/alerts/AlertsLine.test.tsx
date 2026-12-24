import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { canTurnOnAlerts, turnOnAlerts } from "../../lib/alerts";
import { AlertsLine } from "./AlertsLine";

vi.mock("../../lib/alerts");

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

const button = { name: "Turn on alerts" };

it("is not there once the user has decided", async () => {
  vi.mocked(canTurnOnAlerts).mockResolvedValue(false);
  render(<AlertsLine />);
  await waitFor(() => expect(canTurnOnAlerts).toHaveBeenCalled());
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
});

it("lets macOS ask, and goes away after the answer", async () => {
  vi.mocked(canTurnOnAlerts).mockResolvedValue(true);
  let answer = () => {};
  vi.mocked(turnOnAlerts).mockReturnValue(
    new Promise((resolve) => {
      answer = resolve;
    }),
  );
  render(<AlertsLine />);
  fireEvent.click(await screen.findByRole("button", button));
  expect(screen.getByRole("button", button)).toBeDisabled();
  answer();
  await waitFor(() =>
    expect(screen.queryByRole("button")).not.toBeInTheDocument(),
  );
});

it("stays and says why when macOS did not ask", async () => {
  vi.mocked(canTurnOnAlerts).mockResolvedValue(true);
  vi.mocked(turnOnAlerts).mockRejectedValue("not allowed");
  render(<AlertsLine />);
  fireEvent.click(await screen.findByRole("button", button));
  expect(await screen.findByRole("alert")).toHaveTextContent("not allowed");
  expect(screen.getByRole("button", button)).toBeEnabled();
});
