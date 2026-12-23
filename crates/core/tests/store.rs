use chess_review_core::engine::{Analysis, Score};
use chess_review_core::store::{import_pgn, Store};

const SAMPLE: &str = include_str!("fixtures/sample-game.pgn");

fn an(cp: i32) -> Analysis {
    Analysis {
        score: Score::Cp(cp),
        best_uci: "e2e4".into(),
        pv: vec!["e2e4".into(), "e7e5".into()],
        depth: 18,
    }
}

#[test]
fn importing_the_same_pgn_twice_does_not_duplicate() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(import_pgn(&store, SAMPLE).unwrap().new_games, 1);
    assert_eq!(import_pgn(&store, SAMPLE).unwrap().new_games, 0);
    let games = store.list_games().unwrap();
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
    assert!(store.list_games().unwrap().is_empty());
}

#[test]
fn stored_game_can_be_read_back_as_pgn() {
    let store = Store::open_in_memory().unwrap();
    import_pgn(&store, SAMPLE).unwrap();
    let id = store.list_games().unwrap()[0].id;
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
    let id = store.list_games().unwrap()[0].id;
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
    assert!(store.list_games().unwrap()[0].analysed);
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
    assert_eq!(store.list_games().unwrap().len(), 1);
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
    assert_eq!(store.list_games().unwrap().len(), 2);

    // Só variantes/ilegíveis -> erro sem gravar nada
    let empty_store = Store::open_in_memory().unwrap();
    assert!(import_pgn(&empty_store, variant).is_err());
    assert!(empty_store.list_games().unwrap().is_empty());
}
