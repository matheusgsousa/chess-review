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

fn game_with_fen_and_elos(
    fen: &str,
    movetext: &str,
    white_elo: Option<u32>,
    black_elo: Option<u32>,
) -> chess_review_core::pgn::Game {
    let mut pgn = format!("[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[FEN \"{fen}\"]\n");
    if let Some(w) = white_elo {
        pgn.push_str(&format!("[WhiteElo \"{w}\"]\n"));
    }
    if let Some(b) = black_elo {
        pgn.push_str(&format!("[BlackElo \"{b}\"]\n"));
    }
    pgn.push_str(&format!("\n{movetext}\n"));
    parse_pgn(&pgn).unwrap().remove(0)
}

#[test]
fn forced_move_has_highest_precedence_and_zero_effective_loss() {
    // Rei em h1 em xeque pela torre em h2, torre branca em g1 bloqueia g1 e Rh2 ataca g2: só tem 1 lance legal: Kxh2.
    let fen = "k7/8/8/8/8/8/7r/6RK w - - 0 1";
    let g = game_with_fen_and_elos(fen, "1. Kxh2 *", None, None);
    let evals = [an(0, "h1h2"), an(200, "a8b8")];
    let r = classify(&g, &evals, &OpeningBook::empty()).unwrap();
    assert_eq!(r.plies[0].class, MoveClass::Forced);
    assert!((r.accuracy_white - 100.0).abs() < 0.01);
}

#[test]
fn brilliant_detects_piece_sacrifice_and_enforces_all_guards() {
    // Sacrifício clássico de bispo em h7 (Greek Gift): 1. Bxh7+ Kxh7
    let fen = "r1bq1rk1/ppp2ppp/2n1pn2/3p4/2PP4/2NBPN2/PP3PPP/R1BQK2R w KQ - 0 8";
    let g = game_with_fen_and_elos(fen, "8. Bxh7+ *", Some(1500), Some(1500));
    let evals = [an(120, "d3h7"), an(-120, "g8h7")];
    let r = classify(&g, &evals, &OpeningBook::empty()).unwrap();
    assert_eq!(r.plies[0].class, MoveClass::Brilliant);
    assert!((r.accuracy_white - 100.0).abs() < 0.01);

    // Teto de Elo: com Elo 2100 (teto 0.84), cp=350 (ep ~ 0.882) não é Brilliant, vira Best.
    let g_hi = game_with_fen_and_elos(fen, "8. Bxh7+ *", Some(2100), Some(2100));
    let evals_hi = [an(350, "d3h7"), an(-350, "g8h7")];
    let r_hi = classify(&g_hi, &evals_hi, &OpeningBook::empty()).unwrap();
    assert_eq!(r_hi.plies[0].class, MoveClass::Best);

    // Vantagem material prévia >= 6 (uma torre + peão a mais) não é Brilliant.
    let fen_ahead = "1nbq1rk1/ppp2ppp/2n1p3/3p4/2PP4/2NBPN2/PP3PPP/R1BQK2R w KQ - 0 8";
    let g_ahead = game_with_fen_and_elos(fen_ahead, "8. Bxh7+ *", Some(1200), Some(1200));
    let r_ahead = classify(&g_ahead, &evals, &OpeningBook::empty()).unwrap();
    assert_eq!(r_ahead.plies[0].class, MoveClass::Best);

    // Sacrifício só de peão (e4-e5 atacado por d6) nunca é Brilliant.
    let fen_pawn = "rnbqkbnr/ppp2ppp/3p4/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 0 3";
    let g_pawn = game_with_fen_and_elos(fen_pawn, "3. d4 *", Some(1200), Some(1200));
    let evals_pawn = [an(30, "d2d4"), an(-30, "e5d4")];
    let r_pawn = classify(&g_pawn, &evals_pawn, &OpeningBook::empty()).unwrap();
    assert_eq!(r_pawn.plies[0].class, MoveClass::Best);

    // Posição ruim depois (ep_after < 0.45) não é Brilliant.
    let evals_bad = [an(-100, "d3h7"), an(100, "g8h7")];
    let r_bad = classify(&g, &evals_bad, &OpeningBook::empty()).unwrap();
    assert_eq!(r_bad.plies[0].class, MoveClass::Best);
}

