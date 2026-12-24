use chess_review_core::analyses::{AnalysisQueue, Ended, QueueEvent, QueueSnapshot};
use chess_review_core::book::OpeningBook;
use chess_review_core::chesscom::{HttpSource, SyncRange, SyncReport};
use chess_review_core::data_dir::prepare_db;
use chess_review_core::engine::{resolve_engine_path, EngineOptions, UciEngine};
use chess_review_core::service::{
    AppService, DashboardRange, DashboardStats, GameRow, ReviewPayload, Settings,
};
use chess_review_core::store::{ImportReport, Store};
use chess_review_core::updater::{self, PackageKind};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::path::BaseDirectory;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

const CHECK_TIMEOUT: Duration = Duration::from_secs(10);
const STOP_ANALYSES_TIMEOUT: Duration = Duration::from_secs(30);

struct AppState {
    db_path: PathBuf,
    book: Arc<OpeningBook>,
    analyses: Arc<AnalysisQueue>,
    sync_lock: Mutex<Option<Arc<AtomicBool>>>,
}

struct SyncGuard<'a> {
    lock: &'a Mutex<Option<Arc<AtomicBool>>>,
}

impl Drop for SyncGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.lock.lock() {
            *guard = None;
        }
    }
}

#[derive(Clone, Serialize)]
struct ProgressPayload {
    game_id: i64,
    done: usize,
    total: usize,
}

#[derive(Clone, Serialize)]
struct QueueEventPayload {
    snapshot: QueueSnapshot,
    ended: Option<Ended>,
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

fn current_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn open_store(path: &Path) -> Result<Store, String> {
    Store::open(path).map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
async fn sync_games(
    app: AppHandle,
    state: State<'_, AppState>,
    range: SyncRange,
) -> Result<SyncReport, String> {
    let cancel = {
        let mut guard = state
            .sync_lock
            .lock()
            .map_err(|_| "erro interno ao sincronizar".to_string())?;
        if guard.is_some() {
            return Err("sincronização já em andamento".to_string());
        }
        let flag = Arc::new(AtomicBool::new(false));
        *guard = Some(flag.clone());
        flag
    };
    let _guard = SyncGuard {
        lock: &state.sync_lock,
    };

    let db_path = state.db_path.clone();
    let now = current_unix_secs();
    tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&db_path)?;
        let book = OpeningBook::empty();
        let svc = AppService::new(&store, &book);
        let source = HttpSource::new("chess-review-desktop");
        svc.sync_games(&source, range, now, &cancel, |progress| {
            let _ = app.emit("sync-progress", progress);
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("erro interno ao sincronizar: {e}"))?
}

#[tauri::command(rename_all = "snake_case")]
fn cancel_sync(state: State<'_, AppState>) {
    if let Ok(guard) = state.sync_lock.lock() {
        if let Some(flag) = guard.as_ref() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
async fn import_pgn(state: State<'_, AppState>, text: String) -> Result<ImportReport, String> {
    let db_path = state.db_path.clone();
    let book = state.book.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&db_path)?;
        let svc = AppService::new(&store, &book);
        svc.import_pgn(&text).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("erro interno ao importar PGN: {e}"))?
}

#[tauri::command(rename_all = "snake_case")]
async fn import_pgn_file(state: State<'_, AppState>, path: String) -> Result<ImportReport, String> {
    let db_path = state.db_path.clone();
    let book = state.book.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("não foi possível ler o arquivo PGN: {e}"))?;
        let store = open_store(&db_path)?;
        let svc = AppService::new(&store, &book);
        svc.import_pgn(&text).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("erro interno ao importar arquivo PGN: {e}"))?
}

#[tauri::command(rename_all = "snake_case")]
async fn list_games(state: State<'_, AppState>) -> Result<Vec<GameRow>, String> {
    let db_path = state.db_path.clone();
    let book = state.book.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&db_path)?;
        let svc = AppService::new(&store, &book);
        svc.list_games().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("erro interno ao listar partidas: {e}"))?
}

#[tauri::command(rename_all = "snake_case")]
async fn get_dashboard_stats(
    state: State<'_, AppState>,
    range: DashboardRange,
) -> Result<DashboardStats, String> {
    let db_path = state.db_path.clone();
    let book = state.book.clone();
    let now = current_unix_secs();
    tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&db_path)?;
        let svc = AppService::new(&store, &book);
        svc.get_dashboard_stats(range, now)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("erro interno ao calcular dashboard: {e}"))?
}

