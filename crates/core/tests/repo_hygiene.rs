use chess_review_core::pgn::read_games;
use chess_review_core::service::Settings;
use std::path::Path;
use std::process::Command;

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn default_settings_have_no_personal_profile_or_machine_path() {
    let defaults = Settings::default();
    assert!(defaults.chesscom_user.is_empty());
    assert!(defaults.stockfish_path.is_empty());
}

#[test]
fn gitignore_blocks_internal_docs_local_settings_and_secrets() {
    let gitignore = std::fs::read_to_string(repo_root().join(".gitignore")).unwrap();
    let lines: Vec<&str> = gitignore.lines().map(str::trim).collect();
    for required in [
        "AGENTS.md",
        "CLAUDE.md",
        "GEMINI.md",
        "docs/",
        ".agent-workspace/",
        ".env",
        "*.key",
        "*.pem",
        "*.db",
        "*settings.local*",
    ] {
        assert!(
            lines.contains(&required),
            ".gitignore deve conter `{required}`"
        );
    }
}

#[test]
fn example_pgn_parses_cleanly_with_fictional_players() {
    let pgn = std::fs::read_to_string(repo_root().join("tests/partidas-exemplo.pgn")).unwrap();
    let games = read_games(&pgn);
    assert_eq!(games.len(), 3);
    for raw in games {
        let game = raw.game.expect("partida de exemplo deve ser válida");
        assert!(!game.moves.is_empty());
        assert!(
            matches!(game.headers.white.as_str(), "JogadorA" | "JogadorB"),
            "jogador branco inesperado: {}",
            game.headers.white
        );
        assert!(
            matches!(game.headers.black.as_str(), "JogadorA" | "JogadorB"),
            "jogador preto inesperado: {}",
            game.headers.black
        );
    }
}

#[test]
fn tracked_git_files_exclude_internal_docs_secrets_and_local_configs() {
    let root = repo_root();
    if !root.join(".git").exists() {
        return;
    }
    let output = Command::new("git")
        .args(["ls-files"])
        .current_dir(&root)
        .output()
        .expect("git ls-files deve executar");
    assert!(output.status.success());

    let tracked = String::from_utf8_lossy(&output.stdout);
    for file in tracked.lines() {
        let lower = file.to_ascii_lowercase();
        assert!(
            !matches!(file, "AGENTS.md" | "CLAUDE.md" | "GEMINI.md")
                && !file.starts_with("docs/")
                && !file.starts_with(".agent-workspace/"),
            "arquivo interno não deve estar rastreado no Git público: {file}"
        );
        assert!(
            !(lower.starts_with(".env") && lower != ".env.example")
                && !lower.ends_with(".key")
                && !lower.ends_with(".pem")
                && !lower.ends_with(".minisign")
                && !lower.ends_with(".sig")
                && !lower.ends_with(".db")
                && !lower.ends_with(".sqlite")
                && !lower.ends_with(".sqlite3")
                && !lower.contains("settings.local"),
            "arquivo sensível ou local não deve estar rastreado no Git: {file}"
        );
    }
}
