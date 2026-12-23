import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "../api/tauri";
import { UpdateBanner } from "./UpdateBanner";

vi.mock("../api/tauri");

/** Promessa controlada pelo teste, para observar as telas intermediárias. */
function deferred() {
  let resolve = () => {};
  const promise = new Promise<void>((r) => (resolve = r));
  return { promise, resolve };
}

const download = vi.fn<NonNullable<tauriApi.AvailableUpdate["download"]>>();
const install = vi.fn<NonNullable<tauriApi.AvailableUpdate["install"]>>();
const selfUpdate = { version: "0.3.0", notes: null, download, install };

const button = (name: string) => screen.findByRole("button", { name });

describe("UpdateBanner", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(tauriApi.isAnalysisRunning).mockResolvedValue(false);
    vi.mocked(tauriApi.stopAnalyses).mockResolvedValue();
    vi.mocked(tauriApi.allowAnalyses).mockResolvedValue();
    vi.mocked(tauriApi.openReleasesPage).mockResolvedValue();
    download.mockResolvedValue();
    install.mockResolvedValue();
  });

  it("sem autoatualização, só oferece abrir a página de Releases", async () => {
    const user = userEvent.setup();
    render(<UpdateBanner update={{ version: "0.3.0", notes: null }} />);

    expect(screen.getByText("Nova versão v0.3.0 disponível")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Atualizar agora" })).not.toBeInTheDocument();

    await user.click(await button("Abrir Releases"));
    expect(tauriApi.openReleasesPage).toHaveBeenCalledOnce();
  });

  it("avisa quando a página de Releases não abre", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.openReleasesPage).mockRejectedValue("sem navegador");
    render(<UpdateBanner update={{ version: "0.3.0", notes: null }} />);

    await user.click(await button("Abrir Releases"));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Não foi possível abrir a página de Releases: sem navegador",
    );
  });

  it("baixa com progresso, para as análises e só então instala", async () => {
    const user = userEvent.setup();
    const downloading = deferred();
    const stopping = deferred();
    let report: (percent: number | null) => void = () => {};
    download.mockImplementation((onProgress) => {
      report = onProgress;
      return downloading.promise;
    });
    vi.mocked(tauriApi.stopAnalyses).mockReturnValue(stopping.promise);
    install.mockReturnValue(new Promise(() => {})); // Windows: nunca retorna

    render(<UpdateBanner update={selfUpdate} />);
    expect(screen.getByText("Atualização disponível: v0.3.0")).toBeInTheDocument();
    expect(download).not.toHaveBeenCalled();

    await user.click(await button("Atualizar agora"));
    expect(await screen.findByText("Baixando atualização...")).toBeInTheDocument();
    act(() => report(42));
    expect(screen.getByText("Baixando atualização... 42%")).toBeInTheDocument();
    act(() => report(null));
    expect(screen.getByText("Baixando atualização...")).toBeInTheDocument();
    expect(tauriApi.stopAnalyses).not.toHaveBeenCalled();

    downloading.resolve();
    expect(
      await screen.findByText("O aplicativo será fechado para instalar a atualização."),
    ).toBeInTheDocument();
    expect(tauriApi.stopAnalyses).toHaveBeenCalledOnce();
    expect(install).not.toHaveBeenCalled();

    await act(async () => stopping.resolve());
    expect(install).toHaveBeenCalledOnce();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("mostra o erro do download e tenta de novo", async () => {
    const user = userEvent.setup();
    download.mockRejectedValueOnce("assinatura inválida");
    render(<UpdateBanner update={selfUpdate} />);

    await user.click(await button("Atualizar agora"));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Não foi possível atualizar o aplicativo: assinatura inválida",
    );
    expect(install).not.toHaveBeenCalled();
    await user.click(await button("Abrir Releases"));
    expect(tauriApi.openReleasesPage).toHaveBeenCalledOnce();

    await user.click(await button("Tentar novamente"));
    await vi.waitFor(() => expect(install).toHaveBeenCalledOnce());
    expect(download).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("tenta de novo com o mesmo pacote e, se falhar outra vez, baixa um novo", async () => {
    const user = userEvent.setup();
    install
      .mockRejectedValueOnce(new Error("sem permissão"))
      .mockRejectedValueOnce(new Error("pacote perdido"));
    render(<UpdateBanner update={selfUpdate} />);

    await user.click(await button("Atualizar agora"));
    expect(await screen.findByRole("alert")).toHaveTextContent("sem permissão");
    await user.click(await button("Tentar novamente"));

    expect(await screen.findByText(/pacote perdido/)).toBeInTheDocument();
    expect(install).toHaveBeenCalledTimes(2);
    expect(download).toHaveBeenCalledOnce();

    await user.click(await button("Tentar novamente"));
    await vi.waitFor(() => expect(install).toHaveBeenCalledTimes(3));
    expect(download).toHaveBeenCalledTimes(2);
  });

  it("volta a permitir análises se a instalação falha", async () => {
    const user = userEvent.setup();
    let failInstall: (reason: Error) => void = () => {};
    install.mockReturnValue(new Promise((_, reject) => (failInstall = reject)));
    render(<UpdateBanner update={selfUpdate} />);

    await user.click(await button("Atualizar agora"));
    await vi.waitFor(() => expect(install).toHaveBeenCalledOnce());
    expect(tauriApi.allowAnalyses).not.toHaveBeenCalled();

    await act(async () => failInstall(new Error("sem permissão")));
    expect(tauriApi.allowAnalyses).toHaveBeenCalledOnce();
    expect(screen.getByRole("alert")).toHaveTextContent("sem permissão");
  });

  it("instalada sem conseguir reabrir, pede para fechar e abrir o app", async () => {
    const user = userEvent.setup();
    render(<UpdateBanner update={selfUpdate} />);

    await user.click(await button("Atualizar agora"));

    expect(
      await screen.findByText(
        "A atualização v0.3.0 foi instalada. Feche e abra o aplicativo para usá-la.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(tauriApi.allowAnalyses).toHaveBeenCalledOnce();
  });

  it("ignora progresso que chega depois do fim do download", async () => {
    const user = userEvent.setup();
    let report: (percent: number | null) => void = () => {};
    download.mockImplementation(async (onProgress) => {
      report = onProgress;
    });
    vi.mocked(tauriApi.isAnalysisRunning).mockResolvedValueOnce(false).mockResolvedValue(true);
    render(<UpdateBanner update={selfUpdate} />);

    await user.click(await button("Atualizar agora"));
    expect(await button("Interromper e atualizar")).toBeInTheDocument();
    act(() => report(100));

    expect(await button("Interromper e atualizar")).toBeInTheDocument();
    expect(screen.queryByText(/Baixando/)).not.toBeInTheDocument();
  });

  it("não instala se as análises não param a tempo", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.stopAnalyses).mockRejectedValue("a análise em andamento não parou");
    render(<UpdateBanner update={selfUpdate} />);

    await user.click(await button("Atualizar agora"));

    expect(await screen.findByRole("alert")).toHaveTextContent("a análise em andamento não parou");
    expect(install).not.toHaveBeenCalled();
  });

  describe("com análise em andamento", () => {
    const warning =
      "Há análises em andamento. Atualizar agora vai interrompê-las; o que já foi analisado será salvo, e o resto continua pendente.";

    it("pergunta antes de baixar, e Depois não baixa nem interrompe", async () => {
      const user = userEvent.setup();
      vi.mocked(tauriApi.isAnalysisRunning).mockResolvedValue(true);
      render(<UpdateBanner update={selfUpdate} />);

      await user.click(await button("Atualizar agora"));
      expect(await screen.findByText(warning)).toBeInTheDocument();
      await user.click(await button("Depois"));

      expect(await button("Atualizar agora")).toBeEnabled();
      expect(download).not.toHaveBeenCalled();
      expect(tauriApi.stopAnalyses).not.toHaveBeenCalled();
      expect(install).not.toHaveBeenCalled();
    });

    it("depois de confirmar, atualiza sem perguntar de novo", async () => {
      const user = userEvent.setup();
      vi.mocked(tauriApi.isAnalysisRunning).mockResolvedValue(true);
      render(<UpdateBanner update={selfUpdate} />);

      await user.click(await button("Atualizar agora"));
      await user.click(await button("Interromper e atualizar"));

      await vi.waitFor(() => expect(install).toHaveBeenCalledOnce());
      expect(download).toHaveBeenCalledOnce();
      expect(tauriApi.stopAnalyses).toHaveBeenCalledOnce();
    });

    it("pergunta se a análise começou durante o download, e Depois guarda o pacote", async () => {
      const user = userEvent.setup();
      vi.mocked(tauriApi.isAnalysisRunning).mockResolvedValueOnce(false).mockResolvedValue(true);
      render(<UpdateBanner update={selfUpdate} />);

      await user.click(await button("Atualizar agora"));
      expect(await screen.findByText(warning)).toBeInTheDocument();
      expect(download).toHaveBeenCalledOnce();
      await user.click(await button("Depois"));
      expect(tauriApi.stopAnalyses).not.toHaveBeenCalled();
      expect(install).not.toHaveBeenCalled();

      await user.click(await button("Atualizar agora"));
      await user.click(await button("Interromper e atualizar"));
      await vi.waitFor(() => expect(install).toHaveBeenCalledOnce());
      expect(download).toHaveBeenCalledOnce();
    });
  });
});
