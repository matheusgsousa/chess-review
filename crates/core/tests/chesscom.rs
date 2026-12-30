use chess_review_core::book::OpeningBook;
use chess_review_core::chesscom::{
    months_in_last_90_days, parse_archive, parse_archives, sync_with_sleep_hook, ChessComSource,
    HttpSource, Interruption, Month, MonthArchive, RemoteGame, SyncError, SyncProgress, SyncRange,
};
use chess_review_core::service::{AppService, Settings};
use chess_review_core::store::Store;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const ARCHIVE: &str = include_str!("fixtures/archive-2026-12.json");

fn unix_utc(year: i64, month: i64, day: i64, hour: i64, min: i64, sec: i64) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + hour * 3600 + min * 60 + sec
}

fn setup_service<'a>(store: &'a Store, user: &str) -> AppService<'a> {
    static BOOK: std::sync::OnceLock<OpeningBook> = std::sync::OnceLock::new();
    let book = BOOK.get_or_init(OpeningBook::empty);
    let svc = AppService::new(store, book);
    svc.save_settings(&Settings {
        chesscom_user: user.to_string(),
        ..Settings::default()
    })
    .unwrap();
    svc
}

fn m(year: u16, month: u8) -> Month {
    Month { year, month }
}

#[test]
fn parses_the_monthly_archive_skipping_games_without_pgn() {
    let games = parse_archive(ARCHIVE).unwrap();
    assert_eq!(games.len(), 1);
    assert_eq!(
        games[0].url,
        "https://www.chess.com/game/live/00000000-0000-4000-8000-000000000001"
    );
    assert_eq!(games[0].end_time, 1796472858);
    assert_eq!(games[0].rules, "chess");
    assert!(games[0].pgn.contains("[White \"JogadorA\"]"));
}

#[test]
fn malformed_json_is_a_clear_error() {
    let err = parse_archive("{not json").unwrap_err();
    assert!(matches!(err, SyncError::BadResponse(_)), "{err}");
    let err2 = parse_archives("{not json").unwrap_err();
    assert!(matches!(err2, SyncError::BadResponse(_)), "{err2}");
}

struct Fake {
    asked: RefCell<Vec<Month>>,
    fail: bool,
}

impl ChessComSource for Fake {
    fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
        Ok(vec![m(2026, 12), m(2026, 11), m(2026, 10), m(2026, 9)])
    }

    fn games(&self, _user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError> {
        self.asked.borrow_mut().push(month);
        if self.fail {
            return Err(SyncError::Network("sem conexão".into()));
        }
        Ok(if month == m(2026, 12) {
            parse_archive(ARCHIVE).unwrap()
        } else {
            vec![]
        })
    }
}

#[test]
fn sync_recent_fetches_90_days_and_skips_closed_months_on_resync() {
    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "JogadorA");
    let src = Fake {
        asked: RefCell::new(vec![]),
        fail: false,
    };
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    let cancel = AtomicBool::new(false);
    let mut progress = Vec::new();
    let report = svc
        .sync_games(&src, SyncRange::Recent, now, &cancel, |p| progress.push(p))
        .unwrap();
    assert_eq!(
        *src.asked.borrow(),
        vec![m(2026, 12), m(2026, 11), m(2026, 10), m(2026, 9)]
    );
    assert_eq!(report.new_games, 1);
    assert_eq!(report.months_done, 4);
    assert_eq!(report.months_total, 4);
    // 2 emissões por mês: início da busca e conclusão do mês.
    assert_eq!(progress.len(), 8);

    // Segunda busca no mesmo instante: 2026-11, 2026-10 e 2026-09 estão fechados, só busca 2026-12.
    src.asked.borrow_mut().clear();
    let report2 = svc
        .sync_games(&src, SyncRange::Recent, now, &cancel, |_| {})
        .unwrap();
    assert_eq!(*src.asked.borrow(), vec![m(2026, 12)]);
    assert_eq!(report2.new_games, 0);
    assert_eq!(report2.months_total, 1);
}

#[test]
fn recent_90_days_covers_3_or_4_months_and_year_boundary() {
    // 2026-07-31 -> 90 dias antes = 2026-05-02 -> 3 meses
    assert_eq!(
        months_in_last_90_days(unix_utc(2026, 7, 31, 12, 0, 0)),
        vec![m(2026, 7), m(2026, 6), m(2026, 5)]
    );
    // 2027-01-15 -> 90 dias antes = 2026-10-17 -> 4 meses cruzando o ano
    assert_eq!(
        months_in_last_90_days(unix_utc(2027, 1, 15, 12, 0, 0)),
        vec![m(2027, 1), m(2026, 12), m(2026, 11), m(2026, 10)]
    );
}

#[test]
fn closed_month_48h_boundary() {
    // Fim de 2026-06 é 2026-07-01T00:00:00Z. +48h = 2026-07-03T00:00:00Z.
    let june = m(2026, 6);
    assert!(!june.is_closed(unix_utc(2026, 7, 2, 23, 59, 59)));
    assert!(june.is_closed(unix_utc(2026, 7, 3, 0, 0, 0)));
}

#[test]
fn network_failure_before_first_month_returns_err_and_leaves_store_untouched() {
    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "JogadorA");
    let src = Fake {
        asked: RefCell::new(vec![]),
        fail: true,
    };
    let cancel = AtomicBool::new(false);
    let err = svc
        .sync_games(
            &src,
            SyncRange::Recent,
            unix_utc(2026, 12, 20, 12, 0, 0),
            &cancel,
            |_| {},
        )
        .unwrap_err();
    assert!(err.to_string().contains("sem conexão"), "{err}");
    assert!(svc.list_games().unwrap().is_empty());
}

