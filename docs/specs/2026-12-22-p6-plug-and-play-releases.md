# Spec: P6 — Releases Plug-and-Play (Windows x64 e Omarchy / Arch Linux)

- **Data:** 2026-12-22
- **Status:** Implementada
- **Spec pai:** [2026-12-21-chess-review-design.md](2026-12-21-chess-review-design.md)
- **Spec anterior:** [2026-12-22-p5-tauri-ui.md](2026-12-22-p5-tauri-ui.md)

## 1. Contexto

- **Objetivo:** tornar o **Chess Review** 100% *plug-and-play* para **Windows x64** e **Omarchy (Arch Linux x86_64)**, sem exigir instalação manual do Stockfish nem comandos no terminal. O usuário baixa o instalador/portátil (Windows) ou `.AppImage`/`.pkg.tar.zst` (Omarchy), abre o aplicativo e já pode analisar partidas imediatamente.
- **Estado atual:**
  - A P5 implementou a camada `AppService` (`crates/core/src/service.rs`), a casca `src-tauri/` e a UI React em `ui/`.
  - Atualmente, `analyse_game` falha se `settings.stockfish_path` estiver vazio, `Settings` não expõe `threads` nem `hash_mb` na UI, e o workflow `.github/workflows/release.yml` gera apenas Windows sem Stockfish embutido.
- **Restrições de ambiente e disco compartilhado:**
  - O repositório reside em disco compartilhado Windows/Linux: `ui/package-lock.json` e `ui/node_modules` podem conter estado/binários gerados no Windows.
  - No container Linux, **nunca** se executa `npm` dentro de `ui/` nem se altera/descarta `ui/package-lock.json`; os testes e o build da UI no Linux rodam em uma cópia temporária (`/tmp/chess-review-ui-test`).
  - O `Cargo.toml` raiz mantém `exclude = ["src-tauri"]` para que `cargo test --workspace` continue passando no container Linux sem exigir `webkit2gtk`.

## 2. Requisitos

### 2.1 Stockfish 19 embutido nos pacotes de Release
- Empacotar o binário oficial do **Stockfish 19** (`sf_19`) em `src-tauri/resources/` durante o build de release (`stockfish.exe` no Windows x64; `stockfish` no Linux x86_64), acompanhado do texto da licença **GPLv3** (`COPYING` / `LICENSE.txt`) conforme exigência de distribuição do Stockfish.
- Manter `src-tauri/resources/` leve no repositório (binários oficiais baixados no workflow de release; licença e instruções versionadas).

### 2.2 Resolução automática do motor
Quando `settings.stockfish_path` estiver vazio (ou só com espaços), o backend resolve o executável do motor automaticamente na seguinte ordem de prioridade:
1. **Recurso embutido Tauri:** `BaseDirectory::Resource` → `resources/stockfish.exe` (Windows) ou `resources/stockfish` (Linux);
2. **Pasta do executável:** `<exe_dir>/resources/stockfish.exe` / `<exe_dir>/stockfish.exe` (Windows) ou `<exe_dir>/resources/stockfish` / `<exe_dir>/stockfish` (Linux), cobrindo o pacote portátil;
3. **Caminho padrão do pacote Arch/Omarchy:** `/usr/lib/chess-review/resources/stockfish` (Linux);
4. **`PATH` do sistema / WinGet:** executável `stockfish.exe` (Windows) ou `stockfish` (Linux) encontrado nas entradas de `PATH`.

Quando `settings.stockfish_path` estiver preenchido pelo usuário, esse caminho explícito tem precedência e não é sobrescrito pela busca automática.

### 2.3 Melhorias na tela Configurações
- Exibir o modo atual do motor: por padrão, **"Stockfish 19 embutido (automático)"** quando `stockfish_path` está vazio.
- Botão **"Escolher executável..."**: abre a janela nativa de seleção de arquivo via `tauri-plugin-dialog` e preenche `stockfish_path`.
- Botão **"Usar padrão embutido"**: limpa `stockfish_path` (`""`) para retornar ao modo automático.
- Botão **"Testar motor"**: executa `probe_engine` (handshake UCI) e exibe o `id name` retornado pelo motor (e origem/caminho resolvido) ou mensagem de erro clara em pt-BR.
- Campos configuráveis persistidos:
  - **Profundidade** (`depth`): inteiro >= 1, padrão `18`;
  - **Threads** (`threads`): inteiro `1..=64`, padrão `2`;
  - **Memória Hash (MB)** (`hash_mb`): inteiro `16..=4096`, padrão `128`;
  - **Usuário do chess.com** (`chesscom_user`): texto opcional, padrão vazio.

### 2.4 Melhorias na tela Partidas
- Além da colagem de texto PGN existente, oferecer o botão **"Escolher arquivo .pgn..."** que abre a janela nativa de arquivo via `tauri-plugin-dialog` (filtro `.pgn`) e chama `import_pgn_file(path)`.

