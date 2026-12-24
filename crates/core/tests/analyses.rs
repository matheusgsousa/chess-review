//! Fila de análises com motor falso e banco em arquivo. O motor só anda quando o
//! teste manda (`Rig::play`), então nenhuma ordem depende de tempo.

use chess_review_core::analyses::{
    AnalysisError, AnalysisQueue, Ended, Outcome, QueueEvent, QueueSnapshot,
};
use chess_review_core::book::OpeningBook;
use chess_review_core::engine::{Analysis, Engine, EngineError, Limit, Score};
use chess_review_core::service::AppService;
use chess_review_core::store::Store;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Só estoura se a fila travar.
const LONG: Duration = Duration::from_secs(20);

/// Cada partida tem 2 meios-lances: 3 posições.
const POSITIONS: usize = 3;

/// Profundidade da análise que já estava no banco; a do motor falso é 1.
const OLD_DEPTH: u32 = 18;

enum Step {
    Ok,
    Fail,
}

#[derive(Default)]
struct Engines {
    open: AtomicUsize,
    max_open: AtomicUsize,
    opened: AtomicUsize,
    open_error: Mutex<Option<String>>,
}

struct FakeEngine {
    engines: Arc<Engines>,
    started: Sender<()>,
    steps: Arc<Mutex<Receiver<Step>>>,
}

impl Engine for FakeEngine {
    fn analyse(&mut self, _fen: &str, _limit: Limit) -> Result<Analysis, EngineError> {
        self.started.send(()).unwrap();
        let step = self.steps.lock().unwrap_or_else(|e| e.into_inner()).recv();
        match step.map_err(|_| EngineError::Died)? {
            Step::Ok => Ok(Analysis {
                score: Score::Cp(0),
                best_uci: "e2e4".to_string(),
                pv: vec![],
                depth: 1,
                second_score: None,
                second_uci: None,
            }),
            Step::Fail => Err(EngineError::Died),
        }
    }
}

impl Drop for FakeEngine {
    fn drop(&mut self) {
        self.engines.open.fetch_sub(1, Ordering::SeqCst);
    }
}

struct Rig {
    // Primeiro: solta o motor preso antes de a fila esperar a thread dela.
    steps: Option<Sender<Step>>,
    queue: AnalysisQueue,
    events: Receiver<QueueEvent>,
    started: Receiver<()>,
    engines: Arc<Engines>,
    db_path: PathBuf,
    _dir: tempfile::TempDir,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.steps = None;
    }
}

impl Rig {
    /// Banco com as partidas de id 1 a `games`.
    fn new(games: usize) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("chess.db");
        let store = Store::open(&db_path).unwrap();
        let book = OpeningBook::empty();
        for n in 1..=games {
            let pgn = format!(
                "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"*\"]\n[Link \"https://exemplo.test/{n}\"]\n\n1. e4 e5 *\n"
            );
            AppService::new(&store, &book).import_pgn(&pgn).unwrap();
        }
        let engines = Arc::new(Engines::default());
        let (started_tx, started) = channel();
        let (steps, steps_rx) = channel();
        let steps_rx = Arc::new(Mutex::new(steps_rx));
        let (events_tx, events) = channel();
        let factory = {
            let engines = engines.clone();
            Box::new(move |_: &_| {
                if let Some(err) = engines.open_error.lock().unwrap().clone() {
                    return Err(err);
                }
                let open = engines.open.fetch_add(1, Ordering::SeqCst) + 1;
                engines.max_open.fetch_max(open, Ordering::SeqCst);
                engines.opened.fetch_add(1, Ordering::SeqCst);
                Ok(Box::new(FakeEngine {
                    engines: engines.clone(),
                    started: started_tx.clone(),
                    steps: steps_rx.clone(),
                }) as Box<dyn Engine>)
            })
        };
        let queue = AnalysisQueue::start(db_path.clone(), factory, move |event| {
            let _ = events_tx.send(event);
        });
        Self {
            steps: Some(steps),
            queue,
            events,
            started,
            engines,
            db_path,
            _dir: dir,
        }
    }

    /// Espera o motor receber uma posição, que fica presa até `play`.
    fn wait_position(&self) {
        self.started.recv_timeout(LONG).expect("motor parado");
    }

    fn play(&self, step: Step) {
        self.steps.as_ref().unwrap().send(step).unwrap();
    }

    /// Deixa passar as próximas `n` posições.
    fn play_ok(&self, n: usize) {
        for _ in 0..n {
            self.play(Step::Ok);
        }
    }

    /// Próxima mudança que atende a `wanted`, com o que terminou nela.
    fn until(
        &self,
        mut wanted: impl FnMut(&QueueSnapshot, Option<&Ended>) -> bool,
    ) -> (QueueSnapshot, Option<Ended>) {
        loop {
            match self.events.recv_timeout(LONG).expect("fila parada") {
                QueueEvent::Changed { snapshot, ended } if wanted(&snapshot, ended.as_ref()) => {
                    return (snapshot, ended)
                }
                _ => {}
            }
        }
    }

    fn next_ended(&self) -> (i64, Outcome) {
        let (_, ended) = self.until(|_, ended| ended.is_some());
        let ended = ended.unwrap();
        (ended.game_id, ended.outcome)
    }

    fn running(&self) -> Option<i64> {
        self.queue.snapshot().running.map(|r| r.game_id)
    }

    fn saved_positions(&self, game_id: i64) -> usize {
        let store = Store::open(&self.db_path).unwrap();
        store.get_analysis(game_id).unwrap().map_or(0, |e| e.len())
    }

    /// Grava uma análise completa antiga, reconhecível pela profundidade.
    fn save_old_analysis(&self, game_id: i64) {
        let old = Analysis {
            score: Score::Cp(0),
            best_uci: "e2e4".to_string(),
            pv: vec![],
            depth: OLD_DEPTH,
            second_score: None,
            second_uci: None,
        };
        let store = Store::open(&self.db_path).unwrap();
        store.save_analysis(game_id, &vec![old; POSITIONS]).unwrap();
    }

    /// A análise antiga continua no banco, inteira.
    fn has_old_analysis(&self, game_id: i64) -> bool {
        let store = Store::open(&self.db_path).unwrap();
        let evals = store.get_analysis(game_id).unwrap().unwrap_or_default();
        evals.len() == POSITIONS && evals.iter().all(|e| e.depth == OLD_DEPTH)
    }
}

