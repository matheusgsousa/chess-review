<div align="center">
  <img src="src-tauri/icons/128x128.png" alt="Chess Review" width="88" height="88" />
  <h1>Chess Review</h1>
  <p><strong>Revisão lance a lance de partidas de xadrez com Stockfish 19 embutido</strong><br />
  App desktop para Windows e Linux construído com Tauri 2, Rust, SQLite e React.</p>

  <p>
    <a href="https://github.com/matheusgsousa/chess-review/releases/latest">
      <img src="https://img.shields.io/github/v/release/matheusgsousa/chess-review?label=Download&color=81b64c" alt="Última Release" />
    </a>
    <a href="https://github.com/matheusgsousa/chess-review/actions/workflows/ci.yml">
      <img src="https://github.com/matheusgsousa/chess-review/actions/workflows/ci.yml/badge.svg" alt="CI" />
    </a>
    <img src="https://img.shields.io/badge/Plataformas-Windows%20%7C%20Linux-2e2d29" alt="Plataformas: Windows e Linux" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/Licen%C3%A7a-PolyForm%20Noncommercial%201.0.0-6493b9" alt="Licença PolyForm Noncommercial 1.0.0" />
    </a>
  </p>

  <p>
    <a href="#download-e-instalação">Download</a> ·
    <a href="#teste-em-1-minuto">Testar em 1 minuto</a> ·
    <a href="#tour-pelas-telas">Telas</a> ·
    <a href="#como-compilar-e-rodar-os-testes">Compilar e testar</a> ·
    <a href="#licença-e-créditos">Licença</a>
  </p>
</div>

---

![Revisão lance a lance no Chess Review](.github/assets/revisao.png)

## Destaques

- **Plug & Play (Stockfish 19 embutido):** baixe e use sem precisar instalar nem configurar o motor à mão — ou aponte para qualquer executável UCI em **Configurações**.
- **11 classificações de lance com 2ª linha (`MultiPV 2`):** Forçado (`→`), Livro (`≡`), Brilhante (`!!`), Grande lance (`!`), Melhor (`★`), Excelente (`+`), Bom (`✓`), Imprecisão (`?!`), Chance perdida (`×`), Erro (`?`) e Capivarada (`??`), com seta no tabuleiro indicando o melhor lance nos erros e imprecisões.
- **100% local e privado:** banco SQLite na sua máquina, sem login, sem servidor intermediário, sem telemetria e sem chaves de API. Consulta apenas partidas públicas do chess.com (quando você informa seu usuário) ou arquivos `.pgn` locais.
- **Sincronização e fila inteligente:** reconsulta cópias em cache do chess.com, salva análises parciais caso você cancele ou feche o app, permite **Analisar pendentes em lote** com estimativa de tempo e prioriza análises individuais na frente do lote.

---

## Download e Instalação

