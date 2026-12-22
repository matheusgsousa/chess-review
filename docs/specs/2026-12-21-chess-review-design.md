# Spec: chess-review (design geral e MVP)

- **Status:** Aprovada (2026-12-21)
- **Data:** 2026-12-21

## Contexto

- **Problema:** quem joga no chess.com guarda partidas em uma coleção de análises do chess.com e quer uma "revisão de partida" própria, lance a lance, no nível do chess.com (Melhor, Excelente, Bom, Imprecisão, Erro, Erro grave, Livro...), calculada com Stockfish.
- **Fatos levantados:**
  - O chess.com **não tem webhook**. A API pública (PubAPI, somente leitura, sem autenticação) lista partidas por jogador e mês: `GET https://api.chess.com/pub/player/{usuario}/games/{AAAA}/{MM}` (JSON com `pgn`, `url`, `uuid`, `time_class`, `end_time`...). Coleções de análise **não** estão na API.
  - O PGN exportado do site (partida inventada no mesmo formato em `crates/core/tests/fixtures/sample-game.pgn`) traz lances e relógio (`[%clk]`, `[%timestamp]`), **sem avaliações**. A classificação depende de um motor.
- **Plataforma:** app desktop **Tauri 2** (backend Rust + frontend React/TypeScript/Vite), alvo Windows. O núcleo Rust é desenvolvido e testado no container Linux; o build do `.exe` é feito no Windows.
- **Stockfish:** binário instalado pelo usuário; o app guarda o caminho nas configurações e conversa por **UCI** (processo filho, stdin/stdout).
- **Persistência:** SQLite local (partidas, PGN, análises, configurações).
- **Idioma da UI:** português (BR).
- **Repositório:** novo, `repos/chess-review`, com o padrão do agent-kit (SDD, TDD, 6 agentes).
- **Estado atual do ambiente:** o container não tem Rust/cargo nem Stockfish; ambos precisam ser instalados antes da fase de código (decisão de ambiente, ver Plano de testes).

## Requisitos

Divisão em **porções** (uma spec filha por porção, na ordem; esta spec define o todo e o contrato do núcleo):

1. **P1: núcleo de PGN (implementada).** Ler um PGN do chess.com (várias partidas ou uma), extraindo cabeçalhos (jogadores, ratings, resultado, data, `Link`, ECO, controle de tempo) e a lista de lances (SAN, UCI, FEN antes/depois, relógio por lance). Rejeitar lances ilegais com erro claro.
2. **P2: cliente Stockfish (UCI) (implementada).** Iniciar o processo, `uci`/`isready`, configurar `Threads`/`Hash`/`MultiPV`, analisar uma FEN com `depth` ou `movetime` configurável (padrão depth 18) e devolver, por posição: pontuação (cp ou mate, do ponto de vista de quem joga), melhor lance e linha principal. Encerrar o processo sem deixar zumbi.
3. **P3: classificação (implementada).** Converter avaliações em **Expected Points (EP)** e classificar cada lance do jogador: `Livro`, `Melhor`, `Excelente`, `Bom`, `Imprecisão`, `Erro`, `Erro grave`. Calcular **precisão %** por lado e a série de avaliação para o gráfico.
4. **P4: persistência e sincronização (implementada).** SQLite com migrações; importar PGN manual; sincronizar partidas do usuário informado em Configurações (sem padrão) pela PubAPI (mês atual e anterior ao abrir o app), listando as novas (deduplicação por `uuid`/`Link`); guardar a análise para não refazer.
5. **P5: UI (Tauri + React) (implementada).** Lista de partidas (com botão Sincronizar e importar PGN), tela de revisão: tabuleiro, navegação lance a lance (teclado), lista de lances com ícone e classe, barra de avaliação, gráfico de avaliação, melhor lance sugerido (seta) nos erros, precisão % dos dois lados, progresso da análise (cancelável), tela de configurações (caminho do Stockfish, profundidade, usuário).
6. **Fase 2 (fora do MVP, só registrada):** `Brilhante`, `Ótimo`, `Perdeu chance`; estatísticas agregadas entre partidas.

