//! An authenticated, rate-limited transport for the Spotify Web API.
//!
//! Typed calls share one `request` helper that adds the bearer token, limits
//! concurrency, honors `Retry-After`, and formats API errors. The gateway
//! handles capability differences before dispatch.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use thiserror::Error;
use tokio::sync::Semaphore;

use super::ApiSource;
use super::counts::Counts;
use super::models::*;
use crate::http::Http;

/// The most songs Spotify takes in one playlist write; more are refused
/// with "Too many ids requested".
pub const PLAYLIST_WRITE_LIMIT: usize = 100;

/// How far a playlist write sent in parts got.
#[derive(Debug, Default)]
pub struct PartedWrite {
    /// Songs that went through, from the start of the list.
    pub done: usize,
    /// The playlist's snapshot after the last part that went through.
    pub snapshot: Option<String>,
    /// Why the next part was refused; none when every part went through.
    pub error: Option<ApiError>,
}

impl PartedWrite {
    fn went_through(&mut self, songs: usize, snapshot: Option<String>) {
        self.done += songs;
        if snapshot.is_some() {
            self.snapshot = snapshot;
        }
    }
}

const BASE_URL: &str = "https://api.spotify.com/v1";
const MAX_IN_FLIGHT: usize = 6;
const MAX_BACKGROUND_IN_FLIGHT: usize = 4;
const RATE_LIMIT_RETRIES: u32 = 3;
const MAX_RETRY_AFTER: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, Error)]
pub enum ApiError {
    #[error("not signed in")]
    NotSignedIn,
    #[error("{message}")]
    Status { status: u16, message: String },
    #[error("Spotify is rate limiting requests; try again in a moment")]
    RateLimited,
    #[error("Spotify's Development Mode quota is exhausted; try again after the quota resets")]
    QuotaExhausted,
    #[error("your Spotify sign-in expired; please sign in again")]
    SignInExpired { api_source: ApiSource },
    #[error("network error: {0}")]
    Network(String),
    #[error("unexpected response from Spotify: {0}")]
    Decode(String),
    /// Refused here, before asking Spotify: an earlier recycling bin
    /// request for the same playlist is still going (round 178).
    #[error("an earlier request for this playlist is still going")]
    Busy,
}

impl ApiError {
    pub fn status(&self) -> Option<u16> {
        match self {
            Self::Status { status, .. } => Some(*status),
            _ => None,
        }
    }

    pub fn is_network(&self) -> bool {
        matches!(self, Self::Network(_))
    }
}

impl From<reqwest::Error> for ApiError {
    fn from(error: reqwest::Error) -> Self {
        if error.is_decode() {
            Self::Decode(error.to_string())
        } else {
            Self::Network(error.to_string())
        }
    }
}

pub type Result<T> = std::result::Result<T, ApiError>;

fn is_quota_exhausted(body: &str) -> bool {
    serde_json::from_str::<ApiErrorBody>(body)
        .ok()
        .and_then(|body| body.error.reason)
        .is_some_and(|reason| reason == "QUOTA_EXCEEDED")
}

/// The endpoint a request asked for, without the host or query: enough to
/// tell which endpoint spends which app's quota.
fn logged_path(path: &str) -> &str {
    let path = path.strip_prefix(BASE_URL).unwrap_or(path);
    path.split('?').next().unwrap_or_default()
}

/// Where bearer tokens come from.
///
/// The Web API is driven by a registered application's PKCE grant, refreshed
/// on demand and persisted so the browser is needed once per machine. Tokens
/// minted for Spotify's own desktop client are throttled on the Web API, so
/// they are never used here. `Fixed` exists only for tests.
#[derive(Clone)]
pub enum TokenProvider {
    Web(std::sync::Arc<WebTokens>),
}

impl TokenProvider {
    async fn access_token(&self) -> Result<String> {
        match self {
            Self::Web(tokens) => tokens.access_token(None).await,
        }
    }

    async fn invalidate(&self, rejected: &str) {
        let Self::Web(tokens) = self;
        let _ = tokens.access_token(Some(rejected)).await;
    }
}

/// The Web API grant, refreshed and persisted as it ages.
pub struct WebTokens {
    http: Http,
    token: tokio::sync::Mutex<crate::auth::StoredToken>,
    lease: crate::credentials::Lease,
    remember: std::sync::atomic::AtomicBool,
    storage_error: std::sync::Arc<dyn Fn(crate::credentials::Error) + Send + Sync>,
    source: ApiSource,
}

impl WebTokens {
    pub fn new(
        http: impl Into<Http>,
        token: crate::auth::StoredToken,
        lease: crate::credentials::Lease,
        source: ApiSource,
        storage_error: std::sync::Arc<dyn Fn(crate::credentials::Error) + Send + Sync>,
    ) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            http: http.into(),
            token: tokio::sync::Mutex::new(token),
            lease,
            remember: std::sync::atomic::AtomicBool::new(false),
            storage_error,
            source,
        })
    }

    /// Start persistence only after the Web API has verified the account.
    pub async fn remember(&self) -> std::result::Result<(), crate::credentials::Error> {
        let token = self.token.lock().await;
        self.remember
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let pending = self
            .lease
            .save(crate::credentials::Grant::Web(token.clone()));
        drop(token);
        pending.await
    }

    /// A valid access token, refreshing first when it is close to expiry or
    /// when `rejected`, the token a 401 refused, is still the current one. A
    /// request that finds the token already replaced reuses the new one.
    async fn access_token(&self, rejected: Option<&str>) -> Result<String> {
        let mut guard = self.token.lock().await;
        let force = rejected.is_some_and(|token| token == guard.access_token);
        if !self.lease.current() {
            return Err(ApiError::SignInExpired {
                api_source: self.source,
            });
        }
        if force || guard.needs_refresh() {
            let client_id = guard.client_id.clone();
            let refresh_token = guard.refresh_token.clone();
            match crate::auth::refresh(
                &self.http.client().map_err(ApiError::Network)?,
                &client_id,
                &refresh_token,
            )
            .await
            {
                Ok(response) => match crate::auth::StoredToken::from_response(
                    &client_id,
                    response,
                    Some(&refresh_token),
                ) {
                    Ok(updated) => {
                        if !self.lease.current() {
                            return Err(ApiError::SignInExpired {
                                api_source: self.source,
                            });
                        }
                        if self.remember.load(std::sync::atomic::Ordering::Relaxed) {
                            let pending = self
                                .lease
                                .save(crate::credentials::Grant::Web(updated.clone()));
                            let notice = self.storage_error.clone();
                            let lease = self.lease.clone();
                            tokio::spawn(async move {
                                if let Err(error) = pending.await
                                    && lease.current()
                                {
                                    notice(error);
                                }
                            });
                        }
                        *guard = updated;
                    }
                    Err(error) => {
                        log::warn!("token refresh returned an unusable response: {error}")
                    }
                },
                Err(crate::auth::TokenEndpointError::Rejected { .. }) => {
                    return Err(ApiError::SignInExpired {
                        api_source: self.source,
                    });
                }
                Err(
                    crate::auth::TokenEndpointError::Unreachable(detail)
                    | crate::auth::TokenEndpointError::Unsent(detail),
                ) => {
                    if force || guard.expired() {
                        return Err(ApiError::Network(detail));
                    }
                    log::warn!("token refresh failed, using the current token: {detail}");
                }
            }
        }
        Ok(guard.access_token.clone())
    }
}

/// What to start playing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayRequest {
    pub context_uri: Option<String>,
    pub uris: Vec<String>,
    pub offset_uri: Option<String>,
    pub offset_position: Option<u32>,
    pub position_ms: u32,
}

impl PlayRequest {
    pub fn context(uri: impl Into<String>) -> Self {
        Self {
            context_uri: Some(uri.into()),
            ..Self::default()
        }
    }

    pub fn tracks(uris: Vec<String>) -> Self {
        Self {
            uris,
            ..Self::default()
        }
    }

    pub fn starting_at_uri(mut self, uri: impl Into<String>) -> Self {
        self.offset_uri = Some(uri.into());
        self
    }

    pub fn starting_at_index(mut self, index: u32) -> Self {
        self.offset_position = Some(index);
        self
    }

    fn body(&self) -> Value {
        let mut body = serde_json::Map::new();
        // The Web API plays a lone track or episode only as `uris`; as a
        // `context_uri` it answers 400 "Non supported context uri". (librespot
        // takes a track as a context, so local playback keeps that form.)
        let single_item = self
            .context_uri
            .as_deref()
            .filter(|uri| matches!(crate::util::uri_kind(uri), Some("track" | "episode")))
            // A resume can name a later song than the context's (autoplay moved
            // on): the named song is the one to play.
            .map(|context| self.offset_uri.as_deref().unwrap_or(context));
        if let Some(item) = single_item {
            body.insert("uris".into(), json!([item]));
        } else if let Some(context) = &self.context_uri {
            body.insert("context_uri".into(), json!(context));
        } else if !self.uris.is_empty() {
            body.insert("uris".into(), json!(self.uris));
        }
        // A single item is the start: an offset naming it adds nothing.
        let offset = single_item.is_none();
        if let Some(uri) = self.offset_uri.as_ref().filter(|_| offset) {
            body.insert("offset".into(), json!({ "uri": uri }));
        } else if let Some(position) = self.offset_position.filter(|_| offset) {
            body.insert("offset".into(), json!({ "position": position }));
        }
        if self.position_ms > 0 {
            body.insert("position_ms".into(), json!(self.position_ms));
        }
        Value::Object(body)
    }
}

/// Live view of the client's traffic, shared with the interface so it can
/// show that the app is talking to Spotify rather than being slow itself.
pub struct NetActivity {
    started_at: Instant,
    in_flight: AtomicUsize,
    /// Milliseconds since `started_at` when the oldest current burst began.
    busy_since_ms: AtomicU64,
    /// How many times Spotify answered the shared app with "too many
    /// requests", so the interface can suggest a personal app.
    shared_rate_limits: AtomicU64,
    /// Until when a source's requests are held back, and whether for an
    /// exhausted quota or a long `Retry-After`, for the interface's banner.
    paused: Mutex<Option<Pause>>,
    /// Until when what Spotify refused is read over the playback session
    /// instead, once a read was: for the interface's note.
    moved: Mutex<Option<Instant>>,
    /// Requests sent, by source and endpoint, since the last summary.
    counts: Mutex<Counts>,
    /// The file each summary is added to, if one is kept.
    counts_file: Option<std::path::PathBuf>,
    /// How many requests were sent in the latest quarter hour in which
    /// Spotify refused one, from the file or since: the request counter's
    /// 100%. Naught while no refusal is on record.
    limit: AtomicU32,
    /// Where holds are kept across restarts, and the holds read from it or
    /// made since, by source: until when, as Unix seconds, and whether for
    /// the quota.
    hold_file: Option<std::path::PathBuf>,
    saved_holds: Mutex<Vec<SavedHold>>,
}

/// Requests held back from Spotify: until `until`, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pause {
    pub until: Instant,
    /// Spotify's Development Mode quota is exhausted, rather than a long
    /// rate limit.
    pub quota: bool,
}

/// How often the requests Spotify was sent are summed up in the log.
const COUNTS_EVERY: Duration = Duration::from_secs(15 * 60);

/// How long requests are held back when the quota is exhausted and Spotify
/// does not say for how long: tried again after this.
const QUOTA_PAUSE: Duration = Duration::from_secs(60 * 60);

/// A `Retry-After` longer than this is not waited out by the requests
/// asking: they fail at once until it ends, and the interface says so.
const LONG_WAIT: Duration = Duration::from_secs(60);