#[test]
fn brilliant_handles_hanging_piece_and_promotion_and_fork() {
    // Deixar uma peça pendurada voluntariamente (Be2 -> Ne5? Ou Bc4 atacado por d5 enquanto joga Nf3-g5):
    // Aqui: Brancas têm Bispo em c4 e Cavalo em f3; Pretas têm peão em d5? Não, d5 já ataca c4.
    // Bispo em c4, peão preto em b5? Não, b5 já ataca c4. Se Brancas jogam O-O deixando Bc4 pendurado para bxc4?
    let fen_hang = "r1bqk2r/p1pp1ppp/2n2n2/1p2p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 0 5";
    let g_hang = game_with_fen_and_elos(fen_hang, "5. O-O *", Some(1200), Some(1200));
    // Brancas podiam salvar o bispo (ex.: Bb3), mas rocaram deixando c4 pendurado voluntariamente.
    let evals_hang = [an(40, "e1g1"), an(-40, "b5c4")];
    let r_hang = classify(&g_hang, &evals_hang, &OpeningBook::empty()).unwrap();
    assert_eq!(r_hang.plies[0].class, MoveClass::Brilliant);

    // Garfo inevitável: duas peças (Rd1 e Rf1? Não, Qd4 e Rf1 atacadas por Nf3? Não, Nf2 ataca Qd1 e Rh1).
    // Rei em g1, Dama em d1, Torre em h1; Cavalo preto em f2 dá garfo em Dama e Torre, sem captura possível do cavalo.
    let fen_fork = "6k1/8/8/8/8/8/5n2/3Q2KR w - - 0 1";
    let g_fork = game_with_fen_and_elos(fen_fork, "1. Kxf2 *", Some(1200), Some(1200));
    // Kxf2 captura o cavalo; testemos sem captura: Rei em e1, Torre em a1, Bispo em h1, Cavalo preto em c2 ataca Ra1 e Ke1 -> não, Kc2.
    // Torre em a1 e Bispo em e1? Não, e1 é casa. Torre em a1 e Dama em e1? Não, e2.
    // Rei em g1, Torre em a1, Torre em e2, Cavalo preto em c3 ataca Ra1 e Te2. Qualquer lance do branco deixa >=2 pontos pendurados.
    let fen_fork2 = "6k1/8/8/8/8/2n5/4R3/R5K1 w - - 0 1";
    let g_fork2 = game_with_fen_and_elos(fen_fork2, "1. Kf1 *", Some(1200), Some(1200));
    let evals_fork2 = [an(-200, "g1f1"), an(200, "c3e2")];
    let r_fork2 = classify(&g_fork2, &evals_fork2, &OpeningBook::empty()).unwrap();
    assert_eq!(r_fork2.plies[0].class, MoveClass::Best);
    let _ = g_fork;

    // Promoção a7-a8=Q onde a8 é atacado por torre em h8 (soma ganho da promoção a captured_val -> não é sacrifício).
    let fen_promo = "7r/P5k1/8/8/8/8/8/6K1 w - - 0 1";
    let g_promo = game_with_fen_and_elos(fen_promo, "1. a8=Q *", Some(1200), Some(1200));
    let evals_promo = [an(0, "a7a8q"), an(0, "h8a8")];
    let r_promo = classify(&g_promo, &evals_promo, &OpeningBook::empty()).unwrap();
    assert_eq!(r_promo.plies[0].class, MoveClass::Best);
}

