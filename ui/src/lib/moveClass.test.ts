import { describe, expect, it } from "vitest";
import type { MoveClass } from "../api/tauri";
import { MOVE_CLASS } from "./moveClass";

const ALL_CLASSES: MoveClass[] = [
  "Forced",
  "Book",
  "Brilliant",
  "Great",
  "Best",
  "Excellent",
  "Good",
  "Inaccuracy",
  "Mistake",
  "Miss",
  "Blunder",
];

describe("MOVE_CLASS", () => {
  it("define todas as 11 classes com label, frase, glifo e cor", () => {
    expect(Object.keys(MOVE_CLASS)).toHaveLength(11);
    for (const kind of ALL_CLASSES) {
      const style = MOVE_CLASS[kind];
      expect(style.label.length).toBeGreaterThan(0);
      expect(style.sentence.length).toBeGreaterThan(0);
      expect(style.glyph.length).toBeGreaterThan(0);
      expect(style.color.length).toBeGreaterThan(0);
      expect(style.onColor.length).toBeGreaterThan(0);
    }
  });

  it("usa glifo '+' para Excellent e '!' para Great", () => {
    expect(MOVE_CLASS.Excellent.glyph).toBe("+");
    expect(MOVE_CLASS.Great.glyph).toBe("!");
    expect(MOVE_CLASS.Great.label).toBe("Grande lance");
    expect(MOVE_CLASS.Great.sentence).toBe("é um grande lance");
  });

  it("usa 'Capivarada' e 'é uma capivarada' para Blunder", () => {
    expect(MOVE_CLASS.Blunder.label).toBe("Capivarada");
    expect(MOVE_CLASS.Blunder.sentence).toBe("é uma capivarada");
    expect(MOVE_CLASS.Blunder.glyph).toBe("??");
  });

  it("marca showsBestMove apenas em Inaccuracy, Mistake, Miss e Blunder", () => {
    const withBest = ALL_CLASSES.filter((c) => MOVE_CLASS[c].showsBestMove);
    expect(withBest).toEqual(["Inaccuracy", "Mistake", "Miss", "Blunder"]);
  });

  it("marca marked em Brilliant, Great, Mistake, Miss e Blunder", () => {
    const marked = ALL_CLASSES.filter((c) => MOVE_CLASS[c].marked);
    expect(marked).toEqual(["Brilliant", "Great", "Mistake", "Miss", "Blunder"]);
  });
});
