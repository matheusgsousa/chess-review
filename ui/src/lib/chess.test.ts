import { describe, expect, it } from "vitest";
import type { PlyData } from "../api/tauri";
import { clocksAt, INITIAL_FEN, moveRows, positionAt } from "./chess";

/** Lance com os campos que a posição usa. A cor sai da FEN de antes. */
function ply(fen_before: string, uci: string, fen_after: string, clock_ms: number | null = null) {
  return {
    number: 1,
    color: fen_before.split(" ")[1] === "b" ? "Black" : "White",
    san: uci,
    uci,
    fen_before,
    fen_after,
    clock_ms,
    review: null,
    eval_after: null,
    best_san: null,
  } satisfies PlyData;
}

const AFTER_E4 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
const AFTER_D5 = "rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
const AFTER_EXD5 = "rnbqkbnr/ppp1pppp/8/3P4/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 2";
const AFTER_QXD5 = "rnb1kbnr/ppp1pppp/8/3q4/8/8/PPPP1PPP/RNBQKBNR w KQkq - 0 3";
const scandinavian = [
  ply(INITIAL_FEN, "e2e4", AFTER_E4, 598_000),
  ply(AFTER_E4, "d7d5", AFTER_D5, 597_000),
  ply(AFTER_D5, "e4d5", AFTER_EXD5, 590_000),
  ply(AFTER_EXD5, "d8d5", AFTER_QXD5, 580_000),
];

describe("posição até o lance N", () => {
  it("antes do primeiro lance é a posição de partida, sem capturas", () => {
    expect(positionAt(scandinavian, 0)).toMatchObject({
      fen: INITIAL_FEN,
      ply: null,
      captured: { White: [], Black: [] },
      advantage: 0,
    });
    expect(positionAt([], 0).fen).toBe(INITIAL_FEN);
    const customFen = "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1";
    expect(positionAt([], 0, customFen).fen).toBe(customFen);
  });

  it("guarda as peças que cada lado capturou e a vantagem das brancas", () => {
    expect(positionAt(scandinavian, 3)).toMatchObject({
      fen: AFTER_EXD5,
      ply: scandinavian[2],
      captured: { White: ["p"], Black: [] },
      advantage: 1,
    });
    expect(positionAt(scandinavian, 4)).toMatchObject({
      captured: { White: ["p"], Black: ["P"] },
      advantage: 0,
    });
  });

  it("conta o peão tomado en passant", () => {
    const before = "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3";
    const after = "rnbqkbnr/ppp1p1pp/5P2/3p4/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 3";
    expect(positionAt([ply(before, "e5f6", after)], 1)).toMatchObject({
      captured: { White: ["p"], Black: [] },
      advantage: 1,
    });
  });

  it("um peão promovido não aparece como capturado, e a vantagem conta a peça nova", () => {
    const before = "4k3/P7/8/8/8/8/8/4K3 w - - 0 1";
    const after = "Q3k3/8/8/8/8/8/8/4K3 b - - 0 1";
    expect(positionAt([ply(before, "a7a8q", after)], 1)).toMatchObject({
      captured: { White: [], Black: [] },
      advantage: 9,
    });
  });

  it("uma peça promovida e depois tomada conta como capturada", () => {
    const start = "1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1";
    const promoted = "Qr2k3/8/8/8/8/8/8/4K3 b - - 0 1";
    const taken = "r3k3/8/8/8/8/8/8/4K3 w - - 0 2";
    const plies = [ply(start, "a7a8q", promoted), ply(promoted, "b8a8", taken)];
    expect(positionAt(plies, 2)).toMatchObject({
      captured: { White: [], Black: ["Q"] },
      advantage: -5,
    });
  });

  it("ordena as capturas da dama ao peão, e o roque não captura", () => {
    const first = "4k2r/8/8/3p4/4P3/8/8/4K2R w Kk - 0 1";
    const second = "4k2r/8/8/3P4/8/8/8/4K2R b Kk - 0 1";
    const third = "5rk1/8/8/3P4/8/8/8/4K2R w K - 1 2";
    const fourth = "5rk1/8/8/3P4/8/8/8/5RK1 b - - 2 2";
    const fifth = "6k1/8/8/3P4/8/8/8/5rK1 w - - 0 3";
    const sixth = "6k1/8/8/3P4/8/8/8/5K2 b - - 0 3";
    const plies = [
      ply(first, "e4d5", second),
      ply(second, "e8g8", third),
      ply(third, "e1g1", fourth),
      ply(fourth, "f8f1", fifth),
      ply(fifth, "g1f1", sixth),
    ];
    expect(positionAt(plies, 3).captured).toEqual({ White: ["p"], Black: [] });
    expect(positionAt(plies, 5).captured).toEqual({ White: ["r", "p"], Black: ["R"] });
  });
});

describe("relógios", () => {
  it("cada lado mostra o do seu último lance, começando pela base", () => {
    expect(clocksAt(scandinavian, 0, 600_000)).toEqual({ White: 600_000, Black: 600_000 });
    expect(clocksAt(scandinavian, 1, 600_000)).toEqual({ White: 598_000, Black: 600_000 });
    expect(clocksAt(scandinavian, 4, 600_000)).toEqual({ White: 590_000, Black: 580_000 });
  });

  it("sem base conhecida, só aparece depois do primeiro lance", () => {
    expect(clocksAt(scandinavian, 1, null)).toEqual({ White: 598_000, Black: null });
  });

  it("sem relógio nos lances, não mostra nem a base", () => {
    const silent = scandinavian.map((p) => ({ ...p, clock_ms: null }));
    expect(clocksAt(silent, 2, 600_000)).toEqual({ White: null, Black: null });
  });

  it("usa a cor do lance quando as pretas começam", () => {
    expect(clocksAt(scandinavian.slice(1), 1, null)).toEqual({ White: null, Black: 597_000 });
  });
});

describe("linhas da tabela de lances", () => {
  it("junta brancas e pretas pelo número da FEN", () => {
    expect(moveRows(scandinavian.slice(0, 3))).toEqual([
      { number: 1, White: 1, Black: 2 },
      { number: 2, White: 3, Black: null },
    ]);
  });

  it("deixa a coluna das brancas vazia quando as pretas começam", () => {
    expect(moveRows(scandinavian.slice(1))).toEqual([
      { number: 1, White: null, Black: 1 },
      { number: 2, White: 2, Black: 3 },
    ]);
    expect(moveRows([])).toEqual([]);
  });
});
