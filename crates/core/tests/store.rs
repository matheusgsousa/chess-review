use chess_review_core::book::OpeningBook;
use chess_review_core::engine::{Analysis, Score};
use chess_review_core::service::{AnalysisStatus, AppService};
use chess_review_core::store::{import_pgn, Store};

const SAMPLE: &str = include_str!("fixtures/sample-game.pgn");

fn an(cp: i32) -> Analysis {
    Analysis {
        score: Score::Cp(cp),
        best_uci: "e2e4".into(),
        pv: vec!["e2e4".into(), "e7e5".into()],
        depth: 18,
        second_score: None,
        second_uci: None,
    }
}

#[test]
fn importing_the_same_pgn_twice_does_not_duplicate() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(import_pgn(&store, SAMPLE).unwrap().new_games, 1);
    assert_eq!(import_pgn(&store, SAMPLE).unwrap().new_games, 0);
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    let games = svc.list_games().unwrap();
    assert_eq!(games.len(), 1);
    assert_eq!(
        (games[0].white.as_str(), games[0].black.as_str()),
        ("JogadorA", "JogadorB")
    );
    assert_eq!(games[0].result, "0-1");
    assert_eq!(games[0].white_elo, Some(1200));
}

#[test]
fn pgn_without_link_is_still_deduplicated_by_content() {
    let store = Store::open_in_memory().unwrap();
    let pgn = "[White \"a\"]\n[Black \"b\"]\n[Result \"*\"]\n\n1. e4 e5 *\n";
    assert_eq!(import_pgn(&store, pgn).unwrap().new_games, 1);
    assert_eq!(import_pgn(&store, pgn).unwrap().new_games, 0);
}

#[test]
fn invalid_pgn_is_rejected_without_touching_the_store() {
    let store = Store::open_in_memory().unwrap();
    let bad = "[White \"a\"]\n[Black \"b\"]\n\n1. e4 e5 2. Ke4 *\n";
    assert!(import_pgn(&store, bad).is_err());
    let book = OpeningBook::empty();
    assert!(AppService::new(&store, &book)
        .list_games()
        .unwrap()
        .is_empty());
}

#[test]
fn stored_game_can_be_read_back_as_pgn() {
    let store = Store::open_in_memory().unwrap();
    import_pgn(&store, SAMPLE).unwrap();
    let book = OpeningBook::empty();
    let id = AppService::new(&store, &book).list_games().unwrap()[0].id;
    let pgn = store.game_pgn(id).unwrap().unwrap();
    assert!(
        chess_review_core::pgn::parse_pgn(&pgn).unwrap()[0]
            .moves
            .len()
            == 56
    );
    assert!(store.game_pgn(9999).unwrap().is_none());
}

#[test]
fn analysis_cache_roundtrip() {
    let store = Store::open_in_memory().unwrap();
    import_pgn(&store, SAMPLE).unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    let id = svc.list_games().unwrap()[0].id;
    assert!(store.get_analysis(id).unwrap().is_none());
    let evals = vec![
        an(10),
        an(-20),
        Analysis {
            score: Score::Mate(-2),
            ..an(0)
        },
    ];
    store.save_analysis(id, &evals).unwrap();
    assert_eq!(store.get_analysis(id).unwrap().unwrap(), evals);
    store.save_analysis(id, &evals[..1]).unwrap(); // substitui
    assert_eq!(store.get_analysis(id).unwrap().unwrap().len(), 1);
    assert_eq!(
        svc.list_games().unwrap()[0].analysis,
        AnalysisStatus::Partial { done: 1, total: 57 }
    );
}

#[test]
fn settings_roundtrip_and_persistence_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.db");
    {
        let store = Store::open(&path).unwrap();
        assert_eq!(store.get_setting("username").unwrap(), None);
        store.set_setting("username", "JogadorA").unwrap();
        store.set_setting("username", "JogadorA2").unwrap();
        import_pgn(&store, SAMPLE).unwrap();
    }
    let store = Store::open(&path).unwrap(); // migração idempotente
    assert_eq!(
        store.get_setting("username").unwrap().as_deref(),
        Some("JogadorA2")
    );
    let book = OpeningBook::empty();
    assert_eq!(
        AppService::new(&store, &book).list_games().unwrap().len(),
        1
    );
}

