import type { MoveClass } from "../api/tauri";

interface MoveClassStyle {
  label: string;
  /** Completa "Nf6 …". */
  sentence: string;
  glyph: string;
  color: string;
  /** Cor do símbolo sobre `color`. */
  onColor: string;
  /** Cor do título no cartão do lance; ausente = cor do texto. */
  titleColor?: string;
  /** Vale a pena mostrar o que era melhor: a seta no tabuleiro. */
  showsBestMove?: boolean;
  /** Ganha marca no gráfico. */
  marked?: boolean;
}

const DARK = "var(--color-bg)";

/** Tudo o que a interface mostra de cada classe. */
export const MOVE_CLASS: Record<MoveClass, MoveClassStyle> = {
  Brilliant: {
    label: "Brilhante",
    sentence: "é brilhante",
    glyph: "!!",
    color: "var(--move-brilliant)",
    onColor: "#fff",
    titleColor: "var(--move-brilliant)",
    marked: true,
  },
  Great: {
    label: "Grande lance",
    sentence: "é um grande lance",
    glyph: "!",
    color: "var(--move-great)",
    onColor: "#fff",
    titleColor: "var(--move-great)",
    marked: true,
  },
  Best: {
    label: "Melhor",
    sentence: "é o melhor",
    glyph: "★",
    color: "var(--move-best)",
    onColor: DARK,
  },
  Excellent: {
    label: "Excelente",
    sentence: "é excelente",
    glyph: "+",
    color: "var(--move-excellent)",
    onColor: DARK,
  },
  Good: {
    label: "Bom",
    sentence: "é bom",
    glyph: "✓",
    color: "var(--move-good)",
    onColor: DARK,
  },
  Book: {
    label: "Livro",
    sentence: "é teoria (livro)",
    glyph: "≡",
    color: "var(--move-book)",
    onColor: DARK,
  },
  Forced: {
    label: "Forçado",
    sentence: "é forçado",
    glyph: "→",
    color: "var(--move-forced)",
    onColor: DARK,
  },
  Inaccuracy: {
    label: "Imprecisão",
    sentence: "é uma imprecisão",
    glyph: "?!",
    color: "var(--move-inaccuracy)",
    onColor: DARK,
    titleColor: "var(--move-inaccuracy)",
    showsBestMove: true,
  },
  Mistake: {
    label: "Erro",
    sentence: "é um erro",
    glyph: "?",
    color: "var(--move-mistake)",
    onColor: DARK,
    titleColor: "var(--move-mistake)",
    showsBestMove: true,
    marked: true,
  },
  Miss: {
    label: "Chance perdida",
    sentence: "é uma chance perdida",
    glyph: "×",
    color: "var(--move-miss)",
    onColor: "#fff",
    titleColor: "var(--move-miss)",
    showsBestMove: true,
    marked: true,
  },
  Blunder: {
    label: "Capivarada",
    sentence: "é uma capivarada",
    glyph: "??",
    color: "var(--move-blunder)",
    onColor: "#fff",
    titleColor: "var(--color-text-danger)",
    showsBestMove: true,
    marked: true,
  },
};