#[test]
fn analisa_na_ordem_do_pedido_com_um_motor_por_vez() {
    let rig = Rig::new(3);
    rig.play_ok(3 * POSITIONS);

    rig.queue.enqueue(&[3, 1, 2], false).unwrap();

    for id in [3, 1, 2] {
        assert_eq!(rig.next_ended(), (id, Outcome::Finished));
        assert_eq!(rig.saved_positions(id), POSITIONS);
    }
    assert_eq!(rig.engines.opened.load(Ordering::SeqCst), 3);
    assert_eq!(rig.engines.max_open.load(Ordering::SeqCst), 1);
    assert!(!rig.queue.is_running());
}

#[test]
fn pedir_o_que_ja_esta_na_fila_nao_duplica() {
    let rig = Rig::new(2);
    rig.queue.enqueue(&[1, 2, 2], false).unwrap();
    rig.wait_position();

    rig.queue.enqueue(&[2, 1], false).unwrap();

    let snapshot = rig.queue.snapshot();
    assert_eq!(snapshot.running.unwrap().game_id, 1);
    assert_eq!(snapshot.queued, [2]);
}

#[test]
fn cancelar_na_fila_tira_so_aquela_partida() {
    let rig = Rig::new(3);
    rig.queue.enqueue(&[1, 2, 3], false).unwrap();
    rig.wait_position();

    rig.queue.cancel(2);

    assert_eq!(rig.next_ended(), (2, Outcome::Cancelled));
    assert_eq!(rig.running(), Some(1));
    rig.play_ok(2 * POSITIONS);
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    assert_eq!(rig.next_ended(), (3, Outcome::Finished));
    assert_eq!(rig.saved_positions(2), 0);
}

#[test]
fn cancelar_a_atual_salva_o_que_foi_feito_e_passa_a_proxima() {
    let rig = Rig::new(2);
    rig.queue.enqueue(&[1, 2], false).unwrap();
    rig.wait_position();
    rig.play_ok(1);
    rig.wait_position();

    rig.queue.cancel(1);
    rig.play_ok(1);

    assert_eq!(rig.next_ended(), (1, Outcome::Cancelled));
    assert_eq!(rig.saved_positions(1), 2);
    rig.play_ok(POSITIONS);
    assert_eq!(rig.next_ended(), (2, Outcome::Finished));

    // Pedida de novo, continua de onde parou.
    rig.play_ok(1);
    rig.queue.enqueue(&[1], false).unwrap();
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    assert_eq!(rig.saved_positions(1), POSITIONS);
}

#[test]
fn cancelar_tudo_esvazia_a_fila_e_fecha_o_motor() {
    let rig = Rig::new(3);
    rig.queue.enqueue(&[1, 2, 3], false).unwrap();
    rig.wait_position();

    rig.queue.cancel_all();
    assert!(rig.queue.snapshot().queued.is_empty());
    rig.play_ok(1);

    assert_eq!(rig.next_ended(), (1, Outcome::Cancelled));
    assert_eq!(rig.engines.open.load(Ordering::SeqCst), 0);
    assert_eq!(rig.saved_positions(1), 1);
    assert!(!rig.queue.is_running());
}

#[test]
fn o_lote_conta_o_que_fez_e_o_cancelado_sai_do_total() {
    let rig = Rig::new(4);
    rig.queue.enqueue(&[1, 2, 3], false).unwrap();
    rig.wait_position();
    let batch = || {
        let batch = rig.queue.snapshot().batch.unwrap();
        (batch.done, batch.total)
    };
    assert_eq!(batch(), (0, 3));

    // Um segundo pedido durante o lote soma a ele.
    rig.queue.enqueue(&[4], false).unwrap();
    assert_eq!(batch(), (0, 4));
    rig.queue.cancel(3);
    assert_eq!(batch(), (0, 3));
    rig.queue.cancel(1);
    assert_eq!(batch(), (0, 2));
    rig.play_ok(1 + 2 * POSITIONS);
    rig.until(|s, _| s.running.is_none() && s.queued.is_empty());
    // Terminado, o total fica à vista até o próximo lote.
    assert_eq!(batch(), (2, 2));

    rig.play_ok(POSITIONS - 1);
    rig.queue.enqueue(&[1], false).unwrap();
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    assert_eq!(batch(), (1, 1));
}

