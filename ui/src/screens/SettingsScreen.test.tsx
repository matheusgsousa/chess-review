import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as tauriApi from "../api/tauri";
import { SettingsScreen } from "./SettingsScreen";

vi.mock("../api/tauri");

describe("SettingsScreen", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("mostra a licença das peças", async () => {
    vi.mocked(tauriApi.getSettings).mockResolvedValue({
      stockfish_path: "",
      depth: 18,
      threads: 2,
      hash_mb: 128,
      chesscom_user: "",
    });
    render(<SettingsScreen />);

    await userEvent.click(await screen.findByText("Créditos e licenças"));

    expect(screen.getByText(/Copyright © 2006-2007 Colin M\.L\. Burnett/)).toBeVisible();
    expect(screen.getByText(/Redistributions in binary form must reproduce/)).toBeVisible();
  });

  it("carrega configurações iniciais, valida entradas e salva alterações", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.getSettings).mockResolvedValueOnce({
      stockfish_path: "C:\\stockfish\\stockfish.exe",
      depth: 18,
      threads: 2,
      hash_mb: 128,
      chesscom_user: "JogadorA",
    });
    vi.mocked(tauriApi.saveSettings).mockResolvedValueOnce();

    render(<SettingsScreen />);

    const pathInput = await screen.findByLabelText(/Caminho do Stockfish/i);
    const depthInput = screen.getByLabelText(/Profundidade/i);
    const threadsInput = screen.getByLabelText(/Threads/i);
    const hashInput = screen.getByLabelText(/Memória Hash/i);
    const userInput = screen.getByLabelText(/Usuário do chess\.com/i);

    expect(pathInput).toHaveValue("C:\\stockfish\\stockfish.exe");
    expect(depthInput).toHaveValue(18);
    expect(threadsInput).toHaveValue(2);
    expect(hashInput).toHaveValue(128);
    expect(userInput).toHaveValue("JogadorA");

    // Validação: profundidade < 1
    await user.clear(depthInput);
    await user.type(depthInput, "0");
    await user.click(screen.getByRole("button", { name: "Salvar configurações" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/profundidade/i);
    expect(tauriApi.saveSettings).not.toHaveBeenCalled();

    // Validação: threads fora de 1..=64
    await user.clear(depthInput);
    await user.type(depthInput, "20");
    await user.clear(threadsInput);
    await user.type(threadsInput, "65");
    await user.click(screen.getByRole("button", { name: "Salvar configurações" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/threads/i);
    expect(tauriApi.saveSettings).not.toHaveBeenCalled();

    // Validação: hash_mb fora de 16..=4096
    await user.clear(threadsInput);
    await user.type(threadsInput, "4");
    await user.clear(hashInput);
    await user.type(hashInput, "8");
    await user.click(screen.getByRole("button", { name: "Salvar configurações" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/hash/i);
    expect(tauriApi.saveSettings).not.toHaveBeenCalled();

    // Corrige e salva
    await user.clear(hashInput);
    await user.type(hashInput, "256");
    await user.clear(userInput);
    await user.type(userInput, "NovoUsuario");
    await user.click(screen.getByRole("button", { name: "Salvar configurações" }));

    await waitFor(() => {
      expect(tauriApi.saveSettings).toHaveBeenCalledWith({
        stockfish_path: "C:\\stockfish\\stockfish.exe",
        depth: 20,
        threads: 4,
        hash_mb: 256,
        chesscom_user: "NovoUsuario",
      });
      expect(screen.getByRole("status")).toHaveTextContent(/salvas/i);
    });
  });

  it("exibe modo embutido, seleciona executável, restaura padrão e testa o motor", async () => {
    const user = userEvent.setup();
    vi.mocked(tauriApi.getSettings).mockResolvedValueOnce({
      stockfish_path: "",
      depth: 18,
      threads: 2,
      hash_mb: 128,
      chesscom_user: "JogadorA",
    });
    vi.mocked(tauriApi.pickEngineExecutable).mockResolvedValueOnce("/opt/sf/stockfish");
    vi.mocked(tauriApi.probeEngine).mockResolvedValueOnce({
      found: true,
      path: "/usr/lib/chess-review/resources/stockfish",
      source: "embutido",
      name: "Stockfish 19",
      author: "the Stockfish developers",
      error: null,
    });

    render(<SettingsScreen />);

    expect(await screen.findByText(/Stockfish 19 embutido \(automático\)/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Escolher executável..." }));
    await waitFor(() => {
      expect(screen.getByLabelText(/Caminho do Stockfish/i)).toHaveValue("/opt/sf/stockfish");
    });

    await user.click(screen.getByRole("button", { name: "Usar padrão embutido" }));
    expect(screen.getByLabelText(/Caminho do Stockfish/i)).toHaveValue("");
    expect(screen.getByText(/Stockfish 19 embutido \(automático\)/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Testar motor" }));
    await waitFor(() => {
      expect(tauriApi.probeEngine).toHaveBeenCalledWith("");
      expect(screen.getByText(/Motor ativo:/i)).toBeInTheDocument();
      expect(screen.getByText("Stockfish 19")).toBeInTheDocument();
    });
  });

  it("não sugere usuário e permite salvar com o campo vazio", async () => {
    const user = userEvent.setup();
    const settings = {
      stockfish_path: "",
      depth: 18,
      threads: 2,
      hash_mb: 128,
      chesscom_user: "",
    };
    vi.mocked(tauriApi.getSettings).mockResolvedValueOnce(settings);
    vi.mocked(tauriApi.saveSettings).mockResolvedValueOnce();

    render(<SettingsScreen />);

    const userInput = await screen.findByLabelText(/Usuário do chess\.com/i);
    expect(userInput).toHaveValue("");
    expect(userInput).toHaveAttribute("placeholder", "Seu nome de usuário no chess.com");
    expect(userInput).toHaveAccessibleDescription(/opcional.*sincronizar/i);

    await user.click(screen.getByRole("button", { name: "Salvar configurações" }));
    await waitFor(() => {
      expect(tauriApi.saveSettings).toHaveBeenCalledWith(settings);
      expect(screen.getByRole("status")).toHaveTextContent(/salvas/i);
    });
  });

  it("não inventa um usuário quando as configurações não podem ser lidas", async () => {
    vi.mocked(tauriApi.getSettings).mockRejectedValueOnce(new Error("banco indisponível"));

    render(<SettingsScreen />);

    expect(await screen.findByLabelText(/Usuário do chess\.com/i)).toHaveValue("");
    expect(screen.getByRole("alert")).toHaveTextContent(/banco indisponível/i);
  });

  describe("Atualizações", () => {
    const appInfo = { version: "0.2.0", can_self_update: true };

    beforeEach(() => {
      vi.mocked(tauriApi.getSettings).mockResolvedValue({
        stockfish_path: "",
        depth: 18,
        threads: 2,
        hash_mb: 128,
        chesscom_user: "",
      });
      vi.mocked(tauriApi.getAppInfo).mockResolvedValue(appInfo);
    });

    async function checkNow() {
      const user = userEvent.setup();
      await user.click(await screen.findByRole("button", { name: "Verificar atualizações" }));
    }

    it("mostra a versão atual sem consultar a rede", async () => {
      render(<SettingsScreen />);

      expect(await screen.findByText("Versão atual: v0.2.0")).toBeInTheDocument();
      expect(tauriApi.checkForAppUpdate).not.toHaveBeenCalled();
    });

    it("informa que o app está atualizado", async () => {
      vi.mocked(tauriApi.checkForAppUpdate).mockResolvedValue({ appInfo, update: null });
      render(<SettingsScreen />);

      await checkNow();

      expect(await screen.findByRole("status")).toHaveTextContent(
        "Você já está na versão mais recente.",
      );
    });

    it("informa a versão nova", async () => {
      vi.mocked(tauriApi.checkForAppUpdate).mockResolvedValue({
        appInfo,
        update: { version: "0.3.0", notes: null },
      });
      render(<SettingsScreen />);

      await checkNow();

      expect(await screen.findByRole("status")).toHaveTextContent("Versão v0.3.0 encontrada");
    });

    it("mostra o erro da verificação manual", async () => {
      vi.mocked(tauriApi.checkForAppUpdate).mockRejectedValue("sem rede");
      render(<SettingsScreen />);

      await checkNow();

      expect(await screen.findByRole("alert")).toHaveTextContent(
        "Não foi possível verificar atualizações: sem rede",
      );
    });
  });
});
