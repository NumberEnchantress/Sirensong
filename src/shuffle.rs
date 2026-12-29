//! Sirensong's own shuffle orders: Even and Custom (#168). These apply when
//! playback is on this computer; the engine then plays the order as a plain
//! list with its own shuffle off. Spotify's mode is the engine's shuffle and
//! needs nothing from here but the context order to go back to.
//!
//! Everything here is pure: the same songs, rules, seed and history give
//! the same order, so the orders can be tested and a repeatable order is
//! the same on every run.

use std::collections::{HashMap, VecDeque};

use crate::settings::{ShuffleFavour, ShuffleMode, ShuffleRules};

/// The most songs one load hands the engine, as `LoadRequest::from_tracks`
/// takes.
pub const MAX_ORDER: usize = 500;

/// A song of the context, with what the Custom rules look at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub uri: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// When it was added to the playlist or Liked Songs, as the API gives
    /// it (RFC 3339, which sorts as text).
    pub added_at: Option<String>,
    pub liked: bool,
}

impl Song {
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            ..Self::default()
        }
    }
}

/// The seed an order is drawn from: the rules' own when the order is to
/// be repeatable, else a new one each time.
pub fn seed_for(mode: ShuffleMode, rules: &ShuffleRules) -> u64 {
    if mode == ShuffleMode::Custom && rules.repeatable {
        rules.seed
    } else {
        rand::random()
    }
}

/// The songs in the order `mode` plays them, `current` first when it is
/// one of them, each song once, at most `limit` of them. `plays` is the
/// listening history's song URIs, newest first.
///
/// For `ShuffleMode::Spotify` this is the context order from `current` on,
/// which is also where turning shuffle off goes back to.
pub fn order(
    songs: &[Song],
    current: Option<&str>,
    mode: ShuffleMode,
    rules: &ShuffleRules,
    seed: u64,
    plays: &[&str],
    limit: usize,
) -> Vec<String> {
    let mut out = match mode {
        ShuffleMode::Spotify => context_order(songs, current),
        ShuffleMode::Even => even(songs, current, seed),
        ShuffleMode::Custom => custom(songs, current, rules, seed, plays),
    };
    out.truncate(limit);
    out
}

/// `current` and the songs after it, in the context's order. With no
/// current song, or one not in `songs`, all of them from the first.
pub fn context_order(songs: &[Song], current: Option<&str>) -> Vec<String> {
    let start = current
        .and_then(|current| songs.iter().position(|song| song.uri == current))
        .unwrap_or(0);
    let mut seen = std::collections::HashSet::new();
    songs[start..]
        .iter()
        .filter(|song| seen.insert(song.uri.as_str()))
        .map(|song| song.uri.clone())
        .collect()
}

/// The songs each once, in their first place, with `current` taken out
/// when it is there. Returns them and whether `current` was found.
fn distinct<'a>(songs: &'a [Song], current: Option<&str>) -> (Vec<&'a Song>, Option<&'a Song>) {
    let mut seen = std::collections::HashSet::new();
    let mut found = None;
    let mut rest = Vec::with_capacity(songs.len());
    for song in songs {
        if !seen.insert(song.uri.as_str()) {
            continue;
        }
        if found.is_none() && current == Some(song.uri.as_str()) {
            found = Some(song);
        } else {
            rest.push(song);
        }
    }
    (rest, found)
}

/// Every order equally likely: a Fisher-Yates shuffle.
fn even(songs: &[Song], current: Option<&str>, seed: u64) -> Vec<String> {
    let (mut rest, first) = distinct(songs, current);
    let mut rng = Rng::new(seed);
    for i in (1..rest.len()).rev() {
        let j = rng.below(i as u64 + 1) as usize;
        rest.swap(i, j);
    }
    first
        .into_iter()
        .chain(rest)
        .map(|song| song.uri.clone())
        .collect()
}

/// A run of songs that moves as one: a single song, or an album's songs
/// when albums stay together.
struct Block<'a> {
    songs: Vec<&'a Song>,
    weight: f64,
}

impl Block<'_> {
    fn artist(&self) -> Option<&str> {
        self.songs.first().and_then(|song| song.artist.as_deref())
    }

    fn album(&self) -> Option<&str> {
        self.songs.first().and_then(|song| song.album.as_deref())
    }
}

