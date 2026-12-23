import { memo, useMemo } from "react";
import type { PlyData, PositionEval } from "../../api/tauri";
import { evalLevel } from "../../lib/format";
import { MOVE_CLASS } from "../../lib/moveClass";

interface EvalChartProps {
  plies: PlyData[];
  initialEval: PositionEval | null;
  /** Meio-lance ativo; 0 = posição inicial. */
  current: number;
  onSelect: (ply: number) => void;
}

const MIDDLE = 50;
/** Folga para a marca de um lance no limite da escala não ser cortada. */
const AMPLITUDE = 44;

/** Área da avaliação, em porcentagem do quadro: clara com as brancas à frente, escura com as pretas. */
export const EvalChart = memo(function EvalChart({
  plies,
  initialEval,
  current,
  onSelect,
}: EvalChartProps) {
  const points = useMemo(
    () =>
      [initialEval, ...plies.map((p) => p.eval_after)].map((value, index) => ({
        x: (index / plies.length) * 100,
        y: MIDDLE - evalLevel(value) * AMPLITUDE,
      })),
    [plies, initialEval],
  );

  const area = (limit: (y: number) => number) =>
    `0,${MIDDLE} ${points.map(({ x, y }) => `${x},${limit(y)}`).join(" ")} 100,${MIDDLE}`;
  const step = 100 / plies.length;
  const currentClass = plies[current - 1]?.review?.class;

  return (
    <div
      className="eval-chart"
      role="img"
      aria-label="Gráfico da avaliação ao longo da partida"
    >
      <svg viewBox="0 0 100 100" preserveAspectRatio="none">
        <polygon points={area((y) => Math.min(y, MIDDLE))} fill="var(--eval-white)" />
        <polygon points={area((y) => Math.max(y, MIDDLE))} fill="var(--eval-chart-below)" />
        <line className="eval-chart__zero" x1={0} x2={100} y1={MIDDLE} y2={MIDDLE} />
        <line
          className="eval-chart__current"
          x1={points[current].x}
          x2={points[current].x}
          y1={0}
          y2={100}
          style={{ stroke: currentClass && MOVE_CLASS[currentClass].color }}
        />
        {points.map(({ x }, index) => (
          <rect
            key={index}
            data-testid={`eval-point-${index}`}
            x={x - step / 2}
            y={0}
            width={step}
            height={100}
            onClick={() => onSelect(index)}
          />
        ))}
      </svg>
      {plies.map(({ review }, index) => {
        if (!review || !MOVE_CLASS[review.class].marked) return null;
        const { x, y } = points[index + 1];
        return (
          <span
            key={index}
            className="eval-chart__mark"
            style={{
              // No último lance, a marca encosta na borda em vez de ser cortada por ela.
              left: `min(${x}%, 100% - 5px)`,
              top: `${y}%`,
              background: MOVE_CLASS[review.class].color,
            }}
          />
        );
      })}
    </div>
  );
});
