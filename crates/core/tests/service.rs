use chess_review_core::book::OpeningBook;
use chess_review_core::chesscom::{ChessComSource, Month, RemoteGame, SyncError, SyncRange};
use chess_review_core::engine::{Analysis, Engine, EngineError, Limit, Score};
use chess_review_core::pgn::Color;
use chess_review_core::service::{
    AnalysisStatus, AppService, PositionEval, ReviewPayload, ServiceError, Settings, UserResult,
};
use chess_review_core::store::Store;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const SAMPLE_PGN: &str = r#"[Event "Live Chess"]
[Site "Chess.com"]
[Date "2026.12.20"]
[White "JogadorA"]
[Black "Adversario"]
[Result "1-0"]
[WhiteElo "1500"]
[BlackElo "1490"]
[TimeControl "600"]
[Link "https://www.chess.com/game/live/123456"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 1-0
"#;

struct FakeSource {
    games: Result<Vec<RemoteGame>, String>,
}

impl ChessComSource for FakeSource {
    fn months(&self, _user: &str) -> Result<Vec<Month>, SyncError> {
        Ok(vec![Month {
            year: 2026,
            month: 12,
        }])
    }

    fn games(&self, _user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError> {
        match &self.games {
            Ok(list) => {
                if (month.year, month.month) == (2026, 12) {
                    Ok(list.clone())
                } else {
                    Ok(Vec::new())
                }
            }
            Err(msg) => Err(SyncError::Network(msg.clone())),
        }
    }
}

#[test]
fn settings_defaults_and_validation() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);

    let defaults = svc.get_settings().unwrap();
    assert_eq!(
        defaults,
        Settings {
            stockfish_path: String::new(),
            depth: 18,
            threads: 2,
            hash_mb: 128,
            chesscom_user: String::new(),
        }
    );

    let custom = Settings {
        stockfish_path: "/usr/games/stockfish".to_string(),
        depth: 20,
        threads: 4,
        hash_mb: 256,
        chesscom_user: "OutraConta".to_string(),
    };
    svc.save_settings(&custom).unwrap();
    assert_eq!(svc.get_settings().unwrap(), custom);

    let bad_depth = Settings {
        depth: 0,
        ..custom.clone()
    };
    assert!(matches!(
        svc.save_settings(&bad_depth),
        Err(ServiceError::InvalidSettings(_))
    ));

    // Usuário vazio é válido: quem só importa PGN também pode mudar o motor.
    let no_user = Settings {
        chesscom_user: "   ".to_string(),
        ..custom.clone()
    };
    svc.save_settings(&no_user).unwrap();
    assert_eq!(
        svc.get_settings().unwrap(),
        Settings {
            chesscom_user: String::new(),
            ..custom.clone()
        }
    );

    // Limites válidos de threads (1..=64) e hash_mb (16..=4096)
    let min_bounds = Settings {
        threads: 1,
        hash_mb: 16,
        ..custom.clone()
    };
    svc.save_settings(&min_bounds).unwrap();
    assert_eq!(svc.get_settings().unwrap(), min_bounds);

    let max_bounds = Settings {
        threads: 64,
        hash_mb: 4096,
        ..custom.clone()
    };
    svc.save_settings(&max_bounds).unwrap();
    assert_eq!(svc.get_settings().unwrap(), max_bounds);

    for (threads, hash_mb) in [(0, 128), (65, 128), (2, 15), (2, 4097)] {
        let invalid = Settings {
            threads,
            hash_mb,
            ..custom.clone()
        };
        assert!(
            matches!(
                svc.save_settings(&invalid),
                Err(ServiceError::InvalidSettings(_))
            ),
            "esperava InvalidSettings para threads={threads}, hash_mb={hash_mb}"
        );
    }
}

#[test]
fn import_pgn_sync_games_and_list_games() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);

    // PGN inválido é rejeitado sem gravar
    assert!(svc.import_pgn("nao eh pgn valido").is_err());
    assert!(svc.list_games().unwrap().is_empty());

    // PGN válido importa e deduplica
    let r1 = svc.import_pgn(SAMPLE_PGN).unwrap();
    assert_eq!(r1.new_games, 1);
    assert_eq!(r1.total_games, 1);
    let r2 = svc.import_pgn(SAMPLE_PGN).unwrap();
    assert_eq!(r2.new_games, 0);

    // sync_games usa chesscom_user configurado e propaga erro de rede
    svc.save_settings(&Settings {
        chesscom_user: "JogadorA".to_string(),
        ..Settings::default()
    })
    .unwrap();
    let ok_src = FakeSource {
        games: Ok(vec![RemoteGame {
            url: "https://www.chess.com/game/live/999999".to_string(),
            pgn: SAMPLE_PGN.replace("123456", "999999"),
            end_time: 1700000000,
            rules: "chess".to_string(),
        }]),
    };
    let cancel = AtomicBool::new(false);
    // 2026-12-20T12:00:00Z = 1797768000
    let now = 1_797_768_000;
    let synced = svc
        .sync_games(&ok_src, SyncRange::Recent, now, &cancel, |_| {})
        .unwrap();
    assert_eq!(synced.new_games, 1);
    assert_eq!(svc.list_games().unwrap().len(), 2);

    let err_src = FakeSource {
        games: Err("sem conexão".to_string()),
    };
    assert!(matches!(
        svc.sync_games(&err_src, SyncRange::Recent, now, &cancel, |_| {}),
        Err(ServiceError::Sync(_))
    ));
}

