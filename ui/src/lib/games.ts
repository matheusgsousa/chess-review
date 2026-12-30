import type { DashboardRange, GameRow } from "../api/tauri";
import { periodStart } from "./period";

export interface GamesFilterState {
  period: DashboardRange;
  color: "all" | "white" | "black";
  result: "all" | "win" | "loss" | "draw";
  status: "all" | "analyzed" | "pending";
  query: string;
}

export const defaultGamesFilters: GamesFilterState = {
  period: "7d",
  color: "all",
  result: "all",
  status: "all",
  query: "",
};

export interface FilterAvailability {
  colorDisabledReason: string | null;
  resultDisabledReason: string | null;
}

export function normalizeSearch(value: string): string {
  return value
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();
}

export function filterAvailability(games: GameRow[]): FilterAvailability {
  const hasUserColor = games.some((g) => g.user_color !== null);
  const hasUserResult = games.some((g) => g.user_result !== null);
  return {
    colorDisabledReason: hasUserColor
      ? null
      : "Nenhuma partida com o usuário configurado.",
    resultDisabledReason: !hasUserColor
      ? "Nenhuma partida com o usuário configurado."
      : hasUserResult
        ? null
        : "Nenhuma partida com resultado definido para o usuário.",
  };
}

export function filterGames(
  games: GameRow[],
  filters: GamesFilterState,
  now: Date = new Date(),
): GameRow[] {
  const start = periodStart(filters.period, now);
  const q = normalizeSearch(filters.query.trim());
  return games.filter((g) => {
    if (start !== null) {
      if (!g.date || !/^\d{4}\.\d{2}\.\d{2}$/.test(g.date) || g.date < start) {
        return false;
      }
    }
    if (filters.color !== "all") {
      const want = filters.color === "white" ? "White" : "Black";
      if (g.user_color !== want) return false;
    }
    if (filters.result !== "all") {
      if (g.user_result !== filters.result) return false;
    }
    if (filters.status !== "all") {
      const isComplete = g.analysis.status === "complete";
      if (filters.status === "analyzed" ? !isComplete : isComplete) return false;
    }
    if (q !== "") {
      const candidates: string[] = [g.opening?.name ?? "", g.opening?.eco ?? ""];
      if (g.user_color === "White") {
        candidates.push(g.black);
      } else if (g.user_color === "Black") {
        candidates.push(g.white);
      } else {
        candidates.push(g.white, g.black);
      }
      if (!candidates.some((c) => normalizeSearch(c).includes(q))) {
        return false;
      }
    }
    return true;
  });
}

export interface GamesCounts {
  total: number;
  analyzed: number;
  showing: number;
}

export function countGames(all: GameRow[], filtered: GameRow[]): GamesCounts {
  return {
    total: all.length,
    analyzed: all.filter((g) => g.analysis.status === "complete").length,
    showing: filtered.length,
  };
}

export function formatCounters(counts: GamesCounts): string {
  return `${counts.total} partidas · ${counts.analyzed} analisadas · mostrando ${counts.showing}`;
}

export function pliesToMoves(plyCount: number): number {
  return Math.ceil(plyCount / 2);
}

/** Partidas pendentes ou parciais com lances válidos, na ordem da lista filtrada. */
export function pendingBatchGames(filtered: GameRow[]): GameRow[] {
  return filtered.filter(
    (g) =>
      g.ply_count !== null &&
      g.ply_count > 0 &&
      (g.analysis.status === "none" || g.analysis.status === "partial"),
  );
}

/** Posições já analisadas e o total da partida; `null` se ela não tem lances. */
export function analysisProgress(g: GameRow): { done: number; total: number } | null {
  if (g.ply_count === null || g.ply_count <= 0) return null;
  return { done: g.analysis.status === "partial" ? g.analysis.done : 0, total: g.ply_count + 1 };
}

/** Soma das posições que faltam nas partidas. */
export function remainingPositions(games: GameRow[]): number {
  return games.reduce((sum, g) => {
    const progress = analysisProgress(g);
    return progress ? sum + Math.max(0, progress.total - progress.done) : sum;
  }, 0);
}

export function formatEstimatedDuration(seconds: number): string {
  if (seconds < 60) {
    return `${Math.max(1, Math.round(seconds))} s`;
  }
  const totalMinutes = Math.round(seconds / 60);
  if (totalMinutes < 60) {
    return `${totalMinutes} min`;
  }
  const hours = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;
  return minutes > 0 ? `${hours} h ${minutes} min` : `${hours} h`;
}

export function formatBatchEstimate(games: GameRow[], msPerPosition: number | null): string {
  if (msPerPosition === null || msPerPosition <= 0) {
    return "O tempo depende do computador. Num desktop rápido, cerca de 1 min por partida.";
  }
  const positions = remainingPositions(games);
  const seconds = (positions * msPerPosition) / 1000;
  return `Cerca de ${formatEstimatedDuration(seconds)} neste computador.`;
}
