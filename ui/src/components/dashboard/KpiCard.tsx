import type { ReactNode } from "react";

interface Props {
  eyebrow: string;
  value: ReactNode;
  sub: ReactNode;
}

export function KpiCard({ eyebrow, value, sub }: Props) {
  return (
    <div className="card kpi">
      <div className="kpi__eyebrow">{eyebrow}</div>
      <div className="kpi__value num">{value}</div>
      <div className="kpi__sub">{sub}</div>
    </div>
  );
}