struct UnreachableSource;

impl ChessComSource for UnreachableSource {
    fn months(&self, user: &str) -> Result<Vec<Month>, SyncError> {
        panic!("a rede não deve ser consultada sem usuário (recebido: {user:?})");
    }

    fn games(&self, user: &str, _: Month) -> Result<Vec<RemoteGame>, SyncError> {
        panic!("a rede não deve ser consultada sem usuário (recebido: {user:?})");
    }
}

#[test]
fn sync_without_user_asks_for_it_without_touching_the_network() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    let cancel = AtomicBool::new(false);

    let err = svc
        .sync_games(
            &UnreachableSource,
            SyncRange::Recent,
            1_797_768_000,
            &cancel,
            |_| {},
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("usuário do chess.com"), "{err}");
    assert!(err.contains("Configurações"), "{err}");
}

struct FakeEngine {
    calls: usize,
    fail_on_call: Option<usize>,
    cancel_after_call: Option<(usize, Arc<AtomicBool>)>,
}

impl FakeEngine {
    fn ok() -> Self {
        Self {
            calls: 0,
            fail_on_call: None,
            cancel_after_call: None,
        }
    }
}

impl Engine for FakeEngine {
    fn analyse(&mut self, _fen: &str, limit: Limit) -> Result<Analysis, EngineError> {
        self.calls += 1;
        if self.fail_on_call == Some(self.calls) {
            return Err(EngineError::Died);
        }
        if let Some((n, flag)) = &self.cancel_after_call {
            if self.calls == *n {
                flag.store(true, Ordering::Relaxed);
            }
        }
        let depth = match limit {
            Limit::Depth(d) => d,
            Limit::MoveTimeMs(_) => 1,
        };
        Ok(Analysis {
            score: Score::Cp(20),
            best_uci: "e2e4".to_string(),
            pv: vec!["e2e4".to_string()],
            depth,
            second_score: None,
            second_uci: None,
        })
    }
}

#[test]
fn get_review_not_found_and_unanalysed() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);

    assert!(matches!(
        svc.get_review(999),
        Err(ServiceError::NotFound(999))
    ));

    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;
    let review = svc.get_review(id).unwrap();
    assert!(!review.analysed);
    assert_eq!(review.plies.len(), 5);
    assert!(review.plies.iter().all(|p| p.review.is_none()));
    assert!(review.accuracy_white.is_none());
}

#[test]
fn analyse_game_caches_and_reports_progress() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;

    let mut engine = FakeEngine::ok();
    let mut progress = Vec::new();
    let cancel = Arc::new(AtomicBool::new(false));
    svc.analyse_game(id, &mut engine, cancel.clone(), |done, total| {
        progress.push((done, total));
    })
    .unwrap();
    let payload = svc.get_review(id).unwrap();

    assert!(payload.analysed);
    assert_eq!(engine.calls, 6); // 5 lances + 1 posição final
    assert_eq!(
        progress,
        vec![(1, 6), (2, 6), (3, 6), (4, 6), (5, 6), (6, 6)]
    );
    assert!(payload.accuracy_white.is_some());
    assert!(payload.plies.iter().all(|p| p.review.is_some()));

    // Segunda chamada usa o cache sem invocar o motor
    svc.analyse_game(id, &mut engine, cancel, |_, _| {
        panic!("não deve reportar progresso do cache")
    })
    .unwrap();
    let payload2 = svc.get_review(id).unwrap();
    assert_eq!(engine.calls, 6);
    assert_eq!(payload, payload2);
}

#[test]
fn analyse_game_cancellation_preserves_partial_evals() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;

    let cancel = Arc::new(AtomicBool::new(false));
    let mut engine = FakeEngine {
        calls: 0,
        fail_on_call: None,
        cancel_after_call: Some((2, cancel.clone())),
    };
    let res = svc.analyse_game(id, &mut engine, cancel, |_, _| {});
    let err = res.unwrap_err();
    assert!(matches!(err, ServiceError::Cancelled));
    // A UI reconhece o cancelamento por este texto (ANALYSIS_CANCELLED em api/tauri.ts).
    assert_eq!(err.to_string(), "análise cancelada");
    assert_eq!(engine.calls, 2);

    let partial = store.get_analysis(id).unwrap().unwrap();
    assert_eq!(partial.len(), 2);
}

#[test]
fn analyse_game_propagates_engine_error() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;

    let mut engine = FakeEngine {
        calls: 0,
        fail_on_call: Some(2),
        cancel_after_call: None,
    };
    let res = svc.analyse_game(id, &mut engine, Arc::new(AtomicBool::new(false)), |_, _| {});
    assert!(matches!(res, Err(ServiceError::Engine(EngineError::Died))));
    let partial = store.get_analysis(id).unwrap().unwrap();
    assert_eq!(partial.len(), 1);
}

