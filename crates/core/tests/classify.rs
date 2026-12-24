use chess_review_core::book::OpeningBook;
use chess_review_core::classify::{classify, MoveClass};
use chess_review_core::engine::{Analysis, Score};
use chess_review_core::pgn::parse_pgn;

fn an(cp: i32, best: &str) -> Analysis {
    Analysis {
        score: Score::Cp(cp),
        best_uci: best.into(),
        pv: vec![best.into()],
        depth: 18,
        second_score: None,
        second_uci: None,
    }
}
fn game(movetext: &str) -> chess_review_core::pgn::Game {
    parse_pgn(&format!("[White \"a\"]\n[Black \"b\"]\n\n{movetext}\n"))
        .unwrap()
        .remove(0)
}

/// 1. e4 com melhor lance do motor "d2d4": a perda vem só do cp do oponente após o lance.
fn white_move_class(opp_cp_after: i32) -> MoveClass {
    let g = game("1. e4 *");
    let evals = [an(0, "d2d4"), an(opp_cp_after, "e7e5")];
    classify(&g, &evals, &OpeningBook::empty()).unwrap().plies[0].class
}

#[test]
fn move_equal_to_engine_best_is_best() {
    let g = game("1. e4 *");
    let evals = [an(30, "e2e4"), an(-30, "e7e5")];
    let r = classify(&g, &evals, &OpeningBook::empty()).unwrap();
    assert_eq!(r.plies[0].class, MoveClass::Best);
}

#[test]
fn expected_points_thresholds() {
    assert_eq!(white_move_class(7), MoveClass::Excellent);
    assert_eq!(white_move_class(30), MoveClass::Good);
    assert_eq!(white_move_class(60), MoveClass::Inaccuracy);
    assert_eq!(white_move_class(100), MoveClass::Mistake);
    assert_eq!(white_move_class(200), MoveClass::Blunder);
}

#[test]
fn throwing_away_a_mate_is_a_blunder() {
    let g = game("1. e4 *");
    let evals = [
        Analysis {
            score: Score::Mate(3),
            best_uci: "d2d4".into(),
            pv: vec![],
            depth: 18,
            second_score: None,
            second_uci: None,
        },
        an(500, "e7e5"),
    ];
    let r = classify(&g, &evals, &OpeningBook::empty()).unwrap();
    assert_eq!(r.plies[0].class, MoveClass::Blunder);
    assert!(r.plies[0].ep_before > 0.99 && r.plies[0].ep_after < 0.1);
}

#[test]
fn black_is_judged_from_blacks_point_of_view() {
    let g = game("1. e4 e5 *");
    // evals[1] e evals[2] também são do ponto de vista de quem joga na posição.
    let evals = [an(30, "e2e4"), an(30, "c7c5"), an(30, "g1f3")];
    let r = classify(&g, &evals, &OpeningBook::empty()).unwrap();
    assert_eq!(r.plies[0].class, MoveClass::Best);
    assert_eq!(r.plies[1].class, MoveClass::Inaccuracy); // 0.543 -> 0.457
    assert!((r.plies[0].white_ep_after - 0.457).abs() < 0.01);
    assert!((r.plies[1].white_ep_after - 0.543).abs() < 0.01);
}

#[test]
fn book_moves_win_over_everything() {
    let g = game("1. e4 *");
    let book = OpeningBook::from_tsv("eco\tname\tpgn\nB00\tKing's Pawn\t1. e4\n").unwrap();
    let evals = [an(0, "d2d4"), an(900, "e7e5")];
    assert_eq!(
        classify(&g, &evals, &book).unwrap().plies[0].class,
        MoveClass::Book
    );
}

#[test]
fn book_is_built_from_every_position_of_each_line() {
    let book = OpeningBook::from_tsv("eco\tname\tpgn\nB20\tSicilian\t1. e4 c5\n").unwrap();
    let g = game("1. e4 c5 2. Nf3 *");
    let evals = [an(0, "e2e4"), an(0, "c7c5"), an(0, "g1f3"), an(0, "e7e6")];
    let r = classify(&g, &evals, &book).unwrap();
    assert_eq!(r.plies[0].class, MoveClass::Book);
    assert_eq!(r.plies[1].class, MoveClass::Book);
    assert_eq!(r.plies[2].class, MoveClass::Best);
}

#[test]
fn embedded_eco_table_knows_the_sicilian() {
    let book = OpeningBook::embedded();
    let g = game("1. e4 c5 2. Nf3 d6 3. d4 *");
    let evals: Vec<_> = (0..6).map(|_| an(0, "a2a3")).collect();
    let r = classify(&g, &evals, &book).unwrap();
    assert!(r.plies.iter().all(|p| p.class == MoveClass::Book));
}

#[test]
fn accuracy_is_100_for_perfect_play_and_drops_for_blunders() {
    let g = game("1. e4 e5 *");
    let perfect = [an(0, "e2e4"), an(0, "e7e5"), an(0, "g1f3")];
    let r = classify(&g, &perfect, &OpeningBook::empty()).unwrap();
    assert!(r.accuracy_white > 99.0 && r.accuracy_black > 99.0);

    let bad = [an(0, "d2d4"), an(0, "e7e5"), an(0, "g1f3")];
    let r = classify(&g, &bad, &OpeningBook::empty()).unwrap();
    assert!(r.accuracy_white <= 100.0 && r.accuracy_black > 99.0);
    let blunder = [an(0, "d2d4"), an(900, "e7e5"), an(0, "g1f3")];
    let r = classify(&g, &blunder, &OpeningBook::empty()).unwrap();
    assert!(r.accuracy_white < 30.0, "{}", r.accuracy_white);
}

#[test]
fn wrong_number_of_evaluations_is_an_error() {
    let g = game("1. e4 e5 *");
    let err = classify(&g, &[an(0, "e2e4")], &OpeningBook::empty()).unwrap_err();
    assert!(err.to_string().contains("3"), "{err}");
}
