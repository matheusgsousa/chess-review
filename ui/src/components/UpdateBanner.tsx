import { useRef, useState } from "react";
import {
  isAnalysisRunning,
  openReleasesPage,
  stopAnalyses,
  type AvailableUpdate,
} from "../api/tauri";
import { errorMessage } from "../utils/format";

type Phase =
  | { kind: "idle" }
  | { kind: "preparing" }
  | { kind: "confirming" }
  | { kind: "downloading"; percent: number | null }
  | { kind: "installing" }
  | { kind: "error"; message: string };

interface UpdateBannerProps {
  update: AvailableUpdate;
}

export function UpdateBanner({ update }: UpdateBannerProps) {
  const [phase, setPhase] = useState<Phase>({ kind: "idle" });
  const [releasesError, setReleasesError] = useState<string | null>(null);
  /** O pacote baixado continua pronto enquanto o app estiver aberto. */
  const downloaded = useRef(false);
  const { version, download, install } = update;

  async function handleOpenReleases() {
    setReleasesError(null);
    try {
      await openReleasesPage();
    } catch (err) {
      setReleasesError(`Não foi possível abrir a página de Releases: ${errorMessage(err)}`);
    }
  }

  /** `confirmed`: o usuário já aceitou interromper a análise em andamento. */
  async function handleUpdate(confirmed: boolean) {
    if (!download || !install) return;
    setPhase({ kind: "preparing" });
    try {
      if (!confirmed && (await isAnalysisRunning())) {
        setPhase({ kind: "confirming" });
        return;
      }
      if (!downloaded.current) {
        setPhase({ kind: "downloading", percent: null });
        await download((percent) => setPhase({ kind: "downloading", percent }));
        downloaded.current = true;
        // Uma análise pode ter começado durante o download.
        if (!confirmed && (await isAnalysisRunning())) {
          setPhase({ kind: "confirming" });
          return;
        }
      }
      setPhase({ kind: "installing" });
      await stopAnalyses();
      // No Windows o processo encerra dentro de install(): nada depois daqui é garantido.
      await install();
    } catch (err) {
      setPhase({
        kind: "error",
        message: `Não foi possível atualizar o aplicativo: ${errorMessage(err)}`,
      });
    }
  }

  const openReleasesButton = (
    <button type="button" className="btn" onClick={() => void handleOpenReleases()}>
      Abrir Releases
    </button>
  );

  function renderContent() {
    if (!download || !install) {
      return (
        <>
          <span>Nova versão v{version} disponível</span>
          {openReleasesButton}
        </>
      );
    }
    switch (phase.kind) {
      case "idle":
      case "preparing":
        return (
          <>
            <span>Atualização disponível: v{version}</span>
            <button
              type="button"
              className="btn btn-primary"
              disabled={phase.kind === "preparing"}
              onClick={() => void handleUpdate(false)}
            >
              Atualizar agora
            </button>
          </>
        );
      case "confirming":
        return (
          <>
            <span>
              Há uma análise em andamento. Atualizar agora vai interrompê-la; o que já foi
              analisado será salvo.
            </span>
            <div className="form-actions">
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => void handleUpdate(true)}
              >
                Interromper e atualizar
              </button>
              <button type="button" className="btn" onClick={() => setPhase({ kind: "idle" })}>
                Depois
              </button>
            </div>
          </>
        );
      case "downloading":
        return (
          <span>
            {phase.percent === null
              ? "Baixando atualização..."
              : `Baixando atualização... ${phase.percent}%`}
          </span>
        );
      case "installing":
        return <span>O aplicativo será fechado para instalar a atualização.</span>;
      case "error":
        return (
          <>
            <span role="alert">{phase.message}</span>
            <div className="form-actions">
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => void handleUpdate(false)}
              >
                Tentar novamente
              </button>
              {openReleasesButton}
            </div>
          </>
        );
    }
  }

  return (
    <section className="update-banner" aria-label="Atualização do aplicativo">
      <div
        className={`banner banner-action ${phase.kind === "error" ? "banner-error" : "banner-info"}`}
      >
        {renderContent()}
      </div>
      {releasesError && (
        <div role="alert" className="banner banner-error">
          {releasesError}
        </div>
      )}
    </section>
  );
}