/// Motor que devolve as avaliações em ordem; depois delas, a posição não tem lance legal.
struct ScriptedEngine {
    script: std::vec::IntoIter<(Score, &'static str)>,
}

impl ScriptedEngine {
    fn new(script: Vec<(Score, &'static str)>) -> Self {
        Self {
            script: script.into_iter(),
        }
    }
}

impl Engine for ScriptedEngine {
    fn analyse(&mut self, _fen: &str, _limit: Limit) -> Result<Analysis, EngineError> {
        let (score, best) = self.script.next().ok_or(EngineError::NoLegalMove)?;
        Ok(Analysis {
            score,
            best_uci: best.to_string(),
            pv: Vec::new(),
            depth: 18,
            second_score: None,
            second_uci: None,
        })
    }
}

/// Importa `pgn`, analisa com as avaliações dadas e devolve a revisão relida do banco.
fn review_with(pgn: &str, script: Vec<(Score, &'static str)>) -> ReviewPayload {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(pgn).unwrap();
    let id = svc.list_games().unwrap()[0].id;
    svc.analyse_game(
        id,
        &mut ScriptedEngine::new(script),
        Arc::new(AtomicBool::new(false)),
        |_, _| {},
    )
    .unwrap();
    svc.get_review(id).unwrap()
}

fn evals_of(review: &ReviewPayload) -> Vec<Option<PositionEval>> {
    std::iter::once(review.initial_eval)
        .chain(review.plies.iter().map(|p| p.eval_after))
        .collect()
}

#[test]
fn a_avaliacao_e_sempre_do_ponto_de_vista_das_brancas() {
    let review = review_with(
        "1. e4 e5 2. Nf3 *",
        vec![
            (Score::Cp(30), "e2e4"),
            (Score::Cp(-25), "e7e5"),
            (Score::Mate(3), "g1f3"),
            (Score::Mate(2), "b8c6"),
        ],
    );

    assert_eq!(
        evals_of(&review),
        vec![
            Some(PositionEval::Cp { cp: 30 }),
            Some(PositionEval::Cp { cp: 25 }),
            Some(PositionEval::Mate {
                winner: Color::White,
                moves: 3
            }),
            Some(PositionEval::Mate {
                winner: Color::Black,
                moves: 2
            }),
        ]
    );

    let losing = review_with(
        "1. e4 *",
        vec![(Score::Mate(-4), "e2e4"), (Score::Mate(-1), "e7e5")],
    );
    assert_eq!(
        evals_of(&losing),
        vec![
            Some(PositionEval::Mate {
                winner: Color::Black,
                moves: 4
            }),
            Some(PositionEval::Mate {
                winner: Color::White,
                moves: 1
            }),
        ]
    );
}

#[test]
fn o_mate_no_tabuleiro_informa_quem_venceu_e_o_afogamento_e_igualdade() {
    let cp = |n: usize| vec![(Score::Cp(0), "a2a3"); n];
    for (pgn, plies, last) in [
        (
            "1. e4 e5 2. Bc4 Nc6 3. Qh5 Nf6 4. Qxf7# 1-0",
            7,
            PositionEval::Mate {
                winner: Color::White,
                moves: 0,
            },
        ),
        (
            "1. f3 e5 2. g4 Qh4# 0-1",
            4,
            PositionEval::Mate {
                winner: Color::Black,
                moves: 0,
            },
        ),
        (
            "1. e3 a5 2. Qh5 Ra6 3. Qxa5 h5 4. h4 Rah6 5. Qxc7 f6 6. Qxd7+ Kf7 7. Qxb7 Qd3 \
             8. Qxb8 Qh7 9. Qxc8 Kg6 10. Qe6 1/2-1/2",
            19,
            PositionEval::Cp { cp: 0 },
        ),
    ] {
        let review = review_with(pgn, cp(plies));
        assert_eq!(review.plies.last().unwrap().eval_after, Some(last), "{pgn}");
    }
}

#[test]
fn a_avaliacao_tem_o_formato_que_a_ui_espera() {
    let json = |eval| serde_json::to_value(eval).unwrap();
    assert_eq!(
        json(PositionEval::Cp { cp: -35 }),
        serde_json::json!({"kind": "cp", "cp": -35})
    );
    assert_eq!(
        json(PositionEval::Mate {
            winner: Color::White,
            moves: 3
        }),
        serde_json::json!({"kind": "mate", "winner": "White", "moves": 3})
    );
}

#[test]
fn analise_parcial_nao_mostra_avaliacoes() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;
    let cancel = Arc::new(AtomicBool::new(false));
    let mut engine = FakeEngine {
        calls: 0,
        fail_on_call: None,
        cancel_after_call: Some((2, cancel.clone())),
    };
    svc.analyse_game(id, &mut engine, cancel, |_, _| {})
        .unwrap_err();

    let review = svc.get_review(id).unwrap();
    assert!(!review.analysed);
    assert_eq!(evals_of(&review), vec![None; 6]);
}

#[test]
fn o_melhor_lance_vem_em_notacao_de_xadrez() {
    // Posição antes do lance `n`, com `best` como melhor lance do motor nela.
    let best_san = |pgn: &str, n: usize, best: &'static str| {
        let mut script = vec![(Score::Cp(0), ""); n];
        script.push((Score::Cp(0), best));
        script.resize(60, (Score::Cp(0), ""));
        review_with(pgn, script).plies[n].best_san.clone()
    };
    let san = |s: &str| Some(s.to_string());

