import { useCallback, useEffect, useRef, useState } from "react";
import {
  allowAnalyses,
  checkForAppUpdate,
  type AvailableUpdate,
  type DashboardRange,
} from "./api/tauri";
import { AppShell } from "./components/layout/AppShell";
import type { Page } from "./components/layout/Sidebar";
import { UpdateBanner } from "./components/UpdateBanner";
import { AnalysisProvider } from "./lib/analysis";
import { defaultGamesFilters, type GamesFilterState } from "./lib/games";
import { SyncProvider, useSync } from "./lib/sync";
import { DashboardScreen } from "./screens/DashboardScreen";
import { GameListScreen } from "./screens/GameListScreen";
import { ReviewScreen } from "./screens/ReviewScreen";
import { SettingsScreen } from "./screens/SettingsScreen";

export function App() {
  const [page, setPage] = useState<Page>("games");
  /** Última partida aberta nesta sessão, para a Revisão da barra lateral. */
  const [reviewedId, setReviewedId] = useState<number | null>(null);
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
    <SyncProvider>
      <AnalysisProvider>
        <AppContent
          page={page}
          setPage={setPage}
          reviewedId={reviewedId}
          setReviewedId={setReviewedId}
          update={update}
          handleUpdateFound={handleUpdateFound}
          handleUpdatingChange={handleUpdatingChange}
        />
      </AnalysisProvider>
    </SyncProvider>
  );
}

interface AppContentProps {
  page: Page;
  setPage: (p: Page) => void;
  reviewedId: number | null;
  setReviewedId: (id: number | null) => void;
  update: AvailableUpdate | null;
  handleUpdateFound: (found: AvailableUpdate) => void;
  handleUpdatingChange: (busy: boolean) => void;
}

function AppContent({
  page,
  setPage,
  reviewedId,
  setReviewedId,
  update,
  handleUpdateFound,
  handleUpdatingChange,
}: AppContentProps) {
  const sync = useSync();
  const [dashboardRange, setDashboardRange] = useState<DashboardRange>("30d");
  const [filters, setFilters] = useState<GamesFilterState>(defaultGamesFilters);
  const [visibleCount, setVisibleCount] = useState(100);
  const scrollTopRef = useRef(0);

  return (
    <AppShell
      page={page}
      onNavigate={setPage}
      notice={
        update && (
          <UpdateBanner
            key={update.version}
            update={update}
            onBusyChange={handleUpdatingChange}
          />
        )
      }
    >
      {page === "dashboard" && (
        <DashboardScreen
          range={dashboardRange}
          onRangeChange={setDashboardRange}
          onOpenGame={(id) => {
            setReviewedId(id);
            setPage("review");
          }}
          onOpenGames={() => setPage("games")}
          onOpenSettings={() => setPage("settings")}
        />
      )}
      {page === "games" && (
        <GameListScreen
          filters={filters}
          onFiltersChange={(next) => {
            setFilters(next);
            setVisibleCount(100);
          }}
          visibleCount={visibleCount}
          onShowMore={() => setVisibleCount((c) => c + 100)}
          initialScrollTop={scrollTopRef.current}
          onScrollTopChange={(top) => {
            scrollTopRef.current = top;
          }}
          onSelectGame={(gameId) => {
            setReviewedId(gameId);
            setPage("review");
          }}
          onOpenSettings={() => setPage("settings")}
        />
      )}
      {page === "review" &&
        (reviewedId === null ? (
          <div className="empty-state">
            <h1>Nenhuma partida selecionada</h1>
            <p>Escolha uma partida para revisar.</p>
            <button
              type="button"
              className="btn btn--primary"
              onClick={() => setPage("games")}
            >
              Ver partidas
            </button>
          </div>
        ) : (
          <ReviewScreen key={reviewedId} gameId={reviewedId} onBack={() => setPage("games")} />
        ))}
      {page === "settings" && (
        <SettingsScreen onUpdateFound={handleUpdateFound} onUserSaved={sync.onUserSaved} />
      )}
    </AppShell>
  );
}
