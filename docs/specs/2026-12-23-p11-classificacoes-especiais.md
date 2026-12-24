# Spec: P11 — Classificações especiais e Capivarada

- **Data:** 2026-12-23
- **Status:** Implementada
- **Plano:** [../plans/2026-12-23-p11-classificacoes-especiais.md](../plans/2026-12-23-p11-classificacoes-especiais.md)

## 1. Contexto

- **Onde roda:** app desktop Tauri 2, no Windows (WebView2) e no Linux (WebKitGTK). Versão desta entrega: `0.6.0`.
- **Stack:** `crates/core` (Rust, SQLite via `rusqlite`, `shakmaty`), `src-tauri` (casca fina) e `ui/` (React 19, TypeScript, Vite). Nenhuma dependência nova.
- **Estado atual:** a P10 (`0.5.0`) entregou o Dashboard com `game_summaries` (`user_version = 3`, `SUMMARY_VERSION = 3`) e as 7 classes básicas de lance (`Book`, `Best`, `Excellent`, `Good`, `Inaccuracy`, `Mistake`, `Blunder`). O motor `UciEngine` ainda roda com `MultiPV` padrão `1` e grava apenas `score` e `best_uci` em `Analysis`.
- **Referências oficiais:** artigos do Chess.com `8572705` (*How are moves classified? What is a 'blunder' or 'brilliant,' etc.?*) e `8584089` (*How does Game Review work?*).
- **Restrições:** o `src-tauri` não compila no container; o CI o compila em Windows e Linux. Os testes da UI rodam em uma cópia de `ui/` em `/tmp/`. O repositório é público: só nomes fictícios (`JogadorA`, `JogadorB`). Nenhum teste consulta a API real.

## 2. Requisitos

### 2.1 Pacote completo de 11 classes de lance (`MoveClass`)

As 11 classes, seus glifos, cores, textos na UI (português BR) e regras de classificação em `crates/core/src/classify.rs` são:

1. **`Forced`** (`→`, cinza `#8b8984` / `--move-forced`, label `"Forçado"`, plural `"Forçados"`, frase `"é forçado"`):
   - Exatamente **1 lance legal** na posição antes do lance (`pos_before.legal_moves().len() == 1`).
   - Tem **precedência máxima** sobre todas as outras classes (inclusive `Book` e `Best`) e usa `effective_loss = 0.0` no cálculo de precisão.
2. **`Book`** (`≡`, marrom `#a88865` / `--move-book`, label `"Livro"`, plural `"Livro"`, frase `"é teoria (livro)"`):
   - Posição após o lance presente em `OpeningBook` (quando não é `Forced`). Usa `effective_loss = 0.0`.
3. **`Brilliant`** (`!!`, turquesa `#1bada6` / `--move-brilliant`, label `"Brilhante"`, plural `"Brilhantes"`, frase `"é brilhante"`):
   - Fora do livro e não forçado;
   - Aprovado pelo motor: `ply.uci == best_uci || loss <= 0.02`;
   - Não termina em posição ruim: `ep_after >= 0.45` e o lance não leva mate imediato/forçado (`evals[i + 1].score` não é `Score::Mate(n)` com `n > 0` para o oponente, nem `Score::Mate(0)` contra quem jogou);
   - **Não estava ganho sem o lance** (0.6.1): o EP da **alternativa** respeita o teto por Elo. A alternativa é a 2ª linha, se o lance jogado é o melhor do motor; senão, é a melhor linha. Assim, o sacrifício que força o mate conta quando sem ele a posição não estava ganha. Sem 2ª linha (análise antiga), o teto vale para `ep_before`.
     - Teto pelo Elo do jogador no PGN (`white_elo` ou `black_elo`):
       - `< 1000`: `0.95`
       - `1000..1600`: `0.92`
       - `1600..2000`: `0.88`
       - `>= 2000`: `0.84`
       - Sem Elo no PGN (fallback): `0.90`
     - Sem vantagem material prévia `>= +6` pontos na posição antes do lance (`Q=9, R=5, B=3, N=3, P=1`).
   - **Bom sacrifício de peça** (*good piece sacrifice*): cavalo (`N`), bispo (`B`), torre (`R`) ou dama (`Q`), **nunca apenas peão**, com perda líquida `>= 2` pontos. A qualidade (torre por cavalo ou bispo) conta.
     - A perda líquida é a melhor captura do oponente, menos o que o lance jogado capturou, menos a melhor **peça** (`N/B/R/Q`) que capturamos em resposta, em qualquer casa. Se recuperamos o material, é troca ou contra-ataque. Capturar um peão ou dar mate em resposta não desconta: continua sacrifício. O peão capturado pelo próprio lance jogado desconta.
     - A peça pode ser a que se moveu ou outra, deixada pendurada. A pendurada só conta se podia ser salva: existe um lance legal depois do qual nenhuma peça se perde por 2 pontos ou mais, **sem** descontar o que esse lance captura.
   - **No final**, o sacrifício precisa também ser o único lance bom, com o critério do `Great` (faixa do resultado e diferença mínima). Final é a posição sem damas, ou com no máximo 13 pontos em peças, sem contar peões, de cada lado. Fora do final, pode ser um de vários lances bons. Sem 2ª linha, não há Brilhante no final, porque não dá para saber se o lance é o único.
   - Não conta o **lance repetido**: o mesmo lance, na mesma posição (tabuleiro, vez, roque e en passant), já jogado antes na partida. Vale também para `Great`, por exemplo num xeque perpétuo. É escolha nossa: os artigos não falam disso.
