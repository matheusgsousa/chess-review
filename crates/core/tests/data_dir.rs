use chess_review_core::book::OpeningBook;
use chess_review_core::data_dir::{migrate_legacy_db, prepare_db, DB_FILE};
use chess_review_core::service::AppService;
use chess_review_core::store::{import_pgn, Store};
use std::fs;
use std::path::{Path, PathBuf};

const PGN: &str = "[White \"a\"]\n[Black \"b\"]\n[Result \"*\"]\n\n1. e4 e5 *\n";

/// Cria `<root>/<name>/` e devolve o caminho.
fn dir(root: &Path, name: &str) -> PathBuf {
    let d = root.join(name);
    fs::create_dir_all(&d).unwrap();
    d
}

/// Cria um diretório de dados com um banco real que contém uma partida.
fn dir_with_games(root: &Path, name: &str) -> PathBuf {
    let d = dir(root, name);
    import_pgn(&Store::open(&d.join(DB_FILE)).unwrap(), PGN).unwrap();
    d
}

fn count_games(db: &Path) -> usize {
    let store = Store::open(db).unwrap();
    let book = OpeningBook::empty();
    AppService::new(&store, &book).list_games().unwrap().len()
}

#[test]
fn copies_the_legacy_database_and_keeps_the_original() {
    let root = tempfile::tempdir().unwrap();
    let old = dir_with_games(root.path(), "com.exemplo.chessreview");
    let new = dir(root.path(), "app.novo");

    let from = migrate_legacy_db(&new).unwrap();

    assert_eq!(from, Some(old.join(DB_FILE)));
    assert_eq!(count_games(&new.join(DB_FILE)), 1);
    assert_eq!(count_games(&old.join(DB_FILE)), 1);
}

#[test]
fn never_replaces_a_database_that_already_exists() {
    let root = tempfile::tempdir().unwrap();
    dir_with_games(root.path(), "com.exemplo.chessreview");
    let new = dir(root.path(), "app.novo");
    drop(Store::open(&new.join(DB_FILE)).unwrap());

    assert_eq!(migrate_legacy_db(&new).unwrap(), None);
    assert_eq!(count_games(&new.join(DB_FILE)), 0);
}

#[test]
fn ignores_directories_that_are_not_from_an_older_version() {
    let root = tempfile::tempdir().unwrap();
    for name in [
        "com.exemplo.outroapp",
        "org.exemplo.chessreview",
        "com..chessreview",
        "com.chessreview",
        "com.a.b.chessreview",
        "com.exemplo.chessreview.bak",
    ] {
        dir_with_games(root.path(), name);
    }
    dir(root.path(), "com.vazio.chessreview"); // nome certo, sem banco
    let new = dir(root.path(), "app.novo");

    assert_eq!(migrate_legacy_db(&new).unwrap(), None);
    assert!(!new.join(DB_FILE).exists());
}

#[test]
fn copies_the_sqlite_side_files_too() {
    let root = tempfile::tempdir().unwrap();
    let old = dir(root.path(), "com.exemplo.chessreview");
    let files = [
        "chess-review.db",
        "chess-review.db-wal",
        "chess-review.db-shm",
        "chess-review.db-journal",
    ];
    for f in files {
        fs::write(old.join(f), f).unwrap();
    }
    let new = dir(root.path(), "app.novo");

    migrate_legacy_db(&new).unwrap();

    for f in files {
        assert_eq!(fs::read_to_string(new.join(f)).unwrap(), f);
    }
    assert_eq!(fs::read_dir(&new).unwrap().count(), files.len());
}

#[test]
fn picks_the_most_recently_modified_database() {
    let root = tempfile::tempdir().unwrap();
    let base = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    for (name, age) in [
        ("com.a.chessreview", 10),
        ("com.b.chessreview", 30),
        ("com.c.chessreview", 20),
    ] {
        let db = dir(root.path(), name).join(DB_FILE);
        fs::write(&db, name).unwrap();
        let file = fs::File::options().write(true).open(&db).unwrap();
        file.set_modified(base + std::time::Duration::from_secs(age))
            .unwrap();
    }
    let new = dir(root.path(), "app.novo");

    migrate_legacy_db(&new).unwrap();

    assert_eq!(
        fs::read_to_string(new.join(DB_FILE)).unwrap(),
        "com.b.chessreview"
    );
}

#[test]
fn failed_copy_leaves_no_database_behind_and_is_retried_on_the_next_start() {
    let root = tempfile::tempdir().unwrap();
    let old = dir(root.path(), "com.exemplo.chessreview");
    fs::write(old.join("chess-review.db"), "dados").unwrap();
    fs::write(old.join("chess-review.db-wal"), "wal").unwrap();
    // Um diretório no lugar do arquivo auxiliar faz a cópia falhar no meio.
    let blocker = dir(&old, "chess-review.db-journal");
    let new = dir(root.path(), "app.novo");

    assert!(migrate_legacy_db(&new).is_err());
    assert_eq!(fs::read_dir(&new).unwrap().count(), 0);

    // O app continua no banco antigo, em vez de criar um vazio que impediria nova tentativa.
    let prepared = prepare_db(&new);
    assert_eq!(prepared.path, old.join(DB_FILE));
    assert!(prepared.warning.unwrap().contains("migrar"));

    fs::remove_dir(&blocker).unwrap();
    let prepared = prepare_db(&new);
    assert_eq!(prepared.path, new.join(DB_FILE));
    assert_eq!(prepared.warning, None);
    assert_eq!(fs::read_to_string(&prepared.path).unwrap(), "dados");
}