fn custom(
    songs: &[Song],
    current: Option<&str>,
    rules: &ShuffleRules,
    seed: u64,
    plays: &[&str],
) -> Vec<String> {
    let (rest, first) = distinct(songs, current);
    let weights = weights(&rest, rules, plays);
    let mut rng = Rng::new(seed);

    // The songs, or the albums, as blocks.
    let mut lead: Vec<&Song> = first.into_iter().collect();
    let mut blocks: Vec<Block> = Vec::new();
    if rules.albums_together {
        let mut index: HashMap<&str, usize> = HashMap::new();
        let mut members: Vec<(Vec<&Song>, Vec<f64>)> = Vec::new();
        let current_album = first.and_then(|song| song.album.as_deref());
        // The songs after the playing one in the context.
        let after: std::collections::HashSet<&str> = match first {
            Some(first) => songs
                .iter()
                .skip_while(|song| song.uri != first.uri)
                .skip(1)
                .map(|song| song.uri.as_str())
                .collect(),
            None => std::collections::HashSet::new(),
        };
        for (song, weight) in rest.iter().zip(&weights) {
            match song.album.as_deref() {
                // The rest of the playing song's album goes on after it.
                Some(album)
                    if Some(album) == current_album && after.contains(song.uri.as_str()) =>
                {
                    lead.push(song);
                }
                Some(album) => {
                    let at = *index.entry(album).or_insert_with(|| {
                        members.push((Vec::new(), Vec::new()));
                        members.len() - 1
                    });
                    members[at].0.push(song);
                    members[at].1.push(*weight);
                }
                None => members.push((vec![song], vec![*weight])),
            }
        }
        blocks.extend(members.into_iter().map(|(songs, weights)| Block {
            weight: weights.iter().sum::<f64>() / weights.len().max(1) as f64,
            songs,
        }));
    } else {
        blocks.extend(rest.iter().zip(&weights).map(|(song, weight)| Block {
            songs: vec![song],
            weight: *weight,
        }));
    }

    // A weighted order: each block's key is ln(u) / w, highest first
    // (Efraimidis and Spirakis), so heavier blocks tend to come sooner and
    // every block still can come anywhere.
    let mut keyed: Vec<(f64, Block)> = blocks
        .into_iter()
        .map(|block| {
            let u = rng.unit();
            (u.ln() / block.weight.max(1e-6), block)
        })
        .collect();
    keyed.sort_by(|a, b| b.0.total_cmp(&a.0));
    let ordered: Vec<Block> = keyed.into_iter().map(|(_, block)| block).collect();

    let previous = lead.last().copied();
    let ordered = spread(ordered, previous, rules);
    lead.into_iter()
        .chain(ordered.into_iter().flat_map(|block| block.songs))
        .map(|song| song.uri.clone())
        .collect()
}

/// How likely each song is to come soon, from the rules and the history.
fn weights(songs: &[&Song], rules: &ShuffleRules, plays: &[&str]) -> Vec<f64> {
    // How recently, and how often, each song was played.
    let mut newest: HashMap<&str, usize> = HashMap::new();
    let mut counts: HashMap<&str, u32> = HashMap::new();
    for (at, uri) in plays.iter().enumerate() {
        newest.entry(uri).or_insert(at);
        *counts.entry(uri).or_insert(0) += 1;
    }
    let hold = f64::from(rules.hold_back.min(100)) / 100.0;
    let span = plays.len().max(1) as f64;
    // Oldest added first, for favouring songs added long ago.
    let added_rank: HashMap<&str, usize> = if rules.favour == ShuffleFavour::LongAgoAdded {
        let mut dated: Vec<(&str, &str)> = songs
            .iter()
            .filter_map(|song| Some((song.added_at.as_deref()?, song.uri.as_str())))
            .collect();
        dated.sort();
        dated
            .into_iter()
            .enumerate()
            .map(|(rank, (_, uri))| (uri, rank))
            .collect()
    } else {
        HashMap::new()
    };
    let dated = added_rank.len().max(1) as f64;
    songs
        .iter()
        .map(|song| {
            let uri = song.uri.as_str();
            let mut weight = 1.0;
            if let Some(at) = newest.get(uri) {
                // Just played weighs least; played long ago hardly less.
                let freshness = 1.0 - *at as f64 / span;
                weight *= 1.0 - 0.95 * hold * freshness;
            }
            match rules.favour {
                ShuffleFavour::None => {}
                ShuffleFavour::RarelyPlayed => {
                    weight /= 1.0 + f64::from(counts.get(uri).copied().unwrap_or(0));
                }
                ShuffleFavour::LongAgoAdded => {
                    if let Some(rank) = added_rank.get(uri) {
                        weight *= 1.0 + 2.0 * (1.0 - *rank as f64 / dated);
                    }
                }
                ShuffleFavour::Liked => {
                    if song.liked {
                        weight *= 3.0;
                    }
                }
            }
            weight
        })
        .collect()
}