#[test]
fn great_move_requires_second_line_and_critical_gap_by_elo() {
    let g = game_with_fen_and_elos(
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "1. e4 *",
        Some(1200),
        Some(1200),
    );
    // Ganha (0.70) com o lance, igual (0.53) sem ele: gap 0.17 >= 0.15 (Elo <= 1399)
    let mut first = an(150, "e2e4");
    first.second_score = Some(Score::Cp(20));
    first.second_uci = Some("d2d4".into());
    let evals = [first.clone(), an(-150, "e7e5")];
    let r = classify(&g, &evals, &OpeningBook::empty()).unwrap();
    assert_eq!(r.plies[0].class, MoveClass::Great);

    // Com Elo 2100 (min_gap 0.20) e gap 0.16 -> não é Great, vira Best.
    let g_hi = game_with_fen_and_elos(
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "1. e4 *",
        Some(2100),
        Some(2100),
    );
    let mut narrow = an(160, "e2e4"); // ganha: ep ~ 0.715
    narrow.second_score = Some(Score::Cp(40)); // igual: ep ~ 0.557 -> gap ~ 0.158 < 0.20
    narrow.second_uci = Some("d2d4".into());
    let r_hi = classify(&g_hi, &[narrow, an(-160, "e7e5")], &OpeningBook::empty()).unwrap();
    assert_eq!(r_hi.plies[0].class, MoveClass::Best);

    // Sem second_score -> Best.
    let r_no2 = classify(
        &g,
        &[an(150, "e2e4"), an(-150, "e7e5")],
        &OpeningBook::empty(),
    )
    .unwrap();
    assert_eq!(r_no2.plies[0].class, MoveClass::Best);

    // Não é Great: a posição não é crítica, o 2º lance também ganha.
    let mut easy = an(400, "e2e4");
    easy.second_score = Some(Score::Cp(250)); // ep_second ~ 0.808
    easy.second_uci = Some("d2d4".into());
    let r_easy = classify(&g, &[easy, an(-400, "e7e5")], &OpeningBook::empty()).unwrap();
    assert_eq!(r_easy.plies[0].class, MoveClass::Best);
}

#[test]
fn miss_detects_missed_opportunity_after_opponent_error_unless_collapsed() {
    // 1. e4 e5 2. Nf3:
    // Pretas cometeram erro em 1...e5 (prev_loss >= 0.12, elevando ep_before >= 0.65 para as brancas).
    // Brancas perdem > 0.10 em 2. Nf3, mas mantêm ep_after >= 0.30 -> Miss.
    let g = game("1. e4 e5 2. Nf3 *");
    let evals = [
        an(0, "e2e4"),   // ep_w = 0.50
        an(0, "c7c5"),   // ep_b = 0.50 (antes de 1...e5)
        an(150, "d2d4"), // ep_w = 0.703 (prev_loss = 0.50 - 0.297 = 0.203 >= 0.12, ep_before = 0.703 >= 0.65)
        an(-20, "b8c6"), // ep_w_after = 0.471 >= 0.30 (loss = 0.703 - 0.471 = 0.232 > 0.10)
    ];
    let r = classify(&g, &evals, &OpeningBook::empty()).unwrap();
    assert_eq!(r.plies[2].class, MoveClass::Miss);

    // Se colapsar para ep_after < 0.20 -> Blunder.
    let evals_collapse = [
        an(0, "e2e4"),
        an(0, "c7c5"),
        an(150, "d2d4"),
        an(300, "b8c6"), // ep_w_after = 0.151 < 0.20
    ];
    let r_col = classify(&g, &evals_collapse, &OpeningBook::empty()).unwrap();
    assert_eq!(r_col.plies[2].class, MoveClass::Blunder);

    // Mate curto recém-disponível (Mate(2) que não existia antes) perdido -> Miss.
    let evals_mate = [
        an(0, "e2e4"),
        an(0, "c7c5"),
        Analysis {
            score: Score::Mate(2),
            best_uci: "d2d4".into(),
            pv: vec![],
            depth: 18,
            second_score: None,
            second_uci: None,
        },
        an(0, "b8c6"), // ep_w_after = 0.50 >= 0.30
    ];
    let r_mate = classify(&g, &evals_mate, &OpeningBook::empty()).unwrap();
    assert_eq!(r_mate.plies[2].class, MoveClass::Miss);
}

