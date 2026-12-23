import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "../api/tauri";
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

function importReport(new_games: number, total_games: number): tauriApi.ImportReport {
  return { new_games, total_games, skipped_variants: 0, skipped_unreadable: 0 };
}

function settingsFor(chesscom_user: string): tauriApi.Settings {
  return { stockfish_path: "", depth: 18, threads: 2, hash_mb: 128, chesscom_user };
}

const invite =
  "Informe seu usuário do chess.com em Configurações para sincronizar suas partidas";

describe("GameListScreen", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(tauriApi.getSettings).mockResolvedValue(settingsFor("JogadorA"));
  });

  it("sincroniza ao abrir e exibe partidas locais mesmo quando a rede falha", async () => {
    vi.mocked(tauriApi.syncGames).mockRejectedValueOnce(
      new Error("falha de rede ao consultar o chess.com"),
    );
    vi.mocked(tauriApi.listGames).mockResolvedValueOnce(sampleGames);

    render(<GameListScreen onSelectGame={() => {}} onOpenSettings={() => {}} />);

    await waitFor(() => {
      expect(screen.getByText(/Oponente1/)).toBeInTheDocument();
      expect(screen.getByText(/Oponente2/)).toBeInTheDocument();
    });

    expect(screen.getByRole("alert")).toHaveTextContent(/falha de rede|não foi possível sincronizar/i);
    expect(screen.getByText("Analisada")).toBeInTheDocument();
    expect(screen.getByText("Não analisada")).toBeInTheDocument();
  });

  it("sincroniza manualmente ao clicar em Sincronizar e importa PGN válido ou mostra erro", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.syncGames)
      .mockResolvedValueOnce(importReport(0, 2))
      .mockResolvedValueOnce(importReport(1, 3));
    vi.mocked(tauriApi.listGames).mockResolvedValue(sampleGames);
    vi.mocked(tauriApi.importPgn)
      .mockRejectedValueOnce(new Error("nenhuma partida encontrada no PGN"))
      .mockResolvedValueOnce(importReport(1, 1));

    render(<GameListScreen onSelectGame={() => {}} onOpenSettings={() => {}} />);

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
    vi.mocked(tauriApi.syncGames).mockResolvedValueOnce(importReport(0, 2));
    vi.mocked(tauriApi.listGames).mockResolvedValue(sampleGames);
    vi.mocked(tauriApi.pickPgnFile).mockResolvedValueOnce("/tmp/minhas-partidas.pgn");
    vi.mocked(tauriApi.importPgnFile).mockResolvedValueOnce(importReport(3, 3));

    render(<GameListScreen onSelectGame={() => {}} onOpenSettings={() => {}} />);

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

    render(<GameListScreen onSelectGame={() => {}} onOpenSettings={onOpenSettings} />);

    expect(await screen.findByText(/Oponente1/)).toBeInTheDocument();
    expect(screen.getByText(invite, { exact: false })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Sincronizar" }));
    await waitFor(() => expect(tauriApi.listGames).toHaveBeenCalledTimes(2));
    expect(screen.getByText(invite, { exact: false })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(tauriApi.syncGames).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Abrir Configurações" }));
    expect(onOpenSettings).toHaveBeenCalledOnce();
  });

  it("com usuário informado, não mostra o convite", async () => {
    vi.mocked(tauriApi.syncGames).mockResolvedValue(importReport(0, 2));
    vi.mocked(tauriApi.listGames).mockResolvedValue(sampleGames);

    render(<GameListScreen onSelectGame={() => {}} onOpenSettings={() => {}} />);

    expect(await screen.findByText(/Oponente1/)).toBeInTheDocument();
    expect(tauriApi.syncGames).toHaveBeenCalledOnce();
    expect(screen.queryByText(invite, { exact: false })).not.toBeInTheDocument();
  });

  it("lista as partidas mesmo quando as configurações não podem ser lidas", async () => {
    vi.mocked(tauriApi.getSettings).mockRejectedValue(new Error("configurações ilegíveis"));
    vi.mocked(tauriApi.syncGames).mockRejectedValue(new Error("configurações ilegíveis"));
    vi.mocked(tauriApi.listGames).mockResolvedValue(sampleGames);

    render(<GameListScreen onSelectGame={() => {}} onOpenSettings={() => {}} />);

    expect(await screen.findByText(/Oponente1/)).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent(/configurações ilegíveis/i);
  });
});