4. **`Great`** (`!`, azul `#6493b9` / `--move-great`, label `"Grande lance"`, plural `"Grandes lances"`, frase `"é um grande lance"`):
   - Fora do livro, não forçado e não `Brilliant`;
   - Aprovado pelo motor: `ply.uci == best_uci || loss <= 0.02`;
   - É o **único lance bom em posição crítica** (0.6.1): o resultado muda. O lance jogado e a alternativa (a mesma do `Brilliant`) ficam em faixas diferentes, com a do jogado melhor, e a diferença de EP alcança o mínimo. Sem 2ª linha, não há Grande lance.
     - Faixas, com `band` pelo Elo do jogador: **ganha** se `EP >= 0.5 + band`, **perdida** se `EP <= 0.5 - band`, **igual** entre as duas.

       | Elo | `band` | Ganha a partir de | Perdida até | Diferença mínima |
       |---|---|---|---|---|
       | `<= 1399` | `0.15` | `0.65` (cerca de +1,1 peão) | `0.35` | `0.15` |
       | `1400..=1999` | `0.18` | `0.68` (cerca de +1,3) | `0.32` | `0.18` |
       | `>= 2000` | `0.20` | `0.70` (cerca de +1,5) | `0.30` | `0.20` |
       | sem Elo | `0.17` | `0.67` (cerca de +1,2) | `0.33` | `0.17` |

     - Com Elo baixo, a faixa da igualdade é mais estreita, e mais lances contam.
     - Não conta a **recaptura simples** (captura na mesma casa em que o oponente acabou de capturar) nem o **mate em 1**, nem o lance repetido (como no `Brilliant`). As exclusões são escolha nossa: os artigos do Chess.com não falam delas para Grande lance. O mais próximo é a frase "simple recaptures don't count", dita sobre Brilhante.
   - Referências das regras de `Brilliant` e `Great`:
     - <https://support.chess.com/en/articles/8572705-how-are-moves-classified-what-is-a-blunder-or-brilliant-etc>: o Brilhante é um bom sacrifício de peça, melhor ou quase melhor lance, que não deixa a posição ruim e sem o qual ela não estaria totalmente ganha; o Grande lance é crítico para o resultado (de perdida para igual, de igual para ganha, ou o único lance bom). Os dois são mais generosos com iniciantes.
     - <https://www.chess.com/article/view/how-to-play-a-brilliant-move>: no final, o sacrifício tem de ser o único lance bom; fora dele, pode ser um de vários.
     - Os limiares, as faixas e a definição de final são nossos. O Chess.com não publica os dele.
5. **`Best`** (`★`, verde `#81b64c` / `--move-best`, label `"Melhor"`, plural `"Melhor"`, frase `"é o melhor"`):
   - `ply.uci == best_uci || loss == 0.0` (quando não é `Forced`, `Book`, `Brilliant` ou `Great`). Usa `effective_loss = 0.0`.
6. **`Excellent`** (`+`, verde `#81b64c` / `--move-excellent`, label `"Excelente"`, plural `"Excelente"`, frase `"é excelente"`):
   - `loss <= 0.02`. **Troca o glifo antigo `!` por `+`** (porque `!` passa a ser do `Grande lance`).
