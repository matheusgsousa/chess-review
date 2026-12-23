import type { PositionEval } from "../../api/tauri";
import { formatEval, formatEvalShort, whiteShare } from "../../lib/format";

interface EvalBarProps {
  value: PositionEval | null;
  flipped: boolean;
}

/** Barra ao lado do tabuleiro: as brancas ficam do mesmo lado que no tabuleiro. */
export function EvalBar({ value, flipped }: EvalBarProps) {
  const share = whiteShare(value);
  const whiteAhead = share >= 50;
  // O número fica na ponta de quem está melhor.
  const edge = whiteAhead !== flipped ? "bottom" : "top";

  return (
    <div
      className={`eval-bar${flipped ? " eval-bar--flipped" : ""}`}
      role="img"
      aria-label={value ? `Avaliação ${formatEval(value)}` : "Avaliação indisponível"}
    >
      <div className="eval-bar__white" style={{ height: `${share}%` }} />
      <span
        className={`eval-bar__label eval-bar__label--${edge} ${whiteAhead ? "on-white" : "on-black"}`}
      >
        {formatEvalShort(value)}
      </span>
    </div>
  );
}