#[test]
fn cancelar_a_ultima_posicao_do_lote_nao_deixa_nada_pendente() {
    let rig = Rig::new(1);
    rig.play_ok(POSITIONS - 1);
    rig.queue.enqueue(&[1], false).unwrap();
    for _ in 0..POSITIONS {
        rig.wait_position();
    }

    rig.queue.cancel(1);
    rig.play_ok(1);

    // A última posição já estava no motor: a análise ficou completa.
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    assert_eq!(rig.saved_positions(1), POSITIONS);
    let snapshot = rig.queue.snapshot();
    assert_eq!(snapshot.running, None);
    assert_eq!(snapshot.batch, None);
}

#[test]
fn pedir_de_novo_enquanto_o_cancelamento_nao_termina_volta_para_a_fila() {
    let rig = Rig::new(1);
    rig.queue.enqueue(&[1], false).unwrap();
    rig.wait_position();
    rig.queue.cancel(1);

    rig.queue.enqueue(&[1], false).unwrap();
    assert_eq!(rig.queue.snapshot().queued, [1]);
    // Cancelar outra vez vale para o pedido novo.
    rig.queue.cancel(1);
    assert!(rig.queue.snapshot().queued.is_empty());
    rig.queue.enqueue(&[1], false).unwrap();

    rig.play_ok(POSITIONS);
    assert_eq!(rig.next_ended(), (1, Outcome::Cancelled));
    assert_eq!(rig.next_ended(), (1, Outcome::Cancelled));
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    assert_eq!(rig.queue.snapshot().batch.unwrap().done, 1);
}

#[test]
fn a_individual_passa_a_frente_e_a_do_lote_volta_sem_perder_posicoes() {
    let rig = Rig::new(3);
    rig.queue.enqueue(&[1, 2], false).unwrap();
    rig.wait_position();
    rig.play_ok(1);
    rig.wait_position();

    rig.queue.enqueue(&[3], true).unwrap();
    assert_eq!(rig.queue.snapshot().queued, [3, 2]);
    rig.play_ok(1);
    let (swapped, ended) = rig.until(|s, _| s.running.as_ref().is_some_and(|r| r.game_id == 3));

    // Dar a vez não é um desfecho: a partida só volta para a fila.
    assert_eq!(ended, None);
    assert_eq!(swapped.queued, [1, 2]);
    assert_eq!(rig.saved_positions(1), 2);
    assert_eq!(rig.engines.max_open.load(Ordering::SeqCst), 1);
    assert_eq!(swapped.batch.unwrap().total, 2);

    // A 1 só precisa da posição que falta.
    rig.play_ok(POSITIONS + 1 + POSITIONS);
    for id in [3, 1, 2] {
        assert_eq!(rig.next_ended(), (id, Outcome::Finished));
    }
    let batch = rig.queue.snapshot().batch.unwrap();
    assert_eq!((batch.done, batch.total), (2, 2));
}

#[test]
fn individuais_andam_na_ordem_e_a_que_estava_no_lote_continua_contando_nele() {
    let rig = Rig::new(4);
    rig.queue.enqueue(&[1, 2, 3], false).unwrap();
    rig.wait_position();

    rig.queue.enqueue(&[4], true).unwrap();
    rig.queue.enqueue(&[3], true).unwrap();
    rig.queue.enqueue(&[4], true).unwrap();
    assert_eq!(rig.queue.snapshot().queued, [4, 3, 2]);

    rig.play_ok(1 + 2 * POSITIONS + (POSITIONS - 1) + POSITIONS);
    for id in [4, 3, 1, 2] {
        assert_eq!(rig.next_ended(), (id, Outcome::Finished));
    }
    let batch = rig.queue.snapshot().batch.unwrap();
    assert_eq!((batch.done, batch.total), (3, 3));
}

#[test]
fn pedir_a_atual_do_lote_como_individual_impede_que_outra_a_interrompa() {
    let rig = Rig::new(3);
    rig.queue.enqueue(&[1, 2], false).unwrap();
    rig.wait_position();

    rig.queue.enqueue(&[1], true).unwrap();
    rig.queue.enqueue(&[3], true).unwrap();
    rig.play_ok(3 * POSITIONS);

    for id in [1, 3, 2] {
        assert_eq!(rig.next_ended(), (id, Outcome::Finished));
    }
}

#[test]
fn cancelar_durante_a_troca_nao_devolve_a_partida_ao_lote() {
    let rig = Rig::new(3);
    rig.queue.enqueue(&[1, 2], false).unwrap();
    rig.wait_position();
    rig.queue.enqueue(&[3], true).unwrap();

    rig.queue.cancel(1);
    rig.play_ok(1 + 2 * POSITIONS);

    assert_eq!(rig.next_ended(), (1, Outcome::Cancelled));
    assert_eq!(rig.saved_positions(1), 1);
    assert_eq!(rig.next_ended(), (3, Outcome::Finished));
    assert_eq!(rig.next_ended(), (2, Outcome::Finished));
    let batch = rig.queue.snapshot().batch.unwrap();
    assert_eq!((batch.done, batch.total), (1, 1));
}

#[test]
fn cancelar_a_individual_durante_a_troca_devolve_a_vez_ao_lote() {
    let rig = Rig::new(3);
    rig.queue.enqueue(&[1, 2], false).unwrap();
    rig.wait_position();
    rig.queue.enqueue(&[3], true).unwrap();

    rig.queue.cancel(3);
    rig.play_ok(2 * POSITIONS);

    assert_eq!(rig.next_ended(), (3, Outcome::Cancelled));
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    assert_eq!(rig.next_ended(), (2, Outcome::Finished));
}

