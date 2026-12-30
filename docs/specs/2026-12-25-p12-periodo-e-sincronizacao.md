# Spec: P12 — Período em Partidas, 7 dias no Dashboard e sincronização atual

- **Data:** 2026-12-25
- **Status:** Implementada
- **Plano:** [../plans/2026-12-25-p12-periodo-e-sincronizacao.md](../plans/2026-12-25-p12-periodo-e-sincronizacao.md)

## 1. Contexto

- **Onde roda:** app desktop Tauri 2, no Windows (WebView2) e no Linux (WebKitGTK). Versão desta entrega: `0.7.0`.
- **Stack:** `crates/core` (Rust, `ureq`, `rusqlite`), `src-tauri` (casca fina) e `ui/` (React, TypeScript, Vite). Nenhuma dependência nova.
- **Partidas hoje:** filtros de cor, resultado, status e busca (`ui/src/lib/games.ts`), sem data. O lote já usa a lista filtrada (`pendingBatchGames(filtered)`).
- **Dashboard hoje:** períodos `30d`, `90d` e `all`, por data civil UTC (hoje mais os 29 ou 89 dias anteriores).
- **Bug:** clicar em **Sincronizar** às vezes não traz a última partida, que aparece numa sincronização posterior.
  - **Medido na API pública em 2026-12-25:** o arquivo mensal vem do Cloudflare com `cache-control: public, max-age=5`, mas a primeira consulta pode devolver uma cópia velha (`cf-cache-status: HIT`, `Age` de 1550 a 1680 s em 4 dos perfis testados) e disparar a revalidação em segundo plano. Em 3 desses 4, a consulta seguinte, cerca de 2 s depois, veio com `Age` de 0 a 2. No quarto (733 partidas no mês), a cópia continuou velha por pelo menos 36 s de consultas seguidas, e antes disso por cerca de 1 min.
  - **Não resolve:** `Cache-Control: no-cache` na requisição e parâmetro na URL não mudam a resposta.
  - **Inferido, não observado:** nenhuma partida nova foi vista surgindo na segunda consulta. O mecanismo foi deduzido dos cabeçalhos.
  - **No app:** `crates/core/src/chesscom.rs` consulta cada mês uma vez e ignora o `Age`. Um mês que acabou de fechar pode ser marcado em `sync_months` a partir de uma cópia velha e nunca mais ser consultado.
- **Restrições:** o `src-tauri` só compila no CI. Os testes da UI rodam em cópia de `ui/` em `/tmp/`. O repositório é público: só `JogadorA` e `JogadorB`. Nenhum teste consulta a API real.

## 2. Requisitos

### 2.1 Sincronização

1. **Cópia velha:** resposta com `Age` maior que o `max-age` mais **10 s** de folga. Sem `Age` válido, a resposta é fresca. Sem `max-age` válido, ele vale 0. A regra vale também para as respostas 404 e 410 do arquivo mensal.
2. **Quando importa:** só se o mês ainda não estava fechado **no instante da cópia**, isto é, `!month.is_closed(now - idade)`. Isso cobre o mês corrente, o mês anterior dentro da carência de 48 h e o mês recém-fechado com cópia anterior ao fim da carência. Meses antigos não geram espera.
3. **Novas consultas:** nesse caso, o app consulta o mês de novo após **2, 4 e 6 s** (12 s de espera no máximo) e para assim que a cópia deixar de ser velha. O limite de esperas é **por sincronização**, não por mês. As esperas usam o `on_sleep` existente e param com **Cancelar**.
4. **Nada se perde:**
   - uma nova cópia só substitui a anterior se for mais nova e não tiver menos partidas;
   - erro numa nova consulta (rede, 429, resposta inválida) encerra as tentativas do mês, sem o backoff de 429, e a cópia já recebida é gravada. A sincronização segue;
   - cancelar durante a espera grava a cópia já recebida, conta o mês como feito e devolve `interrupted: cancelled`.
