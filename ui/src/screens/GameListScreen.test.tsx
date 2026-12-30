import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "../api/tauri";
import { AnalysisProvider } from "../lib/analysis";
import { SyncProvider } from "../lib/sync";
import { GameListScreen } from "./GameListScreen";

vi.mock("../api/tauri");

const sampleGames: tauriApi.GameRow[] = [
  {
    id: 1,
    white: "JogadorA",
    black: "Oponente1",
    white_elo: 1520,
    black_elo: 1510,
    result: "1-0",
    date: "2026.12.20",
    time_control: "600",
    user_color: "White",
    user_result: "win",
    opening: { eco: "C50", name: "Italian Game" },
    ply_count: 56,
    analysis: { status: "complete", accuracy_white: 91.2, accuracy_black: 84.5 },
  },
  {
    id: 2,
    white: "Oponente2",
    black: "JogadorA",
    white_elo: 1490,
    black_elo: 1505,
    result: "0-1",
    date: "2026.12.18",
    time_control: "180+2",
    user_color: "Black",
    user_result: "win",
    opening: null,
    ply_count: 40,
    analysis: { status: "none" },
  },
];

function row(overrides: Partial<tauriApi.GameRow> & { id: number }): tauriApi.GameRow {
  return {
    ...sampleGames[0],
    black: `Oponente${overrides.id}`,
    ...overrides,
  };
}

function importReport(new_games: number, total_games: number): tauriApi.ImportReport {
  return { new_games, total_games, skipped_variants: 0, skipped_unreadable: 0 };
}

function syncReport(
  new_games: number,
  total_games: number,
  extra: Partial<tauriApi.SyncReport> = {},
): tauriApi.SyncReport {
  return {
    new_games,
    total_games,
    skipped_variants: 0,
    skipped_unreadable: 0,
    months_done: 1,
    months_total: 1,
    interrupted: null,
    stale_secs: null,
    ...extra,
  };
}

function renderScreen(onSelectGame = () => {}, onOpenSettings = () => {}) {
  return render(
    <SyncProvider>
      <AnalysisProvider>
        <GameListScreen onSelectGame={onSelectGame} onOpenSettings={onOpenSettings} />
      </AnalysisProvider>
    </SyncProvider>,
  );
}

function settingsFor(chesscom_user: string): tauriApi.Settings {
  return { stockfish_path: "", depth: 18, threads: 2, hash_mb: 128, chesscom_user };
}

const invite =
  "Informe seu usuário do chess.com em Configurações para sincronizar suas partidas";

