import { act, cleanup, render, screen } from "@testing-library/react";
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
  has_multipv: true,
  accuracy_white: 88.4,
  accuracy_black: 74.2,
  initial_eval: { kind: "cp", cp: 30 },
  initial_fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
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

const emptySnapshot: tauriApi.QueueSnapshot = {
  revision: 0,
  running: null,
  queued: [],
  batch: null,
  ms_per_position: null,
  stopped: null,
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
    vi.mocked(tauriApi.onAnalysisQueue).mockResolvedValue(() => {});
    vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(() => {});
    vi.mocked(tauriApi.getAnalysisQueue).mockResolvedValue(emptySnapshot);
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
    await userEvent.keyboard("{ArrowRight}");
    expect(board()).toHaveAccessibleName(
      "Tabuleiro: 1. e4 das brancas, Livro. Pretas jogam.",
    );

    await userEvent.keyboard("{End}");
    expect(board()).toHaveAccessibleName(
      "Tabuleiro: 2. Qh5 das brancas, Capivarada. Fim da partida, 1-0.",
    );
    expect(board().querySelector('[data-square="h5"] .class-badge')).toBeInTheDocument();
    expect(board().querySelectorAll(".class-badge")).toHaveLength(1);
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
    expect(board()).toHaveAccessibleName("Tabuleiro: posição inicial. Fim da partida, 1-0.");
  });

  it("usa initial_fen em partida montada sem lances e informa fim dos lances quando resultado é *", async () => {
    await openReview({
      ...unanalysedPayload,
      result: "*",
      initial_fen: "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1",
      plies: [],
    });

    expect(board().querySelectorAll("[data-square] img")).toHaveLength(3);
    expect(board()).toHaveAccessibleName("Tabuleiro: posição inicial. Fim dos lances.");
  });

  it("no fim da partida após o último lance, mostra o resultado no rótulo do tabuleiro", async () => {
    await openReview(analysedPayload);
    await userEvent.keyboard("{End}");

    expect(board()).toHaveAccessibleName("Tabuleiro: 2. Qh5 das brancas, Capivarada. Fim da partida, 1-0.");
  });
});

const card = () => screen.getByRole("region", { name: "Lance selecionado" });
const move = (name: string) => screen.getByRole("button", { name });

