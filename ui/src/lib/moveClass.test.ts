import { describe, expect, it } from "vitest";
import type { MoveClass } from "../api/tauri";
import tokensCss from "../styles/tokens.css?raw";
import { MOVE_CLASS } from "./moveClass";

/** Cor em #rrggbb de um valor da tabela, resolvendo `var(--token)`. */
function hex(value: string): string {
  const token = value.match(/^var\((--[\w-]+)\)$/)?.[1];
  const found = token ? tokensCss.match(new RegExp(`${token}:\\s*(#[0-9a-f]{6})`, "i"))?.[1] : value;
  if (!found) throw new Error(`cor não encontrada: ${value}`);
  return found.length === 4 ? found.replace(/[0-9a-f]/gi, "$&$&") : found;
}

/** Razão de contraste da WCAG 2. */
function contrast(a: string, b: string): number {
  const luminance = (value: string) => {
    const [r, g, bl] = [1, 3, 5].map((i) => {
      const c = parseInt(hex(value).slice(i, i + 2), 16) / 255;
      return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * bl;
  };
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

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

  it.each(ALL_CLASSES)("o símbolo e o título de %s têm contraste de 4,5:1", (kind) => {
    const { color, onColor, titleColor } = MOVE_CLASS[kind];
    expect(contrast(onColor, color)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(titleColor ?? "var(--color-text)", "var(--color-surface)")).toBeGreaterThanOrEqual(4.5);
  });
});
