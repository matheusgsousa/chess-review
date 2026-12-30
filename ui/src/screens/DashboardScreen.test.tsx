import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "../api/tauri";
import { AnalysisProvider } from "../lib/analysis";
import { SyncProvider } from "../lib/sync";
import { DashboardScreen } from "./DashboardScreen";

vi.mock("../api/tauri");

const emptySnapshot: tauriApi.QueueSnapshot = {
  revision: 0,
  running: null,
  queued: [],
  batch: null,
  ms_per_position: null,
  stopped: null,
};

function statsFixture(overrides: Partial<tauriApi.DashboardStats> = {}): tauriApi.DashboardStats {
  return {
    has_user: true,
    full_sync_complete: true,
    total_games: 10,
    analyzed_games: 4,
    wins: 6,
    draws: 1,
    losses: 3,
    winrate_white: 75.0,
    games_white: 4,
    winrate_black: 50.0,
    games_black: 6,
    avg_accuracy: 84.5,
    accuracy_trend: [
      { game_id: 101, date: "2026.12.10", accuracy: 81.2 },
      { game_id: 102, date: "2026.12.12", accuracy: 87.8 },
    ],
    move_distribution: {
      forced: 2,
      book: 12,
      brilliant: 1,
      great: 3,
      best: 40,
      excellent: 20,
      good: 15,
      inaccuracy: 5,
      mistake: 2,
      miss: 1,
      blunder: 1,
    },
    top_openings: [
      { name: "Sicilian Defense", eco: "B20", games: 5, winrate: 60.0, avg_accuracy: 86.4 },
      { name: "French Defense", eco: "C00", games: 3, winrate: 33.3, avg_accuracy: null },
    ],
    ...overrides,
  };
}

function renderDashboard(
  props: Partial<React.ComponentProps<typeof DashboardScreen>> = {},
) {
  const onRangeChange = props.onRangeChange ?? vi.fn();
  const onOpenGame = props.onOpenGame ?? vi.fn();
  const onOpenGames = props.onOpenGames ?? vi.fn();
  const onOpenSettings = props.onOpenSettings ?? vi.fn();

  return {
    onRangeChange,
    onOpenGame,
    onOpenGames,
    onOpenSettings,
    ...render(
      <SyncProvider>
        <AnalysisProvider>
          <DashboardScreen
            range={props.range ?? "30d"}
            onRangeChange={onRangeChange}
            onOpenGame={onOpenGame}
            onOpenGames={onOpenGames}
            onOpenSettings={onOpenSettings}
          />
        </AnalysisProvider>
      </SyncProvider>,
    ),
  };
}