/// The endpoint `path` names, with every id replaced by `:id`, so the
/// counts say which kind of request was sent and nothing about what it
/// was for: only Spotify's own words stay.
fn endpoint_of(path: &str) -> String {
    const WORDS: &[&str] = &[
        "me",
        "player",
        "playlists",
        "items",
        "tracks",
        "albums",
        "artists",
        "top-tracks",
        "related-artists",
        "shows",
        "episodes",
        "audiobooks",
        "chapters",
        "search",
        "browse",
        "new-releases",
        "categories",
        "featured-playlists",
        "recommendations",
        "users",
        "following",
        "contains",
        "queue",
        "recently-played",
        "currently-playing",
        "devices",
        "top",
        "images",
        "volume",
        "play",
        "pause",
        "next",
        "previous",
        "seek",
        "repeat",
        "shuffle",
        "markets",
        "genre-seeds",
        "audio-features",
        "audio-analysis",
        "followers",
        "library",
    ];
    let mut parts = Vec::new();
    for segment in logged_path(path)
        .split('/')
        .filter(|segment| !segment.is_empty())
    {
        parts.push(if WORDS.contains(&segment) {
            segment
        } else {
            ":id"
        });
    }
    format!("/{}", parts.join("/"))
}

impl Default for NetActivity {
    fn default() -> Self {
        Self {
            started_at: Instant::now(),
            in_flight: AtomicUsize::new(0),
            busy_since_ms: AtomicU64::new(0),
            shared_rate_limits: AtomicU64::new(0),
            paused: Mutex::new(None),
            moved: Mutex::new(None),
            counts: Mutex::new(Counts::default()),
            counts_file: None,
            limit: AtomicU32::new(0),
            hold_file: None,
            saved_holds: Mutex::new(Vec::new()),
        }
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX))
}

/// A hold kept across restarts: whose requests wait, until when (Unix
/// seconds), whether for the quota, and, for the quota, for which endpoint.
#[derive(Clone, Debug, PartialEq)]
struct SavedHold {
    source: String,
    until: i64,
    quota: bool,
    endpoint: String,
}

/// The endpoint a quota hold saved before holds named one belongs to: the
/// one Spotify had refused.
const REFUSED_BEFORE: &str = "/playlists/:id/items";

impl NetActivity {
    /// Activity that keeps each source's hold in `file` across restarts:
    /// one still running when Sirensong starts holds its requests back at
    /// once, so a restart sends nothing only to be refused again.
    pub fn remembering_holds(file: std::path::PathBuf) -> Self {
        let saved: Vec<SavedHold> = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| value.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|hold| {
                let quota = hold.get("quota")?.as_bool()?;
                Some(SavedHold {
                    source: hold.get("source")?.as_str()?.to_string(),
                    until: hold.get("until")?.as_i64()?,
                    quota,
                    endpoint: match hold.get("endpoint").and_then(Value::as_str) {
                        Some(endpoint) => endpoint.to_string(),
                        None if quota => REFUSED_BEFORE.to_string(),
                        None => String::new(),
                    },
                })
            })
            .filter(|hold| hold.until > unix_now())
            .collect();
        let activity = Self {
            hold_file: Some(file),
            saved_holds: Mutex::new(saved.clone()),
            ..Self::default()
        };
        for hold in &saved {
            let left = Duration::from_secs(u64::try_from(hold.until - unix_now()).unwrap_or(0));
            log::info!(
                "Spotify requests for {} {} held back from before the restart for {}s",
                hold.source,
                hold.endpoint,
                left.as_secs()
            );
            activity.note_pause(Pause {
                until: Instant::now() + left,
                quota: hold.quota,
            });
        }
        activity
    }

    /// The hold kept from before that stops `source`'s requests to
    /// `endpoint`, if one still runs.
    fn saved_hold(&self, source: ApiSource, endpoint: &str) -> Option<Pause> {
        let name = source.to_string();
        let saved = self
            .saved_holds
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = unix_now();
        saved
            .iter()
            .filter(|hold| hold.source == name && hold.until > now)
            .filter(|hold| !hold.quota || hold.endpoint == endpoint)
            // A wait over everything is the one to tell, a quota or not.
            .max_by_key(|hold| (!hold.quota, hold.until))
            .map(|hold| Pause {
                until: Instant::now()
                    + Duration::from_secs(u64::try_from(hold.until - now).unwrap_or(0)),
                quota: hold.quota,
            })
    }

    /// Until when Spotify holds `source`'s requests to `path` back because
    /// its quota for them is spent; `None` while a rate limit holds them.
    pub fn quota_hold(&self, source: ApiSource, path: &str) -> Option<Instant> {
        self.saved_hold(source, &endpoint_of(path))
            .filter(|pause| pause.quota)
            .map(|pause| pause.until)
    }

    /// A read Spotify refused until `until` went over the playback session.
    pub fn note_moved(&self, until: Instant) {
        let mut moved = self
            .moved
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *moved = Some(moved.map_or(until, |before| before.max(until)));
    }

    /// Until when what Spotify refused is read over the playback session, if
    /// any of it was.
    pub fn moved(&self) -> Option<Instant> {
        let moved = *self
            .moved
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        moved.filter(|until| *until > Instant::now())
    }

    /// Keep `pause` for `source`, across restarts too where there is a file.
    fn save_hold(&self, source: ApiSource, pause: Pause, endpoint: &str) {
        let name = source.to_string();
        let until = unix_now().saturating_add(
            i64::try_from(pause.until.saturating_duration_since(Instant::now()).as_secs())
                .unwrap_or(i64::MAX),
        );
        let text = {
            let mut saved = self
                .saved_holds
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let now = unix_now();
            saved.retain(|hold| {
                hold.until > now
                    && !(hold.source == name
                        && hold.quota == pause.quota
                        && hold.endpoint == endpoint)
            });
            saved.push(SavedHold {
                source: name,
                until,
                quota: pause.quota,
                endpoint: endpoint.to_string(),
            });
            Value::Array(
                saved
                    .iter()
                    .map(|hold| {
                        json!({
                            "source": hold.source,
                            "until": hold.until,
                            "quota": hold.quota,
                            "endpoint": hold.endpoint,
                        })
                    })
                    .collect(),
            )
            .to_string()
        };
        let Some(file) = &self.hold_file else {
            return;
        };
        if let Some(parent) = file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(error) = std::fs::write(file, text) {
            log::warn!("couldn't keep the Spotify hold for after a restart: {error}");
        }
    }

    /// Adds each summary of the counts to `file`, from which lines past
    /// their time go now.
    pub fn keeping_counts(mut self, file: std::path::PathBuf) -> Self {
        super::counts::forget_old(&file, jiff::Timestamp::now());
        if let Some(limit) = super::counts::limit_from(&file) {
            self.limit.store(limit, Ordering::SeqCst);
        }
        self.counts_file = Some(file);
        self
    }

    fn now_ms(&self) -> u64 {
        self.started_at.elapsed().as_millis() as u64
    }

    fn begin(&self) {
        if self.in_flight.fetch_add(1, Ordering::SeqCst) == 0 {
            self.busy_since_ms.store(self.now_ms(), Ordering::SeqCst);
        }
    }

    fn end(&self) {
        self.in_flight.fetch_sub(1, Ordering::SeqCst);
    }

    /// How many "too many requests" answers the shared app has had. It only
    /// grows: compare it with an earlier reading to see a new one.
    pub fn shared_rate_limits(&self) -> u64 {
        self.shared_rate_limits.load(Ordering::SeqCst)
    }

    /// Whether requests are held back, until when and why: the latest pause
    /// still running, for the interface's banner.
    pub fn paused(&self) -> Option<Pause> {
        let paused = *self
            .paused
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        paused.filter(|pause| pause.until > Instant::now())
    }

    fn note_pause(&self, pause: Pause) {
        let mut paused = self
            .paused
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *paused = Some(match *paused {
            Some(held) if held.until > pause.until && held.until > Instant::now() => held,
            _ => pause,
        });
    }

    /// Counts a request to `path` from `source` and whether Spotify refused
    /// it; every [`COUNTS_EVERY`], the counts so far go to the log, the most
    /// sent first, and start again.
    fn count(&self, source: ApiSource, path: &str, refused: bool) {
        // A quarter hour that is over ends first, so this request is counted
        // in the one it was sent in.
        self.sum_up_if_due();
        self.counts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .count(source, endpoint_of(path), refused);
    }

    /// Counts a read asked of the player's connection, by its kind.
    pub fn count_player_read(&self, kind: &'static str) {
        *self
            .counts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .player
            .entry(kind)
            .or_default() += 1;
    }

    /// Whether this computer's player plays now, whether music plays on
    /// another device, and the summary if it is due: a quarter of an hour
    /// ends without a request, too.
    pub fn note_listening(&self, playing: bool, elsewhere: bool) {
        {
            let mut counts = self
                .counts
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            counts.listening(playing);
            counts.music_elsewhere(elsewhere);
        }
        self.sum_up_if_due();
    }

    fn sum_up_if_due(&self) {
        let done = {
            let mut counts = self
                .counts
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if counts.since.elapsed() < COUNTS_EVERY {
                return;
            }
            counts.take()
        };
        log_counts(&done, "the last 15 minutes");
        if let Some(file) = &self.counts_file {
            done.append(file);
        }
    }

    /// Adds the counts so far to the file, before Sirensong ends.
    pub fn keep_counts_now(&self) {
        let done = self
            .counts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(file) = &self.counts_file {
            done.append(file);
        }
    }

    /// Counts a request to `path` Spotify asked to wait with, and the
    /// refusal, in the same quarter hour; what was sent by then becomes the
    /// request counter's 100%.
    fn note_refusal(
        &self,
        source: ApiSource,
        path: &str,
        quota: bool,
        retry_after: Option<Duration>,
    ) {
        self.sum_up_if_due();
        let mut counts = self
            .counts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        counts.count(source, endpoint_of(path), true);
        let sent = counts.total_sent();
        counts.refusals.push(super::counts::Refusal {
            at: jiff::Timestamp::now(),
            source: source.to_string(),
            endpoint: endpoint_of(path),
            quota,
            retry_after,
            sent: Some(sent),
        });
        self.limit.store(sent.max(1), Ordering::SeqCst);
    }

    /// What the request counter shows: how many requests were sent in this
    /// quarter hour, and how many in the latest one in which Spotify refused
    /// one, if any is on record.
    pub fn request_meter(&self) -> (u32, Option<u32>) {
        let sent = {
            let counts = self
                .counts
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            // A quarter hour with nothing sent ends only at the next request.
            if counts.since.elapsed() < COUNTS_EVERY {
                counts.total_sent()
            } else {
                0
            }
        };
        let limit = self.limit.load(Ordering::SeqCst);
        (sent, (limit > 0).then_some(limit))
    }

    /// Counts `sent` requests in this quarter hour, the last of them refused
    /// when `refused`, for a test of the request counter.
    #[cfg(test)]
    pub(crate) fn count_for_test(&self, sent: u32, refused: bool) {
        for n in 0..sent {
            if refused && n + 1 == sent {
                self.note_refusal(ApiSource::Personal, "/me/tracks", false, None);
            } else {
                self.count(ApiSource::Personal, "/me/tracks", false);
            }
        }
    }

    /// The counts so far, to the log, without starting again: when the quota
    /// runs out, so the log says what spent it.
    fn log_counts_now(&self, why: &str) {
        let counts = self
            .counts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        log_counts(&counts, why);
    }

    fn note_rate_limit(&self, source: ApiSource) {
        if source == ApiSource::Shared {
            self.shared_rate_limits.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// Requests have been in flight continuously for at least `for_at_least`.
    pub fn busy(&self, for_at_least: Duration) -> bool {
        self.in_flight.load(Ordering::SeqCst) > 0
            && self
                .now_ms()
                .saturating_sub(self.busy_since_ms.load(Ordering::SeqCst))
                >= for_at_least.as_millis() as u64
    }
}

/// `counts` to the log as one line: each endpoint with how many requests
/// went to it and, after a slash, how many were refused.
fn log_counts(counts: &Counts, why: &str) {
    if counts.sent.is_empty() {
        return;
    }
    let mut sent: Vec<_> = counts.sent.iter().collect();
    sent.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0)));
    let total: u32 = sent.iter().map(|(_, (count, _))| count).sum();
    let listed: Vec<String> = sent
        .iter()
        .map(|((source, endpoint), (count, refused))| {
            if *refused > 0 {
                format!("{source} {endpoint} {count}/{refused}")
            } else {
                format!("{source} {endpoint} {count}")
            }
        })
        .collect();
    log::info!("Spotify requests in {why}: {total}: {}", listed.join(", "));
}

