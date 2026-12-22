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
});
