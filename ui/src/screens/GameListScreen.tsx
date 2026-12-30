import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ChangeEvent,
  type FormEvent,
} from "react";
import {
  cancelAnalysis,
  importPgn,
  importPgnFile,
  listGames,
  pickPgnFile,
  type GameRow,
} from "../api/tauri";
import { BatchBar } from "../components/games/BatchBar";
import { GamesFilters } from "../components/games/GamesFilters";
import { GamesTable } from "../components/games/GamesTable";
import { Icon } from "../components/ui/Icon";
import { useAnalysisContext } from "../lib/analysis";
import { errorMessage } from "../lib/format";
import {
  countGames,
  defaultGamesFilters,
  filterAvailability,
  filterGames,
  formatBatchEstimate,
  formatCounters,
  pendingBatchGames,
  type GamesFilterState,
} from "../lib/games";
import { periodBatchPhrase, periodEmptyPhrase } from "../lib/period";
import { formatSkippedNotice, useSync } from "../lib/sync";

const PAGE_SIZE = 100;

interface GameListScreenProps {
  onSelectGame: (gameId: number) => void;
  onOpenSettings: () => void;
  filters?: GamesFilterState;
  onFiltersChange?: (next: GamesFilterState) => void;
  visibleCount?: number;
  onShowMore?: () => void;
  initialScrollTop?: number;
  onScrollTopChange?: (top: number) => void;
}

