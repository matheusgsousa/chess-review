import type { GameRow, QueueSnapshot } from "../../api/tauri";
import { analysisProgress, formatEstimatedDuration, remainingPositions } from "../../lib/games";

interface BatchBarProps {
  queue: QueueSnapshot | null;
  games: GameRow[];
  onCancelCurrent: (gameId: number) => void;
  onCancelAll: () => void;
}

export function BatchBar({ queue, games, onCancelCurrent, onCancelAll }: BatchBarProps) {
  if (!queue) return null;
  const { batch, running, queued, ms_per_position, stopped } = queue;
  if (!batch && !stopped) return null;

  const isFinished = batch ? batch.done + batch.failed.length >= batch.total : true;
  const isActive = Boolean(batch && !isFinished && !stopped);

  // Cada motivo aparece uma vez, e o da interrupção já está no título.
  const reasons = [...new Set(batch?.failed.map((f) => f.message))].filter(
    (message) => !stopped?.includes(message),
  );

  const runningGame = running ? games.find((g) => g.id === running.game_id) : undefined;
  const currentLabel = runningGame
    ? `${runningGame.white} vs ${runningGame.black}`
    : running
      ? `Partida #${running.game_id}`
      : null;

  // O motor só informa o total na primeira posição; até lá, vale o que a lista sabe.
  const progress =
    running && running.total > 0 ? running : runningGame ? analysisProgress(runningGame) : null;

  let remainingLabel: string | null = null;
  if (isActive && ms_per_position && ms_per_position > 0) {
    const queuedSet = new Set(queued);
    const queuedGames = games.filter((g) => queuedSet.has(g.id));
    const runningRemaining = progress ? Math.max(0, progress.total - progress.done) : 0;
    const totalRemaining = runningRemaining + remainingPositions(queuedGames);
    if (totalRemaining > 0) {
      remainingLabel = `Cerca de ${formatEstimatedDuration((totalRemaining * ms_per_position) / 1000)} restantes`;
    }
  }

  return (
    <div
      role={stopped ? "alert" : "status"}
      aria-label="Progresso da análise em lote"
      className={`batch-bar ${stopped ? "batch-bar--stopped" : ""}`}
    >
      <div className="batch-bar__info">
        {batch && isActive && (
          <div className="batch-bar__main">
            <strong className="num">
              {`${Math.min(batch.total, batch.done + batch.failed.length + (running ? 1 : 0))} de ${batch.total}`}
            </strong>
            {currentLabel && <span>{currentLabel}</span>}
            {progress && (
              <span className="num muted">{`${progress.done}/${progress.total} posições`}</span>
            )}
            {remainingLabel && <span className="muted">{remainingLabel}</span>}
          </div>
        )}
        {batch && isFinished && !stopped && (
          <div className="batch-bar__main">
            <strong>{`Lote concluído: ${batch.done} de ${batch.total} analisadas`}</strong>
          </div>
        )}
        {stopped && (
          <div className="batch-bar__main">
            <strong>{`Lote interrompido: ${stopped}`}</strong>
          </div>
        )}
        {batch && reasons.length > 0 && (
          <div className="batch-bar__failures">
            {`${batch.failed.length} ${batch.failed.length === 1 ? "falha" : "falhas"}: ${reasons.join("; ")}`}
          </div>
        )}
      </div>
      {isActive && (
        <div className="batch-bar__actions">
          {running && (
            <button
              type="button"
              className="btn btn--small"
              onClick={() => onCancelCurrent(running.game_id)}
            >
              Cancelar atual
            </button>
          )}
          <button type="button" className="btn btn--small" onClick={onCancelAll}>
            Cancelar tudo
          </button>
        </div>
      )}
    </div>
  );
}
