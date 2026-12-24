use chess_review_core::engine::{
    resolve_engine_path, Analysis, Engine, EngineError, EngineInfo, EngineOptions, Limit, Score,
    UciEngine,
};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// Cria um "motor" falso em shell que responde ao protocolo UCI; `on_go` é o corpo executado em `go`.
fn fake_engine(dir: &tempfile::TempDir, on_go: &str) -> PathBuf {
    let path = dir.path().join("fake-engine.sh");
    let script = format!(
        "#!/bin/sh\nwhile read line; do\n case \"$line\" in\n  uci) echo 'id name Fake'; echo uciok;;\n  isready) echo readyok;;\n  go*) {on_go};;\n  quit) exit 0;;\n esac\ndone\n"
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// Em testes paralelos, outro fork pode segurar o script aberto para escrita (ETXTBSY): tenta de novo.
fn spawn(path: &std::path::Path, o: EngineOptions) -> UciEngine {
    for _ in 0..50 {
        match UciEngine::spawn(path, o.clone()) {
            Err(EngineError::Spawn { source, .. }) if source.raw_os_error() == Some(26) => {
                std::thread::sleep(Duration::from_millis(20))
            }
            other => return other.unwrap(),
        }
    }
    panic!("script do motor falso ocupado");
}

fn opts() -> EngineOptions {
    EngineOptions {
        threads: 1,
        hash_mb: 16,
        multipv: 2,
        response_timeout: Duration::from_secs(5),
    }
}

#[test]
fn analyse_returns_last_score_best_move_and_pv() {
    let dir = tempfile::tempdir().unwrap();
    let path = fake_engine(
        &dir,
        "echo 'info depth 5 seldepth 6 multipv 1 score cp 10 nodes 100 pv e2e4 e7e5'; \
         echo 'info depth 18 seldepth 25 multipv 1 score cp 31 nodes 9000 pv d2d4 d7d5 c2c4'; \
         echo 'bestmove d2d4 ponder d7d5'",
    );
    let mut engine = spawn(&path, opts());
    let a = engine.analyse(START, Limit::Depth(18)).unwrap();
    assert_eq!(a.score, Score::Cp(31));
    assert_eq!(a.best_uci, "d2d4");
    assert_eq!(a.pv, vec!["d2d4", "d7d5", "c2c4"]);
    assert_eq!(a.depth, 18);
}

#[test]
fn mate_scores_and_bounds_are_handled() {
    let dir = tempfile::tempdir().unwrap();
    let path = fake_engine(
        &dir,
        "echo 'info depth 12 multipv 1 score cp 900 lowerbound pv a2a3'; \
         echo 'info depth 12 multipv 2 score cp -5 pv h2h3'; \
         echo 'info depth 12 multipv 1 score mate -3 pv g1h1'; \
         echo 'bestmove g1h1'",
    );
    let mut engine = spawn(&path, opts());
    let a = engine.analyse(START, Limit::MoveTimeMs(100)).unwrap();
    assert_eq!(a.score, Score::Mate(-3));
    assert_eq!(a.best_uci, "g1h1");
}

#[test]
fn position_without_legal_moves_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = fake_engine(
        &dir,
        "echo 'info depth 0 score mate 0'; echo 'bestmove (none)'",
    );
    let mut engine = spawn(&path, opts());
    let err = engine.analyse(START, Limit::Depth(5)).unwrap_err();
    assert!(matches!(err, EngineError::NoLegalMove), "{err}");
}

#[test]
fn missing_binary_is_a_clear_error() {
    let err = UciEngine::spawn(std::path::Path::new("/nao/existe/stockfish"), opts())
        .err()
        .unwrap();
    assert!(matches!(err, EngineError::Spawn { .. }));
    assert!(err.to_string().contains("/nao/existe/stockfish"), "{err}");
}

#[test]
fn engine_that_dies_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = fake_engine(&dir, "exit 1");
    let mut engine = spawn(&path, opts());
    let err = engine.analyse(START, Limit::Depth(5)).unwrap_err();
    assert!(matches!(err, EngineError::Died), "{err}");
}

