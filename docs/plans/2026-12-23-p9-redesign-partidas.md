# Plano: P9 — Partidas com filtros, sincronização por período e análise em lote

- **Spec:** [2026-12-23-p9-redesign-partidas.md](../specs/2026-12-23-p9-redesign-partidas.md)
- **Status:** Em andamento (Parte A implementada; Parte B pendente)

**Entrega:** dois PRs, uma versão (spec, seção 2.8).

| Parte | Branch | Fatias |
|---|---|---|
| A: dados, sincronização e tabela | `feat/redesign-partidas` | 1 a 9 |
| B: análise em lote e `0.4.0` | `feat/analise-em-lote`, criada da `main` depois do merge da A | 10 a 16 |

**Cuidados:**
- Um teste por vez, Red → Green. Cada fatia termina com as suítes verdes, commit e push.
- O `src-tauri` só compila no CI: toda fatia que muda uma assinatura usada por ele o ajusta no mesmo commit, e o CI é conferido antes da fatia seguinte.
- Testes da UI em uma cópia de `ui/` fora do repositório. O `package-lock.json` só muda na versão.
- Nenhum teste consulta a API do chess.com. Só nomes fictícios.

**Comandos:** `cargo test --workspace`, `cargo fmt --all --check` e `cargo clippy --workspace --all-targets -- -D warnings` na raiz; `npm test && npm run build` na cópia da UI.

## Parte A

### Core

1. [x] **PGN:** `read_games`, `[FEN]`, `initial_fen`, variantes e FEN inválida. `import_pgn` pula a ilegível e conta; `split_raw_games` sai. `collect_fens` parte de `initial_fen`. Testes: `tests/pgn.rs`, `tests/store.rs`.
2. [x] **Falha do motor salva:** `analyse_game` grava em qualquer saída. Teste: `tests/service.rs`.
3. [x] **Migration 2, `docs/banco-de-dados.md` e `tests/banco_de_dados.rs`**, no mesmo commit. Ver o teste do documento falhar uma vez. Casos: banco vazio, banco da `0.3.0` com dados, análise com `[FEN]` apagada, gatilhos. Testes: `tests/store.rs`, `tests/banco_de_dados.rs`.
4. [x] **Lista:** `GameRow` novo, cálculo dos resumos, resultado do usuário e `AnalysisStatus`. `list_games` fora da thread principal. A tela atual passa a ler `analysis`, sem mudar o visual. Testes: `tests/service.rs`, `GameListScreen.test.tsx`.
5. [x] **Sincronização no core:** `Month`, `months`, janela de 90 dias, histórico, mês fechado, transação por mês, puladas, interrupção, espera do 429 e cancelamento. Teste: `tests/chesscom.rs`.
6. [x] **`HttpSource`:** status, `Retry-After`, tempo máximo e corpo de até 64 MB, contra um servidor local. Comandos `sync_games { range }` e `cancel_sync`, evento `sync-progress`. Teste: `tests/chesscom.rs`.

### UI

7. [x] **Sincronização acima das telas:** `lib/sync.tsx`, progresso, cancelar, histórico com confirmação, avisos de puladas e de interrupção, automática só ao abrir e ao mudar o usuário. Testes: `App.test.tsx`, `GameListScreen.test.tsx`.
8. [x] **Tabela e filtros:** `lib/games.ts`, `Segmented`, `GamesFilters`, `GamesTable`, "Mostrar mais", contadores e estado preservado. "Analisar" na linha usa o `useAnalysis` atual. Remover o CSS de `.game-list` e `.game-row`. Testes: `lib/games.test.ts`, `GameListScreen.test.tsx`, `App.test.tsx`.
9. [x] **Revisão:** posição inicial vinda de `initial_fen` e rótulo do tabuleiro no fim da partida. Testes: `lib/chess.test.ts`, `ReviewScreen.test.tsx`.

**Fechamento da A:** QA, Docs Agent (CHANGELOG em "Não publicado", README), Ops (migration com cópia de um banco da `0.3.0`), Reviewer e merge. Sem tag.

## Parte B

10. [ ] **Rede de segurança:** testes do evento atrasado e da remoção do listener no `lib/analysis.tsx` atual, antes de mudá-lo. Ver cada um falhar com a proteção retirada. Teste: `lib/analysis.test.tsx`.
11. [ ] **Fila no core:** `AnalysisQueue` com ordem, sem duplicar, um motor por vez, eventos, cancelar uma e todas. Teste: `tests/analyses.rs`.
12. [x] **Prioridade e falhas:** individual à frente do lote, falha isolada, motor ausente e três falhas seguidas. Teste: `tests/analyses.rs`.
13. [ ] **Parar, retomar e ritmo:** `stop_all` que pausa, `allow_new` que retoma, tempo esgotado e `analysis_pace`. Os quatro casos atuais de `tests/analyses.rs` continuam cobertos.
14. [ ] **Comandos e provider:** comandos e evento da seção 5.5, `lib/analysis.tsx` sobre a fila, `"queued"` na Revisão, novo texto do aviso de atualização. `AnalysisRegistry`, `analyse_game` (comando) e `ANALYSIS_CANCELLED` saem. Testes: `lib/analysis.test.tsx`, `App.test.tsx`, `ReviewScreen.test.tsx`, `UpdateBanner.test.tsx`.
15. [ ] **Lote na tela:** botão com a contagem, confirmação com estimativa, `BatchBar`, status por linha, cancelar uma e todas, motivo da parada. Testes: `lib/games.test.ts`, `GameListScreen.test.tsx`.
16. [ ] **`0.4.0`:** os cinco manifestos e os três lockfiles, só nas linhas de versão.

## Verificação final

- [ ] Suítes, build e CI verdes, inclusive o `src-tauri` em Windows e Linux.
- [ ] Critérios de aceite conferidos um a um, com a lista do que depende do app aberto.
- [ ] Lote com Stockfish real: um processo só, cancelamento e retomada.
- [ ] Docs Agent: README, AGENTS.md (link para `docs/banco-de-dados.md`), CHANGELOG, decisões (resumo gravado, fila no core), status da spec e do plano.
- [ ] Ops Agent e Reviewer no head final; merge; tag `v0.4.0` e conferência da Release.
- [ ] **Usuário, no Windows:** copiar o banco, atualizar da `0.3.0` pelo botão, conferir a lista, sincronizar, rodar um lote e pedir uma análise individual no meio.