#[test]
fn import_pgn_skips_variants_and_unreadable_and_counts_them() {
    let store = Store::open_in_memory().unwrap();
    let good1 = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n";
    let variant = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Variant \"Chess960\"]\n\n1. e4 *\n";
    let bad = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n\n1. e4 e5 2. Ke4 *\n";
    let good2 = "[White \"JogadorB\"]\n[Black \"JogadorA\"]\n[Result \"0-1\"]\n\n1. d4 d5 0-1\n";

    let report = import_pgn(&store, &format!("{good1}\n{variant}\n{bad}\n{good2}")).unwrap();
    assert_eq!(report.new_games, 2);
    assert_eq!(report.total_games, 2);
    assert_eq!(report.skipped_variants, 1);
    assert_eq!(report.skipped_unreadable, 1);
    let book = OpeningBook::empty();
    assert_eq!(
        AppService::new(&store, &book).list_games().unwrap().len(),
        2
    );

    // Só variantes/ilegíveis -> erro sem gravar nada
    let empty_store = Store::open_in_memory().unwrap();
    assert!(import_pgn(&empty_store, variant).is_err());
    assert!(AppService::new(&empty_store, &book)
        .list_games()
        .unwrap()
        .is_empty());
}

#[test]
fn migration_2_cleans_nonstandard_fen_analyses_and_triggers_clear_summaries() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("v030.db");

    // Simula um banco da 0.3.0 (user_version = 1) com 3 partidas analisadas.
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE games (
                id INTEGER PRIMARY KEY,
                key TEXT NOT NULL UNIQUE,
                white TEXT NOT NULL, black TEXT NOT NULL,
                white_elo INTEGER, black_elo INTEGER,
                result TEXT NOT NULL, date TEXT, link TEXT, time_control TEXT,
                pgn TEXT NOT NULL
             );
             CREATE TABLE analyses (
                game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
                evals_json TEXT NOT NULL
             );
             CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             PRAGMA user_version = 1;",
        )
        .unwrap();

        let eval_json = serde_json::to_string(&vec![an(10)]).unwrap();
        conn.execute(
            "INSERT INTO games (id, key, white, black, result, pgn) VALUES
             (1, 'k1', 'JogadorA', 'JogadorB', '*', '1. e4 e5 *'),
             (2, 'k2', 'JogadorA', 'JogadorB', '*', '[FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1\"]\n1. e4 *'),
             (3, 'k3', 'JogadorA', 'JogadorB', '*', '[FEN \"4k3/8/8/8/8/8/4P3/4K3 w - - 0 1\"]\n1. e4 *')",
            [],
        )
        .unwrap();
        for id in [1, 2, 3] {
            conn.execute(
                "INSERT INTO analyses (game_id, evals_json) VALUES (?1, ?2)",
                rusqlite::params![id, eval_json],
            )
            .unwrap();
        }
    }

    let store = Store::open(&db_path).unwrap();
    assert!(store.get_analysis(1).unwrap().is_some());
    assert!(store.get_analysis(2).unwrap().is_some());
    assert!(store.get_analysis(3).unwrap().is_none());
    let book = OpeningBook::empty();
    assert_eq!(
        AppService::new(&store, &book).list_games().unwrap().len(),
        3
    );

    // Gatilhos de INSERT e UPDATE em analyses apagam game_summaries da partida.
    let conn = rusqlite::Connection::open(&db_path).unwrap();
    let insert_summary = |id: i64| {
        conn.execute(
            "INSERT OR REPLACE INTO game_summaries (game_id, version, ply_count, analysed_positions) VALUES (?1, 1, 2, 1)",
            [id],
        )
        .unwrap();
    };
    let count_summary = |id: i64| -> i64 {
        conn.query_row(
            "SELECT COUNT(*) FROM game_summaries WHERE game_id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap()
    };

    insert_summary(3);
    assert_eq!(count_summary(3), 1);
    store.save_analysis(3, &[an(5)]).unwrap(); // INSERT trigger
    assert_eq!(count_summary(3), 0);

    insert_summary(3);
    assert_eq!(count_summary(3), 1);
    store.save_analysis(3, &[an(15)]).unwrap(); // UPDATE trigger
    assert_eq!(count_summary(3), 0);
}

fn create_v1_db(path: &std::path::Path, num_games: usize) {
    let mut conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE games (
            id INTEGER PRIMARY KEY, key TEXT NOT NULL UNIQUE,
            white TEXT NOT NULL, black TEXT NOT NULL,
            white_elo INTEGER, black_elo INTEGER,
            result TEXT NOT NULL, date TEXT, link TEXT, time_control TEXT,
            pgn TEXT NOT NULL
         );
         CREATE TABLE analyses (
            game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
            evals_json TEXT NOT NULL
         );
         CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         PRAGMA user_version = 1;",
    )
    .unwrap();
    if num_games > 0 {
        let eval_json = serde_json::to_string(&vec![an(10)]).unwrap();
        let tx = conn.transaction().unwrap();
        for i in 0..num_games {
            tx.execute(
                "INSERT INTO games (key, white, black, result, date, pgn)
                 VALUES (?1, 'JogadorA', 'JogadorB', '1-0', '2026.12.01', ?2)",
                rusqlite::params![format!("k{i}"), SAMPLE],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO analyses VALUES (?1, ?2)",
                rusqlite::params![i as i64 + 1, eval_json],
            )
            .unwrap();
        }
        tx.commit().unwrap();
    }
}

