import { describe, expect, it } from "vitest";
import type { PositionEval } from "../api/tauri";
import {
  evalLevel,
  formatAccuracy,
  formatClock,
  formatDate,
  formatEval,
  formatEvalShort,
  formatPercent,
  formatTimeControl,
  initialClockMs,
  whiteShare,
} from "./format";

const cp = (value: number): PositionEval => ({ kind: "cp", cp: value });
const mate = (winner: "White" | "Black", moves: number): PositionEval => ({
  kind: "mate",
  winner,
  moves,
});

describe("avaliação", () => {
  it.each([
    [cp(26), "+0.26", "0.3"],
    [cp(-240), "−2.40", "2.4"],
    [cp(0), "0.00", "0.0"],
    [mate("White", 3), "M3", "M3"],
    [mate("Black", 2), "−M2", "M2"],
    [mate("White", 0), "Mate", "#"],
    [mate("Black", 0), "Mate", "#"],
    [null, "—", ""],
  ])("%j vira %s no cartão e %s na barra", (value, full, short) => {
    expect(formatEval(value)).toBe(full);
    expect(formatEvalShort(value)).toBe(short);
  });

  it.each([
    [cp(0), 50, 0],
    [cp(250), 72.5, 0.5],
    [cp(-500), 5, -1],
    [cp(2000), 95, 1],
    [mate("White", 4), 100, 1],
    [mate("White", 0), 100, 1],
    [mate("Black", 0), 0, -1],
    [null, 50, 0],
  ])("%j ocupa %d%% da barra e %d da escala do gráfico", (value, share, level) => {
    expect(whiteShare(value)).toBe(share);
    expect(evalLevel(value)).toBe(level);
  });
});

it("precisão e porcentagem em pt-BR, com travessão quando não há", () => {
  expect(formatAccuracy(88.4)).toBe("88,4%");
  expect(formatAccuracy(100)).toBe("100,0%");
  expect(formatAccuracy(null)).toBe("—");
  expect(formatPercent(54.2)).toBe("54,2%");
  expect(formatPercent(0)).toBe("0,0%");
  expect(formatPercent(null)).toBe("—");
});

it.each([
  [599_000, "9:59"],
  [59_900, "0:59"],
  [3_723_000, "1:02:03"],
  [0, "0:00"],
  [null, null],
])("relógio de %s ms trunca os segundos: %s", (ms, text) => {
  expect(formatClock(ms)).toBe(text);
});

it.each([
  ["2026.12.01", "1 dez 2026"],
  ["2026.01.31", "31 jan 2026"],
  ["????.??.??", null],
  ["2026.12.??", null],
  ["2026.13.01", null],
  ["", null],
  [null, null],
])("data %s vira %s", (date, text) => {
  expect(formatDate(date)).toBe(text);
});

it.each([
  ["600", "Rápida 10 min", 600_000],
  ["180+2", "Blitz 3|2", 180_000],
  ["60", "Bullet 1 min", 60_000],
  ["30", "Bullet 30 s", 30_000],
  ["90", "Bullet 1,5 min", 90_000],
  ["15+10", "Blitz 15 s|10", 15_000],
  ["900+10", "Rápida 15|10", 900_000],
  ["5400+30", "Clássica 90|30", 5_400_000],
  ["1/86400", "Diária 1 dia", null],
  ["1/259200", "Diária 3 dias", null],
  ["40/7200:3600", "40/7200:3600", null],
  ["-", null, null],
  ["?", null, null],
  ["", null, null],
  [null, null, null],
])("ritmo %s vira %s", (timeControl, text, clock) => {
  expect(formatTimeControl(timeControl)).toBe(text);
  expect(initialClockMs(timeControl)).toBe(clock);
});