5. **Fechamento do mês:** `sync_months` só recebe o mês se `month.is_closed(now - idade da cópia usada)`. Senão, o mês é consultado de novo na próxima sincronização.
6. **Aviso:** se, no fim, algum mês do item 2 ficou com cópia velha, o relatório traz a maior idade em `stale_secs`. A UI mostra: *"O chess.com ainda está entregando dados de 26 min atrás. Se faltar alguma partida, sincronize de novo em instantes."*
   - A idade usa `formatEstimatedDuration` (`40 s`, `26 min`, `1 h 5 min`).
   - O aviso vem depois da mensagem de resultado. Na sincronização automática sem partidas novas, aparece sozinho.
   - Se a sincronização foi cancelada, não aparece. Se falhou num mês posterior, aparece.

### 2.2 Período em Partidas

1. Controle **Período** na barra de filtros: `7 dias`, `30 dias`, `90 dias` e `Tudo`. O padrão é **7 dias**. A escolha se mantém ao trocar de tela, como os outros filtros, e não é gravada em disco.
2. Mesma regra do Dashboard: data civil UTC, hoje mais os 6, 29 ou 89 dias anteriores, sem limite superior. Partidas sem data válida (`AAAA.MM.DD`) só aparecem em **Tudo**.
3. O lote (contador do botão, confirmação e partidas enviadas) respeita o período. A confirmação o informa: *"Analisar 12 partidas dos últimos 7 dias?"* ou, em **Tudo**, *"Analisar 12 partidas de todas as datas?"*. O resto do texto não muda.
4. Lista vazia por causa do período, ou seja, os outros filtros têm resultado em **Tudo**:
   - só com o período ativo: *"Nenhuma partida nos últimos 7 dias."* e o botão **Ver todas as datas**;
   - com outros filtros ativos: *"Nenhuma partida com esses filtros nos últimos 7 dias."*, **Ver todas as datas** e **Limpar filtros**.
   - **Ver todas as datas** muda só o período. **Limpar filtros** volta ao padrão, inclusive 7 dias.
   - Nos outros casos, a mensagem atual continua.
5. A barra de filtros não causa rolagem horizontal nem corta opções em 900x640 e 1366x768. Em 900x640, os filtros quebram em até 3 linhas.

### 2.3 Dashboard

Opção **7 dias** antes de **30 dias**: hoje mais os 6 dias anteriores. O padrão continua **30 dias**.

## 3. Não-requisitos

- Sincronização periódica ou em segundo plano, ou nova consulta depois que o relatório saiu.
- Tentar contornar o cache do chess.com, ou garantir a partida quando a cópia continua velha após as 3 tentativas.
- Tratar cópia velha da lista de meses (`/games/archives`): o mês corrente já é sempre consultado.
- Intervalo de datas livre, fuso local, período gravado em disco ou período comum às duas telas.
- Mudança de banco, migration ou reabertura de meses já marcados em `sync_months`.

## 4. Critérios de aceite

1. Primeira cópia do mês corrente velha e segunda fresca com uma partida a mais: um único **Sincronizar** grava a partida, espera só 2 s e devolve `stale_secs: null`.
2. Cópia sempre velha: 3 novas consultas, esperas de 2, 4 e 6 s, partidas recebidas gravadas e `stale_secs` preenchido.
3. Dois meses abertos com cópias velhas somam no máximo 12 s de espera.
4. Erro, 429, cópia menor ou cancelamento na nova consulta não perdem partidas já recebidas.
5. Mês fechado pelo relógio, mas com cópia anterior ao fim da carência, não entra em `sync_months`. Mês antigo com cópia velha entra, sem espera.
6. O aviso de dados velhos aparece na sincronização manual e na automática.
7. Partidas abre em 7 dias. Lista, contador e lote mostram o mesmo conjunto, e a confirmação informa o período.
8. Partida de 6 dias atrás aparece em 7 dias, e a de 7 dias atrás não. O mesmo vale no Dashboard.
9. Lista vazia pelo período mostra **Ver todas as datas**, que revela as partidas. **Limpar filtros** volta a 7 dias.
10. Layout conferido em 900x640 e 1366x768, sem rolagem horizontal da página.
11. Os testes da UI não dependem da data em que rodam.
12. Suítes, `fmt`, `clippy`, build da UI e CI verdes. Versão `0.7.0` em todos os manifestos.

