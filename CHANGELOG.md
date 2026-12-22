# Changelog

## Não lançado

- feat(core): P1, leitura de PGN do chess.com (`parse_pgn`): cabeçalhos, lances SAN/UCI, FEN antes/depois e relógio.
- feat(core): P2, cliente UCI (`UciEngine`, trait `Engine`): análise por profundidade ou tempo, pontuação cp/mate, melhor lance e linha principal; erros claros (binário ausente, motor morto, timeout, sem lances legais).
- feat(core): P3, classificação por Expected Points (`classify`): Livro (tabela ECO embutida), Melhor, Excelente, Bom, Imprecisão, Erro e Erro grave; precisão % por lado e série de EP para o gráfico.
- feat(core): P4, persistência local em SQLite (`Store`, migrações, cache de análises e configurações), importação de PGN (`import_pgn`) e sincronização com a PubAPI do chess.com (`ChessComSource`, `HttpSource`, `sync_recent`).
- feat(p5): camada de aplicação `AppService` em `crates/core/src/service.rs`, casca Tauri 2 em `src-tauri/` (8 comandos + evento `analysis-progress` + cancelamento) e UI em React/TypeScript/Vite em `ui/` (lista de partidas com sincronização e importação de PGN, revisão lance a lance com tabuleiro, gráfico/barra de avaliação, seta de melhor lance e configurações).
- ci(release): corrige script `tauri` em `ui/package.json` (`cd .. && tauri`), oculta janela de console do Stockfish no Windows (`CREATE_NO_WINDOW`) e adiciona workflow de Release Windows (`.github/workflows/release.yml`).
- feat(p6): releases plug-and-play para Windows x64 e Omarchy/Arch Linux com Stockfish 19 embutido e resolução automática do motor, comandos `probe_engine` e `import_pgn_file`, seletores nativos na UI (`tauri-plugin-dialog`), configurações de `threads` e `hash_mb` e pacotes Windows (`*-setup.exe` e `chess-review-windows-x64-portable.zip`) e Omarchy/Arch Linux (`.AppImage` e `.pkg.tar.zst`).
- feat(app): o usuário do chess.com deixa de ter valor padrão e passa a ser informado em Configurações. Sem ele, a lista mostra as partidas locais com um convite para configurar, e a sincronização não consulta a rede.
- feat(app): o identificador do app muda para `io.github.chess-review`. O banco local de versões anteriores é copiado para o novo diretório de dados na primeira abertura, e o original é mantido. Se ele estiver inacessível, o app abre com um banco novo e junta os dados antigos numa abertura seguinte, sem substituir os novos.
- chore: fixtures, testes, empacotamento e documentação passam a usar apenas dados fictícios, inclusive uma partida de exemplo inventada (lances e relógios).
