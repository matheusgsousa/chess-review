# Spec: P9 — Partidas com filtros, sincronização por período e análise em lote

- **Data:** 2026-12-23
- **Status:** Implementada
- **Visão geral:** [2026-12-23-redesign-visao-geral.md](2026-12-23-redesign-visao-geral.md)
- **Plano:** [../plans/2026-12-23-p9-redesign-partidas.md](../plans/2026-12-23-p9-redesign-partidas.md)

## 1. Contexto

- **Onde roda:** app desktop Tauri 2, no Windows (WebView2) e no Linux (WebKitGTK). Versão desta entrega: `0.4.0`.
- **Stack:** `crates/core` (Rust, SQLite), `src-tauri` (casca fina) e `ui/` (React 19, TypeScript, Vite). Nenhuma dependência nova.
- **Estado atual:** a lista mostra nomes, placar, ritmo, data e "Analisada". A sincronização busca o mês atual e o anterior. Cada análise pedida abre um Stockfish próprio, e duas partidas podem ser analisadas ao mesmo tempo.
- **Referência:** a tela de Partidas do pacote de redesign do usuário ("pacote", abaixo).
- **Restrições:** o `src-tauri` não compila no container; o CI o compila. Os testes da UI rodam em uma cópia de `ui/`. O repositório é público: só nomes fictícios (JogadorA, JogadorB). Nenhum teste consulta a API real.

### 1.1 Defeitos da 0.3.0 que esta porção corrige

| Defeito | Efeito |
|---|---|
| Qualquer linha em `analyses` conta como análise | partida analisada pela metade aparece como "Analisada" |
| `sync_recent` para no primeiro PGN que não lê | as partidas seguintes não entram |
| `[FEN]` é ignorado | "lance ilegal" ou, se os lances forem legais por acaso, posições erradas |
| Falha do motor sai de `analyse_game` sem salvar | perde as posições analisadas na rodada |
| `ureq` limita a leitura a 10 MB, e o app não muda isso | um mês com muitas partidas falha. O histórico completo torna isso mais provável |
| `HttpSource` não tem limite de tempo | uma conexão parada prende a sincronização |
| Um usuário inexistente recebe 404, tratado como mês vazio | aparece "0 novas", sem avisar do erro de digitação |

### 1.2 API pública do chess.com

