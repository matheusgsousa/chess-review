import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "../api/tauri";
import { AnalysisProvider } from "../lib/analysis";
import { ReviewScreen } from "./ReviewScreen";

vi.mock("../api/tauri");

const analysedPayload: tauriApi.ReviewPayload = {
  game_id: 1,
  white: "JogadorA",
  black: "Adversario",
  white_elo: 1520,
  black_elo: 1500,
  result: "1-0",
  date: "2026.12.20",
  link: null,
  time_control: "600",
  analysed: true,
  accuracy_white: 88.4,
  accuracy_black: 74.2,
  plies: [
    {
      number: 1,
      color: "White",
      san: "e4",
      uci: "e2e4",
      fen_before: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
      fen_after: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
      clock_ms: 599000,
      review: {
        class: "Book",
        ep_before: 0.55,
        ep_after: 0.55,
        white_ep_after: 0.55,
        best_uci: "e2e4",
      },
    },
    {
      number: 2,
      color: "Black",
      san: "e5",
      uci: "e7e5",
      fen_before: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
      fen_after: "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
      clock_ms: 595000,
      review: {
        class: "Best",
        ep_before: 0.45,
        ep_after: 0.45,
        white_ep_after: 0.55,
        best_uci: "e7e5",
      },
    },
    {
      number: 3,
      color: "White",
      san: "Qh5",
      uci: "d1h5",
      fen_before: "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
      fen_after: "rnbqkbnr/pppp1ppp/8/4p2Q/4P3/8/PPPP1PPP/RNB1KBNR b KQkq - 1 2",
      clock_ms: 590000,
      review: {
        class: "Blunder",
        ep_before: 0.55,
        ep_after: 0.25,
        white_ep_after: 0.25,
        best_uci: "g1f3",
      },
    },
  ],
};

const unanalysedPayload: tauriApi.ReviewPayload = {
  ...analysedPayload,
  analysed: false,
  accuracy_white: null,
  accuracy_black: null,
  plies: analysedPayload.plies.map((p) => ({ ...p, review: null })),
};

describe("ReviewScreen", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(tauriApi.getSettings).mockResolvedValue({
      stockfish_path: "/usr/games/stockfish",
      depth: 18,
      threads: 2,
      hash_mb: 128,
      chesscom_user: "JogadorA",
    });
    vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(() => {});
  });

  it("exibe precisão, classes em pt-BR, navegação por botões/teclado e seta de melhor lance", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.getReview).mockResolvedValueOnce(analysedPayload);

    render(<ReviewScreen gameId={1} onBack={() => {}} />, { wrapper: AnalysisProvider });

    await waitFor(() => {
      expect(screen.getByText(/88[.,]4%/)).toBeInTheDocument();
      expect(screen.getByText(/74[.,]2%/)).toBeInTheDocument();
    });

    expect(screen.getByText("Livro")).toBeInTheDocument();
    expect(screen.getByText("Melhor")).toBeInTheDocument();
    expect(screen.getByText("Erro grave")).toBeInTheDocument();
    expect(screen.getByText("9:59")).toBeInTheDocument();

    // Sem seta no início
    expect(screen.queryByTestId("best-move-arrow")).not.toBeInTheDocument();

    // Avança para o lance 3 (Erro grave) usando End
    await user.keyboard("{End}");
    expect(screen.getByTestId("best-move-arrow")).toBeInTheDocument();

    // Volta com ArrowLeft para o lance 2 (Melhor) — sem seta
    await user.keyboard("{ArrowLeft}");
    expect(screen.queryByTestId("best-move-arrow")).not.toBeInTheDocument();

    // Gráfico de avaliação permite clicar em ponto para navegar
    const point3 = screen.getByTestId("eval-point-2");
    await user.click(point3);
    expect(screen.getByTestId("best-move-arrow")).toBeInTheDocument();
  });

  it("inicia análise, atualiza progresso e permite cancelar", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.getReview).mockResolvedValueOnce(unanalysedPayload);

    let emitProgress: ((p: tauriApi.AnalysisProgress) => void) | undefined;
    vi.mocked(tauriApi.onAnalysisProgress).mockImplementation(async (cb) => {
      emitProgress = cb;
      return () => {};
    });

    let rejectAnalysis: ((err: Error) => void) | undefined;
    vi.mocked(tauriApi.analyseGame).mockImplementation(
      () =>
        new Promise((_, reject) => {
          rejectAnalysis = reject;
        }),
    );
    vi.mocked(tauriApi.cancelAnalysis).mockResolvedValueOnce();

    render(<ReviewScreen gameId={1} onBack={() => {}} />, { wrapper: AnalysisProvider });

    const btn = await screen.findByRole("button", { name: "Analisar partida" });
    await user.click(btn);

    act(() => {
      emitProgress?.({ game_id: 1, done: 2, total: 4 });
    });

    expect(screen.getByText(/2 \/ 4/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Cancelar análise" }));
    expect(tauriApi.cancelAnalysis).toHaveBeenCalledWith(1);

    act(() => {
      rejectAnalysis?.(new Error("análise cancelada"));
    });

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent(/cancelada/i);
    });
  });
});
