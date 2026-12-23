import { useState } from "react";
import type { useAnalysis } from "../../lib/analysis";
import { errorMessage } from "../../lib/format";

/** Ocupa o lugar do gráfico enquanto a partida não está analisada. */
export function AnalysisBox({ analysis }: { analysis: ReturnType<typeof useAnalysis> }) {
  const { run, start, cancel } = analysis;
  const [cancelError, setCancelError] = useState<string | null>(null);

  async function handleCancel() {
    setCancelError(null);
    try {
      await cancel();
    } catch (err) {
      setCancelError(`Erro ao cancelar análise: ${errorMessage(err)}`);
    }
  }

  function handleStart() {
    setCancelError(null);
    start();
  }

  if (run?.status === "running") {
    const { progress } = run;
    return (
      <div className="analysis-box">
        <div className="analysis-box__row">
          <span role="status">
            Analisando com Stockfish...{" "}
            <span className="num">
              {progress ? `${progress.done} / ${progress.total}` : "iniciando"}
            </span>
          </span>
          <button type="button" className="btn btn--small" onClick={() => void handleCancel()}>
            Cancelar análise
          </button>
        </div>
        <div className="analysis-box__track" aria-hidden="true">
          <div
            className="analysis-box__fill"
            style={{ width: progress ? `${(progress.done / progress.total) * 100}%` : 0 }}
          />
        </div>
        {cancelError && <p role="alert">{cancelError}</p>}
      </div>
    );
  }

  return (
    <div className="analysis-box">
      <button type="button" className="btn btn--primary" onClick={handleStart}>
        Analisar partida
      </button>
      {run?.status === "failed" && <p role="alert">{run.message}</p>}
    </div>
  );
}