**Regras de classificação (MVP, valores ajustáveis em um único módulo de constantes):**
- `EP(cp) = 1 / (1 + 10^(-cp/400))` (mate vira EP 1 ou 0). `perda = EP_melhor − EP_jogado`, do ponto de vista de quem jogou.
- Limiares iniciais: `Melhor` = lance igual ao melhor do motor; `Excelente` perda ≤ 0,02; `Bom` ≤ 0,05; `Imprecisão` ≤ 0,10; `Erro` ≤ 0,20; `Erro grave` > 0,20. Aproximam a documentação pública do chess.com e serão calibrados contra a revisão do chess.com de uma partida do chess.com escolhida por quem testa (não versionada).
- `Livro`: lance dentro de abertura reconhecida por tabela ECO embutida (dataset aberto lichess `chess-openings`, CC0).
- Precisão %: fórmula tipo Lichess sobre a perda de EP (aproximação; o chess.com não publica a sua).

## Não-requisitos

- Webhook ou push do chess.com (não existe); acesso à coleção de análises por API ou scraping (proibido: exige login e fere os termos).
- Login, senha ou cookie do chess.com; qualquer segredo no app.
- Embutir ou distribuir o Stockfish (o usuário instala).
- Brilhante, Ótimo, Perdeu chance, estatísticas agregadas, treino de aberturas, jogar contra o motor, multi-usuário, nuvem, versão web, macOS/Linux como alvo oficial.
- Análise automática em segundo plano de todas as partidas (só sob demanda, ao abrir a partida).
- Paridade exata de números com o chess.com (o alvo é a mesma categoria na grande maioria dos lances, não o mesmo centipawn).

## Critérios de aceite

1. Importar `crates/core/tests/fixtures/sample-game.pgn` produz 1 partida com `JogadorA` (brancas, 1200) × `JogadorB` (pretas, 1250), resultado `0-1`, e os 28 lances completos com FEN e relógio corretos.
2. Com um Stockfish configurado, analisar essa partida gera, para cada lance, avaliação antes/depois, melhor lance, classe e a precisão % dos dois lados; reabrir a partida usa o cache (sem rodar o motor de novo).
3. Lance idêntico ao melhor do motor é `Melhor`; um lance que passa de EP 0,60 para 0,30 é `Erro grave`; lances dentro da tabela ECO são `Livro`.
4. Sincronizar com a PubAPI lista só partidas novas do usuário configurado e não duplica ao sincronizar de novo; sem internet, o app abre normalmente e mostra erro amigável.
5. PGN inválido, Stockfish ausente/caminho errado e processo do motor que morre geram mensagens claras em português, sem travar a UI.
6. Cancelar a análise encerra o motor e mantém as posições já calculadas.
7. Toda a suíte (`cargo test` no núcleo e `npm test` na UI) passa; o app compila no Windows com `npm run tauri build`.

## Contrato

**Estrutura:** workspace Cargo com `crates/core` (lógica pura, sem Tauri), `src-tauri` (comandos e eventos finos) e `ui/` (React + TS + Vite).

**Seams públicos do `core` (Rust):**
```rust
// P1
fn parse_pgn(text: &str) -> Result<Vec<Game>, PgnError>;
struct Game { headers: Headers, moves: Vec<Ply> }
struct Ply { san: String, uci: String, fen_before: String, fen_after: String, clock_ms: Option<u32>, color: Color }

// P2
trait Engine { fn analyse(&mut self, fen: &str, limit: Limit) -> Result<Analysis, EngineError>; }
struct UciEngine; // implementa Engine sobre processo Stockfish
struct Analysis { score: Score /* Cp(i32) | Mate(i32) */, best_uci: String, pv: Vec<String>, depth: u32 }

// P3
fn classify(game: &Game, evals: &[Analysis], book: &OpeningBook) -> Review;
struct Review { plies: Vec<PlyReview>, accuracy_white: f32, accuracy_black: f32 }
struct PlyReview { class: MoveClass, ep_before: f32, ep_after: f32, best_uci: String }
enum MoveClass { Book, Best, Excellent, Good, Inaccuracy, Mistake, Blunder }

// P4
trait ChessComSource { fn games(&self, user: &str, year: u16, month: u8) -> Result<Vec<RemoteGame>, SyncError>; }
struct Store; // SQLite: upsert_game, get_review, save_review, settings
```
A classificação é uma função pura (entra Game + avaliações, sai Review): testável sem motor e sem rede. O `Engine` e o `ChessComSource` são traits, com *fakes* nos testes.

**Comandos Tauri (UI → backend), JSON:** `sync_games()`, `import_pgn(text)`, `list_games()`, `get_review(game_id)`, `analyse_game(game_id)` (emite eventos `analysis-progress {done,total}`), `cancel_analysis(game_id)`, `get_settings()`, `save_settings(...)`. A UI nunca toca o SQLite nem o processo do motor.