Conferido na [documentação oficial](https://www.chess.com/news/view/published-data-api) e no [artigo de suporte](https://support.chess.com/en/articles/9650547-published-data-api):

- Requisições em série não têm limite. As paralelas podem receber 429, e atividade anormal pode ser bloqueada.
- Os dados se atualizam no máximo a cada 12 horas; outro trecho da mesma página diz 24.
- 404 é endereço malformado ou dado indisponível. 410 é dado que nunca existirá.
- `/games/archives` lista os meses com partidas, e `/games/{AAAA}/{MM}` traz as partidas do mês, com a variante em `rules`.

A documentação não menciona `Retry-After` nem o fuso que separa os meses. A spec não depende deles.

### 1.3 Medições

Feitas em 2026-12-23 com código temporário, fora do repositório, num desktop recente de 16 threads que rodava outras tarefas. São ordem de grandeza: um computador mais lento leva mais.

**Listar 5.000 partidas analisadas** (PGN médio de 3,1 KB, avaliações de 12,2 KB, banco de 85 MB):

| Forma | Tempo |
|---|---|
| Calcular ao listar: ler PGN e avaliações (105 ms), parse (457 ms), abertura (41 ms), JSON (246 ms) e classificação (61 ms) | cerca de 910 ms |
| Colunas novas em `games` e `analyses`, depois dos textos longos | 19 ms |
| Tabela de resumo separada | 6 ms |

**Desenhar a tabela** em React 19 no Chromium, com a CPU 4 vezes mais lenta:

| Partidas | Linhas na tela | Montar | Filtrar | Limpar o filtro |
|---|---|---|---|---|
| 1.000 | todas | 1,2 s | 0,2 s | 1,0 s |
| 5.000 | todas | 5,2 s | 1,0 s | 3,3 s |
| 10.000 | 100 | 0,15 s | 0,09 s | 0,08 s |

**Análise** com Stockfish 19, profundidade 18 e hash de 128 MB, em 12 partidas geradas para o teste (825 posições):

| Configuração | Tempo total | Por posição | Por partida |
|---|---|---|---|
| 1 motor, 1 thread, profundidade 18 | 176 s | 0,21 s | 14,7 s |
| 1 motor, 2 threads (padrão), profundidade 18 | 210 a 316 s | 0,26 a 0,38 s | 17,5 a 26,3 s |
| 1 motor, 4 threads, profundidade 18 | 368 s | 0,45 s | 30,7 s |
| 1 motor, 2 threads, profundidade 16 | 118 s | 0,14 s | 9,9 s |
| 2 motores em paralelo, 1 thread cada, profundidade 18 | 97 s | 0,12 s | 8,1 s |
| 2 motores em paralelo, 2 threads cada, profundidade 18 | 128 s | 0,16 s | 10,7 s |

Abrir o Stockfish levou 0,21 a 0,36 s por partida. Em profundidade fixa (`go depth 18`), mais threads no mesmo motor não reduziram o tempo, porque o Lazy SMP amplia a busca sem encurtar a thread principal.

## 2. Requisitos

A porção tem duas partes, uma por PR. Só a segunda publica a `0.4.0` (veja 2.8).

### Parte A: dados, sincronização e tabela

#### 2.1 Tabela

Colunas, da esquerda para a direita:

| Coluna | Conteúdo |
|---|---|
| Resultado | V, D ou E do ponto de vista do usuário, com nome acessível ("Vitória, 1-0"). Sem o usuário na partida, o placar em cor neutra |
| Jogadores | os dois nomes com rating, e o do usuário em destaque. O nome abre a Revisão |
| Precisão | dos dois lados, ou "—" |
| Abertura | nome e ECO, ou "Abertura desconhecida" |
| Ritmo | formato da P8 e número de lances ("35 lances") |
| Data | formato da P8 |
| Status | veja abaixo |

| Status | Quando | Ação |
|---|---|---|
| Analisada | todas as posições têm avaliação | Revisar |
| Não analisada | nenhuma posição | Analisar |
| Parcial, "12 de 70" | parte das posições | Continuar |
| Sem lances | partida vazia | nenhuma |
| Não suportada | o PGN salvo não pode ser lido | nenhuma |

- Ordem: data mais recente primeiro.
- Aparecem 100 linhas, e "Mostrar mais" acrescenta 100. Filtros e contadores valem para **todas** as partidas.
- Ao voltar da Revisão, filtros, quantidade de linhas e rolagem estão como antes, enquanto o app estiver aberto.

#### 2.2 Filtros, busca e contadores

- **Cor:** Todas, Brancas, Pretas. **Resultado:** Todos, Vitória, Derrota, Empate. **Status:** Todos, Analisada, Não analisada. Eles se combinam.
- "Não analisada" inclui parcial, sem lances e não suportada.
- **Partida sem o usuário:** aparece em "Todas" e "Todos" e some em qualquer outra opção de cor ou resultado, porque não tem cor nem resultado "seus". Se nenhuma partida tem o usuário, esses dois filtros ficam desabilitados, com o motivo escrito. O mesmo vale para resultado `*` no filtro de resultado.
- **Busca** por oponente, nome da abertura ou ECO, sem diferenciar maiúsculas nem acentos. Nas partidas do usuário, o nome dele não conta. Nas outras, contam os dois. As aberturas estão em inglês, e o campo diz isso.
- **Contadores:** "312 partidas · 40 analisadas · mostrando 25". "Mostrando" é o total que passa nos filtros.
- Sem resultado, a tela diz "Nenhuma partida com esses filtros" e oferece "Limpar filtros".

#### 2.3 Sincronização

- **Sincronizar** busca os meses que cobrem os últimos 90 dias (3 ou 4 meses, inteiros). **Buscar histórico completo** é uma ação separada, com confirmação, e busca todos os meses da conta.
- Uma requisição por vez, do mês mais recente para o mais antigo.
- **Progresso:** "Buscando 2025-03 · 14 de 60 meses · 420 novas", com "Cancelar". Ele continua ao trocar de tela.
- **Automática:** ao abrir o app e quando o usuário configurado muda. Voltar à tela só recarrega a lista. Hoje cada volta dispara uma busca, mas os dados da API mudam no máximo a cada 12 horas.
- **Mês fechado** não é buscado de novo. Um mês está fechado se a busca começou 48 horas ou mais depois do fim dele, em UTC. A folga cobre a atualização da API e o fuso desconhecido.
- **Retomada:** cada mês é gravado inteiro ou nada. Depois de cancelar, cair a rede ou fechar o app, a próxima busca pula os meses fechados já gravados.
- **Partida que o app não lê** é pulada e contada: "3 partidas de variantes e 1 ilegível foram ignoradas". O mês é dado como buscado mesmo assim. Uma versão futura que leia variantes limpa `sync_months` na migration dela.

| Resposta | Comportamento |
|---|---|
| 404 na lista de meses | erro "usuário não encontrado no chess.com", com o nome |
| 404 ou 410 num mês | mês sem partidas |
| 429 | espera `Retry-After`, se vier, com teto de 60 s; senão 5, 15 e 45 s. Depois da terceira nova tentativa, interrompe |
| Rede, tempo esgotado ou 5xx | interrompe na hora. O que já entrou fica |
| Mês atual ausente da lista de meses | busca mesmo assim, porque a lista pode estar atrasada |

Cancelar funciona também durante as esperas. Interromper depois do primeiro mês mostra o que entrou **e** o motivo.

#### 2.4 Leitura de PGN

- `[FEN]` define a posição inicial. O tabuleiro, a análise e a Revisão partem dela, inclusive em partida sem lances.
- **Variantes** (Chess960 e outras) não são suportadas. São reconhecidas por `rules` da API, pela tag `[Variant]` ou por direitos de roque fora do padrão, e puladas com aviso.
- `[FEN]` inválido torna a partida ilegível, nunca uma partida lida da posição padrão.
- **Importação manual** segue a mesma regra: importa o que lê e conta o que pulou. Se não ler nenhuma, falha e não grava nada, como hoje.
- **Análises de partidas com `[FEN]` fora do padrão são apagadas na migration**, porque foram feitas sobre posições erradas. As partidas ficam e podem ser analisadas de novo.

#### 2.5 Análise e Revisão

- Falha do motor no meio **salva** o que foi analisado na rodada. Analisar de novo continua dali.
- Depois do último lance, o rótulo acessível do tabuleiro diz "Fim da partida, 0-1" em vez de quem joga. Sem resultado (`*`), diz "Fim dos lances".

### Parte B: análise em lote

#### 2.6 Fila

- **Um Stockfish por vez**, para o lote e para as análises individuais.
- **"Analisar N pendentes"** enfileira as partidas **que passam nos filtros atuais**, da mais recente para a mais antiga, inclusive as que estão além das 100 linhas. Parciais continuam de onde pararam. Analisadas, sem lances e não suportadas ficam fora.
- **Confirmação** com a quantidade e o tempo estimado: "Analisar 312 partidas? Cerca de 2 h 20 min neste computador. Você pode cancelar quando quiser, e o que já foi analisado fica salvo."
- **Progresso:** barra em Partidas com "3 de 312", a partida atual, as posições e o tempo restante. A linha da partida mostra "Analisando 41/70", e as outras, "Na fila".
- **Cancelar uma** tira a partida da fila. Se for a atual, salva o que foi feito e passa à próxima. **Cancelar tudo** esvazia a fila.
- **Análise individual**, pela Revisão ou por "Analisar" na linha, passa à frente do lote: a partida atual do lote para na próxima posição, salva, e volta à frente do lote depois. Se já houver outra individual em andamento, a nova espera e mostra "Na fila".
- Pedir uma partida que já está na fila não a duplica. Se o pedido for individual, ela passa à frente.
- **Falhas:** uma partida que falha é registrada, e o lote segue. O lote para se o motor não abrir ou depois de 3 falhas seguidas, com o motivo na tela. As que sobraram voltam a pendentes.
- A fila sobrevive à troca de tela e ao recarregamento da interface. **Não** sobrevive a fechar o app: as partidas voltam como pendentes ou parciais.

#### 2.7 Tempo estimado e atualização do app

- Estimativa: posições que faltam × ritmo medido neste computador. O ritmo é atualizado a cada análise concluída com 20 posições ou mais, e vale só para a mesma profundidade, as mesmas threads e o mesmo número de linhas do motor (`MultiPV`).
- Sem ritmo medido, a confirmação diz: "O tempo depende do computador. Num desktop rápido, cerca de 1 min por partida." O restante aparece depois da primeira partida. (Até a 0.5.0 eram 20 s: a 2ª linha da 0.6.0 deixou cada posição em 0,55 a 0,7 s, com profundidade 18 e 2 threads.)
- **Atualização (P7):** `stop_analyses` para a partida atual, **pausa** a fila e recusa novos pedidos. `allow_analyses` retoma a fila. Se a instalação falhar ou o tempo de espera acabar, nada da fila se perde.
- O aviso de atualização passa a dizer: "Há análises em andamento. Atualizar agora vai interrompê-las; o que já foi analisado será salvo, e o resto continua pendente."

### 2.8 Duas partes

| Opção | Prós | Contras |
|---|---|---|
| **Dois PRs, uma versão (recomendada)** | cada PR tem um risco só: o A mexe no banco e na rede; o B troca o dono das análises e o contato com a P7. A `main` funciona depois do A | a tabela espera o lote para chegar ao usuário |
| Dois PRs, duas versões | a migration é provada em uso antes do lote | foge do "uma versão por porção" pedido pelo usuário |
| Um PR | menos etapas | revisão grande, com banco, rede e concorrência juntos |

Na `main` entre os dois PRs, "Analisar" na linha usa a análise individual que já existe. O botão do lote não aparece.

### 2.9 O que permanece

Colar PGN, escolher arquivo, convite sem usuário, lista visível quando a rede ou as configurações falham, datas incompletas omitidas, ritmos da P8, análise que sobrevive à troca de tela e textos de erro em pt-BR.

### 2.10 Decisões

| Tema | Decisão | Motivo |
|---|---|---|
| Resumo por partida | gravado em tabela própria, `game_summaries` | 6 ms contra 910 ms por listagem, e a lista recarrega a cada partida do lote. Colunas depois do PGN custam o triplo da tabela, porque o SQLite percorre os textos longos |
| Quem calcula o resumo | só `list_games`, para as partidas sem resumo ou com versão antiga | um lugar só. Importar, sincronizar, analisar e restaurar backup não precisam lembrar dele. A primeira abertura com 5.000 partidas custa cerca de 1 s |
| Resumo desatualizado | gatilhos do banco apagam o resumo quando a análise muda | vale até para a `0.3.0` abrindo o banco novo (conferido) |
| Cor e resultado do usuário | calculados ao listar, nunca gravados | mudam com o usuário configurado |
| Lista longa | 100 linhas e "Mostrar mais", sem virtualização | resolve o custo medido sem dependência e mantém uma tabela comum para teclado e leitor de tela |
| Filtros | na UI, sobre a lista inteira | 5.000 partidas dão cerca de 1 MB de JSON, e filtrar é imediato |
| Um motor por vez | mantido | dois motores cortam o tempo pela metade (128 s contra 210 a 316 s com 2 threads), mas dobram a memória hash (256 MB) e o uso de CPU num lote longo, além de complicar progresso, cancelamento e parada para atualização |
| Motor novo a cada partida | mantido | abrir custa cerca de 0,3 s numa partida de 20 s, e uma queda não afeta a seguinte |
| Fila no core, não na UI | `AnalysisQueue` substitui `AnalysisRegistry` | só o backend garante um motor, sobrevive ao recarregamento e coordena com a P7. Fica testável sem Tauri |
| Escopo do lote | pendentes dentro dos filtros | com 5.000 partidas, "todas" leva mais de um dia. Sem filtro, o resultado é o mesmo do pacote |
| Cancelamento por texto do erro | deixa de existir | a fila informa o desfecho como dado (`cancelled`, `failed`). Um erro estruturado em todos os comandos foi avaliado e fica fora: nenhum outro erro é distinguido pela UI |
| ETag e `If-None-Match` | fora | meses fechados já não são buscados, e sobra o mês corrente |

## 3. Não-requisitos

- Dashboard, distribuição de lances por classe e qualquer agregação (P10). Brilhante.
- Suporte a Chess960 e outras variantes.
- Motores em paralelo, ajuste automático de threads, impedir a suspensão do computador e notificações do sistema.
- Retomar a fila depois de fechar o app, reordenar a fila e enfileirar sozinho as partidas novas.
- Filtro por período ou ritmo, ordenar por coluna, seleção múltipla e excluir partidas.
- Traduzir nomes de aberturas.
- Usar as precisões que o chess.com calcula: a fórmula é outra.
- Reanalisar partidas quando a profundidade muda.

## 4. Critérios de aceite

### Parte A

1. Um banco da `0.3.0` abre na nova versão com todas as partidas, análises e configurações, exceto as análises de partidas com `[FEN]` fora do padrão.
2. Uma análise interrompida aparece como parcial, com a contagem. "Continuar" parte dela.
3. Resultado, cor e destaque acompanham o usuário configurado, sem diferenciar maiúsculas, e mudam quando ele muda.
4. Cada filtro, a busca e as combinações seguem 2.2, com contadores certos. Voltar da Revisão preserva filtros, linhas e rolagem.
5. Com 5.000 partidas, a lista abre e responde aos filtros sem travar de forma perceptível, exceto na primeira abertura após a migration.
6. "Sincronizar" pede só os meses de 90 dias. O histórico pede todos. Uma segunda busca não pede meses fechados.
7. Uma variante e um PGN ilegível no meio do mês não impedem as outras partidas, e aparecem na contagem.
8. Cancelar, 429 e queda de rede no meio preservam os meses gravados, mostram o motivo e permitem retomar.
9. Usuário inexistente mostra erro próprio.
10. Uma partida com `[FEN]` padrão ou de posição montada é lida e exibida a partir da posição certa.
11. Queda do motor no meio mantém as posições da rodada.
12. `docs/banco-de-dados.md` descreve todas as tabelas, e o teste falha se ele divergir do banco.

### Parte B

13. Um lote usa um único processo do Stockfish e analisa todas as pendentes filtradas, na ordem.
14. Cancelar uma, na fila ou em andamento, não afeta as outras. Cancelar tudo encerra o Stockfish em poucos segundos.
15. Uma análise individual pedida durante o lote começa assim que a posição atual termina, e o lote continua depois.
16. Sem motor, o lote para na primeira partida, com um erro só.
17. "Interromper e atualizar" durante um lote fecha o Stockfish antes do instalador. Se a instalação falhar, o lote continua.
18. A confirmação e a barra mostram a estimativa conforme 2.7.
19. Recarregar a interface ou trocar de tela mostra o estado real da fila.

### As duas

20. Tudo da seção 2.9 continua funcionando.
21. `cargo test --workspace`, `npm test`, `npm run build` e o CI passam.

## 5. Contrato

Os comandos são locais, sem rota de rede, e a autorização não muda. A UI não acessa o banco nem o motor. Todo SQL usa parâmetros.

### 5.1 Leitura de PGN (`pgn.rs`)

```rust
pub struct Game { pub headers: Headers, pub initial_fen: String, pub moves: Vec<Ply> }

pub enum PgnError {
    Empty,
    IllegalMove { san: String, number: usize, game: usize },
    InvalidFen { game: usize },
    UnsupportedVariant { name: String, game: usize },
}

pub struct RawGame { pub text: String, pub game: Result<Game, PgnError> }

/// Uma entrada por partida do texto. Uma ilegível não afeta as outras.
pub fn read_games(text: &str) -> Vec<RawGame>;

/// Como hoje: falha na primeira partida ilegível.
pub fn parse_pgn(text: &str) -> Result<Vec<Game>, PgnError>;
```

`read_games` absorve o `split_raw_games` de `store.rs`, que repete a mesma regra. `Standard`, `Chess` e `From Position` não contam como variante. A FEN é validada pelo `shakmaty` em `CastlingMode::Standard`; `INVALID_CASTLING_RIGHTS` vira `UnsupportedVariant`, e os outros erros, `InvalidFen`.

### 5.2 Sincronização (`chesscom.rs`)

```rust
pub struct Month { pub year: u16, pub month: u8 }          // texto e JSON: "2026-12"
pub struct RemoteGame { pub url: String, pub pgn: String, pub end_time: i64, pub rules: String }

pub trait ChessComSource {
    fn months(&self, user: &str) -> Result<Vec<Month>, SyncError>;
    fn games(&self, user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError>;
}

pub enum SyncError {
    UserNotFound(String),
    RateLimited { retry_after: Option<Duration> },
    Network(String),
    BadResponse(String),
    Store(StoreError),
}

pub enum SyncRange { Recent, Full }                        // JSON: "recent" | "full"

pub struct SyncProgress { pub month: Month, pub done: usize, pub total: usize, pub new_games: usize }

pub struct SyncReport {
    pub new_games: usize,
    pub total_games: usize,
    pub skipped_variants: usize,
    pub skipped_unreadable: usize,
    pub months_done: usize,
    pub months_total: usize,
    pub interrupted: Option<Interruption>,
}

#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Interruption { Cancelled, Failed { message: String } }

impl AppService<'_> {
    /// `now`: segundos Unix. Decide a janela de 90 dias e quais meses estão fechados.
    pub fn sync_games(&self, source: &dyn ChessComSource, range: SyncRange, now: i64,
        cancel: &AtomicBool, on_progress: impl FnMut(SyncProgress)) -> Result<SyncReport, ServiceError>;
}
```

- `Err` só quando nada foi buscado: sem usuário, usuário não encontrado ou falha antes do primeiro mês concluído. Cancelar (mesmo antes do primeiro mês concluído) ou falhar depois do primeiro mês devolve `Ok` com `interrupted`.
- `total_games` conta as partidas lidas nesta busca. Os meses pulados por estarem fechados não entram em `months_total`.
- O download acontece **fora** da transação. As partidas do mês e a linha em `sync_months` entram na mesma transação.
- `HttpSource`: `http_status_as_error(false)`, para ler o status e `Retry-After`; tempo máximo de 60 s por requisição; corpo de até 64 MB.
- `ImportReport`, da importação manual, ganha `skipped_variants` e `skipped_unreadable`.

### 5.3 Lista (`service.rs`)

```rust
pub struct GameRow {
    pub id: i64,
    pub white: String, pub black: String,
    pub white_elo: Option<u32>, pub black_elo: Option<u32>,
    pub result: String,
    pub date: Option<String>,
    pub time_control: Option<String>,
    pub user_color: Option<Color>,
    pub user_result: Option<UserResult>,    // "win" | "loss" | "draw"; None sem o usuário ou com "*"
    pub opening: Option<Opening>,
    pub ply_count: Option<u32>,             // None: PGN ilegível
    pub analysis: AnalysisStatus,
}

#[serde(tag = "status", rename_all = "snake_case")]
pub enum AnalysisStatus {
    None,
    Partial { done: u32, total: u32 },      // em posições: total = ply_count + 1
    Complete { accuracy_white: f32, accuracy_black: f32 },
    Unsupported,
}
```

- Saem `key`, `link` e `analysed`: a UI não usa os dois primeiros, e `analysis` substitui o último.
- `list_games` primeiro completa os resumos que faltam ou têm versão diferente de `SUMMARY_VERSION`. Faz isso em blocos de 500, cada um numa transação `IMMEDIATE` que cobre leitura, cálculo e gravação, para não gravar um resumo antigo sobre uma análise nova.
- `SUMMARY_VERSION` sobe quando mudarem o livro, os limiares, a fórmula de precisão ou o parser.
- `ReviewPayload` ganha `initial_fen: String`.

### 5.4 Fila (`analyses.rs`, Parte B)

`AnalysisQueue` substitui `AnalysisRegistry` e é a única que abre o motor para analisar.

```rust
pub type EngineFactory = Box<dyn Fn(&Settings) -> Result<Box<dyn Engine>, String> + Send>;

impl AnalysisQueue {
    /// Cria a thread que analisa. `on_event` é chamado fora da trava interna.
    pub fn start(db_path: PathBuf, engine: EngineFactory,
        on_event: impl Fn(QueueEvent) + Send + 'static) -> Self;
    /// `urgent`: pedido individual, à frente do lote. Ignora o que já está na fila.
    pub fn enqueue(&self, game_ids: &[i64], urgent: bool) -> Result<(), AnalysisError>;
    pub fn cancel(&self, game_id: i64);
    pub fn cancel_all(&self);
    pub fn snapshot(&self) -> QueueSnapshot;
    pub fn is_running(&self) -> bool;                                  // em andamento ou na fila
    pub fn stop_all(&self, timeout: Duration) -> Result<(), AnalysisError>;  // pausa a fila
    pub fn allow_new(&self);                                           // retoma a fila
}

pub struct QueueSnapshot {
    pub revision: u64,                      // cresce a cada mudança
    pub running: Option<Running>,           // game_id, done, total
    pub queued: Vec<i64>,                   // na ordem de execução
    pub batch: Option<Batch>,               // total, done, failed: Vec<Failure { game_id, message }>
    pub ms_per_position: Option<u32>,       // ritmo medido para a profundidade e as threads atuais
    pub stopped: Option<String>,            // por que o lote parou sozinho
}

pub enum QueueEvent {
    Progress { game_id: i64, done: usize, total: usize },
    Changed { snapshot: QueueSnapshot, ended: Option<Ended> },
}
pub struct Ended { pub game_id: i64, pub outcome: Outcome }

#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome { Finished, Cancelled, Failed { message: String } }
```

- Dar a vez a uma análise individual não é um desfecho: a partida do lote volta a `queued`, sem `ended`.
- `AppService::analyse_game` passa a devolver `Result<(), ServiceError>` e grava o que tiver em **qualquer** saída.
- O ritmo fica em `settings`, chave `analysis_pace`, no formato `profundidade:threads:multipv:ms`. É apagável sem prejuízo.

### 5.5 Comandos e eventos Tauri

| Comando | Parte | Mudança |
|---|---|---|
| `sync_games { range }` | A | devolve `SyncReport` e emite `sync-progress`. Uma segunda chamada durante a primeira é recusada |
| `cancel_sync` | A | novo |
| `list_games` | A | passa a rodar fora da thread principal, porque pode calcular resumos |
| `import_pgn`, `import_pgn_file` | A | fora da thread principal; relatório com as puladas |
| `enqueue_analyses { game_ids, urgent }` | B | novo; volta na hora |
| `cancel_analysis { game_id }` | B | vale também para partida na fila |
| `cancel_all_analyses`, `get_analysis_queue` | B | novos |
| `analyse_game` | B | sai |
| `is_analysis_running`, `stop_analyses`, `allow_analyses` | B | mesmos nomes, sobre a fila |

Eventos: `sync-progress` (`SyncProgress`), `analysis-progress` (como hoje) e `analysis-queue` (`{ snapshot, ended }`).

### 5.6 UI

- `api/tauri.ts` continua o único arquivo que fala com o Tauri.
- **`lib/sync.tsx`** (A) e **`lib/analysis.tsx`** (B) ficam acima das telas e são os únicos donos de sincronização e fila. O segundo lê `get_analysis_queue` ao montar, **depois** de registrar os eventos, e ignora `revision` menor que a última.
- `useAnalysis(gameId)` mantém a forma da P8 e ganha `{ status: "queued" }`.
- `ANALYSIS_CANCELLED` sai.
- Se os eventos não puderem ser registrados, analisar mostra um erro, porque sem eles a tela não saberia do fim.
- **`lib/games.ts`**: funções puras de filtro, busca, contadores, pendentes e estimativa.
- Componentes: `Segmented`, `GamesFilters`, `GamesTable`, `BatchBar`. O `Board` recebe o fim da partida como propriedade.

### 5.7 Banco

Migration 2 em `crates/core/src/store.rs`, `docs/banco-de-dados.md` com **todas** as tabelas e o teste `crates/core/tests/banco_de_dados.rs`, que compara colunas, tipos, nulos e chaves estrangeiras nos dois sentidos. Os três entram no mesmo PR (Parte A).

## 6. Modelo de dados

| Pergunta | Resposta |
|---|---|
| Fatos novos (o que alguém registra) | `sync_months`: o mês de um usuário foi buscado inteiro, depois de fechado. |
| Resultados calculados, e onde são calculados | `game_summaries`: lances, abertura, posições analisadas e precisões. `AppService::list_games` calcula a partir de `games.pgn` e `analyses.evals_json`. A tabela inteira pode ser apagada sem perda. Cor e resultado do usuário são calculados ao listar. |
| O que muda com o tempo, e como a mudança não altera o passado | A análise muda: os gatilhos apagam o resumo dela. A regra de cálculo muda: `version` diferente refaz o resumo. O usuário configurado muda: `sync_months` é por usuário, e cor e resultado não são gravados. |
| Specs ainda não implementadas que usam o mesmo dado | P10, ainda sem spec, lê `game_summaries` (seção 7). |
| Regras que o próprio banco garante | Um resumo por partida, apagado com ela; ECO e nome juntos; as duas precisões juntas; mês no formato `AAAA-MM`; nenhum resumo sobrevive a uma mudança na análise. |
| Quem grava e quem lê | `game_summaries`: grava e lê `list_games`; os gatilhos apagam. `sync_months`: grava e lê a sincronização. |
| O que acontece com as linhas que já existem | Partidas e configurações não mudam. Os resumos são calculados na primeira listagem. Análises de partidas com `[FEN]` fora do padrão são apagadas. `sync_months` começa vazia, e os meses são buscados de novo uma vez, sem duplicar partidas. |
| O que acontece ao restaurar um backup de antes da migration | O app aplica a migration ao abrir e refaz os resumos. `merge_from` já migra o banco antigo antes de juntar; ele não copia `game_summaries` nem `sync_months`, que se refazem. |

Migration, conferida em um banco com dados e com a `0.3.0` abrindo e gravando no resultado:

```sql
CREATE TABLE game_summaries (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    ply_count INTEGER,                      -- nulo: PGN que o app não lê
    eco TEXT,
    opening TEXT,
    analysed_positions INTEGER NOT NULL,
    accuracy_white REAL,                    -- nulas enquanto a análise não está completa
    accuracy_black REAL,
    CHECK ((eco IS NULL) = (opening IS NULL)),
    CHECK ((accuracy_white IS NULL) = (accuracy_black IS NULL))
);
CREATE TRIGGER analyses_inserted AFTER INSERT ON analyses BEGIN
    DELETE FROM game_summaries WHERE game_id = NEW.game_id;
END;
CREATE TRIGGER analyses_updated AFTER UPDATE ON analyses BEGIN
    DELETE FROM game_summaries WHERE game_id = NEW.game_id;
END;
CREATE TABLE sync_months (
    username TEXT NOT NULL,                 -- em minúsculas
    month TEXT NOT NULL
        CHECK (month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND substr(month, 6) BETWEEN '01' AND '12'),
    synced_at INTEGER NOT NULL,             -- segundos Unix do início da busca
    PRIMARY KEY (username, month)
);
DELETE FROM analyses WHERE game_id IN (
    SELECT id FROM games
     WHERE instr(pgn, '[FEN "') > 0
       AND instr(pgn, '[FEN "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq ') = 0
);
```

## 7. O que a P10 vai precisar

Nada disto entra agora.

- **Já fica pronto:** data (`games.date`, comparável como texto), abertura, precisões, e as regras de cor e resultado do usuário. Partidas sem o usuário ficam fora do Dashboard.
- **Falta:** a contagem de lances por classe e por lado. A P10 acrescenta as colunas em `game_summaries` e sobe `SUMMARY_VERSION`; o recálculo já existe e não chama o motor.
- **90 dias** ficam cobertos pela sincronização padrão. "Tudo" só é completo depois do histórico, e o Dashboard precisará dizer isso.

## 8. Plano de testes

- **PGN** (`tests/pgn.rs`): FEN padrão, posição montada, início pelas pretas, FEN inválida, Chess960 com e sem `[Variant]`, e um arquivo com partida boa, ruim e boa.
- **Sincronização** (`tests/chesscom.rs`), com fonte falsa: 90 dias em 3 e em 4 meses, virada de ano, mês fechado e não fechado no limite das 48 horas, histórico, retomada, 404 nos dois lugares, 429 que passa e que esgota (com `retry_after` zero, sem espera real), rede no meio, cancelamento durante a espera, variante e ilegível no meio do mês, troca de usuário.
- **`HttpSource`**, com servidor local em `127.0.0.1`: 404, 410, 429 com e sem `Retry-After`, 5xx e corpo acima de 10 MB. Para isso, o endereço base é parâmetro de um construtor.
- **Lista** (`tests/service.rs`): cada `AnalysisStatus`, resultado nas duas cores e sem usuário, resumo refeito após nova análise e após versão nova, falha do motor que salva.
- **Banco** (`tests/store.rs`, `tests/banco_de_dados.rs`): migration em banco vazio e em banco da `0.3.0` com dados, inclusive `[FEN]`; documento igual ao banco.
- **Fila** (`tests/analyses.rs`), com motor falso e banco em arquivo: ordem, um motor por vez, sem duplicar, individual à frente, cancelar na fila, cancelar a atual, cancelar tudo, falha isolada, motor ausente, três falhas, parar e retomar, tempo esgotado, ritmo.
- **UI, funções puras** (`lib/games.test.ts`): cada regra de 2.2 e a estimativa.
- **UI, telas**, com `api/tauri` simulado: tabela, filtros, estado preservado, sincronização com progresso, cancelamento e avisos, lote, confirmação e barra.
- **Pendências do Reviewer da P8:** evento atrasado não ressuscita uma análise encerrada, e o listener é removido ao desmontar, inclusive se o registro terminar depois. Também o rótulo do tabuleiro no fim da partida.
- **QA no app real:** atualizar da `0.3.0` pelo botão com um banco usado; sincronizar; lote com Stockfish; individual durante o lote; atualizar durante o lote; tabela a 900x640 e 1200x800.

## 9. Riscos

| Risco | Mitigação |
|---|---|
| `src-tauri` não roda no container: comandos e eventos só são provados no app | casca fina, regras no core, compilação no CI e QA no Windows |
| Horas de CPU em um lote grande | estimativa antes, cancelamento e 2 threads por padrão |
| Banco cresce cerca de 17 KB por partida analisada (85 MB com 5.000) | aceito |
| Histórico longo: tempo de rede não medido, por não consultar a API | progresso, cancelamento e retomada |
| Voltar à `0.3.0` | ela abre o banco novo, e os gatilhos mantêm os resumos certos |