#[test]
fn cancelar_tudo_durante_a_troca_nao_deixa_nada_na_fila() {
    let rig = Rig::new(3);
    rig.queue.enqueue(&[1, 2], false).unwrap();
    rig.wait_position();
    rig.queue.enqueue(&[3], true).unwrap();

    rig.queue.cancel_all();
    rig.play_ok(1);

    assert_eq!(rig.next_ended(), (1, Outcome::Cancelled));
    assert!(!rig.queue.is_running());
    assert_eq!(rig.queue.snapshot().batch, None);
    assert_eq!(rig.saved_positions(1), 1);
}

#[test]
fn falha_isolada_registra_no_lote_e_continua_na_proxima() {
    let rig = Rig::new(3);
    rig.play_ok(1);
    rig.play(Step::Fail);
    rig.play_ok(2 * POSITIONS);

    rig.queue.enqueue(&[1, 2, 3], false).unwrap();

    let (id, outcome) = rig.next_ended();
    assert_eq!(id, 1);
    assert!(matches!(outcome, Outcome::Failed { .. }));
    assert_eq!(rig.saved_positions(1), 1);
    assert_eq!(rig.next_ended(), (2, Outcome::Finished));
    assert_eq!(rig.next_ended(), (3, Outcome::Finished));

    let snapshot = rig.queue.snapshot();
    assert_eq!(snapshot.stopped, None);
    let batch = snapshot.batch.unwrap();
    assert_eq!((batch.done, batch.total, batch.failed.len()), (2, 3, 1));
    assert_eq!(batch.failed[0].game_id, 1);
}

#[test]
fn motor_ausente_para_o_lote_na_primeira_partida_com_um_erro() {
    let rig = Rig::new(3);
    *rig.engines.open_error.lock().unwrap() = Some("Stockfish não encontrado".to_string());

    rig.queue.enqueue(&[1, 2, 3], false).unwrap();

    let (snapshot, ended) = rig.until(|_, ended| ended.is_some());
    assert_eq!(
        ended,
        Some(Ended {
            game_id: 1,
            outcome: Outcome::Failed {
                message: "Stockfish não encontrado".to_string(),
            },
        })
    );
    assert_eq!(
        snapshot.stopped.as_deref(),
        Some("Stockfish não encontrado")
    );
    assert!(snapshot.queued.is_empty());
    assert!(!rig.queue.is_running());
    assert_eq!(rig.engines.opened.load(Ordering::SeqCst), 0);

    // Novo pedido limpa `stopped`.
    *rig.engines.open_error.lock().unwrap() = None;
    rig.play_ok(POSITIONS);
    rig.queue.enqueue(&[2], false).unwrap();
    assert_eq!(rig.next_ended(), (2, Outcome::Finished));
    assert_eq!(rig.queue.snapshot().stopped, None);
}

#[test]
fn tres_falhas_seguidas_param_o_lote_e_sucesso_zera_a_contagem() {
    let rig = Rig::new(6);
    // 1 falha, 2 sucesso (zera), 3 falha, 4 falha, 5 falha -> para antes da 6.
    rig.play(Step::Fail);
    rig.play_ok(POSITIONS);
    rig.play(Step::Fail);
    rig.play(Step::Fail);
    rig.play(Step::Fail);

    rig.queue.enqueue(&[1, 2, 3, 4, 5, 6], false).unwrap();

    assert!(matches!(rig.next_ended(), (1, Outcome::Failed { .. })));
    assert_eq!(rig.next_ended(), (2, Outcome::Finished));
    assert!(matches!(rig.next_ended(), (3, Outcome::Failed { .. })));
    assert!(matches!(rig.next_ended(), (4, Outcome::Failed { .. })));
    let (snapshot, ended) = rig.until(|_, ended| ended.is_some());
    assert!(matches!(
        ended,
        Some(Ended {
            game_id: 5,
            outcome: Outcome::Failed { .. }
        })
    ));
    assert!(snapshot.stopped.is_some());
    assert!(snapshot.queued.is_empty());
    assert!(!rig.queue.is_running());
    assert_eq!(rig.saved_positions(6), 0);
}

#[test]
fn parar_pausa_a_fila_espera_o_fim_salva_e_retoma_ao_liberar() {
    let rig = Rig::new(2);
    rig.queue.enqueue(&[1, 2], false).unwrap();
    rig.wait_position();
    rig.play_ok(1);
    rig.wait_position();

    std::thread::scope(|s| {
        let waiting = s.spawn(|| rig.queue.stop_all(LONG));
        while rig.queue.enqueue(&[1], false) != Err(AnalysisError::UpdateInProgress) {
            std::thread::yield_now();
        }
        rig.play_ok(1);
        waiting.join().unwrap().unwrap();
    });

    assert_eq!(rig.engines.open.load(Ordering::SeqCst), 0);
    assert_eq!(rig.saved_positions(1), 2);
    let paused = rig.queue.snapshot();
    assert_eq!(paused.running, None);
    assert_eq!(paused.queued, [1, 2]);
    assert_eq!(
        rig.queue.enqueue(&[2], false),
        Err(AnalysisError::UpdateInProgress)
    );

    rig.queue.allow_new();
    rig.play_ok(1 + POSITIONS);
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    assert_eq!(rig.next_ended(), (2, Outcome::Finished));
    assert_eq!(paused.ms_per_position, None);
}

