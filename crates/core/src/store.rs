//! Persistência local em SQLite: partidas (PGN), análises em cache e configurações.

use crate::engine::Analysis;
use crate::pgn::{parse_pgn, PgnError};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("erro no banco de dados local: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("erro ao serializar a análise: {0}")]
    Json(#[from] serde_json::Error),
    #[error("PGN inválido: {0}")]
    Pgn(#[from] PgnError),
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameRow {
    pub id: i64,
    pub key: String,
    pub white: String,
    pub black: String,
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    pub result: String,
    pub date: Option<String>,
    pub link: Option<String>,
    pub time_control: Option<String>,
    pub analysed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct ImportReport {
    pub new_games: usize,
    pub total_games: usize,
}

pub struct Store {
    conn: Connection,
}

const MIGRATIONS: &[&str] = &["CREATE TABLE games (
        id INTEGER PRIMARY KEY,
        key TEXT NOT NULL UNIQUE,
        white TEXT NOT NULL, black TEXT NOT NULL,
        white_elo INTEGER, black_elo INTEGER,
        result TEXT NOT NULL, date TEXT, link TEXT, time_control TEXT,
        pgn TEXT NOT NULL
     );
     CREATE TABLE analyses (
        game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
        evals_json TEXT NOT NULL
     );
     CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);"];

impl Store {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self, StoreError> {
        conn.pragma_update(None, "foreign_keys", true)?;
        let version: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as u32)?;
            tx.commit()?;
        }
        Ok(Self { conn })
    }

    /// Insere a partida se a chave ainda não existe. Retorna `true` quando era nova.
    pub fn insert_game_if_new(
        &self,
        key: &str,
        h: &crate::pgn::Headers,
        pgn: &str,
    ) -> Result<bool, StoreError> {
        let n = self.conn.execute(
            "INSERT OR IGNORE INTO games (key, white, black, white_elo, black_elo, result, date, link, time_control, pgn)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![key, h.white, h.black, h.white_elo, h.black_elo, h.result, h.date, h.link, h.time_control, pgn],
        )?;
        Ok(n > 0)
    }

    pub fn list_games(&self) -> Result<Vec<GameRow>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT g.id, g.key, g.white, g.black, g.white_elo, g.black_elo, g.result, g.date, g.link, g.time_control,
                    EXISTS(SELECT 1 FROM analyses a WHERE a.game_id = g.id)
             FROM games g ORDER BY g.date DESC, g.id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(GameRow {
                id: r.get(0)?,
                key: r.get(1)?,
                white: r.get(2)?,
                black: r.get(3)?,
                white_elo: r.get(4)?,
                black_elo: r.get(5)?,
                result: r.get(6)?,
                date: r.get(7)?,
                link: r.get(8)?,
                time_control: r.get(9)?,
                analysed: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn game_pgn(&self, id: i64) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT pgn FROM games WHERE id = ?1", [id], |r| r.get(0))
            .optional()?)
    }

    pub fn save_analysis(&self, game_id: i64, evals: &[Analysis]) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO analyses (game_id, evals_json) VALUES (?1, ?2)
             ON CONFLICT(game_id) DO UPDATE SET evals_json = excluded.evals_json",
            params![game_id, serde_json::to_string(evals)?],
        )?;
        Ok(())
    }

    pub fn get_analysis(&self, game_id: i64) -> Result<Option<Vec<Analysis>>, StoreError> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT evals_json FROM analyses WHERE game_id = ?1",
                [game_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(json.map(|j| serde_json::from_str(&j)).transpose()?)
    }

    /// Acrescenta o que existe no banco `other` e falta neste; o que já existe aqui prevalece.
    pub fn merge_from(&self, other: &Path) -> Result<(), StoreError> {
        drop(Self::open(other)?); // atualiza o esquema de `other`, se for antigo
        let path = other
            .to_str()
            .ok_or_else(|| rusqlite::Error::InvalidPath(other.to_path_buf()))?;
        self.conn.execute("ATTACH DATABASE ?1 AS other", [path])?;
        let merged = self.conn.execute_batch(
            "BEGIN;
             INSERT OR IGNORE INTO main.games
                    (key, white, black, white_elo, black_elo, result, date, link, time_control, pgn)
             SELECT key, white, black, white_elo, black_elo, result, date, link, time_control, pgn
               FROM other.games ORDER BY id;
             INSERT OR IGNORE INTO main.analyses (game_id, evals_json)
             SELECT g.id, a.evals_json
               FROM other.analyses a
               JOIN other.games og ON og.id = a.game_id
               JOIN main.games g ON g.key = og.key;
             INSERT OR IGNORE INTO main.settings (key, value)
             SELECT key, value FROM other.settings;
             COMMIT;",
        );
        if merged.is_err() && !self.conn.is_autocommit() {
            self.conn.execute_batch("ROLLBACK")?;
        }
        self.conn.execute("DETACH DATABASE other", [])?;
        Ok(merged?)
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

/// Importa um texto PGN (uma ou várias partidas). Tudo ou nada: PGN inválido não grava nada.
pub fn import_pgn(store: &Store, text: &str) -> Result<ImportReport, StoreError> {
    let games = parse_pgn(text)?;
    let mut report = ImportReport {
        new_games: 0,
        total_games: games.len(),
    };
    let chunks = split_raw_games(text);
    for (i, game) in games.iter().enumerate() {
        let raw = chunks.get(i).map(String::as_str).unwrap_or(text);
        let key = game
            .headers
            .link
            .clone()
            .unwrap_or_else(|| format!("pgn:{:016x}", fnv1a(raw.trim())));
        if store.insert_game_if_new(&key, &game.headers, raw.trim())? {
            report.new_games += 1;
        }
    }
    Ok(report)
}

/// Separa o texto em blocos por partida (mesma regra de `parse_pgn`: cabeçalho após movimentos inicia outra).
fn split_raw_games(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut in_headers = false;
    for line in text.lines() {
        let t = line.trim();
        let is_tag = t.starts_with('[') && t.ends_with(']');
        if is_tag && !in_headers {
            out.push(String::new());
        }
        if !is_tag && !t.is_empty() {
            in_headers = false;
        } else if is_tag {
            in_headers = true;
        }
        if out.is_empty() && !t.is_empty() {
            out.push(String::new());
        }
        if let Some(cur) = out.last_mut() {
            cur.push_str(line);
            cur.push('\n');
        }
    }
    out
}

fn fnv1a(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    })
}