#[test]
fn concurrent_open_with_barrier_on_v1_and_new_db_succeeds() {
    use std::sync::{Arc, Barrier};

    for (label, setup_v1, num_games) in [
        ("new_db", false, 0usize),
        ("v1_empty", true, 0usize),
        ("v1_populated", true, 100usize),
    ] {
        for round in 0..10 {
            let dir = tempfile::tempdir().unwrap();
            let db_path = dir.path().join("chess-review.db");
            if setup_v1 {
                create_v1_db(&db_path, num_games);
            }

            let threads = 4;
            let barrier = Arc::new(Barrier::new(threads));
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    let p = db_path.clone();
                    let b = barrier.clone();
                    std::thread::spawn(move || {
                        b.wait();
                        Store::open(&p).map(|_| ())
                    })
                })
                .collect();

            for h in handles {
                h.join()
                    .unwrap()
                    .unwrap_or_else(|e| panic!("{label} round {round} failed: {e}"));
            }
        }
    }
}

#[test]
fn staggered_open_on_v1_db_succeeds() {
    for ms in [0u64, 2, 5, 10] {
        for round in 0..10 {
            let dir = tempfile::tempdir().unwrap();
            let db_path = dir.path().join("chess-review.db");
            create_v1_db(&db_path, 50);

            let p2 = db_path.clone();
            let h = std::thread::spawn(move || Store::open(&p2).map(|_| ()));
            if ms > 0 {
                std::thread::sleep(std::time::Duration::from_millis(ms));
            }
            let r1 = Store::open(&db_path).map(|_| ());
            let r2 = h.join().unwrap();
            r1.unwrap_or_else(|e| panic!("stagger {ms}ms round {round} main failed: {e}"));
            r2.unwrap_or_else(|e| panic!("stagger {ms}ms round {round} spawned failed: {e}"));
        }
    }
}

#[test]
fn list_game_summaries_does_not_drop_games_when_summary_deleted_by_trigger() {
    let store = Store::open_in_memory().unwrap();
    import_pgn(&store, SAMPLE).unwrap();
    let book = OpeningBook::empty();
    let id = AppService::new(&store, &book).list_games().unwrap()[0].id;
    store.save_analysis(id, &[an(10)]).unwrap();
    assert_eq!(store.list_game_summaries().unwrap().len(), 1);
}

#[test]
fn concurrent_list_games_with_save_analysis_never_omits_games() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("chess-review.db");
    create_v1_db(&db_path, 30);
    drop(Store::open(&db_path).unwrap());

    let stop = Arc::new(AtomicBool::new(false));
    let p2 = db_path.clone();
    let st2 = stop.clone();
    let writer = std::thread::spawn(move || {
        let s = Store::open(&p2).unwrap();
        let mut i = 0i64;
        while !st2.load(Ordering::Relaxed) {
            let _ = s.save_analysis(1 + (i % 30), &[an(10)]);
            i += 1;
        }
    });

    let store = Store::open(&db_path).unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    for _ in 0..80 {
        let rows = svc.list_games().unwrap();
        assert_eq!(
            rows.len(),
            30,
            "list_games omitted games during concurrent save_analysis"
        );
    }
    stop.store(true, Ordering::Relaxed);
    writer.join().unwrap();
}

#[test]
fn list_game_summaries_orders_unknown_dates_after_known_dates() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    for d in ["2026.12.20", "????.??.??", "2020.01.01"] {
        svc.import_pgn(&format!(
            "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Date \"{d}\"]\n\n1. e4 *\n"
        ))
        .unwrap();
    }
    let dates: Vec<String> = svc
        .list_games()
        .unwrap()
        .into_iter()
        .map(|g| g.date.unwrap_or_default())
        .collect();
    assert_eq!(dates, vec!["2026.12.20", "2020.01.01", "????.??.??"]);
}

