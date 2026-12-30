import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  cancelSync,
  getSettings,
  onSyncProgress,
  syncGames,
  type SyncProgress,
  type SyncRange,
  type SyncReport,
} from "../api/tauri";
import { errorMessage } from "./format";
import { formatEstimatedDuration } from "./games";

export interface SyncState {
  syncing: boolean;
  progress: SyncProgress | null;
  needsUser: boolean;
  error: string | null;
  status: string | null;
  gamesRevision: number;
  start: (range?: SyncRange) => void;
  cancel: () => Promise<void>;
  onUserSaved: (user: string) => void;
  clearMessages: () => void;
}

const SyncContext = createContext<SyncState | null>(null);

export function formatSkippedNotice(variants: number, unreadable: number): string | null {
  const parts: string[] = [];
  if (variants > 0) {
    parts.push(variants === 1 ? "1 partida de variante" : `${variants} partidas de variantes`);
  }
  if (unreadable > 0) {
    parts.push(unreadable === 1 ? "1 ilegível" : `${unreadable} ilegíveis`);
  }
  if (parts.length === 0) return null;
  const verb = variants + unreadable === 1 ? "foi ignorada" : "foram ignoradas";
  return `${parts.join(" e ")} ${verb}.`;
}

function formatStaleNotice(
  staleSecs: number | null,
  interrupted: SyncReport["interrupted"],
): string | null {
  if (staleSecs === null || interrupted?.kind === "cancelled") return null;
  return `O chess.com ainda está entregando dados de ${formatEstimatedDuration(staleSecs)} atrás. Se faltar alguma partida, sincronize de novo em instantes.`;
}

function formatSyncOutcome(report: SyncReport, isAuto: boolean): { status: string | null; error: string | null } {
  const skipped = formatSkippedNotice(report.skipped_variants, report.skipped_unreadable);
  const stale = formatStaleNotice(report.stale_secs, report.interrupted);
  const appendNotices = (base: string) => [base, skipped, stale].filter(Boolean).join(" ");

  if (report.interrupted) {
    if (
      report.interrupted.kind === "cancelled" &&
      report.months_done === 0 &&
      report.new_games === 0 &&
      !skipped
    ) {
      return { status: null, error: null };
    }
    const saved = `${report.new_games} nova(s) partida(s) salva(s)`;
    const base =
      report.interrupted.kind === "cancelled"
        ? `Sincronização cancelada (${saved}).`
        : `Sincronização interrompida (${saved}): ${report.interrupted.message}`;
    return {
      status: appendNotices(base),
      error: null,
    };
  }
  if (isAuto && report.new_games === 0 && !skipped) {
    return { status: stale, error: null };
  }
  const main = `${report.new_games} nova(s) partida(s) sincronizada(s).`;
  return {
    status: appendNotices(main),
    error: null,
  };
}

export function SyncProvider({ children }: { children: ReactNode }) {
  const [syncing, setSyncing] = useState(false);
  const [progress, setProgress] = useState<SyncProgress | null>(null);
  const [needsUser, setNeedsUser] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [gamesRevision, setGamesRevision] = useState(0);

  const inFlight = useRef(false);
  const mounted = useRef(true);
  const lastUser = useRef<string | null>(null);
  const pendingAutoSync = useRef(false);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const runSync = useCallback(async (range: SyncRange, isAuto: boolean) => {
    if (inFlight.current) return;
    inFlight.current = true;
    setSyncing(true);
    setProgress(null);
    setError(null);
    if (!isAuto) setStatus(null);

    let unlisten: (() => void) | undefined;
    try {
      const settings = await getSettings();
      if (!mounted.current) return;
      const user = settings.chesscom_user.trim();
      lastUser.current = user.toLowerCase();
      if (user === "") {
        setNeedsUser(true);
        return;
      }
      setNeedsUser(false);

      try {
        unlisten = await onSyncProgress((p) => {
          if (mounted.current) setProgress(p);
        });
      } catch {
        // Sem progresso em tempo real, a sincronização segue.
      }
      if (!mounted.current) return;

      const report = await syncGames(range);
      if (!mounted.current) return;
      const outcome = formatSyncOutcome(report, isAuto);
      if (outcome.status) setStatus(outcome.status);
      if (outcome.error) setError(outcome.error);
      setGamesRevision((r) => r + 1);
    } catch (err) {
      if (mounted.current) {
        setError(`Não foi possível sincronizar com o chess.com: ${errorMessage(err)}`);
      }
    } finally {
      unlisten?.();
      inFlight.current = false;
      if (mounted.current) {
        setSyncing(false);
        setProgress(null);
        if (pendingAutoSync.current) {
          pendingAutoSync.current = false;
          void runSync("recent", true);
        }
      }
    }
  }, []);

  useEffect(() => {
    void runSync("recent", true);
  }, [runSync]);

  const start = useCallback(
    (range: SyncRange = "recent") => {
      void runSync(range, false);
    },
    [runSync],
  );

  const cancel = useCallback(async () => {
    await cancelSync();
  }, []);

  const onUserSaved = useCallback(
    (user: string) => {
      const normalized = user.trim().toLowerCase();
      if (normalized === "") {
        lastUser.current = "";
        pendingAutoSync.current = false;
        setNeedsUser(true);
        return;
      }
      if (lastUser.current !== normalized) {
        lastUser.current = normalized;
        setNeedsUser(false);
        if (inFlight.current) {
          pendingAutoSync.current = true;
          void cancelSync();
        } else {
          void runSync("recent", true);
        }
      }
    },
    [runSync],
  );

  const clearMessages = useCallback(() => {
    setError(null);
    setStatus(null);
  }, []);

  const value = useMemo(
    () => ({
      syncing,
      progress,
      needsUser,
      error,
      status,
      gamesRevision,
      start,
      cancel,
      onUserSaved,
      clearMessages,
    }),
    [syncing, progress, needsUser, error, status, gamesRevision, start, cancel, onUserSaved, clearMessages],
  );

  return <SyncContext.Provider value={value}>{children}</SyncContext.Provider>;
}

export function useSync(): SyncState {
  const ctx = useContext(SyncContext);
  if (!ctx) throw new Error("useSync precisa de um SyncProvider acima.");
  return ctx;
}
