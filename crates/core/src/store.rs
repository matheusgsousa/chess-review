//! Persistência local em SQLite: partidas (PGN), análises em cache e configurações.

use crate::engine::Analysis;
use crate::pgn::{read_games, PgnError};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashSet;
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

#[derive(Debug, Clone, PartialEq)]
pub struct SummaryOutput {
    pub ply_count: Option<u32>,
    pub eco: Option<String>,
    pub opening: Option<String>,
    pub analysed_positions: u32,
    pub accuracy_white: Option<f32>,
    pub accuracy_black: Option<f32>,
    pub white_book: Option<u32>,
    pub white_best: Option<u32>,
    pub white_excellent: Option<u32>,
    pub white_good: Option<u32>,
    pub white_inaccuracy: Option<u32>,
    pub white_mistake: Option<u32>,
    pub white_blunder: Option<u32>,
    pub white_brilliant: Option<u32>,
    pub white_great: Option<u32>,
    pub white_forced: Option<u32>,
    pub white_miss: Option<u32>,
    pub black_book: Option<u32>,
    pub black_best: Option<u32>,
    pub black_excellent: Option<u32>,
    pub black_good: Option<u32>,
    pub black_inaccuracy: Option<u32>,
    pub black_mistake: Option<u32>,
    pub black_blunder: Option<u32>,
    pub black_brilliant: Option<u32>,
    pub black_great: Option<u32>,
    pub black_forced: Option<u32>,
    pub black_miss: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameSummaryRow {
    pub id: i64,
    pub white: String,
    pub black: String,
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    pub result: String,
    pub date: Option<String>,
    pub time_control: Option<String>,
    pub ply_count: Option<u32>,
    pub eco: Option<String>,
    pub opening: Option<String>,
    pub analysed_positions: u32,
    pub accuracy_white: Option<f32>,
    pub accuracy_black: Option<f32>,
    pub white_book: Option<u32>,
    pub white_best: Option<u32>,
    pub white_excellent: Option<u32>,
    pub white_good: Option<u32>,
    pub white_inaccuracy: Option<u32>,
    pub white_mistake: Option<u32>,
    pub white_blunder: Option<u32>,
    pub white_brilliant: Option<u32>,
    pub white_great: Option<u32>,
    pub white_forced: Option<u32>,
    pub white_miss: Option<u32>,
    pub black_book: Option<u32>,
    pub black_best: Option<u32>,
    pub black_excellent: Option<u32>,
    pub black_good: Option<u32>,
    pub black_inaccuracy: Option<u32>,
    pub black_mistake: Option<u32>,
    pub black_blunder: Option<u32>,
    pub black_brilliant: Option<u32>,
    pub black_great: Option<u32>,
    pub black_forced: Option<u32>,
    pub black_miss: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct ImportReport {
    pub new_games: usize,
    pub total_games: usize,
    pub skipped_variants: usize,
    pub skipped_unreadable: usize,
}

pub struct Store {
    conn: Connection,
}

const MIGRATIONS: &[&str] = &[
    "CREATE TABLE games (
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
     CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    "CREATE TABLE game_summaries (
        game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
        version INTEGER NOT NULL,
        ply_count INTEGER,
        eco TEXT,
        opening TEXT,
        analysed_positions INTEGER NOT NULL,
        accuracy_white REAL,
        accuracy_black REAL,
        CHECK ((eco IS NULL) = (opening IS NULL)),
        CHECK ((accuracy_white IS NULL) = (accuracy_black IS NULL))
    );
    CREATE TRIGGER analyses_inserted AFTER INSERT ON analyses BEGIN
        DELETE FROM game_summaries WHERE game_id = NEW.game_id;
    END;
    CREATE TRIGGER analyses_updated AFTER UPDATE ON analyses BEGIN
        DELETE FROM game_summaries WHERE game_id = NEW.game_id;
    END;
    CREATE TABLE sync_months (
        username TEXT NOT NULL,
        month TEXT NOT NULL
            CHECK (month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND substr(month, 6) BETWEEN '01' AND '12'),
        synced_at INTEGER NOT NULL,
        PRIMARY KEY (username, month)
    );
    DELETE FROM analyses WHERE game_id IN (
        SELECT id FROM games
         WHERE instr(pgn, '[FEN \"') > 0
           AND instr(pgn, '[FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq ') = 0
    );",
    "ALTER TABLE game_summaries ADD COLUMN white_book INTEGER;
     ALTER TABLE game_summaries ADD COLUMN white_best INTEGER;
     ALTER TABLE game_summaries ADD COLUMN white_excellent INTEGER;
     ALTER TABLE game_summaries ADD COLUMN white_good INTEGER;
     ALTER TABLE game_summaries ADD COLUMN white_inaccuracy INTEGER;
     ALTER TABLE game_summaries ADD COLUMN white_mistake INTEGER;
     ALTER TABLE game_summaries ADD COLUMN white_blunder INTEGER;
     ALTER TABLE game_summaries ADD COLUMN black_book INTEGER;
     ALTER TABLE game_summaries ADD COLUMN black_best INTEGER;
     ALTER TABLE game_summaries ADD COLUMN black_excellent INTEGER;
     ALTER TABLE game_summaries ADD COLUMN black_good INTEGER;
     ALTER TABLE game_summaries ADD COLUMN black_inaccuracy INTEGER;
     ALTER TABLE game_summaries ADD COLUMN black_mistake INTEGER;
     ALTER TABLE game_summaries ADD COLUMN black_blunder INTEGER;",
    "ALTER TABLE game_summaries ADD COLUMN white_brilliant INTEGER;
     ALTER TABLE game_summaries ADD COLUMN white_great INTEGER;
     ALTER TABLE game_summaries ADD COLUMN white_forced INTEGER;
     ALTER TABLE game_summaries ADD COLUMN white_miss INTEGER;
     ALTER TABLE game_summaries ADD COLUMN black_brilliant INTEGER;
     ALTER TABLE game_summaries ADD COLUMN black_great INTEGER;
     ALTER TABLE game_summaries ADD COLUMN black_forced INTEGER;
     ALTER TABLE game_summaries ADD COLUMN black_miss INTEGER;
     CREATE TRIGGER analyses_deleted AFTER DELETE ON analyses BEGIN
         DELETE FROM game_summaries WHERE game_id = OLD.game_id;
     END;",
];

impl Store {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self, StoreError> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let version: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if (version as usize) < MIGRATIONS.len() {
            conn.execute_batch("BEGIN IMMEDIATE")?;
            let res = (|| -> Result<(), StoreError> {
                let current: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
                for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
                    conn.execute_batch(sql)?;
                    conn.pragma_update(None, "user_version", (i + 1) as u32)?;
                }
                Ok(())
            })();
            match res {
                Ok(()) => conn.execute_batch("COMMIT")?,
                Err(err) => {
                    let _ = conn.execute_batch("ROLLBACK");
                    return Err(err);
                }
            }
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