#[test]
fn http_source_rejects_invalid_username_and_sync_dedups_by_url_when_link_missing() {
    use chess_review_core::chesscom::HttpSource;
    let http = HttpSource::new("test");
    let err = http.games("../admin", m(2026, 12)).unwrap_err();
    assert!(matches!(err, SyncError::BadResponse(_)), "{err}");

    struct NoLinkSource;
    impl ChessComSource for NoLinkSource {
        fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
            Ok(vec![m(2026, 12)])
        }

        fn games(&self, _user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError> {
            if month == m(2026, 12) {
                Ok(vec![RemoteGame {
                    url: "https://www.chess.com/game/live/nolink-123".into(),
                    pgn: "[White \"a\"]\n[Black \"b\"]\n[Result \"*\"]\n\n1. e4 e5 *\n".into(),
                    end_time: 100,
                    rules: "chess".into(),
                }])
            } else {
                Ok(vec![])
            }
        }
    }

    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "JogadorA");
    let cancel = AtomicBool::new(false);
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    let r1 = svc
        .sync_games(&NoLinkSource, SyncRange::Recent, now, &cancel, |_| {})
        .unwrap();
    assert_eq!(r1.new_games, 1);
    let r2 = svc
        .sync_games(&NoLinkSource, SyncRange::Recent, now, &cancel, |_| {})
        .unwrap();
    assert_eq!(r2.new_games, 0);
}

#[test]
fn full_history_adds_current_month_skips_variants_unreadable_and_handles_user_change() {
    struct RichSource {
        asked: RefCell<Vec<Month>>,
    }
    impl ChessComSource for RichSource {
        fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
            // Mês atual (2026-12) ausente de archives!
            Ok(vec![m(2026, 10), m(2026, 11)])
        }

        fn games(&self, _user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError> {
            self.asked.borrow_mut().push(month);
            match (month.year, month.month) {
                (2026, 12) => Ok(vec![RemoteGame {
                    url: "https://chess.com/g/12".into(),
                    pgn: "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n".into(),
                    end_time: 300,
                    rules: "chess".into(),
                }]),
                (2026, 11) => Ok(vec![
                    RemoteGame {
                        url: "https://chess.com/g/11-v".into(),
                        pgn: "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n\n1. e4 *\n".into(),
                        end_time: 200,
                        rules: "chess960".into(),
                    },
                    RemoteGame {
                        url: "https://chess.com/g/11-bad".into(),
                        pgn: "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n\n1. e4 e5 2. Ke4 *\n".into(),
                        end_time: 201,
                        rules: "chess".into(),
                    },
                    RemoteGame {
                        url: "https://chess.com/g/11-ok".into(),
                        pgn: "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"0-1\"]\n\n1. d4 d5 0-1\n".into(),
                        end_time: 202,
                        rules: "chess".into(),
                    },
                ]),
                _ => Ok(vec![]),
            }
        }
    }

    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "JogadorA");
    let src = RichSource {
        asked: RefCell::new(vec![]),
    };
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    let cancel = AtomicBool::new(false);

    let r = svc
        .sync_games(&src, SyncRange::Full, now, &cancel, |_| {})
        .unwrap();
    assert_eq!(
        *src.asked.borrow(),
        vec![m(2026, 12), m(2026, 11), m(2026, 10)]
    );
    assert_eq!(r.new_games, 2);
    assert_eq!(r.total_games, 2);
    assert_eq!(r.skipped_variants, 1);
    assert_eq!(r.skipped_unreadable, 1);
    assert_eq!(r.months_done, 3);
    assert_eq!(r.interrupted, None);

    // Troca de usuário busca os meses fechados para o novo usuário.
    svc.save_settings(&Settings {
        chesscom_user: "JogadorB".into(),
        ..Settings::default()
    })
    .unwrap();
    src.asked.borrow_mut().clear();
    let r_b = svc
        .sync_games(&src, SyncRange::Full, now, &cancel, |_| {})
        .unwrap();
    assert_eq!(
        *src.asked.borrow(),
        vec![m(2026, 12), m(2026, 11), m(2026, 10)]
    );
    assert_eq!(r_b.months_done, 3);
}

#[test]
fn rate_limit_retries_and_resumes_or_reports_interruption() {
    type MonthResponses = BTreeMap<Month, Vec<Result<Vec<RemoteGame>, SyncError>>>;
    struct ScriptedSource {
        responses: RefCell<MonthResponses>,
    }
    impl ChessComSource for ScriptedSource {
        fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
            Ok(vec![m(2026, 10), m(2026, 11), m(2026, 12)])
        }

        fn games(&self, _user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError> {
            let mut map = self.responses.borrow_mut();
            let q = map.get_mut(&month).unwrap();
            q.remove(0)
        }
    }

    let mut map = BTreeMap::new();
    // 2026-12: 429 com retry_after 0 passa na segunda tentativa
    map.insert(
        m(2026, 12),
        vec![
            Err(SyncError::RateLimited {
                retry_after: Some(Duration::ZERO),
            }),
            Ok(vec![RemoteGame {
                url: "https://chess.com/g/12".into(),
                pgn:
                    "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n"
                        .into(),
                end_time: 300,
                rules: "chess".into(),
            }]),
        ],
    );
    // 2026-11: 429 esgota 3 novas tentativas (4 chamadas) -> interrompe após 2026-12
    map.insert(
        m(2026, 11),
        vec![
            Err(SyncError::RateLimited {
                retry_after: Some(Duration::ZERO),
            }),
            Err(SyncError::RateLimited {
                retry_after: Some(Duration::ZERO),
            }),
            Err(SyncError::RateLimited {
                retry_after: Some(Duration::ZERO),
            }),
            Err(SyncError::RateLimited {
                retry_after: Some(Duration::ZERO),
            }),
        ],
    );
    map.insert(m(2026, 10), vec![Ok(vec![])]);

    let src = ScriptedSource {
        responses: RefCell::new(map),
    };
    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "JogadorA");
    let cancel = AtomicBool::new(false);
    let now = unix_utc(2026, 12, 20, 12, 0, 0);

    let report = svc
        .sync_games(&src, SyncRange::Full, now, &cancel, |_| {})
        .unwrap();
    assert_eq!(report.new_games, 1);
    assert_eq!(report.months_done, 1);
    assert_eq!(report.months_total, 3);
    assert!(matches!(
        report.interrupted,
        Some(Interruption::Failed { .. })
    ));
}

