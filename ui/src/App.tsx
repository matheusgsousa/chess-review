import { useCallback, useEffect, useState } from "react";
import { checkForAppUpdate, type AvailableUpdate } from "./api/tauri";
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

  // A primeira versão encontrada vale para a sessão: trocar o objeto no meio de
  // um download perderia o pacote que está sendo baixado.
  const handleUpdateFound = useCallback((found: AvailableUpdate) => {
    setUpdate((current) => current ?? found);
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

      {update && <UpdateBanner update={update} />}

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
