use chess_review_core::book::OpeningBook;
use chess_review_core::chesscom::{
    months_in_last_90_days, parse_archive, parse_archives, ChessComSource, Interruption, Month,
    RemoteGame, SyncError, SyncProgress, SyncRange,
};
use chess_review_core::service::{AppService, ServiceError, Settings};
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
        Ok(vec![m(2026, 12), m(2026, 11)])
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
    assert_eq!(progress.len(), 4);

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

    // Cancelar antes do 1º mês -> ServiceError::Cancelled
    let err = svc
        .sync_games(&src, SyncRange::Full, now, &cancel, |_| {})
        .unwrap_err();
    assert!(matches!(err, ServiceError::Cancelled), "{err}");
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

#[test]
fn progress_not_unused() {
    let p = SyncProgress {
        month: m(2026, 12),
        done: 1,
        total: 2,
        new_games: 3,
    };
    assert_eq!(p.done, 1);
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