    assert_eq!(best_san("1. e4 *", 0, "g1f3"), san("Nf3"));
    let italian = "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. d3 *";
    assert_eq!(best_san(italian, 6, "e1g1"), san("O-O"));
    let promotion = "1. a4 b5 2. axb5 a6 3. bxa6 Bb7 4. a7 e6 5. h3 *";
    assert_eq!(best_san(promotion, 8, "a7b8q"), san("axb8=Q"));
    assert_eq!(best_san(promotion, 8, "a7b8n"), san("axb8=N"));
    assert_eq!(
        best_san("1. e4 f6 2. d4 a6 3. a3 *", 4, "d1h5"),
        san("Qh5+")
    );
    assert_eq!(best_san("1. f3 e5 2. g4 a6 *", 3, "d8h4"), san("Qh4#"));

    // Sem lance do motor, ou com um lance impossível, não há sugestão nem erro.
    assert_eq!(best_san("1. e4 *", 0, ""), None);
    assert_eq!(best_san("1. e4 *", 0, "e2e5"), None);
    assert_eq!(best_san("1. e4 *", 0, "lixo"), None);
}

#[test]
fn a_revisao_traz_a_abertura_mesmo_sem_analise() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::embedded();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;

    let review = svc.get_review(id).unwrap();
    assert!(!review.analysed);
    assert_eq!(
        serde_json::to_value(&review).unwrap()["opening"],
        serde_json::json!({"eco": "C60", "name": "Ruy Lopez"})
    );
}

#[test]
fn a_revisao_diz_qual_e_a_cor_do_usuario() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;

    // Nunca configurado.
    assert_eq!(svc.get_review(id).unwrap().user_color, None);
    for (user, expected) in [
        ("JogadorA", Some(Color::White)),
        ("  jogadora ", Some(Color::White)),
        ("ADVERSARIO", Some(Color::Black)),
        ("OutraPessoa", None),
        ("", None),
    ] {
        svc.save_settings(&Settings {
            chesscom_user: user.to_string(),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(svc.get_review(id).unwrap().user_color, expected, "{user:?}");
    }
}

#[test]
fn sem_usuario_uma_partida_sem_nomes_nao_e_do_usuario() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn("1. e4 e5 *").unwrap();
    let id = svc.list_games().unwrap()[0].id;

    assert_eq!(svc.get_review(id).unwrap().user_color, None);
}

#[test]
fn a_revisao_devolve_o_pgn_salvo_sem_alteracao() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;

    let pgn = svc.get_review(id).unwrap().pgn;
    assert_eq!(Some(&pgn), store.game_pgn(id).unwrap().as_ref());
    assert!(pgn.contains("[Link \"https://www.chess.com/game/live/123456\"]"));
    assert!(pgn.contains("1. e4 e5 2. Nf3 Nc6 3. Bb5 1-0"));
}

/// Avaliações no formato gravado pela `0.2.x`: a revisão nova não pode exigir reanálise.
#[test]
fn partida_analisada_antes_da_p8_abre_completa_sem_motor() {
    let saved = r#"[
        {"score":{"Cp":30},"best_uci":"g1f3","pv":["g1f3"],"depth":18},
        {"score":{"Cp":-28},"best_uci":"e7e5","pv":["e7e5"],"depth":18},
        {"score":{"Cp":31},"best_uci":"g1f3","pv":["g1f3"],"depth":18},
        {"score":{"Cp":-29},"best_uci":"b8c6","pv":["b8c6"],"depth":18},
        {"score":{"Cp":33},"best_uci":"f1b5","pv":["f1b5"],"depth":18},
        {"score":{"Cp":-30},"best_uci":"a7a6","pv":["a7a6"],"depth":18}
    ]"#;
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::embedded();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(SAMPLE_PGN).unwrap();
    let id = svc.list_games().unwrap()[0].id;
    let evals: Vec<Analysis> = serde_json::from_str(saved).unwrap();
    store.save_analysis(id, &evals).unwrap();

    let review = svc.get_review(id).unwrap();
    assert!(review.analysed);
    assert!(review.accuracy_white.is_some() && review.accuracy_black.is_some());
    assert_eq!(review.opening.as_ref().unwrap().name, "Ruy Lopez");
    assert_eq!(review.initial_eval, Some(PositionEval::Cp { cp: 30 }));
    assert_eq!(
        review.plies[0].eval_after,
        Some(PositionEval::Cp { cp: 28 })
    );
    assert_eq!(review.plies[0].best_san.as_deref(), Some("Nf3"));
    assert_eq!(
        review.plies[4].eval_after,
        Some(PositionEval::Cp { cp: 30 })
    );

    let mut engine = FakeEngine::ok();
    svc.analyse_game(id, &mut engine, Arc::new(AtomicBool::new(false)), |_, _| {})
        .unwrap();
    let again = svc.get_review(id).unwrap();
    assert_eq!(engine.calls, 0);
    assert_eq!(again, review);
}

