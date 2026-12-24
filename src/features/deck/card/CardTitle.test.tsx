import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { CardTitle } from "./CardTitle";

afterEach(cleanup);

const title = { title: "Fix the login", path: "/Users/me/app", className: "" };

it("shows that it can be clicked, and says at once what that does", () => {
  const onRead = vi.fn();
  const { container } = render(<CardTitle {...title} onRead={onRead} />);
  const button = screen.getByRole("button", { name: "Fix the login" });
  expect(container.querySelector("svg")).toBeInTheDocument();
  expect(screen.queryByRole("tooltip")).toBeNull();
  fireEvent.pointerEnter(button);
  expect(screen.getByRole("tooltip")).toHaveTextContent(
    "Read the conversation/Users/me/app",
  );
  fireEvent.pointerLeave(button);
  expect(screen.queryByRole("tooltip")).toBeNull();
  fireEvent.click(button);
  expect(onRead).toHaveBeenCalledOnce();
});

it("is plain text without a conversation", () => {
  const { container } = render(<CardTitle {...title} onRead={null} />);
  expect(screen.queryByRole("button")).toBeNull();
  expect(container.querySelector("svg")).toBeNull();
  expect(screen.getByRole("heading")).toHaveTextContent("Fix the login");
});