#[test]
fn se_a_analise_nao_para_a_tempo_novas_continuam_permitidas() {
    let rig = Rig::new(2);
    rig.queue.enqueue(&[1], false).unwrap();
    rig.wait_position();

    let short = Duration::from_millis(20);
    assert_eq!(
        rig.queue.stop_all(short),
        Err(AnalysisError::StillRunning(short))
    );

    rig.queue.enqueue(&[2], false).unwrap();
    rig.play_ok(2 * POSITIONS);
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    assert_eq!(rig.next_ended(), (2, Outcome::Finished));
}

#[test]
fn liberar_durante_a_espera_interrompe_a_parada_e_retoma_a_fila() {
    let rig = Rig::new(2);
    rig.queue.enqueue(&[1, 2], false).unwrap();
    rig.wait_position();

    let result = std::thread::scope(|s| {
        let waiting = s.spawn(|| rig.queue.stop_all(LONG));
        while rig.queue.enqueue(&[1], false) != Err(AnalysisError::UpdateInProgress) {
            std::thread::yield_now();
        }
        rig.queue.allow_new();
        waiting.join().unwrap()
    });

    assert_eq!(result, Err(AnalysisError::UpdateInterrupted));
    rig.play_ok(2 * POSITIONS);
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    assert_eq!(rig.next_ended(), (2, Outcome::Finished));
}

#[test]
fn ritmo_medido_vale_para_mesma_profundidade_e_threads_e_invalida_ao_mudar() {
    let rig = Rig::new(1);
    let store = Store::open(&rig.db_path).unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    // 19 meios-lances = 20 posições.
    let long_pgn = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"*\"]\n[Link \"https://exemplo.test/longa\"]\n\n1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. O-O Nf6 5. d3 d6 6. c3 a6 7. Bb3 Ba7 8. Nbd2 O-O 9. h3 h6 10. Re1 *\n";
    svc.import_pgn(long_pgn).unwrap();

    // Partida curta (3 posições) não grava ritmo.
    rig.play_ok(POSITIONS);
    rig.queue.enqueue(&[1], false).unwrap();
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    assert_eq!(rig.queue.snapshot().ms_per_position, None);

    // Partida com 20 posições grava o ritmo.
    rig.play_ok(20);
    rig.queue.enqueue(&[2], false).unwrap();
    assert_eq!(rig.next_ended(), (2, Outcome::Finished));
    let pace = rig.queue.snapshot().ms_per_position;
    assert!(pace.is_some_and(|ms| ms >= 1));

    // Mudar profundidade ou threads invalida a leitura.
    let mut settings = svc.get_settings().unwrap();
    let orig_depth = settings.depth;
    settings.depth = orig_depth + 1;
    svc.save_settings(&settings).unwrap();
    assert_eq!(rig.queue.snapshot().ms_per_position, None);

    settings.depth = orig_depth;
    svc.save_settings(&settings).unwrap();
    assert_eq!(rig.queue.snapshot().ms_per_position, pace);
}

#[test]
#[ignore = "requer Stockfish instalado no ambiente (/usr/games/stockfish)"]
fn lote_prioridade_cancelamento_e_retomada_com_stockfish_real() {
    use chess_review_core::engine::{resolve_engine_path, EngineOptions, UciEngine};
    use chess_review_core::service::Settings;

    let engine_path = resolve_engine_path("", &[PathBuf::from("/usr/games/stockfish")])
        .expect("Stockfish não encontrado no ambiente");

    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("real.db");
    let store = Store::open(&db_path).unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.save_settings(&Settings {
        stockfish_path: engine_path.display().to_string(),
        depth: 5,
        threads: 1,
        hash_mb: 16,
        chesscom_user: "JogadorA".to_string(),
    })
    .unwrap();

    for n in 1..=4 {
        let pgn = format!(
            "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"*\"]\n[Link \"https://exemplo.test/real/{n}\"]\n\n1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. c3 Nf6 *\n"
        );
        svc.import_pgn(&pgn).unwrap();
    }

    struct TrackedEngine {
        inner: UciEngine,
        engines: Arc<Engines>,
    }
    impl Engine for TrackedEngine {
        fn analyse(&mut self, fen: &str, limit: Limit) -> Result<Analysis, EngineError> {
            self.inner.analyse(fen, limit)
        }
    }
    impl Drop for TrackedEngine {
        fn drop(&mut self) {
            self.engines.open.fetch_sub(1, Ordering::SeqCst);
        }
    }

    let engines = Arc::new(Engines::default());
    let (events_tx, events_rx) = channel();
    let factory = {
        let engines = engines.clone();
        let path = engine_path.clone();
        Box::new(move |settings: &Settings| {
            let open = engines.open.fetch_add(1, Ordering::SeqCst) + 1;
            engines.max_open.fetch_max(open, Ordering::SeqCst);
            engines.opened.fetch_add(1, Ordering::SeqCst);
            let inner = UciEngine::spawn(
                &path,
                EngineOptions {
                    threads: settings.threads,
                    hash_mb: settings.hash_mb,
                    ..Default::default()
                },
            )
            .map_err(|e| e.to_string())?;
            Ok(Box::new(TrackedEngine {
                inner,
                engines: engines.clone(),
            }) as Box<dyn Engine>)
        })
    };

    let queue = AnalysisQueue::start(db_path.clone(), factory, move |ev| {
        let _ = events_tx.send(ev);
    });

    // 1) Enfileira lote [1, 2, 3], espera progresso na partida 1, pede 4 como individual e cancela 3.
    queue.enqueue(&[1, 2, 3], false).unwrap();
    loop {
        match events_rx
            .recv_timeout(LONG)
            .expect("progresso da partida 1")
        {
            QueueEvent::Progress {
                game_id: 1, done, ..
            } if done >= 1 => break,
            _ => {}
        }
    }
    queue.enqueue(&[4], true).unwrap();
    queue.cancel(3);

    // Espera 4 terminar e 1 retomar; quando 2 iniciar, testa stop_all + allow_new.
    let mut outcomes = Vec::new();
    let mut paused_once = false;
    loop {
        match events_rx.recv_timeout(LONG).expect("evento da fila real") {
            QueueEvent::Changed {
                ended: Some(ended), ..
            } => {
                outcomes.push((ended.game_id, ended.outcome));
                if outcomes
                    .iter()
                    .filter(|(_, o)| *o == Outcome::Finished)
                    .count()
                    == 3
                {
                    break;
                }
            }
            QueueEvent::Progress {
                game_id: 2, done, ..
            } if done >= 1 && !paused_once => {
                paused_once = true;
                queue.stop_all(LONG).unwrap();
                assert_eq!(engines.open.load(Ordering::SeqCst), 0);
                queue.allow_new();
            }
            _ => {}
        }
    }

    assert_eq!(engines.max_open.load(Ordering::SeqCst), 1);
    assert_eq!(engines.open.load(Ordering::SeqCst), 0);
    assert!(outcomes.contains(&(3, Outcome::Cancelled)));
    assert!(outcomes.contains(&(4, Outcome::Finished)));
    assert!(outcomes.contains(&(1, Outcome::Finished)));
    assert!(outcomes.contains(&(2, Outcome::Finished)));

    let pos_4 = outcomes.iter().position(|(id, _)| *id == 4).unwrap();
    let pos_1 = outcomes.iter().position(|(id, _)| *id == 1).unwrap();
    assert!(
        pos_4 < pos_1,
        "individual 4 deveria terminar antes da retomada de 1"
    );

    let s = Store::open(&db_path).unwrap();
    assert_eq!(s.get_analysis(1).unwrap().unwrap().len(), 9);
    assert_eq!(s.get_analysis(2).unwrap().unwrap().len(), 9);
    assert_eq!(s.get_analysis(4).unwrap().unwrap().len(), 9);
}

