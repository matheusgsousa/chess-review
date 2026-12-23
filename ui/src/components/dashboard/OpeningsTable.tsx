import type { OpeningStat } from "../../api/tauri";
import { formatAccuracy, formatPercent } from "../../lib/format";

interface Props {
  openings: OpeningStat[];
  onOpenGames: () => void;
}

export function OpeningsTable({ openings, onOpenGames }: Props) {
  return (
    <div className="card card--table">
      <div className="card--table-head">
        <h2 className="card__title">Principais aberturas</h2>
        <button type="button" className="btn btn--small" onClick={onOpenGames}>
          Ver partidas
        </button>
      </div>
      {openings.length === 0 ? (
        <div className="empty-inline">Sem aberturas identificadas no período.</div>
      ) : (
        <table className="data-table">
          <thead>
            <tr>
              <th>Abertura</th>
              <th>ECO</th>
              <th>Partidas</th>
              <th>Winrate</th>
              <th>Precisão</th>
            </tr>
          </thead>
          <tbody>
            {openings.map((o) => (
              <tr key={`${o.eco}-${o.name}`}>
                <td>{o.name}</td>
                <td className="muted num">{o.eco}</td>
                <td className="num">{o.games}</td>
                <td>
                  <div className="winrate">
                    <div className="winrate__track">
                      <div
                        className="winrate__fill"
                        style={
                          o.winrate === null
                            ? { width: "0%" }
                            : {
                                width: `${o.winrate}%`,
                                background:
                                  o.winrate >= 50 ? "var(--result-win)" : "var(--move-mistake)",
                              }
                        }
                      />
                    </div>
                    <span className="winrate__label num">{formatPercent(o.winrate)}</span>
                  </div>
                </td>
                <td className="num">{formatAccuracy(o.avg_accuracy)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
