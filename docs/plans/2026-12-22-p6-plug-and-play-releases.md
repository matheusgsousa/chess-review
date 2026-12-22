# Plano: P6 — Releases Plug-and-Play (Windows x64 e Omarchy / Arch Linux)

- **Spec:** [2026-12-22-p6-plug-and-play-releases.md](../specs/2026-12-22-p6-plug-and-play-releases.md)
- **Branch:** `feat/plug-and-play-releases`
- **Status:** Concluído
- **Atenção:** `ui/package-lock.json` está modificado pelo Windows e `ui/node_modules` contém binários Windows. **Nunca** rodar `npm` em `ui/` nem tocar/adicionar `ui/package-lock.json`. Testes da UI no Linux rodam apenas em `/tmp/chess-review-ui-test`.

## Fatia 1 — `crates/core/src/engine.rs`: `probe` e `resolve_engine_path` (TDD)

1. **Red:** adicionar testes em `crates/core/src/engine.rs`:
   - `probe_reads_id_name_and_author`: usa script fake UCI respondendo `id name Stockfish 19`, `id author the Stockfish developers` e `uciok`, verificando `EngineInfo`.
   - `probe_returns_error_when_engine_dies_or_times_out`: verifica `EngineError::Died` e `EngineError::Timeout`.
   - `resolve_engine_path_respects_configured_and_candidate_order`: usa `tempfile` / pasta temporária para validar que `configured` não vazio tem precedência e, quando vazio, retorna o primeiro arquivo existente de `candidates` (ou fallback no `PATH`).
2. **Green:** implementar `EngineInfo`, `UciEngine::probe` (reaproveitando `Command::spawn` + `CREATE_NO_WINDOW` no Windows + leitura até `uciok`, encerrando em `Drop`) e `resolve_engine_path` (incluindo busca no `PATH` para o nome padrão da plataforma quando nenhum candidato explícito existir).
3. **Verify:** `export PATH="$HOME/.cargo/bin:$PATH" && cargo test --workspace`.

## Fatia 2 — `crates/core/src/service.rs`: `threads` e `hash_mb` em `Settings` (TDD)

1. **Red:** adicionar testes em `crates/core/src/service.rs`:
   - `get_settings_returns_defaults_for_threads_and_hash`: verifica `threads == 2` e `hash_mb == 128`.
   - `save_settings_validates_threads_and_hash_bounds`: aceita limites (`1`, `64`, `16`, `4096`) e rejeita fora da faixa (`0`, `65`, `15`, `4097`) com `ServiceError::InvalidSettings`.
2. **Green:** adicionar `threads: u32` e `hash_mb: u32` em `Settings` (com `#[serde(default = ...)]`), leitura/gravação das chaves `"threads"` e `"hash_mb"` no `Store` e validação em `save_settings`.
3. **Verify:** `export PATH="$HOME/.cargo/bin:$PATH" && cargo test --workspace`.

## Fatia 3 — Casca `src-tauri/` e empacotamento Arch/Omarchy

1. **Dependências e permissões:**
   - Adicionar `tauri-plugin-dialog = "2"` em `src-tauri/Cargo.toml`.
   - Adicionar `"dialog:allow-open"` em `src-tauri/capabilities/default.json`.
   - Configurar `bundle.resources` e `bundle.targets` (`nsis`, `appimage`) em `src-tauri/tauri.conf.json`.
   - Criar `src-tauri/resources/README.md` (ou licença GPLv3 `COPYING`) documentando os binários `sf_19` embutidos no release.
2. **Salvaguarda Wayland/Hyprland (`src-tauri/src/main.rs`):**
   - No Linux (`#[cfg(target_os = "linux")]`), verificar `std::env::var_os("APPIMAGE").is_some()` e `std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()` para chamar `std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1")` antes de `chess_review_lib::run()`.
