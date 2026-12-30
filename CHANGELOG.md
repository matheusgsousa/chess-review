# Changelog

## 0.7.0

Filtro de período em **Partidas**, opção de **7 dias** no **Dashboard** e sincronização resiliente a cópias velhas do chess.com.

- fix(core): `HttpSource` lê `Age` e `max-age` (com folga de 10 s, inclusive em 404/410) e `sync_with_sleep_hook` reconsulta meses ainda abertos após 2, 4 e 6 s (limite por sincronização), só grava o mês em `sync_months` quando `is_closed(now - idade)` e preenche `SyncReport.stale_secs` se alguma cópia continuar velha.
- feat(ui): aviso na barra de sincronização (manual e automática) com o atraso formatado (`stale_secs`) quando o chess.com ainda está entregando dados velhos.
- feat(ui): filtro **Período** (`7 dias`, `30 dias`, `90 dias` e `Tudo`, iniciando em `7 dias`) em **Partidas**, integrado à contagem e confirmação do lote e ao estado vazio (**Ver todas as datas** e **Limpar filtros**).
- feat(core,ui): opção **7 dias** no seletor de período do **Dashboard** (`DashboardRange::Days7`), mantendo `30 dias` como padrão.

## 0.6.2

Símbolos dos lances centralizados e ajustes visuais.

- fix(ui): o símbolo de cada classe é um desenho próprio, centralizado no círculo. Antes era texto, e a posição mudava com a fonte do sistema.
- fix(ui): em janelas médias, como 1366x768 a 125%, a tabela de Partidas não rola mais para o lado durante um lote, e **Cancelar** continua visível.
- fix(ui): na **Distribuição de lances** do Dashboard, contagens longas descem para a segunda linha em vez de sair da coluna.

## 0.6.1

Correções da 0.6.0: **Reanalisar** não perde mais a análise salva, a análise em lote recomeça limpa e as regras de **Brilhante** e **Grande lance** ficam mais próximas das descritas pelo Chess.com.

- fix(core): a reanálise só troca a análise salva quando termina. Cancelar, falha do motor, outra partida na frente, pausa para atualização e fechar o app mantêm a antiga, e pedir de novo durante a reanálise não a recomeça. A Revisão mostra a falha e o cancelamento.
- fix(core): regras de `Brilhante`: o teto por Elo vale para a alternativa ao lance (o sacrifício que força o mate conta), a peça recuperada na resposta desconta do sacrifício (um peão, não), a peça já perdida não conta e, no final, o lance precisa ser o único bom.
- fix(core): regras de `Grande lance`: o lance precisa mudar o resultado (de perdida para igual, ou de igual para ganha), com faixas por Elo. Recaptura simples e mate em 1 não contam.
- fix(core): repetir o mesmo lance na mesma posição, como num xeque perpétuo, não conta de novo como `Brilhante` nem como `Grande lance`.
- fix(core): `SUMMARY_VERSION = 5`: os números das partidas já analisadas são recalculados ao abrir o app, sem o Stockfish.
- fix(core): um lote depois de outro interrompido começa do zero, e uma análise individual não prende mais a barra do lote.
- fix(core): o ritmo que estima o tempo do lote considera o `MultiPV 2` e é recalculado ao salvar as configurações.
- fix(core): **Reanalisar** aparece também nas análises que só têm a 2ª linha em parte das posições.
- fix(core): um comentário sem fecho no PGN não engole mais as partidas seguintes.
- fix(ui): a barra do lote mostra as posições da partida atual, e o tempo restante conta essa partida.
- fix(ui): contraste dos símbolos de `Brilhante`, `Grande lance` e `Chance perdida`, rótulo **Dashboard** dentro da barra lateral, botões de Partidas visíveis em janela estreita com nomes longos, gráfico de precisão do tamanho do cartão e com pontos acessíveis ao leitor de tela, e carregamento visível ao trocar o período do Dashboard.

## 0.6.0

Pacote completo com 11 classes de lance, análise com 2ª linha (`MultiPV 2`), botão **Reanalisar** e renomeação para **Capivarada**.

