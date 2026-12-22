use chess_review_core::pgn::{parse_pgn, Color};

const SAMPLE: &str = include_str!("fixtures/sample-game.pgn");

#[test]
fn parses_headers_of_a_chesscom_pgn() {
    let games = parse_pgn(SAMPLE).unwrap();
    assert_eq!(games.len(), 1);
    let h = &games[0].headers;
    assert_eq!(h.white, "JogadorA");
    assert_eq!(h.black, "JogadorB");
    assert_eq!(h.white_elo, Some(1200));
    assert_eq!(h.black_elo, Some(1250));
    assert_eq!(h.result, "0-1");
    assert_eq!(
        h.link.as_deref(),
        Some("https://www.chess.com/game/live/00000000-0000-4000-8000-000000000001")
    );
    assert_eq!(h.eco.as_deref(), Some("C50"));
    assert_eq!(h.time_control.as_deref(), Some("600"));
    assert_eq!(h.date.as_deref(), Some("2026.12.05"));
}

#[test]
fn parses_moves_with_fen_uci_and_clock() {
    let g = &parse_pgn(SAMPLE).unwrap()[0];
    assert_eq!(g.moves.len(), 56); // 28 lances completos: a posição final é "w ... 29"
    let first = &g.moves[0];
    assert_eq!(
        (first.san.as_str(), first.uci.as_str(), first.color),
        ("e4", "e2e4", Color::White)
    );
    assert_eq!(
        first.fen_before,
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
    );
    assert_eq!(
        first.fen_after,
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"
    );
    assert_eq!(first.clock_ms, Some(597_200));
    assert_eq!(g.moves[1].color, Color::Black);
    assert_eq!(g.moves[1].clock_ms, Some(596_800));
    assert_eq!(g.moves[12].san, "a4"); // 7. a4
    assert_eq!(g.moves[9].clock_ms, Some(544_000)); // 5... g5, relógio sem décimos
}

#[test]
fn final_position_matches_current_position_header() {
    let g = &parse_pgn(SAMPLE).unwrap()[0];
    let last = g.moves.last().unwrap();
    assert_eq!(
        last.fen_after,
        "r1b3k1/1p4b1/p2P3p/q3Pnp1/P1PB4/2NQ3P/6P1/6K1 w - - 3 29"
    );
}

#[test]
fn illegal_move_is_a_clear_error() {
    let pgn = "[White \"a\"]\n[Black \"b\"]\n[Result \"*\"]\n\n1. e4 e5 2. Ke4 *\n";
    let err = parse_pgn(pgn).unwrap_err().to_string();
    assert!(err.contains("Ke4"), "{err}");
    assert!(err.contains("lance 2"), "{err}");
}

#[test]
fn missing_clock_gives_none_and_multiple_games_are_split() {
    let pgn = "[White \"a\"]\n[Black \"b\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n\n[White \"c\"]\n[Black \"d\"]\n[Result \"0-1\"]\n\n1. d4 d5 0-1\n";
    let games = parse_pgn(pgn).unwrap();
    assert_eq!(games.len(), 2);
    assert_eq!(games[0].moves[0].clock_ms, None);
    assert_eq!(games[1].headers.white, "c");
    assert_eq!(games[1].moves[1].san, "d5");
}

#[test]
fn text_without_games_is_an_error() {
    assert!(parse_pgn("   \n").is_err());
}
