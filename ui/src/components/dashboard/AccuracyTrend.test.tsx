import { act, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AccuracyTrend } from "./AccuracyTrend";

const points = [
  { game_id: 1, date: "2026.12.10", accuracy: 81.2 },
  { game_id: 2, date: "2026.12.12", accuracy: 87.8 },
];

describe("AccuracyTrend", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("o gráfico é um grupo, para o leitor de tela alcançar os pontos", () => {
    render(<AccuracyTrend points={points} onOpen={() => {}} />);

    // Um role="img" esconderia tudo o que está dentro dele.
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    const chart = screen.getByRole("group", { name: /Evolução da precisão/ });
    expect(within(chart).getAllByRole("button", { name: /Precisão/ })).toHaveLength(2);
  });

  it("ocupa todo o espaço do cartão, sem distorcer nem sobrar margem", () => {
    let resize!: ResizeObserverCallback;
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(callback: ResizeObserverCallback) {
          resize = callback;
        }
        observe() {}
        disconnect() {}
      },
    );
    render(<AccuracyTrend points={points} onOpen={() => {}} />);

    act(() =>
      resize(
        [{ contentRect: { width: 838, height: 252 } } as ResizeObserverEntry],
        {} as ResizeObserver,
      ),
    );

    const chart = screen.getByRole("group", { name: /Evolução da precisão/ });
    expect(chart).toHaveAttribute("viewBox", "0 0 838 252");
    const last = within(chart).getAllByRole("button")[1];
    expect(Number(last.getAttribute("cx"))).toBeGreaterThan(800);
  });
});
