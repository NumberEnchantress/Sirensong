//! Lyrics for the playing track, from Spotify, a local file or LRCLIB.
//!
//! [LRCLIB](https://lrclib.net) provides plain and LRC-synced lyrics without an
//! account or key. Spotifast tries Spotify's transcription first when the
//! playback session is signed in, then LRCLIB.
//!
//! Matching starts with an exact lookup, then ranks search results. Track
//! length is the strongest signal for distinguishing versions with the same
//! title.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

const API: &str = "https://lrclib.net/api";
/// Lyrics do not change; a cached answer is good for this long.
const CACHE_LIFETIME: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// A cached "Spotify has none" is good for this long: it may be wrong, and
/// costs a look at LRCLIB every time.
const NONE_LIFETIME: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// A candidate this far from the playing track's length is another
/// recording, however well the names match.
const MAX_DRIFT_SECS: f64 = 30.0;
/// LRCLIB answers about one request a second and says how long to wait.
/// A search right after a missed exact lookup often lands in that second.
const RATE_LIMIT_RETRIES: u32 = 3;
const SERVICE_RETRIES: u32 = 1;
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(20);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// Any longer and the song may have moved on; the error shows instead,
/// and a click on it asks again.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(5);

/// Track metadata used for lyrics lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub artist: String,
    pub title: String,
    pub album: String,
    pub duration_ms: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// When the line starts; `None` in lyrics that carry no timing.
    pub at_ms: Option<u32>,
    pub text: String,
    /// When each word is sung, where the lyrics say: enhanced LRC's
    /// `<mm:ss.xx>` stamps. Empty for lyrics timed only by the line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<WordAt>,
}

/// A moment inside a line: from `at_ms`, the singing has reached the
/// character `char` of its text (the line's length for its end).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordAt {
    pub at_ms: u32,
    pub char: usize,
}

/// The longest a syllable of an estimated line lasts: past it, the rest of
/// the gap to the next line is the band playing on, not the word held.
const SYLLABLE_MOST_MS: u32 = 650;
/// The longest a word lasts in a line whose syllables aren't counted
/// (see [`syllables`]), spread over its letters as before round 156.
const WORD_MOST_MS: u32 = 650;
/// How many lines either side a line's pace is learned from.
const PACE_LINES: usize = 16;
/// Which of those lines' rates is the song's pace, from the quickest (0)
/// to the slowest (1): near the quickest, since a line that runs into the
/// next is sung right up to it, and one before a pause is not.
const PACE_SHARE: f32 = 0.05;
/// How long the last word of a line timed by its words is held, when the
/// lyrics don't say, at most.
const LAST_WORD_MS: u32 = 500;

/// Where a song's lyrics came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Words kept in a local file's own tags or beside it.
    File,
    Spotify,
    Lrclib,
    /// None were found, or where they came from isn't known.
    #[default]
    Nowhere,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    /// The lines have times, so the panel can follow the song: every line,
    /// except in an edit, where a line left without one is shown and never
    /// lit ([`Lyrics::active_line`]).
    pub synced: bool,
    /// The database knows there are no words.
    pub instrumental: bool,
}

impl Lyrics {
    /// How far the singing has reached into line `index` at `position_ms`,
    /// in characters of its text, between 0 and its length: from its words'
    /// times when the lyrics give them, or else from the line's time and the
    /// song's pace ([`Lyrics::pace_near`]), each word taking its syllables'
    /// share. A line sung faster than the pace (the next line comes sooner)
    /// shares the time to the next line instead. A line in a script the
    /// pace wasn't measured on (see [`syllables`]) is spread over its words
    /// by their letters, a word lasting at most [`WORD_MOST_MS`]. `None` for
    /// lyrics without timing and lines without words.
    pub fn sung_chars(&self, index: usize, position_ms: u32) -> Option<f32> {
        if !self.synced {
            return None;
        }
        let line = self.lines.get(index)?;
        let at = line.at_ms?;
        let length = line.text.chars().count();
        if length == 0 {
            return None;
        }
        let next = self.lines[index + 1..]
            .iter()
            .find_map(|line| line.at_ms.filter(|next| *next > at));
        let mut stamps: Vec<(u32, f32)> = Vec::new();
        if line.words.is_empty() {
            let chars: Vec<char> = line.text.chars().collect();
            let spans = word_starts(&line.text);
            let counted: Option<Vec<u32>> = spans
                .iter()
                .map(|(start, end)| syllables(&chars[*start..*end].iter().collect::<String>()))
                .collect();
            if let Some(counts) = counted {
                let total = counts.iter().sum::<u32>().max(1) as f32;
                let mut pace = self.pace_near(index);
                if let Some(next) = next {
                    pace = pace.min((next - at) as f32 / total);
                }
                let mut sung = 0.0;
                for ((start, _), count) in spans.iter().zip(&counts) {
                    stamps.push((at + (pace * sung) as u32, *start as f32));
                    sung += *count as f32;
                }
                stamps.push((at + ((pace * total) as u32).max(1), length as f32));
            } else {
                let weight = |start: usize, end: usize| (end - start + 1) as f32;
                let total: f32 = spans.iter().map(|(start, end)| weight(*start, *end)).sum();
                let most = WORD_MOST_MS.saturating_mul(spans.len() as u32);
                let budget = next.map_or(most, |next| (next - at).min(most)).max(1) as f32;
                let mut sung = 0.0;
                for (start, end) in &spans {
                    stamps.push((at + (budget * sung / total) as u32, *start as f32));
                    sung += weight(*start, *end);
                }
                stamps.push((at + budget as u32, length as f32));
            }
        } else {
            if line.words[0].char > 0 || line.words[0].at_ms > at {
                stamps.push((at, 0.0));
            }
            stamps.extend(
                line.words
                    .iter()
                    .map(|word| (word.at_ms, word.char.min(length) as f32)),
            );
            let (last_at, last_char) = *stamps.last()?;
            if last_char < length as f32 {
                let held = last_at.saturating_add(LAST_WORD_MS);
                stamps.push((
                    next.map_or(held, |next| next.min(held)).max(last_at + 1),
                    length as f32,
                ));
            }
        }
        let first = stamps.first()?;
        if position_ms <= first.0 {
            return Some(first.1);
        }
        for pair in stamps.windows(2) {
            let ((from, start), (to, end)) = (pair[0], pair[1]);
            if position_ms < to {
                let share = (position_ms - from) as f32 / (to - from).max(1) as f32;
                return Some(start + (end - start) * share.clamp(0.0, 1.0));
            }
        }
        Some(length as f32)
    }

