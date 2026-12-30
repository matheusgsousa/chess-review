import { describe, expect, it } from "vitest";
import { periodStart } from "./period";

describe("periodStart", () => {
  it("retorna null para all", () => {
    expect(periodStart("all", new Date("2026-12-20T12:00:00Z"))).toBeNull();
  });

  it("calcula limites em UTC para 7d, 30d e 90d", () => {
    const now = new Date("2026-12-20T12:00:00Z");
    expect(periodStart("7d", now)).toBe("2026.12.14");
    expect(periodStart("30d", now)).toBe("2026.11.21");
    expect(periodStart("90d", now)).toBe("2026.09.22");
  });

  it("cruza virada de mês e de ano em UTC", () => {
    const jan3 = new Date("2026-01-03T00:30:00Z");
    expect(periodStart("7d", jan3)).toBe("2025.12.28");
    expect(periodStart("30d", jan3)).toBe("2025.12.05");
  });
});
