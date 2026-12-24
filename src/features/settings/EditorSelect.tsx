import type { FileApp } from "../../lib/settings";

export function EditorSelect({
  apps,
  value,
  onChange,
}: {
  /** Those on this Mac. Null while they are looked for. */
  apps: readonly FileApp[] | null;
  /** The id of the chosen one. Null is the Mac's own choice. */
  value: string | null;
  onChange: (id: string | null) => void;
}) {
  const stale: { id: string; label: string } | null =
    value === null
      ? null
      : apps === null || !apps.some((one) => one.id === value)
        ? {
            id: value,
            label: apps === null ? value : `${value} (not installed)`,
          }
        : null;
  return (
    <select
      aria-label="Open files with"
      value={value ?? ""}
      onChange={({ target }) =>
        onChange(target.value === "" ? null : target.value)
      }
      className="max-w-full rounded-card border border-line bg-deck px-2 py-1 text-body text-ink"
    >
      <option value="">The Mac's choice</option>
      {(apps ?? []).map((one) => (
        <option key={one.id} value={one.id}>
          {one.name}
        </option>
      ))}
      {stale !== null && <option value={stale.id}>{stale.label}</option>}
    </select>
  );
}