#[test]
fn reanalisar_troca_a_analise_ao_concluir_e_passa_a_frente_da_fila() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("reanalyse.db");
    let store = Store::open(&db_path).unwrap();
    chess_review_core::store::import_pgn(
        &store,
        "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Link \"https://chess.com/g/1\"]\n\n1. e4 *\n",
    )
    .unwrap();
    chess_review_core::store::import_pgn(
        &store,
        "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Link \"https://chess.com/g/2\"]\n\n1. d4 *\n",
    )
    .unwrap();
    // Análise antiga da partida 1 (2 posições, sem second_score).
    let old = vec![
        Analysis {
            score: Score::Cp(0),
            best_uci: "e2e4".into(),
            pv: vec![],
            depth: 10,
            second_score: None,
            second_uci: None,
        },
        Analysis {
            score: Score::Cp(0),
            best_uci: "e7e5".into(),
            pv: vec![],
            depth: 10,
            second_score: None,
            second_uci: None,
        },
    ];
    store.save_analysis(1, &old).unwrap();

    let (tx, rx) = channel();
    let (started_tx, started_rx) = channel();
    let queue = AnalysisQueue::start(
        db_path.clone(),
        Box::new(move |_| {
            struct MultiPv2Engine(Sender<()>);
            impl Engine for MultiPv2Engine {
                fn analyse(&mut self, _fen: &str, _limit: Limit) -> Result<Analysis, EngineError> {
                    let _ = self.0.send(());
                    std::thread::sleep(Duration::from_millis(30));
                    Ok(Analysis {
                        score: Score::Cp(42),
                        best_uci: "e2e4".into(),
                        pv: vec!["e2e4".into()],
                        depth: 18,
                        second_score: Some(Score::Cp(10)),
                        second_uci: Some("d2d4".into()),
                    })
                }
            }
            Ok(Box::new(MultiPv2Engine(started_tx.clone())))
        }),
        move |ev| {
            if let QueueEvent::Changed {
                ended: Some(ended), ..
            } = ev
            {
                let _ = tx.send(ended);
            }
        },
    );

    queue.enqueue(&[2], false).unwrap();
    started_rx.recv_timeout(LONG).unwrap();
    queue.reanalyse(1).unwrap();

    let first = rx.recv_timeout(LONG).unwrap();
    let second = rx.recv_timeout(LONG).unwrap();
    assert_eq!(first.game_id, 1);
    assert_eq!(first.outcome, Outcome::Finished);
    assert_eq!(second.game_id, 2);
    assert_eq!(second.outcome, Outcome::Finished);

    let updated = store.get_analysis(1).unwrap().unwrap();
    assert_eq!(updated.len(), 2);
    assert_eq!(updated[0].second_score, Some(Score::Cp(10)));
}

#[test]
fn reanalisar_sem_motor_mantem_a_analise_antiga() {
    let rig = Rig::new(1);
    rig.save_old_analysis(1);
    *rig.engines.open_error.lock().unwrap() = Some("Stockfish não encontrado".to_string());

    rig.queue.reanalyse(1).unwrap();

    assert!(matches!(rig.next_ended(), (1, Outcome::Failed { .. })));
    assert!(rig.has_old_analysis(1));
}