3. **Comandos e resolução do motor (`src-tauri/src/lib.rs`):**
   - Registrar `.plugin(tauri_plugin_dialog::init())`.
   - Implementar helper `engine_candidates(app: &AppHandle) -> Vec<PathBuf>` com a ordem:
     1. `app.path().resolve("resources/stockfish[.exe]", BaseDirectory::Resource)`
     2. `<exe_dir>/resources/stockfish[.exe]` e `<exe_dir>/stockfish[.exe]`
     3. `/usr/lib/chess-review/resources/stockfish` (Linux)
     4. Fallback via `PATH` em `resolve_engine_path`.
   - Atualizar `analyse_game` para resolver o caminho automaticamente e usar `EngineOptions { threads: settings.threads, hash_mb: settings.hash_mb, ..Default::default() }`.
   - Adicionar `EngineStatusDto`, `probe_engine(path: Option<String>) -> Result<EngineStatusDto, String>` e `import_pgn_file(path: String) -> Result<ImportReport, String>` (lendo o arquivo em UTF-8 e delegando para `AppService::import_pgn`).
4. **Pacote Arch/Omarchy (`packaging/arch/`):**
   - Criar `packaging/arch/PKGBUILD` e `packaging/arch/chess-review.desktop` instalando o binário, ícone, `.desktop` e Stockfish em `/usr/lib/chess-review/resources/stockfish` (+ licença GPLv3).

## Fatia 4 — UI React (`ui/`) com testes em cópia isolada (TDD)

1. **Contrato na UI (`ui/package.json` e `ui/src/api/tauri.ts`):**
   - Adicionar `"@tauri-apps/plugin-dialog": "^2"` em `ui/package.json`.
   - Atualizar `Settings` (`threads`, `hash_mb`), adicionar `EngineStatusDto`, `probeEngine`, `importPgnFile`, `pickEngineExecutable` e `pickPgnFile` em `ui/src/api/tauri.ts`.
2. **Red → Green em `ui/src/screens/SettingsScreen.test.tsx` e `SettingsScreen.tsx`:**
   - Testar estado padrão "Stockfish 19 embutido (automático)", clique em "Escolher executável...", clique em "Usar padrão embutido", clique em "Testar motor" exibindo `id name`, e edição/validação de `threads` e `hash_mb`.
3. **Red → Green em `ui/src/screens/GameListScreen.test.tsx` e `GameListScreen.tsx`:**
   - Testar botão "Escolher arquivo .pgn..." chamando `pickPgnFile()` + `importPgnFile(path)` e atualizando a lista de partidas.
4. **Verify (em cópia temporária, nunca em `ui/` diretamente):**
   - Copiar `ui/` (excluindo `node_modules` e `dist`) para `/tmp/chess-review-ui-test` e rodar `npm install && npm test && npm run build`.

## Fatia 5 — Workflow `.github/workflows/release.yml` e Release `v0.1.0`

1. **Atualizar `.github/workflows/release.yml`:**
   - Job `release-windows` (`windows-latest`): baixar Stockfish 19 (`sf_19`) oficial para Windows x64 + licença GPLv3 em `src-tauri/resources/stockfish.exe`, rodar `npm ci && npm run tauri build`, empacotar `chess-review-windows-x64-portable.zip` (com `chess-review.exe` + `resources/stockfish.exe` + licença) e subir NSIS + ZIP portátil.
   - Job `release-linux` (`ubuntu-latest`): instalar dependências Tauri Linux, baixar Stockfish 19 (`sf_19`) oficial para Linux x86_64 + licença GPLv3 em `src-tauri/resources/stockfish`, rodar `npm ci && npm run tauri build -- --bundles appimage`, construir o pacote Arch `chess-review-*-x86_64.pkg.tar.zst` em container `archlinux` com `makepkg`, e subir `.AppImage` + `.pkg.tar.zst` na mesma Release.
2. **Verify:**
   - Validar sintaxe YAML do workflow e do `PKGBUILD`;
   - Após merge na `main`, criar/disparar a release `v0.1.0` e confirmar os 4 artefatos publicados no GitHub.
