import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";

const UPDATE_CHECK_TIMEOUT_MS = 10_000;

export type Color = "White" | "Black";

export type MoveClass =
  | "Forced"
  | "Book"
  | "Brilliant"
  | "Great"
  | "Best"
  | "Excellent"
  | "Good"
  | "Inaccuracy"
  | "Mistake"
  | "Miss"
  | "Blunder";

export interface PlyReview {
  class: MoveClass;
  ep_before: number;
  ep_after: number;
  white_ep_after: number;
  best_uci: string;
}

/** Avaliação sem depender de quem joga. */
export type PositionEval =
  /** Centipeões: positivo = brancas melhores. */
  | { kind: "cp"; cp: number }
  /** `moves` 0 = mate no tabuleiro. */
  | { kind: "mate"; winner: Color; moves: number };

export interface Opening {
  eco: string;
  name: string;
}

export interface PlyData {
  number: number;
  color: Color;
  san: string;
  uci: string;
  fen_before: string;
  fen_after: string;
  clock_ms: number | null;
  review: PlyReview | null;
  /** null se a partida não foi analisada. */
  eval_after: PositionEval | null;
  /** Melhor lance (SAN) na posição antes deste lance. */
  best_san: string | null;
}

export type UserResult = "win" | "loss" | "draw";

export type AnalysisStatus =
  | { status: "none" }
  | { status: "partial"; done: number; total: number }
  | { status: "complete"; accuracy_white: number; accuracy_black: number }
  | { status: "unsupported" };

export interface GameRow {
  id: number;
  white: string;
  black: string;
  white_elo: number | null;
  black_elo: number | null;
  result: string;
  date: string | null;
  time_control: string | null;
  user_color: Color | null;
  user_result: UserResult | null;
  opening: Opening | null;
  ply_count: number | null;
  analysis: AnalysisStatus;
}

export interface ImportReport {
  new_games: number;
  total_games: number;
  skipped_variants: number;
  skipped_unreadable: number;
}

export type SyncRange = "recent" | "full";

export type DashboardRange = "7d" | "30d" | "90d" | "all";

export interface AccuracyPoint {
  game_id: number;
  date: string;
  accuracy: number;
}

export interface MoveCounts {
  forced: number;
  book: number;
  brilliant: number;
  great: number;
  best: number;
  excellent: number;
  good: number;
  inaccuracy: number;
  mistake: number;
  miss: number;
  blunder: number;
}

export interface OpeningStat {
  name: string;
  eco: string;
  games: number;
  winrate: number | null;
  avg_accuracy: number | null;
}

export interface DashboardStats {
  has_user: boolean;
  full_sync_complete: boolean;
  total_games: number;
  analyzed_games: number;
  wins: number;
  draws: number;
  losses: number;
  winrate_white: number | null;
  games_white: number;
  winrate_black: number | null;
  games_black: number;
  avg_accuracy: number | null;
  accuracy_trend: AccuracyPoint[];
  move_distribution: MoveCounts;
  top_openings: OpeningStat[];
}

export interface SyncProgress {
  month: string;
  done: number;
  total: number;
  new_games: number;
}

export type Interruption =
  | { kind: "cancelled" }
  | { kind: "failed"; message: string };

export interface SyncReport {
  new_games: number;
  total_games: number;
  skipped_variants: number;
  skipped_unreadable: number;
  months_done: number;
  months_total: number;
  interrupted: Interruption | null;
  stale_secs: number | null;
}

export interface ReviewPayload {
  game_id: number;
  white: string;
  black: string;
  white_elo: number | null;
  black_elo: number | null;
  /** null sem usuário configurado ou se ele não jogou a partida. */
  user_color: Color | null;
  result: string;
  date: string | null;
  link: string | null;
  time_control: string | null;
  opening: Opening | null;
  analysed: boolean;
  has_multipv: boolean;
  accuracy_white: number | null;
  accuracy_black: number | null;
  /** null se a partida não foi analisada. */
  initial_eval: PositionEval | null;
  initial_fen: string;
  plies: PlyData[];
  /** PGN salvo, sem alteração. */
  pgn: string;
}

export interface Settings {
  stockfish_path: string;
  depth: number;
  threads: number;
  hash_mb: number;
  chesscom_user: string;
}

export interface EngineStatusDto {
  found: boolean;
  path: string | null;
  source: string;
  name: string | null;
  author: string | null;
  error: string | null;
}

export interface AnalysisProgress {
  game_id: number;
  done: number;
  total: number;
}

export interface Running {
  game_id: number;
  done: number;
  total: number;
}

export interface Failure {
  game_id: number;
  message: string;
}

export interface Batch {
  total: number;
  done: number;
  failed: Failure[];
}

export interface QueueSnapshot {
  revision: number;
  running: Running | null;
  queued: number[];
  batch: Batch | null;
  ms_per_position: number | null;
  stopped: string | null;
}

export type Outcome =
  | { kind: "finished" }
  | { kind: "cancelled" }
  | { kind: "failed"; message: string };

export interface Ended {
  game_id: number;
  outcome: Outcome;
}

export interface AnalysisQueueEvent {
  snapshot: QueueSnapshot;
  ended: Ended | null;
}

export function syncGames(range: SyncRange = "recent"): Promise<SyncReport> {
  return invoke<SyncReport>("sync_games", { range });
}