#[test]
fn cancellation_during_rate_limit_wait_preserves_completed_months() {
    struct CancelWaitSource {
        cancel: Arc<AtomicBool>,
        calls: Cell<usize>,
    }
    impl ChessComSource for CancelWaitSource {
        fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
            Ok(vec![m(2026, 11), m(2026, 12)])
        }

        fn games(&self, _user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError> {
            self.calls.set(self.calls.get() + 1);
            if month == m(2026, 12) {
                Ok(vec![RemoteGame {
                    url: "https://chess.com/g/12".into(),
                    pgn: "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n".into(),
                    end_time: 300,
                    rules: "chess".into(),
                }])
            } else {
                // Dispara cancelamento durante a espera de 429
                let flag = self.cancel.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(30));
                    flag.store(true, Ordering::Relaxed);
                });
                Err(SyncError::RateLimited {
                    retry_after: Some(Duration::from_secs(10)),
                })
            }
        }
    }

    let cancel = Arc::new(AtomicBool::new(false));
    let src = CancelWaitSource {
        cancel: cancel.clone(),
        calls: Cell::new(0),
    };
    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "JogadorA");
    let now = unix_utc(2026, 12, 20, 12, 0, 0);

    let report = svc
        .sync_games(&src, SyncRange::Full, now, &cancel, |_| {})
        .unwrap();
    assert_eq!(report.new_games, 1);
    assert_eq!(report.months_done, 1);
    assert_eq!(report.interrupted, Some(Interruption::Cancelled));

    // Cancelar antes do 1º mês -> Ok com Interruption::Cancelled e months_done == 0
    let report2 = svc
        .sync_games(&src, SyncRange::Full, now, &cancel, |_| {})
        .unwrap();
    assert_eq!(report2.months_done, 0);
    assert_eq!(report2.new_games, 0);
    assert_eq!(report2.interrupted, Some(Interruption::Cancelled));
}

#[test]
fn user_not_found_on_months_returns_clear_error() {
    struct MissingUser;
    impl ChessComSource for MissingUser {
        fn months(&self, user: &str) -> Result<Vec<Month>, SyncError> {
            Err(SyncError::UserNotFound(user.to_string()))
        }
        fn games(&self, _user: &str, _month: Month) -> Result<Vec<RemoteGame>, SyncError> {
            unreachable!()
        }
    }

    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "naoexiste");
    let cancel = AtomicBool::new(false);
    let err = svc
        .sync_games(
            &MissingUser,
            SyncRange::Full,
            unix_utc(2026, 12, 20, 12, 0, 0),
            &cancel,
            |_| {},
        )
        .unwrap_err();
    assert!(err.to_string().contains("não encontrado"), "{err}");
}

type HttpResponse = (&'static str, Vec<(&'static str, &'static str)>, String);

fn spawn_http_server(responses: Vec<HttpResponse>) -> String {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for (status, headers, body) in responses {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let mut resp = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n",
                body.len()
            );
            for (k, v) in headers {
                resp.push_str(&format!("{k}: {v}\r\n"));
            }
            resp.push_str("\r\n");
            stream.write_all(resp.as_bytes()).unwrap();
            stream.write_all(body.as_bytes()).unwrap();
        }
    });
    format!("http://{addr}")
}

#[test]
fn http_source_handles_status_codes_retry_after_and_large_body() {
    use chess_review_core::chesscom::HttpSource;

    let big_pgn = "x".repeat(11 * 1024 * 1024);
    let big_json = format!(
        r#"{{"games":[{{"url":"https://chess.com/g/big","pgn":"{big_pgn}","end_time":100,"rules":"chess"}}]}}"#
    );

    let base = spawn_http_server(vec![
        ("404 Not Found", vec![], String::new()),
        ("404 Not Found", vec![], String::new()),
        ("410 Gone", vec![], String::new()),
        (
            "429 Too Many Requests",
            vec![("Retry-After", "7")],
            String::new(),
        ),
        ("429 Too Many Requests", vec![], String::new()),
        ("503 Service Unavailable", vec![], String::new()),
        (
            "200 OK",
            vec![("Content-Type", "application/json")],
            big_json,
        ),
    ]);

    let http = HttpSource::with_base_url("test", &base);

    // 1. 404 em archives -> UserNotFound
    assert!(matches!(
        http.months("JogadorA"),
        Err(SyncError::UserNotFound(_))
    ));
    // 2. 404 em mês -> vazio
    assert_eq!(http.games("JogadorA", m(2026, 12)).unwrap(), vec![]);
    // 3. 410 em mês -> vazio
    assert_eq!(http.games("JogadorA", m(2026, 12)).unwrap(), vec![]);
    // 4. 429 com Retry-After
    assert!(matches!(
        http.games("JogadorA", m(2026, 12)),
        Err(SyncError::RateLimited {
            retry_after: Some(d)
        }) if d == Duration::from_secs(7)
    ));
    // 5. 429 sem Retry-After
    assert!(matches!(
        http.games("JogadorA", m(2026, 12)),
        Err(SyncError::RateLimited { retry_after: None })
    ));
    // 6. 503 -> Network
    assert!(matches!(
        http.games("JogadorA", m(2026, 12)),
        Err(SyncError::Network(_))
    ));
    // 7. Corpo > 10 MB (11 MB) é lido normalmente
    let big = http.games("JogadorA", m(2026, 12)).unwrap();
    assert_eq!(big.len(), 1);
}