#[test]
fn list_games_computes_summaries_analysis_status_and_user_result() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::embedded();
    let svc = AppService::new(&store, &book);

    svc.save_settings(&Settings {
        chesscom_user: "jogadora".into(),
        ..Settings::default()
    })
    .unwrap();

    // 1) Partida vencida pelas brancas (JogadorA), com 2 lances (3 posições)
    svc.import_pgn("[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n[Link \"https://example.com/1\"]\n\n1. e4 e5 1-0\n")
        .unwrap();
    // 2) Partida empatada, JogadorA de pretas
    svc.import_pgn("[White \"JogadorB\"]\n[Black \"JogadorA\"]\n[Result \"1/2-1/2\"]\n[Link \"https://example.com/2\"]\n\n1. d4 d5 1/2-1/2\n")
        .unwrap();
    // 3) Partida sem o usuário, resultado "*"
    svc.import_pgn("[White \"Outro1\"]\n[Black \"Outro2\"]\n[Result \"*\"]\n[Link \"https://example.com/3\"]\n\n1. c4 *\n")
        .unwrap();

    let rows = svc.list_games().unwrap();
    assert_eq!(rows.len(), 3);

    let r3 = rows.iter().find(|r| r.white == "Outro1").unwrap();
    assert_eq!(r3.user_color, None);
    assert_eq!(r3.user_result, None);
    assert_eq!(r3.ply_count, Some(1));
    assert_eq!(r3.analysis, AnalysisStatus::None);

    let r2 = rows.iter().find(|r| r.white == "JogadorB").unwrap();
    assert_eq!(r2.user_color, Some(Color::Black));
    assert_eq!(r2.user_result, Some(UserResult::Draw));
    assert_eq!(r2.ply_count, Some(2));
    assert_eq!(r2.analysis, AnalysisStatus::None);

    let r1 = rows.iter().find(|r| r.white == "JogadorA").unwrap();
    assert_eq!(r1.user_color, Some(Color::White));
    assert_eq!(r1.user_result, Some(UserResult::Win));
    assert_eq!(r1.ply_count, Some(2));
    assert_eq!(r1.analysis, AnalysisStatus::None);

    // Análise parcial em r1 (2 de 3 posições)
    let mut engine = FakeEngine {
        calls: 0,
        fail_on_call: Some(3),
        cancel_after_call: None,
    };
    let _ = svc.analyse_game(
        r1.id,
        &mut engine,
        Arc::new(AtomicBool::new(false)),
        |_, _| {},
    );
    let rows_partial = svc.list_games().unwrap();
    let r1_p = rows_partial.iter().find(|r| r.id == r1.id).unwrap();
    assert_eq!(r1_p.analysis, AnalysisStatus::Partial { done: 2, total: 3 });

    // Completa análise em r1
    let mut engine2 = FakeEngine::ok();
    svc.analyse_game(
        r1.id,
        &mut engine2,
        Arc::new(AtomicBool::new(false)),
        |_, _| {},
    )
    .unwrap();
    let rows_done = svc.list_games().unwrap();
    let r1_d = rows_done.iter().find(|r| r.id == r1.id).unwrap();
    assert!(matches!(
        r1_d.analysis,
        AnalysisStatus::Complete {
            accuracy_white,
            accuracy_black
        } if accuracy_white > 0.0 && accuracy_black > 0.0
    ));
}

#[test]
fn get_review_returns_initial_fen_for_custom_setup_without_moves() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    let fen = "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1";
    svc.import_pgn(&format!(
        "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"*\"]\n[FEN \"{fen}\"]\n\n*\n"
    ))
    .unwrap();
    let id = svc.list_games().unwrap()[0].id;
    let rev = svc.get_review(id).unwrap();
    assert_eq!(rev.initial_fen, fen);
    assert!(rev.plies.is_empty());
}

#[test]
fn list_games_recomputes_summary_with_old_version() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("chess-review.db");
    let store = Store::open(&db_path).unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn("[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"*\"]\n\n1. e4 e5 *\n")
        .unwrap();
    let id = svc.list_games().unwrap()[0].id;

    let conn = rusqlite::Connection::open(&db_path).unwrap();
    conn.execute(
        "UPDATE game_summaries SET version = 0, ply_count = 99 WHERE game_id = ?1",
        [id],
    )
    .unwrap();

    let rows = svc.list_games().unwrap();
    assert_eq!(rows[0].ply_count, Some(2));
}

#[test]
fn analyse_game_does_not_mask_engine_error_when_saving_partial_fails() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("chess-review.db");
    let store = Store::open(&db_path).unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn("[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"*\"]\n\n1. e4 e5 *\n")
        .unwrap();

    rusqlite::Connection::open(&db_path)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER fail_save BEFORE INSERT ON analyses BEGIN
                SELECT RAISE(ABORT, 'disco');
             END;",
        )
        .unwrap();

    let mut engine = FakeEngine {
        calls: 0,
        fail_on_call: Some(2),
        cancel_after_call: None,
    };
    let err = svc
        .analyse_game(1, &mut engine, Arc::new(AtomicBool::new(false)), |_, _| {})
        .unwrap_err();
    assert!(
        matches!(err, ServiceError::Engine(_)),
        "expected EngineError, got: {err}"
    );
}

#[test]
fn get_dashboard_stats_without_user_returns_has_user_false() {
    use chess_review_core::service::DashboardRange;

    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn(
        "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n[Date \"2026.12.20\"]\n\n1. e4 e5 *\n",
    )
    .unwrap();

    let stats = svc
        .get_dashboard_stats(DashboardRange::Days30, 1_797_768_000)
        .unwrap();
    assert!(!stats.has_user);
    assert!(!stats.full_sync_complete);
    assert_eq!(stats.total_games, 0);
    assert_eq!(stats.winrate_white, None);
    assert_eq!(stats.winrate_black, None);
    assert_eq!(stats.avg_accuracy, None);
    assert!(stats.accuracy_trend.is_empty());
    assert!(stats.top_openings.is_empty());
}

