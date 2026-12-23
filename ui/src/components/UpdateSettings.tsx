import { useEffect, useState } from "react";
import { checkForAppUpdate, getAppInfo, type AvailableUpdate } from "../api/tauri";
import { errorMessage } from "../lib/format";

interface UpdateSettingsProps {
  onUpdateFound?: (update: AvailableUpdate) => void;
}

/** Seção "Atualizações" de Configurações: versão atual e verificação manual. */
export function UpdateSettings({ onUpdateFound }: UpdateSettingsProps) {
  const [version, setVersion] = useState<string | null>(null);
  const [checking, setChecking] = useState(false);
  const [result, setResult] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    async function loadVersion() {
      try {
        const info = await getAppInfo();
        if (active) setVersion(info.version);
      } catch {
        // Sem a versão, a verificação manual continua disponível.
      }
    }
    void loadVersion();
    return () => {
      active = false;
    };
  }, []);

  async function handleCheck() {
    setChecking(true);
    setResult(null);
    setError(null);
    try {
      const { update } = await checkForAppUpdate();
      if (update) {
        setResult(`Versão v${update.version} encontrada. Veja o aviso no topo do aplicativo.`);
        onUpdateFound?.(update);
      } else {
        setResult("Você já está na versão mais recente.");
      }
    } catch (err) {
      setError(`Não foi possível verificar atualizações: ${errorMessage(err)}`);
    } finally {
      setChecking(false);
    }
  }

  return (
    <section className="card card--stack" aria-labelledby="updates-title">
      <h2 id="updates-title" className="card__title">Atualizações</h2>
      {version && <p className="muted">Versão atual: v{version}</p>}
      <div className="form-actions">
        <button
          type="button"
          className="btn"
          onClick={() => void handleCheck()}
          disabled={checking}
        >
          {checking ? "Verificando..." : "Verificar atualizações"}
        </button>
      </div>
      {result && (
        <div role="status" className="banner banner--info">
          {result}
        </div>
      )}
      {error && (
        <div role="alert" className="banner banner--error">
          {error}
        </div>
      )}
    </section>
  );
}