**Rede:** só `api.chess.com` (HTTPS, com `User-Agent` identificando o app), somente leitura, sem credenciais. **SQLite:** apenas queries parametrizadas (`rusqlite`). **Dependências candidatas:** `shakmaty` (regras e SAN/UCI), `pgn-reader`, `rusqlite`, `reqwest`, `serde`, `tauri` 2; UI com `react-chessboard` ou equivalente e `chess.js`.

## Plano de testes

- **TDD por porção, nos seams acima, fatias Red → Green.**
- **P1:** `parse_pgn` com o PGN de exemplo (`crates/core/tests/fixtures/sample-game.pgn`) e PGNs mínimos: lance ilegal, cabeçalho faltando, relógio ausente, várias partidas.
- **P2:** `UciEngine` contra um **motor falso** (script que responde protocolo UCI) para o parsing de `info`/`bestmove`, mate, timeout e processo morto; 1 teste de integração com Stockfish real, marcado `#[ignore]` e rodado quando `STOCKFISH_PATH` existir.
- **P3:** tabela de casos de `classify` com avaliações sintéticas (cada limiar, mate, lance igual ao melhor, livro), propriedades (precisão entre 0 e 100; jogo perfeito ≈ 100).
- **P4:** `Store` em SQLite em memória (upsert idempotente, cache de análise); `ChessComSource` com resposta JSON fictícia no formato da PubAPI (fixture) e fake de erro de rede.
- **P5:** testes de componentes (Vitest + Testing Library) com os comandos Tauri simulados; QA roda o app de ponta a ponta no Windows com uma partida do chess.com escolhida por quem testa (não versionada) e compara a revisão com a do chess.com (calibração dos limiares).
- **Ambiente:** instalar Rust (rustup) e, para os testes reais, Stockfish no container; o build do `.exe` e a validação visual são no Windows.

## Adendo P3 (contrato implementado)

- `classify(&Game, &[Analysis], &OpeningBook) -> Result<Review, ClassifyError>`: `evals` tem `lances + 1` entradas (posição antes de cada lance, mais a final; fim de jogo usa `Mate(0)` ou `Cp(0)`). Pontuações sempre do ponto de vista de quem joga na posição.
- `PlyReview` ganhou `white_ep_after` (série do gráfico). Precisão do jogo = média da precisão por lance (fórmula tipo Lichess sobre a perda de EP).
- `OpeningBook::embedded()` usa o dataset `lichess-org/chess-openings` (CC0) em `crates/core/data/`.

## Adendo P4 (contrato implementado)

- `Store` (`crates/core/src/store.rs`): SQLite com `user_version` (migrações idempotentes para `games`, `analyses` e `settings`), `open(&Path)`, `open_in_memory()`, `insert_game_if_new(&str, &Headers, &str) -> Result<bool, StoreError>`, `list_games() -> Result<Vec<GameRow>, StoreError>`, `game_pgn(i64) -> Result<Option<String>, StoreError>`, `save_analysis(i64, &[Analysis]) -> Result<(), StoreError>`, `get_analysis(i64) -> Result<Option<Vec<Analysis>>, StoreError>`, `get_setting(&str) -> Result<Option<String>, StoreError>` e `set_setting(&str, &str) -> Result<(), StoreError>`.
- `GameRow { id: i64, key: String, white: String, black: String, white_elo: Option<u32>, black_elo: Option<u32>, result: String, date: Option<String>, link: Option<String>, time_control: Option<String>, analysed: bool }`.
- `ImportReport { new_games: usize, total_games: usize }` e `import_pgn(store: &Store, text: &str) -> Result<ImportReport, StoreError>` (tudo ou nada no parse; deduplicação por `Link` ou hash FNV-1a do PGN).
- `ChessComSource::games(&self, user: &str, year: u16, month: u8) -> Result<Vec<RemoteGame>, SyncError>`, `sync_recent(source: &dyn ChessComSource, store: &Store, user: &str, today: (u16, u8)) -> Result<ImportReport, SyncError>` (busca mês atual e anterior, usando `RemoteGame.url` como fallback de chave quando o PGN não traz `Link`) e `HttpSource::new(contact: &str)` (cliente HTTP real via `ureq` com `User-Agent` `chess-review/0.1 (<contact>)`).