#[test]
fn recent_with_nonexistent_user_returns_404_and_writes_no_sync_months() {
    let base = spawn_http_server(vec![("404 Not Found", vec![], String::new())]);
    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "naoexiste");
    let http = HttpSource::with_base_url("test", &base);
    let cancel = AtomicBool::new(false);
    let now = unix_utc(2026, 12, 20, 12, 0, 0);

    let err = svc
        .sync_games(&http, SyncRange::Recent, now, &cancel, |_| {})
        .unwrap_err();
    assert!(
        matches!(
            err,
            chess_review_core::service::ServiceError::Sync(SyncError::UserNotFound(_))
        ),
        "{err}"
    );
    assert!(store.synced_months("naoexiste").unwrap().is_empty());
}

#[test]
fn recent_intersects_90_days_with_months_and_always_includes_current_month() {
    struct PartialArchives {
        asked: RefCell<Vec<Month>>,
    }
    impl ChessComSource for PartialArchives {
        fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
            // Apenas 2026-10 está nos archives; 2026-12 (mês atual) deve ser incluído mesmo ausente.
            Ok(vec![m(2026, 10), m(2025, 1)])
        }
        fn games(&self, _user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError> {
            self.asked.borrow_mut().push(month);
            Ok(vec![])
        }
    }

    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "JogadorA");
    let src = PartialArchives {
        asked: RefCell::new(vec![]),
    };
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    let report = svc
        .sync_games(
            &src,
            SyncRange::Recent,
            now,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
    assert_eq!(*src.asked.borrow(), vec![m(2026, 12), m(2026, 10)]);
    assert_eq!(report.months_done, 2);
}

#[test]
fn rate_limit_on_months_retries_and_succeeds() {
    struct RateLimitedMonths {
        calls: Cell<usize>,
    }
    impl ChessComSource for RateLimitedMonths {
        fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
            let n = self.calls.get() + 1;
            self.calls.set(n);
            if n == 1 {
                Err(SyncError::RateLimited {
                    retry_after: Some(Duration::ZERO),
                })
            } else {
                Ok(vec![m(2026, 12)])
            }
        }
        fn games(&self, _user: &str, _month: Month) -> Result<Vec<RemoteGame>, SyncError> {
            Ok(vec![])
        }
    }

    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "JogadorA");
    let src = RateLimitedMonths {
        calls: Cell::new(0),
    };
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    for range in [SyncRange::Full, SyncRange::Recent] {
        src.calls.set(0);
        let r = svc
            .sync_games(&src, range, now, &AtomicBool::new(false), |_| {})
            .unwrap();
        assert_eq!(src.calls.get(), 2);
        assert_eq!(r.months_done, 1);
    }
}

#[test]
fn db_error_after_first_month_returns_ok_with_interrupted_failed_and_preserves_games() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("chess-review.db");
    let store = Store::open(&db_path).unwrap();
    let svc = setup_service(&store, "JogadorA");
    let now = unix_utc(2026, 12, 20, 12, 0, 0);

    struct TwoMonthSource {
        db_path: std::path::PathBuf,
        calls: Cell<usize>,
    }
    impl ChessComSource for TwoMonthSource {
        fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
            Ok(vec![m(2026, 12), m(2026, 11)])
        }
        fn games(&self, _user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError> {
            let n = self.calls.get() + 1;
            self.calls.set(n);
            if n == 2 {
                rusqlite::Connection::open(&self.db_path)
                    .unwrap()
                    .execute_batch(
                        "CREATE TRIGGER boom BEFORE INSERT ON games BEGIN
                            SELECT RAISE(ABORT, 'disco cheio');
                         END;",
                    )
                    .unwrap();
            }
            Ok(vec![RemoteGame {
                url: format!("https://chess.com/g/{month}"),
                pgn:
                    "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n"
                        .into(),
                end_time: 100,
                rules: "chess".into(),
            }])
        }
    }

    let src = TwoMonthSource {
        db_path: db_path.clone(),
        calls: Cell::new(0),
    };
    let report = svc
        .sync_games(
            &src,
            SyncRange::Recent,
            now,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
    assert_eq!(report.new_games, 1);
    assert_eq!(report.months_done, 1);
    assert!(
        matches!(
            report.interrupted,
            Some(Interruption::Failed { ref message }) if message.contains("disco cheio")
        ),
        "{:?}",
        report.interrupted
    );
    assert_eq!(svc.list_games().unwrap().len(), 1);
}

#[test]
fn open_month_within_48h_is_not_recorded_in_sync_months() {
    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "JogadorA");
    // 2026-07-02T23:59:59Z -> junho ainda está aberto (< 48h após fim de junho).
    let now = unix_utc(2026, 7, 2, 23, 59, 59);

    struct JuneJuly;
    impl ChessComSource for JuneJuly {
        fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
            Ok(vec![m(2026, 7), m(2026, 6)])
        }
        fn games(&self, _user: &str, _month: Month) -> Result<Vec<RemoteGame>, SyncError> {
            Ok(vec![])
        }
    }

    let report = svc
        .sync_games(
            &JuneJuly,
            SyncRange::Full,
            now,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
    assert_eq!(report.months_done, 2);
    assert!(store.synced_months("jogadora").unwrap().is_empty());
}

#[test]
fn save_month_games_rolls_back_completely_on_mid_month_error() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("chess-review.db");
    let store = Store::open(&db_path).unwrap();

    // Falha na 2ª inserção de games do mês.
    rusqlite::Connection::open(&db_path)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER fail_second BEFORE INSERT ON games
             WHEN (SELECT COUNT(*) FROM games) >= 1
             BEGIN
                 SELECT RAISE(ABORT, 'falha no meio');
             END;",
        )
        .unwrap();

    let h = chess_review_core::pgn::Headers {
        white: "JogadorA".into(),
        black: "JogadorB".into(),
        white_elo: None,
        black_elo: None,
        result: "1-0".into(),
        date: None,
        link: None,
        time_control: None,
        eco: None,
        raw: Default::default(),
    };
    let prepared = vec![
        ("k1".to_string(), h.clone(), "1. e4 *".to_string()),
        ("k2".to_string(), h, "1. d4 *".to_string()),
    ];
    let err = store
        .save_month_games("jogadora", "2026-11", Some(1_797_768_000), &prepared)
        .unwrap_err();
    assert!(err.to_string().contains("falha no meio"), "{err}");

    let count: i64 = rusqlite::Connection::open(&db_path)
        .unwrap()
        .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0, "primeiro jogo não deveria ter sido commitado");
    assert!(store.synced_months("jogadora").unwrap().is_empty());
}