#[test]
fn first_install_uses_the_new_directory() {
    let root = tempfile::tempdir().unwrap();
    let new = dir(root.path(), "app.novo");
    let prepared = prepare_db(&new);
    assert_eq!(prepared.path, new.join(DB_FILE));
    assert_eq!(prepared.warning, None);
}

const OTHER_PGN: &str = "[White \"c\"]\n[Black \"d\"]\n[Result \"*\"]\n\n1. d4 d5 *\n";

/// Banco antigo inacessível em uma abertura e acessível na seguinte: nada se perde dos dois lados.
#[cfg(unix)]
#[test]
fn legacy_database_that_was_unreachable_is_merged_on_the_next_start() {
    let root = tempfile::tempdir().unwrap();
    let new = dir(root.path(), "app.novo");
    // Um link que aponta para si mesmo falha ao ser aberto por qualquer usuário, inclusive root.
    let link = root.path().join("com.exemplo.chessreview");
    std::os::unix::fs::symlink(&link, &link).unwrap();

    let prepared = prepare_db(&new);
    assert_eq!(prepared.path, new.join(DB_FILE));
    assert!(prepared.warning.is_some());

    // O app abre e o usuário importa uma partida e salva uma configuração no banco novo.
    {
        let store = Store::open(&prepared.path).unwrap();
        import_pgn(&store, OTHER_PGN).unwrap();
        store.set_setting("depth", "20").unwrap();
    }

    fs::remove_file(&link).unwrap();
    let old = dir_with_games(root.path(), "com.exemplo.chessreview");
    {
        let store = Store::open(&old.join(DB_FILE)).unwrap();
        import_pgn(&store, OTHER_PGN).unwrap(); // também existe no banco novo
        let id = |white: &str| {
            let book = OpeningBook::empty();
            let games = AppService::new(&store, &book).list_games().unwrap();
            games.iter().find(|g| g.white == white).unwrap().id
        };
        store.save_analysis(id("a"), &[]).unwrap();
        store.set_setting("depth", "10").unwrap();
        store.set_setting("threads", "4").unwrap();
    }

    let prepared = prepare_db(&new);
    assert_eq!(prepared.path, new.join(DB_FILE));
    assert_eq!(prepared.warning, None);
    {
        let store = Store::open(&prepared.path).unwrap();
        let book = OpeningBook::empty();
        let mut games: Vec<_> = AppService::new(&store, &book)
            .list_games()
            .unwrap()
            .into_iter()
            .map(|g| (g.white, store.get_analysis(g.id).unwrap().is_some()))
            .collect();
        games.sort();
        assert_eq!(games, [("a".to_string(), true), ("c".to_string(), false)]);
        assert_eq!(store.get_setting("depth").unwrap().as_deref(), Some("20"));
        assert_eq!(store.get_setting("threads").unwrap().as_deref(), Some("4"));
        store.set_setting("threads", "8").unwrap();
    }
    assert_eq!(count_games(&old.join(DB_FILE)), 2);

    // Resolvida a pendência, sobra só o banco e a migração não se repete.
    assert_eq!(fs::read_dir(&new).unwrap().count(), 1);
    import_pgn(
        &Store::open(&old.join(DB_FILE)).unwrap(),
        "[White \"e\"]\n[Black \"f\"]\n[Result \"*\"]\n\n1. c4 *\n",
    )
    .unwrap();
    assert_eq!(prepare_db(&new).warning, None);
    assert_eq!(count_games(&new.join(DB_FILE)), 2);
}

/// Pasta-mãe que não pode ser listada: mesma garantia.
#[cfg(unix)]
#[test]
fn unreadable_parent_directory_does_not_cancel_the_migration() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    dir_with_games(root.path(), "com.exemplo.chessreview");
    let new = dir(root.path(), "app.novo");
    let chmod = |mode| fs::set_permissions(root.path(), fs::Permissions::from_mode(mode)).unwrap();

    chmod(0o311); // permite entrar, mas não listar
    if fs::read_dir(root.path()).is_ok() {
        chmod(0o755);
        eprintln!("ignorado: este usuário (root?) não é barrado por permissões");
        return;
    }
    let prepared = prepare_db(&new);
    import_pgn(&Store::open(&prepared.path).unwrap(), OTHER_PGN).unwrap();
    chmod(0o755);
    assert!(prepared.warning.is_some());

    assert_eq!(prepare_db(&new).warning, None);
    assert_eq!(count_games(&new.join(DB_FILE)), 2);
}
