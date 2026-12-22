use chess_review_core::book::OpeningBook;
use chess_review_core::chesscom::HttpSource;
use chess_review_core::data_dir::prepare_db;
use chess_review_core::engine::{resolve_engine_path, EngineOptions, UciEngine};
use chess_review_core::service::{AppService, ReviewPayload, Settings};
use chess_review_core::store::{GameRow, ImportReport, Store};
use chess_review_core::updater::{self, PackageKind};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::path::BaseDirectory;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

const CHECK_TIMEOUT: Duration = Duration::from_secs(10);
const STOP_ANALYSES_TIMEOUT: Duration = Duration::from_secs(30);

/// Sinais de cancelamento das análises em andamento, por partida. A mesma
/// partida pode ter mais de uma, se o usuário sair da tela e analisar de novo.
type Cancellations = HashMap<i64, Vec<Arc<AtomicBool>>>;

struct AppState {
    db_path: PathBuf,
    book: OpeningBook,
    cancellations: Arc<Mutex<Cancellations>>,
}

#[derive(Clone, Serialize)]
struct ProgressPayload {
    game_id: i64,
    done: usize,
    total: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineStatusDto {
    pub found: bool,
    pub path: Option<String>,
    pub source: String,
    pub name: Option<String>,
    pub author: Option<String>,
    pub error: Option<String>,
}

fn stockfish_filename() -> &'static str {
    if cfg!(windows) {
        "stockfish.exe"
    } else {
        "stockfish"
    }
}

fn engine_candidates(app: &AppHandle) -> Vec<PathBuf> {
    let exe_name = stockfish_filename();
    let mut candidates = Vec::new();
    if let Ok(res) = app
        .path()
        .resolve(format!("resources/{exe_name}"), BaseDirectory::Resource)
    {
        candidates.push(res);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("resources").join(exe_name));
            candidates.push(dir.join(exe_name));
        }
    }
    #[cfg(target_os = "linux")]
    {
        candidates.push(PathBuf::from("/usr/lib/chess-review/resources/stockfish"));
    }
    candidates
}

fn resolve_with_source(app: &AppHandle, configured: &str) -> (Option<PathBuf>, String) {
    if !configured.trim().is_empty() {
        return (
            resolve_engine_path(configured, &[]),
            "configurado".to_string(),
        );
    }
    let candidates = engine_candidates(app);
    match resolve_engine_path("", &candidates) {
        Some(path) => {
            let source = if candidates.contains(&path) {
                "embutido"
            } else {
                "sistema"
            };
            (Some(path), source.to_string())
        }
        None => (None, "ausente".to_string()),
    }
}

fn current_year_month() -> (u16, u8) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days = secs.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year as u16, m as u8)
}

fn open_store(path: &Path) -> Result<Store, String> {
    Store::open(path).map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
async fn sync_games(state: State<'_, AppState>) -> Result<ImportReport, String> {
    let db_path = state.db_path.clone();
    let today = current_year_month();
    tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&db_path)?;
        let book = OpeningBook::empty();
        let svc = AppService::new(&store, &book);
        let source = HttpSource::new("chess-review-desktop");
        svc.sync_games(&source, today).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("erro interno ao sincronizar: {e}"))?
}

