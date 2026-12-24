//! Cliente UCI: conversa com um Stockfish (ou outro motor UCI) como processo filho.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EngineInfo {
    pub name: String,
    pub author: String,
}

/// Pontuação do ponto de vista de quem joga na posição analisada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Score {
    Cp(i32),
    /// Mate em N lances (negativo: quem joga leva mate).
    Mate(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Depth(u32),
    MoveTimeMs(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Analysis {
    pub score: Score,
    pub best_uci: String,
    pub pv: Vec<String>,
    pub depth: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_score: Option<Score>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_uci: Option<String>,
}

/// Linhas pedidas ao motor por posição: a melhor e a segunda.
pub const MULTIPV: u32 = 2;

#[derive(Debug, Clone)]
pub struct EngineOptions {
    pub threads: u32,
    pub hash_mb: u32,
    pub multipv: u32,
    /// Tempo máximo sem resposta do motor (também vale para o `go`).
    pub response_timeout: Duration,
}

impl Default for EngineOptions {
    fn default() -> Self {
        Self {
            threads: 2,
            hash_mb: 128,
            multipv: MULTIPV,
            response_timeout: Duration::from_secs(120),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("não foi possível iniciar o motor em \"{path}\": {source}")]
    Spawn {
        path: String,
        source: std::io::Error,
    },
    #[error("o motor encerrou inesperadamente")]
    Died,
    #[error("o motor não respondeu a tempo")]
    Timeout,
    #[error("a posição não tem lances legais (fim de jogo)")]
    NoLegalMove,
    #[error("falha ao falar com o motor: {0}")]
    Io(#[from] std::io::Error),
}

pub trait Engine {
    fn analyse(&mut self, fen: &str, limit: Limit) -> Result<Analysis, EngineError>;
}

pub struct UciEngine {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    timeout: Duration,
}

impl UciEngine {
    fn spawn_process(path: &Path, timeout: Duration) -> Result<Self, EngineError> {
        let mut cmd = Command::new(path);
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|source| EngineError::Spawn {
            path: path.display().to_string(),
            source,
        })?;
        let stdin = child.stdin.take().expect("stdin pipe");
        let stdout = child.stdout.take().expect("stdout pipe");
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            stdin,
            lines,
            timeout,
        })
    }

    pub fn spawn(path: &Path, options: EngineOptions) -> Result<Self, EngineError> {
        let mut engine = Self::spawn_process(path, options.response_timeout)?;
        engine.send("uci")?;
        engine.wait_for(|l| l.trim() == "uciok")?;
        engine.send(&format!("setoption name Threads value {}", options.threads))?;
        engine.send(&format!("setoption name Hash value {}", options.hash_mb))?;
        if options.multipv > 1 {
            engine.send(&format!("setoption name MultiPV value {}", options.multipv))?;
        }
        engine.send("isready")?;
        engine.wait_for(|l| l.trim() == "readyok")?;
        Ok(engine)
    }

    /// Executa handshake UCI (`uci` -> `uciok`) e retorna metadados do motor,
    /// encerrando o processo em seguida.
    pub fn probe(path: &Path, timeout: Duration) -> Result<EngineInfo, EngineError> {
        let mut engine = Self::spawn_process(path, timeout)?;
        engine.send("uci")?;
        let deadline = Instant::now() + timeout;
        let mut name = String::new();
        let mut author = String::new();
        loop {
            let line = engine.next_line(deadline)?;
            let trimmed = line.trim();
            if trimmed == "uciok" {
                return Ok(EngineInfo { name, author });
            }
            if let Some(rest) = trimmed.strip_prefix("id name ") {
                name = rest.trim().to_string();
            } else if let Some(rest) = trimmed.strip_prefix("id author ") {
                author = rest.trim().to_string();
            }
        }
    }

    fn send(&mut self, cmd: &str) -> Result<(), EngineError> {
        writeln!(self.stdin, "{cmd}")
            .and_then(|_| self.stdin.flush())
            .map_err(|_| EngineError::Died)
    }

    fn wait_for(&mut self, mut done: impl FnMut(&str) -> bool) -> Result<(), EngineError> {
        let deadline = Instant::now() + self.timeout;
        loop {
            let line = self.next_line(deadline)?;
            if done(&line) {
                return Ok(());
            }
        }
    }

    fn next_line(&self, deadline: Instant) -> Result<String, EngineError> {
        let left = deadline.saturating_duration_since(Instant::now());
        match self.lines.recv_timeout(left) {
            Ok(l) => Ok(l),
            Err(RecvTimeoutError::Timeout) => Err(EngineError::Timeout),
            Err(RecvTimeoutError::Disconnected) => Err(EngineError::Died),
        }
    }
}

impl Engine for UciEngine {
    fn analyse(&mut self, fen: &str, limit: Limit) -> Result<Analysis, EngineError> {
        self.send(&format!("position fen {fen}"))?;
        self.send(&match limit {
            Limit::Depth(d) => format!("go depth {d}"),
            Limit::MoveTimeMs(ms) => format!("go movetime {ms}"),
        })?;
        let deadline = Instant::now() + self.timeout;
        let mut line1: Option<Info> = None;
        let mut line2: Option<Info> = None;
        loop {
            let line = match self.next_line(deadline) {
                Ok(l) => l,
                Err(e) => {
                    if matches!(e, EngineError::Timeout) {
                        let _ = self.send("stop");
                    }
                    return Err(e);
                }
            };
            if let Some(rest) = line.strip_prefix("bestmove") {
                let best = rest.split_whitespace().next().unwrap_or("(none)");
                if best == "(none)" || best == "0000" {
                    return Err(EngineError::NoLegalMove);
                }
                let info = line1.ok_or(EngineError::Died)?;
                let (second_score, second_uci) = match line2 {
                    Some(l2) => (Some(l2.score), l2.pv.into_iter().next()),
                    None => (None, None),
                };
                return Ok(Analysis {
                    score: info.score,
                    best_uci: best.to_string(),
                    pv: info.pv,
                    depth: info.depth,
                    second_score,
                    second_uci,
                });
            }
            if let Some(info) = parse_info(&line) {
                match info.multipv {
                    1 => line1 = Some(info),
                    2 => line2 = Some(info),
                    _ => {}
                }
            }
        }
    }
}

impl Drop for UciEngine {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, "quit");
        let _ = self.stdin.flush();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Info {
    multipv: u32,
    score: Score,
    pv: Vec<String>,
    depth: u32,
}

/// Interpreta uma linha `info`; aceita MultiPV 1 e 2, ignora limites (lower/upperbound) e linhas sem score/pv.
fn parse_info(line: &str) -> Option<Info> {
    let mut tokens = line.split_whitespace();
    if tokens.next()? != "info" {
        return None;
    }
    let (mut depth, mut score, mut multipv, mut bound) = (0u32, None, 1u32, false);
    let mut pv = Vec::new();
    while let Some(t) = tokens.next() {
        match t {
            "depth" => depth = tokens.next()?.parse().ok()?,
            "multipv" => multipv = tokens.next()?.parse().ok()?,
            "score" => {
                let kind = tokens.next()?;
                let value: i32 = tokens.next()?.parse().ok()?;
                score = Some(if kind == "mate" {
                    Score::Mate(value)
                } else {
                    Score::Cp(value)
                });
            }
            "lowerbound" | "upperbound" => bound = true,
            "pv" => {
                pv = tokens.by_ref().map(str::to_string).collect();
            }
            _ => {}
        }
    }
    if !(1..=2).contains(&multipv) || bound || pv.is_empty() {
        return None;
    }
    Some(Info {
        multipv,
        score: score?,
        pv,
        depth,
    })
}

/// Resolve o caminho do executável do motor.
/// Se `configured` não estiver vazio (após `trim()`), retorna esse caminho.
/// Caso contrário, retorna o primeiro caminho existente em `candidates` (ou no `PATH`).
pub fn resolve_engine_path(configured: &str, candidates: &[PathBuf]) -> Option<PathBuf> {
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        return Some(PathBuf::from(trimmed));
    }
    if let Some(found) = candidates.iter().find(|p| p.is_file()) {
        return Some(found.clone());
    }
    let exe_name = if cfg!(windows) {
        "stockfish.exe"
    } else {
        "stockfish"
    };
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
