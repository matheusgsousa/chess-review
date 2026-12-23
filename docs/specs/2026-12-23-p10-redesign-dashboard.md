# Spec: P10 — Dashboard

- **Data:** 2026-12-23
- **Status:** Em implementação
- **Visão geral:** [2026-12-23-redesign-visao-geral.md](2026-12-23-redesign-visao-geral.md)
- **Plano:** [../plans/2026-12-23-p10-redesign-dashboard.md](../plans/2026-12-23-p10-redesign-dashboard.md)

## 1. Contexto

- **Onde roda:** app desktop Tauri 2, no Windows (WebView2) e no Linux (WebKitGTK). Versão desta entrega: `0.5.0`.
- **Stack:** `crates/core` (Rust, SQLite), `src-tauri` (casca fina) e `ui/` (React 19, TypeScript, Vite). Nenhuma dependência nova.
- **Estado atual:** a P8 entregou o visual novo, a barra lateral (`Partidas`, `Revisão`, `Config.`) e a tela de Revisão; a P9 (`0.4.0`) entregou a tabela de Partidas com filtros, a tabela `game_summaries` (`SUMMARY_VERSION = 2`), a sincronização por período (`recent` e `full`) e a análise em lote.
- **Referência:** as telas e os componentes de Dashboard do pacote de redesign do usuário ("pacote", abaixo), adaptados ao contrato `snake_case` do backend e às lacunas identificadas na revisão do pacote.
- **Restrições:** o `src-tauri` não compila no container; o CI o compila em Windows e Linux. Os testes da UI rodam em uma cópia de `ui/` em `/tmp/`. O repositório é público: só nomes fictícios (`JogadorA`, `JogadorB`). Nenhum teste consulta a API real.

## 2. Requisitos

### 2.1 Navegação e período

- A barra lateral ganha o item **Dashboard** (ícone `dashboard`, acima de `Partidas`). O app continua abrindo em **Partidas** (`games`).
- Seletor de período no cabeçalho com três opções: **30 dias** (`30d`), **90 dias** (`90d`) e **Tudo** (`all`).
- Ao abrir o **Dashboard**, ele **sempre inicia em `30 dias`**. Ao trocar de tela e voltar durante a mesma sessão, o período escolhido pelo usuário é preservado.

### 2.2 Estado sem usuário e partidas elegíveis

- **Sem usuário configurado (`chesscom_user` vazio):** em vez de exibir cartões com zeros enganosos, o Dashboard mostra um convite claro explicando que é preciso informar o usuário do chess.com, com um botão que leva direto para **Configurações**.
- **Partidas sem o usuário (`user_color == None`):** ficam fora de todas as agregações do Dashboard (KPIs, gráfico, distribuição e aberturas).
- **Resultados indefinidos (`*`, `user_result == None`):** não entram em vitórias, empates ou derrotas, nem no denominador do winrate.

### 2.3 Filtro de período por data civil

- O filtro usa a data civil da partida (`games.date` no formato `AAAA.MM.DD`), comparada a partir de `now` (data UTC do momento da consulta):
  - `30d`: partidas com `date` nos últimos 30 dias (de `hoje - 29 dias` até `hoje`, inclusive, ou `date >= data_limite` comparável como texto `AAAA.MM.DD`).
  - `90d`: partidas com `date` nos últimos 90 dias.
  - `all`: todas as partidas do usuário.
- Partidas sem data válida no formato `AAAA.MM.DD` entram **apenas** em `Tudo` (`all`).

### 2.4 Aviso de histórico incompleto em "Tudo"

- Quando o período selecionado é **Tudo** (`all`) e o histórico completo (`SyncRange::Full`) ainda não foi concluído para o usuário atual (`chesscom_user`), a tela exibe um aviso discreto informando que os números cobrem apenas o que já foi sincronizado, com um atalho para **Partidas** (onde fica o botão "Buscar histórico completo").
- A conclusão do histórico completo é registrada na tabela `settings`, chave `full_sync_user` (usuário em minúsculas), ao terminar `sync_games` com `SyncRange::Full` sem interrupção (`interrupted.is_none()`). Se `chesscom_user` mudar, o aviso volta a aparecer até que o histórico completo seja buscado para o novo usuário.

