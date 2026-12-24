import type { Color } from "../api/tauri";
import { AnalysisBox } from "../components/review/AnalysisBox";
import { Board } from "../components/review/Board";
import { EvalBar } from "../components/review/EvalBar";
import { EvalChart } from "../components/review/EvalChart";
import { MoveCard } from "../components/review/MoveCard";
import { MoveTable } from "../components/review/MoveTable";
import { PlayerBar } from "../components/review/PlayerBar";
import { ReviewControls } from "../components/review/ReviewControls";
import { clocksAt, sideToMove } from "../lib/chess";
import { formatDate, formatTimeControl, initialClockMs } from "../lib/format";
import { useReview } from "../lib/useReview";

interface ReviewScreenProps {
  gameId: number;
  onBack: () => void;
}

export function ReviewScreen({ gameId, onBack }: ReviewScreenProps) {
  const review = useReview(gameId);
  const { data, position, ply, flipped } = review;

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

  const title = data.opening?.name ?? `${data.white} vs ${data.black}`;
  const evaluation = position.ply ? position.ply.eval_after : data.initial_eval;
  const clocks = clocksAt(data.plies, ply, initialClockMs(data.time_control));
  // Depois do último lance a partida acabou: ninguém está na vez.
  const turn = ply < review.total ? sideToMove(position.fen) : null;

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
          <Board
            fen={position.fen}
            ply={position.ply}
            flipped={flipped}
            gameEndResult={ply === review.total ? data.result : null}
          />
        </div>
        {playerBar(flipped ? "Black" : "White")}
      </div>
      <aside className="review-panel" aria-label="Painel de análise">
        <header className="review-panel__header">
          <div className="review-panel__eyebrow">Revisão da partida</div>
          <h1 className="review-panel__title" title={title}>
            {title}
          </h1>
          <div className="review-panel__meta">
            {[formatTimeControl(data.time_control), formatDate(data.date), data.result]
              .filter(Boolean)
              .join(" · ")}
          </div>
        </header>

        <MoveCard
          ply={position.ply}
          value={evaluation}
          accuracyWhite={data.accuracy_white}
          accuracyBlack={data.accuracy_black}
        />
        <MoveTable plies={data.plies} current={ply} onSelect={review.goTo} />

        <footer className="review-panel__footer">
          {review.error && (
            <p role="alert" className="review-panel__error">
              {review.error}
            </p>
          )}
          {review.total > 0 &&
            (data.analysed ? (
              <>
                <EvalChart
                  plies={data.plies}
                  initialEval={data.initial_eval}
                  current={ply}
                  onSelect={review.goTo}
                />
                {!data.has_multipv &&
                  (review.analysis.run?.status === "running" ||
                  review.analysis.run?.status === "queued" ||
                  review.resultPending ? (
                    <AnalysisBox analysis={review.analysis} resultPending={review.resultPending} />
                  ) : (
                    <div className="review-reanalyse">
                      <span className="review-reanalyse__note">
                        Análise sem 2ª linha (Grandes lances).
                      </span>
                      <button
                        type="button"
                        className="btn btn--small"
                        onClick={review.analysis.reanalyse}
                      >
                        Reanalisar
                      </button>
                    </div>
                  ))}
              </>
            ) : (
              <AnalysisBox analysis={review.analysis} resultPending={review.resultPending} />
            ))}
          <ReviewControls
            atStart={ply === 0}
            atEnd={ply === review.total}
            onFirst={review.first}
            onPrevious={review.previous}
            onNext={review.next}
            onLast={review.last}
            onFlip={review.flip}
            pgn={data.pgn}
          />
        </footer>
      </aside>
    </div>
  );
}