/// Análise com as duas linhas do motor.
fn an2(score: Score, best: &str, second: Score) -> Analysis {
    Analysis {
        score,
        second_score: Some(second),
        second_uci: Some("a1a1".into()),
        ..an(0, best)
    }
}

/// Classe do primeiro lance, jogado a partir da FEN por quem tem o Elo dado.
fn first_move_class(
    fen: &str,
    movetext: &str,
    elo: Option<u32>,
    before: Analysis,
    after: Score,
) -> MoveClass {
    let g = game_with_fen_and_elos(fen, movetext, elo, elo);
    let mut last = an(0, "");
    last.score = after;
    classify(&g, &[before, last], &OpeningBook::empty())
        .unwrap()
        .plies[0]
        .class
}

#[test]
fn sacrificio_que_forca_o_mate_e_brilhante_se_sem_ele_a_posicao_nao_estava_ganha() {
    // 16. Qb8+ Nxb8 17. Rd8#
    let fen = "4kb1r/p2n1ppp/4q3/4p1B1/4P3/1Q6/PPP2PPP/2KR4 w k - 1 16";
    let class = |second| {
        first_move_class(
            fen,
            "16. Qb8+ *",
            Some(1500),
            an2(Score::Mate(2), "b3b8", second),
            Score::Mate(-1),
        )
    };
    assert_eq!(class(Score::Cp(60)), MoveClass::Brilliant);
    // Com outro lance a posição também estaria ganha.
    assert_eq!(class(Score::Cp(900)), MoveClass::Best);
}

#[test]
fn deixar_a_peca_pendurada_atacando_a_dama_e_contra_ataque_e_nao_sacrificio() {
    // 5. Bg5 deixa o bispo de c4 para b5xc4, mas ataca a dama de f6: 5... bxc4 6. Bxf6.
    let fen = "r1b1kbnr/p1pp1ppp/2n2q2/1p2p3/2B1P3/3P1N2/PPP2PPP/RNBQK2R w KQkq - 0 5";
    let class = first_move_class(
        fen,
        "5. Bg5 *",
        Some(1200),
        an2(Score::Cp(60), "c1g5", Score::Cp(40)),
        Score::Cp(-60),
    );
    assert_eq!(class, MoveClass::Best);
}

#[test]
fn peca_ja_perdida_nao_e_sacrificio() {
    // O cavalo de a8 não tem saída: 1. Nb6 cxb6 e 1. Nxc7 Qxc7. Com 1. Rxb7 Rxa8 as brancas
    // empatam a conta, mas também não o salvam.
    let fen = "N4rk1/1bp1qppp/p7/8/8/8/5PPP/1R4K1 w - - 0 1";
    let class = first_move_class(
        fen,
        "1. h3 *",
        Some(1200),
        an2(Score::Cp(0), "h2h3", Score::Cp(-10)),
        Score::Cp(0),
    );
    assert_ne!(class, MoveClass::Brilliant);
}

#[test]
fn no_final_o_sacrificio_so_e_brilhante_se_for_o_unico_lance_bom() {
    let class = |fen, movetext, second| {
        let before = an2(Score::Cp(200), "d3h7", second);
        first_move_class(fen, movetext, Some(1500), before, Score::Cp(-200))
    };
    let sem_damas = "r5k1/5ppp/8/8/8/3B4/5PPP/3R2K1 w - - 0 1";
    let pouco_material = "q5k1/5ppp/8/8/8/3B4/5PPP/3Q2K1 w - - 0 1";
    for fen in [sem_damas, pouco_material] {
        let unico = class(fen, "1. Bxh7+ *", Score::Cp(0));
        assert_eq!(unico, MoveClass::Brilliant, "{fen}");
        let um_de_varios = class(fen, "1. Bxh7+ *", Score::Cp(180));
        assert_eq!(um_de_varios, MoveClass::Best, "{fen}");
    }
    // Fora do final, pode ser um de vários lances bons.
    let meio_jogo = "r1bq1rk1/ppp2ppp/2n1pn2/3p4/2PP4/2NBPN2/PP3PPP/R1BQK2R w KQ - 0 8";
    let um_de_varios = class(meio_jogo, "8. Bxh7+ *", Score::Cp(180));
    assert_eq!(um_de_varios, MoveClass::Brilliant);
}