export function cancelSync(): Promise<void> {
  return invoke<void>("cancel_sync");
}

export function onSyncProgress(
  handler: (progress: SyncProgress) => void,
): Promise<UnlistenFn> {
  return listen<SyncProgress>("sync-progress", (event) => {
    handler(event.payload);
  });
}

export function importPgn(text: string): Promise<ImportReport> {
  return invoke<ImportReport>("import_pgn", { text });
}

export function importPgnFile(path: string): Promise<ImportReport> {
  return invoke<ImportReport>("import_pgn_file", { path });
}

export function listGames(): Promise<GameRow[]> {
  return invoke<GameRow[]>("list_games");
}

export function getDashboardStats(range: DashboardRange): Promise<DashboardStats> {
  return invoke<DashboardStats>("get_dashboard_stats", { range });
}

export function getReview(gameId: number): Promise<ReviewPayload> {
  return invoke<ReviewPayload>("get_review", { game_id: gameId });
}

export function enqueueAnalyses(gameIds: number[], urgent: boolean): Promise<void> {
  return invoke<void>("enqueue_analyses", { game_ids: gameIds, urgent });
}

export function reanalyseGame(gameId: number): Promise<void> {
  return invoke<void>("reanalyse_game", { game_id: gameId });
}

export function cancelAnalysis(gameId: number): Promise<void> {
  return invoke<void>("cancel_analysis", { game_id: gameId });
}

export function cancelAllAnalyses(): Promise<void> {
  return invoke<void>("cancel_all_analyses");
}

export function getAnalysisQueue(): Promise<QueueSnapshot> {
  return invoke<QueueSnapshot>("get_analysis_queue");
}

export function getSettings(): Promise<Settings> {
  return invoke<Settings>("get_settings");
}

export function saveSettings(settings: Settings): Promise<void> {
  return invoke<void>("save_settings", { settings });
}

export function probeEngine(path?: string | null): Promise<EngineStatusDto> {
  return invoke<EngineStatusDto>("probe_engine", { path: path ?? null });
}

export async function pickEngineExecutable(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "Selecionar executável do Stockfish",
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickPgnFile(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "Selecionar arquivo PGN",
    filters: [{ name: "PGN", extensions: ["pgn"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export function onAnalysisProgress(
  handler: (progress: AnalysisProgress) => void,
): Promise<UnlistenFn> {
  return listen<AnalysisProgress>("analysis-progress", (event) => {
    handler(event.payload);
  });
}

export function onAnalysisQueue(
  handler: (event: AnalysisQueueEvent) => void,
): Promise<UnlistenFn> {
  return listen<AnalysisQueueEvent>("analysis-queue", (event) => {
    handler(event.payload);
  });
}

export interface AppInfoDto {
  version: string;
  can_self_update: boolean;
}

export interface AvailableUpdate {
  version: string;
  notes: string | null;
  /** Ausentes quando `can_self_update` é false. */
  download?: (onProgress: (percent: number | null) => void) => Promise<void>;
  /**
   * Windows: o app encerra durante a chamada. Linux: chama relaunch() ao terminar.
   * Se a promessa resolve com o app ainda aberto, a atualização está instalada e
   * só falta fechar e abrir o app.
   */
  install?: () => Promise<void>;
}

export interface UpdateCheck {
  appInfo: AppInfoDto;
  update: AvailableUpdate | null;
}

export function getAppInfo(): Promise<AppInfoDto> {
  return invoke<AppInfoDto>("get_app_info");
}

/** Baixa o pacote e avisa a cada mudança na porcentagem (null = tamanho desconhecido). */
async function downloadWithProgress(
  update: Update,
  onProgress: (percent: number | null) => void,
): Promise<void> {
  let total = 0;
  let received = 0;
  let last: number | null | undefined;
  await update.download((event) => {
    if (event.event === "Finished") return;
    if (event.event === "Started") {
      total = event.data.contentLength ?? 0;
    } else {
      received += event.data.chunkLength;
    }
    const percent = total > 0 ? Math.min(100, Math.floor((received / total) * 100)) : null;
    if (percent !== last) {
      last = percent;
      onProgress(percent);
    }
  });
}

export async function checkForAppUpdate(): Promise<UpdateCheck> {
  const appInfo = await getAppInfo();
  if (appInfo.can_self_update) {
    const found = await check({ timeout: UPDATE_CHECK_TIMEOUT_MS });
    return {
      appInfo,
      update: found && {
        version: found.version,
        notes: found.body ?? null,
        download: (onProgress) => downloadWithProgress(found, onProgress),
        install: async () => {
          await found.install();
          try {
            await relaunch();
          } catch {
            // A versão nova já está gravada: falta só fechar e abrir o app.
          }
        },
      },
    };
  }
  const update = await invoke<AvailableUpdate | null>("check_remote_release");
  return { appInfo, update };
}

export function openReleasesPage(): Promise<void> {
  return invoke<void>("open_releases_page");
}

export function isAnalysisRunning(): Promise<boolean> {
  return invoke<boolean>("is_analysis_running");
}

/** Em sucesso, o app recusa novas análises até `allowAnalyses`. */
export function stopAnalyses(): Promise<void> {
  return invoke<void>("stop_analyses");
}

export function allowAnalyses(): Promise<void> {
  return invoke<void>("allow_analyses");
}
