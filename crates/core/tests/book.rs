use chess_review_core::book::{Opening, OpeningBook};
use chess_review_core::pgn::parse_pgn;

const TSV: &str = "eco\tname\tpgn
C20\tKing's Pawn Game\t1. e4 e5
C60\tRuy Lopez\t1. e4 e5 2. Nf3 Nc6 3. Bb5
D06\tQueen's Gambit\t1. d4 d5 2. c4
";

fn opening_of(book: &OpeningBook, moves: &str) -> Option<(String, String)> {
    let game = parse_pgn(moves).unwrap().remove(0);
    book.opening_of(&game)
        .map(|Opening { eco, name }| (eco, name))
}

fn found(eco: &str, name: &str) -> Option<(String, String)> {
    Some((eco.to_string(), name.to_string()))
}

#[test]
fn a_abertura_e_a_ultima_linha_conhecida_alcancada() {
    let book = OpeningBook::from_tsv(TSV).unwrap();

    assert_eq!(
        opening_of(&book, "1. e4 e5 2. Nf3 Nc6 3. Bb5 h6 4. O-O *"),
        found("C60", "Ruy Lopez")
    );
    // Passa pelo meio de uma linha mais longa sem chegar ao fim dela.
    assert_eq!(
        opening_of(&book, "1. e4 e5 2. Nf3 Nc6 3. a3 *"),
        found("C20", "King's Pawn Game")
    );
}

#[test]
fn a_ordem_dos_lances_nao_importa() {
    let book = OpeningBook::from_tsv(TSV).unwrap();

    assert_eq!(
        opening_of(&book, "1. c4 d5 2. d4 *"),
        found("D06", "Queen's Gambit")
    );
}

#[test]
fn sem_linha_conhecida_nao_ha_abertura() {
    let book = OpeningBook::from_tsv(TSV).unwrap();

    assert_eq!(opening_of(&book, "1. h4 h5 *"), None);
    assert_eq!(opening_of(&book, "1. e4 a6 *"), None);
    assert_eq!(opening_of(&OpeningBook::empty(), "1. e4 e5 2. Nf3 *"), None);
}

#[test]
fn a_tabela_embutida_da_nome_as_aberturas() {
    let book = OpeningBook::embedded();

    assert_eq!(
        opening_of(&book, "1. e4 e5 2. Nf3 Nc6 3. Bb5 *"),
        found("C60", "Ruy Lopez")
    );
}

#[test]
fn posicoes_no_meio_de_uma_linha_continuam_no_livro() {
    let book = OpeningBook::from_tsv(TSV).unwrap();
    let game = parse_pgn("1. e4 e5 2. Nf3 a6 *").unwrap().remove(0);

    let in_book: Vec<bool> = game
        .moves
        .iter()
        .map(|m| book.contains_fen(&m.fen_after))
        .collect();
    assert_eq!(in_book, [true, true, true, false]);
}