#[test]
fn get_dashboard_stats_filters_ranges_and_handles_undecided_and_colors() {
    use chess_review_core::service::DashboardRange;

    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.save_settings(&Settings {
        chesscom_user: "JogadorA".into(),
        ..Settings::default()
    })
    .unwrap();
    store.set_setting("full_sync_user", "jogadora").unwrap();

    // now = 2026-12-20 12:00:00 UTC -> 1797768000? Let's compute exact unix for 2026-12-20T12:00:00Z:
    // 2026-12-20 is 20807 days since 1970-01-01. 20807 * 86400 + 43200 = 1797768000.
    // Wait: let's verify! 2026-12-20 - 29 days = 2026-11-21; - 30 days = 2026-11-20.
    // 2026-12-20 - 89 days = 2026-09-22; - 90 days = 2026-09-21.
    let now = 1_797_768_000;

    let pgn = [
        // 1. Dentro de 30d (limite exato 2026.11.21), Brancas vencem (1-0)
        "[White \"JogadorA\"]\n[Black \"Oponente1\"]\n[Result \"1-0\"]\n[Date \"2026.11.21\"]\n\n1. e4 e5 1-0\n",
        // 2. Fora de 30d, dentro de 90d (2026.11.20), Pretas empatam (1/2-1/2)
        "[White \"Oponente1\"]\n[Black \"JogadorA\"]\n[Result \"1/2-1/2\"]\n[Date \"2026.11.20\"]\n\n1. d4 d5 1/2-1/2\n",
        // 3. Limite exato de 90d (2026.09.22), Brancas perdem (0-1)
        "[White \"JogadorA\"]\n[Black \"Oponente2\"]\n[Result \"0-1\"]\n[Date \"2026.09.22\"]\n\n1. c4 c5 0-1\n",
        // 4. Fora de 90d (2026.09.21), Pretas vencem (0-1)
        "[White \"Oponente2\"]\n[Black \"JogadorA\"]\n[Result \"0-1\"]\n[Date \"2026.09.21\"]\n\n1. Nf3 Nf6 0-1\n",
        // 5. Data inválida (só entra em all), resultado indefinido (*)
        "[White \"JogadorA\"]\n[Black \"Oponente3\"]\n[Result \"*\"]\n[Date \"????.??.??\"]\n\n1. e4 *\n",
        // 6. Partida sem o usuário (excluída de tudo)
        "[White \"Oponente1\"]\n[Black \"Oponente2\"]\n[Result \"1-0\"]\n[Date \"2026.12.19\"]\n\n1. e4 e5 1-0\n",
    ]
    .join("\n");
    svc.import_pgn(&pgn).unwrap();

    // 30d: apenas partida 1 (Brancas 1V 0E 0D, Pretas 0 jogos -> winrate_black = None)
    let s30 = svc
        .get_dashboard_stats(DashboardRange::Days30, now)
        .unwrap();
    assert!(s30.has_user);
    assert!(s30.full_sync_complete);
    assert_eq!(s30.total_games, 1);
    assert_eq!(s30.wins, 1);
    assert_eq!(s30.draws, 0);
    assert_eq!(s30.losses, 0);
    assert_eq!(s30.games_white, 1);
    assert_eq!(s30.games_black, 0);
    assert_eq!(s30.winrate_white, Some(100.0));
    assert_eq!(s30.winrate_black, None);

    // 90d: partidas 1, 2, 3
    let s90 = svc
        .get_dashboard_stats(DashboardRange::Days90, now)
        .unwrap();
    assert_eq!(s90.total_games, 3);
    assert_eq!(s90.wins, 1);
    assert_eq!(s90.draws, 1);
    assert_eq!(s90.losses, 1);
    assert_eq!(s90.games_white, 2);
    assert_eq!(s90.games_black, 1);
    assert_eq!(s90.winrate_white, Some(50.0));
    assert_eq!(s90.winrate_black, Some(0.0));

    // all: partidas 1, 2, 3, 4, 5 (exclui 6; * não entra em decided)
    let sall = svc.get_dashboard_stats(DashboardRange::All, now).unwrap();
    assert_eq!(sall.total_games, 5);
    assert_eq!(sall.wins, 2);
    assert_eq!(sall.draws, 1);
    assert_eq!(sall.losses, 1);
    assert_eq!(sall.games_white, 3);
    assert_eq!(sall.games_black, 2);
    assert_eq!(sall.winrate_white, Some(50.0));
    assert_eq!(sall.winrate_black, Some(50.0));

    // Mudança de usuário invalida full_sync_complete
    svc.save_settings(&Settings {
        chesscom_user: "JogadorB".into(),
        ..Settings::default()
    })
    .unwrap();
    let sb = svc.get_dashboard_stats(DashboardRange::All, now).unwrap();
    assert!(sb.has_user);
    assert!(!sb.full_sync_complete);
    assert_eq!(sb.total_games, 0);
}

