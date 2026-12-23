import type { MoveClass } from "../api/tauri";

export function errorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  return "Ocorreu um erro inesperado.";
}

export function formatClock(clockMs: number | null): string | null {
  if (clockMs === null || clockMs < 0) return null;
  const totalSeconds = Math.floor(clockMs / 1000);
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${minutes}:${seconds.toString().padStart(2, "0")}`;
}

export const MOVE_CLASS_LABEL: Record<MoveClass, string> = {
  Book: "Livro",
  Best: "Melhor",
  Excellent: "Excelente",
  Good: "Bom",
  Inaccuracy: "Imprecisão",
  Mistake: "Erro",
  Blunder: "Erro grave",
};

export const MOVE_CLASS_ICON: Record<MoveClass, string> = {
  Book: "📖",
  Best: "★",
  Excellent: "!",
  Good: "✓",
  Inaccuracy: "?!",
  Mistake: "?",
  Blunder: "??",
};
