import { useEffect, useState, type ChangeEvent, type FormEvent } from "react";
import {
  getSettings,
  importPgn,
  importPgnFile,
  listGames,
  pickPgnFile,
  syncGames,
  type GameRow,
} from "../api/tauri";
import { errorMessage } from "../utils/format";

interface GameListScreenProps {
  onSelectGame: (gameId: number) => void;
  onOpenSettings: () => void;
}

/** Se as configurações não puderem ser lidas, a sincronização segue e relata o próprio erro. */
async function hasNoUser(): Promise<boolean> {
  try {
    return (await getSettings()).chesscom_user.trim() === "";
  } catch {
    return false;
  }
}

export function GameListScreen({ onSelectGame, onOpenSettings }: GameListScreenProps) {
  const [games, setGames] = useState<GameRow[]>([]);
  const [loading, setLoading] = useState(true);
  const [syncing, setSyncing] = useState(false);
  const [needsUser, setNeedsUser] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  const [showImport, setShowImport] = useState(false);
  const [pgnText, setPgnText] = useState("");
  const [importing, setImporting] = useState(false);

  async function loadGames() {
    const list = await listGames();
    setGames(list);
  }

  async function handleSync(isInitial: boolean) {
    setSyncing(true);
    setError(null);
    if (!isInitial) setStatus(null);
    try {
      const noUser = await hasNoUser();
      setNeedsUser(noUser);
      if (!noUser) {
        const report = await syncGames();
        if (!isInitial || report.new_games > 0) {
          setStatus(`${report.new_games} nova(s) partida(s) sincronizada(s).`);
        }
      }
    } catch (err) {
      setError(`Não foi possível sincronizar com o chess.com: ${errorMessage(err)}`);
    } finally {
      try {
        await loadGames();
      } catch (err) {
        setError(`Erro ao carregar partidas locais: ${errorMessage(err)}`);
      }
      setSyncing(false);
      setLoading(false);
    }
  }

  useEffect(() => {
    void handleSync(true);
  }, []);

  async function handleImportSubmit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    setStatus(null);
    setImporting(true);
    try {
      const report = await importPgn(pgnText);
      setStatus(`${report.new_games} partida(s) importada(s) de ${report.total_games}.`);
      setPgnText("");
      setShowImport(false);
      await loadGames();
    } catch (err) {
      setError(`Erro ao importar PGN: ${errorMessage(err)}`);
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
    setError(null);
    setStatus(null);
    setImporting(true);
    try {
      const path = await pickPgnFile();
      if (!path) return;
      const report = await importPgnFile(path);
      setStatus(`${report.new_games} partida(s) importada(s) de ${report.total_games}.`);
      setPgnText("");
      setShowImport(false);
      await loadGames();
    } catch (err) {
      setError(`Erro ao importar arquivo PGN: ${errorMessage(err)}`);
    } finally {
      setImporting(false);
    }
  }

  return (
    <section className="screen">
      <div className="toolbar">
        <h2>Partidas</h2>
        <div className="toolbar-actions">
          <button
            type="button"
            className="btn btn-primary"
            onClick={() => void handleSync(false)}
            disabled={syncing}
          >
            {syncing ? "Sincronizando..." : "Sincronizar"}
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => {
              setShowImport((v) => !v);
              setError(null);
            }}
          >
            Importar PGN
          </button>
        </div>
      </div>

      {error && (
        <div role="alert" className="banner banner-error">
          {error}
        </div>
      )}
      {status && (
        <div role="status" className="banner banner-info">
          {status}
        </div>
      )}

      {needsUser && (
        <div className="banner banner-info banner-action">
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
        <form className="card import-form" onSubmit={handleImportSubmit}>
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
            <button type="submit" className="btn btn-primary" disabled={importing}>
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
        <p className="muted">Carregando partidas...</p>
      ) : games.length === 0 ? (
        <p className="muted">
          Nenhuma partida salva ainda. Clique em Sincronizar ou Importar PGN.
        </p>
      ) : (
        <ul className="game-list">
          {games.map((g) => (
            <li key={g.id}>
              <button
                type="button"
                className="game-row"
                onClick={() => onSelectGame(g.id)}
              >
                <div className="game-players">
                  <span>
                    ⬜ {g.white} {g.white_elo ? `(${g.white_elo})` : ""}
                  </span>
                  <span>
                    ⬛ {g.black} {g.black_elo ? `(${g.black_elo})` : ""}
                  </span>
                </div>
                <div className="game-meta">
                  <span className="badge">{g.result}</span>
                  {g.date && <span className="muted">{g.date}</span>}
                  {g.time_control && (
                    <span className="muted">{g.time_control}</span>
                  )}
                  <span
                    className={
                      g.analysed ? "badge badge-ok" : "badge badge-pending"
                    }
                  >
                    {g.analysed ? "Analisada" : "Não analisada"}
                  </span>
                </div>
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
