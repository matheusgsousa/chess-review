# Plano: P8 — Visual novo, barra lateral e Revisão

- **Spec:** [2026-12-23-p8-redesign-revisao.md](../specs/2026-12-23-p8-redesign-revisao.md)
- **Branch:** `feat/redesign-review`
- **Status:** Concluído em 2026-12-23, com itens [não verificados no app real](#não-verificado-no-app-real)

**Cuidados:**
- Um teste por vez, Red → Green. Cada fatia termina com as suítes verdes, commit e push.
- Testes da UI em uma cópia de `ui/` fora do repositório, com `npm ci`. Não alterar o `package-lock.json`, exceto pela versão na fatia 9.
- O pacote do usuário é referência: adaptar cada arquivo às decisões da seção 2.7 da spec. Não trazer Dashboard, filtros, Brilhante nem CSS sem uso.

**Comandos:** `cargo test --workspace`, `cargo fmt --all --check` e `cargo clippy --workspace --all-targets -- -D warnings` na raiz; `npm test && npm run build` na cópia da UI.

## Fatias (TDD: Red → Green)

### Core

1. [x] **Avaliação das brancas:** `PositionEval`, `initial_eval` e `eval_after`. Casos: cp após lance de cada lado, mate em N, mate no tabuleiro para os dois vencedores, afogamento e análise parcial. Teste: `crates/core/tests/service.rs`.
2. [x] **Melhor lance em SAN:** `best_san` com roque, promoção, xeque e `best_uci` vazio. Teste: `service.rs`.
3. [x] **Abertura:** `OpeningBook::opening_of` e `opening` no payload; `contains_fen` inalterado. Testes: `crates/core/tests/book.rs` (novo) e `service.rs`.
4. [x] **Usuário e PGN:** `user_color` e `pgn`; partida analisada antes da P8 lida sem motor. Teste: `service.rs`.

### UI

5. [x] **Casca:** `AppShell`, `Sidebar`, `Icon`, tokens e CSS base; aviso de atualização na coluna de conteúdo; Partidas e Configurações com as classes novas e rolagem interna; estado vazio da Revisão. A tela de Revisão atual continua funcionando dentro da casca. Testes: `App.test.tsx`, mais os atuais de Partidas, Configurações e aviso.
6. [x] **Análise que sobrevive à navegação:** `useAnalysis` acima das telas, ligado à Revisão atual. Casos: sair e voltar, não iniciar duas vezes, concluir fora da tela, falhar e cancelar. Teste: `App.test.tsx`.
7. [x] **Revisão, tabuleiro:** tipos em `api/tauri.ts`; peças Cburnett em SVG, com licença, crédito no README e em Configurações; tabuleiro que escala, com selo e seta; barra de avaliação; barras dos jogadores com material e relógio; orientação e "você"; abre na posição inicial. Testes: `lib/chess.test.ts`, `lib/format.test.ts` e `ReviewScreen.test.tsx`.
8. [x] **Revisão, painel:** cabeçalho, cartão do lance com "Capivara", tabela, gráfico ou bloco de análise, controles, teclado e copiar PGN. Remover `styles.css` e os componentes antigos sem uso. Teste: `ReviewScreen.test.tsx`.

### Versão

9. [x] **`0.3.0`:** os cinco manifestos, `Cargo.lock`, `src-tauri/Cargo.lock` e `ui/package-lock.json`, só nas linhas de versão. O teste de versões já existe em `crates/core/tests/updater.rs`.

## Verificação final

- [ ] Suítes, build e CI verdes, inclusive a compilação do `src-tauri` em Windows e Linux.
- [ ] Critérios de aceite conferidos um a um. O QA lista o que depende do app aberto no Windows ou no AppImage.
- [x] Docs Agent: README, AGENTS.md ("Erro grave" → "Capivara"), CHANGELOG, uma decisão em `docs/decisions/` sobre a abordagem e os status da spec e do plano.
- [ ] Ops Agent e Reviewer no head final; merge.
- [ ] Tag `v0.3.0` depois do merge e conferência dos arquivos da Release.
- [ ] **Usuário, no Windows:** atualizar da `0.2.1` pelo botão e abrir uma partida já analisada.

## Não verificado no app real

Os testes da UI rodam em jsdom, sem medir layout, e o CI só compila o app. Falta conferir com ele aberto:

- tabuleiro, peças e contraste no WebView2 (Windows) e no WebKitGTK (AppImage), a 1200x800 e a 900x640, com e sem o aviso de atualização (critérios 9 e 12);
- cópia do PGN para o clipboard nos dois sistemas (critério 8);
- atualização da `0.2.1` para a `0.3.0` pelo botão, e uma partida já analisada aberta depois dela (critérios 2 e 10);
- análise com o Stockfish real ao trocar de tela, cancelar e retomar (critério 7).