### 2.5 Indicadores (KPIs)

Quatro cartões no topo:

1. **Total de partidas:** contagem de partidas do usuário no período e subtítulo `"N analisadas"`.
2. **Winrate geral:** `wins / decididas * 100` (onde `decididas = wins + draws + losses`), formatado com uma casa decimal (`"54,2%"`). Quando `decididas == 0`, exibe `"—"`. Subtítulo com `V`, `E` e `D`.
3. **Winrate por cor:** winrate das Brancas e das Pretas lado a lado com quadrados indicadores (`swatch--white` e `swatch--black`), e subtítulo `"Brancas X jogos · Pretas Y jogos"`. Cada cor com `0` jogos decididos exibe `"—"`.
4. **Precisão média:** média da precisão do usuário nas partidas com análise completa no período, ou `"—"` se não houver nenhuma.

### 2.6 Gráficos e tabela de aberturas

- **Evolução da precisão (`AccuracyTrend`):**
  - Mostra as **últimas 50 partidas analisadas** do período em **ordem cronológica (mais antiga → mais recente)**, para manter o SVG rápido e legível mesmo com 5.000 partidas.
  - Com menos de 2 partidas analisadas, exibe `"Analise ao menos duas partidas para ver a evolução."`.
  - Passar o mouse ou focar com o teclado (`Tab`, `Enter`/`Space` para abrir a Revisão da partida) atualiza a leitura no cabeçalho (`data · precisão`) e destaca o ponto selecionado.
- **Distribuição de lances (`MoveDistribution`):**
  - Agrega as jogadas do usuário em **todas** as partidas com análise completa do período.
  - Exibe **todas as 7 classes atuais** (`Melhor`, `Excelente`, `Bom`, `Livro`, `Imprecisões`, `Erros` e `Capivaras`) com contagem absoluta e média por partida analisada (ou estado vazio `"Nenhuma partida analisada no período."` quando `0` analisadas).
  - **Brilhante fica fora por ora:** não aparece na UI (sem código morto), mas o tipo `MoveCounts` no contrato já é extensível.
- **Principais aberturas (`OpeningsTable`):**
  - Agrega todas as partidas do período com abertura reconhecida (`eco` e `opening` presentes), agrupadas por `(opening, eco)`, ordenadas por número de partidas (decrescente) e limitadas ao **top 10**.
  - Exibe nome, ECO, jogos, barra de winrate (`"—"` se 0 decididas) e precisão média das partidas analisadas daquela abertura (`"—"` se nenhuma).
  - Cabeçalho com atalho `"Ver partidas"` que navega para **Partidas**.

### 2.7 Tokens, estilos e responsividade

- Adicionar `--text-3xl: 32px` em `ui/src/styles/tokens.css`.
- Em `ui/src/styles/app.css`, usar apenas tokens (`var(--color-text-danger)` no lugar de `#e57370`, `var(--color-border)` no contorno do `swatch--black`, sem hex solto).
- Layout responsivo conferido nos viewports `900x640`, `1200x800`, `1366x768` (equivalente a 125% e 150%) e `1920x1080`, sem corte de texto nem barra horizontal indesejada.

## 3. Não-requisitos

- Classe **Brilhante** e sua regra de detecção.
- Filtros extras no Dashboard (por ritmo, cor ou abertura) ou clique na abertura para filtrar Partidas.
- Exportar relatórios ou gráficos.
- Alterar a fórmula de precisão, os limiares de classificação ou o livro de aberturas.
- Recalcular precisão ou classificação chamando o Stockfish (tudo vem de `games` e `analyses` já salvos).

## 4. Critérios de aceite

