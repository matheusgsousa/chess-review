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
  return (
    <div className="segmented-field" title={disabled && disabledReason ? disabledReason : undefined}>
      {showLabel && <span className="segmented-field__label">{label}</span>}
      <div className="segmented" role="group" aria-label={label}>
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
    </div>
  );
}
