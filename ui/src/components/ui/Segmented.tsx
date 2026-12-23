import { useId } from "react";

interface Option<T extends string> {
  value: T;
  label: string;
}

interface Props<T extends string> {
  label: string;
  value: T;
  options: Option<T>[];
  onChange: (v: T) => void;
  showLabel?: boolean;
  disabled?: boolean;
  disabledReason?: string | null;
}

export function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
  showLabel = true,
  disabled = false,
  disabledReason = null,
}: Props<T>) {
  const reasonId = useId();
  const showReason = disabled && Boolean(disabledReason);

  return (
    <div className="segmented-field" title={showReason ? disabledReason! : undefined}>
      {showLabel && <span className="segmented-field__label">{label}</span>}
      <div
        className="segmented"
        role="group"
        aria-label={label}
        aria-describedby={showReason ? reasonId : undefined}
      >
        {options.map((o) => (
          <button
            key={o.value}
            type="button"
            className="segmented__option"
            aria-pressed={o.value === value}
            disabled={disabled}
            onClick={() => onChange(o.value)}
          >
            {o.label}
          </button>
        ))}
      </div>
      {showReason && (
        <span id={reasonId} className="segmented-field__reason">
          {disabledReason}
        </span>
      )}
    </div>
  );
}