- feat(core): 11 classes de lance em `classify` (`Forced` / `Forçado →`, `Book` / `Livro ≡`, `Brilliant` / `Brilhante !!`, `Great` / `Grande lance !`, `Best` / `Melhor ★`, `Excellent` / `Excelente +`, `Good` / `Bom ✓`, `Inaccuracy` / `Imprecisão ?!`, `Miss` / `Chance perdida ×`, `Mistake` / `Erro ?` e `Blunder` / `Capivarada ??`), com precedência de `Forçado`, detecção de sacrifício de peça (`N/B/R/Q`) via SEE para `Brilhante`, comparação com a 2ª linha por Elo para `Grande lance` e oportunidade recém-oferecida pelo oponente para `Chance perdida`.
- feat(engine): `UciEngine` envia `MultiPV 2` por padrão (`EngineOptions.multipv = 2`) e popula `second_score` e `second_uci` em `Analysis`, mantendo compatibilidade retroativa com análises antigas.
- feat(core): migration 4 em `game_summaries` (`user_version = 4`, `SUMMARY_VERSION = 4`) adicionando 8 colunas anuláveis (`white_brilliant`, `white_great`, `white_forced`, `white_miss`, `black_brilliant`, `black_great`, `black_forced`, `black_miss`) e o gatilho `analyses_deleted`, com recálculo em `ensure_summaries` sem chamar o Stockfish.
- feat(core,tauri): `ReviewPayload.has_multipv` e comando `reanalyse_game` para apagar a análise antiga e enfileirar a partida com prioridade na `AnalysisQueue`.
- feat(ui): suporte às 11 classes na Revisão (`ClassBadge`, `MoveTable`, `MoveCard` exibindo `"Melhor era ..."` apenas quando há lance melhor indicado, e `EvalChart` com marcas em `Brilhante`, `Grande lance`, `Erro`, `Chance perdida` e `Capivarada`), glifo `+` em `Excelente`, renomeação de `"Capivara"` para `"Capivarada"` em toda a interface e botão **"Reanalisar"** para partidas antigas sem 2ª linha.
- feat(ui): cartão **Distribuição de lances** no Dashboard exibindo as 11 classes em grade de 2 colunas em telas largas (e 1 coluna em telas estreitas).

## 0.5.0

Tela de Dashboard com métricas por período, evolução da precisão, distribuição de lances e principais aberturas.

- feat(ui): tela de **Dashboard** (`DashboardScreen`) na barra lateral (acima de **Partidas**), com seletor de períodos (`30 dias`, `90 dias` e `Tudo`, iniciando em `30 dias` e preservado na sessão) e convite para configurar o usuário do chess.com quando vazio.
- feat(ui): 4 cartões de KPIs (total de partidas e analisadas, winrate geral com V/E/D, winrate por cor e precisão média, exibindo `—` quando não há jogos decididos), gráfico **Evolução da precisão** (até 50 partidas analisadas em ordem cronológica, acessível por mouse e teclado para abrir a Revisão), **Distribuição de lances** nas 7 classes atuais (sem Brilhante) sobre todas as analisadas do período e tabela **Principais aberturas** (top 10 reconhecidas).
- feat(ui): aviso discreto de histórico incompleto em `Tudo` quando o histórico completo ainda não foi sincronizado para o usuário atual, com atalho para **Partidas**.
- feat(core): agregação `AppService::get_dashboard_stats` e comando Tauri `get_dashboard_stats` com filtro por data civil (`30d`, `90d`, `all`), exclusão de partidas sem o usuário e marcação de `full_sync_user` em `settings` ao concluir `SyncRange::Full`.
- feat(core): migration 3 em `game_summaries` (`SUMMARY_VERSION = 3`) adicionando as 14 contagens de lances por classe e por lado (`white_book`..`white_blunder`, `black_book`..`black_blunder`), recálculo compartilhado em `ensure_summaries` e atualização de `docs/banco-de-dados.md`.

## 0.4.0

Tela de Partidas redesenhada com filtros combinados, sincronização por período e análise em lote.

