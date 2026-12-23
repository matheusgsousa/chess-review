import { useEffect, useState, type FormEvent } from "react";
import {
  getSettings,
  pickEngineExecutable,
  probeEngine,
  saveSettings,
  type AvailableUpdate,
  type EngineStatusDto,
} from "../api/tauri";
import piecesLicense from "../assets/pieces/LICENSE.txt?raw";
import { UpdateSettings } from "../components/UpdateSettings";
import { errorMessage } from "../lib/format";

interface SettingsScreenProps {
  onUpdateFound?: (update: AvailableUpdate) => void;
  onUserSaved?: (user: string) => void;
}

export function SettingsScreen({ onUpdateFound, onUserSaved }: SettingsScreenProps) {
  const [stockfishPath, setStockfishPath] = useState("");
  const [depth, setDepth] = useState("18");
  const [threads, setThreads] = useState("2");
  const [hashMb, setHashMb] = useState("128");
  const [chesscomUser, setChesscomUser] = useState("");
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [probing, setProbing] = useState(false);
  const [probeResult, setProbeResult] = useState<EngineStatusDto | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    void getSettings()
      .then((s) => {
        if (!active) return;
        setStockfishPath(s.stockfish_path);
        setDepth(String(s.depth));
        setThreads(String(s.threads));
        setHashMb(String(s.hash_mb));
        setChesscomUser(s.chesscom_user);
      })
      .catch((err) => {
        if (active) setError(`Erro ao carregar configurações: ${errorMessage(err)}`);
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  async function handlePickExecutable() {
    setError(null);
    try {
      const selected = await pickEngineExecutable();
      if (selected) {
        setStockfishPath(selected);
        setProbeResult(null);
      }
    } catch (err) {
      setError(`Erro ao selecionar executável: ${errorMessage(err)}`);
    }
  }

  function handleUseEmbedded() {
    setStockfishPath("");
    setProbeResult(null);
  }

  async function handleProbeEngine() {
    setError(null);
    setProbing(true);
    try {
      const res = await probeEngine(stockfishPath.trim());
      setProbeResult(res);
    } catch (err) {
      setError(`Erro ao testar motor: ${errorMessage(err)}`);
    } finally {
      setProbing(false);
    }
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    setStatus(null);

    const parsedDepth = Number(depth);
    if (!Number.isInteger(parsedDepth) || parsedDepth < 1) {
      setError("A profundidade deve ser um número inteiro maior ou igual a 1.");
      return;
    }
    const parsedThreads = Number(threads);
    if (!Number.isInteger(parsedThreads) || parsedThreads < 1 || parsedThreads > 64) {
      setError("As threads devem ser um número inteiro entre 1 e 64.");
      return;
    }
    const parsedHash = Number(hashMb);
    if (!Number.isInteger(parsedHash) || parsedHash < 16 || parsedHash > 4096) {
      setError("A memória Hash (MB) deve ser um número inteiro entre 16 e 4096.");
      return;
    }

    setSaving(true);
    try {
      await saveSettings({
        stockfish_path: stockfishPath.trim(),
        depth: parsedDepth,
        threads: parsedThreads,
        hash_mb: parsedHash,
        chesscom_user: chesscomUser.trim(),
      });
      onUserSaved?.(chesscomUser.trim());
      setStatus("Configurações salvas com sucesso.");
    } catch (err) {
      setError(`Erro ao salvar configurações: ${errorMessage(err)}`);
    } finally {
      setSaving(false);
    }
  }

  if (loading) {
    return <p className="empty-state muted">Carregando configurações...</p>;
  }

  const isAutoMode = stockfishPath.trim() === "";

  return (
    <section className="page page--narrow scroll">
      <h1 className="page__title">Configurações</h1>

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

      <form className="card card--stack" onSubmit={handleSubmit} noValidate>
        <div className="field">
          <label htmlFor="stockfish-path">Caminho do Stockfish</label>
          <p className="muted">
            {isAutoMode
              ? "Modo atual: Stockfish 19 embutido (automático)"
              : "Modo atual: executável personalizado"}
          </p>
          <input
            id="stockfish-path"
            type="text"
            value={stockfishPath}
            onChange={(e) => setStockfishPath(e.target.value)}
            placeholder="Vazio = Stockfish 19 embutido (automático)"
          />
          <div className="form-actions">
            <button
              type="button"
              className="btn"
              onClick={() => void handlePickExecutable()}
            >
              Escolher executável...
            </button>
            <button
              type="button"
              className="btn"
              onClick={handleUseEmbedded}
              disabled={isAutoMode}
            >
              Usar padrão embutido
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => void handleProbeEngine()}
              disabled={probing}
            >
              {probing ? "Testando..." : "Testar motor"}
            </button>
          </div>
          {probeResult && (
            <div
              className={
                probeResult.found ? "banner banner--info" : "banner banner--error"
              }
            >
              {probeResult.found ? (
                <span>
                  Motor ativo: <strong>{probeResult.name ?? "Stockfish"}</strong>{" "}
                  ({probeResult.source}
                  {probeResult.path ? ` — ${probeResult.path}` : ""})
                </span>
              ) : (
                <span>
                  Falha ao testar motor:{" "}
                  {probeResult.error ?? "executável não encontrado"}
                </span>
              )}
            </div>
          )}
        </div>

        <div className="field">
          <label htmlFor="depth-input">Profundidade</label>
          <input
            id="depth-input"
            type="number"
            min={1}
            value={depth}
            onChange={(e) => setDepth(e.target.value)}
          />
        </div>

        <div className="field">
          <label htmlFor="threads-input">Threads</label>
          <input
            id="threads-input"
            type="number"
            min={1}
            max={64}
            value={threads}
            onChange={(e) => setThreads(e.target.value)}
          />
        </div>

        <div className="field">
          <label htmlFor="hash-input">Memória Hash (MB)</label>
          <input
            id="hash-input"
            type="number"
            min={16}
            max={4096}
            value={hashMb}
            onChange={(e) => setHashMb(e.target.value)}
          />
        </div>

        <div className="field">
          <label htmlFor="chesscom-user">Usuário do chess.com</label>
          <input
            id="chesscom-user"
            type="text"
            value={chesscomUser}
            onChange={(e) => setChesscomUser(e.target.value)}
            placeholder="Seu nome de usuário no chess.com"
            aria-describedby="chesscom-user-help"
          />
          <p id="chesscom-user-help" className="muted">
            Opcional: necessário só para sincronizar suas partidas públicas. Para
            importar PGN, pode ficar vazio.
          </p>
        </div>

        <div className="form-actions">
          <button type="submit" className="btn btn--primary" disabled={saving}>
            {saving ? "Salvando..." : "Salvar configurações"}
          </button>
        </div>
      </form>

      <UpdateSettings onUpdateFound={onUpdateFound} />

      <details className="card credits">
        <summary>Créditos e licenças</summary>
        <pre>{piecesLicense}</pre>
      </details>
    </section>
  );
}