/// Reorders `blocks` as little as it takes so that no two in a row share
/// an artist (or an album) where that can be helped, following `previous`.
fn spread<'a>(
    blocks: Vec<Block<'a>>,
    previous: Option<&'a Song>,
    rules: &ShuffleRules,
) -> Vec<Block<'a>> {
    let artists = rules.spread_artists;
    let albums = rules.spread_albums && !rules.albums_together;
    if !artists && !albums {
        return blocks;
    }
    // The group whose size can force a song next: by artist when artists
    // spread, else by album.
    let group = |block: &Block<'a>| -> Option<&'a str> {
        let song = block.songs.first()?;
        if artists {
            song.artist.as_deref()
        } else {
            song.album.as_deref()
        }
    };
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for block in &blocks {
        if let Some(key) = group(block) {
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    let clashes = |block: &Block<'a>, last_artist: Option<&str>, last_album: Option<&str>| {
        (artists && last_artist.is_some() && block.artist() == last_artist)
            || (albums && last_album.is_some() && block.album() == last_album)
    };
    let mut last_artist = previous.and_then(|song| song.artist.as_deref());
    let mut last_album = previous.and_then(|song| song.album.as_deref());
    let mut queue: VecDeque<Block<'a>> = blocks.into();
    let mut out = Vec::with_capacity(queue.len());
    while !queue.is_empty() {
        let remaining = queue.len();
        let last_group = if artists { last_artist } else { last_album };
        // A group with more than half of what is left has to go now, or
        // its songs will end up side by side.
        let critical = counts
            .iter()
            .filter(|(key, count)| Some(**key) != last_group && **count * 2 > remaining)
            .map(|(key, _)| *key)
            .next();
        let pick = match critical {
            Some(key) => queue.iter().position(|block| group(block) == Some(key)),
            None => queue
                .iter()
                .position(|block| !clashes(block, last_artist, last_album)),
        }
        .unwrap_or(0);
        let block = queue.remove(pick).expect("a block at the picked place");
        if let Some(key) = group(&block)
            && let Some(count) = counts.get_mut(key)
        {
            *count -= 1;
            if *count == 0 {
                counts.remove(key);
            }
        }
        let last = block.songs.last().copied();
        last_artist = last.and_then(|song| song.artist.as_deref());
        last_album = last.and_then(|song| song.album.as_deref());
        out.push(block);
    }
    out
}

