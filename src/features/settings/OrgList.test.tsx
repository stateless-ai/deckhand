import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { OrgList } from "./OrgList";

afterEach(cleanup);

const field = () => screen.getByRole("textbox", { name: "GitHub org" });

const add = (text: string) => {
  fireEvent.change(field(), { target: { value: text } });
  fireEvent.click(screen.getByRole("button", { name: "Add" }));
};

it("has no list without orgs", () => {
  render(
    <OrgList orgs={[]} isBusy={false} onAdd={vi.fn()} onRemove={vi.fn()} />,
  );
  expect(screen.queryByRole("list")).toBeNull();
});

it("lists the orgs in order", () => {
  render(
    <OrgList
      orgs={["acme", "tide"]}
      isBusy={false}
      onAdd={vi.fn()}
      onRemove={vi.fn()}
    />,
  );
  const items = screen.getAllByRole("listitem");
  expect(items.map((item) => item.firstChild?.textContent)).toEqual([
    "acme",
    "tide",
  ]);
});

it("removes the org its button names", () => {
  const onRemove = vi.fn();
  render(
    <OrgList
      orgs={["acme", "tide"]}
      isBusy={false}
      onAdd={vi.fn()}
      onRemove={onRemove}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Remove tide" }));
  expect(onRemove).toHaveBeenCalledTimes(1);
  expect(onRemove).toHaveBeenCalledWith("tide");
});

it("adds a new org, trimmed, and empties the field", () => {
  const onAdd = vi.fn();
  render(
    <OrgList orgs={["acme"]} isBusy={false} onAdd={onAdd} onRemove={vi.fn()} />,
  );
  add("  tide  ");
  expect(onAdd).toHaveBeenCalledTimes(1);
  expect(onAdd).toHaveBeenCalledWith("tide");
  expect(field()).toHaveValue("");
});

it("empties the field when the org is already there, ignoring case", () => {
  const onAdd = vi.fn();
  render(
    <OrgList orgs={["acme"]} isBusy={false} onAdd={onAdd} onRemove={vi.fn()} />,
  );
  add("ACME");
  expect(onAdd).not.toHaveBeenCalled();
  expect(field()).toHaveValue("");
});

it("adds nothing for an empty field", () => {
  const onAdd = vi.fn();
  render(
    <OrgList orgs={["acme"]} isBusy={false} onAdd={onAdd} onRemove={vi.fn()} />,
  );
  add("   ");
  expect(onAdd).not.toHaveBeenCalled();
});

it("keeps the field and adds nothing while it is busy", () => {
  const onAdd = vi.fn();
  render(<OrgList orgs={["acme"]} isBusy onAdd={onAdd} onRemove={vi.fn()} />);
  add("tide");
  expect(onAdd).not.toHaveBeenCalled();
  expect(field()).toHaveValue("tide");
});

it("removes nothing while it is busy", () => {
  const onRemove = vi.fn();
  render(
    <OrgList orgs={["acme"]} isBusy onAdd={vi.fn()} onRemove={onRemove} />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Remove acme" }));
  expect(onRemove).not.toHaveBeenCalled();
});