    fn populate_missing_in_tx(
        &self,
        version: u32,
        limit: usize,
        compute: &impl Fn(&str, Option<&str>) -> SummaryOutput,
    ) -> Result<usize, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT g.id, g.pgn, a.evals_json
               FROM games g
               LEFT JOIN analyses a ON a.game_id = g.id
               LEFT JOIN game_summaries s ON s.game_id = g.id
              WHERE s.game_id IS NULL OR s.version != ?1
              ORDER BY g.id
              LIMIT ?2",
        )?;
        let pending: Vec<(i64, String, Option<String>)> = stmt
            .query_map(params![version, limit as i64], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<Result<_, _>>()?;
        drop(stmt);

        if pending.is_empty() {
            return Ok(0);
        }

        let mut insert = self.conn.prepare(
            "INSERT OR REPLACE INTO game_summaries
                (game_id, version, ply_count, eco, opening, analysed_positions, accuracy_white, accuracy_black,
                 white_book, white_best, white_excellent, white_good, white_inaccuracy, white_mistake, white_blunder,
                 white_brilliant, white_great, white_forced, white_miss,
                 black_book, black_best, black_excellent, black_good, black_inaccuracy, black_mistake, black_blunder,
                 black_brilliant, black_great, black_forced, black_miss)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30)",
        )?;
        for (game_id, pgn, evals_json) in &pending {
            let s = compute(pgn, evals_json.as_deref());
            insert.execute(params![
                game_id,
                version,
                s.ply_count,
                s.eco,
                s.opening,
                s.analysed_positions,
                s.accuracy_white,
                s.accuracy_black,
                s.white_book,
                s.white_best,
                s.white_excellent,
                s.white_good,
                s.white_inaccuracy,
                s.white_mistake,
                s.white_blunder,
                s.white_brilliant,
                s.white_great,
                s.white_forced,
                s.white_miss,
                s.black_book,
                s.black_best,
                s.black_excellent,
                s.black_good,
                s.black_inaccuracy,
                s.black_mistake,
                s.black_blunder,
                s.black_brilliant,
                s.black_great,
                s.black_forced,
                s.black_miss,
            ])?;
        }
        Ok(pending.len())
    }

    /// Preenche até `limit` resumos ausentes ou com versão diferente em uma transação `IMMEDIATE`.
    pub fn populate_summaries_batch(
        &self,
        version: u32,
        limit: usize,
        compute: impl Fn(&str, Option<&str>) -> SummaryOutput,
    ) -> Result<usize, StoreError> {
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        let res = self.populate_missing_in_tx(version, limit, &compute);
        match res {
            Ok(n) => {
                self.conn.execute_batch("COMMIT")?;
                Ok(n)
            }
            Err(err) => {
                let _ = self.conn.execute_batch("ROLLBACK");
                Err(err)
            }
        }
    }

    /// Preenche os resumos pendentes e lista todas as partidas em leitura consistente.
    pub fn populate_and_list_game_summaries(
        &self,
        version: u32,
        batch_size: usize,
        compute: impl Fn(&str, Option<&str>) -> SummaryOutput,
    ) -> Result<Vec<GameSummaryRow>, StoreError> {
        loop {
            let filled = self.populate_summaries_batch(version, batch_size, &compute)?;
            if filled < batch_size {
                break;
            }
        }
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        let res = (|| -> Result<Vec<GameSummaryRow>, StoreError> {
            while self.populate_missing_in_tx(version, batch_size, &compute)? > 0 {}
            self.list_game_summaries()
        })();
        match res {
            Ok(rows) => {
                self.conn.execute_batch("COMMIT")?;
                Ok(rows)
            }
            Err(err) => {
                let _ = self.conn.execute_batch("ROLLBACK");
                Err(err)
            }
        }
    }

    pub fn list_game_summaries(&self) -> Result<Vec<GameSummaryRow>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT g.id, g.white, g.black, g.white_elo, g.black_elo, g.result, g.date, g.time_control,
                    s.ply_count, s.eco, s.opening, COALESCE(s.analysed_positions, 0), s.accuracy_white, s.accuracy_black,
                    s.white_book, s.white_best, s.white_excellent, s.white_good, s.white_inaccuracy, s.white_mistake, s.white_blunder,
                    s.white_brilliant, s.white_great, s.white_forced, s.white_miss,
                    s.black_book, s.black_best, s.black_excellent, s.black_good, s.black_inaccuracy, s.black_mistake, s.black_blunder,
                    s.black_brilliant, s.black_great, s.black_forced, s.black_miss
               FROM games g
               LEFT JOIN game_summaries s ON s.game_id = g.id
              ORDER BY CASE WHEN g.date GLOB '[0-9][0-9][0-9][0-9]*' THEN 0 ELSE 1 END, g.date DESC, g.id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(GameSummaryRow {
                id: r.get(0)?,
                white: r.get(1)?,
                black: r.get(2)?,
                white_elo: r.get(3)?,
                black_elo: r.get(4)?,
                result: r.get(5)?,
                date: r.get(6)?,
                time_control: r.get(7)?,
                ply_count: r.get(8)?,
                eco: r.get(9)?,
                opening: r.get(10)?,
                analysed_positions: r.get(11)?,
                accuracy_white: r.get(12)?,
                accuracy_black: r.get(13)?,
                white_book: r.get(14)?,
                white_best: r.get(15)?,
                white_excellent: r.get(16)?,
                white_good: r.get(17)?,
                white_inaccuracy: r.get(18)?,
                white_mistake: r.get(19)?,
                white_blunder: r.get(20)?,
                white_brilliant: r.get(21)?,
                white_great: r.get(22)?,
                white_forced: r.get(23)?,
                white_miss: r.get(24)?,
                black_book: r.get(25)?,
                black_best: r.get(26)?,
                black_excellent: r.get(27)?,
                black_good: r.get(28)?,
                black_inaccuracy: r.get(29)?,
                black_mistake: r.get(30)?,
                black_blunder: r.get(31)?,
                black_brilliant: r.get(32)?,
                black_great: r.get(33)?,
                black_forced: r.get(34)?,
                black_miss: r.get(35)?,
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

    pub fn delete_analysis(&self, game_id: i64) -> Result<(), StoreError> {
        self.conn
            .execute("DELETE FROM analyses WHERE game_id = ?1", [game_id])?;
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

    pub fn synced_months(&self, username: &str) -> Result<HashSet<String>, StoreError> {
        let user = username.trim().to_lowercase();
        let mut stmt = self
            .conn
            .prepare("SELECT month FROM sync_months WHERE username = ?1")?;
        let rows = stmt
            .query_map([user], |r| r.get::<_, String>(0))?
            .collect::<Result<HashSet<_>, _>>()?;
        Ok(rows)
    }

    /// Grava todas as partidas de um mês (e, se fechado, marca em `sync_months`) em uma transação `IMMEDIATE`.
    pub fn save_month_games(
        &self,
        username: &str,
        month: &str,
        closed_synced_at: Option<i64>,
        games: &[(String, crate::pgn::Headers, String)],
    ) -> Result<usize, StoreError> {
        let user = username.trim().to_lowercase();
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        let res = (|| -> Result<usize, StoreError> {
            let mut new_games = 0usize;
            {
                let mut stmt = self.conn.prepare(
                    "INSERT OR IGNORE INTO games
                        (key, white, black, white_elo, black_elo, result, date, link, time_control, pgn)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                )?;
                for (key, h, pgn) in games {
                    let n = stmt.execute(params![
                        key,
                        h.white,
                        h.black,
                        h.white_elo,
                        h.black_elo,
                        h.result,
                        h.date,
                        h.link,
                        h.time_control,
                        pgn
                    ])?;
                    if n > 0 {
                        new_games += 1;
                    }
                }
            }
            if let Some(synced_at) = closed_synced_at {
                self.conn.execute(
                    "INSERT OR REPLACE INTO sync_months (username, month, synced_at) VALUES (?1, ?2, ?3)",
                    params![user, month, synced_at],
                )?;
            }
            Ok(new_games)
        })();
        match res {
            Ok(n) => {
                self.conn.execute_batch("COMMIT")?;
                Ok(n)
            }
            Err(err) => {
                let _ = self.conn.execute_batch("ROLLBACK");
                Err(err)
            }
        }
    }
}

/// Importa um texto PGN (uma ou várias partidas), pulando variantes e PGNs ilegíveis.
/// Se nenhuma partida for legível, retorna erro sem gravar nada.
pub fn import_pgn(store: &Store, text: &str) -> Result<ImportReport, StoreError> {
    let raw_games = read_games(text);
    if raw_games.is_empty() {
        return Err(StoreError::Pgn(PgnError::Empty));
    }
    let mut report = ImportReport::default();
    let mut first_error: Option<PgnError> = None;
    for raw in raw_games {
        match raw.game {
            Ok(game) => {
                report.total_games += 1;
                let trimmed = raw.text.trim();
                let key = game
                    .headers
                    .link
                    .clone()
                    .unwrap_or_else(|| format!("pgn:{:016x}", fnv1a(trimmed)));
                if store.insert_game_if_new(&key, &game.headers, trimmed)? {
                    report.new_games += 1;
                }
            }
            Err(err) => {
                if matches!(err, PgnError::UnsupportedVariant { .. }) {
                    report.skipped_variants += 1;
                } else {
                    report.skipped_unreadable += 1;
                }
                if first_error.is_none() {
                    first_error = Some(err);
                }
            }
        }
    }
    if report.total_games == 0 {
        return Err(StoreError::Pgn(first_error.unwrap_or(PgnError::Empty)));
    }
    Ok(report)
}

pub(crate) fn fnv1a(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    })
}
