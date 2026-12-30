import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "./api/tauri";
import { App } from "./App";

vi.mock("./api/tauri");

const settings: tauriApi.Settings = {
  stockfish_path: "",
  depth: 18,
  threads: 2,
  hash_mb: 128,
  chesscom_user: "",
};

function gameRow(id: number): tauriApi.GameRow {
  return {
    id,
    white: "JogadorA",
    black: `Oponente${id}`,
    white_elo: 1500,
    black_elo: 1490,
    result: "1-0",
    date: "2026.12.20",
    time_control: "600",
    user_color: null,
    user_result: null,
    opening: null,
    ply_count: 1,
    analysis: { status: "none" },
  };
}

function reviewOf(id: number): tauriApi.ReviewPayload {
  const {
    id: game_id,
    user_result: _ur,
    ply_count: _pc,
    analysis: _an,
    ...game
  } = gameRow(id);
  return {
    ...game,
    game_id,
    link: null,
    analysed: false,
    has_multipv: true,
    initial_eval: null,
    initial_fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    pgn: "",
    accuracy_white: null,
    accuracy_black: null,
    plies: [
      {
        number: 1,
        color: "White",
        san: "e4",
        uci: "e2e4",
        fen_before: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        fen_after: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
        clock_ms: null,
        review: null,
        eval_after: null,
        best_san: null,
      },
    ],
  };
}

function analysedReviewOf(id: number): tauriApi.ReviewPayload {
  return { ...reviewOf(id), analysed: true, accuracy_white: 91.5, accuracy_black: 80 };
}

