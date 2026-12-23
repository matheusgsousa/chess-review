# Redesign: visão geral das porções P8 a P10

- **Data:** 2026-12-23
- **Status:** Em implementação (P8 e P9 implementadas; P10 em implementação)
- **Spec pai:** [2026-12-21-chess-review-design.md](2026-12-21-chess-review-design.md)
- **Porções detalhadas:** [P8: Revisão](2026-12-23-p8-redesign-revisao.md), [P9: Partidas](2026-12-23-p9-redesign-partidas.md), [P10: Dashboard](2026-12-23-p10-redesign-dashboard.md)

Este documento divide o trabalho. Os seis tópicos obrigatórios ficam na spec de cada porção; a da P10 será escrita quando a P9 estiver na `main`.

## Origem

O usuário entregou um pacote de redesign (React, CSS e um `ARCHITECTURE.md`), que fica fora do repositório. Ele é a referência de visual e de funções, não código para copiar por cima.

## Decisões do usuário

- O redesign é a prioridade, em três porções, com uma versão por porção, cada uma recebida pelo botão de atualização.
- O Dashboard tem os períodos 30 dias, 90 dias e Tudo, e abre em 30 dias, nunca em Tudo.
- O rótulo "Capivara" substitui "Erro grave".
- **Brilhante fica fora por ora.** O usuário o entende como "o único lance bom da posição, e jogado"; a regra será pesquisada depois. Os tipos devem permitir incluí-lo sem retrabalho, sem código morto na tela.

## Porções

| Porção | Versão | Entrega |
|---|---|---|
| P8 | 0.3.0 | visual novo, barra lateral e Revisão; Partidas e Configurações atuais no visual novo |
| P9 | 0.4.0 | Partidas com filtros e aberturas, sincronização por período e análise em lote |
| P10 | 0.5.0 | Dashboard |

A ordem segue as dependências: a P9 usa a base visual, a abertura e a cor do usuário da P8. A P10 usa os dados por partida que a P9 vai gravar, e só é útil com muitas partidas analisadas, o que depende do lote.

## O que cada tela pede e o backend não tem

| Tela | Falta hoje |
|---|---|
| Revisão (P8) | avaliação em cp/mate, melhor lance em SAN, nome da abertura, cor do usuário, PGN |
| Partidas (P9) | abertura/ECO, número de lances, precisões e resultado do ponto de vista do usuário na lista; fila de análise com cancelamento; sincronização por período |
| Dashboard (P10) | todas as agregações por período: vitórias por cor, precisão média e evolução, distribuição de lances, aberturas |

## Pendências já encontradas para a P9

Os três primeiros itens são defeitos conhecidos, que continuam na `0.3.0`. A [spec da P9](2026-12-23-p9-redesign-partidas.md) trata todos.

- **"Analisada" errado:** `list_games` marca como analisada qualquer partida com linha em `analyses`, inclusive a cancelada depois da primeira posição. A Revisão mostra a mesma partida como não analisada. O lote depende de corrigir isso.
- **`[FEN]` ignorado:** `parse_pgn` sempre começa da posição inicial padrão. Um PGN com `[FEN]` costuma falhar com "lance ilegal", mas, se os lances forem legais por acaso, é aceito com posições erradas (os dois casos foram reproduzidos).
- **Uma partida ilegível derruba a sincronização:** `sync_recent` para no primeiro PGN que não lê. As partidas anteriores a ele ficam salvas, e as seguintes não entram. Buscar mais meses aumenta a chance de encontrar variantes. Ler `[FEN]`, reconhecer variantes e pular a partida ilegível, com aviso, devem entrar juntos.
- **Dados por partida:** calcular abertura e precisões na listagem exigiria reler todos os PGNs. A P9 deve avaliar gravá-los, com migration, `docs/banco-de-dados.md` e o teste que compara o documento com o banco (skill `data-modeling`).
- **Lote e atualização:** `stop_analyses` precisa parar a fila inteira, não só a partida atual.
- **Partida sem o usuário:** não tem vitória nem derrota "sua". Aparece na lista com o placar e fica fora do Dashboard.

## Abordagem

Aplicada na P8 e registrada em [decisões](../decisions/README.md): adotar componentes, tokens e CSS do redesign, manter o contrato de comandos atual (`snake_case`) e estendê-lo no core a cada porção.

| Alternativa | Por que foi rejeitada |
|---|---|
| Copiar o pacote inteiro e trocar o backend para o contrato `camelCase` dele | reescreve comandos que funcionam e perde o que o pacote não tem: atualização, seta, cancelar análise, colar PGN, convite sem usuário, Configurações e erros em pt-BR |
| Só mudar o CSS das telas atuais | não entrega barra lateral, barras dos jogadores, cartão do lance nem tabela em duas colunas |

## Propostas do orquestrador

Ainda não são decisões do usuário.

- Sincronização da P9: últimos 90 dias por padrão, com ação separada para buscar o histórico completo.
- Nada do que existe se perde ao trocar o visual.

## Questões em aberto

Não bloqueiam a P8.

1. **P9:** o lote analisa todas as pendentes, como no pacote, ou só as filtradas? A spec propõe as filtradas: com 5.000 partidas, "todas" leva mais de um dia.
2. **P10:** "Winrate" é vitórias sobre o total, com empate valendo zero, como no pacote?
3. **Brilhante:** regra de classificação, a pesquisar.
