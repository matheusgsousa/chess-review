import type { Color } from "../../api/tauri";
import type { PieceCode } from "../../lib/chess";
import { formatClock } from "../../lib/format";
import { Piece } from "../ui/Piece";

interface PlayerBarProps {
  color: Color;
  name: string;
  rating: number | null;
  isUser: boolean;
  /** Peças que este lado tomou. */
  captured: PieceCode[];
  /** Pontos de material à frente; 0 ou menos não aparece. */
  advantage: number;
  clockMs: number | null;
  isTurn: boolean;
}

export function PlayerBar({
  color,
  name,
  rating,
  isUser,
  captured,
  advantage,
  clockMs,
  isTurn,
}: PlayerBarProps) {
  const white = color === "White";
  const side = white ? "white" : "black";
  const clock = formatClock(clockMs);
  return (
    <div
      className="player-bar"
      role="group"
      aria-label={`Jogador das ${white ? "brancas" : "pretas"}`}
    >
      <div className={`player-bar__avatar player-bar__avatar--${side}`}>
        <Piece code={white ? "K" : "k"} />
      </div>
      <div className="player-bar__info">
        <div className="player-bar__name">
          <strong>{name}</strong>
          {rating !== null && <span className="muted">({rating})</span>}
          {isUser && <span className="tag">você</span>}
        </div>
        <div className="player-bar__material">
          {captured.length > 0 && (
            <span className={`player-bar__captured player-bar__captured--${side}`}>
              {captured.map((piece, index) => (
                <Piece key={index} code={piece} />
              ))}
            </span>
          )}
          {advantage > 0 && <span className="player-bar__advantage">+{advantage}</span>}
        </div>
      </div>
      {clock && (
        <div className={`clock clock--${side}${isTurn ? " clock--active" : ""}`}>{clock}</div>
      )}
    </div>
  );
}
