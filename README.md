# chess-review

Revisão de partidas do chess.com com Stockfish (Tauri 2 + Rust + React). Veja [AGENTS.md](AGENTS.md) e [docs/specs/](docs/specs/).

## O que o app faz

- **Dashboard:** resume o desempenho do usuário nos períodos `7 dias`, `30 dias`, `90 dias` e `Tudo` (iniciando em `30 dias`), com 4 KPIs (total de partidas e analisadas, winrate geral, winrate por cor e precisão média), evolução da precisão nas últimas 50 partidas analisadas, distribuição de lances nas 11 classes (em grade de 2 colunas em telas largas), top 10 aberturas reconhecidas e aviso de histórico incompleto em `Tudo` quando a sincronização completa ainda não foi concluída.
- **Partidas:** lista as partidas salvas com resultado do ponto de vista do usuário, jogadores, precisão, abertura, ritmo, data e status (`Analisada`, `Parcial`, `Não analisada`, `Sem lances` ou `Não suportada`), com filtros combinados (período `7 dias`, `30 dias`, `90 dias` e `Tudo`, iniciando em `7 dias`, além de cor, resultado e status), busca por oponente, abertura ou ECO e paginação em blocos de 100 ("Mostrar mais"). Sincroniza os últimos 90 dias no chess.com (ou o histórico completo, sob confirmação), com progresso, cancelamento, retomada sem rebuscar meses fechados e reconsulta automática com aviso caso o chess.com entregue cópia velha, além de importar PGN colado ou de um arquivo. O botão **Analisar pendentes em lote** enfileira as partidas não analisadas ou parciais que passam nos filtros atuais, exibe uma confirmação informando o período e a estimativa de tempo pelo ritmo medido e processa tudo em fila única (`AnalysisQueue`, com um Stockfish por vez), permitindo cancelar a partida atual ou o lote inteiro e priorizando análises individuais à frente do lote.
- **Revisão:** mostra a partida lance a lance, com avaliação, precisão de cada lado, abertura, relógios e material capturado. O Stockfish analisa a partida com 2ª linha (`MultiPV 2`) quando você clica em **Analisar partida**, e o resultado fica salvo. Partidas antigas analisadas sem 2ª linha oferecem o botão **Reanalisar**. Dá para trocar de tela durante a análise.
- **Configurações:** motor, profundidade, threads, memória, usuário do chess.com, atualizações e licenças.

Cada lance recebe uma classe: Forçado (`→`), Livro (`≡`), Brilhante (`!!`), Grande lance (`!`), Melhor (`★`), Excelente (`+`), Bom (`✓`), Imprecisão (`?!`), Chance perdida (`×`), Erro (`?`) ou Capivarada (`??`, o erro grave). Nas quatro que indicam erro ou imprecisão (Imprecisão, Chance perdida, Erro e Capivarada), uma seta no tabuleiro mostra o melhor lance.

Atalhos da Revisão:

| Tecla | Ação |
|---|---|
| ← e → | lance anterior e próximo |
| Home e End | início e fim da partida |
| F | inverte o tabuleiro |

## Instalação

