import type { ComponentProps, ReactNode } from "react";
import { useTooltip } from "./use-tooltip";

/** A button with only an icon. Pointing at it says at once what it does. */
export function IconButton({
  label,
  hint = label,
  children,
  ...button
}: {
  /** Its name for screen readers. */
  label: string;
  /** What is shown, when that is shorter than its name. */
  hint?: string;
  children: ReactNode;
} & Omit<ComponentProps<"button">, "children" | "className" | "type">) {
  const { anchor, watch, tooltip } = useTooltip(hint);
  return (
    <>
      <button
        {...button}
        {...watch}
        ref={anchor}
        type="button"
        aria-label={label}
        className="rounded-card p-0.5 text-ink-soft hover:bg-raised hover:text-ink aria-disabled:cursor-wait"
      >
        {children}
      </button>
      {tooltip}
    </>
  );
}
