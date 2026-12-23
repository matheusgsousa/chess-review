//! Livro de aberturas: conjunto de posições (EPD) alcançadas por linhas ECO conhecidas.

use crate::pgn::{parse_pgn, Game, PgnError};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Opening {
    pub eco: String,
    pub name: String,
}

pub struct OpeningBook {
    positions: HashSet<String>,
    /// Posições que encerram uma linha, com o nome dela.
    openings: HashMap<String, Opening>,
}

/// Chave da posição: os 4 primeiros campos da FEN (sem contadores de lances).
pub fn epd_key(fen: &str) -> String {
    fen.split_whitespace().take(4).collect::<Vec<_>>().join(" ")
}

impl OpeningBook {
    pub fn empty() -> Self {
        Self {
            positions: HashSet::new(),
            openings: HashMap::new(),
        }
    }

    /// Lê o formato TSV do dataset `lichess-org/chess-openings` (`eco<TAB>name<TAB>pgn`).
    pub fn from_tsv(tsv: &str) -> Result<Self, PgnError> {
        let mut book = Self::empty();
        book.add_tsv(tsv)?;
        Ok(book)
    }

    fn add_tsv(&mut self, tsv: &str) -> Result<(), PgnError> {
        for line in tsv.lines().skip(1) {
            let mut columns = line.split('\t');
            let (Some(eco), Some(name), Some(pgn)) =
                (columns.next(), columns.next(), columns.next())
            else {
                continue;
            };
            for game in parse_pgn(pgn)? {
                if let Some(last) = game.moves.last() {
                    self.openings.insert(
                        epd_key(&last.fen_after),
                        Opening {
                            eco: eco.to_string(),
                            name: name.to_string(),
                        },
                    );
                }
                for ply in game.moves {
                    self.positions.insert(epd_key(&ply.fen_after));
                }
            }
        }
        Ok(())
    }

    /// Tabela ECO embutida no binário (dataset aberto lichess `chess-openings`, CC0).
    pub fn embedded() -> Self {
        let mut book = Self::empty();
        for tsv in [
            include_str!("../data/a.tsv"),
            include_str!("../data/b.tsv"),
            include_str!("../data/c.tsv"),
            include_str!("../data/d.tsv"),
            include_str!("../data/e.tsv"),
        ] {
            book.add_tsv(tsv).expect("tabela ECO embutida válida");
        }
        book
    }

    pub fn contains_fen(&self, fen: &str) -> bool {
        self.positions.contains(&epd_key(fen))
    }

    /// Abertura mais específica alcançada: a última posição da partida que encerra uma linha.
    pub fn opening_of(&self, game: &Game) -> Option<Opening> {
        game.moves
            .iter()
            .rev()
            .find_map(|ply| self.openings.get(&epd_key(&ply.fen_after)))
            .cloned()
    }
}
