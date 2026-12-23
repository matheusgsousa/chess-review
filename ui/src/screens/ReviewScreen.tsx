import { useCallback, useEffect, useRef, useState } from "react";
import {
  getReview,
  getSettings,
  type MoveClass,
  type ReviewPayload,
} from "../api/tauri";
import { ChessBoard } from "../components/ChessBoard";
import { EvalBar } from "../components/EvalBar";
import { EvalChart } from "../components/EvalChart";
import { useAnalysis } from "../lib/analysis";
import {
  errorMessage,
  formatClock,
  MOVE_CLASS_ICON,
  MOVE_CLASS_LABEL,
} from "../lib/format";

const INITIAL_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const ARROW_CLASSES: ReadonlySet<MoveClass> = new Set([
  "Inaccuracy",
  "Mistake",
  "Blunder",
]);

interface ReviewScreenProps {
  gameId: number;
  onBack: () => void;
}

export function ReviewScreen({ gameId, onBack }: ReviewScreenProps) {
  const [review, setReview] = useState<ReviewPayload | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // -1 = posição inicial (antes do lance 1); 0..plies.length - 1 = após o lance i
  const [plyIndex, setPlyIndex] = useState(-1);
  const [orientation, setOrientation] = useState<"white" | "black">("white");

  const { run, start, cancel } = useAnalysis(gameId);
  const analysing = run?.status === "running";
  const progress = run?.status === "running" ? run.progress : null;
  const shownError = error ?? (run?.status === "failed" ? run.message : null);

  useEffect(() => {
    let active = true;
    async function load() {
      setLoading(true);
      setError(null);
      try {
        const [data, settings] = await Promise.all([
          getReview(gameId),
          getSettings(),
        ]);
        if (!active) return;
        setReview(data);
        setPlyIndex(-1);
        const userLower = settings.chesscom_user.trim().toLowerCase();
        if (userLower && data.black.toLowerCase() === userLower) {
          setOrientation("black");
        } else {
          setOrientation("white");
        }
      } catch (err) {
        if (active) setError(`Erro ao carregar partida: ${errorMessage(err)}`);
      } finally {
        if (active) setLoading(false);
      }
    }
    void load();
    return () => {
      active = false;
    };
  }, [gameId]);

  // A análise terminou com a tela aberta: busca o resultado e mantém o lance escolhido.
  const wasAnalysing = useRef(analysing);
  useEffect(() => {
    const finished = wasAnalysing.current && !run;
    wasAnalysing.current = analysing;
    if (!finished) return;
    let active = true;
    async function reload() {
      try {
        const data = await getReview(gameId);
        if (active) setReview(data);
      } catch (err) {
        if (active) setError(`Erro ao carregar partida: ${errorMessage(err)}`);
      }
    }
    void reload();
    return () => {
      active = false;
    };
  }, [gameId, analysing, run]);

  const maxIndex = review ? review.plies.length - 1 : -1;

  const goFirst = useCallback(() => setPlyIndex(-1), []);
  const goPrev = useCallback(
    () => setPlyIndex((i) => Math.max(-1, i - 1)),
    [],
  );
  const goNext = useCallback(
    () => setPlyIndex((i) => Math.min(maxIndex, i + 1)),
    [maxIndex],
  );
  const goLast = useCallback(() => setPlyIndex(maxIndex), [maxIndex]);

  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      if (
        e.target instanceof HTMLInputElement ||
        e.target instanceof HTMLTextAreaElement
      ) {
        return;
      }
      if (e.key === "ArrowLeft") {
        e.preventDefault();
        goPrev();
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        goNext();
      } else if (e.key === "Home") {
        e.preventDefault();
        goFirst();
      } else if (e.key === "End") {
        e.preventDefault();
        goLast();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [goFirst, goLast, goNext, goPrev]);

  function handleAnalyse() {
    setError(null);
    start();
  }

  async function handleCancel() {
    try {
      await cancel();
    } catch (err) {
      setError(`Erro ao cancelar análise: ${errorMessage(err)}`);
    }
  }

  if (loading) {
    return <p className="muted">Carregando revisão...</p>;
  }

  if (!review) {
    return (
      <section className="screen">
        <button type="button" className="btn" onClick={onBack}>
          ← Voltar
        </button>
        {error && (
          <div role="alert" className="banner banner--error">
            {error}
          </div>
        )}
      </section>
    );
  }

  const currentPly = plyIndex >= 0 ? review.plies[plyIndex] : null;
  const currentFen = currentPly
    ? currentPly.fen_after
    : (review.plies[0]?.fen_before ?? INITIAL_FEN);
  const currentWhiteEp = currentPly?.review?.white_ep_after ?? 0.5;
  const bestMoveArrow =
    currentPly?.review && ARROW_CLASSES.has(currentPly.review.class)
      ? currentPly.review.best_uci
      : null;

  return (
    <section className="screen">
      <div className="toolbar">
        <div className="toolbar-actions">
          <button type="button" className="btn" onClick={onBack}>
            ← Voltar
          </button>
          <h2>
            {review.white} vs {review.black} ({review.result})
          </h2>
        </div>

        <div className="toolbar-actions">
          <button
            type="button"
            className="btn"
            onClick={() =>
              setOrientation((o) => (o === "white" ? "black" : "white"))
            }
          >
            Inverter tabuleiro
          </button>
          {!review.analysed && !analysing && (
            <button
              type="button"
              className="btn btn--primary"
              onClick={handleAnalyse}
            >
              Analisar partida
            </button>
          )}
          {analysing && (
            <button
              type="button"
              className="btn btn--danger"
              onClick={() => void handleCancel()}
            >
              Cancelar análise
            </button>
          )}
        </div>
      </div>

      {shownError && (
        <div role="alert" className="banner banner--error">
          {shownError}
        </div>
      )}

      {analysing && (
        <div className="banner banner--info" role="status">
          Analisando com Stockfish...{" "}
          {progress ? `${progress.done} / ${progress.total}` : "iniciando"}
        </div>
      )}

      <div className="review-layout">
        <div className="board-column">
          <div className="board-with-eval">
            <EvalBar whiteEp={currentWhiteEp} />
            <ChessBoard
              fen={currentFen}
              orientation={orientation}
              lastMoveUci={currentPly?.uci ?? null}
              bestMoveUci={bestMoveArrow}
            />
          </div>

          <div className="nav-controls">
            <button
              type="button"
              className="btn"
              onClick={goFirst}
              aria-label="Início"
            >
              ⏮
            </button>
            <button
              type="button"
              className="btn"
              onClick={goPrev}
              aria-label="Anterior"
            >
              ◀
            </button>
            <button
              type="button"
              className="btn"
              onClick={goNext}
              aria-label="Próximo"
            >
              ▶
            </button>
            <button
              type="button"
              className="btn"
              onClick={goLast}
              aria-label="Fim"
            >
              ⏭
            </button>
          </div>
        </div>

        <div className="sidebar-column">
          {review.analysed && (
            <div className="card accuracy-card">
              <div>
                <span className="muted">Brancas:</span>{" "}
                <strong>{review.accuracy_white?.toFixed(1)}%</strong>
              </div>
              <div>
                <span className="muted">Pretas:</span>{" "}
                <strong>{review.accuracy_black?.toFixed(1)}%</strong>
              </div>
            </div>
          )}

          <EvalChart
            plies={review.plies}
            selectedIndex={plyIndex}
            onSelectPly={setPlyIndex}
          />

          <ul className="move-list">
            {review.plies.map((ply, idx) => {
              const clock = formatClock(ply.clock_ms);
              const moveNum = Math.ceil(ply.number / 2);
              const prefix =
                ply.color === "White" ? `${moveNum}.` : `${moveNum}...`;
              const cls = ply.review?.class;
              return (
                <li key={ply.number}>
                  <button
                    type="button"
                    className={`move-item ${
                      idx === plyIndex ? "move-item-active" : ""
                    }`}
                    onClick={() => setPlyIndex(idx)}
                  >
                    <span className="move-san">
                      {prefix} {ply.san}
                    </span>
                    {clock && <span className="move-clock">{clock}</span>}
                    {cls && (
                      <span className={`move-class class-${cls.toLowerCase()}`}>
                        <span aria-hidden="true">{MOVE_CLASS_ICON[cls]}</span>{" "}
                        <span>{MOVE_CLASS_LABEL[cls]}</span>
                      </span>
                    )}
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
      </div>
    </section>
  );
}