#[test]
fn silent_engine_times_out() {
    let dir = tempfile::tempdir().unwrap();
    let path = fake_engine(&dir, "sleep 5");
    let o = EngineOptions {
        response_timeout: Duration::from_millis(300),
        ..opts()
    };
    let mut engine = spawn(&path, o);
    let err = engine.analyse(START, Limit::Depth(5)).unwrap_err();
    assert!(matches!(err, EngineError::Timeout), "{err}");
}

/// Roda só com `STOCKFISH_PATH=/usr/games/stockfish cargo test -- --ignored`.
#[test]
#[ignore]
fn real_stockfish_finds_mate_in_one() {
    let path = std::env::var("STOCKFISH_PATH").expect("defina STOCKFISH_PATH");
    let mut engine = UciEngine::spawn(std::path::Path::new(&path), opts()).unwrap();
    let a = engine.analyse(START, Limit::Depth(8)).unwrap();
    assert!(a.best_uci.len() >= 4);
    // mate do pastor em 1: Qxf7#
    let fen = "r1bqkbnr/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4";
    let a = engine.analyse(fen, Limit::Depth(10)).unwrap();
    assert_eq!(a.best_uci, "h5f7");
    assert_eq!(a.score, Score::Mate(1));
}

#[test]
fn probe_reads_id_name_and_author() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("probe-ok.sh");
    let script = "#!/bin/sh\nwhile read line; do\n case \"$line\" in\n  uci) echo 'id name Stockfish 19'; echo 'id author the Stockfish developers'; echo uciok;;\n  quit) exit 0;;\n esac\ndone\n";
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();

    let mut info = None;
    for _ in 0..50 {
        match UciEngine::probe(&path, Duration::from_secs(2)) {
            Err(EngineError::Spawn { source, .. }) if source.raw_os_error() == Some(26) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            other => {
                info = Some(other.unwrap());
                break;
            }
        }
    }
    assert_eq!(
        info.unwrap(),
        EngineInfo {
            name: "Stockfish 19".to_string(),
            author: "the Stockfish developers".to_string(),
        }
    );
}

#[test]
fn probe_returns_error_when_engine_dies_or_times_out() {
    let dir = tempfile::tempdir().unwrap();

    let dies_path = dir.path().join("probe-dies.sh");
    std::fs::write(&dies_path, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&dies_path, std::fs::Permissions::from_mode(0o755)).unwrap();

    let mut dies_err = None;
    for _ in 0..50 {
        match UciEngine::probe(&dies_path, Duration::from_secs(2)) {
            Err(EngineError::Spawn { source, .. }) if source.raw_os_error() == Some(26) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                dies_err = Some(e);
                break;
            }
            Ok(v) => panic!("esperava erro, obteve {v:?}"),
        }
    }
    assert!(matches!(dies_err.unwrap(), EngineError::Died));

    let slow_path = dir.path().join("probe-slow.sh");
    std::fs::write(&slow_path, "#!/bin/sh\nsleep 5\n").unwrap();
    std::fs::set_permissions(&slow_path, std::fs::Permissions::from_mode(0o755)).unwrap();

    let mut timeout_err = None;
    for _ in 0..50 {
        match UciEngine::probe(&slow_path, Duration::from_millis(200)) {
            Err(EngineError::Spawn { source, .. }) if source.raw_os_error() == Some(26) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                timeout_err = Some(e);
                break;
            }
            Ok(v) => panic!("esperava timeout, obteve {v:?}"),
        }
    }
    assert!(matches!(timeout_err.unwrap(), EngineError::Timeout));
}