7. **`Good`** (`✓`, verde-claro `#95b776` / `--move-good`, label `"Bom"`, plural `"Bom"`, frase `"é bom"`):
   - `loss <= 0.05`.
8. **`Inaccuracy`** (`?!`, amarelo `#f7c631` / `--move-inaccuracy`, label `"Imprecisão"`, plural `"Imprecisões"`, frase `"é uma imprecisão"`):
   - `0.05 < loss <= 0.10`. Mostra seta azul do melhor lance (`showsBestMove`).
9. **`Miss`** (`×`, coral `#e06c55` / `--move-miss`, label `"Chance perdida"`, plural `"Chances perdidas"`, frase `"é uma chance perdida"`):
   - `loss > 0.10`, deixando escapar oportunidade clara recém-oferecida pelo erro do oponente no meio-lance anterior:
     - `i >= 1` com `prev_loss >= 0.12` elevando `ep_before >= 0.65`, **ou** mate curto `Score::Mate(1..=5)` recém-disponível (não estava disponível antes do erro do oponente);
     - Sem colapsar para posição completamente perdida: `ep_after >= 0.30` (se colapsar para `ep_after < 0.20` ou mate contra, continua `Blunder`).
   - Mostra seta azul do melhor lance (`showsBestMove`) e marca no gráfico (`marked`).
10. **`Mistake`** (`?`, laranja `#e58f2a` / `--move-mistake`, label `"Erro"`, plural `"Erros"`, frase `"é um erro"`):
    - `0.10 < loss <= 0.20` (quando não é `Miss`). Mostra seta azul (`showsBestMove`) e marca no gráfico (`marked`).
11. **`Blunder`** (`??`, vermelho `#ca3431` / `--move-blunder`, label `"Capivarada"`, plural `"Capivaradas"`, frase `"é uma capivarada"`):
    - `loss > 0.20` (quando não é `Miss`). Mostra seta azul (`showsBestMove`) e marca no gráfico (`marked`).
    - **Renomeação na UI:** substituir `"Capivara"` / `"Capivaras"` / `"é uma capivara"` por `"Capivarada"` / `"Capivaradas"` / `"é uma capivarada"` em toda a interface.

### 2.2 Stockfish `MultiPV 2` e compatibilidade

- `UciEngine` passa a enviar `setoption name MultiPV value 2` por padrão (`EngineOptions.multipv: u32 = 2`) e extrair a 2ª linha (`multipv 2`) em `Analysis`:
  - `second_score: Option<Score>`
  - `second_uci: Option<String>`
  - Ambos serializados com `#[serde(default, skip_serializing_if = "Option::is_none")]`.
- **Compatibilidade retroativa:** partidas já analisadas em versões anteriores (`0.2.x`–`0.5.0`) continuam válidas como concluídas!
  - Ao abrir o app na `0.6.0`, `SUMMARY_VERSION` sobe de `3` para `4` e `ensure_summaries` recalcula os resumos sem chamar Stockfish: `Brilhante`, `Forçado` e `Chance perdida` aparecem imediatamente; `Grande lance` fica `0` nas análises antigas sem `MultiPV 2`.
- **`ReviewPayload` e botão "Reanalisar":**
  - `ReviewPayload` inclui `has_multipv: bool` (verdadeiro quando a partida analisada possui `second_score` em alguma posição com 2+ lances legais, ou quando a análise foi feita com `MultiPV 2`).
  - Na tela de **Revisão**, quando `analysed && !has_multipv`, exibir uma nota discreta explicando que a partida foi analisada sem 2ª linha e um botão **"Reanalisar"** que chama `reanalyse_game`, colocando a partida com `MultiPV 2` na frente da fila `AnalysisQueue`. A análise antiga só é substituída quando a nova termina (seção 5.4).

### 2.3 Interface (Revisão, Dashboard e Tokens)

- **Revisão:**
  - Selo no tabuleiro (`ClassBadge`), lista de lances (`MoveTable`) e cartão do lance (`MoveCard`) suportando todas as 11 classes.
  - `MoveCard` **não** exibe `"Melhor era ..."` para `Brilhante`, `Grande lance`, `Melhor`, `Livro` e `Forçado` (ou seja, exibe apenas quando `showsBestMove` é verdadeiro: `Inaccuracy`, `Mistake`, `Miss`, `Blunder`).
  - `EvalChart` exibe marcas para `Brilliant`, `Great`, `Mistake`, `Miss` e `Blunder` (`marked: true`).
