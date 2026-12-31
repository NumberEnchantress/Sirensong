//! Songs without lyrics, or without timing (round 186): what is known of
//! each song's lyrics on this computer, for a playlist's filter.
//!
//! Only what is already here is read: the lyrics cache (Spotify's answers
//! and LRCLIB's) and the edits made by hand, an edit counting as what it
//! holds. Nothing is ever asked for: a song whose lyrics were never looked
//! up is "not checked yet" until it is played with the lyrics showing.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::lyrics::{Lyrics, Query};

/// What is known of a song's lyrics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Have {
    /// Never looked up on this computer (or the answer is gone).
    #[default]
    NotChecked,
    /// Looked up, and none were found (or an edit holds no words).
    Missing,
    /// Words, but no line has a time.
    Untimed,
    /// Words with times, or an instrumental: nothing to add.
    Timed,
}

impl Have {
    /// What `lyrics` are: `None` is none found.
    pub fn of(lyrics: Option<&Lyrics>) -> Self {
        match lyrics {
            None => Self::Missing,
            Some(lyrics) if lyrics.instrumental => Self::Timed,
            Some(lyrics) if lyrics.lines.iter().all(|line| line.text.trim().is_empty()) => {
                Self::Missing
            }
            Some(lyrics)
                if lyrics.synced && lyrics.lines.iter().any(|line| line.at_ms.is_some()) =>
            {
                Self::Timed
            }
            Some(_) => Self::Untimed,
        }
    }
}

/// Which songs a playlist's lyrics filter shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gap {
    /// No lyrics, or lyrics without timing.
    Either,
    Missing,
    Untimed,
    NotChecked,
}

impl Gap {
    pub const ALL: [Gap; 4] = [Gap::Either, Gap::Missing, Gap::Untimed, Gap::NotChecked];

    pub fn admits(self, have: Have) -> bool {
        match self {
            Self::Either => matches!(have, Have::Missing | Have::Untimed),
            Self::Missing => have == Have::Missing,
            Self::Untimed => have == Have::Untimed,
            Self::NotChecked => have == Have::NotChecked,
        }
    }
}

/// How many songs of a playlist are in each group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub missing: usize,
    pub untimed: usize,
    pub not_checked: usize,
    pub timed: usize,
}

impl Counts {
    pub fn add(&mut self, have: Have) {
        match have {
            Have::Missing => self.missing += 1,
            Have::Untimed => self.untimed += 1,
            Have::NotChecked => self.not_checked += 1,
            Have::Timed => self.timed += 1,
        }
    }

    /// How many songs `gap` shows.
    pub fn of(&self, gap: Gap) -> usize {
        match gap {
            Gap::Either => self.missing + self.untimed,
            Gap::Missing => self.missing,
            Gap::Untimed => self.untimed,
            Gap::NotChecked => self.not_checked,
        }
    }
}

/// What is known of `uri`'s lyrics on this computer: its edit, when it
/// has one that changes something or that was begun from an answer;
/// Spotify's answer; LRCLIB's (for `query`). Every file is only read.
///
/// An answer of none in the older Spotify file (`spotify-{id}.json`) isn't
/// one: the app reads that file only for lyrics found and asks again
/// (`backend::spotify_lyrics`), so a song known only from it is Not
/// checked yet. An answer of none in the current file or from LRCLIB
/// counts as No lyrics while it is kept, even once the app would ask
/// again: until it does, none is what the app shows.
pub fn known(cache_dir: &Path, edits_dir: &Path, uri: &str, query: &Query) -> Have {
    if let Some(record) = crate::lyrics_edit::peek(edits_dir, uri) {
        if record.is_edited() {
            return Have::of(record.lyrics().as_ref());
        }
        if record.original.fetched_at > 0 {
            return Have::of(record.original.lyrics.as_ref());
        }
    }
    let mut answered = false;
    if let Some(id) = uri.strip_prefix("spotify:track:") {
        for (name, current) in [
            (format!("spotify-v2-{id}.json"), true),
            (format!("spotify-{id}.json"), false),
        ] {
            match crate::lyrics::kept(&cache_dir.join(name)) {
                Some(Some(found)) => return Have::of(Some(&found)),
                Some(None) if current => answered = true,
                Some(None) | None => {}
            }
        }
    }
    match crate::lyrics::kept(&crate::lyrics::cache_path(cache_dir, query)) {
        Some(Some(found)) => Have::of(Some(&found)),
        Some(None) => Have::Missing,
        None if answered => Have::Missing,
        None => Have::NotChecked,
    }
}