describe("GameListScreen", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date("2026-12-20T12:00:00Z"));
    vi.resetAllMocks();
    vi.mocked(tauriApi.getSettings).mockResolvedValue(settingsFor("JogadorA"));
    vi.mocked(tauriApi.onSyncProgress).mockResolvedValue(() => {});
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
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("sincroniza ao abrir e exibe partidas locais mesmo quando a rede falha", async () => {
    vi.mocked(tauriApi.syncGames).mockRejectedValueOnce(
      new Error("falha de rede ao consultar o chess.com"),
    );
    vi.mocked(tauriApi.listGames).mockResolvedValueOnce(sampleGames);

    renderScreen();

    await waitFor(() => {
      expect(screen.getByText(/Oponente1/)).toBeInTheDocument();
      expect(screen.getByText(/Oponente2/)).toBeInTheDocument();
    });

    expect(screen.getByRole("alert")).toHaveTextContent(/falha de rede|não foi possível sincronizar/i);
    expect(screen.getByRole("button", { name: /Revisar/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Analisar" })).toBeInTheDocument();
  });

  it("sincroniza manualmente ao clicar em Sincronizar e importa PGN válido ou mostra erro", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.syncGames)
      .mockResolvedValueOnce(syncReport(0, 2))
      .mockResolvedValueOnce(syncReport(1, 3));
    vi.mocked(tauriApi.listGames).mockResolvedValue(sampleGames);
    vi.mocked(tauriApi.importPgn)
      .mockRejectedValueOnce(new Error("nenhuma partida encontrada no PGN"))
      .mockResolvedValueOnce(importReport(1, 1));

    renderScreen();

    await waitFor(() => expect(screen.getByText(/Oponente1/)).toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Sincronizar" }));
    await waitFor(() => {
      expect(screen.getByText(/1 nova\(s\) partida\(s\)/i)).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Importar PGN" }));
    const textarea = screen.getByLabelText(/Cole o PGN/i);
    await user.type(textarea, "texto invalido");
    await user.click(screen.getByRole("button", { name: "Confirmar importação" }));

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent(/nenhuma partida encontrada/i);
    });

    await user.clear(textarea);
    await user.type(textarea, "1. e4 e5 1-0");
    await user.click(screen.getByRole("button", { name: "Confirmar importação" }));

    await waitFor(() => {
      expect(tauriApi.importPgn).toHaveBeenCalledWith("1. e4 e5 1-0");
      expect(screen.getByText(/1 partida\(s\) importada\(s\)/i)).toBeInTheDocument();
    });
  });

  it("importa arquivo .pgn via diálogo nativo", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.syncGames).mockResolvedValueOnce(syncReport(0, 2));
    vi.mocked(tauriApi.listGames).mockResolvedValue(sampleGames);
    vi.mocked(tauriApi.pickPgnFile).mockResolvedValueOnce("/tmp/minhas-partidas.pgn");
    vi.mocked(tauriApi.importPgnFile).mockResolvedValueOnce(importReport(3, 3));

    renderScreen();

    await waitFor(() => expect(screen.getByText(/Oponente1/)).toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Importar PGN" }));
    await user.click(screen.getByRole("button", { name: "Escolher arquivo .pgn..." }));

    await waitFor(() => {
      expect(tauriApi.pickPgnFile).toHaveBeenCalled();
      expect(tauriApi.importPgnFile).toHaveBeenCalledWith("/tmp/minhas-partidas.pgn");
      expect(screen.getByText(/3 partida\(s\) importada\(s\)/i)).toBeInTheDocument();
    });
  });

  it("sem usuário, lista as partidas locais e convida a abrir Configurações, sem sincronizar", async () => {
    const user = userEvent.setup();
    const onOpenSettings = vi.fn();
    vi.mocked(tauriApi.getSettings).mockResolvedValue(settingsFor(""));
    vi.mocked(tauriApi.listGames).mockResolvedValue(sampleGames);

    renderScreen(() => {}, onOpenSettings);

    expect(await screen.findByText(/Oponente1/)).toBeInTheDocument();
    expect(screen.getByText(invite, { exact: false })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Sincronizar" }));
    await waitFor(() => expect(tauriApi.getSettings).toHaveBeenCalledTimes(2));
    expect(screen.getByText(invite, { exact: false })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(tauriApi.syncGames).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Abrir Configurações" }));
    expect(onOpenSettings).toHaveBeenCalledOnce();
  });

  it("com usuário informado, não mostra o convite", async () => {
    vi.mocked(tauriApi.syncGames).mockResolvedValue(syncReport(0, 2));
    vi.mocked(tauriApi.listGames).mockResolvedValue(sampleGames);

    renderScreen();

    expect(await screen.findByText(/Oponente1/)).toBeInTheDocument();
    expect(tauriApi.syncGames).toHaveBeenCalledWith("recent");
    expect(screen.queryByText(invite, { exact: false })).not.toBeInTheDocument();
  });

  it("lista as partidas mesmo quando as configurações não podem ser lidas", async () => {
    vi.mocked(tauriApi.getSettings).mockRejectedValue(new Error("configurações ilegíveis"));
    vi.mocked(tauriApi.syncGames).mockRejectedValue(new Error("configurações ilegíveis"));
    vi.mocked(tauriApi.listGames).mockResolvedValue(sampleGames);

    renderScreen();

    expect(await screen.findByText(/Oponente1/)).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent(/configurações ilegíveis/i);
  });

  it("mostra progresso da sincronização, permite cancelar e pede confirmação no histórico completo", async () => {
    const user = userEvent.setup();
    let emitProgress: ((p: tauriApi.SyncProgress) => void) | undefined;
    let finishSync!: (r: tauriApi.SyncReport) => void;
    vi.mocked(tauriApi.onSyncProgress).mockImplementation(async (cb) => {
      emitProgress = cb;
      return () => {};
    });
    vi.mocked(tauriApi.syncGames)
      .mockResolvedValueOnce(syncReport(0, 2))
      .mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            finishSync = resolve;
          }),
      );
    vi.mocked(tauriApi.cancelSync).mockResolvedValue();
    vi.mocked(tauriApi.listGames).mockResolvedValue(sampleGames);

    renderScreen();
    await waitFor(() => expect(tauriApi.syncGames).toHaveBeenCalledTimes(1));

    await user.click(screen.getByRole("button", { name: "Buscar histórico completo" }));
    expect(
      screen.getByRole("region", { name: "Confirmar busca de histórico completo" }),
    ).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Confirmar busca completa" }));

    await waitFor(() => expect(tauriApi.syncGames).toHaveBeenCalledWith("full"));
    act(() => {
      emitProgress?.({ month: "2025-03", done: 14, total: 60, new_games: 420 });
    });
    expect(
      screen.getByText("Buscando 2025-03 · 14 de 60 meses · 420 novas"),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(tauriApi.cancelSync).toHaveBeenCalledOnce();

    await act(async () => {
      finishSync(
        syncReport(420, 420, {
          skipped_variants: 3,
          skipped_unreadable: 1,
          interrupted: { kind: "cancelled" },
        }),
      );
    });

    expect(
      screen.getByText(/Sincronização cancelada \(420 nova\(s\) partida\(s\) salva\(s\)\)/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/3 partidas de variantes e 1 ilegível foram ignoradas/),
    ).toBeInTheDocument();
  });

  it("filtra, limpa filtros, pagina de 100 em 100 e analisa na linha", async () => {
    const user = userEvent.setup();
    const many: tauriApi.GameRow[] = Array.from({ length: 105 }, (_, i) => ({
      id: i + 1,
      white: i % 2 === 0 ? "JogadorA" : `Oponente${i + 1}`,
      black: i % 2 === 0 ? `Oponente${i + 1}` : "JogadorA",
      white_elo: 1500,
      black_elo: 1490,
      result: "1-0",
      date: "2026.12.20",
      time_control: "600",
      user_color: i % 2 === 0 ? "White" : "Black",
      user_result: i % 2 === 0 ? "win" : "loss",
      opening: { eco: "C50", name: "Italian Game" },
      ply_count: 20,
      analysis:
        i === 0
          ? { status: "complete", accuracy_white: 90, accuracy_black: 85 }
          : { status: "none" },
    }));

    let emitQueue: (e: tauriApi.AnalysisQueueEvent) => void = () => {};
    vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (handler) => {
      emitQueue = handler;
      return () => {};
    });
    vi.mocked(tauriApi.syncGames).mockResolvedValue(syncReport(0, 105));
    vi.mocked(tauriApi.listGames).mockResolvedValue(many);
    vi.mocked(tauriApi.enqueueAnalyses).mockResolvedValue();

    renderScreen();
    expect(await screen.findByText("105 partidas · 1 analisadas · mostrando 105")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Mostrar mais" })).toBeInTheDocument();
    expect(screen.queryByText("Oponente105")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Mostrar mais" }));
    expect(screen.getByText("Oponente105")).toBeInTheDocument();

    await user.type(screen.getByPlaceholderText(/Buscar por oponente/i), "naoexiste");
    expect(screen.getByText("Nenhuma partida com esses filtros.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Limpar filtros" }));
    expect(screen.getByText("105 partidas · 1 analisadas · mostrando 105")).toBeInTheDocument();

    const callsBefore = vi.mocked(tauriApi.listGames).mock.calls.length;
    await user.click(screen.getAllByRole("button", { name: "Analisar" })[0]);
    await waitFor(() => expect(tauriApi.enqueueAnalyses).toHaveBeenCalledWith([2], true));
    await act(async () => {
      emitQueue({
        snapshot: {
          revision: 1,
          running: { game_id: 2, done: 1, total: 2 },
          queued: [],
          batch: null,
          ms_per_position: null,
          stopped: null,
        },
        ended: null,
      });
    });
    await act(async () => {
      emitQueue({
        snapshot: {
          revision: 2,
          running: null,
          queued: [],
          batch: null,
          ms_per_position: null,
          stopped: null,
        },
        ended: { game_id: 2, outcome: { kind: "finished" } },
      });
    });
    await waitFor(() => expect(tauriApi.listGames).toHaveBeenCalledTimes(callsBefore + 1));
  });

  it("mostra textos explícitos na coluna Status e botão de cancelar na fila e em execução", async () => {
    vi.mocked(tauriApi.syncGames).mockResolvedValue(syncReport(0, 0));
    let emitQueue: (e: tauriApi.AnalysisQueueEvent) => void = () => {};
    vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (handler) => {
      emitQueue = handler;
      return () => {};
    });
    vi.mocked(tauriApi.cancelAnalysis).mockResolvedValue();
    vi.mocked(tauriApi.listGames).mockResolvedValue([
      row({ id: 1, analysis: { status: "complete", accuracy_white: 90, accuracy_black: 85 } }),
      row({ id: 2, ply_count: 69, analysis: { status: "partial", done: 12, total: 70 } }),
      row({ id: 3, analysis: { status: "none" } }),
      row({ id: 4, ply_count: 0, analysis: { status: "none" } }),
      row({ id: 5, ply_count: null, analysis: { status: "unsupported" } }),
    ]);

    renderScreen();

    const table = await screen.findByRole("table");
    expect(table).toHaveTextContent("Analisada");
    expect(table).toHaveTextContent("Parcial, 12 de 70");
    expect(screen.getByRole("button", { name: "Continuar" })).toBeInTheDocument();
    expect(table).toHaveTextContent("Não analisada");
    expect(screen.getByRole("button", { name: "Analisar" })).toBeInTheDocument();
    expect(table).toHaveTextContent("Sem lances");
    expect(table).toHaveTextContent("Não suportada");

    act(() => {
      emitQueue({
        snapshot: {
          revision: 1,
          running: { game_id: 2, done: 41, total: 70 },
          queued: [3],
          batch: { total: 2, done: 0, failed: [] },
          ms_per_position: 1000,
          stopped: null,
        },
        ended: null,
      });
    });

    expect(screen.getByText("Analisando 41/70")).toBeInTheDocument();
    expect(screen.getByText("Na fila")).toBeInTheDocument();

    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: /Cancelar análise de JogadorA vs Oponente3/ }));
    expect(tauriApi.cancelAnalysis).toHaveBeenCalledWith(3);
  });

  it("botão de lote conta pendentes filtradas, pede confirmação com estimativa e mostra BatchBar", async () => {
    vi.mocked(tauriApi.syncGames).mockResolvedValue(syncReport(0, 0));
    const user = userEvent.setup();
    let emitQueue: (e: tauriApi.AnalysisQueueEvent) => void = () => {};
    vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (handler) => {
      emitQueue = handler;
      return () => {};
    });
    vi.mocked(tauriApi.enqueueAnalyses).mockResolvedValue();
    vi.mocked(tauriApi.cancelAnalysis).mockResolvedValue();
    vi.mocked(tauriApi.cancelAllAnalyses).mockResolvedValue();
    vi.mocked(tauriApi.listGames).mockResolvedValue([
      row({ id: 1, analysis: { status: "complete", accuracy_white: 90, accuracy_black: 85 } }),
      row({ id: 2, user_color: "White", ply_count: 59, analysis: { status: "none" } }),
      row({ id: 3, user_color: "Black", ply_count: 59, analysis: { status: "partial", done: 10, total: 60 } }),
    ]);

    renderScreen();
    const batchBtn = await screen.findByRole("button", { name: /Analisar pendentes em lote/ });
    expect(batchBtn).toHaveTextContent("2");
    expect(batchBtn).toBeEnabled();

    await user.click(batchBtn);
    expect(
      screen.getByText(/Analisar 2 partidas dos últimos 7 dias\? O tempo depende do computador\./),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Confirmar análise em lote" }));
    expect(tauriApi.enqueueAnalyses).toHaveBeenCalledWith([2, 3], false);

    act(() => {
      emitQueue({
        snapshot: {
          revision: 1,
          running: { game_id: 2, done: 15, total: 60 },
          queued: [3],
          batch: { total: 2, done: 0, failed: [] },
          ms_per_position: 1000,
          stopped: null,
        },
        ended: null,
      });
    });

    const bar = screen.getByRole("status", { name: "Progresso da análise em lote" });
    expect(bar).toHaveTextContent("1 de 2");
    expect(bar).toHaveTextContent("JogadorA vs Oponente2");
    expect(bar).toHaveTextContent("15/60 posições");
    expect(batchBtn).toBeDisabled();

    await user.click(screen.getByRole("button", { name: "Cancelar atual" }));
    expect(tauriApi.cancelAnalysis).toHaveBeenCalledWith(2);

    await user.click(screen.getByRole("button", { name: "Cancelar tudo" }));
    expect(tauriApi.cancelAllAnalyses).toHaveBeenCalledOnce();

    act(() => {
      emitQueue({
        snapshot: {
          revision: 2,
          running: null,
          queued: [],
          batch: { total: 2, done: 1, failed: [{ game_id: 3, message: "motor falhou" }] },
          ms_per_position: 1000,
          stopped: "3 falhas seguidas",
        },
        ended: null,
      });
    });

    const stoppedBar = screen.getByRole("alert", { name: "Progresso da análise em lote" });
    expect(stoppedBar).toHaveTextContent("Lote interrompido: 3 falhas seguidas");
    expect(stoppedBar).toHaveTextContent("1 falha: motor falhou");
  });

  it("F resposta antiga de listGames não sobrescreve a mais nova", async () => {
    vi.mocked(tauriApi.syncGames).mockResolvedValue(syncReport(0, 0));
    const rs: ((g: tauriApi.GameRow[]) => void)[] = [];
    vi.mocked(tauriApi.listGames).mockImplementation(() => new Promise((r) => { rs.push(r); }));

    renderScreen();
    await waitFor(() => expect(rs.length).toBe(2));

    await act(async () => rs[1]([row({ id: 7 }), row({ id: 8 })]));
    await act(async () => rs[0]([row({ id: 7 })]));

    expect(screen.getByText("Oponente8")).toBeInTheDocument();
  });

  it("G erro de listGames some quando uma recarga posterior funciona", async () => {
    vi.mocked(tauriApi.syncGames).mockResolvedValue(syncReport(0, 0));
    vi.mocked(tauriApi.listGames).mockReset();
    vi.mocked(tauriApi.listGames)
      .mockRejectedValueOnce("table game_summaries already exists")
      .mockResolvedValue([row({ id: 7 })]);

    renderScreen();

    expect(await screen.findByText("Oponente7")).toBeInTheDocument();
    expect(screen.queryByText(/already exists/)).not.toBeInTheDocument();
  });

  it("exibe localStatus e sync.status e localError e sync.error de forma independente", async () => {
    const user = userEvent.setup();
    let finishSync!: (r: tauriApi.SyncReport) => void;
    vi.mocked(tauriApi.syncGames).mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishSync = resolve;
        }),
    );
    vi.mocked(tauriApi.importPgn).mockRejectedValue("PGN inválido");
    vi.mocked(tauriApi.listGames).mockResolvedValue([row({ id: 7 })]);

    renderScreen();
    await screen.findByText("Oponente7");

    // Dispara importação com erro local enquanto sync ainda está em curso.
    await user.click(screen.getByRole("button", { name: "Importar PGN" }));
    await user.type(screen.getByLabelText(/Cole o PGN/), "1. e4 *");
    await user.click(screen.getByRole("button", { name: "Confirmar importação" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("PGN inválido");

    // Sync termina com status próprio: ambos devem ficar visíveis.
    await act(async () => {
      finishSync(syncReport(2, 2));
    });

    const alerts = screen.getAllByRole("alert");
    expect(alerts.some((a) => a.textContent?.includes("PGN inválido"))).toBe(true);
    const statuses = screen.getAllByRole("status");
    expect(statuses.some((s) => s.textContent?.includes("2 nova(s) partida(s) sincronizada(s)."))).toBe(true);
  });

  it("abre em 7 dias por padrão e atualiza a lista ao trocar de período", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.syncGames).mockResolvedValue(syncReport(0, 3));
    vi.mocked(tauriApi.listGames).mockResolvedValue([
      { ...sampleGames[0], id: 10, black: "Recente7d", date: "2026.12.14" },
      { ...sampleGames[0], id: 11, black: "Antiga30d", date: "2026.12.13" },
      { ...sampleGames[0], id: 12, black: "SemData", date: "????.??.??" },
    ]);

    renderScreen();
    expect(await screen.findByText("Recente7d")).toBeInTheDocument();
    expect(screen.queryByText("Antiga30d")).not.toBeInTheDocument();
    expect(screen.queryByText("SemData")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "7 dias" })).toHaveAttribute("aria-pressed", "true");

    await user.click(screen.getByRole("button", { name: "30 dias" }));
    expect(screen.getByText("Antiga30d")).toBeInTheDocument();
    expect(screen.queryByText("SemData")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Tudo" }));
    expect(screen.getByText("SemData")).toBeInTheDocument();
  });

  it("informa o período na confirmação do lote", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.syncGames).mockResolvedValue(syncReport(0, 1));
    vi.mocked(tauriApi.listGames).mockResolvedValue([
      { ...sampleGames[0], id: 20, black: "Pendente7d", date: "2026.12.20", analysis: { status: "none" } },
    ]);

    renderScreen();
    await screen.findByText("Pendente7d");

    await user.click(screen.getByRole("button", { name: /Analisar pendentes em lote/i }));
    expect(screen.getByRole("region", { name: "Confirmar análise em lote" })).toHaveTextContent(
      /Analisar 1 partida dos últimos 7 dias\?/,
    );

    await user.click(screen.getByRole("button", { name: "Cancelar" }));
    await user.click(screen.getByRole("button", { name: "Tudo" }));
    await user.click(screen.getByRole("button", { name: /Analisar pendentes em lote/i }));
    expect(screen.getByRole("region", { name: "Confirmar análise em lote" })).toHaveTextContent(
      /Analisar 1 partida de todas as datas\?/,
    );
  });

  it("exibe Ver todas as datas quando lista fica vazia só pelo período e Limpar filtros quando há outros filtros", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.syncGames).mockResolvedValue(syncReport(0, 1));
    vi.mocked(tauriApi.listGames).mockResolvedValue([
      { ...sampleGames[0], id: 30, black: "AntigaOponente", date: "2026.10.01", user_color: "White" },
    ]);

    renderScreen();
    expect(await screen.findByText("Nenhuma partida nos últimos 7 dias.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Limpar filtros" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Brancas" }));
    expect(
      screen.getByText("Nenhuma partida com esses filtros nos últimos 7 dias."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Ver todas as datas" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Limpar filtros" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Limpar filtros" }));
    expect(screen.getByRole("button", { name: "7 dias" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("Nenhuma partida nos últimos 7 dias.")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Ver todas as datas" }));
    expect(screen.getByRole("button", { name: "Tudo" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("AntigaOponente")).toBeInTheDocument();
  });
});
