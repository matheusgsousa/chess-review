import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "./api/tauri";
import { App } from "./App";

vi.mock("./api/tauri");

describe("App", () => {
  beforeEach(() => {
    vi.resetAllMocks();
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
  });
});
