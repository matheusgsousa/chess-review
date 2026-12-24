//! Classificação de lances por Expected Points (EP) e cálculo de precisão.
//!
//! `evals[i]` é a análise da posição ANTES do lance `i` (pontuação do ponto de vista de quem
//! joga nela); `evals[n]` é a posição final (n = nº de lances). Para posição final sem lances
//! legais, use `Score::Mate(0)` (quem joga foi mateado) ou `Cp(0)` (empate).

use crate::book::OpeningBook;
use crate::engine::{Analysis, Score};
use crate::pgn::{Color, Game};
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color as SColor, Move, Position, Role, Square};

/// Limiares de perda de EP (ajustáveis; calibrar contra o chess.com).
pub const EXCELLENT_MAX: f32 = 0.02;
pub const GOOD_MAX: f32 = 0.05;
pub const INACCURACY_MAX: f32 = 0.10;
pub const MISTAKE_MAX: f32 = 0.20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MoveClass {
    Forced,
    Book,
    Brilliant,
    Great,
    Best,
    Excellent,
    Good,
    Inaccuracy,
    Mistake,
    Miss,
    Blunder,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlyReview {
    pub class: MoveClass,
    /// EP (de quem jogou) com o melhor lance do motor.
    pub ep_before: f32,
    /// EP (de quem jogou) após o lance realmente jogado.
    pub ep_after: f32,
    /// EP do ponto de vista das brancas após o lance (série do gráfico).
    pub white_ep_after: f32,
    pub best_uci: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub plies: Vec<PlyReview>,
    pub accuracy_white: f32,
    pub accuracy_black: f32,
}

#[derive(Debug, thiserror::Error)]
pub enum ClassifyError {
    #[error("número de avaliações inválido: esperado {expected} (lances + 1), recebido {got}")]
    EvalCount { expected: usize, got: usize },
}

/// Probabilidade esperada de pontuar (0 a 1) para quem joga, dada a pontuação do motor.
pub fn expected_points(score: Score) -> f32 {
    match score {
        Score::Cp(cp) => 1.0 / (1.0 + 10f32.powf(-(cp as f32) / 400.0)),
        Score::Mate(n) if n > 0 => 1.0,
        Score::Mate(_) => 0.0,
    }
}

fn move_accuracy(loss: f32) -> f32 {
    (103.1668 * (-0.04354 * loss * 100.0).exp() - 3.1669).clamp(0.0, 100.0)
}

pub fn classify(
    game: &Game,
    evals: &[Analysis],
    book: &OpeningBook,
) -> Result<Review, ClassifyError> {
    let expected = game.moves.len() + 1;
    if evals.len() != expected {
        return Err(ClassifyError::EvalCount {
            expected,
            got: evals.len(),
        });
    }
    let mut plies = Vec::with_capacity(game.moves.len());
    let (mut acc_w, mut acc_b) = ((0.0f32, 0u32), (0.0f32, 0u32));
    for (i, ply) in game.moves.iter().enumerate() {
        let ep_before = expected_points(evals[i].score);
        let ep_after = 1.0 - expected_points(evals[i + 1].score);
        let loss = (ep_before - ep_after).max(0.0);
        let player_elo = match ply.color {
            Color::White => game.headers.white_elo,
            Color::Black => game.headers.black_elo,
        };
        let pos_before = position_of(&ply.fen_before);
        let pos_after = position_of(&ply.fen_after);
        let is_forced = pos_before
            .as_ref()
            .is_some_and(|p| p.legal_moves().len() == 1);
        let is_book = book.contains_fen(&ply.fen_after);
        let engine_approved = ply.uci == evals[i].best_uci || loss <= EXCELLENT_MAX;
        let not_getting_mated = !gets_mated(evals[i + 1].score, pos_after.as_ref());

        let class = if is_forced {
            MoveClass::Forced
        } else if is_book {
            MoveClass::Book
        } else if engine_approved
            && ep_after >= 0.45
            && not_getting_mated
            && ep_before <= brilliant_ep_cap(player_elo)
            && pos_before
                .as_ref()
                .is_some_and(|p| material_diff(p, ply.color) < 6)
            && is_piece_sacrifice(pos_before.as_ref(), pos_after.as_ref(), &ply.uci)
        {
            MoveClass::Brilliant
        } else if engine_approved && is_great_move(evals[i].second_score, ep_after, player_elo) {
            MoveClass::Great
        } else if ply.uci == evals[i].best_uci || loss == 0.0 {
            MoveClass::Best
        } else if loss <= EXCELLENT_MAX {
            MoveClass::Excellent
        } else if loss <= GOOD_MAX {
            MoveClass::Good
        } else if loss <= INACCURACY_MAX {
            MoveClass::Inaccuracy
        } else if is_miss(i, evals, ep_before, ep_after, loss, not_getting_mated) {
            MoveClass::Miss
        } else if loss <= MISTAKE_MAX {
            MoveClass::Mistake
        } else {
            MoveClass::Blunder
        };
        let effective_loss = if matches!(
            class,
            MoveClass::Forced
                | MoveClass::Book
                | MoveClass::Brilliant
                | MoveClass::Great
                | MoveClass::Best
        ) {
            0.0
        } else {
            loss
        };
        let acc = move_accuracy(effective_loss);
        let slot = if ply.color == Color::White {
            &mut acc_w
        } else {
            &mut acc_b
        };
        slot.0 += acc;
        slot.1 += 1;
        let white_ep_after = if ply.color == Color::White {
            ep_after
        } else {
            1.0 - ep_after
        };
        plies.push(PlyReview {
            class,
            ep_before,
            ep_after,
            white_ep_after,
            best_uci: evals[i].best_uci.clone(),
        });
    }
    let mean = |(sum, n): (f32, u32)| if n == 0 { 100.0 } else { sum / n as f32 };
    Ok(Review {
        plies,
        accuracy_white: mean(acc_w),
        accuracy_black: mean(acc_b),
    })
}

fn position_of(fen: &str) -> Option<Chess> {
    fen.parse::<Fen>()
        .ok()?
        .into_position(CastlingMode::Standard)
        .ok()
}

fn gets_mated(score_after: Score, pos_after: Option<&Chess>) -> bool {
    match score_after {
        Score::Mate(n) if n > 0 => true,
        Score::Mate(0) => !pos_after.is_some_and(|p| p.is_checkmate()),
        _ => false,
    }
}

fn brilliant_ep_cap(elo: Option<u32>) -> f32 {
    match elo {
        Some(e) if e < 1000 => 0.95,
        Some(e) if e < 1600 => 0.92,
        Some(e) if e < 2000 => 0.88,
        Some(_) => 0.84,
        None => 0.90,
    }
}

fn great_min_gap(elo: Option<u32>) -> f32 {
    match elo {
        Some(e) if e <= 1399 => 0.15,
        Some(e) if e <= 1999 => 0.18,
        Some(_) => 0.20,
        None => 0.17,
    }
}

fn is_great_move(second_score: Option<Score>, ep_after: f32, elo: Option<u32>) -> bool {
    let Some(sec) = second_score else {
        return false;
    };
    let ep_second = expected_points(sec);
    ep_after >= 0.35 && ep_second < 0.75 && (ep_after - ep_second) >= great_min_gap(elo)
}

fn is_miss(
    i: usize,
    evals: &[Analysis],
    ep_before: f32,
    ep_after: f32,
    loss: f32,
    not_getting_mated: bool,
) -> bool {
    if i == 0 || loss <= INACCURACY_MAX || ep_after < 0.30 || !not_getting_mated {
        return false;
    }
    let prev_ep_before = expected_points(evals[i - 1].score);
    let prev_ep_after = 1.0 - ep_before;
    let prev_loss = (prev_ep_before - prev_ep_after).max(0.0);
    let big_swing = prev_loss >= 0.12 && ep_before >= 0.65;
    let new_short_mate = matches!(evals[i].score, Score::Mate(1..=5))
        && !matches!(evals[i - 1].score, Score::Mate(n) if n < 0);
    big_swing || new_short_mate
}

fn piece_value(role: Role) -> i32 {
    match role {
        Role::Pawn => 1,
        Role::Knight | Role::Bishop => 3,
        Role::Rook => 5,
        Role::Queen => 9,
        Role::King => 1000,
    }
}

fn is_major_or_minor(role: Role) -> bool {
    matches!(role, Role::Knight | Role::Bishop | Role::Rook | Role::Queen)
}

fn material_points(pos: &Chess, color: SColor) -> i32 {
    let b = pos.board();
    let c = b.by_color(color);
    (b.pawns() & c).count() as i32
        + 3 * (b.knights() & c).count() as i32
        + 3 * (b.bishops() & c).count() as i32
        + 5 * (b.rooks() & c).count() as i32
        + 9 * (b.queens() & c).count() as i32
}

fn material_diff(pos: &Chess, color: Color) -> i32 {
    let side = match color {
        Color::White => SColor::White,
        Color::Black => SColor::Black,
    };
    material_points(pos, side) - material_points(pos, !side)
}

fn move_captured_value(mv: &Move) -> i32 {
    let cap = mv.capture().map_or(0, piece_value);
    let promo = mv
        .promotion()
        .map_or(0, |r| piece_value(r) - piece_value(Role::Pawn));
    cap + promo
}

fn see_recapture(pos: &Chess, sq: Square, occupant_val: i32) -> i32 {
    let best = pos
        .legal_moves()
        .into_iter()
        .filter(|m| m.to() == sq)
        .min_by_key(|m| piece_value(m.role()));
    let Some(mv) = best else {
        return 0;
    };
    let promo_gain = mv
        .promotion()
        .map_or(0, |r| piece_value(r) - piece_value(Role::Pawn));
    let next_occupant = mv.promotion().unwrap_or(mv.role());
    let mut next = pos.clone();
    next.play_unchecked(mv);
    let reply = see_recapture(&next, sq, piece_value(next_occupant)).max(0);
    (occupant_val + promo_gain - reply).max(0)
}

fn see_capture(pos_after: &Chess, mv: &Move) -> i32 {
    let Some(victim) = mv.capture() else {
        return 0;
    };
    let promo_gain = mv
        .promotion()
        .map_or(0, |r| piece_value(r) - piece_value(Role::Pawn));
    let occupant = mv.promotion().unwrap_or(mv.role());
    let mut next = pos_after.clone();
    next.play_unchecked(*mv);
    let reply = see_recapture(&next, mv.to(), piece_value(occupant)).max(0);
    piece_value(victim) + promo_gain - reply
}

fn max_piece_net_offer(pos_after: &Chess, captured_val: i32) -> i32 {
    pos_after
        .legal_moves()
        .into_iter()
        .filter(|m| m.capture().is_some_and(is_major_or_minor))
        .map(|m| see_capture(pos_after, &m) - captured_val)
        .max()
        .unwrap_or(0)
}

fn is_piece_sacrifice(pos_before: Option<&Chess>, pos_after: Option<&Chess>, uci: &str) -> bool {
    let (Some(before), Some(after)) = (pos_before, pos_after) else {
        return false;
    };
    let Ok(uci_mv) = uci.parse::<UciMove>() else {
        return false;
    };
    let Ok(played) = uci_mv.to_move(before) else {
        return false;
    };
    let captured_val = move_captured_value(&played);
    let mut has_direct = false;
    let mut has_hanging = false;

    for m in after.legal_moves() {
        if !m.capture().is_some_and(is_major_or_minor) {
            continue;
        }
        let net_offer = see_capture(after, &m) - captured_val;
        if net_offer >= 2 {
            if m.to() == played.to() {
                has_direct = true;
            } else {
                has_hanging = true;
            }
        }
    }

    if has_direct {
        return true;
    }
    if has_hanging {
        return before.legal_moves().into_iter().any(|alt| {
            let alt_cap = move_captured_value(&alt);
            let mut alt_after = before.clone();
            alt_after.play_unchecked(alt);
            max_piece_net_offer(&alt_after, alt_cap) < 2
        });
    }
    false
}