tokio::task_local! {
    static UNSEEN: ();
}

/// Runs requests nothing on screen waits for without showing them as
/// activity. Checking a grant in the background retries through rate
/// limits for as long as Spotify keeps refusing, and would otherwise hold
/// the "Waiting for Spotify" spinner up over an app that is ready to use.
pub async fn unseen<F: std::future::Future>(future: F) -> F::Output {
    UNSEEN.scope((), future).await
}

/// Decrements the in-flight count even if the request future is dropped.
struct ActivityGuard<'a>(&'a NetActivity);

impl<'a> ActivityGuard<'a> {
    /// Counts a request as activity, unless it runs [`unseen`].
    fn begin(activity: &'a NetActivity) -> Option<Self> {
        if UNSEEN.try_with(|_| ()).is_ok() {
            return None;
        }
        activity.begin();
        Some(Self(activity))
    }
}

impl Drop for ActivityGuard<'_> {
    fn drop(&mut self) {
        self.0.end();
    }
}

pub struct ApiClient {
    #[cfg(test)]
    base_url: Option<String>,
    http: Http,
    tokens: Mutex<Option<TokenProvider>>,
    limiter: Semaphore,
    background_limiter: Semaphore,
    queue_writes: tokio::sync::Mutex<()>,
    cooldown_until: tokio::sync::Mutex<Instant>,
    partner_cooldown_until: tokio::sync::Mutex<Instant>,
    /// Requests are held back until then: the quota is exhausted, or
    /// Spotify asked for a long wait. They fail at once rather than ask.
    held_until: Mutex<Option<Pause>>,
    /// Endpoints whose quota Spotify said is spent, and until when. Spotify
    /// counts groups of endpoints apart, so only the one refused waits; any
    /// other it also refuses is then held the same way.
    quota_held: Mutex<std::collections::HashMap<String, Pause>>,
    search_limit: u32,
    artist_albums_limit: u32,
    source: ApiSource,
    activity: Arc<NetActivity>,
}

impl ApiClient {
    /// Give one authorized source independent foreground and background request budgets.
    pub fn new(
        http: impl Into<Http>,
        activity: Arc<NetActivity>,
        search_limit: u32,
        artist_albums_limit: u32,
        source: ApiSource,
    ) -> Self {
        Self {
            #[cfg(test)]
            base_url: None,
            http: http.into(),
            tokens: Mutex::new(None),
            limiter: Semaphore::new(MAX_IN_FLIGHT),
            background_limiter: Semaphore::new(MAX_BACKGROUND_IN_FLIGHT),
            queue_writes: tokio::sync::Mutex::new(()),
            cooldown_until: tokio::sync::Mutex::new(Instant::now()),
            partner_cooldown_until: tokio::sync::Mutex::new(Instant::now()),
            held_until: Mutex::new(None),
            quota_held: Mutex::new(std::collections::HashMap::new()),
            search_limit,
            artist_albums_limit,
            source,
            activity,
        }
    }

    pub fn set_token_provider(&self, provider: Option<TokenProvider>) {
        *self.tokens.lock().unwrap_or_else(|p| p.into_inner()) = provider;
    }

