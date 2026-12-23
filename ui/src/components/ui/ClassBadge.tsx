import type { MoveClass } from "../../api/tauri";
import { MOVE_CLASS } from "../../lib/moveClass";

interface ClassBadgeProps {
  kind: MoveClass;
  /** Define o tamanho; sem ela, vale o da lista de lances. */
  className?: string;
}

/** Símbolo da classe, decorativo: o nome dela aparece em texto ao lado. */
export function ClassBadge({ kind, className = "" }: ClassBadgeProps) {
  const { glyph, color, onColor } = MOVE_CLASS[kind];
  return (
    <span
      className={`class-badge ${className}`}
      style={{ background: color, color: onColor }}
      aria-hidden="true"
    >
      {glyph}
    </span>
  );
}
