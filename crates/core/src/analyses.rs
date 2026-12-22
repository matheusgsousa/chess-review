//! Registro das análises em andamento: cancelamento, espera e bloqueio durante
//! a instalação de uma atualização.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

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
