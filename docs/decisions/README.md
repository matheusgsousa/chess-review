# Decisões

Uma entrada por decisão relevante, mais recentes no topo:

```markdown
## AAAA-MM-DD: <título>

**Contexto.** <o problema>
**Decisão.** <o que foi escolhido>
**Alternativas descartadas.** <o quê e por quê>
**Consequências.** <o que muda, o que fica mais difícil>
```

## 2026-12-24: Regras próprias para Brilhante e Grande lance

**Contexto.** O Chess.com descreve Brilhante e Grande lance em artigos de ajuda, mas não publica limiares nem trata de todos os casos. Na 0.6.0, trocas e contra-ataques viravam Brilhante, e o sacrifício que forçava o mate não.
**Decisão.** Seguir os artigos no que eles dizem e completar com escolhas nossas: limiares e faixas de resultado por Elo, definição de final, desconto só da peça recuperada em resposta, e excluir de Grande lance a recaptura simples e o mate em 1, e dos dois o lance repetido na mesma posição. As regras completas estão na [spec P11](../specs/2026-12-23-p11-classificacoes-especiais.md), seção 2.1.
**Alternativas descartadas.** Ajustar os limiares até acertar uma amostra de partidas (decora a amostra e piora o resto); descontar também o peão capturado em resposta (nega sacrifícios de peça por peão).
**Consequências.** As classes podem diferir das do Chess.com. Mudar a regra exige subir `SUMMARY_VERSION`, e o recálculo não usa o motor.

## 2026-12-23: Fila de análises (`AnalysisQueue`) no core em vez da UI

**Contexto.** A análise em lote permite enfileirar dezenas ou centenas de partidas, e o usuário ainda pode abrir uma partida específica para análise individual ou iniciar uma atualização do app (P7) durante o processo.
**Decisão.** Implementar `AnalysisQueue` em `crates/core/src/analyses.rs` com uma única thread trabalhadora (um processo Stockfish por vez), fila com prioridade (`urgent`) para pedidos individuais à frente do lote, eventos de progresso e término com desfecho explícito (`completed`, `cancelled`, `failed`) e coordenação `stop_all`/`allow_new` integrada ao updater da P7.
**Alternativas descartadas.** Gerenciar a fila no frontend React (não garante um único Stockfish entre recarregamentos, perde o estado da fila na UI e dificulta a coordenação com o updater); abrir múltiplos processos Stockfish em paralelo (dobra o uso de hash e CPU num lote longo e complica progresso, cancelamento e parada para atualização).
**Consequências.** Apenas um Stockfish roda por vez, com pausa e retomada seguras durante atualizações e cancelamento individual ou do lote inteiro; a fila fica testável diretamente no núcleo Rust sem depender do Tauri.

## 2026-12-23: Tabela de resumo pré-calculado (`game_summaries`) com limpeza por gatilhos

**Contexto.** A tela de Partidas precisa exibir abertura, contagem de lances, status de análise e precisões logo na listagem, e recarrega a cada partida concluída. Calcular tudo ao listar 5.000 partidas a partir do PGN e do JSON de avaliações custava cerca de 910 ms por listagem, e adicionar colunas ao final de `games`/`analyses` custava o triplo de uma tabela separada porque o SQLite percorre os textos longos.
**Decisão.** Criar a tabela `game_summaries` preenchida sob demanda por `AppService::list_games` (com controle de versão `SUMMARY_VERSION`) e usar gatilhos (`analyses_inserted` e `analyses_updated`) no SQLite para apagar o resumo sempre que a análise de uma partida for inserida ou atualizada. Cor e resultado do usuário continuam calculados ao listar, sem gravação.
**Alternativas descartadas.** Calcular a cada listagem (lento demais para listas grandes); armazenar colunas diretamente em `games`/`analyses` (mais lento que tabela dedicada); manter o resumo atualizado manualmente em todos os pontos de escrita e na `0.3.0` (sujeito a esquecimento e incompatível com abertura pela versão anterior).
**Consequências.** A listagem cai para poucos milissegundos após o primeiro preenchimento; `game_summaries` pode ser apagada e recalculada sem perda de dados; toda alteração em `analyses` — inclusive por versões antigas do app — invalida o resumo automaticamente no banco.

## 2026-12-23: Contrato de comandos mantido e estendido no redesign

**Contexto.** O pacote de redesign espera um backend com outro contrato, em `camelCase`.
**Decisão.** Manter os comandos Tauri em `snake_case` e acrescentar campos ao payload da revisão. Na P8, nenhum comando mudou de nome ou de parâmetros.
**Alternativas descartadas.** Trocar o backend pelo contrato do pacote: reescreve comandos que funcionam e perde funções que o pacote não tem, como atualização e cancelar análise.
**Consequências.** Cada componente do pacote precisa ser adaptado. Conversões, como a avaliação do ponto de vista das brancas, ficam no core.

## 2026-12-23: Peças Cburnett sob a licença BSD de 3 cláusulas

**Contexto.** O tabuleiro usava símbolos Unicode, que variam com a fonte do sistema e podem virar emoji no Windows.
**Decisão.** Usar os 12 SVG do conjunto Cburnett, que o autor oferece sob GFDL, BSD ou GPL, pela BSD de 3 cláusulas.
**Alternativas descartadas.** Símbolos Unicode, pelo motivo acima.
**Consequências.** O aviso da licença precisa acompanhar o código e os pacotes: está em `ui/src/assets/pieces/LICENSE.txt` e em **Configurações → Créditos e licenças**.
