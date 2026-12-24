import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { GameRow, QueueSnapshot } from "../../api/tauri";
import { BatchBar } from "./BatchBar";

function game(id: number, analysis: GameRow["analysis"] = { status: "none" }): GameRow {
  return {
    id,
    white: "JogadorA",
    black: "JogadorB",
    white_elo: null,
    black_elo: null,
    result: "1-0",
    date: null,
    time_control: "600",
    user_color: null,
    user_result: null,
    opening: null,
    ply_count: 59, // 60 posições
    analysis,
  };
}

const active: QueueSnapshot = {
  revision: 1,
  running: { game_id: 1, done: 0, total: 0 },
  queued: [2],
  batch: { total: 2, done: 0, failed: [] },
  ms_per_position: 1000,
  stopped: null,
};

function bar(queue: QueueSnapshot, games: GameRow[]) {
  render(<BatchBar queue={queue} games={games} onCancelCurrent={() => {}} onCancelAll={() => {}} />);
  return screen.getByLabelText("Progresso da análise em lote");
}

describe("BatchBar", () => {
  it("antes da primeira posição, a partida atual já conta nas posições e no tempo", () => {
    const element = bar(active, [game(1, { status: "partial", done: 20, total: 60 }), game(2)]);
    expect(element).toHaveTextContent("20/60 posições");
    // 40 da atual + 60 da fila, a 1 s cada.
    expect(element).toHaveTextContent("Cerca de 2 min restantes");
  });

  it("lote interrompido diz o motivo uma vez só", () => {
    const failed = [1, 2, 3].map((game_id) => ({ game_id, message: "motor encerrou" }));
    const element = bar(
      {
        ...active,
        running: null,
        queued: [],
        batch: { total: 5, done: 0, failed },
        stopped: "3 falhas seguidas: motor encerrou",
      },
      [],
    );
    expect(element.textContent).toBe("Lote interrompido: 3 falhas seguidas: motor encerrou");
  });

  it("falhas iguais aparecem com a contagem e um motivo só", () => {
    const failed = [1, 2].map((game_id) => ({ game_id, message: "motor encerrou" }));
    const element = bar(
      { ...active, running: null, queued: [], batch: { total: 3, done: 1, failed } },
      [],
    );
    expect(element).toHaveTextContent("Lote concluído: 1 de 3 analisadas2 falhas: motor encerrou");
    expect(element.textContent?.match(/motor encerrou/g)).toHaveLength(1);
  });
});