### 2.5 Salvaguarda Wayland/Hyprland para AppImage no Omarchy
- Em `src-tauri/src/main.rs` (compilado no Linux), antes de chamar `chess_review_lib::run()`: se a variável de ambiente `APPIMAGE` estiver definida e `WEBKIT_DISABLE_DMABUF_RENDERER` não estiver definida, definir `WEBKIT_DISABLE_DMABUF_RENDERER=1` para evitar tela branca/travamento do WebKitGTK sob Wayland/Hyprland.

### 2.6 Workflow de Release multiplataforma (`.github/workflows/release.yml`)
- Publicar na aba **Releases** do GitHub (disparo por tag `v*` ou `workflow_dispatch`) os **4 artefatos** com Stockfish 19 (`sf_19`) embutido:
  1. **Windows NSIS:** `Chess Review_*_x64-setup.exe`;
  2. **Windows portátil:** `chess-review-windows-x64-portable.zip` (contendo `chess-review.exe`, `resources/stockfish.exe` e licença GPLv3);
  3. **Omarchy / Linux AppImage:** `*.AppImage` (com Stockfish 19 embutido);
  4. **Omarchy / Arch Linux nativo:** `chess-review-*-x86_64.pkg.tar.zst` construído em container `archlinux` com `makepkg` (incluindo binário, `/usr/lib/chess-review/resources/stockfish`, licença GPLv3, arquivo `.desktop` e ícone).

## 3. Não-requisitos

- Atualização automática *in-app* (auto-updater).
- Suporte oficial a macOS ou arquiteturas ARM (`aarch64`/`arm64`).
- Download de outros motores de xadrez pelo aplicativo.
- Edição de código ou dependências dentro de `ui/node_modules`.

## 4. Critérios de aceite

1. **Resolução automática de motor:** com `configured` vazio, `resolve_engine_path` retorna o primeiro candidato existente na ordem de prioridade definida (recurso Tauri → pasta do executável → `/usr/lib/chess-review/resources/stockfish` → `PATH`); com `configured` preenchido, respeita o caminho configurado.
2. **Sonda UCI (`probe`):** `UciEngine::probe` inicia o motor, lê `id name` e `id author` até `uciok`, encerra o processo sem deixar processo zumbi e retorna erro claro em timeout, falha de spawn ou encerramento inesperado.
3. **Configurações de Threads e Hash:** `Settings` persiste e valida `threads` (`1..=64`, padrão `2`) e `hash_mb` (`16..=4096`, padrão `128`), e `analyse_game` repassa esses valores ao `EngineOptions` do `UciEngine`.
4. **UI Configurações e Partidas:**
   - A tela Configurações exibe o estado "Stockfish 19 embutido (automático)", os botões "Escolher executável...", "Usar padrão embutido" e "Testar motor" (mostrando `id name`), além dos campos Profundidade, Threads, Memória Hash (MB) e Usuário do chess.com;
   - A tela Partidas possui o botão "Escolher arquivo .pgn..." integrado ao wrapper Tauri e importa o arquivo via `import_pgn_file`.
5. **AppImage no Omarchy:** `src-tauri/src/main.rs` define `WEBKIT_DISABLE_DMABUF_RENDERER=1` no Linux quando `APPIMAGE` está presente e a variável ainda não foi definida.
6. **Release v0.1.0:** o workflow `.github/workflows/release.yml` e o `PKGBUILD` têm sintaxe válida, executam sem erros no GitHub Actions e publicam os 4 artefatos esperados na aba Releases.
7. **Suítes verdes:** `cargo test --workspace` passa no container Linux, e a suíte da UI (`vitest run` + `tsc -b && vite build`) passa na cópia temporária `/tmp/chess-review-ui-test` sem tocar `ui/package-lock.json`.

## 5. Contrato

### 5.1 `crates/core/src/engine.rs`

```rust
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EngineInfo {
    pub name: String,
    pub author: String,
}

impl UciEngine {
    /// Executa handshake UCI (`uci` -> `uciok`) e retorna metadados do motor,
    /// encerrando o processo em seguida.
    pub fn probe(path: &Path, timeout: Duration) -> Result<EngineInfo, EngineError>;
}

/// Resolve o caminho do executável do motor.
/// Se `configured` não estiver vazio (após `trim()`), retorna esse caminho.
/// Caso contrário, retorna o primeiro caminho existente em `candidates` (ou no `PATH`).
pub fn resolve_engine_path(configured: &str, candidates: &[PathBuf]) -> Option<PathBuf>;
```

### 5.2 `crates/core/src/service.rs`

```rust
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    pub stockfish_path: String,
    pub depth: u32,           // padrão: 18 (>= 1)
    #[serde(default = "default_threads")]
    pub threads: u32,         // padrão: 2 (1..=64)
    #[serde(default = "default_hash_mb")]
    pub hash_mb: u32,         // padrão: 128 (16..=4096)
    pub chesscom_user: String, // padrão: "" (sem perfil)
}
```

