# Spec: P7 — Atualização pelo app (`tauri-plugin-updater`)

- **Data:** 2026-12-22 (revisada em 2026-12-22)
- **Status:** Implementada, com itens [não verificados em uso real](#não-verificado-em-uso-real)
- **Spec pai:** [2026-12-21-chess-review-design.md](2026-12-21-chess-review-design.md)
- **Spec anterior:** [2026-12-22-p6-plug-and-play-releases.md](2026-12-22-p6-plug-and-play-releases.md)
- **Plano:** [../plans/2026-12-22-p7-auto-updater.md](../plans/2026-12-22-p7-auto-updater.md)

## 1. Contexto

- **Objetivo:** o app avisa que há versão nova e a instala com um clique, sem token embutido no cliente. Versão desta entrega: `0.2.0`.
- **Stack:** Rust + Tauri 2, UI React, GitHub Actions e GitHub Releases. O app lê um `latest.json` estático, publicado como asset da Release.

### Estado real e pré-requisitos

Situação ao escrever a spec. A atual está na [seção 7](#7-registro-da-implementação).

- O repositório foi recriado e hoje está **privado e vazio**. Ele será público, com um único commit inicial, depois da limpeza de dados pessoais. Com o repositório privado, o endpoint anônimo responde 404 e o updater não funciona.
- A release `v0.1.0` e o secret `TAURI_SIGNING_PRIVATE_KEY` ficaram no repositório antigo, arquivado e privado. O secret precisa ser **recriado** no novo.
- O Actions falhou no repositório privado por limite de uso da conta. Espera-se que rode no público, mas isso **não foi verificado**.
- `identifier` passa a `io.github.chess-review`, e a migração do banco vem da porção `chore/public-sanitize`. A P7 depende dela e não a refaz.
- A `0.1.0` instalada **não tem updater**. A `0.2.0` exige **uma instalação manual**, e o botão só pode ser provado com uma versão seguinte.

### Restrições

- Os binários públicos são gerados **somente no Actions**, para não embutir caminhos da máquina do usuário. Docs, notas da Release e código desta porção não citam perfil pessoal. A URL do GitHub, com o dono, é a exceção inevitável.
- A chave privada nunca é lida, impressa nem versionada. Ela só entra no passo de build, como secret.
- `ui/package-lock.json` tem mudança local do Windows: não alterar, descartar nem adicionar ao Git. Nunca rodar `npm` em `ui/` no container. Testes e build da UI rodam na cópia `/tmp/chess-review-ui-test`.
- O `src-tauri` não compila no container (falta `webkit2gtk`). Por isso as regras ficam em `crates/core`, e o `src-tauri` é compilado no Actions ou no Windows.

### Fatos do Tauri que sustentam o desenho

Conferidos na documentação e no código do Tauri CLI 2.13.1, versão do lockfile, e do plugin updater (branch `v2`).

| Fato | Consequência |
|---|---|
| No Windows, o app **encerra sozinho** ao iniciar o instalador | `relaunch()` só tem efeito no Linux |
| O bundler grava o tipo de pacote no executável antes de empacotar e **restaura o original** depois | O `.exe` do portátil e o binário do pacote Arch ficam sem tipo, o que os distingue do instalado |
| O NSIS localiza a instalação anterior pela chave de desinstalação, baseada em `productName`, e não em `identifier` | A `0.2.0` deve atualizar a `0.1.0` no lugar |
| O updater substitui o arquivo apontado por `APPIMAGE`: move o atual para um diretório temporário no mesmo sistema de arquivos, grava o novo e restaura o antigo se a gravação falhar | Sem permissão no diretório, a instalação falha e o AppImage atual continua no lugar |
| Com `createUpdaterArtifacts` e `pubkey`, o build **falha** sem `TAURI_SIGNING_PRIVATE_KEY`; `--no-sign` pula a assinatura | O script local usa `--no-sign` |
| A assinatura contém a versão, comparada com a do `latest.json`; o nome do arquivo não é comparado | Renomear o instalador é seguro; divergir a versão não é |

## 2. Requisitos

### 2.1 Versão e URL

- Versão `0.2.0` em `crates/core/Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `ui/package.json` e `packaging/arch/PKGBUILD`.
- URL do repositório em um único lugar por linguagem:
  - Rust: `REPO_URL` em `crates/core/src/updater.rs`;
  - JSON: `endpoints` em `tauri.conf.json`;
  - PKGBUILD: campo `url`;
  - workflow: `$GITHUB_REPOSITORY`;
  - TypeScript: nenhuma ocorrência.
- Um teste do core garante que o endpoint do JSON é igual a `manifest_url()` e que as cinco versões coincidem.

### 2.2 Quem pode se atualizar

| Instalação | Tipo de pacote | `can_self_update` | Ação |
|---|---|---|---|
| Windows, instalador NSIS | `Nsis` | `true` | botão "Atualizar agora" |
| Windows, portátil | nenhum | `false` | link para Releases |
| Linux, AppImage com `APPIMAGE` definida | `AppImage` | `true` | botão "Atualizar agora" |
| Linux, AppImage extraído (sem `APPIMAGE`) | `AppImage` | `false` | link para Releases |
| Linux, pacote Arch, e `tauri dev` | nenhum | `false` | link para Releases |

- A origem do tipo é `tauri::utils::platform::bundle_type()`. A detecção não depende do caminho do executável nem de arquivo marcador.
- Tipo desconhecido resulta em `false`: na dúvida, o app não executa instalador.
- O portátil não se atualiza porque o updater rodaria o instalador NSIS e criaria uma segunda cópia em outro lugar.

### 2.3 Verificação

- **Ao abrir:** uma verificação em segundo plano. Falhas não aparecem na tela.
- **Manual:** botão em Configurações. Falhas aparecem em pt-BR.
- Com `can_self_update = true`, usa `check()` do plugin. Com `false`, usa `check_remote_release`, que baixa o `latest.json` no backend com timeout de 10 s.

### 2.4 Instalação

1. O usuário clica em "Atualizar agora". Nada é instalado sem clique.
2. **Análise em andamento:** se `is_analysis_running()`, o banner pergunta "Há uma análise em andamento. Atualizar agora vai interrompê-la; o que já foi analisado será salvo.", com "Interromper e atualizar" e "Depois". "Depois" não baixa nem interrompe nada.
3. O app baixa com `download()` e mostra o progresso em `%`, ou só "Baixando atualização..." se o tamanho não vier.
4. **Nova checagem antes de instalar:** se uma análise começou durante o download e o usuário ainda não confirmou, o app pergunta de novo. "Depois" mantém o download pronto na sessão.
5. O app chama `stop_analyses()`, que cancela e espera o fim, com limite de 30 s. Isso salva as posições prontas e fecha o Stockfish, cujo executável o instalador precisa substituir. Se o limite estourar, nada é instalado e o banner mostra o erro.
6. O app chama `install()`:
   - **Windows:** antes da chamada, o banner mostra "O aplicativo será fechado para instalar a atualização." O processo encerra dentro de `install()`, e a UI **não** depende de código posterior.
   - **Linux (AppImage):** quando `install()` retorna, o app chama `relaunch()`.
7. Em erro de download, assinatura ou gravação, o banner mostra mensagem em pt-BR, "Tentar novamente" e "Abrir Releases". A versão atual continua em uso.

### 2.5 UI

- **`UpdateBanner`**, no topo do app:
  - `can_self_update = true`: "Atualização disponível: vX.Y.Z", com o botão "Atualizar agora".
  - `can_self_update = false`: "Nova versão vX.Y.Z disponível", com o botão "Abrir Releases".
- **Configurações → Atualizações:** "Versão atual: vX.Y.Z", o botão "Verificar atualizações" e os resultados: atualizado, versão nova ou erro.

### 2.6 Abrir a página de Releases

- O comando Rust `open_releases_page` usa `tauri-plugin-opener` (`open_url`) com a URL fixa do core.
- A UI não passa URL e não usa o pacote JS do opener, portanto **nenhuma permissão `opener:*`** é concedida. Usar `openUrl()` no JavaScript exigiria `opener:allow-open-url` com escopo de URL.

### 2.7 Pipeline (`.github/workflows/release.yml`)

- A versão é **derivada da tag** (`v0.2.0` → `0.2.0`). Nenhum nome ou versão fica fixo no workflow.
- Um job inicial `validate` falha se a tag não for `vX.Y.Z` ou divergir de `tauri.conf.json`. Os builds dependem dele.
- `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` vêm de secrets e existem só no passo `tauri build`. O passo falha com mensagem clara se a chave estiver vazia.
- **Chave sem senha:** o secret de senha não é criado. O GitHub fornece string vazia, que é o valor correto. **Chave com senha:** o secret é obrigatório.
- Os jobs de build enviam os instaladores **e os `.sig`**.
- O `productName` gera nomes com espaço, e o GitHub altera nomes de assets com caracteres especiais. Antes do upload, `scripts/release-assets.sh` renomeia instalador e `.sig`:
  - `Chess Review_X.Y.Z_x64-setup.exe[.sig]` → `Chess_Review_X.Y.Z_x64-setup.exe[.sig]`
  - `Chess Review_X.Y.Z_amd64.AppImage[.sig]` → `Chess_Review_X.Y.Z_amd64.AppImage[.sig]`
- O script gera o `latest.json` e falha se faltar instalador, ou se um `.sig` faltar ou estiver vazio. Nesse caso nada é publicado.
- As notas da Release citam os nomes com `_`.

### 2.8 Script local do Windows

- `scripts/publicar-release-windows.ps1` passa a **só gerar** instalador e portátil em `dist-release/`, para teste. Ele deixa de publicar na Release, e o parâmetro `-Tag` sai.
- O build usa sempre `--no-sign`: não pede a chave, não gera `.sig` e não falha pela ausência dela.
- O texto de `publicar-release-windows.cmd` e o do README acompanham a mudança. Os nomes dos arquivos ficam.

## 3. Não-requisitos

- Atualização forçada ou sem clique.
- Autoatualização do portátil ou do pacote Arch, e elevação para root.
- Updater na `0.1.0` já instalada.
- Migração de `identifier` e de banco (porção `chore/public-sanitize`).
- Certificado de assinatura de código do Windows, macOS, ARM, canal beta e downgrade.

## 4. Critérios de aceite

1. As cinco versões são `0.2.0`, e o endpoint do JSON é igual ao do core (teste automático).
2. Os testes do core cobrem versões, manifesto e todas as linhas da tabela 2.2.
3. `cargo test --workspace` passa. Na cópia da UI, `npm test` e `npm run build` passam.
4. `scripts/release-assets.sh` passa nos testes de tag divergente, `.sig` ausente, `.sig` vazio, renomeação e `latest.json`.
5. O Actions do repositório público conclui a release `v0.2.0` com instalador, AppImage, os dois `.sig`, portátil, pacote Arch e `latest.json`.
6. **Acesso anônimo**, sem token: `latest.json` e as duas URLs dele respondem 200, e `version` é igual à tag.
7. **Instalação manual `0.1.0` → `0.2.0` no Windows:** fica uma única entrada em "Aplicativos instalados", na mesma pasta, e as partidas e análises continuam no app.
8. **Fim a fim real `0.2.0` → `0.2.1`:** com a `0.2.0` pública instalada, publica-se a `v0.2.1` pelo mesmo pipeline, só com a mudança de versão e o CHANGELOG. Sem baixar nada à mão:
   - no Windows instalado, o banner aparece, o clique baixa, o app fecha, o instalador roda e o app abre em `0.2.1` com os dados preservados;
   - no AppImage, o mesmo fluxo termina com o app reaberto em `0.2.1`;
   - no portátil e no pacote Arch, aparece só "Abrir Releases", que abre a página no navegador.
9. Com análise em andamento no Windows, "Depois" não a afeta. "Interromper e atualizar" conclui a atualização, e a análise retoma do ponto salvo.
10. Com o AppImage em diretório sem escrita, a atualização mostra o erro e a versão atual continua abrindo.
11. O script local gera os pacotes no Windows sem a chave e não publica nada.

A P7 só é dada como concluída depois do critério 8. A `v0.2.0` publicada, sozinha, não prova o botão.

## 5. Contrato

### 5.1 `crates/core/src/updater.rs` (puro, sem rede nem Tauri)

```rust
pub const REPO_URL: &str = "https://github.com/matheusgsousa/chess-review";
pub fn releases_url() -> String; // {REPO_URL}/releases
pub fn manifest_url() -> String; // {REPO_URL}/releases/latest/download/latest.json

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageKind { Nsis, AppImage, Unknown }

/// Nsis => true; AppImage => appimage_env; Unknown => false.
pub fn can_self_update(kind: PackageKind, appimage_env: bool) -> bool;

/// X.Y.Z, com `v` opcional. `true` só se `remote` for maior.
/// Entrada inválida ou pré-release => false.
pub fn is_newer_version(current: &str, remote: &str) -> bool;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum UpdaterError {
    #[error("manifesto de atualização inválido: {0}")]
    InvalidManifest(String),
}

pub struct PlatformAsset { pub signature: String, pub url: String }
pub struct ReleaseManifest {
    pub version: String,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    pub platforms: HashMap<String, PlatformAsset>,
}
/// Exige `version` X.Y.Z válida e `platforms` não vazio.
pub fn parse_manifest(json: &str) -> Result<ReleaseManifest, UpdaterError>;
```

### 5.2 Comandos em `src-tauri/src/lib.rs`

```rust
pub struct AppInfoDto { pub version: String, pub can_self_update: bool }
pub struct RemoteUpdateDto { pub version: String, pub notes: Option<String> }

fn get_app_info() -> AppInfoDto;
async fn check_remote_release() -> Result<Option<RemoteUpdateDto>, String>;
fn open_releases_page(app: AppHandle) -> Result<(), String>;
fn is_analysis_running(state: State<'_, AppState>) -> Result<bool, String>;
/// Cancela todas as análises e espera terminarem (limite de 30 s).
async fn stop_analyses(state: State<'_, AppState>) -> Result<(), String>;
```

- `is_analysis_running` e `stop_analyses` usam o mapa `cancellations`, que já existe. A espera não bloqueia a thread principal.
- Plugins registrados: `updater`, `process` e `opener`. Dependências novas: `tauri-plugin-updater`, `tauri-plugin-process` e `tauri-plugin-opener` (`"2"`), e `ureq = "3.6.0"`.
- Os comandos são locais ao app e não expõem rota de rede.

### 5.3 Configuração

`src-tauri/capabilities/default.json`:

```json
"permissions": ["core:default", "dialog:allow-open", "updater:default", "process:allow-restart"]
```

Trecho de `src-tauri/tauri.conf.json`:

```json
{
  "version": "0.2.0",
  "bundle": { "createUpdaterArtifacts": true },
  "plugins": {
    "updater": {
      "pubkey": "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDRBM0FDRTc0OEE4OEI2RUMKUldUc3RvaUtkTTQ2U2dYS3VNUzhwajhrN1B3OXhYQjFFWllVZnBvUDdpTUw5T1VLYThrNjhLeisK",
      "endpoints": ["https://github.com/matheusgsousa/chess-review/releases/latest/download/latest.json"]
    }
  }
}
```

### 5.4 UI (`ui/src/api/tauri.ts`)

```ts
export interface AppInfoDto { version: string; can_self_update: boolean }

export interface AvailableUpdate {
  version: string;
  notes: string | null;
  /** Ausentes quando can_self_update é false. */
  download?: (onProgress: (percent: number | null) => void) => Promise<void>;
  /** Windows: o app encerra durante a chamada. Linux: chama relaunch() ao terminar. */
  install?: () => Promise<void>;
}

export function checkForAppUpdate(): Promise<{ appInfo: AppInfoDto; update: AvailableUpdate | null }>;
export function openReleasesPage(): Promise<void>;
export function isAnalysisRunning(): Promise<boolean>;
export function stopAnalyses(): Promise<void>;
```

Dependências novas em `ui/package.json`: `@tauri-apps/plugin-updater` e `@tauri-apps/plugin-process` (`"^2"`).

### 5.5 `scripts/release-assets.sh`

```text
release-assets.sh check <tag>                     tag vX.Y.Z igual à versão do tauri.conf.json
release-assets.sh prepare <tag> <dir> <dono/repo>  valida, renomeia e grava <dir>/latest.json
```

Saída 0 em sucesso. Em falha, saída diferente de 0 e motivo em stderr.

### 5.6 `latest.json`

```json
{
  "version": "X.Y.Z",
  "notes": "Chess Review vX.Y.Z",
  "pub_date": "<RFC 3339, UTC>",
  "platforms": {
    "windows-x86_64": {
      "signature": "<conteúdo do .sig>",
      "url": "https://github.com/<dono/repo>/releases/download/vX.Y.Z/Chess_Review_X.Y.Z_x64-setup.exe"
    },
    "linux-x86_64": {
      "signature": "<conteúdo do .sig>",
      "url": "https://github.com/<dono/repo>/releases/download/vX.Y.Z/Chess_Review_X.Y.Z_amd64.AppImage"
    }
  }
}
```

## 6. Plano de testes

| Onde | O que verifica |
|---|---|
| `crates/core/tests/updater.rs` | versões (maior, igual, menor, `v`, inválida, pré-release), manifesto válido e inválido, tabela 2.2, endpoint e versões dos manifestos |
| `scripts/tests/release-assets.test.sh` | critério 4, com arquivos falsos em diretório temporário |
| `UpdateBanner.test.tsx` e `App.test.tsx`, com a API simulada | verificação silenciosa; os dois banners; progresso com e sem tamanho; aviso de análise antes e depois do download; `stopAnalyses` antes de `install`; erro com nova tentativa |
| `ui/src/api/tauri.test.ts`, com os plugins simulados | `relaunch()` chamado depois que `install()` resolve; não chamado se `install()` falha ou não retorna (caso do Windows) |
| `SettingsScreen.test.tsx` | versão atual e os três resultados da verificação manual |
| Actions | compilação do `src-tauri` e critério 5 |
| Terminal sem token | critério 6 |
| Manual, no Windows e no Linux | critérios 7 a 11 |

### Riscos a testar no Windows

- **Troca de `identifier` (critério 7):** o código do NSIS indica atualização no lugar, mas isso não foi executado. Antes, copiar o banco. Se o instalador oferecer desinstalar a versão anterior, **não** marcar a remoção de dados.
- **Fabricante exibido:** sem `bundle.publisher`, o Tauri usa a segunda parte do `identifier`, que passa a ser `github`. Isso não muda a pasta de instalação.
- **SmartScreen:** o instalador não tem certificado do Windows e pode gerar aviso na instalação manual.

## 7. Registro da implementação

### Situação em 2026-12-23

- O repositório é público, e o secret `TAURI_SIGNING_PRIVATE_KEY` foi recriado. A chave não tem senha.
- O Actions roda no repositório novo. O CI do PR compila o app, sem assinatura, em Windows e Linux.
- O `release.yml` rodou para as tags `v0.2.0` e `v0.2.1` e publicou as duas Releases com os sete arquivos previstos (critério 5).
- O `latest.json`, as URLs dele e as assinaturas foram conferidos sem login (critério 6).
- No Windows, o usuário instalou a `0.2.0` sobre a `0.1.0` com sucesso (critério 7) e confirmou que a atualização pelo botão, da `0.2.0` para a `0.2.1`, deu certo (critério 8, parte do Windows instalado).

### Não verificado em uso real

A P7 foi encerrada com a prova do botão no Windows instalado. Não há relato de uso real destes itens:

- aviso com análise em andamento, com "Depois" e "Interromper e atualizar" (critério 9);
- atualização pelo AppImage (critério 8), inclusive em pasta sem escrita (critério 10);
- aviso com "Abrir Releases" no portátil e no pacote Arch (critério 8);
- script local do Windows (critério 11).

As regras do aviso, dos dois banners e da tela de erro têm testes automáticos, com a API simulada. Isso não substitui a prova no app.

### Diferenças em relação ao contrato

| Ponto | Contrato | Código | Motivo |
|---|---|---|---|
| Comandos (5.2) | `get_app_info()` e `check_remote_release()` sem parâmetros | os dois recebem `app: AppHandle` | a versão vem de `app.package_info()`, e `APPIMAGE`, de `app.env()`. A UI chama os comandos do mesmo jeito |
| API da UI (5.4) | só `checkForAppUpdate()` devolve os dados do app | há também `getAppInfo()`, e o retorno da verificação tem nome, `UpdateCheck` | Configurações mostra a versão atual sem consultar a rede |
| Cancelamento (5.2) | o mapa `cancellations` "já existe" | `AnalysisRegistry`, em `crates/core/src/analyses.rs`, com uma lista de sinais por partida | a mesma partida pode ter duas análises, se o usuário sair da tela e analisar de novo. Com um sinal só, `stop_analyses` perderia a primeira. No núcleo, a regra tem testes |
| Bloqueio de análises (2.4 e 5.2) | não especificado | depois de `stop_analyses`, `analyse_game` recusa novas análises até `allow_analyses`, comando novo que a UI chama se o app não encerrar e ao abrir a tela (`allowAnalyses()`) | uma análise iniciada entre a parada e o instalador abriria o Stockfish de novo. Liberar ao abrir evita que recarregar a tela no meio da atualização deixe as análises bloqueadas |
| Reinício no AppImage (2.4 e 5.4) | `install()` termina com `relaunch()` | se `relaunch()` falha, `install()` resolve mesmo assim, e o banner pede para fechar e abrir o app | a versão nova já está gravada, e tentar de novo falharia |
| Nova tentativa (2.4) | "Tentar novamente" | reaproveita o pacote baixado uma vez; se a instalação falhar de novo, baixa outro | não repetir um download grande sem necessidade, nem insistir num pacote perdido |
| Aviso de fechamento (2.4) | exibido no Windows | exibido também no AppImage | a UI não distingue o sistema, e nos dois casos o app fecha. No AppImage, ele reabre sozinho |
| Versão encontrada (2.3) | não especificado | o banner passa para a versão da última verificação, menos durante um download ou instalação | anunciar e instalar a mesma versão, sem perder o pacote em andamento |

**Durante um download:** se a verificação manual achar uma versão mais nova, Configurações a cita, mas o banner termina a que começou. Uma nova verificação, depois, atualiza o banner.

### Acréscimos

- `.github/workflows/ci.yml`, previsto no plano e ausente dos requisitos: em PR e push na `main`, sem secrets, roda os testes e compila o app com `--no-sign`.
- `release-assets.sh prepare` falha se o ID da chave de um `.sig` for diferente do ID da `pubkey`, porque o Tauri só emite um aviso nesse caso. O comando novo `is-latest <tag> <mais recente>` diz se a versão deve virar a mais recente.
- `release.yml`: recusa versão já publicada, compila a tag informada no disparo manual, roda uma publicação por vez, confere o SHA-256 do Stockfish e fixa por SHA as actions de terceiros. O limite do job do Linux é de 60 minutos.
- README: cópia da chave de assinatura e contenção de uma versão com defeito.

O encerramento da P7 foge da regra de conclusão da seção 4: o critério 8 foi provado só no Windows instalado, e os itens listados como não verificados seguem abertos.
