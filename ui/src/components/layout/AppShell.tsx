import type { ReactNode } from "react";
import { Sidebar, type Page } from "./Sidebar";

interface AppShellProps {
  page: Page;
  onNavigate: (page: Page) => void;
  /** Aviso acima da tela. Ocupa altura própria: a tela usa o que sobra. */
  notice?: ReactNode;
  children: ReactNode;
}

/** Janela inteira: barra lateral fixa e, ao lado, o aviso e a tela atual. */
export function AppShell({ page, onNavigate, notice, children }: AppShellProps) {
  return (
    <div className="app-shell">
      <Sidebar page={page} onNavigate={onNavigate} />
      <div className="app-shell__content">
        {notice}
        <main className="app-shell__screen">{children}</main>
      </div>
    </div>
  );
}
