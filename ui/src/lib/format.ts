import type { PositionEval } from "../api/tauri";

export function errorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  return "Ocorreu um erro inesperado.";
}

const MINUS = "−";
/** A barra e o gráfico saturam nesta vantagem, em peões. */
const EVAL_LIMIT = 5;

/** "+0.26", "−2.40", "0.00", "M3", "−M2" ou "Mate"; "—" sem avaliação. */
export function formatEval(value: PositionEval | null): string {
  if (!value) return "—";
  if (value.kind === "mate") {
    if (value.moves === 0) return "Mate";
    return `${value.winner === "Black" ? MINUS : ""}M${value.moves}`;
  }
  const sign = value.cp > 0 ? "+" : value.cp < 0 ? MINUS : "";
  return `${sign}${(Math.abs(value.cp) / 100).toFixed(2)}`;
}

/** Versão sem sinal para a barra, onde a posição do texto mostra quem está melhor. */
export function formatEvalShort(value: PositionEval | null): string {
  if (!value) return "";
  if (value.kind === "mate") return value.moves === 0 ? "#" : `M${value.moves}`;
  return (Math.abs(value.cp) / 100).toFixed(1);
}

/** De −1 (pretas ganhando) a 1 (brancas ganhando). */
export function evalLevel(value: PositionEval | null): number {
  if (!value) return 0;
  if (value.kind === "mate") return value.winner === "White" ? 1 : -1;
  return Math.max(-1, Math.min(1, value.cp / 100 / EVAL_LIMIT));
}

/** Porcentagem da barra que é das brancas. Só o mate a preenche por inteiro. */
export function whiteShare(value: PositionEval | null): number {
  const level = evalLevel(value);
  return 50 + level * (value?.kind === "mate" ? 50 : 45);
}

const oneDecimal = new Intl.NumberFormat("pt-BR", {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
});

export function formatAccuracy(value: number | null): string {
  return value === null ? "—" : `${oneDecimal.format(value)}%`;
}

export function formatPercent(value: number | null): string {
  return value === null ? "—" : `${oneDecimal.format(value)}%`;
}

export function formatClock(clockMs: number | null): string | null {
  if (clockMs === null || clockMs < 0) return null;
  const total = Math.floor(clockMs / 1000);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const two = (n: number) => n.toString().padStart(2, "0");
  return hours > 0
    ? `${hours}:${two(minutes)}:${two(total % 60)}`
    : `${minutes}:${two(total % 60)}`;
}

const MONTHS = "jan fev mar abr mai jun jul ago set out nov dez".split(" ");

/** Data do PGN ("2026.12.01" → "1 dez 2026"), sem fuso; null se incompleta. */
export function formatDate(date: string | null): string | null {
  const [, year, month, day] = /^(\d{4})\.(\d{2})\.(\d{2})$/.exec(date ?? "") ?? [];
  const monthName = MONTHS[Number(month) - 1];
  return monthName ? `${Number(day)} ${monthName} ${year}` : null;
}

function parseClockControl(timeControl: string | null) {
  const [, base, increment] = /^(\d+)(?:\+(\d+))?$/.exec(timeControl ?? "") ?? [];
  return Number(base) > 0 ? { base: Number(base), increment: Number(increment ?? 0) } : null;
}

/** Tempo com que cada lado começa; null se o ritmo não disser. */
export function initialClockMs(timeControl: string | null): number | null {
  const control = parseClockControl(timeControl);
  return control && control.base * 1000;
}

/** TimeControl do PGN em texto ("600" → "Rápida 10 min"); null se ausente. */
export function formatTimeControl(timeControl: string | null): string | null {
  if (!timeControl || timeControl === "-" || timeControl === "?") return null;

  const perMove = Number(/^1\/(\d+)$/.exec(timeControl)?.[1]);
  const days = perMove / 86_400;
  if (days >= 1 && Number.isInteger(days)) return `Diária ${days} ${days === 1 ? "dia" : "dias"}`;

  const control = parseClockControl(timeControl);
  if (!control) return timeControl;
  const { base, increment } = control;
  // Duração estimada para 40 lances, como no chess.com.
  const estimate = base + 40 * increment;
  const category =
    estimate < 180 ? "Bullet" : estimate < 600 ? "Blitz" : estimate < 3600 ? "Rápida" : "Clássica";
  const inSeconds = base < 60;
  const amount = inSeconds ? `${base} s` : (base / 60).toLocaleString("pt-BR");
  if (increment > 0) return `${category} ${amount}|${increment}`;
  return `${category} ${amount}${inSeconds ? "" : " min"}`;
}
