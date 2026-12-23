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
import { analyseGame, cancelAnalysis, onAnalysisProgress } from "../api/tauri";
import { errorMessage } from "./format";

export type AnalysisRun =
  | { status: "running"; progress: { done: number; total: number } | null }
  | { status: "failed"; message: string };

interface Analyses {
  runs: ReadonlyMap<number, AnalysisRun>;
  start: (gameId: number) => void;
}

const AnalysesContext = createContext<Analyses | null>(null);

/**
 * Dono das análises em andamento. Fica acima das telas, para que trocar de tela
 * não perca o progresso nem permita começar a mesma análise duas vezes.
 */
export function AnalysisProvider({ children }: { children: ReactNode }) {
  const [runs, setRuns] = useState<ReadonlyMap<number, AnalysisRun>>(new Map());
  /** Consultado na hora do clique, antes de o estado novo ser renderizado. */
  const running = useRef(new Set<number>());

  const setRun = useCallback((gameId: number, run: AnalysisRun | undefined) => {
    setRuns((current) => {
      const next = new Map(current);
      if (run) next.set(gameId, run);
      else next.delete(gameId);
      return next;
    });
  }, []);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    async function listen() {
      const stop = await onAnalysisProgress(({ game_id, done, total }) => {
        // Um evento atrasado não pode ressuscitar uma análise que já terminou.
        if (active && running.current.has(game_id)) {
          setRun(game_id, { status: "running", progress: { done, total } });
        }
      });
      if (active) unlisten = stop;
      else stop();
    }
    listen().catch(() => {
      // Sem os eventos, a análise segue e só o contador não aparece.
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, [setRun]);

  const start = useCallback(
    (gameId: number) => {
      async function run() {
        running.current.add(gameId);
        setRun(gameId, { status: "running", progress: null });
        let result: AnalysisRun | undefined;
        try {
          await analyseGame(gameId);
        } catch (err) {
          result = {
            status: "failed",
            message: `Não foi possível concluir a análise: ${errorMessage(err)}`,
          };
        }
        running.current.delete(gameId);
        setRun(gameId, result);
      }
      if (!running.current.has(gameId)) void run();
    },
    [setRun],
  );

  const value = useMemo(() => ({ runs, start }), [runs, start]);
  return <AnalysesContext.Provider value={value}>{children}</AnalysesContext.Provider>;
}

/**
 * Análise de uma partida. `run` é undefined quando não há nada em andamento;
 * ao concluir, volta a undefined e a tela busca a revisão de novo.
 */
export function useAnalysis(gameId: number): {
  run: AnalysisRun | undefined;
  /** Sem efeito se já estiver em andamento. */
  start: () => void;
  cancel: () => Promise<void>;
} {
  const analyses = useContext(AnalysesContext);
  if (!analyses) throw new Error("useAnalysis precisa de um AnalysisProvider acima.");
  const { runs, start } = analyses;
  return {
    run: runs.get(gameId),
    start: useCallback(() => start(gameId), [start, gameId]),
    cancel: useCallback(() => cancelAnalysis(gameId), [gameId]),
  };
}
