//! Livro de aberturas: conjunto de posições (EPD) alcançadas por linhas ECO conhecidas.

use crate::pgn::{parse_pgn, PgnError};
use std::collections::HashSet;

pub struct OpeningBook {
    positions: HashSet<String>,
}

/// Chave da posição: os 4 primeiros campos da FEN (sem contadores de lances).
pub fn epd_key(fen: &str) -> String {
    fen.split_whitespace().take(4).collect::<Vec<_>>().join(" ")
}

impl OpeningBook {
    pub fn empty() -> Self {
        Self {
            positions: HashSet::new(),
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
            let Some(pgn) = line.split('\t').nth(2) else {
                continue;
            };
            for game in parse_pgn(pgn)? {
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
}
