use chess_review_core::book::OpeningBook;
use chess_review_core::chesscom::{ChessComSource, RemoteGame, SyncError};
use chess_review_core::engine::{Analysis, Engine, EngineError, Limit, Score};
use chess_review_core::service::{AppService, ServiceError, Settings};
use chess_review_core::store::Store;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const SAMPLE_PGN: &str = r#"[Event "Live Chess"]
[Site "Chess.com"]
[Date "2026.12.20"]
[White "JogadorA"]
[Black "Adversario"]
[Result "1-0"]
[WhiteElo "1500"]
[BlackElo "1490"]
[TimeControl "600"]
[Link "https://www.chess.com/game/live/123456"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 1-0
"#;

struct FakeSource {
    games: Result<Vec<RemoteGame>, String>,
}

impl ChessComSource for FakeSource {
    fn games(&self, _user: &str, year: u16, month: u8) -> Result<Vec<RemoteGame>, SyncError> {
        match &self.games {
            Ok(list) => {
                if (year, month) == (2026, 12) {
                    Ok(list.clone())
                } else {
                    Ok(Vec::new())
                }
            }
            Err(msg) => Err(SyncError::Network(msg.clone())),
        }
    }
}

#[test]
fn settings_defaults_and_validation() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);

    let defaults = svc.get_settings().unwrap();
    assert_eq!(
        defaults,
        Settings {
            stockfish_path: String::new(),
            depth: 18,
            threads: 2,
            hash_mb: 128,
            chesscom_user: String::new(),
        }
    );

    let custom = Settings {
        stockfish_path: "/usr/games/stockfish".to_string(),
        depth: 20,
        threads: 4,
        hash_mb: 256,
        chesscom_user: "OutraConta".to_string(),
    };
    svc.save_settings(&custom).unwrap();
    assert_eq!(svc.get_settings().unwrap(), custom);

    let bad_depth = Settings {
        depth: 0,
        ..custom.clone()
    };
    assert!(matches!(
        svc.save_settings(&bad_depth),
        Err(ServiceError::InvalidSettings(_))
    ));

    // Usuário vazio é válido: quem só importa PGN também pode mudar o motor.
    let no_user = Settings {
        chesscom_user: "   ".to_string(),
        ..custom.clone()
    };
    svc.save_settings(&no_user).unwrap();
    assert_eq!(
        svc.get_settings().unwrap(),
        Settings {
            chesscom_user: String::new(),
            ..custom.clone()
        }
    );

    // Limites válidos de threads (1..=64) e hash_mb (16..=4096)
    let min_bounds = Settings {
        threads: 1,
        hash_mb: 16,
        ..custom.clone()
    };
    svc.save_settings(&min_bounds).unwrap();
    assert_eq!(svc.get_settings().unwrap(), min_bounds);

    let max_bounds = Settings {
        threads: 64,
        hash_mb: 4096,
        ..custom.clone()
    };
    svc.save_settings(&max_bounds).unwrap();
    assert_eq!(svc.get_settings().unwrap(), max_bounds);

    for (threads, hash_mb) in [(0, 128), (65, 128), (2, 15), (2, 4097)] {
        let invalid = Settings {
            threads,
            hash_mb,
            ..custom.clone()
        };
        assert!(
            matches!(
                svc.save_settings(&invalid),
                Err(ServiceError::InvalidSettings(_))
            ),
            "esperava InvalidSettings para threads={threads}, hash_mb={hash_mb}"
        );
    }
}

#[test]
fn import_pgn_sync_games_and_list_games() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);

    // PGN inválido é rejeitado sem gravar
    assert!(svc.import_pgn("nao eh pgn valido").is_err());
    assert!(svc.list_games().unwrap().is_empty());

    // PGN válido importa e deduplica
    let r1 = svc.import_pgn(SAMPLE_PGN).unwrap();
    assert_eq!(r1.new_games, 1);
    assert_eq!(r1.total_games, 1);
    let r2 = svc.import_pgn(SAMPLE_PGN).unwrap();
    assert_eq!(r2.new_games, 0);

    // sync_games usa chesscom_user configurado e propaga erro de rede
    svc.save_settings(&Settings {
        chesscom_user: "JogadorA".to_string(),
        ..Settings::default()
    })
    .unwrap();
    let ok_src = FakeSource {
        games: Ok(vec![RemoteGame {
            url: "https://www.chess.com/game/live/999999".to_string(),
            pgn: SAMPLE_PGN.replace("123456", "999999"),
            end_time: 1700000000,
        }]),
    };
    let synced = svc.sync_games(&ok_src, (2026, 12)).unwrap();
    assert_eq!(synced.new_games, 1);
    assert_eq!(svc.list_games().unwrap().len(), 2);

    let err_src = FakeSource {
        games: Err("sem conexão".to_string()),
    };
    assert!(matches!(
        svc.sync_games(&err_src, (2026, 12)),
        Err(ServiceError::Sync(_))
    ));
}

