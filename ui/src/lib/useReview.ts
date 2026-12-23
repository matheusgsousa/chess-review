import { useEffect, useMemo, useRef, useState } from "react";
import { getReview, type ReviewPayload } from "../api/tauri";
import { useAnalysis } from "./analysis";
import { positionAt } from "./chess";
import { errorMessage } from "./format";

function isTyping(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable || target.matches("input, textarea, select"))
  );
}

/** Partida aberta na Revisão: dados, lance atual, orientação, teclado e análise. */
export function useReview(gameId: number) {
  const [data, setData] = useState<ReviewPayload | null>(null);
  const [error, setError] = useState<string | null>(null);
  /** Meios-lances jogados: 0 = posição inicial. */
  const [ply, setPly] = useState(0);
  const [turned, setTurned] = useState(false);
  const analysis = useAnalysis(gameId);

  // A análise terminou com a tela aberta: busca o resultado sem mexer no lance nem na orientação.
  const [completed, setCompleted] = useState(0);
  const wasRunning = useRef(false);
  useEffect(() => {
    if (wasRunning.current && !analysis.run) setCompleted((n) => n + 1);
    wasRunning.current = analysis.run?.status === "running";
  }, [analysis.run]);

  useEffect(() => {
    let active = true;
    async function load() {
      try {
        const review = await getReview(gameId);
        if (!active) return;
        setData(review);
        setError(null);
      } catch (err) {
        if (active) setError(`Erro ao carregar partida: ${errorMessage(err)}`);
      }
    }
    void load();
    return () => {
      active = false;
    };
  }, [gameId, completed]);

  const total = data?.plies.length ?? 0;
  const moves = useMemo(() => {
    const goTo = (target: number) => setPly(Math.max(0, Math.min(total, target)));
    return {
      goTo,
      first: () => goTo(0),
      previous: () => setPly((n) => Math.max(0, n - 1)),
      next: () => setPly((n) => Math.min(total, n + 1)),
      last: () => goTo(total),
      flip: () => setTurned((t) => !t),
    };
  }, [total]);

  useEffect(() => {
    const shortcuts: Record<string, () => void> = {
      ArrowLeft: moves.previous,
      ArrowRight: moves.next,
      Home: moves.first,
      End: moves.last,
      f: moves.flip,
      F: moves.flip,
    };
    function onKeyDown(event: KeyboardEvent) {
      if (event.ctrlKey || event.altKey || event.metaKey || isTyping(event.target)) return;
      const action = shortcuts[event.key];
      if (!action) return;
      event.preventDefault();
      action();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [moves]);

  const position = useMemo(() => positionAt(data?.plies ?? [], ply), [data, ply]);

  return {
    data,
    error,
    ply,
    total,
    position,
    flipped: (data?.user_color === "Black") !== turned,
    analysis,
    ...moves,
  };
}