#[test]
fn get_dashboard_stats_7d_boundary_and_deserialization() {
    use chess_review_core::service::DashboardRange;

    let parsed: DashboardRange = serde_json::from_str(r#""7d""#).unwrap();
    assert_eq!(parsed, DashboardRange::Days7);

    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.save_settings(&Settings {
        chesscom_user: "JogadorA".into(),
        ..Settings::default()
    })
    .unwrap();

    // now = 2026-12-20 12:00:00 UTC -> 7d inclui >= 2026.12.14 (hoje + 6 dias anteriores)
    let now = 1_797_768_000;
    let pgn = [
        // 1. 6 dias atrás (2026.12.14) -> entra em 7d
        "[White \"JogadorA\"]\n[Black \"Oponente1\"]\n[Result \"1-0\"]\n[Date \"2026.12.14\"]\n\n1. e4 e5 1-0\n",
        // 2. 7 dias atrás (2026.12.13) -> fora de 7d
        "[White \"JogadorA\"]\n[Black \"Oponente2\"]\n[Result \"0-1\"]\n[Date \"2026.12.13\"]\n\n1. d4 d5 0-1\n",
        // 3. Data inválida -> fora de 7d
        "[White \"JogadorA\"]\n[Black \"Oponente3\"]\n[Result \"1-0\"]\n[Date \"????.??.??\"]\n\n1. c4 c5 1-0\n",
    ]
    .join("\n");
    svc.import_pgn(&pgn).unwrap();

    let s7 = svc.get_dashboard_stats(DashboardRange::Days7, now).unwrap();
    assert_eq!(s7.total_games, 1);
    assert_eq!(s7.wins, 1);
}

#[test]
fn get_dashboard_stats_aggregates_trend_move_distribution_and_top_openings() {
    use chess_review_core::engine::{Analysis, Score};
    use chess_review_core::service::DashboardRange;

    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::embedded();
    let svc = AppService::new(&store, &book);
    svc.save_settings(&Settings {
        chesscom_user: "JogadorA".into(),
        ..Settings::default()
    })
    .unwrap();

    // Importa 52 partidas em datas crescentes (2026.10.01..2026.11.21) para testar limite de 50 em accuracy_trend
    // e ordenação cronológica (mais antiga -> mais recente).
    let mut pgn_all = String::new();
    for i in 1..=52 {
        let day = if i <= 31 {
            format!("2026.10.{i:02}")
        } else {
            format!("2026.11.{:02}", i - 31)
        };
        pgn_all.push_str(&format!(
            "[White \"JogadorA\"]\n[Black \"Oponente1\"]\n[Result \"1-0\"]\n[Date \"{day}\"]\n[Link \"https://chess.com/g/{i}\"]\n\n1. e4 e5 1-0\n\n"
        ));
    }
    svc.import_pgn(&pgn_all).unwrap();

    let evals = vec![
        Analysis {
            score: Score::Cp(0),
            best_uci: "e2e4".into(),
            pv: vec![],
            depth: 10,
            second_score: None,
            second_uci: None,
        },
        Analysis {
            score: Score::Cp(0),
            best_uci: "e7e5".into(),
            pv: vec![],
            depth: 10,
            second_score: None,
            second_uci: None,
        },
        Analysis {
            score: Score::Cp(0),
            best_uci: "g1f3".into(),
            pv: vec![],
            depth: 10,
            second_score: None,
            second_uci: None,
        },
    ];
    let games = svc.list_games().unwrap();
    for g in &games {
        store.save_analysis(g.id, &evals).unwrap();
    }

    let stats = svc
        .get_dashboard_stats(DashboardRange::All, 1_797_768_000)
        .unwrap();
    assert_eq!(stats.analyzed_games, 52);
    assert!(stats.avg_accuracy.is_some());
    assert_eq!(stats.accuracy_trend.len(), 50);
    // Deve conter das últimas 50 em ordem cronológica: a mais antiga do recorte é 2026.10.03, a mais recente é 2026.11.21.
    assert_eq!(stats.accuracy_trend.first().unwrap().date, "2026.10.03");
    assert_eq!(stats.accuracy_trend.last().unwrap().date, "2026.11.21");

    // 1. e4 e5 está no livro de aberturas -> 52 lances de livro das brancas
    assert_eq!(stats.move_distribution.book, 52);
    assert_eq!(stats.top_openings.len(), 1);
    assert_eq!(stats.top_openings[0].games, 52);
    assert_eq!(stats.top_openings[0].winrate, Some(100.0));
    assert!(stats.top_openings[0].avg_accuracy.is_some());
}

#[test]
fn review_payload_has_multipv_and_dashboard_counts_all_11_classes() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);

    // Partida 1: análise antiga sem second_score (has_multipv = false).
    svc.import_pgn(
        "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[Result \"1-0\"]\n[Date \"2026.12.20\"]\n[Link \"https://chess.com/g/old\"]\n\n1. e4 e5 1-0\n",
    )
    .unwrap();
    let g_old = svc.list_games().unwrap()[0].id;
    let old_evals = vec![
        Analysis {
            score: Score::Cp(0),
            best_uci: "e2e4".into(),
            pv: vec![],
            depth: 10,
            second_score: None,
            second_uci: None,
        },
        Analysis {
            score: Score::Cp(0),
            best_uci: "e7e5".into(),
            pv: vec![],
            depth: 10,
            second_score: None,
            second_uci: None,
        },
        Analysis {
            score: Score::Cp(0),
            best_uci: "g1f3".into(),
            pv: vec![],
            depth: 10,
            second_score: None,
            second_uci: None,
        },
    ];
    store.save_analysis(g_old, &old_evals).unwrap();
    let rev_old = svc.get_review(g_old).unwrap();
    assert!(!rev_old.has_multipv);

    // Partida 2: análise com second_score gerando Great (has_multipv = true).
    svc.import_pgn(
        "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[WhiteElo \"1200\"]\n[Result \"1-0\"]\n[Date \"2026.12.21\"]\n[Link \"https://chess.com/g/new\"]\n\n1. e4 *\n",
    )
    .unwrap();
    let g_new = svc
        .list_games()
        .unwrap()
        .into_iter()
        .find(|g| g.id != g_old)
        .unwrap()
        .id;
    let new_evals = vec![
        Analysis {
            score: Score::Cp(150),
            best_uci: "e2e4".into(),
            pv: vec![],
            depth: 18,
            second_score: Some(Score::Cp(-20)),
            second_uci: Some("d2d4".into()),
        },
        Analysis {
            score: Score::Cp(-150),
            best_uci: "e7e5".into(),
            pv: vec![],
            depth: 18,
            second_score: Some(Score::Cp(-170)),
            second_uci: Some("a7a6".into()),
        },
    ];
    store.save_analysis(g_new, &new_evals).unwrap();
    let rev_new = svc.get_review(g_new).unwrap();
    assert!(rev_new.has_multipv);

    // Partida 3: posição com apenas 1 lance legal (sem second_score, mas has_multipv = true).
    svc.import_pgn(
        "[White \"JogadorA\"]\n[Black \"JogadorB\"]\n[FEN \"k7/8/8/8/8/8/7r/6RK w - - 0 1\"]\n[Result \"*\"]\n[Date \"2026.12.22\"]\n[Link \"https://chess.com/g/forced\"]\n\n1. Kxh2 *\n",
    )
    .unwrap();
    let g_forced = svc
        .list_games()
        .unwrap()
        .into_iter()
        .find(|g| g.id != g_old && g.id != g_new)
        .unwrap()
        .id;
    store
        .save_analysis(
            g_forced,
            &[
                Analysis {
                    score: Score::Cp(0),
                    best_uci: "h1h2".into(),
                    pv: vec![],
                    depth: 18,
                    second_score: None,
                    second_uci: None,
                },
                Analysis {
                    score: Score::Cp(0),
                    best_uci: "a8b8".into(),
                    pv: vec![],
                    depth: 18,
                    second_score: Some(Score::Cp(-20)),
                    second_uci: Some("a8a7".into()),
                },
            ],
        )
        .unwrap();
    let rev_forced = svc.get_review(g_forced).unwrap();
    assert!(rev_forced.has_multipv);

    svc.save_settings(&Settings {
        chesscom_user: "JogadorA".into(),
        ..Default::default()
    })
    .unwrap();
    let stats = svc
        .get_dashboard_stats(
            chess_review_core::service::DashboardRange::All,
            1_798_000_000,
        )
        .unwrap();
    assert_eq!(stats.move_distribution.best, 1);
    assert_eq!(stats.move_distribution.great, 1);
    assert_eq!(stats.move_distribution.forced, 1);
    assert_eq!(stats.move_distribution.brilliant, 0);
    assert_eq!(stats.move_distribution.miss, 0);
}

