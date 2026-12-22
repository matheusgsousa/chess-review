//! Sincronização com a API pública do chess.com (somente leitura, sem credenciais).

use crate::pgn::parse_pgn;
use crate::store::{import_pgn, ImportReport, Store, StoreError};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteGame {
    pub url: String,
    pub pgn: String,
    pub end_time: i64,
}

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("falha de rede ao consultar o chess.com: {0}")]
    Network(String),
    #[error("resposta inesperada do chess.com: {0}")]
    BadResponse(String),
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub trait ChessComSource {
    fn games(&self, user: &str, year: u16, month: u8) -> Result<Vec<RemoteGame>, SyncError>;
}

#[derive(Deserialize)]
struct Archive {
    games: Vec<ArchiveGame>,
}

#[derive(Deserialize)]
struct ArchiveGame {
    url: String,
    pgn: Option<String>,
    #[serde(default)]
    end_time: i64,
}

/// Interpreta o JSON de `/pub/player/{user}/games/{AAAA}/{MM}`; ignora partidas sem PGN.
pub fn parse_archive(json: &str) -> Result<Vec<RemoteGame>, SyncError> {
    let archive: Archive =
        serde_json::from_str(json).map_err(|e| SyncError::BadResponse(e.to_string()))?;
    Ok(archive
        .games
        .into_iter()
        .filter_map(|g| {
            g.pgn.map(|pgn| RemoteGame {
                url: g.url,
                pgn,
                end_time: g.end_time,
            })
        })
        .collect())
}

/// Busca o mês atual e o anterior e importa as partidas novas.
pub fn sync_recent(
    source: &dyn ChessComSource,
    store: &Store,
    user: &str,
    today: (u16, u8),
) -> Result<ImportReport, SyncError> {
    let (y, m) = today;
    let previous = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
    let mut fetched = Vec::new();
    for (year, month) in [today, previous] {
        fetched.extend(source.games(user, year, month)?);
    }
    let mut report = ImportReport::default();
    for game in fetched {
        let parsed = parse_pgn(&game.pgn).map_err(StoreError::from)?;
        if parsed.len() == 1 && parsed[0].headers.link.is_none() && !game.url.is_empty() {
            report.total_games += 1;
            if store.insert_game_if_new(&game.url, &parsed[0].headers, game.pgn.trim())? {
                report.new_games += 1;
            }
        } else {
            let r = import_pgn(store, &game.pgn)?;
            report.new_games += r.new_games;
            report.total_games += r.total_games;
        }
    }
    Ok(report)
}

/// Cliente HTTP real da PubAPI.
pub struct HttpSource {
    agent: ureq::Agent,
    user_agent: String,
}

impl HttpSource {
    pub fn new(contact: &str) -> Self {
        Self {
            agent: ureq::Agent::new_with_defaults(),
            user_agent: format!("chess-review/0.1 ({contact})"),
        }
    }
}

impl ChessComSource for HttpSource {
    fn games(&self, user: &str, year: u16, month: u8) -> Result<Vec<RemoteGame>, SyncError> {
        if user.is_empty()
            || !user
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(SyncError::BadResponse(format!("usuário inválido: {user}")));
        }
        let url = format!(
            "https://api.chess.com/pub/player/{}/games/{year}/{month:02}",
            user.to_lowercase()
        );
        match self
            .agent
            .get(&url)
            .header("User-Agent", &self.user_agent)
            .call()
        {
            Ok(mut resp) => {
                let body = resp
                    .body_mut()
                    .read_to_string()
                    .map_err(|e| SyncError::Network(e.to_string()))?;
                parse_archive(&body)
            }
            Err(ureq::Error::StatusCode(404)) => Ok(vec![]),
            Err(e) => Err(SyncError::Network(e.to_string())),
        }
    }
}
