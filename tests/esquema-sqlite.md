# Esquema SQLite (`chess-review.db`)

Contrato público do banco local conferido automaticamente por [`crates/core/tests/banco_de_dados.rs`](../crates/core/tests/banco_de_dados.md). O teste falha se qualquer tabela, coluna, tipo, nulabilidade ou chave estrangeira mudar no código e não estiver refletida aqui.

## Convenções

- Banco SQLite local (`chess-review.db`), com `PRAGMA foreign_keys = ON` e versão de esquema controlada em `PRAGMA user_version` (atualmente `4`).
- Datas de partidas (`games.date`) em texto `AAAA.MM.DD` (como no PGN); instantes de sincronização (`sync_months.synced_at`) em segundos Unix (UTC).
- Avaliações e configurações não têm exclusão lógica; exclusão de uma partida remove em cascata sua linha em `analyses` e `game_summaries`.

## Diagrama

```mermaid
erDiagram
  games ||--o| analyses : possui
  games ||--o| game_summaries : resume
  sync_months {
    text username
    text month
    integer synced_at
  }
  settings {
    text key
    text value
  }
```

## Tabelas

### `games`
Partidas importadas de PGN ou sincronizadas do chess.com.

- **Quem grava:** `Store::insert_game_if_new` (via `import_pgn` e `sync_games`), `Store::save_month_games` (via `sync_games`) e `Store::merge_from`.
- **Quem lê:** `AppService::list_games`, `AppService::get_review`, `AppService::analyse_game` e `Store::game_pgn`.
- **Regras:** `key` é única (`UNIQUE`); é o `Link` do PGN quando existe, ou um hash FNV-1a do conteúdo.

| Coluna | Tipo | Nulo | Para que serve |
|---|---|---|---|
| `id` | `integer` | não | Identificador interno da partida (`INTEGER PRIMARY KEY`). |
| `key` | `text` | não | Chave única de deduplicação (URL/Link ou `pgn:<hash>`). |
| `white` | `text` | não | Nome do jogador das brancas. |
| `black` | `text` | não | Nome do jogador das pretas. |
| `white_elo` | `integer` | sim | Rating das brancas no momento da partida, quando presente no PGN. |
| `black_elo` | `integer` | sim | Rating das pretas no momento da partida, quando presente no PGN. |
| `result` | `text` | não | Resultado do PGN (`1-0`, `0-1`, `1/2-1/2` ou `*`). |
| `date` | `text` | sim | Data da partida no formato `AAAA.MM.DD`, quando presente no PGN. |
| `link` | `text` | sim | Tag `[Link]` do PGN (URL no chess.com, quando houver). |
| `time_control` | `text` | sim | Tag `[TimeControl]` do PGN (ex.: `600`, `180+2`). |
| `pgn` | `text` | não | Texto PGN bruto salvo sem alterações. |

### `analyses`
Avaliações do Stockfish por posição de uma partida (em JSON).

- **Quem grava:** `Store::save_analysis` (via `AppService::analyse_game_measured`, que também salva a análise parcial, e `AppService::reanalyse_game_measured`, que só troca a linha quando a análise nova termina) e `Store::merge_from`.
- **Quem lê:** `Store::get_analysis`, `AppService::list_games` (para preencher `game_summaries`) e `AppService::get_review`.
- **Regras:** chave estrangeira `game_id -> games(id)` com `ON DELETE CASCADE`. Gatilhos `analyses_inserted`, `analyses_updated` e `analyses_deleted` apagam a linha correspondente em `game_summaries` sempre que uma análise é inserida, atualizada ou apagada.

| Coluna | Tipo | Nulo | Para que serve |
|---|---|---|---|
| `game_id` | `integer` | não | Referência à partida em `games(id)`. |
| `evals_json` | `text` | não | Vetor JSON de `Analysis`, da posição inicial até após o último lance: avaliação (`score`), melhor lance UCI (`best_uci`), sequência (`pv`), profundidade (`depth`) e a 2ª linha do motor (`second_score` e `second_uci`). A 2ª linha falta nas posições com menos de dois lances legais e nas análises de antes da 0.6.0. |

### `game_summaries`
Cache derivado com resumo de lances, abertura e precisão de cada partida para listagem rápida. Pode ser apagada sem perda de dados.

- **Quem grava:** `AppService::list_games` e `AppService::get_dashboard_stats` (via `ensure_summaries`, em blocos de até 500 partidas sem resumo ou com `version` diferente de `SUMMARY_VERSION`). Apagada pelos gatilhos de `analyses`.
- **Quem lê:** `AppService::list_games` e `AppService::get_dashboard_stats`.
- **Regras:** chave estrangeira `game_id -> games(id)` com `ON DELETE CASCADE`; `eco` e `opening` são nulos juntos; `accuracy_white` e `accuracy_black` são nulos juntos enquanto a análise não está completa.