#[test]
fn rate_limit_caps_retry_after_at_60s_and_uses_5_15_45_backoff() {
    struct FourTwoNineSource {
        responses: RefCell<Vec<Result<Vec<RemoteGame>, SyncError>>>,
    }
    impl ChessComSource for FourTwoNineSource {
        fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
            Ok(vec![m(2026, 12)])
        }
        fn games(&self, _user: &str, _month: Month) -> Result<Vec<RemoteGame>, SyncError> {
            self.responses.borrow_mut().remove(0)
        }
    }

    let store = Store::open_in_memory().unwrap();
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    let cancel = AtomicBool::new(false);

    // Sem Retry-After -> backoff [5s, 15s, 45s]
    let src_backoff = FourTwoNineSource {
        responses: RefCell::new(vec![
            Err(SyncError::RateLimited { retry_after: None }),
            Err(SyncError::RateLimited { retry_after: None }),
            Err(SyncError::RateLimited { retry_after: None }),
            Ok(vec![]),
        ]),
    };
    let mut waits = Vec::new();
    let r = sync_with_sleep_hook(
        &src_backoff,
        &store,
        "jogadora",
        SyncRange::Full,
        now,
        &cancel,
        |_| {},
        |d| {
            waits.push(d);
            true
        },
    )
    .unwrap();
    assert_eq!(r.months_done, 1);
    assert_eq!(
        waits,
        vec![
            Duration::from_secs(5),
            Duration::from_secs(15),
            Duration::from_secs(45),
        ]
    );

    // Com Retry-After de 300s -> limitado a 60s
    let src_cap = FourTwoNineSource {
        responses: RefCell::new(vec![
            Err(SyncError::RateLimited {
                retry_after: Some(Duration::from_secs(300)),
            }),
            Ok(vec![]),
        ]),
    };
    let mut cap_waits = Vec::new();
    let r2 = sync_with_sleep_hook(
        &src_cap,
        &store,
        "jogadora",
        SyncRange::Full,
        now,
        &cancel,
        |_| {},
        |d| {
            cap_waits.push(d);
            true
        },
    )
    .unwrap();
    assert_eq!(r2.months_done, 1);
    assert_eq!(cap_waits, vec![Duration::from_secs(60)]);
}

#[test]
fn http_source_times_out_on_silent_server() {
    use std::net::TcpListener;
    use std::sync::mpsc::channel;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    // Aceita a conexão e a mantém aberta, sem responder, até o fim do teste: só o
    // tempo máximo do cliente pode encerrar a espera.
    let (test_over, until_test_over) = channel::<()>();
    std::thread::spawn(move || {
        let _stream = listener.accept().unwrap();
        let _ = until_test_over.recv();
    });

    let http = HttpSource::with_base_url_and_timeout(
        "test",
        &format!("http://{addr}"),
        Duration::from_millis(100),
    );
    let (done, result) = channel();
    std::thread::spawn(move || done.send(http.months("JogadorA")));

    let err = result
        .recv_timeout(Duration::from_secs(10))
        .expect("o cliente continua esperando o servidor")
        .unwrap_err();
    assert!(matches!(err, SyncError::Network(_)), "{err}");
    drop(test_over);
}

#[test]
fn progress_reports_month_at_start_and_completion() {
    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "JogadorA");
    let src = Fake {
        asked: RefCell::new(vec![]),
        fail: false,
    };
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    let mut events: Vec<SyncProgress> = Vec::new();
    svc.sync_games(&src, SyncRange::Recent, now, &AtomicBool::new(false), |p| {
        events.push(p)
    })
    .unwrap();

    assert_eq!(events.len(), 8);
    // Primeiro mês (2026-12): início com done=0, fim com done=1 e new_games=1
    assert_eq!(
        events[0],
        SyncProgress {
            month: m(2026, 12),
            done: 0,
            total: 4,
            new_games: 0,
        }
    );
    assert_eq!(
        events[1],
        SyncProgress {
            month: m(2026, 12),
            done: 1,
            total: 4,
            new_games: 1,
        }
    );
}

