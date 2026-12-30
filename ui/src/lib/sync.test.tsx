import { act, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "../api/tauri";
import { SyncProvider, useSync } from "./sync";

vi.mock("../api/tauri");

const settings = {
  stockfish_path: "",
  depth: 18,
  threads: 2,
  hash_mb: 128,
  chesscom_user: "JogadorA",
};

const emptyReport: tauriApi.SyncReport = {
  new_games: 0,
  total_games: 0,
  skipped_variants: 0,
  skipped_unreadable: 0,
  months_done: 1,
  months_total: 1,
  interrupted: null,
  stale_secs: null,
};

function SyncStatusView() {
  const { status, start } = useSync();
  return (
    <div>
      <button type="button" onClick={() => start("recent")}>
        Sincronizar
      </button>
      {status && <p role="status">{status}</p>}
    </div>
  );
}

function SyncTrigger({ onReady }: { onReady: (start: () => void) => void }) {
  const { start } = useSync();
  onReady(() => start("recent"));
  return null;
}

describe("SyncProvider", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(tauriApi.getSettings).mockResolvedValue(settings);
    vi.mocked(tauriApi.syncGames).mockResolvedValue(emptyReport);
    vi.mocked(tauriApi.onSyncProgress).mockResolvedValue(() => {});
  });

  it("remove o listener de sync-progress ao desmontar, mesmo se o registro terminar depois", async () => {
    const unlisten = vi.fn();
    let resolveListener!: (fn: () => void) => void;
    vi.mocked(tauriApi.onSyncProgress).mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveListener = resolve;
        }),
    );

    const { unmount } = render(
      <SyncProvider>
        <div />
      </SyncProvider>,
    );

    await waitFor(() => expect(tauriApi.onSyncProgress).toHaveBeenCalledTimes(1));
    unmount();

    await act(async () => {
      resolveListener(unlisten);
    });

    expect(unlisten).toHaveBeenCalledTimes(1);
    expect(tauriApi.syncGames).not.toHaveBeenCalled();
  });

  it("trava inFlight impede duas chamadas simultâneas de syncGames", async () => {
    let finishFirst!: (r: tauriApi.SyncReport) => void;
    vi.mocked(tauriApi.syncGames).mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishFirst = resolve;
        }),
    );

    let triggerStart!: () => void;
    render(
      <SyncProvider>
        <SyncTrigger onReady={(fn) => (triggerStart = fn)} />
      </SyncProvider>,
    );

    await waitFor(() => expect(tauriApi.syncGames).toHaveBeenCalledTimes(1));

    // Uma segunda sincronização leria as configurações e registraria o progresso antes
    // de chegar a syncGames: espera a fila de promessas esvaziar para conferir.
    await act(async () => {
      triggerStart();
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(tauriApi.getSettings).toHaveBeenCalledTimes(1);
    expect(tauriApi.syncGames).toHaveBeenCalledTimes(1);

    await act(async () => {
      finishFirst(emptyReport);
    });

    act(() => {
      triggerStart();
    });
    await waitFor(() => expect(tauriApi.syncGames).toHaveBeenCalledTimes(2));
  });

  it("mostra aviso de dados velhos na sincronização automática sem novidades", async () => {
    vi.mocked(tauriApi.syncGames).mockResolvedValue({
      ...emptyReport,
      stale_secs: 40,
    });

    render(
      <SyncProvider>
        <SyncStatusView />
      </SyncProvider>,
    );

    expect(await screen.findByRole("status")).toHaveTextContent(
      "O chess.com ainda está entregando dados de 40 s atrás. Se faltar alguma partida, sincronize de novo em instantes.",
    );
  });

  it("mostra aviso de dados velhos após o resultado da sincronização manual", async () => {
    vi.mocked(tauriApi.syncGames)
      .mockResolvedValueOnce(emptyReport)
      .mockResolvedValueOnce({
        ...emptyReport,
        new_games: 2,
        stale_secs: 1560,
      });

    render(
      <SyncProvider>
        <SyncStatusView />
      </SyncProvider>,
    );

    await waitFor(() => expect(tauriApi.syncGames).toHaveBeenCalledTimes(1));

    act(() => {
      screen.getByRole("button", { name: "Sincronizar" }).click();
    });

    expect(await screen.findByRole("status")).toHaveTextContent(
      "2 nova(s) partida(s) sincronizada(s). O chess.com ainda está entregando dados de 26 min atrás. Se faltar alguma partida, sincronize de novo em instantes.",
    );
  });

  it("não mostra aviso de dados velhos quando a sincronização é cancelada", async () => {
    vi.mocked(tauriApi.syncGames).mockResolvedValue({
      ...emptyReport,
      new_games: 1,
      interrupted: { kind: "cancelled" },
      stale_secs: 120,
    });

    render(
      <SyncProvider>
        <SyncStatusView />
      </SyncProvider>,
    );

    const status = await screen.findByRole("status");
    expect(status).toHaveTextContent("Sincronização cancelada (1 nova(s) partida(s) salva(s)).");
    expect(status.textContent).not.toContain("ainda está entregando");
  });

  it("mostra aviso de dados velhos após falha em mês posterior", async () => {
    vi.mocked(tauriApi.syncGames).mockResolvedValue({
      ...emptyReport,
      new_games: 1,
      interrupted: { kind: "failed", message: "rede" },
      stale_secs: 3900,
    });

    render(
      <SyncProvider>
        <SyncStatusView />
      </SyncProvider>,
    );

    expect(await screen.findByRole("status")).toHaveTextContent(
      "Sincronização interrompida (1 nova(s) partida(s) salva(s)): rede O chess.com ainda está entregando dados de 1 h 5 min atrás. Se faltar alguma partida, sincronize de novo em instantes.",
    );
  });
});