- feat(ui): tabela de Partidas redesenhada com resultado do ponto de vista do usuário, precisão, abertura, ritmo, data e status (`Analisada`, `Parcial`, `Não analisada`, `Sem lances`, `Não suportada`), paginação em blocos de 100 ("Mostrar mais"), filtros combinados (cor, resultado e status), busca por oponente/abertura/ECO sem acentos, preservação dos filtros/linhas/rolagem ao voltar da Revisão e motivo visível nos filtros desabilitados (`aria-describedby`).
- feat(ui): botão **Analisar pendentes em lote** (sobre as partidas pendentes/parciais que passam nos filtros), confirmação com estimativa de tempo por ritmo medido (`analysis_pace`), barra de progresso `BatchBar` com cancelamento atual/total e resumo de falhas.
- feat(ui): sincronização acima das telas (`SyncProvider`) com barra de progresso por mês, cancelamento, ação separada para **Buscar histórico completo** (com confirmação), avisos de partidas ignoradas ou interrupção e busca automática ao abrir o app ou trocar o usuário configurado (cancelando busca anterior em curso).
- feat(core): fila única de análises (`AnalysisQueue`) com um Stockfish por vez, prioridade para análise individual à frente do lote, pausa e retomada coordenadas com a atualização do app (`stop_all`/`allow_new`) e parada automática após falha ao abrir o motor ou 3 falhas seguidas no lote.
- feat(core): sincronização dos últimos 90 dias (ou histórico completo) consultando `/archives` nos dois modos, pulando meses fechados (48 h após o fim do mês), com gravação por mês em transação `IMMEDIATE`, tratamento de `404`/`410`/`429` (`Retry-After` ou espera exponencial), timeout de 60 s e limite de 64 MB por resposta.
- feat(core): suporte a `[FEN]` inicial no PGN e na Revisão (com rótulo acessível de fim da partida no tabuleiro), preservação de comentários `;` e `[...]` multilinhas e BOM UTF-8, rejeição de variantes e `read_games` para pular partidas ilegíveis sem interromper o mês ou a importação manual.
- feat(core): migration 2 serializada com `BEGIN IMMEDIATE` (`game_summaries` invalidados por gatilhos, `sync_months`, remoção de análises antigas com `[FEN]` fora do padrão), salvamento das posições já analisadas em falha do motor e dicionário em `docs/banco-de-dados.md` conferido por teste.

## 0.3.0

Visual novo e Revisão redesenhada. As partidas já analisadas abrem completas, sem nova análise.

- feat(ui): o app ocupa a janela inteira, com barra lateral (Partidas, Revisão e Configurações). **Revisão** reabre a última partida vista desde que o app foi aberto.
- feat(ui): tabuleiro do maior tamanho que couber, com peças desenhadas, coordenadas, último lance destacado e o símbolo da classe na casa de destino. Do lado, a barra de avaliação acompanha a inversão.
- feat(ui): barras dos jogadores com rating, "você", peças capturadas, vantagem de material e relógio. Nas suas partidas de pretas, o tabuleiro abre invertido.
- feat(ui): painel com abertura, ritmo e data, cartão do lance ("Melhor era Nf3"), tabela em duas colunas e gráfico com marcas em Erro e Capivara.
- feat(ui): botão para copiar o PGN e tecla **F** para inverter o tabuleiro.
- feat(ui): a análise continua ao trocar de tela, com o progresso e o cancelamento à espera na volta. Cancelar mostra um aviso neutro, e não um erro.
- feat(ui): "Erro grave" passa a se chamar **"Capivara"**.
- feat(core): a revisão traz a avaliação do ponto de vista das brancas, o melhor lance em notação de xadrez, a abertura, a cor do usuário e o PGN salvo. O banco não muda.
- chore(ui): peças Cburnett, de Colin M.L. Burnett, sob licença BSD de 3 cláusulas, com o texto em **Configurações → Créditos e licenças**.

## 0.2.1

Versão sem mudanças no uso do app. Serve para provar a atualização pelo botão a partir da `0.2.0`.

## 0.2.0

