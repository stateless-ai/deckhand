import { useId } from "react";

/** A row of choices where exactly one is on. Real radio inputs underneath. */
export function Segmented<T extends string | number>({
  legend,
  options,
  value,
  onChange,
}: {
  legend: string;
  options: readonly { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
}) {
  const name = useId();
  return (
    <fieldset className="flex items-center gap-0.5 rounded-card border border-line p-0.5">
      <legend className="sr-only">{legend}</legend>
      {options.map((option) => (
        <label key={option.value} className="cursor-pointer">
          <input
            type="radio"
            name={name}
            value={option.value}
            checked={value === option.value}
            onChange={() => onChange(option.value)}
            className="peer sr-only"
          />
          <span
            className={`block rounded-card px-2 py-0.5 text-small peer-focus-visible:outline-2 peer-focus-visible:outline-focus ${
              value === option.value ? "bg-raised text-ink" : "text-ink-soft"
            }`}
          >
            {option.label}
          </span>
        </label>
      ))}
    </fieldset>
  );
}