1. Com `chesscom_user` vazio, o Dashboard exibe o convite com botão funcional para **Configurações**, sem KPIs zerados.
2. Com `chesscom_user` preenchido, o app abre em **Partidas**; ao navegar para o **Dashboard**, ele inicia em **30 dias**, troca entre `30 dias`, `90 dias` e `Tudo` e preserva o período ao navegar para outra tela e voltar.
3. Partidas sem o usuário não entram em nenhum número do Dashboard.
4. Partidas sem data válida `AAAA.MM.DD` aparecem apenas em `Tudo`.
5. Quando há `0` partidas decididas (no geral, numa cor ou numa abertura), o winrate exibe `"—"`, nunca `"0,0%"`.
6. Em `Tudo`, quando `full_sync_user` não corresponde ao usuário atual, o aviso de histórico incompleto aparece com atalho funcional para **Partidas**; após concluir `sync_games` com `SyncRange::Full`, o aviso some.
7. `AccuracyTrend` exibe até 50 pontos em ordem cronológica, responde a mouse e teclado (`Tab` + `Enter`/`Space`) e abre a Revisão da partida selecionada.
8. `MoveDistribution` exibe todas as 7 classes atuais (`Melhor`, `Excelente`, `Bom`, `Livro`, `Imprecisões`, `Erros`, `Capivaras`) sobre todas as partidas analisadas do período, sem Brilhante.
9. `OpeningsTable` exibe no máximo 10 aberturas reconhecidas, ordenadas por quantidade de jogos.
10. Migration 3 adiciona as 14 colunas em `game_summaries`, `SUMMARY_VERSION` sobe para `3`, um banco da `0.4.0` migra preservando dados e a `0.4.0` ainda consegue abrir o banco migrado sem quebrar os gatilhos.
11. `docs/banco-de-dados.md` e `crates/core/tests/banco_de_dados.rs` passam e refletem o esquema da Migration 3.
12. Todas as suítes (`cargo test --workspace`, `cargo fmt --check`, `cargo clippy`, `release-assets.test.sh`, `npm test`, `npm run build` na cópia da UI) e o CI em Windows e Linux passam, com layout verificado nos 5 viewports.

## 5. Contrato

Todos os comandos são locais, sem rota de rede, e a autorização não muda. A UI não acessa o banco nem o motor. Todo SQL usa parâmetros.

### 5.1 Resumos e banco (`store.rs`, `service.rs`)

- `SUMMARY_VERSION` sobe de `2` para `3`.
- `compute_summary` passa a preencher, quando a análise está completa (`evals.len() == expected`), as contagens de lances por classe e por lado (`white_book`, `white_best`, `white_excellent`, `white_good`, `white_inaccuracy`, `white_mistake`, `white_blunder` e `black_*`). Quando não há análise completa ou o PGN é ilegível, esses 14 campos ficam `None`.
- A rotina que completa resumos faltantes ou com `version != SUMMARY_VERSION` (em blocos de 500, dentro de transação `IMMEDIATE`) é compartilhada entre `list_games` e `get_dashboard_stats`.
- `sync_games` grava `full_sync_user` em `settings` (em minúsculas) quando `range == SyncRange::Full` e `report.interrupted.is_none()`.
- **Documentação e teste do banco:** `docs/banco-de-dados.md` atualizado com `user_version = 3` e as 14 novas colunas de `game_summaries`; `crates/core/tests/banco_de_dados.rs` continua validando tabelas, colunas, tipos, nulabilidade e chaves estrangeiras nos dois sentidos.

