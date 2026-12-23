import { useRef, useState } from "react";
import {
  allowAnalyses,
  isAnalysisRunning,
  openReleasesPage,
  stopAnalyses,
  type AvailableUpdate,
} from "../api/tauri";
import { errorMessage } from "../lib/format";

type Phase =
  | { kind: "idle" }
  | { kind: "preparing" }
  | { kind: "confirming" }
  | { kind: "downloading"; percent: number | null }
  | { kind: "installing" }
  | { kind: "installed" }
  | { kind: "error"; message: string };

interface UpdateBannerProps {
  update: AvailableUpdate;
  /** Avisa quando um download ou instalação começa e termina. */
  onBusyChange?: (busy: boolean) => void;
}

export function UpdateBanner({ update, onBusyChange }: UpdateBannerProps) {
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
    const reusedPackage = downloaded.current;
    onBusyChange?.(true);
    setPhase({ kind: "preparing" });
    try {
      if (!confirmed && (await isAnalysisRunning())) {
        setPhase({ kind: "confirming" });
        return;
      }
      if (!downloaded.current) {
        setPhase({ kind: "downloading", percent: null });
        await download((percent) =>
          // Um evento atrasado não pode trocar a tela seguinte ao download.
          setPhase((current) =>
            current.kind === "downloading" ? { kind: "downloading", percent } : current,
          ),
        );
        downloaded.current = true;
        // Uma análise pode ter começado durante o download.
        if (!confirmed && (await isAnalysisRunning())) {
          setPhase({ kind: "confirming" });
          return;
        }
      }
      setPhase({ kind: "installing" });
      try {
        await stopAnalyses();
        // Se um pacote já reaproveitado falhar, a próxima tentativa baixa outro.
        downloaded.current = !reusedPackage;
        // No Windows o processo encerra dentro de install(): nada depois daqui é garantido.
        await install();
      } finally {
        await allowAnalyses();
      }
      setPhase({ kind: "installed" });
    } catch (err) {
      setPhase({
        kind: "error",
        message: `Não foi possível atualizar o aplicativo: ${errorMessage(err)}`,
      });
    } finally {
      onBusyChange?.(false);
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
              className="btn btn--primary"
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
              Há análises em andamento. Atualizar agora vai interrompê-las; o que já foi analisado
              será salvo, e o resto continua pendente.
            </span>
            <div className="form-actions">
              <button
                type="button"
                className="btn btn--primary"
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
      case "installed":
        return (
          <span>
            A atualização v{version} foi instalada. Feche e abra o aplicativo para usá-la.
          </span>
        );
      case "error":
        return (
          <>
            <span role="alert">{phase.message}</span>
            <div className="form-actions">
              <button
                type="button"
                className="btn btn--primary"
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
        className={`banner banner--action ${phase.kind === "error" ? "banner--error" : "banner--info"}`}
      >
        {renderContent()}
      </div>
      {releasesError && (
        <div role="alert" className="banner banner--error">
          {releasesError}
        </div>
      )}
    </section>
  );
}
