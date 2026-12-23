import type { GameRow } from "../api/tauri";

export interface GamesFilterState {
  color: "all" | "white" | "black";
  result: "all" | "win" | "loss" | "draw";
  status: "all" | "analyzed" | "pending";
  query: string;
}

export const defaultGamesFilters: GamesFilterState = {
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

export function filterGames(games: GameRow[], filters: GamesFilterState): GameRow[] {
  const q = normalizeSearch(filters.query.trim());
  return games.filter((g) => {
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
