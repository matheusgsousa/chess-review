//! Fila de análises: um motor por vez, para o lote e para os pedidos individuais.

use crate::book::OpeningBook;
use crate::engine::Engine;
use crate::service::{AppService, ServiceError, Settings};
use crate::store::Store;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AnalysisError {
    #[error("há uma atualização do aplicativo em andamento")]
    UpdateInProgress,
    #[error("a atualização foi interrompida")]
    UpdateInterrupted,
    #[error("a análise em andamento não parou em {} segundos", .0.as_secs())]
    StillRunning(Duration),
}

#[derive(Default)]
struct State {
    blocked: bool,
    /// A mesma partida pode ter mais de uma análise, se o usuário sair da tela
    /// e analisar de novo.
    running: HashMap<i64, Vec<Arc<AtomicBool>>>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    /// Avisa que uma análise terminou ou que o bloqueio foi desfeito.
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Clone, Default)]
pub struct AnalysisRegistry(Arc<Shared>);

impl AnalysisRegistry {
    /// Registra uma análise, que conta como em andamento até o valor ser solto.
    pub fn begin(&self, game_id: i64) -> Result<RunningAnalysis, AnalysisError> {
        let mut state = self.0.lock();
        if state.blocked {
            return Err(AnalysisError::UpdateInProgress);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        state
            .running
            .entry(game_id)
            .or_default()
            .push(cancel.clone());
        Ok(RunningAnalysis {
            shared: self.0.clone(),
            game_id,
            cancel,
        })
    }

    pub fn cancel(&self, game_id: i64) {
        for flag in self.0.lock().running.get(&game_id).into_iter().flatten() {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn is_running(&self) -> bool {
        !self.0.lock().running.is_empty()
    }

    /// Cancela todas as análises e espera terminarem. Em sucesso, novas análises
    /// ficam recusadas até `allow_new`. Em erro, nada fica bloqueado: o tempo
    /// acabou, ou `allow_new` foi chamado durante a espera.
    pub fn stop_all(&self, timeout: Duration) -> Result<(), AnalysisError> {
        let mut state = self.0.lock();
        state.blocked = true;
        for flag in state.running.values().flatten() {
            flag.store(true, Ordering::Relaxed);
        }
        let (mut state, _) = self
            .0
            .changed
            .wait_timeout_while(state, timeout, |s| s.blocked && !s.running.is_empty())
            .unwrap_or_else(|e| e.into_inner());
        if !state.blocked {
            return Err(AnalysisError::UpdateInterrupted);
        }
        if state.running.is_empty() {
            return Ok(());
        }
        state.blocked = false;
        Err(AnalysisError::StillRunning(timeout))
    }

    pub fn allow_new(&self) {
        self.0.lock().blocked = false;
        self.0.changed.notify_all();
    }
}

/// Uma análise em andamento. Ao ser solta, sai do registro.
pub struct RunningAnalysis {
    shared: Arc<Shared>,
    game_id: i64,
    cancel: Arc<AtomicBool>,
}

impl RunningAnalysis {
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
}

impl Drop for RunningAnalysis {
    fn drop(&mut self) {
        let mut state = self.shared.lock();
        if let Some(flags) = state.running.get_mut(&self.game_id) {
            flags.retain(|flag| !Arc::ptr_eq(flag, &self.cancel));
            if flags.is_empty() {
                state.running.remove(&self.game_id);
            }
        }
        self.shared.changed.notify_all();
    }
}

/// Abre o motor de uma partida. A mensagem de erro vai para a tela.
pub type EngineFactory = Box<dyn Fn(&Settings) -> Result<Box<dyn Engine>, String> + Send>;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Running {
    pub game_id: i64,
    pub done: usize,
    /// 0 até a primeira posição ficar pronta.
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct QueueSnapshot {
    /// Cresce a cada mudança.
    pub revision: u64,
    pub running: Option<Running>,
    /// Na ordem de execução.
    pub queued: Vec<i64>,
    /// O lote atual ou, até começar outro, o último que terminou.
    pub batch: Option<Batch>,
    pub ms_per_position: Option<u32>,
    pub stopped: Option<String>,
}

/// Uma partida cancelada sai de `total`. O lote terminou quando `done` mais as
/// falhas chegam a `total`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Batch {
    pub total: usize,
    pub done: usize,
    pub failed: Vec<Failure>,
}

impl Batch {
    fn is_over(&self) -> bool {
        self.done + self.failed.len() >= self.total
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Failure {
    pub game_id: i64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    Finished,
    Cancelled,
    Failed { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Ended {
    pub game_id: i64,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueEvent {
    Progress {
        game_id: i64,
        done: usize,
        total: usize,
    },
    Changed {
        snapshot: QueueSnapshot,
        /// Partida que acabou de sair da fila.
        ended: Option<Ended>,
    },
}

struct Item {
    game_id: i64,
    /// Conta no lote. Deixa de contar ao ser cancelada.
    in_batch: bool,
    urgent: bool,
}

struct Current {
    item: Item,
    done: usize,
    total: usize,
    stop_flag: Arc<AtomicBool>,
    cancelled: bool,
}

struct QueueState {
    revision: u64,
    closed: bool,
    paused: bool,
    current: Option<Current>,
    queued: VecDeque<Item>,
    batch: Option<Batch>,
    ms_per_position: Option<u32>,
    stopped: Option<String>,
    consecutive_failures: usize,
    /// Enviar com a trava presa mantém os eventos na ordem das mudanças; quem
    /// os entrega é outra thread, sem a trava.
    events: Sender<QueueEvent>,
}

impl Current {
    /// Está na fila até ser cancelada, mesmo que a posição ainda não tenha terminado.
    fn holds(&self, game_id: i64) -> bool {
        self.item.game_id == game_id && !self.cancelled
    }
}

impl QueueState {
    fn snapshot(&self) -> QueueSnapshot {
        QueueSnapshot {
            revision: self.revision,
            running: self.current.as_ref().map(|c| Running {
                game_id: c.item.game_id,
                done: c.done,
                total: c.total,
            }),
            queued: self.queued.iter().map(|i| i.game_id).collect(),
            batch: self.batch.clone(),
            ms_per_position: self.ms_per_position,
            stopped: self.stopped.clone(),
        }
    }

    fn leave_batch(&mut self) {
        if let Some(batch) = &mut self.batch {
            batch.total -= 1;
            if batch.total == 0 {
                self.batch = None;
            }
        }
    }

    /// Conta o desfecho de uma partida do lote.
    fn count_in_batch(&mut self, game_id: i64, outcome: &Outcome) {
        let Some(batch) = &mut self.batch else { return };
        match outcome {
            Outcome::Finished => batch.done += 1,
            Outcome::Failed { message } => batch.failed.push(Failure {
                game_id,
                message: message.clone(),
            }),
            Outcome::Cancelled => {}
        }
    }

    fn insert_after_urgent(&mut self, item: Item) {
        let pos = self
            .queued
            .iter()
            .rposition(|i| i.urgent)
            .map_or(0, |p| p + 1);
        self.queued.insert(pos, item);
    }

    fn changed(&mut self, ended: Option<Ended>) {
        self.revision += 1;
        let _ = self.events.send(QueueEvent::Changed {
            snapshot: self.snapshot(),
            ended,
        });
    }
}

/// Por que uma partida parou antes do fim.
enum Stop {
    /// Alguém ligou o `cancel` da partida.
    Interrupted,
    EngineOpenFailed(String),
    Failed(String),
}

impl From<ServiceError> for Stop {
    fn from(err: ServiceError) -> Self {
        match err {
            ServiceError::Cancelled => Self::Interrupted,
            err => Self::Failed(err.to_string()),
        }
    }
}

struct Queue {
    state: Mutex<QueueState>,
    /// Avisa que há trabalho novo ou que a partida atual terminou.
    wake: Condvar,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, QueueState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Dona de todas as análises. Ao ser solta, para a atual e espera o motor fechar.
pub struct AnalysisQueue {
    db_path: PathBuf,
    queue: Arc<Queue>,
    worker: Option<JoinHandle<()>>,
}

impl AnalysisQueue {
    /// Cria a thread que analisa. `on_event` é chamado fora da trava interna, na
    /// ordem das mudanças.
    pub fn start(
        db_path: PathBuf,
        engine: EngineFactory,
        on_event: impl Fn(QueueEvent) + Send + 'static,
    ) -> Self {
        let (events, inbox) = channel();
        std::thread::spawn(move || inbox.into_iter().for_each(on_event));
        let ms_per_position = read_ms_per_position(&db_path);
        let queue = Arc::new(Queue {
            state: Mutex::new(QueueState {
                revision: 0,
                closed: false,
                paused: false,
                current: None,
                queued: VecDeque::new(),
                batch: None,
                ms_per_position,
                stopped: None,
                consecutive_failures: 0,
                events,
            }),
            wake: Condvar::new(),
        });
        let worker = {
            let queue = queue.clone();
            let db_path = db_path.clone();
            std::thread::spawn(move || queue.work(&db_path, &engine))
        };
        Self {
            db_path,
            queue,
            worker: Some(worker),
        }
    }

    pub fn enqueue(&self, game_ids: &[i64], urgent: bool) -> Result<(), AnalysisError> {
        let mut state = self.queue.lock();
        if state.paused {
            return Err(AnalysisError::UpdateInProgress);
        }
        state.stopped = None;
        if urgent {
            for &game_id in game_ids {
                if let Some(current) = &mut state.current {
                    if current.holds(game_id) {
                        current.item.urgent = true;
                        continue;
                    }
                }
                if let Some(pos) = state.queued.iter().position(|i| i.game_id == game_id) {
                    if !state.queued[pos].urgent {
                        let mut item = state.queued.remove(pos).unwrap();
                        item.urgent = true;
                        state.insert_after_urgent(item);
                    }
                } else {
                    state.insert_after_urgent(Item {
                        game_id,
                        in_batch: false,
                        urgent: true,
                    });
                }
            }
            if state.queued.iter().any(|i| i.urgent) {
                if let Some(current) = &state.current {
                    if !current.item.urgent && !current.cancelled {
                        current.stop_flag.store(true, Ordering::Relaxed);
                    }
                }
            }
        } else {
            let mut known: HashSet<i64> = state.queued.iter().map(|i| i.game_id).collect();
            for &game_id in game_ids {
                let is_current = state.current.as_ref().is_some_and(|c| c.holds(game_id));
                if !is_current && known.insert(game_id) {
                    if state.batch.as_ref().is_none_or(Batch::is_over) || state.stopped.is_some() {
                        state.batch = Some(Batch::default());
                        state.consecutive_failures = 0;
                    }
                    if let Some(batch) = &mut state.batch {
                        batch.total += 1;
                    }
                    state.queued.push_back(Item {
                        game_id,
                        in_batch: true,
                        urgent: false,
                    });
                }
            }
        }
        state.changed(None);
        self.queue.wake.notify_all();
        Ok(())
    }

    /// Tira a partida da fila. A atual sai quando a posição em andamento terminar
    /// e for salva.
    pub fn cancel(&self, game_id: i64) {
        let mut state = self.queue.lock();
        let item = match &mut state.current {
            Some(current) if current.holds(game_id) => {
                current.cancelled = true;
                current.stop_flag.store(true, Ordering::Relaxed);
                let in_batch = std::mem::take(&mut current.item.in_batch);
                if in_batch {
                    state.leave_batch();
                }
                state.changed(None);
                return;
            }
            _ => match state.queued.iter().position(|i| i.game_id == game_id) {
                Some(position) => state.queued.remove(position),
                None => None,
            },
        };
        if let Some(item) = item {
            if item.in_batch {
                state.leave_batch();
            }
            if item.urgent && !state.queued.iter().any(|i| i.urgent) {
                if let Some(current) = &state.current {
                    if !current.cancelled && !state.closed && !state.paused {
                        current.stop_flag.store(false, Ordering::Relaxed);
                    }
                }
            }
            state.changed(Some(Ended {
                game_id,
                outcome: Outcome::Cancelled,
            }));
        }
    }

    pub fn cancel_all(&self) {
        let mut state = self.queue.lock();
        state.queued.clear();
        state.batch = None;
        state.stopped = None;
        state.consecutive_failures = 0;
        if let Some(current) = &mut state.current {
            current.cancelled = true;
            current.stop_flag.store(true, Ordering::Relaxed);
            current.item.in_batch = false;
        }
        state.changed(None);
    }

    pub fn snapshot(&self) -> QueueSnapshot {
        let ms_per_position = read_ms_per_position(&self.db_path);
        let mut state = self.queue.lock();
        state.ms_per_position = ms_per_position;
        state.snapshot()
    }

    /// Em andamento ou na fila.
    pub fn is_running(&self) -> bool {
        let state = self.queue.lock();
        state.current.is_some() || !state.queued.is_empty()
    }

    /// Pausa a fila, interrompe a partida atual sem cancelar e espera o motor fechar.
    pub fn stop_all(&self, timeout: Duration) -> Result<(), AnalysisError> {
        let mut state = self.queue.lock();
        state.paused = true;
        if let Some(current) = &state.current {
            current.stop_flag.store(true, Ordering::Relaxed);
        }
        let (mut state, _) = self
            .queue
            .wake
            .wait_timeout_while(state, timeout, |s| s.paused && s.current.is_some())
            .unwrap_or_else(|e| e.into_inner());
        if !state.paused {
            return Err(AnalysisError::UpdateInterrupted);
        }
        if state.current.is_none() {
            return Ok(());
        }
        state.paused = false;
        let has_urgent = state.queued.iter().any(|i| i.urgent);
        if let Some(current) = &state.current {
            if !current.cancelled && !has_urgent {
                current.stop_flag.store(false, Ordering::Relaxed);
            }
        }
        self.queue.wake.notify_all();
        Err(AnalysisError::StillRunning(timeout))
    }

    /// Retoma a fila pausada por `stop_all`.
    pub fn allow_new(&self) {
        let mut state = self.queue.lock();
        state.paused = false;
        let has_urgent = state.queued.iter().any(|i| i.urgent);
        if let Some(current) = &state.current {
            if !current.cancelled && !has_urgent {
                current.stop_flag.store(false, Ordering::Relaxed);
            }
        }
        self.queue.wake.notify_all();
    }
}

impl Drop for AnalysisQueue {
    fn drop(&mut self) {
        {
            let mut state = self.queue.lock();
            state.closed = true;
            if let Some(current) = &mut state.current {
                current.cancelled = true;
                current.stop_flag.store(true, Ordering::Relaxed);
            }
            self.queue.wake.notify_all();
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Queue {
    fn work(&self, db_path: &Path, engine: &EngineFactory) {
        while let Some((game_id, stop_flag)) = self.next() {
            // O motor já fechou quando `analyse` volta: só então a vez passa.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.analyse(game_id, stop_flag, db_path, engine)
            }));
            let mut new_pace = None;
            let (outcome, stop_reason) = match result {
                Ok(Ok(pace)) => {
                    new_pace = Some(pace);
                    (Outcome::Finished, None)
                }
                Ok(Err(Stop::Interrupted)) => {
                    let mut state = self.lock();
                    let cancelled = state.current.as_ref().is_some_and(|c| c.cancelled);
                    if cancelled {
                        if state.current.take().is_some_and(|c| c.item.in_batch) {
                            state.count_in_batch(game_id, &Outcome::Cancelled);
                        }
                        state.changed(Some(Ended {
                            game_id,
                            outcome: Outcome::Cancelled,
                        }));
                        self.wake.notify_all();
                    } else if let Some(current) = state.current.take() {
                        if current.item.urgent {
                            state.queued.push_front(current.item);
                        } else {
                            state.insert_after_urgent(current.item);
                        }
                        if state.paused {
                            state.changed(None);
                        }
                        self.wake.notify_all();
                    }
                    continue;
                }
                Ok(Err(Stop::EngineOpenFailed(message))) => (
                    Outcome::Failed {
                        message: message.clone(),
                    },
                    Some(message),
                ),
                Ok(Err(Stop::Failed(message))) => (Outcome::Failed { message }, None),
                Err(_) => (
                    Outcome::Failed {
                        message: "erro interno na análise".to_string(),
                    },
                    None,
                ),
            };
            let mut state = self.lock();
            if let Some(pace) = new_pace {
                state.ms_per_position = pace;
            }
            let in_batch = state.current.take().is_some_and(|c| c.item.in_batch);
            if in_batch {
                state.count_in_batch(game_id, &outcome);
                match &outcome {
                    Outcome::Finished => state.consecutive_failures = 0,
                    Outcome::Failed { message } => {
                        state.consecutive_failures += 1;
                        if state.consecutive_failures >= 3 && stop_reason.is_none() {
                            state.queued.retain(|i| !i.in_batch);
                            state.stopped = Some(format!("3 falhas seguidas: {message}"));
                        }
                    }
                    Outcome::Cancelled => {}
                }
            }
            if let Some(reason) = stop_reason {
                state.queued.retain(|i| !i.in_batch);
                state.stopped = Some(reason);
            }
            state.changed(Some(Ended { game_id, outcome }));
            self.wake.notify_all();
        }
    }

    /// Espera a próxima partida e a torna a atual; `None` ao encerrar.
    fn next(&self) -> Option<(i64, Arc<AtomicBool>)> {
        let mut state = self
            .wake
            .wait_while(self.lock(), |s| {
                !s.closed && (s.paused || s.queued.is_empty())
            })
            .unwrap_or_else(|e| e.into_inner());
        if state.closed {
            return None;
        }
        let item = state.queued.pop_front()?;
        let game_id = item.game_id;
        let stop_flag = Arc::new(AtomicBool::new(false));
        state.current = Some(Current {
            item,
            done: 0,
            total: 0,
            stop_flag: stop_flag.clone(),
            cancelled: false,
        });
        state.changed(None);
        Some((game_id, stop_flag))
    }

    fn analyse(
        &self,
        game_id: i64,
        cancel: Arc<AtomicBool>,
        db_path: &Path,
        engine: &EngineFactory,
    ) -> Result<Option<u32>, Stop> {
        let store = Store::open(db_path).map_err(ServiceError::from)?;
        let book = OpeningBook::empty();
        let service = AppService::new(&store, &book);
        let settings = service.get_settings()?;
        let mut pace = read_pace(&store, &settings);
        let mut engine = engine(&settings).map_err(Stop::EngineOpenFailed)?;
        let started = Instant::now();
        let new_positions =
            service.analyse_game_measured(game_id, engine.as_mut(), cancel, |done, total| {
                self.progress(game_id, done, total)
            })?;
        if new_positions >= 20 {
            let ms = (started.elapsed().as_millis() / new_positions as u128).max(1) as u32;
            let raw = format!("{}:{}:{}", settings.depth, settings.threads, ms);
            store
                .set_setting("analysis_pace", &raw)
                .map_err(ServiceError::from)?;
            pace = Some(ms);
        }
        Ok(pace)
    }

    fn progress(&self, game_id: i64, done: usize, total: usize) {
        let mut state = self.lock();
        if let Some(current) = &mut state.current {
            current.done = done;
            current.total = total;
        }
        let _ = state.events.send(QueueEvent::Progress {
            game_id,
            done,
            total,
        });
    }
}

fn read_ms_per_position(db_path: &Path) -> Option<u32> {
    let store = Store::open(db_path).ok()?;
    let book = OpeningBook::empty();
    let settings = AppService::new(&store, &book).get_settings().ok()?;
    read_pace(&store, &settings)
}

fn read_pace(store: &Store, settings: &Settings) -> Option<u32> {
    let raw = store.get_setting("analysis_pace").ok()??;
    let mut parts = raw.split(':');
    let depth: u32 = parts.next()?.parse().ok()?;
    let threads: u32 = parts.next()?.parse().ok()?;
    let ms: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || depth != settings.depth || threads != settings.threads || ms == 0 {
        return None;
    }
    Some(ms)
}