Os pacotes ficam na página de [Releases](https://github.com/matheusgsousa/chess-review/releases), com o **Stockfish 19 embutido**: não é preciso instalar o motor.

| Sistema | Arquivo | Como instalar | Atualiza pelo app |
|---|---|---|---|
| Windows x64 | `Chess_Review_X.Y.Z_x64-setup.exe` | execute o instalador | sim |
| Windows x64, portátil | `chess-review-windows-x64-portable.zip` | extraia e abra `chess-review.exe` | não, só mostra o link |
| Linux x86_64 | `Chess_Review_X.Y.Z_amd64.AppImage` | marque como executável e abra | sim |
| Omarchy / Arch Linux x86_64 | `chess-review-*-x86_64.pkg.tar.zst` | `sudo pacman -U chess-review-*-x86_64.pkg.tar.zst` | não, só mostra o link |

O instalador não tem certificado de assinatura de código do Windows, então o SmartScreen pode mostrar um aviso.

Na primeira abertura, informe seu usuário do chess.com em **Configurações** para sincronizar suas partidas públicas. O campo é opcional: sem ele, o app funciona com partidas importadas por PGN.

Para usar outro Stockfish, abra **Configurações**, clique em **Escolher executável...** e confira com **Testar motor**. **Usar padrão embutido** volta ao Stockfish 19 incluído.

## Atualização

A partir da `0.2.0`, o app procura uma versão nova ao abrir. Também dá para procurar em **Configurações → Atualizações → Verificar atualizações**. Nada é instalado sem o seu clique.

- **Instalador do Windows e AppImage:** o aviso no topo traz o botão **Atualizar agora**, que baixa o pacote, confere a assinatura e instala. No Windows, o app fecha para o instalador rodar. No AppImage, o app reinicia sozinho, e o arquivo precisa estar numa pasta em que você possa gravar.
- **Portátil e pacote Arch:** o aviso traz o botão **Abrir Releases**. Baixe o pacote novo e substitua o anterior.
- **Análise em andamento:** o app pergunta antes de interrompê-la. As posições já analisadas são salvas, e a análise continua delas quando você a iniciar de novo.

### A partir da 0.1.0

A `0.1.0` não tem o botão de atualização. É preciso instalar à mão, uma única vez, a versão mais recente:

1. Feche o app.
2. Faça uma cópia do banco. No Windows, copie a pasta `com.<nome>.chessreview`, que fica em `%APPDATA%`. No Linux, ela fica em `~/.local/share`. O banco é o arquivo `chess-review.db`; copie a pasta inteira, porque pode haver arquivos auxiliares ao lado dele.
3. Baixe a versão mais recente em Releases e instale por cima. Se o instalador oferecer desinstalar a versão anterior, **não** marque a remoção dos dados do app.
4. Abra o app e confira suas partidas. Na primeira abertura, o app copia o banco antigo para a pasta nova, `io.github.chess-review`, e mantém o original.

## Estrutura

- `crates/core/`: núcleo Rust puro (parser PGN, cliente UCI, classificação por Expected Points, persistência SQLite, sincronização com a PubAPI do chess.com e camada de aplicação `AppService`).
- `src-tauri/`: casca fina Tauri 2 (comandos JSON, cancelamento de análise, eventos `analysis-progress` e atualização do app). Excluída do workspace Cargo raiz no Linux por depender de WebView/GTK.
- `ui/`: frontend em React + TypeScript + Vite (em português BR).
- `scripts/`: preparação dos arquivos da Release (`release-assets.sh`, com testes em `scripts/tests/`) e geração local dos pacotes do Windows.
- `packaging/arch/`: `PKGBUILD` e atalho do pacote Arch.
- `.github/workflows/`: `ci.yml` (testes e build sem assinatura em cada PR) e `release.yml` (publicação).
- `docs/`: specs, planos, decisões e [dicionário do banco de dados](docs/banco-de-dados.md).

## Como testar no Linux (núcleo Rust e UI)

O container Linux não possui `webkit2gtk`, portanto os testes do núcleo Rust e do frontend React rodam diretamente no Linux:

```bash
# Núcleo Rust (crates/core)
cargo test --workspace

# Frontend React (ui/)
cd ui && npm install
npm test
npm run build
```

O script que prepara a Release também tem testes, que precisam do `jq`. Rode na raiz do repositório:

```bash
bash scripts/tests/release-assets.test.sh
```

O `src-tauri` é compilado pelo CI, em Windows e Linux, em cada PR para a `main`.

## Como rodar e compilar o app desktop no Windows

Pré-requisitos no Windows:
- **Rust** (`rustup` / `cargo`) e **Node.js / npm**
- **WebView2** (já presente no Windows 10/11) e pré-requisitos do Tauri 2
- **Stockfish** (opcional em desenvolvimento local: pode ficar no `PATH`, em `src-tauri/resources/` ou ser escolhido na tela de **Configurações**; nos pacotes de Release o Stockfish 19 já vem embutido)

Comandos, a partir da raiz do repositório:

```bash
# Instalar dependências do frontend e Tauri CLI
cd ui && npm install

# Rodar em modo desenvolvimento
npm run tauri dev

# Gerar o instalador e o executável, sem assinatura
npm run tauri build -- --no-sign
```

Alternativamente, dentro de `src-tauri/` com `cargo tauri` instalado (`cargo install tauri-cli --version "^2"`):

```bash
cargo tauri dev
cargo tauri build --no-sign
```

Sem `--no-sign`, o build falha se a chave de assinatura (`TAURI_SIGNING_PRIVATE_KEY`) não estiver definida.

### Pacotes para teste local

`publicar-release-windows.cmd`, na raiz, baixa o Stockfish 19 e gera o instalador e o portátil em `dist-release/`. Apesar do nome, ele **não assina nem publica** nada: as Releases saem só do GitHub Actions.

## Como publicar uma versão

1. Num PR, suba a versão nos cinco arquivos e registre a mudança no `CHANGELOG.md`: `crates/core/Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `ui/package.json` e `packaging/arch/PKGBUILD`. Um teste do núcleo falha se as versões divergirem. Rode `cargo test --workspace` e inclua o `Cargo.lock` atualizado no commit, porque o CI usa `--locked`.
2. Depois do merge, crie a tag na `main` e envie:

   ```bash
   git switch main && git pull --ff-only
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

3. O workflow `release.yml` confere se a tag é igual à versão do app, gera e assina os pacotes e publica a Release com o `latest.json`, que o app consulta para saber se há versão nova. Nada é publicado se faltar um pacote ou uma assinatura, se a chave da assinatura não for a que o app aceita ou se o Stockfish baixado não tiver o SHA-256 esperado.

O workflow recusa uma versão já publicada: para corrigir, publique uma versão maior. Uma versão menor que a mais recente é publicada sem virar a mais recente. Para repetir uma execução que falhou antes de publicar, use **Re-run** ou o disparo manual, informando a tag já enviada. O disparo manual compila a tag, não a branch.

A assinatura usa o secret `TAURI_SIGNING_PRIVATE_KEY` do repositório. `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` só é necessário se a chave tiver senha.

### Cópia da chave de assinatura

O GitHub não mostra o valor de um secret depois de gravado. Se a chave privada se perder, os apps instalados não aceitam mais nenhuma atualização, e cada pessoa precisa instalar à mão uma versão com a chave nova. Guarde uma cópia cifrada fora da máquina, por exemplo num gerenciador de senhas, e nunca no repositório.

### Se uma versão sair com defeito

O app não volta para uma versão menor. A contenção impede novas atualizações, mas não corrige quem já atualizou:

1. Marque a versão boa anterior como a mais recente. O app passa a consultar o `latest.json` dela:

   ```bash
   gh release edit vX.Y.Z --latest   # a versão boa
   ```

   Se a anterior não tem `latest.json` (caso da `0.1.0`), volte a versão ruim para rascunho com `gh release edit vX.Y.Z --draft`. A verificação de atualização falha até sair a próxima versão.
2. Corrija e publique uma versão **maior** que a ruim. Ela vira a mais recente e chega também a quem já tinha atualizado.
3. Se o defeito estiver na própria atualização, avise nas notas da Release que é preciso instalar à mão.

## Créditos

As peças do tabuleiro são o conjunto **Cburnett**, de [Colin M.L. Burnett](https://en.wikipedia.org/wiki/User:Cburnett), com ajustes de colaboradores do [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Chess_klt45.svg), sob a licença BSD de 3 cláusulas. Os arquivos e o texto da licença estão em [`ui/src/assets/pieces/`](ui/src/assets/pieces/LICENSE.txt), e o app mostra a licença em **Configurações → Créditos e licenças**.