- **Dashboard:**
  - O cartão `MoveDistribution` exibe **todas as 11 classes** (incluindo `Brilhante`, `Grandes lances`, `Forçados` e `Chances perdidas`, além de `Capivaradas`), em **grade de 2 colunas em telas largas** e **1 coluna em telas estreitas**.
  - A tabela de Partidas não muda.
- **Tokens CSS (`ui/src/styles/tokens.css`):**
  - Adicionar `--move-brilliant: #1bada6;`, `--move-great: #6493b9;`, `--move-forced: #8b8984;`, `--move-miss: #e06c55;`.
  - Sem hex solto em `ui/src/styles/app.css`.

## 3. Não-requisitos

- Alterar a tabela de Partidas (`GamesTable` / `GameRow`).
- Reanalisar automaticamente partidas antigas em segundo plano sem ação do usuário.
- Tornar `MultiPV` configurável na tela de Configurações.
- Alterar a fórmula base de precisão (`move_accuracy`), exceto garantir `effective_loss = 0.0` para `Forced` e `Book` (além de `Best`).
- Exportar ou compartilhar revisões.

## 4. Critérios de aceite

1. Todas as 11 variantes de `MoveClass` existem em `crates/core` e `ui/src/`, com precedência correta (`Forced` antes de `Book` e `Best`; `Brilliant` antes de `Great`, `Best` e `Excellent`; `Great` antes de `Best` e `Excellent`; `Miss` antes de `Mistake` e `Blunder`).
2. `Forced` detecta posições com exatamente 1 lance legal e usa `effective_loss = 0.0`.
3. `Brilliant` exige sacrifício de peça (`N/B/R/Q`, nunca apenas peão) com perda líquida `>= 2` pontos, descontada só a peça recuperada em resposta; peça pendurada que podia ser salva; `ply.uci == best_uci || loss <= 0.02`; `ep_after >= 0.45` sem levar mate; EP da alternativa até o teto por Elo (`0.95`/`0.92`/`0.88`/`0.84`/fallback `0.90`), ou `ep_before` quando não há 2ª linha; vantagem material prévia `< 6`; não repetir um lance já jogado na mesma posição; e, no final, ser o único lance bom.
4. `Great` exige 2ª linha, o lance jogado numa faixa de resultado melhor que a da alternativa, diferença mínima de EP por Elo (`0.15`/`0.18`/`0.20`/fallback `0.17`), não ser recaptura simples, mate em 1 nem lance repetido na mesma posição, e não ser `Forced`/`Book`/`Brilliant`.
5. `Miss` exige `loss > 0.10`, erro anterior do oponente (`i >= 1`, `prev_loss >= 0.12` com `ep_before >= 0.65`, ou `Score::Mate(1..=5)` recém-disponível) e `ep_after >= 0.30`; colapso para `< 0.20` ou mate contra continua `Blunder`.
6. `Excellent` usa o glifo `+` e `Blunder` exibe `"Capivarada"` / `"Capivaradas"` / `"é uma capivarada"` em toda a UI.
7. `UciEngine` envia `setoption name MultiPV value 2` por padrão e popula `second_score` e `second_uci`; análises antigas sem esses campos desserializam sem erro.
8. Bancos da `0.5.0` migram para `user_version = 4`, recalculam `game_summaries` (`SUMMARY_VERSION = 4`) sem chamar Stockfish, e `analyses_deleted` remove o resumo correspondente ao apagar uma análise.
9. `docs/banco-de-dados.md` e `crates/core/tests/banco_de_dados.rs` passam e refletem a Migration 4.
10. Na Revisão, partidas antigas (`analysed && !has_multipv`) exibem a nota discreta e o botão `"Reanalisar"`, que enfileira a partida na frente da `AnalysisQueue` e substitui a análise com `MultiPV 2` ao concluir. Falha e cancelamento aparecem na Revisão, e a análise antiga continua lá.
11. No Dashboard, `MoveDistribution` exibe todas as 11 classes em 2 colunas em telas largas e 1 coluna em telas estreitas.
12. Versão `0.6.0` nos manifestos/lockfiles, layout conferido nos 5 viewports (`900x640`, `1200x800`, `1366x768` em 125% e 150%, `1920x1080`) e todas as suítes verdes (`cargo test --workspace`, `cargo fmt --check`, `cargo clippy`, `release-assets.test.sh`, `npm test`, `npm run build`, CI Windows e Linux).

