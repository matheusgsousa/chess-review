import { useEffect, useRef, useState } from "react";
import type { AccuracyPoint } from "../../api/tauri";
import { formatAccuracy, formatDate } from "../../lib/format";

interface Props {
  points: AccuracyPoint[];
  onOpen: (gameId: number) => void;
}

/** Vale até a primeira medida do cartão. */
const INITIAL_SIZE = { width: 600, height: 180 };
const PAD_L = 38;
const PAD_R = 14;
const PAD_T = 14;
const PAD_B = 18;

export function AccuracyTrend({ points, onOpen }: Props) {
  const [active, setActive] = useState<number | null>(null);
  const plot = useRef<HTMLDivElement>(null);
  const [{ width, height }, setSize] = useState(INITIAL_SIZE);
  const hasChart = points.length >= 2;

  // Desenha em pixels de verdade: o gráfico ocupa o cartão e o texto não escala.
  useEffect(() => {
    if (!plot.current) return;
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      if (width > 0 && height > 0) setSize({ width, height });
    });
    observer.observe(plot.current);
    return () => observer.disconnect();
  }, [hasChart]);

  if (!hasChart) {
    return (
      <div className="card chart">
        <div className="chart__head">
          <h2 className="card__title">Evolução da precisão</h2>
        </div>
        <div className="empty-inline">Analise ao menos duas partidas para ver a evolução.</div>
      </div>
    );
  }

  let min = Math.floor(Math.min(...points.map((p) => p.accuracy)) / 10) * 10;
  let max = Math.ceil(Math.max(...points.map((p) => p.accuracy)) / 10) * 10;
  if (min === max) {
    min = Math.max(0, min - 10);
    max = Math.min(100, max + 10);
  }
  const span = Math.max(1, max - min);
  const ticks = [min, Math.round((min + max) / 2), max];

  const plotW = width - PAD_L - PAD_R;
  const plotH = height - PAD_T - PAD_B;
  const stepX = plotW / Math.max(1, points.length - 1);

  const coords = points.map((p, i) => {
    const x = PAD_L + i * stepX;
    const y = PAD_T + ((max - p.accuracy) / span) * plotH;
    return { x, y, point: p };
  });

  const linePoints = coords.map((c) => `${c.x.toFixed(1)},${c.y.toFixed(1)}`).join(" ");
  const baselineY = (PAD_T + plotH).toFixed(1);
  const areaPoints = `${coords[0].x.toFixed(1)},${baselineY} ${linePoints} ${coords[coords.length - 1].x.toFixed(1)},${baselineY}`;

  const activePoint = active !== null ? points[active] : null;
  const readout = activePoint
    ? `${formatDate(activePoint.date) ?? activePoint.date} · ${formatAccuracy(activePoint.accuracy)}`
    : `Últimas ${points.length} analisadas`;

  return (
    <div className="card chart">
      <div className="chart__head">
        <h2 className="card__title">Evolução da precisão</h2>
        <span className="chart__readout num">{readout}</span>
      </div>
      <div ref={plot} className="chart__plot">
        <svg
          className="chart__svg"
          viewBox={`0 0 ${width} ${height}`}
          role="group"
          aria-label="Evolução da precisão ao longo das últimas partidas analisadas"
        >
          {ticks.map((tick) => {
            const y = PAD_T + ((max - tick) / span) * plotH;
            return (
              <g key={tick}>
                <line className="chart__grid" x1={PAD_L} y1={y} x2={width - PAD_R} y2={y} />
                <text className="chart__axis num" x={PAD_L - 6} y={y + 4} textAnchor="end">
                  {tick}%
                </text>
              </g>
            );
          })}
          <polygon className="chart__area" points={areaPoints} />
          <polyline className="chart__line" points={linePoints} />
          {coords.map(({ x, y, point }, i) => {
            const dateLabel = formatDate(point.date) ?? point.date;
            const accLabel = formatAccuracy(point.accuracy);
            return (
              <circle
                key={point.game_id}
                className={`chart__dot${active === i ? " is-active" : ""}`}
                cx={x}
                cy={y}
                r={active === i ? 5 : 3.5}
                tabIndex={0}
                role="button"
                aria-label={`${dateLabel}: Precisão ${accLabel}`}
                onMouseEnter={() => setActive(i)}
                onMouseLeave={() => setActive(null)}
                onFocus={() => setActive(i)}
                onBlur={() => setActive(null)}
                onClick={() => onOpen(point.game_id)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    onOpen(point.game_id);
                  }
                }}
              />
            );
          })}
        </svg>
      </div>
    </div>
  );
}