    /// The song's pace near line `index`, in milliseconds a syllable: among
    /// the [`PACE_LINES`] timed lines either side whose syllables are
    /// counted ([`syllables`]), each line's time to the
    /// next over its syllables, near the quickest ([`PACE_SHARE`]), and
    /// [`SYLLABLE_MOST_MS`] at most. Measured on 79 songs with hand-marked
    /// word starts (round 156), it put 70% of words within 0.3 s of the
    /// truth, against 61% for spreading each line over its letters with a
    /// word lasting 650 ms at most, mostly by ending a line before a pause
    /// at the song's pace rather than in the pause.
    fn pace_near(&self, index: usize) -> f32 {
        let from = index.saturating_sub(PACE_LINES);
        let to = index.saturating_add(PACE_LINES + 1).min(self.lines.len());
        let mut rates: Vec<f32> = (from..to)
            .filter_map(|i| {
                let line = &self.lines[i];
                let at = line.at_ms?;
                let next = self.lines[i + 1..]
                    .iter()
                    .find_map(|line| line.at_ms.filter(|next| *next > at))?;
                let count: u32 = line.text.split_whitespace().map(syllables).sum::<Option<u32>>()?;
                (count > 0).then_some((next - at) as f32 / count as f32)
            })
            .collect();
        let most = SYLLABLE_MOST_MS as f32;
        if rates.is_empty() {
            return most;
        }
        rates.sort_by(f32::total_cmp);
        let place = PACE_SHARE * (rates.len() - 1) as f32;
        let low = place.floor() as usize;
        let high = (low + 1).min(rates.len() - 1);
        let pace = rates[low] + (rates[high] - rates[low]) * (place - low as f32);
        pace.min(most)
    }

    /// The line being sung at `position_ms`, or `None` before the first one
    /// starts and for lyrics without timing. A line without a time in timed
    /// lyrics (one an edit left untimed) is never the one sung: the timed
    /// line before it stays lit until the next timed one starts.
    pub fn active_line(&self, position_ms: u32) -> Option<usize> {
        if !self.synced {
            return None;
        }
        // The times run in order (fetched lyrics are sorted, an edit's good
        // times are checked to), so the last started is the one sung.
        self.lines
            .iter()
            .rposition(|line| line.at_ms.is_some_and(|at| at <= position_ms))
    }
}

/// Parses Spotify's `color-lyrics` response.
pub fn from_spotify(json: &serde_json::Value) -> Option<Lyrics> {
    let lyrics = json.get("lyrics")?;
    let synced = lyrics.get("syncType").and_then(|value| value.as_str()) == Some("LINE_SYNCED");
    let lines: Vec<Line> = lyrics
        .get("lines")?
        .as_array()?
        .iter()
        .filter_map(|line| {
            let text = line.get("words")?.as_str()?.trim();
            if text.is_empty() || text == "\u{266a}" {
                return None;
            }
            let at_ms = line
                .get("startTimeMs")
                .and_then(|value| {
                    value
                        .as_str()
                        .and_then(|text| text.parse().ok())
                        .or_else(|| value.as_u64().and_then(|n| u32::try_from(n).ok()))
                })
                .filter(|_| synced);
            Some(Line {
                at_ms,
                text: text.to_string(),
                words: Vec::new(),
            })
        })
        .collect();
    if lines.is_empty() {
        return None;
    }
    let synced = synced && lines.iter().all(|line| line.at_ms.is_some());
    Some(Lyrics {
        lines,
        synced,
        instrumental: false,
    })
}

/// The cached answer at `path`, while it is fresh.
pub fn cached(path: &Path) -> Option<Option<Lyrics>> {
    let answer = read_cache(&path.to_path_buf())?;
    if answer.is_none() && older_than(path, NONE_LIFETIME) {
        return None;
    }
    Some(answer)
}

/// Whether the file at `path` was written over `age` ago.
fn older_than(path: &Path, age: Duration) -> bool {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_none_or(|elapsed| elapsed > age)
}

/// Remember an answer at `path`, `None` included.
pub fn store(path: &Path, found: &Option<Lyrics>) {
    write_cache(path, found);
}

/// A previously found transcription still helps during an outage. An old
/// negative answer must never turn a failed request into "no lyrics".
pub fn previously_found(path: &Path) -> Option<Lyrics> {
    read_cache_contents(path).flatten()
}

/// Where LRCLIB's answer for `query` is kept in `cache_dir`.
pub fn cache_path(cache_dir: &Path, query: &Query) -> PathBuf {
    cache_dir.join(format!("{}.json", cache_key(query)))
}

/// The answer kept at `path`, however old, `None` included (round 186:
/// what is known of a song's lyrics, never a reason to ask again).
pub fn kept(path: &Path) -> Option<Option<Lyrics>> {
    read_cache_contents(path)
}

/// Fetches lyrics for `query`, using the disk cache when available.
pub async fn fetch(
    http: &reqwest::Client,
    cache_dir: &Path,
    query: &Query,
) -> Result<Option<Lyrics>> {
    fetch_from(http, API, cache_dir, query).await
}

async fn fetch_from(
    http: &reqwest::Client,
    api: &str,
    cache_dir: &Path,
    query: &Query,
) -> Result<Option<Lyrics>> {
    let cache_path = cache_path(cache_dir, query);
    if let Some(cached) = read_cache(&cache_path) {
        return Ok(cached);
    }
    let result = tokio::time::timeout(LOOKUP_TIMEOUT, lookup(http, api, query))
        .await
        .context("lyrics service did not respond in time")
        .and_then(|result| result);
    let found = match result {
        Ok(found) => found,
        Err(error) => return previously_found(&cache_path).map(Some).ok_or(error),
    };
    write_cache(&cache_path, &found);
    Ok(found)
}

async fn lookup(http: &reqwest::Client, api: &str, query: &Query) -> Result<Option<Lyrics>> {
    let title = clean_title(&query.title);
    let artist = clean_artist(&query.artist);
    if title.is_empty() || artist.is_empty() {
        return Ok(None);
    }
    let duration = (query.duration_ms / 1000).to_string();
    let mut exact = vec![
        ("artist_name", artist.as_str()),
        ("track_name", title.as_str()),
    ];
    if !query.album.trim().is_empty() {
        exact.push(("album_name", query.album.trim()));
    }
    if query.duration_ms > 0 {
        exact.push(("duration", duration.as_str()));
    }
    let exact_error = match get_from::<Record>(http, api, "/get", &exact).await {
        Ok(Some(record)) => {
            if let Some(lyrics) = record.lyrics() {
                return Ok(Some(lyrics));
            }
            None
        }
        Ok(None) => None,
        Err(error) => {
            // LRCLIB's exact lookup and search can fail independently. A
            // transient exact failure is not proof that search has no lyrics.
            let Some(wait) = search_after(&error) else {
                return Err(error);
            };
            tokio::time::sleep(wait).await;
            Some(error)
        }
    };
    // The setting can be turned off while the exact lookup is out.
    if api == API && !crate::egress::lrclib_allowed() {
        return Ok(None);
    }
    let candidates = get_from::<Vec<Record>>(
        http,
        api,
        "/search",
        &[
            ("artist_name", artist.as_str()),
            ("track_name", title.as_str()),
        ],
    )
    .await?
    .unwrap_or_default();
    let found = pick(candidates, query).and_then(|record| record.lyrics());
    match (found, exact_error) {
        (None, Some(error)) => Err(error),
        (found, _) => Ok(found),
    }
}

#[derive(Debug)]
struct RequestFailure {
    status: reqwest::StatusCode,
    wait: Duration,
}

impl std::fmt::Display for RequestFailure {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "LRCLIB answered {}", self.status)
    }
}