describe("DashboardScreen", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(tauriApi.getSettings).mockResolvedValue({
      stockfish_path: "",
      depth: 18,
      threads: 2,
      hash_mb: 128,
      chesscom_user: "",
    });
    vi.mocked(tauriApi.onSyncProgress).mockResolvedValue(() => {});
    vi.mocked(tauriApi.onAnalysisQueue).mockResolvedValue(() => {});
    vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(() => {});
    vi.mocked(tauriApi.getAnalysisQueue).mockResolvedValue(emptySnapshot);
  });

  it("sem usuário configurado, exibe convite sem KPIs zerados e leva a Configurações", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.getDashboardStats).mockResolvedValue(
      statsFixture({ has_user: false, total_games: 0 }),
    );
    const { onOpenSettings } = renderDashboard();

    const btn = await screen.findByRole("button", { name: "Abrir Configurações" });
    expect(screen.queryByText("Total de partidas")).not.toBeInTheDocument();
    expect(screen.queryByText("Winrate geral")).not.toBeInTheDocument();

    await user.click(btn);
    expect(onOpenSettings).toHaveBeenCalledOnce();
  });

  it("exibe travessão quando há 0 partidas decididas e 0 analisadas", async () => {
    vi.mocked(tauriApi.getDashboardStats).mockResolvedValue(
      statsFixture({
        total_games: 2,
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
        top_openings: [
          { name: "Italian Game", eco: "C50", games: 2, winrate: null, avg_accuracy: null },
        ],
      }),
    );

    renderDashboard();

    expect(await screen.findByText("Total de partidas")).toBeInTheDocument();
    expect(screen.getAllByText("0 analisadas")).toHaveLength(2);
    expect(screen.getByText("Analise ao menos duas partidas para ver a evolução.")).toBeInTheDocument();
    expect(screen.getByText("Nenhuma partida analisada no período.")).toBeInTheDocument();
    expect(screen.queryByText("0,0%")).not.toBeInTheDocument();
    expect(screen.getAllByText("—").length).toBeGreaterThanOrEqual(4);
  });

  it("exibe aviso de histórico incompleto apenas em Tudo quando full_sync_complete é false", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.getDashboardStats).mockResolvedValue(
      statsFixture({ full_sync_complete: false }),
    );

    const { rerender, onOpenGames } = renderDashboard({ range: "30d" });
    await screen.findByText("Total de partidas");
    expect(screen.queryByRole("button", { name: "Ir para Partidas" })).not.toBeInTheDocument();

    rerender(
      <SyncProvider>
        <AnalysisProvider>
          <DashboardScreen
            range="all"
            onRangeChange={vi.fn()}
            onOpenGame={vi.fn()}
            onOpenGames={onOpenGames}
            onOpenSettings={vi.fn()}
          />
        </AnalysisProvider>
      </SyncProvider>,
    );

    const goBtn = await screen.findByRole("button", { name: "Ir para Partidas" });
    await user.click(goBtn);
    expect(onOpenGames).toHaveBeenCalledOnce();
  });

  it("AccuracyTrend responde a mouse e teclado (Tab + Enter/Space) e abre Revisão", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.getDashboardStats).mockResolvedValue(
      statsFixture({
        accuracy_trend: [
          { game_id: 201, date: "2026.12.10", accuracy: 85.2 },
          { game_id: 202, date: "2026.12.12", accuracy: 85.8 },
        ],
      }),
    );

    const { onOpenGame } = renderDashboard();
    const points = await screen.findAllByRole("button", { name: /Precisão/i });
    expect(points).toHaveLength(2);

    // Foco por teclado atualiza o cabeçalho e Enter abre a partida
    act(() => {
      points[0].focus();
    });
    expect(await screen.findByText(/85,2%/)).toBeInTheDocument();
    await user.keyboard("{Enter}");
    expect(onOpenGame).toHaveBeenCalledWith(201);

    // Space no segundo ponto
    act(() => {
      points[1].focus();
    });
    await user.keyboard(" ");
    expect(onOpenGame).toHaveBeenCalledWith(202);

    // Clique com mouse
    await user.click(points[0]);
    expect(onOpenGame).toHaveBeenCalledTimes(3);
  });

  it("MoveDistribution exibe todas as 11 classes", async () => {
    vi.mocked(tauriApi.getDashboardStats).mockResolvedValue(statsFixture());
    renderDashboard();

    await screen.findByText("Distribuição de lances");
    for (const label of [
      "Brilhantes",
      "Grandes lances",
      "Melhor",
      "Excelente",
      "Bom",
      "Livro",
      "Forçados",
      "Imprecisões",
      "Erros",
      "Chances perdidas",
      "Capivaradas",
    ]) {
      expect(screen.getByText(label)).toBeInTheDocument();
    }
  });

  it("OpeningsTable exibe aberturas e atalho Ver partidas", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.getDashboardStats).mockResolvedValue(statsFixture());
    const { onOpenGames } = renderDashboard();

    const table = await screen.findByRole("table");
    expect(within(table).getByText("Sicilian Defense")).toBeInTheDocument();
    expect(within(table).getByText("B20")).toBeInTheDocument();
    expect(within(table).getByText("60,0%")).toBeInTheDocument();
    expect(within(table).getByText("86,4%")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Ver partidas" }));
    expect(onOpenGames).toHaveBeenCalledOnce();
  });

  it("OpeningsTable exibe estado vazio quando não há aberturas", async () => {
    vi.mocked(tauriApi.getDashboardStats).mockResolvedValue(
      statsFixture({ top_openings: [] }),
    );
    renderDashboard();

    expect(
      await screen.findByText("Sem aberturas identificadas no período."),
    ).toBeInTheDocument();
  });

  it("troca de período chama onRangeChange", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.getDashboardStats).mockResolvedValue(statsFixture());
    const { onRangeChange } = renderDashboard({ range: "30d" });

    await screen.findByText("Total de partidas");
    await user.click(screen.getByRole("button", { name: "7 dias" }));
    expect(onRangeChange).toHaveBeenCalledWith("7d");

    await user.click(screen.getByRole("button", { name: "90 dias" }));
    expect(onRangeChange).toHaveBeenCalledWith("90d");

    await user.click(screen.getByRole("button", { name: "Tudo" }));
    expect(onRangeChange).toHaveBeenCalledWith("all");
  });

  describe("troca de período", () => {
    const tree = (range: tauriApi.DashboardRange) => (
      <SyncProvider>
        <AnalysisProvider>
          <DashboardScreen
            range={range}
            onRangeChange={vi.fn()}
            onOpenGame={vi.fn()}
            onOpenGames={vi.fn()}
            onOpenSettings={vi.fn()}
          />
        </AnalysisProvider>
      </SyncProvider>
    );

    it("indica o carregamento até chegarem os números do período novo", async () => {
      vi.mocked(tauriApi.getDashboardStats).mockResolvedValueOnce(statsFixture());
      const { rerender } = render(tree("30d"));
      await screen.findByText("Total de partidas");
      expect(screen.queryByRole("status")).not.toBeInTheDocument();

      let deliver!: (stats: tauriApi.DashboardStats) => void;
      vi.mocked(tauriApi.getDashboardStats).mockReturnValueOnce(
        new Promise((resolve) => (deliver = resolve)),
      );
      rerender(tree("all"));
      expect(await screen.findByRole("status")).toHaveTextContent("Carregando indicadores...");

      await act(async () => deliver(statsFixture({ total_games: 777 })));
      expect(screen.getByText("777")).toBeInTheDocument();
      expect(screen.queryByRole("status")).not.toBeInTheDocument();
    });

    it("se falhar, não deixa os números do período anterior sob o rótulo do novo", async () => {
      vi.mocked(tauriApi.getDashboardStats)
        .mockResolvedValueOnce(statsFixture())
        .mockRejectedValueOnce("banco ocupado");
      const { rerender } = render(tree("30d"));
      await screen.findByText("Total de partidas");

      rerender(tree("all"));

      expect(await screen.findByRole("alert")).toHaveTextContent("banco ocupado");
      expect(screen.queryByText("Total de partidas")).not.toBeInTheDocument();
    });
  });
});
