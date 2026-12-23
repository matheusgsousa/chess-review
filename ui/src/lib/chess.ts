import type { Color, PlyData } from "../api/tauri";

export type PieceCode = "K" | "Q" | "R" | "B" | "N" | "P" | "k" | "q" | "r" | "b" | "n" | "p";
/** Peça em cada casa ocupada ("e4" → "P"). */
export type BoardMap = Readonly<Record<string, PieceCode | undefined>>;

export const INITIAL_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

const FILES = "abcdefgh";
const PIECE_VALUE = { q: 9, r: 5, b: 3, n: 3, p: 1, k: 0 };
const CAPTURE_ORDER = "qrbnp";

const kind = (piece: PieceCode) => piece.toLowerCase() as keyof typeof PIECE_VALUE;
export const pieceColor = (piece: PieceCode): Color =>
  piece === piece.toUpperCase() ? "White" : "Black";
export const sideToMove = (fen: string): Color =>
  fen.split(" ")[1] === "b" ? "Black" : "White";

export function parseFen(fen: string): BoardMap {
  const board: Record<string, PieceCode> = {};
  fen
    .split(" ")[0]
    .split("/")
    .forEach((row, index) => {
      let file = 0;
      for (const char of row) {
        if (/\d/.test(char)) {
          file += Number(char);
        } else {
          board[`${FILES[file]}${8 - index}`] = char as PieceCode;
          file++;
        }
      }
    });
  return board;
}

/** Casas na ordem em que aparecem na tela, da esquerda para a direita e de cima para baixo. */
export function squaresInView(flipped: boolean): string[] {
  const squares = [];
  for (let rank = 8; rank >= 1; rank--) {
    for (const file of FILES) squares.push(`${file}${rank}`);
  }
  return flipped ? squares.reverse() : squares;
}

function capturedBy({ fen_before, uci }: PlyData): PieceCode | null {
  const board = parseFen(fen_before);
  const [from, to] = [uci.slice(0, 2), uci.slice(2, 4)];
  const target = board[to];
  if (target) return target;
  const mover = board[from];
  // Um peão que muda de coluna para uma casa vazia toma en passant.
  if (mover && kind(mover) === "p" && from[0] !== to[0]) return mover === "P" ? "p" : "P";
  return null;
}

export interface Position {
  fen: string;
  /** Lance que levou à posição; null na inicial. */
  ply: PlyData | null;
  /** Peças que cada lado tomou, da dama ao peão. */
  captured: Record<Color, PieceCode[]>;
  /** Material no tabuleiro: positivo = brancas à frente. */
  advantage: number;
}

/** Posição depois de `count` meios-lances (0 = antes do primeiro). */
export function positionAt(
  plies: PlyData[],
  count: number,
  initialFen = INITIAL_FEN,
): Position {
  const ply = plies[count - 1] ?? null;
  const fen = ply?.fen_after ?? plies[0]?.fen_before ?? initialFen;

  const captured: Position["captured"] = { White: [], Black: [] };
  for (const played of plies.slice(0, count)) {
    const piece = capturedBy(played);
    if (piece) captured[played.color].push(piece);
  }
  for (const pieces of Object.values(captured)) {
    pieces.sort((a, b) => CAPTURE_ORDER.indexOf(kind(a)) - CAPTURE_ORDER.indexOf(kind(b)));
  }

  let advantage = 0;
  for (const piece of Object.values(parseFen(fen))) {
    if (piece) advantage += PIECE_VALUE[kind(piece)] * (pieceColor(piece) === "White" ? 1 : -1);
  }
  return { fen, ply, captured, advantage };
}

/**
 * Relógio de cada lado depois de `count` meios-lances. `initial` é o tempo base, se conhecido.
 * Uma partida sem relógio nos lances não mostra nenhum.
 */
export function clocksAt(
  plies: PlyData[],
  count: number,
  initial: number | null,
): Record<Color, number | null> {
  const base = plies.some((p) => p.clock_ms !== null) ? initial : null;
  const clocks: Record<Color, number | null> = { White: base, Black: base };
  for (const { color, clock_ms } of plies.slice(0, count)) {
    if (clock_ms !== null) clocks[color] = clock_ms;
  }
  return clocks;
}

/** Linha da tabela: número do lance e o meio-lance (a partir de 1) de cada lado. */
export interface MoveRow {
  number: number;
  White: number | null;
  Black: number | null;
}

export const moveNumber = (ply: PlyData) => Number(ply.fen_before.split(" ")[5]) || 1;

export function moveRows(plies: PlyData[]): MoveRow[] {
  const rows: MoveRow[] = [];
  plies.forEach((ply, index) => {
    const number = moveNumber(ply);
    let row = rows.at(-1);
    if (row?.number !== number) {
      row = { number, White: null, Black: null };
      rows.push(row);
    }
    row[ply.color] = index + 1;
  });
  return rows;
}
