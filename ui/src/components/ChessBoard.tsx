interface ChessBoardProps {
  fen: string;
  orientation: "white" | "black";
  lastMoveUci?: string | null;
  bestMoveUci?: string | null;
}

const PIECE_UNICODE: Record<string, string> = {
  K: "♔",
  Q: "♕",
  R: "♖",
  B: "♗",
  N: "♘",
  P: "♙",
  k: "♚",
  q: "♛",
  r: "♜",
  b: "♝",
  n: "♞",
  p: "♟",
};

function parseBoard(fen: string): (string | null)[][] {
  const placement = fen.split(" ")[0] ?? "";
  const ranks = placement.split("/");
  return Array.from({ length: 8 }, (_, r) => {
    const row: (string | null)[] = [];
    const rankStr = ranks[r] ?? "";
    for (const ch of rankStr) {
      const empty = Number(ch);
      if (Number.isInteger(empty) && empty >= 1 && empty <= 8) {
        for (let i = 0; i < empty; i++) row.push(null);
      } else {
        row.push(ch);
      }
    }
    while (row.length < 8) row.push(null);
    return row.slice(0, 8);
  });
}

function squareToCoords(
  square: string,
  orientation: "white" | "black",
): { x: number; y: number } | null {
  if (square.length < 2) return null;
  const file = square.charCodeAt(0) - "a".charCodeAt(0);
  const rank = Number(square[1]) - 1;
  if (file < 0 || file > 7 || rank < 0 || rank > 7) return null;
  const col = orientation === "white" ? file : 7 - file;
  const row = orientation === "white" ? 7 - rank : rank;
  return { x: col * 100 + 50, y: row * 100 + 50 };
}

function squareName(row: number, col: number, orientation: "white" | "black"): string {
  const file = orientation === "white" ? col : 7 - col;
  const rank = orientation === "white" ? 7 - row : row;
  return `${String.fromCharCode("a".charCodeAt(0) + file)}${rank + 1}`;
}

export function ChessBoard({
  fen,
  orientation,
  lastMoveUci,
  bestMoveUci,
}: ChessBoardProps) {
  const board = parseBoard(fen);
  const fromSq = lastMoveUci?.slice(0, 2) ?? null;
  const toSq = lastMoveUci?.slice(2, 4) ?? null;

  const arrowFrom = bestMoveUci ? squareToCoords(bestMoveUci.slice(0, 2), orientation) : null;
  const arrowTo = bestMoveUci ? squareToCoords(bestMoveUci.slice(2, 4), orientation) : null;

  const rows = Array.from({ length: 8 }, (_, i) => i);
  const cols = Array.from({ length: 8 }, (_, i) => i);

  return (
    <div className="board-wrapper" aria-label="Tabuleiro de xadrez">
      <div className="board-grid">
        {rows.map((displayRow) =>
          cols.map((displayCol) => {
            const boardRow = orientation === "white" ? displayRow : 7 - displayRow;
            const boardCol = orientation === "white" ? displayCol : 7 - displayCol;
            const piece = board[boardRow]?.[boardCol] ?? null;
            const sq = squareName(displayRow, displayCol, orientation);
            const isLight = (boardRow + boardCol) % 2 === 0;
            const isHighlighted = sq === fromSq || sq === toSq;
            return (
              <div
                key={sq}
                data-square={sq}
                className={`square ${isLight ? "square-light" : "square-dark"} ${
                  isHighlighted ? "square-last" : ""
                }`}
              >
                {piece && (
                  <span
                    className={`piece ${
                      piece === piece.toUpperCase() ? "piece-white" : "piece-black"
                    }`}
                  >
                    {PIECE_UNICODE[piece] ?? piece}
                  </span>
                )}
              </div>
            );
          }),
        )}
      </div>

      {arrowFrom && arrowTo && (
        <svg
          className="board-overlay"
          viewBox="0 0 800 800"
          data-testid="best-move-arrow"
          aria-label={`Melhor lance sugerido: ${bestMoveUci}`}
        >
          <defs>
            <marker
              id="arrowhead"
              markerWidth="6"
              markerHeight="6"
              refX="4"
              refY="3"
              orient="auto"
            >
              <polygon points="0 0, 6 3, 0 6" fill="#22c55e" />
            </marker>
          </defs>
          <line
            x1={arrowFrom.x}
            y1={arrowFrom.y}
            x2={arrowTo.x}
            y2={arrowTo.y}
            stroke="#22c55e"
            strokeWidth="16"
            strokeOpacity="0.85"
            markerEnd="url(#arrowhead)"
          />
        </svg>
      )}
    </div>
  );
}
