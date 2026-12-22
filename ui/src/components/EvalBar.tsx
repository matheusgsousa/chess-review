interface EvalBarProps {
  whiteEp: number;
}

export function EvalBar({ whiteEp }: EvalBarProps) {
  const clamped = Math.max(0.02, Math.min(0.98, whiteEp));
  const whitePct = Math.round(clamped * 100);

  return (
    <div
      className="eval-bar"
      role="meter"
      aria-label="Avaliação da posição"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={whitePct}
    >
      <div className="eval-bar-black" style={{ height: `${100 - whitePct}%` }} />
      <div className="eval-bar-white" style={{ height: `${whitePct}%` }} />
    </div>
  );
}