Quem usa a `0.1.0` precisa instalar esta versão à mão, uma única vez. Veja [Atualização](README.md#atualização).

- feat(updater): o app avisa quando há versão nova, ao abrir e em **Configurações → Atualizações**. No Windows instalado e no AppImage, o botão **Atualizar agora** baixa, confere a assinatura e instala. No portátil e no pacote Arch, o aviso leva à página de Releases.
- feat(updater): se houver uma análise em andamento, o app pergunta antes de interrompê-la e salva as posições já analisadas.
- feat(updater): durante a instalação, o app recusa novas análises. Se a instalação falhar, elas voltam a ser aceitas.
- fix(tauri): cancelar a análise de uma partida para todas as análises abertas dela, inclusive as iniciadas antes de sair da tela e voltar.
- ci(release): a versão vem da tag, que precisa ser igual à do app. Os pacotes que se atualizam são assinados, têm nomes sem espaço, e a Release passa a incluir o `latest.json`.
- ci(release): a publicação confere a chave das assinaturas e o SHA-256 do Stockfish, recusa versão já publicada e não marca como mais recente uma versão menor. O disparo manual compila a tag informada.
- ci: cada PR roda os testes do núcleo, da UI e do script da Release e compila o app em Windows e Linux.
- chore(scripts): `publicar-release-windows.cmd` só gera pacotes locais, sem assinar nem publicar. O parâmetro `-Tag` saiu.
- feat(app): o usuário do chess.com deixa de ter valor padrão e passa a ser informado em Configurações. Sem ele, a lista mostra as partidas locais com um convite para configurar, e a sincronização não consulta a rede.
- feat(app): o identificador do app muda para `io.github.chess-review`. O banco local de versões anteriores é copiado para o novo diretório de dados na primeira abertura, e o original é mantido. Se ele estiver inacessível, o app abre com um banco novo e junta os dados antigos numa abertura seguinte, sem substituir os novos.
- chore: fixtures, testes, empacotamento e documentação passam a usar apenas dados fictícios, inclusive uma partida de exemplo inventada (lances e relógios).

## 0.1.0

- feat(core): P1, leitura de PGN do chess.com (`parse_pgn`): cabeçalhos, lances SAN/UCI, FEN antes/depois e relógio.
- feat(core): P2, cliente UCI (`UciEngine`, trait `Engine`): análise por profundidade ou tempo, pontuação cp/mate, melhor lance e linha principal; erros claros (binário ausente, motor morto, timeout, sem lances legais).
- feat(core): P3, classificação por Expected Points (`classify`): Livro (tabela ECO embutida), Melhor, Excelente, Bom, Imprecisão, Erro e Erro grave; precisão % por lado e série de EP para o gráfico.
- feat(core): P4, persistência local em SQLite (`Store`, migrações, cache de análises e configurações), importação de PGN (`import_pgn`) e sincronização com a PubAPI do chess.com (`ChessComSource`, `HttpSource`, `sync_recent`).
- feat(p5): camada de aplicação `AppService` em `crates/core/src/service.rs`, casca Tauri 2 em `src-tauri/` (8 comandos + evento `analysis-progress` + cancelamento) e UI em React/TypeScript/Vite em `ui/` (lista de partidas com sincronização e importação de PGN, revisão lance a lance com tabuleiro, gráfico/barra de avaliação, seta de melhor lance e configurações).
- ci(release): corrige script `tauri` em `ui/package.json` (`cd .. && tauri`), oculta janela de console do Stockfish no Windows (`CREATE_NO_WINDOW`) e adiciona workflow de Release Windows (`.github/workflows/release.yml`).
- feat(p6): releases plug-and-play para Windows x64 e Omarchy/Arch Linux com Stockfish 19 embutido e resolução automática do motor, comandos `probe_engine` e `import_pgn_file`, seletores nativos na UI (`tauri-plugin-dialog`), configurações de `threads` e `hash_mb` e pacotes Windows (`*-setup.exe` e `chess-review-windows-x64-portable.zip`) e Omarchy/Arch Linux (`.AppImage` e `.pkg.tar.zst`).