    /// A throttled shared app must not occupy the personal app's background slots.
    pub(crate) async fn background_permit(&self) -> Option<tokio::sync::SemaphorePermit<'_>> {
        self.background_limiter.acquire().await.ok()
    }

    /// The Home section's `sp_t` field, from an already verified Web API
    /// grant. This is never sent to the Web API under the playback identity.
    pub(crate) async fn home_context_token(&self) -> Result<String> {
        self.provider()?.access_token().await
    }

    /// A new authorization gets its own provider and request cooldown. An old
    /// request must never pick up a replacement account's credentials.
    pub fn for_authorization(&self, provider: TokenProvider) -> Self {
        let client = Self::new(
            self.http.clone(),
            self.activity.clone(),
            self.search_limit,
            self.artist_albums_limit,
            self.source,
        );
        client.set_token_provider(Some(provider));
        client
    }

    fn provider(&self) -> Result<TokenProvider> {
        self.tokens
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
            .ok_or(ApiError::NotSignedIn)
    }

    fn http_client(&self) -> Result<reqwest::Client> {
        self.http.client().map_err(ApiError::Network)
    }

    /// Pathfinder has a separate cooldown: a shared Web API throttle must not
    /// block it, and a prerelease refresh must not erase its own Retry-After.
    pub(crate) async fn partner_request(
        &self,
        bearer: &str,
        client_token: &str,
        query: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        if *self.partner_cooldown_until.lock().await > Instant::now() {
            return Err(ApiError::RateLimited);
        }
        let endpoint = "https://api-partner.spotify.com/pathfinder/v2/query".to_string();
        #[cfg(test)]
        let endpoint = self
            .base_url
            .as_ref()
            .map(|base| format!("{base}/partner"))
            .unwrap_or(endpoint);
        let response = self
            .http_client()?
            .post(endpoint)
            .bearer_auth(bearer)
            .header("client-token", client_token)
            .json(query)
            .send()
            .await?;
        let status = response.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            let seconds = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(1);
            let wait = Duration::from_secs(seconds).min(MAX_RETRY_AFTER);
            let mut cooldown = self.partner_cooldown_until.lock().await;
            *cooldown = (*cooldown).max(Instant::now() + wait);
            return Err(ApiError::RateLimited);
        }
        if !status.is_success() {
            return Err(ApiError::Status {
                status: status.as_u16(),
                message: "Spotify upcoming-album request failed".into(),
            });
        }
        response.json().await.map_err(ApiError::from)
    }

    /// Whether requests are waiting out a `Retry-After` from Spotify.
    pub async fn cooling_down(&self) -> bool {
        *self.cooldown_until.lock().await > Instant::now()
    }

    async fn wait_for_cooldown(&self) {
        loop {
            let until = *self.cooldown_until.lock().await;
            let Some(wait) = until.checked_duration_since(Instant::now()) else {
                return;
            };
            tokio::time::sleep(wait).await;
        }
    }

    /// When the pause holding this source's requests to `path` back ends, if
    /// one is running.
    pub fn held_until(&self, path: &str) -> Option<Instant> {
        self.held(path).map(|pause| pause.until)
    }

    /// The pause holding this source's requests to `path` back, if one is
    /// running: for that endpoint's quota, or a wait over all of them.
    fn held(&self, path: &str) -> Option<Pause> {
        let endpoint = endpoint_of(path);
        let running = |pause: Option<Pause>| pause.filter(|pause| pause.until > Instant::now());
        let all = running(
            *self
                .held_until
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
        let quota = running(
            self.quota_held
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .get(&endpoint)
                .copied(),
        );
        all.or(quota)
            .or_else(|| self.activity.saved_hold(self.source, &endpoint))
    }

    /// Until when Spotify holds this source's requests to `path` back because
    /// its quota for them is spent; `None` while a rate limit holds them all.
    pub fn quota_hold(&self, path: &str) -> Option<Instant> {
        self.held(path)
            .filter(|pause| pause.quota)
            .map(|pause| pause.until)
    }

    /// A read Spotify refused until `until` went over the playback session.
    pub fn note_moved(&self, until: Instant) {
        self.activity.note_moved(until);
    }

    /// A read was asked of the player's connection.
    pub fn count_player_read(&self, kind: &'static str) {
        self.activity.count_player_read(kind);
    }

    /// Hold requests back for `wait`, the interface told: for the quota, this
    /// source's to `path`'s endpoint; otherwise all of this source's.
    pub(crate) fn hold(&self, wait: Duration, quota: bool, path: &str) {
        let pause = Pause {
            until: Instant::now() + wait,
            quota,
        };
        let longer = |held: Option<Pause>| match held {
            Some(running) if running.until > pause.until => running,
            _ => pause,
        };
        let endpoint = if quota {
            endpoint_of(path)
        } else {
            String::new()
        };
        if quota {
            let mut held = self
                .quota_held
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let kept = longer(held.get(&endpoint).copied());
            held.insert(endpoint.clone(), kept);
        } else {
            let mut held = self
                .held_until
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *held = Some(longer(*held));
        }
        self.activity.note_pause(pause);
        self.activity.save_hold(self.source, pause, &endpoint);
    }

    pub(super) async fn extend_cooldown(&self, wait: Duration) {
        let mut until = self.cooldown_until.lock().await;
        *until = (*until).max(Instant::now() + wait);
    }

    // ---- transport -------------------------------------------------------

    async fn send(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&Value>,
    ) -> Result<String> {
        self.send_body(method, path, query, body, None).await
    }

    async fn send_body(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&Value>,
        jpeg: Option<&str>,
    ) -> Result<String> {
        let url = if path.starts_with("http") {
            path.to_string()
        } else {
            #[cfg(test)]
            let base = self.base_url.as_deref().unwrap_or(BASE_URL);
            #[cfg(not(test))]
            let base = BASE_URL;
            format!("{base}{path}")
        };
        let provider = self.provider()?;
        let started = Instant::now();
        // This is one logical request even when it waits for another request
        // or for a Retry-After cooldown. Keep the interface's activity signal
        // alive for that whole wait, not only while bytes are on the wire.
        let _activity = ActivityGuard::begin(&self.activity);

        let mut attempt = 0;
        let queue_write = method == Method::POST && path == "/me/player/queue";
        loop {
            attempt = u32::saturating_add(attempt, 1);
            let permit = self
                .limiter
                .acquire()
                .await
                .map_err(|_| ApiError::NotSignedIn)?;
            // Held back by an exhausted quota or a long wait: fail at once,
            // sending nothing that would only be refused.
            if let Some(pause) = self.held(path) {
                return Err(if pause.quota {
                    ApiError::QuotaExhausted
                } else {
                    ApiError::RateLimited
                });
            }
            // After the permit: a 429 answered while this request queued has
            // extended the cooldown, and sending now would only earn another.
            self.wait_for_cooldown().await;
            let token = provider.access_token().await?;
            let mut request = self
                .http
                .client()
                .map_err(ApiError::Network)?
                .request(method.clone(), &url)
                .bearer_auth(&token)
                .query(query);
            if let Some(jpeg) = jpeg {
                request = request
                    .header(reqwest::header::CONTENT_TYPE, "image/jpeg")
                    .body(jpeg.to_owned());
            } else if let Some(body) = body {
                request = request.json(body);
            } else if matches!(method, Method::PUT | Method::POST | Method::DELETE) {
                request = request.header(reqwest::header::CONTENT_LENGTH, "0");
            }
            let response = request.send().await?;
            let status = response.status();
            // A refusal is counted with its reason, once that is read.
            if status != StatusCode::TOO_MANY_REQUESTS {
                self.activity.count(self.source, path, !status.is_success());
            }

            if status == StatusCode::UNAUTHORIZED && attempt == 1 {
                drop(permit);
                provider.invalidate(&token).await;
                continue;
            }
            if status == StatusCode::TOO_MANY_REQUESTS {
                let asked = response
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse::<u64>().ok())
                    .map(Duration::from_secs);
                let wait = asked.unwrap_or(Duration::from_secs(1));
                let text = response.text().await.unwrap_or_default();
                let quota = is_quota_exhausted(&text);
                self.activity.note_refusal(self.source, path, quota, asked);
                if quota {
                    // Nothing more is sent until the quota is back: as long
                    // as Spotify says, or an hour, then tried again.
                    let pause = asked
                        .filter(|wait| *wait > Duration::from_secs(1))
                        .unwrap_or(QUOTA_PAUSE);
                    log::warn!(
                        "Spotify quota exhausted source={} endpoint={}; holding its requests for {}s",
                        self.source,
                        endpoint_of(path),
                        pause.as_secs()
                    );
                    self.activity
                        .log_counts_now("the time before the quota ran out");
                    self.hold(pause, true, path);
                    return Err(ApiError::QuotaExhausted);
                }
                // Spotify's wait is waited out in full, by every request
                // together: a long one holds them all back and fails them
                // at once, a short one is slept through and retried.
                if wait > LONG_WAIT && !queue_write {
                    log::warn!(
                        "Spotify rate limit source={} wait={wait:?}; holding requests",
                        self.source
                    );
                    self.activity.note_rate_limit(self.source);
                    self.hold(wait, false, path);
                    return Err(ApiError::RateLimited);
                }
                log::warn!("Spotify rate limit source={} wait={wait:?}", self.source);
                self.activity.note_rate_limit(self.source);
                log::info!(
                    "Spotify cooldown source={} duration_ms={}",
                    self.source,
                    wait.as_millis()
                );
                drop(permit);
                self.extend_cooldown(wait).await;
                if !queue_write && attempt > RATE_LIMIT_RETRIES {
                    return Err(ApiError::RateLimited);
                }
                continue;
            }
            if status.is_server_error() && method == Method::GET && attempt == 1 {
                drop(permit);
                tokio::time::sleep(Duration::from_millis(800)).await;
                continue;
            }
            let text = response.text().await?;
            log::debug!(
                "Spotify request source={} method={} path={} status={} duration_ms={}",
                self.source,
                method,
                logged_path(path),
                status.as_u16(),
                started.elapsed().as_millis()
            );
            if status.is_success() {
                return Ok(text);
            }
            let message = serde_json::from_str::<ApiErrorBody>(&text)
                .ok()
                .map(|body| body.error.message)
                .filter(|message| !message.is_empty())
                .unwrap_or_else(|| {
                    status
                        .canonical_reason()
                        .unwrap_or("request failed")
                        .to_string()
                });
            return Err(ApiError::Status {
                status: status.as_u16(),
                message,
            });
        }
    }

    async fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, String)]) -> Result<T> {
        let text = self.send(Method::GET, path, query, None).await?;
        if text.trim().is_empty() {
            return serde_json::from_value(Value::Null)
                .map_err(|error| ApiError::Decode(error.to_string()));
        }
        serde_json::from_str(&text).map_err(|error| ApiError::Decode(error.to_string()))
    }

    async fn get_optional<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<Option<T>> {
        // Spotify answers 204 with no body when nothing is playing.
        let text = self.send(Method::GET, path, query, None).await?;
        if text.trim().is_empty() || text.trim() == "null" {
            return Ok(None);
        }
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| ApiError::Decode(error.to_string()))
    }

    /// Performs a change. The status decides success; the body is only
    /// consulted where a caller needs something from it, because Spotify's
    /// replies to player commands are not reliably JSON and contain nothing
    /// this client uses. Treating an unparseable body as failure told people
    /// their music had not started while it was already playing.
    async fn write(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&Value>,
    ) -> Result<Option<Value>> {
        let text = self.send(method, path, query, body).await?;
        if text.trim().is_empty() {
            return Ok(None);
        }
        match serde_json::from_str(&text) {
            Ok(value) => Ok(Some(value)),
            Err(error) => {
                log::debug!(
                    "Spotify write source={} returned a non-JSON success body: {error}",
                    self.source
                );
                Ok(None)
            }
        }
    }

    // ---- identity and player ---------------------------------------------

    pub async fn me(&self) -> Result<User> {
        self.get("/me", &[]).await
    }

    pub async fn devices(&self) -> Result<Vec<Device>> {
        let list: DeviceList = self.get("/me/player/devices", &[]).await?;
        Ok(list.devices)
    }

    pub async fn playback_state(&self) -> Result<Option<PlaybackState>> {
        self.get_optional(
            "/me/player",
            &[("additional_types", "track,episode".to_string())],
        )
        .await
    }

    pub async fn queue(&self) -> Result<Queue> {
        self.get("/me/player/queue", &[]).await
    }

    pub async fn recently_played(
        &self,
        limit: u32,
        after: Option<&str>,
        before: Option<&str>,
    ) -> Result<CursorPage<PlayHistory>> {
        let mut query = vec![("limit", limit.to_string())];
        if let Some(after) = after {
            query.push(("after", after.to_string()));
        }
        if let Some(before) = before {
            query.push(("before", before.to_string()));
        }
        self.get("/me/player/recently-played", &query).await
    }

    fn device_query(device_id: Option<&str>) -> Vec<(&'static str, String)> {
        device_id
            .map(|id| vec![("device_id", id.to_string())])
            .unwrap_or_default()
    }

    pub async fn play(&self, device_id: Option<&str>, request: Option<&PlayRequest>) -> Result<()> {
        let body = request.map(PlayRequest::body);
        self.write(
            Method::PUT,
            "/me/player/play",
            &Self::device_query(device_id),
            body.as_ref(),
        )
        .await?;
        Ok(())
    }

    pub async fn pause(&self, device_id: Option<&str>) -> Result<()> {
        self.write(
            Method::PUT,
            "/me/player/pause",
            &Self::device_query(device_id),
            None,
        )
        .await?;
        Ok(())
    }

    pub async fn next(&self, device_id: Option<&str>) -> Result<()> {
        self.write(
            Method::POST,
            "/me/player/next",
            &Self::device_query(device_id),
            None,
        )
        .await?;
        Ok(())
    }

    pub async fn previous(&self, device_id: Option<&str>) -> Result<()> {
        self.write(
            Method::POST,
            "/me/player/previous",
            &Self::device_query(device_id),
            None,
        )
        .await?;
        Ok(())
    }

    pub async fn seek(&self, position_ms: u32, device_id: Option<&str>) -> Result<()> {
        let mut query = Self::device_query(device_id);
        query.push(("position_ms", position_ms.to_string()));
        self.write(Method::PUT, "/me/player/seek", &query, None)
            .await?;
        Ok(())
    }

    pub async fn set_volume(&self, percent: u8, device_id: Option<&str>) -> Result<()> {
        let mut query = Self::device_query(device_id);
        query.push(("volume_percent", percent.min(100).to_string()));
        self.write(Method::PUT, "/me/player/volume", &query, None)
            .await?;
        Ok(())
    }

    pub async fn set_shuffle(&self, state: bool, device_id: Option<&str>) -> Result<()> {
        let mut query = Self::device_query(device_id);
        query.push(("state", state.to_string()));
        self.write(Method::PUT, "/me/player/shuffle", &query, None)
            .await?;
        Ok(())
    }

    /// Turns shuffle on, then starts `request`. Shuffle applies to what is
    /// playing now, and a context that forbids it, as autoplay's does, gets
    /// a 403 "Restriction violated" until something replaces it (#1307,
    /// #1346): then the start goes first, and shuffle follows on the new one.
    pub async fn shuffle_play(&self, device_id: Option<&str>, request: &PlayRequest) -> Result<()> {
        match self.set_shuffle(true, device_id).await {
            Err(ApiError::Status {
                status: 403,
                message,
            }) if message
                .to_ascii_lowercase()
                .contains("restriction violated") =>
            {
                self.play(device_id, Some(request)).await?;
                // Playing is what was asked; an unshuffled start beats none.
                if let Err(error) = self.set_shuffle(true, device_id).await {
                    log::warn!("Shuffle after starting failed: {error}");
                }
                Ok(())
            }
            shuffled => {
                shuffled?;
                self.play(device_id, Some(request)).await
            }
        }
    }

    /// `state` is `off`, `context`, or `track`.
    pub async fn set_repeat(&self, state: &str, device_id: Option<&str>) -> Result<()> {
        let mut query = Self::device_query(device_id);
        query.push(("state", state.to_string()));
        self.write(Method::PUT, "/me/player/repeat", &query, None)
            .await?;
        Ok(())
    }

    pub async fn transfer(&self, device_id: &str, play: bool) -> Result<()> {
        let body = json!({ "device_ids": [device_id], "play": play });
        self.write(Method::PUT, "/me/player", &[], Some(&body))
            .await?;
        Ok(())
    }

    pub async fn add_to_queue(&self, uri: &str, device_id: Option<&str>) -> Result<()> {
        let _write = self.queue_writes.lock().await;
        self.append_to_queue(uri, device_id).await
    }

    async fn append_to_queue(&self, uri: &str, device_id: Option<&str>) -> Result<()> {
        let mut query = Self::device_query(device_id);
        query.push(("uri", uri.to_string()));
        self.write(Method::POST, "/me/player/queue", &query, None)
            .await?;
        Ok(())
    }

    /// Spotify appends one song per request. Await each write to keep an
    /// album's order, including repeated tracks, and stop on the first error.
    pub async fn add_many_to_queue(
        &self,
        uris: &[String],
        device_id: Option<&str>,
    ) -> (usize, Result<()>) {
        let _write = self.queue_writes.lock().await;
        for (added, uri) in uris.iter().enumerate() {
            if let Err(error) = self.append_to_queue(uri, device_id).await {
                return (added, Err(error));
            }
        }
        (uris.len(), Ok(()))
    }

    // ---- playlists ---------------------------------------------------------

    pub async fn my_playlists(&self, offset: u32, limit: u32) -> Result<Page<Playlist>> {
        self.get(
            "/me/playlists",
            &[("limit", limit.to_string()), ("offset", offset.to_string())],
        )
        .await
    }

    pub async fn playlist(&self, id: &str) -> Result<Playlist> {
        self.get(&format!("/playlists/{id}"), &[]).await
    }

    pub async fn playlist_items(
        &self,
        id: &str,
        offset: u32,
        limit: u32,
    ) -> Result<Page<PlaylistItem>> {
        self.get::<PositionedPage<PlaylistItem>>(
            &format!("/playlists/{id}/items"),
            &[
                ("limit", limit.to_string()),
                ("offset", offset.to_string()),
                ("additional_types", "track,episode".to_string()),
            ],
        )
        .await
        .map(Into::into)
    }

    /// Requested songs already present in a playlist.
    ///
    /// Spotify has no membership endpoint for playlists, so walk its pages
    /// until every requested URI has been found or the playlist ends.
    pub async fn playlist_duplicates(&self, id: &str, uris: &[String]) -> Result<Vec<String>> {
        let wanted: HashSet<&str> = uris.iter().map(String::as_str).collect();
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let mut found = HashSet::new();
        let mut offset = 0;
        loop {
            let page = self.playlist_items(id, offset, 50).await?;
            for uri in page
                .items
                .iter()
                .filter_map(PlaylistItem::playable)
                .map(PlayableItem::uri)
            {
                if wanted.contains(uri) {
                    found.insert(uri.to_string());
                }
            }
            if found.len() == wanted.len() {
                break;
            }
            let Some(next) = page.next_offset() else {
                break;
            };
            offset = next;
        }
        Ok(uris
            .iter()
            .filter(|uri| found.contains(uri.as_str()))
            .cloned()
            .collect())
    }

    pub async fn create_playlist(
        &self,
        name: &str,
        public: bool,
        description: &str,
    ) -> Result<Playlist> {
        let body = json!({ "name": name, "public": public, "description": description });
        let value = self
            .write(Method::POST, "/me/playlists", &[], Some(&body))
            .await?
            .unwrap_or(Value::Null);
        serde_json::from_value(value).map_err(|error| ApiError::Decode(error.to_string()))
    }

    pub async fn upload_playlist_cover(&self, id: &str, encoded: &str) -> Result<()> {
        if encoded.is_empty() || encoded.len() > crate::playlist_cover::MAX_PAYLOAD {
            return Err(ApiError::Status {
                status: 413,
                message: "Choose a smaller image.".into(),
            });
        }
        self.send_body(
            Method::PUT,
            &format!("/playlists/{id}/images"),
            &[],
            None,
            Some(encoded),
        )
        .await?;
        Ok(())
    }

    pub async fn update_playlist(
        &self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
        public: Option<bool>,
    ) -> Result<()> {
        let mut body = serde_json::Map::new();
        if let Some(name) = name {
            body.insert("name".into(), json!(name));
        }
        if let Some(description) = description {
            body.insert("description".into(), json!(description));
        }
        if let Some(public) = public {
            body.insert("public".into(), json!(public));
        }
        self.write(
            Method::PUT,
            &format!("/playlists/{id}"),
            &[],
            Some(&Value::Object(body)),
        )
        .await?;
        Ok(())
    }

    pub async fn add_playlist_items(
        &self,
        id: &str,
        uris: &[String],
        position: Option<u32>,
    ) -> Result<Option<String>> {
        let mut body = json!({ "uris": uris });
        if let Some(position) = position {
            body["position"] = json!(position);
        }
        let value = self
            .write(
                Method::POST,
                &format!("/playlists/{id}/items"),
                &[],
                Some(&body),
            )
            .await?;
        Ok(Self::snapshot(value))
    }

    pub async fn remove_playlist_items(
        &self,
        id: &str,
        uris: &[String],
        snapshot_id: Option<&str>,
    ) -> Result<Option<String>> {
        let entries: Vec<Value> = uris.iter().map(|uri| json!({ "uri": uri })).collect();
        let mut body = json!({ "items": entries });
        if let Some(snapshot) = snapshot_id {
            body["snapshot_id"] = json!(snapshot);
        }
        let value = self
            .write(
                Method::DELETE,
                &format!("/playlists/{id}/items"),
                &[],
                Some(&body),
            )
            .await?;
        Ok(Self::snapshot(value))
    }

    /// Adds songs in parts Spotify takes, one after another so they keep
    /// their order, and says how far it got: a refused part stops the rest.
    pub async fn add_playlist_items_in_parts(
        &self,
        id: &str,
        uris: &[String],
        position: Option<u32>,
    ) -> PartedWrite {
        let mut parted = PartedWrite::default();
        for part in uris.chunks(PLAYLIST_WRITE_LIMIT) {
            let at = position.map(|position| position + parted.done as u32);
            match self.add_playlist_items(id, part, at).await {
                Ok(snapshot) => parted.went_through(part.len(), snapshot),
                Err(error) => {
                    parted.error = Some(error);
                    break;
                }
            }
        }
        parted
    }

    /// Removes songs in parts Spotify takes, each part from the playlist as
    /// the part before left it, and says how far it got.
    pub async fn remove_playlist_items_in_parts(
        &self,
        id: &str,
        uris: &[String],
        snapshot_id: Option<&str>,
    ) -> PartedWrite {
        let mut parted = PartedWrite::default();
        for part in uris.chunks(PLAYLIST_WRITE_LIMIT) {
            let snapshot = parted.snapshot.as_deref().or(snapshot_id);
            match self.remove_playlist_items(id, part, snapshot).await {
                Ok(snapshot) => parted.went_through(part.len(), snapshot),
                Err(error) => {
                    parted.error = Some(error);
                    break;
                }
            }
        }
        parted
    }

    pub async fn reorder_playlist(
        &self,
        id: &str,
        range_start: u32,
        insert_before: u32,
        snapshot_id: Option<&str>,
    ) -> Result<Option<String>> {
        let mut body = json!({
            "range_start": range_start,
            "insert_before": insert_before,
            "range_length": 1,
        });
        if let Some(snapshot) = snapshot_id {
            body["snapshot_id"] = json!(snapshot);
        }
        let value = self
            .write(
                Method::PUT,
                &format!("/playlists/{id}/items"),
                &[],
                Some(&body),
            )
            .await?;
        Ok(Self::snapshot(value))
    }

    fn snapshot(value: Option<Value>) -> Option<String> {
        value
            .and_then(|value| serde_json::from_value::<SnapshotId>(value).ok())
            .and_then(|snapshot| snapshot.snapshot_id)
    }

    pub async fn follow_playlist(&self, id: &str) -> Result<()> {
        self.write(
            Method::PUT,
            "/me/library",
            &[("uris", format!("spotify:playlist:{id}"))],
            None,
        )
        .await?;
        Ok(())
    }

    pub async fn unfollow_playlist(&self, id: &str) -> Result<()> {
        self.write(
            Method::DELETE,
            "/me/library",
            &[("uris", format!("spotify:playlist:{id}"))],
            None,
        )
        .await?;
        Ok(())
    }

    // ---- library -----------------------------------------------------------

    pub async fn saved_tracks(&self, offset: u32, limit: u32) -> Result<Page<SavedTrack>> {
        self.get(
            "/me/tracks",
            &[("limit", limit.to_string()), ("offset", offset.to_string())],
        )
        .await
    }

    pub async fn saved_albums(&self, offset: u32, limit: u32) -> Result<Page<SavedAlbum>> {
        self.get(
            "/me/albums",
            &[("limit", limit.to_string()), ("offset", offset.to_string())],
        )
        .await
    }

    pub async fn followed_artists(
        &self,
        after: Option<&str>,
        limit: u32,
    ) -> Result<CursorPage<Artist>> {
        let mut query = vec![("type", "artist".to_string()), ("limit", limit.to_string())];
        if let Some(after) = after {
            query.push(("after", after.to_string()));
        }
        let followed: FollowedArtists = self.get("/me/following", &query).await?;
        Ok(followed.artists)
    }

    pub async fn saved_shows(&self, offset: u32, limit: u32) -> Result<Page<SavedShow>> {
        self.get(
            "/me/shows",
            &[("limit", limit.to_string()), ("offset", offset.to_string())],
        )
        .await
    }

    pub async fn saved_episodes(&self, offset: u32, limit: u32) -> Result<Page<SavedEpisode>> {
        self.get(
            "/me/episodes",
            &[("limit", limit.to_string()), ("offset", offset.to_string())],
        )
        .await
    }

    pub async fn top_tracks(
        &self,
        time_range: &str,
        limit: u32,
        offset: u32,
    ) -> Result<Page<Track>> {
        self.get(
            "/me/top/tracks",
            &[
                ("limit", limit.to_string()),
                ("offset", offset.to_string()),
                ("time_range", time_range.to_string()),
            ],
        )
        .await
    }

    pub async fn top_artists(&self, time_range: &str, limit: u32) -> Result<Page<Artist>> {
        self.get(
            "/me/top/artists",
            &[
                ("limit", limit.to_string()),
                ("time_range", time_range.to_string()),
            ],
        )
        .await
    }

    async fn library_write(&self, method: Method, uris: &[String]) -> Result<()> {
        self.write(method, "/me/library", &[("uris", uris.join(","))], None)
            .await?;
        Ok(())
    }

    /// Saves tracks, albums, artists, shows, episodes, or playlists.
    pub async fn save(&self, uris: &[String]) -> Result<()> {
        self.library_write(Method::PUT, uris).await
    }

    pub async fn unsave(&self, uris: &[String]) -> Result<()> {
        self.library_write(Method::DELETE, uris).await
    }

    /// Whether each URI is in the library, in the same order as `uris`.
    pub async fn contains(&self, uris: &[String]) -> Result<Vec<bool>> {
        self.get("/me/library/contains", &[("uris", uris.join(","))])
            .await
    }

    // ---- catalog -----------------------------------------------------------

    pub async fn search(&self, query: &str, types: &[&str]) -> Result<SearchResults> {
        self.get(
            "/search",
            &[
                ("q", query.to_string()),
                ("type", types.join(",")),
                ("limit", self.search_limit.to_string()),
            ],
        )
        .await
    }

    pub async fn artist(&self, id: &str) -> Result<Artist> {
        self.get(&format!("/artists/{id}"), &[]).await
    }

    pub async fn artist_top_tracks(&self, id: &str) -> Result<Vec<Track>> {
        self.get::<TopTracks>(&format!("/artists/{id}/top-tracks"), &[])
            .await
            .map(|top| top.tracks)
    }

    pub async fn artist_albums(
        &self,
        id: &str,
        include_groups: &str,
        offset: u32,
        limit: u32,
    ) -> Result<Page<Album>> {
        let limit = limit.min(self.artist_albums_limit);
        self.get(
            &format!("/artists/{id}/albums"),
            &[
                ("include_groups", include_groups.to_string()),
                ("limit", limit.to_string()),
                ("offset", offset.to_string()),
            ],
        )
        .await
    }

    pub async fn related_artists(&self, id: &str) -> Result<Vec<Artist>> {
        let related: RelatedArtists = self
            .get(&format!("/artists/{id}/related-artists"), &[])
            .await?;
        Ok(related.artists)
    }

    pub async fn album(&self, id: &str) -> Result<Album> {
        self.get(&format!("/albums/{id}"), &[]).await
    }

    pub async fn album_tracks(&self, id: &str, offset: u32, limit: u32) -> Result<Page<Track>> {
        self.get::<PositionedPage<Track>>(
            &format!("/albums/{id}/tracks"),
            &[("limit", limit.to_string()), ("offset", offset.to_string())],
        )
        .await
        .map(Into::into)
    }

    pub async fn show(&self, id: &str) -> Result<Show> {
        self.get(&format!("/shows/{id}"), &[]).await
    }

    pub async fn show_episodes(&self, id: &str, offset: u32, limit: u32) -> Result<Page<Episode>> {
        self.get(
            &format!("/shows/{id}/episodes"),
            &[("limit", limit.to_string()), ("offset", offset.to_string())],
        )
        .await
    }

    pub async fn track(&self, id: &str) -> Result<Track> {
        self.get(&format!("/tracks/{id}"), &[]).await
    }

    pub async fn episode(&self, id: &str) -> Result<Episode> {
        self.get(&format!("/episodes/{id}"), &[]).await
    }

    pub async fn recommendations(
        &self,
        seed_tracks: &[String],
        seed_artists: &[String],
        limit: u32,
    ) -> Result<Vec<Track>> {
        let mut query = vec![("limit", limit.to_string())];
        if !seed_tracks.is_empty() {
            query.push(("seed_tracks", seed_tracks.join(",")));
        }
        if !seed_artists.is_empty() {
            query.push(("seed_artists", seed_artists.join(",")));
        }
        let recommendations: Recommendations = self.get("/recommendations", &query).await?;
        Ok(recommendations.tracks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An unrelated Pathfinder request can finish while another reply is slow.
    #[tokio::test]
    async fn partner_slow_request_does_not_hold_other_callers() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (arrived, observed) = tokio::sync::oneshot::channel();
        let (release, held) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            let (mut first, _) = listener.accept().await.unwrap();
            let mut bytes = [0u8; 4096];
            assert!(first.read(&mut bytes).await.unwrap() > 0);
            arrived.send(()).unwrap();
            let delayed = tokio::spawn(async move {
                held.await.unwrap();
                first.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}").await.unwrap();
            });
            let (mut second, _) = listener.accept().await.unwrap();
            assert!(second.read(&mut bytes).await.unwrap() > 0);
            second.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}").await.unwrap();
            delayed.await.unwrap();
        });
        let mut client = ApiClient::new(
            reqwest::Client::new(),
            Arc::new(NetActivity::default()),
            20,
            50,
            ApiSource::Personal,
        );
        client.base_url = Some(format!("http://{address}"));
        let client = Arc::new(client);
        let first_client = Arc::clone(&client);
        let first = tokio::spawn(async move {
            first_client
                .partner_request("dummy", "dummy", &serde_json::json!({}))
                .await
        });
        observed.await.unwrap();
        let second = tokio::time::timeout(
            Duration::from_secs(1),
            client.partner_request("dummy", "dummy", &serde_json::json!({})),
        )
        .await;
        release.send(()).unwrap();
        assert!(first.await.unwrap().is_ok());
        if second.is_err() {
            server.abort();
        } else {
            server.await.unwrap();
        }
        assert!(
            second.is_ok(),
            "a slow network reply must not block another caller"
        );
        assert_eq!(second.unwrap().unwrap()["ok"], true);
    }

    /// Only the shared app's "too many requests" counts towards suggesting a
    /// personal app; the personal app's own limit says nothing about it.
    #[tokio::test]
    async fn only_the_shared_apps_rate_limits_are_counted() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for source in [ApiSource::Shared, ApiSource::Personal] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                for reply in [
                    "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 0\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
                ] {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut bytes = [0u8; 4096];
                    assert!(socket.read(&mut bytes).await.unwrap() > 0);
                    socket.write_all(reply.as_bytes()).await.unwrap();
                }
            });
            let http = reqwest::Client::builder().no_proxy().build().unwrap();
            let activity = Arc::new(NetActivity::default());
            let mut client = ApiClient::new(http.clone(), activity.clone(), 20, 50, source);
            client.base_url = Some(format!("http://{address}"));
            client.set_token_provider(Some(TokenProvider::Web(WebTokens::new(
                http,
                crate::auth::StoredToken {
                    access_token: "test-only".into(),
                    expires_at: u64::MAX,
                    ..Default::default()
                },
                crate::credentials::Store::in_memory(crate::paths::AppDirs {
                    config: std::env::temp_dir().join("unused-rate-limit-token/config"),
                    state: std::env::temp_dir().join("unused-rate-limit-token/state"),
                    cache: std::env::temp_dir().join("unused-rate-limit-token/cache"),
                })
                .lease(crate::credentials::Slot::Shared),
                source,
                Arc::new(|_| {}),
            ))));
            assert_eq!(activity.shared_rate_limits(), 0);
            client.me().await.unwrap();
            server.await.unwrap();
            assert_eq!(
                activity.shared_rate_limits(),
                u64::from(source == ApiSource::Shared),
                "{source}"
            );
        }
    }

    /// A client for `source` against a local server that answers each
    /// connection with the next of `replies`, and how many it was sent.
    async fn scripted(
        replies: Vec<&'static str>,
    ) -> (
        ApiClient,
        Arc<NetActivity>,
        Arc<std::sync::atomic::AtomicUsize>,
    ) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = asked.clone();
        tokio::spawn(async move {
            for reply in replies {
                let Ok((mut socket, _)) = listener.accept().await else {
                    return;
                };
                let mut bytes = [0u8; 4096];
                let _ = socket.read(&mut bytes).await;
                counter.fetch_add(1, Ordering::SeqCst);
                let _ = socket.write_all(reply.as_bytes()).await;
            }
        });
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let activity = Arc::new(NetActivity::default());
        let mut client =
            ApiClient::new(http.clone(), activity.clone(), 20, 50, ApiSource::Personal);
        client.base_url = Some(format!("http://{address}"));
        client.set_token_provider(Some(TokenProvider::Web(WebTokens::new(
            http,
            crate::auth::StoredToken {
                access_token: "test-only".into(),
                expires_at: u64::MAX,
                ..Default::default()
            },
            crate::credentials::Store::in_memory(crate::paths::AppDirs {
                config: std::env::temp_dir().join("unused-quota-token/config"),
                state: std::env::temp_dir().join("unused-quota-token/state"),
                cache: std::env::temp_dir().join("unused-quota-token/cache"),
            })
            .lease(crate::credentials::Slot::Personal),
            ApiSource::Personal,
            Arc::new(|_| {}),
        ))));
        (client, activity, asked)
    }

    /// An exhausted quota holds every request back: none is sent until it
    /// ends, each fails at once, and the interface is told until when.
    #[tokio::test]
    async fn an_exhausted_quota_holds_requests_back() {
        let quota = "HTTP/1.1 429 Too Many Requests\r\nContent-Type: application/json\r\nContent-Length: 50\r\nConnection: close\r\n\r\n{\"error\":{\"status\":429,\"reason\":\"QUOTA_EXCEEDED\"}}";
        let (client, activity, asked) = scripted(vec![quota, quota]).await;
        assert!(matches!(client.me().await, Err(ApiError::QuotaExhausted)));
        assert!(matches!(client.me().await, Err(ApiError::QuotaExhausted)));
        assert_eq!(asked.load(Ordering::SeqCst), 1, "the second was never sent");
        {
            let counts = activity.counts.lock().unwrap();
            assert_eq!(counts.sent[&("personal".into(), "/me".into())], (1, 1));
            assert_eq!(counts.refusals.len(), 1, "what was never sent is no refusal");
            assert!(counts.refusals[0].quota);
            assert_eq!(counts.refusals[0].retry_after, None, "as Spotify said");
        }
        let pause = activity.paused().expect("the interface knows");
        assert!(pause.quota);
        let left = pause.until.saturating_duration_since(Instant::now());
        assert!(
            left > Duration::from_secs(50 * 60),
            "about an hour: {left:?}"
        );
    }

    /// A long `Retry-After` is honoured whole: the requests fail at once
    /// until it ends instead of asking again, and the interface is told.
    #[tokio::test]
    async fn a_long_retry_after_holds_requests_back() {
        let wait = "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 600\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let (client, activity, asked) = scripted(vec![wait, wait]).await;
        assert!(matches!(client.me().await, Err(ApiError::RateLimited)));
        assert!(matches!(client.me().await, Err(ApiError::RateLimited)));
        assert_eq!(
            asked.load(Ordering::SeqCst),
            1,
            "nothing sent while waiting"
        );
        {
            let counts = activity.counts.lock().unwrap();
            assert_eq!(counts.refusals.len(), 1);
            assert!(!counts.refusals[0].quota);
            assert_eq!(
                counts.refusals[0].retry_after,
                Some(Duration::from_secs(600))
            );
        }
        let pause = activity.paused().expect("the interface knows");
        assert!(!pause.quota);
        let left = pause.until.saturating_duration_since(Instant::now());
        assert!(left > Duration::from_secs(500) && left <= Duration::from_secs(600));
    }

    /// A hold outlives a restart: a new start reads it back and holds the
    /// same source's requests at once, and the interface is told; another
    /// source is not held, and an ended hold is forgotten.
    #[test]
    fn a_hold_is_kept_across_a_restart() {
        let dir = std::env::temp_dir().join(format!("sirensong-hold-{}", std::process::id()));
        let file = dir.join("quota-hold.json");
        let _ = std::fs::remove_file(&file);
        let start = || {
            let activity = Arc::new(NetActivity::remembering_holds(file.clone()));
            let client = |source| {
                ApiClient::new(reqwest::Client::new(), activity.clone(), 20, 50, source)
            };
            (activity.clone(), client(ApiSource::Personal), client(ApiSource::Shared))
        };
        let (_, personal, _) = start();
        let items = "/playlists/37i9dQZF1DX0XUsuxWHRQd/items";
        assert!(personal.held(items).is_none());
        personal.hold(Duration::from_secs(3600), true, items);
        assert!(personal.held("/me/player").is_none(), "only what was refused");
        let (activity, personal, shared) = start();
        let held = personal.held(items).expect("held after the restart");
        for other in ["/me", "/me/player", "/playlists/37i9dQZF1DX0XUsuxWHRQd"] {
            assert!(personal.held(other).is_none(), "{other} was not refused");
        }
        assert!(held.quota);
        assert!(held.until > Instant::now() + Duration::from_secs(3500));
        assert!(shared.held(items).is_none(), "another source asks as usual");
        assert!(activity.paused().is_some_and(|pause| pause.quota), "banner");
        std::fs::write(
            &file,
            json!([{ "source": "personal", "until": unix_now() - 5, "quota": true }]).to_string(),
        )
        .unwrap();
        let (_, personal, _) = start();
        assert!(personal.held(items).is_none(), "an ended hold is forgotten");
        // One saved before holds named an endpoint is for what was refused.
        std::fs::write(
            &file,
            json!([{ "source": "personal", "until": unix_now() + 900, "quota": true }]).to_string(),
        )
        .unwrap();
        let (_, personal, _) = start();
        assert!(personal.held(items).is_some(), "still obeyed");
        assert!(personal.held("/me/player").is_none());
        // A rate limit's wait covers every endpoint, whole, as Spotify counts it.
        personal.hold(Duration::from_secs(7200), false, items);
        let held = personal.held("/me/player").expect("a rate limit is for all");
        assert!(held.until > Instant::now() + Duration::from_secs(7100));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The request counter shows a plain count until Spotify refuses a
    /// request, then takes what was sent by then as its 100%; a file with a
    /// refusal on record gives it one from the start.
    #[test]
    fn the_request_meter_learns_its_limit_from_a_refusal() {
        let activity = NetActivity::default();
        assert_eq!(activity.request_meter(), (0, None));
        activity.count_for_test(5, false);
        assert_eq!(activity.request_meter(), (5, None), "no refusal yet");
        activity.count_for_test(3, true);
        assert_eq!(activity.request_meter(), (8, Some(8)));
        activity.keep_counts_now();
        assert_eq!(activity.request_meter(), (0, Some(8)), "a new quarter hour");

        let dir = std::env::temp_dir().join(format!("sirensong-meter-{}", std::process::id()));
        let file = dir.join("request-counts.jsonl");
        let _ = std::fs::remove_dir_all(&dir);
        let first = NetActivity::default().keeping_counts(file.clone());
        first.count_for_test(30, true);
        first.keep_counts_now();
        let next = NetActivity::default().keeping_counts(file);
        assert_eq!(
            next.request_meter(),
            (0, Some(30)),
            "read back after a restart"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The counts name endpoints, never what they were for.
    #[test]
    fn counted_endpoints_keep_no_ids() {
        assert_eq!(endpoint_of("/me/player"), "/me/player");
        assert_eq!(
            endpoint_of(
                "https://api.spotify.com/v1/playlists/37i9dQZF1DX0XUsuxWHRQd/items?offset=100"
            ),
            "/playlists/:id/items"
        );
        assert_eq!(
            endpoint_of("/users/someone/playlists"),
            "/users/:id/playlists"
        );
        assert_eq!(
            endpoint_of("/artists/abc/top-tracks"),
            "/artists/:id/top-tracks"
        );
    }

    /// An extreme server header cannot turn a short recovery into a day-long wait.
    #[tokio::test]
    async fn partner_extreme_retry_after_is_bounded() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = [0u8; 4096];
            assert!(socket.read(&mut bytes).await.unwrap() > 0);
            socket.write_all(b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 86400\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
        });
        let mut client = ApiClient::new(
            reqwest::Client::new(),
            Arc::new(NetActivity::default()),
            20,
            50,
            ApiSource::Personal,
        );
        client.base_url = Some(format!("http://{address}"));
        assert!(matches!(
            client
                .partner_request("dummy", "dummy", &serde_json::json!({}))
                .await,
            Err(ApiError::RateLimited)
        ));
        server.await.unwrap();
        let remaining = client
            .partner_cooldown_until
            .lock()
            .await
            .saturating_duration_since(Instant::now());
        assert!(
            remaining <= Duration::from_secs(30),
            "a header cannot exceed the 30-second recovery bound"
        );
        assert!(
            !remaining.is_zero(),
            "a bounded cooldown must still respect rate limiting"
        );
    }

    /// A reply from an older in-flight request cannot erase a longer wait.
    #[tokio::test]
    async fn partner_older_reply_keeps_a_later_cooldown() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (arrived, observed) = tokio::sync::oneshot::channel();
        let (release, held) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            let (mut first, _) = listener.accept().await.unwrap();
            let mut bytes = [0u8; 4096];
            assert!(first.read(&mut bytes).await.unwrap() > 0);
            arrived.send(()).unwrap();
            let delayed = tokio::spawn(async move {
                held.await.unwrap();
                first.write_all(b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
            });
            let (mut second, _) = listener.accept().await.unwrap();
            assert!(second.read(&mut bytes).await.unwrap() > 0);
            second.write_all(b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 3\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
            delayed.await.unwrap();
        });
        let mut client = ApiClient::new(
            reqwest::Client::new(),
            Arc::new(NetActivity::default()),
            20,
            50,
            ApiSource::Personal,
        );
        client.base_url = Some(format!("http://{address}"));
        let client = Arc::new(client);
        let first_client = Arc::clone(&client);
        let first = tokio::spawn(async move {
            first_client
                .partner_request("dummy", "dummy", &serde_json::json!({}))
                .await
        });
        observed.await.unwrap();
        let newer = tokio::time::timeout(
            Duration::from_secs(1),
            client.partner_request("dummy", "dummy", &serde_json::json!({})),
        )
        .await;
        release.send(()).unwrap();
        assert!(matches!(first.await.unwrap(), Err(ApiError::RateLimited)));
        if newer.is_err() {
            server.abort();
        } else {
            server.await.unwrap();
        }
        assert!(matches!(newer.unwrap(), Err(ApiError::RateLimited)));
        tokio::time::sleep(Duration::from_millis(1100)).await;
        assert!(
            matches!(
                client
                    .partner_request("dummy", "dummy", &serde_json::json!({}))
                    .await,
                Err(ApiError::RateLimited)
            ),
            "older reply must not shorten the newer three-second wait"
        );
    }

    #[tokio::test]
    async fn partner_retry_after_survives_refresh_and_is_separate_from_shared_cooldown() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = [0u8; 4096];
            let received = socket.read(&mut bytes).await.unwrap();
            assert!(received > 0);
            socket.write_all(b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
            assert!(
                tokio::time::timeout(Duration::from_millis(150), listener.accept())
                    .await
                    .is_err(),
                "refresh must not send a request during the cooldown"
            );
            let (mut socket, _) = listener.accept().await.unwrap();
            let received = socket.read(&mut bytes).await.unwrap();
            assert!(received > 0);
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}").await.unwrap();
        });
        let mut client = ApiClient::new(
            reqwest::Client::new(),
            Arc::new(NetActivity::default()),
            20,
            50,
            ApiSource::Personal,
        );
        client.base_url = Some(format!("http://{address}"));
        client.extend_cooldown(Duration::from_secs(60)).await;
        let query = serde_json::json!({});
        assert!(matches!(
            client.partner_request("dummy", "dummy", &query).await,
            Err(ApiError::RateLimited)
        ));
        assert!(matches!(
            client.partner_request("dummy", "dummy", &query).await,
            Err(ApiError::RateLimited)
        ));
        tokio::time::sleep(Duration::from_millis(1100)).await;
        assert_eq!(
            client
                .partner_request("dummy", "dummy", &query)
                .await
                .unwrap()["ok"],
            true
        );
        server.await.unwrap();
    }

    /// Exhausting Shared background slots leaves Personal and foreground capacity usable.
    #[tokio::test]
    async fn shared_background_work_cannot_starve_personal_or_foreground_work() {
        let shared = ApiClient::new(
            reqwest::Client::new(),
            Arc::new(NetActivity::default()),
            20,
            50,
            ApiSource::Shared,
        );
        let personal = ApiClient::new(
            reqwest::Client::new(),
            Arc::new(NetActivity::default()),
            10,
            10,
            ApiSource::Personal,
        );
        let mut held = Vec::new();
        for _ in 0..MAX_BACKGROUND_IN_FLIGHT {
            held.push(shared.background_permit().await.unwrap());
        }
        assert!(shared.background_limiter.try_acquire().is_err());
        assert!(personal.background_limiter.try_acquire().is_ok());
        assert!(
            shared.limiter.try_acquire().is_ok(),
            "foreground transport retains capacity"
        );
        drop(held.pop());
        assert!(
            shared.background_limiter.try_acquire().is_ok(),
            "cancelled work releases its slot"
        );
    }

    #[tokio::test]
    async fn revoked_provider_cannot_return_or_persist_its_token() {
        let root =
            std::env::temp_dir().join(format!("spotifast-revoked-provider-{}", std::process::id()));
        let store = crate::credentials::Store::in_memory(crate::paths::AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        });
        let slot = crate::credentials::Slot::Shared;
        let tokens = WebTokens::new(
            reqwest::Client::new(),
            crate::auth::StoredToken {
                client_id: "dummy-shared-client".into(),
                access_token: "dummy-access".into(),
                refresh_token: "dummy-refresh".into(),
                expires_at: u64::MAX,
                scope: String::new(),
            },
            store.lease(slot),
            ApiSource::Shared,
            std::sync::Arc::new(|_| {}),
        );
        // Verification can use a token in memory without persisting it yet.
        assert_eq!(tokens.access_token(None).await.unwrap(), "dummy-access");
        assert!(store.lease(slot).load().await.unwrap().grant.is_none());
        tokens.remember().await.unwrap();
        assert!(store.lease(slot).load().await.unwrap().grant.is_some());
        store.revoke_spotify().unwrap();
        store.lease(slot).delete().await.unwrap();
        assert!(matches!(
            tokens.access_token(None).await,
            Err(ApiError::SignInExpired { .. })
        ));
        assert_eq!(
            tokens.remember().await,
            Err(crate::credentials::Error::Stale)
        );
        assert!(store.lease(slot).load().await.unwrap().grant.is_none());
        let _ = std::fs::remove_dir_all(root);
    }

    /// A context that forbids shuffle refuses turning it on as a violated
    /// restriction (#1346), so Shuffle Play starts first and shuffles after.
    /// Any other refusal still stops it before it starts.
    #[tokio::test]
    async fn shuffle_play_starts_first_when_the_playing_context_forbids_shuffle() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        const OK: &str = "204 No Content";
        const VIOLATED: &str = "Player command failed: Restriction violated";
        const PREMIUM: &str = "Player command failed: Premium required";
        let cases: [(&'static [&'static str], &[&str], bool); 4] = [
            (&[OK, OK], &["shuffle", "play"], true),
            (&[VIOLATED, OK, OK], &["shuffle", "play", "shuffle"], true),
            // Shuffle refused again after the start: an unshuffled start beats none.
            (
                &[VIOLATED, OK, VIOLATED],
                &["shuffle", "play", "shuffle"],
                true,
            ),
            (&[PREMIUM], &["shuffle"], false),
        ];
        for (replies, expected, started) in cases {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let mut paths = Vec::new();
                for reply in replies {
                    let (mut socket, _) =
                        tokio::time::timeout(Duration::from_secs(5), listener.accept())
                            .await
                            .unwrap()
                            .unwrap();
                    let mut head = Vec::new();
                    while !head.ends_with(b"\r\n\r\n") {
                        head.push(socket.read_u8().await.unwrap());
                    }
                    let head = String::from_utf8(head).unwrap();
                    let length = head
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|length| length.trim().parse().ok())
                        })
                        .unwrap_or(0);
                    socket.read_exact(&mut vec![0; length]).await.unwrap();
                    let path = head.split(' ').nth(1).unwrap().split('?').next().unwrap();
                    paths.push(path.trim_start_matches("/me/player/").to_string());
                    let response = if *reply == OK {
                        format!("HTTP/1.1 {OK}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    } else {
                        let body = format!(r#"{{"error":{{"status":403,"message":"{reply}"}}}}"#);
                        format!(
                            "HTTP/1.1 403 Forbidden\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                    };
                    socket.write_all(response.as_bytes()).await.unwrap();
                }
                paths
            });
            let client = client_with_token(Some(format!("http://{address}")), "test-only");
            let result = client
                .shuffle_play(
                    Some("soloist"),
                    &PlayRequest::context("spotify:playlist:p1"),
                )
                .await;
            assert_eq!(result.is_ok(), started, "{replies:?}: {result:?}");
            assert_eq!(server.await.unwrap(), expected, "{replies:?}");
        }
    }

    /// A stand-in for Spotify's playlist items endpoint: it refuses more
    /// than 100 songs in one request, as Spotify does, and the part named
    /// by `refuse` whatever its size. Answers each part with a snapshot
    /// named by its number and returns, per part, the songs, the position
    /// and the snapshot the request carried.
    async fn playlist_stand_in(
        listener: tokio::net::TcpListener,
        parts: usize,
        refuse: Option<usize>,
    ) -> Vec<(Vec<String>, Option<u64>, Option<String>)> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut seen = Vec::new();
        for part in 0..parts {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = Vec::new();
            let mut chunk = [0u8; 8192];
            let body = loop {
                let read = socket.read(&mut chunk).await.unwrap();
                assert!(read > 0, "the request ended early");
                bytes.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&bytes).into_owned();
                if let Some(end) = text.find("\r\n\r\n") {
                    let length = text[..end]
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if bytes.len() >= end + 4 + length {
                        break serde_json::from_slice::<Value>(&bytes[end + 4..end + 4 + length])
                            .unwrap();
                    }
                }
            };
            let uris: Vec<String> = match (body.get("uris"), body.get("items")) {
                (Some(uris), _) => serde_json::from_value(uris.clone()).unwrap(),
                (None, Some(items)) => items
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|item| item["uri"].as_str().unwrap().to_string())
                    .collect(),
                _ => panic!("no songs in {body}"),
            };
            let refused = uris.len() > PLAYLIST_WRITE_LIMIT || refuse == Some(part);
            seen.push((
                uris,
                body.get("position").and_then(Value::as_u64),
                body.get("snapshot_id")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            ));
            let response = if refused {
                let body = r#"{"error":{"status":400,"message":"Too many ids requested"}}"#;
                format!(
                    "HTTP/1.1 400 Bad Request\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
            } else {
                let body = format!(r#"{{"snapshot_id":"after-{part}"}}"#);
                format!(
                    "HTTP/1.1 201 Created\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
            };
            socket.write_all(response.as_bytes()).await.unwrap();
            if refused {
                break;
            }
        }
        seen
    }

    fn songs(count: usize) -> Vec<String> {
        (0..count).map(|i| format!("spotify:track:s{i}")).collect()
    }

    /// 250 songs go in three parts Spotify takes, in order, each after
    /// the one before (round 165).
    #[tokio::test]
    async fn a_long_add_goes_in_parts_of_a_hundred() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = client_with_token(
            Some(format!("http://{}", listener.local_addr().unwrap())),
            "test-only",
        );
        let server = tokio::spawn(playlist_stand_in(listener, 3, None));
        let all = songs(250);
        let parted = client
            .add_playlist_items_in_parts("pl", &all, Some(10))
            .await;
        assert!(parted.error.is_none(), "{:?}", parted.error);
        assert_eq!(parted.done, 250);
        assert_eq!(parted.snapshot.as_deref(), Some("after-2"));
        let seen = server.await.unwrap();
        let sizes: Vec<_> = seen.iter().map(|(uris, ..)| uris.len()).collect();
        assert_eq!(sizes, [100, 100, 50]);
        let positions: Vec<_> = seen.iter().map(|(_, at, _)| *at).collect();
        assert_eq!(positions, [Some(10), Some(110), Some(210)]);
        let sent: Vec<String> = seen.into_iter().flat_map(|(uris, ..)| uris).collect();
        assert_eq!(sent, all, "every song once, in order");
    }

    /// A refused part stops the rest and says how far the add got.
    #[tokio::test]
    async fn a_refused_part_says_how_far_the_add_got() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = client_with_token(
            Some(format!("http://{}", listener.local_addr().unwrap())),
            "test-only",
        );
        let server = tokio::spawn(playlist_stand_in(listener, 3, Some(1)));
        let parted = client
            .add_playlist_items_in_parts("pl", &songs(250), None)
            .await;
        assert_eq!(parted.done, 100);
        assert_eq!(parted.snapshot.as_deref(), Some("after-0"));
        assert!(matches!(parted.error, Some(ApiError::Status { status: 400, .. })));
        assert_eq!(server.await.unwrap().len(), 2, "nothing after the refusal");
    }

    /// Removals go in parts too, each from the playlist as the part before
    /// left it.
    #[tokio::test]
    async fn a_long_removal_goes_in_parts_from_each_snapshot() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = client_with_token(
            Some(format!("http://{}", listener.local_addr().unwrap())),
            "test-only",
        );
        let server = tokio::spawn(playlist_stand_in(listener, 2, None));
        let parted = client
            .remove_playlist_items_in_parts("pl", &songs(150), Some("before"))
            .await;
        assert!(parted.error.is_none(), "{:?}", parted.error);
        assert_eq!(parted.done, 150);
        let snapshots: Vec<_> = server
            .await
            .unwrap()
            .into_iter()
            .map(|(uris, _, snapshot)| (uris.len(), snapshot))
            .collect();
        assert_eq!(
            snapshots,
            [(100, Some("before".into())), (50, Some("after-0".into()))]
        );
    }

    fn client_with_token(base_url: Option<String>, access_token: &str) -> ApiClient {
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let mut client = ApiClient::new(
            http.clone(),
            Arc::new(NetActivity::default()),
            20,
            50,
            ApiSource::Shared,
        );
        client.base_url = base_url;
        client.set_token_provider(Some(TokenProvider::Web(WebTokens::new(
            http,
            crate::auth::StoredToken {
                access_token: access_token.into(),
                expires_at: u64::MAX,
                ..Default::default()
            },
            crate::credentials::Store::in_memory(crate::paths::AppDirs {
                config: std::env::temp_dir().join("unused-client-token/config"),
                state: std::env::temp_dir().join("unused-client-token/state"),
                cache: std::env::temp_dir().join("unused-client-token/cache"),
            })
            .lease(crate::credentials::Slot::Shared),
            ApiSource::Shared,
            Arc::new(|_| {}),
        ))));
        client
    }

    #[tokio::test]
    async fn a_request_queued_for_a_permit_waits_out_a_cooldown_set_meanwhile() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = Arc::new(client_with_token(
            Some(format!("http://{}", listener.local_addr().unwrap())),
            "test-only",
        ));
        let permits = client
            .limiter
            .acquire_many(MAX_IN_FLIGHT as u32)
            .await
            .unwrap();
        let queued = tokio::spawn({
            let client = Arc::clone(&client);
            async move { client.send(Method::GET, "/ping", &[], None).await }
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        client.extend_cooldown(Duration::from_millis(400)).await;
        let cooldown_started = Instant::now();
        drop(permits);
        let (mut socket, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
            .await
            .unwrap()
            .unwrap();
        assert!(cooldown_started.elapsed() >= Duration::from_millis(350));
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            request.push(socket.read_u8().await.unwrap());
        }
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
            .await
            .unwrap();
        assert_eq!(queued.await.unwrap().unwrap(), "{}");
    }

    #[tokio::test]
    async fn a_rejection_of_a_token_already_replaced_reuses_the_new_one() {
        let client = client_with_token(None, "dummy-access");
        let TokenProvider::Web(tokens) = client.provider().unwrap();
        // A refresh would fail here: the grant is a placeholder.
        assert_eq!(
            tokens.access_token(Some("dummy-stale")).await.unwrap(),
            "dummy-access"
        );
    }

    #[tokio::test]
    async fn queue_batch_preserves_order_and_duplicates_and_stops_on_failure() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for (fail, rate_limit) in [(false, false), (true, false), (false, true)] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let first_request = Arc::new(tokio::sync::Notify::new());
            let notify = Arc::clone(&first_request);
            let server = tokio::spawn(async move {
                let mut paths = Vec::new();
                let mut cooldown_started: Option<Instant> = None;
                for index in 0..if fail {
                    2
                } else if rate_limit {
                    8
                } else {
                    4
                } {
                    let (mut socket, _) =
                        tokio::time::timeout(Duration::from_secs(5), listener.accept())
                            .await
                            .unwrap()
                            .unwrap();
                    if index == 2 && rate_limit {
                        assert!(cooldown_started.unwrap().elapsed() >= Duration::from_secs(1));
                    }
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        request.push(socket.read_u8().await.unwrap());
                        assert!(request.len() < 8192);
                    }
                    paths.push(
                        String::from_utf8(request)
                            .unwrap()
                            .lines()
                            .next()
                            .unwrap()
                            .to_string(),
                    );
                    if index == 0 {
                        notify.notify_one();
                    }
                    assert!(
                        tokio::time::timeout(Duration::from_millis(10), listener.accept())
                            .await
                            .is_err(),
                        "the next append must wait for this response"
                    );
                    let limited = rate_limit && (1..=4).contains(&index);
                    let status = if limited {
                        "429 Too Many Requests"
                    } else if fail && index == 1 {
                        "403 Forbidden"
                    } else {
                        "204 No Content"
                    };
                    let retry_after = if limited && index == 1 { 1 } else { 0 };
                    cooldown_started = Some(Instant::now());
                    socket.write_all(format!("HTTP/1.1 {status}\r\nRetry-After: {retry_after}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
                }
                paths
            });
            let http = reqwest::Client::builder().no_proxy().build().unwrap();
            let mut client = ApiClient::new(
                http.clone(),
                Arc::new(NetActivity::default()),
                20,
                50,
                ApiSource::Shared,
            );
            client.base_url = Some(format!("http://{address}"));
            client.set_token_provider(Some(TokenProvider::Web(WebTokens::new(
                http,
                crate::auth::StoredToken {
                    access_token: "test-only".into(),
                    expires_at: u64::MAX,
                    ..Default::default()
                },
                crate::credentials::Store::in_memory(crate::paths::AppDirs {
                    config: std::env::temp_dir().join("unused-queue-token/config"),
                    state: std::env::temp_dir().join("unused-queue-token/state"),
                    cache: std::env::temp_dir().join("unused-queue-token/cache"),
                })
                .lease(crate::credentials::Slot::Shared),
                ApiSource::Shared,
                Arc::new(|_| {}),
            ))));
            let mut uris = vec![
                "spotify:track:a".into(),
                "spotify:track:b".into(),
                "spotify:track:a".into(),
            ];
            let (added, result) = if fail {
                client.add_many_to_queue(&uris, Some("phone")).await
            } else {
                let (album, later_song) =
                    tokio::join!(client.add_many_to_queue(&uris, Some("phone")), async {
                        first_request.notified().await;
                        client
                            .add_to_queue("spotify:track:later", Some("phone"))
                            .await
                    });
                later_song.unwrap();
                uris.push("spotify:track:later".into());
                album
            };
            assert_eq!(result.is_err(), fail);
            assert_eq!(added, if fail { 1 } else { 3 });
            if fail {
                assert_eq!(result.unwrap_err().status(), Some(403));
            }
            let paths = server.await.unwrap();
            if rate_limit {
                // Only the rejected song is retried, even beyond the normal
                // request retry budget. The later single still follows the album.
                uris.splice(1..1, std::iter::repeat_n("spotify:track:b".into(), 4));
            }
            assert_eq!(paths.len(), if fail { 2 } else { uris.len() });
            for (path, expected) in paths.iter().zip(uris) {
                assert!(path.starts_with("POST /me/player/queue?"));
                let url = reqwest::Url::parse(&format!(
                    "http://test{}",
                    path.split_whitespace().nth(1).unwrap()
                ))
                .unwrap();
                let query: std::collections::HashMap<_, _> = url.query_pairs().collect();
                assert_eq!(query["uri"], expected);
                assert_eq!(query["device_id"], "phone");
            }
        }
    }

    #[tokio::test]
    async fn cover_upload_sends_raw_base64_jpeg_and_reports_spotify_errors() {
        use std::io::{Read, Write};
        for status in [202, 403, 413] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut received = Vec::new();
                let mut buffer = [0; 1024];
                loop {
                    let count = socket.read(&mut buffer).unwrap();
                    assert!(count > 0);
                    received.extend_from_slice(&buffer[..count]);
                    if let Some(end) = received.windows(4).position(|part| part == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&received[..end]).to_lowercase();
                        let length: usize = headers
                            .lines()
                            .find_map(|line| line.strip_prefix("content-length: "))
                            .unwrap()
                            .parse()
                            .unwrap();
                        if received.len() >= end + 4 + length {
                            break;
                        }
                    }
                }
                write!(
                    socket,
                    "HTTP/1.1 {status} Test\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
                received
            });
            let http = reqwest::Client::new();
            let mut client = ApiClient::new(
                http.clone(),
                Arc::new(NetActivity::default()),
                20,
                50,
                ApiSource::Shared,
            );
            client.base_url = Some(format!("http://{address}"));
            client.set_token_provider(Some(TokenProvider::Web(WebTokens::new(
                http,
                crate::auth::StoredToken {
                    access_token: "test-only".into(),
                    expires_at: u64::MAX,
                    ..Default::default()
                },
                crate::credentials::Store::in_memory(crate::paths::AppDirs {
                    config: std::env::temp_dir().join("unused-cover-token/config"),
                    state: std::env::temp_dir().join("unused-cover-token/state"),
                    cache: std::env::temp_dir().join("unused-cover-token/cache"),
                })
                .lease(crate::credentials::Slot::Shared),
                ApiSource::Shared,
                Arc::new(|_| {}),
            ))));
            let result = client
                .upload_playlist_cover("test-playlist", "/9j/test")
                .await;
            if status == 202 {
                assert!(result.is_ok());
            } else {
                assert_eq!(result.unwrap_err().status(), Some(status));
            }
            let received = String::from_utf8(server.join().unwrap()).unwrap();
            assert!(received.starts_with("PUT /playlists/test-playlist/images HTTP/1.1"));
            assert!(received.to_lowercase().contains("content-type: image/jpeg"));
            assert_eq!(received.split("\r\n\r\n").nth(1), Some("/9j/test"));
        }
    }

    #[tokio::test]
    async fn oversized_cover_is_rejected_before_authentication_or_network() {
        let client = ApiClient::new(
            reqwest::Client::new(),
            Arc::new(NetActivity::default()),
            20,
            50,
            ApiSource::Shared,
        );
        let result = client
            .upload_playlist_cover("test", &"x".repeat(crate::playlist_cover::MAX_PAYLOAD + 1))
            .await;
        assert_eq!(result.unwrap_err().status(), Some(413));
    }

    #[test]
    fn play_request_body_shapes() {
        let context = PlayRequest::context("spotify:album:x").starting_at_uri("spotify:track:y");
        assert_eq!(
            context.body(),
            json!({ "context_uri": "spotify:album:x", "offset": { "uri": "spotify:track:y" } })
        );
        let tracks = PlayRequest::tracks(vec!["spotify:track:a".into()]).starting_at_index(0);
        assert_eq!(
            tracks.body(),
            json!({ "uris": ["spotify:track:a"], "offset": { "position": 0 } })
        );
        // A lone track or episode as a context is sent as the only uri.
        let mut song = PlayRequest::context("spotify:track:t").starting_at_uri("spotify:track:t");
        song.position_ms = 5_000;
        assert_eq!(
            song.body(),
            json!({ "uris": ["spotify:track:t"], "position_ms": 5_000 })
        );
        assert_eq!(
            PlayRequest::context("spotify:episode:e").body(),
            json!({ "uris": ["spotify:episode:e"] })
        );
        // A resume whose song moved past the one-song context plays that song.
        let mut resumed =
            PlayRequest::context("spotify:track:a").starting_at_uri("spotify:track:b");
        resumed.position_ms = 42_000;
        assert_eq!(
            resumed.body(),
            json!({ "uris": ["spotify:track:b"], "position_ms": 42_000 })
        );
    }

    #[test]
    fn quota_exhaustion_is_distinct_from_an_ordinary_rate_limit() {
        assert!(is_quota_exhausted(
            r#"{"error":{"status":429,"reason":"QUOTA_EXCEEDED"}}"#
        ));
        assert!(!is_quota_exhausted(
            r#"{"error":{"status":429,"message":"Too many requests"}}"#
        ));
    }

    #[test]
    fn logged_path_drops_the_host_and_query() {
        assert_eq!(logged_path("/me/playlists"), "/me/playlists");
        assert_eq!(
            logged_path("https://api.spotify.com/v1/me/playlists?offset=50&limit=50"),
            "/me/playlists"
        );
        assert_eq!(logged_path("/search?q=secret&type=track"), "/search");
    }

    /// A background check of a grant is not activity the interface shows;
    /// any other request is, and stops being once it ends.
    #[tokio::test]
    async fn unseen_requests_are_not_activity() {
        let activity = NetActivity::default();
        let seen = ActivityGuard::begin(&activity);
        assert!(seen.is_some());
        assert!(activity.busy(Duration::ZERO));
        drop(seen);
        assert!(!activity.busy(Duration::ZERO));
        let hidden = unseen(async { ActivityGuard::begin(&activity).is_none() }).await;
        assert!(hidden);
        assert!(!activity.busy(Duration::ZERO));
    }

    #[tokio::test]
    async fn cooldown_state_is_owned_by_one_session() {
        let activity = Arc::new(NetActivity::default());
        let shared = ApiClient::new(
            reqwest::Client::new(),
            activity.clone(),
            20,
            50,
            ApiSource::Shared,
        );
        let personal = ApiClient::new(
            reqwest::Client::new(),
            activity,
            10,
            10,
            ApiSource::Personal,
        );
        shared.extend_cooldown(Duration::from_secs(10)).await;
        assert!(*shared.cooldown_until.lock().await > Instant::now());
        assert!(*personal.cooldown_until.lock().await <= Instant::now());
    }
}