#[tauri::command(rename_all = "snake_case")]
fn import_pgn(state: State<'_, AppState>, text: String) -> Result<ImportReport, String> {
    let store = open_store(&state.db_path)?;
    let svc = AppService::new(&store, &state.book);
    svc.import_pgn(&text).map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
fn import_pgn_file(state: State<'_, AppState>, path: String) -> Result<ImportReport, String> {
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("não foi possível ler o arquivo PGN: {e}"))?;
    let store = open_store(&state.db_path)?;
    let svc = AppService::new(&store, &state.book);
    svc.import_pgn(&text).map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
fn list_games(state: State<'_, AppState>) -> Result<Vec<GameRow>, String> {
    let store = open_store(&state.db_path)?;
    let svc = AppService::new(&store, &state.book);
    svc.list_games().map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
fn get_review(state: State<'_, AppState>, game_id: i64) -> Result<ReviewPayload, String> {
    let store = open_store(&state.db_path)?;
    let svc = AppService::new(&store, &state.book);
    svc.get_review(game_id).map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
async fn analyse_game(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: i64,
) -> Result<ReviewPayload, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut map = state
            .cancellations
            .lock()
            .map_err(|_| "erro interno de estado".to_string())?;
        map.entry(game_id).or_default().push(cancel.clone());
    }

    let finished = cancel.clone();
    let db_path = state.db_path.clone();
    let app_for_task = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&db_path)?;
        let book = OpeningBook::embedded();
        let svc = AppService::new(&store, &book);
        let settings = svc.get_settings().map_err(|e| e.to_string())?;
        let (resolved, _) = resolve_with_source(&app_for_task, &settings.stockfish_path);
        let engine_path = resolved.ok_or_else(|| {
            "Stockfish não encontrado. Acesse Configurações e informe o executável.".to_string()
        })?;
        let mut engine = UciEngine::spawn(
            &engine_path,
            EngineOptions {
                threads: settings.threads,
                hash_mb: settings.hash_mb,
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;
        svc.analyse_game(game_id, &mut engine, cancel, |done, total| {
            let _ = app.emit(
                "analysis-progress",
                ProgressPayload {
                    game_id,
                    done,
                    total,
                },
            );
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("erro interno na análise: {e}"));

    if let Ok(mut map) = state.cancellations.lock() {
        if let Some(flags) = map.get_mut(&game_id) {
            flags.retain(|flag| !Arc::ptr_eq(flag, &finished));
            if flags.is_empty() {
                map.remove(&game_id);
            }
        }
    }

    result?
}

#[tauri::command(rename_all = "snake_case")]
fn cancel_analysis(state: State<'_, AppState>, game_id: i64) -> Result<(), String> {
    let map = state
        .cancellations
        .lock()
        .map_err(|_| "erro interno de estado".to_string())?;
    for flag in map.get(&game_id).into_iter().flatten() {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
fn get_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    let store = open_store(&state.db_path)?;
    let svc = AppService::new(&store, &state.book);
    svc.get_settings().map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    let store = open_store(&state.db_path)?;
    let svc = AppService::new(&store, &state.book);
    svc.save_settings(&settings).map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
async fn probe_engine(
    state: State<'_, AppState>,
    app: AppHandle,
    path: Option<String>,
) -> Result<EngineStatusDto, String> {
    let configured = match path {
        Some(p) => p,
        None => {
            let store = open_store(&state.db_path)?;
            let svc = AppService::new(&store, &state.book);
            svc.get_settings()
                .map_err(|e| e.to_string())?
                .stockfish_path
        }
    };
    let (resolved, source) = resolve_with_source(&app, &configured);
    let Some(engine_path) = resolved else {
        return Ok(EngineStatusDto {
            found: false,
            path: None,
            source,
            name: None,
            author: None,
            error: Some(
                "Stockfish não encontrado. Selecione o executável em Configurações.".to_string(),
            ),
        });
    };
    let path_str = engine_path.display().to_string();
    let probe_res = tauri::async_runtime::spawn_blocking(move || {
        UciEngine::probe(&engine_path, Duration::from_secs(5))
    })
    .await
    .map_err(|e| format!("erro interno ao testar motor: {e}"))?;

    match probe_res {
        Ok(info) => Ok(EngineStatusDto {
            found: true,
            path: Some(path_str),
            source,
            name: Some(info.name),
            author: Some(info.author),
            error: None,
        }),
        Err(e) => Ok(EngineStatusDto {
            found: false,
            path: Some(path_str),
            source,
            name: None,
            author: None,
            error: Some(e.to_string()),
        }),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AppInfoDto {
    pub version: String,
    pub can_self_update: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RemoteUpdateDto {
    pub version: String,
    pub notes: Option<String>,
}

fn package_kind() -> PackageKind {
    match bundle_type() {
        Some(BundleType::Nsis) => PackageKind::Nsis,
        Some(BundleType::AppImage) => PackageKind::AppImage,
        _ => PackageKind::Unknown,
    }
}

#[tauri::command(rename_all = "snake_case")]
fn get_app_info(app: AppHandle) -> AppInfoDto {
    #[cfg(target_os = "linux")]
    let appimage_env = app.env().appimage.is_some();
    #[cfg(not(target_os = "linux"))]
    let appimage_env = false;

    AppInfoDto {
        version: app.package_info().version.to_string(),
        can_self_update: updater::can_self_update(package_kind(), appimage_env),
    }
}

#[tauri::command(rename_all = "snake_case")]
async fn check_remote_release(app: AppHandle) -> Result<Option<RemoteUpdateDto>, String> {
    let current = app.package_info().version.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(CHECK_TIMEOUT))
            .build()
            .into();
        let body = agent
            .get(updater::manifest_url())
            .header("User-Agent", "chess-review-desktop")
            .call()
            .and_then(|mut resp| resp.body_mut().read_to_string())
            .map_err(|e| format!("falha de rede ao consultar as Releases: {e}"))?;
        let manifest = updater::parse_manifest(&body).map_err(|e| e.to_string())?;
        Ok(
            updater::is_newer_version(&current, &manifest.version).then_some(RemoteUpdateDto {
                version: manifest.version,
                notes: manifest.notes,
            }),
        )
    })
    .await
    .map_err(|e| format!("erro interno ao verificar atualizações: {e}"))?
}

#[tauri::command(rename_all = "snake_case")]
fn open_releases_page(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url(updater::releases_url(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
fn is_analysis_running(state: State<'_, AppState>) -> Result<bool, String> {
    let map = state
        .cancellations
        .lock()
        .map_err(|_| "erro interno de estado".to_string())?;
    Ok(!map.is_empty())
}

/// Cancela todas as análises e espera terminarem. O registro de cada uma só sai
/// do mapa depois que as posições prontas foram salvas e o Stockfish fechou.
#[tauri::command(rename_all = "snake_case")]
async fn stop_analyses(state: State<'_, AppState>) -> Result<(), String> {
    let cancellations = state.cancellations.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let deadline = Instant::now() + STOP_ANALYSES_TIMEOUT;
        loop {
            {
                let map = cancellations
                    .lock()
                    .map_err(|_| "erro interno de estado".to_string())?;
                if map.is_empty() {
                    return Ok(());
                }
                for flag in map.values().flatten() {
                    flag.store(true, Ordering::Relaxed);
                }
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "a análise em andamento não parou em {} segundos",
                    STOP_ANALYSES_TIMEOUT.as_secs()
                ));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    })
    .await
    .map_err(|e| format!("erro interno ao parar as análises: {e}"))?
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("diretório de dados da aplicação");
            std::fs::create_dir_all(&data_dir)?;
            let db = prepare_db(&data_dir);
            if let Some(warning) = &db.warning {
                eprintln!("{warning}");
            }
            app.manage(AppState {
                db_path: db.path,
                book: OpeningBook::embedded(),
                cancellations: Arc::default(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sync_games,
            import_pgn,
            import_pgn_file,
            list_games,
            get_review,
            analyse_game,
            cancel_analysis,
            get_settings,
            save_settings,
            probe_engine,
            get_app_info,
            check_remote_release,
            open_releases_page,
            is_analysis_running,
            stop_analyses
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o aplicativo Tauri");
}
