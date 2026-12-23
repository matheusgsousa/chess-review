//! Camada de aplicação (`AppService`): orquestra persistência, sincronização, análise e revisão.

use crate::book::{Opening, OpeningBook};
use crate::chesscom::{
    sync_with_source, ChessComSource, SyncError, SyncProgress, SyncRange, SyncReport,
};
use crate::classify::{classify, ClassifyError, MoveClass, PlyReview};
use crate::engine::{Analysis, Engine, EngineError, Limit, Score};
use crate::pgn::{parse_pgn, Color, Game, PgnError};
use crate::store::{
    import_pgn as store_import_pgn, GameSummaryRow, ImportReport, Store, StoreError, SummaryOutput,
};
use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Position};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const DEFAULT_DEPTH: u32 = 18;
const DEFAULT_THREADS: u32 = 2;
const DEFAULT_HASH_MB: u32 = 128;

fn default_threads() -> u32 {
    DEFAULT_THREADS
}

fn default_hash_mb() -> u32 {
    DEFAULT_HASH_MB
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    pub stockfish_path: String,
    pub depth: u32,
    #[serde(default = "default_threads")]
    pub threads: u32,
    #[serde(default = "default_hash_mb")]
    pub hash_mb: u32,
    /// Vazio = nenhum perfil informado (a sincronização fica desativada).
    pub chesscom_user: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            stockfish_path: String::new(),
            depth: DEFAULT_DEPTH,
            threads: DEFAULT_THREADS,
            hash_mb: DEFAULT_HASH_MB,
            chesscom_user: String::new(),
        }
    }
}