## 5. Contrato

### 5.1 Core (`crates/core/src/chesscom.rs`)

```rust
/// Arquivo de um mês e, se a cópia veio velha do cache, a idade dela.
pub struct MonthArchive {
    pub games: Vec<RemoteGame>,
    /// `None`: cópia fresca.
    pub stale_age: Option<Duration>,
}

pub trait ChessComSource {
    fn months(&self, user: &str) -> Result<Vec<Month>, SyncError>;
    fn games(&self, user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError>;

    /// O que a sincronização consulta. Fontes sem cache só implementam `games`.
    fn archive(&self, user: &str, month: Month) -> Result<MonthArchive, SyncError> {
        Ok(MonthArchive { games: self.games(user, month)?, stale_age: None })
    }
}

pub struct SyncReport {
    // campos atuais, sem mudança
    /// Idade, em segundos, da cópia velha mais antiga entre os meses ainda abertos.
    pub stale_secs: Option<u64>,
}
```

- `HttpSource` sobrescreve `archive` e lê `Age` e `Cache-Control` ali dentro. `HttpSource::games` devolve `archive(...)?.games`. A sincronização não conhece cabeçalhos HTTP.
- `sync_with_source` e `sync_with_sleep_hook` mantêm as assinaturas. Os fakes atuais não mudam.
- `DashboardRange` ganha `Days7`, serializado como `"7d"`.
- O comando `sync_games` não muda de assinatura: o campo novo sai pelo `Serialize`. Nenhuma rota nova.

### 5.2 UI

```ts
// api/tauri.ts
export type DashboardRange = "7d" | "30d" | "90d" | "all";
export interface SyncReport { /* campos atuais */ stale_secs: number | null }

// lib/period.ts: usado por Partidas e Dashboard
export const PERIOD_OPTIONS: { value: DashboardRange; label: string }[];
/** Primeira data incluída, em AAAA.MM.DD (UTC); null em "all". */
export function periodStart(period: DashboardRange, now: Date): string | null;

// lib/games.ts
export interface GamesFilterState { /* campos atuais */ period: DashboardRange } // padrão "7d"
export function filterGames(games: GameRow[], filters: GamesFilterState, now?: Date): GameRow[];
```

`now` tem como padrão `new Date()`. Nos testes de tela, o relógio é fixado só para `Date`.

## 6. Plano de testes

- **Sincronização (`crates/core/tests/chesscom.rs`):** `sync_with_sleep_hook` com fonte roteirizada que sobrescreve `archive` e registra as esperas: critérios 1 a 5.
- **Cabeçalhos (`HttpSource` com o servidor HTTP local dos testes):** `Age` acima e no limite do `max-age` com folga, `Age` ausente ou inválido, `max-age` ausente e 404 com `Age`.
- **Dashboard (`crates/core/tests/service.rs`):** limite de 7 dias, partida sem data e desserialização de `"7d"`.
- **UI, funções:** `lib/period.test.ts` (limites, virada de mês e de ano, UTC) e `lib/games.test.ts` (período combinado com outros filtros, data inválida, lote).
- **UI, telas:** `sync.test.tsx` (aviso manual, automático, cancelado e com falha), `GameListScreen.test.tsx` (padrão, lote, vazio, limpar), `DashboardScreen.test.tsx` (opção de 7 dias) e `App.test.tsx` (período mantido ao trocar de tela).
- **QA:** suítes e critérios um a um, e layout nos dois tamanhos com dados fictícios. A sincronização contra o chess.com real fica como verificação manual do usuário, porque a cópia velha não é reproduzível sob demanda.