### 5.2 Agregação no Core (`service.rs`)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DashboardRange {
    #[serde(rename = "30d")]
    Days30,
    #[serde(rename = "90d")]
    Days90,
    All,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct AccuracyPoint {
    pub game_id: i64,
    pub date: String,
    pub accuracy: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct MoveCounts {
    pub book: u32,
    pub best: u32,
    pub excellent: u32,
    pub good: u32,
    pub inaccuracy: u32,
    pub mistake: u32,
    pub blunder: u32,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct OpeningStat {
    pub name: String,
    pub eco: String,
    pub games: u32,
    pub winrate: Option<f32>,
    pub avg_accuracy: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct DashboardStats {
    pub has_user: bool,
    pub full_sync_complete: bool,
    pub total_games: u32,
    pub analyzed_games: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub winrate_white: Option<f32>,
    pub games_white: u32,
    pub winrate_black: Option<f32>,
    pub games_black: u32,
    pub avg_accuracy: Option<f32>,
    pub accuracy_trend: Vec<AccuracyPoint>,
    pub move_distribution: MoveCounts,
    pub top_openings: Vec<OpeningStat>,
}

impl AppService<'_> {
    /// `now`: segundos Unix UTC para calcular as janelas de 30 e 90 dias.
    pub fn get_dashboard_stats(
        &self,
        range: DashboardRange,
        now: i64,
    ) -> Result<DashboardStats, ServiceError>;
}
```

### 5.3 Comando Tauri (`src-tauri/src/lib.rs`)

- Novo comando `get_dashboard_stats { range: DashboardRange } -> Result<DashboardStats, String>`, executado via `tauri::async_runtime::spawn_blocking` (pois pode completar resumos pendentes) usando `SystemTime::now()` em segundos Unix como `now`.

### 5.4 UI (`ui/src/`)

- `api/tauri.ts`: tipos `DashboardRange`, `AccuracyPoint`, `MoveCounts`, `OpeningStat`, `DashboardStats` e função `getDashboardStats(range)`.
- `components/layout/Sidebar.tsx` e `components/ui/Icon.tsx`: novo item `"dashboard"` (`"Dashboard"`, ícone `"dashboard"`).
- `App.tsx`: inicia em `"games"` (`Partidas`) e mantém `dashboardRange` (`"30d"` inicial) na sessão.
- `screens/DashboardScreen.tsx` + `components/dashboard/` (`KpiCard.tsx`, `AccuracyTrend.tsx`, `MoveDistribution.tsx`, `OpeningsTable.tsx`).
- `styles/tokens.css` (`--text-3xl: 32px`) e `styles/app.css` (estilos de `.kpi-grid`, `.dashboard__charts`, `.chart`, `.dist`, `.winrate` e responsividade).

## Modelo de dados

| Pergunta | Resposta |
|---|---|
| Fatos novos (o que alguém registra) | Nenhum fato novo de jogo. Apenas a marcação `full_sync_user` na tabela `settings` existente, indicando qual usuário concluiu uma sincronização `SyncRange::Full`. |
| Resultados calculados, e onde são calculados | As 14 contagens de lances por classe e por lado (`white_book`..`white_blunder`, `black_book`..`black_blunder`) em `game_summaries`, calculadas por `compute_summary` (em `crates/core/src/service.rs`) a partir de `games.pgn` e `analyses.evals_json`, sem chamar Stockfish. As agregações do Dashboard são calculadas sob demanda em `AppService::get_dashboard_stats`. |
| O que muda com o tempo, e como a mudança não altera o passado | Se a análise de uma partida mudar, os gatilhos `analyses_inserted` e `analyses_updated` apagam a linha em `game_summaries`. Se a regra de classificação mudar, `SUMMARY_VERSION` sobe e os resumos são recalculados. Se `chesscom_user` mudar, `full_sync_user != chesscom_user` invalida o selo de histórico completo para o novo usuário sem apagar dados. |
| Specs ainda não implementadas que usam o mesmo dado | Nenhuma; a P10 é a última porção do redesign (`P8`–`P10`). Uma futura spec de "Brilhante" acrescentará `white_brilliant` e `black_brilliant` e subirá `SUMMARY_VERSION`. |
| Regras que o próprio banco garante | `game_id` continua com `PRIMARY KEY` e `ON DELETE CASCADE`; os gatilhos continuam apagando o resumo ao inserir/atualizar `analyses`; as 14 novas colunas são `INTEGER` anuláveis (sem `CHECK` extra, pois `compute_summary` garante consistência quando preenchidas). |
| Quem grava e quem lê | `ensure_summaries` (chamado por `list_games` e `get_dashboard_stats`) grava em `game_summaries`; `list_games` e `get_dashboard_stats` leem `game_summaries`; `sync_games` grava `full_sync_user` em `settings` e `get_dashboard_stats` lê. |
| O que acontece com as linhas que já existem | Na primeira abertura após a Migration 3, as linhas antigas de `game_summaries` têm `version = 2` e as 14 colunas `NULL`. Na primeira chamada a `list_games` ou `get_dashboard_stats`, elas são recalculadas em blocos de 500 para `version = 3` sem chamar o Stockfish. |
| O que acontece ao restaurar um backup de antes da migration | O `Store::init` aplica as migrations pendentes (`2` e `3`) na abertura e os resumos são refeitos automaticamente. `merge_from` já migra o banco de origem e não copia `game_summaries`. Se a `0.4.0` abrir o banco migrado, o `ALTER TABLE ADD COLUMN` é compatível com `INSERT`/`SELECT` nominais e os gatilhos continuam funcionando. |

Migration 3 (`crates/core/src/store.rs`):

```sql
ALTER TABLE game_summaries ADD COLUMN white_book INTEGER;
ALTER TABLE game_summaries ADD COLUMN white_best INTEGER;
ALTER TABLE game_summaries ADD COLUMN white_excellent INTEGER;
ALTER TABLE game_summaries ADD COLUMN white_good INTEGER;
ALTER TABLE game_summaries ADD COLUMN white_inaccuracy INTEGER;
ALTER TABLE game_summaries ADD COLUMN white_mistake INTEGER;
ALTER TABLE game_summaries ADD COLUMN white_blunder INTEGER;
ALTER TABLE game_summaries ADD COLUMN black_book INTEGER;
ALTER TABLE game_summaries ADD COLUMN black_best INTEGER;
ALTER TABLE game_summaries ADD COLUMN black_excellent INTEGER;
ALTER TABLE game_summaries ADD COLUMN black_good INTEGER;
ALTER TABLE game_summaries ADD COLUMN black_inaccuracy INTEGER;
ALTER TABLE game_summaries ADD COLUMN black_mistake INTEGER;
ALTER TABLE game_summaries ADD COLUMN black_blunder INTEGER;
```

## 6. Plano de testes

- **Banco (`crates/core/tests/store.rs`, `crates/core/tests/banco_de_dados.rs`):**
  - Migration 3 em banco vazio e em banco `user_version = 2` com partidas e análises já gravadas;
  - Gatilhos continuam apagando `game_summaries` ao atualizar `analyses`;
  - `banco_de_dados.rs` falha se `docs/banco-de-dados.md` divergir do esquema após a Migration 3 e passa quando sincronizado.
- **Core (`crates/core/tests/service.rs`, `crates/core/tests/chesscom.rs`):**
  - `compute_summary` preenche as 14 contagens de lances quando a análise está completa e mantém `None` quando parcial/sem análise;
  - `get_dashboard_stats`: `has_user = false` quando `chesscom_user` vazio; exclusão de partidas sem o usuário; exclusão de `*` no winrate; `"—"` (`None`) quando 0 decididas; janelas `30d`, `90d` e `all` com datas limite e datas inválidas; `accuracy_trend` em ordem cronológica limitada a 50; `move_distribution` agregando todas as analisadas do período; `top_openings` limitado a 10 aberturas reconhecidas ordenadas por quantidade;
  - `sync_games` grava `full_sync_user` apenas quando `SyncRange::Full` termina sem interrupção, e `full_sync_complete` reflete a correspondência com `chesscom_user`.
- **UI (`ui/src/screens/DashboardScreen.test.tsx`, `ui/src/App.test.tsx`):**
  - Convite sem usuário levando a Configurações;
  - Troca de período (`30d` → `90d` → `all`) e preservação ao navegar entre telas;
  - Renderização de KPIs (incluindo `"—"` com 0 decididas), aviso de histórico incompleto em `Tudo` com atalho para Partidas;
  - `AccuracyTrend` acessível por teclado (`Tab`, `Enter`/`Space`) e mouse abrindo a Revisão;
  - `MoveDistribution` com as 7 classes atuais e sem Brilhante; `OpeningsTable` com até 10 linhas e atalho `"Ver partidas"`.
- **QA no app real e conferência visual:**
  - Compilação `src-tauri` no CI (Windows e Linux);
  - Conferência visual nos viewports `900x640`, `1200x800`, `1366x768` (125% e 150%) e `1920x1080`;
  - Atualização a partir da `0.4.0` com banco real, abertura em `30 dias` e cálculo sem travamentos.
