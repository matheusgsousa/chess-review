use chess_review_core::book::OpeningBook;
use chess_review_core::chesscom::{
    parse_archive, sync_recent, ChessComSource, RemoteGame, SyncError,
};
use chess_review_core::service::AppService;
use chess_review_core::store::Store;
use std::cell::RefCell;

const ARCHIVE: &str = include_str!("fixtures/archive-2026-12.json");

#[test]
fn parses_the_monthly_archive_skipping_games_without_pgn() {
    let games = parse_archive(ARCHIVE).unwrap();
    assert_eq!(games.len(), 1);
    assert_eq!(
        games[0].url,
        "https://www.chess.com/game/live/00000000-0000-4000-8000-000000000001"
    );
    assert_eq!(games[0].end_time, 1796472858);
    assert!(games[0].pgn.contains("[White \"JogadorA\"]"));
}

#[test]
fn malformed_json_is_a_clear_error() {
    let err = parse_archive("{not json").unwrap_err();
    assert!(matches!(err, SyncError::BadResponse(_)), "{err}");
}

struct Fake {
    asked: RefCell<Vec<(u16, u8)>>,
    fail: bool,
}
impl ChessComSource for Fake {
    fn games(&self, _user: &str, year: u16, month: u8) -> Result<Vec<RemoteGame>, SyncError> {
        self.asked.borrow_mut().push((year, month));
        if self.fail {
            return Err(SyncError::Network("sem conexão".into()));
        }
        Ok(if (year, month) == (2026, 12) {
            parse_archive(ARCHIVE).unwrap()
        } else {
            vec![]
        })
    }
}

#[test]
fn sync_fetches_current_and_previous_month_and_is_idempotent() {
    let store = Store::open_in_memory().unwrap();
    let src = Fake {
        asked: RefCell::new(vec![]),
        fail: false,
    };
    let report = sync_recent(&src, &store, "JogadorA", (2026, 12)).unwrap();
    assert_eq!(*src.asked.borrow(), vec![(2026, 12), (2026, 11)]);
    assert_eq!(report.new_games, 1);
    assert_eq!(
        sync_recent(&src, &store, "JogadorA", (2026, 12))
            .unwrap()
            .new_games,
        0
    );
    let book = OpeningBook::empty();
    assert_eq!(
        AppService::new(&store, &book).list_games().unwrap().len(),
        1
    );
}

#[test]
fn sync_in_january_looks_at_previous_december() {
    let store = Store::open_in_memory().unwrap();
    let src = Fake {
        asked: RefCell::new(vec![]),
        fail: false,
    };
    sync_recent(&src, &store, "JogadorA", (2027, 1)).unwrap();
    assert_eq!(*src.asked.borrow(), vec![(2027, 1), (2026, 12)]);
    let book = OpeningBook::empty();
    assert_eq!(
        AppService::new(&store, &book).list_games().unwrap().len(),
        1
    );
}

#[test]
fn network_failure_is_reported_and_leaves_store_untouched() {
    let store = Store::open_in_memory().unwrap();
    let src = Fake {
        asked: RefCell::new(vec![]),
        fail: true,
    };
    let err = sync_recent(&src, &store, "JogadorA", (2026, 12)).unwrap_err();
    assert!(err.to_string().contains("sem conexão"), "{err}");
    let book = OpeningBook::empty();
    assert!(AppService::new(&store, &book)
        .list_games()
        .unwrap()
        .is_empty());
}

#[test]
fn http_source_rejects_invalid_username_and_sync_dedups_by_url_when_link_missing() {
    use chess_review_core::chesscom::HttpSource;
    let http = HttpSource::new("test");
    let err = http.games("../admin", 2026, 12).unwrap_err();
    assert!(matches!(err, SyncError::BadResponse(_)), "{err}");

    struct NoLinkSource;
    impl ChessComSource for NoLinkSource {
        fn games(&self, _user: &str, year: u16, month: u8) -> Result<Vec<RemoteGame>, SyncError> {
            if (year, month) == (2026, 12) {
                Ok(vec![RemoteGame {
                    url: "https://www.chess.com/game/live/nolink-123".into(),
                    pgn: "[White \"a\"]\n[Black \"b\"]\n[Result \"*\"]\n\n1. e4 e5 *\n".into(),
                    end_time: 100,
                }])
            } else {
                Ok(vec![])
            }
        }
    }

    let store = Store::open_in_memory().unwrap();
    let r1 = sync_recent(&NoLinkSource, &store, "JogadorA", (2026, 12)).unwrap();
    assert_eq!(r1.new_games, 1);
    let book = OpeningBook::empty();
    let games = AppService::new(&store, &book).list_games().unwrap();
    assert_eq!(games.len(), 1);
    let r2 = sync_recent(&NoLinkSource, &store, "JogadorA", (2026, 12)).unwrap();
    assert_eq!(r2.new_games, 0);
}
