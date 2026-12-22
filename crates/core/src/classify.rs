//! Classificação de lances por Expected Points (EP) e cálculo de precisão.
//!
//! `evals[i]` é a análise da posição ANTES do lance `i` (pontuação do ponto de vista de quem
//! joga nela); `evals[n]` é a posição final (n = nº de lances). Para posição final sem lances
//! legais, use `Score::Mate(0)` (quem joga foi mateado) ou `Cp(0)` (empate).

use crate::book::OpeningBook;
use crate::engine::{Analysis, Score};
use crate::pgn::{Color, Game};

/// Limiares de perda de EP (ajustáveis; calibrar contra o chess.com).
pub const EXCELLENT_MAX: f32 = 0.02;
pub const GOOD_MAX: f32 = 0.05;
pub const INACCURACY_MAX: f32 = 0.10;
pub const MISTAKE_MAX: f32 = 0.20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MoveClass {
    Book,
    Best,
    Excellent,
    Good,
    Inaccuracy,
    Mistake,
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
        let class = if book.contains_fen(&ply.fen_after) {
            MoveClass::Book
        } else if ply.uci == evals[i].best_uci || loss == 0.0 {
            MoveClass::Best
        } else if loss <= EXCELLENT_MAX {
            MoveClass::Excellent
        } else if loss <= GOOD_MAX {
            MoveClass::Good
        } else if loss <= INACCURACY_MAX {
            MoveClass::Inaccuracy
        } else if loss <= MISTAKE_MAX {
            MoveClass::Mistake
        } else {
            MoveClass::Blunder
        };
        let effective_loss = if class == MoveClass::Book || class == MoveClass::Best {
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
