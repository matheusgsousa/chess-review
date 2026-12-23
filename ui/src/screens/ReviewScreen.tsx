import { useState } from "react";
import type { Color } from "../api/tauri";
import { EvalChart } from "../components/EvalChart";
import { Board } from "../components/review/Board";
import { EvalBar } from "../components/review/EvalBar";
import { PlayerBar } from "../components/review/PlayerBar";
import { clocksAt, sideToMove } from "../lib/chess";
import { errorMessage, formatAccuracy, initialClockMs } from "../lib/format";
import { MOVE_CLASS } from "../lib/moveClass";
import { useReview } from "../lib/useReview";

interface ReviewScreenProps {
  gameId: number;
  onBack: () => void;
}

export function ReviewScreen({ gameId, onBack }: ReviewScreenProps) {
  const review = useReview(gameId);
  const [cancelError, setCancelError] = useState<string | null>(null);
  const { data, position, ply, flipped } = review;
  const { run, start, cancel } = review.analysis;

  if (!data) {
    return (
      <div className="empty-state">
        {review.error ? (
          <>
            <p role="alert">{review.error}</p>
            <button type="button" className="btn" onClick={onBack}>
              Ver partidas
            </button>
          </>
        ) : (
          <p>Carregando revisão...</p>
        )}
      </div>
    );
  }

  async function handleCancel() {
    try {
      await cancel();
    } catch (err) {
      setCancelError(`Erro ao cancelar análise: ${errorMessage(err)}`);
    }
  }

  const evaluation = position.ply ? position.ply.eval_after : data.initial_eval;
  const clocks = clocksAt(data.plies, ply, initialClockMs(data.time_control));
  // Depois do último lance a partida acabou: ninguém está na vez.
  const turn = ply < review.total ? sideToMove(position.fen) : null;
  const shownError =
    cancelError ?? review.error ?? (run?.status === "failed" ? run.message : null);

  const playerBar = (color: Color) => {
    const white = color === "White";
    return (
      <PlayerBar
        color={color}
        name={white ? data.white : data.black}
        rating={white ? data.white_elo : data.black_elo}
        isUser={data.user_color === color}
        captured={position.captured[color]}
        advantage={white ? position.advantage : -position.advantage}
        clockMs={clocks[color]}
        isTurn={turn === color}
      />
    );
  };

  return (
    <div className="review">
      <div className="review-stage">
        {playerBar(flipped ? "White" : "Black")}
        <div className="review-stage__board-row">
          <EvalBar value={evaluation} flipped={flipped} />
          <Board fen={position.fen} ply={position.ply} flipped={flipped} />
        </div>
        {playerBar(flipped ? "Black" : "White")}
      </div>
      <aside className="review-panel" aria-label="Painel de análise">
        <div className="toolbar-actions">
          <button type="button" className="btn" onClick={review.flip}>
            Inverter tabuleiro
          </button>
          {review.total > 0 && !data.analysed && run?.status !== "running" && (
            <button
              type="button"
              className="btn btn--primary"
              onClick={() => {
                setCancelError(null);
                start();
              }}
            >
              Analisar partida
            </button>
          )}
          {run?.status === "running" && (
            <button type="button" className="btn" onClick={() => void handleCancel()}>
              Cancelar análise
            </button>
          )}
        </div>
        {shownError && (
          <div role="alert" className="banner banner--error">
            {shownError}
          </div>
        )}
        {run?.status === "running" && (
          <div className="banner" role="status">
            Analisando com Stockfish...{" "}
            {run.progress ? `${run.progress.done} / ${run.progress.total}` : "iniciando"}
          </div>
        )}
        {data.analysed && (
          <div className="accuracy-card">
            <strong>{formatAccuracy(data.accuracy_white)}</strong>
            <strong>{formatAccuracy(data.accuracy_black)}</strong>
          </div>
        )}
        <EvalChart plies={data.plies} selectedIndex={ply - 1} onSelectPly={(i) => review.goTo(i + 1)} />
        <ul className="move-list">
          {data.plies.map((move, index) => (
            <li key={move.number}>
              <button type="button" className="move-item" onClick={() => review.goTo(index + 1)}>
                <span>{move.san}</span>
                {move.review && <span>{MOVE_CLASS[move.review.class].label}</span>}
              </button>
            </li>
          ))}
        </ul>
      </aside>
    </div>
  );
}
