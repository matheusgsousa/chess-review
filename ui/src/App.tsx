import { useCallback, useEffect, useRef, useState } from "react";
import { allowAnalyses, checkForAppUpdate, type AvailableUpdate } from "./api/tauri";
import { UpdateBanner } from "./components/UpdateBanner";
import { GameListScreen } from "./screens/GameListScreen";
import { ReviewScreen } from "./screens/ReviewScreen";
import { SettingsScreen } from "./screens/SettingsScreen";

type View =
  | { kind: "list" }
  | { kind: "review"; gameId: number }
  | { kind: "settings" };

export function App() {
  const [view, setView] = useState<View>({ kind: "list" });
  const [update, setUpdate] = useState<AvailableUpdate | null>(null);

  const updating = useRef(false);

  // Anuncia a última versão encontrada, menos no meio de um download ou instalação.
  // A mesma versão mantém o objeto atual, que pode já ter o pacote baixado.
  const handleUpdateFound = useCallback((found: AvailableUpdate) => {
    if (updating.current) return;
    setUpdate((current) => (current?.version === found.version ? current : found));
  }, []);

  const handleUpdatingChange = useCallback((busy: boolean) => {
    updating.current = busy;
  }, []);

  // Recarregar a tela durante uma atualização perde o fluxo que liberaria as
  // análises. Ao montar não há instalação conduzida por esta tela, então libera.
  useEffect(() => {
    async function releaseAnalyses() {
      try {
        await allowAnalyses();
      } catch {
        // Sem efeito para quem não estava atualizando.
      }
    }
    void releaseAnalyses();
  }, []);

  useEffect(() => {
    async function checkSilently() {
      try {
        const { update: found } = await checkForAppUpdate();
        if (found) handleUpdateFound(found);
      } catch {
        // Ao abrir, falhas são silenciosas; Configurações tem a verificação manual.
      }
    }
    void checkSilently();
  }, [handleUpdateFound]);

  return (
    <div className="app-shell">
      <header className="app-header">
        <h1 className="app-title">Chess Review</h1>
        <nav className="app-nav" aria-label="Navegação principal">
          <button
            type="button"
            className={`btn ${view.kind === "list" ? "btn-primary" : ""}`}
            onClick={() => setView({ kind: "list" })}
          >
            Partidas
          </button>
          <button
            type="button"
            className={`btn ${view.kind === "settings" ? "btn-primary" : ""}`}
            onClick={() => setView({ kind: "settings" })}
          >
            Configurações
          </button>
        </nav>
      </header>

      {update && (
        <UpdateBanner
          key={update.version}
          update={update}
          onBusyChange={handleUpdatingChange}
        />
      )}

      <main className="app-main">
        {view.kind === "list" && (
          <GameListScreen
            onSelectGame={(gameId) => setView({ kind: "review", gameId })}
            onOpenSettings={() => setView({ kind: "settings" })}
          />
        )}
        {view.kind === "review" && (
          <ReviewScreen
            gameId={view.gameId}
            onBack={() => setView({ kind: "list" })}
          />
        )}
        {view.kind === "settings" && <SettingsScreen onUpdateFound={handleUpdateFound} />}
      </main>
    </div>
  );
}