impl std::error::Error for RequestFailure {}

fn service_busy(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 502..=504)
}

fn search_after(error: &anyhow::Error) -> Option<Duration> {
    if let Some(failure) = error.downcast_ref::<RequestFailure>() {
        return (service_busy(failure.status) && failure.wait <= MAX_RETRY_AFTER)
            .then_some(failure.wait);
    }
    error
        .downcast_ref::<reqwest::Error>()
        .filter(|error| error.is_connect() || error.is_timeout())
        .map(|_| Duration::from_secs(1))
}

fn retry_after(headers: &reqwest::header::HeaderMap) -> Duration {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .map_or(Duration::from_secs(1), |value| {
            value
                .to_str()
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .map_or(Duration::MAX, Duration::from_secs)
        })
}

/// One LRCLIB request. A 404 is "nobody has transcribed this" and a 400 is
/// "that is not a question I can answer"; neither is a fault worth showing.
/// Retry short overloads, but stop when the requested wait exceeds our
/// budget. Never shorten Retry-After, including an unparsed HTTP date.
async fn get_from<T: DeserializeOwned>(
    http: &reqwest::Client,
    api: &str,
    path: &str,
    params: &[(&str, &str)],
) -> Result<Option<T>> {
    let mut attempt = 0;
    let response = loop {
        let response = http
            .get(format!("{api}{path}"))
            .query(params)
            .header("Accept", "application/json")
            .timeout(REQUEST_TIMEOUT)
            .send()
            .await
            .map_err(reqwest::Error::without_url)
            .context("cannot reach LRCLIB")?;
        let retries = if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            RATE_LIMIT_RETRIES
        } else if service_busy(response.status()) {
            SERVICE_RETRIES
        } else {
            0
        };
        let wait = retry_after(response.headers());
        if attempt >= retries || wait > MAX_RETRY_AFTER {
            break response;
        }
        attempt += 1;
        tokio::time::sleep(wait).await;
    };
    let status = response.status();
    if status == reqwest::StatusCode::NOT_FOUND || status == reqwest::StatusCode::BAD_REQUEST {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(RequestFailure {
            status,
            wait: retry_after(response.headers()),
        }
        .into());
    }
    Ok(Some(
        response
            .json()
            .await
            .context("unexpected answer from LRCLIB")?,
    ))
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Record {
    track_name: String,
    artist_name: String,
    duration: Option<f64>,
    instrumental: bool,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

impl Record {
    fn synced(&self) -> Option<&str> {
        self.synced_lyrics
            .as_deref()
            .filter(|text| !text.trim().is_empty())
    }

    fn plain(&self) -> Option<&str> {
        self.plain_lyrics
            .as_deref()
            .filter(|text| !text.trim().is_empty())
    }

    fn lyrics(&self) -> Option<Lyrics> {
        if self.instrumental {
            return Some(Lyrics {
                instrumental: true,
                ..Lyrics::default()
            });
        }
        if let Some(synced) = self.synced() {
            let lines = parse_lrc(synced);
            if !lines.is_empty() {
                return Some(Lyrics {
                    lines,
                    synced: true,
                    instrumental: false,
                });
            }
        }
        let plain = self.plain()?;
        Some(Lyrics {
            lines: plain
                .lines()
                .map(|line| Line {
                    at_ms: None,
                    text: line.trim_end().to_string(),
                    words: Vec::new(),
                })
                .collect(),
            synced: false,
            instrumental: false,
        })
    }
}

/// How well a search result fits what is playing; `None` rules it out.
fn score(record: &Record, query: &Query) -> Option<i64> {
    if !loose_match(&record.track_name, &clean_title(&query.title)) {
        return None;
    }
    let mut score = 0;
    if loose_match(&record.artist_name, &clean_artist(&query.artist)) {
        score += 1000;
    }
    if query.duration_ms > 0
        && let Some(duration) = record.duration.filter(|duration| *duration > 0.0)
    {
        let drift = (duration - f64::from(query.duration_ms) / 1000.0).abs();
        if drift > MAX_DRIFT_SECS {
            return None;
        }
        score += ((MAX_DRIFT_SECS - drift) * 10.0) as i64;
    }
    // Timing is the point, so a synced upload wins a tie.
    if record.synced().is_some() {
        score += 200;
    } else if record.plain().is_some() {
        score += 50;
    }
    Some(score)
}

fn pick(records: Vec<Record>, query: &Query) -> Option<Record> {
    let mut best: Option<(i64, Record)> = None;
    for record in records {
        let Some(score) = score(&record, query) else {
            continue;
        };
        if best.as_ref().is_none_or(|(held, _)| score > *held) {
            best = Some((score, record));
        }
    }
    best.map(|(_, record)| record)
}

// ---- names ----------------------------------------------------------------

/// Words a title carries in brackets that a lyrics database does not.
const BRACKET_NOISE: &[&str] = &[
    "remaster",
    "remastered",
    "remix",
    "live",
    "acoustic",
    "version",
    "edit",
    "mix",
    "mono",
    "stereo",
    "deluxe",
    "bonus",
    "expanded",
    "explicit",
    "anniversary",
    "feat",
    "featuring",
    "with",
];

/// What a " - " suffix says when it is not part of the title.
const SUFFIX_NOISE: &[&str] = &[
    "remaster",
    "remastered",
    "radio edit",
    "single version",
    "album version",
    "live",
    "mono",
    "stereo",
    "rerecorded",
    "re-recorded",
];

/// Invisible characters that carry no meaning: a zero-width space, the word
/// joiner and the invisible operators, and a byte order mark. Not the
/// zero-width joiner or non-joiner, which hold emoji sequences and Indic
/// and Persian words together.
fn is_disposable(c: char) -> bool {
    matches!(c, '\u{200b}' | '\u{2060}'..='\u{2064}' | '\u{feff}')
}

/// Whether `text` contains `phrase` as whole words, case-insensitively.
fn has_phrase(text: &str, phrase: &str) -> bool {
    let words: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|word| !word.is_empty())
        .map(|word| word.trim_matches('-').to_string())
        .collect();
    let wanted: Vec<&str> = phrase.split(' ').collect();
    words
        .windows(wanted.len())
        .any(|window| window.iter().zip(&wanted).all(|(a, b)| a == b))
}

