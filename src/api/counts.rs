//! How many requests of each kind Spotify was sent, kept in a small file on
//! this computer so the numbers survive a restart: one line for each quarter
//! of an hour something was sent or played. It names kinds of request, never
//! what one was for, and nothing that was played.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::ApiSource;

/// How long the file keeps a line.
pub const KEPT: jiff::SignedDuration = jiff::SignedDuration::from_hours(60 * 24);

/// The file's first line.
const ABOUT: &str = "Requests Sirensong sent Spotify, by kind, kept 60 days on this computer only. \
`personal` is the listener's own Client ID, `shared` the old shared sign-in. `player_connection` counts \
reads Sirensong asked of the player's connection for pages, not requests: what librespot itself sends to \
play music, stay connected and fetch audio can't be counted here, and neither can Soloist's. \
A refusal's `sent` is how many requests the stretch had sent by then. \
`listening_seconds` is how long this computer's player played. `music_on_another_device` says whether music played on another device at some point in the stretch: yes or no, never which device or what.";

/// A request Spotify asked to wait with.
pub struct Refusal {
    pub at: jiff::Timestamp,
    pub source: String,
    pub endpoint: String,
    /// Whether the quota was spent; a rate limit otherwise.
    pub quota: bool,
    /// Spotify's `Retry-After`, when it sent one.
    pub retry_after: Option<Duration>,
    /// How many requests this quarter hour had sent when Spotify refused,
    /// the refused one included.
    pub sent: Option<u32>,
}

/// What was sent since `since`.
pub struct Counts {
    pub since: Instant,
    pub began: jiff::Timestamp,
    /// By source and endpoint: how many, and how many Spotify refused.
    pub sent: BTreeMap<(String, String), (u32, u32)>,
    pub refusals: Vec<Refusal>,
    /// Reads asked of the player's connection, by kind.
    pub player: BTreeMap<&'static str, u32>,
    listened: Duration,
    listening_since: Option<Instant>,
    /// Whether music played on another device at some point.
    elsewhere: bool,
}

impl Default for Counts {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            began: jiff::Timestamp::now(),
            sent: BTreeMap::new(),
            refusals: Vec::new(),
            player: BTreeMap::new(),
            listened: Duration::ZERO,
            listening_since: None,
            elsewhere: false,
        }
    }
}

impl Counts {
    pub fn count(&mut self, source: ApiSource, endpoint: String, refused: bool) {
        let entry = self
            .sent
            .entry((source.to_string(), endpoint))
            .or_insert((0, 0));
        entry.0 += 1;
        if refused {
            entry.1 += 1;
        }
    }

    /// How many requests were sent, of every source, refused ones included.
    pub fn total_sent(&self) -> u32 {
        self.sent.values().map(|(sent, _)| sent).sum()
    }

    /// Whether this computer's player plays now.
    pub fn listening(&mut self, playing: bool) {
        if playing {
            self.listening_since.get_or_insert_with(Instant::now);
        } else if let Some(since) = self.listening_since.take() {
            self.listened += since.elapsed();
        }
    }

    /// Whether music plays on another device now.
    pub fn music_elsewhere(&mut self, playing: bool) {
        self.elsewhere |= playing;
    }

    /// The counts so far, leaving new ones that go on from here.
    pub fn take(&mut self) -> Self {
        let playing = self.listening_since.is_some();
        self.listening(false);
        let done = std::mem::take(self);
        self.listening(playing);
        done
    }

    /// The line the file keeps; none when nothing was sent or played.
    fn line(&self, until: jiff::Timestamp) -> Option<String> {
        if self.sent.is_empty()
            && self.player.is_empty()
            && self.listened.as_secs() == 0
            && !self.elsewhere
        {
            return None;
        }
        let requests: Vec<Value> = self
            .sent
            .iter()
            .map(|((app, endpoint), (sent, refused))| {
                json!({ "app": app, "endpoint": endpoint, "sent": sent, "refused": refused })
            })
            .collect();
        let refusals: Vec<Value> = self
            .refusals
            .iter()
            .map(|refusal| {
                let mut line = json!({
                    "at": seconds(refusal.at),
                    "app": refusal.source,
                    "endpoint": refusal.endpoint,
                    "why": if refusal.quota { "quota" } else { "rate limit" },
                    "retry_after": refusal.retry_after.map(|wait| wait.as_secs()),
                });
                if let Some(sent) = refusal.sent {
                    line["sent"] = json!(sent);
                }
                line
            })
            .collect();
        let line = json!({
            "from": seconds(self.began),
            "to": seconds(until),
            "listening_seconds": self.listened.as_secs(),
            "music_on_another_device": self.elsewhere,
            "requests": requests,
            "refusals": refusals,
            "player_connection": self.player,
        });
        Some(line.to_string())
    }