#[test]
fn migration_3_adds_move_counts_and_recalculates_from_v2() {
    use chess_review_core::service::SUMMARY_VERSION;

    assert_eq!(SUMMARY_VERSION, 5);

    // Banco vazio abre em user_version == 4.
    let dir = tempfile::tempdir().unwrap();
    let empty_path = dir.path().join("empty.db");
    drop(Store::open(&empty_path).unwrap());
    let empty_conn = rusqlite::Connection::open(&empty_path).unwrap();
    let v_empty: u32 = empty_conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v_empty, 4);

    // Banco user_version == 2 com games, analyses e game_summaries (version = 2).
    let v2_path = dir.path().join("v2.db");
    {
        let conn = rusqlite::Connection::open(&v2_path).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE games (
                id INTEGER PRIMARY KEY, key TEXT NOT NULL UNIQUE,
                white TEXT NOT NULL, black TEXT NOT NULL,
                white_elo INTEGER, black_elo INTEGER,
                result TEXT NOT NULL, date TEXT, link TEXT, time_control TEXT,
                pgn TEXT NOT NULL
             );
             CREATE TABLE analyses (
                game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
                evals_json TEXT NOT NULL
             );
             CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE game_summaries (
                game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
                version INTEGER NOT NULL,
                ply_count INTEGER,
                eco TEXT,
                opening TEXT,
                analysed_positions INTEGER NOT NULL,
                accuracy_white REAL,
                accuracy_black REAL,
                CHECK ((eco IS NULL) = (opening IS NULL)),
                CHECK ((accuracy_white IS NULL) = (accuracy_black IS NULL))
             );
             CREATE TRIGGER analyses_inserted AFTER INSERT ON analyses BEGIN
                DELETE FROM game_summaries WHERE game_id = NEW.game_id;
             END;
             CREATE TRIGGER analyses_updated AFTER UPDATE ON analyses BEGIN
                DELETE FROM game_summaries WHERE game_id = NEW.game_id;
             END;
             CREATE TABLE sync_months (
                username TEXT NOT NULL,
                month TEXT NOT NULL
                    CHECK (month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND substr(month, 6) BETWEEN '01' AND '12'),
                synced_at INTEGER NOT NULL,
                PRIMARY KEY (username, month)
             );
             PRAGMA user_version = 2;",
        )
        .unwrap();

        let pgn = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n[Date \"2026.12.10\"]\n\n1. e4 e5 *\n";
        conn.execute(
            "INSERT INTO games (id, key, white, black, result, date, pgn) VALUES (1, 'k1', 'JogadorA', 'JogadorB', '1-0', '2026.12.10', ?1)",
            [pgn],
        )
        .unwrap();
        // 2 meios-lances => 3 posições avaliadas (0 cp em todas => ambos Best).
        let evals_json = serde_json::to_string(&vec![an(0), an(0), an(0)]).unwrap();
        conn.execute(
            "INSERT INTO analyses (game_id, evals_json) VALUES (1, ?1)",
            [&evals_json],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO game_summaries (game_id, version, ply_count, analysed_positions, accuracy_white, accuracy_black)
             VALUES (1, 2, 2, 3, 95.0, 95.0)",
            [],
        )
        .unwrap();
    }

    let store = Store::open(&v2_path).unwrap();
    let conn = rusqlite::Connection::open(&v2_path).unwrap();
    let v_migrated: u32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v_migrated, 4);

    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    let games = svc.list_games().unwrap();
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].id, 1);

    let rows = store.list_game_summaries().unwrap();
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    // 1 lance das brancas (Best) e 1 lance das pretas (Best), pois OpeningBook está vazio e perda é 0.
    assert_eq!(row.white_best, Some(1));
    assert_eq!(row.black_best, Some(1));
    assert_eq!(row.white_book, Some(0));
    assert_eq!(row.black_blunder, Some(0));

    // INSERT/SELECT nominais no estilo 0.4.0 continuam funcionando.
    conn.execute(
        "INSERT OR REPLACE INTO game_summaries (game_id, version, ply_count, analysed_positions, accuracy_white, accuracy_black)
         VALUES (1, 2, 2, 3, 90.0, 90.0)",
        [],
    )
    .unwrap();
    let (ver, ply): (u32, Option<u32>) = conn
        .query_row(
            "SELECT version, ply_count FROM game_summaries WHERE game_id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(ver, 2);
    assert_eq!(ply, Some(2));

    // Gatilhos continuam apagando game_summaries ao inserir/atualizar analyses.
    store.save_analysis(1, &[an(10), an(10), an(10)]).unwrap();
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM game_summaries WHERE game_id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn migration_4_adds_special_counts_and_analyses_deleted_trigger() {
    let dir = tempfile::tempdir().unwrap();
    let empty_path = dir.path().join("empty_v4.db");
    drop(Store::open(&empty_path).unwrap());
    let empty_conn = rusqlite::Connection::open(&empty_path).unwrap();
    let v_empty: u32 = empty_conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v_empty, 4);

    // Banco user_version == 3 (0.5.0) com games, analyses e game_summaries.
    let v3_path = dir.path().join("v3.db");
    {
        let conn = rusqlite::Connection::open(&v3_path).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE games (
                id INTEGER PRIMARY KEY, key TEXT NOT NULL UNIQUE,
                white TEXT NOT NULL, black TEXT NOT NULL,
                white_elo INTEGER, black_elo INTEGER,
                result TEXT NOT NULL, date TEXT, link TEXT, time_control TEXT,
                pgn TEXT NOT NULL
             );
             CREATE TABLE analyses (
                game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
                evals_json TEXT NOT NULL
             );
             CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE game_summaries (
                game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
                version INTEGER NOT NULL,
                ply_count INTEGER,
                eco TEXT,
                opening TEXT,
                analysed_positions INTEGER NOT NULL,
                accuracy_white REAL,
                accuracy_black REAL,
                white_book INTEGER,
                white_best INTEGER,
                white_excellent INTEGER,
                white_good INTEGER,
                white_inaccuracy INTEGER,
                white_mistake INTEGER,
                white_blunder INTEGER,
                black_book INTEGER,
                black_best INTEGER,
                black_excellent INTEGER,
                black_good INTEGER,
                black_inaccuracy INTEGER,
                black_mistake INTEGER,
                black_blunder INTEGER,
                CHECK ((eco IS NULL) = (opening IS NULL)),
                CHECK ((accuracy_white IS NULL) = (accuracy_black IS NULL))
             );
             CREATE TRIGGER analyses_inserted AFTER INSERT ON analyses BEGIN
                DELETE FROM game_summaries WHERE game_id = NEW.game_id;
             END;
             CREATE TRIGGER analyses_updated AFTER UPDATE ON analyses BEGIN
                DELETE FROM game_summaries WHERE game_id = NEW.game_id;
             END;
             CREATE TABLE sync_months (
                username TEXT NOT NULL,
                month TEXT NOT NULL
                    CHECK (month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND substr(month, 6) BETWEEN '01' AND '12'),
                synced_at INTEGER NOT NULL,
                PRIMARY KEY (username, month)
             );
             PRAGMA user_version = 3;",
        )
        .unwrap();

        let pgn = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n[Date \"2026.12.10\"]\n\n1. e4 e5 *\n";
        conn.execute(
            "INSERT INTO games (id, key, white, black, result, date, pgn) VALUES (1, 'k1', 'JogadorA', 'JogadorB', '1-0', '2026.12.10', ?1)",
            [pgn],
        )
        .unwrap();
        let evals_json = serde_json::to_string(&vec![an(0), an(0), an(0)]).unwrap();
        conn.execute(
            "INSERT INTO analyses (game_id, evals_json) VALUES (1, ?1)",
            [&evals_json],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO game_summaries (game_id, version, ply_count, analysed_positions, accuracy_white, accuracy_black, white_best, black_best)
             VALUES (1, 3, 2, 3, 100.0, 100.0, 1, 1)",
            [],
        )
        .unwrap();
    }

    let store = Store::open(&v3_path).unwrap();
    let conn = rusqlite::Connection::open(&v3_path).unwrap();
    let v_migrated: u32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v_migrated, 4);

    // Dados preservados e novas colunas NULL antes de recalcular.
    let rows = store.list_game_summaries().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].white_best, Some(1));
    assert_eq!(rows[0].white_brilliant, None);
    assert_eq!(rows[0].black_miss, None);

    // INSERT/SELECT nominais da 0.5.0 continuam compatíveis.
    conn.execute(
        "INSERT OR REPLACE INTO game_summaries
            (game_id, version, ply_count, analysed_positions, accuracy_white, accuracy_black,
             white_book, white_best, white_excellent, white_good, white_inaccuracy, white_mistake, white_blunder,
             black_book, black_best, black_excellent, black_good, black_inaccuracy, black_mistake, black_blunder)
         VALUES (1, 3, 2, 3, 95.0, 95.0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0)",
        [],
    )
    .unwrap();
    let (ver, wb): (u32, Option<u32>) = conn
        .query_row(
            "SELECT version, white_best FROM game_summaries WHERE game_id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(ver, 3);
    assert_eq!(wb, Some(1));

    // Apagar de analyses dispara analyses_deleted, limpando game_summaries.
    conn.execute("DELETE FROM analyses WHERE game_id = 1", [])
        .unwrap();
    assert!(store.get_analysis(1).unwrap().is_none());
    let summary_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM game_summaries WHERE game_id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(summary_count, 0);
}
