import type { PlyData, PositionEval } from "../../api/tauri";
import { evalLevel, formatAccuracy, formatEval } from "../../lib/format";
import { MOVE_CLASS } from "../../lib/moveClass";
import { ClassBadge } from "../ui/ClassBadge";

interface MoveCardProps {
  /** Lance selecionado; null na posição inicial. */
  ply: PlyData | null;
  value: PositionEval | null;
  accuracyWhite: number | null;
  accuracyBlack: number | null;
}

export function MoveCard({ ply, value, accuracyWhite, accuracyBlack }: MoveCardProps) {
  const kind = ply?.review?.class;
  const style = kind && MOVE_CLASS[kind];
  const betterMove = kind !== "Best" && kind !== "Book" ? ply?.best_san : null;
  const chip = !value ? "none" : evalLevel(value) >= 0 ? "white" : "black";

  return (
    <section className="move-card" aria-label="Lance selecionado" aria-live="polite">
      <div className="move-card__head">
        {kind && <ClassBadge kind={kind} className="move-card__badge" />}
        <div className="move-card__title" style={{ color: style?.titleColor }}>
          {ply ? [ply.san, style?.sentence].filter(Boolean).join(" ") : "Posição inicial"}
        </div>
        <div className={`eval-chip eval-chip--${chip}`}>{formatEval(value)}</div>
      </div>
      {betterMove && (
        <div className="move-card__best">
          Melhor era <strong>{betterMove}</strong>
        </div>
      )}
      <div className="move-card__accuracy">
        <Accuracy side="white" label="Brancas" value={accuracyWhite} />
        <Accuracy side="black" label="Pretas" value={accuracyBlack} />
      </div>
    </section>
  );
}

interface AccuracyProps {
  side: "white" | "black";
  label: string;
  value: number | null;
}

function Accuracy({ side, label, value }: AccuracyProps) {
  return (
    <div className="accuracy-box" title={`Precisão das ${label.toLowerCase()}`}>
      <span className={`swatch swatch--${side}`} aria-hidden="true" />
      {label}
      <strong>{formatAccuracy(value)}</strong>
    </div>
  );
}