/// Strips what a player adds to a title and a database leaves out:
/// "(Remastered 2011)", " - Live at Wembley", "feat. Someone".
pub fn clean_title(title: &str) -> String {
    let original: String = title.chars().filter(|c| !is_disposable(*c)).collect();
    let mut cleaned = String::with_capacity(original.len());
    let mut rest = original.as_str();
    while let Some(open) = rest.find(['(', '[']) {
        let closer = if rest[open..].starts_with('(') {
            ')'
        } else {
            ']'
        };
        let Some(close) = rest[open..].find(closer) else {
            break;
        };
        let inner = &rest[open + 1..open + close];
        let noisy = BRACKET_NOISE.iter().any(|word| has_phrase(inner, word));
        if noisy {
            cleaned.push_str(rest[..open].trim_end());
        } else {
            cleaned.push_str(&rest[..open + close + 1]);
        }
        rest = &rest[open + close + 1..];
    }
    cleaned.push_str(rest);
    let mut cleaned = cleaned.trim().to_string();
    // " - Remastered 2009" and friends, from the first dash whose tail is
    // noise; a dash inside a real title stays.
    let mut cut = None;
    for (index, _) in cleaned.match_indices(" - ") {
        let tail = &cleaned[index + 3..];
        if SUFFIX_NOISE.iter().any(|phrase| has_phrase(tail, phrase))
            || tail
                .split_whitespace()
                .next()
                .is_some_and(|word| word.len() == 4 && word.chars().all(|c| c.is_ascii_digit()))
                && has_phrase(tail, "version")
        {
            cut = Some(index);
            break;
        }
    }
    if let Some(index) = cut {
        cleaned.truncate(index);
    }
    let cleaned = strip_featuring(cleaned.trim());
    if cleaned.is_empty() {
        original.trim().to_string()
    } else {
        cleaned
    }
}

/// Everything from a standalone "feat", "ft", or "featuring" on.
fn strip_featuring(text: &str) -> String {
    // The marker is looked for in a lower-cased copy and the cut is made in
    // `text`, and lower casing does not preserve length: Turkish 'İ' becomes
    // two characters and one byte longer, capital sharp s one byte shorter.
    // An offset measured in the copy therefore means somewhere else in the
    // title -- letters kept that should have gone, or, when it lands inside a
    // character, a panic. `starts` carries every offset in the copy back to
    // the same place in `text`, so no offset is ever used in the string it
    // was not measured in.
    let mut lower = String::with_capacity(text.len());
    let mut starts: Vec<usize> = Vec::with_capacity(text.len() + 1);
    for (at, character) in text.char_indices() {
        for lowered in character.to_lowercase() {
            for _ in 0..lowered.len_utf8() {
                starts.push(at);
            }
            lower.push(lowered);
        }
    }
    starts.push(text.len());
    let mut cut = None;
    for marker in ["featuring", "feat", "ft"] {
        let mut from = 0;
        while let Some(found) = lower[from..].find(marker) {
            let start = from + found;
            let end = start + marker.len();
            let before = lower[..start].trim_end_matches(['-', '(']).trim_end();
            let preceded = before.len() < start && !before.is_empty();
            let followed = lower[end..]
                .strip_prefix('.')
                .unwrap_or(&lower[end..])
                .starts_with(' ');
            if preceded && followed {
                let at = before.len();
                cut = Some(cut.map_or(at, |held: usize| held.min(at)));
                break;
            }
            from = end;
        }
    }
    match cut {
        Some(at) => text[..starts[at]].trim().to_string(),
        None => text.trim().to_string(),
    }
}

/// Players report collaborations in ways a database does not file them, and
/// LRCLIB itself sometimes stores "TOOL;Tool" for one artist.
pub fn clean_artist(artist: &str) -> String {
    let original: String = artist.chars().filter(|c| !is_disposable(*c)).collect();
    let cleaned = strip_featuring(&original);
    let cleaned = cleaned.split(';').next().unwrap_or_default().trim();
    if cleaned.is_empty() {
        original.trim().to_string()
    } else {
        cleaned.to_string()
    }
}

/// Lowercase, accents folded, punctuation gone, one space between words.
fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        let folded = fold(c);
        if folded == '\'' || folded == '’' || folded == '`' {
            continue;
        }
        if folded == '&' {
            for word in [' ', 'a', 'n', 'd', ' '] {
                push_normalized(&mut out, &mut space, word);
            }
            continue;
        }
        push_normalized(&mut out, &mut space, folded);
    }
    out.trim().to_string()
}

fn push_normalized(out: &mut String, space: &mut bool, c: char) {
    if c.is_alphanumeric() {
        out.extend(c.to_lowercase());
        *space = false;
    } else if !*space {
        out.push(' ');
        *space = true;
    }
}

/// The plain letter behind the Latin accents titles most often carry.
fn fold(c: char) -> char {
    match c {
        'À'..='Å' | 'à'..='å' => 'a',
        'Ç' | 'ç' => 'c',
        'È'..='Ë' | 'è'..='ë' => 'e',
        'Ì'..='Ï' | 'ì'..='ï' => 'i',
        'Ñ' | 'ñ' => 'n',
        'Ò'..='Ö' | 'Ø' | 'ò'..='ö' | 'ø' => 'o',
        'Ù'..='Ü' | 'ù'..='ü' => 'u',
        'Ý' | 'ý' | 'ÿ' => 'y',
        'ß' => 's',
        _ => c,
    }
}

fn loose_match(left: &str, right: &str) -> bool {
    let a = normalize(left);
    let b = normalize(right);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a == b || a.contains(&b) || b.contains(&a)
}

/// Lyrics from text a file holds: timed when its lines carry LRC stamps,
/// plain lines otherwise. `None` for text without words.
pub fn from_text(text: &str) -> Option<Lyrics> {
    if text.trim().is_empty() {
        return None;
    }
    let timed = parse_lrc(text);
    if !timed.is_empty() {
        return Some(Lyrics {
            lines: timed,
            synced: true,
            instrumental: false,
        });
    }
    Some(Lyrics {
        lines: text
            .trim()
            .lines()
            .map(|line| Line {
                at_ms: None,
                text: line.trim_end().to_string(),
                words: Vec::new(),
            })
            .collect(),
        synced: false,
        instrumental: false,
    })
}

/// About how many syllables `word` has: its groups of vowels, less an
/// English silent e ("time"); a word without vowels, a third of its
/// letters, one at least. `None` for a word with letters outside the Latin
/// script (Greek, Cyrillic, Chinese, Japanese, Korean and the rest): the
/// pace was measured on Latin songs only, so such lines keep the letter
/// spread until songs in those scripts are measured.
fn syllables(word: &str) -> Option<u32> {
    const VOWELS: &str = "aeiouy\u{e0}\u{e1}\u{e2}\u{e3}\u{e4}\u{e5}\u{e6}\u{e8}\u{e9}\u{ea}\u{eb}\u{ec}\u{ed}\u{ee}\u{ef}\u{f2}\u{f3}\u{f4}\u{f5}\u{f6}\u{f8}\u{f9}\u{fa}\u{fb}\u{fc}\u{fd}\u{ff}\u{153}";
    if word.chars().any(|c| c > '\u{24f}' && c.is_alphabetic()) {
        return None;
    }
    let lower: Vec<char> = word.chars().flat_map(char::to_lowercase).collect();
    let mut groups = 0_u32;
    let mut in_vowel = false;
    for c in &lower {
        let vowel = VOWELS.contains(*c);
        if vowel && !in_vowel {
            groups += 1;
        }
        in_vowel = vowel;
    }
    if groups == 0 {
        let letters = lower.iter().filter(|c| c.is_alphanumeric()).count() as u32;
        return Some((letters / 3).max(1));
    }
    let letters: Vec<char> = lower.iter().copied().filter(|c| c.is_alphabetic()).collect();
    let silent_e = matches!(
        letters.as_slice(),
        [.., before, 'e'] if !"aeiouy".contains(*before) && *before != 'l'
    );
    if groups > 1 && silent_e {
        groups -= 1;
    }
    Some(groups)
}