const INICIAL: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[test]
fn grande_lance_muda_a_faixa_do_resultado() {
    let class = |elo, played: i32, second: i32| {
        let before = an2(Score::Cp(played), "e2e4", Score::Cp(second));
        first_move_class(INICIAL, "1. e4 *", elo, before, Score::Cp(-played))
    };
    // Único lance que salva (perdida -> igual) e único que ganha (igual -> ganha).
    assert_eq!(class(Some(1500), 0, -300), MoveClass::Great);
    assert_eq!(class(Some(1500), 300, 20), MoveClass::Great);
    // A diferença é grande, mas a posição continua igual com os dois lances.
    assert_eq!(class(Some(1200), 70, -70), MoveClass::Best);
    // Ganha com os dois lances.
    assert_eq!(class(Some(1200), 900, 140), MoveClass::Best);
    // As faixas são mais generosas com Elo baixo: 0,66 já é ganha para 1200, não para 2100.
    assert_eq!(class(Some(1200), 115, -50), MoveClass::Great);
    assert_eq!(class(Some(2100), 115, -50), MoveClass::Best);
}

#[test]
fn recaptura_simples_nao_e_grande_lance() {
    // 1. exd5 Dxd5: a única captura que recupera o peão, na casa em que ele foi capturado.
    let fen = "rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
    let class = |movetext, best| {
        let g = game_with_fen_and_elos(fen, movetext, Some(1500), Some(1500));
        let evals = [
            an(0, "e4d5"),
            an2(Score::Cp(0), best, Score::Cp(-300)),
            an(0, "b1c3"),
        ];
        classify(&g, &evals, &OpeningBook::empty()).unwrap().plies[1].class
    };
    assert_eq!(class("2. exd5 Qxd5 *", "d8d5"), MoveClass::Best);
    // Outro lance único depois da mesma captura continua contando.
    assert_eq!(class("2. exd5 Nf6 *", "g8f6"), MoveClass::Great);
}

#[test]
fn mate_em_um_nao_e_grande_lance() {
    let fen = "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1";
    let class = |movetext, best, score, after| {
        let before = an2(score, best, Score::Cp(0));
        first_move_class(fen, movetext, Some(1500), before, after)
    };
    let mate = class("1. Rd8# *", "d1d8", Score::Mate(1), Score::Mate(0));
    assert_eq!(mate, MoveClass::Best);
    // Começar um mate mais longo, sendo o único lance que ganha, conta.
    let inicio = class("1. Rd7 *", "d1d7", Score::Mate(3), Score::Mate(-2));
    assert_eq!(inicio, MoveClass::Great);
}

#[test]
fn entregar_a_qualidade_e_sacrificio_tambem_com_as_pretas() {
    // 1... Rxc3 2. bxc3: torre por cavalo.
    let fen = "2rq1rk1/pp1bppbp/3p1np1/8/3BP3/2N2P2/PPPQ2PP/2KR1B1R b - - 0 1";
    let class = |second| {
        let before = an2(Score::Cp(40), "c8c3", second);
        first_move_class(fen, "1... Rxc3 *", Some(1500), before, Score::Cp(-40))
    };
    assert_eq!(class(Score::Cp(10)), MoveClass::Brilliant);
    // Já ganha sem o lance.
    assert_eq!(class(Score::Cp(600)), MoveClass::Best);
}

#[test]
fn oferecer_a_troca_de_pecas_iguais_nao_e_sacrificio() {
    // 1. Qd4 oferece as damas defendida pelo cavalo: 1... Qxd4 2. Nxd4.
    let fen = "r1b2rk1/ppp2ppp/2n2n2/2b5/3q4/2N2N2/PPPQ1PPP/R1B1KB1R w KQ - 0 1";
    let before = an2(Score::Cp(20), "d2d4", Score::Cp(10));
    let class = first_move_class(fen, "1. Qxd4 *", Some(1500), before, Score::Cp(-20));
    assert_eq!(class, MoveClass::Best);
}

