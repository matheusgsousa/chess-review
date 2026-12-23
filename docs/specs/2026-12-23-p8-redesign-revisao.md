# Spec: P8 — Visual novo, barra lateral e Revisão

- **Data:** 2026-12-23
- **Status:** Implementada, com itens [não verificados no app real](../plans/2026-12-23-p8-redesign-revisao.md#não-verificado-no-app-real)
- **Visão geral:** [2026-12-23-redesign-visao-geral.md](2026-12-23-redesign-visao-geral.md)
- **Plano:** [../plans/2026-12-23-p8-redesign-revisao.md](../plans/2026-12-23-p8-redesign-revisao.md)

## 1. Contexto

- **Onde roda:** app desktop Tauri 2, com WebView2 no Windows e WebKitGTK no Linux. Janela padrão 1200x800 e mínima 900x640. Versão desta entrega: `0.3.0`.
- **Stack:** `crates/core` (Rust), `src-tauri` (casca fina) e `ui/` (React 19, TypeScript, Vite). Nenhuma dependência nova.
- **Estado atual:** barra superior, conteúdo com largura máxima de 1120 px e Revisão com tabuleiro de tamanho fixo. A análise em andamento é estado local da tela de Revisão e se perde ao sair dela.
- **Referência:** pacote de redesign do usuário. "Pacote", abaixo, é ele.
- **Dados:** o banco guarda o PGN e as avaliações do motor por posição (`evals_json`, com cp/mate e melhor lance). Tudo o que a Revisão nova pede sai daí. **Não há mudança de tabela nem migration, e nenhuma partida é reanalisada.**
- **Restrições:** o `src-tauri` não compila no container; o CI o compila. Testes da UI rodam em uma cópia de `ui/` fora do repositório. O repositório é público: só nomes fictícios.

### Decisões do usuário (2026-12-23)

- A partida abre na **posição inicial**.
- As peças são **desenhadas (SVG)**, e não símbolos Unicode: no tabuleiro, nas capturas e no avatar.
- O rótulo **"Capivara"** está confirmado.

## 2. Requisitos

### 2.1 Estrutura do app

- **Barra lateral** de 72 px com "Partidas", "Revisão" e "Config."; este último tem nome acessível "Configurações". O Dashboard não aparece enquanto não existir.
- **Revisão** na barra abre a última partida revisada nesta sessão. Sem nenhuma, mostra "Nenhuma partida selecionada" e o botão "Ver partidas".
- O app ocupa a janela inteira e a página não rola. Partidas e Configurações rolam por dentro.
- O aviso de atualização fica no topo da área de conteúdo, em todas as telas, e **reduz** a altura disponível em vez de empurrar a tela para fora da janela.

### 2.2 Revisão

- **Tabuleiro:** o maior quadrado que cabe na área, com coordenadas, destaque do último lance e selo da classe na casa de destino.
- **Seta do melhor lance:** continua em Imprecisão, Erro e Capivara.
- **Barras dos jogadores**, acima e abaixo do tabuleiro: nome, rating, "você" quando for o usuário, peças capturadas, vantagem de material e relógio.
- **Barra de avaliação** ao lado do tabuleiro, que acompanha a inversão.
- **Cabeçalho:** abertura (ou "A vs B", se desconhecida), ritmo, data e resultado.
- **Cartão do lance:** lance, classe em frase ("Nf6 é o melhor"), avaliação, "Melhor era X" e precisão dos dois lados. "Melhor era" não aparece em Melhor nem em Livro.
- **Tabela de lances** em colunas Nº, Brancas e Pretas. O lance ativo fica visível, também quando a altura da tabela muda.
- **Gráfico** da avaliação, com marcas em Erro e Capivara. Clicar leva ao lance.
- **Controles:** início, anterior, próximo, fim, inverter e copiar PGN. Teclado: ←, →, Home, End e F.
- **Copiar PGN** copia o texto original salvo e confirma com "Copiado". Se falhar, mostra o erro.

### 2.3 Análise

- Em partida não analisada, o lugar do gráfico mostra "Analisar partida". Durante a análise, mostra `feitas / total` e "Cancelar análise".
- **A análise sobrevive à troca de tela.** Ao voltar, o progresso e o cancelamento continuam lá, sem oferecer uma segunda análise.
- Ao terminar, a Revisão aberta mostra o resultado e mantém o lance selecionado e a orientação.
- Entre o fim da análise e a chegada do resultado, mostra "Carregando o resultado...", sem oferecer analisar.
- Falha aparece em pt-BR, como erro. Cancelar não é falha: mostra "Análise cancelada. O que já foi analisado está salvo.", em texto neutro. Os dois somem ao analisar de novo.

### 2.4 Partidas e Configurações

Mesmas funções e textos de hoje, com o visual novo. Na lista, data e ritmo usam o mesmo formato da Revisão, como no pacote: sincronizar, colar PGN, escolher arquivo, convite sem usuário, lista com status, motor (escolher, usar embutido, testar), limites e "Atualizações".

### 2.5 Classificação

- "Erro grave" passa a se chamar **"Capivara"** na tela. No core e no JSON continua `Blunder`.
- Rótulo, frase, símbolo e cores ficam em um único mapa `Record<MoveClass, …>`. Incluir `Brilliant` no futuro é acrescentar a variante ao tipo, e o compilador aponta o que falta. Nada de Brilhante entra agora.

### 2.6 Peças

- Conjunto **Cburnett** (12 SVG), de Colin M. L. Burnett, obtido das páginas originais no Wikimedia Commons (`File:Chess_klt45.svg` e as outras 11). O autor o oferece sob GFDL, **BSD de 3 cláusulas** e GPL. Usamos a BSD, compatível com um repositório público.
- Os arquivos ficam em `ui/src/assets/pieces/`, com o texto da licença e o crédito ao lado, e o README cita os dois. Nada é baixado ao rodar o app e não há dependência npm.
- A BSD exige o aviso também nos pacotes distribuídos. Por isso Configurações ganha, no fim, "Créditos e licenças", com o texto completo. É o único texto novo dessa tela.

### 2.7 Problemas do pacote e decisões

Verificados no código do pacote e do app.

| Tema | Problema | Decisão |
|---|---|---|
| Sinal da avaliação | o motor pontua do ponto de vista de quem joga; o pacote espera o das brancas | o core converte e a UI nunca inverte sinal |
| Xeque-mate no tabuleiro | o motor registra `Mate(0)`. No pacote, `mateIn: 0` pinta a barra para as pretas e mostra "M0" mesmo quando as brancas venceram | o mate informa o **vencedor**. Com 0 lances, o cartão mostra "Mate" e a barra "#" |
| Afogamento | o motor registra `Cp(0)` | mostra `0.00` |
| Sem avaliação | o pacote mostra `0.0`, como se fosse igualdade | barra no meio, sem número; cartão com "—" |
| Usuário fora da partida ou vazio | o pacote exige `userColor` | `user_color` é nulo: brancas embaixo e nenhum "você" |
| Análise parcial | não prevista | conta como não analisada. "Analisar partida" continua de onde parou |
| Partida sem lances | não prevista | mostra a posição inicial, tabela vazia e nenhum botão de análise |
| Início pelas pretas | o pacote usa a paridade do índice | tabela, relógios e numeração usam a cor do lance e o número da FEN. A leitura de `[FEN]` fica para a P9 |
| Material e promoção | o pacote compara com o conjunto inicial: um peão promovido aparece como capturado | capturas saem dos lances jogados, inclusive en passant; a vantagem sai das peças no tabuleiro |
| Data | `new Date("AAAA-MM-DD")` é UTC e volta um dia no Brasil; o pacote omite o ano | formatar os números de `AAAA.MM.DD` sem fuso, com o ano. Data incompleta ("????.??.??") é omitida |
| Ritmo | o pacote só entende base e incremento | "600" → "Rápida 10 min"; "180+2" → "Blitz 3\|2"; "30" → "Bullet 30 s"; "1/86400" → "Diária 1 dia"; "-", "?" ou ausente → omitido; outro formato → texto original |
| Relógio | o pacote arredonda, usa a base como relógio inicial sempre e marca alguém "na vez" após o fim | truncar segundos; relógio inicial só com base conhecida; sem relógio nos lances, não mostrar; sem destaque no último lance |
| Peças | tanto o app atual quanto o pacote usam Unicode. No Windows, ♟ pode virar emoji | usar as peças desenhadas da seção 2.6. Sem opção para trocar o conjunto |
| Tipos do React 19 | `Icon.tsx` usa o `JSX` global e não compila (único erro do pacote no `tsc`) | usar `ReactNode` |
| Container queries | exigem Chromium 105 ou Safari 16 | aceitar. O WebView2 se atualiza sozinho; no Linux, conferir no AppImage |
| Altura | `.app-shell` tem `100vh`; com o aviso, a tela estoura, e o `body` não rola | conteúdo em coluna flexível, e a Revisão ocupa o que sobra |
| Rolagem | `.page` esconde o excesso e cortaria Configurações | Partidas e Configurações rolam por dentro |
| Janela mínima | pelas medidas do CSS, a 900x640 sobram cerca de 364 px de tabuleiro, limitado pela largura, e 210 px de tabela sem aviso | aceitar. A tabela tem no mínimo 120 px, ou 72 px se o painel tiver até 570 px de altura, e o painel rola se faltar altura |
| Tabuleiro acessível | `grid` sem linhas e 64 casas anunciadas | imagem única com rótulo que descreve o lance e quem joga; casas ocultas ao leitor |
| Classe na tabela | o ícone é oculto ao leitor de tela | o nome do botão inclui a classe |
| Contraste | símbolo branco sobre verde: 2,4:1; título "capivara" sobre o cartão: 2,95:1; texto sutil: 4,39:1, e não 4,6 | símbolo escuro em Melhor, Excelente e Livro; título em `#E57370`; texto sutil `#918F8A` |
| Atalho F | dispara também com Ctrl+F | ignorar atalhos com Ctrl, Alt ou Meta e em campos de texto |
| Botões nos extremos | desabilitar o botão focado pode perder o foco do teclado | `aria-disabled`, sem ação |
| Copiar PGN | a falha é ignorada | mostrar o erro |
| Erros | `String(e)` mostra "Error: …" | manter `errorMessage` |
| Lance ao abrir | o pacote abre na posição final; o app, na inicial | posição inicial, por decisão do usuário |
| Fonte Inter | não vem com o pacote | não incluir; vale a fonte do sistema |

## 3. Não-requisitos

- Dashboard, filtros, abertura na lista, análise em lote e sincronização por período.
- Brilhante, inclusive cor, símbolo ou item de tipo sem uso.
- Mudar limiares, fórmula de precisão ou banco de dados.
- Ler `[FEN]` ou variantes, e corrigir o "Analisada" de análise parcial (P9).
- Traduzir nomes de aberturas, que vêm em inglês da tabela embutida.
- Tema claro, conjuntos de peças, sons, animação de peças e redimensionar painéis.
- Manter a análise após fechar ou recarregar o app.

## 4. Critérios de aceite

1. A `0.3.0` abre em Partidas, com a barra lateral e sem Dashboard.
2. Uma partida analisada na `0.2.x` abre com avaliação, melhor lance em SAN, abertura e precisões **sem chamar o motor**.
3. A avaliação tem o sinal das brancas após lances dos dois lados. Um mate das brancas mostra "Mate" e a barra toda branca; um das pretas, toda preta.
4. Nas pretas do usuário, o tabuleiro abre invertido, com "você" embaixo. Sem usuário ou fora da partida, abre com as brancas embaixo e sem "você".
5. Todos os controles, o teclado, a tabela e o gráfico levam ao lance certo. Ctrl+F não inverte.
6. Após uma promoção, o peão promovido não aparece como capturado, e a vantagem reflete a peça nova.
7. Sair da Revisão durante a análise e voltar mostra o progresso atual e permite cancelar. O motor roda uma única vez.
8. "Copiar PGN" coloca no clipboard o texto salvo, no Windows e no AppImage.
9. A 1200x800 e a 900x640, com e sem o aviso de atualização, o tabuleiro continua quadrado e todos os controles são alcançáveis.
10. Tudo da seção 2.4 funciona como antes, e a atualização continua funcionando a partir da Revisão.
11. "Erro grave" não aparece na interface. Nenhum código de Brilhante existe.
12. As peças são as desenhadas em todas as telas, e a licença aparece no repositório e no app.
13. `cargo test --workspace`, `npm test`, `npm run build` e o CI passam.

## 5. Contrato

### 5.1 Core: `AppService::get_review` e `analyse_game`

As assinaturas não mudam. O payload **ganha** campos e nenhum sai:

```rust
pub struct ReviewPayload {
    // ...campos atuais...
    pub user_color: Option<Color>,          // usuário configurado x jogadores, sem diferenciar maiúsculas
    pub opening: Option<Opening>,
    pub initial_eval: Option<PositionEval>, // None se não analisada
    pub pgn: String,                        // texto salvo, sem alteração
}

pub struct PlyData {
    // ...campos atuais...
    pub eval_after: Option<PositionEval>,   // None se não analisada
    pub best_san: Option<String>,           // melhor lance na posição ANTES deste lance
}

pub struct Opening { pub eco: String, pub name: String }

/// Avaliação sem depender de quem joga.
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PositionEval {
    Cp { cp: i32 },                       // positivo = brancas melhores
    Mate { winner: Color, moves: u32 },   // moves 0 = mate no tabuleiro
}
```

JSON: `{"kind":"cp","cp":-35}` e `{"kind":"mate","winner":"White","moves":3}`.

| Campo | Origem |
|---|---|
| `initial_eval`, `eval_after` do lance `i` | `evals[0]` e `evals[i + 1]`, convertidos pela vez de jogar da FEN. `Mate(n)` com `n > 0`: vence quem joga; `n <= 0`: vence o outro |
| `best_san` do lance `i` | `evals[i].best_uci` aplicado a `fen_before`, com sufixo de xeque. Vazio ou ilegal vira `None`, sem erro |
| `opening` | última posição da partida que encerra uma linha da tabela ECO embutida. Sem correspondência, `None` |
| `user_color` | `chesscom_user` salvo |
| `pgn` | `Store::game_pgn` |

`OpeningBook` passa a guardar ECO e nome das posições finais de linha e expõe `opening_of(&Game) -> Option<Opening>`. `contains_fen` não muda, portanto as classes também não.

### 5.2 Comandos Tauri

Nenhum comando ou permissão novo. `get_review` e `analyse_game` devolvem o payload acima. A autorização não muda: comandos locais, sem rota de rede.

### 5.3 UI

- `api/tauri.ts` continua o único arquivo que fala com o Tauri e espelha os tipos.
- **Análises em andamento:** um módulo acima das telas é o único dono de `analyseGame`, `cancelAnalysis` e `onAnalysisProgress`.

```ts
type AnalysisRun =
  | { status: "running"; progress: { done: number; total: number } | null }
  | { status: "finished" }   // a Revisão busca get_review de novo
  | { status: "cancelled" }
  | { status: "failed"; message: string };

/** undefined = nenhuma análise pedida nesta sessão. */
function useAnalysis(gameId: number): {
  run: AnalysisRun | undefined;
  start: () => void;            // sem efeito se já estiver em andamento
  cancel: () => Promise<void>;
};
```

- **Cancelamento:** a UI o reconhece pelo texto de `ServiceError::Cancelled` ("análise cancelada"), fixado por teste no core.
- **Funções puras** em `lib/`, com as regras da seção 2.7: posição e capturas até o lance N, e formatação de avaliação, relógio, data e ritmo.
- **Formatos:** `+0.26`, `−2.40`, `0.00`, `M3`, `−M2`, `Mate`; precisão `88,4%`. A barra e o gráfico limitam a escala a ±5 peões, com a barra entre 5% e 95%; mate preenche tudo.
- **Tokens:** `styles/tokens.css` é a fonte das cores; o TypeScript usa `var(--…)` em vez de repetir valores.
- **Estáveis para testes:** `data-square`, `best-move-arrow` e `eval-point-<n>`, em que `n` passa a ser o meio-lance (0 = posição inicial).

## 6. Plano de testes

- **Core** (`tests/service.rs`, `tests/book.rs`), com motor falso e banco em memória: sinal após lance de cada lado; mate em N e mate no tabuleiro para os dois vencedores; roque, promoção e xeque em `best_san`; `best_uci` vazio; abertura, transposição e ausência; `user_color` com maiúsculas, vazio e ausente; PGN idêntico; análise parcial com campos nulos; análise já salva lida sem motor.
- **Funções puras da UI:** cada linha de data, ritmo, relógio, avaliação e material da seção 2.7, inclusive en passant, promoção e início pelas pretas.
- **Telas**, com `api/tauri` simulado: Revisão analisada, não analisada e sem lances; teclado; seta; cópia com sucesso e falha; navegação; análise que sobrevive à troca de tela. Os testes atuais de Partidas, Configurações e aviso continuam passando sem mudar o que verificam.
- **Testes que mudam:** "Erro grave" vira "Capivara", o relógio sai da lista de lances para as barras, e `eval-point-<n>` muda de índice.
- **Fora do alcance do jsdom**, a conferir no app: tamanho do tabuleiro, janela mínima, aviso visível, peças, clipboard e contraste.
- **QA fim a fim no Windows:** abrir uma partida já analisada, analisar outra, trocar de tela, cancelar, retomar, copiar PGN e atualizar da `0.2.1` para a `0.3.0` pelo botão. No Linux, repetir tabuleiro, peças e cópia no AppImage.
