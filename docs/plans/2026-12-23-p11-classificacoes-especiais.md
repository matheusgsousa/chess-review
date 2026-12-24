# Plano: P11 — Classificações especiais e Capivarada (`0.6.0`)

- **Spec:** [2026-12-23-p11-classificacoes-especiais.md](../specs/2026-12-23-p11-classificacoes-especiais.md)
- **Status:** Aguardando aprovação

**Cuidados:**
- Um teste por vez, Red → Green. Cada fatia termina com as suítes verdes, commit e push.
- O `src-tauri` só compila no CI: toda fatia que muda uma assinatura usada por ele o ajusta no mesmo commit, e o CI é conferido antes da fatia seguinte.
- Testes da UI sempre em `/tmp/chess-review-ui-test/` (sincronizado via `rsync -a --delete --exclude node_modules --exclude dist`), nunca rodar `npm` dentro de `ui/`.
- Nenhum teste consulta a API do chess.com. Só nomes fictícios (`JogadorA`, `JogadorB`).
- Sempre conferir `cargo fmt --all --check && cargo fmt --manifest-path src-tauri/Cargo.toml --check`.

**Comandos:** `cargo test --workspace`, `cargo fmt --all --check`, `cargo fmt --manifest-path src-tauri/Cargo.toml --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `bash scripts/tests/release-assets.test.sh` na raiz; `npm test && npm run build` em `/tmp/chess-review-ui-test/`.

## Fatias (TDD: Red → Green)

1. [ ] **Migration 4 (`user_version = 4`), `docs/banco-de-dados.md` e `SUMMARY_VERSION = 4`:** adicionar as 8 colunas inteiras anuláveis em `game_summaries` (`white_brilliant`, `white_great`, `white_forced`, `white_miss`, `black_brilliant`, `black_great`, `black_forced`, `black_miss`), o gatilho `analyses_deleted`, `Store::delete_analysis`, atualizar `docs/banco-de-dados.md`, ver `crates/core/tests/banco_de_dados.rs` falhar e passar, e subir `SUMMARY_VERSION` para `4`. Testes: `crates/core/tests/store.rs`, `crates/core/tests/banco_de_dados.rs`.
2. [ ] **`MultiPV 2` no motor (`engine.rs`):** adicionar `second_score: Option<Score>` e `second_uci: Option<String>` em `Analysis` (com `#[serde(default, skip_serializing_if = "Option::is_none")]`), `multipv: u32 = 2` em `EngineOptions`, envio de `setoption name MultiPV value 2` em `UciEngine` e parsing de `multipv 1` / `multipv 2` preservando compatibilidade com JSON antigo. Teste: `crates/core/tests/engine.rs`.
3. [ ] **11 classes de lance em `classify.rs`:** adicionar `Forced`, `Brilliant`, `Great`, `Miss` a `MoveClass`; implementar `Forced` (1 lance legal, precedência máxima, `effective_loss = 0.0`), `Brilliant` (SEE / captura legal via `shakmaty` sobre `N/B/R/Q` com `see_gain >= 2`, `ep_before` por Elo, vantagem material `< 6`, `ep_after >= 0.45` sem mate), `Great` (`second_score`, gap por Elo, `ep_second < 0.75`, `ep_after >= 0.35`), `Miss` (`loss > 0.10`, erro anterior `prev_loss >= 0.12` com `ep_before >= 0.65` ou `Mate(1..=5)` recém-disponível, `ep_after >= 0.30`; colapso `< 0.20` ou mate contra fica `Blunder`) e precedência completa. Testes: `crates/core/tests/classify.rs`.
4. [ ] **Serviço, fila de reanálise e comando Tauri:** atualizar `MoveCounts` (11 campos), `compute_summary`, `get_dashboard_stats`, `ReviewPayload.has_multipv`, implementar `reanalyse_game` (limpa análise e enfileira com `urgent: true` na frente da `AnalysisQueue`) e expor o comando `reanalyse_game` em `src-tauri/src/lib.rs`. Testes: `crates/core/tests/service.rs`, `crates/core/tests/analyses.rs`.
5. [ ] **UI completa (tokens, Revisão e Dashboard):** adicionar `--move-brilliant`, `--move-great`, `--move-forced`, `--move-miss` em `tokens.css`; atualizar `api/tauri.ts` e `moveClass.ts` (11 classes, `+` em `Excellent`, `"Capivarada"` / `"Capivaradas"` / `"é uma capivarada"` em `Blunder`); ajustar `MoveCard`, `EvalChart`, nota + botão `"Reanalisar"` em `ReviewScreen` quando `analysed && !has_multipv`, e `MoveDistribution` com todas as 11 classes em grade de 2 colunas em telas largas e 1 coluna em telas estreitas. Testes: `ui/src/`.
6. [ ] **Conferência visual nos 5 viewports:** validar `ReviewScreen` e `DashboardScreen` em `900x640`, `1200x800`, `1366x768` (125% e 150%) e `1920x1080`, ajustando quebras/overflow se necessário.
7. [ ] **Bump `0.6.0` e fechamento:** atualizar versão para `0.6.0` nos manifestos e lockfiles (`crates/core/Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.lock`, `ui/package.json`, `ui/package-lock.json`, `packaging/arch/PKGBUILD`), rodar `release-assets.test.sh` e todas as suítes.

## Verificação final

- [ ] Suítes, formatação, clippy, build da UI e CI verdes, inclusive `src-tauri` em Windows e Linux.
- [ ] Critérios de aceite da spec conferidos um a um.
- [ ] QA, Docs Agent (`README.md`, `CHANGELOG.md`, status da spec para `Implementada` e do plano para `Concluído`), Ops Agent e Reviewer no head final.
- [ ] Merge na `main` e tag `v0.6.0` (sob confirmação do orquestrador/usuário).