#[test]
fn full_sync_records_full_sync_user_only_when_complete() {
    let store = Store::open_in_memory().unwrap();
    let svc = setup_service(&store, "JogadorA");
    let src = Fake {
        asked: RefCell::new(vec![]),
        fail: false,
    };
    let now = unix_utc(2026, 12, 20, 12, 0, 0);

    // Recent não grava full_sync_user.
    svc.sync_games(
        &src,
        SyncRange::Recent,
        now,
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();
    assert_eq!(store.get_setting("full_sync_user").unwrap(), None);

    // Full interrompido não grava full_sync_user.
    let cancel = AtomicBool::new(false);
    let report_cancelled = svc
        .sync_games(&src, SyncRange::Full, now, &cancel, |p| {
            if p.done == 0 {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        })
        .unwrap();
    assert!(report_cancelled.interrupted.is_some());
    assert_eq!(store.get_setting("full_sync_user").unwrap(), None);

    // Full completo grava full_sync_user em minúsculas.
    let report_full = svc
        .sync_games(&src, SyncRange::Full, now, &AtomicBool::new(false), |_| {})
        .unwrap();
    assert!(report_full.interrupted.is_none());
    assert_eq!(
        store.get_setting("full_sync_user").unwrap(),
        Some("jogadora".to_string())
    );
}

#[test]
fn http_source_detects_stale_cache_headers() {
    let empty_json = r#"{"games":[]}"#.to_string();
    let base = spawn_http_server(vec![
        // 1. Age acima de max-age + 10 (max-age=5, Age=16 -> 16 > 15 -> stale 16s)
        (
            "200 OK",
            vec![("Cache-Control", "public, max-age=5"), ("Age", "16")],
            empty_json.clone(),
        ),
        // 2. Age exatamente em max-age + 10 (max-age=5, Age=15 -> None)
        (
            "200 OK",
            vec![("Cache-Control", "public, max-age=5"), ("Age", "15")],
            empty_json.clone(),
        ),
        // 3. Age ausente -> None
        (
            "200 OK",
            vec![("Cache-Control", "public, max-age=5")],
            empty_json.clone(),
        ),
        // 4. Age inválido -> None
        (
            "200 OK",
            vec![("Cache-Control", "public, max-age=5"), ("Age", "abc")],
            empty_json.clone(),
        ),
        // 5. max-age ausente (apenas s-maxage), Age: 10 -> None
        (
            "200 OK",
            vec![("Cache-Control", "s-maxage=300"), ("Age", "10")],
            empty_json.clone(),
        ),
        // 6. max-age ausente, Age: 11 -> Some(11s)
        (
            "200 OK",
            vec![("Cache-Control", "public"), ("Age", "11")],
            empty_json.clone(),
        ),
        // 7. Cache-Control com case-insensitive e aspas em max-age="5", Age=16 -> Some(16s)
        (
            "200 OK",
            vec![
                ("Cache-Control", r#"PUBLIC, MAX-AGE="5", s-maxage=60"#),
                ("Age", "16"),
            ],
            empty_json.clone(),
        ),
        // 8. 404 com Age velho -> stale_age Some(20s), games vazio
        (
            "404 Not Found",
            vec![("Cache-Control", "max-age=5"), ("Age", "20")],
            String::new(),
        ),
        // 9. 410 com Age velho -> stale_age Some(30s), games vazio
        (
            "410 Gone",
            vec![("Cache-Control", "max-age=5"), ("Age", "30")],
            String::new(),
        ),
    ]);

    let http = HttpSource::with_base_url("test", &base);
    let month = m(2026, 12);

    assert_eq!(
        http.archive("JogadorA", month).unwrap(),
        MonthArchive {
            games: vec![],
            stale_age: Some(Duration::from_secs(16)),
        }
    );
    assert_eq!(http.archive("JogadorA", month).unwrap().stale_age, None);
    assert_eq!(http.archive("JogadorA", month).unwrap().stale_age, None);
    assert_eq!(http.archive("JogadorA", month).unwrap().stale_age, None);
    assert_eq!(http.archive("JogadorA", month).unwrap().stale_age, None);
    assert_eq!(
        http.archive("JogadorA", month).unwrap().stale_age,
        Some(Duration::from_secs(11))
    );
    assert_eq!(
        http.archive("JogadorA", month).unwrap().stale_age,
        Some(Duration::from_secs(16))
    );
    assert_eq!(
        http.archive("JogadorA", month).unwrap(),
        MonthArchive {
            games: vec![],
            stale_age: Some(Duration::from_secs(20)),
        }
    );
    assert_eq!(
        http.archive("JogadorA", month).unwrap(),
        MonthArchive {
            games: vec![],
            stale_age: Some(Duration::from_secs(30)),
        }
    );
}

struct ArchiveScriptSource {
    months: Vec<Month>,
    responses: RefCell<
        std::collections::HashMap<
            Month,
            std::collections::VecDeque<Result<MonthArchive, SyncError>>,
        >,
    >,
}

impl ArchiveScriptSource {
    fn new(
        months: Vec<Month>,
        entries: Vec<(Month, Vec<Result<MonthArchive, SyncError>>)>,
    ) -> Self {
        let mut map = std::collections::HashMap::new();
        for (m, list) in entries {
            map.insert(m, std::collections::VecDeque::from(list));
        }
        Self {
            months,
            responses: RefCell::new(map),
        }
    }
}

impl ChessComSource for ArchiveScriptSource {
    fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
        Ok(self.months.clone())
    }

    fn games(&self, _user: &str, _month: Month) -> Result<Vec<RemoteGame>, SyncError> {
        unreachable!("sync deve chamar archive")
    }

    fn archive(&self, _user: &str, month: Month) -> Result<MonthArchive, SyncError> {
        self.responses
            .borrow_mut()
            .get_mut(&month)
            .and_then(|q| q.pop_front())
            .unwrap_or(Ok(MonthArchive {
                games: vec![],
                stale_age: None,
            }))
    }
}

fn make_remote_game(id: &str, date: &str, white: &str, black: &str, end_time: i64) -> RemoteGame {
    let url = format!("https://chess.com/g/{id}");
    RemoteGame {
        pgn: format!(
            "[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[Date \"{date}\"]\n[White \"{white}\"]\n[Black \"{black}\"]\n[Result \"1-0\"]\n[Link \"{url}\"]\n\n1. e4 e5 1-0\n"
        ),
        url,
        end_time,
        rules: "chess".into(),
    }
}

#[test]
fn stale_retry_succeeds_on_second_fresh_copy_with_2s_wait() {
    let store = Store::open_in_memory().unwrap();
    let _svc = setup_service(&store, "JogadorA");
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    let dec = m(2026, 12);

    let g1 = make_remote_game("1", "2026.12.20", "JogadorA", "Oponente1", now - 100);
    let g2 = make_remote_game("2", "2026.12.20", "JogadorA", "Oponente2", now - 10);

    let src = ArchiveScriptSource::new(
        vec![dec],
        vec![(
            dec,
            vec![
                Ok(MonthArchive {
                    games: vec![g1.clone()],
                    stale_age: Some(Duration::from_secs(600)),
                }),
                Ok(MonthArchive {
                    games: vec![g1, g2],
                    stale_age: None,
                }),
            ],
        )],
    );

    let mut sleeps = Vec::new();
    let report = sync_with_sleep_hook(
        &src,
        &store,
        "JogadorA",
        SyncRange::Recent,
        now,
        &AtomicBool::new(false),
        |_| {},
        |d| {
            sleeps.push(d);
            true
        },
    )
    .unwrap();

    assert_eq!(sleeps, vec![Duration::from_secs(2)]);
    assert_eq!(report.new_games, 2);
    assert_eq!(report.stale_secs, None);
}

#[test]
fn stale_retry_exhausts_waits_2_4_6_and_sets_stale_secs() {
    let store = Store::open_in_memory().unwrap();
    let _svc = setup_service(&store, "JogadorA");
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    let dec = m(2026, 12);
    let g1 = make_remote_game("1", "2026.12.20", "JogadorA", "Oponente1", now - 100);

    let src = ArchiveScriptSource::new(
        vec![dec],
        vec![(
            dec,
            vec![
                Ok(MonthArchive {
                    games: vec![g1.clone()],
                    stale_age: Some(Duration::from_secs(1600)),
                }),
                Ok(MonthArchive {
                    games: vec![g1.clone()],
                    stale_age: Some(Duration::from_secs(1602)),
                }),
                Ok(MonthArchive {
                    games: vec![g1.clone()],
                    stale_age: Some(Duration::from_secs(1606)),
                }),
                Ok(MonthArchive {
                    games: vec![g1],
                    stale_age: Some(Duration::from_secs(1612)),
                }),
            ],
        )],
    );

    let mut sleeps = Vec::new();
    let report = sync_with_sleep_hook(
        &src,
        &store,
        "JogadorA",
        SyncRange::Recent,
        now,
        &AtomicBool::new(false),
        |_| {},
        |d| {
            sleeps.push(d);
            true
        },
    )
    .unwrap();

    assert_eq!(
        sleeps,
        vec![
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(6)
        ]
    );
    assert_eq!(report.new_games, 1);
    assert_eq!(report.stale_secs, Some(1600));
}

#[test]
fn two_open_months_share_12s_budget_and_report_max_stale_secs() {
    let store = Store::open_in_memory().unwrap();
    let _svc = setup_service(&store, "JogadorA");
    // 2026-12-01 12:00 UTC: novembro está dentro da carência de 48h!
    let now = unix_utc(2026, 12, 1, 12, 0, 0);
    let dec = m(2026, 12);
    let nov = m(2026, 11);

    let g_dec = make_remote_game("dec", "2026.12.01", "JogadorA", "Oponente1", now - 60);
    let g_nov = make_remote_game("nov", "2026.11.30", "JogadorA", "Oponente2", now - 86_400);

    let src = ArchiveScriptSource::new(
        vec![nov, dec],
        vec![
            (
                dec,
                vec![
                    Ok(MonthArchive {
                        games: vec![g_dec.clone()],
                        stale_age: Some(Duration::from_secs(500)),
                    }),
                    Ok(MonthArchive {
                        games: vec![g_dec.clone()],
                        stale_age: Some(Duration::from_secs(502)),
                    }),
                    Ok(MonthArchive {
                        games: vec![g_dec.clone()],
                        stale_age: Some(Duration::from_secs(506)),
                    }),
                    Ok(MonthArchive {
                        games: vec![g_dec],
                        stale_age: Some(Duration::from_secs(512)),
                    }),
                ],
            ),
            (
                nov,
                vec![Ok(MonthArchive {
                    games: vec![g_nov],
                    stale_age: Some(Duration::from_secs(900)),
                })],
            ),
        ],
    );

    let mut sleeps = Vec::new();
    let report = sync_with_sleep_hook(
        &src,
        &store,
        "JogadorA",
        SyncRange::Recent,
        now,
        &AtomicBool::new(false),
        |_| {},
        |d| {
            sleeps.push(d);
            true
        },
    )
    .unwrap();

    assert_eq!(
        sleeps,
        vec![
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(6)
        ]
    );
    assert_eq!(report.new_games, 2);
    assert_eq!(report.stale_secs, Some(900));
}

#[test]
fn network_error_and_429_during_stale_retry_stop_month_without_backoff_and_continue() {
    let store = Store::open_in_memory().unwrap();
    let _svc = setup_service(&store, "JogadorA");
    let now = unix_utc(2026, 12, 1, 12, 0, 0);
    let dec = m(2026, 12);
    let nov = m(2026, 11);

    let g_dec = make_remote_game("dec", "2026.12.01", "JogadorA", "Oponente1", now - 60);
    let g_nov = make_remote_game("nov", "2026.11.30", "JogadorA", "Oponente2", now - 86_400);

    let src = ArchiveScriptSource::new(
        vec![nov, dec],
        vec![
            (
                dec,
                vec![
                    Ok(MonthArchive {
                        games: vec![g_dec],
                        stale_age: Some(Duration::from_secs(200)),
                    }),
                    Err(SyncError::Network("timeout".into())),
                ],
            ),
            (
                nov,
                vec![
                    Ok(MonthArchive {
                        games: vec![g_nov],
                        stale_age: Some(Duration::from_secs(300)),
                    }),
                    Err(SyncError::RateLimited {
                        retry_after: Some(Duration::from_secs(30)),
                    }),
                ],
            ),
        ],
    );

    let mut sleeps = Vec::new();
    let report = sync_with_sleep_hook(
        &src,
        &store,
        "JogadorA",
        SyncRange::Recent,
        now,
        &AtomicBool::new(false),
        |_| {},
        |d| {
            sleeps.push(d);
            true
        },
    )
    .unwrap();

    // Apenas as esperas de cópia velha (2s para dec, 4s para nov), sem backoff de 429 (30s).
    assert_eq!(sleeps, vec![Duration::from_secs(2), Duration::from_secs(4)]);
    assert_eq!(report.new_games, 2);
    assert_eq!(report.months_done, 2);
    assert_eq!(report.interrupted, None);
    assert_eq!(report.stale_secs, Some(300));
}

#[test]
fn newer_copy_with_fewer_games_does_not_replace_best() {
    let store = Store::open_in_memory().unwrap();
    let _svc = setup_service(&store, "JogadorA");
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    let dec = m(2026, 12);
    let g1 = make_remote_game("1", "2026.12.20", "JogadorA", "Oponente1", now - 100);
    let g2 = make_remote_game("2", "2026.12.20", "JogadorA", "Oponente2", now - 50);

    let src = ArchiveScriptSource::new(
        vec![dec],
        vec![(
            dec,
            vec![
                Ok(MonthArchive {
                    games: vec![g1.clone(), g2],
                    stale_age: Some(Duration::from_secs(400)),
                }),
                Ok(MonthArchive {
                    games: vec![g1.clone()],
                    stale_age: None,
                }),
                Ok(MonthArchive {
                    games: vec![g1.clone()],
                    stale_age: None,
                }),
                Ok(MonthArchive {
                    games: vec![g1],
                    stale_age: None,
                }),
            ],
        )],
    );

    let mut sleeps = Vec::new();
    let report = sync_with_sleep_hook(
        &src,
        &store,
        "JogadorA",
        SyncRange::Recent,
        now,
        &AtomicBool::new(false),
        |_| {},
        |d| {
            sleeps.push(d);
            true
        },
    )
    .unwrap();

    assert_eq!(report.new_games, 2);
    assert_eq!(report.stale_secs, Some(400));
    assert_eq!(
        sleeps,
        vec![
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(6)
        ]
    );
}

#[test]
fn cancel_during_stale_wait_saves_best_counts_month_and_returns_cancelled() {
    let store = Store::open_in_memory().unwrap();
    let _svc = setup_service(&store, "JogadorA");
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    let dec = m(2026, 12);
    let g1 = make_remote_game("1", "2026.12.20", "JogadorA", "Oponente1", now - 100);

    let src = ArchiveScriptSource::new(
        vec![dec],
        vec![(
            dec,
            vec![Ok(MonthArchive {
                games: vec![g1],
                stale_age: Some(Duration::from_secs(250)),
            })],
        )],
    );

    let cancel = AtomicBool::new(false);
    let mut progress_events = Vec::new();
    let report = sync_with_sleep_hook(
        &src,
        &store,
        "JogadorA",
        SyncRange::Recent,
        now,
        &cancel,
        |p| progress_events.push(p),
        |_| {
            cancel.store(true, Ordering::Relaxed);
            false
        },
    )
    .unwrap();

    assert_eq!(report.new_games, 1);
    assert_eq!(report.months_done, 1);
    assert_eq!(report.stale_secs, Some(250));
    assert_eq!(report.interrupted, Some(Interruption::Cancelled));
    assert_eq!(progress_events.last().unwrap().done, 1);
    assert_eq!(progress_events.last().unwrap().new_games, 1);
}

#[test]
fn recently_closed_month_with_stale_copy_from_before_grace_is_not_marked_synced() {
    let store = Store::open_in_memory().unwrap();
    let _svc = setup_service(&store, "JogadorA");
    // Novembro fecha em 2026-12-03 00:00:00 UTC.
    // Às 00:10:00 UTC (600s após o fim da carência), uma cópia com Age=1200s
    // representa 2026-12-02 23:50:00 UTC (ainda aberto!).
    let now = unix_utc(2026, 12, 3, 0, 10, 0);
    let dec = m(2026, 12);
    let nov = m(2026, 11);
    let g_nov = make_remote_game("nov", "2026.11.30", "JogadorA", "Oponente1", now - 200_000);

    let src = ArchiveScriptSource::new(
        vec![nov, dec],
        vec![
            (
                dec,
                vec![Ok(MonthArchive {
                    games: vec![],
                    stale_age: None,
                })],
            ),
            (
                nov,
                vec![
                    Ok(MonthArchive {
                        games: vec![g_nov.clone()],
                        stale_age: Some(Duration::from_secs(1200)),
                    }),
                    Ok(MonthArchive {
                        games: vec![g_nov.clone()],
                        stale_age: Some(Duration::from_secs(1202)),
                    }),
                    Ok(MonthArchive {
                        games: vec![g_nov.clone()],
                        stale_age: Some(Duration::from_secs(1206)),
                    }),
                    Ok(MonthArchive {
                        games: vec![g_nov],
                        stale_age: Some(Duration::from_secs(1212)),
                    }),
                ],
            ),
        ],
    );

    let report = sync_with_sleep_hook(
        &src,
        &store,
        "JogadorA",
        SyncRange::Recent,
        now,
        &AtomicBool::new(false),
        |_| {},
        |_| true,
    )
    .unwrap();

    assert_eq!(report.stale_secs, Some(1200));
    assert!(!store.synced_months("JogadorA").unwrap().contains("2026-11"));
}

#[test]
fn old_month_with_stale_copy_does_not_wait_marks_synced_and_keeps_stale_secs_none() {
    let store = Store::open_in_memory().unwrap();
    let _svc = setup_service(&store, "JogadorA");
    let now = unix_utc(2026, 12, 20, 12, 0, 0);
    let dec = m(2026, 12);
    let oct = m(2026, 10);
    let g_oct = make_remote_game(
        "oct",
        "2026.10.15",
        "JogadorA",
        "Oponente1",
        now - 5_000_000,
    );

    let src = ArchiveScriptSource::new(
        vec![oct, dec],
        vec![
            (
                dec,
                vec![Ok(MonthArchive {
                    games: vec![],
                    stale_age: None,
                })],
            ),
            (
                oct,
                vec![Ok(MonthArchive {
                    games: vec![g_oct],
                    stale_age: Some(Duration::from_secs(3600)),
                })],
            ),
        ],
    );

    let mut sleeps = Vec::new();
    let report = sync_with_sleep_hook(
        &src,
        &store,
        "JogadorA",
        SyncRange::Recent,
        now,
        &AtomicBool::new(false),
        |_| {},
        |d| {
            sleeps.push(d);
            true
        },
    )
    .unwrap();

    assert!(sleeps.is_empty());
    assert_eq!(report.stale_secs, None);
    assert!(store.synced_months("JogadorA").unwrap().contains("2026-10"));
}
