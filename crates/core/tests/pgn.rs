use chess_review_core::pgn::{parse_pgn, read_games, Color, PgnError};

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
    assert!(read_games("   \n").is_empty());
}

#[test]
fn custom_fen_sets_initial_fen_and_parses_moves_from_that_position() {
    let fen = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
    let pgn = format!(
        "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"*\"]\n[SetUp \"1\"]\n[FEN \"{fen}\"]\n\n2. Nf3 Nc6 *\n"
    );
    let g = &parse_pgn(&pgn).unwrap()[0];
    assert_eq!(g.initial_fen, fen);
    assert_eq!(g.moves.len(), 2);
    assert_eq!(g.moves[0].san, "Nf3");
    assert_eq!(g.moves[0].color, Color::White);
    assert_eq!(g.moves[0].fen_before, fen);
}

#[test]
fn black_to_move_in_fen_and_empty_movetext() {
    let fen = "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1";
    let pgn = format!(
        "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"*\"]\n[FEN \"{fen}\"]\n\n*\n"
    );
    let g = &parse_pgn(&pgn).unwrap()[0];
    assert_eq!(g.initial_fen, fen);
    assert!(g.moves.is_empty());

    let pgn_move = format!("[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"*\"]\n[FEN \"{fen}\"]\n\n1... Kd7 *\n");
    let g2 = &parse_pgn(&pgn_move).unwrap()[0];
    assert_eq!(g2.moves[0].color, Color::Black);
    assert_eq!(g2.moves[0].san, "Kd7");
}

#[test]
fn invalid_fen_and_variants_are_reported_and_read_games_isolates_failures() {
    let good = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n";
    let bad_fen = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[FEN \"not a fen\"]\n\n1. e4 *\n";
    let variant_tag = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Variant \"Chess960\"]\n[FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1\"]\n\n1. e4 *\n";
    let xf_castling = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/1NBQKBN1 w KQkq - 0 1\"]\n\n1. e4 *\n";
    let allowed_variant = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Variant \"From Position\"]\n[FEN \"rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2\"]\n\n2. Nf3 *\n";

    let combined = format!("{good}\n{bad_fen}\n{variant_tag}\n{xf_castling}\n{allowed_variant}");
    let raw = read_games(&combined);
    assert_eq!(raw.len(), 5);
    assert!(raw[0].game.is_ok());
    assert!(matches!(raw[1].game, Err(PgnError::InvalidFen { game: 2 })));
    assert!(matches!(
        raw[2].game,
        Err(PgnError::UnsupportedVariant { game: 3, .. })
    ));
    assert!(matches!(
        raw[3].game,
        Err(PgnError::UnsupportedVariant { game: 4, .. })
    ));
    assert!(raw[4].game.is_ok());
}

#[test]
fn strips_utf8_bom_and_preserves_multiline_brace_and_semicolon_comments() {
    let pgn = "\u{feff}[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n\n\
               1. e4 { comentario\n[%clk 0:01:00]\nfim } e5 ; bom lance\n2. Nf3 Nc6 1-0\n";
    let games = parse_pgn(pgn).unwrap();
    assert_eq!(games.len(), 1);
    let sans: Vec<&str> = games[0].moves.iter().map(|m| m.san.as_str()).collect();
    assert_eq!(sans, vec!["e4", "e5", "Nf3", "Nc6"]);
}

#[test]
fn parses_digit_castling_and_en_passant_in_fen() {
    let castling = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n\n\
                    1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. 0-0 1-0\n";
    let g = &parse_pgn(castling).unwrap()[0];
    assert_eq!(g.moves.last().unwrap().uci, "e1g1");

    let valid_ep = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n\
                    [FEN \"rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1\"]\n\n1... e5 1-0\n";
    assert!(parse_pgn(valid_ep).is_ok());

    let invalid_ep = "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n\
                      [FEN \"rnbqkbnr/pppppppp/8/8/8/4P3/PPPP1PPP/RNBQKBNR b KQkq e3 0 1\"]\n\n1... e5 1-0\n";
    assert!(matches!(
        parse_pgn(invalid_ep),
        Err(PgnError::InvalidFen { game: 1 })
    ));
}

#[test]
fn comentario_sem_fecho_nao_engole_as_partidas_seguintes() {
    let pgn = "[White \"JogadorA\"]\n\n1. e4 {sem fecho\n\n\
               [White \"JogadorB\"]\n\n1. d4 {[%clk 0:01:00]} d5 *\n\n\
               [White \"JogadorC\"]\n\n1. c4 *\n";
    let games = parse_pgn(pgn).unwrap();
    let whites: Vec<&str> = games.iter().map(|g| g.headers.white.as_str()).collect();
    assert_eq!(whites, ["JogadorA", "JogadorB", "JogadorC"]);
    let plies: Vec<usize> = games.iter().map(|g| g.moves.len()).collect();
    assert_eq!(plies, [1, 2, 1]);
}

#[test]
fn cabecalho_dentro_de_comentario_fechado_nao_comeca_outra_partida() {
    let pgn = "[White \"JogadorA\"]\n\n1. e4 {copiado:\n\n[White \"JogadorB\"]\n\n1. d4} e5 {[%clk 0:01:00]} *\n";
    let games = parse_pgn(pgn).unwrap();
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].headers.white, "JogadorA");
    assert_eq!(games[0].moves.len(), 2);
}