#[test]
fn reanalise_que_nao_termina_mantem_a_analise_antiga() {
    // Falha do motor no meio.
    let rig = Rig::new(1);
    rig.save_old_analysis(1);
    rig.play_ok(1);
    rig.play(Step::Fail);
    rig.queue.reanalyse(1).unwrap();
    assert!(matches!(rig.next_ended(), (1, Outcome::Failed { .. })));
    assert!(rig.has_old_analysis(1));

    // Cancelada no meio.
    let rig = Rig::new(1);
    rig.save_old_analysis(1);
    rig.queue.reanalyse(1).unwrap();
    rig.play_ok(1);
    rig.wait_position();
    rig.wait_position();
    rig.queue.cancel(1);
    rig.play_ok(1);
    assert_eq!(rig.next_ended(), (1, Outcome::Cancelled));
    assert!(rig.has_old_analysis(1));
}

#[test]
fn fechar_o_app_durante_a_reanalise_mantem_a_analise_antiga() {
    let mut rig = Rig::new(1);
    rig.save_old_analysis(1);
    rig.queue.reanalyse(1).unwrap();
    rig.play_ok(1);
    rig.wait_position();
    rig.wait_position();
    let store = Store::open(&rig.db_path).unwrap();
    assert!(rig.has_old_analysis(1));

    // Solta o motor preso e a fila, como ao encerrar o processo.
    rig.steps = None;
    drop(rig);

    let evals = store.get_analysis(1).unwrap().unwrap();
    assert!(evals.len() == POSITIONS && evals.iter().all(|e| e.depth == OLD_DEPTH));
}

#[test]
fn pausar_para_atualizar_refaz_a_reanalise_inteira_ao_liberar() {
    let rig = Rig::new(1);
    rig.save_old_analysis(1);
    rig.queue.reanalyse(1).unwrap();
    rig.play_ok(1);
    rig.wait_position();
    rig.wait_position();

    std::thread::scope(|s| {
        let stop = s.spawn(|| rig.queue.stop_all(LONG));
        while rig.queue.reanalyse(1) != Err(AnalysisError::UpdateInProgress) {
            std::thread::yield_now();
        }
        rig.play_ok(1);
        stop.join().unwrap().unwrap();
    });
    assert!(rig.has_old_analysis(1));

    rig.play_ok(POSITIONS);
    rig.queue.allow_new();
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    let store = Store::open(&rig.db_path).unwrap();
    let evals = store.get_analysis(1).unwrap().unwrap();
    assert!(evals.len() == POSITIONS && evals.iter().all(|e| e.depth == 1));
}

#[test]
fn pedir_a_reanalise_de_novo_durante_ela_nao_recomeca() {
    let rig = Rig::new(1);
    rig.save_old_analysis(1);
    rig.queue.reanalyse(1).unwrap();
    rig.play_ok(1);
    rig.wait_position();
    rig.wait_position();

    rig.queue.reanalyse(1).unwrap();

    rig.play_ok(POSITIONS - 1);
    assert_eq!(rig.next_ended(), (1, Outcome::Finished));
    assert_eq!(rig.engines.opened.load(Ordering::SeqCst), 1);
    assert!(!rig.queue.is_running());
}

#[test]
fn reanalise_na_fila_atras_de_outra_partida_mantem_a_analise_antiga() {
    let rig = Rig::new(2);
    rig.save_old_analysis(1);
    rig.queue.enqueue(&[2], true).unwrap();
    rig.wait_position();
    rig.queue.reanalyse(1).unwrap();
    assert!(rig.has_old_analysis(1));

    rig.queue.cancel(1);

    assert_eq!(rig.next_ended(), (1, Outcome::Cancelled));
    assert!(rig.has_old_analysis(1));
}

fn batch_numbers(snapshot: &QueueSnapshot) -> Option<(usize, usize, usize)> {
    let batch = snapshot.batch.as_ref()?;
    Some((batch.done, batch.total, batch.failed.len()))
}

#[test]
fn lote_depois_de_um_interrompido_comeca_do_zero() {
    let rig = Rig::new(8);
    for _ in 0..3 {
        rig.play(Step::Fail);
    }
    rig.queue.enqueue(&[1, 2, 3, 4, 5, 6, 7, 8], false).unwrap();
    rig.until(|s, _| s.stopped.is_some());

    // Uma falha isolada no lote novo não soma com as três do anterior.
    rig.play(Step::Fail);
    rig.play_ok(2 * POSITIONS);
    rig.queue.enqueue(&[4, 5, 6], false).unwrap();
    assert!(matches!(rig.next_ended(), (4, Outcome::Failed { .. })));
    assert_eq!(rig.next_ended(), (5, Outcome::Finished));
    assert_eq!(rig.next_ended(), (6, Outcome::Finished));

    let snapshot = rig.queue.snapshot();
    assert_eq!(batch_numbers(&snapshot), Some((2, 3, 1)));
    assert_eq!(snapshot.stopped, None);
}

#[test]
fn individual_sem_motor_fora_de_lote_nao_vira_lote_interrompido() {
    let rig = Rig::new(2);
    *rig.engines.open_error.lock().unwrap() = Some("ausente".to_string());

    rig.queue.enqueue(&[1], true).unwrap();

    let (snapshot, _) = rig.until(|_, ended| ended.is_some());
    assert_eq!(snapshot.stopped, None);
}

