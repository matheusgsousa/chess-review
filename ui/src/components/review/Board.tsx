import { memo } from "react";
import type { PlyData } from "../../api/tauri";
import { moveNumber, parseFen, sideToMove, squaresInView } from "../../lib/chess";
import { MOVE_CLASS } from "../../lib/moveClass";
import { ClassBadge } from "../ui/ClassBadge";
import { Piece } from "../ui/Piece";

interface BoardProps {
  fen: string;
  /** Lance que levou à posição; null na inicial. */
  ply: PlyData | null;
  flipped: boolean;
  /** Resultado da partida quando o tabuleiro está após o último lance. */
  gameEndResult?: string | null;
}

const SIDE = { White: "brancas", Black: "pretas" };

function describe(fen: string, ply: PlyData | null, gameEndResult?: string | null): string {
  const turn = gameEndResult
    ? gameEndResult === "*"
      ? "Fim dos lances"
      : `Fim da partida, ${gameEndResult}`
    : sideToMove(fen) === "White"
      ? "Brancas jogam"
      : "Pretas jogam";
  if (!ply) return `Tabuleiro: posição inicial. ${turn}.`;
  const move = `${moveNumber(ply)}. ${ply.san} das ${SIDE[ply.color]}`;
  const verdict = ply.review ? `, ${MOVE_CLASS[ply.review.class].label}` : "";
  return `Tabuleiro: ${move}${verdict}. ${turn}.`;
}

/** Tabuleiro quadrado que preenche a altura do contêiner; peças e textos escalam junto. */
export const Board = memo(function Board({ fen, ply, flipped, gameEndResult }: BoardProps) {
  const pieces = parseFen(fen);
  const squares = squaresInView(flipped);
  const from = ply?.uci.slice(0, 2);
  const to = ply?.uci.slice(2, 4);
  const moveClass = ply?.review?.class;
  const bestMove =
    ply?.review && MOVE_CLASS[ply.review.class].showsBestMove ? ply.review.best_uci : "";

  return (
    <div className="board" role="img" aria-label={describe(fen, ply, gameEndResult)}>
      <div className="board__grid" aria-hidden="true">
        {squares.map((square, index) => {
          const [file, rank] = square;
          const light = (file.charCodeAt(0) + Number(rank)) % 2 === 1;
          const piece = pieces[square];
          return (
            <div
              key={square}
              data-square={square}
              className={`square ${light ? "square--light" : "square--dark"}${
                square === from || square === to ? " square--highlight" : ""
              }`}
            >
              {index % 8 === 0 && <span className="square__rank">{rank}</span>}
              {index >= 56 && <span className="square__file">{file}</span>}
              {piece && <Piece code={piece} />}
              {square === to && moveClass && (
                <ClassBadge kind={moveClass} className="square__badge" />
              )}
            </div>
          );
        })}
      </div>
      {bestMove && <BestMoveArrow uci={bestMove} squares={squares} />}
    </div>
  );
});

/** Seta entre os centros das casas, num tabuleiro de 8×8 unidades. */
function BestMoveArrow({ uci, squares }: { uci: string; squares: string[] }) {
  const center = (square: string) => {
    const index = squares.indexOf(square);
    return { x: (index % 8) + 0.5, y: Math.floor(index / 8) + 0.5 };
  };
  const start = center(uci.slice(0, 2));
  const end = center(uci.slice(2, 4));
  const length = Math.hypot(end.x - start.x, end.y - start.y);
  const angle = (Math.atan2(end.y - start.y, end.x - start.x) * 180) / Math.PI;
  const [tail, neck, half, wing] = [0.3, length - 0.38, 0.09, 0.24];

  return (
    <svg
      className="board__arrow"
      viewBox="0 0 8 8"
      data-testid="best-move-arrow"
      aria-hidden="true"
    >
      <path
        transform={`translate(${start.x} ${start.y}) rotate(${angle})`}
        d={`M${tail} ${-half}H${neck}V${-wing}L${length} 0L${neck} ${wing}V${half}H${tail}Z`}
      />
    </svg>
  );
}
