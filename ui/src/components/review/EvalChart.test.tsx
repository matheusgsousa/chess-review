import { render } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { MoveClass, PlyData } from "../../api/tauri";
import { EvalChart } from "./EvalChart";

function makePly(index: number, kind: MoveClass): PlyData {
  return {
    number: index + 1,
    color: index % 2 === 0 ? "White" : "Black",
    san: "e4",
    uci: "e2e4",
    fen_before: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    fen_after: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
    clock_ms: null,
    review: {
      class: kind,
      ep_before: 0.5,
      ep_after: 0.5,
      white_ep_after: 0.5,
      best_uci: "e2e4",
    },
    eval_after: { kind: "cp", cp: 20 },
    best_san: "e4",
  };
}

describe("EvalChart", () => {
  it("marca Brilliant, Great, Mistake, Miss e Blunder no gráfico", () => {
    const classes: MoveClass[] = [
      "Forced",
      "Book",
      "Brilliant",
      "Great",
      "Best",
      "Excellent",
      "Good",
      "Inaccuracy",
      "Mistake",
      "Miss",
      "Blunder",
    ];
    const plies = classes.map((c, idx) => makePly(idx, c));
    const { container } = render(
      <EvalChart
        plies={plies}
        initialEval={{ kind: "cp", cp: 15 }}
        current={0}
        onSelect={vi.fn()}
      />,
    );

    const marks = container.querySelectorAll(".eval-chart__mark");
    expect(marks).toHaveLength(5);
  });
});
