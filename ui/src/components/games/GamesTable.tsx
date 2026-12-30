import type { GameRow, UserResult } from "../../api/tauri";
import { useAnalysis } from "../../lib/analysis";
import { formatDate, formatTimeControl } from "../../lib/format";
import { pliesToMoves } from "../../lib/games";

interface Props {
  games: GameRow[];
  onReview: (id: number) => void;
  onClearFilters: () => void;
  emptyMessage?: string;
  onShowAllDates?: () => void;
  showClearFilters?: boolean;
}

const RESULT_BADGE: Record<UserResult, { short: string; label: string; cls: string }> = {
  win: { short: "V", label: "Vitória", cls: "result-badge--win" },
  loss: { short: "D", label: "Derrota", cls: "result-badge--loss" },
  draw: { short: "E", label: "Empate", cls: "result-badge--draw" },
};

function formatAccuracy(value: number): string {
  return `${value.toFixed(1).replace(".", ",")}%`;
}

export function GamesTable({
  games,
  onReview,
  onClearFilters,
  emptyMessage = "Nenhuma partida com esses filtros.",
  onShowAllDates,
  showClearFilters = true,
}: Props) {
  if (!games.length) {
    return (
      <div className="empty-inline empty-inline--actions">
        <span>{emptyMessage}</span>
        {onShowAllDates && (
          <button type="button" className="btn" onClick={onShowAllDates}>
            Ver todas as datas
          </button>
        )}
        {showClearFilters && (
          <button type="button" className="btn" onClick={onClearFilters}>
            Limpar filtros
          </button>
        )}
      </div>
    );
  }

  return (
    <table className="data-table data-table--games">
      <thead>
        <tr>
          <th scope="col">Resultado</th>
          <th scope="col">Jogadores</th>
          <th scope="col">Precisão</th>
          <th scope="col">Abertura</th>
          <th scope="col">Ritmo</th>
          <th scope="col">Data</th>
          <th scope="col" style={{ textAlign: "right" }}>
            Status
          </th>
        </tr>
      </thead>
      <tbody>
        {games.map((g) => (
          <GameTableRow
            key={g.id}
            game={g}
            onReview={onReview}
          />
        ))}
      </tbody>
    </table>
  );
}

interface RowProps {
  game: GameRow;
  onReview: (id: number) => void;
}

function GameTableRow({ game: g, onReview }: RowProps) {
  const { run, start, cancel } = useAnalysis(g.id);

  const badge = g.user_result ? RESULT_BADGE[g.user_result] : null;
  const userWhite = g.user_color === "White";
  const userBlack = g.user_color === "Black";
  const a = g.analysis;

  return (
    <tr>
      <td>
        {badge ? (
          <span
            className={`result-badge ${badge.cls}`}
            role="img"
            aria-label={`${badge.label}, ${g.result}`}
          >
            {badge.short}
          </span>
        ) : (
          <span
            className="result-badge result-badge--neutral"
            role="img"
            aria-label={g.result}
          >
            {g.result}
          </span>
        )}
      </td>
      <td>
        <div className="players">
          <button
            type="button"
            className={`players__link ${userWhite ? "is-user" : ""}`}
            onClick={() => onReview(g.id)}
          >
            <span className="swatch swatch--white" aria-hidden="true" />
            <span className="players__name" title={g.white}>
              {g.white}
            </span>
            <span className="rating num">{g.white_elo ?? "—"}</span>
          </button>
          <button
            type="button"
            className={`players__link ${userBlack ? "is-user" : ""}`}
            onClick={() => onReview(g.id)}
          >
            <span className="swatch swatch--black" aria-hidden="true" />
            <span className="players__name" title={g.black}>
              {g.black}
            </span>
            <span className="rating num">{g.black_elo ?? "—"}</span>
          </button>
        </div>
      </td>
      <td>
        {a.status === "complete" ? (
          <div className="players num">
            <div className={userWhite ? "is-user" : ""}>
              <span className="swatch swatch--white" aria-hidden="true" />
              {formatAccuracy(a.accuracy_white)}
            </div>
            <div className={userBlack ? "is-user" : ""}>
              <span className="swatch swatch--black" aria-hidden="true" />
              {formatAccuracy(a.accuracy_black)}
            </div>
          </div>
        ) : (
          <span className="subtle">—</span>
        )}
      </td>
      <td>
        <div className="two-line">
          <span>{g.opening ? g.opening.name : "Abertura desconhecida"}</span>
          {g.opening && <span className="subtle">{g.opening.eco}</span>}
        </div>
      </td>
      <td>
        <div className="two-line">
          <span>{formatTimeControl(g.time_control)}</span>
          <span className="subtle">
            {g.ply_count === null
              ? "—"
              : g.ply_count === 0
                ? "Sem lances"
                : `${pliesToMoves(g.ply_count)} lances`}
          </span>
        </div>
      </td>
      <td className="muted num">{formatDate(g.date)}</td>
      <td style={{ textAlign: "right" }}>
        <RowStatus
          game={g}
          run={run}
          onReview={() => onReview(g.id)}
          onAnalyze={start}
          onCancel={cancel}
        />
      </td>
    </tr>
  );
}

function RowStatus({
  game: g,
  run,
  onReview,
  onAnalyze,
  onCancel,
}: {
  game: GameRow;
  run: ReturnType<typeof useAnalysis>["run"];
  onReview: () => void;
  onAnalyze: () => void;
  onCancel: () => Promise<void>;
}) {
  if (run?.status === "queued") {
    return (
      <div className="row-status-active">
        <span className="status-chip status-chip--queued">Na fila</span>
        <button
          type="button"
          className="btn btn--small"
          aria-label={`Cancelar análise de ${g.white} vs ${g.black}`}
          onClick={() => void onCancel()}
        >
          Cancelar
        </button>
      </div>
    );
  }
  if (run?.status === "running") {
    return (
      <div className="row-status-active">
        <span className="status-chip status-chip--running">
          {run.progress ? `Analisando ${run.progress.done}/${run.progress.total}` : "Analisando..."}
        </span>
        <button
          type="button"
          className="btn btn--small"
          aria-label={`Cancelar análise de ${g.white} vs ${g.black}`}
          onClick={() => void onCancel()}
        >
          Cancelar
        </button>
      </div>
    );
  }
  const a = g.analysis;
  if (a.status === "complete") {
    return (
      <div className="row-status-partial">
        <span className="subtle">Analisada</span>
        <button type="button" className="btn btn--small" onClick={onReview}>
          Revisar ›
        </button>
      </div>
    );
  }
  if (a.status === "unsupported") {
    return <span className="subtle">Não suportada</span>;
  }
  if (g.ply_count === 0) {
    return <span className="subtle">Sem lances</span>;
  }
  if (a.status === "partial") {
    return (
      <div className="row-status-partial">
        <span className="subtle num">{`Parcial, ${a.done} de ${a.total}`}</span>
        <button type="button" className="btn btn--small btn--outline-accent" onClick={onAnalyze}>
          Continuar
        </button>
      </div>
    );
  }
  return (
    <div className="row-status-partial">
      <span className="subtle">Não analisada</span>
      <button type="button" className="btn btn--small btn--outline-accent" onClick={onAnalyze}>
        Analisar
      </button>
    </div>
  );
}