/// What is known of each of `songs`' lyrics ([`known`]).
pub fn scan(cache_dir: &Path, edits_dir: &Path, songs: &[(String, Query)]) -> Vec<(String, Have)> {
    songs
        .iter()
        .map(|(uri, query)| (uri.clone(), known(cache_dir, edits_dir, uri, query)))
        .collect()
}

/// What is known of songs' lyrics in this run: read from the disk for a
/// playlist's filter, and learnt since (lyrics that arrived, edits made),
/// which wins.
#[derive(Default)]
pub struct Known {
    read: HashMap<String, Have>,
    learnt: HashMap<String, Have>,
    /// Songs whose read is asked for or done.
    asked: HashSet<String>,
    /// Changes whenever what is known does, for views that depend on it.
    pub revision: u64,
}

impl Known {
    pub fn have(&self, uri: &str) -> Have {
        self.learnt
            .get(uri)
            .or_else(|| self.read.get(uri))
            .copied()
            .unwrap_or_default()
    }

    /// Whether a read asked for hasn't come back yet: what the filter shows
    /// may still change.
    pub fn pending(&self) -> bool {
        self.asked.iter().any(|uri| !self.read.contains_key(uri))
    }

    /// Of `songs`, those not read yet nor asked for, which are now asked for.
    pub fn to_read(&mut self, songs: Vec<(String, Query)>) -> Vec<(String, Query)> {
        songs
            .into_iter()
            .filter(|(uri, _)| !self.read.contains_key(uri) && self.asked.insert(uri.clone()))
            .collect()
    }

    pub fn read(&mut self, found: Vec<(String, Have)>) {
        let mut changed = false;
        for (uri, have) in found {
            changed |= self.read.insert(uri, have) != Some(have);
        }
        if changed {
            self.revision += 1;
        }
    }

