import { useEffect, useMemo, useRef } from "react";
import type { PlyData } from "../../api/tauri";
import { moveRows } from "../../lib/chess";
import { MOVE_CLASS } from "../../lib/moveClass";
import { ClassBadge } from "../ui/ClassBadge";

interface MoveTableProps {
  plies: PlyData[];
  /** Meio-lance ativo, a partir de 1; 0 = posição inicial. */
  current: number;
  onSelect: (ply: number) => void;
}

export function MoveTable({ plies, current, onSelect }: MoveTableProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const active = useRef<HTMLButtonElement>(null);
  const rows = useMemo(() => moveRows(plies), [plies]);

  useEffect(() => {
    if (current === 0) {
      if (scroller.current) scroller.current.scrollTop = 0;
    } else {
      // O jsdom não implementa scrollIntoView.
      active.current?.scrollIntoView?.({ block: "nearest" });
    }
  }, [current]);

  // O cartão do lance, um erro ou o aviso de atualização encolhem a tabela sem o
  // lance mudar. Com a altura parada, a rolagem é do usuário.
  useEffect(() => {
    let height: number | undefined;
    const observer = new ResizeObserver(([{ contentRect }]) => {
      if (height !== undefined && height !== contentRect.height) {
        active.current?.scrollIntoView?.({ block: "nearest" });
      }
      height = contentRect.height;
    });
    if (scroller.current) observer.observe(scroller.current);
    return () => observer.disconnect();
  }, []);

  const cell = (index: number | null) => {
    if (index === null) return <td />;
    const { san, review } = plies[index - 1];
    const selected = index === current;
    return (
      <td>
        <button
          ref={selected ? active : undefined}
          type="button"
          className="move-btn"
          aria-pressed={selected}
          aria-label={review ? `${san}, ${MOVE_CLASS[review.class].label}` : san}
          title={review ? MOVE_CLASS[review.class].label : undefined}
          onClick={() => onSelect(index)}
        >
          {review && <ClassBadge kind={review.class} />}
          <span>{san}</span>
        </button>
      </td>
    );
  };

  return (
    <div ref={scroller} className="move-table scroll">
      <table>
        <thead>
          <tr>
            <th scope="col">Nº</th>
            <th scope="col">Brancas</th>
            <th scope="col">Pretas</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.number}>
              <th scope="row">{row.number}.</th>
              {cell(row.White)}
              {cell(row.Black)}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
