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
  cancelAllAnalyses,
  cancelAnalysis,
  enqueueAnalyses,
  getAnalysisQueue,
  onAnalysisProgress,
  onAnalysisQueue,
  reanalyseGame,
  type Ended,
  type QueueSnapshot,
} from "../api/tauri";
import { errorMessage } from "./format";

export type AnalysisRun =
  | { status: "queued" }
  | { status: "running"; progress: { done: number; total: number } | null }
  | { status: "finished" }
  | { status: "cancelled" }
  | { status: "failed"; message: string };

interface Analyses {
  runs: ReadonlyMap<number, AnalysisRun>;
  queue: QueueSnapshot | null;
  analysesRevision: number;
  lastError: string | null;
  clearError: () => void;
  start: (gameId: number) => void;
  reanalyse: (gameId: number) => void;
  startBatch: (gameIds: number[]) => void;
  cancelAll: () => Promise<void>;
}

const AnalysesContext = createContext<Analyses | null>(null);

const EVENTS_ERROR =
  "Não foi possível acompanhar o progresso das análises. Reinicie o aplicativo e tente novamente.";

const failureMessage = (reason: string) => `Não foi possível concluir a análise: ${reason}`;

/** A barra do lote já mostra este motivo. */
function shownByBatch({ batch, stopped }: QueueSnapshot, gameId: number, reason: string): boolean {
  return (
    Boolean(stopped?.includes(reason)) ||
    Boolean(batch?.failed.some((f) => f.game_id === gameId && f.message === reason))
  );
}

/**
 * Dono das análises em andamento e da fila. Fica acima das telas, para que
 * trocar de tela não perca o progresso nem permita começar a mesma análise duas vezes.
 */