## 5. Contrato

Todos os comandos são locais, sem rota de rede nova, e a autorização não muda. A UI não acessa o banco nem o motor. Todo SQL usa parâmetros.

### 5.1 Motor (`crates/core/src/engine.rs`)

```rust
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Analysis {
    pub score: Score,
    pub best_uci: String,
    pub pv: Vec<String>,
    pub depth: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_score: Option<Score>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_uci: Option<String>,
}

#[derive(Debug, Clone)]
pub struct EngineOptions {
    pub threads: u32,
    pub hash_mb: u32,
    pub multipv: u32, // Default: 2
    pub response_timeout: Duration,
}
```

- `UciEngine::spawn` envia `setoption name MultiPV value <multipv>` quando `multipv > 1` (e por padrão `multipv = 2`).
- O parser UCI coleta `multipv 1` em `score`/`best_uci`/`pv` e `multipv 2` em `second_score`/`second_uci` da maior profundidade alcançada.

### 5.2 Classificação (`crates/core/src/classify.rs`)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MoveClass {
    Forced,
    Book,
    Brilliant,
    Great,
    Best,
    Excellent,
    Good,
    Inaccuracy,
    Mistake,
    Miss,
    Blunder,
}
```

- `classify(game: &Game, evals: &[Analysis], book: &OpeningBook) -> Result<Review, ClassifyError>` mantém a assinatura pública existente, usando `game.initial_fen`, `ply.fen_before`, `ply.fen_after`, `game.headers.white_elo`/`black_elo`, `evals[i - 1]` e `evals[i].second_score` para aplicar as regras da seção 2.1.

### 5.3 Banco de dados e Store (`crates/core/src/store.rs`)

- **Migration 4 (`user_version = 4`):** adiciona 8 colunas `INTEGER` anuláveis em `game_summaries` (`white_brilliant`, `white_great`, `white_forced`, `white_miss`, `black_brilliant`, `black_great`, `black_forced`, `black_miss`) e o gatilho `analyses_deleted` (`AFTER DELETE ON analyses BEGIN DELETE FROM game_summaries WHERE game_id = OLD.game_id; END;`).
- `SummaryOutput` e `GameSummaryRow` ganham os 8 campos `Option<u32>` correspondentes.
- **Documentação e teste do banco:** `docs/banco-de-dados.md` atualizado com `user_version = 4`, as 8 novas colunas e o gatilho `analyses_deleted`; `crates/core/tests/banco_de_dados.rs` continua validando tabelas, colunas, tipos, nulabilidade e chaves estrangeiras nos dois sentidos.

### 5.4 Serviço e Fila (`crates/core/src/service.rs`, `crates/core/src/analyses.rs`, `src-tauri/src/lib.rs`)

- `SUMMARY_VERSION` sobe de `3` para `4`. Na 0.6.1 sobe para `5`, pelas regras novas de `Brilliant` e `Great`: os resumos são recalculados sem o motor.
- `MoveCounts` passa a ter os 11 campos (`forced`, `book`, `brilliant`, `great`, `best`, `excellent`, `good`, `inaccuracy`, `mistake`, `miss`, `blunder`).
- `ReviewPayload` ganha `pub has_multipv: bool`.
- `AnalysisQueue::reanalyse(&self, game_id: i64)` enfileira a partida com prioridade na frente da `AnalysisQueue`, e `AppService::reanalyse_game_measured` a analisa do zero, à parte. **A análise salva só é trocada quando a nova termina** (0.6.1): cancelar, falha ou ausência do motor, outra partida na frente, pausa para atualização e fechar o app mantêm a antiga inteira. O que a reanálise já tinha feito se perde, e depois de uma pausa ela recomeça.
- Pedir a reanálise de uma partida que já está em reanálise não a recomeça.
- `has_multipv` só é verdadeiro se toda posição com dois ou mais lances legais tem a 2ª linha. Uma análise parcial antiga, concluída na 0.6.0, continua oferecendo Reanalisar.
- Novo comando Tauri em `src-tauri/src/lib.rs`: `reanalyse_game { game_id: i64 } -> Result<(), String>`.

### 5.5 UI (`ui/src/`)

- `api/tauri.ts`:
  - `MoveClass`: união com `"Forced" | "Book" | "Brilliant" | "Great" | "Best" | "Excellent" | "Good" | "Inaccuracy" | "Mistake" | "Miss" | "Blunder"`.
  - `MoveCounts`: 11 campos numéricos em `snake_case`.
  - `ReviewPayload`: `has_multipv: boolean`.
  - `reanalyseGame(gameId: number): Promise<void>`.
- `lib/moveClass.ts`: estilos, glifos, labels e `showsBestMove` / `marked` das 11 classes (`Excellent` com `"+"`, `Blunder` com `"Capivarada"` / `"é uma capivarada"`).
- `components/review/MoveCard.tsx`: exibe `"Melhor era ..."` somente quando `MOVE_CLASS[kind].showsBestMove` for verdadeiro.
- `components/review/EvalChart.tsx`: marca lances com `MOVE_CLASS[kind].marked` (`Brilliant`, `Great`, `Mistake`, `Miss`, `Blunder`).
- `screens/ReviewScreen.tsx`: quando `data.analysed && !data.has_multipv`, exibe nota discreta e botão `"Reanalisar"` acionando `reanalyseGame(gameId)`.
- `components/dashboard/MoveDistribution.tsx`: renderiza as 11 classes (com `"Capivaradas"`, `"Brilhantes"`, `"Grandes lances"`, `"Forçados"`, `"Chances perdidas"`).
- `styles/tokens.css` e `styles/app.css`: 4 tokens novos de cor e grade responsiva de 2 colunas (1 coluna em telas estreitas) para `.dist`.

## Modelo de dados

| Pergunta | Resposta |
|---|---|
| Fatos novos (o que alguém registra) | Nenhum fato novo de usuário. Apenas os campos opcionais `second_score` e `second_uci` dentro de `analyses.evals_json` (JSON) quando a análise é gerada ou reanalisada com `MultiPV 2`. |
| Resultados calculados, e onde são calculados | As 8 novas contagens por classe e por lado (`white_brilliant`, `white_great`, `white_forced`, `white_miss`, `black_brilliant`, `black_great`, `black_forced`, `black_miss`) em `game_summaries`, calculadas por `compute_summary` (`crates/core/src/service.rs`) a partir de `games.pgn` e `analyses.evals_json` sem chamar Stockfish. |
| O que muda com o tempo, e como a mudança não altera o passado | Se uma partida for reanalisada (`reanalyse_game`), a atualização em `analyses`, feita só ao concluir, dispara `analyses_updated`, apagando o cache em `game_summaries`. A subida de `SUMMARY_VERSION` (`3 → 4`) recalcula os resumos antigos sem apagar `analyses` já salvas. |
| Specs ainda não implementadas que usam o mesmo dado | Nenhuma. |
| Regras que o próprio banco garante | `game_summaries.game_id` mantém `PRIMARY KEY` e `ON DELETE CASCADE`; os gatilhos `analyses_inserted`, `analyses_updated` e o novo `analyses_deleted` garantem que `game_summaries` nunca fique obsoleto após escrita ou exclusão em `analyses`. As 8 colunas novas são `INTEGER` anuláveis. |
| Quem grava e quem lê | `ensure_summaries` grava em `game_summaries`; `list_games` e `get_dashboard_stats` leem `game_summaries`; a reanálise substitui a linha de `analyses` ao concluir (disparando `analyses_updated`). |
| O que acontece com as linhas que já existem | Linhas existentes de `game_summaries` ficam com `version = 3` e as 8 colunas novas `NULL`. Na primeira chamada a `list_games` ou `get_dashboard_stats`, `ensure_summaries` recalcula em blocos de 500 para `version = 4` sem chamar Stockfish (`Grande lance` fica `0` nas análises antigas sem `MultiPV 2`). |
| O que acontece ao restaurar um backup de antes da migration | `Store::init` aplica a Migration 4 (`user_version = 4`) na abertura e os resumos são recalculados automaticamente. Uma versão `0.5.0` ainda consegue abrir o banco migrado porque `ALTER TABLE ADD COLUMN` é compatível com `INSERT`/`SELECT` nominais e o gatilho `analyses_deleted` só atua em `DELETE`. |

Migration 4 (`crates/core/src/store.rs`):

```sql
ALTER TABLE game_summaries ADD COLUMN white_brilliant INTEGER;
ALTER TABLE game_summaries ADD COLUMN white_great INTEGER;
ALTER TABLE game_summaries ADD COLUMN white_forced INTEGER;
ALTER TABLE game_summaries ADD COLUMN white_miss INTEGER;
ALTER TABLE game_summaries ADD COLUMN black_brilliant INTEGER;
ALTER TABLE game_summaries ADD COLUMN black_great INTEGER;
ALTER TABLE game_summaries ADD COLUMN black_forced INTEGER;
ALTER TABLE game_summaries ADD COLUMN black_miss INTEGER;
CREATE TRIGGER analyses_deleted AFTER DELETE ON analyses BEGIN
    DELETE FROM game_summaries WHERE game_id = OLD.game_id;