describe("App", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date("2026-12-20T12:00:00Z"));
    vi.resetAllMocks();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("leva do convite da lista até o campo de usuário em Configurações", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.getSettings).mockResolvedValue({
      stockfish_path: "",
      depth: 18,
      threads: 2,
      hash_mb: 128,
      chesscom_user: "",
    });
    vi.mocked(tauriApi.listGames).mockResolvedValue([]);

    render(<App />);

    await user.click(await screen.findByRole("button", { name: "Abrir Configurações" }));

    expect(await screen.findByLabelText(/Usuário do chess\.com/i)).toBeInTheDocument();
  });

  describe("barra lateral", () => {
    const nav = () => screen.getByRole("navigation", { name: "Navegação principal" });
    const item = (name: string) => within(nav()).getByRole("button", { name });

    beforeEach(() => {
      vi.mocked(tauriApi.getSettings).mockResolvedValue(settings);
      vi.mocked(tauriApi.listGames).mockResolvedValue([gameRow(7), gameRow(8)]);
      vi.mocked(tauriApi.getReview).mockImplementation(async (id) => reviewOf(id));
      vi.mocked(tauriApi.onAnalysisQueue).mockResolvedValue(() => {});
      vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(() => {});
      vi.mocked(tauriApi.getAnalysisQueue).mockResolvedValue({
        revision: 0,
        running: null,
        queued: [],
        batch: null,
        ms_per_position: null,
        stopped: null,
      });
      vi.mocked(tauriApi.onSyncProgress).mockResolvedValue(() => {});
    });

    it("abre em Partidas e leva às quatro telas", async () => {
      const user = userEvent.setup();
      vi.mocked(tauriApi.getDashboardStats).mockResolvedValue({
        has_user: false,
        full_sync_complete: false,
        total_games: 0,
        analyzed_games: 0,
        wins: 0,
        draws: 0,
        losses: 0,
        winrate_white: null,
        games_white: 0,
        winrate_black: null,
        games_black: 0,
        avg_accuracy: null,
        accuracy_trend: [],
        move_distribution: {
          forced: 0,
          book: 0,
          brilliant: 0,
          great: 0,
          best: 0,
          excellent: 0,
          good: 0,
          inaccuracy: 0,
          mistake: 0,
          miss: 0,
          blunder: 0,
        },
        top_openings: [],
      });
      render(<App />);

      expect(await screen.findByRole("heading", { name: "Partidas" })).toBeInTheDocument();
      expect(within(nav()).getAllByRole("button")).toHaveLength(4);
      expect(item("Partidas")).toHaveAttribute("aria-current", "page");

      await user.click(item("Dashboard"));
      expect(await screen.findByRole("heading", { name: "Dashboard" })).toBeInTheDocument();
      expect(item("Dashboard")).toHaveAttribute("aria-current", "page");
      expect(tauriApi.getDashboardStats).toHaveBeenCalledWith("30d");

      await user.click(item("Configurações"));
      expect(await screen.findByRole("heading", { name: "Configurações" })).toBeInTheDocument();
      expect(item("Configurações")).toHaveAttribute("aria-current", "page");
      expect(item("Partidas")).not.toHaveAttribute("aria-current");
    });

    it("Dashboard inicia em 30d, troca para 90d/all e preserva o período ao voltar", async () => {
      const user = userEvent.setup();
      vi.mocked(tauriApi.getDashboardStats).mockResolvedValue({
        has_user: true,
        full_sync_complete: true,
        total_games: 2,
        analyzed_games: 0,
        wins: 1,
        draws: 0,
        losses: 1,
        winrate_white: 100,
        games_white: 1,
        winrate_black: 0,
        games_black: 1,
        avg_accuracy: null,
        accuracy_trend: [],
        move_distribution: {
          forced: 0,
          book: 0,
          brilliant: 0,
          great: 0,
          best: 0,
          excellent: 0,
          good: 0,
          inaccuracy: 0,
          mistake: 0,
          miss: 0,
          blunder: 0,
        },
        top_openings: [],
      });
      render(<App />);

      await user.click(item("Dashboard"));
      expect(await screen.findByRole("heading", { name: "Dashboard" })).toBeInTheDocument();
      expect(tauriApi.getDashboardStats).toHaveBeenLastCalledWith("30d");

      await user.click(screen.getByRole("button", { name: "90 dias" }));
      await waitFor(() => expect(tauriApi.getDashboardStats).toHaveBeenLastCalledWith("90d"));

      await user.click(screen.getByRole("button", { name: "Tudo" }));
      await waitFor(() => expect(tauriApi.getDashboardStats).toHaveBeenLastCalledWith("all"));

      await user.click(item("Partidas"));
      expect(await screen.findByRole("heading", { name: "Partidas" })).toBeInTheDocument();

      await user.click(item("Dashboard"));
      expect(await screen.findByRole("heading", { name: "Dashboard" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Tudo" })).toHaveAttribute("aria-pressed", "true");
      expect(tauriApi.getDashboardStats).toHaveBeenLastCalledWith("all");
    });

    it("sem partida revisada, a Revisão leva de volta a Partidas", async () => {
      const user = userEvent.setup();
      render(<App />);

      await user.click(item("Revisão"));
      expect(screen.getByText("Nenhuma partida selecionada")).toBeInTheDocument();
      expect(tauriApi.getReview).not.toHaveBeenCalled();

      await user.click(screen.getByRole("button", { name: "Ver partidas" }));
      expect(await screen.findByRole("heading", { name: "Partidas" })).toBeInTheDocument();
    });

    it("a Revisão abre a última partida revisada", async () => {
      const user = userEvent.setup();
      render(<App />);

      await user.click(await screen.findByRole("button", { name: /Oponente7/ }));
      await screen.findAllByText(/Oponente7/);
      await user.click(item("Partidas"));
      await user.click(await screen.findByRole("button", { name: /Oponente8/ }));
      await screen.findAllByText(/Oponente8/);
      await user.click(item("Configurações"));
      await user.click(item("Revisão"));

      expect((await screen.findAllByText(/Oponente8/)).length).toBeGreaterThan(0);
      expect(tauriApi.getReview).toHaveBeenLastCalledWith(8);
    });
  });

  describe("análise em andamento", () => {
    const nav = () => screen.getByRole("navigation", { name: "Navegação principal" });
    const goTo = (name: string) => userEvent.click(within(nav()).getByRole("button", { name }));
    const find = (name: string) => screen.findByRole("button", { name });
    let emitQueue: (event: tauriApi.AnalysisQueueEvent) => void;
    let emit: (progress: tauriApi.AnalysisProgress) => void;
    const emptySnapshot: tauriApi.QueueSnapshot = {
      revision: 0,
      running: null,
      queued: [],
      batch: null,
      ms_per_position: null,
      stopped: null,
    };

    beforeEach(() => {
      vi.mocked(tauriApi.getSettings).mockResolvedValue(settings);
      vi.mocked(tauriApi.listGames).mockResolvedValue([gameRow(7), gameRow(8)]);
      vi.mocked(tauriApi.getReview).mockImplementation(async (id) => reviewOf(id));
      vi.mocked(tauriApi.cancelAnalysis).mockResolvedValue();
      vi.mocked(tauriApi.enqueueAnalyses).mockResolvedValue();
      vi.mocked(tauriApi.getAnalysisQueue).mockResolvedValue(emptySnapshot);
      vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (handler) => {
        emitQueue = handler;
        return () => {};
      });
      vi.mocked(tauriApi.onAnalysisProgress).mockImplementation(async (handler) => {
        emit = handler;
        return () => {};
      });
    });

    async function startAnalysis() {
      render(<App />);
      await userEvent.click(await screen.findByRole("button", { name: /Oponente7/ }));
      await userEvent.click(await find("Analisar partida"));
      await find("Cancelar análise");
    }

    it("continua ao sair da Revisão e voltar, sem começar outra", async () => {
      await startAnalysis();
      await goTo("Partidas");
      act(() => {
        emitQueue({
          snapshot: { ...emptySnapshot, revision: 1, running: { game_id: 7, done: 0, total: 2 } },
          ended: null,
        });
        emit({ game_id: 7, done: 1, total: 2 });
      });
      await goTo("Revisão");

      expect(await screen.findByText(/1 \/ 2/)).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Analisar partida" })).not.toBeInTheDocument();
      expect(tauriApi.enqueueAnalyses).toHaveBeenCalledOnce();

      await userEvent.click(await find("Cancelar análise"));
      expect(tauriApi.cancelAnalysis).toHaveBeenCalledWith(7);
    });

    it("não aparece em outra partida", async () => {
      await startAnalysis();
      await goTo("Partidas");
      await userEvent.click(await screen.findByRole("button", { name: /Oponente8/ }));

      expect(await find("Analisar partida")).toBeInTheDocument();
      act(() => {
        emitQueue({
          snapshot: { ...emptySnapshot, revision: 1, running: { game_id: 7, done: 0, total: 2 } },
          ended: null,
        });
        emit({ game_id: 7, done: 1, total: 2 });
      });
      expect(screen.queryByText(/1 \/ 2/)).not.toBeInTheDocument();
    });

    it("concluída em outra tela, a Revisão já abre com o resultado", async () => {
      await startAnalysis();
      await goTo("Configurações");
      vi.mocked(tauriApi.getReview).mockImplementation(async (id) => analysedReviewOf(id));
      await act(async () =>
        emitQueue({
          snapshot: { ...emptySnapshot, revision: 1 },
          ended: { game_id: 7, outcome: { kind: "finished" } },
        }),
      );
      await goTo("Revisão");

      expect(await screen.findByText(/91[.,]5/)).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Analisar partida" })).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Cancelar análise" })).not.toBeInTheDocument();
    });

    it("concluída com a Revisão aberta, mostra o resultado", async () => {
      await startAnalysis();
      vi.mocked(tauriApi.getReview).mockImplementation(async (id) => analysedReviewOf(id));
      await act(async () =>
        emitQueue({
          snapshot: { ...emptySnapshot, revision: 1 },
          ended: { game_id: 7, outcome: { kind: "finished" } },
        }),
      );

      expect(await screen.findByText(/91[.,]5/)).toBeInTheDocument();
    });

    it("mostra a falha ao voltar, e ela some ao analisar de novo", async () => {
      await startAnalysis();
      await goTo("Partidas");
      await act(async () =>
        emitQueue({
          snapshot: { ...emptySnapshot, revision: 1 },
          ended: { game_id: 7, outcome: { kind: "failed", message: "motor encerrou" } },
        }),
      );
      await goTo("Revisão");

      expect(await screen.findByRole("alert")).toHaveTextContent("motor encerrou");
      await userEvent.click(await find("Analisar partida"));

      expect(await find("Cancelar análise")).toBeInTheDocument();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      expect(tauriApi.enqueueAnalyses).toHaveBeenCalledTimes(2);
    });

    it("se o cancelamento falhar, avisa e a análise continua", async () => {
      vi.mocked(tauriApi.cancelAnalysis).mockRejectedValue("indisponível");
      await startAnalysis();
      await userEvent.click(await find("Cancelar análise"));

      expect(await screen.findByRole("alert")).toHaveTextContent("indisponível");
      expect(await find("Cancelar análise")).toBeInTheDocument();
    });

    it("voltar da Revisão não sincroniza de novo e mudar o usuário em Configurações dispara nova sincronização", async () => {
      const user = userEvent.setup();
      vi.mocked(tauriApi.getSettings).mockResolvedValue({ ...settings, chesscom_user: "JogadorA" });
      vi.mocked(tauriApi.listGames).mockResolvedValue([gameRow(7), gameRow(8)]);
      vi.mocked(tauriApi.getReview).mockImplementation(async (id) => reviewOf(id));
      vi.mocked(tauriApi.onSyncProgress).mockResolvedValue(() => {});
      vi.mocked(tauriApi.onAnalysisQueue).mockResolvedValue(() => {});
      vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(() => {});
      vi.mocked(tauriApi.getAnalysisQueue).mockResolvedValue(emptySnapshot);
      vi.mocked(tauriApi.syncGames).mockResolvedValue({
        new_games: 0,
        total_games: 2,
        skipped_variants: 0,
        skipped_unreadable: 0,
        months_done: 1,
        months_total: 1,
        interrupted: null,
        stale_secs: null,
      });
      vi.mocked(tauriApi.saveSettings).mockResolvedValue();

      render(<App />);
      await waitFor(() => expect(tauriApi.syncGames).toHaveBeenCalledTimes(1));

      await user.click(await screen.findByRole("button", { name: /Oponente7/ }));
      await screen.findAllByText(/Oponente7/);
      await user.click(
        within(screen.getByRole("navigation", { name: "Navegação principal" })).getByRole(
          "button",
          { name: "Partidas" },
        ),
      );
      expect(await screen.findByRole("heading", { name: "Partidas" })).toBeInTheDocument();
      expect(tauriApi.syncGames).toHaveBeenCalledTimes(1);

      await user.click(
        within(screen.getByRole("navigation", { name: "Navegação principal" })).getByRole(
          "button",
          { name: "Configurações" },
        ),
      );
      const input = await screen.findByLabelText(/Usuário do chess\.com/i);
      await user.clear(input);
      await user.type(input, "JogadorB");
      await user.click(screen.getByRole("button", { name: "Salvar configurações" }));

      await waitFor(() => expect(tauriApi.syncGames).toHaveBeenCalledTimes(2));
    });

    it("preserva filtros ao ir para Revisão e voltar para Partidas", async () => {
      const user = userEvent.setup();
      vi.mocked(tauriApi.getSettings).mockResolvedValue({ ...settings, chesscom_user: "JogadorA" });
      vi.mocked(tauriApi.listGames).mockResolvedValue([
        { ...gameRow(7), user_color: "White", user_result: "win" },
        { ...gameRow(8), white: "Outro", black: "JogadorA", user_color: "Black", user_result: "loss" },
      ]);
      vi.mocked(tauriApi.getReview).mockImplementation(async (id) => reviewOf(id));
      vi.mocked(tauriApi.onSyncProgress).mockResolvedValue(() => {});
      vi.mocked(tauriApi.onAnalysisQueue).mockResolvedValue(() => {});
      vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(() => {});
      vi.mocked(tauriApi.getAnalysisQueue).mockResolvedValue(emptySnapshot);
      vi.mocked(tauriApi.syncGames).mockResolvedValue({
        new_games: 0,
        total_games: 2,
        skipped_variants: 0,
        skipped_unreadable: 0,
        months_done: 1,
        months_total: 1,
        interrupted: null,
        stale_secs: null,
      });

      render(<App />);
      await screen.findByText(/Oponente7/);

      await user.click(screen.getByRole("button", { name: "30 dias" }));
      expect(screen.getByRole("button", { name: "30 dias" })).toHaveAttribute("aria-pressed", "true");

      const search = screen.getByPlaceholderText(/Buscar por oponente/i);
      await user.type(search, "Oponente7");
      expect(screen.queryByText("Outro")).not.toBeInTheDocument();

      await user.click(screen.getByRole("button", { name: /Oponente7/ }));
      await screen.findAllByText(/Oponente7/);
      await user.click(
        within(screen.getByRole("navigation", { name: "Navegação principal" })).getByRole(
          "button",
          { name: "Partidas" },
        ),
      );

      expect(await screen.findByPlaceholderText(/Buscar por oponente/i)).toHaveValue("Oponente7");
      expect(screen.getByRole("button", { name: "30 dias" })).toHaveAttribute("aria-pressed", "true");
      expect(screen.queryByText("Outro")).not.toBeInTheDocument();
    });
  });

  describe("análises bloqueadas por uma atualização que a tela perdeu ao recarregar", () => {
    beforeEach(() => {
      vi.mocked(tauriApi.getSettings).mockResolvedValue({
        stockfish_path: "",
        depth: 18,
        threads: 2,
        hash_mb: 128,
        chesscom_user: "",
      });
      vi.mocked(tauriApi.listGames).mockResolvedValue([]);
      vi.mocked(tauriApi.allowAnalyses).mockResolvedValue();
    });

    it("são liberadas ao abrir, e não de novo ao trocar de tela", async () => {
      const user = userEvent.setup();
      render(<App />);
      await screen.findByRole("button", { name: "Abrir Configurações" });
      expect(tauriApi.allowAnalyses).toHaveBeenCalledOnce();

      await user.click(screen.getByRole("button", { name: "Configurações" }));
      await screen.findByLabelText(/Usuário do chess\.com/i);
      await user.click(screen.getByRole("button", { name: "Partidas" }));
      await screen.findByRole("button", { name: "Abrir Configurações" });

      expect(tauriApi.allowAnalyses).toHaveBeenCalledOnce();
    });

    it("em StrictMode, só são liberadas na montagem", async () => {
      const user = userEvent.setup();
      render(
        <StrictMode>
          <App />
        </StrictMode>,
      );
      await screen.findByRole("button", { name: "Abrir Configurações" });
      const callsOnMount = vi.mocked(tauriApi.allowAnalyses).mock.calls.length;
      expect(callsOnMount).toBeGreaterThan(0);

      await user.click(screen.getByRole("button", { name: "Configurações" }));
      await screen.findByLabelText(/Usuário do chess\.com/i);

      expect(tauriApi.allowAnalyses).toHaveBeenCalledTimes(callsOnMount);
    });

    it("uma falha ao liberar não aparece na tela", async () => {
      vi.mocked(tauriApi.allowAnalyses).mockRejectedValue("indisponível");
      render(<App />);
      await screen.findByRole("button", { name: "Abrir Configurações" });

      expect(tauriApi.allowAnalyses).toHaveBeenCalledOnce();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });
  });

  describe("atualização ao abrir", () => {
    const appInfo = { version: "0.2.0", can_self_update: false };
    const update = { version: "0.3.0", notes: null };

    beforeEach(() => {
      vi.mocked(tauriApi.getSettings).mockResolvedValue({
        stockfish_path: "",
        depth: 18,
        threads: 2,
        hash_mb: 128,
        chesscom_user: "",
      });
      vi.mocked(tauriApi.listGames).mockResolvedValue([]);
      vi.mocked(tauriApi.getAppInfo).mockResolvedValue(appInfo);
    });

    it("mostra o aviso quando há versão nova", async () => {
      vi.mocked(tauriApi.checkForAppUpdate).mockResolvedValue({ appInfo, update });

      render(<App />);

      expect(await screen.findByText("Nova versão v0.3.0 disponível")).toBeInTheDocument();
    });

    it("não mostra nada quando a verificação falha", async () => {
      vi.mocked(tauriApi.checkForAppUpdate).mockRejectedValue("sem rede");

      render(<App />);
      await screen.findByRole("button", { name: "Abrir Configurações" });

      expect(tauriApi.checkForAppUpdate).toHaveBeenCalledOnce();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      expect(screen.queryByText(/sem rede/)).not.toBeInTheDocument();
    });

    it("mostra o aviso no topo quando a verificação manual encontra a versão", async () => {
      const user = userEvent.setup();
      vi.mocked(tauriApi.checkForAppUpdate)
        .mockRejectedValueOnce("sem rede")
        .mockResolvedValue({ appInfo, update });

      render(<App />);
      await user.click(screen.getByRole("button", { name: "Configurações" }));
      await user.click(await screen.findByRole("button", { name: "Verificar atualizações" }));

      expect(await screen.findByRole("button", { name: "Abrir Releases" })).toBeInTheDocument();
    });

    describe("verificação manual com um aviso já na tela", () => {
      const selfInfo = { version: "0.2.0", can_self_update: true };
      const found = (version: string) => ({
        version,
        notes: null,
        download: vi.fn(() => new Promise<void>(() => {})),
        install: vi.fn(async () => {}),
      });

      async function openWith(first: ReturnType<typeof found>, second: ReturnType<typeof found>) {
        vi.mocked(tauriApi.isAnalysisRunning).mockResolvedValue(false);
        vi.mocked(tauriApi.checkForAppUpdate)
          .mockResolvedValueOnce({ appInfo: selfInfo, update: first })
          .mockResolvedValue({ appInfo: selfInfo, update: second });
        render(<App />);
        await screen.findByText(`Atualização disponível: v${first.version}`);
        await userEvent.click(screen.getByRole("button", { name: "Configurações" }));
      }

      const checkNow = async () =>
        userEvent.click(await screen.findByRole("button", { name: "Verificar atualizações" }));
      const updateNow = async () =>
        userEvent.click(await screen.findByRole("button", { name: "Atualizar agora" }));

      it("anuncia e baixa a versão mais nova encontrada", async () => {
        const [older, newer] = [found("0.3.0"), found("0.4.0")];
        await openWith(older, newer);

        await checkNow();
        expect(await screen.findByText("Atualização disponível: v0.4.0")).toBeInTheDocument();
        await updateNow();

        expect(await screen.findByText("Baixando atualização...")).toBeInTheDocument();
        expect(newer.download).toHaveBeenCalledOnce();
        expect(older.download).not.toHaveBeenCalled();
      });

      it("não troca a versão no meio de um download", async () => {
        const [older, newer] = [found("0.3.0"), found("0.4.0")];
        await openWith(older, newer);

        await updateNow();
        await screen.findByText("Baixando atualização...");
        await checkNow();
        await screen.findByText(/v0\.4\.0 encontrada/);

        expect(screen.getByText("Baixando atualização...")).toBeInTheDocument();
        expect(newer.download).not.toHaveBeenCalled();
      });
    });
  });

  describe("correções P9 Parte A e fila na lista", () => {
    const nav = () => screen.getByRole("navigation", { name: "Navegação principal" });
    const goTo = (name: string) => userEvent.click(within(nav()).getByRole("button", { name }));
    const emptySnapshot: tauriApi.QueueSnapshot = {
      revision: 0,
      running: null,
      queued: [],
      batch: null,
      ms_per_position: null,
      stopped: null,
    };
    const report: tauriApi.SyncReport = {
      new_games: 0,
      total_games: 0,
      skipped_variants: 0,
      skipped_unreadable: 0,
      months_done: 1,
      months_total: 1,
      interrupted: null,
      stale_secs: null,
    };

    beforeEach(() => {
      vi.mocked(tauriApi.getAppInfo).mockResolvedValue({ version: "0.3.0", can_self_update: false });
      vi.mocked(tauriApi.checkForAppUpdate).mockResolvedValue({
        appInfo: { version: "0.3.0", can_self_update: false },
        update: null,
      });
      vi.mocked(tauriApi.getSettings).mockResolvedValue({ ...settings, chesscom_user: "JogadorA" });
      vi.mocked(tauriApi.listGames).mockResolvedValue([gameRow(7), gameRow(8)]);
      vi.mocked(tauriApi.syncGames).mockResolvedValue(report);
      vi.mocked(tauriApi.cancelSync).mockResolvedValue();
      vi.mocked(tauriApi.onSyncProgress).mockResolvedValue(() => {});
      vi.mocked(tauriApi.onAnalysisQueue).mockResolvedValue(() => {});
      vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(() => {});
      vi.mocked(tauriApi.getAnalysisQueue).mockResolvedValue(emptySnapshot);
      vi.mocked(tauriApi.enqueueAnalyses).mockResolvedValue();
      vi.mocked(tauriApi.saveSettings).mockResolvedValue();
    });

    it("A troca de usuário durante a sincronização cancela a antiga e busca o novo depois", async () => {
      let finish!: (r: tauriApi.SyncReport) => void;
      vi.mocked(tauriApi.syncGames).mockImplementationOnce(() => new Promise((r) => { finish = r; }));
      render(<App />);
      await waitFor(() => expect(tauriApi.syncGames).toHaveBeenCalledTimes(1));

      await goTo("Configurações");
      const input = await screen.findByLabelText(/Usuário do chess\.com/i);
      await userEvent.clear(input);
      await userEvent.type(input, "JogadorB");
      vi.mocked(tauriApi.getSettings).mockResolvedValue({ ...settings, chesscom_user: "JogadorB" });
      await userEvent.click(screen.getByRole("button", { name: "Salvar configurações" }));
      await screen.findByText(/salvas com sucesso/);
      expect(tauriApi.cancelSync).toHaveBeenCalledOnce();

      await act(async () => finish({ ...report, interrupted: { kind: "cancelled" } }));
      await waitFor(() => expect(tauriApi.syncGames).toHaveBeenCalledTimes(2));
    });

    it("B falha da análise na linha aparece na lista", async () => {
      let emitQueue!: (e: tauriApi.AnalysisQueueEvent) => void;
      vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (h) => {
        emitQueue = h;
        return () => {};
      });
      render(<App />);
      await userEvent.click((await screen.findAllByRole("button", { name: "Analisar" }))[0]);
      await waitFor(() => expect(tauriApi.enqueueAnalyses).toHaveBeenCalledWith([7], true));

      act(() => {
        emitQueue({
          snapshot: { ...emptySnapshot, revision: 1 },
          ended: { game_id: 7, outcome: { kind: "failed", message: "Stockfish não encontrado" } },
        });
      });

      expect(await screen.findByRole("alert")).toHaveTextContent("Stockfish não encontrado");
    });

    it("C falha no meio recarrega a lista (parcial)", async () => {
      let emitQueue!: (e: tauriApi.AnalysisQueueEvent) => void;
      vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (h) => {
        emitQueue = h;
        return () => {};
      });
      render(<App />);
      await screen.findAllByRole("button", { name: "Analisar" });
      await waitFor(() => expect(tauriApi.listGames).toHaveBeenCalledTimes(2));

      vi.mocked(tauriApi.listGames).mockResolvedValue([
        { ...gameRow(7), analysis: { status: "partial", done: 5, total: 21 } },
        gameRow(8),
      ]);
      await userEvent.click(screen.getAllByRole("button", { name: "Analisar" })[0]);
      act(() => {
        emitQueue({
          snapshot: { ...emptySnapshot, revision: 1 },
          ended: { game_id: 7, outcome: { kind: "failed", message: "motor encerrou" } },
        });
      });

      expect(await screen.findByRole("button", { name: "Continuar" })).toBeInTheDocument();
    });

    it("D linha fora do filtro ao terminar: a lista recarrega", async () => {
      let emitQueue!: (e: tauriApi.AnalysisQueueEvent) => void;
      vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (h) => {
        emitQueue = h;
        return () => {};
      });
      render(<App />);
      await userEvent.click((await screen.findAllByRole("button", { name: "Analisar" }))[0]);
      const search = screen.getByPlaceholderText(/Buscar por oponente/);
      await userEvent.type(search, "Oponente8");

      vi.mocked(tauriApi.listGames).mockResolvedValue([
        { ...gameRow(7), analysis: { status: "complete", accuracy_white: 90, accuracy_black: 80 } },
        gameRow(8),
      ]);
      await act(async () => {
        emitQueue({
          snapshot: { ...emptySnapshot, revision: 1 },
          ended: { game_id: 7, outcome: { kind: "finished" } },
        });
      });

      await userEvent.clear(search);
      expect(await screen.findByRole("button", { name: /Revisar/ })).toBeInTheDocument();
    });

    it("E exibe o motivo do filtro desabilitado em texto visível ligado por aria-describedby", async () => {
      vi.mocked(tauriApi.listGames).mockResolvedValue([
        { ...gameRow(7), user_color: null, user_result: null },
      ]);

      render(<App />);
      await screen.findByText("Oponente7");

      const reasons = screen.getAllByText(/Nenhuma partida com o usuário configurado/);
      expect(reasons.length).toBeGreaterThan(0);

      const group = screen.getByRole("group", { name: "Cor" });
      const describedBy = group.getAttribute("aria-describedby");
      expect(describedBy).toBeTruthy();
      expect(document.getElementById(describedBy!)).toHaveTextContent(
        /Nenhuma partida com o usuário configurado/,
      );
    });

    it("H preserva Mostrar mais (> 100 linhas) e scrollTop ao ir à Revisão e voltar", async () => {
      vi.mocked(tauriApi.listGames).mockResolvedValue(
        Array.from({ length: 150 }, (_, i) => gameRow(i + 1)),
      );
      vi.mocked(tauriApi.getReview).mockRejectedValue("sem revisão");

      const { container } = render(<App />);
      await userEvent.click(await screen.findByRole("button", { name: "Mostrar mais" }));

      const page = () => container.querySelector(".page")!;
      act(() => {
        page().scrollTop = 700;
        page().dispatchEvent(new Event("scroll"));
      });

      await userEvent.click(screen.getByRole("button", { name: /Oponente150/ }));
      await userEvent.click(
        within(screen.getByRole("navigation")).getByRole("button", { name: "Partidas" }),
      );

      expect(await screen.findByRole("button", { name: /Oponente150/ })).toBeInTheDocument();
      expect(page().scrollTop).toBe(700);
    });

    it("I cancelar sincronização antes do primeiro mês não vira alerta de erro", async () => {
      vi.mocked(tauriApi.syncGames).mockResolvedValue({
        new_games: 0,
        total_games: 0,
        skipped_variants: 0,
        skipped_unreadable: 0,
        months_done: 0,
        months_total: 1,
        interrupted: { kind: "cancelled" },
        stale_secs: null,
      });

      render(<App />);
      await screen.findByText("Oponente7");
      await waitFor(() =>
        expect(screen.getByRole("button", { name: "Sincronizar" })).toBeEnabled(),
      );

      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });
  });
});