    /// `uri`'s lyrics are known to be `have` now.
    pub fn learn(&mut self, uri: &str, have: Have) {
        let before = self.have(uri);
        self.learnt.insert(uri.to_owned(), have);
        if before != have {
            self.revision += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::Line;

    fn query(title: &str) -> Query {
        Query {
            artist: "Nobody Real".into(),
            title: title.into(),
            album: "Somewhere Made Up".into(),
            duration_ms: 180_000,
        }
    }

    fn lyrics(timed: bool) -> Lyrics {
        Lyrics {
            lines: vec![
                Line {
                    at_ms: timed.then_some(1_000),
                    text: "A kettle hums along".into(),
                    words: Vec::new(),
                },
                Line {
                    at_ms: timed.then_some(4_000),
                    text: "Before the morning".into(),
                    words: Vec::new(),
                },
            ],
            synced: timed,
            instrumental: false,
        }
    }

    fn write(path: &Path, found: Option<Lyrics>) {
        crate::lyrics::store(path, &found);
    }

    #[test]
    fn what_a_song_has_is_read_from_the_cache_and_its_edit() {
        let dir = std::env::temp_dir().join(format!("sirensong-gaps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = dir.join("cache");
        let edits = dir.join("edits");
        std::fs::create_dir_all(&edits).unwrap();
        let song = |n: u32| format!("spotify:track:{n:022}");

        // Spotify's answers: timed, untimed, none.
        write(
            &cache.join(format!("spotify-v2-{:022}.json", 1)),
            Some(lyrics(true)),
        );
        write(
            &cache.join(format!("spotify-v2-{:022}.json", 2)),
            Some(lyrics(false)),
        );
        write(&cache.join(format!("spotify-v2-{:022}.json", 3)), None);
        // An older answer that found words still counts.
        write(
            &cache.join(format!("spotify-{:022}.json", 4)),
            Some(lyrics(false)),
        );
        // Spotify had none; LRCLIB had them, timed.
        write(&cache.join(format!("spotify-v2-{:022}.json", 5)), None);
        write(
            &crate::lyrics::cache_path(&cache, &query("five")),
            Some(lyrics(true)),
        );
        // A local file, known from LRCLIB alone.
        write(&crate::lyrics::cache_path(&cache, &query("local")), None);
        // An older answer of none: the app asks again, so it isn't one.
        write(&cache.join(format!("spotify-{:022}.json", 8)), None);

        let have = |uri: &str, title: &str| known(&cache, &edits, uri, &query(title));
        assert_eq!(have(&song(1), "one"), Have::Timed);
        assert_eq!(have(&song(2), "two"), Have::Untimed);
        assert_eq!(have(&song(3), "three"), Have::Missing);
        assert_eq!(have(&song(4), "four"), Have::Untimed);
        assert_eq!(have(&song(5), "five"), Have::Timed);
        assert_eq!(have("spotify:local:a:b:local:180", "local"), Have::Missing);
        assert_eq!(have(&song(6), "six"), Have::NotChecked, "never looked up");
        assert_eq!(
            have(&song(8), "eight"),
            Have::NotChecked,
            "an old none is asked again"
        );

        // An edit that gives song 2 timing takes it out of "No timing".
        let mut record = crate::lyrics_edit::Record::new(
            &song(2),
            180_000,
            crate::lyrics_edit::Original {
                source: crate::lyrics::Source::Spotify,
                fetched_at: 1_767_000_000,
                lyrics: Some(lyrics(false)),
            },
        );
        let mut session = crate::lyrics_edit::Session::new(record.clone());
        assert!(session.set_time(0, "0:01.00"));
        let bytes = serde_json::to_vec(&session.record).unwrap();
        std::fs::write(crate::lyrics_edit::path_in(&edits, &song(2)), bytes).unwrap();
        assert_eq!(have(&song(2), "two"), Have::Timed);
        // Words added to a song that had none: it has lyrics now.
        record.uri = song(3);
        record.original.lyrics = None;
        let mut session = crate::lyrics_edit::Session::new(record.clone());
        assert!(session.set_text(0, "Words of my own", 15));
        let bytes = serde_json::to_vec(&session.record).unwrap();
        std::fs::write(crate::lyrics_edit::path_in(&edits, &song(3)), bytes).unwrap();
        assert_eq!(have(&song(3), "three"), Have::Untimed);
        // An edit put back with Reset holds its answer: song 6, looked up
        // when the editor opened, is known from it.
        record.uri = song(6);
        record.original.lyrics = Some(lyrics(false));
        let bytes = serde_json::to_vec(&record).unwrap();
        std::fs::write(crate::lyrics_edit::path_in(&edits, &song(6)), bytes).unwrap();
        assert_eq!(have(&song(6), "six"), Have::Untimed);
        // A file that can't be read is left where it is.
        let broken = crate::lyrics_edit::path_in(&edits, &song(7));
        std::fs::write(&broken, b"not an edit").unwrap();
        assert_eq!(have(&song(7), "seven"), Have::NotChecked);
        assert!(broken.exists());

        let found = scan(
            &cache,
            &edits,
            &[(song(1), query("one")), (song(9), query("nine"))],
        );
        assert_eq!(
            found,
            vec![(song(1), Have::Timed), (song(9), Have::NotChecked)]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_groups_and_their_counts() {
        assert_eq!(Have::of(None), Have::Missing);
        assert_eq!(Have::of(Some(&lyrics(true))), Have::Timed);
        assert_eq!(Have::of(Some(&lyrics(false))), Have::Untimed);
        let mut instrumental = lyrics(false);
        instrumental.instrumental = true;
        instrumental.lines.clear();
        assert_eq!(Have::of(Some(&instrumental)), Have::Timed);

        let mut counts = Counts::default();
        for have in [
            Have::Missing,
            Have::Untimed,
            Have::Untimed,
            Have::NotChecked,
            Have::Timed,
        ] {
            counts.add(have);
        }
        assert_eq!(counts.of(Gap::Either), 3);
        assert_eq!(counts.of(Gap::Missing), 1);
        assert_eq!(counts.of(Gap::Untimed), 2);
        assert_eq!(counts.of(Gap::NotChecked), 1);
        assert!(Gap::Either.admits(Have::Missing) && Gap::Either.admits(Have::Untimed));
        assert!(!Gap::Either.admits(Have::NotChecked) && !Gap::Either.admits(Have::Timed));

        // What is learnt wins over what was read, and each change is told.
        let mut known = Known::default();
        let song = "spotify:track:0000000000000000000001".to_owned();
        assert!(!known.pending());
        let asked = known.to_read(vec![(song.clone(), query("one"))]);
        assert_eq!(asked.len(), 1);
        assert!(known.pending(), "a read is on its way");
        assert!(
            known.to_read(vec![(song.clone(), query("one"))]).is_empty(),
            "asked once"
        );
        known.read(vec![(song.clone(), Have::Untimed)]);
        assert!(!known.pending());
        let revision = known.revision;
        assert_eq!(known.have(&song), Have::Untimed);
        known.learn(&song, Have::Timed);
        assert_eq!(known.have(&song), Have::Timed);
        assert!(known.revision > revision);
        assert_eq!(known.have("spotify:track:other"), Have::NotChecked);
    }
}
