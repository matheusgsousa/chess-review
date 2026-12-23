import { Icon, type IconName } from "../ui/Icon";
import { Piece } from "../ui/Piece";

export type Page = "dashboard" | "games" | "review" | "settings";

interface SidebarProps {
  page: Page;
  onNavigate: (page: Page) => void;
}

export function Sidebar({ page, onNavigate }: SidebarProps) {
  const item = (name: Page, icon: IconName, text: string, fullName?: string) => (
    <button
      type="button"
      className="sidebar__item"
      aria-label={fullName}
      aria-current={page === name ? "page" : undefined}
      onClick={() => onNavigate(name)}
    >
      <Icon name={icon} size={22} strokeWidth={1.8} />
      <span>{text}</span>
    </button>
  );

  return (
    <nav className="sidebar" aria-label="Navegação principal">
      <div className="sidebar__logo">
        <Piece code="N" />
      </div>
      {item("dashboard", "dashboard", "Dashboard")}
      {item("games", "list", "Partidas")}
      {item("review", "review", "Revisão")}
      <div className="sidebar__spacer" />
      {item("settings", "settings", "Config.", "Configurações")}
    </nav>
  );
}