#[test]
fn has_multipv_exige_a_segunda_linha_em_toda_posicao_com_dois_lances_legais() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    svc.import_pgn("[White \"JogadorA\"]\n[Black \"JogadorB\"]\n\n1. e4 e5 *\n")
        .unwrap();
    let id = svc.list_games().unwrap()[0].id;
    let old = Analysis {
        score: Score::Cp(0),
        best_uci: "e2e4".into(),
        pv: vec![],
        depth: 18,
        second_score: None,
        second_uci: None,
    };
    let new = Analysis {
        second_score: Some(Score::Cp(-20)),
        second_uci: Some("a2a3".into()),
        ..old.clone()
    };

    // Parcial de antes do MultiPV, concluída depois dele: ainda oferece Reanalisar.
    store
        .save_analysis(id, &[old, new.clone(), new.clone()])
        .unwrap();
    assert!(!svc.get_review(id).unwrap().has_multipv);

    store
        .save_analysis(id, &[new.clone(), new.clone(), new])
        .unwrap();
    assert!(svc.get_review(id).unwrap().has_multipv);
}

#[test]
fn partida_salva_com_outras_engolidas_no_pgn_continua_abrindo() {
    let store = Store::open_in_memory().unwrap();
    let book = OpeningBook::empty();
    let svc = AppService::new(&store, &book);
    // Até a 0.6.0, um comentário sem fecho guardava as partidas seguintes junto; aqui
    // a segunda tem um lance ilegal.
    let pgn = "[White \"JogadorA\"]\n\n1. e4 {sem fecho\n\n[White \"JogadorB\"]\n\n1. e5 *\n";
    let headers = chess_review_core::pgn::Headers {
        white: "JogadorA".into(),
        ..Default::default()
    };
    store.insert_game_if_new("chave", &headers, pgn).unwrap();

    let games = svc.list_games().unwrap();
    assert_eq!(games[0].ply_count, Some(1));
    assert_eq!(svc.get_review(games[0].id).unwrap().plies.len(), 1);
}
