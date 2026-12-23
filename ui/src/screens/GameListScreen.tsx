import { useCallback, useEffect, useState, type ChangeEvent, type FormEvent } from "react";
import {
  importPgn,
  importPgnFile,
  listGames,
  pickPgnFile,
  type GameRow,
} from "../api/tauri";
import { Icon } from "../components/ui/Icon";
import { errorMessage, formatDate, formatTimeControl } from "../lib/format";
import { formatSkippedNotice, useSync } from "../lib/sync";

interface GameListScreenProps {
  onSelectGame: (gameId: number) => void;
  onOpenSettings: () => void;
}

export function GameListScreen({ onSelectGame, onOpenSettings }: GameListScreenProps) {
  const sync = useSync();
  const [games, setGames] = useState<GameRow[]>([]);
  const [loading, setLoading] = useState(true);
  const [localError, setLocalError] = useState<string | null>(null);
  const [localStatus, setLocalStatus] = useState<string | null>(null);

  const [confirmFullSync, setConfirmFullSync] = useState(false);
  const [showImport, setShowImport] = useState(false);
  const [pgnText, setPgnText] = useState("");
  const [importing, setImporting] = useState(false);

  const loadGames = useCallback(async () => {
    try {
      const list = await listGames();
      setGames(list);
    } catch (err) {
      setLocalError(`Erro ao carregar partidas locais: ${errorMessage(err)}`);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadGames();
  }, [loadGames, sync.gamesRevision]);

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

  const error = localError ?? sync.error;
  const status = localStatus ?? sync.status;

  return (
    <section className="page scroll">
      <header className="page__header">
        <h1 className="page__title">Partidas</h1>
        <div className="page__actions">
          <button
            type="button"
            className="btn btn--primary"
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

      {error && (
        <div role="alert" className="banner banner--error">
          {error}
        </div>
      )}
      {status && (
        <div role="status" className="banner banner--info">
          {status}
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
        <ul className="card game-list">
          {games.map((g) => (
            <li key={g.id}>
              <button type="button" className="game-row" onClick={() => onSelectGame(g.id)}>
                <span className="players">
                  <GamePlayer side="white" name={g.white} elo={g.white_elo} />
                  <GamePlayer side="black" name={g.black} elo={g.black_elo} />
                </span>
                <span className="game-row__result num">{g.result}</span>
                <span className="muted">{formatTimeControl(g.time_control)}</span>
                <span className="muted num">{formatDate(g.date)}</span>
                <span
                  className={`status-chip ${g.analysis.status === "complete" ? "status-chip--ok" : "status-chip--pending"}`}
                >
                  {g.analysis.status === "complete"
                    ? "Analisada"
                    : g.analysis.status === "partial"
                      ? `${g.analysis.done} de ${g.analysis.total}`
                      : g.analysis.status === "unsupported"
                        ? "Não suportada"
                        : g.ply_count === 0
                          ? "Sem lances"
                          : "Não analisada"}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

interface GamePlayerProps {
  side: "white" | "black";
  name: string;
  elo: number | null;
}

function GamePlayer({ side, name, elo }: GamePlayerProps) {
  return (
    <span className="players__row">
      <span className={`swatch swatch--${side}`} aria-hidden="true" />
      <span className="players__name">{name}</span>
      {elo !== null && <span className="players__rating">{elo}</span>}
    </span>
  );
}
