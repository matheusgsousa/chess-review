import type { FilterAvailability, GamesFilterState } from "../../lib/games";
import { Icon } from "../ui/Icon";
import { Segmented } from "../ui/Segmented";

interface Props {
  value: GamesFilterState;
  availability: FilterAvailability;
  onChange: (v: GamesFilterState) => void;
}

export function GamesFilters({ value, availability, onChange }: Props) {
  const set = <K extends keyof GamesFilterState>(k: K, v: GamesFilterState[K]) =>
    onChange({ ...value, [k]: v });

  return (
    <div className="filter-bar" role="search">
      <label className="search-input">
        <Icon name="search" size={16} />
        <span className="sr-only">Buscar por oponente, abertura em inglês ou ECO</span>
        <input
          type="search"
          placeholder="Buscar por oponente, abertura (em inglês) ou ECO"
          value={value.query}
          onChange={(e) => set("query", e.target.value)}
        />
      </label>
      <Segmented
        label="Cor"
        value={value.color}
        disabled={availability.colorDisabledReason !== null}
        disabledReason={availability.colorDisabledReason}
        onChange={(v) => set("color", v)}
        options={[
          { value: "all", label: "Todas" },
          { value: "white", label: "Brancas" },
          { value: "black", label: "Pretas" },
        ]}
      />
      <Segmented
        label="Resultado"
        value={value.result}
        disabled={availability.resultDisabledReason !== null}
        disabledReason={availability.resultDisabledReason}
        onChange={(v) => set("result", v)}
        options={[
          { value: "all", label: "Todos" },
          { value: "win", label: "Vitória" },
          { value: "loss", label: "Derrota" },
          { value: "draw", label: "Empate" },
        ]}
      />
      <Segmented
        label="Status"
        value={value.status}
        onChange={(v) => set("status", v)}
        options={[
          { value: "all", label: "Todos" },
          { value: "analyzed", label: "Analisada" },
          { value: "pending", label: "Não analisada" },
        ]}
      />
    </div>
  );
}
