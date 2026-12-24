import type { ReactNode } from "react";

/** Only a picture. The button around it says what it does. */
function Icon({ children }: { children: ReactNode }) {
  return (
    <svg
      viewBox="0 0 16 16"
      aria-hidden="true"
      className="size-4 fill-none stroke-[1.5] stroke-current"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {children}
    </svg>
  );
}

const frame = <rect x="1.5" y="2.5" width="13" height="11" rx="2" />;

export function TerminalIcon() {
  return (
    <Icon>
      {frame}
      <path d="M4.5 6l2 2-2 2M8.5 10.5h3" />
    </Icon>
  );
}

export function AppIcon() {
  return (
    <Icon>
      {frame}
      <path d="M1.5 6h13M4 4.3h.01M6 4.3h.01" />
    </Icon>
  );
}

export function CodeIcon() {
  return (
    <Icon>
      <path d="M5.5 4.5L2 8l3.5 3.5M10.5 4.5L14 8l-3.5 3.5" />
    </Icon>
  );
}

export function PopOutIcon() {
  return (
    <Icon>
      <path d="M9.5 2.5h4v4M13.5 2.5L8 8M12 9.5v3a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1h3" />
    </Icon>
  );
}

export function BringInIcon() {
  return (
    <Icon>
      <path d="M1.5 8H9M6.5 5.5L9 8l-2.5 2.5M6 2.5h6.5a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H6" />
    </Icon>
  );
}

export function ExpandIcon() {
  return (
    <Icon>
      <path d="M9.5 2.5h4v4M13.5 2.5L9 7M6.5 13.5h-4v-4M2.5 13.5L7 9" />
    </Icon>
  );
}

export function ShrinkIcon() {
  return (
    <Icon>
      <path d="M13 7H9V3M9 7l4.5-4.5M3 9h4v4M7 9l-4.5 4.5" />
    </Icon>
  );
}

export function CloseIcon() {
  return (
    <Icon>
      <path d="M4 4l8 8M12 4l-8 8" />
    </Icon>
  );
}

export function ForwardIcon() {
  return (
    <Icon>
      <path d="M6 4l4 4-4 4" />
    </Icon>
  );
}