#[test]
fn individual_depois_de_um_lote_interrompido_nao_prende_o_lote() {
    let rig = Rig::new(4);
    *rig.engines.open_error.lock().unwrap() = Some("ausente".to_string());
    rig.queue.enqueue(&[1, 2, 3], false).unwrap();
    rig.until(|s, _| s.stopped.is_some());

    *rig.engines.open_error.lock().unwrap() = None;
    rig.play_ok(POSITIONS);
    rig.queue.enqueue(&[4], true).unwrap();

    let (snapshot, _) = rig.until(|_, ended| ended.is_some());
    assert_eq!(batch_numbers(&snapshot), None);
    assert_eq!(snapshot.stopped, None);
}

#[test]
fn ritmo_medido_antes_do_multipv_nao_vale_mais() {
    let rig = Rig::new(1);
    let store = Store::open(&rig.db_path).unwrap();
    // Formato até a 0.6.0: profundidade:threads:ms, medido com uma linha só.
    store.set_setting("analysis_pace", "18:2:300").unwrap();
    assert_eq!(rig.queue.snapshot().ms_per_position, None);

    store.set_setting("analysis_pace", "18:2:1:300").unwrap();
    assert_eq!(rig.queue.snapshot().ms_per_position, None);

    store.set_setting("analysis_pace", "18:2:2:600").unwrap();
    assert_eq!(rig.queue.snapshot().ms_per_position, Some(600));
}

#[test]
fn salvar_configuracoes_recalcula_o_ritmo_e_avisa_a_tela() {
    let rig = Rig::new(1);
    let store = Store::open(&rig.db_path).unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    store.set_setting("analysis_pace", "18:2:2:600").unwrap();
    rig.queue.settings_changed();
    let (snapshot, _) = rig.until(|_, _| true);
    assert_eq!(snapshot.ms_per_position, Some(600));

    let mut settings = svc.get_settings().unwrap();
    settings.depth = 30;
    svc.save_settings(&settings).unwrap();
    rig.queue.settings_changed();

    let (snapshot, _) = rig.until(|_, _| true);
    assert_eq!(snapshot.ms_per_position, None);
}

#[test]
fn analise_que_termina_depois_da_mudanca_nao_traz_o_ritmo_antigo_de_volta() {
    let rig = Rig::new(1);
    let store = Store::open(&rig.db_path).unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    store.set_setting("analysis_pace", "18:2:2:600").unwrap();
    rig.queue.enqueue(&[1], true).unwrap();
    rig.wait_position();

    let mut settings = svc.get_settings().unwrap();
    settings.threads = 1;
    svc.save_settings(&settings).unwrap();
    rig.queue.settings_changed();
    rig.play_ok(POSITIONS);

    let (snapshot, _) = rig.until(|_, ended| ended.is_some());
    assert_eq!(snapshot.ms_per_position, None);
}

#[test]
#[ignore = "requer Stockfish instalado no ambiente (/usr/games/stockfish)"]
fn reanalise_com_stockfish_real_so_troca_a_analise_ao_concluir() {
    use chess_review_core::engine::{EngineOptions, UciEngine};
    use chess_review_core::service::Settings;

    const DEPTH: u32 = 12;
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("real.db");
    let store = Store::open(&db_path).unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    let with_engine = |path: &str| {
        svc.save_settings(&Settings {
            stockfish_path: path.to_string(),
            depth: DEPTH,
            threads: 1,
            hash_mb: 16,
            chesscom_user: "JogadorA".to_string(),
        })
        .unwrap();
    };
    svc.import_pgn(
        "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n\n1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. c3 Nf6 *\n",
    )
    .unwrap();
    let old = Analysis {
        score: Score::Cp(0),
        best_uci: "e2e4".to_string(),
        pv: vec![],
        depth: 1,
        second_score: None,
        second_uci: None,
    };
    let old = vec![old; 9];
    store.save_analysis(1, &old).unwrap();

    let (events_tx, events) = channel();
    let factory = Box::new(|settings: &Settings| {
        let options = EngineOptions {
            threads: settings.threads,
            hash_mb: settings.hash_mb,
            ..Default::default()
        };
        UciEngine::spawn(settings.stockfish_path.as_ref(), options)
            .map(|engine| Box::new(engine) as Box<dyn Engine>)
            .map_err(|e| e.to_string())
    });
    let queue = AnalysisQueue::start(db_path, factory, move |event| {
        let _ = events_tx.send(event);
    });
    let outcome = |cancel: bool| loop {
        match events.recv_timeout(LONG).expect("evento da fila real") {
            QueueEvent::Progress { done, .. } if cancel && done >= 2 => queue.cancel(1),
            QueueEvent::Changed { ended: Some(e), .. } => return e.outcome,
            _ => {}
        }
    };

    with_engine("/usr/games/stockfish");
    queue.reanalyse(1).unwrap();
    assert_eq!(outcome(true), Outcome::Cancelled);
    assert_eq!(store.get_analysis(1).unwrap().unwrap(), old);

    with_engine("/nao/existe/stockfish");
    queue.reanalyse(1).unwrap();
    assert!(matches!(outcome(false), Outcome::Failed { .. }));
    assert_eq!(store.get_analysis(1).unwrap().unwrap(), old);

    with_engine("/usr/games/stockfish");
    queue.reanalyse(1).unwrap();
    assert_eq!(outcome(false), Outcome::Finished);
    let new = store.get_analysis(1).unwrap().unwrap();
    assert!(new
        .iter()
        .all(|a| a.depth == DEPTH && a.second_score.is_some()));
}