Regras de validação em `AppService::save_settings`:
- `depth >= 1`
- `(1..=64).contains(&settings.threads)`
- `(16..=4096).contains(&settings.hash_mb)`
- `settings.chesscom_user` pode ficar vazio (a sincronização então retorna `ServiceError::MissingUser`).

Qualquer violação retorna `Err(ServiceError::InvalidSettings(...))` com mensagem clara em pt-BR. `get_settings` lê as chaves `"threads"` e `"hash_mb"` do `Store`, aplicando os padrões `2` e `128` quando ausentes ou inválidas.

### 5.3 `src-tauri/` (`lib.rs`, `main.rs`, `Cargo.toml`, `capabilities/default.json`, `tauri.conf.json`)

- **Dependência e permissão:**
  - `src-tauri/Cargo.toml`: adicionar `tauri-plugin-dialog = "2"` e registrar `.plugin(tauri_plugin_dialog::init())` no `tauri::Builder`.
  - `src-tauri/capabilities/default.json`: adicionar `"dialog:allow-open"` em `permissions`.
- **DTO e comandos Tauri:**

```rust
#[derive(Debug, Clone, Serialize)]
pub struct EngineStatusDto {
    pub found: bool,
    pub path: Option<String>,
    pub source: String,       // ex.: "configurado", "embutido", "sistema", "ausente"
    pub name: Option<String>, // id name do UCI
    pub author: Option<String>,
    pub error: Option<String>,
}

#[tauri::command(rename_all = "snake_case")]
async fn probe_engine(
    state: State<'_, AppState>,
    app: AppHandle,
    path: Option<String>,
) -> Result<EngineStatusDto, String>;

#[tauri::command(rename_all = "snake_case")]
fn import_pgn_file(state: State<'_, AppState>, path: String) -> Result<ImportReport, String>;
```

- `analyse_game`: resolve o caminho via `resolve_engine_path(&settings.stockfish_path, &candidates)` e instancia `UciEngine::spawn` com `EngineOptions { threads: settings.threads, hash_mb: settings.hash_mb, ..Default::default() }`.
- `src-tauri/src/main.rs`: salvaguarda Linux para `APPIMAGE` → `WEBKIT_DISABLE_DMABUF_RENDERER=1` quando não definida.
- `src-tauri/tauri.conf.json`: configurar `bundle.resources` para empacotar `resources/` e `bundle.targets` para incluir instalador NSIS (Windows) e AppImage (Linux).

### 5.4 `ui/package.json` e `ui/src/api/tauri.ts`

- `ui/package.json`: adicionar `"@tauri-apps/plugin-dialog": "^2"` em `dependencies` (editado diretamente, sem rodar `npm` dentro de `ui/`).
- `ui/src/api/tauri.ts`:
  - Atualizar `Settings` com `threads: number` e `hash_mb: number`;
  - Adicionar `EngineStatusDto`, `probeEngine(path?: string | null): Promise<EngineStatusDto>`, `importPgnFile(path: string): Promise<ImportReport>`, `pickEngineExecutable(): Promise<string | null>` e `pickPgnFile(): Promise<string | null>` usando `open` de `@tauri-apps/plugin-dialog`.

## 6. Plano de testes

- **Fatia 1 — `crates/core/src/engine.rs` (TDD Red → Green):**
  - Testes unitários de `UciEngine::probe` com motor fake (script respondendo `id name`, `id author`, `uciok`), motor que falha/morre e timeout;
  - Testes unitários de `resolve_engine_path` com diretório temporário validando prioridade de candidatos e precedência de `configured`.
- **Fatia 2 — `crates/core/src/service.rs` (TDD Red → Green):**
  - Testes unitários de `get_settings` (padrões `threads = 2`, `hash_mb = 128`) e `save_settings` (persistência e rejeição de `threads = 0`, `threads = 65`, `hash_mb = 15`, `hash_mb = 4097`).
- **Fatia 3 — `src-tauri/` + recursos e empacotamento Arch/Omarchy:**
  - Compilação/checagem onde aplicável no ambiente; revisão de `capabilities/default.json`, `tauri.conf.json`, `main.rs`, `lib.rs` e `packaging/arch/PKGBUILD` (+ `.desktop`).
- **Fatia 4 — `ui/` (TDD Red → Green em cópia isolada `/tmp/chess-review-ui-test`):**
  - Copiar `ui/` (sem `node_modules`) para `/tmp/chess-review-ui-test`, rodar `npm install && npm test && npm run build` lá;
  - Testes em `SettingsScreen.test.tsx` (modo automático, botões "Escolher executável...", "Usar padrão embutido", "Testar motor" com `id name`, campos `threads` e `hash_mb`) e `GameListScreen.test.tsx` (botão "Escolher arquivo .pgn..." chamando `pickPgnFile` + `importPgnFile`).
- **Fatia 5 — Workflow `.github/workflows/release.yml` e Release `v0.1.0`:**
  - Validar sintaxe YAML do workflow e do `PKGBUILD`;
  - Após merge na `main`, disparar/taguear `v0.1.0` no GitHub Actions e verificar a publicação dos 4 artefatos na aba Releases.
