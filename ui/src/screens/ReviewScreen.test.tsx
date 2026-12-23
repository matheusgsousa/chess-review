import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "../api/tauri";
import whiteKing from "../assets/pieces/wK.svg";
import { AnalysisProvider } from "../lib/analysis";
import { ReviewScreen } from "./ReviewScreen";

vi.mock("../api/tauri");

const analysedPayload: tauriApi.ReviewPayload = {
  game_id: 1,
  white: "JogadorA",
  black: "Adversario",
  white_elo: 1520,
  black_elo: 1500,
  user_color: "White",
  result: "1-0",
  date: "2026.12.20",
  link: null,
  time_control: "600",
  opening: { eco: "C20", name: "King's Pawn Game" },
  analysed: true,
  accuracy_white: 88.4,
  accuracy_black: 74.2,
  initial_eval: { kind: "cp", cp: 30 },
  pgn: '[White "JogadorA"]\n\n1. e4 e5 2. Qh5 1-0\n',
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
      eval_after: { kind: "cp", cp: 35 },
      best_san: "e4",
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
      eval_after: { kind: "cp", cp: 26 },
      best_san: "e5",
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
      eval_after: { kind: "cp", cp: -240 },
      best_san: "Nf3",
    },
  ],
};

const unanalysedPayload: tauriApi.ReviewPayload = {
  ...analysedPayload,
  analysed: false,
  accuracy_white: null,
  accuracy_black: null,
  initial_eval: null,
  plies: analysedPayload.plies.map((p) => ({ ...p, review: null, eval_after: null, best_san: null })),
};

async function openReview(payload: tauriApi.ReviewPayload) {
  vi.mocked(tauriApi.getReview).mockResolvedValue(payload);
  render(<ReviewScreen gameId={1} onBack={() => {}} />, { wrapper: AnalysisProvider });
  await screen.findByRole("img", { name: /^Tabuleiro/ });
}

const board = () => screen.getByRole("img", { name: /^Tabuleiro/ });
/** Casas na ordem da tela: a primeira é a de cima, à esquerda. */
const squares = () =>
  [...board().querySelectorAll("[data-square]")].map((s) => s.getAttribute("data-square"));
const player = (side: "brancas" | "pretas") =>
  screen.getByRole("group", { name: `Jogador das ${side}` });
const evalBar = () => screen.getByRole("img", { name: /^Avaliação/ });

describe("Revisão: tabuleiro e jogadores", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(() => {});
  });

  it("abre na posição inicial, com as peças desenhadas", async () => {
    await openReview(analysedPayload);

    expect(board()).toHaveAccessibleName("Tabuleiro: posição inicial. Brancas jogam.");
    expect(board().querySelectorAll("[data-square] img")).toHaveLength(32);
    expect(board().querySelector('[data-square="e1"] img')).toHaveAttribute(
      "src",
      whiteKing,
    );
    expect(evalBar()).toHaveAccessibleName("Avaliação +0.30");
    // Num tabuleiro certo, a1 e h8 são escuras e h1 é clara.
    expect(board().querySelector('[data-square="a1"]')).toHaveClass("square--dark");
    expect(board().querySelector('[data-square="h8"]')).toHaveClass("square--dark");
    expect(board().querySelector('[data-square="h1"]')).toHaveClass("square--light");
  });

  it("descreve o lance e mostra a classe na casa de destino", async () => {
    await openReview(analysedPayload);
    await userEvent.keyboard("{End}");

    expect(board()).toHaveAccessibleName(
      "Tabuleiro: 2. Qh5 das brancas, Capivara. Pretas jogam.",
    );
    expect(board().querySelector('[data-square="h5"]')).toHaveTextContent("??");
    expect(evalBar()).toHaveAccessibleName("Avaliação −2.40");
  });

  it("nas pretas do usuário, abre invertido e com \"você\" embaixo", async () => {
    await openReview({ ...analysedPayload, user_color: "Black" });

    expect(squares()[0]).toBe("h1");
    expect(player("pretas")).toHaveTextContent("você");
    expect(player("brancas")).not.toHaveTextContent("você");
    expect(
      player("brancas").compareDocumentPosition(player("pretas")) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
  });

  it("sem o usuário na partida, as brancas ficam embaixo e ninguém é \"você\"", async () => {
    await openReview({ ...analysedPayload, user_color: null });

    expect(squares()[0]).toBe("a8");
    expect(screen.queryByText("você")).not.toBeInTheDocument();
  });

  it("inverte pelo botão e pela tecla F, mas não com Ctrl+F", async () => {
    await openReview(analysedPayload);

    await userEvent.keyboard("f");
    expect(squares()[0]).toBe("h1");
    await userEvent.keyboard("{Control>}f{/Control}");
    expect(squares()[0]).toBe("h1");
    await userEvent.click(screen.getByRole("button", { name: /Inverter tabuleiro/ }));
    expect(squares()[0]).toBe("a8");
  });

  it("mostra rating e relógio de cada lado no lance atual", async () => {
    await openReview(analysedPayload);
    expect(player("brancas")).toHaveTextContent("JogadorA(1520)");
    expect(player("brancas")).toHaveTextContent("10:00");

    await userEvent.keyboard("{ArrowRight}{ArrowRight}");
    expect(player("brancas")).toHaveTextContent("9:59");
    expect(player("pretas")).toHaveTextContent("9:55");
  });

  it("mostra as capturas e a vantagem de material", async () => {
    const [first] = analysedPayload.plies;
    await openReview({
      ...analysedPayload,
      plies: [
        {
          ...first,
          san: "exd5",
          uci: "e4d5",
          fen_before: "4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1",
          fen_after: "4k3/8/8/3P4/8/8/8/4K3 b - - 0 1",
        },
      ],
    });
    await userEvent.keyboard("{End}");

    expect(player("brancas")).toHaveTextContent("+1");
    expect(player("brancas").querySelectorAll(".player-bar__captured img")).toHaveLength(1);
    expect(player("pretas")).not.toHaveTextContent("+1");
  });

  it("sem lances, mostra a posição inicial e não oferece análise", async () => {
    await openReview({ ...unanalysedPayload, plies: [] });

    expect(board().querySelectorAll("[data-square] img")).toHaveLength(32);
    expect(screen.queryByRole("button", { name: "Analisar partida" })).not.toBeInTheDocument();
  });
});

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
    expect(screen.getByText("Capivara")).toBeInTheDocument();

    // Sem seta no início
    expect(screen.queryByTestId("best-move-arrow")).not.toBeInTheDocument();

    // Avança para o lance 3 (Erro grave) usando End
    await user.keyboard("{End}");
    expect(screen.getByTestId("best-move-arrow")).toBeInTheDocument();

    // Volta com ArrowLeft para o lance 2 (Melhor) — sem seta
    await user.keyboard("{ArrowLeft}");
    expect(screen.queryByTestId("best-move-arrow")).not.toBeInTheDocument();

    // Gráfico de avaliação permite clicar em ponto para navegar
    const point3 = screen.getByTestId("eval-point-3");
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
