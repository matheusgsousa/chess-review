import type { DashboardRange } from "../api/tauri";

export const PERIOD_OPTIONS: { value: DashboardRange; label: string }[] = [
  { value: "7d", label: "7 dias" },
  { value: "30d", label: "30 dias" },
  { value: "90d", label: "90 dias" },
  { value: "all", label: "Tudo" },
];

const DAYS_BEFORE: Record<Exclude<DashboardRange, "all">, number> = {
  "7d": 6,
  "30d": 29,
  "90d": 89,
};

const BATCH_PHRASE: Record<DashboardRange, string> = {
  "7d": "dos últimos 7 dias",
  "30d": "dos últimos 30 dias",
  "90d": "dos últimos 90 dias",
  all: "de todas as datas",
};

const EMPTY_PERIOD_PHRASE: Record<Exclude<DashboardRange, "all">, string> = {
  "7d": "nos últimos 7 dias",
  "30d": "nos últimos 30 dias",
  "90d": "nos últimos 90 dias",
};

export function periodBatchPhrase(period: DashboardRange): string {
  return BATCH_PHRASE[period];
}

export function periodEmptyPhrase(period: Exclude<DashboardRange, "all">): string {
  return EMPTY_PERIOD_PHRASE[period];
}

/** Primeira data incluída, em AAAA.MM.DD (UTC); null em "all". */
export function periodStart(period: DashboardRange, now: Date): string | null {
  if (period === "all") return null;
  const start = new Date(
    Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() - DAYS_BEFORE[period]),
  );
  const year = start.getUTCFullYear();
  const month = String(start.getUTCMonth() + 1).padStart(2, "0");
  const day = String(start.getUTCDate()).padStart(2, "0");
  return `${year}.${month}.${day}`;
}
