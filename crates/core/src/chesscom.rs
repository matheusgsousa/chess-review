//! Sincronização com a API pública do chess.com (somente leitura, sem credenciais).

use crate::pgn::{read_games, Headers, PgnError};
use crate::store::{fnv1a, Store, StoreError};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeSet;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const CLOSED_MONTH_GRACE_SECS: i64 = 48 * 3600;
const RECENT_WINDOW_SECS: i64 = 90 * 86_400;
const RATE_LIMIT_BACKOFF_SECS: [u64; 3] = [5, 15, 45];
const MAX_RETRY_AFTER_SECS: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Month {
    pub year: u16,
    pub month: u8,
}

impl Month {
    pub fn from_unix(ts: i64) -> Self {
        let days = ts.div_euclid(86_400) + 719_468;
        let era = days.div_euclid(146_097);
        let doe = days.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let m = mp + if mp < 10 { 3 } else { -9 };
        let year = y + if m <= 2 { 1 } else { 0 };
        Self {
            year: year as u16,
            month: m as u8,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let (y, m) = s.trim().split_once('-')?;
        if y.len() != 4 || m.len() != 2 {
            return None;
        }
        let year: u16 = y.parse().ok()?;
        let month: u8 = m.parse().ok()?;
        if !(1..=12).contains(&month) {
            return None;
        }
        Some(Self { year, month })
    }

    pub fn prev(self) -> Self {
        if self.month == 1 {
            Self {
                year: self.year.saturating_sub(1),
                month: 12,
            }
        } else {
            Self {
                year: self.year,
                month: self.month - 1,
            }
        }
    }

    pub fn next(self) -> Self {
        if self.month == 12 {
            Self {
                year: self.year + 1,
                month: 1,
            }
        } else {
            Self {
                year: self.year,
                month: self.month + 1,
            }
        }
    }

    pub fn end_unix(self) -> i64 {
        let next = self.next();
        days_from_civil(next.year as i64, next.month as i64, 1) * 86_400
    }

    pub fn is_closed(self, sync_started_at: i64) -> bool {
        sync_started_at >= self.end_unix() + CLOSED_MONTH_GRACE_SECS
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

impl fmt::Display for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

impl Serialize for Month {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Month {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Month::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("mês inválido: {s}")))
    }
}

fn default_rules() -> String {
    "chess".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteGame {
    pub url: String,
    pub pgn: String,
    pub end_time: i64,
    pub rules: String,
}

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("usuário \"{0}\" não encontrado no chess.com")]
    UserNotFound(String),
    #[error("limite de requisições do chess.com atingido")]
    RateLimited { retry_after: Option<Duration> },
    #[error("falha de rede ao consultar o chess.com: {0}")]
    Network(String),
    #[error("resposta inesperada do chess.com: {0}")]
    BadResponse(String),
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncRange {
    Recent,
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyncProgress {
    pub month: Month,
    pub done: usize,
    pub total: usize,
    pub new_games: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Interruption {
    Cancelled,
    Failed { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyncReport {
    pub new_games: usize,
    pub total_games: usize,
    pub skipped_variants: usize,
    pub skipped_unreadable: usize,
    pub months_done: usize,
    pub months_total: usize,
    pub interrupted: Option<Interruption>,
    pub stale_secs: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthArchive {
    pub games: Vec<RemoteGame>,
    pub stale_age: Option<Duration>,
}

pub trait ChessComSource {
    fn months(&self, user: &str) -> Result<Vec<Month>, SyncError>;
    fn games(&self, user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError>;

    fn archive(&self, user: &str, month: Month) -> Result<MonthArchive, SyncError> {
        Ok(MonthArchive {
            games: self.games(user, month)?,
            stale_age: None,
        })
    }
}

#[derive(Deserialize)]
struct Archives {
    archives: Vec<String>,
}

#[derive(Deserialize)]
struct Archive {
    games: Vec<ArchiveGame>,
}

#[derive(Deserialize)]
struct ArchiveGame {
    url: String,
    pgn: Option<String>,
    #[serde(default)]
    end_time: i64,
    #[serde(default = "default_rules")]
    rules: String,
}

/// Interpreta o JSON de `/pub/player/{user}/games/archives`.
pub fn parse_archives(json: &str) -> Result<Vec<Month>, SyncError> {
    let list: Archives =
        serde_json::from_str(json).map_err(|e| SyncError::BadResponse(e.to_string()))?;
    let mut months = Vec::new();
    for url in list.archives {
        let mut parts = url.trim_end_matches('/').rsplit('/');
        let Some(m_str) = parts.next() else {
            continue;
        };
        let Some(y_str) = parts.next() else {
            continue;
        };
        if let Some(month) = Month::parse(&format!("{y_str}-{m_str}")) {
            months.push(month);
        }
    }
    Ok(months)
}

/// Interpreta o JSON de `/pub/player/{user}/games/{AAAA}/{MM}`; ignora partidas sem PGN.
pub fn parse_archive(json: &str) -> Result<Vec<RemoteGame>, SyncError> {
    let archive: Archive =
        serde_json::from_str(json).map_err(|e| SyncError::BadResponse(e.to_string()))?;
    Ok(archive
        .games
        .into_iter()
        .filter_map(|g| {
            g.pgn.map(|pgn| RemoteGame {
                url: g.url,
                pgn,
                end_time: g.end_time,
                rules: g.rules,
            })
        })
        .collect())
}

pub fn months_in_last_90_days(now: i64) -> Vec<Month> {
    let end = Month::from_unix(now);
    let start = Month::from_unix(now - RECENT_WINDOW_SECS);
    let mut out = Vec::new();
    let mut cur = end;
    while cur >= start {
        out.push(cur);
        if cur == start {
            break;
        }
        cur = cur.prev();
    }
    out
}

pub(crate) fn sync_with_source(
    source: &dyn ChessComSource,
    store: &Store,
    user: &str,
    range: SyncRange,
    now: i64,
    cancel: &AtomicBool,
    on_progress: impl FnMut(SyncProgress),
) -> Result<SyncReport, SyncError> {
    sync_with_sleep_hook(source, store, user, range, now, cancel, on_progress, |d| {
        sleep_cancellable(d, cancel)
    })
}

#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn sync_with_sleep_hook(
    source: &dyn ChessComSource,
    store: &Store,
    user: &str,
    range: SyncRange,
    now: i64,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(SyncProgress),
    mut on_sleep: impl FnMut(Duration) -> bool,
) -> Result<SyncReport, SyncError> {
    let empty_cancelled = || SyncReport {
        new_games: 0,
        total_games: 0,
        skipped_variants: 0,
        skipped_unreadable: 0,
        months_done: 0,
        months_total: 0,
        interrupted: Some(Interruption::Cancelled),
        stale_secs: None,
    };

    if cancel.load(Ordering::Relaxed) {
        return Ok(empty_cancelled());
    }

    let current_month = Month::from_unix(now);
    let available: BTreeSet<Month> =
        match retry_with_backoff(cancel, &mut on_sleep, || source.months(user)) {
            RetryOutcome::Ok(list) => list.into_iter().collect(),
            RetryOutcome::Cancelled => return Ok(empty_cancelled()),
            RetryOutcome::Err(err) => return Err(err),
        };

    let candidate_months: Vec<Month> = match range {
        SyncRange::Recent => months_in_last_90_days(now)
            .into_iter()
            .filter(|m| *m == current_month || available.contains(m))
            .collect(),
        SyncRange::Full => {
            let mut set = available;
            set.insert(current_month);
            set.into_iter().rev().collect()
        }
    };

    let already_synced = store.synced_months(user)?;
    let target_months: Vec<Month> = candidate_months
        .into_iter()
        .filter(|m| !(m.is_closed(now) && already_synced.contains(&m.to_string())))
        .collect();

    let mut report = SyncReport {
        new_games: 0,
        total_games: 0,
        skipped_variants: 0,
        skipped_unreadable: 0,
        months_done: 0,
        months_total: target_months.len(),
        interrupted: None,
        stale_secs: None,
    };

    const STALE_RETRY_WAITS_SECS: [u64; 3] = [2, 4, 6];
    let mut stale_retry_idx = 0usize;

    for month in target_months {
        if cancel.load(Ordering::Relaxed) {
            report.interrupted = Some(Interruption::Cancelled);
            return Ok(report);
        }

        on_progress(SyncProgress {
            month,
            done: report.months_done,
            total: report.months_total,
            new_games: report.new_games,
        });

        let mut best =
            match retry_with_backoff(cancel, &mut on_sleep, || source.archive(user, month)) {
                RetryOutcome::Ok(archive) => archive,
                RetryOutcome::Cancelled => {
                    report.interrupted = Some(Interruption::Cancelled);
                    return Ok(report);
                }
                RetryOutcome::Err(err) => {
                    if report.months_done == 0 {
                        return Err(err);
                    }
                    report.interrupted = Some(Interruption::Failed {
                        message: err.to_string(),
                    });
                    return Ok(report);
                }
            };

        let mut cancelled_during_stale_wait = false;
        while is_relevant_stale(month, &best, now) && stale_retry_idx < STALE_RETRY_WAITS_SECS.len()
        {
            let wait = Duration::from_secs(STALE_RETRY_WAITS_SECS[stale_retry_idx]);
            if cancel.load(Ordering::Relaxed) || !on_sleep(wait) || cancel.load(Ordering::Relaxed) {
                cancelled_during_stale_wait = true;
                break;
            }
            stale_retry_idx += 1;
            match source.archive(user, month) {
                Ok(candidate) => {
                    let is_newer =
                        candidate.stale_age.is_none() || candidate.stale_age < best.stale_age;
                    if is_newer && candidate.games.len() >= best.games.len() {
                        best = candidate;
                    }
                }
                Err(_) => break,
            }
        }

        let mut prepared: Vec<(String, Headers, String)> = Vec::new();
        for remote in best.games {
            if !remote.rules.eq_ignore_ascii_case("chess") {
                report.skipped_variants += 1;
                continue;
            }
            let raw_games = read_games(&remote.pgn);
            if raw_games.is_empty() {
                report.skipped_unreadable += 1;
                continue;
            }
            let single = raw_games.len() == 1;
            for raw in raw_games {
                match raw.game {
                    Ok(parsed) => {
                        report.total_games += 1;
                        let trimmed = raw.text.trim();
                        let key =
                            if single && parsed.headers.link.is_none() && !remote.url.is_empty() {
                                remote.url.clone()
                            } else {
                                parsed
                                    .headers
                                    .link
                                    .clone()
                                    .unwrap_or_else(|| format!("pgn:{:016x}", fnv1a(trimmed)))
                            };
                        prepared.push((key, parsed.headers, trimmed.to_string()));
                    }
                    Err(PgnError::UnsupportedVariant { .. }) => {
                        report.skipped_variants += 1;
                    }
                    Err(_) => {
                        report.skipped_unreadable += 1;
                    }
                }
            }
        }

        let used_age = best
            .stale_age
            .and_then(|d| i64::try_from(d.as_secs()).ok())
            .unwrap_or(0);
        let closed_at = month.is_closed(now.saturating_sub(used_age)).then_some(now);
        let new_in_month =
            match store.save_month_games(user, &month.to_string(), closed_at, &prepared) {
                Ok(n) => n,
                Err(err) => {
                    if report.months_done == 0 {
                        return Err(err.into());
                    }
                    report.interrupted = Some(Interruption::Failed {
                        message: err.to_string(),
                    });
                    return Ok(report);
                }
            };
        report.new_games += new_in_month;
        report.months_done += 1;

        if month_stale_still_open(month, best.stale_age, now) {
            if let Some(age) = best.stale_age {
                let secs = age.as_secs();
                report.stale_secs = Some(report.stale_secs.map_or(secs, |prev| prev.max(secs)));
            }
        }

        on_progress(SyncProgress {
            month,
            done: report.months_done,
            total: report.months_total,
            new_games: report.new_games,
        });

        if cancelled_during_stale_wait {
            report.interrupted = Some(Interruption::Cancelled);
            return Ok(report);
        }
    }

    Ok(report)
}

fn month_stale_still_open(month: Month, stale_age: Option<Duration>, now: i64) -> bool {
    let Some(age) = stale_age else {
        return false;
    };
    let age_secs = i64::try_from(age.as_secs()).unwrap_or(i64::MAX);
    !month.is_closed(now.saturating_sub(age_secs))
}

fn is_relevant_stale(month: Month, archive: &MonthArchive, now: i64) -> bool {
    month_stale_still_open(month, archive.stale_age, now)
}

enum RetryOutcome<T> {
    Ok(T),
    Cancelled,
    Err(SyncError),
}

fn retry_with_backoff<T>(
    cancel: &AtomicBool,
    on_sleep: &mut impl FnMut(Duration) -> bool,
    mut op: impl FnMut() -> Result<T, SyncError>,
) -> RetryOutcome<T> {
    let mut attempt = 0usize;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return RetryOutcome::Cancelled;
        }
        match op() {
            Ok(value) => return RetryOutcome::Ok(value),
            Err(SyncError::RateLimited { retry_after })
                if attempt < RATE_LIMIT_BACKOFF_SECS.len() =>
            {
                let wait = retry_after
                    .map(|d| d.min(Duration::from_secs(MAX_RETRY_AFTER_SECS)))
                    .unwrap_or_else(|| Duration::from_secs(RATE_LIMIT_BACKOFF_SECS[attempt]));
                attempt += 1;
                if !on_sleep(wait) {
                    return RetryOutcome::Cancelled;
                }
            }
            Err(err) => return RetryOutcome::Err(err),
        }
    }
}

fn sleep_cancellable(duration: Duration, cancel: &AtomicBool) -> bool {
    if duration.is_zero() {
        return !cancel.load(Ordering::Relaxed);
    }
    let deadline = Instant::now() + duration;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        let now = Instant::now();
        if now >= deadline {
            return true;
        }
        thread::sleep((deadline - now).min(Duration::from_millis(50)));
    }
}

const HTTP_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_BODY_BYTES: u64 = 64 * 1024 * 1024;

/// Cliente HTTP real da PubAPI.
pub struct HttpSource {
    agent: ureq::Agent,
    user_agent: String,
    base_url: String,
}

impl HttpSource {
    pub fn new(contact: &str) -> Self {
        Self::with_base_url(contact, "https://api.chess.com")
    }

    pub fn with_base_url(contact: &str, base_url: &str) -> Self {
        Self::with_base_url_and_timeout(contact, base_url, HTTP_TIMEOUT)
    }

    pub fn with_base_url_and_timeout(contact: &str, base_url: &str, timeout: Duration) -> Self {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(timeout))
            .build();
        Self {
            agent: ureq::Agent::new_with_config(config),
            user_agent: format!("chess-review/0.1 ({contact})"),
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    fn get_text(&self, url: &str, user_for_404: Option<&str>) -> Result<Option<String>, SyncError> {
        Ok(self.get_text_with_stale(url, user_for_404)?.0)
    }

    fn get_text_with_stale(
        &self,
        url: &str,
        user_for_404: Option<&str>,
    ) -> Result<(Option<String>, Option<Duration>), SyncError> {
        let mut resp = self
            .agent
            .get(url)
            .header("User-Agent", &self.user_agent)
            .call()
            .map_err(|e| SyncError::Network(e.to_string()))?;

        let status = resp.status().as_u16();
        let stale_age = stale_age_from_headers(resp.headers());
        match status {
            200..=299 => {
                let body = resp
                    .body_mut()
                    .with_config()
                    .limit(MAX_BODY_BYTES)
                    .read_to_string()
                    .map_err(|e| SyncError::Network(e.to_string()))?;
                Ok((Some(body), stale_age))
            }
            404 => match user_for_404 {
                Some(user) => Err(SyncError::UserNotFound(user.to_string())),
                None => Ok((None, stale_age)),
            },
            410 => Ok((None, stale_age)),
            429 => {
                let retry_after = resp
                    .headers()
                    .get("Retry-After")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .map(Duration::from_secs);
                Err(SyncError::RateLimited { retry_after })
            }
            500..=599 => Err(SyncError::Network(format!("HTTP {status}"))),
            other => Err(SyncError::BadResponse(format!("HTTP {other}"))),
        }
    }
}

const STALE_LEEWAY_SECS: u64 = 10;

fn parse_max_age(headers: &ureq::http::HeaderMap) -> u64 {
    for value in headers.get_all("Cache-Control") {
        let Ok(text) = value.to_str() else {
            continue;
        };
        for part in text.split(',') {
            let Some((name, raw)) = part.split_once('=') else {
                continue;
            };
            if !name.trim().eq_ignore_ascii_case("max-age") {
                continue;
            }
            let raw = raw.trim();
            let unquoted = raw
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(raw);
            if let Ok(secs) = unquoted.parse::<u64>() {
                return secs;
            }
        }
    }
    0
}

fn stale_age_from_headers(headers: &ureq::http::HeaderMap) -> Option<Duration> {
    let age = headers
        .get("Age")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())?;
    let max_age = parse_max_age(headers);
    if age > max_age.saturating_add(STALE_LEEWAY_SECS) {
        Some(Duration::from_secs(age))
    } else {
        None
    }
}

fn validate_username(user: &str) -> Result<String, SyncError> {
    if user.is_empty()
        || !user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(SyncError::BadResponse(format!("usuário inválido: {user}")));
    }
    Ok(user.to_lowercase())
}

impl ChessComSource for HttpSource {
    fn months(&self, user: &str) -> Result<Vec<Month>, SyncError> {
        let user = validate_username(user)?;
        let url = format!("{}/pub/player/{user}/games/archives", self.base_url);
        match self.get_text(&url, Some(&user))? {
            Some(body) => parse_archives(&body),
            None => Err(SyncError::UserNotFound(user)),
        }
    }

    fn games(&self, user: &str, month: Month) -> Result<Vec<RemoteGame>, SyncError> {
        Ok(self.archive(user, month)?.games)
    }

    fn archive(&self, user: &str, month: Month) -> Result<MonthArchive, SyncError> {
        let user = validate_username(user)?;
        let url = format!(
            "{}/pub/player/{user}/games/{:04}/{:02}",
            self.base_url, month.year, month.month
        );
        let (body, stale_age) = self.get_text_with_stale(&url, None)?;
        let games = match body {
            Some(body) => parse_archive(&body)?,
            None => vec![],
        };
        Ok(MonthArchive { games, stale_age })
    }
}