describe("Revisão: painel", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(tauriApi.onAnalysisQueue).mockResolvedValue(() => {});
    vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(() => {});
    vi.mocked(tauriApi.getAnalysisQueue).mockResolvedValue(emptySnapshot);
  });

  it("o cabeçalho traz abertura, ritmo, data e resultado", async () => {
    await openReview(analysedPayload);

    expect(screen.getByRole("heading", { name: "King's Pawn Game" })).toBeInTheDocument();
    expect(screen.getByText("Rápida 10 min · 20 dez 2026 · 1-0")).toBeInTheDocument();
  });

  it("sem abertura conhecida, o título é a dupla, e dados ausentes são omitidos", async () => {
    await openReview({ ...analysedPayload, opening: null, time_control: "-", date: "????.??.??" });

    expect(screen.getByRole("heading", { name: "JogadorA vs Adversario" })).toBeInTheDocument();
    expect(screen.getByText("1-0")).toBeInTheDocument();
  });

  it("o cartão descreve o lance, a avaliação, o que era melhor e as precisões", async () => {
    await openReview(analysedPayload);
    expect(card()).toHaveTextContent("Posição inicial");
    expect(card()).toHaveTextContent("+0.30");
    expect(card()).toHaveTextContent("Brancas88,4%");
    expect(card()).toHaveTextContent("Pretas74,2%");

    await userEvent.keyboard("{End}");
    expect(card()).toHaveTextContent("Qh5 é uma capivarada");
    expect(card()).toHaveTextContent("−2.40");
    expect(card()).toHaveTextContent("Melhor era Nf3");
    expect(screen.queryByText(/Erro grave/)).not.toBeInTheDocument();
  });

  it("não sugere outro lance quando o jogado é o melhor ou é de livro", async () => {
    await openReview(analysedPayload);

    await userEvent.keyboard("{ArrowRight}");
    expect(card()).toHaveTextContent("e4 é teoria (livro)");
    expect(card()).not.toHaveTextContent("Melhor era");
    await userEvent.keyboard("{ArrowRight}");
    expect(card()).toHaveTextContent("e5 é o melhor");
    expect(card()).not.toHaveTextContent("Melhor era");
  });

  it("mostra a seta só nos lances ruins", async () => {
    await openReview(analysedPayload);
    expect(screen.queryByTestId("best-move-arrow")).not.toBeInTheDocument();

    await userEvent.keyboard("{End}");
    expect(screen.getByTestId("best-move-arrow")).toBeInTheDocument();
    await userEvent.keyboard("{ArrowLeft}");
    expect(screen.queryByTestId("best-move-arrow")).not.toBeInTheDocument();
  });

  it("a tabela separa brancas e pretas, diz a classe e leva ao lance", async () => {
    await openReview(analysedPayload);

    expect(screen.getAllByRole("columnheader").map((h) => h.textContent)).toEqual([
      "Nº",
      "Brancas",
      "Pretas",
    ]);
    expect(screen.getByRole("row", { name: /^1\./ })).toContainElement(move("e5, Melhor"));

    await userEvent.click(move("Qh5, Capivarada"));
    expect(move("Qh5, Capivarada")).toHaveAttribute("aria-pressed", "true");
    expect(card()).toHaveTextContent("Qh5");
    expect(move("e4, Livro")).toHaveAttribute("aria-pressed", "false");
  });

  it("a tabela mantém o lance ativo visível quando a altura dela muda, e só então", async () => {
    let resize: (height: number) => void = () => {};
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(callback: ResizeObserverCallback) {
          resize = (height) =>
            callback([{ contentRect: { height } } as ResizeObserverEntry], this as ResizeObserver);
        }
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
    const reveal = vi.fn();
    Element.prototype.scrollIntoView = reveal;
    try {
      await openReview(analysedPayload);
      act(() => resize(200));
      await userEvent.keyboard("{End}");
      reveal.mockClear();

      act(() => resize(170));
      expect(reveal).toHaveBeenCalledOnce();
      expect(reveal.mock.contexts[0]).toBe(move("Qh5, Capivarada"));

      // Só a largura mudou: a rolagem feita pelo usuário fica como está.
      act(() => resize(170));
      expect(reveal).toHaveBeenCalledOnce();
    } finally {
      vi.unstubAllGlobals();
      Reflect.deleteProperty(Element.prototype, "scrollIntoView");
    }
  });

  it("o gráfico leva ao lance clicado, inclusive à posição inicial", async () => {
    await openReview(analysedPayload);

    await userEvent.click(screen.getByTestId("eval-point-2"));
    expect(card()).toHaveTextContent("e5 é o melhor");
    await userEvent.click(screen.getByTestId("eval-point-0"));
    expect(card()).toHaveTextContent("Posição inicial");
    expect(screen.queryByTestId("eval-point-4")).not.toBeInTheDocument();
  });

  it("os botões percorrem a partida e param nos extremos sem perder o foco", async () => {
    await openReview(analysedPayload);
    const next = screen.getByRole("button", { name: /Próximo lance/ });
    const previous = screen.getByRole("button", { name: /Lance anterior/ });
    expect(previous).toHaveAttribute("aria-disabled", "true");

    await userEvent.click(next);
    await userEvent.click(next);
    expect(card()).toHaveTextContent("e5 é o melhor");
    await userEvent.click(next);
    expect(next).toHaveAttribute("aria-disabled", "true");
    expect(next).toHaveFocus();
    await userEvent.click(next);
    expect(card()).toHaveTextContent("Qh5");

    await userEvent.click(previous);
    expect(card()).toHaveTextContent("e5 é o melhor");
    await userEvent.click(screen.getByRole("button", { name: /Início/ }));
    expect(card()).toHaveTextContent("Posição inicial");
    await userEvent.click(screen.getByRole("button", { name: /Fim/ }));
    expect(card()).toHaveTextContent("Qh5");
    await userEvent.keyboard("{Home}");
    expect(card()).toHaveTextContent("Posição inicial");
  });

  it("copia o PGN salvo e confirma", async () => {
    const user = userEvent.setup();
    await openReview(analysedPayload);

    await user.click(screen.getByRole("button", { name: "Copiar PGN" }));

    expect(await screen.findByText("Copiado")).toBeInTheDocument();
    expect(await navigator.clipboard.readText()).toBe(analysedPayload.pgn);
  });

  it("avisa quando não consegue copiar", async () => {
    const user = userEvent.setup();
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("sem permissão"));
    await openReview(analysedPayload);

    await user.click(screen.getByRole("button", { name: "Copiar PGN" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Não foi possível copiar o PGN: sem permissão",
    );
    expect(screen.queryByText("Copiado")).not.toBeInTheDocument();
  });

  it("erro ao carregar oferece voltar a Partidas", async () => {
    const onBack = vi.fn();
    vi.mocked(tauriApi.getReview).mockRejectedValue("partida 1 não encontrada");
    render(<ReviewScreen gameId={1} onBack={onBack} />, { wrapper: AnalysisProvider });

    expect(await screen.findByRole("alert")).toHaveTextContent("partida 1 não encontrada");
    await userEvent.click(screen.getByRole("button", { name: "Ver partidas" }));
    expect(onBack).toHaveBeenCalledOnce();
  });
});

