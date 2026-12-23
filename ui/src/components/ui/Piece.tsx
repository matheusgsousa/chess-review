import bB from "../../assets/pieces/bB.svg";
import bK from "../../assets/pieces/bK.svg";
import bN from "../../assets/pieces/bN.svg";
import bP from "../../assets/pieces/bP.svg";
import bQ from "../../assets/pieces/bQ.svg";
import bR from "../../assets/pieces/bR.svg";
import wB from "../../assets/pieces/wB.svg";
import wK from "../../assets/pieces/wK.svg";
import wN from "../../assets/pieces/wN.svg";
import wP from "../../assets/pieces/wP.svg";
import wQ from "../../assets/pieces/wQ.svg";
import wR from "../../assets/pieces/wR.svg";
import type { PieceCode } from "../../lib/chess";

const IMAGES: Record<PieceCode, string> = {
  K: wK,
  Q: wQ,
  R: wR,
  B: wB,
  N: wN,
  P: wP,
  k: bK,
  q: bQ,
  r: bR,
  b: bB,
  n: bN,
  p: bP,
};

/** Peça desenhada, decorativa: quem a usa descreve a posição em texto. */
export function Piece({ code }: { code: PieceCode }) {
  return <img className="piece" src={IMAGES[code]} alt="" draggable={false} />;
}
