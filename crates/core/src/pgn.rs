//! Leitura de PGN do chess.com: cabeçalhos, lances (SAN/UCI), FEN antes/depois e relógio.

use shakmaty::fen::Fen;
use shakmaty::san::San;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color as SColor, EnPassantMode, Position};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Color {
    White,
    Black,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Headers {
    pub white: String,
    pub black: String,
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    pub result: String,
    pub date: Option<String>,
    pub link: Option<String>,
    pub eco: Option<String>,
    pub time_control: Option<String>,
    /// Todas as tags, na ordem original.
    pub raw: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ply {
    pub san: String,
    pub uci: String,
    pub fen_before: String,
    pub fen_after: String,
    pub clock_ms: Option<u32>,
    pub color: Color,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub headers: Headers,
    pub moves: Vec<Ply>,
}

#[derive(Debug, thiserror::Error)]
pub enum PgnError {
    #[error("nenhuma partida encontrada no PGN")]
    Empty,
    #[error("lance ilegal ou inválido \"{san}\" (lance {number}) na partida {game}")]
    IllegalMove {
        san: String,
        number: usize,
        game: usize,
    },
}

/// Lê um ou mais jogos de um texto PGN.
pub fn parse_pgn(text: &str) -> Result<Vec<Game>, PgnError> {
    let blocks = split_games(text);
    if blocks.is_empty() {
        return Err(PgnError::Empty);
    }
    blocks
        .into_iter()
        .enumerate()
        .map(|(i, (tags, movetext))| {
            let headers = build_headers(tags);
            let moves = parse_moves(&movetext, i + 1)?;
            Ok(Game { headers, moves })
        })
        .collect()
}

type Block = (Vec<(String, String)>, String);

fn split_games(text: &str) -> Vec<Block> {
    let mut games: Vec<Block> = Vec::new();
    let mut in_headers = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            if !in_headers {
                games.push((Vec::new(), String::new()));
                in_headers = true;
            }
            if let Some(tag) = parse_tag(t) {
                games.last_mut().unwrap().0.push(tag);
            }
        } else {
            in_headers = false;
            if t.is_empty() {
                continue;
            }
            match games.last_mut() {
                Some(g) => {
                    g.1.push_str(t);
                    g.1.push(' ');
                }
                None => games.push((Vec::new(), format!("{t} "))),
            }
        }
    }
    games.retain(|(tags, mt)| !tags.is_empty() || !mt.trim().is_empty());
    games
}

fn parse_tag(line: &str) -> Option<(String, String)> {
    let inner = &line[1..line.len() - 1];
    let (name, rest) = inner.split_once(' ')?;
    let value = rest.trim().trim_matches('"');
    Some((name.to_string(), value.to_string()))
}

fn build_headers(tags: Vec<(String, String)>) -> Headers {
    let get = |k: &str| tags.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    Headers {
        white: get("White").unwrap_or_default(),
        black: get("Black").unwrap_or_default(),
        white_elo: get("WhiteElo").and_then(|v| v.parse().ok()),
        black_elo: get("BlackElo").and_then(|v| v.parse().ok()),
        result: get("Result").unwrap_or_else(|| "*".into()),
        date: get("Date"),
        link: get("Link"),
        eco: get("ECO"),
        time_control: get("TimeControl"),
        raw: tags,
    }
}

fn parse_moves(movetext: &str, game: usize) -> Result<Vec<Ply>, PgnError> {
    let mut plies: Vec<Ply> = Vec::new();
    let mut pos = Chess::default();
    let chars: Vec<char> = movetext.chars().collect();
    let mut i = 0;
    let mut token = String::new();
    let mut depth = 0usize; // variações

    fn flush(
        token: &mut String,
        pos: &mut Chess,
        plies: &mut Vec<Ply>,
        depth: usize,
        game: usize,
    ) -> Result<(), PgnError> {
        let t = std::mem::take(token);
        if t.is_empty() || depth > 0 {
            return Ok(());
        }
        let Some(san_text) = clean_move_token(&t) else {
            return Ok(());
        };
        let number = plies.len() / 2 + 1;
        let illegal = || PgnError::IllegalMove {
            san: san_text.to_string(),
            number,
            game,
        };
        let san = San::from_ascii(san_text.as_bytes()).map_err(|_| illegal())?;
        let mv = san.to_move(pos).map_err(|_| illegal())?;
        let fen_before = fen_of(pos);
        let color = if pos.turn() == SColor::White {
            Color::White
        } else {
            Color::Black
        };
        let uci = UciMove::from_move(mv, CastlingMode::Standard).to_string();
        let next = pos.clone().play(mv).map_err(|_| illegal())?;
        plies.push(Ply {
            san: san_text.to_string(),
            uci,
            fen_before,
            fen_after: fen_of(&next),
            clock_ms: None,
            color,
        });
        *pos = next;
        Ok(())
    }

    while i < chars.len() {
        match chars[i] {
            '{' => {
                flush(&mut token, &mut pos, &mut plies, depth, game)?;
                let start = i + 1;
                while i < chars.len() && chars[i] != '}' {
                    i += 1;
                }
                let comment: String = chars[start..i.min(chars.len())].iter().collect();
                if depth == 0 {
                    if let (Some(ms), Some(last)) = (clock_from_comment(&comment), plies.last_mut())
                    {
                        last.clock_ms = Some(ms);
                    }
                }
            }
            ';' => {
                flush(&mut token, &mut pos, &mut plies, depth, game)?;
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '(' => {
                flush(&mut token, &mut pos, &mut plies, depth, game)?;
                depth += 1;
            }
            ')' => {
                depth = depth.saturating_sub(1);
            }
            c if c.is_whitespace() => flush(&mut token, &mut pos, &mut plies, depth, game)?,
            c => token.push(c),
        }
        i += 1;
    }
    flush(&mut token, &mut pos, &mut plies, depth, game)?;
    Ok(plies)
}

/// Remove numeração ("12.", "12...", "12.e4"), NAGs, resultados e anotações (!?).
fn clean_move_token(t: &str) -> Option<&str> {
    if matches!(t, "1-0" | "0-1" | "1/2-1/2" | "*") || t.starts_with('$') {
        return None;
    }
    let t = match t.find(|c: char| !c.is_ascii_digit()) {
        Some(p) if t[p..].starts_with('.') => t[p..].trim_start_matches('.'),
        _ => t,
    };
    let t = t.trim_end_matches(['!', '?']);
    if t.is_empty() || t.chars().all(|c| c.is_ascii_digit()) {
        None
    } else {
        Some(t)
    }
}

fn fen_of(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

fn clock_from_comment(comment: &str) -> Option<u32> {
    let start = comment.find("[%clk ")? + 6;
    let value = comment[start..].split(']').next()?.trim();
    let mut secs = 0.0f64;
    for part in value.split(':') {
        secs = secs * 60.0 + part.parse::<f64>().ok()?;
    }
    Some((secs * 1000.0).round() as u32)
}
