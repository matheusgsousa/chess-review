import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { MoveClass } from "../../api/tauri";
import { MOVE_CLASS } from "../../lib/moveClass";
import { ClassBadge } from "./ClassBadge";

const ALL_CLASSES = Object.keys(MOVE_CLASS) as MoveClass[];

function badge(kind: MoveClass) {
  const { container } = render(<ClassBadge kind={kind} className="move-card__badge" />);
  const svg = container.querySelector("svg.class-badge.move-card__badge")!;
  const circle = svg.querySelector("circle")!;
  const path = svg.querySelector("path")!;
  return { container, svg, circle, path, number: (el: Element, name: string) => Number(el.getAttribute(name)) };
}

/** Caixa de um caminho com comandos absolutos M, L, H, V, C e Z. */
function pathBox(d: string) {
  const xs: number[] = [];
  const ys: number[] = [];
  let [x, y] = [0, 0];
  const to = (nx: number, ny: number) => {
    [x, y] = [nx, ny];
    xs.push(x);
    ys.push(y);
  };
  for (const [, command, args] of d.matchAll(/([A-Za-z])([^A-Za-z]*)/g)) {
    const n = (args.match(/-?[\d.]+/g) ?? []).map(Number);
    if (command === "M" || command === "L") for (let i = 0; i < n.length; i += 2) to(n[i], n[i + 1]);
    else if (command === "H") to(n[0], y);
    else if (command === "V") to(x, n[0]);
    else if (command === "C") {
      for (let i = 0; i < n.length; i += 6) {
        const [x0, y0] = [x, y];
        const at = (t: number, a: number, b: number, c: number, e: number) =>
          (1 - t) ** 3 * a + 3 * (1 - t) ** 2 * t * b + 3 * (1 - t) * t ** 2 * c + t ** 3 * e;
        for (let t = 1; t <= 100; t++) {
          to(at(t / 100, x0, n[i], n[i + 2], n[i + 4]), at(t / 100, y0, n[i + 1], n[i + 3], n[i + 5]));
        }
      }
    } else if (command !== "Z") throw new Error(`comando não previsto: ${command}`);
  }
  return { left: Math.min(...xs), right: Math.max(...xs), top: Math.min(...ys), bottom: Math.max(...ys) };
}

describe("ClassBadge", () => {
  it.each(ALL_CLASSES)("desenha %s sem texto, que dependeria da fonte do sistema", (kind) => {
    const { container, svg, circle, path } = badge(kind);
    expect(container.textContent).toBe("");
    expect(svg.getAttribute("aria-hidden")).toBe("true");
    expect(circle.getAttribute("fill")).toBe(MOVE_CLASS[kind].color);
    expect(path.getAttribute("stroke")).toBe(MOVE_CLASS[kind].onColor);
  });

  it.each(ALL_CLASSES)("o desenho de %s fica no centro do círculo e dentro dele", (kind) => {
    const { svg, circle, path, number } = badge(kind);
    const [cx, cy, r] = ["cx", "cy", "r"].map((name) => number(circle, name));
    expect(svg.getAttribute("viewBox")).toBe(`0 0 ${2 * cx} ${2 * cy}`);
    // O traço tem ponta e junta redondas: cresce igual para todos os lados.
    expect(path.getAttribute("stroke-linecap")).toBe("round");
    expect(path.getAttribute("stroke-linejoin")).toBe("round");
    const box = pathBox(path.getAttribute("d")!);
    expect((box.left + box.right) / 2).toBeCloseTo(cx, 1);
    expect((box.top + box.bottom) / 2).toBeCloseTo(cy, 1);
    const half = number(path, "stroke-width") / 2;
    expect((box.right - box.left) / 2 + half).toBeLessThan(r);
    expect((box.bottom - box.top) / 2 + half).toBeLessThan(r);
  });

  it("cada classe tem um desenho próprio", () => {
    const drawings = ALL_CLASSES.map((kind) => badge(kind).path.getAttribute("d"));
    expect(new Set(drawings).size).toBe(11);
  });
});