/// SplitMix64: small, fast, and the same on every platform and version,
/// so a repeatable order stays repeatable.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..bound`, without the slight lean of a plain modulo.
    fn below(&mut self, bound: u64) -> u64 {
        let zone = u64::MAX - u64::MAX % bound;
        loop {
            let value = self.next();
            if value < zone {
                return value % bound;
            }
        }
    }

    /// A number in (0, 1].
    fn unit(&mut self) -> f64 {
        ((self.next() >> 11) as f64 + 1.0) / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(uri: &str, artist: &str, album: &str) -> Song {
        Song {
            uri: uri.into(),
            artist: Some(artist.into()),
            album: Some(album.into()),
            ..Song::default()
        }
    }

    fn numbered(count: usize) -> Vec<Song> {
        (0..count)
            .map(|i| {
                song(
                    &format!("spotify:track:{i}"),
                    &format!("artist{}", i % 7),
                    &format!("album{}", i % 11),
                )
            })
            .collect()
    }

    fn custom_rules() -> ShuffleRules {
        ShuffleRules {
            spread_artists: false,
            spread_albums: false,
            hold_back: 0,
            ..ShuffleRules::default()
        }
    }

    fn is_permutation(order: &[String], songs: &[Song]) -> bool {
        let mut a: Vec<&str> = order.iter().map(String::as_str).collect();
        let mut b: Vec<&str> = songs.iter().map(|song| song.uri.as_str()).collect();
        a.sort();
        b.sort();
        a == b
    }

    #[test]
    fn shuffle_orders_hold_every_song_once_with_the_current_first() {
        let songs = numbered(60);
        let current = Some("spotify:track:17");
        for mode in [ShuffleMode::Spotify, ShuffleMode::Even, ShuffleMode::Custom] {
            for seed in 0..20 {
                let order = order(
                    &songs,
                    current,
                    mode,
                    &ShuffleRules::default(),
                    seed,
                    &[],
                    usize::MAX,
                );
                assert_eq!(order[0], "spotify:track:17", "{mode:?}");
                if mode != ShuffleMode::Spotify {
                    assert!(is_permutation(&order, &songs), "{mode:?} seed {seed}");
                }
            }
        }
        // A song in the playlist twice is played once.
        let mut twice = numbered(5);
        twice.push(twice[2].clone());
        let order = order(
            &twice,
            None,
            ShuffleMode::Even,
            &ShuffleRules::default(),
            3,
            &[],
            usize::MAX,
        );
        assert_eq!(order.len(), 5);
    }

    #[test]
    fn shuffle_orders_are_the_same_for_the_same_seed() {
        let songs = numbered(80);
        let rules = ShuffleRules::default();
        let plays = ["spotify:track:3", "spotify:track:9"];
        for mode in [ShuffleMode::Even, ShuffleMode::Custom] {
            let a = order(&songs, None, mode, &rules, 42, &plays, usize::MAX);
            let b = order(&songs, None, mode, &rules, 42, &plays, usize::MAX);
            let c = order(&songs, None, mode, &rules, 43, &plays, usize::MAX);
            assert_eq!(a, b);
            assert_ne!(a, c);
        }
        let repeatable = ShuffleRules {
            repeatable: true,
            seed: 7,
            ..ShuffleRules::default()
        };
        assert_eq!(seed_for(ShuffleMode::Custom, &repeatable), 7);
    }

    #[test]
    fn shuffle_orders_stop_at_the_load_cap() {
        let songs = numbered(1200);
        for mode in [ShuffleMode::Spotify, ShuffleMode::Even, ShuffleMode::Custom] {
            let order = order(
                &songs,
                Some("spotify:track:5"),
                mode,
                &ShuffleRules::default(),
                1,
                &[],
                MAX_ORDER,
            );
            assert_eq!(order.len(), MAX_ORDER);
            assert_eq!(order[0], "spotify:track:5");
        }
    }

    #[test]
    fn spotify_order_is_the_context_from_the_current_song() {
        let songs = numbered(6);
        let order = order(
            &songs,
            Some("spotify:track:3"),
            ShuffleMode::Spotify,
            &ShuffleRules::default(),
            0,
            &[],
            usize::MAX,
        );
        assert_eq!(
            order,
            ["spotify:track:3", "spotify:track:4", "spotify:track:5"]
        );
    }

    #[test]
    fn custom_shuffle_spreads_an_artist_where_it_can() {
        // Five songs by one artist among ten: they can all be kept apart.
        let songs: Vec<Song> = (0..10)
            .map(|i| {
                let artist = if i < 5 {
                    "many".to_string()
                } else {
                    format!("one{i}")
                };
                song(&format!("spotify:track:{i}"), &artist, &format!("album{i}"))
            })
            .collect();
        let rules = ShuffleRules {
            spread_artists: true,
            ..custom_rules()
        };
        let artist_of: HashMap<&str, &str> = songs
            .iter()
            .map(|song| (song.uri.as_str(), song.artist.as_deref().unwrap()))
            .collect();
        for seed in 0..200 {
            let order = order(
                &songs,
                None,
                ShuffleMode::Custom,
                &rules,
                seed,
                &[],
                usize::MAX,
            );
            assert!(is_permutation(&order, &songs));
            for pair in order.windows(2) {
                assert_ne!(
                    artist_of[pair[0].as_str()],
                    artist_of[pair[1].as_str()],
                    "seed {seed}: {order:?}"
                );
            }
        }
    }

    #[test]
    fn custom_shuffle_spreads_an_album_where_it_can() {
        let songs: Vec<Song> = (0..12)
            .map(|i| {
                song(
                    &format!("spotify:track:{i}"),
                    &format!("a{i}"),
                    &format!("album{}", i % 3),
                )
            })
            .collect();
        let rules = ShuffleRules {
            spread_albums: true,
            ..custom_rules()
        };
        for seed in 0..100 {
            let order = order(
                &songs,
                None,
                ShuffleMode::Custom,
                &rules,
                seed,
                &[],
                usize::MAX,
            );
            for pair in order.windows(2) {
                let a: usize = pair[0].rsplit(':').next().unwrap().parse().unwrap();
                let b: usize = pair[1].rsplit(':').next().unwrap().parse().unwrap();
                assert_ne!(a % 3, b % 3, "seed {seed}: {order:?}");
            }
        }
    }

    #[test]
    fn custom_shuffle_keeps_albums_together_in_their_order() {
        let mut songs = Vec::new();
        for album in 0..4 {
            for track in 0..3 {
                songs.push(song(
                    &format!("spotify:track:{album}{track}"),
                    "x",
                    &format!("album{album}"),
                ));
            }
        }
        let rules = ShuffleRules {
            albums_together: true,
            ..custom_rules()
        };
        for seed in 0..50 {
            let order = order(
                &songs,
                Some("spotify:track:21"),
                ShuffleMode::Custom,
                &rules,
                seed,
                &[],
                usize::MAX,
            );
            assert!(is_permutation(&order, &songs));
            // The playing song, then the rest of its album after it.
            assert_eq!(order[..2], ["spotify:track:21", "spotify:track:22"]);
            let rest: Vec<&String> = order[2..]
                .iter()
                .filter(|uri| !uri.ends_with(":20"))
                .collect();
            for block in rest.chunks(3) {
                let album = &block[0][14..15];
                assert!(
                    block.iter().all(|uri| &uri[14..15] == album),
                    "seed {seed}: {order:?}"
                );
                assert!(
                    block.windows(2).all(|pair| pair[0] < pair[1]),
                    "seed {seed}: {order:?}"
                );
            }
        }
    }

    #[test]
    fn custom_shuffle_holds_back_songs_played_lately() {
        let songs = numbered(40);
        let plays: Vec<String> = (0..10).map(|i| format!("spotify:track:{i}")).collect();
        let plays: Vec<&str> = plays.iter().map(String::as_str).collect();
        let place = |rules: &ShuffleRules| -> f64 {
            let mut total = 0usize;
            for seed in 0..300 {
                let order = order(
                    &songs,
                    None,
                    ShuffleMode::Custom,
                    rules,
                    seed,
                    &plays,
                    usize::MAX,
                );
                total += order
                    .iter()
                    .position(|uri| uri == "spotify:track:0")
                    .unwrap();
            }
            total as f64 / 300.0
        };
        let none = place(&custom_rules());
        let strong = place(&ShuffleRules {
            hold_back: 100,
            ..custom_rules()
        });
        assert!(strong > none + 8.0, "held back {strong} against {none}");
    }

    #[test]
    fn custom_shuffle_favours_liked_and_rarely_played_songs() {
        let mut songs = numbered(40);
        songs[39].liked = true;
        let average = |rules: &ShuffleRules, uri: &str, plays: &[&str]| -> f64 {
            let mut total = 0usize;
            for seed in 0..300 {
                let order = order(
                    &songs,
                    None,
                    ShuffleMode::Custom,
                    rules,
                    seed,
                    plays,
                    usize::MAX,
                );
                total += order.iter().position(|other| other == uri).unwrap();
            }
            total as f64 / 300.0
        };
        let plain = custom_rules();
        let liked = ShuffleRules {
            favour: ShuffleFavour::Liked,
            ..custom_rules()
        };
        assert!(
            average(&liked, "spotify:track:39", &[]) + 5.0
                < average(&plain, "spotify:track:39", &[])
        );
        let plays = ["spotify:track:1"; 20];
        let rarely = ShuffleRules {
            favour: ShuffleFavour::RarelyPlayed,
            ..custom_rules()
        };
        assert!(
            average(&rarely, "spotify:track:1", &plays)
                > average(&plain, "spotify:track:1", &plays) + 8.0
        );
    }
}