export function GameListScreen({
  onSelectGame,
  onOpenSettings,
  filters: controlledFilters,
  onFiltersChange,
  visibleCount: controlledVisibleCount,
  onShowMore,
  initialScrollTop = 0,
  onScrollTopChange,
}: GameListScreenProps) {
  const sync = useSync();
  const analysis = useAnalysisContext();
  const [games, setGames] = useState<GameRow[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [localError, setLocalError] = useState<string | null>(null);
  const [localStatus, setLocalStatus] = useState<string | null>(null);
  const loadSeq = useRef(0);

  const [localFilters, setLocalFilters] = useState<GamesFilterState>(defaultGamesFilters);
  const [localVisibleCount, setLocalVisibleCount] = useState(PAGE_SIZE);
  const filters = controlledFilters ?? localFilters;
  const setFilters = (next: GamesFilterState) => {
    if (onFiltersChange) onFiltersChange(next);
    else {
      setLocalFilters(next);
      setLocalVisibleCount(PAGE_SIZE);
    }
  };
  const visibleCount = controlledVisibleCount ?? localVisibleCount;
  const handleShowMore = () => {
    if (onShowMore) onShowMore();
    else setLocalVisibleCount((c) => c + PAGE_SIZE);
  };

  const scrollRef = useRef<HTMLElement | null>(null);
  const restoredScroll = useRef(false);

  const [confirmFullSync, setConfirmFullSync] = useState(false);
  const [confirmBatch, setConfirmBatch] = useState(false);
  const [showImport, setShowImport] = useState(false);
  const [pgnText, setPgnText] = useState("");
  const [importing, setImporting] = useState(false);

  const loadGames = useCallback(async () => {
    const reqId = ++loadSeq.current;
    try {
      const list = await listGames();
      if (reqId !== loadSeq.current) return;
      setGames(list);
      setLoadError(null);
    } catch (err) {
      if (reqId !== loadSeq.current) return;
      setLoadError(`Erro ao carregar partidas locais: ${errorMessage(err)}`);
    } finally {
      if (reqId === loadSeq.current) {
        setLoading(false);
      }
    }
  }, []);

  useEffect(() => {
    void loadGames();
  }, [loadGames, sync.gamesRevision, analysis.analysesRevision]);

  useEffect(() => {
    if (!loading && !restoredScroll.current && scrollRef.current) {
      scrollRef.current.scrollTop = initialScrollTop;
      restoredScroll.current = true;
    }
  }, [loading, initialScrollTop]);

  const availability = useMemo(() => filterAvailability(games), [games]);
  const filtered = useMemo(() => filterGames(games, filters), [games, filters]);
  const hasGamesInAllDates = useMemo(
    () => filters.period !== "all" && filterGames(games, { ...filters, period: "all" }).length > 0,
    [games, filters],
  );
  const hasOtherFilters =
    filters.color !== "all" ||
    filters.result !== "all" ||
    filters.status !== "all" ||
    filters.query.trim() !== "";
  const visible = useMemo(() => filtered.slice(0, visibleCount), [filtered, visibleCount]);
  const counters = useMemo(() => countGames(games, filtered), [games, filtered]);
  const batchGames = useMemo(() => pendingBatchGames(filtered), [filtered]);
  const activeBatch = Boolean(
    analysis.queue?.batch &&
      analysis.queue.batch.done + analysis.queue.batch.failed.length < analysis.queue.batch.total &&
      !analysis.queue.stopped,
  );

  function formatImportStatus(newGames: number, totalGames: number, variants: number, unreadable: number) {
    const base = `${newGames} partida(s) importada(s) de ${totalGames}.`;
    const skipped = formatSkippedNotice(variants, unreadable);
    return skipped ? `${base} ${skipped}` : base;
  }

  async function handleImportSubmit(e: FormEvent) {
    e.preventDefault();
    setLocalError(null);
    setLocalStatus(null);
    sync.clearMessages();
    setImporting(true);
    try {
      const report = await importPgn(pgnText);
      setLocalStatus(
        formatImportStatus(
          report.new_games,
          report.total_games,
          report.skipped_variants,
          report.skipped_unreadable,
        ),
      );
      setPgnText("");
      setShowImport(false);
      await loadGames();
    } catch (err) {
      setLocalError(`Erro ao importar PGN: ${errorMessage(err)}`);
    } finally {
      setImporting(false);
    }
  }

  async function handleFileChange(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    const text = await file.text();
    setPgnText(text);
  }

  async function handlePickPgnFile() {
    setLocalError(null);
    setLocalStatus(null);
    sync.clearMessages();
    setImporting(true);
    try {
      const path = await pickPgnFile();
      if (!path) return;
      const report = await importPgnFile(path);
      setLocalStatus(
        formatImportStatus(
          report.new_games,
          report.total_games,
          report.skipped_variants,
          report.skipped_unreadable,
        ),
      );
      setPgnText("");
      setShowImport(false);
      await loadGames();
    } catch (err) {
      setLocalError(`Erro ao importar arquivo PGN: ${errorMessage(err)}`);
    } finally {
      setImporting(false);
    }
  }

  const localOrAnalysisError = localError ?? loadError ?? analysis.lastError;

  return (
    <section
      ref={scrollRef}
      className="page scroll"
      onScroll={(e) => onScrollTopChange?.(e.currentTarget.scrollTop)}
    >
      <header className="page__header">
        <div>
          <h1 className="page__title">Partidas</h1>
          {!loading && games.length > 0 && (
            <div className="page__subtitle">{formatCounters(counters)}</div>
          )}
        </div>
        <div className="page__actions">
          <button
            type="button"
            className="btn"
            onClick={() => {
              setLocalError(null);
              setLocalStatus(null);
              setConfirmFullSync(false);
              sync.start("recent");
            }}
            disabled={sync.syncing}
          >
            <Icon name="sync" size={16} />
            {sync.syncing ? "Sincronizando..." : "Sincronizar"}
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => setConfirmFullSync(true)}
            disabled={sync.syncing}
          >
            Buscar histórico completo
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => {
              setShowImport((v) => !v);
              setLocalError(null);
            }}
          >
            <Icon name="import" size={16} />
            Importar PGN
          </button>
          <button
            type="button"
            className="btn btn--primary"
            disabled={batchGames.length === 0 || activeBatch}
            onClick={() => {
              setLocalError(null);
              analysis.clearError();
              setConfirmBatch(true);
            }}
          >
            <Icon name="zap" size={16} strokeWidth={2.2} />
            Analisar pendentes em lote
            <span className="btn__count">{batchGames.length}</span>
          </button>
        </div>
      </header>

      {sync.syncing && (
        <div role="status" className="banner banner--info banner--action">
          <span>
            {sync.progress
              ? `Buscando ${sync.progress.month} · ${sync.progress.done} de ${sync.progress.total} meses · ${sync.progress.new_games} novas`
              : "Sincronizando com o chess.com..."}
          </span>
          <button type="button" className="btn" onClick={() => void sync.cancel()}>
            Cancelar
          </button>
        </div>
      )}

      {confirmFullSync && !sync.syncing && (
        <div role="region" aria-label="Confirmar busca de histórico completo" className="banner banner--info banner--action">
          <span>
            Buscar todo o histórico do chess.com pode levar alguns minutos. Deseja continuar?
          </span>
          <div className="form-actions">
            <button
              type="button"
              className="btn btn--primary"
              onClick={() => {
                setConfirmFullSync(false);
                setLocalError(null);
                setLocalStatus(null);
                sync.start("full");
              }}
            >
              Confirmar busca completa
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => setConfirmFullSync(false)}
            >
              Cancelar
            </button>
          </div>
        </div>
      )}

      {confirmBatch && !activeBatch && (
        <div role="region" aria-label="Confirmar análise em lote" className="banner banner--info banner--action">
          <span>
            {`Analisar ${batchGames.length} ${batchGames.length === 1 ? "partida" : "partidas"} ${periodBatchPhrase(filters.period)}? ${formatBatchEstimate(batchGames, analysis.queue?.ms_per_position ?? null)} Você pode cancelar quando quiser, e o que já foi analisado fica salvo.`}
          </span>
          <div className="form-actions">
            <button
              type="button"
              className="btn btn--primary"
              onClick={() => {
                setConfirmBatch(false);
                analysis.startBatch(batchGames.map((g) => g.id));
              }}
            >
              Confirmar análise em lote
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => setConfirmBatch(false)}
            >
              Cancelar
            </button>
          </div>
        </div>
      )}

      <BatchBar
        queue={analysis.queue}
        games={games}
        onCancelCurrent={(id) => void cancelAnalysis(id)}
        onCancelAll={() => void analysis.cancelAll()}
      />

      {localOrAnalysisError && (
        <div role="alert" className="banner banner--error">
          {localOrAnalysisError}
        </div>
      )}
      {sync.error && sync.error !== localOrAnalysisError && (
        <div role="alert" className="banner banner--error">
          {sync.error}
        </div>
      )}
      {localStatus && (
        <div role="status" className="banner banner--info">
          {localStatus}
        </div>
      )}
      {sync.status && sync.status !== localStatus && (
        <div role="status" className="banner banner--info">
          {sync.status}
        </div>
      )}

      {sync.needsUser && (
        <div className="banner banner--info banner--action">
          <span>
            Informe seu usuário do chess.com em Configurações para sincronizar
            suas partidas.
          </span>
          <button type="button" className="btn" onClick={onOpenSettings}>
            Abrir Configurações
          </button>
        </div>
      )}

      {showImport && (
        <form className="card card--stack" onSubmit={handleImportSubmit}>
          <label htmlFor="pgn-textarea">Cole o PGN ou escolha um arquivo .pgn</label>
          <div className="form-actions">
            <button
              type="button"
              className="btn"
              onClick={() => void handlePickPgnFile()}
              disabled={importing}
            >
              Escolher arquivo .pgn...
            </button>
            <input
              type="file"
              accept=".pgn,text/plain"
              onChange={(e) => void handleFileChange(e)}
            />
          </div>
          <textarea
            id="pgn-textarea"
            rows={6}
            value={pgnText}
            onChange={(e) => setPgnText(e.target.value)}
            placeholder="[Event &quot;Live Chess&quot;]..."
          />
          <div className="form-actions">
            <button type="submit" className="btn btn--primary" disabled={importing}>
              {importing ? "Importando..." : "Confirmar importação"}
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => setShowImport(false)}
            >
              Cancelar
            </button>
          </div>
        </form>
      )}

      {loading ? (
        <p className="empty-inline">Carregando partidas...</p>
      ) : games.length === 0 ? (
        <p className="card empty-inline">
          Nenhuma partida salva ainda. Clique em Sincronizar ou Importar PGN.
        </p>
      ) : (
        <>
          <GamesFilters
            value={filters}
            availability={availability}
            onChange={setFilters}
          />
          <div className="card card--table">
            <GamesTable
              games={visible}
              onReview={onSelectGame}
              onClearFilters={() => setFilters(defaultGamesFilters)}
              emptyMessage={
                filters.period !== "all" && hasGamesInAllDates
                  ? hasOtherFilters
                    ? `Nenhuma partida com esses filtros ${periodEmptyPhrase(filters.period)}.`
                    : `Nenhuma partida ${periodEmptyPhrase(filters.period)}.`
                  : "Nenhuma partida com esses filtros."
              }
              onShowAllDates={
                filters.period !== "all" && hasGamesInAllDates
                  ? () => setFilters({ ...filters, period: "all" })
                  : undefined
              }
              showClearFilters={!hasGamesInAllDates || hasOtherFilters}
            />
            {visible.length < filtered.length && (
              <div className="table-footer">
                <button type="button" className="btn" onClick={handleShowMore}>
                  Mostrar mais
                </button>
              </div>
            )}
          </div>
        </>
      )}
    </section>
  );
}
