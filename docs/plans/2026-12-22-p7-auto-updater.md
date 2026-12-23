# Plano: P7 — Atualização pelo app (`tauri-plugin-updater`)

- **Spec:** [2026-12-22-p7-auto-updater.md](../specs/2026-12-22-p7-auto-updater.md)
- **Branch:** `feat/auto-updater`, criada da `main` do repositório novo
- **Status:** Concluído em 2026-12-23, com itens [não verificados em uso real](#não-verificado-em-uso-real)

**Cuidados:** nunca rodar `npm` em `ui/` nem tocar em `ui/package-lock.json`. Nunca ler nem imprimir a chave privada. Cada fatia termina com a suíte verde, commit e push.

## Fase 0 — Pré-requisitos

As fatias 1 a 5 dependem só dos itens 1 e 2. A Fase 6 depende de todos.

1. [x] `chore/public-sanitize` concluída: dados pessoais removidos, `identifier` `io.github.chess-review` e banco migrado.
2. [x] Commit inicial único enviado ao repositório novo.
3. [x] **Usuário:** tornar o repositório público, depois de conferir o conteúdo enviado.
4. [x] **Usuário:** recriar o secret `TAURI_SIGNING_PRIVATE_KEY` no repositório novo, sem exibir o valor no terminal. Criar `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` somente se a chave tiver senha (conferido: não tem).
5. [x] Conferir os nomes com `gh secret list`, que não mostra valores.

## Fatia 1 — Núcleo (`crates/core/src/updater.rs`)

Um teste por vez em `crates/core/tests/updater.rs`, Red → Green:

1. [x] `is_newer_version`: maior, igual, menor, `v`, inválida e pré-release.
2. [x] `parse_manifest`: válido, malformado, versão inválida e `platforms` vazio ou ausente.
3. [x] `can_self_update`: todas as linhas da tabela 2.2.
4. [x] `manifest_url()` e `releases_url()`.

Verificar: `cargo test --workspace`.

## Fatia 2 — Versão e configuração

1. [x] **Red:** teste que lê os cinco manifestos e o `tauri.conf.json` e exige a mesma versão e o endpoint igual a `manifest_url()`.
2. [x] **Green:** subir as cinco versões para `0.2.0` e adicionar `createUpdaterArtifacts`, `pubkey` e `endpoints`.
3. [x] Conferir que o `Cargo.lock` da raiz acompanhou a versão do core.

Verificar: `cargo test --workspace`.

## Fatia 3 — Comandos Tauri (`src-tauri/`)

1. [x] Dependências, registro dos plugins `updater`, `process` e `opener`, e as duas permissões novas. Nenhuma permissão `opener:*`.
2. [x] `get_app_info`: converte `bundle_type()` em `PackageKind` e lê `APPIMAGE` do ambiente do Tauri.
3. [x] `check_remote_release`: `ureq` com timeout de 10 s em `spawn_blocking`, mais as funções do core.
4. [x] `open_releases_page`, `is_analysis_running` e `stop_analyses`.

Verificar: `cargo test --workspace` e `cargo fmt --check`. O `src-tauri` **não compila no container**: a compilação é conferida no PR pelo `ci.yml` (Fatia 5) antes do merge, e isso deve constar no relatório do QA.

## Fatia 4 — UI

Copiar `ui/`, sem `node_modules` e `dist`, para `/tmp/chess-review-ui-test` e testar lá. Um teste por vez:

1. [x] `api/tauri.ts`: `checkForAppUpdate` nos dois modos, progresso e `relaunch()` só depois de `install()` resolver.
2. [x] `UpdateBanner`: os dois banners, progresso, erro, "Tentar novamente" e "Abrir Releases".
3. [x] Análise em andamento: aviso antes do download, nova checagem antes de instalar, "Depois" e `stopAnalyses` antes de `install`.
4. [x] `App`: verificação silenciosa ao abrir.
5. [x] `SettingsScreen`: versão atual e os três resultados.
6. [x] Estilos do banner em `styles.css`.

Verificar, na cópia: `npm install && npm test && npm run build`.

## Fatia 5 — Pipeline e script local

1. [x] `scripts/release-assets.sh`, Red → Green com `scripts/tests/release-assets.test.sh`: tag divergente, `.sig` ausente, `.sig` vazio, renomeação e `latest.json` conferido com `jq`.
2. [x] `release.yml`:
   - job `validate` com `release-assets.sh check`, do qual os builds dependem;
   - secrets só no passo `tauri build`, com falha clara se a chave estiver vazia;
   - `.sig` incluídos nos artefatos dos dois builds;
   - `publish-release` com checkout, `release-assets.sh prepare` antes do upload e notas com os nomes corretos;
   - `inputs.tag` sem valor padrão.
3. [x] Script `.ps1`: `--no-sign`, sem publicação e sem `-Tag`. Ajustar o texto do `.cmd`.
4. [x] `.github/workflows/ci.yml` em PR para a `main`, sem secrets e com `permissions: contents: read`: testes do core, da UI e do `release-assets.sh`, mais build do `src-tauri` com `--no-sign` em Windows e Linux. Substitui a compilação manual no Windows antes do merge.
5. [ ] **Usuário, no Windows (opcional antes do merge):** rodar o script local e conferir o critério 11.

Verificar: `bash scripts/tests/release-assets.test.sh`, sintaxe YAML do workflow e `cargo test --workspace`.

O CI do PR passou no commit `6fda303`, inclusive a compilação do `src-tauri` em Windows e Linux. As diferenças entre o plano e o código estão na seção 7 da spec.

Depois das fatias: QA → Docs Agent (README, CHANGELOG) → Ops Agent → Reviewer → merge. A spec só passa a `Implementada` depois da Fase 7.

## Fase 6 — Release `v0.2.0`

1. [x] Criar a tag `v0.2.0` na `main` e acompanhar o Actions. É a primeira prova de que ele roda no repositório novo. Se falhar por limite de uso, parar e avisar o usuário; **não** publicar binários gerados localmente.
2. [x] Conferir os assets (critério 5).
3. [x] Conferir o acesso anônimo (critério 6). O `curl` abaixo não envia token:

   ```bash
   REPO="<dono/repo>"; TAG="v0.2.0"
   curl -fsSL "https://github.com/$REPO/releases/latest/download/latest.json" -o /tmp/latest.json
   jq -e --arg v "${TAG#v}" '.version == $v' /tmp/latest.json
   jq -r '.platforms[].url' /tmp/latest.json | while read -r url; do
     curl -fsSL -o /dev/null -w '%{http_code} %{url_effective}\n' -r 0-0 "$url" || echo "FALHOU: $url"
   done
   ```

   O pedido parcial (`-r 0-0`) pode responder 206 em vez de 200, e os dois valem.
4. [x] **Usuário, no Windows:** copiar o banco, instalar a `0.2.0` por cima da `0.1.0` sem marcar remoção de dados e conferir o critério 7.

## Fase 7 — Prova do botão com a `v0.2.1`

1. Preparar as instalações da `0.2.0` pública:
   - [x] Windows, pelo instalador;
   - [ ] AppImage no Linux, portátil e pacote Arch.
2. [x] Subir as cinco versões para `0.2.1` com entrada no CHANGELOG, pelo fluxo curto de PR, e publicar a tag `v0.2.1`.
3. [x] Repetir a conferência anônima com `TAG="v0.2.1"`.
4. **Usuário:** executar os critérios 8, 9 e 10. O critério 9 consome a atualização do Windows; para repetir o teste, reinstalar a `0.2.0`.
   - [x] Critério 8 no Windows instalado: atualização pelo botão, da `0.2.0` para a `0.2.1`.
   - [ ] Critério 8 no AppImage, no portátil e no pacote Arch.
   - [ ] Critério 9.
   - [ ] Critério 10.
5. Se falhar (não ocorreu no Windows instalado), corrigir em uma versão seguinte. Quem estiver em uma versão com updater quebrado precisará de instalação manual.
6. [x] Spec `Implementada` e plano `Concluído`.

## Não verificado em uso real

Os itens abertos acima ficam sem prova no app. Nenhum relato os cobre:

- aviso com análise em andamento (critério 9);
- AppImage, inclusive em pasta sem escrita (critérios 8 e 10);
- portátil e pacote Arch (critério 8);
- script local do Windows (critério 11, Fatia 5, item 5).