struct UnreachableSource;

impl ChessComSource for UnreachableSource {
    fn games(&self, user: &str, _: u16, _: u8) -> Result<Vec<RemoteGame>, SyncError> {
        panic!("a rede não deve ser consultada sem usuário (recebido: {user:?})");
    }
}

#[test]
fn sync_without_user_asks_for_it_without_touching_the_network() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);

    let err = svc
        .sync_games(&UnreachableSource, (2026, 12))
        .unwrap_err()
        .to_string();
    assert!(err.contains("usuário do chess.com"), "{err}");
    assert!(err.contains("Configurações"), "{err}");
}

struct FakeEngine {
    calls: usize,
    fail_on_call: Option<usize>,
    cancel_after_call: Option<(usize, Arc<AtomicBool>)>,
}

impl FakeEngine {
    fn ok() -> Self {
        Self {
            calls: 0,
            fail_on_call: None,
            cancel_after_call: None,
        }
    }
}

impl Engine for FakeEngine {
    fn analyse(&mut self, _fen: &str, limit: Limit) -> Result<Analysis, EngineError> {
        self.calls += 1;
        if self.fail_on_call == Some(self.calls) {
            return Err(EngineError::Died);
        }
        if let Some((n, flag)) = &self.cancel_after_call {
            if self.calls == *n {
                flag.store(true, Ordering::Relaxed);
            }
        }
        let depth = match limit {
            Limit::Depth(d) => d,
            Limit::MoveTimeMs(_) => 1,
        };
        Ok(Analysis {
            score: Score::Cp(20),
            best_uci: "e2e4".to_string(),
            pv: vec!["e2e4".to_string()],
            depth,
        })
    }
}

#[test]
fn get_review_not_found_and_unanalysed() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);

    assert!(matches!(
        svc.get_review(999),
        Err(ServiceError::NotFound(999))
    ));

    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;
    let review = svc.get_review(id).unwrap();
    assert!(!review.analysed);
    assert_eq!(review.plies.len(), 5);
    assert!(review.plies.iter().all(|p| p.review.is_none()));
    assert!(review.accuracy_white.is_none());
}

#[test]
fn analyse_game_caches_and_reports_progress() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;

    let mut engine = FakeEngine::ok();
    let mut progress = Vec::new();
    let cancel = Arc::new(AtomicBool::new(false));
    let payload = svc
        .analyse_game(id, &mut engine, cancel.clone(), |done, total| {
            progress.push((done, total));
        })
        .unwrap();

    assert!(payload.analysed);
    assert_eq!(engine.calls, 6); // 5 lances + 1 posição final
    assert_eq!(
        progress,
        vec![(1, 6), (2, 6), (3, 6), (4, 6), (5, 6), (6, 6)]
    );
    assert!(payload.accuracy_white.is_some());
    assert!(payload.plies.iter().all(|p| p.review.is_some()));

    // Segunda chamada usa o cache sem invocar o motor
    let payload2 = svc
        .analyse_game(id, &mut engine, cancel, |_, _| {
            panic!("não deve reportar progresso do cache")
        })
        .unwrap();
    assert_eq!(engine.calls, 6);
    assert_eq!(payload, payload2);
}

#[test]
fn analyse_game_cancellation_preserves_partial_evals() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;

    let cancel = Arc::new(AtomicBool::new(false));
    let mut engine = FakeEngine {
        calls: 0,
        fail_on_call: None,
        cancel_after_call: Some((2, cancel.clone())),
    };
    let res = svc.analyse_game(id, &mut engine, cancel, |_, _| {});
    assert!(matches!(res, Err(ServiceError::Cancelled)));
    assert_eq!(engine.calls, 2);

    let partial = store.get_analysis(id).unwrap().unwrap();
    assert_eq!(partial.len(), 2);
}

#[test]
fn analyse_game_propagates_engine_error() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;

    let mut engine = FakeEngine {
        calls: 0,
        fail_on_call: Some(2),
        cancel_after_call: None,
    };
    let res = svc.analyse_game(id, &mut engine, Arc::new(AtomicBool::new(false)), |_, _| {});
    assert!(matches!(res, Err(ServiceError::Engine(EngineError::Died))));
}