Os pacotes prontos ficam na página de [**Releases**](https://github.com/matheusgsousa/chess-review/releases/latest), já com o **Stockfish 19** incluído:

| Sistema | Pacote | Como instalar | Atualização pelo app |
|---|---|---|---|
| **Windows x64** | `Chess_Review_X.Y.Z_x64-setup.exe` | Baixe e execute o instalador | Sim |
| **Windows x64 (portátil)** | `chess-review-windows-x64-portable.zip` | Extraia o ZIP e abra `chess-review.exe` | Não (avisa com link) |
| **Linux x86_64** | `Chess_Review_X.Y.Z_amd64.AppImage` | `chmod +x Chess_Review_*.AppImage` e execute | Sim |
| **Arch / Omarchy Linux** | `chess-review-*-x86_64.pkg.tar.zst` | `sudo pacman -U chess-review-*-x86_64.pkg.tar.zst` | Não (avisa com link) |

> **Nota (Windows):** o instalador não possui certificado comercial de assinatura de código; se o SmartScreen exibir aviso, clique em **Mais informações → Executar assim mesmo**.

### Atualização em 1 clique

A partir da `0.2.0`, o aplicativo verifica automaticamente se há versão nova ao abrir (e manualmente em **Configurações → Atualizações → Verificar atualizações**). Nada é instalado sem o seu clique:
- No **instalador Windows** e no **AppImage**, o botão **Atualizar agora** baixa, valida a assinatura Minisign e instala.
- No **portátil** e no **pacote Arch**, o aviso oferece o botão **Abrir Releases**.
- Se houver análise em andamento, o app pergunta antes de interrompê-la e preserva as posições já analisadas.

*(Quem usa a `0.1.0` precisa instalar a versão mais recente manualmente uma única vez, sem marcar remoção de dados ao desinstalar; na primeira abertura, o app migra o banco antigo para `io.github.chess-review` preservando o original.)*

---

## Teste em 1 Minuto

Você pode experimentar o app imediatamente, **mesmo sem conta no chess.com**:

1. Abra o **Chess Review** e vá em **Partidas → Importar PGN → Escolher arquivo .pgn...**.
2. Selecione [`tests/partidas-exemplo.pgn`](tests/partidas-exemplo.pgn) (3 partidas fictícias com abertura, táticas e relógio).
3. Caso as datas estejam fora da janela padrão de 7 dias, selecione **Tudo** no filtro **Período**.
4. Clique em **Analisar** em uma partida (ou em **Analisar pendentes em lote**) e clique em **Revisar ›**.

Para acompanhar suas partidas reais do chess.com, informe seu nome de usuário em **Configurações** (campo opcional, sem valor padrão) e clique em **Salvar configurações**.

---

## Tour pelas Telas

### Dashboard
Indicadores por período (`7 dias`, `30 dias`, `90 dias` e `Tudo`), winrate geral e por cor, precisão média, gráfico interativo **Evolução da precisão** (até 50 partidas analisadas), **Distribuição de lances** nas 11 classes e **Principais aberturas**.

![Dashboard do Chess Review](.github/assets/dashboard.png)

### Partidas
Tabela paginada com filtros combinados (**Período**, **Cor**, **Resultado**, **Status** e busca sem acentos por oponente, abertura ou ECO), sincronização automática/manual dos últimos 90 dias ou histórico completo, importação de PGN e **Análise em lote** com estimativa de tempo.

![Lista de Partidas no Chess Review](.github/assets/partidas.png)

### Configurações
Seleção opcional do executável do Stockfish (ou padrão embutido), profundidade, threads, memória hash, usuário do chess.com, verificador de atualizações e créditos/licenças.

![Configurações do Chess Review](.github/assets/configuracoes.png)

### Atalhos da Revisão

| Tecla | Ação |
|---|---|
| `←` e `→` | Lance anterior e próximo |
| `Home` e `End` | Início e fim da partida |
| `F` | Inverte o tabuleiro |

---

## Como Compilar e Rodar os Testes

### Pré-requisitos

- **Rust** (`rustup` / `cargo` estável)
- **Node.js 22+** e **npm**
- **Para compilar o desktop (`src-tauri`):**
  - **Windows:** WebView2 (já presente no Windows 10/11) e pré-requisitos do Tauri 2.
  - **Linux:** `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libxdo-dev`, `libssl-dev`, `patchelf`.

### Rodar testes automatizados

```bash
# Núcleo Rust (parser PGN, UCI, classificação, SQLite, esquema e higiene do repo)
cargo test --workspace --locked

# Verificações de estilo e lint Rust
cargo fmt --all --check
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --workspace --all-targets --locked -- -D warnings

# Frontend React / TypeScript
cd ui && npm ci
npm test
npm run build

# Scripts de empacotamento da Release (requer jq)
bash scripts/tests/release-assets.test.sh
```

> **Nota (Linux sem WebKitGTK):** o workspace Cargo raiz exclui `src-tauri` para permitir desenvolver e testar todo o núcleo Rust sem dependências de janela gráfica. O CI no GitHub Actions compila o app completo em Windows e Linux em todo PR para a `main`.

### Rodar o app desktop localmente

```bash
cd ui && npm install
npm run tauri dev
```

Para gerar pacotes locais no Windows sem assinatura (`dist-release/`), execute `publicar-release-windows.cmd` na raiz.

### Estrutura do repositório

```text
├── crates/core/         # Núcleo Rust puro (PGN, UCI, classificação, SQLite, sync, fila)
├── src-tauri/           # Casca desktop Tauri 2 (comandos, eventos e updater)
├── ui/                  # Frontend React + TypeScript + Vite
├── tests/               # Partidas PGN de exemplo e contrato público do esquema SQLite
├── scripts/             # Scripts de preparação de pacotes de Release e testes
├── packaging/arch/      # PKGBUILD e atalho .desktop para Arch Linux
└── .github/workflows/   # CI (testes + build em Windows/Linux) e Release assinada
```

Veja [`CONTRIBUTING.md`](CONTRIBUTING.md) para detalhes de arquitetura e regras de contribuição, e [`CHANGELOG.md`](CHANGELOG.md) para o histórico de versões.

---

## Como Publicar uma Versão (Forks e Mantenedores)

1. Configure o secret `TAURI_SIGNING_PRIVATE_KEY` (e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, se a chave tiver senha) nas configurações do repositório no GitHub.
2. Atualize `pubkey` e `endpoints` em [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json) e a URL em [`crates/core/src/updater.rs`](crates/core/src/updater.rs) caso esteja publicando a partir de um fork próprio.
3. Suba a versão nos 5 manifestos (`crates/core/Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `ui/package.json`, `packaging/arch/PKGBUILD`), atualize `Cargo.lock`, `src-tauri/Cargo.lock`, `ui/package-lock.json` e `CHANGELOG.md`, e integre na `main`.
4. Crie e envie a tag `vX.Y.Z` na `main`:
   ```bash
   git switch main && git pull --ff-only
   git tag vX.Y.Z && git push origin vX.Y.Z
   ```
5. O workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) valida a tag, baixa e confere o SHA-256 do Stockfish 19, compila, assina os pacotes e publica a Release com `latest.json`.

---

## Licença e Créditos

- **Chess Review (código-fonte):** licenciado sob a [**PolyForm Noncommercial License 1.0.0**](LICENSE). Você pode copiar, estudar, modificar e redistribuir gratuitamente para fins pessoais, educacionais ou não-comerciais; **venda e uso comercial são proibidos** sem autorização expressa.
- **Stockfish 19:** executável separado incluído nos pacotes de Release e acionado via protocolo UCI (`stdin`/`stdout`), licenciado sob a **GPL-3.0-or-later** ([stockfishchess.org](https://stockfishchess.org)).
- **Peças de xadrez (Cburnett):** criadas por [Colin M.L. Burnett](https://en.wikipedia.org/wiki/User:Cburnett) com ajustes de colaboradores do Wikimedia Commons, sob licença **BSD 3-Clause** ([`ui/src/assets/pieces/LICENSE.txt`](ui/src/assets/pieces/LICENSE.txt)).
