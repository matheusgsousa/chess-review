import type { MoveClass, MoveCounts } from "../../api/tauri";
import { MOVE_CLASS } from "../../lib/moveClass";
import { ClassBadge } from "../ui/ClassBadge";

interface Props {
  counts: MoveCounts;
  analyzedGames: number;
}

const ROWS: { key: keyof MoveCounts; kind: MoveClass; label: string }[] = [
  { key: "brilliant", kind: "Brilliant", label: "Brilhantes" },
  { key: "great", kind: "Great", label: "Grandes lances" },
  { key: "best", kind: "Best", label: "Melhor" },
  { key: "excellent", kind: "Excellent", label: "Excelente" },
  { key: "good", kind: "Good", label: "Bom" },
  { key: "book", kind: "Book", label: "Livro" },
  { key: "forced", kind: "Forced", label: "Forçados" },
  { key: "inaccuracy", kind: "Inaccuracy", label: "Imprecisões" },
  { key: "mistake", kind: "Mistake", label: "Erros" },
  { key: "miss", kind: "Miss", label: "Chances perdidas" },
  { key: "blunder", kind: "Blunder", label: "Capivaradas" },
];

export function MoveDistribution({ counts, analyzedGames }: Props) {
  const max = Math.max(1, ...ROWS.map((r) => counts[r.key]));

  return (
    <div className="card chart chart--narrow">
      <div className="chart__head">
        <h2 className="card__title">Distribuição de lances</h2>
      </div>
      {analyzedGames === 0 ? (
        <div className="empty-inline">Nenhuma partida analisada no período.</div>
      ) : (
        <div className="dist">
          {ROWS.map((row) => {
            const n = counts[row.key];
            const perGame = (n / analyzedGames).toLocaleString("pt-BR", {
              minimumFractionDigits: 2,
              maximumFractionDigits: 2,
            });
            const width = n === 0 ? "0%" : `${Math.max(1.5, (n / max) * 100)}%`;
            return (
              <div key={row.key} className="dist__row">
                <div className="dist__label">
                  <ClassBadge kind={row.kind} className="dist__badge" />
                  <span>{row.label}</span>
                  <span className="dist__numbers num">
                    <span className="dist__count">{n}</span>
                    <span className="dist__per">{perGame} por partida</span>
                  </span>
                </div>
                <div className="dist__track">
                  <div
                    className="dist__fill"
                    style={{ width, background: MOVE_CLASS[row.kind].color }}
                  />
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
