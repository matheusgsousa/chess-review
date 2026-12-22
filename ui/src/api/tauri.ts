import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

export type Color = "White" | "Black";

export type MoveClass =
  | "Book"
  | "Best"
  | "Excellent"
  | "Good"
  | "Inaccuracy"
  | "Mistake"
  | "Blunder";

export interface PlyReview {
  class: MoveClass;
  ep_before: number;
  ep_after: number;
  white_ep_after: number;
  best_uci: string;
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
}

export interface GameRow {
  id: number;
  key: string;
  white: string;
  black: string;
  white_elo: number | null;
  black_elo: number | null;
  result: string;
  date: string | null;
  link: string | null;
  time_control: string | null;
  analysed: boolean;
}

export interface ImportReport {
  new_games: number;
  total_games: number;
}

export interface ReviewPayload {
  game_id: number;
  white: string;
  black: string;
  white_elo: number | null;
  black_elo: number | null;
  result: string;
  date: string | null;
  link: string | null;
  time_control: string | null;
  analysed: boolean;
  accuracy_white: number | null;
  accuracy_black: number | null;
  plies: PlyData[];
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

export function syncGames(): Promise<ImportReport> {
  return invoke<ImportReport>("sync_games");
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

export function getReview(gameId: number): Promise<ReviewPayload> {
  return invoke<ReviewPayload>("get_review", { game_id: gameId });
}

export function analyseGame(gameId: number): Promise<ReviewPayload> {
  return invoke<ReviewPayload>("analyse_game", { game_id: gameId });
}

export function cancelAnalysis(gameId: number): Promise<void> {
  return invoke<void>("cancel_analysis", { game_id: gameId });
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