#[test]
fn sem_a_segunda_linha_vale_o_teto_antigo_e_nada_se_afirma_sobre_o_lance_unico() {
    let sem_segunda = |cp| an(cp, "d3h7");
    let meio_jogo = "r1bq1rk1/ppp2ppp/2n1pn2/3p4/2PP4/2NBPN2/PP3PPP/R1BQK2R w KQ - 0 8";
    let class = |fen, movetext, cp| {
        first_move_class(fen, movetext, Some(1500), sem_segunda(cp), Score::Cp(-cp))
    };
    assert_eq!(class(meio_jogo, "8. Bxh7+ *", 120), MoveClass::Brilliant);
    assert_eq!(class(meio_jogo, "8. Bxh7+ *", 900), MoveClass::Best);
    let sem_damas = "r5k1/5ppp/8/8/8/3B4/5PPP/3R2K1 w - - 0 1";
    assert_eq!(class(sem_damas, "1. Bxh7+ *", 120), MoveClass::Best);
}

#[test]
fn capturar_um_peao_em_resposta_nao_desfaz_o_sacrificio() {
    // 8. Bxh7+ Kxh7 9. cxb5 recupera só um peão, em outra casa.
    let fen = "r1bq1rk1/p1p2ppp/2n1pn2/1p1p4/2PP4/2NBPN2/PP3PPP/R1BQK2R w KQ - 0 8";
    let before = an2(Score::Cp(120), "d3h7", Score::Cp(60));
    let class = first_move_class(fen, "8. Bxh7+ *", Some(1500), before, Score::Cp(-120));
    assert_eq!(class, MoveClass::Brilliant);
}

/// Classes das brancas na partida, com a mesma avaliação antes de cada lance delas.
fn white_classes(fen: &str, movetext: &str, second: Score) -> Vec<MoveClass> {
    let g = game_with_fen_and_elos(fen, movetext, Some(1500), Some(1500));
    let mut evals: Vec<_> = g
        .moves
        .iter()
        .map(|m| an2(Score::Cp(0), &m.uci, second))
        .collect();
    evals.push(an(0, ""));
    let review = classify(&g, &evals, &OpeningBook::empty()).unwrap();
    review.plies.iter().step_by(2).map(|p| p.class).collect()
}

#[test]
fn repetir_o_lance_na_mesma_posicao_nao_e_outro_grande_lance() {
    // Xeque perpétuo: o terceiro lance repete o primeiro, na mesma posição.
    let classes = white_classes(
        "8/5pk1/8/7Q/8/8/5PPP/6K1 w - - 0 1",
        "1. Qg5+ Kh7 2. Qh5+ Kg7 3. Qg5+ *",
        Score::Cp(-300),
    );
    assert_eq!(
        classes,
        [MoveClass::Great, MoveClass::Great, MoveClass::Best]
    );
}

#[test]
fn repetir_o_sacrificio_na_mesma_posicao_nao_e_outro_brilhante() {
    // O bispo é oferecido em h7, recusado, volta e é oferecido de novo.
    let fen = "r1bq1rk1/ppp2pp1/2n1pn2/3p4/2PP4/2NBPN2/PP3PPP/R1BQK2R w KQ - 0 8";
    let classes = white_classes(fen, "8. Bh7+ Kh8 9. Bd3 Kg8 10. Bh7+ *", Score::Cp(-10));
    assert_eq!(
        classes,
        [MoveClass::Brilliant, MoveClass::Best, MoveClass::Best]
    );

    // Mesmo tabuleiro, mas sem o direito de roque: é outra posição.
    let classes = white_classes(
        fen,
        "8. Bh7+ Kh8 9. Bd3 Kg8 10. Ke2 Kh8 11. Ke1 Kg8 12. Bh7+ *",
        Score::Cp(-10),
    );
    assert_eq!(classes[4], MoveClass::Brilliant);
}