describe("Revisão: análise", () => {
  let emitQueue: (e: tauriApi.AnalysisQueueEvent) => void;
  let emitProgress: (p: tauriApi.AnalysisProgress) => void;

  beforeEach(async () => {
    vi.resetAllMocks();
    vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (handler) => {
      emitQueue = handler;
      return () => {};
    });
    vi.mocked(tauriApi.onAnalysisProgress).mockImplementation(async (handler) => {
      emitProgress = handler;
      return () => {};
    });
    vi.mocked(tauriApi.getAnalysisQueue).mockResolvedValue(emptySnapshot);
    vi.mocked(tauriApi.enqueueAnalyses).mockResolvedValue();
    vi.mocked(tauriApi.cancelAnalysis).mockResolvedValue();
    await openReview(unanalysedPayload);
  });

  const analyse = () => userEvent.click(move("Analisar partida"));

  it("sem análise, o lugar do gráfico oferece analisar, sem inventar avaliação", () => {
    expect(move("Analisar partida")).toBeInTheDocument();
    expect(screen.queryByTestId("eval-point-0")).not.toBeInTheDocument();
    expect(evalBar()).toHaveAccessibleName("Avaliação indisponível");
    expect(card()).toHaveTextContent("—");
    expect(move("Qh5")).toBeInTheDocument();
  });

  it("mostra 'Na fila...' enquanto aguarda vez e permite cancelar", async () => {
    await analyse();
    expect(tauriApi.enqueueAnalyses).toHaveBeenCalledWith([1], true);
    expect(screen.getByRole("status")).toHaveTextContent("Na fila...");
    expect(move("Cancelar análise")).toBeInTheDocument();
  });

  it("mostra o progresso e permite cancelar", async () => {
    await analyse();
    act(() => {
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 1, running: { game_id: 1, done: 0, total: 4 } },
        ended: null,
      });
      emitProgress({ game_id: 1, done: 2, total: 4 });
    });
    expect(screen.getByRole("status")).toHaveTextContent("2 / 4");
    expect(screen.queryByRole("button", { name: "Analisar partida" })).not.toBeInTheDocument();

    await userEvent.click(move("Cancelar análise"));
    expect(tauriApi.cancelAnalysis).toHaveBeenCalledWith(1);
    act(() =>
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 2 },
        ended: { game_id: 1, outcome: { kind: "cancelled" } },
      }),
    );

    expect(
      await screen.findByText("Análise cancelada. O que já foi analisado está salvo."),
    ).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(move("Analisar partida")).toBeInTheDocument();
  });

  it("entre o fim da análise e a chegada do resultado, não oferece analisar", async () => {
    await analyse();
    let deliver: (review: tauriApi.ReviewPayload) => void = () => {};
    vi.mocked(tauriApi.getReview).mockImplementation(
      () => new Promise((resolve) => (deliver = resolve)),
    );
    await act(async () =>
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 1 },
        ended: { game_id: 1, outcome: { kind: "finished" } },
      }),
    );

    expect(screen.getByRole("status")).toHaveTextContent("Carregando o resultado...");
    expect(screen.queryByRole("button", { name: "Analisar partida" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cancelar análise" })).not.toBeInTheDocument();

    await act(async () => deliver(analysedPayload));
    expect(screen.getByTestId("eval-point-0")).toBeInTheDocument();
  });

  it("se o resultado não chegar, mostra o erro e deixa tentar de novo", async () => {
    await analyse();
    vi.mocked(tauriApi.getReview).mockRejectedValue("banco ocupado");
    await act(async () =>
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 1 },
        ended: { game_id: 1, outcome: { kind: "finished" } },
      }),
    );

    expect(await screen.findByRole("alert")).toHaveTextContent("banco ocupado");
    expect(move("Analisar partida")).toBeInTheDocument();
  });

  it("ao terminar, mantém o lance e a orientação", async () => {
    await userEvent.keyboard("{ArrowRight}{ArrowRight}f");
    await analyse();
    vi.mocked(tauriApi.getReview).mockResolvedValue(analysedPayload);
    await act(async () =>
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 1 },
        ended: { game_id: 1, outcome: { kind: "finished" } },
      }),
    );

    expect(await screen.findByTestId("eval-point-0")).toBeInTheDocument();
    expect(card()).toHaveTextContent("e5 é o melhor");
    expect(squares()[0]).toBe("h1");
  });

  it("exibe nota e botão Reanalisar quando analysed && !has_multipv e chama reanalyseGame", async () => {
    vi.mocked(tauriApi.reanalyseGame).mockResolvedValue();
    await openReview({ ...analysedPayload, has_multipv: false });

    expect(screen.getByText(/Análise sem 2ª linha/i)).toBeInTheDocument();
    const reanalyseBtn = move("Reanalisar");
    await userEvent.click(reanalyseBtn);

    expect(tauriApi.reanalyseGame).toHaveBeenCalledWith(1);
  });

  const reanalyseEnds = async (outcome: tauriApi.Outcome) => {
    vi.mocked(tauriApi.reanalyseGame).mockResolvedValue();
    await userEvent.click(move("Reanalisar"));
    await act(async () =>
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 1 },
        ended: { game_id: 1, outcome },
      }),
    );
  };

  it("reanálise que falha mostra o motivo e mantém a análise antiga e o botão", async () => {
    cleanup();
    await openReview({ ...analysedPayload, has_multipv: false });
    await reanalyseEnds({ kind: "failed", message: "Stockfish não encontrado" });

    expect(screen.getByRole("alert")).toHaveTextContent("Stockfish não encontrado");
    expect(screen.getByRole("alert")).toHaveTextContent("A análise anterior continua salva.");
    expect(screen.getByTestId("eval-point-0")).toBeInTheDocument();
    expect(move("Reanalisar")).toBeEnabled();
  });

  it("reanálise cancelada avisa que a análise antiga foi mantida", async () => {
    cleanup();
    await openReview({ ...analysedPayload, has_multipv: false });
    await reanalyseEnds({ kind: "cancelled" });

    expect(screen.getByRole("status")).toHaveTextContent(
      "Reanálise cancelada. A análise anterior continua salva.",
    );
    expect(move("Reanalisar")).toBeEnabled();
  });

  it("ao cancelar ou falhar, busca de novo o que está no banco", async () => {
    cleanup();
    await openReview({ ...analysedPayload, has_multipv: false });
    vi.mocked(tauriApi.getReview).mockResolvedValue(unanalysedPayload);

    await reanalyseEnds({ kind: "cancelled" });

    expect(await screen.findByRole("button", { name: "Analisar partida" })).toBeInTheDocument();
    expect(screen.queryByTestId("eval-point-0")).not.toBeInTheDocument();
  });

  it("não exibe botão Reanalisar quando has_multipv é verdadeiro", async () => {
    await openReview({ ...analysedPayload, has_multipv: true });

    expect(screen.queryByRole("button", { name: "Reanalisar" })).not.toBeInTheDocument();
  });
});