| Coluna | Tipo | Nulo | Para que serve |
|---|---|---|---|
| `game_id` | `integer` | não | Referência à partida em `games(id)`. |
| `version` | `integer` | não | Versão da regra de cálculo (`SUMMARY_VERSION`). |
| `ply_count` | `integer` | sim | Quantidade de meios-lances; nulo quando o PGN não pode ser lido. |
| `eco` | `text` | sim | Código ECO da abertura identificada (ex.: `C50`). |
| `opening` | `text` | sim | Nome em inglês da abertura identificada. |
| `analysed_positions` | `integer` | não | Quantidade de posições já avaliadas em `analyses`. |
| `accuracy_white` | `real` | sim | Precisão das brancas (0 a 100), preenchida apenas quando a análise está completa. |
| `accuracy_black` | `real` | sim | Precisão das pretas (0 a 100), preenchida apenas quando a análise está completa. |
| `white_book` | `integer` | sim | Lances de livro das brancas quando a análise está completa. |
| `white_best` | `integer` | sim | Melhores lances das brancas quando a análise está completa. |
| `white_excellent` | `integer` | sim | Lances excelentes das brancas quando a análise está completa. |
| `white_good` | `integer` | sim | Bons lances das brancas quando a análise está completa. |
| `white_inaccuracy` | `integer` | sim | Imprecisões das brancas quando a análise está completa. |
| `white_mistake` | `integer` | sim | Erros das brancas quando a análise está completa. |
| `white_blunder` | `integer` | sim | Capivaradas das brancas quando a análise está completa. |
| `black_book` | `integer` | sim | Lances de livro das pretas quando a análise está completa. |
| `black_best` | `integer` | sim | Melhores lances das pretas quando a análise está completa. |
| `black_excellent` | `integer` | sim | Lances excelentes das pretas quando a análise está completa. |
| `black_good` | `integer` | sim | Bons lances das pretas quando a análise está completa. |
| `black_inaccuracy` | `integer` | sim | Imprecisões das pretas quando a análise está completa. |
| `black_mistake` | `integer` | sim | Erros das pretas quando a análise está completa. |
| `black_blunder` | `integer` | sim | Capivaradas das pretas quando a análise está completa. |
| `white_brilliant` | `integer` | sim | Lances brilhantes das brancas quando a análise está completa. |
| `white_great` | `integer` | sim | Grandes lances das brancas quando a análise está completa. |
| `white_forced` | `integer` | sim | Lances forçados das brancas quando a análise está completa. |
| `white_miss` | `integer` | sim | Chances perdidas das brancas quando a análise está completa. |
| `black_brilliant` | `integer` | sim | Lances brilhantes das pretas quando a análise está completa. |
| `black_great` | `integer` | sim | Grandes lances das pretas quando a análise está completa. |
| `black_forced` | `integer` | sim | Lances forçados das pretas quando a análise está completa. |
| `black_miss` | `integer` | sim | Chances perdidas das pretas quando a análise está completa. |

### `sync_months`
Registro de meses fechados já sincronizados integralmente para cada usuário do chess.com.

- **Quem grava:** `AppService::sync_games` (na mesma transação que grava as partidas do mês), quando o mês já havia passado da carência de 48 h no instante da cópia recebida (`now - idade da cópia`).
- **Quem lê:** `AppService::sync_games` (para pular meses fechados já buscados).
- **Regras:** chave primária composta `(username, month)`; `month` validado como `AAAA-MM` com mês entre `01` e `12`.

| Coluna | Tipo | Nulo | Para que serve |
|---|---|---|---|
| `username` | `text` | não | Usuário do chess.com em minúsculas. |
| `month` | `text` | não | Mês sincronizado no formato `AAAA-MM`. |
| `synced_at` | `integer` | não | Instante em segundos Unix (UTC) do início da busca que fechou o mês. |

### `settings`
Preferências locais da aplicação em pares chave-valor.

- **Quem grava:** `Store::set_setting` (via `AppService::save_settings`, `AppService::sync_games`, que grava `full_sync_user`, e `AnalysisQueue`, que grava `analysis_pace` ao concluir uma análise com 20 posições novas ou mais) e `Store::merge_from`.
- **Quem lê:** `Store::get_setting` (via `AppService::get_settings`, `AppService::get_dashboard_stats` e `AnalysisQueue`).
- **Regras:** `key` é chave primária.

| Coluna | Tipo | Nulo | Para que serve |
|---|---|---|---|
| `key` | `text` | sim | Nome da configuração (`stockfish_path`, `depth`, `threads`, `hash_mb`, `chesscom_user`, `analysis_pace`, `full_sync_user`). (No SQLite, `TEXT PRIMARY KEY` sem `NOT NULL` aceita `NULL`.) |
| `value` | `text` | não | Valor serializado em texto. `analysis_pace` é `profundidade:threads:multipv:ms`, com os milissegundos por posição medidos neste computador; só vale para as mesmas configurações e pode ser apagado. |