END;
```

## 6. Plano de testes

- **Banco (`crates/core/tests/store.rs`, `crates/core/tests/banco_de_dados.rs`):**
  - Migration 4 em banco vazio e em banco `user_version = 3` com partidas e análises já gravadas;
  - Gatilho `analyses_deleted` apaga a linha em `game_summaries` ao remover de `analyses`;
  - `banco_de_dados.rs` falha se `docs/banco-de-dados.md` divergir do esquema após a Migration 4 e passa quando sincronizado.
- **Motor e Classificação (`crates/core/tests/engine.rs`, `crates/core/tests/classify.rs`):**
  - Parser UCI extrai `multipv 1` e `multipv 2` (`second_score`, `second_uci`); desserialização de JSON antigo sem esses campos funciona;
  - Casos positivos e negativos para `Forced`, `Book`, `Brilliant` (sacrifício de peça vs peão, teto por Elo, vantagem material prévia `>= 6`, `ep_after < 0.45`, mate forçado, qualidade, contra-ataque, peão capturado em resposta, peça pendurada, peça já perdida, final, lance repetido, ausência de `second_score`), `Great` (único lance que salva ou que ganha, mesma faixa, gap e faixas por Elo, recaptura simples, mate em 1, xeque repetido, ausência de `second_score`), `Best`, `Excellent`, `Good`, `Inaccuracy`, `Miss` (erro anterior `prev_loss >= 0.12` / `Mate(1..=5)`, colapso para `< 0.20` continua `Blunder`), `Mistake`, `Blunder` e todas as precedências.
- **Serviço e Fila (`crates/core/tests/service.rs`, `crates/core/tests/analyses.rs`):**
  - `compute_summary` e `get_dashboard_stats` preenchem os 11 campos de `MoveCounts` (incluindo bancos migrados da `0.5.0` sem `MultiPV 2`);
  - `ReviewPayload.has_multipv` verdadeiro quando há 2ª linha e falso em análises antigas;
  - `reanalyse_game` mantém a análise antiga até concluir a nova e coloca a partida na frente da `AnalysisQueue`.
- **UI (`ui/src/lib/moveClass.test.ts`, `ui/src/components/review/`, `ui/src/components/dashboard/MoveDistribution.test.tsx`, `ui/src/screens/ReviewScreen.test.tsx`):**
  - 11 classes em `MOVE_CLASS` (glifo `+` para `Excellent`, `"Capivarada"` / `"Capivaradas"` / `"é uma capivarada"` para `Blunder`);
  - `MoveCard` oculta `"Melhor era ..."` para `Brilliant`, `Great`, `Best`, `Book`, `Forced` e exibe para `Inaccuracy`, `Mistake`, `Miss`, `Blunder`;
  - `EvalChart` marca `Brilliant`, `Great`, `Mistake`, `Miss`, `Blunder`;
  - `ReviewScreen` exibe nota + botão `"Reanalisar"` quando `analysed && !has_multipv` e dispara `reanalyseGame`;
  - `MoveDistribution` exibe todas as 11 classes.
- **QA e conferência visual:**
  - Compilação `src-tauri` no CI (Windows e Linux);
  - Conferência visual nos 5 viewports (`900x640`, `1200x800`, `1366x768` em 125% e 150%, `1920x1080`) garantindo grade de 2 colunas em telas largas e 1 coluna em telas estreitas sem overflow horizontal;
  - Validação da `0.6.0` com banco real migrado da `0.5.0` e `release-assets.test.sh` verde.
