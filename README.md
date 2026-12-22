# chess-review

Revisão de partidas do chess.com com Stockfish (Tauri 2 + Rust + React). Veja [AGENTS.md](AGENTS.md) e [docs/specs/](docs/specs/).

## Instalação plug-and-play (Releases)

Os pacotes prontos para uso ficam publicados na aba **Releases** do repositório no GitHub, já com o **Stockfish 19 embutido** (não é necessário instalar o motor nem rodar comandos para começar a analisar):

- **Windows (x64):** baixe o instalador `*-setup.exe` (instalação padrão) ou o pacote portátil `chess-review-windows-x64-portable.zip` (extraia e abra `chess-review.exe`).
- **Omarchy (Arch Linux x86_64):** baixe o arquivo `.AppImage` (marque como executável e abra) ou instale o pacote nativo com:

```bash
sudo pacman -U chess-review-*.pkg.tar.zst
```

Na primeira abertura, informe seu usuário do chess.com em **Configurações** para sincronizar suas partidas públicas. O campo é opcional: sem ele, o app funciona normalmente com partidas importadas por PGN.

Se quiser usar outro binário ou versão do Stockfish, basta abrir a tela **Configurações** no próprio aplicativo, clicar em **Escolher executável...** (seletor nativo) e testar com **Testar motor** — ou clicar em **Usar padrão embutido** para voltar ao Stockfish 19 incluído.

## Estrutura

- `crates/core/`: núcleo Rust puro (parser PGN, cliente UCI, classificação por Expected Points, persistência SQLite, sincronização com a PubAPI do chess.com e camada de aplicação `AppService`).
- `src-tauri/`: casca fina Tauri 2 (comandos JSON, cancelamento de análise e eventos `analysis-progress`). Excluída do workspace Cargo raiz no Linux por depender de WebView/GTK.
- `ui/`: frontend em React + TypeScript + Vite (em português BR).
- `docs/`: specs, planos e decisões.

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

## Como rodar e compilar o app desktop no Windows

Pré-requisitos no Windows:
- **Rust** (`rustup` / `cargo`) e **Node.js / npm**
- **WebView2** (já presente no Windows 10/11) e pré-requisitos do Tauri 2
- **Stockfish** (opcional em desenvolvimento local: pode ficar no `PATH`, em `src-tauri/resources/` ou ser escolhido na tela de **Configurações**; nos pacotes de Release o Stockfish 19 já vem embutido)

Comandos (a partir de `ui/`), ou **1 clique** executando `publicar-release-windows.cmd` na raiz do repositório (baixa o Stockfish 19 e gera o instalador `*-setup.exe` + portátil `.zip` em `dist-release/`, sem assinatura e só para teste local; as Releases são publicadas apenas pelo GitHub Actions):

```bash
# Instalar dependências do frontend e Tauri CLI
cd ui && npm install

# Rodar em modo desenvolvimento
npm run tauri dev

# Gerar o instalador/executável (.exe)
npm run tauri build
```

Alternativamente, dentro de `src-tauri/` com `cargo tauri` instalado (`cargo install tauri-cli --version "^2"`):

```bash
cargo tauri dev
cargo tauri build
```