    /// Adds these counts to `file`.
    pub fn append(&self, file: &Path) {
        let Some(line) = self.line(jiff::Timestamp::now()) else {
            return;
        };
        let written = (|| {
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut text = String::new();
            if !file.exists() {
                text = json!({ "about": ABOUT }).to_string() + "\n";
            }
            text.push_str(&line);
            text.push('\n');
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(file)?
                .write_all(text.as_bytes())
        })();
        if let Err(error) = written {
            log::warn!("couldn't keep the request counts: {error}");
        }
    }
}

/// Whole seconds in UTC: the place this computer is in is nobody's business.
fn seconds(at: jiff::Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// How many requests had been sent when Spotify last refused one, in the
/// stretch `file` keeps it in: what the request counter takes as its 100%.
/// A refusal written before it said so counts its whole stretch. `None` while
/// no refusal is on record. Reads over the player's connection aren't
/// requests, so they aren't in it.
pub fn limit_from(file: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(file).ok()?;
    text.lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find_map(|line| {
            let refusal = line.get("refusals")?.as_array()?.last()?;
            let sent = match refusal.get("sent").and_then(Value::as_u64) {
                Some(sent) => sent,
                None => line
                    .get("requests")?
                    .as_array()?
                    .iter()
                    .filter_map(|request| request.get("sent").and_then(Value::as_u64))
                    .sum(),
            };
            u32::try_from(sent).ok().filter(|sent| *sent > 0)
        })
}

/// Drops from `file` the lines older than [`KEPT`] before `now`, and one only
/// half written. A file of nothing else is left as it is.
pub fn forget_old(file: &Path, now: jiff::Timestamp) {
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    let Ok(oldest) = now.checked_sub(KEPT) else {
        return;
    };
    let kept = |line: &&str| {
        let Ok(line) = serde_json::from_str::<Value>(line) else {
            return false;
        };
        line.get("about").is_some()
            || line
                .get("to")
                .and_then(Value::as_str)
                .and_then(|to| to.parse::<jiff::Timestamp>().ok())
                .is_some_and(|to| to >= oldest)
    };
    let lines: Vec<&str> = text.lines().filter(kept).collect();
    let mut left = lines.join("\n");
    left.push('\n');
    if left != text
        && let Err(error) = fastframe_file::write(file, left)
    {
        log::warn!("couldn't trim the request counts: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(file: &Path) -> Vec<Value> {
        std::fs::read_to_string(file)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// Lines add up across restarts, one for each stretch something happened
    /// in, and a stretch with nothing writes none.
    #[test]
    fn counts_are_added_to_the_file_and_say_what_it_leaves_out() {
        let dir = std::env::temp_dir().join(format!("sirensong-counts-{}", std::process::id()));
        let file = dir.join("request-counts.jsonl");
        let _ = std::fs::remove_dir_all(&dir);
        let mut counts = Counts::default();
        counts.take().append(&file);
        assert!(!file.exists(), "nothing happened");
        counts.count(ApiSource::Personal, "/playlists/:id/items".into(), false);
        counts.count(ApiSource::Personal, "/playlists/:id/items".into(), true);
        counts.refusals.push(Refusal {
            at: jiff::Timestamp::now(),
            source: ApiSource::Personal.to_string(),
            endpoint: "/playlists/:id/items".into(),
            quota: true,
            retry_after: Some(Duration::from_secs(61)),
            sent: None,
        });
        *counts.player.entry("library check").or_default() += 1;
        counts.listened = Duration::from_secs(90);
        counts.take().append(&file);
        counts.take().append(&file);
        counts.count(ApiSource::Shared, "/me/playlists".into(), false);
        counts.take().append(&file);
        let read = lines(&file);
        assert_eq!(read.len(), 3, "the note, and two stretches");
        let about = read[0]["about"].as_str().unwrap();
        assert!(about.contains("librespot") && about.contains("can't be counted"));
        assert_eq!(read[1]["listening_seconds"], 90);
        assert_eq!(
            read[1]["requests"],
            json!([{ "app": "personal", "endpoint": "/playlists/:id/items", "sent": 2, "refused": 1 }])
        );
        assert_eq!(read[1]["refusals"][0]["why"], "quota");
        assert_eq!(read[1]["refusals"][0]["retry_after"], 61);
        assert_eq!(read[1]["player_connection"], json!({ "library check": 1 }));
        assert_eq!(read[2]["requests"][0]["app"], "shared");
        assert_eq!(read[2]["listening_seconds"], 0, "counted once");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A stretch says yes or no to music on another device, and nothing
    /// more; a stretch with only that in it still writes its line, since
    /// it is the one the requests are to be read against.
    #[test]
    fn music_on_another_device_is_a_yes_or_no_per_stretch() {
        let dir = std::env::temp_dir().join(format!("sirensong-elsewhere-{}", std::process::id()));
        let file = dir.join("request-counts.jsonl");
        let _ = std::fs::remove_dir_all(&dir);
        let mut counts = Counts::default();
        counts.music_elsewhere(true);
        counts.music_elsewhere(false);
        counts.take().append(&file);
        counts.count(ApiSource::Personal, "/me/player".into(), false);
        counts.music_elsewhere(false);
        counts.take().append(&file);
        let read = lines(&file);
        assert_eq!(read.len(), 3, "the note, and two stretches");
        assert!(read[0]["about"].as_str().unwrap().contains("music_on_another_device"));
        assert_eq!(read[1]["music_on_another_device"], true, "once is enough");
        assert_eq!(read[1]["requests"], json!([]));
        assert_eq!(read[2]["music_on_another_device"], false, "not carried over");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Music that plays on is listened to in the next stretch too.
    #[test]
    fn listening_goes_on_into_the_next_stretch() {
        let mut counts = Counts::default();
        counts.listening(true);
        counts.listening_since = Instant::now().checked_sub(Duration::from_secs(30));
        let first = counts.take();
        assert!(first.listened >= Duration::from_secs(30));
        assert!(counts.listening_since.is_some());
        assert!(counts.take().listened < Duration::from_secs(5), "not twice");
        counts.listening(false);
        assert!(counts.listening_since.is_none());
    }

    /// Lines older than 60 days and one cut short go; the rest stays.
    /// The request counter's 100% is what was sent when Spotify last
    /// refused, or in that stretch when the refusal doesn't say; without one
    /// on record there is none.
    #[test]
    fn the_limit_is_what_was_sent_in_the_latest_refused_stretch() {
        let dir = std::env::temp_dir().join(format!("sirensong-limit-{}", std::process::id()));
        let file = dir.join("request-counts.jsonl");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(limit_from(&file), None, "no file");
        let refusal = || Refusal {
            at: jiff::Timestamp::now(),
            source: ApiSource::Personal.to_string(),
            endpoint: "/me/tracks".into(),
            quota: false,
            retry_after: None,
            sent: None,
        };
        let mut counts = Counts::default();
        counts.count(ApiSource::Personal, "/me/tracks".into(), false);
        counts.take().append(&file);
        assert_eq!(limit_from(&file), None, "nothing refused yet");
        for _ in 0..40 {
            counts.count(ApiSource::Personal, "/me/tracks".into(), false);
        }
        counts.count(ApiSource::Shared, "/me/playlists".into(), true);
        counts.refusals.push(refusal());
        *counts.player.entry("library check").or_default() += 7;
        assert_eq!(counts.total_sent(), 41);
        counts.take().append(&file);
        assert_eq!(
            limit_from(&file),
            Some(41),
            "the player's reads aren't requests"
        );
        for _ in 0..12 {
            counts.count(ApiSource::Personal, "/me/tracks".into(), true);
        }
        counts.refusals.push(refusal());
        counts.take().append(&file);
        counts.count(ApiSource::Personal, "/me/tracks".into(), false);
        counts.take().append(&file);
        assert_eq!(
            limit_from(&file),
            Some(12),
            "the latest refusal, not the most sent"
        );
        for _ in 0..20 {
            counts.count(ApiSource::Personal, "/me/tracks".into(), false);
        }
        counts.refusals.push(Refusal {
            sent: Some(9),
            ..refusal()
        });
        counts.take().append(&file);
        assert_eq!(limit_from(&file), Some(9), "what was sent by the refusal");
        counts.refusals.push(refusal());
        counts.take().append(&file);
        assert_eq!(
            limit_from(&file),
            Some(9),
            "a refusal in a stretch with nothing sent gives none"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_counts_are_forgotten() {
        let dir = std::env::temp_dir().join(format!("sirensong-old-counts-{}", std::process::id()));
        let file = dir.join("request-counts.jsonl");
        std::fs::create_dir_all(&dir).unwrap();
        let now: jiff::Timestamp = "2026-06-30T12:00:00Z".parse().unwrap();
        std::fs::write(
            &file,
            "{\"about\":\"it\"}\n\
             {\"to\":\"2026-05-01T11:59:59Z\"}\n\
             {\"to\":\"2026-05-01T12:00:00Z\"}\n\
             {\"to\":\"2026-06-30T11:00:00Z\"}\n\
             {\"to\":\"2026-06-3",
        )
        .unwrap();
        forget_old(&file, now);
        let read = lines(&file);
        assert_eq!(read.len(), 3);
        assert_eq!(read[0]["about"], "it");
        assert_eq!(read[1]["to"], "2026-05-01T12:00:00Z");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
