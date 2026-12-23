import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "../api/tauri";
import { AnalysisProvider, useAnalysis } from "./analysis";

vi.mock("../api/tauri");

function Probe({ gameId }: { gameId: number }) {
  const { run, start } = useAnalysis(gameId);
  return (
    <>
      <output>{run?.status ?? "nenhuma"}</output>
      <button type="button" onClick={start}>
        Analisar
      </button>
    </>
  );
}

describe("AnalysisProvider", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("um evento atrasado não ressuscita uma análise encerrada", async () => {
    let emit: (p: tauriApi.AnalysisProgress) => void = () => {};
    let finish: () => void = () => {};
    vi.mocked(tauriApi.onAnalysisProgress).mockImplementation(async (handler) => {
      emit = handler;
      return () => {};
    });
    vi.mocked(tauriApi.analyseGame).mockImplementation(
      () => new Promise((resolve) => (finish = () => resolve({} as tauriApi.ReviewPayload))),
    );
    render(<Probe gameId={1} />, { wrapper: AnalysisProvider });
    await userEvent.click(screen.getByRole("button", { name: "Analisar" }));
    act(() => emit({ game_id: 1, done: 1, total: 3 }));
    expect(screen.getByRole("status")).toHaveTextContent("running");

    await act(async () => finish());
    act(() => emit({ game_id: 1, done: 2, total: 3 }));

    expect(screen.getByRole("status")).toHaveTextContent("finished");
  });

  it("remove o listener ao desmontar", async () => {
    const unlisten = vi.fn();
    vi.mocked(tauriApi.onAnalysisProgress).mockResolvedValue(unlisten);
    const { unmount } = render(<Probe gameId={1} />, { wrapper: AnalysisProvider });
    await act(async () => {});
    expect(unlisten).not.toHaveBeenCalled();

    unmount();

    expect(unlisten).toHaveBeenCalledOnce();
  });

  it("remove o listener mesmo se o registro terminar depois de desmontar", async () => {
    const unlisten = vi.fn();
    let registered: (stop: () => void) => void = () => {};
    vi.mocked(tauriApi.onAnalysisProgress).mockReturnValue(
      new Promise((resolve) => (registered = resolve)),
    );
    const { unmount } = render(<Probe gameId={1} />, { wrapper: AnalysisProvider });
    unmount();

    await act(async () => registered(unlisten));

    expect(unlisten).toHaveBeenCalledOnce();
  });
});
