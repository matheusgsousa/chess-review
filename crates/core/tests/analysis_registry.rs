use chess_review_core::analyses::{AnalysisError, AnalysisRegistry};
use std::sync::atomic::Ordering;
use std::time::Duration;

const SHORT: Duration = Duration::from_millis(50);
const LONG: Duration = Duration::from_secs(10);

#[test]
fn acompanha_todas_as_analises_da_mesma_partida() {
    let registry = AnalysisRegistry::default();
    assert!(!registry.is_running());

    let first = registry.begin(1).unwrap();
    let second = registry.begin(1).unwrap();
    let other = registry.begin(2).unwrap();
    registry.cancel(1);
    assert!(first.cancel_flag().load(Ordering::Relaxed));
    assert!(second.cancel_flag().load(Ordering::Relaxed));
    assert!(!other.cancel_flag().load(Ordering::Relaxed));

    drop(second);
    drop(other);
    assert!(registry.is_running());
    drop(first);
    assert!(!registry.is_running());
}

#[test]
fn parar_cancela_espera_o_fim_e_recusa_novas_ate_liberar() {
    let registry = AnalysisRegistry::default();
    let running = registry.begin(1).unwrap();
    let worker = std::thread::spawn(move || {
        while !running.cancel_flag().load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(1));
        }
    });

    registry.stop_all(LONG).unwrap();

    assert!(!registry.is_running());
    worker.join().unwrap();
    let refused = registry.begin(2).err().unwrap();
    assert_eq!(refused, AnalysisError::UpdateInProgress);
    assert_eq!(
        refused.to_string(),
        "há uma atualização do aplicativo em andamento"
    );

    registry.allow_new();
    assert!(registry.begin(2).is_ok());
}

#[test]
fn se_a_analise_nao_para_a_tempo_novas_continuam_permitidas() {
    let registry = AnalysisRegistry::default();
    let _stuck = registry.begin(1).unwrap();

    assert_eq!(
        registry.stop_all(SHORT),
        Err(AnalysisError::StillRunning(SHORT))
    );

    assert!(registry.begin(2).is_ok());
}

#[test]
fn liberar_durante_a_espera_interrompe_a_parada_e_nao_religa_o_bloqueio() {
    let registry = AnalysisRegistry::default();
    let running = registry.begin(1).unwrap();
    let flag = running.cancel_flag();
    let waiting = {
        let registry = registry.clone();
        std::thread::spawn(move || registry.stop_all(LONG))
    };
    while !flag.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(1));
    }

    // A tela foi recarregada: a análise ainda não terminou.
    registry.allow_new();

    assert_eq!(
        waiting.join().unwrap(),
        Err(AnalysisError::UpdateInterrupted)
    );
    drop(running);
    assert!(registry.begin(2).is_ok());
}
