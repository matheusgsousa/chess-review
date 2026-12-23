# Plano: P10 — Dashboard (`0.5.0`)

- **Spec:** [2026-12-23-p10-redesign-dashboard.md](../specs/2026-12-23-p10-redesign-dashboard.md)
- **Status:** Em andamento

**Cuidados:**
- Um teste por vez, Red → Green. Cada fatia termina com as suítes verdes, commit e push.
- O `src-tauri` só compila no CI: toda fatia que muda uma assinatura usada por ele o ajusta no mesmo commit, e o CI é conferido antes da fatia seguinte.
- Testes da UI sempre em `/tmp/chess-review-ui-test/` (sincronizado via `rsync -a --delete --exclude node_modules --exclude dist`), nunca rodar `npm` dentro de `ui/`.
- Nenhum teste consulta a API do chess.com. Só nomes fictícios (`JogadorA`, `JogadorB`).
- Sempre conferir `cargo fmt --all --check && cargo fmt --manifest-path src-tauri/Cargo.toml --check`.

**Comandos:** `cargo test --workspace`, `cargo fmt --all --check`, `cargo fmt --manifest-path src-tauri/Cargo.toml --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `bash scripts/tests/release-assets.test.sh` na raiz; `npm test && npm run build` em `/tmp/chess-review-ui-test/`.

## Fatias (TDD: Red → Green)

1. [ ] **Migration 3, `docs/banco-de-dados.md` e recálculo `SUMMARY_VERSION = 3`:** adicionar as 14 colunas inteiras anuláveis em `game_summaries` (`white_book`..`white_blunder`, `black_book`..`black_blunder`), atualizar `docs/banco-de-dados.md`, ver `crates/core/tests/banco_de_dados.rs` falhar e passar, atualizar `compute_summary` e `SUMMARY_VERSION = 3` (compartilhando `ensure_summaries`). Testes: `crates/core/tests/store.rs`, `crates/core/tests/banco_de_dados.rs`, `crates/core/tests/service.rs`.
2. [ ] **`full_sync_user` na sincronização completa:** gravar `full_sync_user` em `settings` quando `sync_games` com `SyncRange::Full` concluir sem interrupção (`interrupted.is_none()`), em minúsculas. Teste: `crates/core/tests/chesscom.rs`.
3. [ ] **Agregação `get_dashboard_stats` no core + comando Tauri:** implementar `DashboardRange`, `DashboardStats`, `AccuracyPoint`, `MoveCounts`, `OpeningStat` e `AppService::get_dashboard_stats(range, now)` (sem usuário, exclusão de `user_color == None`, filtro civil `30d`/`90d`/`all`, `"—"`/`None` com 0 decididas, `accuracy_trend` cronológica com limite de 50, `move_distribution` sem Brilhante, `top_openings` top 10, `full_sync_complete`) e expor o comando `get_dashboard_stats` em `src-tauri/src/lib.rs` com `spawn_blocking`. Teste: `crates/core/tests/service.rs`.
4. [ ] **Sidebar, ícone `dashboard`, componentes, `DashboardScreen` e estilos:** adicionar `getDashboardStats` em `ui/src/api/tauri.ts`, item `Dashboard` acima de `Partidas` na `Sidebar` e ícone `dashboard` em `Icon.tsx`, `KpiCard`, `AccuracyTrend` (mouse + teclado), `MoveDistribution` (todas as 7 classes atuais, sem Brilhante), `OpeningsTable`, `DashboardScreen` (convite sem usuário, seletor de período preservado em `App.tsx` mantendo abertura do app em `Partidas` e Dashboard iniciando em `30d`, aviso de histórico incompleto em `Tudo`), `--text-3xl: 32px` em `tokens.css` e CSS responsivo em `app.css` sem hex solto. Testes: `ui/src/screens/DashboardScreen.test.tsx`, `ui/src/App.test.tsx`.
5. [ ] **Conferência visual nos 5 viewports:** validar o layout do Dashboard em `900x640`, `1200x800`, `1366x768` (125% e 150%) e `1920x1080`, ajustando quebras/scroll se necessário.
6. [ ] **Bump `0.5.0` e fechamento:** atualizar versão para `0.5.0` nos manifestos e lockfiles (`crates/core/Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.lock`, `ui/package.json`, `ui/package-lock.json`, `packaging/arch/PKGBUILD`), rodar `release-assets.test.sh` e todas as suítes.

## Verificação final

- [ ] Suítes, formatação, clippy, build da UI e CI verdes, inclusive `src-tauri` em Windows e Linux.
- [ ] Critérios de aceite da spec conferidos um a um.
- [ ] QA, Docs Agent (`README.md`, `CHANGELOG.md`, status da spec para `Implementada` e do plano para `Concluído`), Ops Agent e Reviewer no head final.
- [ ] Merge na `main` e tag `v0.5.0` (sob confirmação do orquestrador/usuário).
