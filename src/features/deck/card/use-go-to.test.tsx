import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { goToSession, loadTerminals, popOut } from "../../../lib/places";
import type { Session } from "../../../lib/session";
import { useGoTo } from "./use-go-to";

vi.mock("../../../lib/places", () => ({
  goToSession: vi.fn(),
  popOut: vi.fn(),
  loadTerminals: vi.fn(),
}));

const outsider = {
  id: "s1",
  title: "Fix it",
  agent: null,
  place: { kind: "terminal", app: "Ghostty" },
} as Session;
const inDeckhand = {
  id: "agent-a1",
  title: "Fix it",
  agent: { id: "a1", hasEnded: false, outside: null },
  place: null,
} as Session;
const window = { app: "Terminal", columns: 80, rows: 24 };
const terminals = [
  { id: "ghostty" as const, name: "Ghostty" },
  { id: "terminal" as const, name: "Terminal" },
];

function Harness(props: { session: Session; terminal: string | null }) {
  const { button, notice } = useGoTo(props.session, props.terminal);
  return (
    <>
      {button}
      {notice}
    </>
  );
}

const show = (session: Session, terminal: string | null = null) =>
  render(<Harness session={session} terminal={terminal} />);
const press = (name: string | RegExp) =>
  fireEvent.click(screen.getByRole("button", { name }));

beforeEach(() => {
  vi.mocked(goToSession).mockReset().mockResolvedValue({ kind: "there" });
  vi.mocked(popOut).mockReset().mockResolvedValue({ kind: "there" });
  vi.mocked(loadTerminals).mockReset().mockResolvedValue(terminals);
});
afterEach(cleanup);

it("goes to the session, and says in words where that is", async () => {
  show(outsider);
  const button = screen.getByRole("button");
  expect(button).toHaveAccessibleName("Go to terminal (Ghostty): Fix it");
  fireEvent.pointerEnter(button);
  const tip = screen.getByRole("tooltip");
  expect(tip).toHaveTextContent(/^Go to terminal \(Ghostty\)$/);
  fireEvent.pointerLeave(button);
  expect(screen.queryByRole("tooltip")).toBeNull();
  fireEvent.click(button);
  await waitFor(() => expect(button).toHaveAttribute("aria-disabled", "false"));
  expect(vi.mocked(goToSession).mock.calls).toEqual([["s1", false]]);
  expect(screen.queryByRole("status")).toBeNull();
});

it("has no button when it is not known where to go", () => {
  show({ ...outsider, place: null });
  expect(screen.queryByRole("button")).toBeNull();
});

it("says what to look for when only the app came forward", async () => {
  const message = "Look for app on the branch main";
  vi.mocked(goToSession).mockResolvedValue({ kind: "near", message });
  show(outsider);
  press(/Go to terminal/);
  expect(await screen.findByRole("status")).toHaveTextContent(message);
  press("OK");
  expect(screen.queryByRole("status")).toBeNull();
});

it("shows what went wrong", async () => {
  vi.mocked(goToSession).mockRejectedValue("This session has ended");
  show(outsider);
  press(/Go to terminal/);
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "This session has ended",
  );
});

it("explains the question of macOS before it comes", async () => {
  const explain = { kind: "explain" as const, app: "Ghostty" };
  vi.mocked(goToSession).mockResolvedValueOnce(explain);
  show(outsider);
  press(/Go to terminal/);
  const text = /may control Ghostty/;
  expect(await screen.findByText(text)).toBeInTheDocument();
  press("Continue");
  await waitFor(() => expect(screen.queryByText(text)).toBeNull());
  expect(vi.mocked(goToSession).mock.calls).toEqual([
    ["s1", false],
    ["s1", true],
  ]);
});

it("asks for a terminal the first time, and remembers it", async () => {
  const choose = { kind: "choose" as const, terminals, problem: null };
  vi.mocked(popOut).mockResolvedValueOnce(choose);
  show(inDeckhand);
  press("Pop out: Fix it");
  await screen.findByRole("status");
  expect(screen.getByRole("checkbox", { name: "From now on" })).toBeChecked();
  press("Terminal");
  await waitFor(() => expect(popOut).toHaveBeenCalledTimes(2));
  expect(popOut).toHaveBeenLastCalledWith({
    agent: "a1",
    terminal: "terminal",
    remember: true,
    mayAsk: false,
  });
});

it("a right click offers another terminal for once", async () => {
  show(inDeckhand, "Ghostty");
  const button = screen.getByRole("button", { name: /Pop out into Ghostty/ });
  fireEvent.contextMenu(button);
  const box = await screen.findByRole("checkbox", { name: "From now on" });
  expect(box).not.toBeChecked();
  press("Terminal");
  await waitFor(() => expect(popOut).toHaveBeenCalledOnce());
  const sent = vi.mocked(popOut).mock.calls[0]?.[0];
  expect(sent).toMatchObject({ terminal: "terminal", remember: false });
});

it("goes to the window an agent already has", async () => {
  const agent = { id: "a1", hasEnded: false, outside: window };
  show({ ...inDeckhand, agent }, "Ghostty");
  const button = screen.getByRole("button", { name: /terminal \(Terminal\)/ });
  fireEvent.contextMenu(button);
  fireEvent.click(button);
  await waitFor(() => expect(goToSession).toHaveBeenCalledOnce());
  expect(loadTerminals).not.toHaveBeenCalled();
  expect(popOut).not.toHaveBeenCalled();
});

it("an agent that ended cannot be popped out", () => {
  const agent = { id: "a1", hasEnded: true, outside: null };
  show({ ...inDeckhand, agent });
  expect(screen.queryByRole("button")).toBeNull();
});