/// Where each word of `text` starts and ends, in characters.
fn word_starts(text: &str) -> Vec<(usize, usize)> {
    let mut words = Vec::new();
    let mut start = None;
    for (index, c) in text.chars().enumerate() {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(index),
            (true, Some(from)) => {
                words.push((from, index));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        words.push((from, text.chars().count()));
    }
    words
}

// ---- word-timed JSON -------------------------------------------------------

/// The longest pause between two lines that isn't marked: past it, an empty
/// line shows the band playing on.
const MARKED_PAUSE_MS: u32 = 3_000;

#[derive(Deserialize)]
struct TimedSong {
    lines: Vec<TimedLine>,
}

#[derive(Deserialize)]
struct TimedLine {
    start: f64,
    #[serde(default)]
    end: Option<f64>,
    text: String,
    #[serde(default)]
    words: Vec<TimedWord>,
    /// How sure the transcriber is of the line: `yes`, `some` or `no`.
    #[serde(default)]
    sure: Option<String>,
}

#[derive(Deserialize)]
struct TimedWord {
    start: f64,
    #[serde(default)]
    end: Option<f64>,
    text: String,
}

fn ms(seconds: f64) -> u32 {
    (seconds.max(0.0) * 1000.0).round().min(f64::from(u32::MAX)) as u32
}

/// Lyrics timed word by word from a transcript in JSON:
/// `{lines: [{start, end, text, words: [{start, end, text}]}]}`, times in
/// seconds on the song's clock, as a transcribing tool writes it. Each word
/// is found in its line's text in turn; one that isn't starts where the
/// last one ended. A line marked `"sure": "no"` keeps its time and words
/// but no word times, so it fills as a whole. Keys it doesn't know are
/// passed over. `None` for other JSON.
pub fn from_word_json(text: &str) -> Option<Lyrics> {
    let song: TimedSong = serde_json::from_str(text).ok()?;
    let mut lines: Vec<Line> = Vec::new();
    for (index, timed) in song.lines.iter().enumerate() {
        let body = timed.text.trim();
        let mut words = Vec::new();
        let mut cursor = 0;
        for word in &timed.words {
            let found = body[cursor..].find(word.text.trim()).map(|at| cursor + at);
            let char = body[..found.unwrap_or(cursor)].chars().count();
            words.push(WordAt {
                at_ms: ms(word.start),
                char,
            });
            if let Some(at) = found {
                cursor = at + word.text.trim().len();
            }
        }
        if let Some(last) = timed.words.last() {
            let end = last.end.unwrap_or(last.start);
            words.push(WordAt {
                at_ms: ms(end),
                char: body.chars().count(),
            });
        }
        words.sort_by_key(|word| word.at_ms);
        if words.len() < 2 || timed.sure.as_deref() == Some("no") {
            words.clear();
        }
        lines.push(Line {
            at_ms: Some(ms(timed.start)),
            text: body.to_string(),
            words,
        });
        let next = song.lines.get(index + 1).map(|next| ms(next.start));
        if let (Some(end), Some(next)) = (timed.end.map(ms), next)
            && next > end.saturating_add(MARKED_PAUSE_MS)
        {
            lines.push(Line {
                at_ms: Some(end),
                text: String::new(),
                words: Vec::new(),
            });
        }
    }
    if lines.is_empty() {
        return None;
    }
    lines.sort_by_key(|line| line.at_ms);
    Some(Lyrics {
        lines,
        synced: true,
        instrumental: false,
    })
}

// ---- LRC ------------------------------------------------------------------

/// Parses `[mm:ss.xx]` lines. A line may open with several stamps when the
/// same words repeat; tags such as `[ar:...]` carry no digits and are
/// skipped. The result is sorted by time.
pub fn parse_lrc(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim_start();
        let mut times = Vec::new();
        while let Some(stamp) = leading_stamp(rest) {
            times.push(stamp.0);
            rest = &rest[stamp.1..];
        }
        if times.is_empty() {
            continue;
        }
        let (body, words) = word_stamps(rest.trim());
        for at_ms in times {
            lines.push(Line {
                at_ms: Some(at_ms),
                text: body.clone(),
                words: words.clone(),
            });
        }
    }
    lines.sort_by_key(|line| line.at_ms);
    lines
}

/// Enhanced LRC's word stamps taken out of a line's `body`: its words, and
/// where in them each stamp stood. A line with a single stamp, or none,
/// gives no words: the line's own time says as much.
fn word_stamps(body: &str) -> (String, Vec<WordAt>) {
    let mut text = String::new();
    let mut words = Vec::new();
    let mut chars = 0;
    let mut rest = body;
    while !rest.is_empty() {
        if let Some((at_ms, length)) = stamp_in(rest, '<', '>') {
            words.push(WordAt { at_ms, char: chars });
            rest = &rest[length..];
            continue;
        }
        let c = rest.chars().next().expect("not empty");
        text.push(c);
        chars += 1;
        rest = &rest[c.len_utf8()..];
    }
    // Stamps sit next to spaces, which the line trims away.
    let leading = text.chars().take_while(|c| c.is_whitespace()).count();
    let trimmed = text.trim().to_string();
    let length = trimmed.chars().count();
    for word in &mut words {
        word.char = word.char.saturating_sub(leading).min(length);
    }
    words.sort_by_key(|word| word.at_ms);
    if words.len() < 2 {
        words.clear();
    }
    (trimmed, words)
}

/// A timestamp at the head of `text`: its milliseconds and its length.
fn leading_stamp(text: &str) -> Option<(u32, usize)> {
    stamp_in(text, '[', ']')
}

/// A timestamp between `open` and `close` at the head of `text`.
fn stamp_in(text: &str, open: char, close: char) -> Option<(u32, usize)> {
    let inner = text.strip_prefix(open)?;
    let close = inner.find(close)?;
    let stamp = &inner[..close];
    let (minutes, seconds) = stamp.split_once(':')?;
    let (seconds, fraction) = match seconds.find(['.', ':']) {
        Some(dot) => (&seconds[..dot], Some(&seconds[dot + 1..])),
        None => (seconds, None),
    };
    let minutes: u32 = minutes.parse().ok()?;
    let seconds: u32 = seconds.parse().ok()?;
    let fraction_ms = match fraction {
        Some(digits) if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) => {
            let value: u32 = digits.chars().take(3).collect::<String>().parse().ok()?;
            value * 10u32.pow(3u32.saturating_sub(digits.len().min(3) as u32))
        }
        Some(_) => return None,
        None => 0,
    };
    Some((minutes * 60_000 + seconds * 1_000 + fraction_ms, close + 2))
}

// ---- cache ------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct Cached {
    found: Option<Lyrics>,
}

fn cache_key(query: &Query) -> String {
    let digest = Sha1::digest(
        format!(
            "{}|{}|{}|{}",
            query.artist, query.title, query.album, query.duration_ms
        )
        .as_bytes(),
    );
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn read_cache(path: &PathBuf) -> Option<Option<Lyrics>> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    if modified.elapsed().unwrap_or(CACHE_LIFETIME) >= CACHE_LIFETIME {
        return None;
    }
    read_cache_contents(path)
}

