import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "../api/tauri";
import { AnalysisProvider, useAnalysis, useAnalysisContext } from "./analysis";

vi.mock("../api/tauri");

const emptySnapshot: tauriApi.QueueSnapshot = {
  revision: 0,
  running: null,
  queued: [],
  batch: null,
  ms_per_position: null,
  stopped: null,
};

function Probe({ gameId }: { gameId: number }) {
  const { run, start, cancel } = useAnalysis(gameId);
  const { analysesRevision, lastError } = useAnalysisContext();
  return (
    <>
      <output>{run?.status ?? "nenhuma"}</output>
      <span data-testid="rev">{analysesRevision}</span>
      {lastError && <div role="alert">{lastError}</div>}
      <button type="button" onClick={start}>
        Analisar
      </button>
      <button type="button" onClick={() => void cancel()}>
        Cancelar
      </button>
    </>
  );
}

describe("AnalysisProvider", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(tauriApi.onAnalysisQueue).mockResolvedValue(() => {});
    vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(() => {});
    vi.mocked(tauriApi.getAnalysisQueue).mockResolvedValue(emptySnapshot);
    vi.mocked(tauriApi.enqueueAnalyses).mockResolvedValue();
    vi.mocked(tauriApi.cancelAnalysis).mockResolvedValue();
  });

  it("um evento atrasado não ressuscita uma análise encerrada", async () => {
    let emitQueue: (e: tauriApi.AnalysisQueueEvent) => void = () => {};
    let emitProgress: (p: tauriApi.AnalysisProgress) => void = () => {};
    vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (handler) => {
      emitQueue = handler;
      return () => {};
    });
    vi.mocked(tauriApi.onAnalysisProgress).mockImplementation(async (handler) => {
      emitProgress = handler;
      return () => {};
    });

    render(<Probe gameId={1} />, { wrapper: AnalysisProvider });
    await act(async () => {});

    await userEvent.click(screen.getByRole("button", { name: "Analisar" }));
    expect(tauriApi.enqueueAnalyses).toHaveBeenCalledWith([1], true);

    act(() => {
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 1, running: { game_id: 1, done: 0, total: 3 } },
        ended: null,
      });
      emitProgress({ game_id: 1, done: 1, total: 3 });
    });
    expect(screen.getByRole("status")).toHaveTextContent("running");

    act(() => {
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 2, running: null },
        ended: { game_id: 1, outcome: { kind: "finished" } },
      });
      emitProgress({ game_id: 1, done: 2, total: 3 });
    });

    expect(screen.getByRole("status")).toHaveTextContent("finished");
    expect(screen.getByTestId("rev")).toHaveTextContent("1");
  });

  it("o progresso atualiza a partida atual também na fila", async () => {
    let emitQueue: (e: tauriApi.AnalysisQueueEvent) => void = () => {};
    let emitProgress: (p: tauriApi.AnalysisProgress) => void = () => {};
    vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (handler) => {
      emitQueue = handler;
      return () => {};
    });
    vi.mocked(tauriApi.onAnalysisProgress).mockImplementation(async (handler) => {
      emitProgress = handler;
      return () => {};
    });
    function Running() {
      const running = useAnalysisContext().queue?.running;
      return <p>{running ? `${running.done}/${running.total}` : "parada"}</p>;
    }
    render(<Running />, { wrapper: AnalysisProvider });
    await act(async () => {});

    act(() => {
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 1, running: { game_id: 1, done: 0, total: 0 } },
        ended: null,
      });
      emitProgress({ game_id: 1, done: 7, total: 60 });
    });

    expect(screen.getByText("7/60")).toBeInTheDocument();
  });

  it("remove os listeners ao desmontar", async () => {
    const unlistenQueue = vi.fn();
    const unlistenProgress = vi.fn();
    vi.mocked(tauriApi.onAnalysisQueue).mockResolvedValue(unlistenQueue);
    vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(unlistenProgress);

    const { unmount } = render(<Probe gameId={1} />, { wrapper: AnalysisProvider });
    await act(async () => {});
    expect(unlistenQueue).not.toHaveBeenCalled();
    expect(unlistenProgress).not.toHaveBeenCalled();

    unmount();

    expect(unlistenQueue).toHaveBeenCalledOnce();
    expect(unlistenProgress).toHaveBeenCalledOnce();
  });

  it("remove o listener mesmo se o registro terminar depois de desmontar", async () => {
    const unlisten = vi.fn();
    let registered: (stop: () => void) => void = () => {};
    vi.mocked(tauriApi.onAnalysisQueue).mockReturnValue(
      new Promise((resolve) => (registered = resolve)),
    );
    const { unmount } = render(<Probe gameId={1} />, { wrapper: AnalysisProvider });
    unmount();

    await act(async () => registered(unlisten));

    expect(unlisten).toHaveBeenCalledOnce();
  });

  it("ignora snapshot atrasado com revision menor que a última aplicada", async () => {
    let emitQueue: (e: tauriApi.AnalysisQueueEvent) => void = () => {};
    let resolveQueue: (s: tauriApi.QueueSnapshot) => void = () => {};
    vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (handler) => {
      emitQueue = handler;
      return () => {};
    });
    vi.mocked(tauriApi.getAnalysisQueue).mockReturnValue(
      new Promise((resolve) => (resolveQueue = resolve)),
    );

    render(<Probe gameId={1} />, { wrapper: AnalysisProvider });
    await act(async () => {});

    act(() => {
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 5, running: { game_id: 1, done: 2, total: 4 } },
        ended: null,
      });
    });
    expect(screen.getByRole("status")).toHaveTextContent("running");

    // getAnalysisQueue retorna uma revisão mais antiga (3 < 5): deve ser ignorada.
    await act(async () => {
      resolveQueue({ ...emptySnapshot, revision: 3, running: null });
    });
    expect(screen.getByRole("status")).toHaveTextContent("running");
  });

  it("sinaliza erro claro se o registro dos eventos falhar", async () => {
    vi.mocked(tauriApi.onAnalysisQueue).mockRejectedValue("sem eventos");
    render(<Probe gameId={1} />, { wrapper: AnalysisProvider });
    await act(async () => {});

    await userEvent.click(screen.getByRole("button", { name: "Analisar" }));

    expect(tauriApi.enqueueAnalyses).not.toHaveBeenCalled();
    expect(screen.getByRole("status")).toHaveTextContent("failed");
    expect(screen.getByRole("alert")).toHaveTextContent(/acompanhar o progresso/i);
  });

  it("incrementa analysesRevision em finished, cancelled e failed, e expõe lastError em falha", async () => {
    let emitQueue: (e: tauriApi.AnalysisQueueEvent) => void = () => {};
    vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (handler) => {
      emitQueue = handler;
      return () => {};
    });

    render(<Probe gameId={1} />, { wrapper: AnalysisProvider });
    await act(async () => {});

    act(() => {
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 1 },
        ended: { game_id: 1, outcome: { kind: "cancelled" } },
      });
    });
    await waitFor(() => expect(screen.getByTestId("rev")).toHaveTextContent("1"));
    expect(screen.getByRole("status")).toHaveTextContent("cancelled");

    act(() => {
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 2 },
        ended: { game_id: 1, outcome: { kind: "failed", message: "motor encerrou" } },
      });
    });
    expect(screen.getByTestId("rev")).toHaveTextContent("2");
    expect(screen.getByRole("status")).toHaveTextContent("failed");
    expect(screen.getByRole("alert")).toHaveTextContent("motor encerrou");
  });

  it("falha que o lote já mostra não vira também um erro à parte", async () => {
    let emitQueue: (e: tauriApi.AnalysisQueueEvent) => void = () => {};
    vi.mocked(tauriApi.onAnalysisQueue).mockImplementation(async (handler) => {
      emitQueue = handler;
      return () => {};
    });
    render(<Probe gameId={1} />, { wrapper: AnalysisProvider });
    await act(async () => {});

    act(() => {
      emitQueue({
        snapshot: {
          ...emptySnapshot,
          revision: 1,
          batch: { total: 2, done: 0, failed: [{ game_id: 1, message: "motor ausente" }] },
        },
        ended: { game_id: 1, outcome: { kind: "failed", message: "motor ausente" } },
      });
    });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("failed");

    // Individual sem motor com um lote esperando: a barra mostra o motivo.
    act(() => {
      emitQueue({
        snapshot: { ...emptySnapshot, revision: 2, stopped: "motor ausente" },
        ended: { game_id: 1, outcome: { kind: "failed", message: "motor ausente" } },
      });
    });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});
