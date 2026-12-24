import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { MoveClass, PlyData } from "../../api/tauri";
import { MoveCard } from "./MoveCard";

function plyWithClass(kind: MoveClass, bestSan: string | null = "Nf3"): PlyData {
  return {
    number: 1,
    color: "White",
    san: "Qh5",
    uci: "d1h5",
    fen_before: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    fen_after: "rnbqkbnr/pppppppp/8/7Q/8/8/PPPP1PPP/RNB1KBNR b KQkq - 0 1",
    clock_ms: null,
    review: {
      class: kind,
      ep_before: 0.5,
      ep_after: 0.5,
      white_ep_after: 0.5,
      best_uci: "g1f3",
    },
    eval_after: { kind: "cp", cp: 20 },
    best_san: bestSan,
  };
}

describe("MoveCard", () => {
  it.each<MoveClass>(["Brilliant", "Great", "Best", "Book", "Forced", "Excellent", "Good"])(
    "oculta 'Melhor era ...' para %s mesmo com best_san presente",
    (kind) => {
      render(
        <MoveCard
          ply={plyWithClass(kind, "Nf3")}
          value={{ kind: "cp", cp: 20 }}
          accuracyWhite={90}
          accuracyBlack={88}
        />,
      );
      expect(screen.queryByText(/Melhor era/i)).not.toBeInTheDocument();
    },
  );

  it.each<MoveClass>(["Inaccuracy", "Mistake", "Miss", "Blunder"])(
    "exibe 'Melhor era ...' para %s quando best_san está presente",
    (kind) => {
      render(
        <MoveCard
          ply={plyWithClass(kind, "Nf3")}
          value={{ kind: "cp", cp: -100 }}
          accuracyWhite={70}
          accuracyBlack={90}
        />,
      );
      expect(screen.getByText(/Melhor era/)).toHaveTextContent("Melhor era Nf3");
    },
  );
});