fn read_cache_contents(path: &Path) -> Option<Option<Lyrics>> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<Cached>(&text)
        .ok()
        .map(|cached| cached.found)
}

fn write_cache(path: &Path, found: &Option<Lyrics>) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(&Cached {
        found: found.clone(),
    }) {
        let _ = std::fs::write(path, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A local LRCLIB that gives each request, in turn, one of `answers`.
    async fn lrclib(
        answers: Vec<impl Into<String>>,
    ) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let answers: Vec<String> = answers.into_iter().map(Into::into).collect();
        let server = tokio::spawn(async move {
            let mut paths = Vec::new();
            for answer in answers {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = [0u8; 4096];
                let len = socket.read(&mut bytes).await.unwrap();
                assert!(len > 0);
                paths.push(
                    String::from_utf8_lossy(&bytes[..len])
                        .split_whitespace()
                        .nth(1)
                        .unwrap()
                        .split('?')
                        .next()
                        .unwrap()
                        .to_owned(),
                );
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
            paths
        });
        (format!("http://{address}"), server)
    }

    const LIMITED: &str = "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 0\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    const UNAVAILABLE: &str = "HTTP/1.1 503 Service Unavailable\r\nRetry-After: 0\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

    fn answer(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    fn outage_query() -> Query {
        Query {
            artist: "Artist".into(),
            title: "Song".into(),
            album: "Album".into(),
            duration_ms: 120_000,
        }
    }

    #[tokio::test]
    async fn search_recovers_when_the_exact_lookup_stays_unavailable() {
        let found = answer(
            r#"[{"trackName":"Song","artistName":"Artist","duration":120,"syncedLyrics":"[00:01.00] A test line"}]"#,
        );
        let (api, server) =
            lrclib(vec![UNAVAILABLE.to_owned(), UNAVAILABLE.to_owned(), found]).await;
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let lyrics = lookup(&http, &api, &outage_query()).await.unwrap().unwrap();
        assert!(lyrics.synced);
        assert_eq!(lyrics.lines[0].text, "A test line");
        assert_eq!(server.await.unwrap(), ["/get", "/get", "/search"]);
    }

    #[tokio::test]
    async fn a_short_503_is_retried_before_search() {
        let found = answer(r#"{"plainLyrics":"A test line"}"#);
        let (api, server) = lrclib(vec![UNAVAILABLE.to_owned(), found]).await;
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        assert!(
            lookup(&http, &api, &outage_query())
                .await
                .unwrap()
                .is_some()
        );
        assert_eq!(server.await.unwrap(), ["/get", "/get"]);
    }

    #[tokio::test]
    async fn an_empty_search_after_a_failed_exact_lookup_is_not_a_cached_miss() {
        let (api, server) = lrclib(vec![
            UNAVAILABLE.to_owned(),
            UNAVAILABLE.to_owned(),
            answer("[]"),
        ])
        .await;
        let root =
            std::env::temp_dir().join(format!("spotifast-lyrics-miss-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        assert!(
            fetch_from(&http, &api, &root, &outage_query())
                .await
                .is_err()
        );
        assert!(
            !root
                .join(format!("{}.json", cache_key(&outage_query())))
                .exists()
        );
        assert_eq!(server.await.unwrap(), ["/get", "/get", "/search"]);
    }

    #[tokio::test]
    async fn outages_keep_old_lyrics_without_renewing_their_cache_or_reusing_old_misses() {
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let root =
            std::env::temp_dir().join(format!("spotifast-lyrics-stale-{}", std::process::id()));
        let path = root.join(format!("{}.json", cache_key(&outage_query())));
        for found in [from_text("[00:01.00] A test line"), None] {
            write_cache(&path, &found);
            let stale = std::time::SystemTime::now() - CACHE_LIFETIME - Duration::from_secs(60);
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_times(std::fs::FileTimes::new().set_modified(stale))
                .unwrap();
            assert!(read_cache(&path).is_none());
            let (api, server) = lrclib(vec![UNAVAILABLE; 4]).await;
            let result = fetch_from(&http, &api, &root, &outage_query()).await;
            if found.is_some() {
                assert_eq!(result.unwrap().unwrap().lines[0].text, "A test line");
            } else {
                assert!(result.is_err());
            }
            assert!(
                std::fs::metadata(&path)
                    .unwrap()
                    .modified()
                    .unwrap()
                    .elapsed()
                    .unwrap()
                    > CACHE_LIFETIME
            );
            assert_eq!(
                server.await.unwrap(),
                ["/get", "/get", "/search", "/search"]
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn a_long_retry_after_is_not_shortened_or_bypassed_by_search() {
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        for wait in ["60", "Thu, 29 Oct 2099 12:00:00 GMT"] {
            let response = format!(
                "HTTP/1.1 503 Service Unavailable\r\nRetry-After: {wait}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let (api, server) = lrclib(vec![response]).await;
            let result =
                tokio::time::timeout(Duration::from_secs(1), lookup(&http, &api, &outage_query()))
                    .await
                    .unwrap();
            assert!(result.unwrap_err().to_string().contains("503"));
            assert_eq!(server.await.unwrap(), ["/get"]);
        }
    }

    #[tokio::test]
    async fn a_busy_lrclib_is_asked_again_when_it_says() {
        let found = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]";
        let (api, server) = lrclib(vec![LIMITED, LIMITED, found]).await;
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let answer = get_from::<Vec<Record>>(&http, &api, "/search", &[]).await;
        assert!(matches!(answer, Ok(Some(records)) if records.is_empty()));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_lrclib_that_stays_busy_is_an_error() {
        let answers = vec![LIMITED; RATE_LIMIT_RETRIES as usize + 1];
        let (api, server) = lrclib(answers).await;
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let answer = get_from::<Vec<Record>>(&http, &api, "/search", &[]).await;
        let error = answer.expect_err("still limited");
        assert!(error.to_string().contains("429"), "{error}");
        server.await.unwrap();
    }

    #[test]
    fn a_featuring_is_cut_where_it_starts_whatever_the_case_costs() {
        // The cut is found in a lower-cased copy and applied to the original,
        // and lower casing is not always the same number of bytes. Turkish
        // 'İ' grows by one byte, so every offset past it points one byte too
        // far into the title, and the letters between are kept.
        assert_eq!(
            clean_title("\u{130}\u{130} feat. Someone"),
            "\u{130}\u{130}"
        );
        assert_eq!(clean_artist("\u{130}zel feat. Someone"), "\u{130}zel");

        // Capital sharp s shrinks by one, so the offset points one byte SHORT
        // -- and one byte short of the end of a character is a panic.
        assert_eq!(
            clean_title("\u{1e9e} caf\u{e9} feat. Someone"),
            "\u{1e9e} caf\u{e9}"
        );

        // The ASCII case, which already worked, still does.
        assert_eq!(clean_title("Song feat. Someone"), "Song");
        assert_eq!(clean_title("Song ft. Someone"), "Song");
        assert_eq!(clean_artist("Artist featuring Other"), "Artist");
    }

    #[test]
    fn titles_lose_what_a_database_leaves_out() {
        assert_eq!(clean_title("Song (Remastered 2011)"), "Song");
        assert_eq!(clean_title("Song - Live at Wembley"), "Song");
        assert_eq!(clean_title("Song - 2009 Remaster"), "Song");
        assert_eq!(clean_title("Song (feat. Someone)"), "Song");
        assert_eq!(clean_title("Song feat. Someone"), "Song");
        assert_eq!(clean_title("Song ft. Someone"), "Song");
        assert_eq!(clean_title("Song (Part One)"), "Song (Part One)");
        assert_eq!(clean_title("Hyphen - Ated"), "Hyphen - Ated");
        assert_eq!(clean_title("(Remastered)"), "(Remastered)", "never empty");
        assert_eq!(clean_title("Feat\u{200b}ure"), "Feature");
    }

    #[test]
    fn artists_keep_their_first_name() {
        assert_eq!(clean_artist("TOOL;Tool"), "TOOL");
        assert_eq!(clean_artist("Artist feat. Guest"), "Artist");
        assert_eq!(clean_artist("Artist (feat. Guest)"), "Artist");
        assert_eq!(clean_artist("Beyoncé"), "Beyoncé");
    }

    #[test]
    fn matching_is_loose_about_case_accents_and_punctuation() {
        assert!(loose_match("Beyoncé", "beyonce"));
        assert!(loose_match("Rock & Roll", "rock and roll"));
        assert!(loose_match("Don't Stop", "dont stop"));
        assert!(loose_match("Song (Live)", "Song"));
        assert!(!loose_match("Something", "Else"));
        assert!(!loose_match("", "Else"));
    }

    fn record(track: &str, artist: &str, duration: f64, synced: bool) -> Record {
        Record {
            track_name: track.into(),
            artist_name: artist.into(),
            duration: Some(duration),
            instrumental: false,
            synced_lyrics: synced.then(|| "[00:01.00] a".to_string()),
            plain_lyrics: Some("a".to_string()),
        }
    }

    #[test]
    fn the_closest_length_wins_and_synced_breaks_ties() {
        let query = Query {
            artist: "Artist".into(),
            title: "Song".into(),
            album: String::new(),
            duration_ms: 200_000,
        };
        let picked = pick(
            vec![
                record("Song", "Artist", 260.0, true),
                record("Song", "Artist", 201.0, false),
                record("Song", "Artist", 202.0, true),
                record("Other", "Artist", 200.0, true),
            ],
            &query,
        )
        .unwrap();
        assert_eq!(picked.duration, Some(202.0));
        assert!(pick(vec![record("Song", "Artist", 400.0, true)], &query).is_none());
    }

    #[test]
    fn lrc_lines_parse_and_sort() {
        let lines = parse_lrc(
            "[ar:Someone]\n[00:12.50]First\n[00:05]Early\n[01:00.1][02:00.123]Twice\n\nNo stamp\n",
        );
        let times: Vec<u32> = lines.iter().filter_map(|line| line.at_ms).collect();
        assert_eq!(times, vec![5_000, 12_500, 60_100, 120_123]);
        assert_eq!(lines[0].text, "Early");
        assert_eq!(lines[2].text, "Twice");
        assert_eq!(lines[3].text, "Twice");
    }

    #[test]
    fn enhanced_lrc_word_stamps_time_the_words_and_leave_the_text() {
        let lines = parse_lrc(
            "[00:10.00] <00:10.00>Hold <00:10.50>me <00:11.00>close <00:12.00>\n[00:20.00]Next",
        );
        assert_eq!(lines[0].text, "Hold me close");
        let starts: Vec<(u32, usize)> = lines[0].words.iter().map(|w| (w.at_ms, w.char)).collect();
        assert_eq!(
            starts,
            vec![(10_000, 0), (10_500, 5), (11_000, 8), (12_000, 13)]
        );
        let lyrics = Lyrics {
            lines,
            synced: true,
            instrumental: false,
        };
        assert_eq!(lyrics.sung_chars(0, 9_000), Some(0.0));
        assert_eq!(lyrics.sung_chars(0, 10_500), Some(5.0));
        let middle = lyrics.sung_chars(0, 10_750).unwrap();
        assert!((middle - 6.5).abs() < 0.01, "{middle}");
        assert_eq!(lyrics.sung_chars(0, 12_000), Some(13.0));
        assert_eq!(lyrics.sung_chars(0, 15_000), Some(13.0));
        // A line with one stamp or none is timed by the line.
        assert!(lyrics.lines[1].words.is_empty());
        assert!(parse_lrc("[00:01]<00:01.00>Alone")[0].words.is_empty());
        assert_eq!(parse_lrc("[00:01]<00:01.00>Alone")[0].text, "Alone");
    }

    #[test]
    fn a_word_timed_transcript_times_each_word() {
        let json = r#"{"title": "t", "lang": "en", "duration": 60, "lines": [
            {"start": 1.0, "end": 2.5, "text": "Hold me close", "sure": "yes", "words": [
                {"start": 1.0, "end": 1.4, "text": "Hold", "prob": 0.9},
                {"start": 1.5, "end": 1.8, "text": " me"},
                {"start": 1.9, "end": 2.5, "text": "close"}]},
            {"start": 9.0, "end": 10.0, "text": "Again", "words": []}
        ]}"#;
        let lyrics = from_word_json(json).unwrap();
        assert!(lyrics.synced);
        let texts: Vec<&str> = lyrics.lines.iter().map(|line| line.text.as_str()).collect();
        // The six seconds between the lines are marked as the band playing.
        assert_eq!(texts, vec!["Hold me close", "", "Again"]);
        assert_eq!(lyrics.lines[1].at_ms, Some(2_500));
        let words: Vec<(u32, usize)> = lyrics.lines[0]
            .words
            .iter()
            .map(|w| (w.at_ms, w.char))
            .collect();
        assert_eq!(words, vec![(1_000, 0), (1_500, 5), (1_900, 8), (2_500, 13)]);
        assert_eq!(lyrics.sung_chars(0, 1_500), Some(5.0));
        assert_eq!(lyrics.sung_chars(0, 3_000), Some(13.0));
        assert!(from_word_json("{\"lines\": []}").is_none());
        assert!(from_word_json("[00:01]not json").is_none());
    }

    /// A line the transcriber isn't sure of keeps its words and its time
    /// but fills as a whole; keys this reader doesn't know are passed over.
    #[test]
    fn a_transcript_line_marked_unsure_has_no_word_times() {
        let json = r#"{"source": "offline", "lines": [
            {"start": 1.0, "end": 2.0, "text": "Sure of this", "sure": "yes", "words": [
                {"start": 1.0, "end": 1.3, "text": "Sure", "prob": 0.95},
                {"start": 1.4, "end": 2.0, "text": "of this"}]},
            {"start": 2.5, "end": 3.5, "text": "Not of this", "sure": "no", "words": [
                {"start": 2.5, "end": 3.0, "text": "Not", "prob": 0.2},
                {"start": 3.1, "end": 3.5, "text": "of this"}]},
            {"start": 4.0, "end": 5.0, "text": "Half of this", "sure": "some", "words": [
                {"start": 4.0, "end": 4.5, "text": "Half"},
                {"start": 4.6, "end": 5.0, "text": "of this"}]}
        ]}"#;
        let lyrics = from_word_json(json).unwrap();
        let lines: Vec<(Option<u32>, &str, usize)> = lyrics
            .lines
            .iter()
            .map(|line| (line.at_ms, line.text.as_str(), line.words.len()))
            .collect();
        assert_eq!(
            lines,
            vec![
                (Some(1_000), "Sure of this", 3),
                (Some(2_500), "Not of this", 0),
                (Some(4_000), "Half of this", 3),
            ]
        );
    }

    #[test]
    fn a_line_without_word_times_is_spread_over_its_words() {
        let lyrics = Lyrics {
            lines: parse_lrc("[00:10]aa bb\n[00:30]next"),
            synced: true,
            instrumental: false,
        };
        // Two syllables, at most 650 ms each, though the next line is 20 s off.
        assert_eq!(lyrics.sung_chars(0, 10_000), Some(0.0));
        assert_eq!(lyrics.sung_chars(0, 10_650), Some(3.0));
        assert_eq!(lyrics.sung_chars(0, 11_300), Some(5.0));
        assert_eq!(lyrics.sung_chars(0, 20_000), Some(5.0));
        // A quick line shares the time to the next one.
        let quick = Lyrics {
            lines: parse_lrc("[00:10]aa bb\n[00:10.400]next"),
            synced: true,
            instrumental: false,
        };
        assert_eq!(quick.sung_chars(0, 10_400), Some(5.0));
        let half = quick.sung_chars(0, 10_200).unwrap();
        assert!((half - 3.0).abs() < 0.01, "{half}");
        // Untimed lyrics and empty lines have nothing to fill.
        let plain = from_text("just words").unwrap();
        assert_eq!(plain.sung_chars(0, 1_000), None);
        let gap = Lyrics {
            lines: parse_lrc("[00:01]"),
            synced: true,
            instrumental: false,
        };
        assert_eq!(gap.sung_chars(0, 2_000), None);
    }

    #[test]
    fn a_line_before_a_pause_is_sung_at_the_pace_of_its_neighbours() {
        let lyrics = Lyrics {
            lines: parse_lrc(
                "[00:10]one two three\n[00:11.500]four five six\n[00:13]seven eight nine\n[00:30]next",
            ),
            synced: true,
            instrumental: false,
        };
        // The first two lines run into the next at 500 ms a syllable; the
        // third, before 17 s of band, is sung at that pace too: "seven" (two
        // syllables) from 13 s, "eight" from 14 s, "nine" from 14.5 s, done
        // by 15 s. Spread over its letters with 650 ms a word, "eight" came
        // at 13.7 s.
        assert_eq!(lyrics.sung_chars(2, 13_000), Some(0.0));
        assert_eq!(lyrics.sung_chars(2, 14_000), Some(6.0));
        assert_eq!(lyrics.sung_chars(2, 14_500), Some(12.0));
        assert_eq!(lyrics.sung_chars(2, 15_000), Some(16.0));
        // A line that runs into the next shares the time to it by syllables.
        let middle = lyrics.sung_chars(0, 10_500).unwrap();
        assert!((middle - 4.0).abs() < 0.01, "{middle}");
    }

    #[test]
    fn syllables_are_counted_by_vowels() {
        assert_eq!(syllables("time"), Some(1));
        assert_eq!(syllables("little"), Some(2));
        assert_eq!(syllables("beautiful,"), Some(3));
        assert_eq!(syllables("canci\u{f3}n"), Some(2));
        assert_eq!(syllables("hmm"), Some(1));
        // Scripts the pace wasn't measured on aren't counted.
        assert_eq!(syllables("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}"), None);
        assert_eq!(syllables("\u{611b}\u{3057}\u{3066}\u{308b}"), None);
    }

    #[test]
    fn a_line_in_an_unmeasured_script_keeps_the_letter_spread() {
        // Japanese before a pause: the words share 650 ms each by their
        // letters (plus one), as before round 156, whatever the Latin lines
        // around it are sung at.
        let lyrics = Lyrics {
            lines: parse_lrc(
                "[00:10]one two three\n[00:11.500]\u{611b}\u{3057}\u{3066} \u{308b}\n[00:30]next",
            ),
            synced: true,
            instrumental: false,
        };
        // Two words: weights 4 and 2 over a budget of 1300 ms.
        assert_eq!(lyrics.sung_chars(1, 11_500), Some(0.0));
        let second = lyrics.sung_chars(1, 11_500 + 867).unwrap();
        assert!((second - 4.0).abs() < 0.01, "{second}");
        assert_eq!(lyrics.sung_chars(1, 12_800), Some(5.0));
        // Its neighbour's pace ignores it: "one two three" is three
        // syllables in 1.5 s, sung at 500 ms each.
        assert_eq!(lyrics.sung_chars(0, 10_500), Some(4.0));
    }

    #[test]
    fn the_active_line_is_the_last_one_started() {
        let lyrics = Lyrics {
            lines: parse_lrc("[00:05]a\n[00:10]b\n[00:15]c"),
            synced: true,
            instrumental: false,
        };
        assert_eq!(lyrics.active_line(0), None);
        assert_eq!(lyrics.active_line(5_000), Some(0));
        assert_eq!(lyrics.active_line(12_000), Some(1));
        assert_eq!(lyrics.active_line(99_000), Some(2));
        let plain = Lyrics {
            lines: vec![Line::default()],
            synced: false,
            instrumental: false,
        };
        assert_eq!(plain.active_line(5_000), None);
    }

    /// An edit can leave lines untimed between and after timed ones: they
    /// are never the line sung, and the timed line before them stays lit.
    #[test]
    fn untimed_lines_in_timed_lyrics_are_never_lit() {
        let mut lines = parse_lrc("[00:05]a\n[00:10]b\n[00:15]c\n[00:20]d");
        lines[1].at_ms = None;
        lines[3].at_ms = None;
        let lyrics = Lyrics {
            lines,
            synced: true,
            instrumental: false,
        };
        assert_eq!(lyrics.active_line(4_000), None);
        assert_eq!(lyrics.active_line(7_000), Some(0));
        assert_eq!(lyrics.active_line(12_000), Some(0), "passed over");
        assert_eq!(lyrics.active_line(15_000), Some(2));
        assert_eq!(lyrics.active_line(999_000), Some(2), "never the last, untimed");
        assert_eq!(lyrics.sung_chars(3, 999_000), None);
    }

    #[test]
    fn records_turn_into_lyrics() {
        let mut instrumental = record("Song", "Artist", 100.0, false);
        instrumental.instrumental = true;
        assert!(instrumental.lyrics().unwrap().instrumental);
        let synced = record("Song", "Artist", 100.0, true).lyrics().unwrap();
        assert!(synced.synced);
        let plain = record("Song", "Artist", 100.0, false).lyrics().unwrap();
        assert!(!plain.synced);
        assert_eq!(plain.lines.len(), 1);
        let nothing = Record::default();
        assert!(nothing.lyrics().is_none());
    }
}
