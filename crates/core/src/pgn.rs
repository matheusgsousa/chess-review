//! Leitura de PGN do chess.com: cabeçalhos, lances (SAN/UCI), FEN antes/depois e relógio.

use shakmaty::fen::Fen;
use shakmaty::san::San;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color as SColor, EnPassantMode, Position, PositionErrorKinds};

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
    pub initial_fen: String,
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
    #[error("FEN inválida na partida {game}")]
    InvalidFen { game: usize },
    #[error("variante não suportada \"{name}\" na partida {game}")]
    UnsupportedVariant { name: String, game: usize },
}

#[derive(Debug)]
pub struct RawGame {
    pub text: String,
    pub game: Result<Game, PgnError>,
}

/// Uma entrada por partida do texto. Uma ilegível não afeta as outras.
pub fn read_games(text: &str) -> Vec<RawGame> {
    split_blocks(text)
        .into_iter()
        .enumerate()
        .map(|(i, (raw_text, tags, movetext))| {
            let game = parse_single_game(tags, &movetext, i + 1);
            RawGame {
                text: raw_text,
                game,
            }
        })
        .collect()
}

/// Lê um ou mais jogos de um texto PGN. Falha na primeira partida ilegível.
pub fn parse_pgn(text: &str) -> Result<Vec<Game>, PgnError> {
    let raw = read_games(text);
    if raw.is_empty() {
        return Err(PgnError::Empty);
    }
    raw.into_iter().map(|r| r.game).collect()
}

/// Lê só a primeira partida do texto; as outras, mesmo ilegíveis, não importam.
pub fn first_game(text: &str) -> Result<Game, PgnError> {
    read_games(text)
        .into_iter()
        .next()
        .map_or(Err(PgnError::Empty), |raw| raw.game)
}

fn parse_single_game(
    tags: Vec<(String, String)>,
    movetext: &str,
    game_num: usize,
) -> Result<Game, PgnError> {
    let headers = build_headers(tags);
    if let Some((_, variant)) = headers.raw.iter().find(|(k, _)| k == "Variant") {
        let lower = variant.trim().to_ascii_lowercase();
        if !matches!(lower.as_str(), "standard" | "chess" | "from position") {
            return Err(PgnError::UnsupportedVariant {
                name: variant.clone(),
                game: game_num,
            });
        }
    }

    let pos = if let Some((_, fen_str)) = headers.raw.iter().find(|(k, _)| k == "FEN") {
        let fen: Fen = fen_str
            .trim()
            .parse()
            .map_err(|_| PgnError::InvalidFen { game: game_num })?;
        fen.into_position::<Chess>(CastlingMode::Standard)
            .map_err(|err| {
                if err
                    .kinds()
                    .contains(PositionErrorKinds::INVALID_CASTLING_RIGHTS)
                {
                    PgnError::UnsupportedVariant {
                        name: "Chess960".to_string(),
                        game: game_num,
                    }
                } else {
                    PgnError::InvalidFen { game: game_num }
                }
            })?
    } else {
        Chess::default()
    };

    let initial_fen = fen_of(&pos);
    let moves = parse_moves(pos, movetext, game_num)?;
    Ok(Game {
        headers,
        initial_fen,
        moves,
    })
}

type Block = (String, Vec<(String, String)>, String);

fn split_blocks(text: &str) -> Vec<Block> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut games: Vec<Block> = Vec::new();
    let mut in_headers = false;
    let mut in_brace_comment = false;
    let mut after_blank = false;
    let mut offset = 0;
    for raw_line in text.split_inclusive('\n') {
        let rest = &text[offset..];
        offset += raw_line.len();
        let line = raw_line.trim_end_matches(['\r', '\n']);
        let t = line.trim();
        // Comentário sem fecho: a partida seguinte começa no próximo cabeçalho.
        if in_brace_comment && after_blank && is_header(t) && !closes_comment(rest) {
            in_brace_comment = false;
        }
        after_blank = t.is_empty();
        let is_tag = !in_brace_comment && t.starts_with('[') && t.ends_with(']');
        if is_tag {
            if !in_headers {
                games.push((String::new(), Vec::new(), String::new()));
                in_headers = true;
            }
            let cur = games.last_mut().unwrap();
            cur.0.push_str(line);
            cur.0.push('\n');
            if let Some(tag) = parse_tag(t) {
                cur.1.push(tag);
            }
        } else {
            in_headers = false;
            for ch in line.chars() {
                if in_brace_comment {
                    if ch == '}' {
                        in_brace_comment = false;
                    }
                } else if ch == ';' {
                    break;
                } else if ch == '{' {
                    in_brace_comment = true;
                }
            }
            if t.is_empty() {
                if let Some(cur) = games.last_mut() {
                    cur.0.push_str(line);
                    cur.0.push('\n');
                    cur.2.push('\n');
                }
                continue;
            }
            match games.last_mut() {
                Some(g) => {
                    g.0.push_str(line);
                    g.0.push('\n');
                    g.2.push_str(line);
                    g.2.push('\n');
                }
                None => games.push((format!("{line}\n"), Vec::new(), format!("{line}\n"))),
            }
        }
    }
    games.retain(|(_, tags, mt)| !tags.is_empty() || !mt.trim().is_empty());
    games
}

/// `[Nome "valor"]`, e não um comando de comentário como `[%clk 0:01:00]`.
fn is_header(line: &str) -> bool {
    line.strip_prefix('[')
        .and_then(|l| l.strip_suffix("\"]"))
        .and_then(|l| l.split_once(" \""))
        .is_some_and(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// O comentário aberto antes de `rest` fecha nele. Comentários não se aninham: se
/// outro abre primeiro, o anterior ficou sem fecho.
fn closes_comment(rest: &str) -> bool {
    rest.find(['{', '}'])
        .is_some_and(|i| rest[i..].starts_with('}'))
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

fn parse_moves(mut pos: Chess, movetext: &str, game: usize) -> Result<Vec<Ply>, PgnError> {
    let mut plies: Vec<Ply> = Vec::new();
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
        let normalized;
        let san_bytes = if let Some(rest) = san_text.strip_prefix("0-0-0") {
            normalized = format!("O-O-O{rest}");
            normalized.as_bytes()
        } else if let Some(rest) = san_text.strip_prefix("0-0") {
            normalized = format!("O-O{rest}");
            normalized.as_bytes()
        } else {
            san_text.as_bytes()
        };
        let san = San::from_ascii(san_bytes).map_err(|_| illegal())?;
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
