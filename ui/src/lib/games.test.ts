import { describe, expect, it } from "vitest";
import type { GameRow } from "../api/tauri";
import {
  countGames,
  defaultGamesFilters,
  filterAvailability,
  filterGames,
  formatCounters,
  pliesToMoves,
} from "./games";

function row(overrides: Partial<GameRow> = {}): GameRow {
  return {
    id: 1,
    white: "JogadorA",
    black: "Oponente1",
    white_elo: 1500,
    black_elo: 1480,
    result: "1-0",
    date: "2026.12.20",
    time_control: "600",
    user_color: "White",
    user_result: "win",
    opening: { eco: "C50", name: "Italian Game" },
    ply_count: 56,
    analysis: { status: "complete", accuracy_white: 91.2, accuracy_black: 84.5 },
    ...overrides,
  };
}

describe("lib/games", () => {
  it("combina filtros de cor, resultado e status", () => {
    const games = [
      row({ id: 1, user_color: "White", user_result: "win", analysis: { status: "complete", accuracy_white: 90, accuracy_black: 80 } }),
      row({ id: 2, user_color: "Black", user_result: "loss", analysis: { status: "partial", done: 10, total: 40 } }),
      row({ id: 3, user_color: "Black", user_result: "draw", analysis: { status: "none" } }),
      row({ id: 4, user_color: null, user_result: null, analysis: { status: "unsupported" }, ply_count: null }),
    ];

    expect(filterGames(games, defaultGamesFilters).map((g) => g.id)).toEqual([1, 2, 3, 4]);
    expect(filterGames(games, { ...defaultGamesFilters, color: "black" }).map((g) => g.id)).toEqual([2, 3]);
    expect(filterGames(games, { ...defaultGamesFilters, result: "draw" }).map((g) => g.id)).toEqual([3]);
    expect(filterGames(games, { ...defaultGamesFilters, status: "pending" }).map((g) => g.id)).toEqual([2, 3, 4]);
    expect(filterGames(games, { ...defaultGamesFilters, color: "black", status: "pending" }).map((g) => g.id)).toEqual([2, 3]);
  });

  it("busca sem diferenciar maiúsculas nem acentos e ignora o nome do usuário nas partidas dele", () => {
    const games = [
      row({ id: 1, white: "JogadorA", black: "José_Silva", user_color: "White", opening: { eco: "B20", name: "Sicilian Defense" } }),
      row({ id: 2, white: "Outro1", black: "Outro2", user_color: null, opening: null }),
    ];

    expect(filterGames(games, { ...defaultGamesFilters, query: "jose" }).map((g) => g.id)).toEqual([1]);
    expect(filterGames(games, { ...defaultGamesFilters, query: "sicilian" }).map((g) => g.id)).toEqual([1]);
    expect(filterGames(games, { ...defaultGamesFilters, query: "b20" }).map((g) => g.id)).toEqual([1]);
    // Nome do próprio usuário não casa na partida em que ele jogou
    expect(filterGames(games, { ...defaultGamesFilters, query: "jogadora" })).toEqual([]);
    // Na partida sem o usuário, ambos os nomes contam
    expect(filterGames(games, { ...defaultGamesFilters, query: "outro2" }).map((g) => g.id)).toEqual([2]);
  });

  it("desabilita cor e resultado com motivo quando não há partidas aplicáveis", () => {
    const noUser = [row({ user_color: null, user_result: null, result: "*" })];
    const avail1 = filterAvailability(noUser);
    expect(avail1.colorDisabledReason).toBeTruthy();
    expect(avail1.resultDisabledReason).toBeTruthy();

    const starOnly = [row({ user_color: "White", user_result: null, result: "*" })];
    const avail2 = filterAvailability(starOnly);
    expect(avail2.colorDisabledReason).toBeNull();
    expect(avail2.resultDisabledReason).toBeTruthy();
  });

  it("calcula contadores e lances", () => {
    const games = [
      row({ id: 1, analysis: { status: "complete", accuracy_white: 90, accuracy_black: 80 } }),
      row({ id: 2, analysis: { status: "none" } }),
    ];
    const counts = countGames(games, [games[0]]);
    expect(formatCounters(counts)).toBe("2 partidas · 1 analisadas · mostrando 1");
    expect(pliesToMoves(56)).toBe(28);
    expect(pliesToMoves(1)).toBe(1);
    expect(pliesToMoves(0)).toBe(0);
  });
});
