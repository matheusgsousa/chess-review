# Plano: P12 — Período em Partidas, 7 dias no Dashboard e sincronização atual (`0.7.0`)

- **Spec:** [2026-12-25-p12-periodo-e-sincronizacao.md](../specs/2026-12-25-p12-periodo-e-sincronizacao.md)
- **Status:** Não iniciado (aguarda o sinal do usuário)

**Cuidados:**
- Um teste por vez, Red → Green. Cada fatia termina com as suítes verdes, commit e push.
- O `src-tauri` só compila no CI: confira o CI depois das fatias que mudam o core.
- Testes da UI sempre em `/tmp/chess-review-ui-test/` (`rsync -a --delete --exclude node_modules --exclude dist ui/ /tmp/chess-review-ui-test/`). Nunca rode `npm` dentro de `ui/`.
- Nenhum teste consulta a API do chess.com nem espera de verdade: use o `on_sleep` injetado. Só `JogadorA` e `JogadorB`.

**Comandos:** `cargo test --workspace`, `cargo fmt --all --check`, `cargo fmt --manifest-path src-tauri/Cargo.toml --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `bash scripts/tests/release-assets.test.sh` na raiz; `npm test && npm run build` em `/tmp/chess-review-ui-test/`.

## Fatias (TDD: Red → Green)

1. [ ] **Idade da cópia no `HttpSource`:** criar `MonthArchive` e `ChessComSource::archive` com implementação padrão, sobrescrever no `HttpSource` e ler `Age` e `max-age` (folga de 10 s), inclusive em 404 e 410. Teste: `crates/core/tests/chesscom.rs` (o `spawn_http_server` já aceita cabeçalhos).
2. [ ] **Novas consultas e fechamento seguro:** em `sync_with_sleep_hook`, usar `archive`, consultar de novo após 2, 4 e 6 s (limite por sincronização) e fechar o mês por `is_closed(now - idade)`. Adicionar `SyncReport.stale_secs`. Um teste por vez, nesta ordem: segunda cópia fresca; sempre velha; dois meses abertos; erro e 429; cópia menor; cancelamento na espera; mês recém-fechado; mês antigo sem espera. Teste: `crates/core/tests/chesscom.rs`.
3. [ ] **Aviso na UI:** `stale_secs` em `api/tauri.ts` e nos relatórios dos testes, e texto em `formatSyncOutcome` (`lib/sync.tsx`). Teste: `ui/src/lib/sync.test.tsx`.
4. [ ] **7 dias no Dashboard:** `DashboardRange::Days7` no core. Na UI, `lib/period.ts` com `PERIOD_OPTIONS`, usado pelo `DashboardScreen`. Testes: `crates/core/tests/service.rs`, `ui/src/screens/DashboardScreen.test.tsx`.
5. [ ] **Período no filtro de partidas:**
   - primeiro, com a suíte verde, fixar o relógio em `GameListScreen.test.tsx` e `App.test.tsx` (`vi.useFakeTimers({ toFake: ["Date"] })` em 2026-12-20, com restauração no fim), porque as fixtures usam datas fixas;
   - depois, `periodStart`, o campo `period` (padrão `7d`), `filterGames(..., now)` e o controle **Período** em `GamesFilters`.

   Testes: `ui/src/lib/period.test.ts`, `ui/src/lib/games.test.ts`, `ui/src/screens/GameListScreen.test.tsx`, `ui/src/App.test.tsx`.
6. [ ] **Lote e lista vazia:** período no texto de confirmação, mensagens de lista vazia, **Ver todas as datas** e **Limpar filtros** em `GamesTable` e `GameListScreen`. Teste: `ui/src/screens/GameListScreen.test.tsx`.
7. [ ] **Conferência visual:** barra de filtros, lista vazia, confirmação do lote e Dashboard em 900x640 e 1366x768, com dados fictícios. Se a barra passar de 3 linhas em 900x640, reduzir espaços ou esconder só visualmente os rótulos dos controles, mantendo o `aria-label`.
8. [ ] **Bump `0.7.0`:** `crates/core/Cargo.toml`, `Cargo.lock`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` (só os pacotes do projeto), `src-tauri/tauri.conf.json`, `ui/package.json`, `ui/package-lock.json` e `packaging/arch/PKGBUILD`. Rodar `release-assets.test.sh` e todas as suítes.

## Verificação final

- [ ] Suítes, formatação, clippy, build da UI e CI verdes, inclusive `src-tauri` em Windows e Linux.
- [ ] Critérios de aceite da spec conferidos um a um.
- [ ] QA, Docs Agent (`README.md`, `CHANGELOG.md`, regra de fechamento de `sync_months` em `docs/banco-de-dados.md`, status da spec e do plano), Ops Agent e Reviewer no head final.