#[tauri::command(rename_all = "snake_case")]
fn get_review(state: State<'_, AppState>, game_id: i64) -> Result<ReviewPayload, String> {
    let store = open_store(&state.db_path)?;
    let svc = AppService::new(&store, &state.book);
    svc.get_review(game_id).map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
fn enqueue_analyses(
    state: State<'_, AppState>,
    game_ids: Vec<i64>,
    urgent: bool,
) -> Result<(), String> {
    state
        .analyses
        .enqueue(&game_ids, urgent)
        .map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
fn reanalyse_game(state: State<'_, AppState>, game_id: i64) -> Result<(), String> {
    state.analyses.reanalyse(game_id).map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
fn cancel_analysis(state: State<'_, AppState>, game_id: i64) {
    state.analyses.cancel(game_id);
}

#[tauri::command(rename_all = "snake_case")]
fn cancel_all_analyses(state: State<'_, AppState>) {
    state.analyses.cancel_all();
}

#[tauri::command(rename_all = "snake_case")]
fn get_analysis_queue(state: State<'_, AppState>) -> QueueSnapshot {
    state.analyses.snapshot()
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
    svc.save_settings(&settings).map_err(|e| e.to_string())?;
    state.analyses.settings_changed();
    Ok(())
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
fn is_analysis_running(state: State<'_, AppState>) -> bool {
    state.analyses.is_running()
}

/// Cancela todas as análises, espera terminarem e recusa novas até
/// `allow_analyses`, para o instalador encontrar o Stockfish fechado.
#[tauri::command(rename_all = "snake_case")]
async fn stop_analyses(state: State<'_, AppState>) -> Result<(), String> {
    let analyses = state.analyses.clone();
    tauri::async_runtime::spawn_blocking(move || analyses.stop_all(STOP_ANALYSES_TIMEOUT))
        .await
        .map_err(|e| format!("erro interno ao parar as análises: {e}"))?
        .map_err(|e| e.to_string())
}

/// Volta a aceitar análises quando a instalação não encerrou o app.
#[tauri::command(rename_all = "snake_case")]
fn allow_analyses(state: State<'_, AppState>) {
    state.analyses.allow_new();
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
            Store::open(&db.path)?;
            let app_for_engine = app.handle().clone();
            let app_for_events = app.handle().clone();
            let analyses = Arc::new(AnalysisQueue::start(
                db.path.clone(),
                Box::new(move |settings| {
                    let (resolved, _) =
                        resolve_with_source(&app_for_engine, &settings.stockfish_path);
                    let engine_path = resolved.ok_or_else(|| {
                        "Stockfish não encontrado. Acesse Configurações e informe o executável."
                            .to_string()
                    })?;
                    let engine = UciEngine::spawn(
                        &engine_path,
                        EngineOptions {
                            threads: settings.threads,
                            hash_mb: settings.hash_mb,
                            ..Default::default()
                        },
                    )
                    .map_err(|e| e.to_string())?;
                    Ok(Box::new(engine))
                }),
                move |event| match event {
                    QueueEvent::Progress {
                        game_id,
                        done,
                        total,
                    } => {
                        let _ = app_for_events.emit(
                            "analysis-progress",
                            ProgressPayload {
                                game_id,
                                done,
                                total,
                            },
                        );
                    }
                    QueueEvent::Changed { snapshot, ended } => {
                        let _ = app_for_events
                            .emit("analysis-queue", QueueEventPayload { snapshot, ended });
                    }
                },
            ));
            app.manage(AppState {
                db_path: db.path,
                book: Arc::new(OpeningBook::embedded()),
                analyses,
                sync_lock: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sync_games,
            cancel_sync,
            import_pgn,
            import_pgn_file,
            list_games,
            get_dashboard_stats,
            get_review,
            enqueue_analyses,
            reanalyse_game,
            cancel_analysis,
            cancel_all_analyses,
            get_analysis_queue,
            get_settings,
            save_settings,
            probe_engine,
            get_app_info,
            check_remote_release,
            open_releases_page,
            is_analysis_running,
            stop_analyses,
            allow_analyses
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o aplicativo Tauri");
}
