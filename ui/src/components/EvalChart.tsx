import type { PlyData } from "../api/tauri";

interface EvalChartProps {
  plies: PlyData[];
  selectedIndex: number;
  onSelectPly: (index: number) => void;
}

export function EvalChart({
  plies,
  selectedIndex,
  onSelectPly,
}: EvalChartProps) {
  const points = plies
    .map((p, idx) =>
      p.review ? { idx, whiteEp: p.review.white_ep_after, san: p.san } : null,
    )
    .filter((v): v is { idx: number; whiteEp: number; san: string } => v !== null);

  if (points.length === 0) {
    return null;
  }

  const width = 320;
  const height = 90;
  const denom = Math.max(1, plies.length - 1);
  const coords = points.map((pt) => ({
    ...pt,
    x: (pt.idx / denom) * (width - 16) + 8,
    y: (1 - pt.whiteEp) * (height - 16) + 8,
  }));

  const polyline = coords.map((c) => `${c.x},${c.y}`).join(" ");

  return (
    <div className="eval-chart">
      <svg
        viewBox={`0 0 ${width} ${height}`}
        className="eval-chart-svg"
        aria-label="Gráfico de avaliação"
      >
        <line
          x1="0"
          y1={height / 2}
          x2={width}
          y2={height / 2}
          stroke="currentColor"
          strokeOpacity="0.2"
          strokeDasharray="3 3"
        />
        <polyline
          fill="none"
          stroke="#38bdf8"
          strokeWidth="2"
          points={polyline}
        />
        {coords.map((c) => (
          <circle
            key={c.idx}
            data-testid={`eval-point-${c.idx + 1}`}
            cx={c.x}
            cy={c.y}
            r={c.idx === selectedIndex ? 5 : 3}
            fill={c.idx === selectedIndex ? "#f59e0b" : "#38bdf8"}
            className="eval-chart-point"
            onClick={() => onSelectPly(c.idx)}
          />
        ))}
      </svg>
    </div>
  );
}
