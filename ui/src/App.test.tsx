import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { StrictMode } from "react";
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
});