pub const SUMMARY_VERSION: u32 = 3;
const SUMMARY_BATCH_SIZE: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserResult {
    Win,
    Loss,
    Draw,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AnalysisStatus {
    None,
    Partial {
        done: u32,
        total: u32,
    },
    Complete {
        accuracy_white: f32,
        accuracy_black: f32,
    },
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GameRow {
    pub id: i64,
    pub white: String,
    pub black: String,
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    pub result: String,
    pub date: Option<String>,
    pub time_control: Option<String>,
    pub user_color: Option<Color>,
    pub user_result: Option<UserResult>,
    pub opening: Option<Opening>,
    pub ply_count: Option<u32>,
    pub analysis: AnalysisStatus,
}

/// Avaliação de uma posição sem depender de quem joga nela.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PositionEval {
    /// Centipeões: positivo = brancas melhores.
    Cp { cp: i32 },
    /// `moves` 0 = mate no tabuleiro.
    Mate { winner: Color, moves: u32 },
}

impl PositionEval {
    /// `score` é do ponto de vista de `turn`, que joga na posição.
    fn from_score(score: Score, turn: Color) -> Self {
        let opponent = match turn {
            Color::White => Color::Black,
            Color::Black => Color::White,
        };
        match score {
            Score::Cp(cp) => Self::Cp {
                cp: if turn == Color::White { cp } else { -cp },
            },
            Score::Mate(n) => Self::Mate {
                winner: if n > 0 { turn } else { opponent },
                moves: n.unsigned_abs(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PlyData {
    pub number: usize,
    pub color: Color,
    pub san: String,
    pub uci: String,
    pub fen_before: String,
    pub fen_after: String,
    pub clock_ms: Option<u32>,
    pub review: Option<PlyReview>,
    /// Avaliação depois do lance; `None` se a partida não foi analisada.
    pub eval_after: Option<PositionEval>,
    /// Melhor lance (SAN) na posição ANTES deste lance.
    pub best_san: Option<String>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ReviewPayload {
    pub game_id: i64,
    pub white: String,
    pub black: String,
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    /// Cor do usuário configurado; `None` sem usuário ou se ele não jogou a partida.
    pub user_color: Option<Color>,
    pub result: String,
    pub date: Option<String>,
    pub link: Option<String>,
    pub time_control: Option<String>,
    /// `None` se a partida não chega ao fim de nenhuma linha conhecida.
    pub opening: Option<Opening>,
    pub analysed: bool,
    pub accuracy_white: Option<f32>,
    pub accuracy_black: Option<f32>,
    /// Avaliação da posição inicial; `None` se a partida não foi analisada.
    pub initial_eval: Option<PositionEval>,
    pub initial_fen: String,
    pub plies: Vec<PlyData>,
    /// PGN salvo, sem alteração.
    pub pgn: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("partida {0} não encontrada")]
    NotFound(i64),
    #[error("análise cancelada")]
    Cancelled,
    #[error("configuração inválida: {0}")]
    InvalidSettings(String),
    #[error("informe seu usuário do chess.com em Configurações para sincronizar suas partidas")]
    MissingUser,
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Sync(#[from] SyncError),
    #[error(transparent)]
    Pgn(#[from] PgnError),
    #[error(transparent)]
    Engine(#[from] EngineError),
    #[error(transparent)]
    Classify(#[from] ClassifyError),
}

pub struct AppService<'a> {
    store: &'a Store,
    book: &'a OpeningBook,
}

impl<'a> AppService<'a> {
    pub fn new(store: &'a Store, book: &'a OpeningBook) -> Self {
        Self { store, book }
    }

    pub fn get_settings(&self) -> Result<Settings, ServiceError> {
        let stockfish_path = self
            .store
            .get_setting("stockfish_path")?
            .unwrap_or_default();
        let depth = self
            .store
            .get_setting("depth")?
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|&d| d >= 1)
            .unwrap_or(DEFAULT_DEPTH);
        let threads = self
            .store
            .get_setting("threads")?
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|t| (1..=64).contains(t))
            .unwrap_or(DEFAULT_THREADS);
        let hash_mb = self
            .store
            .get_setting("hash_mb")?
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|h| (16..=4096).contains(h))
            .unwrap_or(DEFAULT_HASH_MB);
        let chesscom_user = self.store.get_setting("chesscom_user")?.unwrap_or_default();
        Ok(Settings {
            stockfish_path,
            depth,
            threads,
            hash_mb,
            chesscom_user,
        })
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), ServiceError> {
        if settings.depth < 1 {
            return Err(ServiceError::InvalidSettings(
                "a profundidade deve ser maior ou igual a 1".to_string(),
            ));
        }
        if !(1..=64).contains(&settings.threads) {
            return Err(ServiceError::InvalidSettings(
                "as threads devem estar entre 1 e 64".to_string(),
            ));
        }
        if !(16..=4096).contains(&settings.hash_mb) {
            return Err(ServiceError::InvalidSettings(
                "a memória hash (MB) deve estar entre 16 e 4096".to_string(),
            ));
        }
        self.store
            .set_setting("stockfish_path", settings.stockfish_path.trim())?;
        self.store
            .set_setting("depth", &settings.depth.to_string())?;
        self.store
            .set_setting("threads", &settings.threads.to_string())?;
        self.store
            .set_setting("hash_mb", &settings.hash_mb.to_string())?;
        self.store
            .set_setting("chesscom_user", settings.chesscom_user.trim())?;
        Ok(())
    }

    /// `now`: segundos Unix. Decide a janela de 90 dias e quais meses estão fechados.
    pub fn sync_games(
        &self,
        source: &dyn ChessComSource,
        range: SyncRange,
        now: i64,
        cancel: &AtomicBool,
        on_progress: impl FnMut(SyncProgress),
    ) -> Result<SyncReport, ServiceError> {
        let settings = self.get_settings()?;
        if settings.chesscom_user.is_empty() {
            return Err(ServiceError::MissingUser);
        }
        let report = sync_with_source(
            source,
            self.store,
            &settings.chesscom_user,
            range,
            now,
            cancel,
            on_progress,
        )?;
        if range == SyncRange::Full && report.interrupted.is_none() {
            let user_lower = settings.chesscom_user.trim().to_lowercase();
            self.store.set_setting("full_sync_user", &user_lower)?;
        }
        Ok(report)
    }

    pub fn import_pgn(&self, text: &str) -> Result<ImportReport, ServiceError> {
        Ok(store_import_pgn(self.store, text)?)
    }

    fn ensure_summaries(&self) -> Result<Vec<GameSummaryRow>, ServiceError> {
        Ok(self.store.populate_and_list_game_summaries(
            SUMMARY_VERSION,
            SUMMARY_BATCH_SIZE,
            |pgn, evals_json| compute_summary(pgn, evals_json, self.book),
        )?)
    }

    pub fn list_games(&self) -> Result<Vec<GameRow>, ServiceError> {
        let summaries = self.ensure_summaries()?;

        let user = self.get_settings()?.chesscom_user.trim().to_lowercase();
        Ok(summaries
            .into_iter()
            .map(|row| game_row_from_summary(row, &user))
            .collect())
    }

    pub fn get_review(&self, game_id: i64) -> Result<ReviewPayload, ServiceError> {
        let (game, pgn) = self.load_game(game_id)?;
        let expected = game.moves.len() + 1;
        let evals = self
            .store
            .get_analysis(game_id)?
            .filter(|e| e.len() == expected);
        self.build_review_payload(game_id, &game, pgn, evals.as_deref())
    }

    pub fn analyse_game(
        &self,
        game_id: i64,
        engine: &mut dyn Engine,
        cancel: Arc<AtomicBool>,
        on_progress: impl FnMut(usize, usize),
    ) -> Result<(), ServiceError> {
        self.analyse_game_measured(game_id, engine, cancel, on_progress)
            .map(|_| ())
    }

    /// Analisa a partida e devolve quantas posições novas foram analisadas nesta rodada.
    pub fn analyse_game_measured(
        &self,
        game_id: i64,
        engine: &mut dyn Engine,
        cancel: Arc<AtomicBool>,
        mut on_progress: impl FnMut(usize, usize),
    ) -> Result<usize, ServiceError> {
        let (game, _pgn) = self.load_game(game_id)?;
        let fens = collect_fens(&game);
        let total = fens.len();

        let existing = self.store.get_analysis(game_id)?;
        if let Some(ref evals) = existing {
            if evals.len() == total {
                return Ok(0);
            }
        }

        let settings = self.get_settings()?;
        let limit = Limit::Depth(settings.depth);
        let mut evals = existing.filter(|e| e.len() < total).unwrap_or_default();
        let initial_len = evals.len();

        for fen in &fens[initial_len..] {
            if cancel.load(Ordering::Relaxed) {
                if !evals.is_empty() {
                    self.store.save_analysis(game_id, &evals)?;
                }
                return Err(ServiceError::Cancelled);
            }
            match analyse_position(engine, fen, limit) {
                Ok(analysis) => {
                    evals.push(analysis);
                    on_progress(evals.len(), total);
                }
                Err(err) => {
                    if !evals.is_empty() {
                        let _ = self.store.save_analysis(game_id, &evals);
                    }
                    return Err(err.into());
                }
            }
        }

        self.store.save_analysis(game_id, &evals)?;
        Ok(evals.len() - initial_len)
    }

    /// Partida e o PGN de onde ela saiu.
    fn load_game(&self, game_id: i64) -> Result<(Game, String), ServiceError> {
        let pgn = self
            .store
            .game_pgn(game_id)?
            .ok_or(ServiceError::NotFound(game_id))?;
        let mut games = parse_pgn(&pgn)?;
        if games.is_empty() {
            return Err(ServiceError::NotFound(game_id));
        }
        Ok((games.remove(0), pgn))
    }

    fn build_review_payload(
        &self,
        game_id: i64,
        game: &Game,
        pgn: String,
        evals: Option<&[Analysis]>,
    ) -> Result<ReviewPayload, ServiceError> {
        let review = evals.map(|e| classify(game, e, self.book)).transpose()?;
        let (analysed, accuracy_white, accuracy_black, ply_reviews) = match review {
            Some(r) => (
                true,
                Some(r.accuracy_white),
                Some(r.accuracy_black),
                r.plies.into_iter().map(Some).collect::<Vec<_>>(),
            ),
            None => (false, None, None, vec![None; game.moves.len()]),
        };

        // `position_evals[i]` é a posição antes do lance `i`; a última é a final.
        let position_evals: Vec<Option<PositionEval>> = match evals {
            Some(evals) => collect_fens(game)
                .iter()
                .zip(evals)
                .map(|(fen, eval)| Some(PositionEval::from_score(eval.score, turn_of(fen))))
                .collect(),
            None => vec![None; game.moves.len() + 1],
        };

        let plies = game
            .moves
            .iter()
            .zip(ply_reviews)
            .enumerate()
            .map(|(i, (m, rev))| PlyData {
                number: i + 1,
                color: m.color,
                san: m.san.clone(),
                uci: m.uci.clone(),
                fen_before: m.fen_before.clone(),
                fen_after: m.fen_after.clone(),
                clock_ms: m.clock_ms,
                review: rev,
                eval_after: position_evals[i + 1],
                best_san: evals.and_then(|e| san_of(&m.fen_before, &e[i].best_uci)),
            })
            .collect();

        Ok(ReviewPayload {
            game_id,
            white: game.headers.white.clone(),
            black: game.headers.black.clone(),
            white_elo: game.headers.white_elo,
            black_elo: game.headers.black_elo,
            user_color: self.user_color(game)?,
            result: game.headers.result.clone(),
            date: game.headers.date.clone(),
            link: game.headers.link.clone(),
            time_control: game.headers.time_control.clone(),
            opening: self.book.opening_of(game),
            analysed,
            accuracy_white,
            accuracy_black,
            initial_eval: position_evals[0],
            initial_fen: game.initial_fen.clone(),
            plies,
            pgn,
        })
    }

    fn user_color(&self, game: &Game) -> Result<Option<Color>, ServiceError> {
        let user = self.get_settings()?.chesscom_user.trim().to_lowercase();
        let is_user = |name: &str| !user.is_empty() && name.trim().to_lowercase() == user;
        Ok(if is_user(&game.headers.white) {
            Some(Color::White)
        } else if is_user(&game.headers.black) {
            Some(Color::Black)
        } else {
            None
        })
    }
}

fn empty_summary(analysed_positions: u32) -> SummaryOutput {
    SummaryOutput {
        ply_count: None,
        eco: None,
        opening: None,
        analysed_positions,
        accuracy_white: None,
        accuracy_black: None,
        white_book: None,
        white_best: None,
        white_excellent: None,
        white_good: None,
        white_inaccuracy: None,
        white_mistake: None,
        white_blunder: None,
        black_book: None,
        black_best: None,
        black_excellent: None,
        black_good: None,
        black_inaccuracy: None,
        black_mistake: None,
        black_blunder: None,
    }
}

fn compute_summary(pgn: &str, evals_json: Option<&str>, book: &OpeningBook) -> SummaryOutput {
    let Ok(mut games) = parse_pgn(pgn) else {
        return empty_summary(0);
    };
    let Some(game) = games.drain(..).next() else {
        return empty_summary(0);
    };
    let ply_count = Some(game.moves.len() as u32);
    let opening = book.opening_of(&game);
    let (eco, opening_name) = match opening {
        Some(o) => (Some(o.eco), Some(o.name)),
        None => (None, None),
    };
    let evals: Option<Vec<Analysis>> = evals_json.and_then(|j| serde_json::from_str(j).ok());
    let analysed_positions = evals.as_ref().map(|e| e.len() as u32).unwrap_or(0);
    let expected = game.moves.len() + 1;
    let mut out = empty_summary(analysed_positions);
    out.ply_count = ply_count;
    out.eco = eco;
    out.opening = opening_name;

    if let Some(e) = evals.as_deref().filter(|e| e.len() == expected) {
        if let Ok(review) = classify(&game, e, book) {
            out.accuracy_white = Some(review.accuracy_white);
            out.accuracy_black = Some(review.accuracy_black);
            let mut wb = [0u32; 7];
            let mut bb = [0u32; 7];
            for (mv, ply) in game.moves.iter().zip(&review.plies) {
                let idx = match ply.class {
                    MoveClass::Book => 0,
                    MoveClass::Best => 1,
                    MoveClass::Excellent => 2,
                    MoveClass::Good => 3,
                    MoveClass::Inaccuracy => 4,
                    MoveClass::Mistake => 5,
                    MoveClass::Blunder => 6,
                };
                match mv.color {
                    Color::White => wb[idx] += 1,
                    Color::Black => bb[idx] += 1,
                }
            }
            out.white_book = Some(wb[0]);
            out.white_best = Some(wb[1]);
            out.white_excellent = Some(wb[2]);
            out.white_good = Some(wb[3]);
            out.white_inaccuracy = Some(wb[4]);
            out.white_mistake = Some(wb[5]);
            out.white_blunder = Some(wb[6]);
            out.black_book = Some(bb[0]);
            out.black_best = Some(bb[1]);
            out.black_excellent = Some(bb[2]);
            out.black_good = Some(bb[3]);
            out.black_inaccuracy = Some(bb[4]);
            out.black_mistake = Some(bb[5]);
            out.black_blunder = Some(bb[6]);
        }
    }
    out
}

fn game_row_from_summary(row: GameSummaryRow, user_lower: &str) -> GameRow {
    let user_color = if user_lower.is_empty() {
        None
    } else if row.white.trim().to_lowercase() == user_lower {
        Some(Color::White)
    } else if row.black.trim().to_lowercase() == user_lower {
        Some(Color::Black)
    } else {
        None
    };

    let user_result = match user_color {
        None => None,
        Some(color) => match row.result.as_str() {
            "1/2-1/2" => Some(UserResult::Draw),
            "1-0" => Some(if color == Color::White {
                UserResult::Win
            } else {
                UserResult::Loss
            }),
            "0-1" => Some(if color == Color::Black {
                UserResult::Win
            } else {
                UserResult::Loss
            }),
            _ => None,
        },
    };

    let opening = match (row.eco, row.opening) {
        (Some(eco), Some(name)) => Some(Opening { eco, name }),
        _ => None,
    };

    let analysis = match row.ply_count {
        None => AnalysisStatus::Unsupported,
        Some(plies) => {
            let total = plies + 1;
            if row.analysed_positions == 0 {
                AnalysisStatus::None
            } else if let (Some(aw), Some(ab)) = (row.accuracy_white, row.accuracy_black) {
                AnalysisStatus::Complete {
                    accuracy_white: aw,
                    accuracy_black: ab,
                }
            } else {
                AnalysisStatus::Partial {
                    done: row.analysed_positions.min(total),
                    total,
                }
            }
        }
    };

    GameRow {
        id: row.id,
        white: row.white,
        black: row.black,
        white_elo: row.white_elo,
        black_elo: row.black_elo,
        result: row.result,
        date: row.date,
        time_control: row.time_control,
        user_color,
        user_result,
        opening,
        ply_count: row.ply_count,
        analysis,
    }
}

fn collect_fens(game: &Game) -> Vec<String> {
    let mut fens: Vec<String> = game.moves.iter().map(|m| m.fen_before.clone()).collect();
    if let Some(last) = game.moves.last() {
        fens.push(last.fen_after.clone());
    } else {
        fens.push(game.initial_fen.clone());
    }
    fens
}

fn turn_of(fen: &str) -> Color {
    if fen.split_whitespace().nth(1) == Some("b") {
        Color::Black
    } else {
        Color::White
    }
}

/// SAN de um lance UCI, com sufixo de xeque; `None` se vazio ou ilegal na posição.
fn san_of(fen: &str, uci: &str) -> Option<String> {
    let position = position_of(fen)?;
    let mv = uci.parse::<UciMove>().ok()?.to_move(&position).ok()?;
    Some(SanPlus::from_move(position, mv).to_string())
}

fn position_of(fen: &str) -> Option<Chess> {
    fen.parse::<Fen>()
        .ok()?
        .into_position(CastlingMode::Standard)
        .ok()
}

fn analyse_position(
    engine: &mut dyn Engine,
    fen: &str,
    limit: Limit,
) -> Result<Analysis, EngineError> {
    match engine.analyse(fen, limit) {
        Ok(a) => Ok(a),
        Err(EngineError::NoLegalMove) => {
            let is_mate = position_of(fen).is_some_and(|p| p.is_checkmate());
            Ok(Analysis {
                score: if is_mate {
                    Score::Mate(0)
                } else {
                    Score::Cp(0)
                },
                best_uci: String::new(),
                pv: Vec::new(),
                depth: 0,
            })
        }
        Err(e) => Err(e),
    }
}
