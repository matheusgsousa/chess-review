import { useState } from "react";
import { GameListScreen } from "./screens/GameListScreen";
import { ReviewScreen } from "./screens/ReviewScreen";
import { SettingsScreen } from "./screens/SettingsScreen";

type View =
  | { kind: "list" }
  | { kind: "review"; gameId: number }
  | { kind: "settings" };

export function App() {
  const [view, setView] = useState<View>({ kind: "list" });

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
        {view.kind === "settings" && <SettingsScreen />}
      </main>
    </div>
  );
}
