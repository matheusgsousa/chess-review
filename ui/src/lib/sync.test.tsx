import { act, render, waitFor } from "@testing-library/react";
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
};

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
});