#[test]
fn resolve_engine_path_respects_configured_and_candidate_order() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing");
    let first = dir.path().join("first-sf");
    let second = dir.path().join("second-sf");
    std::fs::write(&first, "").unwrap();
    std::fs::write(&second, "").unwrap();

    // Caminho configurado tem precedência mesmo quando candidatos existem
    let resolved_cfg =
        resolve_engine_path("  /custom/stockfish  ", &[first.clone(), second.clone()]);
    assert_eq!(resolved_cfg, Some(PathBuf::from("/custom/stockfish")));

    // Quando vazio, retorna o primeiro candidato existente na ordem
    let resolved_cand = resolve_engine_path("   ", &[missing, first.clone(), second]);
    assert_eq!(resolved_cand, Some(first));
}

#[test]
fn analyse_extracts_multipv_1_and_2_and_sends_setoption() {
    let dir = tempfile::tempdir().unwrap();
    let log_path = dir.path().join("uci.log");
    let path = dir.path().join("fake-mpv.sh");
    let script = format!(
        "#!/bin/sh\nwhile read line; do\n echo \"$line\" >> \"{}\"\n case \"$line\" in\n  uci) echo 'id name Fake'; echo uciok;;\n  isready) echo readyok;;\n  go*)\n   echo 'info depth 10 multipv 1 score cp 40 pv e2e4 e7e5';\n   echo 'info depth 10 multipv 2 score cp 10 pv d2d4 d7d5';\n   echo 'info depth 18 multipv 1 score cp 55 lowerbound pv c2c4';\n   echo 'info depth 18 multipv 2 score cp -20 upperbound pv g1f3';\n   echo 'info depth 18 multipv 1 score cp 45 pv e2e4 e7e5';\n   echo 'info depth 18 multipv 2 score cp 12 pv';\n   echo 'info depth 18 multipv 2 score cp 15 pv d2d4 d7d5';\n   echo 'bestmove e2e4';;\n  quit) exit 0;;\n esac\ndone\n",
        log_path.display()
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(EngineOptions::default().multipv, 2);

    let mut engine = spawn(&path, opts());
    let a = engine.analyse(START, Limit::Depth(18)).unwrap();
    assert_eq!(a.score, Score::Cp(45));
    assert_eq!(a.best_uci, "e2e4");
    assert_eq!(a.pv, vec!["e2e4", "e7e5"]);
    assert_eq!(a.depth, 18);
    assert_eq!(a.second_score, Some(Score::Cp(15)));
    assert_eq!(a.second_uci.as_deref(), Some("d2d4"));

    let sent = std::fs::read_to_string(&log_path).unwrap();
    assert!(sent.contains("setoption name MultiPV value 2"), "{sent}");
}

#[test]
fn analyse_leaves_second_line_none_when_only_one_legal_move() {
    let dir = tempfile::tempdir().unwrap();
    let path = fake_engine(
        &dir,
        "echo 'info depth 14 multipv 1 score cp 120 pv a7a8q'; echo 'bestmove a7a8q'",
    );
    let mut engine = spawn(&path, opts());
    let a = engine.analyse(START, Limit::Depth(14)).unwrap();
    assert_eq!(a.score, Score::Cp(120));
    assert_eq!(a.best_uci, "a7a8q");
    assert_eq!(a.second_score, None);
    assert_eq!(a.second_uci, None);
}

#[test]
fn analysis_deserializes_legacy_json_without_multipv_fields() {
    let legacy = r#"{"score":{"Cp":15},"best_uci":"e2e4","pv":["e2e4"],"depth":18}"#;
    let a: Analysis = serde_json::from_str(legacy).unwrap();
    assert_eq!(a.score, Score::Cp(15));
    assert_eq!(a.best_uci, "e2e4");
    assert_eq!(a.second_score, None);
    assert_eq!(a.second_uci, None);
    let serialized = serde_json::to_string(&a).unwrap();
    assert!(!serialized.contains("second_score"), "{serialized}");
    assert!(!serialized.contains("second_uci"), "{serialized}");
}
