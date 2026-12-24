import type { MoveClass } from "../../api/tauri";
import { MOVE_CLASS } from "../../lib/moveClass";

interface ClassBadgeProps {
  kind: MoveClass;
  /** Define o tamanho; sem ela, vale o da lista de lances. */
  className?: string;
}

interface Drawing {
  d: string;
  /** Espessura do traço. */
  width: number;
  filled?: boolean;
}

/** Símbolos em traço, num quadro de 24 com o centro em 12,12. A caixa de cada um tem esse
    mesmo centro. Como texto, a posição dependeria da fonte do sistema. */
const DRAWINGS: Record<MoveClass, Drawing> = {
  Brilliant: {
    d: "M8.6 6.4V13.3M8.6 17.6V17.6M15.4 6.4V13.3M15.4 17.6V17.6",
    width: 3,
  },
  Great: {
    d: "M12 5.8V12.7M12 18.2V18.2",
    width: 3.4,
  },
  Best: {
    d: "M12.00 4.58L14.17 9.80L19.80 10.25L15.51 13.92L16.82 19.42L12.00 16.47L7.18 19.42L8.49 13.92L4.20 10.25L9.83 9.80Z",
    width: 1,
    filled: true,
  },
  Excellent: {
    d: "M12 6.5V17.5M6.5 12H17.5",
    width: 3,
  },
  Good: {
    d: "M6.8 12.4L10.4 16L17.2 8",
    width: 3,
  },
  Book: {
    d: "M7 7.4H17M7 12H17M7 16.6H17",
    width: 2.2,
  },
  Forced: {
    d: "M6 12H18M13 7L18 12L13 17",
    width: 2.6,
  },
  Inaccuracy: {
    d: "M6.8 9.4C6.8 7.4 7.94 6.4 9.4 6.4C10.86 6.4 12 7.5 12 9.2C12 11.4 9.4 11.4 9.4 13.7M9.4 17.6V17.6M17.2 6.4V13.3M17.2 17.6V17.6",
    width: 2.5,
  },
  Mistake: {
    d: "M8.7 8.8C8.7 6.8 10.15 5.8 12 5.8C13.85 5.8 15.3 6.9 15.3 8.6C15.3 10.8 12 10.8 12 13.1M12 18.2V18.2",
    width: 2.9,
  },
  Miss: {
    d: "M7.6 7.6L16.4 16.4M16.4 7.6L7.6 16.4",
    width: 3,
  },
  Blunder: {
    d: "M5.2 9.4C5.2 7.4 6.21 6.4 7.5 6.4C8.79 6.4 9.8 7.5 9.8 9.2C9.8 11.4 7.5 11.4 7.5 13.7M7.5 17.6V17.6M14.2 9.4C14.2 7.4 15.21 6.4 16.5 6.4C17.79 6.4 18.8 7.5 18.8 9.2C18.8 11.4 16.5 11.4 16.5 13.7M16.5 17.6V17.6",
    width: 2.4,
  },
};

/** Símbolo da classe, decorativo: o nome dela aparece em texto ao lado. */
export function ClassBadge({ kind, className = "" }: ClassBadgeProps) {
  const { color, onColor } = MOVE_CLASS[kind];
  const { d, width, filled } = DRAWINGS[kind];
  return (
    <svg className={`class-badge ${className}`} viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="12" fill={color} />
      <path
        d={d}
        fill={filled ? onColor : "none"}
        stroke={onColor}
        strokeWidth={width}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