export function AnalysisProvider({ children }: { children: ReactNode }) {
  const [runs, setRuns] = useState<ReadonlyMap<number, AnalysisRun>>(new Map());
  const [queue, setQueue] = useState<QueueSnapshot | null>(null);
  const [analysesRevision, setAnalysesRevision] = useState(0);
  const [lastError, setLastError] = useState<string | null>(null);

  const lastSnapshotRevision = useRef(-1);
  const runningGameId = useRef<number | null>(null);
  const eventsFailed = useRef(false);

  const clearError = useCallback(() => setLastError(null), []);

  const applySnapshot = useCallback((snapshot: QueueSnapshot, ended: Ended | null) => {
    if (snapshot.revision < lastSnapshotRevision.current) return;
    lastSnapshotRevision.current = snapshot.revision;
    runningGameId.current = snapshot.running?.game_id ?? null;
    setQueue(snapshot);

    setRuns((current) => {
      const next = new Map(current);
      const activeIds = new Set(snapshot.queued);
      if (snapshot.running) activeIds.add(snapshot.running.game_id);

      for (const [id, run] of next) {
        if ((run.status === "queued" || run.status === "running") && !activeIds.has(id)) {
          next.delete(id);
        }
      }
      for (const id of snapshot.queued) {
        next.set(id, { status: "queued" });
      }
      if (snapshot.running) {
        const { game_id, done, total } = snapshot.running;
        const prev = current.get(game_id);
        const progress =
          total > 0
            ? { done, total }
            : prev?.status === "running"
              ? prev.progress
              : null;
        next.set(game_id, { status: "running", progress });
      }
      if (ended) {
        const { game_id, outcome } = ended;
        if (outcome.kind === "finished") {
          next.set(game_id, { status: "finished" });
        } else if (outcome.kind === "cancelled") {
          next.set(game_id, { status: "cancelled" });
        } else {
          next.set(game_id, { status: "failed", message: failureMessage(outcome.message) });
        }
      }
      return next;
    });

    if (ended) {
      const { outcome } = ended;
      if (outcome.kind === "failed" && !shownByBatch(snapshot, ended.game_id, outcome.message)) {
        setLastError(failureMessage(outcome.message));
      }
      setAnalysesRevision((r) => r + 1);
    }
  }, []);

  useEffect(() => {
    let active = true;
    let unlistenQueue: (() => void) | undefined;
    let unlistenProgress: (() => void) | undefined;

    async function listen() {
      const stopQueue = await onAnalysisQueue(({ snapshot, ended }) => {
        if (active) applySnapshot(snapshot, ended);
      });
      if (!active) {
        stopQueue();
        return;
      }
      unlistenQueue = stopQueue;

      const stopProgress = await onAnalysisProgress(({ game_id, done, total }) => {
        // Um evento atrasado não pode ressuscitar uma análise que já terminou.
        if (active && runningGameId.current === game_id) {
          setRuns((current) =>
            new Map(current).set(game_id, { status: "running", progress: { done, total } }),
          );
          setQueue((current) => current && { ...current, running: { game_id, done, total } });
        }
      });
      if (!active) {
        stopProgress();
        return;
      }
      unlistenProgress = stopProgress;

      const snapshot = await getAnalysisQueue();
      if (active && snapshot) {
        applySnapshot(snapshot, null);
      }
    }

    listen().catch(() => {
      if (active) {
        eventsFailed.current = true;
      }
    });

    return () => {
      active = false;
      unlistenQueue?.();
      unlistenProgress?.();
    };
  }, [applySnapshot]);

  const start = useCallback((gameId: number) => {
    setLastError(null);
    if (eventsFailed.current) {
      setLastError(EVENTS_ERROR);
      setRuns((current) =>
        new Map(current).set(gameId, { status: "failed", message: EVENTS_ERROR }),
      );
      return;
    }
    setRuns((current) => {
      const existing = current.get(gameId);
      if (existing?.status === "running" || existing?.status === "queued") return current;
      return new Map(current).set(gameId, { status: "queued" });
    });
    enqueueAnalyses([gameId], true).catch((err) => {
      const message = failureMessage(errorMessage(err));
      setLastError(message);
      setRuns((current) => new Map(current).set(gameId, { status: "failed", message }));
    });
  }, []);

  const reanalyse = useCallback((gameId: number) => {
    setLastError(null);
    if (eventsFailed.current) {
      setLastError(EVENTS_ERROR);
      setRuns((current) =>
        new Map(current).set(gameId, { status: "failed", message: EVENTS_ERROR }),
      );
      return;
    }
    setRuns((current) => {
      const existing = current.get(gameId);
      if (existing?.status === "running" || existing?.status === "queued") return current;
      return new Map(current).set(gameId, { status: "queued" });
    });
    reanalyseGame(gameId).catch((err) => {
      const message = failureMessage(errorMessage(err));
      setLastError(message);
      setRuns((current) => new Map(current).set(gameId, { status: "failed", message }));
    });
  }, []);

  const startBatch = useCallback((gameIds: number[]) => {
    setLastError(null);
    if (eventsFailed.current) {
      setLastError(EVENTS_ERROR);
      return;
    }
    enqueueAnalyses(gameIds, false).catch((err) => {
      setLastError(`Não foi possível iniciar a análise em lote: ${errorMessage(err)}`);
    });
  }, []);

  const cancelAll = useCallback(() => cancelAllAnalyses(), []);

  const value = useMemo(
    () => ({
      runs,
      queue,
      analysesRevision,
      lastError,
      clearError,
      start,
      reanalyse,
      startBatch,
      cancelAll,
    }),
    [runs, queue, analysesRevision, lastError, clearError, start, reanalyse, startBatch, cancelAll],
  );
  return <AnalysesContext.Provider value={value}>{children}</AnalysesContext.Provider>;
}

export function useAnalysisContext(): Analyses {
  const analyses = useContext(AnalysesContext);
  if (!analyses) throw new Error("useAnalysis precisa de um AnalysisProvider acima.");
  return analyses;
}

/**
 * Última análise pedida para a partida nesta sessão. `run` é undefined quando não
 * houve nenhuma; em "finished", a tela busca a revisão de novo.
 */
export function useAnalysis(gameId: number): {
  run: AnalysisRun | undefined;
  /** Sem efeito se já estiver em andamento. */
  start: () => void;
  reanalyse: () => void;
  cancel: () => Promise<void>;
} {
  const { runs, start, reanalyse } = useAnalysisContext();
  return {
    run: runs.get(gameId),
    start: useCallback(() => start(gameId), [start, gameId]),
    reanalyse: useCallback(() => reanalyse(gameId), [reanalyse, gameId]),
    cancel: useCallback(() => cancelAnalysis(gameId), [gameId]),
  };
}
