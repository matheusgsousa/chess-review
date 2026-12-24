import type { useAnalysis } from "../../lib/analysis";

/** Convite para refazer uma análise antiga. Ela continua valendo até a nova terminar. */
export function ReanalyseBox({ analysis }: { analysis: ReturnType<typeof useAnalysis> }) {
  const { run, reanalyse } = analysis;
  return (
    <div className="review-reanalyse">
      <div>
        <p className="review-reanalyse__note">Análise sem 2ª linha (Grandes lances).</p>
        {run?.status === "cancelled" && (
          <p role="status" className="review-reanalyse__note">
            Reanálise cancelada. A análise anterior continua salva.
          </p>
        )}
        {run?.status === "failed" && (
          <p role="alert" className="review-panel__error">
            {run.message}
            <span className="review-reanalyse__kept"> A análise anterior continua salva.</span>
          </p>
        )}
      </div>
      <button type="button" className="btn btn--small" onClick={reanalyse}>
        Reanalisar
      </button>
    </div>
  );
}
